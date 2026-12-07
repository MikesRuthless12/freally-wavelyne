//! The drum machine's pads, and the acoustic kit's settings (PRD FR-144, FR-146, FR-151,
//! FR-153; roadmap TASK-331, TASK-366): what the project keeps of each, as plain numbers the
//! plugin's sampler plays from.
//!
//! - **A pad is a note.** The pads on screen show the layout's sixteen notes (FR-138); the
//!   sound the producer shapes belongs to the note, so a mirrored pair of pads plays one sound,
//!   and a hit on that note — from the song, a pad, a controller or the sequencer — plays it.
//! - **Untouched is the kit's own.** [`DrumMachine::sounds`] keeps only the notes the producer
//!   changed; every other note plays its kit's sound for that note ([`PadSound::own`]), so a
//!   new kit, a new layout or a new song needs no copying.
//! - **Edits are numbers.** A sample is never changed: its trim, fades, reverse, normalise and
//!   gain are kept beside it ([`SampleEdits`]) and applied as it plays.
//! - ⛔ **Every number arrives bounded** ([`PadSound::checked`], [`DrumMachine::checked`]): the
//!   page and a saved project are both outside the plugin, and the audio thread trusts these.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The most layers a pad has (PRD FR-144).
pub const MAX_LAYERS: usize = 4;
/// The choke groups, 1 to this (0 is none).
pub const CHOKE_GROUPS: u8 = 8;
/// The longest kit or sound id.
pub const MAX_ID: usize = 32;
/// The longest sample name a project keeps (a file name).
pub const MAX_NAME: usize = 256;
/// The longest folder a sample's name keeps (for the PDF's sample list).
pub const MAX_FOLDER: usize = 1024;
/// A sample's content hash: SHA-256 in lower-case hex.
pub const HASH_LEN: usize = 64;
/// The longest file extension kept (`flac`, `aiff` …).
pub const MAX_EXT: usize = 5;

/// The longest envelope stage (ms).
pub const MAX_STAGE_MS: f32 = 10_000.0;
/// Tune and the pitch envelope's amount, either way (semitones).
pub const MAX_TUNE: f32 = 24.0;
/// The filter's envelope amount, either way (octaves).
pub const MAX_FILTER_ENV: f32 = 6.0;
/// The quietest a gain goes (dB): below it, silent.
pub const GAIN_MIN: f32 = -60.0;
/// The loudest a pad's or layer's gain goes (dB).
pub const GAIN_MAX: f32 = 12.0;
/// A sample edit's gain may lift a quiet file further (dB).
pub const EDIT_GAIN_MAX: f32 = 24.0;
/// A layer's start, past its trim's start (ms).
pub const MAX_START_MS: f32 = 1_000.0;
/// The longest fade (ms).
pub const MAX_FADE_MS: f32 = 10_000.0;
/// The filter's cutoff range (Hz).
pub const CUTOFF_MIN: f32 = 20.0;
pub const CUTOFF_MAX: f32 = 20_000.0;
/// A microphone fader's range (dB); at the bottom, off.
pub const MIC_MIN: f32 = -60.0;
pub const MIC_MAX: f32 = 6.0;

/// The electronic kit a style's drum machine starts on (PRD FR-145, the section's decision 5):
/// the characters of the machines the generator names, each Handscore's own.
pub fn machine_kit(machine: freally_library::drumkit::Machine) -> &'static str {
    use freally_library::drumkit::Machine;
    match machine {
        Machine::Tr808 => "sub",
        Machine::Tr909 => "floor",
        Machine::Tr707 => "neon",
        Machine::Tr606 => "wire",
    }
}

/// The acoustic kit (PRD FR-151).
pub const STUDIO: &str = "studio";

/// What a style asks of the drummer (PRD FR-149), from its genre's id (an artist's or a
/// producer's base genre): rock, metal and punk drive (every kick heel-up); jazz, bossa nova
/// and swing take brushes; the soft acoustic styles rods; the rest is the standard kit.
pub fn kit_style(genre: &str) -> crate::sticking::kit::KitStyle {
    use crate::sticking::kit::KitStyle;
    let has = |word: &str| genre.split(['-', '_']).any(|w| w == word);
    if has("metal") || has("rock") || has("punk") || has("grunge") {
        KitStyle::Driving
    } else if has("jazz") || has("bossa") || has("swing") {
        KitStyle::Jazz
    } else if has("folk") || has("acoustic") || has("ballad") {
        KitStyle::Soft
    } else {
        KitStyle::Standard
    }
}

/// What plays the Drums part (PRD FR-153): the drum machine, or the drum kit.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum DrumsBy {
    /// The sampler and its electronic kit; the pad controller on stage (the default, as since
    /// `v0.8.0`: the section's decision 6).
    #[default]
    Machine,
    /// The acoustic Studio kit; the drummer on stage.
    Kit,
}

/// A sample a layer plays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SampleRef {
    /// One of Handscore's own kits' sounds — with its own velocity layers and round robins.
    #[serde(rename_all = "camelCase")]
    Own { kit: String, sound: String },
    /// The producer's own file, copied into the data folder as `samples/<hash>.<ext>`
    /// (instruction 111's answer); its name and folder as it came, for the PDF (instruction 59).
    #[serde(rename_all = "camelCase")]
    User {
        hash: String,
        ext: String,
        name: String,
        folder: String,
    },
}

/// Whether `s` can be a kit's or a sound's id: lower-case letters, digits and `_`.
fn is_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= MAX_ID
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Whether `hash` and `ext` name a file kept in the samples folder (`<sha256>.<ext>`): 64
/// lower-case hex digits and a short alphanumeric extension — never a path of any other shape.
pub fn is_kept_file(hash: &str, ext: &str) -> bool {
    hash.len() == HASH_LEN
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && !ext.is_empty()
        && ext.len() <= MAX_EXT
        && ext.bytes().all(|b| b.is_ascii_alphanumeric())
}

impl SampleRef {
    /// Whether it can name a sound: an own kit's ids, or a kept file ([`is_kept_file`]) with
    /// its name and folder in bounds.
    pub fn is_sound(&self) -> bool {
        match self {
            Self::Own { kit, sound } => is_id(kit) && is_id(sound),
            Self::User {
                hash,
                ext,
                name,
                folder,
            } => is_kept_file(hash, ext) && name.len() <= MAX_NAME && folder.len() <= MAX_FOLDER,
        }
    }
}

/// A sample's non-destructive edits (PRD FR-144): applied as it plays, the file untouched.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct SampleEdits {
    /// Where it starts and ends, as fractions of the whole (0 ≤ start < end ≤ 1).
    pub trim_start: f32,
    pub trim_end: f32,
    /// Fades inside the trim (ms).
    pub fade_in_ms: f32,
    pub fade_out_ms: f32,
    pub reverse: bool,
    /// Lifted so the trim's loudest sample is full scale.
    pub normalise: bool,
    pub gain_db: f32,
}

impl Default for SampleEdits {
    fn default() -> Self {
        Self {
            trim_start: 0.0,
            trim_end: 1.0,
            fade_in_ms: 0.0,
            fade_out_ms: 0.0,
            reverse: false,
            normalise: false,
            gain_db: 0.0,
        }
    }
}

/// One of a pad's layers (PRD FR-144).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Layer {
    pub sample: SampleRef,
    pub gain_db: f32,
    pub pan: f32,
    /// Semitones.
    pub tune: f32,
    /// Where it starts, past its trim's start (ms).
    pub start_ms: f32,
    /// The velocities it answers (both inclusive), in [`LayerMode::Velocity`].
    pub vel_lo: u8,
    pub vel_hi: u8,
    #[serde(default)]
    pub edits: SampleEdits,
}

impl Layer {
    /// A layer playing `sample` as it is, at every velocity.
    pub fn of(sample: SampleRef) -> Self {
        Self {
            sample,
            gain_db: 0.0,
            pan: 0.0,
            tune: 0.0,
            start_ms: 0.0,
            vel_lo: 1,
            vel_hi: 127,
            edits: SampleEdits::default(),
        }
    }
}

/// How a pad chooses among its layers.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LayerMode {
    /// Every layer whose range holds the hit's velocity sounds (layers overlapping stack).
    #[default]
    Velocity,
    /// One layer a hit, in turn.
    RoundRobin,
}

/// An amp envelope (ms; the sustain 0–1): attack, hold, decay to the sustain while the hit is
/// held, then release.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "AmpEnvelope")]
pub struct Envelope {
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub decay_ms: f32,
    pub sustain: f32,
    pub release_ms: f32,
}

impl Default for Envelope {
    /// A drum's one-shot: no attack to speak of, held at full, and a release long enough that
    /// the sample's own decay is what is heard.
    fn default() -> Self {
        Self {
            attack_ms: 0.5,
            hold_ms: 0.0,
            decay_ms: 0.0,
            sustain: 1.0,
            release_ms: 4_000.0,
        }
    }
}

/// The filter's type (PRD FR-144).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum FilterKind {
    #[default]
    Off,
    LowPass,
    HighPass,
    BandPass,
}

/// A pad's state-variable filter, with its own envelope (a decay from the hit).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Filter {
    pub kind: FilterKind,
    pub cutoff_hz: f32,
    /// 0 (none) to 1 (near self-oscillation).
    pub resonance: f32,
    /// How far the envelope moves the cutoff at the hit (octaves, either way).
    pub env_amount: f32,
    pub env_decay_ms: f32,
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            kind: FilterKind::Off,
            cutoff_hz: CUTOFF_MAX,
            resonance: 0.0,
            env_amount: 0.0,
            env_decay_ms: 200.0,
        }
    }
}

/// One note's sound on the drum machine (PRD FR-144).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PadSound {
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub mode: LayerMode,
    #[serde(default)]
    pub amp: Envelope,
    /// Semitones.
    #[serde(default)]
    pub tune: f32,
    /// The pitch envelope: semitones at the hit, falling to none over `pitch_decay_ms`.
    #[serde(default)]
    pub pitch_amount: f32,
    #[serde(default = "default_pitch_decay")]
    pub pitch_decay_ms: f32,
    #[serde(default)]
    pub filter: Filter,
    #[serde(default)]
    pub gain_db: f32,
    #[serde(default)]
    pub pan: f32,
    /// 1–8; a hit silences the others sounding in its group. 0: none.
    #[serde(default)]
    pub choke: u8,
    #[serde(default)]
    pub mute: bool,
    #[serde(default)]
    pub solo: bool,
}

fn default_pitch_decay() -> f32 {
    100.0
}

impl PadSound {
    /// The kit's own `sound`, untouched: one layer, every velocity, in the sound's own `choke`
    /// group (the kit's: the hats choke each other, as a real pair does).
    pub fn own(kit: &str, sound: &str, choke: u8) -> Self {
        Self {
            layers: vec![Layer::of(SampleRef::Own {
                kit: kit.to_owned(),
                sound: sound.to_owned(),
            })],
            mode: LayerMode::Velocity,
            amp: Envelope::default(),
            tune: 0.0,
            pitch_amount: 0.0,
            pitch_decay_ms: default_pitch_decay(),
            filter: Filter::default(),
            gain_db: 0.0,
            pan: 0.0,
            choke,
            mute: false,
            solo: false,
        }
    }

    /// The sound with every number inside its range (a NaN to its default), or `None` when it
    /// cannot be one — too many layers, a sample reference that is not one.
    pub fn checked(mut self) -> Option<Self> {
        if self.layers.len() > MAX_LAYERS || !self.layers.iter().all(|l| l.sample.is_sound()) {
            return None;
        }
        // Not a number: the default's.
        let (edits, amp, filter) = (
            SampleEdits::default(),
            Envelope::default(),
            Filter::default(),
        );
        for layer in &mut self.layers {
            layer.gain_db = clamp(layer.gain_db, GAIN_MIN, GAIN_MAX, 0.0);
            layer.pan = clamp(layer.pan, -1.0, 1.0, 0.0);
            layer.tune = clamp(layer.tune, -MAX_TUNE, MAX_TUNE, 0.0);
            layer.start_ms = clamp(layer.start_ms, 0.0, MAX_START_MS, 0.0);
            layer.vel_lo = layer.vel_lo.clamp(1, 127);
            layer.vel_hi = layer.vel_hi.clamp(layer.vel_lo, 127);
            let e = &mut layer.edits;
            e.trim_start = clamp(e.trim_start, 0.0, 0.999, edits.trim_start);
            e.trim_end = clamp(e.trim_end, 0.0, 1.0, edits.trim_end).max(e.trim_start + 0.001);
            e.fade_in_ms = clamp(e.fade_in_ms, 0.0, MAX_FADE_MS, edits.fade_in_ms);
            e.fade_out_ms = clamp(e.fade_out_ms, 0.0, MAX_FADE_MS, edits.fade_out_ms);
            e.gain_db = clamp(e.gain_db, GAIN_MIN, EDIT_GAIN_MAX, edits.gain_db);
        }
        let a = &mut self.amp;
        a.attack_ms = clamp(a.attack_ms, 0.0, MAX_STAGE_MS, amp.attack_ms);
        a.hold_ms = clamp(a.hold_ms, 0.0, MAX_STAGE_MS, amp.hold_ms);
        a.decay_ms = clamp(a.decay_ms, 0.0, MAX_STAGE_MS, amp.decay_ms);
        a.sustain = clamp(a.sustain, 0.0, 1.0, amp.sustain);
        a.release_ms = clamp(a.release_ms, 0.0, MAX_STAGE_MS, amp.release_ms);
        self.tune = clamp(self.tune, -MAX_TUNE, MAX_TUNE, 0.0);
        self.pitch_amount = clamp(self.pitch_amount, -MAX_TUNE, MAX_TUNE, 0.0);
        let decay = default_pitch_decay();
        self.pitch_decay_ms = clamp(self.pitch_decay_ms, 1.0, MAX_STAGE_MS, decay);
        let f = &mut self.filter;
        f.cutoff_hz = clamp(f.cutoff_hz, CUTOFF_MIN, CUTOFF_MAX, filter.cutoff_hz);
        f.resonance = clamp(f.resonance, 0.0, 1.0, filter.resonance);
        f.env_amount = clamp(
            f.env_amount,
            -MAX_FILTER_ENV,
            MAX_FILTER_ENV,
            filter.env_amount,
        );
        f.env_decay_ms = clamp(f.env_decay_ms, 1.0, MAX_STAGE_MS, filter.env_decay_ms);
        self.gain_db = clamp(self.gain_db, GAIN_MIN, GAIN_MAX, 0.0);
        self.pan = clamp(self.pan, -1.0, 1.0, 0.0);
        self.choke = self.choke.min(CHOKE_GROUPS);
        Some(self)
    }
}

/// `x` inside `lo..=hi`; not a number, `fallback`.
fn clamp(x: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if x.is_nan() {
        fallback
    } else {
        x.clamp(lo, hi)
    }
}

/// The character section (PRD FR-146, the section's decision 8), Handscore's own: 0 is none.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Character {
    /// Soft saturation, 0–1.
    pub drive: f32,
    /// The attack lifted against the body, 0–1.
    pub snap: f32,
    /// A tilt, −1 dark to 1 bright.
    pub tone: f32,
    /// The rate and the bits brought down, 0–1.
    pub crush: f32,
}

impl Character {
    fn checked(&mut self) {
        self.drive = clamp(self.drive, 0.0, 1.0, 0.0);
        self.snap = clamp(self.snap, 0.0, 1.0, 0.0);
        self.tone = clamp(self.tone, -1.0, 1.0, 0.0);
        self.crush = clamp(self.crush, 0.0, 1.0, 0.0);
    }

    /// Whether every knob is at none: the sound passes untouched.
    pub fn is_flat(&self) -> bool {
        *self == Self::default()
    }
}

/// The drum machine as the project keeps it (PRD FR-144, FR-146).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct DrumMachine {
    /// The kit every note starts from; none, the style's ([`machine_kit`]).
    #[ts(optional)]
    pub kit: Option<String>,
    /// The notes whose sound the producer changed; every other plays its kit's own.
    #[ts(type = "Record<number, PadSound>")]
    pub sounds: BTreeMap<u8, PadSound>,
    pub character: Character,
}

impl DrumMachine {
    /// The machine with every number in range; a sound that cannot be one dropped (its note
    /// back to the kit's own), a kit id that is not one forgotten.
    pub fn checked(mut self) -> Self {
        if self.kit.as_deref().is_some_and(|k| !is_id(k)) {
            self.kit = None;
        }
        self.sounds = std::mem::take(&mut self.sounds)
            .into_iter()
            .filter(|(note, _)| *note <= 127)
            .filter_map(|(note, sound)| sound.checked().map(|s| (note, s)))
            .collect();
        self.character.checked();
        self
    }

    /// Every user sample the machine plays, once each, in note order (the PDF's list).
    pub fn user_samples(&self) -> Vec<&SampleRef> {
        let mut seen: Vec<&SampleRef> = Vec::new();
        for layer in self.sounds.values().flat_map(|s| &s.layers) {
            if matches!(layer.sample, SampleRef::User { .. }) && !seen.contains(&&layer.sample) {
                seen.push(&layer.sample);
            }
        }
        seen
    }
}

/// The acoustic kit's microphones (PRD FR-151): each perspective's fader (dB).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Mics {
    pub close_db: f32,
    pub overheads_db: f32,
    pub room_db: f32,
}

impl Default for Mics {
    /// The close microphones at full, the overheads under them, the room well under: a
    /// produced kit's usual balance (each perspective is rendered at the same peak).
    fn default() -> Self {
        Self {
            close_db: 0.0,
            overheads_db: -6.0,
            room_db: -10.0,
        }
    }
}

/// The drum kit's settings as the project keeps them (PRD FR-149, FR-151).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct KitSettings {
    pub mics: Mics,
    pub character: Character,
    /// The kit mirrored, for a left-handed drummer.
    pub left_handed: bool,
    /// The left hand on the hats (the hands uncrossed).
    pub open_handed: bool,
}

impl KitSettings {
    /// The settings with every number in range.
    pub fn checked(mut self) -> Self {
        let (m, mics) = (&mut self.mics, Mics::default());
        m.close_db = clamp(m.close_db, MIC_MIN, MIC_MAX, mics.close_db);
        m.overheads_db = clamp(m.overheads_db, MIC_MIN, MIC_MAX, mics.overheads_db);
        m.room_db = clamp(m.room_db, MIC_MIN, MIC_MAX, mics.room_db);
        self.character.checked();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(hash: &str) -> SampleRef {
        SampleRef::User {
            hash: hash.to_owned(),
            ext: "wav".to_owned(),
            name: "kick.wav".to_owned(),
            folder: "C:/Samples".to_owned(),
        }
    }

    #[test]
    fn a_sound_out_of_range_comes_back_in_range() {
        let mut sound = PadSound::own("sub", "kick", 0);
        sound.tune = 99.0;
        sound.gain_db = f32::NAN;
        sound.choke = 200;
        sound.filter.cutoff_hz = 5.0;
        sound.layers[0].vel_lo = 0;
        sound.layers[0].vel_hi = 0;
        sound.layers[0].edits.trim_start = 0.9;
        sound.layers[0].edits.trim_end = 0.2;
        let checked = sound.checked().expect("a sound");
        assert_eq!(checked.tune, MAX_TUNE);
        assert_eq!(checked.gain_db, 0.0);
        assert_eq!(checked.choke, CHOKE_GROUPS);
        assert_eq!(checked.filter.cutoff_hz, CUTOFF_MIN);
        assert_eq!((checked.layers[0].vel_lo, checked.layers[0].vel_hi), (1, 1));
        let e = &checked.layers[0].edits;
        assert!(e.trim_start < e.trim_end);
    }

    #[test]
    fn a_sound_that_cannot_be_one_is_refused() {
        let mut five = PadSound::own("sub", "kick", 0);
        five.layers = vec![five.layers[0].clone(); MAX_LAYERS + 1];
        assert!(five.checked().is_none());
        let mut bad = PadSound::own("sub", "kick", 0);
        bad.layers[0].sample = user("not-a-hash");
        assert!(bad.checked().is_none());
        let mut escape = PadSound::own("sub", "kick", 0);
        escape.layers[0].sample = SampleRef::Own {
            kit: "../etc".to_owned(),
            sound: "kick".to_owned(),
        };
        assert!(escape.checked().is_none());
        let mut ok = PadSound::own("sub", "kick", 0);
        ok.layers[0].sample = user(&"a".repeat(HASH_LEN));
        assert!(ok.checked().is_some());
    }

    #[test]
    fn a_machine_keeps_its_user_samples_once_each() {
        let mut machine = DrumMachine::default();
        let mut kick = PadSound::own("sub", "kick", 0);
        kick.layers.push(Layer::of(user(&"b".repeat(HASH_LEN))));
        let mut snare = PadSound::own("sub", "snare", 0);
        snare.layers[0] = Layer::of(user(&"b".repeat(HASH_LEN)));
        machine.sounds.insert(36, kick);
        machine.sounds.insert(38, snare);
        assert_eq!(machine.user_samples().len(), 1);
        let json = serde_json::to_string(&machine).unwrap();
        let back: DrumMachine = serde_json::from_str(&json).unwrap();
        assert_eq!(back, machine);
        assert_eq!(back.checked(), machine);
    }
}
