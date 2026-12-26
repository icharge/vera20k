//! Where the replay bar's timeline, buttons, view names and clock stand, for
//! drawing and the pointer alike.
//!
//! The compact bar keeps all of it inside the original command bar; the large
//! one puts a button on each of its tiles and the rest in a panel over the
//! battlefield. A layout without a command bar gets the compact one in a
//! panel. All sizes are frame pixels.

use super::replay_controls::{ReplayButton, ReplayTime};
use crate::app::match_runtime::replay_options::ReplayBarStyle;
use crate::sim::replay::{ReplayEvent, ReplayEventKind};
use crate::ui::shell::geom::RectPx;

/// The open command bar's place: from its first tile to its right cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandStrip {
    pub area: RectPx,
    pub tile: i32,
    pub tiles: i32,
}

/// What a bar is laid out from.
#[derive(Clone, Copy, Debug)]
pub struct ReplayBarSpace<'a> {
    pub style: ReplayBarStyle,
    pub battlefield: RectPx,
    pub strip: Option<CommandStrip>,
    pub font_height: i32,
    /// The widest clock.
    pub clock: i32,
    /// How wide each view's name is, the whole map's first, and the one shown.
    pub names: &'a [i32],
    pub view: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayBar {
    /// The dark panel over the battlefield.
    pub panel: Option<RectPx>,
    /// The part of the command bar that this bar fills.
    pub strip: Option<RectPx>,
    pub line: RectPx,
    grab: RectPx,
    pub buttons: Vec<(RectPx, ReplayButton)>,
    /// The large bar's names, each with its number in the list of views.
    pub views: Vec<(RectPx, usize)>,
    pub clock: RectPx,
    /// Whole pixels of a picture's pixel.
    pub scale: i32,
    /// The view button also has the view's name.
    pub names_view: bool,
}

use ReplayButton::{
    Back, BackShort, End, Faster, Forward, ForwardShort, Next, NextSpeed, NextView, PlayPause,
    Previous, Slower, Start,
};

/// Every button, left to right.
const BUTTONS: [ReplayButton; 13] = [
    Start,
    Back,
    BackShort,
    Previous,
    PlayPause,
    Next,
    ForwardShort,
    Forward,
    End,
    Slower,
    NextSpeed,
    Faster,
    NextView,
];

/// What a narrow bar leaves out, first to last. Every key works anyway.
const LEAVES: [&[ReplayButton]; 6] = [
    &[Start, End],
    &[Slower, Faster],
    &[Previous, Next],
    &[BackShort, ForwardShort],
    &[NextView],
    &[Back, Forward],
];

/// How far a panel stays from the battlefield's sides and bottom.
const PANEL_MARGIN: [i32; 2] = [18, 21];
const PANEL_WIDTH: i32 = 820;
/// Room beside a name on its button.
const NAME_PAD: i32 = 18;

/// The buttons left after `steps` of [`LEAVES`].
fn left_after(steps: usize) -> impl Iterator<Item = ReplayButton> {
    BUTTONS
        .into_iter()
        .filter(move |button| !LEAVES[..steps].iter().any(|out| out.contains(button)))
}

impl ReplayBar {
    pub fn new(space: ReplayBarSpace<'_>) -> Option<Self> {
        if let Some(strip) = space.strip {
            if space.style == ReplayBarStyle::Large
                && let Some(bar) = Self::large(space, strip)
            {
                return Some(bar);
            }
            if let Some(bar) = Self::compact(space, strip.area, false) {
                return Some(bar);
            }
        }
        let height = (space.font_height + 16).max(32);
        Self::compact(space, panel_area(space.battlefield, height)?, true)
    }

    /// The timeline over one row of buttons, all inside `area`.
    fn compact(space: ReplayBarSpace<'_>, area: RectPx, panel: bool) -> Option<Self> {
        // The command bar is 32 pixels high at the sidebar's normal size.
        let sized = |pixels: i32| {
            if panel { pixels } else { pixels * area.h / 32 }
        };
        let width = |button, named: bool| {
            sized(match button {
                Slower | Faster => 32,
                NextSpeed => 42,
                NextView if named => 0,
                _ => 44,
            }) + if button == NextView && named {
                // The eye, then the name.
                let name = space.names.get(space.view).copied().unwrap_or(0);
                (sized(30) + name + NAME_PAD).max(sized(126))
            } else {
                0
            }
        };
        let room = area.w - space.clock - sized(12);
        let fits = |steps, named| {
            left_after(steps).map(|button| width(button, named)).sum::<i32>() <= room
        };
        let (steps, names_view) = if fits(0, true) {
            (0, true)
        } else {
            ((0..=LEAVES.len()).find(|&steps| fits(steps, false))?, false)
        };
        let row = area.y + sized(12);
        let row_height = area.y + area.h - sized(1) - row;
        let mut next = area.x;
        let buttons = left_after(steps)
            .map(|button| {
                let place = RectPx::new(next, row, width(button, names_view), row_height);
                next += place.w;
                (place, button)
            })
            .collect();
        let edge = sized(4);
        Some(Self {
            panel: panel.then_some(area),
            strip: (!panel).then_some(area),
            line: RectPx::new(area.x + edge, area.y + sized(5), area.w - 2 * edge, sized(4)),
            grab: RectPx::new(area.x, area.y, area.w, row - area.y),
            buttons,
            views: Vec::new(),
            clock: RectPx::new(
                area.x + area.w - space.clock - sized(6),
                row,
                space.clock,
                row_height,
            ),
            scale: (sized(32) / 32).max(1),
            names_view,
        })
    }

    /// A button on each tile of the command bar; names, clock and timeline in
    /// a panel over the battlefield.
    fn large(space: ReplayBarSpace<'_>, strip: CommandStrip) -> Option<Self> {
        let steps =
            (0..=LEAVES.len()).find(|&steps| left_after(steps).count() as i32 <= strip.tiles)?;
        let row = (space.font_height + 6).max(22);
        let area = panel_area(space.battlefield, row + 24)?;
        let clock = RectPx::new(
            area.x + area.w - space.clock - 10,
            area.y + 3,
            space.clock,
            row,
        );
        let mut next = area.x + 5;
        let mut views: Vec<_> = space
            .names
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let place = RectPx::new(next, area.y + 3, name + NAME_PAD, row);
                next += place.w + 3;
                (place, index)
            })
            .collect();
        // Too many players for one row: only the view shown.
        if next + 9 > clock.x {
            views.retain(|&(_, index)| index == space.view);
            if let Some((place, _)) = views.first_mut() {
                place.x = area.x + 5;
                if place.x + place.w + 9 > clock.x {
                    views.clear();
                }
            }
        }
        Some(Self {
            panel: Some(area),
            strip: Some(strip.area),
            line: RectPx::new(area.x + 10, area.y + area.h - 12, area.w - 20, 4),
            grab: RectPx::new(area.x, area.y + row + 3, area.w, area.h - row - 3),
            buttons: left_after(steps)
                .zip(0..)
                .map(|(button, tile)| {
                    let x = strip.area.x + tile * strip.tile;
                    (RectPx::new(x, strip.area.y, strip.tile, strip.area.h), button)
                })
                .collect(),
            views,
            clock,
            scale: (strip.area.h / 32).max(1),
            names_view: false,
        })
    }

    pub fn x_at(&self, index: usize, total: usize) -> i32 {
        self.line.x + (self.line.w as u64 * index.min(total) as u64 / total.max(1) as u64) as i32
    }

    fn index(&self, x: i32, total: usize) -> usize {
        let span = self.line.w.max(1) as u64;
        let offset = x.saturating_sub(self.line.x).clamp(0, self.line.w) as u64;
        ((offset * total as u64 + span / 2) / span) as usize
    }

    /// Round the minute marker back to its exact recording boundary.
    /// Otherwise pixel quantization can land just before the marker and
    /// force a needless minute of simulation.
    pub fn pointer_index(&self, x: i32, time: ReplayTime) -> usize {
        let record = self.index(x, time.total);
        let interval = time.rate.max(1) * 60;
        let minute = (record + interval / 2) / interval * interval;
        if minute > 0
            && minute < time.total
            && record < time.total
            && self.x_at(minute, time.total).abs_diff(x) <= 1
            && self.x_at(interval, time.total) - self.line.x >= 6
        {
            minute
        } else {
            record
        }
    }

    /// How far an event's mark reaches to each side of its place on the line.
    pub fn mark_reach(&self) -> i32 {
        3 * self.scale
    }

    /// Where a battle's stretch ends: it reaches out from under a mark at
    /// its start.
    pub fn battle_end(&self, event: &ReplayEvent, total: usize) -> i32 {
        let shortest = self.x_at(event.first, total) + 4 * self.mark_reach();
        self.x_at(event.last, total).max(shortest)
    }

    /// The number of the event whose mark is under a point of the timeline:
    /// the nearest one, the later where two share a place, and a battle only
    /// where no other is.
    pub fn event_at<'a>(
        &self,
        x: i32,
        events: impl Iterator<Item = &'a ReplayEvent>,
        total: usize,
    ) -> Option<usize> {
        let reach = self.mark_reach();
        let away = |event: &ReplayEvent| {
            let first = self.x_at(event.first, total);
            if matches!(event.kind, ReplayEventKind::Battle { .. }) {
                let last = self.battle_end(event, total);
                // Behind every mark.
                (x - x.clamp(first, last)).abs() + reach + 1
            } else {
                match (x - first).abs() {
                    away if away > reach => i32::MAX,
                    away => away,
                }
            }
        };
        events
            .map(away)
            .enumerate()
            .filter(|&(_, away)| away <= 2 * reach)
            .min_by_key(|&(index, away)| (away, std::cmp::Reverse(index)))
            .map(|(index, _)| index)
    }

    /// The parts of the screen that the bar covers.
    pub fn areas(&self) -> impl Iterator<Item = RectPx> {
        [self.panel, self.strip].into_iter().flatten()
    }

    /// The top of the box over the line with the time under the pointer.
    pub fn time_box_top(&self, font_height: i32) -> i32 {
        let over = self.panel.map_or(self.line.y, |panel| panel.y.min(self.line.y));
        over - font_height - 12
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.areas().any(|area| area.contains(x, y))
    }

    pub fn on_timeline(&self, x: i32, y: i32) -> bool {
        self.grab.contains(x, y)
    }

    /// The button or the view's name at a point.
    pub fn button_at(&self, x: i32, y: i32) -> Option<ReplayButton> {
        self.places()
            .find(|(place, _)| place.contains(x, y))
            .map(|(_, button)| button)
    }

    /// Everything to press but the timeline.
    pub fn places(&self) -> impl Iterator<Item = (RectPx, ReplayButton)> + '_ {
        let views = self
            .views
            .iter()
            .map(|&(place, view)| (place, ReplayButton::View(view)));
        self.buttons.iter().copied().chain(views)
    }
}

/// A panel `height` pixels high over the battlefield's bottom.
fn panel_area(battlefield: RectPx, height: i32) -> Option<RectPx> {
    let width = (battlefield.w - 2 * PANEL_MARGIN[0]).min(PANEL_WIDTH);
    if width < 292 || battlefield.h < height + 42 {
        return None;
    }
    Some(RectPx::new(
        battlefield.x + (battlefield.w - width) / 2,
        battlefield.y + battlefield.h - height - PANEL_MARGIN[1],
        width,
        height,
    ))
}

#[cfg(all(test, tests_app_match))]
mod tests {
    use super::*;
    use crate::app::match_runtime::frame_pacer::ReplaySpeed;

    const NAMES: [i32; 3] = [62, 24, 22];

    /// The command bar of a `width` pixel wide screen at the sidebar's normal
    /// size, or `size` percent of it.
    fn space(style: ReplayBarStyle, width: i32, size: i32) -> ReplayBarSpace<'static> {
        let bar = width - 168 * size / 100;
        let (cap, tile, height) = (28 * size / 100, 52 * size / 100, 32 * size / 100);
        ReplayBarSpace {
            style,
            battlefield: RectPx::new(0, 0, bar, 736),
            strip: Some(CommandStrip {
                area: RectPx::new(cap, 736, bar - 2 * cap, height),
                tile,
                tiles: (bar - 2 * cap) / tile,
            }),
            font_height: 16,
            clock: 92,
            names: &NAMES,
            view: 0,
        }
    }

    fn time(total: usize) -> ReplayTime {
        ReplayTime {
            position: 0,
            shown: 0,
            total,
            rate: 15,
            paused: true,
            speed: ReplaySpeed::Normal,
            seeking: false,
            dragging: false,
            can_seek: true,
            failed: false,
        }
    }

    #[test]
    fn timeline_minute_ticks_are_inverse_even_for_fractional_pixels() {
        for style in [ReplayBarStyle::Compact, ReplayBarStyle::Large] {
            let bar = ReplayBar::new(space(style, 1024, 100)).unwrap();
            let time = time(56_571);
            for index in (0..time.total).step_by(900) {
                let x = bar.x_at(index, time.total);
                assert_eq!(bar.pointer_index(x, time), index);
            }
            let end = bar.x_at(time.total, time.total);
            assert_eq!(bar.pointer_index(end, time), time.total);
        }
    }

    #[test]
    fn the_pointer_finds_the_nearest_mark_and_a_battle_behind_them() {
        let bar = ReplayBar::new(space(ReplayBarStyle::Compact, 1024, 100)).unwrap();
        let house = crate::sim::intern::test_intern("Ann");
        let event = |first, last, kind| ReplayEvent { first, last, kind };
        let defeat = ReplayEventKind::Defeated { house };
        let events = [
            event(200, 400, ReplayEventKind::Battle { units: 30 }),
            event(300, 300, ReplayEventKind::BuildingsLost { house, count: 2 }),
            event(300, 300, defeat.clone()),
            event(305, 305, defeat),
        ];
        // One record to a pixel.
        let total = bar.line.w as usize;
        let at = |index: i32| bar.event_at(bar.line.x + index, events.iter(), total);
        assert_eq!(at(297), Some(2), "the later of two in one place");
        assert_eq!([at(302), at(303)], [Some(2), Some(3)]);
        assert_eq!([at(296), at(309)], [Some(0), Some(0)]);
        assert_eq!([at(190), at(410)], [None, None]);
        assert_eq!(bar.event_at(bar.line.x, [].iter(), total), None);
    }

    /// The board's two layouts at 1024x768.
    #[test]
    fn a_wide_screen_shows_every_button_where_the_design_has_it() {
        let compact = ReplayBar::new(space(ReplayBarStyle::Compact, 1024, 100)).unwrap();
        assert_eq!(compact.panel, None, "nothing over the battlefield");
        assert!(compact.names_view);
        let order: Vec<_> = compact.buttons.iter().map(|(_, button)| *button).collect();
        assert_eq!(order, BUTTONS);
        assert_eq!(compact.buttons[0].0, RectPx::new(28, 748, 44, 19));
        assert_eq!(compact.line.y, 741);
        // The time over the line ends above it, and starts here.
        assert_eq!(compact.time_box_top(16), 713);

        let large = ReplayBar::new(space(ReplayBarStyle::Large, 1024, 100)).unwrap();
        let order: Vec<_> = large.buttons.iter().map(|(_, button)| *button).collect();
        assert_eq!(order, BUTTONS);
        assert_eq!(large.buttons[1].0, RectPx::new(80, 736, 52, 32));
        assert_eq!(large.panel, Some(RectPx::new(18, 669, 820, 46)));
        assert_eq!(large.views.len(), NAMES.len());
        // Clear of the names and the clock over the line.
        assert_eq!(large.time_box_top(16), 641);
    }

    #[test]
    fn every_width_and_size_keeps_the_pieces_apart_and_inside() {
        for style in [ReplayBarStyle::Compact, ReplayBarStyle::Large] {
            for size in [100, 150, 200] {
                for width in (640 * size / 100..2_600).step_by(7) {
                    let space = space(style, width, size);
                    let bar = ReplayBar::new(space).unwrap();
                    let tag = format!("{style:?} {width} at {size}%");
                    let mut places: Vec<_> = bar.places().map(|(place, _)| place).collect();
                    places.push(bar.clock);
                    places.push(bar.grab);
                    for (at, a) in places.iter().enumerate() {
                        assert!(bar.contains(a.x, a.y), "{tag}: {a:?}");
                        assert!(bar.contains(a.x + a.w - 1, a.y + a.h - 1), "{tag}: {a:?}");
                        for b in &places[at + 1..] {
                            let both = a.intersect(*b);
                            assert!(both.w <= 0 || both.h <= 0, "{tag}: {a:?} on {b:?}");
                        }
                    }
                    assert!(bar.buttons.iter().any(|(_, button)| *button == PlayPause));
                }
            }
        }
    }

    #[test]
    fn a_narrow_bar_gives_up_the_least_needed_buttons_first() {
        let has = |bar: &ReplayBar, button| bar.buttons.iter().any(|(_, of)| *of == button);
        for style in [ReplayBarStyle::Compact, ReplayBarStyle::Large] {
            let bar = ReplayBar::new(space(style, 800, 100)).unwrap();
            assert!(!bar.names_view);
            assert!(!has(&bar, Start) && !has(&bar, End), "{style:?}");
            for button in [Back, BackShort, Previous, PlayPause, NextSpeed, NextView] {
                assert!(has(&bar, button), "{style:?}: {button:?}");
            }
        }
    }

    #[test]
    fn without_a_command_bar_everything_stands_in_a_panel() {
        let mut space = space(ReplayBarStyle::Large, 800, 100);
        space.strip = None;
        let bar = ReplayBar::new(space).unwrap();
        assert!(bar.strip.is_none() && bar.views.is_empty());
        let panel = bar.panel.unwrap();
        assert!(panel.y + panel.h <= space.battlefield.h);
        space.battlefield.w = 200;
        assert!(ReplayBar::new(space).is_none());
    }
}
