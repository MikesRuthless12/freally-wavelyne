//! ⛔⛔ **A PART A HOSTED GENERATOR PLAYS IS RECORDED AS ONE CLIP, ON ITS
//! TICK, AND ONE UNDO TAKES IT AWAY** — TASK-361, the whole chain.
//!
//! *Its parts reach Wavelyne's tracks as clips, … recorded through The
//! plugin boundary.* Freally MIDI Master's CLAP is a `note-effect`, so a
//! producer loads it on a MIDI track's note chain, points a second track at it
//! — *MIDI From → track → Plug-in Output* — arms that track and records.
//!
//! ```text
//!   wavelyne_project: "MIDI Master" (a CLAP, Domain::Note) and "Piano"
//!     (input.notes_from = MIDI Master, armed)
//!     → wavelyne_app::mixer::Projection: the plugin on the NOTE chain
//!       → Mixer::to_graph: a foreign note device, a bus, a capturing reader
//!         → RenderPlan::process: run on the block's time, a block behind
//!           → NoteCapture → notecapture::take_gesture → ONE Operation
//! ```
//!
//! ⚠ `a_hosted_part_lands_on_its_tick.rs` in `wavelyne-audio` holds the
//! engine's half against a hand-built mixer; this one starts where a producer
//! starts — a `Project`, edited through its own operations — and ends with
//! the clip in it and the undo that removes it.
//!
//! ⚠ **No real plugin.** The stand-in behaves as the sandbox's voice does from
//! the graph's side: no time, no run; one block behind; and it says how late.

use std::sync::Arc;

use wavelyne_app::mixer::Projection;
use wavelyne_app::notecapture;
use wavelyne_audio::capture::NoteCapture;
use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{Mixer, Voices};
use wavelyne_audio::rack::ForeignDevice;
use wavelyne_audio::transport::SUBTICKS_PER_TICK;
use wavelyne_dsp::device::{Context, NoteMessage, TimedNote};
use wavelyne_project::id::{AuthorId, DeviceId, TrackId};
use wavelyne_project::track::{Device, DeviceKind, Domain, PluginIdentity, Track, TrackKind};
use wavelyne_project::{ops, History, Project};

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `wavelyne-audio`'s `audio_thread.rs`.
use engine as _;
use freally_extract as _;
use freally_library as _;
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
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

/// One block of frames.
const FRAMES: usize = 128;

/// Where in its first block the generator writes its note.
const MADE_AT: u32 = 10;

/// The pitch it writes, and holds for a block.
const PITCH: u8 = 64;

/// ⛔ **A hosted generator, as the graph sees a sandboxed one** — see the
/// module header.
#[derive(Default)]
struct Generator {
    /// What it made last call, waiting to be handed back.
    pending: Vec<TimedNote>,
    /// How many blocks it has run.
    blocks: u32,
    /// The length of the last block it ran.
    previous: u32,
    /// How late what it handed back this call is.
    late: u32,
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
        self.late = 0;
        if frames == 0 {
            return;
        }
        if !self.pending.is_empty() {
            events_out.append(&mut self.pending);
            self.late = self.previous;
        }
        // ⚠ A note on in its first block and off in its second — a part.
        match self.blocks {
            0 => self.pending.push(TimedNote {
                frame: MADE_AT,
                message: NoteMessage::on(PITCH, 100.0 / 127.0),
            }),
            1 => self.pending.push(TimedNote {
                frame: MADE_AT,
                message: NoteMessage::off(PITCH),
            }),
            _ => {}
        }
        self.blocks += 1;
        self.previous = u32::try_from(frames).unwrap_or(u32::MAX);
    }

    fn notes_late_by(&self) -> u32 {
        self.late
    }

    fn latency_samples(&self) -> u32 {
        FRAMES as u32
    }

    fn name(&self) -> &str {
        "MIDI Master"
    }
}

/// This machine: it has the generator the project names.
struct Installed {
    key: [u8; 16],
}

impl Voices for Installed {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        (key == self.key).then(|| Box::new(Generator::default()) as Box<dyn ForeignDevice>)
    }
}

/// ⚠ `match` rather than `expect` — an integration test's free helper is
/// neither a `#[test]` fn nor a `#[cfg(test)]` module.
fn commit(project: &mut Project, gesture: ops::Gesture, at: i64) {
    match project.commit(gesture, at) {
        Ok(Some(_)) => {}
        other => panic!("the gesture did not commit: {other:?}"),
    }
}

/// ⛔ **The session**: the generator's track, and the armed piano taking its
/// plugin output.
fn session() -> (Project, TrackId, TrackId, DeviceId) {
    let mut project = Project::new(AuthorId::new(), "Song", 0);
    let generator = Track::new(TrackKind::Midi, "MIDI Master");
    let generator_id = generator.id;
    commit(&mut project, ops::add_track(generator), 0);
    let mut piano = Track::new(TrackKind::Midi, "Piano");
    piano.input.notes_from = Some(generator_id);
    piano.armed = true;
    let piano_id = piano.id;
    commit(&mut project, ops::add_track(piano), 1);

    let device = Device {
        id: DeviceId::new(),
        // ⛔ **A CLAP whose features say `note-effect`** — what the bundled
        // MIDI Master is, and what puts it on the NOTE chain.
        kind: DeviceKind::Clap {
            identity: PluginIdentity {
                uid: "com.mikeweaver.freally-midi-master".to_owned(),
                name: "Freally MIDI Master".to_owned(),
                vendor: "Mike Weaver".to_owned(),
                version: "1.0.0".to_owned(),
            },
        },
        domain: Domain::Note,
        enabled: true,
        state: Vec::new(),
        params: Vec::new(),
        samples: Vec::new(),
        preset_name: None,
        group: None,
        latency_samples: 0,
    };
    let device_id = device.id;
    let found = match project.track(generator_id) {
        Some(found) => found,
        None => panic!("the generator's track is not there"),
    };
    let gesture = match wavelyne_project::chain::add_device(found, device, 0) {
        Ok(gesture) => gesture,
        Err(refusal) => panic!("the chain refused the generator: {refusal:?}"),
    };
    commit(&mut project, gesture, 2);
    (project, generator_id, piano_id, device_id)
}

/// The project on a mixer, each MIDI track on a note stream of its own.
fn a_mixer_for(project: &Project) -> Mixer {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    Projection::default().apply(project, &mut mixer);
    // ⚠ What `Projection::wire_streams` does from a `Playback`: one note slot
    // per track. A MIDI track's instrument node exists only with one.
    let ids: Vec<_> = mixer
        .channels()
        .iter()
        .filter(|channel| channel.name != "Master")
        .map(|channel| channel.id)
        .collect();
    for (slot, id) in ids.into_iter().enumerate() {
        if let Some(channel) = mixer.get_mut(id) {
            channel.notes = u32::try_from(slot).ok();
        }
    }
    mixer
}

/// ⛔ **Records `blocks` blocks** — one tick a frame, so a frame and a tick
/// are the same number — and answers what was captured.
fn record(
    mixer: &Mixer,
    device: DeviceId,
    blocks: u64,
) -> Vec<wavelyne_audio::capture::CapturedNote> {
    let mut voices = Installed {
        key: device.to_bytes(),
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
    let width = FRAMES as u64 * SUBTICKS_PER_TICK;
    for block in 0..blocks {
        plan.set_span(block * width, (block + 1) * width);
        let input = vec![0.0_f32; FRAMES];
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
    }
    keep.drain()
}

/// ⛔⛔ **THE GATE: THE PART LANDS AS ONE CLIP ON THE PIANO, ITS NOTE ON THE
/// TICK IT WAS MADE ON — AND ONE UNDO TAKES IT AWAY.**
///
/// ▶ Red before TASK-361: the generator on the note chain was handed no time
/// and never ran, so nothing was recorded; and once it ran, its note came back
/// a block late and was recorded a block (128 ticks here) after the tick it
/// was written on.
#[test]
fn a_generators_part_is_recorded_as_one_clip_on_its_tick() {
    let (mut project, _, piano, device) = session();
    let mixer = a_mixer_for(&project);
    let blocks = 4;
    let captured = record(&mixer, device, blocks);
    let until = blocks * FRAMES as u64 * SUBTICKS_PER_TICK;

    let author = project.author();
    let Some((gesture, count)) = notecapture::take_gesture(
        &project,
        &captured,
        0,
        until,
        0,
        piano,
        "MIDI Master take",
        author,
    ) else {
        panic!(
            "⛔ nothing was recorded from the generator: it was never run on the block's time, \
             so it never made a note ({captured:?})"
        );
    };
    assert_eq!(count, 1, "one note was played, so one note is kept");
    commit(&mut project, gesture, 10);

    let clips = project.clips_on(piano);
    assert_eq!(clips.len(), 1, "⛔ the take is not one clip on the piano");
    let clip = clips[0];
    let wavelyne_project::clip::ClipContent::Midi { source_id, .. } = clip.content else {
        panic!("the take is not a MIDI clip");
    };
    let Some(source) = project.midi_source(source_id) else {
        panic!("the clip plays a pattern the project does not have");
    };
    let starts: Vec<(u64, u64, u8)> = source
        .notes
        .values()
        .map(|note| (note.start_tick, note.length_ticks, note.pitch))
        .collect();
    assert_eq!(
        starts,
        vec![(u64::from(MADE_AT), FRAMES as u64, PITCH)],
        "⛔ the note was made at tick {MADE_AT} and held for a block, and the clip says \
         otherwise — a hosted plugin answers a block behind, and the take did not take that \
         block back off"
    );

    // ⛔ One undo, and the whole take — clip and pattern — is gone.
    let mut history = History::from_log(project.log().operations());
    if !matches!(history.undo(&mut project, author, 11), Ok(Some(_))) {
        panic!("⛔ the take could not be undone");
    }
    assert!(
        project.clips_on(piano).is_empty(),
        "⛔ one undo left the take's clip on the piano"
    );
    assert!(
        project.midi_source(source_id).is_none(),
        "⛔ one undo left the take's pattern behind, with nothing playing it"
    );
}
