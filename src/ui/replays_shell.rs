//! VERA's Replays page: the recorded matches in a table, over Watch Replay
//! and Back.

use crate::ui::movies_credits_shell::{MOVIE_LIST_PROMPT, MovieListLayout};
use crate::ui::shell::descriptor::DialogResourceId;
use crate::ui::shell::geom::RectPx;
use crate::ui::shell::menu_page::{self, MenuPageButtonSpec, MenuPageSpec};
use crate::ui::shell::replay_menu;
use vera20k_gui::shell::list::ROW_HEIGHT;

pub const DIALOG: DialogResourceId = DialogResourceId(0x7FA2);
pub const WATCH: u16 = 0x0745;
pub const BACK: u16 = 0x0686;

pub const PAGE: MenuPageSpec = MenuPageSpec {
    dialog: DIALOG,
    title_key: "VERA:Replays",
    stacked: &[MenuPageButtonSpec::new(
        WATCH,
        122,
        "VERA:WatchReplay",
        "VERA:WatchReplayHelp",
    )],
    back: MenuPageButtonSpec::new(BACK, 346, "GUI:Back", "STT:MsnDltButtonBack"),
};

/// The column headings, and the words where there is no replay.
pub const HEADINGS: [u16; 4] = replay_menu::HEADINGS;
pub const EMPTY: u16 = MOVIE_LIST_PROMPT;

/// The columns, in hundredths of the list: date, type, map and length.
const COLUMNS: [i32; 5] = [0, 27, 42, 85, 100];

pub fn nodes() -> vera20k_gui::NodeSpec {
    let page = crate::ui::movies_credits_shell::list_nodes(&PAGE, "VERA:NoRecentReplays");
    replay_menu::heading_nodes().fold(page, vera20k_gui::NodeSpec::child)
}

/// The list fills the page's picture, which is smaller below 800 pixels.
pub fn compute_layout(screen_w: u32, screen_h: u32) -> MovieListLayout {
    let (x, w, rows) = match screen_w {
        0..800 => (20, 432, 15),
        _ => (40, 552, 19),
    };
    MovieListLayout {
        page: menu_page::compute_layout(&PAGE, screen_w, screen_h),
        list: RectPx::new(x, 100, w, rows * ROW_HEIGHT),
        prompt: RectPx::new(x, 73, w, 24),
    }
}

/// [`compute_layout`] beside a wide page's docked panel.
pub fn compute_wide_layout(screen_w: u32, screen_h: u32) -> Option<MovieListLayout> {
    let page = menu_page::compute_wide_layout(&PAGE, screen_w, screen_h)?;
    let authored = compute_layout(800, 600);
    Some(MovieListLayout {
        list: page.wide_content(authored.list),
        prompt: page.wide_content(authored.prompt),
        page,
    })
}

/// Column `index`'s start and width in a row `w` authored pixels wide.
pub fn column(index: usize, w: i32) -> (i32, i32) {
    replay_menu::column_of(&COLUMNS, index, w)
}

/// Where control `id` of [`nodes`] sits.
pub fn rect_of(layout: &MovieListLayout, id: u16) -> Option<RectPx> {
    let Some(heading) = HEADINGS.iter().position(|of| *of == id) else {
        return layout.rect_of(id);
    };
    Some(layout.page.scale.derive_rect(layout.list, |list| {
        let (x, w) = column(heading, list.w);
        RectPx::new(list.x + x, list.y - ROW_HEIGHT - 2, w, ROW_HEIGHT)
    }))
}

#[cfg(all(test, tests_ui))]
mod tests {
    use super::*;

    #[test]
    fn the_table_keeps_to_the_picture_left_of_the_buttons() {
        for (w, h) in [(640, 480), (800, 600), (1024, 768)] {
            let layout = compute_layout(w, h);
            let watch = layout.page.button_rect(WATCH).unwrap();
            assert!(layout.list.x + layout.list.w <= watch.x, "{w}x{h}");
            assert!(layout.list.y + layout.list.h < h as i32 - 32, "{w}x{h}");
        }
        for (w, h) in [(1280, 720), (1920, 1080), (3440, 1440)] {
            let layout = compute_wide_layout(w, h).unwrap();
            let panel = layout.page.right_panel.top.x;
            assert!(layout.list.x >= 0 && layout.list.x + layout.list.w < panel, "{w}x{h}");
        }
    }

    #[test]
    fn a_heading_stands_over_its_column() {
        for layout in [compute_layout(800, 600), compute_wide_layout(1920, 1080).unwrap()] {
            let headings = HEADINGS.map(|id| rect_of(&layout, id).unwrap());
            for pair in headings.windows(2) {
                assert!(pair[0].x + pair[0].w <= pair[1].x);
            }
            assert!(headings[0].x >= layout.list.x);
            assert!(headings[0].y + headings[0].h <= layout.list.y);
            let last = headings[3];
            assert!(last.x + last.w <= layout.list.x + layout.list.w);
        }
    }
}
