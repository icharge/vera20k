//! VERA: a menu style's own pictures (`[VERA] MenuStyle=`,
//! docs/menu-styles.md "Your own pictures"). A mod, or the player without
//! one, replaces any picture of the Modern or Radar style by putting a PNG
//! of the same name in `menus/<Style>/`: the selected mod's folder is asked
//! first, then the settings folder beside `VERA.INI`, and the picture built
//! into the game stands where neither has one.
//!
//! Presentation only: nothing here reaches the simulation or the rules
//! digest. Outside pictures never stop the menu: one that is missing, does
//! not decode, is over the client art limits
//! (`shell_ui_style_assets::read_client_png`) or has the wrong size is
//! logged and the next source is asked.

use std::path::{Path, PathBuf};

use image::RgbaImage;

/// The folder of menu styles in a mod's folder and in the settings folder.
const FOLDER: &str = "menus";

/// Whether a replacement must keep the built-in picture's size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PictureSize {
    /// The style's slice lines and layout are measured on the built-in
    /// picture, so a replacement of another size is refused.
    AsBuiltIn,
    /// The picture is fitted to its place whatever its size.
    Any,
}

/// Where one style's pictures come from, in the order they are asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MenuPack {
    style: &'static str,
    mod_dir: Option<PathBuf>,
    settings: Option<PathBuf>,
    /// The `menus/<style>` folders that exist: the mod's, then the
    /// settings folder's.
    folders: Vec<PathBuf>,
}

impl MenuPack {
    /// `current` for `style` (`MenuStyle::ini_value`) with the selected mod
    /// and `settings`, VERA.INI's folder. Looks the folders up again only
    /// when one of the three changed, and says so, for the art built from
    /// the old ones to be dropped.
    pub(crate) fn ensure(
        current: &mut Option<Self>,
        style: &'static str,
        settings: Option<&Path>,
    ) -> bool {
        let mod_dir = crate::map::source::mod_dir();
        let same = current.as_ref().is_some_and(|pack| {
            pack.style == style
                && pack.mod_dir.as_deref() == mod_dir
                && pack.settings.as_deref() == settings
        });
        if !same {
            *current = Some(Self::find(style, mod_dir, settings));
        }
        !same
    }

    fn find(style: &'static str, mod_dir: Option<&Path>, settings: Option<&Path>) -> Self {
        let folders = [mod_dir, settings]
            .into_iter()
            .flatten()
            .map(|root| root.join(FOLDER).join(style))
            // The browser's files are the page's own: ask the host access.
            .filter(|folder| crate::util::file_system::is_dir(folder))
            .collect();
        Self {
            style,
            mod_dir: mod_dir.map(Path::to_path_buf),
            settings: settings.map(Path::to_path_buf),
            folders,
        }
    }

    /// The style's picture `name`: the first folder's that can be used, or
    /// else `built_in`, the PNG compiled into the game. `name` is one of the
    /// style's own file names, never a path from outside.
    pub(crate) fn picture(
        &self,
        name: &str,
        built_in: &[u8],
        size: PictureSize,
    ) -> Option<RgbaImage> {
        let built_in = image::load_from_memory_with_format(built_in, image::ImageFormat::Png)
            .map_err(|error| {
                log::warn!("Could not decode the {} menu's {name}: {error}", self.style)
            })
            .ok()?
            .into_rgba8();
        let own = self.folders.iter().find_map(|folder| {
            let path = folder.join(name);
            if !crate::util::file_system::is_file(&path) {
                return None;
            }
            let picture = crate::render::shell_ui_style_assets::read_client_png(&path)?;
            if size == PictureSize::AsBuiltIn && picture.dimensions() != built_in.dimensions() {
                log::warn!(
                    "{} is {}x{}; the {} menu's {name} must be {}x{}, so the built-in one is used",
                    path.display(),
                    picture.width(),
                    picture.height(),
                    self.style,
                    built_in.width(),
                    built_in.height(),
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
        let first = |name: &str| {
            pack.picture(name, &built_in, PictureSize::AsBuiltIn)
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
        for name in ["frame.png", "panel.png"] {
            let picture = pack
                .picture(name, &built_in, PictureSize::AsBuiltIn)
                .unwrap();
            assert_eq!(picture.get_pixel(0, 0).0, [1, 1, 1, 255], "{name}");
        }
        // Where the picture is fitted to its place, any size is taken.
        let any = pack
            .picture("frame.png", &built_in, PictureSize::Any)
            .unwrap();
        assert_eq!(any.dimensions(), (8, 2));
    }
}
