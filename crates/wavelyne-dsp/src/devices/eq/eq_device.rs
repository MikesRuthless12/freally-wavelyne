//! ⛔⛔ **`Wavelyne EQ`** — 24 bands, ten shapes at any slope, three phase modes, dynamic and
//! spectral bands, character, solo and delta (TASK-621). The design is `crate::eqdesign`, the
//! chain `eq_bands`, the frames `eq_frames`, the controls' places `eq_layout`.
//!
//! ## What a block does, in order
//!
//! 1. **Input format**: a mid/side microphone pair (mid left, side right) decoded to left/right.
//! 2. **The bands**: the minimum-phase chain (zero latency or analog match), or the linear-phase
//!    frames. Every band's glide and every dynamic band's ear run either way.
//! 3. **The spectral bands**, in frames of their own after the chain (the minimum-phase modes;
//!    in linear phase they ride its frames).
//! 4. **Character**: Clean; Gentle — a third-order colour on the lows only (under ~300 Hz), so
//!    how much is heard depends on how loud the lows are; Rich — second and third order on the
//!    whole signal, a valve's even harmonic first. Polynomials of order three at most, so their
//!    harmonics stop at three times the signal's own top and nothing is oversampled (zero
//!    latency); held past ±2 so a hot signal never folds back.
//! 5. **Solo** (one band; the part of the input it acts on, or what its ear hears) or **Delta**
//!    (only what the dynamic and spectral bands are changing).
//! 6. **Mix** against the dry, delayed to the same latency; then the output — trim and auto gain
//!    as one gliding gain, the pan (left/right or mid/side, a balance that never lifts), polarity.
//!
//! ## ⛔ Old projects
//!
//! Bands 1–4's controls, Auto Gain and Output Trim keep their places and ids, every new control is
//! appended, and at the old defaults — bands 1–4 on at 12 dB/oct on both channels, everything new
//! off — every band at 0 dB is left out and the output is the input, bit for bit. A band set
//! before TASK-621 is the RBJ cookbook's section it always was (`eqdesign`'s 12 dB/oct case),
//! now run in `f64` end to end where the studio's core ran it in `f32` samples with `f64` state:
//! the same curve to a millionth of a decibel, and the gliding of every knob the same 30 ms.

use super::eq_bands::{shape_of, BandSetting, Chain, BANDS};
use super::eq_frames::{grid_frame, linear_frame, linear_latency, Frames};
use super::eq_layout::{
    self, globals, Character, Globals, Mode, Place, G_PHASE_MODE, G_RESOLUTION, W_AUTO_GAIN,
    W_OUTPUT,
};
use crate::complex::Complex;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{DryPath, Params, Smoothed};
use crate::eqdesign::{self, Discretise, Sections, MAX_SECTIONS};
use crate::level;
use wavelyne_studio::eq::OUTPUT_RANGE_DB;
use wavelyne_studio::util::GLIDE_TIME_CONSTANT_MS;

/// The auto-gain probe grid: log-spaced across the audible band.
///
/// ⚠ **Measured rather than guessed.** The obvious auto-gain subtracts the sum of the boost knobs,
/// which is wrong the moment two bands overlap or a cut sits beside a boost. This evaluates the
/// realised curve — the sections the bands run — and takes its mean.
const AUTO_GAIN_PROBES: usize = 31;

/// Where the Gentle character's colour stops: a one-pole low pass, Hz.
const GENTLE_HZ: f64 = 300.0;
/// The Gentle character's third-order amount.
const GENTLE_CUBIC: f64 = 0.06;
/// The Rich character's second- and third-order amounts.
const RICH_SQUARE: f64 = 0.05;
const RICH_CUBIC: f64 = 0.03;
/// Where the character's polynomials stop growing.
const CHARACTER_HOLD: f64 = 2.0;
/// The Rich character's even-harmonic term loses its DC through a one-pole high pass here, Hz.
const RICH_DC_HZ: f64 = 5.0;

/// The floor `curve_db_at` reads where a curve has nothing, dB.
const CURVE_FLOOR_DB: f64 = -200.0;

/// One section's state, transposed direct form II (solo's and the ear's audition).
#[derive(Clone, Copy, Debug, Default)]
struct State {
    z1: f64,
    z2: f64,
}

/// `sections` over one sample on `lane`.
fn through(sections: &Sections, lane: &mut [State; MAX_SECTIONS], x: f64) -> f64 {
    let mut y = x;
    for (s, state) in sections.as_slice().iter().zip(lane.iter_mut()) {
        let out = s.b0.mul_add(y, state.z1);
        state.z1 = s.b1.mul_add(y, -s.a1.mul_add(out, -state.z2));
        state.z2 = s.b2.mul_add(y, -(s.a2 * out));
        if state.z1.abs() < 1e-30 {
            state.z1 = 0.0;
        }
        if state.z2.abs() < 1e-30 {
            state.z2 = 0.0;
        }
        y = out;
    }
    y
}

/// ⛔ `Wavelyne EQ` — surgical 24-band parametric EQ with dynamic and spectral bands.
pub(crate) struct EqDevice {
    params: Params,
    chain: Chain,
    /// The frames (linear phase, spectral bands), allocated by `prepare` — ⚠ none before, so a
    /// device built only to read its curve (the instance list's) costs no frames.
    frames: Option<Frames>,
    rate: f64,
    max_block: usize,
    /// A control moved since the last block.
    dirty: bool,
    globals: Globals,
    settings: [BandSetting; BANDS],
    /// Trim and auto gain as one gain, gliding.
    output: Smoothed,
    pan: Smoothed,
    mix: Smoothed,
    /// The dry, delayed to the latency, each channel.
    dry: [DryPath; CHANNELS],
    /// Delta's chain part, delayed to the spectral frames.
    delta_delay: [DryPath; CHANNELS],
    /// The input as it arrived (after the input format), and the chain standing still (Delta).
    held: [Vec<f64>; CHANNELS],
    shadow: [Vec<f64>; CHANNELS],
    /// Solo: what it plays, its states, and which band it was designed for.
    solo: Sections,
    solo_lanes: [[State; MAX_SECTIONS]; CHANNELS],
    soloed: Option<(usize, bool)>,
    /// The character's states: Gentle's low pass, Rich's high pass on its even term.
    gentle: [f64; CHANNELS],
    rich: [(f64, f64); CHANNELS],
    /// The auto gain the controls ask for, dB.
    auto_gain_db: f64,
    /// The latency the last refresh set, samples.
    latency_now: usize,
    /// The latency the dry line was last sized for ([`Self::provision_dry`]).
    dry_for: Option<usize>,
}

impl EqDevice {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let params = Params::new(spec);
        let (globals, settings) = eq_layout::read(&params);
        let glide = f64::from(GLIDE_TIME_CONSTANT_MS) / 1_000.0;
        Self {
            params,
            chain: Chain::new(48_000.0),
            frames: None,
            rate: 48_000.0,
            max_block: 512,
            dirty: true,
            globals,
            settings,
            output: Smoothed::seconds(1.0, glide),
            pan: Smoothed::seconds(0.0, glide),
            mix: Smoothed::seconds(1.0, glide),
            dry: [DryPath::default(), DryPath::default()],
            delta_delay: [DryPath::default(), DryPath::default()],
            held: [Vec::new(), Vec::new()],
            shadow: [Vec::new(), Vec::new()],
            solo: Sections::NONE,
            solo_lanes: [[State::default(); MAX_SECTIONS]; CHANNELS],
            soloed: None,
            gentle: [0.0; CHANNELS],
            rich: [(0.0, 0.0); CHANNELS],
            auto_gain_db: 0.0,
            latency_now: 0,
            dry_for: None,
        }
    }

    /// ⛔ TASK-679D: **the controls that build or let go memory** — Phase Mode and Resolution,
    /// which decide whether the linear-phase frames are held and how long they are.
    const fn builds_memory(index: usize) -> bool {
        index == G_PHASE_MODE || index == G_RESOLUTION
    }

    /// The linear-phase frame the controls ask for: the Resolution's, in Linear phase only.
    fn linear_wanted(&self) -> Option<usize> {
        let g = globals(&self.params);
        (g.mode == Mode::Linear).then(|| linear_frame(g.resolution, self.rate))
    }

    /// ⛔ The dry line, as long as the latency the controls can ask for without building again:
    /// the spectral frames' (a band turned spectral moves live), or the linear frame's. ⚠
    /// Allocates when that moves: off the audio thread, with the frames.
    fn provision_dry(&mut self) {
        let g = globals(&self.params);
        let linear = if g.mode == Mode::Linear {
            linear_latency(g.resolution, self.rate)
        } else {
            0
        };
        let longest = grid_frame(self.rate).max(linear);
        if self.dry_for == Some(longest) {
            return;
        }
        for path in self.dry.iter_mut() {
            path.prepare(longest + 1);
        }
        self.dry_for = Some(longest);
        self.dirty = true;
    }

    /// The discretisation a mode designs with.
    fn how(mode: Mode) -> Discretise {
        if mode == Mode::ZeroLatency {
            Discretise::Classic
        } else {
            Discretise::Matched
        }
    }

    /// ⛔ The controls read again: the chain told, the frames' static curve marked, the output's
    /// targets set.
    fn refresh(&mut self) {
        (self.globals, self.settings) = eq_layout::read(&self.params);
        let g = self.globals;
        self.chain
            .set(&self.settings, Self::how(g.mode), g.bell_q, g.auto_release);
        if let Some(frames) = self.frames.as_mut() {
            frames.touch();
        }
        self.auto_gain_db = self.auto_gain();
        let output_db = self.params.get(W_OUTPUT) + self.auto_gain_db;
        self.output.set(level::from_db(output_db));
        self.pan.set(g.pan.clamp(-1.0, 1.0));
        self.mix.set(g.mix.clamp(0.0, 1.0));
        let latency = self.latency();
        self.latency_now = latency;
        for path in self.dry.iter_mut() {
            path.set_delay(latency);
        }
        let grid = grid_frame(self.rate);
        for path in self.delta_delay.iter_mut() {
            path.set_delay(grid);
        }
        if g.solo.map(|band| (band, g.solo_trigger)) != self.soloed {
            self.soloed = g.solo.map(|band| (band, g.solo_trigger));
            self.solo_lanes = [[State::default(); MAX_SECTIONS]; CHANNELS];
        }
        self.dirty = false;
    }

    /// The solo filter for the soloed band, as it is now.
    fn design_solo(&mut self) {
        let Some((band, trigger)) = self.soloed else {
            self.solo = Sections::NONE;
            return;
        };
        let Some(shape) = self.chain.shape_now(band, false) else {
            return;
        };
        self.solo = if trigger {
            let listen = self.settings[band].listen;
            eqdesign::detector(&shape, listen, self.rate)
        } else {
            eqdesign::solo_region(&shape, self.rate)
        };
    }

    /// ⛔ **The auto gain the controls ask for**, dB: the mean of the bands' curve over 31 probes,
    /// negated, held to ±24 dB (hearing safety: a cut's stopband dominates the mean, and the
    /// compensation never lifted past +24). ⚠ One that is not a number is none.
    fn auto_gain(&self) -> f64 {
        if !self.params.on(W_AUTO_GAIN) {
            return 0.0;
        }
        let how = Self::how(self.globals.mode);
        let mut sum = 0.0;
        let designs = self.static_designs(how);
        for step in 0..AUTO_GAIN_PROBES {
            #[allow(clippy::cast_precision_loss)]
            let travel = step as f64 / (AUTO_GAIN_PROBES - 1) as f64;
            let freq = 20.0 * 1_000.0_f64.powf(travel);
            let (left, _) = self.respond(&designs, freq, false);
            sum += 20.0 * left.abs().max(1e-15).log10();
        }
        #[allow(clippy::cast_precision_loss)]
        let mean = sum / AUTO_GAIN_PROBES as f64;
        let range = f64::from(OUTPUT_RANGE_DB);
        if mean.is_finite() {
            (-mean).clamp(-range, range)
        } else {
            0.0
        }
    }

    /// Every sounding band's sections at its controls' values, standing still.
    fn static_designs(&self, how: Discretise) -> [(Sections, Place); BANDS] {
        core::array::from_fn(|band| {
            let set = &self.settings[band];
            let sounds = set.on && (!set.shape.has_gain() || set.gain_db != 0.0);
            if sounds {
                let shape = shape_of(set, set.freq_hz, set.gain_db, set.q, self.globals.bell_q);
                (eqdesign::design(&shape, how, self.rate), set.place)
            } else {
                (Sections::NONE, set.place)
            }
        })
    }

    /// ⛔ The bands' response at `freq_hz` for a centred source, at the left and right outputs:
    /// the left/right bands, then the mid/side ones (the chain's order). `magnitude_only` reads
    /// each band's size alone (linear phase).
    fn respond(
        &self,
        designs: &[(Sections, Place); BANDS],
        freq_hz: f64,
        magnitude_only: bool,
    ) -> (Complex, Complex) {
        let mut lanes = [Complex::ONE; 4];
        for (sections, place) in designs {
            if sections.count == 0 {
                continue;
            }
            let mut h = sections.response(freq_hz, self.rate);
            if magnitude_only {
                h = Complex::new(h.abs(), 0.0);
            }
            match place {
                Place::Stereo => {
                    lanes[0] = lanes[0] * h;
                    lanes[1] = lanes[1] * h;
                }
                Place::Left => lanes[0] = lanes[0] * h,
                Place::Right => lanes[1] = lanes[1] * h,
                Place::Mid => lanes[2] = lanes[2] * h,
                Place::Side => lanes[3] = lanes[3] * h,
            }
        }
        let (l_in, r_in) = if self.globals.mid_side_mics {
            (2.0, 0.0)
        } else {
            (1.0, 1.0)
        };
        let l = lanes[0] * l_in;
        let r = lanes[1] * r_in;
        let mid = (l + r) * 0.5 * lanes[2];
        let side = (l - r) * 0.5 * lanes[3];
        (mid + side, mid - side)
    }

    /// ⛔ **The latency the controls ask for, exactly**: the linear frame in linear phase, the
    /// spectral frames' in the other modes when a band is spectral, else none.
    fn latency(&self) -> usize {
        let g = globals(&self.params);
        if g.mode == Mode::Linear {
            return linear_latency(g.resolution, self.rate);
        }
        let spectral =
            (0..BANDS).any(|band| eq_layout::band_setting(&self.params, band, 1.0).is_spectral());
        if spectral {
            grid_frame(self.rate)
        } else {
            0
        }
    }

    /// Whether any band is spectral, and whether any spectral band listens to the side chain.
    fn spectral_bands(&self) -> (bool, bool) {
        let spectral = self.settings.iter().any(BandSetting::is_spectral);
        let keyed = self
            .settings
            .iter()
            .any(|set| set.is_spectral() && set.external);
        (spectral, keyed)
    }

    /// ⛔⛔ **One piece of at most `max_block` frames.** The audio thread.
    #[allow(clippy::too_many_lines)]
    fn run(&mut self, left: &mut [f64], right: &mut [f64], key: Option<[&[f64]; 2]>) {
        let frames = left.len().min(right.len());
        let g = self.globals;
        // 1. The input format.
        if g.mid_side_mics {
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let (mid, side) = (*l, *r);
                *l = mid + side;
                *r = mid - side;
            }
        }
        let latency = self.latency_now;
        let needs_dry = g.solo.is_some() || !self.mix.rests_at(1.0);
        if needs_dry || latency > 0 {
            for (held, lane) in self.held.iter_mut().zip([&*left, &*right]) {
                held[..frames].copy_from_slice(&lane[..frames]);
            }
        }
        // 2–3. The bands.
        let (spectral, keyed) = self.spectral_bands();
        if g.mode == Mode::Linear {
            self.chain.process(left, right, key, false, None);
            if let Some(frames) = &mut self.frames {
                frames.linear(left, right, key, &self.chain, &g, keyed);
            }
        } else {
            let running = self.chain.any_running();
            if g.delta && running {
                for (shadow, lane) in self.shadow.iter_mut().zip([&*left, &*right]) {
                    shadow[..frames].copy_from_slice(&lane[..frames]);
                }
                let [shadow_left, shadow_right] = &mut self.shadow;
                self.chain.process(
                    left,
                    right,
                    key,
                    true,
                    Some((&mut shadow_left[..frames], &mut shadow_right[..frames])),
                );
                for (shadow, lane) in self.shadow.iter_mut().zip([&*left, &*right]) {
                    for (s, y) in shadow[..frames].iter_mut().zip(&lane[..frames]) {
                        *s = y - *s;
                    }
                }
            } else if running || self.chain.gliding() {
                self.chain.process(left, right, key, true, None);
            } else if g.delta {
                for shadow in &mut self.shadow {
                    shadow[..frames].fill(0.0);
                }
            }
            if let Some(frames) = &mut self.frames {
                if spectral {
                    frames.spectral(left, right, key, &self.chain, &g, keyed);
                } else {
                    frames.idle();
                }
            }
            if g.delta {
                let [shadow_left, shadow_right] = &self.shadow;
                for (lane, (path, shadow)) in [&mut *left, &mut *right]
                    .into_iter()
                    .zip(self.delta_delay.iter_mut().zip([shadow_left, shadow_right]))
                {
                    for (y, s) in lane[..frames].iter_mut().zip(&shadow[..frames]) {
                        let change = if running { *s } else { 0.0 };
                        *y = if spectral {
                            *y + path.tick(change)
                        } else {
                            change
                        };
                    }
                }
            }
        }
        // The dry, delayed to the latency.
        if latency > 0 {
            for (path, held) in self.dry.iter_mut().zip(self.held.iter_mut()) {
                for sample in &mut held[..frames] {
                    *sample = path.tick(*sample);
                }
            }
        }
        // 4. Character, on what the bands made.
        if !g.delta && g.solo.is_none() {
            self.character(left, right, g.character);
        }
        // 5. Solo.
        if g.solo.is_some() {
            if self.chain.gliding() || self.solo.count == 0 {
                self.design_solo();
            }
            let soloed_band = g.solo.unwrap_or(0);
            let keyed_trigger = g.solo_trigger && self.settings[soloed_band].external;
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                for (at, out) in lane.iter_mut().enumerate().take(frames) {
                    let x = match (keyed_trigger, key) {
                        (true, Some(lanes)) => lanes[channel].get(at).copied().unwrap_or(0.0),
                        (true, None) => 0.0,
                        (false, _) => self.held[channel][at],
                    };
                    *out = through(&self.solo, &mut self.solo_lanes[channel], x);
                }
            }
        }
        // 6. Mix, then the output.
        if !g.delta && !self.mix.rests_at(1.0) {
            let from = self.mix;
            for (lane, held) in [&mut *left, &mut *right].into_iter().zip(&self.held) {
                let mut mix = from;
                for (y, dry) in lane[..frames].iter_mut().zip(&held[..frames]) {
                    let m = mix.advance();
                    *y = m.mul_add(*y - dry, *dry);
                }
                self.mix = mix;
            }
        }
        self.finish(left, right, g);
    }

    /// The character after the bands.
    fn character(&mut self, left: &mut [f64], right: &mut [f64], character: Character) {
        match character {
            Character::Clean => {}
            Character::Gentle => {
                let coefficient = (-core::f64::consts::TAU * GENTLE_HZ / self.rate).exp();
                for (lane, low) in [left, right].into_iter().zip(self.gentle.iter_mut()) {
                    for y in lane.iter_mut() {
                        *low = coefficient.mul_add(*low - *y, *y);
                        let held = low.clamp(-CHARACTER_HOLD, CHARACTER_HOLD);
                        *y -= GENTLE_CUBIC * held * held * held;
                    }
                }
            }
            Character::Rich => {
                let coefficient = (-core::f64::consts::TAU * RICH_DC_HZ / self.rate).exp();
                for (lane, (last_in, last_out)) in
                    [left, right].into_iter().zip(self.rich.iter_mut())
                {
                    for y in lane.iter_mut() {
                        let held = y.clamp(-CHARACTER_HOLD, CHARACTER_HOLD);
                        let square = RICH_SQUARE * held * held;
                        // ⚠ The even term's DC, and only its, taken off.
                        let even = coefficient.mul_add(*last_out, square - *last_in);
                        *last_in = square;
                        *last_out = if even.abs() < 1e-30 { 0.0 } else { even };
                        *y = *y + even - RICH_CUBIC * held * held * held;
                    }
                }
            }
        }
    }

    /// The output: the gain gliding, the pan, the polarity. ⚠ At unity, centred and upright,
    /// not a multiply — the bands' bits come out.
    fn finish(&mut self, left: &mut [f64], right: &mut [f64], g: Globals) {
        let frames = left.len().min(right.len());
        if !self.output.rests_at(1.0) {
            let from = self.output;
            for lane in [&mut *left, &mut *right] {
                let mut gain = from;
                for y in lane[..frames].iter_mut() {
                    *y *= gain.advance();
                }
                self.output = gain;
            }
        }
        if !self.pan.rests_at(0.0) {
            let mut pan = self.pan;
            for at in 0..frames {
                let p = pan.advance();
                let (a, b) = ((1.0 - p).min(1.0), (1.0 + p).min(1.0));
                if g.pan_mid_side {
                    let mid = 0.5 * (left[at] + right[at]) * a;
                    let side = 0.5 * (left[at] - right[at]) * b;
                    left[at] = mid + side;
                    right[at] = mid - side;
                } else {
                    left[at] *= a;
                    right[at] *= b;
                }
            }
            self.pan = pan;
        }
        if g.invert {
            for y in left[..frames].iter_mut().chain(right[..frames].iter_mut()) {
                *y = -*y;
            }
        }
    }

    /// ⛔ **The curve for a centred source at the left output**, dB — what `curve_db_at` answers
    /// and the panel draws: the bands as they are now (a dynamic band where its ear has moved it),
    /// solo or delta where on, the mix and the output.
    fn curve(&self, freq_hz: f64) -> f64 {
        let mut out = [0.0];
        self.curve_into(&[freq_hz], &mut out);
        out[0]
    }

    /// [`Self::curve`] at every frequency of `freqs`, into `out` — every band designed once.
    fn curve_into(&self, freqs: &[f64], out: &mut [f64]) {
        let (g, settings) = eq_layout::read(&self.params);
        let how = Self::how(g.mode);
        let mut offsets = [0.0; BANDS];
        self.chain.offsets(&mut offsets);
        let design = |moving: bool| -> [(Sections, Place); BANDS] {
            core::array::from_fn(|band| {
                let set = &settings[band];
                let offset = if moving && set.is_dynamic() {
                    offsets[band]
                } else {
                    0.0
                };
                let sounds =
                    set.on && (!set.shape.has_gain() || set.gain_db != 0.0 || offset != 0.0);
                if sounds {
                    let shape = shape_of(set, set.freq_hz, set.gain_db + offset, set.q, g.bell_q);
                    (eqdesign::design(&shape, how, self.rate), set.place)
                } else {
                    (Sections::NONE, set.place)
                }
            })
        };
        let linear = g.mode == Mode::Linear;
        let l_in = if g.mid_side_mics { 2.0 } else { 1.0 };
        let region = g.solo.map(|band| {
            let set = &settings[band];
            let shape = shape_of(set, set.freq_hz, set.gain_db, set.q, g.bell_q);
            if g.solo_trigger {
                eqdesign::detector(&shape, set.listen, self.rate)
            } else {
                eqdesign::solo_region(&shape, self.rate)
            }
        });
        let moving = design(true);
        let still = if g.delta { Some(design(false)) } else { None };
        let output_db = self.params.get(W_OUTPUT) + self.auto_gain_db;
        let pan_left = (1.0 - g.pan.clamp(-1.0, 1.0)).min(1.0);
        for (slot, freq_hz) in out.iter_mut().zip(freqs) {
            let mut heard = if let Some(region) = &region {
                region.response(*freq_hz, self.rate) * l_in
            } else {
                let (full, _) = self.respond(&moving, *freq_hz, linear);
                match &still {
                    Some(still) => full - self.respond(still, *freq_hz, linear).0,
                    None => full,
                }
            };
            if !g.delta {
                let m = g.mix.clamp(0.0, 1.0);
                heard = heard * m + Complex::new((1.0 - m) * l_in, 0.0);
            }
            let db = 20.0 * (heard.abs() * pan_left).max(1e-15).log10() + output_db;
            *slot = if db.is_finite() {
                db.max(CURVE_FLOOR_DB)
            } else {
                CURVE_FLOOR_DB
            };
        }
    }

    /// Straight to the controls.
    fn jump(&mut self) {
        self.refresh();
        self.chain.jump();
        self.output.jump(level::from_db(
            self.params.get(W_OUTPUT) + self.auto_gain_db,
        ));
        self.pan.jump(self.globals.pan.clamp(-1.0, 1.0));
        self.mix.jump(self.globals.mix.clamp(0.0, 1.0));
        self.solo_lanes = [[State::default(); MAX_SECTIONS]; CHANNELS];
        self.design_solo();
    }

    fn run_block(&mut self, block: &mut Block<'_>, key: Option<[&[f64]; CHANNELS]>) {
        if self.dirty {
            self.refresh();
            self.design_solo();
        }
        let [left, right] = &mut block.lanes;
        let frames = left.len().min(right.len());
        let step = self.max_block.max(1);
        let mut at = 0;
        while at < frames {
            let take = step.min(frames - at);
            let piece = at..at + take;
            let key_piece = key.map(|[l, r]| {
                [
                    l.get(piece.clone()).unwrap_or(&[]),
                    r.get(piece.clone()).unwrap_or(&[]),
                ]
            });
            self.run(&mut left[piece.clone()], &mut right[piece], key_piece);
            at += take;
        }
    }
}

/// ⛔ **Every band's movement for a face, three to a reading**: each band's movement now (a
/// dynamic band's gain, a spectral band's deepest bin), quantised to a quarter of a decibel over
/// −32 … +31.75 dB as `0…255`, packed `b0 + 256·b1 + 65536·b2` — an integer under 2²⁴, exact in an
/// `f32`. Reading `i` holds bands `3i`, `3i+1`, `3i+2`.
pub(crate) fn pack_movements(movements: &[f64; BANDS], out: &mut [f32; READINGS]) {
    for (reading, slot) in out.iter_mut().enumerate() {
        let mut packed = 0_u32;
        for part in 0..3 {
            let movement = movements[reading * 3 + part];
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let step = ((movement.clamp(-32.0, 31.75) + 32.0) * 4.0).round() as u32;
            packed |= step.min(255) << (8 * part);
        }
        #[allow(clippy::cast_precision_loss)]
        {
            *slot = packed as f32;
        }
    }
}

/// The movement of one band, unpacked from [`pack_movements`]'s readings, dB.
#[must_use]
pub fn unpack_movement(readings: &[f32; READINGS], band: usize) -> f64 {
    let reading = readings.get(band / 3).copied().unwrap_or(0.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let packed = reading.max(0.0) as u32;
    let step = (packed >> (8 * (band % 3))) & 0xFF;
    f64::from(step) / 4.0 - 32.0
}

/// ⛔⛔ **An `Wavelyne EQ`'s curve from its stored controls alone**, dB at each of `freqs` — what
/// the project's instance list draws for every EQ in it without a running device (TASK-621's
/// `devices.eq.instances`): the bands standing still in the mode they ask for, the auto gain, the
/// mix and the output. Every band designed once for the whole curve, and no frames allocated.
/// ⚠ Controls missing from `params` (an older project) are their defaults.
#[must_use]
pub fn curve_from_params(params: &[f64], freqs: &[f64], sample_rate: f64) -> Option<Vec<f64>> {
    let spec = crate::registry::find("eq")?;
    let mut device = EqDevice::new(spec);
    device.rate = crate::devices::usable_rate(sample_rate);
    for (index, value) in params.iter().enumerate() {
        device.params.set(index, *value);
    }
    device.refresh();
    let mut out = vec![0.0; freqs.len()];
    device.curve_into(freqs, &mut out);
    Some(out)
}

impl StockDevice for EqDevice {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        let rate = crate::devices::usable_rate(sample_rate);
        self.rate = rate;
        self.max_block = max_block.max(1);
        self.chain = Chain::new(rate);
        self.frames = Some(Frames::new(rate, self.linear_wanted()));
        self.dry_for = None;
        self.provision_dry();
        let grid = grid_frame(rate);
        for path in self.delta_delay.iter_mut() {
            path.prepare(grid + 1);
        }
        self.held = [vec![0.0; self.max_block], vec![0.0; self.max_block]];
        self.shadow = [vec![0.0; self.max_block], vec![0.0; self.max_block]];
        for smoothed in [&mut self.output, &mut self.pan, &mut self.mix] {
            smoothed.prepare(rate);
        }
        self.settle();
    }

    fn settle(&mut self) {
        self.jump();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        self.dirty = true;
        if Self::builds_memory(index) {
            // ⚠ Off the audio thread only (`param_is_realtime`): it builds or lets go frames.
            let wanted = self.linear_wanted();
            if let Some(frames) = self.frames.as_mut() {
                frames.provision_linear(wanted);
                self.provision_dry();
            }
        }
    }

    fn param_is_realtime(&self, index: usize) -> bool {
        // ⛔ TASK-679D: Phase Mode and Resolution build or let go the linear-phase frames, so the
        // graph moves them by building the EQ fresh, off the audio thread.
        !Self::builds_memory(index)
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        u32::try_from(self.latency()).unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        self.jump();
        if let Some(frames) = self.frames.as_mut() {
            frames.reset();
        }
        for path in self.dry.iter_mut().chain(self.delta_delay.iter_mut()) {
            path.reset();
        }
        self.gentle = [0.0; CHANNELS];
        self.rich = [(0.0, 0.0); CHANNELS];
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.run_block(block, None);
    }

    fn takes_key(&self) -> bool {
        true
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        self.run_block(block, Some(key));
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        let mut movements = [0.0; BANDS];
        self.chain.offsets(&mut movements);
        if let Some(frames) = &self.frames {
            for (band, deepest) in frames.deepest().iter().enumerate() {
                if self.settings[band].is_spectral() {
                    movements[band] = *deepest;
                }
            }
        }
        pack_movements(&movements, out);
        true
    }

    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        Some(self.curve(freq_hz))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::eq::eq_frames::{frame_at, RESOLUTIONS};
    use crate::devices::eq::eq_layout::{
        band_index, Field, G_BELL_Q, G_CHARACTER, G_DELTA, G_DETECTOR_TILT, G_GAIN_SCALE, G_MIX,
        G_PHASE_MODE, G_RESOLUTION, G_SOLO_BAND, G_SPECTRAL_DENSITY,
    };
    use crate::registry;
    use crate::testing::{magnitude_at, measure_db_at, measure_db_at_level, render_stereo, sine};

    const RATE: f64 = 48_000.0;

    /// An `Wavelyne EQ` at 48 kHz with `settings` (index, value) applied and settled.
    fn eq(settings: &[(usize, f64)]) -> EqDevice {
        let spec = registry::find("eq").expect("in the roster");
        let mut device = EqDevice::new(spec);
        device.prepare(RATE, 512);
        for (index, value) in settings {
            device.set_param(*index, *value);
        }
        device.settle();
        device
    }

    fn at(band: usize, field: Field) -> usize {
        band_index(band - 1, field)
    }

    /// Band `band` (1-based) on as `shape` at `freq`, `gain`, `q`, `slope`.
    fn band(
        band: usize,
        shape: f64,
        freq: f64,
        gain: f64,
        q: f64,
        slope: f64,
    ) -> Vec<(usize, f64)> {
        vec![
            (at(band, Field::On), 1.0),
            (at(band, Field::Shape), shape),
            (at(band, Field::Frequency), freq),
            (at(band, Field::Gain), gain),
            (at(band, Field::Q), q),
            (at(band, Field::Slope), slope),
        ]
    }

    /// The change at `freq` from `input` to `output` over the second half, dB.
    fn change_db(input: &[f64], output: &[f64], freq: f64) -> f64 {
        let half = input.len() / 2..input.len();
        level::to_db(
            magnitude_at(&output[half.clone()], freq, RATE)
                / magnitude_at(&input[half], freq, RATE),
        )
    }

    #[test]
    fn at_its_defaults_it_is_the_input_bit_for_bit() {
        // ⛔ Old projects: a device a producer adds and does not touch changes nothing, and has no
        // latency.
        let mut device = eq(&[]);
        assert_eq!(device.latency_samples(), 0);
        let (left, right) = crate::testing::host_signal(9_000);
        let (out_left, out_right) = render_stereo(&mut device, &left, &right, 480);
        assert!(left
            .iter()
            .zip(&out_left)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert!(right
            .iter()
            .zip(&out_right)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
    }

    #[test]
    fn an_eq_bell_lifts_by_what_its_panel_says() {
        // ⛔ GATE 8 as a device-level check: band 2 to a bell at 1 kHz, +9 dB, Q 1.
        let mut device = eq(&[(4, 2.0), (5, 1_000.0), (6, 9.0), (7, 1.0)]);
        let drawn = device.curve_db_at(1_000.0).expect("a curve");
        assert!((drawn - 9.0).abs() < 0.05, "drawn {drawn:.3}");
        let measured = measure_db_at(&mut device, 1_000.0, RATE);
        assert!(
            (measured - drawn).abs() < 0.1,
            "drawn {drawn:.3}, measured {measured:.3}"
        );
    }

    #[test]
    fn every_shape_at_every_slope_draws_what_it_plays() {
        // ⛔ `curve_db_at` against a measurement, for every shape, at three slopes, in both
        // minimum-phase modes.
        for mode in [0.0, 1.0] {
            for shape in 0..10_u32 {
                for slope in [12.0, 30.0, 72.0] {
                    let mut settings = band(5, f64::from(shape), 1_200.0, -7.0, 1.4, slope);
                    settings.push((G_PHASE_MODE, mode));
                    let device = eq(&settings);
                    for probe in [150.0, 900.0, 1_200.0, 3_000.0, 12_000.0] {
                        let drawn = device.curve_db_at(probe).expect("a curve");
                        if drawn < -60.0 {
                            continue;
                        }
                        let measured = measure_db_at(&mut eq(&settings), probe, RATE);
                        assert!(
                            (measured - drawn).abs() < 0.1,
                            "shape {shape} {slope} dB/oct mode {mode} at {probe} Hz: drawn {drawn:.3}, measured {measured:.3}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn linear_and_minimum_phase_are_one_magnitude() {
        // ⛔ TASK-621's Verify: the linear-phase mode is the analog-match mode's magnitude.
        let mut settings = band(5, 2.0, 700.0, 8.0, 2.0, 12.0);
        settings.extend(band(6, 3.0, 6_000.0, -5.0, 0.7, 24.0));
        settings.extend(band(7, 0.0, 60.0, 0.0, 0.7, 18.0));
        let mut minimum = settings.clone();
        minimum.push((G_PHASE_MODE, 1.0));
        let mut linear = settings;
        linear.push((G_PHASE_MODE, 2.0));
        // ⚠ At High (8,192 at 48 kHz, 5.9 Hz a bin), so what is compared is the magnitude and not
        // how finely a frame resolves the cut's knee; its latency leaves the measurement's second
        // half all settled.
        linear.push((G_RESOLUTION, 2.0));
        for probe in [93.75, 300.0, 703.125, 2_000.0, 6_000.0, 11_250.0] {
            let a = measure_db_at(&mut eq(&minimum), probe, RATE);
            let b = measure_db_at(&mut eq(&linear), probe, RATE);
            assert!(
                (a - b).abs() < 0.05,
                "at {probe} Hz: minimum phase {a:.3} dB, linear phase {b:.3} dB"
            );
            let drawn = eq(&linear).curve_db_at(probe).expect("a curve");
            assert!(
                (b - drawn).abs() < 0.05,
                "linear at {probe} Hz: drawn {drawn:.3}, measured {b:.3}"
            );
        }
    }

    /// Where an impulse's response peaks, samples after it.
    fn peak_of(device: &mut EqDevice) -> usize {
        let mut input = vec![0.0; 1 << 17];
        input[64] = 1.0;
        let (out, _) = render_stereo(device, &input, &input, 64);
        out.iter()
            .enumerate()
            .skip(64)
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map_or(0, |(index, _)| index - 64)
    }

    #[test]
    fn every_mode_has_the_latency_it_declares() {
        // ⛔ Latency per mode, measured = declared.
        let bell = band(5, 2.0, 1_000.0, 6.0, 1.0, 12.0);
        for (mode, resolution) in [
            (0.0, 0),
            (1.0, 0),
            (2.0, 0),
            (2.0, 1),
            (2.0, 2),
            (2.0, 3),
            (2.0, 4),
        ] {
            let mut settings = bell.clone();
            settings.push((G_PHASE_MODE, mode));
            #[allow(clippy::cast_precision_loss)]
            settings.push((G_RESOLUTION, resolution as f64));
            let mut device = eq(&settings);
            let declared = device.latency_samples() as usize;
            // ⛔ TASK-636: from 8,192 points a frame is spread over the hop after it, a hop later.
            let want = if mode > 1.5 {
                let frame = frame_at(RESOLUTIONS[resolution], RATE);
                if frame >= 8_192 {
                    frame + frame / 4
                } else {
                    frame
                }
            } else {
                0
            };
            assert_eq!(declared, want, "mode {mode} resolution {resolution}");
            if mode > 1.5 {
                assert_eq!(
                    peak_of(&mut device),
                    declared,
                    "mode {mode} resolution {resolution}"
                );
            }
        }
        // A spectral band gives the minimum-phase modes the spectral frames' latency.
        let mut spectral = band(5, 2.0, 3_000.0, 0.0, 1.0, 12.0);
        spectral.push((at(5, Field::Dynamics), 2.0));
        spectral.push((at(5, Field::Threshold), 0.0));
        let mut device = eq(&spectral);
        let declared = device.latency_samples() as usize;
        assert_eq!(declared, frame_at(RESOLUTIONS[0], RATE));
        assert_eq!(peak_of(&mut device), declared);
    }

    /// A tone of `freq` stepping between levels: `(seconds, dBFS)` pieces.
    fn steps(freq: f64, pieces: &[(f64, f64)]) -> Vec<f64> {
        let mut out = Vec::new();
        for (seconds, db) in pieces {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let frames = (seconds * RATE) as usize;
            let amplitude = level::from_db(*db);
            for _ in 0..frames {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * freq * out.len() as f64 / RATE;
                out.push(amplitude * phase.sin());
            }
        }
        out
    }

    /// Band 5 a dynamic bell at 4 kHz: −30 dB threshold, −12 dB range, ratio 100.
    fn dynamic_bell(attack: f64, release: f64) -> Vec<(usize, f64)> {
        let mut settings = band(5, 2.0, 4_000.0, 0.0, 1.0, 12.0);
        settings.extend([
            (at(5, Field::Dynamics), 1.0),
            (at(5, Field::Threshold), -30.0),
            (at(5, Field::Range), -12.0),
            (at(5, Field::Ratio), 100.0),
            (at(5, Field::Attack), attack),
            (at(5, Field::Release), release),
        ]);
        settings
    }

    #[test]
    fn a_dynamic_band_attacks_and_releases_in_the_times_it_is_set() {
        // ⛔ TASK-621's Verify: the attack and release measured. A tone stepping from −40 to −10
        // dBFS asks for the whole range, and back to −40 for none.
        let mut device = eq(&dynamic_bell(50.0, 200.0));
        let input = steps(4_000.0, &[(0.5, -40.0), (1.0, -10.0), (1.5, -40.0)]);
        let mut trace = Vec::new();
        for piece in input.chunks(16) {
            let _ = render_stereo(&mut device, piece, piece, 16);
            let mut offsets = [0.0; BANDS];
            device.chain.offsets(&mut offsets);
            trace.push(offsets[4]);
        }
        let ms_per_step = 16.0 / RATE * 1_000.0;
        let deepest = trace.iter().copied().fold(0.0_f64, f64::min);
        assert!((deepest + 12.0).abs() < 0.05, "the range is {deepest:.3}");
        let rise_from = trace.iter().position(|o| *o < -0.01).expect("it moved");
        let rise_to = trace
            .iter()
            .position(|o| *o < -12.0 * (1.0 - (-1.0f64).exp()))
            .expect("63 %");
        #[allow(clippy::cast_precision_loss)]
        let attack = (rise_to - rise_from) as f64 * ms_per_step;
        assert!(
            (attack - 50.0).abs() < 2.5,
            "attack measured {attack:.2} ms against 50"
        );
        let fall_from = trace.iter().rposition(|o| *o < -11.95).expect("held");
        let fall_to = fall_from
            + trace[fall_from..]
                .iter()
                .position(|o| *o > -12.0 * (-1.0f64).exp())
                .expect("37 %");
        #[allow(clippy::cast_precision_loss)]
        let release = (fall_to - fall_from) as f64 * ms_per_step;
        assert!(
            (release - 200.0).abs() < 10.0,
            "release measured {release:.2} ms against 200"
        );
    }

    #[test]
    fn a_dynamic_band_is_heard_where_its_ear_moves_it() {
        // The audio, not only the number: a loud 4 kHz tone comes out 12 dB down, a quiet one as
        // it went in; and a band keyed from the side chain moves on the KEY's level.
        for (db, cut) in [(-10.0, -12.0), (-45.0, 0.0)] {
            let mut device = eq(&dynamic_bell(1.0, 150.0));
            let input = steps(4_000.0, &[(1.0, db)]);
            let (out, _) = render_stereo(&mut device, &input, &input, 480);
            let change = change_db(&input, &out, 4_000.0);
            assert!(
                (change - cut).abs() < 0.2,
                "at {db} dBFS the band moved {change:.2} dB"
            );
        }
        let mut keyed = dynamic_bell(1.0, 150.0);
        keyed.push((at(5, Field::Key), 1.0));
        let mut device = eq(&keyed);
        let input = steps(4_000.0, &[(1.0, -45.0)]);
        let key = steps(4_000.0, &[(1.0, -6.0)]);
        let mut left = input.clone();
        let mut right = input.clone();
        for ((l, r), k) in left
            .chunks_mut(480)
            .zip(right.chunks_mut(480))
            .zip(key.chunks(480))
        {
            let mut block = Block {
                lanes: [l, r],
                notes: &[],
                context: crate::device::Context::default(),
            };
            device.process_keyed(&mut block, [k, k]);
        }
        let change = change_db(&input, &left, 4_000.0);
        assert!(
            (change + 12.0).abs() < 0.2,
            "a quiet tone under a loud key moved {change:.2} dB"
        );
    }

    #[test]
    fn a_mid_band_keyed_from_the_side_hears_only_the_side() {
        // The opposite-side key: a dynamic band on the mid listens to the side. A loud centred
        // tone (all mid) moves nothing; the same tone loud on one side (half of it side) moves it.
        let mut settings = dynamic_bell(1.0, 150.0);
        settings.push((at(5, Field::Placement), 3.0));
        settings.push((at(5, Field::Key), 2.0));
        let tone = steps(4_000.0, &[(0.3, -6.0)]);
        let silence = vec![0.0; tone.len()];
        let moved = |left: &[f64], right: &[f64]| {
            let mut device = eq(&settings);
            let _ = render_stereo(&mut device, left, right, 480);
            let mut offsets = [0.0; BANDS];
            device.chain.offsets(&mut offsets);
            offsets[4]
        };
        assert!(
            moved(&tone, &tone).abs() < 1e-9,
            "a centred tone moved a band keyed from the side"
        );
        assert!(
            (moved(&tone, &silence) + 12.0).abs() < 0.1,
            "a one-sided tone did not move it"
        );
    }

    #[test]
    fn spectral_dynamics_cuts_the_bins_over_the_threshold_and_leaves_the_rest() {
        // ⛔ TASK-621's Verify: a tone under the threshold untouched, a planted resonance over it
        // cut — inside ONE band, the bell spanning both.
        let mut settings = band(5, 2.0, 2_600.0, 0.0, 0.5, 12.0);
        settings.extend([
            (at(5, Field::Dynamics), 2.0),
            (at(5, Field::Threshold), -30.0),
            (at(5, Field::Range), -12.0),
            (at(5, Field::Ratio), 100.0),
            (at(5, Field::Attack), 1.0),
            (at(5, Field::Release), 50.0),
            (G_SPECTRAL_DENSITY, 100.0),
            (G_DETECTOR_TILT, 0.0),
        ]);
        let mut device = eq(&settings);
        let latency = device.latency_samples() as usize;
        let quiet = sine(2_000.0, level::from_db(-45.0), 96_000, RATE);
        let loud = sine(3_200.0, level::from_db(-12.0), 96_000, RATE);
        let input: Vec<f64> = quiet.iter().zip(&loud).map(|(a, b)| a + b).collect();
        let (out, _) = render_stereo(&mut device, &input, &input, 480);
        let tail = 48_000..96_000;
        let heard = |freq: f64| magnitude_at(&out[tail.clone()], freq, RATE);
        let quiet_change = level::to_db(heard(2_000.0) / level::from_db(-45.0));
        let loud_change = level::to_db(heard(3_200.0) / level::from_db(-12.0));
        assert!(
            quiet_change.abs() < 0.25,
            "the tone under the threshold moved {quiet_change:.3} dB"
        );
        assert!(
            loud_change < -9.0,
            "the resonance over it was cut only {loud_change:.2} dB"
        );
        // ⛔ D3's pin: real gains on the bins — the quiet tone comes out the input delayed by the
        // frames, its phase not turned (a minimum-phase filter built from the gains would turn it).
        let omega = core::f64::consts::TAU * 2_000.0 / RATE;
        let phase = |signal: &[f64]| {
            let (mut re, mut im) = (0.0, 0.0);
            for (n, x) in signal.iter().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let angle = omega * n as f64;
                re += x * angle.cos();
                im -= x * angle.sin();
            }
            im.atan2(re)
        };
        let delayed: Vec<f64> = tail.clone().map(|n| quiet[n - latency]).collect();
        let turned = (phase(&out[tail]) - phase(&delayed)).rem_euclid(core::f64::consts::TAU);
        let turned = turned.min(core::f64::consts::TAU - turned);
        assert!(
            turned < 0.01,
            "the quiet tone's phase turned {turned:.4} rad"
        );
    }

    #[test]
    fn a_band_sits_where_it_is_placed() {
        let probe = 1_000.0;
        let tone = sine(probe, 0.1, 32_768, RATE);
        let silence = vec![0.0; tone.len()];
        let gain = |place: f64, left: &[f64], right: &[f64]| {
            let mut settings = band(5, 2.0, probe, 12.0, 1.0, 12.0);
            settings.push((at(5, Field::Placement), place));
            let mut device = eq(&settings);
            let (l, r) = render_stereo(&mut device, left, right, 128);
            let half = 16_384..32_768;
            (
                level::to_db(magnitude_at(&l[half.clone()], probe, RATE) / 0.1),
                level::to_db(magnitude_at(&r[half], probe, RATE) / 0.1),
            )
        };
        let (l, r) = gain(1.0, &tone, &tone);
        assert!(
            (l - 12.0).abs() < 0.1 && r.abs() < 0.1,
            "left: {l:.2} {r:.2}"
        );
        let (l, r) = gain(2.0, &tone, &tone);
        assert!(
            l.abs() < 0.1 && (r - 12.0).abs() < 0.1,
            "right: {l:.2} {r:.2}"
        );
        // Mid: a centred source lifted on both sides.
        let (l, r) = gain(3.0, &tone, &tone);
        assert!(
            (l - 12.0).abs() < 0.1 && (r - 12.0).abs() < 0.1,
            "mid: {l:.2} {r:.2}"
        );
        // Side: a centred source untouched; one on the left alone has its side half lifted.
        let (l, r) = gain(4.0, &tone, &tone);
        assert!(
            l.abs() < 0.1 && r.abs() < 0.1,
            "side on a centred source: {l:.2} {r:.2}"
        );
        let (l, _) = gain(4.0, &tone, &silence);
        let want = level::to_db(0.5 * (1.0 + level::from_db(12.0)));
        assert!(
            (l - want).abs() < 0.1,
            "side on a left source: {l:.2} against {want:.2}"
        );
    }

    #[test]
    fn solo_plays_the_part_of_the_input_a_band_acts_on() {
        // A bell at 1 kHz solos as a band pass there; a low cut solos as what it removes.
        let mut bell = band(5, 2.0, 1_000.0, -6.0, 2.0, 12.0);
        bell.push((G_SOLO_BAND, 5.0));
        let at_centre = measure_db_at(&mut eq(&bell), 1_000.0, RATE);
        let far = measure_db_at(&mut eq(&bell), 100.0, RATE);
        assert!(
            at_centre.abs() < 0.1,
            "the soloed bell at its centre: {at_centre:.2}"
        );
        assert!(far < -20.0, "the soloed bell far away: {far:.2}");
        let mut cut = band(5, 0.0, 400.0, 0.0, 0.707, 24.0);
        cut.push((G_SOLO_BAND, 5.0));
        let low = measure_db_at(&mut eq(&cut), 50.0, RATE);
        let high = measure_db_at(&mut eq(&cut), 4_000.0, RATE);
        assert!(
            low.abs() < 0.2 && high < -40.0,
            "the soloed cut: {low:.2} low, {high:.2} high"
        );
        let drawn = eq(&cut).curve_db_at(50.0).expect("a curve");
        assert!(
            (drawn - low).abs() < 0.1,
            "the soloed cut draws {drawn:.2} and plays {low:.2}"
        );
    }

    #[test]
    fn the_trigger_solo_plays_what_the_band_listens_to() {
        // Solo on the trigger: a band listening between its own corners plays that range.
        let mut settings = dynamic_bell(1.0, 150.0);
        settings.extend([
            (at(5, Field::Detector), 2.0),
            (at(5, Field::KeyLow), 500.0),
            (at(5, Field::KeyHigh), 2_000.0),
            (G_SOLO_BAND, 5.0),
            (crate::devices::eq::eq_layout::G_SOLO_SOURCE, 1.0),
        ]);
        let inside = measure_db_at(&mut eq(&settings), 1_000.0, RATE);
        let outside = measure_db_at(&mut eq(&settings), 8_000.0, RATE);
        // Between a second-order high pass at 500 Hz and low pass at 2 kHz, an octave from each:
        // 2 × 10·log10(1 + 2⁻⁴) down.
        let want = -20.0 * (1.0 + 0.5f64.powi(4)).log10();
        assert!(
            (inside - want).abs() < 0.05,
            "the trigger's own range: {inside:.3} against {want:.3}"
        );
        assert!(outside < -20.0, "outside it: {outside:.2}");
    }

    #[test]
    fn the_output_pans_inverts_and_decodes_a_mid_side_pair() {
        use crate::devices::eq::eq_layout::{G_INPUT_FORMAT, G_OUTPUT_PAN, G_PAN_MODE, G_POLARITY};
        let tone = sine(1_000.0, 0.25, 9_600, RATE);
        let quiet = vec![0.0; tone.len()];
        // Panned half right: the left at half, the right untouched (a balance never lifts).
        let (l, r) = render_stereo(&mut eq(&[(G_OUTPUT_PAN, 50.0)]), &tone, &tone, 480);
        let (late_l, late_r) = (&l[4_800..], &r[4_800..]);
        assert!((magnitude_at(late_l, 1_000.0, RATE) / 0.25 - 0.5).abs() < 0.01);
        assert!((magnitude_at(late_r, 1_000.0, RATE) / 0.25 - 1.0).abs() < 0.01);
        // Mid/side pan, all the way to the side: a centred source (all mid) is gone.
        let (l, _) = render_stereo(
            &mut eq(&[(G_OUTPUT_PAN, 100.0), (G_PAN_MODE, 1.0)]),
            &tone,
            &tone,
            480,
        );
        assert!(magnitude_at(&l[4_800..], 1_000.0, RATE) < 1e-6);
        // Inverted: every sample turned over.
        let (l, _) = render_stereo(&mut eq(&[(G_POLARITY, 1.0)]), &tone, &tone, 480);
        assert!(l.iter().zip(&tone).all(|(a, b)| (a + b).abs() < 1e-12));
        // A mid/side microphone pair (mid left, side right) decoded: left = M + S, right = M − S.
        let (l, r) = render_stereo(&mut eq(&[(G_INPUT_FORMAT, 1.0)]), &tone, &quiet, 480);
        assert!(l.iter().zip(&tone).all(|(a, b)| (a - b).abs() < 1e-12));
        assert!(r.iter().zip(&tone).all(|(a, b)| (a - b).abs() < 1e-12));
        let (l, r) = render_stereo(&mut eq(&[(G_INPUT_FORMAT, 1.0)]), &quiet, &tone, 480);
        assert!(l.iter().zip(&tone).all(|(a, b)| (a - b).abs() < 1e-12));
        assert!(r.iter().zip(&tone).all(|(a, b)| (a + b).abs() < 1e-12));
    }

    /// ⛔ What the heaviest settings cost, per 480-frame block — printed, never asserted (a shared
    /// machine's timings are not a gate):
    /// `cargo test -p wavelyne-dsp --lib eq_device::tests::print -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement to read, not a gate"]
    fn print_what_the_heaviest_settings_cost() {
        let every = |dynamics: f64, mode: f64, resolution: f64| -> Vec<(usize, f64)> {
            let mut settings = Vec::new();
            for b in 1..=BANDS {
                #[allow(clippy::cast_precision_loss)]
                let freq = 30.0 * 600f64.powf((b - 1) as f64 / 23.0);
                settings.extend(band(b, 2.0, freq, 3.0, 2.0, 96.0));
                settings.push((at(b, Field::Dynamics), dynamics));
                settings.push((at(b, Field::Threshold), -50.0));
            }
            settings.push((G_PHASE_MODE, mode));
            settings.push((G_RESOLUTION, resolution));
            settings
        };
        let (left, right) = crate::testing::host_signal(48_000 * 4);
        for (name, settings) in [
            (
                "24 static bells at 96 dB/oct, zero latency",
                every(0.0, 0.0, 1.0),
            ),
            (
                "24 dynamic bells at 96 dB/oct, zero latency",
                every(1.0, 0.0, 1.0),
            ),
            ("24 dynamic bells, analog match", every(1.0, 1.0, 1.0)),
            ("24 spectral bells, zero latency", every(2.0, 0.0, 1.0)),
            ("24 dynamic bells, linear phase, Low", every(1.0, 2.0, 0.0)),
            (
                "24 dynamic bells, linear phase, Maximum",
                every(1.0, 2.0, 4.0),
            ),
            (
                "24 spectral bells, linear phase, Maximum",
                every(2.0, 2.0, 4.0),
            ),
        ] {
            let mut device = eq(&settings);
            let start = std::time::Instant::now();
            let _ = render_stereo(&mut device, &left, &right, 480);
            #[allow(clippy::cast_precision_loss)]
            let per_block = start.elapsed().as_secs_f64() * 1e6 / (left.len() / 480) as f64;
            println!("{name}: {per_block:.1} µs a 480-frame block (10 ms of audio)");
        }
    }

    #[test]
    fn delta_is_only_what_the_dynamics_change() {
        // A static bell with Delta on: nothing changes dynamically, so nothing is heard.
        let mut settings = band(5, 2.0, 1_000.0, 9.0, 1.0, 12.0);
        settings.push((G_DELTA, 1.0));
        let tone = sine(1_000.0, 0.3, 24_000, RATE);
        let (out, _) = render_stereo(&mut eq(&settings), &tone, &tone, 480);
        assert!(
            out.iter().all(|s| s.abs() < 1e-9),
            "a static band was heard in Delta"
        );
        // A dynamic band cutting 12 dB: Delta is the cut alone.
        settings.extend([
            (at(5, Field::Dynamics), 1.0),
            (at(5, Field::Threshold), -30.0),
            (at(5, Field::Range), -12.0),
            (at(5, Field::Ratio), 100.0),
            (at(5, Field::Attack), 1.0),
        ]);
        let (out, _) = render_stereo(&mut eq(&settings), &tone, &tone, 480);
        let heard = magnitude_at(&out[12_000..], 1_000.0, RATE);
        let lifted = 0.3 * level::from_db(9.0);
        let want = lifted - 0.3 * level::from_db(9.0 - 12.0);
        assert!(
            (heard / want - 1.0).abs() < 0.05,
            "Delta heard {heard:.4} against {want:.4}"
        );
    }

    #[test]
    fn delta_in_linear_phase_is_only_the_movement_too() {
        // ⛔ In linear phase Delta's reference is every band standing still — a dynamic band's own
        // +9 dB included — so what is heard is its 12 dB cut alone. (The first version left the
        // dynamic band out of the reference, and Delta played its +9 dB as well.)
        let mut settings = band(5, 2.0, 1_000.0, 9.0, 1.0, 12.0);
        settings.extend([
            (at(5, Field::Dynamics), 1.0),
            (at(5, Field::Threshold), -30.0),
            (at(5, Field::Range), -12.0),
            (at(5, Field::Ratio), 100.0),
            (at(5, Field::Attack), 1.0),
            (G_DELTA, 1.0),
            (G_PHASE_MODE, 2.0),
            (G_RESOLUTION, 0.0),
        ]);
        let tone = sine(1_000.0, 0.3, 48_000, RATE);
        let (out, _) = render_stereo(&mut eq(&settings), &tone, &tone, 480);
        let heard = magnitude_at(&out[24_000..], 1_000.0, RATE);
        let want = 0.3 * (level::from_db(9.0) - level::from_db(-3.0));
        assert!(
            (heard / want - 1.0).abs() < 0.05,
            "linear Delta heard {heard:.4} against {want:.4}"
        );
    }

    #[test]
    fn a_mix_blends_against_a_dry_that_waits_for_linear_phase() {
        // ⛔ A 50 % mix of a flat linear-phase EQ is the input, delayed: no comb.
        let mut device = eq(&[(G_PHASE_MODE, 2.0), (G_MIX, 50.0)]);
        let latency = device.latency_samples() as usize;
        let (left, right) = crate::testing::host_signal(40_000);
        let (out, _) = render_stereo(&mut device, &left, &right, 480);
        let worst = (latency + 8_192..40_000)
            .fold(0.0_f64, |m, n| m.max((out[n] - left[n - latency]).abs()));
        assert!(
            worst < 1e-9,
            "the half-dry linear output was {worst:e} off the delayed input"
        );
    }

    #[test]
    fn character_colours_a_loud_signal_and_leaves_a_quiet_one() {
        for (character, harmonic) in [(1.0, 3.0), (2.0, 2.0)] {
            // ⚠ At 93.75 Hz, a whole number of cycles in the measurement, so the correlation
            // leaks nothing of its own (at 100 Hz it reads 0.02 dB off with no device at all).
            let quiet =
                measure_db_at_level(&mut eq(&[(G_CHARACTER, character)]), 93.75, RATE, -60.0);
            assert!(
                quiet.abs() < 0.01,
                "character {character} moved a quiet tone {quiet:.4} dB"
            );
            let tone = sine(100.0, 0.9, 48_000, RATE);
            let (out, _) = render_stereo(&mut eq(&[(G_CHARACTER, character)]), &tone, &tone, 480);
            let fundamental = magnitude_at(&out[24_000..], 100.0, RATE);
            let added = magnitude_at(&out[24_000..], 100.0 * harmonic, RATE);
            let db = level::to_db(added / fundamental);
            assert!(
                (-60.0..-20.0).contains(&db),
                "character {character}: harmonic {harmonic} at {db:.1} dB"
            );
        }
    }

    #[test]
    fn gain_scale_and_bell_q_shape_every_bell() {
        let bell = band(5, 2.0, 1_000.0, 12.0, 1.0, 12.0);
        let at_centre =
            |settings: &[(usize, f64)]| eq(settings).curve_db_at(1_000.0).expect("a curve");
        let mut half = bell.clone();
        half.push((G_GAIN_SCALE, 50.0));
        assert!((at_centre(&half) - 6.0).abs() < 1e-6);
        let mut inverted = bell.clone();
        inverted.push((G_GAIN_SCALE, -100.0));
        assert!((at_centre(&inverted) + 12.0).abs() < 1e-6);
        // Proportional Q: a big boost narrower than at a constant Q; wider boosts: wider.
        let beside =
            |settings: &[(usize, f64)]| eq(settings).curve_db_at(1_600.0).expect("a curve");
        let mut proportional = bell.clone();
        proportional.push((G_BELL_Q, 1.0));
        assert!(beside(&proportional) < beside(&bell) - 1.0);
        let mut wider = bell.clone();
        wider.push((G_BELL_Q, 2.0));
        assert!(beside(&wider) > beside(&bell) + 1.0);
        // ⚠ A cut is as it was under wider boosts.
        let cut = band(5, 2.0, 1_000.0, -12.0, 1.0, 12.0);
        let mut wider_cut = cut.clone();
        wider_cut.push((G_BELL_Q, 2.0));
        assert!((beside(&wider_cut) - beside(&cut)).abs() < 1e-9);
    }

    #[test]
    fn the_readings_carry_every_bands_movement() {
        let mut movements = [0.0; BANDS];
        for (band, slot) in movements.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let value = band as f64 * 1.25 - 15.0;
            *slot = value;
        }
        let mut readings = [0.0_f32; READINGS];
        pack_movements(&movements, &mut readings);
        for (band, want) in movements.iter().enumerate() {
            assert!(
                (unpack_movement(&readings, band) - want).abs() < 0.13,
                "band {band}"
            );
        }
        // And a moving band reaches them from the device.
        let mut device = eq(&dynamic_bell(1.0, 150.0));
        let input = steps(4_000.0, &[(0.5, -10.0)]);
        let _ = render_stereo(&mut device, &input, &input, 480);
        let mut out = [0.0_f32; READINGS];
        assert!(device.readings(&mut out));
        assert!((unpack_movement(&out, 4) + 12.0).abs() < 0.2);
    }

    #[test]
    fn the_instance_list_draws_an_eq_from_its_stored_controls() {
        let settings = band(9, 3.0, 5_000.0, -4.0, 0.9, 24.0);
        let device = eq(&settings);
        let mut stored = registry::find("eq").expect("in the roster").defaults();
        for (index, value) in &settings {
            stored[*index] = *value;
        }
        let probes = [100.0, 5_000.0, 15_000.0];
        let drawn = curve_from_params(&stored, &probes, RATE).expect("a curve");
        for (probe, drawn) in probes.iter().zip(drawn) {
            let live = device.curve_db_at(*probe).expect("a curve");
            assert!(
                (drawn - live).abs() < 1e-9,
                "at {probe}: {drawn} against {live}"
            );
        }
        // ⚠ An older project's shorter list draws its stored bands, the rest at their defaults.
        let old = [2.0, 1_000.0, 6.0, 1.0];
        let at_1k = curve_from_params(&old, &[1_000.0], RATE).expect("a curve");
        assert!((at_1k[0] - 6.0).abs() < 1e-6);
    }

    #[test]
    fn auto_gain_is_measured_from_the_curve_rather_than_from_the_knobs() {
        // ⚠ The naive version subtracts the sum of the boosts, which is wrong the moment a cut
        // sits beside a boost.
        let device = eq(&[
            (4, 2.0),
            (5, 200.0),
            (6, 12.0),
            (8, 2.0),
            (9, 6_000.0),
            (10, -3.0),
            (W_AUTO_GAIN, 1.0),
        ]);
        assert!(
            device.auto_gain_db < -0.2,
            "compensation {:.3}",
            device.auto_gain_db
        );
    }

    #[test]
    fn past_24_db_it_is_as_loud_as_its_controls_say() {
        // ⛔⛔ 425.2 (DR5): a trim of −24 with a +12 dB shelf compensated asks for about −35, and
        // plays and draws it.
        let mut device = eq(&[
            (0, 1.0),
            (1, 20_000.0),
            (2, 12.0),
            (3, 0.707),
            (W_AUTO_GAIN, 1.0),
            (W_OUTPUT, -24.0),
        ]);
        let asked = -24.0 + device.auto_gain_db;
        assert!(asked < -34.0, "the controls ask for only {asked:.2} dB");
        let drawn = device.curve_db_at(1_000.0).expect("a curve");
        let measured = measure_db_at(&mut device, 1_000.0, RATE);
        assert!(
            (measured - drawn).abs() < 0.1,
            "drawn {drawn:.2}, measured {measured:.2}"
        );
        assert!(drawn < -21.0, "drawn {drawn:.2}");
    }

    #[test]
    fn a_cut_with_auto_gain_is_lifted_no_more_than_24_db() {
        // ⛔⛔ 425.2 fix review (DR5'): hearing safety.
        for (shape, corner, pass) in [(4.0, 100.0, 29.296_875), (0.0, 5_000.0, 15_000.0)] {
            let mut device = eq(&[(0, shape), (1, corner), (W_AUTO_GAIN, 1.0)]);
            let drawn = device.curve_db_at(pass).expect("a curve");
            let measured = measure_db_at(&mut device, pass, RATE);
            assert!(
                drawn <= 24.05 && measured <= 24.1,
                "{corner}: drawn {drawn:.2}, measured {measured:.2}"
            );
            assert!(drawn > 23.0, "{corner}: no longer compensated: {drawn:.2}");
        }
    }

    #[test]
    fn only_phase_mode_and_resolution_are_kept_off_the_audio_thread() {
        // ⛔ TASK-679D: the two controls that build or let go the linear-phase frames answer no to
        // `param_is_realtime` (the graph builds the EQ fresh when they move); every other moves
        // live. Moved off the thread, the frames follow and the latency is the new frame's.
        let mut device = eq(&[]);
        let kept: Vec<&str> = device
            .spec()
            .params
            .iter()
            .enumerate()
            .filter(|(index, _)| !device.param_is_realtime(*index))
            .map(|(_, param)| param.id)
            .collect();
        assert_eq!(kept, ["phase_mode", "resolution"]);
        for (mode, resolution, latency) in [
            (2.0, 4.0, linear_latency(4, RATE)),
            (2.0, 0.0, linear_latency(0, RATE)),
            (0.0, 0.0, 0),
            (2.0, 1.0, linear_latency(1, RATE)),
        ] {
            device.set_param(G_PHASE_MODE, mode);
            device.set_param(G_RESOLUTION, resolution);
            assert_eq!(device.latency_samples() as usize, latency);
            let tone = sine(1_000.0, 0.25, latency + 9_600, RATE);
            let (out, _) = render_stereo(&mut device, &tone, &tone, 480);
            let late = &out[latency + 4_800..];
            assert!(
                (magnitude_at(late, 1_000.0, RATE) / 0.25 - 1.0).abs() < 1e-3,
                "phase {mode}, resolution {resolution}: a flat EQ moved the tone"
            );
        }
    }

    #[test]
    fn a_spread_frame_is_the_frame_a_hop_later() {
        // ⛔⛔ TASK-636: at the longest Resolutions each frame's work is spread over the hop after
        // it — the frame taken when it is due, its transforms, bands and bins worked a slice at a
        // time — and laid down a hop later. What is heard is what the same EQ heard at once plays,
        // one hop later, TO THE BIT: 24 dynamic bells moving, a static shelf, a mid band, a
        // spectral band and Delta, each in blocks a host hands over (480 and 441) and one frame at a
        // time — the schedule follows the samples, never the blocks.
        let mut settings = Vec::new();
        for b in 1..=24 {
            #[allow(clippy::cast_precision_loss)]
            let freq = 60.0 * 250f64.powf((b - 1) as f64 / 23.0);
            settings.extend(band(b, 2.0, freq, 4.0, 2.0, 48.0));
            settings.push((at(b, Field::Dynamics), 1.0));
            settings.push((at(b, Field::Threshold), -40.0));
            settings.push((at(b, Field::Attack), 2.0));
        }
        settings.extend(band(3, 1.0, 200.0, -3.0, 0.7, 12.0));
        settings.push((at(3, Field::Dynamics), 0.0));
        settings.push((at(7, Field::Placement), 3.0));
        settings.push((at(9, Field::Dynamics), 2.0));
        settings.push((at(9, Field::Threshold), -50.0));
        settings.push((G_PHASE_MODE, 2.0));
        settings.push((G_RESOLUTION, 2.0));
        let (left, right) = crate::testing::host_signal(48_000);
        for (delta, block) in [(0.0, 480), (1.0, 441), (0.0, 1)] {
            let mut with = settings.clone();
            with.push((G_DELTA, delta));
            let mut spread = eq(&with);
            let mut at_once = eq(&with);
            at_once.frames.as_mut().expect("prepared").unspread();
            let frame = linear_frame(2, RATE);
            let hop = frame / 4;
            assert_eq!(spread.latency_samples() as usize, frame + hop);
            let (spread_left, spread_right) = render_stereo(&mut spread, &left, &right, block);
            let (once_left, once_right) = render_stereo(&mut at_once, &left, &right, block);
            let heard = once_left[..left.len() - hop]
                .iter()
                .any(|sample| sample.abs() > 1e-3);
            assert!(heard, "the at-once EQ played nothing to compare against");
            for (spread, once) in [(&spread_left, &once_left), (&spread_right, &once_right)] {
                let apart =
                    (0..left.len() - hop).find(|n| spread[n + hop].to_bits() != once[*n].to_bits());
                assert_eq!(
                    apart, None,
                    "delta {delta}, {block}-frame blocks: the spread frame left the frame at once"
                );
            }
        }
    }
}
