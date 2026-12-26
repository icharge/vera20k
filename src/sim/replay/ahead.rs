//! A replay viewer's far jumps, prepared ahead of time.
//!
//! One thread plays the whole recording once at full speed and keeps a point
//! every few seconds. Another makes the jumps from them, so the thread that
//! draws never waits for a restored world. Both own their worlds: they share
//! the match's immutable resources with the displayed one, and nothing else.

use super::super::archive::{compress, decompress};
use super::events::EventWatch;
use super::{
    MatchTally, MatchTotals, ReplayEvent, ReplayMinutes, ReplayNetworkBoundary, ReplayPlayback,
};
use crate::sim::runtime::SimRuntime;
use crate::sim::world::{FrameEffects, Simulation};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

/// Seconds of the recorded match from one point to the next. It doubles
/// whenever the points no longer fit [`BUDGET`].
const SPACING_SECONDS: usize = 5;
const BUDGET: usize = 160 << 20;
/// While a viewer waits for the first pass, it takes one point in this many.
const HURRY: usize = 6;
/// Restoring a world takes about as long as simulating this many frames.
const RESTORE_FRAMES: usize = 500;
/// The points are for this process alone: quick to make, still small beside
/// the first one.
const COMPRESSION: i32 = 1;
/// The players' figures are kept for every second, and brought up to date
/// this many times in one. What they see of the map takes longer to count.
const TALLIES: usize = 5;
const VISION_SECONDS: usize = 5;

/// A finished jump: the world after `index` records.
pub(super) struct Arrival {
    pub(super) index: usize,
    pub(super) runtime: SimRuntime,
    pub(super) network: ReplayNetworkBoundary,
}

/// The world and its extras in one block, `world` bytes of it the first.
struct Point {
    data: Vec<u8>,
    raw: usize,
    world: usize,
    tick: u64,
    hash: u64,
    network: ReplayNetworkBoundary,
}

#[derive(Default)]
struct State {
    points: BTreeMap<usize, Arc<Point>>,
    bytes: usize,
    /// Records between two points.
    spacing: usize,
    /// Records the first pass has played, and whether it goes on.
    reached: usize,
    ended: bool,
    want: Option<usize>,
    arrival: Option<Result<Arrival>>,
    /// What the first pass has seen happen.
    events: Arc<Vec<ReplayEvent>>,
    /// The players' figures at each second that it has reached.
    totals: Vec<Arc<MatchTotals>>,
}

impl State {
    fn insert(&mut self, index: usize, point: Point) {
        self.bytes += point.data.len();
        self.points.insert(index, Arc::new(point));
        while self.bytes > BUDGET && self.points.len() > 2 {
            self.spacing *= 2;
            let Self {
                points,
                bytes,
                spacing,
                ..
            } = self;
            points.retain(|&at, point| {
                let keep = at.is_multiple_of(*spacing) || at == index;
                if !keep {
                    *bytes -= point.data.len();
                }
                keep
            });
        }
    }

    fn remove(&mut self, index: usize) {
        if let Some(point) = self.points.remove(&index) {
            self.bytes -= point.data.len();
        }
    }
}

struct Shared {
    /// The recording's start, uncompressed: every point's dictionary.
    first: Vec<u8>,
    state: Mutex<State>,
    wake: Condvar,
    stop: AtomicBool,
    /// The record a jump waits for the first pass to reach, or 0.
    awaited: AtomicUsize,
    /// How far the jump under way has come.
    progress: AtomicUsize,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("replay points poisoned")
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn point(&self, runtime: &mut SimRuntime, network: &ReplayNetworkBoundary) -> Result<Point> {
        let (mut raw, extras) = runtime.simulation.replay_payload()?;
        let world = raw.len();
        raw.extend_from_slice(&extras);
        Ok(Point {
            data: compress(&raw, &self.first, COMPRESSION)?,
            raw: raw.len(),
            world,
            tick: runtime.simulation.session().tick(),
            hash: runtime.simulation.state_hash(),
            network: network.clone(),
        })
    }

    fn restore(&self, start: &SimRuntime, point: &Point) -> Result<SimRuntime> {
        let raw = decompress(&point.data, point.raw, &self.first)?;
        let (world, extras) = raw
            .split_at_checked(point.world)
            .context("short replay point")?;
        start.restore_replay_payload(world, extras, point.tick, point.hash)
    }
}

/// The viewer's side. Dropping it stops both threads at their next frame.
pub(super) struct Ahead {
    shared: Arc<Shared>,
    asked: Option<usize>,
}

impl Drop for Ahead {
    fn drop(&mut self) {
        // Under the lock, so that a thread about to wait cannot miss it.
        let _state = self.shared.state.lock();
        self.shared.stop.store(true, Ordering::Relaxed);
        self.shared.wake.notify_all();
    }
}

impl Ahead {
    /// `runtime` stands at the start of `playback`.
    pub(super) fn start(
        playback: &ReplayPlayback,
        runtime: &mut SimRuntime,
        minutes: Option<Box<dyn ReplayMinutes>>,
    ) -> Result<Self> {
        let (world, extras) = runtime.simulation.replay_payload()?;
        let tick = runtime.simulation.session().tick();
        let hash = runtime.simulation.state_hash();
        let start = runtime.restore_replay_payload(&world, &extras, tick, hash)?;
        let mut first = world;
        let split = first.len();
        first.extend_from_slice(&extras);
        ensure!(
            first.len() <= 2 * Simulation::MAX_CHECKPOINT_BYTES,
            "replay start too large"
        );
        let origin = Point {
            data: compress(&first, &first, COMPRESSION)?,
            raw: first.len(),
            world: split,
            tick,
            hash,
            network: playback.network.clone(),
        };
        let hz = playback.tick_hz().clamp(1, 1000) as usize;
        let mut state = State {
            spacing: hz * SPACING_SECONDS,
            ..Default::default()
        };
        state.insert(0, origin);
        let shared = Arc::new(Shared {
            first,
            state: Mutex::new(state),
            wake: Condvar::new(),
            stop: AtomicBool::new(false),
            awaited: AtomicUsize::new(0),
            progress: AtomicUsize::new(0),
        });
        // Made first: if a thread does not start, its drop stops the other.
        let ahead = Self {
            shared: Arc::clone(&shared),
            asked: None,
        };
        let (lend, start_for_jumps) = std::sync::mpsc::channel();
        let cursor = || {
            let network = playback.network.clone();
            ReplayPlayback::cursor(&playback.replay, playback.tick_ms, 0, network)
        };
        let (pass, jumps) = (cursor(), cursor());
        let pass_shared = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("replay-ahead".into())
            .stack_size(crate::util::GAME_STACK_BYTES)
            .spawn(move || play_ahead(&pass_shared, pass, start, &lend))?;
        std::thread::Builder::new()
            .name("replay-jump".into())
            .stack_size(crate::util::GAME_STACK_BYTES)
            .spawn(move || {
                if let Ok(start) = start_for_jumps.recv() {
                    Jumps {
                        shared: &shared,
                        start,
                        playback: jumps,
                        stored: minutes
                            .as_ref()
                            .map_or_else(Vec::new, |minutes| minutes.stored())
                            .into_iter()
                            .map(|minute| minute * hz * 60)
                            .collect(),
                        minutes,
                    }
                    .serve();
                }
            })?;
        Ok(ahead)
    }

    /// Ask for the world after `target` records. The newest ask wins, but a
    /// jump that is almost there still arrives first.
    pub(super) fn ask(&mut self, target: usize) {
        if self.asked == Some(target) {
            return;
        }
        self.asked = Some(target);
        let mut state = self.shared.lock();
        state.want = Some(target);
        if matches!(state.arrival, Some(Err(_))) {
            state.arrival = None;
        }
        self.shared.wake.notify_all();
    }

    pub(super) fn cancel(&mut self) {
        self.asked = None;
        let mut state = self.shared.lock();
        state.want = None;
        state.arrival = None;
        self.shared.wake.notify_all();
    }

    /// The world that arrived last, if any since the previous call.
    pub(super) fn arrived(&mut self) -> Option<Result<Arrival>> {
        let arrival = self.shared.lock().arrival.take()?;
        if arrival
            .as_ref()
            .is_ok_and(|arrival| Some(arrival.index) == self.asked)
        {
            self.asked = None;
        }
        Some(arrival)
    }

    pub(super) fn progress(&self) -> usize {
        self.shared.progress.load(Ordering::Relaxed)
    }

    /// Records played by the first pass, points kept and the bytes they hold.
    pub(super) fn size(&self) -> (usize, usize, usize) {
        let state = self.shared.lock();
        (state.reached, state.points.len(), state.bytes)
    }

    pub(super) fn events(&self) -> Arc<Vec<ReplayEvent>> {
        Arc::clone(&self.shared.lock().events)
    }

    /// The players' figures at the last second up to record `index`.
    pub(super) fn totals(&self, index: usize) -> Option<Arc<MatchTotals>> {
        let state = self.shared.lock();
        let after = state.totals.partition_point(|totals| totals.at <= index);
        state.totals.get(after.checked_sub(1)?).cloned()
    }

    /// Their figures at every `step`th record up to `index`.
    pub(super) fn course(&self, step: usize, index: usize) -> Vec<Arc<MatchTotals>> {
        let state = self.shared.lock();
        let shown = state.totals.iter().take_while(|totals| totals.at <= index);
        let shown = shown.filter(|totals| totals.at.is_multiple_of(step.max(1)));
        shown.cloned().collect()
    }
}

/// Play the recording once, on one thread of a pool of its own: the displayed
/// match keeps the game's pool to itself, unless its viewer waits for this.
fn play_ahead(
    shared: &Shared,
    mut playback: ReplayPlayback,
    start: SimRuntime,
    lend: &std::sync::mpsc::Sender<SimRuntime>,
) {
    let started = crate::util::time::Instant::now();
    let result = (|| -> Result<()> {
        let pool = crate::sim::parallel::worker_pool()
            .num_threads(1)
            .thread_name(|_| "replay-ahead worker".into())
            .build()?;
        let origin = Arc::clone(&shared.lock().points[&0]);
        let world = shared.restore(&start, &origin);
        // The jumps work without this pass, only slower.
        let _ = lend.send(start);
        let mut runtime = world?;
        let hz = playback.tick_hz() as usize;
        let mut watch = EventWatch::new(hz, &runtime);
        let mut tally = MatchTally::new(hz);
        let first = Arc::new(tally.observe(0, &runtime, true));
        shared.lock().totals.push(first);
        while !playback.is_finished() && !shared.stopped() {
            let awaited = shared.awaited.load(Ordering::Relaxed);
            let hurry = awaited > playback.index;
            let mut step = || {
                playback
                    .advance(&mut runtime, &mut FrameEffects::empty())?
                    .context("the replay stopped")
            };
            let output = if hurry { step()? } else { pool.install(step)? };
            let index = playback.index;
            let events = watch.observe(index, &runtime, &output.sound_events);
            let events = events.map(|events| Arc::new(events.to_vec()));
            let second = index.is_multiple_of(hz) || playback.is_finished();
            let totals = (second || index.is_multiple_of((hz / TALLIES).max(1))).then(|| {
                let vision = index.is_multiple_of(hz * VISION_SECONDS);
                Arc::new(tally.observe(index, &runtime, vision))
            });
            let spacing = {
                let mut state = shared.lock();
                state.reached = index;
                if let Some(events) = events {
                    state.events = events;
                }
                state.totals.extend(totals.filter(|_| second));
                state.spacing * if hurry { HURRY } else { 1 }
            };
            if hurry {
                shared.progress.store(index, Ordering::Relaxed);
            }
            if index != awaited && !index.is_multiple_of(spacing) || playback.is_finished() {
                continue;
            }
            let point = shared.point(&mut runtime, &playback.network)?;
            shared.lock().insert(index, point);
            shared.wake.notify_all();
        }
        Ok(())
    })();
    let mut state = shared.lock();
    state.ended = true;
    if let Err(error) = result {
        // A point from just before may already differ from the recording.
        log::warn!("Jumps past record {} stay slow: {error:#}", state.reached);
        let last = state.points.keys().next_back().copied();
        if let Some(last) = last.filter(|&last| last != 0) {
            state.remove(last);
        }
    } else if !shared.stopped() {
        log::info!(
            "Replay ready for jumps: {} records, {} points, {} KiB, {:.1} s",
            state.reached,
            state.points.len(),
            state.bytes >> 10,
            started.elapsed().as_secs_f32(),
        );
    }
    drop(state);
    shared.wake.notify_all();
}

struct Jumps<'a> {
    shared: &'a Shared,
    /// The match before its first record, which every restore is made from.
    start: SimRuntime,
    playback: ReplayPlayback,
    minutes: Option<Box<dyn ReplayMinutes>>,
    /// The records whose worlds the recording's file holds.
    stored: BTreeSet<usize>,
}

enum Origin {
    Point(usize, Arc<Point>),
    Stored(usize),
}

impl Jumps<'_> {
    fn serve(&mut self) {
        while let Some((target, origin)) = self.next() {
            let index = match origin {
                Origin::Point(index, _) | Origin::Stored(index) => index,
            };
            let arrival = match self.jump(target, &origin) {
                Ok(Some(arrival)) => Ok(arrival),
                Ok(None) => continue,
                Err(error) if index == 0 => Err(error),
                Err(error) => {
                    log::warn!("Retrying a replay jump from before {index}: {error:#}");
                    match origin {
                        Origin::Point(..) => self.shared.lock().remove(index),
                        Origin::Stored(_) => {
                            self.stored.remove(&index);
                        }
                    }
                    continue;
                }
            };
            let mut state = self.shared.lock();
            // A viewer that cancelled the jump wants no other world.
            let Some(want) = state.want else { continue };
            if want == target || arrival.is_err() {
                state.want = None;
            }
            state.arrival = Some(arrival);
        }
    }

    /// The next jump to make and the best world to make it from. `None` when
    /// the viewer is gone.
    fn next(&self) -> Option<(usize, Origin)> {
        let shared = self.shared;
        let mut state = shared.lock();
        loop {
            shared.awaited.store(0, Ordering::Relaxed);
            if shared.stopped() {
                return None;
            }
            if let Some(target) = state.want {
                let (&hot, point) = state.points.range(..=target).next_back()?;
                let disk = self.stored.range(..=target).next_back().copied();
                let origin = disk.map_or(hot, |disk| disk.max(hot));
                if state.ended
                    || target <= state.reached
                    || target - origin + RESTORE_FRAMES <= target - state.reached
                {
                    let origin = match disk {
                        Some(disk) if disk > hot => Origin::Stored(disk),
                        _ => Origin::Point(hot, Arc::clone(point)),
                    };
                    return Some((target, origin));
                }
                // The first pass gets there sooner, and stops for a point.
                shared.awaited.store(target, Ordering::Relaxed);
            }
            state = shared.wake.wait(state).expect("replay points poisoned");
        }
    }

    /// `None` when the viewer has asked for something else meanwhile.
    fn jump(&mut self, target: usize, origin: &Origin) -> Result<Option<Arrival>> {
        let shared = self.shared;
        let started = crate::util::time::Instant::now();
        let (index, mut runtime, network) = match origin {
            Origin::Point(index, point) => (
                *index,
                shared.restore(&self.start, point)?,
                point.network.clone(),
            ),
            Origin::Stored(index) => {
                let minutes = self.minutes.as_mut().context("missing replay index")?;
                let entry = &self.playback.replay.ticks[index - 1];
                let (runtime, checksum) = minutes.restore(&self.start, *index, entry)?;
                let every_frame_network = self.playback.network.every_frame_network;
                let network = ReplayNetworkBoundary {
                    checksum,
                    every_frame_network,
                };
                (*index, runtime, network)
            }
        };
        let from = &self.playback;
        let mut playback = ReplayPlayback::cursor(&from.replay, from.tick_ms, index, network);
        let restored = started.elapsed();
        while playback.index < target {
            if shared.stopped() {
                return Ok(None);
            }
            if target - playback.index > RESTORE_FRAMES && shared.lock().want != Some(target) {
                return Ok(None);
            }
            playback
                .advance(&mut runtime, &mut FrameEffects::empty())?
                .context("the replay stopped in a jump")?;
            shared.progress.store(playback.index, Ordering::Relaxed);
        }
        log::info!(
            "Replay jump to {target}: restored {index} in {} ms, played on in {} ms",
            restored.as_millis(),
            (started.elapsed() - restored).as_millis(),
        );
        Ok(Some(Arrival {
            index: target,
            runtime,
            network: playback.network,
        }))
    }
}
