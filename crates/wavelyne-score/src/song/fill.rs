//! Filling cells (PRD FR-114; roadmap TASK-282): a section's clips from the loop on stage,
//! from a `.mid`, from audio turned into parts, or from a take played into the cell — every
//! one notes, never a waveform (owner instruction 108).
//!
//! ⛔ **Each fill is the section's own clip.** A filled clip gets an id of its own, so filling
//! one verse never changes another; *Make unique* is for clips a song already shares.

use engine::pattern::{LaneTrack, Note, Part as EnginePart, Pattern};
use engine::smf_read;

use super::edit::prune;
use super::SongDoc;
use crate::edit::NewNote;
use crate::model::{Arrangement, Origin, PartKind};
use crate::parts::engine_part;
use crate::parts::pattern_of;

/// The longest clip a song holds, in bars: the shared engine's `check_song` cap.
pub const MAX_CLIP_BARS: u16 = 128;

/// `clips` laid in section `index`, each on its own part's row (a row already there is
/// replaced), each with an id of its own made from `tag`.
// ⚠ `(1..)` never ends and a song holds finitely many clips, so an unused id is always found.
#[allow(clippy::expect_used)]
pub fn place(
    doc: &SongDoc,
    index: usize,
    clips: Vec<(EnginePart, Pattern)>,
    tag: &str,
) -> Result<SongDoc, String> {
    if index >= doc.song.sections.len() {
        return Err(format!("this song has no section {index}"));
    }
    if clips.is_empty() {
        return Err("there is nothing to place: no part has a note".into());
    }
    let mut next = doc.clone();
    let (num, den) = (doc.song.time_sig_num, doc.song.time_sig_den);
    for (part, mut pattern) in clips {
        // ⚠ The tiling measures a clip in the song's bar: a clip in another metre is measured
        // again, its whole length in the song's bars (a 4/4 clip in 6/8 rounds up to whole
        // bars), never cut.
        if (pattern.time_sig_num, pattern.time_sig_den) != (num, den) {
            let own = u64::from(pattern.bars)
                * u64::from(crate::model::bar_ticks((
                    pattern.time_sig_num,
                    pattern.time_sig_den,
                )));
            let bar = u64::from(doc.song.ticks_per_bar().max(1));
            pattern.bars = u16::try_from(own.div_ceil(bar)).unwrap_or(u16::MAX);
            (pattern.time_sig_num, pattern.time_sig_den) = (num, den);
        }
        if pattern.bars == 0 || pattern.bars > MAX_CLIP_BARS {
            return Err(format!(
                "a clip is {} bars; a clip runs from 1 to {MAX_CLIP_BARS}",
                pattern.bars
            ));
        }
        let word = super::part_word(part);
        let id = (1..)
            .map(|n| format!("{tag}-{word}-{n}"))
            .find(|id| !next.song.patterns.contains_key(id))
            .expect("an unused id");
        pattern.id.clone_from(&id);
        pattern.part = part;
        next.song.patterns.insert(id.clone(), pattern);
        next.song.sections[index].patterns.insert(
            part,
            engine::pattern::PatternRef {
                pattern_id: id,
                bars: None,
                fade: None,
            },
        );
    }
    prune(&mut next.song);
    next.check()?;
    Ok(next)
}

/// The loop on stage as clips, one a part (PRD FR-114's *Send to section*). ⛔ A classic is
/// never sent: its notes are never kept in a project (FR-003) — a Re-Dream flips it into a
/// song of its own first.
pub fn from_loop(a: &Arrangement) -> Result<Vec<(EnginePart, Pattern)>, String> {
    if matches!(a.origin, Origin::Classic { .. }) {
        return Err("a classic stays a classic: Re-Dream it into a song of its own first".into());
    }
    Ok(a.parts
        .iter()
        .filter(|p| !p.notes.is_empty())
        .map(|p| (engine_part(p.kind), pattern_of(a, p)))
        .collect())
}

/// A `.mid` as clips, one a part, as MIDI Master's reader splits it (`smf_read::split`): the
/// drums kept, for the Drums row.
pub fn from_midi(bytes: &[u8], id: &str) -> Result<Vec<(EnginePart, Pattern)>, String> {
    Ok(smf_read::split(bytes, id)?
        .into_iter()
        .filter(|s| s.notes > 0)
        .map(|s| (s.part, s.pattern))
        .collect())
}

/// A whole `.mid` as a song (`smf_read::smf_to_song`): every section a Verse until a
/// marker-aware reader lands upstream; named for the file, never its path.
pub fn song_from_midi(bytes: &[u8], file_name: &str) -> Result<SongDoc, String> {
    let song = smf_read::smf_to_song(bytes, "imported")?;
    let doc = SongDoc {
        song,
        origin: Origin::ImportedMidi {
            file_name: file_name.to_owned(),
            check: None,
        },
        voicing: crate::model::Voicing::Raw,
        words: None,
        title: None,
        versions: None,
    };
    doc.check()?;
    Ok(doc)
}

/// Each note's start to the nearest `grid` ticks and its length to a whole number of them
/// (one at least): a take tidied as it was meant (PRD FR-114).
pub fn quantise(notes: &mut [NewNote], grid: u32) {
    let grid = grid.max(1);
    let snap = |t: u32| (t + grid / 2) / grid * grid;
    for n in notes.iter_mut() {
        n.start_tick = snap(n.start_tick);
        n.len_ticks = snap(n.len_ticks).max(grid);
    }
}

/// A take played into section `index` on `part`'s row (its notes' ticks from the song's
/// start, as the clock caught them): the notes inside the section, folded to it, as a clip
/// as long as the section; quantised to `grid` when asked.
pub fn take_clip(
    doc: &SongDoc,
    index: usize,
    part: PartKind,
    notes: &[NewNote],
    grid: Option<u32>,
) -> Result<(EnginePart, Pattern), String> {
    let span = doc
        .song
        .section_span(index)
        .ok_or_else(|| format!("this song has no section {index}"))?;
    let bars = doc.song.sections[index].bars.min(MAX_CLIP_BARS);
    // The clip a take becomes is at most 128 bars: what is played past it is not kept.
    let length = (span.to_tick - span.from_tick).min(u32::from(bars) * doc.song.ticks_per_bar());
    let mut inside: Vec<NewNote> = notes
        .iter()
        .filter(|n| n.start_tick >= span.from_tick && n.start_tick < span.to_tick)
        .map(|n| NewNote {
            start_tick: n.start_tick - span.from_tick,
            ..*n
        })
        .collect();
    if let Some(grid) = grid {
        quantise(&mut inside, grid);
    }
    inside.retain(|n| n.start_tick < length);
    if inside.is_empty() {
        return Err("the take has no note inside this section".into());
    }
    let lane = crate::parts::lane(part);
    let notes: Vec<Note> = inside
        .iter()
        .map(|n| {
            crate::model::PlayedNote::new(
                0,
                n.start_tick,
                n.len_ticks.min(length - n.start_tick),
                n.pitch,
                n.vel,
            )
            .to_engine()
        })
        .collect();
    let song = &doc.song;
    let pattern: Pattern = serde_json::from_value(serde_json::json!({
        "id": "take",
        "part": engine_part(part),
        "artistId": song.artist_id,
        "seed": song.seed.to_string(),
        "songSeed": song.seed.to_string(),
        "bars": bars,
        "bpm": song.bpm,
        "timeSigNum": song.time_sig_num,
        "timeSigDen": song.time_sig_den,
        "keyRoot": song.key_root,
        "scale": song.scale,
        "lanes": [LaneTrack { lane, notes }],
        "ppq": song.ppq,
    }))
    .map_err(|e| e.to_string())?;
    Ok((engine_part(part), pattern))
}
