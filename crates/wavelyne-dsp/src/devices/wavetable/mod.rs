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
//! Three oscillators (each one of five kinds: wavetable now; sample, multisample, granular and
//! spectral are their builders' seams), a sub and a noise source, unison to 16, two warp slots of
//! 41 warps, two filters, two effect buses and the master, 32 voices poly, mono or legato with
//! portamento. Every number a producer moves is a control; the matrix and the rest of the patch
//! are its own data.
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
//! The master rack's, which is nothing until a device is hosted in it: the oscillators' own
//! oversampling comes down through a minimum-phase decimator that delays nothing measurable.

pub mod kinds;
pub mod params;
pub mod tables;

/// ⛔ The engine itself, for the app and the face (its state blob, its matrix, its index map)
/// without a second dependency on it.
pub use wavelyne_wavetable as engine;

use std::sync::Arc;

use wavelyne_wavetable::event::{EventBuffer, NoteEvent, TimedEvent, Transport, MAX_EVENTS};
use wavelyne_wavetable::state::PatchState;
use wavelyne_wavetable::{Engine, OSCILLATORS};

use crate::device::{
    release_stretch, Block, DeviceSpec, Expression, NoteAxes, NoteMessage, StockDevice, READINGS,
};
use crate::devices::Params;
use crate::sample::{SampleData, SampleSlot};

/// ⛔ The three file slots: each oscillator's own table, read when its *Table* selector is on
/// "From File". ⚠ A producer's own `.wav` in the common layout (frames of 2,048 samples).
pub const SAMPLE_SLOTS: &[SampleSlot] = &[
    SampleSlot::new("osc1_table", "Osc 1 Table"),
    SampleSlot::new("osc2_table", "Osc 2 Table"),
    SampleSlot::new("osc3_table", "Osc 3 Table"),
    // ⛔ TASK-664/665: each oscillator's own sample, for its Sample and Granular kinds
    // (`kinds::FIRST_SLOT` onwards).
    SampleSlot::new("osc1_sample", "Osc 1 Sample"),
    SampleSlot::new("osc2_sample", "Osc 2 Sample"),
    SampleSlot::new("osc3_sample", "Osc 3 Sample"),
];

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
    /// Whether the patch carries data a recipe line cannot hold.
    custom: bool,
    /// ⛔ What the Sample, Multisample and Granular kinds are handed (TASK-664, TASK-665).
    kinds: kinds::Kinds,
}

impl Wavetable {
    /// ⛔ At its defaults, its factory tables installed. Off the audio thread.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let mut engine = Engine::new();
        let factory = tables::factory();
        engine.set_factory_tables(factory.tables.clone(), Arc::clone(&factory.sub));
        kinds::install(&mut engine);
        Self {
            params: Params::new(spec),
            engine,
            events: EventBuffer::with_capacity(MAX_EVENTS),
            rate: 48_000.0,
            custom: false,
            kinds: kinds::Kinds::default(),
        }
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
        self.engine.prepare(self.rate, max_block.max(1));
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

    /// ⛔ A producer's own table into an oscillator's slot — built here, off the audio thread,
    /// and the table it replaces dropped here too.
    fn load_sample(&mut self, slot: usize, sample: Option<Arc<SampleData>>) {
        if slot >= OSCILLATORS {
            // ⛔ TASK-664/665: an oscillator's own sample.
            if let Some(oscillator) = slot.checked_sub(kinds::FIRST_SLOT) {
                self.kinds.load_sample(&mut self.engine, oscillator, sample);
            }
            return;
        }
        let table = sample.as_deref().and_then(tables::from_file).map(Arc::new);
        let replaced = self.engine.set_table(slot, table);
        drop(replaced);
    }

    /// ⛔ The patch's own data, read whole or refused (`wavelyne_wavetable::state`).
    fn load_state(&mut self, state: &[u8]) -> bool {
        let Ok(read) = PatchState::decode(state) else {
            return false;
        };
        self.custom = read != PatchState::default();
        self.kinds.load_state(&mut self.engine, &read.samples);
        self.engine.set_matrix(read.matrix);
        true
    }

    fn recipe_leaves_out(&self) -> Option<&'static str> {
        self.custom.then_some("wavetablePatch")
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let context = block.context;
        self.events.clear();
        for note in block.notes {
            if let Some(event) = Self::convert(note.message) {
                if !self.events.push(TimedEvent::at(note.frame, event)) {
                    break;
                }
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
