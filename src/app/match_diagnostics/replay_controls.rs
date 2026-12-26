//! Screen-space transport for an installed replay. Drag only previews a
//! position. The release submits one seek against the immutable input log.

use super::replay_bar::ReplayBar;
use super::{MatchDiagnosticsState, ReplayPlaybackState};
use crate::app::match_runtime::frame_pacer::ReplaySpeed;
use crate::sim::replay::{MatchTotals, ReplayEvent};
use crate::sim::runtime::SimRuntime;

/// How long one pass simulates for a jump. The picture stands still
/// meanwhile, so only the bar's clock and the input wait for it.
const SEEK_PASS: std::time::Duration = std::time::Duration::from_millis(250);
/// How long hidden controls stay after the pointer moved.
const CONTROLS_STAY: std::time::Duration = std::time::Duration::from_secs(3);
/// A click on an event's mark goes this many seconds before it, to see it
/// happen.
const EVENT_LEAD_SECONDS: usize = 3;

#[derive(Default)]
pub(super) struct Controls {
    pub(super) controllers: Vec<(String, String)>,
    pub(super) game_mode: Option<crate::sim::scenario_session::ScenarioGameMode>,
    pub(super) paused: bool,
    speed: ReplaySpeed,
    pub(super) drag: Option<usize>,
    /// The bar took the left button's press, so its release belongs here too.
    pub(super) held: bool,
    /// The mark under that press: its place and the time that it asks for,
    /// until the pointer is dragged away.
    pressed_mark: Option<(i32, usize)>,
    pub(super) error: Option<String>,
    /// When the pointer or a button last asked for the controls.
    asked_at: Option<crate::util::time::Instant>,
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
    /// The speed shown as a button: faster, then the slowest again.
    NextSpeed,
    /// The next view, and the view of this number in the bar's list. Their
    /// viewer shows them: a view is not the timeline's ([`Self::is_view`]).
    NextView,
    View(usize),
}

impl ReplayButton {
    pub fn is_view(self) -> bool {
        matches!(self, Self::NextView | Self::View(_))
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

    /// The kind of match that is being watched.
    pub fn replay_game_mode(&self) -> Option<crate::sim::scenario_session::ScenarioGameMode> {
        self.controls.game_mode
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

    /// The viewer moved the pointer or pressed something: hidden controls
    /// come back.
    pub fn ask_for_replay_bar(&mut self) {
        self.controls.asked_at = Some(crate::util::time::Instant::now());
    }

    /// Whether the bar is away for now: with `hide` on, while the replay
    /// plays and nobody asks for it.
    pub fn replay_bar_hidden(&self, hide: bool) -> bool {
        hide && self.replay_time().is_some_and(|time| {
            !(time.paused || time.seeking || time.dragging || time.failed)
        }) && self
            .controls
            .asked_at
            .is_none_or(|asked| asked.elapsed() >= CONTROLS_STAY)
    }

    /// The speed a replay opens with.
    pub fn open_replay_at(&mut self, speed: ReplaySpeed) {
        self.controls.speed = speed;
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
        if button.is_view() {
            return false;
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
            | ReplayButton::NextSpeed
            | ReplayButton::NextView
            | ReplayButton::View(_) => return true,
        };
        if let Err(error) = playback.request_seek(goal) {
            self.controls.error = Some(error.to_string());
        }
        true
    }

    /// Offer the pointer to the bar: whether it took the event, and the view
    /// that it asks for.
    pub fn replay_pointer(
        &mut self,
        bar: &ReplayBar,
        pos: (f32, f32),
        press: Option<bool>,
    ) -> (bool, Option<ReplayButton>) {
        let Some(time) = self.replay_time() else {
            return (false, None);
        };
        let (x, y) = (pos.0 as i32, pos.1 as i32);
        let events = self.replay_events();
        if press == Some(true) {
            self.controls.pressed_mark = bar.event_at(x, events.iter(), time.total).map(|at| {
                let lead = time.rate * EVENT_LEAD_SECONDS;
                (x, events[at].first.saturating_sub(lead))
            });
        }
        let index = match self.controls.pressed_mark {
            Some((from, index)) if (x - from).abs() <= bar.mark_reach() => index,
            _ => {
                self.controls.pressed_mark = None;
                bar.pointer_index(x, time)
            }
        };
        let taken = match self.controls.route(bar.contains(x, y), index, press) {
            BarInput::Pass => false,
            BarInput::Take => true,
            BarInput::Seek => self.replay_button(ReplayButton::Seek(index)),
            BarInput::Press => {
                if bar.on_timeline(x, y) {
                    if time.can_seek {
                        self.controls.drag = Some(index);
                    }
                } else if let Some(button) = bar.button_at(x, y) {
                    if button.is_view() {
                        return (true, Some(button));
                    }
                    self.replay_button(button);
                }
                true
            }
        };
        (taken, None)
    }

    /// What happens in the match, for the marks on the timeline.
    pub fn replay_events(&self) -> std::sync::Arc<Vec<ReplayEvent>> {
        match &self.replay_playback {
            Some(ReplayPlaybackState::Playing(playback)) => playback.events(),
            _ => Default::default(),
        }
    }

    /// Whether the players' figures come from the replay's timeline
    /// ([`Self::replay_totals`]) and need not be followed frame by frame.
    pub fn replay_has_totals(&self) -> bool {
        matches!(&self.replay_playback, Some(ReplayPlaybackState::Playing(playback))
            if playback.seeks_ahead())
    }

    /// The players' figures at the time that the timeline shows, which may be
    /// one it is dragged to. None before they are known.
    pub fn replay_totals(&self) -> Option<std::sync::Arc<MatchTotals>> {
        let time = self.replay_time()?;
        match &self.replay_playback {
            Some(ReplayPlaybackState::Playing(playback)) => playback.totals(time.shown),
            _ => None,
        }
    }

    /// The figures at every `seconds` up to that time, and how many of them
    /// the whole match has.
    pub fn replay_course(
        &self,
        seconds: usize,
    ) -> Option<(Vec<std::sync::Arc<MatchTotals>>, usize)> {
        if !self.replay_has_totals() {
            return None;
        }
        let time = self.replay_time()?;
        let Some(ReplayPlaybackState::Playing(playback)) = &self.replay_playback else {
            return None;
        };
        let step = time.rate.max(1) * seconds;
        Some((playback.course(step, time.shown), time.total.div_ceil(step)))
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
