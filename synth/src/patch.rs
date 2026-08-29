//! The [`Patch`] is the complete, serializable description of a sound. It is the
//! single source of truth shared by the engine, the preset system, the
//! procedural generator, and the sample-pack exporter. It contains *no* runtime
//! state — only parameters.

use crate::filter::FilterMode;
use crate::lfo::LfoShape;
use crate::modulation::{ModDest, ModRoute, ModSource};
use crate::noise::NoiseColor;
use crate::oscillator::WarpMode;
use serde::{Deserialize, Serialize};

pub const PATCH_VERSION: u32 = 1;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubShape {
    Sine,
    Triangle,
    Square,
    Saw,
}

impl SubShape {
    pub const ALL: [SubShape; 4] = [
        SubShape::Sine,
        SubShape::Triangle,
        SubShape::Square,
        SubShape::Saw,
    ];
    pub fn name(&self) -> &'static str {
        match self {
            SubShape::Sine => "Sine",
            SubShape::Triangle => "Triangle",
            SubShape::Square => "Square",
            SubShape::Saw => "Saw",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OscParams {
    pub enabled: bool,
    pub wavetable: usize,
    pub wt_pos: f32,
    pub octave: i32,
    pub semitones: i32,
    pub fine: f32,
    pub level: f32,
    pub pan: f32,
    pub unison: usize,
    pub unison_detune: f32,
    pub unison_spread: f32,
    pub warp: WarpMode,
    pub warp_amt: f32,
    pub phase_free: bool,
}

impl OscParams {
    /// Total pitch offset in semitones from the base note.
    pub fn pitch_semitones(&self) -> f32 {
        self.octave as f32 * 12.0 + self.semitones as f32 + self.fine / 100.0
    }
}

impl Default for OscParams {
    fn default() -> Self {
        OscParams {
            enabled: true,
            wavetable: 1, // "Basic Shapes"
            wt_pos: 0.0,
            octave: 0,
            semitones: 0,
            fine: 0.0,
            level: 0.75,
            pan: 0.0,
            unison: 1,
            unison_detune: 15.0,
            unison_spread: 0.6,
            warp: WarpMode::Off,
            warp_amt: 0.0,
            phase_free: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SubParams {
    pub enabled: bool,
    pub shape: SubShape,
    pub octave: i32,
    pub level: f32,
}

impl Default for SubParams {
    fn default() -> Self {
        SubParams {
            enabled: false,
            shape: SubShape::Sine,
            octave: -1,
            level: 0.5,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NoiseParams {
    pub enabled: bool,
    pub color: NoiseColor,
    pub level: f32,
}

impl Default for NoiseParams {
    fn default() -> Self {
        NoiseParams {
            enabled: false,
            color: NoiseColor::White,
            level: 0.3,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FilterParams {
    pub enabled: bool,
    pub mode: FilterMode,
    pub cutoff: f32,     // Hz
    pub res: f32,        // 0..1
    pub drive: f32,      // 0..1
    pub key_track: f32,  // 0..1, how much note pitch opens the cutoff
    pub env_amount: f32, // semitone-like sweep from mod env (octaves)
}

impl Default for FilterParams {
    fn default() -> Self {
        FilterParams {
            enabled: true,
            mode: FilterMode::LowPass,
            cutoff: 12000.0,
            res: 0.12,
            drive: 0.0,
            key_track: 0.0,
            env_amount: 0.0,
        }
    }
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub struct EnvParams {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
}

impl EnvParams {
    pub fn amp_default() -> Self {
        EnvParams {
            attack: 0.004,
            decay: 0.25,
            sustain: 0.8,
            release: 0.35,
        }
    }
    pub fn mod_default() -> Self {
        EnvParams {
            attack: 0.002,
            decay: 0.4,
            sustain: 0.0,
            release: 0.3,
        }
    }
}

impl Default for EnvParams {
    fn default() -> Self {
        EnvParams::amp_default()
    }
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub struct LfoParams {
    pub rate_hz: f32,
    pub shape: LfoShape,
    pub retrig: bool,
}

impl Default for LfoParams {
    fn default() -> Self {
        LfoParams {
            rate_hz: 5.0,
            shape: LfoShape::Sine,
            retrig: true,
        }
    }
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub struct DelayParams {
    pub enabled: bool,
    pub time_l: f32,
    pub time_r: f32,
    pub feedback: f32,
    pub mix: f32,
}

impl Default for DelayParams {
    fn default() -> Self {
        DelayParams {
            enabled: false,
            time_l: 0.375,
            time_r: 0.5,
            feedback: 0.35,
            mix: 0.25,
        }
    }
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub struct ReverbParams {
    pub enabled: bool,
    pub size: f32,
    pub damp: f32,
    pub width: f32,
    pub mix: f32,
}

impl Default for ReverbParams {
    fn default() -> Self {
        ReverbParams {
            enabled: false,
            size: 0.7,
            damp: 0.4,
            width: 1.0,
            mix: 0.2,
        }
    }
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub struct FxParams {
    pub drive: f32, // master waveshaper 0..1
    pub delay: DelayParams,
    pub reverb: ReverbParams,
}

impl Default for FxParams {
    fn default() -> Self {
        FxParams {
            drive: 0.0,
            delay: DelayParams::default(),
            reverb: ReverbParams::default(),
        }
    }
}

/// Parameter blocks for the physically-modelled engines.
///
/// These are boxed together rather than inlined into [`Patch`] so the common
/// wavetable path does not pay for them, and `#[serde(default)]` keeps presets
/// written before an engine existed loading cleanly.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ModelParams {
    #[serde(default)]
    pub modal: crate::modal::ModalParams,
    #[serde(default)]
    pub string: crate::string_voice::StringParams,
    #[serde(default)]
    pub bowed: crate::bowed::BowedParams,
    #[serde(default)]
    pub wind: crate::wind::WindParams,
    #[serde(default)]
    pub piano: crate::piano::PianoParams,
    #[serde(default)]
    pub reed: crate::reed::ReedParams,
    #[serde(default)]
    pub vocal: crate::vocal::VocalParams,
    #[serde(default)]
    pub drum_machine: crate::drummachine::DrumMachineParams,
    #[serde(default)]
    pub percussion: crate::percussion::PercParams,
    #[serde(default)]
    pub worldperc: crate::worldperc::WorldPercParams,
    #[serde(default)]
    pub impact: crate::impact::ImpactParams,
    #[serde(default)]
    pub signature: crate::signature::SignatureParams,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Patch {
    pub version: u32,
    pub name: String,
    pub author: String,
    pub genre: String,
    pub instrument: String,
    /// Which synthesis engine renders this patch.
    #[serde(default)]
    pub engine: crate::engine_kind::EngineKind,
    /// Parameters for the modelled engines. Ignored when `engine` is `Wavetable`.
    #[serde(default)]
    pub model: Box<ModelParams>,
    pub osc_a: OscParams,
    pub osc_b: OscParams,
    pub sub: SubParams,
    pub noise: NoiseParams,
    pub filter: FilterParams,
    pub amp_env: EnvParams,
    pub mod_env: EnvParams,
    pub lfo1: LfoParams,
    pub lfo2: LfoParams,
    pub mod_matrix: Vec<ModRoute>,
    pub macros: [f32; 4],
    pub master_gain: f32,
    pub glide: f32,
    pub voices: usize,
    pub fx: FxParams,
}

impl Default for Patch {
    fn default() -> Self {
        let mut osc_b = OscParams::default();
        osc_b.enabled = false;
        Patch {
            version: PATCH_VERSION,
            name: "Init".to_string(),
            author: "Mike Weaver".to_string(),
            genre: "Init".to_string(),
            instrument: "Basic".to_string(),
            engine: crate::engine_kind::EngineKind::Wavetable,
            model: Box::default(),
            osc_a: OscParams::default(),
            osc_b,
            sub: SubParams::default(),
            noise: NoiseParams::default(),
            filter: FilterParams::default(),
            amp_env: EnvParams::amp_default(),
            mod_env: EnvParams::mod_default(),
            lfo1: LfoParams::default(),
            lfo2: LfoParams::default(),
            mod_matrix: Vec::new(),
            macros: [0.0; 4],
            master_gain: 0.7,
            glide: 0.0,
            voices: 16,
            fx: FxParams::default(),
        }
    }
}

impl Patch {
    /// A convenience constructor for a bright default that clearly makes sound.
    pub fn init_sound() -> Self {
        let mut p = Patch::default();
        p.mod_matrix
            .push(ModRoute::new(ModSource::ModEnv, ModDest::FilterCutoff, 0.0));
        p
    }

    pub fn to_json(&self) -> String {
        // Pretty for human-editable preset files.
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(s: &str) -> Result<Patch, String> {
        serde_json::from_str(s).map_err(|e| e.to_string())
    }
}
