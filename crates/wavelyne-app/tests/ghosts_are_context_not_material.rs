//! ⛔⛔ **GHOST NOTES** — B5-1, the first of Phase 13's eight gaps.
//!
//! ▶ Owner, 2026-09-16: *"does my project have everything that FL Studio/Ableton
//! does with ghost notes, scale highlighting, folding, etc. for the individual
//! rows in the pattern rack?"* — and ghost notes were the one they named first.
//!
//! # ⛔ WHAT THIS GATE IS ACTUALLY DEFENDING
//!
//! ⚠ **Not "some notes come back".** Three properties, each of which a plausible
//! implementation gets wrong and none of which a screenshot would show:
//!
//! 1. ⛔ **A ghost carries no identity**, so no gesture can address one. The
//!    type has no `id` field at all, which is a compile error at every call
//!    site rather than a rule a reviewer has to remember.
//! 2. ⛔ **Alignment is by the TIMELINE**, not by source tick zero. Two rows of
//!    one rack usually start together, so the wrong rule looks right for the
//!    case the feature is most for.
//! 3. ⛔ **A ghost is transposed by its own placement and DROPPED off the
//!    keyboard**, exactly as `playback` does it — or the roll draws notes that
//!    do not sound.

use wavelyne_app::editor::{self, GhostSource};
use wavelyne_project::pattern::{Pattern, PatternRow};
use wavelyne_project::project::Project;
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, ClipId, MidiSourceId, TrackId};

// ⚠ Workspace dependencies this test binary does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

const BAR: u64 = 3840;

fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    at: i64,
) -> wavelyne_project::op::Operation {
    match project.commit(gesture, at) {
        Ok(Some(op)) => op,
        other => panic!("the gesture did not commit: {other:?}"),
    }
}

fn clip_of(op: &wavelyne_project::op::Operation) -> ClipId {
    let found = op.edits.iter().find_map(|edit| match &edit.target {
        wavelyne_project::op::Target::Clip { id } => Some(*id),
        _ => None,
    });
    match found {
        Some(id) => id,
        None => panic!("the operation named no clip: {op:?}"),
    }
}

/// A track with one pattern of one note placed on it.
///
/// ⚠ `start` is where the CLIP sits on the timeline; `pitch` is what the note is
/// written at. The two together are what every assertion below is about.
fn row(
    project: &mut Project,
    name: &str,
    start: u64,
    note_tick: u64,
    pitch: u8,
    at: i64,
) -> (TrackId, MidiSourceId, ClipId) {
    let author = AuthorId::nil();
    let track = Track::new(TrackKind::Midi, name);
    let track_id = track.id;
    commit(project, ops::add_track(track), at);

    let mut pattern = MidiSource::empty(name, BAR);
    let source_id = pattern.id;
    let note = ops::note(author, note_tick, 480, pitch, 100);
    pattern.notes.insert(note.id, note);
    commit(project, ops::add_midi_source(pattern), at + 1);

    let placed = commit(
        project,
        ops::place_pattern(track_id, source_id, start, BAR, name),
        at + 2,
    );
    (track_id, source_id, clip_of(&placed))
}

/// Puts two clips into one rack, so `GhostSource::Rack` has something to find.
fn rack_of(project: &mut Project, rows: [(TrackId, ClipId); 2], at: i64) {
    let mut pattern = Pattern::new("Verse");
    for (track, clip) in rows {
        pattern.rows.push(PatternRow {
            track,
            clip: Some(clip),
            part: None,
            note: None,
        });
    }
    commit(project, ops::add_pattern(pattern), at);
}

/// A project with two rows of one rack, both starting at tick zero.
fn rack() -> (Project, ClipId, ClipId) {
    let mut project = Project::new(AuthorId::nil(), "Rack", 0);
    let (kick_track, _, kick) = row(&mut project, "Kick", 0, 0, 36, 1);
    let (bass_track, _, bass) = row(&mut project, "Bass", 0, 1920, 40, 10);
    rack_of(&mut project, [(kick_track, kick), (bass_track, bass)], 20);
    (project, kick, bass)
}

#[test]
fn nothing_is_drawn_behind_a_clip_by_default() {
    // ⛔ **The negative control, and it is the one that matters most.** Without
    // it every assertion below passes on an implementation that puts every note
    // in the project behind every clip — which is the shape a producer would
    // describe as "the roll is full of grey".
    let (project, kick, _) = rack();
    let view = editor::view(&project, &kick.to_string(), &GhostSource::None).expect("opens");
    assert!(
        view.ghosts.is_empty(),
        "a roll opened with no ghost choice drew {} of them",
        view.ghosts.len()
    );
}

#[test]
fn the_rack_puts_every_other_row_behind_this_one_and_never_this_one() {
    // ⛔ **The Pattern Rack case the roadmap calls this feature's whole point:**
    // editing one row against the others.
    let (project, kick, _) = rack();
    let view = editor::view(&project, &kick.to_string(), &GhostSource::Rack).expect("opens");

    assert_eq!(view.ghosts.len(), 1, "the other row should be behind it");
    assert_eq!(view.ghosts[0].pitch, 40);
    // ⚠ **Its own notes are NOT ghosted.** A row drawn behind itself is every
    // note painted twice, which reads as a velocity nobody set.
    assert!(
        view.ghosts.iter().all(|ghost| ghost.pitch != 36),
        "the open clip ghosted itself"
    );
}

#[test]
fn a_ghost_is_aligned_by_the_timeline_and_not_by_source_tick_zero() {
    // ⛔⛔ **THE ASSERTION THIS FILE EXISTS FOR.** ▶ Two rows of one rack
    // usually start together, so "source tick zero to source tick zero" looks
    // right for exactly the case the feature is most for — and is silently
    // wrong the moment a producer drags one clip.
    //
    // ⚠ The bass clip sits a bar later while its note stays at source tick
    // 1920. A ghost aligned wrongly would still report 1920.
    let mut project = Project::new(AuthorId::nil(), "Rack", 0);
    let (kick_track, _, kick) = row(&mut project, "Kick", 0, 0, 36, 1);
    let (bass_track, _, bass) = row(&mut project, "Bass", BAR, 1920, 40, 10);
    rack_of(&mut project, [(kick_track, kick), (bass_track, bass)], 20);

    let view = editor::view(&project, &kick.to_string(), &GhostSource::Rack).expect("opens");
    assert_eq!(view.ghosts.len(), 1);
    assert_eq!(
        view.ghosts[0].start_tick,
        i64::try_from(BAR + 1920).expect("a bar and a half fits in an i64"),
        "a ghost a bar later was drawn where its source says rather than where it plays",
    );
}

#[test]
fn a_ghost_that_finished_before_this_clip_began_is_not_drawn_at_tick_zero() {
    // ⚠ **Dropped, never clamped.** A clip that ends before the open one starts
    // has nothing under it; piling its notes onto the first beat would be a
    // drawing that says something false. ⛔ The signed `start_tick` exists so
    // the ones that merely *overlap* the start keep their true position.
    let mut project = Project::new(AuthorId::nil(), "Rack", 0);
    let (late_track, _, late) = row(&mut project, "Late", BAR * 4, 0, 60, 1);
    let (early_track, _, early) = row(&mut project, "Early", 0, 0, 40, 10);
    rack_of(&mut project, [(late_track, late), (early_track, early)], 20);

    let view = editor::view(&project, &late.to_string(), &GhostSource::Rack).expect("opens");
    assert!(
        view.ghosts.is_empty(),
        "a ghost four bars in the past was drawn at {:?}",
        view.ghosts.first().map(|ghost| ghost.start_tick),
    );
}

#[test]
fn a_ghost_sounds_at_its_own_placements_transposition() {
    // ⛔ **The pitch a producer HEARS, not the one the pattern was written at.**
    // Two clips of one pattern can sit a fifth apart — that is the whole reason
    // `transpose_semis` is on the placement — and a ghost drawn at the written
    // pitch is a picture of something nobody plays.
    let (mut project, kick, bass) = rack();
    commit(&mut project, ops::transpose_clip(bass, 7), 30);

    let view = editor::view(&project, &kick.to_string(), &GhostSource::Rack).expect("opens");
    assert_eq!(view.ghosts.len(), 1);
    assert_eq!(
        view.ghosts[0].pitch, 47,
        "a ghost was drawn at its written pitch rather than the one it sounds at",
    );
}

#[test]
fn a_ghost_transposed_off_the_keyboard_is_dropped_and_never_wrapped() {
    // ⛔ **The same rule `playback` follows**, and for the same reason: a note
    // that wrapped from 127 to 0 is a bass note where a cymbal was. ⚠ Here it
    // would be a ghost the producer can see and can never hear.
    let (mut project, kick, bass) = rack();
    // ⚠ Pitch 40 plus 96 is 136 — off the top of MIDI.
    commit(&mut project, ops::transpose_clip(bass, 96), 30);

    let view = editor::view(&project, &kick.to_string(), &GhostSource::Rack).expect("opens");
    assert!(
        view.ghosts.is_empty(),
        "a ghost transposed off the keyboard was drawn at {:?}",
        view.ghosts.first().map(|ghost| ghost.pitch),
    );
}

#[test]
fn one_named_clip_can_be_ghosted_without_any_pattern_at_all() {
    // ⛔ **The Ableton case: two clips sounding together on two tracks, in no
    // rack at all.** ▶ `Rack` can reach nothing here — neither clip is a row of
    // anything — so if `Clip` did not answer, a producer who never built a
    // pattern would have no ghosts in their DAW.
    let mut project = Project::new(AuthorId::nil(), "Song", 0);
    let (_, _, chords) = row(&mut project, "Chords", 0, 0, 60, 1);
    let (_, _, bass) = row(&mut project, "Bass", 0, 960, 40, 10);

    let empty = editor::view(&project, &bass.to_string(), &GhostSource::Rack).expect("opens");
    assert!(
        empty.ghosts.is_empty(),
        "a clip in no pattern was given rack ghosts"
    );

    let named = editor::view(
        &project,
        &bass.to_string(),
        &GhostSource::Clip {
            clip: chords.to_string(),
        },
    )
    .expect("opens");
    assert_eq!(named.ghosts.len(), 1);
    assert_eq!(named.ghosts[0].pitch, 60);
}

#[test]
fn a_named_clip_that_does_not_sound_under_this_one_draws_nothing() {
    // ⛔⛔ **THE LIMIT OF THIS FEATURE, WRITTEN DOWN WHERE SOMEBODY WILL FIND
    // IT.** ▶ Ghosting is *what is under my phrase*, so a clip eight bars away
    // is correctly nothing — not a bug, and not something to "fix" by aligning
    // clip-start to clip-start. ⚠ Borrowing a phrase from elsewhere in the song
    // is a COPY, a different gesture with a different undo entry; making one
    // control mean both is how a producer ends up unable to trust either.
    let mut project = Project::new(AuthorId::nil(), "Song", 0);
    let (_, _, verse) = row(&mut project, "Verse", 0, 0, 60, 1);
    let (_, _, chorus) = row(&mut project, "Chorus", BAR * 8, 0, 67, 10);

    let view = editor::view(
        &project,
        &chorus.to_string(),
        &GhostSource::Clip {
            clip: verse.to_string(),
        },
    )
    .expect("opens");
    assert!(
        view.ghosts.is_empty(),
        "a clip eight bars in the past was drawn under this one",
    );
    // ⚠ And it is still OFFERED, because "nothing sounds there" is an answer a
    // producer is allowed to discover by asking.
    assert!(view
        .ghost_choices
        .iter()
        .any(|choice| choice.clip == verse.to_string()));
}

#[test]
fn a_clip_cannot_be_ghosted_by_itself() {
    // ⚠ Asking for it is not a refusal — it draws nothing, which is what a
    // producer who picked the clip they already have open meant.
    let (project, kick, _) = rack();
    let view = editor::view(
        &project,
        &kick.to_string(),
        &GhostSource::Clip {
            clip: kick.to_string(),
        },
    )
    .expect("opens");
    assert!(view.ghosts.is_empty(), "the open clip ghosted itself");
}

#[test]
fn a_ghost_of_a_clip_that_has_gone_is_nothing_rather_than_a_refusal() {
    // ⛔ **The roll must still OPEN.** A producer whose ghost clip was deleted
    // by a peer, or by their own undo, gets their own notes back — not an
    // editor that refuses to draw.
    let (project, kick, _) = rack();
    let view = editor::view(
        &project,
        &kick.to_string(),
        &GhostSource::Clip {
            clip: ClipId::new().to_string(),
        },
    )
    .expect("the roll still opens");
    assert!(view.ghosts.is_empty());
    assert_eq!(view.notes.len(), 1, "its own notes came back");
}

#[test]
fn the_picker_offers_every_other_midi_clip_and_never_this_one() {
    // ⛔⛔ **ASKED WITH `GhostSource::None` ON PURPOSE, AND THAT IS THE WHOLE
    // POINT OF THIS CASE.**
    //
    // ▶ `None` is what the roll OPENS on, so it is the state a producer is in
    // when they go to the picker to choose something. ⚠ An "optimisation" that
    // skipped building this list while no ghost was chosen was written and
    // reverted: it left the picker empty exactly when somebody needed it, so
    // there was no way to ever pick a clip — a control that cannot be reached.
    let (project, kick, bass) = rack();
    let view = editor::view(&project, &kick.to_string(), &GhostSource::None).expect("opens");

    let offered: Vec<&str> = view
        .ghost_choices
        .iter()
        .map(|choice| choice.clip.as_str())
        .collect();
    assert_eq!(offered, vec![bass.to_string().as_str()]);
    // ⚠ Named by its TRACK as well: two rows of a rack are very often both
    // called the same thing, and a picker offering that twice is a guess.
    assert_eq!(view.ghost_choices[0].track_name, "Bass");
}

#[test]
fn a_huge_row_does_not_spend_the_whole_budget_and_hide_the_others() {
    // ⛔⛔ **THE CAP USED TO RETURN FROM THE WHOLE FUNCTION.**
    //
    // ▶ So a rack whose FIRST row held a very large pattern consumed the entire
    // ghost budget, and every row after it drew **nothing** — silently, with no
    // flag on the view to say so. Those later rows are the parts a producer
    // opened the rack to edit against. ⚠ Every row now gets a share.
    let author = AuthorId::nil();
    let mut project = Project::new(author, "Rack", 0);

    // ⚠ A fat first row and a small second one.
    let fat_track = Track::new(TrackKind::Midi, "Fat");
    let fat_track_id = fat_track.id;
    commit(&mut project, ops::add_track(fat_track), 1);
    let mut fat = MidiSource::empty("Fat", BAR * 64);
    let fat_source = fat.id;
    for index in 0..(editor::MAX_GHOST_NOTES as u64 * 2) {
        let made = ops::note(author, index * 4, 2, 60, 100);
        fat.notes.insert(made.id, made);
    }
    commit(&mut project, ops::add_midi_source(fat), 2);
    let fat_clip = clip_of(&commit(
        &mut project,
        ops::place_pattern(fat_track_id, fat_source, 0, BAR * 64, "Fat"),
        3,
    ));

    let (thin_track, _, thin_clip) = row(&mut project, "Thin", 0, 0, 72, 10);
    let (open_track, _, open_clip) = row(&mut project, "Open", 0, 0, 36, 20);

    let mut pattern = Pattern::new("Verse");
    for (track, clip) in [
        (open_track, open_clip),
        (fat_track_id, fat_clip),
        (thin_track, thin_clip),
    ] {
        pattern.rows.push(PatternRow {
            track,
            clip: Some(clip),
            part: None,
            note: None,
        });
    }
    commit(&mut project, ops::add_pattern(pattern), 30);

    let view = editor::view(&project, &open_clip.to_string(), &GhostSource::Rack).expect("opens");
    assert!(
        view.ghosts.iter().any(|ghost| ghost.pitch == 72),
        "the thin row drew nothing — the fat row took the whole budget",
    );
    // ⛔ And the total is still bounded.
    assert!(view.ghosts.len() <= editor::MAX_GHOST_NOTES);
}

#[test]
fn the_ghosts_taken_from_a_capped_pattern_are_the_earliest_ones() {
    // ⛔ **In TIME order, not in id order.** ▶ A `BTreeMap<NoteId, _>` walks in
    // UUID order, so the notes that survived a cap were an arbitrary scatter
    // across the pattern — and adding one note could swap which ghosts were
    // visible. ⚠ A run from the start is at least a thing a producer can
    // recognise.
    let author = AuthorId::nil();
    let mut project = Project::new(author, "Rack", 0);
    let (fat_track, _, _) = row(&mut project, "Fat", 0, 0, 60, 1);
    let mut fat = MidiSource::empty("Fat", BAR * 64);
    let fat_source = fat.id;
    for index in 0..(editor::MAX_GHOST_NOTES as u64 * 2) {
        let made = ops::note(author, index * 4, 2, 60, 100);
        fat.notes.insert(made.id, made);
    }
    commit(&mut project, ops::add_midi_source(fat), 40);
    let fat_clip = clip_of(&commit(
        &mut project,
        ops::place_pattern(fat_track, fat_source, 0, BAR * 64, "Fat"),
        41,
    ));
    let (_, _, open_clip) = row(&mut project, "Open", 0, 0, 36, 50);

    let view = editor::view(
        &project,
        &open_clip.to_string(),
        &GhostSource::Clip {
            clip: fat_clip.to_string(),
        },
    )
    .expect("opens");

    assert!(!view.ghosts.is_empty());
    let last = view
        .ghosts
        .iter()
        .map(|ghost| ghost.start_tick)
        .max()
        .unwrap_or(i64::MAX);
    let total = i64::try_from(editor::MAX_GHOST_NOTES as u64 * 2 * 4).unwrap_or(i64::MAX);
    assert!(
        last < total / 2,
        "the ghosts are scattered across the pattern rather than a run from its start",
    );
}
