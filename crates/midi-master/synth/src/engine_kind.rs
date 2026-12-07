//! Which synthesis engine a patch uses.
//!
//! This engine started as a pure wavetable synth. Wavetables are superb for electronic
//! sounds, but they cannot convincingly become a violin or a church bell — those
//! instruments are defined by physics a table lookup does not reproduce
//! (inharmonic partial ratios, fixed body resonances, stick-slip friction, the
//! stretched partials of a stiff piano string).
//!
//! So a patch selects an *engine*. The wavetable path is unchanged and remains
//! the default; the physically-modelled engines each own their own voice type and
//! parameter block, and the voice dispatches to whichever one the patch names.

use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EngineKind {
    /// The original dual-oscillator wavetable engine.
    Wavetable,
    /// Struck inharmonic bars, plates and bells.
    Modal,
    /// Plucked-string digital waveguide.
    String,
    /// Bowed string.
    Bowed,
    /// Blown bore and air-jet instruments.
    Wind,
    /// Struck-string keyboards (piano, Rhodes, clavinet, harpsichord).
    Piano,
    /// Free reeds and tonewheel/pipe organs.
    Reed,
    /// Source-filter vocal and choir synthesis.
    Vocal,
    /// Membrane and plate acoustic percussion.
    Percussion,
    /// World and hand percussion (cabasa, caxixi, gongs).
    WorldPerc,
    /// Layered cinematic impacts.
    Impact,
    /// Classic drum-machine circuit emulation (TR-808/909/707/606).
    DrumMachine,
    /// Character/atmosphere instruments built from the effects toolkit.
    Signature,
}

impl Default for EngineKind {
    fn default() -> Self {
        EngineKind::Wavetable
    }
}

impl EngineKind {
    pub const ALL: &'static [EngineKind] = &[
        EngineKind::Wavetable,
        EngineKind::Modal,
        EngineKind::String,
        EngineKind::Bowed,
        EngineKind::Wind,
        EngineKind::Piano,
        EngineKind::Reed,
        EngineKind::Vocal,
        EngineKind::Percussion,
        EngineKind::WorldPerc,
        EngineKind::Impact,
        EngineKind::DrumMachine,
        EngineKind::Signature,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            EngineKind::Wavetable => "Wavetable",
            EngineKind::Modal => "Modal",
            EngineKind::String => "String",
            EngineKind::Bowed => "Bowed",
            EngineKind::Wind => "Wind",
            EngineKind::Piano => "Piano",
            EngineKind::Reed => "Reed",
            EngineKind::Vocal => "Vocal",
            EngineKind::Percussion => "Percussion",
            EngineKind::WorldPerc => "World Perc",
            EngineKind::Impact => "Impact",
            EngineKind::DrumMachine => "Drum Machine",
            EngineKind::Signature => "Signature",
        }
    }

    /// One-line description shown in the editor.
    pub fn description(&self) -> &'static str {
        match self {
            EngineKind::Wavetable => "Dual wavetable oscillators with unison and warp",
            EngineKind::Modal => "Struck bars, plates and bells with inharmonic partials",
            EngineKind::String => "Plucked string waveguide with body resonance",
            EngineKind::Bowed => "Bowed string with body resonances and vibrato",
            EngineKind::Wind => "Blown bores and air jets with breath noise",
            EngineKind::Piano => "Struck strings with stretched-partial inharmonicity",
            EngineKind::Reed => "Free reeds and drawbar/pipe organs",
            EngineKind::Vocal => "Formant synthesis for voices and choirs",
            EngineKind::Percussion => "Membrane and plate acoustic percussion",
            EngineKind::WorldPerc => "Hand percussion, idiophones and gongs",
            EngineKind::Impact => "Layered cinematic impacts and booms",
            EngineKind::DrumMachine => "Classic analog drum-machine circuits",
            EngineKind::Signature => "Character instruments with resonance and atmosphere",
        }
    }

    /// Whether this engine synthesizes its own tone and therefore ignores the
    /// wavetable oscillator section.
    pub fn is_modelled(&self) -> bool {
        !matches!(self, EngineKind::Wavetable)
    }
}
