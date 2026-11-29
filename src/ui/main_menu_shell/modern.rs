//! VERA's Modern main menu (`MenuStyle::Modern`, docs/menu-styles.md), after
//! the shell of C&C Generals: the battle behind the menu fills the window,
//! with no movie frame and no lower strip, and the retail `0xE2` button
//! column stands at the window's right edge.
//!
//! Only the rects differ from Classic widescreen's dialog: the controller,
//! the button tree, the press sounds and every action are `0xE2`'s own.

use super::layout::{MainMenuShellLayout, compute_widescreen_layout};
use crate::ui::shell::geom::RectPx;

/// `0xE2` as Modern lays it out: Classic widescreen's column at the right
/// edge, the battle's window (`movie`) the whole window left of it, and no
/// lower strip.
pub(crate) fn compute_modern_layout(screen_w: u32, screen_h: u32) -> MainMenuShellLayout {
    let mut layout = compute_widescreen_layout(screen_w, screen_h);
    let column = layout.right_panel.top.x;
    layout.movie = RectPx::new(0, 0, column.max(0), screen_h as i32);
    layout.lower_strip = RectPx::new(0, layout.lower_strip.y, 0, layout.lower_strip.h);
    layout
}

#[cfg(all(test, tests_ui))]
mod tests {
    use super::*;

    #[test]
    fn the_battle_fills_the_window_left_of_the_column() {
        let layout = compute_modern_layout(1280, 720);
        assert_eq!(layout.movie.x, 0);
        assert_eq!(layout.movie.h, 720);
        assert_eq!(layout.movie.x + layout.movie.w, layout.right_panel.top.x);
        assert_eq!(layout.lower_strip.w, 0);
        // The buttons are Classic widescreen's.
        assert_eq!(layout.buttons, compute_widescreen_layout(1280, 720).buttons);
    }
}
