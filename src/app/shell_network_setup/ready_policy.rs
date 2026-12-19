//! VERA's rooms under a room policy (docs/en/lobby-protocol.md "Room
//! policy"): when a guest's game presses Accept for its player, when it keeps
//! the player's ready across a new options revision, and the host's start
//! after the lobby's `start_due`. Online the lobby sends the policy; a LAN
//! room carries only its host's Auto-ready in its options. Without either the
//! room keeps the old ways ([`RoomPolicy::LEGACY`]): every guest accepts by
//! itself.

use super::NetworkSetupProtocol;
use crate::app::match_protocol::room_policy::{ReadyMode, RoomPolicy};
use crate::app::match_runtime::session::MatchSession;
use crate::app::shell_wol::WolVisit;
use crate::skirmish_launch::{LaunchStartPosition, SkirmishLaunchSession};
use crate::ui::multiplayer_setup::SetupDialog;
use crate::util::time::{Duration, Instant};

/// What the room policy keeps for the local player between frames
/// ([`NetworkSetupProtocol::ready`]).
#[derive(Debug, Clone)]
pub(super) struct ReadyState {
    /// The room's Auto-ready as its options carry it (LAN, and a lobby that
    /// takes `auto_ready_option`): the host's own switch, or what the host's
    /// options last said (missing is on).
    pub auto_ready: bool,
    /// The player pressed Not ready since the last revision: `auto_delay`
    /// does not accept for them.
    declined: bool,
    /// When `auto_delay` accepts for the player.
    delay_until: Option<Instant>,
    /// The player was ready at the last revision and the policy keeps that
    /// ready: the game sends it again for this one as soon as it can.
    kept: bool,
    /// The player was ready when a new revision took that back
    /// ([`super::invalidate_network_agreement`]), until the revision's
    /// options are applied.
    ready_before: bool,
    /// The ready mode the room last told this guest about.
    told: Option<ReadyMode>,
    /// The host's start after `start_due`, in a room with no countdown.
    auto_start_at: Option<Instant>,
    /// The host's Start sent its final settings without the switch
    /// ([`NetworkSetupProtocol::start_sent_as_auto_ready`]). If the room
    /// outlives that start, its options go out again with the switch off.
    reask: bool,
    /// Whether the room waited for this guest's own Accept at the last poll
    /// ([`accept_awaited`]).
    awaited: bool,
}

impl Default for ReadyState {
    fn default() -> Self {
        Self {
            auto_ready: true,
            declined: false,
            delay_until: None,
            kept: false,
            ready_before: false,
            told: None,
            auto_start_at: None,
            reask: false,
            awaited: false,
        }
    }
}

/// Whether the guest's game presses Accept now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AcceptDue {
    Now,
    At(Instant),
    No,
}

impl ReadyState {
    /// A new revision takes the local ready back: remember whether the player
    /// was ready, and start the revision's own choices afresh.
    pub(super) fn new_revision(&mut self, was_ready: bool) {
        self.ready_before |= was_ready || self.kept;
        self.kept = false;
        self.declined = false;
        self.delay_until = None;
        self.auto_start_at = None;
    }

    /// Whether the player was ready before the options being applied, which
    /// this answers once.
    pub(super) fn take_was_ready(&mut self, ready_now: bool) -> bool {
        std::mem::take(&mut self.ready_before) || std::mem::take(&mut self.kept) || ready_now
    }

    /// After the host's options are applied: a guest that was ready and is
    /// no longer sends its ready again by itself when the policy keeps it.
    pub(super) fn options_applied(
        &mut self,
        policy: &RoomPolicy,
        was_ready: bool,
        ready_now: bool,
        material: bool,
        start_resolution: bool,
    ) {
        self.kept = was_ready && !ready_now && policy.keeps_ready(material, start_resolution);
    }

    /// Whether the game presses Accept for its player now, while the player
    /// could (`enabled`).
    pub(super) fn accept_due(
        &mut self,
        policy: &RoomPolicy,
        enabled: bool,
        now: Instant,
    ) -> AcceptDue {
        if !enabled {
            self.delay_until = None;
            return AcceptDue::No;
        }
        if self.kept {
            return AcceptDue::Now;
        }
        match policy.ready_mode {
            ReadyMode::Auto => AcceptDue::Now,
            ReadyMode::Manual => AcceptDue::No,
            ReadyMode::AutoDelay if self.declined => AcceptDue::No,
            ReadyMode::AutoDelay => {
                let delay = Duration::from_secs(u64::from(policy.ready_delay_s));
                let at = *self.delay_until.get_or_insert(now + delay);
                if now >= at {
                    AcceptDue::Now
                } else {
                    AcceptDue::At(at)
                }
            }
        }
    }

    /// The game's or the player's Accept went out.
    pub(super) fn accepted(&mut self) {
        self.kept = false;
        self.delay_until = None;
    }

    /// The player pressed Not ready: nothing accepts for them until the
    /// next revision.
    pub(super) fn declined(&mut self) {
        self.declined = true;
        self.kept = false;
        self.delay_until = None;
    }

    /// The ready mode to tell the player about, once each time it changes.
    pub(super) fn tell(&mut self, mode: ReadyMode) -> Option<ReadyMode> {
        (self.told.replace(mode) != Some(mode)).then_some(mode)
    }

    pub(super) fn schedule_auto_start(&mut self, at: Instant) {
        self.auto_start_at = Some(at);
    }

    pub(super) fn auto_start_at(&self) -> Option<Instant> {
        self.auto_start_at
    }

    /// The host's scheduled start, once it is due; otherwise when it is.
    pub(super) fn take_due_auto_start(&mut self, now: Instant) -> (bool, Option<Instant>) {
        match self.auto_start_at {
            Some(at) if now >= at => {
                self.auto_start_at = None;
                (true, None)
            }
            at => (false, at),
        }
    }

    /// Whether to call a player in another window for their Accept now:
    /// true once each time the wait begins while the window is in the
    /// background. A wait that begins in front (the player just joined) is
    /// kept until the player switches away, so it is not used up unseen.
    pub(super) fn await_accept(&mut self, awaited: bool, window_active: bool) -> bool {
        if window_active {
            self.awaited = false;
            return false;
        }
        let was = std::mem::replace(&mut self.awaited, awaited);
        awaited && !was
    }

    /// The host changed the settings: a guest still waited on is called
    /// again, whether or not they had accepted before.
    pub(super) fn rearm_accept_call(&mut self) {
        self.awaited = false;
    }
}

impl NetworkSetupProtocol {
    /// The host's Start published its final settings without `auto_ready`,
    /// though the switch is off: a new revision retires every ready, and
    /// these settings only resolve what the room already agreed to, so each
    /// guest's game accepts them by itself, as in any room. Guests that
    /// accept by hand would be asked for a second click, unprompted, while
    /// the host's start ran into its deadline.
    pub fn start_sent_as_auto_ready(&mut self) {
        self.ready.reask = true;
    }

    /// Once: that start ended and the room is still open (aborted, refused
    /// or timed out), so the host publishes its options again, with the
    /// switch off, and the guests accept by hand as before.
    pub fn take_ready_reask(&mut self) -> bool {
        !self.start_phase.in_progress() && std::mem::take(&mut self.ready.reask)
    }
}

/// The room's policy as this player's game follows it: the online lobby's
/// room policy; else the host's Auto-ready its options carry, on LAN and on
/// a lobby that lists `auto_ready_option` (docs/en/lobby-protocol.md
/// "Auto-ready"); else the old ways.
pub(crate) fn room_policy(
    wol: Option<&WolVisit>,
    protocol: Option<&NetworkSetupProtocol>,
    dialog: SetupDialog,
) -> RoomPolicy {
    if dialog.wol() && !options_auto_ready(wol) {
        crate::app::shell_wol::room_policy(wol)
    } else {
        RoomPolicy::lan(protocol.is_none_or(|protocol| protocol.ready.auto_ready))
    }
}

/// An online room whose Auto-ready rides in its options, as LAN's does: the
/// lobby takes the options flag and has no room policy, which wins.
pub(super) fn options_auto_ready(wol: Option<&WolVisit>) -> bool {
    crate::app::shell_wol::room_policy_limits(wol).is_none()
        && crate::app::shell_wol::lobby_auto_ready_option(wol)
}

/// An online room whose guests accept by hand, as its host's game has it:
/// the switch is off and the lobby takes it in the options
/// (`lobby_takes_it`). Quick Match never has one.
fn by_hand(protocol: &NetworkSetupProtocol, lobby_takes_it: bool) -> bool {
    !protocol.quick_match && lobby_takes_it && !protocol.ready.auto_ready
}

/// [`published_auto_ready`] for a lobby that takes the field or does not.
fn published(protocol: &NetworkSetupProtocol, lobby_takes_it: bool) -> Option<bool> {
    (by_hand(protocol, lobby_takes_it) && !protocol.start_phase.in_progress()).then_some(false)
}

/// Whether the host's online room has its guests accept by hand through the
/// options' switch ([`published_auto_ready`] outside a start).
pub fn hand_ready_room(wol: Option<&WolVisit>, protocol: Option<&NetworkSetupProtocol>) -> bool {
    protocol.is_some_and(|protocol| by_hand(protocol, options_auto_ready(wol)))
}

/// The host's online options' `auto_ready`: sent only while off, and only
/// to a lobby that takes the flag and has no room policy. A start under way
/// sends none either, from its final settings on: they are an Auto-ready
/// revision ([`NetworkSetupProtocol::start_sent_as_auto_ready`]).
pub fn published_auto_ready(
    wol: Option<&WolVisit>,
    protocol: Option<&NetworkSetupProtocol>,
) -> Option<bool> {
    published(protocol?, options_auto_ready(wol))
}

/// VERA's room: the local guest's ready star toggles Accept, in a room whose
/// guests do not all accept by themselves.
pub(super) fn ready_toggle(
    wol: Option<&WolVisit>,
    protocol: Option<&NetworkSetupProtocol>,
    dialog: SetupDialog,
) -> bool {
    dialog.modern
        && !dialog.host
        && protocol.is_some_and(|protocol| !protocol.quick_match && !protocol.external)
        && room_policy(wol, protocol, dialog).ready_mode != ReadyMode::Auto
}

/// Whether the host may switch its room's Auto-ready: on LAN always, online
/// when the lobby offers both modes and has not fixed this room's.
pub(super) fn auto_ready_switchable(
    wol: Option<&WolVisit>,
    protocol: Option<&NetworkSetupProtocol>,
    dialog: SetupDialog,
) -> bool {
    if !dialog.host
        || !dialog.modern
        || protocol.is_none_or(|protocol| protocol.quick_match || protocol.external)
    {
        return false;
    }
    if !dialog.wol() || options_auto_ready(wol) {
        return true;
    }
    crate::app::shell_wol::has_room_policy(wol)
        && crate::app::shell_wol::room_policy_limits(wol)
            .is_some_and(|limits| limits.offers_auto_ready())
        && !crate::app::shell_wol::room_policy(wol).ready_mode_locked
}

/// Whether `new` differs from `old` only by what the host's Start resolves:
/// a Random side, colour or start of `old` taken by a real one. The host's
/// Start publishes such options as its final revision (`actions::start`).
pub(super) fn start_resolution_only(
    old: &SkirmishLaunchSession,
    new: &SkirmishLaunchSession,
) -> bool {
    if old.humans.len() != new.humans.len() || old.opponents.len() != new.opponents.len() {
        return false;
    }
    let mut unresolved = new.clone();
    for (old, new) in old.humans.iter().zip(&mut unresolved.humans) {
        let (old, new) = (&old.slot, &mut new.slot);
        if old.country_random {
            (new.country, new.country_random) = (old.country, true);
        }
        if old.color_random {
            (new.color_index, new.color_random) = (old.color_index, true);
        }
        if old.start_position == LaunchStartPosition::Auto {
            new.start_position = LaunchStartPosition::Auto;
        }
    }
    for (old, new) in old.opponents.iter().zip(&mut unresolved.opponents) {
        if old.country_random {
            (new.country, new.country_random) = (old.country, true);
        }
        if old.color_random {
            (new.color_index, new.color_random) = (old.color_index, true);
        }
        if old.start_position == LaunchStartPosition::Auto {
            new.start_position = LaunchStartPosition::Auto;
        }
    }
    !super::service::settings_materially_changed(old, &unresolved)
}

/// VERA: whether to call this guest, in another window, for their own
/// Accept: the host's room has Auto-ready off and the player has not
/// accepted these settings (after joining and after each host change; a
/// Start's final settings are accepted by themselves). True once each time the
/// wait begins or the host changes the settings, and for a wait that began
/// in front, once when the player switches away
/// ([`ReadyState::await_accept`]).
pub(super) fn accept_awaited(
    wol: Option<&WolVisit>,
    protocol: &mut Option<NetworkSetupProtocol>,
    session: &MatchSession,
    dialog: SetupDialog,
    window_active: bool,
) -> bool {
    // An `auto_delay` room accepts for the player by itself: only a room
    // that waits for the player's own click calls them.
    let awaited = ready_toggle(wol, protocol.as_ref(), dialog)
        && room_policy(wol, protocol.as_ref(), dialog).ready_mode == ReadyMode::Manual
        && protocol.as_ref().is_some_and(|protocol| !protocol.locked)
        && super::view::accept_enabled(wol, protocol.as_ref(), session);
    protocol
        .as_mut()
        .is_some_and(|protocol| protocol.ready.await_accept(awaited, window_active))
}

/// The host's Auto-ready switch: online it asks the lobby for the room's
/// new `ready_mode`, which comes back as `room_policy`; a LAN room and a
/// lobby that takes `auto_ready_option` carry it in the next options. The
/// host's choice is remembered for its next room.
pub(super) fn switch_auto_ready(
    wol: Option<&WolVisit>,
    protocol: &mut Option<NetworkSetupProtocol>,
    room_prefs: &mut crate::app::frontend::online_owners::OnlineRoomPrefsOwner,
    dialog: SetupDialog,
) {
    if !auto_ready_switchable(wol, protocol.as_ref(), dialog) {
        return;
    }
    let on = !room_policy(wol, protocol.as_ref(), dialog)
        .ready_mode
        .automatic();
    room_prefs.set_auto_ready(on);
    if dialog.wol() && !options_auto_ready(wol) {
        let ready_mode = if on {
            ReadyMode::Auto
        } else {
            ReadyMode::Manual
        };
        super::actions::queue(
            protocol,
            super::NetworkSetupRequest::RoomPolicy { ready_mode },
        );
    } else if let Some(protocol) = protocol.as_mut() {
        protocol.ready.auto_ready = on;
        protocol
            .requests
            .push(super::NetworkSetupRequest::PublishOptions);
    }
}

/// The local guest's Not ready: its ready star taken back, with `A0` or the
/// lobby's `ready:false`.
pub(super) fn withdraw(
    protocol: &mut Option<NetworkSetupProtocol>,
    session: &mut MatchSession,
) -> anyhow::Result<()> {
    let index = session
        .network_setup()
        .ok_or_else(|| anyhow::anyhow!("no admitted setup"))?
        .local_player_index;
    anyhow::ensure!(!session.host(), "the host is always ready");
    if session.network_player_ready(index) {
        session.set_network_player_ready(index, false)?;
        super::actions::queue(protocol, super::NetworkSetupRequest::Ready(false));
    }
    if let Some(protocol) = protocol.as_mut() {
        protocol.ready.declined();
    }
    Ok(())
}

#[cfg(all(test, tests_app_online))]
mod tests {
    use super::*;
    use crate::app::match_protocol::room_policy::KeepReady;

    fn policy(ready_mode: ReadyMode) -> RoomPolicy {
        RoomPolicy {
            ready_mode,
            ready_delay_s: 3,
            ..RoomPolicy::LEGACY
        }
    }

    #[test]
    fn each_ready_mode_accepts_when_it_should() {
        let now = Instant::now();
        let mut state = ReadyState::default();
        assert_eq!(
            state.accept_due(&policy(ReadyMode::Auto), true, now),
            AcceptDue::Now
        );
        assert_eq!(
            state.accept_due(&policy(ReadyMode::Manual), true, now),
            AcceptDue::No
        );
        let delay = policy(ReadyMode::AutoDelay);
        let at = now + Duration::from_secs(3);
        assert_eq!(state.accept_due(&delay, true, now), AcceptDue::At(at));
        assert_eq!(state.accept_due(&delay, true, at), AcceptDue::Now);
        // A Not ready first holds it until the next revision.
        state.declined();
        assert_eq!(state.accept_due(&delay, true, at), AcceptDue::No);
        state.new_revision(false);
        assert_eq!(
            state.accept_due(&delay, true, at),
            AcceptDue::At(at + Duration::from_secs(3))
        );
        assert_eq!(state.accept_due(&delay, false, at), AcceptDue::No);
    }

    #[test]
    fn a_kept_ready_is_sent_again_in_a_manual_room() {
        let manual = |keep_ready| RoomPolicy {
            keep_ready,
            ..policy(ReadyMode::Manual)
        };
        let now = Instant::now();
        let mut state = ReadyState::default();
        // Minor keeps the ready across a minor change only.
        state.new_revision(true);
        let was = state.take_was_ready(false);
        state.options_applied(&manual(KeepReady::Minor), was, false, false, false);
        assert_eq!(
            state.accept_due(&manual(KeepReady::Minor), true, now),
            AcceptDue::Now
        );
        state.accepted();
        state.new_revision(true);
        let was = state.take_was_ready(false);
        state.options_applied(&manual(KeepReady::Minor), was, false, true, false);
        assert_eq!(
            state.accept_due(&manual(KeepReady::Minor), true, now),
            AcceptDue::No
        );
        // Never keeps only the host's final Start revision.
        state.new_revision(true);
        let was = state.take_was_ready(false);
        state.options_applied(&manual(KeepReady::Never), was, false, true, true);
        assert_eq!(
            state.accept_due(&manual(KeepReady::Never), true, now),
            AcceptDue::Now
        );
    }

    /// `start_due` in a room without a countdown presses Start once its
    /// seconds pass, and a new revision first makes it stale.
    #[test]
    fn a_due_start_waits_its_seconds_and_a_new_revision_drops_it() {
        let now = Instant::now();
        let at = now + Duration::from_secs(4);
        let mut state = ReadyState::default();
        state.schedule_auto_start(at);
        assert_eq!(state.take_due_auto_start(now), (false, Some(at)));
        assert_eq!(state.take_due_auto_start(at), (true, None));
        assert_eq!(state.take_due_auto_start(at), (false, None));
        state.schedule_auto_start(at);
        state.new_revision(false);
        assert_eq!(state.take_due_auto_start(at), (false, None));
    }

    #[test]
    fn only_start_resolution_counts_as_the_hosts_final_revision() {
        let rooms = crate::test_fixture::json("tests/fixtures/lobby/options.json");
        let mut before: SkirmishLaunchSession =
            serde_json::from_value(rooms["rooms"]["generated_map_for_thirty"]["launch"].clone())
                .unwrap();
        before.humans[0].slot.country_random = true;
        before.humans[0].slot.start_position = LaunchStartPosition::Auto;
        let mut resolved = before.clone();
        resolved.humans[0].slot.country_random = false;
        resolved.humans[0].slot.start_position = LaunchStartPosition::Position(3);
        assert!(start_resolution_only(&before, &resolved));
        let mut other = resolved.clone();
        other.options.crates = !other.options.crates;
        assert!(!start_resolution_only(&before, &other));
        // A chosen start the host moved is no resolution.
        assert!(!start_resolution_only(&resolved, &before));
    }

    /// Start's final settings carry no switch, and neither does anything
    /// else the host publishes while that start is under way. A start that
    /// ends in the room publishes the switch again, once.
    #[test]
    fn a_start_sends_no_switch_and_publishes_it_again_if_it_ends_in_the_room() {
        use crate::ui::multiplayer_setup::SetupFlavor;
        let mut host = NetworkSetupProtocol::new(
            SetupDialog {
                host: true,
                flavor: SetupFlavor::Wol,
                modern: true,
            },
            false,
        );
        assert_eq!(published(&host, true), None, "Auto-ready is on");
        assert!(!host.take_ready_reask(), "no start sent anything");
        host.set_auto_ready(false);
        assert_eq!(published(&host, true), Some(false));
        assert_eq!(published(&host, false), None, "a lobby without the field");

        // Start is submitted before its final settings are read.
        assert!(host.submit_start(Vec::new()));
        assert!(by_hand(&host, true));
        assert_eq!(published(&host, true), None);
        host.start_sent_as_auto_ready();
        assert!(!host.take_ready_reask(), "the start is still under way");
        host.abort_start();
        assert_eq!(published(&host, true), Some(false));
        assert!(host.take_ready_reask());
        assert!(!host.take_ready_reask(), "asked once");
    }

    #[test]
    fn an_awaited_accept_calls_once_each_time_it_begins() {
        let mut state = ReadyState::default();
        assert!(!state.await_accept(false, false));
        assert!(state.await_accept(true, false));
        assert!(!state.await_accept(true, false));
        assert!(!state.await_accept(false, false));
        assert!(state.await_accept(true, false));
    }

    #[test]
    fn a_wait_begun_in_front_calls_once_the_player_switches_away() {
        let mut state = ReadyState::default();
        // Joined in front: the room waits, but nobody needs calling yet.
        assert!(!state.await_accept(true, true));
        assert!(!state.await_accept(true, true));
        // Never accepted, switched away: called once.
        assert!(state.await_accept(true, false));
        assert!(!state.await_accept(true, false));
    }

    #[test]
    fn each_host_change_calls_a_guest_still_waited_on() {
        let mut state = ReadyState::default();
        assert!(state.await_accept(true, false));
        state.rearm_accept_call();
        assert!(state.await_accept(true, false));
        assert!(!state.await_accept(true, false));
    }
}
