//! ⛔⛔ **EVERY CONTROL IS HEARD, OR SAYS WHY IT IS NOT** — the owner's rule for every release:
//! no control may be dead, unwired, or doing other than it says.
//!
//! ▶ **Found by the amp libraries** (TASK-653, section 5.1): Wavelyne Guitar Amp on Crunch, its
//! Cabinet on Paired, played Handscore's built-in 4×12 and ignored the cabinet's Mic Type, Mic
//! Position, Mic Distance and Room Blend — and the panel left all four live. Room Blend at 10 and
//! at 50 rendered the same. Nothing caught it, because every test of those controls ran them
//! where they worked.
//!
//! ## What is walked
//!
//! Each device in [`WALKS`], at each of its STATES — its defaults, and every mode, model or
//! cabinet that changes which of its controls work. At each state every control is moved
//! through its other values (up to [`ALTERNATIVES`] of a selector's choices, both ends of a
//! knob), and a control passes when one of these holds:
//!
//! - **it is heard**: moving it changes the sound on either side, or what the device reports
//!   (its readings, its latency, its curve, or which of its controls are idle) — and the device
//!   does not report it idle;
//! - **it says why not**: it changes none of that and [`StockDevice::idle`] gives its reason,
//!   which the panel draws it disabled with;
//! - **it waits behind its own switch**: it changes none of that, and a [`WAKES`] row names the
//!   switch it waits behind — a section's Off/On, a choice whose first is Off, or an amount at
//!   nothing — which is at that position NOW; and with the switch on, it is heard. ⚠ A row whose
//!   switch is not off excuses nothing: a control another choice silences must say so;
//! - **it is a trigger proven elsewhere**: a row of [`PROVEN`] names the test that hears it.
//!
//! And a control the device reports idle must change nothing at all.
//!
//! ## ⚠ The amp line and the Doubler, not yet the whole roster
//!
//! Each device's WAKES rows are a statement of its design, written by reading it: which switch
//! each control waits behind. The roster's other devices have none yet. What extending this to
//! them takes is in `census_of_controls_heard_at_no_setting` (a measurement to read, `--ignored
//! --nocapture`), which walks every built audio effect at its defaults and lists, per device, the
//! controls that change nothing there and the switch (if any) that wakes each.

// ⚠ The crate's own dependencies are not this test binary's. `-W unused-crate-dependencies` is
// on workspace-wide, so the ones a gate has no use for are named rather than the lint weakened.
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

use wavelyne_dsp::device::{DeviceSpec, Domain, Idle, ParamSpec, Status, StockDevice, READINGS};
use wavelyne_dsp::registry;
use wavelyne_dsp::testing::{in_parallel, render_stereo, GATE_RATE};

/// Half a second at the gate rate: long enough for a 20 ms echo, a tuner's window and a gate's
/// release, short enough to walk a device's every control at every state.
const FRAMES: usize = 24_000;

/// The host block every state is rendered in.
const BLOCK: usize = 480;

/// ⛔ **How much a render must move to be heard**: −180 dBFS. A control that moves the sound
/// by less is dead in every way a producer could tell.
const HEARD: f64 = 1e-9;

/// The most of a selector's other choices tried, spread across its list.
const ALTERNATIVES: usize = 8;

/// Where the curve is read, to see whether a control moved it.
const CURVE_AT: [f64; 8] = [
    40.0, 100.0, 250.0, 600.0, 1_500.0, 4_000.0, 10_000.0, 16_000.0,
];

/// A device and the states it is walked at: each a name and its settings by control id.
struct Walk {
    type_id: &'static str,
    states: &'static [(&'static str, &'static [(&'static str, f64)])],
}

/// ⛔ **The devices this gate holds**, each at its defaults and at every mode, model or cabinet
/// that changes which of its controls work.
const WALKS: &[Walk] = &[
    Walk {
        type_id: "guitar_amp",
        states: &[
            ("its defaults: Crunch, Paired", &[]),
            ("High Gain, Paired", &[("model", 1.0)]),
            ("a head through its paired cabinet", &[("model", 8.0)]),
            ("Crunch with No Cabinet", &[("cabinet", 1.0)]),
            ("Crunch through a chosen cabinet", &[("cabinet", 12.0)]),
            ("the wah on its pedal", &[("wah", 1.0)]),
            ("the automatic wah", &[("wah", 2.0)]),
        ],
    },
    Walk {
        type_id: "amp_head",
        states: &[("the Classic Head", &[]), ("a model", &[("model", 8.0)])],
    },
    Walk {
        type_id: "cabinet",
        states: &[
            ("its own Custom box, closed", &[]),
            ("its own Custom box, ported", &[("enclosure", 2.0)]),
            ("a chosen cabinet", &[("cabinet", 12.0)]),
            ("two microphones", &[("mic2", 3.0)]),
        ],
    },
    Walk {
        type_id: "doubler",
        states: &[
            ("Seeded", &[]),
            ("Voices", &[("mode", 1.0)]),
            ("Voices in Mono", &[("mode", 1.0), ("stereo_mode", 0.0)]),
        ],
    },
];

/// ⛔ **A control that waits behind its own section's switch**: `by` turns the section on (each
/// must be at its off position in the state for the row to excuse anything), `and` puts the
/// signal where the control works, and `why` says so.
struct Wake {
    type_id: &'static str,
    control: &'static str,
    by: &'static [(&'static str, f64)],
    and: &'static [(&'static str, f64)],
    why: &'static str,
}

const fn wake(
    type_id: &'static str,
    control: &'static str,
    by: &'static [(&'static str, f64)],
    and: &'static [(&'static str, f64)],
    why: &'static str,
) -> Wake {
    Wake {
        type_id,
        control,
        by,
        and,
        why,
    }
}

/// ⛔⛔ **The switch each parked control waits behind.** Read from each device's code, one row
/// per control; a control with none must be heard or idle wherever it is walked.
const WAKES: &[Wake] = &[
    // ── Wavelyne Guitar Amp ──────────────────────────────────────────────────────────────
    wake(
        "guitar_amp",
        "tremolo_rate",
        &[("tremolo_depth", 80.0)],
        &[],
        "a tremolo of no depth has no rate",
    ),
    wake(
        "guitar_amp",
        "mains",
        &[("ripple", 100.0)],
        &[],
        "with no ripple there is no mains hum to tune",
    ),
    wake(
        "guitar_amp",
        "gate_threshold",
        &[("noise_gate", 1.0)],
        &[],
        "the gate's own switch",
    ),
    wake(
        "guitar_amp",
        "tuning",
        &[("tuner", 1.0)],
        &[],
        "the tuner's switch",
    ),
    wake(
        "guitar_amp",
        "reference_pitch",
        &[("tuner", 1.0)],
        &[],
        "the tuner's switch",
    ),
    wake(
        "guitar_amp",
        "tuner_transpose",
        &[("tuner", 1.0)],
        &[],
        "the tuner's switch",
    ),
    wake(
        "guitar_amp",
        "reference_tone",
        &[("tuner", 1.0)],
        &[],
        "the tuner's switch",
    ),
    wake(
        "guitar_amp",
        "compression",
        &[("compressor", 1.0)],
        &[],
        "the compressor pedal",
    ),
    wake(
        "guitar_amp",
        "compressor_level",
        &[("compressor", 1.0)],
        &[],
        "the compressor pedal",
    ),
    wake(
        "guitar_amp",
        "wah_pedal",
        &[("wah", 1.0)],
        &[],
        "the wah's Off",
    ),
    wake(
        "guitar_amp",
        "wah_sensitivity",
        &[("wah", 2.0)],
        &[],
        "the wah's Off",
    ),
    wake(
        "guitar_amp",
        "octave_mix",
        &[("octave", 1.0)],
        &[],
        "the octave pedal's Off",
    ),
    wake(
        "guitar_amp",
        "boost_level",
        &[("boost", 1.0)],
        &[],
        "the boost's Off",
    ),
    wake(
        "guitar_amp",
        "drive_type",
        &[("drive_pedal", 1.0)],
        &[],
        "the drive pedal",
    ),
    wake(
        "guitar_amp",
        "drive",
        &[("drive_pedal", 1.0)],
        &[],
        "the drive pedal",
    ),
    wake(
        "guitar_amp",
        "drive_tone",
        &[("drive_pedal", 1.0)],
        &[],
        "the drive pedal",
    ),
    wake(
        "guitar_amp",
        "drive_level",
        &[("drive_pedal", 1.0)],
        &[],
        "the drive pedal",
    ),
    wake(
        "guitar_amp",
        "fuzz_type",
        &[("fuzz_pedal", 1.0)],
        &[],
        "the fuzz pedal",
    ),
    wake(
        "guitar_amp",
        "fuzz",
        &[("fuzz_pedal", 1.0)],
        &[],
        "the fuzz pedal",
    ),
    wake(
        "guitar_amp",
        "fuzz_tone",
        &[("fuzz_pedal", 1.0)],
        &[],
        "the fuzz pedal",
    ),
    wake(
        "guitar_amp",
        "fuzz_level",
        &[("fuzz_pedal", 1.0)],
        &[],
        "the fuzz pedal",
    ),
    // ⚠ The pedal's own switch, the other way round: a flat EQ is the sound untouched, so the
    // pedal is heard once one of its bands moves.
    wake(
        "guitar_amp",
        "eq_pedal",
        &[],
        &[("eq_800", 6.0)],
        "a flat EQ pedal is the sound untouched until a band moves",
    ),
    wake(
        "guitar_amp",
        "eq_100",
        &[("eq_pedal", 1.0)],
        &[],
        "the graphic EQ pedal",
    ),
    wake(
        "guitar_amp",
        "eq_200",
        &[("eq_pedal", 1.0)],
        &[],
        "the graphic EQ pedal",
    ),
    wake(
        "guitar_amp",
        "eq_400",
        &[("eq_pedal", 1.0)],
        &[],
        "the graphic EQ pedal",
    ),
    wake(
        "guitar_amp",
        "eq_800",
        &[("eq_pedal", 1.0)],
        &[],
        "the graphic EQ pedal",
    ),
    wake(
        "guitar_amp",
        "eq_1600",
        &[("eq_pedal", 1.0)],
        &[],
        "the graphic EQ pedal",
    ),
    wake(
        "guitar_amp",
        "eq_3200",
        &[("eq_pedal", 1.0)],
        &[],
        "the graphic EQ pedal",
    ),
    wake(
        "guitar_amp",
        "eq_6400",
        &[("eq_pedal", 1.0)],
        &[],
        "the graphic EQ pedal",
    ),
    wake(
        "guitar_amp",
        "chorus_rate",
        &[("chorus_pedal", 1.0)],
        &[],
        "the chorus pedal",
    ),
    wake(
        "guitar_amp",
        "chorus_depth",
        &[("chorus_pedal", 1.0)],
        &[],
        "the chorus pedal",
    ),
    wake(
        "guitar_amp",
        "chorus_mix",
        &[("chorus_pedal", 1.0)],
        &[],
        "the chorus pedal",
    ),
    wake(
        "guitar_amp",
        "doubler_width",
        &[("doubler", 1.0)],
        &[],
        "the doubler's switch",
    ),
    wake(
        "guitar_amp",
        "doubler_mix",
        &[("doubler", 1.0)],
        &[],
        "the doubler's switch",
    ),
    wake(
        "guitar_amp",
        "delay_time",
        &[("delay_pedal", 1.0)],
        &[],
        "the delay pedal",
    ),
    wake(
        "guitar_amp",
        "delay_feedback",
        &[("delay_pedal", 1.0)],
        &[("delay_time", 40.0)],
        "the delay pedal; its echoes inside the half second",
    ),
    wake(
        "guitar_amp",
        "delay_mix",
        &[("delay_pedal", 1.0)],
        &[("delay_time", 40.0)],
        "the delay pedal; its echoes inside the half second",
    ),
    wake(
        "guitar_amp",
        "reverb_decay",
        &[("reverb_pedal", 1.0)],
        &[],
        "the spring's switch",
    ),
    wake(
        "guitar_amp",
        "reverb_mix",
        &[("reverb_pedal", 1.0)],
        &[],
        "the spring's switch",
    ),
    wake(
        "guitar_amp",
        "sidechain",
        &[("compressor", 1.0)],
        &[],
        "it keys the compressor or the wah, both off",
    ),
    wake(
        "guitar_amp",
        "limiter",
        &[],
        &[("output", 24.0)],
        "it holds a ceiling the amp at 0 dB never reaches",
    ),
    // ── Wavelyne Amp Head ────────────────────────────────────────────────────────────────
    wake(
        "amp_head",
        "mains",
        &[("ripple", 100.0)],
        &[],
        "with no ripple there is no mains hum to tune",
    ),
    wake(
        "amp_head",
        "tremolo_rate",
        &[("tremolo_depth", 80.0)],
        &[],
        "a tremolo of no depth has no rate",
    ),
    // ── Wavelyne Cabinet ─────────────────────────────────────────────────────────────────
    wake(
        "cabinet",
        "mic_solo",
        &[("mic2", 3.0)],
        &[],
        "soloing the only microphone changes nothing",
    ),
    // ── Wavelyne Doubler ─────────────────────────────────────────────────────────────────
    wake(
        "doubler",
        "low_shelf_frequency",
        &[("low_shelf_gain", 6.0)],
        &[],
        "a shelf of nothing has no corner",
    ),
    wake(
        "doubler",
        "high_shelf_frequency",
        &[("high_shelf_gain", 6.0)],
        &[],
        "a shelf of nothing has no corner",
    ),
];

/// ⛔ **Triggers a half-second render from rest cannot hear**, each with the test that does.
const PROVEN: &[(&str, &str, &str)] = &[(
    "doubler",
    "mod_reset",
    "its rise restarts the voices' modulators mid-play: `mod_reset_restarts_every_modulator_in_step`",
)];

/// Settings by control id, owned — a generated row's `by` and `and`.
type Owned = Vec<(String, f64)>;

/// A generated [`Wake`]: the device, the control, what turns its section on and what puts the
/// signal where it works.
type GeneratedWake = (String, String, Owned, Owned);

/// One state of one walk: the walk, the state's name and its settings.
type Unit<'a> = (&'a Walk, &'a str, &'a [(&'a str, f64)]);

/// The rows for the Cabinet's extra microphones and the Doubler's voices, built rather than
/// typed seven and four times over.
fn generated_wakes() -> Vec<GeneratedWake> {
    let mut rows = Vec::new();
    for mic in 2..=8 {
        for leaf in [
            "cabinet", "position", "distance", "level", "pan", "delay", "polarity", "solo",
        ] {
            rows.push((
                "cabinet".to_owned(),
                format!("mic{mic}_{leaf}"),
                vec![(format!("mic{mic}"), 3.0)],
                Vec::new(),
            ));
        }
    }
    for voice in 1..=4 {
        for leaf in [
            "gain",
            "pan",
            "delay",
            "detune",
            "mod_depth",
            "feedback",
            "octave",
        ] {
            rows.push((
                "doubler".to_owned(),
                format!("voice{voice}_{leaf}"),
                vec![(format!("voice{voice}"), 1.0)],
                Vec::new(),
            ));
        }
        rows.push((
            "doubler".to_owned(),
            format!("voice{voice}_mod_rate"),
            vec![(format!("voice{voice}_mod_depth"), 100.0)],
            vec![(format!("voice{voice}"), 1.0)],
        ));
        rows.push((
            "doubler".to_owned(),
            format!("voice{voice}_feedback_cut"),
            vec![(format!("voice{voice}_feedback"), 60.0)],
            vec![(format!("voice{voice}"), 1.0)],
        ));
    }
    rows
}

/// ⛔ **The signal**: two plucks of A2 and its octave a quarter-second apart, dying away — so a
/// gate, a compressor, a wah and a tuner each have something to find — and the right side the
/// left at half its level, so Input Channel and every balance have two sides to tell apart.
fn signal() -> (Vec<f64>, Vec<f64>) {
    #[allow(clippy::cast_precision_loss)]
    let left: Vec<f64> = (0..FRAMES)
        .map(|n| {
            let since = (n % (FRAMES / 2)) as f64 / GATE_RATE;
            let t = n as f64 / GATE_RATE;
            let tone = 0.18 * (core::f64::consts::TAU * 110.0 * t).sin()
                + 0.07 * (core::f64::consts::TAU * 220.0 * t).sin();
            tone * (-since / 0.1).exp()
        })
        .collect();
    let right = left.iter().map(|v| v * 0.5).collect();
    (left, right)
}

/// Everything a control could change: the sound and what the device reports.
struct Heard {
    left: Vec<f64>,
    right: Vec<f64>,
    readings: Option<[f32; READINGS]>,
    latency: u32,
    curve: Vec<Option<f64>>,
    idle: Vec<Option<Idle>>,
}

/// `type_id` built and set to `settings`, settled as a recalled project is.
fn built(type_id: &str, settings: &[(usize, f64)]) -> Box<dyn StockDevice> {
    let Some(device) = registry::build_with(type_id, settings, GATE_RATE, BLOCK) else {
        panic!("{type_id} did not build");
    };
    device
}

/// What `type_id` at `settings` does with [`signal`].
fn hear(type_id: &str, settings: &[(usize, f64)], input: &(Vec<f64>, Vec<f64>)) -> Heard {
    let mut device = built(type_id, settings);
    let count = device.spec().params.len();
    let idle = (0..count).map(|index| device.idle(index)).collect();
    let (left, right) = render_stereo(device.as_mut(), &input.0, &input.1, BLOCK);
    let mut out = [0.0_f32; READINGS];
    let readings = device.readings(&mut out).then_some(out);
    let latency = device.latency_samples();
    let curve = CURVE_AT.iter().map(|hz| device.curve_db_at(*hz)).collect();
    Heard {
        left,
        right,
        readings,
        latency,
        curve,
        idle,
    }
}

/// How far apart two renders are, and whether anything the device reports moved.
fn apart(a: &Heard, b: &Heard) -> (f64, Option<&'static str>) {
    let sound = a
        .left
        .iter()
        .zip(&b.left)
        .chain(a.right.iter().zip(&b.right))
        .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()));
    let reported = if a.readings != b.readings {
        Some("its readings")
    } else if a.latency != b.latency {
        Some("its latency")
    } else if a.curve.iter().zip(&b.curve).any(|(x, y)| match (x, y) {
        (Some(x), Some(y)) => (x - y).abs() > 1e-9,
        (None, None) => false,
        _ => true,
    }) {
        Some("its curve")
    } else if a.idle != b.idle {
        Some("which controls are idle")
    } else {
        None
    };
    (sound, reported)
}

/// The values `param` is moved to from `now`: other choices spread across the list, or both
/// ends of a knob.
#[allow(clippy::cast_precision_loss)]
fn alternatives(param: &ParamSpec, now: f64) -> Vec<f64> {
    if param.choices.is_empty() {
        return [param.min, param.max]
            .into_iter()
            .filter(|value| (value - now).abs() > 1e-9)
            .collect();
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let current = now.round() as usize;
    let others: Vec<usize> = (0..param.choices.len())
        .filter(|choice| *choice != current)
        .collect();
    let step = others.len().div_ceil(ALTERNATIVES).max(1);
    others
        .iter()
        .step_by(step)
        .chain(others.last())
        .map(|choice| *choice as f64)
        .collect()
}

/// `id`'s index on `spec`, or a failure naming it.
fn index(spec: &DeviceSpec, id: &str) -> usize {
    spec.index_of(id)
        .unwrap_or_else(|| panic!("{} has no control `{id}`", spec.type_id))
}

/// Whether `index` sits at its off position in `settings` (a choice whose first is Off, at
/// it; an amount at nothing or at its bottom).
fn is_off(spec: &DeviceSpec, settings: &[(usize, f64)], at: usize) -> bool {
    let param = &spec.params[at];
    let value = settings
        .iter()
        .rev()
        .find(|(i, _)| *i == at)
        .map_or(param.default, |(_, v)| *v);
    if param.choices.is_empty() {
        value.abs() < 1e-9 || (value - param.min).abs() < 1e-9
    } else {
        param.choices.first() == Some(&"Off") && value.round() == 0.0
    }
}

/// Settings by index from settings by id.
fn by_index(spec: &DeviceSpec, settings: &[(&str, f64)]) -> Vec<(usize, f64)> {
    settings
        .iter()
        .map(|(id, value)| (index(spec, id), *value))
        .collect()
}

/// Whether moving `at` from where `settings` leave it is heard there, and how.
fn heard_at(
    spec: &DeviceSpec,
    settings: &[(usize, f64)],
    at: usize,
    input: &(Vec<f64>, Vec<f64>),
    base: Option<&Heard>,
) -> Option<String> {
    let fresh;
    let base = if let Some(base) = base {
        base
    } else {
        fresh = hear(spec.type_id, settings, input);
        &fresh
    };
    let now = settings
        .iter()
        .rev()
        .find(|(i, _)| *i == at)
        .map_or(spec.params[at].default, |(_, v)| *v);
    for value in alternatives(&spec.params[at], now) {
        let mut moved = settings.to_vec();
        moved.push((at, value));
        let (sound, reported) = apart(&hear(spec.type_id, &moved, input), base);
        if sound > HEARD {
            return Some(format!("the sound by {sound:.2e} at {value}"));
        }
        if let Some(what) = reported {
            return Some(format!("{what} at {value}"));
        }
    }
    None
}

/// ⛔ Every failure at one state of one device.
fn walk_state(
    walk: &Walk,
    state: &str,
    settings: &[(&str, f64)],
    input: &(Vec<f64>, Vec<f64>),
) -> Vec<String> {
    let Some(spec) = registry::find(walk.type_id) else {
        panic!("{} is not in the roster", walk.type_id);
    };
    let settings = by_index(spec, settings);
    let base = hear(walk.type_id, &settings, input);
    let generated = generated_wakes();
    let mut failures = Vec::new();
    for (at, param) in spec.params.iter().enumerate() {
        // ⛔ A retired control is on no panel and heard nowhere, by design: its own test
        // (`a_retired_control_changes_nothing.rs`) holds that it changes nothing.
        if param.retired {
            continue;
        }
        let id = param.id;
        let idle = base.idle[at];
        let heard = heard_at(spec, &settings, at, input, Some(&base));
        match (heard, idle) {
            (Some(how), Some(reason)) => failures.push(format!(
                "{} at {state}: `{id}` is reported idle ({}) but moves {how}",
                walk.type_id, reason.key
            )),
            (Some(_), None) | (None, Some(_)) => {}
            (None, None) => {
                if PROVEN
                    .iter()
                    .any(|(device, control, _)| *device == walk.type_id && *control == id)
                {
                    continue;
                }
                let row = WAKES
                    .iter()
                    .find(|row| row.type_id == walk.type_id && row.control == id)
                    .map(|row| {
                        (
                            by_index(spec, row.by),
                            by_index(spec, row.and),
                            row.why.to_owned(),
                        )
                    })
                    .or_else(|| {
                        generated
                            .iter()
                            .find(|(device, control, _, _)| device == walk.type_id && control == id)
                            .map(|(_, _, by, and)| {
                                let ids = |list: &[(String, f64)]| -> Vec<(usize, f64)> {
                                    list.iter()
                                        .map(|(id, value)| (index(spec, id), *value))
                                        .collect()
                                };
                                (ids(by), ids(and), "its own switch".to_owned())
                            })
                    });
                let Some((by, and, why)) = row else {
                    failures.push(format!(
                        "{} at {state}: `{id}` changes nothing and is not reported idle",
                        walk.type_id
                    ));
                    continue;
                };
                if why.is_empty() || (by.is_empty() && and.is_empty()) {
                    failures.push(format!(
                        "{} at {state}: `{id}` changes nothing and its row names no switch",
                        walk.type_id
                    ));
                    continue;
                }
                if let Some((switch, _)) = by.iter().find(|(s, _)| !is_off(spec, &settings, *s)) {
                    failures.push(format!(
                        "{} at {state}: `{id}` changes nothing, and `{}`, the switch it waits \
                         behind, is already on — another choice silences it, so it must be \
                         reported idle",
                        walk.type_id, spec.params[*switch].id
                    ));
                    continue;
                }
                let mut woken = settings.clone();
                woken.extend(by.iter().chain(&and).copied());
                if heard_at(spec, &woken, at, input, None).is_none() {
                    failures.push(format!(
                        "{} at {state}: `{id}` changes nothing even with its switch on ({why})",
                        walk.type_id
                    ));
                }
            }
        }
    }
    failures
}

#[test]
fn every_control_is_heard_or_says_why_not() {
    let input = signal();
    let units: Vec<Unit<'_>> = WALKS
        .iter()
        .flat_map(|walk| {
            walk.states
                .iter()
                .map(move |(state, settings)| (walk, *state, *settings))
        })
        .collect();
    let mut failures: Vec<String> = in_parallel(&units, |(walk, state, settings)| {
        Some(walk_state(walk, state, settings, &input))
    })
    .into_iter()
    .flatten()
    .collect();
    failures.sort();
    // ⚠ The presence half: a walk over nothing would pass. Every device walked is built and has
    // controls.
    for walk in WALKS {
        let spec = registry::find(walk.type_id).expect("in the roster");
        assert_eq!(spec.status, Status::Built, "{}", walk.type_id);
        assert!(!spec.params.is_empty(), "{}", walk.type_id);
    }
    assert!(
        failures.is_empty(),
        "{} controls are dead somewhere they are walked:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn the_registry_says_what_each_built_device_says() {
    // ⛔ A rack card is never built, so it asks `registry::idle` from the settings alone; the
    // panel asks the device it builds. One answer: at every state walked, for every control.
    for walk in WALKS {
        let spec = registry::find(walk.type_id).expect("in the roster");
        for (state, settings) in walk.states {
            let settings = by_index(spec, settings);
            let device = built(walk.type_id, &settings);
            let mut values = spec.defaults();
            for (at, value) in &settings {
                values[*at] = *value;
            }
            for at in 0..spec.params.len() {
                assert_eq!(
                    registry::idle(walk.type_id, &values, at),
                    device.idle(at),
                    "{} at {state}: `{}`",
                    walk.type_id,
                    spec.params[at].id
                );
            }
        }
    }
    // ⚠ The presence half: at its defaults the Guitar Amp says something is idle, or every
    // assertion above holds of a door that answers nothing.
    let spec = registry::find("guitar_amp").expect("in the roster");
    let mic = index(spec, "mic_type");
    assert!(registry::idle("guitar_amp", &spec.defaults(), mic).is_some());
}

#[test]
fn every_row_names_a_control_its_device_has() {
    // ⚠ A row naming a control that was renamed would excuse nothing and fail nothing.
    for row in WAKES {
        let spec = registry::find(row.type_id).expect("in the roster");
        for (id, _) in std::iter::once(&(row.control, 0.0))
            .chain(row.by)
            .chain(row.and)
        {
            let _ = index(spec, id);
        }
    }
    for (device, control, _, _) in generated_wakes() {
        let _ = index(registry::find(&device).expect("in the roster"), &control);
    }
    for (device, control, _) in PROVEN {
        let _ = index(registry::find(device).expect("in the roster"), control);
    }
    for walk in WALKS {
        let spec = registry::find(walk.type_id).expect("in the roster");
        for (_, settings) in walk.states {
            let _ = by_index(spec, settings);
        }
    }
}

/// ⚠ **What extending the gate to the roster takes**: every built audio effect at its
/// defaults, each control moved through its other values, and the ones that change nothing
/// listed with the Off/On switch (or amount) of the same device that wakes each, if one does.
/// A measurement to read (`-- --ignored --nocapture`), not a gate.
#[test]
#[ignore = "a measurement to read, not a gate"]
fn census_of_controls_heard_at_no_setting() {
    let input = signal();
    let devices: Vec<&'static DeviceSpec> = registry::ALL
        .iter()
        .filter(|spec| spec.status == Status::Built && spec.domain == Domain::Audio)
        .collect();
    let mut lines = in_parallel(&devices, |spec| {
        let base = hear(spec.type_id, &[], &input);
        let silent: Vec<usize> = (0..spec.params.len())
            .filter(|at| {
                base.idle[*at].is_none() && heard_at(spec, &[], *at, &input, Some(&base)).is_none()
            })
            .collect();
        if silent.is_empty() {
            return Some(format!("{}: every control heard", spec.type_id));
        }
        // The switches and amounts at their off position, each tried on alone.
        let switches: Vec<(usize, f64)> = spec
            .params
            .iter()
            .enumerate()
            .filter(|(at, _)| is_off(spec, &[], *at))
            .map(|(at, param)| {
                (
                    at,
                    if param.choices.is_empty() {
                        param.max
                    } else {
                        1.0
                    },
                )
            })
            .collect();
        let mut woken = Vec::new();
        let mut unexplained = Vec::new();
        for at in silent {
            let by = switches
                .iter()
                .filter(|(switch, _)| *switch != at)
                .find(|switch| heard_at(spec, &[**switch], at, &input, None).is_some());
            match by {
                Some((switch, _)) => woken.push(format!(
                    "{} (by {})",
                    spec.params[at].id, spec.params[*switch].id
                )),
                None => unexplained.push(spec.params[at].id.to_owned()),
            }
        }
        Some(format!(
            "{}: {} of {} silent at its defaults — woken by a switch: {}; by none: {}",
            spec.type_id,
            woken.len() + unexplained.len(),
            spec.params.len(),
            if woken.is_empty() {
                "none".to_owned()
            } else {
                woken.join(", ")
            },
            if unexplained.is_empty() {
                "none".to_owned()
            } else {
                unexplained.join(", ")
            }
        ))
    });
    lines.sort();
    for line in &lines {
        println!("CENSUS {line}");
    }
}
