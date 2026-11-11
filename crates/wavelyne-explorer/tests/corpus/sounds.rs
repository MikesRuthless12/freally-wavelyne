//! ⛔⛔ **THE CORPUS'S SOUNDS** — fourteen families of one-shots and loops, every one synthesized
//! from seeded parameters with oscillators, noise and envelopes (Doppel § 9: *owner-made DSP
//! only, nothing borrowed*).
//!
//! ⚠ A sound is a [`Voice`]: its family and its drawn parameters. [`render`] plays it at any
//! rate, **pitched** by a ratio (every frequency in it moved) and **stretched** by a factor
//! (every time in it scaled) — which is how the corpus's pitched and stretched variants are the
//! same sound moved, not a different draw.

use super::det::{exp, hz_of, sin, tanh, Rng};
use std::f64::consts::TAU;

/// The families, in the order a seed picks them.
pub const FAMILIES: [&str; 14] = [
    "kick", "snare", "hat", "clap", "tom", "bass", "pluck", "pad", "bell", "stab", "vowel",
    "sweep", "wood", "groove",
];

/// ⛔ **A sound**: its family and its parameters, drawn once.
#[derive(Clone, Debug)]
pub struct Voice {
    /// Index into [`FAMILIES`].
    pub family: usize,
    /// The drawn parameters (their meaning is the family's).
    p: Vec<f64>,
    /// Harmonic or partial amplitudes, where the family has them.
    partials: Vec<f64>,
    /// The seed its noise is drawn from.
    noise_seed: u64,
    /// A groove's own voices and its steps.
    inner: Vec<(Voice, Vec<usize>)>,
    /// ⚠ Each partial's starting phase, drawn: synthesized tones that all start at phase 0
    /// share one waveform shape at one pitch, which no two real instruments do.
    phases: Vec<f64>,
}

impl Voice {
    /// ⛔ **Draw a sound of `family`** from `rng`.
    pub fn draw(family: usize, rng: &mut Rng) -> Self {
        let p: Vec<f64>;
        let mut partials = Vec::new();
        let mut inner = Vec::new();
        match FAMILIES[family] {
            "kick" => {
                p = vec![
                    rng.range(38.0, 72.0),       // 0 end Hz
                    rng.range(110.0, 320.0),     // 1 start Hz
                    rng.range(0.008, 0.06),      // 2 sweep τ
                    rng.range(0.08, 0.38),       // 3 amp τ
                    rng.range(0.0, 0.6),         // 4 click level
                    rng.range(0.002, 0.007),     // 5 click τ
                    rng.range(1.0, 4.0),         // 6 drive
                    rng.range(1_500.0, 5_000.0), // 7 click colour Hz
                ];
            }
            "snare" => {
                p = vec![
                    rng.range(150.0, 270.0),
                    rng.range(1.35, 1.85),
                    rng.range(0.03, 0.12),
                    rng.range(0.07, 0.25),
                    rng.range(700.0, 2_200.0),
                    rng.range(3_500.0, 9_000.0),
                    rng.range(0.25, 0.8),
                ];
            }
            "hat" => {
                let open = rng.chance(0.4);
                p = vec![
                    if open {
                        rng.range(0.12, 0.45)
                    } else {
                        rng.range(0.015, 0.07)
                    },
                    rng.range(5_000.0, 8_500.0),
                    rng.range(0.2, 0.7),
                ];
                partials = (0..6).map(|_| rng.range(3_000.0, 8_800.0)).collect();
            }
            "clap" => {
                p = vec![
                    f64::from(u8::try_from(rng.int(3, 4)).unwrap_or(3)),
                    rng.range(0.006, 0.015),
                    rng.range(0.003, 0.008),
                    rng.range(0.07, 0.25),
                    rng.range(900.0, 2_600.0),
                ];
            }
            "tom" => {
                // ⚠ A membrane's second mode and the stick's thump, as a real tom has: a single swept
                // sine has no timbre, and two of them a fraction of a hertz apart are one sound.
                let end = rng.range(80.0, 230.0);
                p = vec![
                    end,
                    end * rng.range(1.25, 2.1),
                    rng.range(0.02, 0.08),
                    rng.range(0.15, 0.5),
                    rng.range(1.45, 2.9),      // 4 the second mode's ratio
                    rng.range(0.2, 0.7),       // 5 its level
                    rng.range(0.3, 0.9),       // 6 its decay against the first's
                    rng.range(0.05, 0.35),     // 7 the thump's level
                    rng.range(400.0, 3_000.0), // 8 the thump's colour
                ];
            }
            "bass" | "pluck" | "pad" | "vowel" => {
                let (low, high) = match FAMILIES[family] {
                    "bass" => (28.0, 52.0),
                    "pluck" => (48.0, 84.0),
                    "pad" => (48.0, 74.0),
                    _ => (43.0, 62.0),
                };
                p = vec![
                    hz_of(rng.range(low, high)), // 0 f0
                    rng.range(0.15, 1.1),        // 1 τ
                    rng.range(0.1, 1.2),         // 2 brightness decay
                    rng.range(0.4, 1.6),         // 3 tilt
                    rng.range(0.0, 0.0006),      // 4 inharmonicity
                    rng.range(0.003, 0.012),     // 5 attack
                    rng.range(300.0, 900.0),     // 6 F1
                    rng.range(900.0, 2_500.0),   // 7 F2
                    rng.range(2_300.0, 3_300.0), // 8 F3
                    rng.range(4.0, 6.5),         // 9 vibrato Hz
                    rng.range(0.0, 0.012),       // 10 vibrato depth
                    rng.range(0.06, 0.32),       // 11 pad attack
                    rng.range(3.0, 16.0),        // 12 pad detune cents
                ];
                partials = (0..16).map(|_| rng.range(0.15, 1.0)).collect();
            }
            "bell" => {
                let ratios = [1.4, 2.0, 2.76, 3.5, 4.2, 5.4];
                p = vec![
                    hz_of(rng.range(60.0, 92.0)),
                    ratios[usize::try_from(rng.int(0, 5)).unwrap_or(0)] * rng.range(0.99, 1.01),
                    rng.range(1.0, 6.0),
                    rng.range(0.08, 0.5),
                    rng.range(0.3, 1.1),
                ];
            }
            "stab" => {
                let root = rng.range(45.0, 70.0);
                let steps = [3.0, 4.0, 5.0, 7.0];
                let second = root + steps[usize::try_from(rng.int(0, 3)).unwrap_or(0)];
                let third = second + steps[usize::try_from(rng.int(0, 3)).unwrap_or(0)];
                p = vec![
                    hz_of(root),
                    hz_of(second),
                    hz_of(third),
                    rng.range(0.12, 0.45),
                    rng.range(0.6, 1.6),
                ];
                partials = (0..18).map(|_| rng.range(0.1, 1.0)).collect();
            }
            "sweep" => {
                p = vec![
                    rng.range(200.0, 1_500.0),
                    rng.range(2_000.0, 9_000.0),
                    rng.range(0.35, 1.1),
                    if rng.chance(0.5) { 1.0 } else { -1.0 },
                    rng.range(0.5, 0.9),
                ];
            }
            "wood" => {
                let f = rng.range(380.0, 2_600.0);
                p = vec![
                    f,
                    f * rng.range(1.45, 2.95),
                    rng.range(0.008, 0.06),
                    rng.range(0.005, 0.04),
                    rng.range(0.2, 0.8),
                ];
            }
            _ => {
                // ⛔ A groove: its own kick, snare and hat, on a drawn sixteen-step bar.
                p = vec![rng.range(110.0, 150.0), 1.0];
                let bars = 1 + usize::from(p[1] > 1.5);
                for (family, density) in [(0, 0.22), (1, 0.14), (2, 0.5)] {
                    let voice = Self::draw(family, rng);
                    let mut steps: Vec<usize> =
                        (0..16 * bars).filter(|_| rng.chance(density)).collect();
                    if steps.is_empty() {
                        steps.push(usize::try_from(rng.int(0, 15)).unwrap_or(0));
                    }
                    inner.push((voice, steps));
                }
            }
        }
        let phases = (0..partials.len()).map(|_| rng.range(0.0, TAU)).collect();
        Self {
            family,
            p,
            partials,
            noise_seed: rng.next(),
            inner,
            phases,
        }
    }

    /// The family's name.
    pub fn name(&self) -> &'static str {
        FAMILIES[self.family]
    }
}

/// A one-pole low-pass's coefficient for a cutoff.
fn pole(hz: f64, rate: f64) -> f64 {
    1.0 - exp(-TAU * hz.min(0.45 * rate) / rate)
}

/// ⛔⛔ **PLAY A SOUND** at `rate`, every frequency times `pitch`, every time times `stretch`.
pub fn render(voice: &Voice, rate: f64, pitch: f64, stretch: f64) -> Vec<f64> {
    let mut noise = Rng::new(voice.noise_seed, 0);
    let p = &voice.p;
    let samples = |seconds: f64| -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = (seconds * stretch * rate).round() as usize;
        n.max(16)
    };
    let nyquist = 0.45 * rate;
    match voice.name() {
        "kick" | "tom" => {
            let is_kick = voice.name() == "kick";
            let (end, start, sweep, decay) =
                (p[0] * pitch, p[1] * pitch, p[2] * stretch, p[3] * stretch);
            let n = samples((p[3] * 4.0).clamp(0.2, 0.9));
            let (mut phase, mut low) = (0.0, 0.0);
            let click_pole = pole(if is_kick { p[7] } else { p[8] } * pitch, rate);
            let mut mode = 0.0;
            (0..n)
                .map(|i| {
                    #[allow(clippy::cast_precision_loss)]
                    let t = i as f64 / rate;
                    let f = end + (start - end) * exp(-t / sweep);
                    phase += TAU * f / rate;
                    let tone = sin(phase) * exp(-t / decay);
                    let white = noise.noise();
                    low += click_pole * (white - low);
                    if is_kick {
                        let click = (white - low) * p[4] * exp(-t / (p[5] * stretch));
                        tanh(p[6] * (tone + click)) / tanh(p[6])
                    } else {
                        mode += TAU * f * p[4] / rate;
                        let second = p[5] * sin(mode) * exp(-t / (decay * p[6]));
                        let thump = p[7] * low * 3.0 * exp(-t / (0.012 * stretch));
                        tone + second + thump
                    }
                })
                .collect()
        }
        "snare" => {
            let n = samples((p[3] * 4.0).clamp(0.15, 0.7));
            let (f1, f2) = (p[0] * pitch, p[0] * p[1] * pitch);
            let (hp, lp) = (pole(p[4] * pitch, rate), pole(p[5] * pitch, rate));
            let (mut a, mut b) = (0.0, 0.0);
            (0..n)
                .map(|i| {
                    #[allow(clippy::cast_precision_loss)]
                    let t = i as f64 / rate;
                    let tone =
                        (sin(TAU * f1 * t) + 0.5 * sin(TAU * f2 * t)) * exp(-t / (p[2] * stretch));
                    let white = noise.noise();
                    a += hp * (white - a);
                    let high = white - a;
                    b += lp * (high - b);
                    (1.0 - p[6]) * tone + p[6] * 1.6 * b * exp(-t / (p[3] * stretch))
                })
                .collect()
        }
        "hat" => {
            let n = samples((p[0] * 4.0).clamp(0.05, 0.7));
            let hp = pole(p[1] * pitch, rate);
            let mut a = 0.0;
            (0..n)
                .map(|i| {
                    #[allow(clippy::cast_precision_loss)]
                    let t = i as f64 / rate;
                    let mut metal = 0.0;
                    for f in &voice.partials {
                        let f = (f * pitch).min(nyquist);
                        let x = TAU * f * t;
                        metal += sin(x) + 0.3 * sin(3.0 * x);
                    }
                    let white = noise.noise();
                    a += hp * (white - a);
                    let env = exp(-t / (p[0] * stretch));
                    env * ((1.0 - p[2]) * (white - a) + p[2] * metal / 6.0)
                })
                .collect()
        }
        "clap" => {
            let bursts = p[0];
            let n = samples(bursts * p[1] + p[3] * 5.0);
            let centre = p[4] * pitch;
            let (hp, lp) = (pole(centre * 0.6, rate), pole(centre * 1.6, rate));
            let (mut a, mut b) = (0.0, 0.0);
            (0..n)
                .map(|i| {
                    #[allow(clippy::cast_precision_loss)]
                    let t = i as f64 / rate;
                    let mut env = 0.0;
                    let mut k = 0.0;
                    while k < bursts {
                        let at = k * p[1] * stretch;
                        if t >= at {
                            env += exp(-(t - at) / (p[2] * stretch));
                        }
                        k += 1.0;
                    }
                    let last = (bursts - 1.0) * p[1] * stretch;
                    if t >= last {
                        env += 0.5 * exp(-(t - last) / (p[3] * stretch));
                    }
                    let white = noise.noise();
                    a += hp * (white - a);
                    b += lp * ((white - a) - b);
                    env * b * 2.0
                })
                .collect()
        }
        "bass" | "pluck" | "pad" | "vowel" => tonal(voice, rate, pitch, stretch),
        "bell" => {
            let (carrier, ratio) = (p[0] * pitch, p[1]);
            let n = samples((p[4] * 3.0).clamp(0.4, 1.1));
            (0..n)
                .map(|i| {
                    #[allow(clippy::cast_precision_loss)]
                    let t = i as f64 / rate;
                    let index = p[2] * exp(-t / (p[3] * stretch));
                    let modulator = sin(TAU * carrier * ratio * t);
                    sin(TAU * carrier * t + index * modulator) * exp(-t / (p[4] * stretch))
                })
                .collect()
        }
        "stab" => {
            let gate = p[3] * stretch;
            let n = samples(p[3] + 0.08);
            let notes = [p[0] * pitch, p[1] * pitch, p[2] * pitch];
            (0..n)
                .map(|i| {
                    #[allow(clippy::cast_precision_loss)]
                    let t = i as f64 / rate;
                    let env = if t < 0.004 * stretch {
                        t / (0.004 * stretch)
                    } else if t < gate {
                        1.0
                    } else {
                        exp(-(t - gate) / (0.02 * stretch))
                    };
                    let mut s = 0.0;
                    for (v, f0) in notes.iter().enumerate() {
                        for k in 1..=6_usize {
                            #[allow(clippy::cast_precision_loss)]
                            let f = f0 * k as f64;
                            if f >= nyquist {
                                break;
                            }
                            #[allow(clippy::cast_precision_loss)]
                            let amp = voice.partials[v * 6 + k - 1] / k as f64;
                            s += amp * sin(TAU * f * t + voice.phases[v * 6 + k - 1]);
                        }
                    }
                    env * s / 6.0
                })
                .collect()
        }
        "sweep" => {
            let n = samples(p[2] * 0.75);
            let (from, to) = if p[3] > 0.0 {
                (p[0], p[1])
            } else {
                (p[1], p[0])
            };
            let (mut a, mut b) = (0.0, 0.0);
            #[allow(clippy::cast_precision_loss)]
            let length = n as f64;
            (0..n)
                .map(|i| {
                    #[allow(clippy::cast_precision_loss)]
                    let x = i as f64 / length;
                    let centre = (from + (to - from) * x) * pitch;
                    let (hp, lp) = (pole(centre * 0.7, rate), pole(centre * 1.4, rate));
                    let white = noise.noise();
                    a += hp * (white - a);
                    b += lp * ((white - a) - b);
                    let env = sin(std::f64::consts::PI * x).max(0.0) * (p[4] + (1.0 - p[4]) * x);
                    env * b * 3.0
                })
                .collect()
        }
        "wood" => {
            let n = samples((p[2].max(p[3]) * 6.0).clamp(0.05, 0.5));
            (0..n)
                .map(|i| {
                    #[allow(clippy::cast_precision_loss)]
                    let t = i as f64 / rate;
                    sin(TAU * p[0] * pitch * t) * exp(-t / (p[2] * stretch))
                        + p[4] * sin(TAU * p[1] * pitch * t) * exp(-t / (p[3] * stretch))
                })
                .collect()
        }
        _ => groove(voice, rate, pitch, stretch),
    }
}

/// ⛔ **The harmonic families** — bass, pluck, pad and vowel: additive partials with their own
/// decays, a pad's detuned voices, a vowel's formants and vibrato.
fn tonal(voice: &Voice, rate: f64, pitch: f64, stretch: f64) -> Vec<f64> {
    let p = &voice.p;
    let name = voice.name();
    let f0 = p[0] * pitch;
    let nyquist = 0.45 * rate;
    let length = match name {
        "pad" => (p[1] * 1.5).clamp(0.6, 1.1),
        "vowel" => (p[1] * 1.2).clamp(0.3, 0.8),
        _ => (p[1] * 2.0).clamp(0.25, 0.9),
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = ((length * stretch * rate).round() as usize).max(16);
    let voices: Vec<f64> = if name == "pad" {
        let cents = p[12];
        vec![
            1.0,
            super::det::ratio_of(cents / 100.0),
            super::det::ratio_of(-cents / 100.0),
        ]
    } else {
        vec![1.0]
    };
    // ⚠ Each partial's frequency and amplitude, computed once.
    let mut partials: Vec<(f64, f64, f64)> = Vec::new();
    for (k, drawn) in voice.partials.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let k = (k + 1) as f64;
        let f = f0 * k * (1.0 + p[4] * k * k).sqrt();
        if f >= nyquist {
            break;
        }
        let mut amp = drawn * exp(-p[3] * k.ln_det());
        if name == "vowel" {
            let mut formant = 0.0;
            for (centre, width) in [(p[6], 90.0), (p[7], 140.0), (p[8], 200.0)] {
                let d = (f - centre * pitch) / width;
                formant += exp(-d * d);
            }
            amp *= 0.15 + formant;
        }
        let decay = p[1] / (1.0 + p[2] * (k - 1.0));
        partials.push((f, amp, decay));
    }
    let attack = if name == "pad" { p[11] } else { p[5] } * stretch;
    let mut phases: Vec<f64> = (0..partials.len() * voices.len())
        .map(|slot| {
            voice
                .phases
                .get(slot / voices.len())
                .copied()
                .unwrap_or(0.0)
        })
        .collect();
    (0..n)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f64 / rate;
            let rise = if t < attack { t / attack } else { 1.0 };
            let wobble = if name == "vowel" {
                1.0 + p[10] * sin(TAU * p[9] / stretch * t)
            } else {
                1.0
            };
            let mut s = 0.0;
            for (j, (f, amp, decay)) in partials.iter().enumerate() {
                let env = if name == "pad" || name == "vowel" {
                    let end = length * stretch;
                    let tail = 0.12 * stretch;
                    if t > end - tail {
                        ((end - t) / tail).max(0.0)
                    } else {
                        1.0
                    }
                } else {
                    exp(-t / (decay * stretch))
                };
                for (v, detune) in voices.iter().enumerate() {
                    let slot = &mut phases[j * voices.len() + v];
                    *slot += TAU * f * detune * wobble / rate;
                    s += amp * env * sin(*slot);
                }
            }
            rise * s
        })
        .collect()
}

/// `ln` for the harmonic tilt, by `exp`'s inverse — Newton's method from a bit-level guess.
trait LnDet {
    fn ln_det(self) -> f64;
}

impl LnDet for f64 {
    fn ln_det(self) -> f64 {
        if self <= 0.0 {
            return f64::NEG_INFINITY;
        }
        // ⚠ The exponent from the bits, the mantissa refined: deterministic like `exp`.
        let bits = self.to_bits();
        #[allow(clippy::cast_possible_wrap, clippy::cast_precision_loss)]
        let exponent = ((bits >> 52) & 0x7FF) as i64 - 1_023;
        let mantissa = f64::from_bits((bits & 0x000F_FFFF_FFFF_FFFF) | 0x3FF0_0000_0000_0000);
        let mut y = mantissa - 1.0;
        for _ in 0..30 {
            let e = exp(y);
            y -= (e - mantissa) / e;
        }
        #[allow(clippy::cast_precision_loss)]
        let whole = exponent as f64;
        y + whole * std::f64::consts::LN_2
    }
}

/// ⛔ **A groove**: its voices on their steps, at its tempo; stretched, the steps move apart.
fn groove(voice: &Voice, rate: f64, pitch: f64, stretch: f64) -> Vec<f64> {
    let bpm = voice.p[0];
    let bars = 1 + usize::from(voice.p[1] > 1.5);
    let step = 60.0 / bpm / 4.0 * stretch;
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let n = ((16 * bars) as f64 * step * rate).round() as usize;
    let mut out = vec![0.0_f64; n];
    for (inner, steps) in &voice.inner {
        let hit = render(inner, rate, pitch, stretch);
        for s in steps {
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            let at = (*s as f64 * step * rate).round() as usize;
            for (k, v) in hit.iter().enumerate() {
                if let Some(slot) = out.get_mut(at + k) {
                    *slot += 0.6 * v;
                }
            }
        }
    }
    out
}

/// ⛔⛔ **WHETHER TWO SOUNDS ARE TOO CLOSE TO BE CALLED UNRELATED** — the corpus's own rule,
/// not the matcher's.
///
/// ▶ Find Similar promises to find a copy pitched up to 3 semitones or stretched up to 12 %. So
/// two sounds of one family whose pitches are within 4 semitones and lengths within −17 %/+20 %
/// of each other, **and whose timbre parameters match** (the rest of what was drawn, each in the
/// unit a pitch or a stretch leaves alone), ARE a pitched and stretched copy of each other — a
/// tom is one swept sine, and two toms a semitone and 15 % apart are the same tom moved. ▶ The
/// first measurement counted such pairs as false finds; they are redrawn instead, for the bases
/// among themselves and for every unrelated sound against every base.
///
/// ⚠ A groove is never close: its pattern is drawn afresh for each.
pub fn close(a: &Voice, b: &Voice) -> bool {
    if a.family != b.family {
        return false;
    }
    let (p, q) = (&a.p, &b.p);
    let ratio = |x: f64, y: f64| if y == 0.0 { f64::INFINITY } else { x / y };
    let near = |x: f64, y: f64, within: f64| {
        let r = ratio(x, y);
        r >= 1.0 / (1.0 + within) && r <= 1.0 + within
    };
    // The window a pitch and a stretch can move a sound across, with margin.
    let window = |pitch_a: f64, pitch_b: f64, length_a: f64, length_b: f64| {
        let r = ratio(pitch_a, pitch_b);
        (0.7937..=1.2599).contains(&r) && (0.83..=1.2).contains(&ratio(length_a, length_b))
    };
    let partials = |x: &[f64], y: &[f64], count: usize| {
        correlation(&x[..count.min(x.len())], &y[..count.min(y.len())]) > 0.8
    };
    match a.name() {
        "kick" => {
            window(p[0], q[0], p[3], q[3])
                && near(p[1] / p[0], q[1] / q[0], 0.15)
                && near(p[2] / p[3], q[2] / q[3], 0.25)
                && (p[4] - q[4]).abs() < 0.2
                && (p[6] - q[6]).abs() < 1.0
        }
        "tom" => {
            window(p[0], q[0], p[3], q[3])
                && near(p[1] / p[0], q[1] / q[0], 0.15)
                && near(p[2] / p[3], q[2] / q[3], 0.25)
                && near(p[4], q[4], 0.05)
                && (p[5] - q[5]).abs() < 0.15
        }
        "snare" => {
            window(p[0], q[0], p[3], q[3])
                && (p[1] - q[1]).abs() < 0.1
                && near(p[2] / p[3], q[2] / q[3], 0.3)
                && near(p[4] / p[0], q[4] / q[0], 0.25)
                && near(p[5] / p[0], q[5] / q[0], 0.25)
                && (p[6] - q[6]).abs() < 0.15
        }
        "hat" => {
            let mut x: Vec<f64> = a.partials.iter().map(|f| f / p[1]).collect();
            let mut y: Vec<f64> = b.partials.iter().map(|f| f / q[1]).collect();
            x.sort_by(f64::total_cmp);
            y.sort_by(f64::total_cmp);
            window(p[1], q[1], p[0], q[0])
                && (p[2] - q[2]).abs() < 0.15
                && x.iter().zip(&y).all(|(u, v)| near(*u, *v, 0.15))
        }
        "clap" => {
            window(p[4], q[4], p[3], q[3])
                && (p[0] - q[0]).abs() < 0.5
                && near(p[1] / p[3], q[1] / q[3], 0.25)
                && near(p[2] / p[3], q[2] / q[3], 0.25)
        }
        "bass" | "pluck" | "pad" | "vowel" => {
            let formants = a.name() != "vowel"
                || (near(p[6] / p[0], q[6] / q[0], 0.2) && near(p[7] / p[0], q[7] / q[0], 0.2));
            window(p[0], q[0], p[1], q[1])
                && (p[3] - q[3]).abs() < 0.3
                && (p[2] - q[2]).abs() < 0.3
                && formants
                && partials(&a.partials, &b.partials, 8)
        }
        "bell" => {
            window(p[0], q[0], p[4], q[4])
                && near(p[1], q[1], 0.03)
                && near(p[2], q[2], 0.3)
                && near(p[3] / p[4], q[3] / q[4], 0.3)
        }
        "stab" => {
            window(p[0], q[0], p[3], q[3])
                && near(p[1] / p[0], q[1] / q[0], 0.01)
                && near(p[2] / p[0], q[2] / q[0], 0.01)
                && partials(&a.partials, &b.partials, 18)
        }
        "sweep" => {
            window(p[0], q[0], p[2], q[2])
                && (p[3] - q[3]).abs() < 0.5
                && near(p[1] / p[0], q[1] / q[0], 0.2)
                && (p[4] - q[4]).abs() < 0.15
        }
        "wood" => {
            window(p[0], q[0], p[2], q[2])
                && near(p[1] / p[0], q[1] / q[0], 0.05)
                && near(p[3] / p[2], q[3] / q[2], 0.3)
                && (p[4] - q[4]).abs() < 0.2
        }
        _ => false,
    }
}

/// Pearson's correlation (0 when either is flat) — `+ − × ÷` and `sqrt` only.
fn correlation(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len().min(y.len());
    if n < 2 {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let count = n as f64;
    let (mx, my) = (
        x[..n].iter().sum::<f64>() / count,
        y[..n].iter().sum::<f64>() / count,
    );
    let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (u, v) = (x[i] - mx, y[i] - my);
        xy += u * v;
        xx += u * u;
        yy += v * v;
    }
    if xx <= 0.0 || yy <= 0.0 {
        return 0.0;
    }
    xy / (xx * yy).sqrt()
}
