//! ⛔⛔ **FREALLY HANDSCORE'S GRANULAR AGAINST WHAT WAVELYNE ALREADY HAD** —
//! TASK-378, and the owner's rule for the merge's overlaps (2026-10-30):
//! *"Measure, keep the better, he listens."*
//!
//! ▶ **Three things in Wavelyne grain or shimmer a sound**, and the question
//! was whether Handscore's Granular knob is a fourth of the same:
//!
//! - **`Wavelyne Pitch Delay`** (`pitch_delay`), a granular pitched delay with twelve
//!   controls;
//! - **the strip's `Pitch Mod`** (`synth::pitch_fx`, MIDI Master's), an
//!   octave-up double, a ten-grain cloud and a room that climbs a fifth;
//! - **`Wavelyne Granular Player`** (`granular_player`), an INSTRUMENT that reads a clip — a
//!   different job from an insert on live sound, so it was not measured.
//!
//! ## The measurement (48 kHz, 2026-10-31, the scratch crate of TASK-378)
//!
//! An A4 at −6 dBFS: a quarter-second burst for the tail, three seconds held
//! for the rest. *Tail* is the RMS 2.25–2.75 s after the burst; *8va up / down*
//! the 880 Hz and 220 Hz content against the 440 Hz fundamental in the held
//! tone's last 1.5 s; *fund* the fundamental out against in; *µs* the mean per
//! 128-frame block.
//!
//! | | tail dBFS | 8va up | 8va down | fund | corr | µs |
//! |---|---|---|---|---|---|---|
//! | Granular 50 % | −29.2 | −16.5 | −30.3 | −5.0 | 0.59 | 8.6 |
//! | Granular 100 % | −19.3 | −3.6 | −11.6 | −15.3 | 0.14 | 15.7 |
//! | Wavelyne Pitch Delay, defaults | −146 | −111 | −89 | −4.6 | 0.98 | 8.9 |
//! | Wavelyne Pitch Delay, a wash (1.2 s, 300 ms grains, 75 % back), 0 st | −37.7 | −50.5 | −38.7 | −27.2 | 0.54 | 49.8 |
//! | Wavelyne Pitch Delay, the same at +12 st | −37.3 | +47.2 | −2.1 | −74.5 | 0.57 | 57.7 |
//! | Pitch Mod 100 % | −93.2 | −24.9 | −73.1 | −4.9 | 0.37 | 21.9 |
//!
//! ## ⛔ Why all three are kept
//!
//! - **`Wavelyne Granular Wash` is the one that keeps a note and lays both octaves round
//!   it while it smears it over seconds** — from one knob, at a third of Wavelyne Pitch
//!   Delay's cost.
//! - **`Wavelyne Pitch Delay` is a delay**: tempo-synced, twelve controls, one
//!   transposition at a time. Asked for a wash, it can only move its WHOLE cloud
//!   up or down an octave, and the note itself goes with it.
//! - **`Pitch Mod` is the strip's lift**: an octave up and no octave down, and
//!   gone within a second and a half.
//!
//! ⚠ **The tests below assert those differences by name**, so if one of them
//! stops being true — a change to either device that makes it the other — the
//! decision is made again rather than quietly standing. They were written after
//! the numbers: they pin measured facts, with margins, not targets.

use wavelyne_dsp::device::{Block, Context, StockDevice};
use wavelyne_dsp::granular::{seed_for, Granular};
use wavelyne_dsp::preset;
use wavelyne_dsp::registry;
use wavelyne_dsp::strip::{StripFx, PITCH_MOD};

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
use wavelyne_wavetable as _;
use wavelyne_tune as _;

const RATE: f64 = 48_000.0;
#[allow(clippy::cast_possible_truncation)]
const RATE_F32: f32 = RATE as f32;

/// FNV-1a over every output sample's bits, left then right — how the
/// fingerprints below were taken from Handscore's own code.
fn fingerprint(left: &[f32], right: &[f32]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for value in left.iter().chain(right) {
        for byte in value.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
    hash
}

/// Two seconds: a 330 Hz sine at 0.4 for half a second, then silence.
///
/// ⚠ The phase written exactly as it was when the fingerprints were taken —
/// `TAU · 330 · i / rate`, left to right. `TAU · 330 · (i / rate)` rounds
/// differently and every fingerprint below with it.
fn golden_input() -> Vec<f32> {
    (0..96_000)
        .map(|i| {
            if i < 24_000 {
                #[allow(clippy::cast_precision_loss)]
                let at = i as f32;
                0.4 * (std::f32::consts::TAU * 330.0 * at / RATE_F32).sin()
            } else {
                0.0
            }
        })
        .collect()
}

/// A sine at `hz`, `amplitude`, for `seconds`, then silence to `total`.
fn sine(hz: f32, seconds: f32, amplitude: f32, total: f32) -> Vec<f32> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (n, all) = ((seconds * RATE_F32) as usize, (total * RATE_F32) as usize);
    (0..all)
        .map(|i| {
            if i < n {
                #[allow(clippy::cast_precision_loss)]
                let t = i as f32 / RATE_F32;
                amplitude * (std::f32::consts::TAU * hz * t).sin()
            } else {
                0.0
            }
        })
        .collect()
}

/// `input` (both channels) through a stock device in blocks of `block`,
/// under the project seed `seed`, narrowed back to `f32`.
fn through(
    device: &mut dyn StockDevice,
    input: &[f32],
    seed: u64,
    block: usize,
) -> (Vec<f32>, Vec<f32>) {
    let context = Context {
        sample_rate: RATE,
        seed,
        rolling: true,
        ..Context::default()
    };
    let mut scratch = vec![0.0_f64; block * 2];
    let (mut left, mut right) = (
        Vec::with_capacity(input.len()),
        Vec::with_capacity(input.len()),
    );
    for piece in input.chunks(block) {
        let take = piece.len();
        for (index, sample) in piece.iter().enumerate() {
            scratch[index] = f64::from(*sample);
            scratch[block + index] = f64::from(*sample);
        }
        {
            let (head, rest) = scratch.split_at_mut(block);
            let mut frame = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &[],
                context,
            };
            device.process(&mut frame);
        }
        #[allow(clippy::cast_possible_truncation)]
        {
            left.extend(scratch[..take].iter().map(|v| *v as f32));
            right.extend(scratch[block..block + take].iter().map(|v| *v as f32));
        }
    }
    (left, right)
}

/// A fresh device of `type_id` with `settings` (control id, value) applied.
fn device(type_id: &str, settings: &[(&str, f64)]) -> Box<dyn StockDevice> {
    let mut device = registry::build(type_id, RATE, 512)
        .unwrap_or_else(|| panic!("{type_id} is on the roster but was not built"));
    let spec = device.spec();
    for (id, value) in settings {
        let index = spec
            .index_of(id)
            .unwrap_or_else(|| panic!("{type_id} has no {id}"));
        device.set_param(index, *value);
    }
    device.settle();
    device
}

/// The energy at `hz` (Goertzel).
fn energy(x: &[f32], hz: f32) -> f64 {
    let k = std::f64::consts::TAU * f64::from(hz) / RATE;
    let c = 2.0 * k.cos();
    let (mut s1, mut s2) = (0.0_f64, 0.0_f64);
    for value in x {
        let s = f64::from(*value) + c * s1 - s2;
        s2 = s1;
        s1 = s;
    }
    (s1 * s1 + s2 * s2 - c * s1 * s2).max(0.0).sqrt()
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.max(1e-12).log10()
}

fn rms_db(x: &[f32]) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let mean = x.iter().map(|v| f64::from(*v) * f64::from(*v)).sum::<f64>() / x.len().max(1) as f64;
    db(mean.sqrt())
}

/// ⛔ What a held A4 sounds like through `out`: the octave above and below
/// against the fundamental, and the fundamental against what went in.
struct Octaves {
    up_db: f64,
    down_db: f64,
    fundamental_db: f64,
}

fn octaves(input: &[f32], (left, right): (&[f32], &[f32])) -> Octaves {
    let late = 72_000..;
    let at = |hz: f32| energy(&left[late.clone()], hz) + energy(&right[late.clone()], hz);
    let fundamental = at(440.0);
    Octaves {
        up_db: db(at(880.0) / fundamental.max(1e-12)),
        down_db: db(at(220.0) / fundamental.max(1e-12)),
        fundamental_db: db(fundamental / (2.0 * energy(&input[late.clone()], 440.0)).max(1e-12)),
    }
}

/// The tail 2.25–2.75 s after a quarter-second burst, in dBFS (the louder side).
fn tail_db((left, right): (&[f32], &[f32])) -> f64 {
    let window = 108_000..132_000;
    rms_db(&left[window.clone()]).max(rms_db(&right[window]))
}

// ─────────────────────────────────────────────────────────────────────────────
// Handscore's, bit for bit
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **The fingerprints of Handscore's own `plugin/src/granular.rs`**, at seed
/// 11, over [`golden_input`] — taken from Handscore's code compiled unchanged
/// (TASK-378's scratch crate), and the same at every block size it was run at.
///
/// ⚠ **Taken on Windows, so held on Windows.** The core calls the platform's
/// `cos`, `sin`, `exp`, `powf` and `sqrt`, and glibc rounds some of them
/// differently in the last place from Windows' runtime: Handscore's code built
/// on Linux makes Linux's bits, not these (the M3 closeout's `ci:linux`,
/// 2026-10-31). Every platform holds what the fingerprint also meant — the
/// same bits at every block size — in the test below this one.
#[cfg(target_os = "windows")]
const GOLDEN: [(f32, u64); 3] = [
    (0.25, 0xe1ed_72b5_ae14_66c4),
    (0.7, 0x0f23_e3de_0022_7537),
    (1.0, 0x1fcf_c267_8843_be5c),
];

/// The core at `amount` over [`golden_input`], at seed 11, in blocks of
/// `block`: its fingerprint.
fn the_core_at(amount: f32, block: usize) -> u64 {
    let input = golden_input();
    let mut core = Granular::new(RATE_F32, 11);
    let (mut left, mut right) = (input.clone(), input);
    for (l, r) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
        core.process(amount, l, r);
    }
    fingerprint(&left, &right)
}

#[cfg(target_os = "windows")]
#[test]
fn the_core_is_handscores_granular_bit_for_bit() {
    for (amount, wanted) in GOLDEN {
        for block in [256, 100] {
            assert_eq!(
                the_core_at(amount, block),
                wanted,
                "at {amount} in blocks of {block} the core is not Handscore's Granular"
            );
        }
    }
}

/// ⛔ **The same bits at every block size, on every platform** — what
/// Handscore's fingerprints held besides themselves, asked where they can't be.
#[test]
fn the_core_makes_the_same_bits_at_every_block_size() {
    for amount in [0.25, 0.7, 1.0] {
        let whole = the_core_at(amount, 256);
        for block in [100, 1, 64, 1_024] {
            assert_eq!(
                the_core_at(amount, block),
                whole,
                "⛔⛔ at {amount} the core made other bits in blocks of {block} than in blocks of 256"
            );
        }
    }
}

#[test]
fn the_device_carries_the_lanes_and_changes_nothing_on_the_way() {
    // ⛔ The device at 70 % under project seed 5 is the core at 0.7 under the
    // seed the device derives — bit for bit, at a block size that is not the
    // core's piece size.
    let input = golden_input();
    let mut wash = device("granular_wash", &[("amount", 70.0)]);
    let got = through(wash.as_mut(), &input, 5, 100);
    let mut core = Granular::new(RATE_F32, seed_for(5));
    let (mut left, mut right) = (input.clone(), input);
    for (l, r) in left.chunks_mut(512).zip(right.chunks_mut(512)) {
        core.process(0.7, l, r);
    }
    assert_eq!(
        fingerprint(&got.0, &got.1),
        fingerprint(&left, &right),
        "the device is not its core"
    );
}

#[test]
fn at_nought_it_is_not_there_and_a_new_seed_re_rolls_it() {
    let input = golden_input();
    let mut off = device("granular_wash", &[("amount", 0.0)]);
    let (left, right) = through(off.as_mut(), &input, 3, 128);
    assert!(
        left.iter()
            .chain(&right)
            .zip(input.iter().chain(&input))
            .all(|(a, b)| a.to_bits() == b.to_bits()),
        "at 0 % the wash touched the signal"
    );
    let once = through(device("granular_wash", &[]).as_mut(), &input, 3, 128);
    let twice = through(device("granular_wash", &[]).as_mut(), &input, 3, 128);
    let other = through(device("granular_wash", &[]).as_mut(), &input, 4, 128);
    assert_eq!(
        fingerprint(&once.0, &once.1),
        fingerprint(&twice.0, &twice.1),
        "not the same twice"
    );
    assert_ne!(
        fingerprint(&once.0, &once.1),
        fingerprint(&other.0, &other.1),
        "the seed reached nothing"
    );
}

#[test]
fn its_face_reads_the_width_it_makes() {
    // ⚠ A centred tone in: dry it reads 1, through the wash at 100 % it reads
    // far wider — the measurement the `StereoField` face draws.
    let input = sine(440.0, 1.0, 0.5, 1.0);
    let read = |amount: f64| {
        let mut wash = device("granular_wash", &[("amount", amount)]);
        let _ = through(wash.as_mut(), &input, 0, 128);
        wash.correlation().expect("it measures one")
    };
    // ⚠ The presence half: a reading that never moved from zero would pass
    // the second line on its own.
    let dry = read(0.0);
    assert!(dry > 0.95, "untouched, a centred tone read {dry}");
    let wide = read(100.0);
    assert!(wide < 0.6, "the wash at 100 % read {wide}");
}

// ─────────────────────────────────────────────────────────────────────────────
// Its presets
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ The three named in `devices::wash`'s doc comment.
const PRESETS: [(&str, &str, f64); 3] = [
    ("Haze", "wavelyne:1:granular_wash:MjU", 25.0),
    ("Wash", "wavelyne:1:granular_wash:NTA", 50.0),
    ("Drown", "wavelyne:1:granular_wash:MTAw", 100.0),
];

#[test]
fn haze_wash_and_drown_each_parse_and_are_what_they_say() {
    for (name, line, amount) in PRESETS {
        let recipe = preset::from_recipe(line).unwrap_or_else(|error| panic!("{name}: {error}"));
        let mut wash = device("granular_wash", &[]);
        recipe
            .apply(wash.as_mut())
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(
            (wash.param(0) - amount).abs() < 1e-12,
            "{name} set {}",
            wash.param(0)
        );
        assert_eq!(
            preset::to_recipe(wash.as_ref()),
            line,
            "{name} does not write itself back"
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Why the three are kept, as facts
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ Wavelyne Pitch Delay set for the nearest it comes to a wash, at `pitch` semitones.
fn pitch_delay_wash(pitch: f64) -> Box<dyn StockDevice> {
    device(
        "pitch_delay",
        &[
            ("time", 1_200.0),
            ("grain_size", 300.0),
            ("density", 40.0),
            ("pitch", pitch),
            ("spread", 100.0),
            ("spray", 500.0),
            ("feedback", 75.0),
            ("pan_width", 100.0),
            ("filter", 20_000.0),
            ("mix", 100.0),
        ],
    )
}

/// The strip's Pitch Mod, as the strip runs it, at `amount`.
fn pitch_mod(amount: f64) -> StripFx {
    let mut strip = StripFx::new(RATE, 512);
    strip.set_param(PITCH_MOD, amount);
    strip.settle();
    strip
}

#[test]
fn the_wash_keeps_the_note_and_lays_both_octaves_round_it() {
    let held = sine(440.0, 3.0, 0.5, 3.0);
    let out = through(
        device("granular_wash", &[("amount", 100.0)]).as_mut(),
        &held,
        0,
        128,
    );
    let o = octaves(&held, (&out.0, &out.1));
    // Measured: up −3.6, down −11.6, fundamental −15.3.
    assert!(o.up_db > -10.0, "the octave up is {:.1} dB", o.up_db);
    assert!(o.down_db > -20.0, "the octave down is {:.1} dB", o.down_db);
    assert!(
        o.fundamental_db > -25.0,
        "the note itself is {:.1} dB",
        o.fundamental_db
    );
}

#[test]
fn pitch_delay_moves_its_whole_cloud_one_way() {
    let held = sine(440.0, 3.0, 0.5, 3.0);
    for pitch in [12.0, -12.0] {
        let out = through(pitch_delay_wash(pitch).as_mut(), &held, 0, 128);
        let o = octaves(&held, (&out.0, &out.1));
        // Measured: −74.5 and −74.3.
        assert!(
            o.fundamental_db < -50.0,
            "at {pitch} st the note survived at {:.1} dB",
            o.fundamental_db
        );
    }
    // And unshifted, a wash of it has no octave in it at all (measured −50.5).
    let out = through(pitch_delay_wash(0.0).as_mut(), &held, 0, 128);
    let o = octaves(&held, (&out.0, &out.1));
    assert!(
        o.up_db < -30.0,
        "Wavelyne Pitch Delay at 0 st shimmered: {:.1} dB",
        o.up_db
    );
}

#[test]
fn the_strips_pitch_mod_has_no_octave_down_and_dies_away() {
    let held = sine(440.0, 3.0, 0.5, 3.0);
    let out = through(&mut pitch_mod(1.0), &held, 0, 128);
    let o = octaves(&held, (&out.0, &out.1));
    // Measured: −73.1.
    assert!(
        o.down_db < -50.0,
        "Pitch Mod's octave down is {:.1} dB",
        o.down_db
    );

    let burst = sine(440.0, 0.25, 0.5, 3.0);
    let strip = through(&mut pitch_mod(1.0), &burst, 0, 128);
    let wash = through(
        device("granular_wash", &[("amount", 50.0)]).as_mut(),
        &burst,
        0,
        128,
    );
    // Measured: −93.2 against −29.2.
    assert!(
        tail_db((&strip.0, &strip.1)) < -70.0,
        "Pitch Mod still sounds two seconds on"
    );
    assert!(
        tail_db((&wash.0, &wash.1)) > -40.0,
        "the wash at 50 % is gone two seconds on"
    );
}
