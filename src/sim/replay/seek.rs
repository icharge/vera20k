//! Viewer-only rewind. A minute means 60 seconds of the recorded simulation.
//! A journal can have an optional indexed archive. A plain recording
//! acquires its local points as playback proceeds.

use super::{ReplayNetworkBoundary, ReplayPlayback};
use crate::sim::runtime::SimRuntime;
use crate::sim::snapshot_restore::ReplayPoint;
use crate::sim::world::FrameEffects;
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};

const MAX_CACHE: usize = 128 << 20;
/// The last minute before a jump's target is kept in steps of this many
/// seconds, so the next short jump back has less to simulate again.
const CLOSE_SECONDS: usize = 10;

struct Anchor {
    point: ReplayPoint,
    network: ReplayNetworkBoundary,
}

struct Chase {
    origin: usize,
    playback: ReplayPlayback,
    runtime: SimRuntime,
}

#[derive(Clone, Copy, Debug)]
pub struct ReplaySeekProgress {
    pub target: usize,
    pub current: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ReplayCacheStats {
    pub interval: usize,
    pub points: usize,
    pub storage: usize,
    pub rejected: usize,
    pub skipped: usize,
    pub steps: usize,
    pub restores: usize,
    pub indexed: usize,
    pub disk_restores: usize,
}

pub(super) struct ViewerCache {
    points: BTreeMap<usize, Anchor>,
    indexed: BTreeSet<usize>,
    stats: ReplayCacheStats,
    target: Option<usize>,
    chase: Option<Box<Chase>>,
    /// One try for each request: a rejected point is not taken again.
    start_here: bool,
    minutes: Option<Box<dyn super::ReplayMinutes>>,
}

impl ViewerCache {
    fn nearest(&self, target: usize) -> usize {
        let hot = self
            .points
            .range(..=target)
            .next_back()
            .map_or(0, |(&k, _)| k);
        let disk = self
            .indexed
            .range(..=target)
            .next_back()
            .copied()
            .unwrap_or(0);
        hot.max(disk)
    }

    fn discard(&mut self, index: usize) {
        if self.indexed.remove(&index) {
            self.stats.indexed -= 1;
        }
        if let Some(anchor) = self.points.remove(&index) {
            self.stats.storage -= anchor.point.storage();
            self.stats.points -= 1;
        }
    }

    fn insert(&mut self, index: usize, point: ReplayPoint, network: &ReplayNetworkBoundary) {
        let bytes = point.storage();
        if bytes > MAX_CACHE {
            self.stats.skipped += 1;
            return;
        }
        while self.stats.storage + bytes > MAX_CACHE {
            // Preserve the origin. Thin the densest part first, keeping a
            // small gap around the current playback position.
            let evict = self
                .points
                .keys()
                .copied()
                .filter(|&i| i != 0)
                .min_by_key(|&i| {
                    let minute = i.is_multiple_of(self.stats.interval);
                    (
                        minute.then(|| (i / self.stats.interval).trailing_zeros()),
                        std::cmp::Reverse(i.abs_diff(index)),
                    )
                });
            let Some(evict) = evict else {
                self.stats.skipped += 1;
                return;
            };
            self.discard(evict);
        }
        self.stats.storage += bytes;
        self.stats.points += 1;
        self.points.insert(
            index,
            Anchor {
                point,
                network: network.clone(),
            },
        );
    }

    pub(super) fn remember(
        &mut self,
        runtime: &mut SimRuntime,
        index: usize,
        network: &ReplayNetworkBoundary,
    ) {
        let interval = self.stats.interval;
        let close = self
            .target
            .is_some_and(|target| target.abs_diff(index) <= interval)
            && index.is_multiple_of(interval / 60 * CLOSE_SECONDS);
        if !(close || index.is_multiple_of(interval))
            || self.points.contains_key(&index)
            || self.indexed.contains(&index)
        {
            return;
        }
        match runtime.simulation.replay_point() {
            Ok(point) => self.insert(index, point, network),
            Err(error) => {
                self.stats.skipped += 1;
                log::warn!("Skipping replay cache at {index}: {error:#}");
            }
        }
    }
}

impl ReplayPlayback {
    /// Call after prepare, before the first advance. Failure leaves all
    /// ordinary forward playback and its validation intact.
    pub fn enable_seeking(&mut self, runtime: &mut SimRuntime) -> Result<()> {
        ensure!(
            self.index == 0 && self.failure.is_none(),
            "replay has already advanced"
        );
        let hz = self.replay.header.tick_hz.clamp(1, 1000) as usize;
        let minutes = match self.replay.archive.as_ref().map(|file| file.open_minutes()) {
            Some(Ok(minutes)) => Some(minutes),
            Some(Err(error)) => {
                log::warn!("Playing the recording without its stored minutes: {error:#}");
                None
            }
            None => None,
        };
        let stored = minutes
            .as_ref()
            .map_or_else(Vec::new, |minutes| minutes.stored());
        let mut cache = Box::new(ViewerCache {
            points: BTreeMap::new(),
            indexed: stored.iter().map(|n| n * hz * 60).collect(),
            stats: ReplayCacheStats {
                interval: hz * 60,
                indexed: stored.len(),
                ..Default::default()
            },
            target: None,
            chase: None,
            start_here: false,
            minutes,
        });
        cache.insert(0, runtime.simulation.replay_point()?, &self.network);
        ensure!(
            cache.points.contains_key(&0),
            "replay origin exceeds cache budget"
        );
        self.seek = Some(cache);
        self.recorded_hashes_only = true;
        Ok(())
    }

    pub fn cache_stats(&self) -> Option<ReplayCacheStats> {
        self.seek.as_ref().map(|s| s.stats)
    }

    pub fn position(&self) -> usize {
        self.index
    }

    pub fn duration_frames(&self) -> usize {
        self.replay.ticks.len()
    }

    pub fn tick_hz(&self) -> u32 {
        self.replay.header.tick_hz.max(1)
    }

    pub fn seek_progress(&self) -> Option<ReplaySeekProgress> {
        let cache = self.seek.as_ref()?;
        let target = cache.target?;
        let current = cache
            .chase
            .as_ref()
            .map_or_else(|| cache.nearest(target), |chase| chase.playback.index);
        Some(ReplaySeekProgress { target, current })
    }

    /// Multiple drag events collapse to one target. No world is restored
    /// until the next pump. Keep useful forward work when the target moves.
    pub fn request_seek(&mut self, target: usize) -> Result<()> {
        ensure!(self.failure.is_none(), "cannot seek a failed replay");
        let target = target.min(self.duration_frames());
        let cache = self.seek.as_mut().context("no viewer cache")?;
        cache.start_here = false;
        if target == self.index {
            cache.target = None;
            cache.chase = None;
            return Ok(());
        }
        if let Some(chase) = &cache.chase {
            let newest = cache.nearest(target);
            if target < chase.playback.index || newest > chase.playback.index {
                cache.chase = None;
            }
        }
        cache.start_here =
            cache.chase.is_none() && self.index < target && self.index > cache.nearest(target);
        cache.target = Some(target);
        Ok(())
    }

    pub fn cancel_seek(&mut self) {
        if let Some(cache) = &mut self.seek {
            cache.target = None;
            cache.chase = None;
            cache.start_here = false;
        }
    }

    /// Whether the next pump should first be given the displayed world
    /// ([`Self::remember_here`]): it is a closer start than every stored one.
    pub fn seek_starts_here(&self) -> bool {
        self.seek.as_ref().is_some_and(|cache| cache.start_here)
    }

    /// Whether the jump is short enough to be made in one go on the displayed
    /// world itself ([`Self::step_here`]). Storing that world and restoring it
    /// costs more than the few frames in between.
    pub fn seek_steps_here(&self) -> bool {
        self.seek.as_ref().is_some_and(|cache| {
            cache.start_here
                && cache.target.is_some_and(|target| {
                    target - self.index <= cache.stats.interval / 60 * CLOSE_SECONDS
                })
        })
    }

    /// Make the short jump ([`Self::seek_steps_here`]) on the displayed world.
    /// A frame that fails ends the replay, as it does in ordinary playback.
    pub fn step_here(&mut self, runtime: &mut SimRuntime) -> Result<()> {
        let cache = self.seek.as_mut().context("no viewer cache")?;
        let target = cache.target.take().context("no replay jump")?;
        cache.start_here = false;
        while self.index < target {
            self.advance(runtime, &mut FrameEffects::empty())?
                .context("replay stopped during seek")?;
            if let Some(cache) = &mut self.seek {
                cache.stats.steps += 1;
            }
        }
        Ok(())
    }

    /// Store the displayed world, at the current record, so that a jump
    /// forward goes on from it instead of from the minute before.
    pub fn remember_here(&mut self, runtime: &mut SimRuntime) {
        let Some(cache) = &mut self.seek else { return };
        cache.start_here = false;
        match runtime.simulation.replay_point() {
            Ok(point) => cache.insert(self.index, point, &self.network),
            Err(error) => {
                cache.stats.skipped += 1;
                log::warn!("Skipping replay cache at {}: {error:#}", self.index);
            }
        }
    }

    /// Keep the visible world intact until the requested record is reached.
    /// If a restored point disagrees with a later hash, retry from an earlier
    /// one. A failed origin ends only this seek, never the live game.
    pub fn pump_seek(
        &mut self,
        current: &SimRuntime,
        max_steps: usize,
    ) -> Result<Option<SimRuntime>> {
        let Some(cache) = &mut self.seek else {
            return Ok(None);
        };
        let Some(target) = cache.target else {
            return Ok(None);
        };
        if cache.chase.is_none() {
            let origin = cache.nearest(target);
            let disk = cache.indexed.contains(&origin);
            let result = if disk {
                let minutes = cache.minutes.as_mut().context("missing replay index")?;
                minutes
                    .restore(current, origin, &self.replay.ticks[origin - 1])
                    .map(|(runtime, checksum)| {
                        (
                            runtime,
                            ReplayNetworkBoundary {
                                checksum,
                                every_frame_network: self.network.every_frame_network,
                            },
                        )
                    })
            } else {
                let anchor = cache
                    .points
                    .get(&origin)
                    .context("no usable replay origin")?;
                current
                    .restore_replay_point(&anchor.point)
                    .map(|runtime| (runtime, anchor.network.clone()))
            };
            let (runtime, network) = match result {
                Ok(pair) => pair,
                Err(error) => {
                    cache.stats.rejected += 1;
                    if origin == 0 {
                        cache.target = None;
                        return Err(error.context("cannot restore replay origin"));
                    }
                    log::warn!("Discarding replay cache at {origin}: {error:#}");
                    cache.discard(origin);
                    return Ok(None);
                }
            };
            cache.stats.restores += 1;
            cache.stats.disk_restores += usize::from(disk);
            cache.chase = Some(Box::new(Chase {
                origin,
                runtime,
                playback: Self {
                    seek: None,
                    recorded_hashes_only: true,
                    index: origin,
                    replay: self.replay.clone(),
                    tick_ms: self.tick_ms,
                    network,
                    initial_effects: Vec::new(),
                    failure: None,
                },
            }));
        }
        let mut chase = cache.chase.take().context("missing replay seek")?;
        for _ in 0..max_steps.max(1) {
            if chase.playback.index >= target {
                break;
            }
            let result = chase
                .playback
                .advance(&mut chase.runtime, &mut FrameEffects::empty());
            if let Err(error) = result.and_then(|frame| frame.context("replay stopped during seek"))
            {
                cache.stats.rejected += 1;
                if chase.origin == 0 {
                    cache.target = None;
                    return Err(error.context("replay seek failed at origin"));
                }
                log::warn!("Retrying seek from before {}: {error:#}", chase.origin);
                let rejected: Vec<_> = cache
                    .points
                    .range(chase.origin..=chase.playback.index)
                    .map(|(&key, _)| key)
                    .collect();
                for i in rejected {
                    cache.discard(i);
                }
                cache.discard(chase.origin);
                return Ok(None);
            }
            cache.stats.steps += 1;
            if !chase.playback.is_finished() {
                cache.remember(
                    &mut chase.runtime,
                    chase.playback.index,
                    &chase.playback.network,
                );
            }
        }
        if chase.playback.index != target {
            cache.chase = Some(chase);
            return Ok(None);
        }
        cache.target = None;
        self.index = target;
        self.network = chase.playback.network;
        self.initial_effects.clear();
        // The viewer can change the view while the jump runs.
        chase
            .runtime
            .simulation
            .adopt_replay_view(current.simulation.session());
        Ok(Some(chase.runtime))
    }
}

#[cfg(all(test, tests_sim_snapshot))]
mod tests {
    use super::super::{ReplayHeader, ReplayLog};
    use super::*;
    use crate::map::resolved_terrain::{test_flat_cell, test_grid};
    use crate::sim::world::Simulation;
    use std::num::NonZeroU64;

    const TICKS: usize = 200;

    /// At one frame a second a minute is 60 records and a close point 10.
    fn viewer() -> (ReplayPlayback, SimRuntime, Vec<u64>) {
        let mut sim = Simulation::with_seed(197);
        let owner = sim.intern("Commander");
        sim.houses_mut_for_test()
            .register(crate::sim::house_state::HouseState::new(
                owner,
                0,
                Some(owner),
                true,
                1000,
                10,
            ));
        sim.session_mut_for_test()
            .set_game_mode(crate::sim::scenario_session::ScenarioGameMode::Skirmish);
        sim.session_mut_for_test().publish_started();
        sim.play_computer_inputs().unwrap();
        sim.install_resolved_terrain_for_new_map(test_grid(20, 20, test_flat_cell));
        *sim.overlay_grid_mut_for_test() = Some(crate::sim::overlay_grid::OverlayGrid::new(20, 20));
        sim.rebuild_zone_grid(&crate::sim::pathfinding::PathGrid::new(20, 20));
        sim.prepare_authored_replay_world();

        let mut log = ReplayLog::new(ReplayHeader {
            pixel_conversion_bounds: sim.session().pixel_conversion_bounds(),
            version: super::super::REPLAY_VERSION,
            tick_hz: 1,
            seed: sim.session().seed(),
            map_name: sim.session().map_name().to_string(),
            rules_hash: 0,
        });
        let mut recorded = SimRuntime::from_simulation(sim.clone());
        recorded.simulation.hash_state_every(NonZeroU64::MIN);
        let mut hashes = vec![sim.state_hash()];
        for _ in 0..TICKS {
            let output = recorded
                .advance_frame(
                    &[],
                    67,
                    crate::sim::world::TickLane::Ordinary,
                    &mut FrameEffects::empty(),
                )
                .unwrap();
            let hash = output.tick.state_hash.unwrap();
            let kept = output.tick.tick.is_multiple_of(15).then_some(hash);
            log.record_tick(output.tick.tick, Vec::new(), kept);
            hashes.push(hash);
        }
        let mut runtime = SimRuntime::from_simulation(sim);
        let mut playback =
            ReplayPlayback::from_runtime(&mut runtime, std::sync::Arc::new(log), 67).unwrap();
        playback.enable_seeking(&mut runtime).unwrap();
        (playback, runtime, hashes)
    }

    /// Jump, and return how many frames were simulated for it.
    fn jump(playback: &mut ReplayPlayback, runtime: &mut SimRuntime, target: usize) -> usize {
        let before = playback.cache_stats().unwrap().steps;
        playback.request_seek(target).unwrap();
        if playback.seek_steps_here() {
            playback.step_here(runtime).unwrap();
        } else {
            if playback.seek_starts_here() {
                playback.remember_here(runtime);
            }
            *runtime = playback.pump_seek(runtime, TICKS).unwrap().unwrap();
        }
        assert!(playback.seek_progress().is_none());
        let stats = playback.cache_stats().unwrap();
        assert_eq!((playback.position(), stats.rejected), (target, 0));
        stats.steps - before
    }

    #[test]
    fn a_viewer_hashes_only_the_frames_with_a_recorded_hash() {
        let (mut playback, mut runtime, hashes) = viewer();
        while playback.can_advance() {
            let output = playback
                .advance(&mut runtime, &mut FrameEffects::empty())
                .unwrap()
                .unwrap();
            let tick = output.tick.tick;
            let expected = tick.is_multiple_of(15).then(|| hashes[tick as usize]);
            assert_eq!(output.tick.state_hash, expected, "tick {tick}");
        }
        assert_eq!(runtime.simulation.state_hash(), hashes[TICKS]);
    }

    #[test]
    fn a_short_jump_simulates_little_and_reaches_the_same_world() {
        let (mut playback, mut runtime, hashes) = viewer();
        for (target, steps) in [
            (115, 115), // From the start, past one minute.
            (125, 10),  // Forward on the displayed world.
            (126, 1),
            (140, 14), // Too far for one go: the displayed world is stored.
            (127, 1),  // And serves the next jump back.
            (116, 6),  // Back to a close point.
            (106, 6),
            (65, 5),
            (61, 1),
            (3, 3),
            (0, 0),
        ] {
            assert_eq!(jump(&mut playback, &mut runtime, target), steps, "{target}");
            assert_eq!(runtime.simulation.state_hash(), hashes[target], "{target}");
        }
    }

    #[test]
    fn a_displayed_world_that_cannot_be_restored_is_tried_once() {
        let (mut playback, mut runtime, hashes) = viewer();
        jump(&mut playback, &mut runtime, 115);
        playback.request_seek(119).unwrap();
        assert!(playback.seek_starts_here() && playback.seek_steps_here());
        playback.remember_here(&mut runtime);
        let cache = playback.seek.as_mut().unwrap();
        cache.discard(115);
        assert!(!playback.seek_starts_here() && !playback.seek_steps_here());
        let runtime = playback.pump_seek(&runtime, TICKS).unwrap().unwrap();
        assert_eq!(runtime.simulation.state_hash(), hashes[119]);
    }
}
