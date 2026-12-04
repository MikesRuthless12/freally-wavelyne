//! ⛔⛔ **The engine** — the voice pool, the notes, the buses and the master.
//!
//! ## The notes
//!
//! - **Poly**: each note takes a free voice, up to the *Voices* limit. Past it, a voice is
//!   **stolen: the quietest released voice first, then the oldest held one** — and it fades out
//!   over [`crate::STEAL_FADE_S`] in its own slot while the new note starts in another
//!   ([`crate::TAIL_SLOTS`]).
//! - **Mono**: one voice; a new note retriggers its envelope, last note wins, and letting go of
//!   it returns to the most recent key still held.
//! - **Legato**: as mono, but a note played over a held one does not retrigger.
//! - **Portamento**: from the last note's pitch to the new one over *Glide* (per octave of the
//!   interval when *Scaled Glide* is on), on *Glide Curve*, always or — with *Legato Glide* —
//!   only when a key is still held.
//!
//! ## The block
//!
//! A host block is cut into pieces no longer than [`Engine::prepare`]'s `max_block`, each piece's
//! events run through the note stage, and the voices are rendered between events, each event at
//! its own frame. Then bus 1 and bus 2 through their chains, back into the master, the master
//! through its chain, and out at the output level.

use std::sync::Arc;

use crate::event::{EventBuffer, NoteEvent, TimedEvent, Transport};
use crate::filter::{self, FilterModel};
use crate::mixer::{Alignment, Bus, EffectChain, EmptyChain};
use crate::modulation::bank::{uses_of, EngineModulation};
use crate::modulation::{chaos, Matrix, ModData};
use crate::noise::{self, Bank};
use crate::note_stage::{NoteSequencer, NoteStage};
use crate::osc::noise::NoisePlayer;
use crate::osc::wavetable::WavetableOsc;
use crate::osc::{self, KindId, OscKind};
use crate::params::{self, core, mixer, osc as osc_params, tuning as tuning_params, PARAMS};
use crate::table::Wavetable;
use crate::tuning::Tuning;
use crate::voice::{Devices, Glide, Globals, Life, Outputs, Scratch, Shared, Strike, Voice};
use crate::{MAX_VOICES, OSCILLATORS, SLOTS};

/// The output's glide, in seconds.
const OUTPUT_GLIDE_S: f64 = 0.005;

/// ⛔ The keys held down, in the order they went down — what mono plays and returns to.
#[derive(Clone, Copy, Debug)]
struct Held {
    /// The keys, oldest first.
    keys: [(u8, f64); 128],
    /// How many.
    len: usize,
}

impl Default for Held {
    fn default() -> Self {
        Self {
            keys: [(0, 0.0); 128],
            len: 0,
        }
    }
}

impl Held {
    fn press(&mut self, note: u8, velocity: f64) {
        self.lift(note);
        if self.len < self.keys.len() {
            self.keys[self.len] = (note, velocity);
            self.len += 1;
        }
    }

    fn lift(&mut self, note: u8) {
        if let Some(at) = self.keys[..self.len]
            .iter()
            .position(|(key, _)| *key == note)
        {
            self.keys.copy_within(at + 1..self.len, at);
            self.len -= 1;
        }
    }

    fn last(&self) -> Option<(u8, f64)> {
        self.len.checked_sub(1).map(|at| self.keys[at])
    }

    fn clear(&mut self) {
        self.len = 0;
    }
}

/// ⛔⛔ **What a face shows of the synth now** ([`Engine::glance`], TASK-674): measured from the
/// voices' own state, never worked out from the controls. `None` is "nothing to show": no voice
/// sounding, an oscillator or filter that is off, an envelope or LFO that does not run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glance {
    /// How many voices sound (released ones included, fading ones not).
    pub voices: usize,
    /// The newest voice's note.
    pub note: Option<u8>,
    /// Each oscillator's position in its table, `0 ..= 1`, modulation included.
    pub positions: [Option<f64>; OSCILLATORS],
    /// Envelopes 1–4's levels, `0 ..= 1`.
    pub envelopes: [Option<f64>; 4],
    /// LFOs 1–10's values, as the matrix reads them.
    pub lfos: [Option<f64>; 10],
    /// Each filter's cutoff, Hz, key tracking and modulation included.
    pub cutoffs: [Option<f64>; 2],
}

/// ⛔⛔ **Wavelyne Wavetable's engine.**
pub struct Engine {
    /// The sample rate.
    rate: f64,
    /// The longest piece rendered at once.
    max_block: usize,
    /// Every control's value.
    params: Vec<f64>,
    /// Every control's travel.
    travels: Vec<f64>,
    /// The voice slots.
    voices: Vec<Voice>,
    /// Each main oscillator's five kinds.
    kinds: Vec<[Box<dyn OscKind>; 5]>,
    /// The sub.
    sub: WavetableOsc,
    /// The noise player.
    noise_player: NoisePlayer,
    /// The noise colours.
    noise_bank: Arc<Bank>,
    /// Each filter unit's models, then each unit's morph's (TASK-668: [`filter::SETS`]).
    filters: [Vec<Box<dyn FilterModel>>; filter::SETS],
    /// The master's, bus 1's and bus 2's chains.
    chains: [Box<dyn EffectChain>; 3],
    /// ⛔ The buses lined up against the dry path when a bus chain is late (TASK-671).
    alignment: Alignment,
    /// The note stage.
    stage: Box<dyn NoteStage>,
    /// A piece's events, before the stage.
    piece: EventBuffer,
    /// After it.
    staged: EventBuffer,
    /// The matrix.
    matrix: Matrix,
    /// ⛔ Modulation's engine side (TASK-669): the drawings, the keys, the mono clocks.
    modulation: EngineModulation,
    /// ⛔ The tuning every voice plays in: [`Self::file_tuning`] as the *Tuning* and *Concert
    /// Pitch* controls apply it (TASK-672).
    tuning: Tuning,
    /// The patch's own tuning (its `TUNE` section), or equal temperament.
    file_tuning: Tuning,
    /// The factory tables, in the table selector's order after "From File".
    factory: Vec<Arc<Wavetable>>,
    /// Each oscillator's own file's table.
    files: [Option<Arc<Wavetable>>; OSCILLATORS],
    /// The sub's shapes.
    sub_table: Option<Arc<Wavetable>>,
    /// The master's buffer.
    main: [Vec<f64>; 2],
    /// Bus 1's.
    bus1: [Vec<f64>; 2],
    /// Bus 2's.
    bus2: [Vec<f64>; 2],
    /// The voices' working buffers.
    scratch: Box<Scratch>,
    /// The channel-wide expression.
    globals: Globals,
    /// The keys held, for mono.
    held: Held,
    /// The mono voice's slot.
    mono: Option<usize>,
    /// Notes struck so far.
    struck: u64,
    /// The last note's pitch, where a glide starts.
    last_pitch: Option<f64>,
    /// The engine's sample clock.
    clock: u64,
    /// The output gain now.
    output: f64,
    /// The output's glide coefficient a sample.
    output_coefficient: f64,
    /// The project's seed.
    seed: u64,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    /// ⛔ **A new engine at its defaults**, every seam at its placeholder. Off the audio thread.
    #[must_use]
    pub fn new() -> Self {
        let params = params::defaults();
        let travels = PARAMS
            .iter()
            .zip(&params)
            .map(|(param, value)| param.travel_of(*value))
            .collect();
        let models = || filter::MODELS.iter().map(|make| make()).collect::<Vec<_>>();
        // ⛔ The chaotic LFOs' loops, built once per process, here off the audio thread.
        chaos::prepare();
        let mut engine = Self {
            rate: 48_000.0,
            max_block: 0,
            params,
            travels,
            voices: vec![Voice::default(); SLOTS],
            kinds: (0..OSCILLATORS).map(|_| osc::every_kind()).collect(),
            sub: WavetableOsc::default(),
            noise_player: NoisePlayer::default(),
            noise_bank: noise::bank(),
            filters: std::array::from_fn(|_| models()),
            chains: [
                Box::new(EmptyChain),
                Box::new(EmptyChain),
                Box::new(EmptyChain),
            ],
            alignment: Alignment::default(),
            stage: Box::new(NoteSequencer::default()),
            piece: EventBuffer::default(),
            staged: EventBuffer::default(),
            matrix: Matrix::default(),
            modulation: EngineModulation::default(),
            tuning: Tuning::default(),
            file_tuning: Tuning::default(),
            factory: Vec::new(),
            files: [None, None, None],
            sub_table: None,
            main: [Vec::new(), Vec::new()],
            bus1: [Vec::new(), Vec::new()],
            bus2: [Vec::new(), Vec::new()],
            scratch: Box::default(),
            globals: Globals::default(),
            held: Held::default(),
            mono: None,
            struck: 0,
            last_pitch: None,
            clock: 0,
            output: 1.0,
            output_coefficient: 0.0,
            seed: 0,
        };
        engine.prepare(48_000.0, 512);
        engine
    }

    /// ⛔ **Size everything** for `rate` and blocks up to `max_block`. Off the audio thread.
    pub fn prepare(&mut self, rate: f64, max_block: usize) {
        self.rate = if rate.is_finite() && rate > 0.0 {
            rate
        } else {
            48_000.0
        };
        self.max_block = max_block.max(1);
        for kinds in &mut self.kinds {
            for kind in kinds.iter_mut() {
                kind.prepare(self.rate, SLOTS);
            }
        }
        self.sub.prepare(self.rate, SLOTS);
        self.noise_player.prepare(SLOTS);
        for unit in &mut self.filters {
            for model in unit.iter_mut() {
                model.prepare(self.rate, SLOTS);
            }
        }
        for chain in &mut self.chains {
            chain.prepare(self.rate, self.max_block);
        }
        self.align();
        self.stage.prepare(self.rate, self.max_block);
        for buffer in self
            .main
            .iter_mut()
            .chain(self.bus1.iter_mut())
            .chain(self.bus2.iter_mut())
        {
            *buffer = vec![0.0; self.max_block];
        }
        self.output_coefficient = (-1.0 / (OUTPUT_GLIDE_S * self.rate)).exp();
        self.reset();
        self.settle();
    }

    /// ⛔ Empty every voice and buffer. ⚠ The wheels are kept: the producer's thumb has not
    /// moved.
    pub fn reset(&mut self) {
        for voice in &mut self.voices {
            voice.life = Life::Idle;
        }
        for kinds in &mut self.kinds {
            for kind in kinds.iter_mut() {
                kind.reset();
            }
        }
        self.sub.reset();
        self.noise_player.reset();
        for unit in &mut self.filters {
            for model in unit.iter_mut() {
                model.reset();
            }
        }
        for chain in &mut self.chains {
            chain.reset();
        }
        self.alignment.reset();
        self.stage.reset();
        self.held.clear();
        self.modulation.reset();
        self.mono = None;
        self.last_pitch = None;
        self.clock = 0;
        self.struck = 0;
    }

    /// ⛔ Every smoothed value to where its control is, now (CRD16).
    pub fn settle(&mut self) {
        self.output = self.output_target();
    }

    /// The output gain the control asks for.
    fn output_target(&self) -> f64 {
        10.0_f64.powf(self.params[core::LEVEL] / 20.0)
    }

    /// ⛔ **Move one control.** Clamped once, here. An index the synth does not have is ignored.
    pub fn set_param(&mut self, index: usize, value: f64) {
        if let (Some(param), Some(slot), Some(travel)) = (
            PARAMS.get(index),
            self.params.get_mut(index),
            self.travels.get_mut(index),
        ) {
            *slot = param.clamp(value);
            *travel = param.travel_of(*slot);
            if index == tuning_params::index(tuning_params::CONCERT)
                || index == tuning_params::index(tuning_params::TUNING)
            {
                self.apply_tuning();
            }
        }
    }

    /// ⛔ The tuning as the *Tuning* and *Concert Pitch* controls ask (TASK-672): equal
    /// temperament, the patch's scale at the note, or its scale after modulation. A copy, no
    /// allocation: the audio thread may move either control.
    fn apply_tuning(&mut self) {
        let concert = self.params[tuning_params::index(tuning_params::CONCERT)];
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let mode = self.params[tuning_params::index(tuning_params::TUNING)]
            .round()
            .max(0.0) as usize;
        self.tuning = match mode {
            0 => Tuning::equal(concert),
            _ => self.file_tuning.applied(concert, mode == 2),
        };
    }

    /// One control's value.
    #[must_use]
    pub fn param(&self, index: usize) -> f64 {
        self.params.get(index).copied().unwrap_or(0.0)
    }

    /// ⛔ The factory tables (the selector's order) and the sub's shapes. Off the audio thread;
    /// the old ones leave on the caller's thread.
    pub fn set_factory_tables(&mut self, tables: Vec<Arc<Wavetable>>, sub: Arc<Wavetable>) {
        self.factory = tables;
        self.sub_table = Some(sub);
    }

    /// ⛔ **Oscillator `oscillator`'s own file's table.** Off the audio thread: the one it
    /// replaces is handed back to be dropped there.
    pub fn set_table(
        &mut self,
        oscillator: usize,
        table: Option<Arc<Wavetable>>,
    ) -> Option<Arc<Wavetable>> {
        self.files
            .get_mut(oscillator)
            .and_then(|slot| std::mem::replace(slot, table))
    }

    /// ⛔ Install a kind (TASK-664–666's, made in `wavelyne_dsp`), prepared. Off the audio
    /// thread; the old one is handed back.
    pub fn set_kind(
        &mut self,
        oscillator: usize,
        kind: KindId,
        mut instance: Box<dyn OscKind>,
    ) -> Option<Box<dyn OscKind>> {
        instance.prepare(self.rate, SLOTS);
        let kinds = self.kinds.get_mut(oscillator)?;
        Some(std::mem::replace(&mut kinds[kind as usize], instance))
    }

    /// ⛔ A kind of one oscillator, to hand it data off the audio thread.
    pub fn kind_mut(
        &mut self,
        oscillator: usize,
        kind: KindId,
    ) -> Option<&mut (dyn OscKind + 'static)> {
        self.kinds
            .get_mut(oscillator)
            .map(|kinds| kinds[kind as usize].as_mut())
    }

    /// ⛔ Install filter model `model` in both units and both morphs (TASK-668's, made in
    /// `wavelyne_dsp`), prepared. Off the audio thread. A model past the end is appended.
    pub fn set_filter_model(&mut self, model: usize, make: &dyn Fn() -> Box<dyn FilterModel>) {
        for unit in &mut self.filters {
            let mut instance = make();
            instance.prepare(self.rate, SLOTS);
            if model < unit.len() {
                unit[model] = instance;
            } else {
                unit.push(instance);
            }
        }
    }

    /// ⛔ **What a filter type does, as the face draws it** (TASK-668): the response of type
    /// `type_index` ([`filter::TYPE_NAMES`]) at `freq` hertz with `settings` (its mode is the
    /// type's own), in decibels, from the very instance that plays it.
    #[must_use]
    pub fn filter_response_db(
        &self,
        type_index: usize,
        settings: &filter::FilterSettings,
        freq: f64,
    ) -> f64 {
        let kind = filter::type_at(type_index);
        let settings = filter::FilterSettings {
            mode: kind.mode,
            ..*settings
        };
        self.filters[0]
            .get(kind.model)
            .map_or(0.0, |model| model.response_db(&settings, freq))
    }

    /// ⛔ Install a bus's effects chain (TASK-671), prepared. Off the audio thread; the old one
    /// is handed back.
    pub fn set_chain(&mut self, bus: Bus, mut chain: Box<dyn EffectChain>) -> Box<dyn EffectChain> {
        chain.prepare(self.rate, self.max_block);
        let old = std::mem::replace(&mut self.chains[bus as usize], chain);
        self.align();
        old
    }

    /// ⛔ The alignment sized for the bus chains as they are now (TASK-671). Off the audio
    /// thread. ⚠ A chain changed through [`Self::chain_mut`] in a way that moves its latency is
    /// installed again with [`Self::set_chain`], which calls this.
    fn align(&mut self) {
        let bus1 = self.chains[Bus::Bus1 as usize].latency();
        let bus2 = self.chains[Bus::Bus2 as usize].latency();
        self.alignment.size(bus1, bus2);
    }

    /// ⛔ A bus's chain, to hand it devices off the audio thread.
    pub fn chain_mut(&mut self, bus: Bus) -> &mut (dyn EffectChain + 'static) {
        self.chains[bus as usize].as_mut()
    }

    /// ⛔ Install the note stage (TASK-670), prepared. Off the audio thread.
    pub fn set_note_stage(&mut self, mut stage: Box<dyn NoteStage>) -> Box<dyn NoteStage> {
        stage.prepare(self.rate, self.max_block);
        std::mem::replace(&mut self.stage, stage)
    }

    /// ⛔ The note stage, to hand it patterns off the audio thread.
    pub fn note_stage_mut(&mut self) -> &mut (dyn NoteStage + 'static) {
        self.stage.as_mut()
    }

    /// ⛔ The patch's tuning (TASK-672: a Scala scale on its keyboard map, kept against
    /// A4 = 440 Hz), applied as the *Tuning* and *Concert Pitch* controls say. Off the audio
    /// thread.
    pub fn set_tuning(&mut self, tuning: Tuning) {
        self.file_tuning = tuning;
        self.apply_tuning();
    }

    /// The tuning the voices play in now.
    #[must_use]
    pub const fn tuning(&self) -> &Tuning {
        &self.tuning
    }

    /// ⛔ The matrix. Off the audio thread.
    pub fn set_matrix(&mut self, matrix: Matrix) {
        self.matrix = matrix;
    }

    /// The matrix.
    #[must_use]
    pub const fn matrix(&self) -> &Matrix {
        &self.matrix
    }

    /// ⛔ **The patch's drawings** (TASK-669: drawn LFOs and paths, the multi-segment
    /// envelopes, the trackers' curves, the voice table). Off the audio thread: the ones they
    /// replace are handed back to be dropped there.
    pub fn set_modulation(&mut self, data: Arc<ModData>) -> Arc<ModData> {
        std::mem::replace(&mut self.modulation.data, data)
    }

    /// The patch's drawings.
    #[must_use]
    pub fn modulation(&self) -> &ModData {
        &self.modulation.data
    }

    /// ⛔ How many voices are sounding (released ones included, fading ones not).
    #[must_use]
    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|voice| voice.counts()).count()
    }

    /// ⛔⛔ **What a face shows of the synth now** (TASK-674): how many voices sound, and the
    /// newest one's note, oscillator positions, envelope levels, LFO values and filter cutoffs,
    /// as its last tick left them — or nothing of a voice while none sounds. ⚠ The audio
    /// thread may ask it (`StockDevice::readings`): reads and a walk of the slots, nothing else.
    #[must_use]
    pub fn glance(&self) -> Glance {
        let voices = self.active_voices();
        let newest = self
            .voices
            .iter()
            .filter(|voice| voice.counts())
            .max_by_key(|voice| voice.order);
        newest.map_or(
            Glance {
                voices,
                ..Glance::default()
            },
            |voice| Glance {
                voices,
                ..voice.glance(&self.modulation.uses)
            },
        )
    }

    /// ⛔ How late the synth's output is: its master chain's latency, and the buses' together
    /// when either is late (the [`Alignment`] lines every path up behind them).
    #[must_use]
    pub fn latency(&self) -> u32 {
        self.chains[Bus::Master as usize]
            .latency()
            .saturating_add(self.alignment.latency())
    }

    /// The sample rate.
    #[must_use]
    pub const fn rate(&self) -> f64 {
        self.rate
    }

    /// The table an oscillator plays now, by its selector.
    fn table_index(&self, oscillator: usize) -> usize {
        let value = self.params[osc_params::index(oscillator, osc_params::TABLE)];
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = value.round().max(0.0) as usize;
        index
    }

    /// ⛔⛔ **Render one block.** `events` in time order, frames inside the block. The audio
    /// thread: nothing allocated, freed or locked.
    pub fn render(
        &mut self,
        events: &[TimedEvent],
        transport: &Transport,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let frames = left.len().min(right.len());
        left[frames..].fill(0.0);
        right[frames..].fill(0.0);
        self.seed = transport.seed;
        let mut start = 0;
        let mut beat = transport.beat;
        while start < frames {
            let len = self.max_block.min(frames - start);
            self.piece.clear();
            for event in events {
                let frame = (event.frame as usize).min(frames - 1);
                if frame >= start && frame < start + len {
                    #[allow(clippy::cast_possible_truncation)]
                    let rebased = (frame - start) as u32;
                    self.piece.push(TimedEvent::at(rebased, event.event));
                }
            }
            let piece_transport = Transport { beat, ..*transport };
            self.render_piece(
                len,
                &piece_transport,
                &mut left[start..start + len],
                &mut right[start..start + len],
            );
            beat += len as f64 * transport.beats_per_sample();
            start += len;
        }
    }

    /// One piece, no longer than `max_block`.
    #[allow(clippy::too_many_lines)]
    fn render_piece(
        &mut self,
        len: usize,
        transport: &Transport,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        self.staged.clear();
        self.stage.process(
            self.piece.as_slice(),
            &mut self.staged,
            len,
            transport,
            &self.params,
        );
        self.staged.sort();
        // ⛔ The sources the voices work out this piece (the controls hold still within it).
        self.modulation.uses = uses_of(&self.matrix, &self.params);
        for buffer in self
            .main
            .iter_mut()
            .chain(self.bus1.iter_mut())
            .chain(self.bus2.iter_mut())
        {
            buffer[..len].fill(0.0);
        }
        let mut position = 0;
        for index in 0..self.staged.len() {
            let event = self.staged.as_slice()[index];
            let frame = (event.frame as usize).min(len);
            if frame > position {
                self.render_voices(position, frame, transport);
                position = frame;
            }
            self.modulation.at = self.clock + frame as u64;
            self.apply(event.event, transport);
        }
        self.render_voices(position, len, transport);

        // ── The buses and the master ─────────────────────────────────────────────────
        let level = |index: usize| self.params[mixer::index(index)] / 100.0;
        let (bus1_level, bus2_level) = (level(mixer::BUS1_LEVEL), level(mixer::BUS2_LEVEL));
        let bus1_to_bus2 = self.params[mixer::index(mixer::BUS1_ROUTE)] >= 0.5;
        let [main_left, main_right] = &mut self.main;
        let [bus1_left, bus1_right] = &mut self.bus1;
        let [bus2_left, bus2_right] = &mut self.bus2;
        let [master_chain, bus1_chain, bus2_chain] = &mut self.chains;
        let aligned = !self.alignment.is_wire();
        if aligned {
            self.alignment.before(
                [&mut main_left[..len], &mut main_right[..len]],
                [&mut bus2_left[..len], &mut bus2_right[..len]],
            );
        }
        if !bus1_chain.is_empty() {
            bus1_chain.process(&mut bus1_left[..len], &mut bus1_right[..len], transport);
        }
        for i in 0..len {
            let (l, r) = (bus1_left[i] * bus1_level, bus1_right[i] * bus1_level);
            if bus1_to_bus2 {
                bus2_left[i] += l;
                bus2_right[i] += r;
                if aligned {
                    self.alignment.bus1_return(0.0, 0.0);
                }
            } else if aligned {
                let (l, r) = self.alignment.bus1_return(l, r);
                main_left[i] += l;
                main_right[i] += r;
            } else {
                main_left[i] += l;
                main_right[i] += r;
            }
        }
        if !bus2_chain.is_empty() {
            bus2_chain.process(&mut bus2_left[..len], &mut bus2_right[..len], transport);
        }
        for i in 0..len {
            main_left[i] += bus2_left[i] * bus2_level;
            main_right[i] += bus2_right[i] * bus2_level;
        }
        if !master_chain.is_empty() {
            master_chain.process(&mut main_left[..len], &mut main_right[..len], transport);
        }
        let target = 10.0_f64.powf(self.params[core::LEVEL] / 20.0);
        for i in 0..len {
            self.output = (self.output - target) * self.output_coefficient + target;
            if (self.output - target).abs() < 1e-12 {
                self.output = target;
            }
            let (l, r) = (main_left[i] * self.output, main_right[i] * self.output);
            left[i] = if l.is_finite() { l } else { 0.0 };
            right[i] = if r.is_finite() { r } else { 0.0 };
        }
        self.clock += len as u64;
    }

    /// Every sounding voice from `from` to `to` of the piece.
    fn render_voices(&mut self, from: usize, to: usize, transport: &Transport) {
        if to <= from {
            return;
        }
        let indices = [0, 1, 2].map(|oscillator| self.table_index(oscillator));
        let (files, factory) = (&self.files, &self.factory);
        let tables = [0, 1, 2].map(|oscillator| match indices[oscillator] {
            0 => files[oscillator].as_deref(),
            index => factory.get(index - 1).map(Arc::as_ref),
        });
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let tier = (self.params[core::OVERSAMPLING].round().max(0.0) as usize).min(2);
        let active = self.active_voices();
        let shared = Shared {
            rate: self.rate,
            params: &self.params,
            travels: &self.travels,
            matrix: &self.matrix,
            tables,
            sub_table: self.sub_table.as_deref(),
            noise: &self.noise_bank,
            tuning: &self.tuning,
            globals: self.globals,
            factor: core::FACTORS[tier],
            now: self.clock + from as u64,
            tempo_bpm: transport.tempo_bpm,
            modulation: self.modulation.shared(
                self.seed,
                active,
                transport.beat,
                self.clock,
                transport.beats_per_sample(),
            ),
        };
        let mut devices = Devices {
            kinds: &mut self.kinds,
            sub: &mut self.sub,
            noise: &mut self.noise_player,
            filters: &mut self.filters,
        };
        let [main_left, main_right] = &mut self.main;
        let [bus1_left, bus1_right] = &mut self.bus1;
        let [bus2_left, bus2_right] = &mut self.bus2;
        let mut outputs = Outputs {
            main: [&mut main_left[from..to], &mut main_right[from..to]],
            bus1: [&mut bus1_left[from..to], &mut bus1_right[from..to]],
            bus2: [&mut bus2_left[from..to], &mut bus2_right[from..to]],
        };
        for (slot, voice) in self.voices.iter_mut().enumerate() {
            if voice.is_active() {
                voice.render(
                    to - from,
                    &shared,
                    &mut devices,
                    &mut self.scratch,
                    &mut outputs,
                    slot,
                );
            }
        }
    }

    /// The voice mode.
    fn mode(&self) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let mode = self.params[core::VOICE_MODE].round().max(0.0) as usize;
        mode
    }

    /// ⛔ One event.
    fn apply(&mut self, event: NoteEvent, transport: &Transport) {
        match event {
            NoteEvent::On {
                note,
                velocity,
                pan,
                fine,
            } => {
                let velocity = if velocity.is_finite() {
                    f64::from(velocity).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let pan = if pan.is_finite() { f64::from(pan) } else { 0.0 };
                let fine = if fine.is_finite() {
                    f64::from(fine)
                } else {
                    0.0
                };
                let note = note.min(127);
                // ⛔ TASK-672: a key the keyboard map leaves unplayed, or a note no layer takes,
                // starts nothing — and so is no key modulation hears either (TASK-669).
                let mask = crate::layers::mask(&self.params, note, velocity);
                if !self.tuning.plays(note) || mask == 0 {
                    return;
                }
                self.modulation.note_on(note);
                let slot = if self.mode() == 0 {
                    self.poly_on(note, velocity, pan, fine, transport)
                } else {
                    self.mono_on(note, velocity, pan, fine, transport)
                };
                self.voices[slot].mask = mask;
            }
            NoteEvent::Off {
                note,
                release_scale,
            } => {
                let scale = f64::from(release_scale);
                self.modulation.note_off(note);
                if self.mode() == 0 {
                    for voice in &mut self.voices {
                        if voice.life == Life::Held && voice.note == note {
                            voice.release(scale);
                        }
                    }
                } else {
                    self.mono_off(note, scale);
                }
            }
            NoteEvent::AllOff => {
                for voice in &mut self.voices {
                    voice.release(1.0);
                }
                self.held.clear();
                self.modulation.all_off();
            }
            NoteEvent::Pressure { note, amount } => {
                self.express(note, Some(f64::from(amount)), None, None);
            }
            NoteEvent::Timbre { note, amount } => {
                self.express(note, None, Some(f64::from(amount)), None);
            }
            NoteEvent::Bend { note, semitones } => {
                self.express(note, None, None, Some(f64::from(semitones)));
            }
            NoteEvent::WheelBend {
                semitones,
                position,
            } => {
                if semitones.is_finite() && position.is_finite() {
                    self.globals.bend = f64::from(semitones).clamp(-96.0, 96.0);
                    self.globals.bend_position = f64::from(position).clamp(-1.0, 1.0);
                }
            }
            NoteEvent::ModWheel(amount) => {
                if amount.is_finite() {
                    self.globals.mod_wheel = f64::from(amount).clamp(0.0, 1.0);
                }
            }
            NoteEvent::ChannelPressure(amount) => {
                if amount.is_finite() {
                    self.globals.aftertouch = f64::from(amount).clamp(0.0, 1.0);
                }
            }
        }
    }

    /// Per-note expression for every voice playing `note`.
    fn express(&mut self, note: u8, pressure: Option<f64>, timbre: Option<f64>, bend: Option<f64>) {
        for voice in &mut self.voices {
            if voice.counts() && voice.note == note {
                voice.express(pressure, timbre, bend);
            }
        }
    }

    /// ⛔ The glide from `from` to `to`, by the glide controls.
    fn glide(&self, from: Option<f64>, to: f64, allowed: bool) -> Glide {
        let time = self.params[core::GLIDE] / 1_000.0;
        let curve = self.params[core::GLIDE_CURVE] / 100.0;
        let scaled = self.params[core::GLIDE_SCALED] >= 0.5;
        match from {
            Some(from) if allowed && time > 0.0 && (from - to).abs() > 1e-9 => {
                let seconds = if scaled {
                    time * (from - to).abs() / 12.0
                } else {
                    time
                };
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let length = (seconds * self.rate).round() as u64;
                Glide {
                    from,
                    to,
                    start: 0,
                    length,
                    curve,
                }
            }
            _ => Glide {
                from: to,
                to,
                start: 0,
                length: 0,
                curve,
            },
        }
    }

    /// Whether a glide needs a key held (Legato Glide).
    fn legato_only(&self) -> bool {
        self.params[core::GLIDE_LEGATO] >= 0.5
    }

    /// ⛔ The voice to steal: the quietest released, then the oldest held.
    fn victim(&self) -> Option<usize> {
        let released = self
            .voices
            .iter()
            .enumerate()
            .filter(|(_, voice)| voice.life == Life::Released)
            .min_by(|a, b| a.1.envelope.level().total_cmp(&b.1.envelope.level()))
            .map(|(slot, _)| slot);
        released.or_else(|| {
            self.voices
                .iter()
                .enumerate()
                .filter(|(_, voice)| voice.life == Life::Held)
                .min_by_key(|(_, voice)| voice.order)
                .map(|(slot, _)| slot)
        })
    }

    /// ⛔ A free slot: an idle one, or the fade nearest its end, cut.
    fn free_slot(&mut self) -> usize {
        if let Some(slot) = self
            .voices
            .iter()
            .position(|voice| voice.life == Life::Idle)
        {
            return slot;
        }
        let slot = self
            .voices
            .iter()
            .enumerate()
            .min_by_key(|(_, voice)| match voice.life {
                Life::Fading { left, .. } => u64::from(left),
                _ => u64::MAX,
            })
            .map_or(0, |(slot, _)| slot);
        self.voices[slot].life = Life::Idle;
        slot
    }

    /// Strike `strike` on a free slot.
    fn strike(&mut self, strike: Strike, transport: &Transport) -> usize {
        let slot = self.free_slot();
        let tables = [None, None, None];
        let shared = Shared {
            rate: self.rate,
            params: &self.params,
            travels: &self.travels,
            matrix: &self.matrix,
            tables,
            sub_table: None,
            noise: &self.noise_bank,
            tuning: &self.tuning,
            globals: self.globals,
            factor: 1,
            now: self.clock,
            tempo_bpm: transport.tempo_bpm,
            modulation: self.modulation.shared(
                self.seed,
                0,
                transport.beat,
                self.clock,
                transport.beats_per_sample(),
            ),
        };
        let mut devices = Devices {
            kinds: &mut self.kinds,
            sub: &mut self.sub,
            noise: &mut self.noise_player,
            filters: &mut self.filters,
        };
        self.voices[slot].strike(&strike, &mut devices, slot, &shared);
        slot
    }

    /// The next strike's order, seed and alternation.
    fn next_strike(
        &mut self,
        note: u8,
        velocity: f64,
        pan: f64,
        fine: f64,
        glide: Glide,
    ) -> Strike {
        self.struck += 1;
        let seed = self
            .seed
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(self.struck.wrapping_mul(0xBF58_476D_1CE4_E5B9));
        Strike {
            note,
            velocity,
            pan,
            fine,
            order: self.struck,
            seed,
            alternate: if self.struck % 2 == 1 { 1.0 } else { -1.0 },
            glide,
        }
    }

    /// ⛔ A note, poly. Answers the slot it sounds in.
    fn poly_on(
        &mut self,
        note: u8,
        velocity: f64,
        pan: f64,
        fine: f64,
        transport: &Transport,
    ) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let limit = (self.params[core::VOICES].round().max(1.0) as usize).min(MAX_VOICES);
        while self.active_voices() >= limit {
            let Some(slot) = self.victim() else { break };
            let rate = self.rate;
            self.voices[slot].steal(rate);
        }
        let target = self.tuning.note_target(note);
        let held = self.voices.iter().any(|voice| voice.life == Life::Held);
        let allowed = !self.legato_only() || held;
        let glide = self.glide(self.last_pitch, target, allowed);
        let strike = self.next_strike(note, velocity, pan, fine, glide);
        let slot = self.strike(strike, transport);
        self.last_pitch = Some(target);
        slot
    }

    /// ⛔ A note, mono or legato. Answers the slot it sounds in.
    fn mono_on(
        &mut self,
        note: u8,
        velocity: f64,
        pan: f64,
        fine: f64,
        transport: &Transport,
    ) -> usize {
        let was_held = self.held.len > 0;
        self.held.press(note, velocity);
        let target = self.tuning.note_target(note);
        let legato = self.mode() == 2;
        let allowed = !self.legato_only() || was_held;
        let sounding = self.mono.filter(|slot| self.voices[*slot].counts());
        let slot = if let Some(slot) = sounding {
            let from = Some(self.voices[slot].pitch);
            let glide = self.glide(from, target, allowed);
            // ⚠ Legato does not retrigger over a held key; a key struck after a release does.
            let retrigger = !(legato && was_held);
            self.voices[slot].renote(note, velocity, glide, retrigger);
            slot
        } else {
            for voice in &mut self.voices {
                if voice.counts() {
                    let rate = self.rate;
                    voice.steal(rate);
                }
            }
            let glide = self.glide(self.last_pitch, target, allowed);
            let strike = self.next_strike(note, velocity, pan, fine, glide);
            let slot = self.strike(strike, transport);
            self.mono = Some(slot);
            slot
        };
        self.last_pitch = Some(target);
        slot
    }

    /// ⛔ A key let go, mono or legato: back to the last key still held, or released.
    fn mono_off(&mut self, note: u8, scale: f64) {
        self.held.lift(note);
        let Some(slot) = self.mono.filter(|slot| self.voices[*slot].counts()) else {
            return;
        };
        if self.voices[slot].note != note {
            return;
        }
        if let Some((back, velocity)) = self.held.last() {
            let target = self.tuning.note_target(back);
            let glide = self.glide(Some(self.voices[slot].pitch), target, true);
            self.voices[slot].renote(back, velocity, glide, false);
            self.voices[slot].mask = crate::layers::mask(&self.params, back, velocity);
            self.last_pitch = Some(target);
        } else {
            self.voices[slot].release(scale);
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod modulation_tests;

#[cfg(test)]
mod cost_tests;
