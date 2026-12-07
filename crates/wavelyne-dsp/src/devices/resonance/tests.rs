//! ⛔⛔ **Wavelyne Resonance, proved** — TASK-631's and TASK-632's *Verify* lines, each feature
//! of the two references' register rows, and the design-arounds D2 and D3 pinned.

use super::balance::{self, Layout};
use super::curve::{Curve, Listen, Node, NodeShape};
use super::{controls, frames_at, reading, Resonance, BASE_FRAMES};
use crate::analysis::{band_of, BANDS, BAND_CENTRES_HZ};
use crate::complex::Complex;
use crate::device::{Block, Context, StockDevice, CHANNELS, READINGS};
use crate::filter::{Band, Svf};
use crate::registry;
use crate::testing::render_stereo;

const RATE: f64 = 48_000.0;

/// The device through its own door, its controls applied, prepared and settled.
fn resonance(controls: &[(&str, f64)]) -> Resonance {
    let spec = registry::find("resonance").expect("Wavelyne Resonance is on the roster");
    let mut device = Resonance::new(spec);
    for (id, value) in controls {
        let index = spec
            .index_of(id)
            .unwrap_or_else(|| panic!("Resonance has no control {id}"));
        device.set_param(index, *value);
    }
    device.prepare(RATE, 512);
    device.settle();
    device
}

/// ⛔ **Pink noise at `db` dBFS RMS**, seeded — Voss-McCartney's three-pole approximation.
fn pink(frames: usize, db: f64, seed: u64) -> Vec<f64> {
    let mut dice = crate::rng::stream(seed, "test/resonance-pink");
    let (mut b0, mut b1, mut b2) = (0.0, 0.0, 0.0);
    let raw: Vec<f64> = (0..frames)
        .map(|_| {
            let white = dice.bipolar();
            b0 = 0.997_00 * b0 + white * 0.099_046;
            b1 = 0.963_00 * b1 + white * 0.296_040;
            b2 = 0.575_00 * b2 + white * 1.052_680;
            b0 + b1 + b2 + white * 0.184_500
        })
        .collect();
    scaled_to(&raw, db)
}

/// `signal` brought to `db` dBFS RMS.
fn scaled_to(signal: &[f64], db: f64) -> Vec<f64> {
    let rms = rms(signal);
    let wanted = crate::level::from_db(db);
    signal.iter().map(|x| x * wanted / rms.max(1e-12)).collect()
}

/// The RMS of `signal`.
fn rms(signal: &[f64]) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let mean = signal.iter().map(|x| x * x).sum::<f64>() / signal.len().max(1) as f64;
    mean.sqrt()
}

/// `signal` through one band of the crate's own filter core.
fn through(signal: &[f64], band: Band) -> Vec<f64> {
    let mut filter = Svf::new(band, RATE);
    signal.iter().map(|x| filter.process(*x)).collect()
}

/// ⛔ The planted resonance of TASK-631's *Verify*: 3.2 kHz, Q 20, +12 dB.
fn planted(signal: &[f64]) -> Vec<f64> {
    through(signal, Band::bell(3_200.0, 20.0, 12.0))
}

/// A sine.
fn sine(hz: f64, amplitude: f64, frames: usize) -> Vec<f64> {
    crate::testing::sine(hz, amplitude, frames, RATE)
}

/// ⛔ **The averaged power spectrum** of `signal` (4 096-point Hann frames, half overlapped),
/// and each bin's width in Hz.
fn spectrum(signal: &[f64]) -> (Vec<f64>, f64) {
    const N: usize = 4_096;
    let window: Vec<f64> = (0..N)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let t = n as f64 / N as f64;
            0.5 * (1.0 - (core::f64::consts::TAU * t).cos())
        })
        .collect();
    let mut power = vec![0.0; N / 2 + 1];
    let mut frames = 0.0;
    let mut at = 0;
    let mut buffer = vec![Complex::ZERO; N];
    while at + N <= signal.len() {
        for n in 0..N {
            buffer[n] = Complex::new(signal[at + n] * window[n], 0.0);
        }
        crate::fft::transform(&mut buffer);
        for (bin, slot) in power.iter_mut().enumerate() {
            *slot += buffer[bin].norm_sqr();
        }
        frames += 1.0;
        at += N / 2;
    }
    for slot in &mut power {
        *slot /= frames;
    }
    #[allow(clippy::cast_precision_loss)]
    (power, RATE / N as f64)
}

/// ⛔ **Each third-octave band's power** in `signal`, from [`spectrum`].
fn bands(signal: &[f64]) -> [f64; BANDS] {
    let (power, bin_hz) = spectrum(signal);
    let mut out = [0.0; BANDS];
    for (bin, p) in power.iter().enumerate().skip(1) {
        #[allow(clippy::cast_precision_loss)]
        if let Some(band) = band_of(bin as f64 * bin_hz) {
            out[band] += p;
        }
    }
    out
}

/// The power of `signal` between `low` and `high` Hz.
fn power_between(signal: &[f64], low: f64, high: f64) -> f64 {
    let (power, bin_hz) = spectrum(signal);
    power
        .iter()
        .enumerate()
        .filter(|(bin, _)| {
            #[allow(clippy::cast_precision_loss)]
            let hz = *bin as f64 * bin_hz;
            (low..=high).contains(&hz)
        })
        .map(|(_, p)| p)
        .sum()
}

/// ⛔ **`input` and what came out, aligned**: the output moved back by the latency, both cut to
/// what follows `settle` seconds of the output.
fn aligned<'a>(
    input: &'a [f64],
    output: &'a [f64],
    latency: usize,
    settle: f64,
) -> (&'a [f64], &'a [f64]) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let skip = (settle * RATE) as usize;
    let end = output.len().min(input.len() + latency);
    (&input[skip..end - latency], &output[skip + latency..end])
}

/// `(left, right)` through `device` with `key` on its side-chain, in blocks of `block`.
fn render_keyed(
    device: &mut dyn StockDevice,
    main: (&[f64], &[f64]),
    key: (&[f64], &[f64]),
    block: usize,
) -> (Vec<f64>, Vec<f64>) {
    let frames = main.0.len();
    let (mut left, mut right) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
    let mut at = 0;
    while at < frames {
        let take = block.min(frames - at);
        let mut lanes: Vec<f64> = main.0[at..at + take]
            .iter()
            .chain(&main.1[at..at + take])
            .copied()
            .collect();
        let context = Context {
            sample_rate: RATE,
            rolling: true,
            ..Context::default()
        };
        let mut frame = Block::split(&mut lanes, context);
        device.process_keyed(&mut frame, [&key.0[at..at + take], &key.1[at..at + take]]);
        left.extend_from_slice(&lanes[..take]);
        right.extend_from_slice(&lanes[take..]);
        at += take;
    }
    (left, right)
}

/// dB of a power ratio.
fn db(ratio: f64) -> f64 {
    crate::level::power_to_db(ratio)
}

// ─────────────────────────────────────────────────────────────────────────────
// The controls
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn every_control_index_names_the_registry_control_at_that_position() {
    let spec = registry::find("resonance").expect("on the roster");
    for (index, id) in [
        (controls::MODE, "mode"),
        (controls::AMOUNT, "amount"),
        (controls::PRECISION, "precision"),
        (controls::PROMINENCE, "prominence"),
        (controls::UNMASK, "unmask"),
        (controls::SUBDUE, "subdue"),
        (controls::MIX, "mix"),
        (controls::MAKEUP, "makeup"),
        (controls::ATTACK, "attack"),
        (controls::RELEASE, "release"),
        (controls::RANGE, "range"),
        (controls::FOCUS, "focus"),
        (controls::CHARACTER, "character"),
        (controls::PRECISION_TILT, "precision_tilt"),
        (controls::ATTACK_TILT, "attack_tilt"),
        (controls::RELEASE_TILT, "release_tilt"),
        (controls::SPECTRAL_LEAN, "spectral_lean"),
        (controls::LISTENING_LEVEL, "listening_level"),
        (controls::LIFT_SHARE, "lift_share"),
        (controls::LOW_FREQUENCY, "low_freq"),
        (controls::HIGH_FREQUENCY, "high_freq"),
        (controls::PROCESSING, "processing"),
        (controls::STEREO_LINK, "stereo_link"),
        (controls::STEREO_LEAN, "stereo_lean"),
        (controls::SIDECHAIN, "sidechain"),
        (controls::LISTEN, "listen"),
        (controls::QUALITY, "quality"),
        (controls::UPDATE_RATE, "update_rate"),
        (controls::DELTA, "delta"),
        (controls::INPUT, "input"),
        (controls::OUTPUT, "output"),
        (controls::BYPASS, "bypass"),
    ] {
        assert_eq!(spec.params[index].id, id, "index {index}");
    }
    assert_eq!(spec.params.len(), controls::COUNT);
}

#[test]
fn no_label_is_one_of_the_references_own_control_names() {
    // ⛔ `m12-builders.md` › *Labels of ours*: the references' control sets are never shown.
    let spec = registry::find("resonance").expect("on the roster");
    let theirs = [
        "Depth",
        "Sharpness",
        "Selectivity",
        "Recover",
        "Tame",
        "Brighten",
        "Boost",
        "Bias",
        "Detail",
        "Max Cut",
        "Soft",
        "Hard",
    ];
    for param in spec.params {
        assert!(
            !theirs.contains(&param.name),
            "{} is a reference's label",
            param.name
        );
        for choice in param.choices {
            assert!(!theirs.contains(choice), "{choice} is a reference's label");
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Smooth (TASK-631)
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ The planted resonance through `device`: (cut at 3.2 kHz in dB, worst move elsewhere in dB).
fn planted_cut(device: &mut Resonance) -> (f64, f64) {
    let clean = pink(RATE as usize * 4, -20.0, 31);
    let input = planted(&clean);
    let (output, _) = render_stereo(device, &input, &input, 512);
    let latency = device.latency_samples() as usize;
    let (input, output) = aligned(&input, &output, latency, 1.0);
    let cut = db(power_between(output, 3_160.0, 3_240.0) / power_between(input, 3_160.0, 3_240.0));
    let (before, after) = (bands(input), bands(output));
    let mut worst = 0.0_f64;
    for band in 0..BANDS {
        let hz = BAND_CENTRES_HZ[band];
        // ⚠ Elsewhere: every band from 50 Hz to 16 kHz but the three around the resonance.
        if !(50.0..=16_000.0).contains(&hz) || (2_500.0..=4_000.0).contains(&hz) {
            continue;
        }
        worst = worst.max(db(after[band] / before[band]).abs());
    }
    (-cut, worst)
}

#[test]
fn a_planted_resonance_on_pink_noise_is_cut_by_nine_db_and_the_rest_moves_under_half_a_db() {
    // ⛔⛔ TASK-631's *Verify*: 3.2 kHz, Q 20, +12 dB on pink noise, cut by at least 9 dB while
    // the broadband level elsewhere moves less than 0.5 dB — at Amount 100 %, the rest default.
    let mut device = resonance(&[("amount", 100.0)]);
    let (cut, worst) = planted_cut(&mut device);
    eprintln!("the planted resonance: cut {cut:.2} dB; elsewhere at most {worst:.2} dB");
    assert!(cut >= 9.0, "the resonance was cut by only {cut:.2} dB");
    assert!(worst < 0.5, "a band elsewhere moved by {worst:.2} dB");
}

#[test]
fn smooth_leaves_a_sound_with_no_resonance_alone() {
    // ⛔ § F-42: never cut what is not ringing. Pink noise, every band from 50 Hz to 16 kHz.
    for character in [0.0, 1.0] {
        let mut device = resonance(&[("amount", 100.0), ("character", character)]);
        let input = pink(RATE as usize * 4, -20.0, 7);
        let (output, _) = render_stereo(&mut device, &input, &input, 512);
        let latency = device.latency_samples() as usize;
        let (input, output) = aligned(&input, &output, latency, 1.0);
        let (before, after) = (bands(input), bands(output));
        for band in 0..BANDS {
            let hz = BAND_CENTRES_HZ[band];
            if !(50.0..=16_000.0).contains(&hz) {
                continue;
            }
            let moved = db(after[band] / before[band]);
            assert!(
                moved.abs() < 0.5,
                "character {character}: pink noise moved {moved:.2} dB at {hz} Hz"
            );
        }
    }
}

#[test]
fn a_resonance_is_cut_only_while_it_rings() {
    // ⛔ A tone standing 20 dB over pink noise for one second, then gone: the cut is there
    // while it sounds and gone a release later.
    let frames = RATE as usize * 3;
    let noise = pink(frames, -24.0, 3);
    let tone = sine(3_200.0, 0.2, frames);
    let input: Vec<f64> = noise
        .iter()
        .zip(&tone)
        .enumerate()
        .map(|(n, (x, t))| if n < RATE as usize { x + t } else { *x })
        .collect();
    let mut device = resonance(&[("amount", 100.0)]);
    // ⚠ The cut where the tone rings: the deepest of the bins around 3.2 kHz.
    let at_tone = |device: &Resonance| {
        let bin = (3_200.0 / (RATE / 2_048.0)).round() as usize;
        device.last_gains(0)[bin - 3..=bin + 3]
            .iter()
            .map(|gain| crate::level::to_db(*gain))
            .fold(0.0, f64::min)
    };
    let (mut during, mut after) = (Vec::new(), Vec::new());
    for (index, chunk) in input.chunks(480).enumerate() {
        let _ = render_stereo(&mut device, chunk, chunk, 480);
        let cut = at_tone(&device);
        let seconds = index as f64 * 480.0 / RATE;
        if (0.5..1.0).contains(&seconds) {
            during.push(cut);
        }
        // ⚠ Half a second after the tone stops (the latency and Release, 80 ms, well past).
        if seconds >= 1.5 {
            after.push(cut);
        }
    }
    // ⚠ Averaged over each stretch: the noise left behind has its own rare one-frame peaks, and
    // a frame of one is not a cut that stayed.
    let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len() as f64;
    let (during, after) = (mean(&during), mean(&after));
    assert!(during < -10.0, "the ringing tone was cut by {during:.2} dB");
    assert!(
        after > -0.5,
        "a cut of {after:.2} dB stayed where the tone had rung"
    );
}

#[test]
fn delta_nulls_with_the_output_against_the_input() {
    // ⛔ TASK-631's *Verify*: Delta is what was taken away, so the output and the delta sum to
    // the input, latency-aligned — in both modes, at a part Mix and with Makeup.
    for mode in [0.0, 1.0] {
        let settings = [
            ("mode", mode),
            ("amount", 120.0),
            ("mix", 70.0),
            ("makeup", 3.0),
        ];
        let clean = pink(RATE as usize * 2, -18.0, 11);
        let left = planted(&clean);
        let right = pink(RATE as usize * 2, -22.0, 12);
        let mut plain = resonance(&settings);
        let mut delta = resonance(&[settings.as_slice(), &[("delta", 1.0)]].concat());
        let (a_left, a_right) = render_stereo(&mut plain, &left, &right, 480);
        let (b_left, b_right) = render_stereo(&mut delta, &left, &right, 480);
        let latency = plain.latency_samples() as usize;
        let mut worst = 0.0_f64;
        for n in latency..left.len() {
            worst = worst
                .max((a_left[n] + b_left[n] - left[n - latency]).abs())
                .max((a_right[n] + b_right[n] - right[n - latency]).abs());
        }
        assert!(
            worst < 1e-9,
            "mode {mode}: output + delta missed the input by {worst:.2e}"
        );
        // ⚠ And the delta is not silence: something WAS taken away.
        assert!(
            rms(&b_left[latency..]) > 1e-3,
            "mode {mode}: the delta was silent"
        );
    }
}

#[test]
fn every_quality_declares_the_latency_it_has_and_none_is_zero() {
    // ⛔ TASK-631's *Verify*, latency per mode measured = declared; and D2/D3: no zero-latency
    // mode, low latency a shorter transform at the full rate.
    for (quality, frame) in BASE_FRAMES.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let mut device = resonance(&[("quality", quality as f64)]);
        let declared = device.latency_samples() as usize;
        assert_eq!(declared, *frame, "Quality {quality} declared {declared}");
        assert!(declared > 0);
        let measured = crate::testing::measure_latency(&mut device, 32_768).expect("an impulse");
        assert_eq!(measured, declared, "Quality {quality} measured {measured}");
    }
    assert!(BASE_FRAMES[0] < BASE_FRAMES[1] && BASE_FRAMES[1] < BASE_FRAMES[2]);
    // ⚠ The same hertz per bin at every rate.
    assert_eq!(frames_at(44_100.0), BASE_FRAMES);
    assert_eq!(frames_at(96_000.0), BASE_FRAMES.map(|frame| frame * 2));
    assert_eq!(frames_at(192_000.0), BASE_FRAMES.map(|frame| frame * 4));
}

#[test]
fn quality_moved_on_the_audio_thread_moves_the_declared_latency() {
    let spec = registry::find("resonance").expect("on the roster");
    let mut device = resonance(&[]);
    assert_eq!(device.latency_samples(), 2_048);
    device.set_param(controls::QUALITY, 0.0);
    assert_eq!(device.latency_samples(), 256);
    device.set_param(controls::QUALITY, 2.0);
    assert_eq!(device.latency_samples(), 4_096);
    // ⚠ And the impulse agrees after the move.
    let measured = crate::testing::measure_latency(&mut device, 32_768).expect("an impulse");
    assert_eq!(measured, 4_096);
    assert_eq!(spec.params[controls::QUALITY].choices.len(), 3);
}

#[test]
fn gentle_is_level_independent_and_firm_cuts_a_quiet_sound_less() {
    // ⛔ The two characters: Gentle cuts a resonance the same at any level; Firm, measuring a
    // rise from a fixed level at the least, leaves a quiet one nearly alone.
    let cut_at = |character: f64, level_db: f64| {
        let clean = pink(RATE as usize * 3, level_db, 21);
        let input = planted(&clean);
        let mut device = resonance(&[("amount", 100.0), ("character", character)]);
        let (output, _) = render_stereo(&mut device, &input, &input, 512);
        let (input, output) = aligned(&input, &output, 2_048, 1.0);
        -db(power_between(output, 3_160.0, 3_240.0) / power_between(input, 3_160.0, 3_240.0))
    };
    let (gentle_loud, gentle_quiet) = (cut_at(0.0, -16.0), cut_at(0.0, -56.0));
    assert!(
        (gentle_loud - gentle_quiet).abs() < 1.0,
        "Gentle cut {gentle_loud:.2} dB loud and {gentle_quiet:.2} dB quiet"
    );
    let (firm_loud, firm_quiet) = (cut_at(1.0, -16.0), cut_at(1.0, -56.0));
    assert!(
        firm_loud > 6.0,
        "Firm cut only {firm_loud:.2} dB of a loud resonance"
    );
    assert!(
        firm_quiet < firm_loud - 4.0,
        "Firm cut {firm_quiet:.2} dB quiet against {firm_loud:.2} dB loud"
    );
}

#[test]
fn prominence_decides_what_counts_as_a_resonance() {
    // ⛔ How far a peak must stand out: at 20 dB the +12 dB resonance is left; at 2 it is cut.
    let (high, _) = planted_cut(&mut resonance(&[("amount", 100.0), ("prominence", 20.0)]));
    let (low, _) = planted_cut(&mut resonance(&[("amount", 100.0), ("prominence", 2.0)]));
    assert!(high < 1.0, "a 20 dB Prominence still cut {high:.2} dB");
    assert!(low > 9.0, "a 2 dB Prominence cut only {low:.2} dB");
}

#[test]
fn amount_and_range_set_how_deep() {
    // ⛔ Amount scales the cut; Range is its floor.
    let (half, _) = planted_cut(&mut resonance(&[("amount", 50.0)]));
    let (full, _) = planted_cut(&mut resonance(&[("amount", 100.0)]));
    let (double, _) = planted_cut(&mut resonance(&[("amount", 200.0)]));
    let (ranged, _) = planted_cut(&mut resonance(&[("amount", 200.0), ("range", 4.0)]));
    assert!(
        half < full && full < double,
        "{half:.2} < {full:.2} < {double:.2} dB"
    );
    assert!(ranged < 5.0, "a 4 dB Range let {ranged:.2} dB through");
}

/// ⛔ The cut Smooth settles on per bin of channel 0, for a resonance planted at `q`.
fn settled_cut(controls: &[(&str, f64)], q: f64) -> Vec<f64> {
    let clean = pink(RATE as usize * 2, -20.0, 5);
    let input = through(&clean, Band::bell(3_200.0, q, 12.0));
    let mut device = resonance(controls);
    let _ = render_stereo(&mut device, &input, &input, 512);
    device
        .last_gains(0)
        .iter()
        .map(|gain| -crate::level::to_db(*gain))
        .collect()
}

/// How many bins of `cut` are cut by more than a quarter of its deepest.
fn width_of(cut: &[f64]) -> usize {
    let deepest = cut.iter().copied().fold(0.0, f64::max);
    cut.iter().filter(|value| **value > 0.25 * deepest).count()
}

#[test]
fn precision_narrows_the_cut_and_deepens_it() {
    // ⛔ Higher Precision: narrower and deeper.
    let loose = settled_cut(&[("amount", 100.0), ("precision", 0.0)], 8.0);
    let sharp = settled_cut(&[("amount", 100.0), ("precision", 100.0)], 8.0);
    let deepest = |cut: &[f64]| cut.iter().copied().fold(0.0, f64::max);
    assert!(
        width_of(&sharp) < width_of(&loose),
        "Precision 100 cut {} bins, 0 cut {}",
        width_of(&sharp),
        width_of(&loose)
    );
    assert!(deepest(&sharp) > deepest(&loose));
}

#[test]
fn focus_moves_precision_and_prominence_together() {
    // ⛔ One control over both: +100 % is Precision +50 and Prominence +6 dB.
    let focused = settled_cut(
        &[("amount", 100.0), ("focus", 100.0), ("prominence", 5.0)],
        20.0,
    );
    let by_hand = settled_cut(
        &[
            ("amount", 100.0),
            ("precision", 100.0),
            ("prominence", 11.0),
        ],
        20.0,
    );
    for (a, b) in focused.iter().zip(&by_hand) {
        assert!((a - b).abs() < 1e-9, "{a} against {b}");
    }
}

#[test]
fn the_tilts_lean_precision_attack_and_release_between_lows_and_highs() {
    // ⛔ Each tilt scales its control by up to an octave either way between 500 Hz and 2 kHz.
    let bin = |hz: f64| (hz / (RATE / 2_048.0)).round() as usize;
    let plain = resonance(&[]);
    let tilted = resonance(&[("attack_tilt", 100.0), ("release_tilt", -100.0)]);
    let (low, high) = (bin(200.0), bin(8_000.0));
    // ⚠ A larger fraction a hop is a quicker time.
    assert!(tilted.smooth.attack[high] > plain.smooth.attack[high]);
    assert!(tilted.smooth.attack[low] < plain.smooth.attack[low]);
    assert!(tilted.smooth.release[high] < plain.smooth.release[high]);
    assert!(tilted.smooth.release[low] > plain.smooth.release[low]);
    // ⚠ And Attack is quicker at the top untilted, as an ear expects.
    assert!(plain.smooth.attack[high] > plain.smooth.attack[low]);
    // ⚠ Precision's spread: tilted toward the highs, narrower there and wider in the lows.
    let sharp_highs = resonance(&[("precision", 0.0), ("precision_tilt", 100.0)]);
    let loose = resonance(&[("precision", 0.0)]);
    let span = |device: &Resonance, bin: usize| {
        let (low, high) = device.smooth.spread_span[bin];
        high - low
    };
    assert!(span(&sharp_highs, high) < span(&loose, high));
    assert!(span(&sharp_highs, low) >= span(&loose, low));
}

#[test]
fn attack_and_release_move_the_cut_at_their_times() {
    // ⛔ A tone switched on over noise: a quick Attack cuts it within a few frames, a slow one
    // takes far longer; then a slow Release holds the cut longer than a quick one.
    let frames = RATE as usize * 2;
    let noise = pink(frames, -24.0, 9);
    let tone = sine(3_200.0, 0.2, frames);
    let input: Vec<f64> = noise
        .iter()
        .zip(&tone)
        .enumerate()
        .map(|(n, (x, t))| {
            if (24_000..72_000).contains(&n) {
                x + t
            } else {
                *x
            }
        })
        .collect();
    let trace = |attack: f64, release: f64| -> Vec<f64> {
        let mut device = resonance(&[("amount", 100.0), ("attack", attack), ("release", release)]);
        input
            .chunks(240)
            .map(|chunk| {
                let _ = render_stereo(&mut device, chunk, chunk, 240);
                device.reduction_db().unwrap_or(0.0)
            })
            .collect()
    };
    // The first chunk index where the cut passes −6 dB.
    let reaches = |trace: &[f64], from: usize| trace.iter().skip(from).position(|cut| *cut < -6.0);
    let quick = trace(0.5, 80.0);
    let slow = trace(200.0, 80.0);
    let on = 24_000 / 240;
    let (quick_at, slow_at) = (
        reaches(&quick, on).expect("the quick attack cut"),
        reaches(&slow, on).expect("the slow attack cut"),
    );
    assert!(
        slow_at > quick_at + 4,
        "a 200 ms Attack reached −6 dB at {slow_at}, 0.5 ms at {quick_at}"
    );
    let short = trace(5.0, 10.0);
    let long = trace(5.0, 1_000.0);
    let off = 72_000 / 240 + 2_048 / 240 + 4;
    let lets_go = |trace: &[f64]| {
        trace
            .iter()
            .skip(off)
            .position(|cut| *cut > -3.0)
            .unwrap_or(usize::MAX)
    };
    assert!(
        lets_go(&long) > lets_go(&short) + 4,
        "a 1 s Release let go as soon as a 10 ms one"
    );
}

#[test]
fn readings_report_the_deepest_cut_and_where_it_is() {
    let mut device = resonance(&[("amount", 100.0)]);
    let _ = planted_cut(&mut device);
    let mut out = [0.0_f32; READINGS];
    assert!(device.readings(&mut out));
    assert!(
        out[reading::CUT_DB] < -6.0,
        "the deepest cut read {}",
        out[reading::CUT_DB]
    );
    assert!(
        (f64::from(out[reading::CUT_HZ]) - 3_200.0).abs() < 60.0,
        "the deepest cut sat at {} Hz",
        out[reading::CUT_HZ]
    );
    assert!(out[reading::INPUT_DB] > -30.0 && out[reading::OUTPUT_DB] > -30.0);
    assert!(
        out[reading::KEY_DB] <= -119.0,
        "no key, and the key meter read {}",
        out[reading::KEY_DB]
    );
    // ⚠ Cutting a resonance at 3.2 kHz darkens the sound a little: the brightness moves down.
    assert!(out[reading::BRIGHTNESS] < 0.0);
    let reported = device
        .reduction_db()
        .expect("Resonance reports a reduction");
    assert!((reported - f64::from(out[reading::CUT_DB])).abs() < 1e-3);
}

// ─────────────────────────────────────────────────────────────────────────────
// Stereo, the key, listening
// ─────────────────────────────────────────────────────────────────────────────

/// The cut at 3.2 kHz on each channel, dB, for a stereo pair.
fn stereo_cut(device: &mut Resonance, left: &[f64], right: &[f64]) -> [f64; 2] {
    let (out_left, out_right) = render_stereo(device, left, right, 512);
    let latency = device.latency_samples() as usize;
    [(left, out_left), (right, out_right)].map(|(input, output)| {
        let (input, output) = aligned(input, &output, latency, 1.0);
        -db(power_between(output, 3_160.0, 3_240.0) / power_between(input, 3_160.0, 3_240.0))
    })
}

#[test]
fn stereo_link_decides_whether_one_channel_s_resonance_cuts_the_other() {
    // ⛔ The resonance on the left only: unlinked, the right is untouched; linked, both move.
    let left = planted(&pink(RATE as usize * 3, -20.0, 41));
    let right = pink(RATE as usize * 3, -20.0, 42);
    let [l0, r0] = stereo_cut(
        &mut resonance(&[("amount", 100.0), ("stereo_link", 0.0)]),
        &left,
        &right,
    );
    assert!(
        l0 > 8.0,
        "unlinked, the left's resonance was cut {l0:.2} dB"
    );
    assert!(r0.abs() < 0.7, "unlinked, the right moved {r0:.2} dB");
    let [l1, r1] = stereo_cut(
        &mut resonance(&[("amount", 100.0), ("stereo_link", 100.0)]),
        &left,
        &right,
    );
    assert!(
        l1 > 3.0 && r1 > 3.0,
        "linked, left {l1:.2} dB and right {r1:.2} dB"
    );
}

#[test]
fn mid_side_works_on_the_middle_and_the_sides_apart() {
    // ⛔ A resonance only in the side signal: in Mid/Side, unlinked, the mid is untouched and the
    // side is cut.
    let mid = pink(RATE as usize * 3, -20.0, 51);
    let side = planted(&pink(RATE as usize * 3, -26.0, 52));
    let left: Vec<f64> = mid.iter().zip(&side).map(|(m, s)| m + s).collect();
    let right: Vec<f64> = mid.iter().zip(&side).map(|(m, s)| m - s).collect();
    let mut device = resonance(&[("amount", 100.0), ("processing", 1.0), ("stereo_link", 0.0)]);
    let (out_left, out_right) = render_stereo(&mut device, &left, &right, 512);
    let out_mid: Vec<f64> = out_left
        .iter()
        .zip(&out_right)
        .map(|(l, r)| 0.5 * (l + r))
        .collect();
    let out_side: Vec<f64> = out_left
        .iter()
        .zip(&out_right)
        .map(|(l, r)| 0.5 * (l - r))
        .collect();
    let cut = |input: &[f64], output: &[f64]| {
        let (input, output) = aligned(input, output, 2_048, 1.0);
        -db(power_between(output, 3_160.0, 3_240.0) / power_between(input, 3_160.0, 3_240.0))
    };
    let (mid_cut, side_cut) = (cut(&mid, &out_mid), cut(&side, &out_side));
    assert!(
        side_cut > 8.0,
        "the side's resonance was cut {side_cut:.2} dB"
    );
    assert!(mid_cut.abs() < 0.7, "the mid moved {mid_cut:.2} dB");
}

#[test]
fn stereo_lean_leans_the_processing_toward_one_channel() {
    // ⛔ The same resonance both sides; leaned fully left (−100 %), only the left is cut.
    let both = planted(&pink(RATE as usize * 3, -20.0, 61));
    let [left, right] = stereo_cut(
        &mut resonance(&[("amount", 100.0), ("stereo_lean", -100.0)]),
        &both,
        &both,
    );
    assert!(left > 8.0, "the leaned-to side was cut {left:.2} dB");
    assert!(right.abs() < 0.5, "the other side moved {right:.2} dB");
}

#[test]
fn the_key_drives_detection() {
    // ⛔ An external key: the main signal has no resonance, the key does — and the main is cut
    // where the key rings, while the same device unkeyed leaves it alone.
    let frames = RATE as usize * 3;
    let main = pink(frames, -20.0, 71);
    let key = planted(&pink(frames, -20.0, 72));
    let mut keyed = resonance(&[("amount", 100.0)]);
    let (out, _) = render_keyed(&mut keyed, (&main, &main), (&key, &key), 512);
    let (input, output) = aligned(&main, &out, 2_048, 1.0);
    let cut = -db(power_between(output, 3_160.0, 3_240.0) / power_between(input, 3_160.0, 3_240.0));
    assert!(
        cut > 6.0,
        "keyed by a resonance, the main was cut only {cut:.2} dB"
    );
    // ⚠ Sidechain off: the routed key is ignored.
    let mut ignoring = resonance(&[("amount", 100.0), ("sidechain", 0.0)]);
    let (out, _) = render_keyed(&mut ignoring, (&main, &main), (&key, &key), 512);
    let (input, output) = aligned(&main, &out, 2_048, 1.0);
    let cut = -db(power_between(output, 3_160.0, 3_240.0) / power_between(input, 3_160.0, 3_240.0));
    assert!(
        cut.abs() < 0.7,
        "with Sidechain off the key still cut {cut:.2} dB"
    );
    // ⚠ And the key meter reads the key.
    let mut out = [0.0_f32; READINGS];
    let _ = keyed.readings(&mut out);
    assert!(
        out[reading::KEY_DB] > -30.0,
        "the key meter read {}",
        out[reading::KEY_DB]
    );
    assert!(registry::takes_key("resonance") && keyed.takes_key());
}

#[test]
fn listen_plays_what_detection_hears() {
    // ⛔ Listen: the key, latency-aligned, when one is heard; the input otherwise.
    let frames = 24_000;
    let main = pink(frames, -20.0, 81);
    let key = sine(1_000.0, 0.3, frames);
    let mut device = resonance(&[("listen", 1.0)]);
    let (out, _) = render_keyed(&mut device, (&main, &main), (&key, &key), 480);
    for n in 2_048 + 64..frames {
        assert!(
            (out[n] - key[n - 2_048]).abs() < 1e-12,
            "sample {n} was not the key"
        );
    }
    let mut unkeyed = resonance(&[("listen", 1.0)]);
    let (out, _) = render_stereo(&mut unkeyed, &main, &main, 480);
    for n in 2_048..frames {
        assert!((out[n] - main[n - 2_048]).abs() < 1e-12);
    }
}

#[test]
fn bypass_is_the_input_latency_matched_while_the_processing_runs() {
    let input = planted(&pink(48_000, -20.0, 91));
    let mut device = resonance(&[("amount", 100.0), ("bypass", 1.0), ("input", 12.0)]);
    let (out, _) = render_stereo(&mut device, &input, &input, 480);
    for n in 2_048..input.len() {
        assert!(
            (out[n] - input[n - 2_048]).abs() < 1e-12,
            "sample {n} was not the input"
        );
    }
    // ⚠ The processing kept running: it has a cut ready.
    assert!(device.reduction_db().unwrap_or(0.0) < -3.0);
}

#[test]
fn makeup_lifts_only_the_processed_signal_and_output_everything() {
    let input = pink(24_000, -20.0, 93);
    let gain = |controls: &[(&str, f64)]| {
        let mut device = resonance(controls);
        let (out, _) = render_stereo(&mut device, &input, &input, 480);
        db(rms(&out[4_096..]).powi(2) / rms(&input[2_048..input.len() - 2_048]).powi(2))
    };
    assert!((gain(&[("makeup", 6.0)]) - 6.0).abs() < 0.3);
    assert!(gain(&[("makeup", 6.0), ("mix", 0.0)]).abs() < 0.1);
    assert!((gain(&[("output", -6.0), ("mix", 0.0)]) + 6.0).abs() < 0.1);
    // ⚠ Input is the first gain: before detection and before the dry side of the mix.
    assert!((gain(&[("input", 6.0), ("mix", 0.0)]) - 6.0).abs() < 0.1);
}

#[test]
fn update_rate_moves_how_often_the_cut_moves_and_every_rate_still_cuts() {
    // ⛔ Eco (a quarter-frame hop, detection every other frame), Normal (a quarter), High (an
    // eighth), Ultra (a sixteenth): the hop is the rate, the latency never moves, and the planted
    // resonance is cut at every one.
    for (rate, hop) in [(0.0, 512), (1.0, 512), (2.0, 256), (3.0, 128)] {
        let mut device = resonance(&[("amount", 100.0), ("update_rate", rate)]);
        assert_eq!(
            device.main[0][device.active].hop(),
            hop,
            "Update Rate {rate}"
        );
        assert_eq!(device.latency_samples(), 2_048);
        let (cut, worst) = planted_cut(&mut device);
        assert!(cut > 8.0, "Update Rate {rate} cut {cut:.2} dB");
        assert!(
            worst < 0.5,
            "Update Rate {rate} moved {worst:.2} dB elsewhere"
        );
    }
}

#[test]
fn every_quality_cuts_a_resonance_its_frame_can_resolve() {
    // ⚠ Low Latency's 256-sample frame has 187.5 Hz bins: a broad resonance (Q 4) it can see.
    for quality in [0.0, 1.0, 2.0] {
        let clean = pink(RATE as usize * 3, -20.0, 77);
        let input = through(&clean, Band::bell(3_200.0, 4.0, 12.0));
        let mut device = resonance(&[("amount", 100.0), ("quality", quality)]);
        let (output, _) = render_stereo(&mut device, &input, &input, 512);
        let latency = device.latency_samples() as usize;
        let (input, output) = aligned(&input, &output, latency, 1.0);
        let cut =
            -db(power_between(output, 3_000.0, 3_400.0) / power_between(input, 3_000.0, 3_400.0));
        assert!(
            cut > 4.0,
            "Quality {quality} cut a Q 4 resonance by {cut:.2} dB"
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The sensitivity curve
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn the_sensitivity_curve_steers_detection() {
    // ⛔ A low cut above the resonance switches detection off there; a bell raising sensitivity
    // makes a resonance count that the Prominence alone would have left.
    let blocked = Curve::of(&[Node {
        shape: NodeShape::LowCut,
        hz: 6_000.0,
        slope: 48,
        ..Node::bell(6_000.0, 0.0, 0.7)
    }]);
    let mut device = resonance(&[("amount", 100.0)]);
    assert!(device.load_state(&blocked.encode()));
    let (cut, _) = planted_cut(&mut device);
    assert!(
        cut < 1.0,
        "under a low cut the resonance was still cut {cut:.2} dB"
    );

    let keen = Curve::of(&[Node::bell(3_200.0, 18.0, 2.0)]);
    let mut device = resonance(&[("amount", 100.0), ("prominence", 20.0)]);
    assert!(device.load_state(&keen.encode()));
    let (cut, _) = planted_cut(&mut device);
    assert!(cut > 6.0, "a keener curve at 3.2 kHz cut only {cut:.2} dB");
}

#[test]
fn every_curve_shape_draws_what_it_says() {
    for shape in NodeShape::ALL {
        let node = Node {
            shape,
            hz: 1_000.0,
            db: 12.0,
            q: 1.0,
            ..Node::bell(1_000.0, 12.0, 1.0)
        };
        let (low, mid, high) = (
            node.db_at(100.0, RATE),
            node.db_at(1_000.0, RATE),
            node.db_at(10_000.0, RATE),
        );
        let ok = match shape {
            NodeShape::LowCut => low < -40.0 && high.abs() < 0.1,
            NodeShape::HighCut => high < -40.0 && low.abs() < 0.1,
            NodeShape::LowShelf => (low - 12.0).abs() < 0.5 && high.abs() < 0.5,
            NodeShape::HighShelf => (high - 12.0).abs() < 0.5 && low.abs() < 0.5,
            NodeShape::Bell => (mid - 12.0).abs() < 0.1 && low.abs() < 1.0 && high.abs() < 1.0,
            NodeShape::BandPass => mid.abs() < 0.1 && low < -15.0 && high < -15.0,
            NodeShape::BandReject => mid < -40.0 && low.abs() < 1.0 && high.abs() < 1.0,
            NodeShape::Tilt => low < -4.0 && high > 4.0 && mid.abs() < 1.0,
        };
        assert!(ok, "{shape:?}: {low:.2} / {mid:.2} / {high:.2} dB");
        // ⚠ Its own stereo lean: −1 reaches only the first channel.
        let leaned = Node {
            focus: -1.0,
            ..node
        };
        assert!((leaned.reach(0) - 1.0).abs() < 1e-12 && leaned.reach(1).abs() < 1e-12);
    }
}

#[test]
fn the_curve_round_trips_and_refuses_what_it_cannot_read_whole() {
    let nodes: Vec<Node> = NodeShape::ALL
        .iter()
        .enumerate()
        .map(|(at, shape)| Node {
            shape: *shape,
            #[allow(clippy::cast_precision_loss)]
            hz: 100.0 * (at + 1) as f64,
            db: -6.0,
            q: 2.0,
            slope: 36,
            focus: 0.5,
            listen: if at == 3 {
                Listen::Removed
            } else {
                Listen::Off
            },
            on: at != 5,
        })
        .collect();
    let curve = Curve::of(&nodes);
    assert_eq!(Curve::read(&curve.encode()), Some(curve));
    assert_eq!(
        Curve::read(b""),
        Some(Curve::default()),
        "the empty block is flat"
    );
    for refused in [
        &br#"{"version":2,"nodes":[]}"#[..],
        br#"{"version":1,"nodes":[{"shape":"spike","hz":100,"db":0,"q":1}]}"#,
        br#"{"version":1,"nodes":[{"shape":"bell","hz":5,"db":0,"q":1}]}"#,
        br#"{"version":1,"nodes":[{"shape":"bell","hz":100,"db":99,"q":1}]}"#,
        br#"{"version":1,"nodes":[{"shape":"bell","hz":100,"db":0,"q":1,"slope":13}]}"#,
        br#"{"version":1,"nodes":[{"shape":"bell","hz":100,"db":0,"q":1,"listen":"loud"}]}"#,
        b"not json",
    ] {
        assert_eq!(
            Curve::read(refused),
            None,
            "{}",
            String::from_utf8_lossy(refused)
        );
    }
    let nine = format!(
        r#"{{"version":1,"nodes":[{}]}}"#,
        [r#"{"shape":"bell","hz":100,"db":0,"q":1}"#; 9].join(",")
    );
    assert_eq!(
        Curve::read(nine.as_bytes()),
        None,
        "nine nodes is one too many"
    );
    // ⚠ A refused block keeps the curve the device had.
    let mut device = resonance(&[]);
    assert!(device.load_state(&curve.encode()));
    assert!(!device.load_state(b"not json"));
    assert_eq!(*device.curve(), curve);
    assert_eq!(device.recipe_leaves_out(), Some("sensitivityCurve"));
    assert!(device.load_state(b""));
    assert_eq!(device.recipe_leaves_out(), None);
}

#[test]
fn a_node_listened_to_plays_only_its_region() {
    // ⛔ Band listen: Dry plays the input inside the node's region; Removed plays only what is
    // cut there.
    let input = planted(&pink(RATE as usize * 3, -20.0, 101));
    let dry = Curve::of(&[Node {
        listen: Listen::Dry,
        ..Node::bell(1_000.0, 0.0, 4.0)
    }]);
    let mut device = resonance(&[("amount", 100.0)]);
    assert!(device.load_state(&dry.encode()));
    let (out, _) = render_stereo(&mut device, &input, &input, 512);
    let (input_a, out_a) = aligned(&input, &out, 2_048, 1.0);
    let inside = db(power_between(out_a, 950.0, 1_050.0) / power_between(input_a, 950.0, 1_050.0));
    let outside =
        db(power_between(out_a, 4_000.0, 8_000.0) / power_between(input_a, 4_000.0, 8_000.0));
    assert!(
        inside.abs() < 0.5,
        "inside the node's region the dry moved {inside:.2} dB"
    );
    assert!(outside < -20.0, "outside it, {outside:.2} dB was heard");

    let removed = Curve::of(&[Node {
        listen: Listen::Removed,
        ..Node::bell(3_200.0, 0.0, 4.0)
    }]);
    let mut device = resonance(&[("amount", 100.0)]);
    assert!(device.load_state(&removed.encode()));
    let (out, _) = render_stereo(&mut device, &input, &input, 512);
    let (input_b, out_b) = aligned(&input, &out, 2_048, 1.0);
    let at_resonance = power_between(out_b, 3_160.0, 3_240.0);
    let away = power_between(out_b, 2_000.0, 2_400.0) / power_between(input_b, 2_000.0, 2_400.0);
    assert!(
        at_resonance > 0.3 * power_between(input_b, 3_160.0, 3_240.0),
        "the removed resonance was not heard"
    );
    assert!(
        db(away) < -20.0,
        "nothing was removed at 2 kHz and {:.2} dB was heard",
        db(away)
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// The design-arounds, pinned
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn the_gain_on_every_bin_is_real_finite_and_never_negative_in_both_modes() {
    // ⛔ D2 and D3: a real, non-negative gain per bin multiplied onto the STFT — the only thing
    // either mode does to a spectrum.
    for mode in [0.0, 1.0] {
        let input = planted(&pink(48_000, -12.0, 111));
        let mut device = resonance(&[("mode", mode), ("amount", 200.0), ("unmask", 200.0)]);
        let _ = render_stereo(&mut device, &input, &input, 512);
        for channel in 0..CHANNELS {
            let gains = device.last_gains(channel);
            assert!(
                gains.iter().all(|g| g.is_finite() && *g >= 0.0),
                "mode {mode}"
            );
            assert!(
                gains.iter().any(|g| (g - 1.0).abs() > 1e-3),
                "mode {mode} did nothing"
            );
        }
    }
}

#[test]
fn an_impulse_through_a_held_cut_is_symmetric_not_minimum_phase() {
    // ⛔ D3: real gains on the bins are a zero-phase change per frame, so a cut held by the key
    // turns an impulse into a response symmetric about the latency. A minimum-phase filter —
    // the claimed construction — would put nearly all of it AFTER.
    let frames = RATE as usize * 3;
    let key = through(&pink(frames, -20.0, 121), Band::bell(3_200.0, 4.0, 15.0));
    let mut main = vec![0.0; frames];
    let at = frames - 16_384;
    main[at] = 1.0;
    let mut device = resonance(&[("amount", 150.0), ("release", 1_000.0), ("attack", 0.5)]);
    let (out, _) = render_keyed(&mut device, (&main, &main), (&key, &key), 512);
    let centre = at + 2_048;
    let before: f64 = out[centre - 1_024..centre].iter().map(|x| x * x).sum();
    let after: f64 = out[centre + 1..=centre + 1_024].iter().map(|x| x * x).sum();
    assert!(after > 1e-8, "the cut left no response around the impulse");
    let lean = db(after / before.max(1e-30));
    assert!(
        lean.abs() < 3.0,
        "the response leaned {lean:.2} dB toward after the impulse"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Balance (TASK-632)
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **A tone buried in noise**: broadband pink noise at −50 dBFS, a loud narrow band of noise
/// at 1 kHz (−14 dBFS) in it, and a 1.6 kHz tone at −37 dBFS that the band's upward spread masks.
fn masked_mix(frames: usize) -> Vec<f64> {
    let floor = pink(frames, -50.0, 131);
    let band = scaled_to(
        &through(&pink(frames, 0.0, 132), Band::band_pass(1_000.0, 30.0)),
        -14.0,
    );
    let tone = sine(1_600.0, crate::level::from_db(-37.0), frames);
    (0..frames).map(|n| floor[n] + band[n] + tone[n]).collect()
}

#[test]
fn a_masked_tone_gains_audibility_and_the_loudness_moves_under_half_a_lu() {
    // ⛔⛔ TASK-632's *Verify*: a masked tone under noise ([`masked_mix`]). Balance at its
    // defaults: the model's own measure of the tone's audibility (its power against the masking
    // every other band puts on it, `balance::audibility_db`) rises, and BS.1770's integrated
    // loudness moves less than 0.5 LU.
    let frames = RATE as usize * 6;
    let input = masked_mix(frames);
    let mut device = resonance(&[("mode", 1.0)]);
    let (output, _) = render_stereo(&mut device, &input, &input, 512);
    let (input, output) = aligned(&input, &output, 2_048, 2.0);

    let tone_band = band_of(1_600.0).expect("a band");
    let audibility = |signal: &[f64]| {
        // ⚠ The tone's power in [`spectrum`]'s own units: a sine of amplitude A through a
        // 4 096-point Hann frame puts A²·3N²/32 into its positive-frequency bins.
        let amplitude = crate::testing::magnitude_at(signal, 1_600.0, RATE);
        let power = amplitude * amplitude * 3.0 * 4_096.0 * 4_096.0 / 32.0;
        balance::audibility_db(&bands(signal), tone_band, power)
    };
    let (before, after) = (audibility(input), audibility(output));
    assert!(
        before < 0.0,
        "the tone was not masked to begin with: {before:.2} dB"
    );
    assert!(
        after > before + 2.0,
        "the tone's audibility went from {before:.2} to {after:.2} dB"
    );

    let lufs = |signal: &[f64]| {
        #[allow(clippy::cast_possible_truncation)]
        let narrow: Vec<f32> = signal.iter().map(|x| *x as f32).collect();
        f64::from(wavelyne_studio::loudness::measure(&narrow, &narrow, 48_000.0).integrated)
    };
    let moved = lufs(output) - lufs(input);
    eprintln!(
        "the masked tone: audibility {before:.2} → {after:.2} dB; loudness moved {moved:.3} LU"
    );
    assert!(moved.abs() < 0.5, "the loudness moved {moved:.3} LU");
}

#[test]
fn unmask_and_subdue_each_do_their_own_half() {
    // ⛔ Unmask raises what is masked and nothing else; Subdue lowers what dominates and nothing
    // else — read from the model's own band gains, before the loudness hold.
    let input = masked_mix(RATE as usize * 3);
    let band_gains = |controls: &[(&str, f64)]| {
        let mut device = resonance(&[&[("mode", 1.0)], controls].concat());
        let _ = render_stereo(&mut device, &input, &input, 512);
        *device.balance[0].band_gains()
    };
    let only_unmask = band_gains(&[("subdue", 0.0)]);
    let only_subdue = band_gains(&[("unmask", 0.0)]);
    let neither = band_gains(&[("unmask", 0.0), ("subdue", 0.0)]);
    assert!(
        only_unmask.iter().all(|g| *g > -1e-6),
        "Unmask alone lowered: {only_unmask:?}"
    );
    assert!(
        only_unmask.iter().any(|g| *g > 1.0),
        "Unmask alone raised nothing"
    );
    assert!(
        only_subdue.iter().all(|g| *g < 1e-6),
        "Subdue alone raised: {only_subdue:?}"
    );
    assert!(
        only_subdue.iter().any(|g| *g < -1.0),
        "Subdue alone lowered nothing"
    );
    assert!(
        neither.iter().all(|g| g.abs() < 1e-6),
        "at zero both, {neither:?}"
    );
    let doubled = band_gains(&[("subdue", 0.0), ("unmask", 200.0)]);
    let most = |gains: &[f64; BANDS]| gains.iter().copied().fold(0.0, f64::max);
    assert!(
        most(&doubled) > 1.5 * most(&only_unmask),
        "200 % did not raise further"
    );
}

#[test]
fn balance_hears_the_key() {
    // ⛔ The model analyses another signal while the input is equalised: plain pink noise keyed
    // by the masked mix is lowered at 1 kHz, where the key dominates.
    let frames = RATE as usize * 4;
    let main = pink(frames, -20.0, 191);
    let key = masked_mix(frames);
    let mut device = resonance(&[("mode", 1.0)]);
    let (out, _) = render_keyed(&mut device, (&main, &main), (&key, &key), 512);
    let (input, output) = aligned(&main, &out, 2_048, 1.0);
    let (before, after) = (bands(input), bands(output));
    let moved = |hz: f64| {
        let band = band_of(hz).expect("a band");
        db(after[band] / before[band])
    };
    assert!(
        moved(1_000.0) < moved(250.0) - 3.0,
        "1 kHz {:.2} dB, 250 Hz {:.2} dB",
        moved(1_000.0),
        moved(250.0)
    );
}

#[test]
fn balance_leaves_a_balanced_sound_near_where_it_was() {
    // ⚠ Pink noise is the model's balance: every band within a decibel of where it came in.
    let input = pink(RATE as usize * 4, -20.0, 141);
    let mut device = resonance(&[("mode", 1.0)]);
    let (output, _) = render_stereo(&mut device, &input, &input, 512);
    let (input, output) = aligned(&input, &output, 2_048, 1.0);
    let (before, after) = (bands(input), bands(output));
    for band in 0..BANDS {
        let hz = BAND_CENTRES_HZ[band];
        if !(63.0..=16_000.0).contains(&hz) {
            continue;
        }
        let moved = db(after[band] / before[band]);
        assert!(
            moved.abs() < 1.0,
            "pink noise moved {moved:.2} dB at {hz} Hz"
        );
    }
}

/// The level of each band of pink noise through Balance with `controls`, against the input.
fn balance_moves(controls: &[(&str, f64)], input: &[f64]) -> [f64; BANDS] {
    let mut device = resonance(&[&[("mode", 1.0)], controls].concat());
    let (output, _) = render_stereo(&mut device, input, input, 512);
    let (input, output) = aligned(input, &output, 2_048, 1.0);
    let (before, after) = (bands(input), bands(output));
    core::array::from_fn(|band| db(after[band] / before[band].max(1e-30)))
}

#[test]
fn listening_level_lifts_the_bass_against_the_mids() {
    // ⛔ Hearing it louder: more bass and fewer mids; quieter, the mirror. The model first…
    assert!(balance::listening_tilt_db(80.0, 20.0) > 2.0);
    assert!(balance::listening_tilt_db(80.0, -20.0) < -2.0);
    assert!(balance::listening_tilt_db(1_000.0, 20.0).abs() < 1e-9);
    assert_eq!(balance::listening_tilt_db(80.0, 0.0), 0.0);
    // …then the device, on pink noise.
    let input = pink(RATE as usize * 3, -20.0, 151);
    let louder = balance_moves(
        &[("listening_level", 30.0), ("unmask", 0.0), ("subdue", 0.0)],
        &input,
    );
    let at = |hz: f64| band_of(hz).expect("a band");
    assert!(louder[at(80.0)] > louder[at(2_000.0)] + 2.0, "{louder:?}");
}

#[test]
fn the_equal_loudness_contours_are_the_standard_s_at_1_khz() {
    // ⚠ ISO 226:2003's own check: at 1 kHz a tone's loudness level in phon IS its SPL.
    for phon in [20.0, 40.0, 60.0, 80.0] {
        let spl = balance::equal_loudness_spl(1_000.0, phon);
        assert!(
            (spl - phon).abs() < 0.2,
            "{phon} phon at 1 kHz needs {spl:.2} dB"
        );
    }
    // ⚠ And the ear is least sensitive at the bottom.
    assert!(
        balance::equal_loudness_spl(31.5, 40.0) > balance::equal_loudness_spl(3_150.0, 40.0) + 30.0
    );
}

#[test]
fn the_model_masks_upward_more_than_downward() {
    // ⛔ The spreading function's asymmetry, and the Bark scale's known points.
    assert!(balance::spreading_db(0.0).abs() < 0.05);
    assert!(balance::spreading_db(2.0) > balance::spreading_db(-2.0) + 10.0);
    assert!(
        (balance::bark(1_000.0) - 8.5).abs() < 0.2,
        "{}",
        balance::bark(1_000.0)
    );
    assert!(
        (balance::bark(100.0) - 1.0).abs() < 0.1,
        "{}",
        balance::bark(100.0)
    );
    // ⚠ Specific loudness: ten decibels more is 10^0.23 times as loud, and silence weighs nothing.
    let ratio = balance::specific_loudness(10.0) / balance::specific_loudness(1.0);
    assert!((ratio / 10.0_f64.powf(0.23) - 1.0).abs() < 0.01, "{ratio}");
    assert_eq!(balance::specific_loudness(0.0), 0.0);
    assert_eq!(balance::specific_loudness(1e-12), 0.0);
}

#[test]
fn spectral_lean_brightens_or_darkens() {
    // ⛔ Dull noise (pink with its highs shelved 12 dB down): leaned bright, the highs are raised
    // more than leaned dark; the brightness meter says which way.
    let input = through(
        &pink(RATE as usize * 3, -20.0, 161),
        Band::high_shelf(1_000.0, 0.7, -12.0),
    );
    let brightness = |lean: f64| {
        let mut device = resonance(&[("mode", 1.0), ("spectral_lean", lean)]);
        let _ = render_stereo(&mut device, &input, &input, 512);
        let mut out = [0.0_f32; READINGS];
        let _ = device.readings(&mut out);
        out[reading::BRIGHTNESS]
    };
    let (dark, bright) = (brightness(-100.0), brightness(100.0));
    assert!(
        bright > dark + 0.05,
        "leaned bright {bright:.3} Bark, dark {dark:.3} Bark"
    );
    assert!(
        bright > 0.0,
        "unmasking dull highs did not brighten: {bright:.3} Bark"
    );
}

#[test]
fn lift_share_moves_the_line_between_raising_and_lowering() {
    let input = through(
        &pink(RATE as usize * 3, -20.0, 171),
        Band::high_shelf(1_000.0, 0.7, -12.0),
    );
    let coverage = |share: f64| {
        let mut device = resonance(&[("mode", 1.0), ("lift_share", share)]);
        let _ = render_stereo(&mut device, &input, &input, 512);
        let mut out = [0.0_f32; READINGS];
        let _ = device.readings(&mut out);
        (
            out[reading::COVERAGE],
            out[reading::RAISE_DB],
            out[reading::CUT_DB],
        )
    };
    let (lowering, _, _) = coverage(-100.0);
    let (raising, raise, cut) = coverage(100.0);
    assert!(
        raising > lowering,
        "a raising share covered {raising} against {lowering}"
    );
    assert!(raise > 0.5 && cut < 0.0);
}

#[test]
fn the_frequency_range_bounds_unmask_and_subdue_and_swapped_excludes_between() {
    assert!(balance::range_reach(1_000.0, 200.0, 5_000.0) > 0.99);
    assert!(balance::range_reach(50.0, 200.0, 5_000.0) < 0.01);
    assert!(balance::range_reach(15_000.0, 200.0, 5_000.0) < 0.01);
    // ⚠ Swapped: everything but 200 Hz … 5 kHz.
    assert!(balance::range_reach(1_000.0, 5_000.0, 200.0) < 0.01);
    assert!(balance::range_reach(50.0, 5_000.0, 200.0) > 0.99);
    // ⚠ On the device, over the masked tone: across the whole range the dominant 1 kHz band is
    // lowered against the rest; bounded to above 4 kHz it is not (everything moves only by the
    // loudness hold's one offset).
    let input = masked_mix(RATE as usize * 4);
    let (band, plain) = (
        band_of(1_000.0).expect("a band"),
        band_of(250.0).expect("a band"),
    );
    let whole = balance_moves(&[], &input);
    let bounded = balance_moves(&[("low_freq", 4_000.0)], &input);
    assert!(whole[band] < whole[plain] - 3.0, "{whole:?}");
    let shape = (bounded[band] - bounded[plain]).abs();
    assert!(
        shape < 0.5,
        "below the range 1 kHz still moved {shape:.2} dB against 250 Hz"
    );
}

#[test]
fn the_layout_reads_every_frame_into_bands_and_a_curve_between_them() {
    // ⚠ Each frame size lays the bands out (on the audio thread, when Quality moves): the bands
    // its bins reach, and every bin between the centres of two of them.
    for frame in BASE_FRAMES {
        let bins = frame / 2 + 1;
        let mut layout = Layout::with_capacity(bins);
        #[allow(clippy::cast_precision_loss)]
        layout.lay(bins, RATE / frame as f64);
        let active = layout.active.iter().filter(|active| **active).count();
        // ⚠ Low Latency's 187.5 Hz bins leave the bands under 200 Hz empty, and a few above.
        assert!(
            active >= if frame == 256 { 15 } else { 25 },
            "{frame}: {active} bands"
        );
        // ⚠ Every bin with a band lies between two active bands' centres.
        for bin in 1..bins {
            let (below, above, travel) = layout.between[bin];
            assert!(layout.active[usize::from(below)] && layout.active[usize::from(above)]);
            assert!((0.0..=1.0).contains(&travel));
        }
    }
}

/// ⚠ **What the heaviest settings cost**, printed (`--ignored --nocapture`): a measurement for the
/// budget tasks (TASK-636/675), not a gate — a clock on a shared machine is not one. Each figure is
/// the least of five passes over four seconds, per 128-frame block, beside `Wavelyne Noise
/// Reduction` measured the same way (the machine's load moves the figures, not their ratio).
#[test]
#[ignore = "a measurement, read by hand"]
#[allow(clippy::cast_precision_loss)]
fn what_the_heaviest_settings_cost() {
    const BLOCK: usize = 128;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (RATE * 4.0) as usize;
    let left = pink(frames, -18.0, 11);
    let right = pink(frames, -18.0, 12);
    let key = pink(frames, -20.0, 13);
    let block_us = 1e6 * BLOCK as f64 / RATE;
    // ⛔ The least of five passes, the device emptied between, the buffers made before the clock.
    let time = |device: &mut dyn StockDevice, keyed: bool| -> f64 {
        let mut lanes = vec![0.0_f64; 2 * BLOCK];
        let mut best = f64::INFINITY;
        for _ in 0..5 {
            device.reset();
            let started = std::time::Instant::now();
            let mut at = 0;
            while at + BLOCK <= frames {
                lanes[..BLOCK].copy_from_slice(&left[at..at + BLOCK]);
                lanes[BLOCK..].copy_from_slice(&right[at..at + BLOCK]);
                let context = Context {
                    sample_rate: RATE,
                    rolling: true,
                    ..Context::default()
                };
                let mut block = Block::split(&mut lanes, context);
                if keyed {
                    let side = &key[at..at + BLOCK];
                    device.process_keyed(&mut block, [side, side]);
                } else {
                    device.process(&mut block);
                }
                at += BLOCK;
            }
            best = best.min(started.elapsed().as_secs_f64());
        }
        best * 1e6 / (frames / BLOCK) as f64
    };
    let mut yardstick = registry::build("noise_reduction", RATE, 512).expect("built");
    let reduction = time(yardstick.as_mut(), false);
    println!(
        "yardstick, Wavelyne Noise Reduction at its defaults: {reduction:.1} µs a block ({:.1} %)",
        100.0 * reduction / block_us
    );
    for (name, controls, keyed) in [
        ("Smooth, Normal", vec![], false),
        ("Balance, Normal", vec![("mode", 1.0)], false),
        (
            "Smooth, Precise + Ultra, keyed",
            vec![("quality", 2.0), ("update_rate", 3.0)],
            true,
        ),
        (
            "Balance, Precise + Ultra, keyed",
            vec![("mode", 1.0), ("quality", 2.0), ("update_rate", 3.0)],
            true,
        ),
    ] {
        let mut device = resonance(&controls);
        let spent = time(&mut device, keyed);
        println!(
            "{name}: {spent:.1} µs a block ({:.1} % of it, {:.2}× Noise Reduction)",
            100.0 * spent / block_us,
            spent / reduction
        );
    }
}
