//! ⛔⛔ **WAVELYNE RETRO RECORD — THE LAST MINUTES OF THE INPUT, ALWAYS** —
//! TASK-481–483 (PRD FR-144–146; the plan in `Freally Backroll/product-roadmap.md`,
//! FR-001–030 there).
//!
//! ▶ A take nobody pressed record for: the open device's inputs (and the
//! hardware keyboard's MIDI) kept in memory for 30 seconds to an hour, so the
//! riff played before anyone reached for the button is saved after the fact,
//! onto a track.
//!
//! # Two halves, and only one of them is the audio thread's
//!
//! - **[`RetroTap`]**, in [`crate::engine::Controls`] beside the listening tap:
//!   the audio thread copies the block's chosen lanes into a small
//!   preallocated single-producer, single-consumer ring ([`SampleRing`]), each
//!   span announced by a header on a second ring — its sample number, the wall
//!   clock and where the song was. ⛔ **No allocation, no lock, no wait**:
//!   every word is an atomic, and `tests/audio_thread.rs` holds a capturing
//!   block to zero allocations. It is fed ONLY by `engine::render_block`, the
//!   live callback's body: no offline render has one to feed
//!   (`tests/retro_record_is_never_printed.rs`).
//! - **[`Store`]**, the minutes themselves, owned by the application's worker
//!   (`wavelyne_app::retro`), which drains the tap every few milliseconds into
//!   it: the samples in the chosen format (f32, packed i24 or i16), a peak and
//!   energy summary every [`BUCKET`] frames (the waveform and the gate read
//!   that, never the samples), where the song was, and the MIDI on the same
//!   clock. A save copies out of it in chunks while the worker keeps draining,
//!   so **a save while capturing loses no sample**
//!   (`tests/retro_record_keeps_every_sample.rs`).
//!
//! ⛔⛔ **Nothing here writes a file or opens a socket.** What is held is held in
//! memory until the producer saves it, and [`Store::wipe`] zeroes it.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::listentap::Records;
use crate::record::SampleRing;
use crate::transport::{BlockTimeline, State, Transport, SUBTICKS_PER_TICK};

/// The tap's sample ring, in interleaved samples: 2.7 s of a stereo pair at
/// 48 kHz, 0.68 s at 192 kHz — far more than the worker, draining every ten
/// milliseconds, ever leaves, and the slack a save's copy never comes near.
pub const TRANSFER_SAMPLES: usize = 1 << 18;
/// The span headers waiting for the worker: one or two a block.
pub const SPANS: usize = 1 << 12;
/// The MIDI messages waiting for the worker.
pub const MIDI_WAITING: usize = 1 << 12;
/// ⛔ **The most lanes captured: a stereo pair.** One input device's pair is
/// what a producer plays into; a wider interface's other lanes are its other
/// tracks' business.
pub const MAX_LANES: u16 = 2;
/// The shortest buffer (s) — the plan's FR-003.
pub const MIN_SECONDS: u32 = 30;
/// The longest buffer (s): an hour.
pub const MAX_SECONDS: u32 = 3_600;
/// ⛔ **Frames per summary bucket**: the waveform and the gate read these, never
/// the samples. 5.3 ms at 48 kHz.
pub const BUCKET: usize = 256;
/// The most MIDI messages held: a very dense hour.
pub const MAX_MIDI: usize = 1 << 18;
/// The most song anchors held — one per stop, start, jump or tempo change.
pub const MAX_ANCHORS: usize = 1 << 16;
/// ⛔ **The gate sits this far above the noise floor** (dB) — FR-016's
/// *"floor + 9 dB"*. Pure arithmetic, no learning.
pub const GATE_ABOVE_FLOOR_DB: f32 = 9.0;
/// The floor assumed before any has been measured (dBFS).
pub const DEFAULT_FLOOR_DB: f32 = -70.0;
/// The lowest a measured floor can be (dBFS): digital silence is not a floor.
pub const LOWEST_FLOOR_DB: f32 = -96.0;
/// The sample rates a store accepts (Hz).
pub const RATES: std::ops::RangeInclusive<u32> = 8_000..=384_000;
/// ⛔ **The longest [`RetroTap::wipe`] waits for a block or a MIDI message to leave its call**
/// — a block's own copy takes microseconds; past this, something is wrong and the rings are
/// let go unzeroed rather than written under a producer.
pub const WIPE_WAIT: Duration = Duration::from_millis(250);

// ─────────────────────────────────────────────────────────────────────────────
// What is captured, and how it is kept
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **When the input is captured** — the plan's FR-028.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Every block, the transport rolling or not.
    #[default]
    Always,
    /// Only while the transport plays (or records).
    Playing,
    /// Only while a track is armed.
    Armed,
}

impl Mode {
    /// The word the tap keeps it in.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::Always => 0,
            Self::Playing => 1,
            Self::Armed => 2,
        }
    }

    /// The mode a word names; anything unknown is [`Mode::Always`].
    #[must_use]
    pub const fn from_code(code: u32) -> Self {
        match code {
            1 => Self::Playing,
            2 => Self::Armed,
            _ => Self::Always,
        }
    }
}

/// ⛔ **How a sample is kept in memory** — the plan's FR-004.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    /// 32-bit float, exactly as the device gave it.
    F32,
    /// 24-bit, packed into three bytes.
    #[default]
    I24,
    /// 16-bit.
    I16,
}

/// The largest 24-bit sample.
const I24_FULL: f32 = 8_388_607.0;
/// The largest 16-bit sample.
const I16_FULL: f32 = 32_767.0;

impl Format {
    /// The bytes one sample takes.
    #[must_use]
    pub const fn bytes(self) -> usize {
        match self {
            Self::F32 => 4,
            Self::I24 => 3,
            Self::I16 => 2,
        }
    }

    /// One sample into `out` (exactly [`Self::bytes`] long). ⚠ The integer
    /// formats clamp to full scale: an over came in, and it is kept at the rail
    /// rather than wrapped into a click. ⚠ Public so a saved file is written
    /// with the very rounding the buffer kept (`wavelyne_app::retro`).
    #[allow(clippy::cast_possible_truncation)]
    pub fn encode(self, sample: f32, out: &mut [u8]) {
        let sample = if sample.is_finite() { sample } else { 0.0 };
        match self {
            Self::F32 => out.copy_from_slice(&sample.to_le_bytes()),
            Self::I24 => {
                let value = (sample.clamp(-1.0, 1.0) * I24_FULL).round() as i32;
                out.copy_from_slice(&value.to_le_bytes()[..3]);
            }
            Self::I16 => {
                let value = (sample.clamp(-1.0, 1.0) * I16_FULL).round() as i16;
                out.copy_from_slice(&value.to_le_bytes());
            }
        }
    }

    /// One sample back out of `bytes` (exactly [`Self::bytes`] long).
    #[allow(clippy::cast_precision_loss)]
    #[must_use]
    pub fn decode(self, bytes: &[u8]) -> f32 {
        match self {
            Self::F32 => f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            Self::I24 => {
                // ⚠ The top byte's sign carried into the fourth, then shifted
                // back down: sign extension without a branch.
                let value = i32::from_le_bytes([0, bytes[0], bytes[1], bytes[2]]) >> 8;
                value as f32 / I24_FULL
            }
            Self::I16 => f32::from(i16::from_le_bytes([bytes[0], bytes[1]])) / I16_FULL,
        }
    }
}

/// ⛔ **The memory a buffer of `seconds` takes**, in bytes — the figure the
/// panel shows before it is applied (FR-003, FR-004): ten minutes of a stereo
/// pair at 48 kHz is 230.4 MB in f32, 172.8 MB in i24 and 115.2 MB in i16.
#[must_use]
pub fn bytes_for(seconds: u32, rate: u32, channels: u16, format: Format) -> u64 {
    u64::from(seconds) * u64::from(rate) * u64::from(channels) * format.bytes() as u64
}

/// A power (mean square, full scale 1) in dBFS; silence is [`f32::NEG_INFINITY`].
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn power_db(power: f64) -> f32 {
    if power <= 0.0 || !power.is_finite() {
        f32::NEG_INFINITY
    } else {
        (10.0 * power.log10()) as f32
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The tap: the audio thread's half
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **One span of the captured input, as the reader takes it.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    /// The open it belongs to ([`RetroTap::open`]'s answer).
    pub generation: u32,
    /// The tap's frame number of its first frame — counted from the open, one
    /// a frame of every block, captured or not, so a gap is a jump in it.
    pub at: u64,
    /// How many of its frames are in the ring (fewer than the span when the
    /// ring was full: the rest were dropped, and counted).
    pub taken: u32,
    /// The wall clock at its first frame: nanoseconds since the tap was made.
    pub nanos: u64,
    /// The song's tick at its first frame (fractional).
    pub tick: f64,
    /// How far the song moves a frame, in ticks — `0` while it stands.
    pub per_sample: f64,
    /// Whether the song plays through it.
    pub playing: bool,
}

/// ⛔ **One MIDI message, as the reader takes it**: when it arrived and its
/// bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiEvent {
    /// The open it belongs to.
    pub generation: u32,
    /// When it arrived: nanoseconds since the tap was made — the clock the
    /// spans carry, so it lands on the frame it was played on.
    pub nanos: u64,
    /// Its bytes; only the first [`Self::len`] are meaningful.
    pub bytes: [u8; 3],
    /// How many bytes it has (1 to 3).
    pub len: u8,
}

/// ⛔⛔ **THE RETRO RECORD TAP** — one per engine, in
/// [`crate::engine::Controls`], so the callback and the bridge already hold it.
#[derive(Debug)]
pub struct RetroTap {
    // ── The bridge's words ────────────────────────────────────────────────
    /// Whether the input is captured at all: the indicator, exactly.
    open: AtomicBool,
    /// Which open this is; the audio thread counts its frames from 0 again
    /// when it changes.
    generation: AtomicU32,
    /// [`Mode::code`].
    mode: AtomicU32,
    /// Whether a track is armed — written by the application, read for
    /// [`Mode::Armed`].
    armed: AtomicBool,
    /// The first lane captured (0-based), and how many (0 to [`MAX_LANES`]).
    lanes: AtomicU32,
    // ── The audio thread's words ──────────────────────────────────────────
    /// The open the audio thread is counting for.
    counting: AtomicU32,
    /// Frames heard since that open — the next block's first frame number.
    heard: AtomicU64,
    /// ⛔ **Whether the last block was captured** — the mode's answer; the MIDI
    /// door asks it too, so a note is kept exactly when the audio is.
    capturing: AtomicBool,
    /// The engine's rate and the input's channels, published every block.
    rate: AtomicU32,
    channels: AtomicU32,
    /// Frames that found no room, since the tap was made.
    lost: AtomicU64,
    /// MIDI messages that found no room.
    lost_midi: AtomicU64,
    /// ⛔ R6-10 (488.2): **the audio thread is inside [`Self::block`]** — said before it reads
    /// `open`, so [`Self::wipe`] knows when no block can push. ⚠ An atomic, never a lock.
    in_block: AtomicBool,
    /// ⛔ R6-10: **the MIDI door is inside [`Self::midi`]**, the same way.
    in_midi: AtomicBool,
    // ── The clock ─────────────────────────────────────────────────────────
    /// ⛔ **One clock for the audio and the MIDI**: both stamped against it.
    epoch: Instant,
    /// The wall clock at `epoch`, in milliseconds since 1970 — what a saved
    /// file's broadcast-wave timestamp is worked out from.
    epoch_unix_ms: u64,
    // ── The rings ─────────────────────────────────────────────────────────
    samples: SampleRing,
    spans: Records<5>,
    midi: Records<2>,
}

impl Default for RetroTap {
    fn default() -> Self {
        Self::new()
    }
}

impl RetroTap {
    /// A closed tap, its rings allocated. ⛔ Off the audio thread.
    #[must_use]
    pub fn new() -> Self {
        let epoch_unix_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
            .unwrap_or(0);
        Self {
            open: AtomicBool::new(false),
            generation: AtomicU32::new(0),
            mode: AtomicU32::new(Mode::Always.code()),
            armed: AtomicBool::new(false),
            lanes: AtomicU32::new(0),
            counting: AtomicU32::new(0),
            heard: AtomicU64::new(0),
            capturing: AtomicBool::new(false),
            rate: AtomicU32::new(0),
            channels: AtomicU32::new(0),
            lost: AtomicU64::new(0),
            lost_midi: AtomicU64::new(0),
            in_block: AtomicBool::new(false),
            in_midi: AtomicBool::new(false),
            epoch: Instant::now(),
            epoch_unix_ms,
            samples: SampleRing::new(TRANSFER_SAMPLES),
            spans: Records::new(SPANS),
            midi: Records::new(MIDI_WAITING),
        }
    }

    // ── The bridge ────────────────────────────────────────────────────────

    /// ⛔ **The bridge: capture begins** on `count` lanes from `first`
    /// (0-based; at most [`MAX_LANES`], and 0 for MIDI alone), when `mode`
    /// says. Whatever the rings held is let go and the audio thread counts from
    /// 0 for this open: its answer.
    ///
    /// ⚠ Called by the reader (the worker) or with none running, so clearing
    /// the rings breaks no single-consumer rule; a block in flight that pushes
    /// after the clear is of the open before, and its headers say so.
    pub fn open(&self, first: u16, count: u16, mode: Mode) -> u32 {
        self.clear();
        self.lanes.store(
            u32::from(first) | u32::from(count.min(MAX_LANES)) << 16,
            Ordering::Relaxed,
        );
        self.mode.store(mode.code(), Ordering::Relaxed);
        let generation = self
            .generation
            .fetch_add(1, Ordering::AcqRel)
            .wrapping_add(1);
        self.open.store(true, Ordering::Release);
        generation
    }

    /// ⛔ **The bridge: capture stops.** The next block captures nothing.
    pub fn close(&self) {
        // ⚠ `SeqCst`: one side of [`Self::wipe`]'s handshake (see there).
        self.open.store(false, Ordering::SeqCst);
        self.capturing.store(false, Ordering::Relaxed);
    }

    /// Whether capture is on (whatever the mode is holding it to).
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::Acquire)
    }

    /// The open now (0 before the first).
    #[must_use]
    pub fn generation(&self) -> u32 {
        self.generation.load(Ordering::Acquire)
    }

    /// ⛔ **When capture happens**, from the next block.
    pub fn set_mode(&self, mode: Mode) {
        self.mode.store(mode.code(), Ordering::Relaxed);
    }

    /// The mode the tap is in.
    #[must_use]
    pub fn mode(&self) -> Mode {
        Mode::from_code(self.mode.load(Ordering::Relaxed))
    }

    /// ⛔ **Whether a track is armed**, for [`Mode::Armed`].
    pub fn set_armed(&self, armed: bool) {
        self.armed.store(armed, Ordering::Relaxed);
    }

    /// ⛔ **Whether the last block was captured**: open, and the mode allowing.
    #[must_use]
    pub fn capturing(&self) -> bool {
        self.open.load(Ordering::Acquire) && self.capturing.load(Ordering::Relaxed)
    }

    /// The first lane and how many are captured.
    #[must_use]
    pub fn lanes(&self) -> (u16, u16) {
        let word = self.lanes.load(Ordering::Relaxed);
        #[allow(clippy::cast_possible_truncation)]
        ((word & 0xFFFF) as u16, (word >> 16) as u16)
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

    /// Frames heard since this open.
    #[must_use]
    pub fn position(&self) -> u64 {
        self.heard.load(Ordering::Acquire)
    }

    /// Frames and MIDI messages that found no room, since the tap was made.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.lost
            .load(Ordering::Relaxed)
            .saturating_add(self.lost_midi.load(Ordering::Relaxed))
    }

    /// ⛔ **The tap's clock now**: nanoseconds since it was made.
    #[must_use]
    pub fn now_nanos(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_nanos()).unwrap_or(u64::MAX)
    }

    /// The wall clock at the tap's clock's zero, in milliseconds since 1970.
    #[must_use]
    pub const fn epoch_unix_ms(&self) -> u64 {
        self.epoch_unix_ms
    }

    // ── The MIDI door (the port's own thread) ─────────────────────────────

    /// ⛔⛔ **A MESSAGE FROM THE HARDWARE KEYBOARD**, on the MIDI stack's
    /// thread, kept when the audio is (open, and the mode allowing) and stamped
    /// with this tap's clock. Channel messages only: clock, sysex and active
    /// sensing are not a performance. `false` when it was not kept.
    ///
    /// ⚠ Single producer: the one open port's thread, as `LiveNotes` has it.
    pub fn midi(&self, bytes: &[u8]) -> bool {
        // ⛔ R6-10 (488.2): inside, said before `open` is read — [`Self::wipe`]'s handshake.
        self.in_midi.store(true, Ordering::SeqCst);
        let kept = self.keep_midi(bytes);
        self.in_midi.store(false, Ordering::Release);
        kept
    }

    /// [`Self::midi`]'s body.
    fn keep_midi(&self, bytes: &[u8]) -> bool {
        if !(self.open.load(Ordering::SeqCst) && self.capturing.load(Ordering::Relaxed)) {
            return false;
        }
        let Some(&status) = bytes.first() else {
            return false;
        };
        if !(0x80..0xF0).contains(&status) {
            return false;
        }
        let len = bytes.len().min(3);
        let byte = |at: usize| u64::from(bytes.get(at).copied().unwrap_or(0) & 0x7F);
        let word = u64::from(self.generation.load(Ordering::Acquire)) << 32
            | (len as u64) << 24
            | byte(2) << 16
            | byte(1) << 8
            | u64::from(status);
        if self.midi.push([self.now_nanos(), word]) {
            true
        } else {
            self.lost_midi.fetch_add(1, Ordering::Relaxed);
            false
        }
    }

    // ── The reader (the application's worker) ─────────────────────────────

    /// ⛔ **The reader: the next span's header**, its `taken × lanes` samples
    /// next in [`Self::read`].
    #[allow(clippy::cast_possible_truncation)]
    pub fn next_span(&self) -> Option<Span> {
        self.spans.pop().map(|[head, at, nanos, tick, per]| Span {
            generation: (head >> 32) as u32,
            playing: head & (1 << 31) != 0,
            taken: (head & 0x7FFF_FFFF) as u32,
            at,
            nanos,
            tick: f64::from_bits(tick),
            per_sample: f64::from_bits(per),
        })
    }

    /// ⛔ **The reader: samples into `out`**, as many as are waiting up to its
    /// length — a span's are all there once its header is.
    pub fn read(&self, out: &mut [f32]) -> usize {
        self.samples.drain(out)
    }

    /// ⛔ **The reader: the next MIDI message.**
    #[allow(clippy::cast_possible_truncation)]
    pub fn next_midi(&self) -> Option<MidiEvent> {
        self.midi.pop().map(|[nanos, word]| MidiEvent {
            generation: (word >> 32) as u32,
            nanos,
            bytes: [word as u8, (word >> 8) as u8, (word >> 16) as u8],
            len: ((word >> 24) & 0xFF) as u8,
        })
    }

    /// ⛔ **The reader: everything waiting let go** — a wipe, or a new open.
    pub fn clear(&self) {
        self.samples.clear();
        self.spans.clear();
        self.midi.clear();
    }

    /// ⛔⛔ **THE READER: THE PANIC WIPE'S HALF HERE** — R6-10 (488.2). Capture stopped, and every
    /// slot of the three hand-over rings ZEROED, not only let go by their cursors: the last
    /// seconds of the input and the last notes played are not left in this memory (FR-025:
    /// *"wipe zeroes the ring"*). `false` when a producer was still inside its call after
    /// [`WIPE_WAIT`]; the rings are then only let go.
    ///
    /// ⛔ **No producer ever waits on anything.** Each says it is inside its call before it reads
    /// `open` ([`Self::block`], [`Self::midi`]) and this side closes before it looks (all
    /// `SeqCst`), so once the tap is closed and neither is inside, neither can push again until
    /// the next [`Self::open`] — whose `open` store (`Release`) hands them the cursors this
    /// leaves. ⚠ This side is the one that waits: the reader's thread, never the audio thread.
    /// The reader's call, with no other reader running.
    pub fn wipe(&self) -> bool {
        self.close();
        let deadline = Instant::now() + WIPE_WAIT;
        while self.in_block.load(Ordering::SeqCst) || self.in_midi.load(Ordering::SeqCst) {
            if Instant::now() >= deadline {
                self.clear();
                return false;
            }
            std::thread::yield_now();
        }
        // ⚠ The sample ring's slots are reached through its writer's own door: emptied, filled
        // with silence to its capacity — every slot once — and emptied again.
        self.samples.clear();
        let _ = self.samples.push_with(self.samples.capacity(), |_| 0.0);
        self.samples.clear();
        self.spans.zero();
        self.midi.zero();
        true
    }

    // ── The audio thread ──────────────────────────────────────────────────

    /// ⛔⛔ **THE AUDIO THREAD, ONCE A BLOCK, AFTER THE GRAPH** (from
    /// `engine::render_block`, and from nothing else): the block's chosen lanes
    /// into the ring, each span with where the song was. Allocates nothing,
    /// locks nothing, waits on nothing. ⚠ One load and three stores while
    /// capture is off.
    pub fn block(
        &self,
        input: &[f32],
        input_channels: u16,
        frames: usize,
        timeline: &BlockTimeline,
        state: State,
        transport: &Transport,
    ) {
        // ⛔ R6-10 (488.2): inside, said before `open` is read — [`Self::wipe`]'s handshake. Two
        // atomic stores a block; nothing waits.
        self.in_block.store(true, Ordering::SeqCst);
        self.rate.store(transport.sample_rate(), Ordering::Relaxed);
        self.channels
            .store(u32::from(input_channels), Ordering::Relaxed);
        if !self.open.load(Ordering::SeqCst) {
            self.capturing.store(false, Ordering::Relaxed);
            self.in_block.store(false, Ordering::Release);
            return;
        }
        let generation = self.generation.load(Ordering::Acquire);
        if self.counting.swap(generation, Ordering::Relaxed) != generation {
            // ⛔ A new open: its frames are numbered from 0.
            self.heard.store(0, Ordering::Relaxed);
        }
        let start = self.heard.load(Ordering::Relaxed);
        let rolling = matches!(state, State::Playing | State::Recording);
        let wanted = match self.mode() {
            Mode::Always => true,
            Mode::Playing => rolling,
            Mode::Armed => self.armed.load(Ordering::Relaxed),
        };
        self.capturing.store(wanted, Ordering::Relaxed);
        if wanted {
            let nanos = self.now_nanos();
            self.tap(
                input,
                input_channels,
                frames,
                timeline,
                rolling,
                transport,
                (start, nanos, generation),
            );
        }
        self.heard.store(start + frames as u64, Ordering::Release);
        self.in_block.store(false, Ordering::Release);
    }

    /// Each span of the block, its header and its samples — and the frames no
    /// span covered (a timeline that overflowed) as one standing span, so the
    /// frame numbers never skip.
    #[allow(clippy::too_many_arguments, clippy::cast_precision_loss)]
    fn tap(
        &self,
        input: &[f32],
        input_channels: u16,
        frames: usize,
        timeline: &BlockTimeline,
        rolling: bool,
        transport: &Transport,
        (start, nanos, generation): (u64, u64, u32),
    ) {
        let rate = transport.sample_rate().max(1);
        let mut covered = 0;
        for span in timeline.spans() {
            let end = (span.start_frame + span.frames).min(frames);
            if span.start_frame >= end {
                continue;
            }
            let tick = span.start_subtick as f64 / SUBTICKS_PER_TICK as f64;
            // ⛔ R6-8 (488.2): the still tail after a Pause marker stands on it — the
            // transport stopped there partway through the block (`BlockTimeline::paused_at`).
            let rolling = rolling
                && timeline
                    .paused_at
                    .is_none_or(|frame| span.start_frame < frame);
            let per_sample = if rolling {
                transport
                    .tempo()
                    .subticks_per_sample(span.start_subtick / SUBTICKS_PER_TICK, rate)
                    / SUBTICKS_PER_TICK as f64
            } else {
                0.0
            };
            self.push_span(
                input,
                input_channels,
                span.start_frame..end,
                (start, nanos, generation, rate),
                (tick, per_sample, rolling),
            );
            covered = covered.max(end);
        }
        if covered < frames {
            let tick = transport.position() as f64 / SUBTICKS_PER_TICK as f64;
            self.push_span(
                input,
                input_channels,
                covered..frames,
                (start, nanos, generation, rate),
                (tick, 0.0, false),
            );
        }
    }

    /// One span: its samples (as many whole frames as fit) and its header.
    fn push_span(
        &self,
        input: &[f32],
        input_channels: u16,
        frames: std::ops::Range<usize>,
        (start, nanos, generation, rate): (u64, u64, u32, u32),
        (tick, per_sample, playing): (f64, f64, bool),
    ) {
        let length = frames.end - frames.start;
        if !self.spans.has_room() {
            self.lost.fetch_add(length as u64, Ordering::Relaxed);
            return;
        }
        let (first, count) = self.lanes();
        let lanes = usize::from(count);
        let channels = usize::from(input_channels);
        let room = (self.samples.capacity() - self.samples.len()).checked_div(lanes);
        let taken = if let Some(room) = room {
            let taken = length.min(room);
            let from = frames.start;
            let _ = self.samples.push_with(taken * lanes, |offset| {
                let frame = from + offset / lanes;
                let lane = usize::from(first) + offset % lanes;
                // ⚠ A lane past the device's own channels is silence, never a
                // read past the block.
                if lane < channels {
                    input.get(frame * channels + lane).copied().unwrap_or(0.0)
                } else {
                    0.0
                }
            });
            taken
        } else {
            // ⚠ MIDI alone (no lanes): the clock still advances, no samples are kept.
            length
        };
        if taken < length {
            self.lost
                .fetch_add((length - taken) as u64, Ordering::Relaxed);
        }
        let offset_nanos = frames.start as u64 * 1_000_000_000 / u64::from(rate);
        let taken_word = u64::try_from(taken).unwrap_or(0) & 0x7FFF_FFFF;
        let _ = self.spans.push([
            u64::from(generation) << 32 | u64::from(playing) << 31 | taken_word,
            start + frames.start as u64,
            nanos + offset_nanos,
            tick.to_bits(),
            per_sample.to_bits(),
        ]);
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The store: the minutes themselves, the worker's
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **Where the song was at a frame of the store** — kept where the
/// relation changes (a start, a stop, a jump, a loop's wrap, a tempo change),
/// never per block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    /// The store's frame number it holds from.
    pub frame: u64,
    /// The song's tick there.
    pub tick: f64,
    /// Ticks a frame from there, `0` while the song stands.
    pub per_sample: f64,
    /// Whether the song was playing.
    pub playing: bool,
    /// The tap's clock there (ns).
    pub nanos: u64,
}

/// ⛔ **One MIDI message held**, on the store's frame clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldMidi {
    /// The store frame it was played on.
    pub frame: u64,
    /// Its bytes.
    pub bytes: [u8; 3],
    /// How many are meaningful.
    pub len: u8,
}

/// A bucket's summary: the lowest and highest sample of any lane, and the
/// sum over its frames of each frame's mean square.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Bucket {
    min: f32,
    max: f32,
    energy: f32,
}

/// ⛔ **Why a store could not be made, or a range not read.**
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// The machine would not give the memory.
    #[error("this computer would not give Retro Record {bytes} bytes of memory")]
    OutOfMemory {
        /// What was asked for.
        bytes: u64,
    },
    /// A rate outside [`RATES`].
    #[error("Retro Record cannot keep audio at {rate} Hz")]
    Rate {
        /// The rate.
        rate: u32,
    },
    /// The range asked for is no longer held: it was overwritten.
    #[error("that part of the buffer has already been overwritten")]
    Overwritten,
}

/// ⛔⛔ **THE LAST MINUTES, HELD** — the worker's, behind its lock.
#[derive(Debug)]
pub struct Store {
    format: Format,
    channels: u16,
    rate: u32,
    /// Frames held at most.
    capacity: usize,
    /// ⛔ The samples, interleaved, in `format`, frame `n` at `n % capacity`.
    data: Vec<u8>,
    /// Frames ever written: the next frame's number.
    written: u64,
    /// The summary, bucket `b` at `b % buckets.len()`.
    buckets: Vec<Bucket>,
    anchors: VecDeque<Anchor>,
    midi: VecDeque<HeldMidi>,
    /// The tap frame the next span continues from.
    next_at: Option<u64>,
    /// ⛔ The latest span's end, on both clocks: a MIDI message's frame is
    /// worked out from the nearest one, so the sample clock's drift against
    /// the wall clock never accumulates.
    clock: Option<(u64, u64)>,
    /// How many of the newest frames are exact zeros (the input's permission).
    zeros: u64,
    /// MIDI messages that fell off the front for room.
    lost_midi: u64,
}

impl Store {
    /// ⛔ **A store of `seconds`** (clamped to [`MIN_SECONDS`]–[`MAX_SECONDS`])
    /// of `channels` lanes at `rate`, in `format`. ⛔ The memory is asked for
    /// with `try_reserve_exact`, so a size the machine cannot give is a refusal
    /// rather than an aborted process, and it is zeroed — which is what makes
    /// the RAM the panel shows the RAM really held.
    ///
    /// # Errors
    /// [`StoreError::Rate`] or [`StoreError::OutOfMemory`].
    pub fn new(seconds: u32, rate: u32, channels: u16, format: Format) -> Result<Self, StoreError> {
        if !RATES.contains(&rate) {
            return Err(StoreError::Rate { rate });
        }
        let seconds = seconds.clamp(MIN_SECONDS, MAX_SECONDS);
        let channels = channels.min(MAX_LANES);
        let capacity = seconds as usize * rate as usize;
        let bytes = bytes_for(seconds, rate, channels, format);
        let length = usize::try_from(bytes).map_err(|_| StoreError::OutOfMemory { bytes })?;
        let mut data = Vec::new();
        data.try_reserve_exact(length)
            .map_err(|_| StoreError::OutOfMemory { bytes })?;
        data.resize(length, 0);
        let mut buckets = Vec::new();
        let count = capacity / BUCKET + 2;
        buckets
            .try_reserve_exact(count)
            .map_err(|_| StoreError::OutOfMemory { bytes })?;
        buckets.resize(count, Bucket::default());
        Ok(Self {
            format,
            channels,
            rate,
            capacity,
            data,
            written: 0,
            buckets,
            anchors: VecDeque::new(),
            midi: VecDeque::new(),
            next_at: None,
            clock: None,
            zeros: 0,
            lost_midi: 0,
        })
    }

    /// The format samples are kept in.
    #[must_use]
    pub const fn format(&self) -> Format {
        self.format
    }

    /// The lanes kept (0 for MIDI alone).
    #[must_use]
    pub const fn channels(&self) -> u16 {
        self.channels
    }

    /// The rate (Hz).
    #[must_use]
    pub const fn rate(&self) -> u32 {
        self.rate
    }

    /// The most frames held.
    #[must_use]
    pub const fn capacity(&self) -> usize {
        self.capacity
    }

    /// Frames ever written: the newest frame is one before.
    #[must_use]
    pub const fn written(&self) -> u64 {
        self.written
    }

    /// ⛔ **The oldest frame still held.**
    #[must_use]
    pub const fn oldest(&self) -> u64 {
        self.written.saturating_sub(self.capacity as u64)
    }

    /// Frames held now.
    #[must_use]
    pub const fn held(&self) -> u64 {
        self.written - self.oldest()
    }

    /// ⛔ **The memory this store holds**, in bytes: the samples, the summary,
    /// the anchors and the MIDI.
    #[must_use]
    pub fn held_bytes(&self) -> u64 {
        let bytes = self.data.capacity()
            + self.buckets.capacity() * std::mem::size_of::<Bucket>()
            + self.anchors.capacity() * std::mem::size_of::<Anchor>()
            + self.midi.capacity() * std::mem::size_of::<HeldMidi>();
        bytes as u64
    }

    /// How many of the newest frames are exact zeros — an input that has been
    /// digital silence for seconds is a permission the system did not give.
    #[must_use]
    pub const fn zero_frames(&self) -> u64 {
        self.zeros
    }

    /// MIDI messages that fell off the front for room.
    #[must_use]
    pub const fn midi_dropped(&self) -> u64 {
        self.lost_midi
    }

    /// MIDI messages held.
    #[must_use]
    pub fn midi_held(&self) -> usize {
        self.midi.len()
    }

    /// ⛔⛔ **A SPAN FROM THE TAP, AND ITS SAMPLES** (`span.taken × channels`
    /// of them, interleaved).
    pub fn take(&mut self, span: &Span, samples: &[f32]) {
        let frames = span.taken as usize;
        let lanes = usize::from(self.channels);
        self.anchor(span);
        let bytes = self.format.bytes();
        // ⚠ MIDI alone keeps no samples: only the clock moves.
        let sampled = if lanes == 0 { 0 } else { frames };
        for frame in 0..sampled {
            let at = self.written + frame as u64;
            let slot = (at % self.capacity as u64) as usize;
            let bucket = (at / BUCKET as u64) as usize % self.buckets.len();
            if at.is_multiple_of(BUCKET as u64) {
                self.buckets[bucket] = Bucket::default();
            }
            let mut square = 0.0_f32;
            let mut silent = true;
            for lane in 0..lanes {
                let sample = samples.get(frame * lanes + lane).copied().unwrap_or(0.0);
                let sample = if sample.is_finite() { sample } else { 0.0 };
                let start = (slot * lanes + lane) * bytes;
                self.format
                    .encode(sample, &mut self.data[start..start + bytes]);
                let kept = &mut self.buckets[bucket];
                kept.min = kept.min.min(sample);
                kept.max = kept.max.max(sample);
                square += sample * sample;
                silent &= sample == 0.0;
            }
            #[allow(clippy::cast_precision_loss)]
            let mean = square / lanes as f32;
            self.buckets[bucket].energy += mean;
            self.zeros = if silent { self.zeros + 1 } else { 0 };
        }
        self.written += frames as u64;
        self.next_at = Some(span.at + u64::from(span.taken));
        self.clock = Some((self.written, span.nanos + self.nanos_of(span.taken)));
        let oldest = self.oldest();
        while self.anchors.len() > 1 && self.anchors[1].frame <= oldest {
            self.anchors.pop_front();
        }
        while self.midi.front().is_some_and(|held| held.frame < oldest) {
            self.midi.pop_front();
        }
    }

    /// Nanoseconds `frames` take at this store's rate.
    fn nanos_of(&self, frames: u32) -> u64 {
        u64::from(frames) * 1_000_000_000 / u64::from(self.rate.max(1))
    }

    /// A new anchor where the span does not continue the last one.
    fn anchor(&mut self, span: &Span) {
        let continues = self.next_at == Some(span.at)
            && self.anchors.back().is_some_and(|last| {
                if last.playing != span.playing {
                    return false;
                }
                if !span.playing {
                    return true;
                }
                #[allow(clippy::cast_precision_loss)]
                let predicted = last.tick + (self.written - last.frame) as f64 * last.per_sample;
                (predicted - span.tick).abs() < 0.5
                    && (last.per_sample - span.per_sample).abs() <= last.per_sample.abs() * 1e-9
            });
        if continues {
            return;
        }
        if self.anchors.len() >= MAX_ANCHORS {
            self.anchors.pop_front();
        }
        self.anchors.push_back(Anchor {
            frame: self.written,
            tick: span.tick,
            per_sample: span.per_sample,
            playing: span.playing,
            nanos: span.nanos,
        });
    }

    /// ⛔ **A MIDI message, placed on the frame it was played on** — worked out
    /// from the latest span's clock, so it is as close as the callback's own
    /// timing.
    pub fn note_midi(&mut self, event: &MidiEvent) {
        let Some((frame, nanos)) = self.clock else {
            return;
        };
        let rate = u128::from(self.rate);
        let at = if event.nanos >= nanos {
            let ahead = u128::from(event.nanos - nanos) * rate / 1_000_000_000;
            frame.saturating_add(u64::try_from(ahead).unwrap_or(u64::MAX))
        } else {
            let behind = u128::from(nanos - event.nanos) * rate / 1_000_000_000;
            frame.saturating_sub(u64::try_from(behind).unwrap_or(u64::MAX))
        };
        let at = at.clamp(self.oldest(), self.written);
        if self.midi.len() >= MAX_MIDI {
            self.midi.pop_front();
            self.lost_midi += 1;
        }
        // ⚠ Kept in order even when a late message lands before the last.
        let index = self.midi.partition_point(|held| held.frame <= at);
        self.midi.insert(
            index,
            HeldMidi {
                frame: at,
                bytes: event.bytes,
                len: event.len,
            },
        );
    }

    /// ⛔ **Frames `from..to` decoded onto the end of `out`**, interleaved.
    ///
    /// # Errors
    /// [`StoreError::Overwritten`] when any of the range is no longer held.
    pub fn copy(&self, from: u64, to: u64, out: &mut Vec<f32>) -> Result<(), StoreError> {
        if from < self.oldest() || to > self.written || from > to {
            return Err(StoreError::Overwritten);
        }
        let lanes = usize::from(self.channels);
        let bytes = self.format.bytes();
        for at in from..to {
            let slot = (at % self.capacity as u64) as usize;
            for lane in 0..lanes {
                let start = (slot * lanes + lane) * bytes;
                out.push(self.format.decode(&self.data[start..start + bytes]));
            }
        }
        Ok(())
    }

    /// ⛔ **The MIDI played in frames `from..to`**, in order.
    #[must_use]
    pub fn midi_in(&self, from: u64, to: u64) -> Vec<HeldMidi> {
        let first = self.midi.partition_point(|held| held.frame < from);
        self.midi
            .iter()
            .skip(first)
            .take_while(|held| held.frame < to)
            .copied()
            .collect()
    }

    /// ⛔ **Where the song was at `frame`**: the anchor that holds there.
    #[must_use]
    pub fn anchor_at(&self, frame: u64) -> Option<Anchor> {
        let index = self.anchors.partition_point(|anchor| anchor.frame <= frame);
        index.checked_sub(1).map(|at| self.anchors[at])
    }

    /// ⛔ **The song's tick at `frame`, when the song was playing there.**
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn tick_at(&self, frame: u64) -> Option<f64> {
        let anchor = self.anchor_at(frame)?;
        anchor
            .playing
            .then(|| anchor.tick + (frame - anchor.frame) as f64 * anchor.per_sample)
    }

    /// ⛔ **The tap's clock at `frame`** (ns), for a saved file's timestamp.
    #[must_use]
    pub fn nanos_at(&self, frame: u64) -> u64 {
        match self.anchor_at(frame) {
            Some(anchor) => {
                anchor.nanos
                    + u64::try_from(
                        u128::from(frame - anchor.frame) * 1_000_000_000
                            / u128::from(self.rate.max(1)),
                    )
                    .unwrap_or(0)
            }
            None => 0,
        }
    }

    /// A bucket's summary, when it lies wholly inside what is held.
    fn bucket(&self, index: u64) -> Option<Bucket> {
        let first = index * BUCKET as u64;
        (first >= self.oldest() && first < self.written)
            .then(|| self.buckets[(index % self.buckets.len() as u64) as usize])
    }

    /// ⛔ **The waveform of frames `from..to` in `columns`**: each column's
    /// lowest and highest sample, from the summary — never the samples.
    #[must_use]
    pub fn wave(&self, from: u64, to: u64, columns: usize) -> Vec<[f32; 2]> {
        let from = from.max(self.oldest());
        let to = to.min(self.written);
        if columns == 0 || to <= from {
            return vec![[0.0, 0.0]; columns];
        }
        let span = to - from;
        (0..columns as u64)
            .map(|column| {
                let start = from + span * column / columns as u64;
                let end = (from + span * (column + 1) / columns as u64).max(start + 1);
                let first = start / BUCKET as u64;
                let last = (end - 1) / BUCKET as u64;
                let mut low = 0.0_f32;
                let mut high = 0.0_f32;
                for index in first..=last {
                    if let Some(bucket) = self.bucket(index) {
                        low = low.min(bucket.min);
                        high = high.max(bucket.max);
                    }
                }
                [low, high]
            })
            .collect()
    }

    /// ⛔ **The mean power of frames `from..to`, in dBFS**, from the summary.
    #[must_use]
    pub fn level_db(&self, from: u64, to: u64) -> f32 {
        let from = from.max(self.oldest());
        let to = to.min(self.written);
        if to <= from || self.channels == 0 {
            return f32::NEG_INFINITY;
        }
        let mut energy = 0.0_f64;
        let mut frames = 0_u64;
        for index in from / BUCKET as u64..=(to - 1) / BUCKET as u64 {
            if let Some(bucket) = self.bucket(index) {
                let first = index * BUCKET as u64;
                frames += (first + BUCKET as u64).min(self.written) - first;
                energy += f64::from(bucket.energy);
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let power = if frames == 0 {
            0.0
        } else {
            energy / frames as f64
        };
        power_db(power)
    }

    /// ⛔⛔ **THE NOISE FLOOR, AUTOMATICALLY** — the quietest tenth of the last
    /// minute's buckets, in dBFS: what the room sounds like between phrases.
    /// `None` before a second is held. ⚠ Never below [`LOWEST_FLOOR_DB`].
    #[must_use]
    pub fn floor_db(&self) -> Option<f32> {
        if self.channels == 0 {
            return None;
        }
        let minute = u64::from(self.rate) * 60;
        let from = self.written.saturating_sub(minute).max(self.oldest());
        let mut levels: Vec<f32> = (from / BUCKET as u64 + 1..self.written / BUCKET as u64)
            .filter_map(|index| self.bucket(index))
            .map(|bucket| {
                #[allow(clippy::cast_precision_loss)]
                let power = f64::from(bucket.energy) / BUCKET as f64;
                power_db(power).max(LOWEST_FLOOR_DB)
            })
            .collect();
        if levels.len() < self.rate as usize / BUCKET {
            return None;
        }
        let tenth = levels.len() / 10;
        let (_, floor, _) = levels.select_nth_unstable_by(tenth, f32::total_cmp);
        Some(*floor)
    }

    /// ⛔ **The panic wipe**: every sample zeroed, the summary, the song's
    /// anchors and the MIDI let go — nothing of what was heard is left in this
    /// memory (FR-025: *"wipe zeroes the ring"*).
    pub fn wipe(&mut self) {
        self.data.fill(0);
        self.buckets.fill(Bucket::default());
        self.anchors.clear();
        self.midi.clear();
        self.written = 0;
        self.next_at = None;
        self.clock = None;
        self.zeros = 0;
        self.lost_midi = 0;
    }

    /// Whether every byte of the samples is zero — the wipe's test.
    #[must_use]
    pub fn is_zeroed(&self) -> bool {
        self.data.iter().all(|byte| *byte == 0)
    }
}

/// ⛔ **The frames a save copies under one hold of the store's lock**: a
/// second at 48 kHz, a fraction of a millisecond to decode.
pub const COPY_CHUNK: u64 = 48_000;

/// ⛔⛔ **A SAVE'S COPY, WHILE CAPTURE GOES ON** — frames `from..to` of the
/// store behind `store`, decoded, a [`COPY_CHUNK`] at a time with the lock
/// given back between chunks, oldest first.
///
/// ▶ The worker drains the tap into the store under the same lock. A copy of
/// an hour held under one hold kept the worker out for as long as the copy
/// took, and the tap's ring — seconds deep — would have filled behind it: a
/// save that cost the take a gap. ⚠ Oldest first, because the oldest frames
/// are the ones the capture overwrites next, and the copy runs many times
/// faster than the capture can catch it up; if it ever did, the answer is
/// [`StoreError::Overwritten`], never a file with a hole in it.
///
/// # Errors
/// [`StoreError::Overwritten`] (the range left the buffer, or the lock was
/// poisoned) or [`StoreError::OutOfMemory`] (the copy's own memory).
pub fn copy_out(
    store: &std::sync::Mutex<Store>,
    from: u64,
    to: u64,
) -> Result<Vec<f32>, StoreError> {
    let held = store.lock().map_err(|_| StoreError::Overwritten)?;
    copy_out_holding(store, held, from, to)
}

/// ⛔⛔ **[`copy_out`], ITS FIRST CHUNK COPIED UNDER `held`** — the hold of `store` the range
/// was decided under — R6-1 (488.2).
///
/// ▶ A save of everything held decides `from` as the oldest frame. Let go between the deciding
/// and the copying, the worker's next drain moved the oldest frame past `from` — on a full
/// buffer, every drain does — and the save of everything held, one press's default, was
/// refused as already overwritten. ⚠ Under one hold, the range's start cannot leave before the
/// copy has it; every chunk after starts a second ahead of the oldest frame.
///
/// # Errors
/// As [`copy_out`].
pub fn copy_out_holding(
    store: &std::sync::Mutex<Store>,
    held: std::sync::MutexGuard<'_, Store>,
    from: u64,
    to: u64,
) -> Result<Vec<f32>, StoreError> {
    let lanes = held.channels();
    let samples = (to.saturating_sub(from)).saturating_mul(u64::from(lanes));
    let mut out = Vec::new();
    out.try_reserve_exact(usize::try_from(samples).unwrap_or(usize::MAX))
        .map_err(|_| StoreError::OutOfMemory {
            bytes: samples.saturating_mul(4),
        })?;
    let first = from.saturating_add(COPY_CHUNK).min(to);
    if first > from {
        held.copy(from, first, &mut out)?;
    }
    drop(held);
    let mut at = first.max(from);
    while at < to {
        let end = (at + COPY_CHUNK).min(to);
        store
            .lock()
            .map_err(|_| StoreError::Overwritten)?
            .copy(at, end, &mut out)?;
        at = end;
    }
    Ok(out)
}

// ─────────────────────────────────────────────────────────────────────────────
// Silence skipped
// ─────────────────────────────────────────────────────────────────────────────

/// The gate's window (s): 10 ms.
const GATE_WINDOW_SECONDS: f64 = 0.010;
/// The gate's hysteresis (dB): open at the threshold, closed this far below.
const GATE_HYSTERESIS_DB: f32 = 3.0;
/// The fade either side of a join (s): 5 ms, so a cut is never a click.
const JOIN_FADE_SECONDS: f64 = 0.005;

/// ⛔⛔ **SILENCE SKIPPED** — the plan's FR-014: every quiet stretch longer than
/// `max_gap` seconds shortened to `max_gap`, half of it either side of the cut
/// (the sound's pre- and post-roll), and each join faded out and in over 5 ms
/// so it never clicks. The quiet before the first sound and after the last is
/// kept to half the gap. A 10 ms window is quiet when its mean power is under
/// `threshold_db`, with 3 dB of hysteresis.
#[must_use]
pub fn skip_silence(
    samples: &[f32],
    channels: usize,
    rate: u32,
    threshold_db: f32,
    max_gap: f64,
) -> Vec<f32> {
    let lanes = channels.max(1);
    let frames = samples.len() / lanes;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let window = ((f64::from(rate) * GATE_WINDOW_SECONDS) as usize).max(1);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let keep = ((f64::from(rate) * max_gap.max(0.0)) as usize).max(window);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fade = ((f64::from(rate) * JOIN_FADE_SECONDS) as usize).max(1);
    // ── Which windows are sound. ──
    let mut loud = Vec::with_capacity(frames / window + 1);
    let mut open = false;
    for start in (0..frames).step_by(window) {
        let end = (start + window).min(frames);
        let chunk = &samples[start * lanes..end * lanes];
        #[allow(clippy::cast_precision_loss)]
        let power = chunk
            .iter()
            .map(|sample| f64::from(*sample) * f64::from(*sample))
            .sum::<f64>()
            / chunk.len().max(1) as f64;
        let level = power_db(power);
        open = if open {
            level >= threshold_db - GATE_HYSTERESIS_DB
        } else {
            level >= threshold_db
        };
        loud.push(open);
    }
    if !loud.iter().any(|sound| *sound) {
        return Vec::new();
    }
    // ── The kept ranges, in frames. ──
    let mut kept: Vec<std::ops::Range<usize>> = Vec::new();
    let mut at = 0;
    while at < loud.len() {
        let quiet = !loud[at];
        let mut end = at + 1;
        while end < loud.len() && loud[end] == loud[at] {
            end += 1;
        }
        let (from, to) = (at * window, (end * window).min(frames));
        if !quiet {
            kept.push(from..to);
        } else if from == 0 {
            kept.push(to.saturating_sub(keep / 2)..to);
        } else if to == frames {
            kept.push(from..(from + keep / 2).min(to));
        } else if to - from <= keep {
            kept.push(from..to);
        } else {
            kept.push(from..from + keep / 2);
            kept.push(to - (keep - keep / 2)..to);
        }
        at = end;
    }
    // ── Joined, each cut faded. ──
    let mut out = Vec::with_capacity(kept.iter().map(|range| range.len()).sum::<usize>() * lanes);
    let mut last_end = None;
    for range in kept {
        let cut = last_end.is_some_and(|end| end != range.start);
        if cut {
            // ⚠ The tail of what came before goes to silence…
            let length = out.len() / lanes;
            fade_from_cut(&mut out, lanes, fade.min(length), |n| length - 1 - n);
        }
        let start = out.len() / lanes;
        out.extend_from_slice(&samples[range.start * lanes..range.end * lanes]);
        if cut {
            // …and what follows comes up from it.
            fade_from_cut(&mut out, lanes, fade.min(range.len()), |n| start + n);
        }
        last_end = Some(range.end);
    }
    out
}

/// One side of a join faded: the `n`-th of `fading` frames away from the cut
/// (`frame(n)`) at `n / fading` — silence on the cut itself.
fn fade_from_cut(out: &mut [f32], lanes: usize, fading: usize, frame: impl Fn(usize) -> usize) {
    for n in 0..fading {
        #[allow(clippy::cast_precision_loss)]
        let gain = n as f32 / fading as f32;
        let at = frame(n) * lanes;
        for sample in &mut out[at..at + lanes] {
            *sample *= gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_minutes_of_a_stereo_pair_at_48k_takes_what_the_plan_says() {
        assert_eq!(bytes_for(600, 48_000, 2, Format::F32), 230_400_000);
        assert_eq!(bytes_for(600, 48_000, 2, Format::I24), 172_800_000);
        assert_eq!(bytes_for(600, 48_000, 2, Format::I16), 115_200_000);
    }

    #[test]
    fn each_format_keeps_a_sample_to_its_quantisation() {
        for (format, step) in [
            (Format::F32, 0.0),
            (Format::I24, 1.0 / I24_FULL),
            (Format::I16, 1.0 / I16_FULL),
        ] {
            let mut bytes = [0_u8; 4];
            for sample in [0.0_f32, 0.5, -0.5, 0.999, -1.0, 0.123_456_7] {
                let held = &mut bytes[..format.bytes()];
                format.encode(sample, held);
                let back = format.decode(held);
                assert!(
                    (back - sample).abs() <= step,
                    "{format:?}: {sample} came back {back}"
                );
            }
            // ⚠ An over is kept at the rail, never wrapped.
            let held = &mut bytes[..format.bytes()];
            format.encode(1.5, held);
            if format != Format::F32 {
                assert!((format.decode(held) - 1.0).abs() <= step);
            }
        }
    }

    fn span(at: u64, taken: u32) -> Span {
        Span {
            generation: 1,
            at,
            taken,
            nanos: at * 1_000_000_000 / 48_000,
            tick: 0.0,
            per_sample: 0.0,
            playing: false,
        }
    }

    #[test]
    fn after_twice_its_length_the_oldest_frame_is_exactly_a_length_ago() {
        let mut store = Store::new(30, 8_000, 1, Format::F32).unwrap();
        let capacity = store.capacity() as u64;
        let mut at = 0_u64;
        while at < capacity * 2 + 123 {
            #[allow(clippy::cast_precision_loss)]
            let samples: Vec<f32> = (at..at + 100).map(|n| (n % 1000) as f32 / 1000.0).collect();
            store.take(&span(at, 100), &samples);
            at += 100;
        }
        assert_eq!(store.written(), at);
        assert_eq!(store.oldest(), at - capacity);
        let mut out = Vec::new();
        store
            .copy(store.oldest(), store.written(), &mut out)
            .unwrap();
        #[allow(clippy::cast_precision_loss)]
        for (index, sample) in out.iter().enumerate() {
            let n = store.oldest() + index as u64;
            assert!((sample - (n % 1000) as f32 / 1000.0).abs() < 1e-6);
        }
        assert_eq!(
            store.copy(store.oldest() - 1, store.written(), &mut out),
            Err(StoreError::Overwritten)
        );
    }

    #[test]
    fn the_wipe_zeroes_every_sample_and_lets_the_midi_go() {
        let mut store = Store::new(30, 8_000, 2, Format::I16).unwrap();
        store.take(&span(0, 4), &[0.5; 8]);
        store.note_midi(&MidiEvent {
            generation: 1,
            nanos: 0,
            bytes: [0x90, 60, 100],
            len: 3,
        });
        assert!(!store.is_zeroed());
        assert_eq!(store.midi_held(), 1);
        store.wipe();
        assert!(store.is_zeroed());
        assert_eq!(store.held(), 0);
        assert_eq!(store.midi_held(), 0);
    }

    #[test]
    fn a_song_anchor_holds_until_the_song_jumps_or_stops() {
        let mut store = Store::new(30, 48_000, 1, Format::F32).unwrap();
        let playing = |at: u64, tick: f64| Span {
            playing: true,
            tick,
            per_sample: 0.02,
            ..span(at, 480)
        };
        store.take(&playing(0, 0.0), &[0.0; 480]);
        store.take(&playing(480, 9.6), &[0.0; 480]);
        // ⚠ A loop's wrap: the song is back at 0.
        store.take(&playing(960, 0.0), &[0.0; 480]);
        // And it stops.
        store.take(&span(1_440, 480), &[0.0; 480]);
        assert!((store.tick_at(500).unwrap() - 10.0).abs() < 1e-9);
        assert!((store.tick_at(1_000).unwrap() - 0.8).abs() < 1e-9);
        assert_eq!(store.tick_at(1_500), None);
    }

    #[test]
    fn three_bursts_with_twenty_second_gaps_keep_the_bursts_and_short_gaps() {
        let rate = 1_000;
        let burst = |seconds: usize| vec![0.5_f32; seconds * rate];
        // ⚠ The room under the gate (−46 dBFS), so a join that did not fade
        // would step.
        let gap = |seconds: usize| -> Vec<f32> {
            (0..seconds * rate)
                .map(|n| if n % 2 == 0 { 0.005 } else { -0.005 })
                .collect()
        };
        let input: Vec<f32> = [burst(1), gap(20), burst(1), gap(20), burst(1)].concat();
        #[allow(clippy::cast_possible_truncation)]
        let out = skip_silence(&input, 1, rate as u32, -40.0, 1.5);
        assert_eq!(
            out.len(),
            3 * rate + 2 * 1_500,
            "the bursts plus 1.5 s gaps"
        );
        // ⛔ Click-free: each join reaches silence on both sides of the cut.
        for cut in [rate + 750, 2 * rate + 1_500 + 750] {
            assert!(
                out[cut - 1].abs() < 1e-6,
                "the sound before the cut at {cut} fades out"
            );
            assert!(out[cut].abs() < 1e-6, "and after it fades in");
        }
        assert_eq!(
            &out[..rate],
            &input[..rate],
            "the burst itself is untouched"
        );
    }

    #[test]
    fn sound_with_no_silence_comes_back_whole() {
        let input = vec![0.25_f32; 4_000];
        assert_eq!(skip_silence(&input, 2, 1_000, -40.0, 1.5), input);
        assert!(skip_silence(&[0.0; 4_000], 2, 1_000, -40.0, 1.5).is_empty());
    }

    /// ⛔⛔ **R6-8 (488.2): THE STILL TAIL AFTER A PAUSE MARKER IS HELD STANDING.** ▶ The tap
    /// tagged every span of a block with the state the block began in, so the frames after a
    /// Pause marker (TASK-437S) — the transport stopped on it, the rest of the block standing
    /// there — were kept as the song still moving past the marker: a take from them landed past
    /// it, on a tick the song never reached.
    #[test]
    fn the_tail_after_a_pause_marker_is_held_standing() {
        use crate::transport::{MarkAction, MarkerMap, Timing};
        let mut transport = Transport::new(48_000);
        let mut timing = Timing {
            markers: MarkerMap::new(&[(960, MarkAction::Pause)], 0),
            ..Timing::default()
        };
        transport.swap_timing(&mut timing);
        transport.play();
        let tap = RetroTap::new();
        tap.open(0, 1, Mode::Always);
        let input = [0.25_f32; 512];
        let mut paused = None;
        for _ in 0..64 {
            let (state, before) = (transport.state(), tap.position());
            let timeline = transport.advance(512);
            tap.block(&input, 1, 512, &timeline, state, &transport);
            if let Some(frame) = timeline.paused_at {
                paused = Some(before + frame as u64);
                break;
            }
        }
        let Some(paused) = paused else {
            panic!("the playhead went straight past the Pause marker");
        };
        let mut spans = Vec::new();
        while let Some(span) = tap.next_span() {
            spans.push(span);
        }
        let (moving, still): (Vec<Span>, Vec<Span>) =
            spans.into_iter().partition(|span| span.at < paused);
        assert!(moving.last().is_some_and(|span| span.playing));
        assert!(
            !still.is_empty(),
            "the Pause marker fell on the block's end"
        );
        for span in &still {
            assert!(
                !span.playing && span.per_sample == 0.0,
                "⛔ the tail after the Pause marker was held as the song moving: {span:?}"
            );
            assert!((span.tick - 960.0).abs() < 1e-9, "{span:?}");
        }
    }

    /// Whether `ring`'s every word, as `Debug` prints them, includes `word` — the slots a
    /// ring's own reads never reach once it is cleared.
    fn holds(ring: &impl std::fmt::Debug, word: u64) -> bool {
        let word = word.to_string();
        format!("{ring:?}")
            .split(|c: char| !c.is_ascii_digit())
            .any(|token| token == word)
    }

    /// ⛔⛔ **R6-10 (488.2): THE WIPE LEAVES NOTHING IN THE HAND-OVER RINGS** (FR-025: *"wipe
    /// zeroes the ring"*). ▶ The wipe zeroed the store and let the tap's rings go by their
    /// cursors alone: the last seconds of the input (2¹⁸ samples, 2.7 s of a pair at 48 kHz) and
    /// the last notes played stayed in their slots, in memory, after *Wipe everything*.
    #[test]
    fn a_wipe_leaves_nothing_in_the_hand_over_rings() {
        let tap = RetroTap::new();
        tap.open(0, 1, Mode::Always);
        let mut transport = Transport::new(48_000);
        let heard = 0.123_f32;
        let state = transport.state();
        let timeline = transport.advance(64);
        tap.block(&[heard; 64], 1, 64, &timeline, state, &transport);
        assert!(tap.midi(&[0x90, 61, 99]));
        let note = u64::from(tap.generation()) << 32 | 3 << 24 | 99 << 16 | 61 << 8 | 0x90;
        assert!(
            holds(&tap.samples, u64::from(heard.to_bits())),
            "the fixture heard nothing"
        );
        assert!(holds(&tap.midi, note), "the fixture played nothing");
        assert!(tap.wipe(), "nothing was in a producer's call");
        assert!(
            !holds(&tap.samples, u64::from(heard.to_bits())),
            "⛔ the input outlived the wipe in the tap's sample ring"
        );
        assert!(
            !holds(&tap.midi, note),
            "⛔ a note played outlived the wipe in the tap's MIDI ring"
        );
        // ⚠ And the tap works on: opened again, it takes the next block whole.
        tap.open(0, 1, Mode::Always);
        let state = transport.state();
        let timeline = transport.advance(64);
        tap.block(&[0.25; 64], 1, 64, &timeline, state, &transport);
        let span = tap.next_span().expect("the next block was taken");
        let mut out = [0.0_f32; 64];
        assert_eq!(tap.read(&mut out), 64);
        assert_eq!((span.taken, out), (64, [0.25; 64]));
    }

    /// ⛔ **R6-10: a wipe while the callback runs leaves nothing either** — a block already past
    /// its `open` check when the tap closed is waited out, never zeroed under
    /// ([`RetroTap::wipe`]'s handshake) — and the tap works on after each.
    #[test]
    fn a_wipe_while_the_callback_runs_leaves_nothing_and_the_tap_works_on() {
        use std::sync::Arc;
        let tap = Arc::new(RetroTap::new());
        let running = Arc::new(AtomicBool::new(true));
        let heard = 0.375_f32;
        let callback = {
            let (tap, running) = (Arc::clone(&tap), Arc::clone(&running));
            std::thread::spawn(move || {
                let mut transport = Transport::new(48_000);
                let input = [heard; 128];
                while running.load(Ordering::Acquire) {
                    let state = transport.state();
                    let timeline = transport.advance(128);
                    tap.block(&input, 1, 128, &timeline, state, &transport);
                }
            })
        };
        for _ in 0..20 {
            let generation = tap.open(0, 1, Mode::Always);
            // ⚠ Until a block of this open is in.
            while tap
                .next_span()
                .is_none_or(|span| span.generation != generation)
            {
                std::thread::yield_now();
            }
            assert!(tap.wipe(), "the callback stayed inside a block");
            assert!(
                !holds(&tap.samples, u64::from(heard.to_bits())),
                "⛔ a block in flight outlived the wipe"
            );
        }
        running.store(false, Ordering::Release);
        callback.join().unwrap();
    }

    #[test]
    fn the_floor_is_the_quiet_between_phrases() {
        let mut store = Store::new(30, 8_000, 1, Format::F32).unwrap();
        // ⚠ A room at about -60 dBFS (a square wave of 0.001), with a loud
        // phrase every so often.
        let mut at = 0;
        for block in 0..400_u64 {
            let level = if block % 8 == 0 { 0.5 } else { 0.001 };
            let samples: Vec<f32> = (0..200)
                .map(|n| if n % 2 == 0 { level } else { -level })
                .collect();
            store.take(&span(at, 200), &samples);
            at += 200;
        }
        let floor = store.floor_db().unwrap();
        assert!((floor - -60.0).abs() < 1.0, "the floor was {floor}");
    }
}
