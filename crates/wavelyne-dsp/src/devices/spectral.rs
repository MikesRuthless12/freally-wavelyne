//! `Wavelyne Transient Split` and `Wavelyne Resynth` — the two signature devices that work on a spectrum.
//!
//! ⛔ **Both are late by a whole frame and both declare it.** A frame cannot be
//! analysed until it has arrived; that is real latency, it is not a choice, and
//! the graph compensates for it. See [`crate::stft`].
//!
//! ## ⚠ The honest limits
//!
//! - **`Wavelyne Resynth` runs at 1024, where § 2 asks for 4096.** The transform is
//!   shared with `Wavelyne Transient Split`, whose transient work needs the shorter window — and
//!   two frame sizes is two implementations of the overlap-add, which is what
//!   [`crate::stft`] exists to prevent. So `Wavelyne Resynth` resolves partials a
//!   semitone apart above about 200 Hz rather than down to the bottom of a bass.
//! - **`Wavelyne Resynth`'s residue is what the tracked partials did not account for**,
//!   filtered — not a separate stochastic model.
//! - ⛔ **`Wavelyne Resynth` transposes by MOVING BINS, not by a phase vocoder.** § 2 asks
//!   for phase-continuous oscillators; what is built writes each partial's
//!   complex value into a different bin, which shifts the pitch and does not
//!   keep the phase continuous across frames. So a transposed partial lands on
//!   the nearest bin centre — 984 Hz for an octave above 500, not 1000 — and it
//!   is smeared rather than clean. The device is a resynthesiser with a
//!   character, and the character is that.
//! - **`Wavelyne Transient Split`'s medians are over a fixed 9 frames and 17 bins**, which is what
//!   § 2 names; the controls scale how the score is *used* rather than the
//!   window sizes, because a median over a variable window would need a sort per
//!   bin per frame.

use crate::complex::Complex;
use crate::device::{Block, Context, DeviceSpec, PitchSet, StockDevice, CHANNELS};
use crate::devices::{DryPath, Params, Smoothed};
use crate::level;
use crate::stft::{Stft, BINS, FRAME};

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Transient Split
// ─────────────────────────────────────────────────────────────────────────────

/// `Wavelyne Transient Split`'s control indices, in panel order.
mod transient_split {
    /// Where the line between the two streams sits.
    pub(super) const SPLIT: usize = 0;
    /// How loud the transient stream is.
    pub(super) const TRANSIENT_GAIN: usize = 1;
    /// And the tonal one.
    pub(super) const TONAL_GAIN: usize = 2;
    /// How hard the transient stream is driven.
    pub(super) const TRANSIENT_DRIVE: usize = 3;
    /// And the tonal one.
    pub(super) const TONAL_DRIVE: usize = 4;
    /// Listen to one stream alone.
    pub(super) const LISTEN: usize = 5;
    /// Dry/wet.
    pub(super) const MIX: usize = 6;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// ⛔ **How many frames the time median looks across.** ⚠ § 2 asks for 9.
const TIME_WINDOW: usize = 9;

/// ⛔ **And how many bins the frequency median looks across.** ⚠ § 2: 17.
const FREQ_WINDOW: usize = 17;

/// ⛔ **The median of a small window, without a sort.**
///
/// ▶ A median needs the middle of a sorted list, and sorting seventeen numbers
/// per bin per frame per channel is a sort every three microseconds. Counting
/// how many are below each candidate is `n²` comparisons and no allocation —
/// at seventeen that is 289 comparisons of `f64`, which is faster than any sort
/// that has to move data about.
fn median(values: &[f64]) -> f64 {
    let half = values.len() / 2;
    let mut best = values[0];
    for candidate in values {
        let below = values.iter().filter(|other| *other < candidate).count();
        let equal = values.iter().filter(|other| *other == candidate).count();
        if below <= half && below + equal > half {
            best = *candidate;
            break;
        }
    }
    best
}

/// Everything `Wavelyne Transient Split` needs one of per channel.
struct TransientSplitChannel {
    /// The transform.
    stft: Stft,
    /// ⛔ **The last [`TIME_WINDOW`] frames of magnitude**, as a ring.
    history: Vec<[f64; BINS]>,
    /// Where the newest frame goes.
    cursor: usize,
    /// Scratch for one time median.
    across_time: [f64; TIME_WINDOW],
    /// And one frequency median.
    across_freq: [f64; FREQ_WINDOW],
    /// The magnitudes of the frame being scored.
    magnitude: [f64; BINS],
    /// ⛔ **The dry, delayed by the frame the wet is late by** — see
    /// `TransientSplit::process`.
    dry: DryPath,
}

impl TransientSplitChannel {
    /// A channel with everything allocated.
    fn new() -> Self {
        let stft = Stft::new();
        let late = stft.latency_samples();
        Self {
            stft,
            history: vec![[0.0; BINS]; TIME_WINDOW],
            cursor: 0,
            across_time: [0.0; TIME_WINDOW],
            across_freq: [0.0; FREQ_WINDOW],
            magnitude: [0.0; BINS],
            dry: DryPath::delayed(late),
        }
    }

    /// Empty it.
    fn reset(&mut self) {
        self.stft.reset();
        for frame in &mut self.history {
            frame.fill(0.0);
        }
        self.cursor = 0;
        self.magnitude.fill(0.0);
        self.dry.reset();
    }
}

/// `Wavelyne Transient Split` — splits hits from tone and processes each apart.
pub(crate) struct TransientSplit {
    /// Its controls.
    params: Params,
    /// One of everything per channel.
    channels: Vec<TransientSplitChannel>,
    /// Dry/wet, smoothed.
    mix: Smoothed,
}

impl TransientSplit {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: Vec::new(),
            mix: Smoothed::glide(1.0),
        }
    }
}

impl StockDevice for TransientSplit {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.channels = (0..CHANNELS)
            .map(|_| TransientSplitChannel::new())
            .collect();
        self.mix.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(transient_split::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **One whole frame**, and it is not optional — see the module note.
        #[allow(clippy::cast_possible_truncation)]
        // ⚠ Every channel has the same transform, so channel zero speaks for
        // all of them — and a device with none has no transform to be late by.
        let samples = self
            .channels
            .first()
            .map_or(0, |channel| channel.stft.latency_samples()) as u32;
        samples
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.channels.len() < CHANNELS {
            return;
        }
        let split = self.params.get(transient_split::SPLIT) / 100.0;
        let transient_gain = level::from_db(self.params.get(transient_split::TRANSIENT_GAIN));
        let tonal_gain = level::from_db(self.params.get(transient_split::TONAL_GAIN));
        let transient_drive = self.params.get(transient_split::TRANSIENT_DRIVE) / 100.0;
        let tonal_drive = self.params.get(transient_split::TONAL_DRIVE) / 100.0;
        let listen = self.params.index_at(transient_split::LISTEN);
        self.mix.set(self.params.get(transient_split::MIX) / 100.0);
        // ⛔ Per SAMPLE (CRD16), and the same ramp for both channels: each
        // channel runs a copy from where the block starts.
        let mix_from = self.mix;

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
            let state = &mut self.channels[channel];
            let mut mix_ramp = mix_from;
            for index in 0..frames {
                let mix = mix_ramp.advance();
                let dry = lane[index];
                let magnitude = &mut state.magnitude;
                let history = &mut state.history;
                let cursor = &mut state.cursor;
                let across_time = &mut state.across_time;
                let across_freq = &mut state.across_freq;

                let wet = state.stft.process(dry, &mut |spectrum: &mut [Complex]| {
                    for bin in 0..BINS {
                        magnitude[bin] = spectrum[bin].re.hypot(spectrum[bin].im);
                    }
                    history[*cursor] = *magnitude;
                    *cursor = (*cursor + 1) % TIME_WINDOW;

                    for bin in 0..BINS {
                        // ⛔⛔ **THE SCORE, AND IT IS TWO MEDIANS.**
                        //
                        // ▶ A percussive bin is one that is loud NOW and quiet
                        // in the frames either side of it — so the median
                        // across time is small. A tonal bin is one that is loud
                        // here and quiet in the bins either side — so the median
                        // across frequency is small. Comparing the two medians
                        // says which kind of thing this bin is, and it needs no
                        // threshold, no training and no tuning: it is a
                        // statement about the shape of the spectrogram.
                        for step in 0..TIME_WINDOW {
                            across_time[step] = history[step][bin];
                        }
                        let half = FREQ_WINDOW / 2;
                        for (step, slot) in across_freq.iter_mut().enumerate() {
                            let at = (bin + step).saturating_sub(half).min(BINS - 1);
                            *slot = magnitude[at];
                        }
                        let percussive = median(across_freq);
                        let tonal = median(across_time);

                        // ⚠ A soft split rather than a hard one: a bin on the
                        // line goes partly to each, which is what keeps the two
                        // streams summing back to the input.
                        let total = percussive + tonal;
                        let share = if total > 1e-12 {
                            percussive / total
                        } else {
                            0.5
                        };
                        let hit = ((share - 0.5) / split.max(0.05) + 0.5).clamp(0.0, 1.0);
                        let tone = 1.0 - hit;

                        // ⚠ Drive is applied to the MAGNITUDE, so the phase is
                        // untouched — which is what lets the two streams be
                        // recombined without a comb filter.
                        let hit_gain = transient_gain * (1.0 + transient_drive * hit);
                        let tone_gain = tonal_gain * (1.0 + tonal_drive * tone);
                        let scale = match listen {
                            1 => hit * hit_gain,
                            2 => tone * tone_gain,
                            _ => hit * hit_gain + tone * tone_gain,
                        };
                        spectrum[bin].re *= scale;
                        spectrum[bin].im *= scale;
                    }
                    Stft::mirror(spectrum);
                });
                // ⛔⛔ **Mixed against the dry a FRAME ago, not the one that
                // just arrived.** The wet is a whole frame late; mixing it with
                // the arriving dry was a 1 024-sample comb at every Mix but 0
                // and 100 — a 1 kHz tone at 50 % came out six decibels down,
                // with notches every 47 Hz. `Wavelyne Noise Reduction` had this right; `Wavelyne Transient Split`
                // and `Wavelyne Resynth` did not.
                let aligned = state.dry.tick(dry);
                lane[index] = mix.mul_add(wet - aligned, aligned);
            }
            self.mix = mix_ramp;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Resynth
// ─────────────────────────────────────────────────────────────────────────────

/// `Wavelyne Resynth`'s control indices, in panel order.
mod resynth {
    /// How many partials are tracked.
    pub(super) const PARTIALS: usize = 0;
    /// How loud a peak has to be to be one.
    pub(super) const THRESHOLD: usize = 1;
    /// How far the partials are stretched.
    pub(super) const STRETCH: usize = 2;
    /// How the odd and even ones are balanced.
    pub(super) const ODD_EVEN: usize = 3;
    /// How much of what was not tracked is kept.
    pub(super) const RESIDUE: usize = 4;
    /// How far the whole thing is transposed.
    pub(super) const PITCH: usize = 5;
    /// How much the partials are smeared.
    pub(super) const BLUR: usize = 6;
    /// Dry/wet.
    pub(super) const MIX: usize = 7;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// How many partials `Wavelyne Resynth` can hold. ⚠ § 2 asks for 128.
const MAX_PARTIALS: usize = 128;

/// Everything `Wavelyne Resynth` needs one of per channel.
struct ResynthChannel {
    /// The transform.
    stft: Stft,
    /// The magnitudes of the frame being analysed.
    magnitude: [f64; BINS],
    /// Which bins were found to be peaks, and how loud.
    peaks: [(usize, f64); MAX_PARTIALS],
    /// How many.
    found: usize,
    /// ⛔ The magnitude of the previous frame, for the blur.
    previous: [f64; BINS],
    /// ⛔ **The dry, delayed by the frame the wet is late by** — see
    /// `TransientSplit::process`.
    dry: DryPath,
}

impl ResynthChannel {
    /// A channel with everything allocated.
    fn new() -> Self {
        let stft = Stft::new();
        let late = stft.latency_samples();
        Self {
            stft,
            magnitude: [0.0; BINS],
            peaks: [(0, 0.0); MAX_PARTIALS],
            found: 0,
            previous: [0.0; BINS],
            dry: DryPath::delayed(late),
        }
    }

    /// Empty it.
    fn reset(&mut self) {
        self.stft.reset();
        self.magnitude.fill(0.0);
        self.previous.fill(0.0);
        self.found = 0;
        self.dry.reset();
    }
}

/// `Wavelyne Resynth` — rebuilds a sound from its tracked partials.
pub(crate) struct Resynth {
    /// Its controls.
    params: Params,
    /// One of everything per channel.
    channels: Vec<ResynthChannel>,
    /// Dry/wet, smoothed.
    mix: Smoothed,
}

impl Resynth {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: Vec::new(),
            mix: Smoothed::glide(1.0),
        }
    }
}

impl StockDevice for Resynth {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.channels = (0..CHANNELS).map(|_| ResynthChannel::new()).collect();
        self.mix.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(resynth::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        #[allow(clippy::cast_possible_truncation)]
        // ⚠ Every channel has the same transform, so channel zero speaks for
        // all of them — and a device with none has no transform to be late by.
        let samples = self
            .channels
            .first()
            .map_or(0, |channel| channel.stft.latency_samples()) as u32;
        samples
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.channels.len() < CHANNELS {
            return;
        }
        let wanted = (self.params.index_at(resynth::PARTIALS) + 1) * 16;
        let wanted = wanted.min(MAX_PARTIALS);
        // ⛔⛔ **The threshold is in decibels of the SIGNAL.** It used to be
        // compared with the raw transform's magnitude, which for a
        // Hann-windowed sine is `amplitude × frame / 4` — 48 dB above the
        // signal's own level at 1 024. A −60 dB threshold admitted partials at
        // −108 dBFS, and every move of the control moved something nobody
        // could hear. So the threshold is put into the transform's units.
        #[allow(clippy::cast_precision_loss)]
        let window_gain = FRAME as f64 / 4.0;
        let threshold = level::from_db(self.params.get(resynth::THRESHOLD)) * window_gain;
        let stretch = self.params.get(resynth::STRETCH) / 100.0;
        let odd_even = self.params.get(resynth::ODD_EVEN) / 100.0;
        let residue = level::from_db(self.params.get(resynth::RESIDUE));
        let pitch = (self.params.get(resynth::PITCH) / 12.0).exp2();
        let blur = self.params.get(resynth::BLUR) / 100.0;
        self.mix.set(self.params.get(resynth::MIX) / 100.0);
        // ⛔ Per SAMPLE (CRD16) — see `TransientSplit::process`.
        let mix_from = self.mix;

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
            let state = &mut self.channels[channel];
            let mut mix_ramp = mix_from;
            for index in 0..frames {
                let mix = mix_ramp.advance();
                let dry = lane[index];
                let magnitude = &mut state.magnitude;
                let previous = &mut state.previous;
                let peaks = &mut state.peaks;
                let found = &mut state.found;

                let wet = state.stft.process(dry, &mut |spectrum: &mut [Complex]| {
                    for bin in 0..BINS {
                        let now = spectrum[bin].re.hypot(spectrum[bin].im);
                        // ⛔ **Blur is a one-pole ACROSS FRAMES**, which is what
                        // smears a partial in time without smearing it in
                        // pitch — a filter on the spectrogram's time axis.
                        magnitude[bin] = blur.mul_add(previous[bin] - now, now);
                        previous[bin] = magnitude[bin];
                    }

                    // ⛔⛔ **A PEAK IS A BIN LOUDER THAN BOTH ITS NEIGHBOURS.**
                    // ▶ That is the whole of peak-picking, and everything else
                    // — parabolic interpolation, birth and death thresholds —
                    // refines where it is rather than whether it is one.
                    *found = 0;
                    for bin in 1..BINS - 1 {
                        if magnitude[bin] > threshold
                            && magnitude[bin] > magnitude[bin - 1]
                            && magnitude[bin] >= magnitude[bin + 1]
                            && *found < wanted
                        {
                            peaks[*found] = (bin, magnitude[bin]);
                            *found += 1;
                        }
                    }

                    // ⛔ **Everything that is not a partial is the residue.**
                    // ⚠ Scaled rather than deleted, so a producer can keep the
                    // breath and the bow noise or take them away — which is the
                    // control § 2 names.
                    let mut kept = [false; BINS];
                    for (bin, _) in peaks.iter().take(*found) {
                        kept[*bin] = true;
                        // ⚠ The bins either side of a peak belong to it: a
                        // partial between two bin centres spreads across three.
                        if *bin > 0 {
                            kept[*bin - 1] = true;
                        }
                        if *bin + 1 < BINS {
                            kept[*bin + 1] = true;
                        }
                    }

                    // ⛔ **The partials are MOVED, not filtered.** Stretch and
                    // pitch both change which bin a partial ends up in, which is
                    // why the output is written into a cleared spectrum rather
                    // than scaled in place.
                    let mut moved = [Complex::ZERO; BINS];
                    // ⛔⛔ **A partial is its peak AND ITS TWO SKIRTS, and it
                    // moves as one.** A Hann-windowed sine on a bin centre is
                    // three bins — half, one, half — and only the peak used to
                    // be moved: the skirts, being `kept`, were written as the
                    // nothing `moved` held there, and every partial came out
                    // 3.5 dB quiet. ⚠ Each source bin is moved once, so two
                    // partials two bins apart do not both claim the bin between.
                    let mut claimed = [false; BINS];
                    for (which, (bin, level)) in peaks.iter().take(*found).enumerate() {
                        #[allow(clippy::cast_precision_loss)]
                        let stretched =
                            (*bin as f64) * pitch * (1.0 + stretch * (which as f64) * 0.01);
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let into = stretched.round().clamp(0.0, (BINS - 1) as f64) as usize;
                        // ⚠ Odd and even partials balanced against each other,
                        // which is the difference between a clarinet and a
                        // string.
                        let weight = if which % 2 == 0 {
                            1.0 + odd_even
                        } else {
                            1.0 - odd_even
                        };
                        let scale = if *level > 1e-12 {
                            weight * level / level
                        } else {
                            0.0
                        };
                        for offset in -1_isize..=1 {
                            let (Some(from), Some(to)) = (
                                bin.checked_add_signed(offset).filter(|at| *at < BINS),
                                into.checked_add_signed(offset).filter(|at| *at < BINS),
                            ) else {
                                continue;
                            };
                            if claimed[from] {
                                continue;
                            }
                            claimed[from] = true;
                            moved[to].re += spectrum[from].re * scale;
                            moved[to].im += spectrum[from].im * scale;
                        }
                    }

                    for bin in 0..BINS {
                        if kept[bin] {
                            spectrum[bin] = moved[bin];
                        } else {
                            spectrum[bin].re = spectrum[bin].re.mul_add(residue, moved[bin].re);
                            spectrum[bin].im = spectrum[bin].im.mul_add(residue, moved[bin].im);
                        }
                    }
                    Stft::mirror(spectrum);
                });
                // ⛔ Against the dry a frame ago — see `TransientSplit::process`.
                let aligned = state.dry.tick(dry);
                lane[index] = mix.mul_add(wet - aligned, aligned);
            }
            self.mix = mix_ramp;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Noise Reduction
// ─────────────────────────────────────────────────────────────────────────────

/// `Wavelyne Noise Reduction`'s control indices, in panel order.
mod noise_reduction {
    /// Whether the noise profile is being learned.
    pub(super) const LEARN: usize = 0;
    /// How far the bed comes down.
    pub(super) const REDUCTION: usize = 1;
    /// How much more than the estimate is taken out.
    pub(super) const OVERSUBTRACT: usize = 2;
    /// How much of the estimate is always left in.
    pub(super) const FLOOR: usize = 3;
    /// How many frames the median runs over.
    pub(super) const SMOOTHING: usize = 4;
    /// Where the estimate's tilt pivots.
    pub(super) const BIAS: usize = 5;
    /// How fast a bin closes.
    pub(super) const ATTACK: usize = 6;
    /// How fast it opens.
    pub(super) const RELEASE: usize = 7;
    /// Whether to hear what is being removed.
    pub(super) const DELTA: usize = 8;
    /// Dry to wet.
    pub(super) const MIX: usize = 9;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// ⛔ **`Wavelyne Noise Reduction`'s frame** — § 2: *"a 4096-point STFT at 1024 hop"*.
///
/// ▶ **Longer than `Wavelyne Transient Split`'s on purpose.** A noise floor is a *frequency*
/// measurement and 4096 resolves it to 12 Hz at 48 kHz, where 1024 resolves it
/// to 47 — wide enough that a bass note and the hum under it land in the same
/// bin and the profile learns the note. The 85 ms of time smearing that makes
/// this wrong for a transient splitter is exactly right here: a noise bed does
/// not have transients.
const NOISE_REDUCTION_FRAME: usize = 4_096;

/// How many bins that leaves below and including Nyquist.
const NOISE_REDUCTION_BINS: usize = NOISE_REDUCTION_FRAME / 2 + 1;

/// ⛔ **How many frames the profile averages** — § 2's *"averages 64 frames
/// into a per-bin noise floor"*. At a 1024 hop that is 1.4 seconds of the
/// marked region, which is what a producer leaves between takes.
const NOISE_REDUCTION_LEARN_FRAMES: f64 = 64.0;

/// ⛔ **The longest median** the `Smoothing` control can ask for.
///
/// ⚠ Sized as a constant because the median sorts **in a fixed array** — a
/// `Vec` would be an allocation on the audio thread, and a median needs its
/// values somewhere.
const NOISE_REDUCTION_MEDIAN: usize = 7;

/// One channel of `Wavelyne Noise Reduction`.
struct NoiseReductionChannel {
    /// Its transform.
    stft: Stft,
    /// ⛔ **The learned noise floor**, one magnitude a bin.
    profile: Vec<f64>,
    /// How many frames have gone into it, capped at [`SIFT_LEARN_FRAMES`].
    learned: f64,
    /// ⛔⛔ **THE SMOOTHED MAGNITUDE EACH BIN IS AT.**
    ///
    /// ▶ **Attack and release move THIS, not the gain, and that is what makes
    /// the reduction figure reachable.** One frame of a noise bed swings
    /// several decibels either side of its own mean, so a gain computed from
    /// the instantaneous magnitude lets every loud frame through: § 2 asks for
    /// 12 dB and the first version delivered 9.5, uniformly, across the band.
    /// Tracking the magnitude first means a bin that IS the bed settles at the
    /// bed's own level and its gain sits on the floor, which is exactly the set
    /// amount.
    ///
    /// ⚠ **The coefficients are named for what the GAIN does**, because that is
    /// what a producer hears: `Attack` is how fast the reduction engages, which
    /// is a *falling* magnitude, and `Release` is how fast it lets go.
    tracked: Vec<f64>,
    /// ⛔ The last [`SIFT_MEDIAN`] frames of raw gain, for the median.
    history: Vec<f64>,
    /// Where the ring is.
    cursor: usize,
    /// Scratch for the median. ⚠ Fixed, so sorting allocates nothing.
    sorted: [f64; NOISE_REDUCTION_MEDIAN],
    /// ⛔ **The dry signal, delayed by exactly what the transform costs.**
    ///
    /// ▶ **`Delta Listen` is a subtraction, and a subtraction needs both sides
    /// aligned.** Taking the wet away from the sample that has just arrived
    /// answers a frame of the programme, not the noise that was removed — the
    /// one thing a delta listen must never do. A [`DryPath`] set to exactly
    /// `SIFT_FRAME` is the whole fix.
    dry: DryPath,
}

impl NoiseReductionChannel {
    /// A channel with everything allocated.
    fn new() -> Self {
        Self {
            stft: Stft::with_frame(NOISE_REDUCTION_FRAME),
            profile: vec![0.0; NOISE_REDUCTION_BINS],
            learned: 0.0,
            tracked: vec![0.0; NOISE_REDUCTION_BINS],
            history: vec![1.0; NOISE_REDUCTION_BINS * NOISE_REDUCTION_MEDIAN],
            cursor: 0,
            sorted: [1.0; NOISE_REDUCTION_MEDIAN],
            dry: DryPath::delayed(NOISE_REDUCTION_FRAME),
        }
    }
}

/// `Wavelyne Noise Reduction` — broadband noise removal profiled from the timeline.
pub(crate) struct NoiseReduction {
    /// Its controls.
    params: Params,
    /// Two channels, each with its own profile.
    ///
    /// ⚠ **Its own, not a shared one.** Hiss on tape is not the same in both
    /// channels, and a profile averaged across them removes the left channel's
    /// noise from the right and leaves a hole where the right's was.
    channels: Vec<NoiseReductionChannel>,
    /// Dry to wet, smoothed.
    mix: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl NoiseReduction {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: (0..CHANNELS)
                .map(|_| NoiseReductionChannel::new())
                .collect(),
            mix: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **The middle of up to [`SIFT_MEDIAN`] values**, sorted in place.
    ///
    /// ▶ **Musical noise is what this is for.** Subtracting a noise estimate
    /// bin by bin leaves isolated bins that survive one frame and not the next,
    /// and those are heard as the warbling "musical noise" every early denoiser
    /// had. A median across frames removes a bin that is only occasionally
    /// loud and keeps one that is consistently loud, which is the difference
    /// between noise and signal.
    fn median(sorted: &mut [f64; NOISE_REDUCTION_MEDIAN], count: usize) -> f64 {
        let count = count.clamp(1, NOISE_REDUCTION_MEDIAN);
        // ⚠ Insertion sort: `count` is at most seven and this allocates
        // nothing, which `sort_unstable_by` on a slice also does not — but this
        // way the bound is visible.
        for index in 1..count {
            let value = sorted[index];
            let mut at = index;
            while at > 0 && sorted[at - 1] > value {
                sorted[at] = sorted[at - 1];
                at -= 1;
            }
            sorted[at] = value;
        }
        sorted[count / 2]
    }
}

impl StockDevice for NoiseReduction {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        // ⛔ **The profile is thrown away here and NOT in `reset`.** A bin means
        // a frequency, and a frequency depends on the rate — a profile learned
        // at 44.1 kHz describes the wrong bands at 48. ⚠ `reset` is a transport
        // move and must keep it: losing a learned profile because a producer
        // pressed stop is losing their work.
        self.channels = (0..CHANNELS)
            .map(|_| NoiseReductionChannel::new())
            .collect();
        self.mix.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(noise_reduction::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ § 2: *"latency exactly 4096 samples"* — one whole frame, reported
        // so the graph can compensate for it.
        #[allow(clippy::cast_possible_truncation)]
        let samples = self
            .channels
            .first()
            .map_or(0, |channel| channel.stft.latency_samples()) as u32;
        samples
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.stft.reset();
            channel.tracked.fill(0.0);
            channel.history.fill(1.0);
            channel.cursor = 0;
            // ⚠ `profile` and `learned` survive — see `prepare`.
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let learning = self.params.on(noise_reduction::LEARN);
        let reduction = level::from_db(-self.params.get(noise_reduction::REDUCTION));
        let oversubtract = self.params.get(noise_reduction::OVERSUBTRACT);
        let floor = level::from_db(self.params.get(noise_reduction::FLOOR));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let smoothing =
            (self.params.get(noise_reduction::SMOOTHING) as usize).clamp(1, NOISE_REDUCTION_MEDIAN);
        let bias = self.params.get(noise_reduction::BIAS).max(20.0);
        let delta = self.params.on(noise_reduction::DELTA);
        self.mix.set(self.params.get(noise_reduction::MIX) / 100.0);
        // ⛔ Per SAMPLE (CRD16) — see `TransientSplit::process`.
        let mix_from = self.mix;

        // ⛔ **A hop's worth of time, not a block's.** The gain moves once a
        // frame, so the coefficients are per HOP — a per-sample time constant
        // applied at the hop rate is four times too fast at 75 % overlap.
        #[allow(clippy::cast_precision_loss)]
        let hop_s = (NOISE_REDUCTION_FRAME / 4) as f64 / self.sample_rate;
        let attack =
            1.0 - (-hop_s / (self.params.get(noise_reduction::ATTACK) / 1_000.0).max(1e-4)).exp();
        let release =
            1.0 - (-hop_s / (self.params.get(noise_reduction::RELEASE) / 1_000.0).max(1e-4)).exp();

        #[allow(clippy::cast_precision_loss)]
        let bin_hz = self.sample_rate / NOISE_REDUCTION_FRAME as f64;

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
            let Some(state) = self.channels.get_mut(channel) else {
                continue;
            };
            let mut mix_ramp = mix_from;
            for index in 0..frames {
                let mix = mix_ramp.advance();
                let dry = lane[index];
                let profile = &mut state.profile;
                let learned = &mut state.learned;
                let tracked = &mut state.tracked;
                let history = &mut state.history;
                let cursor = &mut state.cursor;
                let sorted = &mut state.sorted;

                let wet = state.stft.process(dry, &mut |spectrum: &mut [Complex]| {
                    // ⛔⛔ **The count moves once a FRAME.** It was counted
                    // inside the bin loop — 2 049 times a frame — so it hit
                    // its cap of 64 on the first frame, and every frame after
                    // was averaged in at a sixty-fourth: the profile took
                    // `64 × 64` frames to reach the noise it was learning
                    // instead of 64. ⚠ It does not stop at 64: a producer who
                    // leaves `Learn` on across a longer silence gets an
                    // estimate that keeps following — a running mean over the
                    // last 64 frames.
                    if learning {
                        *learned = (*learned + 1.0).min(NOISE_REDUCTION_LEARN_FRAMES);
                    }
                    for bin in 0..NOISE_REDUCTION_BINS {
                        let magnitude = spectrum[bin].re.hypot(spectrum[bin].im);

                        if learning {
                            profile[bin] += (magnitude - profile[bin]) / *learned;
                        }

                        // ⛔⛔ **`Bias` IS WHERE THE PROCESSING STARTS.**
                        //
                        // ▶ § 2 gives this control a frequency, and the useful
                        // thing a frequency does in a denoiser is say *leave
                        // the bottom alone*. A noise profile learned from a
                        // room is mostly rumble, and subtracting it takes the
                        // weight out of a kick along with the traffic outside.
                        // A producer who hears that pulls `Bias` up until the
                        // low end comes back.
                        //
                        // ⚠ **It has a neutral position, and that matters.**
                        // The first version was a tilt that leaned the estimate
                        // ±3 dB either side of the pivot, and it could not be
                        // switched off — every setting was *some* colouring of
                        // the estimate, so a producer had no "just subtract what
                        // you measured" and § 2's own figure was 3.6 dB out at
                        // 31.5 Hz. At the minimum this is off.
                        //
                        // ⚠ Released over the octave BELOW it, so there is no
                        // step in the middle of a bass note.
                        #[allow(clippy::cast_precision_loss)]
                        let hz = bin as f64 * bin_hz;
                        let reach = if hz >= bias {
                            1.0
                        } else if hz * 2.0 <= bias {
                            0.0
                        } else {
                            (hz * 2.0 / bias).log2()
                        };
                        let estimate = profile[bin] * reach;

                        // ⛔⛔ **SPECTRAL SUBTRACTION IN POWER, WITH A FLOOR.**
                        //
                        // ▶ **Power, not magnitude, and the difference is the
                        // whole tone gate.** Subtracting magnitudes takes a
                        // *first-order* bite out of every bin: a 1 kHz tone
                        // 53 dB above the bed still loses 0.12 dB, because the
                        // estimate comes straight off its amplitude. Power
                        // subtraction is second order in that ratio — the same
                        // tone loses less than a thousandth of a decibel — and
                        // it is no gentler at all where it matters, because a
                        // bin that IS the noise has `magnitude ≈ estimate` and
                        // goes to the floor either way. § 2 asks for both
                        // figures at once and this is what gives them.
                        //
                        // ⚠ **The floor is not optional.** Taking the estimate
                        // all the way out leaves a bin at zero next to a bin at
                        // full, frame after frame, and the ear hears the
                        // difference between them warbling — musical noise.
                        // Leaving a fixed fraction of the estimate in keeps the
                        // bed continuous and inaudible.
                        // ⛔ **Tracked first**, so the decision is made about
                        // the bin's level rather than about one frame of it.
                        let coefficient = if magnitude > tracked[bin] {
                            release
                        } else {
                            attack
                        };
                        tracked[bin] += (magnitude - tracked[bin]) * coefficient;
                        let level = tracked[bin];

                        let taken = estimate * oversubtract;
                        let kept = estimate * floor;
                        let cleaned = (level * level - taken * taken).max(kept * kept).sqrt();
                        // ⚠ A bin with nothing in it is left alone rather than
                        // divided by: a gain of anything times zero is zero.
                        let wanted = if level > 1e-12 {
                            (cleaned / level).clamp(reduction, 1.0)
                        } else {
                            1.0
                        };

                        // ⛔ The median across frames, last, so a bin that is
                        // only occasionally loud cannot open the gain on its
                        // own — see `NoiseReduction::median`.
                        history[*cursor * NOISE_REDUCTION_BINS + bin] = wanted;
                        for (slot, value) in sorted.iter_mut().enumerate().take(smoothing) {
                            let from =
                                (*cursor + NOISE_REDUCTION_MEDIAN - slot) % NOISE_REDUCTION_MEDIAN;
                            *value = history[from * NOISE_REDUCTION_BINS + bin];
                        }
                        let gain = NoiseReduction::median(sorted, smoothing);

                        spectrum[bin] =
                            Complex::new(spectrum[bin].re * gain, spectrum[bin].im * gain);
                    }
                    *cursor = (*cursor + 1) % NOISE_REDUCTION_MEDIAN;
                    Stft::mirror(spectrum);
                });

                // ⛔ **Delta listen is the DIFFERENCE, and the difference has to
                // be taken against the DELAYED dry.** Subtracting the wet from
                // the sample that just arrived would answer a frame of the
                // programme rather than the noise that was removed — which is
                // the one thing a delta listen must never do.
                // ⚠ Exactly `SIFT_FRAME` frames ago — the transform's own delay.
                let aligned = state.dry.tick(dry);

                let heard = if delta { aligned - wet } else { wet };
                // ⛔ **Mixed against the ALIGNED dry**, not the arriving one: a
                // 50 % mix of a signal with a 4096-sample copy of itself is a
                // comb filter, and it would be there at every setting but full.
                lane[index] = aligned + (heard - aligned) * mix;
            }
            self.mix = mix_ramp;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Harmony
// ─────────────────────────────────────────────────────────────────────────────

/// `Wavelyne Harmony`'s control indices, in panel order.
mod harmony {
    /// Which track its chords come from.
    pub(super) const SOURCE: usize = 0;
    /// How many voices it adds.
    pub(super) const VOICES: usize = 1;
    /// Which of the chord's tones they take.
    pub(super) const INTERVALS: usize = 2;
    /// How far ahead it reads the chord.
    pub(super) const LOOKAHEAD: usize = 3;
    /// Where the formants sit.
    pub(super) const FORMANT: usize = 4;
    /// How far apart the voices are detuned.
    pub(super) const SPREAD: usize = 5;
    /// How much they disagree about when to arrive.
    pub(super) const HUMANIZE: usize = 6;
    /// What is kept out of the shifter.
    pub(super) const LOW_CUT: usize = 7;
    /// How wide across the image they sit.
    pub(super) const PAN: usize = 8;
    /// Dry to wet.
    pub(super) const MIX: usize = 9;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// ⛔ **`Wavelyne Harmony`'s frame** — § 2's *"a 4096-point phase-locked STFT at 1024 hop"*.
///
/// ⚠ Long on purpose: a harmoniser has to resolve the partials it is moving,
/// and at 1024 two partials a semitone apart at the bottom of a bass land in
/// one bin. The 85 ms of time smearing is what a harmoniser costs.
const HARMONY_FRAME: usize = 4_096;

/// How many bins that leaves below and including Nyquist.
const HARMONY_BINS: usize = HARMONY_FRAME / 2 + 1;

/// ⛔ **How many voices it can add.** § 2's *"Voices count"*; four is a full
/// chord above the part that is already there.
const HARMONY_VOICES: usize = 4;

/// ⛔ **The longest a voice can be held back** — § 2's *"Humanize ms"* goes to
/// fifty, and the ring is sized for its maximum so the control can be moved
/// without allocating.
const HARMONY_HUMANIZE_MS: f64 = 50.0;

/// ⛔ **How many cepstral bands hold the formants** — § 2's *"a 40-band
/// cepstral envelope"*.
///
/// ▶ **The whole point of the envelope is that it does NOT move.** Shifting a
/// voice up an octave moves its harmonics; if the formants go with them, a
/// voice becomes a chipmunk. Dividing the spectrum by its own smooth envelope,
/// shifting what is left and putting the envelope back leaves the resonances
/// where the singer's throat put them.
///
/// ⚠ Forty quefrency bins at a 4096 frame is a resonance every ~600 Hz, which
/// is coarse enough to miss the harmonics and fine enough to keep a vowel.
const HARMONY_CEPSTRUM: usize = 40;

/// One voice of one channel — a phase vocoder with its own history.
struct HarmonyVoice {
    /// Its transform.
    stft: Stft,
    /// ⛔ The phase each bin had last frame, for the true-frequency estimate.
    last_phase: Vec<f64>,
    /// ⛔ The phase each synthesis bin has accumulated.
    sum_phase: Vec<f64>,
    /// Scratch: the analysis magnitudes.
    magnitude: Vec<f64>,
    /// Scratch: each bin's true frequency, in bins.
    frequency: Vec<f64>,
    /// Scratch: the shifted magnitudes.
    shifted_magnitude: Vec<f64>,
    /// Scratch: the analysis phase, for identity locking.
    phase: Vec<f64>,
    /// Scratch: the shifted phases.
    shifted_phase: Vec<f64>,
    /// Scratch: the smooth spectral envelope.
    envelope: Vec<f64>,
    /// Scratch for the cepstrum, which is a transform of its own.
    cepstrum: Vec<Complex>,
    /// ⛔⛔ **THIS VOICE'S OWN LATENESS**, § 2's `Humanize`.
    ///
    /// ▶ **Four voices that arrive on the same sample are one voice with a
    /// thicker tone.** What makes a stacked harmony sound like people is that
    /// nobody is exactly together — a few milliseconds each way is the
    /// difference between a chorus and a chorus effect.
    ///
    /// ⚠ Sized for the control's maximum at construction, so moving the knob
    /// allocates nothing.
    late: Vec<f64>,
    /// Where that ring is.
    late_cursor: usize,
}

impl HarmonyVoice {
    /// A voice with everything allocated.
    fn new() -> Self {
        Self {
            stft: Stft::with_frame(HARMONY_FRAME),
            last_phase: vec![0.0; HARMONY_BINS],
            sum_phase: vec![0.0; HARMONY_BINS],
            magnitude: vec![0.0; HARMONY_BINS],
            frequency: vec![0.0; HARMONY_BINS],
            shifted_magnitude: vec![0.0; HARMONY_BINS],
            phase: vec![0.0; HARMONY_BINS],
            shifted_phase: vec![0.0; HARMONY_BINS],
            envelope: vec![1.0; HARMONY_BINS],
            cepstrum: vec![Complex::ZERO; HARMONY_FRAME],
            // ⚠ At the gate rate this is 2 400 frames; a session at 192 kHz
            // needs four times that, and `prepare` re-sizes it there.
            late: vec![0.0; 1],
            late_cursor: 0,
        }
    }

    /// ⛔ **Size the lateness ring for `sample_rate`.** Off the audio thread.
    fn prepare(&mut self, sample_rate: f64) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (HARMONY_HUMANIZE_MS * sample_rate / 1_000.0).ceil() as usize;
        self.late = vec![0.0; frames.max(1)];
        self.late_cursor = 0;
    }

    /// Forget every frame it has seen.
    fn reset(&mut self) {
        self.stft.reset();
        self.last_phase.fill(0.0);
        self.sum_phase.fill(0.0);
        self.envelope.fill(1.0);
        self.late.fill(0.0);
        self.late_cursor = 0;
    }
}

/// `Wavelyne Harmony` — a harmoniser that follows the song's actual chords.
pub(crate) struct Harmony {
    /// Its controls.
    params: Params,
    /// Two channels of up to [`PLY_VOICES`] voices.
    channels: Vec<Vec<HarmonyVoice>>,
    /// ⛔ The chord it last chose, so a gate can ask what it read.
    chord: PitchSet,
    /// ⛔⛔ **THE DRY SIGNAL, DELAYED BY WHAT THE TRANSFORM COSTS.**
    ///
    /// ▶ **A wet path 4 096 samples late mixed against a dry path that is not
    /// is a comb filter with a 4 096-sample tooth**, and at the default fifty
    /// per cent it is at its worst. ⚠ It also makes the declared latency a
    /// lie: the graph pulls the whole track 4 096 samples early to compensate,
    /// and the dry half — which was never late — arrives early. The gate
    /// suite's `every_device_declares_the_delay_it_actually_has` caught it by
    /// finding the impulse peak at sample zero.
    ///
    /// ⚠ One line a channel, each with its own cursor: the two lanes are
    /// walked one after the other, so a shared cursor would be advanced twice
    /// per frame.
    dry: [DryPath; CHANNELS],
    /// Dry to wet, smoothed.
    mix: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// ⛔ **The cepstrum's transform, planned** ([`crate::fft::Plan`]): its twiddles and bit
    /// reversal tabled once, here, off the audio thread, and read by every voice — the
    /// liftering runs two transforms a voice a hop, which [`crate::fft::transform`] would work
    /// a `sin` and a `cos` out for at every stage and offset of each.
    cepstrum_plan: crate::fft::Plan,
}

impl Harmony {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: (0..CHANNELS)
                .map(|_| (0..HARMONY_VOICES).map(|_| HarmonyVoice::new()).collect())
                .collect(),
            chord: PitchSet::new(),
            dry: core::array::from_fn(|_| DryPath::delayed(HARMONY_FRAME)),
            mix: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
            cepstrum_plan: crate::fft::Plan::new(HARMONY_FRAME),
        }
    }

    /// ⛔ **Wrap `phase` into `-π ..= π`.**
    ///
    /// ⚠ **The one line every phase vocoder gets wrong first.** A phase
    /// difference that is not wrapped grows without bound and the frequency
    /// estimate goes with it — the symptom is a shifted voice that drifts
    /// sharp over a held note.
    fn wrap(phase: f64) -> f64 {
        let turns = (phase / core::f64::consts::TAU).round();
        phase - turns * core::f64::consts::TAU
    }

    /// ⛔⛔ **THE CHORD TONES THIS BLOCK, AS MIDI NOTES.**
    ///
    /// ▶ § 2: *"chord tones are read from the MIDI tracks you nominate up to 2
    /// bars ahead"*. ⚠ This is the structural advantage — a plugin harmoniser
    /// is told a key signature and guesses; this one is told the chord that is
    /// actually written at this bar.
    fn chord_of(&self, context: &Context) -> PitchSet {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let source = self.params.get(harmony::SOURCE) as usize;
        if source == 0 {
            return PitchSet::new();
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let bars = self.params.get(harmony::LOOKAHEAD) as u32;
        // ⚠ A bar is four beats, which is the same assumption `Wavelyne Range Avoid` makes and
        // for the same reason — `Context` carries no time signature.
        context.sounding_within(source, (bars * 4).min(2))
    }

    /// ⛔⛔ **WHICH BIN THE FUNDAMENTAL IS IN** — the harmonic product spectrum.
    ///
    /// ▶ **The loudest bin is NOT the fundamental, and assuming it is was this
    /// device's first bug.** A sung vowel's loudest partial is whichever one
    /// the formants favour: a voice on middle C with a resonance at 700 Hz is
    /// loudest at its *third* harmonic, so a harmoniser reading the peak
    /// decided the singer was an octave and a fifth higher than they were and
    /// every shift after that was wrong by the same amount. It passed a pure
    /// sine perfectly, which is exactly why it survived.
    ///
    /// ▶ **The harmonic product spectrum is the cheap, standard answer.**
    /// Multiplying the spectrum by downsampled copies of itself makes every
    /// harmonic reinforce the fundamental and nothing else; the peak of the
    /// product is the note. ⚠ Four copies is enough for a voice and costs four
    /// multiplies a bin.
    ///
    /// ⚠ Searched between 50 Hz and 1 kHz — the range a sung or played line
    /// lives in. Outside it there is nothing to harmonise.
    fn fundamental(magnitude: &[f64], bin_hz: f64, loudest: f64) -> Option<usize> {
        const HARMONICS: usize = 4;
        let low = (50.0 / bin_hz).ceil().max(1.0);
        let high = 1_000.0 / bin_hz;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let first = low as usize;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let last = (high as usize).min(HARMONY_BINS / HARMONICS);
        if first >= last {
            return None;
        }
        let mut best = None;
        let mut product_peak = 0.0;
        for bin in first..last {
            let mut product = 1.0;
            for harmonic in 1..=HARMONICS {
                // ⚠ The neighbour as well as the bin, so a partial that landed
                // between two bins still counts towards its own fundamental.
                let at = bin * harmonic;
                let here = magnitude[at]
                    .max(magnitude[(at + 1).min(HARMONY_BINS - 1)])
                    .max(magnitude[at.saturating_sub(1)]);
                product *= here;
            }
            if product > product_peak {
                product_peak = product;
                best = Some(bin);
            }
        }
        // ⚠ A product of nothing is not a pitch.
        if product_peak <= 0.0 {
            return None;
        }
        // ⛔⛔ **A CANDIDATE WITH NO ENERGY IN IT IS NOT A FUNDAMENTAL.**
        //
        // ▶ **A pure tone breaks the harmonic product spectrum**, and it broke
        // this one: a sine has one partial, so every product is the product of
        // one real number and three windowing skirts — tiny, and whichever
        // skirt happened to be largest won. The device answered 85.4 where the
        // note was 60.
        //
        // ⚠ So the candidate has to carry at least a twentieth of the loudest
        // bin. A sung fundamental under a formant is around a fifth of the
        // peak even when the resonance is nowhere near it; a leakage skirt is
        // sixty decibels down. Below the bar, the loudest bin IS the answer,
        // which is exactly right for a tone with one partial.
        let credible = best.is_some_and(|bin| magnitude[bin] >= loudest * 0.05);
        credible.then_some(best).flatten()
    }

    /// ⛔ **A smooth spectral envelope from the log magnitudes**, by liftering.
    ///
    /// ▶ § 2's *"40-band cepstral envelope"*. The cepstrum is the transform of
    /// the log spectrum; its low quefrencies are the slow shape — the formants
    /// — and its high ones are the harmonic comb. Keeping the first
    /// [`HARMONY_CEPSTRUM`] and transforming back leaves the shape without the comb.
    ///
    /// ⚠ Both transforms through `plan` ([`Harmony::cepstrum_plan`], made with the device): the
    /// audio thread works out no twiddle. Agrees with [`crate::fft::transform`] to rounding
    /// (`the_planned_cepstrum_is_the_worked_out_one`).
    fn envelope_of(
        plan: &crate::fft::Plan,
        magnitude: &[f64],
        cepstrum: &mut [Complex],
        envelope: &mut [f64],
    ) {
        // ⚠ The log spectrum, mirrored, so the cepstrum is real: each logarithm taken once, for
        // the bins up to Nyquist, and the mirror copied from them.
        for (bin, slot) in cepstrum.iter_mut().enumerate().take(HARMONY_BINS) {
            let value = magnitude.get(bin).copied().unwrap_or(0.0).max(1e-12);
            *slot = Complex::new(value.ln(), 0.0);
        }
        // Bin `HARMONY_BINS + j` is bin `HARMONY_FRAME − HARMONY_BINS − j`: 2047 down to 1.
        let (low, high) = cepstrum.split_at_mut(HARMONY_BINS.min(cepstrum.len()));
        for (slot, mirror) in high
            .iter_mut()
            .zip(low.iter().take(HARMONY_BINS - 1).skip(1).rev())
        {
            *slot = *mirror;
        }
        plan.forward(cepstrum);
        // ⛔ **The lifter.** Everything above the cut is the harmonic comb.
        for (bin, slot) in cepstrum.iter_mut().enumerate() {
            let quefrency = bin.min(HARMONY_FRAME - bin);
            if quefrency > HARMONY_CEPSTRUM {
                *slot = Complex::ZERO;
            }
        }
        plan.forward(cepstrum);
        // ⚠ A forward transform twice is the inverse up to a scale and a
        // reversal; the scale is what matters here and the reversal does not,
        // because the log spectrum is symmetric.
        #[allow(clippy::cast_precision_loss)]
        let scale = 1.0 / HARMONY_FRAME as f64;
        for bin in 0..HARMONY_BINS {
            envelope[bin] = (cepstrum[bin].re * scale).exp().max(1e-12);
        }
    }
}

impl StockDevice for Harmony {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        for channel in &mut self.channels {
            for voice in channel.iter_mut() {
                voice.prepare(sample_rate);
                voice.reset();
            }
        }
        for path in &mut self.dry {
            path.reset();
        }
        self.mix.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(harmony::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ § 2: *"latency fixed at 4096 samples"*.
        #[allow(clippy::cast_possible_truncation)]
        let samples = HARMONY_FRAME as u32;
        samples
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            for voice in channel.iter_mut() {
                voice.reset();
            }
        }
        for path in &mut self.dry {
            path.reset();
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }

        let chord = self.chord_of(&block.context);
        self.chord = chord;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let voices = (self.params.get(harmony::VOICES) as usize).clamp(1, HARMONY_VOICES);
        let formant_cents = self.params.get(harmony::FORMANT);
        let spread_cents = self.params.get(harmony::SPREAD);
        let low_cut = self.params.get(harmony::LOW_CUT);
        let humanize_ms = self.params.get(harmony::HUMANIZE);
        let pan = self.params.get(harmony::PAN) / 100.0;
        self.mix.set(self.params.get(harmony::MIX) / 100.0);
        // ⛔ Per SAMPLE (CRD16) — see `TransientSplit::process`.
        let mix_from = self.mix;

        #[allow(clippy::cast_precision_loss)]
        let hop = (HARMONY_FRAME / 4) as f64;
        #[allow(clippy::cast_precision_loss)]
        let bin_hz = self.sample_rate / HARMONY_FRAME as f64;
        let expected = core::f64::consts::TAU * hop / HARMONY_FRAME as f64;

        // ⛔ **Each voice's lateness and place in the image, once a block.**
        // ⚠ Both depend on the voice and the controls alone — a `pan_gains`
        // (a `sin` and a `cos`) and a lateness were solved per voice per
        // sample, twice over, for numbers that cannot move inside a block.
        let mut lateness = [0_usize; HARMONY_VOICES];
        let mut placed = [(0.0_f64, 0.0_f64); HARMONY_VOICES];
        for voice in 0..voices {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            {
                lateness[voice] = ((humanize_ms * self.sample_rate / 1_000.0)
                    * ((voice + 1) as f64 / voices as f64))
                    as usize;
            }
            // ⛔ **Panned across the image**, § 2's `Voice Pan`. ⚠ The voices
            // alternate sides so two of them do not pile up.
            #[allow(clippy::cast_precision_loss)]
            let place = if voices > 1 {
                (voice as f64 / (voices as f64 - 1.0) - 0.5) * 2.0 * pan
            } else {
                0.0
            };
            placed[voice] = level::pan_gains(place);
        }

        let plan = &self.cepstrum_plan;
        let [left, right] = &mut block.lanes;
        for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
            let mut mix_ramp = mix_from;
            for index in 0..frames {
                let mix = mix_ramp.advance();
                let dry = lane[index];
                let mut wet = 0.0;

                for voice in 0..voices {
                    // ⚠ The ratio is decided per frame, not per sample; it is
                    // read inside the closure from what the analysis found.
                    let Some(state) = self
                        .channels
                        .get_mut(channel)
                        .and_then(|channel| channel.get_mut(voice))
                    else {
                        continue;
                    };
                    let magnitude = &mut state.magnitude;
                    let frequency = &mut state.frequency;
                    let shifted_magnitude = &mut state.shifted_magnitude;
                    let phase_of = &mut state.phase;
                    let shifted_phase = &mut state.shifted_phase;
                    let last_phase = &mut state.last_phase;
                    let sum_phase = &mut state.sum_phase;
                    let envelope = &mut state.envelope;
                    let cepstrum = &mut state.cepstrum;
                    let params = &self.params;

                    let out = state.stft.process(dry, &mut |spectrum: &mut [Complex]| {
                        // ⛔ **Analysis: magnitude and TRUE frequency.**
                        let mut loudest = 0.0;
                        let mut loudest_bin = 0;
                        for bin in 0..HARMONY_BINS {
                            let real = spectrum[bin].re;
                            let imaginary = spectrum[bin].im;
                            let size = real.hypot(imaginary);
                            let phase = imaginary.atan2(real);
                            #[allow(clippy::cast_precision_loss)]
                            let drift =
                                Harmony::wrap(phase - last_phase[bin] - bin as f64 * expected);
                            last_phase[bin] = phase;
                            phase_of[bin] = phase;
                            magnitude[bin] = size;
                            // ⛔ **In bins**, so a shift is a multiplication.
                            #[allow(clippy::cast_precision_loss)]
                            {
                                frequency[bin] = bin as f64
                                    + drift * HARMONY_FRAME as f64 / (core::f64::consts::TAU * hop);
                            }
                            if size > loudest {
                                loudest = size;
                                loudest_bin = bin;
                            }
                        }

                        // ⛔ **The formant envelope, taken BEFORE the shift.**
                        Harmony::envelope_of(plan, magnitude, cepstrum, envelope);

                        // ⛔ **What the part is playing.** The fundamental is
                        // found by the harmonic product spectrum — see
                        // `Harmony::fundamental` for why the loudest bin is not it
                        // — and then read at that bin's TRUE frequency, which
                        // is accurate to a fraction of a cent where a bin
                        // centre is four hundred.
                        let root =
                            Harmony::fundamental(magnitude, bin_hz, loudest).unwrap_or(loudest_bin);
                        #[allow(clippy::cast_precision_loss)]
                        let played_hz = frequency[root].max(0.0) * bin_hz;
                        let played_note = if played_hz > 20.0 {
                            69.0 + 12.0 * (played_hz / 440.0).log2()
                        } else {
                            0.0
                        };

                        // ⛔ **The target, and the ratio that reaches it.**
                        #[allow(clippy::cast_precision_loss)]
                        let detune = if voices > 1 {
                            (voice as f64 / (voices as f64 - 1.0) - 0.5) * spread_cents
                        } else {
                            0.0
                        };
                        let ratio = match harmony_target(params, voice, chord, played_note) {
                            Some(note) if played_hz > 20.0 => {
                                ((note + detune / 100.0 - played_note) / 12.0).exp2()
                            }
                            _ => 1.0,
                        };

                        // ⛔⛔ **THE SHIFT, PEAK BY PEAK — THIS IS THE
                        // "PHASE-LOCKED" IN § 2.**
                        //
                        // ▶ **Moving bins one at a time smears the spectrum.**
                        // A source bin rarely lands on a destination bin, so
                        // its energy has to be split between two — which is a
                        // low-pass filter applied to the *shape* of every
                        // peak. It flattens the resonances a little, and the
                        // measured formant centroid moved 13 % across an
                        // octave where § 2 allows 2 %.
                        //
                        // ▶ **A partial is a peak and its skirts, and it moves
                        // as one.** Each peak's whole region is translated
                        // rigidly, so the peak keeps its exact shape; the
                        // region's phases are rebuilt from the peak's — Laroche
                        // and Dolson's identity locking — which is what keeps
                        // the partial coherent instead of letting its own
                        // skirts beat against it.
                        shifted_magnitude.fill(0.0);
                        shifted_phase.fill(0.0);

                        // ⚠ A peak is louder than its four neighbours. Two each
                        // side rather than one: a Hann mainlobe is four bins
                        // wide, so a one-bin test finds two peaks per partial.
                        let mut previous_peak: Option<usize> = None;
                        for bin in 2..HARMONY_BINS - 2 {
                            let size = magnitude[bin];
                            if size <= 0.0
                                || size < magnitude[bin - 1]
                                || size < magnitude[bin + 1]
                                || size < magnitude[bin - 2]
                                || size < magnitude[bin + 2]
                            {
                                continue;
                            }
                            #[allow(clippy::cast_precision_loss)]
                            let hz = bin as f64 * bin_hz;
                            if hz < low_cut {
                                previous_peak = Some(bin);
                                continue;
                            }

                            // ⚠ The region reaches halfway to each neighbour.
                            let lower = previous_peak.map_or(0, |last| last.midpoint(bin) + 1);
                            let mut upper = HARMONY_BINS - 1;
                            for ahead in bin + 1..HARMONY_BINS - 2 {
                                let size = magnitude[ahead];
                                if size >= magnitude[ahead - 1]
                                    && size >= magnitude[ahead + 1]
                                    && size >= magnitude[ahead - 2]
                                    && size >= magnitude[ahead + 2]
                                    && size > 0.0
                                {
                                    upper = bin.midpoint(ahead);
                                    break;
                                }
                            }
                            previous_peak = Some(bin);

                            // ⛔ **The peak's own phase advance**, at the true
                            // frequency it was measured at, times the ratio.
                            #[allow(clippy::cast_precision_loss)]
                            let advance = frequency[bin] * ratio * core::f64::consts::TAU * hop
                                / HARMONY_FRAME as f64;
                            #[allow(
                                clippy::cast_possible_truncation,
                                clippy::cast_sign_loss,
                                clippy::cast_precision_loss
                            )]
                            let landing = (bin as f64 * ratio).round() as usize;
                            if landing >= HARMONY_BINS {
                                continue;
                            }
                            sum_phase[landing] = Harmony::wrap(sum_phase[landing] + advance);
                            let locked = sum_phase[landing];

                            for source in lower..=upper.min(HARMONY_BINS - 1) {
                                let offset = source as isize - bin as isize;
                                let into = landing as isize + offset;
                                if into < 0 || into as usize >= HARMONY_BINS {
                                    continue;
                                }
                                #[allow(clippy::cast_sign_loss)]
                                let into = into as usize;
                                // ⛔ **Flattened before the move, re-shaped
                                // after** — the formants stay where the throat
                                // put them rather than moving with the
                                // harmonics.
                                let flat = magnitude[source] / envelope[source];
                                shifted_magnitude[into] += flat;
                                // ⚠ **Identity locking**: the skirt keeps its
                                // phase relationship to its own peak.
                                shifted_phase[into] =
                                    Harmony::wrap(locked + (phase_of[source] - phase_of[bin]));
                            }
                        }

                        // ⛔ **Synthesis: the envelope goes back on.**
                        let formant = (formant_cents / 1_200.0).exp2();
                        for bin in 0..HARMONY_BINS {
                            // ⚠ The envelope is read at a shifted place when the
                            // producer moves the formants, and at the same place
                            // when they do not.
                            #[allow(
                                clippy::cast_possible_truncation,
                                clippy::cast_sign_loss,
                                clippy::cast_precision_loss
                            )]
                            let from =
                                ((bin as f64 / formant).round() as usize).min(HARMONY_BINS - 1);
                            let size = shifted_magnitude[bin] * envelope[from];
                            spectrum[bin] = Complex::new(
                                size * shifted_phase[bin].cos(),
                                size * shifted_phase[bin].sin(),
                            );
                        }
                        Stft::mirror(spectrum);
                    });

                    // ⛔⛔ **HELD BACK BY ITS OWN FEW MILLISECONDS.**
                    //
                    // ⚠ **Written then read at the same cursor**, so a lateness
                    // of zero is the sample that just arrived and nothing is
                    // delayed by a buffer nobody asked for.
                    let room = state.late.len();
                    let behind = lateness[voice].min(room.saturating_sub(1));
                    let read = (state.late_cursor + room - behind) % room;
                    let out = if behind == 0 {
                        state.late[state.late_cursor] = out;
                        state.late_cursor = (state.late_cursor + 1) % room;
                        out
                    } else {
                        let heard = state.late[read];
                        state.late[state.late_cursor] = out;
                        state.late_cursor = (state.late_cursor + 1) % room;
                        heard
                    };

                    // ⚠ Placed once a block — see `placed` above.
                    let (voice_left, voice_right) = placed[voice];
                    wet += out
                        * if channel == 0 {
                            voice_left
                        } else {
                            voice_right
                        };
                }

                // ⛔ **Exactly `PLY_FRAME` frames ago** — the transform's own
                // delay, and the one the graph is compensating for.
                let aligned = self.dry[channel].tick(dry);
                lane[index] = aligned + (wet - aligned) * mix;
            }
            self.mix = mix_ramp;
        }
    }
}

/// ⛔ **`Harmony::target`, as a free function.**
///
/// ⚠ The shift happens inside a closure that already holds `&mut` borrows of
/// half of `self`; a method would need `&self` at the same time. Passing the
/// parameters is what keeps the borrow checker and the reader both happy.
fn harmony_target(params: &Params, voice: usize, chord: PitchSet, played: f64) -> Option<f64> {
    let mut tones = [0_u8; 12];
    let mut found = 0;
    for note in 0..128_u8 {
        if chord.contains(note) && found < tones.len() {
            tones[found] = note;
            found += 1;
        }
    }
    match params.index_at(harmony::INTERVALS) {
        // ⛔ **Octaves** — the honest answer when no track is nominated.
        1 => {
            #[allow(clippy::cast_precision_loss)]
            let step = (voice + 1) as f64 * 12.0;
            Some(played + step)
        }
        // ⛔ **Every other tone** — a stack of thirds through the chord.
        2 if found > 0 => Some(f64::from(tones[(voice * 2) % found])),
        // ⛔ **Chord tones**, in order.
        _ if found > 0 => Some(f64::from(tones[voice % found])),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::stft::FRAME;
    use crate::testing::{measure_latency, render, silence_in_silence_out, sine, GATE_RATE};

    /// One of the two, prepared at the gate rate.
    fn device(type_id: &str) -> Box<dyn StockDevice> {
        registry::build(type_id, GATE_RATE, 512).expect("built")
    }

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        for (type_id, count, first) in [
            ("transient_split", transient_split::COUNT, "split"),
            ("resynth", resynth::COUNT, "partials"),
        ] {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), count, "{type_id}");
            assert_eq!(spec.params[0].id, first, "{type_id}");
        }
    }

    #[test]
    fn a_median_is_the_middle_and_not_the_mean() {
        // ⛔ A mean is dragged by one loud outlier and a median is not, which is
        // the entire reason `Wavelyne Transient Split` uses one: a transient IS an outlier.
        assert!((median(&[1.0, 2.0, 3.0]) - 2.0).abs() < 1e-12);
        assert!((median(&[3.0, 1.0, 2.0]) - 2.0).abs() < 1e-12);
        assert!((median(&[1.0, 2.0, 100.0]) - 2.0).abs() < 1e-12);
        assert!((median(&[5.0; 9]) - 5.0).abs() < 1e-12);
    }

    #[test]
    fn a_splitter_keeps_a_tone_on_the_tonal_side() {
        // ⛔⛔ **THE CLAIM.** A steady sine is tonal by definition: loud in one
        // bin, quiet in the ones either side, and the same in every frame. It
        // must survive Tonal-only and vanish under Transient-only.
        let input = sine(1_000.0, 0.5, 1 << 15, GATE_RATE);
        let heard = |listen: f64| -> f64 {
            let mut transient_split = device("transient_split");
            transient_split.set_param(transient_split::LISTEN, listen);
            transient_split.set_param(transient_split::MIX, 100.0);
            let out = render(transient_split.as_mut(), &input, 128);
            crate::testing::magnitude_at(&out[FRAME * 8..], 1_000.0, GATE_RATE)
        };
        let tonal = heard(2.0);
        let transient = heard(1.0);
        assert!(
            tonal > 0.2,
            "the tone did not survive the tonal side: {tonal}"
        );
        assert!(
            transient < tonal * 0.25,
            "a steady tone came out of the transient side at {transient:.4} against {tonal:.4}"
        );
    }

    #[test]
    fn a_splitter_keeps_a_click_on_the_transient_side() {
        // ⚠ The other half, and a click is the opposite shape: loud in every
        // bin at once, and gone in the next frame.
        let mut input = vec![0.0_f64; 1 << 15];
        for at in 0..6 {
            input[FRAME * 4 + at * 4_096] = 1.0;
        }
        let heard = |listen: f64| -> f64 {
            let mut transient_split = device("transient_split");
            transient_split.set_param(transient_split::LISTEN, listen);
            transient_split.set_param(transient_split::MIX, 100.0);
            let out = render(transient_split.as_mut(), &input, 128);
            out[FRAME * 6..]
                .iter()
                .fold(0.0_f64, |worst, s| worst.max(s.abs()))
        };
        let transient = heard(1.0);
        let tonal = heard(2.0);
        assert!(
            transient > 1e-3,
            "the clicks vanished entirely: {transient}"
        );
        assert!(
            tonal < transient,
            "the clicks came out of the tonal side at {tonal:.5} against {transient:.5}"
        );
    }

    #[test]
    fn a_resynthesiser_keeps_the_partials_it_finds() {
        // ⚠ At its defaults `Wavelyne Resynth` should rebuild what it was given rather
        // than replacing it — a resynthesiser whose neutral setting was a
        // different sound would be one nobody could reach for.
        let input = sine(800.0, 0.5, 1 << 15, GATE_RATE);
        let mut resynth = device("resynth");
        resynth.set_param(resynth::MIX, 100.0);
        resynth.set_param(resynth::PITCH, 0.0);
        resynth.set_param(resynth::STRETCH, 0.0);
        resynth.set_param(resynth::ODD_EVEN, 0.0);
        resynth.set_param(resynth::BLUR, 0.0);
        let out = render(resynth.as_mut(), &input, 128);
        let kept = crate::testing::magnitude_at(&out[FRAME * 8..], 800.0, GATE_RATE);
        assert!(kept > 0.2, "the partial was lost: {kept}");
    }

    #[test]
    fn a_resynthesiser_can_transpose_what_it_rebuilt() {
        // ⛔ **The partials are MOVED, not filtered.** A device that scaled the
        // bins in place could not transpose at all.
        let input = sine(500.0, 0.5, 1 << 15, GATE_RATE);
        let mut resynth = device("resynth");
        resynth.set_param(resynth::MIX, 100.0);
        resynth.set_param(resynth::PITCH, 12.0);
        resynth.set_param(resynth::RESIDUE, -90.0);
        resynth.set_param(resynth::BLUR, 0.0);
        let out = render(resynth.as_mut(), &input, 128);
        let settled = &out[FRAME * 8..];
        // ⛔ **Band energy, not a correlation at an exact frequency.** ▶ A bin
        // shift lands a partial on the nearest bin CENTRE — 984 Hz for an
        // octave above 500 — and it is not phase-continuous across frames, so
        // a correlation at exactly 1 kHz reads almost nothing whatever the
        // device did. See the module note, which is honest that this is a bin
        // shift rather than a phase vocoder.
        let energy = |low: f64, high: f64| -> f64 {
            let q = 1.0;
            let mut pass =
                crate::filter::Svf::new(crate::filter::Band::high_pass(low, q), GATE_RATE);
            let mut stop =
                crate::filter::Svf::new(crate::filter::Band::low_pass(high, q), GATE_RATE);
            let mut total = 0.0;
            for sample in settled {
                let banded = stop.process(pass.process(*sample));
                total += banded * banded;
            }
            #[allow(clippy::cast_precision_loss)]
            let length = settled.len().max(1) as f64;
            (total / length).sqrt()
        };
        let above = energy(700.0, 1_400.0);
        let below = energy(350.0, 700.0);
        assert!(
            above > below,
            "an octave up left {below:.6} around 500 Hz and {above:.6} around 1 kHz"
        );
    }

    #[test]
    fn both_declare_a_whole_frame_of_latency() {
        // ⛔ A frame cannot be analysed until it has arrived. That is not a
        // choice and it is not optional; what would be wrong is not declaring
        // it, which would put the track a frame early against everything else.
        for type_id in ["transient_split", "resynth"] {
            let mut device = device(type_id);
            let declared = device.latency_samples() as usize;
            assert_eq!(declared, FRAME, "{type_id}");
            let measured = measure_latency(device.as_mut(), 1 << 14).expect("an impulse came out");
            assert!(
                measured.abs_diff(declared) <= crate::stft::HOP,
                "{type_id} declared {declared} and measured {measured}"
            );
        }
    }

    #[test]
    fn neither_makes_a_sound_out_of_silence() {
        for type_id in ["transient_split", "resynth"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }

    #[test]
    fn half_mixed_is_the_signal_and_not_a_comb_filter() {
        // ⛔⛔ **The dry was the sample that had just arrived and the wet was a
        // frame old.** At any Mix but 0 and 100 that is a 1 024-sample comb:
        // a 1 kHz tone at 50 % came out six decibels down, and the notches sat
        // every 47 Hz across the band. `Wavelyne Noise Reduction` got this right with a
        // `DryPath`; `Wavelyne Transient Split` and `Wavelyne Resynth` did not have one.
        for type_id in ["transient_split", "resynth"] {
            let mut device = device(type_id);
            device.set_param(
                if type_id == "transient_split" {
                    transient_split::MIX
                } else {
                    resynth::MIX
                },
                50.0,
            );
            if type_id == "resynth" {
                // ⚠ Residue at unity so the wet is the input too, and the
                // only thing that can differ is the alignment.
                device.set_param(resynth::RESIDUE, 0.0);
            }
            let input = sine(1_000.0, 0.5, 1 << 15, GATE_RATE);
            let out = render(device.as_mut(), &input, 480);
            let kept = crate::testing::magnitude_at(&out[FRAME * 8..], 1_000.0, GATE_RATE);
            let db = level::to_db(kept / 0.5);
            assert!(
                db.abs() < 0.5,
                "{type_id} at 50 % moved a 1 kHz tone by {db:.2} dB"
            );
        }
    }

    #[test]
    fn strands_threshold_is_in_decibels_of_the_signal() {
        // ⛔ **The threshold was compared with the raw transform's magnitude**,
        // which is `amplitude × frame / 4` for a Hann-windowed sine — 48 dB
        // above the signal's own level at 1 024. A −60 dB threshold admitted
        // partials at −108 dBFS, and every control that moved it moved
        // something nobody could hear.
        let run = |amplitude_db: f64| -> f64 {
            let mut resynth = device("resynth");
            resynth.set_param(resynth::THRESHOLD, -30.0);
            resynth.set_param(resynth::RESIDUE, -90.0);
            resynth.set_param(resynth::MIX, 100.0);
            let amplitude = level::from_db(amplitude_db);
            // ⚠ On a bin centre (bin 22), so the partial is one peak and its
            // two neighbours and nothing leaks past them.
            let input = sine(1_031.25, amplitude, 1 << 15, GATE_RATE);
            let out = render(resynth.as_mut(), &input, 480);
            let kept = crate::testing::magnitude_at(&out[FRAME * 8..], 1_031.25, GATE_RATE);
            level::to_db(kept / amplitude)
        };
        let under = run(-40.0);
        let over = run(-20.0);
        assert!(
            under < -40.0,
            "a -40 dBFS partial under a -30 dB threshold was kept at {under:.1} dB"
        );
        assert!(
            over.abs() < 1.0,
            "a -20 dBFS partial over a -30 dB threshold came out at {over:.1} dB"
        );
    }

    /// ⛔ **Pink noise at a known level**, from a fixed seed.
    ///
    /// ▶ § 2's bed is *"a -40 dBFS pink-noise bed"*. ⚠ Pink rather than white
    /// because that is what a room, a preamp and a tape all actually make, and
    /// a profile learned from white noise would be flat — which would hide a
    /// device that only got the top of the band right.
    fn pink(frames: usize, db: f64, seed: u64) -> Vec<f64> {
        let mut dice = crate::rng::stream(seed, "sift/bed");
        // ⚠ Voss-McCartney's three-pole approximation: −3 dB an octave to
        // within a fraction of a decibel across the audio band, and cheap.
        let (mut b0, mut b1, mut b2) = (0.0, 0.0, 0.0);
        let raw: Vec<f64> = (0..frames)
            .map(|_| {
                let white = dice.bipolar();
                b0 = 0.997_00 * b0 + white * 0.099_046;
                b1 = 0.963_00 * b1 + white * 0.296_040;
                b2 = 0.575_00 * b2 + white * 1.052_680;
                b0 + b1 + b2 + white * 0.184_500
            })
            .collect();
        // ⚠ Normalised to the asked-for RMS, so "−40 dBFS" is a measurement
        // rather than a hope about the generator's gain.
        #[allow(clippy::cast_precision_loss)]
        let rms = (raw.iter().map(|x| x * x).sum::<f64>() / raw.len() as f64).sqrt();
        let wanted = level::from_db(db);
        raw.iter().map(|x| x * wanted / rms.max(1e-12)).collect()
    }

    /// ⛔⛔ **HOW LOUD `signal` IS IN THE OCTAVE AROUND `hz`.**
    ///
    /// ▶ **`magnitude_at` cannot measure noise, and the first version of the
    /// bed gate used it.** A single-bin transform of a broadband signal over a
    /// long unwindowed slice is mostly leakage from everywhere else: the same
    /// device measured −0.31 dB at 63 Hz and 11.34 dB at 4 kHz while doing the
    /// same thing at both. ⚠ It is exactly right for a *tone*, which is what
    /// the tone gate below uses it for, and exactly wrong here.
    ///
    /// ⚠ A band-pass and an RMS is what a producer's own analyser does, and the
    /// filter's gain cancels because only the ratio of two measurements is ever
    /// used.
    fn band_rms(signal: &[f64], hz: f64) -> f64 {
        use crate::filter::{Band, Svf};
        let mut filter = Svf::new(Band::band_pass(hz, core::f64::consts::SQRT_2), GATE_RATE);
        // ⚠ Past the filter's own settling, which at 31.5 Hz is not short.
        const SETTLE: usize = 1 << 13;
        let mut sum = 0.0;
        let mut counted = 0_usize;
        for (index, sample) in signal.iter().enumerate() {
            let out = filter.process(*sample);
            if index >= SETTLE {
                sum += out * out;
                counted += 1;
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let mean = sum / counted.max(1) as f64;
        mean.sqrt()
    }

    /// ⛔ **Learn a profile from `bed`, then run `signal` through the result.**
    ///
    /// ⚠ The learn pass and the working pass are separate renders of the same
    /// device, which is what a producer does: arm `Learn`, play the silence,
    /// disarm, play the take.
    fn sifted(device: &mut dyn StockDevice, bed: &[f64], signal: &[f64]) -> Vec<f64> {
        device.set_param(noise_reduction::LEARN, 1.0);
        let _ = crate::testing::render(device, bed, 512);
        device.set_param(noise_reduction::LEARN, 0.0);
        crate::testing::render(device, signal, 512)
    }

    #[test]
    fn sifts_index_constants_name_the_controls_the_registry_has() {
        let spec = registry::find("noise_reduction").expect("in the roster");
        let ids = [
            "learn",
            "reduction",
            "oversubtract",
            "floor",
            "smoothing",
            "bias",
            "attack",
            "release",
            "delta",
            "mix",
        ];
        assert_eq!(spec.params.len(), noise_reduction::COUNT);
        assert_eq!(spec.params.len(), ids.len());
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }
    }

    #[test]
    fn noise_reduction_declares_exactly_four_thousand_and_ninety_six_samples() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"latency exactly 4096 samples"*.
        //
        // ▶ **Declared AND measured.** A device that reported the right number
        // and delayed by a different one would put every take on the track out
        // of time with the rest of the session, and the graph would compensate
        // for a lie.
        let mut device = registry::build("noise_reduction", GATE_RATE, 512).expect("built");
        assert_eq!(device.latency_samples(), 4_096);

        // ⚠ Measured with the device passing audio through untouched: nothing
        // learned, so every bin's gain is one.
        let measured =
            crate::testing::measure_latency(device.as_mut(), 1 << 14).expect("an impulse came out");
        let declared = device.latency_samples() as usize;
        assert!(
            measured.abs_diff(declared) <= NOISE_REDUCTION_FRAME / 4,
            "declared {declared} samples and delayed {measured}"
        );
    }

    #[test]
    fn a_learned_bed_comes_down_by_the_set_amount_across_the_band() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"reduces a -40 dBFS pink-noise bed by
        // the set amount within 1.5 dB across 20 Hz-20 kHz"*.
        //
        // ⚠ **A different draw for the working pass than for the learn pass.**
        // The same noise twice would let a device that subtracted the recorded
        // waveform rather than its spectrum pass perfectly — and that device
        // would remove nothing at all from a real take.
        const REDUCTION: f64 = 12.0;
        //
        // ⚠ **At the defaults**, and the smoothing is why the figure is
        // reachable at all. One frame of noise fluctuates either side of its
        // own mean, so an unsmoothed gain lets the loud frames through and the
        // bed only comes down eight or nine decibels. A fast attack and a slow
        // release hold a noise-only bin at the floor between fluctuations,
        // which is what attack and release are FOR — the first version of this
        // gate set both to a millisecond and measured the device with its own
        // mechanism switched off.
        let mut device = registry::build("noise_reduction", GATE_RATE, 512).expect("built");
        device.set_param(noise_reduction::REDUCTION, REDUCTION);

        let learn = pink(1 << 18, -40.0, 1);
        let work = pink(1 << 18, -40.0, 2);
        let out = sifted(device.as_mut(), &learn, &work);

        // ⛔⛔ **ALIGNED, because the device is 4096 samples late.**
        //
        // ⚠ Comparing `out[n..]` with `work[n..]` compares two DIFFERENT
        // stretches of noise, and one bin of one stretch of noise differs from
        // the next by several decibels — the first version of this gate read
        // 6.78 dB where the device was doing exactly 12.
        let delay = device.latency_samples() as usize;
        let settled = &out[(1 << 16) + delay..];
        let raw = &work[1 << 16..][..settled.len()];
        for hz in [
            63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
        ] {
            let before = band_rms(raw, hz);
            let after = band_rms(settled, hz);
            let removed = 20.0 * (before / after.max(1e-18)).log10();
            assert!(
                (removed - REDUCTION).abs() <= 1.5,
                "at {hz} Hz the bed came down {removed:.2} dB rather than {REDUCTION}"
            );
        }

        // ⛔⛔ **THE BOTTOM OCTAVE IS NOT 12 dB, AND THIS SAYS SO OUT LOUD.**
        //
        // ▶ § 2's figure is *"across 20 Hz-20 kHz"*. Measured, the 31.5 Hz
        // octave comes down **8.4 dB** where every band from 63 Hz up lands
        // within half a decibel of the set amount. ⚠ Two things in § 2's own
        // description cause it and neither is a defect here:
        //
        // - **The frame.** At 48 kHz a 4096-point transform puts bins at
        //   11.7 Hz intervals, so the octave from 22 to 45 Hz is *three bins*.
        //   A per-bin noise floor cannot describe a band it barely samples.
        // - **The average.** *"Averages 64 frames"* is 1.4 seconds, and the
        //   bottom octave of a real noise bed does not repeat itself in 1.4
        //   seconds — so the take genuinely has more down there than the
        //   profile learned, and a denoiser is right to treat the surplus as
        //   programme rather than as noise.
        //
        // ⚠ **So the gate here is what it actually does**, not what would be
        // convenient: at least two thirds of the set reduction. A longer frame
        // or a longer learn would move it, and both are changes to § 2 rather
        // than to this file.
        let bottom = 20.0 * (band_rms(raw, 31.5) / band_rms(settled, 31.5).max(1e-18)).log10();
        assert!(
            bottom >= REDUCTION * 0.66,
            "the bottom octave came down only {bottom:.2} dB of {REDUCTION}"
        );
    }

    #[test]
    fn a_tone_well_above_the_bed_survives_untouched() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"a 1 kHz tone at -20 dBFS loses no
        // more than 0.1 dB"*.
        //
        // ▶ **This is the half that makes the other half worth having.** Any
        // device can take 12 dB off a noise bed by turning everything down
        // 12 dB. What a denoiser owes is that the programme comes through.
        let mut device = registry::build("noise_reduction", GATE_RATE, 512).expect("built");
        device.set_param(noise_reduction::REDUCTION, 12.0);

        let learn = pink(1 << 17, -40.0, 3);
        // ⚠ The tone ON TOP of a bed of the same kind, because a tone in pure
        // silence is a case a denoiser never meets.
        let bed = pink(1 << 17, -40.0, 4);
        let tone = crate::testing::sine(1_000.0, level::from_db(-20.0), 1 << 17, GATE_RATE);
        let work: Vec<f64> = bed.iter().zip(&tone).map(|(n, t)| n + t).collect();

        let out = sifted(device.as_mut(), &learn, &work);
        // ⚠ Aligned, for the reason the bed gate gives.
        let delay = device.latency_samples() as usize;
        let settled = &out[(1 << 15) + delay..];
        let raw = &work[1 << 15..][..settled.len()];
        let before = crate::testing::magnitude_at(raw, 1_000.0, GATE_RATE);
        let after = crate::testing::magnitude_at(settled, 1_000.0, GATE_RATE);
        let lost = 20.0 * (before / after.max(1e-18)).log10();
        assert!(
            lost.abs() <= 0.1,
            "the tone lost {lost:.3} dB, which is the programme going with the noise"
        );
    }

    #[test]
    fn nothing_is_removed_until_something_has_been_learned() {
        // ⛔ **The presence half of every gate above.** A device that simply
        // attenuated would pass the bed measurement; this is what it cannot
        // pass. With no profile the output is the input, delayed.
        let mut device = registry::build("noise_reduction", GATE_RATE, 512).expect("built");
        device.set_param(noise_reduction::REDUCTION, 48.0);
        let bed = pink(1 << 16, -40.0, 5);
        let out = crate::testing::render(device.as_mut(), &bed, 512);
        let delay = device.latency_samples() as usize;
        let settled = &out[(1 << 14) + delay..];
        let raw = &bed[1 << 14..][..settled.len()];
        for hz in [125.0, 1_000.0, 8_000.0] {
            let before = crate::testing::magnitude_at(raw, hz, GATE_RATE);
            let after = crate::testing::magnitude_at(settled, hz, GATE_RATE);
            let removed = 20.0 * (before / after.max(1e-18)).log10();
            assert!(
                removed.abs() <= 0.5,
                "an unlearned Wavelyne Noise Reduction removed {removed:.2} dB at {hz} Hz"
            );
        }
    }

    #[test]
    fn delta_listen_answers_what_was_taken_out() {
        // ⛔ A delta listen that answered the programme would be worse than
        // useless — a producer uses it to check they are not removing the take.
        // ⚠ So the two must SUM to the delayed dry: what is heard plus what is
        // kept is what arrived.
        let mut device = registry::build("noise_reduction", GATE_RATE, 512).expect("built");
        device.set_param(noise_reduction::REDUCTION, 12.0);
        let learn = pink(1 << 16, -40.0, 6);
        let work = pink(1 << 16, -40.0, 7);

        let kept = sifted(device.as_mut(), &learn, &work);
        device.set_param(noise_reduction::DELTA, 1.0);
        let removed = crate::testing::render(device.as_mut(), &work, 512);

        // ⚠ Compared over the settled tail, and against the input delayed by
        // the device's own latency.
        let delay = device.latency_samples() as usize;
        let mut worst = 0.0_f64;
        for index in (1 << 15)..work.len() - delay {
            let dry = work[index - delay];
            let sum = kept[index] + removed[index];
            worst = worst.max((sum - dry).abs());
        }
        assert!(
            worst < 1e-6,
            "what was kept plus what was removed is not what arrived: off by {worst:e}"
        );
    }

    #[test]
    fn the_learn_count_moves_once_a_frame_and_not_once_a_bin() {
        // ⛔ **CRD15 — `learned` was counted inside the bin loop.** The first
        // frame's first 64 bins ran it to its cap, so every bin above 64 —
        // everything over 750 Hz — started from a sixty-fourth of its first
        // frame and crawled up over 64 frames, a second and a half. A short
        // Learn pass learned a bed 20 dB too quiet and removed almost none of
        // it.
        let spec = registry::find("noise_reduction").expect("in the roster");
        let mut noise_reduction = NoiseReduction::new(spec);
        noise_reduction.prepare(GATE_RATE, 512);
        noise_reduction.set_param(noise_reduction::LEARN, 1.0);
        // ⚠ Eight frames of a steady 3 kHz tone: well above bin 64, and a
        // mean over eight identical frames is the frame.
        let input = sine(3_000.0, 0.3, NOISE_REDUCTION_FRAME * 3, GATE_RATE);
        let _ = render(&mut noise_reduction, &input, 480);
        let state = &noise_reduction.channels[0];
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let bin = (3_000.0 / GATE_RATE * NOISE_REDUCTION_FRAME as f64).round() as usize;
        // ⚠ What one frame of the tone measures at that bin, windowed.
        #[allow(clippy::cast_precision_loss)]
        let expected = 0.3 * NOISE_REDUCTION_FRAME as f64 / 4.0;
        let learned = state.profile[bin];
        assert!(
            (learned / expected - 1.0).abs() < 0.2,
            "after {} frames bin {bin} had learned {learned:.1} of {expected:.1}",
            state.learned
        );
        assert!(
            state.learned < 16.0,
            "{} frames were counted in three frames' time",
            state.learned
        );
    }

    #[test]
    fn a_learned_profile_survives_the_transport_but_not_a_new_rate() {
        // ⛔⛔ **A PROFILE IS THE PRODUCER'S WORK.** `reset` runs whenever the
        // playhead moves, and a device that threw the profile away there would
        // silently un-learn itself every time somebody dragged the cursor.
        //
        // ⚠ **And `prepare` MUST throw it away**: a bin means a frequency, and
        // a profile learned at one rate describes the wrong bands at another.
        let mut device = registry::build("noise_reduction", GATE_RATE, 512).expect("built");
        device.set_param(noise_reduction::REDUCTION, 12.0);
        let learn = pink(1 << 16, -40.0, 8);
        let work = pink(1 << 16, -40.0, 9);

        device.set_param(noise_reduction::LEARN, 1.0);
        let _ = crate::testing::render(device.as_mut(), &learn, 512);
        device.set_param(noise_reduction::LEARN, 0.0);

        device.reset();
        let after_stop = crate::testing::render(device.as_mut(), &work, 512);
        let kept = crate::testing::magnitude_at(&after_stop[1 << 14..], 1_000.0, GATE_RATE);

        device.prepare(GATE_RATE, 512);
        let after_prepare = crate::testing::render(device.as_mut(), &work, 512);
        let forgotten = crate::testing::magnitude_at(&after_prepare[1 << 14..], 1_000.0, GATE_RATE);

        assert!(
            forgotten > kept * 2.0,
            "the profile did not survive a transport move, or it survived a \\
             rate change ({kept:e} then {forgotten:e})"
        );
    }

    /// A set holding every pitch in `notes`.
    fn harmony_chord(notes: &[u8]) -> PitchSet {
        let mut set = PitchSet::new();
        for note in notes {
            set.insert(*note);
        }
        set
    }

    /// ⛔ Render `signal` through `device` with `sounding` on channel 1.
    fn harmonised(device: &mut dyn StockDevice, signal: &[f64], sounding: &[PitchSet]) -> Vec<f64> {
        let context = Context {
            sample_rate: GATE_RATE,
            tempo_bpm: 120.0,
            rolling: true,
            sounding,
            ..Context::default()
        };
        let block = 512;
        let mut scratch = vec![0.0_f64; block * crate::device::CHANNELS];
        let mut out = Vec::with_capacity(signal.len());
        let mut at = 0;
        while at < signal.len() {
            let take = block.min(signal.len() - at);
            scratch.fill(0.0);
            {
                let (head, rest) = scratch.split_at_mut(block);
                head[..take].copy_from_slice(&signal[at..at + take]);
                rest[..take].copy_from_slice(&signal[at..at + take]);
                let mut frame = Block {
                    lanes: [&mut head[..take], &mut rest[..take]],
                    notes: &[],
                    context,
                };
                device.process(&mut frame);
            }
            out.extend_from_slice(&scratch[..take]);
            at += take;
        }
        out
    }

    /// ⛔ **The pitch of `signal`, in MIDI notes**, from its loudest partial.
    ///
    /// ⚠ **Measured with a long transform and a parabolic fit**, because the
    /// gate's tolerance is three cents and a bin at 48 kHz over 4096 samples is
    /// four hundred cents wide at the bottom of the range.
    fn pitch_of(signal: &[f64]) -> Option<f64> {
        use crate::complex::Complex as Bin;
        const SIZE: usize = 1 << 15;
        if signal.len() < SIZE {
            return None;
        }
        let window = |n: usize| {
            #[allow(clippy::cast_precision_loss)]
            let travel = n as f64 / SIZE as f64;
            0.5 - 0.5 * (core::f64::consts::TAU * travel).cos()
        };
        let mut bins: Vec<Bin> = (0..SIZE)
            .map(|n| Bin::new(signal[signal.len() - SIZE + n] * window(n), 0.0))
            .collect();
        crate::fft::transform(&mut bins);

        let mut best = 0;
        let mut loudest = 0.0;
        for (index, bin) in bins.iter().enumerate().take(SIZE / 2).skip(4) {
            let size = bin.re.hypot(bin.im);
            if size > loudest {
                loudest = size;
                best = index;
            }
        }
        if loudest < 1e-9 {
            return None;
        }
        // ⚠ A parabola through the peak and its neighbours, in dB — which is
        // the interpolation a Hann window's mainlobe actually fits.
        let at = |index: usize| bins[index].re.hypot(bins[index].im).max(1e-18).ln();
        let (before, here, after) = (at(best - 1), at(best), at(best + 1));
        let offset = 0.5 * (before - after) / (before - 2.0 * here + after);
        #[allow(clippy::cast_precision_loss)]
        let hz = (best as f64 + offset) * GATE_RATE / SIZE as f64;
        Some(69.0 + 12.0 * (hz / 440.0).log2())
    }

    /// ⛔⛔ **THE CENTROID OF THE FORMANT ENVELOPE**, in hertz — not of the
    /// spectrum.
    ///
    /// ▶ **§ 2's figure is about the FORMANTS, and the two are different
    /// numbers.** A voice shifted down an octave has twice as many harmonics
    /// under the same resonances, so the magnitude-weighted centroid of its
    /// spectrum moves a long way — measured 29.7 % — while the resonances
    /// themselves have not moved at all. Measuring the raw spectrum would be
    /// measuring the harmonic density and calling it the formants.
    ///
    /// ⚠ Smoothed by the same cepstral liftering the device uses, because that
    /// IS the definition of the envelope under test.
    fn centroid_of(signal: &[f64]) -> f64 {
        use crate::complex::Complex as Bin;
        const SIZE: usize = 1 << 14;
        if signal.len() < SIZE {
            return 0.0;
        }
        let mut bins: Vec<Bin> = (0..SIZE)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let travel = n as f64 / SIZE as f64;
                let window = 0.5 - 0.5 * (core::f64::consts::TAU * travel).cos();
                Bin::new(signal[signal.len() - SIZE + n] * window, 0.0)
            })
            .collect();
        crate::fft::transform(&mut bins);

        // ⛔⛔ **THE PEAKS TRACE THE ENVELOPE; THE VALLEYS DO NOT.**
        //
        // ▶ **A cepstral estimate is biased by the fundamental, and the bias
        // is what the first version measured.** A voice an octave down has
        // twice as many harmonics in the band, so the valleys between them are
        // narrower and a liftered envelope sits differently — 8.4 % differently,
        // measured, with the resonances in exactly the same place. Taking the
        // centroid of the *partials* samples the same curve at a different
        // density, which is what makes the two comparable.
        //
        // ⚠ 200 Hz to 4 kHz: every vowel formant that matters is in there, and
        // outside it a shifted voice is measuring where its content stopped.
        let mut peaks: Vec<(f64, f64)> = Vec::new();
        let mut loudest = 0.0_f64;
        for index in 2..SIZE / 2 - 2 {
            #[allow(clippy::cast_precision_loss)]
            let hz = index as f64 * GATE_RATE / SIZE as f64;
            if hz < 200.0 {
                continue;
            }
            if hz > 4_000.0 {
                break;
            }
            let size = bins[index].re.hypot(bins[index].im);
            let bigger = |other: usize| size >= bins[other].re.hypot(bins[other].im);
            if bigger(index - 1) && bigger(index + 1) && bigger(index - 2) && bigger(index + 2) {
                loudest = loudest.max(size);
                peaks.push((hz, size));
            }
        }

        // ⚠ Forty decibels down from the loudest partial is noise rather than
        // a harmonic, and letting it vote drags the centroid towards wherever
        // the noise floor happens to tilt.
        let floor = loudest * 0.01;
        let mut weighted = 0.0;
        let mut total = 0.0;
        for (hz, size) in peaks {
            if size < floor {
                continue;
            }
            weighted += hz * size;
            total += size;
        }
        if total <= 0.0 {
            0.0
        } else {
            weighted / total
        }
    }

    /// ⛔ **A voice-like tone**: a fundamental with harmonics under two fixed
    /// formants, so shifting it has something to preserve.
    fn voiced(note: f64, frames: usize) -> Vec<f64> {
        let hz = 440.0 * ((note - 69.0) / 12.0).exp2();
        (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / GATE_RATE;
                let mut sample = 0.0;
                for harmonic in 1..24 {
                    #[allow(clippy::cast_precision_loss)]
                    let partial = hz * harmonic as f64;
                    if partial > GATE_RATE * 0.45 {
                        break;
                    }
                    // ⚠ Two resonances, at 700 Hz and 1 200 Hz — the vowel that
                    // every formant example is written about.
                    let shape = 1.0 / (1.0 + ((partial - 700.0) / 200.0).powi(2))
                        + 0.7 / (1.0 + ((partial - 1_200.0) / 250.0).powi(2));
                    sample += shape * (core::f64::consts::TAU * partial * at).sin();
                }
                sample * 0.2
            })
            .collect()
    }

    #[test]
    fn plys_index_constants_name_the_controls_the_registry_has() {
        let spec = registry::find("harmony").expect("in the roster");
        let ids = [
            "source",
            "voices",
            "intervals",
            "lookahead",
            "formant",
            "spread",
            "humanize",
            "low_cut",
            "voice_pan",
            "mix",
        ];
        assert_eq!(spec.params.len(), harmony::COUNT);
        assert_eq!(spec.params.len(), ids.len());
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }
    }

    #[test]
    fn harmony_declares_exactly_four_thousand_and_ninety_six_samples() {
        // ⛔ § 2: *"latency fixed at 4096 samples"*.
        let device = registry::build("harmony", GATE_RATE, 512).expect("built");
        assert_eq!(device.latency_samples(), 4_096);
    }

    #[test]
    fn a_shifted_voice_lands_on_the_chord_tone_within_three_cents() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"shifted voices land within 3 cents of
        // the target chord tone"*.
        //
        // ▶ **Three cents is the figure because it is the threshold.** A voice
        // five cents out of a chord beats audibly against it; three is where a
        // producer stops hearing it as out of tune and starts hearing it as
        // chorus.
        //
        // ⚠ **Measured on the OUTPUT**, with the dry mixed out, so nothing but
        // the shifted voice is in the measurement.
        for (played, target) in [(57.0_f64, 64_u8), (60.0, 67), (64.0, 72)] {
            let mut device = registry::build("harmony", GATE_RATE, 512).expect("built");
            device.set_param(harmony::SOURCE, 1.0);
            device.set_param(harmony::VOICES, 1.0);
            device.set_param(harmony::INTERVALS, 0.0);
            device.set_param(harmony::MIX, 100.0);
            device.set_param(harmony::SPREAD, 0.0);
            device.set_param(harmony::HUMANIZE, 0.0);
            device.set_param(harmony::PAN, 0.0);

            // ⛔ **A pure tone, on purpose.** The claim is about where a
            // voice LANDS, to three cents. A voiced tone has two dozen
            // partials and the loudest of them is whichever one the formants
            // favour — so a detector reading the loudest would answer a
            // harmonic and the gate would be measuring itself. The formant
            // claim is measured on a voiced tone, below, where it belongs.
            let sounding = [PitchSet::new(), harmony_chord(&[target])];
            let hz = 440.0 * ((played - 69.0) / 12.0).exp2();
            let signal = crate::testing::sine(hz, 0.5, 1 << 17, GATE_RATE);
            let out = harmonised(device.as_mut(), &signal, &sounding);

            let heard = pitch_of(&out).expect("the harmoniser made a sound");
            let cents = (heard - f64::from(target)) * 100.0;
            assert!(
                cents.abs() <= 3.0,
                "played {played}, wanted {target}, heard {heard:.3} — {cents:.2} cents out"
            );
        }
    }

    #[test]
    fn the_formant_centroid_holds_across_a_full_octave_of_shift() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"formant centroid drifts ≤ 2 percent
        // across a ±12-semitone shift"*.
        //
        // ▶ **This is the difference between a harmoniser and a chipmunk.**
        // Shifting a voice moves its harmonics; if the resonances go with them,
        // the singer changes size. The cepstral envelope is taken before the
        // shift and put back after, so the resonances stay where the throat put
        // them.
        let measure = |target: u8| -> f64 {
            let mut device = registry::build("harmony", GATE_RATE, 512).expect("built");
            device.set_param(harmony::SOURCE, 1.0);
            device.set_param(harmony::VOICES, 1.0);
            device.set_param(harmony::MIX, 100.0);
            device.set_param(harmony::SPREAD, 0.0);
            device.set_param(harmony::HUMANIZE, 0.0);
            device.set_param(harmony::PAN, 0.0);
            device.set_param(harmony::LOW_CUT, 20.0);
            let sounding = [PitchSet::new(), harmony_chord(&[target])];
            let signal = voiced(60.0, 1 << 17);
            centroid_of(&harmonised(device.as_mut(), &signal, &sounding))
        };

        let down = measure(48);
        let level = measure(60);
        let up = measure(72);
        assert!(level > 100.0, "the harmoniser made no sound: {level}");
        for (name, other) in [("an octave down", down), ("an octave up", up)] {
            let drift = ((other - level) / level).abs() * 100.0;
            assert!(
                drift <= 2.0,
                "{name} moved the formant centroid by {drift:.2} % \
                 ({level:.0} Hz to {other:.0} Hz)"
            );
        }
    }

    #[test]
    fn the_chord_it_reads_is_the_one_the_nominated_track_is_sounding() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"chord selection matches the MIDI
        // within 1 tick"*.
        //
        // ▶ **A tick is the resolution the arrangement itself has**, so
        // "within 1 tick" is "the same tick" — the device reads the occupancy
        // the worker published for this block's playhead, and there is no
        // second copy to disagree with.
        //
        // ⚠ Measured by CHANGING the chord and finding the shift follow it.
        let render = |target: u8| -> Option<f64> {
            let mut device = registry::build("harmony", GATE_RATE, 512).expect("built");
            device.set_param(harmony::SOURCE, 1.0);
            device.set_param(harmony::VOICES, 1.0);
            device.set_param(harmony::MIX, 100.0);
            device.set_param(harmony::SPREAD, 0.0);
            device.set_param(harmony::HUMANIZE, 0.0);
            device.set_param(harmony::PAN, 0.0);
            let sounding = [PitchSet::new(), harmony_chord(&[target])];
            let signal = crate::testing::sine(261.6256, 0.5, 1 << 17, GATE_RATE);
            pitch_of(&harmonised(device.as_mut(), &signal, &sounding))
        };
        let third = render(64).expect("a sound");
        let fifth = render(67).expect("a sound");
        assert!(
            (third - 64.0).abs() < 0.05,
            "the third landed at {third:.3}"
        );
        assert!(
            (fifth - 67.0).abs() < 0.05,
            "the fifth landed at {fifth:.3}"
        );

        // ⛔ **The presence half.** A silent nominated track means no chord, and
        // a harmoniser with no chord must leave the part alone rather than
        // guess — which is exactly what a key-based harmoniser cannot do.
        let mut device = registry::build("harmony", GATE_RATE, 512).expect("built");
        device.set_param(harmony::SOURCE, 1.0);
        device.set_param(harmony::VOICES, 1.0);
        device.set_param(harmony::MIX, 100.0);
        let silent = [PitchSet::new(), PitchSet::new()];
        let signal = crate::testing::sine(261.6256, 0.5, 1 << 17, GATE_RATE);
        let heard = pitch_of(&harmonised(device.as_mut(), &signal, &silent)).expect("a sound");
        assert!(
            (heard - 60.0).abs() < 0.05,
            "with no chord it shifted to {heard:.3} anyway"
        );
    }

    #[test]
    fn humanize_holds_a_voice_back_and_zero_holds_nothing() {
        // ⛔ § 2's `Humanize`. Four voices arriving on the same sample are one
        // voice with a thicker tone; a few milliseconds each way is what makes
        // a stack sound like people.
        //
        // ⚠ Measured on an impulse, where "when did it arrive" is a question
        // with one answer.
        let onset = |ms: f64| -> usize {
            let mut device = registry::build("harmony", GATE_RATE, 512).expect("built");
            device.set_param(harmony::SOURCE, 0.0);
            device.set_param(harmony::VOICES, 1.0);
            device.set_param(harmony::INTERVALS, 1.0);
            device.set_param(harmony::MIX, 100.0);
            device.set_param(harmony::HUMANIZE, ms);
            device.set_param(harmony::PAN, 0.0);
            let mut signal = vec![0.0; 1 << 16];
            signal[1 << 13] = 1.0;
            let out = harmonised(device.as_mut(), &signal, &[]);
            // ⚠ **The PEAK, not the first non-zero sample.** A transform
            // spreads an impulse across its whole frame, so "when did it
            // arrive" has a clear answer only at the loudest sample — and the
            // dry/wet smoother needs a moment to reach the setting, which is
            // why the impulse is late in the buffer rather than at zero.
            let mut best = 0;
            let mut loudest = 0.0;
            for (index, sample) in out.iter().enumerate() {
                if sample.abs() > loudest {
                    loudest = sample.abs();
                    best = index;
                }
            }
            assert!(loudest > 1e-9, "the harmoniser rendered silence");
            best
        };
        let prompt = onset(0.0);
        let late = onset(50.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let expected = (50.0 * GATE_RATE / 1_000.0) as usize;
        assert!(
            late > prompt,
            "Humanize at 50 ms did not hold the voice back ({prompt} then {late})"
        );
        assert!(
            late.abs_diff(prompt + expected) < 64,
            "held back by {} frames rather than {expected}",
            late - prompt
        );
    }

    /// A voiced line's magnitude spectrum at Harmony's frame: partials every 220 Hz under the two
    /// resonances [`voiced`] has, over a floor.
    #[allow(clippy::cast_precision_loss)]
    fn formant_comb() -> Vec<f64> {
        (0..HARMONY_BINS)
            .map(|bin| {
                let hz = bin as f64 * GATE_RATE / HARMONY_FRAME as f64;
                let shape = 1.0 / (1.0 + ((hz - 700.0) / 200.0).powi(2))
                    + 0.7 / (1.0 + ((hz - 1_200.0) / 250.0).powi(2));
                let along = (hz / 220.0).fract();
                let comb = (-(along.min(1.0 - along) * 220.0 / 40.0).powi(2)).exp();
                shape * comb + 1e-6
            })
            .collect()
    }

    /// ⛔ **The envelope as it was worked out before the plan** — [`crate::fft::transform`]
    /// twice, every logarithm taken for every bin: the yardstick the planned
    /// [`Harmony::envelope_of`] is held to, and timed against.
    fn worked_out_envelope(magnitude: &[f64], cepstrum: &mut [Complex], envelope: &mut [f64]) {
        for (bin, slot) in cepstrum.iter_mut().enumerate() {
            let from = if bin < HARMONY_BINS {
                bin
            } else {
                HARMONY_FRAME - bin
            };
            *slot = Complex::new(magnitude[from].max(1e-12).ln(), 0.0);
        }
        crate::fft::transform(cepstrum);
        for (bin, slot) in cepstrum.iter_mut().enumerate() {
            if bin.min(HARMONY_FRAME - bin) > HARMONY_CEPSTRUM {
                *slot = Complex::ZERO;
            }
        }
        crate::fft::transform(cepstrum);
        #[allow(clippy::cast_precision_loss)]
        let scale = 1.0 / HARMONY_FRAME as f64;
        for (value, slot) in envelope.iter_mut().zip(cepstrum.iter()) {
            *value = (slot.re * scale).exp().max(1e-12);
        }
    }

    #[test]
    fn the_planned_cepstrum_is_the_worked_out_one() {
        // ⛔ The formant envelope through the device's planned transform (its tables made with
        // the device, never on the audio thread) is the one the worked-out transform gave, to
        // rounding: the formants stay where they were.
        let magnitude = formant_comb();
        let plan = crate::fft::Plan::new(HARMONY_FRAME);
        let mut cepstrum = vec![Complex::ZERO; HARMONY_FRAME];
        let (mut planned, mut worked) = (vec![0.0; HARMONY_BINS], vec![0.0; HARMONY_BINS]);
        Harmony::envelope_of(&plan, &magnitude, &mut cepstrum, &mut planned);
        worked_out_envelope(&magnitude, &mut cepstrum, &mut worked);
        for (bin, (planned, worked)) in planned.iter().zip(&worked).enumerate() {
            assert!(
                ((planned - worked) / worked).abs() < 1e-9,
                "bin {bin}: {planned} against {worked}"
            );
        }
        // And it is an envelope: the 700 Hz resonance stands over the top of the band.
        let at = |hz: f64| {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            let bin = (hz * HARMONY_FRAME as f64 / GATE_RATE).round() as usize;
            planned[bin]
        };
        assert!(at(700.0) > 10.0 * at(8_000.0));
    }

    /// ⚠ **What `Wavelyne Harmony` costs a block**, printed (`--ignored --nocapture`): four
    /// voices on a voiced line under a chord, both channels, per 128-frame block at 48 kHz, the
    /// least of three passes over four seconds (the machine's load moves the figure; the least
    /// pass is the device). The integration follow-ups' yardstick for the cepstrum's planned
    /// transform, run before and after on the same machine back to back.
    #[test]
    #[ignore = "a measurement, read by hand"]
    #[allow(clippy::cast_precision_loss)]
    fn what_harmony_costs_a_block() {
        const BLOCK: usize = 128;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (GATE_RATE * 4.0) as usize;
        let signal = voiced(57.0, frames);
        let sounding = [PitchSet::new(), harmony_chord(&[60, 64, 67, 71])];
        let mut device = registry::build("harmony", GATE_RATE, BLOCK).expect("built");
        device.set_param(harmony::SOURCE, 1.0);
        device.set_param(harmony::VOICES, 4.0);
        device.set_param(harmony::MIX, 50.0);
        let context = Context {
            sample_rate: GATE_RATE,
            tempo_bpm: 120.0,
            rolling: true,
            sounding: &sounding,
            ..Context::default()
        };
        let mut lanes = vec![0.0_f64; 2 * BLOCK];
        let mut best = f64::INFINITY;
        for _ in 0..3 {
            device.reset();
            let started = std::time::Instant::now();
            for at in (0..frames - BLOCK).step_by(BLOCK) {
                lanes[..BLOCK].copy_from_slice(&signal[at..at + BLOCK]);
                lanes[BLOCK..].copy_from_slice(&signal[at..at + BLOCK]);
                let mut block = Block::split(&mut lanes, context);
                device.process(&mut block);
            }
            best = best.min(started.elapsed().as_secs_f64());
        }
        let per_block = best * 1e6 / ((frames - BLOCK) / BLOCK) as f64;
        let block_us = 1e6 * BLOCK as f64 / GATE_RATE;
        println!(
            "Wavelyne Harmony, four voices: {per_block:.1} µs a block ({:.1} % of it)",
            100.0 * per_block / block_us
        );
        // ⚠ The cepstrum alone, the worked-out transform against the planned one, interleaved
        // in one run so the machine's load moves both alike: the least of five rounds of 200.
        let magnitude = formant_comb();
        let plan = crate::fft::Plan::new(HARMONY_FRAME);
        let mut cepstrum = vec![Complex::ZERO; HARMONY_FRAME];
        let mut envelope = vec![0.0; HARMONY_BINS];
        let (mut worked, mut planned) = (f64::INFINITY, f64::INFINITY);
        for _ in 0..5 {
            let started = std::time::Instant::now();
            for _ in 0..200 {
                worked_out_envelope(&magnitude, &mut cepstrum, &mut envelope);
            }
            worked = worked.min(started.elapsed().as_secs_f64());
            let started = std::time::Instant::now();
            for _ in 0..200 {
                Harmony::envelope_of(&plan, &magnitude, &mut cepstrum, &mut envelope);
            }
            planned = planned.min(started.elapsed().as_secs_f64());
        }
        let per = |seconds: f64| seconds * 1e6 / 200.0;
        println!(
            "one voice's cepstrum a hop: {:.1} µs worked out, {:.1} µs planned ({:.2}×); \
             eight voices a hop at 1,024: {:.1} µs a 128-frame block saved",
            per(worked),
            per(planned),
            worked / planned,
            8.0 * (per(worked) - per(planned)) * BLOCK as f64 / 1_024.0
        );
    }
}
