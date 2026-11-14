//! ⛔⛔ **`Wavelyne Saturator`'s modulation** (TASK-641): four step LFOs, two envelope
//! generators, two envelope followers, two MIDI sources and six macros, routed by fifty slots
//! onto any continuous control — a crossover, a band's drive, another slot's amount.
//!
//! ## Once a tick
//!
//! Every source is advanced once a [`TICK`] (32 samples, two-thirds of a millisecond at 48 kHz)
//! on an absolute count, so how a host splits its blocks never moves a source. The levels the
//! followers and the envelopes read are the last tick's — the input's, the side chain's and each
//! band's peak — so everything modulated runs one tick behind what it hears, at every block
//! size alike.
//!
//! ## The matrix
//!
//! A slot adds `amount × source` to its target **in the control's own travel** (a frequency moves
//! in octaves, a level in decibels, as its knob does), and the result is held to the control's
//! range. A slot aimed at another slot's amount moves that amount first — one level deep — and a
//! negative amount is the slot inverted.
//!
//! ⛔ Nothing here draws from a generator that is not the project's: a random step takes its value
//! from `rng::stream(seed, "saturator/lfo<n>")`, reset with the device, so the same render is the
//! same render.

use crate::device::{Context, Expression, NoteMessage, ParamSpec};
use crate::devices::Params;

use super::controls::{
    envelope, follower, lfo, macro_control, midi, slot, target, Target, COUNT, ENVELOPES,
    E_ATTACK, E_CURVE, E_DECAY, E_DELAY, E_HOLD, E_RANGE, E_RELEASE, E_SUSTAIN, E_THRESHOLD,
    E_TRIGGER, FOLLOWERS, F_ATTACK, F_GAIN, F_MODE, F_RELEASE, F_SOURCE, K_POLARITY, K_VALUE,
    LFOS, LFO_SYNC_BEATS, L_BALANCE, L_CURVE, L_MODE, L_OFFSET, L_PHASE, L_RATE, L_SMOOTH,
    L_SNAP, L_STEPS, L_SYNC, MACROS, MAX_BANDS, MIDIS, M_CONTROLLER, M_CURVE, M_KIND, SLOTS,
    S_AMOUNT, S_SOURCE, S_TARGET,
};

/// How many steps an LFO has.
pub(crate) const STEPS: usize = 16;

/// Where each kind of source starts in `controls::SOURCES`.
const FIRST_LFO: usize = 1;
/// The first envelope.
const FIRST_ENVELOPE: usize = FIRST_LFO + LFOS;
/// The first follower.
const FIRST_FOLLOWER: usize = FIRST_ENVELOPE + ENVELOPES;
/// The first MIDI source.
const FIRST_MIDI: usize = FIRST_FOLLOWER + FOLLOWERS;
/// The first macro.
const FIRST_MACRO: usize = FIRST_MIDI + MIDIS;
/// How many sources, Off included.
pub(crate) const SOURCE_COUNT: usize = FIRST_MACRO + MACROS;

/// ⛔ **One step of an LFO**: its value, `-1 ..= 1`, or a fresh random value each time it plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Step {
    /// The value.
    pub(crate) value: f64,
    /// Whether it is drawn anew each pass.
    pub(crate) random: bool,
}

/// ⛔ **The steps an LFO starts with**: a sine in sixteen, so a slot routed before anything is
/// drawn moves the way a producer expects an LFO to.
pub(crate) fn default_steps() -> [[Step; STEPS]; LFOS] {
    let mut steps = [[Step {
        value: 0.0,
        random: false,
    }; STEPS]; LFOS];
    for lane in &mut steps {
        for (index, step) in lane.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let turn = index as f64 / STEPS as f64;
            step.value = (core::f64::consts::TAU * turn).sin();
        }
    }
    steps
}

/// The levels a tick heard: the input's, the side chain's and each band's peak.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Levels {
    /// The input.
    pub(crate) input: f64,
    /// The side chain.
    pub(crate) side: f64,
    /// Each band's input.
    pub(crate) bands: [f64; MAX_BANDS],
}

impl Levels {
    /// The level a selector's position names: Input, Side Chain, Band 1 … Band 6.
    fn at(&self, source: usize) -> f64 {
        match source {
            0 => self.input,
            1 => self.side,
            band => self.bands.get(band - 2).copied().unwrap_or(0.0),
        }
    }
}

/// An envelope generator's stage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    /// Waiting.
    #[default]
    Idle,
    /// The delay before the attack.
    Delay,
    /// Rising.
    Attack,
    /// Held at the top.
    Hold,
    /// Falling to the sustain.
    Decay,
    /// At the sustain while the gate is open.
    Sustain,
    /// Falling to nothing.
    Release,
}

/// One envelope generator.
#[derive(Clone, Copy, Debug, Default)]
struct Generator {
    /// Where it is.
    stage: Stage,
    /// How long it has been there, in seconds.
    time: f64,
    /// Its output.
    value: f64,
    /// Where the release started from.
    from: f64,
    /// Whether its gate is open.
    open: bool,
}

/// ⛔ A segment's progress `p` through a curve: linear at zero, faster to start above, slower
/// below.
fn bend(progress: f64, curve: f64) -> f64 {
    progress
        .clamp(0.0, 1.0)
        .powf((-2.0 * curve.clamp(-1.0, 1.0)).exp2())
}

impl Generator {
    /// Open the gate: start from the delay.
    fn trigger(&mut self) {
        self.open = true;
        self.stage = Stage::Delay;
        self.time = 0.0;
    }

    /// Close it: release from wherever it is.
    fn release(&mut self) {
        self.open = false;
        if self.stage != Stage::Idle {
            self.from = self.value;
            self.stage = Stage::Release;
            self.time = 0.0;
        }
    }

    /// Advance `dt` seconds.
    fn advance(&mut self, dt: f64, times: [f64; 5], sustain: f64, curve: f64) {
        let [delay, attack, hold, decay, release] = times;
        self.time += dt;
        loop {
            let length = match self.stage {
                Stage::Idle | Stage::Sustain => break,
                Stage::Delay => delay,
                Stage::Attack => attack,
                Stage::Hold => hold,
                Stage::Decay => decay,
                Stage::Release => release,
            };
            if self.time < length {
                break;
            }
            self.time -= length;
            self.stage = match self.stage {
                Stage::Delay => Stage::Attack,
                Stage::Attack => Stage::Hold,
                Stage::Hold => Stage::Decay,
                Stage::Decay => Stage::Sustain,
                _ => Stage::Idle,
            };
        }
        let progress = |length: f64| {
            if length > 0.0 {
                self.time / length
            } else {
                1.0
            }
        };
        self.value = match self.stage {
            Stage::Idle | Stage::Delay => {
                if self.stage == Stage::Idle {
                    0.0
                } else {
                    self.value
                }
            }
            Stage::Attack => bend(progress(attack), curve),
            Stage::Hold => 1.0,
            Stage::Decay => 1.0 - (1.0 - sustain) * bend(progress(decay), curve),
            Stage::Sustain => sustain,
            Stage::Release => self.from * (1.0 - bend(progress(release), curve)),
        };
    }
}

/// The MIDI the device has heard.
#[derive(Clone, Copy, Debug)]
struct Midi {
    /// The last note-on's velocity, `0 ..= 1`.
    velocity: f64,
    /// The pitch wheel, `-1 ..= 1`.
    bend: f64,
    /// The mod wheel.
    wheel: f64,
    /// Channel pressure.
    pressure: f64,
    /// Every controller, `0 ..= 1`.
    controllers: [f64; 128],
    /// How many notes are held.
    held: u32,
}

impl Default for Midi {
    fn default() -> Self {
        Self {
            velocity: 0.0,
            bend: 0.0,
            wheel: 0.0,
            pressure: 0.0,
            controllers: [0.0; 128],
            held: 0,
        }
    }
}

/// ⛔ A MIDI source's response, `curve` of [`super::controls::MIDI_CURVES`], on `|x|`.
fn respond(x: f64, curve: usize) -> f64 {
    let magnitude = x.abs().clamp(0.0, 1.0);
    let shaped = match curve {
        1 => ((4.0 * magnitude).exp2() - 1.0) / 15.0,
        2 => 15.0f64.mul_add(magnitude, 1.0).log2() / 4.0,
        3 => magnitude * magnitude,
        4 => magnitude.sqrt(),
        5 => 0.5 - 0.5 * (core::f64::consts::PI * magnitude).cos(),
        _ => magnitude,
    };
    shaped.copysign(x)
}

/// ⛔ A step's glide `t` through its curve, [`super::controls::LFO_CURVES`].
fn glide(t: f64, curve: usize) -> f64 {
    let t = t.clamp(0.0, 1.0);
    match curve {
        1 => t * t,
        2 => t.sqrt(),
        3 => 0.5 - 0.5 * (core::f64::consts::PI * t).cos(),
        _ => t,
    }
}

/// ⛔⛔ **Every source, its state, and the matrix.**
#[derive(Clone, Debug)]
pub(crate) struct Modulation {
    /// The rate.
    rate: f64,
    /// ⛔ The drawn steps (the device's own data, `load_state`).
    pub(crate) steps: [[Step; STEPS]; LFOS],
    /// Each LFO's phase, in turns.
    phase: [f64; LFOS],
    /// The step each LFO last played, for its random draws.
    playing: [usize; LFOS],
    /// Each random step's value now.
    random: [[f64; STEPS]; LFOS],
    /// Each LFO's stream.
    streams: [crate::rng::Stream; LFOS],
    /// The seed the streams were drawn under.
    seed: Option<u64>,
    /// The envelope generators.
    generators: [Generator; ENVELOPES],
    /// The followers' envelopes, slow and fast.
    follow: [(f64, f64); FOLLOWERS],
    /// The MIDI heard.
    midi: Midi,
    /// A note started since the last tick, and whether none was held before it.
    struck: (bool, bool),
    /// ⛔ The levels the last tick heard.
    pub(crate) levels: Levels,
    /// ⛔ Every source's value now, by [`super::controls::SOURCES`]' index.
    pub(crate) values: [f64; SOURCE_COUNT],
    /// Each slot's amount after the slots aimed at it.
    amounts: [f64; SLOTS],
    /// The travel added to each control this tick.
    added: Vec<f64>,
    /// The controls a slot touched this tick.
    touched: [usize; SLOTS],
    /// How many.
    touched_count: usize,
}

impl Default for Modulation {
    fn default() -> Self {
        Self {
            rate: 48_000.0,
            steps: default_steps(),
            phase: [0.0; LFOS],
            playing: [usize::MAX; LFOS],
            random: [[0.0; STEPS]; LFOS],
            streams: core::array::from_fn(|index| stream(0, index)),
            seed: None,
            generators: [Generator::default(); ENVELOPES],
            follow: [(0.0, 0.0); FOLLOWERS],
            midi: Midi::default(),
            struck: (false, false),
            levels: Levels::default(),
            values: [0.0; SOURCE_COUNT],
            amounts: [0.0; SLOTS],
            added: Vec::new(),
            touched: [0; SLOTS],
            touched_count: 0,
        }
    }
}

/// LFO `index`'s stream under `seed`. ⚠ The domain is a fixed string per LFO: nothing allocated.
fn stream(seed: u64, index: usize) -> crate::rng::Stream {
    const DOMAINS: [&str; LFOS] = [
        "saturator/lfo1",
        "saturator/lfo2",
        "saturator/lfo3",
        "saturator/lfo4",
    ];
    crate::rng::stream(seed, DOMAINS[index.min(LFOS - 1)])
}

impl Modulation {
    /// ⛔ Sized for `rate`. Off the audio thread.
    pub(crate) fn prepare(&mut self, rate: f64) {
        self.rate = rate;
        self.added = vec![0.0; COUNT];
        self.reset();
    }

    /// ⛔ Every source back to its start; the MIDI wheels kept (a reset empties buffers, and the
    /// wheel under the producer's thumb has not moved).
    pub(crate) fn reset(&mut self) {
        self.phase = [0.0; LFOS];
        self.playing = [usize::MAX; LFOS];
        self.random = [[0.0; STEPS]; LFOS];
        let seed = self.seed.unwrap_or(0);
        self.streams = core::array::from_fn(|index| stream(seed, index));
        self.generators = [Generator::default(); ENVELOPES];
        self.follow = [(0.0, 0.0); FOLLOWERS];
        self.midi.held = 0;
        self.struck = (false, false);
        self.levels = Levels::default();
        self.values = [0.0; SOURCE_COUNT];
    }

    /// ⛔ **One note message taken in.** The audio thread.
    pub(crate) fn hear(&mut self, message: NoteMessage) {
        match message {
            NoteMessage::On { velocity, .. } => {
                self.struck = (true, self.struck.1 || self.midi.held == 0);
                self.midi.held = self.midi.held.saturating_add(1);
                self.midi.velocity = f64::from(velocity).clamp(0.0, 1.0);
            }
            NoteMessage::Off { .. } => self.midi.held = self.midi.held.saturating_sub(1),
            NoteMessage::AllOff => self.midi.held = 0,
            NoteMessage::Channel(expression) => match expression {
                Expression::Bend { position, .. } if position.is_finite() => {
                    self.midi.bend = f64::from(position).clamp(-1.0, 1.0);
                }
                Expression::Modulation { amount } if amount.is_finite() => {
                    self.midi.wheel = f64::from(amount).clamp(0.0, 1.0);
                }
                Expression::Pressure { amount } if amount.is_finite() => {
                    self.midi.pressure = f64::from(amount).clamp(0.0, 1.0);
                }
                Expression::Controller { controller, value } => {
                    if let Some(slot) = self.midi.controllers.get_mut(usize::from(controller)) {
                        *slot = f64::from(value.min(127)) / 127.0;
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    /// ⛔ **Whether any slot is routed**: a source and an amount. When none is, the device's
    /// controls are its own and nothing here runs.
    pub(crate) fn active(params: &Params) -> bool {
        (0..SLOTS).any(|index| {
            params.index_at(slot(index, S_SOURCE)) != 0
                && params.get(slot(index, S_AMOUNT)).abs() > 1e-9
        })
    }

    /// ⛔⛔ **One tick of every source**: `frames` long, starting `offset` frames into the block
    /// `context` describes. The audio thread: nothing allocated.
    pub(crate) fn advance(
        &mut self,
        params: &Params,
        context: &Context<'_>,
        offset: usize,
        frames: usize,
    ) {
        if self.seed != Some(context.seed) {
            self.seed = Some(context.seed);
            self.streams = core::array::from_fn(|index| stream(context.seed, index));
        }
        #[allow(clippy::cast_precision_loss)]
        let dt = frames as f64 / self.rate;
        let (struck, legato_start) = self.struck;
        self.struck = (false, false);
        // ── The LFOs ─────────────────────────────────────────────────────────────────────────
        for index in 0..LFOS {
            let at = |field| lfo(index, field);
            let offset_mul = params.get(at(L_OFFSET)).clamp(0.5, 2.0);
            let sync = params.index_at(at(L_SYNC)).min(LFO_SYNC_BEATS.len() - 1);
            let mode = params.index_at(at(L_MODE));
            if (mode == 1 && struck) || (mode == 2 && legato_start) {
                self.phase[index] = 0.0;
            }
            let start_phase = params.get(at(L_PHASE)) / 360.0;
            let turn = if sync == 0 {
                self.phase[index] =
                    (self.phase[index] + params.get(at(L_RATE)) * offset_mul * dt).fract();
                self.phase[index]
            } else {
                let cycle = LFO_SYNC_BEATS[sync] / offset_mul;
                if context.rolling && mode == 0 {
                    // ⚠ Locked to the transport: where the bar is decides where the cycle is.
                    let ppq = f64::from(context.ppq.max(1));
                    #[allow(clippy::cast_precision_loss)]
                    let beats = context.playhead_ticks as f64 / ppq
                        + offset as f64 / self.rate * context.tempo_bpm / 60.0;
                    self.phase[index] = (beats / cycle).fract();
                } else {
                    let hz = context.tempo_bpm / 60.0 / cycle;
                    self.phase[index] = (self.phase[index] + hz * dt).fract();
                }
                self.phase[index]
            };
            let value = self.step_value(index, (turn + start_phase).fract(), params);
            self.values[FIRST_LFO + index] = value;
        }
        // ── The envelope generators ──────────────────────────────────────────────────────────
        for index in 0..ENVELOPES {
            let at = |field| envelope(index, field);
            let trigger = params.index_at(at(E_TRIGGER));
            let generator = &mut self.generators[index];
            if trigger == 8 {
                if struck {
                    generator.trigger();
                } else if generator.open && self.midi.held == 0 {
                    generator.release();
                }
            } else {
                let level_db = crate::level::to_db(self.levels.at(trigger));
                let threshold = params.get(at(E_THRESHOLD));
                if !generator.open && level_db > threshold {
                    generator.trigger();
                } else if generator.open && level_db < threshold - params.get(at(E_RANGE)) {
                    generator.release();
                }
            }
            let seconds = |field| params.get(at(field)) / 1_000.0;
            generator.advance(
                dt,
                [
                    seconds(E_DELAY),
                    seconds(E_ATTACK),
                    seconds(E_HOLD),
                    seconds(E_DECAY),
                    seconds(E_RELEASE),
                ],
                params.get(at(E_SUSTAIN)) / 100.0,
                params.get(at(E_CURVE)) / 100.0,
            );
            self.values[FIRST_ENVELOPE + index] = generator.value;
        }
        // ── The followers ────────────────────────────────────────────────────────────────────
        for index in 0..FOLLOWERS {
            let at = |field| follower(index, field);
            let level = self.levels.at(params.index_at(at(F_SOURCE)));
            let attack = params.get(at(F_ATTACK)).max(0.01) / 1_000.0;
            let release = params.get(at(F_RELEASE)).max(0.1) / 1_000.0;
            let follow = |value: f64, attack: f64, release: f64| {
                let time = if level > value { attack } else { release };
                let pole = (-dt / time).exp();
                pole.mul_add(value - level, level)
            };
            let (slow, fast) = self.follow[index];
            let slow = follow(slow, attack, release);
            let fast = follow(fast, attack * 0.1, release * 0.1);
            self.follow[index] = (slow, fast);
            let gain = params.get(at(F_GAIN));
            let value = if params.index_at(at(F_MODE)) == 1 {
                ((crate::level::to_db(fast) - crate::level::to_db(slow)) / 12.0).clamp(0.0, 1.0)
            } else {
                ((crate::level::to_db(slow) + gain + 60.0) / 60.0).clamp(0.0, 1.0)
            };
            self.values[FIRST_FOLLOWER + index] = value;
        }
        // ── MIDI ─────────────────────────────────────────────────────────────────────────────
        for index in 0..MIDIS {
            let at = |field| midi(index, field);
            let raw = match params.index_at(at(M_KIND)) {
                1 => self.midi.bend,
                2 => self.midi.wheel,
                3 => self.midi.pressure,
                4 => self.midi.controllers[params.index_at(at(M_CONTROLLER)).min(127)],
                _ => self.midi.velocity,
            };
            self.values[FIRST_MIDI + index] = respond(raw, params.index_at(at(M_CURVE)));
        }
        // ── The macros ───────────────────────────────────────────────────────────────────────
        for index in 0..MACROS {
            let value = params.get(macro_control(index, K_VALUE)) / 100.0;
            self.values[FIRST_MACRO + index] = if params.on(macro_control(index, K_POLARITY)) {
                value.mul_add(2.0, -1.0)
            } else {
                value
            };
        }
    }

    /// ⛔ LFO `index`'s value at `turn` of its cycle, `-1 ..= 1`.
    fn step_value(&mut self, index: usize, turn: f64, params: &Params) -> f64 {
        let at = |field| lfo(index, field);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = (params.get(at(L_STEPS)).round() as usize).clamp(1, STEPS);
        #[allow(clippy::cast_precision_loss)]
        let position = turn * count as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let step = (position.floor() as usize).min(count - 1);
        let fraction = position - position.floor();
        if step != self.playing[index] {
            self.playing[index] = step;
            if self.steps[index][step].random {
                self.random[index][step] = self.streams[index].bipolar();
            }
        }
        let read = |this: &Self, step: usize| {
            let spec = this.steps[index][step];
            if spec.random {
                this.random[index][step]
            } else {
                spec.value.clamp(-1.0, 1.0)
            }
        };
        let here = read(self, step);
        let smooth = params.get(at(L_SMOOTH)) / 100.0;
        let mut value = if smooth > 0.0 && fraction > 1.0 - smooth {
            let next = read(self, (step + 1) % count);
            let t = (fraction - (1.0 - smooth)) / smooth;
            (next - here).mul_add(glide(t, params.index_at(at(L_CURVE))), here)
        } else {
            here
        };
        if params.on(at(L_SNAP)) {
            value = (value * 24.0).round() / 24.0;
        }
        let balance = params.get(at(L_BALANCE)) / 100.0;
        value.mul_add(1.0 - balance.abs(), balance)
    }

    /// ⛔⛔ **The matrix onto `effective`**: every control at its own value, then each routed
    /// slot's amount times its source added in the target's travel and held to its range. The
    /// audio thread: nothing allocated.
    pub(crate) fn apply(&mut self, params: &Params, specs: &[ParamSpec], effective: &mut [f64]) {
        for (index, value) in effective.iter_mut().enumerate() {
            *value = params.get(index);
        }
        // ── First, slots moving slots' amounts — one level ───────────────────────────────────
        for index in 0..SLOTS {
            self.amounts[index] = params.get(slot(index, S_AMOUNT)) / 100.0;
        }
        for index in 0..SLOTS {
            let source = params.index_at(slot(index, S_SOURCE));
            if source == 0 || source >= SOURCE_COUNT {
                continue;
            }
            if let Target::SlotAmount(other) = target(params.index_at(slot(index, S_TARGET))) {
                let moved = params.get(slot(index, S_AMOUNT)) / 100.0 * self.values[source];
                self.amounts[other] = (self.amounts[other] + moved).clamp(-1.0, 1.0);
            }
        }
        // ── Then every slot onto its control ─────────────────────────────────────────────────
        self.touched_count = 0;
        for index in 0..SLOTS {
            let source = params.index_at(slot(index, S_SOURCE));
            if source == 0 || source >= SOURCE_COUNT {
                continue;
            }
            let Target::Control(control) = target(params.index_at(slot(index, S_TARGET))) else {
                continue;
            };
            let Some(added) = self.added.get_mut(control) else {
                continue;
            };
            if *added == 0.0 && !self.touched[..self.touched_count].contains(&control) {
                self.touched[self.touched_count] = control;
                self.touched_count += 1;
            }
            *added += self.amounts[index] * self.values[source];
        }
        for &control in &self.touched[..self.touched_count] {
            let (Some(spec), Some(added)) = (specs.get(control), self.added.get_mut(control))
            else {
                continue;
            };
            let travel = spec.to_travel(params.get(control)) + *added;
            effective[control] = spec.from_travel(travel);
            *added = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::styles::TICK;
    use super::*;
    use crate::registry;

    /// A saturator's params with `edits` applied.
    fn params(edits: &[(usize, f64)]) -> Params {
        let spec = registry::find("saturator").expect("in the roster");
        let mut params = Params::new(spec);
        for (index, value) in edits {
            params.set(*index, *value);
        }
        params
    }

    #[test]
    fn a_free_lfo_completes_its_cycle_at_its_rate() {
        // ⛔ One hertz is one cycle a second: the default sine of sixteen steps is back where it
        // started after 48 000 samples, and halfway through it is at the other side.
        let p = params(&[(lfo(0, L_RATE), 1.0), (lfo(0, L_SMOOTH), 0.0)]);
        let mut modulation = Modulation::default();
        modulation.prepare(48_000.0);
        let context = Context::default();
        let mut seen = Vec::new();
        for tick in 0..1_500 {
            modulation.advance(&p, &context, tick * TICK, TICK);
            seen.push(modulation.values[FIRST_LFO]);
        }
        // Just past a quarter of the way in, the sine's top step; past three quarters, its
        // bottom one. (Inside the steps, not on their edges.)
        assert!((seen[380] - 1.0).abs() < 0.01, "{}", seen[380]);
        assert!((seen[1_130] + 1.0).abs() < 0.01, "{}", seen[1_130]);
    }

    #[test]
    fn a_synced_lfo_follows_the_transport() {
        // ⛔ A one-bar LFO at 120 bpm is two seconds, and locked to the bar: the playhead half a
        // bar in puts it half a cycle in, whatever ran before.
        let p = params(&[(lfo(0, L_SYNC), 5.0), (lfo(0, L_SMOOTH), 0.0)]);
        let mut modulation = Modulation::default();
        modulation.prepare(48_000.0);
        let context = Context {
            rolling: true,
            playhead_ticks: 960 * 2 + 480,
            ..Context::default()
        };
        modulation.advance(&p, &context, 0, TICK);
        // Two and a half beats of four: step 10 of 16 — the sine's value there.
        let expected = (core::f64::consts::TAU * 10.0 / 16.0).sin();
        assert!((modulation.values[FIRST_LFO] - expected).abs() < 1e-9);
    }

    #[test]
    fn a_random_step_is_the_seeds_and_only_the_seeds() {
        let p = params(&[(lfo(0, L_RATE), 20.0), (lfo(0, L_SMOOTH), 0.0)]);
        let take = |seed: u64| {
            let mut modulation = Modulation::default();
            modulation.prepare(48_000.0);
            for step in &mut modulation.steps[0] {
                step.random = true;
            }
            let context = Context {
                seed,
                ..Context::default()
            };
            (0..400)
                .map(|tick| {
                    modulation.advance(&p, &context, tick * TICK, TICK);
                    modulation.values[FIRST_LFO]
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(take(7), take(7));
        assert_ne!(take(7), take(8));
    }

    #[test]
    fn an_envelope_follows_its_stages_on_a_midi_note() {
        let p = params(&[
            (envelope(0, E_TRIGGER), 8.0),
            (envelope(0, E_ATTACK), 10.0),
            (envelope(0, E_DECAY), 10.0),
            (envelope(0, E_SUSTAIN), 40.0),
            (envelope(0, E_RELEASE), 10.0),
        ]);
        let mut modulation = Modulation::default();
        modulation.prepare(48_000.0);
        let context = Context::default();
        modulation.hear(NoteMessage::on(60, 1.0));
        let mut values = Vec::new();
        for tick in 0..60 {
            if tick == 40 {
                modulation.hear(NoteMessage::off(60));
            }
            modulation.advance(&p, &context, tick * TICK, TICK);
            values.push(modulation.values[FIRST_ENVELOPE]);
        }
        let peak = values.iter().fold(0.0_f64, |a, v| a.max(*v));
        assert!((peak - 1.0).abs() < 0.05, "it peaked at {peak}");
        assert!((values[39] - 0.4).abs() < 1e-9, "sustain {}", values[39]);
        assert!(values[59] < 1e-9, "released to {}", values[59]);
    }

    #[test]
    fn a_follower_reads_its_band() {
        let p = params(&[(follower(0, F_SOURCE), 4.0)]);
        let mut modulation = Modulation::default();
        modulation.prepare(48_000.0);
        let context = Context::default();
        for tick in 0..300 {
            modulation.levels.bands[2] = 0.5;
            modulation.advance(&p, &context, tick * TICK, TICK);
        }
        // −6 dB on a 60 dB scale.
        let expected = (60.0 + crate::level::to_db(0.5)) / 60.0;
        assert!((modulation.values[FIRST_FOLLOWER] - expected).abs() < 0.01);
    }

    #[test]
    fn a_slot_moves_its_target_in_travel_and_a_slot_can_move_a_slot() {
        let spec = registry::find("saturator").expect("in the roster");
        // Macro 1 at full, routed at 50 % onto the first crossover: half its travel up.
        let crossover = super::super::controls::CROSSOVER_1;
        let target_index = super::super::controls::GLOBAL_TARGETS
            .iter()
            .position(|c| *c == crossover)
            .expect("a target");
        #[allow(clippy::cast_precision_loss)]
        let mut p = params(&[
            (macro_control(0, K_VALUE), 100.0),
            (slot(0, S_SOURCE), 11.0),
            (slot(0, S_TARGET), target_index as f64),
            (slot(0, S_AMOUNT), 50.0),
        ]);
        let mut modulation = Modulation::default();
        modulation.prepare(48_000.0);
        let mut effective = vec![0.0; COUNT];
        modulation.advance(&p, &Context::default(), 0, TICK);
        modulation.apply(&p, spec.params, &mut effective);
        let travel = spec.params[crossover].to_travel(spec.params[crossover].default) + 0.5;
        assert!((effective[crossover] - spec.params[crossover].from_travel(travel)).abs() < 1e-9);
        // Slot 2: Macro 2 at full, at −100 %, aimed at slot 1's amount — slot 1 now adds nothing.
        let slot_one_amount = super::super::controls::TARGETS
            .iter()
            .position(|name| *name == "Mod 1 Amount")
            .expect("a target");
        #[allow(clippy::cast_precision_loss)]
        for (index, value) in [
            (macro_control(1, K_VALUE), 100.0),
            (slot(1, S_SOURCE), 12.0),
            (slot(1, S_TARGET), slot_one_amount as f64),
            (slot(1, S_AMOUNT), -50.0),
        ] {
            p.set(index, value);
        }
        modulation.advance(&p, &Context::default(), TICK, TICK);
        modulation.apply(&p, spec.params, &mut effective);
        assert!((effective[crossover] - spec.params[crossover].default).abs() < 1e-6);
    }
}
