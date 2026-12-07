//! ⛔⛔ **`arrangement_get`: THE PROJECT'S MIDI AS THE FOUR PARTS HANDSCORE'S
//! PAGE READS** — TASK-351, and the stage the hit-readiness grade reads
//! (TASK-364, `score::grade`).
//!
//! Handscore's stage held one song: up to four parts — Chords, Melody, Counter
//! and Bass, one of each — a loop of whole bars at one tempo, one metre and one
//! key. Wavelyne's project is tracks of clips on a tempo map. This is the
//! **smallest honest mapping** between the two, and every rule of it is here:
//!
//! 1. **The parts are the project's first four MIDI tracks that hold a note**,
//!    in the arrangement's order, given Handscore's four kinds in its sheet
//!    order — Chords, Melody, Counter, Bass. ⚠ The kind is a slot, not a claim
//!    about the music: each part's `label` is the track's own name, which is
//!    what the page shows. ⛔ A drum kit is not a part (its pitches are voices,
//!    not notes), and neither is an audio track. A fifth track is not on stage.
//! 2. **The drums, when asked for, are the first drum-kit MIDI track that
//!    holds a hit** ([`With::Drums`]): every hit its General MIDI drum note, as
//!    Handscore's Drums row kept them. ⚠ Only the grade asks: `arrangement_get`
//!    answers the four parts alone, because the stage's drums come with the
//!    stage (M3).
//! 3. **A part's notes are what its clips play, where they play them** —
//!    `clipwindow::placed_notes`, the one answer every reader asks: a muted clip
//!    plays nothing, a trim hides what it cut, the placement's transposition is
//!    applied. ⚠ A note off the piano (below A0 or above C8) is left out rather
//!    than folded, because folding is the stage's decision (M3); two notes of
//!    one pitch at one tick are one, as Handscore kept them.
//! 4. **The song runs from the first bar to the bar its last note ends in**
//!    (its last hit too, with the drums), at most 1,024 bars, in the metre at
//!    tick 0. ⚠ The tempo is the opening tempo, held to Handscore's 20–999
//!    BPM; the page draws time from `transport_get`, which follows the whole
//!    tempo map.
//! 5. **The key is the project's scale**, by the shared engine's names.
//! 6. **`origin` is `hand`** — the producer's own song — and the voicing `raw`:
//!    the notes exactly as written.
//! 7. **The id is the session's serial**, which `transport_get` names too.
//!
//! ⚠ **`handPlan` and `match` answer `null`.** The hands are the stage's to plan
//! (M3, TASK-373 on), and the melody check is the intake's (TASK-362). A part's
//! mix is Wavelyne's own mixer, so its strip answers neutral: flat, the
//! instrument's own room, the compressor off.
//!
//! ▶ **The answer is `wavelyne-score`'s own `model::Arrangement`** (TASK-364).
//! Until `wavelyne-app` depended on that crate this file mirrored the model
//! field for field; the copy is gone, so the model and the wire cannot drift.
//! `tests/the_score_bridge_answers.rs` still holds every field name to the
//! page's own `src/bindings/score.ts`.
//!
//! # ⛔⛔ `stage_get`: the one track the stage follows — Phase M3, TASK-372
//!
//! The stage plays ONE MIDI track, the one the producer picks ([`follow`]):
//! that track alone as the song, by the rules above — its notes where its
//! clips play them (rule 3), its song from the first bar to its last note's
//! (rule 4) — with **the hands' plan made for it** and **what stands**
//! ([`stand_of`]). ⚠ A melodic track is one part, in the Melody's slot (rule 1:
//! the kind is a slot); a drum kit's hits are the drums, and no part (rule 2).
//! ⛔ The planning runs here, under the session's lock, on the score command's
//! own thread (`src-tauri/src/score.rs`: `async`, never the UI's) — and only
//! for a song the page does not hold yet ([`revision_of`]). ⛔⛔ **And only
//! within the stage's bound** (R1-5, the M3 review): Handscore's own,
//! [`MAX_NOTES`] a part and [`MAX_DRUM_HITS`] a kit's hits ([`Stand::most`]).
//! A track past it is refused before anything is planned — `tooMany`, which
//! the page says — so no edit waits on a plan no stage would play. ⚠ Not
//! planned outside the lock instead: the bridge reads the session it is
//! handed, and a bounded plan is Handscore's own cost.
//!
//! ⛔⛔ **Several parts at once — TASK-437J:** the header's *Follow* ticks tracks
//! (`stage_get`'s `tracks`, *All* by default). On a piano, the ticked melodic
//! tracks besides the followed one play with it as one song ([`band_of`]): up to
//! four, each a part by its name, else by where it sits ([`parts_of`]), the hands
//! planned over them all. ⚠ A guitar or a bass plays its one part as before, and
//! drums are the drums alone. One track ticked is the one track's song, by name.
//!
//! ⛔ **The pianos — TASK-373:** a melodic track stands the piano its
//! instrument is ([`own_instrument`]: the factory library's Grand, Acoustic,
//! Upright and Honky-Tonk Pianos, the grand for any other), or the one the
//! stage's header chose (`stage_get`'s `instrument`).
//!
//! ⛔⛔ **The guitars and the basses — TASK-374, TASK-375:** the factory's
//! Guitar, Nylon, Electric and Muted Guitars and its Pluck, Slap and Upright
//! Basses each stand as themselves, and the Electric Guitar through an Wavelyne Guitar
//! Amp (TASK-379) is Handscore's rock guitar — Crunch the Overdriven, High Gain
//! the Distortion Guitar ([`through_the_amp`]). Their hands are the fretted
//! planner's (`wavelyne_score::frets`), playing the track as one part:
//!
//! - **A bass plays the Bass** — and the Bass part's slot is its own, as
//!   Handscore's bassist played it (TASK-372's note).
//! - **A guitar plays it as the Chords, the Melody or the Counter**
//!   (Handscore's *Plays*, FR-063): the stage header's choice (`stage_get`'s
//!   `plays`), else [`chords_or_line`] — the Chords, strummed or fingerpicked by
//!   the guitar's own way, where the track strikes chords, else a line, picked.
//! - **A line moves onto the neck as a player moves it** ([`on_the_neck`]): a
//!   bass's a phrase at a time by octaves — Handscore's owner instruction 124: a
//!   low 808 line at its own pitch on the 5-string, an octave up on the 4-string
//!   — and a guitar's Melody or Counter the same way (its FR-057). ⚠ The Chords
//!   stay as written.
//! - **A bass guitar has four strings or five** (`stage_get`'s `strings`; the
//!   upright its four, a guitar its six).
//!
//! ⚠ What the stage's header does not send here, because it changes nothing a
//! plan is made from: a left-handed guitarist (the page mirrors the guitar and
//! the hands, `frets/layer.ts`), the fret wire (a look, never a sound), and
//! *Backing* (the project's own solo, `StagePanel.tsx`).
//!
//! ⛔⛔ **The drums — TASK-376:** a drum track's hits are the drums, and what
//! plays them stands ([`drums_stand`]):
//!
//! - **the 16-pad controller for the drum machine's track** (`drum_machine`, TASK-380 —
//!   flagged a drum kit or not: its notes are its pads'), its hits fingered by
//!   Handscore's finger planner (`hands::plan_pads`, PRD FR-139) on the pads'
//!   layout ([`pad_controller`], the one seam TASK-380C fills);
//! - **the studio kit for any other drum kit**, its drummer by the kit's
//!   sticking (`hands::plan_kit`, FR-149) — ⛔ mirrored for a left-handed
//!   drummer (`stage_get`'s `leftHanded`), which, unlike a guitarist's, IS part
//!   of the plan: Handscore's `KitOptions::left_handed` gives every limb its
//!   other side's, and the stage poses that plan on the mirrored kit;
//! - **or the one the header asked for** (`instrument`: `pads` or `kit`).

use std::hash::{DefaultHasher, Hash, Hasher};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use wavelyne_project::project::{Project, ScaleKind, TimeSigMark};
use wavelyne_project::timeline::{signature_at, ticks_per_bar};
use wavelyne_project::track::{DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::TrackId;
use wavelyne_score::arrange;
use wavelyne_score::drums::SONG_MACHINE;
use wavelyne_score::edit::MAX_NOTES;
use wavelyne_score::hands;
use wavelyne_score::instruments;
use wavelyne_score::model::{
    Arrangement, Drums, HandPlan, InstrumentId, Origin, PadFingers, Part, PartAssignment, PartKind,
    PianoModel, PlayedNote, Scale, Voicing, BPM_MAX, BPM_MIN, LEVEL_MAX, LEVEL_MIN, MAX_DRUM_HITS,
    PIANO_HIGH, PIANO_LOW, PPQ,
};
use wavelyne_score::padmap::Layout;
use wavelyne_score::parts::number;
use wavelyne_score::song::MAX_BARS;
use wavelyne_score::sticking::kit::KitOptions;

use super::registry::Reading;
use super::wire::{no_args, BridgeError};
// ⛔ The Wavelyne Guitar Amp's type id, named once (`chains`).
use crate::chains::GUITAR_AMP;
use crate::clipconvert::{audible, voice_for};
use crate::clipwindow::placed_notes;

/// Handscore's four parts, in its sheet order.
const KINDS: [PartKind; 4] = [
    PartKind::Chords,
    PartKind::Melody,
    PartKind::Counter,
    PartKind::Bass,
];

/// The piano's lowest and highest keys, A0 and C8 — the stage's keyboard, as
/// the model bounds it.
const PIANO: std::ops::RangeInclusive<u8> = PIANO_LOW..=PIANO_HIGH;

/// Every note a drum kit can be sent: its voices, never folded.
const DRUM_NOTES: std::ops::RangeInclusive<u8> = 0..=127;

// ⛔ The project's ticks ARE the stage's ticks: nothing below rescales them.
const _: () = assert!(wavelyne_project::project::PPQ == PPQ);

/// One note a clip plays: `(on, off, pitch, velocity)`, in project ticks.
pub(super) type Placed = (u64, u64, u8, u8);

/// What the stage reads besides the four parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum With {
    /// The four parts alone — `arrangement_get`.
    Parts,
    /// The four parts and the first drum kit — the grade (rule 2).
    Drums,
}

/// ⛔ **The stage, and the tracks it was read from**, so a reader that names a
/// part on the page names the track the producer knows it by.
pub(super) struct Stage<'p> {
    /// The song, in the model's own types.
    pub(super) arrangement: Arrangement,
    /// The track each of `arrangement.parts` was read from, in the same order.
    pub(super) part_tracks: Vec<&'p Track>,
    /// The drum kit `arrangement.drums` was read from.
    pub(super) drum_track: Option<&'p Track>,
}

/// The answer: the arrangement, or Handscore's *nothing on stage*.
pub(super) fn answer(reading: &Reading<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    no_args("arrangement_get", args)?;
    let session = reading.session;
    let arrangement =
        stage_of(session.project(), session.serial(), With::Parts).map(|stage| stage.arrangement);
    Ok(json!({ "arrangement": arrangement, "handPlan": null, "match": null }))
}

/// ⛔ **The project as Handscore's song**, or `None` when no MIDI track holds a
/// note the stage could play (nor, [`With::Drums`], a kit a hit).
pub(super) fn stage_of(project: &Project, serial: u64, with: With) -> Option<Stage<'_>> {
    // ⚠ Each track's notes in project ticks first; the song's length is known
    // only once every part is read.
    let tracks: Vec<(&Track, Vec<Placed>)> = project
        .tracks()
        .into_iter()
        .filter(|track| track.kind == TrackKind::Midi && !track.drum_kit)
        .map(|track| (track, notes_on(project, track, &PIANO)))
        .filter(|(_, notes)| !notes.is_empty())
        .take(KINDS.len())
        .collect();
    let kit: Option<(&Track, Vec<Placed>)> = match with {
        With::Parts => None,
        With::Drums => project
            .tracks()
            .into_iter()
            .filter(|track| track.kind == TrackKind::Midi && track.drum_kit)
            .map(|track| (track, notes_on(project, track, &DRUM_NOTES)))
            .find(|(_, hits)| !hits.is_empty()),
    };
    if tracks.is_empty() && kit.is_none() {
        return None;
    }

    let span = span_of(
        project,
        tracks.iter().chain(kit.iter()).flat_map(|(_, notes)| notes),
    );
    let mut part_tracks = Vec::with_capacity(tracks.len());
    let parts = tracks
        .into_iter()
        .zip(KINDS)
        .map(|((track, notes), kind)| {
            part_tracks.push(track);
            part_of(track, kind, notes, span.ticks)
        })
        .collect();
    let drum_track = kit.as_ref().map(|(track, _)| *track);
    let drums = kit.map(|(track, hits)| drums_of(track, hits, span.ticks));
    Some(Stage {
        arrangement: arrangement_of(project, serial, &span, parts, drums),
        part_tracks,
        drum_track,
    })
}

/// How long a song is: from the first bar to the bar its last note ends in,
/// at most [`MAX_BARS`], in the metre at tick 0 (rule 4).
struct Span {
    bars: u64,
    ticks: u32,
    signature: TimeSigMark,
}

/// The [`Span`] of a song made of `notes`.
fn span_of<'n>(project: &Project, notes: impl Iterator<Item = &'n Placed>) -> Span {
    let signature = signature_at(0, project.time_sig_map());
    let bar = ticks_per_bar(signature, project.ppq());
    let last = notes
        .map(|&(on, off, _, _)| off.max(on.saturating_add(1)))
        .max()
        .unwrap_or(1);
    let bars = last.div_ceil(bar).clamp(1, u64::from(MAX_BARS));
    Span {
        bars,
        ticks: u32::try_from(bars * bar).unwrap_or(u32::MAX),
        signature,
    }
}

/// ⛔⛔ **PAST THE STAGE'S BOUND: HOW MANY, AND THE MOST** — R1-5 (the M3
/// review): what `stage_get` and `sheets_get` answer as `tooMany`, nothing
/// planned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(super) struct TooMany {
    /// How many notes the track plays.
    notes: usize,
    /// The most what stands plays ([`Stand::most`]).
    most: usize,
}

/// ⛔⛔ **ONE TRACK AS ITS SONG** — the middle of the pipeline `stage_get`
/// ([`follow`]) and `sheets_get` both run, one copy: `track`'s `notes` as what
/// `stand` plays — a melodic track one part in slot `part` (rule 1), a drum
/// track the drums and no part (rule 2) — in a song from the first bar to its
/// last note's (rule 4), named `id`.
///
/// ⛔ **Refused BEFORE anything is planned past the stage's bound** (R1-5:
/// [`Stand::most`]) — the plan runs under the session's lock, and every edit
/// to the track asks again.
pub(super) fn song_of(
    project: &Project,
    track: &Track,
    stand: Stand,
    part: PartKind,
    notes: Vec<Placed>,
    id: u64,
) -> Result<Arrangement, TooMany> {
    let most = stand.most();
    if notes.len() > most {
        return Err(TooMany {
            notes: notes.len(),
            most,
        });
    }
    let span = span_of(project, notes.iter());
    let (parts, drums) = match stand {
        Stand::Pads | Stand::Kit => (Vec::new(), Some(drums_of(track, notes, span.ticks))),
        Stand::Piano(_) | Stand::Fretted(_) | Stand::Touch(_) => {
            (vec![part_of(track, part, notes, span.ticks)], None)
        }
    };
    Ok(arrangement_of(project, id, &span, parts, drums))
}

/// ⛔ **A keyboard's hands** (Handscore's FR-015–FR-017): the keyboard
/// planner's plan — ⛔ on a keyboard shorter than the 88 (the synth's 61,
/// TASK-951), each phrase first moved by whole octaves onto its keys, as a synth
/// player does with the octave buttons, and the shifts kept for its lamps. The
/// sound is the track's, untouched: only the stage's copy moves.
fn keyboard_plan(arrangement: &mut Arrangement, instrument: InstrumentId) -> HandPlan {
    let keys = hands::plan::keys_of(instrument);
    let octaves = match hands::plan::reach_of(instrument) {
        hands::plan::Reach::Octaves if keys != (PIANO_LOW, PIANO_HIGH) => {
            hands::onto::onto(arrangement, keys)
        }
        // ⛔ A celesta's keys sound an octave above where they are written: every note pressed
        // that much under the note heard (TASK-952).
        hands::plan::Reach::Written(octaves) => {
            hands::onto::written(arrangement, octaves);
            Vec::new()
        }
        _ => Vec::new(),
    };
    HandPlan {
        octaves,
        ..hands::plan(arrangement, instrument)
    }
}

/// ⛔ **A touched family's hands** (Phase M14.2, TASK-950): written where it is written (a
/// xylophone's bars an octave under what it sounds, a glockenspiel's two), then ⛔ each phrase
/// moved by whole octaves onto the instrument's own range (TASK-961: a course's exercise,
/// written for its family's first instrument, played whole on another of the family, as a
/// shorter keyboard's phrase is, TASK-951), then its family's touch planner — the mallets'
/// sticking first (TASK-956). The sound is the track's, untouched: only the stage's copy moves.
fn touch_plan(arrangement: &mut Arrangement, instrument: InstrumentId) -> HandPlan {
    if let hands::plan::Reach::Written(octaves) = hands::plan::reach_of(instrument) {
        hands::onto::written(arrangement, octaves);
    }
    let _ = hands::onto::onto(arrangement, wavelyne_score::touch::range_of(instrument));
    wavelyne_score::touch::plan(arrangement, instrument)
}

/// ⛔ **A guitar's or a bass's hands: the line moved onto the neck, then the
/// fretted planner's plan** (Handscore's FR-058, FR-059, FR-067) — a string, a
/// fret and a finger a note, the strums and the picking, the slides,
/// hammer-ons and pull-offs. The stage's plan and the sheet's TAB, one call.
pub(super) fn fretted_plan(
    arrangement: &mut Arrangement,
    instrument: InstrumentId,
    playing: Playing,
) -> HandPlan {
    let assignment = PartAssignment {
        instrument,
        plays: vec![playing.part],
        backing: false,
        strings: playing.strings,
    };
    on_the_neck(arrangement, &assignment);
    hands::plan_for(arrangement, &assignment)
}

/// `track`'s `notes` as the part in slot `kind` (rule 1), under its own name.
fn part_of(track: &Track, kind: PartKind, notes: Vec<Placed>, song: u32) -> Part {
    let mut part = Part::new(kind, played(notes, song));
    part.muted = track.muted;
    part.solo = track.soloed;
    part.label = Some(track.name.clone());
    part.level = level_of(track);
    part.pan = pan_of(track);
    part
}

/// A drum kit's `hits` as the song's drums (rule 2).
fn drums_of(track: &Track, hits: Vec<Placed>, song: u32) -> Drums {
    Drums {
        notes: played(hits, song),
        machine: SONG_MACHINE,
        muted: track.muted,
        solo: track.soloed,
        level: level_of(track),
        pan: pan_of(track),
        ..Drums::default()
    }
}

/// The song around `parts` and `drums`: the project's opening tempo, its metre
/// and its key (rules 4–7), every note numbered once.
fn arrangement_of(
    project: &Project,
    id: u64,
    span: &Span,
    parts: Vec<Part>,
    drums: Option<Drums>,
) -> Arrangement {
    let settings = project.settings();
    let mut arrangement = Arrangement {
        id,
        origin: Origin::Hand,
        bpm: bpm_of(project.tempo()),
        time_sig: (
            span.signature.numerator.max(1),
            span.signature.denominator.max(1),
        ),
        key_root: settings.scale.root % 12,
        scale: scale_of(settings.scale.kind),
        bars: u16::try_from(span.bars).unwrap_or(u16::MAX),
        ppq: PPQ,
        voicing: Voicing::Raw,
        parts,
        loop_ticks: span.ticks,
        // ⚠ None: the Lyric Lane is Wavelyne's, and lyrics under the notes are M4's.
        lyrics: Vec::new(),
        drums,
    };
    // ⛔ Every note numbered once, across the parts and then the drums.
    number(&mut arrangement);
    arrangement
}

// ── stage_get: the one track the stage follows (TASK-372) ─────────────────

/// ⛔ **What stands on the stage for a track** — see [`stand_of`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Stand {
    /// One of the four pianos, its hands planned by the keyboard's planner.
    Piano(PianoModel),
    /// ⛔ A guitar or a bass (TASK-374, TASK-375) — one of the score crate's
    /// nine fretted instruments — its hands planned by the fretted planner.
    Fretted(InstrumentId),
    /// ⛔ The 16-pad controller (TASK-376), its fingers planned by the pads'
    /// finger planner on the layout [`pad_controller`] gives.
    Pads,
    /// The studio kit, its drummer planned by the kit's sticking.
    Kit,
    /// ⛔ A touched family's instrument (Phase M14.2, TASK-950) — the mallets first — its hands
    /// planned by its family's touch planner (`wavelyne_score::touch`).
    Touch(InstrumentId),
}

/// ⛔ **What the stage's header asked to stand** (`stage_get`'s `instrument`):
/// one of the thirteen by its asset id — or, for the drums, the pad controller
/// (`pads`) or the studio kit (`kit`), which are stands, not instruments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Chosen {
    Instrument(InstrumentId),
    Pads,
    Kit,
}

/// ⛔⛔ **WHICH INSTRUMENT STANDS FOR `track` — THE ONE PLACE THAT DECIDES IT,
/// AND THE FUNCTION TASK-373 TO TASK-376 EXTENDED.**
///
/// ⛔ **A drum track stands what plays its drums** ([`drums_stand`], TASK-376):
/// the pad controller or the kit. Every other MIDI track stands one of the
/// stage's thirteen — the four pianos, the six guitars, the three basses:
/// ⛔ **the producer's, when the stage's header chose one** (`chosen`, TASK-373
/// to TASK-375 — Handscore's instrument picker, where the instrument was the
/// sound; here the sound is the track's, so the choice is the look and the
/// hands alone, and any of the thirteen may stand for any melodic track),
/// **else the one its instrument is** ([`own_instrument`]).
/// ▶ The hands' plan follows what stands, because [`follow`] plans for what
/// this answers. ⚠ The page only spells it (`src/stage/follow.ts`'
/// `instrumentFor`), so the two cannot disagree.
pub(super) fn stand_of(track: &Track, chosen: Option<Chosen>) -> Stand {
    if let Some(stand) = drums_stand(track, chosen) {
        return stand;
    }
    // ⚠ The pads or the kit asked of a melodic track are not its notes': a
    // pitch is no pad, as a kit's voice is no key. It stands its own.
    let instrument = match chosen {
        Some(Chosen::Instrument(id)) => id,
        Some(Chosen::Pads | Chosen::Kit) | None => own_instrument(track),
    };
    match instrument {
        InstrumentId::Piano(model) => Stand::Piano(model),
        touched if touched.is_touched() => Stand::Touch(touched),
        fretted => Stand::Fretted(fretted),
    }
}

/// ⛔⛔ **WHAT PLAYS A DRUM TRACK'S DRUMS** — TASK-376; `None` for a melodic
/// track.
///
/// A track is the drums when it is **flagged a drum kit**, or when its
/// instrument **is the drum machine** ([`plays_the_drum_machine`]) — whose
/// notes are its pads, whatever the flag says. Then:
///
/// - ⛔ **the header's choice** (`pads` or `kit`), as Handscore's *What plays the
///   drums* chose between them (its FR-153) — ⚠ an instrument chosen for drums
///   is not drums: a kit's voices are not notes, so the thirteen are not
///   offered and, asked, are not stood;
/// - **else the pad controller for the drum machine** — the controller a
///   producer finger-drums a machine from (Handscore's FR-136) — **and the
///   studio kit for any other kit** (a factory drum kit, Skin, a hosted
///   plugin's drums): what a drummer plays.
fn drums_stand(track: &Track, chosen: Option<Chosen>) -> Option<Stand> {
    let machine = plays_the_drum_machine(track);
    if !track.drum_kit && !machine {
        return None;
    }
    Some(match chosen {
        Some(Chosen::Pads) => Stand::Pads,
        Some(Chosen::Kit) => Stand::Kit,
        Some(Chosen::Instrument(_)) | None if machine => Stand::Pads,
        Some(Chosen::Instrument(_)) | None => Stand::Kit,
    })
}

/// ⛔ Whether `track` sounds through the drum machine (TASK-380's `drum_machine`) —
/// its instrument slot's, switched on ([`voice_for`]).
fn plays_the_drum_machine(track: &Track) -> bool {
    voice_for(track).type_id() == crate::drumpads::TYPE_ID
}

/// ⛔⛔ **THE PAD CONTROLLER'S LAYOUT AND FINGERS — THE ONE SEAM TASK-380C
/// FILLS.**
///
/// Which General MIDI note each of the sixteen pads plays (`padmap::Layout`)
/// and which fingers the finger-drummer uses (`PadFingers`): the pads' finger
/// planner reads both, and the page colours each pad by the layout's note
/// ([`Stand::to_json`]'s `notes`). Everything the stage plans or draws of the
/// pads asks here.
///
/// ⛔⛔ **FILLED — TASK-380C.** The page asks with the layout and the fingers
/// Settings ▸ MIDI keeps (`stage_get`'s `padLayout` and `padFingers`, from
/// `midiin::MidiPads` — what the backend holds, read off the status), so the
/// stage's pads and fingers follow the producer's controller. ⚠ Absent is
/// [`COMMON_PADS`]; a name the stage does not know is refused by [`Follow`]'s
/// own types, never guessed. The pair rides in [`Playing`], so it is in the
/// revision.
fn pad_controller(layout: Option<Layout>, fingers: Option<PadFingers>) -> (Layout, PadFingers) {
    (
        layout.unwrap_or(COMMON_PADS.0),
        fingers.unwrap_or(COMMON_PADS.1),
    )
}

/// ⚠ The pad controller out of the box: `padmap`'s common default layout —
/// notes 36–51 from the bottom-left pad, what a controller sends before it is
/// learned — and Handscore's default, every finger (`PadFingers::Full`).
const COMMON_PADS: (Layout, PadFingers) = (Layout::Default, PadFingers::Full);

/// ⛔⛔ **THE INSTRUMENT A TRACK'S INSTRUMENT IS** — TASK-373, TASK-374,
/// TASK-375.
///
/// ▶ The instrument a track sounds through ([`voice_for`] — its slot's, ⚠ never
/// a switched-off one, and the default grand where there is none), read back
/// to MIDI Master's own instrument (`secretarium::find`, so a variant `@…` is
/// its instrument's), and matched to the stage's by the score crate's own table
/// (`InstrumentId::library`) — never a second list of names here:
///
/// - the factory library's **four pianos**, each as itself (TASK-373);
/// - its **Guitar, Nylon Guitar, Electric Guitar and Muted Guitar**, and its
///   **Pluck, Slap and Upright Basses**, each as itself (TASK-374, TASK-375);
/// - ⛔ **the Electric Guitar through an Wavelyne Guitar Amp** is Handscore's rock
///   guitar, whose sound was exactly that — [`through_the_amp`].
///
/// ⚠ **The grand for everything else** — an electric piano, a harpsichord, the
/// expansions' pianos (the Starlight Piano among them), the Double Bass (a
/// bowed sound: the upright's hands only pluck), the synth basses, the
/// expansions' guitars and every other instrument. The stage has no model of
/// those, the factory's names do not say which neck one would be held on, and
/// a guess would be a hand on an instrument that is not the one heard; the
/// grand is the keyboard a producer reads any part from, and the header can
/// stand any of the thirteen instead. A hosted plugin is the default grand
/// too: what it is cannot be known from here.
fn own_instrument(track: &Track) -> InstrumentId {
    let Some(sounds) = wavelyne_dsp::secretarium::find(voice_for(track).type_id()) else {
        return InstrumentId::default();
    };
    // ⛔ The score crate's one table (`instruments::standing_for`): the sound's
    // own row, else the synth for a synth's sound (TASK-951) — ⚠ never the two
    // rock guitars, which are the electric only through the amp.
    match instruments::standing_for(sounds.instrument) {
        Some(InstrumentId::ElectricGuitar) => {
            through_the_amp(track).unwrap_or(InstrumentId::ElectricGuitar)
        }
        Some(id) => id,
        None => InstrumentId::default(),
    }
}

/// The Wavelyne Guitar Amp's control that picks the voicing: `Crunch` (0) or `High Gain` (1).
const AMP_MODEL: &str = "model";

/// ⛔⛔ **THE ELECTRIC GUITAR THROUGH THE GUITAR AMP IS HANDSCORE'S ROCK
/// GUITAR** — TASK-374.
///
/// ▶ Handscore's Overdriven and Distortion Guitars were MIDI Master's clean
/// electric string through Handscore's own amp, Crunch and High Gain (its owner
/// instruction 126; `wavelyne_score::instruments::InstrumentId::amp`). That amp
/// is Wavelyne's Wavelyne Guitar Amp (TASK-379), so a track whose Electric Guitar plays
/// into one IS that sound, and stands the rock guitar: Crunch the Overdriven,
/// High Gain the Distortion. ⚠ The amp counts only switched on (its group too,
/// [`audible`]) and after the instrument, where its sound is; its Model as
/// saved (an automated Model is read at its saved value), its default when
/// never touched. `None` when no amp is heard: the clean electric.
fn through_the_amp(track: &Track) -> Option<InstrumentId> {
    let devices = &track.chain.devices;
    let instrument = devices
        .iter()
        .position(|device| device.domain == Domain::Instrument && audible(track, device))?;
    let amp = devices[instrument + 1..].iter().find(|device| {
        audible(track, device)
            && matches!(&device.kind, DeviceKind::Stock { type_id } if type_id == GUITAR_AMP)
    })?;
    let spec = wavelyne_dsp::registry::find(GUITAR_AMP)?;
    let at = spec.params.iter().position(|param| param.id == AMP_MODEL)?;
    let model = amp
        .params
        .get(at)
        .copied()
        .filter(|value| value.is_finite())
        .unwrap_or(spec.params[at].default);
    // ⚠ As the amp reads it: the nearest choice, the first below half-way.
    Some(if model.round() >= 1.0 {
        InstrumentId::DistortionGuitar
    } else {
        InstrumentId::OverdrivenGuitar
    })
}

/// ⛔ **How what stands plays the track**: as which part, on how many strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Playing {
    /// The part's slot: a piano's the Melody (rule 1: the kind is a slot), a
    /// guitar's Chords, Melody or Counter, a bass's the Bass.
    pub(super) part: PartKind,
    /// A guitar's or a bass's strings as it stands (6, 4 or 5); 0 for the rest.
    pub(super) strings: u8,
    /// ⛔ A left-handed drummer at the kit (TASK-376): the kit's plan mirrored.
    /// ⚠ `false` for every other stand — a guitarist's hand is the page's to
    /// mirror, and the pads' fingers are the controller's — so asking it of
    /// them is the same song.
    left_handed: bool,
    /// ⛔ The pad controller's layout and fingers (TASK-380C, [`pad_controller`])
    /// — the common default for every stand but the pads, so asking them of
    /// any other is the same song.
    pads: (Layout, PadFingers),
}

/// What the page asked of the player besides the instrument: the part, the
/// strings, the hand, and the pad controller (`stage_get`'s `plays`,
/// `strings`, `leftHanded`, `padLayout` and `padFingers`).
#[derive(Clone, Copy, Debug)]
pub(super) struct Asked {
    plays: Option<PartKind>,
    strings: u8,
    left_handed: bool,
    pads: (Layout, PadFingers),
}

impl Asked {
    /// ⛔ **Nothing asked** — how a sheet reads its track (`sheets_get`): the
    /// stage's own part for it, a bass guitar on its own four strings
    /// (Handscore's default), a right hand, the common pads.
    pub(super) fn nothing() -> Self {
        Self {
            plays: None,
            strings: chosen_strings(None).unwrap_or(4),
            left_handed: false,
            pads: COMMON_PADS,
        }
    }
}

/// ⛔ **How `stand` plays `notes`** — the producer's `plays`, `strings` and
/// hand where they apply, the stage's own reading where they do not.
///
/// - A bass plays the Bass whatever is asked of a guitar, on the strings asked
///   where it is a bass guitar (four or five), the upright on its four.
/// - A guitar plays the part asked for, else [`chords_or_line`], on its six.
/// - ⛔ The kit is played by the hand asked for (TASK-376).
pub(super) fn playing(stand: Stand, asked: Asked, notes: &[Placed]) -> Playing {
    let Stand::Fretted(instrument) = stand else {
        return Playing {
            part: PartKind::Melody,
            strings: 0,
            left_handed: stand == Stand::Kit && asked.left_handed,
            pads: if stand == Stand::Pads {
                asked.pads
            } else {
                COMMON_PADS
            },
        };
    };
    let Asked { plays, strings, .. } = asked;
    let part = if instrument.is_bass() {
        PartKind::Bass
    } else {
        plays.unwrap_or_else(|| chords_or_line(notes))
    };
    let strung = instrument
        .spec_strung(strings)
        .fretted
        .map_or(0, |neck| u8::try_from(neck.tuning.len()).unwrap_or(u8::MAX));
    Playing {
        part,
        strings: strung,
        left_handed: false,
        pads: COMMON_PADS,
    }
}

/// How close the onsets of one strum are: a 64th. ⚠ Wider than the planner's
/// own "together" (`hands::TOGETHER_TICKS`): a guitar part played in from a
/// keyboard or a guitar spreads its chord's onsets over the 8–25 ms a strum
/// takes (Handscore's FR-064), up to some 50 ticks at 120 BPM.
const STRUM_WINDOW: u64 = (PPQ / 16) as u64;

/// ⛔ **What a guitar plays a track as when nobody said** (TASK-374): the
/// Chords — strummed, or fingerpicked by the guitar's own way of playing — when
/// at least half the moments the track strikes are two notes or more (a power
/// chord is a chord), else a line, picked: the Melody. ⚠ Handscore's guitar
/// played the Chords unless asked; its songs said which part was which, and a
/// track does not, so a lead line read as Chords would be strummed one string
/// at a time. An empty track is the Chords, Handscore's default.
fn chords_or_line(notes: &[Placed]) -> PartKind {
    let (mut moments, mut chords) = (0_usize, 0_usize);
    let mut at = 0;
    while let Some(&(start, ..)) = notes.get(at) {
        let together = notes[at..]
            .iter()
            .take_while(|&&(on, ..)| on <= start + STRUM_WINDOW)
            .count();
        moments += 1;
        chords += usize::from(together >= 2);
        at += together;
    }
    if chords * 2 >= moments {
        PartKind::Chords
    } else {
        PartKind::Melody
    }
}

/// ⛔ **A line moved onto the neck, as a player moves it** — TASK-374,
/// TASK-375. Handscore's own arrangers, so the stage moves a line exactly as
/// Handscore's did:
///
/// - **a bass's**, a phrase at a time by octaves (`arrange::bass::stage`, its
///   owner instruction 124: a low 808 line plays at its own pitch on the
///   5-string and an octave up on the 4-string), never a note lost;
/// - **a guitar's Melody or Counter** the same way (`arrange::guitar::stage`'s
///   line, its FR-057: folded by octave only).
///
/// The arrangement is then `Playable` (rule 6), because its notes are no
/// longer exactly as written. ⚠ **A guitar's Chords stay as written**: the
/// shape table's voicing (FR-057's) would put the hands on notes the track
/// does not play; a chord tone off the neck is the plan's `unreachable`.
fn on_the_neck(arrangement: &mut Arrangement, assignment: &PartAssignment) {
    if assignment.plays(PartKind::Chords) {
        return;
    }
    arrangement.voicing = Voicing::Playable;
    if assignment.instrument.is_bass() {
        arrange::bass::stage(arrangement, assignment, &[]);
    } else {
        arrange::guitar::stage(arrangement, &[], assignment, &[]);
    }
}

impl Stand {
    /// As the page's `StageInstrument` spells it (`src/stage/input.ts`), with
    /// how it plays the track (`src/score/lib/bridge-types.ts`' `StageStand`).
    fn to_json(self, playing: Playing) -> Value {
        match self {
            Self::Piano(model) => json!({ "kind": "piano", "piano": piano_id(model) }),
            // ⛔ The card `Stage.setGuitar` stands — Handscore's `instruments_list`
            // card, the three fields the stage reads: the instrument, its neck
            // on these strings (`pluckBass5`, the muted guitar on the electric's,
            // the rock two on `rock`), and the neck it is played on.
            Self::Fretted(instrument) => {
                let spec = instrument.spec_strung(playing.strings);
                json!({
                    "kind": "guitar",
                    "card": { "asset": instrument.asset(), "model": spec.model, "fretted": spec.fretted },
                    "plays": playing.part,
                    "strings": playing.strings,
                })
            }
            // ⛔ The pads' layout as the finger planner read it: the note each pad
            // plays from the bottom-left, which the page colours each pad by
            // (`pads/lights.ts`' `pieceOf`) and plays a pressed pad as.
            Self::Pads => json!({ "kind": "pads", "notes": playing.pads.0.notes() }),
            // ⚠ The hand the kit's plan was made for (TASK-376), so the page
            // mirrors the kit exactly when the plan is mirrored.
            Self::Kit => json!({ "kind": "kit", "leftHanded": playing.left_handed }),
            // ⛔ Phase M14.2: the model the page stands and its family.
            Self::Touch(instrument) => json!({
                "kind": "touch",
                "model": instrument.asset(),
                "family": instrument.spec().family,
            }),
        }
    }

    /// The notes it plays: a piano's keys — and a guitar's or a bass's, which
    /// [`on_the_neck`] moves a line onto — or every voice drums can be sent.
    pub(super) const fn keys(self) -> std::ops::RangeInclusive<u8> {
        match self {
            Self::Piano(_) | Self::Fretted(_) | Self::Touch(_) => PIANO,
            Self::Pads | Self::Kit => DRUM_NOTES,
        }
    }

    /// ⛔ **The most notes it plays of one track** (R1-5): Handscore's own
    /// bounds — [`MAX_NOTES`] a part (its editor's, and `Song::stage`'s), and
    /// [`MAX_DRUM_HITS`] the drums. Past it, [`follow`] plans nothing.
    const fn most(self) -> usize {
        match self {
            Self::Piano(_) | Self::Fretted(_) | Self::Touch(_) => MAX_NOTES,
            Self::Pads | Self::Kit => MAX_DRUM_HITS,
        }
    }
}

/// ⚠ The stage's own name for a piano (`src/stage/pianos/ids.ts`' `PIANOS`),
/// which is not the model's serde name: there `HonkyTonk` is `honkytonk`.
const fn piano_id(model: PianoModel) -> &'static str {
    match model {
        PianoModel::Grand => "grand",
        PianoModel::Acoustic => "acoustic",
        PianoModel::Upright => "upright",
        PianoModel::HonkyTonk => "honkytonk",
        PianoModel::Synth => "synth",
        PianoModel::ElectricPiano => "epiano",
        PianoModel::Wurlitzer => "wurlitzer",
        PianoModel::Organ => "organ",
        PianoModel::ChurchOrgan => "churchorgan",
        PianoModel::Harmonium => "harmonium",
        PianoModel::Harpsichord => "harpsichord",
        PianoModel::Clavinet => "clavinet",
        PianoModel::Celesta => "celesta",
        PianoModel::ToyPiano => "toypiano",
    }
}

/// What the page asks: the track, the revision of it the page holds, and what
/// the stage's header chose for it — the instrument (TASK-373 to TASK-376, by
/// its asset id, or `pads` or `kit`), what a guitar plays it as (TASK-374), a
/// bass guitar's strings (TASK-375), a drummer's hand (TASK-376) and the pad
/// controller (TASK-380C). ⚠ A part, a layout or fingers the score crate does
/// not name fails here, by their own serde names: refused, never guessed.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Follow {
    track_id: String,
    #[serde(default)]
    known: Option<String>,
    #[serde(default)]
    instrument: Option<String>,
    #[serde(default)]
    plays: Option<PartKind>,
    #[serde(default)]
    strings: Option<u8>,
    #[serde(default)]
    left_handed: Option<bool>,
    /// ⛔ TASK-380C: the pad controller's layout (`default`, `performance`).
    #[serde(default)]
    pad_layout: Option<Layout>,
    /// ⛔ TASK-380C: its fingers (`one-index` … `full`).
    #[serde(default)]
    pad_fingers: Option<PadFingers>,
    /// ⛔ TASK-437J: the tracks the header's *Follow* ticks ([`band_of`]). Absent, the one
    /// track's song, as before.
    #[serde(default)]
    tracks: Option<Vec<String>>,
}

/// ⛔ The most track ids `tracks` may name — a bound on what one question makes the bridge read.
/// ⚠ Not near the four the stage plays: *All* names every MIDI track (`follow.ts`), so it is
/// `sheets_get`'s own, the project's 200 tracks (FR-013) four times over. ▶ R1-2 (488.2): it was
/// 256, and a project past that many MIDI tracks was refused outright, the stage dead.
const MOST_TICKED: usize = 1_024;

/// ⛔ `tracks` as ids — every one a track id, at most [`MOST_TICKED`], ⚠ else refused.
fn ticked_tracks(asked: Option<&[String]>) -> Result<Vec<TrackId>, ()> {
    let Some(asked) = asked else {
        return Ok(Vec::new());
    };
    if asked.len() > MOST_TICKED {
        return Err(());
    }
    asked
        .iter()
        .map(|id| TrackId::parse(id).ok_or(()))
        .collect()
}

/// One track of the band and its notes.
type Member<'p> = (&'p Track, Vec<Placed>);

/// ⛔⛔ **THE OTHER TRACKS THAT PLAY WITH THE LEAD — TASK-437J** (the owner: *"select all 4 at
/// the same time, melody/chords/bassline/counter to play altogether for the piano"*): the
/// melodic MIDI tracks `ticked` names besides `lead`, in the arrangement's order, each with its
/// notes on the piano's keys — ⚠ the empty ones left out, and as many as the four parts hold
/// beside the lead (rule 1: a fifth track is not on stage) — ⛔ all four when the lead plays
/// nothing (`lead_plays`, R1-1: an empty lead is no part, [`band_song`]). ⛔ A drum track is never
/// one ([`drums_stand`]: its pitches are voices, not keys).
fn band_of<'p>(
    project: &'p Project,
    lead: &Track,
    lead_plays: bool,
    ticked: &[TrackId],
) -> Vec<Member<'p>> {
    project
        .tracks()
        .into_iter()
        .filter(|track| {
            track.id != lead.id
                && track.kind == TrackKind::Midi
                && ticked.contains(&track.id)
                && drums_stand(track, None).is_none()
        })
        .map(|track| (track, notes_on(project, track, &PIANO)))
        .filter(|(_, notes)| !notes.is_empty())
        .take(KINDS.len() - usize::from(lead_plays))
        .collect()
}

/// ⛔ **The part a track's name says it is**, if it says one: the producer's own word for it
/// (and MIDI Master's, whose drags name each track for its part). ⚠ The counter first, so a
/// *counter melody* is not the Melody; English words, as the factory's and MIDI Master's names are.
fn named_part(name: &str) -> Option<PartKind> {
    let name = name.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|word| name.contains(word));
    if says(&["counter", "harmony"]) {
        Some(PartKind::Counter)
    } else if says(&["bass", "808", "sub"]) {
        Some(PartKind::Bass)
    } else if says(&["chord", "keys", "pad", "stab"]) {
        Some(PartKind::Chords)
    } else if says(&["melody", "lead", "vocal", "vox", "topline", "hook"]) {
        Some(PartKind::Melody)
    } else {
        None
    }
}

/// A track's middle: the mean of its pitches (0 for none).
fn middle_of(notes: &[Placed]) -> f64 {
    if notes.is_empty() {
        return 0.0;
    }
    notes
        .iter()
        .map(|&(_, _, pitch, _)| f64::from(pitch))
        .sum::<f64>()
        / notes.len() as f64
}

/// Middle C: a lone track left to place goes to the Bass below it, the Melody from it.
const MIDDLE_C: f64 = 60.0;

/// ⛔⛔ **EACH TRACK'S PART — TASK-437J**: by its name first ([`named_part`]), else by where it
/// sits — a track that strikes chords the Chords ([`chords_or_line`]), then the lowest the Bass
/// and the highest the Melody, the rest the Counter — one of each part, so a slot taken passes the
/// track to the next free one. ⚠ In the order given, so the answer never depends on anything else.
fn parts_of(band: &[Member<'_>]) -> Vec<PartKind> {
    let mut kinds: Vec<Option<PartKind>> = vec![None; band.len()];
    let taken = |kinds: &[Option<PartKind>], kind: PartKind| kinds.contains(&Some(kind));
    for (at, (track, _)) in band.iter().enumerate() {
        if let Some(kind) = named_part(&track.name).filter(|&kind| !taken(&kinds, kind)) {
            kinds[at] = Some(kind);
        }
    }
    for (at, (_, notes)) in band.iter().enumerate() {
        if kinds[at].is_none()
            && !taken(&kinds, PartKind::Chords)
            && chords_or_line(notes) == PartKind::Chords
        {
            kinds[at] = Some(PartKind::Chords);
        }
    }
    // Where a low track looks for a free part, and a high one.
    const LOW: [PartKind; 4] = [
        PartKind::Bass,
        PartKind::Counter,
        PartKind::Chords,
        PartKind::Melody,
    ];
    const HIGH: [PartKind; 4] = [
        PartKind::Melody,
        PartKind::Counter,
        PartKind::Chords,
        PartKind::Bass,
    ];
    let middles: Vec<f64> = band.iter().map(|(_, notes)| middle_of(notes)).collect();
    let mut rest: Vec<usize> = (0..band.len()).filter(|&at| kinds[at].is_none()).collect();
    // ⚠ Stable: tracks of one middle keep the order given.
    rest.sort_by(|&a, &b| middles[a].total_cmp(&middles[b]));
    // The lowest left takes the Bass while it is free, else the highest left the Melody; a lone
    // track left goes by which side of Middle C it sits.
    loop {
        let (at, wants) = match rest[..] {
            [] => break,
            [only] if middles[only] < MIDDLE_C => (only, LOW),
            [only] => (only, HIGH),
            [lowest, ..] if !taken(&kinds, PartKind::Bass) => (lowest, LOW),
            [.., highest] => (highest, HIGH),
        };
        rest.retain(|&other| other != at);
        kinds[at] = wants.into_iter().find(|&kind| !taken(&kinds, kind));
    }
    // ⚠ Never None: four tracks at most, and four parts.
    kinds
        .into_iter()
        .map(|kind| kind.unwrap_or(PartKind::Counter))
        .collect()
}

/// ⛔⛔ **THE BAND AS ONE SONG — TASK-437J**: `lead` and the ticked tracks beside it, each a part
/// ([`parts_of`]) in the sheet's order, in a song from the first bar to the last note's of any
/// (rule 4), named `id`. ⛔ Refused before anything is planned when any part is past the stage's
/// bound (R1-5: [`MAX_NOTES`] a part) — the most a part holds is what is said.
///
/// ⛔ **A lead that plays nothing is no part** — R1-1 (488.2), as an empty ticked track is none
/// ([`band_of`]). ▶ A track just made is empty, and selected it leads: as a part it held one of
/// the four slots, and [`parts_of`] gave it the Chords (an empty track "strikes" Handscore's
/// default) or the Bass (its pitchless middle the lowest), so the track that plays one was slotted
/// elsewhere, its hands leaning the other way.
fn band_song(
    project: &Project,
    lead: Member<'_>,
    others: Vec<Member<'_>>,
    id: u64,
) -> Result<Arrangement, TooMany> {
    let band: Vec<Member<'_>> = std::iter::once(lead)
        .filter(|(_, notes)| !notes.is_empty())
        .chain(others)
        .collect();
    if let Some(notes) = band
        .iter()
        .map(|(_, notes)| notes.len())
        .max()
        .filter(|&notes| notes > MAX_NOTES)
    {
        return Err(TooMany {
            notes,
            most: MAX_NOTES,
        });
    }
    let kinds = parts_of(&band);
    let span = span_of(project, band.iter().flat_map(|(_, notes)| notes));
    let mut parts: Vec<Part> = band
        .into_iter()
        .zip(kinds)
        .map(|((track, notes), kind)| part_of(track, kind, notes, span.ticks))
        .collect();
    parts.sort_by_key(|part| KINDS.iter().position(|&kind| kind == part.kind));
    Ok(arrangement_of(project, id, &span, parts, None))
}

/// The pad controller and the studio kit, as the page asks for them.
const PADS: &str = "pads";
const KIT: &str = "kit";

/// ⛔ What the page chose to stand: an instrument by its asset id
/// (`InstrumentId::asset`, the stage's own: `honkytonk`, `slapBass`), the pad
/// controller (`pads`) or the kit (`kit`) — or `None` for the track's own. ⚠ A
/// name the stage has no stand for is refused (`Err`), never guessed: `rock`
/// and `pluckBass5` are models, not instruments.
fn chosen_instrument(asked: Option<&str>) -> Result<Option<Chosen>, ()> {
    asked.map_or(Ok(None), |name| match name {
        PADS => Ok(Some(Chosen::Pads)),
        KIT => Ok(Some(Chosen::Kit)),
        _ => InstrumentId::from_asset(name)
            .map(|id| Some(Chosen::Instrument(id)))
            .ok_or(()),
    })
}

/// ⛔ What the page asked a guitar to play the track as, or `None` for the
/// stage's own reading — one of the parts a guitar plays
/// (`InstrumentId::parts`), ⚠ the rest (the Bass) refused.
fn chosen_part(asked: Option<PartKind>) -> Result<Option<PartKind>, ()> {
    match asked {
        Some(part) if !InstrumentId::Guitar.parts().contains(&part) => Err(()),
        asked => Ok(asked),
    }
}

/// ⛔ The strings the page asked of a bass guitar — four (Handscore's default,
/// and absent) or five (`InstrumentId::string_choices`), ⚠ the rest refused.
fn chosen_strings(asked: Option<u8>) -> Result<u8, ()> {
    let choices = InstrumentId::PluckBass.string_choices();
    match asked {
        None => Ok(choices[0]),
        Some(strings) if choices.contains(&strings) => Ok(strings),
        Some(_) => Err(()),
    }
}

/// ⛔⛔ **`stage_get { trackId, known?, instrument?, plays?, strings?,
/// leftHanded?, padLayout?, padFingers?, tracks? }` — the song the stage plays for one
/// MIDI track** (see the module note) — ⛔ **and, on a piano, for the tracks ticked
/// with it** (TASK-437J, `tracks`: [`band_of`], [`band_song`]): each a part, the hands
/// planned over them all, so the bassline and the chords lean left and the melody and
/// the counter right (`hands::split::LEAN`).
///
/// Answers `{ revision, song }`: `song` is `{ arrangement, handPlan, stand }`,
/// and `revision` its id — ⛔ **`song` is `null` when `known` is already that
/// revision**, so the page, which asks again whenever the session's serial
/// moves (a fader frame moves it), is answered by name and nothing is planned
/// twice. ⚠ A track that is not a MIDI track — audio, a group, one the
/// project does not have — is `{ revision: null, song: null }`: nothing to
/// follow, and the page asks for one. An empty MIDI track IS one: its
/// instrument stands, at rest. ⛔ A track past the stage's bound
/// ([`Stand::most`], R1-5) is `{ revision, song: null, tooMany: { notes,
/// most } }`: nothing planned, and the page says why.
pub(super) fn follow(reading: &Reading<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    let refused = || BridgeError::bad_args("stage_get");
    let asked = args
        .and_then(|args| Follow::deserialize(args).ok())
        .ok_or_else(refused)?;
    let id = TrackId::parse(&asked.track_id).ok_or_else(refused)?;
    let chosen = chosen_instrument(asked.instrument.as_deref()).map_err(|()| refused())?;
    let plays = chosen_part(asked.plays).map_err(|()| refused())?;
    let strings = chosen_strings(asked.strings).map_err(|()| refused())?;
    let ticked = ticked_tracks(asked.tracks.as_deref()).map_err(|()| refused())?;
    let pads = pad_controller(asked.pad_layout, asked.pad_fingers);
    let project = reading.session.project();
    let Some(track) = project
        .track(id)
        .filter(|track| track.kind == TrackKind::Midi)
    else {
        return Ok(json!({ "revision": null, "song": null }));
    };
    let stand = stand_of(track, chosen);
    let notes = notes_on(project, track, &stand.keys());
    let player = Asked {
        plays,
        strings,
        left_handed: asked.left_handed.unwrap_or(false),
        pads,
    };
    let playing = playing(stand, player, &notes);
    // ⛔ TASK-437J: on a piano, the other tracks ticked play with this one — a neck plays its one
    // part (its *Plays*, Handscore's FR-063), and the drums are the drums alone.
    let band = match stand {
        Stand::Piano(_) => band_of(project, track, !notes.is_empty(), &ticked),
        Stand::Fretted(_) | Stand::Pads | Stand::Kit | Stand::Touch(_) => Vec::new(),
    };
    // ⛔⛔ Step 4: the tags its notes are played under — the stand follows the notes played —
    // the followed track's and each band member's; in the revision too, as the sheet's are.
    let mut tags = tags_on(project, track, &stand.keys());
    for (member, _) in &band {
        tags.extend(tags_on(project, member, &(0..=127)));
    }
    let revision = {
        let mut hash = DefaultHasher::new();
        (
            revision_of(project, track, (stand, playing), &notes, &band),
            &tags,
        )
            .hash(&mut hash);
        hash.finish()
    };
    let named = revision.to_string();
    if asked.known.as_deref() == Some(named.as_str()) {
        return Ok(json!({ "revision": named, "song": null }));
    }
    // ⛔⛔ R1-5 (the M3 review): past the stage's bound, nothing planned
    // ([`song_of`]). Named like a song, so the page holds it.
    let song = if band.is_empty() {
        song_of(project, track, stand, playing.part, notes, revision)
    } else {
        band_song(project, (track, notes), band, revision)
    };
    let mut arrangement = match song {
        Ok(arrangement) => arrangement,
        Err(too_many) => {
            return Ok(json!({ "revision": named, "song": null, "tooMany": too_many }));
        }
    };
    let hand_plan = match stand {
        Stand::Piano(model) => keyboard_plan(&mut arrangement, InstrumentId::Piano(model)),
        // ⛔ The fretting and the picking hand, by the fretted planner.
        Stand::Fretted(instrument) => fretted_plan(&mut arrangement, instrument, playing),
        // ⛔ Phase M14.2: a touched family, by its family's planner.
        Stand::Touch(instrument) => touch_plan(&mut arrangement, instrument),
        // ⛔ The finger-drummer, by the pads' finger planner (PRD FR-139): every
        // hit a pad, a hand and a finger, on the controller's layout (TASK-376).
        Stand::Pads => {
            let (layout, fingers) = playing.pads;
            let given = std::collections::BTreeMap::new();
            hands::plan_pads(
                &arrangement,
                InstrumentId::default(),
                layout,
                fingers,
                &given,
            )
        }
        // ⛔ The kit's drummer, by the kit's own planner (PRD FR-149): every hit a
        // limb and a stroke — ⛔ mirrored for a left-handed drummer (TASK-376).
        Stand::Kit => {
            let options = KitOptions {
                left_handed: playing.left_handed,
                ..KitOptions::default()
            };
            HandPlan {
                kit: Some(hands::plan_kit(&arrangement, &options)),
                ..HandPlan::new(revision, InstrumentId::default())
            }
        }
    };
    Ok(json!({
        "revision": named,
        "song": {
            "arrangement": arrangement,
            "handPlan": hand_plan,
            "stand": stand.to_json(playing),
            "tags": tags,
        },
    }))
}

/// ⛔ **The followed song's id: what its plan is made from, and nothing
/// else** — the track, what stands and how it plays it, its notes, its mute
/// and solo and name, the opening tempo, the metre and the key. ⚠ Not the
/// session's serial, which a fader frame moves: a fader is not a new song. So
/// the same song is the same id, and the page keeps the one it has (`known`).
///
/// ⚠ `DefaultHasher::new()` is SipHash with fixed keys: the same input is the
/// same id within a build, which is all the page compares it within.
fn revision_of(
    project: &Project,
    track: &Track,
    stand: (Stand, Playing),
    notes: &[Placed],
    band: &[Member<'_>],
) -> u64 {
    // ⛔ The pads are planned on the controller's layout and fingers (TASK-380C):
    // they ride in `Playing`, hashed with the stand, so another layout is
    // another song.
    let mut hash = revision_hasher(project, track, stand, notes);
    (track.muted, track.soloed).hash(&mut hash);
    // ⛔ TASK-437J: each track playing with it, what its part is made from — its notes, its name
    // (which slots it), its mute and solo. ⚠ Nothing added for none, so one track's song keeps
    // its id.
    for (other, notes) in band {
        (other.id, notes, &other.name, other.muted, other.soloed).hash(&mut hash);
    }
    hash.finish()
}

/// ⛔⛔ **THE ONE REVISION HASHER** — what every plan of one track is made from,
/// `stage_get`'s ([`revision_of`]) and `sheets_get`'s alike: the track, how it
/// is read (`reading`), its notes, its name, and the opening tempo, metre and
/// key the plan reads. Each caller adds what only its answer prints (the
/// stage its mute and solo, a sheet its words) and finishes it. ⚠ So an input
/// the plan comes to read is added here once, and neither answer goes stale
/// while the other moves.
pub(super) fn revision_hasher(
    project: &Project,
    track: &Track,
    reading: impl Hash,
    notes: &[Placed],
) -> DefaultHasher {
    let mut hash = DefaultHasher::new();
    track.id.hash(&mut hash);
    reading.hash(&mut hash);
    notes.hash(&mut hash);
    track.name.hash(&mut hash);
    bpm_of(project.tempo()).to_bits().hash(&mut hash);
    let signature = signature_at(0, project.time_sig_map());
    (signature.numerator, signature.denominator).hash(&mut hash);
    let scale = project.settings().scale;
    (scale.root, scale.kind as u8).hash(&mut hash);
    hash
}

/// `notes` as the stage's notes: those starting inside the `song` ticks, each
/// at least a tick long, its velocity a MIDI one. ⚠ Numbered afterwards
/// ([`number`]), across every part.
fn played(notes: Vec<Placed>, song: u32) -> Vec<PlayedNote> {
    notes
        .into_iter()
        .filter(|&(on, ..)| on < u64::from(song))
        .map(|(on, off, pitch, velocity)| {
            PlayedNote::new(
                0,
                u32::try_from(on).unwrap_or(u32::MAX),
                u32::try_from(off.saturating_sub(on).max(1)).unwrap_or(u32::MAX),
                pitch,
                velocity.clamp(1, 127),
            )
        })
        .collect()
}

/// A track's fader as a part's gain knob.
fn level_of(track: &Track) -> f32 {
    if track.gain_db.is_finite() {
        track.gain_db.clamp(LEVEL_MIN, LEVEL_MAX)
    } else {
        0.0
    }
}

/// A track's pan as a part's.
fn pan_of(track: &Track) -> f32 {
    if track.pan.is_finite() {
        track.pan.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// The opening tempo, inside Handscore's range.
#[allow(clippy::cast_possible_truncation)] // ⚠ held to 20–999 first, which f32 holds exactly enough
fn bpm_of(tempo: f64) -> f32 {
    if tempo.is_finite() {
        tempo.clamp(f64::from(BPM_MIN), f64::from(BPM_MAX)) as f32
    } else {
        120.0
    }
}

/// Every note the track's clips play, as `(on, off, pitch, velocity)` in project
/// ticks: inside `keys`, sorted by `(on, pitch)`, one a pitch a moment.
pub(super) fn notes_on(
    project: &Project,
    track: &Track,
    keys: &std::ops::RangeInclusive<u8>,
) -> Vec<Placed> {
    let mut notes: Vec<Placed> = project
        .clips_on(track.id)
        .into_iter()
        .flat_map(|clip| placed_notes(project, clip))
        .filter(|placed| keys.contains(&placed.pitch))
        .map(|placed| {
            (
                placed.on_tick,
                placed.off_tick,
                placed.pitch,
                placed.note.velocity,
            )
        })
        .collect();
    notes.sort_by_key(|&(on, _, pitch, _)| (on, pitch));
    notes.dedup_by_key(|&mut (on, _, pitch, _)| (on, pitch));
    notes
}

/// ⛔⛔ **Each note the track's clips play, as `(on, pitch, tag)`** — [`notes_on`]'s notes in its
/// order, one a pitch a moment, each with [`wavelyne_audio::notes::note_tag`] of its clip and its
/// note: the tag the worker plays it under. What the Sheets reader matches the engine's report
/// to (step 4: it follows the notes played, never a tick; Avid US 7,790,975 B2).
pub(crate) fn tags_on(
    project: &Project,
    track: &Track,
    keys: &std::ops::RangeInclusive<u8>,
) -> Vec<(u64, u8, u64)> {
    let mut tags: Vec<(u64, u8, u64)> = project
        .clips_on(track.id)
        .into_iter()
        .flat_map(|clip| {
            placed_notes(project, clip).map(move |placed| {
                let tag = wavelyne_audio::notes::note_tag(
                    &clip.id.to_bytes(),
                    &placed.note.id.to_bytes(),
                );
                (placed.on_tick, placed.pitch, tag)
            })
        })
        .filter(|(_, pitch, _)| keys.contains(pitch))
        .collect();
    tags.sort_by_key(|&(on, pitch, _)| (on, pitch));
    tags.dedup_by_key(|&mut (on, pitch, _)| (on, pitch));
    tags
}

/// ⛔⛔ **A TRACK'S NOTES AS ITS SHEET READS AND NUMBERS THEM** — what it is
/// read as ([`stand_of`], nothing chosen), its notes inside those keys
/// ([`notes_on`]), in its song (rule 4) and numbered from 0 as [`number`]
/// numbers the one part or the drums. ⚠ The Lyric Lane's checks read this, so
/// the lane and `sheets_get` count — and number — one track's notes alike.
pub(super) fn numbered_notes(project: &Project, track: &Track) -> Vec<PlayedNote> {
    let notes = notes_on(project, track, &stand_of(track, None).keys());
    let span = span_of(project, notes.iter());
    let mut notes = played(notes, span.ticks);
    for (id, note) in notes.iter_mut().enumerate() {
        note.id = u32::try_from(id).unwrap_or(u32::MAX);
    }
    notes
}

/// ⛔ **Whether the track's clips play any note inside `keys`** — [`notes_on`]'s
/// question, stopped at the first note: nothing collected, nothing sorted.
pub(super) fn holds_a_note(
    project: &Project,
    track: &Track,
    keys: &std::ops::RangeInclusive<u8>,
) -> bool {
    project
        .clips_on(track.id)
        .into_iter()
        .any(|clip| placed_notes(project, clip).any(|placed| keys.contains(&placed.pitch)))
}

/// ⛔ **The project's scale as the shared engine's** (`engine::pattern::Scale`,
/// which `src/bindings/score.ts` spells `natural_minor` …). ⚠ Wavelyne's
/// natural minor is the engine's `NaturalMinor`, and its blues — the minor
/// pentatonic with the flattened fifth — the engine's `Blues`.
pub(super) const fn scale_of(kind: ScaleKind) -> Scale {
    match kind {
        ScaleKind::Major => Scale::Major,
        ScaleKind::Minor => Scale::NaturalMinor,
        ScaleKind::HarmonicMinor => Scale::HarmonicMinor,
        ScaleKind::MelodicMinor => Scale::MelodicMinor,
        ScaleKind::Dorian => Scale::Dorian,
        ScaleKind::Phrygian => Scale::Phrygian,
        ScaleKind::Lydian => Scale::Lydian,
        ScaleKind::Mixolydian => Scale::Mixolydian,
        ScaleKind::Locrian => Scale::Locrian,
        ScaleKind::PentatonicMajor => Scale::MajorPentatonic,
        ScaleKind::PentatonicMinor => Scale::MinorPentatonic,
        ScaleKind::Blues => Scale::Blues,
        ScaleKind::Chromatic => Scale::Chromatic,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ The rock guitars read the Wavelyne Guitar Amp's Model by its place — Crunch
    /// first, High Gain second ([`through_the_amp`]) — so a choice renamed or
    /// moved there is the Overdriven and the Distortion Guitar decided again
    /// here, by name.
    #[test]
    fn the_guitar_amps_model_is_crunch_then_high_gain() {
        let spec =
            wavelyne_dsp::registry::find(GUITAR_AMP).expect("the Wavelyne Guitar Amp is stock");
        let model = spec
            .params
            .iter()
            .find(|param| param.id == AMP_MODEL)
            .expect("the Wavelyne Guitar Amp has a Model");
        // ⚠ TASK-648 put the amp suite's twenty-five heads after them; these two keep their
        // places, and a head (any index past them) reads as the driven guitar, as High Gain.
        assert_eq!(&model.choices[..2], ["Crunch", "High Gain"]);
        assert!(model.default < 0.5, "a new amp is the Crunch");
    }

    /// ⛔⛔ **An exercise moves into the instrument on the stage** (Phase M14.2, TASK-961): a
    /// course's exercises are written for its family's first instrument; on another of the
    /// family, each phrase moves by whole octaves onto that instrument's own range, as a
    /// shorter keyboard's does (TASK-951), so no note is left unplayed. Only the stage's copy
    /// moves: the sound is the track's.
    #[test]
    fn a_phrase_above_the_cello_moves_onto_it_and_every_note_is_played() {
        use wavelyne_score::model::StrungModel;
        let cello = InstrumentId::Strung(StrungModel::Cello);
        let (low, high) = wavelyne_score::touch::range_of(cello);
        // A violin exercise's phrase an octave and more over the cello's top.
        let pitches = [high + 13, high + 15, high + 17, high + 15];
        let notes: Vec<PlayedNote> = pitches
            .iter()
            .enumerate()
            .map(|(i, &p)| PlayedNote::new(i as u32 + 1, i as u32 * 480, 480, p, 100))
            .collect();
        let mut arrangement = Arrangement {
            id: 0,
            origin: Origin::Hand,
            bpm: 120.0,
            time_sig: (4, 4),
            key_root: 0,
            scale: Scale::Major,
            bars: 1,
            ppq: 480,
            voicing: Voicing::Raw,
            parts: vec![Part::new(PartKind::Melody, notes)],
            loop_ticks: 1920,
            lyrics: Vec::new(),
            drums: None,
        };
        let plan = touch_plan(&mut arrangement, cello);
        let moved: Vec<u8> = arrangement.parts[0].notes.iter().map(|n| n.pitch).collect();
        assert!(
            moved.iter().all(|&p| (low..=high).contains(&p)),
            "the phrase stayed off the cello: {moved:?} against {low}..={high}"
        );
        // ⚠ Moved together, by whole octaves: the phrase keeps its shape.
        assert!(moved.iter().zip(pitches).all(|(&m, p)| (p - m) % 12 == 0));
        let played: std::collections::BTreeSet<u32> =
            plan.touches.iter().map(|t| t.note_id).collect();
        assert_eq!(
            played.len(),
            pitches.len(),
            "a note of the phrase went unplayed"
        );
    }

    /// `(on, pitch)` a quarter long, as [`notes_on`] reads them.
    fn struck(notes: &[(u64, u8)]) -> Vec<Placed> {
        notes
            .iter()
            .map(|&(on, pitch)| (on, on + 960, pitch, 100))
            .collect()
    }

    /// ⛔ TASK-374's reading of a track nobody said how to play.
    #[test]
    fn a_track_striking_chords_is_the_chords_and_one_note_at_a_time_a_line() {
        // A power chord is a chord; a strum spread over 40 ticks is one moment.
        let fifths = struck(&[(0, 40), (0, 47), (960, 45), (960, 52)]);
        assert_eq!(chords_or_line(&fifths), PartKind::Chords);
        let strummed = struck(&[(0, 40), (12, 47), (25, 52), (40, 55)]);
        assert_eq!(chords_or_line(&strummed), PartKind::Chords);
        // A line with one double stop in four moments is a line.
        let line = struck(&[(0, 57), (480, 59), (960, 61), (1440, 62), (1440, 66)]);
        assert_eq!(chords_or_line(&line), PartKind::Melody);
        // Half its moments chords: the Chords.
        let half = struck(&[(0, 57), (960, 52), (960, 57)]);
        assert_eq!(chords_or_line(&half), PartKind::Chords);
        // ⚠ Nothing yet: Handscore's guitar's own default.
        assert_eq!(chords_or_line(&[]), PartKind::Chords);
    }
}
