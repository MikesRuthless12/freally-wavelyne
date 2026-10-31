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

use wavelyne_project::project::{Project, ScaleKind};
use wavelyne_project::timeline::{signature_at, ticks_per_bar};
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_score::drums::SONG_MACHINE;
use wavelyne_score::model::{
    Arrangement, Drums, Origin, Part, PartKind, PlayedNote, Scale, Voicing, BPM_MAX, BPM_MIN,
    LEVEL_MAX, LEVEL_MIN, PIANO_HIGH, PIANO_LOW, PPQ,
};
use wavelyne_score::parts::number;
use wavelyne_score::song::MAX_BARS;
use serde_json::{json, Value};

use super::registry::Reading;
use super::wire::{no_args, BridgeError};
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
type Placed = (u64, u64, u8, u8);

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
    let ppq = project.ppq();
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

    let signature = signature_at(0, project.time_sig_map());
    let bar = ticks_per_bar(signature, ppq);
    let last = tracks
        .iter()
        .chain(kit.iter())
        .flat_map(|(_, notes)| {
            notes
                .iter()
                .map(|&(on, off, _, _)| off.max(on.saturating_add(1)))
        })
        .max()
        .unwrap_or(1);
    let bars = last.div_ceil(bar).clamp(1, u64::from(MAX_BARS));
    let song = u32::try_from(bars * bar).unwrap_or(u32::MAX);

    let mut part_tracks = Vec::with_capacity(tracks.len());
    let parts = tracks
        .into_iter()
        .zip(KINDS)
        .map(|((track, notes), kind)| {
            part_tracks.push(track);
            let mut part = Part::new(kind, played(notes, song));
            part.muted = track.muted;
            part.solo = track.soloed;
            part.label = Some(track.name.clone());
            part.level = level_of(track);
            part.pan = pan_of(track);
            part
        })
        .collect();
    let drum_track = kit.as_ref().map(|(track, _)| *track);
    let drums = kit.map(|(track, hits)| Drums {
        notes: played(hits, song),
        machine: SONG_MACHINE,
        muted: track.muted,
        solo: track.soloed,
        level: level_of(track),
        pan: pan_of(track),
        ..Drums::default()
    });

    let settings = project.settings();
    let mut arrangement = Arrangement {
        id: serial,
        origin: Origin::Hand,
        bpm: bpm_of(project.tempo()),
        time_sig: (signature.numerator.max(1), signature.denominator.max(1)),
        key_root: settings.scale.root % 12,
        scale: scale_of(settings.scale.kind),
        bars: u16::try_from(bars).unwrap_or(u16::MAX),
        ppq: PPQ,
        voicing: Voicing::Raw,
        parts,
        loop_ticks: song,
        // ⚠ None: the Lyric Lane is Wavelyne's, and lyrics under the notes are M4's.
        lyrics: Vec::new(),
        drums,
    };
    // ⛔ Every note numbered once, across the parts and then the drums.
    number(&mut arrangement);
    Some(Stage {
        arrangement,
        part_tracks,
        drum_track,
    })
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
fn notes_on(project: &Project, track: &Track, keys: &std::ops::RangeInclusive<u8>) -> Vec<Placed> {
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

/// ⛔ **The project's scale as the shared engine's** (`engine::pattern::Scale`,
/// which `src/bindings/score.ts` spells `natural_minor` …). ⚠ Wavelyne's
/// natural minor is the engine's `NaturalMinor`, and its blues — the minor
/// pentatonic with the flattened fifth — the engine's `Blues`.
const fn scale_of(kind: ScaleKind) -> Scale {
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
