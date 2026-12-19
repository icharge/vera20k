//! Browser I/O only. The parent serial driver owns protocol decisions and state.

use super::*;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = globalThis, js_name = veraLobbyOpen)]
    fn open(origin: &str, service: Option<&str>) -> Result<u32, JsValue>;
    #[wasm_bindgen(js_namespace = globalThis, js_name = veraLobbyRequest)]
    fn fetch(
        id: u32,
        path: &str,
        token: Option<&str>,
        body: Option<&str>,
        limit: u32,
        headers: Option<&str>,
    ) -> js_sys::Promise;
    #[wasm_bindgen(js_namespace = globalThis, js_name = veraLobbyCancel)]
    fn cancel(id: u32);
    #[wasm_bindgen(js_namespace = globalThis, js_name = veraLobbyDelay)]
    fn timeout(ms: u32) -> js_sys::Promise;
}

/// Dropping an owner cancels only its requests, including those of a retiring visit.
pub(in crate::app::shell_wol::live_service) struct RequestOwner(u32);

impl RequestOwner {
    fn new(service_url: Option<&str>) -> anyhow::Result<Self> {
        // Built-in online play shares the gateway's origin; an external launch
        // names its match API origin (docs/en/spawn.md).
        open(crate::net::udp::browser_proxy_url(), service_url)
            .map(Self)
            .map_err(|_| anyhow::anyhow!("could not initialize the browser lobby transport"))
    }
}

impl Drop for RequestOwner {
    fn drop(&mut self) {
        cancel(self.0);
    }
}

pub(super) async fn delay(ms: u32) {
    let _ = JsFuture::from(timeout(ms)).await;
}

/// Fetch errors can include URLs or server text. Keep only the existing
/// numeric failure consumed by the caller.
async fn reply(promise: js_sys::Promise) -> Result<(u16, String), RequestFailure> {
    answer(JsFuture::from(promise).await)
}

fn answer(settled: Result<JsValue, JsValue>) -> Result<(u16, String), RequestFailure> {
    let value = settled.map_err(|_| RequestFailure::Status(0))?;
    let encoded = value.as_string().ok_or(RequestFailure::Status(0))?;
    serde_json::from_str(&encoded).map_err(|_| RequestFailure::Status(0))
}

/// The sign-in page can ask for public stats before anyone has a session.
pub async fn browser_stats()
-> anyhow::Result<crate::app::services_protocol::LobbyStats> {
    use crate::app::services_protocol::{MAX_STATS_BYTES, STATS_PATH};
    let owner = RequestOwner::new(None)?;
    let (status, body) = reply(fetch(
        owner.0,
        STATS_PATH,
        None,
        None,
        MAX_STATS_BYTES,
        None,
    ))
    .await
    .map_err(|_| anyhow::anyhow!("cannot read /v1/stats"))?;
    anyhow::ensure!(status == 200, "/v1/stats answered {status}");
    Ok(serde_json::from_str(&body)?)
}

impl Client {
    pub(super) async fn request(
        &self,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, RequestFailure> {
        if self.stopping.load(Ordering::Acquire) {
            return Err(RequestFailure::Status(0));
        }
        let body = body.map(Value::to_string);
        let sign_in = path == "/v1/sessions";
        let send = |running_mod: &str| {
            let headers = sign_in.then(|| {
                json!(sign_in_headers(
                    &self.build_version,
                    &self.changes,
                    running_mod
                ))
                .to_string()
            });
            fetch(
                self.browser,
                path,
                self.token.as_deref(),
                body.as_deref(),
                MAX_BODY_BYTES as u32,
                headers.as_deref(),
            )
        };
        let mut settled = JsFuture::from(send(&self.running_mod)).await;
        if sign_in
            && !self.running_mod.is_empty()
            && settled.as_ref().is_err_and(refused_unanswered)
            && !self.stopping.load(Ordering::Acquire)
            && self.lobby_answers().await
        {
            // A gateway older than Vera-Mod refuses the header in the
            // browser's preflight, before any lobby sees the sign-in: the
            // fetch fails at once with no answer while the lobby still answers
            // a plain request. Signing in once more without it keeps a modded
            // browser game online, as one running no mod, whose start a room
            // still refuses when the mod changes its rules
            // (docs/en/lobby-protocol.md "Mod rooms"). A timeout, or a lobby
            // that answers nothing, is a failed sign-in as before.
            log::warn!("The lobby gateway refused Vera-Mod; signing in without naming the mod");
            settled = JsFuture::from(send("")).await;
        }
        let (status, body) = answer(settled)?;
        if self.stopping.load(Ordering::Acquire) {
            return Err(RequestFailure::Status(0));
        }
        if !(200..300).contains(&status) {
            return Err(RequestFailure::answer(path, status, body.as_bytes()));
        }
        serde_json::from_str(&body).map_err(|_| RequestFailure::Status(0))
    }
}

/// Whether a lobby fetch failed before any answer for a reason other than
/// its own time limit or a cancel: the browser throws a `TypeError` for a
/// refused preflight (and for a lost network, which [`Client::lobby_answers`]
/// then tells apart).
fn refused_unanswered(error: &JsValue) -> bool {
    js_sys::Reflect::get(error, &JsValue::from_str("name"))
        .ok()
        .and_then(|name| name.as_string())
        .is_some_and(|name| name == "TypeError")
}

impl Client {
    /// Whether the lobby answers a plain request, one the browser sends with
    /// no preflight, with any status.
    async fn lobby_answers(&self) -> bool {
        reply(fetch(
            self.browser,
            crate::app::services_protocol::STATS_PATH,
            None,
            None,
            crate::app::services_protocol::MAX_STATS_BYTES,
            None,
        ))
        .await
        .is_ok()
    }
}

pub(in crate::app::shell_wol::live_service) fn start(
    build_version: String,
    input: Receiver<Request>,
    output: Sender<Response>,
    stopping: Arc<AtomicBool>,
    service_url: Option<&str>,
) -> anyhow::Result<RequestOwner> {
    let owner = RequestOwner::new(service_url)?;
    let id = owner.0;
    let client = Client::new(Arc::clone(&stopping), build_version, id);
    let (jobs, translations) = std::sync::mpsc::channel::<TranslateJob>();
    let mut translator = client.sibling();
    let translated = output.clone();
    wasm_bindgen_futures::spawn_local(async move {
        while !translator.stopping.load(Ordering::Acquire) {
            let job = match next_request(&translations).await {
                Ok(Some(job)) => job,
                Ok(None) => continue,
                Err(()) => break,
            };
            let response = translator.translate(job).await;
            if translator.stopping.load(Ordering::Acquire) || translated.send(response).is_err() {
                break;
            }
        }
    });
    // The existing retirement owner sets stopping before waiting for all
    // response senders to close. Cancel an in-flight fetch without waiting for
    // its twelve-second network timeout; this task owns no response sender.
    let watch = Arc::clone(&stopping);
    wasm_bindgen_futures::spawn_local(async move {
        while !watch.load(Ordering::Acquire) {
            delay(50).await;
        }
        cancel(id);
    });
    wasm_bindgen_futures::spawn_local(async move {
        run_loop(client, input, output, Some(jobs)).await;
        stopping.store(true, Ordering::Release);
        cancel(id);
    });
    Ok(owner)
}
