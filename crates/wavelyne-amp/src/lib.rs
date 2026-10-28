//! # `wavelyne-amp`
//!
//! ⛔ **Imported from Freally Handscore's `amp/` in Phase M1 (TASK-316)**, as it stood at
//! `v0.15.0` (`7949472`): renamed, its lints brought to this workspace's, and otherwise what it
//! was. Wired to nothing yet. ⚠ The *owner instructions* and *TASK* numbers below are
//! **Handscore's** roadmap's, not this one's: here TASK-374 is the guitars, and the amp they
//! play through is TASK-379.
//!
//! Handscore's own guitar amp (owner instructions 46, 126 and 127; roadmap
//! TASK-374): the sound of the two screaming guitars. MIDI Master has only a
//! designed synth fuzz, so — by instruction 46, Handscore's own voice where
//! MIDI Master has no real one — its physically modelled electric-guitar
//! string, clean and untouched, goes through this amp:
//!
//! - **Overdriven Guitar** — [`Voice::Crunch`]: classic hard-rock crunch. Two
//!   preamp stages, mid-forward, the power amp working and sagging; it cleans
//!   up as a note dies away.
//! - **Distortion Guitar** — [`Voice::HighGain`]: high-gain metal. Three
//!   preamp stages after a tight high-pass, a slightly scooped middle, the
//!   lows put back after the drive; a note sustains in saturation.
//!
//! **The chain**, a real guitar amp's, by rule — no impulse response, no
//! sample, no AI model:
//!
//! 1. the mono sum, a high-pass that tightens the lows before the drive and a
//!    treble pre-emphasis (the input gain is the first stage's);
//! 2. up to [`OVERSAMPLING`] times the host's rate (polyphase half-band FIR
//!    stages);
//! 3. the preamp: two or three cascaded tube-style stages, each a Miller
//!    low-pass, an asymmetric soft clip (a biased `u / √(1 + u²)`, for the even
//!    harmonics, anti-aliased by its antiderivative), a polarity flip and a
//!    coupling high-pass, so DC never builds up;
//! 4. the tone stack: a low shelf, a mid band, a high shelf and presence;
//! 5. the power amp: a symmetric soft clip whose headroom sags under load;
//! 6. back down to the host's rate;
//! 7. a closed-back 4×12 speaker cabinet modelled by filters: the cone's
//!    high-pass and resonance, the box's dip, the presence peaks, a steep
//!    low-pass taking the fizz away;
//! 8. the output: level-matched (a decaying 110 Hz pluck at −12 dBFS peak
//!    comes out at about its own RMS) under a soft ceiling just below 0 dBFS.
//!
//! ⛔ **Safe on the audio thread.** [`Amp::new`] allocates every buffer;
//! [`Amp::process`] never allocates, never locks and takes any block length
//! (longer blocks in chunks). The process path is plain arithmetic and square
//! roots (no `sin`, `exp` or `tanh` there), the same input gives the same bits
//! every time, and no state ever decays into the subnormal numbers.
//!
//! ⛔ **No dependencies and no Handscore type** (instruction 127): if the
//! owner likes the sound, this crate is carved into MIDI Master's shared
//! `synth` as it stands.
//!
//! **Where it sits:** after the instrument (all its voices summed), before any
//! reverb or delay — an amp distorts a dry guitar, never its room — and
//! before the strip's own effects and compressor.
//!
//! **Latency:** the oversampler's linear-phase filters delay the sound by
//! about 42 samples at the host's rate (0.9 ms at 48 kHz) — a guitar's own
//! sound starting a little late, which an instrument need not report.

#![forbid(unsafe_code)]

mod dsp;
mod oversample;

use dsp::{cascade, Biquad, OnePole, Shaper, TINY};
use oversample::{Oversampler, FACTOR};

/// How many times the host's rate the preamp and power amp run at.
pub const OVERSAMPLING: usize = FACTOR;

/// The states are flushed (under 1e-20 is zero) every 256 samples at the
/// host's rate, counted from the last reset — whatever the blocks, so any
/// block lengths give the same bits. In 256 samples even the fastest state
/// falls by less than 450 nepers: never from 1e-20 down to the subnormal
/// numbers (under 1e-308). It is also the longest stretch processed in one go.
const FLUSH_EVERY: usize = 256;

/// Which amp: the two screaming guitars' two settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Voice {
    /// The Overdriven Guitar's: classic hard-rock crunch.
    Crunch,
    /// The Distortion Guitar's: high-gain metal.
    HighGain,
}

/// One preamp stage's design.
struct StageDesign {
    /// The Miller capacitance's low-pass at the stage's input, Hz.
    miller_hz: f64,
    /// The stage's gain into its clip.
    gain: f64,
    /// The clip's bias: how far off centre the tube idles (the asymmetry, so
    /// the even harmonics).
    bias: f64,
    /// The coupling capacitor's high-pass after the stage, Hz.
    coupling_hz: f64,
}

/// One setting of the amp, everything but the cabinet (the same 4×12 for both).
struct Design {
    /// The pre-drive high-pass (second order), Hz.
    tight_hz: f64,
    /// The treble pre-emphasis before the drive: a high shelf, Hz and dB.
    bleed: (f64, f64),
    stages: &'static [StageDesign],
    /// The tone stack: the low shelf (Hz, dB), the mid band (Hz, Q, dB), the
    /// high shelf (Hz, dB) and presence (Hz, Q, dB).
    bass: (f64, f64),
    mid: (f64, f64, f64),
    treble: (f64, f64),
    presence: (f64, f64, f64),
    /// The power amp's drive into its clip, and how far its headroom sags at
    /// full load (0 none).
    power_drive: f64,
    sag: f64,
    /// The output trim that level-matches the reference pluck, dB.
    trim_db: f64,
}

const CRUNCH: Design = Design {
    tight_hz: 90.0,
    bleed: (1500.0, 2.0),
    stages: &[
        StageDesign {
            miller_hz: 11_000.0,
            gain: 8.0,
            bias: 0.25,
            coupling_hz: 25.0,
        },
        StageDesign {
            miller_hz: 7000.0,
            gain: 4.0,
            bias: 0.15,
            coupling_hz: 30.0,
        },
    ],
    bass: (100.0, 1.0),
    mid: (800.0, 0.9, 4.0),
    treble: (3000.0, 1.0),
    presence: (4500.0, 0.8, 2.0),
    power_drive: 1.5,
    sag: 0.35,
    trim_db: -22.3,
};

const HIGH_GAIN: Design = Design {
    tight_hz: 150.0,
    bleed: (1200.0, 3.0),
    stages: &[
        StageDesign {
            miller_hz: 10_000.0,
            gain: 22.0,
            bias: 0.3,
            coupling_hz: 40.0,
        },
        StageDesign {
            miller_hz: 6000.0,
            gain: 12.0,
            bias: 0.6,
            coupling_hz: 50.0,
        },
        StageDesign {
            miller_hz: 4500.0,
            gain: 6.0,
            bias: 0.2,
            coupling_hz: 30.0,
        },
    ],
    bass: (100.0, 3.0),
    mid: (500.0, 0.7, -3.0),
    treble: (3000.0, 1.0),
    presence: (5000.0, 0.8, 3.0),
    power_drive: 1.2,
    sag: 0.25,
    trim_db: -26.0,
};

/// The power amp's sag: how fast the load is felt, and let go, in seconds.
const SAG_ATTACK: f64 = 0.010;
const SAG_RELEASE: f64 = 0.150;

/// The output's soft ceiling: straight up to the knee, then bending towards
/// the ceiling (−0.18 dBFS), never past it.
const KNEE: f64 = 0.7;
const CEILING: f64 = 0.98;

fn db(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// One tube stage of the preamp.
struct Tube {
    miller: OnePole,
    gain: f64,
    bias: f64,
    /// The clip's output at rest (`s(bias)`, computed the same way), taken away
    /// so silence stays exactly silent.
    rest: f64,
    shaper: Shaper,
    coupling: OnePole,
}

impl Tube {
    fn new(rate: f64, design: &StageDesign) -> Self {
        let mut tube = Self {
            miller: OnePole::new(rate, design.miller_hz),
            gain: design.gain,
            bias: design.bias,
            rest: 0.0,
            shaper: Shaper::default(),
            coupling: OnePole::new(rate, design.coupling_hz),
        };
        tube.reset();
        tube.rest = Shaper::at(tube.bias).tick(tube.bias);
        tube
    }

    fn reset(&mut self) {
        self.miller.reset();
        self.coupling.reset();
        self.shaper = Shaper::at(self.bias);
    }

    fn run(&mut self, buf: &mut [f64]) {
        for v in buf {
            let x = self.miller.lowpass(*v);
            let y = self.shaper.tick(self.gain * x + self.bias) - self.rest;
            // A common-cathode stage turns the wave over.
            *v = -self.coupling.highpass(y);
        }
    }

    fn flush(&mut self) {
        self.miller.flush();
        self.coupling.flush();
    }
}

/// The power amp: a symmetric clip whose headroom falls as the load (the
/// output's level, followed slowly) rises — the supply sagging.
struct Power {
    drive: f64,
    sag: f64,
    attack: f64,
    release: f64,
    load: f64,
    shaper: Shaper,
}

impl Power {
    fn new(rate: f64, design: &Design) -> Self {
        Self {
            drive: design.power_drive,
            sag: design.sag,
            attack: 1.0 - (-1.0 / (SAG_ATTACK * rate)).exp(),
            release: 1.0 - (-1.0 / (SAG_RELEASE * rate)).exp(),
            load: 0.0,
            shaper: Shaper::at(0.0),
        }
    }

    fn reset(&mut self) {
        self.load = 0.0;
        self.shaper = Shaper::at(0.0);
    }

    /// `buf` at the oversampled rate. The squeeze is taken once per host
    /// sample (the load moves over milliseconds), so no sample waits for the
    /// one before it to be clipped.
    fn run(&mut self, buf: &mut [f64]) {
        for group in buf.chunks_exact_mut(FACTOR) {
            let squeeze = 1.0 + self.sag * self.load;
            let relief = 1.0 / squeeze;
            for v in group {
                let y = self.shaper.tick(self.drive * *v * squeeze) * relief;
                let level = y.abs();
                let follow = if level > self.load {
                    self.attack
                } else {
                    self.release
                };
                self.load += follow * (level - self.load);
                *v = y;
            }
        }
    }

    fn flush(&mut self) {
        dsp::flush(&mut self.load);
    }
}

/// The soft ceiling, and anything under [`TINY`] as exact zero.
fn ceiling(x: f64) -> f64 {
    let size = x.abs();
    if size < TINY {
        0.0
    } else if size <= KNEE {
        x
    } else {
        let room = CEILING - KNEE;
        let over = (size - KNEE) / room;
        (KNEE + room * over / (1.0 + over * over).sqrt()).copysign(x)
    }
}

/// The guitar amp. One per instrument: it takes the instrument's summed
/// output, not each voice's.
pub struct Amp {
    chunk: usize,
    /// Samples since the last flush.
    since_flush: usize,
    /// The chunk at the host's rate.
    mono: Vec<f64>,
    /// The tightening high-pass and the treble pre-emphasis.
    pre: [Biquad; 2],
    over: Oversampler,
    tubes: Vec<Tube>,
    /// Bass, mid, treble, presence.
    tone: [Biquad; 4],
    power: Power,
    /// The cone's high-pass and resonance, the box's dip, two presence peaks
    /// and the fourth-order low-pass.
    cab: [Biquad; 7],
    trim: f64,
}

impl Amp {
    /// The amp `voice` at `sample_rate`, for blocks of up to `max_block`
    /// samples (longer ones are processed in pieces). Every allocation the amp
    /// makes is made here.
    pub fn new(voice: Voice, sample_rate: f32, max_block: usize) -> Self {
        let rate = f64::from(sample_rate);
        let over = rate * FACTOR as f64;
        let chunk = max_block.clamp(1, FLUSH_EVERY);
        let design = match voice {
            Voice::Crunch => &CRUNCH,
            Voice::HighGain => &HIGH_GAIN,
        };
        Self {
            chunk,
            since_flush: 0,
            mono: vec![0.0; chunk],
            pre: [
                Biquad::highpass(rate, design.tight_hz, 0.6),
                Biquad::high_shelf(rate, design.bleed.0, design.bleed.1),
            ],
            over: Oversampler::new(chunk),
            tubes: design.stages.iter().map(|s| Tube::new(over, s)).collect(),
            tone: [
                Biquad::low_shelf(over, design.bass.0, design.bass.1),
                Biquad::peak(over, design.mid.0, design.mid.1, design.mid.2),
                Biquad::high_shelf(over, design.treble.0, design.treble.1),
                Biquad::peak(
                    over,
                    design.presence.0,
                    design.presence.1,
                    design.presence.2,
                ),
            ],
            power: Power::new(over, design),
            cab: [
                Biquad::highpass(rate, 80.0, 0.8),
                Biquad::peak(rate, 110.0, 1.4, 4.0),
                Biquad::peak(rate, 400.0, 1.2, -5.0),
                Biquad::peak(rate, 2200.0, 1.5, 3.0),
                Biquad::peak(rate, 3600.0, 2.0, 4.0),
                // Fourth-order Butterworth: two sections, Q 0.541 and 1.307.
                Biquad::lowpass(rate, 5500.0, 0.541_196_100_146_197),
                Biquad::lowpass(rate, 5500.0, 1.306_562_964_876_376_5),
            ],
            trim: db(design.trim_db),
        }
    }

    /// Back to silence, as new: every filter, history and envelope cleared.
    /// Never allocates.
    pub fn reset(&mut self) {
        self.over.reset();
        for tube in &mut self.tubes {
            tube.reset();
        }
        for filter in self
            .pre
            .iter_mut()
            .chain(&mut self.tone)
            .chain(&mut self.cab)
        {
            filter.reset();
        }
        self.power.reset();
        self.since_flush = 0;
    }

    /// In place: the stereo input's mono sum through the amp, its output on
    /// both sides. Any length (the two sides' shorter one); never allocates.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        debug_assert_eq!(left.len(), right.len());
        let n = left.len().min(right.len());
        let mut start = 0;
        while start < n {
            let room = self.chunk.min(FLUSH_EVERY - self.since_flush);
            let end = (start + room).min(n);
            self.run(&mut left[start..end], &mut right[start..end]);
            self.since_flush += end - start;
            if self.since_flush == FLUSH_EVERY {
                self.flush();
                self.since_flush = 0;
            }
            start = end;
        }
    }

    /// One chunk (at most `self.chunk` samples).
    fn run(&mut self, left: &mut [f32], right: &mut [f32]) {
        let n = left.len();
        let mono = &mut self.mono[..n];
        for ((m, l), r) in mono.iter_mut().zip(left.iter()).zip(right.iter()) {
            *m = 0.5 * (f64::from(*l) + f64::from(*r));
        }
        cascade(&mut self.pre, mono);

        let top = self.over.up(mono);
        for tube in &mut self.tubes {
            tube.run(top);
        }
        cascade(&mut self.tone, top);
        self.power.run(top);
        self.over.down(&mut self.mono[..n]);

        let mono = &mut self.mono[..n];
        cascade(&mut self.cab, mono);
        for ((m, l), r) in mono.iter().zip(left.iter_mut()).zip(right.iter_mut()) {
            let y = ceiling(m * self.trim) as f32;
            *l = y;
            *r = y;
        }
    }

    /// Every recursive state under [`TINY`] to exact zero.
    fn flush(&mut self) {
        for tube in &mut self.tubes {
            tube.flush();
        }
        for filter in self
            .pre
            .iter_mut()
            .chain(&mut self.tone)
            .chain(&mut self.cab)
        {
            filter.flush();
        }
        self.power.flush();
    }
}
