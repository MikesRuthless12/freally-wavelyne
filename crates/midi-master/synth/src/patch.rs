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

/// A three-band tone control on a part's output (TASK-202).
///
/// ⛔⛔ **LOWS, MIDS AND HIGHS, BECAUSE THAT IS THE QUESTION A PRODUCER ASKS.**
/// Mike, 2026-09-16: *"so that way they can see exactly where to duck the
/// highs/mids/lows"*. A parametric with arbitrary bands would be a bigger
/// control answering a smaller need; a shelf at each end and a movable peak in
/// the middle is what a channel strip has and what the spectrum behind it is
/// read against.
///
/// ⛔ **Every field at its default must be EXACTLY bypass.** `is_flat` is what
/// `SynthEngine` asks before spending a biquad per sample, and it is also the
/// promise that adding this control changed nobody's existing sound — every
/// session ever saved deserializes with these defaults.
/// ⛔⛔ **`rename_all` IS NOT RECURSIVE, AND THIS CONTROL DID NOTHING FOR IT.**
/// [`PartSound`] and [`PartControls`] in `library/src/part_fx.rs` both carry
/// `rename_all = "camelCase"`, and serde does **not** push that down into a
/// nested struct — so these fields stayed `low_db` while `state/partFx.ts` sent
/// `lowDb`. Every key was therefore unknown, `#[serde(default)]` quietly filled
/// them flat, [`Self::is_flat`] answered true and `SynthEngine` bypassed the
/// stage. Dragging Lows to −18 dB changed nothing — live, in an exported stem or
/// in a dragged file — and `part_sound_get` answered `low_db`, so the slider
/// could not read itself back either.
///
/// ⚠ **The two casings had nothing holding them together**: `wire_names.rs`
/// pinned `PartControls`'s own field names and asserted `eq` was among them, but
/// never looked inside it. It does now.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EqParams {
    /// Low shelf gain in dB, −18..+18. 0 is flat.
    pub low_db: f32,
    /// Where the low shelf turns over, in Hz.
    pub low_hz: f32,
    /// Mid peak gain in dB, −18..+18. 0 is flat.
    pub mid_db: f32,
    /// The mid peak's centre, in Hz.
    pub mid_hz: f32,
    /// How wide the mid peak is. Higher is narrower.
    pub mid_q: f32,
    /// High shelf gain in dB, −18..+18. 0 is flat.
    pub high_db: f32,
    /// Where the high shelf turns over, in Hz.
    pub high_hz: f32,
}

impl Default for EqParams {
    fn default() -> Self {
        EqParams {
            low_db: 0.0,
            low_hz: 120.0,
            mid_db: 0.0,
            mid_hz: 1_000.0,
            mid_q: 0.9,
            high_db: 0.0,
            high_hz: 6_000.0,
        }
    }
}

impl EqParams {
    /// Whether every band is at unity, so the whole stage can be skipped.
    ///
    /// ⚠ **Exact equality, deliberately.** A near-zero gain is still a gain the
    /// producer set; this asks whether any band was *touched*, not whether the
    /// result would be audible.
    pub fn is_flat(&self) -> bool {
        self.low_db == 0.0 && self.mid_db == 0.0 && self.high_db == 0.0
    }

    /// The same clamp the page applies, applied where the audio thread reads it.
    ///
    /// ⛔ **A patch arrives from a project file, a preset and a session blob** —
    /// all of them page-supplied or disk-supplied — so a `NaN` centre frequency
    /// would reach `Biquad::set` and put `NaN` into the host's output bus, which
    /// poisons every downstream plugin's reverb tail. The same failure
    /// `pad_tweaks.rs` records for a non-finite gain.
    pub fn clamped(self) -> Self {
        let db = |v: f32| {
            if v.is_finite() {
                v.clamp(-18.0, 18.0)
            } else {
                0.0
            }
        };
        let hz = |v: f32, fallback: f32| {
            if v.is_finite() {
                v.clamp(20.0, 20_000.0)
            } else {
                fallback
            }
        };
        EqParams {
            low_db: db(self.low_db),
            low_hz: hz(self.low_hz, 120.0),
            mid_db: db(self.mid_db),
            mid_hz: hz(self.mid_hz, 1_000.0),
            mid_q: if self.mid_q.is_finite() {
                self.mid_q.clamp(0.1, 8.0)
            } else {
                0.9
            },
            high_db: db(self.high_db),
            high_hz: hz(self.high_hz, 6_000.0),
        }
    }
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub struct FxParams {
    pub drive: f32, // master waveshaper 0..1
    pub delay: DelayParams,
    pub reverb: ReverbParams,
    /// The per-part tone control (TASK-202).
    ///
    /// ⚠ **`#[serde(default)]` on [`EqParams`] is what makes every session ever
    /// saved still load** — an absent `eq` is a flat one, and a flat one is
    /// bypassed outright.
    #[serde(default)]
    pub eq: EqParams,
    /// The Pitch Mod knob, 0..=1 — see [`crate::pitch_fx`].
    ///
    /// ⚠ **`#[serde(default)]` is zero, and zero is the instrument untouched**,
    /// so every patch and session saved before this existed renders exactly as
    /// it did.
    #[serde(default)]
    pub pitch_fx: f32,
}

impl Default for FxParams {
    fn default() -> Self {
        FxParams {
            pitch_fx: 0.0,
            drive: 0.0,
            eq: EqParams::default(),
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
    /// How much of a modelled engine's sound `amp_env` shapes; see
    /// [`ModelEnvelope`]. ⚠ Left out of the file when it is `Gate`, so every
    /// patch made before it reads and writes exactly as it did.
    #[serde(default, skip_serializing_if = "ModelEnvelope::is_gate")]
    pub model_envelope: ModelEnvelope,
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

/// ⛔ **How the amp envelope meets a modelled engine** (Mike, 2026-11-15, his
/// pick). A modelled instrument makes its own attack and its own ring, so the
/// envelope is only a gate over it, and a producer who shaped it heard nothing
/// change. It is heard once they have shaped it, and every factory sound, which
/// nobody has, stays exactly as it was. Set by the part's envelope
/// (`freally_library::part_fx::apply_sound`); a wavetable patch ignores it.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelEnvelope {
    /// Untouched: the model's own attack and ring, the envelope a gate over it.
    #[default]
    Gate,
    /// The attack, decay or sustain shaped: the held note follows them, and the
    /// model rings out after the key from the level the envelope had reached.
    Held,
    /// The release shaped too: the envelope is the whole note.
    Whole,
}

impl ModelEnvelope {
    /// Whether it is the untouched `Gate`, which a patch file leaves out.
    pub fn is_gate(&self) -> bool {
        *self == ModelEnvelope::Gate
    }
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
            model_envelope: ModelEnvelope::Gate,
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
