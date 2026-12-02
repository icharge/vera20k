//! YURINET: the YuriNET server mods' stack (vera20k docs/server-mod.md): which
//! folders hold the server mods, in load order, and which of them this start's
//! edition uses. The desktop game reads them from `VERA20K_SERVER_MOD` (a
//! folder whose `stack.ini` lists them, or one mod); the browser game's page
//! names imported folders with `set_web_stack`. The asset manager lays their
//! files over the game's (`AssetManager::apply_server_mods`), and
//! `app::server_mod` reads their menu styles.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// The variable the YuriNET launcher sets to the server mods' folder.
pub const ENV: &str = "VERA20K_SERVER_MOD";
/// The file there that lists the mods in load order.
const STACK_INI: &str = "stack.ini";
/// The largest `stack.ini` read; a larger one is skipped.
const MAX_STACK_INI_BYTES: u64 = 64 * 1024;
/// The most server mods read.
const MAX_MODS: usize = 32;

/// One server mod of the stack: its folder and the editions it plays for
/// ("ra2", "yr"; empty for both).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackMod {
    pub dir: PathBuf,
    pub games: Vec<String>,
}

/// The browser build's server mods: folders its page imported under the Mods
/// folder and named with `set_server_mods` (web.rs) before the game started.
static WEB_STACK: Mutex<Vec<StackMod>> = Mutex::new(Vec::new());

/// The browser page names the imported folders that are the server mods, in
/// load order.
pub fn set_web_stack(stack: Vec<StackMod>) {
    *WEB_STACK.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = stack;
}

/// Every server mod, in load order, for any edition: on the desktop from
/// `VERA20K_SERVER_MOD` (read once), in the browser as its page named them.
pub fn stack() -> Vec<StackMod> {
    if cfg!(target_arch = "wasm32") {
        return WEB_STACK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
    }
    static STACK: OnceLock<Vec<StackMod>> = OnceLock::new();
    STACK
        .get_or_init(|| {
            let Some(value) = std::env::var_os(ENV) else {
                return Vec::new();
            };
            let folder = PathBuf::from(value);
            if !(folder.is_absolute() && folder.is_dir()) {
                log::warn!(
                    "{ENV} is {}, which is no folder; playing without the server mods",
                    folder.display()
                );
                return Vec::new();
            }
            let stack = stack_in(&folder);
            for m in &stack {
                log::info!("YuriNET server mod: {} {:?}", m.dir.display(), m.games);
            }
            stack
        })
        .clone()
}

/// The mods `folder` holds: those its `stack.ini` lists, in order, each a
/// plain folder name that exists; or the folder itself without a `stack.ini`.
pub fn stack_in(folder: &Path) -> Vec<StackMod> {
    let file = folder.join(STACK_INI);
    let Some(text) = crate::util::file_system::metadata(&file)
        .ok()
        .filter(|meta| meta.len() <= MAX_STACK_INI_BYTES)
        .and_then(|_| crate::util::file_system::read(&file).ok())
    else {
        return vec![StackMod {
            dir: folder.to_path_buf(),
            games: Vec::new(),
        }];
    };
    let text = String::from_utf8_lossy(&text);
    let mut entries: Vec<(u32, StackMod)> = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        if let Some(name) = line.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            inside = name.trim().eq_ignore_ascii_case("Stack");
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| inside) else {
            continue;
        };
        let Ok(index) = key.trim().parse::<u32>() else {
            continue;
        };
        let mut parts = value.split(',').map(str::trim);
        let name = parts.next().unwrap_or("");
        let plain = !name.is_empty()
            && !name.starts_with('.')
            && !name.contains(['/', '\\', ':'])
            && name.len() <= 64;
        let dir = folder.join(name);
        if !plain || !crate::util::file_system::is_dir(&dir) {
            log::warn!("{STACK_INI}: no server mod folder {name:?}, left out");
            continue;
        }
        let games = parts
            .filter(|g| *g == "ra2" || *g == "yr")
            .map(str::to_owned)
            .collect();
        entries.push((index, StackMod { dir, games }));
    }
    entries.sort_by_key(|(index, _)| *index);
    entries.truncate(MAX_MODS);
    entries.into_iter().map(|(_, m)| m).collect()
}

/// The edition this start plays: "ra2" in RA2 Mode, else "yr".
pub fn edition() -> &'static str {
    if crate::util::ra2_launch::enabled() { "ra2" } else { "yr" }
}

/// The server mods' folders for this start's edition, in load order.
pub fn dirs() -> Vec<PathBuf> {
    for_edition(&stack(), edition())
}

pub fn for_edition(stack: &[StackMod], edition: &str) -> Vec<PathBuf> {
    stack
        .iter()
        .filter(|m| m.games.is_empty() || m.games.iter().any(|g| g == edition))
        .map(|m| m.dir.clone())
        .collect()
}

/// The server mods' folders in the order a file is looked for in them: the
/// last-loaded first, as a later mod wins.
pub fn asked() -> Vec<PathBuf> {
    let mut dirs = dirs();
    dirs.reverse();
    dirs
}

/// The art fingerprint saves keep and compare when the server mods changed
/// the game's art: the art without them (Charge, 2026-12-02: the server mods
/// are laid on top for playing, they are not part of a save). None when the
/// server mods left the art alone.
static SAVE_ART_HASH: Mutex<Option<u64>> = Mutex::new(None);

/// Records the art fingerprint without the server mods, or none.
pub fn set_save_art_hash(hash: Option<u64>) {
    *SAVE_ART_HASH.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = hash;
}

/// The art fingerprint a save keeps and compares: the one without the
/// server mods when they changed the art, else `fixed_art_hash`, the game's.
pub fn save_art_hash(fixed_art_hash: u64) -> u64 {
    SAVE_ART_HASH
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .unwrap_or(fixed_art_hash)
}
