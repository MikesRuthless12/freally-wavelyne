//! ⛔⛔ **ONE TRACK'S PLUGIN OUTPUT PLAYS ANOTHER TRACK'S INSTRUMENT.**
//!
//! TASK-088C, and what Live spells **"MIDI From → track → Plug-in Output"**.
//!
//! # The bug this exists to prevent, which was this project's purest one
//!
//! ⛔ **A four-stage pipeline with no consumer at the end.** A note-emitting
//! plugin wrote to its event output port; CLAP drained it into
//! `block.events_out`; VST 3 drained it into `block.events_out`;
//! `AudioMessage::events` carried it back across the pipe; `sandbox.rs` pushed
//! it into the caller's list. Every one of those five stages was correct and
//! gated.
//!
//! ▶ **And `grep events_out` outside `wavelyne-host` and `wavelyne-hostproc` found
//! NOTHING.** Not in `wavelyne-audio`, not in `wavelyne-app`, not in `src-tauri`. The
//! notes came out of the plugin, crossed the process boundary, and were dropped
//! on the floor — because the engine had nowhere to put them and the project
//! model had no field to name a source with.
//!
//! ⚠ **Not one mechanism with no caller — a whole pipeline with no consumer.**
//! Every stage green, and the feature did not exist.
//!
//! # Why there are no real plugins here
//!
//! ⛔ **This is a claim about ROUTING**, not about hosting. A stub that emits
//! three known notes proves the wiring better than a real arpeggiator would,
//! because the assertion can name the notes.

use wavelyne_audio::capture::NoteCapture;
use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{
    ChainSlot, ChannelId, ChannelKind, HostedSlot, Mixer, StockSlot, Voices,
};
use wavelyne_audio::rack::ForeignDevice;
use wavelyne_dsp::device::{Context, NoteMessage, TimedNote};

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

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
#[cfg(target_os = "windows")]
use windows as _;

/// The rate everything here runs at.
const RATE: f64 = 48_000.0;

/// The key of the plugin that emits.
const EMITTER: [u8; 16] = [1; 16];
/// The key of the plugin that listens.
const LISTENER: [u8; 16] = [2; 16];

/// ⛔ **A plugin that generates notes** — an arpeggiator, a chord device,
/// Freally MIDI Master. It makes no sound at all.
struct Emitter {
    /// What it emits every block.
    keys: Vec<u8>,
}

impl ForeignDevice for Emitter {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[TimedNote],
        events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        // ⚠ Silent on purpose: a MIDI-effect track produces notes and no audio,
        // which is exactly how one is used.
        samples.fill(0.0);
        for (at, key) in self.keys.iter().enumerate() {
            events_out.push(TimedNote {
                frame: at as u32,
                message: NoteMessage::On {
                    note: *key,
                    velocity: 1.0,
                },
            });
        }
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn name(&self) -> &str {
        "Emitter"
    }
}

/// ⛔ **A plugin that writes down every note it was given.**
struct Listener {
    /// Every key it heard, in order.
    heard: Arc<Mutex<Vec<u8>>>,
    /// How many blocks it ran, so a silent test cannot look like a pass.
    blocks: Arc<AtomicU32>,
}

impl ForeignDevice for Listener {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        self.blocks.fetch_add(1, Ordering::Relaxed);
        samples.fill(0.0);
        if let Ok(mut heard) = self.heard.lock() {
            for note in notes {
                if let NoteMessage::On { note, .. } = note.message {
                    heard.push(note);
                }
            }
        }
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn name(&self) -> &str {
        "Listener"
    }
}

/// The two plugins, by key.
struct Studio {
    /// What the emitter emits.
    keys: Vec<u8>,
    /// Where the listener writes.
    heard: Arc<Mutex<Vec<u8>>>,
    /// How many blocks the listener ran.
    blocks: Arc<AtomicU32>,
}

impl Voices for Studio {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        match key {
            EMITTER => Some(Box::new(Emitter {
                keys: self.keys.clone(),
            })),
            LISTENER => Some(Box::new(Listener {
                heard: Arc::clone(&self.heard),
                blocks: Arc::clone(&self.blocks),
            })),
            _ => None,
        }
    }
}

/// One hosted device on a strip.
fn hosted(key: [u8; 16], name: &str) -> ChainSlot {
    HostedSlot {
        key,
        name: name.to_owned(),
        latency: 0,
    }
    .into()
}

/// A mixer with a source track and a track reading its plugin output.
///
/// ⚠ `match` rather than `expect` — an integration test's free helper is
/// neither a `#[test]` fn nor a `#[cfg(test)]` module.
fn two_tracks(routed: bool) -> (Mixer, ChannelId, ChannelId) {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let source = mixer.add(ChannelKind::Track, "Arp");
    let target = mixer.add(ChannelKind::Track, "Piano");

    match mixer.get_mut(source) {
        Some(strip) => {
            strip.instrument = Some(hosted(EMITTER, "Emitter"));
            // ⚠ The instrument node is only built for a channel with a note
            // stream, which every MIDI track has.
            strip.notes = Some(0);
        }
        None => panic!("the source strip is not there"),
    }
    match mixer.get_mut(target) {
        Some(strip) => {
            strip.instrument = Some(hosted(LISTENER, "Listener"));
            strip.notes = Some(1);
            if routed {
                strip.notes_from = Some(source);
            }
        }
        None => panic!("the target strip is not there"),
    }
    (mixer, source, target)
}

/// Renders one block and answers what the listener heard.
fn run(mixer: &Mixer, keys: Vec<u8>) -> (Vec<u8>, u32) {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let blocks = Arc::new(AtomicU32::new(0));
    let mut studio = Studio {
        keys,
        heard: Arc::clone(&heard),
        blocks: Arc::clone(&blocks),
    };
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut studio) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_rolling(true);
    let meters = Meters::new(8);
    let input = vec![0.0_f32; 128];
    let mut output = vec![0.0_f32; 256];
    plan.process(
        &input,
        1,
        &mut output,
        2,
        128,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );
    let out = match heard.lock() {
        Ok(heard) => heard.clone(),
        Err(_) => panic!("the listener's record is poisoned"),
    };
    (out, blocks.load(Ordering::Relaxed))
}

/// ⛔⛔ **THE ONE THAT MATTERS.**
#[test]
fn a_tracks_plugin_output_reaches_the_track_that_names_it() {
    let (mixer, _, _) = two_tracks(true);
    let (heard, blocks) = run(&mixer, vec![60, 64, 67]);

    // ⚠ **The presence half first.** A listener that never ran would report an
    // empty list, which must not read as "it heard nothing on purpose".
    assert!(blocks > 0, "the listening plugin never processed a block");
    assert_eq!(
        heard,
        vec![60, 64, 67],
        "the emitting plugin's notes never reached the track that asked for them"
    );
}

/// ⛔ **AND ONLY WHEN THE PRODUCER ASKED FOR IT.**
///
/// ⚠ The negative half. Without it the gate above would pass just as well if
/// every track heard every other track's notes, which is a session where one
/// arpeggiator plays the whole record.
#[test]
fn a_track_that_names_nobody_hears_nobody() {
    let (mixer, _, _) = two_tracks(false);
    let (heard, blocks) = run(&mixer, vec![60, 64, 67]);

    assert!(blocks > 0, "the listening plugin never processed a block");
    assert!(
        heard.is_empty(),
        "a track with no note routing heard another track's notes: {heard:?}"
    );
}

/// ⛔⛔ **THE SOURCE RENDERS FIRST, SO THE NOTES ARE THIS BLOCK'S.**
///
/// ▶ **The failure this prevents is the one nobody can hear and everybody can
/// feel.** Without the ordering edge in `Mixer::build_order` the feature still
/// works — the listener still gets the notes — but always one block late, for
/// ever. At 128 frames that is 2.7 ms of slop between the arpeggiator and the
/// sound it is driving, on every note.
///
/// ⚠ Asserted by rendering ONE block: a route that was a block behind would
/// deliver nothing at all on the first one.
///
/// ⛔⛔ **THE READER IS ADDED FIRST, AND THAT IS THE WHOLE GATE.** Written the
/// obvious way round — source added first — this test passed with the ordering
/// edge deleted, because the channel list already happened to be in a workable
/// order. It proved nothing. Building the mixer backwards is what makes the
/// topological sort the only thing that can save it.
#[test]
fn the_notes_arrive_in_the_same_block_they_were_made() {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    // ⛔ The LISTENER first, so channel order is the wrong order.
    let target = mixer.add(ChannelKind::Track, "Piano");
    let source = mixer.add(ChannelKind::Track, "Arp");

    match mixer.get_mut(source) {
        Some(strip) => {
            strip.instrument = Some(hosted(EMITTER, "Emitter"));
            strip.notes = Some(0);
        }
        None => panic!("the source strip is not there"),
    }
    match mixer.get_mut(target) {
        Some(strip) => {
            strip.instrument = Some(hosted(LISTENER, "Listener"));
            strip.notes = Some(1);
            strip.notes_from = Some(source);
        }
        None => panic!("the target strip is not there"),
    }

    let (heard, blocks) = run(&mixer, vec![72]);
    assert!(blocks > 0, "the listening plugin never processed a block");
    assert_eq!(
        heard,
        vec![72],
        "nothing arrived on the first block. The reader was built before the track it reads, so          the route runs one block behind for ever - 2.7 ms of slop on every note, which nobody          can hear and everybody can feel"
    );
}

/// ⛔ **TWO TRACKS POINTING AT EACH OTHER IS REFUSED, NOT RENDERED.**
///
/// ⚠ **The same cycle check the audio routing uses**, in the same pass. There is
/// no order to render a loop in, and choosing one silently would make one of the
/// two permanently late.
#[test]
fn a_note_routing_cycle_is_refused() {
    let (mut mixer, source, target) = two_tracks(true);
    match mixer.get_mut(source) {
        Some(strip) => strip.notes_from = Some(target),
        None => panic!("the source strip is not there"),
    }

    let mut studio = Studio {
        keys: vec![60],
        heard: Arc::new(Mutex::new(Vec::new())),
        blocks: Arc::new(AtomicU32::new(0)),
    };
    let built = mixer.to_graph(MAX_BLOCK_FRAMES, &mut studio);
    assert!(
        built.is_err(),
        "two tracks each taking the other's notes built a plan, which has no order to run in"
    );
}

/// ⛔ **A ROUTE COSTS NOTHING WHEN NOBODY USES ONE.**
///
/// ⚠ A bus is `MAX_BLOCK_NOTES` notes and the mixer is deliberately unbounded
/// (FR-013), so a bus per channel would be an allocation per strip for a feature
/// almost nobody switches on.
#[test]
fn a_session_with_no_routing_carries_no_buses() {
    let (mixer, _, _) = two_tracks(false);
    let mut studio = Studio {
        keys: Vec::new(),
        heard: Arc::new(Mutex::new(Vec::new())),
        blocks: Arc::new(AtomicU32::new(0)),
    };
    let plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut studio) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    assert_eq!(plan.note_bus_count(), 0, "an unused route paid for a bus");

    let (routed, _, _) = two_tracks(true);
    let plan = match routed.to_graph(MAX_BLOCK_FRAMES, &mut studio) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    // ⚠ And the presence half: exactly one, for the one channel being read.
    assert_eq!(plan.note_bus_count(), 1, "the route did not get its bus");
}

/// ⛔ **A ROUTE FROM A TRACK THAT HAS BEEN DELETED IS SILENCE, NOT A PANIC.**
///
/// ⚠ A `.wavelyne` file is untrusted input (§ 2.7) and a project edited by a newer
/// build can name a track this one does not have.
#[test]
fn a_route_to_a_track_that_is_gone_is_silence() {
    let (mut mixer, source, _) = two_tracks(true);
    mixer.remove(source);

    let mut studio = Studio {
        keys: vec![60],
        heard: Arc::new(Mutex::new(Vec::new())),
        blocks: Arc::new(AtomicU32::new(0)),
    };
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut studio) {
        Ok(plan) => plan,
        Err(error) => panic!("a route to a deleted track refused to build: {error:?}"),
    };
    plan.set_rolling(true);
    let meters = Meters::new(8);
    let input = vec![0.0_f32; 128];
    let mut output = vec![0.0_f32; 256];
    plan.process(
        &input,
        1,
        &mut output,
        2,
        128,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );
}

/// ⛔ **A STOCK NOTE DEVICE'S OUTPUT ROUTES TOO.**
///
/// ⚠ **Not a special case for hosted plugins.** Wavelyne's own arpeggiators are
/// `Domain::Note` devices in the same chain position, and a producer routing one
/// of those to three tracks is the same gesture — so the bus carries what leaves
/// the note chain, not only what a plugin emitted.
#[test]
fn what_leaves_the_note_chain_is_published_too() {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let source = mixer.add(ChannelKind::Track, "Chords");
    let target = mixer.add(ChannelKind::Track, "Pad");

    match mixer.get_mut(source) {
        Some(strip) => {
            // ⚠ No instrument at all — a MIDI-effect track, which is exactly
            // how one is used in Live: a device with nothing to voice it,
            // pointed at the tracks that do the voicing.
            strip.notes_chain = vec![StockSlot {
                type_id: "hilt".to_owned(),
                params: Vec::new(),
                state: Vec::new(),
                samples: Vec::new(),
                key: None,
            }
            .into()];
            strip.notes = Some(0);
        }
        None => panic!("the source strip is not there"),
    }
    match mixer.get_mut(target) {
        Some(strip) => {
            strip.instrument = Some(hosted(LISTENER, "Listener"));
            strip.notes = Some(1);
            strip.notes_from = Some(source);
        }
        None => panic!("the target strip is not there"),
    }

    let mut studio = Studio {
        keys: Vec::new(),
        heard: Arc::new(Mutex::new(Vec::new())),
        blocks: Arc::new(AtomicU32::new(0)),
    };
    let plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut studio) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    // ⛔ The structural claim: a track with no instrument still publishes.
    assert_eq!(
        plan.note_bus_count(),
        1,
        "a MIDI-effect track with no instrument was given no bus, so nothing it produces can \
         reach the track that asked for it"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// TASK-089 — and the notes are KEPT
// ─────────────────────────────────────────────────────────────────────────────

/// Renders one block with `target` armed, and answers what was captured.
///
/// `writing` is the transport's own answer, which is a different question from
/// whether it is rolling.
fn record(mixer: &Mixer, writing: bool) -> Vec<u8> {
    let keep = Arc::new(NoteCapture::new());
    let mut studio = Studio {
        keys: vec![60, 64, 67],
        heard: Arc::new(Mutex::new(Vec::new())),
        blocks: Arc::new(AtomicU32::new(0)),
    };
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut studio) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_rolling(true);
    plan.set_writing(writing);
    plan.set_capture(Arc::clone(&keep));

    let meters = Meters::new(8);
    let input = vec![0.0_f32; 128];
    let mut output = vec![0.0_f32; 256];
    plan.process(
        &input,
        1,
        &mut output,
        2,
        128,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );

    keep.drain()
        .into_iter()
        .filter_map(|note| match note.message {
            wavelyne_audio::midi::Message::NoteOn { note, .. } => Some(note),
            _ => None,
        })
        .collect()
}

/// An armed track reading another track's plugin output.
fn armed_pair() -> Mixer {
    let (mut mixer, _, target) = two_tracks(true);
    match mixer.get_mut(target) {
        Some(strip) => strip.armed = true,
        None => panic!("the target strip is not there"),
    }
    mixer
}

/// THE LAST STAGE OF A PIPELINE THAT HAD NO END.
///
/// A plugin emits notes; they are routed to an armed track; and now they are
/// KEPT. Before this the producer could hear an arpeggiator through their own
/// instrument and had nothing to edit afterwards.
#[test]
fn an_armed_track_keeps_the_notes_it_was_routed() {
    let kept = record(&armed_pair(), true);
    assert_eq!(
        kept,
        vec![60, 64, 67],
        "the armed track heard the plugin and kept nothing"
    );
}

/// A TRACK THAT IS NOT ARMED KEEPS NOTHING.
///
/// The negative half. Without it the gate above would pass just as well if every
/// track recorded everything it heard, which is a session where pressing Record
/// fills the arrangement with clips nobody asked for.
#[test]
fn a_track_that_is_not_armed_keeps_nothing() {
    let (mixer, _, _) = two_tracks(true);
    assert!(
        record(&mixer, true).is_empty(),
        "an unarmed track recorded itself"
    );
}

/// ROLLING IS NOT RECORDING.
///
/// A producer auditions with the transport rolling far more often than they
/// record. Capturing then would fill the ring with notes belonging to no take -
/// and the next Record press would open with somebody else's performance in it.
#[test]
fn a_rolling_transport_that_is_not_writing_keeps_nothing() {
    assert!(
        record(&armed_pair(), false).is_empty(),
        "the transport was rolling and not recording, and it recorded anyway"
    );
}

/// ⛔⛔ **A FILE WITH TWO ARMED TRACKS STILL RECORDS ONE TAKE.**
///
/// ▶ **`arm_gesture` disarms every other track, so a producer cannot make
/// this** — but a `.wavelyne` file is untrusted input (§ 2.7) and can carry it. ⚠
/// Every armed instrument node pushed into the one `NoteCapture` while
/// `stop_take` wrote the result to `armed_track()`, which is *the first*. Two
/// performances merged into one clip on somebody else's track.
///
/// ⛔ Found by `/code-review`.
#[test]
fn two_armed_tracks_do_not_merge_their_takes() {
    let (mut mixer, source, target) = two_tracks(true);
    // ⚠ Both armed, which only a file can do.
    for id in [source, target] {
        match mixer.get_mut(id) {
            Some(strip) => strip.armed = true,
            None => panic!("the strip is not there"),
        }
    }

    let mut studio = Studio {
        keys: vec![60, 64, 67],
        heard: Arc::new(Mutex::new(Vec::new())),
        blocks: Arc::new(AtomicU32::new(0)),
    };
    let plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut studio) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };

    // ⛔ **The claim, structurally.** Asserting on the captured notes cannot
    // separate "one track captured" from "two captured and one had nothing" —
    // the emitter's own input is empty, so a merge looks identical. The number
    // of capturing nodes cannot be confused with either.
    assert_eq!(
        plan.capturing_nodes(),
        1,
        "two armed tracks both capture, so their performances merge into one clip on whichever          track the seam happens to pick first"
    );
}

/// ⚠ **And the presence half**: one armed track does capture.
#[test]
fn one_armed_track_captures() {
    let (mut mixer, _, target) = two_tracks(true);
    match mixer.get_mut(target) {
        Some(strip) => strip.armed = true,
        None => panic!("the target strip is not there"),
    }
    let mut studio = Studio {
        keys: vec![60],
        heard: Arc::new(Mutex::new(Vec::new())),
        blocks: Arc::new(AtomicU32::new(0)),
    };
    let plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut studio) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    assert_eq!(plan.capturing_nodes(), 1);
}
