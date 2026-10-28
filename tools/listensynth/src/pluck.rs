//! The plucked strings (the `bass-line` and `guitar-chords` fixtures): each
//! pluck an additive tone, as a plucked string sounds.
//!
//! - **Slightly inharmonic:** partial `n` at `n · f0 · √(1 + B·n²) / √(1 + B)`,
//!   so the first partial is the note itself, exactly.
//! - **Where it is plucked:** at `position` of the string's length, so the
//!   partials near a multiple of `1 / position` are weak; each partial falls
//!   as `1 / n^rolloff`, and a softer pluck is darker.
//! - **Fast attack, exponential decays:** a 1 ms rise, then each partial
//!   dies on its own (`decay` seconds to fall 60 dB for the lowest, scaled
//!   down the higher the note, shorter up the partials by `tilt`).
//! - **The pluck's noise:** a few milliseconds of band-passed noise as the
//!   finger or pick leaves the string.
//! - **Damped** at its release: the string falls 60 dB in `damp` seconds.
//!
//! A pluck's sound begins on its `start` sample: that sample is the note's
//! truth.

use core::f64::consts::{PI, TAU};

use serde::Deserialize;

use crate::dsp::{fall, gain, midi_hz, rise, Biquad, Clock, Phasor};
use crate::rng::Rng;

/// A string's recipe (`[string]` in `bass-line.toml` and `guitar-chords.toml`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StringModel {
    /// The inharmonicity `B`.
    pub(crate) inharmonicity: f64,
    /// Where it is plucked, a fraction of its length (0 to 0.5).
    pub(crate) position: f64,
    /// The lowest partial's decay at E2 (seconds to fall 60 dB); a third
    /// shorter each octave up.
    pub(crate) decay: f64,
    /// How much shorter each partial up decays: `decay / (1 + tilt·(n − 1))`.
    pub(crate) tilt: f64,
    /// Seconds to fall 60 dB once released.
    pub(crate) damp: f64,
    /// The highest partial, Hz.
    pub(crate) top: f64,
    /// The partials' fall: `1 / n^rolloff`.
    pub(crate) rolloff: f64,
    /// The pluck's noise against the tone, dB.
    pub(crate) noise: f64,
    /// The pluck noise's centre, Hz.
    pub(crate) noise_hz: f64,
}

/// One pluck: from `start` to its release at `end` (samples), its MIDI note
/// and how hard (0 to 1).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pluck {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) midi: u8,
    pub(crate) vel: f64,
}

const MAX_PARTIALS: usize = 40;

/// `p` added into `out` at `rate`, its chance (the partials' phases, the
/// noise) from `rng`.
pub(crate) fn pluck(out: &mut [f64], p: Pluck, s: &StringModel, rate: f64, rng: &mut Rng) {
    let clock = Clock::new(rate);
    let m = f64::from(p.midi);
    let f0 = midi_hz(m);
    let stretch = 1.0 / libm::sqrt(1.0 + s.inharmonicity);
    let decay = s.decay * libm::exp2(-(m - 40.0) / 21.0);
    let dark = 0.08 * (1.0 - p.vel);
    let mut partials: Vec<(f64, f64, f64, Phasor)> = Vec::new();
    for n in 1..=MAX_PARTIALS {
        let nf = n as f64;
        let f = nf * f0 * libm::sqrt(1.0 + s.inharmonicity * nf * nf) * stretch;
        if f > s.top.min(0.45 * rate) {
            break;
        }
        let amp = libm::fabs(libm::sin(PI * nf * s.position)) / libm::pow(nf, s.rolloff)
            * libm::exp(-dark * (nf - 1.0));
        let t60 = decay / (1.0 + s.tilt * (nf - 1.0));
        partials.push((
            amp,
            1.0,
            fall(t60, rate),
            Phasor::new(f, rng.range(0.0, TAU), rate),
        ));
    }
    let attack = clock.span(0.001).max(1);
    let noise_len = clock.span(0.025);
    let mut noise_filter = Biquad::band(s.noise_hz, 0.8, rate);
    let noise_fall = libm::exp(-1.0 / (0.003 * rate));
    let mut noise = gain(s.noise) * 3.0;
    let damper = fall(s.damp, rate);
    let mut held = libm::pow(p.vel, 1.5);
    let stop = (p.end + clock.span(1.6 * s.damp)).min(out.len());
    for (i, y) in out[p.start.min(stop)..stop].iter_mut().enumerate() {
        let mut x = 0.0;
        for (amp, env, k, osc) in &mut partials {
            x += *amp * *env * osc.tick();
            *env *= *k;
        }
        if i < attack {
            x *= rise((i + 1) as f64 / attack as f64);
        }
        if i < noise_len {
            x += noise_filter.tick(rng.bipolar()) * noise;
            noise *= noise_fall;
        }
        if p.start + i >= p.end {
            held *= damper;
        }
        *y += held * x;
    }
}
