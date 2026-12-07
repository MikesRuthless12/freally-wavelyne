//! ⛔⛔ **SUB 2 — THE BAND SUB** (TASK-606; PRD FR-195; `build-prompts-guide.md` § F-41).
//!
//! A band of the source — **Freq** is where the sub is meant to land, **Width** how wide the
//! detection band is, in octaves — moved down by **Shift** (an octave by default; any number of
//! semitones down to two octaves), **Smooth**ed, its **Polarity** chosen, mono or **Stereo**.
//! The detection band is centred where the shifted band lands from: `Freq ÷ 2^(Shift/12)`.
//!
//! ## ⛔ Three qualities, three methods — each on an engine the product already has
//!
//! - **Best** — a phase vocoder on the product's one STFT (`crate::stft`): every bin's true
//!   frequency from its phase's advance, moved to `ratio ×` itself and re-phased there. A held note
//!   lands to the cent; a chord's band moves as a chord. The most CPU, and a frame's latency.
//! - **Balanced** — the product's one real-time shifter (`crate::shift`, Bass Unison's voices):
//!   two Hann-windowed taps half a grain apart, **the grain made pitch-synchronous**: half of it a
//!   whole number of the detection band's periods, so the two taps read the same point of the
//!   wave and their crossfade cancels nothing. ▶ With Bass Unison's fixed 30 ms grain an octave
//!   down came out at 33.3 Hz for 50 — the grain's sidebands outweighing the sub
//!   (`sub2_lands_a_100_hz_band_an_octave_down_by_every_method`, red first). Held to a fixed
//!   latency by a short line after it, whatever the band.
//! - **Light** — the band's analytic signal from its own detection filter: a TPT state-variable
//!   band-pass's low output is its band output turned exactly −90° at every frequency (the
//!   trapezoidal integrator's), and `√(band² − low·high)` is its amplitude with no ripple. The
//!   amplitude kept, the phase's every step multiplied by the ratio: no latency and next to no CPU,
//!   for one note at a time, which is what a band of a bass mostly is. ⚠ Not the IIR Hilbert pair,
//!   which holds 90° only from 240 Hz at 48 kHz.
//!
//! ⛔ *Never a second pitch tracker or pitch shifter* (§ F-41): Best and Balanced shift on the
//! product's own engines; Light shifts nothing — it re-times a phase it reads.
//!
//! ## Smooth
//!
//! At 0 the generated sub is what the method made — for a transient, nothing added after it. Up
//! from 0, a low-pass closes from 2 kHz toward the sub's own range, and Light's level is smoothed
//! over up to 30 ms: what a sustained source wants.

use std::f64::consts::TAU;

use wavelyne_studio::lowend::Svf;

use super::wrapped;
use crate::complex::Complex;
use crate::device::CHANNELS;
use crate::devices::DryPath;
use crate::shift::Shifter;
use crate::stft::Stft;

/// Which method moves the band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Quality {
    /// The phase vocoder.
    Best,
    /// The two-tap shifter.
    Balanced,
    /// The analytic signal.
    Light,
}

/// Best's frame, in seconds at any rate (2 048 samples at 48 kHz).
const BEST_FRAME_S: f64 = 2_048.0 / 48_000.0;
/// Balanced's grain: aimed at this, and never longer than [`GRAIN_MOST_S`].
const GRAIN_AIM_S: f64 = 0.04;
/// The longest grain — what fixes Balanced's latency.
const GRAIN_MOST_S: f64 = 0.06;
/// Smooth's low-pass at 0 + (it is off at exactly 0), Hz.
const SMOOTH_TOP_HZ: f64 = 2_000.0;
/// Light's level smoothing at 100 %, seconds.
const SMOOTH_LEVEL_S: f64 = 0.03;

/// Best's frame at `rate`: a power of two.
pub(crate) fn best_frame(rate: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let samples = (BEST_FRAME_S * rate).round() as usize;
    samples.next_power_of_two().max(256)
}

/// ⛔ **Balanced's grain for a detection band centred at `centre` Hz**, samples: half of it a
/// whole number of the band's periods, as near [`GRAIN_AIM_S`] as that allows and never past
/// [`GRAIN_MOST_S`] (a band too low for even one period is given the longest grain).
pub(crate) fn grain_for(centre: f64, rate: f64) -> f64 {
    let period = 1.0 / centre.max(1.0);
    let most = (GRAIN_MOST_S / (2.0 * period)).floor();
    if most < 1.0 {
        return GRAIN_MOST_S * rate;
    }
    let periods = (GRAIN_AIM_S / (2.0 * period)).round().clamp(1.0, most);
    2.0 * periods * period * rate
}

/// ⛔ **How late `quality` makes the band sub**, samples — what the device declares.
pub(crate) fn latency(quality: Quality, rate: f64) -> usize {
    match quality {
        Quality::Best => best_frame(rate),
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Quality::Balanced => (GRAIN_MOST_S * rate / 2.0).ceil() as usize + 2,
        Quality::Light => 0,
    }
}

/// ⛔ **Best's phase vocoder**: one channel's bins moved by a ratio, their phases re-made.
#[derive(Clone, Debug)]
struct Vocoder {
    frame: usize,
    hop: usize,
    /// Each bin's phase last frame.
    last_phase: Vec<f64>,
    /// Each output bin's phase, accumulated.
    synth_phase: Vec<f64>,
    /// Scratch: the input's magnitudes and true frequencies, the output's.
    magnitude: Vec<f64>,
    frequency: Vec<f64>,
    out_magnitude: Vec<f64>,
    out_frequency: Vec<f64>,
}

impl Vocoder {
    fn new(frame: usize) -> Self {
        let bins = frame / 2 + 1;
        Self {
            frame,
            hop: frame / 4,
            last_phase: vec![0.0; bins],
            synth_phase: vec![0.0; bins],
            magnitude: vec![0.0; bins],
            frequency: vec![0.0; bins],
            out_magnitude: vec![0.0; bins],
            out_frequency: vec![0.0; bins],
        }
    }

    fn reset(&mut self) {
        self.last_phase.fill(0.0);
        self.synth_phase.fill(0.0);
    }

    /// One frame's spectrum, moved by `ratio`, in place. ⚠ Each loop walks five arrays by
    /// the one bin index, which an iterator would only hide.
    #[allow(clippy::cast_precision_loss, clippy::needless_range_loop)]
    fn shift(&mut self, spectrum: &mut [Complex], ratio: f64) {
        let bins = self.frame / 2 + 1;
        let (frame, hop) = (self.frame as f64, self.hop as f64);
        for k in 0..bins {
            let value = spectrum[k];
            let phase = value.arg();
            let centre = TAU * k as f64 / frame;
            // ⛔ The bin's true frequency: its centre, plus how far its phase ran ahead of the
            // centre's over one hop.
            let ahead = wrapped(phase - self.last_phase[k] - centre * hop);
            self.last_phase[k] = phase;
            self.magnitude[k] = value.abs();
            self.frequency[k] = centre + ahead / hop;
        }
        self.out_magnitude.fill(0.0);
        self.out_frequency.fill(0.0);
        for k in 0..bins {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let target = (k as f64 * ratio).round() as usize;
            if target < bins {
                // ⚠ The loudest bin landing in a target gives it its frequency.
                if self.magnitude[k] > self.out_magnitude[target] {
                    self.out_frequency[target] = self.frequency[k] * ratio;
                }
                self.out_magnitude[target] += self.magnitude[k];
            }
        }
        for k in 0..bins {
            let magnitude = self.out_magnitude[k];
            let frequency = if magnitude > 0.0 {
                self.out_frequency[k]
            } else {
                TAU * k as f64 / frame
            };
            // ⚠ An empty bin's phase still runs on, so a bin that fills again picks up in step;
            // only its sine and cosine, which nothing would hear, are left out.
            self.synth_phase[k] = wrapped(frequency.mul_add(hop, self.synth_phase[k]));
            spectrum[k] = if magnitude > 0.0 {
                Complex::from_angle(self.synth_phase[k]) * magnitude
            } else {
                Complex::ZERO
            };
        }
        // The DC and Nyquist bins of a real signal are real.
        spectrum[0] = Complex::new(spectrum[0].re, 0.0);
        let nyquist = self.frame / 2;
        spectrum[nyquist] = Complex::new(0.0, 0.0);
        Stft::mirror(spectrum);
    }
}

/// One channel's band sub.
#[derive(Clone, Debug)]
struct Lane {
    /// The detection band: two band-passes in cascade.
    detect: [Svf; 2],
    /// Light.
    last_angle: f64,
    out_angle: f64,
    light_level: f64,
    /// Balanced.
    ring: Vec<f64>,
    write: usize,
    shifter: Shifter,
    /// The line that holds Balanced to its one latency, whatever the grain.
    late: DryPath,
    /// Best.
    stft: Stft,
    vocoder: Vocoder,
    /// Smooth's low-pass.
    smooth: Svf,
}

impl Lane {
    fn new(rate: f64) -> Self {
        let frame = best_frame(rate);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let longest = (GRAIN_MOST_S * rate).ceil() as usize;
        let ring = (longest + 8).next_power_of_two();
        let mut late = DryPath::default();
        late.prepare(longest / 2 + 4);
        Self {
            detect: [Svf::default(); 2],
            last_angle: 0.0,
            out_angle: 0.0,
            light_level: 0.0,
            ring: vec![0.0; ring],
            write: 0,
            shifter: Shifter::new(),
            late,
            stft: Stft::with_frame(frame),
            vocoder: Vocoder::new(frame),
            smooth: Svf::default(),
        }
    }

    fn reset(&mut self) {
        for filter in &mut self.detect {
            filter.reset();
        }
        self.last_angle = 0.0;
        self.out_angle = 0.0;
        self.light_level = 0.0;
        self.ring.fill(0.0);
        self.write = 0;
        self.shifter.restart();
        self.late.reset();
        self.stft.reset();
        self.vocoder.reset();
        self.smooth.reset();
    }
}

/// ⛔ **Sub 2.**
#[derive(Clone, Debug)]
pub(crate) struct Band {
    rate: f64,
    quality: Quality,
    stereo: bool,
    /// `2^(shift/12)`.
    ratio: f64,
    /// Balanced's grain now, samples.
    grain: f64,
    /// Where the sub lands, Hz.
    freq: f64,
    /// Smooth, 0 … 1.
    smooth: f64,
    /// The level smoothing's pole (Light).
    level_pole: f64,
    lanes: [Lane; CHANNELS],
    /// The last output's level, for the face.
    level: f64,
    level_pole_meter: f64,
}

impl Band {
    /// ⚠ Allocates (the rings, the frames): off the audio thread.
    pub(crate) fn new(rate: f64) -> Self {
        let mut band = Self {
            rate,
            quality: Quality::Balanced,
            stereo: false,
            ratio: 0.5,
            grain: 0.0,
            freq: 50.0,
            smooth: 0.3,
            level_pole: 0.0,
            lanes: [Lane::new(rate), Lane::new(rate)],
            level: 0.0,
            level_pole_meter: crate::filter::time_coefficient(0.05, rate),
        };
        band.set(Quality::Balanced, 50.0, 1.0, 0.3, -12.0, false);
        band
    }

    /// Its controls: the quality, where the sub lands (Hz), the detection band's width
    /// (octaves), Smooth (0 … 1), the shift (semitones, down) and stereo.
    pub(crate) fn set(
        &mut self,
        quality: Quality,
        freq: f64,
        width_octaves: f64,
        smooth: f64,
        shift: f64,
        stereo: bool,
    ) {
        self.set_quality(quality);
        // ⛔ The right lane stops with Stereo, and is emptied as it stops, so Stereo back on
        // starts it from silence — never from what it held when it stopped, which coming back it
        // played (`sub2_back_on_never_replays_the_passage_before_it_went_off`, red first).
        if self.stereo && !stereo {
            self.lanes[1].reset();
        }
        self.stereo = stereo;
        let shift = shift.clamp(-24.0, -1.0);
        self.ratio = (shift / 12.0).exp2();
        self.freq = freq.clamp(10.0, 1_000.0);
        self.smooth = smooth.clamp(0.0, 1.0);
        let centre = (self.freq / self.ratio).min(self.rate * 0.45);
        let octaves = width_octaves.clamp(0.1, 6.0);
        let spread = octaves.exp2();
        let q = spread.sqrt() / (spread - 1.0);
        let cents = 1_200.0 * self.ratio.log2();
        self.grain = grain_for(centre, self.rate);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let centred = (self.grain / 2.0 + 2.0).round() as usize;
        let catch_up = latency(Quality::Balanced, self.rate).saturating_sub(centred);
        let top = SMOOTH_TOP_HZ * ((self.freq * 1.5) / SMOOTH_TOP_HZ).powf(self.smooth);
        for lane in &mut self.lanes {
            for filter in &mut lane.detect {
                filter.tune(centre, q, self.rate);
            }
            lane.shifter.tune(cents, self.grain);
            lane.late.set_delay(catch_up);
            lane.smooth
                .tune(top, core::f64::consts::FRAC_1_SQRT_2, self.rate);
        }
        self.level_pole = if self.smooth > 0.0 {
            (-1.0 / (self.smooth * SMOOTH_LEVEL_S * self.rate)).exp()
        } else {
            0.0
        };
    }

    /// Its method; ⚠ a change empties the lanes, so one method never plays on another's state.
    pub(crate) fn set_quality(&mut self, quality: Quality) {
        if quality != self.quality {
            for lane in &mut self.lanes {
                lane.reset();
            }
        }
        self.quality = quality;
    }

    /// The level of what it puts out now (unity gain).
    pub(crate) const fn level(&self) -> f64 {
        self.level
    }

    /// Where it lands, Hz.
    pub(crate) const fn freq(&self) -> f64 {
        self.freq
    }

    /// Silence, as new.
    pub(crate) fn reset(&mut self) {
        for lane in &mut self.lanes {
            lane.reset();
        }
        self.level = 0.0;
    }

    /// ⛔⛔ **One sample**: the two sides' detector signals in, the band sub out per side (both
    /// the same, from their mid, unless Stereo).
    #[inline]
    pub(crate) fn tick(&mut self, [left, right]: [f64; CHANNELS]) -> [f64; CHANNELS] {
        let out = if self.stereo {
            [self.lane(0, left), self.lane(1, right)]
        } else {
            let mono = self.lane(0, 0.5 * (left + right));
            [mono, mono]
        };
        let peak = out[0].abs().max(out[1].abs());
        self.level = if peak > self.level {
            peak
        } else {
            self.level_pole_meter.mul_add(self.level - peak, peak)
        };
        out
    }

    /// One side's sample through its lane.
    #[inline]
    fn lane(&mut self, side: usize, x: f64) -> f64 {
        let x = if x.is_finite() { x } else { 0.0 };
        let ratio = self.ratio;
        let lane = &mut self.lanes[side];
        let [first, second] = &mut lane.detect;
        let narrowed = first.k() * first.tick(x).band;
        let last = second.tick(narrowed);
        let k = second.k();
        let band = k * last.band;
        let shifted = match self.quality {
            Quality::Light => {
                // ⛔ `−low` is `band` turned a quarter-turn on: the analytic pair, at its centre.
                let angle = band.atan2(-k * last.low);
                let step = wrapped(angle - lane.last_angle);
                lane.last_angle = angle;
                lane.out_angle = wrapped(ratio.mul_add(step, lane.out_angle));
                let level = last.amplitude(k);
                lane.light_level = self.level_pole.mul_add(lane.light_level - level, level);
                lane.light_level * lane.out_angle.cos()
            }
            Quality::Balanced => {
                let mask = lane.ring.len() - 1;
                lane.ring[lane.write] = band;
                lane.write = (lane.write + 1) & mask;
                let shifted = lane.shifter.read(&lane.ring, lane.write, self.grain);
                lane.late.tick(shifted)
            }
            Quality::Best => {
                let vocoder = &mut lane.vocoder;
                lane.stft
                    .process(band, &mut |spectrum| vocoder.shift(spectrum, ratio))
            }
        };
        if self.smooth > 0.0 {
            lane.smooth.tick(shifted).low
        } else {
            shifted
        }
    }
}
