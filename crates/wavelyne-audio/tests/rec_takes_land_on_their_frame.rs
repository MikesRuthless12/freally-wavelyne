//! ⛔⛔ **A TAKE BEGINS AND ENDS ON THE FRAME THE TRANSPORT SAYS** — CRPA10.
//!
//! ▶ The record tap asked `should_write` ONCE PER BLOCK, with the playhead where
//! the block ENDED, after `advance`. So:
//! - a count-in's handover block went into the take WHOLE, count-in frames and
//!   all, and the take was placed at the record point — the performance slid
//!   late by up to a block against the grid;
//! - a punch-in block went in whole too, frames before the punch included;
//! - the punch-out block was DROPPED, frames before the punch-out included.
//!
//! ⚠ Driven through `engine::render_block` with an input whose every sample is
//! its own frame number, so the take says exactly which frames it holds.

// ⚠ An integration test binary links the whole crate's dependency list —
// see the note in `audio_thread.rs`.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use wavelyne_dsp as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
#[cfg(target_os = "windows")]
use windows as _;

use std::sync::Arc;

use wavelyne_audio::capture::{CapturedNote, NoteCapture};
use wavelyne_audio::click::Metronome;
use wavelyne_audio::engine::{render_block, Block, Controls, RecordTap};
use wavelyne_audio::graph::{GraphBuilder, NodeKind, RenderPlan};
use wavelyne_audio::live::LiveNotes;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::midi::Message;
use wavelyne_audio::record::{Arm, Punch, SampleRing};
use wavelyne_audio::schedule::{self, AudioSide, Scheduler};
use wavelyne_audio::taps::Taps;
use wavelyne_audio::transport::{
    CountIn, LoopRegion, State, TempoMap, Timing, Transport, SUBTICKS_PER_QUARTER,
    SUBTICKS_PER_TICK,
};

/// One block. ⚠ Not a divisor of anything below, so every boundary under test
/// lands inside a block rather than on its edge.
const FRAMES: usize = 512;

/// Subticks a frame moves at 120 BPM and 48 kHz.
const RATE: f64 = 2_621.44;

struct Rig {
    audio: AudioSide<RenderPlan>,
    timing: AudioSide<Timing>,
    transport: Transport,
    controls: Arc<Controls>,
    meters: Arc<Meters>,
    _plans: Scheduler<RenderPlan>,
    _timings: Scheduler<Timing>,
    click: Metronome,
    arm: Arm,
    ring: SampleRing,
    /// ⚠ The armed track's live notes, and what its capture kept — the MIDI
    /// take recorded beside the audio one.
    live: Arc<LiveNotes>,
    capture: Arc<NoteCapture>,
    /// The next input frame's number.
    clock: usize,
}

fn rig() -> Rig {
    let (plans, audio) = schedule::channel();
    let mut builder = GraphBuilder::new();
    // ⚠ An armed MIDI track with nothing to voice it: silent, and capturing.
    let (keys, _) = builder.add_instrument_routed(
        0,
        None,
        Vec::new(),
        48_000.0,
        FRAMES,
        0,
        None,
        None,
        true,
        true,
    );
    builder.add(NodeKind::Emit { channel: 0 }, &[keys]);
    builder.add(NodeKind::Emit { channel: 1 }, &[keys]);
    let live = Arc::new(LiveNotes::new(1));
    let capture = Arc::new(NoteCapture::new());
    match builder.build(FRAMES) {
        Ok(mut plan) => {
            plan.set_live(Arc::clone(&live));
            plan.set_capture(Arc::clone(&capture));
            plans.publish(Box::new(plan));
        }
        Err(error) => panic!("a silent graph does not build: {error:?}"),
    }
    let (timings, timing) = schedule::channel();
    let arm = Arm::default();
    arm.set_armed(true);
    Rig {
        audio,
        timing,
        transport: Transport::new(48_000),
        controls: Arc::new(Controls::default()),
        meters: Arc::new(Meters::new(2)),
        _plans: plans,
        _timings: timings,
        click: Metronome::new(),
        arm,
        ring: SampleRing::new(1 << 20),
        live,
        capture,
        clock: 0,
    }
}

impl Rig {
    fn block(&mut self) {
        #[allow(clippy::cast_precision_loss)]
        let input: Vec<f32> = (self.clock..self.clock + FRAMES)
            .map(|n| n as f32)
            .collect();
        let mut output = vec![0.0_f32; FRAMES * 2];
        render_block(
            &mut self.audio,
            &mut self.timing,
            &mut self.transport,
            &self.controls,
            &self.meters,
            &Taps::none(),
            Block {
                input: &input,
                input_channels: 1,
                output: &mut output,
                output_channels: 2,
            },
            Some(RecordTap {
                arm: &self.arm,
                ring: &self.ring,
            }),
            &mut self.click,
        );
        self.clock += FRAMES;
    }

    /// A key pressed by hand, heard at the top of the next block.
    fn press(&self, note: u8) {
        assert!(self.live.push(
            0,
            Message::NoteOn {
                note,
                velocity: 100
            }
        ));
    }

    /// The MIDI take's note-ons: where each landed, in subticks, by pitch.
    fn struck(notes: &[CapturedNote]) -> Vec<(u8, u64)> {
        notes
            .iter()
            .filter_map(|captured| match captured.message {
                Message::NoteOn { note, .. } => Some((note, captured.at_subtick)),
                _ => None,
            })
            .collect()
    }

    /// Everything the take holds, as frame numbers.
    fn take(&self) -> Vec<usize> {
        let mut out = vec![0.0_f32; self.ring.len()];
        let taken = self.ring.drain(&mut out);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        out[..taken].iter().map(|sample| *sample as usize).collect()
    }
}

/// The subtick a frame of a take recorded from zero sits at.
fn at(frame: usize) -> u64 {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    {
        (frame as f64 * RATE) as u64
    }
}

/// ⛔⛔ **THE COUNT-IN HANDS OVER ON ITS OWN FRAME, NOT THE BLOCK'S.**
#[test]
fn a_count_in_take_begins_on_the_record_point() {
    let mut rig = rig();
    // Record from bar 3 (eight quarters in) with one bar of count-in: the
    // playhead steps back a bar and reaches the record point 96 000 frames
    // later — frame 256 of the 188th block.
    rig.transport.locate(8 * SUBTICKS_PER_QUARTER);
    rig.controls.set_count_in(CountIn::bars(1));
    rig.controls.record();
    for _ in 0..200 {
        rig.block();
    }

    let take = rig.take();
    let first = *take.first().expect("the take is empty");
    assert!(
        first.abs_diff(96_000) <= 1,
        "⛔ the take's first sample is input frame {first}, and the playhead reached the record \
         point at frame 96000 — the count-in's handover block went in whole"
    );
    // ⚠ And continuously from there: nothing dropped, nothing doubled.
    assert!(
        take.windows(2).all(|pair| pair[1] == pair[0] + 1),
        "the take has a gap or a repeat"
    );
    assert_eq!(*take.last().expect("some"), 200 * FRAMES - 1);
}

/// ⛔⛔ **A PUNCH WRITES EXACTLY ITS OWN FRAMES** — from the punch-in, which
/// lands inside a block, to the punch-out, which lands inside another.
///
/// ⚠ **To the frame, give or take one.** A `Span` carries its start in whole
/// subticks; the transport also carries a fraction of a subtick between
/// chunks, and the tap cannot see it — so a boundary that falls EXACTLY on a
/// frame can be taken one frame late. That is 21 µs. The defect was a whole
/// block: frame 512 for a punch at 1 000, and the punch-out block dropped.
/// ⚠ The punch sits on tick boundaries, as the app sets it, and at 120 BPM and
/// 48 kHz every tick is exactly 25 frames — the worst case for that rounding.
#[test]
fn a_punch_writes_exactly_the_frames_inside_it() {
    let mut rig = rig();
    assert_eq!(
        at(1_000),
        40 * SUBTICKS_PER_TICK,
        "the fixture is off the tick grid"
    );
    assert!(rig.arm.set_punch(Some(Punch {
        start: at(1_000),
        end: at(5_000),
    })));
    rig.controls.record();
    for _ in 0..16 {
        rig.block();
    }

    let take = rig.take();
    let first = take.first().copied().unwrap_or(0);
    let last = take.last().copied().unwrap_or(0);
    assert!(
        (1_000..=1_001).contains(&first),
        "⛔ the take begins at input frame {first} for a punch-in at frame 1000 — the punch-in \
         block went in whole, frames before the punch included"
    );
    assert!(
        (4_999..=5_000).contains(&last),
        "⛔ the take ends at input frame {last} for a punch-out at frame 5000 — the punch-out \
         block was dropped, frames before the punch-out included"
    );
    assert!(
        take.windows(2).all(|pair| pair[1] == pair[0] + 1),
        "the take has a gap or a repeat"
    );
    assert!(
        take.len().abs_diff(4_000) <= 1,
        "the punch is 4 000 frames long and the take is {}",
        take.len()
    );
}

/// ⛔⛔ **A COUNT-IN WITH NO ROOM BEHIND IT PARKS, AND THE TAKE BEGINS WHERE THE
/// COUNT ENDS** — the parked pre-roll, which had no case here.
///
/// ⚠ Record at bar 1 with a bar of count-in: there is nothing to step back
/// into, so the bar is counted with the playhead parked at zero, and the take
/// begins the frame the count ends — 96 000 frames in, which is inside a block.
#[test]
fn a_parked_count_in_take_begins_where_the_count_ends() {
    let mut rig = rig();
    rig.controls.set_count_in(CountIn::bars(1));
    rig.controls.record();
    for _ in 0..200 {
        rig.block();
    }
    let take = rig.take();
    let first = *take.first().expect("the take is empty");
    assert!(
        first.abs_diff(96_000) <= 1,
        "⛔ the take's first sample is input frame {first}; the parked count ended at 96000"
    );
    assert!(
        take.windows(2).all(|pair| pair[1] == pair[0] + 1),
        "the take has a gap or a repeat"
    );
    assert_eq!(*take.last().expect("some"), 200 * FRAMES - 1);
}

/// ⛔⛔ **R1 (review item 3) — A TAKE RUNS STRAIGHT ON PAST THE LOOP'S END,
/// AUDIO AND MIDI ALIKE.** Owner's decision, 2026-09-25: loop off while
/// recording.
///
/// ▶ With the loop on, the transport wrapped under a take: the audio tap wrote
/// every pass back to back while the MIDI capture stamped each note with the
/// WRAPPED position — so a note played on the second pass landed on the
/// first, and the two takes of one performance disagreed about where it was.
#[test]
fn a_take_ignores_the_loop_audio_and_midi_alike() {
    let mut rig = rig();
    // A one-beat loop — 24 000 frames — around where recording starts.
    rig.transport.set_loop(Some(LoopRegion {
        start: 0,
        end: 960,
        enabled: true,
    }));
    rig.controls.record();
    for block in 0..100 {
        if block == 80 {
            // 40 960 frames in: well past the loop's end.
            rig.press(67);
        }
        rig.block();
    }
    assert_eq!(rig.controls.state(), State::Recording);
    assert!(
        rig.controls.position() > 960 * SUBTICKS_PER_TICK,
        "⛔ the take wrapped at the loop's end — the playhead is at {}",
        rig.controls.position()
    );

    let take = rig.take();
    assert_eq!(
        take.len(),
        100 * FRAMES,
        "the audio take is not the whole run"
    );
    assert!(
        take.windows(2).all(|pair| pair[1] == pair[0] + 1),
        "the audio take has a gap or a repeat"
    );

    let struck = Rig::struck(&rig.capture.drain());
    assert_eq!(struck.len(), 1, "the MIDI take kept {struck:?}");
    let (_, landed) = struck[0];
    assert!(
        landed.abs_diff(at(80 * FRAMES)) <= SUBTICKS_PER_TICK,
        "⛔ the note played 40 960 frames into the take landed at subtick {landed}, not {} — \
         the MIDI take folded onto the loop while the audio ran on",
        at(80 * FRAMES)
    );
}

/// ⛔⛔ **R1 (review item 11) — A NOTE PLAYED IN THE COUNT-IN'S LAST BLOCK IS
/// NOT IN THE TAKE.**
///
/// ▶ The engine writes the whole span a count-in hands over in, so the
/// capture keeps what arrived at the top of that block — BEFORE the record
/// point — and with no punch nothing filtered it: `take_gesture` measured it
/// from the record point with a saturating subtraction, and a note from the
/// count-in landed on the take's first tick. The audio take begins on the
/// record point's own frame.
#[test]
fn a_note_played_in_the_count_ins_last_block_is_not_in_the_take() {
    let mut rig = rig();
    rig.transport.locate(8 * SUBTICKS_PER_QUARTER);
    rig.controls.set_count_in(CountIn::bars(1));
    rig.controls.record();
    for block in 0..200 {
        match block {
            // The handover block: the record point is its frame 256.
            187 => rig.press(60),
            // Well inside the take.
            190 => rig.press(64),
            _ => {}
        }
        rig.block();
    }
    let record_from = rig.controls.record_from();
    assert_eq!(record_from, 8 * SUBTICKS_PER_QUARTER);
    let captured = rig.capture.drain();
    // ⚠ The mechanism: the engine DID keep the count-in's note, before the
    // record point — so the filter below is what the take depends on.
    assert!(
        Rig::struck(&captured)
            .iter()
            .any(|&(note, landed)| note == 60 && landed < record_from),
        "the fixture's count-in note was never captured, so this proves nothing: {captured:?}"
    );

    // ⚠ `for_take` is the hard cut, with no grace — see the test below for
    // what a take made through the grace keeps.
    let take = wavelyne_audio::capture::for_take(captured, record_from, None);
    let struck = Rig::struck(&take);
    assert_eq!(
        struck.iter().map(|&(note, _)| note).collect::<Vec<_>>(),
        vec![64],
        "⛔ the MIDI take kept a note from the count-in: {struck:?}"
    );
}

/// ⛔⛔ **F1, final review of 2026-09-25 (item 2) — A NOTE HEARD JUST AHEAD OF
/// THE RECORD POINT LANDS ON IT: NOT BEFORE IT, AND NOT NOWHERE.**
///
/// ▶ The same handover as above. The key is heard at the top of the handover
/// block, 256 frames (5 ms) ahead of the record point — the anticipation every
/// player puts on a downbeat — and R1's hard cut dropped it, so the first note
/// of the phrase was missing from the take. ⚠ Inside the grace (a block or
/// 30 ms, whichever is longer) it is kept, and put on the record point.
#[test]
fn a_note_played_just_ahead_of_the_record_point_lands_on_it() {
    let mut rig = rig();
    rig.transport.locate(8 * SUBTICKS_PER_QUARTER);
    rig.controls.set_count_in(CountIn::bars(1));
    rig.controls.record();
    for block in 0..200 {
        match block {
            // The handover block: the record point is its frame 256.
            187 => rig.press(60),
            190 => rig.press(64),
            _ => {}
        }
        rig.block();
    }
    let record_from = rig.controls.record_from();
    let captured = rig.capture.drain();
    assert!(
        Rig::struck(&captured)
            .iter()
            .any(|&(note, landed)| note == 60 && landed < record_from),
        "the fixture's anticipated note was not heard before the record point: {captured:?}"
    );

    let grace = wavelyne_audio::capture::grace(
        &TempoMap::default(),
        record_from / SUBTICKS_PER_TICK,
        48_000,
        FRAMES,
    );
    let take = wavelyne_audio::capture::for_take_with_grace(captured, record_from, None, grace);
    let struck = Rig::struck(&take);
    assert_eq!(
        struck.first(),
        Some(&(60, record_from)),
        "⛔ the note played just ahead of the record point is not on it: {struck:?}"
    );
    assert!(
        struck
            .iter()
            .any(|&(note, landed)| note == 64 && landed > record_from),
        "the note inside the take moved: {struck:?}"
    );
    assert_eq!(struck.len(), 2, "{struck:?}");
}
