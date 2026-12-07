//! ⛔⛔ **WHAT A SHOWN DEVICE FACE DRAWS, COPIED OFF THE AUDIO THREAD** —
//! TASK-414 (FR-122).
//!
//! ▶ Until now every face drew a device built in `wavelyne_app::panel`, asked
//! once and thrown away: its curve and its transfer were right, but its gain
//! reduction and its correlation were the RESTING values of a device that had
//! processed nothing — the ducker's needle at 0 dB, the doubler's correlation
//! at 0, whatever played. `panel.rs` said so: *"a live trace needs a tap on the
//! engine's own instance of the device pushing into a lock-free ring, which is
//! real work and is not done."* This is that tap.
//!
//! # ⛔ What the audio thread does here, and only for a face on screen
//!
//! A device whose card is not shown — folded, closed, in a window that stopped
//! asking — costs **one atomic load** a block: [`Shown::face`] compares the
//! bank's generation with the one it last saw and finds nothing to do. A shown
//! one is copied, around its own `process`, into a [`FaceSlot`]: the mid of
//! what went in, the mid and side of what came out, and one entry a block (the
//! two peaks, the gain it took off, the block's length), with the correlation it
//! measured and the bar it played in. ⛔ **Relaxed stores into rings built when
//! the bank was** ([`FaceBank::new`]) — no allocation, no lock, no free, no
//! `unsafe`; `tests/audio_thread.rs` holds it to zero with every card shown.
//!
//! ⚠ **Nothing is analysed here.** The spectrum, the vectorscope and the
//! correlation a device does not report are worked out by the poll
//! ([`crate::faceview`]), off the audio thread, for the faces a window shows.
//!
//! # ⛔ Live only
//!
//! The bank reaches a plan through the live stream's [`crate::taps::Taps`]
//! (`Taps::with_faces`); every bounce, freeze, export and test renders with
//! `Taps::none()`, which carries none — so an export of the same project, whose
//! devices have the same ids, can never draw into a card on screen.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::OnceLock;

use wavelyne_dsp::device::{Context, CHANNELS, READINGS};
use wavelyne_dsp::ring::SampleRing;

use crate::rack::DeviceKey;

/// ⛔ **How many faces can be drawn live at once**, across every window.
///
/// ⚠ A memory decision: a slot is four signal rings of [`SIGNAL_SLOTS`] (the
/// key's the fourth, TASK-635) and four history rings of [`HISTORY_SLOTS`],
/// about 288 KiB, so the bank is about 4.5 MiB, allocated once. A rack opens one panel at a time; sixteen is a panel
/// in every window with room to spare, and a face past them is reported as not
/// shown (`faceview`'s `FULL`) rather than drawn from nothing.
pub const MAX_SHOWN: usize = 16;

/// ⛔ **Samples each signal ring keeps**: 341 ms at 48 kHz, 85 ms at 192 kHz —
/// a 4,096-point spectrum with a frame's poll of slack at every rate the
/// product opens.
pub const SIGNAL_SLOTS: usize = 16_384;

/// ⛔ **Blocks each history ring keeps**: 2,048 — 5.5 s at 128 frames and
/// 48 kHz, more at a longer block. The page keeps its own trace; this only has
/// to outlast the gap between two polls of a window that was hidden.
pub const HISTORY_SLOTS: usize = 2_048;

/// ⚠ The kind word of a slot that watches nothing.
const KIND_NONE: u32 = 0;
/// A device on a chain — [`DeviceKey::Device`].
const KIND_DEVICE: u32 = 1;
/// A strip's own section — [`DeviceKey::Strip`].
const KIND_STRIP: u32 = 2;

/// ⛔ A key as the three words a slot keeps — kind, then sixteen bytes.
fn words(key: DeviceKey) -> (u32, u64, u64) {
    match key {
        DeviceKey::Device(bytes) => {
            let mut hi = [0_u8; 8];
            let mut lo = [0_u8; 8];
            hi.copy_from_slice(&bytes[..8]);
            lo.copy_from_slice(&bytes[8..]);
            (KIND_DEVICE, u64::from_be_bytes(hi), u64::from_be_bytes(lo))
        }
        DeviceKey::Strip(channel) => (KIND_STRIP, 0, u64::from(channel.0)),
    }
}

/// The key three words name, or `None` for an empty slot.
fn key_of(kind: u32, hi: u64, lo: u64) -> Option<DeviceKey> {
    match kind {
        KIND_DEVICE => {
            let mut bytes = [0_u8; 16];
            bytes[..8].copy_from_slice(&hi.to_be_bytes());
            bytes[8..].copy_from_slice(&lo.to_be_bytes());
            Some(DeviceKey::Device(bytes))
        }
        KIND_STRIP => u32::try_from(lo)
            .ok()
            .map(|channel| DeviceKey::Strip(crate::mixer::ChannelId(channel))),
        _ => None,
    }
}

/// ⚠ **A planar block as its two lanes**, each `frames` long, and the loudest
/// sample in either, linear. `samples` is `CHANNELS · frames`, the left lane
/// first. The audio thread: slices and a fold, nothing else.
fn lanes_and_peak(samples: &[f64]) -> (&[f64], &[f64], f64) {
    let frames = samples.len() / CHANNELS;
    let (left, right) = samples.split_at(frames);
    let right = &right[..frames.min(right.len())];
    let peak = left
        .iter()
        .zip(right)
        .fold(0.0_f64, |peak, (l, r)| peak.max(l.abs()).max(r.abs()));
    (left, right, peak)
}

/// Each frame's mid, `(L + R) / 2`, as the rings keep it.
#[allow(clippy::cast_possible_truncation)]
fn mid<'a>(left: &'a [f64], right: &'a [f64]) -> impl Iterator<Item = f32> + 'a {
    left.iter().zip(right).map(|(l, r)| ((l + r) * 0.5) as f32)
}

/// ⛔ **One block of a shown device**, as the poll reads it back.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Entry {
    /// How many frames the block was.
    pub frames: f32,
    /// The loudest sample that went in, either side, linear.
    pub level_in: f32,
    /// The loudest sample that came out, linear.
    pub level_out: f32,
    /// ⛔ **The gain the device took off**, in dB (an amount, ≥ 0), as the
    /// device reported it (`StockDevice::reduction_db`) — or NaN for a device
    /// that reports none, whose reduction the poll reads from the two levels.
    pub reduction_db: f32,
}

/// What [`FaceSlot::history`] found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct History {
    /// Pass this back as `since` next time.
    pub cursor: u64,
    /// How many entries of `out` were filled, oldest first.
    pub filled: usize,
    /// ⛔ Blocks overwritten before anybody read them — a window that was
    /// hidden for longer than the ring holds. Said, never drawn as silence.
    pub lost: u64,
}

/// ⛔⛔ **One shown face's rings.** The audio thread writes; the poll reads.
pub struct FaceSlot {
    /// What it watches: [`KIND_NONE`], or a kind and the key's two words.
    /// ⚠ The kind is written LAST (`Release`) and read first (`Acquire`), so a
    /// reader that sees a kind sees the words that go with it.
    kind: AtomicU32,
    hi: AtomicU64,
    lo: AtomicU64,
    /// ⚠ When it was last let go, on the bank's clock — the slot let go
    /// longest ago is the one given out next, so a device that has not yet seen
    /// the new generation never writes into a face just given to another.
    freed: AtomicU64,
    /// Where its signal and its history began for the device it watches now,
    /// so a face never draws the last occupant's sound.
    signal_from: AtomicU64,
    history_from: AtomicU64,
    /// The mid of what went in.
    input: SampleRing,
    /// The mid of what came out.
    output: SampleRing,
    /// The side of what came out. ⚠ Written before `output`, so a reader that
    /// can see a mid sample can see its side.
    side: SampleRing,
    /// ⛔ TASK-635: **the mid of the side-chain key a keyed device heard** — only
    /// on a keyed block, so it is read on its own count ([`Self::key_signal`]),
    /// never aligned with the three above.
    key: SampleRing,
    /// Where the key began for the device it watches now.
    key_from: AtomicU64,
    /// ⚠ The output's count when the key was last pushed: a key that stopped
    /// arriving is not drawn as though it still were.
    key_at: AtomicU64,
    /// One entry a block, a ring a field. ⚠ Pushed in this order with
    /// `level_out` last, so its count is the end every other ring has reached.
    frames: SampleRing,
    level_in: SampleRing,
    reduction: SampleRing,
    level_out: SampleRing,
    /// The correlation the device last measured, `f32` bits; NaN for none.
    correlation: AtomicU32,
    /// ⛔ The device's own readings (`StockDevice::readings`), `f32` bits, and whether it has
    /// any — the count written LAST, so a reader that sees it sees the values.
    readings: [AtomicU32; READINGS],
    readings_held: AtomicBool,
    /// ⛔ TASK-635: the device's per-band readings (`StockDevice::band_readings`: a
    /// multiband device's reduction band by band), `f32` bits, the flag last.
    band_readings: [AtomicU32; READINGS],
    band_readings_held: AtomicBool,
    /// The block's rate, `f32` bits.
    sample_rate: AtomicU32,
    /// The block's tempo, `f32` bits.
    tempo: AtomicU32,
    /// The block's time signature, numerator high, denominator low.
    meter: AtomicU32,
}

impl fmt::Debug for FaceSlot {
    /// ⚠ What it watches and how far it has got — never the rings.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FaceSlot")
            .field("key", &self.key())
            .field("blocks", &self.level_out.written())
            .finish_non_exhaustive()
    }
}

impl FaceSlot {
    fn new() -> Self {
        Self {
            kind: AtomicU32::new(KIND_NONE),
            hi: AtomicU64::new(0),
            lo: AtomicU64::new(0),
            freed: AtomicU64::new(0),
            signal_from: AtomicU64::new(0),
            history_from: AtomicU64::new(0),
            input: SampleRing::new(SIGNAL_SLOTS),
            output: SampleRing::new(SIGNAL_SLOTS),
            side: SampleRing::new(SIGNAL_SLOTS),
            key: SampleRing::new(SIGNAL_SLOTS),
            key_from: AtomicU64::new(0),
            key_at: AtomicU64::new(0),
            frames: SampleRing::new(HISTORY_SLOTS),
            level_in: SampleRing::new(HISTORY_SLOTS),
            reduction: SampleRing::new(HISTORY_SLOTS),
            level_out: SampleRing::new(HISTORY_SLOTS),
            correlation: AtomicU32::new(f32::NAN.to_bits()),
            readings: std::array::from_fn(|_| AtomicU32::new(0)),
            readings_held: AtomicBool::new(false),
            band_readings: std::array::from_fn(|_| AtomicU32::new(0)),
            band_readings_held: AtomicBool::new(false),
            sample_rate: AtomicU32::new(0),
            tempo: AtomicU32::new(0),
            meter: AtomicU32::new(0),
        }
    }

    /// Whether it watches exactly this.
    fn watches(&self, kind: u32, hi: u64, lo: u64) -> bool {
        self.kind.load(Ordering::Acquire) == kind
            && self.hi.load(Ordering::Relaxed) == hi
            && self.lo.load(Ordering::Relaxed) == lo
    }

    /// ⚠ What it watches, or `None` for a slot that is free.
    #[must_use]
    pub fn key(&self) -> Option<DeviceKey> {
        let kind = self.kind.load(Ordering::Acquire);
        key_of(
            kind,
            self.hi.load(Ordering::Relaxed),
            self.lo.load(Ordering::Relaxed),
        )
    }

    // ── The audio thread ────────────────────────────────────────────────────

    /// ⛔ **What is about to go in.** The audio thread, before the device's
    /// `process`: the block's mid into the input ring. Answers the loudest
    /// sample either side, linear. ⚠ `samples` is planar, `CHANNELS · frames`.
    pub(crate) fn take_in(&self, samples: &[f64]) -> f32 {
        let (left, right, peak) = lanes_and_peak(samples);
        self.input.push_iter(mid(left, right));
        #[allow(clippy::cast_possible_truncation)]
        let peak = peak as f32;
        peak
    }

    /// ⛔ **What came out, and what the device measured doing it.** The audio
    /// thread, after `process`: the side and the mid of the block, then its
    /// entry, then the readings — relaxed stores, nothing else.
    pub(crate) fn take_out(
        &self,
        samples: &[f64],
        level_in: f32,
        reduction_db: Option<f64>,
        correlation: Option<f64>,
        context: &Context<'_>,
    ) {
        let (left, right, peak) = lanes_and_peak(samples);
        let frames = left.len();
        // ⚠ Side first — see the field's note.
        #[allow(clippy::cast_possible_truncation)]
        self.side
            .push_iter(left.iter().zip(right).map(|(l, r)| ((l - r) * 0.5) as f32));
        self.output.push_iter(mid(left, right));
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        {
            self.correlation.store(
                correlation.map_or(f32::NAN, |value| value as f32).to_bits(),
                Ordering::Relaxed,
            );
            self.sample_rate
                .store((context.sample_rate as f32).to_bits(), Ordering::Relaxed);
            self.tempo
                .store((context.tempo_bpm as f32).to_bits(), Ordering::Relaxed);
            self.meter.store(
                (u32::from(context.time_sig.0) << 16) | u32::from(context.time_sig.1),
                Ordering::Relaxed,
            );
            // ⚠ The entry, `level_out` last — see the field's note.
            self.frames.push_one(frames as f32);
            self.level_in.push_one(level_in);
            self.reduction
                .push_one(reduction_db.map_or(f32::NAN, |db| db.abs() as f32));
            self.level_out.push_one(peak as f32);
        }
    }

    // ── The poll ────────────────────────────────────────────────────────────

    /// ⛔ **The newest stretch of its signal**, aligned: `output[i]`,
    /// `side[i]` and `input[i]` are the same moment. Answers how many of each
    /// were filled — fewer than asked while the face is new, and zero before
    /// its device has run a block. ⚠ The three slices should be one length;
    /// the shortest decides.
    pub fn signal(&self, output: &mut [f32], side: &mut [f32], input: &mut [f32]) -> usize {
        let wanted = output.len().min(side.len()).min(input.len());
        let end = self.output.written();
        let from = self.signal_from.load(Ordering::Acquire);
        #[allow(clippy::cast_possible_truncation)]
        let held = end.saturating_sub(from).min(SIGNAL_SLOTS as u64) as usize;
        let take = wanted.min(held);
        let start = end - take as u64;
        let mid = self.output.read_since(&mut output[..take], start);
        let sides = self.side.read_since(&mut side[..take], start);
        let went = self.input.read_since(&mut input[..take], start);
        let filled = mid.filled.min(sides.filled).min(went.filled);
        for buffer in [&mut *output, &mut *side, &mut *input] {
            buffer[filled..].fill(0.0);
        }
        filled
    }

    /// ⛔ **The device's own readings, after its block.** The audio thread: relaxed stores, the
    /// flag last.
    pub(crate) fn take_readings(&self, values: &[f32; READINGS]) {
        for (slot, value) in self.readings.iter().zip(values) {
            slot.store(value.to_bits(), Ordering::Relaxed);
        }
        self.readings_held.store(true, Ordering::Release);
    }

    /// The device's own readings from its last block, or `None` for a device that has none.
    #[must_use]
    pub fn readings(&self) -> Option<[f32; READINGS]> {
        self.readings_held.load(Ordering::Acquire).then(|| {
            std::array::from_fn(|at| f32::from_bits(self.readings[at].load(Ordering::Relaxed)))
        })
    }

    /// ⛔ TASK-635: **the key a keyed device heard this block** — its mid into the key
    /// ring. The audio thread, before the device's `process`: relaxed stores, nothing else.
    /// ⚠ `key` is planar, `CHANNELS · frames`, as the rack hands it.
    pub(crate) fn take_key(&self, key: &[f64]) {
        let (left, right, _) = lanes_and_peak(key);
        self.key.push_iter(mid(left, right));
        self.key_at.store(self.output.written(), Ordering::Relaxed);
    }

    /// ⛔ TASK-635: **the newest stretch of the key** into `out`, oldest first — how many
    /// were filled; zero for a device that heard no key in the last [`SIGNAL_SLOTS`] samples
    /// of its output (a key that stopped is not drawn as though it still played).
    pub fn key_signal(&self, out: &mut [f32]) -> usize {
        let end = self.key.written();
        let from = self.key_from.load(Ordering::Acquire);
        let quiet_for = self
            .output
            .written()
            .saturating_sub(self.key_at.load(Ordering::Relaxed));
        #[allow(clippy::cast_possible_truncation)]
        let held = end.saturating_sub(from).min(SIGNAL_SLOTS as u64) as usize;
        if held == 0 || quiet_for > SIGNAL_SLOTS as u64 {
            out.fill(0.0);
            return 0;
        }
        let take = out.len().min(held);
        let read = self.key.read_since(&mut out[..take], end - take as u64);
        out[read.filled..].fill(0.0);
        read.filled
    }

    /// ⛔ TASK-635: the device's per-band readings, after its block. The audio thread.
    pub(crate) fn take_band_readings(&self, values: &[f32; READINGS]) {
        for (slot, value) in self.band_readings.iter().zip(values) {
            slot.store(value.to_bits(), Ordering::Relaxed);
        }
        self.band_readings_held.store(true, Ordering::Release);
    }

    /// The device's per-band readings from its last block, or `None` (a device with no bands,
    /// or one whose bands are off).
    #[must_use]
    pub fn band_readings(&self) -> Option<[f32; READINGS]> {
        self.band_readings_held.load(Ordering::Acquire).then(|| {
            std::array::from_fn(|at| f32::from_bits(self.band_readings[at].load(Ordering::Relaxed)))
        })
    }

    /// ⛔ **The blocks since `since`**, oldest first, into `out` — the NEWEST
    /// that fit, so a window back from a long hide draws now rather than
    /// catching up through the past; what it skipped is counted as lost. Pass
    /// the answer's `cursor` back next time; `0` the first time.
    pub fn history(&self, since: u64, out: &mut [Entry]) -> History {
        const CHUNK: usize = 128;
        let end = self.level_out.written();
        // ⚠ A cursor past the end is another slot's — a face let go and shown
        // again elsewhere — and reads as a first read, never as "nothing new".
        let since = if since > end { 0 } else { since };
        let from_face = self.history_from.load(Ordering::Acquire);
        let oldest = end
            .saturating_sub(HISTORY_SLOTS as u64)
            .max(from_face)
            .max(end.saturating_sub(out.len() as u64));
        let from = since.max(oldest);
        let lost = from.saturating_sub(since.max(from_face));
        #[allow(clippy::cast_possible_truncation)]
        let available = end.saturating_sub(from) as usize;
        let wanted = out.len().min(available);
        let mut filled = 0;
        let (mut frames, mut level_in, mut reduction, mut level_out) = (
            [0.0_f32; CHUNK],
            [0.0_f32; CHUNK],
            [0.0_f32; CHUNK],
            [0.0_f32; CHUNK],
        );
        while filled < wanted {
            let take = (wanted - filled).min(CHUNK);
            let at = from + filled as u64;
            let reads = [
                self.frames.read_since(&mut frames[..take], at),
                self.level_in.read_since(&mut level_in[..take], at),
                self.reduction.read_since(&mut reduction[..take], at),
                self.level_out.read_since(&mut level_out[..take], at),
            ];
            // ⚠ A ring lapped while this read: what is left is lost, not torn.
            if reads.iter().any(|read| read.filled != take) {
                break;
            }
            for (index, entry) in out[filled..filled + take].iter_mut().enumerate() {
                *entry = Entry {
                    frames: frames[index],
                    level_in: level_in[index],
                    level_out: level_out[index],
                    reduction_db: reduction[index],
                };
            }
            filled += take;
        }
        History {
            cursor: from + filled as u64,
            filled,
            lost,
        }
    }

    /// The correlation the device last reported, or `None` for one that
    /// reports none (the poll measures it from the signal instead).
    #[must_use]
    pub fn correlation(&self) -> Option<f32> {
        let value = f32::from_bits(self.correlation.load(Ordering::Relaxed));
        value.is_finite().then_some(value)
    }

    /// The rate its last block ran at, or 0 before it has run one.
    #[must_use]
    pub fn sample_rate(&self) -> f32 {
        f32::from_bits(self.sample_rate.load(Ordering::Relaxed))
    }

    /// The tempo of its last block, in beats a minute.
    #[must_use]
    pub fn tempo(&self) -> f32 {
        f32::from_bits(self.tempo.load(Ordering::Relaxed))
    }

    /// The time signature of its last block.
    #[must_use]
    pub fn time_sig(&self) -> (u16, u16) {
        let packed = self.meter.load(Ordering::Relaxed);
        let [high_hi, high_lo, low_hi, low_lo] = packed.to_be_bytes();
        (
            u16::from_be_bytes([high_hi, high_lo]),
            u16::from_be_bytes([low_hi, low_lo]),
        )
    }
}

/// ⛔⛔ **THE BANK: every face that can be drawn live, built once.**
pub struct FaceBank {
    /// ⛔ **Moves (never to 0) whenever the faces shown change** — the one
    /// number a device reads a block. See [`Shown`].
    generation: AtomicU32,
    /// How many slots watch something. ⚠ Zero is the common case and the
    /// cheapest: a device that sees a new generation and zero here looks no
    /// further.
    in_use: AtomicUsize,
    /// The order slots are let go in — see `FaceSlot::freed`.
    clock: AtomicU64,
    slots: Box<[FaceSlot]>,
}

impl fmt::Debug for FaceBank {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FaceBank")
            .field("generation", &self.generation())
            .field("shown", &self.shown())
            .finish_non_exhaustive()
    }
}

impl Default for FaceBank {
    fn default() -> Self {
        Self::new()
    }
}

impl FaceBank {
    /// ⛔ **Builds every slot. Allocates about 3.5 MiB — once, from the setup
    /// path, never on the audio thread.**
    #[must_use]
    pub fn new() -> Self {
        Self {
            generation: AtomicU32::new(1),
            in_use: AtomicUsize::new(0),
            clock: AtomicU64::new(1),
            slots: (0..MAX_SHOWN).map(|_| FaceSlot::new()).collect(),
        }
    }

    /// ⛔ **The product's one bank**, built the first time it is asked for —
    /// by the live stream's setup, off the audio thread — and kept for the life
    /// of the process, so a stream rebuilt for another device keeps the faces
    /// a window was drawing. ⚠ Tests build their own ([`Self::new`]): two
    /// tests sharing this one would draw into each other's faces.
    pub fn global() -> &'static Self {
        static BANK: OnceLock<FaceBank> = OnceLock::new();
        BANK.get_or_init(Self::new)
    }

    /// The number every device compares with — see [`Shown`].
    #[must_use]
    pub fn generation(&self) -> u32 {
        self.generation.load(Ordering::Acquire)
    }

    /// How many faces are being copied now.
    #[must_use]
    pub fn shown(&self) -> usize {
        self.in_use.load(Ordering::Relaxed)
    }

    /// ⛔⛔ **These, and nothing else, are shown now.** Off the audio thread.
    ///
    /// A face still in `keys` keeps its slot (and its history); one no longer
    /// in it is let go; a new one takes the slot let go longest ago. Answers
    /// how many of `keys` found no slot — past [`MAX_SHOWN`], said rather than
    /// drawn from nothing. ⚠ **One caller at a time** (`faceview`'s desk holds
    /// its lock); two at once could give one slot to two faces.
    pub fn show(&self, keys: &[DeviceKey]) -> usize {
        let wanted: Vec<(u32, u64, u64)> = keys.iter().map(|key| words(*key)).collect();
        let mut changed = false;
        // Let go of every face no longer wanted.
        for slot in &*self.slots {
            let kind = slot.kind.load(Ordering::Acquire);
            if kind == KIND_NONE {
                continue;
            }
            let held = (
                kind,
                slot.hi.load(Ordering::Relaxed),
                slot.lo.load(Ordering::Relaxed),
            );
            if !wanted.contains(&held) {
                slot.kind.store(KIND_NONE, Ordering::Release);
                slot.freed.store(
                    self.clock.fetch_add(1, Ordering::Relaxed),
                    Ordering::Relaxed,
                );
                changed = true;
            }
        }
        // Give a slot to every face that has none.
        let mut refused = 0;
        for (index, &(kind, hi, lo)) in wanted.iter().enumerate() {
            // ⚠ A key asked for twice is one face.
            if wanted[..index].contains(&(kind, hi, lo)) {
                continue;
            }
            if self.slots.iter().any(|slot| slot.watches(kind, hi, lo)) {
                continue;
            }
            let free = self
                .slots
                .iter()
                .filter(|slot| slot.kind.load(Ordering::Acquire) == KIND_NONE)
                .min_by_key(|slot| slot.freed.load(Ordering::Relaxed));
            let Some(slot) = free else {
                refused += 1;
                continue;
            };
            slot.hi.store(hi, Ordering::Relaxed);
            slot.lo.store(lo, Ordering::Relaxed);
            slot.signal_from
                .store(slot.output.written(), Ordering::Relaxed);
            slot.history_from
                .store(slot.level_out.written(), Ordering::Relaxed);
            slot.correlation
                .store(f32::NAN.to_bits(), Ordering::Relaxed);
            // ⚠ The last occupant's readings are never the new one's.
            slot.readings_held.store(false, Ordering::Relaxed);
            slot.band_readings_held.store(false, Ordering::Relaxed);
            // ⚠ Nor its key (TASK-635).
            slot.key_from.store(slot.key.written(), Ordering::Relaxed);
            slot.key_at.store(0, Ordering::Relaxed);
            // ⛔ Release: the words above are visible to whoever sees the kind.
            slot.kind.store(kind, Ordering::Release);
            changed = true;
        }
        if changed {
            let used = self
                .slots
                .iter()
                .filter(|slot| slot.kind.load(Ordering::Acquire) != KIND_NONE)
                .count();
            self.in_use.store(used, Ordering::Relaxed);
            // ⛔ Release, and never 0 — a device that has never looked holds 0.
            let next = self
                .generation
                .load(Ordering::Relaxed)
                .wrapping_add(1)
                .max(1);
            self.generation.store(next, Ordering::Release);
        }
        refused
    }

    /// ⚠ The slot watching `key`, for the poll.
    #[must_use]
    pub fn face(&self, key: DeviceKey) -> Option<&FaceSlot> {
        let (kind, hi, lo) = words(key);
        self.slots.iter().find(|slot| slot.watches(kind, hi, lo))
    }

    /// ⛔ **Which slot watches `key`** — the audio thread, only when the
    /// generation moved. Sixteen compares at most; none while nothing is shown.
    fn find(&self, key: DeviceKey) -> Option<u8> {
        if self.in_use.load(Ordering::Relaxed) == 0 {
            return None;
        }
        let (kind, hi, lo) = words(key);
        self.slots
            .iter()
            .position(|slot| slot.watches(kind, hi, lo))
            .and_then(|at| u8::try_from(at).ok())
    }
}

/// ⛔⛔ **WHERE ONE RUNNING DEVICE'S FACE IS, CACHED BY ITS SLOT IN THE PLAN.**
///
/// ▶ The rule a hidden card must keep: *"it costs nothing but a relaxed
/// load."* So a device does not search the bank a block — it remembers the
/// generation it last resolved at and the slot it found, and searches again
/// only when the bank's generation moves (a face shown or let go somewhere).
/// ⚠ `Default` is generation 0, which the bank never holds: a slot in a fresh
/// plan resolves on its first block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    generation: u32,
    slot: Option<u8>,
}

impl Shown {
    /// ⛔ **The audio thread.** The face `key` is drawn into, if one is shown.
    /// One `Acquire` load (a plain load on every target the product ships)
    /// while nothing changes; a scan of [`MAX_SHOWN`] slots when it does.
    #[must_use]
    pub fn face<'bank>(
        &mut self,
        bank: &'bank FaceBank,
        key: Option<DeviceKey>,
    ) -> Option<&'bank FaceSlot> {
        let generation = bank.generation.load(Ordering::Acquire);
        if generation != self.generation {
            self.generation = generation;
            self.slot = key.and_then(|key| bank.find(key));
        }
        self.slot.and_then(|at| bank.slots.get(usize::from(at)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(n: u8) -> DeviceKey {
        DeviceKey::Device([n; 16])
    }

    /// One planar block: `left` then `right`.
    fn planar(left: &[f64], right: &[f64]) -> Vec<f64> {
        left.iter().chain(right).copied().collect()
    }

    #[test]
    fn a_key_survives_its_words() {
        let mut bytes = [0_u8; 16];
        for (at, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::try_from(at * 17).unwrap_or(0);
        }
        for key in [
            DeviceKey::Device(bytes),
            DeviceKey::Strip(crate::mixer::ChannelId(7)),
        ] {
            let (kind, hi, lo) = words(key);
            assert_eq!(key_of(kind, hi, lo), Some(key));
        }
        assert_eq!(key_of(KIND_NONE, 1, 2), None);
    }

    #[test]
    fn nothing_is_shown_until_somebody_asks() {
        let bank = FaceBank::new();
        let mut shown = Shown::default();
        assert!(shown.face(&bank, Some(device(1))).is_none());
        assert_eq!(bank.shown(), 0);
    }

    #[test]
    fn a_shown_face_is_found_and_a_hidden_one_is_let_go() {
        let bank = FaceBank::new();
        let mut a = Shown::default();
        let mut b = Shown::default();
        assert_eq!(bank.show(&[device(1)]), 0);
        assert!(a.face(&bank, Some(device(1))).is_some());
        assert!(b.face(&bank, Some(device(2))).is_none());
        // ⛔ Hidden: the next block finds nothing, by the generation alone.
        bank.show(&[device(2)]);
        assert!(a.face(&bank, Some(device(1))).is_none());
        assert!(b.face(&bank, Some(device(2))).is_some());
        assert_eq!(bank.shown(), 1);
    }

    #[test]
    fn a_face_kept_shown_keeps_its_slot_and_moves_nothing() {
        let bank = FaceBank::new();
        bank.show(&[device(1), device(2)]);
        let before = bank.generation();
        let Some(slot) = bank.face(device(2)) else {
            panic!("the face was not shown");
        };
        // ⚠ The same set again changes nothing at all.
        bank.show(&[device(2), device(1)]);
        assert_eq!(bank.generation(), before);
        assert!(bank
            .face(device(2))
            .is_some_and(|again| std::ptr::eq(again, slot)));
    }

    #[test]
    fn past_the_bank_a_face_is_refused_and_counted() {
        let bank = FaceBank::new();
        let keys: Vec<DeviceKey> = (0..20_u8).map(device).collect();
        assert_eq!(bank.show(&keys), 20 - MAX_SHOWN);
        assert_eq!(bank.shown(), MAX_SHOWN);
    }

    #[test]
    fn the_slot_let_go_longest_ago_is_given_out_first() {
        // ⛔ So a device that has not yet seen the new generation never writes
        // into a face just handed to another.
        let bank = FaceBank::new();
        bank.show(&[device(1)]);
        let Some(first) = bank.face(device(1)) else {
            panic!("the face was not shown");
        };
        bank.show(&[]);
        bank.show(&[device(2)]);
        assert!(
            bank.face(device(2))
                .is_some_and(|second| !std::ptr::eq(first, second)),
            "the slot just let go was given straight out"
        );
    }

    #[test]
    fn what_went_in_and_came_out_reads_back_aligned() {
        let bank = FaceBank::new();
        bank.show(&[device(3)]);
        let mut shown = Shown::default();
        let Some(face) = shown.face(&bank, Some(device(3))) else {
            panic!("the face was not shown");
        };
        let context = Context {
            sample_rate: 48_000.0,
            tempo_bpm: 96.0,
            time_sig: (3, 4),
            ..Context::default()
        };
        let input = planar(&[0.5; 64], &[-0.5; 64]);
        let level_in = face.take_in(&input);
        assert!((level_in - 0.5).abs() < 1e-6);
        let output = planar(&[0.25; 64], &[0.25; 64]);
        face.take_out(&output, level_in, Some(-4.5), Some(0.75), &context);

        let (mut mid, mut side, mut went) = ([9.0_f32; 32], [9.0_f32; 32], [9.0_f32; 32]);
        assert_eq!(face.signal(&mut mid, &mut side, &mut went), 32);
        assert!(mid.iter().all(|s| (s - 0.25).abs() < 1e-6));
        assert!(side.iter().all(|s| s.abs() < 1e-6));
        // ⚠ Left +0.5, right −0.5: the mid of what went in is silence.
        assert!(went.iter().all(|s| s.abs() < 1e-6));

        let mut out = [Entry::default(); 8];
        let read = face.history(0, &mut out);
        assert_eq!(read.filled, 1);
        assert_eq!(read.cursor, 1);
        assert_eq!(
            out[0],
            Entry {
                frames: 64.0,
                level_in: 0.5,
                level_out: 0.25,
                reduction_db: 4.5,
            }
        );
        assert_eq!(face.correlation(), Some(0.75));
        assert!((face.tempo() - 96.0).abs() < 1e-6);
        assert_eq!(face.time_sig(), (3, 4));
        // ⚠ Read again from the cursor: nothing new.
        assert_eq!(face.history(read.cursor, &mut out).filled, 0);
        // ⛔ A cursor from another slot (past this one's end) is a first read.
        assert_eq!(face.history(read.cursor + 500, &mut out).filled, 1);
    }

    /// ⛔ TASK-635: **the key a keyed device heard reads back, and one that stopped does not** —
    /// a face drawn after its key went quiet for a ring's length draws none; and a slot given to
    /// another device keeps neither the last one's key nor its per-band readings.
    #[test]
    fn a_heard_key_reads_back_and_a_stopped_or_last_ones_does_not() {
        let bank = FaceBank::new();
        bank.show(&[device(1)]);
        let context = Context::default();
        let Some(face) = bank.face(device(1)) else {
            panic!("a shown face found no slot");
        };
        let block = planar(&[0.5; 64], &[0.5; 64]);
        let key = planar(&[0.25; 64], &[0.75; 64]);
        face.take_key(&key);
        let level = face.take_in(&block);
        face.take_out(&block, level, None, None, &context);
        face.take_band_readings(&[-3.0; READINGS]);
        let mut heard = [0.0_f32; 32];
        assert_eq!(face.key_signal(&mut heard), 32);
        assert!(
            heard.iter().all(|sample| (sample - 0.5).abs() < 1e-6),
            "the key's mid"
        );
        assert_eq!(face.band_readings().map(|bands| bands[0]), Some(-3.0));
        // The key stops; the output runs on past a whole ring.
        for _ in 0..=SIGNAL_SLOTS / 64 {
            let level = face.take_in(&block);
            face.take_out(&block, level, None, None, &context);
        }
        assert_eq!(
            face.key_signal(&mut heard),
            0,
            "a key that stopped is not drawn"
        );
        // Given to another device, the slot holds nothing of the last one's: every slot let go,
        // then sixteen new faces, so one of them lands on it.
        face.take_key(&key);
        let keys: Vec<DeviceKey> = (10..10 + u8::try_from(MAX_SHOWN).unwrap_or(16))
            .map(device)
            .collect();
        bank.show(&[]);
        bank.show(&keys);
        for key in keys {
            let Some(next) = bank.face(key) else {
                panic!("a face found no slot");
            };
            assert_eq!(next.key_signal(&mut heard), 0);
            assert_eq!(next.band_readings(), None);
        }
    }

    #[test]
    fn a_new_face_never_draws_the_last_ones_sound() {
        let bank = FaceBank::new();
        bank.show(&[device(1)]);
        let mut shown = Shown::default();
        let context = Context::default();
        if let Some(face) = shown.face(&bank, Some(device(1))) {
            let block = planar(&[1.0; 32], &[1.0; 32]);
            let level = face.take_in(&block);
            face.take_out(&block, level, None, None, &context);
        }
        // Every slot let go, then the sixteenth new face lands back on it.
        let keys: Vec<DeviceKey> = (10..10 + u8::try_from(MAX_SHOWN).unwrap_or(16))
            .map(device)
            .collect();
        bank.show(&[]);
        bank.show(&keys);
        for key in keys {
            let Some(face) = bank.face(key) else {
                panic!("a face found no slot");
            };
            let (mut mid, mut side, mut went) = ([0.0_f32; 8], [0.0_f32; 8], [0.0_f32; 8]);
            assert_eq!(face.signal(&mut mid, &mut side, &mut went), 0);
            assert_eq!(face.history(0, &mut [Entry::default(); 4]).filled, 0);
            assert_eq!(face.correlation(), None);
        }
    }

    #[test]
    fn a_window_hidden_too_long_is_told_what_it_lost() {
        let bank = FaceBank::new();
        bank.show(&[device(4)]);
        let mut shown = Shown::default();
        let Some(face) = shown.face(&bank, Some(device(4))) else {
            panic!("the face was not shown");
        };
        let block = planar(&[0.1; 4], &[0.1; 4]);
        for at in 0..HISTORY_SLOTS + 10 {
            #[allow(clippy::cast_precision_loss)]
            let level = at as f32;
            face.take_out(&block, level, None, None, &Context::default());
        }
        // ⛔ The ring held the newest 2 048; the first 10 are lost, and said.
        let mut out = vec![Entry::default(); HISTORY_SLOTS + 100];
        let read = face.history(0, &mut out);
        assert_eq!(read.lost, 10);
        assert_eq!(read.filled, HISTORY_SLOTS);
        // ⚠ A device that reports no reduction says NaN, never 0 dB.
        assert!(out[0].reduction_db.is_nan());
        // ⛔ A small read takes the NEWEST blocks, oldest first, and counts the
        // rest as lost — a window back from a hide draws now.
        let mut few = vec![Entry::default(); 16];
        let read = face.history(0, &mut few);
        assert_eq!(read.filled, 16);
        assert_eq!(read.lost, (HISTORY_SLOTS + 10 - 16) as u64);
        #[allow(clippy::cast_precision_loss)]
        let newest = (HISTORY_SLOTS + 9) as f32;
        assert!((few[15].level_in - newest).abs() < f32::EPSILON);
        assert_eq!(read.cursor, (HISTORY_SLOTS + 10) as u64);
    }
}
