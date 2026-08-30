//! Dispatch layer over the physically-modelled engines.
//!
//! Each engine owns a different voice type with different internal buffers (a
//! waveguide needs delay lines sized for the lowest note; a modal bank needs a
//! mode array). Giving every polyphonic voice one of each would waste a lot of
//! memory across a 32-voice pool, so a voice instead holds a single
//! [`ModelVoice`] built for whichever engine the current patch selects, and it is
//! rebuilt only when the engine actually changes.

use crate::engine_kind::EngineKind;
use crate::patch::ModelParams;
use crate::rng::Rng;

/// One modelled voice, of whichever engine the patch selected.
pub enum ModelVoice {
    Modal(crate::modal::ModalVoice),
    String(crate::string_voice::StringVoice),
    Bowed(crate::bowed::BowedVoice),
    Wind(crate::wind::WindVoice),
    Piano(crate::piano::PianoVoice),
    Reed(crate::reed::ReedVoice),
    Vocal(crate::vocal::VocalVoice),
    DrumMachine(crate::drummachine::DrumMachineVoice),
    Percussion(crate::percussion::PercVoice),
    WorldPerc(crate::worldperc::WorldPercVoice),
    Impact(crate::impact::ImpactVoice),
    Signature(crate::signature::SignatureVoice),
}

impl ModelVoice {
    /// Build the voice for `engine`, or `None` for engines that are not modelled
    /// (the wavetable path) or not yet available.
    pub fn new(engine: EngineKind, sample_rate: f32) -> Option<Self> {
        Some(match engine {
            EngineKind::Wavetable => return None,
            EngineKind::Modal => ModelVoice::Modal(crate::modal::ModalVoice::new(sample_rate)),
            EngineKind::String => {
                ModelVoice::String(crate::string_voice::StringVoice::new(sample_rate))
            }
            EngineKind::Bowed => ModelVoice::Bowed(crate::bowed::BowedVoice::new(sample_rate)),
            EngineKind::Wind => ModelVoice::Wind(crate::wind::WindVoice::new(sample_rate)),
            EngineKind::Piano => ModelVoice::Piano(crate::piano::PianoVoice::new(sample_rate)),
            EngineKind::Reed => ModelVoice::Reed(crate::reed::ReedVoice::new(sample_rate)),
            EngineKind::Vocal => ModelVoice::Vocal(crate::vocal::VocalVoice::new(sample_rate)),
            EngineKind::DrumMachine => {
                ModelVoice::DrumMachine(crate::drummachine::DrumMachineVoice::new(sample_rate))
            }
            EngineKind::Percussion => {
                ModelVoice::Percussion(crate::percussion::PercVoice::new(sample_rate))
            }
            EngineKind::WorldPerc => {
                ModelVoice::WorldPerc(crate::worldperc::WorldPercVoice::new(sample_rate))
            }
            EngineKind::Impact => ModelVoice::Impact(crate::impact::ImpactVoice::new(sample_rate)),
            EngineKind::Signature => {
                ModelVoice::Signature(crate::signature::SignatureVoice::new(sample_rate))
            }
        })
    }

    /// Which engine this voice was built for, so the caller can tell when it
    /// needs rebuilding.
    pub fn engine(&self) -> EngineKind {
        match self {
            ModelVoice::Modal(_) => EngineKind::Modal,
            ModelVoice::String(_) => EngineKind::String,
            ModelVoice::Bowed(_) => EngineKind::Bowed,
            ModelVoice::Wind(_) => EngineKind::Wind,
            ModelVoice::Piano(_) => EngineKind::Piano,
            ModelVoice::Reed(_) => EngineKind::Reed,
            ModelVoice::Vocal(_) => EngineKind::Vocal,
            ModelVoice::DrumMachine(_) => EngineKind::DrumMachine,
            ModelVoice::Percussion(_) => EngineKind::Percussion,
            ModelVoice::WorldPerc(_) => EngineKind::WorldPerc,
            ModelVoice::Impact(_) => EngineKind::Impact,
            ModelVoice::Signature(_) => EngineKind::Signature,
        }
    }

    /// ⛔ **Build whatever this model builds lazily**, off the audio thread.
    ///
    /// ⚠ Only the Signature engine has anything to do here: every other model
    /// allocates all of its state in `new`. See [`crate::signature::
    /// SignatureVoice::prime`] for why that matters.
    pub fn prime(&mut self, p: &crate::patch::ModelParams, _rng: &mut crate::rng::Rng) {
        if let ModelVoice::Signature(v) = self {
            v.prime(&p.signature);
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        match self {
            ModelVoice::Modal(v) => v.set_sample_rate(sr),
            ModelVoice::String(v) => v.set_sample_rate(sr),
            ModelVoice::Bowed(v) => v.set_sample_rate(sr),
            ModelVoice::Wind(v) => v.set_sample_rate(sr),
            ModelVoice::Piano(v) => v.set_sample_rate(sr),
            ModelVoice::Reed(v) => v.set_sample_rate(sr),
            ModelVoice::Vocal(v) => v.set_sample_rate(sr),
            ModelVoice::DrumMachine(v) => v.set_sample_rate(sr),
            ModelVoice::Percussion(v) => v.set_sample_rate(sr),
            ModelVoice::WorldPerc(v) => v.set_sample_rate(sr),
            ModelVoice::Impact(v) => v.set_sample_rate(sr),
            ModelVoice::Signature(v) => v.set_sample_rate(sr),
        }
    }

    pub fn note_on(&mut self, freq_hz: f32, velocity: f32, m: &ModelParams, rng: &mut Rng) {
        match self {
            ModelVoice::Modal(v) => v.note_on(freq_hz, velocity, &m.modal, rng),
            ModelVoice::String(v) => v.note_on(freq_hz, velocity, &m.string, rng),
            ModelVoice::Bowed(v) => v.note_on(freq_hz, velocity, &m.bowed, rng),
            ModelVoice::Wind(v) => v.note_on(freq_hz, velocity, &m.wind, rng),
            ModelVoice::Piano(v) => v.note_on(freq_hz, velocity, &m.piano, rng),
            ModelVoice::Reed(v) => v.note_on(freq_hz, velocity, &m.reed, rng),
            ModelVoice::Vocal(v) => v.note_on(freq_hz, velocity, &m.vocal, rng),
            ModelVoice::DrumMachine(v) => v.note_on(freq_hz, velocity, &m.drum_machine, rng),
            ModelVoice::Percussion(v) => v.note_on(freq_hz, velocity, &m.percussion, rng),
            ModelVoice::WorldPerc(v) => v.note_on(freq_hz, velocity, &m.worldperc, rng),
            ModelVoice::Impact(v) => v.note_on(freq_hz, velocity, &m.impact, rng),
            ModelVoice::Signature(v) => v.note_on(freq_hz, velocity, &m.signature, rng),
        }
    }

    pub fn note_off(&mut self) {
        match self {
            ModelVoice::Modal(v) => v.note_off(),
            ModelVoice::String(v) => v.note_off(),
            ModelVoice::Bowed(v) => v.note_off(),
            ModelVoice::Wind(v) => v.note_off(),
            ModelVoice::Piano(v) => v.note_off(),
            ModelVoice::Reed(v) => v.note_off(),
            ModelVoice::Vocal(v) => v.note_off(),
            ModelVoice::DrumMachine(v) => v.note_off(),
            ModelVoice::Percussion(v) => v.note_off(),
            ModelVoice::WorldPerc(v) => v.note_off(),
            ModelVoice::Impact(v) => v.note_off(),
            ModelVoice::Signature(v) => v.note_off(),
        }
    }

    #[inline]
    pub fn render(&mut self, m: &ModelParams) -> f32 {
        match self {
            ModelVoice::Modal(v) => v.render(&m.modal),
            ModelVoice::String(v) => v.render(&m.string),
            ModelVoice::Bowed(v) => v.render(&m.bowed),
            ModelVoice::Wind(v) => v.render(&m.wind),
            ModelVoice::Piano(v) => v.render(&m.piano),
            ModelVoice::Reed(v) => v.render(&m.reed),
            ModelVoice::Vocal(v) => v.render(&m.vocal),
            ModelVoice::DrumMachine(v) => v.render(&m.drum_machine),
            ModelVoice::Percussion(v) => v.render(&m.percussion),
            ModelVoice::WorldPerc(v) => v.render(&m.worldperc),
            ModelVoice::Impact(v) => v.render(&m.impact),
            ModelVoice::Signature(v) => v.render(&m.signature),
        }
    }

    pub fn is_active(&self) -> bool {
        match self {
            ModelVoice::Modal(v) => v.is_active(),
            ModelVoice::String(v) => v.is_active(),
            ModelVoice::Bowed(v) => v.is_active(),
            ModelVoice::Wind(v) => v.is_active(),
            ModelVoice::Piano(v) => v.is_active(),
            ModelVoice::Reed(v) => v.is_active(),
            ModelVoice::Vocal(v) => v.is_active(),
            ModelVoice::DrumMachine(v) => v.is_active(),
            ModelVoice::Percussion(v) => v.is_active(),
            ModelVoice::WorldPerc(v) => v.is_active(),
            ModelVoice::Impact(v) => v.is_active(),
            ModelVoice::Signature(v) => v.is_active(),
        }
    }

    pub fn reset(&mut self) {
        match self {
            ModelVoice::Modal(v) => v.reset(),
            ModelVoice::String(v) => v.reset(),
            ModelVoice::Bowed(v) => v.reset(),
            ModelVoice::Wind(v) => v.reset(),
            ModelVoice::Piano(v) => v.reset(),
            ModelVoice::Reed(v) => v.reset(),
            ModelVoice::Vocal(v) => v.reset(),
            ModelVoice::DrumMachine(v) => v.reset(),
            ModelVoice::Percussion(v) => v.reset(),
            ModelVoice::WorldPerc(v) => v.reset(),
            ModelVoice::Impact(v) => v.reset(),
            ModelVoice::Signature(v) => v.reset(),
        }
    }
}
