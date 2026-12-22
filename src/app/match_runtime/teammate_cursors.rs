//! VERA teammate cursors (`[VERA] TeammateCursors=`,
//! `docs/en/teammate-cursors.md`): where the players on the local player's
//! side point on the battlefield.
//!
//! Like beacons and chat this is client-local and out of band. A player's
//! game sends its battlefield pointer to the connected players who share its
//! House or are allied with it both ways, as a small global message that is
//! never acknowledged or sent again: a lost one is replaced by the next.
//! Nothing here reaches the command queue, the lockstep frame, a replay or a
//! saved game, and nothing in the simulation reads it.

use std::collections::BTreeMap;

use crate::app::match_runtime::network_match;
use crate::app::match_runtime::session::MatchSession;
use crate::app::match_runtime::sim_host::SimHost;
use crate::net::lan_messages::ingame::TeammateCursorMessage;
use crate::sim::intern::InternedId;

/// The shortest time between two sends: ten a second.
const SEND_INTERVAL_MS: u64 = 100;
/// A pointer at rest is sent again this often, so a lost message heals.
const KEEPALIVE_MS: u64 = 1_000;
/// A cursor not heard of for this long is no longer drawn.
const EXPIRE_MS: u64 = 2_500;
/// The drawn cursor reaches a received point in this time, a little over the
/// send interval, so it moves without stopping between messages.
const GLIDE_MS: u64 = 120;
/// A sender's older message is dropped only this soon after its newest one:
/// a renewed connection may count from zero again.
const REORDER_MS: u64 = 1_000;

/// One player's cursor, in world pixels.
#[derive(Debug, Clone, Copy)]
struct PeerCursor {
    sequence: u32,
    heard_ms: u64,
    /// `None` once the player points at no battlefield.
    glide: Option<Glide>,
}

#[derive(Debug, Clone, Copy)]
struct Glide {
    from: [f32; 2],
    to: [f32; 2],
}

impl PeerCursor {
    fn position(&self, now_ms: u64) -> Option<[f32; 2]> {
        let glide = self.glide?;
        let age = now_ms.saturating_sub(self.heard_ms);
        if age >= EXPIRE_MS {
            return None;
        }
        let part = age.min(GLIDE_MS) as f32 / GLIDE_MS as f32;
        Some(std::array::from_fn(|axis| {
            glide.from[axis] + (glide.to[axis] - glide.from[axis]) * part
        }))
    }
}

/// What the local player last sent.
#[derive(Debug, Clone, Copy, Default)]
struct Sent {
    point: Option<[i32; 2]>,
    at_ms: Option<u64>,
}

/// The received cursors by participant, and the local pointer's send clock.
#[derive(Debug, Default)]
pub struct TeammateCursors {
    peers: BTreeMap<usize, PeerCursor>,
    sent: Sent,
}

impl TeammateCursors {
    /// The message owed now for the local pointer `point`, in world pixels;
    /// `None` when it points at no battlefield.
    pub fn due(&mut self, point: Option<[i32; 2]>, now_ms: u64) -> Option<TeammateCursorMessage> {
        let since = self.sent.at_ms.map(|at| now_ms.saturating_sub(at));
        let wait = if point != self.sent.point {
            SEND_INTERVAL_MS
        } else if point.is_some() {
            KEEPALIVE_MS
        } else {
            // A lost "gone" message heals by itself: the cursor expires.
            return None;
        };
        if since.is_some_and(|since| since < wait) {
            return None;
        }
        self.sent = Sent {
            point,
            at_ms: Some(now_ms),
        };
        Some(TeammateCursorMessage { point })
    }

    /// Takes participant `source`'s message. Datagrams can overtake each
    /// other, so one older than the newest is dropped.
    pub fn receive(
        &mut self,
        source: usize,
        sequence: u32,
        message: TeammateCursorMessage,
        now_ms: u64,
    ) {
        let last = self.peers.get(&source);
        if last.is_some_and(|last| {
            now_ms.saturating_sub(last.heard_ms) < REORDER_MS
                && sequence.wrapping_sub(last.sequence) as i32 <= 0
        }) {
            return;
        }
        let glide = message.point.map(|point| {
            let to = point.map(|value| value as f32);
            // A cursor that was not shown appears where it is.
            let from = last.and_then(|last| last.position(now_ms)).unwrap_or(to);
            Glide { from, to }
        });
        self.peers.insert(
            source,
            PeerCursor {
                sequence,
                heard_ms: now_ms,
                glide,
            },
        );
    }

    /// Every cursor heard of lately: its participant and world-pixel point.
    pub fn positions(&self, now_ms: u64) -> impl Iterator<Item = (usize, [f32; 2])> + '_ {
        self.peers
            .iter()
            .filter_map(move |(&source, peer)| Some((source, peer.position(now_ms)?)))
    }

    /// Changes whenever the cursors drawn at `now_ms` do, to the pixel.
    pub fn picture_key(&self, now_ms: u64) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for (source, [x, y]) in self.positions(now_ms) {
            (source, x.round() as i32, y.round() as i32).hash(&mut hasher);
        }
        hasher.finish()
    }
}

/// The House participant `source` controls while the local player may trade
/// cursors with it: the same House, or one allied both ways as a shown beacon
/// needs (`beacons::visible_to_player`), and neither defeated.
pub fn teammate_house(
    session: &MatchSession,
    sim_runtime: &SimHost,
    source: usize,
) -> Option<InternedId> {
    if network_match::local_source(session)? == source {
        return None;
    }
    let sim = &sim_runtime.runtime()?.simulation;
    let local = sim.session().current_house()?;
    let owner = sim.interner().get(&session.network_source_owner(source)?)?;
    let ally = |asker, other| {
        crate::sim::combat::combat_weapon::is_ally_by_object(
            Some(sim.house_alliances()),
            sim.interner(),
            asker,
            other,
        )
    };
    let plays = |house| {
        sim.houses()
            .get(&house)
            .is_some_and(|house| !house.is_defeated())
    };
    let teammate = local == owner || (ally(local, owner) && ally(owner, local));
    (teammate && plays(local) && plays(owner)).then_some(owner)
}

/// The connected participants the local player's cursor goes to.
pub fn recipients(session: &MatchSession, sim_runtime: &SimHost) -> Vec<usize> {
    network_match::nodes(session)
        .into_iter()
        .skip(1)
        .filter(|&source| teammate_house(session, sim_runtime, source).is_some())
        .collect()
}

#[cfg(all(test, tests_app_match))]
mod tests {
    use super::*;

    fn at(x: i32, y: i32) -> TeammateCursorMessage {
        TeammateCursorMessage {
            point: Some([x, y]),
        }
    }

    const GONE: TeammateCursorMessage = TeammateCursorMessage { point: None };

    fn shown(cursors: &TeammateCursors, now: u64) -> Vec<(usize, [f32; 2])> {
        cursors.positions(now).collect()
    }

    #[test]
    fn a_moving_pointer_is_sent_ten_times_a_second_and_a_still_one_once() {
        let mut cursors = TeammateCursors::default();
        assert_eq!(cursors.due(None, 0), None, "nothing to take back yet");
        assert_eq!(cursors.due(Some([1, 1]), 0), Some(at(1, 1)));
        assert_eq!(cursors.due(Some([2, 2]), 99), None);
        assert_eq!(cursors.due(Some([3, 3]), 100), Some(at(3, 3)));
        assert_eq!(cursors.due(Some([3, 3]), 1_099), None);
        assert_eq!(cursors.due(Some([3, 3]), 1_100), Some(at(3, 3)));
        assert_eq!(cursors.due(None, 1_200), Some(GONE));
        assert_eq!(cursors.due(None, 60_000), None);
    }

    #[test]
    fn a_received_cursor_appears_in_place_then_glides() {
        let mut cursors = TeammateCursors::default();
        cursors.receive(2, 5, at(100, 40), 1_000);
        assert_eq!(shown(&cursors, 1_000), [(2, [100.0, 40.0])]);
        cursors.receive(2, 6, at(200, 40), 1_200);
        assert_eq!(shown(&cursors, 1_200), [(2, [100.0, 40.0])]);
        assert_eq!(shown(&cursors, 1_260), [(2, [150.0, 40.0])]);
        assert_eq!(shown(&cursors, 1_400), [(2, [200.0, 40.0])]);
        assert_ne!(cursors.picture_key(1_200), cursors.picture_key(1_260));
        assert_eq!(cursors.picture_key(1_400), cursors.picture_key(1_500));
    }

    #[test]
    fn a_cursor_leaves_on_its_message_or_when_it_falls_silent() {
        let mut cursors = TeammateCursors::default();
        cursors.receive(1, 1, at(10, 10), 0);
        cursors.receive(3, 1, at(20, 20), 0);
        cursors.receive(1, 2, GONE, 100);
        assert_eq!(shown(&cursors, 100), [(3, [20.0, 20.0])]);
        assert_eq!(shown(&cursors, 2_500), []);
    }

    #[test]
    fn an_overtaken_message_is_dropped_but_a_restarted_count_is_not() {
        let mut cursors = TeammateCursors::default();
        cursors.receive(1, u32::MAX, at(10, 10), 0);
        cursors.receive(1, 0, at(20, 20), 100);
        cursors.receive(1, u32::MAX, at(10, 10), 110);
        assert_eq!(shown(&cursors, 400), [(1, [20.0, 20.0])]);
        cursors.receive(1, 900, at(30, 30), 500);
        cursors.receive(1, 3, at(40, 40), 1_500);
        assert_eq!(shown(&cursors, 1_700), [(1, [40.0, 40.0])]);
    }

    /// A LAN match of the local player and two others, each with its House
    /// (one for the first two on a `shared_start`), and
    /// the pairs in `allied` holding one-way alliances.
    fn match_of_three(
        shared_start: bool,
        allied: &[(usize, usize)],
        defeated: Option<usize>,
    ) -> (MatchSession, SimHost) {
        use crate::app::match_runtime::session::NetworkReturnContext;
        let mut launch = crate::skirmish_launch::battle_session("CURSOR.MAP", &[]);
        for (index, name) in [(1, "Friend"), (2, "Rival")] {
            let mut guest = launch.local_player().clone();
            guest.raw_slot_index = Some(index);
            guest.slot.color_index = index;
            guest.name = name.into();
            launch.humans.push(guest);
        }
        if shared_start {
            use crate::skirmish_launch::LaunchStartPosition::Position;
            launch.humans[0].slot.start_position = Position(1);
            launch.humans[1].slot.start_position = Position(1);
        }
        let mut session = MatchSession::default();
        session.enter_network(NetworkReturnContext::LanLobby);
        session
            .accept_network_setup(launch, true, Some(7), false)
            .unwrap();
        session.set_network_start_seed(123).unwrap();
        session.prepare_network_timing(2, || 0).unwrap();
        session.freeze_network_start(123, None).unwrap();
        let mut sim = crate::sim::world::Simulation::with_seed(1);
        let owners = [0, 1, 2].map(|source| session.network_source_owner(source).unwrap());
        for (index, owner) in owners.iter().enumerate() {
            let owner = sim.intern(owner);
            if sim.houses().get(&owner).is_some() {
                continue;
            }
            let mut house = crate::sim::house_state::HouseState::new(owner, 0, None, true, 0, 10);
            house.set_is_defeated_for_test(defeated == Some(index));
            sim.houses_mut_for_test().register(house);
            if index == 0 {
                sim.session_mut_for_test()
                    .set_current_house_for_test(Some(owner));
            }
        }
        for &(asker, other) in allied {
            sim.house_alliances_mut_for_test()
                .entry(owners[asker].to_ascii_uppercase())
                .or_default()
                .insert(owners[other].to_ascii_uppercase());
        }
        let mut host = SimHost::without_drivers_for_test();
        host.install(Some(crate::sim::runtime::SimRuntime::from_simulation(sim)));
        (session, host)
    }

    #[test]
    fn only_players_allied_both_ways_and_still_playing_trade_cursors() {
        const NOBODY: [usize; 0] = [];
        let to = |allied: &[(usize, usize)], defeated| {
            let (session, host) = match_of_three(false, allied, defeated);
            recipients(&session, &host)
        };
        assert_eq!(to(&[], None), NOBODY);
        assert_eq!(to(&[(0, 1), (1, 0)], None), [1]);
        assert_eq!(
            to(&[(0, 1), (2, 0)], None),
            NOBODY,
            "one side is not enough"
        );
        assert_eq!(to(&[(0, 1), (1, 0), (0, 2), (2, 0)], None), [1, 2]);
        assert_eq!(to(&[(0, 1), (1, 0)], Some(1)), NOBODY, "a defeated ally");
        assert_eq!(to(&[(0, 1), (1, 0)], Some(0)), NOBODY, "defeated here");
    }

    #[test]
    fn players_sharing_a_start_trade_cursors_without_an_alliance() {
        let (session, host) = match_of_three(true, &[], None);
        assert_eq!(recipients(&session, &host), [1]);
    }
}
