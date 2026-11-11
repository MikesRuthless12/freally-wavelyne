//! ⛔⛔ **`Wavelyne Bass Unison` — a mono-safe reese** (TASK-443, FR-134; Freally Lowend's
//! plan, its FR-031–FR-040, read in that plan's own folder).
//!
//! ▶ A plain saw or 808 becomes a moving reese: **two to eight detuned voices** (±35 cents),
//! each through a **rotating all-pass** (4–12 stages whose centres sweep at their own phase),
//! spread across the field — and under the **crossover** (40–300 Hz) the sub is summed to
//! mono and left alone, so a club's mono sub and a phone's single speaker both hear all of it.
//!
//! ## ⛔ The signal path
//!
//! A Linkwitz–Riley crossover (two Butterworth state-variable sections a side) splits the bass.
//! **Below:** the two sides summed to mono, delayed to meet the voices, and only detuned when
//! *Low Detune* is on (off by default: a detuned sub beats). **Above:** one ring every voice
//! reads; each voice a pitch shifter — two Hann-windowed taps half a grain apart, the delay
//! ramping at `1 − 2^(cents/1200)` per sample, read with a four-point Hermite — then its
//! all-pass, then panned on the equal-power law. **Width** scales the side; the **Mono Guard**
//! holds the side's energy so the high band's fold-down never loses more than 3 dB; **Weight**
//! is a tanh drive on the voices alone (first-order antiderivative anti-aliasing), so the sub
//! stays clean; **Mix** blends against a dry path delayed by exactly the latency.
//!
//! ## ⛔ Its latency, declared
//!
//! The shifter's taps sweep a grain of [`GRAIN_S`] around its middle, and every voice starts
//! there, so the wet path is centred `grain / 2 + 2` samples late; the sub and the dry are
//! delayed to meet it and [`StockDevice::latency_samples`] says so.
//!
//! ## ⛔ Its presets, which are recipe lines
//!
//! - **Classic Reese** — four voices, slow and wide. `wavelyne:1:bass_unison:NCwyMCwwLjI1LDAsOCw2MCwxMjAsMTAwLDEwMCwwLDAsMQ`
//! - **Neuro Grind** — eight voices driven. `wavelyne:1:bass_unison:OCwzMCwwLjcsMCwxMiw4MCwxNTAsMTEwLDEwMCw5LDAsMQ`
//! - **Wobble Pad** — synced to a bar. `wavelyne:1:bass_unison:NiwyNSwwLjI1LDMsMTAsNzAsMTIwLDEzMCwxMDAsMCwwLDE`
//! - **Halftime Growl** — slow, deep, a little weight. `wavelyne:1:bass_unison:NCwzNSwwLjEyLDAsMTIsOTAsMTAwLDkwLDEwMCw2LDAsMQ`
//! - **808 Widen** — a touch, the 808's sub untouched. `wavelyne:1:bass_unison:MiwxMiwwLjE1LDAsNiw0MCwxNTAsODAsNzAsMCwwLDE`
//! - **Slow Rotation** — two bars a turn. `wavelyne:1:bass_unison:NCwxNSwwLjI1LDQsOCwxMDAsMTIwLDEwMCwxMDAsMCwwLDE`
//! - **Tight Mono Reese** — narrow, safe in a club. `wavelyne:1:bass_unison:NCwxNiwwLjMsMCw2LDUwLDIwMCw0MCwxMDAsMywwLDE`
//! - **Extreme Phase** — everything at once. `wavelyne:1:bass_unison:OCwzNSwzLDAsMTIsMTAwLDYwLDE1MCwxMDAsMTIsMSww`
//!
//! ## ⛔ Its face
//!
//! `StereoField`: what it puts out, with the correlation it measured.

use wavelyne_studio::lowend::Svf;

use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{DryPath, Params, Smoothed};

/// `Wavelyne Bass Unison`'s control indices.
pub(crate) mod controls {
    /// How many voices.
    pub(crate) const VOICES: usize = 0;
    /// The voices' spread, in cents either way.
    pub(crate) const DETUNE: usize = 1;
    /// The rotation's rate when free, in hertz.
    pub(crate) const RATE: usize = 2;
    /// Free, or a turn per so many beats.
    pub(crate) const SYNC: usize = 3;
    /// All-pass stages per voice.
    pub(crate) const STAGES: usize = 4;
    /// How far the all-passes sweep, in percent.
    pub(crate) const ROTATION: usize = 5;
    /// Where the mono sub ends, in hertz.
    pub(crate) const CROSSOVER: usize = 6;
    /// The side's width, in percent.
    pub(crate) const WIDTH: usize = 7;
    /// Wet against dry, in percent.
    pub(crate) const MIX: usize = 8;
    /// The voices' drive, in decibels.
    pub(crate) const WEIGHT: usize = 9;
    /// Whether the sub is detuned too.
    pub(crate) const LOW_DETUNE: usize = 10;
    /// Whether the mono guard holds the side.
    pub(crate) const GUARD: usize = 11;
    /// How many controls it has.
    #[cfg(test)]
    pub(crate) const COUNT: usize = GUARD + 1;
}

/// The most voices.
const MAX_VOICES: usize = 8;
/// The most all-pass stages a voice runs.
const MAX_STAGES: usize = 12;
/// ⛔ The shifter's grain, in seconds — two and a half periods of the crossover's lowest
/// setting, and the voices see nothing under it.
pub(crate) const GRAIN_S: f64 = 0.03;
/// The all-passes' sweep, in hertz.
const SWEEP_HZ: (f64, f64) = (80.0, 1_200.0);
/// The all-passes are retuned once every this many samples.
const RETUNE_EVERY: usize = 32;
/// Sync's turn lengths, in beats, in its selector's order (index 0 is Free).
const TURN_BEATS: [f64; 8] = [0.0, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0];
/// ⛔ The guard's limit: the high band's side held to this share of its mid's energy, which is
/// a 3 dB fold-down loss (`10^(3/10) − 1`).
const GUARD_SHARE: f64 = 0.995;
/// The guard's and the meter's time constant, in seconds.
const MEASURE_S: f64 = 0.05;
/// The level Weight's makeup is set for: a −12 dBFS voice keeps its level.
const DRIVE_REFERENCE: f64 = 0.25;

/// ⛔⛔ **ONE VOICE'S PITCH SHIFTER** — two taps on a shared ring, half a grain apart.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shifter {
    /// Where the first tap is in its sweep, `0.0 .. 1.0`; the second is half a turn on.
    phase: f64,
    /// How far the phase moves per sample.
    step: f64,
    /// Up or down.
    up: bool,
}

impl Shifter {
    /// ⛔ At the middle of its sweep — so the voice is centred on the declared latency.
    pub(crate) const fn new() -> Self {
        Self {
            phase: 0.5,
            step: 0.0,
            up: true,
        }
    }

    /// ⛔ Back to the middle of its sweep, its tuning kept.
    pub(crate) const fn restart(&mut self) {
        self.phase = 0.5;
    }

    /// Set to `cents` for a grain of `grain` samples.
    pub(crate) fn tune(&mut self, cents: f64, grain: f64) {
        let ratio = 2f64.powf(cents / 1_200.0);
        self.step = (1.0 - ratio).abs() / grain.max(1.0);
        self.up = cents >= 0.0;
    }

    /// ⛔ **One sample out of `ring`** (written up to `write`, exclusive), the phase moved on.
    #[inline]
    pub(crate) fn read(&mut self, ring: &[f64], write: usize, grain: f64) -> f64 {
        // ⚠ The taps are half a turn apart, so their Hann weights are `sin²` and `cos²` of one
        // angle and sum to one: a sine a read, not two (TASK-450).
        let first = (core::f64::consts::PI * self.phase).sin().powi(2);
        let mut sum = 0.0;
        for (offset, weight) in [(0.0, first), (0.5, 1.0 - first)] {
            let phase = (self.phase + offset).fract();
            let sweep = if self.up { 1.0 - phase } else { phase };
            // ⚠ Two samples clear of the head, which a Hermite reads one past its point.
            let delay = sweep.mul_add(grain, 2.0);
            if weight > 0.0 {
                sum += weight * hermite(ring, write, delay);
            }
        }
        self.phase = (self.phase + self.step).fract();
        sum
    }
}

/// ⛔ **The ring `delay` samples behind `write`**, by a four-point Hermite. ⚠ The ring is a
/// power of two long, so a tap wraps by a mask rather than a division — four a tap, twenty taps
/// a sample at eight voices (TASK-450).
#[inline]
fn hermite(ring: &[f64], write: usize, delay: f64) -> f64 {
    let length = ring.len();
    if length < 4 || !length.is_power_of_two() {
        return 0.0;
    }
    let mask = length - 1;
    let whole = delay.floor();
    let t = delay - whole;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let back = whole as usize;
    let at = |behind: usize| ring[write.wrapping_sub(behind) & mask];
    // ⚠ Reading backwards: `y1` is `back` behind, `y2` one nearer the past.
    let (y0, y1, y2, y3) = (at(back), at(back + 1), at(back + 2), at(back + 3));
    // ⚠ `y0` the newest, so the fraction runs from `y1` toward `y2`... reversed into time order.
    let (p0, p1, p2, p3) = (y3, y2, y1, y0);
    let u = 1.0 - t;
    let c1 = 0.5 * (p2 - p0);
    let c2 = 2.5f64.mul_add(-p1, p0) + 2.0f64.mul_add(p2, -0.5 * p3);
    let c3 = 0.5 * (p3 - p0) + 1.5 * (p1 - p2);
    ((c3 * u + c2) * u + c1).mul_add(u, p1)
}

/// ⛔ A first-order antiderivative-anti-aliased tanh, one sample on.
#[derive(Clone, Copy, Debug, Default)]
struct Drive {
    /// The last input.
    last: f64,
    /// `ln cosh` of it, kept so each sample works one, not two (`ln cosh 0` is `0`).
    last_log: f64,
}

impl Drive {
    /// `tanh(x)`, its aliasing cut by the antiderivative `ln cosh`.
    #[inline]
    fn run(&mut self, x: f64) -> f64 {
        let (previous, previous_log) = (self.last, self.last_log);
        let now_log = log_cosh(x);
        self.last = x;
        self.last_log = now_log;
        let gap = x - previous;
        if gap.abs() < 1e-6 {
            return (0.5 * (x + previous)).tanh();
        }
        (now_log - previous_log) / gap
    }
}

/// `ln(cosh(x))`, without overflow for a large `x`.
#[inline]
fn log_cosh(x: f64) -> f64 {
    let a = x.abs();
    a + (-2.0 * a).exp().ln_1p() - core::f64::consts::LN_2
}

/// `Wavelyne Bass Unison`.
pub(crate) struct BassUnison {
    /// Its controls.
    params: Params,
    /// Samples per second.
    rate: f64,
    /// The grain, in samples.
    grain: f64,
    /// ⛔ The declared latency, in samples.
    latency: usize,
    /// The crossover's low side: two sections per channel.
    low: [[Svf; 2]; CHANNELS],
    /// Its high side.
    high: [[Svf; 2]; CHANNELS],
    /// The high band, mono, as every voice reads it.
    ring: Vec<f64>,
    /// The sub, mono, for Low Detune.
    sub_ring: Vec<f64>,
    /// Where both rings are written next.
    write: usize,
    /// Each voice's shifter.
    shifters: [Shifter; MAX_VOICES],
    /// The sub's two shifters, for Low Detune.
    sub_shifters: [Shifter; 2],
    /// Each voice's all-passes.
    allpass: [[Svf; MAX_STAGES]; MAX_VOICES],
    /// Each voice's gain, gliding — 0 for a voice not in use.
    voice_gain: [Smoothed; MAX_VOICES],
    /// ⛔ Each voice's pan, as its left and right gains: equal power, with `√2` back so a
    /// centred voice is not 3 dB down. Worked out when the controls move, not per sample.
    pan: [(f64, f64); MAX_VOICES],
    /// The rotation's phase, in turns.
    lfo: f64,
    /// The sub, delayed to meet the voices.
    sub_delay: DryPath,
    /// The dry, delayed by the latency.
    dry: [DryPath; CHANNELS],
    /// Mix, gliding.
    mix: Smoothed,
    /// The guard's side gain, gliding.
    guard: f64,
    /// The high band's mid energy, measured.
    mid_energy: f64,
    /// Its side energy.
    side_energy: f64,
    /// What the meter has heard: `L·R`, `L²`, `R²`.
    meter: [f64; 3],
    /// The measuring pole.
    measure_pole: f64,
    /// The drive, per channel.
    drive: [Drive; CHANNELS],
    /// Samples until the all-passes are retuned.
    until_retune: usize,
}

impl BassUnison {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let mut device = Self {
            params: Params::new(spec),
            rate: 48_000.0,
            grain: 0.0,
            latency: 0,
            low: [[Svf::default(); 2]; CHANNELS],
            high: [[Svf::default(); 2]; CHANNELS],
            ring: Vec::new(),
            sub_ring: Vec::new(),
            write: 0,
            shifters: [Shifter::new(); MAX_VOICES],
            sub_shifters: [Shifter::new(); 2],
            allpass: [[Svf::default(); MAX_STAGES]; MAX_VOICES],
            voice_gain: [Smoothed::seconds(0.0, 0.03); MAX_VOICES],
            pan: [(1.0, 1.0); MAX_VOICES],
            lfo: 0.0,
            sub_delay: DryPath::default(),
            dry: [DryPath::default(), DryPath::default()],
            mix: Smoothed::glide(1.0),
            guard: 1.0,
            mid_energy: 0.0,
            side_energy: 0.0,
            meter: [0.0; 3],
            measure_pole: 0.0,
            drive: [Drive::default(); CHANNELS],
            until_retune: 0,
        };
        device.prepare(48_000.0, 512);
        device
    }

    /// How many voices sound.
    fn voices(&self) -> usize {
        self.params.index_at(controls::VOICES).clamp(2, MAX_VOICES)
    }

    /// Voice `voice`'s level when `count` sound: `1/√count`, and nothing for one not in use.
    fn voice_level(voice: usize, count: usize) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let level = 1.0 / (count as f64).sqrt();
        if voice < count {
            level
        } else {
            0.0
        }
    }

    /// ⛔ **The controls, worked into the voices** — detune spread, pans, gains, the
    /// crossover. ⚠ Arithmetic only: a knob turned on the audio thread allocates nothing.
    fn apply_controls(&mut self) {
        let count = self.voices();
        let spread = self.params.get(controls::DETUNE);
        #[allow(clippy::cast_precision_loss)]
        let last = (count - 1).max(1) as f64;
        for voice in 0..MAX_VOICES {
            #[allow(clippy::cast_precision_loss)]
            let across = if voice < count {
                (voice as f64 / last).mul_add(2.0, -1.0)
            } else {
                0.0
            };
            self.shifters[voice].tune(spread * across, self.grain);
            let angle = (across + 1.0) * core::f64::consts::FRAC_PI_4;
            self.pan[voice] = (
                angle.cos() * core::f64::consts::SQRT_2,
                angle.sin() * core::f64::consts::SQRT_2,
            );
            self.voice_gain[voice].set(Self::voice_level(voice, count));
        }
        self.sub_shifters[0].tune(spread * 0.5, self.grain);
        self.sub_shifters[1].tune(-spread * 0.5, self.grain);
        let crossover = self.params.get(controls::CROSSOVER);
        for channel in 0..CHANNELS {
            // ⛔ Linkwitz–Riley: two Butterworth sections a side.
            for section in 0..2 {
                self.low[channel][section].tune(
                    crossover,
                    core::f64::consts::FRAC_1_SQRT_2,
                    self.rate,
                );
                self.high[channel][section].tune(
                    crossover,
                    core::f64::consts::FRAC_1_SQRT_2,
                    self.rate,
                );
            }
        }
        self.mix.set(self.params.get(controls::MIX) / 100.0);
    }

    /// The rotation's rate now, in hertz.
    fn rotation_hz(&self, tempo: f64) -> f64 {
        let sync = self
            .params
            .index_at(controls::SYNC)
            .min(TURN_BEATS.len() - 1);
        if sync == 0 {
            self.params.get(controls::RATE)
        } else {
            tempo.max(1.0) / 60.0 / TURN_BEATS[sync]
        }
    }

    /// ⛔ **Every voice's all-passes, turned to where the rotation is.**
    fn retune(&mut self) {
        let count = self.voices();
        let stages = self.params.index_at(controls::STAGES).clamp(4, MAX_STAGES);
        let depth = self.params.get(controls::ROTATION) / 100.0;
        let low = SWEEP_HZ.0.max(self.params.get(controls::CROSSOVER)).ln();
        let high = SWEEP_HZ.1.ln();
        #[allow(clippy::cast_precision_loss)]
        for voice in 0..count {
            for stage in 0..stages {
                let turn = self.lfo + voice as f64 / count as f64 + stage as f64 / stages as f64;
                let place = 0.5 * depth.mul_add((core::f64::consts::TAU * turn).sin(), 1.0);
                let hz = place.mul_add(high - low, low).exp();
                self.allpass[voice][stage].tune(hz, 0.7, self.rate);
            }
        }
    }

    /// The correlation the meter heard, `-1.0 ..= 1.0`.
    fn measured_correlation(&self) -> f64 {
        let [cross, left, right] = self.meter;
        let power = (left * right).sqrt();
        if power < 1e-12 {
            0.0
        } else {
            (cross / power).clamp(-1.0, 1.0)
        }
    }
}

impl StockDevice for BassUnison {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.rate = crate::devices::usable_rate(sample_rate);
        // ⚠ An even grain, so its middle is a whole sample.
        let grain = (GRAIN_S * self.rate / 2.0).round() * 2.0;
        self.grain = grain;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            self.latency = (grain / 2.0) as usize + 2;
            let length = (grain as usize + 8).next_power_of_two();
            self.ring = vec![0.0; length];
            self.sub_ring = vec![0.0; length];
        }
        self.sub_delay = DryPath::delayed(self.latency);
        self.dry = [
            DryPath::delayed(self.latency),
            DryPath::delayed(self.latency),
        ];
        for gain in &mut self.voice_gain {
            gain.prepare(self.rate);
        }
        self.mix.prepare(self.rate);
        self.measure_pole = (-1.0 / (MEASURE_S * self.rate)).exp();
        self.apply_controls();
        self.reset();
    }

    fn settle(&mut self) {
        self.apply_controls();
        let count = self.voices();
        for (voice, gain) in self.voice_gain.iter_mut().enumerate() {
            gain.jump(Self::voice_level(voice, count));
        }
        self.mix.jump(self.params.get(controls::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        self.apply_controls();
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        u32::try_from(self.latency).unwrap_or(u32::MAX)
    }

    fn correlation(&self) -> Option<f64> {
        Some(self.measured_correlation())
    }

    fn reset(&mut self) {
        for channel in 0..CHANNELS {
            for section in 0..2 {
                self.low[channel][section].reset();
                self.high[channel][section].reset();
            }
            self.dry[channel].reset();
            self.drive[channel] = Drive::default();
        }
        self.ring.fill(0.0);
        self.sub_ring.fill(0.0);
        self.write = 0;
        // ⚠ The phases start where the tests and the latency expect them; the tuning the
        // controls gave each (`apply_controls`) is kept.
        for shifter in self.shifters.iter_mut().chain(&mut self.sub_shifters) {
            shifter.restart();
        }
        for voice in &mut self.allpass {
            for stage in voice.iter_mut() {
                stage.reset();
            }
        }
        self.lfo = 0.0;
        self.sub_delay.reset();
        self.guard = 1.0;
        self.mid_energy = 0.0;
        self.side_energy = 0.0;
        self.meter = [0.0; 3];
        self.until_retune = 0;
        self.retune();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        let tempo = block.context.tempo_bpm;
        let lfo_step = self.rotation_hz(tempo) / self.rate;
        let count = self.voices();
        let stages = self.params.index_at(controls::STAGES).clamp(4, MAX_STAGES);
        let width = self.params.get(controls::WIDTH) / 100.0;
        let guard_on = self.params.on(controls::GUARD);
        let low_detune = self.params.on(controls::LOW_DETUNE);
        let weight = self.params.get(controls::WEIGHT);
        let drive = 10f64.powf(weight / 20.0);
        let makeup = DRIVE_REFERENCE / (drive * DRIVE_REFERENCE).tanh();
        let length = self.ring.len();
        let [left, right] = &mut block.lanes;
        for n in 0..frames {
            let (in_left, in_right) = (sanitise(left[n]), sanitise(right[n]));
            let dry_left = self.dry[0].tick(in_left);
            let dry_right = self.dry[1].tick(in_right);

            // ⛔ The crossover, each side.
            let mut sub = 0.0;
            let mut upper = 0.0;
            for (channel, x) in [in_left, in_right].into_iter().enumerate() {
                let first = self.low[channel][0].tick(x).low;
                sub += self.low[channel][1].tick(first).low;
                let first = self.high[channel][0].tick(x).high;
                upper += self.high[channel][1].tick(first).high;
            }
            let (sub, upper) = (0.5 * sub, 0.5 * upper);
            self.ring[self.write] = upper;
            self.sub_ring[self.write] = sub;
            self.write = (self.write + 1) & (length - 1);

            // ⛔ The sub, mono: delayed to meet the voices, or detuned through its own pair.
            let sub_out = if low_detune {
                let a = self.sub_shifters[0].read(&self.sub_ring, self.write, self.grain);
                let b = self.sub_shifters[1].read(&self.sub_ring, self.write, self.grain);
                let _ = self.sub_delay.tick(sub);
                0.5 * (a + b)
            } else {
                self.sub_delay.tick(sub)
            };

            if self.until_retune == 0 {
                self.retune();
                self.until_retune = RETUNE_EVERY;
            }
            self.until_retune -= 1;
            self.lfo = (self.lfo + lfo_step).fract();

            // ⛔ The voices: shifted, rotated, panned.
            let (mut high_left, mut high_right) = (0.0, 0.0);
            for voice in 0..MAX_VOICES {
                let gain = self.voice_gain[voice].advance();
                if voice >= count && gain == 0.0 {
                    continue;
                }
                let mut y = self.shifters[voice].read(&self.ring, self.write, self.grain);
                for stage in 0..stages {
                    y = self.allpass[voice][stage].allpass(y);
                }
                let (to_left, to_right) = self.pan[voice];
                let voiced = y * gain;
                high_left += voiced * to_left;
                high_right += voiced * to_right;
            }
            if weight > 0.0 {
                high_left = self.drive[0].run(high_left * drive) * makeup;
                high_right = self.drive[1].run(high_right * drive) * makeup;
            }

            // ⛔ Width, and the guard holding the side to a 3 dB fold-down.
            let mid = 0.5 * (high_left + high_right);
            let mut side = 0.5 * (high_left - high_right) * width;
            let pole = self.measure_pole;
            self.mid_energy = pole.mul_add(self.mid_energy - mid * mid, mid * mid);
            self.side_energy = pole.mul_add(self.side_energy - side * side, side * side);
            let wanted = if guard_on && self.side_energy > GUARD_SHARE * self.mid_energy {
                (GUARD_SHARE * self.mid_energy / self.side_energy.max(1e-30)).sqrt()
            } else {
                1.0
            };
            self.guard = pole.mul_add(self.guard - wanted, wanted);
            side *= self.guard;

            let wet_left = sub_out + mid + side;
            let wet_right = sub_out + mid - side;
            let mix = self.mix.advance();
            let (out_left, out_right) = if mix >= 1.0 {
                (wet_left, wet_right)
            } else if mix <= 0.0 {
                // ⛔ Mix 0: the dry, exactly as it arrived, the latency later.
                (dry_left, dry_right)
            } else {
                (
                    mix.mul_add(wet_left - dry_left, dry_left),
                    mix.mul_add(wet_right - dry_right, dry_right),
                )
            };
            left[n] = out_left;
            right[n] = out_right;
            self.meter[0] =
                pole.mul_add(self.meter[0] - out_left * out_right, out_left * out_right);
            self.meter[1] = pole.mul_add(self.meter[1] - out_left * out_left, out_left * out_left);
            self.meter[2] =
                pole.mul_add(self.meter[2] - out_right * out_right, out_right * out_right);
        }
    }
}

/// A sample that is not a number is silence, so no state is poisoned for good.
#[inline]
fn sanitise(x: f64) -> f64 {
    if x.is_finite() {
        x
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{magnitude_at, render_stereo};
    use std::f64::consts::TAU;

    const RATE: f64 = 48_000.0;

    fn unison(controls: &[(&str, f64)]) -> Box<dyn StockDevice> {
        let spec = registry::find("bass_unison").expect("on the roster");
        let saved: Vec<(usize, f64)> = controls
            .iter()
            .map(|(id, value)| (spec.index_of(id).expect("a control it has"), *value))
            .collect();
        registry::build_with("bass_unison", &saved, RATE, 512).expect("it builds")
    }

    /// A saw-like bass at `hz`: its first forty partials.
    fn saw(hz: f64, frames: usize) -> Vec<f64> {
        (0..frames)
            .map(|n| {
                let t = n as f64 / RATE;
                (1..=40)
                    .map(|k| (TAU * hz * f64::from(k) * t).sin() / f64::from(k))
                    .sum::<f64>()
                    * 0.3
            })
            .collect()
    }

    /// Both sides, low-passed at `hz` by two Butterworth sections.
    fn below(signal: &[f64], hz: f64) -> Vec<f64> {
        let mut first = Svf::new(hz, core::f64::consts::FRAC_1_SQRT_2, RATE);
        let mut second = Svf::new(hz, core::f64::consts::FRAC_1_SQRT_2, RATE);
        signal
            .iter()
            .map(|x| second.tick(first.tick(*x).low).low)
            .collect()
    }

    fn energy(signal: &[f64]) -> f64 {
        signal.iter().map(|x| x * x).sum()
    }

    #[test]
    fn the_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("bass_unison").expect("on the roster");
        assert_eq!(spec.params.len(), controls::COUNT);
        for (id, index) in [
            ("voices", controls::VOICES),
            ("detune", controls::DETUNE),
            ("rate", controls::RATE),
            ("sync", controls::SYNC),
            ("stages", controls::STAGES),
            ("rotation", controls::ROTATION),
            ("crossover", controls::CROSSOVER),
            ("width", controls::WIDTH),
            ("mix", controls::MIX),
            ("weight", controls::WEIGHT),
            ("low_detune", controls::LOW_DETUNE),
            ("guard", controls::GUARD),
        ] {
            assert_eq!(spec.index_of(id), Some(index), "{id}");
        }
    }

    /// ⛔⛔ **TASK-443's Verify: summed to mono, what is under the crossover loses under 1 dB** —
    /// at the defaults, and at the widest, most voiced, most driven setting.
    #[test]
    fn under_the_crossover_the_mono_fold_loses_under_one_decibel() {
        let input = saw(55.0, (RATE * 1.5) as usize);
        for controls in [
            vec![],
            vec![
                ("voices", 8.0),
                ("detune", 35.0),
                ("width", 150.0),
                ("guard", 0.0),
            ],
            vec![
                ("voices", 8.0),
                ("weight", 18.0),
                ("width", 150.0),
                ("rotation", 100.0),
            ],
            vec![("crossover", 300.0), ("width", 150.0), ("guard", 0.0)],
        ] {
            let mut device = unison(&controls);
            let (left, right) = render_stereo(device.as_mut(), &input, &input, 256);
            let crossover = device.param(controls::CROSSOVER);
            let skip = (RATE * 0.3) as usize;
            let (left, right) = (
                below(&left, crossover * 0.6),
                below(&right, crossover * 0.6),
            );
            let (left, right) = (&left[skip..], &right[skip..]);
            let mono: Vec<f64> = left.iter().zip(right).map(|(l, r)| 0.5 * (l + r)).collect();
            let stereo = 0.5 * (energy(left) + energy(right));
            let loss = 10.0 * (stereo / energy(&mono)).log10();
            assert!(
                loss < 1.0,
                "{controls:?}: the fold-down lost {loss:.3} dB under the crossover"
            );
        }
    }

    /// ⛔ And above it there is a reese: the two sides differ, and the guard holds the fold-down
    /// of the whole band to 3 dB.
    #[test]
    fn above_the_crossover_it_widens_and_the_guard_holds_the_fold() {
        let input = saw(55.0, (RATE * 1.5) as usize);
        let mut device = unison(&[("width", 150.0), ("voices", 8.0), ("detune", 35.0)]);
        let (left, right) = render_stereo(device.as_mut(), &input, &input, 512);
        let skip = (RATE * 0.5) as usize;
        let (left, right) = (&left[skip..], &right[skip..]);
        let differs = left.iter().zip(right).any(|(l, r)| (l - r).abs() > 0.01);
        assert!(differs, "the voices left both sides the same");
        let mono: Vec<f64> = left.iter().zip(right).map(|(l, r)| 0.5 * (l + r)).collect();
        let loss = 10.0 * (0.5 * (energy(left) + energy(right)) / energy(&mono)).log10();
        assert!(loss <= 3.2, "the guard let the fold-down lose {loss:.2} dB");
        let correlation = device.correlation().expect("it meters one");
        assert!(
            correlation < 0.999 && correlation > -0.2,
            "correlation {correlation}"
        );
    }

    /// ⛔ Mix 0 is the dry, bit for bit, its latency later.
    #[test]
    fn mix_zero_is_the_dry_exactly_its_latency_later() {
        let input = saw(41.0, 6_000);
        let mut device = unison(&[("mix", 0.0)]);
        let delay = device.latency_samples() as usize;
        assert_eq!(delay, (GRAIN_S * RATE / 2.0).round() as usize + 2);
        let (left, right) = render_stereo(device.as_mut(), &input, &input, 333);
        let mut expected = vec![0.0; delay];
        expected.extend_from_slice(&input[..input.len() - delay]);
        let bits = |s: &[f64]| s.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&left), bits(&expected));
        assert_eq!(bits(&right), bits(&expected));
    }

    /// ⛔ The shifter moves a tone by its cents, to half a cent, with no ripple worth hearing.
    #[test]
    fn the_shifter_moves_a_tone_by_its_cents() {
        let grain = (GRAIN_S * RATE / 2.0).round() * 2.0;
        for cents in [10.0, -10.0, 35.0, -35.0] {
            let mut shifter = Shifter::new();
            shifter.tune(cents, grain);
            let length = (grain as usize + 8).next_power_of_two();
            let mut ring = vec![0.0; length];
            let mut write = 0;
            let mut out = Vec::new();
            let hz = 330.0;
            for n in 0..(RATE * 1.0) as usize {
                ring[write] = (TAU * hz * n as f64 / RATE).sin();
                write = (write + 1) % length;
                out.push(shifter.read(&ring, write, grain));
            }
            let tail = &out[(RATE * 0.2) as usize..];
            let wanted = hz * 2f64.powf(cents / 1_200.0);
            // ⚠ The loudest of a fine sweep around the target.
            let (heard, _) = (0..=400)
                .map(|step| {
                    let f = wanted * 2f64.powf((f64::from(step) - 200.0) * 0.01 / 1_200.0);
                    (f, magnitude_at(tail, f, RATE))
                })
                .fold(
                    (0.0, 0.0),
                    |best, now| if now.1 > best.1 { now } else { best },
                );
            let error = 1_200.0 * (heard / wanted).log2();
            assert!(error.abs() <= 0.5, "{cents} ¢ landed {error:.2} ¢ off");
        }
    }

    /// ⛔ An all-pass stage passes every tone at its own level, wherever it is turned.
    #[test]
    fn a_rotating_stage_is_flat() {
        for centre in [80.0, 300.0, 1_200.0] {
            for hz in [60.0, 250.0, 900.0, 4_000.0] {
                let mut stage = Svf::new(centre, 0.7, RATE);
                let out: Vec<f64> = (0..48_000)
                    .map(|n| stage.allpass((TAU * hz * n as f64 / RATE).sin()))
                    .collect();
                let level = magnitude_at(&out[24_000..], hz, RATE);
                let db = 20.0 * level.log10();
                assert!(
                    db.abs() < 0.01,
                    "{hz} Hz through a stage at {centre}: {db:.4} dB"
                );
            }
        }
    }

    /// ⛔ Two to eight voices, the level within a decibel.
    #[test]
    fn the_level_holds_across_the_voice_counts() {
        let input = saw(55.0, (RATE * 1.0) as usize);
        let mut levels = Vec::new();
        for voices in 2..=8 {
            let mut device = unison(&[("voices", f64::from(voices)), ("guard", 0.0)]);
            let (left, right) = render_stereo(device.as_mut(), &input, &input, 512);
            let skip = (RATE * 0.3) as usize;
            levels.push(10.0 * ((energy(&left[skip..]) + energy(&right[skip..])) / 2.0).log10());
        }
        let (low, high) = levels
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!(
            high - low < 1.0,
            "the voices' levels spread {:.2} dB: {levels:?}",
            high - low
        );
    }

    #[test]
    fn every_extreme_is_finite_and_bounded() {
        let input = saw(30.0, 24_000);
        let spec = registry::find("bass_unison").expect("on the roster");
        let all_max: Vec<(&str, f64)> = spec.params.iter().map(|p| (p.id, p.max)).collect();
        let all_min: Vec<(&str, f64)> = spec.params.iter().map(|p| (p.id, p.min)).collect();
        for controls in [all_max, all_min] {
            let mut device = unison(&controls);
            let (left, right) = render_stereo(device.as_mut(), &input, &input, 64);
            assert!(left
                .iter()
                .chain(&right)
                .all(|x| x.is_finite() && x.abs() < 4.0));
        }
    }

    /// ⛔ The eight named in the module note, each parsed, applied and written back as itself.
    #[test]
    fn its_presets_parse_and_are_what_they_say() {
        let module = include_str!("bass_unison.rs");
        let lines: Vec<&str> = module
            .lines()
            .filter_map(|line| {
                line.split('`')
                    .find(|part| part.starts_with("wavelyne:1:bass_unison:"))
            })
            .collect();
        assert_eq!(
            lines.len(),
            8,
            "the module note names {} presets",
            lines.len()
        );
        for line in lines {
            crate::testing::assert_preset_round_trips("bass_unison", line, line);
        }
    }
}
