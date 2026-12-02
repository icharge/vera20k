//! YURINET: the YuriNET server mods (docs/server-mod.md), the layers over the
//! original game and under the player's own mod. The YuriNET server keeps
//! them as an ordered stack (its admin console manages it), each mod for both
//! editions or one. The YuriNET launcher keeps a copy up to date and hands the
//! game its folder in `VERA20K_SERVER_MOD`: a `stack.ini` there lists the
//! mods' folders in the order they load, with their editions:
//!
//! ```ini
//! [Stack]
//! 0=01-yurinet,
//! 1=02-ra2-look,ra2
//! ```
//!
//! A folder without `stack.ini` is one server mod. In the browser the game
//! page fetches and checks the mods itself (tools/wasm/host.js), imports each
//! as a mod folder and names them with `set_server_mods` (web.rs).
//!
//! A mod loaded later wins: for menu styles its `menus/<Style>/` folders are
//! asked first (`render::menu_pack`), all of them before the selected mod's and
//! the player's own, and the last one whose `mod.ini` names a style sets the
//! style that shows over the player's Options pick (kept for a game started
//! without the server mods):
//!
//! ```ini
//! ; mod.ini in a server mod's folder
//! [Menu]
//! Style=YuriNET ; a folder under menus/, or Modern, Radar, BattleTv, Classic
//! ```
//!
//! Presentation only, like every menu style: nothing here reaches the
//! simulation or the rules digest.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::ui::main_menu_shell::{MenuStyle, MenuStyleChoice, StyleSpec, pack_name_ok};

/// A server mod's own settings file.
const MOD_INI: &str = "mod.ini";
/// The largest `mod.ini` read; a larger one is skipped.
const MAX_MOD_INI_BYTES: u64 = 64 * 1024;

pub(crate) use crate::util::server_mods::asked;
#[cfg(test)]
use crate::util::server_mods::{StackMod, for_edition, stack_in};

/// The menu style the server mods name, which shows over the player's pick:
/// the last-loaded mod's that names one. Read once for each stack: the
/// launcher changes the server mods only before it starts the game.
pub(crate) fn menu_style() -> Option<MenuStyleChoice> {
    static STYLE: Mutex<Option<(Vec<PathBuf>, Option<MenuStyleChoice>)>> = Mutex::new(None);
    let folders = asked();
    if folders.is_empty() {
        return None;
    }
    let mut cached = STYLE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, style)) = cached.as_ref().filter(|(read, _)| *read == folders) {
        return style.clone();
    }
    let style = folders.iter().find_map(|folder| menu_style_in(folder));
    *cached = Some((folders, style.clone()));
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
    fn a_stack_lists_its_mods_in_order_with_their_editions() {
        let root = TempFolder::new();
        for name in ["01-base", "02-ra2-look", "03-gone-not"] {
            std::fs::create_dir_all(root.path().join(name)).unwrap();
        }
        std::fs::remove_dir(root.path().join("03-gone-not")).unwrap();
        std::fs::write(
            root.path().join("stack.ini"),
            "[Stack]
1=02-ra2-look,ra2
0=01-base,
2=03-gone-not,
3=../escape,
",
        )
        .unwrap();
        let stack = stack_in(root.path());
        assert_eq!(
            stack,
            [
                StackMod {
                    dir: root.path().join("01-base"),
                    games: vec![]
                },
                StackMod {
                    dir: root.path().join("02-ra2-look"),
                    games: vec!["ra2".into()]
                },
            ]
        );
        assert_eq!(for_edition(&stack, "ra2").len(), 2);
        assert_eq!(for_edition(&stack, "yr"), [root.path().join("01-base")]);
        // A folder without stack.ini is one server mod, for both editions.
        let single = TempFolder::new();
        assert_eq!(
            stack_in(single.path()),
            [StackMod {
                dir: single.path().to_path_buf(),
                games: vec![]
            }]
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
