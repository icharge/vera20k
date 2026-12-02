//! VERA: Edit Style (docs/menu-styles.md, "Edit a style in the game"): on a
//! Modern or Radar main menu, F2 lets the player drag the menu panel and the
//! logo, and saves where they put them to the style's `menu.ini`.
//!
//! While an edit is under way the mouse only moves parts and the menu's
//! buttons take no input. Enter saves, R goes back to the built-in
//! placement, and Esc or F2 again ends without saving. What is tried lives
//! in `StyleSpec::set_edit` (plain numbers the layout reads); what is saved
//! is `[Panel] Hold=`, `X=`, `Y=` and `[Logo] X=`, `Y=`, written over the
//! file's other keys, which stay as they were.
//!
//! Presentation only: nothing here reaches the simulation or the rules
//! digest.

use std::path::Path;

use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

use crate::app::frontend::state::FrontendState;
use crate::ui::main_menu_shell::{
    MAIN_MENU_BUTTONS, PanelHold, Placement, StyleSpec, modern_panel_layout,
};
use crate::ui::shell::geom::RectPx;

/// How long the line that says where an edit was saved stays, in
/// milliseconds.
const SAVED_NOTE_MS: u64 = 6000;

/// What the player is dragging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Panel,
    Logo,
}

/// A drag under way: the part, where the pointer took it and the part's
/// offset then.
#[derive(Debug, Clone, Copy)]
struct Drag {
    part: Part,
    grab: (f32, f32),
    from: (f32, f32),
}

/// An edit under way: the placement as dragged so far.
#[derive(Debug)]
pub(crate) struct MenuEdit {
    placement: Placement,
    pointer: (f32, f32),
    drag: Option<Drag>,
}

fn contains(rect: RectPx, at: (f32, f32)) -> bool {
    at.0 >= rect.x as f32
        && at.1 >= rect.y as f32
        && at.0 < (rect.x + rect.w) as f32
        && at.1 < (rect.y + rect.h) as f32
}

/// The hold a panel whose middle stands at `centre_x` in a window `width`
/// wide is nearest: the window's left third, its middle or its right.
fn hold_at(centre_x: f32, width: f32) -> PanelHold {
    if centre_x < width / 3.0 {
        PanelHold::Left
    } else if centre_x > width * 2.0 / 3.0 {
        PanelHold::Right
    } else {
        PanelHold::Middle
    }
}

fn hold_word(hold: PanelHold) -> &'static str {
    match hold {
        PanelHold::Left => "Left",
        PanelHold::Middle => "Middle",
        PanelHold::Right => "Right",
    }
}

/// `file` (a `menu.ini`'s bytes, or none) with `placement` written into
/// it: the panel's hold and offset and the logo's offset, in whole design
/// pixels. Every other line of the file stays.
pub(crate) fn with_placement(file: &[u8], placement: Placement) -> Vec<u8> {
    let whole = |v: f32| format!("{}", v.round() as i32);
    let (px, py) = placement.panel_offset;
    let (lx, ly) = placement.logo_offset;
    let panel = crate::util::ini_writer::set_ini_values(
        file,
        "Panel",
        &[
            ("Hold", hold_word(placement.panel_hold)),
            ("X", &whole(px)),
            ("Y", &whole(py)),
        ],
    );
    crate::util::ini_writer::set_ini_values(&panel, "Logo", &[("X", &whole(lx)), ("Y", &whole(ly))])
}

/// End an edit without saving.
fn cancel(frontend: &mut FrontendState) {
    frontend.menu_edit = None;
    StyleSpec::set_edit(None);
}

/// Save the edit to the style's `menu.ini` and end it. The line the menu
/// then shows says where it went, or that it could not be written.
fn save(frontend: &mut FrontendState, settings: Option<&Path>, now_ms: u64) {
    let Some(edit) = frontend.menu_edit.take() else {
        return;
    };
    let target = frontend
        .menu_pack
        .as_ref()
        .and_then(|pack| pack.layout_target(settings));
    let written = target.as_ref().map(|path| {
        let old = crate::util::file_system::read(path).unwrap_or_default();
        if let Some(folder) = path.parent() {
            crate::util::file_system::create_dir_all(folder)?;
        }
        crate::util::file_system::write(path, with_placement(&old, edit.placement))
    });
    let note = match (target, written) {
        (Some(path), Some(Ok(()))) => {
            log::info!("Edit Style saved to {}", path.display());
            crate::i18n::tr_fill("VERA:MenuEditSaved", &[("path", &path.display())])
        }
        (path, result) => {
            log::warn!("Edit Style could not save to {path:?}: {result:?}");
            crate::i18n::tr("VERA:MenuEditFailed")
        }
    };
    frontend.menu_edit_note = Some((note, now_ms + SAVED_NOTE_MS));
    // The saved file is the style's layout from the next frame: look at
    // the folder again at once, then drop what was being tried.
    frontend.menu_pack = None;
    StyleSpec::set_edit(None);
}

/// A window event while the Modern or Radar main menu shows: F2 starts or
/// ends an edit, and during one the mouse and keys are the edit's (returns
/// `true`: the event goes nowhere else). `window` is the window's size in
/// the pixels the menu is laid out in.
pub(crate) fn takes_event(
    frontend: &mut FrontendState,
    window: (u32, u32),
    settings: Option<&Path>,
    event: &WindowEvent,
    now_ms: u64,
) -> bool {
    let on_menu =
        super::modern_intro::active(frontend) && !super::modern_intro::hides_menu(frontend);
    if !on_menu {
        if frontend.menu_edit.is_some() {
            cancel(frontend);
        }
        return false;
    }
    let style = frontend.menu_style;
    let pressed = |code: KeyCode| {
        matches!(
            event,
            WindowEvent::KeyboardInput { event: key, .. }
                if key.state == ElementState::Pressed
                    && !key.repeat
                    && key.physical_key == PhysicalKey::Code(code)
        )
    };
    if pressed(KeyCode::F2) {
        if frontend.menu_edit.is_some() {
            cancel(frontend);
        } else {
            let placement = StyleSpec::of(style).own_placement();
            StyleSpec::set_edit(Some(placement));
            frontend.menu_edit = Some(MenuEdit {
                placement,
                pointer: (0.0, 0.0),
                drag: None,
            });
            frontend.menu_edit_note = None;
        }
        return true;
    }
    if frontend.menu_edit.is_none() {
        return false;
    }
    if pressed(KeyCode::Escape) {
        cancel(frontend);
        return true;
    }
    if pressed(KeyCode::Enter) || pressed(KeyCode::NumpadEnter) {
        save(frontend, settings, now_ms);
        return true;
    }
    let layout_now =
        || modern_panel_layout(window.0 as i32, window.1 as i32, MAIN_MENU_BUTTONS, style);
    let logo_rect = frontend.modern_logo.map(|glide| glide.rect());
    let Some(edit) = frontend.menu_edit.as_mut() else {
        return false;
    };
    if pressed(KeyCode::KeyR) {
        edit.placement = StyleSpec::built_in(style).own_placement();
        edit.drag = None;
        StyleSpec::set_edit(Some(edit.placement));
        return true;
    }
    match event {
        WindowEvent::CursorMoved { position, .. } => {
            edit.pointer = (position.x as f32, position.y as f32);
            if let Some(drag) = edit.drag {
                let unit = layout_now().unit.max(0.01);
                let moved = (
                    drag.from.0 + (edit.pointer.0 - drag.grab.0) / unit,
                    drag.from.1 + (edit.pointer.1 - drag.grab.1) / unit,
                );
                match drag.part {
                    Part::Panel => edit.placement.panel_offset = moved,
                    Part::Logo => edit.placement.logo_offset = moved,
                }
                StyleSpec::set_edit(Some(edit.placement));
            }
            true
        }
        WindowEvent::MouseInput {
            state: ElementState::Pressed,
            button: MouseButton::Left,
            ..
        } => {
            let layout = layout_now();
            // The logo stands over the panel's head in some styles: it is
            // asked first.
            let part = if logo_rect.is_some_and(|rect| contains(rect, edit.pointer)) {
                Some((Part::Logo, edit.placement.logo_offset))
            } else if contains(layout.panel, edit.pointer) {
                Some((Part::Panel, edit.placement.panel_offset))
            } else {
                None
            };
            edit.drag = part.map(|(part, from)| Drag {
                part,
                grab: edit.pointer,
                from,
            });
            true
        }
        WindowEvent::MouseInput {
            state: ElementState::Released,
            button: MouseButton::Left,
            ..
        } => {
            if edit
                .drag
                .take()
                .is_some_and(|drag| drag.part == Part::Panel)
            {
                // The panel holds to the third of the window it was left
                // in, its offset measured from there, so it keeps its
                // place in a window of another size.
                let at = layout_now();
                let centre = at.panel.x as f32 + at.panel.w as f32 / 2.0;
                edit.placement.panel_hold = hold_at(centre, at.screen.w.max(1) as f32);
                edit.placement.panel_offset = (0.0, 0.0);
                StyleSpec::set_edit(Some(edit.placement));
                let base = layout_now();
                let unit = base.unit.max(0.01);
                edit.placement.panel_offset = (
                    (at.panel.x - base.panel.x) as f32 / unit,
                    (at.panel.y - base.panel.y) as f32 / unit,
                );
                StyleSpec::set_edit(Some(edit.placement));
            }
            true
        }
        WindowEvent::MouseInput { .. }
        | WindowEvent::MouseWheel { .. }
        | WindowEvent::KeyboardInput { .. } => true,
        _ => false,
    }
}

/// The line the menu shows for Edit Style: how to use it while an edit is
/// under way, or for a few seconds after one where it was saved.
pub(crate) fn line(frontend: &FrontendState, now_ms: u64) -> Option<String> {
    if frontend.menu_edit.is_some() {
        return Some(crate::i18n::tr("VERA:MenuEditHelp"));
    }
    frontend
        .menu_edit_note
        .as_ref()
        .filter(|(_, until)| now_ms < *until)
        .map(|(note, _)| note.clone())
}

#[cfg(all(test, tests_app_frontend))]
mod tests {
    use super::*;

    #[test]
    fn a_saved_placement_is_written_over_the_files_other_keys() {
        let placement = Placement {
            panel_hold: PanelHold::Left,
            panel_offset: (-12.4, 30.6),
            logo_offset: (0.0, -8.0),
        };
        let file = with_placement(
            b"[Style]\nName=Blue steel\n\n[Panel]\nWidth=320\nHold=Right\n",
            placement,
        );
        let ini = crate::rules::ini_parser::IniFile::from_bytes(&file).unwrap();
        // What the game then reads is what was dragged, in whole pixels,
        // with the keys the file had kept.
        let (spec, problems) = StyleSpec::read(&[&ini]);
        assert_eq!(problems, []);
        assert_eq!(
            (spec.panel_hold, spec.panel_offset, spec.logo_offset),
            (PanelHold::Left, (-12.0, 31.0), (0.0, -8.0))
        );
        assert_eq!(spec.panel_width, 320.0);
        assert_eq!(
            StyleSpec::pack_heading(&file).1.as_deref(),
            Some("Blue steel")
        );
    }

    #[test]
    fn a_panel_holds_to_the_third_of_the_window_it_is_left_in() {
        assert_eq!(hold_at(200.0, 1600.0), PanelHold::Left);
        assert_eq!(hold_at(800.0, 1600.0), PanelHold::Middle);
        assert_eq!(hold_at(1300.0, 1600.0), PanelHold::Right);
    }
}
