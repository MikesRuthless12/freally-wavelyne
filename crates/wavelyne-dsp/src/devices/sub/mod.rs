//! ⛔⛔ **`Wavelyne Sub` — low end a track is missing, made from the track itself** (TASK-605–607,
//! TASK-610; PRD FR-195, FR-197; `build-prompts-guide.md` § F-41).
//!
//! ## The signal path
//!
//! The input (its **Input** gain) goes two ways. The **detector** — its range set by **High
//! Pass** and **Low Pass** — feeds the two generators: **Sub 1** ([`follow`]), a sine at the
//! source's own fundamental (or a frequency held), aligned in phase to it; **Sub 2** ([`band`]),
//! a band of the source moved down an octave (or any number of semitones), by one of three
//! methods. The source, with its band under the **Crossover** taken away when **Low Mute** is on,
//! is summed with the two subs; **Steady** ([`steady`]) evens what lies under 150 Hz; **Tone**
//! ([`tone`]) saturates it all so a phone hears it; **Blend** mixes it against the source; then
//! the **Output**. A solo plays its generator alone; **Bypass** plays the source, delayed by the
//! same latency, so nothing moves in time when it is pressed.
//!
//! ## ⛔ Its latency, declared
//!
//! Sub 2's method decides it — Best a frame (2 048 samples at 48 kHz), Balanced half a grain
//! (Light, which had none, is retired) — and Tone's oversampler adds its round trip while Oversample is on. The source and
//! Sub 1 (which has none of its own) are delayed to meet Sub 2, and
//! [`StockDevice::latency_samples`] says the sum. ⚠ It changes only with Quality and Oversample,
//! never with a gain or a switch a producer rides, so turning Sub 2 on mid-song moves nothing.
//!
//! ## ⛔ The pair (TASK-610)
//!
//! **Crossover** is the one `Wavelyne Width` shares when the two are linked: the project holds
//! the two equal, and Width widens nothing under it.
//!
//! ## Its face
//!
//! The low-end analyser, 10–320 Hz, the source and each sub in its own colour; the pitch Sub 1
//! hears, in hertz or as a note (**Readout**); the levels in and out. **Resolution** is the
//! analyser's — the picture and its CPU, ⛔ never the sound
//! (`the_analysers_resolution_never_changes_the_sound`).

mod band;
mod follow;
mod steady;
#[cfg(test)]
mod tests;
mod tone;

use wavelyne_studio::lowend::Svf;

use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{DryPath, Params, Smoothed};

use band::{Band, Quality};
use follow::{Follow, Mode};
use steady::Steady;
use tone::{Character, Tone};

/// `Wavelyne Sub`'s control indices.
pub(crate) mod controls {
    /// Sub 1's level, dB.
    pub(crate) const SUB1_GAIN: usize = 0;
    /// Sub 2's level, dB.
    pub(crate) const SUB2_GAIN: usize = 1;
    /// Tone's amount, %.
    pub(crate) const TONE: usize = 2;
    /// Steady's amount, %.
    pub(crate) const STEADY: usize = 3;
    /// The processed against the source, %.
    pub(crate) const BLEND: usize = 4;
    /// The last gain, dB.
    pub(crate) const OUTPUT: usize = 5;
    /// Sub 1 on.
    pub(crate) const SUB1_ON: usize = 6;
    /// Track or Fixed.
    pub(crate) const SUB1_MODE: usize = 7;
    /// Fixed's frequency, Hz.
    pub(crate) const SUB1_FREQ: usize = 8;
    /// How fast it follows, ms.
    pub(crate) const ATTACK: usize = 9;
    /// How long it rings, ms.
    pub(crate) const DECAY: usize = 10;
    /// Sub 1 phase-locked to the source.
    pub(crate) const ALIGN: usize = 11;
    /// The source's band under the crossover taken away.
    pub(crate) const LOW_MUTE: usize = 12;
    /// Sub 1 alone.
    pub(crate) const SUB1_SOLO: usize = 13;
    /// Hz or Note, on the face. ⚠ Read by the face through its id; the DSP never reads it.
    #[cfg(test)]
    pub(crate) const READOUT: usize = 14;
    /// Sub 2 on.
    pub(crate) const SUB2_ON: usize = 15;
    /// Where Sub 2 lands, Hz.
    pub(crate) const SUB2_FREQ: usize = 16;
    /// Sub 2's detection band, octaves.
    pub(crate) const SUB2_WIDTH: usize = 17;
    /// Sub 2's smoothing, %.
    pub(crate) const SMOOTH: usize = 18;
    /// How far down, semitones.
    pub(crate) const SHIFT: usize = 19;
    /// Normal or Inverted.
    pub(crate) const POLARITY: usize = 20;
    /// Sub 2 alone.
    pub(crate) const SUB2_SOLO: usize = 21;
    /// Sub 2 per side.
    pub(crate) const STEREO: usize = 22;
    /// Best or Balanced (Light retired, 2026-12-07: its saved index opens on Balanced).
    pub(crate) const QUALITY: usize = 23;
    /// Tube, Tape, Transistor or Rectifier.
    pub(crate) const CHARACTER: usize = 24;
    /// Tone at 4×.
    pub(crate) const OVERSAMPLE: usize = 25;
    /// The detector's high-pass, Hz.
    pub(crate) const HIGH_PASS: usize = 26;
    /// The detector's low-pass, Hz.
    pub(crate) const LOW_PASS: usize = 27;
    /// Low Mute's crossover — the pair's shared one, Hz.
    pub(crate) const CROSSOVER: usize = 28;
    /// The first gain, dB.
    pub(crate) const INPUT: usize = 29;
    /// The analyser's resolution. ⚠ The face's alone — ⛔ never the sound.
    #[cfg(test)]
    pub(crate) const RESOLUTION: usize = 30;
    /// The source, untouched (delayed by the latency).
    pub(crate) const BYPASS: usize = 31;
    /// How many controls it has.
    #[cfg(test)]
    pub(crate) const COUNT: usize = BYPASS + 1;
}

/// The meters' fall, seconds.
const METER_FALL_S: f64 = 0.3;
/// Bypass, the solos, Low Mute, Steady and Tone's DC blocker crossfade over this, seconds.
const SWITCH_S: f64 = 0.01;
/// The detector's filters' Q (Butterworth).
const Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// `db` as a gain, and the bottom of Sub 1's and Sub 2's travel as nothing.
fn gain_of(db: f64) -> f64 {
    if db <= -60.0 {
        0.0
    } else {
        crate::level::from_db(db)
    }
}

/// `x` brought into −π … π — Sub 1's turn and Sub 2's phases alike.
fn wrapped(x: f64) -> f64 {
    use core::f64::consts::{PI, TAU};
    (x + PI).rem_euclid(TAU) - PI
}

/// ⛔⛔ **WHERE EACH OF SUB'S READINGS SITS** in the eight [`StockDevice::readings`] hands over —
/// the one place their order is written. The face's reader (`wavelyne_app::subview`) reads
/// through these names, so a reordered slot is a compile error there, never two meters swapped.
pub mod reading {
    /// The pitch Sub 1 plays, Hz.
    pub const PITCH_HZ: usize = 0;
    /// Whether a pitch is heard (Track): 1.0 or 0.0 — always 1.0 in Fixed.
    pub const VOICED: usize = 1;
    /// Sub 1's level, dBFS.
    pub const SUB1_DB: usize = 2;
    /// Sub 2's level, dBFS.
    pub const SUB2_DB: usize = 3;
    /// Where Sub 2 lands, Hz.
    pub const SUB2_HZ: usize = 4;
    /// Steady's deepest cut now, dB (0 or less).
    pub const STEADY_DB: usize = 5;
    /// The input's peak, dBFS.
    pub const INPUT_DB: usize = 6;
    /// The output's peak, dBFS.
    pub const OUTPUT_DB: usize = 7;
}

/// `Wavelyne Sub`.
pub(crate) struct Sub {
    params: Params,
    rate: f64,
    max_block: usize,
    follow: Follow,
    band: Band,
    steady: Steady,
    tone: Tone,
    /// Per channel: the detector's high-pass and low-pass.
    detect: [[Svf; 2]; CHANNELS],
    /// Per channel: Low Mute's Linkwitz–Riley high side (a shared first section, a second).
    mute: [[Svf; 2]; CHANNELS],
    /// The source and Sub 1, delayed to meet Sub 2.
    dry: [DryPath; CHANNELS],
    sub1_line: DryPath,
    /// The source, further delayed to meet Tone, for Blend.
    blend_line: [DryPath; CHANNELS],
    /// The raw input, delayed by the whole latency, for Bypass.
    raw_line: [DryPath; CHANNELS],
    input: Smoothed,
    output: Smoothed,
    sub1: Smoothed,
    sub2: Smoothed,
    blend: Smoothed,
    mute_mix: Smoothed,
    bypass: Smoothed,
    solo1: Smoothed,
    solo2: Smoothed,
    solo_any: Smoothed,
    /// ⛔ How much of Steady is heard, 0 … 1: in while its Amount is above 0, out at 0. ▶ It was
    /// ticked only while its Amount was above 0, so crossing 0 jumped between the plain sum and
    /// its all-pass-turned bands (`steady_switches_at_nothing_without_a_click`, red first).
    steady_mix: Smoothed,
    /// ⛔ Steady and Sub 2's band are not ticked while they are not heard, and each is emptied as
    /// it stops, so it starts again from silence — never from what it held when it stopped, which
    /// coming back it played (`sub2_back_on_never_replays_the_passage_before_it_went_off`, red
    /// first). These say they are stopped.
    steady_idle: bool,
    band_idle: bool,
    /// The latency Sub 2's method and Tone add, samples.
    latency_band: usize,
    latency_tone: usize,
    /// ⚠ A control moved since the stages were last worked: the next block works them, once.
    dirty: bool,
    /// The meters.
    input_peak: f64,
    output_peak: f64,
    meter_pole: f64,
    /// Where a block is worked before Tone, and the source for Blend beside it.
    scratch: [Vec<f64>; CHANNELS],
    blend_dry: [Vec<f64>; CHANNELS],
}

impl Sub {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let switch = || Smoothed::seconds(0.0, SWITCH_S);
        let mut device = Self {
            params: Params::new(spec),
            rate: 48_000.0,
            max_block: 512,
            follow: Follow::new(48_000.0),
            band: Band::new(48_000.0),
            steady: Steady::new(48_000.0),
            tone: Tone::new(48_000.0, 512),
            detect: [[Svf::default(); 2]; CHANNELS],
            mute: [[Svf::default(); 2]; CHANNELS],
            dry: [DryPath::default(), DryPath::default()],
            sub1_line: DryPath::default(),
            blend_line: [DryPath::default(), DryPath::default()],
            raw_line: [DryPath::default(), DryPath::default()],
            input: Smoothed::glide(1.0),
            output: Smoothed::glide(1.0),
            sub1: Smoothed::glide(0.0),
            sub2: Smoothed::glide(0.0),
            blend: Smoothed::glide(1.0),
            mute_mix: switch(),
            bypass: switch(),
            solo1: switch(),
            solo2: switch(),
            solo_any: switch(),
            steady_mix: switch(),
            steady_idle: true,
            band_idle: true,
            latency_band: 0,
            latency_tone: 0,
            dirty: false,
            input_peak: 0.0,
            output_peak: 0.0,
            meter_pole: 0.0,
            scratch: [Vec::new(), Vec::new()],
            blend_dry: [Vec::new(), Vec::new()],
        };
        device.prepare(48_000.0, 512);
        device
    }

    fn quality(&self) -> Quality {
        match self.params.index_at(controls::QUALITY) {
            0 => Quality::Best,
            _ => Quality::Balanced,
        }
    }

    fn character(&self) -> Character {
        match self.params.index_at(controls::CHARACTER) {
            1 => Character::Tape,
            2 => Character::Transistor,
            3 => Character::Rectifier,
            _ => Character::Tube,
        }
    }

    /// ⛔ **The controls, worked into every stage.** ⚠ Arithmetic and resets only: a knob turned
    /// on the audio thread allocates nothing.
    fn apply_controls(&mut self, jump: bool) {
        self.dirty = false;
        let p = &self.params;
        let mode = if p.index_at(controls::SUB1_MODE) == 1 {
            Mode::Fixed
        } else {
            Mode::Track
        };
        self.follow.set(
            mode,
            p.get(controls::SUB1_FREQ),
            p.get(controls::ATTACK),
            p.get(controls::DECAY),
            p.on(controls::ALIGN),
        );
        self.band.set(
            self.quality(),
            p.get(controls::SUB2_FREQ),
            p.get(controls::SUB2_WIDTH),
            p.get(controls::SMOOTH) / 100.0,
            p.get(controls::SHIFT),
            p.on(controls::STEREO),
        );
        self.steady.set(p.get(controls::STEADY) / 100.0);
        self.tone.set(
            self.character(),
            p.get(controls::TONE) / 100.0,
            p.on(controls::OVERSAMPLE),
        );
        let (high_pass, low_pass, crossover) = (
            p.get(controls::HIGH_PASS),
            p.get(controls::LOW_PASS),
            p.get(controls::CROSSOVER),
        );
        for channel in 0..CHANNELS {
            self.detect[channel][0].tune(high_pass, Q, self.rate);
            self.detect[channel][1].tune(low_pass.max(high_pass), Q, self.rate);
            for filter in &mut self.mute[channel] {
                filter.tune(crossover, Q, self.rate);
            }
        }
        let on = |index: usize| if p.on(index) { 1.0 } else { 0.0 };
        let (solo1, solo2) = (on(controls::SUB1_SOLO), on(controls::SUB2_SOLO));
        let polarity = if p.index_at(controls::POLARITY) == 1 {
            -1.0
        } else {
            1.0
        };
        let aims = [
            gain_of(p.get(controls::INPUT)),
            gain_of(p.get(controls::OUTPUT)),
            on(controls::SUB1_ON) * gain_of(p.get(controls::SUB1_GAIN)),
            on(controls::SUB2_ON) * gain_of(p.get(controls::SUB2_GAIN)) * polarity,
            p.get(controls::BLEND) / 100.0,
            on(controls::LOW_MUTE),
            on(controls::BYPASS),
            solo1,
            solo2,
            solo1.max(solo2),
            if self.steady.active() { 1.0 } else { 0.0 },
        ];
        // ⛔ A knob moved glides; a rebuild handed its saved values lands (CRD16, `settle`).
        for (smoothed, aim) in self.smoothed().into_iter().zip(aims) {
            if jump {
                smoothed.jump(aim);
            } else {
                smoothed.set(aim);
            }
        }
        self.apply_latency();
    }

    /// ⛔ **The latency, and the lines that meet it**: only Quality and Oversample move it.
    fn apply_latency(&mut self) {
        self.latency_band = band::latency(self.quality(), self.rate);
        self.latency_tone = Tone::latency(self.params.on(controls::OVERSAMPLE));
        for channel in 0..CHANNELS {
            self.dry[channel].set_delay(self.latency_band);
            self.blend_line[channel].set_delay(self.latency_tone);
            self.raw_line[channel].set_delay(self.latency_band + self.latency_tone);
        }
        self.sub1_line.set_delay(self.latency_band);
    }

    /// Every smoothed value, in the order `apply_controls` aims them.
    fn smoothed(&mut self) -> [&mut Smoothed; 11] {
        [
            &mut self.input,
            &mut self.output,
            &mut self.sub1,
            &mut self.sub2,
            &mut self.blend,
            &mut self.mute_mix,
            &mut self.bypass,
            &mut self.solo1,
            &mut self.solo2,
            &mut self.solo_any,
            &mut self.steady_mix,
        ]
    }

    /// ⛔⛔ **One piece of a block**, no longer than the scratch.
    #[allow(clippy::too_many_lines)]
    fn piece(&mut self, left: &mut [f64], right: &mut [f64]) {
        let frames = left.len().min(right.len());
        for n in 0..frames {
            let input_gain = self.input.advance();
            let x = [left[n], right[n]].map(|v| if v.is_finite() { v * input_gain } else { 0.0 });
            self.input_peak = x[0]
                .abs()
                .max(x[1].abs())
                .max(self.input_peak * self.meter_pole);

            let mut detected = [0.0; CHANNELS];
            for channel in 0..CHANNELS {
                let [high_pass, low_pass] = &mut self.detect[channel];
                detected[channel] = low_pass.tick(high_pass.tick(x[channel]).high).low;
            }
            let mono_detected = 0.5 * (detected[0] + detected[1]);
            let mono = 0.5 * (x[0] + x[1]);

            let sub1 = self.follow.tick(mono_detected, mono) * self.sub1.advance();
            let sub2_gain = self.sub2.advance();
            let sub2 = if self.sub2.rests_at(0.0) {
                if !self.band_idle {
                    self.band.reset();
                    self.band_idle = true;
                }
                [0.0; CHANNELS]
            } else {
                self.band_idle = false;
                self.band.tick(detected).map(|v| v * sub2_gain)
            };
            let sub1 = self.sub1_line.tick(sub1);

            let mute = self.mute_mix.advance();
            let (solo1, solo2, solo_any) = (
                self.solo1.advance(),
                self.solo2.advance(),
                self.solo_any.advance(),
            );
            let mut sum = [0.0; CHANNELS];
            for channel in 0..CHANNELS {
                let dry = self.dry[channel].tick(x[channel]);
                // ⚠ Low Mute's high side runs always, so switching it on starts from a settled
                // filter.
                let [first, second] = &mut self.mute[channel];
                let above = second.tick(first.tick(dry).high).high;
                let source = mute.mul_add(above - dry, dry);
                let generated = sub1 + sub2[channel];
                let together = source + generated;
                let soloed = solo1 * sub1 + solo2 * sub2[channel];
                sum[channel] = solo_any.mul_add(soloed - together, together);
                self.blend_dry[channel][n] = self.blend_line[channel].tick(dry);
            }
            let steady = self.steady_mix.advance();
            if self.steady_mix.rests_at(0.0) {
                if !self.steady_idle {
                    self.steady.reset();
                    self.steady_idle = true;
                }
            } else {
                self.steady_idle = false;
                let steadied = self.steady.tick(sum);
                sum = if steady == 1.0 {
                    steadied
                } else {
                    [0, 1].map(|channel| {
                        steady.mul_add(steadied[channel] - sum[channel], sum[channel])
                    })
                };
            }
            self.scratch[0][n] = sum[0];
            self.scratch[1][n] = sum[1];
        }

        {
            let [scratch_l, scratch_r] = &mut self.scratch;
            self.tone
                .process(&mut scratch_l[..frames], &mut scratch_r[..frames]);
        }

        for n in 0..frames {
            let blend = self.blend.advance();
            let output = self.output.advance();
            let bypass = self.bypass.advance();
            let mut out = [0.0; CHANNELS];
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let dry = self.blend_dry[channel][n];
                let processed = blend.mul_add(self.scratch[channel][n] - dry, dry) * output;
                let held = if lane[n].is_finite() { lane[n] } else { 0.0 };
                let raw = self.raw_line[channel].tick(held);
                // ⛔ Bypass settled: the input itself, delayed by exactly the latency.
                out[channel] = if bypass == 1.0 {
                    raw
                } else {
                    bypass.mul_add(raw - processed, processed)
                };
                lane[n] = out[channel];
            }
            self.output_peak = out[0]
                .abs()
                .max(out[1].abs())
                .max(self.output_peak * self.meter_pole);
        }
    }
}

impl StockDevice for Sub {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.rate = crate::devices::usable_rate(sample_rate);
        self.max_block = max_block.max(1);
        self.follow = Follow::new(self.rate);
        self.band = Band::new(self.rate);
        self.steady = Steady::new(self.rate);
        self.tone = Tone::new(self.rate, self.max_block);
        let most = band::latency(Quality::Best, self.rate) + Tone::latency(true) + 1;
        for channel in 0..CHANNELS {
            self.dry[channel].prepare(most);
            self.blend_line[channel].prepare(most);
            self.raw_line[channel].prepare(most);
        }
        self.sub1_line.prepare(most);
        let rate = self.rate;
        for smoothed in self.smoothed() {
            smoothed.prepare(rate);
        }
        self.meter_pole = crate::filter::time_coefficient(METER_FALL_S, self.rate);
        self.scratch = [vec![0.0; self.max_block], vec![0.0; self.max_block]];
        self.blend_dry = [vec![0.0; self.max_block], vec![0.0; self.max_block]];
        self.settle();
        self.reset();
    }

    /// ⛔ The stages are worked once, at the next block's top — a preset's every control moves
    /// them once, not once a control. ⚠ Two things cannot wait for the block: the latency (the
    /// graph may read it first) and Sub 2's lanes, emptied on a change of method (a method
    /// changed and changed back before a block still empties them).
    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        self.dirty = true;
        match index {
            controls::QUALITY => {
                self.band.set_quality(self.quality());
                self.apply_latency();
            }
            controls::OVERSAMPLE => self.apply_latency(),
            _ => {}
        }
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn settle(&mut self) {
        self.apply_controls(true);
        self.follow.settle();
        self.tone.settle();
    }

    fn latency_samples(&self) -> u32 {
        u32::try_from(self.latency_band + self.latency_tone).unwrap_or(u32::MAX)
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.steady.reduction_db())
    }

    #[allow(clippy::cast_possible_truncation)]
    fn readings(&self, out: &mut [f32; crate::device::READINGS]) -> bool {
        let db = |x: f64| (20.0 * x.max(1e-6).log10()) as f32;
        let (pitch_hz, voiced) = self.follow.pitch();
        out[reading::PITCH_HZ] = pitch_hz as f32;
        out[reading::VOICED] = if voiced { 1.0 } else { 0.0 };
        out[reading::SUB1_DB] = db(self.follow.level() * self.sub1.now().abs());
        out[reading::SUB2_DB] = db(self.band.level() * self.sub2.now().abs());
        out[reading::SUB2_HZ] = self.band.freq() as f32;
        out[reading::STEADY_DB] = self.steady.reduction_db() as f32;
        out[reading::INPUT_DB] = db(self.input_peak);
        out[reading::OUTPUT_DB] = db(self.output_peak);
        true
    }

    fn reset(&mut self) {
        self.follow.reset();
        self.band.reset();
        self.steady.reset();
        self.tone.reset();
        for channel in 0..CHANNELS {
            for filter in self.detect[channel]
                .iter_mut()
                .chain(self.mute[channel].iter_mut())
            {
                filter.reset();
            }
            self.dry[channel].reset();
            self.blend_line[channel].reset();
            self.raw_line[channel].reset();
        }
        self.sub1_line.reset();
        self.input_peak = 0.0;
        self.output_peak = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.dirty {
            self.apply_controls(false);
        }
        let [left, right] = &mut block.lanes;
        let frames = left.len().min(right.len());
        let mut at = 0;
        while at < frames {
            let n = (frames - at).min(self.max_block);
            self.piece(&mut left[at..at + n], &mut right[at..at + n]);
            at += n;
        }
    }
}
