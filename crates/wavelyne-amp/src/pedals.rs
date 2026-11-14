//! ⛔⛔ **The pedals** (TASK-648): drive, fuzz, boost, wah, octave and a graphic EQ — each a
//! circuit's behaviour described generically, never a maker's or a pedal's name.
//!
//! ▶ They run where a host puts them: inside an amp's oversampler, at eight times the host's
//! rate ([`crate::Head::process_with`], [`crate::Amp::process_f64_with`]), so every bend
//! here is anti-aliased twice over (the oversampling and each clip's antiderivative) and the
//! pedalboard costs no latency of its own. Signals are in volts at the amplifier's input
//! (1.0 is a volt: a hot pickup).
//!
//! - **Drive** — six circuits: an op-amp with diodes in its feedback over a high-passed gain
//!   path (the mid hump: the lows pass clean beneath the clipping); a transparent one
//!   blending clean and clipped; a hard clip of diodes to ground; a two-stage metal circuit
//!   with a tight input and a scooped middle; a valve-style preamp, asymmetric; and a soft
//!   tape-style saturation.
//! - **Fuzz** — four: germanium (soft, asymmetric), silicon (hard, brighter), gated (a
//!   starved bias: a dead zone that sputters as a note dies) and an octave fuzz (a
//!   full-wave rectifier before the clip).
//! - **Boost** — clean, treble (a high-passed booster) and mid.
//! - **Wah** — the inductor wah's resonant band-pass, swept from about 350 Hz to 2.3 kHz by
//!   the pedal, by the playing's own envelope (auto) or by a key.
//! - **Octave** — ⛔ **D8's design-around**: a sub-octave from a **flip-flop divider** —
//!   the low-passed signal's rising zero-crossings, through a Schmitt trigger, toggle a
//!   square at half the frequency, shaped by the input's envelope and smoothed, as the
//!   analogue octave pedals did — and an octave up from a full-wave rectifier. ⛔ Never a
//!   circular buffer read at half speed by switched pointers.
//! - **EQ** — seven bands an octave apart, ±15 dB.
//!
//! ⛔ Silence in is exact silence out for every one of them, and none allocates after
//! `new`.

use std::f64::consts::PI;

use crate::dsp::{flush, Bend, Biquad, Mean, OnePole, Shaper};

/// How many drive circuits [`DrivePedal`] has.
pub const DRIVE_TYPES: usize = 6;
/// How many fuzz circuits [`FuzzPedal`] has.
pub const FUZZ_TYPES: usize = 4;
/// The graphic EQ's bands, Hz.
pub const EQ_BANDS: [f64; 7] = [100.0, 200.0, 400.0, 800.0, 1_600.0, 3_200.0, 6_400.0];

/// Two thresholds: `x` held to `−low ..= high`.
#[derive(Clone, Copy, Debug)]
struct Limits {
    high: f64,
    low: f64,
}

/// ⛔ **A clip with two thresholds**, through the crate's one antiderivative [`Mean`].
#[derive(Clone, Copy, Debug)]
struct Clip {
    limits: Limits,
    mean: Mean,
}

impl Clip {
    fn new(high: f64, low: f64) -> Self {
        Self {
            limits: Limits { high, low },
            mean: Mean::default(),
        }
    }

    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        self.mean.tick(&self.limits, x)
    }

    fn reset(&mut self) {
        self.mean = Mean::default();
    }
}

impl Bend for Limits {
    fn value(&self, x: f64) -> f64 {
        x.clamp(-self.low, self.high)
    }

    fn area(&self, x: f64) -> f64 {
        if x > self.high {
            self.high * x - 0.5 * self.high * self.high
        } else if x < -self.low {
            -self.low * x - 0.5 * self.low * self.low
        } else {
            0.5 * x * x
        }
    }
}

/// ⛔ **A soft clip at `knee` volts**, `knee·s(x/knee)` with `s(u) = u/√(1+u²)`, offset by
/// `bias` (asymmetric) with its resting answer taken off, so silence stays silence.
#[derive(Clone, Copy, Debug)]
struct Soft {
    knee: f64,
    bias: f64,
    rest: f64,
    shaper: Shaper,
}

impl Soft {
    fn new(knee: f64, bias: f64) -> Self {
        let mut soft = Self {
            knee,
            bias,
            rest: 0.0,
            shaper: Shaper::at(bias),
        };
        soft.rest = Shaper::at(bias).tick(bias);
        soft.reset();
        soft
    }

    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        self.knee * (self.shaper.tick(x / self.knee + self.bias) - self.rest)
    }

    fn reset(&mut self) {
        self.shaper = Shaper::at(self.bias);
    }
}

/// Nothing inside `±width`, the rest moved in by it.
#[derive(Clone, Copy, Debug, Default)]
struct Zone {
    width: f64,
}

impl Bend for Zone {
    fn value(&self, x: f64) -> f64 {
        (x.abs() - self.width).max(0.0).copysign(x)
    }

    fn area(&self, x: f64) -> f64 {
        let past = (x.abs() - self.width).max(0.0);
        0.5 * past * past
    }
}

/// ⛔ **A dead zone** — a fuzz starved of bias — through the one [`Mean`].
#[derive(Clone, Copy, Debug, Default)]
struct DeadZone {
    zone: Zone,
    mean: Mean,
}

impl DeadZone {
    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        self.mean.tick(&self.zone, x)
    }

    fn reset(&mut self) {
        self.mean = Mean::default();
    }
}

/// `db` decibels as a gain.
fn gain_of(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// ⛔⛔ **The drive pedal.**
#[derive(Clone, Copy, Debug)]
pub struct DrivePedal {
    rate: f64,
    kind: usize,
    gain: f64,
    level: f64,
    input: OnePole,
    hump: OnePole,
    bandwidth: OnePole,
    first: Soft,
    second: Soft,
    hard: Clip,
    hard_two: Clip,
    scoop: Biquad,
    tone: OnePole,
}

impl DrivePedal {
    /// A drive pedal at the oversampled `rate`, at its middle settings.
    #[must_use]
    pub fn new(rate: f64) -> Self {
        let mut pedal = Self {
            rate,
            kind: 0,
            gain: 1.0,
            level: 1.0,
            input: OnePole::new(rate, 30.0),
            hump: OnePole::new(rate, 720.0),
            bandwidth: OnePole::new(rate, 7_000.0),
            first: Soft::new(0.6, 0.0),
            second: Soft::new(0.6, 0.0),
            hard: Clip::new(0.45, 0.45),
            hard_two: Clip::new(0.5, 0.5),
            scoop: Biquad::peak(rate, 800.0, 0.8, -7.0),
            tone: OnePole::new(rate, 4_000.0),
        };
        pedal.set(0, 0.5, 0.5, 0.0);
        pedal
    }

    /// ⛔ **The circuit and its knobs**: `kind` (0..[`DRIVE_TYPES`]), `drive` and `tone`
    /// (0..1) and `level_db`. Never allocates.
    pub fn set(&mut self, kind: usize, drive: f64, tone: f64, level_db: f64) {
        let kind = kind.min(DRIVE_TYPES - 1);
        if kind != self.kind {
            self.kind = kind;
            self.reset();
        }
        let drive = drive.clamp(0.0, 1.0);
        // ⚠ Each circuit's gain range: the drive pot sweeps it on a log law.
        let (low, high): (f64, f64) = match kind {
            0 => (2.0, 120.0),
            1 => (1.5, 40.0),
            2 => (3.0, 300.0),
            3 => (2.0, 900.0),
            4 => (2.0, 60.0),
            _ => (1.0, 12.0),
        };
        self.gain = low * (high / low).powf(drive);
        // The tone pot: a low-pass from about 800 Hz to 12 kHz.
        let corner = 800.0 * 15f64.powf(tone.clamp(0.0, 1.0));
        self.tone = OnePole::new(self.rate, corner).with_state(&self.tone);
        self.level = gain_of(level_db);
        let input_hz = if kind == 3 { 180.0 } else { 30.0 };
        self.input = OnePole::new(self.rate, input_hz).with_state(&self.input);
    }

    /// Back to rest.
    pub fn reset(&mut self) {
        self.input.reset();
        self.hump.reset();
        self.bandwidth.reset();
        self.first = Soft::new(0.6, if self.kind == 4 { 0.35 } else { 0.0 });
        self.second = Soft::new(0.6, 0.0);
        self.hard.reset();
        self.hard_two.reset();
        self.scoop.reset();
        self.tone.reset();
    }

    /// States under the floor to zero.
    pub fn flush(&mut self) {
        self.input.flush();
        self.hump.flush();
        self.bandwidth.flush();
        self.scoop.flush();
        self.tone.flush();
    }

    /// `buf` through, in place.
    pub fn run(&mut self, buf: &mut [f64]) {
        for v in buf.iter_mut() {
            let x = self.input.highpass(*v);
            let y = match self.kind {
                // The mid hump: the gain path is high-passed and clipped by diodes in the
                // feedback; the clean signal passes beneath it.
                0 => {
                    x + self
                        .first
                        .tick(self.gain * self.bandwidth.lowpass(self.hump.highpass(x)))
                }
                // Transparent: clean and clipped side by side.
                1 => 0.6 * x + self.first.tick(self.gain * self.bandwidth.lowpass(x)),
                // Diodes to ground after the gain.
                2 => self.hard.tick(self.gain * self.bandwidth.lowpass(x)),
                // Two hard stages, a tight input, the middle scooped.
                3 => {
                    let one = self.hard.tick(self.gain.sqrt() * self.bandwidth.lowpass(x));
                    self.scoop.tick(self.hard_two.tick(self.gain.sqrt() * one))
                }
                // A valve-style stage: biased, so asymmetric.
                4 => self.first.tick(self.gain * x),
                // Tape-style: soft and symmetric, band-limited before it.
                _ => self.second.tick(self.gain * self.bandwidth.lowpass(x)),
            };
            *v = self.level * self.tone.lowpass(y);
        }
    }
}

/// ⛔⛔ **The fuzz pedal.**
#[derive(Clone, Copy, Debug)]
pub struct FuzzPedal {
    rate: f64,
    kind: usize,
    gain: f64,
    level: f64,
    input: OnePole,
    gate: DeadZone,
    soft: Soft,
    hard: Clip,
    tone: OnePole,
    dc: OnePole,
}

impl FuzzPedal {
    /// A fuzz at the oversampled `rate`.
    #[must_use]
    pub fn new(rate: f64) -> Self {
        let mut pedal = Self {
            rate,
            kind: 0,
            gain: 1.0,
            level: 1.0,
            input: OnePole::new(rate, 60.0),
            gate: DeadZone::default(),
            soft: Soft::new(0.5, 0.4),
            hard: Clip::new(0.35, 0.5),
            tone: OnePole::new(rate, 5_000.0),
            dc: OnePole::new(rate, 15.0),
        };
        pedal.set(0, 0.7, 0.5, 0.0);
        pedal
    }

    /// `kind` (0..[`FUZZ_TYPES`]), `fuzz` and `tone` (0..1), `level_db`.
    pub fn set(&mut self, kind: usize, fuzz: f64, tone: f64, level_db: f64) {
        let kind = kind.min(FUZZ_TYPES - 1);
        if kind != self.kind {
            self.kind = kind;
            self.reset();
        }
        self.gain = 20.0 * 30f64.powf(fuzz.clamp(0.0, 1.0));
        let bright = if kind == 1 { 2.0 } else { 1.0 };
        let corner = 1_000.0 * 10f64.powf(tone.clamp(0.0, 1.0)) * bright;
        self.tone = OnePole::new(self.rate, corner).with_state(&self.tone);
        self.level = gain_of(level_db);
        self.gate.zone.width = if kind == 2 { 0.04 } else { 0.0 };
    }

    /// Back to rest.
    pub fn reset(&mut self) {
        self.input.reset();
        self.gate.reset();
        self.soft = Soft::new(0.5, 0.4);
        self.hard.reset();
        self.tone.reset();
        self.dc.reset();
    }

    /// States under the floor to zero.
    pub fn flush(&mut self) {
        self.input.flush();
        self.tone.flush();
        self.dc.flush();
    }

    /// `buf` through, in place.
    pub fn run(&mut self, buf: &mut [f64]) {
        for v in buf.iter_mut() {
            let x = self.input.highpass(*v);
            let y = match self.kind {
                0 => self.soft.tick(self.gain * x),
                1 => self.hard.tick(self.gain * x),
                2 => self.soft.tick(self.gain * self.gate.tick(x)),
                // ⚠ The rectifier first: the octave up, then the clip.
                _ => self.hard.tick(self.gain * x.abs()),
            };
            *v = self.level * self.tone.lowpass(self.dc.highpass(y));
        }
    }
}

/// ⛔⛔ **The boost.**
#[derive(Clone, Copy, Debug)]
pub struct Boost {
    kind: usize,
    gain: f64,
    treble: OnePole,
    mid: Biquad,
    soft: Soft,
}

impl Boost {
    /// A boost at the oversampled `rate`.
    #[must_use]
    pub fn new(rate: f64) -> Self {
        Self {
            kind: 0,
            gain: 1.0,
            treble: OnePole::new(rate, 1_500.0),
            mid: Biquad::peak(rate, 800.0, 0.9, 8.0),
            soft: Soft::new(3.0, 0.0),
        }
    }

    /// `kind`: 0 clean, 1 treble, 2 mid; `level_db` up to +20 dB.
    pub fn set(&mut self, kind: usize, level_db: f64) {
        let kind = kind.min(2);
        if kind != self.kind {
            self.kind = kind;
            self.reset();
        }
        self.gain = gain_of(level_db);
    }

    /// Back to rest.
    pub fn reset(&mut self) {
        self.treble.reset();
        self.mid.reset();
        self.soft.reset();
    }

    /// States under the floor to zero.
    pub fn flush(&mut self) {
        self.treble.flush();
        self.mid.flush();
    }

    /// `buf` through, in place.
    pub fn run(&mut self, buf: &mut [f64]) {
        for v in buf.iter_mut() {
            let x = match self.kind {
                0 => *v,
                1 => 0.25 * *v + self.treble.highpass(*v),
                _ => self.mid.tick(*v),
            };
            *v = self.soft.tick(self.gain * x);
        }
    }
}

/// How the wah's pedal is moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WahMode {
    /// By the pedal (a control, automatable).
    #[default]
    Pedal,
    /// By the playing's own envelope.
    Auto,
    /// By the key: another track's envelope, handed over by the host each block.
    Key,
}

/// ⛔⛔ **The wah**: a resonant band-pass (a trapezoidal state-variable filter) whose centre
/// and width follow the pedal as an inductor wah's do.
#[derive(Clone, Copy, Debug)]
pub struct Wah {
    rate: f64,
    mode: WahMode,
    pedal: f64,
    sensitivity: f64,
    key: f64,
    follower: f64,
    attack: f64,
    release: f64,
    ic1: f64,
    ic2: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    k: f64,
    position: f64,
    counter: usize,
}

/// The sweep's ends, Hz.
const WAH_LOW_HZ: f64 = 350.0;
const WAH_HIGH_HZ: f64 = 2_300.0;
/// How often an auto sweep re-solves the filter, in samples.
const WAH_STEP: usize = 8;

impl Wah {
    /// A wah at the oversampled `rate`.
    #[must_use]
    pub fn new(rate: f64) -> Self {
        let mut wah = Self {
            rate,
            mode: WahMode::Pedal,
            pedal: 0.5,
            sensitivity: 0.5,
            key: 0.0,
            follower: 0.0,
            attack: 1.0 - (-1.0 / (0.004 * rate)).exp(),
            release: 1.0 - (-1.0 / (0.12 * rate)).exp(),
            ic1: 0.0,
            ic2: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            k: 0.25,
            position: 0.5,
            counter: 0,
        };
        wah.solve(0.5);
        wah
    }

    /// ⛔ **Where its resonance sits for a pedal at `position`** (0 heel, 1 toe), Hz.
    #[must_use]
    pub fn centre_hz(position: f64) -> f64 {
        WAH_LOW_HZ * (WAH_HIGH_HZ / WAH_LOW_HZ).powf(position.clamp(0.0, 1.0))
    }

    fn solve(&mut self, position: f64) {
        self.position = position.clamp(0.0, 1.0);
        let hz = Self::centre_hz(self.position);
        // ⚠ Narrower at the heel, as the inductor's Q falls with the pot's feedback.
        let q = 5.0 - 2.0 * self.position;
        let g = (PI * hz / self.rate).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    /// `mode`, the pedal's `position` and the auto sweep's `sensitivity` (0..1).
    pub fn set(&mut self, mode: WahMode, position: f64, sensitivity: f64) {
        self.mode = mode;
        self.pedal = position.clamp(0.0, 1.0);
        self.sensitivity = sensitivity.clamp(0.0, 1.0);
        if mode == WahMode::Pedal && (self.position - self.pedal).abs() > 1e-12 {
            self.solve(self.pedal);
        }
    }

    /// ⛔ The key's level this block (linear, a volt at full), for [`WahMode::Key`].
    pub fn set_key(&mut self, level: f64) {
        self.key = if level.is_finite() {
            level.max(0.0)
        } else {
            0.0
        };
    }

    /// Where the pedal is now, 0..1 (for a face).
    #[must_use]
    pub fn position(&self) -> f64 {
        self.position
    }

    /// Back to rest.
    pub fn reset(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
        self.follower = 0.0;
        self.counter = 0;
    }

    /// States under the floor to zero.
    pub fn flush(&mut self) {
        flush(&mut self.ic1);
        flush(&mut self.ic2);
        flush(&mut self.follower);
    }

    /// `buf` through, in place.
    pub fn run(&mut self, buf: &mut [f64]) {
        for v in buf.iter_mut() {
            if self.mode != WahMode::Pedal {
                let level = if self.mode == WahMode::Key {
                    self.key
                } else {
                    v.abs()
                };
                let follow = if level > self.follower {
                    self.attack
                } else {
                    self.release
                };
                self.follower += follow * (level - self.follower);
                self.counter += 1;
                if self.counter >= WAH_STEP {
                    self.counter = 0;
                    // ⚠ The envelope in decibels over 48 dB moves the pedal from the heel.
                    let db = 20.0 * self.follower.max(1e-6).log10();
                    let swing = ((db + 48.0) / 48.0).clamp(0.0, 1.0);
                    // ⚠ The pedal is where the sweep starts; the playing moves it up from
                    // there, as far as Sensitivity lets it.
                    self.solve((self.pedal + self.sensitivity * swing).min(1.0));
                }
            }
            let x = *v;
            let v3 = x - self.ic2;
            let v1 = self.a1 * self.ic1 + self.a2 * v3;
            let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
            self.ic1 = 2.0 * v1 - self.ic1;
            self.ic2 = 2.0 * v2 - self.ic2;
            // ⚠ The band-pass at its peak's gain of one, plus a little of the low-pass the
            // circuit leaks.
            *v = 2.5 * self.k * v1 + 0.15 * v2;
        }
    }
}

/// ⛔⛔ **The octave pedal — D8's design-around.**
#[derive(Clone, Copy, Debug)]
pub struct Octave {
    down: f64,
    up: f64,
    lowpass: [Biquad; 2],
    rise: f64,
    fall: f64,
    envelope: f64,
    high: bool,
    flip: f64,
    smooth: [Biquad; 2],
    up_band: Biquad,
    dc: OnePole,
}

impl Octave {
    /// An octave pedal at the oversampled `rate`.
    #[must_use]
    pub fn new(rate: f64) -> Self {
        Self {
            down: 0.0,
            up: 0.0,
            lowpass: [
                Biquad::lowpass(rate, 400.0, 0.7),
                Biquad::lowpass(rate, 400.0, 0.7),
            ],
            rise: 1.0 - (-1.0 / (0.002 * rate)).exp(),
            fall: 1.0 - (-1.0 / (0.05 * rate)).exp(),
            envelope: 0.0,
            high: false,
            flip: 1.0,
            smooth: [
                Biquad::lowpass(rate, 700.0, 0.7),
                Biquad::lowpass(rate, 700.0, 0.7),
            ],
            up_band: Biquad::lowpass(rate, 2_500.0, 0.7),
            dc: OnePole::new(rate, 20.0),
        }
    }

    /// How much of the octave below and the octave above is added, 0..1 each.
    pub fn set(&mut self, down: f64, up: f64) {
        self.down = down.clamp(0.0, 1.0);
        self.up = up.clamp(0.0, 1.0);
    }

    /// Back to rest.
    pub fn reset(&mut self) {
        for filter in self.lowpass.iter_mut().chain(&mut self.smooth) {
            filter.reset();
        }
        self.up_band.reset();
        self.dc.reset();
        self.envelope = 0.0;
        self.high = false;
        self.flip = 1.0;
    }

    /// States under the floor to zero.
    pub fn flush(&mut self) {
        for filter in self.lowpass.iter_mut().chain(&mut self.smooth) {
            filter.flush();
        }
        self.up_band.flush();
        self.dc.flush();
        flush(&mut self.envelope);
    }

    /// `buf` through, in place.
    pub fn run(&mut self, buf: &mut [f64]) {
        for v in buf.iter_mut() {
            let x = *v;
            let (sub, above) = self.step(x);
            *v = x + self.down * 2.0 * sub + self.up * 1.5 * above;
        }
    }

    /// ⛔ **The octave below `x` alone**, at the level the pedal adds it at full Down — for a
    /// host that wants the sub-octave in place of the note (Wavelyne Doubler's octave-down
    /// voice). The same divider as [`Self::run`], never a second.
    pub fn below(&mut self, x: f64) -> f64 {
        2.0 * self.step(x).0
    }

    /// One sample through the divider and the rectifier: the smoothed sub-octave square and
    /// the octave above, each before its level.
    #[inline]
    fn step(&mut self, x: f64) -> (f64, f64) {
        let mut low = x;
        for filter in &mut self.lowpass {
            low = filter.tick(low);
        }
        let size = low.abs();
        let follow = if size > self.envelope {
            self.rise
        } else {
            self.fall
        };
        self.envelope += follow * (size - self.envelope);
        // ⛔ The Schmitt trigger and the flip-flop: a rising crossing past a fifth of the
        // envelope sets the trigger, a falling one past minus a fifth clears it, and each
        // set toggles the divider — one toggle a cycle, so a square at half the pitch.
        let threshold = 0.2 * self.envelope;
        if !self.high && low > threshold {
            self.high = true;
            self.flip = -self.flip;
        } else if self.high && low < -threshold {
            self.high = false;
        }
        let mut sub = self.flip * self.envelope;
        for filter in &mut self.smooth {
            sub = filter.tick(sub);
        }
        let above = self.dc.highpass(self.up_band.tick(x).abs());
        (sub, above)
    }
}

/// ⛔⛔ **The graphic EQ**: seven peaking bands an octave apart.
#[derive(Clone, Copy, Debug)]
pub struct GraphicEq {
    rate: f64,
    gains: [f64; 7],
    bands: [Biquad; 7],
}

impl GraphicEq {
    /// A flat EQ at the oversampled `rate`.
    #[must_use]
    pub fn new(rate: f64) -> Self {
        Self {
            rate,
            gains: [0.0; 7],
            bands: EQ_BANDS.map(|hz| Biquad::peak(rate, hz, 1.4, 0.0)),
        }
    }

    /// Each band's gain, dB (±15).
    pub fn set(&mut self, gains: [f64; 7]) {
        for (index, gain) in gains.iter().enumerate() {
            let gain = gain.clamp(-15.0, 15.0);
            if gain.to_bits() != self.gains[index].to_bits() {
                self.gains[index] = gain;
                self.bands[index] = Biquad::peak(self.rate, EQ_BANDS[index], 1.4, gain)
                    .with_state(&self.bands[index]);
            }
        }
    }

    /// What it does to `hz`, dB.
    #[must_use]
    pub fn response_db(&self, hz: f64) -> f64 {
        self.bands
            .iter()
            .map(|band| band.magnitude_db(self.rate, hz))
            .sum()
    }

    /// Back to rest.
    pub fn reset(&mut self) {
        for band in &mut self.bands {
            band.reset();
        }
    }

    /// States under the floor to zero.
    pub fn flush(&mut self) {
        for band in &mut self.bands {
            band.flush();
        }
    }

    /// `buf` through, in place.
    pub fn run(&mut self, buf: &mut [f64]) {
        for v in buf.iter_mut() {
            let mut x = *v;
            for band in &mut self.bands {
                x = band.tick(x);
            }
            *v = x;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const RATE: f64 = 384_000.0;

    fn sine(hz: f64, peak: f64, seconds: f64) -> Vec<f64> {
        let n = (seconds * RATE) as usize;
        (0..n)
            .map(|i| peak * (TAU * hz * i as f64 / RATE).sin())
            .collect()
    }

    /// The amplitude at `hz` over the last half.
    fn at(buf: &[f64], hz: f64) -> f64 {
        let start = buf.len() / 2;
        let (mut s, mut c) = (0.0, 0.0);
        for (i, v) in buf.iter().enumerate().skip(start) {
            let phase = TAU * hz * i as f64 / RATE;
            s += v * phase.sin();
            c += v * phase.cos();
        }
        let len = (buf.len() - start) as f64;
        (2.0 * s / len).hypot(2.0 * c / len)
    }

    #[test]
    fn the_flip_flop_divides_by_two() {
        // ⛔ D8: a 220 Hz note comes out with a strong 110 Hz beneath it — from a divider,
        // so there is nothing at 110 Hz without the octave on.
        let mut octave = Octave::new(RATE);
        octave.set(1.0, 0.0);
        // ⚠ 0.4 s, so the half read holds whole cycles of both 110 and 220 Hz.
        let mut buf = sine(220.0, 0.3, 0.4);
        octave.run(&mut buf);
        let (sub, note) = (at(&buf, 110.0), at(&buf, 220.0));
        assert!(
            sub > 0.3 * note,
            "the octave down is {sub} against the note's {note}"
        );
        let mut off = Octave::new(RATE);
        off.set(0.0, 0.0);
        let mut dry = sine(220.0, 0.3, 0.4);
        off.run(&mut dry);
        assert!(at(&dry, 110.0) < 1e-6);
    }

    #[test]
    fn the_rectifier_makes_the_octave_above() {
        let mut octave = Octave::new(RATE);
        octave.set(0.0, 1.0);
        let mut buf = sine(220.0, 0.3, 0.5);
        octave.run(&mut buf);
        assert!(at(&buf, 440.0) > 0.1 * at(&buf, 220.0));
    }

    #[test]
    fn the_wah_peaks_where_its_pedal_says() {
        // ⛔ The pedal moves the resonance: at the heel a 400 Hz tone passes louder than a
        // 2 kHz one; at the toe the other way round.
        for (position, near, far) in [(0.0, 400.0, 2_000.0), (1.0, 2_000.0, 400.0)] {
            let mut wah = Wah::new(RATE);
            wah.set(WahMode::Pedal, position, 0.5);
            let level = |hz: f64, wah: &mut Wah| {
                wah.reset();
                let mut buf = sine(hz, 0.1, 0.2);
                wah.run(&mut buf);
                at(&buf, hz)
            };
            let (a, b) = (level(near, &mut wah), level(far, &mut wah));
            assert!(a > 3.0 * b, "pedal {position}: {near} Hz {a}, {far} Hz {b}");
        }
        assert!((Wah::centre_hz(0.0) - 350.0).abs() < 1e-9);
        assert!((Wah::centre_hz(1.0) - 2_300.0).abs() < 1e-9);
    }

    #[test]
    fn the_auto_wah_opens_with_the_playing() {
        let mut wah = Wah::new(RATE);
        wah.set(WahMode::Auto, 0.0, 1.0);
        let mut quiet = sine(500.0, 0.001, 0.1);
        wah.run(&mut quiet);
        let closed = wah.position();
        let mut loud = sine(500.0, 0.8, 0.1);
        wah.run(&mut loud);
        assert!(
            wah.position() > closed + 0.3,
            "{closed} to {}",
            wah.position()
        );
    }

    #[test]
    fn more_drive_is_more_distortion_on_every_circuit() {
        for kind in 0..DRIVE_TYPES {
            let thd = |drive: f64| {
                let mut pedal = DrivePedal::new(RATE);
                pedal.set(kind, drive, 1.0, 0.0);
                let mut buf = sine(330.0, 0.2, 0.2);
                pedal.run(&mut buf);
                (at(&buf, 990.0) + at(&buf, 660.0)) / at(&buf, 330.0)
            };
            assert!(
                thd(1.0) > 1.5 * thd(0.0),
                "circuit {kind}: {} to {}",
                thd(0.0),
                thd(1.0)
            );
        }
    }

    #[test]
    fn the_valve_style_drive_is_asymmetric_and_the_hard_clip_is_not() {
        let even = |kind: usize| {
            let mut pedal = DrivePedal::new(RATE);
            pedal.set(kind, 0.8, 1.0, 0.0);
            let mut buf = sine(330.0, 0.3, 0.2);
            pedal.run(&mut buf);
            at(&buf, 660.0) / at(&buf, 330.0)
        };
        assert!(even(4) > 10.0 * even(2), "{} against {}", even(4), even(2));
    }

    #[test]
    fn a_gated_fuzz_sputters_out_where_the_others_sustain() {
        // ⛔ The starved bias: a quiet tail is silenced by the gated fuzz and still fuzzed by
        // the germanium one.
        let tail = |kind: usize| {
            let mut fuzz = FuzzPedal::new(RATE);
            fuzz.set(kind, 0.7, 0.5, 0.0);
            let mut buf = sine(196.0, 0.02, 0.2);
            fuzz.run(&mut buf);
            at(&buf, 196.0)
        };
        assert!(
            tail(2) < 0.2 * tail(0),
            "gated {} against {}",
            tail(2),
            tail(0)
        );
    }

    #[test]
    fn the_graphic_eq_moves_its_band_and_is_flat_at_zero() {
        let mut eq = GraphicEq::new(RATE);
        assert!(EQ_BANDS.iter().all(|hz| eq.response_db(*hz).abs() < 1e-9));
        eq.set([0.0, 0.0, 0.0, 12.0, 0.0, 0.0, 0.0]);
        assert!((eq.response_db(800.0) - 12.0).abs() < 0.5);
        let mut buf = sine(800.0, 0.1, 0.2);
        eq.run(&mut buf);
        assert!((20.0 * (at(&buf, 800.0) / 0.1).log10() - eq.response_db(800.0)).abs() < 0.05);
    }

    #[test]
    fn every_pedal_is_silent_in_silence() {
        let mut quiet = vec![0.0; 4_096];
        let mut drive = DrivePedal::new(RATE);
        let mut fuzz = FuzzPedal::new(RATE);
        let mut boost = Boost::new(RATE);
        let mut wah = Wah::new(RATE);
        let mut octave = Octave::new(RATE);
        let mut eq = GraphicEq::new(RATE);
        for kind in 0..DRIVE_TYPES {
            drive.set(kind, 1.0, 0.5, 6.0);
            drive.run(&mut quiet);
        }
        for kind in 0..FUZZ_TYPES {
            fuzz.set(kind, 1.0, 0.5, 6.0);
            fuzz.run(&mut quiet);
        }
        for kind in 0..3 {
            boost.set(kind, 20.0);
            boost.run(&mut quiet);
        }
        wah.set(WahMode::Auto, 0.5, 1.0);
        wah.run(&mut quiet);
        octave.set(1.0, 1.0);
        octave.run(&mut quiet);
        eq.set([15.0; 7]);
        eq.run(&mut quiet);
        assert!(quiet.iter().all(|v| *v == 0.0));
    }
}
