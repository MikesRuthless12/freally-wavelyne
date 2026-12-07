//! The renderer: one hit of one sound, from its recipe, to its dry signal —
//! every part synthesized, levelled and summed, then finished (the onset's
//! fade, drive, filters, gate, reverse, a DC block, and the cut where it has
//! died).
//!
//! It works in `f64` (the modes and oscillators ring for seconds and must not
//! drift), filtering through the sampler's own [`Svf`] and decaying with its
//! own [`Decay`] (`f32`, PRD FR-145: *the filters and envelopes the
//! sampler's own*).
//!
//! ⛔ **The same bits everywhere:** only `+ − × ÷`, `libm`'s functions and
//! conversions, in a fixed order — no std transcendental, no hash-map order,
//! no threads, no clock. Every random choice comes from a [`seed`] of the
//! kit's, sound's and part's names and the hit's layer, round robin and
//! channel.
//!
//! **A hit:** its velocity ([`VELOCITY`], one per layer) sets how loud each
//! part is against the others (`vel_gain`), how bright (`vel_bright`, the
//! stick's contact time), how far a pitch sweeps (`vel_sweep`) and how far a
//! head's pitch bends; its round robin tunes it a hair apart (the sound's
//! `detune`) and re-seeds everything that is chance — the noise, where the
//! stick lands, the free-running oscillators' phases.

use crate::dsp::{Decay, Mode, Svf};
use crate::recipe::{Exciter, Kind, Model, Part, Sound, Wave};
use crate::rng::{seed, Rng};
use crate::{LAYERS, RATE};

pub(crate) const SR: f64 = RATE as f64;
const TAU: f64 = core::f64::consts::TAU;
const PI: f64 = core::f64::consts::PI;
/// ln(1000): an exponential falls by 60 dB over `t60` as `exp(−LN_1000·t/t60)`.
const LN_1000: f64 = 6.907_755_278_982_137;

/// Each layer's velocity (0 to 1): how hard it is struck.
pub(crate) const VELOCITY: [f64; LAYERS] = [0.42, 0.7, 1.0];

/// The onset's fade: a raised cosine over the first millisecond, so no sound
/// starts with a step (the onset check, `checks`).
pub(crate) const FADE_IN: usize = 48;

/// The circular membrane's modes in order of pitch: `(m, j_mn)`, the `n`th
/// zero of Bessel's `J_m` — `m` nodal diameters. A mode's pitch is `j_mn /
/// j_01` times the fundamental: 1, 1.593, 2.136, 2.295, 2.653, 2.917, 3.155, …
/// (`a_membranes_modes_are_bessel_zeros` checks every one against `libm::jn`.)
pub(crate) const BESSEL: [(i32, f64); 28] = [
    (0, 2.404_825_557_695_773),
    (1, 3.831_705_970_207_512),
    (2, 5.135_622_301_840_683),
    (0, 5.520_078_110_286_311),
    (3, 6.380_161_895_923_984),
    (1, 7.015_586_669_815_619),
    (4, 7.588_342_434_503_805),
    (2, 8.417_244_140_399_865),
    (0, 8.653_727_912_911_012),
    (5, 8.771_483_815_959_954),
    (3, 9.761_023_129_981_67),
    (6, 9.936_109_524_217_684),
    (1, 10.173_468_135_062_72),
    (4, 11.064_709_488_501_19),
    (7, 11.086_370_019_244_36),
    (2, 11.619_841_172_149_06),
    (0, 11.791_534_439_014_28),
    (8, 12.225_092_264_004_58),
    (5, 12.338_604_197_466_91),
    (3, 13.015_200_721_698_43),
    (1, 13.323_691_936_314_22),
    (9, 13.354_300_477_435_33),
    (6, 13.589_290_170_541_22),
    (4, 14.372_536_671_617_59),
    (10, 14.475_500_686_554_54),
    (2, 14.795_951_782_351_26),
    (7, 14.821_268_727_013_17),
    (0, 14.930_917_708_487_79),
];

/// One hit to render.
pub(crate) struct Hit<'a> {
    pub kit: &'a str,
    pub sound: &'a Sound,
    pub layer: usize,
    pub robin: usize,
    /// The velocity, 0 to 1.
    pub v: f64,
    /// The render's length in samples (the sound's `length`).
    pub len: usize,
}

impl<'a> Hit<'a> {
    pub(crate) fn new(kit: &'a str, sound: &'a Sound, layer: usize, robin: usize) -> Self {
        Self {
            kit,
            sound,
            layer,
            robin,
            v: VELOCITY[layer],
            len: (sound.length * SR) as usize,
        }
    }

    /// The factor on a low- or band-pass cutoff at this velocity: 1 at the
    /// loudest layer, `octaves` octaves down at the softest.
    fn bright(&self, octaves: f64) -> f64 {
        libm::exp2(octaves * (self.v - 1.0) / (1.0 - VELOCITY[0]))
    }

    /// This round robin's tuning: half the sound's `detune` flat or sharp.
    fn tune(&self) -> f64 {
        let side = if self.robin == 0 { -0.5 } else { 0.5 };
        1.0 + self.sound.detune * side
    }

    /// The seed of this hit's chance for part `part` on channel `ch`.
    fn hit_seed(&self, part: usize, ch: usize, what: &str) -> u64 {
        let nums = [part, self.layer, self.robin, ch].map(|n| n as u64);
        seed(&[self.kit, &self.sound.id, what], &nums)
    }

    /// The seed of the instrument itself — the same on every hit (a cymbal's
    /// modes do not change between strokes).
    fn body_seed(&self, part: usize, what: &str) -> u64 {
        seed(&[self.kit, &self.sound.id, what], &[part as u64])
    }
}

/// The dry hit: one channel, or two for a stereo sound.
pub(crate) fn dry(hit: &Hit) -> Vec<Vec<f64>> {
    let s = hit.sound;
    let chans = if s.stereo { 2 } else { 1 };
    let mut out = vec![vec![0.0; hit.len]; chans];
    // Each part's centre render, for the wires that follow a head.
    let mut done: Vec<Vec<f64>> = Vec::with_capacity(s.parts.len());
    for (i, p) in s.parts.iter().enumerate() {
        let centre = part(hit, i, p, 0, &done);
        // Each part is levelled to its own peak first, so a recipe's `gain`
        // is simply how loud its peak is against the others' at the hardest
        // layer, and `vel_gain` how that balance moves with the velocity.
        let own = centre.iter().fold(0.0f64, |m, x| m.max(libm::fabs(*x)));
        let level = if own > 0.0 { 1.0 / own } else { 0.0 };
        let gain = level * p.gain * libm::pow(hit.v, p.vel_gain);
        if chans == 1 {
            add(&mut out[0], &centre, gain);
        } else {
            // Constant power, unity in the centre.
            let angle = (p.pan.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
            let sides = [libm::cos(angle), libm::sin(angle)].map(|g| g * core::f64::consts::SQRT_2);
            if p.width <= 0.0 {
                for (c, ch) in out.iter_mut().enumerate() {
                    add(ch, &centre, gain * sides[c]);
                }
            } else {
                let a = libm::cos(p.width * PI / 2.0);
                let b = libm::sin(p.width * PI / 2.0);
                for (c, ch) in out.iter_mut().enumerate() {
                    let own = part(hit, i, p, c + 1, &done);
                    add(ch, &centre, gain * sides[c] * a);
                    add(ch, &own, gain * sides[c] * b);
                }
            }
        }
        done.push(centre);
    }
    master(hit, &mut out);
    out
}

fn add(into: &mut [f64], from: &[f64], gain: f64) {
    for (y, x) in into.iter_mut().zip(from) {
        *y += x * gain;
    }
}

/// One part on channel `ch` (0 the centre, 1 left, 2 right), the full length.
fn part(hit: &Hit, idx: usize, p: &Part, ch: usize, done: &[Vec<f64>]) -> Vec<f64> {
    let mut x = vec![0.0; hit.len];
    let start = ((p.delay * SR) as usize).min(hit.len);
    let body = &mut x[start..];
    match p.kind {
        Kind::Tone => tone(hit, p, body),
        Kind::Noise => noise(hit, idx, p, ch, body),
        Kind::Metal => metal(hit, idx, p, ch, body),
        Kind::Modal => modal(hit, idx, p, ch, body),
        Kind::Wires => wires(hit, idx, p, ch, &done[p.follow][start..], body),
    }
    x
}

/// A part's envelope over `len` samples: a rise over `attack` (shaped by
/// `curve`), `hold`, then the `decay` (with its `tail` beneath), and
/// `bloom`'s slow fade-in over it all.
fn envelope(p: &Part, len: usize) -> Vec<f64> {
    let attack = (p.attack * SR) as usize;
    let hold = (p.hold * SR) as usize;
    let mut main = p.decay.map(struck);
    let mut tail = p.tail.map(struck);
    let tail_gain = if tail.is_some() { p.tail_gain } else { 0.0 };
    let bloom = if p.bloom > 0.0 {
        libm::exp(-1.0 / (p.bloom * SR))
    } else {
        0.0
    };
    let mut unbloomed = 1.0;
    (0..len)
        .map(|i| {
            let rise = if i < attack {
                let u = i as f64 / attack as f64;
                if p.curve == 1.0 {
                    u
                } else {
                    libm::pow(u, p.curve)
                }
            } else {
                1.0
            };
            let fall = if i >= attack + hold {
                let m = main.as_mut().map_or(1.0, |d| f64::from(d.tick()));
                let t = tail.as_mut().map_or(0.0, |d| f64::from(d.tick()));
                (1.0 - tail_gain) * m + tail_gain * t
            } else {
                1.0
            };
            let b = if p.bloom > 0.0 { 1.0 - unbloomed } else { 1.0 };
            unbloomed = flush(unbloomed * bloom);
            rise * fall * b
        })
        .collect()
}

/// A [`Decay`] of `t60` seconds, struck.
fn struck(t60: f64) -> Decay {
    let mut d = Decay::new(t60 as f32, RATE as f32);
    d.strike(1.0);
    d
}

/// A filter run over `out`: `from` Hz, gliding (in a straight line of
/// pitch) to `to` over `glide` seconds.
fn svf(out: &mut [f64], mode: Mode, from: f64, to: Option<f64>, glide: f64, q: f64) {
    let mut f = Svf::new(mode);
    f.set_q(from as f32, q as f32, RATE as f32);
    let span = (glide * SR).max(1.0);
    for (i, y) in out.iter_mut().enumerate() {
        if let Some(to) = to {
            if i % 16 == 0 {
                let u = (i as f64 / span).min(1.0);
                f.set_q(
                    (from * libm::pow(to / from, u)) as f32,
                    q as f32,
                    RATE as f32,
                );
            }
        }
        *y = f64::from(f.tick(*y as f32));
    }
}

/// The part's band-pass (brighter when struck harder), if it has one.
fn band(hit: &Hit, p: &Part, out: &mut [f64]) {
    if let Some(bp) = p.bp {
        let b = hit.bright(p.vel_bright);
        let to = if p.lp.is_none() {
            p.glide_to.map(|g| g * b)
        } else {
            None
        };
        svf(out, Mode::Band, bp * b, to, p.glide_time, p.q);
    }
}

/// The part's high- and low-pass (the low-pass brighter when struck harder).
fn passes(hit: &Hit, p: &Part, out: &mut [f64]) {
    if let Some(hp) = p.hp {
        svf(
            out,
            Mode::High,
            hp,
            None,
            0.0,
            core::f64::consts::FRAC_1_SQRT_2,
        );
    }
    if let Some(lp) = p.lp {
        let b = hit.bright(p.vel_bright);
        let to = p.glide_to.map(|g| g * b);
        svf(
            out,
            Mode::Low,
            lp * b,
            to,
            p.glide_time,
            core::f64::consts::FRAC_1_SQRT_2,
        );
    }
}

/// The periodic Bernoulli polynomial `B₃` of a phase: `∬ 2·B₁`, the saw's second antiderivative.
fn b3(x: f64) -> f64 {
    let x = x.rem_euclid(1.0);
    x * x * x - 1.5 * x * x + 0.5 * x
}

/// ⛔ **A band-limited waveform by its differentiated polynomial (DPW), never by a correction
/// pulse** (the legal register's patents row, 2026-12-05: the PolyBLEP that stood here is claimed
/// by a live patent, Korg's US 7,589,272 B2, to 2028). The second difference of the shape's second
/// antiderivative across `t`, `t − dt`, `t − 2dt`, over `dt²`: the naive shape averaged by two
/// one-sample boxes, the response the PolyBLEP had, one sample later. `anti` is that
/// antiderivative; `naive` the shape itself, for a step too small to difference.
fn dpw(anti: impl Fn(f64) -> f64, naive: impl Fn(f64) -> f64, t: f64, dt: f64) -> f64 {
    if dt < 1.0e-5 {
        return naive(t);
    }
    (anti(t) - 2.0 * anti(t - dt) + anti(t - 2.0 * dt)) / (dt * dt)
}

/// A band-limited square at phase `t` (0 to 1): `2·B₁(t + ½) − 2·B₁(t)`.
fn square(t: f64, dt: f64) -> f64 {
    dpw(
        |x| (b3(x + 0.5) - b3(x)) / 3.0,
        |x| if x.rem_euclid(1.0) < 0.5 { 1.0 } else { -1.0 },
        t,
        dt,
    )
}

fn wave(w: Wave, t: f64, dt: f64) -> f64 {
    match w {
        Wave::Sine => libm::sin(TAU * t),
        Wave::Triangle => {
            if t < 0.25 {
                4.0 * t
            } else if t < 0.75 {
                2.0 - 4.0 * t
            } else {
                4.0 * t - 4.0
            }
        }
        Wave::Square => square(t, dt),
        // The saw starts half a cycle in, as it always did: `2·B₁(t + ½)`.
        Wave::Saw => dpw(
            |x| b3(x + 0.5) / 3.0,
            |x| 2.0 * (x + 0.5).rem_euclid(1.0) - 1.0,
            t,
            dt,
        ),
    }
}

/// An oscillator with its pitch sweep, envelope and drive.
fn tone(hit: &Hit, p: &Part, out: &mut [f64]) {
    let end = p.freq * hit.tune();
    let start = p.sweep.map_or(end, |s| {
        end * libm::pow(s / p.freq, libm::pow(hit.v, p.vel_sweep))
    });
    let env = envelope(p, out.len());
    let k = if p.drive > 0.0 {
        1.0 + p.drive * 6.0 * hit.v
    } else {
        0.0
    };
    let norm = if k > 0.0 { 1.0 / libm::tanh(k) } else { 1.0 };
    let fall = libm::exp(-1.0 / (p.sweep_time.max(1e-4) * SR));
    let mut swept = 1.0;
    let mut phase = 0.0;
    for (i, y) in out.iter_mut().enumerate() {
        let f = if p.sweep_log {
            let u = (i as f64 / (p.sweep_time.max(1e-4) * SR)).min(1.0);
            start * libm::pow(end / start, u)
        } else {
            end + (start - end) * swept
        };
        swept = flush(swept * fall);
        let dt = (f / SR).min(0.45);
        let x = wave(p.wave, phase, dt) * env[i];
        phase += dt;
        phase -= libm::floor(phase);
        *y = if k > 0.0 { libm::tanh(k * x) * norm } else { x };
    }
    band(hit, p, out);
    passes(hit, p, out);
}

/// White noise or sparse grains, through the envelope (or the clap's
/// bursts), then the filters.
fn noise(hit: &Hit, idx: usize, p: &Part, ch: usize, out: &mut [f64]) {
    let mut rng = Rng::new(hit.hit_seed(idx, ch, "noise"));
    let env = if p.bursts > 1 {
        bursts(hit, idx, ch, p, out.len())
    } else {
        envelope(p, out.len())
    };
    if p.density > 0.0 {
        // Grains as loud, on average, as the white noise they replace.
        let chance = (p.density / SR).min(1.0);
        let level = 0.577 / libm::sqrt(chance * 0.52);
        for y in out.iter_mut() {
            *y = if rng.unit() < chance {
                let a = rng.range(0.4, 1.0) * level;
                if rng.unit() < 0.5 {
                    -a
                } else {
                    a
                }
            } else {
                0.0
            };
        }
    } else {
        for y in out.iter_mut() {
            *y = rng.bipolar();
        }
    }
    for (y, e) in out.iter_mut().zip(&env) {
        *y *= e;
    }
    band(hit, p, out);
    passes(hit, p, out);
}

/// A clap's envelope: `bursts − 1` short bursts, each `spacing` (± a
/// fifth) after the last, then the part's own envelope from the final one.
fn bursts(hit: &Hit, idx: usize, ch: usize, p: &Part, len: usize) -> Vec<f64> {
    let mut rng = Rng::new(hit.hit_seed(idx, ch, "bursts"));
    let main = envelope(p, len);
    let fall = libm::pow(0.001, 1.0 / (p.burst_decay.max(1e-4) * SR));
    let mut env = vec![0.0; len];
    let mut at = 0.0;
    for _ in 1..p.bursts {
        let start = ((at * SR) as usize).min(len);
        let mut level = 1.0;
        for (k, e) in env[start..].iter_mut().enumerate() {
            // A 0.2 ms rise: a burst never starts with a step.
            let rise = (k as f64 / 10.0).min(1.0);
            *e += level * rise;
            level *= fall;
            if level < 1e-7 {
                break;
            }
        }
        at += p.spacing * rng.range(0.8, 1.2);
    }
    let start = ((at * SR) as usize).min(len);
    for (e, m) in env[start..].iter_mut().zip(&main) {
        *e += m;
    }
    env
}

/// Square oscillators at `freqs`, free-running (each hit catches them at new
/// phases): band-passed, enveloped, then high- and low-passed.
fn metal(hit: &Hit, idx: usize, p: &Part, ch: usize, out: &mut [f64]) {
    let mut rng = Rng::new(hit.hit_seed(idx, ch, "metal"));
    let tune = hit.tune();
    let mut oscs: Vec<(f64, f64)> = p
        .freqs
        .iter()
        .map(|f| (rng.unit(), (f * tune / SR).min(0.45)))
        .collect();
    let scale = 1.0 / oscs.len() as f64;
    for y in out.iter_mut() {
        let mut s = 0.0;
        for (phase, dt) in oscs.iter_mut() {
            s += square(*phase, *dt);
            *phase += *dt;
            if *phase >= 1.0 {
                *phase -= 1.0;
            }
        }
        *y = s * scale;
    }
    band(hit, p, out);
    let env = envelope(p, out.len());
    for (y, e) in out.iter_mut().zip(&env) {
        *y *= e;
    }
    passes(hit, p, out);
}

/// One mode of a struck body.
struct ModeSpec {
    /// Hz.
    f: f64,
    amp: f64,
    /// Seconds to fall by 60 dB.
    t60: f64,
    /// Above `bloom_from`: fades in with the bloom.
    late: bool,
}

/// A struck body: a bank of decaying modes, each a complex one-pole
/// resonator `z ← p·z + x` (the excitation into its real part, its
/// imaginary part heard — so each mode starts from zero, a sine). A head's
/// pitch bend moves every pole together, decaying back over `bend_time`.
///
/// The modes ring four at a time (longest-ringing first, so each four ring
/// about as long): four independent recursions the processor overlaps, their
/// sum always taken in the same order. Each mode stops 96 dB down.
fn modal(hit: &Hit, idx: usize, p: &Part, ch: usize, out: &mut [f64]) {
    let modes = modes_of(hit, idx, p);
    let exc = exciter(hit, idx, ch, p);
    let len = out.len();
    let blooms = p.bloom > 0.0 && modes.iter().any(|m| m.late);
    let mut late = if blooms { vec![0.0; len] } else { Vec::new() };
    let bend = p.bend * hit.v * hit.v;
    let bend_fall = libm::exp(-16.0 / (p.bend_time.max(1e-3) * SR));
    let end_of = |m: &ModeSpec| {
        exc.len()
            .saturating_add((m.t60 * 1.6 * SR) as usize)
            .min(len)
    };
    for blooming in [false, true] {
        let mut set: Vec<&ModeSpec> = modes
            .iter()
            .filter(|m| (blooms && m.late) == blooming)
            .collect();
        set.sort_by_key(|m| core::cmp::Reverse(end_of(m)));
        let target: &mut [f64] = if blooming {
            &mut late[..]
        } else {
            &mut out[..]
        };
        for quad in set.chunks(4) {
            ring(quad, &exc, end_of(quad[0]), bend, bend_fall, target);
        }
    }
    if blooms {
        let k = libm::exp(-1.0 / (p.bloom * SR));
        let mut unbloomed = 1.0;
        for (y, l) in out.iter_mut().zip(&late) {
            *y += (1.0 - unbloomed) * l;
            unbloomed = flush(unbloomed * k);
        }
    }
    if p.attack > 0.0 || p.hold > 0.0 || p.tail.is_some() {
        // A modal part's `decay` is its modes'; only the rise shapes it here.
        let shape = Part {
            decay: None,
            bloom: 0.0,
            ..p.clone()
        };
        for (y, e) in out.iter_mut().zip(envelope(&shape, len)) {
            *y *= e;
        }
    }
    band(hit, p, out);
    passes(hit, p, out);
}

/// Up to four modes rung over `target[..end]`, struck by `exc`, their pitch
/// bent by `bend` (decaying by `bend_fall` every 16 samples).
fn ring(
    quad: &[&ModeSpec],
    exc: &[f64],
    end: usize,
    bend: f64,
    bend_fall: f64,
    target: &mut [f64],
) {
    // An empty lane: no pole, no gain — silent.
    let mut f = [0.0f64; 4];
    let mut r = [0.0f64; 4];
    let mut amp = [0.0f64; 4];
    for (l, m) in quad.iter().enumerate() {
        f[l] = m.f;
        r[l] = libm::exp(-LN_1000 / (m.t60.max(1e-3) * SR));
        amp[l] = m.amp;
    }
    let poles = |bent: f64| {
        let mut pr = [0.0f64; 4];
        let mut pi = [0.0f64; 4];
        for l in 0..4 {
            let w = (TAU * f[l] * (1.0 + bent) / SR).min(0.95 * PI);
            pr[l] = r[l] * libm::cos(w);
            pi[l] = r[l] * libm::sin(w);
        }
        (pr, pi)
    };
    let mut bent = bend;
    let (mut pr, mut pi) = poles(bent);
    let mut zr = [0.0f64; 4];
    let mut zi = [0.0f64; 4];
    for (i, y) in target[..end].iter_mut().enumerate() {
        if bend != 0.0 && i % 16 == 0 && i > 0 {
            bent *= bend_fall;
            (pr, pi) = poles(bent);
        }
        let x = exc.get(i).copied().unwrap_or(0.0);
        for l in 0..4 {
            let nr = pr[l] * zr[l] - pi[l] * zi[l] + x;
            zi[l] = pr[l] * zi[l] + pi[l] * zr[l];
            zr[l] = nr;
        }
        *y += amp[0] * zi[0] + amp[1] * zi[1] + amp[2] * zi[2] + amp[3] * zi[3];
    }
}

/// The modes of a `modal` part, for this hit.
fn modes_of(hit: &Hit, idx: usize, p: &Part) -> Vec<ModeSpec> {
    let tune = hit.tune();
    let f0 = p.freq * tune;
    let decay = p.decay.unwrap_or(0.5);
    let mut body = Rng::new(hit.body_seed(idx, "modes"));
    let mut stroke = Rng::new(hit.hit_seed(idx, 0, "stroke"));
    let nyquist = 0.45 * SR;
    let late = |f: f64| p.bloom_from > 0.0 && f >= p.bloom_from;
    let t60 = |f: f64| decay * libm::pow(f / f0, -p.tilt);
    let mut out = Vec::new();
    match p.model {
        Model::Membrane => {
            let n = if p.modes == 0 { 18 } else { p.modes }.min(BESSEL.len());
            // Where this stroke lands: the recipe's spot, give or take.
            let at = (p.strike + 0.04 * stroke.bipolar()).clamp(0.0, 0.95);
            for &(m, j) in &BESSEL[..n] {
                let f = f0 * j / BESSEL[0].1 * (1.0 + 0.003 * body.bipolar());
                if f >= nyquist {
                    continue;
                }
                let shape = libm::jn(m, j * at) / libm::fabs(libm::jn(m + 1, j));
                // A mode with more nodal lines moves less air: less of it
                // reaches a microphone.
                let radiates =
                    [1.0, 0.6, 0.45, 0.35][(m as usize).min(3)] * libm::pow(BESSEL[0].1 / j, 0.7);
                out.push(ModeSpec {
                    f,
                    amp: shape * radiates,
                    t60: t60(f),
                    late: late(f),
                });
            }
        }
        Model::Plate => {
            let n = if p.modes == 0 { 60 } else { p.modes };
            let top = p.top * tune;
            for k in 0..n {
                let x = ((k as f64 + 0.5 + p.spread * body.bipolar()) / n as f64).clamp(0.0, 1.0);
                let f = f0 + (top - f0) * libm::pow(x, p.warp);
                let sign = if body.unit() < 0.5 { -1.0 } else { 1.0 };
                let amp = sign
                    * body.range(0.35, 1.0)
                    * stroke.range(0.7, 1.3)
                    * libm::pow(f / f0, -p.slope);
                if f < nyquist {
                    out.push(ModeSpec {
                        f,
                        amp,
                        t60: t60(f),
                        late: late(f),
                    });
                }
            }
        }
        Model::Free => {
            for (k, ratio) in p.ratios.iter().enumerate() {
                let f = f0 * ratio;
                if f >= nyquist {
                    continue;
                }
                let amp = p.amps.get(k).copied().unwrap_or(1.0) * stroke.range(0.85, 1.15);
                let t = p.decays.get(k).copied().unwrap_or_else(|| t60(f));
                out.push(ModeSpec {
                    f,
                    amp,
                    t60: t,
                    late: late(f),
                });
            }
        }
    }
    // The dense modes above the table's: a head's or a bar's upper
    // partials, as many as the recipe asks, thicker towards the top (a
    // two-dimensional body's modes crowd as they rise).
    if p.extra > 0 && p.model != Model::Plate {
        let from = out.iter().map(|m| m.f).fold(f0, f64::max);
        let top = (p.top * tune).min(nyquist);
        if top > from {
            for k in 0..p.extra {
                let u = ((k as f64 + 0.5 + 0.45 * body.bipolar()) / p.extra as f64).clamp(0.0, 1.0);
                let f = libm::sqrt(from * from + u * (top * top - from * from));
                let sign = if body.unit() < 0.5 { -1.0 } else { 1.0 };
                let amp = sign
                    * p.extra_gain
                    * body.range(0.3, 1.0)
                    * stroke.range(0.6, 1.4)
                    * libm::pow(f / from, -p.slope);
                out.push(ModeSpec {
                    f,
                    amp,
                    t60: t60(f),
                    late: late(f),
                });
            }
        }
    }
    out
}

/// What strikes a body, its area 1: a stick's half-sine `pulse` (its
/// `contact` longer, so darker, when struck softer), a Hann-shaped `noise`
/// burst, or a `brush`'s bristles — many tiny pulses over the contact, on a
/// soft push.
fn exciter(hit: &Hit, idx: usize, ch: usize, p: &Part) -> Vec<f64> {
    let mut rng = Rng::new(hit.hit_seed(idx, ch, "exciter"));
    let contact = p.contact * libm::pow(hit.v, -0.6) * (1.0 + 0.04 * rng.bipolar());
    let n = ((contact * SR) as usize).max(2);
    let hann = |i: usize| libm::sin(PI * (i as f64 + 0.5) / n as f64);
    let mut x: Vec<f64> = match p.exciter {
        Exciter::Pulse => (0..n).map(hann).collect(),
        Exciter::Noise => (0..n).map(|i| hann(i) * hann(i) * rng.bipolar()).collect(),
        Exciter::Brush => {
            let mut x: Vec<f64> = (0..n).map(|i| 0.5 * hann(i)).collect();
            let pulse = 4usize;
            for _ in 0..32 {
                let at = (rng.unit() * (n.saturating_sub(pulse)) as f64) as usize;
                let a = rng.range(0.3, 1.0) * if rng.unit() < 0.5 { -1.0 } else { 1.0 };
                for k in 0..pulse {
                    if let Some(s) = x.get_mut(at + k) {
                        *s += a * libm::sin(PI * (k as f64 + 0.5) / pulse as f64);
                    }
                }
            }
            x
        }
    };
    let area: f64 = x.iter().map(|s| libm::fabs(*s)).sum();
    if area > 0.0 {
        for s in &mut x {
            *s /= area;
        }
    }
    x
}

/// A snare's wires: noise that rattles while the head (the part `follow`
/// names) moves past `threshold`, following its low modes' motion — so the
/// buzz pulses with the head, thins as it settles, and rings `decay`
/// seconds after it lets go. A softer stroke moves the head less, so the
/// wires speak for less of it.
fn wires(hit: &Hit, idx: usize, p: &Part, ch: usize, head: &[f64], out: &mut [f64]) {
    let len = out.len();
    let mut low = Svf::new(Mode::Low);
    low.set_q(600.0, 0.707, RATE as f32);
    let release = libm::exp(-1.0 / (0.004 * SR));
    let mut motion = vec![0.0; len];
    let mut level = 0.0f64;
    let mut peak = 0.0f64;
    for (m, x) in motion.iter_mut().zip(head) {
        let d = f64::from(low.tick(*x as f32)).abs();
        level = if d > level { d } else { flush(level * release) };
        *m = level;
        peak = peak.max(level);
    }
    if peak <= 0.0 {
        out.fill(0.0);
        return;
    }
    let scale = libm::sqrt(hit.v) / peak;
    let ring = p
        .decay
        .map_or(0.0, |t| libm::pow(0.001, 1.0 / (t.max(1e-3) * SR)));
    let smooth = libm::exp(-1.0 / (0.0005 * SR));
    let threshold = p.threshold.clamp(0.0, 0.95);
    let mut rng = Rng::new(hit.hit_seed(idx, ch, "wires"));
    let (mut held, mut smoothed) = (0.0f64, 0.0f64);
    for (y, m) in out.iter_mut().zip(&motion) {
        let push = ((m * scale - threshold) / (1.0 - threshold)).clamp(0.0, 1.0);
        held = push.max(flush(held * ring));
        smoothed = flush(held + (smoothed - held) * smooth);
        *y = rng.bipolar() * smoothed;
    }
    band(hit, p, out);
    passes(hit, p, out);
}

/// The whole sound's finish: the onset's fade, drive, filters and gate;
/// turned backwards if a reverse (and faded in again); then the DC block,
/// and the cut where it has died.
///
/// The fade comes first: faded after the DC block, it would take away part
/// of the first lobe and leave the rest as DC.
fn master(hit: &Hit, out: &mut [Vec<f64>]) {
    let s = hit.sound;
    fade_in(out);
    if s.drive > 0.0 {
        let peak = peak_of(out);
        if peak > 0.0 {
            let k = 1.0 + s.drive * 4.0 * hit.v;
            let norm = 1.0 / libm::tanh(k);
            for x in out.iter_mut().flat_map(|c| c.iter_mut()) {
                *x = libm::tanh(k * *x / peak) * norm;
            }
        }
    }
    for ch in out.iter_mut() {
        if let Some(hp) = s.hp {
            svf(
                ch,
                Mode::High,
                hp,
                None,
                0.0,
                core::f64::consts::FRAC_1_SQRT_2,
            );
        }
        if let Some(lp) = s.lp {
            svf(
                ch,
                Mode::Low,
                lp,
                None,
                0.0,
                core::f64::consts::FRAC_1_SQRT_2,
            );
        }
        if let Some(gate) = s.gate {
            // Held, then closed with a 10 ms time constant: never a step.
            let open = (gate * SR) as usize;
            let close = libm::exp(-1.0 / (0.01 * SR));
            let mut g = 1.0;
            for x in ch.iter_mut().skip(open) {
                *x *= g;
                g = flush(g * close);
            }
        }
    }
    if s.reverse {
        reverse(s.release, out);
        fade_in(out);
    }
    for ch in out.iter_mut() {
        dc_block(ch);
    }
    // Cut 30 ms after the hit has died, 96 dB under its peak: nothing after
    // it can be heard, and the microphones need not hear it. (The 30 ms leave
    // the render's own tail, faded 70 dB down, its room.)
    let floor = peak_of(out) * libm::pow(10.0, -96.0 / 20.0);
    let last = out
        .iter()
        .filter_map(|c| c.iter().rposition(|x| libm::fabs(*x) > floor))
        .max()
        .unwrap_or(0);
    let keep = last + 1 + (0.03 * SR) as usize;
    for ch in out.iter_mut() {
        ch.truncate(keep);
    }
}

/// A raised cosine over the first [`FADE_IN`] samples: no sound starts with
/// a step.
fn fade_in(out: &mut [Vec<f64>]) {
    for ch in out.iter_mut() {
        for (i, x) in ch.iter_mut().take(FADE_IN).enumerate() {
            *x *= 0.5 - 0.5 * libm::cos(PI * i as f64 / FADE_IN as f64);
        }
    }
}

/// The largest sample of every channel, as a ratio.
pub(crate) fn peak_of(chans: &[Vec<f64>]) -> f64 {
    chans
        .iter()
        .flat_map(|c| c.iter())
        .fold(0.0, |m, x| m.max(libm::fabs(*x)))
}

/// Backwards: cut where the sound has died (75 dB under its peak), turn it
/// round, and let the new end — the old onset — fall away over `release`
/// (a sixth-power curve: most of the fall in its first third, more than
/// 80 dB down by its last fifth).
fn reverse(release: f64, out: &mut [Vec<f64>]) {
    let floor = peak_of(out) * libm::pow(10.0, -75.0 / 20.0);
    let last = out
        .iter()
        .filter_map(|c| c.iter().rposition(|x| libm::fabs(*x) > floor))
        .max()
        .unwrap_or(0);
    let r = ((release * SR) as usize).max(1);
    for ch in out.iter_mut() {
        ch.truncate(last + 1);
        ch.reverse();
        let n = ch.len();
        for (k, x) in ch.iter_mut().skip(n.saturating_sub(r)).enumerate() {
            let u = 1.0 - (k + 1) as f64 / r.min(n) as f64;
            *x *= u * u * u * u * u * u;
        }
    }
}

/// A decaying value too small to matter (under 1e-30) as exact zero, so it
/// never reaches the subnormal numbers, where every operation is a hundred
/// times slower.
#[inline]
pub fn flush(x: f64) -> f64 {
    if x.abs() < 1e-30 {
        0.0
    } else {
        x
    }
}

/// A one-pole DC block at 12 Hz.
fn dc_block(ch: &mut [f64]) {
    let r = libm::exp(-TAU * 12.0 / SR);
    let (mut x1, mut y1) = (0.0, 0.0);
    for x in ch.iter_mut() {
        let y = *x - x1 + r * y1;
        x1 = *x;
        y1 = y;
        *x = y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_membranes_modes_are_bessel_zeros() {
        for (k, &(m, j)) in BESSEL.iter().enumerate() {
            assert!(libm::jn(m, j).abs() < 1e-9, "J_{m}({j}) is not a zero");
            if k > 0 {
                assert!(j > BESSEL[k - 1].1, "the table is in order of pitch");
            }
        }
        // The ratios the PRD names: 1, 1.594, 2.136, 2.296, 2.653, 2.918, 3.156, 3.501.
        let ratio = |k: usize| BESSEL[k].1 / BESSEL[0].1;
        for (k, want) in [1.0, 1.594, 2.136, 2.296, 2.653, 2.918, 3.156, 3.501]
            .into_iter()
            .enumerate()
        {
            assert!((ratio(k) - want).abs() < 0.002, "mode {k}: {}", ratio(k));
        }
    }
}
