//! ⛔⛔ **`sheets_get`: ANY MIDI TRACK AS ITS SHEET READS IT** — Phase M4,
//! TASK-391, TASK-392 (PRD FR-105, FR-106, § 8.11).
//!
//! The sheets engrave on the page (`src/sheets/`, VexFlow); this answers what
//! they are engraved from, read from the project and nothing else. A sheet is
//! **read only** (owner, 2026-11-02, TASK-390): a view of its track, so this
//! is a [`super::registry::Kind::Read`] and plans nothing it does not send.
//!
//! # What it answers
//!
//! **The song's maps, once** (`song`), for every sheet of the project:
//!
//! - **the whole tempo map, the whole time-signature map** — ⛔ never the
//!   opening metre alone, as Handscore's one-metre song was: a sheet changes
//!   its time signature where the map changes it;
//! - **the key map**: ⚠ Wavelyne's project has ONE scale (FR-021, the piano
//!   roll's), so the map is one mark at tick 0 today; it is sent as a map so
//!   the page engraves a key change the day the project holds one;
//! - **the markers**, which are the arrangement's sections (`grade.rs`' rule 2:
//!   *"the sections are the project's markers"* — Song Mode's whole-song drop
//!   lands its sections as markers): the page opens a rehearsal mark at the
//!   bar line nearest each, by that rule;
//! - the project's name, the sheets' title.
//!
//! **Each MIDI track's sheet** (`tracks`): ⛔ every MIDI track that holds a
//! note, in the arrangement's order, with no cap but each track's own bound
//! (owner, 2026-11-02) — or those `trackIds` names, empty or not:
//!
//! - its notes **where its clips play them** (`clipwindow::placed_notes`, the
//!   one answer: a muted clip plays nothing, a trim hides what it cut), read by
//!   `stage.rs`' own `notes_on` — the piano's keys for a melodic track, every
//!   voice for a drum track — numbered from 0 as `stage_get` numbers them, so
//!   the same track's note has the same id on the stage and on its sheet;
//! - **what it is** by the stage's one rule ([`stand_of`], nothing chosen): a
//!   drum track (flagged a kit, or the drum machine's) is the drums; a factory
//!   guitar or bass is fretted, with its neck (`fretted`) and the strings it
//!   stands on; anything else is keys;
//! - ⛔ **a guitar's or a bass's fretting plan** (`wavelyne_score::frets`, by
//!   `hands::plan_for`) — the very plan the stage makes for it, its line moved
//!   onto the neck as the stage moves it (`stage.rs`' `on_the_neck`): so the
//!   TAB is the stage's, string for string and fret for fret, and `notes` are
//!   the notes as the neck plays them;
//! - ⛔ **a drum track's sticking** — the kit's own plan (`hands::plan_kit`):
//!   each hit's limb (R, L, RF, LF), its stroke and its marks. ⚠ Planned with
//!   the track's mute and solo set aside: a sheet is read whether it is heard
//!   or not, and the kit's planner plans nothing it does not hear;
//! - the chords it strikes, named for the key (`song::nashville::symbols`, the
//!   lessons' lead sheets' naming): a lead sheet's chord symbols;
//! - **its words: the Lyric Lane's sheet for it** — ⛔ the newest linked to it
//!   (`Project::lyrics_for`), the one the lane draws: a rewritten verse forks a
//!   new sheet and the old one stays for the takes cut against it, so the
//!   first would be words the producer replaced. The Lyric Lane is the one
//!   home of the words (owner, 2026-11-02), and the sheets show them under the
//!   notes.
//!
//! # ⛔ Sent once: the `revision` scheme, as `stage_get`'s
//!
//! Every track's answer is named by a `revision` — a hash of exactly what its
//! sheet is made from (its notes, what it is, its name, its lyrics, the opening
//! tempo, metre and key its plan reads) — and the song's maps by theirs. The
//! page sends back what it holds (`known`, `songKnown`); ⛔ **a track whose
//! revision the page holds is answered by name alone** (`sheet: null`) and
//! nothing of it is planned, so the page — which asks again whenever the
//! session's serial moves, a fader frame included — never pays twice for a
//! track that did not change. ⚠ The known check comes before anything is read
//! but the track's notes: how the stand plays them is a function of the stand
//! and the notes, both in the revision.
//!
//! ⛔⛔ **And an unchanged project is answered without a note read** (EFF#1):
//! every answer carries a `stamp` — a cheap fingerprint of everything a sheet
//! is made from (the session's clip revision, every MIDI track's id, stand,
//! name, drum map and words, the maps, and what was asked) — and the page
//! sends it back (`stampKnown`). While it is the same, each track the page
//! holds is answered by name alone, its notes never collected: a fader drag
//! moves the serial on every frame and changes no sheet.
//!
//! # ⛔⛔ Bounded, as the stage is (R1-5)
//!
//! A track past the stage's own bound — [`MAX_NOTES`] a melodic track,
//! [`MAX_DRUM_HITS`] a kit's hits ([`Stand::most`]'s) — is refused before
//! anything is planned (`stage::song_of`): `{ revision, sheet: null, tooMany:
//! { notes, most } }`, which the page says. ⛔ **The planning runs on the score command's own
//! thread** (`src-tauri/src/score.rs`: `async`, never the UI's, ⛔ never the
//! audio thread): the engine's callback never sees any of this.
//!
//! [`MAX_NOTES`]: wavelyne_score::edit::MAX_NOTES
//! [`MAX_DRUM_HITS`]: wavelyne_score::model::MAX_DRUM_HITS

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wavelyne_project::lyrics::LyricTrack;
use wavelyne_project::project::{Marker, Project, TempoMark, TimeSigMark};
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::TrackId;
use wavelyne_score::hands;
use wavelyne_score::model::{
    Arrangement, FretEvent, FrettedSpec, PartKind, PlayedNote, Scale, StrokeEvent,
};
use wavelyne_score::song::nashville;
use wavelyne_score::sticking::kit::{KitOptions, KitPlan};

use super::registry::Reading;
use super::stage::{
    fretted_plan, holds_a_note, notes_on, playing, revision_hasher, scale_of, song_of, stand_of,
    tags_on, Asked, Placed, Stand, TooMany,
};
use super::wire::BridgeError;
use crate::session::Session;

/// ⛔ The most tracks one question may name — a project's own bound
/// (`two_hundred_tracks.rs` holds two hundred) four times over. ⚠ A bound on
/// what the page sends, never on the project: absent, every MIDI track is read.
const MAX_ASKED: usize = 1_024;

/// What the page asks: which tracks (absent: every MIDI track), and what it
/// holds already — each track's revision, the song's, and the stamp.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Ask {
    #[serde(default)]
    track_ids: Option<Vec<String>>,
    #[serde(default)]
    known: BTreeMap<String, String>,
    #[serde(default)]
    song_known: Option<String>,
    #[serde(default)]
    stamp_known: Option<String>,
}

/// ⛔ **What `sheets_get` answers**, serialised once from these types — never
/// a tree of `json!` values built field by field and copied into another.
#[derive(Serialize)]
struct Answer<'p> {
    stamp: String,
    song: Song<'p>,
    tracks: Vec<TrackAnswer<'p>>,
}

/// The song's maps and their revision.
#[derive(Serialize)]
struct Song<'p> {
    revision: String,
    maps: Option<Maps<'p>>,
}

/// ⛔ **The song's maps** — the tempo, metre and key wherever they change, the
/// markers (its sections) and the title. ⚠ The key map is the project's one
/// scale at tick 0 (see the module note).
#[derive(Serialize)]
struct Maps<'p> {
    ppq: u32,
    title: &'p str,
    tempos: &'p [TempoMark],
    metres: &'p [TimeSigMark],
    keys: [KeyMark; 1],
    markers: &'p [Marker],
}

/// One mark of the key map.
#[derive(Serialize)]
struct KeyMark {
    tick: u64,
    root: u8,
    scale: Scale,
}

/// One track's answer — its sheet, or its name alone, or why not.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TrackAnswer<'p> {
    track_id: String,
    /// `None` for an id that is no MIDI track of the project.
    revision: Option<String>,
    sheet: Option<Sheet<'p>>,
    /// ⚠ Only past the bound — absent otherwise, as the page's type says.
    #[serde(skip_serializing_if = "Option::is_none")]
    too_many: Option<TooMany>,
}

impl TrackAnswer<'_> {
    /// Named by `revision` alone: the page holds it, or there is nothing to
    /// answer (`None`: no MIDI track of the project).
    const fn named(track_id: String, revision: Option<String>) -> Self {
        Self {
            track_id,
            revision,
            sheet: None,
            too_many: None,
        }
    }
}

/// ⛔ **One track's sheet** — see the module note.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sheet<'p> {
    name: &'p str,
    family: &'static str,
    /// `None` for the drums.
    plays: Option<PartKind>,
    strings: u8,
    notes: Vec<PlayedNote>,
    fretted: Option<FrettedSpec>,
    frets: Vec<FretEvent>,
    strokes: Vec<StrokeEvent>,
    kit: Option<KitPlan>,
    symbols: Vec<(u32, String)>,
    lyrics: Option<&'p LyricTrack>,
    /// ⛔⛔ Each of its notes as `[tick, pitch, tag]`: the tag the engine plays it under, which
    /// the reader underlines when the engine says it is playing it (step 4).
    tags: Vec<(u32, u8, u64)>,
}

/// ⛔⛔ **`sheets_get { trackIds?, known?, songKnown?, stampKnown? }`** — see
/// the module note.
///
/// Answers `{ stamp, song: { revision, maps }, tracks: [{ trackId, revision,
/// sheet, tooMany? }] }`. `maps` is `null` when `songKnown` is its revision
/// already; a track's `sheet` is `null` when `known` names its revision, when
/// it is past the bound (`tooMany`), and — `revision` `null` too — when the id
/// named is no MIDI track of the project. ⛔ When `stampKnown` is the stamp,
/// every track `known` names is answered by name without its notes being read.
/// An id that does not parse is refused whole.
pub(super) fn answer(reading: &Reading<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    let refused = || BridgeError::bad_args("sheets_get");
    let ask = match args {
        None => Ask::default(),
        Some(args) => Ask::deserialize(args).map_err(|_| refused())?,
    };
    if ask.known.len() > MAX_ASKED
        || ask
            .track_ids
            .as_ref()
            .is_some_and(|ids| ids.len() > MAX_ASKED)
    {
        return Err(refused());
    }
    let session = reading.session;
    let project = session.project();
    let asked: Vec<(String, Option<&Track>)> = match &ask.track_ids {
        Some(ids) => ids
            .iter()
            .map(|id| {
                let track = TrackId::parse(id).ok_or_else(refused)?;
                Ok((
                    id.clone(),
                    project
                        .track(track)
                        .filter(|track| track.kind == TrackKind::Midi),
                ))
            })
            .collect::<Result<_, BridgeError>>()?,
        // ⛔ Every MIDI track that holds a note, in the arrangement's order, and no
        // cap but the bound each track keeps (owner, 2026-11-02: *every MIDI track
        // that holds notes gets a sheet*). ⚠ An empty one is answered when named.
        None => project
            .tracks()
            .into_iter()
            .filter(|track| track.kind == TrackKind::Midi)
            .filter(|track| holds_a_note(project, track, &stand_of(track, None).keys()))
            .map(|track| (track.id.to_string(), Some(track)))
            .collect(),
    };
    let stamp = stamp_of(session, ask.track_ids.as_deref());
    let unchanged = ask.stamp_known.as_deref() == Some(stamp.as_str());
    let tracks = asked
        .into_iter()
        .map(|(id, track)| {
            let known = ask.known.get(&id);
            match track {
                None => TrackAnswer::named(id, None),
                // ⛔ Nothing a sheet is made from moved: the one it holds, by name.
                Some(_) if unchanged && known.is_some() => TrackAnswer::named(id, known.cloned()),
                Some(track) => sheet_answer(project, track, id, known.map(String::as_str)),
            }
        })
        .collect();
    let revision = song_revision(project).to_string();
    let maps = (ask.song_known.as_deref() != Some(revision.as_str())).then(|| maps_of(project));
    serde_json::to_value(Answer {
        stamp,
        song: Song { revision, maps },
        tracks,
    })
    .map_err(|_| refused())
}

/// ⛔ **The song's maps** — see [`Maps`].
fn maps_of(project: &Project) -> Maps<'_> {
    let scale = project.settings().scale;
    Maps {
        ppq: project.ppq(),
        title: project.name(),
        tempos: project.tempo_map(),
        metres: project.time_sig_map(),
        keys: [KeyMark {
            tick: 0,
            root: scale.root % 12,
            scale: scale_of(scale.kind),
        }],
        markers: project.markers(),
    }
}

/// The maps' revision: everything [`maps_of`] reads.
fn song_revision(project: &Project) -> u64 {
    let mut hash = DefaultHasher::new();
    "sheets-song".hash(&mut hash);
    project.ppq().hash(&mut hash);
    project.name().hash(&mut hash);
    for mark in project.tempo_map() {
        (mark.tick, mark.bpm.to_bits(), mark.curve as u8).hash(&mut hash);
    }
    for mark in project.time_sig_map() {
        (mark.tick, mark.numerator, mark.denominator).hash(&mut hash);
    }
    let scale = project.settings().scale;
    (scale.root, scale.kind as u8).hash(&mut hash);
    for marker in project.markers() {
        (marker.tick, &marker.name, marker.color).hash(&mut hash);
    }
    hash.finish()
}

/// ⛔⛔ **THE STAMP: EVERYTHING THE SHEETS ARE MADE FROM, READ CHEAPLY** —
/// EFF#1 (see the module note). Nothing here collects a note:
///
/// - ⛔ **every clip, and every note a clip plays**: the session's clip
///   revision — the log's own answer, read only past what it read last
///   (`Session::clip_revision`), so a fader frame is one look at one operation;
/// - every track, in the arrangement's order, and for a MIDI track what its
///   sheet is read as ([`stand_of`]: its instrument, its amp, its kit flag),
///   its name, ⚠ its Drum Map (its notes go through it, `clipwindow::
///   placed_notes`, and it is a track field, not a clip edit) and its words;
/// - the maps ([`song_revision`] — the opening tempo, metre and key with them);
/// - what was asked (`trackIds`), so another question is another stamp.
///
/// ⚠ Not a mute, a solo, a fader or a knob that is not the instrument's or the
/// amp's: none is printed. ⚠ `DefaultHasher` is SipHash with fixed keys: the
/// same within a build, which is all the page compares it within.
fn stamp_of(session: &Session, scope: Option<&[String]>) -> String {
    let project = session.project();
    let mut hash = DefaultHasher::new();
    "sheets-stamp".hash(&mut hash);
    scope.hash(&mut hash);
    session.clip_revision().hash(&mut hash);
    song_revision(project).hash(&mut hash);
    for track in project.tracks() {
        (track.id, crate::mixer::kind_name(track.kind)).hash(&mut hash);
        if track.kind != TrackKind::Midi {
            continue;
        }
        (stand_of(track, None), &track.name).hash(&mut hash);
        if let Some(map) = crate::clipwindow::drum_map(track) {
            map.preset.hash(&mut hash);
            for row in &map.rows {
                (row.note, row.target).hash(&mut hash);
            }
        }
        hash_words(project.lyrics_for(track.id), &mut hash);
    }
    format!("{:016x}", hash.finish())
}

/// ⛔ **A track's words, into a hash** — the newest lyric sheet linked to it,
/// the one the lane draws (`Project::lyrics_for`), as its sheet prints it.
fn hash_words(words: Option<&LyricTrack>, hash: &mut DefaultHasher) {
    let Some(sheet) = words else {
        return;
    };
    (sheet.id, &sheet.name).hash(hash);
    for line in &sheet.lines {
        (line.start_tick, line.end_tick, &line.text).hash(hash);
        for syllable in &line.syllables {
            (syllable.tick, &syllable.text).hash(hash);
        }
    }
}

/// ⛔ **One track's answer** — its sheet, or its name alone (`known`), or why
/// not (`tooMany`). ⚠ Its notes read once, here; nothing else is worked out
/// until `known` has been asked.
fn sheet_answer<'p>(
    project: &'p Project,
    track: &'p Track,
    id: String,
    known: Option<&str>,
) -> TrackAnswer<'p> {
    // ⛔ What its sheet is read as: the stage's stand for it, nothing chosen.
    let stand = stand_of(track, None);
    let notes = notes_on(project, track, &stand.keys());
    let tags = tags_on(project, track, &stand.keys());
    let lyrics = project.lyrics_for(track.id);
    // ⚠ The tags in the revision too: a clip placed again with the same notes is other notes.
    let named = {
        let mut hash = DefaultHasher::new();
        (track_revision(project, track, stand, &notes, lyrics), &tags).hash(&mut hash);
        hash.finish()
    };
    let revision = named.to_string();
    if known == Some(revision.as_str()) {
        return TrackAnswer::named(id, Some(revision));
    }
    let play = playing(stand, Asked::nothing(), &notes);
    // ⛔⛔ R1-5, as the stage's: past the bound, refused BEFORE anything is planned.
    let mut arrangement = match song_of(project, track, stand, play.part, notes, named) {
        Ok(arrangement) => arrangement,
        Err(too_many) => {
            return TrackAnswer {
                too_many: Some(too_many),
                ..TrackAnswer::named(id, Some(revision))
            };
        }
    };
    // ⚠ A sheet is read whether its track is heard or not: the planners plan
    // only what is heard, so the mute and the solo are set aside for them.
    for part in &mut arrangement.parts {
        part.muted = false;
        part.solo = false;
    }
    if let Some(kit) = arrangement.drums.as_mut() {
        kit.muted = false;
        kit.solo = false;
    }
    let drums = matches!(stand, Stand::Pads | Stand::Kit);
    let symbols = if drums {
        Vec::new()
    } else {
        symbols_of(&mut arrangement)
    };
    let (family, fretted, frets, strokes, kit) = match stand {
        // ⛔ A touched family reads a staff as a keyboard does (Phase M14.2).
        Stand::Piano(_) | Stand::Touch(_) => ("keys", None, Vec::new(), Vec::new(), None),
        // ⛔ The stage's own move onto the neck, then the stage's own plan.
        Stand::Fretted(instrument) => {
            let plan = fretted_plan(&mut arrangement, instrument, play);
            (
                if instrument.is_bass() {
                    "bass"
                } else {
                    "guitar"
                },
                instrument.spec_strung(play.strings).fretted,
                plan.frets,
                plan.strokes,
                None,
            )
        }
        Stand::Pads | Stand::Kit => {
            let plan = hands::plan_kit(&arrangement, &KitOptions::default());
            ("drums", None, Vec::new(), Vec::new(), Some(plan))
        }
    };
    let notes = match arrangement.drums {
        Some(kit) if drums => kit.notes,
        _ => arrangement
            .parts
            .into_iter()
            .next()
            .map(|part| part.notes)
            .unwrap_or_default(),
    };
    TrackAnswer {
        sheet: Some(Sheet {
            name: &track.name,
            family,
            plays: (!drums).then_some(play.part),
            strings: play.strings,
            notes,
            fretted,
            frets,
            strokes,
            kit,
            symbols,
            lyrics,
            tags: tags
                .into_iter()
                .map(|(on, pitch, tag)| (u32::try_from(on).unwrap_or(u32::MAX), pitch, tag))
                .collect(),
        }),
        ..TrackAnswer::named(id, Some(revision))
    }
}

/// ⛔ **The chords a track strikes, named for the key** — the lead sheet's
/// symbols (Handscore's PRD FR-131), by `song::nashville`'s one rule: the
/// track read as the Chords, the same chord struck again left out. ⚠ Read in
/// place — each part's kind set to the Chords, then given back — never on a
/// copy of every note.
fn symbols_of(arrangement: &mut Arrangement) -> Vec<(u32, String)> {
    let kinds: Vec<PartKind> = arrangement.parts.iter().map(|part| part.kind).collect();
    for part in &mut arrangement.parts {
        part.kind = PartKind::Chords;
    }
    let symbols = nashville::symbols(arrangement);
    for (part, kind) in arrangement.parts.iter_mut().zip(kinds) {
        part.kind = kind;
    }
    symbols
}

/// ⛔ **A track's sheet's id: what its sheet is made from, and nothing else** —
/// the stage's one hasher (`stage::revision_hasher`: the track, what it is
/// read as, its notes, its name, the opening tempo, metre and key its plan
/// reads) and its words. ⚠ Not how the stand plays the notes, which is the
/// stand's and the notes' own (so `known` is asked before it is worked out);
/// not its mute or solo, nor the session's serial: neither is printed.
fn track_revision(
    project: &Project,
    track: &Track,
    stand: Stand,
    notes: &[Placed],
    lyrics: Option<&LyricTrack>,
) -> u64 {
    let mut hash = revision_hasher(project, track, ("sheets-track", stand), notes);
    hash_words(lyrics, &mut hash);
    hash.finish()
}
