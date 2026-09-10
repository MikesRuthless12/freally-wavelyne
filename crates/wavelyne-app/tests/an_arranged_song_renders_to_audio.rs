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

    /// The mix.
    fn mix(&mut self) -> Result<Vec<f32>, BounceError> {
        bounce::render(
            &self.project,
            &self.mixer,
            &mut self.playback,
            &self.players,
            &self.notes,
            &self.projection,
            RATE,
            None,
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
