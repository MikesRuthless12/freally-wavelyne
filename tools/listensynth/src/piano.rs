//! The piano (the `piano-melody` fixture and [`crate::piano`]): each key an
//! additive tone, as a struck piano string sounds.
//!
//! - **Stretched partials:** partial `n` at `n · f0 · √(1 + B·n²) / √(1 + B)`
//!   — a stiff string's inharmonicity `B`, rising up the keyboard — so the
//!   first partial is the note itself, exactly, and the upper ones run sharp.
//! - **Unisons:** one string in the bass, two in the tenor and three above,
//!   a hair apart (±0.5 to ±0.7 cents around the note): they beat, as a
//!   real piano's do, and their mean is the note.
//! - **Where the hammer strikes:** at 1/7.3 of the string, so the partials
//!   near a multiple of 7.3 are weak; a harder blow is louder and brighter.
//! - **Two-stage decay:** each partial dies fast at first (the prompt sound)
//!   and then slowly (the aftersound, 15 % of it), the higher partials and
//!   the higher keys sooner.
//! - **The hammer's knock:** a short burst of band-passed noise at the
//!   strike, louder for a harder blow.
//! - **The damper:** at the key's release the note falls 60 dB in 0.3 s.
//!
//! A key's sound begins on its `start` sample with a 1.5 ms rise (the
//! hammer's contact): that sample is the note's truth.

use core::f64::consts::{PI, TAU};

use crate::dsp::{fall, midi_hz, rise, Biquad, Clock, Phasor};
use crate::rng::Rng;

/// The aftersound's share of each partial.
const AFTERSOUND: f64 = 0.15;
/// Where the hammer strikes, a fraction of the string's length.
const HAMMER_AT: f64 = 1.0 / 7.3;
/// The damper: seconds to fall 60 dB after the key's release.
const DAMPER: f64 = 0.3;
/// How long a released key is rendered on (the damper has taken it under
/// −90 dB by then).
const RING: f64 = 0.45;
/// The highest partial, Hz (and never over 0.45 × the rate).
const TOP: f64 = 14_000.0;
const MAX_PARTIALS: usize = 32;

/// One key: struck on `start`, released on `end` (samples), its MIDI note and
/// velocity (1 to 127).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Key {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) midi: u8,
    pub(crate) vel: u8,
}

struct Partial {
    amp: f64,
    prompt: f64,
    prompt_fall: f64,
    after: f64,
    after_fall: f64,
    strings: Vec<Phasor>,
}

/// `key` added into `out` at `rate`, its chance (the strings' phases, the
/// hammer's noise) from `rng`.
pub(crate) fn play(out: &mut [f64], key: Key, rate: f64, rng: &mut Rng) {
    let clock = Clock::new(rate);
    let m = f64::from(key.midi);
    let f0 = midi_hz(m);
    let v = f64::from(key.vel.clamp(1, 127)) / 127.0;
    let loud = libm::pow(v, 1.8);
    let b = 2.0e-4 * libm::exp2((m - 48.0) / 18.0);
    let stretch = 1.0 / libm::sqrt(1.0 + b);
    let unisons: &[f64] = match key.midi {
        0..=40 => &[0.0],
        41..=52 => &[-0.5, 0.5],
        _ => &[-0.7, 0.0, 0.7],
    };
    // Brighter when struck harder; every decay shorter up the keyboard.
    let rolloff = 0.30 - 0.18 * v;
    let shorter = libm::exp2(-(m - 60.0) / 18.0);
    let mut partials = Vec::new();
    for n in 1..=MAX_PARTIALS {
        let nf = n as f64;
        let f = nf * f0 * libm::sqrt(1.0 + b * nf * nf) * stretch;
        if f > TOP.min(0.45 * rate) {
            break;
        }
        let tilt = 1.0 + 0.12 * (nf - 1.0);
        partials.push(Partial {
            amp: libm::fabs(libm::sin(PI * nf * HAMMER_AT)) * libm::exp(-rolloff * (nf - 1.0))
                / libm::pow(nf, 0.6)
                / unisons.len() as f64,
            prompt: 1.0 - AFTERSOUND,
            prompt_fall: libm::exp(-1.0 / (0.5 * shorter / tilt * rate)),
            after: AFTERSOUND,
            after_fall: libm::exp(-1.0 / (3.5 * shorter / tilt * rate)),
            strings: unisons
                .iter()
                .map(|c| Phasor::new(f * libm::exp2(c / 1200.0), rng.range(0.0, TAU), rate))
                .collect(),
        });
    }
    let contact = clock.span(0.0015).max(1);
    let knock_len = clock.span(0.06);
    let mut knock_filter = Biquad::band(2_500.0, 0.7, rate);
    let knock_fall = libm::exp(-1.0 / (0.005 * rate));
    let mut knock = 0.18 * (0.4 + v);
    let damper = fall(DAMPER, rate);
    let mut held = 1.0;
    let stop = (key.end + clock.span(RING)).min(out.len());
    for (i, y) in out[key.start.min(stop)..stop].iter_mut().enumerate() {
        let mut s = 0.0;
        for p in &mut partials {
            let o: f64 = p.strings.iter_mut().map(Phasor::tick).sum();
            s += p.amp * (p.prompt + p.after) * o;
            p.prompt *= p.prompt_fall;
            p.after *= p.after_fall;
        }
        if i < contact {
            s *= rise((i + 1) as f64 / contact as f64);
        }
        if i < knock_len {
            s += knock_filter.tick(rng.bipolar()) * knock;
            knock *= knock_fall;
        }
        if key.start + i >= key.end {
            held *= damper;
        }
        *y += loud * held * s;
    }
}
