//! Saturation (TASK-399, FR-174): four analogue-flavoured curves, run at four times the host's
//! rate so the harmonics they make above Nyquist are filtered away instead of folding back into
//! the band as aliases.
//!
//! **The chain**, per channel: the input (anything not a finite number taken as silence) → up
//! 4× ([`crate::oversample`]) → the drive and the curve, level-compensated ([`transfer`]) → down
//! → a 10 Hz DC blocker → the tone's tilt → blended with the dry input, delayed to match, by the
//! mix → the output level.
//!
//! **The curves**, of `u`, the input times the drive's gain. Each rises through the origin with
//! a slope of 1 and levels out:
//!
//! - **Tape** — `u (27 + u²) / (27 + 9u²)`, the Padé approximant of `tanh`, held at ±1 beyond
//!   |u| = 3, where it meets ±1 with a flat slope. Symmetric, so odd harmonics only; soft from
//!   the start, so it compresses a little long before it clips.
//! - **Tube** — `s(u + b) − s(b)` with `s(v) = v / √(1 + v²)` and a bias `b` of 0.3, scaled to
//!   a unit slope at the origin: a soft curve sitting off-centre, which levels out sooner on the
//!   positive side (at about +0.81) than on the negative one (about −1.47). The asymmetry makes
//!   a strong second harmonic — and a little DC, which the DC blocker takes away.
//! - **Transistor** — `u / ⁴√(1 + u⁴)`: symmetric with a harder knee, straight for longer and
//!   then bending quickly to ±1, so stronger high odd harmonics.
//! - **Soft clip** — the cubic `u − u³/6.75` up to |u| = 1.5, flat at ±1 beyond: the classic
//!   `x − x³/3` region, scaled to a unit slope and a ceiling of 1.
//!
//! **Level compensation.** The curve's output is scaled so that a sine peaking at −18 dBFS
//! (0.125, the working level analogue gear is staged at: 0 VU) comes out at the same peak
//! whatever the drive — for the Tube, the mean of its two peaks. Turning the drive up changes
//! the colour more than the level: louder sounds are held back (that is the saturation) and
//! quieter ones come up, at high drives by about the drive less 18 dB (18 dB at 36 dB).
//!
//! **Settings** ([`SaturationSettings`]): the kind (Tape, Tube, Transistor, Soft clip; Tape),
//! drive 0…36 dB (6), tone −1…1 (0), mix 0…1 (1), output −24…12 dB (0). The tone is a gentle
//! tilt after the curve: a 1 kHz high shelf of 12 dB × tone under a level change of
//! −6 dB × tone, so 0 dB at 1 kHz and ±6 dB at the ends of the spectrum at ±1. The drive and the
//! tone glide and are retaken every 32 samples; the mix and the output glide per sample; a new
//! kind is taken where the drive is next retaken.
//!
//! **Bypass.** A saturation has no neutral curve, so mix 0 is its bypass: the input delayed by
//! [`LATENCY`], bit for bit (with the output at 0 dB).
//!
//! **Latency:** [`LATENCY`] samples (74, 1.5 ms at 48 kHz), the oversampler's round trip.

use crate::biquad::{Design, Shape, Stereo};
use crate::oversample::{Oversampler, FACTOR, LATENCY};
use crate::util::{db_to_gain, flush, held, DelayLine, Glide};
use crate::Processor;

/// The drive's curve and the tone's filter are retaken every this many host samples, counted
/// from the last reset whatever the blocks, so any blocks give the same bits.
const SUB: usize = 32;
/// [`SUB`] as a rate's divisor: the drive and the tone glide at the rate they are retaken.
#[allow(clippy::cast_precision_loss)]
const SUB_RATE: f32 = SUB as f32;
/// The level the compensation holds: −18 dBFS.
const REFERENCE: f32 = 0.125;
/// The Tube curve's bias, in the curve's own units.
const TUBE_BIAS: f32 = 0.3;
/// The drive's product is held here before the curve, so `u⁴` never overflows; every curve is
/// flat to the last bit long before it.
const SHAPE_LIMIT: f32 = 1.0e4;
/// The tilt's pivot, its swing at either end and its shelf's width.
const TILT_HZ: f32 = 1_000.0;
const TILT_DB: f32 = 6.0;
const TILT_Q: f32 = 0.4;
/// The DC blocker's corner.
const DC_HZ: f32 = 10.0;

/// The curve a saturation drives the sound into.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub enum SaturationKind {
    /// Symmetric and soft, slightly compressive: odd harmonics.
    #[default]
    Tape,
    /// Asymmetric and soft: a strong second harmonic.
    Tube,
    /// Symmetric with a harder knee: stronger high odd harmonics.
    Transistor,
    /// The cubic soft clip, flat beyond its knee.
    SoftClip,
}

/// A saturation card's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct SaturationSettings {
    /// The curve (Tape).
    pub kind: SaturationKind,
    /// How hard the sound is driven into the curve, 0…36 dB (6).
    pub drive_db: f32,
    /// The tilt after the curve, −1 (darker) … 1 (brighter): ±6 dB at the ends of the spectrum
    /// at ±1, 0 dB at 1 kHz (0, flat).
    pub tone: f32,
    /// The driven sound against the dry one, 0 (dry) … 1 (all driven) (1).
    pub mix: f32,
    /// The level out, −24…12 dB (0).
    pub output_db: f32,
}

impl Default for SaturationSettings {
    fn default() -> Self {
        Self {
            kind: SaturationKind::Tape,
            drive_db: 6.0,
            tone: 0.0,
            mix: 1.0,
            output_db: 0.0,
        }
    }
}

impl SaturationSettings {
    /// Every field held to its range; what is not a finite number, its default.
    pub fn clamped(self) -> Self {
        let d = Self::default();
        Self {
            kind: self.kind,
            drive_db: held(self.drive_db, 0.0, 36.0, d.drive_db),
            tone: held(self.tone, -1.0, 1.0, d.tone),
            mix: held(self.mix, 0.0, 1.0, d.mix),
            output_db: held(self.output_db, -24.0, 12.0, d.output_db),
        }
    }
}

/// The static curve the card draws: `x` (the input, linear) driven into the curve and
/// level-compensated — the very function the processor runs at four times the rate. The tone,
/// the mix and the output level come after it.
pub fn transfer(settings: &SaturationSettings, x: f32) -> f32 {
    let s = settings.clamped();
    Curve::new(s.kind, s.drive_db).apply(x)
}

/// `v / √(1 + v²)`: the Tube's soft sigmoid.
#[inline]
fn soft(v: f32) -> f32 {
    v / (1.0 + v * v).sqrt()
}

/// One drive of one curve, with its level compensation.
#[derive(Clone, Copy, Debug)]
struct Curve {
    kind: SaturationKind,
    /// The drive's gain.
    drive: f32,
    /// The level compensation's gain.
    makeup: f32,
    /// The Tube's `s(b)`, taken away so the curve passes through the origin.
    tube_offset: f32,
    /// The Tube's `(1 + b²)^(3/2)`: its slope at the origin made 1.
    tube_gain: f32,
}

impl Curve {
    fn new(kind: SaturationKind, drive_db: f32) -> Self {
        let bias2 = 1.0 + TUBE_BIAS * TUBE_BIAS;
        let mut curve = Self {
            kind,
            drive: db_to_gain(drive_db),
            makeup: 1.0,
            tube_offset: soft(TUBE_BIAS),
            tube_gain: bias2 * bias2.sqrt(),
        };
        // The mean of the two peaks a −18 dBFS sine comes out at, made −18 dBFS again. Every
        // curve rises through the origin and the drive is at least 1, so it is never 0.
        let reference = REFERENCE * curve.drive;
        let level = 0.5 * (curve.shape(reference) - curve.shape(-reference));
        curve.makeup = REFERENCE / level;
        curve
    }

    /// The bare curve of `u` (the input times the drive).
    #[inline]
    fn shape(&self, u: f32) -> f32 {
        let u = u.clamp(-SHAPE_LIMIT, SHAPE_LIMIT);
        match self.kind {
            SaturationKind::Tape => {
                if u.abs() >= 3.0 {
                    u.signum()
                } else {
                    let u2 = u * u;
                    u * (27.0 + u2) / (27.0 + 9.0 * u2)
                }
            }
            SaturationKind::Tube => (soft(u + TUBE_BIAS) - self.tube_offset) * self.tube_gain,
            SaturationKind::Transistor => {
                let u2 = u * u;
                u / (1.0 + u2 * u2).sqrt().sqrt()
            }
            SaturationKind::SoftClip => {
                if u.abs() >= 1.5 {
                    u.signum()
                } else {
                    u - u * u * u / 6.75
                }
            }
        }
    }

    #[inline]
    fn apply(&self, x: f32) -> f32 {
        self.makeup * self.shape(self.drive * x)
    }
}

/// The tone's tilt: a 1 kHz high shelf of `2 · 6 dB · tone` under a level of `−6 dB · tone`.
fn tilt(tone: f32, sample_rate: f32) -> Design {
    let mut design = Design::new(
        Shape::HighShelf,
        TILT_HZ,
        TILT_Q,
        2.0 * TILT_DB * tone,
        sample_rate,
    );
    let level = f64::from(db_to_gain(-TILT_DB * tone));
    design.b0 *= level;
    design.b1 *= level;
    design.b2 *= level;
    design
}

/// The DC blocker's pole at `sample_rate`.
fn dc_pole(sample_rate: f32) -> f32 {
    (-2.0 * std::f32::consts::PI * DC_HZ / sample_rate).exp()
}

/// A first-order DC blocker, `y = x − x₁ + p · y₁`.
#[derive(Clone, Copy, Debug, Default)]
struct DcBlocker {
    last_in: f32,
    last_out: f32,
}

impl DcBlocker {
    #[inline]
    fn run(&mut self, x: f32, pole: f32) -> f32 {
        let y = flush(x - self.last_in + pole * self.last_out);
        self.last_in = x;
        self.last_out = y;
        y
    }
}

/// The saturation: see the module's doc.
#[derive(Clone, Debug)]
pub struct Saturation {
    sample_rate: f32,
    kind: SaturationKind,
    /// The drive in dB and the tone, gliding at the rate they are retaken.
    drive: Glide,
    tone: Glide,
    /// The mix and the output's gain, gliding per sample.
    mix: Glide,
    output: Glide,
    /// The curve as last retaken.
    curve: Curve,
    over: [Oversampler; 2],
    /// The dry path, delayed by the oversampler's round trip.
    dry: [DelayLine; 2],
    dc: [DcBlocker; 2],
    dc_pole: f32,
    tilt: Stereo,
    /// Where in its 32 samples the current stretch is.
    phase: usize,
    /// The last block's peak into the curve (before the drive).
    peak: f32,
}

impl Saturation {
    /// Built at `sample_rate` with the default settings. It works 32 samples at a time whatever
    /// the blocks, so `max_block` needs nothing. ⚠ Allocates: never on the audio thread.
    pub fn new(sample_rate: f32, _max_block: usize) -> Self {
        let s = SaturationSettings::default();
        let rate = sample_rate.max(1.0);
        Self {
            sample_rate: rate,
            kind: s.kind,
            drive: Glide::new(s.drive_db, rate / SUB_RATE),
            tone: Glide::new(s.tone, rate / SUB_RATE),
            mix: Glide::new(s.mix, rate),
            output: Glide::new(db_to_gain(s.output_db), rate),
            curve: Curve::new(s.kind, s.drive_db),
            over: [Oversampler::new(SUB), Oversampler::new(SUB)],
            dry: [DelayLine::new(LATENCY), DelayLine::new(LATENCY)],
            dc: [DcBlocker::default(); 2],
            dc_pole: dc_pole(rate),
            tilt: Stereo::new(tilt(s.tone, rate)),
            phase: 0,
            peak: 0.0,
        }
    }

    /// New settings: the drive, the tone, the mix and the output glide there; the kind is taken
    /// where the drive is next retaken (within 32 samples).
    pub fn set(&mut self, settings: &SaturationSettings) {
        let s = settings.clamped();
        self.kind = s.kind;
        self.drive.set(s.drive_db);
        self.tone.set(s.tone);
        self.mix.set(s.mix);
        self.output.set(db_to_gain(s.output_db));
    }

    /// The last block's peak into the curve, before the drive (linear, at four times the rate):
    /// where the card's dot sits on [`transfer`]'s curve.
    pub fn input_peak(&self) -> f32 {
        self.peak
    }

    /// The curve and the tilt from where the drive and the tone have glided to.
    fn take_parameters(&mut self) {
        self.curve = Curve::new(self.kind, self.drive.next());
        self.tilt.design = tilt(self.tone.next(), self.sample_rate);
    }

    /// At most the rest of one 32-sample stretch, both channels.
    fn run(&mut self, left: &mut [f32], right: &mut [f32]) {
        if self.phase == 0 {
            self.take_parameters();
        }
        let n = left.len();
        let mut dry = [[0.0f32; SUB]; 2];
        let mut wet = [[0.0f32; SUB]; 2];
        let mut high = [0.0f32; SUB * FACTOR];
        for (ch, input) in [&*left, &*right].into_iter().enumerate() {
            for (d, &x) in dry[ch].iter_mut().zip(input) {
                *d = if x.is_finite() { x } else { 0.0 };
            }
            let high = &mut high[..n * FACTOR];
            self.over[ch].up(&dry[ch][..n], high);
            for h in high.iter_mut() {
                self.peak = self.peak.max(h.abs());
                *h = self.curve.apply(*h);
            }
            self.over[ch].down(high, &mut wet[ch][..n]);
        }
        for i in 0..n {
            let mix = self.mix.next();
            let gain = self.output.next();
            let wl = self.dc[0].run(wet[0][i], self.dc_pole);
            let wr = self.dc[1].run(wet[1][i], self.dc_pole);
            let (wl, wr) = self.tilt.run(wl, wr);
            let dl = self.dry[0].push(dry[0][i]);
            let dr = self.dry[1].push(dry[1][i]);
            left[i] = (dl + (wl - dl) * mix) * gain;
            right[i] = (dr + (wr - dr) * mix) * gain;
        }
        self.phase = (self.phase + n) % SUB;
    }
}

impl Processor for Saturation {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        let rate = sample_rate.max(1.0);
        self.sample_rate = rate;
        self.drive.set_sample_rate(rate / SUB_RATE);
        self.tone.set_sample_rate(rate / SUB_RATE);
        self.mix.set_sample_rate(rate);
        self.output.set_sample_rate(rate);
        self.dc_pole = dc_pole(rate);
        self.reset();
    }

    /// Every sound forgotten, and every glide landed where it was set.
    fn reset(&mut self) {
        for glide in [
            &mut self.drive,
            &mut self.tone,
            &mut self.mix,
            &mut self.output,
        ] {
            glide.jump(glide.target());
        }
        for over in &mut self.over {
            over.reset();
        }
        for dry in &mut self.dry {
            dry.clear();
        }
        self.dc = [DcBlocker::default(); 2];
        self.tilt.reset();
        self.phase = 0;
        self.peak = 0.0;
    }

    fn latency(&self) -> usize {
        LATENCY
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.peak = 0.0;
        let n = left.len().min(right.len());
        let mut start = 0;
        while start < n {
            let len = (SUB - self.phase).min(n - start);
            self.run(
                &mut left[start..start + len],
                &mut right[start..start + len],
            );
            start += len;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;
    use std::f64::consts::PI;

    const KINDS: [SaturationKind; 4] = [
        SaturationKind::Tape,
        SaturationKind::Tube,
        SaturationKind::Transistor,
        SaturationKind::SoftClip,
    ];

    /// `amplitude · sin(2π · hz · n / rate)`, its phase reduced first so long runs stay exact.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn sine(hz: u32, rate: u32, amplitude: f64, len: usize) -> Vec<f32> {
        (0..len)
            .map(|n| {
                let cycle = (u64::from(hz) * n as u64) % u64::from(rate);
                let phase = cycle as f64 / f64::from(rate);
                (amplitude * (2.0 * PI * phase).sin()) as f32
            })
            .collect()
    }

    /// A saturation at `rate` with `settings`, every glide landed.
    fn built(settings: SaturationSettings, rate: f32) -> Saturation {
        let mut sat = Saturation::new(rate, 512);
        sat.set(&settings);
        sat.reset();
        sat
    }

    /// `input` on both channels through `sat`, in blocks of `block`: the left channel.
    fn run(sat: &mut Saturation, input: &[f32], block: usize) -> Vec<f32> {
        let mut left = input.to_vec();
        let mut right = input.to_vec();
        for (l, r) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
            sat.process(l, r);
        }
        left
    }

    /// The amplitude of `signal`'s component at `hz` at `rate`, through a periodic Hann window
    /// (scaled by the window's ½, the same for every component).
    #[allow(clippy::cast_precision_loss)]
    fn level(signal: &[f32], hz: f64, rate: f64) -> f64 {
        let len = signal.len() as f64;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, &x) in signal.iter().enumerate() {
            let t = i as f64;
            let w = 0.5 - 0.5 * (2.0 * PI * t / len).cos();
            let phase = 2.0 * PI * hz * t / rate;
            re += w * f64::from(x) * phase.cos();
            im += w * f64::from(x) * phase.sin();
        }
        re.hypot(im)
    }

    fn db(a: f64, b: f64) -> f64 {
        20.0 * (a / b).log10()
    }

    #[test]
    fn the_tube_makes_a_strong_second_harmonic_and_the_transistor_next_to_none() {
        // 200 Hz at −12 dBFS, 12 dB of drive; a second's tail, so each harmonic is a whole bin.
        let x = sine(200, 48_000, 0.25, 72_000);
        let harmonics = |kind: SaturationKind| {
            let s = SaturationSettings {
                kind,
                drive_db: 12.0,
                ..SaturationSettings::default()
            };
            let y = run(&mut built(s, 48_000.0), &x, 256);
            [1.0, 2.0, 3.0].map(|k| level(&y[24_000..], 200.0 * k, 48_000.0))
        };
        let tube = harmonics(SaturationKind::Tube);
        let transistor = harmonics(SaturationKind::Transistor);
        // The Tube's second is about 18.5 dB under its fundamental; the Transistor's is only
        // rounding (about −160 dB), its third about −25 dB.
        let second = db(tube[1], tube[0]);
        assert!(
            second > -30.0,
            "the Tube's second harmonic at {second:.1} dB"
        );
        assert!(tube[1] > transistor[1]);
        assert!(
            transistor[2] > transistor[1],
            "the Transistor's third {:.1} dB, second {:.1} dB",
            db(transistor[2], transistor[0]),
            db(transistor[1], transistor[0])
        );
    }

    #[test]
    fn oversampling_keeps_every_alias_80_db_under_the_fundamental() {
        // 15 kHz at 44.1 kHz is 50 cycles every 147 samples, so the tone, its harmonics and every
        // alias of them sit on a 300 Hz grid (44.1 kHz / 147). A Hann window of 64 grid periods
        // puts each grid line on an exact bin, where it leaks into no other grid line: the 72
        // grid frequencies but 15 kHz are every non-harmonic bin energy can be in (no other
        // harmonic of 15 kHz is under Nyquist; DC, the 147th's alias, is left out). The 3rd
        // harmonic (45 kHz) would alias to 0.9 kHz, the 5th (75 kHz) to 13.2 kHz, the 7th
        // and 9th (folding at 4× to 71.4 and 41.4 kHz) to 16.8 and 2.7 kHz: the half-band
        // stages stop all four. The 11th and 13th fold at 4× straight into the band (11.4 and
        // 18.6 kHz), where no filter can reach them, so the level is one where the curve works
        // hard — its own third harmonic about 32 dB down, which unoversampled would land at
        // 0.9 kHz at that level — but its 11th is far down (about −101 dB).
        let amplitude = 0.05;
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let x: Vec<f32> = (0..44_100usize)
            .map(|n| {
                let phase = ((50 * n) % 147) as f64 / 147.0;
                (amplitude * (2.0 * PI * phase).sin()) as f32
            })
            .collect();
        let s = SaturationSettings {
            kind: SaturationKind::Transistor,
            drive_db: 24.0,
            ..SaturationSettings::default()
        };
        let y = run(&mut built(s, 44_100.0), &x, 441);
        let window = &y[22_050..22_050 + 147 * 64];
        let fundamental = level(window, 15_000.0, 44_100.0);
        for m in (1..=73u32).filter(|&m| m != 50) {
            let hz = 300.0 * f64::from(m);
            let alias = db(level(window, hz, 44_100.0), fundamental);
            assert!(alias < -80.0, "{hz} Hz at {alias:.1} dB");
        }

        // The curve really bends there: `transfer`'s third harmonic over one period.
        let (mut h1, mut h3) = (0.0, 0.0);
        for k in 0..4_096 {
            let theta = 2.0 * PI * f64::from(k) / 4_096.0;
            #[allow(clippy::cast_possible_truncation)]
            let v = f64::from(transfer(&s, (amplitude * theta.sin()) as f32));
            h1 += v * theta.sin();
            h3 += v * (3.0 * theta).sin();
        }
        let third = 20.0 * (h3 / h1).abs().log10();
        assert!(
            third > -40.0,
            "the curve's third harmonic at only {third:.1} dB"
        );
    }

    #[test]
    fn mix_zero_is_the_input_delayed_bit_for_bit() {
        let mut rng = Rng::new(7);
        let x: Vec<f32> = (0..5_000).map(|_| 0.8 * rng.next_bipolar()).collect();
        let s = SaturationSettings {
            kind: SaturationKind::Tube,
            drive_db: 30.0,
            tone: 0.7,
            mix: 0.0,
            output_db: 0.0,
        };
        let mut sat = built(s, 48_000.0);
        assert_eq!(sat.latency(), LATENCY);
        let y = run(&mut sat, &x, 100);
        for (n, &out) in y.iter().enumerate() {
            let expected = if n < LATENCY { 0.0 } else { x[n - LATENCY] };
            assert_eq!(out.to_bits(), expected.to_bits(), "sample {n}");
        }
    }

    #[test]
    fn what_is_not_a_number_never_gets_in() {
        let mut x = sine(440, 48_000, 0.5, 4_000);
        for (i, bad) in [
            (100, f32::NAN),
            (101, f32::INFINITY),
            (500, f32::NEG_INFINITY),
            (1_000, f32::NAN),
        ] {
            x[i] = bad;
        }
        for kind in KINDS {
            let s = SaturationSettings {
                kind,
                drive_db: 36.0,
                ..SaturationSettings::default()
            };
            let mut sat = built(s, 48_000.0);
            let y = run(&mut sat, &x, 64);
            assert!(y.iter().all(|v| v.is_finite() && v.abs() < 2.0), "{kind:?}");
            assert!(sat.input_peak().is_finite());
        }
        let wild = SaturationSettings {
            kind: SaturationKind::Tube,
            drive_db: f32::NAN,
            tone: f32::INFINITY,
            mix: -3.0,
            output_db: 99.0,
        };
        let expected = SaturationSettings {
            kind: SaturationKind::Tube,
            drive_db: 6.0,
            tone: 0.0,
            mix: 0.0,
            output_db: 12.0,
        };
        assert_eq!(wild.clamped(), expected);
    }

    #[test]
    fn the_curve_drawn_is_the_curve_heard() {
        let s = SaturationSettings::default();
        let x = sine(1_000, 48_000, 0.5, 24_000);
        let mut sat = built(s, 48_000.0);
        let y = run(&mut sat, &x, 480);
        let heard = y[12_000..].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let drawn = transfer(&s, 0.5);
        let off = 20.0 * (heard / drawn).log10();
        assert!(off.abs() < 0.05, "{off} dB");
        // The card's dot: the peak into the curve, the input's own.
        assert!(
            (sat.input_peak() - 0.5).abs() < 0.01,
            "{}",
            sat.input_peak()
        );
    }

    #[test]
    #[allow(clippy::cast_precision_loss)]
    fn every_curve_rises_through_the_origin_and_holds_the_reference_level() {
        for kind in KINDS {
            for drive_db in [0.0, 6.0, 18.0, 36.0] {
                let s = SaturationSettings {
                    kind,
                    drive_db,
                    ..SaturationSettings::default()
                };
                assert_eq!(transfer(&s, 0.0), 0.0);
                let mut last = f32::NEG_INFINITY;
                for i in -2_000..=2_000 {
                    let y = transfer(&s, i as f32 / 1_000.0);
                    assert!(y >= last - 1e-6, "{kind:?} at {drive_db} dB falls at {i}");
                    last = y;
                }
                let mean = 0.5 * (transfer(&s, REFERENCE) - transfer(&s, -REFERENCE));
                assert!((mean - REFERENCE).abs() < 1e-5, "{kind:?} at {drive_db} dB");
                if kind != SaturationKind::Tube {
                    assert_eq!(transfer(&s, 0.3), -transfer(&s, -0.3));
                }
            }
        }
        // The Tube leans: it levels out sooner one way than the other.
        let tube = SaturationSettings {
            kind: SaturationKind::Tube,
            drive_db: 24.0,
            ..SaturationSettings::default()
        };
        assert!(transfer(&tube, 0.5) < -0.8 * transfer(&tube, -0.5));
    }

    #[test]
    fn silence_stays_silent() {
        for kind in KINDS {
            let s = SaturationSettings {
                kind,
                drive_db: 36.0,
                tone: -1.0,
                mix: 0.5,
                output_db: 6.0,
            };
            let y = run(&mut built(s, 48_000.0), &[0.0; 1_000], 128);
            assert!(y.iter().all(|&v| v == 0.0), "{kind:?}");
        }
    }

    #[test]
    fn the_tone_tilts_six_db_each_way_about_1_khz() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            for tone in [-1.0f32, 1.0] {
                let d = tilt(tone, rate);
                assert!(d.magnitude_db(1_000.0, rate).abs() < 0.01);
                assert!((d.magnitude_db(20.0, rate) + 6.0 * tone).abs() < 0.1);
                assert!((d.magnitude_db(20_000.0, rate) - 6.0 * tone).abs() < 0.1);
            }
            for hz in [20.0, 1_000.0, 20_000.0] {
                assert!(tilt(0.0, rate).magnitude_db(hz, rate).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn any_blocks_give_the_same_bits_while_the_knobs_glide() {
        let x = sine(3_000, 48_000, 0.6, 6_000);
        let turned = SaturationSettings {
            kind: SaturationKind::Transistor,
            drive_db: 30.0,
            tone: -0.5,
            mix: 0.6,
            output_db: -3.0,
        };
        let through = |block: usize| {
            let mut sat = Saturation::new(48_000.0, 512);
            sat.set(&turned);
            run(&mut sat, &x, block)
        };
        let whole = through(512);
        for block in [1, 7, 100, 4_096] {
            let y = through(block);
            assert!(
                y.iter()
                    .zip(&whole)
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "blocks of {block}"
            );
        }
    }
}
