//! `asset menu-check <folder>`: check a menu style's folder
//! (`menus/<Style>/`, docs/menu-styles.md) the way the game reads it, without
//! starting the game. It needs no retail install.
//!
//! The checks are the game's own: the layout is read by
//! `ui::main_menu_shell::StyleSpec`, each picture's size is the one
//! `render::menu_pack::picture_size` gives the art builders, and the buttons
//! are laid out by `ui::main_menu_shell::buttons_fit`. Prints one JSON object,
//! whose `ok` says whether the folder is sound and `problems` what is not,
//! and exits nonzero when it is not.
//!
//! The style's module (`menu.wasm`) is loaded as the menu loads it, without
//! being run, and every other PNG is taken as a picture the module may name:
//! any size, but it must decode within the client art limits.

use std::path::Path;

use crate::render::menu_pack::{MAX_MODULE_BYTES, MODULE_FILE, picture_size};
use crate::ui::main_menu_shell::{MenuStyle, StyleSpec, buttons_fit, pack_name_ok};

/// The style's layout file in its folder.
const LAYOUT_FILE: &str = "menu.ini";

/// Runs `menu-check`; `None` when `verb` is not it.
pub fn run(verb: &str, args: &[String]) -> Option<Result<serde_json::Value, String>> {
    Some(match (verb, args) {
        ("menu-check", [folder]) => check(Path::new(folder)),
        ("menu-check", _) => Err("wrong arguments; run `asset menu-check <folder>`".into()),
        _ => return None,
    })
}

fn check(folder: &Path) -> Result<serde_json::Value, String> {
    if !folder.is_dir() {
        return Err(format!("{}: not a folder", folder.display()));
    }
    let name = folder
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("{}: the folder's name is not text", folder.display()))?
        .to_owned();
    let mut problems: Vec<String> = Vec::new();

    // A built-in style's own folder restyles that style; any other is a
    // style of its own, which needs a name the game lists and a menu.ini.
    let built_in = [MenuStyle::Steel, MenuStyle::Radar]
        .into_iter()
        .find(|style| style.ini_value().eq_ignore_ascii_case(&name));
    let layout_path = folder.join(LAYOUT_FILE);
    let layout = layout_path
        .is_file()
        .then(|| std::fs::read(&layout_path).map_err(|e| format!("{}: {e}", layout_path.display())))
        .transpose()?;
    if built_in.is_none() {
        if !pack_name_ok(&name) {
            problems.push(format!(
                "the folder's name \"{name}\" is not one the game lists: use letters, digits, \
                 spaces, - and _, 32 at most, and not a built-in style's name"
            ));
        }
        if layout.is_none() {
            problems.push("no menu.ini: the game does not list this folder as a style".into());
        }
    }
    let heading = layout.as_deref().map(StyleSpec::pack_heading);
    let base = built_in.unwrap_or_else(|| heading.as_ref().map_or(MenuStyle::Steel, |h| h.0));
    let label = heading
        .and_then(|heading| heading.1)
        .unwrap_or_else(|| name.clone());

    let (spec, layout_problems) = StyleSpec::read_own(base, layout.as_deref().unwrap_or_default());
    problems.extend(
        layout_problems
            .iter()
            .map(|problem| format!("menu.ini {problem}")),
    );
    // One run of the tool: the layout lives as long as it does.
    let spec: &'static StyleSpec = Box::leak(Box::new(spec));
    problems.extend(buttons_fit(spec).map(|problem| format!("menu.ini: {problem}")));

    let mut pictures = Vec::new();
    let mut module = None;
    let mut entries: Vec<_> = std::fs::read_dir(folder)
        .map_err(|e| format!("{}: {e}", folder.display()))?
        .filter_map(Result::ok)
        .collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let Some(file) = path.file_name().and_then(|file| file.to_str()) else {
            continue;
        };
        if file.eq_ignore_ascii_case(LAYOUT_FILE) || !path.is_file() {
            continue;
        }
        if file.eq_ignore_ascii_case(MODULE_FILE) {
            module = Some(check_module(&path, &mut problems));
            continue;
        }
        // A built-in picture's replacement has the size the layout says; any
        // other PNG is one the module may show, at its own size.
        let is_png = file.to_ascii_lowercase().ends_with(".png");
        let size = match picture_size(file, spec) {
            Some(size) => size,
            None if is_png => crate::render::menu_pack::PictureSize::Any,
            None => {
                problems.push(format!("{file}: not a file a menu style reads"));
                continue;
            }
        };
        let module_picture = picture_size(file, spec).is_none();
        match crate::render::shell_ui_style_assets::read_client_png(&path) {
            None => problems.push(format!("{file} could not be read as a PNG picture")),
            Some(picture) => {
                if let Err(wanted) = size.takes(picture.dimensions()) {
                    problems.push(format!(
                        "{file} is {}x{}, must be {wanted}",
                        picture.width(),
                        picture.height()
                    ));
                }
                pictures.push(serde_json::json!({
                    "file": file,
                    "width": picture.width(),
                    "height": picture.height(),
                    "module_picture": module_picture,
                }));
            }
        }
    }

    // A folder that was checked is a report, sound or not (`ok`); the tool
    // exits nonzero on one that is not.
    Ok(serde_json::json!({
        "folder": folder.display().to_string(),
        "style": name,
        "base": base.ini_value(),
        "name_in_options": label,
        "pictures": pictures,
        "module": module,
        "ok": problems.is_empty(),
        "problems": problems,
    }))
}

/// `menu.wasm` loaded the way the menu loads it (`frontend::menu_module`),
/// without running it: its size, and whether it is a client module the
/// game takes. What is wrong goes into `problems`; the report says what was
/// looked at.
fn check_module(path: &Path, problems: &mut Vec<String>) -> serde_json::Value {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            problems.push(format!("{MODULE_FILE} could not be read: {error}"));
            return serde_json::json!({ "file": MODULE_FILE, "loads": false });
        }
    };
    if bytes.len() as u64 > MAX_MODULE_BYTES {
        problems.push(format!(
            "{MODULE_FILE} is over {} MB, so the game skips it",
            MAX_MODULE_BYTES / (1024 * 1024)
        ));
        return serde_json::json!({ "file": MODULE_FILE, "bytes": bytes.len(), "loads": false });
    }
    let loads = match vera20k_wasm_ext::ClientModule::load(&bytes, vera20k_wasm_ext::Limits::MOD) {
        Ok(_) => true,
        Err(error) => {
            problems.push(format!("{MODULE_FILE} does not load: {error}"));
            false
        }
    };
    serde_json::json!({ "file": MODULE_FILE, "bytes": bytes.len(), "loads": loads })
}

#[cfg(all(test, tests_asset_tools))]
mod tests {
    use super::*;

    fn folder(name: &str, files: &[(&str, &[u8])]) -> std::path::PathBuf {
        let root = std::env::temp_dir()
            .join(format!("vera20k-menu-check-{}", std::process::id()))
            .join(name);
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for (file, bytes) in files {
            std::fs::write(root.join(file), bytes).unwrap();
        }
        root
    }

    #[test]
    fn a_sound_style_passes_and_each_kind_of_mistake_is_named() {
        let good = folder(
            "Blue",
            &[(LAYOUT_FILE, b"[Style]\nBase=Radar\nName=Blue steel\n")],
        );
        let report = check(&good).expect("a menu.ini alone is a whole style");
        assert_eq!(report["ok"], true);
        assert_eq!(report["base"], "Radar");
        assert_eq!(report["name_in_options"], "Blue steel");

        // A key that takes no such value, a buttons' column whose right
        // edge is left of its left one, a file no style reads and a picture
        // that is none.
        let bad = folder(
            "Rust",
            &[
                (
                    LAYOUT_FILE,
                    b"[Panel]\nHold=Up\nColumn=700,100\n".as_slice(),
                ),
                ("notes.txt", b"hello"),
                ("panel.png", b"not a picture"),
            ],
        );
        let report = check(&bad).expect("a folder is always a report");
        assert_eq!(report["ok"], false);
        let problems = report["problems"].to_string();
        for part in [
            "[Panel] Hold=Up",
            "notes.txt: not a file",
            "panel.png could not be read",
            "does not fit its panel",
        ] {
            assert!(problems.contains(part), "{part}: {problems}");
        }
        // A module's own pictures and its menu.wasm are the style's files
        // too: a picture at any size, a module that must load.
        let mut badge = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(5, 7, image::Rgba([1, 2, 3, 255]))
            .write_to(&mut badge, image::ImageFormat::Png)
            .unwrap();
        let badge = badge.into_inner();
        let moduled = folder(
            "Green",
            &[
                (LAYOUT_FILE, b"[Style]\nBase=Steel\n".as_slice()),
                ("badge.png", &badge),
                ("broken.png", b"no"),
                (MODULE_FILE, b"\0asm not really"),
            ],
        );
        let report = check(&moduled).unwrap();
        let problems = report["problems"].to_string();
        assert!(!problems.contains("badge.png"), "{problems}");
        assert!(
            problems.contains("broken.png could not be read"),
            "{problems}"
        );
        assert!(problems.contains("menu.wasm does not load"), "{problems}");
        assert_eq!(report["module"]["loads"], false);
        assert!(
            report["pictures"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["file"] == "badge.png"
                    && p["module_picture"] == true
                    && p["width"] == 5)
        );
        // Not a style at all: a name the game would not list, and no file.
        let unnamed = folder("a.b", &[]);
        let problems = check(&unnamed).unwrap()["problems"].to_string();
        assert!(problems.contains("not one the game lists") && problems.contains("no menu.ini"));
    }
}
