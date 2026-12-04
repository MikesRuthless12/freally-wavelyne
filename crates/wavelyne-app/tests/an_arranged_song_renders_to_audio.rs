//! ⛔⛔ **MIXSIR PROMPT 1 AND 2, AS AN EXECUTABLE CLAIM.**
//!
//! `docs/build-mixsir-prompts.md` § 11: *"Render an arranged song to audio. A
//! `Song`'s sections in order, per part and summed … **Verify: a two-section
//! song is longer than one section, no section renders silent, and the sum is
//! not any single part.**"* Then prompt 2: *"the summed file … **Verify: it is
//! not silence and not one part.**"*
//!
//! ⚠ **Every one of those is a thing a bounce gets wrong while looking right.**
//! A renderer that never told the plan it was rolling returns a buffer of the
//! correct length, full of zeroes — and a gate that checked `frames` would pass
//! it. That is the failure this file is shaped around: **length proves nothing,
//! so nothing here asserts only on length.**
//!
//! ## ⛔ And the one that would have shipped
//!
//! `wavelyne_audio::freeze::render_offline` has been in the tree since Phase 3
//! with **no caller at all** — the seventh instance in this project of a
//! mechanism that is correct and unreachable. These are the first tests that
//! drive it.

use wavelyne_app::bounce::{self, BounceError};
use wavelyne_app::mixer::Projection;
use wavelyne_app::playback::Playback;
use wavelyne_audio::mixer::Mixer;
use wavelyne_project::project::Project;
use wavelyne_project::source::{MidiSource, Note};
use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, NoteId};

// ⚠ An integration test binary links the whole crate's dependency list.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;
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

const RATE: u32 = 48_000;

/// One note in a pattern.
fn note(start_tick: u64, length_ticks: u64, pitch: u8) -> Note {
    Note {
        id: NoteId::new(),
        start_tick,
        length_ticks,
        pitch,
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
        author: AuthorId::nil(),
    }
}

/// Applies a gesture, or says which half of it refused.
///
/// ⚠ A `match` rather than `expect`: `expect_used` is a workspace warning and
/// `clippy.toml`'s test allowance covers a `#[test]` function, not a helper
/// beside one.
fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    at: i64,
) {
    match project.commit(gesture, at) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the gesture changed nothing"),
        Err(error) => panic!("the project refused the gesture: {error}"),
    }
}

/// Everything a bounce needs, wired the way the application wires it.
///
/// ⚠ No banks: `bounce::render` builds its own and cannot be handed the
/// session's — see the CRAPP4 note further down.
struct Rig {
    project: Project,
    mixer: Mixer,
    projection: Projection,
    playback: Playback,
}

impl Rig {
    /// A project with `tracks` MIDI tracks, each playing a pattern `bars` long.
    fn new(tracks: usize, bars: u64) -> Self {
        let mut project = Project::new(AuthorId::nil(), "MixSir", 0);
        let ppq = u64::from(project.ppq());
        let length = ppq * 4 * bars.max(1);

        for index in 0..tracks {
            let track = Track::new(TrackKind::Midi, format!("Part {}", index + 1));
            let id = track.id;
            commit(&mut project, ops::add_track(track), 1);

            // ⛔ **A pattern with actual notes in it.** A placement over an empty
            // source renders silence, and every assertion below would then be
            // measuring the same nothing.
            //
            // ⚠ **A different pitch per track**, which is what makes
            // `the_sum_is_not_any_single_part` able to tell them apart at all.
            let pitch = 48 + u8::try_from(index).unwrap_or(0) * 7;
            let mut source = MidiSource::empty(format!("Part {}", index + 1), length);
            for beat in 0..(bars.max(1) * 4) {
                // ⚠ Shorter than a beat, so consecutive notes retrigger rather
                // than merging — a bounce that dropped note-offs would otherwise
                // be indistinguishable from one that did not.
                let one = note(beat * ppq, ppq * 3 / 4, pitch);
                source.notes.insert(one.id, one);
            }
            let source_id = source.id;
            commit(&mut project, ops::add_midi_source(source), 2);
            commit(
                &mut project,
                ops::place_pattern(id, source_id, 0, length, "Verse"),
                3,
            );

            // ⛔⛔ **AND AN INSTRUMENT, OR THE NOTES REACH NOTHING.**
            //
            // ⚠ A MIDI track with notes and no instrument renders silence, and
            // that is correct behaviour — so a fixture without one measures the
            // same nothing whatever the bounce does. `a_pattern_plays` asserts on
            // the note *bank* and does not need one; this file asserts on audio
            // and does.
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
                Ok(gesture) => commit(&mut project, gesture, 4),
                Err(refusal) => panic!("the chain refused an instrument: {refusal:?}"),
            }
        }

        Self::wired(project)
    }

    /// ⛔ **Any project, wired the way the application wires it** — the mixer
    /// projected, the live worker's streams assigned and the channels told
    /// which slot draws them.
    fn wired(project: Project) -> Self {
        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);

        let mut playback = Playback::new(RATE);
        playback.reproject(&project);
        // ⛔ **The other half of the recipe** — without it every channel has no
        // stream and the whole song renders silence. See `Projection::wire_streams`,
        // which exists because this loop used to live only inside `main.rs`.
        projection.wire_streams(&project, &mut mixer, &playback);

        Self {
            project,
            mixer,
            projection,
            playback,
        }
    }

    /// The mix. ⚠ With no tail — see [`Self::mix_with_tail`].
    fn mix(&mut self) -> Result<Vec<f32>, BounceError> {
        self.mix_with_tail(0)
    }

    /// ⛔⛔ **The mix, kept processing for `tail` frames past the last clip.**
    ///
    /// ▶ `ExportSettings::tail_seconds` — *"how much reverb to let ring past
    /// the end"* — had no reader, so every export ended on the song's last
    /// frame and cut every reverb and delay tail off mid-ring.
    fn mix_with_tail(&mut self, tail: usize) -> Result<Vec<f32>, BounceError> {
        bounce::render(
            &self.project,
            &self.mixer,
            &self.projection,
            RATE,
            None,
            bounce::Reading::Audible,
            tail,
            wavelyne_app::exporting::silent(),
        )
    }

    /// Every part, and the mix.
    fn stems(&mut self) -> Result<Vec<bounce::Stem>, BounceError> {
        bounce::stems(
            &self.project,
            &self.mixer,
            &self.projection,
            RATE,
            wavelyne_app::exporting::silent(),
        )
    }
}

/// The loudest sample in a buffer.
fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0_f32, |worst, s| worst.max(s.abs()))
}

#[test]
fn an_empty_arrangement_says_so_rather_than_answering_silence() {
    // ⛔ A producer who pressed *Send to phone* on an empty project gets a
    // sentence, not a zero-length file that looks like a bug in the transfer.
    let mut rig = Rig::new(0, 0);
    match rig.mix() {
        Err(BounceError::Empty) => {}
        Err(other) => panic!("the wrong refusal: {other}"),
        Ok(samples) => panic!("an empty project rendered {} samples", samples.len()),
    }
}

#[test]
fn a_two_bar_song_is_longer_than_a_one_bar_song() {
    // ⛔ The spec's own first check: *"a two-section song is longer than one
    // section"*. ⚠ It is the weakest of the three and it is here because a
    // renderer that ignored the arrangement entirely would fail this one first.
    let mut one = Rig::new(1, 1);
    let mut two = Rig::new(1, 2);
    let short = one.mix().expect("the one-bar song did not render");
    let long = two.mix().expect("the two-bar song did not render");
    assert!(
        long.len() > short.len(),
        "two bars rendered {} samples and one bar rendered {} — the arrangement \
         is not reaching the renderer",
        long.len(),
        short.len()
    );
}

#[test]
fn the_mix_is_not_silence() {
    // ⛔⛔ **THE ONE THAT WOULD HAVE CAUGHT THE REAL BUG.** A plan that was never
    // told the transport is rolling renders every player as silence, and returns
    // a buffer of exactly the right length to pass a length check.
    let mut rig = Rig::new(2, 2);
    let mix = rig.mix().expect("the mix did not render");
    assert!(!mix.is_empty(), "the mix rendered nothing at all");
    assert!(
        peak(&mix) > 1e-4,
        "⛔ the mix is silence — peak {:.2e}. A bounce that returns the right \
         number of zeroes passes every check that only measures length.",
        peak(&mix)
    );
}

#[test]
fn every_part_renders_and_none_of_them_is_silent() {
    // ⛔ The spec: *"no section renders silent"*. ⚠ Per stem, not in aggregate —
    // one loud track would carry a mix whose other three are silent, and the
    // producer only finds out when they solo one on the phone.
    let mut rig = Rig::new(3, 2);
    let stems = rig.stems().expect("the stems did not render");

    // The mix, plus one per track.
    assert_eq!(stems.len(), 4, "expected a mix and three parts");

    let silent: Vec<&str> = stems
        .iter()
        .filter(|stem| stem.peak() <= 1e-4)
        .map(|stem| stem.name.as_str())
        .collect();
    assert!(silent.is_empty(), "⛔ these rendered silence: {silent:?}");

    for stem in &stems {
        assert!(stem.frames() > 0, "{} has no frames", stem.name);
        assert_eq!(stem.sample_rate, RATE);
    }
}

#[test]
fn the_sum_is_not_any_single_part() {
    // ⛔⛔ **THE CHECK THAT PROVES THE SOLO ACTUALLY SOLOED.**
    //
    // ▶ The spec: *"the sum is not any single part"*. ⚠ If soloing did nothing,
    // every stem would be the mix — four identical files, all the right length,
    // all non-silent, and every other test in this file green. This is the only
    // one that would notice.
    let mut rig = Rig::new(3, 2);
    let stems = rig.stems().expect("the stems did not render");

    let mix = stems
        .iter()
        .find(|stem| stem.track.is_none())
        .expect("there is no mix");

    for part in stems.iter().filter(|stem| stem.track.is_some()) {
        assert_ne!(
            mix.samples, part.samples,
            "⛔ the mix is identical to {} — soloing did nothing, so every stem \
             is the whole mix under a different name",
            part.name
        );
    }

    // ⚠ **And the parts differ from each other**, which is what says each one
    // soloed a *different* track rather than all of them soloing the same one.
    let first = &stems[1];
    for other in stems.iter().skip(2) {
        assert_ne!(
            first.samples, other.samples,
            "⛔ {} and {} rendered identical audio",
            first.name, other.name
        );
    }
}

#[test]
fn the_mix_carries_the_project_name_and_a_part_carries_the_tracks() {
    // ⚠ § 9: *"name files so they are still identifiable a week later on a
    // phone"*. A stem called `export-3.wav` is the failure that rule names.
    let mut rig = Rig::new(2, 1);
    let stems = rig.stems().expect("the stems did not render");
    assert_eq!(stems[0].name, "MixSir");
    assert_eq!(stems[1].name, "Part 1");
    assert_eq!(stems[2].name, "Part 2");
}

/// ⛔ **The plugins a phone's render was handed, counting what it asked of
/// them** — and hosting nothing, as `NoVoices` does.
struct Counting {
    rewinds: usize,
}

impl wavelyne_audio::mixer::Voices for Counting {
    fn take(&mut self, _key: [u8; 16]) -> Option<Box<dyn wavelyne_audio::rack::ForeignDevice>> {
        None
    }
}

impl bounce::Plugins for Counting {
    fn rewind(&mut self) {
        self.rewinds += 1;
    }

    fn absent(&self, _key: [u8; 16]) -> Option<String> {
        None
    }
}

#[test]
fn the_phones_stems_render_with_the_plugins_handed_in_and_say_file_n_of_m() {
    // ⛔⛔ TASK-437: MixSir's render takes the producer's plugins (TASK-368's
    // rule: a phone that hears a song without its VST 3s is not hearing the
    // song), rewinds them before every part so a reverb from the mix never
    // rings into a stem, and reports *file N of M* — the export bar's numbers.
    let rig = Rig::new(3, 1);
    let mut plugins = Counting { rewinds: 0 };
    let seen = std::cell::RefCell::new(Vec::new());
    let stems = bounce::stems_hosted(
        &rig.project,
        &rig.mixer,
        &rig.projection,
        RATE,
        &mut plugins,
        &|progress| seen.borrow_mut().push(progress),
    )
    .expect("the stems did not render");
    assert_eq!(stems.len(), 4, "a mix and three parts");
    assert_eq!(bounce::stem_count(&rig.project), stems.len());
    assert_eq!(
        plugins.rewinds,
        stems.len(),
        "⛔ a part began with another's tail"
    );

    let seen = seen.into_inner();
    let files = u32::try_from(stems.len()).unwrap_or(0);
    assert!(
        seen.iter().all(|progress| progress.files == files),
        "{seen:?}"
    );
    let reached: Vec<u32> = seen.iter().map(|progress| progress.file).collect();
    for file in 1..=files {
        assert!(
            reached.contains(&file),
            "file {file} of {files} was never said: {reached:?}"
        );
    }
    assert!(
        reached.windows(2).all(|pair| pair[0] <= pair[1]),
        "{reached:?}"
    );
    assert_eq!(seen.last().map(|progress| progress.permille), Some(1_000));

    // ⚠ And `stems` is the same render with nobody's plugins.
    let mut again = Rig::new(3, 1);
    let plain = again.stems().expect("the stems did not render");
    for (one, other) in plain.iter().zip(&stems) {
        assert_eq!(one.name, other.name);
        assert!(one.samples == other.samples, "{} changed", one.name);
    }
}

#[test]
fn a_bounce_does_not_leave_the_session_soloed() {
    // ⛔⛔ **THE SIDE EFFECT THAT WOULD BE FOUND HOURS LATER.**
    //
    // Rendering a stem solos a track. If that reached the producer's own mixer,
    // their session would play back with one track soloed after every export —
    // and nothing on screen would explain why the others went quiet.
    let mut rig = Rig::new(3, 1);
    let before: Vec<bool> = rig.mixer.channels().iter().map(|c| c.solo).collect();
    rig.stems().expect("the stems did not render");
    let after: Vec<bool> = rig.mixer.channels().iter().map(|c| c.solo).collect();
    assert_eq!(
        before, after,
        "⛔ the bounce changed the session's solo state"
    );
}

// ── ⛔⛔ Reading only what can be heard, and proving it changes nothing ──────

/// ⛔ **The same stem, rendered both ways.**
///
/// ▶ `companion::export` calls `bounce::render` once per track, and every call
/// used to plan every stream — a 32-track export doing 32 × 32 track passes and
/// decoding every file thirty-two times to multiply thirty-one of them by zero.
///
/// ⛔⛔ **An optimisation that changes the audio is not an optimisation.** So the
/// claim is not "it is faster", which a machine-dependent timing measures badly;
/// it is **the samples are identical**, which is exact and cannot be fooled by a
/// fast disk.
///
/// ⚠ **The first version of this could not fail.** `render` chose the narrowing
/// itself, so both of its renders were narrowed and it compared a filtered
/// result to a filtered one. ▶ `Reading` is an argument now precisely so this
/// test can take the other branch — the type system made the gate failable.
fn rendered(
    rig: &mut Rig,
    track: wavelyne_project::TrackId,
    reading: bounce::Reading,
) -> Vec<f32> {
    match bounce::render(
        &rig.project,
        &rig.mixer,
        &rig.projection,
        RATE,
        Some(track),
        reading,
        // ⚠ No tail: this compares two readings of the same render, and a
        // tail would only add identical silence to both.
        0,
        wavelyne_app::exporting::silent(),
    ) {
        Ok(samples) => samples,
        Err(error) => panic!("a {reading:?} render refused: {error}"),
    }
}

#[test]
fn narrowing_what_is_read_does_not_change_one_sample() {
    let mut rig = Rig::new(4, 1);
    let tracks: Vec<_> = rig.project.tracks().iter().map(|track| track.id).collect();
    let first = tracks[0];

    let filtered = rendered(&mut rig, first, bounce::Reading::Audible);
    // ⚠ **A stem with sound in it**, or the comparison below is two silences
    // agreeing — the vacuous shape this repository keeps recording.
    assert!(
        peak(&filtered) > 0.0,
        "the fixture rendered silence, so comparing two renders proves nothing"
    );

    let unfiltered = rendered(&mut rig, first, bounce::Reading::Everything);
    assert_eq!(
        filtered.len(),
        unfiltered.len(),
        "the narrowed render is a different length"
    );
    assert_eq!(
        filtered, unfiltered,
        "narrowing what the worker reads changed the audio, which makes it a bug          rather than an optimisation"
    );
}

#[test]
fn the_narrowing_keeps_the_whole_audible_path_not_just_the_soloed_track() {
    // ⛔⛔ **A GROUP IS AUDIBLE WHEN A TRACK INSIDE IT IS SOLOED.** `Mixer::
    // audible_with` says so — *"a descendant is soloed, and the drum bus and the
    // master must both pass it, or the solo is silence"* — so a filter that kept
    // only the soloed track would be relying on a coincidence rather than on the
    // rule, and would drop real audio the day a bus carried any.
    //
    // ⚠ **This is what makes the sabotage detectable.** Replacing
    // `audible_tracks` with `solo.into_iter().collect()` passes every other
    // assertion in this file, because the other fixtures are flat.
    let mut rig = Rig::new(2, 1);
    let tracks: Vec<_> = rig.project.tracks().iter().map(|track| track.id).collect();
    let first = tracks[0];

    let bus = Track::new(TrackKind::Group, "Bus");
    let bus_id = bus.id;
    commit(&mut rig.project, ops::add_track(bus), 5);
    match ops::set_track_parent(&rig.project, first, Some(bus_id)) {
        Some(gesture) => commit(&mut rig.project, gesture, 6),
        None => panic!("the project refused to put a track in a group"),
    }
    // ⚠ The mixer has to learn the new shape, or `audible_with` walks a tree
    // that does not have the bus in it.
    rig.projection.apply(&rig.project, &mut rig.mixer);

    let mut soloed = rig.mixer.clone();
    soloed.clear_solos();
    let Some(channel) = rig.projection.channel_of(first) else {
        panic!("the soloed track has no channel");
    };
    soloed.press_solo(channel, wavelyne_audio::mixer::SoloMode::Exclusive);

    let audible = bounce::audible_tracks(&rig.project, &soloed, &rig.projection);

    assert!(
        audible.contains(&first),
        "the soloed track must be in its own audible set"
    );
    // ⛔⛔ **THE BUS IT SITS IN, TOO.** This is the assertion the whole function
    // is for: a set that held only the soloed track would fail here.
    assert!(
        audible.contains(&bus_id),
        "the group carrying the soloed track is audible and must be read —          `Mixer::audible_with` says so, and a filter that disagrees with it is          a filter that drops audio in silence"
    );
    // ⚠ **And a sibling is NOT**, which is the whole saving. A set that held
    // every track would be a filter that filtered nothing and a test that
    // passed over it.
    assert!(
        !audible.contains(&tracks[1]),
        "a track nobody soloed is audible, so the narrowing saves nothing"
    );
}

// ── ⛔⛔ What an export actually hears — the defects the review found ───────
//
// ⚠ Every test above uses MIDI notes at tick 0, held, which is exactly the one
// shape the offline render got right while it never moved its playhead. These
// use notes AFTER the downbeat, audio clips, automation, a deleted track and the
// session's own streams.

/// A mono float `.wav` of a constant value.
fn constant_wav(name: &str, frames: u32, value: f32) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "wavelyne-bounce-{name}-{}.wav",
        std::process::id()
    ));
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

/// An audio track carrying one clip of a constant tone, at `start` for
/// `length` ticks.
fn audio_track(
    project: &mut Project,
    name: &str,
    value: f32,
    start: u64,
    length: u64,
) -> (wavelyne_project::TrackId, std::path::PathBuf) {
    let track = Track::new(TrackKind::Audio, name);
    let id = track.id;
    commit(project, ops::add_track(track), 1);
    let frames = 48_000 * 8;
    let path = constant_wav(name, frames, value);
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
    commit(
        project,
        ops::import_audio(source, id, start, length, name),
        2,
    );
    (id, path)
}

/// The loudest sample between two times, in seconds.
fn peak_between(samples: &[f32], from: f64, to: f64) -> f32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = |seconds: f64| (seconds * f64::from(RATE)) as usize * 2;
    let from = at(from).min(samples.len());
    let to = at(to).min(samples.len());
    peak(&samples[from..to])
}

/// ⛔⛔ **CRAPP1 — A NOTE AFTER THE DOWNBEAT IS HEARD WHERE IT IS WRITTEN.**
///
/// ▶ The offline render never told the plan where it was: `set_span` was never
/// called, so every block believed it was at subtick zero. A note at tick zero
/// played and never stopped; every other note in the song never played at all.
/// ⚠ Every existing gate used notes at tick zero, held — the one shape that
/// could not see it.
#[test]
fn a_note_after_the_downbeat_is_heard_where_it_is_written() {
    let mut project = Project::new(AuthorId::nil(), "Late Note", 0);
    let track = Track::new(TrackKind::Midi, "Keys");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);
    let mut source = MidiSource::empty("Keys", 3_840);
    // ⚠ Beat three — one second in at 120 BPM.
    let late = note(1_920, 960, 60);
    source.notes.insert(late.id, late);
    let source_id = source.id;
    commit(&mut project, ops::add_midi_source(source), 2);
    commit(
        &mut project,
        ops::place_pattern(id, source_id, 0, 3_840, "Keys"),
        3,
    );
    let Some(held) = project.track(id) else {
        panic!("the track vanished");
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
    match wavelyne_project::chain::add_device(held, instrument, 0) {
        Ok(gesture) => commit(&mut project, gesture, 4),
        Err(refusal) => panic!("the chain refused an instrument: {refusal:?}"),
    }
    let mut rig = Rig::wired(project);
    let mix = rig.mix().expect("the mix did not render");

    assert!(
        peak_between(&mix, 0.0, 0.95) < 1e-4,
        "something sounded before the only note: {:.2e}",
        peak_between(&mix, 0.0, 0.95)
    );
    assert!(
        peak_between(&mix, 1.0, 1.5) > 1e-3,
        "⛔ the note on beat three never sounded — the render's playhead never moved"
    );
}

/// ⛔⛔ **CRAPP1 / IA1 — AN AUDIO CLIP IS HEARD EXACTLY WHERE IT IS PLACED.**
///
/// ▶ Two defects in one place: the render asked for blocks of 8 192 frames
/// while the worker filled at most 4 096 per track per pass, so every block
/// underran and every clip drifted later the further into the song it sat.
#[test]
fn an_audio_clip_is_heard_exactly_where_it_is_placed() {
    let mut project = Project::new(AuthorId::nil(), "Placed Clip", 0);
    // ⚠ Beat three for half a second, in a song two bars long.
    let (_, path) = audio_track(&mut project, "late-clip", 0.5, 1_920, 960);
    let (_, pad) = audio_track(&mut project, "silent-pad", 0.0, 0, 7_680);
    let mut rig = Rig::wired(project);
    let mix = rig.mix().expect("the mix did not render");

    let frames: Vec<f32> = mix.chunks(2).map(|frame| frame[0]).collect();
    let Some(first) = frames.iter().position(|sample| sample.abs() > 1e-3) else {
        panic!("⛔ the clip was never heard");
    };
    let Some(last) = frames.iter().rposition(|sample| sample.abs() > 1e-3) else {
        panic!("⛔ the clip was never heard");
    };
    assert!(
        first.abs_diff(48_000) <= 1,
        "the clip placed at 1.0 s started at frame {first}"
    );
    assert!(
        last.abs_diff(71_999) <= 1,
        "the clip placed to end at 1.5 s ended at frame {last}"
    );
    let steady = frames[50_000..70_000]
        .iter()
        .all(|sample| sample.abs() > 0.1);
    assert!(steady, "⛔ the clip has holes in it — the render underran");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&pad);
}

/// ⛔⛔ **CRAPP1 — THE FADER'S AUTOMATION IS IN THE EXPORT.**
///
/// ▶ The render never swept automation and never told the plan where it was,
/// so every export played every track at whatever the fader happened to be.
#[test]
fn volume_automation_moves_the_level_of_the_export() {
    let mut project = Project::new(AuthorId::nil(), "Fade By Hand", 0);
    let (id, path) = audio_track(&mut project, "automated", 0.5, 0, 7_680);
    let points = vec![
        wavelyne_project::automation::AutomationPoint {
            tick: 0,
            value: 1.0,
            curve: 0.0,
        },
        wavelyne_project::automation::AutomationPoint {
            tick: 7_680,
            value: 0.0,
            curve: 0.0,
        },
    ];
    let lane = ops::set_automation(
        &project,
        id,
        wavelyne_project::automation::AutomationTarget::Volume,
        points,
    );
    commit(&mut project, lane, 5);
    let mut rig = Rig::wired(project);
    let mix = rig.mix().expect("the mix did not render");

    let early = peak_between(&mix, 0.1, 0.3);
    let late = peak_between(&mix, 3.6, 3.8);
    assert!(
        early > 1e-3,
        "the fixture is silent, so this proves nothing"
    );
    assert!(
        late < early * 0.5,
        "⛔ the fader was drawn down to nothing and the export stayed at {late} against {early}"
    );
    let _ = std::fs::remove_file(&path);
}

// ⛔⛔ **CRAPP4 / CRT3 — AN EXPORT NEVER TOUCHES THE SESSION'S OWN STREAMS.**
//
// ▶ `export_companion` handed the render the LIVE player and note banks, so
// stems had live audio spliced into them and Play started from the wrong place
// afterwards. ⚠ **`a_bounce_never_touches_the_sessions_own_streams` was REMOVED
// on 2026-09-25, with this reason** (weak-test review): it built banks the
// render was never given and asserted they stayed empty — a gate that could
// not fail. ⛔ The type system is the gate now: `bounce::render` takes
// `&Project`, `&Mixer` and `&Projection` and NO bank and NO worker, so nothing
// a caller holds can reach it. A test that asserts what a signature already
// forbids passes over any implementation, which is trap 17 in this project's
// own list.

/// ⛔⛔ **CRAPP3 — A PART RENDERED AFTER A TRACK WAS DELETED IS STILL ITS OWN.**
///
/// ▶ The export built a fresh worker, which numbers its streams from zero,
/// while the mixer it cloned still named the LIVE worker's slots — and nothing
/// told the clone about the new ones. After a delete the parts played on each
/// other's channels and the last one rendered silence.
#[test]
fn a_part_rendered_after_a_track_was_deleted_is_still_its_own() {
    let mut rig = Rig::new(3, 1);
    let tracks: Vec<_> = rig.project.tracks().iter().map(|track| track.id).collect();
    // The producer deletes the first part, the way `main.rs` reprojects.
    let remove = ops::remove_track(&rig.project, tracks[0]);
    commit(&mut rig.project, remove, 9);
    rig.projection.apply(&rig.project, &mut rig.mixer);
    rig.playback.reproject(&rig.project);
    rig.projection
        .wire_streams(&rig.project, &mut rig.mixer, &rig.playback);

    let last = exported(&rig, tracks[2]);
    assert!(
        peak(&last) > 1e-4,
        "⛔ the last part rendered silence after the first was deleted"
    );
    let middle = exported(&rig, tracks[1]);
    assert!(peak(&middle) > 1e-4, "the middle part rendered silence");
    assert_ne!(
        middle, last,
        "⛔ two parts rendered the same audio — one of them is on the other's channel"
    );
}

/// ⛔ **One part, rendered the way `export_companion` renders it** — from a
/// copy of the session's mixer; the render makes a worker and streams of its
/// own, which is the fix.
fn exported(rig: &Rig, track: wavelyne_project::TrackId) -> Vec<f32> {
    match bounce::render(
        &rig.project,
        &rig.mixer,
        &rig.projection,
        RATE,
        Some(track),
        bounce::Reading::Audible,
        0,
        wavelyne_app::exporting::silent(),
    ) {
        Ok(samples) => samples,
        Err(error) => panic!("the part did not render: {error}"),
    }
}

// ── ⛔⛔ The export review, 2026-09-25 — R2's gates ───────────────────────────

/// The stock grand piano, as a chain entry.
fn grand_piano() -> Device {
    Device {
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
    }
}

/// ⚠ `Wavelyne Compressor` doing nothing to the level — threshold at the top, 1:1, fully wet,
/// no makeup — but LOOKING AHEAD `lookahead_ms`, which it declares as latency.
/// Panel order: threshold, ratio, attack, release, knee, cell, topology, sense,
/// sidechain HPF, look-ahead, mix, makeup.
fn latent_compressor(lookahead_ms: f64) -> Device {
    Device {
        id: wavelyne_project::id::DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: "compressor".to_owned(),
        },
        domain: Domain::Audio,
        enabled: true,
        params: vec![
            0.0,
            1.0,
            10.0,
            150.0,
            0.0,
            0.0,
            0.0,
            2.0,
            20.0,
            lookahead_ms,
            100.0,
            0.0,
        ],
        group: None,
        preset_name: None,
        state: Vec::new(),
        latency_samples: 0,
        samples: Vec::new(),
    }
}

/// Puts `device` first on `track`'s chain, through the project's own gesture.
fn with_device(project: &mut Project, track: wavelyne_project::TrackId, device: Device, at: i64) {
    let Some(held) = project.track(track) else {
        panic!("the track vanished");
    };
    match wavelyne_project::chain::add_device(held, device, 0) {
        Ok(gesture) => commit(project, gesture, at),
        Err(refusal) => panic!("the chain refused the device: {refusal:?}"),
    }
}

/// A MIDI track with one pattern of `notes` (tick, length, pitch) placed at
/// `start`, `length` ticks long, and — when `voiced` — a grand piano on it.
fn midi_track(
    project: &mut Project,
    name: &str,
    notes: &[(u64, u64, u8)],
    start: u64,
    length: u64,
    voiced: bool,
) -> wavelyne_project::TrackId {
    let track = Track::new(TrackKind::Midi, name);
    let id = track.id;
    commit(project, ops::add_track(track), 1);
    let mut source = MidiSource::empty(name, length);
    for &(tick, ticks, pitch) in notes {
        let one = note(tick, ticks, pitch);
        source.notes.insert(one.id, one);
    }
    let source_id = source.id;
    commit(project, ops::add_midi_source(source), 2);
    commit(
        project,
        ops::place_pattern(id, source_id, start, length, name),
        3,
    );
    if voiced {
        with_device(project, id, grand_piano(), 4);
    }
    id
}

/// The first frame of the left lane whose level passes `threshold`.
fn first_heard(mix: &[f32], threshold: f32) -> Option<usize> {
    mix.chunks(2).position(|frame| frame[0].abs() > threshold)
}

/// ⛔⛔ **Review item 10 — A LATENT DEVICE DOES NOT MAKE THE EXPORT LATE.**
///
/// ▶ The plan's output is late by the latency the graph compensates to, and
/// the export wrote it as it came: with a look-ahead limiter on a track the
/// whole mix, every stem, started up to 250 ms after the companion MIDI and
/// the tempo map said it did, and the same amount was cut off the end.
#[test]
fn a_latent_device_does_not_make_the_export_late() {
    let mut project = Project::new(AuthorId::nil(), "Late Chain", 0);
    // ⚠ Beat three for half a second, in a song two bars long — the frames
    // `an_audio_clip_is_heard_exactly_where_it_is_placed` holds.
    let (id, path) = audio_track(&mut project, "latent-clip", 0.5, 1_920, 960);
    let (_, pad) = audio_track(&mut project, "latent-pad", 0.0, 0, 7_680);
    // Five milliseconds of look-ahead: 240 frames at 48 kHz.
    with_device(&mut project, id, latent_compressor(5.0), 5);
    let mut rig = Rig::wired(project);
    let mix = rig.mix().expect("the mix did not render");

    let frames: Vec<f32> = mix.chunks(2).map(|frame| frame[0]).collect();
    let Some(first) = frames.iter().position(|sample| sample.abs() > 1e-3) else {
        panic!("⛔ the clip was never heard");
    };
    let Some(last) = frames.iter().rposition(|sample| sample.abs() > 1e-3) else {
        panic!("⛔ the clip was never heard");
    };
    assert!(
        first.abs_diff(48_000) <= 1,
        "⛔ the clip placed at 1.0 s started at frame {first} — the export is late by the chain's latency"
    );
    assert!(
        last.abs_diff(71_999) <= 1,
        "the clip placed to end at 1.5 s ended at frame {last}"
    );
    assert_eq!(
        frames.len(),
        192_000,
        "the song is two bars — four seconds — long, whatever its latency"
    );
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&pad);
}

/// ⛔⛔ **Weak-test review — AUTOMATION ON A COMPENSATED PATH HAS NO HOLES.**
///
/// ▶ `an_arranged_song_renders_to_audio.rs`'s volume case had no latent device,
/// so no `Delay` node, so nothing a rebuild could zero. Here one track carries
/// a look-ahead limiter and the OTHER carries the automated tone: its path is
/// delayed to meet the first, and every beat the automation moves, the export
/// builds a new plan. ⚠ Review item 4: a swap that does not carry the delay
/// lines empties them, and the tone drops out for the length of the line.
#[test]
fn automation_on_a_compensated_path_has_no_holes() {
    let mut project = Project::new(AuthorId::nil(), "Delayed Fade", 0);
    let (latent, silent) = audio_track(&mut project, "latent-silence", 0.0, 0, 7_680);
    with_device(&mut project, latent, latent_compressor(5.0), 5);
    let (id, path) = audio_track(&mut project, "compensated-tone", 0.5, 0, 7_680);
    let points = vec![
        wavelyne_project::automation::AutomationPoint {
            tick: 0,
            value: 1.0,
            curve: 0.0,
        },
        wavelyne_project::automation::AutomationPoint {
            tick: 7_680,
            value: 0.5,
            curve: 0.0,
        },
    ];
    let lane = ops::set_automation(
        &project,
        id,
        wavelyne_project::automation::AutomationTarget::Volume,
        points,
    );
    commit(&mut project, lane, 6);
    let mut rig = Rig::wired(project);
    let mix = rig.mix().expect("the mix did not render");

    // ⚠ From a tenth of a second in to half a second before the end: the tone
    // is on for all of it, so any sample at nothing is a hole.
    let frames: Vec<f32> = mix.chunks(2).map(|frame| frame[0]).collect();
    let quiet: Vec<usize> = (4_800..168_000)
        .filter(|&at| frames.get(at).is_none_or(|sample| sample.abs() < 1e-3))
        .collect();
    assert!(
        quiet.is_empty(),
        "⛔ the compensated tone dropped out at {} frames, first at {:?} — a rebuild emptied the delay line",
        quiet.len(),
        quiet.first()
    );
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&silent);
}

/// ⛔⛔ **Review item 13 — A NOTE AFTER A TEMPO STEP IS NOT EARLY.**
///
/// ▶ The offline render advanced 2 048 frames at a time, and the transport
/// reads the tempo once per block: a block that crossed a 120 → 60 step ran
/// all of its frames at 120, so every note after the step played up to a block
/// early — ~43 ms — while the audio clips, placed by frame, stayed put.
///
/// ⚠ The step sits 23 frames into a block (tick 1 967 at 120 BPM is frame
/// 49 175, and a block starts at 49 152), so the old render ran 2 025 frames
/// at the wrong tempo.
#[test]
fn a_note_after_a_tempo_step_is_where_the_tempo_map_puts_it() {
    use wavelyne_project::project::{TempoCurve, TempoMark};
    let mut project = Project::new(AuthorId::nil(), "Tempo Step", 0);
    commit(
        &mut project,
        ops::set_tempo_map(vec![
            TempoMark {
                tick: 0,
                bpm: 120.0,
                curve: TempoCurve::Instant,
            },
            TempoMark {
                tick: 1_967,
                bpm: 60.0,
                curve: TempoCurve::Instant,
            },
        ]),
        1,
    );
    // One beat after the step: one second at 60 BPM.
    let at = 1_967 + 960;
    midi_track(&mut project, "After", &[(at, 480, 60)], 0, at + 1_920, true);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let expected = (project.seconds_at(at) * f64::from(RATE)).round() as usize;
    let mut rig = Rig::wired(project);
    let mix = rig.mix().expect("the mix did not render");

    let Some(heard) = first_heard(&mix, 1e-4) else {
        panic!("⛔ the note after the tempo step never sounded");
    };
    // ⚠ Five milliseconds either way is far inside a block's error and far
    // outside anything an instrument's attack does.
    assert!(
        heard.abs_diff(expected) <= 240,
        "⛔ the note written at frame {expected} sounded at frame {heard} — {} frames off",
        heard.abs_diff(expected)
    );
}

/// ⛔ **Review item 13 — AND THROUGH A RAMP.** A ramp changes the tempo at every
/// frame, so no split at a point can help; the blocks inside one are short.
#[test]
fn a_note_after_a_tempo_ramp_is_where_the_tempo_map_puts_it() {
    use wavelyne_project::project::{TempoCurve, TempoMark};
    let mut project = Project::new(AuthorId::nil(), "Tempo Ramp", 0);
    // 120 → 60 over two bars: the project's `Linear` ramps FROM the previous
    // mark TO this one.
    commit(
        &mut project,
        ops::set_tempo_map(vec![
            TempoMark {
                tick: 0,
                bpm: 120.0,
                curve: TempoCurve::Instant,
            },
            TempoMark {
                tick: 7_680,
                bpm: 60.0,
                curve: TempoCurve::Linear,
            },
        ]),
        1,
    );
    let at = 7_680 + 960;
    midi_track(&mut project, "After", &[(at, 480, 60)], 0, at + 1_920, true);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let expected = (project.seconds_at(at) * f64::from(RATE)).round() as usize;
    let mut rig = Rig::wired(project);
    let mix = rig.mix().expect("the mix did not render");

    let Some(heard) = first_heard(&mix, 1e-4) else {
        panic!("⛔ the note after the ramp never sounded");
    };
    assert!(
        heard.abs_diff(expected) <= 240,
        "⛔ the note written at frame {expected} sounded at frame {heard} — {} frames off",
        heard.abs_diff(expected)
    );
}

/// ⛔⛔ **Review item 16 — A MUTED TRACK'S ROUTED NOTES STILL PLAY WHERE THEY
/// ARE ROUTED.**
///
/// ▶ Live, a track that takes its notes from another (`notes_from`) plays
/// them whatever the source's mute says: the source's instrument node runs and
/// publishes its notes; only its own fader is at zero. ⛔ The export read only
/// the AUDIBLE tracks, so a muted source was never read, its notes were never
/// pushed, and the track playing them rendered silence — in the mix, and in
/// that track's own stem.
#[test]
fn a_muted_sources_routed_notes_are_in_the_export() {
    let mut project = Project::new(AuthorId::nil(), "Routed", 0);
    // The source: notes, no instrument, and it will be muted.
    let source = midi_track(
        &mut project,
        "Arp",
        &[(0, 480, 60), (960, 480, 64), (1_920, 480, 67)],
        0,
        3_840,
        false,
    );
    // The voice: a piano, no clips, and the source's notes.
    let voice = Track::new(TrackKind::Midi, "Voice");
    let voice_id = voice.id;
    commit(&mut project, ops::add_track(voice), 5);
    with_device(&mut project, voice_id, grand_piano(), 6);
    let Some(held) = project.track(voice_id) else {
        panic!("the voice vanished");
    };
    let mut routed = held.clone();
    routed.input.notes_from = Some(source);
    commit(&mut project, ops::replace_track(routed), 7);

    let mut rig = Rig::wired(project);
    let Some(channel) = rig.projection.channel_of(source) else {
        panic!("the source has no channel");
    };
    match rig.mixer.get_mut(channel) {
        Some(strip) => strip.mute = true,
        None => panic!("the source has no channel to mute"),
    }

    let mix = rig.mix().expect("the mix did not render");
    assert!(
        peak(&mix) > 1e-3,
        "⛔ the voice playing a muted track's notes rendered silence: peak {:.2e}",
        peak(&mix)
    );
    let stem = exported(&rig, voice_id);
    assert!(
        peak(&stem) > 1e-3,
        "⛔ the voice's own stem lost the notes routed to it: peak {:.2e}",
        peak(&stem)
    );
}

/// ⛔⛔ **Review item 9 — THE CAP IS TEN MINUTES AT ANY RATE.**
///
/// ▶ The cap was 48 000 × 600 FRAMES, so once IA6 made exports render at the
/// chosen rate it was five minutes at 96 kHz and two and a half at 192. ▶ Owner,
/// 2026-09-25: *"10 minutes at any rate"*. A six-minute song at 96 kHz must
/// START rendering — the report closure stops it at its first block, so the
/// test does not pay for six minutes of audio.
#[test]
fn six_minutes_at_96_khz_is_inside_the_cap() {
    let mut project = Project::new(AuthorId::nil(), "Six Minutes", 0);
    // Six minutes at 120 BPM is 720 beats.
    let (_, path) = audio_track(&mut project, "far-clip", 0.0, 720 * 960, 960);
    let rig = Rig::wired(project);
    let started = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        bounce::render(
            &rig.project,
            &rig.mixer,
            &rig.projection,
            96_000,
            None,
            bounce::Reading::Audible,
            0,
            &|_| std::panic::panic_any("started"),
        )
    }));
    let _ = std::fs::remove_file(&path);
    match started {
        Err(payload) => assert_eq!(
            payload.downcast_ref::<&str>(),
            Some(&"started"),
            "the render panicked for another reason"
        ),
        Ok(Err(error)) => panic!("⛔ a six-minute song at 96 kHz was refused: {error}"),
        Ok(Ok(samples)) => panic!("the render finished without reporting: {}", samples.len()),
    }
}

/// ⛔ **And past ten minutes the refusal says so in minutes**, not in a frame
/// count no producer can read.
#[test]
fn a_song_past_ten_minutes_is_refused_in_minutes() {
    let mut project = Project::new(AuthorId::nil(), "Too Long", 0);
    // Ten and a half minutes at 120 BPM is 1 260 beats.
    // ⚠ Its own fixture file: the test above wrote `far-clip` too, on another thread of this
    // binary, and one writing while the other read or removed it failed with *Access is denied*.
    let (_, path) = audio_track(&mut project, "past-the-cap-clip", 0.0, 1_260 * 960, 960);
    let mut rig = Rig::wired(project);
    let refused = rig.mix();
    let _ = std::fs::remove_file(&path);
    match refused {
        Err(error) => {
            let said = error.to_string();
            assert!(
                matches!(error, BounceError::TooLong { .. }),
                "the wrong refusal: {said}"
            );
            assert!(
                said.contains("10 minutes"),
                "⛔ the refusal does not name the cap in minutes: {said}"
            );
        }
        Ok(samples) => panic!(
            "a ten-and-a-half-minute song rendered {} samples",
            samples.len()
        ),
    }
}

/// ⛔ **Output latency, reported by the plan** — review item 10's seam. A strip
/// whose devices are late by 512 frames makes the master's output late by 512,
/// and the plan says so; a session with no latency says zero.
#[test]
fn a_plan_reports_the_latency_of_its_output() {
    let mut mixer = Mixer::new();
    let track = mixer.add(wavelyne_audio::mixer::ChannelKind::Track, "Late");
    let Some(strip) = mixer.get_mut(track) else {
        panic!("the strip vanished");
    };
    strip.device_latency = 512;
    let _ = mixer.add(wavelyne_audio::mixer::ChannelKind::Track, "On Time");
    let plan = match mixer.to_graph(
        wavelyne_audio::graph::MAX_BLOCK_FRAMES,
        &mut wavelyne_audio::mixer::NoVoices,
    ) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    assert_eq!(
        plan.output_latency(),
        512,
        "the master hears the late strip 512 frames late"
    );

    let on_time = Mixer::new();
    let plan = match on_time.to_graph(
        wavelyne_audio::graph::MAX_BLOCK_FRAMES,
        &mut wavelyne_audio::mixer::NoVoices,
    ) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    assert_eq!(plan.output_latency(), 0);
}

/// ⛔⛔ **AN EXPORT ENDS ON SILENCE, NOT ON A RINGING PIANO CUT OFF.**
///
/// ▶ The Grand rings a released note out until the pedal is changed
/// (`synth::piano::PianoParams::repedal`, Freally MIDI Master 2026-10-12), so a
/// lone note let go before the end was still sounding when the tail ran out,
/// and the file stopped on it. The last quarter-second of the export changes
/// the pedal (`NoteMessage::ChangePedal`), as Freally MIDI Master's renderer
/// does.
#[test]
fn an_export_of_a_ringing_piano_ends_on_silence() {
    let mut project = Project::new(AuthorId::nil(), "Ring Out", 0);
    // ⚠ One beat of middle C in a one-bar pattern: two seconds of song.
    midi_track(&mut project, "Keys", &[(0, 960, 60)], 0, 3_840, true);
    let mut rig = Rig::wired(project);
    let second = RATE as usize;
    let mix = rig
        .mix_with_tail(2 * second)
        .expect("the mix did not render");
    let frames = mix.len() / 2;
    let window = |from: usize, to: usize| -> f64 {
        let left: Vec<f64> = mix[from * 2..to * 2]
            .chunks(2)
            .map(|frame| f64::from(frame[0]))
            .collect();
        #[allow(clippy::cast_precision_loss)]
        let n = left.len().max(1) as f64;
        (left.iter().map(|s| s * s).sum::<f64>() / n).sqrt()
    };
    let before = window(frames - second / 2, frames - second / 4);
    let end = window(frames - second / 50, frames);
    assert!(
        before > 0.0,
        "the Grand was silent before the end — nothing here was ringing"
    );
    assert!(
        end < before * 0.1,
        "⛔ the export ended on a ringing piano: the last 20 ms at {end:.2e} against \
         {before:.2e} a quarter-second earlier"
    );
}

// ── ⛔⛔ TASK-398C — a step's own pan, heard in the export ────────────────────

/// ⛔⛔ **A DRUM STEP PANNED HARD LEFT IS EXPORTED ON THE LEFT.**
///
/// ▶ The Pattern Rack's graph draws each step's pan, and the owner asked for
/// it HEARD (2026-11-02). The whole road, as an export takes it: the note's
/// `pan` in the project, the scheduler's note-on carrying it, the ring, the
/// graph's conversion, the drum machine's voice, the strip and the master. ⚠ Against the same step centred, so a silent right side proves the
/// pan and not a silent render.
#[test]
fn a_drum_step_panned_hard_left_is_exported_on_the_left() {
    let render = |pan: i8| -> Vec<f32> {
        let mut project = Project::new(AuthorId::nil(), "Panned Kit", 0);
        let track = Track::new(TrackKind::Midi, "Kit");
        let id = track.id;
        commit(&mut project, ops::add_track(track), 1);
        let mut source = MidiSource::empty("Kit", 3_840);
        let mut snare = note(0, 480, 38);
        snare.pan = pan;
        source.notes.insert(snare.id, snare);
        let source_id = source.id;
        commit(&mut project, ops::add_midi_source(source), 2);
        commit(
            &mut project,
            ops::place_pattern(id, source_id, 0, 3_840, "Kit"),
            3,
        );
        let mut machine = grand_piano();
        machine.kind = DeviceKind::Stock {
            type_id: "drum_machine".to_owned(),
        };
        with_device(&mut project, id, machine, 4);
        let mut rig = Rig::wired(project);
        match rig.mix() {
            Ok(mix) => mix,
            Err(error) => panic!("the mix did not render: {error}"),
        }
    };
    let side = |mix: &[f32], lane: usize| -> f32 {
        mix.chunks(2)
            .map(|frame| frame[lane].abs())
            .fold(0.0_f32, f32::max)
    };
    let centred = render(0);
    let panned = render(-100);
    assert!(
        side(&centred, 1) > 0.01,
        "the centred snare was silent on the right"
    );
    assert!(
        side(&panned, 0) > 0.01,
        "the panned snare was silent on the left"
    );
    assert!(
        side(&panned, 1) < side(&centred, 1) * 1e-3,
        "⛔ a step panned hard left was exported on the right at {:.4} (centred: {:.4})",
        side(&panned, 1),
        side(&centred, 1)
    );
}
