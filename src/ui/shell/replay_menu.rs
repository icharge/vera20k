//! The middle of a replay's pause menu, which a match leaves empty: what is
//! being watched, the replay's keys and its options, and on Load Replay the
//! list of replays. The button column, title and status line are the pause
//! menu's own ([`super::pause_menu::PauseMenuTemplate::Replay`]).

use vera20k_gui::{NodeKind, NodeSpec, Prop, Rgba, Value};

use super::geom::{RectPx, ShellAlign};

/// "Replay paused at 06:24", and the match it belongs to.
pub const PAUSED_AT: u16 = 0x7FC0;
pub const MATCH: u16 = 0x7FC1;
pub const KEYS_TITLE: u16 = 0x7FC2;
pub const OPTIONS_TITLE: u16 = 0x7FC3;
pub const BAR_CAPTION: u16 = 0x7FC4;
pub const SPEED_CAPTION: u16 = 0x7FC5;
/// The dark boxes behind the head, the keys and the options.
pub const BOXES: [u16; 3] = [0x7FC6, 0x7FC7, 0x7FC8];

/// The options that are on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayCheck {
    HideControls,
    TeamColours,
    SuperweaponTimers,
}

impl ReplayCheck {
    pub const ALL: [Self; 3] = [
        Self::HideControls,
        Self::TeamColours,
        Self::SuperweaponTimers,
    ];

    pub const fn id(self) -> u16 {
        0x7FD0 + self as u16
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::HideControls => "VERA:ReplayHideControls",
            Self::TeamColours => "VERA:ReplayTeamColours",
            Self::SuperweaponTimers => "VERA:ReplaySuperweaponTimers",
        }
    }

    const fn help(self) -> &'static str {
        match self {
            Self::HideControls => "VERA:ReplayHideControlsHelp",
            Self::TeamColours => "VERA:ReplayTeamColoursHelp",
            Self::SuperweaponTimers => "VERA:ReplaySuperweaponTimersHelp",
        }
    }
}

/// The two replay bars, in the order the host lists them.
pub const BARS: [u16; 2] = [0x7FD4, 0x7FD5];
pub const BAR_LABELS: [&str; 2] = ["VERA:ReplayBarCompact", "VERA:ReplayBarLarge"];
const BAR_HELP: [&str; 2] = ["VERA:ReplayBarCompactHelp", "VERA:ReplayBarLargeHelp"];
/// The opening speeds, slowest first.
pub const SPEEDS: [u16; 6] = [0x7FD8, 0x7FD9, 0x7FDA, 0x7FDB, 0x7FDC, 0x7FDD];

/// A replay's keys and what they do.
pub const KEYS: [(&str, &str); 13] = [
    ("Space", "VERA:ReplayKeyPlay"),
    ("-  =", "VERA:ReplayKeySpeed"),
    (",  .", "VERA:ReplayKeyFrame"),
    ("[  ]", "VERA:ReplayKeyShortJump"),
    ("PgUp  PgDn", "VERA:ReplayKeyLongJump"),
    ("Home  End", "VERA:ReplayKeyEnds"),
    ("", "VERA:ReplayKeyDrag"),
    ("0", "VERA:ReplayKeyWholeMap"),
    ("1 - 8", "VERA:ReplayKeyPlayer"),
    ("Tab", "VERA:ReplayKeyNextView"),
    ("Alt+T", "VERA:ReplayTeamColours"),
    ("Ctrl+Alt+T", "VERA:ReplaySuperweaponTimers"),
    ("Esc", "VERA:ReplayKeyMenu"),
];
/// The row without a key of its own: the mouse drags the timeline.
pub const DRAG: &str = "VERA:ReplayKeyMouse";
const KEY: u16 = 0x7FE0;
const KEY_TEXT: u16 = 0x7FF0;

/// The key row that control `id` belongs to; `true` for its key.
pub fn key_row(id: u16) -> Option<(usize, bool)> {
    let row = |first: u16| {
        let row = usize::from(id.checked_sub(first)?);
        (row < KEYS.len()).then_some(row)
    };
    row(KEY)
        .map(|row| (row, true))
        .or_else(|| row(KEY_TEXT).map(|row| (row, false)))
}

/// Load Replay's list, its column headings and the line under it.
pub const LIST: u16 = 0x7FB0;
pub const HEADINGS: [u16; 4] = [0x7FB1, 0x7FB2, 0x7FB3, 0x7FB4];
pub const HEADING_LABELS: [&str; 4] = [
    "VERA:ReplayDate",
    "VERA:ReplayType",
    "VERA:ReplayMap",
    "VERA:ReplayLength",
];
pub const NOTICE: u16 = 0x7FB5;

/// The heading colour of the game's own dialogs.
const YELLOW: Rgba = Rgba(0xFF, 0xE8, 0x4A, 0xFF);

/// What the middle of the menu holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayPage {
    Menu,
    List,
}

impl ReplayPage {
    /// The page's controls, first the ones that lie under others.
    pub fn ids(self) -> Vec<u16> {
        match self {
            Self::Menu => BOXES
                .into_iter()
                .chain([PAUSED_AT, MATCH, KEYS_TITLE, OPTIONS_TITLE])
                .chain((0..KEYS.len() as u16).flat_map(|row| [KEY + row, KEY_TEXT + row]))
                .chain(ReplayCheck::ALL.map(ReplayCheck::id))
                .chain([BAR_CAPTION, SPEED_CAPTION])
                .chain(BARS)
                .chain(SPEEDS)
                .collect(),
            Self::List => [LIST].into_iter().chain(HEADINGS).chain([NOTICE]).collect(),
        }
    }

    pub fn nodes(self) -> impl Iterator<Item = NodeSpec> {
        self.ids().into_iter().map(node)
    }
}

/// The four column headings.
pub fn heading_nodes() -> impl Iterator<Item = NodeSpec> {
    HEADINGS.into_iter().map(node)
}

fn node(id: u16) -> NodeSpec {
    let new = |kind| NodeSpec::new(kind).id(id.into());
    if let Some(check) = ReplayCheck::ALL.into_iter().find(|check| check.id() == id) {
        return new(NodeKind::Checkbox).tooltip(check.help());
    }
    if let Some(bar) = BARS.iter().position(|bar| *bar == id) {
        return new(NodeKind::Button).tooltip(BAR_HELP[bar]);
    }
    if SPEEDS.contains(&id) {
        return new(NodeKind::Button).tooltip("VERA:ReplayOpeningSpeedHelp");
    }
    if let Some(heading) = HEADINGS.iter().position(|of| *of == id) {
        return new(NodeKind::Text).label(HEADING_LABELS[heading]);
    }
    let align = |align: ShellAlign| Value::Int(i32::from(align.0));
    match id {
        LIST => new(NodeKind::List)
            .with(Prop::RowCount, Value::Int(0))
            .with(Prop::WheelStep, Value::Int(1)),
        KEYS_TITLE | OPTIONS_TITLE => new(NodeKind::Text).with(Prop::Color, Value::Rgba(YELLOW)),
        _ if matches!(key_row(id), Some((_, true))) => {
            new(NodeKind::Text).with(Prop::Color, Value::Rgba(YELLOW))
        }
        MATCH | NOTICE => new(NodeKind::Text).with(Prop::Align, align(ShellAlign::NONE)),
        _ => new(NodeKind::Text),
    }
}

/// Text lines and buttons are this high, with the gaps between them.
const LINE: i32 = 20;
const ROW: i32 = 24;
const PAD: i32 = 14;
/// The page as drawn on an 856 by 736 battlefield, its size at 1024x768.
const PAGE: [i32; 2] = [784, 486];

/// Control `id`'s place on `page`, over the `field` left of the button
/// column and above the status line. None hides it.
pub fn rect(page: ReplayPage, field: RectPx, id: u16) -> Option<RectPx> {
    // The margin gives way before the page does.
    let margin = match field.w {
        ..560 => 8,
        560..800 => 16,
        _ => 36,
    };
    let page_w = (field.w - 2 * margin).min(PAGE[0]);
    let page_h = (field.h - 2 * margin).min(PAGE[1]);
    let left = field.x + margin + (field.w - 2 * margin - page_w) / 2;
    let top = field.y + margin + ((field.h - 736) / 2).max(0);
    let page_rect = RectPx::new(left, top, page_w, page_h);
    match page {
        ReplayPage::Menu => menu_rect(page_rect, id),
        ReplayPage::List => list_rect(page_rect, id),
    }
}

fn menu_rect(page: RectPx, id: u16) -> Option<RectPx> {
    let head_h = if page.h < PAGE[1] { 48 } else { 58 };
    let gap = if page.w < PAGE[0] { 10 } else { 16 };
    let head = RectPx::new(page.x, page.y, page.w, head_h);
    let y = page.y + head_h + gap;
    let h = page.h - head_h - gap;
    // The keys leave where there is no room for two columns; they work.
    let keys_w = if page.w < 560 {
        0
    } else {
        (page.w - gap) * 60 / 100
    };
    let keys = RectPx::new(page.x, y, keys_w, h);
    let options_x = page.x + if keys_w > 0 { keys_w + gap } else { 0 };
    let options = RectPx::new(options_x, y, page.x + page.w - options_x, h);
    let line = |area: RectPx, y: i32| RectPx::new(area.x + PAD, area.y + y, area.w - 2 * PAD, LINE);
    let slot = |ids: &[u16], y: i32, gap: i32| {
        let index = ids.iter().position(|of| *of == id)? as i32;
        let row = line(options, y);
        let count = ids.len() as i32;
        let start = |index: i32| index * (row.w + gap) / count;
        let w = start(index + 1) - start(index) - gap;
        Some(RectPx::new(row.x + start(index), row.y, w, 23))
    };
    if let Some((row, key)) = key_row(id) {
        let row_h = ((h - 40) / KEYS.len() as i32).min(ROW + 2);
        let at = line(keys, 36 + row as i32 * row_h);
        let key_w = 92;
        let rect = match key {
            true => RectPx { w: key_w, ..at },
            false => RectPx::new(at.x + key_w, at.y, at.w - key_w, at.h),
        };
        return (keys_w > 0).then_some(rect);
    }
    if let Some(check) = ReplayCheck::ALL.iter().position(|check| check.id() == id) {
        return Some(line(options, 38 + check as i32 * 28));
    }
    match id {
        PAUSED_AT => Some(line(head, 5)),
        MATCH => Some(line(head, head_h - LINE - 3)),
        KEYS_TITLE => (keys_w > 0).then(|| line(keys, 9)),
        OPTIONS_TITLE => Some(line(options, 9)),
        BAR_CAPTION => Some(line(options, 130)),
        SPEED_CAPTION => Some(line(options, 192)),
        _ if id == BOXES[0] => Some(head),
        _ if id == BOXES[1] => (keys_w > 0).then_some(keys),
        _ if id == BOXES[2] => Some(options),
        _ => slot(&BARS, 153, 6).or_else(|| slot(&SPEEDS, 215, 3)),
    }
}

/// The list's columns, in hundredths of its width: date, type, map, length
/// and the word beside the replay that is being watched.
const COLUMNS: [i32; 6] = [0, 24, 38, 71, 82, 100];

/// Column `index`'s start and width in a list row `w` wide.
pub fn column(index: usize, w: i32) -> (i32, i32) {
    column_of(&COLUMNS, index, w)
}

/// [`column`] in a table with its own `columns`.
pub fn column_of(columns: &[i32], index: usize, w: i32) -> (i32, i32) {
    let x = |index: usize| 6 + columns[index] * (w - 12) / 100;
    (x(index), x(index + 1) - x(index) - 4)
}

fn list_rect(page: RectPx, id: u16) -> Option<RectPx> {
    let list = RectPx::new(page.x, page.y + LINE + 4, page.w, page.h - 2 * (LINE + 4));
    match id {
        LIST => Some(list),
        NOTICE => Some(RectPx::new(page.x, list.y + list.h + 4, page.w, LINE)),
        _ => {
            let heading = HEADINGS.iter().position(|of| *of == id)?;
            let (x, w) = column(heading, list.w);
            Some(RectPx::new(page.x + x, page.y, w, LINE))
        }
    }
}

#[cfg(all(test, tests_ui))]
mod tests {
    use super::*;

    /// 1920x1080, 1024x768, 800x600 and 640x480 less the button column and
    /// the status line.
    const FIELDS: [[i32; 2]; 4] = [[1752, 1048], [856, 736], [632, 568], [472, 448]];

    fn inside(outer: RectPx, inner: RectPx) -> bool {
        inner.x >= outer.x
            && inner.y >= outer.y
            && inner.x + inner.w <= outer.x + outer.w
            && inner.y + inner.h <= outer.y + outer.h
            && inner.w > 0
            && inner.h > 0
    }

    #[test]
    fn every_control_fits_and_no_two_that_take_a_click_meet() {
        for [w, h] in FIELDS {
            let field = RectPx::new(0, 0, w, h);
            for page in [ReplayPage::Menu, ReplayPage::List] {
                let placed: Vec<_> = page
                    .ids()
                    .into_iter()
                    .filter_map(|id| Some((id, rect(page, field, id)?)))
                    .collect();
                for (id, rect) in &placed {
                    assert!(inside(field, *rect), "{id:#x} at {w}x{h}: {rect:?}");
                }
                let shown: Vec<_> = placed
                    .iter()
                    .filter(|(id, _)| !BOXES.contains(id))
                    .collect();
                for (index, (a, first)) in shown.iter().enumerate() {
                    for (b, second) in &shown[index + 1..] {
                        let apart = first.x + first.w <= second.x
                            || second.x + second.w <= first.x
                            || first.y + first.h <= second.y
                            || second.y + second.h <= first.y;
                        assert!(apart, "{a:#x} and {b:#x} meet at {w}x{h}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_narrow_field_keeps_the_options_and_hides_the_keys() {
        let field = RectPx::new(0, 0, 472, 448);
        assert_eq!(rect(ReplayPage::Menu, field, KEYS_TITLE), None);
        assert_eq!(rect(ReplayPage::Menu, field, KEY), None);
        assert!(rect(ReplayPage::Menu, field, SPEEDS[5]).is_some());
    }

    #[test]
    fn no_two_controls_share_an_id() {
        let mut ids = ReplayPage::Menu.ids();
        ids.extend(ReplayPage::List.ids());
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count);
    }
}
