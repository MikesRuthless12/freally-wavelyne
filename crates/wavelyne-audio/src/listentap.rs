//! ⛔⛔ **THE INPUT LIVE LISTENING HEARS — TAPPED ON THE AUDIO THREAD, ANALYSED
//! OFF IT** — TASK-405 (PRD FR-115; Freally Handscore's FR-157–166).
//!
//! ▶ Handscore opened a capture stream of its own to hear a learner. ⛔ **That
//! capture is retired**: a lesson hears the input Wavelyne already records from
//! — the open device's inputs, drained into each block in step with the output
//! (`engine::render_block`'s `Block::input`), so an input frame and the output
//! frame of the same block share one sample number.
//!
//! # What the audio thread does here, and nothing more
//!
//! - **Only while open.** The bridge opens the tap for a purpose (a lesson, the
//!   tuner, a calibration, the Listen dialog) and closes it; closed, a block
//!   costs one relaxed load and the input is read by nothing.
//! - **One lane copied, or a stereo pair mixed to one**, into a preallocated
//!   single-producer, single-consumer ring ([`SampleRing`]), each span of the
//!   block announced by a [`Span`] header on a second ring: where it begins (the
//!   tap's own sample number), how many samples follow, and where the song was —
//!   so the reader places every detection on the song's ticks without asking
//!   the transport after the fact.
//! - **The metronome's clicks**, by sample, so a click coming back through a
//!   microphone is told apart from the learner (Handscore's decision 9).
//! - **A calibration's clicks, sounded** at output samples fixed when it starts
//!   (PRD FR-162), the metronome kept quiet meanwhile: the downbeat's click is
//!   the calibration's, and a second one would be found too.
//!
//! ⛔⛔ **No allocation, no lock, no wait** — every word below is an atomic, and
//! `tests/audio_thread.rs` holds a taping block to zero allocations. The
//! analysis (`wavelyne_score::listen`) runs on a worker the bridge owns, which
//! drains these rings.
//!
//! ⛔⛔ **Nothing heard is kept.** The rings hold a few seconds the worker reads
//! and throws away; nothing here or behind it writes a file
//! (`scripts/check-listen-private.mjs`).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

use crate::record::SampleRing;
use crate::transport::{BlockTimeline, State, Transport, SUBTICKS_PER_TICK};

/// The tap's sample ring, in mono samples: 2.7 s at 48 kHz, 0.68 s at 192 kHz —
/// far more than the worker, draining every few milliseconds, ever leaves.
pub const TAP_SAMPLES: usize = 1 << 17;
/// The most lanes mixed into one: every lane of the widest interface.
pub const MAX_LANES: u16 = 64;
/// The span headers waiting for the worker: one or two a block.
pub const SPANS: usize = 1 << 12;
/// The metronome's clicks waiting for the worker.
pub const BEATS: usize = 256;
/// A calibration's clicks (PRD FR-162: eight, refused with fewer than six back).
pub const CLICKS: usize = 8;
/// The calibration click's pitch (Hz) — the metronome's downbeat, exactly the
/// click `wavelyne_score::listen::latency` looks for.
pub const CLICK_HZ: f64 = 1_600.0;
/// Its length (s): the metronome's (`click::LENGTH_SECONDS`).
const CLICK_SECONDS: f64 = 0.030;
/// Its peak: the metronome's (`click::PEAK`), under a take rather than over it.
const CLICK_PEAK: f64 = 0.22;
/// No click sounding.
const SILENT: u32 = u32::MAX;
/// The jitter slack the input ring keeps (`record::JITTER_FRAMES`), counted in
/// the latency estimate.
const SLACK_FRAMES: u32 = crate::record::JITTER_FRAMES as u32;

/// ⛔ **One span of the tapped input**, as the reader takes it: its first
/// sample's number, how many samples of it are in the ring, and where the song
/// was there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    /// The open it belongs to ([`ListenTap::open`]'s answer).
    pub generation: u32,
    /// The tap's sample number of its first sample — counted from the open, one a
    /// frame, the input's and the output's alike.
    pub at: u64,
    /// How many of its samples are in the ring (fewer than the span when the
    /// ring was full: the rest were dropped, and counted).
    pub taken: u32,
    /// The song's tick at its first sample (fractional).
    pub tick: f64,
    /// How far the song moves a sample, in ticks — `0` while it stands.
    pub per_sample: f64,
    /// Whether the song plays through it: `false` stopped and counting in.
    pub playing: bool,
}

/// One metronome click, as the tap heard it struck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beat {
    /// The open it belongs to.
    pub generation: u32,
    /// The tap's sample number it was struck on.
    pub at: u64,
    /// The downbeat's.
    pub accent: bool,
}

/// A calibration as the audio thread has it so far (PRD FR-162).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sounding {
    /// The run it is ([`ListenTap::calibrate`]'s answer); `0` before any.
    pub run: u32,
    /// The tap's sample numbers its clicks sound (or sounded) on.
    pub sent: [u64; CLICKS],
    /// How many of them have sounded.
    pub sounded: usize,
}

/// A small single-producer, single-consumer ring of fixed-width records, each
/// `W` words. ⚠ Atomics rather than `unsafe`, for `record::SampleRing`'s reason.
/// ⚠ `pub(crate)`: Retro Record's tap (`retro.rs`) keeps its headers in one too.
#[derive(Debug)]
pub(crate) struct Records<const W: usize> {
    slots: Box<[[AtomicU64; W]]>,
    head: AtomicUsize,
    tail: AtomicUsize,
}

impl<const W: usize> Records<W> {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            slots: (0..capacity)
                .map(|_| std::array::from_fn(|_| AtomicU64::new(0)))
                .collect(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    /// Whether one more fits. ⛔ The writer's question: only the reader frees
    /// room, so an answer of yes stays true until the writer pushes.
    pub(crate) fn has_room(&self) -> bool {
        let head = self.head.load(Ordering::Relaxed);
        head.wrapping_sub(self.tail.load(Ordering::Acquire)) < self.slots.len()
    }

    /// ⛔ **The audio thread.** One record in; `false` when full.
    pub(crate) fn push(&self, words: [u64; W]) -> bool {
        if !self.has_room() {
            return false;
        }
        let head = self.head.load(Ordering::Relaxed);
        let slot = &self.slots[head % self.slots.len()];
        for (word, value) in slot.iter().zip(words) {
            word.store(value, Ordering::Relaxed);
        }
        // ⛔ Published after its words, so a reader that sees it sees them.
        self.head.store(head.wrapping_add(1), Ordering::Release);
        true
    }

    /// The reader's: the oldest record, taken.
    pub(crate) fn pop(&self) -> Option<[u64; W]> {
        let tail = self.tail.load(Ordering::Relaxed);
        if tail == self.head.load(Ordering::Acquire) {
            return None;
        }
        let slot = &self.slots[tail % self.slots.len()];
        let words = std::array::from_fn(|k| slot[k].load(Ordering::Relaxed));
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        Some(words)
    }

    /// The reader's: everything waiting let go.
    pub(crate) fn clear(&self) {
        self.tail
            .store(self.head.load(Ordering::Acquire), Ordering::Release);
    }

    /// ⛔ **The reader's: everything waiting let go, and every slot zeroed** — R6-10 (488.2),
    /// Retro Record's wipe: what the ring held is not left in its memory. ⚠ Only while the writer
    /// is out of its call and cannot come back into it (`retro::RetroTap::wipe` makes sure): the
    /// slots are the writer's, and the cursor it moves is left as it is.
    pub(crate) fn zero(&self) {
        for slot in &*self.slots {
            for word in slot {
                word.store(0, Ordering::Relaxed);
            }
        }
        self.clear();
    }
}

/// ⛔⛔ **THE LISTENING TAP** — one per engine, in [`crate::engine::Controls`],
/// so the callback and the bridge already hold it.
#[derive(Debug)]
pub struct ListenTap {
    // ── The bridge's words ────────────────────────────────────────────────
    /// Whether the input is heard at all: the light, exactly.
    open: AtomicBool,
    /// Which open this is; the audio thread counts its samples from 0 again
    /// when it changes.
    generation: AtomicU32,
    /// The lane copied (0-based), and how many from it are mixed (1 or 2).
    lanes: AtomicU32,
    /// Whether a calibration may sound (its purpose is the input's now).
    calibrating: AtomicBool,
    /// The calibration asked for last, its lead-in and its spacing (samples).
    asked: AtomicU32,
    lead: AtomicU32,
    every: AtomicU32,
    // ── The audio thread's words ──────────────────────────────────────────
    /// The open the audio thread is counting for.
    counting: AtomicU32,
    /// Samples heard since that open — the next block's first sample number.
    heard: AtomicU64,
    /// The engine's rate, its last block's length, the input's channels and its
    /// callback's period (frames), published every block, open or not.
    rate: AtomicU32,
    block: AtomicU32,
    channels: AtomicU32,
    period: AtomicU32,
    /// The calibration the audio thread took, its clicks, how many sounded,
    /// the next to sound and where the one sounding is.
    taken: AtomicU32,
    sent: [AtomicU64; CLICKS],
    sounded: AtomicU32,
    next: AtomicU32,
    click: AtomicU32,
    running: AtomicBool,
    /// Spans the header ring had no room for (their samples were not pushed).
    lost: AtomicU64,
    // ── The rings ─────────────────────────────────────────────────────────
    samples: SampleRing,
    spans: Records<4>,
    beats: Records<2>,
}

impl Default for ListenTap {
    fn default() -> Self {
        Self::new()
    }
}

impl ListenTap {
    /// A closed tap, its rings allocated. ⛔ Off the audio thread.
    #[must_use]
    pub fn new() -> Self {
        Self {
            open: AtomicBool::new(false),
            generation: AtomicU32::new(0),
            lanes: AtomicU32::new(1 << 16),
            calibrating: AtomicBool::new(false),
            asked: AtomicU32::new(0),
            lead: AtomicU32::new(0),
            every: AtomicU32::new(0),
            counting: AtomicU32::new(0),
            heard: AtomicU64::new(0),
            rate: AtomicU32::new(0),
            block: AtomicU32::new(0),
            channels: AtomicU32::new(0),
            period: AtomicU32::new(0),
            taken: AtomicU32::new(0),
            sent: std::array::from_fn(|_| AtomicU64::new(0)),
            sounded: AtomicU32::new(0),
            next: AtomicU32::new(0),
            click: AtomicU32::new(SILENT),
            running: AtomicBool::new(false),
            lost: AtomicU64::new(0),
            samples: SampleRing::new(TAP_SAMPLES),
            spans: Records::new(SPANS),
            beats: Records::new(BEATS),
        }
    }

    // ── The bridge ────────────────────────────────────────────────────────

    /// ⛔ **The bridge: the input opened** on `count` lanes from `first`
    /// (0-based) — one lane, a stereo pair, or every lane — mixed to one.
    /// Whatever the rings held is let go, and the audio thread counts from 0
    /// for this open: its answer.
    ///
    /// ⚠ Called with no reader running (the worker is started after it), so
    /// clearing the rings breaks no single-consumer rule; a block in flight
    /// that pushes after the clear is of the open before, and its headers say
    /// so.
    pub fn open(&self, first: u16, count: u16) -> u32 {
        self.samples.clear();
        self.spans.clear();
        self.beats.clear();
        self.lanes.store(
            u32::from(first) | u32::from(count.clamp(1, MAX_LANES)) << 16,
            Ordering::Relaxed,
        );
        self.calibrating.store(false, Ordering::Relaxed);
        let generation = self
            .generation
            .fetch_add(1, Ordering::AcqRel)
            .wrapping_add(1);
        self.open.store(true, Ordering::Release);
        generation
    }

    /// ⛔ **The bridge: the input closed.** The next block reads nothing.
    pub fn close(&self) {
        self.calibrating.store(false, Ordering::Relaxed);
        self.open.store(false, Ordering::Release);
    }

    /// Whether the input is open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::Acquire)
    }

    /// The open now (0 before the first).
    #[must_use]
    pub fn generation(&self) -> u32 {
        self.generation.load(Ordering::Acquire)
    }

    /// ⛔ **The bridge: a calibration** — eight clicks, the first `lead`
    /// samples after the next block begins and one every `every` samples, the
    /// metronome quiet until the last has rung. Its run number, which
    /// [`Self::sounding`] reports once the audio thread has taken it.
    pub fn calibrate(&self, lead: u32, every: u32) -> u32 {
        self.lead.store(lead, Ordering::Relaxed);
        self.every.store(every.max(1), Ordering::Relaxed);
        self.calibrating.store(true, Ordering::Relaxed);
        self.asked.fetch_add(1, Ordering::AcqRel).wrapping_add(1)
    }

    /// ⛔ **The bridge: no calibration sounds from the next block** (the input
    /// turned to another purpose, or closed).
    pub fn stop_calibrating(&self) {
        self.calibrating.store(false, Ordering::Relaxed);
    }

    /// The calibration as the audio thread has it.
    #[must_use]
    pub fn sounding(&self) -> Sounding {
        Sounding {
            run: self.taken.load(Ordering::Acquire),
            sent: std::array::from_fn(|k| self.sent[k].load(Ordering::Relaxed)),
            sounded: self.sounded.load(Ordering::Relaxed) as usize,
        }
    }

    /// ⛔ **Whether a calibration's clicks are sounding** — the metronome keeps
    /// quiet while they do.
    #[must_use]
    pub fn calibrating(&self) -> bool {
        self.calibrating.load(Ordering::Relaxed) && self.running.load(Ordering::Relaxed)
    }

    /// Samples heard since this open: the next block's first sample number.
    #[must_use]
    pub fn position(&self) -> u64 {
        self.heard.load(Ordering::Acquire)
    }

    /// The engine's rate (Hz), `0` before its first block.
    #[must_use]
    pub fn rate(&self) -> u32 {
        self.rate.load(Ordering::Relaxed)
    }

    /// The input's channels, as the last block had them.
    #[must_use]
    pub fn channels(&self) -> u16 {
        u16::try_from(self.channels.load(Ordering::Relaxed)).unwrap_or(u16::MAX)
    }

    /// The last block's length (frames).
    #[must_use]
    pub fn block_frames(&self) -> u32 {
        self.block.load(Ordering::Relaxed)
    }

    /// ⛔ **The round trip Wavelyne's own buffering gives, in frames** —
    /// labelled an estimate wherever it is shown (`crate::latency`'s rule: a
    /// floor, never a measurement). The output's block (its device buffer),
    /// the input's period (its device buffer), and the level the input ring is
    /// held at (`record::SampleRing::drain_live`: a block, a period and the
    /// jitter slack). `0` before the engine has run.
    #[must_use]
    pub fn estimated_round_trip(&self) -> u32 {
        let block = self.block.load(Ordering::Relaxed);
        if block == 0 {
            return 0;
        }
        let period = self.period.load(Ordering::Relaxed).max(block);
        block
            .saturating_mul(2)
            .saturating_add(period.saturating_mul(2))
            .saturating_add(SLACK_FRAMES)
    }

    /// Spans and samples that found no room, since the engine started.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.lost
            .load(Ordering::Relaxed)
            .saturating_add(self.samples.dropped())
    }

    // ── The reader (the bridge's worker) ──────────────────────────────────

    /// ⛔ **The reader: the next span's header**, its samples next in
    /// [`Self::read`].
    #[allow(clippy::cast_possible_truncation)]
    pub fn next_span(&self) -> Option<Span> {
        self.spans.pop().map(|[head, at, tick, per]| Span {
            generation: (head >> 32) as u32,
            playing: head & (1 << 31) != 0,
            taken: (head & 0x7FFF_FFFF) as u32,
            at,
            tick: f64::from_bits(tick),
            per_sample: f64::from_bits(per),
        })
    }

    /// ⛔ **The reader: samples into `out`**, as many as are waiting up to its
    /// length — a span's are all there once its header is.
    pub fn read(&self, out: &mut [f32]) -> usize {
        self.samples.drain(out)
    }

    /// ⛔ **The reader: the next metronome click.**
    #[allow(clippy::cast_possible_truncation)]
    pub fn next_beat(&self) -> Option<Beat> {
        self.beats.pop().map(|[head, at]| Beat {
            generation: (head >> 32) as u32,
            accent: head & 1 != 0,
            at,
        })
    }

    // ── The audio thread ──────────────────────────────────────────────────

    /// ⛔ **The live callback's own word, every block: the input's period**
    /// (frames), for the estimate. One relaxed store.
    pub fn note_period(&self, frames: usize) {
        self.period
            .store(u32::try_from(frames).unwrap_or(u32::MAX), Ordering::Relaxed);
    }

    /// ⛔⛔ **THE AUDIO THREAD, ONCE A BLOCK, AFTER THE GRAPH** (from
    /// `engine::render_block`): the block's `input` tapped into the rings and a
    /// calibration's clicks added to `output`. Allocates nothing, locks
    /// nothing, waits on nothing.
    #[allow(clippy::too_many_arguments)]
    pub fn block(
        &self,
        input: &[f32],
        input_channels: u16,
        output: &mut [f32],
        output_channels: u16,
        frames: usize,
        timeline: &BlockTimeline,
        state: State,
        transport: &Transport,
    ) {
        let rate = transport.sample_rate();
        self.rate.store(rate, Ordering::Relaxed);
        self.block
            .store(u32::try_from(frames).unwrap_or(u32::MAX), Ordering::Relaxed);
        self.channels
            .store(u32::from(input_channels), Ordering::Relaxed);
        if !self.open.load(Ordering::Acquire) {
            self.running.store(false, Ordering::Relaxed);
            self.click.store(SILENT, Ordering::Relaxed);
            return;
        }
        let generation = self.generation.load(Ordering::Acquire);
        if self.counting.swap(generation, Ordering::Relaxed) != generation {
            // ⛔ A new open: its samples are numbered from 0, and nothing of
            // the open before sounds on (`open` let its calibration go).
            self.heard.store(0, Ordering::Relaxed);
            self.running.store(false, Ordering::Relaxed);
            self.click.store(SILENT, Ordering::Relaxed);
        }
        let start = self.heard.load(Ordering::Relaxed);
        self.tap(
            input,
            input_channels,
            frames,
            timeline,
            state,
            transport,
            start,
            generation,
        );
        for click in timeline.clicks() {
            let _ = self.beats.push([
                u64::from(generation) << 32 | u64::from(click.accent),
                start + click.frame as u64,
            ]);
        }
        self.sound(output, usize::from(output_channels), frames, start, rate);
        self.heard.store(start + frames as u64, Ordering::Release);
    }

    /// Each span of the block, its header and its samples — and the frames no
    /// span covered (a timeline that overflowed) as one standing span, so the
    /// sample numbers never skip. ⚠ Every header carries `generation`, the open
    /// [`Self::block`] read once and counted for — never a second reading of it.
    #[allow(clippy::too_many_arguments)]
    fn tap(
        &self,
        input: &[f32],
        input_channels: u16,
        frames: usize,
        timeline: &BlockTimeline,
        state: State,
        transport: &Transport,
        start: u64,
        generation: u32,
    ) {
        let rate = transport.sample_rate();
        let mut covered = 0;
        for span in timeline.spans() {
            let end = (span.start_frame + span.frames).min(frames);
            if span.start_frame >= end {
                continue;
            }
            let playing = match state {
                State::Stopped => false,
                State::Playing | State::Recording => true,
                // ⚠ A count-in is the clock standing (Handscore's rule); the
                // span the take begins in plays from where it begins.
                State::CountingIn => {
                    transport.state().is_writing() && span.start_subtick >= transport.record_from()
                }
            };
            #[allow(clippy::cast_precision_loss)]
            let tick = span.start_subtick as f64 / SUBTICKS_PER_TICK as f64;
            #[allow(clippy::cast_precision_loss)]
            let per_sample = if playing {
                transport
                    .tempo()
                    .subticks_per_sample(span.start_subtick / SUBTICKS_PER_TICK, rate)
                    / SUBTICKS_PER_TICK as f64
            } else {
                0.0
            };
            self.push_span(
                generation,
                input,
                input_channels,
                span.start_frame..end,
                start,
                tick,
                per_sample,
                playing,
            );
            covered = covered.max(end);
        }
        if covered < frames {
            #[allow(clippy::cast_precision_loss)]
            let tick = transport.position() as f64 / SUBTICKS_PER_TICK as f64;
            self.push_span(
                generation,
                input,
                input_channels,
                covered..frames,
                start,
                tick,
                0.0,
                false,
            );
        }
    }

    /// One span: its samples (the lane, or the pair mixed) then its header.
    /// ⛔ No room for the header, and nothing of it is pushed: a header is what
    /// says how many samples follow, so the two rings never part.
    #[allow(clippy::too_many_arguments)]
    fn push_span(
        &self,
        generation: u32,
        input: &[f32],
        input_channels: u16,
        frames: std::ops::Range<usize>,
        start: u64,
        tick: f64,
        per_sample: f64,
        playing: bool,
    ) {
        if !self.spans.has_room() {
            self.lost.fetch_add(frames.len() as u64, Ordering::Relaxed);
            return;
        }
        let lanes = self.lanes.load(Ordering::Relaxed);
        let first = (lanes & 0xFFFF) as usize;
        let count = ((lanes >> 16) as usize).clamp(1, usize::from(MAX_LANES));
        let channels = usize::from(input_channels);
        let from = frames.start;
        let taken = self.samples.push_with(frames.len(), |offset| {
            let frame = from + offset;
            let mut sum = 0.0;
            let mut heard = 0_u32;
            for lane in first..first + count {
                if lane < channels {
                    if let Some(&sample) = input.get(frame * channels + lane) {
                        sum += sample;
                        heard += 1;
                    }
                }
            }
            // ⚠ A lane the device does not have (or an input that under-ran)
            // is silence — and several are the mean of what it has.
            if heard == 0 {
                0.0
            } else {
                #[allow(clippy::cast_precision_loss)]
                let mean = sum / heard as f32;
                mean
            }
        });
        let head =
            u64::from(generation) << 32 | u64::from(playing) << 31 | (taken as u64 & 0x7FFF_FFFF);
        let _ = self.spans.push([
            head,
            start + from as u64,
            tick.to_bits(),
            per_sample.to_bits(),
        ]);
    }

    /// A calibration's clicks into `output`: a run asked for since is begun —
    /// its eight clicks fixed from this block on — and each sounds on its own
    /// sample, on every channel.
    fn sound(&self, output: &mut [f32], channels: usize, frames: usize, start: u64, rate: u32) {
        if !self.calibrating.load(Ordering::Relaxed) || rate == 0 || channels == 0 {
            self.running.store(false, Ordering::Relaxed);
            self.click.store(SILENT, Ordering::Relaxed);
            return;
        }
        let asked = self.asked.load(Ordering::Acquire);
        if asked != self.taken.load(Ordering::Relaxed) {
            let lead = u64::from(self.lead.load(Ordering::Relaxed));
            let every = u64::from(self.every.load(Ordering::Relaxed));
            for (k, sent) in (0_u64..).zip(&self.sent) {
                sent.store(start + lead + k * every, Ordering::Relaxed);
            }
            self.sounded.store(0, Ordering::Relaxed);
            self.next.store(0, Ordering::Relaxed);
            self.click.store(SILENT, Ordering::Relaxed);
            self.running.store(true, Ordering::Relaxed);
            self.taken.store(asked, Ordering::Release);
        }
        if !self.running.load(Ordering::Relaxed) {
            return;
        }
        let mut next = self.next.load(Ordering::Relaxed) as usize;
        let mut click = self.click.load(Ordering::Relaxed);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let length = ((CLICK_SECONDS * f64::from(rate)) as u32).max(1);
        for frame in 0..frames {
            let at = start + frame as u64;
            if next < CLICKS && self.sent[next].load(Ordering::Relaxed) == at {
                click = 0;
                next += 1;
                self.sounded
                    .store(u32::try_from(next).unwrap_or(u32::MAX), Ordering::Relaxed);
            }
            if click == SILENT {
                continue;
            }
            // The metronome's downbeat, sample for sample: its pitch from phase
            // 0 under a squared fade (`click::Metronome`).
            let fall = f64::from(length - click) / f64::from(length);
            let phase = std::f64::consts::TAU * CLICK_HZ * f64::from(click) / f64::from(rate);
            #[allow(clippy::cast_possible_truncation)]
            let value = (phase.sin() * fall * fall * CLICK_PEAK) as f32;
            if let Some(lanes) = output.get_mut(frame * channels..(frame + 1) * channels) {
                for sample in lanes {
                    *sample += value;
                }
            }
            click += 1;
            if click >= length {
                click = SILENT;
            }
        }
        self.next
            .store(u32::try_from(next).unwrap_or(u32::MAX), Ordering::Relaxed);
        self.click.store(click, Ordering::Relaxed);
        if next >= CLICKS && click == SILENT {
            self.running.store(false, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::Transport;

    fn tap_block(
        tap: &ListenTap,
        transport: &mut Transport,
        input: &[f32],
        channels: u16,
    ) -> Vec<f32> {
        let frames = input.len() / usize::from(channels.max(1));
        let state = transport.state();
        let timeline = transport.advance(frames);
        let mut output = vec![0.0; frames * 2];
        tap.block(
            input,
            channels,
            &mut output,
            2,
            frames,
            &timeline,
            state,
            transport,
        );
        output
    }

    fn drain(tap: &ListenTap) -> Vec<(Span, Vec<f32>)> {
        let mut out = Vec::new();
        while let Some(span) = tap.next_span() {
            let mut samples = vec![0.0; span.taken as usize];
            assert_eq!(tap.read(&mut samples), samples.len());
            out.push((span, samples));
        }
        out
    }

    #[test]
    fn a_closed_tap_hears_nothing() {
        let tap = ListenTap::new();
        let mut transport = Transport::new(48_000);
        tap_block(&tap, &mut transport, &[0.5; 64], 1);
        assert!(drain(&tap).is_empty());
        assert_eq!(tap.rate(), 48_000, "the rate is published open or not");
        assert_eq!(tap.channels(), 1);
    }

    #[test]
    fn the_chosen_lane_is_copied_and_a_pair_is_mixed() {
        let tap = ListenTap::new();
        let mut transport = Transport::new(48_000);
        // Two channels: lane 0 at 0.2, lane 1 at 0.6.
        let input: Vec<f32> = (0..32).flat_map(|_| [0.2, 0.6]).collect();
        let generation = tap.open(1, 1);
        tap_block(&tap, &mut transport, &input, 2);
        let heard = drain(&tap);
        assert_eq!(heard.len(), 1);
        assert_eq!(heard[0].0.generation, generation);
        assert_eq!(heard[0].0.at, 0);
        assert!(heard[0].1.iter().all(|&s| (s - 0.6).abs() < 1e-6));
        tap.open(0, 2);
        tap_block(&tap, &mut transport, &input, 2);
        let heard = drain(&tap);
        assert_eq!(heard[0].0.at, 0, "a new open counts from 0 again");
        assert!(heard[0].1.iter().all(|&s| (s - 0.4).abs() < 1e-6));
        // A lane the device lacks is silence.
        tap.open(5, 1);
        tap_block(&tap, &mut transport, &input, 2);
        assert!(drain(&tap)[0].1.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn each_span_says_where_the_song_was() {
        let tap = ListenTap::new();
        let mut transport = Transport::new(48_000);
        tap.open(0, 1);
        tap_block(&tap, &mut transport, &[0.0; 480], 1);
        transport.play();
        tap_block(&tap, &mut transport, &[0.0; 480], 1);
        let heard = drain(&tap);
        assert_eq!(heard.len(), 2);
        assert!(!heard[0].0.playing);
        assert_eq!(heard[0].0.per_sample, 0.0);
        assert!(heard[1].0.playing);
        assert_eq!(heard[1].0.at, 480);
        // 120 BPM at 960 PPQ and 48 kHz: 0.04 ticks a sample.
        assert!(
            (heard[1].0.per_sample - 0.04).abs() < 1e-9,
            "{:?}",
            heard[1].0
        );
        assert_eq!(tap.position(), 960);
    }

    #[test]
    fn a_calibration_sounds_eight_clicks_on_the_samples_it_fixed() {
        let tap = ListenTap::new();
        let mut transport = Transport::new(48_000);
        tap.open(0, 1);
        let run = tap.calibrate(100, 2_000);
        let mut out = Vec::new();
        for _ in 0..40 {
            out.extend(tap_block(&tap, &mut transport, &[0.0; 512], 1));
        }
        let sounding = tap.sounding();
        assert_eq!(sounding.run, run);
        assert_eq!(sounding.sounded, CLICKS);
        assert_eq!(sounding.sent[0], 100);
        assert_eq!(sounding.sent[7], 14_100);
        // Each click starts on its sample (left channel), silence before.
        for sent in sounding.sent {
            let at = usize::try_from(sent).unwrap();
            assert_eq!(out[(at - 1) * 2], 0.0);
            assert!(out[(at + 3) * 2].abs() > 0.0, "a click at {at}");
        }
        assert!(
            !tap.calibrating(),
            "all eight rung: the metronome may sound again"
        );
    }
}
