//! Screen-space transport for an installed replay. Drag only previews a
//! position. The release submits one seek against the immutable input log.

use super::{MatchDiagnosticsState, ReplayPlaybackState};
use crate::app::match_runtime::frame_pacer::ReplaySpeed;
use crate::sim::runtime::SimRuntime;

/// How long one pass simulates for a jump. The picture stands still
/// meanwhile, so only the bar's clock and the input wait for it.
const SEEK_PASS: std::time::Duration = std::time::Duration::from_millis(250);

#[derive(Default)]
pub(super) struct Controls {
    pub(super) controllers: Vec<(String, String)>,
    pub(super) paused: bool,
    speed: ReplaySpeed,
    pub(super) drag: Option<usize>,
    /// The bar took the left button's press, so its release belongs here too.
    pub(super) held: bool,
    pub(super) error: Option<String>,
}

/// What the bar does with one pointer event.
#[derive(Debug, PartialEq, Eq)]
enum BarInput {
    /// Not the bar's: the battlefield gets it.
    Pass,
    Take,
    Press,
    Seek,
}

impl Controls {
    /// `press` is the left button's edge, or `None` for a move.
    fn route(&mut self, inside: bool, index: usize, press: Option<bool>) -> BarInput {
        match press {
            // A press on the battlefield can end over the bar; its release
            // must still reach the battlefield.
            Some(false) => match (std::mem::take(&mut self.held), self.drag.take()) {
                (_, Some(_)) => BarInput::Seek,
                (true, None) => BarInput::Take,
                (false, None) => BarInput::Pass,
            },
            _ if self.drag.is_some() => {
                self.drag = Some(index);
                BarInput::Take
            }
            _ if !inside => {
                // A press here means that the bar's release got lost.
                if press.is_some() {
                    self.held = false;
                }
                BarInput::Pass
            }
            Some(true) => {
                self.held = true;
                BarInput::Press
            }
            None => BarInput::Take,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ReplayTime {
    pub position: usize,
    pub shown: usize,
    pub total: usize,
    pub rate: usize,
    pub paused: bool,
    pub speed: ReplaySpeed,
    pub seeking: bool,
    pub dragging: bool,
    pub can_seek: bool,
    pub failed: bool,
}

/// Where the displayed world of a replay stands, and the time its viewer is
/// dragging or jumping to.
#[derive(Clone, Copy, Debug)]
pub struct ReplayMoment {
    pub displayed: usize,
    pub target: Option<usize>,
    pub rate: usize,
}

impl ReplayTime {
    pub fn clock(&self, index: usize) -> String {
        let seconds = index / self.rate.max(1);
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayButton {
    PlayPause,
    Back,
    Forward,
    BackShort,
    ForwardShort,
    Start,
    End,
    Previous,
    Next,
    Seek(usize),
    Slower,
    Faster,
    Speed(ReplaySpeed),
    /// The one speed button of a narrow bar: faster, then the slowest again.
    NextSpeed,
}

#[derive(Clone, Copy)]
pub struct ReplayBar {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl ReplayBar {
    pub fn new((x, y, width, height): (u32, u32, u32, u32), font_height: i32) -> Option<Self> {
        let width = i32::try_from(width).ok()?;
        let height = i32::try_from(height).ok()?;
        let w = (width - 36).min(820);
        let h = (font_height + 12).max(26) + 18;
        if w < 292 || height < h + 42 {
            return None;
        }
        Some(Self {
            left: x as i32 + (width - w) / 2,
            top: y as i32 + height - h - 21,
            width: w,
            height: h,
        })
    }

    pub fn x_at(self, index: usize, total: usize) -> i32 {
        self.left
            + 10
            + ((self.width - 20) as u64 * index.min(total) as u64 / total.max(1) as u64) as i32
    }

    fn index(self, x: i32, total: usize) -> usize {
        let span = (self.width - 20) as u64;
        let offset = x.saturating_sub(self.left + 10).clamp(0, self.width - 20) as u64;
        ((offset * total as u64 + span / 2) / span) as usize
    }

    /// Round the minute marker back to its exact recording boundary.
    /// Otherwise pixel quantization can land just before the marker and
    /// force a needless minute of simulation.
    fn pointer_index(self, x: i32, time: ReplayTime) -> usize {
        let record = self.index(x, time.total);
        let interval = time.rate.max(1) * 60;
        let minute = (record + interval / 2) / interval * interval;
        if minute > 0
            && minute < time.total
            && record < time.total
            && self.x_at(minute, time.total).abs_diff(x) <= 1
            && self.x_at(interval, time.total) - self.left - 10 >= 6
        {
            minute
        } else {
            record
        }
    }

    fn contains(self, x: i32, y: i32) -> bool {
        (self.left..self.left + self.width).contains(&x)
            && (self.top..self.top + self.height).contains(&y)
    }

    /// The followed player's plate over the bar, as left, top, width and
    /// height: a press on it goes back to the observer's view.
    pub fn observer_plate(self) -> (i32, i32, i32, i32) {
        let height = self.height - 18;
        (
            self.left,
            self.top - height - 3,
            240.min(self.width),
            height,
        )
    }

    pub fn on_observer_plate(self, (x, y): (f32, f32)) -> bool {
        let (left, top, width, height) = self.observer_plate();
        (left..left + width).contains(&(x as i32)) && (top..top + height).contains(&(y as i32))
    }

    /// Left edge, width and action of each button, left to right. A narrow
    /// bar keeps room for the clock: it shows one speed button instead of
    /// six, then no 10 second jumps. Their keys work at any width.
    pub fn buttons(self) -> impl Iterator<Item = (i32, i32, ReplayButton)> {
        use ReplayButton::{Back, BackShort, Forward, ForwardShort, NextSpeed, PlayPause, Speed};
        let mut row = vec![(62, PlayPause), (43, Back)];
        if self.width >= 440 {
            row.extend([(43, BackShort), (43, ForwardShort)]);
        }
        row.push((43, Forward));
        if self.width >= 620 {
            row.extend(ReplaySpeed::ALL.map(|speed| (34, Speed(speed))));
        } else if self.width >= 340 {
            row.push((34, NextSpeed));
        }
        let mut next = self.left + 5;
        row.into_iter().map(move |(width, button)| {
            if matches!(button, Speed(ReplaySpeed::Half) | NextSpeed) {
                next += 7;
            }
            let left = next;
            next += width + 3;
            (left, width, button)
        })
    }
}

impl MatchDiagnosticsState {
    pub fn controller_label(&self, house: &str) -> Option<&str> {
        self.controls
            .controllers
            .iter()
            .find(|(name, _)| name == house)
            .map(|(_, label)| label.as_str())
    }

    pub fn controller_names(&self) -> &[(String, String)] {
        &self.controls.controllers
    }

    pub fn replay_time(&self) -> Option<ReplayTime> {
        let Some(ReplayPlaybackState::Playing(playback)) = &self.replay_playback else {
            return None;
        };
        if self.replay_capture_output.is_some() || playback.failure().is_some() {
            return None;
        }
        let pending = playback.seek_progress();
        let position = pending.map_or(playback.position(), |p| p.current);
        Some(ReplayTime {
            position,
            shown: self
                .controls
                .drag
                .or_else(|| pending.map(|p| p.target))
                .unwrap_or(position),
            total: playback.duration_frames(),
            rate: playback.tick_hz() as usize,
            paused: self.controls.paused || playback.is_finished() && pending.is_none(),
            speed: self.controls.speed,
            seeking: pending.is_some(),
            dragging: self.controls.drag.is_some(),
            can_seek: playback.cache_stats().is_some(),
            failed: self.controls.error.is_some(),
        })
    }

    /// What the picture of an installed replay shows ([`ReplayMoment`]).
    pub fn replay_moment(&self) -> Option<ReplayMoment> {
        let time = self.replay_time()?;
        let Some(ReplayPlaybackState::Playing(playback)) = &self.replay_playback else {
            return None;
        };
        Some(ReplayMoment {
            displayed: playback.position(),
            target: (time.dragging || time.seeking).then_some(time.shown),
            rate: time.rate,
        })
    }

    /// The installed replay's chosen speed.
    pub fn replay_speed(&self) -> Option<ReplaySpeed> {
        self.replay_time().map(|time| time.speed)
    }

    pub fn replay_button(&mut self, button: ReplayButton) -> bool {
        let Some(time) = self.replay_time() else {
            return false;
        };
        let Some(ReplayPlaybackState::Playing(playback)) = &mut self.replay_playback else {
            return false;
        };
        // A speed needs no jump: it also works where the timeline is off.
        let speed = match button {
            ReplayButton::Slower => Some(time.speed.slower()),
            ReplayButton::Faster => Some(time.speed.faster()),
            ReplayButton::Speed(speed) => Some(speed),
            ReplayButton::NextSpeed if time.speed.faster() == time.speed => {
                Some(ReplaySpeed::ALL[0])
            }
            ReplayButton::NextSpeed => Some(time.speed.faster()),
            _ => None,
        };
        if let Some(speed) = speed {
            self.controls.speed = speed;
            return true;
        }
        if !time.can_seek && (button != ReplayButton::PlayPause || playback.is_finished()) {
            return true;
        }
        self.controls.error = None;
        self.controls.drag = None;
        let goal = match button {
            ReplayButton::PlayPause if playback.is_finished() && !time.seeking => {
                self.controls.paused = false;
                0
            }
            ReplayButton::PlayPause => {
                self.controls.paused = !self.controls.paused;
                return true;
            }
            ReplayButton::Back => time.shown.saturating_sub(time.rate * 60),
            ReplayButton::Forward => time.shown.saturating_add(time.rate * 60),
            ReplayButton::BackShort => time.shown.saturating_sub(time.rate * 10),
            ReplayButton::ForwardShort => time.shown.saturating_add(time.rate * 10),
            ReplayButton::Start => 0,
            ReplayButton::End => time.total,
            ReplayButton::Previous => {
                self.controls.paused = true;
                time.shown.saturating_sub(1)
            }
            ReplayButton::Next => {
                self.controls.paused = true;
                time.shown.saturating_add(1)
            }
            ReplayButton::Seek(target) => target,
            ReplayButton::Slower
            | ReplayButton::Faster
            | ReplayButton::Speed(_)
            | ReplayButton::NextSpeed => return true,
        };
        if let Err(error) = playback.request_seek(goal) {
            self.controls.error = Some(error.to_string());
        }
        true
    }

    pub fn replay_pointer(&mut self, bar: ReplayBar, pos: (f32, f32), press: Option<bool>) -> bool {
        let Some(time) = self.replay_time() else {
            return false;
        };
        let (x, y) = (pos.0 as i32, pos.1 as i32);
        let index = bar.pointer_index(x, time);
        match self.controls.route(bar.contains(x, y), index, press) {
            BarInput::Pass => false,
            BarInput::Take => true,
            BarInput::Seek => self.replay_button(ReplayButton::Seek(index)),
            BarInput::Press => {
                if y >= bar.top + bar.height - 19 && time.can_seek {
                    self.controls.drag = Some(index);
                } else if let Some((_, _, button)) = bar
                    .buttons()
                    .find(|&(left, width, _)| (left..left + width).contains(&x))
                {
                    return self.replay_button(button);
                }
                true
            }
        }
    }

    pub fn cancel_replay_drag(&mut self) {
        if self.controls.drag.take().is_some()
            && let Some(ReplayPlaybackState::Playing(playback)) = &mut self.replay_playback
        {
            playback.cancel_seek();
        }
        self.controls.held = false;
    }

    /// Bring the world itself to a dragged time that no kept picture shows
    /// (`kept`), so that the battlefield follows the timeline anywhere.
    pub fn follow_replay_drag(&mut self, kept: bool) {
        let Some(target) = self.controls.drag else { return };
        let Some(ReplayPlaybackState::Playing(playback)) = &mut self.replay_playback else {
            return;
        };
        if !playback.seeks_ahead() {
            return;
        }
        if kept {
            // The drag came back before that world arrived: it stays away.
            if playback.seek_progress().is_some() {
                playback.cancel_seek();
            }
        } else if let Err(error) = playback.look_at(target) {
            log::warn!("The replay cannot follow the timeline: {error:#}");
        }
    }

    /// Give a jump forward the displayed world to start from.
    pub fn replay_seek_starts_here(&self) -> bool {
        matches!(&self.replay_playback, Some(ReplayPlaybackState::Playing(playback))
            if self.controls.drag.is_none() && playback.seek_starts_here())
    }

    /// Whether the jump is made in one go on the displayed world itself.
    pub fn replay_seek_steps_here(&self) -> bool {
        matches!(&self.replay_playback, Some(ReplayPlaybackState::Playing(playback))
            if self.controls.drag.is_none() && playback.seek_steps_here())
    }

    pub fn step_replay_here(&mut self, now: &mut SimRuntime) {
        if let Some(ReplayPlaybackState::Playing(playback)) = &mut self.replay_playback
            && let Err(error) = playback.step_here(now)
        {
            self.controls.paused = true;
            log::warn!("Replay stopped in a jump: {error:#}");
        }
    }

    pub fn remember_replay_here(&mut self, now: &mut SimRuntime) {
        if let Some(ReplayPlaybackState::Playing(playback)) = &mut self.replay_playback {
            playback.remember_here(now);
        }
    }

    pub fn pump_replay_seek(&mut self, now: &SimRuntime) -> Option<SimRuntime> {
        let Some(ReplayPlaybackState::Playing(playback)) = &mut self.replay_playback else {
            return None;
        };
        let ahead = playback.seeks_ahead();
        if self.controls.drag.is_some() && !ahead || playback.seek_progress().is_none() {
            return None;
        }
        let start = crate::util::time::Instant::now();
        loop {
            match playback.pump_seek(now, 4) {
                Ok(Some(runtime)) => return Some(runtime),
                // Another thread makes the jump: ask again next time.
                Ok(None) if ahead => break,
                Ok(None) if start.elapsed() < SEEK_PASS => {}
                Ok(None) => break,
                Err(error) => {
                    playback.cancel_seek();
                    self.controls.paused = true;
                    self.controls.error = Some(format!("{error:#}"));
                    log::warn!("Replay seek cancelled: {error:#}");
                    break;
                }
            }
        }
        None
    }
}

#[cfg(all(test, tests_app_match))]
#[test]
fn timeline_minute_ticks_are_inverse_even_for_fractional_pixels() {
    let bar = ReplayBar::new((0, 0, 856, 740), 12).unwrap();
    let time = ReplayTime {
        position: 0,
        shown: 0,
        total: 56_571,
        rate: 15,
        paused: true,
        speed: ReplaySpeed::Normal,
        seeking: false,
        dragging: false,
        can_seek: true,
        failed: false,
    };
    for index in (0..time.total).step_by(900) {
        assert_eq!(bar.pointer_index(bar.x_at(index, time.total), time), index);
    }
    assert_eq!(
        bar.pointer_index(bar.x_at(time.total, time.total), time),
        time.total
    );
}

#[cfg(all(test, tests_app_match))]
#[test]
fn the_bar_takes_only_the_releases_of_its_own_presses() {
    let mut controls = Controls::default();
    // A band box begun on the battlefield ends over the bar.
    assert_eq!(controls.route(false, 0, Some(true)), BarInput::Pass);
    assert_eq!(controls.route(true, 0, Some(false)), BarInput::Pass);
    // A button of the bar, released beside it.
    assert_eq!(controls.route(true, 0, Some(true)), BarInput::Press);
    assert_eq!(controls.route(false, 0, Some(false)), BarInput::Take);
    assert_eq!(controls.route(true, 0, Some(false)), BarInput::Pass);
    // A drag follows the pointer anywhere and seeks once.
    assert_eq!(controls.route(true, 3, Some(true)), BarInput::Press);
    controls.drag = Some(3);
    assert_eq!(controls.route(false, 7, None), BarInput::Take);
    assert_eq!(controls.drag, Some(7));
    assert_eq!(controls.route(false, 7, Some(false)), BarInput::Seek);
    // A key ended the drag: the button is still the bar's.
    assert_eq!(controls.route(true, 3, Some(true)), BarInput::Press);
    controls.drag = None;
    assert_eq!(controls.route(true, 3, Some(false)), BarInput::Take);
    // A lost release does not take the battlefield's next one.
    assert_eq!(controls.route(true, 0, Some(true)), BarInput::Press);
    assert_eq!(controls.route(false, 0, Some(true)), BarInput::Pass);
    assert_eq!(controls.route(false, 0, Some(false)), BarInput::Pass);
}

#[cfg(all(test, tests_app_match))]
#[test]
fn every_bar_width_keeps_its_buttons_apart_and_left_of_the_clock() {
    for viewport in 328..1_000 {
        let bar = ReplayBar::new((40, 0, viewport, 740), 12).unwrap();
        let buttons: Vec<_> = bar.buttons().collect();
        for pair in buttons.windows(2) {
            assert!(pair[0].0 + pair[0].1 < pair[1].0, "{viewport}: {pair:?}");
        }
        let &(left, width, _) = buttons.last().unwrap();
        assert!(left + width + 120 <= bar.left + bar.width, "{viewport}");
    }
    let actions = |viewport| -> Vec<_> {
        ReplayBar::new((0, 0, viewport, 740), 12)
            .unwrap()
            .buttons()
            .map(|(_, _, button)| button)
            .collect()
    };
    let wide = actions(1_000);
    assert!(wide.contains(&ReplayButton::BackShort));
    for speed in ReplaySpeed::ALL {
        assert!(wide.contains(&ReplayButton::Speed(speed)));
    }
    assert!(actions(500).contains(&ReplayButton::NextSpeed));
}
