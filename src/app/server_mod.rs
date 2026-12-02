//! YURINET: the YuriNET server mod (docs/server-mod.md), the layer over the
//! original game and under the player's own mod. The YuriNET launcher keeps
//! a copy of it up to date from the YuriNET server and hands the game its
//! folder in `VERA20K_SERVER_MOD` when it starts the game. In the browser the
//! game page fetches and checks it itself (tools/wasm/host.js), imports it as
//! a mod folder and names that folder with `set_server_mod` (web.rs).
//!
//! For now the server mod carries menu styles: its `menus/<Style>/` folders
//! are asked before the selected mod's and the player's own
//! (`render::menu_pack`), and the style its `mod.ini` names shows whatever
//! the player picked in Options, which is kept for a game started without the
//! server mod:
//!
//! ```ini
//! ; mod.ini in the server mod's folder
//! [Menu]
//! Style=YuriNET ; a folder under menus/, or Modern, Radar, BattleTv, Classic
//! ```
//!
//! Presentation only, like every menu style: nothing here reaches the
//! simulation or the rules digest.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::ui::main_menu_shell::{MenuStyle, MenuStyleChoice, StyleSpec, pack_name_ok};

/// The variable the YuriNET launcher sets to the server mod's folder.
pub(crate) const ENV: &str = "VERA20K_SERVER_MOD";
/// The server mod's own settings file.
const MOD_INI: &str = "mod.ini";
/// The largest `mod.ini` read; a larger one is skipped.
const MAX_MOD_INI_BYTES: u64 = 64 * 1024;

/// The browser build's server mod: a folder its page imported under the Mods
/// folder and named with `set_server_mod` (web.rs) before the game started.
static WEB_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The browser page names the imported folder that is the server mod, or none.
pub(crate) fn set_web_dir(folder: Option<PathBuf>) {
    *WEB_DIR.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = folder;
}

/// The server mod's folder: on the desktop `VERA20K_SERVER_MOD` when it names
/// an existing folder by a full path, read once; in the browser the folder its
/// page named (`set_web_dir`).
pub(crate) fn dir() -> Option<PathBuf> {
    if cfg!(target_arch = "wasm32") {
        return WEB_DIR
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
    }
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        let value = std::env::var_os(ENV)?;
        let folder = PathBuf::from(value);
        if folder.is_absolute() && folder.is_dir() {
            log::info!("YuriNET server mod: {}", folder.display());
            Some(folder)
        } else {
            log::warn!(
                "{ENV} is {}, which is no folder; playing without the server mod",
                folder.display()
            );
            None
        }
    })
    .clone()
}

/// The menu style the server mod names, which shows over the player's pick.
/// Read once for each folder: the launcher changes the server mod only before
/// it starts the game.
pub(crate) fn menu_style() -> Option<MenuStyleChoice> {
    static STYLE: Mutex<Option<(PathBuf, Option<MenuStyleChoice>)>> = Mutex::new(None);
    let folder = dir()?;
    let mut cached = STYLE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, style)) = cached.as_ref().filter(|(read, _)| *read == folder) {
        return style.clone();
    }
    let style = menu_style_in(&folder);
    *cached = Some((folder, style.clone()));
    style
}

/// The style `[Menu] Style=` in `folder`'s `mod.ini` names: a built-in
/// style by its name, or a folder under `menus/` that holds a `menu.ini`
/// (then the style it starts from). None without one, or for a name that is
/// neither, which is logged.
pub(crate) fn menu_style_in(folder: &Path) -> Option<MenuStyleChoice> {
    let file = folder.join(MOD_INI);
    if crate::util::file_system::metadata(&file).ok()?.len() > MAX_MOD_INI_BYTES {
        log::warn!(
            "{} is over {MAX_MOD_INI_BYTES} bytes, skipped",
            file.display()
        );
        return None;
    }
    let bytes = crate::util::file_system::read(&file).ok()?;
    let name = ini_value(&String::from_utf8_lossy(&bytes), "Menu", "Style")?;
    if let Some(style) = MenuStyle::choices()
        .into_iter()
        .find(|style| style.ini_value().eq_ignore_ascii_case(&name))
    {
        return Some(MenuStyleChoice {
            style,
            pack: String::new(),
        });
    }
    let layout = folder.join("menus").join(&name).join("menu.ini");
    let found = pack_name_ok(&name)
        .then(|| crate::util::file_system::read(&layout).ok())
        .flatten();
    let Some(layout) = found else {
        log::warn!(
            "The server mod's menu style {name:?} is no built-in style and no menus/{name}/menu.ini"
        );
        return None;
    };
    Some(MenuStyleChoice {
        style: StyleSpec::pack_heading(&layout).0,
        pack: name,
    })
}

/// `key`'s value in `[section]` of an INI text, trimmed, without a comment
/// after `;`; the first one, as the game reads keys. None when empty.
fn ini_value(text: &str, section: &str, key: &str) -> Option<String> {
    let mut inside = false;
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        if let Some(name) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            inside = name.trim().eq_ignore_ascii_case(section);
            continue;
        }
        if !inside {
            continue;
        }
        if let Some((name, value)) = line.split_once('=')
            && name.trim().eq_ignore_ascii_case(key)
        {
            let value = value.trim();
            return (!value.is_empty()).then(|| value.to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder under the system's temporary one, removed when dropped.
    struct TempFolder(PathBuf);

    impl TempFolder {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let folder =
                std::env::temp_dir().join(format!("vera20k-server-mod-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn server_mod(mod_ini: &str) -> TempFolder {
        let dir = TempFolder::new();
        std::fs::write(dir.path().join(MOD_INI), mod_ini).unwrap();
        dir
    }

    #[test]
    fn the_server_mod_names_a_built_in_style_or_one_of_its_own() {
        let built_in = server_mod("[Menu]\nStyle=radar ; the radar\n");
        assert_eq!(
            menu_style_in(built_in.path()),
            Some(MenuStyleChoice {
                style: MenuStyle::Radar,
                pack: String::new()
            })
        );

        let own = server_mod("; YuriNET\n[Other]\nStyle=Modern\n[Menu]\nStyle = YuriNET\n");
        let folder = own.path().join("menus").join("YuriNET");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("menu.ini"), "[Style]\nBase=Radar\n").unwrap();
        assert_eq!(
            menu_style_in(own.path()),
            Some(MenuStyleChoice {
                style: MenuStyle::Radar,
                pack: "YuriNET".into()
            })
        );
    }

    #[test]
    fn a_style_the_server_mod_does_not_hold_names_nothing() {
        for ini in [
            "[Menu]\nStyle=Missing\n",
            "[Menu]\nStyle=../escape\n",
            "[Menu]\nStyle=\n",
            "[Other]\nStyle=Modern\n",
        ] {
            assert_eq!(menu_style_in(server_mod(ini).path()), None, "{ini}");
        }
        assert_eq!(menu_style_in(TempFolder::new().path()), None);
    }
}
