//! Pure outgoing lobby request builders and options/agreement checks
//! (`Layer::Services`). Client-level request dispatch lives in
//! `crate::app::shell_wol_driver::live_service::requests` (`Layer::Entry`).

use super::{LiveService, wire};
use crate::app::frontend::skirmish_session::MultiplayerShellRuntime;
use crate::app::match_protocol::campaign_room::local_map_verified;
use crate::app::match_protocol::maps::staging_digest;
use crate::app::match_protocol::network_setup::starts_needed;
use crate::app::match_runtime::session::MatchSession;
use crate::app::process_assets::ProcessAssets;
use crate::app::services_protocol::{MatchRequest, MatchTransport};
use crate::util::config::GameConfig;
use anyhow::Result;
use serde_json::{Value, json};

/// Room passwords replace ASCII spaces with `_` before sending `key` in
/// `create`, `join`, and `watch`, matching original clients.
pub fn normalize_room_password(password: &str) -> String {
    password.replace(' ', "_")
}

/// `create`'s payload. Only an unranked room says so, as a lobby from before
/// the choice refuses the field. `auto_ready` is the host's Auto-ready for a lobby that offers
/// room policy (docs/en/lobby-protocol.md "Room policy"); `None` leaves the
/// room to the lobby's default, and to any other lobby.
pub fn create_payload(
    channel: crate::ui::wol_lobby::WolChannel,
    key: String,
    ranked: bool,
    auto_ready: Option<bool>,
) -> Value {
    let key = normalize_room_password(&key);
    let mut payload = json!({"channel":wire::Channel::from(channel),"key":key});
    if !ranked {
        payload["ranked"] = json!(false);
    }
    if let Some(on) = auto_ready {
        let mode = if on {
            crate::app::match_protocol::room_policy::ReadyMode::Auto
        } else {
            crate::app::match_protocol::room_policy::ReadyMode::Manual
        };
        payload["policy"] = json!({"ready_mode": mode.wire()});
    }
    payload
}

/// `join`'s payload with unified space-to-underscore password normalization.
pub fn join_payload(channel_name: &str, key: &str) -> Value {
    json!({"channel":channel_name,"key":normalize_room_password(key)})
}

/// `watch`'s payload with unified space-to-underscore password normalization,
/// omitting `key` when the password is empty.
pub fn watch_payload(match_id: &str, key: &str) -> Value {
    let key = normalize_room_password(key);
    if key.is_empty() {
        json!({"match_id":match_id})
    } else {
        json!({"match_id":match_id,"key":key})
    }
}

/// API+0x30's request: ordinary private chat to the matchbot. This game
/// has no transport fields to report, so RAT, ADR, NAT and PRT are 0.
pub fn request_match(service: &mut LiveService, matchbot: String, request: &MatchRequest) {
    let text = request.text(MatchTransport::default());
    service.command(
        "chat",
        json!({"text": text, "to": [matchbot], "action": false}),
    );
}

/// The map digests are the verified local source's. Without one the map
/// status is 0, which proves nothing: the lobby checks only the shape, and a
/// fixed impossible effective digest keeps it valid without claiming
/// unverified expanded content. `mod_code` is whether the lobby offered
/// `mod_code` at sign-in: only then does the report name the selected mod's
/// files code, so a lobby that checks its fields strictly never sees it.
pub fn local_agreement(
    runtime: &MultiplayerShellRuntime,
    game_config: Option<&GameConfig>,
    session: &MatchSession,
    process_assets: &mut ProcessAssets,
    build_version: &str,
    revision: u64,
    mod_code: bool,
) -> Result<Value> {
    let (map_digest, effective_map_digest, staging_digest) =
        if let Some(room) = session.campaign_room() {
            if local_map_verified(session) == Some(true) {
                let (map, effective) = room.online_agreement();
                (map.to_owned(), Some(effective.to_owned()), String::new())
            } else {
                (String::new(), None, String::new())
            }
        } else {
            let map = session
                .network_local_map_source()
                .and_then(|source| source.physical_identity())
                .map_or_else(String::new, |(_, digest)| digest.to_owned());
            let effective = session
                .network_local_map_effective_digest()
                .map(str::to_owned);
            let staging = staging_digest(runtime, session);
            (map, effective, staging)
        };
    let effective_map_digest = effective_map_digest.unwrap_or_else(|| "0".repeat(64));
    let agreement = crate::app::shell_network_setup::agreement::local(
        build_version,
        game_config,
        session,
        process_assets,
    )?;
    let mut report = json!({
        "revision": revision,
        "version": agreement.version,
        "rules_digest": agreement.rules_digest,
        "map_digest": map_digest,
        "effective_map_digest": effective_map_digest,
        "staging_digest": staging_digest,
    });
    if let (Some(pin), Some(pack)) = (session.official_ruleset(), session.verified_room_inis()) {
        report["official_rules_version"] = json!(pin.version);
        report["official_rules_digest"] = json!(pack.manifest.source_sha256);
    }
    add_mod_code(
        &mut report,
        mod_code.then(|| process_assets.online_mod_code()).flatten(),
    );
    Ok(report)
}

/// The `options` command's payload. A host with a mod names its rules beside
/// the options (docs/en/lobby-protocol.md "Host mod rules"); without one the
/// payload stays as an older client sends it.
pub fn options_payload(
    options: Value,
    mod_ruleset: Option<&crate::rules::room_inis::OfficialRuleset>,
) -> Value {
    let mut payload = json!({ "options": options });
    if let Some(pin) = mod_ruleset {
        payload["mod_ruleset"] = json!(pin);
    }
    payload
}

/// Names the selected mod's files code in an agreement report
/// (docs/en/lobby-protocol.md "Mod code"). Without a mod, or when the lobby
/// did not offer `mod_code`, the report stays as an older client sends it.
fn add_mod_code(report: &mut Value, code: Option<String>) {
    if let Some(code) = code {
        report["mod_code"] = json!(code);
    }
}

pub fn local_map_status(
    session: &MatchSession,
    current_room: Option<&str>,
    service: &LiveService,
) -> u8 {
    if let Some(verified) = local_map_verified(session) {
        return u8::from(verified && service.maps.current_verified(session, current_room));
    }
    if !service.maps.current_verified(session, current_room) {
        return 0;
    }
    let Some(expected) = session.network_map_metadata() else {
        return 0;
    };
    let Some(file) = session
        .network_setup()
        .and_then(|launch| launch.selected_map_file.as_deref())
    else {
        return 0;
    };
    if crate::map::rmg::is_seed_selection(file) && session.network_random_map_preview().is_none() {
        return 0;
    }
    u8::from(
        crate::map::source::valid_source_sha256(&expected.source_sha256)
            && session
                .network_local_map_source()
                .and_then(|source| source.physical_identity())
                == Some((
                    expected.byte_length as usize,
                    expected.source_sha256.as_str(),
                )),
    )
}

impl LiveService {
    /// The live guest can accept once the room inputs are verified and the
    /// host's published options echo its local choices.
    pub fn local_options_ready(
        &self,
        session: &MatchSession,
        current_room: Option<&str>,
    ) -> bool {
        local_map_status(session, current_room, self) == 1
            && self.room.pending_choices.is_none()
            && self
                .room
                .accepted_options()
                .is_some_and(|accepted| local_choices_match(session, accepted))
    }
}

#[derive(Debug, thiserror::Error)]
#[error("room exceeds the map's {0} starts")]
pub struct MapTooSmall(pub i32);

pub fn check_map_capacity(options: &wire::Options) -> Result<(), MapTooSmall> {
    if options.campaign.is_some() {
        return Ok(());
    }
    let launch = &options.launch;
    let needed = starts_needed(
        launch,
        launch.options.teams.is_some(),
        crate::ui::multiplayer_setup::SetupFlavor::Wol,
    );
    if needed > options.map_metadata.player_capacity {
        return Err(MapTooSmall(options.map_metadata.player_capacity));
    }
    Ok(())
}

/// The host's current `C0` text for its options, only in Cooperative: the
/// record `+0x60` would send each guest at that moment.
pub fn cooperative_campaign(
    runtime: &MultiplayerShellRuntime,
    session: &MatchSession,
) -> Option<String> {
    let cooperative = session
        .network_setup()
        .is_some_and(|launch| launch.mode.class == crate::skirmish_modes::MpModeClass::Cooperative);
    cooperative
        .then(|| runtime.cooperative_campaign_text())
        .flatten()
}

pub fn canonical_options(options: &wire::Options) -> Result<Value> {
    let mut value = serde_json::to_value(options)?;
    value["launch"]["local_player_index"] = json!(0);
    Ok(value)
}

pub fn local_choices_match(session: &MatchSession, accepted: &Value) -> bool {
    let Some(local) = session.network_setup().map(|launch| launch.local_player()) else {
        return false;
    };
    let Ok(local) = serde_json::to_value(local) else {
        return false;
    };
    accepted_human_matches(accepted, &local)
}

pub fn accepted_human_matches(accepted: &Value, human: &Value) -> bool {
    accepted["launch"]["humans"]
        .as_array()
        .is_some_and(|humans| humans.iter().any(|candidate| candidate == human))
}

/// Whether the accepted options hold a player's requested choices in
/// whatever row the host seated it: the host's `choices` takes no row, and a
/// guest's first choices leave before its seat is known. With Teams set, the
/// host's game puts every seated player on a team itself
/// (`MatchSession::admit_network_team`), so it answers with whatever team
/// it gave.
pub fn accepted_choices_match(accepted: &Value, human: &Value) -> bool {
    let any_team = !accepted["launch"]["options"]["teams"].is_null();
    let seatless = |human: &Value| {
        let mut human = human.clone();
        if let Some(fields) = human.as_object_mut() {
            fields.remove("raw_slot_index");
            if any_team && let Some(slot) = fields.get_mut("slot").and_then(Value::as_object_mut) {
                slot.remove("team");
            }
        }
        human
    };
    let expected = seatless(human);
    accepted["launch"]["humans"]
        .as_array()
        .is_some_and(|humans| {
            humans
                .iter()
                .any(|candidate| seatless(candidate) == expected)
        })
}

#[cfg(all(test, tests_app_services))]
mod tests {
    use super::*;

    #[test]
    fn room_password_normalization_matches_across_create_join_and_watch() {
        assert_eq!(normalize_room_password(""), "");
        assert_eq!(normalize_room_password("secret"), "secret");
        assert_eq!(normalize_room_password("my secret pass"), "my_secret_pass");
        assert_eq!(normalize_room_password("my_secret_pass"), "my_secret_pass");
        assert_eq!(normalize_room_password("   "), "___");

        let mut channel = crate::ui::wol_lobby::WolChannel::default();
        channel.name = "Room".into();
        let created = create_payload(channel, "my pass".into(), true, None);
        assert_eq!(created["key"], "my_pass");

        let joined = join_payload("Room", "my pass");
        assert_eq!(joined["channel"], "Room");
        assert_eq!(joined["key"], "my_pass");

        let watched = watch_payload("match-1", "my pass");
        assert_eq!(watched["match_id"], "match-1");
        assert_eq!(watched["key"], "my_pass");

        let watched_spaces = watch_payload("match-1", "  ");
        assert_eq!(watched_spaces["key"], "__");

        let watched_open = watch_payload("match-1", "");
        assert_eq!(watched_open["match_id"], "match-1");
        assert!(watched_open.get("key").is_none());
    }

    #[test]
    fn the_options_name_the_hosts_mod_rules_only_when_there_are_some() {
        let options = json!({"seed": 7});
        assert_eq!(
            options_payload(options.clone(), None),
            json!({"options": options})
        );
        let pin: crate::rules::room_inis::OfficialRuleset = serde_json::from_value(json!({
            "version": "host-mod-bbbbbbbbbbbbbbbb", "source_sha256": "b".repeat(64),
            "byte_length": 9, "files": [null, null, null, null, null],
        }))
        .unwrap();
        let sent = options_payload(options, Some(&pin));
        assert_eq!(sent["mod_ruleset"], json!(pin));
    }

    #[test]
    fn a_report_names_the_mod_code_only_when_there_is_one_to_name() {
        let older = json!({"revision": 3, "version": "v"});
        let mut report = older.clone();
        add_mod_code(&mut report, None);
        assert_eq!(
            report, older,
            "without a mod or the lobby's `mod_code` the report is unchanged"
        );
        add_mod_code(&mut report, Some("4F2A-91C3".into()));
        assert_eq!(report["mod_code"], "4F2A-91C3");
        assert_eq!(report["revision"], 3);
    }
}
