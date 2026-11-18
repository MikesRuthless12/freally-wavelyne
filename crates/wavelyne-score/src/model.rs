//! Every persisted and wire type (Handscore's PRD § 3), exported to
//! `src/bindings/score.ts` with `ts-rs`.
//!
//! Ticks are absolute from the start of the arrangement at **PPQ 960**
//! (MIDI Master's `engine::pattern::PPQ`). Pitch is MIDI 0–127; **60 = C4**; the
//! piano range is **21 (A0) – 108 (C8)**.
//!
//! ⛔ **One file.** Every type here, with the engine's own types it reaches
//! (`Scale`, `Complexity`, `Song` …), is declared in `score.ts`, never in two
//! files that drift: `crate::bindings` writes it, and says why it is not
//! `#[ts(export)]` per type (Phase M1, TASK-315).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use engine::context::Complexity;
pub use engine::pattern::Scale;

/// Pulses per quarter note, MIDI Master's.
pub const PPQ: u32 = engine::pattern::PPQ;
/// The piano's lowest and highest keys: A0 and C8.
pub const PIANO_LOW: u8 = 21;
pub const PIANO_HIGH: u8 = 108;

/// A 64-bit seed on the wire as a decimal string: JavaScript's numbers stop
/// being exact at 2^53, and a seed that rounds is a different song.
mod seed_as_string {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(seed: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&seed.to_string())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// [`seed_as_string`] for each seed of a map.
mod seeds_as_strings {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::PartKind;

    pub fn serialize<S: Serializer>(
        seeds: &BTreeMap<PartKind, u64>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        seeds
            .iter()
            .map(|(kind, seed)| (*kind, seed.to_string()))
            .collect::<BTreeMap<_, _>>()
            .serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<BTreeMap<PartKind, u64>, D::Error> {
        BTreeMap::<PartKind, String>::deserialize(d)?
            .into_iter()
            .map(|(kind, seed)| Ok((kind, seed.parse().map_err(serde::de::Error::custom)?)))
            .collect()
    }
}

/// [`seed_as_string`] for an optional seed.
mod opt_seed_as_string {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(seed: &Option<u64>, s: S) -> Result<S::Ok, S::Error> {
        match seed {
            Some(seed) => s.serialize_str(&seed.to_string()),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
        Option::<String>::deserialize(d)?
            .map(|seed| seed.parse().map_err(serde::de::Error::custom))
            .transpose()
    }
}

/// The four parts Handscore knows. Order is the sheet order (left → right on the desk).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PartKind {
    Chords,
    Melody,
    Counter,
    Bass,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlayedNote {
    /// Stable within the arrangement; sheets map highlights by id.
    pub id: u32,
    pub start_tick: u32,
    /// ≥ 1.
    pub len_ticks: u32,
    /// 21..=108 after range folding.
    pub pitch: u8,
    /// 1..=127.
    pub vel: u8,
    /// MIDI Master's 808 slide target; generated parts only (FR-067).
    pub slide_to: Option<u8>,
    /// The engine's slide time — `None` is the rest of the note, MIDI Master's own rule.
    pub slide_ms: Option<u16>,
    /// How far the slide's two exported notes overlap — `None` is MIDI Master's 32nd
    /// (`engine::midi`'s writer; owner instruction 22, PRD FR-067).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub slide_overlap_ticks: Option<u16>,
}

impl PlayedNote {
    /// A note with no slide (everything but a generated 808 bassline).
    pub fn new(id: u32, start_tick: u32, len_ticks: u32, pitch: u8, vel: u8) -> Self {
        Self {
            id,
            start_tick,
            len_ticks,
            pitch,
            vel,
            slide_to: None,
            slide_ms: None,
            slide_overlap_ticks: None,
        }
    }

    /// The engine's note for this one (its fingerprint and its MIDI writer), its 808 slide
    /// with it.
    // ⚠ Every field the engine's `Note` requires is written from a typed value.
    #[allow(clippy::expect_used)]
    pub fn to_engine(&self) -> engine::pattern::Note {
        serde_json::from_value(serde_json::json!({
            "startTick": self.start_tick,
            "lenTicks": self.len_ticks.max(1),
            "pitch": self.pitch,
            "vel": self.vel.clamp(1, 127),
            "slideToPitch": self.slide_to,
            "slideMs": self.slide_ms,
            "slideOverlapTicks": self.slide_overlap_ticks,
        }))
        .expect("the engine's note reads from its four required fields")
    }
}

/// ⚠ `ArrangementPart` on the page: the shared engine's own `Part` (which part, the drums
/// included) is a song's section's key there (PRD FR-111), under its own name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "ArrangementPart")]
pub struct Part {
    pub kind: PartKind,
    /// Sorted by `(start_tick, pitch)`.
    pub notes: Vec<PlayedNote>,
    /// `None` for imports and classics.
    #[serde(with = "opt_seed_as_string")]
    #[ts(type = "string | null")]
    pub take_seed: Option<u64>,
    pub muted: bool,
    pub solo: bool,
    /// Generate keeps a locked part.
    pub locked: bool,
    /// e.g. "Bassline (808)" when the 808 is the bassline.
    pub label: Option<String>,
    /// The part's gain on its knob, in dB ([`LEVEL_MIN`]..=[`LEVEL_MAX`]): the
    /// drag's and Export's CC 7 (owner instruction 63).
    #[serde(default)]
    pub level: f32,
    /// The part's pan on its knob, −1 (left) to 1 (right): the drag's and
    /// Export's CC 10.
    #[serde(default)]
    pub pan: f32,
    /// The part's sound on its mixer strip (PRD FR-104).
    #[serde(default)]
    pub sound: StripSound,
    /// The part's compressor on its strip, off until switched on (PRD FR-104).
    #[serde(default)]
    pub compressor: StripCompressor,
    /// The part's envelopes (PRD FR-090); none is every one bypassed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub envelopes: Option<crate::envelope::PartEnvelopes>,
}

/// A part's sound on its strip (PRD FR-104, FR-108): the shared engine's own
/// effects as the strip's knobs. The three bands are in dB, 0 flat (an exact
/// bypass); Room, Echo and Heat run 0 to 1, and `None` is the instrument's own
/// — an untouched strip sounds as the instrument does, its reverb and all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct StripSound {
    /// The low shelf (120 Hz).
    pub low: f32,
    /// The bell (1 kHz).
    pub mid: f32,
    /// The high shelf (6 kHz).
    pub high: f32,
    pub room: Option<f32>,
    pub echo: Option<f32>,
    pub heat: Option<f32>,
    /// The Granular knob, 0 (not there) to 1 (only the wash): PRD FR-089.
    pub granular: f32,
}

/// A part's compressor on its strip (PRD FR-104): Freally Wavelyne's, its
/// ranges and defaults, off until switched on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct StripCompressor {
    pub on: bool,
    /// −60 … 0 dB.
    pub threshold_db: f32,
    /// 1 … 20.
    pub ratio: f32,
    /// 0.05 … 300 ms.
    pub attack_ms: f32,
    /// 5 … 3000 ms.
    pub release_ms: f32,
    /// 0 … 24 dB.
    pub knee_db: f32,
    /// −12 … +24 dB.
    pub makeup_db: f32,
    /// 0 … 1, dry to wet.
    pub mix: f32,
}

impl Default for StripCompressor {
    fn default() -> Self {
        Self {
            on: false,
            threshold_db: -18.0,
            ratio: 4.0,
            attack_ms: 10.0,
            release_ms: 150.0,
            knee_db: 6.0,
            makeup_db: 0.0,
            mix: 1.0,
        }
    }
}

impl StripCompressor {
    /// Each control's range, in field order.
    const RANGES: [(f32, f32); 7] = [
        (-60.0, 0.0),
        (1.0, 20.0),
        (0.05, 300.0),
        (5.0, 3000.0),
        (0.0, 24.0),
        (-12.0, 24.0),
        (0.0, 1.0),
    ];

    fn values(&self) -> [f32; 7] {
        [
            self.threshold_db,
            self.ratio,
            self.attack_ms,
            self.release_ms,
            self.knee_db,
            self.makeup_db,
            self.mix,
        ]
    }

    /// Every control held to its range; one that is not a number is its default.
    #[must_use]
    pub fn clamped(self) -> Self {
        let d = Self::default().values();
        let mut v = self.values();
        for ((v, (lo, hi)), d) in v.iter_mut().zip(Self::RANGES).zip(d) {
            *v = if v.is_finite() { v.clamp(lo, hi) } else { d };
        }
        let [threshold_db, ratio, attack_ms, release_ms, knee_db, makeup_db, mix] = v;
        Self {
            on: self.on,
            threshold_db,
            ratio,
            attack_ms,
            release_ms,
            knee_db,
            makeup_db,
            mix,
        }
    }

    /// Whether every control is a number in its range.
    pub fn is_sound(&self) -> bool {
        self.values()
            .iter()
            .zip(Self::RANGES)
            .all(|(v, (lo, hi))| v.is_finite() && (lo..=hi).contains(v))
    }
}

/// How far each band of a strip's EQ boosts or cuts, in dB.
pub const BAND_DB: f32 = 18.0;

impl StripSound {
    /// Every knob held to its range; one that is not a number is untouched.
    #[must_use]
    pub fn clamped(self) -> Self {
        let band = |db: f32| {
            if db.is_finite() {
                db.clamp(-BAND_DB, BAND_DB)
            } else {
                0.0
            }
        };
        let amount = |v: Option<f32>| v.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 1.0));
        Self {
            low: band(self.low),
            mid: band(self.mid),
            high: band(self.high),
            room: amount(self.room),
            echo: amount(self.echo),
            heat: amount(self.heat),
            granular: if self.granular.is_finite() {
                self.granular.clamp(0.0, 1.0)
            } else {
                0.0
            },
        }
    }

    /// Whether every knob is a number in its range.
    pub fn is_sound(&self) -> bool {
        let band = |db: f32| db.is_finite() && (-BAND_DB..=BAND_DB).contains(&db);
        let amount = |v: Option<f32>| v.is_none_or(|v| v.is_finite() && (0.0..=1.0).contains(&v));
        band(self.low)
            && band(self.mid)
            && band(self.high)
            && amount(self.room)
            && amount(self.echo)
            && amount(self.heat)
            && self.granular.is_finite()
            && (0.0..=1.0).contains(&self.granular)
    }
}

/// A part's gain knob: its floor and ceiling in dB (the mixer's fader law,
/// roadmap Phase 4B: above 0 dB cannot travel in MIDI). The floor is −∞: a
/// part there is silent, exactly.
pub const LEVEL_MIN: f32 = -96.0;
pub const LEVEL_MAX: f32 = 6.0;

impl Part {
    /// A part of `notes`, sorted by `(start_tick, pitch)`, with no take seed and
    /// nothing muted, soloed, locked or labelled — a classic's, a passage's.
    pub fn new(kind: PartKind, mut notes: Vec<PlayedNote>) -> Self {
        notes.sort_by_key(|n| (n.start_tick, n.pitch));
        Self {
            kind,
            notes,
            take_seed: None,
            muted: false,
            solo: false,
            locked: false,
            label: None,
            level: 0.0,
            pan: 0.0,
            sound: StripSound::default(),
            compressor: StripCompressor::default(),
            envelopes: None,
        }
    }
}

/// A scale's semitones above its root — the engine's one table, which the
/// rolls tint and fold by (owner instruction 96).
pub fn scale_semitones(scale: Scale) -> &'static [u8] {
    engine::theory::scale_semitones(scale)
}

/// Whether a scale is minor: its third over the root is the minor third.
pub fn is_minor(scale: Scale) -> bool {
    let tones = scale_semitones(scale);
    tones.contains(&3) && !tones.contains(&4)
}

/// Ticks in one bar of `time_sig`.
pub fn bar_ticks(time_sig: (u8, u8)) -> u32 {
    beat_ticks(time_sig) * u32::from(time_sig.0)
}

/// Ticks in one beat of `time_sig` (its lower number's note).
pub fn beat_ticks(time_sig: (u8, u8)) -> u32 {
    (PPQ * 4 / u32::from(time_sig.1.max(1))).max(1)
}

/// Milliseconds in one tick at `bpm`.
pub fn ms_per_tick(bpm: f32) -> f64 {
    60_000.0 / (f64::from(bpm.max(1.0)) * f64::from(PPQ))
}

/// `notes` sorted by `(start_tick, pitch)`, one note a pitch a moment.
pub fn one_a_moment(notes: &mut Vec<PlayedNote>) {
    notes.sort_by_key(|n| (n.start_tick, n.pitch));
    notes.dedup_by(|b, a| a.start_tick == b.start_tick && a.pitch == b.pitch);
}

/// The chord of the harmonic plan sounding at `tick`, if any.
pub fn chord_at(chords: &[ChordMark], tick: u32) -> Option<&ChordMark> {
    chords
        .iter()
        .rev()
        .find(|c| c.start_tick <= tick && tick < c.start_tick + c.len_ticks)
}

/// A key's name for a file, as MIDI Master names it ("C# Minor") — the
/// engine's one way.
pub fn key_label(key_root: u8, scale: Scale) -> String {
    engine::theory::key_label(key_root, scale)
}

impl Arrangement {
    /// The id the next note made gets: one past every note's in the song.
    pub fn next_note_id(&self) -> u32 {
        self.parts
            .iter()
            .flat_map(|p| p.notes.iter())
            .chain(self.drums.iter().flat_map(|d| d.notes.iter()))
            .map(|n| n.id + 1)
            .max()
            .unwrap_or(0)
    }

    /// Whether `part` is heard (PRD FR-105, Wavelyne's rule): mute wins over
    /// solo, and while any part — or the drums — is soloed only the soloed ones are.
    pub fn heard(&self, part: &Part) -> bool {
        !part.muted && (part.solo || !self.any_solo())
    }

    /// Whether the drums are heard, by the same rule (PRD FR-119).
    pub fn drums_heard(&self) -> bool {
        self.drums
            .as_ref()
            .is_some_and(|d| !d.notes.is_empty() && !d.muted && (d.solo || !self.any_solo()))
    }

    /// Whether any part, or the drums, is soloed.
    fn any_solo(&self) -> bool {
        self.parts.iter().any(|p| p.solo) || self.drums.as_ref().is_some_and(|d| d.solo)
    }

    /// ⛔ Whether it keeps every bound the app keeps — what a project file,
    /// which anyone can hand you, must meet before it goes on stage: a metre
    /// with beats, bars and a tempo in range; each part once, its notes on the
    /// keyboard and starting inside the song; the knobs and the words in bounds.
    pub fn is_sound(&self) -> bool {
        let (num, den) = self.time_sig;
        let mut kinds = Vec::new();
        (1..=32).contains(&num)
            && [1, 2, 4, 8, 16, 32].contains(&den)
            && (1..=1024).contains(&self.bars)
            && self.loop_ticks > 0
            && self.bpm.is_finite()
            && (BPM_MIN..=BPM_MAX).contains(&self.bpm)
            && self.key_root < 12
            && self.parts.iter().all(|p| {
                let first = !kinds.contains(&p.kind);
                kinds.push(p.kind);
                first
                    && notes_are_sound(&p.notes, self.loop_ticks)
                    && p.level.is_finite()
                    && (LEVEL_MIN..=LEVEL_MAX).contains(&p.level)
                    && p.sound.is_sound()
                    && p.compressor.is_sound()
                    && p.envelopes.as_ref().is_none_or(|e| e.is_sound())
                    && p.pan.is_finite()
                    && (-1.0..=1.0).contains(&p.pan)
            })
            && self.lyrics.iter().all(Lyrics::is_sound)
            && self
                .drums
                .as_ref()
                .is_none_or(|d| d.is_sound(self.loop_ticks))
    }
}

/// Notes the editor can work on: at most [`crate::edit::MAX_NOTES`], each on
/// the keyboard, heard, of some length, starting inside a song `song` long.
pub fn notes_are_sound(notes: &[PlayedNote], song: u32) -> bool {
    notes.len() <= crate::edit::MAX_NOTES
        && notes.iter().all(|n| {
            (PIANO_LOW..=PIANO_HIGH).contains(&n.pitch)
                && (1..=127).contains(&n.vel)
                && n.len_ticks > 0
                && n.start_tick < song
        })
}

/// The tempo's range: a commercial DAW's (owner instruction 101).
pub const BPM_MIN: f32 = 20.0;
pub const BPM_MAX: f32 = 999.0;

/// Where an arrangement came from — and so what it may do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Origin {
    Generated {
        style_id: String,
        base: Option<String>,
        #[serde(with = "seed_as_string")]
        #[ts(type = "string")]
        song_seed: u64,
    },
    /// The display name only, never a path.
    ImportedAudio {
        file_name: String,
        /// Its own melody check as it came in, when that locked anything (owner instructions
        /// 53, 56; TASK-317): carried with it, so an edit never frees what it locked.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        check: Option<crate::matching::MatchReport>,
    },
    ImportedMidi {
        file_name: String,
        /// As an audio import's.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        check: Option<crate::matching::MatchReport>,
    },
    /// ⛔ Never persisted as notes; only its chords may leave (owner
    /// instructions 53, 56 — the melody check locks the rest).
    Classic { id: String },
    /// A classic flipped into a new song by its Re-Dream (owner instruction
    /// 60): an original song, kept only when nothing of it matches a song.
    Flipped { from: String },
    /// A song built by hand on the Song view (PRD FR-113): the producer's own.
    Hand,
}

/// Playable (by construction, for two hands) or Raw (MIDI Master's notes exactly).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Voicing {
    Playable,
    Raw,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Arrangement {
    /// Bumps on every change; the UI keys caches on it.
    #[serde(with = "seed_as_string")]
    #[ts(type = "string")]
    pub id: u64,
    pub origin: Origin,
    /// 20.0..=999.0, a commercial DAW's range (owner instruction 101).
    pub bpm: f32,
    /// `(num, den)`, `den` ∈ {2, 4, 8}.
    pub time_sig: (u8, u8),
    /// Pitch class 0..=11 (0 = C).
    pub key_root: u8,
    pub scale: Scale,
    /// 1..=32.
    pub bars: u16,
    /// Always [`PPQ`].
    pub ppq: u32,
    pub voicing: Voicing,
    /// 1..=4, only the parts present, in [`PartKind`] order.
    pub parts: Vec<Part>,
    /// `bars` × ticks per bar.
    pub loop_ticks: u32,
    /// The words sung to its parts (owner instruction 92): a classic's own, or
    /// the producer's; at most one entry a part, the Melody's and the Counter's.
    #[serde(default)]
    pub lyrics: Vec<Lyrics>,
    /// The drums (PRD FR-119, FR-141): the Song view's and the loop's, where the style has
    /// them, or played in (FR-142); on the pads (FR-139) and on the drum sheet (FR-140).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub drums: Option<Drums>,
}

/// A song's drums (PRD FR-119): MIDI Master's drums generator's hits played by the style's
/// drum machine on a strip of their own, after the four parts and before the master.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Drums {
    /// Each hit, its pitch its General MIDI drum note (36 the kick, 38 the snare, 42 the
    /// closed hat …), sorted by `(start_tick, pitch)`.
    pub notes: Vec<PlayedNote>,
    /// The drum machine whose sounds they play on (MIDI Master's `drumkit::Machine`).
    #[ts(type = "\"tr808\" | \"tr909\" | \"tr707\" | \"tr606\"")]
    pub machine: freally_library::drumkit::Machine,
    pub muted: bool,
    pub solo: bool,
    /// The strip's fader, in dB ([`LEVEL_MIN`]..=[`LEVEL_MAX`]): the drag's CC 7.
    #[serde(default)]
    pub level: f32,
    /// The strip's pan, −1 (left) to 1 (right): the drag's CC 10.
    #[serde(default)]
    pub pan: f32,
    /// Played in (a take, PRD FR-142) or edited in the sequencer (FR-147), not as generated:
    /// Playable voicing never thins it.
    #[serde(default)]
    pub played: bool,
    /// The sequencer's swing (PRD FR-147): how far past straight the grid's off-beat
    /// sixteenths sit, as a fraction of a sixteenth — 0 straight, 0.5 the most
    /// ([`crate::drums::edit::SWING_MAX`]).
    #[serde(default)]
    pub swing: f32,
    /// An imported drum part's notes as they came (PRD FR-152), which the project's Drum Map
    /// makes into `notes`; none for generated drums.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub raw: Option<Vec<PlayedNote>>,
    /// The hits the Drum Map puts on no kit piece (*not on the kit*, an 808's sub notes), by
    /// `(start_tick, pitch)`: heard, never played by the drummer (FR-152).
    /// (The page does not read it: the plan lists them, `KitPlan::not_on_kit`.)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(skip)]
    pub off_kit: Vec<(u32, u8)>,
    /// Kept by Generate and refused a re-roll, as a locked part is (owner instructions 136–137,
    /// TASK-381).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub locked: bool,
    /// The drums generator's take, where it is not the record's own (a re-roll, drums added):
    /// so the history and a reopened project bring the same drums back (TASK-381).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "opt_seed_as_string"
    )]
    #[ts(optional, type = "string")]
    pub take_seed: Option<u64>,
    /// The style drums were added in, to a song that had none (a classic, an import, a song
    /// built by hand — TASK-381): what a re-roll of them writes in again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub style: Option<StyleRef>,
}

impl Drums {
    /// The strip's flags and knobs (mute, solo, level, pan) taken from `from`.
    pub fn copy_mix(&mut self, from: &Self) {
        self.muted = from.muted;
        self.solo = from.solo;
        self.level = from.level;
        self.pan = from.pan;
    }

    /// The strip's knobs and flags, and its machine, without a hit: what a mix keeps.
    pub fn knobs(&self) -> Self {
        let mut knobs = Self {
            machine: self.machine,
            ..Self::default()
        };
        knobs.copy_mix(self);
        knobs
    }

    /// Within the bounds the app keeps: hits on MIDI's notes, heard, of some length, starting
    /// inside a song `song` long; the knobs in range.
    pub fn is_sound(&self, song: u32) -> bool {
        self.notes.len() <= MAX_DRUM_HITS
            && self.notes.iter().all(|n| {
                n.pitch < 128
                    && (1..=127).contains(&n.vel)
                    && n.len_ticks > 0
                    && n.start_tick < song
            })
            && self.level.is_finite()
            && (LEVEL_MIN..=LEVEL_MAX).contains(&self.level)
            && self.pan.is_finite()
            && (-1.0..=1.0).contains(&self.pan)
            && (0.0..=crate::drums::edit::SWING_MAX).contains(&self.swing)
            && self.raw.as_ref().is_none_or(|raw| {
                raw.len() <= MAX_DRUM_HITS
                    && raw
                        .iter()
                        .all(|n| n.pitch < 128 && (1..=127).contains(&n.vel) && n.len_ticks > 0)
            })
            && self.off_kit.len() <= MAX_DRUM_HITS
    }
}

/// The most drum hits a song carries: a thousand bars of sixty-fourth notes on every lane
/// would be past it, any real song far inside.
pub const MAX_DRUM_HITS: usize = 200_000;

/// A part's words as typed (owner instructions 92, 99): a line to a bar, `-`
/// between a word's syllables, `_` holding one over the next note
/// ([`crate::lyrics`] fits them).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    pub part: PartKind,
    pub text: String,
}

impl Lyrics {
    /// Within the lyrics box's bounds (`crate::lyrics`).
    pub fn is_sound(&self) -> bool {
        self.text.chars().count() <= crate::lyrics::MAX_CHARS
            && self.text.lines().count() <= crate::lyrics::MAX_LINES
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Hand {
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FingerEvent {
    pub note_id: u32,
    pub part: PartKind,
    pub start_tick: u32,
    pub len_ticks: u32,
    pub pitch: u8,
    pub vel: u8,
    pub hand: Hand,
    /// 1 = thumb … 5 = little finger (pianist numbering).
    pub finger: u8,
}

/// A drum hit on the pad controller (PRD FR-139): the pad, the hand and the finger that
/// strike it — the counterpart of [`FingerEvent`] at a keyboard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PadEvent {
    pub note_id: u32,
    pub start_tick: u32,
    pub len_ticks: u32,
    /// The General MIDI drum note the pad plays (the hit's note, folded to the layout's).
    pub pitch: u8,
    pub vel: u8,
    /// 0–15, from the bottom-left pad, row by row away from the player.
    pub pad: u8,
    pub hand: Hand,
    /// 1 = thumb … 5 = little finger.
    pub finger: u8,
}

/// The fingers a finger drummer plays with (PRD FR-139), as the course adds them: one index
/// finger; both; the thumbs on the kick; the middle fingers on the hats with the index; and
/// the mature set — thumbs on the kicks, index fingers on the snares, middle and ring fingers
/// on the hats and the rest.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PadFingers {
    OneIndex,
    Index,
    Thumbs,
    IndexMiddle,
    #[default]
    Full,
}

/// Where a hand "sits" from this tick on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HandAnchor {
    pub tick: u32,
    pub hand: Hand,
    /// The key under the thumb in this position.
    pub thumb_pitch: u8,
    pub span_low: u8,
    pub span_high: u8,
}

/// A fretting-hand event (guitars and basses), the counterpart of
/// [`FingerEvent`] at a keyboard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FretEvent {
    pub note_id: u32,
    pub start_tick: u32,
    pub len_ticks: u32,
    /// 0 = the lowest string.
    pub string: u8,
    /// 0 = open.
    pub fret: u8,
    /// 1 index … 4 little; 0 = open string; 5 = thumb over the neck (rare, flagged).
    pub finger: u8,
    /// A barre from this string up to `barre_to`.
    pub barre_to: Option<u8>,
    /// "pick" | "hammer" | "pull" | "slide" (FR-067; legato notes get no stroke) | "ghost"
    /// (a bass's dead note: the finger lies on the string without pressing it, PRD FR-059).
    pub technique: String,
    /// The fret the finger slides from, on the same string.
    pub slide_from: Option<u8>,
    /// The fret an 808 slide glides to on the same string (PRD FR-067): the note is plucked
    /// once and the finger travels there, its `steps` the wires it crosses on the way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub slide_to: Option<u8>,
    /// A slide's steps (PRD FR-067): the tick the fingertip crosses each fret wire between
    /// `slide_from` and `fret` (or, for a glide, between `fret` and `slide_to`) — when the
    /// sound steps a semitone and the stage's fingertip passes the wire, the one timing both
    /// read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<u32>,
}

/// A picking-hand event.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StrokeEvent {
    pub tick: u32,
    /// One string for a pick or pluck; several for a strum.
    pub strings: Vec<u8>,
    /// "down" | "up" (pick/strum) | "rest" (rest stroke) | "free" | "rake" (a bass finger
    /// carried on to the next lower string) | "slap" (the thumb) | "pop" | "ghost".
    pub direction: String,
    /// Who strikes: "pick" | "p" (the thumb) | "i" | "m" | "a".
    pub by: String,
    pub vel: u8,
    /// Each string's note, in `strings`' order (none for a stroke that misses).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<u32>,
    /// When each string sounds after `tick`, in ticks, in `strings`' order (PRD FR-064: a
    /// strum's strings 8–25 ms apart) — the one timing the sound, the stage and the drag share.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offsets: Vec<u32>,
}

/// Derived, never persisted: recomputed whenever the arrangement or its voicing changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HandPlan {
    #[serde(with = "seed_as_string")]
    #[ts(type = "string")]
    pub arrangement_id: u64,
    pub instrument: InstrumentId,
    /// Keyboards; sorted by `start_tick`.
    pub events: Vec<FingerEvent>,
    /// Fretted instruments; sorted by `start_tick`.
    pub frets: Vec<FretEvent>,
    /// Fretted instruments' picking hand; sorted by tick.
    pub strokes: Vec<StrokeEvent>,
    /// The pad controller's hits (the Drums part); sorted by `start_tick`.
    #[serde(default)]
    pub pads: Vec<PadEvent>,
    /// The Drums part's note ids with no piece on the pads (the generator's effects).
    #[serde(default)]
    pub off_pads: Vec<u32>,
    /// The drum kit's plan (PRD FR-149): the Drums part on the kit's hands and feet, while the
    /// kit plays the drums (FR-153).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kit: Option<crate::sticking::kit::KitPlan>,
    /// Sorted by tick, per hand.
    pub anchors: Vec<HandAnchor>,
    /// Note ids no finger plays (Raw voicing / imports only).
    pub unreachable: Vec<u32>,
    /// ⛔ A short keyboard's octave buttons (TASK-951): from each tick on, how many octaves the
    /// player has shifted, as the synth's lamps show. Empty: never shifted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub octaves: Vec<OctaveShift>,
    /// ⛔ The other families' touches (Phase M14.2, TASK-950): sorted by `start_tick`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub touches: Vec<TouchEvent>,
    /// Total planner cost (for tests and the debug overlay).
    pub cost: f32,
}

impl HandPlan {
    /// The plan for arrangement `arrangement_id` on `instrument` with nothing planned yet.
    pub fn new(arrangement_id: u64, instrument: InstrumentId) -> Self {
        Self {
            arrangement_id,
            instrument,
            events: Vec::new(),
            frets: Vec::new(),
            strokes: Vec::new(),
            pads: Vec::new(),
            off_pads: Vec::new(),
            kit: None,
            anchors: Vec::new(),
            unreachable: Vec::new(),
            octaves: Vec::new(),
            touches: Vec::new(),
            cost: 0.0,
        }
    }
}

/// ⛔ **A touch** (Phase M14.2, TASK-950): a hand's finger — or what it holds — on one part of
/// the instrument on stage, the counterpart of [`FingerEvent`] at a keyboard. The families the
/// keyboard and the fretted planners do not play plan touches: a bar struck by a mallet, a
/// string plucked or stopped, a key or a valve pressed, a head struck.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TouchEvent {
    pub note_id: u32,
    pub start_tick: u32,
    pub len_ticks: u32,
    pub pitch: u8,
    pub vel: u8,
    pub hand: Hand,
    /// What touches: 1 thumb … 5 little finger; what a hand holds, which (a mallet: 1 the
    /// hand's inner, 2 its outer).
    pub finger: u8,
    /// The part's node in the model (`bar_060`, `valve_2`, `string_1` …).
    pub part: String,
    /// How: "strike" | "press" | "stop" | "bow" | "slide" …
    pub action: String,
    /// Where on the part, 0 to 1: a string's stopping place from its nut toward its bridge, a
    /// trombone's slide position from first toward seventh; 0 where a part has one place.
    #[serde(default)]
    pub at: f32,
}

/// ⛔ A short keyboard's octave shift (TASK-951): from `tick` on, the notes sound `octaves`
/// octaves from the keys the hands press — the octave buttons a synth player uses to reach a
/// line its 61 keys do not hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OctaveShift {
    pub tick: u32,
    pub octaves: i8,
}

/// The keyboards the keyboard planner plays: MIDI Master's four real pianos, then the other
/// keyboards of the stage's families (Wavelyne's Phase M14.2), each with keys of its own
/// ([`InstrumentSpec::manuals`]) where the 88 put them.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PianoModel {
    #[default]
    Grand,
    Acoustic,
    Upright,
    HonkyTonk,
    /// ⛔ The synth (TASK-951, the owner's 2026-11-18): a classic analog keyboard of our own,
    /// 61 keys, C2 to C7. Every synth sound stands on it.
    Synth,
    /// ⛔ The keys family (TASK-952), each its own model and keys.
    ElectricPiano,
    Wurlitzer,
    /// The tonewheel organ; the Rock Organ stands on it too.
    Organ,
    ChurchOrgan,
    Harmonium,
    Harpsichord,
    Clavinet,
    /// Its keys written an octave under the notes it sounds, as a celesta's are.
    Celesta,
    ToyPiano,
}

/// Every instrument the stage can show. `v1.0.0` = the pianos, the guitars and
/// the bass guitars; later families add variants.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum InstrumentId {
    Piano(PianoModel),
    /// "Guitar" — acoustic steel-string dreadnought, flat pick or fingers.
    Guitar,
    /// "Nylon Guitar" — classical, fingerstyle p-i-m-a.
    NylonGuitar,
    /// "Electric Guitar" — solid body, pick.
    ElectricGuitar,
    /// "Muted Guitar" — the electric model, palm-muted picking.
    MutedGuitar,
    /// "Pluck Bass" — 4-string electric bass (or the 5-string), fingerstyle.
    PluckBass,
    /// "Slap Bass" — thumb slap + index/middle pop.
    SlapBass,
    /// "Upright Bass" — the fretless double bass, plucked (pizzicato).
    UprightBass,
    /// "Overdriven Guitar" — the rock guitar through Handscore's amp, crunch (owner
    /// instruction 126).
    OverdrivenGuitar,
    /// "Distortion Guitar" — the rock guitar through Handscore's amp, high gain.
    DistortionGuitar,
    /// ⛔ The mallets (Phase M14.2, TASK-956): bars struck by mallets, two in each hand.
    Mallets(MalletModel),
    /// ⛔ The brass (Phase M14.2, TASK-959): valves pressed, or a slide moved.
    Brass(BrassModel),
    /// ⛔ The woodwinds (Phase M14.2, TASK-958): keys and holes closed by the fingers.
    Winds(WindModel),
    /// ⛔ The free reeds (Phase M14.2, TASK-953): keys and buttons, bellows, a harmonica's holes.
    Reeds(ReedModel),
    /// ⛔ The hand percussion (Phase M14.2, TASK-960): drums struck by the hands, and the
    /// percussion table's small instruments struck with sticks.
    HandDrum(HandDrumModel),
    /// ⛔ The other strings (Phase M14.2, TASK-954, TASK-955, TASK-957): stopped and plucked,
    /// stopped and bowed, or plucked open.
    Strung(StrungModel),
}

/// ⛔ The other strings, each its own model.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum StrungModel {
    Ukulele,
    Mandolin,
    Banjo,
    Dulcimer,
    Sitar,
    Koto,
    Harp,
    Violin,
    Viola,
    Cello,
    DoubleBass,
    Erhu,
}

/// ⛔ The hand percussion (TASK-960), each its own model.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HandDrumModel {
    /// A conga and a tumba on their stands.
    Congas,
    Bongos,
    Djembe,
    /// The bayan (the left hand's) and the dayan (the right's).
    Tabla,
    Cajon,
    Darbuka,
    FrameDrum,
    Handpan,
    /// ⛔ One instrument of the percussion table.
    Table(SmallPercussion),
}

/// ⛔ The percussion table's instruments (TASK-960), in their places on it from the left.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SmallPercussion {
    Woodblock,
    Claves,
    Triangle,
    Tambourine,
    Cowbell,
    Agogo,
    Guiro,
    Shaker,
    Castanets,
    Vibraslap,
    SleighBells,
    FingerCymbals,
    BellTree,
    TempleBlocks,
    Timbales,
}

/// ⛔ The free reeds (TASK-953), each its own model.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ReedModel {
    /// The piano accordion: a keyboard for the right hand, bass buttons for the left.
    Accordion,
    /// Buttons on both sides.
    Bandoneon,
    /// A keyboard blown through a mouthpiece.
    Melodica,
    /// The diatonic harmonica in C.
    Harmonica,
}

/// ⛔ The woodwinds (TASK-958), each its own model and chart.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum WindModel {
    /// The alto saxophone, in E♭.
    Saxophone,
    Flute,
    /// Written an octave under what it sounds.
    Piccolo,
    /// In B♭.
    Clarinet,
    Oboe,
    /// In F.
    EnglishHorn,
    Bassoon,
    /// The soprano recorder, written an octave under what it sounds.
    Recorder,
    /// Twenty pipes in G, carried past the mouth.
    PanFlute,
    /// The ten-hole alto in C.
    Ocarina,
    /// The 1.8 in D: four holes and the thumb's.
    Shakuhachi,
    /// The tin whistle in D: six holes.
    Whistle,
}

/// ⛔ The brass instruments (TASK-959), each its own model.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum BrassModel {
    /// B♭, three piston valves under the right hand.
    Trumpet,
    /// Tenor, its slide in seven positions.
    Trombone,
    /// In F, three rotary valves under the left hand.
    FrenchHorn,
    /// B♭, its valves under the right hand.
    Tuba,
}

/// ⛔ The mallet instruments (TASK-956), each its own bars and model.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum MalletModel {
    Marimba,
    /// Its bars written an octave under what it sounds.
    Xylophone,
    Vibraphone,
    /// Its bars written two octaves under what it sounds.
    Glockenspiel,
    /// ⛔ The rest of the tuned percussion (TASK-956): the chimes, a hammer in each hand.
    TubularBells,
    /// Four drums, a stick in each hand.
    Timpani,
    /// The tenor pan, a stick in each hand.
    Steelpan,
    /// One gong, one beater.
    Gong,
    /// Seventeen tines under the thumbs.
    Kalimba,
}

impl Default for InstrumentId {
    fn default() -> Self {
        Self::Piano(PianoModel::default())
    }
}

/// Which parts an instrument on stage plays (one instrument at a time until the
/// band in `v2.0.0`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PartAssignment {
    pub instrument: InstrumentId,
    pub plays: Vec<PartKind>,
    pub backing: bool,
    /// A bass guitar's strings (owner instruction 124): 4, or 5 with the low B. Missing is
    /// 4, and every other instrument keeps its own.
    #[serde(default = "four_strings")]
    pub strings: u8,
}

/// The bass's strings unless the producer chose the 5-string.
pub const fn four_strings() -> u8 {
    4
}

/// The fret wire a neck is built with (FR-068). Visual only.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FretWire {
    /// "vintage" | "narrowTall" | "mediumJumbo" | "jumbo".
    pub profile: String,
    pub crown_width_mm: f32,
    pub crown_height_mm: f32,
    /// "nickelSilver" (default) | "stainlessSteel".
    pub material: String,
}

/// Fretted instruments (guitars `v0.13.0`, basses `v0.14.0`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FrettedSpec {
    /// Low → high: guitar E2 A2 D3 G3 B3 E4 = `[40, 45, 50, 55, 59, 64]`.
    pub tuning: Vec<u8>,
    pub frets: u8,
    pub scale_length_mm: f32,
    pub nut_width_mm: f32,
    pub techniques: Vec<String>,
    pub default_technique: String,
    /// `None` on a fretless neck (the upright bass): `frets` are then the places a finger
    /// stops the string, at the same 12-TET positions.
    pub fret_wire: Option<FretWire>,
}

/// Everything that differs between instruments lives here, so a new keyboard
/// (the Keys family) is data plus a Blender model, never a rewrite.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct InstrumentSpec {
    /// "grand", "acoustic", "upright", "honkytonk", … — the asset id.
    pub id: String,
    /// MIDI Master's name, e.g. "Grand Piano".
    pub display_name: String,
    /// "pianos" | "guitars" | "basses" | later families.
    pub family: String,
    /// The `freally_library` `Instrument` variant's name.
    pub library_instrument: String,
    /// Per manual: (lowest pitch, highest pitch); pianos: `[(21, 108)]`.
    pub manuals: Vec<(u8, u8)>,
    /// Organs only: the pedalboard's range; the Bass part goes to the feet.
    pub pedalboard: Option<(u8, u8)>,
    /// "piano" | "waterfall" | "reversed" (harpsichord) …
    pub key_style: String,
    /// 23.5 for pianos.
    pub white_key_pitch_mm: f32,
    /// `false` for organs and the harpsichord.
    pub velocity_sensitive: bool,
    /// "damperPedal" | "held" (organs) | "none".
    pub sustain: String,
    /// `public/models/<model>.glb`.
    pub model: String,
    /// Guitars and basses; `None` for keyboards.
    pub fretted: Option<FrettedSpec>,
    /// The camera's shots, in the order V steps through them (PRD FR-030): Front, Top and
    /// Side for every instrument (owner instruction 20); a family adds its own after them.
    pub shots: Vec<View>,
}

/// The stage's camera.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum View {
    #[default]
    Front,
    Top,
    Side,
    /// The hand shots (owner instructions 135, 137 — TASK-380): a close camera that follows one
    /// hand — the pianos' left and right.
    LeftHand,
    RightHand,
    /// The guitars' and the basses' fretting hand (the left) and picking hand (the right).
    FrettingHand,
    PickingHand,
    /// The drum kit's and the pad controller's two hands, and the kit's feet on the pedals.
    Hands,
    Feet,
}

// ⛔ **Handscore's `Edition` (Free / Trial / Paid) and `LicenceFile` (a licence key and its
// activation) stayed out of the import** (Phase M1, TASK-315): its plugin sold through Polar,
// and every Freally product is free — no trial, no licence key, no payment code (charter rule 1,
// reaffirmed by the merge, 164 (3, 8)). Nothing here read either.

/// The updater's answer to `--check-updates`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UpdateNotice {
    pub current: String,
    pub latest: String,
    pub date: String,
    /// Summary prose from `CHANGELOG.md`, plain text, ≤ 4,000 chars.
    pub notes: String,
    /// Semver comparison done in Rust, never in the page.
    pub newer: bool,
}

/// A style the producer searched, by id.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StyleRef {
    pub id: String,
    pub base: Option<String>,
}

/// One chord of the harmonic plan a record was written against — MIDI Master's
/// `ChordEvent`, kept with the record so its voicing, re-rolls and the bar
/// switch work after a project reopens (the engine's type cannot be read back).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChordMark {
    /// The model's own numeral, e.g. `ii7`.
    pub roman: String,
    /// The root's pitch class, 0 = C.
    pub root: u8,
    /// Pitch classes, the root first, in the order they were stacked.
    pub tones: Vec<u8>,
    pub start_tick: u32,
    pub len_ticks: u32,
}

// ▶ Handscore's `From<&engine::generators::chords::ChordEvent>` for this type
// stayed out with the generator it served (Phase M1, TASK-315): a record's chords
// are read back as they were saved, never made here.

/// What a record was made from: with the parts' take seeds, everything
/// Generate needs to make it again, note for note (owner instruction 70).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Recipe {
    pub style: StyleRef,
    pub overrides: Overrides,
    #[serde(with = "seed_as_string")]
    #[ts(type = "string")]
    pub song_seed: u64,
    /// The host's tempo it followed; `None` is the style's own (the standalone,
    /// or the Tempo chip on *Auto*).
    pub host_tempo: Option<f32>,
    /// The host's metre; `None` is 4/4.
    pub host_meter: Option<(u8, u8)>,
    /// The parts Generate kept by their lock from other records (PRD § 4
    /// `generate`), and where each was made: so the history makes them again
    /// exactly, never as this record's own takes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(skip)]
    pub kept: BTreeMap<PartKind, KeptFrom>,
    /// The drums Generate kept by their lock (TASK-381), where a generated record's drums
    /// generator made them: so the history makes them again. Drums played in or added to a
    /// song are not a recipe's, and are not brought back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(skip)]
    pub kept_drums: Option<Box<KeptFrom>>,
}

/// Where a part kept by its lock was made: its record's recipe (nothing kept
/// in it), that record's re-rolled takes and the bars it was shown at.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptFrom {
    pub recipe: Recipe,
    #[serde(default, with = "seeds_as_strings")]
    pub takes: BTreeMap<PartKind, u64>,
    pub bars: u16,
    /// That record's drums' take where it was not its song seed (re-rolled drums, TASK-381).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "opt_seed_as_string"
    )]
    pub drum_take: Option<u64>,
}

/// A generated record as the generator wrote it, before voicing: the source
/// a Playable or Raw arrangement is made from, and what a re-roll keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Generation {
    pub recipe: Recipe,
    /// The parts as generated, folded onto the keyboard and not yet voiced.
    pub arrangement: Arrangement,
    /// The harmonic plan its parts were written against.
    pub chords: Vec<ChordMark>,
    /// The bars the engine wrote: the arrangement's own, or half of them after
    /// the switch doubled it (a re-roll is written at this length and doubled).
    pub generated_bars: u16,
    /// The parts the producer has edited (owner instruction 63), as edited:
    /// shown in place of their voiced take until a re-roll writes it again.
    #[serde(default)]
    pub edited: BTreeMap<PartKind, Vec<PlayedNote>>,
}

/// The producer's pins over the style's own choices.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Overrides {
    pub key_root: Option<u8>,
    pub scale: Option<Scale>,
    pub bpm: Option<f32>,
    pub bars: Option<u16>,
    pub mood: Option<String>,
    pub complexity: Option<Complexity>,
    /// The Tempo chip on *Auto*: the style's own tempo even inside a host.
    /// Off (the default) follows the host's tempo when there is one.
    #[serde(default)]
    pub style_tempo: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PersistedArrangement {
    /// Generated / ImportedAudio / ImportedMidi.
    Full { arrangement: Arrangement },
    /// ⛔ Classics are rebuilt from the binary, never stored as notes — only
    /// the words, when the producer has changed the classic's own.
    Classic {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        lyrics: Option<Vec<Lyrics>>,
        /// Each part's mute, solo, gain and pan as the producer left them.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(skip)]
        mix: Vec<PartMix>,
        /// The Song view's drum strip as the producer left it: its knobs — with the hits only
        /// of drums the producer played in (PRD FR-142) or added to it (TASK-381), ⛔ never
        /// the classic's own.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(skip)]
        drums: Option<Drums>,
    },
}

/// A part's mix without its notes: how a classic keeps its producer's mute,
/// solo, gain, pan, sound and compressor in the project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartMix {
    pub kind: PartKind,
    pub muted: bool,
    pub solo: bool,
    pub level: f32,
    pub pan: f32,
    #[serde(default)]
    pub sound: StripSound,
    #[serde(default)]
    pub compressor: StripCompressor,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envelopes: Option<crate::envelope::PartEnvelopes>,
}

/// `part`'s mix, untouched or not.
impl From<&Part> for PartMix {
    fn from(part: &Part) -> Self {
        Self {
            kind: part.kind,
            muted: part.muted,
            solo: part.solo,
            level: part.level,
            pan: part.pan,
            sound: part.sound,
            compressor: part.compressor,
            envelopes: part.envelopes.clone(),
        }
    }
}

impl PartMix {
    /// `part`'s mix, or `None` when it is as a part starts.
    pub fn of(part: &Part) -> Option<Self> {
        (part.muted
            || part.solo
            || part.level != 0.0
            || part.pan != 0.0
            || part.sound != StripSound::default()
            || part.compressor != StripCompressor::default()
            || part.envelopes.is_some())
        .then(|| Self::from(part))
    }

    /// Put it back on `part`, the knobs held to their bounds (a project file is
    /// not to be trusted).
    pub fn apply(&self, part: &mut Part) {
        part.muted = self.muted;
        part.solo = self.solo;
        part.level = if self.level.is_finite() {
            self.level.clamp(LEVEL_MIN, LEVEL_MAX)
        } else {
            0.0
        };
        part.pan = if self.pan.is_finite() {
            self.pan.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        part.sound = self.sound.clamped();
        part.compressor = self.compressor.clamped();
        // Envelopes out of bounds are none: every one bypassed.
        part.envelopes = self.envelopes.clone().filter(|e| e.is_sound());
    }
}

/// Persisted inside the host project (`#[persist = "session"]`), versioned.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    /// 1 at `v0.1.0`; migrations in `plugin/src/session.rs`.
    pub version: u32,
    pub style: Option<StyleRef>,
    pub overrides: Overrides,
    pub arrangement: Option<PersistedArrangement>,
    pub instrument: InstrumentId,
    pub plays: Vec<PartKind>,
    pub backing: bool,
    /// The bass guitar's strings, 4 or 5 (owner instruction 124): missing is 4.
    #[serde(default = "four_strings")]
    pub bass_strings: u8,
    pub view: View,
    pub auto_preview: bool,
    /// The generated record behind a generated arrangement, before voicing:
    /// what its voicing, re-rolls and the bar switch are made from.
    #[serde(default)]
    pub generation: Option<Generation>,
    /// Who made the song and what it is made of, for its PDF (owner
    /// instruction 59): typed by the producer, kept with the project.
    #[serde(default)]
    pub credits: Credits,
    /// The mixer's master fader, in dB ([`LEVEL_MIN`]..=[`LEVEL_MAX`]; PRD
    /// FR-108): missing is 0 dB, untouched.
    #[serde(default)]
    pub master: f32,
    /// The master's Granular knob, 0 to 1 (PRD FR-089): missing is 0, not there.
    #[serde(default)]
    pub master_granular: f32,
    /// ⛔ Each part played by one of the producer's own instruments (PRD FR-087), with
    /// that plugin's state: kept with the strip, not the song, so a new song keeps them.
    /// A part not here plays Handscore's own instrument; none saved is none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hosted: BTreeMap<PartKind, InstrumentSlot>,
    /// The Song view's song (PRD FR-111), kept in full: none until one is made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub song: Option<crate::song::SongDoc>,
    /// The pad controller on stage (PRD FR-136): the hands play the Drums part on its pads,
    /// the parts heard on `instrument`'s voice. Missing is the instrument on stage.
    #[serde(default)]
    pub pads: bool,
    /// The drums played in (PRD FR-142), the newest 32, and which is the Drums part.
    #[serde(default)]
    pub drum_takes: crate::drum_takes::DrumTakes,
    /// What plays the drums (PRD FR-153): the drum machine (missing) or the kit.
    #[serde(default)]
    pub drums_by: crate::drums::kit::DrumsBy,
    /// The drum machine's pads as the producer shaped them, its kit and its character (PRD
    /// FR-144, FR-146): missing is every pad its kit's own.
    #[serde(default)]
    pub drum_machine: crate::drums::kit::DrumMachine,
    /// The drum kit's microphones, character and hands (PRD FR-149, FR-151).
    #[serde(default)]
    pub drum_kit: crate::drums::kit::KitSettings,
    /// How an imported drum part's rows are read (PRD FR-152): General MIDI unless changed.
    #[serde(default)]
    pub drum_map: crate::drummap::DrumMap,
    /// An audio import's own recording and its blend with the parts (owner instructions 54,
    /// 138; TASK-316), while that import is the loop on stage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub import_mix: Option<ImportMix>,
}

/// An audio import's own recording, kept beside its loop (owner instructions 54, 138;
/// TASK-316): Handscore's copy of the file in its data folder, named by its content (the
/// SHA-256 of its bytes, and its extension), where the loop's beat one is in it, the tempo it
/// was read at, and the Audio ↔ MIDI blend — 0 the recording alone, 1 the parts alone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportMix {
    pub hash: String,
    pub ext: String,
    pub offset_seconds: f32,
    pub bpm: f32,
    pub blend: f32,
}

impl ImportMix {
    /// A fresh import's blend: the recording and the parts at equal power (owner instruction
    /// 54: *"hear the audio playing in the background while the midi plays"*).
    pub const EVEN: f32 = 0.5;

    /// ⛔ Whether it names a kept copy and nothing else (`<sha256>.<ext>`, as a pad's sample
    /// does: never a path), and its numbers are in range.
    pub fn is_sound(&self) -> bool {
        crate::drums::kit::is_kept_file(&self.hash, &self.ext)
            && self.offset_seconds.is_finite()
            && (0.0..=crate::import::MAX_OFFSET_SECONDS).contains(&self.offset_seconds)
            && self.bpm.is_finite()
            && (BPM_MIN..=BPM_MAX).contains(&self.bpm)
            && self.blend.is_finite()
            && (0.0..=1.0).contains(&self.blend)
    }
}

/// A plugin format the producer's instruments come in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PluginFormat {
    Clap,
    Vst3,
}

/// ⛔ The longest id, name, vendor or version a plugin reference may carry.
pub const PLUGIN_TEXT_MAX: usize = 256;

/// ⛔ The longest plugin state a project keeps, as base64: 64 MiB of bytes.
pub const PLUGIN_STATE_MAX: usize = (64 * 1024 * 1024_usize).div_ceil(3) * 4;

/// One of the producer's own instruments, by what finds it on any machine — ⛔ never a
/// path, which is a fact about one computer.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PluginRef {
    pub format: PluginFormat,
    /// The plugin's own id: a CLAP's reverse-domain id, a VST3 class id in hex.
    pub uid: String,
    pub name: String,
    pub vendor: String,
    pub version: String,
}

impl PluginRef {
    /// Whether every text is within [`PLUGIN_TEXT_MAX`] and the id is not empty.
    pub fn is_sound(&self) -> bool {
        !self.uid.is_empty()
            && [&self.uid, &self.name, &self.vendor, &self.version]
                .iter()
                .all(|text| text.len() <= PLUGIN_TEXT_MAX)
    }
}

/// A part's instrument when it is one of the producer's own: which, and its state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct InstrumentSlot {
    pub plugin: PluginRef,
    /// The plugin's own state, base64 (empty: as it loads). ⚠ Never sent to the page.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub state: String,
}

impl InstrumentSlot {
    /// Whether it keeps the app's bounds: a sound reference and a state within
    /// [`PLUGIN_STATE_MAX`], all base64.
    pub fn is_sound(&self) -> bool {
        self.plugin.is_sound()
            && self.state.len() <= PLUGIN_STATE_MAX
            && self
                .state
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=')
    }
}

impl Session {
    /// ⛔ Whether everything in it keeps the app's bounds
    /// ([`Arrangement::is_sound`]): the song on stage, the record behind it and
    /// its edits, a classic's words and the chips' pins.
    pub fn is_sound(&self) -> bool {
        let o = &self.overrides;
        let pins = o.key_root.is_none_or(|k| k < 12)
            && o.bpm
                .is_none_or(|b| b.is_finite() && (BPM_MIN..=BPM_MAX).contains(&b))
            && o.bars.is_none_or(|b| b == 4 || b == 8);
        let shown = match &self.arrangement {
            Some(PersistedArrangement::Full { arrangement }) => arrangement.is_sound(),
            Some(PersistedArrangement::Classic { lyrics, drums, .. }) => {
                lyrics.iter().flatten().all(Lyrics::is_sound)
                    && drums.as_ref().is_none_or(|d| {
                        (d.notes.is_empty() || d.played || d.style.is_some())
                            && d.is_sound(u32::MAX)
                    })
            }
            None => true,
        };
        let record = self.generation.as_ref().is_none_or(|g| {
            g.arrangement.is_sound()
                && (1..=g.arrangement.bars).contains(&g.generated_bars)
                && g.edited
                    .values()
                    .all(|notes| notes_are_sound(notes, g.arrangement.loop_ticks))
        });
        let master = self.master.is_finite()
            && (LEVEL_MIN..=LEVEL_MAX).contains(&self.master)
            && self.master_granular.is_finite()
            && (0.0..=1.0).contains(&self.master_granular);
        let hosted = self.hosted.values().all(InstrumentSlot::is_sound);
        let song = self
            .song
            .as_ref()
            .is_none_or(crate::song::SongDoc::is_sound);
        let mix = self.import_mix.as_ref().is_none_or(ImportMix::is_sound);
        pins && shown && record && master && hosted && song && mix && self.drum_takes.is_sound()
    }
}

/// The song's credits on its PDF's cover (owner instruction 59), like a split
/// sheet and a sample-clearance list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Credits {
    pub writers: Vec<String>,
    pub vocalists: Vec<String>,
    pub producers: Vec<String>,
    /// Each sample used: what it is, the company it was bought from, its licence.
    pub samples: Vec<SampleCredit>,
    /// The record label.
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SampleCredit {
    pub name: String,
    pub company: String,
    pub licence: String,
}

/// The most a credit's line holds, and the most lines a list holds.
pub const CREDIT_CHARS: usize = 120;
pub const CREDIT_LINES: usize = 32;

impl Credits {
    /// Whether every line is within the bounds.
    pub fn bounded(&self) -> bool {
        let line = |s: &String| s.chars().count() <= CREDIT_CHARS;
        let list = |v: &Vec<String>| v.len() <= CREDIT_LINES && v.iter().all(line);
        list(&self.writers)
            && list(&self.vocalists)
            && list(&self.producers)
            && self.samples.len() <= CREDIT_LINES
            && self
                .samples
                .iter()
                .all(|s| line(&s.name) && line(&s.company) && line(&s.licence))
            && line(&self.label)
    }
}

/// The `Session` version this build writes (2 since `v0.4.0`: the record; 3
/// since `v0.8.0`: the song; 4 since `v0.13.0`: the guitars — an instrument that plays
/// one part, which a `v0.12.0` build would put on stage as a keyboard; 5 since `v0.14.0`:
/// the basses, the 5-string and the rock guitars, which a `v0.13.0` build cannot stand).
pub const SESSION_VERSION: u32 = 5;

impl Session {
    /// The instrument on stage and what it plays (PRD FR-063).
    pub fn assignment(&self) -> PartAssignment {
        PartAssignment {
            instrument: self.instrument,
            plays: self.plays.clone(),
            backing: self.backing,
            strings: self.bass_strings,
        }
    }

    /// `assignment` on stage.
    pub fn set_assignment(&mut self, assignment: PartAssignment) {
        self.instrument = assignment.instrument;
        self.plays = assignment.plays;
        self.backing = assignment.backing;
        self.bass_strings = assignment.strings;
    }
}

impl Default for Session {
    fn default() -> Self {
        Self {
            version: SESSION_VERSION,
            style: None,
            overrides: Overrides::default(),
            arrangement: None,
            instrument: InstrumentId::default(),
            plays: vec![
                PartKind::Chords,
                PartKind::Melody,
                PartKind::Counter,
                PartKind::Bass,
            ],
            backing: false,
            bass_strings: four_strings(),
            view: View::default(),
            auto_preview: true,
            generation: None,
            credits: Credits::default(),
            master: 0.0,
            master_granular: 0.0,
            hosted: BTreeMap::new(),
            song: None,
            pads: false,
            drum_takes: crate::drum_takes::DrumTakes::default(),
            drums_by: crate::drums::kit::DrumsBy::default(),
            drum_machine: crate::drums::kit::DrumMachine::default(),
            drum_kit: crate::drums::kit::KitSettings::default(),
            drum_map: crate::drummap::DrumMap::default(),
            import_mix: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TASK-316: an audio import's mix from a project file names a kept copy and nothing else
    /// — never a path — and its numbers are in range, or the session is not this version's.
    #[test]
    fn an_import_mix_names_only_a_kept_copy() {
        let mix = ImportMix {
            hash: "ab".repeat(32),
            ext: "wav".into(),
            offset_seconds: 0.25,
            bpm: 100.0,
            blend: ImportMix::EVEN,
        };
        let mut session = Session {
            import_mix: Some(mix.clone()),
            ..Session::default()
        };
        assert!(session.is_sound());
        for wrong in [
            ImportMix {
                hash: "../../secret".into(),
                ..mix.clone()
            },
            ImportMix {
                ext: "wav/..".into(),
                ..mix.clone()
            },
            ImportMix {
                blend: 1.5,
                ..mix.clone()
            },
            ImportMix {
                offset_seconds: f32::NAN,
                ..mix.clone()
            },
            ImportMix {
                bpm: 0.0,
                ..mix.clone()
            },
        ] {
            session.import_mix = Some(wrong.clone());
            assert!(!session.is_sound(), "{wrong:?}");
        }
    }

    /// PRD FR-108: a strip's knobs from a project file are held to their ranges, a value
    /// that is not a number made untouched; a missing field is untouched, never zero.
    #[test]
    fn a_strips_knobs_are_bounded_and_missing_means_untouched() {
        let wild = StripCompressor {
            on: true,
            threshold_db: f32::NAN,
            ratio: 99.0,
            attack_ms: 0.0,
            release_ms: f32::INFINITY,
            knee_db: -3.0,
            makeup_db: 30.0,
            mix: 2.0,
        };
        assert!(!wild.is_sound());
        let held = wild.clamped();
        assert!(held.is_sound() && held.on);
        assert_eq!(held.threshold_db, StripCompressor::default().threshold_db);
        assert_eq!((held.ratio, held.attack_ms, held.mix), (20.0, 0.05, 1.0));
        assert_eq!(held.release_ms, StripCompressor::default().release_ms);
        let sound = StripSound {
            low: 40.0,
            mid: f32::NAN,
            room: Some(-1.0),
            echo: Some(f32::NAN),
            ..StripSound::default()
        };
        assert!(!sound.is_sound());
        let held = sound.clamped();
        assert!(held.is_sound());
        assert_eq!(
            (held.low, held.mid, held.room, held.echo),
            (BAND_DB, 0.0, Some(0.0), None)
        );
        let compressor: StripCompressor = serde_json::from_str(r#"{"on":true}"#).unwrap();
        assert_eq!(
            compressor,
            StripCompressor {
                on: true,
                ..StripCompressor::default()
            }
        );
        let mix: PartMix = serde_json::from_str(
            r#"{"kind":"melody","muted":false,"solo":false,"level":-3.0,"pan":0.0}"#,
        )
        .unwrap();
        assert_eq!(
            (mix.sound, mix.compressor),
            (StripSound::default(), StripCompressor::default())
        );
    }

    /// ⛔ A seed past 2^53 survives the page: it travels as a string.
    #[test]
    fn a_seed_is_a_string_on_the_wire_and_round_trips() {
        let origin = Origin::Generated {
            style_id: "trap".into(),
            base: None,
            song_seed: u64::MAX - 1,
        };
        let json = serde_json::to_value(&origin).unwrap();
        assert_eq!(json["type"], "generated");
        assert_eq!(json["songSeed"], "18446744073709551614");
        assert_eq!(serde_json::from_value::<Origin>(json).unwrap(), origin);
    }

    #[test]
    fn the_default_session_is_this_version_on_the_grand_playing_every_part() {
        let session = Session::default();
        assert_eq!(session.version, SESSION_VERSION);
        assert_eq!(session.instrument, InstrumentId::Piano(PianoModel::Grand));
        assert_eq!(session.plays.len(), 4);
        let json = serde_json::to_string(&session).unwrap();
        assert_eq!(serde_json::from_str::<Session>(&json).unwrap(), session);
        assert!(json.contains(r#""instrument":{"piano":"grand"}"#), "{json}");
    }

    /// A classic persists by id only — no notes can ride the project file.
    #[test]
    fn a_classic_persists_as_its_id_only() {
        let json = serde_json::to_string(&PersistedArrangement::Classic {
            id: "three-blind-mice".into(),
            lyrics: None,
            mix: Vec::new(),
            drums: None,
        })
        .unwrap();
        assert_eq!(json, r#"{"type":"classic","id":"three-blind-mice"}"#);
        // The producer's own words for it, and nothing else.
        let json = serde_json::to_string(&PersistedArrangement::Classic {
            id: "three-blind-mice".into(),
            lyrics: Some(vec![Lyrics {
                part: PartKind::Melody,
                text: "See how they run".into(),
            }]),
            mix: Vec::new(),
            drums: None,
        })
        .unwrap();
        assert!(!json.contains("notes"), "{json}");
    }
}
