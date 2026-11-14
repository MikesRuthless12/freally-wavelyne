//! # `wavelyne-amp`
//!
//! ⛔ **Imported from Freally Handscore's `amp/` in Phase M1 (TASK-316)**, as it stood at
//! `v0.15.0` (`7949472`): renamed, its lints brought to this workspace's, and otherwise what it
//! was. Wired to nothing yet. ⚠ The *owner instructions* and *TASK* numbers below are
//! **Handscore's** roadmap's, not this one's: here TASK-374 is the guitars, and the amp they
//! play through is TASK-379.
//!
//! ⚠ **TASK-379 added three things and changed no sound:** [`Amp::process_f64`], because
//! Wavelyne's render graph carries `f64` (its output rounded is [`Amp::process`]'s, bit for
//! bit); [`LATENCY`], the oversampler's round trip, so a host can declare it; and
//! [`cabinet_db_at`], the built-in 4×12's curve read from the filters that run. Every number
//! the imported tests print is what it was. ⚠ **TASK-387 added [`response_db_at`]**, the whole
//! amp's curve read the same way, and changed no sound: [`Amp::new`] builds its filters from the
//! very functions that curve reads.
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
mod head;
mod network;
mod oversample;
mod pedals;
mod power;
mod triode;

pub use head::{
    head_model_cabinet, head_model_is_bass, head_model_name, head_model_stages,
    head_response_db_at, Head, HeadControls, HEAD_MODELS,
};
pub use pedals::{
    Boost, DrivePedal, FuzzPedal, GraphicEq, Octave, Wah, WahMode, DRIVE_TYPES, EQ_BANDS,
    FUZZ_TYPES,
};
pub use power::{PowerControls, Rectifier};

use dsp::{cascade, Biquad, OnePole, Shaper, TINY};
use oversample::{Oversampler, DELAY_AT_TOP, FACTOR};

/// How many times the host's rate the preamp and power amp run at.
pub const OVERSAMPLING: usize = FACTOR;

/// ⛔ **The amp's latency, in samples at the host's rate** (TASK-379): the
/// oversampler's round trip, linear-phase half-band filters up and back down —
/// the same at every rate and for both voicings. Exactly 42.25 samples
/// (`DELAY_AT_TOP` over [`OVERSAMPLING`]), declared as the 42 an impulse peaks
/// at: 0.9 ms at 48 kHz.
///
/// ⚠ **Phase is not latency.** Each clip's antiderivative mean (half an
/// oversampled sample), the Miller and coupling poles and the cabinet's filters
/// all move an impulse's peak a little later without delaying anything, and are
/// not declared — as `Wavelyne Amp Head`'s transformer roll-off is not.
pub const LATENCY: u32 = ((DELAY_AT_TOP + FACTOR / 2) / FACTOR) as u32;

/// ⛔ **What the built-in 4×12 does to `hz`**, in decibels, at `sample_rate`
/// (TASK-379): the same seven filters [`Amp`] runs ([`cabinet`]), read as a
/// curve rather than heard, so the cabinet can be compared with another one.
///
/// ⚠ **The cabinet alone.** The preamp's filters, the tone stack and the gain
/// staging are in the amp's sound and not in this curve.
#[must_use]
pub fn cabinet_db_at(sample_rate: f32, hz: f64) -> f64 {
    let rate = f64::from(sample_rate);
    cabinet(rate)
        .iter()
        .map(|filter| filter.magnitude_db(rate, hz))
        .sum()
}

/// ⛔⛔ **WHAT THE WHOLE AMP `voice` DOES TO `hz`**, in decibels, at
/// `sample_rate` — Wavelyne's TASK-387 (its review's R2-4): every filter the
/// amp runs, read as a curve rather than heard, from the same designs
/// [`Amp::new`] builds them from.
///
/// ▶ **The Wavelyne Guitar Amp's card needed a picture that is the amp.** It drew a
/// transfer curve, measured with a 50 Hz sine — under the 90/150 Hz high-pass
/// that tightens the lows before the drive and the cabinet's 80 Hz one — so
/// the card was a flat line a twentieth of the height of what went in. ⚠ An
/// amp's tone IS its filters: the tightening high-pass and the treble
/// pre-emphasis, each stage's Miller low-pass and coupling high-pass, the
/// clips' antiderivative means, the tone stack, and the cabinet.
///
/// ⚠ **The SHAPE, not the level.** The stages' gains, their clips' slopes, the
/// power amp's drive and the output trim move the whole curve up and down —
/// and, driven, compress it — without bending it; a level here would be the
/// clip modelled a second time in a place nothing holds to the first. The
/// curve is the amp at a whisper, where it is these filters and nothing else
/// (`the_amps_curve_is_the_amp_heard_at_a_whisper`).
#[must_use]
pub fn response_db_at(voice: Voice, sample_rate: f32, hz: f64) -> f64 {
    let rate = f64::from(sample_rate);
    #[allow(clippy::cast_precision_loss)]
    let over = rate * FACTOR as f64;
    let design = design(voice);
    let biquads = |filters: &[Biquad], at: f64| -> f64 {
        filters
            .iter()
            .map(|filter| filter.magnitude_db(at, hz))
            .sum()
    };
    let mut total = biquads(&pre(rate, design), rate)
        + biquads(&tone(over, design), over)
        + biquads(&cabinet(rate), rate);
    for stage in design.stages {
        total += OnePole::new(over, stage.miller_hz).lowpass_db(over, hz)
            + OnePole::new(over, stage.coupling_hz).highpass_db(over, hz)
            + dsp::mean_db(over, hz);
    }
    // ⚠ The power amp's clip: its antiderivative mean too.
    total + dsp::mean_db(over, hz)
}

/// ⛔⛔ **[`response_db_at`] with a host's knobs turned** (TASK-648): the tone stack moved
/// by `knobs` and the built-in 4×12 in or out. At [`AmpTone::default`] with the cabinet in it
/// is [`response_db_at`], to the bit.
#[must_use]
pub fn tuned_response_db_at(
    voice: Voice,
    knobs: &AmpTone,
    cabinet_on: bool,
    sample_rate: f32,
    hz: f64,
) -> f64 {
    let rate = f64::from(sample_rate);
    #[allow(clippy::cast_precision_loss)]
    let over = rate * FACTOR as f64;
    let design = shifted(design(voice), knobs);
    let biquads = |filters: &[Biquad], at: f64| -> f64 {
        filters
            .iter()
            .map(|filter| filter.magnitude_db(at, hz))
            .sum()
    };
    let mut total = biquads(&pre(rate, &design), rate) + biquads(&tone(over, &design), over);
    if cabinet_on {
        total += biquads(&cabinet(rate), rate);
    }
    for stage in design.stages {
        total += OnePole::new(over, stage.miller_hz).lowpass_db(over, hz)
            + OnePole::new(over, stage.coupling_hz).highpass_db(over, hz)
            + dsp::mean_db(over, hz);
    }
    total + dsp::mean_db(over, hz)
}

/// ⛔ `design` with a host's knobs on its tone stack — an offset of nothing is the voicing's
/// own number, so the default is the design exactly.
fn shifted(design: &Design, knobs: &AmpTone) -> Design {
    Design {
        bass: (design.bass.0, design.bass.1 + knobs.bass_db),
        mid: (design.mid.0, design.mid.1, design.mid.2 + knobs.mid_db),
        treble: (design.treble.0, design.treble.1 + knobs.treble_db),
        presence: (
            design.presence.0,
            design.presence.1,
            design.presence.2 + knobs.presence_db,
        ),
        ..*design
    }
}

/// Which design plays `voice`.
const fn design(voice: Voice) -> &'static Design {
    match voice {
        Voice::Crunch => &CRUNCH,
        Voice::HighGain => &HIGH_GAIN,
    }
}

/// ⛔ The tightening high-pass and the treble pre-emphasis at `rate`. ⚠ One
/// design, two readers — [`Amp::new`] and [`response_db_at`].
fn pre(rate: f64, design: &Design) -> [Biquad; 2] {
    [
        Biquad::highpass(rate, design.tight_hz, 0.6),
        Biquad::high_shelf(rate, design.bleed.0, design.bleed.1),
    ]
}

/// ⛔ The tone stack at the oversampled rate `over` — bass, mid, treble and
/// presence. ⚠ One design, two readers, as [`pre`].
fn tone(over: f64, design: &Design) -> [Biquad; 4] {
    [
        Biquad::low_shelf(over, design.bass.0, design.bass.1),
        Biquad::peak(over, design.mid.0, design.mid.1, design.mid.2),
        Biquad::high_shelf(over, design.treble.0, design.treble.1),
        Biquad::peak(
            over,
            design.presence.0,
            design.presence.1,
            design.presence.2,
        ),
    ]
}

/// A sample the amp takes in and gives back: a host's `f32`, or `f64` for a
/// host that carries it (TASK-379: Wavelyne's render graph). The amp is `f64`
/// inside either way.
trait Sample: Copy {
    fn widen(self) -> f64;
    fn narrow(value: f64) -> Self;
}

impl Sample for f32 {
    #[inline]
    fn widen(self) -> f64 {
        f64::from(self)
    }

    #[inline]
    fn narrow(value: f64) -> Self {
        value as f32
    }
}

impl Sample for f64 {
    #[inline]
    fn widen(self) -> f64 {
        self
    }

    #[inline]
    fn narrow(value: f64) -> Self {
        value
    }
}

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
#[derive(Clone, Copy)]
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

/// The closed-back 4×12 at `rate`, the same for both voices: the cone's
/// high-pass and resonance, the box's dip, two presence peaks and the
/// fourth-order low-pass. ⛔ One design with two readers — [`Amp::new`] and
/// [`cabinet_db_at`] — so the curve said is the curve heard.
fn cabinet(rate: f64) -> [Biquad; 7] {
    [
        Biquad::highpass(rate, 80.0, 0.8),
        Biquad::peak(rate, 110.0, 1.4, 4.0),
        Biquad::peak(rate, 400.0, 1.2, -5.0),
        Biquad::peak(rate, 2200.0, 1.5, 3.0),
        Biquad::peak(rate, 3600.0, 2.0, 4.0),
        // Fourth-order Butterworth: two sections, Q 0.541 and 1.307.
        Biquad::lowpass(rate, 5500.0, 0.541_196_100_146_197),
        Biquad::lowpass(rate, 5500.0, 1.306_562_964_876_376_5),
    ]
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

/// ⛔⛔ **The knobs a host may turn on Handscore's amp** (TASK-648): offsets from the
/// voicing's own design, every one of them nothing at its default — so an amp at
/// [`AmpTone::default`] is the amp as Handscore shipped it, bit for bit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AmpTone {
    /// More or less drive into the first tube stage, dB.
    pub gain_db: f64,
    /// The tone stack's low shelf, dB more or less than the voicing's.
    pub bass_db: f64,
    /// Its mid band, dB.
    pub mid_db: f64,
    /// Its high shelf, dB.
    pub treble_db: f64,
    /// Its presence peak, dB.
    pub presence_db: f64,
    /// The power amp's drive, as a share of the voicing's.
    pub power_drive: f64,
    /// How far its headroom sags, as a share of the voicing's.
    pub sag: f64,
}

impl Default for AmpTone {
    fn default() -> Self {
        Self {
            gain_db: 0.0,
            bass_db: 0.0,
            mid_db: 0.0,
            treble_db: 0.0,
            presence_db: 0.0,
            power_drive: 1.0,
            sag: 1.0,
        }
    }
}

/// The guitar amp. One per instrument: it takes the instrument's summed
/// output, not each voice's.
pub struct Amp {
    /// The voicing it is.
    voice: Voice,
    /// The host's rate.
    rate: f64,
    /// The knobs, as last set.
    knobs: AmpTone,
    /// The drive into the first stage (1.0: the voicing's own).
    pre_gain: f64,
    /// ⛔ Whether the built-in 4×12 is heard (a host with a cabinet of its own turns it off).
    cab_on: bool,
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
        let design = design(voice);
        Self {
            voice,
            rate,
            knobs: AmpTone::default(),
            pre_gain: 1.0,
            cab_on: true,
            chunk,
            since_flush: 0,
            mono: vec![0.0; chunk],
            pre: pre(rate, design),
            over: Oversampler::new(chunk),
            tubes: design.stages.iter().map(|s| Tube::new(over, s)).collect(),
            tone: tone(over, design),
            power: Power::new(over, design),
            cab: cabinet(rate),
            trim: db(design.trim_db),
        }
    }

    /// ⛔ **Turn the host's knobs** (TASK-648). Never allocates; at [`AmpTone::default`] the
    /// amp is its voicing exactly — the tone stack's coefficients are the voicing's own (an
    /// offset of nothing adds nothing) and no gain is multiplied in.
    pub fn set_tone(&mut self, knobs: &AmpTone) {
        if *knobs == self.knobs {
            return;
        }
        self.knobs = *knobs;
        let design = design(self.voice);
        #[allow(clippy::cast_precision_loss)]
        let over = self.rate * FACTOR as f64;
        let fresh = tone(over, &shifted(design, knobs));
        for (filter, new) in self.tone.iter_mut().zip(fresh) {
            *filter = new.with_state(filter);
        }
        self.pre_gain = db(knobs.gain_db);
        self.power.drive = design.power_drive * knobs.power_drive;
        self.power.sag = design.sag * knobs.sag;
    }

    /// ⛔ Whether its built-in 4×12 is heard (TASK-648): a host that puts its own cabinet
    /// after the amp turns it off. On by default.
    pub fn set_cabinet(&mut self, on: bool) {
        self.cab_on = on;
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
        self.process_with(left, right, &mut |_| {});
    }

    /// ⛔ **The same, for a host whose samples are `f64`** (TASK-379:
    /// Wavelyne's render graph). The amp is `f64` inside, so this is the same
    /// amp without the rounding at either end: its output, rounded to `f32`,
    /// is [`Self::process`]'s bit for bit. Any length; never allocates.
    pub fn process_f64(&mut self, left: &mut [f64], right: &mut [f64]) {
        self.process_with(left, right, &mut |_| {});
    }

    /// ⛔ **The same, with `pre` run at the oversampled rate before the tube stages**
    /// (TASK-648): where a host puts its pedals, so their bends are anti-aliased by this
    /// oversampler and cost no latency of their own. ⚠ After the voicing's tightening
    /// high-pass and treble pre-emphasis, which run at the host's rate. With a `pre` that
    /// does nothing this is [`Self::process_f64`] bit for bit.
    pub fn process_f64_with(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        pre: &mut dyn FnMut(&mut [f64]),
    ) {
        self.process_with(left, right, pre);
    }

    /// Every public path: in chunks, flushing every [`FLUSH_EVERY`] samples.
    fn process_with<S: Sample>(
        &mut self,
        left: &mut [S],
        right: &mut [S],
        pre: &mut dyn FnMut(&mut [f64]),
    ) {
        debug_assert_eq!(left.len(), right.len());
        let n = left.len().min(right.len());
        let mut start = 0;
        while start < n {
            let room = self.chunk.min(FLUSH_EVERY - self.since_flush);
            let end = (start + room).min(n);
            self.run(&mut left[start..end], &mut right[start..end], pre);
            self.since_flush += end - start;
            if self.since_flush == FLUSH_EVERY {
                self.flush();
                self.since_flush = 0;
            }
            start = end;
        }
    }

    /// One chunk (at most `self.chunk` samples).
    fn run<S: Sample>(
        &mut self,
        left: &mut [S],
        right: &mut [S],
        pre: &mut dyn FnMut(&mut [f64]),
    ) {
        let n = left.len();
        let mono = &mut self.mono[..n];
        for ((m, l), r) in mono.iter_mut().zip(left.iter()).zip(right.iter()) {
            *m = 0.5 * (l.widen() + r.widen());
        }
        cascade(&mut self.pre, mono);

        let top = self.over.up(mono);
        pre(top);
        // ⚠ Only a host that turned Gain multiplies anything: the voicing's own staging is
        // left untouched, bit for bit.
        if self.pre_gain != 1.0 {
            for v in top.iter_mut() {
                *v *= self.pre_gain;
            }
        }
        for tube in &mut self.tubes {
            tube.run(top);
        }
        cascade(&mut self.tone, top);
        self.power.run(top);
        self.over.down(&mut self.mono[..n]);

        let mono = &mut self.mono[..n];
        if self.cab_on {
            cascade(&mut self.cab, mono);
        }
        for ((m, l), r) in mono.iter().zip(left.iter_mut()).zip(right.iter_mut()) {
            let y = S::narrow(ceiling(m * self.trim));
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// The level `hz` comes out of the cabinet at, dB, heard rather than said:
    /// 1.5 s of a unit sine through [`cabinet`], the last half-second
    /// correlated against the probe. Every probe is an even number of hertz,
    /// so half a second is a whole number of its cycles and the fit is exact.
    fn heard_db(rate: f64, hz: f64) -> f64 {
        let mut cab = cabinet(rate);
        let n = (rate * 1.5) as usize;
        let mut buf: Vec<f64> = (0..n).map(|i| (TAU * hz * i as f64 / rate).sin()).collect();
        cascade(&mut cab, &mut buf);
        let start = n - (rate * 0.5) as usize;
        let (mut sin, mut cos) = (0.0, 0.0);
        for (i, y) in buf.iter().enumerate().skip(start) {
            let phase = TAU * hz * i as f64 / rate;
            sin += y * phase.sin();
            cos += y * phase.cos();
        }
        let len = (n - start) as f64;
        20.0 * (2.0 * sin / len).hypot(2.0 * cos / len).log10()
    }

    /// The level `hz` comes out of the whole amp `voice` at, dB, heard: 1.5 s
    /// of a sine `level` high through a fresh [`Amp`], the last half-second
    /// correlated against the probe (as [`heard_db`]).
    fn amp_heard_db(voice: Voice, rate: f32, hz: f64, level: f64) -> f64 {
        let rate_f64 = f64::from(rate);
        let mut amp = Amp::new(voice, rate, 512);
        let n = (rate_f64 * 1.5) as usize;
        let input: Vec<f64> = (0..n)
            .map(|i| level * (TAU * hz * i as f64 / rate_f64).sin())
            .collect();
        let mut left = input.clone();
        let mut right = input;
        for (l, r) in left.chunks_mut(441).zip(right.chunks_mut(441)) {
            amp.process_f64(l, r);
        }
        let start = n - (rate_f64 * 0.5) as usize;
        let (mut sin, mut cos) = (0.0, 0.0);
        for (i, y) in left.iter().enumerate().skip(start) {
            let phase = TAU * hz * i as f64 / rate_f64;
            sin += y * phase.sin();
            cos += y * phase.cos();
        }
        let len = (n - start) as f64;
        20.0 * ((2.0 * sin / len).hypot(2.0 * cos / len) / level).log10()
    }

    /// ⛔⛔ **The curve [`response_db_at`] says is the shape the whole amp
    /// gives a whisper** — Wavelyne's TASK-387: both voicings, at the three
    /// rates the host runs, to a tenth of a decibel once each side's own mean
    /// is taken away (the level is the gain staging, which the curve leaves
    /// out). ⚠ At −120 dBFS, where three stages of High Gain are still
    /// straight lines.
    #[test]
    fn the_amps_curve_is_the_amp_heard_at_a_whisper() {
        let probes = [80.0, 150.0, 400.0, 1000.0, 2500.0, 4000.0, 8000.0];
        let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len() as f64;
        for voice in [Voice::Crunch, Voice::HighGain] {
            for rate in [44_100.0_f32, 48_000.0, 96_000.0] {
                let said: Vec<f64> = probes
                    .iter()
                    .map(|hz| response_db_at(voice, rate, *hz))
                    .collect();
                let heard: Vec<f64> = probes
                    .iter()
                    .map(|hz| amp_heard_db(voice, rate, *hz, 1e-6))
                    .collect();
                let (said_mean, heard_mean) = (mean(&said), mean(&heard));
                for (index, hz) in probes.iter().enumerate() {
                    let (a, b) = (said[index] - said_mean, heard[index] - heard_mean);
                    assert!(
                        (a - b).abs() < 0.1,
                        "{voice:?} at {rate} Hz, {hz} Hz: said {a:.3} dB, heard {b:.3} dB"
                    );
                }
                // ⚠ And it is a curve: the amp's lows and its top are both
                // well under its middle.
                assert!(
                    said[0] < said[3] - 6.0 && said[6] < said[3] - 6.0,
                    "{said:?}"
                );
            }
        }
    }

    /// ⛔ The curve [`cabinet_db_at`] says is the one the cabinet does, to a
    /// twentieth of a decibel, at the three rates the host runs.
    #[test]
    fn the_cabinet_curve_is_the_cabinet_heard() {
        for rate in [44_100.0_f32, 48_000.0, 96_000.0] {
            for hz in [
                60.0, 110.0, 400.0, 1000.0, 2200.0, 3600.0, 5500.0, 8000.0, 12_000.0,
            ] {
                let said = cabinet_db_at(rate, hz);
                let heard = heard_db(f64::from(rate), hz);
                assert!(
                    (said - heard).abs() < 0.05,
                    "at {rate} Hz, {hz} Hz: said {said:.3} dB, heard {heard:.3} dB"
                );
            }
        }
    }
}
