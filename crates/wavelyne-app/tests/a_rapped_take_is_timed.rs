//! ⛔⛔ **RAP IT: A TAKE TIMED AGAINST THE PLACED SYLLABLES** — TASK-395, the
//! flow grid's *Rap it* (Freally Handscore's FR-161, read in a DAW).
//!
//! A take on the lyric sheet's track — a flow tapped on one key (its notes'
//! onsets) or a recorded vocal (its onsets heard by the shared extractor) — is
//! matched syllable by syllable to the sheet's STORED syllables (ticks are the
//! truth), and answers how many were heard, the pocket, and each one's offset
//! in its flow-grid cell. ⛔ An analysis: nothing is written.

use wavelyne_app::lyrics::{self, LyricEdit};
use wavelyne_project::lyrics::LyricSyllable;
use wavelyne_project::project::Project;
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, ClipId, TrackId};

// ⚠ Workspace dependencies this test binary does not use directly.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;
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

const BAR: u64 = 3840;
const BEAT: u64 = 960;

fn commit(project: &mut Project, gesture: ops::Gesture) {
    match project.commit(gesture, 1) {
        Ok(Some(_)) => {}
        other => panic!("the gesture did not commit: {other:?}"),
    }
}

/// A pattern of `notes` (`(tick, pitch)`) placed on `track` at `at`; its clip.
fn take(project: &mut Project, track: TrackId, at: u64, notes: &[u64]) -> ClipId {
    let mut pattern = MidiSource::empty("Take", BAR);
    let source = pattern.id;
    for &start in notes {
        let note = ops::note(AuthorId::nil(), start, 120, 60, 100);
        pattern.notes.insert(note.id, note);
    }
    commit(project, ops::add_midi_source(pattern));
    let before: Vec<ClipId> = project.clips_on(track).iter().map(|clip| clip.id).collect();
    commit(project, ops::place_pattern(track, source, at, BAR, "Take"));
    project
        .clips_on(track)
        .iter()
        .map(|clip| clip.id)
        .find(|id| !before.contains(id))
        .unwrap_or_else(|| panic!("the take's clip was not placed"))
}

/// A MIDI track whose sheet's one line is split onto the four beats of bar 2.
fn song() -> (Project, TrackId) {
    let mut project = Project::new(AuthorId::nil(), "Rap", 0);
    let track = Track::new(TrackKind::Midi, "Flow");
    let id = track.id;
    commit(&mut project, ops::add_track(track));
    let edit = |project: &mut Project, edit: LyricEdit| {
        let gesture = lyrics::gesture(project, &id.to_string(), &edit)
            .unwrap_or_else(|why| panic!("refused: {why}"));
        commit(project, gesture);
    };
    edit(
        &mut project,
        LyricEdit::Link {
            name: "Verse".into(),
        },
    );
    edit(
        &mut project,
        LyricEdit::AddLine {
            start_tick: BAR,
            end_tick: 2 * BAR,
            text: "rap it on the beat".into(),
        },
    );
    let syllables = ["rap ", "it ", "on ", "the "]
        .iter()
        .enumerate()
        .map(|(i, text)| LyricSyllable {
            tick: BAR + BEAT * i as u64,
            text: (*text).into(),
        })
        .collect();
    edit(
        &mut project,
        LyricEdit::SplitSyllables { line: 0, syllables },
    );
    (project, id)
}

#[test]
fn a_tapped_take_is_matched_syllable_by_syllable_and_its_offsets_are_said() {
    let (mut project, track) = song();
    // ⚠ The second onset 48 ticks late, the third 24 early, the fourth never.
    let clip = take(&mut project, track, BAR, &[0, BEAT + 48, 2 * BEAT - 24]);
    let plan = lyrics::rap_plan(&project, &track.to_string(), &clip.to_string())
        .unwrap_or_else(|why| panic!("no plan: {why}"));
    assert_eq!(
        plan.placed,
        vec![3840, 4800, 5760, 6720],
        "the stored syllables"
    );
    let heard = plan.notes.clone().expect("a MIDI take's own onsets");
    let timed = lyrics::rapped(&plan, &heard);
    assert_eq!(
        (timed.matched, timed.syllables, timed.heard),
        (3, 4, 3),
        "{timed:?}"
    );
    // At 120 BPM a tick is 0.52 ms: 48 late is 25 ms, 24 early is −12.5.
    let offsets: Vec<(u32, u32, f32)> = timed
        .cells
        .iter()
        .map(|cell| (cell.bar, cell.cell, cell.ms))
        .collect();
    assert_eq!(offsets, vec![(1, 0, 0.0), (1, 4, 25.0), (1, 8, -13.0)]);
}

#[test]
fn a_recordings_onsets_are_heard_and_placed_on_the_tempo_map() {
    let (project, _) = song();
    // ⚠ The plan a recording placed at bar 2 is timed with: the sheet's
    // syllables, the project's tempo map — and no notes of its own.
    let plan = lyrics::RapPlan {
        placed: vec![3840, 4800, 5760, 6720],
        bpm: 120.0,
        meter: (4, 4),
        notes: None,
        ppq: project.ppq(),
        tempo: project.tempo_map().to_vec(),
        start_tick: BAR,
    };
    // A recording that starts on bar 2 with a sharp burst on each beat.
    let rate = 48_000_u32;
    let mut mono = vec![0.0_f32; rate as usize * 2];
    let mut seed = 0x1234_5678_u32;
    for beat in 0..4 {
        let at = beat * rate as usize / 2;
        for sample in &mut mono[at..at + 480] {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *sample = (f64::from(seed >> 8) / f64::from(1_u32 << 24) - 0.5) as f32 * 1.6;
        }
    }
    let heard = lyrics::rap_heard(&mono, rate, &plan);
    assert_eq!(heard.len(), 4, "one onset a burst: {heard:?}");
    for (onset, placed) in heard.iter().zip(&plan.placed) {
        assert!(
            onset.abs_diff(*placed) <= 48,
            "heard at {onset}, placed at {placed}: within 25 ms"
        );
    }
    let timed = lyrics::rapped(&plan, &heard);
    assert_eq!(timed.matched, 4, "{timed:?}");
}

/// ⛔⛔ **A MUTED TAKE IS TIMED** — R4, the M4 code review (398.2,
/// 2026-11-02). ▶ The onsets were read through `clipwindow::placed_notes`,
/// which plays nothing of a muted clip — the rule for what is HEARD — so a
/// producer who muted the take to rap over the beat was told nothing was
/// heard. ⚠ *Rap it* reads the take's own notes: its material.
#[test]
fn a_muted_midi_take_is_timed() {
    let (mut project, track) = song();
    let clip = take(&mut project, track, BAR, &[0, BEAT, 2 * BEAT, 3 * BEAT]);
    commit(&mut project, ops::set_clip_muted(clip, true));
    let plan = lyrics::rap_plan(&project, &track.to_string(), &clip.to_string())
        .unwrap_or_else(|why| panic!("no plan: {why}"));
    assert_eq!(
        plan.notes.as_deref(),
        Some(&[3840, 4800, 5760, 6720][..]),
        "⛔⛔ a muted take had no onsets to time"
    );
    let timed = lyrics::rapped(&plan, plan.notes.as_deref().unwrap_or_default());
    assert_eq!((timed.matched, timed.syllables), (4, 4), "{timed:?}");
}

/// ⛔⛔ **A SYLLABLE IN A BAR'S LAST 32ND IS TIMED ON THE NEXT DOWNBEAT** — R3,
/// the M4 code review (398.2, 2026-11-02). ▶ Its cell was the nearest
/// sixteenth of its own bar: 16 of 16 for tick 3780 in 4/4, a cell the flow
/// grid never draws. ⚠ It carries into the next bar's cell 0, where the flow
/// grid puts it (`craft::grid_cell`).
#[test]
fn a_syllable_in_a_bars_last_32nd_is_timed_on_the_next_downbeat() {
    let project = Project::new(AuthorId::nil(), "Rap", 0);
    let plan = lyrics::RapPlan {
        placed: vec![3600, 3780],
        bpm: 120.0,
        meter: (4, 4),
        notes: None,
        ppq: project.ppq(),
        tempo: project.tempo_map().to_vec(),
        start_tick: 0,
    };
    let timed = lyrics::rapped(&plan, &[3600, 3780]);
    let cells: Vec<(u32, u32)> = timed.cells.iter().map(|at| (at.bar, at.cell)).collect();
    assert_eq!(
        cells,
        vec![(0, 15), (1, 0)],
        "⛔⛔ the syllable at tick 3780 was timed in a cell no grid draws"
    );
}

#[test]
fn nothing_to_time_and_a_take_elsewhere_are_refused() {
    let mut project = Project::new(AuthorId::nil(), "Rap", 0);
    let track = Track::new(TrackKind::Midi, "Flow");
    let id = track.id;
    commit(&mut project, ops::add_track(track));
    let clip = take(&mut project, id, 0, &[0]);
    // No sheet at all.
    assert!(lyrics::rap_plan(&project, &id.to_string(), &clip.to_string()).is_err());
    // A sheet with no syllables placed: nothing to time.
    let gesture = lyrics::gesture(
        &project,
        &id.to_string(),
        &LyricEdit::Link {
            name: "Verse".into(),
        },
    )
    .expect("link");
    commit(&mut project, gesture);
    let refused = lyrics::rap_plan(&project, &id.to_string(), &clip.to_string());
    assert!(
        refused.as_ref().is_err_and(|why| why.contains("syllables")),
        "{refused:?}"
    );
    // A take on another track is not this sheet's.
    let (song, track) = song();
    let mut other = song.clone();
    let elsewhere_track = Track::new(TrackKind::Midi, "Other");
    let elsewhere = elsewhere_track.id;
    commit(&mut other, ops::add_track(elsewhere_track));
    let clip = take(&mut other, elsewhere, 0, &[0]);
    assert!(lyrics::rap_plan(&other, &track.to_string(), &clip.to_string()).is_err());
}
