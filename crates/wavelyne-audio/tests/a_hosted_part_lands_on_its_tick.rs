//! ⛔⛔ **A HOSTED GENERATOR PLAYS ON THE BLOCK'S TIME, AND ITS PART IS
//! RECORDED WHERE IT WAS MADE** — TASK-361.
//!
//! # Two defects, one after the other
//!
//! Freally MIDI Master ships in Wavelyne's browser as a stock plugin. Its CLAP
//! declares itself a `note-effect`, so Wavelyne puts it on a track's NOTE
//! chain, between the arrangement and the instrument.
//!
//! 1. ▶ **A note device was handed no audio, which is no time.**
//!    `DeviceRack::process_note_chain` passed an empty slice, so the block the
//!    sandbox sent was zero frames long — and both hosts (`vst3.rs`,
//!    `clap.rs`) answer a zero-frame block with silence and never call the
//!    plugin. A generator that is never run generates nothing: MIDI Master on
//!    a MIDI track was silent and had no part to record.
//! 2. ▶ **And its part came back a block late.** A hosted plugin answers one
//!    callback behind (`wavelyne_host::sandbox`): the note it wrote at frame
//!    10 of the block it was asked for arrives in the NEXT block, still saying
//!    frame 10. The armed track that records it put every note a whole block
//!    late in the clip — 128 frames here, about 21 ticks at 120 bpm with a
//!    512-frame interface.
//!
//! ⚠ **No real plugin.** The stand-in below behaves as the sandbox's voice
//! does from the graph's side: it does nothing with no time, it answers a
//! block behind, and it says how late what it just handed back is.

use std::sync::{Arc, Mutex};

use wavelyne_audio::capture::NoteCapture;
use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChainSlot, ChannelId, ChannelKind, HostedSlot, Mixer, Voices};
use wavelyne_audio::rack::ForeignDevice;
use wavelyne_dsp::device::{Context, NoteMessage, TimedNote};

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `audio_thread.rs`.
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

/// One block of frames.
const FRAMES: usize = 128;

/// ⚠ **How many subticks a frame covers here** — a round number, so a note's
/// place reads as `frame × 1000` and a block's lateness as `128 000`.
const SUBTICKS_PER_FRAME: u64 = 1_000;

/// Where in its first block the generator writes its note.
const MADE_AT: u32 = 10;

/// The pitch it writes.
const PITCH: u8 = 60;

/// The generator.
const GENERATOR: [u8; 16] = [1; 16];
/// The instrument on the track that plays its part.
const LISTENER: [u8; 16] = [2; 16];

/// ⛔ **A hosted generator, as the graph sees a sandboxed one.**
///
/// - ⚠ **No time, no run.** A host never calls a plugin for a block of zero
///   frames, so neither does this.
/// - ⛔ **One block behind.** What it makes in a block is handed back in the
///   next, at the frame it was made at — and [`Self::notes_late_by`] says by
///   how much.
struct Generator {
    /// How many frames each call was handed.
    given: Arc<Mutex<Vec<usize>>>,
    /// The note made last call, waiting to be handed back.
    pending: Option<u32>,
    /// Whether the one note has been made.
    made: bool,
    /// The length of the last block it ran.
    previous: u32,
    /// How late what it handed back this call is.
    late: u32,
    /// Where in its first block it writes its note.
    made_at: u32,
}

impl ForeignDevice for Generator {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[TimedNote],
        events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        let frames = samples.len() / 2;
        if let Ok(mut given) = self.given.lock() {
            given.push(frames);
        }
        self.late = 0;
        if frames == 0 {
            return;
        }
        if let Some(frame) = self.pending.take() {
            events_out.push(TimedNote {
                frame,
                message: NoteMessage::On {
                    note: PITCH,
                    velocity: 1.0,
                },
            });
            self.late = self.previous;
        }
        if !self.made {
            self.pending = Some(self.made_at);
            self.made = true;
        }
        self.previous = u32::try_from(frames).unwrap_or(u32::MAX);
    }

    fn notes_late_by(&self) -> u32 {
        self.late
    }

    /// ⛔ B-1: it makes notes another track can play — its plugin has a note
    /// output — and they arrive the block it runs behind late.
    fn emitted_notes_late_by(&self) -> Option<u32> {
        Some(FRAMES as u32)
    }

    /// ⚠ What a sandboxed voice declares: the block it runs behind.
    fn latency_samples(&self) -> u32 {
        FRAMES as u32
    }

    fn name(&self) -> &str {
        "Generator"
    }
}

/// ⛔ **An instrument that writes down the notes it plays.**
struct Listener {
    heard: Arc<Mutex<Vec<u8>>>,
}

impl ForeignDevice for Listener {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        samples.fill(0.0);
        if let Ok(mut heard) = self.heard.lock() {
            heard.extend(notes.iter().filter_map(|note| match note.message {
                NoteMessage::On { note, .. } => Some(note),
                _ => None,
            }));
        }
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn name(&self) -> &str {
        "Listener"
    }
}

/// The two plugins, by key, and what they observed.
struct Studio {
    given: Arc<Mutex<Vec<usize>>>,
    heard: Arc<Mutex<Vec<u8>>>,
    /// Where the generator writes its note.
    made_at: u32,
}

impl Default for Studio {
    fn default() -> Self {
        Self {
            given: Arc::default(),
            heard: Arc::default(),
            made_at: MADE_AT,
        }
    }
}

impl Voices for Studio {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        match key {
            GENERATOR => Some(Box::new(Generator {
                given: Arc::clone(&self.given),
                pending: None,
                made: false,
                previous: 0,
                late: 0,
                made_at: self.made_at,
            })),
            LISTENER => Some(Box::new(Listener {
                heard: Arc::clone(&self.heard),
            })),
            _ => None,
        }
    }
}

/// A hosted slot.
fn hosted(key: [u8; 16]) -> ChainSlot {
    HostedSlot {
        key,
        name: "Plugin".to_owned(),
        latency: 0,
    }
    .into()
}

/// ⛔ **The session a producer builds**: the generator on a MIDI track's note
/// chain (where its CLAP's `note-effect` puts it), and a second track — armed —
/// taking that track's plugin output, *MIDI From → track → Plug-in Output*.
fn session() -> (Mixer, ChannelId, ChannelId) {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let generator = mixer.add(ChannelKind::Track, "MIDI Master");
    let piano = mixer.add(ChannelKind::Track, "Piano");
    match mixer.get_mut(generator) {
        Some(strip) => {
            strip.notes_chain = vec![hosted(GENERATOR)];
            strip.notes = Some(0);
        }
        None => panic!("the generator's strip is not there"),
    }
    match mixer.get_mut(piano) {
        Some(strip) => {
            strip.instrument = Some(hosted(LISTENER));
            strip.notes = Some(1);
            strip.notes_from = Some(generator);
            strip.armed = true;
        }
        None => panic!("the piano's strip is not there"),
    }
    (mixer, generator, piano)
}

/// Renders `blocks` blocks of a recording transport, each on its own span of
/// the timeline, and answers the take and what the plugins saw.
fn record(mixer: &Mixer, blocks: usize) -> (Vec<(u64, u8)>, Studio) {
    record_spans(mixer, &vec![FRAMES; blocks], MADE_AT)
}

/// [`record`], one block per entry of `blocks` — each that many frames, on
/// spans that follow each other — with the generator writing at `made_at`.
fn record_spans(mixer: &Mixer, blocks: &[usize], made_at: u32) -> (Vec<(u64, u8)>, Studio) {
    let studio = Studio {
        made_at,
        ..Studio::default()
    };
    let mut voices = Studio {
        given: Arc::clone(&studio.given),
        heard: Arc::clone(&studio.heard),
        made_at,
    };
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut voices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    let keep = Arc::new(NoteCapture::new());
    plan.set_capture(Arc::clone(&keep));
    plan.set_rolling(true);
    plan.set_writing(true);
    let meters = Meters::new(8);
    let mut at = 0_u64;
    for &frames in blocks {
        let width = frames as u64 * SUBTICKS_PER_FRAME;
        plan.set_span(at, at + width);
        at += width;
        let input = vec![0.0_f32; frames];
        let mut output = vec![0.0_f32; frames * 2];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            frames,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
    }
    let take = keep
        .drain()
        .into_iter()
        .filter_map(|note| match note.message {
            wavelyne_audio::midi::Message::NoteOn { note: pitch, .. } => {
                Some((note.at_subtick, pitch))
            }
            _ => None,
        })
        .collect();
    (take, studio)
}

/// ⛔⛔ **THE GENERATOR IS RUN ON THE BLOCK'S TIME.**
///
/// ▶ Red before TASK-361: every call was handed zero frames — the note chain
/// passed an empty slice — so a real host never ran the plugin at all.
#[test]
fn a_hosted_note_device_is_given_the_blocks_time() {
    let (mixer, _, _) = session();
    let (_, studio) = record(&mixer, 3);
    let given = match studio.given.lock() {
        Ok(given) => given.clone(),
        Err(_) => panic!("the generator's record is poisoned"),
    };
    assert!(!given.is_empty(), "the generator was never called at all");
    assert!(
        given.iter().all(|frames| *frames == FRAMES),
        "⛔ the generator on the note chain was handed {given:?} frames per block, not \
         {FRAMES} — a host runs no plugin for a block with no time in it, so a note-effect \
         generator such as Freally MIDI Master never makes a note"
    );
}

/// ⛔⛔ **THE PART IT MADE REACHES THE TRACK THAT TAKES IT.**
#[test]
fn the_generators_part_is_played_by_the_track_that_takes_it() {
    let (mixer, _, _) = session();
    let (_, studio) = record(&mixer, 3);
    let heard = match studio.heard.lock() {
        Ok(heard) => heard.clone(),
        Err(_) => panic!("the listener's record is poisoned"),
    };
    assert_eq!(
        heard,
        vec![PITCH],
        "⛔ the track taking the generator's output never played its note"
    );
}

/// ⛔⛔ **A NOTE MADE LATE IN A LONG BLOCK IS RECORDED WHERE IT WAS MADE** —
/// the review of B-2.
///
/// ▶ A loop wrap or an uneven callback hands a short block after a long one:
/// the generator's note written at frame 300 of a 400-frame block comes back
/// in a 112-frame one, still saying 300. Moved inside that block on its way
/// to the bus, it was recorded at frame 111 of it — 189 frames before the
/// beat it was written on. ⛔ Only the copy an instrument is handed is moved;
/// what the bus carries, and the take reads, keeps the frame it was made at.
#[test]
fn a_note_made_late_in_a_long_block_is_recorded_where_it_was_made() {
    let (mixer, _, _) = session();
    let (take, studio) = record_spans(&mixer, &[400, 112, 128], 300);
    assert_eq!(
        take,
        vec![(300 * SUBTICKS_PER_FRAME, PITCH)],
        "⛔ a note made at frame 300 was recorded somewhere else — the frame the take reads was \
         moved inside the short block it arrived in"
    );
    let heard = match studio.heard.lock() {
        Ok(heard) => heard.clone(),
        Err(_) => panic!("the listener's record is poisoned"),
    };
    assert_eq!(
        heard,
        vec![PITCH],
        "and the track playing it still played it"
    );
}

/// ⛔⛔ **THE GATE: THE RECORDED NOTE LANDS WHERE THE GENERATOR MADE IT.**
///
/// ▶ Red before TASK-361: the note made at frame 10 of block one arrived in
/// block two still saying frame 10, and was recorded there — one whole block
/// (128 000 subticks here) after the beat it was written on.
#[test]
fn a_routed_part_is_recorded_where_the_plugin_made_it() {
    let (mixer, _, _) = session();
    let (take, _) = record(&mixer, 3);
    let made = u64::from(MADE_AT) * SUBTICKS_PER_FRAME;
    assert_eq!(
        take,
        vec![(made, PITCH)],
        "⛔ the note was made at subtick {made} and recorded somewhere else — a hosted plugin \
         answers one block behind, and the take did not take that block back off"
    );
}

/// ⛔ **An instrument that clicks at every note it is handed**, both lanes,
/// at the note's frame — so where a note was PLAYED can be heard.
struct Clicker;

impl ForeignDevice for Clicker {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        samples.fill(0.0);
        let frames = samples.len() / 2;
        for note in notes {
            let at = note.frame as usize;
            if matches!(note.message, NoteMessage::On { .. }) && at < frames {
                samples[at] = 1.0;
                samples[frames + at] = 1.0;
            }
        }
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn name(&self) -> &str {
        "Clicker"
    }
}

/// ⛔ **A polarity flip**, with no delay of its own.
struct Invert;

impl ForeignDevice for Invert {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        for sample in samples.iter_mut() {
            *sample = -*sample;
        }
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn name(&self) -> &str {
        "Invert"
    }
}

/// The clicking instrument.
const CLICKER: [u8; 16] = [3; 16];
/// The flip.
const INVERTER: [u8; 16] = [9; 16];

/// The generator, the clicking piano and the flip.
struct Clicks {
    given: Arc<Mutex<Vec<usize>>>,
}

impl Voices for Clicks {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        match key {
            GENERATOR => Some(Box::new(Generator {
                given: Arc::clone(&self.given),
                pending: None,
                made: false,
                previous: 0,
                late: 0,
                made_at: MADE_AT,
            })),
            CLICKER => Some(Box::new(Clicker)),
            INVERTER => Some(Box::new(Invert)),
            _ => None,
        }
    }
}

/// ⛔⛔ **THE TRACK PLAYING A LATE PART LINES UP WITH THE BEAT IT WAS MADE
/// ON** — the PDC null across a routed part.
///
/// ▶ The generator's own track is counted a block late (its declared
/// latency), and the piano playing the same notes heard them just as late
/// while claiming to be on time — so the compensation held the piano back
/// ANOTHER block to meet the generator's track, and its part sounded two
/// blocks behind the beat it was written on.
///
/// ⚠ The beat here is an impulse on the live input at the very frame the
/// generator wrote its note, inverted on a track of its own; the piano clicks
/// where it plays the note. Level, the two cancel.
#[test]
fn the_track_playing_a_late_part_lines_up_with_the_beat() {
    let (mut mixer, _, _) = session();
    let piano = mixer
        .channels()
        .iter()
        .find(|channel| channel.name == "Piano")
        .map(|channel| channel.id);
    match piano.and_then(|id| mixer.get_mut(id)) {
        Some(strip) => {
            strip.instrument = Some(hosted(CLICKER));
            strip.armed = false;
        }
        None => panic!("the piano's strip is not there"),
    }
    let beat = mixer.add(ChannelKind::Track, "Beat");
    match mixer.get_mut(beat) {
        Some(strip) => {
            strip.input = Some(0);
            strip.monitor = true;
            strip.chain = vec![hosted(INVERTER)];
        }
        None => panic!("the beat's strip is not there"),
    }
    let mut voices = Clicks {
        given: Arc::default(),
    };
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut voices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_rolling(true);
    let meters = Meters::new(8);
    let width = FRAMES as u64 * SUBTICKS_PER_FRAME;
    let mut out = Vec::new();
    for block in 0..8_u64 {
        plan.set_span(block * width, (block + 1) * width);
        let mut input = vec![0.0_f32; FRAMES];
        if block == 0 {
            input[MADE_AT as usize] = 1.0;
        }
        let mut output = vec![0.0_f32; FRAMES * 2];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            FRAMES,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        out.extend((0..FRAMES).map(|frame| output[frame * 2]));
    }
    let residual = out
        .iter()
        .enumerate()
        .find(|(_, sample)| sample.abs() > 1e-6)
        .map(|(at, sample)| (at, *sample));
    assert_eq!(
        residual, None,
        "⛔ the piano's click and the beat it was written on did not cancel: the piano plays \
         the generator's part a block late, said it was on time, and the mix held it back \
         another block to meet the generator's own track"
    );
}

/// ⚠ **Eight blocks of a clicking-null session**, an impulse on the live
/// input at [`MADE_AT`] of the first — answers the first frame of the left
/// lane that did not cancel.
fn null_of(mixer: &Mixer, voices: &mut dyn Voices) -> Option<(usize, f32)> {
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, voices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_rolling(true);
    let meters = Meters::new(8);
    let width = FRAMES as u64 * SUBTICKS_PER_FRAME;
    let mut out = Vec::new();
    for block in 0..8_u64 {
        plan.set_span(block * width, (block + 1) * width);
        let mut input = vec![0.0_f32; FRAMES];
        if block == 0 {
            input[MADE_AT as usize] = 1.0;
        }
        let mut output = vec![0.0_f32; FRAMES * 2];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            FRAMES,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        out.extend((0..FRAMES).map(|frame| output[frame * 2]));
    }
    // ⚠ A track that never played leaves the beat standing, so `None` is a
    // click that met it — `the_beat_alone_is_heard` is the presence half.
    out.iter()
        .enumerate()
        .find(|(_, sample)| sample.abs() > 1e-6)
        .map(|(at, sample)| (at, *sample))
}

/// ⚠ The beat: the live input, monitored, flipped — on a track of its own.
fn add_the_beat(mixer: &mut Mixer) {
    let beat = mixer.add(ChannelKind::Track, "Beat");
    match mixer.get_mut(beat) {
        Some(strip) => {
            strip.input = Some(0);
            strip.monitor = true;
            strip.chain = vec![hosted(INVERTER)];
        }
        None => panic!("the beat's strip is not there"),
    }
}

/// ⛔⛔ **A PART PLAYED FROM A HOSTED INSTRUMENT'S OWN NOTES LINES UP WITH
/// THE BEAT** — B-1 of the M2 closeout review.
///
/// ▶ The generator here is the track's INSTRUMENT — a note-emitting plugin
/// loaded where a synth goes — and the piano takes its plugin output. What it
/// emits answers a block behind, exactly as a note device's does; the take
/// already put it back (`BusLate::emitted`), but the bus told the piano its
/// part was on time — so the compensation held the piano back another block
/// to meet the generator's own track, and the part sounded two blocks behind
/// the beat it was written on.
#[test]
fn a_part_played_from_a_hosted_instruments_notes_lines_up_with_the_beat() {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let generator = mixer.add(ChannelKind::Track, "MIDI Master");
    let piano = mixer.add(ChannelKind::Track, "Piano");
    match mixer.get_mut(generator) {
        Some(strip) => {
            strip.instrument = Some(hosted(GENERATOR));
            strip.notes = Some(0);
            // ⚠ An empty MIDI track: the generator is its bus's only source.
            strip.plays_own_notes = false;
        }
        None => panic!("the generator's strip is not there"),
    }
    match mixer.get_mut(piano) {
        Some(strip) => {
            strip.instrument = Some(hosted(CLICKER));
            strip.notes = Some(1);
            strip.notes_from = Some(generator);
        }
        None => panic!("the piano's strip is not there"),
    }
    add_the_beat(&mut mixer);
    let residual = null_of(
        &mixer,
        &mut Clicks {
            given: Arc::default(),
        },
    );
    assert_eq!(
        residual, None,
        "⛔ the piano's click and the beat it was written on did not cancel: the piano plays a \
         hosted instrument's notes a block late, the bus said they were on time, and the mix \
         held the piano back another block to meet the instrument's own track"
    );
}

/// ⚠ **A synth that makes no notes, a block behind like every hosted voice.**
struct Synth;

impl ForeignDevice for Synth {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        samples.fill(0.0);
    }

    /// ⚠ What a sandboxed voice declares: the block it runs behind.
    fn latency_samples(&self) -> u32 {
        FRAMES as u32
    }

    fn name(&self) -> &str {
        "Synth"
    }
}

/// ⛔ **A chord device that answers in step**, writing its one note at
/// [`MADE_AT`] of the first block it is given time in.
struct Chord {
    made: bool,
}

impl ForeignDevice for Chord {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[TimedNote],
        events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        if samples.is_empty() || self.made {
            return;
        }
        self.made = true;
        events_out.push(TimedNote {
            frame: MADE_AT,
            message: NoteMessage::On {
                note: PITCH,
                velocity: 1.0,
            },
        });
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn name(&self) -> &str {
        "Chord"
    }
}

/// The in-step chord device.
const CHORD: [u8; 16] = [4; 16];
/// The synth that makes no notes.
const SYNTH: [u8; 16] = [5; 16];

/// The chord device, a synth that makes no notes, the clicking piano and the
/// flip.
struct Doubling;

impl Voices for Doubling {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        match key {
            CHORD => Some(Box::new(Chord { made: false })),
            SYNTH => Some(Box::new(Synth)),
            QUIET => Some(Box::new(Quiet)),
            CLICKER => Some(Box::new(Clicker)),
            INVERTER => Some(Box::new(Invert)),
            _ => None,
        }
    }
}

/// ⚠ **A track doubling another's part**: the lead plays an in-step chord
/// device's note through the hosted `instrument`, a block behind like every
/// hosted voice, and the piano takes the lead's plugin output — answers the
/// first frame of the null that did not cancel.
fn doubled_from(instrument: [u8; 16]) -> Option<(usize, f32)> {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let lead = mixer.add(ChannelKind::Track, "Lead");
    let piano = mixer.add(ChannelKind::Track, "Piano");
    match mixer.get_mut(lead) {
        Some(strip) => {
            strip.notes_chain = vec![hosted(CHORD)];
            strip.instrument = Some(hosted(instrument));
            strip.notes = Some(0);
        }
        None => panic!("the lead's strip is not there"),
    }
    match mixer.get_mut(piano) {
        Some(strip) => {
            strip.instrument = Some(hosted(CLICKER));
            strip.notes = Some(1);
            strip.notes_from = Some(lead);
        }
        None => panic!("the piano's strip is not there"),
    }
    add_the_beat(&mut mixer);
    null_of(&mixer, &mut Doubling)
}

/// ⚠ **The other half: a hosted synth that makes no notes does not make the
/// part it passes on late.** A track doubling a VSTi track's part plays notes
/// that left the note chain on time, however far behind the synth's own SOUND
/// is — counting the synth's delay against them would put the doubling a block
/// EARLY.
#[test]
fn a_part_doubled_from_a_synth_track_lines_up_with_the_beat() {
    assert_eq!(
        doubled_from(SYNTH),
        None,
        "⛔ the piano doubling a synth track's part did not line up with the beat: the synth's \
         own delay was counted against notes that left the note chain on time"
    );
}

/// ⛔⛔ **AND NEITHER DOES ONE THAT DECLARES A NOTE OUTPUT AND USES IT FOR
/// NOTHING** — the review of B-1. ▶ Kontakt, Superior Drummer and every JUCE
/// synth built with `ProducesMidiOutput` declare a note output and make no
/// notes; the bus said the lead's whole part was a block late, and the piano
/// doubling it played a block early against the lead.
#[test]
fn a_part_doubled_from_an_instrument_with_an_idle_note_output_lines_up() {
    assert_eq!(
        doubled_from(QUIET),
        None,
        "⛔ the piano doubling the lead played its part early: the lead's instrument declares a \
         note output, and its delay was counted against the lead's own notes, which are on time"
    );
}

/// ⚠ **A synth that declares a note output and never uses it** — Kontakt,
/// Superior Drummer, a JUCE synth with `ProducesMidiOutput`.
struct Quiet;

impl ForeignDevice for Quiet {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        samples.fill(0.0);
    }

    /// ⚠ It has a note output, declared — a block behind, as a live voice.
    fn emitted_notes_late_by(&self) -> Option<u32> {
        Some(FRAMES as u32)
    }

    /// ⚠ What a sandboxed voice declares: the block it runs behind.
    fn latency_samples(&self) -> u32 {
        FRAMES as u32
    }

    fn name(&self) -> &str {
        "Quiet"
    }
}

/// The synth with an idle note output.
const QUIET: [u8; 16] = [6; 16];

/// ⛔ **A generator with a delay of its own** — [`OWN_DELAY`] frames of
/// audio lookahead, which its notes do not have. In step (an export's
/// instance) its note comes back in the block it was made in; `behind` (the
/// live voice) a block later, like [`Generator`].
struct Emitting {
    behind: bool,
    pending: Option<u32>,
    made: bool,
    previous: u32,
    late: u32,
}

/// The audio delay the generator above declares, beside the block it runs
/// behind.
const OWN_DELAY: u32 = 32;

impl ForeignDevice for Emitting {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[TimedNote],
        events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        let frames = samples.len() / 2;
        samples.fill(0.0);
        self.late = 0;
        if frames == 0 {
            return;
        }
        let note = |frame| TimedNote {
            frame,
            message: NoteMessage::On {
                note: PITCH,
                velocity: 1.0,
            },
        };
        if self.behind {
            if let Some(frame) = self.pending.take() {
                events_out.push(note(frame));
                self.late = self.previous;
            }
            if !self.made {
                self.pending = Some(MADE_AT);
                self.made = true;
            }
        } else if !self.made {
            events_out.push(note(MADE_AT));
            self.made = true;
        }
        self.previous = u32::try_from(frames).unwrap_or(u32::MAX);
    }

    fn notes_late_by(&self) -> u32 {
        self.late
    }

    /// ⚠ Its notes are as late as the block it runs behind — never its own
    /// delay.
    fn emitted_notes_late_by(&self) -> Option<u32> {
        Some(if self.behind { FRAMES as u32 } else { 0 })
    }

    /// ⚠ Its own delay, and the block it runs behind when it does.
    fn latency_samples(&self) -> u32 {
        OWN_DELAY + if self.behind { FRAMES as u32 } else { 0 }
    }

    fn name(&self) -> &str {
        "Emitting"
    }
}

/// The generator with a delay of its own.
const EMITTING: [u8; 16] = [7; 16];

/// The generator with a delay of its own, the clicking piano and the flip.
struct Lookahead {
    behind: bool,
}

impl Voices for Lookahead {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        match key {
            EMITTING => Some(Box::new(Emitting {
                behind: self.behind,
                pending: None,
                made: false,
                previous: 0,
                late: 0,
            })),
            CLICKER => Some(Box::new(Clicker)),
            INVERTER => Some(Box::new(Invert)),
            _ => None,
        }
    }
}

/// ⚠ The null of a piano playing the part an [`Emitting`] generator makes
/// alone on an empty MIDI track, in step or `behind`.
fn played_from_a_lookahead_generator(behind: bool) -> Option<(usize, f32)> {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let generator = mixer.add(ChannelKind::Track, "MIDI Master");
    let piano = mixer.add(ChannelKind::Track, "Piano");
    match mixer.get_mut(generator) {
        Some(strip) => {
            strip.instrument = Some(hosted(EMITTING));
            strip.notes = Some(0);
            // ⚠ An empty MIDI track: the generator is its bus's only source.
            strip.plays_own_notes = false;
        }
        None => panic!("the generator's strip is not there"),
    }
    match mixer.get_mut(piano) {
        Some(strip) => {
            strip.instrument = Some(hosted(CLICKER));
            strip.notes = Some(1);
            strip.notes_from = Some(generator);
        }
        None => panic!("the piano's strip is not there"),
    }
    add_the_beat(&mut mixer);
    null_of(&mixer, &mut Lookahead { behind })
}

/// ⛔⛔ **A GENERATOR'S OWN DELAY IS NOT ITS NOTES' LATENESS — IN STEP** —
/// the review of B-1. ▶ The bus was declared as late as the generator's audio
/// (its lookahead), while its notes, in step in an export, are not late at
/// all: the piano playing them was [`OWN_DELAY`] frames early.
#[test]
fn a_generators_own_delay_does_not_move_its_part_in_step() {
    assert_eq!(
        played_from_a_lookahead_generator(false),
        None,
        "⛔ the piano playing an in-step generator's part did not line up: the bus was declared \
         as late as the generator's audio, and its notes are not late at all"
    );
}

/// ⛔⛔ **AND LIVE, ITS NOTES ARE AS LATE AS THE BLOCK IT RUNS BEHIND, NOT
/// THE BLOCK PLUS ITS LOOKAHEAD.**
#[test]
fn a_generators_own_delay_does_not_move_its_part_live() {
    assert_eq!(
        played_from_a_lookahead_generator(true),
        None,
        "⛔ the piano playing a live generator's part did not line up: the bus was declared as \
         late as the generator's audio, lookahead and all, and its notes are only a block late"
    );
}

/// ⚠ **The null measures something**: the beat alone is not silence.
#[test]
fn the_beat_alone_is_heard() {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let beat = mixer.add(ChannelKind::Track, "Beat");
    match mixer.get_mut(beat) {
        Some(strip) => {
            strip.input = Some(0);
            strip.monitor = true;
        }
        None => panic!("the beat's strip is not there"),
    }
    let mut plan = match mixer.to_graph(
        MAX_BLOCK_FRAMES,
        &mut Clicks {
            given: Arc::default(),
        },
    ) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_rolling(true);
    let meters = Meters::new(8);
    let mut input = vec![0.0_f32; FRAMES];
    input[MADE_AT as usize] = 1.0;
    let mut output = vec![0.0_f32; FRAMES * 2];
    plan.process(
        &input,
        1,
        &mut output,
        2,
        FRAMES,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );
    assert!(
        output.iter().any(|sample| sample.abs() > 0.1),
        "the beat rendered silence, so a null against it proves nothing"
    );
}

/// ⚠ **Not armed, nothing kept** — the presence half above is not a session
/// where every track records everything it hears.
#[test]
fn a_track_that_is_not_armed_keeps_none_of_it() {
    let (mut mixer, _, piano) = session();
    if let Some(strip) = mixer.get_mut(piano) {
        strip.armed = false;
    }
    let (take, _) = record(&mixer, 3);
    assert!(take.is_empty(), "an unarmed track recorded: {take:?}");
}
