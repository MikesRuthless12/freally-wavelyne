//! ⛔⛔ **THE LISTENING CORRECTION, THROUGH THE REAL PLAN AND THE REAL SCHEDULER** — TASK-868.
//!
//! `src/correction.rs` holds the stage to its own rules. This file holds what only a plan and a
//! swap can show:
//!
//! - a live plan given a correction is heard through it, and one with the key off is the mix
//!   to the bit;
//! - **a rebuilt plan is not heard**: plans are rebuilt on every fader move, and the
//!   equaliser that is playing goes on playing across each swap;
//! - **a plan built the export's way never has one** — the roadmap's *an export is
//!   bit-identical with it on and off* — and a bounce clones the live MIXER, so it is checked
//!   on a clone of the very mixer the live plan was built from;
//! - **there is one door**: nothing in the workspace attaches a correction to a plan but the
//!   live publish.

// ⚠ An integration test binary links the whole crate's dependency list —
// see the note in `audio_thread.rs`.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use wavelyne_studio as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
#[cfg(target_os = "windows")]
use windows as _;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use wavelyne_audio::correction::Correction;
use wavelyne_audio::graph::RenderPlan;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChannelKind, Mixer, NoVoices};
use wavelyne_audio::schedule::{self, AudioSide, Scheduler};
use wavelyne_dsp::devices::{eq_correction_controls, CorrectionBand, CorrectionShape};

const RATE: f64 = 48_000.0;
const FRAMES: usize = 256;

/// ⚠ A made-up curve. Never a real model's numbers.
fn curve() -> Vec<f64> {
    eq_correction_controls(
        &[
            CorrectionBand {
                shape: CorrectionShape::LowShelf,
                hz: 110.0,
                gain_db: 6.0,
                q: 0.7,
            },
            CorrectionBand {
                shape: CorrectionShape::Bell,
                hz: 3_000.0,
                gain_db: -4.0,
                q: 2.0,
            },
        ],
        -6.0,
        false,
    )
}

/// One session — a monitored track — with its own scheduler and audio side.
struct Rig {
    mixer: Mixer,
    scheduler: Scheduler<RenderPlan>,
    audio: AudioSide<RenderPlan>,
    meters: Meters,
    key: Arc<AtomicBool>,
}

impl Rig {
    fn new() -> Self {
        let mut mixer = Mixer::new();
        mixer.set_sample_rate(RATE);
        let vox = mixer.add(ChannelKind::Track, "Vox");
        match mixer.get_mut(vox) {
            Some(strip) => {
                strip.input = Some(0);
                strip.monitor = true;
            }
            None => panic!("the channel that was just added is not there"),
        }
        let (scheduler, audio) = schedule::channel();
        Self {
            mixer,
            scheduler,
            audio,
            meters: Meters::new(8),
            key: Correction::key(),
        }
    }

    /// ⛔ What `src-tauri`'s live publish does: collect, carry, build, attach the correction
    /// built for this plan, publish.
    fn publish(&mut self, curve: Option<&[f64]>) {
        self.scheduler.collect();
        let mut plan =
            match self
                .mixer
                .to_graph_carrying(FRAMES, &mut NoVoices, self.scheduler.carry())
            {
                Ok(plan) => plan,
                Err(error) => panic!("the plan did not build: {error:?}"),
            };
        plan.set_correction(
            curve.and_then(|curve| Correction::build(curve, RATE, FRAMES, Arc::clone(&self.key))),
        );
        self.scheduler.publish(Box::new(plan));
    }

    /// Renders `signal` into input lane 0 and answers the left output lane.
    fn render(&mut self, signal: &[f32]) -> Vec<f32> {
        let mut left = Vec::with_capacity(signal.len());
        for chunk in signal.chunks(FRAMES) {
            self.audio.take_pending();
            if let Some(plan) = self.audio.current() {
                plan.set_rolling(true);
            }
            let mut output = vec![0.0_f32; chunk.len() * 2];
            let rendered = self.audio.render(
                chunk,
                1,
                &mut output,
                2,
                chunk.len(),
                &self.meters,
                &wavelyne_audio::taps::Taps::none(),
            );
            for frame in 0..rendered {
                left.push(output[frame * 2]);
            }
        }
        left
    }
}

fn tone(hz: f64, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|n| {
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let sample = (0.4 * (core::f64::consts::TAU * hz * n as f64 / RATE).sin()) as f32;
            sample
        })
        .collect()
}

fn same_bits(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits())
}

/// ⛔ **A live plan given a correction is heard through it; with the key off it is the mix,
/// to the bit.**
#[test]
fn a_live_plan_is_heard_through_its_correction_and_off_is_the_mix() {
    let input = tone(220.0, 48_000);
    let mut plain = Rig::new();
    plain.publish(None);
    let mix = plain.render(&input);
    assert!(
        mix.iter().any(|sample| sample.abs() > 0.1),
        "the rig is silent"
    );

    // The key off: attached, and the mix to the bit.
    let mut off = Rig::new();
    off.publish(Some(&curve()));
    assert!(off.audio.take_pending());
    assert!(off
        .audio
        .current()
        .is_some_and(|plan| plan.has_correction()));
    assert!(
        same_bits(&off.render(&input), &mix),
        "⛔ off, the correction moved a sample"
    );

    // The key on: the low shelf lifts a 220 Hz tone less the preamp; it is not the mix.
    let mut on = Rig::new();
    on.key.store(true, Ordering::Relaxed);
    on.publish(Some(&curve()));
    let heard = on.render(&input);
    let differs = heard[9_600..]
        .iter()
        .zip(&mix[9_600..])
        .fold(0.0_f32, |worst, (a, b)| worst.max((a - b).abs()));
    assert!(
        differs > 0.01,
        "⛔ on, the correction changed nothing: {differs}"
    );
    assert!(heard.iter().all(|sample| sample.is_finite()));
}

/// ⛔⛔ **A REBUILT PLAN IS NOT HEARD** — the equaliser that is playing goes on playing across
/// every swap: a plan republished every few blocks renders the bits one plan renders.
#[test]
fn a_plan_rebuilt_while_it_plays_is_not_heard() {
    let input = tone(220.0, 48_000);
    let curve = curve();
    let mut steady = Rig::new();
    steady.key.store(true, Ordering::Relaxed);
    steady.publish(Some(&curve));
    let want = steady.render(&input);

    let mut busy = Rig::new();
    busy.key.store(true, Ordering::Relaxed);
    busy.publish(Some(&curve));
    let mut got = Vec::with_capacity(input.len());
    for span in input.chunks(FRAMES * 5) {
        got.extend(busy.render(span));
        // A fader moved: the whole plan is rebuilt, and a fresh correction with it.
        busy.publish(Some(&curve));
    }
    assert!(same_bits(&got, &want), "⛔ a rebuilt plan was heard");
}

/// ⛔⛔ **A PLAN BUILT THE EXPORT'S WAY NEVER HAS ONE** — the roadmap's *an export is
/// bit-identical with it on and off*. A bounce clones the live mixer and builds its own plans:
/// from a clone of the very mixer a corrected live plan was built from, the plan has no
/// correction and renders the mix's own bits, whatever the key says.
#[test]
fn a_plan_built_the_exports_way_never_has_one() {
    let input = tone(220.0, 24_000);
    let mut live = Rig::new();
    live.key.store(true, Ordering::Relaxed);
    live.publish(Some(&curve()));
    let heard = live.render(&input);

    let render = |mixer: &Mixer| -> Vec<f32> {
        let mut plan = match mixer.to_graph(FRAMES, &mut NoVoices) {
            Ok(plan) => plan,
            Err(error) => panic!("the plan did not build: {error:?}"),
        };
        assert!(
            !plan.has_correction(),
            "⛔ an export's plan has a correction"
        );
        plan.set_rolling(true);
        let meters = Meters::new(8);
        let mut left = Vec::with_capacity(input.len());
        for chunk in input.chunks(FRAMES) {
            let mut output = vec![0.0_f32; chunk.len() * 2];
            let rendered = plan.process(
                chunk,
                1,
                &mut output,
                2,
                chunk.len(),
                &meters,
                &wavelyne_audio::taps::Taps::none(),
            );
            for frame in 0..rendered {
                left.push(output[frame * 2]);
            }
        }
        left
    };
    // The export, with the key on …
    let exported_on = render(&live.mixer.clone());
    // … and with it off: the same bits, and the mix a session that never had a curve renders.
    live.key.store(false, Ordering::Relaxed);
    let exported_off = render(&live.mixer.clone());
    assert!(
        same_bits(&exported_on, &exported_off),
        "⛔ the key reached an export"
    );
    let never = render(&Rig::new().mixer);
    assert!(
        same_bits(&exported_on, &never),
        "⛔ the curve reached an export"
    );
    // ⚠ And the live plan WAS corrected: this is not two dry renders agreeing.
    let differs = heard[9_600..]
        .iter()
        .zip(&exported_on[9_600..])
        .fold(0.0_f32, |worst, (a, b)| worst.max((a - b).abs()));
    assert!(differs > 0.01, "the live plan was not corrected: {differs}");
}

/// Every `.rs` file under `dir`, but the test folders.
fn sources(dir: &std::path::Path, into: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if name != "tests" && name != "target" && name != "examples" && name != "benches" {
                sources(&path, into);
            }
        } else if name.ends_with(".rs") {
            into.push(path);
        }
    }
}

/// ⛔⛔ **THERE IS ONE DOOR** — a correction is attached to a plan in exactly one place in the
/// workspace: the live publish, in the shell. Anywhere else — the mixer, a bounce, a stem, a
/// freeze — and what a producer listens with would be in what they deliver.
#[test]
fn only_the_live_publish_attaches_a_correction() {
    let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    sources(&workspace.join("crates"), &mut files);
    sources(&workspace.join("src-tauri").join("src"), &mut files);
    assert!(files.len() > 100, "the workspace's sources were not found");
    let mut callers = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        // ⚠ Code, not this rule's own words: a line that is a comment does not call anything.
        let calls = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .filter(|line| line.contains(".set_correction("))
            .count();
        if calls > 0 {
            callers.push((file.to_string_lossy().replace('\\', "/"), calls));
        }
    }
    assert_eq!(
        callers.len(),
        1,
        "⛔ a correction is attached in: {callers:?}"
    );
    let (file, calls) = &callers[0];
    assert!(file.ends_with("src-tauri/src/main.rs"), "{file}");
    assert_eq!(*calls, 1, "the live publish attaches it once");
    // ⚠ And that one place is the live publish itself, beside the balance.
    let text = std::fs::read_to_string(workspace.join("src-tauri/src/main.rs")).expect("read");
    let at = text.find(".set_correction(").expect("found above");
    let balance = text
        .find("plan.set_balance(")
        .expect("the live publish attaches the balance");
    let publish = text[at..]
        .find("scheduler.publish(")
        .map(|after| at + after);
    assert!(
        balance < at && publish.is_some_and(|publish| publish - at < 2_000),
        "⛔ the correction is not attached in the live publish, between the balance and the publish"
    );
}
