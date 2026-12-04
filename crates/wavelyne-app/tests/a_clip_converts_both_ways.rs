//! ⛔⛔ **A CLIP CONVERTS, END TO END, THROUGH A REAL FILE** — TASK-099A.
//!
//! ▶ **The pieces are not the claim.** `freally-extract` hears; `convert` plans;
//! `clipconvert` reads and renders; a Tauri command joins them. Every one of
//! those has gates of its own and all of them were green while the feature did
//! not exist, because nothing walked the whole path.
//!
//! ⛔ **So this walks it:**
//!
//! ```text
//!   a real .wav on the disk
//!     → clipconvert::reading: where the project says the samples are
//!       → wavelyne_explorer::stream::Source: the same decoder the browser uses
//!         → clipconvert::hear: onsets and pitch
//!           → convert::audio_to_midi: ONE gesture
//!             → Project::commit: a pattern the arrangement can draw
//! ```
//!
//! and then back the other way, through a real instrument and a real
//! `TakeWriter`.
//!
//! ⚠ **The fixture is RENDERED, never committed** — TASK-099A's own rule: a
//! known phrase through a known instrument, so the expected answer is known by
//! construction and no binary enters a repository that has already had 46 MB
//! rewritten out of its history.

// ⚠ Workspace dependencies this test does not use.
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
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

use wavelyne_project::convert::Beside;
use wavelyne_project::project::Project;
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId, ClipId, NoteId, TrackId};

const RATE: u32 = 48_000;
const PPQ: u64 = 960;

/// ⛔ **A phrase, rendered rather than committed.** Three notes a semitone
/// apart, each a beat long with a gap, through a stock instrument.
fn render_a_phrase() -> Vec<f32> {
    let mut device = match wavelyne_dsp::registry::build("modelled_synth", f64::from(RATE), 512) {
        Some(device) => device,
        None => panic!("crucible is in this build"),
    };
    let beat = RATE as usize / 2;
    let notes: Vec<wavelyne_dsp::audition::SequencedNote> = [60_u8, 64, 67]
        .iter()
        .enumerate()
        .map(|(index, note)| wavelyne_dsp::audition::SequencedNote {
            frame: index * beat,
            // ⚠ **Short of the next onset**, so each note has silence after it.
            // A legato phrase is a harder transcription problem and not the one
            // this gate is about.
            frames: beat * 2 / 3,
            note: *note,
            velocity: 100,
            pan: 0,
            fine: 0,
        })
        .collect();

    wavelyne_dsp::audition::render_sequence(
        device.as_mut(),
        &notes,
        beat * 3,
        RATE as usize / 2,
        f64::from(RATE),
    )
    .samples
}

/// Writes interleaved stereo where the project can find it, and answers the path.
fn write(dir: &std::path::Path, samples: &[f32]) -> std::path::PathBuf {
    let path = dir.join("Phrase.wav");
    let mut writer = match wavelyne_audio::wav::TakeWriter::create(&path, 2, RATE) {
        Ok(writer) => writer,
        Err(error) => panic!("a take is writable: {error}"),
    };
    match writer.write(samples) {
        Ok(()) => {}
        Err(error) => panic!("the samples are writable: {error}"),
    }
    match writer.finish() {
        Ok(take) => take.path,
        Err(error) => panic!("the header is patchable: {error}"),
    }
}

/// A project with an audio track and a MIDI track.
fn a_project() -> (Project, TrackId, TrackId) {
    let mut project = Project::new(AuthorId::new(), "Convert", 0);
    let audio = Track::new(TrackKind::Audio, "Take");
    let midi = Track::new(TrackKind::Midi, "Keys");
    let (audio_id, midi_id) = (audio.id, midi.id);
    for track in [audio, midi] {
        match project.commit(ops::add_track(track), 0) {
            Ok(_) => {}
            Err(error) => panic!("a track is addable: {error}"),
        }
    }
    (project, audio_id, midi_id)
}

/// The clip id inside a gesture.
fn clip_in(gesture: &(wavelyne_project::OpKind, Vec<wavelyne_project::Edit>)) -> ClipId {
    match gesture.1.iter().find_map(|edit| match edit.target {
        wavelyne_project::op::Target::Clip { id } => Some(id),
        _ => None,
    }) {
        Some(id) => id,
        None => panic!("the gesture makes a clip"),
    }
}

/// ⛔⛔ **AUDIO ON THE DISK BECOMES NOTES IN THE ARRANGEMENT.**
#[test]
fn an_audio_clip_on_the_disk_becomes_a_pattern_beside_it() {
    let dir = std::env::temp_dir().join(format!("wavelyne-convert-{}", std::process::id()));
    match std::fs::create_dir_all(&dir) {
        Ok(()) => {}
        Err(error) => panic!("a temp folder is makeable: {error}"),
    }
    let path = write(&dir, &render_a_phrase());

    // ⚠ **The source is described by the SCANNER**, exactly as a dropped file
    // is — one reader of a `.wav` header in the product, not two.
    let peaks = match wavelyne_explorer::peaks::scan(&path) {
        Ok(peaks) => peaks,
        Err(_) => panic!("the file Wavelyne just wrote is readable"),
    };
    let (mut project, audio_track, midi_track) = a_project();
    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "Phrase".to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: peaks.channels,
        sample_rate: peaks.sample_rate,
        frames: peaks.frames,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    let gesture = ops::import_audio(source, audio_track, 0, PPQ * 4, "Phrase");
    let clip = clip_in(&gesture);
    match project.commit(gesture, 0) {
        Ok(_) => {}
        Err(error) => panic!("the take lands: {error}"),
    }

    // ── The command's own steps, in its own order ────────────────────────────
    let plan = match wavelyne_app::clipconvert::reading(&project, clip) {
        Ok(plan) => plan,
        Err(refusal) => panic!("the clip is readable: {}", refusal.message()),
    };
    assert_eq!(plan.path, path.to_string_lossy());
    assert!(plan.frames > 0, "the clip covers no frames");

    let mut decoder = match wavelyne_explorer::stream::Source::open(&plan.path) {
        Ok(decoder) => decoder,
        Err(_) => panic!("the decoder opens the file"),
    };
    let channels = usize::from(decoder.channels().max(1));
    let mut samples = vec![0.0_f32; plan.frames as usize * channels];
    let got = match decoder.read_at(plan.source_start_frame, &mut samples) {
        Ok(got) => got,
        Err(_) => panic!("the decoder reads"),
    };
    assert!(got > 0, "nothing was decoded");
    samples.truncate(got * channels);

    let (heard, unpitched) = wavelyne_app::clipconvert::hear(
        &samples,
        decoder.channels(),
        f64::from(RATE),
        wavelyne_app::clipconvert::HearAt {
            bpm: 120.0,
            numerator: 4,
            denominator: 4,
        },
    );
    assert!(
        !heard.is_empty(),
        "a rendered phrase transcribed to nothing — {unpitched} onsets went unpitched"
    );

    let before = project.log().len();
    let gesture = match wavelyne_project::convert::audio_to_midi(
        &project,
        clip,
        &heard,
        Beside::Track(midi_track),
    ) {
        Ok(gesture) => gesture,
        Err(refusal) => panic!("it converts: {}", refusal.message()),
    };
    match project.commit(gesture, 0) {
        Ok(_) => {}
        Err(error) => panic!("the pattern lands: {error}"),
    }

    // ⛔ **One undo press for the whole thing** — TASK-099A.
    assert_eq!(project.log().len(), before + 1);

    let landed = project.clips_on(midi_track);
    assert_eq!(landed.len(), 1, "the pattern is not on the MIDI track");
    // ⛔ **And the audio clip is untouched.** The conversion replaces nothing.
    assert_eq!(project.clips_on(audio_track).len(), 1);

    let _ = std::fs::remove_file(&path);
}

// ── ⛔⛔ A lead-in before beat one: the notes land where they sound ──────────

/// ⛔ **The written line** — one note a beat for four bars, high on the keys,
/// never the same pitch twice in a row.
const LINE: [u8; 16] = [
    76, 79, 81, 79, 77, 76, 74, 76, 77, 79, 81, 84, 83, 79, 76, 72,
];

/// The line's tempo and the project's, 120: a beat is half a second.
const BEAT_SECONDS: f64 = 0.5;

/// Where the clip sits: bar two.
const CLIP_AT: u64 = 4 * PPQ;

/// A file is rarely cut to its bar line: a quarter of a second after the last
/// beat, so the extractor reads its tempo from the hits ([`freally_extract`]'s
/// `fit_free`), the reading that finds beat one anywhere in the file.
const TAIL: f64 = 0.25;

/// ⛔ **One division of the extractor's grid** (`grid::DIVISIONS_PER_BAR`, 96 to
/// a bar of 4/4) — the unit it places every note to: 40 ticks at 960 PPQ, 21 ms
/// at 120.
fn division() -> u64 {
    PPQ * 4 / u64::from(freally_extract::grid::DIVISIONS_PER_BAR)
}

/// A struck note added into `out`: three partials, a 5 ms attack and a 20 ms
/// release, from `at` seconds for `seconds`.
fn tone(out: &mut [f32], at: f64, seconds: f64, pitch: u8) {
    let rate = f64::from(RATE);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (start, end) = (
        (at * rate).round() as usize,
        (((at + seconds) * rate).round() as usize).min(out.len()),
    );
    let attack = RATE as usize / 200;
    let release = RATE as usize / 50;
    let hz = 440.0 * 2_f64.powf((f64::from(pitch) - 69.0) / 12.0);
    for (i, sample) in out[start..end].iter_mut().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let t = i as f64 / rate;
        let left = end - start - i;
        #[allow(clippy::cast_precision_loss)]
        let envelope =
            (i.min(attack) as f64 / attack as f64).min(left.min(release) as f64 / release as f64);
        let value: f64 = [0.3, 0.1, 0.05]
            .iter()
            .enumerate()
            .map(|(n, amp)| {
                #[allow(clippy::cast_precision_loss)]
                let partial = (n + 1) as f64;
                amp * (std::f64::consts::TAU * hz * partial * t).sin()
            })
            .sum();
        #[allow(clippy::cast_possible_truncation)]
        let value = (value * envelope) as f32;
        *sample += value;
    }
}

/// The first frame of `at` seconds.
fn frame(at: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frame = (at * f64::from(RATE)).round() as usize;
    frame
}

/// A kick at `at` seconds: a sine falling from 120 Hz to 50, a tenth of a second.
fn kick(out: &mut [f32], at: f64) {
    let start = frame(at);
    let length = RATE as usize / 10;
    let mut phase = 0.0_f32;
    for i in 0..length.min(out.len().saturating_sub(start)) {
        #[allow(clippy::cast_precision_loss)]
        let fall = (1.0 - i as f32 / RATE as f32 * 10.0).max(0.0);
        phase += std::f32::consts::TAU * (50.0 + 70.0 * fall) / RATE as f32;
        out[start + i] += phase.sin() * 0.8 * fall;
    }
}

/// White noise at `at` seconds, decaying over `seconds` — a hat, or a snare's
/// crack.
fn noise(out: &mut [f32], at: f64, seconds: f64, amp: f32, seed: &mut u32) {
    let start = frame(at);
    let length = frame(seconds);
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

/// ⛔ **The line over a groove, after `lead_in` seconds of silence and before
/// [`TAIL`] more** — mono, at 120.
///
/// ⚠ **A groove, because a line alone gives the extractor too few hits to
/// measure a grid at all**: with none it takes the project's tempo and puts
/// beat one at the top of the file, and a lead-in can then move nothing. A kick
/// on one and three, a crack on two and four, a hat on every sixteenth — the
/// crack and the hats high-passed at 3 kHz, above the line, as the intake's own
/// fixture builds them.
///
/// ⚠ **And bar four drops its last three hats.** The extractor folds bars whose
/// HITS repeat into one bar (`grid::collapse`), whatever their pitches; a fill
/// keeps the four bars four.
fn groove(lead_in: f64) -> Vec<f32> {
    let mut out = vec![0.0_f32; frame(lead_in + 16.0 * BEAT_SECONDS + TAIL)];
    let beat = |n: f64| lead_in + n * BEAT_SECONDS;
    for (n, pitch) in LINE.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        tone(&mut out, beat(n as f64), 0.9 * BEAT_SECONDS, *pitch);
    }
    let mut crack = vec![0.0_f32; out.len()];
    let mut seed = 0x2545_f491_u32;
    for bar in 0..4_u32 {
        let one = f64::from(bar) * 4.0;
        kick(&mut out, beat(one));
        kick(&mut out, beat(one + 2.0));
        noise(&mut crack, beat(one + 1.0), 0.08, 0.9, &mut seed);
        noise(&mut crack, beat(one + 3.0), 0.08, 0.9, &mut seed);
        let sixteenths = if bar == 3 { 13 } else { 16 };
        for sixteenth in 0..sixteenths {
            let at = beat(one + f64::from(sixteenth) * 0.25);
            noise(&mut crack, at, 0.02, 0.45, &mut seed);
        }
    }
    let crack = freally_extract::bands::band(&crack, RATE, Some(3_000.0), None);
    for (sample, high) in out.iter_mut().zip(crack) {
        *sample += high;
    }
    out
}

/// ⛔⛔ **`samples`, dropped as a clip at [`CLIP_AT`] and converted the way
/// `clip_to_midi` converts one** — the file read where the project says it is,
/// heard against the project's tempo there, planned as one gesture onto a new
/// track. Where each note landed: `(tick on the timeline, pitch)`.
fn converted(tag: &str, samples: &[f32]) -> Vec<(u64, u8)> {
    let dir = std::env::temp_dir().join(format!("wavelyne-leadin-{tag}-{}", std::process::id()));
    if let Err(error) = std::fs::create_dir_all(&dir) {
        panic!("a temp folder is makeable: {error}");
    }
    let path = dir.join("Line.wav");
    let mut writer = match wavelyne_audio::wav::TakeWriter::create(&path, 1, RATE) {
        Ok(writer) => writer,
        Err(error) => panic!("a take is writable: {error}"),
    };
    if let Err(error) = writer.write(samples) {
        panic!("the samples are writable: {error}");
    }
    if let Err(error) = writer.finish() {
        panic!("the header is patchable: {error}");
    }
    let peaks = match wavelyne_explorer::peaks::scan(&path) {
        Ok(peaks) => peaks,
        Err(_) => panic!("the file Wavelyne just wrote is readable"),
    };

    let (mut project, audio_track, _) = a_project();
    let tracks_before = project.track_count();
    // ⚠ The clip covers the whole file: its length at 120, rounded up.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let length = (peaks.frames as f64 / f64::from(RATE) / BEAT_SECONDS * PPQ as f64).ceil() as u64;
    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "Line".to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: peaks.channels,
        sample_rate: peaks.sample_rate,
        frames: peaks.frames,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    let gesture = ops::import_audio(source, audio_track, CLIP_AT, length, "Line");
    let clip = clip_in(&gesture);
    if let Err(error) = project.commit(gesture, 0) {
        panic!("the take lands: {error}");
    }

    // ── `clip_to_midi_inner`'s own steps ────────────────────────────────────
    let plan = match wavelyne_app::clipconvert::reading(&project, clip) {
        Ok(plan) => plan,
        Err(refusal) => panic!("the clip is readable: {}", refusal.message()),
    };
    let mut decoder = match wavelyne_explorer::stream::Source::open(&plan.path) {
        Ok(decoder) => decoder,
        Err(_) => panic!("the decoder opens the file"),
    };
    let channels = usize::from(decoder.channels().max(1));
    let mut read: Vec<f32> = Vec::new();
    let mut scratch = vec![0.0_f32; 4_096 * channels];
    let mut at = plan.source_start_frame;
    let end = at + plan.frames;
    while at < end {
        #[allow(clippy::cast_possible_truncation)]
        let want = 4_096.min((end - at) as usize);
        let got = match decoder.read_at(at, &mut scratch[..want * channels]) {
            Ok(got) => got,
            Err(_) => panic!("the decoder reads"),
        };
        if got == 0 {
            break;
        }
        read.extend_from_slice(&scratch[..got * channels]);
        at += got as u64;
    }
    let (heard, _) = wavelyne_app::clipconvert::hear(
        &read,
        decoder.channels(),
        f64::from(decoder.sample_rate()),
        plan.at,
    );
    let gesture =
        match wavelyne_project::convert::audio_to_midi(&project, clip, &heard, Beside::NewTrack) {
            Ok(gesture) => gesture,
            Err(refusal) => panic!("it converts: {}", refusal.message()),
        };
    if let Err(error) = project.commit(gesture, 0) {
        panic!("the pattern lands: {error}");
    }
    let _ = std::fs::remove_dir_all(&dir);

    // The new track's one clip, its notes on the timeline.
    assert_eq!(
        project.track_count(),
        tracks_before + 1,
        "no track was made"
    );
    let Some(made) = project.tracks().last().map(|track| track.id) else {
        panic!("the project has no tracks");
    };
    let clips = project.clips_on(made);
    assert_eq!(clips.len(), 1, "the conversion is not one clip");
    let wavelyne_project::ClipContent::Midi { source_id, .. } = clips[0].content else {
        panic!("the conversion is not a pattern");
    };
    let Some(pattern) = project.midi_source(source_id) else {
        panic!("the clip names no pattern");
    };
    pattern
        .notes_in_time_order()
        .into_iter()
        .map(|note| (clips[0].start_tick + note.start_tick, note.pitch))
        .collect()
}

/// ⛔ **How far from where it sounds each written note landed**, signed, in
/// ticks — the nearest landed note of its pitch within half a beat, or `None`.
fn landings(landed: &[(u64, u8)], lead_in: f64) -> Vec<Option<i64>> {
    LINE.iter()
        .enumerate()
        .map(|(beat, pitch)| {
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_possible_wrap
            )]
            let sounds = (CLIP_AT as f64 + (lead_in / BEAT_SECONDS + beat as f64) * PPQ as f64)
                .round() as i64;
            landed
                .iter()
                .filter(|(_, landed)| landed == pitch)
                .map(|(tick, _)| {
                    #[allow(clippy::cast_possible_wrap)]
                    let off = *tick as i64 - sounds;
                    off
                })
                .filter(|off| off.unsigned_abs() < PPQ / 2)
                .min_by_key(|off| off.unsigned_abs())
        })
        .collect()
}

/// ⛔⛔ **A CLIP WITH A LEAD-IN CONVERTS TO NOTES WHERE IT SOUNDS THEM.**
///
/// ▶ Suspected while TASK-362 was built, and true: the extractor counts its
/// ticks from beat one — where the grid it fits puts beat one, `offset_seconds`
/// from the top of the file — and `clipconvert::hear_mono` turned them into
/// seconds from the top. 0.2 s of silence before the groove put beat one 0.2 s
/// in, and every converted note landed 384 ticks early.
///
/// ⚠ **Within the extractor's own reach, not to the tick of the sound.** Its
/// pitch tracker starts a note about two divisions before it is struck — save
/// a note heard before beat one, which it puts ON beat one, exactly where it
/// sounds. So the same groove with no lead-in gives that lead (its notes'
/// middle figure), and ⛔ every note lands between where it sounds and that
/// lead before it, give or take one [`division`] of rounding; at least three in
/// four are heard, so the check is never of nothing.
///
/// ⚠ 0.2 s and 0.3 s fall on no beat; the free reading keeps beat one within
/// half a beat of the top of the file, so it reads the first after its silence
/// and the second a beat before the file starts. Half a second is a whole beat,
/// read as a silent beat one.
#[test]
fn a_clip_with_a_lead_in_converts_to_notes_where_it_sounds_them() {
    let heard = |landed: &[Option<i64>]| -> Vec<(usize, i64)> {
        landed
            .iter()
            .enumerate()
            .filter_map(|(beat, off)| off.map(|off| (beat, off)))
            .collect()
    };
    let control = landings(&converted("top", &groove(0.0)), 0.0);
    let mut offs: Vec<i64> = heard(&control).iter().map(|(_, off)| *off).collect();
    assert!(
        offs.len() * 4 >= LINE.len() * 3,
        "⛔ the groove with no lead-in was not heard: {control:?}"
    );
    offs.sort_unstable();
    let lead = offs[offs.len() / 2];
    #[allow(clippy::cast_possible_wrap)]
    let reach = (lead.min(0) - division() as i64)..=(lead.max(0) + division() as i64);

    for (tag, lead_in) in [("after", 0.2), ("before", 0.3), ("beat", 0.5)] {
        let moved = landings(&converted(tag, &groove(lead_in)), lead_in);
        let with = heard(&moved);
        assert!(
            with.len() * 4 >= LINE.len() * 3,
            "⛔ with {lead_in} s before beat one, only {} of {} notes were heard: {moved:?}",
            with.len(),
            LINE.len(),
        );
        let off: Vec<&(usize, i64)> = with
            .iter()
            .filter(|(_, off)| !reach.contains(off))
            .collect();
        assert!(
            off.is_empty(),
            "⛔ with {lead_in} s before beat one, {} of {} notes did not land where they \
             sound — (beat, ticks off), outside the extractor's own {reach:?}: {off:?}",
            off.len(),
            with.len(),
        );
    }
}

/// ⛔⛔ **NOTES BECOME AUDIO ON THE DISK, THROUGH THE TRACK'S OWN VOICE.**
#[test]
fn a_pattern_becomes_a_take_beside_it() {
    let (mut project, audio_track, midi_track) = a_project();

    let mut source = MidiSource::empty("Riff", PPQ * 2);
    for (index, pitch) in [60_u8, 67].iter().enumerate() {
        let id = NoteId::new();
        source.notes.insert(
            id,
            wavelyne_project::source::Note {
                id,
                start_tick: index as u64 * PPQ,
                length_ticks: PPQ / 2,
                pitch: *pitch,
                velocity: 100,
                release_velocity: 64,
                // ⚠ B5-2/B5-3: a fixture note plays every time, at the
                // velocity it was written at — see `ops::note`.
                chance: 100,
                velocity_deviation: 0,
                pan: 0,
                fine: 0,
                channel: 0,
                expression: Default::default(),
                group: 0,
                author: project.author(),
            },
        );
    }
    let source_id = source.id;
    match project.commit(ops::add_midi_source(source), 0) {
        Ok(_) => {}
        Err(error) => panic!("a source is addable: {error}"),
    }
    let gesture = ops::place_pattern(midi_track, source_id, 0, PPQ * 2, "Riff");
    let clip = clip_in(&gesture);
    match project.commit(gesture, 0) {
        Ok(_) => {}
        Err(error) => panic!("the pattern lands: {error}"),
    }

    let made = match wavelyne_app::clipconvert::render(&project, clip, midi_track, f64::from(RATE))
    {
        Ok(made) => made,
        Err(refusal) => panic!("it renders: {}", refusal.message()),
    };
    // ⚠ **The track has no instrument**, so the fallback was used AND said so.
    assert!(
        matches!(made.voice, wavelyne_app::clipconvert::Voice::Default(_)),
        "an empty slot must fall back and say it did"
    );
    let peak = made
        .samples
        .iter()
        .fold(0.0_f32, |top, sample| top.max(sample.abs()));
    assert!(peak > 0.0, "the render was silent");

    let dir = std::env::temp_dir().join(format!("wavelyne-render-{}", std::process::id()));
    match std::fs::create_dir_all(&dir) {
        Ok(()) => {}
        Err(error) => panic!("a temp folder is makeable: {error}"),
    }
    let path = write(&dir, &made.samples);
    let peaks = match wavelyne_explorer::peaks::scan(&path) {
        Ok(peaks) => peaks,
        Err(_) => panic!("the file Wavelyne just wrote is readable"),
    };

    let rendered = AudioSource {
        id: AudioSourceId::new(),
        name: "Riff".to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: peaks.channels,
        sample_rate: peaks.sample_rate,
        frames: peaks.frames,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    let gesture = match wavelyne_project::convert::midi_to_audio(
        &project,
        clip,
        rendered,
        Beside::Track(audio_track),
    ) {
        Ok(gesture) => gesture,
        Err(refusal) => panic!("it converts: {}", refusal.message()),
    };
    match project.commit(gesture, 0) {
        Ok(_) => {}
        Err(error) => panic!("the take lands: {error}"),
    }

    let landed = project.clips_on(audio_track);
    assert_eq!(landed.len(), 1);
    // ⛔ **The clip keeps its OWN length**, not the render's — the render is
    // longer by its release tail, and a clip covering the tail leaves a gap of
    // silence a producer has to trim off every time.
    assert_eq!(landed[0].length_ticks, PPQ * 2);
    assert!(
        peaks.frames > u64::from(RATE) * 2 / 2,
        "the rendered file is shorter than the music it holds"
    );

    let _ = std::fs::remove_file(&path);
}
