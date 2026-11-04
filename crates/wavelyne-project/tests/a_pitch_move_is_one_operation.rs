//! ⛔⛔ **A PITCH MOVE IS ONE OPERATION ON THE PLACEMENT** — TASK-412, PRD FR-120.
//!
//! A span of an audio clip moved by semitones and cents is a field on the clip
//! (`ClipContent::Audio::pitch_moves`), never a rewrite of the file. These are the
//! promises that makes, each proved against the model:
//!
//! 1. **Undo** — a move is one press, and the press takes it all back.
//! 2. **The builder** keeps the order (the later wins), holds each move to the
//!    knobs' travel and drops an empty span.
//! 3. **Refusal** — a whole-clip write past the travel, with an empty span or
//!    with too many moves decides nothing.
//! 4. **Save** — a project written before moves existed opens with none, a clip
//!    with none writes no key at all, and one with moves reads them back.
//! 5. **Room** — a peer's move arrives and is the same move on the other side.

use wavelyne_project::clip::{
    ClipContent, PitchMove, MAX_PITCH_CENTS, MAX_PITCH_MOVES, MAX_PITCH_SEMITONES,
};
use wavelyne_project::history::History;
use wavelyne_project::id::{AuthorId, ClipId};
use wavelyne_project::kumite::Battle;
use wavelyne_project::op::{Edit, OpKind, Operation};
use wavelyne_project::peer::PeerId;
use wavelyne_project::project::Project;
use wavelyne_project::sync::{Permissions, Sync, Verdict};
use wavelyne_project::takeover::Grants;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{file, ops, AudioSource, AudioSourceId};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

const BAR: u64 = 3_840;

fn commit(project: &mut Project, gesture: (OpKind, Vec<Edit>), at: i64) -> Operation {
    match project.commit(gesture, at) {
        Ok(Some(operation)) => operation,
        other => panic!("the gesture did not land: {other:?}"),
    }
}

/// A session with one audio clip, its history fed the way `Session::commit` feeds it.
fn a_session() -> (Project, History, AuthorId, ClipId) {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Vocal", 0);
    let mut history = History::new();
    let track = Track::new(TrackKind::Audio, "Lead");
    let track_id = track.id;
    history.observe(&commit(&mut project, ops::add_track(track), 1));
    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "Take".to_owned(),
        path: Some("/takes/lead.wav".to_owned()),
        embedded: false,
        channels: 2,
        sample_rate: 48_000,
        frames: 480_000,
        peaks_chunk: None,
        sha256: [7; 32],
        need: None,
        recorded: false,
    };
    let operation = commit(
        &mut project,
        ops::import_audio(source, track_id, 0, BAR * 4, "Take"),
        2,
    );
    history.observe(&operation);
    let Some(clip) = operation.edits.iter().find_map(|edit| match &edit.target {
        wavelyne_project::op::Target::Clip { id } => Some(*id),
        _ => None,
    }) else {
        panic!("the import named no clip");
    };
    (project, history, author, clip)
}

fn moves_of(project: &Project, clip: ClipId) -> Vec<PitchMove> {
    match project.clip(clip).map(|held| &held.content) {
        Some(ClipContent::Audio { pitch_moves, .. }) => pitch_moves.clone(),
        other => panic!("the clip is not audio: {other:?}"),
    }
}

fn a_move(start_frame: u64, end_frame: u64, semitones: i8, cents: i8) -> PitchMove {
    PitchMove {
        start_frame,
        end_frame,
        semitones,
        cents,
    }
}

fn set_moves(project: &Project, clip: ClipId, moves: Vec<PitchMove>) -> ops::Gesture {
    match ops::edit_audio_clip(project, clip, ops::AudioClipEdit::PitchMoves(moves)) {
        Some(gesture) => gesture,
        None => panic!("the builder refused an audio clip"),
    }
}

/// ⛔⛔ **A MOVE IS ONE PRESS OF UNDO, AND REDO PUTS IT BACK.**
#[test]
fn a_pitch_move_is_one_undo_press() {
    let (mut project, mut history, author, clip) = a_session();
    assert!(moves_of(&project, clip).is_empty());
    let up = a_move(48_000, 96_000, 3, 25);
    let gesture = set_moves(&project, clip, vec![up]);
    history.observe(&commit(&mut project, gesture, 10));
    assert_eq!(moves_of(&project, clip), vec![up]);
    assert_eq!(
        history.undo_depth(author),
        3,
        "the track, the take and ONE move"
    );

    match history.undo(&mut project, author, 20) {
        Ok(Some(_)) => {}
        other => panic!("the undo did not happen: {other:?}"),
    }
    assert!(
        moves_of(&project, clip).is_empty(),
        "one press of undo did not take the move away"
    );
    match history.redo(&mut project, author, 21) {
        Ok(Some(_)) => {}
        other => panic!("the redo did not happen: {other:?}"),
    }
    assert_eq!(moves_of(&project, clip), vec![up]);

    // ⚠ And a second move on top is a second press, taken back alone.
    let down = a_move(120_000, 144_000, -5, 0);
    let gesture = set_moves(&project, clip, vec![up, down]);
    history.observe(&commit(&mut project, gesture, 30));
    let _ = history.undo(&mut project, author, 31);
    assert_eq!(moves_of(&project, clip), vec![up]);
}

/// ⛔ **The builder keeps the ORDER** (the later wins where two overlap), holds
/// each move to the knobs' travel and drops a span with nothing in it.
#[test]
fn the_builder_keeps_the_order_and_holds_each_move_to_its_travel() {
    let (mut project, _, _, clip) = a_session();
    let gesture = set_moves(
        &project,
        clip,
        vec![
            a_move(96_000, 192_000, 40, -90),
            a_move(10, 10, 4, 0),
            a_move(500, 100, 4, 0),
            a_move(0, 48_000, -2, 7),
        ],
    );
    let _ = commit(&mut project, gesture, 10);
    assert_eq!(
        moves_of(&project, clip),
        vec![
            a_move(96_000, 192_000, MAX_PITCH_SEMITONES, -MAX_PITCH_CENTS),
            a_move(0, 48_000, -2, 7),
        ],
        "the order changed, a move past the travel landed, or an empty span stayed"
    );
    // ⚠ Past the most a clip holds, the OLDEST go: the newest is what was asked for.
    let many: Vec<PitchMove> = (0..MAX_PITCH_MOVES as u64 + 3)
        .map(|i| a_move(i * 10, i * 10 + 5, 1, 0))
        .collect();
    let gesture = set_moves(&project, clip, many);
    let _ = commit(&mut project, gesture, 11);
    let held = moves_of(&project, clip);
    assert_eq!(held.len(), MAX_PITCH_MOVES);
    assert_eq!(
        held[0].start_frame, 30,
        "the newest were dropped, not the oldest"
    );
    // ⚠ A MIDI clip has no samples to move.
    let midi = wavelyne_project::source::MidiSource::empty("Riff", BAR);
    let midi_id = midi.id;
    let _ = commit(&mut project, ops::add_midi_source(midi), 12);
    let keys = Track::new(TrackKind::Midi, "Keys");
    let keys_id = keys.id;
    let _ = commit(&mut project, ops::add_track(keys), 13);
    let _ = commit(
        &mut project,
        ops::place_pattern(keys_id, midi_id, 0, BAR, "Riff"),
        14,
    );
    let pattern = project.clips_on(keys_id)[0].id;
    assert!(ops::edit_audio_clip(
        &project,
        pattern,
        ops::AudioClipEdit::PitchMoves(vec![a_move(0, 10, 1, 0)])
    )
    .is_none());
}

/// ⛔⛔ **A WHOLE-CLIP WRITE PAST THE TRAVEL, WITH AN EMPTY SPAN OR WITH TOO MANY
/// MOVES IS REFUSED — AND DECIDES NOTHING.** A `.wavelyne` and a peer's
/// operation are untrusted, and each move is an offline render's worth of work.
#[test]
fn a_whole_clip_write_cannot_smuggle_a_move_past_its_travel() {
    let (mut project, _, _, clip) = a_session();
    let Some(held) = project.clip(clip).cloned() else {
        panic!("the clip is there");
    };
    let with = |moves: Vec<PitchMove>| {
        let mut changed = held.clone();
        if let ClipContent::Audio {
            ref mut pitch_moves,
            ..
        } = changed.content
        {
            *pitch_moves = moves;
        }
        ops::add_clip(changed)
    };
    for bad in [
        vec![a_move(0, 100, 13, 0)],
        vec![a_move(0, 100, -13, 0)],
        vec![a_move(0, 100, 0, 51)],
        vec![a_move(0, 100, 0, -51)],
        vec![a_move(100, 100, 2, 0)],
        vec![a_move(0, 100, 1, 0); MAX_PITCH_MOVES + 1],
    ] {
        let before = project.log().operations().len();
        assert!(
            project.commit(with(bad.clone()), 30).is_err(),
            "the model accepted {:?}…",
            bad.first()
        );
        assert_eq!(
            project.log().operations().len(),
            before,
            "a refusal was logged"
        );
        assert!(
            moves_of(&project, clip).is_empty(),
            "a refusal moved the clip"
        );
    }
    // ⚠ Both ends of the travel are allowed.
    assert!(project
        .commit(
            with(vec![
                a_move(0, 100, MAX_PITCH_SEMITONES, MAX_PITCH_CENTS),
                a_move(0, 100, -MAX_PITCH_SEMITONES, -MAX_PITCH_CENTS),
            ]),
            31
        )
        .is_ok());
}

/// ⛔⛔ **A PROJECT WRITTEN BEFORE PITCH MOVES OPENS WITH NONE, AND A CLIP WITH
/// NONE WRITES NO KEY** — so every file that has never been moved is the same
/// bytes it always was.
#[test]
fn an_unmoved_clip_writes_no_key_and_an_old_file_opens_with_no_moves() {
    let (project, _, _, clip) = a_session();
    let manifest = file::manifest::write(&project, &serde_json::Map::new());
    let text = String::from_utf8_lossy(&manifest);
    assert!(
        !text.contains("pitchMoves"),
        "a clip that was never moved wrote the key"
    );
    let opened = match file::manifest::read(&manifest) {
        Ok(opened) => opened,
        Err(error) => panic!("⛔⛔ a project with no moves did not open: {error}"),
    };
    assert!(opened.repairs.is_empty(), "{:?}", opened.repairs);
    assert!(moves_of(&opened.project, clip).is_empty());
}

/// ⛔ **What is saved is what comes back**, through the real container.
#[test]
fn the_moves_survive_a_save_and_a_reopen() {
    let (mut project, _, _, clip) = a_session();
    let moves = vec![
        a_move(1_000, 50_000, -7, -12),
        a_move(20_000, 30_000, 12, 50),
    ];
    let gesture = set_moves(&project, clip, moves.clone());
    let _ = commit(&mut project, gesture, 10);
    let bytes = file::to_bytes(&project, &serde_json::Map::new());
    let opened = match file::from_bytes(&bytes) {
        Ok(opened) => opened,
        Err(error) => panic!("the saved project did not reopen: {error}"),
    };
    assert_eq!(moves_of(&opened.project, clip), moves);
    // ⚠ And the wire names are the documented ones.
    let Ok(json) = serde_json::to_string(&moves[0]) else {
        panic!("a move serialises");
    };
    assert_eq!(
        json,
        r#"{"startFrame":1000,"endFrame":50000,"semitones":-7,"cents":-12}"#
    );
}

/// ⛔⛔ **A FILE WITH ONE MOVE OUT OF RANGE OPENS, THE MOVE CLAMPED AND SAID** — the 425.2
/// review (F1R9).
///
/// ▶ An opened file's clips are checked by `Staged::check_clip`, so one move past the travel,
/// or one empty span, refused the WHOLE project — though the rule a file is opened by
/// (`project/whole.rs`) is that a number outside its range is clamped and reported: refusing
/// would lose a producer's project over one value. ⛔ So past the travel is held to its end, an
/// empty span (nothing to move) is dropped, both said, and the rest is kept as it was. ⚠ An
/// EDIT carrying either is still refused (above): an operation is asked, a file is repaired.
#[test]
fn a_file_with_a_move_out_of_range_opens_with_it_clamped_and_said() {
    let (mut project, _, _, clip) = a_session();
    let kept = a_move(1_000, 50_000, -7, -12);
    let gesture = set_moves(&project, clip, vec![kept]);
    let _ = commit(&mut project, gesture, 10);
    let mut value: serde_json::Value =
        match serde_json::from_slice(&file::manifest::write(&project, &serde_json::Map::new())) {
            Ok(value) => value,
            Err(error) => panic!("a manifest is JSON: {error}"),
        };
    value["clips"][clip.to_string()]["content"]["pitchMoves"] = serde_json::json!([
        { "startFrame": 1000, "endFrame": 50000, "semitones": -7, "cents": -12 },
        { "startFrame": 60000, "endFrame": 70000, "semitones": 40, "cents": -90 },
        { "startFrame": 80000, "endFrame": 80000, "semitones": 3, "cents": 0 },
        { "startFrame": 90000, "endFrame": 85000, "semitones": -3, "cents": 0 },
    ]);
    let bytes = match serde_json::to_vec(&value) {
        Ok(bytes) => bytes,
        Err(error) => panic!("JSON serialises: {error}"),
    };
    let opened = match file::manifest::read(&bytes) {
        Ok(opened) => opened,
        Err(error) => panic!("⛔⛔ one move out of range lost the whole project: {error}"),
    };
    assert_eq!(
        moves_of(&opened.project, clip),
        vec![
            kept,
            a_move(60_000, 70_000, MAX_PITCH_SEMITONES, -MAX_PITCH_CENTS)
        ],
        "⛔ past the travel is held to its end, an empty span is dropped, the rest kept"
    );
    assert!(
        !opened.repairs.is_empty(),
        "⚠ a move changed on the way in is said, or the take sounds different and nothing \
         says why"
    );
    assert!(opened.project.validate().is_ok());
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ The room
// ─────────────────────────────────────────────────────────────────────────────

/// One machine in the room, as `a_strip_knob_is_saved_undone_and_shared.rs`
/// builds it.
struct Machine {
    project: Project,
    sync: Sync,
    me: AuthorId,
}

impl Machine {
    fn from(base: &Project) -> Self {
        let me = AuthorId::new();
        let mut project = base.clone();
        project.reauthor(me);
        let mut sync = Sync::new();
        for operation in project.log().operations() {
            sync.wrote(operation);
        }
        Self { project, sync, me }
    }

    fn commit(&mut self, gesture: ops::Gesture) -> Operation {
        let operation = match self.project.commit(gesture, 1) {
            Ok(Some(operation)) => operation,
            other => panic!("the local gesture did not land: {other:?}"),
        };
        self.sync.wrote(&operation);
        operation
    }

    /// A peer's operation arriving ON THE WIRE, exactly as `Session::admit`
    /// handles it.
    fn receive(&mut self, operation: &Operation, from: &PeerId) {
        let Ok(raw) = serde_json::to_string(operation) else {
            panic!("an operation serialises");
        };
        let grants = Grants::default();
        let battle = Battle::default();
        let clock = self.project.log().lamport();
        let verdict = match self.sync.admit(
            &raw,
            from,
            self.me,
            clock,
            Permissions {
                grants: &grants,
                tracks: &self.project,
                battle: &battle,
                clips: &self.project,
            },
        ) {
            Ok(verdict) => verdict,
            Err(error) => panic!("the peer's move was refused: {error}"),
        };
        self.project.observe(verdict.operation().lamport);
        if let Verdict::Apply(operation) = verdict {
            if let Err(error) = self.project.accept(&operation) {
                panic!("the admitted move would not apply: {error}");
            }
        }
    }
}

/// ⛔⛔ **A MOVE MADE IN A ROOM REACHES THE PEER**, the same numbers on both
/// machines — which, with the same samples, is the same rendition.
#[test]
fn a_pitch_move_made_in_a_room_reaches_the_peer() {
    let (base, _, _, clip) = a_session();
    let mut ana = Machine::from(&base);
    let mut ben = Machine::from(&base);
    let moves = vec![a_move(24_000, 72_000, 2, -10)];
    let gesture = set_moves(&ana.project, clip, moves.clone());
    let operation = ana.commit(gesture);
    ben.receive(&operation, &PeerId::new("ana"));
    assert_eq!(moves_of(&ben.project, clip), moves);
    assert_eq!(moves_of(&ana.project, clip), moves_of(&ben.project, clip));
}
