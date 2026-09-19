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
use wavelyne_audio::notes::NoteBank;
use wavelyne_audio::player::PlayerBank;
use wavelyne_project::project::Project;
use wavelyne_project::source::{MidiSource, Note};
use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, NoteId};
use std::sync::Arc;

// ⚠ An integration test binary links the whole crate's dependency list.
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_midiex as _;
use png as _;
use serde as _;
use serde_json as _;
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
        channel: 0,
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
struct Rig {
    project: Project,
    mixer: Mixer,
    projection: Projection,
    playback: Playback,
    players: Arc<PlayerBank>,
    notes: Arc<NoteBank>,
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

        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);

        let mut playback = Playback::new(RATE);
        playback.reproject(&project);
        let slots = playback.slots_needed().max(1);
        // ⛔ **The other half of the recipe** — without it every channel has no
        // stream and the whole song renders silence. See `Projection::wire_streams`,
        // which exists because this loop used to live only inside `main.rs`.
        projection.wire_streams(&project, &mut mixer, &playback);

        Self {
            project,
            mixer,
            projection,
            playback,
            players: Arc::new(PlayerBank::new(slots)),
            notes: Arc::new(NoteBank::new(slots)),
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
            &mut self.playback,
            &self.players,
            &self.notes,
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
            &mut self.playback,
            &self.players,
            &self.notes,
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
        &mut rig.playback,
        &rig.players,
        &rig.notes,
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
