//! ⛔⛔ **THE STRUCTURAL ADVANTAGE, PROVEN THROUGH THE REAL PATH.**
//!
//! ▶ **Phase 7's headline claim is that three devices read the arrangement,
//! and for the whole of Phase 7 none of them ever did.**
//! `wavelyne_dsp::device::Lookahead` — *"a plugin is told where the playhead is and
//! never what is ahead of it"* — was filled in by nothing. `graph.rs` built its
//! `Context` with `..Context::default()`, so `Wavelyne Section Compressor`, `Wavelyne Smart Gate` and `Wavelyne Ducking Delay`
//! read `next_section_ticks: None` every block for ever. In the shipped
//! application they were an ordinary compressor, gate and delay with a Look
//! Ahead control that moved a number reaching nothing.
//!
//! # ⛔ Why every existing gate was green
//!
//! `devices::timeline`'s tests call
//! `render_with(device, signal, Lookahead { next_section_ticks: Some(…) })`, and
//! the gate suite's
//! `a_timeline_device_changes_when_the_structure_does_and_the_audio_does_not`
//! does the same. **They hand-build the thing the engine never built.** Every
//! one of them asks whether the device *responds* to a lookahead; not one asks
//! whether it ever *receives* one.
//!
//! ⚠ Same shape as the roster being unreachable from the browser at the last
//! gate, and as plugin-delay compensation never happening at the one before —
//! a mechanism that is correct with nothing calling it. **Seventh instance.**
//!
//! # What this walks
//!
//! ```text
//!   wavelyne_project: a marker, a clip and an Wavelyne Section Compressor, committed as Operations
//!     → wavelyne_app::mixer::arrangement_index: the project's future, per channel
//!       → wavelyne_audio::graph::RenderPlan::set_arrangement
//!         → Context::lookahead, on the audio thread
//!           → the device BEHAVING DIFFERENTLY, measured in the output
//! ```
//!
//! ⛔ **What is asserted is the rendered audio**, not the index — because an
//! index that is built and never read looks exactly like one that works, which
//! is the failure this whole file exists to make impossible to ship again.

use wavelyne_app::mixer::{arrangement_index, Projection};
use wavelyne_audio::mixer::{Mixer, NoVoices};
use wavelyne_audio::transport::SUBTICKS_PER_TICK;
use wavelyne_project::id::DeviceId;
use wavelyne_project::project::{Marker, Project};
use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, TrackId};

// ⚠ Workspace dependencies this test does not use.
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

const PPQ: u64 = 960;
const BAR: u64 = PPQ * 4;
const RATE: u32 = 48_000;
const FRAMES: usize = 256;

/// Applies a gesture, or says which half of it refused.
fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
) {
    // ⚠ A monotonic stamp per call, so two edits in one test never collide.
    use std::sync::atomic::{AtomicI64, Ordering};
    static NEXT: AtomicI64 = AtomicI64::new(1);
    let at = NEXT.fetch_add(1, Ordering::Relaxed);
    match project.commit(gesture, at) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the gesture changed nothing"),
        Err(error) => panic!("the project refused the gesture: {error}"),
    }
}

/// An `Wavelyne Section Compressor` at its defaults.
fn section_compressor() -> Device {
    let Some(spec) = wavelyne_dsp::registry::find("section_compressor") else {
        panic!("the roster has no `section_compressor`");
    };
    Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: "section_compressor".to_owned(),
        },
        domain: Domain::Audio,
        enabled: true,
        state: Vec::new(),
        params: spec.defaults(),
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    }
}

/// A project with one audio track carrying an `Wavelyne Section Compressor`, and `markers` on it.
fn session(markers: &[u64]) -> (Project, TrackId) {
    let mut project = Project::new(AuthorId::nil(), "Lookahead", 0);
    let mut track = Track::new(TrackKind::Audio, "Vocal");
    // ⛔ **The track has to be HEARING something**, or `Wavelyne Section Compressor` is handed
    // silence and both renders are silent for a reason that has nothing to do
    // with the arrangement. Monitoring device input 0 puts a `Capture` node in
    // the graph, which is where this test's tone comes in.
    track.input.device_input = Some(0);
    track.monitor = true;
    let id = track.id;
    commit(&mut project, ops::add_track(track));

    let Some(found) = project.track(id) else {
        panic!("the track is not in the project");
    };
    let mut chain = found.chain.clone();
    chain.devices.push(section_compressor());
    match wavelyne_project::chain::replace_chain(found, chain) {
        Ok(gesture) => commit(&mut project, gesture),
        Err(refusal) => panic!("the chain was refused: {refusal}"),
    }

    if !markers.is_empty() {
        let placed: Vec<Marker> = markers
            .iter()
            .map(|tick| Marker {
                tick: *tick,
                name: "Chorus".to_owned(),
                color: 0x00FF_FFFF,
                action: wavelyne_project::project::MarkerAction::None,
            })
            .collect();
        commit(&mut project, ops::set_markers(placed));
    }
    (project, id)
}

/// ⛔ **Renders one block through the REAL plan**, with the arrangement index
/// attached exactly as `publish_plan` attaches it.
///
/// `with_index` is the whole experiment: `false` is what shipped.
fn render(project: &Project, at_tick: u64, with_index: bool) -> Vec<f32> {
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(project, &mut mixer);
    mixer.set_sample_rate(f64::from(RATE));

    let Ok(mut plan) = mixer.to_graph(FRAMES, &mut NoVoices) else {
        panic!("the render plan does not build");
    };
    if with_index {
        plan.set_arrangement(std::sync::Arc::new(arrangement_index(
            project,
            &projection,
            &mixer,
        )));
    }
    plan.set_rolling(true);
    let from = at_tick * SUBTICKS_PER_TICK;
    plan.set_span(from, from + SUBTICKS_PER_TICK);

    // ⚠ A steady tone well over `Wavelyne Section Compressor`'s threshold, so there is gain
    // reduction to move. A quiet input would leave the device doing nothing and
    // the two renders identical for a reason that has nothing to do with the
    // lookahead.
    let mut input = vec![0.0_f32; FRAMES * 2];
    for (n, sample) in input.iter_mut().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let at = n as f64 / f64::from(RATE);
        #[allow(clippy::cast_possible_truncation)]
        let value = (0.7 * (core::f64::consts::TAU * 220.0 * at).sin()) as f32;
        *sample = value;
    }
    let mut output = vec![0.0_f32; FRAMES * 2];
    let meters = wavelyne_audio::meter::Meters::new(8);
    plan.process(
        &input,
        1,
        &mut output,
        2,
        FRAMES,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );
    output
}

/// The largest absolute difference between two renders.
fn distance(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0_f32, f32::max)
}

#[test]
fn a_device_hears_the_section_that_is_coming_and_did_not_before() {
    // ⛔⛔ **THE GATE.** A marker two bars ahead, and `Wavelyne Section Compressor` is inside its
    // approach — so the same audio through the same plan must come out
    // DIFFERENTLY once the arrangement is attached.
    //
    // ⚠ **Watched red**: with `set_arrangement` removed from `render`, the two
    // renders are bit-identical and this fails — which is precisely the state
    // the whole of Phase 7 shipped in.
    let (project, _) = session(&[BAR * 3]);
    let without = render(&project, BAR * 2, false);
    let with = render(&project, BAR * 2, true);

    let moved = distance(&without, &with);
    assert!(
        moved > 1e-4,
        "the marker changed nothing: the device is still reading Lookahead::default() ({moved:e})"
    );
}

#[test]
fn moving_the_marker_moves_the_device_without_moving_a_sample_of_audio() {
    // ⛔ **§ 4.8's own gate, run against the SHIPPED path rather than a
    // hand-built `Context`.** *"Change the arrangement's structure without
    // changing a sample of audio and assert the device's behaviour changes."*
    // The input is identical in both renders; only where the marker sits moves.
    let (near, _) = session(&[BAR * 3]);
    let (far, _) = session(&[BAR * 40]);

    let close = render(&near, BAR * 2, true);
    let distant = render(&far, BAR * 2, true);

    let moved = distance(&close, &distant);
    assert!(
        moved > 1e-4,
        "a boundary two bars out and one thirty-eight bars out did the same thing ({moved:e})"
    );
}

#[test]
fn a_project_with_no_markers_at_all_still_renders() {
    // ⚠ The ordinary case, and the one an empty index has to survive: nothing
    // ahead is not an error, it is a session nobody has marked up.
    let (project, _) = session(&[]);
    let output = render(&project, 0, true);
    assert!(output.iter().all(|sample| sample.is_finite()));
    // ⛔ And it must be the same as no index at all — "no markers" and "no
    // arrangement" are the same absence and must not sound different.
    let bare = render(&project, 0, false);
    assert!(distance(&output, &bare) < 1e-6);
}

#[test]
fn the_index_carries_the_projects_seed_rather_than_zero() {
    // ⛔ Six note devices draw from `rng::stream(context.seed, …)` and the graph
    // passed a hard zero, so **every project humanised identically**. ⚠ The
    // seed rides in the arrangement index precisely so it cannot be attached
    // separately and forgotten — this asserts it survives the trip.
    let (mut project, _) = session(&[]);
    let mut settings = project.settings().clone();
    settings.seed = 0x1234_5678_9ABC_DEF0;
    commit(&mut project, ops::set_settings(settings));

    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(&project, &mut mixer);
    let index = arrangement_index(&project, &projection, &mixer);
    assert_eq!(index.seed, 0x1234_5678_9ABC_DEF0);
}

#[test]
fn the_index_is_in_the_mixers_channel_order_and_not_the_projects() {
    // ⛔ **The index is looked up per channel, not counted.** A track with no
    // channel must contribute nothing rather than shifting every later track's
    // future by one — which is the bug a parallel array invites and the reason
    // `arrangement_index` asks the projection where each track landed.
    let mut project = Project::new(AuthorId::nil(), "Order", 0);
    let first = Track::new(TrackKind::Audio, "One");
    let first_id = first.id;
    let second = Track::new(TrackKind::Midi, "Two");
    let second_id = second.id;
    commit(&mut project, ops::add_track(first));
    commit(&mut project, ops::add_track(second));

    // A clip on the SECOND track only.
    let source = wavelyne_project::source::MidiSource::empty("Verse", BAR);
    let source_id = source.id;
    commit(&mut project, ops::add_midi_source(source));
    commit(
        &mut project,
        ops::place_pattern(second_id, source_id, BAR * 5, BAR, "Verse"),
    );

    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(&project, &mut mixer);
    let index = arrangement_index(&project, &projection, &mixer);

    let Some(channel) = projection
        .channel_of(second_id)
        .and_then(|id| mixer.index_of(id))
    else {
        panic!("the second track has no channel");
    };
    let ahead = index.lookahead_at(channel, 0);
    assert_eq!(ahead.next_clip_ticks, Some(BAR * 5));

    // ⛔ And the first track, which has nothing on it, sees nothing — not the
    // second track's clip.
    let Some(other) = projection
        .channel_of(first_id)
        .and_then(|id| mixer.index_of(id))
    else {
        panic!("the first track has no channel");
    };
    assert_eq!(index.lookahead_at(other, 0).next_clip_ticks, None);
}
