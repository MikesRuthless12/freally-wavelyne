//! ⛔⛔ **A MIDI CLIP MAKES A SOUND**, and until Phase 7 it did not.
//!
//! `NodeKind::Instrument` has drained its track's notes into silence since
//! Phase 5, under a comment saying exactly why and exactly what would replace
//! it: *"a MIDI clip cannot sound without an instrument, and the stock
//! instruments are TASK-076–TASK-079 in Phase 7. So this task builds the note
//! stream … and Phase 7 puts something at the end of it."*
//!
//! ▶ **This drives the whole path.** A note goes into the bank the worker
//! fills, the transport rolls, the plan drains it, an instrument voices it, and
//! the sample comes out of the master's left output. Every layer between a
//! producer's piano roll and their speakers is in it.
//!
//! ⚠ **Watched red.** Setting `Channel::instrument` to `None` fails
//! `a_note_on_a_track_with_an_instrument_is_heard`; leaving the instrument and
//! dropping the `device` branch from the `Instrument` arm fails it too, while
//! `a_track_with_notes_and_no_instrument_still_drains` keeps passing — which is
//! the pair that tells the two failures apart.

use std::sync::Arc;

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `audio_thread.rs`.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use wavelyne_dsp as _;
use wavelyne_studio as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
#[cfg(target_os = "windows")]
use windows as _;

use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChannelKind, Mixer, NoVoices, StockSlot};
use wavelyne_audio::notes::{NoteBank, NoteEvent};

/// The rate everything here runs at.
const RATE: f64 = 48_000.0;
/// Subticks per block, so the span advances by something realistic.
const SPAN: u64 = 480;

/// A mixer with one track that has a note stream and, optionally, an
/// instrument.
fn session(instrument: Option<&str>) -> Mixer {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let track = mixer.add(ChannelKind::Track, "Keys");
    match mixer.get_mut(track) {
        Some(strip) => {
            strip.notes = Some(0);
            strip.instrument = instrument.map(|type_id| {
                StockSlot {
                    type_id: type_id.to_owned(),
                    params: Vec::new(),
                    state: Vec::new(),
                    samples: Vec::new(),
                    key: None,
                }
                .into()
            });
        }
        None => panic!("the channel that was just added is not there"),
    }
    mixer
}

/// A bank whose only stream holds one held note from the top.
fn bank_with_a_note() -> Arc<NoteBank> {
    let bank = NoteBank::new(1);
    if let Some(ring) = bank.ring(0) {
        ring.push(&[NoteEvent::on(0, 60, 100)]);
    }
    Arc::new(bank)
}

/// Render `blocks` blocks and answer the master's left output.
fn render(mixer: &Mixer, bank: &Arc<NoteBank>, blocks: usize) -> Vec<f32> {
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_notes(Arc::clone(bank));
    plan.set_rolling(true);
    let meters = Meters::new(8);
    let frames = 256;
    let input = vec![0.0_f32; frames];
    let mut out = Vec::with_capacity(blocks * frames);
    for block in 0..blocks {
        // ⚠ The span advances, or the ring is drained once and never again.
        let from = block as u64 * SPAN;
        plan.set_span(from, from + SPAN);
        let mut output = vec![0.0_f32; frames * 2];
        let rendered = plan.process(
            &input,
            1,
            &mut output,
            2,
            frames,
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
fn a_note_on_a_track_with_an_instrument_is_heard() {
    // ⛔ **The one that matters, and the one that could not have passed before
    // Phase 7.**
    let mixer = session(Some("modelled_synth"));
    let heard = render(&mixer, &bank_with_a_note(), 40);
    let level = peak(&heard);
    assert!(level > 0.001, "the note was silent: {level}");
    assert!(
        heard.iter().all(|sample| sample.is_finite()),
        "the instrument rendered a NaN into the mix"
    );
}

#[test]
fn a_track_with_notes_and_no_instrument_still_drains() {
    // ⚠ **An ordinary state**: a producer draws a part before choosing a sound.
    // It must be silent — and it must still DRAIN, or the notes pile up and all
    // sound at once the moment an instrument is added.
    let mixer = session(None);
    let bank = bank_with_a_note();
    let silent = render(&mixer, &bank, 40);
    assert_eq!(
        peak(&silent),
        0.0,
        "a track with no instrument made a sound"
    );

    // The ring has been read: nothing is waiting to be replayed.
    let ring = bank.ring(0).expect("a stream");
    let mut scratch = vec![NoteEvent::all_off(0); 16];
    assert_eq!(
        ring.drain_until(u64::MAX, &mut scratch),
        0,
        "the notes were never drained, so they would all sound at once later"
    );
}

#[test]
fn a_stopped_transport_makes_no_sound_from_a_pattern() {
    // ⚠ The rule every generating node in this crate follows: a stopped
    // transport that drained its notes would play a pattern the playhead is not
    // moving through.
    let mixer = session(Some("modelled_synth"));
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_notes(bank_with_a_note());
    plan.set_rolling(false);
    let meters = Meters::new(8);
    let input = vec![0.0_f32; 256];
    let mut output = vec![0.0_f32; 512];
    for block in 0..40 {
        let from = block as u64 * SPAN;
        plan.set_span(from, from + SPAN);
        plan.process(
            &input,
            1,
            &mut output,
            2,
            256,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
    }
    assert_eq!(peak(&output), 0.0, "a stopped transport played the pattern");
}

#[test]
fn an_instrument_this_build_does_not_have_is_silent_rather_than_broken() {
    // ⚠ A `.wavelyne` file naming an instrument from a later version, or one of
    // the thirteen that are declared and not written.
    let mixer = session(Some("multisampler"));
    let plan = mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices);
    assert!(plan.is_ok(), "a missing instrument broke the plan");
    let heard = render(&mixer, &bank_with_a_note(), 20);
    assert_eq!(peak(&heard), 0.0);
}

#[test]
fn the_instrument_is_in_the_rack_and_the_effects_are_after_it() {
    // ⛔ § 2.4a's order, as a property of the built plan: the instrument is on
    // the node that drains the notes and the effects are inserts after the sum.
    let mut mixer = session(Some("modelled_synth"));
    let track = mixer
        .channels()
        .iter()
        .find(|channel| channel.kind == ChannelKind::Track)
        .map(|channel| channel.id)
        .expect("a track");
    match mixer.get_mut(track) {
        Some(strip) => {
            strip.chain = vec![StockSlot {
                type_id: "channel_strip".to_owned(),
                params: Vec::new(),
                state: Vec::new(),
                samples: Vec::new(),
                key: None,
            }
            .into()];
        }
        None => panic!("the track went missing"),
    }
    let plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    // The instrument is built first, because its node is built first.
    assert_eq!(plan.device_type_ids(), ["modelled_synth", "channel_strip"]);
}
