//! ⛔⛔ **`Wavelyne Wavetable` — the flagship synth** (Phase M14: TASK-661, TASK-662, TASK-667;
//! `build-prompts-guide.md` § F-44).
//!
//! ▶ **A thin host.** The engine is `wavelyne_wavetable` — Wavelyne's own crate, below this one
//! (the owner's answer to TASK-660) — and this device hands it what only this crate has: the
//! controls as the roster's [`crate::device::ParamSpec`]s ([`params`]), its notes converted from
//! [`NoteMessage`], its tables built through the crate's one FFT ([`tables`]), a producer's own
//! table files through its three slots, and its patch data through [`StockDevice::load_state`].
//!
//! ## What it plays
//!
//! Three oscillators (each one of five kinds: wavetable; sample, multisample and granular
//! ([`kinds`], TASK-664/665); spectral ([`spectral`], TASK-666)), a sub and a noise source, unison
//! to 16, two warp slots of 41 warps, two filters of 111 types each with a morph into a second
//! type (TASK-668; the frequency-shifting types on [`crate::freqshift`] installed from
//! [`filters`]), two effect buses and the master, 32 voices poly, mono or legato with portamento.
//! Every number a producer moves is a control; the matrix and the rest of the patch are its own
//! data.
//!
//! ## ⛔ Its seams, for the builders after M14's first
//!
//! `crates/wavelyne-wavetable/SEAMS.md`. What lives HERE rather than in the engine: anything
//! that needs this crate — a kind on `crate::sample`'s read heads or `crate::granular`
//! (`kinds/` here, installed with `Engine::set_kind`), filter models on `crate::filter`, the
//! effects racks hosting Wavelyne's own devices through [`crate::registry::build`] (installed with
//! `Engine::set_chain`).
//!
//! ## Its latency
//!
//! The master rack's, and the buses' together when either bus rack is late (the engine lines the
//! buses up against the dry path) — nothing until a device with latency is hosted: the
//! oscillators' own oversampling comes down through a minimum-phase decimator that delays nothing
//! measurable.
//!
//! ## Its effects racks (TASK-671)
//!
//! [`rack`]: the master, bus 1 and bus 2, each a chain of Wavelyne's own devices hosted inside
//! (bit-identical to the same device on a track), splitters, a convolver, a frequency shifter and
//! the synth's filter as an effect — built here from the patch's `FXRK` data, off the audio
//! thread, and handed the synth's own context, macros and wheels each block.

pub mod filters;
pub mod kinds;
pub mod params;
pub mod rack;
pub mod spectral;
pub mod tables;

/// ⛔ The engine itself, for the app and the face (its state blob, its matrix, its index map)
/// without a second dependency on it.
pub use wavelyne_wavetable as engine;

use std::sync::Arc;

use wavelyne_wavetable::event::{EventBuffer, NoteEvent, TimedEvent, Transport, MAX_EVENTS};
use wavelyne_wavetable::mixer::{Bus, EffectChain, EmptyChain};
use wavelyne_wavetable::modulation::ModData;
use wavelyne_wavetable::note_stage::NoteSequencer;
use wavelyne_wavetable::osc::KindId;
use wavelyne_wavetable::params::modulation;
use wavelyne_wavetable::state::rack::{Rack, SOURCES, SOURCE_MOD_WHEEL, SOURCE_PRESSURE};
use wavelyne_wavetable::state::PatchState;
use wavelyne_wavetable::{Engine, OSCILLATORS};

use crate::device::{
    release_stretch, Block, DeviceSpec, Expression, NoteAxes, NoteMessage, StockDevice, READINGS,
};
use crate::devices::Params;
use crate::sample::{SampleData, SampleSlot};

/// ⛔ The file slots: each oscillator's own table, read when its *Table* selector is on
/// "From File" (⚠ a producer's own `.wav` in the common layout, frames of 2,048 samples, a single
/// cycle shorter than a frame, or a table the editor exported — `tables::editor`, TASK-663); then
/// each oscillator's own sample for its Sample and Granular kinds (TASK-664/665); then each
/// oscillator's spectral sample, what its Spectral kind resynthesises (TASK-666); then the effects
/// racks' four impulse files (TASK-671), which a convolver plays as "Own Impulse 1-4".
/// ⚠ A slot is stored by its id, and routed by its id ([`StockDevice::load_sample`]), so the
/// order is free.
pub const SAMPLE_SLOTS: &[SampleSlot] = &[
    SampleSlot::new("osc1_table", "Osc 1 Table"),
    SampleSlot::new("osc2_table", "Osc 2 Table"),
    SampleSlot::new("osc3_table", "Osc 3 Table"),
    // ⛔ TASK-664/665: each oscillator's own sample, for its Sample and Granular kinds
    // (`kinds::FIRST_SLOT` onwards).
    SampleSlot::new("osc1_sample", "Osc 1 Sample"),
    SampleSlot::new("osc2_sample", "Osc 2 Sample"),
    SampleSlot::new("osc3_sample", "Osc 3 Sample"),
    // ⛔ TASK-666: each oscillator's spectral sample.
    SampleSlot::new("osc1_spectral", "Osc 1 Spectral Sample"),
    SampleSlot::new("osc2_spectral", "Osc 2 Spectral Sample"),
    SampleSlot::new("osc3_spectral", "Osc 3 Spectral Sample"),
    // ⛔ TASK-671: the effects racks' impulse files.
    SampleSlot::new("fx_impulse1", "Impulse File 1"),
    SampleSlot::new("fx_impulse2", "Impulse File 2"),
    SampleSlot::new("fx_impulse3", "Impulse File 3"),
    SampleSlot::new("fx_impulse4", "Impulse File 4"),
];

/// ⛔ The spectral slots' ids, oscillator by oscillator.
const SPECTRAL_SLOTS: [&str; OSCILLATORS] = ["osc1_spectral", "osc2_spectral", "osc3_spectral"];

/// ⛔ The table slots' ids, oscillator by oscillator.
const TABLE_SLOTS: [&str; OSCILLATORS] = ["osc1_table", "osc2_table", "osc3_table"];

/// ⛔ The Sample and Granular kinds' slots' ids, oscillator by oscillator (TASK-664/665).
const SAMPLE_KIND_SLOTS: [&str; OSCILLATORS] = ["osc1_sample", "osc2_sample", "osc3_sample"];

/// Where each live reading sits ([`StockDevice::readings`]).
pub mod reading {
    /// How many voices are sounding now.
    pub const VOICES: usize = 0;
}

/// ⛔ The device.
pub struct Wavetable {
    /// Every control, clamped once.
    params: Params,
    /// The engine.
    engine: Engine,
    /// One block's notes, as the engine's events.
    events: EventBuffer,
    /// The sample rate.
    rate: f64,
    /// The longest block.
    max_block: usize,
    /// Whether the patch carries data a recipe line cannot hold.
    custom: bool,
    /// ⛔ The effects racks as data (TASK-671), built into the engine's chains.
    racks: Rack,
    /// The producer's own impulse files the racks' convolvers play.
    files: rack::Files,
    /// The mod wheel and channel pressure, as the track last moved them (rack modulation).
    wheels: (f64, f64),
    /// One block's note-on frames, for the racks.
    note_ons: [u32; rack::MAX_NOTE_ONS],
    /// ⛔ What the Sample, Multisample and Granular kinds are handed (TASK-664, TASK-665).
    kinds: kinds::Kinds,
}

impl Wavetable {
    /// ⛔ At its defaults, its factory tables installed. Off the audio thread.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let mut engine = Engine::new();
        let factory = tables::factory();
        engine.set_factory_tables(factory.tables.clone(), Arc::clone(&factory.sub));
        // ⛔ The filter models on this crate's DSP (TASK-668: the frequency shifter).
        filters::install(&mut engine);
        kinds::install(&mut engine);
        // ⛔ TASK-666: each oscillator's Spectral kind, over the engine's silent placeholder.
        for oscillator in 0..OSCILLATORS {
            let replaced = engine.set_kind(
                oscillator,
                KindId::Spectral,
                Box::new(spectral::SpectralKind::new()),
            );
            drop(replaced);
        }
        Self {
            params: Params::new(spec),
            engine,
            events: EventBuffer::with_capacity(MAX_EVENTS),
            rate: 48_000.0,
            max_block: 512,
            custom: false,
            racks: Rack::default(),
            files: rack::Files::default(),
            wheels: (0.0, 0.0),
            note_ons: [0; rack::MAX_NOTE_ONS],
            kinds: kinds::Kinds::default(),
        }
    }

    /// ⛔ **The three racks built from their data and installed** (TASK-671). Off the audio
    /// thread: each chain the engine hands back is dropped here.
    fn install_racks(&mut self) {
        for (bus, chain) in Bus::ALL.into_iter().zip(&self.racks.chains) {
            let built: Box<dyn EffectChain> = if chain.is_empty() {
                Box::new(EmptyChain)
            } else {
                Box::new(rack::RackChain::new(
                    chain,
                    &self.files,
                    self.rate,
                    self.max_block,
                ))
            };
            let replaced = self.engine.set_chain(bus, built);
            drop(replaced);
        }
    }

    /// ⛔ The racks' modulation sources this block: the macros, the mod wheel, channel pressure.
    fn sources(&self) -> [f64; SOURCES.len()] {
        let mut sources = [0.0; SOURCES.len()];
        for (knob, source) in sources.iter_mut().take(modulation::MACROS).enumerate() {
            *source = self
                .params
                .get(modulation::index(modulation::MACRO1 + knob))
                / 100.0;
        }
        sources[usize::from(SOURCE_MOD_WHEEL)] = self.wheels.0;
        sources[usize::from(SOURCE_PRESSURE)] = self.wheels.1;
        sources
    }

    /// ⛔ Oscillator `oscillator`'s Spectral kind, to hand it data off the audio thread.
    fn spectral(&mut self, oscillator: usize) -> Option<&mut spectral::SpectralKind> {
        self.engine
            .kind_mut(oscillator, KindId::Spectral)?
            .as_any_mut()
            .downcast_mut::<spectral::SpectralKind>()
    }

    /// ⛔ A note message as the engine's event; `None` for what the synth does not hear.
    fn convert(message: NoteMessage) -> Option<NoteEvent> {
        Some(match message {
            NoteMessage::On {
                note,
                velocity,
                place,
            } => NoteEvent::On {
                note,
                velocity,
                pan: place.pan,
                fine: place.fine,
            },
            NoteMessage::Off { note, velocity } => NoteEvent::Off {
                note,
                release_scale: release_stretch(velocity),
            },
            NoteMessage::AllOff => NoteEvent::AllOff,
            // ⚠ A piano's pedal change: nothing to this synth.
            NoteMessage::ChangePedal => return None,
            // ⚠ MPE's three, per note — `NoteMessage::is_expression`: moved, never a note.
            NoteMessage::Pressure { note, amount } => NoteEvent::Pressure { note, amount },
            NoteMessage::Timbre { note, amount } => NoteEvent::Timbre { note, amount },
            NoteMessage::Bend { note, semitones } => NoteEvent::Bend { note, semitones },
            // ⚠ The track's wheels, held until the next move.
            NoteMessage::Channel(expression) => match expression {
                Expression::Bend {
                    semitones,
                    position,
                } => NoteEvent::WheelBend {
                    semitones,
                    position,
                },
                Expression::Modulation { amount } => NoteEvent::ModWheel(amount),
                Expression::Pressure { amount } => NoteEvent::ChannelPressure(amount),
                Expression::Controller { .. } => return None,
            },
        })
    }
}

impl StockDevice for Wavetable {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    /// ⛔ TASK-437T: a note's own timbre and pressure are matrix sources per voice.
    fn note_axes(&self) -> NoteAxes {
        NoteAxes {
            timbre: true,
            pressure: true,
        }
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.rate = crate::devices::usable_rate(sample_rate);
        self.max_block = max_block.max(1);
        // ⚠ Each rack builds itself again here when the rate or the block moved.
        self.engine.prepare(self.rate, self.max_block);
    }

    fn settle(&mut self) {
        self.engine.settle();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        self.engine.set_param(index, self.params.get(index));
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        self.engine.latency()
    }

    fn reset(&mut self) {
        self.engine.reset();
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        #[allow(clippy::cast_precision_loss)]
        let voices = self.engine.active_voices() as f32;
        out[reading::VOICES] = voices;
        true
    }

    /// ⛔ A file into a slot, routed by the slot's id: a producer's own table into an
    /// oscillator's table slot; an oscillator's own sample for its Sample and Granular kinds
    /// (TASK-664/665); a sample into its spectral slot, analysed here (TASK-666); an impulse file
    /// into a rack's slot, the racks then built again so their convolvers play it (TASK-671).
    /// Built here, off the audio thread, and what it replaces dropped here too.
    fn load_sample(&mut self, slot: usize, sample: Option<Arc<SampleData>>) {
        let Some(id) = SAMPLE_SLOTS.get(slot).map(|slot| slot.id) else {
            return;
        };
        if let Some(oscillator) = TABLE_SLOTS.iter().position(|table| *table == id) {
            let table = sample.as_deref().and_then(tables::from_file).map(Arc::new);
            let replaced = self.engine.set_table(oscillator, table);
            drop(replaced);
        } else if let Some(oscillator) = SPECTRAL_SLOTS.iter().position(|slot| *slot == id) {
            let analysis = sample
                .as_ref()
                .and_then(spectral::Analysis::of)
                .map(Arc::new);
            let replaced = self
                .spectral(oscillator)
                .map(|kind| kind.set_sample(analysis));
            drop(replaced);
        } else if let Some(oscillator) = SAMPLE_KIND_SLOTS.iter().position(|slot| *slot == id) {
            self.kinds.load_sample(&mut self.engine, oscillator, sample);
        } else if let Some(impulse) = rack::units::impulse_slot(id) {
            let replaced = std::mem::replace(&mut self.files.impulses[impulse], sample);
            if self.racks.chains.iter().any(|chain| !chain.is_empty()) {
                self.install_racks();
            }
            drop(replaced);
        }
    }

    /// ⛔ The patch's own data, read whole or refused (`wavelyne_wavetable::state`).
    fn load_state(&mut self, state: &[u8]) -> bool {
        let Ok(read) = PatchState::decode(state) else {
            return false;
        };
        // ⚠ The section is checked as it decodes; a tuning that still cannot be built keeps
        // what the synth had.
        let Ok(tuning) = read.tuning.tuning() else {
            return false;
        };
        self.custom = read != PatchState::default();
        self.kinds.load_state(&mut self.engine, &read.samples);
        // ⛔ TASK-669: the drawings (LFOS, ENVS) built here, off the audio thread; the ones
        // they replace dropped here too.
        let drawings = ModData::from_state(&read.lfos, &read.envelopes);
        drop(self.engine.set_modulation(Arc::new(drawings)));
        // ⛔ TASK-666: the drawn masks and the patch's image, to each oscillator's Spectral kind.
        let image = read
            .spectral
            .image
            .as_ref()
            .map(|image| Arc::new(spectral::ImageSource::new(image)));
        for (oscillator, mask) in read.spectral.masks.iter().enumerate() {
            if let Some(kind) = self.spectral(oscillator) {
                kind.set_mask(*mask);
                let replaced = kind.set_image(image.clone());
                drop(replaced);
            }
        }
        self.engine.set_matrix(read.matrix);
        // ⛔ TASK-671: the racks, built here and installed.
        self.racks = read.rack;
        self.install_racks();
        // TASK-670: the arpeggiator's patterns and the clips, into the note stage.
        if let Some(stage) = self
            .engine
            .note_stage_mut()
            .as_any_mut()
            .downcast_mut::<NoteSequencer>()
        {
            stage.set_patterns(read.arpeggios);
            drop(stage.set_clips(read.clips));
        }
        // TASK-672: the scale and its keyboard map, or equal temperament.
        self.engine.set_tuning(tuning.unwrap_or_default());
        // ⚠ `TBLS` (the editor's recipes, TASK-663) is the face's, to open a table as it was
        // made: the tables themselves play from the oscillators' slots, so the sound reads
        // nothing of it — decoding it whole above is its check.
        true
    }

    fn recipe_leaves_out(&self) -> Option<&'static str> {
        self.custom.then_some("wavetablePatch")
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let context = block.context;
        self.events.clear();
        let mut note_ons = 0;
        for note in block.notes {
            match note.message {
                NoteMessage::On { .. } if note_ons < rack::MAX_NOTE_ONS => {
                    self.note_ons[note_ons] = note.frame;
                    note_ons += 1;
                }
                NoteMessage::Channel(Expression::Modulation { amount }) if amount.is_finite() => {
                    self.wheels.0 = f64::from(amount).clamp(0.0, 1.0);
                }
                NoteMessage::Channel(Expression::Pressure { amount }) if amount.is_finite() => {
                    self.wheels.1 = f64::from(amount).clamp(0.0, 1.0);
                }
                _ => {}
            }
            if let Some(event) = Self::convert(note.message) {
                if !self.events.push(TimedEvent::at(note.frame, event)) {
                    break;
                }
            }
        }
        // ⛔ TASK-671: each rack told the synth's own context, its sources and its note-ons.
        let sources = self.sources();
        for bus in Bus::ALL {
            if let Some(chain) = self
                .engine
                .chain_mut(bus)
                .as_any_mut()
                .downcast_mut::<rack::RackChain>()
            {
                chain.take(&context, &sources, &self.note_ons[..note_ons]);
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let beat = context.playhead_ticks as f64 / f64::from(context.ppq.max(1));
        let transport = Transport {
            sample_rate: self.rate,
            tempo_bpm: context.tempo_bpm,
            beat,
            rolling: context.rolling,
            seed: crate::rng::stream(context.seed, "instrument/wavetable").next_u64(),
        };
        let [left, right] = &mut block.lanes;
        self.engine
            .render(self.events.as_slice(), &transport, left, right);
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod playing_tests;

/// ⛔ TASK-673: its factory library — every family covered, every preset played across its range.
#[cfg(test)]
mod library_tests;
