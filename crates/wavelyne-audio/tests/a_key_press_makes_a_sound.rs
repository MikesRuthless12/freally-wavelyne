//! ⛔⛔ **A KEY PRESS MAKES A SOUND**, and until now nothing in Wavelyne could.
//!
//! ▶ **`wavelyne_audio::midi` was built, tested, and referenced by no crate outside
//! `wavelyne-audio`.** `ports()`, `Input::open()`, `EventQueue`, `Filter`,
//! `decode()` — all correct, and **nothing in the product ever opened a MIDI
//! port**. `NoteBank` carries the arrangement's notes and is filled only by the
//! playback worker, from clips. So there was no path at all from a gesture to an
//! instrument: not from a virtual keyboard, not from a hardware one.
//!
//! ⚠ **Eighth instance of this project's signature defect** — a mechanism that
//! is correct with nothing calling it — and the fourth found in one session,
//! after `Arm::set_punch`, `Context::lookahead` and `Context::seed`.
//!
//! ## ⛔ The condition that is the whole point
//!
//! A clip's notes are drained **only while the transport rolls**; a stopped
//! transport that drained them would play a pattern the playhead is not moving
//! through. ⛔ **A live note is the opposite.** Pressing a key is how a producer
//! auditions a sound *before* they record anything, so it must sound with the
//! transport stopped — and `a_key_sounds_with_the_transport_stopped` is the
//! assertion that says so.
//!
//! ⚠ **Watched red, and this is what it actually did.** Replacing the graph's
//! `self.live` with `None` fails exactly two of these —
//! `a_key_press_reaches_the_instrument_and_is_heard` and
//! `a_key_sounds_with_the_transport_stopped` — while the other four keep
//! passing.
//!
//! ⛔ **That the other four survive is the point, not a weakness.** Three of
//! them assert an ABSENCE (a clip stays silent while stopped, another channel
//! stays silent, a plan with no queue does not panic) and an absence is
//! trivially true of a path that does nothing. ⚠ `letting_go_stops_the_note`
//! passes under sabotage too, for the same reason: silence has no tail. **So
//! the two that fail are the only two carrying the claim**, and the pairing is
//! what tells "the live path is broken" from "the clip path leaked".

use std::sync::Arc;

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `audio_thread.rs`.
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

use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::live::{LiveNotes, Target};
use wavelyne_audio::meter::Meters;
use wavelyne_audio::midi::Message;
use wavelyne_audio::mixer::{ChannelKind, Mixer, NoVoices, StockSlot};
use wavelyne_audio::notes::{NoteBank, NoteEvent};

/// The rate everything here runs at.
const RATE: f64 = 48_000.0;
/// Subticks per block.
const SPAN: u64 = 480;
/// Frames per block.
const FRAMES: usize = 256;

/// A mixer with one track carrying an instrument, and **the lane its live
/// notes go to**.
///
/// ⛔ **The lane is asked for rather than assumed, and the first version of
/// this file assumed it.** `Mixer::new()` creates the MASTER at index 0, so a
/// track added afterwards is index 1 — and a live note pushed to channel 0 goes
/// to the master, which has no instrument, and is silent. ⚠ The test failed for
/// exactly that reason and the code was right; hard-coding it would have made
/// the next person debug the same thing.
///
/// ⛔⛔ **And asked of `Target`, the way the product asks — not of
/// `Mixer::index_of`** (H2 item 1). This used the index directly, which is the
/// one thing the product never did: `sync_arm` pushed `ChannelId.0`. In a fresh
/// mixer the two are equal, so this file could not see the difference. A
/// channel is now added and removed first, so the track's id and its position
/// DISAGREE, and the lane comes from `Target::follow` and `Target::lane_of`.
fn session() -> (Mixer, usize) {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let gone = mixer.add(ChannelKind::Track, "Gone");
    let track = mixer.add(ChannelKind::Track, "Keys");
    assert!(mixer.remove(gone));
    match mixer.get_mut(track) {
        Some(strip) => {
            strip.notes = Some(0);
            strip.instrument = Some(
                StockSlot {
                    type_id: "crucible".to_owned(),
                    params: Vec::new(),
                    state: Vec::new(),
                    samples: Vec::new(),
                    key: None,
                }
                .into(),
            );
        }
        None => panic!("the channel that was just added is not there"),
    }
    let target = Target::new(4);
    target.follow(&mixer);
    let Some(lane) = target.lane_of(track) else {
        panic!("the channel that was just added has no lane");
    };
    assert_eq!(
        Some(lane),
        mixer.index_of(track),
        "the lane is not the position the graph drains"
    );
    assert_ne!(
        usize::try_from(track.0).ok(),
        Some(lane),
        "the id and the lane agree, so this file cannot tell them apart"
    );
    (mixer, lane)
}

/// ⛔ **Render through the real plan**, with the live queue attached exactly as
/// `publish_plan` attaches it.
///
/// `rolling` is the experiment: a live note must sound either way.
fn render(
    mixer: &Mixer,
    live: &Arc<LiveNotes>,
    bank: Option<&Arc<NoteBank>>,
    rolling: bool,
    blocks: usize,
) -> Vec<f32> {
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_live(Arc::clone(live));
    if let Some(bank) = bank {
        plan.set_notes(Arc::clone(bank));
    }
    plan.set_rolling(rolling);
    let meters = Meters::new(8);
    let input = vec![0.0_f32; FRAMES];
    let mut out = Vec::with_capacity(blocks * FRAMES);
    for block in 0..blocks {
        // ⚠ **The span advances only while rolling**, which is what a stopped
        // transport actually does — and is what makes the stopped case a real
        // test rather than a rolling one with a flag turned off.
        let from = if rolling { block as u64 * SPAN } else { 0 };
        let to = if rolling { from + SPAN } else { 0 };
        plan.set_span(from, to);
        let mut output = vec![0.0_f32; FRAMES * 2];
        let rendered = plan.process(
            &input,
            1,
            &mut output,
            2,
            FRAMES,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        for frame in 0..rendered {
            out.push(output[frame * 2]);
        }
    }
    out
}

/// The peak of a rendered block.
fn peak(signal: &[f32]) -> f32 {
    signal
        .iter()
        .fold(0.0_f32, |acc, sample| acc.max(sample.abs()))
}

#[test]
fn a_key_press_reaches_the_instrument_and_is_heard() {
    // ⛔⛔ **THE GATE.** A note pushed into the live queue by a gesture comes
    // out of the master's left output.
    let (mixer, channel) = session();
    let live = Arc::new(LiveNotes::new(4));
    assert!(live.push(
        channel,
        Message::NoteOn {
            note: 60,
            velocity: 100
        }
    ));

    let heard = render(&mixer, &live, None, true, 40);
    let level = peak(&heard);
    assert!(level > 0.001, "the key was silent: {level}");
    assert!(
        heard.iter().all(|sample| sample.is_finite()),
        "the live path produced a NaN"
    );
}

#[test]
fn a_key_sounds_with_the_transport_stopped() {
    // ⛔⛔ **THE CONDITION THAT IS THE WHOLE POINT.** A clip's notes must NOT
    // drain while stopped; a key press must. Pressing a key is how a producer
    // auditions a sound before recording anything, and a keyboard that only
    // worked during playback would be a keyboard nobody could use to choose a
    // sound.
    let (mixer, channel) = session();
    let live = Arc::new(LiveNotes::new(4));
    live.push(
        channel,
        Message::NoteOn {
            note: 60,
            velocity: 100,
        },
    );

    let heard = render(&mixer, &live, None, false, 40);
    let level = peak(&heard);
    assert!(
        level > 0.001,
        "a key pressed with the transport stopped was silent: {level}"
    );
}

#[test]
fn a_clip_note_still_does_not_sound_while_stopped() {
    // ⛔ **The other half of the same rule, and it must stay true.** The live
    // path is drained unconditionally; the CLIP path is not. A change that
    // drained both would make a stopped session play its own arrangement.
    let (mixer, _channel) = session();
    let live = Arc::new(LiveNotes::new(4));
    let bank = NoteBank::new(1);
    if let Some(ring) = bank.ring(0) {
        ring.push(&[NoteEvent::on(0, 60, 100)]);
    }
    let bank = Arc::new(bank);

    let heard = render(&mixer, &live, Some(&bank), false, 40);
    let level = peak(&heard);
    assert!(
        level < 1e-6,
        "a clip's note sounded with the transport stopped: {level}"
    );
}

#[test]
fn letting_go_stops_the_note() {
    // ⛔ A keyboard that could not release is a stuck note, which is the one
    // failure a producer cannot work around.
    let (mixer, channel) = session();
    let live = Arc::new(LiveNotes::new(4));
    live.push(
        channel,
        Message::NoteOn {
            note: 60,
            velocity: 100,
        },
    );
    live.push(
        channel,
        Message::NoteOff {
            note: 60,
            velocity: 0,
        },
    );

    // ⚠ Long enough for the release to run out. `Crucible`'s envelope is the
    // patch's, so this is measured on the tail rather than assumed.
    let heard = render(&mixer, &live, None, false, 200);
    let tail = &heard[heard.len() / 2..];
    let level = peak(tail);
    assert!(
        level < 0.01,
        "the note was still sounding after its release: {level}"
    );
}

#[test]
fn a_note_on_another_channel_does_not_sound_this_one() {
    // ⚠ The failure this catches is a queue shared across strips, which sounds
    // every armed instrument at once — and would be inaudible in a session with
    // one track, which is every test but this one.
    let (mixer, channel) = session();
    let live = Arc::new(LiveNotes::new(4));
    // ⚠ A channel this mixer's single track is NOT — worked out from its own
    // index rather than picked, so it stays wrong if the layout changes.
    live.push(
        channel + 1,
        Message::NoteOn {
            note: 60,
            velocity: 100,
        },
    );

    let heard = render(&mixer, &live, None, false, 40);
    let level = peak(&heard);
    assert!(
        level < 1e-6,
        "a note meant for another strip sounded here: {level}"
    );
}

#[test]
fn a_plan_with_no_live_queue_still_renders() {
    // ⚠ The state every plan is in before anything is attached. A plan that
    // panicked here would take the audio thread with it on the first block of
    // every session.
    let (mixer, _channel) = session();
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_rolling(false);
    let meters = Meters::new(8);
    let input = vec![0.0_f32; FRAMES];
    let mut output = vec![0.0_f32; FRAMES * 2];
    let rendered = plan.process(
        &input,
        1,
        &mut output,
        2,
        FRAMES,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );
    assert_eq!(rendered, FRAMES);
    assert!(output.iter().all(|sample| sample.is_finite()));
}
