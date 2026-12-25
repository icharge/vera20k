//! The last moments of a replay, kept as the frames they were drawn from, so
//! that dragging the timeline shows them at once, forwards and backwards. The
//! simulation only runs forwards; the released timeline jumps it as before.
//!
//! A frame holds the objects. What a draw reads beside it (terrain, overlays,
//! shots in flight) stays the displayed world's.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::app::match_diagnostics::ReplayMoment;
use crate::app::presentation::frame::{ObjectRecord, PresentationFrame};
use crate::sim::intern::InternedId;

/// Moments kept for each second of the recorded match.
const RATE: usize = 15;
/// Seconds kept on either side of the displayed world.
const SECONDS: usize = 10;
/// A picture stands for a dragged time at most this many moments away: a fast
/// replay draws fewer of them.
const GAP: usize = RATE;
const MAX_BYTES: usize = 128 << 20;

/// Whose eyes the frames were captured through.
type View = (Option<InternedId>, bool);

#[derive(Default)]
pub(super) struct ReplayHistory {
    moments: BTreeMap<usize, Arc<PresentationFrame>>,
    bytes: usize,
    view: Option<View>,
    shown: Option<Arc<PresentationFrame>>,
}

fn bytes(frame: &PresentationFrame) -> usize {
    frame.objects().len() * std::mem::size_of::<ObjectRecord>()
}

impl ReplayHistory {
    /// The past or coming moment to draw instead of the displayed world.
    pub(super) fn shown(&self) -> Option<&Arc<PresentationFrame>> {
        self.shown.as_ref()
    }

    /// Keep the displayed world's frame, and choose what the next draw shows.
    /// Without a `target` that is the displayed world; a target that no kept
    /// moment is near leaves the picture as it stands.
    pub(super) fn update(
        &mut self,
        moment: ReplayMoment,
        view: View,
        displayed: Option<Arc<PresentationFrame>>,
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
            self.keep(at(moment.displayed), displayed);
            return;
        };
        let near = |(&index, frame): (&usize, &Arc<PresentationFrame>)| {
            (index.abs_diff(target) <= GAP).then(|| (index.abs_diff(target), Arc::clone(frame)))
        };
        let before = self.moments.range(..=target).next_back().and_then(near);
        let after = self.moments.range(target..).next().and_then(near);
        if let Some((_, frame)) = before.into_iter().chain(after).min_by_key(|(far, _)| *far) {
            self.shown = Some(frame);
        }
    }

    fn keep(&mut self, now: usize, displayed: Option<Arc<PresentationFrame>>) {
        if let Some(frame) = displayed
            && !self.moments.contains_key(&now)
        {
            self.bytes += bytes(&frame);
            self.moments.insert(now, frame);
        }
        while let (Some((&first, _)), Some((&last, _))) =
            (self.moments.first_key_value(), self.moments.last_key_value())
        {
            let far = if now.abs_diff(first) >= now.abs_diff(last) {
                first
            } else {
                last
            };
            if far == now || self.bytes <= MAX_BYTES && now.abs_diff(far) <= RATE * SECONDS {
                break;
            }
            if let Some(frame) = self.moments.remove(&far) {
                self.bytes -= bytes(&frame);
            }
        }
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

    /// Play `frames` at 45 a second, drawing each, and return their pictures.
    fn play(
        cache: &mut PresentationFrameCache,
        host: &mut SimHost,
        frames: std::ops::Range<usize>,
    ) -> Vec<Arc<PresentationFrame>> {
        frames
            .map(|index| {
                host.write_sim(SimWrite::Tick);
                cache.show_replay_moment(host, moment(index, None));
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
        let (mut cache, host, drawn) = played(900);
        let now = cache.frame(&host).unwrap();
        for (target, shown) in [(600, 600), (602, 600), (603, 603), (870, 870), (450, 450)] {
            cache.show_replay_moment(&host, moment(899, Some(target)));
            let frame = cache.frame(&host).unwrap();
            assert!(Arc::ptr_eq(&frame, &drawn[shown]), "{target}");
        }
        // Past the kept seconds the last picture stands.
        cache.show_replay_moment(&host, moment(899, Some(20)));
        assert!(Arc::ptr_eq(&cache.frame(&host).unwrap(), &drawn[450]));
        cache.show_replay_moment(&host, moment(899, None));
        assert!(Arc::ptr_eq(&cache.frame(&host).unwrap(), &now));
    }

    #[test]
    fn a_far_jump_keeps_the_displayed_world_until_it_is_reached() {
        let (mut cache, host, _) = played(900);
        let now = cache.frame(&host).unwrap();
        cache.show_replay_moment(&host, moment(899, Some(100)));
        assert!(Arc::ptr_eq(&cache.frame(&host).unwrap(), &now));
    }

    #[test]
    fn a_jump_back_leaves_the_moments_after_it() {
        let (mut cache, mut host, drawn) = played(900);
        play(&mut cache, &mut host, 600..601);
        cache.show_replay_moment(&host, moment(600, Some(840)));
        assert!(Arc::ptr_eq(&cache.frame(&host).unwrap(), &drawn[840]));
    }

    #[test]
    fn another_view_or_no_replay_forgets_the_moments() {
        let (mut cache, mut host, drawn) = played(300);
        let observer = |host: &mut SimHost, on| {
            let sim = &mut host.write_sim(SimWrite::Presentation).unwrap().simulation;
            sim.set_replay_observer(on);
        };
        observer(&mut host, true);
        cache.show_replay_moment(&host, moment(299, None));
        cache.show_replay_moment(&host, moment(299, Some(200)));
        assert!(!Arc::ptr_eq(&cache.frame(&host).unwrap(), &drawn[198]));

        let (mut cache, host, drawn) = played(300);
        cache.show_replay_moment(&host, None);
        cache.show_replay_moment(&host, moment(0, Some(200)));
        assert!(!Arc::ptr_eq(&cache.frame(&host).unwrap(), &drawn[198]));
    }
}
