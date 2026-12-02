//! VERA: a menu style's own pictures (`[VERA] MenuStyle=`,
//! docs/menu-styles.md "Your own pictures"). A mod, or the player without
//! one, replaces any picture of the Modern or Radar style by putting a PNG
//! of the same name in `menus/<Style>/`: the YuriNET server mods' folders
//! (`app::server_mod`, the last-loaded first; they win over the player's mod)
//! are asked first, then
//! the selected mod's, then the settings folder beside `VERA.INI`, and the
//! picture built into the game stands where none has one.
//!
//! The folder may also hold a `menu.ini`, the style's layout written over the
//! built-in one (`ui::main_menu_shell::style_spec`): the mod's, or else the
//! player's. While the menu shows, the folders are looked at again about
//! once a second, so a saved picture or `menu.ini` shows without a restart.
//!
//! Presentation only: nothing here reaches the simulation or the rules
//! digest. Outside pictures never stop the menu: one that is missing, does
//! not decode, is over the client art limits
//! (`shell_ui_style_assets::read_client_png`) or has the wrong size is
//! logged and the next source is asked.

use std::path::{Path, PathBuf};

use image::RgbaImage;

use crate::ui::main_menu_shell::{MenuStyle, MenuStylePack, StyleSpec, pack_name_ok};

/// The folder of menu styles in a mod's folder and in the settings folder.
const FOLDER: &str = "menus";

/// The style's layout file in its folder.
const LAYOUT_FILE: &str = "menu.ini";
/// The largest `menu.ini` read; a larger one is skipped.
const MAX_LAYOUT_BYTES: u64 = 64 * 1024;
/// The most styles of a mod's or the player's own that Options lists.
const MAX_NAMED_STYLES: usize = 32;
/// How often the folders are looked at again, in milliseconds.
const RECHECK_MS: u64 = 1000;
/// Every file a style's folder may hold, for [`MenuPack::stamp`].
const FILES: [&str; 16] = [
    LAYOUT_FILE,
    "frame.png",
    "frame_grid.png",
    "panel.png",
    "button_normal.png",
    "button_hover.png",
    "button_pressed.png",
    "button_disabled.png",
    "map.png",
    "grid.png",
    "sweep.png",
    "blip.png",
    "pulse.png",
    "logo_yr.png",
    "logo_ra2.png",
    MODULE_FILE,
];
/// The style's own Wasm module in its folder (`frontend::menu_module`).
const MODULE_FILE: &str = "menu.wasm";
/// The largest `menu.wasm` read; a larger one is skipped.
const MAX_MODULE_BYTES: u64 = 8 * 1024 * 1024;

/// The size a replacement picture must have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PictureSize {
    /// This width and height: the size the style's layout says its slice
    /// lines are measured on (`[Frame] Size=`), or the size the radar's
    /// code places a layer by.
    Exactly(u32, u32),
    /// This width at any height (`[Panel] ArtWidth=`).
    Width(u32),
    /// This height at any width (`[Buttons] ArtHeight=`).
    Height(u32),
    /// The picture is fitted to its place whatever its size.
    Any,
}

impl PictureSize {
    /// Whether a `width` x `height` picture has this size; without it, the
    /// size it must have, as the log words it.
    pub(crate) fn takes(self, (width, height): (u32, u32)) -> Result<(), String> {
        let (ok, wanted) = match self {
            Self::Exactly(w, h) => ((width, height) == (w, h), format!("{w}x{h}")),
            Self::Width(w) => (width == w, format!("{w} wide")),
            Self::Height(h) => (height == h, format!("{h} high")),
            Self::Any => (true, String::new()),
        };
        if ok { Ok(()) } else { Err(wanted) }
    }
}

/// The size a style's own picture `name` must have under its layout `spec`:
/// the frame's and its grid's the `[Frame] Size=`, the panel's the `[Panel]
/// ArtWidth=`, a button's the `[Buttons] ArtHeight=`; the radar's layers the
/// size its code places them by; the map and the logos any. None for a name
/// no style reads. The art builders and `asset menu-check` both ask here.
pub(crate) fn picture_size(name: &str, spec: &StyleSpec) -> Option<PictureSize> {
    let px = |v: f32| v.round().clamp(1.0, 8192.0) as u32;
    Some(match name {
        "frame.png" | "frame_grid.png" => {
            PictureSize::Exactly(px(spec.frame.size.0), px(spec.frame.size.1))
        }
        "panel.png" => PictureSize::Width(px(spec.panel_art.width)),
        "button_normal.png" | "button_hover.png" | "button_pressed.png" | "button_disabled.png" => {
            PictureSize::Height(px(spec.button_art_height))
        }
        "grid.png" => PictureSize::Exactly(1920, 1080),
        "sweep.png" => PictureSize::Exactly(960, 540),
        "blip.png" | "pulse.png" => PictureSize::Exactly(128, 128),
        "map.png" | "logo_yr.png" | "logo_ra2.png" => PictureSize::Any,
        _ => return None,
    })
}

/// Where one style's pictures come from, in the order they are asked.
#[derive(Debug, Clone)]
pub(crate) struct MenuPack {
    /// The folder under `menus/`: a built-in style's name, or a style of
    /// a mod's or the player's own (`MenuStylePack::name`).
    style: String,
    /// YURINET: the server mods' folders, in the order they are asked
    /// (`app::server_mod::asked`).
    servers: Vec<PathBuf>,
    mod_dir: Option<PathBuf>,
    settings: Option<PathBuf>,
    /// The `menus/<style>` folders that exist: the server mod's, the mod's,
    /// then the settings folder's.
    folders: Vec<PathBuf>,
    /// What the folders held when they were last looked at ([`Self::stamp`]).
    stamp: u64,
    /// When that was, on the caller's millisecond clock.
    checked_ms: u64,
}

impl MenuPack {
    /// The styles of the YuriNET server mod's, the selected mod's and the player's own
    /// (`settings`, VERA.INI's folder): each folder under `menus/` whose
    /// name may be a style's (`pack_name_ok`) and that holds a `menu.ini`,
    /// the mod's before the player's of the same name, in name order. At
    /// most [`MAX_NAMED_STYLES`]; the rest are left out.
    pub(crate) fn named_styles(settings: Option<&Path>) -> Vec<MenuStylePack> {
        Self::named_styles_in(
            &crate::app::server_mod::asked(),
            crate::map::source::mod_dir(),
            settings,
        )
    }

    fn named_styles_in(
        servers: &[PathBuf],
        mod_dir: Option<&Path>,
        settings: Option<&Path>,
    ) -> Vec<MenuStylePack> {
        let mut found: Vec<MenuStylePack> = Vec::new();
        let roots = servers
            .iter()
            .map(PathBuf::as_path)
            .chain([mod_dir, settings].into_iter().flatten());
        for root in roots {
            let Ok(entries) = crate::util::file_system::read_dir(root.join(FOLDER)) else {
                continue;
            };
            let mut names: Vec<String> = entries
                .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                .filter(|name| pack_name_ok(name))
                .collect();
            names.sort_by_key(|name| name.to_ascii_lowercase());
            for name in names {
                if found
                    .iter()
                    .any(|pack| pack.name.eq_ignore_ascii_case(&name))
                {
                    continue;
                }
                let pack = Self::find_in(&name, &[], Some(root), None);
                let Some(file) = pack.layout_file() else {
                    continue;
                };
                let (base, label) = StyleSpec::pack_heading(&file);
                found.push(MenuStylePack {
                    label: label.unwrap_or_else(|| name.clone()),
                    name,
                    base,
                });
            }
        }
        found.sort_by_key(|pack| pack.name.to_ascii_lowercase());
        found.truncate(MAX_NAMED_STYLES);
        found
    }

    /// `current` for `style` (`MenuStyle::ini_value`, or a named style's
    /// folder) with the selected mod
    /// and `settings`, VERA.INI's folder, at `now_ms` on any millisecond
    /// clock. Looks the folders up again when one of the three changed and
    /// about once a second besides, and says whether what they hold is
    /// different, for the layout and art made from the old files to be
    /// made again.
    pub(crate) fn ensure(
        current: &mut Option<Self>,
        style: &str,
        settings: Option<&Path>,
        now_ms: u64,
    ) -> bool {
        let mod_dir = crate::map::source::mod_dir();
        let servers = crate::app::server_mod::asked();
        let same = current.as_ref().is_some_and(|pack| {
            pack.style == style
                && pack.servers == servers
                && pack.mod_dir.as_deref() == mod_dir
                && pack.settings.as_deref() == settings
        });
        if let Some(pack) = current.as_mut().filter(|_| same) {
            if now_ms.wrapping_sub(pack.checked_ms) < RECHECK_MS {
                return false;
            }
            pack.checked_ms = now_ms;
        }
        let mut found = Self::find_in(style, &servers, mod_dir, settings);
        found.checked_ms = now_ms;
        let changed = !same
            || current
                .as_ref()
                .is_none_or(|pack| pack.folders != found.folders || pack.stamp != found.stamp);
        if changed {
            *current = Some(found);
        }
        changed
    }

    /// The style's own picture `name` where a folder has one that decodes;
    /// nothing built in stands behind it. For a picture that is fitted to
    /// its place at any size, and that the game shows another way without
    /// one (the logo).
    pub(crate) fn own_picture(&self, name: &str) -> Option<RgbaImage> {
        self.folders.iter().find_map(|folder| {
            let path = folder.join(name);
            crate::util::file_system::is_file(&path)
                .then(|| crate::render::shell_ui_style_assets::read_client_png(&path))
                .flatten()
        })
    }

    /// The style's own `menu.ini`: the first folder's that has one of a
    /// sensible size. None without one, which leaves the built-in layout.
    pub(crate) fn layout_file(&self) -> Option<Vec<u8>> {
        self.folders.iter().find_map(|folder| {
            let path = folder.join(LAYOUT_FILE);
            let len = crate::util::file_system::metadata(&path).ok()?.len();
            if len > MAX_LAYOUT_BYTES {
                log::warn!(
                    "{} is over {MAX_LAYOUT_BYTES} bytes, skipped",
                    path.display()
                );
                return None;
            }
            crate::util::file_system::read(&path)
                .map_err(|error| log::warn!("Could not read {}: {error}", path.display()))
                .ok()
        })
    }

    /// The style's own `menu.wasm`: the first folder's that has one of a
    /// sensible size. None without one.
    pub(crate) fn module_file(&self) -> Option<Vec<u8>> {
        self.folders.iter().find_map(|folder| {
            let path = folder.join(MODULE_FILE);
            let len = crate::util::file_system::metadata(&path).ok()?.len();
            if len > MAX_MODULE_BYTES {
                log::warn!(
                    "{} is over {MAX_MODULE_BYTES} bytes, skipped",
                    path.display()
                );
                return None;
            }
            crate::util::file_system::read(&path)
                .map_err(|error| log::warn!("Could not read {}: {error}", path.display()))
                .ok()
        })
    }

    /// The folder's name under `menus/`: what a style's module's storage
    /// is kept under.
    pub(crate) fn name(&self) -> &str {
        &self.style
    }

    /// Where Edit Style saves this style's layout: the `menu.ini` in use
    /// (the first folder's that has one), or else a new one in the
    /// player's own folder under `settings`. None when there is nowhere to
    /// write: no settings folder, or a name that is no folder's.
    pub(crate) fn layout_target(&self, settings: Option<&Path>) -> Option<PathBuf> {
        let in_use = self
            .folders
            .iter()
            .map(|folder| folder.join(LAYOUT_FILE))
            .find(|path| crate::util::file_system::is_file(path));
        // YURINET: the server mod's copy belongs to the launcher, which
        // replaces it with the server's: there is nowhere to save over it.
        if let Some(path) = &in_use
            && self.servers.iter().any(|server| path.starts_with(server))
        {
            return None;
        }
        let named = pack_name_ok(&self.style)
            || MenuStyle::choices()
                .iter()
                .any(|built_in| built_in.ini_value() == self.style);
        in_use.or_else(|| {
            settings
                .filter(|_| named)
                .map(|root| root.join(FOLDER).join(&self.style).join(LAYOUT_FILE))
        })
    }

    /// What `folders` hold now: each known file's length and time of
    /// writing, hashed. Equal stamps mean nothing a style reads changed.
    fn stamp(folders: &[PathBuf]) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for folder in folders {
            for name in FILES {
                let Ok(metadata) = crate::util::file_system::metadata(folder.join(name)) else {
                    continue;
                };
                (name, metadata.len()).hash(&mut hasher);
                if let Ok(written) = metadata.modified() {
                    format!("{written:?}").hash(&mut hasher);
                }
            }
        }
        hasher.finish()
    }

    #[cfg(test)]
    fn find(style: &str, mod_dir: Option<&Path>, settings: Option<&Path>) -> Self {
        Self::find_in(style, &[], mod_dir, settings)
    }

    fn find_in(
        style: &str,
        servers: &[PathBuf],
        mod_dir: Option<&Path>,
        settings: Option<&Path>,
    ) -> Self {
        // A name from a settings file is used only if it can be nothing
        // but a folder under `menus/`.
        let named = pack_name_ok(style)
            || MenuStyle::choices()
                .iter()
                .any(|built_in| built_in.ini_value() == style);
        let folders = servers
            .iter()
            .map(PathBuf::as_path)
            .chain([mod_dir, settings].into_iter().flatten())
            .filter(|_| named)
            .map(|root| root.join(FOLDER).join(style))
            // The browser's files are the page's own: ask the host access.
            .filter(|folder| crate::util::file_system::is_dir(folder))
            .collect::<Vec<_>>();
        Self {
            style: style.to_owned(),
            servers: servers.to_vec(),
            mod_dir: mod_dir.map(Path::to_path_buf),
            settings: settings.map(Path::to_path_buf),
            stamp: Self::stamp(&folders),
            checked_ms: 0,
            folders,
        }
    }

    /// The style's picture `name`: the first folder's that can be used, or
    /// else `built_in`, the PNG compiled into the game. A folder's picture
    /// that cannot be used is logged and named in `notes`. `name` is one of the
    /// style's own file names, never a path from outside.
    pub(crate) fn picture(
        &self,
        name: &str,
        built_in: &[u8],
        size: PictureSize,
        notes: &mut Vec<String>,
    ) -> Option<RgbaImage> {
        let built_in = image::load_from_memory_with_format(built_in, image::ImageFormat::Png)
            .map_err(|error| {
                log::warn!("Could not decode the {} menu's {name}: {error}", self.style)
            })
            .ok()?
            .into_rgba8();
        // What the folder's own picture could not be used for, in a few
        // words for the menu to show (`notes`), once each.
        let mut note = |text: String| {
            if !notes.contains(&text) {
                notes.push(text);
            }
        };
        let own = self.folders.iter().find_map(|folder| {
            let path = folder.join(name);
            if !crate::util::file_system::is_file(&path) {
                return None;
            }
            let Some(picture) = crate::render::shell_ui_style_assets::read_client_png(&path)
            else {
                note(format!("{name} could not be read"));
                return None;
            };
            if let Err(wanted) = size.takes(picture.dimensions()) {
                note(format!(
                    "{name} is {}x{}, must be {wanted}",
                    picture.width(),
                    picture.height()
                ));
                log::warn!(
                    "{} is {}x{}; the {} menu's {name} must be {wanted}, so the built-in one is used",
                    path.display(),
                    picture.width(),
                    picture.height(),
                    self.style,
                );
                return None;
            }
            Some(picture)
        });
        Some(own.unwrap_or(built_in))
    }
}

#[cfg(all(test, tests_render_a_r))]
mod tests {
    use super::*;

    fn png(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
        let image = RgbaImage::from_pixel(width, height, image::Rgba(rgba));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image
            .write_to(&mut bytes, image::ImageFormat::Png)
            .expect("a PNG encodes");
        bytes.into_inner()
    }

    /// A folder under the system's temporary one, removed when dropped.
    struct TempFolder(PathBuf);

    impl TempFolder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir()
                .join(format!("vera20k-menu-pack-{name}-{}", std::process::id()));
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

    fn put(root: &Path, style: &str, name: &str, bytes: &[u8]) {
        let folder = root.join(FOLDER).join(style);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(name), bytes).unwrap();
    }

    #[test]
    fn the_mods_picture_comes_before_the_players_and_the_built_in_one_last() {
        let (mod_dir, settings) = (TempFolder::new("mod"), TempFolder::new("settings"));
        let built_in = png(4, 2, [1, 1, 1, 255]);
        put(
            mod_dir.path(),
            "Modern",
            "frame.png",
            &png(4, 2, [9, 0, 0, 255]),
        );
        put(
            settings.path(),
            "Modern",
            "frame.png",
            &png(4, 2, [0, 9, 0, 255]),
        );
        put(
            settings.path(),
            "Modern",
            "panel.png",
            &png(4, 2, [0, 0, 9, 255]),
        );
        let pack = MenuPack::find("Modern", Some(mod_dir.path()), Some(settings.path()));
        let mut notes = Vec::new();
        let mut first = |name: &str| {
            pack.picture(name, &built_in, PictureSize::Exactly(4, 2), &mut notes)
                .unwrap()
                .get_pixel(0, 0)
                .0
        };
        assert_eq!(first("frame.png"), [9, 0, 0, 255]);
        // File by file: the mod has no panel, so the player's stands.
        assert_eq!(first("panel.png"), [0, 0, 9, 255]);
        assert_eq!(first("button_normal.png"), [1, 1, 1, 255]);
        // Another style's folder is not this one's.
        let radar = MenuPack::find("Radar", Some(mod_dir.path()), Some(settings.path()));
        assert!(radar.folders.is_empty());
    }

    #[test]
    fn the_server_mods_picture_and_layout_win_over_the_players_mod() {
        let (server, mod_dir, settings) = (
            TempFolder::new("server"),
            TempFolder::new("server-mod-player"),
            TempFolder::new("server-settings"),
        );
        let built_in = png(4, 2, [1, 1, 1, 255]);
        put(
            server.path(),
            "Modern",
            "frame.png",
            &png(4, 2, [7, 0, 0, 255]),
        );
        put(
            server.path(),
            "Modern",
            LAYOUT_FILE,
            b"[Panel]
Width=300
",
        );
        put(
            mod_dir.path(),
            "Modern",
            "frame.png",
            &png(4, 2, [9, 0, 0, 255]),
        );
        put(
            mod_dir.path(),
            "Modern",
            "panel.png",
            &png(4, 2, [0, 9, 0, 255]),
        );
        put(
            mod_dir.path(),
            "Modern",
            LAYOUT_FILE,
            b"[Panel]
Width=200
",
        );
        let pack = MenuPack::find_in(
            "Modern",
            &[server.path().to_path_buf()],
            Some(mod_dir.path()),
            Some(settings.path()),
        );
        let mut notes = Vec::new();
        let mut first = |name: &str| {
            pack.picture(name, &built_in, PictureSize::Exactly(4, 2), &mut notes)
                .unwrap()
                .get_pixel(0, 0)
                .0
        };
        assert_eq!(first("frame.png"), [7, 0, 0, 255]);
        // File by file: the server mod has no panel, so the player's mod's stands.
        assert_eq!(first("panel.png"), [0, 9, 0, 255]);
        assert_eq!(
            pack.layout_file().as_deref(),
            Some(
                &b"[Panel]
Width=300
"[..]
            )
        );
        // Edit Style never saves over the launcher's copy of the server mod.
        assert_eq!(pack.layout_target(Some(settings.path())), None);
        // The server mod's own styles are listed with the others.
        put(
            server.path(),
            "YuriNET",
            LAYOUT_FILE,
            b"[Style]
Base=Radar
",
        );
        let names: Vec<_> =
            MenuPack::named_styles_in(&[server.path().to_path_buf()], Some(mod_dir.path()), None)
                .into_iter()
                .map(|pack| (pack.name, pack.base))
                .collect();
        assert_eq!(names, [("YuriNET".to_owned(), MenuStyle::Radar)]);
    }

    #[test]
    fn a_picture_of_the_wrong_size_or_no_picture_at_all_leaves_the_built_in_one() {
        let settings = TempFolder::new("sizes");
        let built_in = png(4, 2, [1, 1, 1, 255]);
        put(
            settings.path(),
            "Modern",
            "frame.png",
            &png(8, 2, [9, 0, 0, 255]),
        );
        put(settings.path(), "Modern", "panel.png", b"not a picture");
        let pack = MenuPack::find("Modern", None, Some(settings.path()));
        let mut notes = Vec::new();
        for name in ["frame.png", "panel.png", "frame.png"] {
            let picture = pack
                .picture(name, &built_in, PictureSize::Exactly(4, 2), &mut notes)
                .unwrap();
            assert_eq!(picture.get_pixel(0, 0).0, [1, 1, 1, 255], "{name}");
        }
        // Each refusal is named for the menu to show, once.
        assert_eq!(
            notes,
            [
                "frame.png is 8x2, must be 4x2",
                "panel.png could not be read"
            ]
        );
        // A size the style's layout names is the one that counts.
        let named = pack.picture(
            "frame.png",
            &built_in,
            PictureSize::Exactly(8, 2),
            &mut notes,
        );
        assert_eq!(named.unwrap().dimensions(), (8, 2));
        let high = pack.picture("frame.png", &built_in, PictureSize::Height(3), &mut notes);
        assert_eq!(high.unwrap().dimensions(), (4, 2));
        // Where the picture is fitted to its place, any size is taken.
        let any = pack
            .picture("frame.png", &built_in, PictureSize::Any, &mut notes)
            .unwrap();
        assert_eq!(notes.len(), 3, "{notes:?}");
        // The size each name must have comes from the style's layout.
        let modern = StyleSpec::of(MenuStyle::Modern);
        assert_eq!(
            picture_size("frame.png", modern),
            Some(PictureSize::Exactly(1672, 941))
        );
        assert_eq!(
            picture_size("panel.png", modern),
            Some(PictureSize::Width(842))
        );
        assert_eq!(
            picture_size("button_hover.png", modern),
            Some(PictureSize::Height(160))
        );
        assert_eq!(picture_size("map.png", modern), Some(PictureSize::Any));
        assert_eq!(picture_size("notes.txt", modern), None);
        assert_eq!(any.dimensions(), (8, 2));
    }

    #[test]
    fn the_mods_menu_ini_comes_first_and_a_saved_file_changes_the_stamp() {
        let (mod_dir, settings) = (TempFolder::new("ini-mod"), TempFolder::new("ini-settings"));
        put(
            settings.path(),
            "Modern",
            LAYOUT_FILE,
            b"[Panel]
Width=300
",
        );
        let find = || MenuPack::find("Modern", Some(mod_dir.path()), Some(settings.path()));
        let before = find();
        assert_eq!(
            before.layout_file().as_deref(),
            Some(
                &b"[Panel]
Width=300
"[..]
            )
        );
        // Nothing saved: the same stamp, so nothing is made again.
        assert_eq!(find().stamp, before.stamp);
        put(
            mod_dir.path(),
            "Modern",
            LAYOUT_FILE,
            b"[Panel]
Width=420
",
        );
        let after = find();
        assert_ne!(after.stamp, before.stamp);
        assert_eq!(
            after.layout_file().as_deref(),
            Some(
                &b"[Panel]
Width=420
"[..]
            )
        );
        // A picture with nothing built in behind it: the folder's or none.
        assert!(after.own_picture("logo_yr.png").is_none());
        put(
            settings.path(),
            "Modern",
            "logo_yr.png",
            &png(6, 3, [7, 7, 7, 255]),
        );
        assert_eq!(
            find().own_picture("logo_yr.png").unwrap().dimensions(),
            (6, 3)
        );
        // A file far too large for a layout is skipped for the next one.
        put(
            mod_dir.path(),
            "Modern",
            LAYOUT_FILE,
            &vec![b';'; MAX_LAYOUT_BYTES as usize + 1],
        );
        assert_eq!(
            find().layout_file().as_deref(),
            Some(
                &b"[Panel]
Width=300
"[..]
            )
        );
    }

    #[test]
    fn a_folder_with_a_menu_ini_is_a_style_of_its_own_and_the_mods_comes_first() {
        let (mod_dir, settings) = (TempFolder::new("named-mod"), TempFolder::new("named-own"));
        put(
            mod_dir.path(),
            "Steel",
            LAYOUT_FILE,
            b"[Style]\nBase=Radar\nName=Blue steel\n",
        );
        put(
            settings.path(),
            "Steel",
            LAYOUT_FILE,
            b"[Style]\nName=The player's\n",
        );
        put(
            settings.path(),
            "Amber",
            LAYOUT_FILE,
            b"[Panel]\nWidth=300\n",
        );
        // Not styles: a built-in style's own folder, and one with no file.
        put(
            settings.path(),
            "Modern",
            LAYOUT_FILE,
            b"[Panel]\nWidth=300\n",
        );
        put(
            settings.path(),
            "Empty",
            "panel.png",
            &png(4, 2, [1, 1, 1, 255]),
        );
        let found = MenuPack::named_styles_in(&[], Some(mod_dir.path()), Some(settings.path()));
        let rows: Vec<_> = found
            .iter()
            .map(|pack| (pack.name.as_str(), pack.base, pack.label.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                ("Amber", MenuStyle::Modern, "Amber"),
                ("Steel", MenuStyle::Radar, "Blue steel"),
            ]
        );
        // A name that could leave the folder finds nothing to read.
        assert!(
            MenuPack::find("..", Some(mod_dir.path()), None)
                .folders
                .is_empty()
        );
        assert_eq!(
            MenuPack::find("Steel", Some(mod_dir.path()), None)
                .folders
                .len(),
            1
        );
    }
}
