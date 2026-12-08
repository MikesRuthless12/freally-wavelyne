//! ⛔⛔ **PHASE M13'S DEVICES WITHIN THEIR BUDGETS** — TASK-655 (PRD § 7, *The flagship devices
//! (M11–M18)*: each new or upgraded device at its heaviest setting within its budget, no
//! allocation, its latency reported to PDC).
//!
//! ▶ **The line is the devices' own** (wave one's, `wave_one_within_its_budget.rs`): at its
//! heaviest, run for two seconds in 128-frame blocks at 48 kHz, **the mean under a quarter of the
//! block's period and no block over the whole of it**. ⚠ Each setting runs [`PASSES`] times,
//! fresh, on the same input, and each block counts its least time over the passes: the work is the
//! same every pass, so what the extra passes take away is the scheduler's, not the device's.
//!
//! ⛔ **The owner's rule for a device whose best quality costs more** (TASK-620's table: *a
//! cheaper default, the best kept*): the setting held to the line is the device's heaviest —
//! every section on, every band, every voice, every tap the device offers — at its **default**
//! quality. The costlier quality the device offers (a higher oversampling, a longer window) stays
//! one click away, its sound unchanged; its cost is measured here on the same heaviest setting
//! and printed, for the closeout's record, as *what the best costs* — never asserted, because a
//! producer who asks for it has chosen to spend it.
//!
//! ⚠ **Wavelyne Shaper and Wavelyne Voice Changer** keep their own benches
//! (`the_shaper_within_its_budget.rs`, `the_voice_changer_within_its_budget.rs`); every other
//! M13 device is here, one test each, so a run can name the device it times.
//!
//! ⚠ The no-allocation half is `wavelyne-audio`'s `audio_thread.rs` (each device's own
//! `…_allocates_nothing…` test and the roster sweeps); the latency each device declares is held by
//! the gate suite (declared equals measured) — here it is printed beside the cost.
//!
//! ⚠ A clock-reading bench: it runs alone (`scripts/cargo-test-parallel.mjs`'s `ALONE`), and its
//! tests take turns at the clock ([`turn`]).

// ⚠ The helpers are not `#[test]`s, so `allow-expect-in-tests` does not reach them: a device or
// a control missing from the roster is the test failing, said by name (wave one's way).
#![allow(clippy::expect_used)]

// ⚠ The crate's own dependencies are not this test binary's — named rather than the lint
// weakened, as `the_gate_suite.rs` does.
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

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use wavelyne_dsp::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};
use wavelyne_dsp::registry;
use wavelyne_dsp::testing;

const RATE: f64 = 48_000.0;
const FRAMES: usize = 128;
const BLOCKS: usize = 750;
/// Fresh runs per setting; each block keeps its least time.
const PASSES: usize = 5;
/// Blocks run before the clock starts.
const WARM: usize = 32;

/// ⚠ The timed tests one at a time: the harness runs a binary's tests side by side, and a clock
/// measured beside another test's device measures that device too.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// This test's turn at the clock.
fn turn() -> MutexGuard<'static, ()> {
    ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// ⛔ **One setting to time**: the controls by id over the device's defaults, and the device's
/// own data where a setting needs it (the Saturator's impulses).
struct Setting {
    /// What the report calls it.
    name: String,
    /// The controls, by id.
    set: Vec<(String, f64)>,
    /// The device's own data, loaded after the controls.
    state: Option<Vec<u8>>,
    /// ⛔ Held to the line (the heaviest at the default quality), or only printed (a costlier
    /// quality the device offers, chosen by a producer).
    held: bool,
}

impl Setting {
    /// A setting held to the line.
    fn held(name: &str, set: Vec<(String, f64)>) -> Self {
        Self {
            name: name.to_owned(),
            set,
            state: None,
            held: true,
        }
    }

    /// The same, at a costlier quality — printed, never asserted.
    fn best(&self, name: &str, more: &[(&str, f64)]) -> Self {
        let mut set = self.set.clone();
        for (id, value) in more {
            set.retain(|(held, _)| held != id);
            set.push(((*id).to_owned(), *value));
        }
        Self {
            name: name.to_owned(),
            set,
            state: self.state.clone(),
            held: false,
        }
    }
}

/// `(id, value)` pairs, owned.
fn ids(pairs: &[(&str, f64)]) -> Vec<(String, f64)> {
    pairs
        .iter()
        .map(|(id, value)| ((*id).to_owned(), *value))
        .collect()
}

/// The device `type_id` built with `setting`.
fn built(type_id: &str, setting: &Setting) -> Box<dyn StockDevice> {
    let spec = registry::find(type_id).expect("on the roster");
    let saved: Vec<(usize, f64)> = setting
        .set
        .iter()
        .map(|(id, value)| {
            let index = spec
                .index_of(id)
                .unwrap_or_else(|| panic!("{type_id} has no control {id}"));
            (index, *value)
        })
        .collect();
    let mut device = registry::build_with(type_id, &saved, RATE, FRAMES).expect("it builds");
    // ⚠ Prepared again, as the graph does when a control that sizes the device moves (the
    // Lo-Fi's oversampling is built in `prepare`), and settled where its controls are.
    device.prepare(RATE, FRAMES);
    device.settle();
    if let Some(state) = &setting.state {
        assert!(device.load_state(state), "{type_id} refused its state");
    }
    device
}

/// ⛔ **The input**: a low tone and a high one, and a struck noise every quarter second (so every
/// follower, gate and detector has something to follow), the right a little apart from the left;
/// the side-chain a hit on every beat.
fn input(frame: usize, noise: &mut u64) -> [f64; 3] {
    #[allow(clippy::cast_precision_loss)]
    let t = frame as f64 / RATE;
    *noise ^= *noise << 13;
    *noise ^= *noise >> 7;
    *noise ^= *noise << 17;
    #[allow(clippy::cast_precision_loss)]
    let white = ((*noise >> 11) as f64 / (1_u64 << 53) as f64).mul_add(2.0, -1.0);
    #[allow(clippy::cast_precision_loss)]
    let since = (frame % 12_000) as f64 / RATE;
    let hit = 0.5 * white * (-since / 0.02).exp();
    let tone = 0.3 * (core::f64::consts::TAU * 110.0 * t).sin()
        + 0.1 * (core::f64::consts::TAU * 2_300.0 * t).sin();
    let key = if frame % 24_000 < 240 {
        0.9 * white
    } else {
        0.0
    };
    [tone + hit, 0.9f64.mul_add(tone, 0.8 * hit), key]
}

/// A note on every 47 blocks, off 23 blocks later, walking the octave around middle C — for the
/// devices that follow a played note (the robot voice, the tracked filter, a MIDI trigger).
fn notes_of(block: usize) -> Vec<TimedNote> {
    let pitch = 48 + u8::try_from((block / 47) % 24).unwrap_or(0);
    match block % 47 {
        0 => vec![TimedNote {
            frame: 0,
            message: NoteMessage::on(pitch, 0.8),
        }],
        23 => vec![TimedNote {
            frame: 64,
            message: NoteMessage::off(pitch),
        }],
        _ => Vec::new(),
    }
}

/// The context of `block`: rolling at 120 BPM, the playhead moving.
fn context(block: usize) -> Context<'static> {
    Context {
        sample_rate: RATE,
        tempo_bpm: 120.0,
        ppq: 960,
        rolling: true,
        playhead_ticks: u64::try_from(block * FRAMES / 25).unwrap_or(0),
        ..Context::default()
    }
}

/// ⛔ **Mean and slowest time per block** over `blocks`, each block its least over `passes`
/// fresh runs warmed for [`WARM`] blocks; and the loudest sample heard (finite, or the device is
/// broken).
fn timed(
    type_id: &str,
    setting: &Setting,
    passes: usize,
    blocks: usize,
) -> (Duration, Duration, f64) {
    let mut least = vec![Duration::MAX; blocks];
    let mut peak = 0.0_f64;
    let scripts: Vec<Vec<TimedNote>> = (0..WARM + blocks).map(notes_of).collect();
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut key = vec![0.0_f64; FRAMES];
    for _ in 0..passes {
        let mut device = built(type_id, setting);
        let keyed = device.takes_key();
        let mut noise = 0x2545_f491_4f6c_dd1d_u64;
        for (block, notes) in scripts.iter().enumerate() {
            for n in 0..FRAMES {
                let [left, right, side] = input(block * FRAMES + n, &mut noise);
                lanes[n] = left;
                lanes[FRAMES + n] = right;
                key[n] = side;
            }
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = Block {
                lanes: [head, rest],
                notes,
                context: context(block),
            };
            let started = Instant::now();
            if keyed {
                device.process_keyed(&mut frame, [key.as_slice(), key.as_slice()]);
            } else {
                device.process(&mut frame);
            }
            let took = started.elapsed();
            if block >= WARM {
                least[block - WARM] = least[block - WARM].min(took);
                peak = lanes.iter().fold(peak, |top, x| {
                    if x.is_finite() {
                        top.max(x.abs())
                    } else {
                        f64::INFINITY
                    }
                });
            }
        }
    }
    let total: Duration = least.iter().sum();
    let slowest = least.iter().copied().max().unwrap_or_default();
    (total / u32::try_from(blocks).unwrap_or(1), slowest, peak)
}

/// ⛔⛔ **Every setting of `type_id` timed; the held ones to the line.**
/// ⛔⛔ **The one written exception to the quarter-block line** — the owner, 2026-11-15, asked to
/// choose for Wavelyne Saturator (92.5 % of a block at its heaviest on the P-cores, the line
/// 25 %): *"4× default + exception"*. Its default became 4× (8× and 16× kept), about 55 % at
/// its heaviest — six bands × four pad corners of the high-gain styles, every stage on, 48
/// driven chains and four long impulses — and it alone may take up to this share there. Typical
/// use (a few bands, the pad near a corner) is far lighter; the faster CPU build and SIMD are to
/// bring the heaviest down. ⚠ Read on the P-cores or a quiet machine: loaded E-cores read ~2×.
/// Every other device keeps the quarter.
const OVER_THE_LINE: &[(&str, f64)] = &[("saturator", 0.60)];

/// The share of a block `type_id`'s held setting may take on average.
fn line_of(type_id: &str) -> f64 {
    OVER_THE_LINE
        .iter()
        .find(|(id, _)| *id == type_id)
        .map_or(0.25, |(_, share)| *share)
}

fn check(type_id: &str) {
    let _turn = turn();
    let name = registry::find(type_id).expect("on the roster").name;
    #[allow(clippy::cast_precision_loss)]
    let period = Duration::from_secs_f64(FRAMES as f64 / RATE);
    let line = testing::budget_line(period.mul_f64(line_of(type_id)), period);
    let mut report = Vec::new();
    let mut failures = Vec::new();
    for setting in settings(type_id) {
        let latency = built(type_id, &setting).latency_samples();
        let (mean, slowest, peak) = timed(type_id, &setting, PASSES, BLOCKS);
        let share = mean.as_secs_f64() / period.as_secs_f64() * 100.0;
        report.push(format!(
            "{name}, {}{}: mean {:.1} µs ({share:.2} % of a 128-frame block), slowest {:.1} µs, \
             latency {latency}",
            setting.name,
            if setting.held {
                ""
            } else {
                " [the best, printed]"
            },
            mean.as_secs_f64() * 1e6,
            slowest.as_secs_f64() * 1e6,
        ));
        failures.push((
            setting.name.clone(),
            peak.is_finite(),
            !setting.held || mean < line,
            !setting.held || slowest < period || !testing::a_slow_block_fails(),
        ));
    }
    println!("{}", report.join("\n"));
    for (setting, finite, mean_ok, slowest_ok) in failures {
        assert!(
            finite,
            "⛔ {name}, {setting}, rendered a sample that was not finite"
        );
        assert!(
            mean_ok,
            "⛔ {name}, {setting}, took over its line ({:.0} % of a block) on average:\n{}",
            line.as_secs_f64() / period.as_secs_f64() * 100.0,
            report.join("\n")
        );
        assert!(
            slowest_ok,
            "⛔ {name}, {setting}, had a block over its period:\n{}",
            report.join("\n")
        );
    }
}

// ── The heaviest settings ────────────────────────────────────────────────────────────────────

/// ⛔ **The Saturator's own data at its heaviest**: the LFOs' steps at their defaults and the
/// four convolution corners on the four longest generated impulses (Cavern 5.5 s, Concert Hall
/// 2.4 s, Bright Plate 1.8 s, Swell 1.6 s) — the layout of `saturator::encode_state`.
fn saturator_state() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"OSAT");
    out.push(1);
    for _lfo in 0..4 {
        for step in 0..16 {
            #[allow(clippy::cast_precision_loss)]
            let value = if step % 2 == 0 { 0.8_f32 } else { -0.6_f32 };
            out.extend_from_slice(&value.to_le_bytes());
            out.push(0);
        }
    }
    out.extend_from_slice(&[3, 2, 4, 6]);
    out
}

/// ⛔ **The Saturator at its heaviest**: six bands on the linear-phase split, every band blending
/// all four corners of the pad (each a style of three stages with its voicing), its loop
/// ringing, its dynamics, tilt and tone on, mid/side, the convolution's four corners blended,
/// the post filter and the air, the level match, the limiter, and the modulation matrix's fifty
/// slots moving the bands.
fn saturator() -> Vec<Setting> {
    let mut set = ids(&[
        ("bands", 6.0),
        // ⚠ The default crossover (Minimum Phase): Linear Phase is a costlier quality, printed below.
        ("crossover_mode", 0.0),
        ("slope", 3.0),
        ("channels", 1.0),
        ("auto_gain", 1.0),
        ("limiter", 1.0),
        ("convolution", 1.0),
        ("convolution_mix", 50.0),
        ("convolution_x", 50.0),
        ("convolution_y", 50.0),
        ("filter_on", 1.0),
        ("filter_resonance", 80.0),
        ("filter_drive", 12.0),
        ("air", 1.0),
        ("air_body", 60.0),
        ("air_top", 60.0),
        ("drive", 12.0),
    ]);
    for (band, crossover) in (1..=6).zip([150.0, 400.0, 1_200.0, 3_500.0, 9_000.0, 0.0]) {
        let at = |field: &str| format!("band{band}_{field}");
        set.extend([
            (at("style"), 9.0),
            (at("style_b"), 14.0),
            (at("style_c"), 21.0),
            (at("style_d"), 30.0),
            (at("blend_x"), 50.0),
            (at("blend_y"), 50.0),
            (at("feedback"), 30.0),
            (at("dynamics"), 40.0),
            (at("tilt"), 3.0),
            (at("bass"), 2.0),
            (at("mid"), -2.0),
            (at("treble"), 2.0),
            (at("presence"), 1.0),
            (at("mix"), 80.0),
            (at("drive_balance"), 20.0),
        ]);
        if band < 6 {
            set.push((format!("crossover{band}"), crossover));
        }
    }
    for slot in 1..=50 {
        set.extend([
            (format!("mod{slot}_source"), f64::from(1 + (slot - 1) % 4)),
            (
                format!("mod{slot}_target"),
                f64::from(26 + (slot - 1) % 102),
            ),
            (format!("mod{slot}_amount"), 30.0),
        ]);
    }
    let mut heaviest = Setting::held("six bands, four corners each, every stage on", set);
    heaviest.state = Some(saturator_state());
    let linear = heaviest.best("the same in Linear Phase", &[("crossover_mode", 1.0)]);
    // ⚠ The held setting runs at the default (4× since 2026-11-15); the old default and the best
    // are printed.
    let eight = heaviest.best(
        "the same at 8x, the default until 2026-11-15",
        &[("oversample", 3.0)],
    );
    let best = heaviest.best("the same at 16x", &[("oversample", 4.0)]);
    vec![heaviest, linear, eight, best]
}

/// ⛔ **The Stutter's own data at its heaviest**: every one of its nineteen lanes on for every
/// step of every pattern, each block a step long (so each lane restarts every step), and every
/// lane's mixer filtering — the layout of `stutter::StutterState::encode`.
fn stutter_state() -> Vec<u8> {
    stutter_lanes(u32::MAX)
}

/// [`stutter_state`] with only the lanes `lanes` names (a bit each) on.
fn stutter_lanes(lanes: u32) -> Vec<u8> {
    const LANES: usize = 19;
    let mut out = b"STS1".to_vec();
    for _pattern in 0..12 {
        out.extend_from_slice(&7_u32.to_le_bytes());
        for lane in 0..LANES {
            let on = if lanes & (1 << lane) == 0 {
                0
            } else {
                u32::MAX
            };
            out.extend_from_slice(&on.to_le_bytes());
            out.extend_from_slice(&on.to_le_bytes());
        }
    }
    for lane in 0..LANES {
        out.push(u8::try_from(lane).unwrap_or(0));
    }
    for _lane in 0..LANES {
        out.push(1);
        for value in [2_000.0_f32, 0.9, 1.0, 0.0, 1.0] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.push(0);
    }
    out.extend_from_slice(&0_u16.to_le_bytes());
    out
}

/// ⛔ **The settings of `type_id`**: the heaviest at its default quality first, held; the costlier
/// qualities after it, printed.
fn settings(type_id: &str) -> Vec<Setting> {
    match type_id {
        "saturator" => saturator(),
        "drive" => {
            let heaviest = Setting::held(
                "every stage on, the Valve Edge circuit",
                ids(&[
                    ("drive", 30.0),
                    ("bias", 0.4),
                    ("sag", 80.0),
                    ("tilt", 6.0),
                    ("low_cut", 80.0),
                    ("mix", 70.0),
                    // ⚠ Valve Edge, the costliest circuit: ×1.46–1.51 the Valve Warm this held
                    // before, side by side on the P-cores (2026-11-15).
                    ("circuit", 5.0),
                    ("boost", 1.0),
                    ("low_bump", 1.0),
                    ("high_cut", 9_000.0),
                    ("steep", 1.0),
                    ("auto_gain", 1.0),
                ]),
            );
            let best = heaviest.best("the same at 16x", &[("oversample", 2.0)]);
            vec![heaviest, best]
        }
        "tube_saturator" => {
            let heaviest = Setting::held(
                "two stages, hiss and tone",
                ids(&[
                    ("drive", 30.0),
                    ("bias", 0.4),
                    ("tone_tilt", 4.0),
                    ("sag", 80.0),
                    ("mix", 70.0),
                    ("stages", 1.0),
                    ("second_stage", 12.0),
                    ("input_type", 1.0),
                    ("circuit_noise", 1.0),
                    ("bass", 4.0),
                    ("treble", 4.0),
                ]),
            );
            let best = heaviest.best("the same at 16x", &[("oversample", 2.0)]);
            vec![heaviest, best]
        }
        "tape" => vec![Setting::held(
            "every stage on, under-biased into the crossover, the echo ping-ponging",
            ids(&[
                ("input", 9.0),
                ("speed", 0.0),
                ("formulation", 3.0),
                ("wow", 60.0),
                ("flutter", 60.0),
                ("hiss", -60.0),
                ("mix", 80.0),
                ("auto_gain", 1.0),
                ("saturation", 60.0),
                // ⚠ No bias: the crossover stage and the bias tilt both run, and no headroom:
                // ×1.42–1.49 the setting this held before (2026-11-15, P-cores).
                ("bias", 0.0),
                ("headroom", 0.0),
                ("record_eq", 3.0),
                ("playback_eq", 4.0),
                ("decoder", 2.0),
                ("pre_emphasis", 100.0),
                ("modulation_noise", -60.0),
                ("crosstalk", -30.0),
                ("left_azimuth", 2.0),
                ("right_azimuth", 2.0),
                ("stereo_tracks", 1.0),
                ("varispeed", 100.0),
                ("soft_clip", 1.0),
                ("encoder", 1.0),
                ("echo", 3.0),
                ("echo_feedback", 60.0),
                ("echo_offset", 10.0),
            ]),
        )],
        "clipper" => {
            let heaviest = Setting::held(
                "Swell in three bands",
                ids(&[
                    ("drive", 18.0),
                    ("mode", 1.0),
                    ("bands", 1.0),
                    ("bias", 0.3),
                    ("mix", 80.0),
                    ("internal_headroom", 1.0),
                    ("high_cut", 12_000.0),
                ]),
            );
            let slam = Setting::held(
                "Slam",
                ids(&[
                    ("drive", 18.0),
                    ("mode", 2.0),
                    ("mix", 80.0),
                    ("high_cut", 12_000.0),
                ]),
            );
            let best = heaviest.best("Swell in three bands at 16x", &[("oversample", 3.0)]);
            let slam_best = slam.best("Slam at 16x", &[("oversample", 3.0)]);
            vec![heaviest, slam, best, slam_best]
        }
        "tape_echo" => vec![
            Setting::held(
                "the rhythm of sixteen taps through a split-compressed, tape-saturated loop",
                ids(&[
                    ("mode", 3.0),
                    ("repeats", 16.0),
                    // ⚠ All sixteen on the pattern: at a 1/8 grid over four beats only seven
                    // fitted. 1/16T over eight beats holds sixteen.
                    ("grid", 5.0),
                    ("pattern_length", 8.0),
                    // ⚠ The style with the three-band compressor in its loop, and the tape
                    // saturation over it: ×1.78 the seven taps on studio tape this held
                    // before (2026-11-15, P-cores, two rounds).
                    ("style", 27.0),
                    ("saturation_type", 2.0),
                    ("wobble", 50.0),
                    ("diffusion", 50.0),
                    ("diffusion_place", 1.0),
                    ("feedback", 70.0),
                    ("low_shelf", 3.0),
                    ("mid_gain", 3.0),
                    ("high_shelf", -3.0),
                    ("output_saturation", 6.0),
                    ("duck", 6.0),
                ]),
            ),
            Setting::held(
                "dual, four heads",
                ids(&[
                    ("mode", 1.0),
                    ("style", 43.0),
                    ("heads", 3.0),
                    ("wobble", 50.0),
                    ("diffusion", 50.0),
                    ("feedback", 70.0),
                    ("cross_feedback", 40.0),
                    ("output_saturation", 6.0),
                    ("duck", 6.0),
                ]),
            ),
        ],
        "delay" => {
            let mut set = ids(&[
                ("taps", 64.0),
                ("smear", 50.0),
                ("tone", 30.0),
                ("chop", 50.0),
                ("pitch", 7.0),
                ("lo_fi", 30.0),
                ("drive", 6.0),
                ("dynamics", 40.0),
                ("diffusion", 50.0),
            ]);
            // ⚠ Every filter a band-pass at 24 dB/oct in the Warm style (its input and its
            // resonant integrator both bent through a biased `tanh`), and the matrix's fifty
            // slots each moving one of the device's own controls: ×1.28–1.34 the setting this
            // held before (one driven low-pass, the rest clean, two slots), side by side on the
            // P-cores in two rounds (2026-11-15; six low-passes read ×1.26–1.31 in three).
            for filter in 1..=6 {
                let at = |field: &str| format!("filter{filter}_{field}");
                set.extend([(at("type"), 3.0), (at("slope"), 2.0), (at("style"), 2.0)]);
            }
            for slot in 1..=50 {
                set.extend([
                    (format!("mod{slot}_source"), f64::from(1 + (slot - 1) % 16)),
                    (format!("mod{slot}_target"), f64::from((slot - 1) % 55)),
                    (format!("mod{slot}_amount"), 30.0),
                ]);
            }
            vec![Setting::held(
                "64 taps, six driven band-passes at 24 dB, pitch, fifty slots moving",
                set,
            )]
        }
        "reverb" => vec![Setting::held(
            "every section on, the shaped tail over its tank, six steep cuts",
            ids(&[
                // ⚠ Shaped Tail: its 32-tap multitap and diffusers run, and the tank still runs
                // under them (on silence, so a move back finds it empty). With the four other
                // bands at 96 dB/oct cuts too: ×1.30–1.34 the Halo this held before
                // (2026-11-15, P-cores, two rounds).
                ("mode", 14.0),
                ("era", 2.0),
                ("size", 60.0),
                ("attack", 2_000.0),
                ("early_feedback", 50.0),
                ("duck", 12.0),
                ("compression", 50.0),
                ("de_ess", 50.0),
                ("auto_gate", 1.0),
                ("input_echoes", 6.0),
                ("output_echoes", 50.0),
                ("output_chorus", 50.0),
                ("sweep", 2.0),
                ("drive", 6.0),
                ("analog", 1.0),
                ("input_motion", 50.0),
                ("decay_eq1_shape", 1.0),
                ("decay_eq2_shape", 2.0),
                ("decay_eq3_shape", 3.0),
                ("decay_eq4_shape", 1.0),
                ("decay_eq5_shape", 4.0),
                ("decay_eq6_shape", 1.0),
                ("band1_shape", 4.0),
                ("band1_slope", 6.0),
                ("band2_shape", 5.0),
                ("band2_slope", 6.0),
                ("band3_shape", 4.0),
                ("band3_slope", 6.0),
                ("band4_shape", 5.0),
                ("band4_slope", 6.0),
                ("band5_shape", 4.0),
                ("band5_slope", 6.0),
                ("band6_shape", 5.0),
                ("band6_slope", 6.0),
            ]),
        )],
        "plate" => vec![Setting::held(
            "twin thin sheets at their largest, every stage on, the chorus in",
            ids(&[
                // ⚠ The Thin Sheet at its largest, moving fastest, the chorus in, the bass cut
                // and the damper on: ×1.27–1.30 the Steel this held before (2026-11-15).
                ("plate", 1.0),
                ("size", 8.0),
                ("chorus", 100.0),
                ("bass_cut", 3.0),
                ("rate", 8.0),
                ("modulation", 100.0),
                ("damper", 9.0),
                ("inputs", 2.0),
                ("preamp", 3.0),
                ("warble", 50.0),
                ("noise", -60.0),
                ("low_cut_slope", 2.0),
                ("high_cut_slope", 2.0),
                ("treble", 3.0),
                ("post_eq", 1.0),
                ("decay_ducking", 1.0),
                ("drive", 40.0),
                ("cross_feed", 40.0),
            ]),
        )],
        "room" => vec![Setting::held(
            "a chamber, its tape loop running",
            ids(&[
                ("chamber", 1.0),
                ("echo", 1.0),
                ("echo_feedback", 60.0),
                ("loop_drive", 6.0),
                ("loop_bell", 3.0),
                ("room_eq", 1.0),
                ("amp_mod", 50.0),
                ("pitch_mod", 50.0),
                ("echo_blend", 50.0),
            ]),
        )],
        "chorus" => vec![Setting::held(
            "six voices, every stage on",
            ids(&[
                ("voices", 5.0),
                ("stages", 2.0),
                ("feedback", 60.0),
                ("mode", 4.0),
                ("up_delay", 300.0),
                ("down_delay", 450.0),
                ("ensemble_2", 1.0),
                ("ensemble_3", 1.0),
                ("ensemble_4", 1.0),
                ("tone", 8_000.0),
            ]),
        )],
        "phaser" => vec![Setting::held(
            "24 stages high and wide, its peaks and drives squeezed, the ADSR sweeping",
            ids(&[
                ("stages", 24.0),
                ("peaks", 12.0),
                ("feedback", 70.0),
                ("envelope", 50.0),
                ("input_drive", 12.0),
                ("output_drive", 12.0),
                // ⚠ The centre high and the stages spread their widest, the Low Squeeze
                // character on both drives, the ADSR sweeping ten octaves: ×1.67 the setting
                // this held before (2026-11-15, P-cores, two rounds).
                ("centre", 8_000.0),
                ("spread", 5.0),
                ("character", 3.0),
                ("mod_source", 5.0),
                ("mod_depth", 10.0),
                ("resonance_mod", 50.0),
                ("offset_mod", 50.0),
                ("smoothing", 50.0),
            ]),
        )],
        "flanger" => vec![Setting::held(
            "barber pole through zero",
            ids(&[
                ("mode", 5.0),
                ("feedback", 80.0),
                ("envelope", 1.0),
                ("pre_delay", 50.0),
            ]),
        )],
        "filter" => {
            // ⛔ **Creamy, all four, on the ADSR** (the budget, 2026-11-15): the state-variable
            // styles run a cascade of sections, each designed every oversampled sample, and
            // Creamy adds its arctangent push and the saturated resonance — all four filters at
            // Creamy cost 1.9× the four ladders this setting held before (P-cores, side by side,
            // the bench's own length). The ADSR, one-sided, holds the resonance in its clamp and
            // the cutoff an octave up, a few percent heavier again than the LFO. Every other
            // style, shape, slope, routing, character and source measured beside it came out
            // lighter or within its noise.
            let mut set = ids(&[
                ("filter_count", 3.0),
                ("routing", 0.0),
                ("resonance", 70.0),
                ("drive", 12.0),
                ("envelope", 50.0),
                ("mod_source", 5.0),
                ("mod_amount", 50.0),
                ("filter1_style", 1.0),
                ("filter1_slope", 3.0),
                ("filter1_character", 2.0),
                ("filter1_mod_depth", 2.0),
                ("filter1_offset", 0.5),
                ("filter1_delay", 3.0),
                ("resonance_mod", 50.0),
            ]);
            for filter in 2..=4 {
                let at = |field: &str| format!("filter{filter}_{field}");
                set.extend([
                    (at("resonance"), 60.0),
                    (at("style"), 3.0),
                    (at("slope"), 5.0),
                    (at("drive"), 6.0),
                    (at("character"), 2.0),
                    (at("mod_depth"), 2.0),
                    (at("offset"), 0.5),
                    (at("delay"), 3.0),
                ]);
            }
            vec![Setting::held(
                "four Creamy filters at their steepest, driven, on the ADSR and apart",
                set,
            )]
        }
        "pitch_delay" => vec![Setting::held(
            "eight long grains retriggered, the reverb and the filter, reverse and spray",
            ids(&[
                ("grain_count", 8.0),
                ("density", 80.0),
                ("pitch", 7.0),
                ("spray", 200.0),
                ("reverse", 50.0),
                ("feedback", 60.0),
                ("effect1", 6.0),
                ("compressor", 50.0),
                // ⚠ The two dearest slots (the hosted Reverb and Filter, where the Stereo Delay
                // was), the longest grains stretched furthest and retriggered, two octaves
                // down, every pitch sprayed onto a scale. Measured as this whole set: ×1.23–1.30
                // the setting this held before (2026-11-15, P-cores, two rounds).
                ("effect2", 4.0),
                ("grain_size", 500.0),
                ("stretch", 8.0),
                ("retrigger", 2.0),
                ("octave", -2.0),
                ("spread", 0.0),
                ("grain_shape", 0.0),
                ("delay_offset", 0.0),
                ("lfo1_rate", 0.01),
                ("lfo2_rate", 0.01),
                ("pitch_spray", 24.0),
                ("scale", 1.0),
            ]),
        )],
        "lo_fi" => {
            let heaviest = Setting::held(
                "every module on and moving, again in the pitched echo's loop, the varispeed on",
                ids(&[
                    ("dropouts", 60.0),
                    ("crackle", -40.0),
                    ("noise_bed", 2.0),
                    ("noise_level", -30.0),
                    ("noise_follow", 50.0),
                    ("noise_duck", 50.0),
                    ("scratches", 60.0),
                    ("hum", -50.0),
                    ("motor_rumble", -50.0),
                    ("surface_movement", 50.0),
                    ("drift_range", 2.0),
                    ("drift_stereo", 50.0),
                    ("drift_movement", 50.0),
                    ("grit_drive", 18.0),
                    ("overload", 50.0),
                    ("grit_cut", 1.0),
                    ("grit_movement", 50.0),
                    ("sample_rate", 12_000.0),
                    ("crush_smooth", 50.0),
                    ("crush_cut", 1.0),
                    ("crush_drive", 6.0),
                    ("crush_movement", 50.0),
                    ("ambience", 1.0),
                    ("ambience_amount", 50.0),
                    ("ambience_movement", 50.0),
                    ("wander", 50.0),
                    ("level_flutter", 50.0),
                    ("loss_stereo", 1.0),
                    ("codec", 50.0),
                    ("loss_movement", 50.0),
                    ("low_cut", 80.0),
                    ("high_cut", 12_000.0),
                    ("cut_slope", 1.0),
                    ("tone", 20.0),
                    ("glue", 50.0),
                    ("soft_clip", 1.0),
                    ("level_match", 1.0),
                    ("echo_mix", 30.0),
                    ("echo_feedback", 60.0),
                    ("echo_pitch", 5.0),
                    // ⚠ All five modules in the echo's loop as well (a second Drift, Grit,
                    // Crush, Ambience and Loss), and the varispeed at a quarter: ×1.77–1.81 the
                    // setting this held before (2026-11-15, P-cores, two rounds).
                    ("echo_loop", 31.0),
                    ("varispeed", 2.0),
                ]),
            );
            let best = heaviest.best("the same, oversampled 4x", &[("oversampling", 2.0)]);
            vec![heaviest, best]
        }
        "stutter" => {
            let mut heaviest = Setting::held(
                "all nineteen lanes on every step, the random layer firing",
                ids(&[
                    ("density", 100.0),
                    ("reverse", 50.0),
                    ("pitch", 12.0),
                    ("repeat", 3.0),
                    ("filter", 4_000.0),
                    ("mix", 80.0),
                    ("steps", 32.0),
                    ("repeat_pitch", 5.0),
                    ("repeat_scatter", 50.0),
                    ("stretch_jitter", 50.0),
                    ("pitch_glide", 50.0),
                    ("spectral_lines", 32.0),
                    ("tuned_feedback", 90.0),
                    ("level_limiter", 1.0),
                ]),
            );
            heaviest.state = Some(stutter_state());
            vec![heaviest]
        }
        "guitar_amp" => vec![Setting::held(
            "a head, its cabinet, every pedal, the tuner and the rack",
            ids(&[
                ("model", 15.0),
                ("cabinet", 12.0),
                ("compressor", 1.0),
                ("wah", 2.0),
                ("octave", 3.0),
                ("boost", 1.0),
                ("drive_pedal", 1.0),
                ("fuzz_pedal", 1.0),
                ("eq_pedal", 1.0),
                ("tuner", 1.0),
                ("noise_gate", 1.0),
                ("chorus_pedal", 1.0),
                ("doubler", 1.0),
                ("delay_pedal", 1.0),
                ("reverb_pedal", 1.0),
                ("limiter", 1.0),
                ("mix", 80.0),
            ]),
        )],
        "amp_head" => vec![Setting::held(
            "its heaviest model, tremolo and ripple",
            ids(&[
                ("model", 12.0),
                ("ripple", 50.0),
                ("tremolo_depth", 50.0),
                ("gain", 40.0),
            ]),
        )],
        "cabinet" => {
            // ⚠ Every microphone a condenser on the cone, a centimetre off, each on one of the
            // cabinets that read dearest (the bass and ported ones), the main one too, the
            // enclosure ported and the large room: ×1.17–1.22 the eight dynamics on the first
            // cabinets this held before (2026-11-15, P-cores).
            let mut set = ids(&[
                ("room_blend", 50.0),
                ("bass", 3.0),
                ("treble", 3.0),
                ("cabinet", 19.0),
                ("mic_type", 1.0),
                ("mic_position", 2.0),
                ("mic_distance", 1.0),
                ("enclosure", 2.0),
                ("room", 1.0),
            ]);
            for (mic, cabinet) in (2..=8).zip([19.0, 18.0, 26.0, 24.0, 23.0, 21.0, 15.0]) {
                set.extend([
                    (format!("mic{mic}"), 2.0),
                    (format!("mic{mic}_cabinet"), cabinet),
                    (format!("mic{mic}_position"), 2.0),
                    (format!("mic{mic}_distance"), 1.0),
                    (format!("mic{mic}_delay"), 2.0),
                ]);
            }
            vec![Setting::held(
                "eight condensers close on the cones of big cabinets, and the large room",
                set,
            )]
        }
        "doubler" => {
            let mut set = ids(&[
                ("mode", 1.0),
                ("stereo_mode", 2.0),
                ("align_direct", 1.0),
                ("low_shelf_gain", -24.0),
                ("high_shelf_gain", 6.0),
            ]);
            for voice in 1..=4 {
                set.extend([
                    (format!("voice{voice}"), 1.0),
                    (format!("voice{voice}_mod_depth"), 40.0),
                    (format!("voice{voice}_feedback"), 50.0),
                    (format!("voice{voice}_octave"), 1.0),
                ]);
            }
            vec![Setting::held(
                "four voices, each moving, fed back and an octave down",
                set,
            )]
        }
        "echo_reverb" => vec![Setting::held(
            "every line wandering, shimmer both ways",
            ids(&[
                ("mix", 100.0),
                ("feedback", 100.0),
                ("mod_depth", 100.0),
                ("shimmer_mode", 4.0),
                ("shimmer", 80.0),
                ("swell", 50.0),
                ("resonance", 60.0),
                ("colour", 2.0),
                ("predelay", 200.0),
                ("predelay_feedback", 60.0),
                ("echo_path", 1.0),
            ]),
        )],
        other => panic!("no settings for {other}"),
    }
}

/// One test a device.
macro_rules! within_its_budget {
    ($($test:ident => $type_id:literal,)*) => {$(
        #[test]
        fn $test() {
            check($type_id);
        }
    )*};
}

within_its_budget! {
    wavelyne_saturator_within_its_budget => "saturator",
    wavelyne_drive_within_its_budget => "drive",
    wavelyne_tube_saturator_within_its_budget => "tube_saturator",
    wavelyne_tape_within_its_budget => "tape",
    wavelyne_clipper_within_its_budget => "clipper",
    wavelyne_tape_echo_within_its_budget => "tape_echo",
    wavelyne_delay_within_its_budget => "delay",
    wavelyne_reverb_within_its_budget => "reverb",
    wavelyne_plate_within_its_budget => "plate",
    wavelyne_room_within_its_budget => "room",
    wavelyne_chorus_within_its_budget => "chorus",
    wavelyne_phaser_within_its_budget => "phaser",
    wavelyne_flanger_within_its_budget => "flanger",
    wavelyne_filter_within_its_budget => "filter",
    wavelyne_pitch_delay_within_its_budget => "pitch_delay",
    wavelyne_lo_fi_within_its_budget => "lo_fi",
    wavelyne_stutter_within_its_budget => "stutter",
    wavelyne_guitar_amp_within_its_budget => "guitar_amp",
    wavelyne_amp_head_within_its_budget => "amp_head",
    wavelyne_cabinet_within_its_budget => "cabinet",
    wavelyne_doubler_within_its_budget => "doubler",
    wavelyne_echo_reverb_within_its_budget => "echo_reverb",
}

/// ⛔ **Every setting names controls its device has**, and builds: a renamed control fails here,
/// by name, rather than in a bench that runs alone at the closeout.
#[test]
fn every_setting_names_controls_its_device_has() {
    for type_id in DEVICES {
        for setting in settings(type_id) {
            let _ = built(type_id, &setting);
        }
    }
}

/// The devices this bench times, in the roadmap's order.
const DEVICES: [&str; 22] = [
    "saturator",
    "drive",
    "tube_saturator",
    "tape",
    "clipper",
    "tape_echo",
    "delay",
    "reverb",
    "plate",
    "room",
    "chorus",
    "phaser",
    "flanger",
    "filter",
    "pitch_delay",
    "lo_fi",
    "stutter",
    "guitar_amp",
    "amp_head",
    "cabinet",
    "doubler",
    "echo_reverb",
];

/// ⚠ **Is the heaviest really the heaviest?** By hand (`--ignored --nocapture`, `EXPLORE=` a
/// device's id): over the held setting, every choice of every control tried in turn, and every
/// number at both ends, a short run each — anything that costs more than the held setting by a
/// tenth is printed, so the held setting can be made heavier. Never a gate.
#[test]
#[ignore = "a search run by hand, not a gate: it reads the clock"]
fn explore_the_heaviest() {
    let _turn = turn();
    let Ok(list) = std::env::var("EXPLORE") else {
        return;
    };
    let limit: usize = std::env::var("EXPLORE_LIMIT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(400);
    for type_id in list.split(',') {
        let spec = registry::find(type_id).expect("on the roster");
        let held = settings(type_id).into_iter().next().expect("a setting");
        let (base, _, _) = timed(type_id, &held, 3, 120);
        println!(
            "== {type_id}: the held setting {:.1} µs",
            base.as_secs_f64() * 1e6
        );
        if type_id == "stutter" {
            // ⚠ The lanes are the device's own data: one lane at a time, every step.
            for lane in 0..19 {
                let mut trial = Setting::held("trial", held.set.clone());
                trial.state = Some(stutter_lanes(1 << lane));
                let (mean, _, _) = timed(type_id, &trial, 2, 120);
                println!(
                    "  lane {lane} alone: {:.1} µs, ×{:.2}",
                    mean.as_secs_f64() * 1e6,
                    mean.as_secs_f64() / base.as_secs_f64()
                );
            }
        }
        if type_id == "saturator" {
            // ⚠ A style is four choices a band, six bands: every corner of every band on one
            // style at a time.
            for style in 0..35 {
                let mut trial = Setting::held("trial", held.set.clone());
                trial.state.clone_from(&held.state);
                for band in 1..=6 {
                    for field in ["style", "style_b", "style_c", "style_d"] {
                        let id = format!("band{band}_{field}");
                        trial.set.retain(|(held, _)| *held != id);
                        trial.set.push((id, f64::from(style)));
                    }
                }
                let (mean, _, _) = timed(type_id, &trial, 2, 60);
                println!(
                    "  every corner style {style}: {:.1} µs, ×{:.2}",
                    mean.as_secs_f64() * 1e6,
                    mean.as_secs_f64() / base.as_secs_f64()
                );
            }
        }
        for (index, param) in spec.params.iter().enumerate().take(limit) {
            let values: Vec<f64> = if param.choices.is_empty() {
                vec![param.min, param.max]
            } else {
                #[allow(clippy::cast_precision_loss)]
                (0..param.choices.len()).map(|c| c as f64).collect()
            };
            for value in values {
                let mut trial = Setting::held("trial", held.set.clone());
                trial.state.clone_from(&held.state);
                trial.set.retain(|(id, _)| id != param.id);
                trial.set.push((param.id.to_owned(), value));
                // ⚠ The held setting timed beside each trial, before and after it: the machine is
                // shared, and a ratio against one early figure measures the neighbours.
                let (before, _, _) = timed(type_id, &held, 2, 80);
                let (mean, _, _) = timed(type_id, &trial, 2, 80);
                let (after, _, _) = timed(type_id, &held, 2, 80);
                let beside = before.min(after);
                // ⚠ Heavier by a tenth: the held setting should take it. Lighter by a tenth: what
                // that control's setting costs, the breakdown a budget fix starts from.
                let ratio = mean.as_secs_f64() / beside.as_secs_f64();
                if !(0.9..=1.1).contains(&ratio) {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let choice = value as usize;
                    println!(
                        "  {index} {} = {value} ({}): {:.1} µs, ×{:.2}",
                        param.id,
                        param.choices.get(choice).copied().unwrap_or(""),
                        mean.as_secs_f64() * 1e6,
                        ratio
                    );
                }
            }
        }
    }
}
