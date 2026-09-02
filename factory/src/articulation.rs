//! Articulations — *how* an instrument is played, independent of *what* it is.
//!
//! Orchestral libraries ship a separate patch per playing technique ("Brass
//! Ensemble Staccato", "Violin Legato", "Cello Pizzicato") because the technique
//! changes the sound as much as the instrument does. Modelling this as a second
//! dimension rather than as extra instruments keeps the taxonomy honest and
//! multiplies the library: every orchestral instrument gains every technique that
//! makes sense for it.
//!
//! Articulations act by reshaping a finished patch — envelope times, vibrato,
//! bow pressure, ensemble size — and in one case (pizzicato) by switching the
//! synthesis engine outright, because a plucked violin really is a plucked
//! string, not a bowed one.

use serde::{Deserialize, Serialize};
use synth::engine_kind::EngineKind;
use synth::patch::Patch;
use synth::string_voice::StringKind;

use super::taxonomy::{Family, Instrument};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Articulation {
    /// Ordinary sustained tone — the default.
    Sustain,
    /// Smooth and connected, with a slow attack and no re-articulation.
    Legato,
    /// Short and detached.
    Staccato,
    /// Very short, light, bouncing off the string.
    Spiccato,
    /// Strongly accented attack, then sustained.
    Marcato,
    /// A sudden forced accent that immediately drops back.
    Sforzando,
    /// Plucked rather than bowed.
    Pizzicato,
    /// Rapid re-articulation.
    Tremolo,
    /// Growing from nothing into full tone.
    Swell,
    /// Muted / con sordino.
    Mute,
    /// A section rather than a soloist.
    Ensemble,
    /// A muted section, the classic soft brass-bed sound.
    EnsembleMute,
    /// Ensemble playing short and detached together.
    EnsembleStaccato,
    /// Ensemble legato — the workhorse of film scoring.
    EnsembleLegato,
}

impl Default for Articulation {
    fn default() -> Self {
        Articulation::Sustain
    }
}

impl Articulation {
    pub const ALL: &'static [Articulation] = &[
        Articulation::Sustain,
        Articulation::Legato,
        Articulation::Staccato,
        Articulation::Spiccato,
        Articulation::Marcato,
        Articulation::Sforzando,
        Articulation::Pizzicato,
        Articulation::Tremolo,
        Articulation::Swell,
        Articulation::Mute,
        Articulation::Ensemble,
        Articulation::EnsembleMute,
        Articulation::EnsembleStaccato,
        Articulation::EnsembleLegato,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Articulation::Sustain => "Sustain",
            Articulation::Legato => "Legato",
            Articulation::Staccato => "Staccato",
            Articulation::Spiccato => "Spiccato",
            Articulation::Marcato => "Marcato",
            Articulation::Sforzando => "Sforzando",
            Articulation::Pizzicato => "Pizzicato",
            Articulation::Tremolo => "Tremolo",
            Articulation::Swell => "Swell",
            Articulation::Mute => "Mute",
            Articulation::Ensemble => "Ensemble",
            Articulation::EnsembleMute => "Ensemble Mute",
            Articulation::EnsembleStaccato => "Ensemble Staccato",
            Articulation::EnsembleLegato => "Ensemble Legato",
        }
    }

    /// The suffix used in preset names, e.g. "Violin Staccato". `Sustain` adds
    /// nothing so the plain instrument name stays clean.
    pub fn suffix(&self) -> &'static str {
        match self {
            Articulation::Sustain => "",
            other => other.name(),
        }
    }

    /// Whether this articulation plays as a section.
    pub fn is_ensemble(&self) -> bool {
        matches!(
            self,
            Articulation::Ensemble
                | Articulation::EnsembleMute
                | Articulation::EnsembleStaccato
                | Articulation::EnsembleLegato
        )
    }

    /// Whether this articulation is short/detached.
    pub fn is_short(&self) -> bool {
        matches!(
            self,
            Articulation::Staccato
                | Articulation::Spiccato
                | Articulation::Pizzicato
                | Articulation::EnsembleStaccato
        )
    }

    /// Which articulations make musical sense for a given instrument. Offering
    /// "pizzicato trumpet" would just be noise in the browser.
    pub fn available_for(inst: Instrument) -> Vec<Articulation> {
        use Articulation::*;
        let fam = inst.family();
        let bowed = matches!(
            inst,
            Instrument::Violin
                | Instrument::Viola
                | Instrument::Cello
                | Instrument::DoubleBass
                | Instrument::Strings
                | Instrument::Fiddle
                | Instrument::Erhu
        );
        let brass = matches!(
            inst,
            Instrument::Trumpet
                | Instrument::Trombone
                | Instrument::FrenchHorn
                | Instrument::Brass
                | Instrument::SynthBrass
        );
        let wind = matches!(
            inst,
            Instrument::Flute
                | Instrument::Piccolo
                | Instrument::Clarinet
                | Instrument::Oboe
                | Instrument::Bassoon
                | Instrument::EnglishHorn
                | Instrument::Saxophone
                | Instrument::PanFlute
                | Instrument::Recorder
        );

        if bowed {
            // The full string-section articulation set.
            vec![
                Sustain,
                Legato,
                Staccato,
                Spiccato,
                Marcato,
                Sforzando,
                Pizzicato,
                Tremolo,
                Swell,
                Mute,
                Ensemble,
                EnsembleLegato,
                EnsembleStaccato,
                EnsembleMute,
            ]
        } else if brass {
            // Brass mutes and short accents, no pizzicato or spiccato.
            vec![
                Sustain,
                Legato,
                Staccato,
                Marcato,
                Sforzando,
                Swell,
                Mute,
                Ensemble,
                EnsembleLegato,
                EnsembleStaccato,
                EnsembleMute,
            ]
        } else if wind {
            vec![
                Sustain,
                Legato,
                Staccato,
                Marcato,
                Sforzando,
                Tremolo,
                Swell,
                Ensemble,
                EnsembleLegato,
                EnsembleStaccato,
            ]
        } else if fam == Family::Vocal {
            vec![Sustain, Legato, Staccato, Swell, Ensemble, EnsembleLegato]
        } else if matches!(fam, Family::Plucked | Family::Mallet | Family::Keys) {
            // Struck and plucked things are already short; offer the useful few.
            vec![Sustain, Staccato, Tremolo, Ensemble]
        } else {
            vec![Sustain]
        }
    }
}

/// Reshape `p` to play `art`. Called after the instrument archetype and genre
/// profile have been applied, so it has the last word on envelope and technique.
pub fn apply(p: &mut Patch, inst: Instrument, art: Articulation) {
    use Articulation::*;
    if art == Sustain {
        return;
    }

    // --- Pizzicato genuinely changes the instrument's physics ---
    if art == Pizzicato {
        p.engine = EngineKind::String;
        p.model.string.kind = match inst {
            Instrument::DoubleBass => StringKind::UprightBass,
            Instrument::Cello => StringKind::UprightBass,
            _ => StringKind::Harp, // bright, short, no body boom — a good pizz proxy
        };
        p.amp_env.attack = 0.001;
        p.amp_env.decay = 0.28;
        p.amp_env.sustain = 0.0;
        p.amp_env.release = 0.25;
        return;
    }

    // --- Envelope shaping shared across engines ---
    match art {
        Staccato | EnsembleStaccato => {
            p.amp_env.attack = (p.amp_env.attack * 0.25).clamp(0.002, 0.03);
            p.amp_env.decay = 0.12;
            p.amp_env.sustain = 0.0;
            p.amp_env.release = 0.10;
        }
        Spiccato => {
            p.amp_env.attack = 0.002;
            p.amp_env.decay = 0.07;
            p.amp_env.sustain = 0.0;
            p.amp_env.release = 0.07;
        }
        Legato | EnsembleLegato => {
            // Slow, unaccented onset and a connected tail.
            p.amp_env.attack = (p.amp_env.attack * 3.0).clamp(0.08, 0.35);
            p.amp_env.sustain = 1.0;
            p.amp_env.release = (p.amp_env.release * 1.6).clamp(0.25, 1.2);
            p.glide = p.glide.max(0.06); // legato implies connected pitch
        }
        Marcato => {
            p.amp_env.attack = 0.004;
            p.amp_env.decay = 0.16;
            p.amp_env.sustain = 0.75;
            p.amp_env.release = 0.3;
        }
        Sforzando => {
            // Hit hard, drop back immediately, then hold quietly.
            p.amp_env.attack = 0.003;
            p.amp_env.decay = 0.10;
            p.amp_env.sustain = 0.45;
            p.amp_env.release = 0.35;
            p.mod_env.attack = 0.002;
            p.mod_env.decay = 0.12;
            p.mod_env.sustain = 0.0;
            // A bright accent that decays with the attack.
            if p.filter.enabled {
                p.filter.env_amount = p.filter.env_amount.max(1.6);
            }
        }
        Swell => {
            p.amp_env.attack = 1.1;
            p.amp_env.decay = 0.4;
            p.amp_env.sustain = 1.0;
            p.amp_env.release = 0.9;
        }
        Tremolo => {
            p.amp_env.attack = 0.03;
            p.amp_env.sustain = 1.0;
            // Fast amplitude modulation is the essence of tremolo.
            p.lfo1.rate_hz = 9.0;
            p.lfo1.shape = synth::lfo::LfoShape::Sine;
            p.mod_matrix.push(synth::modulation::ModRoute::new(
                synth::modulation::ModSource::Lfo1,
                synth::modulation::ModDest::Volume,
                0.55,
            ));
        }
        _ => {}
    }

    // --- Muting: darker and quieter, the effect of a physical mute ---
    if matches!(art, Mute | EnsembleMute) {
        p.filter.enabled = true;
        p.filter.cutoff = (p.filter.cutoff * 0.42).clamp(400.0, 6000.0);
        p.master_gain *= 0.9;
        // A mute also thins the body, not just the top end.
        if p.engine == EngineKind::Bowed {
            p.model.bowed.bow_pressure = (p.model.bowed.bow_pressure * 0.7).clamp(0.05, 1.0);
        }
    }

    // --- Ensemble: widen into a section ---
    if art.is_ensemble() {
        match p.engine {
            EngineKind::Bowed => {
                p.model.bowed.kind = synth::bowed::BowedKind::StringSection;
                p.model.bowed.section_size = p.model.bowed.section_size.max(6);
            }
            EngineKind::Vocal => {
                p.model.vocal.kind = synth::vocal::VocalKind::Choir;
                p.model.vocal.voices = p.model.vocal.voices.max(6);
            }
            _ => {
                // For everything else a section reads as unison width plus a
                // slightly softer, less individual attack.
                p.osc_a.unison = p.osc_a.unison.max(5);
                p.osc_a.unison_detune = p.osc_a.unison_detune.max(16.0);
                p.osc_a.unison_spread = 0.85;
            }
        }
        // Sections sit further back and blend, so give them a little more space.
        p.fx.reverb.enabled = true;
        p.fx.reverb.mix = p.fx.reverb.mix.max(0.22);
        if !art.is_short() {
            p.amp_env.attack = p.amp_env.attack.max(0.05);
        }
    }

    // Ensembles of many players are quieter per voice; keep headroom sane.
    if art.is_ensemble() {
        p.master_gain = (p.master_gain * 0.85).clamp(0.15, 0.9);
    }
}
