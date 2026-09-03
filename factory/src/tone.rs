//! Tone colours — the *mood* of a sound, independent of instrument and technique.
//!
//! Scoring libraries ship "Dark Strings", "Soft Pads", "Epic Brass" because the
//! same players and the same articulation can be recorded and treated to sit in
//! completely different emotional registers. Like [`super::articulation`], this
//! is a modifier applied to a finished patch rather than a separate instrument,
//! so every colour is available on everything.
//!
//! Together the dimensions multiply:
//! `instrument x articulation x tone x genre x variation`.

use serde::{Deserialize, Serialize};
use synth::patch::Patch;

use super::taxonomy::{Family, Instrument};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tone {
    /// Unmodified.
    Natural,
    /// Rolled-off top, weighted low-mids — brooding.
    Dark,
    /// Open and present.
    Bright,
    /// Analog-leaning, gentle saturation, softened highs.
    Warm,
    /// Quiet, distant, unaggressive.
    Soft,
    /// Big, wide, cinematic — long tail and weight.
    Epic,
    /// Close-mic'd and dry, right in front of you.
    Intimate,
    /// Saturated and damaged.
    Gritty,
    /// Airy and lifted, with presence on top.
    Airy,
    /// Hollow and mid-scooped.
    Hollow,
}

impl Default for Tone {
    fn default() -> Self {
        Tone::Natural
    }
}

impl Tone {
    pub const ALL: &'static [Tone] = &[
        Tone::Natural,
        Tone::Dark,
        Tone::Bright,
        Tone::Warm,
        Tone::Soft,
        Tone::Epic,
        Tone::Intimate,
        Tone::Gritty,
        Tone::Airy,
        Tone::Hollow,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Tone::Natural => "Natural",
            Tone::Dark => "Dark",
            Tone::Bright => "Bright",
            Tone::Warm => "Warm",
            Tone::Soft => "Soft",
            Tone::Epic => "Epic",
            Tone::Intimate => "Intimate",
            Tone::Gritty => "Gritty",
            Tone::Airy => "Airy",
            Tone::Hollow => "Hollow",
        }
    }

    /// Prefix used in preset names, e.g. "Dark Strings". `Natural` adds nothing.
    pub fn prefix(&self) -> &'static str {
        match self {
            Tone::Natural => "",
            other => other.name(),
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            Tone::Natural => "The instrument as it is",
            Tone::Dark => "Rolled-off top and weighted low-mids — brooding",
            Tone::Bright => "Open, present and forward",
            Tone::Warm => "Gentle saturation with softened highs",
            Tone::Soft => "Quiet and distant, played gently",
            Tone::Epic => "Wide and cinematic, with a long tail",
            Tone::Intimate => "Close and dry, right in front of you",
            Tone::Gritty => "Saturated and damaged",
            Tone::Airy => "Lifted, with presence and air on top",
            Tone::Hollow => "Mid-scooped and empty",
        }
    }
}

/// Apply a tone colour to a finished patch. Runs last, after the archetype,
/// genre profile and articulation, so it has the final say on the sound's mood.
pub fn apply(p: &mut Patch, inst: Instrument, tone: Tone) {
    use Tone::*;
    if tone == Natural {
        return;
    }
    let fam = inst.family();
    p.filter.enabled = true;

    match tone {
        Dark => {
            // The defining move: cut the top hard, keep the body.
            p.filter.cutoff = (p.filter.cutoff * 0.30).clamp(320.0, 4200.0);
            p.filter.res = (p.filter.res + 0.05).clamp(0.0, 0.6);
            p.fx.reverb.enabled = true;
            p.fx.reverb.mix = p.fx.reverb.mix.max(0.26);
            p.fx.reverb.damp = 0.85; // a dark room, not a bright one
            p.fx.reverb.size = p.fx.reverb.size.max(0.72);
            // Weight underneath, but never on something already sub-heavy.
            if !matches!(fam, Family::Bass | Family::Percussion) && !p.sub.enabled {
                p.sub.enabled = true;
                p.sub.level = 0.22;
                p.sub.octave = -1;
            }
            p.master_gain = (p.master_gain * 1.05).clamp(0.15, 0.9);
        }
        Bright => {
            p.filter.cutoff = (p.filter.cutoff * 2.2).clamp(2000.0, 19500.0);
            p.fx.reverb.damp = 0.2;
        }
        Warm => {
            p.filter.cutoff = (p.filter.cutoff * 0.7).clamp(700.0, 12000.0);
            p.filter.drive = (p.filter.drive + 0.22).clamp(0.0, 1.0);
            p.fx.drive = (p.fx.drive + 0.18).clamp(0.0, 0.8);
            p.fx.reverb.damp = 0.6;
        }
        Soft => {
            p.filter.cutoff = (p.filter.cutoff * 0.55).clamp(600.0, 9000.0);
            p.amp_env.attack = (p.amp_env.attack * 2.2).clamp(0.01, 0.6);
            p.master_gain = (p.master_gain * 0.72).clamp(0.12, 0.85);
            p.fx.drive = 0.0;
            p.filter.drive = 0.0;
        }
        Epic => {
            // Long, wide and weighty — the trailer treatment.
            p.fx.reverb.enabled = true;
            p.fx.reverb.mix = p.fx.reverb.mix.max(0.42);
            p.fx.reverb.size = 0.95;
            p.fx.reverb.width = 1.0;
            p.fx.reverb.damp = 0.35;
            p.fx.delay.enabled = true;
            p.fx.delay.mix = p.fx.delay.mix.max(0.16);
            p.fx.delay.feedback = p.fx.delay.feedback.max(0.3);
            p.amp_env.release = (p.amp_env.release * 2.0).clamp(0.4, 4.0);
            if !p.engine.is_modelled() {
                p.osc_a.unison = p.osc_a.unison.max(5);
                p.osc_a.unison_spread = 0.95;
                p.osc_a.unison_detune = p.osc_a.unison_detune.max(18.0);
            }
            if !matches!(fam, Family::Bass) && !p.sub.enabled {
                p.sub.enabled = true;
                p.sub.level = 0.3;
                p.sub.octave = -1;
            }
            p.master_gain = (p.master_gain * 0.8).clamp(0.15, 0.85);
        }
        Intimate => {
            // Dry and close: strip the space entirely.
            p.fx.reverb.enabled = false;
            p.fx.reverb.mix = 0.0;
            p.fx.delay.enabled = false;
            p.filter.cutoff = (p.filter.cutoff * 0.9).clamp(700.0, 16000.0);
            if !p.engine.is_modelled() {
                p.osc_a.unison = p.osc_a.unison.min(3);
                p.osc_a.unison_spread = 0.25;
            }
        }
        Gritty => {
            p.filter.drive = (p.filter.drive + 0.45).clamp(0.0, 1.0);
            p.fx.drive = (p.fx.drive + 0.45).clamp(0.0, 0.95);
            p.filter.res = (p.filter.res + 0.15).clamp(0.0, 0.8);
            p.master_gain = (p.master_gain * 0.78).clamp(0.12, 0.85);
        }
        Airy => {
            p.filter.cutoff = (p.filter.cutoff * 1.7).clamp(1500.0, 19500.0);
            p.fx.reverb.enabled = true;
            p.fx.reverb.mix = p.fx.reverb.mix.max(0.34);
            p.fx.reverb.size = p.fx.reverb.size.max(0.8);
            p.fx.reverb.damp = 0.15;
            p.fx.reverb.width = 1.0;
            if !matches!(fam, Family::Percussion) {
                p.noise.enabled = true;
                p.noise.level = 0.05; // a whisper of air, not hiss
                p.noise.color = synth::noise::NoiseColor::Pink;
            }
        }
        Hollow => {
            // Scoop the mids with a notch and thin the body.
            p.filter.mode = synth::filter::FilterMode::Notch;
            p.filter.cutoff = 900.0;
            p.filter.res = 0.4;
        }
        Natural => {}
    }

    // Final safety: tone colours stack on top of genre drive, so re-clamp.
    p.filter.cutoff = p.filter.cutoff.clamp(30.0, 19500.0);
    p.filter.res = p.filter.res.clamp(0.0, 0.9);
    p.fx.reverb.mix = p.fx.reverb.mix.clamp(0.0, 0.7);
    p.fx.delay.mix = p.fx.delay.mix.clamp(0.0, 0.6);
    p.master_gain = p.master_gain.clamp(0.1, 0.9);
}
