//! ⛔⛔ **A PROJECT WITH A PLUGIN ON A TRACK MAKES A SOUND — THE WHOLE CHAIN.**
//!
//! TASK-088D and TASK-088C. ▶ **Every defect this phase found lived at a SEAM**,
//! and every one of them was green in the pieces on either side:
//!
//! - the plugin loaded, activated and reported latency — and the projection
//!   dropped it with `let DeviceKind::Stock { .. } else { continue }`;
//! - the engine could hold a foreign device — and `bounce::render` called the
//!   entry point that supplied none;
//! - the rack dispatched a hosted note device — and the real adapter refused a
//!   block with no audio, which is the only kind a note device gets.
//!
//! ⚠ **`a_hosted_plugin_is_audible.rs` builds its own `Mixer`**, which is what a
//! test of the *engine* does. This one starts where a producer starts: **a
//! `Project`, edited through its own operations**, and asks whether sound comes
//! out the other end.
//!
//! ```text
//!   wavelyne_project: a track with a DeviceKind::Vst3 on its chain
//!     → wavelyne_app::mixer::Projection::apply: a ChainSlot::Hosted on the strip
//!       → wavelyne_audio::mixer::to_graph: a Foreign slot in the plan's rack
//!         → RenderPlan::process: the block goes THROUGH it
//! ```
//!
//! ⛔ **There is no real plugin here and there must not be.** `wavelyne-host` gates
//! loading a real `.vst3`; what was missing was the wiring, and a stub that
//! multiplies by a known number proves the wiring better than a real plugin
//! would — if the audio comes back multiplied, it went through something the
//! engine cannot build.

use wavelyne_app::mixer::Projection;
use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChainSlot, Mixer, Voices};
use wavelyne_audio::rack::ForeignDevice;
use wavelyne_project::id::{AuthorId, DeviceId, TrackId};
use wavelyne_project::track::{Device, DeviceKind, Domain, PluginIdentity, Track, TrackKind};
use wavelyne_project::{ops, Project};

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
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

/// ⛔ **Something `registry::build` cannot make**, so reaching it proves the
/// wiring rather than the DSP.
struct Stub {
    /// What it multiplies the signal by.
    gain: f64,
    /// ⛔ **What it declares**, which a real plugin reports and the file
    /// remembers. ⚠ A stub that always said zero would make the
    /// present-versus-absent comparison below meaningless — the two sides would
    /// differ because the STUB lied, not because the compensation did.
    latency: u32,
}

impl ForeignDevice for Stub {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[wavelyne_dsp::device::TimedNote],
        _events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        _context: wavelyne_dsp::device::Context,
    ) {
        for sample in samples.iter_mut() {
            *sample *= self.gain;
        }
    }

    fn latency_samples(&self) -> u32 {
        self.latency
    }

    fn name(&self) -> &str {
        "Stub"
    }
}

/// The producer's machine: it has the plugin the project names.
struct Installed {
    /// Which device id the plugin is.
    key: [u8; 16],
    /// What it does to the signal.
    gain: f64,
    /// ⚠ What it reports — the same figure the file records, as a real plugin's
    /// would be.
    latency: u32,
}

impl Voices for Installed {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        (key == self.key).then(|| {
            Box::new(Stub {
                gain: self.gain,
                latency: self.latency,
            }) as Box<dyn ForeignDevice>
        })
    }
}

/// ⛔ **A machine that does NOT have it** — the missing-plugin placeholder.
struct NotInstalled;

impl Voices for NotInstalled {
    fn take(&mut self, _key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        None
    }
}

/// A project with one audio track carrying one hosted plugin.
///
/// ⚠ `match` rather than `expect`: `allow-expect-in-tests` covers `#[test]`
/// functions and `#[cfg(test)]` modules, and an integration test's free helper
/// is neither.
fn a_project_with_a_plugin(latency: u32) -> (Project, TrackId, DeviceId) {
    let mut project = Project::new(AuthorId::new(), "Hosted", 0);
    let track = Track::new(TrackKind::Audio, "Vox");
    let track_id = track.id;
    match project.commit(ops::add_track(track), 0) {
        Ok(Some(_)) => {}
        other => panic!("the track did not commit: {other:?}"),
    }

    let device = Device {
        id: DeviceId::new(),
        // ⛔ **A VST 3, which is what the projection used to `continue` past.**
        kind: DeviceKind::Vst3 {
            identity: PluginIdentity {
                uid: "com.example.nova".to_owned(),
                name: "Nova".to_owned(),
                vendor: "Example".to_owned(),
                version: "1.0".to_owned(),
            },
        },
        domain: Domain::Audio,
        enabled: true,
        state: Vec::new(),
        params: Vec::new(),
        samples: Vec::new(),
        preset_name: None,
        group: None,
        latency_samples: latency,
    };
    let device_id = device.id;

    let found = match project.track(track_id) {
        Some(found) => found,
        None => panic!("the track that was just added is not there"),
    };
    let gesture = match wavelyne_project::chain::add_device(found, device, 0) {
        Ok(gesture) => gesture,
        Err(refusal) => panic!("the chain refused the plugin: {refusal:?}"),
    };
    match project.commit(gesture, 1) {
        Ok(Some(_)) => {}
        other => panic!("the plugin did not commit: {other:?}"),
    }

    (project, track_id, device_id)
}

/// The project, projected onto a mixer, with the track monitoring an input.
fn a_mixer_for(project: &Project) -> Mixer {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    Projection::default().apply(project, &mut mixer);

    // ⚠ **The capture node only exists for a track monitoring a live input**,
    // and without it the strip renders `Silence` — which would make every claim
    // here a comparison of nothing with nothing.
    let id = match mixer
        .channels()
        .iter()
        .find(|channel| channel.name == "Vox")
        .map(|channel| channel.id)
    {
        Some(id) => id,
        None => panic!("the track has no strip"),
    };
    match mixer.get_mut(id) {
        Some(strip) => {
            strip.input = Some(0);
            strip.monitor = true;
        }
        None => panic!("the strip that was just found is not there"),
    }
    mixer
}

/// Renders a flat signal through the plan and answers the settled peak.
fn peak_through(mixer: &Mixer, voices: &mut dyn Voices) -> f32 {
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, voices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_rolling(true);
    let meters = Meters::new(8);

    let mut settled = 0.0_f32;
    let input = vec![0.5_f32; 128];
    for block in 0..16 {
        let mut output = vec![0.0_f32; 256];
        let rendered = plan.process(
            &input,
            1,
            &mut output,
            2,
            128,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        // ⚠ The second half only: the first blocks are the graph settling.
        if block >= 8 {
            for frame in 0..rendered {
                settled = settled.max(output[frame * 2].abs());
            }
        }
    }
    settled
}

/// ⛔⛔ **THE ONE THAT MATTERS: A FILE, A PLUGIN, AND A SOUND.**
#[test]
fn a_hosted_plugin_in_a_project_changes_what_comes_out() {
    let (project, _, device) = a_project_with_a_plugin(0);
    let mixer = a_mixer_for(&project);

    let bare = peak_through(&mixer, &mut NotInstalled);
    let through = peak_through(
        &mixer,
        &mut Installed {
            key: device.to_bytes(),
            gain: 0.25,
            latency: 0,
        },
    );

    // ⚠ **The presence half.** A silent path would make the ratio meaningless.
    assert!(
        bare > 0.2,
        "the track was silent without the plugin, so this proves nothing: {bare}"
    );
    assert!(
        (through - bare * 0.25).abs() < bare * 0.02,
        "the signal did not go through the plugin: {bare} became {through}"
    );
}

/// ⛔ **The projection really put a HOSTED slot on the strip.**
///
/// ⚠ The structural half, so a change that made the audio right for some other
/// reason still fails here. ▶ This is the exact line that used to read
/// `let DeviceKind::Stock { .. } else { continue }`.
#[test]
fn the_projection_carries_the_plugin_onto_the_strip() {
    let (project, _, device) = a_project_with_a_plugin(0);
    let mixer = a_mixer_for(&project);

    let strip = match mixer
        .channels()
        .iter()
        .find(|channel| channel.name == "Vox")
    {
        Some(strip) => strip,
        None => panic!("the track has no strip"),
    };
    assert_eq!(strip.chain.len(), 1, "the plugin was dropped in projection");
    match &strip.chain[0] {
        ChainSlot::Hosted(hosted) => {
            assert_eq!(
                hosted.key,
                device.to_bytes(),
                "the strip names another device"
            );
            assert_eq!(hosted.name, "Nova", "the plugin lost its name on the way");
        }
        ChainSlot::Stock(stock) => {
            panic!("a VST 3 was projected as one of Wavelyne's own: {stock:?}")
        }
    }
}

/// ⛔⛔ **AND THE PLAN REALLY RUNS IT.**
#[test]
fn the_plan_holds_a_foreign_slot_for_the_projects_plugin() {
    let (project, _, device) = a_project_with_a_plugin(0);
    let mixer = a_mixer_for(&project);

    let plan = match mixer.to_graph(
        MAX_BLOCK_FRAMES,
        &mut Installed {
            key: device.to_bytes(),
            gain: 1.0,
            latency: 0,
        },
    ) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    assert!(
        plan.has_foreign_device(),
        "the project named a plugin and the plan's rack holds nothing foreign"
    );
}

/// ⛔⛔ **A MACHINE WITHOUT THE PLUGIN STILL PLAYS, AND STILL COMPENSATES.**
///
/// ▶ `prd.md` § 2.6: a missing plugin is a **named placeholder that keeps its
/// state**. ⚠ **And its delay**, or every other track arrives early relative to
/// this one and the record drifts apart — which is the thing a producer notices
/// a week later and cannot describe.
#[test]
fn a_project_opened_without_its_plugin_still_plays_and_stays_in_time() {
    let (project, _, device) = a_project_with_a_plugin(512);
    let mixer = a_mixer_for(&project);

    // It plays, untouched.
    let without = peak_through(&mixer, &mut NotInstalled);
    assert!(
        without > 0.2,
        "a project opened without its plugin went silent: {without}"
    );

    // ⛔ And the compensation is the same either way.
    let present = match mixer.to_graph(
        MAX_BLOCK_FRAMES,
        &mut Installed {
            key: device.to_bytes(),
            gain: 1.0,
            // ⛔ **What the FILE says**, because that is what a real plugin
            // would report. See `Stub::latency`.
            latency: 512,
        },
    ) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    let absent = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut NotInstalled) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    assert_eq!(
        present.total_delay_frames(),
        absent.total_delay_frames(),
        "a missing plugin changed the track's alignment — the mix would drift"
    );
}
