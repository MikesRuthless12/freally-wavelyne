//! ⛔⛔ **THE SAMPLE SEAM** — how a device is handed audio it did not
//! synthesise.
//!
//! ▶ **Seven instruments were `Declared` for want of this and nothing else.**
//! `Wavelyne Sampler`, `Wavelyne Multisampler`, `Wavelyne Drum Machine`, `Wavelyne Drum Sampler`, `Wavelyne Track Replay`, `Wavelyne Granular Player` and `Wavelyne Folder Kit` are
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
//! ▶ `build-stock-plugins-prompts.md` describes `Wavelyne Sampler` as decoding *"and
//! rate-converting with rubato once at load into an f32 arena"*. **That is one
//! resampling step too many and this deviates from it deliberately.** A sampler
//! transposes by reading at a ratio; if the arena were first converted from
//! 44.1 kHz to the session's 48 kHz and then read at 4× for a +24-semitone
//! transposition, the signal would be resampled twice and carry both kernels'
//! error. [`read_scaled`] folds the two ratios into one read, so a sample plays
//! at any rate and any pitch through exactly one interpolation.
//!
//! ⛔ **And it is the scaling that makes the gate reachable.** `Wavelyne Sampler`'s figure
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
    ///
    /// ⛔ **A sample that is not a number is silence** — see [`finite`].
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
                out.push(finite(samples[frame * channels + take]));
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
    ///
    /// ⛔ **A sample that is not a number is silence** — see [`finite`].
    #[must_use]
    pub fn from_lanes(left: Vec<f32>, right: Vec<f32>, source_rate: f64) -> Self {
        let frames = left.len().min(right.len());
        let mut left = left;
        let mut right = right;
        left.truncate(frames);
        right.truncate(frames);
        for sample in left.iter_mut().chain(right.iter_mut()) {
            *sample = finite(*sample);
        }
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

    /// ⛔ **Peak absolute value**, for level-matching a kit — `Wavelyne Folder Kit`'s
    /// Level Match and `Wavelyne Multisampler`'s round-robin gate both need it.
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

/// ⛔ **A sample as an arena keeps it: itself, or silence if it is not a
/// number** — TASK-387's review.
///
/// ▶ Pre-existing, and reachable once TASK-380D carried a producer's own files
/// to the samplers: a float WAV holding a NaN or ±∞ played it straight into the
/// mix, and one NaN in a voice's filter state is a voice that answers NaN until
/// it is rebuilt. ⚠ Every read head trusts its arena, so the arena is made
/// trustworthy once, at load, off the thread — never per read.
fn finite(sample: f32) -> f32 {
    if sample.is_finite() {
        sample
    } else {
        0.0
    }
}

/// ⛔⛔ **`data` AT `rate`, RESAMPLED ONCE — R2-1 (TASK-387).**
///
/// ▶ **The native road is a whole frame read at 1:1** ([`read_scaled_lanes`]):
/// one sample, no kernel. A 48 kHz drum kit in a 44.1 kHz session — or a
/// producer's 44.1 kHz one-shot in a 48 kHz one — is read at 1.088 or 0.919
/// for every frame of every hit, 37 kernel taps where one would do: measured,
/// a busy kit took 3,521 µs of a 2,902 µs block at 44.1 kHz against 84 at
/// 48. So a device that plays a sound UNTRANSPOSED keeps a copy at the
/// session's rate, made here, through the same band-limited head a voice
/// would have read it with — the same samples a voice at that rate heard, to
/// within the `f32` the arena is kept in — and reads that copy natively.
///
/// ⚠ **Only what plays untransposed reads the copy.** A transposed read goes
/// back to the arena as it was recorded, at the rate and the transposition
/// folded into one ratio — still ONE interpolation, which is this module
/// header's rule. ⚠ So the copy is extra memory, not a replacement: the
/// caller keeps both.
///
/// ⛔ **Not the audio thread**: it walks the whole arena through the kernel. A
/// `data` already at `rate`, or a `rate` that is not one, is `data` itself —
/// the same `Arc`, no copy.
#[must_use]
pub fn at_rate(data: &Arc<SampleData>, rate: f64) -> Arc<SampleData> {
    #[allow(clippy::float_cmp)]
    if !(rate.is_finite() && rate > 0.0) || data.source_rate == rate {
        return Arc::clone(data);
    }
    let ratio = data.source_rate / rate;
    #[allow(clippy::cast_precision_loss)]
    let length = data.frames() as f64;
    // ⚠ Every frame a voice at `rate` would read before running off the end:
    // the positions `n · ratio` under the arena's length.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (length / ratio).ceil().max(0.0) as usize;
    let mut lanes = [Vec::with_capacity(frames), Vec::with_capacity(frames)];
    for frame in 0..frames {
        #[allow(clippy::cast_precision_loss)]
        let position = frame as f64 * ratio;
        if position >= length {
            break;
        }
        let (left, right) = read_scaled_pair(&data.lanes[0], &data.lanes[1], position, ratio);
        #[allow(clippy::cast_possible_truncation)]
        let (left, right) = (left as f32, right as f32);
        lanes[0].push(left);
        lanes[1].push(right);
    }
    Arc::new(SampleData {
        lanes,
        source_rate: rate,
    })
}

/// ⛔ **How many taps the sampler's read head uses**, each side of centre.
///
/// ⚠ Sixteen, so thirty-two in total — the figure `Wavelyne Sampler`'s alias gate was
/// written against and the same one [`crate::delay::sinc_read`] uses. `Wavelyne Drum Sampler`
/// is specified at sixteen points; it gets thirty-two, because a second kernel
/// would be a second thing to be wrong.
/// ⚠ **The taps ARE the cost**, and it grows with the ratio: the kernel is
/// stretched by it, so a read two octaves up walks four times as many — up to
/// [`MAX_STRETCH`], and no further. Each tap is a weight read from [`KERNEL`]
/// through a cubic, which is why [`read_scaled_pair`] exists — a stereo read
/// solves the weights once for both lanes.
/// ⚠ **Public because a streaming caller has to size its read window.**
/// ▶ `wavelyne_app::playback` reads a span of a file and then walks it at a
/// rate; it needs this reach as a lead-in, and a second 16 written there
/// would be the same decision in two places with nothing holding them
/// together.
pub const HALF_TAPS: i64 = 16;

/// ⛔⛔ **THE MOST THE KERNEL IS STRETCHED — R2-3 (TASK-387).**
///
/// ▶ **The cost of a read had no bound.** The kernel is stretched by the ratio
/// so a read above 1:1 is band-limited to the output's band — and so its taps,
/// which ARE the cost, grew with it: measured on one voice's 128-frame block,
/// 87 µs at ×2, 737 at ×16, 2,779 at ×64 and 10,569 at ×256 — one voice, four
/// times the whole block. ×64 is a pad's Tune +24, its sweep +24 and a layer's
/// +24 together; ×256 the wheel's 96-semitone bound.
///
/// ⚠ **Sixteen: four octaves up, the furthest one control reaches** — a pad's
/// Tune with its sweep, a layer's Tune with a pad's, the wheel at ±48. There a
/// read walks 513 taps, about eight times a read at ×2 (65); it never walks
/// more.
///
/// ⛔ **What the cap costs, said: past ×16 a read ALIASES.** At ×r the kernel
/// should pass a source's content only below its band over r; capped, it
/// passes up to its band over sixteen, and what lies between folds back into
/// the output — at ×64, a 48 kHz source's 375 Hz to 1.5 kHz. Only stacked
/// transpositions reach it, where the sound is a squeal four octaves up and
/// a fold in it is the lesser fault than a block that never finishes.
/// ⚠ **At or under the cap nothing moved**: the stretch is the ratio's, to the
/// bit (`a_read_past_the_cap_is_the_read_at_the_cap`).
pub const MAX_STRETCH: f64 = 16.0;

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
/// `Wavelyne Granular Player` read both lanes of a note at one place, so the second solve was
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
    pub(crate) fn tap(self, index: i64) -> i64 {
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
/// either end that a single read answers — and a weight is only looked up for a
/// tap some lane can use.
///
/// ## ⛔⛔ TASK-380: what a read costs, and why it changed
///
/// ▶ **Every tap solved its own weight** — a `sin` and a Kaiser window's Bessel
/// series, thirty-three times a read at 1:1 and four times that two octaves up.
/// Measured before this change, one voice of the shared sampler pool took
/// **162 µs** of a 128-frame block at its own rate, 219 µs reading a 48 kHz file
/// at 44.1 kHz and 416 µs at +12 st: sixteen drum hits were the whole block, and
/// the drum machine merged in on top of it would have had the pool ten times
/// over budget. Two changes, and the band-limiting is untouched:
///
/// - **A whole frame at an unstretched rate is the frame.** Every other tap sits
///   at a whole distance, where the kernel is `sin(πk)/(πk)` = 0 (the solved head
///   found about 1e-17 there); the centre's weight is exactly one. That is every
///   drum hit at the session's own rate with no tune.
/// - **A weight is a function of `distance / stretch` alone** — the window is
///   stretched with the sinc — so one table ([`KERNEL`], solved at compile time)
///   serves every ratio, read through the cubic through its four nearest
///   entries.
///
/// ⚠ **What moved:** a read differs from the solved head by less than −120 dB
/// against full scale (`the_table_reads_as_the_solved_kernel`); each sampler's
/// output by the figures in TASK-380's Done block.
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
    // ⚠ Above 1:1 only (see `read_scaled`), and never past `MAX_STRETCH`.
    // ⚠ `max` then `min`, not `clamp`: `clamp` answers a NaN ratio with NaN,
    // and `max` answers it with 1:1, as this head always has.
    #[allow(clippy::manual_clamp)]
    let stretch = ratio.abs().max(1.0).min(MAX_STRETCH);
    #[allow(clippy::cast_possible_truncation)]
    let whole = position.floor() as i64;
    let fraction = position - position.floor();

    // ⛔ **The native-rate road** — see above. ⚠ Exact comparisons on purpose:
    // a position a hair off a whole frame is a fractional read and takes the
    // kernel, and a ratio a hair over one is a stretched one.
    #[allow(clippy::float_cmp)]
    if fraction == 0.0 && stretch == 1.0 {
        if let Ok(index) = usize::try_from(wrap.tap(whole)) {
            for (sum, lane) in sums.iter_mut().zip(lanes) {
                if let Some(sample) = lane.get(index) {
                    *sum = f64::from(*sample);
                }
            }
        }
        return sums;
    }

    let half = f64::from(HALF_TAPS as i32) * stretch;
    #[allow(clippy::cast_possible_truncation)]
    let reach = half.ceil() as i64;
    // ⚠ One division a read rather than two a tap.
    let shrink = 1.0 / stretch;

    // ⛔ **Every tap inside the arena and nothing to wrap**: the same sum with
    // no bound or wrap asked tap by tap — a one-shot's every read but its
    // first and last few. ⚠ The same arithmetic in the same order, so the same
    // answer to the bit (`a_read_inside_the_arena_is_the_read_at_its_edges`).
    if let (Wrap::None, Ok(first), Ok(last)) = (
        wrap,
        usize::try_from(whole - reach),
        usize::try_from(whole + reach),
    ) {
        if lanes.iter().all(|lane| last < lane.len()) {
            let windows = lanes.map(|lane| &lane[first..=last]);
            for (at, tap) in (-reach..=reach).enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let distance = tap as f64 - fraction;
                let weight = kernel_at((distance * shrink).abs()) * shrink;
                for (sum, window) in sums.iter_mut().zip(windows) {
                    *sum += f64::from(window[at]) * weight;
                }
            }
            return sums;
        }
    }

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
        // ⛔ The kernel at `distance / stretch`, scaled by `1 / stretch`: the
        // sinc of a lower cutoff at unity gain, its window stretched with it.
        let weight = kernel_at((distance * shrink).abs()) * shrink;
        for (sum, sample) in sums.iter_mut().zip(samples) {
            if let Some(sample) = sample {
                *sum += f64::from(*sample) * weight;
            }
        }
    }
    sums
}

/// ⛔ **How finely [`KERNEL`] is tabulated**: entries a frame of distance.
///
/// ⚠ 128, read through a cubic: a cubic's error goes as the step to the fourth
/// power, so a weight is within about 1e-8 of the solved one and a read within
/// −120 dB of full scale — and the table is 16 KB, which stays in cache.
const KERNEL_STEPS: usize = 128;

/// How many entries: the kernel at `(i − 1) / KERNEL_STEPS` for every `i`,
/// from one step before the centre to three past the window's edge, so a
/// four-entry read never leaves the table. ⚠ Three, not two: the number just
/// under the edge, times the steps and plus one, rounds UP to a whole entry
/// (`a_tap_a_hair_inside_the_window_reads_inside_the_table`).
#[allow(clippy::cast_sign_loss)]
const KERNEL_LEN: usize = HALF_TAPS as usize * KERNEL_STEPS + 4;

/// ⛔⛔ **THE KERNEL, SOLVED ONCE — AT COMPILE TIME.**
///
/// ▶ A `static` the compiler fills, rather than a table built at the first read:
/// the first read can be on the audio thread, where building it would allocate,
/// and a head that read one way before the table existed and another way after
/// would make two renders of one project differ. ⚠ So `sin` and `√` are written
/// here as `const fn`s ([`sin_pi`], [`sqrt`]); `std`'s are not `const`.
static KERNEL: [f64; KERNEL_LEN] = kernel_table();

/// Every entry of [`KERNEL`].
const fn kernel_table() -> [f64; KERNEL_LEN] {
    let mut table = [0.0; KERNEL_LEN];
    let mut i = 0;
    while i < KERNEL_LEN {
        #[allow(clippy::cast_precision_loss)]
        let at = (i as f64 - 1.0) / KERNEL_STEPS as f64;
        table[i] = kernel_solved(at);
        i += 1;
    }
    table
}

/// ⛔ **The kernel `u` frames from its centre, solved**: `sin(πu)/(πu)` under a
/// Kaiser window [`HALF_TAPS`] either side — both in stretched frames, which is
/// what lets one table serve every ratio.
const fn kernel_solved(u: f64) -> f64 {
    let u = if u < 0.0 { -u } else { u };
    #[allow(clippy::cast_precision_loss)]
    let half = HALF_TAPS as f64;
    if u >= half {
        return 0.0;
    }
    let position = u / half;
    let window = bessel_i0(SINC_BETA * sqrt(1.0 - position * position)) / WINDOW_NORM;
    let shape = if u < 1e-12 {
        1.0
    } else {
        sin_pi(u) / (core::f64::consts::PI * u)
    };
    shape * window
}

/// ⛔ **The kernel at `u` ≥ 0 frames from its centre**, read from [`KERNEL`]
/// through the cubic that passes its four nearest entries.
fn kernel_at(u: f64) -> f64 {
    if u >= f64::from(HALF_TAPS as i32) {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let x = u * KERNEL_STEPS as f64 + 1.0;
    // ⚠ `x` ≥ 1, so the entry before it is there; `u` is under the window's
    // edge, so the two after it are (see [`KERNEL_LEN`] for the rounding).
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let i = x as usize;
    #[allow(clippy::cast_precision_loss)]
    let t = x - i as f64;
    let (y0, y1, y2, y3) = (KERNEL[i - 1], KERNEL[i], KERNEL[i + 1], KERNEL[i + 2]);
    // ⚠ Lagrange through the entries at −1, 0, 1 and 2, read at `t`.
    let (up, down, two) = (t + 1.0, t - 1.0, t - 2.0);
    (y3 * up * t * down - y0 * t * down * two) / 6.0
        + (y1 * up * down * two - y2 * up * t * two) / 2.0
}

/// `sin(πu)` for `u` ≥ 0, as a `const fn`: folded into the first quarter turn,
/// then its Taylor series, exact to the last bit there in fourteen terms.
const fn sin_pi(u: f64) -> f64 {
    #[allow(clippy::cast_possible_truncation)]
    let turns = u as i64;
    #[allow(clippy::cast_precision_loss)]
    let mut rest = u - turns as f64;
    if rest > 0.5 {
        rest = 1.0 - rest;
    }
    let x = core::f64::consts::PI * rest;
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut k = 1;
    while k < 14 {
        #[allow(clippy::cast_precision_loss)]
        let divisor = ((2 * k) * (2 * k + 1)) as f64;
        term *= -x2 / divisor;
        sum += term;
        k += 1;
    }
    if turns % 2 == 1 {
        -sum
    } else {
        sum
    }
}

/// `√x` as a `const fn`: Newton's iteration from above, which falls to the root
/// and stops when it can fall no further.
const fn sqrt(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut root = if x > 1.0 { x } else { 1.0 };
    let mut k = 0;
    while k < 64 {
        let next = 0.5 * (root + x / root);
        if next >= root {
            break;
        }
        root = next;
        k += 1;
    }
    root
}

/// ⛔ **The window's denominator, `I₀(β)`, solved once**, at compile time by
/// the same [`bessel_i0`] the table's numerators use.
const WINDOW_NORM: f64 = bessel_i0(SINC_BETA);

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
        // ⛔⛔ THIS IS `Wavelyne Sampler`'S GATE, measured on the head rather than on the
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

    /// ⛔ **The head as it was before TASK-380**: every tap's weight solved — a
    /// `sin` and a Bessel series — on every read. Kept as the reference the
    /// table is held to, and the cost it is measured against.
    fn solved_read(source: &[f32], position: f64, ratio: f64) -> f64 {
        let stretch = ratio.abs().max(1.0);
        let half = f64::from(HALF_TAPS as i32) * stretch;
        #[allow(clippy::cast_possible_truncation)]
        let whole = position.floor() as i64;
        let fraction = position - position.floor();
        #[allow(clippy::cast_possible_truncation)]
        let reach = half.ceil() as i64;
        let mut sum = 0.0;
        for tap in -reach..=reach {
            let Some(sample) = usize::try_from(whole + tap)
                .ok()
                .and_then(|index| source.get(index))
            else {
                continue;
            };
            #[allow(clippy::cast_precision_loss)]
            let distance = tap as f64 - fraction;
            let scaled = distance / stretch;
            let x = core::f64::consts::PI * scaled;
            let shape = if scaled.abs() < 1e-12 {
                1.0
            } else {
                x.sin() / x
            };
            let window = if distance.abs() >= half {
                0.0
            } else {
                let position = distance / half;
                bessel_i0(SINC_BETA * (1.0 - position * position).max(0.0).sqrt())
                    / bessel_i0(SINC_BETA)
            };
            sum += f64::from(*sample) * shape * window / stretch;
        }
        sum
    }

    /// A full-scale source with something in every octave, so a weight wrong
    /// anywhere in the kernel shows.
    fn busy_lane(frames: usize) -> Vec<f32> {
        let mut x = 0x1357_9bdf_u32;
        (0..frames)
            .map(|n| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                #[allow(clippy::cast_precision_loss)]
                let noise = f64::from(x) / f64::from(u32::MAX) - 0.5;
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / 48_000.0;
                let tone = (core::f64::consts::TAU * 15_000.0 * at).sin();
                #[allow(clippy::cast_possible_truncation)]
                let value = (0.5 * noise + 0.5 * tone) as f32;
                value
            })
            .collect()
    }

    #[test]
    fn at_its_own_rate_a_whole_frame_reads_back_as_itself_to_the_bit() {
        // ⛔ **TASK-380's native-rate road.** A drum machine's own kits are
        // rendered at 48 kHz, so in a 48 kHz session every hit with no tune
        // reads whole frames at 1:1 — and there the band-limited kernel's only
        // non-zero tap is the centre, at a weight of exactly one. Solving the
        // other thirty-two to find each is `sin(πk)/(πk)` ≈ 1e-17 is the whole
        // cost of the read for nothing. ⚠ Slower than 1:1 too: the kernel is
        // not stretched there, so a whole frame is still the frame.
        let lane = busy_lane(4_096);
        for ratio in [1.0, 0.75] {
            for frame in 0..4_096 {
                #[allow(clippy::cast_precision_loss)]
                let read = read_scaled(&lane, frame as f64, ratio);
                assert_eq!(
                    read.to_bits(),
                    f64::from(lane[frame]).to_bits(),
                    "frame {frame} at {ratio}: {read} for {}",
                    lane[frame]
                );
            }
        }
    }

    #[test]
    #[ignore = "a clock-reading test, run alone after the lanes by scripts/cargo-test-parallel.mjs (ALONE_TESTS)"]
    fn a_read_costs_a_fraction_of_solving_its_kernel() {
        // ⛔⛔ **TASK-380: one sampler voice was 6 % of a 128-frame block.**
        // Measured before this change, the shared pool's voice took 162 µs a
        // block at its own rate, 219 µs reading a 48 kHz file at 44.1 kHz and
        // 416 µs at +12 st — sixteen drum hits were the whole block. Every tap
        // solved a `sin` and a Bessel series; a weight is a function of
        // `distance / stretch` alone, so one table serves every ratio.
        //
        // ⚠ Measured against the solved head in the same run, so a loaded
        // machine slows both and the ratio holds.
        // ⚠ **Interleaved, the fastest of nine, the cost of one read
        // compared.** One round a side read 5.7× once with the crate's other
        // tests on the cores (M4's close): one slow round of the cheap head
        // was the whole measurement. The cheap head reads as many more as it
        // should be cheaper, so both rounds take about as long.
        const SOLVED: u32 = 1_000;
        let lane = busy_lane(48_000);
        let time = |head: &dyn Fn(f64) -> f64, reads: u32| {
            let start = std::time::Instant::now();
            let mut sink = 0.0;
            for n in 0..reads {
                let at = 1_000.0 + f64::from(n) * 1.088_435;
                sink += head(at);
            }
            std::hint::black_box(sink);
            start.elapsed().as_secs_f64() / f64::from(reads)
        };
        // The cost of one read of `solved` and of `cheap`, each the fastest of
        // nine interleaved rounds, `cheap` reading `times` as many.
        let race = |solved: &dyn Fn(f64) -> f64, cheap: &dyn Fn(f64) -> f64, times: u32| {
            let (mut slow, mut fast) = (f64::INFINITY, f64::INFINITY);
            for _ in 0..9 {
                slow = slow.min(time(solved, SOLVED));
                fast = fast.min(time(cheap, SOLVED * times));
            }
            (slow, fast)
        };
        for ratio in [48_000.0 / 44_100.0, 2.0] {
            let (solved, tabled) = race(
                &|at| solved_read(&lane, at, ratio),
                &|at| read_scaled(&lane, at, ratio),
                6,
            );
            assert!(
                solved > 6.0 * tabled,
                "at {ratio}: the read takes {:.0} ns, the solved kernel {:.0} ns — not six times cheaper",
                tabled * 1e9,
                solved * 1e9
            );
        }
        let (solved, native) = race(
            &|at| solved_read(&lane, at.floor(), 1.0),
            &|at| read_scaled(&lane, at.floor(), 1.0),
            40,
        );
        assert!(
            solved > 40.0 * native,
            "a whole frame at 1:1 takes {:.0} ns, the solved kernel {:.0} ns",
            native * 1e9,
            solved * 1e9
        );
    }

    #[test]
    fn a_read_past_the_cap_is_the_read_at_the_cap() {
        // ⛔⛔ **R2-3 (TASK-387): the kernel's reach grew with the ratio, and so
        // did its cost — without a bound.** ×64 was 2,779 µs of one voice's
        // 128-frame block and ×256 was 10,569: one voice, four times the whole
        // block. ⚠ Past the cap the kernel is the cap's — a read is a function
        // of the position and the STRETCH alone — and at or under it nothing
        // moved, which is what the bound buys without touching a sound below
        // it.
        let lane = busy_lane(48_000);
        for n in 0..200 {
            #[allow(clippy::cast_precision_loss)]
            let at = 20_000.0 + n as f64 * 3.77;
            let capped = read_scaled(&lane, at, 16.0);
            // ⚠ And a ratio that is not a number reads at 1:1, as it always
            // did — what the cap's `max`-then-`min` (not `clamp`) keeps.
            assert_eq!(
                read_scaled(&lane, at, f64::NAN).to_bits(),
                read_scaled(&lane, at, 1.0).to_bits()
            );
            for ratio in [17.0, 64.0, 256.0, 1.0e6] {
                assert_eq!(
                    read_scaled(&lane, at, ratio).to_bits(),
                    capped.to_bits(),
                    "at {at}, ×{ratio} did not read with the ×16 kernel"
                );
            }
        }
    }

    #[test]
    #[ignore = "a clock-reading test, run alone after the lanes by scripts/cargo-test-parallel.mjs (ALONE_TESTS)"]
    fn a_read_costs_at_most_its_capped_kernel() {
        // ⛔ **R2-3's cost, measured.** ×2 walks 65 taps and the cap 513, so a
        // read at ×256 — the 96-st bound — costs at most about eight reads at
        // ×2; ten leaves a loaded machine its jitter and still fails the
        // uncapped head by an order of magnitude (it walked 8,193).
        // ⚠ Interleaved and the fastest of 25 taken, so a machine busy for a
        // moment slows one round rather than one side.
        // ⚠ **Rounds of the same length, the cost of one read compared.** With
        // 2,000 reads a side, a ×2 round was a tenth of a millisecond and a
        // ×256 round a whole one, and the short round finds a quiet moment
        // among the suite's other tests far more often than the long one: it
        // read 10.9–16.1× in the crate's own suite (M4's close) and passed
        // alone. ×2 now reads eight times as many, so both rounds take as long;
        // the bound is unchanged.
        const READS: u32 = 2_000;
        const TWO_READS: u32 = 8 * READS;
        let lane = busy_lane(48_000);
        let time = |ratio: f64, reads: u32| {
            let start = std::time::Instant::now();
            let mut sink = 0.0;
            for n in 0..reads {
                let at = 20_000.0 + f64::from(n) * 0.37;
                sink += read_scaled(&lane, at, ratio);
            }
            std::hint::black_box(sink);
            start.elapsed().as_secs_f64() / f64::from(reads)
        };
        let (mut two, mut top) = (f64::INFINITY, f64::INFINITY);
        for _ in 0..25 {
            two = two.min(time(2.0, TWO_READS));
            top = top.min(time(256.0, READS));
        }
        assert!(
            top < 10.0 * two,
            "a read at ×256 costs {:.1}× one at ×2",
            top / two
        );
    }

    #[test]
    fn a_sound_at_another_rate_is_what_a_voice_there_would_read() {
        // ⛔ R2-1 (TASK-387): the copy an untransposed hit reads natively is
        // the read a voice at that rate made, frame for frame — the same head,
        // at the same positions — kept in the arena's `f32`; and a sound
        // already at the rate is itself, not a copy.
        let data = Arc::new(SampleData::from_lanes(
            busy_lane(9_600),
            busy_lane(9_601)[1..].to_vec(),
            48_000.0,
        ));
        assert!(Arc::ptr_eq(&at_rate(&data, 48_000.0), &data));
        assert!(Arc::ptr_eq(&at_rate(&data, f64::NAN), &data));
        let copy = at_rate(&data, 44_100.0);
        assert!((copy.source_rate() - 44_100.0).abs() < f64::EPSILON);
        let ratio = 48_000.0 / 44_100.0;
        // ⚠ Every position under the arena's length, and no more.
        #[allow(clippy::cast_precision_loss)]
        let (last, next) = (
            (copy.frames() - 1) as f64 * ratio,
            copy.frames() as f64 * ratio,
        );
        assert!(
            last < 9_600.0 && next >= 9_600.0,
            "{} frames",
            copy.frames()
        );
        for frame in [0_usize, 1, 17, 4_000, 8_819] {
            #[allow(clippy::cast_precision_loss)]
            let (left, right) =
                read_scaled_pair(data.lane(0), data.lane(1), frame as f64 * ratio, ratio);
            #[allow(clippy::cast_possible_truncation)]
            let (left, right) = (left as f32, right as f32);
            assert_eq!(
                copy.lane(0)[frame].to_bits(),
                left.to_bits(),
                "left {frame}"
            );
            assert_eq!(
                copy.lane(1)[frame].to_bits(),
                right.to_bits(),
                "right {frame}"
            );
        }
        // ⚠ And a tone is the same tone at the new rate, at its own level.
        let sine = Arc::new(tone(1_000.0, 48_000, 48_000.0));
        let down = at_rate(&sine, 44_100.0);
        let lane: Vec<f64> = down.lane(0)[4_410..39_690]
            .iter()
            .map(|s| f64::from(*s))
            .collect();
        let level = crate::level::to_db(crate::testing::magnitude_at(&lane, 1_000.0, 44_100.0));
        assert!(level.abs() < 0.01, "1 kHz came through at {level:.3} dB");
    }

    #[test]
    fn a_file_whose_samples_are_not_numbers_loads_them_as_silence() {
        // ⛔ **Pre-existing, reachable since TASK-380D carried a producer's own
        // files to the samplers**: a float WAV holding NaN or ±∞ played them
        // straight into the mix, and one NaN in a filter's state is a voice
        // that answers NaN until it is rebuilt. ⚠ At load, off the thread,
        // once: every read head trusts its arena.
        let data = SampleData::from_interleaved(
            &[
                f32::NAN,
                0.5,
                f32::INFINITY,
                f32::NEG_INFINITY,
                -0.25,
                f32::NAN,
            ],
            2,
            48_000.0,
        );
        assert_eq!(data.lane(0), &[0.0, 0.0, -0.25]);
        assert_eq!(data.lane(1), &[0.5, 0.0, 0.0]);
        let planar =
            SampleData::from_lanes(vec![f32::NAN, 1.0], vec![0.75, f32::INFINITY], 48_000.0);
        assert_eq!(planar.lane(0), &[0.0, 1.0]);
        assert_eq!(planar.lane(1), &[0.75, 0.0]);
    }

    #[test]
    fn a_read_inside_the_arena_is_the_read_at_its_edges() {
        // ⚠ A read whose taps are all inside the arena takes a road with no
        // per-tap bounds or wrap; it must be the same read, to the bit, as the
        // one that checks every tap — a loop whose taps never wrap is that.
        let lane = busy_lane(8_000);
        let never = Wrap::Forward {
            from: 0,
            to: 8_000,
            lapped: false,
        };
        for ratio in [0.5, 44_100.0 / 48_000.0, 48_000.0 / 44_100.0, 2.0, 4.0] {
            for n in 0..500 {
                #[allow(clippy::cast_precision_loss)]
                let at = 1_000.0 + n as f64 * 7.37;
                let inside = read_scaled_pair(&lane, &lane, at, ratio);
                let checked = read_scaled_pair_wrapped(&lane, &lane, at, ratio, never);
                assert_eq!(inside.0.to_bits(), checked.0.to_bits(), "{at} at {ratio}");
            }
        }
    }

    #[test]
    fn a_tap_a_hair_inside_the_window_reads_inside_the_table() {
        // ⛔ **Found by reading a 48 kHz file at 44.1 kHz**: a tap a rounding
        // error under the window's edge landed on the table's last entry plus
        // two, one past its end. ⚠ The kernel there is all but zero; what is
        // asserted is that reading it is a number, not a panic on the thread.
        let edge = f64::from(HALF_TAPS as i32);
        // ⚠ The number just under the edge: times the steps and plus one, it
        // rounds UP to a whole entry.
        let under = f64::from_bits(edge.to_bits() - 1);
        for u in [under, edge - 1e-13, edge - 1e-9] {
            assert!(kernel_at(u).abs() < 1e-6, "at {u}: {}", kernel_at(u));
        }
    }

    #[test]
    fn the_table_reads_as_the_solved_kernel() {
        // ⛔ **How far the table moved the head**, held: a full-scale source
        // with content up to 15 kHz, read at every ratio a sampler uses, at
        // fractional positions. ⚠ The figure is the worst sample of all of
        // them, against full scale.
        let lane = busy_lane(48_000);
        let mut worst: f64 = 0.0;
        for ratio in [
            0.5,
            44_100.0 / 48_000.0,
            1.0,
            48_000.0 / 44_100.0,
            1.5,
            2.0,
            4.0,
        ] {
            for n in 0..4_000 {
                #[allow(clippy::cast_precision_loss)]
                let at = 2_000.0 + n as f64 * ratio + 0.371;
                worst = worst
                    .max((read_scaled(&lane, at, ratio) - solved_read(&lane, at, ratio)).abs());
            }
        }
        let db = crate::level::to_db(worst);
        assert!(db < -120.0, "the table moved a read by {db:.1} dBFS");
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
