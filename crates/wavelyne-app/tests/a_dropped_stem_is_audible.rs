//! ⛔⛔ **A FILE DRAGGED IN FROM OUTSIDE MAKES A SOUND.**
//!
//! ▶ Owner report, 2026-09-05: *"when i dragged audio stems onto 'Freally Wavelyne'
//! from 'Freally MIDI Master' it did not play the audio clips at all."*
//!
//! ## ⚠ Why the existing playback gates could not have caught this
//!
//! `an_arrangement_plays.rs` proves the chain from an `AudioSource` to the
//! output buffer, and it builds that source **by hand** — a literal with a path,
//! a rate and a frame count typed into the fixture. So it proves the second half
//! of the journey and says nothing about the first: whether the source a *drop*
//! constructs describes the file it names.
//!
//! ⛔ **That is the seam this project keeps shipping defects into.** A fixture
//! that hand-builds the thing under test cannot fail when the real producer of
//! that thing is wrong, and the report above is exactly the shape: the clips
//! appeared, so the plan and the commit worked, and nothing came out.
//!
//! So this walks the whole drop:
//!
//! ```text
//!   a .wav written the way `Freally MIDI Master` writes a stem
//!     → wavelyne_explorer::peaks::scan  (what the seam validates a drop with)
//!       → drop::Landing::Audio       (what the seam hands the planner)
//!         → drop::plan               (the track, the clip and the source)
//!           → wavelyne_app::playback    (the worker reads the file off disk)
//!             → wavelyne_audio          (the ring, the plan, the samples)
//! ```
//!
//! ⚠ **It asserts on the samples.**
//!
//! ## ⛔ The fixture is the OTHER product's file format, deliberately
//!
//! `Freally MIDI Master` writes a stem as **44.1 kHz stereo PCM-16 with an
//! `acid` chunk between `fmt ` and `data`** — `library/src/encoder.rs`, and the
//! `acid` chunk is not decoration: it is the fix for the owner's 2026-08-06
//! defect where a dragged loop landed at the host's tempo instead of its own.
//! Three things there are not what Wavelyne's own takes are, and every one of them
//! is a place a reader can be wrong:
//!
//! 1. **44.1 kHz into a 48 kHz session** — the resampler, which `Source::open_at`
//!    exists for and which a same-rate fixture never exercises.
//! 2. **PCM-16, not float32** — a different decode path from every take Wavelyne
//!    records itself.
//! 3. ⛔ **A chunk before `data` that Wavelyne does not know.** `read_header`'s own
//!    comment records that its chunk walk *"was skipping two bytes"* and that any
//!    legal `.wav` carrying an extra chunk was rejected as truncated — *"no
//!    waveform drawn, and `stream::Source` refusing the same file so the clip
//!    played silence"*. That is this report's symptom, word for word, and the
//!    fix shipped with no fixture carrying an unknown chunk. This is that fixture.

use std::io::Write;
use wavelyne_app::drop::{plan, DropKind, Landing, Onto};
use wavelyne_app::playback::Playback;
use wavelyne_audio::mixer::{ChannelKind, Mixer, NoVoices};
use wavelyne_audio::player::PlayerBank;
use wavelyne_project::project::Project;
use wavelyne_project::track::TrackKind;
use wavelyne_project::{AudioSource, AuthorId};

// ⚠ Workspace dependencies this test does not use.
//
// ⚠ `wavelyne_explorer` joined them when `landing_for` moved into `wavelyne-app`:
// this file used to call `peaks::scan` itself, which is exactly the copy the
// move removed.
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

/// The session's rate. ⚠ **Deliberately not the file's** — see the header.
const SESSION_RATE: u32 = 48_000;

/// What `Freally MIDI Master` writes a stem at.
const STEM_RATE: u32 = 44_100;

/// ⛔ **A stem exactly as the other product writes one.**
///
/// 44.1 kHz stereo PCM-16, with a 24-byte `acid` chunk sitting between `fmt `
/// and `data` — the layout of `library/src/encoder.rs`'s `wav()`, including its
/// rule that the chunk's bytes are counted in the `RIFF` size and that the
/// `fmt ` chunk still declares its own size as 16.
fn stem(path: &std::path::Path, frames: u32, value: f32) -> std::io::Result<()> {
    const CHANNELS: u16 = 2;
    const BITS: u16 = 16;
    let data = frames * u32::from(CHANNELS) * 2;
    // ⚠ Eight bytes of header plus a 24-byte body, which is what the upstream
    // writes and is already word-aligned.
    let acid: u32 = 8 + 24;

    let mut file = std::fs::File::create(path)?;
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + acid + data).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16_u32.to_le_bytes())?;
    file.write_all(&1_u16.to_le_bytes())?; // integer PCM
    file.write_all(&CHANNELS.to_le_bytes())?;
    file.write_all(&STEM_RATE.to_le_bytes())?;
    let block = u32::from(CHANNELS) * u32::from(BITS) / 8;
    file.write_all(&(STEM_RATE * block).to_le_bytes())?;
    file.write_all(&(block as u16).to_le_bytes())?;
    file.write_all(&BITS.to_le_bytes())?;
    // ⛔ **The chunk the host warps to, and the one Wavelyne has never been given
    // in a fixture.**
    file.write_all(b"acid")?;
    file.write_all(&24_u32.to_le_bytes())?;
    file.write_all(&[0_u8; 24])?;
    file.write_all(b"data")?;
    file.write_all(&data.to_le_bytes())?;

    #[allow(clippy::cast_possible_truncation)]
    let sample = (value * 32_767.0) as i16;
    for _ in 0..frames {
        for _ in 0..CHANNELS {
            file.write_all(&sample.to_le_bytes())?;
        }
    }
    Ok(())
}

/// ⛔⛔ **THE SHIPPED SEAM'S OWN FUNCTION, CALLED — NOT REPRODUCED.**
///
/// ⚠ **This used to be a copy of `src-tauri/src/main.rs`'s `landing_for`,
/// because that function lived in a BINARY and an integration test cannot link
/// one.** A fixture that reproduces the code under test passes whatever the
/// shipped path does, which is the exact shape of defect this repository keeps
/// finding — so `landing_for` was moved into `wavelyne-app` beside `plan`, and the
/// binary now forwards to it. ▶ There is one implementation and this drives it.
fn landing_for(path: &std::path::Path) -> Landing {
    match wavelyne_app::drop::landing_for(path) {
        Ok(landing) => landing,
        Err(error) => panic!(
            "⛔ the drop seam refused a stem the other product wrote: {error}\n   \
             This is the owner's report. A file the seam refuses never becomes a \
             clip at all — and one it MIS-reads becomes a clip that plays nothing."
        ),
    }
}

/// What the seam decided the source is, so a header misread is caught where it
/// happens rather than three stages later as silence.
fn source_of(landing: &Landing) -> &AudioSource {
    match landing {
        Landing::Audio { source, .. } => source,
        Landing::Midi { .. } => panic!("⛔ a `.wav` was read as MIDI"),
    }
}

/// Everything the seam does after the plan, in the order it does it.
///
/// ⚠ The shape of `an_arrangement_plays.rs`'s `render_from`, over whichever
/// track the drop decided to make.
fn render(project: &Project, track: wavelyne_project::TrackId, frames: usize) -> Vec<f32> {
    let mut worker = Playback::new(SESSION_RATE);
    worker.reproject(project);
    let bank = PlayerBank::new(worker.slots_needed().max(1));

    let mut mixer = Mixer::new();
    let channel = mixer.add(ChannelKind::Track, "Dropped");
    if let Some(strip) = mixer.get_mut(channel) {
        strip.player = worker.slot_of(track);
    }
    assert!(
        worker.slot_of(track).is_some(),
        "⛔ the track the drop created got no playback stream, so it can only ever \
         render silence — see `Playback::reproject`"
    );

    worker.seek(&bank, 0);
    for _ in 0..8 {
        let wanted = worker.plan(project, &bank, 0);
        worker.render(&wanted, &bank);
    }

    let Ok(mut plan) = mixer.to_graph(frames, &mut NoVoices) else {
        panic!("the render plan does not build");
    };
    plan.set_players(std::sync::Arc::new(bank));
    plan.set_rolling(true);

    let input = vec![0.0_f32; frames];
    let mut output = vec![0.0_f32; frames * 2];
    plan.process(
        &input,
        1,
        &mut output,
        2,
        frames,
        &wavelyne_audio::meter::Meters::new(4),
        &wavelyne_audio::taps::Taps::none(),
    );
    output
}

/// The loudest sample in a buffer.
fn peak(buffer: &[f32]) -> f32 {
    buffer.iter().fold(0.0_f32, |top, s| top.max(s.abs()))
}

#[test]
fn a_stem_dropped_on_empty_ground_makes_a_track_that_sounds() {
    // ⛔⛔ **THE OWNER'S GESTURE.** A stem dragged out of the other product onto
    // empty ground below the last track: the drop makes an audio track named
    // after the file and puts the clip on it.
    let path = std::env::temp_dir().join("wavelyne-dropped-stem-empty-ground.wav");
    let _ = std::fs::remove_file(&path);
    stem(&path, STEM_RATE, 0.5).expect("writes the fixture");

    let mut project = Project::new(AuthorId::nil(), "Dropped", 0);
    let landing = landing_for(&path);
    assert_eq!(
        landing.kind(),
        DropKind::Audio,
        "⛔ a `.wav` was not recognised as audio, so the drop is refused"
    );

    // ⛔ **The header, read by the shipped seam.** A misread rate makes every
    // clip from this file play at the wrong speed; a misread channel count
    // halves or doubles its length. Both look like "it did not play" from the
    // timeline, and both are caught here rather than three stages later.
    let source = source_of(&landing);
    assert_eq!(
        source.sample_rate, STEM_RATE,
        "⛔ the seam misread the rate of a stem carrying an `acid` chunk"
    );
    assert_eq!(source.channels, 2, "⛔ the seam misread the channel count");
    assert!(source.frames > 0, "⛔ the stem reads as empty");
    // ⛔⛔ **AND THE PATH IT COMMITTED IS NOT THE TEMPORARY ONE.** This is the
    // whole fix: the project must not name a file the system may delete.
    let committed = source.path.clone().expect("the source has no path");
    assert_ne!(
        std::path::Path::new(&committed),
        path,
        "⛔⛔ the project stored the `%TEMP%` path the drag carried. The clip          outlives the file, and the producer gets clips that play nothing — the          owner's report, 2026-09-05."
    );
    assert!(
        std::path::Path::new(&committed).exists(),
        "⛔ the seam committed a path with no file behind it"
    );

    let gesture = match plan(&project, &[landing], Onto::NewTrack, 0) {
        Ok(gesture) => gesture,
        Err(refusal) => panic!(
            "⛔ the drop was refused: {}\n   The owner's stems landed, so a refusal \
             here means this fixture is wrong rather than the product.",
            refusal.message()
        ),
    };
    match project.commit(gesture, 1) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("⛔ the drop committed nothing — no track, no clip, no source"),
        Err(error) => panic!("⛔ the project refused the drop: {error}"),
    }

    // ⚠ The track the drop made, found the way anything else would find it.
    let track = project
        .tracks()
        .iter()
        .find(|track| track.kind == TrackKind::Audio)
        .map(|track| track.id)
        .expect("⛔ the drop made no audio track");

    assert_eq!(
        project.clips_between(track, 0, u64::MAX).len(),
        1,
        "⛔ the drop did not put exactly one clip on the track it made"
    );

    // ⛔⛔ **THE CLAIM.** Half a second at 48 kHz, well inside a clip that is a
    // whole second of file.
    let out = render(&project, track, 24_000);
    assert!(
        peak(&out) > 0.1,
        "⛔⛔ THE OWNER'S REPORT: a stem dragged in from `Freally MIDI Master` \
         lands as a clip and plays NOTHING. Peak was {:.6} over 24,000 frames of a \
         clip holding a 0.5 tone.\n   \
         ⚠ The clip, the track and the source all exist — this is the read, not \
         the plan.",
        peak(&out)
    );

    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_stem_dropped_on_an_existing_audio_track_sounds_the_same_way() {
    // ⚠ **The other half of the gesture**, and it takes a different arm of
    // `plan`: `Onto::Track` does not create anything, so a defect that lives in
    // track creation passes here and one that lives in the source does not.
    let path = std::env::temp_dir().join("wavelyne-dropped-stem-on-track.wav");
    let _ = std::fs::remove_file(&path);
    stem(&path, STEM_RATE, 0.5).expect("writes the fixture");

    let mut project = Project::new(AuthorId::nil(), "Dropped", 0);
    let track = wavelyne_project::track::Track::new(TrackKind::Audio, "Stems");
    let id = track.id;
    match project.commit(wavelyne_project::ops::add_track(track), 1) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the track was not added"),
        Err(error) => panic!("the project refused the track: {error}"),
    }

    let gesture = plan(&project, &[landing_for(&path)], Onto::Track(id), 0)
        .unwrap_or_else(|refusal| panic!("⛔ the drop was refused: {}", refusal.message()));
    match project.commit(gesture, 2) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("⛔ the drop committed nothing"),
        Err(error) => panic!("⛔ the project refused the drop: {error}"),
    }

    let out = render(&project, id, 24_000);
    assert!(
        peak(&out) > 0.1,
        "⛔⛔ a stem dropped onto an existing audio track plays nothing. Peak {:.6}.",
        peak(&out)
    );

    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_clip_a_drop_makes_covers_the_whole_file_rather_than_a_sliver() {
    // ⛔ **A length worked out from the wrong rate is the quiet version of this
    // defect.** A one-second 44.1 kHz file measured as if it were 48 kHz is 8.8 %
    // short; measured in frames instead of seconds it is a clip a fraction of a
    // tick long, which draws as a hairline and plays as a click. Both would look
    // like "it did not play" to somebody watching the timeline.
    let path = std::env::temp_dir().join("wavelyne-dropped-stem-length.wav");
    let _ = std::fs::remove_file(&path);
    stem(&path, STEM_RATE * 2, 0.5).expect("writes the fixture");

    let mut project = Project::new(AuthorId::nil(), "Dropped", 0);
    let gesture = plan(&project, &[landing_for(&path)], Onto::NewTrack, 0)
        .unwrap_or_else(|refusal| panic!("the drop was refused: {}", refusal.message()));
    match project.commit(gesture, 1) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the drop committed nothing"),
        Err(error) => panic!("the project refused the drop: {error}"),
    }

    let track = project
        .tracks()
        .iter()
        .find(|track| track.kind == TrackKind::Audio)
        .map(|track| track.id)
        .expect("the drop made no audio track");
    let clips = project.clips_between(track, 0, u64::MAX);
    let clip = clips.first().expect("the drop made no clip");

    // ⚠ Two seconds at 120 BPM is four beats — 3,840 ticks at 960 PPQ. A few
    // ticks either way is the tempo map's rounding; an order of magnitude is the
    // defect.
    assert!(
        clip.length_ticks > 3_800 && clip.length_ticks < 3_900,
        "⛔ a two-second stem became a clip {} ticks long, not ~3,840",
        clip.length_ticks
    );

    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_stem_in_the_systems_temporary_folder_is_taken_in_rather_than_referenced() {
    // ⛔⛔ **THE OWNER'S DEFECT, AS A RULE.**
    //
    // ▶ `Freally MIDI Master` writes a dragged stem under the system temporary
    // directory. Wavelyne used to store that path in the project and read it back
    // on every play — so the clip outlived the file, and a clip whose file is
    // gone renders silence without stopping the transport. The producer sees
    // clips and hears nothing, which is the report word for word.
    //
    // ⚠ **The rule is asserted on a real path in the real temp directory**,
    // because the whole failure was about what a path IS rather than about what
    // it is called. A fixture asserting on the string `"/tmp/x.wav"` would pass
    // on Windows, where the temp directory is neither of those things.
    let inside = std::env::temp_dir().join("wavelyne-take-in-rule.wav");
    let _ = std::fs::remove_file(&inside);
    stem(&inside, 64, 0.5).expect("writes the fixture");
    assert!(
        wavelyne_app::drop::must_be_copied_in(&inside),
        "⛔ a file in `{}` is not recognised as one the system may delete — this \
         is the owner's report and it would ship again",
        std::env::temp_dir().display()
    );

    // ⚠ **And the narrowness of the rule, asserted too.** A producer's own
    // sample library must keep being referenced rather than copied per project —
    // see `must_be_copied_in` for why copying everything is the wrong answer.
    let mine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    assert!(
        !wavelyne_app::drop::must_be_copied_in(&mine),
        "⛔ a file in the producer's own folders is being copied — every drop \
         would duplicate their library"
    );

    let _ = std::fs::remove_file(&inside);
}

#[test]
fn a_clip_whose_file_has_gone_is_silent_and_does_not_stop_the_transport() {
    // ⛔ **The behaviour that turned the missing file into a MYSTERY**, pinned so
    // that it stays deliberate. Silence is the right answer — one moved sample
    // must never stop a session — but it is only defensible because the file is
    // now taken in at the drop, so this can no longer happen to a dragged stem.
    //
    // ⚠ **This is the "after" of the defect, not a wish.** It is what a producer
    // still gets if they delete their own sample, and the reason
    // `must_be_copied_in` exists is that they never chose to delete this one.
    let path = std::env::temp_dir().join("wavelyne-dropped-stem-vanishes.wav");
    let _ = std::fs::remove_file(&path);
    stem(&path, STEM_RATE, 0.5).expect("writes the fixture");

    let mut project = Project::new(AuthorId::nil(), "Dropped", 0);
    let gesture = plan(&project, &[landing_for(&path)], Onto::NewTrack, 0)
        .unwrap_or_else(|refusal| panic!("the drop was refused: {}", refusal.message()));
    match project.commit(gesture, 1) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the drop committed nothing"),
        Err(error) => panic!("the project refused the drop: {error}"),
    }
    let track = project
        .tracks()
        .iter()
        .find(|track| track.kind == TrackKind::Audio)
        .map(|track| track.id)
        .expect("the drop made no audio track");

    // ⚠ It sounds...
    assert!(peak(&render(&project, track, 24_000)) > 0.1);

    // ⛔⛔ **AND DELETING THE TEMPORARY ORIGINAL DOES NOT SILENCE IT.** This is
    // the fix, asserted from the outside: the seam took the file in, so the clip
    // no longer depends on a folder the system empties.
    std::fs::remove_file(&path).expect("removes the temporary original");
    assert!(
        peak(&render(&project, track, 24_000)) > 0.1,
        "⛔⛔ THE OWNER'S REPORT: deleting the temporary file the drag carried \
         silenced the clip. The stem was referenced rather than taken in."
    );

    // ⚠ **And the behaviour for a file the producer really did delete is
    // unchanged**, pinned so it stays deliberate: silence, no panic, no stall.
    // One moved sample must never stop a session — an answer that is only
    // defensible because the case above can no longer happen to a dragged stem.
    let clips = project.clips_between(track, 0, u64::MAX);
    let clip = clips.first().expect("the drop made no clip");
    let wavelyne_project::clip::ClipContent::Audio { source_id, .. } = clip.content else {
        panic!("the drop made something other than an audio clip");
    };
    let taken = project
        .audio_source(source_id)
        .and_then(|source| source.path.clone())
        .expect("the source has no path");
    std::fs::remove_file(&taken).expect("removes the taken-in copy");
    assert!(
        peak(&render(&project, track, 24_000)) < 0.001,
        "⛔ a clip whose file has genuinely gone is rendering something — the \
         read is not failing the way the transport assumes"
    );
}
