//! ⛔⛔ **PHASE M12'S DEVICES WITHIN THEIR BUDGETS** — TASK-636 (PRD § 7, *The flagship devices
//! (M11–M18)*: each device's CPU at its heaviest setting, no allocation, its latency reported).
//!
//! Every M12 device not already held by its own bench (`the_compressors_within_their_budget.rs`
//! holds Wavelyne Compressor, its Three-Band style and Wavelyne Bus Compressor;
//! `the_limiter_within_its_budget.rs` holds Wavelyne Limiter in every mode) at its heaviest
//! setting: **Wavelyne EQ** at 24 dynamic 96 dB/oct bells (TASK-620's answer: the budget is held
//! at 24 linear-phase dynamic bands) in each phase mode, Program EQ, Channel Strip, Utility,
//! Multiband, De-Esser, Gate, Smart Gate, Transient Shaper and Resonance. Each runs two seconds in
//! 128-frame blocks at 48 kHz on loud, moving, broadband programme (a steady signal would let the
//! dynamics settle and the analysers rest); its time per block is measured and printed.
//!
//! ⛔ The line is the devices' (wave one's): **the mean under a quarter of the block's period and
//! no block over the whole of it** — the second is the one an STFT device meets or misses, because
//! a frame's work lands in the block its hop ends in. ⚠ Each runs [`PASSES`] times, fresh, and each
//! block keeps its least time over the passes — the machine is shared, and what the extra passes
//! take away is the scheduler's.
//!
//! ⛔ **A cheaper default, the best kept** (TASK-620's answer, 2026-11-14): where a device's
//! dearest quality option cannot meet the line without changing its sound, the line holds the
//! device at its heaviest with its quality controls at their defaults (and every cheaper one), and
//! the dearest option is measured and printed beside it ([`Held::Reported`]): today only
//! Wavelyne Multiband's 4x.
//!
//! ⚠ The no-allocation half is `wavelyne-audio`'s `audio_thread.rs` (each device's own paths and
//! the roster sweeps); the latency each declares is printed here and asserted against what it
//! measures by `the_gate_suite`.

#![allow(clippy::expect_used)]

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

use std::time::{Duration, Instant};

use wavelyne_dsp::device::{Block, Context, StockDevice, CHANNELS};
use wavelyne_dsp::registry;
use wavelyne_dsp::testing;

const RATE: f64 = 48_000.0;
const FRAMES: usize = 128;
const BLOCKS: usize = 750;
/// Fresh runs per setting; each block keeps its least time.
const PASSES: usize = 5;
/// Blocks run before the clock: a linear-phase frame at its longest is 256 of them, so the warm-up
/// fills it and every measured block is the steady state.
const WARM: usize = 300;

/// How a case is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    /// To the line.
    Line,
    /// ⛔ Measured and printed, not held: the dearest quality option, kept one click away and
    /// named as costing more (the owner's rule).
    Reported,
}

/// One setting of one device.
struct Case {
    name: &'static str,
    type_id: &'static str,
    set: Vec<(String, f64)>,
    /// Fed an outside key, as a track's side chain feeds it.
    keyed: bool,
    held: Held,
}

/// `set` as owned pairs.
fn pairs(set: &[(&str, f64)]) -> Vec<(String, f64)> {
    set.iter()
        .map(|(id, value)| ((*id).to_owned(), *value))
        .collect()
}

/// The device built with `set` (by id) over its defaults, as the graph builds it.
fn built(type_id: &str, set: &[(String, f64)]) -> Box<dyn StockDevice> {
    let spec = registry::find(type_id).expect("on the roster");
    let saved: Vec<(usize, f64)> = set
        .iter()
        .map(|(id, value)| {
            (
                spec.index_of(id)
                    .unwrap_or_else(|| panic!("{type_id} has no control {id}")),
                *value,
            )
        })
        .collect();
    registry::build_with(type_id, &saved, RATE, FRAMES).expect("it builds")
}

/// A seeded white noise in −1..1 (a 64-bit LCG's top bits), so every pass is the same programme.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        #[allow(clippy::cast_precision_loss)]
        let top = (self.0 >> 11) as f64 / (1_u64 << 53) as f64;
        2.0 * top - 1.0
    }
}

/// ⛔ **Loud, moving, broadband programme**: a decaying low thump every quarter second, a chord,
/// noise swelling and falling over a second (so every dynamic band and every analyser keeps
/// moving), a sibilant burst every 400 ms, a little apart per side; and the key a different
/// rhythm.
fn programme(block: usize, noise: &mut Noise, lanes: &mut [f64], key: &mut [f64]) {
    use core::f64::consts::TAU;
    for n in 0..FRAMES {
        #[allow(clippy::cast_precision_loss)]
        let t = (block * FRAMES + n) as f64 / RATE;
        let hit = (t % 0.25) / 0.06;
        let swell = 0.5 + 0.5 * (TAU * 1.0 * t).sin();
        let ess = if t % 0.4 < 0.08 { 0.25 } else { 0.0 };
        let hiss = noise.next();
        let air = noise.next();
        let x = 0.5 * (TAU * 60.0 * t).sin() * (-hit).exp()
            + 0.12 * (TAU * 330.0 * t).sin()
            + 0.06 * (TAU * 1_250.0 * t).sin()
            + 0.04 * (TAU * 3_200.0 * t).sin()
            + 0.15 * swell * hiss
            + ess * air;
        lanes[n] = x;
        lanes[FRAMES + n] = 0.8f64.mul_add(x, 0.05 * hiss);
        key[n] = 0.7 * (TAU * 55.0 * t).sin() * (-((t % 0.5) / 0.08)).exp() + 0.05 * air;
    }
}

/// Mean and slowest time per block over [`BLOCKS`], each block its least over [`PASSES`] passes,
/// each pass a fresh device warmed for [`WARM`] blocks first; and its latency.
fn timed(case: &Case) -> (Duration, Duration, u32) {
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut key = vec![0.0_f64; FRAMES];
    let mut least = vec![Duration::MAX; BLOCKS];
    let mut latency = 0;
    for _ in 0..PASSES {
        let mut device = built(case.type_id, &case.set);
        latency = device.latency_samples();
        let mut noise = Noise(0x5eed_0636);
        for block in 0..WARM + BLOCKS {
            programme(block, &mut noise, &mut lanes, &mut key);
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = Block {
                lanes: [head, rest],
                notes: &[],
                context: Context {
                    sample_rate: RATE,
                    rolling: true,
                    ..Context::default()
                },
            };
            let started = Instant::now();
            if case.keyed {
                device.process_keyed(&mut frame, [&key[..], &key[..]]);
            } else {
                device.process(&mut frame);
            }
            let took = started.elapsed();
            if block >= WARM {
                least[block - WARM] = least[block - WARM].min(took);
            }
        }
    }
    let total: Duration = least.iter().sum();
    let slowest = least.iter().copied().max().unwrap_or_default();
    (total / u32::try_from(BLOCKS).unwrap_or(1), slowest, latency)
}

/// ⛔ Measures every case, prints each, and holds the [`Held::Line`] ones to the line.
fn hold(cases: &[Case]) {
    #[allow(clippy::cast_precision_loss)]
    let period = Duration::from_secs_f64(FRAMES as f64 / RATE);
    let mut report = Vec::new();
    let mut failures = Vec::new();
    for case in cases {
        let (mean, slowest, latency) = timed(case);
        let share = mean.as_secs_f64() / period.as_secs_f64() * 100.0;
        let worst = slowest.as_secs_f64() / period.as_secs_f64() * 100.0;
        let held = match case.held {
            Held::Line => "held to the line",
            Held::Reported => "reported (the dearest option, kept)",
        };
        report.push(format!(
            "{}: mean {:.1} µs ({share:.2} % of a 128-frame block), slowest {:.1} µs \
             ({worst:.1} %), latency {latency} samples — {held}",
            case.name,
            mean.as_secs_f64() * 1e6,
            slowest.as_secs_f64() * 1e6,
        ));
        if case.held == Held::Line {
            if mean >= testing::budget_line(period / 4, period) {
                failures.push(format!(
                    "{} is over {}",
                    case.name,
                    testing::budget_words("a quarter of the block")
                ));
            }
            if testing::a_slow_block_fails() && slowest >= period {
                failures.push(format!("{} had a block over its period", case.name));
            }
        }
    }
    println!("{}", report.join("\n"));
    assert!(
        failures.is_empty(),
        "⛔ {}:\n{}",
        failures.join("; "),
        report.join("\n")
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne EQ
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **Wavelyne EQ's 24 bands, every one a dynamic 96 dB/oct bell** spread 400 Hz–16 kHz (so
/// every design is the matched one), each band listening wide on both channels, always over its
/// threshold and moving, with `globals` over them.
fn eq_bands(globals: &[(&str, f64)]) -> Vec<(String, f64)> {
    let mut set = Vec::new();
    for n in 1..=24 {
        #[allow(clippy::cast_precision_loss)]
        let freq = 400.0 * 40.0_f64.powf((n - 1) as f64 / 23.0);
        for (id, value) in [
            ("on", 1.0),
            ("shape", 2.0),
            ("freq", freq),
            ("gain", 6.0),
            ("q", 2.0),
            ("slope", 96.0),
            ("place", 0.0),
            ("dynamics", 1.0),
            ("threshold", -60.0),
            ("range", -18.0),
            ("ratio", 8.0),
            ("attack", 5.0),
            ("release", 80.0),
            ("auto_threshold", 0.0),
            ("key", 0.0),
            ("detector", 2.0),
        ] {
            set.push((format!("{id}{n}"), value));
        }
    }
    set.extend(pairs(globals));
    set
}

/// Wavelyne EQ's globals at their dearest, beside the phase mode.
const EQ_GLOBALS: &[(&str, f64)] = &[
    ("bell_q", 1.0),
    ("auto_release", 1.0),
    ("auto_gain", 1.0),
    ("output", -3.0),
    ("output_pan", 30.0),
    ("pan_mode", 1.0),
    ("polarity", 1.0),
    ("character", 2.0),
    ("mix", 80.0),
];

/// The globals with `more` after them.
fn eq_globals(more: &[(&'static str, f64)]) -> Vec<(&'static str, f64)> {
    let mut all: Vec<(&'static str, f64)> = EQ_GLOBALS.to_vec();
    all.extend_from_slice(more);
    all
}

/// The EQ's cases: each phase mode at 24 dynamic bands, and linear phase at each resolution.
///
/// ⚠ Each held at its TRUE heaviest (2026-11-15, two rounds back to back on the P-cores): in zero
/// latency and analog match every band a band-pass (sixteen sections) with Delta listening,
/// ×3.0–3.2 the 24 bells; in linear phase Delta with band 24 spectral and keyed, ×1.75–1.83.
fn eq_cases() -> Vec<Case> {
    let case = |name: &'static str, more: &[(&'static str, f64)], held: Held| Case {
        name,
        type_id: "eq",
        set: eq_bands(&eq_globals(more)),
        keyed: false,
        held,
    };
    let band_passes = |name: &'static str, phase: f64| {
        let mut set = eq_bands(&eq_globals(&[("phase_mode", phase), ("delta", 1.0)]));
        for n in 1..=24 {
            set.push((format!("shape{n}"), 6.0));
        }
        Case {
            name,
            type_id: "eq",
            set,
            keyed: false,
            held: Held::Line,
        }
    };
    let linear = |name: &'static str, resolution: f64| {
        let mut set = eq_bands(&eq_globals(&[
            ("phase_mode", 2.0),
            ("resolution", resolution),
            ("delta", 1.0),
        ]));
        set.push(("dynamics24".to_owned(), 2.0));
        set.push(("key24".to_owned(), 1.0));
        Case {
            name,
            type_id: "eq",
            set,
            keyed: true,
            held: Held::Line,
        }
    };
    vec![
        band_passes(
            "Wavelyne EQ, 24 dynamic band-passes, zero latency, Delta",
            0.0,
        ),
        band_passes(
            "Wavelyne EQ, 24 dynamic band-passes, analog match, Delta",
            1.0,
        ),
        linear(
            "Wavelyne EQ, 24 dynamic bells, linear phase, Medium (the default resolution), Delta, \
             band 24 spectral and keyed",
            1.0,
        ),
        linear(
            "Wavelyne EQ, 24 dynamic bells, linear phase, High, Delta, band 24 spectral and keyed",
            2.0,
        ),
        linear(
            "Wavelyne EQ, 24 dynamic bells, linear phase, Very high, Delta, band 24 spectral and \
             keyed",
            3.0,
        ),
        case(
            "Wavelyne EQ, 24 dynamic bells, linear phase, Maximum",
            &[("phase_mode", 2.0), ("resolution", 4.0)],
            Held::Line,
        ),
        case(
            "Wavelyne EQ, 24 dynamic bells, linear phase, Maximum, Delta",
            &[("phase_mode", 2.0), ("resolution", 4.0), ("delta", 1.0)],
            Held::Line,
        ),
    ]
}

/// ⛔⛔ **TASK-636: Wavelyne EQ at 24 linear-phase dynamic bands**, and in every other phase mode.
#[test]
fn wavelyne_eq_runs_within_its_budget_at_24_dynamic_bands() {
    hold(&eq_cases());
}

/// ⛔ Wavelyne EQ's spectral bands: 24 of them, in zero latency (their own frames) and in linear
/// phase at Maximum (riding its frames).
#[test]
fn wavelyne_eq_runs_within_its_budget_at_24_spectral_bands() {
    // ⚠ Zero latency held with Delta: ×1.49 the plain 24, two rounds on the P-cores (2026-11-15);
    // in linear phase Delta reads no heavier.
    let spectral = |phase: f64, resolution: f64, delta: f64| {
        let mut set = eq_bands(&eq_globals(&[
            ("phase_mode", phase),
            ("resolution", resolution),
            ("delta", delta),
        ]));
        for n in 1..=24 {
            set.push((format!("dynamics{n}"), 2.0));
        }
        set
    };
    hold(&[
        Case {
            name: "Wavelyne EQ, 24 spectral bells, zero latency, Delta",
            type_id: "eq",
            set: spectral(0.0, 1.0, 1.0),
            keyed: false,
            held: Held::Line,
        },
        Case {
            name: "Wavelyne EQ, 24 spectral bells, linear phase, Maximum",
            type_id: "eq",
            set: spectral(2.0, 4.0, 0.0),
            keyed: false,
            held: Held::Line,
        },
    ]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Program EQ, Channel Strip, Utility
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **Wavelyne Program EQ** at its heaviest: every section in, the make-up stage driven (the
/// Transistor colour, and the Tube's added sections beside it), the hum, the boost's saturation,
/// mid and side apart.
#[test]
fn wavelyne_program_eq_runs_within_its_budget_at_its_heaviest() {
    let every: &[(&str, f64)] = &[
        ("eq_in", 1.0),
        ("low_boost", 6.0),
        ("low_cut", 6.0),
        ("high_boost", 6.0),
        ("high_cut", 6.0),
        ("low_peak", 5.0),
        ("dip", 5.0),
        ("high_peak", 5.0),
        ("tone_low", 6.0),
        ("tone_low_phase", 1.0),
        ("tone_mid", 6.0),
        ("tone_high", 6.0),
        ("air", 6.0),
        ("tilt", 3.0),
        ("high_pass", 40.0),
        ("high_pass_slope", 1.0),
        ("low_pass", 18_000.0),
        ("drive", 12.0),
        ("hum", 1.0),
        ("boost_saturation", 1.0),
        ("mid_side", 1.0),
        ("output", -3.0),
    ];
    let with_stage = |stage: f64| {
        let mut set = pairs(every);
        set.push(("stage".to_owned(), stage));
        set
    };
    hold(&[
        Case {
            name: "Wavelyne Program EQ (every section, Transistor stage driven, hum, M/S)",
            type_id: "program_eq",
            set: with_stage(2.0),
            keyed: false,
            held: Held::Line,
        },
        Case {
            name: "Wavelyne Program EQ (every section, Tube stage driven, hum, M/S)",
            type_id: "program_eq",
            set: with_stage(1.0),
            keyed: false,
            held: Held::Line,
        },
    ]);
}

/// ⛔ **Wavelyne Channel Strip** at its heaviest: the ten-band graphic family, both filters at
/// 24 dB/oct, the compressor and the gate with every key filter, both dynamic bands, the odd
/// saturation and the console with its hiss and crosstalk.
#[test]
fn wavelyne_channel_strip_runs_within_its_budget_at_its_heaviest() {
    let set: &[(&str, f64)] = &[
        ("eq_family", 7.0),
        ("graphic_31", 6.0),
        ("graphic_63", 6.0),
        ("graphic_125", 6.0),
        ("graphic_250", 6.0),
        ("graphic_500", 6.0),
        ("graphic_1k", 6.0),
        ("graphic_2k", 6.0),
        ("graphic_4k", 6.0),
        ("graphic_8k", 6.0),
        ("graphic_16k", 6.0),
        ("eq_channels", 0.0),
        ("high_pass", 80.0),
        ("hp_slope", 3.0),
        ("low_pass", 12_000.0),
        ("lp_slope", 3.0),
        ("comp_on", 1.0),
        ("comp_character", 1.0),
        ("comp_threshold", -50.0),
        ("comp_ratio", 20.0),
        ("comp_attack_mode", 1.0),
        ("comp_release_mode", 1.0),
        ("comp_key_hp", 100.0),
        ("comp_key_shelf", 6.0),
        ("comp_key_bell", 6.0),
        ("gate_on", 1.0),
        ("gate_key_hp", 100.0),
        ("gate_key_lp", 8_000.0),
        ("dyn_stereo", 2.0),
        ("dyn1_on", 1.0),
        ("dyn2_on", 1.0),
        ("dyn1_threshold", -48.0),
        ("dyn2_threshold", -48.0),
        ("sat_amount", 50.0),
        ("sat_character", 0.0),
        ("console", 1.0),
        ("drive", 6.0),
        ("hiss", 1.0),
        ("crosstalk", 1.0),
    ];
    hold(&[Case {
        name: "Wavelyne Channel Strip (graphic EQ, both filters, compressor, gate, two dynamic \
               bands, saturation, console)",
        type_id: "channel_strip",
        set: pairs(set),
        keyed: false,
        held: Held::Line,
    }]);
}

/// ⛔ **Wavelyne Utility** at its heaviest: every stage in.
#[test]
fn wavelyne_utility_runs_within_its_budget_at_its_heaviest() {
    let set: &[(&str, f64)] = &[
        ("gain", 6.0),
        ("balance", 0.3),
        ("width", 250.0),
        ("mono_below", 200.0),
        ("mid_trim", 2.0),
        ("side_trim", -2.0),
        ("invert_l", 1.0),
        ("rotate", 90.0),
        ("swap", 1.0),
        ("dc_filter", 1.0),
        ("spread", 100.0),
        ("spread_style", 1.0),
        ("asymmetry", 50.0),
        ("image_rotation", 20.0),
        ("ms_matrix", 1.0),
        ("mid_pan", 0.5),
        ("side_pan", -0.5),
    ];
    hold(&[Case {
        name: "Wavelyne Utility (every stage in)",
        type_id: "utility",
        set: pairs(set),
        keyed: false,
        held: Held::Line,
    }]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Resonance
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **Wavelyne Resonance** in both modes at its dearest: Precise quality, the Ultra update
/// rate, mid and side apart and unlinked, keyed by its side chain.
#[test]
fn wavelyne_resonance_runs_within_its_budget_at_its_heaviest() {
    let dearest = |mode: f64| {
        pairs(&[
            ("mode", mode),
            ("quality", 2.0),
            ("update_rate", 3.0),
            ("processing", 1.0),
            ("stereo_link", 0.0),
            ("sidechain", 1.0),
            ("amount", 100.0),
        ])
    };
    hold(&[
        Case {
            name: "Wavelyne Resonance, Smooth, Precise + Ultra, M/S unlinked, keyed",
            type_id: "resonance",
            set: dearest(0.0),
            keyed: true,
            held: Held::Line,
        },
        Case {
            name: "Wavelyne Resonance, Balance, Precise + Ultra, M/S unlinked, keyed",
            type_id: "resonance",
            set: dearest(1.0),
            keyed: true,
            held: Held::Line,
        },
    ]);
}

// ─────────────────────────────────────────────────────────────────────────────
// Multiband, De-Esser, Gate, Smart Gate, Transient Shaper
// ─────────────────────────────────────────────────────────────────────────────

/// Wavelyne Multiband with six unlinked bands at 48 dB/oct, the Auto release law, every band
/// lifting as well as cutting, the sixth keyed, 20 ms of lookahead, its split in `phase` and its
/// engine oversampled `oversampling` (an index: Off, 2x, 4x).
fn multiband(phase: f64, oversampling: f64) -> Vec<(String, f64)> {
    let mut set = pairs(&[
        ("bands", 6.0),
        ("crossover_phase", phase),
        ("oversampling", oversampling),
        ("lookahead", 20.0),
        ("slope", 4.0),
        ("release_mode", 1.0),
        ("band6_trigger", 1.0),
    ]);
    for band in 1..=6 {
        set.push((format!("band{band}_link"), 0.0));
        set.push((format!("band{band}_ratio_up"), 2.0));
        set.push((format!("band{band}_threshold"), -30.0));
    }
    set
}

/// ⛔ **Wavelyne Multiband** at its heaviest in each crossover phase, at 1x and 2x held to the
/// line. ⚠ **Its 4x is the dearest option kept** (the owner's rule, TASK-620's answer: *a cheaper
/// default, the best kept* — an oversampling choice, his own example): its default is no
/// oversampling (7 % of a block at its heaviest), 2x is within the line, and 4x — the whole engine
/// run at four times the rate, its trees, detectors and key with it — is measured and printed
/// here, not held (TASK-636 took it from 100–128 % of a block to about 31–36 %; what the rest would
/// take is in its report).
#[test]
fn wavelyne_multiband_runs_within_its_budget_at_its_heaviest() {
    let mut cases = Vec::new();
    for (phase, phase_name) in [(0.0, "minimum"), (2.0, "adaptive"), (1.0, "linear")] {
        for (oversampling, factor, held) in [
            (0.0, "1x", Held::Line),
            (1.0, "2x", Held::Line),
            (2.0, "4x", Held::Reported),
        ] {
            let name: &'static str = Box::leak(
                format!("Wavelyne Multiband, six bands, {phase_name} phase, {factor}").into(),
            );
            cases.push(Case {
                name,
                type_id: "multiband",
                set: multiband(phase, oversampling),
                keyed: true,
                held,
            });
        }
    }
    hold(&cases);
}

/// ⛔ **Wavelyne De-Esser** at its heaviest: Voice detection, the Highs mode with its split in
/// linear phase, 4x, part full-band, the longest lookahead, half linked, the high-pass detector.
#[test]
fn wavelyne_de_esser_runs_within_its_budget_at_its_heaviest() {
    hold(&[Case {
        name: "Wavelyne De-Esser (Voice, Highs, linear split, 4x, 15 ms, half linked)",
        type_id: "de_esser",
        set: pairs(&[
            ("detection", 1.0),
            ("mode", 2.0),
            ("split_phase", 1.0),
            ("oversampling", 2.0),
            ("full_band", 30.0),
            ("lookahead", 15.0),
            ("stereo_link", 50.0),
            ("channels", 0.0),
            ("detect_shape", 1.0),
            ("threshold", -50.0),
        ]),
        keyed: false,
        held: Held::Line,
    }]);
}

/// ⛔ **Wavelyne Gate and Wavelyne Smart Gate** at their heaviest: the Voice style with its
/// widest knee, mid and side half linked, the 48 dB/oct key filters, 4x and the longest lookahead
/// (the gate), the dry blended in.
#[test]
fn the_gates_run_within_their_budget_at_their_heaviest() {
    hold(&[
        Case {
            name:
                "Wavelyne Gate (Voice, 24 dB knee, M/S half linked, 48 dB/oct key, 4x, 10 ms, dry)",
            type_id: "gate",
            set: pairs(&[
                ("style", 2.0),
                ("knee", 24.0),
                ("stereo_link", -50.0),
                ("channel_mode", 1.0),
                ("sidechain_slope", 2.0),
                ("sidechain_lpf", 10_000.0),
                ("sidechain_hpf", 100.0),
                ("oversampling", 2.0),
                ("lookahead", 10.0),
                ("dry_level", 0.0),
            ]),
            keyed: false,
            held: Held::Line,
        },
        Case {
            name: "Wavelyne Smart Gate (Voice, 24 dB knee, 48 dB/oct key, half mix)",
            type_id: "smart_gate",
            set: pairs(&[
                ("style", 2.0),
                ("knee", 24.0),
                ("sidechain_slope", 2.0),
                ("range_high", 10_000.0),
                ("range_low", 100.0),
                ("mix", 50.0),
            ]),
            keyed: false,
            held: Held::Line,
        },
    ]);
}

/// ⛔ **Wavelyne Transient Shaper** at its heaviest in each mode: spectral at the Long window and
/// the Finest update, unlinked mid and side, the limiting guard; and the envelope path's four
/// bands, unlinked, RMS, every shape.
#[test]
fn wavelyne_transient_shaper_runs_within_its_budget_at_its_heaviest() {
    hold(&[
        Case {
            name: "Wavelyne Transient Shaper, spectral, Long / Finest, M/S unlinked, limit guard",
            type_id: "transient_shaper",
            set: pairs(&[
                ("mode", 1.0),
                ("window_size", 2.0),
                ("update_rate", 2.0),
                ("stereo_link", 0.0),
                ("precision", 0.0),
                ("attack", 12.0),
                ("sustain", -6.0),
                ("attack_time", 500.0),
                ("clip_guard", 1.0),
                ("guard_mode", 2.0),
                ("auto_pad", 1.0),
                ("channel_mode", 1.0),
            ]),
            keyed: false,
            held: Held::Line,
        },
        Case {
            // ⚠ Its true heaviest (2026-11-15, two rounds on the P-cores, ×1.61–1.68): the
            // fastest attack time with the sharp attack and the curved sustain.
            name: "Wavelyne Transient Shaper, envelope, four bands unlinked, RMS, attack 0.5 ms, \
                   sharp and curved",
            type_id: "transient_shaper",
            set: pairs(&[
                ("bands", 4.0),
                ("stereo_link", 0.0),
                ("detect", 1.0),
                ("attack_time", 0.5),
                ("attack_shape", 1.0),
                ("sustain_shape", 2.0),
                ("sustain", 6.0),
                ("attack", 6.0),
                ("guard_mode", 2.0),
                ("auto_pad", 1.0),
                ("channel_mode", 1.0),
            ]),
            keyed: false,
            held: Held::Line,
        },
    ]);
}

// ─────────────────────────────────────────────────────────────────────────────
// A probe, by hand
// ─────────────────────────────────────────────────────────────────────────────

/// ⚠ **A probe, read by hand, not a gate** (`--ignored --nocapture`): `WAVELYNE_PROBE` names
/// cases split by `|`, each `type_id:id=value,id=value` with `:keyed` after it for a side chain,
/// and each is measured as the bench measures and printed — what a setting costs, found without a
/// rebuild.
#[test]
#[ignore = "a probe, run by hand"]
fn probe() {
    let Ok(wanted) = std::env::var("WAVELYNE_PROBE") else {
        println!("WAVELYNE_PROBE is not set");
        return;
    };
    #[allow(clippy::cast_precision_loss)]
    let period = Duration::from_secs_f64(FRAMES as f64 / RATE);
    for text in wanted
        .split('|')
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        let mut parts = text.split(':');
        let type_id: &'static str = Box::leak(parts.next().unwrap_or_default().to_owned().into());
        let set: Vec<(String, f64)> = parts
            .next()
            .unwrap_or_default()
            .split(',')
            .filter(|pair| !pair.is_empty())
            .map(|pair| {
                let (id, value) = pair.split_once('=').expect("id=value");
                (id.to_owned(), value.parse().expect("a number"))
            })
            .collect();
        let keyed = parts.next() == Some("keyed");
        let name: &'static str = Box::leak(text.to_owned().into());
        let case = Case {
            name,
            type_id,
            set,
            keyed,
            held: Held::Reported,
        };
        let (mean, slowest, latency) = timed(&case);
        println!(
            "PROBE {name}: mean {:.1} µs ({:.2} %), slowest {:.1} µs ({:.1} %), latency {latency}",
            mean.as_secs_f64() * 1e6,
            mean.as_secs_f64() / period.as_secs_f64() * 100.0,
            slowest.as_secs_f64() * 1e6,
            slowest.as_secs_f64() / period.as_secs_f64() * 100.0,
        );
    }
}
