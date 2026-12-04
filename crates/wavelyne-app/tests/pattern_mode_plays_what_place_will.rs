//! ⛔⛔ **PATTERN MODE PLAYS WHAT *PLACE PATTERN* WILL** — TASK-387C's Verify.
//!
//! ▶ Owner, 2026-10-31: *"The engine plays the pattern's parts through the
//! tracks' own devices (the graph, never a second preview voice), so what you
//! hear is what Place pattern will play."* Two claims, each held here the way
//! the product runs it:
//!
//! 1. **The render** — a pattern of two rows, heard in pattern mode, renders the
//!    same audio, sample for sample, as the same pattern placed at bar 1 and
//!    played in song mode; and none of the song's own clips is in it.
//! 2. **The next pass** — the real callback (`engine::render_block`, a real
//!    `Transport` wrapping the loop pattern mode hands it) and the real worker
//!    after every block, reading the copy `Listening::heard` answers: a step
//!    toggled while the pattern plays is heard on the next pass, and a step
//!    switched off is gone from it.
//! 3. **After the edit** (R5B, M3's closeout round five) — the same harness,
//!    doing what `reproject_with` does after a commit: a loop shortened under
//!    the playhead keeps looping, and a note whose step was switched off
//!    between its ON and its OFF is released, in pattern mode and in the song.
//!
//! ⚠ **Length proves nothing** (`an_arranged_song_renders_to_audio.rs`): the
//! render is checked against silence before it is compared at all.

use wavelyne_app::bounce;
use wavelyne_app::editor::NewNote;
use wavelyne_app::mixer::Projection;
use wavelyne_app::patternplay::{Listening, Mode};
use wavelyne_app::patternrack::{self, PatternRackEdit};
use wavelyne_app::playback::{frame_of_subtick, Playback, Playhead};
use wavelyne_audio::mixer::{ChannelKind, Mixer, NoVoices};
use wavelyne_audio::notes::NoteBank;
use wavelyne_audio::player::PlayerBank;
use wavelyne_audio::transport::SUBTICKS_PER_TICK;
use wavelyne_project::id::PatternId;
use wavelyne_project::op::Operation;
use wavelyne_project::project::Project;
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, ClipId, TrackId};

// ⚠ An integration test binary links the whole crate's dependency list.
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
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

const RATE: u32 = 48_000;

/// One bar of 4/4 at 960 PPQ.
const BAR: u64 = 3_840;

/// Commits a gesture, or says which half of it refused.
///
/// ⚠ A `match` rather than `expect`: `clippy.toml`'s test allowance covers a
/// `#[test]` function, not a helper beside one.
fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    at: i64,
) -> Operation {
    match project.commit(gesture, at) {
        Ok(Some(operation)) => operation,
        Ok(None) => panic!("the gesture changed nothing"),
        Err(error) => panic!("the project refused the gesture: {error}"),
    }
}

/// A rack gesture, committed.
fn rack(project: &mut Project, edit: &PatternRackEdit, at: i64) {
    match patternrack::gesture(project, AuthorId::nil(), edit) {
        Ok(gesture) => {
            let _ = commit(project, gesture, at);
        }
        Err(refused) => panic!("the rack refused it: {refused}"),
    }
}

/// Steps written into a row's part.
fn steps(project: &mut Project, pattern: PatternId, track: TrackId, add: &[(u64, u8)], at: i64) {
    let add: Vec<(u64, u64, u8)> = add
        .iter()
        .map(|&(start_tick, pitch)| (start_tick, 240, pitch))
        .collect();
    held_steps(project, pattern, track, &add, at);
}

/// Steps of their own lengths — `(start, length, pitch)`, in ticks.
fn held_steps(
    project: &mut Project,
    pattern: PatternId,
    track: TrackId,
    add: &[(u64, u64, u8)],
    at: i64,
) {
    rack(
        project,
        &PatternRackEdit::Steps {
            pattern: pattern.to_string(),
            track: track.to_string(),
            add: add
                .iter()
                .map(|&(start_tick, length_ticks, pitch)| NewNote {
                    start_tick,
                    length_ticks,
                    pitch,
                    velocity: 100,
                })
                .collect(),
            remove: Vec::new(),
            velocities: Vec::new(),
        },
        at,
    );
}

/// ⚠ The id of the note at `pitch` in `pattern`'s first row's part — what the
/// rack's step toggle names when it switches one off.
fn step_id(project: &Project, pattern: PatternId, pitch: u8) -> String {
    let Some(id) = project
        .pattern(pattern)
        .and_then(|found| found.rows[0].part)
        .and_then(|part| project.midi_source(part))
        .and_then(|part| part.notes.values().find(|note| note.pitch == pitch))
        .map(|note| note.id.to_string())
    else {
        panic!("no note at {pitch} in the pattern's part");
    };
    id
}

/// ⚠ A song of `Keys` alone and a pattern of `bars` bars holding it — the
/// loop the live tests play.
fn a_loop(bars: u16) -> (Project, PatternId, TrackId) {
    let mut song = Project::new(AuthorId::nil(), "Loop", 0);
    let keys = a_piano_track(&mut song, "Keys", 1);
    rack(
        &mut song,
        &PatternRackEdit::AddPattern {
            name: "Hook".to_owned(),
            like: None,
        },
        2,
    );
    let hook = song.patterns()[0].id;
    if bars != 1 {
        rack(
            &mut song,
            &PatternRackEdit::SetShape {
                pattern: hook.to_string(),
                bars,
                grid: 16,
            },
            3,
        );
    }
    (song, hook, keys)
}

/// ⛔ A MIDI track with a grand piano on it — notes that reach nothing render
/// silence, and every comparison would then measure the same nothing.
fn a_piano_track(project: &mut Project, name: &str, at: i64) -> TrackId {
    let track = Track::new(TrackKind::Midi, name);
    let id = track.id;
    let _ = commit(project, ops::add_track(track), at);
    let Some(track) = project.track(id) else {
        panic!("the track vanished after it was added");
    };
    let instrument = Device {
        id: wavelyne_project::id::DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: "factory.grandpiano".to_owned(),
        },
        domain: Domain::Instrument,
        enabled: true,
        params: Vec::new(),
        group: None,
        preset_name: None,
        state: Vec::new(),
        latency_samples: 0,
        samples: Vec::new(),
    };
    match wavelyne_project::chain::add_device(track, instrument, 0) {
        Ok(gesture) => {
            let _ = commit(project, gesture, at);
        }
        Err(refusal) => panic!("the chain refused an instrument: {refusal:?}"),
    }
    id
}

/// ⛔ **A song with a two-row pattern in its rack, and material of its own.**
///
/// `Keys` and `Bass` are the pattern's rows, each with steps; `Pad` is in no
/// pattern. The song's own clips — a part on `Pad` at bar 1 and one on `Keys`
/// at bar 3 — are what pattern mode must NOT play; they are answered so the
/// song-mode side can take them away again.
struct Song {
    project: Project,
    verse: PatternId,
    own: Vec<ClipId>,
}

fn a_song() -> Song {
    let mut project = Project::new(AuthorId::nil(), "Song", 0);
    let keys = a_piano_track(&mut project, "Keys", 1);
    let bass = a_piano_track(&mut project, "Bass", 2);
    let pad = a_piano_track(&mut project, "Pad", 3);
    rack(
        &mut project,
        &PatternRackEdit::AddPattern {
            name: "Verse".to_owned(),
            like: None,
        },
        4,
    );
    let verse = project.patterns()[0].id;
    // ⚠ With nothing open a new pattern takes every MIDI track; Pad leaves.
    rack(
        &mut project,
        &PatternRackEdit::RemoveRow {
            pattern: verse.to_string(),
            track: pad.to_string(),
        },
        5,
    );
    steps(
        &mut project,
        verse,
        keys,
        &[(0, 72), (960, 76), (1_920, 79), (2_880, 76)],
        6,
    );
    steps(&mut project, verse, bass, &[(0, 48), (1_920, 43)], 7);

    // The song's own material.
    let mut part = MidiSource::empty("Song part", BAR);
    let held = ops::note(AuthorId::nil(), 0, 960, 67, 100);
    part.notes.insert(held.id, held);
    let source = part.id;
    let _ = commit(&mut project, ops::add_midi_source(part), 8);
    let mut own = Vec::new();
    for (track, at) in [(pad, 0), (keys, 2 * BAR)] {
        let clip = ops::pattern_clip(track, source, at, BAR, "Song part");
        own.push(clip.id);
        let _ = commit(&mut project, ops::add_clip(clip), 9);
    }
    Song {
        project,
        verse,
        own,
    }
}

/// ⛔ The mix of `heard`, through a mixer projected from `song` — the session's
/// mixer, as the live path has it: the copy carries no faders of its own.
fn mix(heard: &Project, song: &Project) -> Vec<f32> {
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(song, &mut mixer);
    match bounce::render(
        heard,
        &mixer,
        &projection,
        RATE,
        None,
        bounce::Reading::Audible,
        0,
        wavelyne_app::exporting::silent(),
    ) {
        Ok(rendered) => rendered,
        Err(error) => panic!("the render failed: {error}"),
    }
}

fn peak(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0_f32, |most, sample| most.max(sample.abs()))
}

/// ⛔⛔ **TASK-387C's render test**: pattern mode with two rows renders the same
/// audio as the pattern placed at bar 1 and played in song mode.
#[test]
fn pattern_mode_renders_what_the_pattern_placed_at_bar_one_renders() {
    let Song {
        project,
        verse,
        own,
    } = a_song();
    let untouched = project.clone();

    // Pattern mode.
    let mut listening = Listening::default();
    let _ = listening.set(&project, Mode::Pattern, Some(verse), 0);
    let heard = listening.heard(&project);
    let pattern_mode = mix(heard, &project);
    assert_eq!(project, untouched, "⛔ pattern mode wrote into the song");

    // Song mode: the song's own clips taken away, the pattern placed at bar 1
    // through the arrangement's own door — *Place pattern*.
    let mut placed = project.clone();
    let _ = commit(&mut placed, ops::remove_clips(&own), 20);
    match wavelyne_app::arrangement::gesture(
        &placed,
        &wavelyne_app::arrangement::ArrangementEdit::PlaceRackPattern {
            pattern: verse.to_string(),
            start_tick: 0,
        },
    ) {
        Ok(gesture) => {
            let _ = commit(&mut placed, gesture, 21);
        }
        Err(refused) => panic!("Place pattern was refused: {refused}"),
    }
    let song_mode = mix(&placed, &placed);

    // ⛔ Not silence, and a bar long — or the comparison measures nothing.
    let bar_frames = usize::try_from(2 * RATE).unwrap_or(usize::MAX) * 2;
    assert!(
        peak(&pattern_mode) > 1e-3,
        "⛔ pattern mode rendered silence (peak {})",
        peak(&pattern_mode)
    );
    assert_eq!(
        pattern_mode.len(),
        bar_frames,
        "a one-bar pattern renders one bar"
    );
    assert_eq!(
        song_mode.len(),
        pattern_mode.len(),
        "the placed bar is as long"
    );

    // ⛔ The same audio, sample for sample.
    let first = pattern_mode
        .iter()
        .zip(&song_mode)
        .position(|(heard, placed)| heard.to_bits() != placed.to_bits());
    assert_eq!(
        first, None,
        "⛔ pattern mode and the pattern placed at bar 1 differ from sample {first:?}"
    );

    // ⛔ And the song's own clips are not in it: the song as it stands, at
    // bar 1, sounds the Pad part too.
    let song_as_it_is = mix(&project, &project);
    let differs = pattern_mode
        .iter()
        .zip(&song_as_it_is)
        .any(|(heard, song)| (heard - song).abs() > 1e-4);
    assert!(
        differs,
        "⛔ pattern mode played the arrangement's own clips"
    );
}

/// ⚠ The real callback and the real worker around the song's `Keys` track — the
/// shape `main.rs` runs: a block of `render_block`, then the worker's pass over
/// what `Listening::heard` answers.
struct Live {
    song: Project,
    listening: Listening,
    worker: Playback,
    players: std::sync::Arc<PlayerBank>,
    notes: std::sync::Arc<NoteBank>,
    slot: usize,
    audio: wavelyne_audio::schedule::AudioSide<wavelyne_audio::graph::RenderPlan>,
    timing: wavelyne_audio::schedule::AudioSide<wavelyne_audio::transport::Timing>,
    _plans: wavelyne_audio::schedule::Scheduler<wavelyne_audio::graph::RenderPlan>,
    timings: wavelyne_audio::schedule::Scheduler<wavelyne_audio::transport::Timing>,
    transport: wavelyne_audio::transport::Transport,
    controls: wavelyne_audio::engine::Controls,
    meters: wavelyne_audio::meter::Meters,
    click: wavelyne_audio::click::Metronome,
}

impl Live {
    /// The song, pattern mode on `pattern`, the transport rolling from where
    /// the switch put it.
    fn new(song: Project, pattern: PatternId, keys: TrackId) -> Self {
        Self::listening(song, Mode::Pattern, pattern, keys)
    }

    /// The same, with the switch on `mode` — on *Song* the song plays from
    /// bar 1, with no loop.
    fn listening(song: Project, mode: Mode, pattern: PatternId, keys: TrackId) -> Self {
        let mut listening = Listening::default();
        let start = listening.set(&song, mode, Some(pattern), 0).unwrap_or(0);
        let mut worker = Playback::new(RATE);
        // ⚠ From the SONG, as `reproject` does: the copy has the same tracks.
        worker.reproject(&song);
        let Some(slot) = worker.slot_of(keys) else {
            panic!("Keys was given no stream slot");
        };
        let players = std::sync::Arc::new(PlayerBank::new(worker.slots_needed()));
        let notes = std::sync::Arc::new(NoteBank::new(worker.slots_needed()));
        let mut mixer = Mixer::new();
        let channel = mixer.add(ChannelKind::Track, "Keys");
        if let Some(strip) = mixer.get_mut(channel) {
            strip.notes = Some(slot);
        }
        let Ok(mut plan) = mixer.to_graph(wavelyne_audio::graph::MAX_BLOCK_FRAMES, &mut NoVoices)
        else {
            panic!("the plan does not build");
        };
        plan.set_notes(std::sync::Arc::clone(&notes));
        let (plans, audio) = wavelyne_audio::schedule::channel();
        plans.publish(Box::new(plan));
        // ⛔ **The transport's loop is the COPY's**, through the same handover
        // `retime` publishes on — not one set by hand.
        let (timings, timing) = wavelyne_audio::schedule::channel();
        timings.publish(Box::new(wavelyne_app::timing::timing_of(
            listening.heard(&song),
        )));
        let controls = wavelyne_audio::engine::Controls::default();
        controls.locate(start);
        controls.play();
        let mut live = Self {
            song,
            listening,
            worker,
            players,
            notes,
            slot: slot as usize,
            audio,
            timing,
            _plans: plans,
            timings,
            transport: wavelyne_audio::transport::Transport::new(RATE),
            controls,
            meters: wavelyne_audio::meter::Meters::new(4),
            click: wavelyne_audio::click::Metronome::new(),
        };
        // ⚠ The worker runs while the transport stands, every 20 ms, so the
        // first beat is in the ring before Play's first block.
        live.pass();
        live
    }

    /// One 480-frame block of the callback, then the worker's pass.
    fn step(&mut self) {
        use wavelyne_audio::engine::{render_block, Block};
        let mut output = [0.0_f32; 480 * 2];
        render_block(
            &mut self.audio,
            &mut self.timing,
            &mut self.transport,
            &self.controls,
            &self.meters,
            &wavelyne_audio::taps::Taps::none(),
            Block {
                input: &[],
                input_channels: 0,
                output: &mut output,
                output_channels: 2,
            },
            None,
            &mut self.click,
        );
        self.pass();
    }

    /// ⛔ The worker's pass, over what `Listening::heard` answers — as
    /// `main.rs`'s `start_playback` runs it.
    fn pass(&mut self) {
        let players = std::sync::Arc::clone(&self.players);
        let (seen, clocks) = self.controls.observe(|| players.clocks());
        let heard = self.listening.heard(&self.song);
        let frame = frame_of_subtick(heard, seen.position, RATE);
        self.worker.follow(
            heard,
            &self.players,
            Some(&self.notes),
            &Playhead {
                frame,
                subtick: seen.position,
                jumps: seen.jumps,
                looping: seen.looping,
                laps: seen.laps,
                clocks,
            },
        );
        self.worker.plan_notes(
            heard,
            &self.notes,
            seen.position,
            seen.position + 960 * SUBTICKS_PER_TICK,
        );
    }

    /// Runs `blocks` blocks, counting how many times each of `pitches` went
    /// down.
    fn strikes(&mut self, blocks: usize, pitches: &[u8]) -> Vec<usize> {
        let mut struck = vec![0_usize; pitches.len()];
        let mut down = vec![false; pitches.len()];
        for _ in 0..blocks {
            self.step();
            let Some(ring) = self.notes.ring(self.slot) else {
                panic!("Keys has no note ring");
            };
            for (at, pitch) in pitches.iter().enumerate() {
                let now = ring.is_down(*pitch);
                if now && !down[at] {
                    struck[at] += 1;
                }
                down[at] = now;
            }
        }
        struck
    }

    /// ⛔ An edit to the SONG, then what `reproject` does after every commit.
    fn edit(&mut self, edit: &PatternRackEdit, at: i64) {
        rack(&mut self.song, edit, at);
        self.reprojected();
    }

    /// ⛔ **What `main.rs`'s `reproject_with` does after every commit**, in its
    /// order: the copy rebuilt (and where the playhead goes, if the loop now
    /// ends behind it), the worker's streams told, `retime`'s loop published —
    /// and the playhead located once all of that is done.
    fn reprojected(&mut self) {
        // ⚠ R6A-3: the locates counted before the heading is read.
        let locates = self.controls.locates();
        let relocated = self.listening.refresh(&self.song, self.controls.heading());
        self.worker.reproject(&self.song);
        self.timings.collect();
        self.timings
            .publish(Box::new(wavelyne_app::timing::timing_of(
                self.listening.heard(&self.song),
            )));
        if let Some(subticks) = relocated {
            self.controls.relocate(subticks, locates);
        }
    }

    /// Blocks until the playhead reaches `subticks`.
    fn until(&mut self, subticks: u64) {
        let mut blocks = 0;
        while self.controls.position() < subticks {
            self.step();
            blocks += 1;
            assert!(blocks < 10_000, "the playhead never reached {subticks}");
        }
    }

    /// Whether `pitch` is down on Keys' ring.
    fn down(&self, pitch: u8) -> bool {
        self.notes
            .ring(self.slot)
            .is_some_and(|ring| ring.is_down(pitch))
    }
}

/// ⛔⛔ **TASK-387C's next-pass test**: a step toggled while the pattern plays is
/// heard on the next pass — and one switched off is gone from it.
#[test]
fn a_step_toggled_while_the_pattern_plays_is_heard_on_the_next_pass() {
    // A one-bar pattern of Keys alone, a C on its downbeat: 96 000 frames a
    // pass at 120 BPM, two hundred blocks of 480.
    let mut song = Project::new(AuthorId::nil(), "Loop", 0);
    let keys = a_piano_track(&mut song, "Keys", 1);
    rack(
        &mut song,
        &PatternRackEdit::AddPattern {
            name: "Hook".to_owned(),
            like: None,
        },
        2,
    );
    let hook = song.patterns()[0].id;
    steps(&mut song, hook, keys, &[(0, 60)], 3);
    let mut live = Live::new(song, hook, keys);

    // The first half of pass 1: the C.
    assert_eq!(
        live.strikes(100, &[60, 64]),
        vec![1, 0],
        "pass 1 opens on its C"
    );

    // ⛔ An E switched on at beat 2 — which the playhead has already passed.
    steps(&mut live.song, hook, keys, &[(960, 64)], 10);
    live.reprojected();
    assert_eq!(
        live.strikes(100, &[60, 64]),
        vec![0, 0],
        "the rest of pass 1: the E is behind the playhead"
    );

    // ⛔ Pass 2 hears it.
    assert_eq!(
        live.strikes(100, &[60, 64]),
        vec![1, 1],
        "⛔ the step toggled in pass 1 was not heard on pass 2"
    );

    // ⛔ The C switched off, mid pass 2: pass 3 is the E alone.
    let Some(c) = live
        .song
        .pattern(hook)
        .and_then(|pattern| pattern.rows[0].part)
        .and_then(|part| live.song.midi_source(part))
        .and_then(|part| part.notes.values().find(|note| note.pitch == 60))
        .map(|note| note.id.to_string())
    else {
        panic!("the C is not in the part");
    };
    live.edit(
        &PatternRackEdit::Steps {
            pattern: hook.to_string(),
            track: keys.to_string(),
            add: Vec::new(),
            remove: vec![c],
            velocities: Vec::new(),
        },
        11,
    );
    let _ = live.strikes(100, &[]);
    assert_eq!(
        live.strikes(200, &[60, 64]),
        vec![0, 1],
        "⛔ the step switched off in pass 2 still sounded in pass 3"
    );
    let Some(ring) = live.notes.ring(live.slot) else {
        panic!("Keys has no note ring");
    };
    assert!(
        ring.sounding() <= 1,
        "notes were left sounding: {}",
        ring.sounding()
    );
}

/// ⛔⛔ **R5B-1 — A PATTERN SHORTENED UNDER THE PLAYHEAD KEEPS LOOPING.**
///
/// ▶ `Listening::set` puts the playhead back inside the pattern, and the
/// rebuild after a commit did not: a two-bar pattern set to one bar with the
/// playhead in bar 2 published the shorter loop, and the transport — which
/// wraps only a playhead INSIDE its loop — ran on into silence until Stop.
#[test]
fn a_pattern_shrunk_under_the_playhead_keeps_looping() {
    let (mut song, hook, keys) = a_loop(2);
    steps(&mut song, hook, keys, &[(0, 60)], 4);
    let mut live = Live::new(song, hook, keys);
    live.until((BAR + BAR / 2) * SUBTICKS_PER_TICK);
    let before = live.controls.position();
    assert!(
        before < 2 * BAR * SUBTICKS_PER_TICK,
        "inside the two-bar loop at {before}"
    );
    live.edit(
        &PatternRackEdit::SetShape {
            pattern: hook.to_string(),
            bars: 1,
            grid: 16,
        },
        10,
    );
    // Two bars of blocks: the one-bar loop comes round twice.
    let struck = live.strikes(400, &[60]);
    let after = live.controls.position();
    assert!(
        after < BAR * SUBTICKS_PER_TICK,
        "⛔⛔ after the pattern shrank to 1 bar under a playhead in bar 2, the playhead ran on \
         to {after} subticks (= {} ticks) and never wrapped",
        after / SUBTICKS_PER_TICK
    );
    assert!(
        struck[0] >= 1,
        "⛔⛔ the shortened loop never came round to its downbeat again"
    );
}

/// ⛔⛔ **R5B-2 — A STEP SWITCHED OFF BETWEEN ITS ON AND ITS OFF IS RELEASED.**
///
/// ▶ Notes go out a beat ahead. A C held from beat 3 to tick 3 360, its ON
/// already pushed when the step was switched off: its OFF was in nothing the
/// worker read any more, and the C rang on past its own end until the loop's
/// wrap released it.
#[test]
fn a_step_removed_after_its_on_was_pushed_is_released_at_its_end() {
    let (mut song, hook, keys) = a_loop(1);
    held_steps(&mut song, hook, keys, &[(1_920, 1_440, 60)], 4);
    let mut live = Live::new(song, hook, keys);
    // Beat 2 and a bit: the ON (1 920) is a beat ahead and pushed; the OFF
    // (3 360) is not.
    live.until(1_300 * SUBTICKS_PER_TICK);
    let c = step_id(&live.song, hook, 60);
    live.edit(
        &PatternRackEdit::Steps {
            pattern: hook.to_string(),
            track: keys.to_string(),
            add: Vec::new(),
            remove: vec![c],
            velocities: Vec::new(),
        },
        11,
    );
    // Tick 3 600: past the 3 360 its own OFF was at, before the 3 840 wrap.
    live.until(3_600 * SUBTICKS_PER_TICK);
    let at = live.controls.position() / SUBTICKS_PER_TICK;
    assert!(at < BAR, "the loop wrapped before the check, at tick {at}");
    assert!(
        !live.down(60),
        "⛔⛔ the switched-off C is still down at tick {at}, past the 3 360 its own OFF was \
         at — only the loop's wrap releases it"
    );
}

/// ⛔⛔ **R5B-2, IN THE SONG — A PLACED PART'S STEP SWITCHED OFF MID-NOTE IS
/// RELEASED**, with no loop to wrap and release it.
///
/// ▶ Stepping the rack of a part placed in the song (*Place pattern* links the
/// clip to the row's part) while the song plays: the note it took away from
/// under a sounding C was held until Stop.
#[test]
fn a_placed_parts_step_removed_mid_note_is_released_in_the_song() {
    let (mut song, hook, keys) = a_loop(1);
    held_steps(&mut song, hook, keys, &[(1_920, 1_440, 60)], 4);
    match wavelyne_app::arrangement::gesture(
        &song,
        &wavelyne_app::arrangement::ArrangementEdit::PlaceRackPattern {
            pattern: hook.to_string(),
            start_tick: 0,
        },
    ) {
        Ok(gesture) => {
            let _ = commit(&mut song, gesture, 5);
        }
        Err(refused) => panic!("Place pattern was refused: {refused}"),
    }
    let mut live = Live::listening(song, Mode::Song, hook, keys);
    // Mid-note: struck at 1 920, its OFF (3 360) more than a beat away.
    live.until(2_200 * SUBTICKS_PER_TICK);
    assert!(
        live.down(60),
        "the placed C does not sound — the check below would prove nothing"
    );
    let c = step_id(&live.song, hook, 60);
    live.edit(
        &PatternRackEdit::Steps {
            pattern: hook.to_string(),
            track: keys.to_string(),
            add: Vec::new(),
            remove: vec![c],
            velocities: Vec::new(),
        },
        11,
    );
    live.until(4_000 * SUBTICKS_PER_TICK);
    assert!(
        !live.down(60),
        "⛔⛔ the C switched off mid-note in a placed part is still down at tick {}, past its \
         own end — the song has no loop, so it is held until Stop",
        live.controls.position() / SUBTICKS_PER_TICK
    );
}

// ── R5B-4: an audio row whatever the song's comp says ───────────────────────

/// A mono 32-bit float WAV of `frames` frames, every one `value` — a file the
/// renderer reads back exactly.
fn a_constant_wav(name: &str, frames: u32, value: f32) -> std::path::PathBuf {
    let path =
        std::env::temp_dir().join(format!("wavelyne-comp-{name}-{}.wav", std::process::id()));
    let data = frames * 4;
    let mut bytes = Vec::with_capacity(44 + data as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&3_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * 4).to_le_bytes());
    bytes.extend_from_slice(&4_u16.to_le_bytes());
    bytes.extend_from_slice(&32_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for _ in 0..frames {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    if let Err(error) = std::fs::write(&path, bytes) {
        panic!("the fixture could not be written: {error}");
    }
    path
}

/// ▶ Pattern mode's render of an audio row whose clip — a chop at bar 21 — is
/// on the main lane; `comped` gives the song a comp choosing lane 1 over bars
/// 1–8, where a vocal's takes were comped.
fn an_audio_rows_peak(comped: bool, name: &str) -> f32 {
    let mut song = Project::new(AuthorId::nil(), "Song", 0);
    let track = Track::new(TrackKind::Audio, "Vox");
    let vox = track.id;
    let _ = commit(&mut song, ops::add_track(track), 1);
    let frames = RATE * 8;
    let path = a_constant_wav(name, frames, 0.5);
    let source = wavelyne_project::AudioSource {
        id: wavelyne_project::AudioSourceId::new(),
        name: name.to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: 1,
        sample_rate: RATE,
        frames: u64::from(frames),
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    let _ = commit(
        &mut song,
        ops::import_audio(source, vox, 20 * BAR, BAR, "chop"),
        2,
    );
    let Some(chop) = song.clips_on(vox).first().map(|clip| clip.id) else {
        panic!("the chop was not placed");
    };
    if comped {
        let Some(swipe) = ops::comp_swipe(&song, vox, 0, 8 * BAR, 1) else {
            panic!("the comp was refused");
        };
        let _ = commit(&mut song, swipe, 3);
    }
    rack(
        &mut song,
        &PatternRackEdit::AddPattern {
            name: "Hook".to_owned(),
            like: None,
        },
        10,
    );
    let hook = song.patterns()[0].id;
    rack(
        &mut song,
        &PatternRackEdit::AddRow {
            pattern: hook.to_string(),
            track: vox.to_string(),
        },
        20,
    );
    rack(
        &mut song,
        &PatternRackEdit::SetRowClip {
            pattern: hook.to_string(),
            track: vox.to_string(),
            clip: Some(chop.to_string()),
        },
        21,
    );
    let mut listening = Listening::default();
    let _ = listening.set(&song, Mode::Pattern, Some(hook), 0);
    let heard = listening.heard(&song);
    assert_eq!(
        heard.clips_on(vox).len(),
        1,
        "the row's clip is in the copy"
    );
    let rendered = mix(heard, &song);
    let _ = std::fs::remove_file(&path);
    peak(&rendered)
}

/// ⚠ The control: with no comp, the audio row is heard in pattern mode — so
/// the silence below is the comp's.
#[test]
fn an_audio_row_is_heard_in_pattern_mode() {
    let heard = an_audio_rows_peak(false, "plain");
    assert!(
        heard > 0.1,
        "the control: the audio row was silent ({heard})"
    );
}

/// ⛔⛔ **AN AUDIO ROW IS HEARD IN PATTERN MODE WHATEVER THE SONG'S COMP SAYS**
/// — R5B-4, the M3 closeout's fifth review round (387.2, 2026-10-31).
///
/// ▶ `Track::to_listen` kept the song's comp, and a comp names which take
/// LANE plays over its bars — the song's bars. ⚠ The pattern's copy of the
/// row's clip sits on the main lane at the pattern's bar 1, so a comp over the
/// song's bars 1–8 choosing lane 1 silenced it: a vocal chop dropped into a
/// pattern played nothing, with nothing to say why. ⛔ A pattern loops at no
/// place on the song's timeline, as its automation does not apply
/// (`Track::to_listen`), so neither does the comp.
#[test]
fn an_audio_row_is_heard_in_pattern_mode_whatever_the_songs_comp_says() {
    let heard = an_audio_rows_peak(true, "comped");
    assert!(
        heard > 0.1,
        "⛔⛔ the audio row is silent in pattern mode ({heard}): the copy kept the song's comp, \
         which chooses lane 1 over bars 1–8"
    );
}
