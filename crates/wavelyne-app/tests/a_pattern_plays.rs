//! ⛔ **The MIDI note stream, proven end to end** — the half of TASK-053A that
//! was carried.
//!
//! TASK-053A said what to build and why: *"a MIDI clip cannot sound without an
//! instrument, and the stock instruments are TASK-076–TASK-079 in Phase 7. So
//! this task builds the **note stream** — the scheduler emitting a clip's notes,
//! transposed by the placement, into the track's chain — and Phase 7 puts
//! something at the end of it. Building the note stream now is what stops Phase
//! 7 discovering it needs a scheduler as well as a synth."*
//!
//! It was not built: `playback.rs` had no `ClipContent::Midi` arm at all.
//!
//! ⚠ **This walks the whole chain, like `an_arrangement_plays.rs` does**, and
//! for the same reason — *"the pieces are not the claim"*:
//!
//! ```text
//!   wavelyne_project: a MidiSource and a Clip, committed as an Operation
//!     → wavelyne_app::playback::plan_notes: ticks to subticks, under the lock
//!       → wavelyne_audio::notes: the ring
//!         → wavelyne_audio::mixer::to_graph: an Instrument node in the plan
//!           → RenderPlan::process: the notes DELIVERED, on their beat
//! ```
//!
//! ⛔ **What is asserted is what the callback took out of the ring**, because
//! that is the only thing that can be wrong in a way nobody notices: a stream
//! that is filled and never drained looks exactly like one that works, until
//! Phase 7 arrives and finds it empty.

use wavelyne_app::playback::Playback;
use wavelyne_audio::mixer::{ChannelKind, Mixer, NoVoices};
use wavelyne_audio::notes::NoteBank;
use wavelyne_audio::player::PlayerBank;
use wavelyne_audio::transport::SUBTICKS_PER_TICK;
use wavelyne_project::project::Project;
use wavelyne_project::source::{MidiSource, Note};
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, MidiSourceId, NoteId, TrackId};

// ⚠ Workspace dependencies this test does not use.
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_midiex as _;
use png as _;
use serde as _;
use serde_json as _;
use thiserror as _;
use ts_rs as _;

const PPQ: u32 = 960;
const RATE: u32 = 48_000;

/// One note in a pattern.
fn note(start_tick: u64, length_ticks: u64, pitch: u8) -> Note {
    Note {
        id: NoteId::new(),
        start_tick,
        length_ticks,
        pitch,
        velocity: 100,
        release_velocity: 64,
        // ⚠ B5-2/B5-3: a fixture note plays every time, at the
        // velocity it was written at — see `ops::note`.
        chance: 100,
        velocity_deviation: 0,
        channel: 0,
        author: AuthorId::nil(),
    }
}

/// Applies a gesture, or says which half of it refused.
fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    at: i64,
) {
    match project.commit(gesture, at) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the gesture changed nothing"),
        Err(error) => panic!("the project refused the gesture: {error}"),
    }
}

/// A project with one MIDI track carrying one placement of a pattern.
fn session(notes: Vec<Note>, transpose: i8) -> (Project, TrackId, MidiSourceId) {
    let mut project = Project::new(AuthorId::nil(), "Pattern", 0);
    let track = Track::new(TrackKind::Midi, "Keys");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let mut source = MidiSource::empty("Verse", u64::from(PPQ) * 4);
    for one in notes {
        source.notes.insert(one.id, one);
    }
    let source_id = source.id;
    commit(&mut project, ops::add_midi_source(source), 2);
    commit(
        &mut project,
        ops::place_pattern(id, source_id, 0, u64::from(PPQ) * 4, "Verse"),
        3,
    );

    if transpose != 0 {
        let clip = project.clips_between(id, 0, u64::MAX)[0].id;
        commit(&mut project, ops::transpose_clip(clip, transpose), 4);
    }
    (project, id, source_id)
}

/// The whole chain, up to a rendered block at `at_subtick`.
///
/// Answers the note bank, so a caller can ask what the callback took out of it.
fn deliver(
    project: &Project,
    track: TrackId,
    at_subtick: u64,
    span: u64,
) -> (std::sync::Arc<NoteBank>, usize) {
    let mut worker = Playback::new(RATE);
    worker.reproject(project);
    let slots = worker.slots_needed().max(1);
    let players = PlayerBank::new(slots);
    let notes = std::sync::Arc::new(NoteBank::new(slots));
    // ⚠ A `match` rather than `expect`: `expect_used` is a workspace warning
    // and `clippy.toml`'s test allowance covers a `#[test]` function, not a
    // helper beside one. See `an_arrangement_plays.rs`, which says the same.
    let Some(slot) = worker.slot_of(track) else {
        panic!("the track was given no stream slot");
    };

    let mut mixer = Mixer::new();
    let channel = mixer.add(ChannelKind::Track, "Keys");
    if let Some(strip) = mixer.get_mut(channel) {
        strip.player = Some(slot);
        strip.notes = Some(slot);
    }

    // ⚠ The worker pushes for a window; the callback drains for a span inside
    // it — exactly the shape `main.rs` runs.
    worker.seek_notes(&notes, at_subtick);
    worker.plan_notes(project, &notes, at_subtick, at_subtick + span * 4);
    let _ = players.starved();

    let Ok(mut plan) = mixer.to_graph(256, &mut NoVoices) else {
        panic!("the render plan does not build");
    };
    plan.set_players(std::sync::Arc::new(players));
    plan.set_notes(std::sync::Arc::clone(&notes));
    plan.set_rolling(true);
    plan.set_span(at_subtick, at_subtick + span);

    let input = vec![0.0_f32; 256];
    let mut output = vec![0.0_f32; 512];
    plan.process(
        &input,
        1,
        &mut output,
        2,
        256,
        &wavelyne_audio::meter::Meters::new(4),
        &wavelyne_audio::taps::Taps::none(),
    );

    // ⚠ The bank is shared with the plan, exactly as it is in the shipped
    // application — so what the callback drained is readable from here.
    (notes, slot as usize)
}

#[test]
fn a_pattern_on_a_track_reaches_the_callback() {
    // ⛔ **The claim.** Before this, `playback.rs` had no `ClipContent::Midi`
    // arm: a MIDI clip a producer had drawn, saved and undone reached nothing
    // whatsoever, and Phase 7 would have discovered it needed a scheduler as
    // well as a synth.
    let (project, track, _) = session(vec![note(0, u64::from(PPQ), 60)], 0);
    let (bank, slot) = deliver(&project, track, 0, u64::from(PPQ) * SUBTICKS_PER_TICK / 2);
    assert_eq!(
        bank.sounding(slot),
        1,
        "the note never reached the audio thread"
    );
    assert!(bank.ring(slot).is_some_and(|ring| ring.is_down(60)));
}

#[test]
fn a_track_with_no_pattern_delivers_nothing() {
    // ⚠ The other half: silence has to be silence, or the assertion above would
    // pass on a bug that delivered anything at all.
    let mut project = Project::new(AuthorId::nil(), "Empty", 0);
    let track = Track::new(TrackKind::Midi, "Keys");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let (bank, slot) = deliver(&project, id, 0, u64::from(PPQ) * SUBTICKS_PER_TICK);
    assert_eq!(bank.sounding(slot), 0);
}

#[test]
fn a_note_stops_when_it_ends() {
    // ⛔ **The stuck note.** A scheduler that emitted only note-ons would leave
    // every note sounding for the rest of the session — which is the first bug
    // anybody writing one ships.
    let (project, track, _) = session(vec![note(0, u64::from(PPQ), 60)], 0);
    // ⚠ A span that covers the whole note and its release.
    let (bank, slot) = deliver(&project, track, 0, u64::from(PPQ) * SUBTICKS_PER_TICK * 2);
    assert_eq!(bank.sounding(slot), 0, "the note never stopped");
}

#[test]
fn a_note_does_not_start_before_its_beat() {
    // ⛔ **Sample accuracy is the point of the span.** A drain that took
    // everything in the ring would put every note in a block at its first
    // frame — 2.7 ms of jitter on every hit at 128 frames, which is audible on
    // anything percussive and inaudible on a test that only counts notes.
    let (project, track, _) = session(vec![note(u64::from(PPQ) * 2, u64::from(PPQ), 60)], 0);
    let (bank, slot) = deliver(&project, track, 0, u64::from(PPQ) * SUBTICKS_PER_TICK / 2);
    assert_eq!(
        bank.sounding(slot),
        0,
        "a note on beat three sounded on beat one"
    );
}

#[test]
fn the_placement_transposes_the_notes_and_the_pattern_does_not_move() {
    // ⛔ **`ClipContent::Midi::transpose_semis` is on the PLACEMENT**, which is
    // the whole reason the field is where it is: two clips of one pattern can
    // sit a fifth apart. A scheduler that read the pattern's own pitch would
    // make that unrepresentable in the only place it matters.
    let (project, track, source) = session(vec![note(0, u64::from(PPQ), 60)], 7);
    let (bank, slot) = deliver(&project, track, 0, u64::from(PPQ) * SUBTICKS_PER_TICK / 2);
    let ring = bank.ring(slot).expect("the track has a ring");
    assert!(
        ring.is_down(67),
        "the placement's transposition was ignored"
    );
    assert!(!ring.is_down(60));

    // ⚠ And the pattern itself is untouched: transposing one placement must not
    // transpose every other clip of the same pattern.
    let pattern = project.midi_source(source).expect("the pattern is there");
    assert!(pattern.notes.values().all(|note| note.pitch == 60));
}

#[test]
fn a_note_transposed_off_the_keyboard_is_dropped_rather_than_wrapped() {
    // ⛔ A pitch that wrapped from 127 to 0 is a bass note where a cymbal was —
    // and it would be the loudest thing in the mix.
    let (project, track, _) = session(vec![note(0, u64::from(PPQ), 125)], 12);
    let (bank, slot) = deliver(&project, track, 0, u64::from(PPQ) * SUBTICKS_PER_TICK / 2);
    assert_eq!(bank.sounding(slot), 0, "a note wrapped round the keyboard");
}

#[test]
fn a_muted_clip_delivers_nothing() {
    let (mut project, track, _) = session(vec![note(0, u64::from(PPQ), 60)], 0);
    let clip = project.clips_between(track, 0, u64::MAX)[0].id;
    commit(&mut project, ops::set_clip_muted(clip, true), 5);

    let (bank, slot) = deliver(&project, track, 0, u64::from(PPQ) * SUBTICKS_PER_TICK / 2);
    assert_eq!(bank.sounding(slot), 0, "a muted clip was heard");
}

#[test]
fn a_note_is_pushed_once_however_often_the_worker_runs() {
    // ⛔ **The worker runs fifty times a second over a window a beat wide,
    // and the windows OVERLAP nothing.** Without a high-water mark one hit
    // would be pushed fifty times — a stuck voice and a ring that overflows
    // within a bar.
    //
    // ⚠ **The position ADVANCES**, which the first version of this test did
    // not do: it called `plan_notes` twenty times with the position fixed at
    // zero, so `to == from` and the body was skipped after the first pass. It
    // proved the early-out, not the mark. Found by the Phase Gate 5 review.
    let (project, track, _) = session(vec![note(0, u64::from(PPQ), 60)], 0);
    let mut worker = Playback::new(RATE);
    worker.reproject(&project);
    let slots = worker.slots_needed().max(1);
    let notes = NoteBank::new(slots);
    let Some(slot) = worker.slot_of(track) else {
        panic!("the track was given no stream slot");
    };
    let slot = slot as usize;

    let beat = u64::from(PPQ) * SUBTICKS_PER_TICK;
    // ⚠ Twenty passes at a twentieth of a beat each — the shape `main.rs`
    // runs, where each pass looks a whole beat ahead of a playhead that has
    // barely moved.
    for pass in 0..20_u64 {
        let at = pass * beat / 20;
        worker.plan_notes(&project, &notes, at, at + beat);
    }
    let Some(ring) = notes.ring(slot) else {
        panic!("the track has no ring");
    };
    assert_eq!(
        ring.pending(),
        2,
        "one note became {} events over twenty passes",
        ring.pending()
    );
    assert_eq!(notes.dropped(), 0);
}

#[test]
fn the_events_reach_the_ring_in_time_order() {
    // ⛔ **A far-future event at the head of the ring stops it dead.**
    // `drain_until` breaks on the first event past the span — so one whole note
    // at the top of a bar, whose *off* was pushed before the quarter notes that
    // follow it, blocked every one of them until the playhead reached beat four.
    // Found by the Phase Gate 5 review.
    let bar = u64::from(PPQ) * 4;
    let (project, track, _) = session(
        vec![
            // ⚠ A whole note under three quarter notes: its off is four beats
            // away and lands after every one of theirs.
            note(0, bar, 48),
            note(u64::from(PPQ), u64::from(PPQ) / 2, 60),
            note(u64::from(PPQ) * 2, u64::from(PPQ) / 2, 62),
            note(u64::from(PPQ) * 3, u64::from(PPQ) / 2, 64),
        ],
        0,
    );
    let mut worker = Playback::new(RATE);
    worker.reproject(&project);
    let slots = worker.slots_needed().max(1);
    let notes = NoteBank::new(slots);
    let Some(slot) = worker.slot_of(track) else {
        panic!("the track was given no stream slot");
    };

    let beat = u64::from(PPQ) * SUBTICKS_PER_TICK;
    let mut seen: Vec<u64> = Vec::new();
    let Some(ring) = notes.ring(slot as usize) else {
        panic!("the track has no ring");
    };
    // ⚠ A pass of the worker and then a drain of the span it covers, over
    // and over — which is the two clocks the real product runs.
    for pass in 0..10_u64 {
        let at = pass * beat / 2;
        worker.plan_notes(&project, &notes, at, at + beat);
        let mut out = [wavelyne_audio::notes::NoteEvent::all_off(0); 32];
        let taken = ring.drain_until(at + beat / 2, &mut out);
        for event in out.iter().take(taken) {
            seen.push(event.at_subtick);
        }
    }

    assert!(
        seen.windows(2).all(|pair| pair[0] <= pair[1]),
        "the events came out of order: {seen:?}"
    );
    // ⛔ **And every one of them arrived.** Four notes are eight events; a
    // ring blocked at its head delivers the first two and then nothing.
    assert_eq!(seen.len(), 8, "only {} of eight events arrived", seen.len());
}

#[test]
fn a_seek_abandons_the_notes_of_the_bar_that_was_left() {
    // ⛔ **A seek that moved the audio and left the notes** would play the bar
    // the producer left over the bar they went to.
    let (project, track, _) = session(
        vec![
            note(0, u64::from(PPQ), 60),
            note(u64::from(PPQ) * 3, u64::from(PPQ), 72),
        ],
        0,
    );
    let mut worker = Playback::new(RATE);
    worker.reproject(&project);
    let slots = worker.slots_needed().max(1);
    let notes = NoteBank::new(slots);
    let slot = worker.slot_of(track).expect("the track has a slot") as usize;

    worker.plan_notes(&project, &notes, 0, u64::from(PPQ) * SUBTICKS_PER_TICK);
    assert!(notes.ring(slot).is_some_and(|ring| ring.pending() > 0));

    // ⚠ The producer drags the playhead to beat four.
    let at = u64::from(PPQ) * 3 * SUBTICKS_PER_TICK;
    worker.seek_notes(&notes, at);
    worker.plan_notes(
        &project,
        &notes,
        at,
        at + u64::from(PPQ) * SUBTICKS_PER_TICK,
    );

    let ring = notes.ring(slot).expect("the track has a ring");
    let mut out = [wavelyne_audio::notes::NoteEvent::all_off(0); 16];
    // ⚠ Up to just after the note begins, not to the end of the beat: a span
    // that covered its release would take the *off* as well and the note would
    // correctly be up again.
    let taken = ring.drain_until(at + SUBTICKS_PER_TICK, &mut out);
    assert!(taken > 0, "nothing was delivered after the seek");
    assert!(
        ring.is_down(72),
        "the note at the new position did not sound"
    );
    assert!(!ring.is_down(60), "a note from the abandoned bar sounded");
}

#[test]
fn a_stopped_transport_delivers_nothing() {
    // ⛔ **Only while rolling**, exactly as a player is: a stopped transport
    // that drained its notes would play a pattern the playhead is not moving
    // through.
    let (project, track, _) = session(vec![note(0, u64::from(PPQ), 60)], 0);
    let mut worker = Playback::new(RATE);
    worker.reproject(&project);
    let slots = worker.slots_needed().max(1);
    let notes = std::sync::Arc::new(NoteBank::new(slots));
    let slot = worker.slot_of(track).expect("the track has a slot");
    worker.plan_notes(&project, &notes, 0, u64::from(PPQ) * SUBTICKS_PER_TICK);

    let mut mixer = Mixer::new();
    let channel = mixer.add(ChannelKind::Track, "Keys");
    if let Some(strip) = mixer.get_mut(channel) {
        strip.notes = Some(slot);
    }
    let Ok(mut plan) = mixer.to_graph(256, &mut NoVoices) else {
        panic!("the render plan does not build");
    };
    plan.set_notes(std::sync::Arc::clone(&notes));
    // ⚠ Not rolling.
    plan.set_rolling(false);
    plan.set_span(0, u64::from(PPQ) * SUBTICKS_PER_TICK);

    let input = vec![0.0_f32; 256];
    let mut output = vec![0.0_f32; 512];
    plan.process(
        &input,
        1,
        &mut output,
        2,
        256,
        &wavelyne_audio::meter::Meters::new(4),
        &wavelyne_audio::taps::Taps::none(),
    );
    assert_eq!(notes.sounding(slot as usize), 0);
}
