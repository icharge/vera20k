//! The last moments of a replay, kept as the frames they were drawn from, so
//! that dragging the timeline shows them at once, forwards and backwards. The
//! simulation only runs forwards; the released timeline jumps it as before.
//!
//! A moment holds the objects, the effects the simulation keeps (anims, smoke,
//! shots) and the ones only the screen has (lasers, bolts, trails, flashes).
//! What a draw reads beside them (terrain, overlays, fog) stays the displayed
//! world's.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::app::match_diagnostics::ReplayMoment;
use crate::app::presentation::combat_lights::CombatLightRuntime;
use crate::app::presentation::electric_bolts::ElectricBolts;
use crate::app::presentation::frame::{ObjectRecord, PresentationFrame};
use crate::app::presentation::lasers::Lasers;
use crate::app::presentation::line_trails::LineTrails;
use crate::app::presentation::radiation_beams::RadiationBeams;
use crate::sim::intern::InternedId;
use crate::sim::world::MomentEffects;

/// Moments kept for each second of the recorded match.
const RATE: usize = 15;
/// Seconds kept on either side of the displayed world, and how many of them
/// next to it keep every moment. Farther ones start with every second moment,
/// about one pixel of a short match's timeline.
const SECONDS: usize = 60;
const CLOSE_SECONDS: usize = 10;
const SPACING: usize = 2;
/// A picture stands for a dragged time at most this many moments away: a fast
/// replay draws fewer of them.
const GAP: usize = RATE;
const MAX_BYTES: usize = 128 << 20;

/// Whose eyes the frames were captured through.
type View = (Option<InternedId>, bool);

/// The effects only the screen has: they step with each composite, not with
/// the simulation.
#[derive(Clone, Default)]
pub(super) struct ScreenEffects {
    pub(super) lasers: Lasers,
    pub(super) electric_bolts: ElectricBolts,
    pub(super) radiation_beams: RadiationBeams,
    pub(super) line_trails: LineTrails,
    pub(super) combat_lights: CombatLightRuntime,
    pub(super) anim_intensities: BTreeMap<u64, i32>,
}

/// What a draw reads of one moment.
#[derive(Clone)]
pub(super) struct Moment {
    pub(super) frame: Arc<PresentationFrame>,
    pub(super) effects: Arc<MomentEffects>,
    pub(super) screen: Arc<ScreenEffects>,
}

pub(super) struct ReplayHistory {
    moments: BTreeMap<usize, Moment>,
    /// The effects of the moment kept last.
    last: Option<Arc<MomentEffects>>,
    bytes: usize,
    budget: usize,
    /// One moment in this many is kept outside the close seconds. It grows
    /// when large armies would not fit the budget.
    spacing: usize,
    view: Option<View>,
    /// The kept moment drawn instead of the displayed world, and its time.
    shown: Option<(usize, Moment)>,
    /// Whether a kept moment stands for the dragged time.
    near: bool,
}

impl Default for ReplayHistory {
    fn default() -> Self {
        Self {
            moments: BTreeMap::new(),
            last: None,
            bytes: 0,
            budget: MAX_BYTES,
            spacing: SPACING,
            view: None,
            shown: None,
            near: false,
        }
    }
}

fn bytes(moment: &Moment) -> usize {
    let frame: &PresentationFrame = &moment.frame;
    std::mem::size_of_val(frame)
        + frame.objects().len() * std::mem::size_of::<ObjectRecord>()
        + moment.effects.bytes()
}

impl ReplayHistory {
    /// The past or coming moment to draw instead of the displayed world.
    pub(super) fn shown(&self) -> Option<&Moment> {
        self.shown.as_ref().map(|(_, moment)| moment)
    }

    /// The first and last kept moments, in frames of a replay played at
    /// `rate`.
    pub(super) fn kept(&self, rate: usize) -> Option<(usize, usize)> {
        let (first, _) = self.moments.first_key_value()?;
        let (last, _) = self.moments.last_key_value()?;
        let frame = |index: usize| index * rate.max(1) / RATE;
        (last > first).then(|| (frame(*first), frame(*last)))
    }

    /// Whether a kept moment stands for the dragged time. If none does, the
    /// world itself has to come there.
    pub(super) fn near(&self) -> bool {
        self.near
    }

    /// Keep the `displayed` world's moment, and choose what the next draw shows.
    /// Without a `target` that is the displayed world; a target that no kept
    /// moment is near leaves the picture as it stands, until the displayed
    /// world is closer to it.
    pub(super) fn update(
        &mut self,
        moment: ReplayMoment,
        view: View,
        displayed: impl FnOnce(Option<&MomentEffects>) -> Option<Moment>,
    ) {
        if self.view != Some(view) {
            *self = Self {
                view: Some(view),
                ..Self::default()
            };
        }
        let at = |index: usize| index * RATE / moment.rate.max(1);
        let Some(target) = moment.target.map(at) else {
            self.shown = None;
            self.near = false;
            self.keep(at(moment.displayed), displayed);
            return;
        };
        let near = |(&index, kept): (&usize, &Moment)| {
            (index.abs_diff(target) <= GAP).then(|| (index, kept.clone()))
        };
        let before = self.moments.range(..=target).next_back().and_then(near);
        let after = self.moments.range(target..).next().and_then(near);
        let nearest = before
            .into_iter()
            .chain(after)
            .min_by_key(|(index, _)| index.abs_diff(target));
        self.near = nearest.is_some();
        let world = at(moment.displayed).abs_diff(target);
        if nearest.is_some() {
            self.shown = nearest;
        } else if (self.shown.as_ref()).is_some_and(|(index, _)| world < index.abs_diff(target)) {
            self.shown = None;
        }
    }

    fn keep(
        &mut self,
        now: usize,
        displayed: impl FnOnce(Option<&MomentEffects>) -> Option<Moment>,
    ) {
        if !self.moments.contains_key(&now)
            && let Some(moment) = displayed(self.last.as_deref())
        {
            self.bytes += bytes(&moment);
            self.last = Some(Arc::clone(&moment.effects));
            self.moments.insert(now, moment);
        }
        self.thin(now);
        while self.bytes > self.budget && self.spacing < GAP {
            self.spacing = (self.spacing * 2).min(GAP);
            self.thin(now);
        }
        while self.bytes > self.budget
            && let (Some((&first, _)), Some((&last, _))) = (
                self.moments.first_key_value(),
                self.moments.last_key_value(),
            )
        {
            let far = if now.abs_diff(first) >= now.abs_diff(last) {
                first
            } else {
                last
            };
            if far == now {
                break;
            }
            if let Some(moment) = self.moments.remove(&far) {
                self.bytes -= bytes(&moment);
            }
        }
    }

    /// Drop what is too far from `now`, and what stands too close together
    /// outside the close seconds.
    fn thin(&mut self, now: usize) {
        let Self {
            moments,
            bytes: total,
            spacing,
            ..
        } = self;
        let mut last = None;
        moments.retain(|&index, moment| {
            let far = now.abs_diff(index);
            let group = Some(index / *spacing);
            let keep = far <= RATE * CLOSE_SECONDS || far <= RATE * SECONDS && last != group;
            if keep {
                last = group;
            } else {
                *total -= bytes(moment);
            }
            keep
        });
    }

    /// Moments kept, and about how many bytes they hold.
    pub(super) fn size(&self) -> (usize, usize) {
        (self.moments.len(), self.bytes)
    }
}

#[cfg(all(test, tests_app_presentation))]
mod tests {
    use super::*;
    use crate::app::match_runtime::sim_host::{SimHost, SimWrite};
    use crate::app::presentation::frame_cache::PresentationFrameCache;
    use crate::sim::runtime::SimRuntime;
    use crate::sim::world::Simulation;

    fn moment(displayed: usize, target: Option<usize>) -> Option<ReplayMoment> {
        Some(ReplayMoment {
            displayed,
            target,
            rate: 45,
        })
    }

    fn show(cache: &mut PresentationFrameCache, host: &SimHost, moment: Option<ReplayMoment>) {
        cache.show_replay_moment(host, moment, ScreenEffects::default);
    }

    /// Play `frames` at 45 a second, drawing each, and return their pictures.
    fn play(
        cache: &mut PresentationFrameCache,
        host: &mut SimHost,
        frames: std::ops::Range<usize>,
    ) -> Vec<Arc<PresentationFrame>> {
        frames
            .map(|index| {
                host.write_sim(SimWrite::Tick);
                show(cache, host, moment(index, None));
                cache.frame(host).unwrap()
            })
            .collect()
    }

    fn played(frames: usize) -> (PresentationFrameCache, SimHost, Vec<Arc<PresentationFrame>>) {
        let mut host = SimHost::without_drivers_for_test();
        host.install(Some(SimRuntime::from_simulation(Simulation::with_seed(3))));
        let mut cache = PresentationFrameCache::default();
        let drawn = play(&mut cache, &mut host, 0..frames);
        (cache, host, drawn)
    }

    #[test]
    fn dragging_shows_the_kept_moments_both_ways_and_release_the_world() {
        let (mut cache, host, drawn) = played(3600);
        let now = cache.frame(&host).unwrap();
        // The last 10 seconds keep every moment, the minute every second one.
        let close = [(3300, 3300), (3302, 3300), (3303, 3303), (3570, 3570)];
        let far = [(1200, 1200), (1203, 1200), (1206, 1206), (900, 900)];
        for (target, shown) in close.into_iter().chain(far) {
            show(&mut cache, &host, moment(3599, Some(target)));
            let frame = cache.frame(&host).unwrap();
            assert!(Arc::ptr_eq(&frame, &drawn[shown]), "{target}");
        }
        // Past the kept seconds the last picture stands.
        show(&mut cache, &host, moment(3599, Some(20)));
        assert!(Arc::ptr_eq(&cache.frame(&host).unwrap(), &drawn[900]));
        show(&mut cache, &host, moment(3599, None));
        assert!(Arc::ptr_eq(&cache.frame(&host).unwrap(), &now));
    }

    #[test]
    fn a_dragged_moment_brings_its_effects_and_release_the_displayed_ones() {
        use crate::app::presentation::combat_lights::CombatLight;
        use crate::app::presentation::state_owners::MatchEffectsPresentation;
        use crate::render::locomotor_visual::HighTerrainLift;
        use crate::rules::{art_data::ArtRegistry, ini_parser::IniFile, ruleset::RuleSet};
        use crate::sim::{anim_class::AnimWorldCoord, components::AnimClassSpawnDescriptor};

        let rules_ini = IniFile::from_str("[Animations]\n0=FIRE\n");
        let art_ini = IniFile::from_str("[FIRE]\nEnd=20\n");
        let mut rules = RuleSet::from_ini_with_fixed_art_for_test(&rules_ini, &art_ini).unwrap();
        rules.install_art_data(ArtRegistry::from_ini(&art_ini));
        rules.bind_anim_frame_count_for_test("FIRE", 20);
        let mut host = SimHost::without_drivers_for_test();
        host.install(Some(SimRuntime::from_simulation(Simulation::with_seed(3))));
        let mut effects =
            MatchEffectsPresentation::new(HighTerrainLift::Native, Default::default());
        let tick = |host: &mut SimHost| {
            let live = host.write_sim(SimWrite::Tick).unwrap();
            live.advance_frame_for_tooling(&[], 67).unwrap();
        };
        for index in 0..30 {
            tick(&mut host);
            effects.show_replay_moment(&mut host, moment(index, None));
        }
        let live = &mut host.write_sim(SimWrite::Tick).unwrap().simulation;
        let coord = AnimWorldCoord {
            x: 16512,
            y: 16512,
            z: 0,
        };
        let (rx, ry, sub_x, sub_y, z) = coord.to_cell_sub_z();
        let fire = live.intern("FIRE");
        let fire = AnimClassSpawnDescriptor::new(fire, rx, ry, sub_x, sub_y, z);
        let fire = live.spawn_anim_at_world(&rules, fire, coord).unwrap();
        let flash = CombatLight {
            coord: crate::sim::projectile::ProjectileCoord::new(0, 0, 0),
            stage: 0,
            base_size: 1,
            flags: 0,
        };
        effects.combat_lights_mut().commit_frame([flash]);
        assert!(!effects.show_replay_moment(&mut host, moment(30, None)));

        // What a draw reads: the fire, the flash and the frame.
        let drawn = |host: &SimHost, effects: &MatchEffectsPresentation| {
            let sim = &host.presentation().unwrap().simulation;
            let fire = sim.anim(fire).is_some();
            (
                fire,
                effects.combat_lights().len(),
                sim.session().binary_frame(),
            )
        };
        assert_eq!(drawn(&host, &effects), (true, 1, 30));
        for (target, seen) in [
            (9, (false, 0, 10)),
            (30, (true, 1, 30)),
            (15, (false, 0, 16)),
        ] {
            assert!(effects.show_replay_moment(&mut host, moment(30, Some(target))));
            assert_eq!(drawn(&host, &effects), seen, "{target}");
            // The live world is not touched.
            let live = &host.home_runtime().unwrap().simulation;
            assert!(live.anim(fire).is_some());
            assert_eq!(live.session().binary_frame(), 30);
        }
        assert!(!effects.show_replay_moment(&mut host, moment(30, None)));
        assert_eq!(drawn(&host, &effects), (true, 1, 30));

        // Taken back to before the fire's name was met, a drag forward to the
        // fire still reads it.
        host.install(Some(SimRuntime::from_simulation(Simulation::with_seed(3))));
        assert!(!effects.show_replay_moment(&mut host, moment(3, None)));
        assert!(effects.show_replay_moment(&mut host, moment(3, Some(30))));
        let sim = &host.presentation().unwrap().simulation;
        assert_eq!(
            sim.interner().resolve(sim.anim(fire).unwrap().type_id()),
            "FIRE"
        );
        assert!(!effects.show_replay_moment(&mut host, moment(3, None)));
        let sim = &host.presentation().unwrap().simulation;
        assert!(sim.interner().get("FIRE").is_none());

        // Released on another world, the old world's flash does not return.
        assert!(effects.show_replay_moment(&mut host, moment(3, Some(30))));
        host.install(Some(SimRuntime::from_simulation(Simulation::with_seed(3))));
        effects.reset_for_load();
        assert!(!effects.show_replay_moment(&mut host, moment(9, None)));
        assert_eq!(drawn(&host, &effects), (false, 0, 0));
    }

    #[test]
    fn a_far_jump_keeps_the_displayed_world_until_it_is_reached() {
        let (mut cache, host, _) = played(3600);
        let now = cache.frame(&host).unwrap();
        show(&mut cache, &host, moment(3599, Some(100)));
        assert!(Arc::ptr_eq(&cache.frame(&host).unwrap(), &now));
    }

    #[test]
    fn a_world_that_came_to_the_dragged_time_replaces_the_last_picture() {
        let (mut cache, mut host, drawn) = played(3600);
        show(&mut cache, &host, moment(3599, Some(900)));
        assert!(cache.keeps_replay_target());
        show(&mut cache, &host, moment(3599, Some(90)));
        assert!(!cache.keeps_replay_target());
        assert!(Arc::ptr_eq(&cache.frame(&host).unwrap(), &drawn[900]));
        // The world arrives at 2 seconds while the timeline is still held.
        host.write_sim(SimWrite::Tick);
        show(&mut cache, &host, moment(90, Some(90)));
        let frame = cache.frame(&host).unwrap();
        assert!(!Arc::ptr_eq(&frame, &drawn[900]));
        // Back among the kept moments, the pictures serve again.
        show(&mut cache, &host, moment(90, Some(3000)));
        assert!(cache.keeps_replay_target());
        assert!(Arc::ptr_eq(&cache.frame(&host).unwrap(), &drawn[3000]));
    }

    #[test]
    fn a_jump_back_leaves_the_moments_after_it() {
        let (mut cache, mut host, drawn) = played(900);
        play(&mut cache, &mut host, 600..601);
        show(&mut cache, &host, moment(600, Some(840)));
        assert!(Arc::ptr_eq(&cache.frame(&host).unwrap(), &drawn[840]));
    }

    #[test]
    fn large_armies_keep_the_whole_minute_in_fewer_moments() {
        let mut host = SimHost::without_drivers_for_test();
        host.install(Some(SimRuntime::from_simulation(Simulation::with_seed(3))));
        let frame = PresentationFrameCache::default().frame(&host).unwrap();
        let kept = Moment {
            frame,
            effects: Arc::new(host.home_runtime().unwrap().simulation.moment_effects(None)),
            screen: Default::default(),
        };
        let mut history = ReplayHistory {
            budget: 300 * bytes(&kept),
            ..Default::default()
        };
        for now in 0..2000 {
            history.keep(now, |_| Some(kept.clone()));
        }
        assert!(history.bytes <= history.budget);
        assert_eq!(history.bytes, history.moments.len() * bytes(&kept));
        let indexes: Vec<_> = history.moments.keys().copied().collect();
        assert!(indexes[0] <= 1999 - RATE * SECONDS + GAP);
        assert!(indexes.windows(2).all(|pair| pair[1] - pair[0] <= GAP));
        assert!(indexes.contains(&1999) && indexes.contains(&1850));

        // Too little even for that: the farthest go, the newest stay.
        history.budget = 50 * bytes(&kept);
        history.keep(2000, |_| Some(kept.clone()));
        assert_eq!(
            history.moments.keys().copied().collect::<Vec<_>>(),
            Vec::from_iter(1951..=2000)
        );
    }

    #[test]
    fn another_view_or_no_replay_forgets_the_moments() {
        let (mut cache, mut host, drawn) = played(300);
        let observer = |host: &mut SimHost, on| {
            let sim = &mut host.write_sim(SimWrite::Presentation).unwrap().simulation;
            sim.set_replay_observer(on);
        };
        observer(&mut host, true);
        show(&mut cache, &host, moment(299, None));
        show(&mut cache, &host, moment(299, Some(200)));
        assert!(!Arc::ptr_eq(&cache.frame(&host).unwrap(), &drawn[198]));

        let (mut cache, host, drawn) = played(300);
        show(&mut cache, &host, None);
        show(&mut cache, &host, moment(0, Some(200)));
        assert!(!Arc::ptr_eq(&cache.frame(&host).unwrap(), &drawn[198]));
    }
}
