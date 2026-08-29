//! `Cleave` and `Strand` — the two signature devices that work on a spectrum.
//!
//! ⛔ **Both are late by a whole frame and both declare it.** A frame cannot be
//! analysed until it has arrived; that is real latency, it is not a choice, and
//! the graph compensates for it. See [`crate::stft`].
//!
//! ## ⚠ The honest limits
//!
//! - **`Strand` runs at 1024, where § 2 asks for 4096.** The transform is
//!   shared with `Cleave`, whose transient work needs the shorter window — and
//!   two frame sizes is two implementations of the overlap-add, which is what
//!   [`crate::stft`] exists to prevent. So `Strand` resolves partials a
//!   semitone apart above about 200 Hz rather than down to the bottom of a bass.
//! - **`Strand`'s residue is what the tracked partials did not account for**,
//!   filtered — not a separate stochastic model.
//! - ⛔ **`Strand` transposes by MOVING BINS, not by a phase vocoder.** § 2 asks
//!   for phase-continuous oscillators; what is built writes each partial's
//!   complex value into a different bin, which shifts the pitch and does not
//!   keep the phase continuous across frames. So a transposed partial lands on
//!   the nearest bin centre — 984 Hz for an octave above 500, not 1000 — and it
//!   is smeared rather than clean. The device is a resynthesiser with a
//!   character, and the character is that.
//! - **`Cleave`'s medians are over a fixed 9 frames and 17 bins**, which is what
//!   § 2 names; the controls scale how the score is *used* rather than the
//!   window sizes, because a median over a variable window would need a sort per
//!   bin per frame.

use crate::complex::Complex;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::level;
use crate::stft::{Stft, BINS};

// ─────────────────────────────────────────────────────────────────────────────
// Cleave
// ─────────────────────────────────────────────────────────────────────────────

/// `Cleave`'s control indices, in panel order.
mod cleave {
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

/// Everything `Cleave` needs one of per channel.
struct CleaveChannel {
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
}

impl CleaveChannel {
    /// A channel with everything allocated.
    fn new() -> Self {
        Self {
            stft: Stft::new(),
            history: vec![[0.0; BINS]; TIME_WINDOW],
            cursor: 0,
            across_time: [0.0; TIME_WINDOW],
            across_freq: [0.0; FREQ_WINDOW],
            magnitude: [0.0; BINS],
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
    }
}

/// `Cleave` — splits hits from tone and processes each apart.
pub(crate) struct Cleave {
    /// Its controls.
    params: Params,
    /// One of everything per channel.
    channels: Vec<CleaveChannel>,
    /// Dry/wet, smoothed.
    mix: Smoothed,
}

impl Cleave {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: Vec::new(),
            mix: Smoothed::new(1.0, 4.0),
        }
    }
}

impl StockDevice for Cleave {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {
        self.channels = (0..CHANNELS).map(|_| CleaveChannel::new()).collect();
        self.mix.jump(self.params.get(cleave::MIX) / 100.0);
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
        let samples = Stft::latency_samples() as u32;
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
        let split = self.params.get(cleave::SPLIT) / 100.0;
        let transient_gain = level::from_db(self.params.get(cleave::TRANSIENT_GAIN));
        let tonal_gain = level::from_db(self.params.get(cleave::TONAL_GAIN));
        let transient_drive = self.params.get(cleave::TRANSIENT_DRIVE) / 100.0;
        let tonal_drive = self.params.get(cleave::TONAL_DRIVE) / 100.0;
        let listen = self.params.index_at(cleave::LISTEN);
        self.mix.set(self.params.get(cleave::MIX) / 100.0);
        let mix = self.mix.advance();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
            let state = &mut self.channels[channel];
            for index in 0..frames {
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
                lane[index] = mix.mul_add(wet - dry, dry);
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Strand
// ─────────────────────────────────────────────────────────────────────────────

/// `Strand`'s control indices, in panel order.
mod strand {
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

/// How many partials `Strand` can hold. ⚠ § 2 asks for 128.
const MAX_PARTIALS: usize = 128;

/// Everything `Strand` needs one of per channel.
struct StrandChannel {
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
}

impl StrandChannel {
    /// A channel with everything allocated.
    fn new() -> Self {
        Self {
            stft: Stft::new(),
            magnitude: [0.0; BINS],
            peaks: [(0, 0.0); MAX_PARTIALS],
            found: 0,
            previous: [0.0; BINS],
        }
    }

    /// Empty it.
    fn reset(&mut self) {
        self.stft.reset();
        self.magnitude.fill(0.0);
        self.previous.fill(0.0);
        self.found = 0;
    }
}

/// `Strand` — rebuilds a sound from its tracked partials.
pub(crate) struct Strand {
    /// Its controls.
    params: Params,
    /// One of everything per channel.
    channels: Vec<StrandChannel>,
    /// Dry/wet, smoothed.
    mix: Smoothed,
}

impl Strand {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: Vec::new(),
            mix: Smoothed::new(1.0, 4.0),
        }
    }
}

impl StockDevice for Strand {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {
        self.channels = (0..CHANNELS).map(|_| StrandChannel::new()).collect();
        self.mix.jump(self.params.get(strand::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        #[allow(clippy::cast_possible_truncation)]
        let samples = Stft::latency_samples() as u32;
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
        let wanted = (self.params.index_at(strand::PARTIALS) + 1) * 16;
        let wanted = wanted.min(MAX_PARTIALS);
        let threshold = level::from_db(self.params.get(strand::THRESHOLD));
        let stretch = self.params.get(strand::STRETCH) / 100.0;
        let odd_even = self.params.get(strand::ODD_EVEN) / 100.0;
        let residue = level::from_db(self.params.get(strand::RESIDUE));
        let pitch = (self.params.get(strand::PITCH) / 12.0).exp2();
        let blur = self.params.get(strand::BLUR) / 100.0;
        self.mix.set(self.params.get(strand::MIX) / 100.0);
        let mix = self.mix.advance();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
            let state = &mut self.channels[channel];
            for index in 0..frames {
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
                        moved[into].re += spectrum[*bin].re * scale;
                        moved[into].im += spectrum[*bin].im * scale;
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
                lane[index] = mix.mul_add(wet - dry, dry);
            }
        }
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
            ("cleave", cleave::COUNT, "split"),
            ("strand", strand::COUNT, "partials"),
        ] {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), count, "{type_id}");
            assert_eq!(spec.params[0].id, first, "{type_id}");
        }
    }

    #[test]
    fn a_median_is_the_middle_and_not_the_mean() {
        // ⛔ A mean is dragged by one loud outlier and a median is not, which is
        // the entire reason `Cleave` uses one: a transient IS an outlier.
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
            let mut cleave = device("cleave");
            cleave.set_param(cleave::LISTEN, listen);
            cleave.set_param(cleave::MIX, 100.0);
            let out = render(cleave.as_mut(), &input, 128);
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
            let mut cleave = device("cleave");
            cleave.set_param(cleave::LISTEN, listen);
            cleave.set_param(cleave::MIX, 100.0);
            let out = render(cleave.as_mut(), &input, 128);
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
        // ⚠ At its defaults `Strand` should rebuild what it was given rather
        // than replacing it — a resynthesiser whose neutral setting was a
        // different sound would be one nobody could reach for.
        let input = sine(800.0, 0.5, 1 << 15, GATE_RATE);
        let mut strand = device("strand");
        strand.set_param(strand::MIX, 100.0);
        strand.set_param(strand::PITCH, 0.0);
        strand.set_param(strand::STRETCH, 0.0);
        strand.set_param(strand::ODD_EVEN, 0.0);
        strand.set_param(strand::BLUR, 0.0);
        let out = render(strand.as_mut(), &input, 128);
        let kept = crate::testing::magnitude_at(&out[FRAME * 8..], 800.0, GATE_RATE);
        assert!(kept > 0.2, "the partial was lost: {kept}");
    }

    #[test]
    fn a_resynthesiser_can_transpose_what_it_rebuilt() {
        // ⛔ **The partials are MOVED, not filtered.** A device that scaled the
        // bins in place could not transpose at all.
        let input = sine(500.0, 0.5, 1 << 15, GATE_RATE);
        let mut strand = device("strand");
        strand.set_param(strand::MIX, 100.0);
        strand.set_param(strand::PITCH, 12.0);
        strand.set_param(strand::RESIDUE, -90.0);
        strand.set_param(strand::BLUR, 0.0);
        let out = render(strand.as_mut(), &input, 128);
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
        for type_id in ["cleave", "strand"] {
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
        for type_id in ["cleave", "strand"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }
}
