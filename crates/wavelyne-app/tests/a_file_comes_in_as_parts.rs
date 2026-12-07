//! ⛔⛔ **A FILE COMES IN AS ITS PARTS** — TASK-362, Freally Handscore's intake.
//!
//! ▶ An audio file keeps its melody, chords and bass and leaves its drums out;
//! a `.mid` is split into its parts; either lands as MIDI tracks named for
//! their role, on the default instrument, from the tick it was asked for, as
//! ONE operation.
//!
//! ⚠ **Through the file, the way the job does it.** Every fixture here is
//! written by this test — a phrase rendered from known notes, a `.mid` written
//! byte by byte — and goes to disk; `intake::read` reads it back as the worker
//! does, and `intake::plan` plans the one operation that is committed. Nothing
//! is handed to the planner already in pieces, and no recording enters the
//! repository.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use wavelyne_app::clipconvert::HearAt;
use wavelyne_app::intake::{self, FileKind, Intake, Job, Over, PartNames, Polled, Role, Step, Why};
use wavelyne_app::session::Session;
use wavelyne_project::template::Template;
use wavelyne_project::track::{DeviceKind, Track, TrackKind};
use wavelyne_project::{
    AudioSource, AudioSourceId, AuthorId, ClipContent, ClipId, History, Project, TrackId,
};

// ⚠ Workspace dependencies this test does not use directly.
use engine as _;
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
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

const RATE: u32 = 48_000;
/// The phrase's tempo, and the project's.
const BPM: f64 = 120.0;
/// Four bars of 4/4.
const BEATS: usize = 16;

// ── The phrase, rendered ────────────────────────────────────────────────────

/// ⛔ **The melody, written down** — a quarter note on every beat, high on the
/// keys and never the same bar twice (the extractor reads four identical bars
/// as a one-bar loop, which is right, and not this test's question).
const MELODY: [u8; BEATS] = [
    76, 79, 81, 79, 77, 76, 74, 76, 77, 79, 81, 84, 83, 79, 76, 72,
];
/// Each bar's triad, held: C, F, G, C — below the melody, above the bass.
const CHORDS: [[u8; 3]; 4] = [[60, 64, 67], [60, 65, 69], [59, 62, 67], [60, 64, 67]];
/// Each bar's root, two half notes, low.
const BASS: [u8; 4] = [36, 41, 43, 36];

fn hz(pitch: u8) -> f32 {
    440.0 * 2_f32.powf((f32::from(pitch) - 69.0) / 12.0)
}

fn frame_of(beat: f64) -> usize {
    // ⚠ Rounded, so a beat is a whole number of samples at every tempo used.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frame = (beat * 60.0 / BPM * f64::from(RATE)).round() as usize;
    frame
}

/// A pitched note added into `out`: its partials at `amps`, a short attack and
/// release so it is struck rather than clicked.
fn tone(out: &mut [f32], from_beat: f64, beats: f64, pitch: u8, amps: &[f32]) {
    let start = frame_of(from_beat);
    let end = frame_of(from_beat + beats).min(out.len());
    let attack = RATE as usize / 200;
    let release = RATE as usize / 50;
    let f = hz(pitch);
    for (i, sample) in out[start..end].iter_mut().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let t = i as f32 / RATE as f32;
        let left = end - start - i;
        #[allow(clippy::cast_precision_loss)]
        let envelope =
            (i.min(attack) as f32 / attack as f32).min(left.min(release) as f32 / release as f32);
        let mut value = 0.0;
        for (n, amp) in amps.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let partial = (n + 1) as f32;
            value += amp * (2.0 * std::f32::consts::PI * f * partial * t).sin();
        }
        *sample += value * envelope;
    }
}

/// A kick: a sine falling from 120 Hz to 50, a tenth of a second.
fn kick(out: &mut [f32], beat: f64) {
    let start = frame_of(beat);
    let length = RATE as usize / 10;
    let mut phase = 0.0_f32;
    for i in 0..length.min(out.len().saturating_sub(start)) {
        #[allow(clippy::cast_precision_loss)]
        let t = i as f32 / RATE as f32;
        let f = 50.0 + 70.0 * (1.0 - t * 10.0).max(0.0);
        phase += 2.0 * std::f32::consts::PI * f / RATE as f32;
        out[start + i] += phase.sin() * 0.8 * (1.0 - t * 10.0).max(0.0);
    }
}

/// White noise, decaying over `seconds` — a hat, or a snare's crack.
fn noise(out: &mut [f32], beat: f64, seconds: f32, amp: f32, seed: &mut u32) {
    let start = frame_of(beat);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let length = (seconds * RATE as f32) as usize;
    for i in 0..length.min(out.len().saturating_sub(start)) {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        #[allow(clippy::cast_precision_loss)]
        let white = (*seed as f32 / u32::MAX as f32) * 2.0 - 1.0;
        #[allow(clippy::cast_precision_loss)]
        let decay = 1.0 - i as f32 / length as f32;
        out[start + i] += white * amp * decay;
    }
}

/// ⛔ **A beat**: a kick on one and three, a snare's crack on two and four,
/// hats on every sixteenth — the crack and the hats high-passed at 3 kHz, as
/// the extractor's own drum fixture builds them, so they sit above the parts
/// rather than in the lead band.
fn beat(length: usize) -> Vec<f32> {
    beat_with(length, 16)
}

/// [`beat`], with bar four's hats stopping after `last_hats` of its sixteenths.
///
/// ⚠ The extractor folds bars whose HITS repeat into one bar
/// (`grid::collapse`), whatever their pitches; a fill keeps the four bars four.
fn beat_with(length: usize, last_hats: u32) -> Vec<f32> {
    let mut out = vec![0.0_f32; length];
    let mut crack = vec![0.0_f32; length];
    let mut seed = 0x2545_f491_u32;
    for bar in 0..4 {
        let at = f64::from(bar) * 4.0;
        kick(&mut out, at);
        kick(&mut out, at + 2.0);
        noise(&mut crack, at + 1.0, 0.08, 0.9, &mut seed);
        noise(&mut crack, at + 3.0, 0.08, 0.9, &mut seed);
        for sixteenth in 0..if bar == 3 { last_hats } else { 16 } {
            noise(
                &mut crack,
                at + f64::from(sixteenth) * 0.25,
                0.02,
                0.45,
                &mut seed,
            );
        }
    }
    let crack = freally_extract::bands::band(&crack, RATE, Some(3_000.0), None);
    for (sample, high) in out.iter_mut().zip(crack) {
        *sample += high;
    }
    out
}

/// ⛔⛔ **THE CORPUS PHRASE**: four bars of a melody over held chords and a
/// bassline, at [`BPM`] — and, with `drums`, a [`beat`] under them.
fn phrase(drums: bool) -> Vec<f32> {
    let mut out = vec![0.0_f32; frame_of(BEATS as f64) + RATE as usize / 4];
    for (beat, pitch) in MELODY.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        tone(&mut out, beat as f64, 0.9, *pitch, &[0.22, 0.08, 0.04]);
    }
    for (bar, triad) in CHORDS.iter().enumerate() {
        for pitch in triad {
            #[allow(clippy::cast_precision_loss)]
            tone(&mut out, bar as f64 * 4.0, 3.95, *pitch, &[0.07, 0.02]);
        }
    }
    for (bar, root) in BASS.iter().enumerate() {
        for half in 0..2 {
            #[allow(clippy::cast_precision_loss)]
            tone(
                &mut out,
                bar as f64 * 4.0 + f64::from(half) * 2.0,
                1.9,
                *root,
                &[0.3, 0.1],
            );
        }
    }
    if drums {
        for (sample, hit) in out.iter_mut().zip(beat(frame_of(BEATS as f64))) {
            *sample += hit;
        }
    }
    out
}

/// `samples` as a mono 16-bit WAV.
fn wav(path: &Path, samples: &[f32]) {
    let data = u32::try_from(samples.len() * 2).unwrap_or(u32::MAX);
    let mut bytes = Vec::with_capacity(44 + samples.len() * 2);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * 2).to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for sample in samples {
        #[allow(clippy::cast_possible_truncation)]
        let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    write(path, &bytes);
}

/// ⛔ `samples` as a mono 16-bit **AIFF** — big-endian, its rate an 80-bit
/// float — so a format Wavelyne's own WAV reader cannot open is read through
/// the extractor's decode door.
fn aiff(path: &Path, samples: &[f32]) {
    let frames = u32::try_from(samples.len()).unwrap_or(u32::MAX);
    let data = frames * 2;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"FORM");
    bytes.extend_from_slice(&(4 + 8 + 18 + 8 + 8 + data).to_be_bytes());
    bytes.extend_from_slice(b"AIFFCOMM");
    bytes.extend_from_slice(&18_u32.to_be_bytes());
    bytes.extend_from_slice(&1_u16.to_be_bytes());
    bytes.extend_from_slice(&frames.to_be_bytes());
    bytes.extend_from_slice(&16_u16.to_be_bytes());
    // 48 000 as an IEEE 754 80-bit extended float.
    bytes.extend_from_slice(&[0x40, 0x0E, 0xBB, 0x80, 0, 0, 0, 0, 0, 0]);
    bytes.extend_from_slice(b"SSND");
    bytes.extend_from_slice(&(8 + data).to_be_bytes());
    bytes.extend_from_slice(&0_u32.to_be_bytes());
    bytes.extend_from_slice(&0_u32.to_be_bytes());
    for sample in samples {
        #[allow(clippy::cast_possible_truncation)]
        let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        bytes.extend_from_slice(&value.to_be_bytes());
    }
    write(path, &bytes);
}

fn write(path: &Path, bytes: &[u8]) {
    if let Err(error) = std::fs::write(path, bytes) {
        panic!("the fixture is writable at {}: {error}", path.display());
    }
}

// ── A Standard MIDI File, written by hand ──────────────────────────────────

fn varint(mut value: u32) -> Vec<u8> {
    let mut out = vec![u8::try_from(value & 0x7F).unwrap_or(0)];
    value >>= 7;
    while value > 0 {
        out.insert(0, u8::try_from((value & 0x7F) | 0x80).unwrap_or(0));
        value >>= 7;
    }
    out
}

/// One track's events at ABSOLUTE ticks, written out as an `MTrk`.
fn track_chunk(mut events: Vec<(u64, Vec<u8>)>, end: u64) -> Vec<u8> {
    events.sort_by_key(|(tick, _)| *tick);
    let mut body = Vec::new();
    let mut last = 0_u64;
    for (tick, bytes) in events {
        body.extend(varint(u32::try_from(tick - last).unwrap_or(0)));
        body.extend(bytes);
        last = tick;
    }
    body.extend(varint(u32::try_from(end.saturating_sub(last)).unwrap_or(0)));
    body.extend([0xFF, 0x2F, 0x00]);
    let mut out = b"MTrk".to_vec();
    out.extend(u32::try_from(body.len()).unwrap_or(0).to_be_bytes());
    out.extend(body);
    out
}

/// A note's on and off on `channel`, at ABSOLUTE ticks.
fn note(channel: u8, at: u64, length: u64, key: u8, velocity: u8) -> [(u64, Vec<u8>); 2] {
    [
        (at, vec![0x90 | channel, key, velocity]),
        (at + length, vec![0x80 | channel, key, 0]),
    ]
}

/// The file's division: half the project's, so every tick is rescaled.
const DIVISION: u64 = 480;
/// Four bars of 4/4 at the file's division.
const SONG_END: u64 = 16 * DIVISION;

/// ⛔ **A layered loop**, as a producer exports one: a conductor at 100 BPM,
/// then the melody on channel 1, the chords on 2, the bass on 3 and a kit on
/// GM channel 10 — four bars.
fn layered_mid() -> Vec<u8> {
    let tempo = 600_000_u32.to_be_bytes();
    let conductor = track_chunk(
        vec![
            (0, vec![0xFF, 0x51, 0x03, tempo[1], tempo[2], tempo[3]]),
            (0, vec![0xFF, 0x58, 0x04, 4, 2, 24, 8]),
        ],
        SONG_END,
    );
    let melody: Vec<(u64, Vec<u8>)> = MELODY
        .iter()
        .enumerate()
        .flat_map(|(beat, key)| note(0, beat as u64 * DIVISION, DIVISION / 2, *key, 100))
        .collect();
    let chords: Vec<(u64, Vec<u8>)> = CHORDS
        .iter()
        .enumerate()
        .flat_map(|(bar, triad)| {
            triad
                .iter()
                .flat_map(move |key| note(1, bar as u64 * 4 * DIVISION, 4 * DIVISION, *key, 80))
        })
        .collect();
    let bass: Vec<(u64, Vec<u8>)> = BASS
        .iter()
        .enumerate()
        .flat_map(|(bar, key)| {
            (0..2).flat_map(move |half| {
                note(
                    2,
                    (bar as u64 * 4 + half * 2) * DIVISION,
                    2 * DIVISION,
                    *key,
                    90,
                )
            })
        })
        .collect();
    let kit: Vec<(u64, Vec<u8>)> = (0..16_u64)
        .flat_map(|beat| {
            note(
                9,
                beat * DIVISION,
                DIVISION / 4,
                if beat % 2 == 0 { 36 } else { 38 },
                110,
            )
        })
        .collect();

    let mut out = b"MThd".to_vec();
    out.extend(6_u32.to_be_bytes());
    out.extend(1_u16.to_be_bytes());
    out.extend(5_u16.to_be_bytes());
    out.extend(u16::try_from(DIVISION).unwrap_or(0).to_be_bytes());
    out.extend(conductor);
    out.extend(track_chunk(melody, SONG_END));
    out.extend(track_chunk(chords, SONG_END));
    out.extend(track_chunk(bass, SONG_END));
    out.extend(track_chunk(kit, SONG_END));
    out
}

// ── The project, and reading the parts back off it ─────────────────────────

/// A scratch folder for one test, emptied first.
fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavelyne-intake-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(error) = std::fs::create_dir_all(&dir) {
        panic!("the scratch folder is makeable: {error}");
    }
    dir
}

fn a_project() -> Project {
    Project::new(AuthorId::nil(), "Intake", 0)
}

/// What the project hears a file against, at its first tick: 120 BPM, 4/4.
fn heard_at() -> HearAt {
    HearAt {
        bpm: BPM,
        numerator: 4,
        denominator: 4,
    }
}

/// The names the page sends, as an English producer's would be.
fn names() -> PartNames {
    PartNames {
        melody: "Melody".to_owned(),
        counter: "Counter".to_owned(),
        chords: "Chords".to_owned(),
        bass: "Bassline".to_owned(),
    }
}

/// `path`, read as the worker reads it, every step wanted.
fn read(path: &Path) -> intake::Made {
    match intake::read(path, heard_at(), &|_| true) {
        Ok(made) => made,
        Err(refused) => panic!("⛔ {} was refused: {refused:?}", path.display()),
    }
}

fn commit(project: &mut Project, gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>)) {
    if !matches!(project.commit(gesture, 1), Ok(Some(_))) {
        panic!("⛔ the parts did not commit");
    }
}

fn named<'a>(project: &'a Project, name: &str) -> &'a Track {
    match project
        .tracks()
        .into_iter()
        .find(|track| track.name == name)
    {
        Some(track) => track,
        None => panic!("⛔ no track is called {name}"),
    }
}

/// One note as `(start, length, pitch)`.
type NoteAt = (u64, u64, u8);

/// The one clip on a track: where it starts, how long, its name and its notes
/// in tick order.
fn clip_on(project: &Project, track: TrackId) -> (u64, u64, String, Vec<NoteAt>) {
    let clips = project.clips_on(track);
    assert_eq!(clips.len(), 1, "⛔ a part is not one clip");
    let clip = clips[0];
    let ClipContent::Midi { source_id, .. } = clip.content else {
        panic!("⛔ a part's clip is not MIDI");
    };
    let Some(source) = project.midi_source(source_id) else {
        panic!("⛔ a part's clip names no pattern");
    };
    let notes = source
        .notes_in_time_order()
        .into_iter()
        .map(|note| (note.start_tick, note.length_ticks, note.pitch))
        .collect();
    (clip.start_tick, clip.length_ticks, clip.name.clone(), notes)
}

/// The instrument on a track, by its stock id.
fn instrument_on(track: &Track) -> Option<String> {
    track
        .chain
        .devices
        .iter()
        .find_map(|device| match &device.kind {
            DeviceKind::Stock { type_id } => Some(type_id.clone()),
            _ => None,
        })
}

/// The names of the tracks after the first `skip`.
fn names_after(project: &Project, skip: usize) -> Vec<String> {
    project
        .tracks()
        .into_iter()
        .skip(skip)
        .map(|track| track.name.clone())
        .collect()
}

/// ⛔ **How much of `notes`' sounding time the written line's pitch classes
/// hold**, as a share. ⚠ By time, not by count: the extractor reads a step
/// between two held roots as a glitch of a sixtieth of a beat or two, and two
/// such slivers must not outvote the bassline they sit between.
fn share_written(notes: &[NoteAt], written: &[u8]) -> f64 {
    let total: u64 = notes.iter().map(|note| note.1).sum();
    if total == 0 {
        return 0.0;
    }
    let held: u64 = notes
        .iter()
        .filter(|note| written.iter().any(|pitch| pitch % 12 == note.2 % 12))
        .map(|note| note.1)
        .sum();
    #[allow(clippy::cast_precision_loss)]
    let share = held as f64 / total as f64;
    share
}

// ── ⛔⛔ The corpus: a rendered phrase's parts found ─────────────────────────

#[test]
fn a_rendered_phrase_comes_in_as_its_melody_and_bass_and_no_drums() {
    let dir = scratch("corpus");
    let file = dir.join("Phrase.wav");
    wav(&file, &phrase(true));

    let made = read(&file);
    assert_eq!(made.kind, FileKind::Audio);
    let found: Vec<Role> = intake::plan(&a_project(), &made, 0, &names()).said.found;
    // ⛔ No chords from a recording: a chord is never named from audio (US 10,283,101 B2,
    // the owner's word of 2026-12-05) — its melody and its bass, by their measured pitch.
    assert_eq!(
        found,
        vec![Role::Melody, Role::Bass],
        "⛔ the phrase's melody and bass were not both found"
    );
    // ⛔ **The beat is no part of it, and moves nothing.** The same phrase with
    // no beat under it is found as the same three parts. ⚠ In a mix whose hits
    // are mostly struck notes the extractor never reads a kit at all (its kit
    // test is that most hits stop short), so here the drums are simply not a
    // part; a beat-led loop's kit IS heard, and left out — the next test.
    let bare = dir.join("Bare.wav");
    wav(&bare, &phrase(false));
    assert_eq!(
        intake::plan(&a_project(), &read(&bare), 0, &names())
            .said
            .found,
        found,
        "⛔ the beat changed which parts were found"
    );

    // ⛔ Landed: two MIDI tracks named for their role, no drums track and no chords, each on
    // the default instrument, each one clip named for the file, from tick 0.
    let mut project = a_project();
    let before = project.track_count();
    let planned = intake::plan(&project, &made, 0, &names());
    commit(&mut project, planned.gesture);
    assert_eq!(names_after(&project, before), vec!["Melody", "Bassline"]);
    for name in ["Melody", "Bassline"] {
        let track = named(&project, name);
        assert_eq!(track.kind, TrackKind::Midi);
        assert_eq!(
            instrument_on(track).as_deref(),
            Some(wavelyne_app::preview::MIDI_DEFAULT_INSTRUMENT),
            "⛔ {name} is not on the default instrument"
        );
        let (start, _, clip, notes) = clip_on(&project, track.id);
        assert_eq!(start, 0);
        assert_eq!(clip, "Phrase");
        assert!(!notes.is_empty(), "⛔ {name} landed empty");
    }

    // ⛔ And they are the phrase's: the melody on the written melody's notes, the
    // bass low on its roots.
    let melody = clip_on(&project, named(&project, "Melody").id).3;
    assert!(
        share_written(&melody, &MELODY) >= 0.75,
        "⛔ the melody track is not the phrase's melody: {melody:?}"
    );
    let bass = clip_on(&project, named(&project, "Bassline").id).3;
    assert!(
        bass.iter().all(|note| note.2 < 60),
        "⛔ the bass is not low: {bass:?}"
    );
    assert!(
        share_written(&bass, &BASS) >= 0.75,
        "⛔ the bass track is not the phrase's bassline: {bass:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_beat_led_loop_keeps_its_bassline() {
    // ⛔ A loop led by its kit, a short bass on every eighth under it: the bassline kept.
    // ⛔ And nothing said about drums: a recording's kit is never told apart from the rest
    // by its sound (US 10,283,101 B2; the extractor makes no drum part from audio).
    let dir = scratch("beatled");
    let mut out = beat(frame_of(BEATS as f64));
    for (bar, root) in BASS.iter().enumerate() {
        for eighth in 0..8 {
            #[allow(clippy::cast_precision_loss)]
            tone(
                &mut out,
                bar as f64 * 4.0 + f64::from(eighth) * 0.5,
                0.35,
                *root,
                &[0.35, 0.1],
            );
        }
    }
    let file = dir.join("Groove.wav");
    wav(&file, &out);
    let made = read(&file);
    assert!(
        !made.drums_left_out,
        "⛔ a recording claimed to have told its drums apart"
    );
    let said = intake::plan(&a_project(), &made, 0, &names()).said;
    assert!(!said.drums_left_out);
    assert!(
        said.found.contains(&Role::Bass),
        "⛔ the bassline was lost with the drums: {:?}",
        said.found
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_aiff_is_heard_through_the_extractors_door_as_a_wav_is() {
    // ⛔ Wavelyne's own reader is WAV only; the intake decodes through
    // `freally_extract::decode`, the door that reads AIFF, FLAC, MP3, M4A and OGG.
    let dir = scratch("aiff");
    let file = dir.join("Phrase.aiff");
    aiff(&file, &phrase(false));
    let made = read(&file);
    let said = intake::plan(&a_project(), &made, 0, &names()).said;
    assert!(
        said.found.contains(&Role::Melody) && said.found.contains(&Role::Bass),
        "⛔ the AIFF's parts were not heard: {:?}",
        said.found
    );
    assert!(
        !made.drums_left_out,
        "a phrase with no beat has no drums to leave out"
    );
    let _ = std::fs::remove_dir_all(dir);
}

// ── A `.mid` split into its parts ───────────────────────────────────────────

#[test]
fn a_mid_is_split_into_its_parts_on_their_ticks_and_its_drums_left_out() {
    let dir = scratch("mid");
    let file = dir.join("Loop.mid");
    write(&file, &layered_mid());

    let made = read(&file);
    assert_eq!(made.kind, FileKind::Midi);
    assert!(
        made.drums_left_out,
        "⛔ the kit on channel 10 was not left out"
    );

    // ⛔ Landed at bar 2 of a 960-PPQ project: the file's 480 doubles.
    let mut project = a_project();
    let before = project.track_count();
    let at = 4 * 960;
    let planned = intake::plan(&project, &made, at, &names());
    assert_eq!(
        planned.said.found,
        vec![Role::Melody, Role::Chords, Role::Bass]
    );
    commit(&mut project, planned.gesture);
    assert_eq!(
        names_after(&project, before),
        vec!["Melody", "Chords", "Bassline"]
    );

    // ⚠ A pattern's notes are its own, from its start; the clip places it.
    let (start, length, clip, melody) = clip_on(&project, named(&project, "Melody").id);
    assert_eq!((start, length, clip.as_str()), (at, 16 * 960, "Loop"));
    let written: Vec<NoteAt> = MELODY
        .iter()
        .enumerate()
        .map(|(beat, key)| (beat as u64 * 960, 480, *key))
        .collect();
    assert_eq!(
        melody, written,
        "⛔ the melody did not land note for note on its ticks"
    );

    let bass = clip_on(&project, named(&project, "Bassline").id).3;
    assert_eq!(bass.len(), 8);
    assert!(bass
        .iter()
        .zip(BASS.iter().flat_map(|key| [*key, *key]))
        .all(|(note, key)| note.2 == key));
    let chords = clip_on(&project, named(&project, "Chords").id).3;
    assert_eq!(chords.len(), 12, "⛔ a chord lost a note");

    // ⚠ The file's tempo is not the project's: a part lands on the project's
    // grid, and the project keeps its own 120.
    assert_eq!(project.tempo_map().len(), a_project().tempo_map().len());
    let _ = std::fs::remove_dir_all(dir);
}

// ── One operation, undo exact ───────────────────────────────────────────────

#[test]
fn the_parts_are_one_operation_and_undo_puts_the_project_back_exactly() {
    let dir = scratch("undo");
    let file = dir.join("Loop.mid");
    write(&file, &layered_mid());
    let made = read(&file);

    let mut project = a_project();
    let author = project.author();
    let ops_before = project.log().len();
    let tracks: Vec<Track> = project.tracks().into_iter().cloned().collect();
    let clips = project.clip_count();
    let sources = project.midi_sources().count();
    let tempo = project.tempo_map().to_vec();

    let planned = intake::plan(&project, &made, 0, &names());
    assert!(!planned.gesture.1.is_empty(), "⛔ the plan changes nothing");
    commit(&mut project, planned.gesture);
    assert_eq!(
        project.log().len(),
        ops_before + 1,
        "⛔ the parts were more than one undo step"
    );
    assert_eq!(project.track_count(), tracks.len() + 3);

    let mut history = History::from_log(project.log().operations());
    if !matches!(history.undo(&mut project, author, 2), Ok(Some(_))) {
        panic!("⛔ the import could not be undone");
    }
    let after: Vec<Track> = project.tracks().into_iter().cloned().collect();
    assert_eq!(after, tracks, "⛔ undo left a track behind");
    assert_eq!(project.clip_count(), clips);
    assert_eq!(project.midi_sources().count(), sources);
    assert_eq!(project.tempo_map(), tempo.as_slice());
    let _ = std::fs::remove_dir_all(dir);
}

// ── A refused format, named ─────────────────────────────────────────────────

#[test]
fn a_format_this_build_cannot_bring_in_is_refused_by_its_name() {
    let dir = scratch("refused");
    let refused = |name: &str, bytes: &[u8]| {
        let file = dir.join(name);
        write(&file, bytes);
        match intake::read(&file, heard_at(), &|_| true) {
            Ok(_) => panic!("⛔ {name} came in"),
            Err(refused) => refused,
        }
    };

    // ⛔ A kind the intake does not read at all: named, before a byte is read.
    let wma = refused("Song.wma", b"0&\xb2u\x8ef\xcf\x11");
    assert_eq!((wma.why, wma.format.as_str()), (Why::Unsupported, "WMA"));
    let txt = refused("notes.txt", b"not music");
    assert_eq!((txt.why, txt.format.as_str()), (Why::Unsupported, "TXT"));

    // ⛔ One of the six by name, that will not decode: named too.
    let ogg = refused("Broken.ogg", b"this is not an ogg stream at all");
    assert!(matches!(ogg.why, Why::Undecodable | Why::Codec), "{ogg:?}");
    assert_eq!(ogg.format, "OGG");
    let mid = refused("Broken.mid", b"MThd\0\0\0\x06\0\x02");
    assert_eq!((mid.why, mid.format.as_str()), (Why::Undecodable, "MIDI"));

    // ⚠ Silence and a drum loop are not formats: said as what they are.
    wav(&dir.join("Quiet.wav"), &vec![0.0_f32; RATE as usize * 2]);
    let silent = match intake::read(&dir.join("Quiet.wav"), heard_at(), &|_| true) {
        Ok(_) => panic!("⛔ silence came in"),
        Err(refused) => refused,
    };
    assert_eq!(silent.why, Why::Silent);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_drum_loop_alone_is_refused_as_nothing_heard() {
    let dir = scratch("drums");
    let file = dir.join("Beat.wav");
    wav(&file, &beat(frame_of(BEATS as f64)));
    match intake::read(&file, heard_at(), &|_| true) {
        Ok(made) => panic!("⛔ a drum loop came in as {:?}", made.imported.found),
        // ⛔ Nothing in it heard as notes: its kit is never named by its sound (US 10,283,101 B2).
        Err(refused) => assert_eq!(refused.why, Why::NothingHeard, "{refused:?}"),
    }
    let _ = std::fs::remove_dir_all(dir);
}

// ── Cancel leaves the project untouched ─────────────────────────────────────

/// The job's poll once it has ended (a minute at most).
fn ended(intake: &Intake) -> Polled {
    let started = Instant::now();
    loop {
        match intake.poll() {
            Polled::Running { .. } => {}
            other => return other,
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "⛔ the job never ended"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_cancelled_job_never_lands_and_the_next_one_does() {
    let dir = scratch("cancel");
    let file = dir.join("Phrase.wav");
    wav(&file, &phrase(true));

    // How long a read takes here, so the wait below outlasts the let-go one.
    let clock = Instant::now();
    let _ = read(&file);
    let takes = clock.elapsed();

    // ⚠ A real session, so the parts land the way the seam lands them.
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let ops_before = session.project().log().len();
    let tracks_before = session.project().track_count();

    let runner = Intake::default();
    let job = Job {
        path: file.clone(),
        at_tick: 0,
        hear: heard_at(),
        names: names(),
        over: Over::of(&session),
    };
    let first = runner.start(job.clone());
    assert!(
        matches!(runner.poll(), Polled::Running { job, step: Step::Reading | Step::Decoding | Step::Hearing, .. } if job == first),
        "⛔ a started job is not running"
    );
    runner.cancel();

    // ⛔ Let go: nothing comes back, however long it is waited for.
    let until = Instant::now() + takes * 3 + Duration::from_secs(2);
    while Instant::now() < until {
        assert!(
            matches!(runner.poll(), Polled::Idle),
            "⛔ a cancelled job came back"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(
        session.project().log().len(),
        ops_before,
        "⛔ the project changed under a cancel"
    );
    assert_eq!(session.project().track_count(), tracks_before);

    // The next job is the one wanted, and only it lands.
    let midi = dir.join("Loop.mid");
    write(&midi, &layered_mid());
    let second = runner.start(Job { path: midi, ..job });
    assert_ne!(first, second);
    match ended(&runner) {
        Polled::Done { job, made, asked } => {
            assert_eq!(job, second);
            let planned =
                match intake::plan_over(&session, asked.over, &made, asked.at_tick, &asked.names) {
                    Ok(planned) => planned,
                    Err(refused) => panic!("⛔ the next job was refused: {refused:?}"),
                };
            if !matches!(session.commit(planned.gesture, 1), Ok(Some(_))) {
                panic!("⛔ the next job did not commit");
            }
        }
        other => panic!("⛔ the next job did not finish: {other:?}"),
    }
    assert_eq!(session.project().log().len(), ops_before + 1);
    assert_eq!(session.project().track_count(), tracks_before + 3);
    // ⚠ Handed over once.
    assert!(matches!(runner.poll(), Polled::Idle));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_heard_over_one_project_never_lands_in_the_project_that_replaced_it() {
    // ⛔ A job lands on the poll that finds it finished, seconds after it was
    // asked for. A producer who opened another project meanwhile must never find
    // the file's parts in it — and one who only edited this one still gets them.
    let dir = scratch("replaced");
    let file = dir.join("Loop.mid");
    write(&file, &layered_mid());
    let made = read(&file);

    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let over = Over::of(&session);
    let edited = wavelyne_project::ops::add_track(Track::new(TrackKind::Audio, "Vox"));
    if !matches!(session.commit(edited, 1), Ok(Some(_))) {
        panic!("the edit did not commit");
    }
    assert!(
        intake::plan_over(&session, over, &made, 0, &names()).is_ok(),
        "⛔ an edit made while the file was heard lost the import"
    );

    // File ▸ New: the project is replaced.
    session.start_over(&Template::factory(), 2);
    let tracks = session.project().track_count();
    match intake::plan_over(&session, over, &made, 0, &names()) {
        Ok(_) => panic!("⛔ the parts would have landed in the project that replaced theirs"),
        Err(refused) => assert_eq!(refused.why, Why::Replaced),
    }
    assert_eq!(session.project().track_count(), tracks);
    let _ = std::fs::remove_dir_all(dir);
}

// ── ⛔⛔ A lead-in before beat one: the parts land where the file sounds them ─

/// ⛔ **One division of the extractor's grid** (`grid::DIVISIONS_PER_BAR`, 96 to
/// a bar of 4/4) — the unit it places every note to: 40 ticks at 960 PPQ, 21 ms
/// at 120.
fn division() -> u64 {
    960 * 4 / u64::from(freally_extract::grid::DIVISIONS_PER_BAR)
}

/// ⛔ **The phrase over a beat with a fill, after `lead_in` seconds of
/// silence.** ⚠ A beat, because the phrase alone gives the extractor too few
/// hits to measure a grid: with none it takes the project's tempo and puts beat
/// one at the top of the file, and a lead-in can then move nothing.
fn grooved_after(lead_in: f64) -> Vec<f32> {
    let mut mix = phrase(false);
    for (sample, hit) in mix.iter_mut().zip(beat_with(frame_of(BEATS as f64), 13)) {
        *sample += hit;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let mut out = vec![0.0_f32; (lead_in * f64::from(RATE)).round() as usize];
    out.extend(mix);
    out
}

/// ⛔ **How far from where it sounds each written melody note landed**, the
/// file's top at `at` — signed, in ticks: the nearest landed note of its pitch
/// class within half a beat, or `None`.
fn melody_landings(landed: &[(u64, u8)], at: u64, lead_in: f64) -> Vec<Option<i64>> {
    MELODY
        .iter()
        .enumerate()
        .map(|(beat, pitch)| {
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_possible_wrap
            )]
            let sounds = (at as f64 + (lead_in * BPM / 60.0 + beat as f64) * 960.0).round() as i64;
            landed
                .iter()
                .filter(|(_, landed)| landed % 12 == pitch % 12)
                .map(|(tick, _)| {
                    #[allow(clippy::cast_possible_wrap)]
                    let off = *tick as i64 - sounds;
                    off
                })
                .filter(|off| off.unsigned_abs() < 480)
                .min_by_key(|off| off.unsigned_abs())
        })
        .collect()
}

/// The melody track's notes, on the timeline, of `file` landed at `at`.
fn melody_landed(file: &Path, at: u64) -> Vec<(u64, u8)> {
    let made = read(file);
    let mut project = a_project();
    let planned = intake::plan(&project, &made, at, &names());
    commit(&mut project, planned.gesture);
    let (start, _, _, notes) = clip_on(&project, named(&project, "Melody").id);
    notes.iter().map(|note| (start + note.0, note.2)).collect()
}

/// ⛔⛔ **A RECORDING WITH A LEAD-IN LANDS ITS PARTS WHERE IT SOUNDS THEM.**
///
/// ▶ The clip conversion's suspected defect, asked of the intake: the
/// extractor counts its ticks from beat one — where its grid puts beat one,
/// `offset_seconds` from the top of the file — and the parts were landed with
/// that beat one at the tick asked for. A file with silence before its first
/// beat would then land its parts early, or late, by where beat one is: never
/// under the same file dropped as a clip at the same tick — the blend this
/// module's note promises — nor under the clip they were asked from.
///
/// ⚠ **Measured against the same file with no lead-in**: the extractor's own
/// placement (its pitch tracker starts a note a division or two before it is
/// struck) is the same both ways, and a lead-in may not move the parts off it.
/// ⛔ Every melody note heard both ways lands within one [`division`] of where
/// it landed with none, and at least half are heard both ways, so the
/// comparison is never of nothing. ⚠ Half, not the corpus test's three in four
/// (which is of the melody's sounding time, not of its notes): over a beat the
/// extractor hears eleven of this melody's sixteen notes within half a beat
/// with no lead-in at all. 0.2 s and 0.3 s fall on no beat (the free reading
/// puts beat one after the first silence and a beat before the file starts for
/// the second); half a second is a whole beat.
#[test]
fn a_recording_with_a_lead_in_lands_its_parts_where_it_sounds_them() {
    let at = 4 * 960;
    let dir = scratch("leadin");
    let top = dir.join("Top.wav");
    wav(&top, &grooved_after(0.0));
    let control = melody_landings(&melody_landed(&top, at), at, 0.0);
    for (tag, lead_in) in [("After", 0.2), ("Before", 0.3), ("Beat", 0.5)] {
        let file = dir.join(format!("{tag}.wav"));
        wav(&file, &grooved_after(lead_in));
        let moved = melody_landings(&melody_landed(&file, at), at, lead_in);
        let both: Vec<(usize, i64, i64)> = control
            .iter()
            .zip(&moved)
            .enumerate()
            .filter_map(|(beat, pair)| match pair {
                (Some(without), Some(with)) => Some((beat, *without, *with)),
                _ => None,
            })
            .collect();
        assert!(
            both.len() * 2 >= MELODY.len(),
            "⛔ with {lead_in} s before beat one, only {} of {} melody notes were heard with \
             and without it — without: {control:?}; with: {moved:?}",
            both.len(),
            MELODY.len(),
        );
        let moved_off: Vec<&(usize, i64, i64)> = both
            .iter()
            .filter(|(_, without, with)| (with - without).unsigned_abs() > division())
            .collect();
        assert!(
            moved_off.is_empty(),
            "⛔ with {lead_in} s before beat one, {} of {} melody notes did not land where \
             they sound — (beat, ticks off without the lead-in, with it): {moved_off:?}",
            moved_off.len(),
            both.len(),
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

// ── ⛔⛔ The clip's door: an audio clip's file, as parts, from its start ─────

/// Where the clip sits: bar three.
const CLIP_AT: u64 = 8 * 960;

fn commit_to(
    session: &mut Session,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
) {
    if !matches!(session.commit(gesture, 1), Ok(Some(_))) {
        panic!("⛔ the fixture did not commit");
    }
}

/// ⛔ **A session with an audio clip on it at [`CLIP_AT`]**, its file at `path`
/// — or none, as an embedded take has — and the take's track and the clip.
fn session_with_clip(path: Option<&Path>) -> (Session, TrackId, ClipId) {
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let track = Track::new(TrackKind::Audio, "Take");
    let track_id = track.id;
    commit_to(&mut session, wavelyne_project::ops::add_track(track));
    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "Phrase".to_owned(),
        path: path.map(|path| path.to_string_lossy().into_owned()),
        embedded: path.is_none(),
        channels: 1,
        sample_rate: RATE,
        frames: frame_of(BEATS as f64) as u64,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    let gesture =
        wavelyne_project::ops::import_audio(source, track_id, CLIP_AT, 16 * 960, "Phrase");
    let Some(clip) = gesture.1.iter().find_map(|edit| match edit.target {
        wavelyne_project::op::Target::Clip { id } => Some(id),
        _ => None,
    }) else {
        panic!("import_audio makes a clip");
    };
    commit_to(&mut session, gesture);
    (session, track_id, clip)
}

/// ⛔ `asked` run on the intake's worker, as the seam starts it.
fn run(session: &Session, asked: intake::OfClip) -> Polled {
    let runner = Intake::default();
    runner.start(Job {
        hear: intake::hear_at(session.project(), asked.at_tick),
        path: asked.path,
        at_tick: asked.at_tick,
        names: names(),
        over: Over::of(session),
    });
    ended(&runner)
}

/// ⛔⛔ **AN AUDIO CLIP'S FILE COMES IN AS PARTS, FROM THE CLIP'S START, AS ONE
/// UNDO** — the clip menu's *Import as parts*.
///
/// ⚠ The file is the PROJECT's — the source behind the clip, never a path the
/// page sent — and it runs through the explorer's own job: the worker, the
/// poll's plan over the project it was asked over, one commit.
#[test]
fn an_audio_clips_file_comes_in_as_parts_from_the_clips_start_as_one_undo() {
    let dir = scratch("clip");
    let file = dir.join("Phrase.wav");
    wav(&file, &phrase(false));
    let (mut session, take, clip) = session_with_clip(Some(&file));
    let ops_before = session.project().log().len();
    let tracks: Vec<Track> = session.project().tracks().into_iter().cloned().collect();

    let asked = match intake::of_clip(session.project(), clip) {
        Ok(asked) => asked,
        Err(refused) => panic!("⛔ the clip's file was refused: {refused:?}"),
    };
    assert_eq!(asked.path, file, "⛔ not the file behind the clip");
    assert_eq!(
        asked.at_tick, CLIP_AT,
        "⛔ the parts do not land at the clip's start"
    );

    match run(&session, asked) {
        Polled::Done { made, asked, .. } => {
            let planned =
                match intake::plan_over(&session, asked.over, &made, asked.at_tick, &asked.names) {
                    Ok(planned) => planned,
                    Err(refused) => panic!("⛔ the parts were refused: {refused:?}"),
                };
            commit_to(&mut session, planned.gesture);
        }
        other => panic!("⛔ the clip's file did not come in: {other:?}"),
    }
    assert_eq!(
        session.project().log().len(),
        ops_before + 1,
        "⛔ the parts were more than one undo step"
    );
    // ⛔ No chords from a recording (US 10,283,101 B2): the melody and the bass.
    assert_eq!(
        names_after(session.project(), tracks.len()),
        vec!["Melody", "Bassline"]
    );
    for name in ["Melody", "Bassline"] {
        let (start, _, clip_name, notes) =
            clip_on(session.project(), named(session.project(), name).id);
        assert_eq!(
            start, CLIP_AT,
            "⛔ {name} does not start at the clip's start"
        );
        assert_eq!(clip_name, "Phrase");
        assert!(!notes.is_empty(), "⛔ {name} landed empty");
    }
    // ⚠ The clip it came from is untouched.
    assert_eq!(session.project().clips_on(take).len(), 1);

    if !matches!(session.undo(2), Ok(Some(_))) {
        panic!("⛔ the import could not be undone");
    }
    let after: Vec<Track> = session.project().tracks().into_iter().cloned().collect();
    assert_eq!(
        after, tracks,
        "⛔ one undo did not take the whole import back"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔⛔ **A1-9 — THE CLIP'S PARTS NEVER LAND IN A PROJECT OPENED WHILE THE
/// CLIP WAS ASKED FOR.** The seam read the clip under one lock and noted the
/// project the job was asked over under a second: an Open between the two
/// noted the NEW project, and the old clip's parts landed in it.
///
/// ⚠ Watched red against the seam's own sequence — `of_clip`, the Open,
/// `Over::of` — and now driven through `intake::clip_job`, the one borrow the
/// seam reads all three in.
#[test]
fn a_clips_parts_never_land_in_a_project_opened_while_it_was_asked_for() {
    let dir = scratch("clip-replaced");
    let midi = dir.join("Loop.mid");
    write(&midi, &layered_mid());
    let made = read(&midi);
    let (mut session, _, clip) = session_with_clip(Some(&dir.join("Phrase.wav")));

    let job = match intake::clip_job(&session, clip, names()) {
        Ok(job) => job,
        Err(refused) => panic!("the clip was refused: {refused:?}"),
    };
    assert_eq!(
        job.at_tick, CLIP_AT,
        "⛔ the parts do not land at the clip's start"
    );
    // File ▸ Open while the file is heard.
    session.start_over(&Template::factory(), 2);

    let tracks = session.project().track_count();
    match intake::plan_over(&session, job.over, &made, job.at_tick, &job.names) {
        Ok(_) => panic!("⛔ the clip's parts would have landed in the project that replaced it"),
        Err(refused) => assert_eq!(refused.why, Why::Replaced),
    }
    assert_eq!(session.project().track_count(), tracks);
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔⛔ **A CLIP WHOSE FILE IS MISSING IS REFUSED BY NAME** — never a bar that
/// lands nothing, never a sentence that says nothing.
#[test]
fn a_clip_whose_file_is_missing_is_refused_by_name() {
    // ⛔ No file behind it at all, as an embedded take has: before any job.
    let (session, _, clip) = session_with_clip(None);
    assert_eq!(
        intake::of_clip(session.project(), clip).map_err(|refused| refused.why),
        Err(Why::Unreadable),
        "⛔ a clip with no file behind it was not refused as unreadable"
    );

    // ⛔ SEC-F1: on a share, never opened — said as what it is.
    let (session, _, clip) =
        session_with_clip(Some(Path::new(r"\\attacker.example\share\Take.wav")));
    assert_eq!(
        intake::of_clip(session.project(), clip).map_err(|refused| (refused.why, refused.format)),
        Err((Why::NotLocal, "WAV".to_owned())),
        "⛔ a clip on a share was not refused before its file was touched"
    );

    // ⛔ A file that was there and is not: the job refuses it by name, and
    // lands nothing.
    let gone = scratch("gone").join("Gone.wav");
    let (session, _, clip) = session_with_clip(Some(&gone));
    let ops_before = session.project().log().len();
    let asked = match intake::of_clip(session.project(), clip) {
        Ok(asked) => asked,
        Err(refused) => panic!("⛔ a local path was refused before the job: {refused:?}"),
    };
    match run(&session, asked) {
        Polled::Failed { refused, .. } => assert_eq!(
            (refused.why, refused.format.as_str()),
            (Why::Unreadable, "WAV"),
            "⛔ a missing file was not refused by name"
        ),
        other => panic!("⛔ a missing file did not fail: {other:?}"),
    }
    assert_eq!(session.project().log().len(), ops_before);

    // ⚠ A clip not there, or not audio — a race the menu cannot offer — is
    // answered in the clip conversion's own words.
    let (mut session, _, _) = session_with_clip(None);
    assert_eq!(
        intake::of_clip(session.project(), ClipId::new())
            .map_err(|refused| (refused.why, refused.detail)),
        Err((
            Why::NotLanded,
            wavelyne_app::clipconvert::ReadRefusal::NoSuchClip
                .message()
                .to_owned()
        ))
    );
    let keys = Track::new(TrackKind::Midi, "Keys");
    let keys_id = keys.id;
    commit_to(&mut session, wavelyne_project::ops::add_track(keys));
    let pattern = wavelyne_project::source::MidiSource::empty("Riff", 960);
    let pattern_id = pattern.id;
    commit_to(
        &mut session,
        wavelyne_project::ops::add_midi_source(pattern),
    );
    let placed = wavelyne_project::ops::place_pattern(keys_id, pattern_id, 0, 960, "Riff");
    let Some(riff) = placed.1.iter().find_map(|edit| match edit.target {
        wavelyne_project::op::Target::Clip { id } => Some(id),
        _ => None,
    }) else {
        panic!("place_pattern makes a clip");
    };
    commit_to(&mut session, placed);
    assert_eq!(
        intake::of_clip(session.project(), riff).map_err(|refused| (refused.why, refused.detail)),
        Err((
            Why::NotLanded,
            wavelyne_app::clipconvert::ReadRefusal::WrongKind
                .message()
                .to_owned()
        ))
    );
}

#[test]
fn a_job_asked_to_stop_at_a_step_stops_there_and_makes_nothing() {
    let dir = scratch("letgo");
    let file = dir.join("Phrase.wav");
    wav(&file, &phrase(false));
    let seen = std::cell::RefCell::new(Vec::new());
    let answer = intake::read(&file, heard_at(), &|step| {
        seen.borrow_mut().push(step);
        step != Step::Hearing
    });
    assert_eq!(
        answer.map(|_| ()).map_err(|refused| refused.why),
        Err(Why::LetGo)
    );
    assert_eq!(
        *seen.borrow(),
        vec![Step::Reading, Step::Decoding, Step::Hearing]
    );
    let _ = std::fs::remove_dir_all(dir);
}
