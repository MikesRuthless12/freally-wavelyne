//! ⛔⛔ **THE SAMPLE SEAM** — how a device is handed audio it did not
//! synthesise.
//!
//! ▶ **Seven instruments were `Declared` for want of this and nothing else.**
//! `Flint`, `Armory`, `Bench`, `Hammer`, `Ember`, `Filings` and `Salvage` are
//! all written and all gated; what was missing was a way to give one a sound.
//! A device is built from a `type_id` and a list of `f64`, and a file path is
//! neither — [`ParamSpec`](crate::device::ParamSpec) carries numbers because
//! the audio thread may not see a `String`, so a sample cannot arrive as a
//! control. It arrives here instead.
//!
//! ⚠ **This is the fifth time this project has found a whole mechanism correct
//! with nothing calling it.** The sampler read head has been in
//! [`crate::delay::sinc_read`] since AM-A1, documented as *"the sampler's"* —
//! written, tested, and reachable by no sampler, because no sampler could be
//! written. What follows is the missing half.
//!
//! ## ⛔ The rule the seam exists to keep
//!
//! **Decoding is a blocking file read and it happens on a worker.** The audio
//! thread is handed an [`Arc<SampleData>`], which is a pointer swap, and drops
//! the old one — ⚠ **and the drop is the trap**: releasing the last `Arc` to a
//! 40 MB arena frees it, on the audio thread, in `process`. Every device here
//! swaps only in [`crate::device::StockDevice::load_sample`], which the host
//! calls off the thread, so the free happens there too.
//!
//! ## ⚠ Rate conversion happens in the READ HEAD, once, and not at load
//!
//! ▶ `build-stock-plugins-prompts.md` describes `Flint` as decoding *"and
//! rate-converting with rubato once at load into an f32 arena"*. **That is one
//! resampling step too many and this deviates from it deliberately.** A sampler
//! transposes by reading at a ratio; if the arena were first converted from
//! 44.1 kHz to the session's 48 kHz and then read at 4× for a +24-semitone
//! transposition, the signal would be resampled twice and carry both kernels'
//! error. [`read_scaled`] folds the two ratios into one read, so a sample plays
//! at any rate and any pitch through exactly one interpolation.
//!
//! ⛔ **And it is the scaling that makes the gate reachable.** `Flint`'s figure
//! is an *"aliasing floor at or below −96 dBFS on a 1 kHz sine transposed
//! +24 st"*. Reading a fixed-bandwidth sinc kernel at a ratio above 1 does not
//! band-limit anything — the kernel has to be **stretched by the ratio**, so
//! that reading four times as fast filters to a quarter of the band. ⚠ A
//! 32-point head without that scaling measures about −30 dB at +24 st and looks
//! like a working sampler until something plays high.

use std::sync::Arc;

use crate::device::CHANNELS;

/// ⛔ **Decoded audio, shared rather than copied.**
///
/// ⚠ **Planar and `f32`.** Planar because every read head in this crate walks
/// one channel at a time, and `f32` because the arena is the largest thing a
/// device owns — a five-minute stereo sample is 115 MB at `f64` and 57 at
/// `f32`, and the read head promotes to `f64` per tap anyway.
#[derive(Clone, Debug, PartialEq)]
pub struct SampleData {
    /// One contiguous run per channel, both the same length.
    lanes: [Vec<f32>; CHANNELS],
    /// ⛔ The rate the file was recorded at, **not** the session's. See the
    /// module header: the read head reconciles them.
    source_rate: f64,
}

impl SampleData {
    /// ⛔ **An arena from interleaved frames** — the shape every decoder hands
    /// back.
    ///
    /// ⚠ **A mono file is duplicated to both lanes rather than left silent on
    /// one.** A producer who drops a mono kick on a pad expects it in the
    /// middle, and a device that had to check the channel count before every
    /// read would be sixteen places that could forget.
    #[must_use]
    pub fn from_interleaved(samples: &[f32], channels: usize, source_rate: f64) -> Self {
        let channels = channels.max(1);
        let frames = samples.len() / channels;
        let mut lanes = [Vec::with_capacity(frames), Vec::with_capacity(frames)];
        for frame in 0..frames {
            for (lane, out) in lanes.iter_mut().enumerate() {
                // ⚠ `min` rather than a branch on the count: a mono source
                // reads channel 0 twice, a 5.1 source takes the front pair.
                let take = lane.min(channels - 1);
                out.push(samples[frame * channels + take]);
            }
        }
        Self {
            lanes,
            source_rate: if source_rate > 0.0 {
                source_rate
            } else {
                48_000.0
            },
        }
    }

    /// An arena from two planar lanes already separated.
    ///
    /// ⚠ Truncated to the shorter of the two, because every read head assumes
    /// both lanes are the same length and a per-read bounds check on each would
    /// be the cost of the mistake paid on every sample instead of once here.
    #[must_use]
    pub fn from_lanes(left: Vec<f32>, right: Vec<f32>, source_rate: f64) -> Self {
        let frames = left.len().min(right.len());
        let mut left = left;
        let mut right = right;
        left.truncate(frames);
        right.truncate(frames);
        Self {
            lanes: [left, right],
            source_rate: if source_rate > 0.0 {
                source_rate
            } else {
                48_000.0
            },
        }
    }

    /// Silence, `frames` long — what a slot with nothing in it reads as.
    #[must_use]
    pub fn silent(frames: usize, source_rate: f64) -> Self {
        Self::from_lanes(vec![0.0; frames], vec![0.0; frames], source_rate)
    }

    /// One channel, whole.
    #[must_use]
    pub fn lane(&self, channel: usize) -> &[f32] {
        &self.lanes[channel.min(CHANNELS - 1)]
    }

    /// How many frames it holds.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.lanes[0].len()
    }

    /// Whether it holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lanes[0].is_empty()
    }

    /// The rate the file was recorded at.
    #[must_use]
    pub const fn source_rate(&self) -> f64 {
        self.source_rate
    }

    /// ⛔ **The rate to read it at to play it at its own pitch**, given the
    /// session's rate.
    ///
    /// ⚠ One conversion, so seven instruments cannot disagree about which way
    /// up the ratio goes. A 44.1 kHz sample in a 48 kHz session advances by
    /// 0.919 source frames per output frame.
    #[must_use]
    pub fn native_ratio(&self, session_rate: f64) -> f64 {
        if session_rate <= 0.0 {
            return 1.0;
        }
        self.source_rate / session_rate
    }

    /// ⛔ **Peak absolute value**, for level-matching a kit — `Salvage`'s
    /// Level Match and `Armory`'s round-robin gate both need it.
    ///
    /// ⚠ Walks the whole arena, so it is a load-time call.
    #[must_use]
    pub fn peak(&self) -> f32 {
        self.lanes
            .iter()
            .flat_map(|lane| lane.iter())
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
    }

    /// ⛔ **Root mean square over the whole arena**, in linear units.
    #[must_use]
    pub fn rms(&self) -> f64 {
        let frames = self.frames();
        if frames == 0 {
            return 0.0;
        }
        let sum: f64 = self
            .lanes
            .iter()
            .flat_map(|lane| lane.iter())
            .map(|sample| f64::from(*sample) * f64::from(*sample))
            .sum();
        #[allow(clippy::cast_precision_loss)]
        let count = (frames * CHANNELS) as f64;
        (sum / count).sqrt()
    }
}

/// ⛔ **How many taps the sampler's read head uses**, each side of centre.
///
/// ⚠ Sixteen, so thirty-two in total — the figure `Flint`'s alias gate was
/// written against and the same one [`crate::delay::sinc_read`] uses. `Hammer`
/// is specified at sixteen points; it gets thirty-two, because a second kernel
/// would be a second thing to be wrong.
/// ⚠ **The taps ARE the cost**, and it grows with the ratio: the kernel is
/// stretched by it, so a read two octaves up walks four times as many. Each tap
/// is a `sin` and a Bessel series, which is why [`read_scaled_pair`] exists — a
/// stereo read solves the weights once for both lanes.
/// ⚠ **Public because a streaming caller has to size its read window.**
/// ▶ `wavelyne_app::playback` reads a span of a file and then walks it at a
/// rate; it needs this reach as a lead-in, and a second 16 written there
/// would be the same decision in two places with nothing holding them
/// together.
pub const HALF_TAPS: i64 = 16;

/// The Kaiser β both windowed-sinc heads in this crate are built on.
///
/// ⚠ **Twelve, and it matches [`crate::delay`]'s deliberately.** Two heads with
/// two windows would put two interpolation error floors in one product and the
/// gate that measured either would say nothing about the other.
const SINC_BETA: f64 = 12.0;

/// ⛔⛔ **A windowed-sinc read at an arbitrary rate, band-limited to it.**
///
/// `position` is in source frames and may be fractional. `ratio` is source
/// frames advanced per output frame — 1.0 plays at pitch, 2.0 is an octave up,
/// 0.5 an octave down.
///
/// ▶ **The band-limiting is the whole point and it is one line.** Reading
/// faster than 1:1 asks the source for content above the output's Nyquist, and
/// a fixed-width kernel hands it over to fold back. Stretching the kernel by
/// `ratio` — wider in source samples, so narrower in frequency — is a
/// reconstruction filter at the *output's* band edge instead of the source's.
///
/// ⚠ **Below 1:1 the kernel is NOT narrowed.** Playing an octave down needs no
/// more bandwidth than the source has; scaling there would low-pass a signal
/// that is already in band and dull every sample a producer transposes down.
///
/// ⛔ Asking past either end answers silence rather than wrapping — a wrap is a
/// full-level tick at every loop point.
#[must_use]
pub fn read_scaled(source: &[f32], position: f64, ratio: f64) -> f64 {
    if source.is_empty() {
        return 0.0;
    }
    let [sum] = read_scaled_lanes([source], position, ratio, Wrap::None);
    sum
}

/// ⛔ **[`read_scaled`] on both lanes of a stereo pair at once.**
///
/// ⚠ **The same answer as two calls, to the bit.** The two lanes are read at
/// one position and one ratio, so every tap's weight — a `sin` and a Bessel
/// series — is the same for both; this solves it once and applies it to each
/// lane in exactly the order a single read does. The sampler voice and
/// `Filings` read both lanes of a note at one place, so the second solve was
/// pure waste.
#[must_use]
pub fn read_scaled_pair(left: &[f32], right: &[f32], position: f64, ratio: f64) -> (f64, f64) {
    let [left, right] = read_scaled_lanes([left, right], position, ratio, Wrap::None);
    (left, right)
}

/// ⛔⛔ **WHERE A READ HEAD'S TAPS GO WHEN THE SOUND IS A LOOP.**
///
/// ▶ **The kernel reaches sixteen frames either side of where it reads** —
/// more, transposed up — and a loop is a circle, not a stretch of the arena.
/// Reading those taps straight out of the arena put whatever sat past the
/// loop's end into the sound just before every wrap, and a loop that ran to
/// the end of its sample read SILENCE there: a dip toward half level on every
/// lap, and another just after it (CRD20, "sampler loop dip").
///
/// ⚠ **Whole frames.** A loop whose points were fractional would not repeat on
/// the sample grid, so a voice rounds them once, at note-on — see
/// `sampler::Pool::note_on`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    /// A one-shot: past either end of the arena is silence.
    None,
    /// ⛔ **A circle over `from .. to`.** A tap at or past `to` reads the
    /// loop's start again; a tap before `from` reads its end — once the head
    /// has `lapped`, because before the first wrap the frames ahead of the loop
    /// really are the sample's own lead-in.
    Forward {
        /// The first frame of the loop.
        from: i64,
        /// One past its last frame.
        to: i64,
        /// Whether the head has wrapped at least once.
        lapped: bool,
    },
    /// ⛔ **A mirror at both ends**, for a ping-pong loop: a tap past the
    /// loop's last frame reads back down the loop, a tap before `from` reads
    /// back up it once the head has turned. ⚠ Whole-sample symmetric about the
    /// first and last frames — where `sampler::Voice::render` turns the head —
    /// so neither end frame is read twice in a row.
    Mirror {
        /// The first frame of the loop.
        from: i64,
        /// One past its last frame.
        to: i64,
        /// Whether the head has turned at least once.
        lapped: bool,
    },
}

impl Wrap {
    /// ⛔ **Which arena frame the kernel's tap at `index` really reads.**
    fn tap(self, index: i64) -> i64 {
        match self {
            Self::None => index,
            Self::Forward { from, to, lapped } => {
                let span = to - from;
                if span <= 0 || (index < from && !lapped) || (index >= from && index < to) {
                    return index;
                }
                from + (index - from).rem_euclid(span)
            }
            Self::Mirror { from, to, lapped } => {
                // ⚠ The turning points are the loop's first and LAST frame.
                let last = to - 1;
                if last - from <= 0 {
                    return index;
                }
                // ⚠ Bounded: a stretched kernel can reach past a short loop
                // more than once, and each reflection is one turn of the head.
                let mut at = index;
                for _ in 0..16 {
                    if at > last {
                        at = 2 * last - at;
                    } else if at < from && lapped {
                        at = 2 * from - at;
                    } else {
                        break;
                    }
                }
                at
            }
        }
    }
}

/// ⛔ **[`read_scaled_pair`] for a voice that loops** — the same kernel, with
/// its taps wrapped the way the loop is. See [`Wrap`].
///
/// ⚠ With [`Wrap::None`] this is [`read_scaled_pair`] to the bit.
#[must_use]
pub fn read_scaled_pair_wrapped(
    left: &[f32],
    right: &[f32],
    position: f64,
    ratio: f64,
    wrap: Wrap,
) -> (f64, f64) {
    let [left, right] = read_scaled_lanes([left, right], position, ratio, wrap);
    (left, right)
}

/// ⛔ **The one windowed-sinc kernel both reads above run**, over `N` lanes
/// that share a position and a ratio.
///
/// ⚠ A lane that has no sample at a tap simply skips it — the same silence past
/// either end that a single read answers — and the weights are only solved for
/// a tap some lane can use.
fn read_scaled_lanes<const N: usize>(
    lanes: [&[f32]; N],
    position: f64,
    ratio: f64,
    wrap: Wrap,
) -> [f64; N] {
    let mut sums = [0.0; N];
    if !position.is_finite() {
        return sums;
    }
    // ⚠ Above 1:1 only. See `read_scaled`.
    let stretch = ratio.abs().max(1.0);
    let half = f64::from(HALF_TAPS as i32) * stretch;
    #[allow(clippy::cast_possible_truncation)]
    let whole = position.floor() as i64;
    let fraction = position - position.floor();
    #[allow(clippy::cast_possible_truncation)]
    let reach = half.ceil() as i64;

    for tap in -reach..=reach {
        // ⛔ The tap's arena frame, wrapped the way a loop is — see [`Wrap`].
        let index = wrap.tap(whole + tap);
        if index < 0 {
            continue;
        }
        #[allow(clippy::cast_sign_loss)]
        let index = index as usize;
        let samples = lanes.map(|lane| lane.get(index));
        if samples.iter().all(Option::is_none) {
            continue;
        }
        #[allow(clippy::cast_precision_loss)]
        let distance = tap as f64 - fraction;
        // ⛔ The kernel is evaluated at `distance / stretch` and scaled by
        // `1 / stretch`, which is the sinc of a lower cutoff at unity gain.
        let scaled = distance / stretch;
        let shape = sinc(scaled);
        let window = kaiser(distance, half);
        for (sum, sample) in sums.iter_mut().zip(samples) {
            if let Some(sample) = sample {
                *sum += f64::from(*sample) * shape * window / stretch;
            }
        }
    }
    sums
}

/// `sin(πx)/(πx)`.
///
/// ⚠ **A third copy in this crate and the third is on purpose.**
/// [`crate::delay`]'s and [`crate::oversample`]'s are both private to modules
/// that must not depend on each other, and four lines shared through a fourth
/// module would be a dependency edge bought for nothing. ⚠ **Nothing asserts
/// the copies agree** — there is no such test; they are the same four lines by
/// inspection. The Kaiser windows beside them are NOT quite the same: this
/// module's Bessel series stops at a relative term of `1e-17`, `delay`'s and
/// `oversample`'s at `1e-16`. Unifying them would move this head's output in
/// the last bits, so they are left as they are.
fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.0
    } else {
        (core::f64::consts::PI * x).sin() / (core::f64::consts::PI * x)
    }
}

/// ⛔ **The window's denominator, `I₀(β)`, solved once.**
///
/// ⚠ It is a constant and it used to be solved per TAP — a whole Bessel series
/// thrown away thirty-three times a read. Evaluated here by the same
/// [`bessel_i0`] the numerator uses, at compile time, so the value is the one
/// the per-tap call produced, to the bit.
const WINDOW_NORM: f64 = bessel_i0(SINC_BETA);

/// A Kaiser window of half-width `half`, centred at zero.
fn kaiser(x: f64, half: f64) -> f64 {
    if x.abs() >= half {
        return 0.0;
    }
    let position = x / half;
    let inside = 1.0 - position * position;
    if inside <= 0.0 {
        return 0.0;
    }
    bessel_i0(SINC_BETA * inside.sqrt()) / WINDOW_NORM
}

/// The modified Bessel function of the first kind, order zero.
///
/// ⚠ `const` so [`WINDOW_NORM`] can be solved by this very function; a `while`
/// rather than a `for` because that is what a `const fn` may loop with.
const fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let half = x * 0.5;
    let mut k = 1;
    while k < 64 {
        let step = k as f64;
        term *= (half / step) * (half / step);
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
        k += 1;
    }
    sum
}

/// ⛔ **One thing a device wants a sample for**, declared on its spec.
///
/// ▶ **A slot is not a control, and the difference is what makes the panel
/// possible.** A control is a number the DSP clamps and the readout formats;
/// a slot is a place a *file* goes. The panel draws a drop target for each of
/// these, the project file stores the path against the slot's `id`, and the
/// host decodes and calls
/// [`crate::device::StockDevice::load_sample`] with the slot's index.
///
/// ⚠ **`label` is localised exactly as a control's is** — `every_label_has_a_key`
/// walks these too, so `Pad 3` gets a key or the gate reports it missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SampleSlot {
    /// ⛔ Stable for ever: it is the key a `.wavelyne` file stores the path under.
    pub id: &'static str,
    /// What the panel calls it.
    pub label: &'static str,
}

impl SampleSlot {
    /// One slot.
    #[must_use]
    pub const fn new(id: &'static str, label: &'static str) -> Self {
        Self { id, label }
    }
}

/// ⛔ **Every slot a device has**, and the one place a swap happens.
///
/// ⚠ **Sized once, in `prepare`, and never grown.** `set` replaces a pointer
/// and returns the old `Arc` to the caller — which is
/// [`crate::device::StockDevice::load_sample`], off the audio thread — so the
/// arena that goes away is freed there rather than in `process`.
#[derive(Clone, Debug, Default)]
pub struct SampleRack {
    /// What is loaded, by slot index.
    slots: Vec<Option<Arc<SampleData>>>,
}

impl SampleRack {
    /// A rack with `slots` empty places.
    #[must_use]
    pub fn new(slots: usize) -> Self {
        Self {
            slots: vec![None; slots],
        }
    }

    /// How many places it has.
    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether it has none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// ⛔ **Put a sample in a slot.** Answers what was there, so the caller
    /// drops it — and the caller is never the audio thread.
    ///
    /// ⚠ A slot index the device does not have is ignored rather than
    /// panicking, for the same reason `set_param` ignores one: it arrives from
    /// a `.wavelyne` file written by another version.
    pub fn set(&mut self, slot: usize, sample: Option<Arc<SampleData>>) -> Option<Arc<SampleData>> {
        let place = self.slots.get_mut(slot)?;
        core::mem::replace(place, sample)
    }

    /// What is in a slot, if anything.
    #[must_use]
    pub fn get(&self, slot: usize) -> Option<&Arc<SampleData>> {
        self.slots.get(slot).and_then(Option::as_ref)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sine in an arena.
    fn tone(freq_hz: f64, frames: usize, rate: f64) -> SampleData {
        let lane: Vec<f32> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / rate;
                #[allow(clippy::cast_possible_truncation)]
                let value = (core::f64::consts::TAU * freq_hz * at).sin() as f32;
                value
            })
            .collect();
        SampleData::from_lanes(lane.clone(), lane, rate)
    }

    #[test]
    fn a_mono_file_reaches_both_lanes() {
        // ⚠ The alternative is a kick that plays out of the left speaker only,
        // which is what "channel 0 or silence" would have shipped.
        let data = SampleData::from_interleaved(&[0.5, -0.25, 0.75], 1, 48_000.0);
        assert_eq!(data.frames(), 3);
        assert_eq!(data.lane(0), data.lane(1));
        assert!((data.lane(1)[2] - 0.75).abs() < 1e-6);
    }

    #[test]
    fn an_interleaved_pair_separates_into_its_lanes() {
        let data = SampleData::from_interleaved(&[1.0, -1.0, 0.5, -0.5], 2, 44_100.0);
        assert_eq!(data.frames(), 2);
        assert_eq!(data.lane(0), &[1.0, 0.5]);
        assert_eq!(data.lane(1), &[-1.0, -0.5]);
        assert!((data.source_rate() - 44_100.0).abs() < f64::EPSILON);
    }

    #[test]
    fn the_native_ratio_plays_a_44_1_sample_at_pitch_in_a_48_session() {
        let data = SampleData::silent(16, 44_100.0);
        let ratio = data.native_ratio(48_000.0);
        assert!((ratio - 44_100.0 / 48_000.0).abs() < 1e-12, "{ratio}");
    }

    #[test]
    fn reading_at_unity_returns_the_sample_it_was_given() {
        // ⚠ The head must be transparent at 1:1 and at integer positions, or
        // every device built on it is slightly wrong before it does anything.
        let data = tone(1_000.0, 4_096, 48_000.0);
        let lane = data.lane(0);
        for frame in 64..3_000 {
            #[allow(clippy::cast_precision_loss)]
            let read = read_scaled(lane, frame as f64, 1.0);
            assert!(
                (read - f64::from(lane[frame])).abs() < 1e-4,
                "frame {frame}: {read} vs {}",
                lane[frame]
            );
        }
    }

    /// How many frames the alias measurement transforms.
    const ALIAS_FRAMES: usize = 8_192;
    /// Which bin the transposed tone is made to land on, exactly.
    const ALIAS_BIN: usize = 683;
    /// ⛔ **The source partial that must not survive the transposition.**
    ///
    /// ▶ 9 kHz in the file, read at 4×, is 36 kHz in the output — above the
    /// output's Nyquist, so it folds to 48 − 36 = **12 kHz**, which is bin 2048
    /// exactly. That fold is the entire failure mode a sampler's read head
    /// exists to prevent.
    const FOLDING_HZ: f64 = 9_000.0;
    /// Where [`FOLDING_HZ`] lands if the head lets it through.
    const FOLD_BIN: usize = 2_048;

    /// ⛔ **How loud the fold is, in dB below the wanted partial**, when a
    /// two-partial source is read at `ratio` through `head`.
    ///
    /// ▶ **A SYNCHRONOUS measurement, and it has to be.** The floor being
    /// looked for is −96 dB and a Blackman-Harris window's own sidelobes are
    /// −92, so a windowed transform would measure the window. Both partials are
    /// chosen to land exactly on a bin, which makes a rectangular window leak
    /// nothing — `crate::testing::magnitude_at` records the same trap.
    fn fold_db(head: impl Fn(&[f32], f64, f64) -> f64, ratio: f64) -> f64 {
        let rate = 48_000.0;
        #[allow(clippy::cast_precision_loss)]
        let bin_hz = rate / ALIAS_FRAMES as f64;
        #[allow(clippy::cast_precision_loss)]
        let wanted_hz = ALIAS_BIN as f64 * bin_hz;
        // ⚠ The tone in the FILE is the one that becomes `wanted_hz` after the
        // transposition, so it is the OUTPUT that is bin-exact.
        let frames = 65_536;
        let lane: Vec<f32> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / rate;
                let tau = core::f64::consts::TAU;
                let value = 0.5 * (tau * (wanted_hz / ratio) * at).sin()
                    + 0.5 * (tau * FOLDING_HZ * at).sin();
                #[allow(clippy::cast_possible_truncation)]
                let value = value as f32;
                value
            })
            .collect();

        let mut bins: Vec<crate::complex::Complex> = (0..ALIAS_FRAMES)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let position = 1_024.0 + n as f64 * ratio;
                crate::complex::Complex::new(head(&lane, position, ratio), 0.0)
            })
            .collect();
        crate::fft::transform(&mut bins);

        let magnitude = |bin: &crate::complex::Complex| bin.re.hypot(bin.im);
        crate::level::to_db(magnitude(&bins[FOLD_BIN]) / magnitude(&bins[ALIAS_BIN]))
    }

    #[test]
    fn the_kernel_scales_so_a_two_octave_transposition_does_not_alias() {
        // ⛔⛔ THIS IS `Flint`'S GATE, measured on the head rather than on the
        // device, so a failure names the interpolator rather than the sampler.
        //
        // ⚠ **The spec's own wording is a weaker test than it looks.** *"A
        // 1 kHz sine transposed +24 st"* has nothing anywhere near the source's
        // Nyquist, so it folds nothing and **passes through a head with no
        // band-limiting at all** — measured at −176 dB through the unscaled
        // one. A sampler aliases on the CONTENT IT WAS GIVEN, so the source
        // here carries a partial that has to be rejected.
        let fold = fold_db(read_scaled, 4.0);
        assert!(
            fold < -96.0,
            "the 9 kHz partial folded to 12 kHz at {fold:.1} dB, over the -96 dB ceiling"
        );
    }

    #[test]
    fn the_same_head_without_the_scaling_lets_the_fold_straight_through() {
        // ⛔ **The presence half of the check above**, and the reason it is not
        // trivially green. § 4: *"a gate that asserts an absence passes
        // trivially against a device that does nothing."* An interpolator
        // returning zero would have no aliases at all — so the identical
        // measurement runs through the UNSCALED 32-point head in
        // `crate::delay`, which must let the fold through, or the scaling is
        // not what is buying the figure.
        let unscaled = fold_db(
            |source, position, _| crate::delay::sinc_read(source, position),
            4.0,
        );
        let scaled = fold_db(read_scaled, 4.0);
        assert!(
            unscaled > -20.0,
            "the unscaled head rejected the fold at {unscaled:.1} dB on its own, so this proves nothing"
        );
        assert!(
            scaled < unscaled - 80.0,
            "scaling bought only {:.1} dB: {scaled:.1} against {unscaled:.1}",
            unscaled - scaled
        );
    }

    #[test]
    fn transposing_down_is_not_dulled_by_a_narrowed_kernel() {
        // ⚠ Below 1:1 the kernel must NOT be scaled — the source has no
        // content above the output's Nyquist to reject, and narrowing there
        // would low-pass every sample a producer pitches down.
        let rate = 48_000.0;
        let data = tone(6_000.0, 16_384, rate);
        let lane = data.lane(0);
        let frames = 8_192;
        let ratio = 0.5;
        let output: Vec<f64> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let position = 1_024.0 + n as f64 * ratio;
                read_scaled(lane, position, ratio)
            })
            .collect();
        // ⚠ Half speed halves the frequency: 6 kHz becomes 3 kHz, at full level.
        let measured = crate::testing::magnitude_at(&output, 3_000.0, rate);
        let level = crate::level::to_db(measured);
        assert!(level > -0.1, "an octave down lost {level:.2} dB");
    }

    #[test]
    fn reading_past_either_end_is_silence_and_not_a_wrap() {
        let data = tone(1_000.0, 512, 48_000.0);
        let lane = data.lane(0);
        assert!(read_scaled(lane, -400.0, 1.0).abs() < 1e-12);
        assert!(read_scaled(lane, 4_000.0, 1.0).abs() < 1e-12);
    }

    #[test]
    fn a_looped_read_takes_its_taps_from_the_loop_and_not_the_arena() {
        // ⛔ **CRD20's loop dip, at the head.** A constant looped to the very
        // end of its arena must read as that constant right up to the wrap —
        // the unwrapped head reads silence past the end and sags.
        let lane = vec![0.5_f32; 1_024];
        let unwrapped = read_scaled_pair(&lane, &lane, 1_023.5, 1.0).0;
        assert!(
            unwrapped < 0.4,
            "the fixture should dip unwrapped: {unwrapped}"
        );
        for wrap in [
            Wrap::Forward {
                from: 0,
                to: 1_024,
                lapped: true,
            },
            Wrap::Mirror {
                from: 0,
                to: 1_024,
                lapped: true,
            },
        ] {
            for position in [1_023.5, 1_020.25, 3.75, 0.5] {
                let read = read_scaled_pair_wrapped(&lane, &lane, position, 1.0, wrap).0;
                assert!(
                    (read - 0.5).abs() < 1e-3,
                    "{wrap:?} at {position} read {read}"
                );
            }
        }
        // ⚠ **Before the first lap, the frames ahead of the loop are the
        // sample's own** — here, nothing — and not the loop's end.
        let first_pass = Wrap::Forward {
            from: 0,
            to: 1_024,
            lapped: false,
        };
        // ⚠ Half a frame in: at a whole frame the kernel reads that frame alone.
        // ⚠ **Compared with the lapped read, not with a level.** Half a frame
        // from an edge the kernel does not sag, it OVERSHOOTS (0.567 here —
        // the taps past the edge are zero, and the near ones carry more than
        // their share). What proves the first pass reads the sample's own
        // nothing is that it differs from the lapped read, which is 0.5.
        let start = read_scaled_pair_wrapped(&lane, &lane, 0.5, 1.0, first_pass).0;
        let lapped = read_scaled_pair_wrapped(
            &lane,
            &lane,
            0.5,
            1.0,
            Wrap::Forward {
                from: 0,
                to: 1_024,
                lapped: true,
            },
        )
        .0;
        assert!(
            (start - lapped).abs() > 0.03,
            "the head read the loop's end before it had lapped: {start} against {lapped} lapped"
        );
        // ⚠ And with nothing to wrap it is the plain read, to the bit.
        let plain = read_scaled_pair(&lane, &lane, 700.3, 1.7);
        let none = read_scaled_pair_wrapped(&lane, &lane, 700.3, 1.7, Wrap::None);
        assert_eq!(plain.0.to_bits(), none.0.to_bits());
    }

    #[test]
    fn a_rack_hands_back_what_it_replaced_so_the_free_is_not_on_the_thread() {
        let mut rack = SampleRack::new(2);
        let first = Arc::new(SampleData::silent(8, 48_000.0));
        assert!(rack.set(0, Some(Arc::clone(&first))).is_none());
        let second = Arc::new(SampleData::silent(16, 48_000.0));
        let replaced = rack.set(0, Some(second)).expect("the first one comes back");
        assert_eq!(replaced.frames(), 8);
        assert_eq!(rack.get(0).expect("still loaded").frames(), 16);
        assert!(rack.get(1).is_none());
        // ⚠ A slot that is not there is ignored, not a panic.
        assert!(rack.set(9, None).is_none());
    }

    #[test]
    fn peak_and_rms_measure_what_they_say() {
        let data = tone(1_000.0, 48_000, 48_000.0);
        assert!((f64::from(data.peak()) - 1.0).abs() < 0.01);
        // ⚠ A sine's RMS is 1/√2 of its peak.
        assert!((data.rms() - core::f64::consts::FRAC_1_SQRT_2).abs() < 0.01);
    }
}
