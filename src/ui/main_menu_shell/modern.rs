//! VERA's Modern main menu (`MenuStyle::Modern`, docs/menu-styles.md): the
//! same `0xE2` buttons and actions, laid out as large captions down the
//! window's left over the battle behind the menu, with a card that describes
//! the button under the pointer.
//!
//! Only the rects differ from the retail dialog: the controller, the button
//! tree, the press sounds and every action are `0xE2`'s own.

use super::layout::{MainMenuButtonRect, MainMenuShellLayout, compute_widescreen_layout};
use super::state::{HAS_EDITION_SWITCH, MainMenuControlId};
use crate::ui::shell::geom::RectPx;

/// The height the layout is drawn for; every length below is in these units
/// and scales with the window's height.
const DESIGN_H: f32 = 720.0;

/// Where each part of the Modern main menu sits in the window.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ModernMenuRects {
    /// Window pixels per design unit.
    pub unit: f32,
    pub screen: RectPx,
    /// The shaded band behind the captions.
    pub shade: RectPx,
    /// The game's name and, under it, VERA's release.
    pub title: RectPx,
    pub subtitle: RectPx,
    /// The three large captions, top to bottom.
    pub big: Vec<(MainMenuControlId, RectPx)>,
    /// The small captions in a row under them; Exit last.
    pub small: Vec<(MainMenuControlId, RectPx)>,
    /// The card at the right that names the hovered button, when the window
    /// is wide enough to hold it beside the captions.
    pub card: Option<RectPx>,
    /// The bottom line: the active mod and what plays behind the menu.
    pub footer: RectPx,
}

/// The Modern main menu in a `screen_w`x`screen_h` window.
pub(crate) fn modern_menu_rects(screen_w: u32, screen_h: u32) -> ModernMenuRects {
    let (w, h) = (screen_w as i32, screen_h as i32);
    let unit = (h as f32 / DESIGN_H).max(0.5);
    let px = |value: f32| (value * unit).round() as i32;
    let margin = px(64.0);
    let big_w = px(440.0).min(w - 2 * margin).max(1);
    let big = [
        MainMenuControlId::SinglePlayer0x683,
        MainMenuControlId::WwOnline0x684,
        MainMenuControlId::Network0x578,
    ]
    .into_iter()
    .enumerate()
    .map(|(row, id)| {
        let y = px(150.0 + row as f32 * 70.0);
        (id, RectPx::new(margin, y, big_w, px(62.0)))
    })
    .collect::<Vec<_>>();
    let small_ids = [
        Some((MainMenuControlId::Options0x55c, 130.0)),
        Some((MainMenuControlId::MoviesAndCredits0x686, 220.0)),
        HAS_EDITION_SWITCH.then_some((MainMenuControlId::SwitchEdition, 220.0)),
        Some((MainMenuControlId::ExitGame0x3ee, 90.0)),
    ];
    let small_y = px(384.0);
    let mut x = margin;
    let small = small_ids
        .into_iter()
        .flatten()
        .map(|(id, width)| {
            let rect = RectPx::new(x, small_y, px(width), px(34.0));
            x += rect.w + px(18.0);
            (id, rect)
        })
        .collect();
    let card_w = px(380.0);
    let card_x = w - margin - card_w;
    let card = (card_x > margin + big_w + px(24.0))
        .then(|| RectPx::new(card_x, px(150.0), card_w, px(150.0)));
    ModernMenuRects {
        unit,
        screen: RectPx::new(0, 0, w, h),
        shade: RectPx::new(0, 0, (margin * 2 + big_w).min(w), h),
        title: RectPx::new(margin, px(40.0), big_w + px(200.0), px(52.0)),
        subtitle: RectPx::new(margin, px(96.0), big_w, px(22.0)),
        big,
        small,
        card,
        footer: RectPx::new(margin, h - px(46.0), (w - 2 * margin).max(1), px(22.0)),
    }
}

/// `0xE2` with the Modern menu's buttons. The other rects are Classic
/// widescreen's, so whatever reads them (the movie the menu plays when no
/// battle runs, a box opened over the menu) still finds a whole layout.
pub(crate) fn compute_modern_layout(screen_w: u32, screen_h: u32) -> MainMenuShellLayout {
    let rects = modern_menu_rects(screen_w, screen_h);
    let mut layout = compute_widescreen_layout(screen_w, screen_h);
    layout.buttons = rects
        .big
        .iter()
        .chain(&rects.small)
        .map(|&(id, rect)| MainMenuButtonRect { id, rect })
        .collect();
    layout
}

#[cfg(all(test, tests_ui))]
mod tests {
    use super::*;

    #[test]
    fn every_main_menu_button_has_a_place_and_exit_is_last() {
        let layout = compute_modern_layout(1280, 720);
        let ids: Vec<_> = layout.buttons.iter().map(|button| button.id).collect();
        assert_eq!(ids[0], MainMenuControlId::SinglePlayer0x683);
        assert_eq!(ids.last(), Some(&MainMenuControlId::ExitGame0x3ee));
        for id in [
            MainMenuControlId::WwOnline0x684,
            MainMenuControlId::Network0x578,
            MainMenuControlId::MoviesAndCredits0x686,
            MainMenuControlId::Options0x55c,
        ] {
            assert!(ids.contains(&id), "{id:?}");
        }
        for (a, b) in layout.buttons.iter().zip(layout.buttons.iter().skip(1)) {
            let (a, b) = (a.rect, b.rect);
            let apart =
                a.y + a.h <= b.y || b.y + b.h <= a.y || a.x + a.w <= b.x || b.x + b.w <= a.x;
            assert!(apart, "{a:?} overlaps {b:?}");
        }
    }

    #[test]
    fn the_card_gives_way_in_a_narrow_window() {
        assert!(modern_menu_rects(1280, 720).card.is_some());
        assert!(modern_menu_rects(800, 1000).card.is_none());
    }
}
