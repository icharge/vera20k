//! What happened in a recorded match and when, for a viewer's timeline. The
//! first pass over the recording ([`super::ahead`]) watches for it; nothing
//! here is part of a world.

use crate::sim::house_state::HouseState;
use crate::sim::intern::InternedId;
use crate::sim::runtime::SimRuntime;
use crate::sim::world::SimSoundEvent;
use std::collections::{BTreeMap, VecDeque};

/// Losses with no longer than this many seconds between them are one event.
const TOGETHER_SECONDS: usize = 10;
/// Units lost by all players within that time, for it to be a big battle.
const BATTLE_LOSSES: u32 = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplayEventKind {
    /// Units lost by every player together.
    Battle { units: u32 },
    BuildingsLost { house: InternedId, count: u32 },
    /// The `[SuperWeaponTypes]` section of a launched superweapon.
    SuperWeapon { house: InternedId, name: String },
    Defeated { house: InternedId },
}

/// One event, from the record after which its first part shows to its last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayEvent {
    pub first: usize,
    pub last: usize,
    pub kind: ReplayEventKind,
}

/// Collects the events of a match that is played from its start.
pub(super) struct EventWatch {
    together: usize,
    /// Units and buildings that each player had lost, as last seen.
    seen: BTreeMap<InternedId, (u32, u32)>,
    /// Units lost within the last [`TOGETHER_SECONDS`], by record.
    recent: VecDeque<(usize, u32)>,
    /// Units lost since the end of the last battle, which may yet go on.
    after_battle: u32,
    events: Vec<ReplayEvent>,
}

fn losses(house: &HouseState) -> (u32, u32) {
    (house.stats().units_lost(), house.stats().buildings_lost())
}

impl EventWatch {
    pub(super) fn new(rate: usize, start: &SimRuntime) -> Self {
        let houses = start.simulation.houses().iter();
        Self {
            together: rate * TOGETHER_SECONDS,
            seen: houses.map(|(&id, house)| (id, losses(house))).collect(),
            recent: VecDeque::new(),
            after_battle: 0,
            events: Vec::new(),
        }
    }

    /// Take in the frame that led to the world after `index` records. Returns
    /// the events so far if it changed them.
    pub(super) fn observe(
        &mut self,
        index: usize,
        runtime: &SimRuntime,
        facts: &[SimSoundEvent],
    ) -> Option<&[ReplayEvent]> {
        let sim = &runtime.simulation;
        let mut changed = false;
        let mut units = 0;
        for (&house, state) in sim.houses().iter() {
            let now = losses(state);
            let before = self.seen.insert(house, now).unwrap_or(now);
            if now == before || state.multiplay_passive() {
                continue;
            }
            units += now.0.wrapping_sub(before.0);
            let buildings = now.1.wrapping_sub(before.1);
            if buildings > 0 {
                self.buildings_lost(index, house, buildings);
                changed = true;
            }
        }
        changed |= units > 0 && self.units_lost(index, units);
        for fact in facts {
            let kind = match *fact {
                SimSoundEvent::PlayerDefeated { house } => ReplayEventKind::Defeated { house },
                SimSoundEvent::SuperWeaponLaunched { owner, sw_type, .. } => {
                    let name = sim.interner().resolve(sw_type);
                    // The big ones, which count down on every screen.
                    let rules = &runtime.resources.rules;
                    if !rules.super_weapon(name).is_some_and(|sw| sw.shows_timer()) {
                        continue;
                    }
                    ReplayEventKind::SuperWeapon {
                        house: owner,
                        name: name.to_owned(),
                    }
                }
                _ => continue,
            };
            self.push(index, index, kind);
            changed = true;
        }
        changed.then_some(&self.events)
    }

    fn push(&mut self, first: usize, last: usize, kind: ReplayEventKind) {
        self.events.push(ReplayEvent { first, last, kind });
    }

    fn buildings_lost(&mut self, index: usize, lost_by: InternedId, lost: u32) {
        let since = index.saturating_sub(self.together);
        for event in self.events.iter_mut().rev() {
            if let ReplayEventKind::BuildingsLost { house, count } = &mut event.kind
                && *house == lost_by
            {
                if event.last < since {
                    break;
                }
                event.last = index;
                *count += lost;
                return;
            }
        }
        let kind = ReplayEventKind::BuildingsLost {
            house: lost_by,
            count: lost,
        };
        self.push(index, index, kind);
    }

    /// Whether a battle began or went on.
    fn units_lost(&mut self, index: usize, lost: u32) -> bool {
        let since = index.saturating_sub(self.together);
        self.recent.push_back((index, lost));
        while self.recent.front().is_some_and(|&(at, _)| at < since) {
            self.recent.pop_front();
        }
        self.after_battle += lost;
        let within: u32 = self.recent.iter().map(|&(_, lost)| lost).sum();
        if within < BATTLE_LOSSES {
            return false;
        }
        let first = self.recent.front().map_or(index, |&(at, _)| at);
        let last_battle = self
            .events
            .iter_mut()
            .rev()
            .find(|event| matches!(event.kind, ReplayEventKind::Battle { .. }));
        if let Some(event) = last_battle
            && let ReplayEventKind::Battle { units } = &mut event.kind
            && event.last >= first
        {
            event.last = index;
            *units += self.after_battle;
        } else {
            self.push(first, index, ReplayEventKind::Battle { units: within });
        }
        self.after_battle = 0;
        true
    }
}

#[cfg(all(test, tests_sim_snapshot))]
mod tests {
    use super::*;
    use crate::sim::house_state::MatchStatistics;
    use crate::sim::world::Simulation;

    /// Two players at one frame a second, so that ten records are together.
    fn match_of_two() -> (SimRuntime, [InternedId; 2], EventWatch) {
        let mut sim = Simulation::with_seed(5);
        let houses = ["Ann", "Bob"].map(|name| {
            let id = sim.intern(name);
            let house = HouseState::new(id, 0, Some(id), true, 1000, 10);
            sim.houses_mut_for_test().register(house);
            id
        });
        let runtime = SimRuntime::from_simulation(sim);
        let watch = EventWatch::new(1, &runtime);
        (runtime, houses, watch)
    }

    fn lose(runtime: &mut SimRuntime, house: InternedId, units: u32, buildings: u32) {
        let houses = runtime.simulation.houses_mut_for_test();
        let house = houses.get_mut(&house).unwrap();
        let (had_units, had_buildings) = losses(house);
        house.set_stats_for_test(MatchStatistics::from_totals_for_test(
            0,
            0,
            had_units + units,
            had_buildings + buildings,
            0,
        ));
    }

    #[test]
    fn buildings_lost_close_together_are_one_event_for_each_player() {
        let (mut runtime, [ann, bob], mut watch) = match_of_two();
        assert_eq!(watch.observe(1, &runtime, &[]), None);
        for (index, house, count) in [(5, ann, 1), (9, bob, 1), (15, ann, 2), (40, ann, 1)] {
            lose(&mut runtime, house, 0, count);
            assert!(watch.observe(index, &runtime, &[]).is_some());
        }
        let event = |first, last, house, count| ReplayEvent {
            first,
            last,
            kind: ReplayEventKind::BuildingsLost { house, count },
        };
        assert_eq!(
            watch.events,
            [event(5, 15, ann, 3), event(9, 9, bob, 1), event(40, 40, ann, 1)]
        );
    }

    #[test]
    fn a_battle_counts_every_unit_lost_between_its_ends() {
        let (mut runtime, [ann, bob], mut watch) = match_of_two();
        for (index, house, units) in [
            (3, ann, 4),
            (30, ann, 5),
            (33, bob, 5), // Ten within ten seconds: it began at 30.
            (41, ann, 1), // Only six by now,
            (43, bob, 4), // then ten again, with the one between.
            (90, ann, 9), // Not enough.
        ] {
            lose(&mut runtime, house, units, 0);
            watch.observe(index, &runtime, &[]);
        }
        let battle = ReplayEvent {
            first: 30,
            last: 43,
            kind: ReplayEventKind::Battle { units: 15 },
        };
        assert_eq!(watch.events, [battle]);
    }

    #[test]
    fn a_defeat_is_an_event_and_other_sounds_are_not() {
        let (runtime, [ann, bob], mut watch) = match_of_two();
        let facts = [
            SimSoundEvent::GameSpeedChanged { house: ann },
            SimSoundEvent::PlayerDefeated { house: bob },
        ];
        assert_eq!(watch.observe(7, &runtime, &facts[..1]), None);
        let defeat = ReplayEvent {
            first: 8,
            last: 8,
            kind: ReplayEventKind::Defeated { house: bob },
        };
        assert_eq!(watch.observe(8, &runtime, &facts), Some(&[defeat][..]));
    }
}
