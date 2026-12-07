//! ⛔⛔ **Wavelyne Wavetable's Sample, Multisample and Granular kinds** (Phase M14: TASK-664,
//! TASK-665) — written here rather than in the engine because each reads what only this crate
//! has (`crate::sample`'s band-limited head and `SampleData`, Wavelyne Grain Layers' grain
//! reader, MIDI Master's library), and **installed into the engine** off the audio thread
//! ([`install`]).
//!
//! | kind | file | what it plays |
//! |---|---|---|
//! | Sample | [`sample`] | the oscillator's own file, through [`player`] |
//! | Multisample | [`multisample`] | a library instrument rendered into zones, through [`player`] |
//! | Granular | [`granular`] | grains of the oscillator's own file |
//!
//! ## Where the data comes from
//!
//! - **A file**: the oscillator's slot (`osc1_sample` …, [`FIRST_SLOT`] onwards) — a producer's
//!   own sample, decoded by the app and handed over in `load_sample`.
//! - **What a control cannot hold**: the state blob's `SMPL` section — each oscillator's root,
//!   slices, non-destructive edits, and the library instrument (with its layout) its
//!   multisample is rendered from.
//!
//! [`Kinds`] holds both as they came and builds what the kinds play ([`source::Source`],
//! [`multisample::Multisample`]) whenever either changes — **off the audio thread**, and the
//! pieces it replaces are dropped there too.

pub mod granular;
pub mod multisample;
pub mod player;
pub mod sample;
pub mod source;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use wavelyne_wavetable::osc::KindId;
use wavelyne_wavetable::state::sample::SampleZones;
use wavelyne_wavetable::{Engine, OSCILLATORS};

use crate::sample::SampleData;
use granular::GranularKind;
use multisample::MultisampleKind;
use sample::SampleKind;
use source::Source;

/// ⛔ **The first of the oscillators' sample slots**, after their three table slots: oscillator
/// `n`'s is `FIRST_SLOT + n` in `SAMPLE_SLOTS`.
pub const FIRST_SLOT: usize = 3;

/// ⛔ **Every oscillator's Sample, Multisample and Granular kind, installed** — empty, so silent
/// (and skipped) until they are handed something. Off the audio thread.
pub fn install(engine: &mut Engine) {
    for oscillator in 0..OSCILLATORS {
        drop(engine.set_kind(oscillator, KindId::Sample, Box::<SampleKind>::default()));
        drop(engine.set_kind(
            oscillator,
            KindId::Multisample,
            Box::<MultisampleKind>::default(),
        ));
        drop(engine.set_kind(oscillator, KindId::Granular, Box::<GranularKind>::default()));
    }
}

/// ⛔ **What the kinds are handed, as the device was handed it.**
#[derive(Default)]
pub struct Kinds {
    /// Each oscillator's file, as it came.
    files: [Option<Arc<SampleData>>; OSCILLATORS],
    /// The `SMPL` section, as it came.
    zones: SampleZones,
}

/// The kind `K` of `oscillator`, to hand it data.
fn kind<K: 'static>(engine: &mut Engine, oscillator: usize, id: KindId) -> Option<&mut K> {
    engine
        .kind_mut(oscillator, id)
        .and_then(|kind| kind.as_any_mut().downcast_mut::<K>())
}

impl Kinds {
    /// ⛔ **A file into oscillator `oscillator`'s slot** (`None` empties it). Off the audio thread.
    pub fn load_sample(
        &mut self,
        engine: &mut Engine,
        oscillator: usize,
        file: Option<Arc<SampleData>>,
    ) {
        let Some(slot) = self.files.get_mut(oscillator) else {
            return;
        };
        let replaced = std::mem::replace(slot, file);
        self.rebuild_source(engine, oscillator);
        drop(replaced);
    }

    /// ⛔ **The `SMPL` section** — every oscillator's source rebuilt whose data moved, every
    /// library multisample rendered (or found made) whose instrument or layout moved. Off the
    /// audio thread.
    pub fn load_state(&mut self, engine: &mut Engine, zones: &SampleZones) {
        let previous = std::mem::replace(&mut self.zones, zones.clone());
        for oscillator in 0..OSCILLATORS {
            let (was, now) = (
                &previous.oscillators[oscillator],
                &zones.oscillators[oscillator],
            );
            let source_moved = was.root.to_bits() != now.root.to_bits()
                || was.slices != now.slices
                || was.operations != now.operations;
            if source_moved {
                self.rebuild_source(engine, oscillator);
            }
            let library_moved = was.instrument != now.instrument || was.layout != now.layout;
            if library_moved {
                self.rebuild_multisample(engine, oscillator);
            }
        }
    }

    /// The source oscillator `oscillator` plays, built from its file and its data, handed to its
    /// Sample and Granular kinds.
    fn rebuild_source(&self, engine: &mut Engine, oscillator: usize) {
        let source = self.files[oscillator]
            .as_ref()
            .map(|file| Arc::new(Source::build(file, &self.zones.oscillators[oscillator])));
        let mut replaced = Vec::new();
        if let Some(sample) = kind::<SampleKind>(engine, oscillator, KindId::Sample) {
            replaced.push(sample.set_source(source.clone()));
        }
        if let Some(granular) = kind::<GranularKind>(engine, oscillator, KindId::Granular) {
            replaced.push(granular.set_source(source));
        }
        drop(replaced);
    }

    /// Oscillator `oscillator`'s library multisample, rendered (or found made) and handed to its
    /// Multisample kind; none when it names no instrument.
    fn rebuild_multisample(&self, engine: &mut Engine, oscillator: usize) {
        let data = &self.zones.oscillators[oscillator];
        let multisample = if data.instrument.is_empty() {
            None
        } else {
            multisample::prepared(&data.instrument, &data.layout)
        };
        if let Some(kind) = kind::<MultisampleKind>(engine, oscillator, KindId::Multisample) {
            drop(kind.set_multisample(multisample));
        }
    }
}
