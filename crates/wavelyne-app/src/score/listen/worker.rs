//! ⛔ **The listening worker** (TASK-405): the thread that drains the engine's listening tap
//! (`wavelyne_audio::listentap`) and hears it — `wavelyne_score::listen::hearing`, every
//! detector the open's kind needs and none other — off the audio thread.
//!
//! - **Started with an open, stopped with its close** — nothing runs while nothing listens.
//! - **Its steady state allocates nothing**: the hearing allocates only when it is made, the
//!   scratch and the queues are sized once, and what it publishes is copied into them.
//! - ⛔ **Nothing heard is kept**: the samples it drains are analysed and let go; what it
//!   publishes is numbers — the meter, the tuner, the detections, a calibration's finds.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use wavelyne_audio::engine::Controls;
use wavelyne_score::listen::hearing::{Hearing, Placed, Stretch, EARLY_MS};
use wavelyne_score::listen::tuner::{Tuning, A4};
use wavelyne_score::listen::ListenKind;

/// Detections waiting for the bridge: a long take heard whole (as the lessons' MIDI recorder
/// holds a take played on the keys).
pub const DETECTIONS: usize = 4_096;
/// How long the worker rests between two drains: the tap's ring holds seconds.
const REST: Duration = Duration::from_millis(5);
/// The scratch a span is read into, in samples: a block's worth and more.
const SCRATCH: usize = 1 << 14;

/// A kind as the control word holds it.
fn kind_code(kind: ListenKind) -> u8 {
    match kind {
        ListenKind::Notes => 1,
        ListenKind::Sung => 2,
        ListenKind::Chords => 3,
        ListenKind::Kit => 4,
        ListenKind::Syllables => 5,
        ListenKind::Onsets => 6,
        ListenKind::Tuner => 7,
        ListenKind::Latency => 8,
    }
}

/// The kind a control word holds.
fn kind_of(code: u8) -> Option<ListenKind> {
    [
        ListenKind::Notes,
        ListenKind::Sung,
        ListenKind::Chords,
        ListenKind::Kit,
        ListenKind::Syllables,
        ListenKind::Onsets,
        ListenKind::Tuner,
        ListenKind::Latency,
    ]
    .into_iter()
    .find(|k| kind_code(*k) == code)
}

/// What the worker has heard, for the bridge to read.
#[derive(Debug, Default)]
pub(super) struct Heard {
    /// The input's peak (linear) and whether it clipped, since the bridge last took them.
    pub peak: f32,
    pub clip: bool,
    /// How long it has been exact zeros at its end (samples).
    pub silent: u64,
    /// The tuner's reading.
    pub tuning: Option<Tuning>,
    /// The detections, in order, not yet drained.
    pub detections: VecDeque<Placed>,
    /// Detections the bridge did not take in time.
    pub dropped: u64,
    /// A calibration's run the finds are of, and the finds (tap samples).
    pub found_run: u32,
    pub found: Vec<u64>,
    /// ⛔ The tap sample the worker has heard up to (this open's): a calibration is judged once
    /// its clicks' tail is HEARD, not once the audio thread has played past it.
    pub heard_to: u64,
}

/// What the bridge and the worker share.
pub(super) struct Shared {
    /// The bridge's words: stop; the kind, A4 (`f32` bits) and the latency (samples) to hear
    /// with; the calibration run to follow (0: none).
    stop: AtomicBool,
    kind: AtomicU8,
    a4: AtomicU32,
    latency: AtomicU32,
    follow: AtomicU32,
    /// The worker's.
    pub heard: Mutex<Heard>,
}

impl Shared {
    pub(super) fn new(kind: ListenKind, a4: f32, latency: u32) -> Self {
        Self {
            stop: AtomicBool::new(false),
            kind: AtomicU8::new(kind_code(kind)),
            a4: AtomicU32::new(a4.to_bits()),
            latency: AtomicU32::new(latency),
            follow: AtomicU32::new(0),
            heard: Mutex::new(Heard {
                detections: VecDeque::with_capacity(DETECTIONS),
                found: Vec::with_capacity(wavelyne_score::listen::hearing::FOUND),
                ..Heard::default()
            }),
        }
    }

    pub(super) fn set_kind(&self, kind: ListenKind) {
        self.kind.store(kind_code(kind), Ordering::Relaxed);
    }

    pub(super) fn kind(&self) -> Option<ListenKind> {
        kind_of(self.kind.load(Ordering::Relaxed))
    }

    pub(super) fn set_a4(&self, a4: f32) {
        self.a4.store(a4.to_bits(), Ordering::Relaxed);
    }

    pub(super) fn set_latency(&self, samples: u32) {
        self.latency.store(samples, Ordering::Relaxed);
    }

    pub(super) fn latency(&self) -> u32 {
        self.latency.load(Ordering::Relaxed)
    }

    /// Follow calibration `run`'s clicks (0: none).
    pub(super) fn follow(&self, run: u32) {
        self.follow.store(run, Ordering::Relaxed);
    }

    pub(super) fn with<R>(&self, f: impl FnOnce(&mut Heard) -> R) -> R {
        f(&mut self.heard.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The worker's thread, and how it is stopped.
pub(super) struct Worker {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    /// ⛔ **The worker for open `generation`** of the tap in `controls`, hearing for the kind
    /// `shared` says — at the engine's rate (48 kHz before its first block).
    pub(super) fn start(controls: Arc<Controls>, shared: Arc<Shared>, generation: u32) -> Self {
        let for_thread = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("wavelyne-listen".into())
            .spawn(move || run(&controls, &for_thread, generation))
            .ok();
        Self { shared, thread }
    }

    /// Stopped, and waited for.
    pub(super) fn stop(mut self) {
        self.halt();
    }

    fn halt(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.halt();
    }
}

/// The engine's rate, or 48 kHz before its first block — the worker's and the bridge's
/// (`Listening::rate`) alike.
#[allow(clippy::cast_precision_loss)]
pub(super) fn rate_of(controls: &Controls) -> f32 {
    match controls.listen.rate() {
        0 => 48_000.0,
        rate => rate as f32,
    }
}

/// The worker's loop.
fn run(controls: &Controls, shared: &Shared, generation: u32) {
    let kind = shared.kind().unwrap_or_default();
    let mut hearing = Hearing::new(rate_of(controls), kind);
    let mut scratch = vec![0.0_f32; SCRATCH];
    let mut placed: Vec<Placed> = Vec::with_capacity(DETECTIONS);
    let mut a4 = A4;
    let mut followed = 0;
    let mut heard_to = 0;
    hearing.set_a4(a4);
    while !shared.stop.load(Ordering::Acquire) {
        // ⛔ The input closed under it (the watchdog's doing) or opened again: nothing more
        // to hear for this open — it ends by itself.
        if !controls.listen.is_open() || controls.listen.generation() != generation {
            break;
        }
        // ⚠ A device opened again at another rate: heard afresh at it.
        let rate = rate_of(controls);
        if rate != hearing.rate() && controls.listen.rate() != 0 {
            hearing = Hearing::new(rate, hearing.kind());
            hearing.set_a4(a4);
            followed = 0;
        }
        heard_to = pass(
            controls,
            shared,
            generation,
            &mut hearing,
            &mut scratch,
            &mut placed,
            &mut a4,
            &mut followed,
        )
        .unwrap_or(heard_to);
        publish(shared, &mut hearing, &mut placed, followed, heard_to);
        std::thread::park_timeout(REST);
    }
}

/// One pass: the bridge's words taken, then everything the tap holds heard — answering the tap
/// sample it heard up to, if it heard any of this open's.
#[allow(clippy::too_many_arguments)]
fn pass(
    controls: &Controls,
    shared: &Shared,
    generation: u32,
    hearing: &mut Hearing,
    scratch: &mut [f32],
    placed: &mut Vec<Placed>,
    a4: &mut f32,
    followed: &mut u32,
) -> Option<u64> {
    if let Some(kind) = shared.kind() {
        hearing.set_kind(kind);
    }
    let asked = f32::from_bits(shared.a4.load(Ordering::Relaxed));
    if asked != *a4 {
        *a4 = asked;
        hearing.set_a4(asked);
    }
    hearing.set_latency(shared.latency());
    let tap = &controls.listen;
    follow_clicks(controls, shared, hearing, followed);
    while let Some(beat) = tap.next_beat() {
        if beat.generation == generation {
            hearing.beat(beat.at, beat.accent);
        }
    }
    let mut heard_to = None;
    while let Some(span) = tap.next_span() {
        let mut left = span.taken as usize;
        let mut at = span.at;
        while left > 0 {
            let n = left.min(scratch.len());
            let read = tap.read(&mut scratch[..n]);
            if read == 0 {
                break;
            }
            left -= read;
            if span.generation != generation {
                continue;
            }
            // ⚠ Asked again before every stretch: a run the audio thread took after this pass
            // began is followed from the span after the one it was taken in — always before its
            // first click, half a second on (found by `a_calibration_is_judged_on_what_was_heard`).
            follow_clicks(controls, shared, hearing, followed);
            #[allow(clippy::cast_precision_loss)]
            let offset = (at - span.at) as f64;
            hearing.hear(
                Stretch {
                    at,
                    tick: span.tick + offset * span.per_sample,
                    per_sample: span.per_sample,
                    playing: span.playing,
                },
                &scratch[..read],
                &mut |p| {
                    if placed.len() < placed.capacity() {
                        placed.push(p);
                    }
                },
            );
            at += read as u64;
            heard_to = Some(at);
        }
    }
    heard_to
}

/// A calibration's clicks followed from where its first is sent (less how early a play-along
/// onset may be), once the audio thread has taken the run the bridge asked for.
fn follow_clicks(controls: &Controls, shared: &Shared, hearing: &mut Hearing, followed: &mut u32) {
    let follow = shared.follow.load(Ordering::Relaxed);
    if follow == *followed {
        return;
    }
    if follow == 0 {
        hearing.stop_listening_for_clicks();
        *followed = 0;
        return;
    }
    let sounding = controls.listen.sounding();
    if sounding.run == follow {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let early = (EARLY_MS / 1_000.0 * hearing.rate()) as u64;
        hearing.listen_for_clicks(sounding.sent[0].saturating_sub(early));
        *followed = follow;
    }
}

/// What the pass heard, handed to the bridge.
fn publish(
    shared: &Shared,
    hearing: &mut Hearing,
    placed: &mut Vec<Placed>,
    followed: u32,
    heard_to: u64,
) {
    shared.with(|heard| {
        heard.peak = heard.peak.max(hearing.take_peak());
        heard.clip |= hearing.take_clip();
        heard.silent = hearing.silent();
        heard.tuning = hearing.tuning();
        heard.found_run = followed;
        heard.heard_to = heard_to;
        for p in placed.drain(..) {
            if heard.detections.len() == DETECTIONS {
                heard.detections.pop_front();
                heard.dropped += 1;
            }
            heard.detections.push_back(p);
        }
        let found = hearing.found();
        if heard.found.as_slice() != found {
            heard.found.clear();
            heard.found.extend_from_slice(found);
        }
    });
}
