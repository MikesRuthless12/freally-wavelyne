//! What clips point at — ⛔ **the decision `prd.md` § 2.4b says cannot be retrofitted.**
//!
//! An [`AudioSource`] was always shared: two clips of one take point at one set
//! of samples. MIDI was not — a clip held its notes inline, so duplicating a
//! MIDI clip **copied** them and the two could never be linked again. A producer
//! who builds a four-bar drum part and places it thirty-two times would be
//! editing thirty-two copies.
//!
//! ⛔ [`MidiSource`] is to notes what [`AudioSource`] is to samples, **and that
//! is what a "pattern" is** — in FL Studio's sense and in Bitwig's. Edit the
//! source once and every placement of it changes. *Make unique* is then an
//! explicit action that forks the source, which is the same shape `Kata` uses
//! for automation, where the roadmap says out loud that *"stamps are
//! references, not copies"*.
//!
//! ⚠ **The two mistakes cost very different amounts.** Shipping references and
//! never using them costs one indirection. Shipping inline notes and wanting
//! patterns later costs the file format, plus a rewrite of every operation that
//! ever touched a note, in projects other people have already saved.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::id::{AudioSourceId, AuthorId, MidiSourceId, NoteId};

/// One note inside a [`MidiSource`].
///
/// ⚠ **`id` is an addition to the field list in `prd.md` § 3, and it is required
/// rather than convenient.** The conflict model resolves last-writer-wins **per
/// note**; a note with no identity cannot be a target, so two peers nudging
/// different notes in the same bar would resolve against each other. It is also
/// what lets an undo put a deleted note back as *the same note* rather than as a
/// new one that merely looks the same.
///
/// ⚠ `author` is carried on the note itself, not derived from the operation that
/// created it. The ledger reads who wrote what after the log has been compacted,
/// and a compaction that dropped authorship would quietly rewrite the Split
/// Sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Note {
    /// This note's identity. See the note on the struct.
    pub id: NoteId,
    /// Where it starts, in ticks from the start of its **source**.
    ///
    /// ⛔ Ticks, never seconds — "make the invariant structural". A note stored
    /// in seconds drifts the moment the tempo map changes, and then needs a test
    /// to catch what the type could have prevented.
    #[ts(type = "number")]
    pub start_tick: u64,
    /// How long it lasts, in ticks. ⚠ Zero-length notes are refused on apply.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// MIDI pitch, 0–127.
    pub pitch: u8,
    /// How hard it was struck, 1–127. ⚠ Zero would be a note-off.
    pub velocity: u8,
    /// How hard it was released, 0–127. Most keyboards send 64.
    pub release_velocity: u8,
    /// MIDI channel, 0–15.
    pub channel: u8,
    /// ⛔⛔ **HOW OFTEN THIS NOTE ACTUALLY PLAYS**, 0–100 — B5-2.
    ///
    /// ▶ Owner, 2026-09-16: per-note chance, which Ableton has had since 11 and
    /// FL does not have at all. ⚠ 100 is *always*, which is what every note
    /// written before this field existed was.
    ///
    /// ⛔⛔ **`serde(default = "always")`, NOT a bare `serde(default)`.** ▶ A
    /// bare default on a `u8` is **zero**, and zero here means *never plays*.
    /// Every note in every `.wavelyne` saved before today would have opened
    /// silent — a project that loads, draws correctly and makes no sound, which
    /// is the worst shape a format migration can take because nothing reports
    /// it. ⚠ `SCHEMA_VERSION` does not move for this: FR-010 forbids refusing a
    /// file for a field it could not have had, exactly as for `katas` and
    /// `branches`.
    #[serde(default = "always")]
    pub chance: u8,
    /// ⛔ **How far this note's velocity may wander**, 0–127 — B5-3.
    ///
    /// ⚠ **A half-width, applied symmetrically**: the played velocity is
    /// `velocity ± deviation`, clamped into 1..=127. ▶ Ableton calls it a
    /// *range* and stores the far end; a half-width is the same feature with
    /// one fewer invariant, because a far end below the near end is a state a
    /// file can hold and a producer cannot mean.
    ///
    /// ⚠ A bare `serde(default)` is right HERE — zero deviation is exactly what
    /// every note written before this field had.
    #[serde(default)]
    pub velocity_deviation: u8,
    /// ⛔ **Where this note sits, left to right**, −100 (hard left) to 100
    /// (hard right), 0 the middle — TASK-398C, the Pattern Rack's graph (owner,
    /// 2026-10-31: *"with the ability to see the velocity's, etc."*, over FL
    /// Studio's graph editor, whose lanes are a step's velocity, pan and pitch).
    ///
    /// ⚠ **A share of the track's own pan, not a second fader**: the note is
    /// placed inside the stereo field its track's strip already sets.
    ///
    /// ⛔⛔ **HEARD BY THE STOCK INSTRUMENTS THAT PLAY SAMPLES.** It rides on
    /// the note's own strike: `wavelyne_audio::midi::Message::NoteOn`'s
    /// `pan`, then `wavelyne_dsp::device::Place::pan` on its
    /// `NoteMessage::On` — and the Wavelyne Drum Machine, `Wavelyne Sampler`, `Wavelyne Multisampler` and
    /// `Wavelyne Drum Sampler` place that strike by it (`sampler::Strike::place`;
    /// `Wavelyne Drum Sampler` after its drive). A note effect that moves, stacks or echoes
    /// the note keeps its place. ⚠ **Not heard**
    /// by `Wavelyne Modelled Synth`, `Wavelyne Section Player` and `Wavelyne Instrument Rack` — the shared synth's `note_on`
    /// takes no pan — nor by a hosted plugin, which would need CLAP's or VST
    /// 3's note expressions (`wavelyne_host::Event` has none; the channel's
    /// CC 10 would move every other note). ⚠ A bare `serde(default)` is right
    /// here: the middle is what every note written before this field had, and
    /// `SCHEMA_VERSION` does not move (FR-010).
    #[serde(default)]
    pub pan: i8,
    /// ⛔ **How far off its pitch this note is tuned, in cents**, −100 to 100
    /// — TASK-398C, the graph's *Fine pitch* lane (FL Studio's graph has one).
    ///
    /// ⛔⛔ **Heard where [`Self::pan`] is, by the same road**: the note-on's
    /// `fine`, then `wavelyne_dsp::device::Place::fine` (cents ÷ 100), which
    /// tunes the strike's read rate. ⚠ Not by the synth engines, nor by a
    /// hosted plugin (the channel's pitch-bend would bend every other note).
    /// ⚠ `serde(default)`: in tune is what every older note was.
    #[serde(default)]
    pub fine: i8,
    /// ⛔⛔ **HOW IT IS PLAYED PAST ITS STRIKE** — TASK-437T, FL Studio's piano roll's *slide*
    /// and *portamento* notes and its per-note *Mod X* / *Mod Y*, by function. See
    /// [`NoteExpression`].
    ///
    /// ⚠ `serde(default)`, and **left out of the file while plain**, so a project written
    /// before it opens unchanged and one that never uses it saves as it always did
    /// (FR-010: `SCHEMA_VERSION` does not move).
    #[serde(default, skip_serializing_if = "NoteExpression::is_plain")]
    pub expression: NoteExpression,
    /// ⛔ **The group it is in**, or 0 for none — TASK-437T (FL Studio's *group notes*): the
    /// notes of one group are chosen, moved and deleted as one. ⚠ A number per pattern, so a
    /// peer's edit to one note is still one target; `serde(default)` and left out at 0.
    #[serde(default, skip_serializing_if = "is_ungrouped")]
    pub group: u32,
    /// Who wrote it.
    pub author: AuthorId,
}

/// ⛔⛔ **WHAT A NOTE DOES PAST ITS STRIKE** — TASK-437T (FL Studio's piano roll, by
/// function: its slide and portamento flags and its two per-note modulation values).
///
/// ⛔ **Played by the arrangement's scheduler** (`wavelyne_app::playback`), on the track's
/// own wheels, which every stock instrument and every hosted plugin already hears
/// (TASK-381): a **portamento** note is struck bent to where the note before it was and
/// glides home; a **slide** note strikes nothing and bends the note sounding under it to its
/// own pitch over its length; **Mod X** is the mod wheel and **Mod Y** channel pressure, set
/// on the note's strike — or, to an instrument that takes them per note
/// (`wavelyne_dsp::registry::note_axes`: Grain Layers both, Siren Mod Y), the note's own
/// timbre and pressure just after it, never both ways on one instrument. ⚠ A hosted plugin
/// hears them channel-wide: `wavelyne_host::Event` has no note expression yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct NoteExpression {
    /// ⛔ **A slide note**: it strikes nothing, and bends the note under it to its pitch.
    #[serde(default, skip_serializing_if = "is_false")]
    pub slide: bool,
    /// ⛔ **A portamento note**: it glides from the note before it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub portamento: bool,
    /// ⛔ **Mod X**, 0–127 — the mod wheel at its strike, or its own timbre where the instrument
    /// takes one. ⚠ 0, at rest, unset.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub mod_x: u8,
    /// ⛔ **Mod Y**, 0–127 — channel pressure at its strike, or its own pressure where the
    /// instrument takes one. ⚠ 0 unset.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub mod_y: u8,
}

impl NoteExpression {
    /// ⛔ Every note written before TASK-437T: struck plainly, no glide, no modulation.
    pub const PLAIN: Self = Self {
        slide: false,
        portamento: false,
        mod_x: 0,
        mod_y: 0,
    };

    /// Whether it does nothing past its strike — and so is left out of the file.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        *self == Self::PLAIN
    }
}

/// ⛔ **The furthest a note's Mod X or Mod Y reaches** — MIDI's seven bits (TASK-437T).
pub const MAX_NOTE_MOD: u8 = 127;

/// `serde`'s question for a flag left out of the file while off.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_false(value: &bool) -> bool {
    !*value
}

/// `serde`'s question for a value left out of the file while zero.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero(value: &u8) -> bool {
    *value == 0
}

/// `serde`'s question for a note in no group.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_ungrouped(group: &u32) -> bool {
    *group == 0
}

/// ⛔ **The furthest a note's pan reaches either side**, in percent — TASK-398C.
pub const MAX_NOTE_PAN: i8 = 100;

/// ⛔ **The furthest a note is fine-tuned either side**, in cents (a semitone)
/// — TASK-398C.
pub const MAX_FINE_CENTS: i8 = 100;

/// ⛔ **The chance a note written before [`Note::chance`] existed had**: all of
/// it. See that field for why this function exists rather than `serde(default)`.
const fn always() -> u8 {
    FULL_CHANCE
}

/// ⛔ **Certain.** ⚠ Chance is a PERCENTAGE, not a 0–127 MIDI byte — it is read
/// by a human off a lane, and "63" meaning "half" is a number nobody can aim.
pub const FULL_CHANCE: u8 = 100;

/// ⚠ **Two questions, two salts.** The values are arbitrary and only have to
/// differ.
///
/// ⛔ **Correct by construction, and NOT behaviourally observable** — said here
/// because a reader will look for the gate. ▶ The two answers are taken modulo
/// different numbers (100, and `2 * deviation + 1`), which already decorrelates
/// them whatever roll they came from: a build with one shared salt passes every
/// test in `a_note_may_be_uncertain.rs`, which is how that file's last
/// assertion came to be replaced. ⚠ They stay because they cost nothing and
/// because the moduli are not a property anybody promised to keep — a deviation
/// range that ever became a percentage too would make the two collide.
const CHANCE_SALT: u64 = 0x0B5C_4E1F_A93D_7710;
const VELOCITY_SALT: u64 = 0x51D3_87A6_2C4B_E009;

impl Note {
    /// ⛔⛔ **WHETHER THIS OCCURRENCE OF THIS NOTE PLAYS** — B5-2.
    ///
    /// # ⛔⛔ DETERMINISTIC, AND THAT IS A CORRECTNESS REQUIREMENT RATHER THAN A
    /// # PREFERENCE
    ///
    /// ⚠ The obvious implementation — roll a global RNG at the note-on — is
    /// broken three ways, and the first one is not a matter of taste:
    ///
    /// 1. ⛔⛔ **A note's ON and its OFF are scheduled in DIFFERENT PASSES.**
    ///    `playback` pushes each event only when its own subtick falls in the
    ///    window, so a note longer than one look-ahead is decided twice. A
    ///    coin tossed twice gives *note-on, no note-off* one time in four — a
    ///    **stuck note**, on the audio thread, that a producer clears by
    ///    restarting the program. ▶ Asking the same question of the same
    ///    `(note, subtick)` pair always gets the same answer, so the two passes
    ///    cannot disagree.
    /// 2. ⛔ **Two peers in a room must hear the same take.** Chance is part of
    ///    the music, not of the machine.
    /// 3. ⛔ **A bounce must be reproducible.** Exporting the same project
    ///    twice and getting two different files is a bug report nobody can act
    ///    on.
    ///
    /// ⚠ **And it still VARIES, which is the point of the feature.**
    /// `on_subtick` is the position on the TIMELINE, not in the pattern, so the
    /// thirty-second *placement* of a four-bar pattern asks a different question
    /// from the first.
    ///
    /// ⛔⛔ **AND `pass` IS WHY THE LOOP BRACE VARIES TOO.** ▶ A transport loop
    /// rewinds the playhead to the **same** subticks every time round, so a
    /// coordinate of position alone gave the same answer for ever: a hat at
    /// `chance: 50` was present on every pass or absent on every pass, for as
    /// long as the loop ran. ⚠ That is the primary way a producer auditions this
    /// feature, and it is the one case where it looked broken.
    ///
    /// ⛔ **The pass changes only at a SEEK**, which is also where the scheduler
    /// abandons the events it had queued — so the note-on and the note-off of
    /// one occurrence can never straddle a change and disagree. See
    /// `playback::Scheduler::seek_notes`.
    #[must_use]
    pub fn plays_at(&self, on_subtick: u64, pass: u64) -> bool {
        if self.chance >= FULL_CHANCE {
            return true;
        }
        // ⚠ `< chance` over 0..99, so `chance: 0` never plays and `chance: 50`
        // plays half the time. ⛔ `<=` here would make 0 play one time in a
        // hundred, which is the kind of off-by-one a producer never reports and
        // never stops being annoyed by.
        self.roll(on_subtick, pass ^ CHANCE_SALT) % u64::from(FULL_CHANCE) < u64::from(self.chance)
    }

    /// ⛔ **How hard this occurrence is struck** — B5-3.
    ///
    /// ⚠ Symmetric about [`Self::velocity`] and clamped into 1..=127, for the
    /// reason `transform::humanize` clamps: zero is a note-off, which is a
    /// deletion rather than a quiet note. ⛔ Deterministic for the same reasons
    /// [`Self::plays_at`] is, and **salted differently** — see [`CHANCE_SALT`]
    /// for why that is a belt-and-braces measure rather than a load-bearing
    /// one.
    #[must_use]
    pub fn struck_at(&self, on_subtick: u64, pass: u64) -> u8 {
        if self.velocity_deviation == 0 {
            return self.velocity;
        }
        // ⚠ **The modulus in `u64`, so nothing can wrap.** ▶ `reach` is a
        // `u8`, so the span is 1..=511; the first draft went through `i64` and
        // `unsigned_abs`, which made a reader check for a signedness hazard
        // that is not there.
        let reach = u64::from(self.velocity_deviation);
        #[allow(clippy::cast_possible_wrap)]
        let offset =
            (self.roll(on_subtick, pass ^ VELOCITY_SALT) % (reach * 2 + 1)) as i64 - reach as i64;
        let level = i64::from(self.velocity) + offset;
        // ⚠ The clamp has already put it in 1..=127, so the conversion cannot
        // fail — no fallback to explain.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let struck = level.clamp(1, 127) as u8;
        struck
    }

    /// ⛔ **One number from a `(note, subtick, question)` coordinate.**
    ///
    /// ⚠ **A HASH, not a stream** — which is why `transform::Rng` is not reused
    /// here despite being the same arithmetic. That one is seeded once and
    /// walked in order, so the answer for a note depends on how many notes came
    /// before it; this one has to answer for a single coordinate, in any order,
    /// in two different scheduling passes, and give the same number both times.
    ///
    /// ⚠ SplitMix64's finaliser, which is what it is for: a bijective avalanche
    /// over 64 bits, no state, no dependency in the licence audit.
    fn roll(&self, on_subtick: u64, salt: u64) -> u64 {
        let bytes = self.id.to_bytes();
        // ⚠ Both halves of the id, so two notes minted in the same millisecond
        // — which is what a chord is — cannot collide.
        let mut z = u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]) ^ u64::from_le_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ])
        .rotate_left(32);
        z ^= on_subtick.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        z ^= salt;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// The tick one past the end of this note.
    ///
    /// ⚠ Saturating. A length that overflows is refused on apply, but this is
    /// read by the scheduler and a wrap in release would put the end *before*
    /// the start — which at Phase Gate 2 was how a saturating fix that missed
    /// one increment turned a panic into an infinite loop on the audio thread.
    #[must_use]
    pub const fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.length_ticks)
    }
}

/// A continuous-controller lane inside a [`MidiSource`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct CcLane {
    /// Which controller number this lane carries, 0–127.
    pub controller: u8,
    /// The points, in tick order.
    pub points: Vec<CcPoint>,
}

/// One point on a [`CcLane`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct CcPoint {
    /// Where it sits, in ticks from the start of the source.
    #[ts(type = "number")]
    pub tick: u64,
    /// The value, 0–127.
    pub value: u8,
}

/// ⛔ **A pattern.** The notes every MIDI clip points at.
///
/// Editing this changes **every** clip that references it — see the module
/// documentation. That is the feature, not a side effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct MidiSource {
    /// Its identity.
    pub id: MidiSourceId,
    /// What the producer calls it — "Verse drums", "Bass A".
    pub name: String,
    /// How long the pattern is, in ticks.
    ///
    /// ⚠ Independent of the notes in it: a one-bar pattern with a note only in
    /// the first beat is still one bar long, and that is what a looping clip
    /// repeats.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// The notes, addressed by id.
    ///
    /// ⚠ **A map rather than the `[Note]` in `prd.md` § 3**, because every
    /// operation addresses a note by id and a project with two hundred patterns
    /// cannot afford a linear scan per edit. [`Self::notes_in_time_order`] is
    /// what the piano roll and the scheduler read.
    pub notes: BTreeMap<NoteId, Note>,
    /// Controller lanes.
    pub cc_lanes: Vec<CcLane>,
    /// ⛔ **The drum grid's swing** — TASK-380A (Handscore's FR-147), how far
    /// past straight the off-beat sixteenths sit: 0 straight (50 %) to
    /// [`MAX_SWING`] (75 %), in whole percent.
    ///
    /// ⚠ **The pattern's, not the track's**: the swing is how this phrase is
    /// laid on the grid, and it moved this pattern's notes when it was turned
    /// (`wavelyne_score::drums::edit`'s rule: a hit exactly on an off-beat
    /// step moves with it, one played off the grid stays). Kept so the grid
    /// knows where its off-beat steps are; nothing PLAYS it — the notes already
    /// sit where they sound. ⚠ `serde(default)`: a pattern from before it is
    /// straight.
    #[serde(default)]
    pub swing: u8,
    /// ⛔⛔ **A CLASSIC'S MATERIAL, WHICH STAYS IN WAVELYNE** — FR-118 (Freally
    /// Handscore's *only a classic's chords may be dragged*), the 425.2 review
    /// (AR12): the title of the public-domain classic whose melody, counter or
    /// bass these notes are; `None` for every other pattern.
    ///
    /// ▶ [`crate::track::Track::classic`] marks the TRACKS a classic lands, and
    /// a classic's clip moved to another track (`ops::move_clips_to`) left with
    /// that track: nothing marked the material. ⛔ So the patterns those tracks
    /// play carry the mark too — set in the same `Operation` that lands them —
    /// and every door that drags a track out of Wavelyne refuses one playing a
    /// marked pattern, wherever it sits. ⚠ The pattern's own, like the track's:
    /// saved and opened, undone and redone, carried to a room's peers, kept by
    /// *Make unique* ([`Self::forked`]: the same notes are the same material) —
    /// and no edit takes it off: it is not a [`crate::op::MidiSourceField`].
    /// Held to a name's length (`Project::check_midi_source`).
    ///
    /// ⚠ `serde(default)` and left out when `None`, so every `.wavelyne`
    /// written before it — and every pattern that is not a classic's — reads
    /// and writes exactly as it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub classic: Option<String>,
}

/// ⛔ **The most swing a pattern takes**: 25 points past straight — the
/// off-beat sixteenth half a sixteenth late, 75 % (`drums::edit::SWING_MAX`).
pub const MAX_SWING: u8 = 25;

impl MidiSource {
    /// An empty pattern of the given length.
    #[must_use]
    pub fn empty(name: impl Into<String>, length_ticks: u64) -> Self {
        Self {
            id: MidiSourceId::new(),
            name: name.into(),
            length_ticks,
            notes: BTreeMap::new(),
            cc_lanes: Vec::new(),
            swing: 0,
            // ⚠ The producer's own — FR-118.
            classic: None,
        }
    }

    /// The notes, sorted by start tick and then by pitch.
    ///
    /// ⛔ **Sorted here, once, rather than assumed anywhere.** A `BTreeMap`
    /// keyed by `NoteId` iterates in id order, which is arbitrary — a scheduler
    /// that walked it directly would emit note-ons out of time.
    #[must_use]
    pub fn notes_in_time_order(&self) -> Vec<&Note> {
        let mut notes: Vec<&Note> = self.notes.values().collect();
        notes.sort_by_key(|note| (note.start_tick, note.pitch, note.id));
        notes
    }

    /// A copy of this pattern under a **new** identity, with new note ids.
    ///
    /// ⛔ **This is *Make unique*.** Every id is minted fresh, because a fork
    /// that reused note ids would leave two patterns whose notes are the same
    /// targets — so an edit to one would resolve against the other, which is
    /// precisely the link the producer just asked to break.
    #[must_use]
    pub fn forked(&self, name: impl Into<String>) -> Self {
        let notes = self
            .notes
            .values()
            .map(|note| {
                let id = NoteId::new();
                (id, Note { id, ..note.clone() })
            })
            .collect();
        Self {
            id: MidiSourceId::new(),
            name: name.into(),
            length_ticks: self.length_ticks,
            notes,
            cc_lanes: self.cc_lanes.clone(),
            swing: self.swing,
            // ⛔ A fork is the same notes, so the same material: a classic's
            // stays in Wavelyne after *Make unique* as before it (AR12).
            classic: self.classic.clone(),
        }
    }
}

/// ⛔⛔ **WHAT YOU MUST ALREADY OWN TO HEAR A SAMPLE.**
///
/// ⛔⛔ **Wavelyne is not a way to move sample packs between machines, and this
/// type is the reason it cannot become one by accident** — owner's rule,
/// 2026-09-07. A room carries the *reference* to a sample and never the sample:
/// a guest who does not own the pack gets a clip that draws as missing **with a
/// name**, and obtains the pack the way they would have anyway — from the host
/// by any other means, or by buying it. ▶ Every third-party pack's licence is
/// between the producer and whoever sold it to them; nothing this program does
/// should put a producer on the wrong side of one.
///
/// ⚠ **It is deliberately not a path.** A path is the machine's own business —
/// it carries a user's name and the shape of their disk — and it is also
/// useless on the far side, where the same pack sits somewhere else entirely.
/// What travels is the two names a human needs to go and find the thing, and
/// [`AudioSource::sha256`] settles whether what they found is the same audio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Need {
    /// The folder the sample sat in, as the machine that had it named it —
    /// usually the pack. `None` when it sat at the root of a search place.
    pub pack: Option<String>,
    /// The file's own name, with its extension.
    pub file: String,
}

impl Need {
    /// Reads the two names out of a path, keeping **only** the last two
    /// segments.
    ///
    /// ⚠ Splits on both separators regardless of platform: a project written on
    /// Windows is opened on Linux, and the far side must still be able to say
    /// what is missing.
    #[must_use]
    pub fn of(path: &str) -> Option<Self> {
        let mut parts = path
            .split(['/', '\\'])
            .filter(|s| !s.is_empty() && *s != "." && *s != "..");
        let mut last = None;
        let mut before = None;
        for part in &mut parts {
            before = last;
            last = Some(part);
        }
        let file = last?;
        // ⚠ A drive or a share root is not a pack.
        //
        // ⛔ **A UNC prefix does NOT contain a colon**, and the first draft's
        // comment claimed it did. Found by review: a sample at a network share's
        // root gave `pack: Some("<share>")`, so an internal share name crossed the
        // wire under a type whose whole promise is that it carries no route to
        // anywhere. ▶ A UNC path is recognised by its leading double separator,
        // and its first two segments are the host and the share — never a pack.
        let unc = matches!(path.get(..2), Some("//") | Some(r"\\"));
        let depth = path
            .split(['/', '\\'])
            .filter(|part| !part.is_empty())
            .count();
        let share_root = unc && depth <= 3;
        let pack = before
            .filter(|p| !p.contains(':') && *p != "~" && !share_root)
            .map(str::to_owned);
        Some(Self {
            pack,
            file: file.to_owned(),
        })
    }
}

/// A set of samples that audio clips point at.
///
/// ⚠ Shared from the first commit — this half of § 2.4b was never in doubt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct AudioSource {
    /// Its identity.
    pub id: AudioSourceId,
    /// What the producer calls it.
    pub name: String,
    /// Where the audio lives, when it is not embedded.
    ///
    /// ⚠ `None` **with** `embedded == false` is a source whose file has moved:
    /// the project still opens and the clip draws as missing rather than
    /// vanishing. A project that refuses to open because a sample moved is a
    /// DAW that will not start.
    pub path: Option<String>,
    /// Whether the samples are inside the `.wavelyne` file rather than beside it.
    pub embedded: bool,
    /// How many channels it has.
    pub channels: u16,
    /// The rate the file is at, which need not be the session's.
    pub sample_rate: u32,
    /// How many frames long it is.
    #[ts(type = "number")]
    pub frames: u64,
    /// The chunk holding the drawn waveform, if it has been computed.
    pub peaks_chunk: Option<u32>,
    /// The content hash, as 32 bytes.
    ///
    /// ⛔ **Content-addressed on purpose.** It is what lets a room tell "the
    /// same take" from "a different take with the same name" without sending the
    /// audio, and what makes an embedded source de-duplicable.
    #[ts(type = "number[]")]
    pub sha256: [u8; 32],
    /// ⛔⛔ **What somebody without this file has to go and get** — see [`Need`].
    ///
    /// ⚠ `None` on a source that was born here (a recording, a bounce): there is
    /// nothing to obtain. It is filled in by [`Self::shared`] on the way out of
    /// this machine, and it is what the far side reads to name a missing clip.
    #[serde(default)]
    pub need: Option<Need>,
    /// ⛔⛔ **WAVELYNE WROTE THIS FILE ITSELF** — a take this producer recorded.
    ///
    /// ▶ **Owner, 2026-09-07:** recordings may travel; bought samples may not.
    /// This is what tells the two apart, and it is set **at the moment the file
    /// is written** — proof by construction, not a guess about a path.
    ///
    /// ⚠ **Trustworthy on the machine that set it, and nowhere else.** A
    /// modified client could mark anything `recorded` and Wavelyne would send the
    /// bytes. That is the honest limit of the rule: *two unmodified Oscillates only
    /// ever exchange takes they actually recorded*. It is not cryptographic, and
    /// nothing here pretends it is — a modified client could open its own
    /// channel anyway.
    ///
    /// ⛔⛔ **AN ARRIVING SOURCE IS NEVER TRUSTED WITH THIS, AND
    /// [`Self::shared`] IS WHERE THAT HAPPENS.**
    ///
    /// ⚠ **It used to be a comment naming `Session::adopt`, and that code did
    /// not exist.** ▶ Found by the TASK-106D scout: thirty sites touched this
    /// field and not one cleared it on an inbound path, so a peer's `recorded`
    /// marker survived the wire in both directions and this machine would have
    /// offered to re-send their file as though it were ours. A doc comment
    /// describing an intention is the *declared number* failure mode applied to
    /// a security property.
    ///
    /// ⛔ `shared()` clears it, and `shared()` is on **all four** doors — the
    /// snapshot out (`Session::snapshot`), the operation out (`Sync::publish`),
    /// the snapshot in (`Session::adopt_snapshot`) and the operation in
    /// (`Sync::admit`). Each machine therefore vouches only for what it recorded
    /// itself.
    ///
    /// ⛔⛔ **The fourth door was missing until SEC-R1** (RC review, 2026-09-24).
    /// ▶ This comment said *"both doors"* and listed three, and the one it did
    /// not list — a peer's live operation — handed this field, and `path`, to
    /// the project exactly as the peer wrote them. A list of doors is only as
    /// true as its shortest entry; `tests/a_peer_op_is_stripped_on_the_way_in.rs`
    /// is the gate on the fourth.
    ///
    /// ⚠ **Opening a `.wavelyne` somebody emailed you does NOT clear it**, and
    /// that is deliberate rather than forgotten: clearing it there would also
    /// clear it on the producer's own saved project, so their own takes would
    /// stop travelling after a reopen. What makes the emailed case safe is the
    /// second half of the rule — `Session::takes_to_send` sends a file only when
    /// it is inside **this** machine's takes folder, which somebody else's
    /// absolute paths are not.
    #[serde(default)]
    pub recorded: bool,
}

impl AudioSource {
    /// ⛔⛔ **THIS SOURCE AS IT IS ALLOWED TO LEAVE THE MACHINE.**
    ///
    /// Three things come off, and each one is a way audio or a private detail
    /// would otherwise cross:
    ///
    /// - **`path`** — the absolute path, which names a user and their disk, and
    ///   which would not resolve on the far side anyway. ⛔ It is replaced by a
    ///   [`Need`], never by a relative path: a relative path is something the
    ///   far side would *try*, and `..` in one is a file read this program
    ///   never agreed to.
    /// - **`embedded`** — the samples of an embedded source live in a chunk of
    ///   the `.wavelyne`, and **no chunk travels**. Left `true` it would promise
    ///   audio that is not coming.
    /// - **`peaks_chunk`** — the drawn waveform is a chunk too, so its index
    ///   would point into a container the far side does not have.
    ///
    /// ⚠ `sha256` stays, and it is the whole mechanism: it is how the far side
    /// tells *their* copy of the same pack from a different take with the same
    /// name, without a byte of either being sent.
    #[must_use]
    pub fn shared(&self) -> Self {
        // ⛔⛔ **A RECORDING IS NOT SOMETHING TO GO AND BUY.** ▶ Owner,
        // 2026-09-07. Deriving a `Need` from a take's path told the far side
        // they needed *"Takes / Take 3.wav"* — a pack that does not exist and
        // cannot be bought, from a folder name off somebody else's disk. The
        // bytes come to them instead; see `recorded`.
        let need = if self.recorded {
            None
        } else {
            self.need
                .clone()
                .or_else(|| self.path.as_deref().and_then(Need::of))
        };
        // ⛔⛔ **FIELD BY FIELD, NOT `..self.clone()`, AND THAT IS THE POINT.**
        //
        // ⚠ **`recorded` is the field that proves why.** It was added to this
        // struct with a doc comment saying an arriving source never keeps it,
        // and because this function ended in a struct-update expression it
        // crossed the wire in both directions from the day it was written and
        // nobody noticed. ▶ Spelling every field makes a new one a **compile
        // error** here rather than a silent licence decision — the type system
        // asking the question instead of a gate that has to remember to.
        Self {
            id: self.id,
            name: self.name.clone(),
            path: None,
            embedded: false,
            channels: self.channels,
            sample_rate: self.sample_rate,
            frames: self.frames,
            peaks_chunk: None,
            sha256: self.sha256,
            need,
            // ⛔⛔ **THIS MACHINE VOUCHES ONLY FOR WHAT IT RECORDED ITSELF.**
            // ▶ Owner, 2026-09-07. Outbound it is redundant — a take we send is
            // ours whether or not the far side is told so, and the far side has
            // no use for the claim. Inbound it is the whole rule: without it a
            // peer could make this machine list their file as one of *our*
            // takes and offer it onward to a third producer, which is exactly
            // the sample-pack relay this phase exists not to be.
            recorded: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(start: u64, pitch: u8) -> Note {
        Note {
            id: NoteId::new(),
            start_tick: start,
            length_ticks: 240,
            pitch,
            velocity: 100,
            release_velocity: 64,
            channel: 0,
            chance: FULL_CHANCE,
            velocity_deviation: 0,
            pan: 0,
            fine: 0,
            expression: Default::default(),
            group: 0,
            author: AuthorId::new(),
        }
    }

    fn pattern() -> MidiSource {
        let mut source = MidiSource::empty("Verse drums", 3840);
        for n in [note(960, 36), note(0, 42), note(0, 36), note(1920, 38)] {
            source.notes.insert(n.id, n);
        }
        source
    }

    #[test]
    fn notes_come_back_in_time_order_not_in_id_order() {
        // ⛔ A `BTreeMap<NoteId, _>` iterates in id order, which is random. A
        // scheduler that walked it directly would emit note-ons out of time.
        let source = pattern();
        let order: Vec<(u64, u8)> = source
            .notes_in_time_order()
            .iter()
            .map(|n| (n.start_tick, n.pitch))
            .collect();
        assert_eq!(order, vec![(0, 36), (0, 42), (960, 36), (1920, 38)]);
    }

    #[test]
    fn a_fork_shares_no_identity_with_its_original() {
        // ⛔ *Make unique* is the other half of this task: a fork that reused
        // note ids would leave an edit to one pattern resolving against the
        // other, which is exactly the link the producer just broke.
        let original = pattern();
        let fork = original.forked("Verse drums copy");

        assert_ne!(fork.id, original.id);
        assert_eq!(fork.notes.len(), original.notes.len());

        for id in fork.notes.keys() {
            assert!(
                !original.notes.contains_key(id),
                "a fork reused note id {id}"
            );
        }
    }

    #[test]
    fn a_fork_keeps_every_note_value_that_is_not_identity() {
        let original = pattern();
        let fork = original.forked("copy");

        let shape = |source: &MidiSource| {
            let mut rows: Vec<_> = source
                .notes
                .values()
                .map(|n| (n.start_tick, n.pitch, n.velocity, n.length_ticks))
                .collect();
            rows.sort_unstable();
            rows
        };
        assert_eq!(shape(&fork), shape(&original));
        assert_eq!(fork.length_ticks, original.length_ticks);
    }

    #[test]
    fn a_fork_of_a_classics_pattern_is_still_the_classics() {
        // ⛔ AR12: *Make unique* is not a way out — the same notes are the
        // same material, and only a classic's chords may leave.
        let mut original = pattern();
        assert_eq!(original.classic, None, "a pattern is the producer's own");
        original.classic = Some("Ode to Joy".to_owned());
        assert_eq!(
            original.forked("copy").classic.as_deref(),
            Some("Ode to Joy")
        );
    }

    #[test]
    fn a_notes_end_is_its_start_plus_its_length() {
        let mut n = note(960, 60);
        n.length_ticks = 480;
        assert_eq!(n.end_tick(), 1440);
    }

    #[test]
    fn a_length_that_would_overflow_saturates_rather_than_wrapping() {
        // ⚠ The memory of Phase Gate 2: a saturating fix that missed one
        // increment turned a panic into an infinite loop on the audio thread.
        // The end of a note is read by the scheduler, so it must not wrap.
        let mut n = note(u64::MAX - 10, 60);
        n.length_ticks = 1000;
        assert_eq!(n.end_tick(), u64::MAX);
    }
}
