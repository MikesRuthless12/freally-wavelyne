//! ⛔⛔ **A NOTE THAT WAS SOUNDING STOPS WHEN THE TRANSPORT STOPS OR MOVES** —
//! CRPA4, which had to ship with ST1.
//!
//! ▶ Three doors and none of them told the instrument anything:
//! - a **seek** only cleared the note ring's counters — no all-off reached the
//!   voices the seek abandoned;
//! - nothing sent an all-off on the **rolling → stopped** edge;
//! - on a **loop wrap** the pre-wrap span was clamped to zero width, so every
//!   note-off between the playhead and the loop's end was never drained.
//!
//! ⚠ Latent while every rebuild built a fresh instrument (the rebuild itself
//! silenced the stuck note sooner or later). ST1 keeps the instrument alive
//! across rebuilds, so these became notes that sound for ever.
//!
//! ⚠ **Watched red** (2026-09-24): with the all-off lead removed from the
//! `Instrument` arm, the edge/jump detection removed from `set_rolling` /
//! `set_span`, the all-off removed from `NoteRing::drain_until`, and the wrapped
//! span clamped back to `to.max(from)`, each test below fails on its own door.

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

use wavelyne_audio::graph::RenderPlan;
use wavelyne_audio::live::LiveNotes;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::midi::Message;
use wavelyne_audio::mixer::{ChannelKind, Mixer, NoVoices, StockSlot};
use wavelyne_audio::notes::{NoteBank, NoteEvent};
use wavelyne_audio::schedule::{self, AudioSide, Scheduler};
use wavelyne_audio::transport::{PPQ, SUBTICKS_PER_TICK};

/// One block.
const FRAMES: usize = 256;

/// How far one block moves the playhead: ten ticks, in subticks.
const SPAN: u64 = 10 * SUBTICKS_PER_TICK;

/// How many blocks a released voice is given to die away (~1.4 s).
const RELEASE_BLOCKS: usize = 256;

/// A mixer with one MIDI track voiced by a stock synth, draining note slot 0.
fn keys() -> Mixer {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    let track = mixer.add(ChannelKind::Track, "Keys");
    match mixer.get_mut(track) {
        Some(strip) => {
            strip.notes = Some(0);
            strip.instrument = Some(
                StockSlot {
                    type_id: "crucible".to_owned(),
                    params: Vec::new(),
                    state: Vec::new(),
                    samples: Vec::new(),
                    key: Some([7; 16]),
                }
                .into(),
            );
        }
        None => panic!("the channel that was just added is not there"),
    }
    mixer
}

/// A plan playing `keys()`, with its playhead, and the ring it drains.
struct Playing {
    plan: RenderPlan,
    bank: Arc<NoteBank>,
    at: u64,
}

impl Playing {
    /// A C held from the top: an ON and no OFF.
    fn holding_a_note() -> Self {
        let mut plan = match keys().to_graph(FRAMES, &mut NoVoices) {
            Ok(plan) => plan,
            Err(error) => panic!("the plan did not build: {error:?}"),
        };
        let bank = Arc::new(NoteBank::new(1));
        if let Some(ring) = bank.ring(0) {
            ring.push(&[NoteEvent::on(0, 60, 110)]);
        }
        plan.set_notes(Arc::clone(&bank));
        let mut playing = Self { plan, bank, at: 0 };
        let _ = playing.roll(24);
        playing
    }

    /// Renders one block with the transport as it is, answering its energy.
    fn block(&mut self, rolling: bool) -> f64 {
        self.plan.set_rolling(rolling);
        let to = if rolling { self.at + SPAN } else { self.at };
        self.plan.set_span(self.at, to);
        self.at = to;
        let input = [0.0_f32; FRAMES];
        let mut output = [0.0_f32; FRAMES * 2];
        let rendered = self.plan.process(
            &input,
            1,
            &mut output,
            2,
            FRAMES,
            &Meters::new(4),
            &wavelyne_audio::taps::Taps::none(),
        );
        output[..rendered * 2]
            .iter()
            .map(|s| f64::from(*s) * f64::from(*s))
            .sum()
    }

    /// `blocks` rolling blocks; answers the energy of the last four.
    fn roll(&mut self, blocks: usize) -> f64 {
        (0..blocks)
            .map(|at| (at, self.block(true)))
            .filter(|(at, _)| at + 4 >= blocks)
            .map(|(_, energy)| energy)
            .sum()
    }

    /// `blocks` stopped blocks; answers the energy of the last four.
    fn stopped(&mut self, blocks: usize) -> f64 {
        (0..blocks)
            .map(|at| (at, self.block(false)))
            .filter(|(at, _)| at + 4 >= blocks)
            .map(|(_, energy)| energy)
            .sum()
    }
}

/// ⛔ The fixture has to be holding its note, or silence proves nothing.
/// Answers the level a stopped note is judged against: a thousandth of it.
fn still_sounding(energy: f64) -> f64 {
    assert!(
        energy > 1e-6,
        "the fixture's note died on its own ({energy}), so this proves nothing"
    );
    energy * 1e-3
}

#[test]
fn stopping_the_transport_silences_a_held_note() {
    let mut twin = Playing::holding_a_note();
    let silent = still_sounding(twin.roll(RELEASE_BLOCKS));

    let mut stopped = Playing::holding_a_note();
    let after = stopped.stopped(RELEASE_BLOCKS);
    assert!(
        after < silent,
        "a note that was sounding when Stop was pressed is still sounding ({after})"
    );
}

#[test]
fn a_seek_silences_what_the_abandoned_bar_was_playing() {
    // ⚠ The worker's half of a seek, with the spans still contiguous — so the
    // ring's generation is the ONLY thing that says the playhead moved.
    let mut twin = Playing::holding_a_note();
    let silent = still_sounding(twin.roll(RELEASE_BLOCKS));

    let mut sought = Playing::holding_a_note();
    if let Some(ring) = sought.bank.ring(0) {
        ring.seek();
    }
    let after = sought.roll(RELEASE_BLOCKS);
    assert!(
        after < silent,
        "the ring forgot the note but the instrument is still playing it ({after})"
    );
}

#[test]
fn a_jump_while_rolling_silences_a_held_note() {
    // ⚠ A locate with the transport rolling: the spans jump. No seek has
    // reached the ring yet — the worker notices up to a tick later — and the
    // voice must not wait for it.
    let mut twin = Playing::holding_a_note();
    let silent = still_sounding(twin.roll(RELEASE_BLOCKS));

    let mut jumped = Playing::holding_a_note();
    jumped.at = 400 * SPAN;
    let after = jumped.roll(RELEASE_BLOCKS);
    assert!(
        after < silent,
        "the playhead jumped and the note from where it was is still sounding ({after})"
    );
}

#[test]
fn a_loop_wrap_drains_the_offs_before_the_loop_end() {
    // ⛔ A four-beat loop. The note's OFF is a little before the loop's end,
    // and the block that wraps starts before it: the engine hands that span the
    // loop's START as its end. Clamped to zero width, the off was never drained.
    let loop_end = u64::from(PPQ) * 4;
    let mut plan = match keys().to_graph(FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    let bank = Arc::new(NoteBank::new(1));
    let Some(ring) = bank.ring(0) else {
        panic!("the bank has no ring");
    };
    ring.push(&[
        NoteEvent::on(0, 60, 110),
        NoteEvent::off((loop_end - 40) * SUBTICKS_PER_TICK, 60),
        // ⚠ And a note that STARTS at the loop's end: that is the pass that is
        // not happening, and it must not be played on the way out of this one.
        NoteEvent::on(loop_end * SUBTICKS_PER_TICK, 64, 110),
    ]);
    plan.set_notes(Arc::clone(&bank));
    plan.set_rolling(true);
    plan.set_loop_span(Some((0, loop_end)), Some((0.0, 2.0)));

    let before_wrap = (loop_end - 100) * SUBTICKS_PER_TICK;
    let render = |plan: &mut RenderPlan| {
        let input = [0.0_f32; FRAMES];
        let mut output = [0.0_f32; FRAMES * 2];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            FRAMES,
            &Meters::new(4),
            &wavelyne_audio::taps::Taps::none(),
        );
    };
    plan.set_span(0, before_wrap);
    render(&mut plan);
    assert!(ring.is_down(60), "the fixture's note never started");

    // The wrapping span: from before the loop's end, "to" the loop's start.
    plan.set_span(before_wrap, 0);
    render(&mut plan);
    assert!(
        !ring.is_down(60),
        "the note-off before the loop's end was never drained — the note is stuck"
    );
    assert!(
        !ring.is_down(64),
        "a note that starts AT the loop's end was played on the way out of the loop"
    );
}

#[test]
fn a_rebuild_on_the_block_stop_is_pressed_still_silences_the_note() {
    // ⛔ ST1 keeps the instrument alive across a rebuild — so the new plan must
    // also inherit whether the transport WAS rolling. A plan that started life
    // "stopped" sees no edge when Stop lands on its first block, and the carried
    // voice rings on.
    let (scheduler, mut audio): (Scheduler<RenderPlan>, AudioSide<RenderPlan>) =
        schedule::channel();
    let mixer = keys();
    let bank = Arc::new(NoteBank::new(1));
    if let Some(ring) = bank.ring(0) {
        ring.push(&[NoteEvent::on(0, 60, 110)]);
    }
    let publish = |scheduler: &Scheduler<RenderPlan>| {
        scheduler.collect();
        let mut plan = match mixer.to_graph_carrying(FRAMES, &mut NoVoices, scheduler.carry()) {
            Ok(plan) => plan,
            Err(error) => panic!("the plan did not build: {error:?}"),
        };
        plan.set_notes(Arc::clone(&bank));
        scheduler.publish(Box::new(plan));
    };
    let mut at = 0_u64;
    let mut block = |audio: &mut AudioSide<RenderPlan>, rolling: bool| -> f64 {
        audio.take_pending();
        if let Some(plan) = audio.current() {
            plan.set_rolling(rolling);
            let to = if rolling { at + SPAN } else { at };
            plan.set_span(at, to);
            at = to;
        }
        let input = [0.0_f32; FRAMES];
        let mut output = [0.0_f32; FRAMES * 2];
        let rendered = audio.render(
            &input,
            1,
            &mut output,
            2,
            FRAMES,
            &Meters::new(4),
            &wavelyne_audio::taps::Taps::none(),
        );
        output[..rendered * 2]
            .iter()
            .map(|s| f64::from(*s) * f64::from(*s))
            .sum()
    };

    publish(&scheduler);
    let sounding: f64 = (0..24).map(|_| block(&mut audio, true)).skip(20).sum();
    let silent = still_sounding(sounding);

    // The rebuild lands, and Stop is pressed on the very same block.
    publish(&scheduler);
    let after: f64 = (0..RELEASE_BLOCKS)
        .map(|_| block(&mut audio, false))
        .skip(RELEASE_BLOCKS - 4)
        .sum();
    assert!(
        after < silent,
        "the carried voice kept ringing after Stop landed on a rebuild ({after})"
    );
}

/// A plan playing `keys()` with a key HELD BY HAND on the track — the on-screen
/// keyboard's or a MIDI port's — and nothing scheduled.
fn holding_a_key_by_hand() -> Playing {
    let mixer = keys();
    let Some(channel) = mixer
        .channels()
        .iter()
        .position(|strip| strip.notes == Some(0))
    else {
        panic!("the keys track is not in the mixer");
    };
    let mut plan = match mixer.to_graph(FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    let live = Arc::new(LiveNotes::new(4));
    assert!(live.push(
        channel,
        Message::NoteOn {
            note: 67,
            velocity: 110
        }
    ));
    plan.set_live(live);
    let bank = Arc::new(NoteBank::new(1));
    plan.set_notes(Arc::clone(&bank));
    let mut playing = Playing { plan, bank, at: 0 };
    let _ = playing.roll(24);
    playing
}

/// ⛔⛔ **R1 (review item 8) — A KEY THE PRODUCER IS HOLDING SURVIVES A LOOP
/// WRAP AND A LOCATE.**
///
/// ▶ CRPA4's all-off on a wrap or a rolling jump reached EVERY voice on the
/// strip, so a chord held on the keyboard while a loop cycled was cut at every
/// wrap, and a click on the ruler cut it too. Only the notes the ARRANGEMENT
/// was playing lost their offs at a jump; those are the ones to release, by
/// pitch. ⚠ Stop still sends the all-off — see
/// `stopping_the_transport_silences_a_held_note`.
#[test]
fn a_key_held_by_hand_survives_a_jump_and_a_loop_wrap() {
    let mut twin = holding_a_key_by_hand();
    let held = still_sounding(twin.roll(RELEASE_BLOCKS)) * 1e3;

    let mut jumped = holding_a_key_by_hand();
    jumped.at = 400 * SPAN;
    let after_jump = jumped.roll(RELEASE_BLOCKS);
    assert!(
        after_jump > held * 0.5,
        "⛔ a locate cut the key the producer is holding ({after_jump} against {held})"
    );

    // A loop wrap: the span that wraps ends at the loop's start, and the next
    // one starts there.
    let mut wrapped = holding_a_key_by_hand();
    let loop_end = 400_u64;
    wrapped
        .plan
        .set_loop_span(Some((0, loop_end)), Some((0.0, 0.5)));
    wrapped.plan.set_span(wrapped.at, 0);
    let input = [0.0_f32; FRAMES];
    let mut output = [0.0_f32; FRAMES * 2];
    wrapped.plan.process(
        &input,
        1,
        &mut output,
        2,
        FRAMES,
        &Meters::new(4),
        &wavelyne_audio::taps::Taps::none(),
    );
    wrapped.at = 0;
    let after_wrap = wrapped.roll(RELEASE_BLOCKS);
    assert!(
        after_wrap > held * 0.5,
        "⛔ a loop wrap cut the key the producer is holding ({after_wrap} against {held})"
    );
}

/// ⛔⛔ **R1 (review item 1) — THE NEXT PASS'S NOTES, PUSHED AHEAD OF THE WRAP,
/// PLAY AFTER IT AND NOT BEFORE; WHAT THE OLD PASS HELD IS RELEASED.**
///
/// ▶ The worker has to push the loop's start before the transport wraps to
/// it, behind the end of the pass still playing — so those events have SMALLER
/// subticks than the ones in front of them. Nothing drove a note past a wrap,
/// so nothing could see the drain take them early or never reach them.
#[test]
fn notes_pushed_past_a_wrap_play_on_the_pass_they_belong_to() {
    let loop_end = u64::from(PPQ) * 4;
    let mut plan = match keys().to_graph(FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    let bank = Arc::new(NoteBank::new(1));
    let Some(ring) = bank.ring(0) else {
        panic!("the bank has no ring");
    };
    // Pass 0: a C that ends before the loop's end, and a D held across it.
    ring.push_lap(
        &[
            NoteEvent::on(0, 60, 110),
            NoteEvent::off((loop_end - 40) * SUBTICKS_PER_TICK, 60),
            NoteEvent::on((loop_end - 20) * SUBTICKS_PER_TICK, 62, 110),
        ],
        0,
    );
    // Pass 1, pushed ahead of the wrap: an E on the loop's start.
    ring.push_lap(
        &[
            NoteEvent::on(0, 64, 110),
            NoteEvent::off(100 * SUBTICKS_PER_TICK, 64),
        ],
        1,
    );
    plan.set_notes(Arc::clone(&bank));
    plan.set_rolling(true);
    plan.set_loop_span(Some((0, loop_end)), Some((0.0, 2.0)));
    let render = |plan: &mut RenderPlan| {
        let input = [0.0_f32; FRAMES];
        let mut output = [0.0_f32; FRAMES * 2];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            FRAMES,
            &Meters::new(4),
            &wavelyne_audio::taps::Taps::none(),
        );
    };

    let before_wrap = (loop_end - 100) * SUBTICKS_PER_TICK;
    plan.set_lap(0);
    plan.set_span(0, before_wrap);
    render(&mut plan);
    assert!(ring.is_down(60), "the fixture's first note never started");

    // The span that wraps: pass 0, to the loop's end.
    plan.set_span(before_wrap, 0);
    render(&mut plan);
    assert!(
        !ring.is_down(60),
        "the C's off before the loop's end was not drained"
    );
    assert!(
        ring.is_down(62),
        "the D before the loop's end was not struck"
    );
    assert!(
        !ring.is_down(64),
        "⛔ the next pass's first note was played on the way out of this one"
    );

    // The span after it: pass 1, from the loop's start.
    plan.set_lap(1);
    plan.set_span(0, SPAN);
    render(&mut plan);
    assert!(
        ring.is_down(64),
        "⛔ the note on the loop's start, pushed ahead of the wrap, never played"
    );
    assert!(
        !ring.is_down(62),
        "the note held across the wrap was not released"
    );
}
