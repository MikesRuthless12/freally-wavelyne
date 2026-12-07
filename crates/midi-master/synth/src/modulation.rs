//! Modulation matrix: a list of (source -> destination, amount) routes, plus the
//! machinery to accumulate per-sample modulation into a fixed destination bus.

/// A modulation source. Bipolar sources range [-1,1]; unipolar [0,1].
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ModSource {
    AmpEnv,
    ModEnv,
    Lfo1,
    Lfo2,
    Velocity,
    ModWheel,
    KeyTrack,
    Random,
    Macro1,
    Macro2,
    Macro3,
    Macro4,
}

impl ModSource {
    pub const ALL: [ModSource; 12] = [
        ModSource::AmpEnv,
        ModSource::ModEnv,
        ModSource::Lfo1,
        ModSource::Lfo2,
        ModSource::Velocity,
        ModSource::ModWheel,
        ModSource::KeyTrack,
        ModSource::Random,
        ModSource::Macro1,
        ModSource::Macro2,
        ModSource::Macro3,
        ModSource::Macro4,
    ];
    pub fn name(&self) -> &'static str {
        match self {
            ModSource::AmpEnv => "Amp Env",
            ModSource::ModEnv => "Mod Env",
            ModSource::Lfo1 => "LFO 1",
            ModSource::Lfo2 => "LFO 2",
            ModSource::Velocity => "Velocity",
            ModSource::ModWheel => "Mod Wheel",
            ModSource::KeyTrack => "Key Track",
            ModSource::Random => "Random",
            ModSource::Macro1 => "Macro 1",
            ModSource::Macro2 => "Macro 2",
            ModSource::Macro3 => "Macro 3",
            ModSource::Macro4 => "Macro 4",
        }
    }
}

/// A modulation destination. Order defines the destination-bus index.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ModDest {
    OscAPitch,
    OscBPitch,
    OscAFrame,
    OscBFrame,
    OscALevel,
    OscBLevel,
    SubLevel,
    NoiseLevel,
    FilterCutoff,
    FilterRes,
    WarpA,
    WarpB,
    Pan,
    Volume,
    Lfo1Rate,
    Lfo2Rate,
}

impl ModDest {
    pub const ALL: [ModDest; 16] = [
        ModDest::OscAPitch,
        ModDest::OscBPitch,
        ModDest::OscAFrame,
        ModDest::OscBFrame,
        ModDest::OscALevel,
        ModDest::OscBLevel,
        ModDest::SubLevel,
        ModDest::NoiseLevel,
        ModDest::FilterCutoff,
        ModDest::FilterRes,
        ModDest::WarpA,
        ModDest::WarpB,
        ModDest::Pan,
        ModDest::Volume,
        ModDest::Lfo1Rate,
        ModDest::Lfo2Rate,
    ];
    pub fn name(&self) -> &'static str {
        match self {
            ModDest::OscAPitch => "Osc A Pitch",
            ModDest::OscBPitch => "Osc B Pitch",
            ModDest::OscAFrame => "Osc A WT Pos",
            ModDest::OscBFrame => "Osc B WT Pos",
            ModDest::OscALevel => "Osc A Level",
            ModDest::OscBLevel => "Osc B Level",
            ModDest::SubLevel => "Sub Level",
            ModDest::NoiseLevel => "Noise Level",
            ModDest::FilterCutoff => "Filter Cutoff",
            ModDest::FilterRes => "Filter Res",
            ModDest::WarpA => "Warp A",
            ModDest::WarpB => "Warp B",
            ModDest::Pan => "Pan",
            ModDest::Volume => "Volume",
            ModDest::Lfo1Rate => "LFO 1 Rate",
            ModDest::Lfo2Rate => "LFO 2 Rate",
        }
    }
    #[inline]
    pub fn index(&self) -> usize {
        *self as usize
    }
}

pub const NUM_DEST: usize = 16;

/// How many rows of the matrix a voice reads.
///
/// ⛔ **A bound on the audio thread's loop** (found by the RC mark, 2026-11-12).
/// Every voice walks the routes on every sample, and a patch arrives whole from
/// a session file or a saved sound, so a file listing a hundred thousand routes
/// was a loop with no bound: the host's deadline missed on every block. The
/// library authors a dozen at most; rows past this are not read.
pub const MAX_ROUTES: usize = 64;

/// One row of the modulation matrix.
#[derive(Copy, Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ModRoute {
    pub source: ModSource,
    pub dest: ModDest,
    /// Bipolar depth. Interpretation depends on destination (see voice.rs).
    pub amount: f32,
    pub enabled: bool,
}

impl ModRoute {
    pub fn new(source: ModSource, dest: ModDest, amount: f32) -> Self {
        ModRoute {
            source,
            dest,
            amount,
            enabled: true,
        }
    }
}

/// Per-sample destination bus: accumulated modulation for each destination.
#[derive(Copy, Clone)]
pub struct ModBus {
    pub values: [f32; NUM_DEST],
}

impl Default for ModBus {
    fn default() -> Self {
        ModBus {
            values: [0.0; NUM_DEST],
        }
    }
}

impl ModBus {
    #[inline]
    pub fn clear(&mut self) {
        self.values = [0.0; NUM_DEST];
    }
    #[inline]
    pub fn add(&mut self, dest: ModDest, v: f32) {
        self.values[dest.index()] += v;
    }
    #[inline]
    pub fn get(&self, dest: ModDest) -> f32 {
        self.values[dest.index()]
    }
}
