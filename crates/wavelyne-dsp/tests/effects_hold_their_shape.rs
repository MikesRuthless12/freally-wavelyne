//! ⛔⛔ **THE EFFECTS, AT THE BLOCK SIZES THE HOST ACTUALLY HANDS OUT.**
//!
//! ▶ **WASAPI shared mode runs a 10 ms period: 480 frames at 48 kHz, 441 at
//! 44.1 kHz.** Every gate in this crate used to run at 64, 128, 512 or 2 048 —
//! powers of two, every one — and several defects lived exactly in the gap:
//! an oversampler whose rings only lined up when a block filled them, a
//! limiter that took one gain per block, a saturator that normalised by one
//! scale per block, a delay that moved its read head once per block. Each was
//! green at 512 and wrong at 480.
//!
//! ⛔ **The property is that the output does not depend on how the host splits
//! the stream.** The same input rendered one frame at a time, 480 at a time,
//! 441 at a time and 512 at a time must come out the same to a part in a
//! billion. A device that fails it has state that changes at a block boundary,
//! which is heard as a click at the period — and a different click on every
//! machine.
//!
//! ⚠ **It walks the registry**, like the gate suite: every built AUDIO device,
//! so an effect added tomorrow is held to it without anybody remembering.
//! Instruments and note devices are held to their own gates elsewhere.

// ⚠ The crate's own dependencies are not this test binary's. Same stanza as
// `the_gate_suite.rs`.
use freally_library as _;
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_tune as _;
use wavelyne_wavetable as _;

use wavelyne_dsp::device::{Domain, Status};
use wavelyne_dsp::registry;
use wavelyne_dsp::testing::{
    block_size_deviation, host_signal, in_parallel, render, render_stereo, GATE_RATE, HOST_BLOCKS,
};

/// Every built audio effect, from the registry.
fn effects() -> Vec<&'static str> {
    registry::ALL
        .iter()
        .filter(|spec| spec.status == Status::Built && spec.domain == Domain::Audio)
        .map(|spec| spec.type_id)
        .collect()
}

#[test]
fn no_effect_depends_on_how_the_host_splits_the_stream() {
    let (left, right) = host_signal(36_000);
    let mut failures: Vec<String> = in_parallel(&effects(), |type_id| {
        let worst = block_size_deviation(type_id, &[], &left, &right)?;
        (worst.1 > 1e-9).then(|| {
            format!(
                "{type_id}: {}-frame blocks differed from one frame at a time by {:.3e}",
                worst.0, worst.1
            )
        })
    });
    failures.sort();
    assert!(
        failures.is_empty(),
        "{} effects change with the host's block size:\n{}",
        failures.len(),
        failures.join("\n")
    );
    // ⚠ The presence half: the walk found something to hold.
    assert!(
        effects().len() > 30,
        "only {} effects were walked",
        effects().len()
    );
}

/// ⛔ Every continuous control of `type_id` moved well away from its default,
/// as `(index, value)` pairs — what a saved project hands `build_with`.
fn saved_settings(type_id: &str) -> Vec<(usize, f64)> {
    // ⚠ A helper, not a `#[test]`, so the workspace's `expect_used` holds
    // here: every id handed in came from the roster's own walk.
    let Some(spec) = registry::find(type_id) else {
        panic!("{type_id} is not in the roster");
    };
    spec.params
        .iter()
        .enumerate()
        .filter(|(_, param)| param.choices.is_empty() && param.max > param.min)
        .map(|(index, param)| {
            let span = param.max - param.min;
            let mut value = 0.7f64.mul_add(span, param.min);
            if (value - param.default).abs() < span * 0.1 {
                value = 0.3f64.mul_add(span, param.min);
            }
            (index, value)
        })
        .collect()
}

/// `type_id` built with `params`, as the engine builds one, then either
/// straight to work or after a second of silence and a `reset` — the second is
/// a device whose smoothed controls have certainly arrived.
fn render_after(
    type_id: &str,
    params: &[(usize, f64)],
    warmed: bool,
    left: &[f64],
    right: &[f64],
) -> (Vec<f64>, Vec<f64>) {
    let Some(mut device) = registry::build_with(type_id, params, GATE_RATE, 512) else {
        panic!("{type_id} did not build");
    };
    if warmed {
        let silence = vec![0.0_f64; 48_000];
        let _ = render_stereo(device.as_mut(), &silence, &silence, HOST_BLOCKS[0]);
        device.reset();
    }
    render_stereo(device.as_mut(), left, right, HOST_BLOCKS[0])
}

/// The largest difference between two stereo renders.
fn apart(a: &(Vec<f64>, Vec<f64>), b: &(Vec<f64>, Vec<f64>)) -> f64 {
    a.0.iter()
        .zip(&b.0)
        .chain(a.1.iter().zip(&b.1))
        .fold(0.0_f64, |most, (x, y)| {
            let gap = (x - y).abs();
            if gap.is_nan() {
                f64::INFINITY
            } else {
                most.max(gap)
            }
        })
}

#[test]
fn a_rebuilt_effect_starts_where_it_was_saved_rather_than_gliding_from_its_defaults() {
    // ⛔⛔ **CRD16 — EVERY REBUILD GLIDED FROM THE DEFAULTS.**
    //
    // ▶ `prepare` jumped each smoothed control to its DEFAULT, and only then
    // did the saved values arrive through `set_param` — which glides, as it
    // should for a knob being dragged. So every time the graph was rebuilt,
    // which is every edit, an `Wavelyne Compressor` saved at +12 dB of makeup came back twelve
    // decibels low and climbed, a mix saved at 20 % faded down from 100 %, an
    // output trim swept. `build_with` applies the saved values and then asks
    // the device to settle; this is the gate that every effect does.
    //
    // ⚠ Fresh against warmed: a device that has sat for a second with its
    // settings has certainly arrived at them, and `reset` clears its audio
    // without touching its controls. A device whose reset is not complete at
    // its DEFAULTS cannot be held to this here and is named instead.
    let (left, right) = host_signal(14_400);
    let results: Vec<(String, bool)> = in_parallel(&effects(), |type_id| {
        let defaults_fresh = render_after(type_id, &[], false, &left, &right);
        let defaults_warm = render_after(type_id, &[], true, &left, &right);
        if apart(&defaults_fresh, &defaults_warm) > 1e-9 {
            return Some(((*type_id).to_owned(), false));
        }
        let saved = saved_settings(type_id);
        let fresh = render_after(type_id, &saved, false, &left, &right);
        let warm = render_after(type_id, &saved, true, &left, &right);
        let gap = apart(&fresh, &warm);
        (gap > 1e-9).then(|| {
            (
                format!("{type_id}: a rebuilt device glided — {gap:.3e} from one that had arrived"),
                true,
            )
        })
    });
    let mut glided: Vec<&str> = results
        .iter()
        .filter(|(_, real)| *real)
        .map(|(line, _)| line.as_str())
        .collect();
    glided.sort_unstable();
    let mut untestable: Vec<&str> = results
        .iter()
        .filter(|(_, real)| !*real)
        .map(|(line, _)| line.as_str())
        .collect();
    untestable.sort_unstable();
    assert!(
        glided.is_empty(),
        "{} effects glide from their defaults after a rebuild:\n{}",
        glided.len(),
        glided.join("\n")
    );
    // ⛔ **The presence half, pinned by NAME.** A device whose `reset` is not
    // a fresh device cannot be held to this gate, and each one is listed here,
    // so a new one — or one quietly joining the list — fails rather than
    // being waved through by a head count.
    assert_eq!(
        untestable, RESET_IS_NOT_FRESH,
        "the effects whose reset is not a fresh device changed — each is exempt from this gate"
    );
}

/// ⛔ **The effects whose `reset` is not a fresh device**, so the CRD16 gate
/// cannot compare a rebuilt one against a warmed one. Sorted.
const RESET_IS_NOT_FRESH: &[&str] = &[];

#[test]
fn every_latent_effect_declares_its_latency_at_the_hosts_own_period() {
    // ⛔ Gate 2 at 480 rather than 64 — the declared figure is the measured
    // one at the period the product actually runs.
    for type_id in [
        "limiter",
        "compressor",
        "gate",
        "clipper",
        "tube_saturator",
        "drive",
        "wavefolder",
        "saturator",
        "filter",
        "tape",
        "amp_head",
        "transient_split",
        "resynth",
        "noise_reduction",
        "guitar_amp",
    ] {
        let mut device = registry::build(type_id, GATE_RATE, 512).expect("built");
        if type_id == "filter" {
            // ⚠ **Group delay is not latency.** A resonant low-pass delays an
            // impulse's peak by its own sound; the measurement is made with
            // the filter opened right up, as `Wavelyne Filter`'s own latency test does.
            let spec = device.spec();
            for (id, value) in [
                ("cutoff", 20_000.0),
                ("resonance", 0.0),
                ("lfo_rate", 0.01),
                ("drive", 0.0),
            ] {
                let index = spec.index_of(id).expect("an Edge control");
                device.set_param(index, value);
            }
        }
        let declared = device.latency_samples() as usize;
        let mut input = vec![0.0_f64; 16_384];
        let position = 2_000;
        input[position] = 1.0;
        let output = render(device.as_mut(), &input, HOST_BLOCKS[1]);
        let (peak, _) = output
            .iter()
            .enumerate()
            .skip(position)
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .expect("an output");
        let measured = peak - position;
        // ⚠ `Wavelyne Transient Split` and `Wavelyne Resynth` reshape the spectrum, and the window's own
        // shape can move where the largest sample lands — by up to their hop,
        // a quarter of the 1 024-sample frame, which is what their own unit
        // gate allows. `Wavelyne Noise Reduction` with nothing learned is an identity through its
        // transform, so its impulse comes out whole and on time.
        let tolerance = match type_id {
            "transient_split" | "resynth" => 256,
            _ => 1,
        };
        // ⚠ **`Wavelyne Tape` and `Wavelyne Amp Head` declare the PURE DELAY, and their peak is
        // late by their phase** — a head bump, a gap loss, a transformer
        // roll-off after the oversampler, minimum-phase filters that move an
        // impulse's peak a few samples without delaying anything. Their own
        // gate, `the_oversampled_ones_declare_the_latency_they_have`, holds
        // them to the same rule: never early, and no more than eight late.
        // ⚠ Here at `Wavelyne Amp Head`'s default Gain; at every Gain, and with a ruler
        // that means something for a head driven hard, see
        // `the_amp_head_declares_its_latency_at_every_gain` below.
        // ⚠ The Wavelyne Guitar Amp is the same shape — the oversampler's round trip,
        // then a whole 4×12 of minimum-phase filters — and its cabinet puts the
        // peak twelve samples late, so its allowance is the gate suite's
        // `DELAY_SLACK` of 16. See the same test in `devices::amp`.
        if matches!(type_id, "tape" | "amp_head" | "guitar_amp") {
            let phase = if type_id == "guitar_amp" { 16 } else { 8 };
            assert!(
                measured >= declared && measured - declared <= phase,
                "{type_id} declared {declared} and measured {measured} at 441-frame blocks"
            );
            continue;
        }
        assert!(
            measured.abs_diff(declared) <= tolerance,
            "{type_id} declared {declared} and measured {measured} at 441-frame blocks"
        );
    }
}

/// `amp_head` with its Gain at `gain_db` and everything else at its default,
/// prepared as the engine prepares one.
fn amp_head(gain_db: f64) -> Box<dyn wavelyne_dsp::device::StockDevice> {
    let Some(spec) = registry::find("amp_head") else {
        panic!("furnace is not in the roster");
    };
    let Some(gain) = spec.index_of("gain") else {
        panic!("furnace has no Gain");
    };
    let Some(device) = registry::build_with("amp_head", &[(gain, gain_db)], GATE_RATE, 512) else {
        panic!("furnace did not build");
    };
    device
}

/// Where an impulse of `height` comes out of `device` at the host's period:
/// first past 1 % of its loudest, and its loudest — samples after it went in.
fn impulse_at(device: &mut dyn wavelyne_dsp::device::StockDevice, height: f64) -> (usize, usize) {
    let position = 2_000;
    let mut input = vec![0.0_f64; 16_384];
    input[position] = height;
    let output = render(device, &input, HOST_BLOCKS[1]);
    let loudest = output
        .iter()
        .skip(position)
        .fold(0.0_f64, |most, sample| most.max(sample.abs()));
    let onset = output
        .iter()
        .skip(position)
        .position(|sample| sample.abs() > loudest * 0.01)
        .unwrap_or(0);
    let peak = output
        .iter()
        .skip(position)
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .map_or(0, |(index, _)| index);
    (onset, peak)
}

/// ⛔ **The lag at which `device`'s output lines up best with `input`** —
/// the delay a track needs taking off, whatever the device does to the
/// signal's shape on the way.
fn best_lag(
    device: &mut dyn wavelyne_dsp::device::StockDevice,
    input: &[f64],
    longest: usize,
) -> usize {
    let output = render(device, input, HOST_BLOCKS[1]);
    // ⚠ From a tenth of a second in, so every filter has settled.
    let settled = 4_800..input.len() - longest;
    (0..=longest)
        .map(|lag| {
            let together: f64 = settled.clone().map(|n| output[n + lag] * input[n]).sum();
            (lag, together.abs())
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0, |(lag, _)| lag)
}

#[test]
fn the_amp_head_declares_its_latency_at_every_gain() {
    // ⛔⛔ **TASK-379A — THE GATE ABOVE CHECKED `Wavelyne Amp Head` AT ITS DEFAULT GAIN
    // ONLY**, and the Wavelyne Guitar Amp's measurement found its impulse peaking 16
    // samples after the 56 it declares at 47 dB. Run at every whole decibel of
    // Gain, the gate's own instrument — a full-scale impulse — goes red from
    // 41 dB to 48: a peak at 72.
    //
    // ▶ **And that instrument is the wrong one for a head driven that hard.**
    // A full-scale impulse into 47 dB of gain is 47 dB past the first triode's
    // knee. The oversampler's half-band filters are linear-phase: an impulse
    // comes out of the interpolator as a main lobe with side lobes either side
    // of it, falling away to 100 dB down — and at 47 dB of gain the triode
    // clips every one within 47 dB of the top up to full scale. What leaves the head is a burst spread around the
    // true delay, BOTH ways: its onset 13 samples EARLY (43) and its peak 16
    // late (72), the peak hopping from one lobe to the next as the Gain rises
    // (within eight of 56 up to 40 dB, 72 from 41). That is a clipped
    // filter's ringing, not a delay.
    //
    // ▶ **Nothing in the path is late by an amount that moves with Gain.**
    // Gain scales the signal into the triodes; every filter (the oversampler,
    // the bright cap, the coupling, the stack, the presence, the transformer)
    // is the same at every Gain, and the bends are memoryless but for the
    // averaging's half an oversampled sample, which is the same at every Gain.
    // Measured two ways a delay IS defined for, the head is 57 samples late at
    // every Gain from 0 to 48 dB — one of phase past the 56 declared:
    //
    // - **a small impulse** (−80 dBFS), which no stage clips: what the linear
    //   path does, and the graph's compensation is a linear thing;
    // - **noise at −18 dBFS RMS, cross-correlated** with what comes out: for
    //   Gaussian noise through a bend that has no memory, the correlation IS
    //   the linear part's impulse response, scaled (Bussgang's theorem) — so
    //   its peak is the delay at working level, through a head driven as hard
    //   as it goes.
    //
    // ⚠ The full-scale impulse is kept for what it can prove: its burst
    // straddles the declared figure at every Gain — it starts no later and
    // peaks no earlier — so a delay that DID move with Gain, which would move
    // the whole burst, still fails here.
    const PHASE: usize = 8;
    let mut stream = wavelyne_dsp::rng::stream(379, "test/amp-head-latency");
    let noise: Vec<f64> = (0..48_000).map(|_| 0.125 * stream.gaussian()).collect();
    let results: Vec<String> = in_parallel(&(0..=48_u32).collect::<Vec<_>>(), |step| {
        let gain_db = f64::from(*step);
        let declared = amp_head(gain_db).latency_samples() as usize;
        let (_, small) = impulse_at(amp_head(gain_db).as_mut(), 1e-4);
        let lag = best_lag(amp_head(gain_db).as_mut(), &noise, declared + 64);
        let (onset, peak) = impulse_at(amp_head(gain_db).as_mut(), 1.0);
        let mut wrong = Vec::new();
        if !(declared..=declared + PHASE).contains(&small) {
            wrong.push(format!("a small impulse peaks at {small}"));
        }
        if !(declared..=declared + PHASE).contains(&lag) {
            wrong.push(format!("noise lines up at {lag}"));
        }
        if onset > declared || peak < declared {
            wrong.push(format!("a full-scale impulse spans {onset} to {peak}"));
        }
        (!wrong.is_empty()).then(|| {
            format!(
                "furnace at {step} dB declares {declared}: {}",
                wrong.join(", ")
            )
        })
    });
    assert!(results.is_empty(), "{}", results.join("\n"));
}
