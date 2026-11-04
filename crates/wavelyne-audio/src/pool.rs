//! ⛔⛔ **THE RENDER POOL** — TASK-384A: the threads a block's lanes render on.
//!
//! ▶ **One thread rendered every track**, and twenty-four instrument tracks
//! did not fit in a block. A lane is one channel's nodes — see
//! `crate::graph`'s *Lanes* — and this is where they go for the length of a
//! block: a queue the calling thread fills and helps empty, a queue the
//! finished lanes come back on, and the workers between them.
//!
//! ## ⛔ What the audio thread does here, and nothing else
//!
//! - `try_send` and `try_recv` on two bounded `crossbeam-channel` queues: a
//!   pointer moved into or out of a ring allocated when the pool started. ⚠
//!   **Never a blocking call on either side.** The channel's only lock guards
//!   its list of BLOCKED waiters, and nobody here ever blocks on it — workers
//!   spin, then park on their own — so the lock is never taken.
//! - `Thread::unpark` on at most two workers: one futex-style wake each, and
//!   none for a worker still spinning. Each woken worker wakes two more while
//!   there is work left, so a block's first wave costs the audio thread two
//!   wakes, not twenty-three. ⚠ Since TASK-424 a lane that waits for others
//!   (a bus, a keyed half) is sent as the last of them comes home, and each
//!   send wakes the same two again (`graph::release`) — an atomic while they
//!   spin, which is every block while audio flows (425.2's review: this said
//!   "two wakes" a block, true only before the waves).
//! - Atomics: the claim, the counters.
//!
//! ⛔ **Nothing is allocated, freed, locked or blocked on**, which
//! `tests/audio_thread.rs` counts — on the audio thread, and on every worker
//! while it renders, through [`PoolHooks`].
//!
//! ## ⛔⛔ Why a worker SPINS before it parks (measured, 2026-10-31)
//!
//! ▶ **A parked worker woke too late to help.** On the owner's machine (24
//! cores, 32 threads, a laptop's power plan) a lane cost the same on a worker
//! as on the audio thread, about 330 µs, and the workers' lanes STARTED 740 to
//! 1,500 µs into the block on average, up to 5 ms: a woken thread at normal
//! priority waits its turn behind whatever holds an unparked core. The busiest
//! project's 95th percentile stopped improving at seven workers, at 137 % of
//! the block. ⚠ Spinning for [`DEFAULT_SPIN`] after its last lane — a block's
//! gap — a worker takes the next block's first lane about 2 µs after it is
//! sent: 61.6 % at seven workers on a busy machine. ⚠ **The cost is a core
//! per worker while audio flows**, which is why [`PoolOptions::engage`] keeps
//! a light block (a stopped transport, a small session) off the pool
//! entirely, and why the default is seven workers, not every core: at 31,
//! spinning threads took the cores — and the hyperthread siblings — the lanes
//! needed, and the block got slower than at three.
//!
//! ## ⚠ Priority
//!
//! **Workers run at the operating system's default priority.** The standard
//! library has no way to raise it, and every way there is crosses a C ABI: a
//! worker joining MMCSS's *Pro Audio* class as `crate::wasapi`'s render thread
//! does, a time-constraint policy on macOS, rtkit on Linux. That is a new use
//! of the workspace's `unsafe` registry, so it is the owner's decision, made on
//! `tests/the_busiest_project.rs`' numbers. ⚠ Until then a worker on a busy
//! machine can be descheduled while it holds a lane; the audio thread then
//! waits for that one lane (see `graph::drive`) and the block is late, never
//! short.

use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::{JoinHandle, Thread};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, TryRecvError};

use crate::graph::{Kit, Lane, CHANNELS, LANE_BUFFERS, MAX_BLOCK_FRAMES};

/// ⛔ **The most lanes one block can have on the pool at once.** Both queues
/// are this deep, allocated when the pool starts. ⚠ A plan with more lanes
/// renders the rest on the calling thread — slower, and the same bits.
pub const MAX_LANES_IN_FLIGHT: usize = 4_096;

/// ⛔ **How long a worker looks for the next lane before it parks** — a little
/// over a 128-frame block at 48 kHz, so while audio flows it never parks. See
/// the module header for what it costs and what it buys.
pub const DEFAULT_SPIN: Duration = Duration::from_micros(3_000);

/// ⛔ **The share of a block its lanes must cost — at what a frame of them
/// cost last time — before the pool is woken for them** — see
/// [`PoolOptions::engage`].
pub const DEFAULT_ENGAGE: f64 = 0.25;

/// ⚠ The most workers [`PoolOptions::default`] starts — measured, see the
/// module header.
const MOST_WORKERS_BY_DEFAULT: usize = 7;

/// ⛔ **Called on a worker around each lane it renders** — for a gate, which
/// arms its counting allocator there. ⚠ Plain function pointers: a hook that
/// captured anything would be an allocation to make one.
#[derive(Clone, Copy, Debug)]
pub struct PoolHooks {
    /// Before a lane is rendered, on the worker.
    pub before: fn(),
    /// After it has been rendered and sent back, on the worker.
    pub after: fn(),
}

impl Default for PoolHooks {
    fn default() -> Self {
        fn nothing() {}
        Self {
            before: nothing,
            after: nothing,
        }
    }
}

/// ⛔ **How a pool is made.** `PoolOptions::default()` is the live stream's.
#[derive(Clone, Copy, Debug)]
pub struct PoolOptions {
    /// How many worker threads — see [`RenderPool::default_workers`].
    pub workers: usize,
    /// ⛔ How long a worker looks for the next lane before it parks — see
    /// [`DEFAULT_SPIN`].
    pub spin: Duration,
    /// ⛔⛔ **Wake the pool only for a heavy block**: this block's frames, at
    /// what the lanes cost a frame last block, as a share of the block. Under
    /// it, the calling thread renders them and nobody wakes — a stopped
    /// transport keeps no core spinning. ⚠ `0.0` is every block, which a gate
    /// wants. Either way the output is the same bits; only who renders
    /// changes. ⛔ Per frame (R3-4): a loop wrap's one-frame span does not
    /// make the long span after it light.
    pub engage: f64,
    /// For a gate — see [`PoolHooks`].
    pub hooks: PoolHooks,
}

impl Default for PoolOptions {
    fn default() -> Self {
        Self {
            workers: RenderPool::default_workers(),
            spin: DEFAULT_SPIN,
            engage: DEFAULT_ENGAGE,
            hooks: PoolHooks::default(),
        }
    }
}

/// What the workers share.
#[derive(Debug)]
struct Shared {
    /// ⚠ Set once, by `Drop`: every worker leaves at its next wake.
    stop: AtomicBool,
    /// Every worker's handle, for the wake tree — set once, after they start.
    threads: OnceLock<Box<[Thread]>>,
    /// How many lanes a worker (rather than the calling thread) rendered.
    on_workers: AtomicU64,
    spin: Duration,
    hooks: PoolHooks,
}

impl Shared {
    /// ⛔ **One step of the wake tree**: the workers at `first` and `first + 1`
    /// — the root's are 0 and 1, worker `n`'s are `2n + 2` and `2n + 3`.
    fn wake_pair(&self, first: usize) {
        if let Some(threads) = self.threads.get() {
            for thread in threads.iter().skip(first).take(2) {
                thread.unpark();
            }
        }
    }
}

/// ⛔⛔ **THE THREADS A PLAN'S LANES RENDER ON** — see the module header.
///
/// ⚠ Shared by the plans one stream publishes (`RenderPlan::set_pool`), and
/// dispatched to by one of them at a time: a second renderer finds it claimed
/// and renders its own lanes on its own thread.
pub struct RenderPool {
    /// Lanes out.
    jobs: Sender<Box<Lane>>,
    /// ⚠ The same queue, for the calling thread to help empty.
    taken: Receiver<Box<Lane>>,
    /// Lanes back.
    done: Receiver<Box<Lane>>,
    shared: Arc<Shared>,
    handles: Vec<JoinHandle<()>>,
    /// ⚠ [`PoolOptions::engage`], as `f64` bits, so a gate can move it.
    engage: AtomicU64,
    /// How many blocks the gate kept on the calling thread.
    here: AtomicU64,
    /// Whether a block is being dispatched right now.
    claimed: AtomicBool,
    /// How many waits ran past their spin.
    late: AtomicU64,
}

impl core::fmt::Debug for RenderPool {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("RenderPool")
            .field("workers", &self.handles.len())
            .field("on_workers", &self.lanes_on_workers())
            .field("late_waits", &self.late_waits())
            .finish_non_exhaustive()
    }
}

impl RenderPool {
    /// ⛔ **The default size: half the logical cores, less the calling
    /// thread, and never more than seven** — measured, see the module header.
    /// ⚠ At least one.
    #[must_use]
    pub fn default_workers() -> usize {
        std::thread::available_parallelism()
            .map_or(1, |threads| (threads.get() / 2).saturating_sub(1))
            .clamp(1, MOST_WORKERS_BY_DEFAULT)
    }

    /// ⛔ A pool of `workers` threads, otherwise the default. Off the audio
    /// thread: it spawns them, and each allocates its own kit and scratch
    /// before its first lane.
    #[must_use]
    pub fn new(workers: usize) -> Self {
        Self::with(PoolOptions {
            workers,
            ..PoolOptions::default()
        })
    }

    /// ⛔ A pool made as `options` say.
    #[must_use]
    pub fn with(options: PoolOptions) -> Self {
        let (jobs, taken) = crossbeam_channel::bounded(MAX_LANES_IN_FLIGHT);
        let (finished, done) = crossbeam_channel::bounded(MAX_LANES_IN_FLIGHT);
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            threads: OnceLock::new(),
            on_workers: AtomicU64::new(0),
            spin: options.spin,
            hooks: options.hooks,
        });
        let handles: Vec<JoinHandle<()>> = (0..options.workers.max(1))
            .filter_map(|at| {
                let taken = taken.clone();
                let finished = finished.clone();
                let shared = Arc::clone(&shared);
                std::thread::Builder::new()
                    .name(format!("wavelyne-lane-{at}"))
                    .spawn(move || work(at, &taken, &finished, &shared))
                    .ok()
            })
            .collect();
        let _ = shared.threads.set(
            handles
                .iter()
                .map(|handle| handle.thread().clone())
                .collect(),
        );
        Self {
            jobs,
            taken,
            done,
            shared,
            handles,
            engage: AtomicU64::new(options.engage.max(0.0).to_bits()),
            here: AtomicU64::new(0),
            claimed: AtomicBool::new(false),
            late: AtomicU64::new(0),
        }
    }

    /// ⛔ **How many lanes a worker rendered**, ever — not the calling thread.
    /// ⚠ For a gate: a pool that never wakes renders everything on the
    /// calling thread, and every identity test is green over it.
    #[must_use]
    pub fn lanes_on_workers(&self) -> u64 {
        self.shared.on_workers.load(Ordering::Relaxed)
    }

    /// ⛔ **How many waits for a lane ran past their spin**, ever — a worker
    /// descheduled, or a lane heavier than the rest of the block together.
    /// Counted, never hidden.
    #[must_use]
    pub fn late_waits(&self) -> u64 {
        self.late.load(Ordering::Relaxed)
    }

    /// ⚠ The share of a block a block's lanes must cost to wake the pool —
    /// see [`PoolOptions::engage`].
    pub(crate) fn engage(&self) -> f64 {
        f64::from_bits(self.engage.load(Ordering::Relaxed))
    }

    /// ⚠ **Moves [`PoolOptions::engage`]** — for a gate that has to see both
    /// sides of it in one render. The live stream keeps the default.
    pub fn set_engage(&self, share: f64) {
        self.engage
            .store(share.max(0.0).to_bits(), Ordering::Relaxed);
    }

    /// ⛔ **How many blocks the gate kept on the calling thread**, ever — light
    /// enough that no worker was woken. ⚠ For a gate, beside
    /// [`Self::lanes_on_workers`].
    #[must_use]
    pub fn blocks_here(&self) -> u64 {
        self.here.load(Ordering::Relaxed)
    }

    /// The gate kept a block here.
    pub(crate) fn note_here(&self) {
        self.here.fetch_add(1, Ordering::Relaxed);
    }

    /// ⚠ This block is ours to dispatch — or `false`, and the caller renders
    /// its lanes itself.
    pub(crate) fn claim(&self) -> bool {
        self.claimed
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
    }

    /// The block is dispatched and every lane is home.
    pub(crate) fn release(&self) {
        self.claimed.store(false, Ordering::Release);
    }

    /// ⚠ A lane onto the queue, or back to the caller when it is full.
    pub(crate) fn send(&self, lane: Box<Lane>) -> Result<(), Box<Lane>> {
        self.jobs.try_send(lane).map_err(|error| error.into_inner())
    }

    /// ⚠ A lane nobody has taken yet, for the calling thread to render.
    pub(crate) fn take_job(&self) -> Option<Box<Lane>> {
        self.taken.try_recv().ok()
    }

    /// ⚠ A lane a worker has finished.
    pub(crate) fn take_done(&self) -> Option<Box<Lane>> {
        self.done.try_recv().ok()
    }

    /// ⛔ **Wakes the root of the wake tree** — the first two workers, who
    /// wake two more each while there is work left. ⚠ Nothing for a block
    /// with no lane on the queue, and only an atomic for a worker that is
    /// still spinning.
    pub(crate) fn wake(&self, sent: usize) {
        if sent != 0 {
            self.shared.wake_pair(0);
        }
    }

    /// A wait ran past its spin.
    pub(crate) fn note_late(&self) {
        self.late.fetch_add(1, Ordering::Relaxed);
    }
}

impl Drop for RenderPool {
    /// ⚠ Stops and joins every worker — off the audio thread, which never
    /// holds the last `Arc` to a pool: a plan holds one and the audio thread
    /// never frees a plan.
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        for handle in &self.handles {
            handle.thread().unpark();
        }
        for handle in self.handles.drain(..) {
            let _ = handle.join();
        }
    }
}

/// ⛔⛔ **ONE WORKER** — take a lane, render it, send it back; spin for the
/// next, and park when none comes.
///
/// ⚠ Its kit and scratch are its own, allocated here before the first lane
/// and sized for the largest block a plan renders, so no lane can ask it to
/// grow.
fn work(at: usize, jobs: &Receiver<Box<Lane>>, done: &Sender<Box<Lane>>, shared: &Shared) {
    /// ⚠ How many empty looks between two reads of the clock.
    const LOOKS: u32 = 64;
    // ⛔ With a key's scratch (TASK-424): a keyed device renders on a lane now.
    let mut kit = Kit::new(MAX_BLOCK_FRAMES, true);
    let mut scratch = vec![0.0_f32; LANE_BUFFERS * CHANNELS * MAX_BLOCK_FRAMES];
    // ⚠ Touched now, so the first block does not page the scratch in.
    for sample in scratch.iter_mut().step_by(1_024) {
        *sample = std::hint::black_box(0.0);
    }
    // ⛔ The float mode of whichever thread sent the lane — see `Lane::flush`.
    let mut flushing: Option<crate::denormal::Guard> = None;
    // ⚠ When the queue was last found empty, and how many looks since.
    let mut idle: Option<Instant> = None;
    let mut looks = 0_u32;
    loop {
        match jobs.try_recv() {
            Ok(mut lane) => {
                idle = None;
                // ⛔ The wake tree: while work is left, two more.
                if !jobs.is_empty() {
                    shared.wake_pair(2 * at + 2);
                }
                (shared.hooks.before)();
                if lane.flushes() != flushing.is_some() {
                    flushing = lane.flushes().then(crate::denormal::Guard::new);
                }
                // ⚠ A panic in a device stays with its lane, and is raised on
                // the thread that sent it, with the plan whole again.
                let rendered = std::panic::catch_unwind(AssertUnwindSafe(|| {
                    lane.render(&mut kit, &mut scratch, MAX_BLOCK_FRAMES);
                }));
                if let Err(payload) = rendered {
                    lane.keep_panic(payload);
                }
                shared.on_workers.fetch_add(1, Ordering::Relaxed);
                // ⚠ Never full — it is as deep as the queue the lane came from
                // — and disconnected only when the pool is gone, when the lane
                // is dropped here, off the audio thread.
                let _ = done.try_send(lane);
                (shared.hooks.after)();
            }
            Err(TryRecvError::Empty) => {
                if shared.stop.load(Ordering::Acquire) {
                    break;
                }
                // ⛔ Spin for the next block's lanes — see the module header —
                // reading the clock once in `LOOKS`.
                let since = *idle.get_or_insert_with(Instant::now);
                looks = looks.wrapping_add(1);
                if !looks.is_multiple_of(LOOKS) || since.elapsed() < shared.spin {
                    core::hint::spin_loop();
                    continue;
                }
                idle = None;
                std::thread::park();
            }
            Err(TryRecvError::Disconnected) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ **The default size is half the logical cores less one, from one to
    /// seven** — measured: at 31 spinning workers the busiest project got
    /// slower than at three (see the module header).
    #[test]
    fn the_default_size_is_capped_at_seven() {
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        let workers = RenderPool::default_workers();
        assert!((1..=7).contains(&workers), "{workers} workers by default");
        assert_eq!(workers, (threads / 2).saturating_sub(1).clamp(1, 7));
        assert_eq!(PoolOptions::default().workers, workers);
        assert_eq!(PoolOptions::default().spin, DEFAULT_SPIN);
        assert!((PoolOptions::default().engage - DEFAULT_ENGAGE).abs() < f64::EPSILON);
    }
}
