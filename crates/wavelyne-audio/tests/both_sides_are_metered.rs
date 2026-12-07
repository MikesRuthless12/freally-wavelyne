//! ⛔⛔ **A STRIP'S METER AND THE RADAR HEAR BOTH SIDES** — IPA3.
//!
//! ▶ The graph metered and tapped lane 0 of every strip and nothing else. So a
//! track panned hard right read −∞ on its own meter, the master meter was a
//! left-channel meter, and the masking radar and the loudness meter — both fed
//! from the tap — never heard the right side of anything.
//!
//! ⚠ **Watched red** (2026-09-24): with `RenderPlan::process` handing the meter
//! and the tap lane 0 again, the hard-right track reads a peak of 0 on its
//! strip, on the master and in the radar's ring.

// ⚠ An integration test binary links the whole crate's dependency list —
// see the note in `audio_thread.rs`.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_dsp as _;
use wavelyne_studio as _;
#[cfg(target_os = "windows")]
use windows as _;

use wavelyne_audio::meter::{Meters, Reading};
use wavelyne_audio::mixer::{ChannelKind, Mixer, NoVoices};
use wavelyne_audio::taps::Taps;

const FRAMES: usize = 512;

/// A 1 kHz sine at 0.5 into input lane 0, through one track panned to `pan`.
/// Answers the track's reading, the master's, and the loudest sample the radar's
/// ring holds for the track.
fn metered(pan: f32) -> (Reading, Reading, f32) {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    let track = mixer.add(ChannelKind::Track, "Vox");
    match mixer.get_mut(track) {
        Some(strip) => {
            strip.input = Some(0);
            strip.monitor = true;
            strip.pan = pan;
        }
        None => panic!("the channel that was just added is not there"),
    }
    let (Some(slot), Some(master)) = (mixer.index_of(track), mixer.index_of(mixer.master())) else {
        panic!("the strips have no index");
    };
    let mut plan = match mixer.to_graph(FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    let input: Vec<f32> = (0..FRAMES)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let phase = std::f32::consts::TAU * 1_000.0 * n as f32 / 48_000.0;
            0.5 * phase.sin()
        })
        .collect();
    let meters = Meters::new(8);
    let taps = Taps::new();
    taps.set_enabled(true);
    let mut output = vec![0.0_f32; FRAMES * 2];
    plan.process(&input, 1, &mut output, 2, FRAMES, &meters, &taps);

    let mut window = vec![0.0_f32; FRAMES];
    let loudest = taps
        .read(slot, &mut window, 0)
        .map_or(0.0, |_| window.iter().fold(0.0_f32, |m, s| m.max(s.abs())));
    (meters.peek(slot), meters.peek(master), loudest)
}

#[test]
fn a_track_panned_hard_right_moves_its_meter() {
    let (strip, master, radar) = metered(1.0);
    assert!(
        strip.peak > 0.3,
        "a hard-right track's own meter read {} — the right lane was never metered",
        strip.peak
    );
    assert!(
        master.peak > 0.3,
        "the master meter read {} with everything on the right — a left-only meter",
        master.peak
    );
    assert!(
        radar > 0.1,
        "the radar's ring holds {radar} for a hard-right track — it never heard the right side"
    );
}

#[test]
fn a_panned_source_reads_the_same_level_wherever_it_sits() {
    // ⛔ The constant-power pan law's whole promise, and the meter keeps it: the
    // RMS is the power average of the two lanes, so moving the pan moves the
    // image and not the level. A lane-0 meter read a hard-right track as
    // silence and a hard-left one 3 dB hot.
    let (left, _, _) = metered(-1.0);
    let (centre, _, _) = metered(0.0);
    let (right, _, _) = metered(1.0);
    let db = |reading: Reading| 20.0 * f64::from(reading.rms).log10();
    for (name, reading) in [("hard left", left), ("hard right", right)] {
        assert!(
            (db(reading) - db(centre)).abs() < 0.05,
            "{name} reads {:.2} dB RMS and centre {:.2} dB",
            db(reading),
            db(centre)
        );
    }
    // ⚠ And the peak is the louder lane's: a hard-panned source puts all of its
    // amplitude on one side, which is exactly where a clip would happen.
    assert!(
        right.peak > centre.peak,
        "the peak did not follow the louder lane ({} hard right, {} centred)",
        right.peak,
        centre.peak
    );
}
