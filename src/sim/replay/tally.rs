//! What each player has, earned, destroyed and lost over a match, for a
//! viewer's statistics. It only reads the worlds that it is shown; nothing
//! here is part of one.

use crate::map::entities::EntityCategory;
use crate::sim::house_state::HouseState;
use crate::sim::intern::InternedId;
use crate::sim::production::power_balance_for_owner;
use crate::sim::runtime::SimRuntime;
use std::collections::{HashMap, VecDeque};

/// Income is what came in over the last minute.
const INCOME_SECONDS: usize = 60;

/// One player's figures at one moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HouseTotals {
    pub cash: i64,
    pub power_output: i32,
    pub power_drain: i32,
    /// Every credit gained: ore, oil, crates and refunds.
    pub earned: i64,
    pub spent: i64,
    pub income: i64,
    /// The value of what the player destroyed and lost.
    pub destroyed: i64,
    pub lost: i64,
    pub score: i64,
    pub built: u32,
    pub units_killed: u32,
    pub units_lost: u32,
    pub buildings_killed: u32,
    pub buildings_lost: u32,
    /// The value of the fighting units, and of everything.
    pub army: i64,
    pub assets: i64,
    pub harvesters: u32,
    pub derricks: u32,
    /// The part of the map uncovered, in percent, as last asked for. `None`
    /// for a computer player.
    pub vision: Option<u32>,
}

/// Every player's figures after `at` records.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchTotals {
    pub at: usize,
    pub houses: Vec<(InternedId, HouseTotals)>,
}

impl MatchTotals {
    pub fn of(&self, house: InternedId) -> Option<&HouseTotals> {
        let found = self.houses.iter().find(|(id, _)| *id == house);
        found.map(|(_, totals)| totals)
    }
}

#[derive(Clone, Copy)]
struct Seen {
    owner: InternedId,
    value: i64,
    structure: bool,
}

/// What the objects of one player are worth now.
#[derive(Default)]
struct Holding {
    army: i64,
    assets: i64,
    harvesters: u32,
    derricks: u32,
}

#[derive(Default)]
struct Account {
    /// Money and spending when first seen: `earned` counts from there.
    base: Option<i64>,
    earned: i64,
    /// What had been earned at each second of the last minute.
    minute: VecDeque<(usize, i64)>,
    destroyed: i64,
    lost: i64,
    kills: u32,
    units_lost: u32,
    buildings_lost: u32,
    vision: Option<u32>,
}

/// Follows a match from world to world.
pub struct MatchTally {
    /// Records in one second.
    rate: usize,
    started: bool,
    objects: HashMap<u64, Seen>,
    accounts: HashMap<InternedId, Account>,
    /// Cells of the map, counted once.
    cells: Option<u32>,
}

fn plays(runtime: &SimRuntime, id: InternedId, house: &HouseState) -> bool {
    !house.multiplay_passive() && !runtime.simulation.session().is_observer_house(id)
}

impl MatchTally {
    pub fn new(rate: usize) -> Self {
        Self {
            rate: rate.max(1),
            started: false,
            objects: HashMap::new(),
            accounts: HashMap::new(),
            cells: None,
        }
    }

    /// Take in the world after `at` records. Worlds may be left out: what was
    /// built and lost between two of them stays uncounted, no more.
    pub fn observe(&mut self, at: usize, runtime: &SimRuntime, vision: bool) -> MatchTotals {
        let mut holdings = self.objects(runtime);
        if vision {
            self.look(runtime);
        }
        let sim = &runtime.simulation;
        let mut houses = Vec::new();
        for (&id, house) in sim.houses().iter() {
            if !plays(runtime, id, house) {
                continue;
            }
            let (stats, economy) = (house.stats(), house.economy());
            let holding = holdings.remove(&id).unwrap_or_default();
            let account = self.accounts.entry(id).or_default();
            let cash = i64::from(economy.available_money());
            let spent = i64::from(economy.spent_credits());
            account.earned = cash + spent - *account.base.get_or_insert(cash + spent);
            let (power_output, power_drain) = power_balance_for_owner(
                sim,
                &runtime.resources.rules,
                sim.interner().resolve(id),
            );
            houses.push((
                id,
                HouseTotals {
                    cash,
                    power_output,
                    power_drain,
                    earned: account.earned,
                    spent,
                    income: account.income(at, self.rate),
                    destroyed: account.destroyed,
                    lost: account.lost,
                    score: economy.score().into(),
                    built: stats.built(),
                    units_killed: stats.units_killed(),
                    units_lost: stats.units_lost(),
                    buildings_killed: stats.buildings_killed(),
                    buildings_lost: stats.buildings_lost(),
                    army: holding.army,
                    assets: holding.assets,
                    harvesters: holding.harvesters,
                    derricks: holding.derricks,
                    vision: account.vision,
                },
            ));
        }
        MatchTotals { at, houses }
    }

    /// Note what is gone since the last world, and value what is there.
    fn objects(&mut self, runtime: &SimRuntime) -> HashMap<InternedId, Holding> {
        let sim = &runtime.simulation;
        let rules = &runtime.resources.rules;
        let mut holdings: HashMap<InternedId, Holding> = HashMap::new();
        let mut objects = HashMap::with_capacity(self.objects.len());
        let mut types = HashMap::new();
        for (_, entity, core) in sim.entities().iter_with_core() {
            if !core.is_alive() {
                continue;
            }
            let type_id = entity.type_ref();
            let (value, harvests, pays, fights) = *types.entry(type_id).or_insert_with(|| {
                let object = rules.object(sim.interner().resolve(type_id));
                (
                    i64::from(object.map_or(0, |object| object.cost.max(0))),
                    // A Slave Miner, driving or deployed.
                    object.is_some_and(|object| object.harvester || object.enslaves.is_some()),
                    object.is_some_and(|object| object.produce_cash_amount > 0),
                    // A Slave Miner's slaves are part of the miner.
                    object.is_none_or(|object| object.deploys_into.is_none() && !object.slaved),
                )
            });
            let owner = entity.owner();
            let structure = entity.category() == EntityCategory::Structure;
            let seen = Seen {
                owner,
                value,
                structure,
            };
            objects.insert(entity.stable_id(), seen);
            if core.status().in_limbo() {
                continue;
            }
            let holding = holdings.entry(owner).or_default();
            holding.assets += value;
            holding.harvesters += u32::from(harvests);
            if structure {
                holding.derricks += u32::from(pays);
            } else if fights && !harvests {
                holding.army += value;
            }
        }
        self.losses(runtime, &objects);
        self.objects = objects;
        holdings
    }

    /// An object that is gone was lost only as far as its owner's count of
    /// losses rose: a sale is no loss. Its value goes to those whose kills
    /// rose.
    fn losses(&mut self, runtime: &SimRuntime, now: &HashMap<u64, Seen>) {
        let mut left = HashMap::new();
        let mut killers = Vec::new();
        for (&id, house) in runtime.simulation.houses().iter() {
            let stats = house.stats();
            let account = self.accounts.entry(id).or_default();
            let units = stats.units_lost().saturating_sub(account.units_lost);
            let buildings = stats.buildings_lost().saturating_sub(account.buildings_lost);
            let kills = stats.kills().saturating_sub(account.kills);
            account.units_lost = stats.units_lost();
            account.buildings_lost = stats.buildings_lost();
            account.kills = stats.kills();
            if self.started {
                left.insert(id, (units, buildings));
                if kills > 0 {
                    killers.push((id, i64::from(kills)));
                }
            }
        }
        self.started = true;
        if left.values().all(|&counts| counts == (0, 0)) {
            return;
        }
        let mut gone: Vec<_> = self
            .objects
            .iter()
            .filter(|&(id, seen)| now.get(id).is_none_or(|now| now.owner != seen.owner))
            .map(|(&id, &seen)| (id, seen))
            .collect();
        gone.sort_by_key(|&(id, _)| id);
        let mut value = 0;
        for (_, seen) in gone {
            let Some((units, buildings)) = left.get_mut(&seen.owner) else {
                continue;
            };
            let left = if seen.structure { buildings } else { units };
            if *left == 0 {
                continue;
            }
            *left -= 1;
            value += seen.value;
            if let Some(account) = self.accounts.get_mut(&seen.owner) {
                account.lost += seen.value;
            }
        }
        let kills: i64 = killers.iter().map(|&(_, kills)| kills).sum();
        for (id, share) in killers {
            if let Some(account) = self.accounts.get_mut(&id) {
                account.destroyed += value * share / kills;
            }
        }
    }

    /// Count how much of the map each player has uncovered.
    fn look(&mut self, runtime: &SimRuntime) {
        let sim = &runtime.simulation;
        let fog = sim.fog();
        let every = || (0..fog.height()).flat_map(|y| (0..fog.width()).map(move |x| (x, y)));
        if self.cells.is_none() {
            self.cells = sim.resolved_terrain().map(|grid| {
                every().filter(|&(x, y)| grid.cell(x, y).is_some()).count() as u32
            });
        }
        let Some(cells) = self.cells.filter(|&cells| cells > 0) else {
            return;
        };
        for (&id, house) in sim.houses().iter() {
            // A computer player's map is not uncovered: it plays without one.
            if house.is_human() && plays(runtime, id, house) {
                let seen = every().filter(|&(x, y)| fog.is_cell_revealed(id, x, y)).count();
                let account = self.accounts.entry(id).or_default();
                account.vision = Some((seen as u32).min(cells) * 100 / cells);
            }
        }
    }
}

impl Account {
    fn income(&mut self, at: usize, rate: usize) -> i64 {
        if self.minute.back().is_none_or(|&(last, _)| at >= last + rate) {
            self.minute.push_back((at, self.earned));
        }
        let since = at.saturating_sub(INCOME_SECONDS * rate);
        while self.minute.get(1).is_some_and(|&(second, _)| second <= since) {
            self.minute.pop_front();
        }
        self.earned - self.minute.front().map_or(0, |&(_, earned)| earned)
    }
}

#[cfg(all(test, tests_sim_snapshot))]
mod tests {
    use super::*;
    use crate::sim::house_state::MatchStatistics;
    use crate::sim::world::Simulation;

    /// Two players at one record a second.
    fn match_of_two() -> (SimRuntime, [InternedId; 2], MatchTally) {
        let mut sim = Simulation::with_seed(5);
        let houses = ["Ann", "Bob"].map(|name| {
            let id = sim.intern(name);
            let house = HouseState::new(id, 0, Some(id), true, 1000, 10);
            sim.houses_mut_for_test().register(house);
            id
        });
        (SimRuntime::from_simulation(sim), houses, MatchTally::new(1))
    }

    #[test]
    fn income_is_what_came_in_over_the_last_minute() {
        let mut account = Account::default();
        // 100 every second.
        for second in 0..200usize {
            account.earned = second as i64 * 100;
            let income = account.income(second, 1);
            assert_eq!(income, second.min(60) as i64 * 100, "{second}");
        }
        // Nothing more comes in.
        assert_eq!(account.income(230, 1), 2900);
        assert_eq!(account.income(300, 1), 0);
    }

    #[test]
    fn only_a_counted_loss_is_one_and_it_goes_to_the_killer() {
        let (mut runtime, [ann, bob], mut tally) = match_of_two();
        tally.observe(0, &runtime, false);
        let tank = |owner| Seen {
            owner,
            value: 700,
            structure: false,
        };
        // Two of Ann's tanks and one of Bob's are gone, but only one of Ann's
        // counts as lost.
        tally.objects = HashMap::from([(1, tank(ann)), (2, tank(ann)), (3, tank(bob))]);
        let mut count = |house, kills, lost| {
            let houses = runtime.simulation.houses_mut_for_test();
            let stats = MatchStatistics::from_totals_for_test(kills, 0, lost, 0, 0);
            houses.get_mut(&house).unwrap().set_stats_for_test(stats);
        };
        count(ann, 0, 1);
        count(bob, 1, 0);
        let totals = tally.observe(1, &runtime, false);
        let value = |house| {
            let totals = totals.of(house).unwrap();
            (totals.destroyed, totals.lost)
        };
        assert_eq!((value(ann), value(bob)), ((0, 700), (700, 0)));
    }
}
