//! ⛔⛔ **A voice's modulation bank** — every source a voice reads, worked out once a tick in
//! dependency order, and the engine's side of the sources that are one for the whole synth.
//!
//! Each tick, in order: the macros (last tick's resolved value — a macro is a destination too,
//! so a source reading it reads it one tick, 0.7 ms, late); the LFOs, the multi-segment
//! envelopes and the random sources, as pure functions of time; the trackers; the math units in
//! order. Only what the matrix (or a unit it reads) reads is worked out ([`Uses`],
//! [`uses_of`]): ten LFOs cost nothing until routed. The envelopes 2–4 run per sample beside the
//! amp's, so their release lands on its sample.

use std::sync::Arc;

use super::envelope::{Envelope, EnvelopeMode, EnvelopeTimes};
use super::lfo::{Direction, Lfo, LfoMode, LfoShape, LfoTime};
use super::math::{self, Operation, UnitState};
use super::matrix::{Matrix, Uses};
use super::mseg::LoopMode;
use super::random::{self, Latch, RandomKind};
use super::shape::BUSES;
use super::sources::{source_at, SourceId};
use super::{ModData, RELEASE_NEUTRAL};
use crate::noise::Random;
use crate::params::modulation::{
    self as mp, env, lfo as lfo_field, math as math_field, mseg as mseg_field,
    random as random_field, tracker as tracker_field, ENVELOPE_COUNT, KEY_TRACK, LFO_COUNT,
    LFO_SYNC_BEATS, MACROS, UNITS,
};
use crate::{MAX_VOICES, TICK};

/// How many of the voice's own signals can be followed.
pub(crate) const FOLLOWED: usize = 7;

/// A selector's index, from its value.
#[inline]
fn choice(value: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = value.round().max(0.0) as usize;
    index
}

/// ⛔ **The sources to work out**: what the matrix reads, and what each unit it reads reads in
/// turn (a random source's sample-and-hold input, a tracker's input, a math unit's two).
#[must_use]
pub(crate) fn uses_of(matrix: &Matrix, params: &[f64]) -> Uses {
    let p = |index: usize| params.get(index).copied().unwrap_or(0.0);
    let mut uses = *matrix.uses();
    // ⚠ Units read units: four passes reach every chain of four.
    for _ in 0..4 {
        for n in 0..UNITS {
            let unit = |first: SourceId| SourceId(first.0 + n as u16);
            if uses.has(unit(SourceId::RANDOM1))
                && RandomKind::from_index(choice(p(mp::random(n, random_field::KIND))))
                    == RandomKind::SampleHold
            {
                uses.add(source_at(p(mp::random(n, random_field::INPUT))));
            }
            if uses.has(unit(SourceId::TRACKER1)) {
                uses.add(source_at(p(mp::tracker(n, tracker_field::INPUT))));
            }
            if uses.has(unit(SourceId::MATH1)) {
                uses.add(source_at(p(mp::math(n, math_field::INPUT_A))));
                uses.add(source_at(p(mp::math(n, math_field::INPUT_B))));
            }
        }
    }
    uses
}

/// ⛔ What every voice reads of the engine's modulation, for one block.
#[derive(Clone, Copy)]
pub(crate) struct ModShared<'a> {
    /// The patch's drawings.
    pub(crate) data: &'a ModData,
    /// The sources to work out.
    pub(crate) uses: Uses,
    /// The project's seed — what a mono random draw starts from.
    pub(crate) seed: u64,
    /// The voices sounding, `0 ..= 1` of [`MAX_VOICES`].
    pub(crate) voice_count: f64,
    /// The lowest, highest and latest key, `0 ..= 1`.
    pub(crate) keys: [f64; 3],
    /// The engine's clock at the last note struck.
    pub(crate) last_note: u64,
    /// The engine's clock at the first note of the phrase (struck with no key held).
    pub(crate) phrase: u64,
    /// The song's beat at [`Self::beat_clock`].
    pub(crate) beat: f64,
    /// The engine's clock at [`Self::beat`].
    pub(crate) beat_clock: u64,
    /// Beats a sample.
    pub(crate) beats_per_sample: f64,
}

/// ⛔ **The engine's side**: the drawings, the keys held, and when the last note and the phrase
/// began.
#[derive(Clone, Debug)]
pub(crate) struct EngineModulation {
    /// The drawings.
    pub(crate) data: Arc<ModData>,
    /// Each key, whether it is down.
    down: [bool; 128],
    /// How many are down.
    held: usize,
    /// The key struck last.
    latest: Option<u8>,
    /// The engine's clock at the last note struck.
    pub(crate) last_note: u64,
    /// At the first note of the phrase.
    pub(crate) phrase: u64,
    /// ⛔ The engine's clock at the event being applied (set before each).
    pub(crate) at: u64,
    /// The sources to work out, this piece.
    pub(crate) uses: Uses,
}

impl Default for EngineModulation {
    fn default() -> Self {
        Self {
            data: Arc::new(ModData::default()),
            down: [false; 128],
            held: 0,
            latest: None,
            last_note: 0,
            phrase: 0,
            at: 0,
            uses: Uses::default(),
        }
    }
}

impl EngineModulation {
    /// A key went down.
    pub(crate) fn note_on(&mut self, note: u8) {
        let note = usize::from(note.min(127));
        if self.held == 0 {
            self.phrase = self.at;
        }
        self.last_note = self.at;
        if !self.down[note] {
            self.down[note] = true;
            self.held += 1;
        }
        self.latest = u8::try_from(note).ok();
    }

    /// A key came up.
    pub(crate) fn note_off(&mut self, note: u8) {
        let note = usize::from(note.min(127));
        if self.down[note] {
            self.down[note] = false;
            self.held -= 1;
        }
    }

    /// Every key up.
    pub(crate) fn all_off(&mut self) {
        self.down = [false; 128];
        self.held = 0;
    }

    /// Back to the start (the engine's reset): no keys, the clocks at zero.
    pub(crate) fn reset(&mut self) {
        self.all_off();
        self.latest = None;
        self.last_note = 0;
        self.phrase = 0;
        self.at = 0;
    }

    /// ⛔ What the voices read of it for a piece: `seed` the project's, `active` voices
    /// sounding, the song at `beat` when the engine's clock was `clock`.
    pub(crate) fn shared(
        &self,
        seed: u64,
        active: usize,
        beat: f64,
        clock: u64,
        beats_per_sample: f64,
    ) -> ModShared<'_> {
        ModShared {
            data: &self.data,
            uses: self.uses,
            seed,
            voice_count: voice_count(active),
            keys: self.keys(),
            last_note: self.last_note,
            phrase: self.phrase,
            beat,
            beat_clock: clock,
            beats_per_sample,
        }
    }

    /// The lowest, highest and latest key, `0 ..= 1` (the latest stays after it is let go).
    pub(crate) fn keys(&self) -> [f64; 3] {
        let lowest = self.down.iter().position(|down| *down);
        let highest = self.down.iter().rposition(|down| *down);
        let place = |key: Option<usize>| key.map_or(0.0, |key| key as f64 / 127.0);
        [
            place(lowest),
            place(highest),
            place(self.latest.map(usize::from)),
        ]
    }
}

/// ⛔ A voice's own values, as they stand this tick, for the sources that read them.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct VoiceView {
    /// Its velocity.
    pub(crate) velocity: f64,
    /// Its note, `0 ..= 1`.
    pub(crate) note: f64,
    /// MPE's Z.
    pub(crate) pressure: f64,
    /// MPE's Y.
    pub(crate) timbre: f64,
    /// MPE's X, `-1 ..= 1`.
    pub(crate) mpe_bend: f64,
    /// Its per-note random value.
    pub(crate) random: f64,
    /// Its alternating value.
    pub(crate) alternate: f64,
    /// The mod wheel.
    pub(crate) mod_wheel: f64,
    /// Channel pressure.
    pub(crate) aftertouch: f64,
    /// The pitch wheel, `-1 ..= 1`.
    pub(crate) pitch_wheel: f64,
    /// The amp envelope's level.
    pub(crate) envelope: f64,
}

/// ⛔ What a voice's tick hands its bank.
pub(crate) struct TickIn<'a, 'b> {
    /// The sample rate.
    pub(crate) rate: f64,
    /// The engine's clock at the tick.
    pub(crate) now: u64,
    /// The voice's age.
    pub(crate) age: u64,
    /// The tempo.
    pub(crate) tempo: f64,
    /// The voice's pitch, in pitch positions (a key-tracked rate reads it).
    pub(crate) pitch: f64,
    /// Whether this is the note's first tick.
    pub(crate) first: bool,
    /// The voice's own values.
    pub(crate) view: VoiceView,
    /// The engine's.
    pub(crate) shared: &'b ModShared<'a>,
}

/// ⛔⛔ **One voice's modulation.**
#[derive(Clone, Debug)]
pub(crate) struct Bank {
    /// Envelopes 2–4.
    envelopes: [Envelope; ENVELOPE_COUNT - 1],
    /// Their times, this tick.
    times: [EnvelopeTimes; ENVELOPE_COUNT - 1],
    /// ⚠ Which of them something reads — only those run.
    active: [bool; ENVELOPE_COUNT - 1],
    /// Each envelope's velocity scale as a source.
    scale: [f64; ENVELOPE_COUNT],
    /// Each envelope's retrigger choice, as of the last tick.
    retrigger: [usize; ENVELOPE_COUNT],
    /// The LFOs' values.
    lfos: [f64; LFO_COUNT],
    /// Their second axes.
    lfo_x: [f64; LFO_COUNT],
    /// The multi-segment envelopes' levels.
    msegs: [f64; UNITS],
    /// The random sources' values.
    randoms: [f64; UNITS],
    /// Their sample-and-holds.
    latches: [Latch; UNITS],
    /// The math units' values.
    maths: [f64; UNITS],
    /// What each keeps.
    math_states: [UnitState; UNITS],
    /// The trackers' values.
    trackers: [f64; UNITS],
    /// Whether each tracker has read since the note began.
    tracked: [bool; UNITS],
    /// The voice's own signals, followed.
    followers: [f64; FOLLOWED],
    /// The macros as this voice reads them.
    macros: [f64; MACROS],
    /// The voice's age at its last (re)trigger — what a poly LFO counts from.
    trigger_age: u64,
    /// Its age when the key came up.
    released_at: Option<u64>,
    /// How fast it came up.
    release_velocity: f64,
    /// One while held.
    gate: f64,
    /// Its seeded draws: pan, detune, cutoff, envelope times (`-1 ..= 1`).
    variation: [f64; 4],
    /// When it was struck, in notes.
    order: u64,
    /// Its seed.
    seed: u64,
}

impl Default for Bank {
    fn default() -> Self {
        Self {
            envelopes: [Envelope::default(); ENVELOPE_COUNT - 1],
            times: [EnvelopeTimes::default(); ENVELOPE_COUNT - 1],
            active: [false; ENVELOPE_COUNT - 1],
            scale: [1.0; ENVELOPE_COUNT],
            retrigger: [0; ENVELOPE_COUNT],
            lfos: [0.0; LFO_COUNT],
            lfo_x: [0.0; LFO_COUNT],
            msegs: [0.0; UNITS],
            randoms: [0.0; UNITS],
            latches: [Latch::default(); UNITS],
            maths: [0.0; UNITS],
            math_states: [UnitState::default(); UNITS],
            trackers: [0.0; UNITS],
            tracked: [false; UNITS],
            followers: [0.0; FOLLOWED],
            macros: [0.0; MACROS],
            trigger_age: 0,
            released_at: None,
            release_velocity: 0.0,
            gate: 0.0,
            variation: [0.0; 4],
            order: 0,
            seed: 0,
        }
    }
}

/// A rate in hertz from a rate control, its tempo lock and the key — the LFOs' and the random
/// sources' rule.
fn hertz(rate: f64, sync: usize, tempo: f64, pitch: f64) -> f64 {
    if sync == KEY_TRACK {
        return rate * ((pitch - 60.0) / 12.0).exp2();
    }
    match LFO_SYNC_BEATS.get(sync) {
        Some(beats) if sync > 0 && *beats > 0.0 => tempo.max(1.0) / 60.0 / beats,
        _ => rate,
    }
}

impl Bank {
    /// ⛔ **A new note**: every envelope from where it is, everything else forgotten, the
    /// voice's seeded draws taken from `draw`.
    pub(crate) fn strike(&mut self, draw: &mut Random, order: u64, seed: u64) {
        for envelope in &mut self.envelopes {
            envelope.stop();
            envelope.trigger();
        }
        for value in &mut self.variation {
            *value = draw.bipolar();
        }
        for latch in &mut self.latches {
            latch.clear();
        }
        for state in &mut self.math_states {
            state.clear();
        }
        self.tracked = [false; UNITS];
        self.followers = [0.0; FOLLOWED];
        self.lfos = [0.0; LFO_COUNT];
        self.lfo_x = [0.0; LFO_COUNT];
        self.msegs = [0.0; UNITS];
        self.randoms = [0.0; UNITS];
        self.maths = [0.0; UNITS];
        self.trackers = [0.0; UNITS];
        self.trigger_age = 0;
        self.released_at = None;
        self.release_velocity = 0.0;
        self.gate = 1.0;
        self.order = order;
        self.seed = seed;
    }

    /// ⛔ **A new note on a sounding voice** at `age` (mono and legato): each envelope 2–4
    /// restarts as its *Retrigger* says against `retrigger` (the voice mode's own answer), the
    /// poly LFOs and the multi-segment envelopes restart with the voice. Answers whether the amp
    /// envelope restarts.
    pub(crate) fn renote(&mut self, retrigger: bool, age: u64) -> bool {
        let decide = |choice: usize| match choice {
            1 => true,
            2 => false,
            _ => retrigger,
        };
        for (envelope, choice) in self.envelopes.iter_mut().zip(&self.retrigger[1..]) {
            if decide(*choice) {
                envelope.trigger();
            }
        }
        if retrigger {
            self.trigger_age = age;
        }
        self.released_at = None;
        self.release_velocity = 0.0;
        self.gate = 1.0;
        decide(self.retrigger[0])
    }

    /// ⛔ **The key comes up** at `age`, its release `scale` times as long.
    pub(crate) fn release(&mut self, scale: f64, age: u64, rate: f64) {
        self.gate = 0.0;
        self.released_at = Some(age);
        self.release_velocity = if scale.is_finite() && scale > 0.0 {
            (RELEASE_NEUTRAL - 0.5 * scale.log2()).clamp(0.0, 1.0)
        } else {
            RELEASE_NEUTRAL
        };
        for (envelope, times) in self.envelopes.iter_mut().zip(&self.times) {
            envelope.release(scale);
            envelope.set_times(times, rate);
        }
    }

    /// ⛔ One sample of envelopes 2–4. The audio thread.
    #[inline]
    pub(crate) fn advance(&mut self) {
        for (envelope, active) in self.envelopes.iter_mut().zip(self.active) {
            if active {
                envelope.advance();
            }
        }
    }

    /// ⛔ **What a face shows of this voice's own sources** (TASK-674), as its last tick left
    /// them: envelopes 2–4's levels (`None` for one that does not run) and the ten LFOs' values
    /// (`None` for one nothing reads — it is not worked out, so it has no value to show).
    pub(crate) fn glance(
        &self,
        uses: &Uses,
    ) -> ([Option<f64>; ENVELOPE_COUNT - 1], [Option<f64>; LFO_COUNT]) {
        let envelopes =
            std::array::from_fn(|n| self.active[n].then(|| self.envelopes[n].level()));
        let lfos = std::array::from_fn(|n| {
            #[allow(clippy::cast_possible_truncation)]
            let source = SourceId(SourceId::LFO1.0 + n as u16);
            uses.has(source).then_some(self.lfos[n])
        });
        (envelopes, lfos)
    }

    /// The voice's seeded draws: pan, detune, cutoff and envelope times.
    pub(crate) const fn variation(&self) -> [f64; 4] {
        self.variation
    }

    /// What a source the bank itself keeps read at its last tick (the tests' window).
    #[cfg(test)]
    pub(crate) fn peek(&self, source: SourceId) -> f64 {
        let id = source.0;
        let at = |first: SourceId| usize::from(id - first.0);
        match id {
            2..=4 => self.envelopes[at(SourceId(2))].level(),
            8..=17 => self.lfos[at(SourceId::LFO1)],
            43 => self.release_velocity,
            44 => self.gate,
            48..=51 => self.msegs[at(SourceId::MSEG1)],
            52..=55 => self.randoms[at(SourceId::RANDOM1)],
            56..=59 => self.maths[at(SourceId::MATH1)],
            60..=63 => self.trackers[at(SourceId::TRACKER1)],
            64..=70 => self.followers[at(SourceId::FOLLOW_OSC1)],
            128..=137 => self.lfo_x[at(SourceId::LFO1_X)],
            _ => f64::NAN,
        }
    }

    /// ⛔ Signal `tap`'s level over the last tick (mean of its size), followed: up at once, down
    /// over 50 ms. A full-scale sine reads one.
    pub(crate) fn follow(&mut self, tap: usize, mean: f64, rate: f64) {
        let level = (mean * core::f64::consts::FRAC_PI_2).min(1.0);
        if let Some(follower) = self.followers.get_mut(tap) {
            let fall = (-(TICK as f64) / (0.05 * rate)).exp();
            *follower = level.max(*follower * fall);
        }
    }

    /// ⛔ Envelopes 2–4's times for this tick, and each envelope's velocity scale and
    /// retrigger. The audio thread.
    pub(crate) fn set_envelopes(
        &mut self,
        times: &[EnvelopeTimes; ENVELOPE_COUNT],
        scale: [f64; ENVELOPE_COUNT],
        retrigger: [usize; ENVELOPE_COUNT],
        active: [bool; ENVELOPE_COUNT - 1],
        rate: f64,
    ) {
        for (n, envelope) in self.envelopes.iter_mut().enumerate() {
            if active[n] {
                self.times[n] = times[n + 1];
                envelope.set_times(&self.times[n], rate);
            }
        }
        self.active = active;
        self.scale = scale;
        self.retrigger = retrigger;
    }

    /// ⛔⛔ **What source `source` reads for this voice now.**
    pub(crate) fn value(&self, source: SourceId, view: &VoiceView, shared: &ModShared<'_>) -> f64 {
        let id = source.0;
        let at = |first: SourceId| usize::from(id - first.0);
        match id {
            1 => view.envelope * self.scale[0],
            2..=4 => self.envelopes[at(SourceId(2))].level() * self.scale[at(SourceId::ENV1)],
            8..=17 => self.lfos[at(SourceId::LFO1)],
            24..=31 => self.macros[at(SourceId::MACRO1)],
            32 => view.velocity,
            33 => view.note,
            34 => view.mod_wheel,
            35 => view.aftertouch,
            36 => view.pitch_wheel,
            37 => view.timbre,
            38 => view.pressure,
            39 => view.mpe_bend,
            40 => view.random,
            41 => view.alternate,
            42 => 1.0,
            43 => self.release_velocity,
            44 => self.gate,
            45..=47 => {
                let table = &shared.data.voice_table;
                let length = if table.is_empty() {
                    8_u64
                } else {
                    table.len() as u64
                };
                #[allow(clippy::cast_possible_truncation)]
                let place = (self.order.saturating_sub(1) % length) as usize;
                match id {
                    45 if length > 1 => place as f64 / (length - 1) as f64,
                    45 => 0.0,
                    _ => table
                        .get(place)
                        .map_or(0.0, |row| f64::from(row[usize::from(id - 46)])),
                }
            }
            48..=51 => self.msegs[at(SourceId::MSEG1)],
            52..=55 => self.randoms[at(SourceId::RANDOM1)],
            56..=59 => self.maths[at(SourceId::MATH1)],
            60..=63 => self.trackers[at(SourceId::TRACKER1)],
            64..=70 => self.followers[at(SourceId::FOLLOW_OSC1)],
            71 => shared.voice_count,
            72..=74 => shared.keys[at(SourceId::LOWEST_KEY)],
            128..=137 => self.lfo_x[at(SourceId::LFO1_X)],
            _ => 0.0,
        }
    }

    /// ⛔⛔ **The tick**: every source the matrix reads, worked out in order. `prev` reads a
    /// control as the voice last resolved it (its own value on the first tick). The audio
    /// thread: arithmetic only.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn tick(&mut self, tick: &TickIn<'_, '_>, prev: &impl Fn(usize) -> f64) {
        let shared = tick.shared;
        let uses = shared.uses;
        let rate = tick.rate;
        let dt = TICK as f64 / rate;
        let own = tick.age.saturating_sub(self.trigger_age) as f64 / rate;
        let since = |clock: u64| tick.now.saturating_sub(clock) as f64 / rate;
        let released_ago = self
            .released_at
            .map(|at| tick.age.saturating_sub(at) as f64 / rate);
        let lfo_scale = prev(mp::index(mp::LFO_SCALE)) / 100.0;

        // The macros, as last resolved.
        for (m, value) in self.macros.iter_mut().enumerate() {
            *value = prev(mp::index(mp::MACRO1 + m)) / 100.0;
        }

        // The LFOs, their drawn points moved by the shape buses as last resolved.
        let buses: [f64; BUSES] =
            core::array::from_fn(|bus| prev(mp::index(mp::SHAPE_BUS1 + bus)) / 100.0);
        for n in 0..LFO_COUNT {
            let k = n as u16;
            if !uses.has(SourceId(SourceId::LFO1.0 + k))
                && !uses.has(SourceId(SourceId::LFO1_X.0 + k))
            {
                continue;
            }
            let field = |f: usize| prev(mp::lfo(n, f));
            let mode = LfoMode::from_index(choice(field(lfo_field::MODE)));
            let voices = choice(field(lfo_field::VOICES));
            let reference = match voices {
                1 => since(shared.last_note),
                2 => since(shared.phrase),
                _ => own,
            };
            let elapsed = match mode {
                LfoMode::Free => tick.now as f64 / rate,
                LfoMode::SongPosition => {
                    let beat = shared.beat
                        + tick.now.saturating_sub(shared.beat_clock) as f64
                            * shared.beats_per_sample;
                    beat * 60.0 / tick.tempo.max(1.0)
                }
                _ => reference,
            };
            let lfo = Lfo {
                shape: LfoShape::from_index(choice(field(lfo_field::SHAPE))),
                hz: hertz(
                    field(lfo_field::RATE),
                    choice(field(lfo_field::SYNC)),
                    tick.tempo,
                    tick.pitch,
                ) * lfo_scale,
                mode,
                phase: field(lfo_field::PHASE) / 360.0,
                delay: field(lfo_field::DELAY) / 1_000.0,
                rise: field(lfo_field::RISE) / 1_000.0,
                smooth: field(lfo_field::SMOOTH) / 100.0,
                direction: Direction::from_index(choice(field(lfo_field::DIRECTION))),
                swing: field(lfo_field::SWING) / 100.0,
                loop_start: field(lfo_field::LOOP_START) / 100.0,
                buses,
            };
            let time = LfoTime {
                elapsed,
                age: if mode.counts_from_note() {
                    reference
                } else {
                    own
                },
                released_ago,
            };
            let salt = (n as u64 + 1).wrapping_mul(0x1F01);
            let seed = if voices == 0 && mode.counts_from_note() {
                self.seed ^ salt
            } else {
                shared.seed ^ salt
            };
            let (value, second) =
                lfo.value(&time, seed, &shared.data.drawn[n], &shared.data.paths[n]);
            self.lfos[n] = value;
            self.lfo_x[n] = second;
        }

        // The multi-segment envelopes.
        let envelope_scale = prev(mp::index(mp::ENVELOPE_SCALE)) / 100.0;
        for n in 0..UNITS {
            if !uses.has(SourceId(SourceId::MSEG1.0 + n as u16)) {
                continue;
            }
            let field = |f: usize| prev(mp::mseg(n, f));
            let speed = field(mseg_field::SPEED) / 100.0 / envelope_scale.max(1e-3);
            let beats = if field(mseg_field::TEMPO) >= 0.5 {
                tick.tempo.max(1.0) / 60.0
            } else {
                1.0
            };
            let released = self
                .released_at
                .map(|at| at.saturating_sub(self.trigger_age) as f64 / rate * beats * speed);
            self.msegs[n] = shared.data.msegs[n].value(
                own * beats * speed,
                released,
                LoopMode::from_index(choice(field(mseg_field::LOOP))),
                self.seed ^ (n as u64 + 1).wrapping_mul(0x5E65),
            );
        }

        // The random sources.
        for n in 0..UNITS {
            if !uses.has(SourceId(SourceId::RANDOM1.0 + n as u16)) {
                continue;
            }
            let field = |f: usize| prev(mp::random(n, f));
            let kind = RandomKind::from_index(choice(field(random_field::KIND)));
            let hz = hertz(
                field(random_field::RATE),
                choice(field(random_field::SYNC)),
                tick.tempo,
                tick.pitch,
            ) * lfo_scale;
            let salt = (n as u64 + 1).wrapping_mul(0x4A2D);
            let (elapsed, seed) = match choice(field(random_field::VOICES)) {
                1 => (tick.now as f64 / rate, shared.seed ^ salt),
                2 => (since(shared.phrase), shared.seed ^ salt ^ shared.phrase),
                _ => (own, self.seed ^ salt),
            };
            let cycles = hz * elapsed;
            self.randoms[n] = if kind == RandomKind::SampleHold {
                let input = self.value(source_at(field(random_field::INPUT)), &tick.view, shared);
                self.latches[n].step(cycles, || input)
            } else {
                random::value(kind, cycles, seed, field(random_field::CHARACTER) / 100.0)
            };
        }

        // The trackers.
        for n in 0..UNITS {
            if !uses.has(SourceId(SourceId::TRACKER1.0 + n as u16)) {
                continue;
            }
            let input = source_at(prev(mp::tracker(n, tracker_field::INPUT)));
            let reading = self.value(input, &tick.view, shared);
            let last = (self.tracked[n] && !tick.first).then_some(self.trackers[n]);
            self.trackers[n] = math::track(
                reading,
                input.bipolar(),
                &shared.data.trackers[n],
                prev(mp::tracker(n, tracker_field::GLIDE)) / 1_000.0,
                last,
                dt,
            );
            self.tracked[n] = true;
        }

        // The math units, in order.
        for n in 0..UNITS {
            if !uses.has(SourceId(SourceId::MATH1.0 + n as u16)) {
                continue;
            }
            let field = |f: usize| prev(mp::math(n, f));
            let op = Operation::from_index(choice(field(math_field::OPERATION)));
            let a = self.value(source_at(field(math_field::INPUT_A)), &tick.view, shared);
            let b = self.value(source_at(field(math_field::INPUT_B)), &tick.view, shared);
            let amount = field(math_field::AMOUNT) / 100.0;
            self.maths[n] = math::apply(op, a, b, amount, &mut self.math_states[n], dt);
        }
    }
}

/// ⛔ **Envelope `n`'s times** from its controls (`v` reads a control as resolved this tick):
/// stretched by the global scale, the tempo (when its *Tempo* is on, times are read at 120 BPM)
/// and the voice's own draw.
pub(crate) fn envelope_times(
    n: usize,
    v: &impl Fn(usize) -> f64,
    tempo: f64,
    variation: f64,
) -> EnvelopeTimes {
    let field = |f: usize| v(mp::envelope(n, f));
    let mut stretch = v(mp::index(mp::ENVELOPE_SCALE)) / 100.0;
    if field(env::TEMPO) >= 0.5 {
        stretch *= 120.0 / tempo.max(1.0);
    }
    let vary = v(mp::index(mp::VOICE_ENVELOPE)) / 100.0;
    if vary > 0.0 {
        stretch *= (vary * variation).exp2();
    }
    let seconds = |f: usize| field(f) / 1_000.0 * stretch;
    EnvelopeTimes {
        attack: seconds(env::ATTACK),
        hold: seconds(env::HOLD),
        decay: seconds(env::DECAY),
        sustain: field(env::SUSTAIN) / 100.0,
        release: seconds(env::RELEASE),
        delay: seconds(env::DELAY),
        attack_curve: field(env::ATTACK_CURVE) / 100.0,
        decay_curve: field(env::DECAY_CURVE) / 100.0,
        release_curve: field(env::RELEASE_CURVE) / 100.0,
        mode: EnvelopeMode::from_index(choice(field(env::MODE))),
    }
}

/// ⛔ Envelope `n`'s velocity scale as a source and its retrigger choice.
pub(crate) fn envelope_extras(n: usize, v: &impl Fn(usize) -> f64, velocity: f64) -> (f64, usize) {
    let amount = (v(mp::envelope(n, env::VELOCITY)) / 100.0).clamp(0.0, 1.0);
    (
        1.0 - amount + amount * velocity,
        choice(v(mp::envelope(n, env::RETRIGGER))),
    )
}

/// The voices sounding as a source.
#[must_use]
pub(crate) fn voice_count(active: usize) -> f64 {
    (active as f64 / MAX_VOICES as f64).min(1.0)
}
