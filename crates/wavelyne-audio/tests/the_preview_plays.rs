//! ⛔⛔ **THE PREVIEW VOICE, DRIVEN THE WAY THE UI DRIVES IT.**
//!
//! ▶ Every one of these is a thing that would be *silently* wrong: a reverse
//! that played forwards, a loop that stopped, a playhead that did not move, or
//! a one-shot that wrapped round and became a loop nobody asked for. None of
//! them would crash and none would show up in a level meter.

use std::sync::Arc;

use wavelyne_audio::preview::{Direction, Preview, PREVIEW_CHANNELS};

// ⚠ An integration test binary links the whole crate's dependency list.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_dsp as _;
use wavelyne_studio as _;
#[cfg(target_os = "windows")]
use windows as _;

const RATE: f64 = 48_000.0;

/// A ramp, so every frame is distinguishable from every other and a reversed
/// playback is obvious rather than merely plausible.
fn ramp(frames: usize) -> Arc<[f32]> {
    let mut samples = Vec::with_capacity(frames * PREVIEW_CHANNELS);
    for frame in 0..frames {
        let value = frame as f32;
        samples.push(value);
        samples.push(value);
    }
    samples.into()
}

/// Pump one block through and answer the left lane.
fn block(preview: &Preview, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0_f32; frames * PREVIEW_CHANNELS];
    preview.mix(&mut out, PREVIEW_CHANNELS);
    out.iter().step_by(PREVIEW_CHANNELS).copied().collect()
}

#[test]
fn a_loaded_buffer_plays_from_the_start() {
    let preview = Preview::new();
    preview.load(ramp(8), RATE);
    // ⚠ The first block does the handover, so the buffer arrives on it.
    let heard = block(&preview, 8);
    assert_eq!(heard, vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]);
    assert_eq!(preview.position(), 8);
}

#[test]
fn nothing_is_added_when_nothing_is_loaded() {
    // ⛔ An empty preview must be **silent**, not merely quiet: it is summed
    // into the master on every block of every session.
    let preview = Preview::new();
    assert_eq!(block(&preview, 16), vec![0.0; 16]);
}

#[test]
fn the_preview_adds_into_the_output_rather_than_replacing_it() {
    // ⛔⛔ **THE SESSION IS ALREADY IN THAT BUFFER.** The graph has run; this is
    // mixed after it. A `=` where there should be a `+=` would mute the entire
    // song for as long as a preview was playing, and the preview would sound
    // perfect.
    let preview = Preview::new();
    preview.load(ramp(4), RATE);
    let mut out = vec![100.0_f32; 4 * PREVIEW_CHANNELS];
    preview.mix(&mut out, PREVIEW_CHANNELS);
    let left: Vec<f32> = out.iter().step_by(PREVIEW_CHANNELS).copied().collect();
    assert_eq!(left, vec![100.0, 101.0, 102.0, 103.0]);
}

#[test]
fn reverse_plays_it_backwards_and_the_playhead_still_counts_up() {
    // ⛔ Owner instruction: *"Left arrow plays the instrument/sample
    // backwards."* ⚠ And the playhead must still read "how far through", or the
    // waveform fill would run the wrong way.
    let preview = Preview::new();
    preview.load(ramp(6), RATE);
    preview.set_direction(Direction::Reverse);
    let heard = block(&preview, 6);
    assert_eq!(heard, vec![5.0, 4.0, 3.0, 2.0, 1.0, 0.0]);
    assert_eq!(preview.position(), 6, "the playhead ran backwards too");
}

#[test]
fn a_one_shot_stops_at_the_end_rather_than_wrapping() {
    let preview = Preview::new();
    preview.load(ramp(4), RATE);
    let heard = block(&preview, 8);
    assert_eq!(heard, vec![0.0, 1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 0.0]);
    assert!(
        !preview.is_playing(),
        "a one-shot kept playing past its end"
    );
}

#[test]
fn a_loop_wraps_and_keeps_going() {
    let preview = Preview::new();
    preview.load(ramp(4), RATE);
    preview.set_looping(true);
    let heard = block(&preview, 10);
    assert_eq!(
        heard,
        vec![0.0, 1.0, 2.0, 3.0, 0.0, 1.0, 2.0, 3.0, 0.0, 1.0]
    );
    assert!(preview.is_playing(), "a loop stopped");
}

#[test]
fn looping_can_be_turned_off_again_while_it_runs() {
    // ⚠ Owner instruction: *"loop button that can be enabled/disabled."* A
    // toggle that only latched on would strand the producer in a loop.
    //
    // ⚠ **Turned off mid-pass, deliberately.** Doing it exactly on the boundary
    // asserts nothing: the playhead is already at the end there, so stopping is
    // right and would look the same as the toggle being ignored. Here the
    // remaining two frames must still play, and then it must stop.
    let preview = Preview::new();
    preview.load(ramp(4), RATE);
    preview.set_looping(true);
    let first = block(&preview, 2);
    assert_eq!(first, vec![0.0, 1.0]);

    preview.set_looping(false);
    let heard = block(&preview, 8);
    assert_eq!(
        heard,
        vec![2.0, 3.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        "turning the loop off did not let the pass it was in finish"
    );
    assert!(!preview.is_playing(), "it kept looping after the toggle");
}

#[test]
fn stop_rewinds_so_play_starts_it_again() {
    let preview = Preview::new();
    preview.load(ramp(8), RATE);
    let _ = block(&preview, 4);
    assert_eq!(preview.position(), 4);
    preview.stop();
    assert_eq!(preview.position(), 0, "stop left the playhead where it was");
    preview.play();
    let heard = block(&preview, 4);
    assert_eq!(heard, vec![0.0, 1.0, 2.0, 3.0]);
}

#[test]
fn the_seconds_a_ui_would_show_come_out_right() {
    // ⚠ Owner instruction: *"it should have a seconds / total seconds."* The
    // numbers come from here, so they are checked here.
    let preview = Preview::new();
    preview.load(ramp(24_000), RATE);
    let _ = block(&preview, 12_000);
    assert_eq!(preview.frames(), 24_000);
    assert_eq!(preview.sample_rate(), 48_000);
    let elapsed = preview.position() as f64 / f64::from(preview.sample_rate());
    let total = preview.frames() as f64 / f64::from(preview.sample_rate());
    assert!((elapsed - 0.25).abs() < 1e-9, "elapsed {elapsed}");
    assert!((total - 0.5).abs() < 1e-9, "total {total}");
}

#[test]
fn loading_a_second_sound_replaces_the_first_and_bumps_the_generation() {
    let preview = Preview::new();
    preview.load(ramp(4), RATE);
    let first = preview.generation();
    let _ = block(&preview, 2);

    preview.load(ramp(8), RATE);
    assert_ne!(preview.generation(), first, "the generation did not move");
    let heard = block(&preview, 4);
    assert_eq!(
        heard,
        vec![0.0, 1.0, 2.0, 3.0],
        "the old buffer kept playing"
    );
}

#[test]
fn the_outgoing_buffer_is_parked_for_the_app_thread_rather_than_dropped() {
    // ⛔⛔ **FREEING IS ALLOCATING'S TWIN.** Dropping the last `Arc` to a
    // several-second buffer on the audio thread calls the allocator, which is
    // the one thing forbidden there. The retired buffer must come back out.
    let preview = Preview::new();
    preview.load(ramp(4), RATE);
    let _ = block(&preview, 4);
    assert!(preview.take_retired().is_none(), "nothing was replaced yet");

    preview.load(ramp(4), RATE);
    let _ = block(&preview, 4);
    assert!(
        preview.take_retired().is_some(),
        "the replaced buffer was dropped on the audio thread instead of parked"
    );
}

#[test]
fn a_mono_output_still_hears_it() {
    // ⚠ The buffer is always stereo; the device the producer is listening on
    // may not be.
    let preview = Preview::new();
    preview.load(ramp(4), RATE);
    let mut out = vec![0.0_f32; 4];
    preview.mix(&mut out, 1);
    assert_eq!(out, vec![0.0, 1.0, 2.0, 3.0]);
}

#[test]
fn play_after_it_has_finished_plays_it_again_rather_than_doing_nothing() {
    // ⛔⛔ **THE OWNER'S REPORT, 2026-09-05:** *"the play button below the 'File
    // Explorer' should do the same thing as the 'Play Button' inside of the file
    // explorer, they should not differ because right now pressing the play
    // button below the 'File Explorer' doesn't work right."*
    //
    // ⛔ **They differed because only one of them was a play.** The ▶ on a
    // browser row goes through `preview_device` → `Preview::load`, and `load`
    // rewinds. The ▶ under the panel called `play()`, which set a flag — so once
    // a clip had run out, `position` sat at the end, `mix` took its
    // `position >= available` exit on the first block, and the button did
    // nothing with no refusal to explain it.
    let preview = Preview::new();
    preview.load(ramp(4), RATE);

    // Play it right through, so the playhead is sitting at the end.
    let _ = block(&preview, 8);
    assert_eq!(preview.position(), 4, "the fixture did not run to the end");

    // ⛔ **The claim.** Pressing play again makes sound — and makes it from the
    // beginning, which is the same sound the row's ▶ produces.
    preview.play();
    let heard = block(&preview, 4);
    assert_eq!(
        heard,
        vec![0.0, 1.0, 2.0, 3.0],
        "⛔ pressing play on a finished preview produced {heard:?} — the button \
         under the panel does not do what the one in the row does"
    );
}

#[test]
fn play_in_the_middle_carries_on_rather_than_rewinding() {
    // ⛔⛔ **THE HALF A CARELESS FIX BREAKS.** Pause and stop are two controls
    // here on purpose — *"a producer comparing the tail of two samples pauses;
    // one starting the comparison again stops"*. A `play()` that always rewound
    // would silently merge them and take pause away.
    let preview = Preview::new();
    preview.load(ramp(8), RATE);

    let _ = block(&preview, 3);
    preview.pause();
    assert_eq!(preview.position(), 3);

    preview.play();
    let heard = block(&preview, 3);
    assert_eq!(
        heard,
        vec![3.0, 4.0, 5.0],
        "⛔ play after pause rewound — pause and stop have been merged"
    );
}

#[test]
fn a_reversed_preview_that_has_run_out_also_plays_again() {
    // ⚠ **No arm of its own, and this is what proves it.** `position` counts
    // forward in both directions and `mix` mirrors it when reading, so "ran off
    // the end" is one condition — and a reversed clip that has played back to
    // its start reaches `available` here too.
    let preview = Preview::new();
    preview.load(ramp(4), RATE);
    preview.set_direction(Direction::Reverse);

    let _ = block(&preview, 8);
    assert_eq!(preview.position(), 4);

    preview.play();
    let heard = block(&preview, 4);
    assert_eq!(
        heard,
        vec![3.0, 2.0, 1.0, 0.0],
        "⛔ a reversed preview that had finished did not play again"
    );
}
