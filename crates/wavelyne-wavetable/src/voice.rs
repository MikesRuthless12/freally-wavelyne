//! ⛔⛔ **One voice** — its note, its glide, its envelope, its modulation, and the render of
//! one segment: the sources in dependency order, the routing, the filters and the amp.
//!
//! A voice counts its own samples from its first ([`Voice::age`]) and re-reads everything every
//! [`TICK`] of them; inside a tick every value moves in a straight line ([`Ramp`]). A segment is
//! any run of samples inside one tick, so the engine may cut the stream wherever an event or the
//! host's block falls and the voice sounds the same.

use crate::filter::{self, FilterModel, FilterSettings};
use crate::layers;
use crate::mixer::{FilterRouting, Route};
use crate::modulation::bank::{
    envelope_extras, envelope_times, Bank as ModBank, ModShared, TickIn, VoiceView, FOLLOWED,
};
use crate::modulation::{Envelope, EnvelopeTimes, Matrix, SourceId, MAX_SLOTS};
use crate::noise::{Bank, Random};
use crate::osc::noise::{NoiseFrame, NoisePlayer};
use crate::osc::{KindId, OscFrame, OscKind, Ramp, Start, WarpSlot};
use crate::params::{
    self, core, filter as filter_params, mixer, modulation as mod_params, osc,
    tuning as tuning_params,
};
use crate::table::Wavetable;
use crate::tuning::Tuning;
use crate::unison::{self, pan_gains, Layout, Spread, Stack};
use crate::warp::{Source, Warp};
use crate::{MAX_UNISON, OSCILLATORS, STEAL_FADE_S, TICK};

/// How many sources a voice taps: three oscillators, the sub, the noise, two filters.
pub(crate) const TAPS: usize = 7;
/// The tap of the sub.
const TAP_SUB: usize = 3;
/// The tap of the noise.
const TAP_NOISE: usize = 4;
/// The tap of filter 1 (filter 2 is the next).
const TAP_FILTER: usize = 5;
/// A tap's ring: two ticks, so last tick's samples are still there.
const RING: usize = 2 * TICK;

/// Where a voice is in its life.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Life {
    /// Not sounding.
    Idle,
    /// Its key is down.
    Held,
    /// Its key is up; its release is running.
    Released,
    /// ⛔ Stolen: fading out under the note that took its place.
    Fading {
        /// Samples of the fade left.
        left: u32,
        /// Its whole length.
        length: u32,
    },
}

/// ⛔ What every voice reads, for one block — the engine's state, borrowed.
pub(crate) struct Shared<'a> {
    /// The sample rate.
    pub(crate) rate: f64,
    /// Every control's value.
    pub(crate) params: &'a [f64],
    /// Every control's travel — what modulation moves.
    pub(crate) travels: &'a [f64],
    /// The matrix.
    pub(crate) matrix: &'a Matrix,
    /// Each oscillator's table, as its selector says now.
    pub(crate) tables: [Option<&'a Wavetable>; OSCILLATORS],
    /// The sub's shapes.
    pub(crate) sub_table: Option<&'a Wavetable>,
    /// The noise colours.
    pub(crate) noise: &'a Bank,
    /// The tuning.
    pub(crate) tuning: &'a Tuning,
    /// The channel-wide wheels and pressure.
    pub(crate) globals: Globals,
    /// The oversampling factor the controls ask for.
    pub(crate) factor: usize,
    /// The engine's sample clock at the segment's first sample.
    pub(crate) now: u64,
    /// The tempo, for a tempo-locked LFO.
    pub(crate) tempo_bpm: f64,
    /// ⛔ The engine's side of modulation (TASK-669): the drawings, the sources to work out,
    /// the keyboard and the clocks the mono sources count from.
    pub(crate) modulation: ModShared<'a>,
}

/// ⛔ The channel-wide expression, as it stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Globals {
    /// The pitch wheel, in semitones.
    pub(crate) bend: f64,
    /// Where the wheel is, `-1 ..= 1`.
    pub(crate) bend_position: f64,
    /// The mod wheel.
    pub(crate) mod_wheel: f64,
    /// Channel pressure.
    pub(crate) aftertouch: f64,
}

/// ⛔ The buffers a voice renders a segment through — one set, shared by every voice in turn.
pub(crate) struct Scratch {
    /// Each source's unit-level output, left and right.
    sources: [[[f64; TICK]; 2]; 5],
    /// The two warp slots' source signals.
    taps_in: [[f64; TICK]; 2],
    /// Into filter 1, filter 2, the main path and the direct path, left and right.
    paths: [[[f64; TICK]; 2]; 4],
    /// The two bus sends.
    sends: [[[f64; TICK]; 2]; 2],
    /// The amp's gain a sample.
    amp: [f64; TICK],
    /// The direct path's gain a sample.
    direct: [f64; TICK],
    /// A filter unit's morph type's own copy of its input, left and right (TASK-668).
    morph: [[f64; TICK]; 2],
}

impl Default for Scratch {
    fn default() -> Self {
        Self {
            sources: [[[0.0; TICK]; 2]; 5],
            taps_in: [[0.0; TICK]; 2],
            paths: [[[0.0; TICK]; 2]; 4],
            sends: [[[0.0; TICK]; 2]; 2],
            amp: [0.0; TICK],
            direct: [0.0; TICK],
            morph: [[0.0; TICK]; 2],
        }
    }
}

/// Where the voice's outputs go: the engine's main and two buses, at the segment's offset.
pub(crate) struct Outputs<'a> {
    /// The main path, left and right.
    pub(crate) main: [&'a mut [f64]; 2],
    /// Bus 1.
    pub(crate) bus1: [&'a mut [f64]; 2],
    /// Bus 2.
    pub(crate) bus2: [&'a mut [f64]; 2],
}

/// The devices a voice renders through, borrowed from the engine.
pub(crate) struct Devices<'a> {
    /// Each main oscillator's five kinds.
    pub(crate) kinds: &'a mut [[Box<dyn OscKind>; 5]],
    /// The sub.
    pub(crate) sub: &'a mut crate::osc::wavetable::WavetableOsc,
    /// The noise player.
    pub(crate) noise: &'a mut NoisePlayer,
    /// Each filter unit's models, then each unit's morph's ([`filter::SETS`]).
    pub(crate) filters: &'a mut [Vec<Box<dyn FilterModel>>; filter::SETS],
}

/// A value that moves in a straight line from its last tick's reading to this one's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Glided {
    /// Last tick's reading.
    last: f64,
}

impl Glided {
    /// ⛔ This tick's ramp to `value` — from where it was, or standing at it on the first tick.
    fn to(&mut self, value: f64, first: bool) -> Ramp {
        let origin = if first { value } else { self.last };
        self.last = value;
        Ramp {
            origin,
            step: (value - origin) / TICK as f64,
        }
    }
}

/// One main oscillator, for one tick.
#[derive(Clone, Copy, Debug)]
struct OscTick {
    /// Whether it sounds.
    on: bool,
    /// Its kind.
    kind: KindId,
    /// The kind its voice was started on.
    started: KindId,
    /// Its fundamental, cycles a sample.
    increment: Ramp,
    /// Its position.
    position: Ramp,
    /// Its warp slots.
    warps: [WarpSlot; 2],
    /// Each slot's source.
    sources: [Source; 2],
    /// Its left gain (level and pan).
    left: Ramp,
    /// Its right gain.
    right: Ramp,
    /// Where it goes.
    route: Route,
    /// Its sends.
    sends: [f64; 2],
    /// Its unison.
    layout: Layout,
    /// The settings `layout` was laid out from — re-laid only when they move.
    laid_from: Option<unison::Settings>,
    /// The glided values behind the ramps.
    glides: [Glided; 6],
    /// ⛔ The kind's own controls this tick (TASK-664–666), `params::kinds::blocks_of`'s.
    controls: [Ramp; KIND_CONTROLS],
    /// How many of them the kind reads.
    control_count: usize,
    /// The kind the controls were read for — a kind switched starts its controls where they
    /// stand rather than gliding from another kind's.
    controls_for: Option<KindId>,
    /// The glided values behind them.
    control_glides: [Glided; KIND_CONTROLS],
}

/// The most controls a kind is handed.
const KIND_CONTROLS: usize = params::kinds::MAX_CONTROLS;

impl Default for OscTick {
    fn default() -> Self {
        Self {
            on: false,
            kind: KindId::Wavetable,
            started: KindId::Wavetable,
            increment: Ramp::default(),
            position: Ramp::default(),
            warps: [WarpSlot::default(); 2],
            sources: [Source::Osc1; 2],
            left: Ramp::default(),
            right: Ramp::default(),
            route: Route::Filter1,
            sends: [0.0; 2],
            layout: Layout::default(),
            laid_from: None,
            glides: [Glided::default(); 6],
            controls: [Ramp::default(); KIND_CONTROLS],
            control_count: 0,
            controls_for: None,
            control_glides: [Glided::default(); KIND_CONTROLS],
        }
    }
}

/// The sub or the noise, for one tick.
#[derive(Clone, Copy, Debug, Default)]
struct SourceTick {
    /// Whether it sounds.
    on: bool,
    /// Its rate (the sub's fundamental, the noise's read rate).
    rate: Ramp,
    /// The sub's shape frame, or the noise's colour.
    shape: usize,
    /// Its left gain.
    left: Ramp,
    /// Its right gain.
    right: Ramp,
    /// Where it goes.
    route: Option<Route>,
    /// Its sends.
    sends: [f64; 2],
    /// Whether the noise loops.
    looped: bool,
    /// The glided values behind the ramps.
    glides: [Glided; 3],
}

/// A filter unit, for one tick.
#[derive(Clone, Copy, Debug)]
struct FilterTick {
    /// Whether it filters (off is a wire).
    on: bool,
    /// Which model.
    model: usize,
    /// What it is told.
    settings: FilterSettings,
    /// ⛔ Whether its morph runs this tick (an amount above zero, or ramping down to it).
    morph_live: bool,
    /// The morph type's model.
    morph_model: usize,
    /// What the morph type is told.
    morph_settings: FilterSettings,
    /// How far into the morph type, a sample.
    morph: Ramp,
    /// Its output's left gain.
    left: Ramp,
    /// Its output's right gain.
    right: Ramp,
    /// Its sends.
    sends: [f64; 2],
    /// The glided values behind the ramps.
    glides: [Glided; 3],
}

impl Default for FilterTick {
    fn default() -> Self {
        Self {
            on: false,
            model: 0,
            settings: FilterSettings::default(),
            morph_live: false,
            morph_model: 0,
            morph_settings: FilterSettings::default(),
            morph: Ramp::hold(0.0),
            left: Ramp::hold(1.0),
            right: Ramp::hold(1.0),
            sends: [0.0; 2],
            glides: [Glided::default(); 3],
        }
    }
}

/// ⛔ The glide in progress: from one pitch to another over a length, on a curve.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Glide {
    /// Where it started, in pitch positions.
    pub(crate) from: f64,
    /// Where it is going.
    pub(crate) to: f64,
    /// The voice's age when it started.
    pub(crate) start: u64,
    /// How long it takes, in samples (0: at once).
    pub(crate) length: u64,
    /// Its curve, `-1 ..= 1`.
    pub(crate) curve: f64,
}

/// ⛔ A glide's progress `t` (`0 ..= 1`) bent by `curve`: positive starts fast, negative slow.
#[must_use]
pub(crate) fn glide_shape(t: f64, curve: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let k = 8.0 * curve.clamp(-1.0, 1.0);
    if k.abs() < 1e-6 {
        t
    } else {
        (1.0 - (-k * t).exp()) / (1.0 - (-k).exp())
    }
}

impl Glide {
    /// Where it is at age `age`.
    #[must_use]
    pub(crate) fn at(&self, age: u64) -> f64 {
        if self.length == 0 || age >= self.start + self.length {
            return self.to;
        }
        let t = age.saturating_sub(self.start) as f64 / self.length as f64;
        (self.to - self.from).mul_add(glide_shape(t, self.curve), self.from)
    }
}

/// ⛔ One voice.
#[derive(Clone, Debug)]
pub(crate) struct Voice {
    /// Where it is in its life.
    pub(crate) life: Life,
    /// Its note.
    pub(crate) note: u8,
    /// Its velocity.
    velocity: f64,
    /// The sample rate it plays at.
    rate: f64,
    /// Its own pan (a step's), `-1 ..= 1`.
    place_pan: f64,
    /// Its own fine pitch, in semitones.
    place_fine: f64,
    /// ⛔ When it started, in notes: the oldest has the smallest.
    pub(crate) order: u64,
    /// ⛔ Samples since it started.
    pub(crate) age: u64,
    /// Where it is in its tick.
    tick_pos: usize,
    /// Its glide.
    pub(crate) glide: Glide,
    /// The pitch it sounds at now, in pitch positions.
    pub(crate) pitch: f64,
    /// MPE's Z.
    pressure: f64,
    /// MPE's Y.
    timbre: f64,
    /// MPE's X, in semitones.
    mpe_bend: f64,
    /// ⛔ MPE's X as the voice plays it: [`Self::mpe_bend`] reached over *Bend Smoothing*
    /// (TASK-672).
    bend_now: f64,
    /// ⛔ Which of its five sources sound (a bit each): its note's layers (TASK-672,
    /// [`crate::layers`]).
    pub(crate) mask: u8,
    /// Its seed.
    seed: u64,
    /// Its per-note random value.
    random: f64,
    /// Its alternating value.
    alternate: f64,
    /// Each oscillator's copies' seeded draws.
    unison_random: [[f64; MAX_UNISON]; OSCILLATORS],
    /// The amp envelope.
    pub(crate) envelope: Envelope,
    /// Its times, this tick.
    times: EnvelopeTimes,
    /// The level its release started at — the direct path's gate.
    release_from: f64,
    /// ⛔ Every other modulation source of this voice (TASK-669).
    bank: ModBank,
    /// Each matrix slot's slew.
    slew: [f64; MAX_SLOTS],
    /// The oscillators, this tick.
    osc: [OscTick; OSCILLATORS],
    /// The sub, this tick.
    sub: SourceTick,
    /// The noise, this tick.
    noise: SourceTick,
    /// The filters, this tick.
    filters: [FilterTick; 2],
    /// Series or parallel.
    routing: FilterRouting,
    /// The direct path's level.
    direct_level: f64,
    /// Whether the direct path rides the amp envelope.
    direct_envelope: bool,
    /// The velocity's share of the level.
    velocity_gain: f64,
    /// The matrix's offsets, per destination.
    offsets: [f64; MAX_SLOTS],
    /// Each destination's modulated value.
    resolved: [f64; MAX_SLOTS],
    /// The taps' rings.
    taps: [[f64; RING]; TAPS],
    /// The oscillators in the order they render this tick.
    order_this_tick: [usize; OSCILLATORS],
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            life: Life::Idle,
            note: 0,
            velocity: 0.0,
            rate: 48_000.0,
            place_pan: 0.0,
            place_fine: 0.0,
            order: 0,
            age: 0,
            tick_pos: 0,
            glide: Glide::default(),
            pitch: 60.0,
            pressure: 0.0,
            timbre: 0.0,
            mpe_bend: 0.0,
            bend_now: 0.0,
            mask: crate::layers::ALL,
            seed: 0,
            random: 0.0,
            alternate: 1.0,
            unison_random: [[0.0; MAX_UNISON]; OSCILLATORS],
            envelope: Envelope::default(),
            times: EnvelopeTimes::default(),
            release_from: 1.0,
            bank: ModBank::default(),
            slew: [0.0; MAX_SLOTS],
            osc: [OscTick::default(); OSCILLATORS],
            sub: SourceTick::default(),
            noise: SourceTick::default(),
            filters: [FilterTick::default(); 2],
            routing: FilterRouting::Parallel,
            direct_level: 1.0,
            direct_envelope: true,
            velocity_gain: 1.0,
            offsets: [0.0; MAX_SLOTS],
            resolved: [0.0; MAX_SLOTS],
            taps: [[0.0; RING]; TAPS],
            order_this_tick: [0, 1, 2],
        }
    }
}

/// What a voice is started with.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Strike {
    /// The note.
    pub(crate) note: u8,
    /// Its velocity.
    pub(crate) velocity: f64,
    /// Its own pan.
    pub(crate) pan: f64,
    /// Its own fine pitch, in semitones.
    pub(crate) fine: f64,
    /// When, in notes.
    pub(crate) order: u64,
    /// Its seed.
    pub(crate) seed: u64,
    /// `+1` or `-1`, alternating.
    pub(crate) alternate: f64,
    /// The glide it starts on.
    pub(crate) glide: Glide,
}

/// A control's value: its modulated value if the matrix moves it, else its own.
#[inline]
fn value_of(index: usize, shared: &Shared<'_>, resolved: &[f64; MAX_SLOTS]) -> f64 {
    match shared.matrix.target_of(index) {
        Some(at) => resolved[at],
        None => shared.params.get(index).copied().unwrap_or(0.0),
    }
}

/// A selector's index, from its value.
#[inline]
fn choice(value: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = value.round().max(0.0) as usize;
    index
}

impl Voice {
    /// ⛔ **Start the voice** on a fresh slot.
    pub(crate) fn strike(
        &mut self,
        strike: &Strike,
        devices: &mut Devices<'_>,
        slot: usize,
        shared: &Shared<'_>,
    ) {
        self.life = Life::Held;
        self.note = strike.note;
        self.velocity = strike.velocity;
        self.rate = shared.rate;
        self.place_pan = strike.pan;
        self.place_fine = strike.fine;
        self.order = strike.order;
        self.age = 0;
        self.tick_pos = 0;
        self.glide = strike.glide;
        self.pitch = strike.glide.at(0);
        self.pressure = 0.0;
        self.timbre = 0.0;
        self.mpe_bend = 0.0;
        self.bend_now = 0.0;
        self.mask = crate::layers::ALL;
        self.seed = strike.seed;
        let mut draw = Random::new(strike.seed);
        self.random = draw.bipolar();
        self.alternate = strike.alternate;
        for copies in &mut self.unison_random {
            for value in copies.iter_mut() {
                *value = draw.bipolar();
            }
        }
        // ⚠ After the draws above, so they stay what they were.
        self.bank.strike(&mut draw, strike.order, strike.seed);
        self.taps = [[0.0; RING]; TAPS];
        self.envelope.stop();
        self.envelope.trigger();
        self.release_from = 1.0;
        for oscillator in 0..OSCILLATORS {
            let kind = KindId::from_index(choice(shared.params[osc::index(oscillator, osc::KIND)]));
            self.osc[oscillator].started = kind;
            self.start_oscillator(oscillator, kind, true, devices, slot, shared);
        }
        let sub_phase = shared.params[osc::sub(osc::SUB_PHASE)] / 360.0;
        devices.sub.start(
            slot,
            &Start {
                restart: true,
                phase: sub_phase,
                random_phase: 0.0,
                seed: strike.seed,
                note: strike.note,
                velocity: strike.velocity,
            },
        );
        devices.noise.start(
            slot,
            shared.params[osc::noise(osc::NOISE_START)] / 100.0,
            shared.params[osc::noise(osc::NOISE_RANDOM_START)] / 100.0,
            strike.seed,
        );
        for unit in devices.filters.iter_mut() {
            for model in unit.iter_mut() {
                model.reset_voice(slot);
            }
        }
    }

    /// Start (or carry on) one main oscillator's kind for this voice.
    fn start_oscillator(
        &self,
        oscillator: usize,
        kind: KindId,
        fresh: bool,
        devices: &mut Devices<'_>,
        slot: usize,
        shared: &Shared<'_>,
    ) {
        let free = choice(shared.params[osc::index(oscillator, osc::PHASE_MODE)]) == 1;
        let start = Start {
            restart: fresh && !free,
            phase: shared.params[osc::index(oscillator, osc::PHASE)] / 360.0,
            random_phase: shared.params[osc::index(oscillator, osc::RANDOM_PHASE)] / 100.0,
            seed: self.seed ^ (oscillator as u64 + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93),
            note: self.note,
            velocity: self.velocity,
        };
        if let Some(kinds) = devices.kinds.get_mut(oscillator) {
            kinds[kind as usize].start(slot, &start);
        }
    }

    /// ⛔ **A new note on a sounding voice** (mono and legato): the note and its glide, the
    /// envelope retriggered or not; the oscillators run on.
    pub(crate) fn renote(&mut self, note: u8, velocity: f64, glide: Glide, retrigger: bool) {
        self.note = note;
        self.velocity = velocity;
        self.glide = Glide {
            start: self.age,
            ..glide
        };
        // ⚠ Each envelope's *Retrigger* has the last word (TASK-669).
        if self.bank.renote(retrigger, self.age) {
            self.envelope.trigger();
            self.release_from = 1.0;
        }
        self.life = Life::Held;
    }

    /// ⛔ Let the key go.
    pub(crate) fn release(&mut self, scale: f64) {
        let rate = self.rate;
        if self.life == Life::Held {
            self.life = Life::Released;
            self.release_from = self.envelope.level().max(1e-6);
            self.envelope.release(scale);
            self.envelope.set_times(&self.times, rate);
            self.bank.release(scale, self.age, rate);
        }
    }

    /// ⛔ Stolen: fade out over [`STEAL_FADE_S`].
    pub(crate) fn steal(&mut self, rate: f64) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let length = (STEAL_FADE_S * rate).round().max(1.0) as u32;
        self.life = Life::Fading {
            left: length,
            length,
        };
    }

    /// Whether it sounds.
    pub(crate) fn is_active(&self) -> bool {
        self.life != Life::Idle
    }

    /// Whether it counts against the voice limit.
    pub(crate) fn counts(&self) -> bool {
        matches!(self.life, Life::Held | Life::Released)
    }

    /// ⛔ **What a face shows of this voice** (TASK-674), as its last tick left it: each
    /// oscillator's position (`None` while it is off), the four envelopes' levels and the ten
    /// LFOs' values (`None` for what does not run — see [`crate::modulation::bank`]), each
    /// filter's cutoff as it filtered (`None` while it is off). Reads, nothing more.
    pub(crate) fn glance(&self, uses: &crate::modulation::matrix::Uses) -> crate::engine::Glance {
        let (rest, lfos) = self.bank.glance(uses);
        crate::engine::Glance {
            voices: 0,
            note: Some(self.note),
            positions: std::array::from_fn(|n| {
                self.osc[n].on.then_some(self.osc[n].position.origin)
            }),
            envelopes: [Some(self.envelope.level()), rest[0], rest[1], rest[2]],
            lfos,
            cutoffs: std::array::from_fn(|n| {
                self.filters[n]
                    .on
                    .then_some(self.filters[n].settings.cutoff)
            }),
        }
    }

    /// Per-note expression for the voice's note.
    pub(crate) fn express(
        &mut self,
        pressure: Option<f64>,
        timbre: Option<f64>,
        bend: Option<f64>,
    ) {
        if let Some(value) = pressure.filter(|v| v.is_finite()) {
            self.pressure = value.clamp(0.0, 1.0);
        }
        if let Some(value) = timbre.filter(|v| v.is_finite()) {
            self.timbre = value.clamp(-1.0, 1.0);
        }
        if let Some(value) = bend.filter(|v| v.is_finite()) {
            self.mpe_bend = value.clamp(-96.0, 96.0);
        }
    }

    /// Its modulation bank (the tests' window).
    #[cfg(test)]
    pub(crate) const fn bank(&self) -> &ModBank {
        &self.bank
    }

    /// ⛔ The voice's own values as its sources read them this tick.
    fn view(&self, shared: &Shared<'_>) -> VoiceView {
        VoiceView {
            velocity: self.velocity,
            note: f64::from(self.note) / 127.0,
            pressure: self.pressure,
            timbre: self.timbre,
            mpe_bend: (self.mpe_bend / 48.0).clamp(-1.0, 1.0),
            random: self.random,
            alternate: self.alternate,
            mod_wheel: shared.globals.mod_wheel,
            aftertouch: shared.globals.aftertouch,
            pitch_wheel: shared.globals.bend_position,
            envelope: self.envelope.level(),
        }
    }

    /// ⛔ Each of the voice's own signals the matrix follows: the mean of its size over the
    /// last tick, from its tap's ring.
    fn follow(&mut self, shared: &Shared<'_>) {
        let uses = shared.modulation.uses;
        if !uses.any(SourceId::FOLLOW_OSC1, FOLLOWED as u16) {
            return;
        }
        let span = (self.age.min(TICK as u64)) as usize;
        for tap in 0..FOLLOWED.min(TAPS) {
            if !uses.has(SourceId(SourceId::FOLLOW_OSC1.0 + tap as u16)) {
                continue;
            }
            let mut sum = 0.0;
            for back in 1..=span {
                let at = ((self.age - back as u64) % RING as u64) as usize;
                sum += self.taps[tap][at].abs();
            }
            let mean = if span > 0 { sum / span as f64 } else { 0.0 };
            self.bank.follow(tap, mean, shared.rate);
        }
    }

    /// ⛔⛔ **The control tick**: modulation read, every value resolved, every ramp set.
    #[allow(clippy::too_many_lines)]
    fn tick(&mut self, shared: &Shared<'_>, devices: &mut Devices<'_>, slot: usize) {
        let first = self.age == 0;
        let rate = shared.rate;
        let params = shared.params;
        let p = |index: usize| params.get(index).copied().unwrap_or(0.0);

        // ⛔ Every source (TASK-669), from the controls as this voice last resolved them.
        self.follow(shared);
        let view = self.view(shared);
        {
            let resolved = self.resolved;
            let prev = |index: usize| {
                if first {
                    p(index)
                } else {
                    value_of(index, shared, &resolved)
                }
            };
            let input = TickIn {
                rate,
                now: shared.now,
                age: self.age,
                tempo: shared.tempo_bpm,
                pitch: self.glide.at(self.age),
                first,
                view,
                shared: &shared.modulation,
            };
            self.bank.tick(&input, &prev);
        }

        // The matrix, and every destination resolved.
        let bank = &self.bank;
        shared.matrix.run(
            &mut self.offsets,
            &mut self.slew,
            first,
            TICK as f64 / rate,
            |source| bank.value(source, &view, &shared.modulation),
        );
        for (at, destination) in shared.matrix.destinations().iter().enumerate() {
            let index = usize::from(*destination);
            if let (Some(param), Some(travel)) =
                (params::PARAMS.get(index), shared.travels.get(index))
            {
                self.resolved[at] = param.with_travel_offset(*travel, self.offsets[at]);
            }
        }
        let resolved = self.resolved;
        let v = |index: usize| value_of(index, shared, &resolved);

        // The four envelopes.
        let variation = self.bank.variation();
        // ⚠ Envelopes 2–4 run only while something reads them (TASK-675's budget).
        let uses = shared.modulation.uses;
        #[allow(clippy::cast_possible_truncation)]
        let active: [bool; 4] = std::array::from_fn(|n| n == 0 || uses.has(SourceId(n as u16 + 1)));
        let all: [EnvelopeTimes; 4] = std::array::from_fn(|n| {
            if active[n] {
                envelope_times(n, &v, shared.tempo_bpm, variation[3])
            } else {
                EnvelopeTimes::default()
            }
        });
        let extras: [(f64, usize); 4] =
            std::array::from_fn(|n| envelope_extras(n, &v, self.velocity));
        self.times = all[0];
        self.envelope.set_times(&self.times, rate);
        self.bank.set_envelopes(
            &all,
            extras.map(|(scale, _)| scale),
            extras.map(|(_, retrigger)| retrigger),
            [active[1], active[2], active[3]],
            rate,
        );
        // ⛔ The voice's own seeded variation: its pan, its tuning, its cutoffs.
        let place_pan =
            v(mod_params::index(mod_params::VOICE_PAN)) / 100.0 * variation[0] + self.place_pan;
        let place_fine =
            v(mod_params::index(mod_params::VOICE_DETUNE)) / 100.0 * variation[1] + self.place_fine;
        let cutoff_scale =
            (2.0 * v(mod_params::index(mod_params::VOICE_CUTOFF)) / 100.0 * variation[2]).exp2();
        let velocity_amount = p(core::VELOCITY) / 100.0;
        self.velocity_gain = velocity_amount.mul_add(self.velocity - 1.0, 1.0);

        // The pitch, and a note's own bend reached over the smoothing (TASK-672).
        self.pitch = self.glide.at(self.age);
        let smoothing = p(tuning_params::index(tuning_params::BEND_SMOOTHING)) / 1_000.0;
        self.bend_now = if first || smoothing <= 0.0 {
            self.mpe_bend
        } else {
            let keep = (-(TICK as f64) / (smoothing * rate)).exp();
            (self.bend_now - self.mpe_bend).mul_add(keep, self.mpe_bend)
        };
        let bend = shared.globals.bend + self.bend_now;

        for oscillator in 0..OSCILLATORS {
            let at = |field: usize| osc::index(oscillator, field);
            // ⛔ TASK-672: its layer — whether its note's zone has it, its transpose and level.
            let (layer_shift, layer_gain) = layers::shape(params, oscillator);
            let tick = &mut self.osc[oscillator];
            tick.on = p(at(osc::ON)) >= 0.5 && self.mask & (1 << oscillator) != 0;
            let kind = KindId::from_index(choice(p(at(osc::KIND))));
            tick.kind = kind;
            let key = if p(at(osc::KEY_TRACK)) >= 0.5 {
                self.pitch
            } else {
                shared.tuning.note_target(60)
            };
            let semi = p(at(osc::SEMI));
            let interval = match choice(p(at(osc::PITCH_MODE))) {
                1 => {
                    let harmonic = if semi >= 0.0 {
                        semi + 1.0
                    } else {
                        1.0 / (1.0 - semi)
                    };
                    12.0 * harmonic.log2()
                }
                // ⛔ TASK-672: the scale's own steps.
                2 => shared.tuning.steps(self.note, semi),
                _ => semi,
            } + layer_shift;
            let bent = if p(at(osc::BEND_TRACK)) >= 0.5 {
                bend
            } else {
                0.0
            };
            let pitch = key
                + 12.0 * p(at(osc::OCTAVE))
                + interval
                + v(at(osc::COARSE))
                + v(at(osc::FINE)) / 100.0
                + bent
                + place_fine;
            let increment = shared.tuning.hz_of(pitch) / rate;
            tick.increment = tick.glides[0].to(increment, first);
            tick.position = tick.glides[1].to(v(at(osc::POSITION)) / 100.0, first);
            for (warp_slot, (kind_field, amount_field, source_field)) in [
                (osc::WARP1, osc::WARP1_AMOUNT, osc::WARP1_SOURCE),
                (osc::WARP2, osc::WARP2_AMOUNT, osc::WARP2_SOURCE),
            ]
            .into_iter()
            .enumerate()
            {
                tick.warps[warp_slot] = WarpSlot {
                    warp: Warp::from_index(choice(p(at(kind_field)))),
                    amount: tick.glides[2 + warp_slot].to(v(at(amount_field)) / 100.0, first),
                };
                tick.sources[warp_slot] = Source::from_index(choice(p(at(source_field))));
            }
            let level = v(at(osc::LEVEL)) / 100.0 * layer_gain;
            let (gl, gr) = pan_gains(v(at(osc::PAN)) / 100.0 + place_pan);
            tick.left = tick.glides[4].to(level * gl, first);
            tick.right = tick.glides[5].to(level * gr, first);
            tick.route = Route::from_index(choice(p(at(osc::ROUTE))));
            tick.sends = [v(at(osc::BUS1)) / 100.0, v(at(osc::BUS2)) / 100.0];
            let settings = unison::Settings {
                copies: choice(p(at(osc::UNISON))),
                detune: v(at(osc::DETUNE)) / 100.0,
                blend: v(at(osc::BLEND)) / 100.0,
                width: v(at(osc::WIDTH)) / 100.0,
                spread: Spread::from_index(choice(p(at(osc::SPREAD)))),
                stack: Stack::from_index(choice(p(at(osc::STACK)))),
                position_spread: v(at(osc::POSITION_SPREAD)) / 100.0,
                warp_spread: v(at(osc::WARP_SPREAD)) / 100.0,
            };
            if first || tick.laid_from != Some(settings) {
                tick.layout = Layout::new(&settings, &self.unison_random[oscillator]);
                tick.laid_from = Some(settings);
            }
            // ⚠ A kind switched under a sounding voice starts where the old one was.
            if kind != tick.started {
                tick.started = kind;
                let free = choice(p(at(osc::PHASE_MODE))) == 1;
                let start = Start {
                    restart: !free,
                    phase: p(at(osc::PHASE)) / 360.0,
                    random_phase: p(at(osc::RANDOM_PHASE)) / 100.0,
                    seed: self.seed ^ (oscillator as u64 + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93),
                    note: self.note,
                    velocity: self.velocity,
                };
                if let Some(kinds) = devices.kinds.get_mut(oscillator) {
                    kinds[kind as usize].start(slot, &start);
                }
            }
            // ⛔ The kind's own controls (TASK-664–666), per voice, the matrix included: each
            // continuous one glides across the tick as every other value does; a selector or a
            // switch holds still. ⚠ A kind just switched to starts its controls where they stand.
            let fresh = first || tick.controls_for != Some(kind) || tick.control_count == 0;
            tick.controls_for = Some(kind);
            let mut count = 0;
            if tick.on {
                for block in params::kinds::blocks_of(kind) {
                    let fields = block.params().len() / OSCILLATORS;
                    let start = params::base(*block) + oscillator * fields;
                    for field in 0..fields {
                        if count == KIND_CONTROLS {
                            break;
                        }
                        let index = start + field;
                        let glides = params::PARAMS
                            .get(index)
                            .is_some_and(|param| param.modulatable);
                        tick.controls[count] = if glides {
                            tick.control_glides[count].to(v(index), fresh)
                        } else {
                            Ramp::hold(p(index))
                        };
                        count += 1;
                    }
                }
            }
            tick.control_count = count;
        }
        self.order_this_tick = render_order(&self.osc);

        // The sub.
        {
            let sub = |field: usize| osc::sub(field);
            let (layer_shift, layer_gain) = layers::shape(params, layers::SUB);
            let pitch = self.pitch
                + 12.0 * p(sub(osc::SUB_OCTAVE))
                + v(sub(osc::SUB_COARSE))
                + bend
                + place_fine
                + layer_shift;
            let tick = &mut self.sub;
            tick.on = p(sub(osc::SUB_ON)) >= 0.5 && self.mask & (1 << layers::SUB) != 0;
            tick.shape = choice(p(sub(osc::SUB_SHAPE)));
            tick.rate = tick.glides[0].to(shared.tuning.hz_of(pitch) / rate, first);
            let level = v(sub(osc::SUB_LEVEL)) / 100.0 * layer_gain;
            let (gl, gr) = pan_gains(v(sub(osc::SUB_PAN)) / 100.0 + place_pan);
            tick.left = tick.glides[1].to(level * gl, first);
            tick.right = tick.glides[2].to(level * gr, first);
            tick.route = Some(Route::from_index(choice(p(sub(osc::SUB_ROUTE)))));
            tick.sends = [v(sub(osc::SUB_BUS1)) / 100.0, v(sub(osc::SUB_BUS2)) / 100.0];
        }

        // The noise.
        {
            let noise = |field: usize| osc::noise(field);
            let track = if p(noise(osc::NOISE_KEY_TRACK)) >= 0.5 {
                self.pitch - 60.0
            } else {
                0.0
            };
            let speed = ((v(noise(osc::NOISE_PITCH)) + track) / 12.0).exp2() * 48_000.0 / rate;
            let (_, layer_gain) = layers::shape(params, layers::NOISE);
            let tick = &mut self.noise;
            tick.on = p(noise(osc::NOISE_ON)) >= 0.5 && self.mask & (1 << layers::NOISE) != 0;
            tick.shape = choice(p(noise(osc::NOISE_TYPE)));
            tick.looped = choice(p(noise(osc::NOISE_LOOP))) == 1;
            tick.rate = tick.glides[0].to(speed, first);
            let level = v(noise(osc::NOISE_LEVEL)) / 100.0 * layer_gain;
            let (gl, gr) = pan_gains(v(noise(osc::NOISE_PAN)) / 100.0 + place_pan);
            tick.left = tick.glides[1].to(level * gl, first);
            tick.right = tick.glides[2].to(level * gr, first);
            tick.route = Some(Route::from_index(choice(p(noise(osc::NOISE_ROUTE)))));
            tick.sends = [
                v(noise(osc::NOISE_BUS1)) / 100.0,
                v(noise(osc::NOISE_BUS2)) / 100.0,
            ];
        }

        // The filters and the mixer.
        self.routing = FilterRouting::from_index(choice(p(mixer::index(mixer::FILTER_ROUTING))));
        for unit in 0..2 {
            let at = |field: usize| filter_params::index(unit, field);
            let kind = filter::type_at(choice(p(at(filter_params::TYPE))));
            let track = v(at(filter_params::KEY_TRACK)) / 100.0;
            let cutoff = v(at(filter_params::CUTOFF))
                * ((self.pitch - 60.0) * track / 12.0).exp2()
                * cutoff_scale;
            let (level, pan, bus1, bus2) = if unit == 0 {
                (
                    mixer::FILTER1_LEVEL,
                    mixer::FILTER1_PAN,
                    mixer::FILTER1_BUS1,
                    mixer::FILTER1_BUS2,
                )
            } else {
                (
                    mixer::FILTER2_LEVEL,
                    mixer::FILTER2_PAN,
                    mixer::FILTER2_BUS1,
                    mixer::FILTER2_BUS2,
                )
            };
            let gain = v(mixer::index(level)) / 100.0;
            let (gl, gr) = pan_gains(v(mixer::index(pan)) / 100.0);
            let morph_kind = filter::type_at(choice(p(at(filter_params::MORPH_TYPE))));
            let morph_amount = (v(at(filter_params::MORPH)) / 100.0).clamp(0.0, 1.0);
            let tick = &mut self.filters[unit];
            let was_on = tick.on;
            let was_model = tick.model;
            let was_morphing = tick.morph_live;
            let was_morph_model = tick.morph_model;
            tick.on = p(at(filter_params::ON)) >= 0.5;
            tick.model = kind.model;
            tick.settings = FilterSettings {
                mode: kind.mode,
                cutoff,
                resonance: v(at(filter_params::RESONANCE)) / 100.0,
                drive: v(at(filter_params::DRIVE)) / 100.0,
                mix: v(at(filter_params::MIX)) / 100.0,
                rate,
                shape: v(at(filter_params::SHAPE)) / 100.0,
                stereo: v(at(filter_params::STEREO)),
                clean: p(at(filter_params::CLEAN)) >= 0.5,
            };
            // ⚠ The morph runs while its amount is above zero or still ramping down to it.
            tick.morph = tick.glides[2].to(morph_amount, first);
            tick.morph_live = tick.on && (tick.morph.origin > 0.0 || morph_amount > 0.0);
            tick.morph_model = morph_kind.model;
            tick.morph_settings = FilterSettings {
                mode: morph_kind.mode,
                ..tick.settings
            };
            // ⛔ A model that starts (or comes back) under a sounding voice starts empty, so
            // nothing left in it from earlier in the note bursts out.
            if !first && tick.on && (!was_on || was_model != tick.model) {
                if let Some(model) = devices.filters[unit].get_mut(tick.model) {
                    model.reset_voice(slot);
                }
            }
            if !first && tick.morph_live && (!was_morphing || was_morph_model != tick.morph_model) {
                if let Some(model) = devices.filters[unit + 2].get_mut(tick.morph_model) {
                    model.reset_voice(slot);
                }
            }
            tick.left = tick.glides[0].to(gain * gl, first);
            tick.right = tick.glides[1].to(gain * gr, first);
            tick.sends = [v(mixer::index(bus1)) / 100.0, v(mixer::index(bus2)) / 100.0];
        }
        self.direct_level = v(mixer::index(mixer::DIRECT_LEVEL)) / 100.0;
        self.direct_envelope = p(mixer::index(mixer::DIRECT_ENVELOPE)) >= 0.5;
    }

    /// ⛔⛔ **Render `frames` samples into `out`**, cutting at the voice's own ticks. The
    /// audio thread.
    pub(crate) fn render(
        &mut self,
        frames: usize,
        shared: &Shared<'_>,
        devices: &mut Devices<'_>,
        scratch: &mut Scratch,
        out: &mut Outputs<'_>,
        slot: usize,
    ) {
        let mut done = 0;
        while done < frames && self.is_active() {
            if self.tick_pos == 0 {
                let now = Shared {
                    now: shared.now + done as u64,
                    ..*shared
                };
                self.tick(&now, devices, slot);
            }
            let take = (frames - done).min(TICK - self.tick_pos);
            self.segment(take, shared, devices, scratch, out, done, slot);
            done += take;
        }
    }

    /// The source a warp slot reads, as a tap index, or `None` for the oscillator itself.
    fn tap_of(source: Source) -> Option<usize> {
        match source {
            Source::Osc1 => Some(0),
            Source::Osc2 => Some(1),
            Source::Osc3 => Some(2),
            Source::Sub => Some(TAP_SUB),
            Source::Noise => Some(TAP_NOISE),
            Source::Filter1 => Some(TAP_FILTER),
            Source::Filter2 => Some(TAP_FILTER + 1),
            Source::Itself => None,
        }
    }

    /// ⛔ One segment, inside one tick.
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn segment(
        &mut self,
        frames: usize,
        shared: &Shared<'_>,
        devices: &mut Devices<'_>,
        scratch: &mut Scratch,
        out: &mut Outputs<'_>,
        at: usize,
        slot: usize,
    ) {
        let offset = self.tick_pos;
        let base = self.age;
        let ring_at = |shift: u64, i: usize| ((base + shift + i as u64) % RING as u64) as usize;
        for source in &mut scratch.sources {
            source[0][..frames].fill(0.0);
            source[1][..frames].fill(0.0);
        }
        let mut rendered = [false; TAPS];

        // ── The sub and the noise ────────────────────────────────────────────────────
        if self.sub.on {
            if let Some(table) = shared.sub_table {
                let layout = Layout::default();
                let position = if table.frames() > 1 {
                    self.sub.shape.min(table.frames() - 1) as f64 / (table.frames() - 1) as f64
                } else {
                    0.0
                };
                let frame = OscFrame {
                    rate: shared.rate,
                    offset,
                    increment: self.sub.rate,
                    position: Ramp::hold(position),
                    warps: [WarpSlot::default(); 2],
                    sources: [&[], &[]],
                    curves: [None, None],
                    unison: &layout,
                    factor: 1,
                    table: Some(table),
                    controls: &[],
                    held: self.life == Life::Held,
                    tempo_bpm: shared.tempo_bpm,
                };
                let [left, right] = &mut scratch.sources[TAP_SUB];
                devices
                    .sub
                    .render(slot, &frame, &mut left[..frames], &mut right[..frames]);
            }
        }
        if self.noise.on {
            let frame = NoiseFrame {
                offset,
                rate: self.noise.rate,
                looped: self.noise.looped,
            };
            let buffer = NoisePlayer::buffer(shared.noise, self.noise.shape);
            let [left, right] = &mut scratch.sources[TAP_NOISE];
            devices.noise.render(
                slot,
                buffer,
                &frame,
                &mut left[..frames],
                &mut right[..frames],
            );
        }
        for tap in [TAP_SUB, TAP_NOISE] {
            for i in 0..frames {
                let [left, right] = &scratch.sources[tap];
                self.taps[tap][ring_at(0, i)] = 0.5 * (left[i] + right[i]);
            }
            rendered[tap] = true;
        }

        // ── The oscillators, in dependency order ─────────────────────────────────────
        let factor = shared.factor;
        let held = self.life == Life::Held;
        for &oscillator in &self.order_this_tick {
            // ⚠ Borrowed, not copied: a tick carries its kind's controls.
            let tick = &self.osc[oscillator];
            let kinds = devices.kinds.get_mut(oscillator);
            let silent = !tick.on
                || kinds
                    .as_ref()
                    .is_none_or(|kinds| kinds[tick.kind as usize].is_silent());
            if !silent {
                for warp_slot in 0..2 {
                    let buffer = &mut scratch.taps_in[warp_slot][..frames];
                    buffer.fill(0.0);
                    if let Some(tap) = Self::tap_of(tick.sources[warp_slot]) {
                        // ⚠ A source rendered earlier this segment is read as it is; one not
                        // yet rendered (a loop, a filter) is read a tick back.
                        let shift = if rendered[tap] {
                            0
                        } else {
                            RING as u64 - TICK as u64
                        };
                        for (i, value) in buffer.iter_mut().enumerate() {
                            *value = self.taps[tap][ring_at(shift, i)];
                        }
                    }
                }
                let wants = tick.warps.iter().any(|slot| slot.warp.wants_oversampling());
                let factor = if wants { factor.max(2) } else { factor };
                let [taps0, taps1] = &scratch.taps_in;
                let sources: [&[f64]; 2] = [
                    if tick.sources[0] == Source::Itself {
                        &[]
                    } else {
                        &taps0[..frames]
                    },
                    if tick.sources[1] == Source::Itself {
                        &[]
                    } else {
                        &taps1[..frames]
                    },
                ];
                let frame = OscFrame {
                    rate: shared.rate,
                    offset,
                    increment: tick.increment,
                    position: tick.position,
                    warps: tick.warps,
                    sources,
                    // ⛔ TASK-674: the slots' drawn Curve Maps, read in place — the patch's
                    // drawings own them; nothing is made here.
                    curves: [
                        shared.modulation.data.warp_curves[oscillator][0].as_ref(),
                        shared.modulation.data.warp_curves[oscillator][1].as_ref(),
                    ],
                    unison: &tick.layout,
                    factor,
                    table: shared.tables[oscillator],
                    controls: &tick.controls[..tick.control_count],
                    held,
                    tempo_bpm: shared.tempo_bpm,
                };
                let [left, right] = &mut scratch.sources[oscillator];
                if let Some(kinds) = kinds {
                    kinds[tick.kind as usize].render(
                        slot,
                        &frame,
                        &mut left[..frames],
                        &mut right[..frames],
                    );
                }
            }
            for i in 0..frames {
                let [left, right] = &scratch.sources[oscillator];
                self.taps[oscillator][ring_at(0, i)] = 0.5 * (left[i] + right[i]);
            }
            rendered[oscillator] = true;
        }

        // ── Routing ──────────────────────────────────────────────────────────────────
        for path in &mut scratch.paths {
            path[0][..frames].fill(0.0);
            path[1][..frames].fill(0.0);
        }
        for send in &mut scratch.sends {
            send[0][..frames].fill(0.0);
            send[1][..frames].fill(0.0);
        }
        let routes: [Routing; 5] = [
            (
                self.osc[0].on,
                Some(self.osc[0].route),
                self.osc[0].left,
                self.osc[0].right,
                self.osc[0].sends,
            ),
            (
                self.osc[1].on,
                Some(self.osc[1].route),
                self.osc[1].left,
                self.osc[1].right,
                self.osc[1].sends,
            ),
            (
                self.osc[2].on,
                Some(self.osc[2].route),
                self.osc[2].left,
                self.osc[2].right,
                self.osc[2].sends,
            ),
            (
                self.sub.on,
                self.sub.route,
                self.sub.left,
                self.sub.right,
                self.sub.sends,
            ),
            (
                self.noise.on,
                self.noise.route,
                self.noise.left,
                self.noise.right,
                self.noise.sends,
            ),
        ];
        for (source, (on, route, left_gain, right_gain, sends)) in routes.iter().enumerate() {
            let Some(route) = route else { continue };
            if !on {
                continue;
            }
            let targets: &[usize] = match route {
                Route::Filter1 => &[0],
                Route::Filter2 => &[1],
                Route::BothFilters => &[0, 1],
                Route::Main => &[2],
                Route::Direct => &[3],
            };
            for i in 0..frames {
                let gl = left_gain.at(offset + i);
                let gr = right_gain.at(offset + i);
                let l = scratch.sources[source][0][i] * gl;
                let r = scratch.sources[source][1][i] * gr;
                for target in targets {
                    scratch.paths[*target][0][i] += l;
                    scratch.paths[*target][1][i] += r;
                }
                for (bus, amount) in sends.iter().enumerate() {
                    if *amount > 0.0 {
                        scratch.sends[bus][0][i] += l * *amount;
                        scratch.sends[bus][1][i] += r * *amount;
                    }
                }
            }
        }

        // ── The filters ──────────────────────────────────────────────────────────────
        for unit in 0..2 {
            let tick = self.filters[unit];
            let [first, second, _, _] = &mut scratch.paths;
            let [left, right] = if unit == 0 { first } else { second };
            let (left, right) = (&mut left[..frames], &mut right[..frames]);
            if tick.on && tick.morph_live {
                // ⛔ The morph: the morph type (its own instance, set `unit + 2`) filters a
                // copy of the same input, and the two cross-fade sample by sample — at 0 the
                // unit's own type to the bit, at 1 the morph type's.
                let [morph_left, morph_right] = &mut scratch.morph;
                let (morph_left, morph_right) =
                    (&mut morph_left[..frames], &mut morph_right[..frames]);
                morph_left.copy_from_slice(left);
                morph_right.copy_from_slice(right);
                if let Some(model) = devices.filters[unit + 2].get_mut(tick.morph_model) {
                    model.process(slot, &tick.morph_settings, morph_left, morph_right);
                }
                if let Some(model) = devices.filters[unit].get_mut(tick.model) {
                    model.process(slot, &tick.settings, left, right);
                }
                for i in 0..frames {
                    let m = tick.morph.at(offset + i);
                    left[i] = left[i] * (1.0 - m) + morph_left[i] * m;
                    right[i] = right[i] * (1.0 - m) + morph_right[i] * m;
                }
            } else if tick.on {
                if let Some(model) = devices.filters[unit].get_mut(tick.model) {
                    model.process(slot, &tick.settings, left, right);
                }
            }
            for i in 0..frames {
                self.taps[TAP_FILTER + unit][ring_at(0, i)] = 0.5 * (left[i] + right[i]);
            }
            // Each output's level and pan, and its sends.
            for i in 0..frames {
                let l = left[i] * tick.left.at(offset + i);
                let r = right[i] * tick.right.at(offset + i);
                left[i] = l;
                right[i] = r;
                for (bus, amount) in tick.sends.iter().enumerate() {
                    if *amount > 0.0 {
                        scratch.sends[bus][0][i] += l * *amount;
                        scratch.sends[bus][1][i] += r * *amount;
                    }
                }
            }
            if unit == 0 && self.routing == FilterRouting::Series {
                // ⚠ Filter 1 into filter 2: what it made joins what is routed there.
                for i in 0..frames {
                    let (l, r) = (scratch.paths[0][0][i], scratch.paths[0][1][i]);
                    scratch.paths[1][0][i] += l;
                    scratch.paths[1][1][i] += r;
                    scratch.paths[0][0][i] = 0.0;
                    scratch.paths[0][1][i] = 0.0;
                }
            }
        }

        // ── The amp ──────────────────────────────────────────────────────────────────
        for i in 0..frames {
            let envelope = self.envelope.advance();
            self.bank.advance();
            let fade = match &mut self.life {
                Life::Fading { left, length } => {
                    let gain = f64::from(*left) / f64::from(*length);
                    *left = left.saturating_sub(1);
                    gain
                }
                _ => 1.0,
            };
            scratch.amp[i] = envelope * self.velocity_gain * fade;
            scratch.direct[i] = if self.direct_envelope {
                scratch.amp[i]
            } else {
                let gate = match self.life {
                    Life::Held => 1.0,
                    _ => (envelope / self.release_from).min(1.0),
                };
                gate * self.velocity_gain * fade
            } * self.direct_level;
        }
        for channel in 0..2 {
            for i in 0..frames {
                let amp = scratch.amp[i];
                let voice = (scratch.paths[0][channel][i]
                    + scratch.paths[1][channel][i]
                    + scratch.paths[2][channel][i])
                    * amp
                    + scratch.paths[3][channel][i] * scratch.direct[i];
                if let Some(slot) = out.main[channel].get_mut(at + i) {
                    *slot += voice;
                }
                if let Some(slot) = out.bus1[channel].get_mut(at + i) {
                    *slot += scratch.sends[0][channel][i] * amp;
                }
                if let Some(slot) = out.bus2[channel].get_mut(at + i) {
                    *slot += scratch.sends[1][channel][i] * amp;
                }
            }
        }

        // ── Its life ─────────────────────────────────────────────────────────────────
        self.age += frames as u64;
        self.tick_pos = (self.tick_pos + frames) % TICK;
        let faded = matches!(self.life, Life::Fading { left: 0, .. });
        if self.envelope.is_idle() || faded {
            self.life = Life::Idle;
        }
    }
}

/// One source's routing for a segment: whether it sounds, where it goes, its two channel gains
/// and its two sends.
type Routing = (bool, Option<Route>, Ramp, Ramp, [f64; 2]);

/// ⛔ The oscillators in an order where each source-taking warp's source has rendered before
/// it, where it can; a loop renders in index order and reads its back edge a tick late.
fn render_order(ticks: &[OscTick; OSCILLATORS]) -> [usize; OSCILLATORS] {
    let depends = |consumer: usize, producer: usize| {
        consumer != producer
            && ticks[consumer].on
            && ticks[consumer]
                .warps
                .iter()
                .zip(&ticks[consumer].sources)
                .any(|(slot, source)| {
                    slot.warp.takes_source()
                        && matches!(
                            (source, producer),
                            (Source::Osc1, 0) | (Source::Osc2, 1) | (Source::Osc3, 2)
                        )
                })
    };
    let mut order = [0; OSCILLATORS];
    let mut placed = [false; OSCILLATORS];
    for (position, slot) in order.iter_mut().enumerate() {
        // The first unplaced oscillator whose sources are all placed, or the first unplaced.
        let ready = (0..OSCILLATORS).find(|&candidate| {
            !placed[candidate]
                && (0..OSCILLATORS)
                    .all(|producer| placed[producer] || !depends(candidate, producer))
        });
        let next = ready
            .or_else(|| (0..OSCILLATORS).find(|&candidate| !placed[candidate]))
            .unwrap_or(position);
        *slot = next;
        placed[next] = true;
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glide_arrives_in_its_time_on_its_curve() {
        let glide = Glide {
            from: 48.0,
            to: 60.0,
            start: 100,
            length: 4_800,
            curve: 0.0,
        };
        assert_eq!(glide.at(0), 48.0);
        assert!((glide.at(2_500) - 54.0).abs() < 1e-9);
        assert_eq!(glide.at(4_900), 60.0);
        let fast = Glide {
            curve: 1.0,
            ..glide
        };
        assert!(fast.at(2_500) > 57.0);
        let slow = Glide {
            curve: -1.0,
            ..glide
        };
        assert!(slow.at(2_500) < 51.0);
        assert!((glide_shape(1.0, 0.7) - 1.0).abs() < 1e-12);
        assert!(glide_shape(0.0, -0.7).abs() < 1e-12);
    }

    #[test]
    fn the_render_order_puts_a_source_before_what_reads_it() {
        let mut ticks = [OscTick::default(); OSCILLATORS];
        for tick in &mut ticks {
            tick.on = true;
        }
        // Osc 1 FM from osc 3; osc 3 PM from osc 2.
        ticks[0].warps[0].warp = Warp::FmLinear;
        ticks[0].sources[0] = Source::Osc3;
        ticks[2].warps[1].warp = Warp::PhaseMod;
        ticks[2].sources[1] = Source::Osc2;
        assert_eq!(render_order(&ticks), [1, 2, 0]);
        // A loop: index order.
        ticks[1].warps[0].warp = Warp::RingMod;
        ticks[1].sources[0] = Source::Osc1;
        let order = render_order(&ticks);
        let mut sorted = order;
        sorted.sort_unstable();
        assert_eq!(sorted, [0, 1, 2]);
    }
}
