//! ⛔⛔ **NEVER TWO OF THE SAME** — Phase M6, TASK-411 (PRD FR-119): every one of Freally
//! Handscore's studio processors that had a device of its kind on Wavelyne's roster, measured
//! against it, and the owner's rule applied (2026-11-04): *"the name stays, the better DSP goes
//! inside"* — Wavelyne's device keeps its name, its face and its presets; inside it, whichever
//! DSP measures better wins, **sound first** (aliasing, THD, the standard's test cases), **then
//! CPU, then latency**; the other's code is removed.
//!
//! ## The measurement (48 kHz, the test profile, 2026-11-04)
//!
//! Each pair was run through one harness (since replaced by this file): the roster's device built
//! through the registry and set by its controls, the studio's processor set by its settings, the
//! same signals into both. *Alias* is everything a bin-centred tone made that is not one of its
//! harmonics, up to 20 kHz, against the tone; *CPU* is the best of five over ten seconds of a
//! busy stereo signal, per 480-frame block (the machine was shared, so read the ratios); a
//! difference both sides keep under −120 dB, or under the standard's own tolerance, is a tie.
//!
//! | pair | measure | studio | Wavelyne | verdict |
//! |---|---|---|---|---|
//! | `eq` ↔ `Wavelyne EQ` / `Wavelyne Channel Strip` | RBJ cookbook, 7 cases (worst dB) | 0.0000 | 0.0000 / 0.0000 | tie |
//! | | THD+N, two bells, settled | −181.7 dB | −301.2 dB | tie (both under −120) |
//! | | a knob jumped while a tone plays: gain 0→+12 dB / 1→2 kHz (energy over 8 kHz) | −64.2 / −69.6 dB | −35.7 / −60.1 dB | **studio** |
//! | | CPU, four bands | 15.2 µs | 71.7 / 93.4 µs | studio |
//! | | latency | 0 | 0 | — |
//! | | | | | **the studio's EQ runs inside both** |
//! | `deesser` ↔ `Wavelyne De-Esser` | matched at 6.0 dB off the "s": voice under it / between | −0.046 / −0.009 dB | −0.084 / −0.005 dB | tie |
//! | | a cymbal's top taken (0 is right) | −1.46 dB | −2.07 dB | studio |
//! | | an "s" out of phase taken | −0.24 dB | 0.00 dB | both miss it |
//! | | THD+N of a 7 kHz tone being cut | −142.6 dB | −290.5 dB | tie |
//! | | CPU | 25.1 µs | 104.2 µs (142 split / 68 wide) | studio |
//! | | | | | **split: its band path inside `Wavelyne De-Esser`, its detector out** |
//! | `gate` ↔ `Wavelyne Gate` | a burst out of phase (side only) kept | **−80.0 dB (shut)** | −0.02 dB | **Wavelyne** |
//! | | first 2 ms of a burst kept | −0.86 dB | −2.18 dB (1 ms look-ahead), −7.40 (none) | studio |
//! | | noise taken while closed / chatter | −80.0 dB / 0 | −78.0 dB / 0 | tie |
//! | | THD+N open | −173.2 dB | −299.4 dB | tie |
//! | | CPU / latency | 4.9 µs / 0 | 225.9 µs / 48 | studio |
//! | | | | | **`Wavelyne Gate` kept — split listed** |
//! | `glue` ↔ `Wavelyne Bus Compressor` | measured ratio (4:1 asked) | 3.886 | 4.000 | **Wavelyne** |
//! | | THD+N at 100 Hz / 1 kHz, 1 ms attack | −43.6 / −63.4 dB | −50.9 / −87.4 dB | **Wavelyne** |
//! | | CPU / latency | 24.6 µs / 0 | 42.5 µs / 0 | studio |
//! | | | | | **`Wavelyne Bus Compressor` kept** |
//! | `saturation` (Tape) ↔ `Wavelyne Tape` | alias at 5 / 9.5 kHz, −6 dBFS, high drive | −69.8 / −40.0 dB | −119.4 / −98.3 dB | **Wavelyne** |
//! | `saturation` (Tube) ↔ `Wavelyne Tube Saturator` | the same | −57.9 / −37.8 dB | −114.0 / −96.8 dB | **Wavelyne** |
//! | `saturation` (Transistor) ↔ `Wavelyne Drive` | the same | −51.8 / −37.2 dB | −66.4 / −64.6 dB | **Wavelyne** |
//! | | CPU (Tape, Tube, Transistor) / latency | 152, 224, 181 µs / 74 | 585, 884, 630 µs / 98, 56, 56 | studio / Wavelyne |
//! | | | | | **all three kept; the studio's saturation and oversampler gone** |
//! | `limiter` ↔ `Wavelyne Limiter` | true peak out of a −1 dBTP ceiling (fs/4 at +6 then music at +9 dBTP), by BS.1770's own 4× meter | **≤ −1.0 (holds)** | **−0.924 (8×), −0.912 (4×): over** | **studio** |
//! | | the same, read at 16× | −0.776 dBTP | −0.907 / −0.893 dBTP | Wavelyne |
//! | | THD+N 6 dB into it, 100 Hz / 1 kHz | −57.1 / −87.3 dB | −49.5 / −112.5 dB | split |
//! | | CPU / latency | 39.1 µs / 72 | 153.0 µs / 100 (8×) | studio |
//! | | | | | **the studio's detector and hold inside `Wavelyne Limiter` — split listed**; after: −1.020 dBTP by the meter at 4× and 8×, −0.78 / −0.80 at 16×, 56 µs, 72 samples |
//! | `loudness` ↔ the LUFS meter | EBU 3341 #1–#5, 3342 #1–#4, 48 and 44.1 kHz (worst LU) | 0.020 | 0.024 | tie |
//! | | true peak against a 16× reference, 11.997 kHz | +0.086 dB | +0.171 dB | studio |
//! | | CPU a block / an integrated reading after an hour | 35.9 µs / 0.0 µs | 248.6 µs / 1,773 µs | studio |
//! | | | | | **the studio's meter is the LUFS meter** |
//! | `delay` ↔ `Wavelyne Delay` | first echo / repeat ratio | exact / −6.14 dB | exact / −6.14 dB | tie |
//! | | a fractional time (12000.5 samples): 10 kHz against 1 kHz | −1.99 dB | +0.00 dB | **Wavelyne** |
//! | | CPU / latency | 10.1 µs / 0 | 3,038.7 µs / 0 | studio, 300× |
//! | | | | | **`Wavelyne Delay` kept — split listed** |
//! | `reverb` ↔ `Wavelyne Reverb` | RT60 in the 1 kHz octave, 2.0 s asked | 1.984 s | 1.986 s | tie |
//! | | echo density reaching 0.9 | 73 ms | 65 ms | **Wavelyne** |
//! | | broadband RT60 (damping at its least) / third-octave spread / IACC | 1.996 s / 0.56 dB / 0.115 | 1.815 s / 1.11 dB / 0.291 | studio |
//! | | CPU / latency | 83.5 µs / 0 | 541.3 µs / 0 | studio |
//! | | | | | **`Wavelyne Reverb` kept — split listed** |
//! | `width` ↔ `Wavelyne Utility` | mono sum kept at 150 % / 0 % | −148.7 / −151.9 dB | exact | tie |
//! | | the side at 150 %, the side at 40 / 480 Hz folding at 120 Hz, the mid | exact, −38.28 / −0.034 dB, flat | the same | tie |
//! | | CPU, 150 % with the fold / latency | 5.6 µs / 0 | 92.5 µs / 0 | studio |
//! | | | | | **the studio's width and fold run inside `Wavelyne Utility`** |
//!
//! ## What each verdict did
//!
//! - **Inside the roster's device now**: the studio's EQ in `Wavelyne EQ` and `Wavelyne Channel Strip`
//!   (`devices::eq`); its width and bass mono in `Wavelyne Utility` (`devices::stereo`, the mid now
//!   never touched by the fold); its split band in `Wavelyne De-Esser` (`devices::dynamics`, the band's Q
//!   following the cut so it is exactly the bell it replaced); its limiter's detector (the
//!   BS.1770 meter's interpolator, at the panel's factor), margin and span-wide hold in
//!   `Wavelyne Limiter` (`devices::dynamics`), which the masters now limit through; its loudness
//!   meter as the Mixer's LUFS meter (`wavelyne-app/src/loudness.rs`).
//! - **Removed from the studio**: the de-esser, the gate, the glue compressor, the saturation and
//!   its oversampler, the limiter, the delay and the reverb.
//! - **Removed from Wavelyne**: `level::LoudnessMeter`, its K-weighting and `filter::Biquad`;
//!   `analysis::loudness` (its true peak and range); the SVF bands the two EQs ran; the crossover
//!   `Wavelyne Utility` folded with; the bell `Wavelyne De-Esser` redesigned every sample; the half-band
//!   oversamplers `Wavelyne Limiter` detected with.
//!
//! ⛔ **The tests below are the verdicts, kept**: each asks the device that stayed what the one
//! that left could do, and what it beat it at, with the numbers above as the bar. A test that
//! starts failing is a verdict to be made again, never a number to move.

#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::unwrap_used,
    clippy::expect_used,
    missing_docs
)]

use std::f64::consts::{PI, TAU};

use wavelyne_dsp::complex::Complex;
use wavelyne_dsp::device::{Block, Context, StockDevice};
use wavelyne_dsp::fft;
use wavelyne_dsp::filter::{Band, Svf};
use wavelyne_dsp::registry;
use wavelyne_dsp::testing::sine;
use wavelyne_studio::loudness::{measure, LoudnessMeter};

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
use wavelyne_tune as _;
use wavelyne_wavetable as _;

const RATE: f64 = 48_000.0;
const BLOCK: usize = 480;
/// The analysis length: a bin-centred tone is periodic in it, so a rectangular window is exact.
const N: usize = 1 << 16;

// ── The devices, built as the graph builds them ────────────────────────────────────────────────

fn device(type_id: &str, settings: &[(&str, f64)]) -> Box<dyn StockDevice> {
    let mut built = registry::build(type_id, RATE, BLOCK).expect(type_id);
    for (id, value) in settings {
        let index = index_of(&*built, id);
        built.set_param(index, *value);
    }
    built.settle();
    built
}

fn index_of(device: &dyn StockDevice, id: &str) -> usize {
    device
        .spec()
        .params
        .iter()
        .position(|p| p.id == id)
        .unwrap_or_else(|| panic!("{} has no {id}", device.spec().type_id))
}

fn run(device: &mut dyn StockDevice, left: &mut [f64], right: &mut [f64]) {
    let context = Context {
        sample_rate: RATE,
        tempo_bpm: 120.0,
        rolling: true,
        ..Context::default()
    };
    for (l, r) in left.chunks_mut(BLOCK).zip(right.chunks_mut(BLOCK)) {
        let mut block = Block {
            lanes: [l, r],
            notes: &[],
            context,
        };
        device.process(&mut block);
    }
}

// ── Signals and measures ───────────────────────────────────────────────────────────────────────

/// A sine on bin `k` of [`N`].
fn tone(k: usize, amp: f64, frames: usize) -> Vec<f64> {
    (0..frames)
        .map(|n| amp * (TAU * (k * (n % N)) as f64 / N as f64).sin())
        .collect()
}

struct Noise(u64);
impl Noise {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }
}

fn noise(seed: u64, frames: usize) -> Vec<f64> {
    let mut n = Noise(seed | 1);
    (0..frames).map(|_| n.next()).collect()
}

fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|v| v * v).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

fn db(power_ratio: f64) -> f64 {
    10.0 * power_ratio.max(1e-300).log10()
}

fn amp_db(amplitude: f64) -> f64 {
    20.0 * amplitude.abs().max(1e-300).log10()
}

/// The last [`N`] samples around bin `k` (odd): (THD+N, the non-harmonic part up to 20 kHz), dB
/// against the fundamental.
fn distortion(x: &[f64], k: usize) -> (f64, f64) {
    let mut data: Vec<Complex> = x[x.len() - N..]
        .iter()
        .map(|v| Complex::new(*v, 0.0))
        .collect();
    fft::transform(&mut data);
    let s: Vec<f64> = data[..=N / 2].iter().map(|c| c.norm_sqr()).collect();
    let fundamental = s[k];
    let total: f64 = s[1..].iter().sum();
    let top = (20_000.0 / RATE * N as f64) as usize;
    let mut audible: f64 = s[1..=top].iter().sum::<f64>() - fundamental;
    let mut m = 2;
    while m * k <= top {
        audible -= s[m * k];
        m += 1;
    }
    (
        db((total - fundamental) / fundamental),
        db(audible.max(0.0) / fundamental),
    )
}

/// [`distortion`] of `amp` at bin `k` through `device`, after `settle` seconds.
fn through(device: &mut dyn StockDevice, k: usize, amp: f64, settle: f64) -> (f64, f64) {
    let frames = (settle * RATE) as usize + N;
    let mut l = tone(k, amp, frames);
    let mut r = l.clone();
    run(device, &mut l, &mut r);
    distortion(&l, k)
}

/// `|H(f)|` in dB from an impulse response.
fn response_db(ir: &[f64], hz: f64) -> f64 {
    let w = TAU * hz / RATE;
    let (mut re, mut im) = (0.0, 0.0);
    for (n, h) in ir.iter().enumerate() {
        re += h * (w * n as f64).cos();
        im -= h * (w * n as f64).sin();
    }
    amp_db((re * re + im * im).sqrt())
}

fn impulse_response(device: &mut dyn StockDevice, frames: usize) -> (Vec<f64>, Vec<f64>) {
    let mut l = vec![0.0; frames];
    l[0] = 1.0;
    let mut r = l.clone();
    run(device, &mut l, &mut r);
    (l, r)
}

/// A busy signal: a few tones and noise, the right side the left upside down.
fn music(seconds: f64) -> (Vec<f64>, Vec<f64>) {
    let frames = (seconds * RATE) as usize;
    let mut a = Noise(7);
    let left = (0..frames)
        .map(|n| {
            let t = n as f64 / RATE;
            0.25 * (TAU * 110.0 * t).sin()
                + 0.15 * (TAU * 1370.0 * t).sin()
                + 0.08 * (TAU * 7900.0 * t).sin()
                + 0.05 * a.next()
        })
        .collect::<Vec<f64>>();
    let right = left.iter().map(|v| -v).collect();
    (left, right)
}

// ── EQ: the studio's, inside `Wavelyne EQ` and `Wavelyne Channel Strip` ─────────────────────────────────

#[derive(Clone, Copy, Debug)]
enum Kind {
    Bell,
    LowShelf,
    HighShelf,
    HighPass,
    LowPass,
}

/// The RBJ cookbook's `|H(f)|` in dB, in `f64`.
fn rbj_db(kind: Kind, f0: f64, gain_db: f64, q: f64, hz: f64) -> f64 {
    let a = 10f64.powf(gain_db / 40.0);
    let w0 = TAU * f0 / RATE;
    let (cos, sin) = (w0.cos(), w0.sin());
    let alpha = sin / (2.0 * q);
    let sa = 2.0 * a.sqrt() * alpha;
    let (b, aa) = match kind {
        Kind::Bell => (
            [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
            [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
        ),
        Kind::LowShelf => (
            [
                a * ((a + 1.0) - (a - 1.0) * cos + sa),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                a * ((a + 1.0) - (a - 1.0) * cos - sa),
            ],
            [
                (a + 1.0) + (a - 1.0) * cos + sa,
                -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                (a + 1.0) + (a - 1.0) * cos - sa,
            ],
        ),
        Kind::HighShelf => (
            [
                a * ((a + 1.0) + (a - 1.0) * cos + sa),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                a * ((a + 1.0) + (a - 1.0) * cos - sa),
            ],
            [
                (a + 1.0) - (a - 1.0) * cos + sa,
                2.0 * ((a - 1.0) - (a + 1.0) * cos),
                (a + 1.0) - (a - 1.0) * cos - sa,
            ],
        ),
        Kind::HighPass => (
            [(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        ),
        Kind::LowPass => (
            [(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        ),
    };
    let w = TAU * hz / RATE;
    let eval = |c: [f64; 3]| {
        let re = c[0] + c[1] * w.cos() + c[2] * (2.0 * w).cos();
        let im = -c[1] * w.sin() - c[2] * (2.0 * w).sin();
        (re * re + im * im).sqrt()
    };
    amp_db(eval(b) / eval(aa))
}

/// The worst `|measured − expected|` on a twelfth-octave grid from `from` Hz to 20 kHz, wherever
/// the expected response is above −60 dB.
fn worst_against(ir: &[f64], from: f64, expected: &dyn Fn(f64) -> f64) -> f64 {
    let mut worst: f64 = 0.0;
    let mut hz = from;
    while hz <= 20_000.0 {
        let want = expected(hz);
        if want > -60.0 {
            worst = worst.max((response_db(ir, hz) - want).abs());
        }
        hz *= 2f64.powf(1.0 / 12.0);
    }
    worst
}

/// `Wavelyne EQ` with band 1 as given and the other three flat.
fn eq(kind: Kind, hz: f64, gain: f64, q: f64) -> Box<dyn StockDevice> {
    let shape = match kind {
        Kind::HighPass => 0.0,
        Kind::LowShelf => 1.0,
        Kind::Bell => 2.0,
        Kind::HighShelf => 3.0,
        Kind::LowPass => 4.0,
    };
    device(
        "eq",
        &[
            ("shape1", shape),
            ("freq1", hz),
            ("gain1", gain),
            ("q1", q),
            ("gain2", 0.0),
            ("gain3", 0.0),
            ("gain4", 0.0),
        ],
    )
}

const FLAT_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// A device's settings, by control id.
type Settings = &'static [(&'static str, f64)];

/// One `Wavelyne Channel Strip` case: the cookbook kind and corner, gain and Q, and how it is set.
type HiltCase = (Kind, f64, f64, f64, Settings);

/// One saturator: its type id, how it is driven, and the bars at 5 and 9.5 kHz.
type SaturatorCase = (&'static str, Settings, f64, f64);

/// One EBU case: its name, the steps of its signal, what the standard says, integrated or range.
type EbuCase = (&'static str, &'static [(f64, f64)], f64, bool);

/// ⛔ **Both EQs land on the cookbook**, as the studio's did and the SVFs they ran did.
#[test]
fn the_equalisers_land_on_the_cookbook() {
    for (kind, hz, gain, q) in [
        (Kind::Bell, 1000.0, 6.0, 1.0),
        (Kind::Bell, 100.0, -9.0, 2.0),
        (Kind::Bell, 12_000.0, 9.0, 0.7),
        (Kind::LowShelf, 200.0, 6.0, FLAT_Q),
        (Kind::HighShelf, 5000.0, -6.0, FLAT_Q),
        (Kind::HighPass, 80.0, 0.0, FLAT_Q),
        (Kind::LowPass, 10_000.0, 0.0, FLAT_Q),
    ] {
        let (ir, _) = impulse_response(&mut *eq(kind, hz, gain, q), 1 << 15);
        let off = worst_against(&ir, 20.0, &|probe| rbj_db(kind, hz, gain, q, probe));
        assert!(
            off < 0.001,
            "Wavelyne EQ's {kind:?} at {hz} Hz is {off} dB off the cookbook"
        );
    }
    // `Wavelyne Channel Strip`: its low-mid bell, its shelves and its high-pass — which is always in, at
    // its 16 Hz where a case does not move it, and is part of what is expected.
    let channel_strip_cases: [HiltCase; 4] = [
        (
            Kind::Bell,
            1000.0,
            6.0,
            1.0,
            &[
                ("low_mid_freq", 1000.0),
                ("low_mid_gain", 6.0),
                ("mid_q", 1.0),
            ],
        ),
        (
            Kind::LowShelf,
            200.0,
            6.0,
            FLAT_Q,
            &[("low_freq", 200.0), ("low_gain", 6.0)],
        ),
        (
            Kind::HighShelf,
            5000.0,
            -6.0,
            FLAT_Q,
            &[("high_freq", 5000.0), ("high_gain", -6.0)],
        ),
        (Kind::HighPass, 80.0, 0.0, FLAT_Q, &[("high_pass", 80.0)]),
    ];
    for (kind, hz, gain, q, settings) in channel_strip_cases {
        let (ir, _) = impulse_response(&mut *device("channel_strip", settings), 1 << 15);
        let off = worst_against(&ir, 40.0, &|probe| {
            let parked = if matches!(kind, Kind::HighPass) {
                0.0
            } else {
                rbj_db(Kind::HighPass, 16.0, 0.0, FLAT_Q, probe)
            };
            rbj_db(kind, hz, gain, q, probe) + parked
        });
        assert!(
            off < 0.001,
            "Wavelyne Channel Strip's {kind:?} is {off} dB off the cookbook"
        );
    }
}

/// ⛔ **A knob moved while a tone plays does not click** — where the studio's EQ won. The SVF
/// bands `Wavelyne EQ` ran took a new value at a block's edge: a gain jumped from 0 to +12 dB put
/// −35.7 dB over 8 kHz, a frequency jumped an octave −60.1 dB. The studio's glide: −64.2, −69.6.
#[test]
fn a_knob_turned_on_the_equaliser_glides_rather_than_clicks() {
    let k = 1365; // ≈ 1 kHz
    for (jump, id, before, after, bar) in [
        ("gain 0 → +12 dB", "gain1", 0.0, 12.0, -62.0),
        ("frequency 1 → 2 kHz", "freq1", 1000.0, 2000.0, -67.0),
    ] {
        let gain = if id == "gain1" { before } else { 12.0 };
        let freq = if id == "freq1" { before } else { 1000.0 };
        let mut eq = eq(Kind::Bell, freq, gain, 1.0);
        let input = tone(k, 0.5, 72_000);
        let (mut l, mut r) = (input.clone(), input);
        let at = 48_000;
        run(&mut *eq, &mut l[..at], &mut r[..at]);
        let index = index_of(&*eq, id);
        eq.set_param(index, after);
        run(&mut *eq, &mut l[at..], &mut r[at..]);
        let mut a = Svf::new(Band::high_pass(8000.0, 0.54), RATE);
        let mut b = Svf::new(Band::high_pass(8000.0, 1.31), RATE);
        let high: Vec<f64> = l.iter().map(|v| b.process(a.process(*v))).collect();
        let click = amp_db(rms(&high[at..at + 4_800]) / (0.5 / 2f64.sqrt()));
        assert!(
            click < bar,
            "a {jump} put {click:.1} dB over 8 kHz (the bar is {bar})"
        );
    }
    // And the noise floor stays where both had it: far under −120 dB.
    let (thdn, _) = through(&mut *eq(Kind::Bell, 1000.0, 6.0, 1.0), k, 0.5, 4.0);
    assert!(thdn < -150.0, "THD+N {thdn:.1} dB");
}

// ── De-esser: `Wavelyne De-Esser`'s detector, the studio's split band ───────────────────────────────────

/// A voice (150 Hz, harmonics to 3 kHz), "s" bursts (noise round 7 kHz), and the burst mask.
fn sibilant_voice() -> (Vec<f64>, Vec<f64>, Vec<bool>) {
    let frames = (4.0 * RATE) as usize;
    let mut voice = vec![0.0; frames];
    for (n, v) in voice.iter_mut().enumerate() {
        let t = n as f64 / RATE;
        let mut sum = 0.0;
        for h in 1..=20 {
            sum += (TAU * 150.0 * f64::from(h) * t).sin() / f64::from(h);
        }
        *v = 0.12 * sum;
    }
    let raw = noise(99, frames);
    let mut a = Svf::new(Band::band_pass(7000.0, 1.0), RATE);
    let mut b = Svf::new(Band::band_pass(7000.0, 1.0), RATE);
    let mut mask = vec![false; frames];
    let mut s = vec![0.0; frames];
    for n in 0..frames {
        let band = b.process(a.process(raw[n]));
        mask[n] = (n % 19_200) < 5_760; // 120 ms in every 400 ms
        if mask[n] {
            s[n] = 1.2 * band;
        }
    }
    (voice, s, mask)
}

fn band_rms(x: &[f64], mask: &[bool], want: bool, filter: &mut dyn FnMut(f64) -> f64) -> f64 {
    let (mut sum, mut count) = (0.0, 0usize);
    for (n, v) in x.iter().enumerate() {
        let y = filter(*v);
        if n > 48_000 && mask[n] == want {
            sum += y * y;
            count += 1;
        }
    }
    (sum / count.max(1) as f64).sqrt()
}

fn lows(x: &[f64], mask: &[bool], want: bool) -> f64 {
    let mut a = Svf::new(Band::low_pass(2500.0, 0.54), RATE);
    let mut b = Svf::new(Band::low_pass(2500.0, 1.31), RATE);
    band_rms(x, mask, want, &mut |v| b.process(a.process(v)))
}

fn highs(x: &[f64], mask: &[bool], want: bool) -> f64 {
    let mut a = Svf::new(Band::high_pass(5000.0, 0.54), RATE);
    let mut b = Svf::new(Band::high_pass(5000.0, 1.31), RATE);
    band_rms(x, mask, want, &mut |v| b.process(a.process(v)))
}

/// ⛔ **The "s" is taken and the voice left** — what the studio's de-esser did at matched
/// reduction (6.0 dB off the "s", −0.046 dB under it on the voice, −0.009 between), now with its
/// split band inside `Wavelyne De-Esser`.
#[test]
fn the_de_esser_takes_the_s_and_leaves_the_voice() {
    let (voice, s, mask) = sibilant_voice();
    let input: Vec<f64> = voice.iter().zip(&s).map(|(v, s)| v + s).collect();
    // ⚠ TASK-626: the Threshold is an absolute band level now (the patents file's D4 replaced the
    // detector whose Threshold measured the band's share of the sound), so the matched 6 dB is set
    // by Range with the "s" well over a −40 dB threshold, rather than by a share's threshold.
    let mut de_esser = device(
        "de_esser",
        &[
            ("threshold", -30.0),
            ("range", 8.0),
            ("frequency", 7000.0),
            ("width", 1.4),
            ("mode", 0.0),
        ],
    );
    let (mut l, mut r) = (input.clone(), input.clone());
    run(&mut *de_esser, &mut l, &mut r);
    let s_taken = amp_db(highs(&l, &mask, true) / highs(&input, &mask, true));
    let during = amp_db(lows(&l, &mask, true) / lows(&input, &mask, true));
    let between = amp_db(lows(&l, &mask, false) / lows(&input, &mask, false));
    println!(
        "De-Esser: \"s\" {s_taken:.2} dB, voice under it {during:.3} dB, between {between:.3} dB"
    );
    // ⚠ The studio's fixed band cut narrower here (−4.77 dB); its band's Q follows the cut now,
    // which is exactly the bell `Wavelyne De-Esser` had (−5.99) — see `devices::dynamics::DeEsser`.
    assert!(s_taken < -5.5, "only {s_taken:.2} dB came off the \"s\"");
    assert!(
        during.abs() < 0.1,
        "the voice moved {during:.3} dB under an \"s\""
    );
    assert!(
        between.abs() < 0.02,
        "the voice moved {between:.3} dB between them"
    );
    let (thdn, _) = through(
        &mut *device("de_esser", &[("threshold", -40.0)]),
        9557,
        0.3,
        1.0,
    );
    assert!(
        thdn < -120.0,
        "a 7 kHz tone being cut came out with THD+N {thdn:.1} dB"
    );
}

// ── Gate: `Wavelyne Gate` kept ────────────────────────────────────────────────────────────────────

/// ⛔ **A part on the side alone opens it** — where the studio's gate failed outright: it heard
/// the mono sum, so a burst out of phase between the channels (a stereo synth, a wide double) was
/// shut at −80 dB. `Wavelyne Gate` hears each channel. And it shuts, and holds clean, as the
/// studio's did.
#[test]
fn the_noise_gate_opens_on_a_part_out_of_phase_and_shuts_on_the_noise() {
    let frames = (4.0 * RATE) as usize;
    let floor = noise(5, frames);
    let t = sine(1000.0, 0.25, frames, RATE);
    let (period, on) = (24_000, 7_200);
    let gate = || {
        device(
            "gate",
            &[
                ("threshold", -40.0),
                ("hysteresis", 6.0),
                ("ratio_down", 50.0),
                ("attack", 0.5),
                ("hold", 20.0),
                ("release", 50.0),
                ("floor", -80.0),
            ],
        )
    };
    for anti in [false, true] {
        let sign = if anti { -1.0 } else { 1.0 };
        let l: Vec<f64> = (0..frames)
            .map(|n| floor[n] * 0.001 * 3f64.sqrt() + if n % period < on { t[n] } else { 0.0 })
            .collect();
        let r: Vec<f64> = l.iter().map(|v| sign * v).collect();
        let mut device = gate();
        let lat = device.latency_samples() as usize;
        let (mut ol, mut or) = (l.clone(), r.clone());
        run(&mut *device, &mut ol, &mut or);
        let (mut kept, mut was, mut shut, mut noise_in) = (0.0, 0.0, 0.0, 0.0);
        for n in period..frames - lat {
            let phase = n % period;
            let out = ol[n + lat].powi(2) + or[n + lat].powi(2);
            let into = l[n].powi(2) + r[n].powi(2);
            if phase < on {
                kept += out;
                was += into;
            } else if phase > on + 7_200 && phase < period - 480 {
                shut += out;
                noise_in += into;
            }
        }
        let (kept, shut) = (db(kept / was), db(shut / noise_in));
        let how = if anti { "out of phase" } else { "in phase" };
        assert!(kept > -0.1, "a burst {how} came through at {kept:.2} dB");
        assert!(
            shut < -70.0,
            "the noise between the bursts was taken only {shut:.2} dB"
        );
    }
    let (thdn, _) = through(&mut *gate(), 137, 0.25, 1.0);
    assert!(
        thdn < -120.0,
        "open, a 100 Hz tone came out with THD+N {thdn:.1} dB"
    );
}

// ── Glue: `Wavelyne Bus Compressor` kept ────────────────────────────────────────────────────────────────

/// ⛔ **It compresses at the ratio it says, and cleaner** — the studio's glue measured 3.886 for
/// 4:1 and −43.6 / −63.4 dB of THD+N at 100 Hz / 1 kHz with a 1 ms attack.
#[test]
fn the_bus_compressor_holds_its_ratio_and_stays_clean() {
    let bus_compressor = |threshold: f64, attack: f64| {
        device(
            "bus_compressor",
            &[
                ("threshold", threshold),
                ("ratio", 1.0),
                ("attack", attack),
                ("release", 0.0),
                ("knee", 2.0),
            ],
        )
    };
    let level_out = |peak_db: f64| {
        let x = sine(1000.0, 10f64.powf(peak_db / 20.0), 96_000, RATE);
        let (mut l, mut r) = (x.clone(), x);
        run(&mut *bus_compressor(-30.0, 10.0), &mut l, &mut r);
        amp_db(rms(&l[48_000..]))
    };
    let ratio = 10.0 / (level_out(-2.0) - level_out(-12.0));
    assert!((ratio - 4.0).abs() < 0.05, "4:1 measured {ratio:.3}:1");
    let (low, _) = through(&mut *bus_compressor(-20.0, 1.0), 137, 0.5, 1.0);
    let (mid, _) = through(&mut *bus_compressor(-20.0, 1.0), 1365, 0.5, 1.0);
    assert!(
        low < -47.0,
        "THD+N at 100 Hz {low:.1} dB (the studio's glue: −43.6)"
    );
    assert!(
        mid < -80.0,
        "THD+N at 1 kHz {mid:.1} dB (the studio's glue: −63.4)"
    );
}

// ── Saturation: `Wavelyne Tape`, `Wavelyne Tube Saturator`, `Wavelyne Drive` kept ────────────────────

/// ⛔ **What a hard-driven tone makes that is not a harmonic stays out of the band** — the studio's
/// saturation, at 4×, let −69.8 / −40.0 dB (Tape), −57.9 / −37.8 (Tube) and −51.8 / −37.2
/// (Transistor) through at 5 / 9.5 kHz.
#[test]
fn the_saturators_keep_their_aliases_out_of_the_band() {
    let cases: [SaturatorCase; 3] = [
        (
            "tape",
            &[
                ("input", 18.0),
                ("wow", 0.0),
                ("flutter", 0.0),
                ("hiss", -120.0),
            ],
            -110.0,
            -93.0,
        ),
        ("tube_saturator", &[("drive", 24.0)], -105.0, -90.0),
        ("drive", &[("drive", 24.0)], -60.0, -58.0),
    ];
    for (type_id, settings, bar_5k, bar_9k) in cases {
        for (k, bar) in [(6827, bar_5k), (12_971, bar_9k)] {
            let (_, alias) = through(&mut *device(type_id, settings), k, 0.5, 3.0);
            let hz = k as f64 * RATE / N as f64;
            assert!(
                alias < bar,
                "{type_id} at {hz:.0} Hz: {alias:.1} dB of aliases (the bar is {bar})"
            );
        }
    }
}

// ── Limiter: `Wavelyne Limiter` kept, and the masters' ────────────────────────────────────────

/// An independent 16× true-peak reading: a 64-zero-crossing Blackman-windowed sinc.
fn true_peak_16x(x: &[f64]) -> f64 {
    const PHASES: usize = 16;
    const HALF: usize = 32;
    let taps: Vec<Vec<f64>> = (0..PHASES)
        .map(|p| {
            (0..2 * HALF)
                .map(|j| {
                    let t = j as f64 - HALF as f64 + 1.0 - p as f64 / PHASES as f64;
                    let sinc = if t.abs() < 1e-12 {
                        1.0
                    } else {
                        (PI * t).sin() / (PI * t)
                    };
                    let u = (t + HALF as f64) / (2.0 * HALF as f64);
                    let w = 0.42 - 0.5 * (TAU * u).cos() + 0.08 * (2.0 * TAU * u).cos();
                    sinc * w.max(0.0)
                })
                .collect()
        })
        .collect();
    let mut peak: f64 = 0.0;
    for n in HALF..x.len() - HALF {
        for row in &taps {
            let v: f64 = row
                .iter()
                .enumerate()
                .map(|(j, tap)| tap * x[n + j + 1 - HALF])
                .sum();
            peak = peak.max(v.abs());
        }
    }
    peak
}

/// ⛔ **No point between the samples goes over the ceiling, by BS.1770's own meter** — the test
/// the studio's limiter passed and `Wavelyne Limiter` failed (−0.924 dBTP at 8×, −0.912 at 4×,
/// out of a −1 dBTP ceiling) until its detector and hold were the studio's. ⚠ Read at 16×, both
/// go over (−0.78 / −0.80 dBTP now; the old oversampler's −0.91 was nearer) — a finding listed
/// for the owner, guarded here so it cannot grow.
#[test]
fn the_true_peak_limiter_holds_its_ceiling_between_the_samples() {
    let (m, _) = music(3.0);
    let gain = 10f64.powf(9.0 / 20.0) / true_peak_16x(&m);
    let mut left: Vec<f64> = (0..24_000)
        .map(|n| 2.0 * (PI / 2.0 * n as f64 + PI / 4.0).sin())
        .collect();
    left.extend(m.iter().map(|v| v * gain));
    let mut right = vec![0.0; 24_000];
    right.extend(m.iter().map(|v| -0.8 * v * gain));
    for (oversample, factor) in [(2.0, 4), (3.0, 8)] {
        let mut ceiling = device(
            "limiter",
            &[
                ("ceiling", -1.0),
                ("release", 100.0),
                ("oversample", oversample),
            ],
        );
        let (mut l, mut r) = (left.clone(), right.clone());
        run(&mut *ceiling, &mut l, &mut r);
        let peak = amp_db(true_peak_16x(&l).max(true_peak_16x(&r)));
        assert!(
            peak <= -1.0 + 0.30,
            "{factor}×: read at 16×, a true peak of {peak:.3} dBTP left a −1 dBTP ceiling (the studio's: −0.776)"
        );
        let (lf, rf): (Vec<f32>, Vec<f32>) = l
            .iter()
            .zip(&r)
            .map(|(a, b)| (*a as f32, *b as f32))
            .unzip();
        let standard = f64::from(measure(&lf, &rf, RATE as f32).true_peak_db);
        println!(
            "Wavelyne Limiter {factor}×: by the meter {standard:.3} dBTP, at 16× {peak:.3} dBTP"
        );
        assert!(
            standard <= -1.0 + 0.005,
            "{factor}×: by BS.1770's own meter, {standard:.3} dBTP left a −1 dBTP ceiling"
        );
    }
    // ⚠ Under 6 dB of limiting: the studio's detector, now inside, measured −57.1 / −87.3 dB of
    // THD+N at 100 Hz / 1 kHz where the oversampler `Wavelyne Limiter` had measured −49.5 /
    // −112.5 — the split the Done block lists. The bars are the studio's, kept.
    let level = 10f64.powf(5.0 / 20.0);
    let (low, _) = through(
        &mut *device("limiter", &[("ceiling", -1.0), ("release", 100.0)]),
        137,
        level,
        2.0,
    );
    let (mid, _) = through(
        &mut *device("limiter", &[("ceiling", -1.0), ("release", 100.0)]),
        1365,
        level,
        2.0,
    );
    println!("Wavelyne Limiter THD+N 6 dB into it: 100 Hz {low:.1} dB, 1 kHz {mid:.1} dB");
    assert!(
        low < -52.0,
        "a 100 Hz tone came out with THD+N {low:.1} dB (the studio's: −57.1)"
    );
    assert!(
        mid < -80.0,
        "a 1 kHz tone came out with THD+N {mid:.1} dB (the studio's: −87.3)"
    );
}

// ── Loudness: the studio's meter is the LUFS meter ─────────────────────────────────────────────

/// A stereo 1 kHz sine in steps of (dBFS, seconds), at `rate`.
fn steps(parts: &[(f64, f64)], rate: f64) -> Vec<f32> {
    let mut out = Vec::new();
    let mut n = 0usize;
    for (level, seconds) in parts {
        let a = 10f64.powf(level / 20.0);
        for _ in 0..(seconds * rate).round() as usize {
            out.push((a * (TAU * 1000.0 * n as f64 / rate).sin()) as f32);
            n += 1;
        }
    }
    out
}

/// ⛔ **Every synthesisable EBU Tech 3341 and 3342 case**, at 48 and 44.1 kHz — what the meter the
/// Mixer had passed (`tests/loudness_reference.rs`, gone with it), and more: the studio's read
/// 0.020 LU from the worst of them, the one it replaced 0.024.
#[test]
fn the_lufs_meter_reads_every_ebu_case() {
    let cases: [EbuCase; 9] = [
        ("3341 #1", &[(-23.0, 20.0)], -23.0, true),
        ("3341 #2", &[(-33.0, 20.0)], -33.0, true),
        (
            "3341 #3",
            &[(-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0)],
            -23.0,
            true,
        ),
        (
            "3341 #4",
            &[
                (-72.0, 10.0),
                (-36.0, 10.0),
                (-23.0, 60.0),
                (-36.0, 10.0),
                (-72.0, 10.0),
            ],
            -23.0,
            true,
        ),
        (
            "3341 #5",
            &[(-26.0, 20.0), (-20.0, 20.1), (-26.0, 20.0)],
            -23.0,
            true,
        ),
        ("3342 #1", &[(-20.0, 20.0), (-30.0, 20.0)], 10.0, false),
        ("3342 #2", &[(-20.0, 20.0), (-15.0, 20.0)], 5.0, false),
        ("3342 #3", &[(-40.0, 20.0), (-20.0, 20.0)], 20.0, false),
        (
            "3342 #4",
            &[
                (-50.0, 20.0),
                (-35.0, 20.0),
                (-20.0, 20.0),
                (-35.0, 20.0),
                (-50.0, 20.0),
            ],
            15.0,
            false,
        ),
    ];
    for (name, parts, want, integrated) in cases {
        for rate in [48_000.0, 44_100.0] {
            let x = steps(parts, rate);
            let mut meter = LoudnessMeter::new(rate as f32);
            for chunk in x.chunks(BLOCK) {
                meter.push(chunk, chunk);
            }
            let got = if integrated {
                f64::from(meter.integrated())
            } else {
                f64::from(meter.range())
            };
            assert!(
                (got - want).abs() < 0.05,
                "{name} at {rate} Hz read {got:.3}, the standard says {want}"
            );
            if name == "3341 #1" {
                for (reading, label) in [
                    (meter.momentary(), "momentary"),
                    (meter.short_term(), "short-term"),
                ] {
                    assert!(
                        (f64::from(reading) + 23.0).abs() < 0.05,
                        "{label} read {reading}"
                    );
                }
            }
        }
    }
    // True peak against the 16× reference: Tech 3341's tolerance is +0.2 / −0.4 dB.
    let x: Vec<f64> = (0..96_000)
        .map(|n| 0.95 * (TAU * 11_997.0 * n as f64 / RATE + 0.3).sin())
        .collect();
    let reference = amp_db(true_peak_16x(&x));
    let f: Vec<f32> = x.iter().map(|v| *v as f32).collect();
    let got = f64::from(measure(&f, &f, RATE as f32).true_peak_db);
    assert!(
        (-0.4..=0.2).contains(&(got - reference)),
        "true peak {got:.3} against {reference:.3}"
    );
    // Silence reads as nothing, and a flat programme has no range.
    let silence = vec![0.0f32; 96_000];
    assert!(measure(&silence, &silence, RATE as f32).integrated <= wavelyne_studio::util::FLOOR_DB);
    let flat = steps(&[(-20.0, 30.0)], RATE);
    assert!(measure(&flat, &flat, RATE as f32).range.abs() < 0.1);
}

// ── Delay: `Wavelyne Delay` kept ────────────────────────────────────────────────────────────────

/// ⛔ **An echo between two samples keeps its top** — the studio's delay read the line along a
/// straight line between the samples, so an echo half a sample off lost 1.99 dB at 10 kHz;
/// `Wavelyne Delay`'s windowed-sinc head keeps it. And its echoes land on their time.
#[test]
fn the_digital_delay_lands_on_its_time_and_keeps_its_top() {
    let relay = |ms: f64| {
        device(
            "delay",
            &[
                ("time", ms),
                ("sync", 0.0),
                ("feedback", 50.0),
                ("diffusion", 0.0),
                ("duck", 0.0),
                ("low_cut", 20.0),
                ("high_cut", 20_000.0),
                ("mix", 100.0),
            ],
        )
    };
    let (h, _) = impulse_response(&mut *relay(250.0), 48_000);
    let loudest = |range: std::ops::Range<usize>| {
        range
            .max_by(|a, b| h[*a].abs().total_cmp(&h[*b].abs()))
            .unwrap()
    };
    let first = loudest(6_000..18_000);
    let second = loudest(first + 6_000..first + 18_000);
    assert_eq!(first, 12_000, "a 250 ms echo landed at sample {first}");
    let ratio = amp_db(h[second] / h[first]);
    assert!(
        (ratio + 6.14).abs() < 0.1,
        "a 50 % repeat came back {ratio:.3} dB down"
    );
    let (h, _) = impulse_response(&mut *relay(250.010_416_666), 24_000);
    let echo = &h[11_000..13_000];
    let tilt = response_db(echo, 10_000.0) - response_db(echo, 1_000.0);
    assert!(
        tilt.abs() < 0.1,
        "half a sample off, the echo's 10 kHz is {tilt:.3} dB from its 1 kHz"
    );
}

// ── Reverb: `Wavelyne Reverb` kept ─────────────────────────────────────────────────────────────────

fn rt60(ir: &[f64]) -> f64 {
    let mut edc = vec![0.0; ir.len()];
    let mut sum = 0.0;
    for n in (0..ir.len()).rev() {
        sum += ir[n] * ir[n];
        edc[n] = sum;
    }
    let total = edc[0];
    let (mut sx, mut sy, mut sxx, mut sxy, mut count) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (n, e) in edc.iter().enumerate() {
        let level = db(e / total);
        if (-35.0..=-5.0).contains(&level) {
            let t = n as f64 / RATE;
            sx += t;
            sy += level;
            sxx += t * t;
            sxy += t * level;
            count += 1.0;
        }
    }
    -60.0 / ((count * sxy - sx * sy) / (count * sxx - sx * sx))
}

/// Abel & Huang's normalised echo density: the first time, in ms, it reaches 0.9.
fn density_ms(ir: &[f64]) -> f64 {
    let start = ir.iter().position(|v| v.abs() > 1e-6).unwrap_or(0);
    let half = 480;
    let erfc = 0.317_310_507_862_914_1;
    let mut n = start + half;
    while n + half < ir.len() {
        let win = &ir[n - half..n + half];
        let w: Vec<f64> = (0..win.len())
            .map(|i| 0.5 - 0.5 * (TAU * i as f64 / win.len() as f64).cos())
            .collect();
        let wsum: f64 = w.iter().sum();
        let sigma = (win.iter().zip(&w).map(|(h, w)| w * h * h).sum::<f64>() / wsum).sqrt();
        let above: f64 = win
            .iter()
            .zip(&w)
            .filter(|(h, _)| h.abs() > sigma)
            .map(|(_, w)| w)
            .sum();
        if above / wsum / erfc >= 0.9 {
            return (n - start) as f64 * 1000.0 / RATE;
        }
        n += 48;
    }
    f64::INFINITY
}

/// ⛔ **It lasts as long as it says and fills in sooner** — a reverb's two test cases. The
/// studio's read 1.984 s in the 1 kHz octave for 2 s asked and reached full echo density in
/// 73 ms; `Wavelyne Reverb` 1.986 s and 65 ms.
#[test]
fn the_hall_reverb_lasts_as_long_as_it_says_and_fills_in_sooner() {
    let mut reverb = device(
        "reverb",
        &[
            ("decay", 2.0),
            ("predelay", 0.0),
            ("damping", 20.0),
            ("low_decay", 1.0),
            ("low_cut", 20.0),
            ("high_cut", 20_000.0),
            ("mix", 100.0),
        ],
    );
    let mut l = vec![0.0; (7.0 * RATE) as usize];
    l[0] = 1.0;
    let mut r = l.clone();
    run(&mut *reverb, &mut l, &mut r);
    let mono: Vec<f64> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)).collect();
    let mut a = Svf::new(Band::band_pass(1000.0, 1.41), RATE);
    let mut b = Svf::new(Band::band_pass(1000.0, 1.41), RATE);
    let octave: Vec<f64> = mono.iter().map(|v| b.process(a.process(*v))).collect();
    let decay = rt60(&octave);
    assert!(
        (decay - 2.0).abs() < 0.06,
        "2 s asked, {decay:.3} s in the 1 kHz octave"
    );
    let dense = density_ms(&mono);
    assert!(
        dense < 72.0,
        "full echo density only after {dense:.0} ms (the studio's: 73)"
    );
}

// ── Width: the studio's, inside `Wavelyne Utility` ───────────────────────────────────────────────

/// ⛔ **The mono sum is the input's own at every width, and the fold takes the side's lows and
/// nothing else** — what both did, now the studio's arithmetic inside `Wavelyne Utility`; and since
/// the fold no longer runs the mid through a crossover, a centred source comes out as it went in.
#[test]
fn gain_and_width_keeps_the_mono_sum_and_folds_only_the_side() {
    let (ml, _) = music(2.0);
    let mr: Vec<f64> = sine(147.0, 0.3, ml.len(), RATE)
        .iter()
        .zip(&ml)
        .map(|(a, b)| a - 0.3 * b)
        .collect();
    for width in [150.0, 0.0] {
        let mut utility = device("utility", &[("width", width)]);
        let (mut l, mut r) = (ml.clone(), mr.clone());
        run(&mut *utility, &mut l, &mut r);
        let err: Vec<f64> = (0..l.len())
            .map(|n| 0.5 * (l[n] + r[n]) - 0.5 * (ml[n] + mr[n]))
            .collect();
        let off = amp_db(rms(&err[4_800..]) / rms(&ml));
        assert!(off < -120.0, "at {width} % the mono sum moved {off:.1} dB");
    }
    let side_at = |hz: f64| {
        let mut utility = device("utility", &[("mono_below", 120.0)]);
        let s = sine(hz, 0.5, 96_000, RATE);
        let (mut l, mut r) = (s.clone(), s.iter().map(|v| -v).collect::<Vec<f64>>());
        run(&mut *utility, &mut l, &mut r);
        let side: Vec<f64> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a - b)).collect();
        amp_db(rms(&side[48_000..]) / rms(&s[48_000..]))
    };
    let (low, high) = (side_at(40.0), side_at(480.0));
    assert!(
        low < -35.0,
        "folding at 120 Hz left the side at 40 Hz {low:.2} dB"
    );
    assert!(
        high.abs() < 0.1,
        "folding at 120 Hz moved the side at 480 Hz {high:.3} dB"
    );
    let centred = sine(220.0, 0.5, 48_000, RATE);
    let mut utility = device("utility", &[("mono_below", 300.0)]);
    let (mut l, mut r) = (centred.clone(), centred.clone());
    run(&mut *utility, &mut l, &mut r);
    let moved = l
        .iter()
        .chain(&r)
        .zip(centred.iter().chain(&centred))
        .fold(0.0f64, |m, (a, b)| m.max((a - b).abs()));
    assert!(
        moved < 1e-6,
        "a centred source moved by {moved} through the fold"
    );
}

/// The kept devices' cost now, per 480-frame block, at the settings the table measured — printed,
/// never asserted (a shared machine's timings are not a gate):
/// `cargo test -p wavelyne-dsp --test never_two_of_the_same -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement to read, not a gate"]
fn print_what_the_kept_devices_cost() {
    let (left, right) = music(10.0);
    let blocks = (left.len() / BLOCK) as f64;
    let cases: [(&str, &[(&str, f64)]); 6] = [
        (
            "eq",
            &[
                ("shape1", 1.0),
                ("freq1", 120.0),
                ("gain1", 3.0),
                ("gain2", -4.0),
                ("freq2", 400.0),
                ("gain3", 5.0),
                ("freq3", 2500.0),
                ("shape4", 3.0),
                ("freq4", 8000.0),
                ("gain4", 2.0),
            ],
        ),
        (
            "channel_strip",
            &[
                ("low_gain", 3.0),
                ("low_mid_gain", -4.0),
                ("high_mid_gain", 5.0),
                ("high_gain", 2.0),
            ],
        ),
        ("de_esser", &[("mode", 0.0)]),
        ("de_esser", &[("mode", 1.0)]),
        ("utility", &[("width", 150.0), ("mono_below", 120.0)]),
        ("limiter", &[]),
    ];
    for (type_id, settings) in cases {
        let mut best = f64::MAX;
        for _ in 0..5 {
            let mut d = device(type_id, settings);
            let (mut l, mut r) = (left.clone(), right.clone());
            let start = std::time::Instant::now();
            run(&mut *d, &mut l, &mut r);
            best = best.min(start.elapsed().as_secs_f64() * 1e6 / blocks);
        }
        println!("{type_id} {settings:?}: {best:.2} µs a block");
    }
}

// ── The integration follow-ups (Phases M12–M14, 2026-11-14): each shared piece written once ─────
//
// ⛔ Where the builders of one phase wrote the same piece twice, ONE was kept and the other's
// code removed. These hold it: each unification is named here, and a second copy coming back
// fails the gate. ⚠ They read the source, because the pieces are the crate's own and not on its
// public face; the device-level checks beside them prove the behaviour.

/// A source file's code: what comes before its own test module (⚠ not a `mod tests;` line, which
/// only names a file).
fn code(source: &str) -> &str {
    source
        .split("\n#[cfg(test)]\nmod tests {")
        .next()
        .unwrap_or(source)
}

#[test]
fn every_shared_piece_is_written_once() {
    // ⛔ One planned transform: the short-time transform (and through it Wavelyne Resonance,
    // Noise Reduction, Transient Split, the EQ's linear phase …) and the convolver read
    // `fft::Plan`'s tables; neither works its twiddles out again every hop.
    for (file, source) in [
        ("stft.rs", include_str!("../src/stft.rs")),
        ("convolve.rs", include_str!("../src/convolve.rs")),
    ] {
        let code = code(source);
        assert!(
            !code.contains("fft::transform("),
            "{file} runs the unplanned transform"
        );
        assert!(code.contains("plan.forward("), "{file} lost its plan");
    }

    // ⛔ One set of mirrored gain computers (`devices::dynamics`): no device mirrors
    // `gain_reduction_db` about a threshold itself.
    for (file, source) in [
        (
            "compressor.rs",
            include_str!("../src/devices/dynamics/compressor.rs"),
        ),
        ("multiband.rs", include_str!("../src/devices/multiband.rs")),
        ("gate.rs", include_str!("../src/devices/dynamics/gate.rs")),
        (
            "bus_compressor.rs",
            include_str!("../src/devices/dynamics/bus_compressor.rs"),
        ),
        (
            "de_esser.rs",
            include_str!("../src/devices/dynamics/de_esser.rs"),
        ),
        (
            "limiter.rs",
            include_str!("../src/devices/dynamics/limiter.rs"),
        ),
    ] {
        let code = code(source);
        for (at, _) in code.match_indices("gain_reduction_db(") {
            let call: String = code[at..].chars().take(120).collect();
            assert!(
                !call.contains("mul_add(") && !call.contains("+ under"),
                "{file} mirrors the gain computer itself: {call}"
            );
        }
    }
    let mirrors = code(include_str!("../src/devices/dynamics/mod.rs"));
    for helper in [
        "fn upward_gain_db(",
        "fn expansion_below_db(",
        "fn expansion_above_db(",
    ] {
        assert!(mirrors.contains(helper), "dynamics/mod.rs lost {helper}");
    }

    // ⛔ One crossover (`crate::crossover`): Wavelyne Limiter's and Wavelyne Transient Shaper's
    // bands split on it, never on a tree of their own.
    for (file, source) in [
        (
            "limiter.rs",
            include_str!("../src/devices/dynamics/limiter.rs"),
        ),
        (
            "transient_shaper.rs",
            include_str!("../src/devices/dynamics/transient_shaper.rs"),
        ),
    ] {
        let code = code(source);
        assert!(
            code.contains("crate::crossover::"),
            "{file} splits on its own"
        );
        assert!(
            !code.contains("LinkwitzRiley") && !code.contains("mod bands"),
            "{file} has a crossover of its own again"
        );
    }

    // ⛔ One multiband engine: Wavelyne Compressor's Three-Band style is Wavelyne Multiband's.
    let compressor = code(include_str!("../src/devices/dynamics/compressor.rs"));
    assert!(compressor.contains("crate::devices::multiband::"));
    assert!(compressor.contains("self.three_band.process("));

    // ⛔ One tape engine: Wavelyne Room's tape loop re-records through Wavelyne Tape's machine
    // and wanders on its transport.
    let room = code(include_str!("../src/devices/space/room.rs"));
    assert!(
        room.contains("tape_machine::"),
        "the room's tape is its own"
    );
    assert!(
        !room.contains("fn saturate(") && !room.contains("Wobble"),
        "the room's tape loop has a saturation or a wobble of its own again"
    );
}

#[test]
fn the_compressors_three_band_style_is_the_multibands_engine() {
    // ⛔ Device against device: Wavelyne Compressor at Three-Band and Wavelyne Multiband split
    // at the style's corners (88 Hz, 2.5 kHz), each band down and up at the same ratio, knee,
    // threshold and times, sound the same. ⚠ Not to the bit: the compressor's bands hear its
    // side-chain, whose high-pass (at its 20 Hz floor) the multiband has none of.
    let (threshold, ratio, knee, attack, release) = (-30.0, 3.0, 6.0, 5.0, 150.0);
    let mut compressor = device(
        "compressor",
        &[
            ("style", 10.0),
            ("threshold", threshold),
            ("ratio", ratio),
            ("knee", knee),
            ("attack", attack),
            ("release", release),
        ],
    );
    let per_band: Vec<(String, f64)> = ["band1", "band2", "band3"]
        .iter()
        .flat_map(|band| {
            [
                ("threshold", threshold),
                ("ratio_down", ratio),
                ("ratio_up", ratio),
                ("knee", knee),
                ("attack", attack),
                ("release", release),
            ]
            .map(|(control, value)| (format!("{band}_{control}"), value))
        })
        .collect();
    let mut settings = vec![
        ("bands", 3.0),
        ("crossover_1", 88.0),
        ("crossover_2", 2_500.0),
    ];
    settings.extend(per_band.iter().map(|(id, value)| (id.as_str(), *value)));
    let mut multiband = device("multiband", &settings);
    assert_eq!(compressor.latency_samples(), multiband.latency_samples());
    let (left, right) = music(3.0);
    let (mut a_left, mut a_right) = (left.clone(), right.clone());
    let (mut b_left, mut b_right) = (left.clone(), right.clone());
    run(&mut *compressor, &mut a_left, &mut a_right);
    run(&mut *multiband, &mut b_left, &mut b_right);
    let from = RATE as usize;
    let difference: Vec<f64> = a_left[from..]
        .iter()
        .zip(&b_left[from..])
        .map(|(a, b)| a - b)
        .collect();
    let apart = amp_db(rms(&difference) / rms(&b_left[from..]));
    let moved: Vec<f64> = b_left[from..]
        .iter()
        .zip(&left[from..])
        .map(|(b, x)| b - x)
        .collect();
    let worked = amp_db(rms(&moved) / rms(&left[from..]));
    assert!(
        worked > -30.0,
        "the bands did little ({worked:.1} dB), so agreeing proves little"
    );
    assert!(
        apart < -50.0,
        "the style and the multiband are {apart:.1} dB apart"
    );
}
