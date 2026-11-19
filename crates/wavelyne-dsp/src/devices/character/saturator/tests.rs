//! ⛔ `Wavelyne Saturator`'s own tests (TASK-641): the device as a whole — the old device at its
//! defaults, the bands, the loop, the post stages, the modulation, the state, the latency.

use super::controls::{
    envelope, follower, lfo, macro_control, midi, slot, COUNT, ENVELOPE_FIELDS, LFO_BASE, MATRIX,
    MATRIX_DOMAINS, SOURCES, TARGETS,
};
use super::styles::STYLE_NAMES;
use super::*;
use crate::device::{Context, Expression, NoteMessage, TimedNote};
use crate::devices::character::test_util::device;
use crate::devices::mod_matrix::{
    E_ATTACK, E_DECAY, E_RELEASE, E_SUSTAIN, E_TRIGGER, F_ATTACK, F_RELEASE, F_SOURCE, K_VALUE,
    L_RATE, L_SMOOTH, L_SYNC, M_CONTROLLER, M_KIND, S_AMOUNT, S_SOURCE, S_TARGET,
};
use crate::filter::{DcBlocker, OnePole};
use crate::testing::{magnitude_at, measure_latency, render, render_stereo, sine, GATE_RATE};

/// A Saturator prepared at the gate rate with `edits` made.
fn saturator(edits: &[(usize, f64)]) -> Saturator {
    let spec = crate::registry::find("saturator").expect("in the roster");
    let mut device = Saturator::new(spec);
    device.prepare(GATE_RATE, 512);
    for (index, value) in edits {
        device.set_param(*index, *value);
    }
    device.settle();
    device.reset();
    device
}

/// The style called `name`.
fn style(name: &str) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let index = STYLE_NAMES
        .iter()
        .position(|n| *n == name)
        .unwrap_or_else(|| panic!("no style {name}")) as f64;
    index
}

/// The matrix target called `name`.
fn target_named(name: &str) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let index = TARGETS
        .iter()
        .position(|n| *n == name)
        .unwrap_or_else(|| panic!("no target {name}")) as f64;
    index
}

/// The matrix source called `name`.
fn source_named(name: &str) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let index = SOURCES
        .iter()
        .position(|n| *n == name)
        .unwrap_or_else(|| panic!("no source {name}")) as f64;
    index
}

/// The root-mean-square of `signal`, in decibels.
fn rms_db(signal: &[f64]) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let mean = signal.iter().map(|s| s * s).sum::<f64>() / signal.len().max(1) as f64;
    level::to_db(mean.sqrt())
}

/// The third harmonic against the fundamental, in decibels.
fn third_db(signal: &[f64], hz: f64) -> f64 {
    level::to_db(magnitude_at(signal, 3.0 * hz, GATE_RATE) / magnitude_at(signal, hz, GATE_RATE))
}

/// The edits that make one band near enough a wire: a soft clip far below its knee.
fn linear_band(index: usize) -> [(usize, f64); 2] {
    [
        (band(index, B_STYLE), style("Soft Clip Light")),
        (band(index, B_DRIVE), -24.0),
    ]
}

/// `input` on both channels through `device`, in blocks of `block`, with `notes` placed at their
/// absolute frames — ⚠ notes put in the block by hand, because today's graph hands notes only to
/// instruments.
fn render_with_notes(
    device: &mut Saturator,
    input: &[f64],
    block: usize,
    notes: &[(usize, NoteMessage)],
) -> Vec<f64> {
    let mut out = Vec::with_capacity(input.len());
    let mut left = vec![0.0; block];
    let mut right = vec![0.0; block];
    let mut at = 0;
    while at < input.len() {
        let take = block.min(input.len() - at);
        left[..take].copy_from_slice(&input[at..at + take]);
        right[..take].copy_from_slice(&input[at..at + take]);
        #[allow(clippy::cast_possible_truncation)]
        let here: Vec<TimedNote> = notes
            .iter()
            .filter(|(frame, _)| *frame >= at && *frame < at + take)
            .map(|(frame, message)| TimedNote {
                frame: (frame - at) as u32,
                message: *message,
            })
            .collect();
        let mut frame = Block {
            lanes: [&mut left[..take], &mut right[..take]],
            notes: &here,
            context: Context {
                sample_rate: GATE_RATE,
                rolling: true,
                ..Context::default()
            },
        };
        device.process(&mut frame);
        out.extend_from_slice(&left[..take]);
        at += take;
    }
    out
}

/// ⛔⛔ **The device before it had bands, operation for operation** — the base's own
/// `Saturator::process` for one channel, written out again here so the defaults are held to it.
/// `controls` are the first ten, in their order.
fn before_the_bands(input: &[f64], block: usize, controls: [f64; 10]) -> Vec<f64> {
    let rate = GATE_RATE;
    let mut oversampler = Oversampler::new(8, 512);
    let mut tone = Svf::default();
    let mut blocker = DcBlocker::new(10.0, rate);
    let mut envelope = OnePole::from_time(0.03, rate);
    let mut level_now = 0.0_f64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let kernel_late = Oversampler::kernel_latency_at(8).round() as usize;
    let mut level_delay = DryPath::delayed(kernel_late);
    let mut dry = DryPath::default();
    dry.prepare(512);
    let mut output = Smoothed::glide(1.0);
    output.prepare(rate);
    output.jump(level::from_db(controls[OUTPUT]));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let latency = oversampler.latency_samples().round() as usize;
    let drive = level::from_db(controls[DRIVE]);
    let basis = SaturatorBasis::new(
        [
            controls[SECOND] / 100.0,
            controls[THIRD] / 100.0,
            controls[FIFTH] / 100.0,
            controls[SEVENTH] / 100.0,
        ],
        controls[BIAS] / 100.0 * 0.4,
    );
    let dynamics = controls[DYNAMICS] / 100.0;
    let mix = controls[MIX] / 100.0;
    let mut out = Vec::with_capacity(input.len());
    let mut scratch = vec![0.0; 512];
    let mut levels = vec![0.0; 512];
    let mut drys = vec![0.0; 512];
    for piece in input.chunks(block) {
        output.set(level::from_db(controls[OUTPUT]));
        tone.set(Band::high_shelf(controls[TONE], FLAT_Q, 6.0), rate);
        let mut glide = output;
        let n = piece.len();
        dry.set_delay(latency);
        for index in 0..n {
            drys[index] = dry.tick(piece[index]);
        }
        for index in 0..n {
            let sensed = envelope.process(piece[index].abs());
            let moved = drive * (1.0 + dynamics * sensed * 2.0);
            let pre = tone.process(piece[index]) * moved;
            level_now = level_now.max(pre.abs()) * SATURATOR_LEVEL_DECAY
                + pre.abs() * (1.0 - SATURATOR_LEVEL_DECAY);
            scratch[index] = pre;
            levels[index] = level_delay.tick(level_now).max(1e-4);
        }
        let scales = &levels[..n];
        oversampler
            .run(&mut scratch[..n], |run| {
                for (group, scale) in run.chunks_mut(8).zip(scales) {
                    for sample in group {
                        *sample = basis.shape(*sample / scale) * scale;
                    }
                }
            })
            .expect("a block the oversampler was sized for");
        for index in 0..n {
            let shaped = blocker.process(scratch[index]) * glide.advance();
            out.push(mix.mul_add(shaped - drys[index], drys[index]));
        }
        output = glide;
    }
    out
}

/// The first ten controls as `saturator` holds them.
fn classic(device: &Saturator) -> [f64; 10] {
    core::array::from_fn(|index| device.param(index))
}

// ── The controls ────────────────────────────────────────────────────────────────────────────

#[test]
fn its_default_oversampling_is_4x_with_8x_and_16x_kept() {
    // ⛔ The owner, 2026-11-15 ("4× default + exception"): the cheaper default, the best kept.
    let spec = crate::registry::find("saturator").expect("in the roster");
    let control = &spec.params[OVERSAMPLE];
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let default = control.default as usize;
    assert_eq!(control.choices[default], "4x");
    assert!(control.choices.contains(&"8x") && control.choices.contains(&"16x"));
}

#[test]
fn the_index_constants_name_the_controls_the_registry_has() {
    let spec = crate::registry::find("saturator").expect("in the roster");
    assert_eq!(spec.params.len(), COUNT);
    let pinned = [
        (DRIVE, "drive"),
        (SECOND, "second"),
        (THIRD, "third"),
        (FIFTH, "fifth"),
        (SEVENTH, "seventh"),
        (BIAS, "bias"),
        (TONE, "tone"),
        (DYNAMICS, "dynamics"),
        (OUTPUT, "output"),
        (MIX, "mix"),
        (BANDS, "bands"),
        (CROSSOVER_1, "crossover1"),
        (CROSSOVER_1 + 4, "crossover5"),
        (SLOPE, "slope"),
        (CROSSOVER_MODE, "crossover_mode"),
        (OVERSAMPLE, "oversample"),
        (CHANNEL_MODE, "channels"),
        (ENDLESS, "endless"),
        (INPUT, "input"),
        (PAN, "pan"),
        (AUTO_GAIN, "auto_gain"),
        (LIMITER, "limiter"),
        (ORDER, "order"),
        (CONVOLUTION, "convolution"),
        (CONVOLUTION_MIX, "convolution_mix"),
        (CONVOLUTION_X, "convolution_x"),
        (CONVOLUTION_Y, "convolution_y"),
        (CONVOLUTION_WIDTH, "convolution_width"),
        (FILTER_ON, "filter_on"),
        (FILTER_CUTOFF, "filter_cutoff"),
        (FILTER_RESONANCE, "filter_resonance"),
        (FILTER_DRIVE, "filter_drive"),
        (AIR_BODY, "air_body"),
        (AIR_TOP, "air_top"),
        (AIR_LINK, "air_link"),
        (band(0, B_STYLE), "band1_style"),
        (band(0, B_TILT_FREQ), "band1_tilt_freq"),
        (band(5, B_STYLE_D), "band6_style_d"),
        (band(5, B_TILT_FREQ), "band6_tilt_freq"),
        (lfo(0, L_RATE), "lfo1_rate"),
        (lfo(3, mod_matrix::L_OFFSET), "lfo4_offset"),
        (envelope(0, E_TRIGGER), "env1_trigger"),
        (envelope(1, mod_matrix::E_RANGE), "env2_range"),
        (follower(1, mod_matrix::F_GAIN), "follower2_gain"),
        (midi(1, mod_matrix::M_CURVE), "midi2_curve"),
        (
            super::controls::macro_control(5, mod_matrix::K_POLARITY),
            "macro6_polarity",
        ),
        (slot(0, S_SOURCE), "mod1_source"),
        (slot(49, S_AMOUNT), "mod50_amount"),
    ];
    for (index, id) in pinned {
        assert_eq!(spec.params[index].id, id, "at {index}");
    }
    let mut ids: Vec<&str> = spec.params.iter().map(|p| p.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), COUNT, "two controls share an id");
    // ⛔ An envelope's fields are where the matrix and the face look for them.
    assert_eq!(envelope(1, 0) - envelope(0, 0), ENVELOPE_FIELDS);
}

#[test]
fn the_first_ten_are_where_they_always_were_with_their_ranges() {
    // ⛔ A project stores a stock device's controls by position: the ten the device had before
    // the bands keep their place, range and default, so an old project loads as it was saved.
    let spec = crate::registry::find("saturator").expect("in the roster");
    let before: [(&str, f64, f64, f64); 10] = [
        ("drive", -12.0, 36.0, 6.0),
        ("second", -100.0, 100.0, 25.0),
        ("third", -100.0, 100.0, 15.0),
        ("fifth", -100.0, 100.0, 0.0),
        ("seventh", -100.0, 100.0, 0.0),
        ("bias", -100.0, 100.0, 0.0),
        ("tone", 500.0, 12_000.0, 3_000.0),
        ("dynamics", 0.0, 100.0, 25.0),
        ("output", -24.0, 12.0, 0.0),
        ("mix", 0.0, 100.0, 100.0),
    ];
    for (index, (id, min, max, default)) in before.into_iter().enumerate() {
        let param = &spec.params[index];
        assert_eq!(param.id, id);
        assert_eq!(
            (param.min, param.max, param.default),
            (min, max, default),
            "{id}"
        );
    }
}

// ── The old device, kept ────────────────────────────────────────────────────────────────────

/// ⛔ **The device as an old project loads it**: its ten controls from before the bands, then
/// every control past them at what it meant then (`registry::MOVED_DEFAULTS`: Oversampling
/// 8×, the default until 2026-11-15) — then `edits`.
fn as_an_old_project(edits: &[(usize, f64)]) -> Saturator {
    let spec = crate::registry::find("saturator").expect("in the roster");
    let mut all: Vec<(usize, f64)> = (10..spec.params.len())
        .filter_map(|index| crate::registry::moved_default(spec, index).map(|was| (index, was)))
        .collect();
    all.extend_from_slice(edits);
    saturator(&all)
}

#[test]
fn an_old_project_keeps_8x_while_a_new_saturator_starts_at_4x() {
    // ⛔ The owner moved the default to 4× (2026-11-15); a project from before stores no
    // Oversampling and must still render at the 8× it was made with.
    let spec = crate::registry::find("saturator").expect("in the roster");
    assert_eq!(crate::registry::moved_default(spec, OVERSAMPLE), Some(3.0));
    assert_eq!(spec.params[OVERSAMPLE].default, 2.0);
    assert_eq!(crate::registry::moved_default(spec, DRIVE), None);
    assert_eq!(as_an_old_project(&[]).param(OVERSAMPLE), 3.0);
    assert_eq!(saturator(&[]).param(OVERSAMPLE), 2.0);
}

/// How far `now` is from `then`, in decibels under `then`.
fn difference_db(now: &[f64], then: &[f64]) -> f64 {
    let difference: Vec<f64> = now.iter().zip(then).map(|(a, b)| a - b).collect();
    rms_db(&difference) - rms_db(then)
}

#[test]
fn at_its_defaults_it_renders_within_a_whisper_of_the_old_device() {
    // ⛔⛔ **Back-compat.** At its defaults the Saturator is one band of the Harmonics style —
    // the device before the bands, operation for operation but for what its normalising level
    // follows: the signal's envelope rather than its sampled peaks (an upgrade on purpose, the
    // owner's answer of 2026-11-14: it took the old device's non-harmonic components from −63 dB
    // to −105). At its defaults it renders within −35 dB of what it did (−38 measured), at every
    // host block size.
    let input = sine(220.0, 0.7, 24_000, GATE_RATE);
    for block in [512, 441, 64, 1] {
        let mut device = as_an_old_project(&[]);
        let now = render(&mut device, &input, block);
        let then = before_the_bands(&input, block, classic(&device));
        let apart = difference_db(&now[2_400..], &then[2_400..]);
        eprintln!("defaults, {block}-frame blocks: {apart:.1} dB from the old device");
        assert!(
            apart < -35.0,
            "{block}-frame blocks differ at {apart:.1} dB"
        );
    }
}

#[test]
fn a_project_from_before_the_bands_renders_close_to_what_it_did() {
    // ⛔ The same, with the old controls away from their defaults: a parallel blend, a
    // level-moved drive and every harmonic dialled. ⚠ Further from the old render than the
    // defaults are, and that is the upgrade itself: on a 140 Hz note the old level fell 8.5 %
    // between the peaks it held, a ripple the fifth and seventh orders magnified; the envelope
    // does not ripple. Pinned where it lands (−22 dB measured), so a change that moves it further
    // is seen.
    let input = sine(140.0, 0.5, 24_000, GATE_RATE);
    let moderate = [
        (DRIVE, 18.0),
        (THIRD, 60.0),
        (FIFTH, 40.0),
        (SEVENTH, -30.0),
        (TONE, 6_000.0),
        (DYNAMICS, 60.0),
        (OUTPUT, -3.0),
        (MIX, 70.0),
    ];
    let mut device = as_an_old_project(&moderate);
    let now = render(&mut device, &input, 480);
    let then = before_the_bands(&input, 480, classic(&device));
    let apart = difference_db(&now[2_400..], &then[2_400..]);
    eprintln!("an old project: {apart:.1} dB from the old device");
    // ⚠ With a Bias as well the basis is driven past ±1, where the seventh order climbs
    // steeply (T₇(1.12) ≈ 15): there the old device's sampled peaks and the envelope part by
    // more. Pinned where it lands, so a change that moves it further is seen.
    let moderate_apart = apart;
    let mut biased = moderate.to_vec();
    biased.push((BIAS, 30.0));
    let mut device = as_an_old_project(&biased);
    let now = render(&mut device, &input, 480);
    let then = before_the_bands(&input, 480, classic(&device));
    let apart = difference_db(&now[2_400..], &then[2_400..]);
    eprintln!("an old project with Bias at 30: {apart:.1} dB from the old device");
    assert!(
        moderate_apart < -20.0,
        "it differs at {moderate_apart:.1} dB"
    );
    assert!(apart < -6.0, "with a bias it differs at {apart:.1} dB");
}

/// ⛔ **A sung phrase at −6 dBFS**: syllables that start at once (a glottal train at 180 Hz with
/// vibrato, its harmonics falling away), consonant bursts between them, and gaps — the onsets
/// are where a normaliser that follows the level can be caught behind it.
fn a_sung_phrase(frames: usize) -> Vec<f64> {
    let mut noise = crate::rng::stream(3, "test/saturator/phrase");
    let mut phase = 0.0_f64;
    let mut out: Vec<f64> = (0..frames)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let t = n as f64 / GATE_RATE;
            let syllable = (t / 0.21).fract();
            let hz = 180.0 * (1.0 + 0.02 * (core::f64::consts::TAU * 5.5 * t).sin());
            phase = (phase + hz / GATE_RATE).fract();
            if syllable < 0.7 {
                let voiced: f64 = (1..=24)
                    .map(|k| {
                        let k = f64::from(k);
                        (core::f64::consts::TAU * k * phase).sin() / k.powf(1.2)
                    })
                    .sum();
                voiced * (1.0 - syllable / 0.7).mul_add(0.4, 0.6)
            } else if syllable < 0.8 {
                0.5 * noise.bipolar()
            } else {
                0.0
            }
        })
        .collect();
    let peak = out.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
    for sample in &mut out {
        *sample *= 0.5 / peak;
    }
    out
}

#[test]
fn the_harmonics_style_never_rises_past_its_ceiling() {
    // ⛔⛔ **SAFETY** (the M13 libraries' fault, 2026-11-15): the style normalises the signal by
    // its level at the base rate and runs the basis at the oversampled one, where an onset's
    // samples overshoot that level; past ±1 a Chebyshev polynomial is no longer a harmonic but a
    // cliff (T₇(1.5) = 421), and a sung phrase at −6 dBFS with the seventh at 30 % and 8 dB of
    // drive came out at +26.7 dBFS. ⛔ **The ceiling**: the basis is never handed more than ±1,
    // where every Tₙ is within ±1, so the shape is under twice the level it was normalised by
    // (`SaturatorBasis::shape`) — and that level is the driven signal's: the input, the drive,
    // the tone's +6 dB shelf and the dynamics' lift (half again for the envelope's own reach on
    // an onset). Every harmonic weight, drive, bias and oversampling, swept.
    let input = a_sung_phrase(24_000);
    let peak_in = input.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
    let weights: [[f64; 4]; 16] = [
        [25.0, 15.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 30.0],
        [0.0, 45.0, 20.0, 8.0],
        [100.0, 100.0, 100.0, 100.0],
        [-100.0, -100.0, -100.0, -100.0],
        [100.0, 0.0, 0.0, 0.0],
        [-100.0, 0.0, 0.0, 0.0],
        [0.0, 100.0, 0.0, 0.0],
        [0.0, -100.0, 0.0, 0.0],
        [0.0, 0.0, 100.0, 0.0],
        [0.0, 0.0, -100.0, 0.0],
        [0.0, 0.0, 0.0, 100.0],
        [0.0, 0.0, 0.0, -100.0],
        [30.0, -30.0, 30.0, -30.0],
        [0.0, 0.0, 30.0, 30.0],
        [0.0, 0.0, 0.0, 0.0],
    ];
    let mut worst = (f64::NEG_INFINITY, String::new());
    for weight in weights {
        for drive in [-12.0, 8.0, 36.0] {
            for bias in [0.0, 100.0, -100.0] {
                for oversample in 0..5 {
                    let mut device = saturator(&[
                        (SECOND, weight[0]),
                        (THIRD, weight[1]),
                        (FIFTH, weight[2]),
                        (SEVENTH, weight[3]),
                        (DRIVE, drive),
                        (BIAS, bias),
                        (OVERSAMPLE, f64::from(oversample)),
                    ]);
                    let out = render(&mut device, &input, 480);
                    let peak_out = out.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
                    let dynamics = device.param(DYNAMICS) / 100.0;
                    let driven = peak_in
                        * level::from_db(drive)
                        * 2.0
                        * 2.0f64.mul_add(dynamics * peak_in, 1.0);
                    let over = level::to_db(peak_out / driven);
                    if over > worst.0 {
                        worst = (
                            over,
                            format!(
                                "{weight:?}, drive {drive}, bias {bias}, oversampling {oversample}: \
                                 {:.1} dBFS out",
                                level::to_db(peak_out)
                            ),
                        );
                    }
                }
            }
        }
    }
    eprintln!(
        "the worst against the driven level: {:.1} dB ({})",
        worst.0, worst.1
    );
    // ⚠ Twice the level, and half again for the envelope's reach: 9.5 dB.
    assert!(
        worst.0 < 9.6,
        "the Harmonics style rose {:.1} dB past the driven level at {}",
        worst.0,
        worst.1
    );
}

#[test]
fn the_saturators_normaliser_does_not_step_where_the_host_splits_the_blocks() {
    // ⛔ **CRD11 — one normalising scale a block, taken from the block's END.** The scale
    // multiplies the harmonics back up, so a scale that jumps at a block boundary is a step in
    // the output at the boundary — a click every 480 frames on a bass note — and a different set
    // of steps at every host period.
    let input = sine(80.0, 0.6, 24_000, GATE_RATE);
    let run = |block: usize| -> Vec<f64> {
        let mut saturator = device("saturator");
        saturator.set_param(THIRD, 60.0);
        saturator.set_param(FIFTH, 40.0);
        render(saturator.as_mut(), &input, block)
    };
    let reference = run(1);
    assert!(reference.iter().all(|s| s.is_finite()), "it answered NaN");
    for block in [480_usize, 441] {
        let rendered = run(block);
        assert!(rendered.iter().all(|s| s.is_finite()), "it answered NaN");
        let worst = rendered
            .iter()
            .zip(&reference)
            .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
        assert!(worst < 1e-9, "{block}-frame blocks differed by {worst:.5}");
    }
}

/// The energy in a narrow band, phase-blind.
fn band_energy(signal: &[f64], freq_hz: f64) -> f64 {
    let mut filter = Svf::new(Band::band_pass(freq_hz, 12.0), GATE_RATE);
    let mut total = 0.0;
    for sample in signal {
        let banded = filter.process(*sample);
        total += banded * banded;
    }
    #[allow(clippy::cast_precision_loss)]
    let length = signal.len().max(1) as f64;
    (total / length).sqrt()
}

#[test]
fn a_chebyshev_polynomial_answers_exactly_its_own_harmonic() {
    // ⛔⛔ **THE PROPERTY THE HARMONICS STYLE RESTS ON.** `Tₙ(cos θ) = cos nθ`: feed the third one
    // a sine and it answers the third harmonic and nothing else.
    let frames = 1 << 15;
    let input = sine(500.0, 1.0, frames, GATE_RATE);
    for order in [2_usize, 3, 5, 7] {
        let shaped: Vec<f64> = input.iter().map(|x| chebyshev(order, *x)).collect();
        let settled = &shaped[frames / 2..];
        #[allow(clippy::cast_precision_loss)]
        let wanted = band_energy(settled, 500.0 * order as f64);
        let others: f64 = [2_usize, 3, 5, 7]
            .into_iter()
            .filter(|other| *other != order)
            .map(|other| {
                #[allow(clippy::cast_precision_loss)]
                let hz = 500.0 * other as f64;
                band_energy(settled, hz)
            })
            .fold(0.0_f64, f64::max);
        assert!(
            wanted > others * 8.0,
            "the {order}th polynomial put {wanted:.4} in its own harmonic and {others:.4} in another"
        );
    }
}

#[test]
fn the_harmonics_are_dialled_independently() {
    // ⛔ § 2's realism note in one assertion: turning the fifth up moves the fifth and leaves the
    // third where it was.
    let frames = 1 << 15;
    let input = sine(400.0, 0.4, frames, GATE_RATE);
    let harmonics = |fifth: f64| -> (f64, f64) {
        let mut saturator = device("saturator");
        for (index, value) in [
            (DRIVE, 0.0),
            (SECOND, 0.0),
            (THIRD, 40.0),
            (FIFTH, fifth),
            (SEVENTH, 0.0),
            (BIAS, 0.0),
            (DYNAMICS, 0.0),
            (MIX, 100.0),
        ] {
            saturator.set_param(index, value);
        }
        let out = render(saturator.as_mut(), &input, 128);
        let settled = &out[frames / 2..];
        (band_energy(settled, 1_200.0), band_energy(settled, 2_000.0))
    };
    let (third_off, fifth_off) = harmonics(0.0);
    let (third_on, fifth_on) = harmonics(80.0);
    assert!(
        fifth_on > fifth_off * 4.0,
        "the fifth went from {fifth_off:.5} to {fifth_on:.5}"
    );
    assert!(
        (third_on / third_off.max(1e-12) - 1.0).abs() < 0.6,
        "turning the fifth up moved the third from {third_off:.5} to {third_on:.5}"
    );
}

// ── The bands ───────────────────────────────────────────────────────────────────────────────

/// Two bands split at 1 kHz: the low one folded hard, the high one a wire.
fn two_bands() -> Vec<(usize, f64)> {
    let mut edits = vec![
        (BANDS, 2.0),
        (CROSSOVER_1, 1_000.0),
        (DYNAMICS, 0.0),
        (band(0, B_STYLE), style("Wave Fold")),
        (band(0, B_DRIVE), 12.0),
    ];
    edits.extend(linear_band(1));
    edits
}

#[test]
fn each_band_runs_its_own_style() {
    // ⛔ Up to six bands, each its own saturator: a 200 Hz tone lands in the folded band and comes
    // out rich; a 5 kHz tone lands in the clean one and comes out as it went in.
    let low = sine(200.0, 0.5, 48_000, GATE_RATE);
    let high = sine(5_000.0, 0.5, 48_000, GATE_RATE);
    let mut device = saturator(&two_bands());
    let out_low = render(&mut device, &low, 480);
    let mut device = saturator(&two_bands());
    let out_high = render(&mut device, &high, 480);
    assert!(
        third_db(&out_low[24_000..], 200.0) > -30.0,
        "the low band was not folded"
    );
    assert!(
        third_db(&out_high[24_000..], 5_000.0) < -60.0,
        "the clean band was not clean: {:.1} dB",
        third_db(&out_high[24_000..], 5_000.0)
    );
}

#[test]
fn six_bands_split_and_sum_back_in_both_phases() {
    // ⛔ Six near-wire bands, in minimum and in linear phase, give back what they were given at
    // every probe, to within a decibel (the styles are soft clips far below their knees).
    for linear in [0.0, 1.0] {
        let mut edits = vec![(BANDS, 6.0), (CROSSOVER_MODE, linear), (DYNAMICS, 0.0)];
        for index in 0..MAX_BANDS {
            edits.extend(linear_band(index));
        }
        for hz in [70.0, 300.0, 1_200.0, 4_000.0, 9_000.0, 15_000.0] {
            let mut device = saturator(&edits);
            let input = sine(hz, 0.25, 36_000, GATE_RATE);
            let out = render(&mut device, &input, 512);
            let gain = level::to_db(magnitude_at(&out[18_000..], hz, GATE_RATE) / 0.25);
            assert!(gain.abs() < 1.0, "linear {linear}: {gain:.2} dB at {hz} Hz");
        }
    }
}

/// A 200 Hz and a 5 kHz tone together.
fn two_tones(frames: usize) -> Vec<f64> {
    let low = sine(200.0, 0.3, frames, GATE_RATE);
    let high = sine(5_000.0, 0.3, frames, GATE_RATE);
    low.iter().zip(&high).map(|(a, b)| a + b).collect()
}

#[test]
fn solo_mute_and_power_act_on_their_band() {
    let input = two_tones(48_000);
    let levels = |edits: &[(usize, f64)]| {
        let mut all = two_bands();
        all.extend_from_slice(edits);
        let mut device = saturator(&all);
        let out = render(&mut device, &input, 480);
        let settled = &out[24_000..];
        (
            magnitude_at(settled, 200.0, GATE_RATE),
            magnitude_at(settled, 5_000.0, GATE_RATE),
            rms_db(settled),
        )
    };
    let (low, high, _) = levels(&[(band(1, B_SOLO), 1.0)]);
    assert!(low < 0.003 && high > 0.25, "solo: {low:.4} / {high:.4}");
    // ⚠ The folded band's own fundamental is small — a hard fold spreads it into harmonics — so
    // what is left is measured whole.
    let (_, high, left) = levels(&[(band(1, B_MUTE), 1.0)]);
    assert!(
        high < 0.003 && left > -30.0,
        "mute: {high:.4} at 5 kHz, {left:.1} dB left"
    );
    // Off passes the band dry: no fold, so no third harmonic of the low tone.
    let mut all = two_bands();
    all.push((band(0, B_ON), 0.0));
    let mut device = saturator(&all);
    let out = render(&mut device, &input, 480);
    assert!(
        third_db(&out[24_000..], 200.0) < -60.0,
        "an off band was still folded"
    );
}

#[test]
fn the_loop_rings_at_its_frequency_and_fades_unless_endless() {
    // ⛔ Per-band feedback: the band's output fed back a whole number of the ringing frequency's
    // periods later, through a band-pass there. By default it fades once the input stops; with
    // Endless on, past unity, it sings on its own.
    let mut burst = sine(1_500.0, 0.3, 4_800, GATE_RATE);
    burst.extend(sine(700.0, 0.3, 4_800, GATE_RATE));
    burst.resize(72_000, 0.0);
    let run = |endless: f64, amount: f64| {
        let mut device = saturator(&[
            (DRIVE, 0.0),
            (DYNAMICS, 0.0),
            (band(0, B_STYLE), style("Soft Clip Firm")),
            (band(0, B_FEEDBACK), amount),
            (band(0, B_FEEDBACK_FREQ), 1_500.0),
            (ENDLESS, endless),
        ]);
        render(&mut device, &burst, 480)
    };
    let fading = run(0.0, 90.0);
    let tail = &fading[48_000..72_000];
    assert!(
        rms_db(tail) < -80.0,
        "the loop held on at {:.1} dB",
        rms_db(tail)
    );
    let endless = run(1.0, 100.0);
    let tail = &endless[48_000..72_000];
    assert!(
        rms_db(tail) > -30.0,
        "an endless loop died: {:.1} dB",
        rms_db(tail)
    );
    let ringing = magnitude_at(tail, 1_500.0, GATE_RATE);
    let elsewhere = magnitude_at(tail, 700.0, GATE_RATE);
    assert!(
        ringing > elsewhere * 10.0,
        "it rang at {ringing:.4} at 1.5 kHz and {elsewhere:.4} at 700 Hz"
    );
}

#[test]
fn the_dynamics_knob_compresses_one_way_and_expands_the_other() {
    let gain_at = |dynamics: f64, amplitude: f64| {
        let mut edits = vec![(DYNAMICS, 0.0), (band(0, B_DYNAMICS), dynamics)];
        edits.extend(linear_band(0));
        let mut device = saturator(&edits);
        let input = sine(500.0, amplitude, 24_000, GATE_RATE);
        let out = render(&mut device, &input, 480);
        level::to_db(magnitude_at(&out[12_000..], 500.0, GATE_RATE) / amplitude)
    };
    // Compression: the loud tone is turned down far more than the quiet one.
    let squeeze = gain_at(100.0, 0.5) - gain_at(100.0, 0.01);
    assert!(
        squeeze < -20.0,
        "pumping compression moved the loud tone by only {squeeze:.1} dB"
    );
    // Expansion: the quiet tone is pushed down, the loud one left.
    let open = gain_at(-100.0, 0.5) - gain_at(0.0, 0.5);
    let gated = gain_at(-100.0, 0.001) - gain_at(0.0, 0.001);
    assert!(
        open.abs() < 1.0,
        "expansion touched the loud tone by {open:.1} dB"
    );
    assert!(
        gated < -30.0,
        "expansion left the quiet tone at {gated:.1} dB"
    );
}

#[test]
fn the_band_tone_and_tilt_shape_the_band() {
    let gain = |edits: &[(usize, f64)], hz: f64| {
        let mut all = vec![(DYNAMICS, 0.0)];
        all.extend(linear_band(0));
        all.extend_from_slice(edits);
        let mut device = saturator(&all);
        let input = sine(hz, 0.1, 24_000, GATE_RATE);
        let out = render(&mut device, &input, 480);
        level::to_db(magnitude_at(&out[12_000..], hz, GATE_RATE) / 0.1)
    };
    let bass = gain(&[(band(0, B_BASS), 12.0)], 60.0) - gain(&[], 60.0);
    assert!(
        (bass - 12.0).abs() < 1.5,
        "Bass +12 lifted 60 Hz by {bass:.1} dB"
    );
    let treble = gain(&[(band(0, B_TREBLE), -12.0)], 15_000.0) - gain(&[], 15_000.0);
    assert!(
        (treble + 12.0).abs() < 1.5,
        "Treble −12 cut 15 kHz by {treble:.1} dB"
    );
    let low = gain(&[(band(0, B_TILT), 12.0)], 60.0) - gain(&[], 60.0);
    let high = gain(&[(band(0, B_TILT), 12.0)], 15_000.0) - gain(&[], 15_000.0);
    assert!(
        low < -4.5 && high > 4.5,
        "a +12 tilt moved 60 Hz {low:.1} dB and 15 kHz {high:.1} dB"
    );
}

#[test]
fn level_mix_and_balance_act_per_band() {
    let input = sine(500.0, 0.1, 24_000, GATE_RATE);
    let run = |edits: &[(usize, f64)]| {
        let mut all = vec![(DYNAMICS, 0.0)];
        all.extend(linear_band(0));
        all.extend_from_slice(edits);
        let mut device = saturator(&all);
        let (left, right) = render_stereo(&mut device, &input, &input, 480);
        (
            magnitude_at(&left[12_000..], 500.0, GATE_RATE),
            magnitude_at(&right[12_000..], 500.0, GATE_RATE),
        )
    };
    let (unity, _) = run(&[]);
    let (silenced, _) = run(&[(band(0, B_LEVEL), -60.0)]);
    assert!(
        silenced < 1e-9,
        "the bottom of Level is not silence: {silenced:e}"
    );
    let (lifted, _) = run(&[(band(0, B_LEVEL), 12.0)]);
    assert!((level::to_db(lifted / unity) - 12.0).abs() < 0.1);
    let (left, right) = run(&[(band(0, B_BALANCE), 100.0)]);
    assert!(
        left < 1e-9 && (right / unity - 1.0).abs() < 1e-3,
        "{left} / {right}"
    );
    // A band's own mix at nothing is its own dry, delayed to line up.
    let mut all = vec![
        (band(0, B_MIX), 0.0),
        (band(0, B_STYLE), style("Wave Fold")),
    ];
    all.push((band(0, B_DRIVE), 18.0));
    let mut device = saturator(&all);
    let out = render(&mut device, &input, 480);
    assert!(
        third_db(&out[12_000..], 500.0) < -80.0,
        "Mix 0 still folded"
    );
}

#[test]
fn drive_balance_and_mid_side_drive_each_side_apart() {
    // ⛔ The drive's balance moves twelve decibels of drive from one channel to the other — or,
    // in mid/side, from the sides to the middle.
    let tone = sine(300.0, 0.5, 24_000, GATE_RATE);
    let negated: Vec<f64> = tone.iter().map(|x| -x).collect();
    let edits = |mid_side: f64| {
        vec![
            (CHANNEL_MODE, mid_side),
            (DYNAMICS, 0.0),
            (band(0, B_STYLE), style("Soft Clip Hard")),
            (band(0, B_DRIVE_BALANCE), -100.0),
        ]
    };
    let mut device = saturator(&edits(0.0));
    let (left, right) = render_stereo(&mut device, &tone, &tone, 480);
    let (hot, cool) = (
        third_db(&left[12_000..], 300.0),
        third_db(&right[12_000..], 300.0),
    );
    assert!(hot > cool + 10.0, "left {hot:.1} dB, right {cool:.1} dB");
    // Mid/side: the middle (L = R) is driven hard, the sides (L = −R) gently.
    let mut device = saturator(&edits(1.0));
    let (middle, _) = render_stereo(&mut device, &tone, &tone, 480);
    let mut device = saturator(&edits(1.0));
    let (side, _) = render_stereo(&mut device, &tone, &negated, 480);
    let (middle, side) = (
        third_db(&middle[12_000..], 300.0),
        third_db(&side[12_000..], 300.0),
    );
    assert!(
        middle > side + 10.0,
        "middle {middle:.1} dB, sides {side:.1} dB"
    );
}

#[test]
fn the_style_blend_crossfades_its_four_corners() {
    // ⛔ The X/Y pad: at a corner, that corner's style alone; between, the corners weighted.
    let input = sine(250.0, 0.6, 12_000, GATE_RATE);
    let run = |edits: &[(usize, f64)]| {
        let mut all = vec![
            (DYNAMICS, 0.0),
            (band(0, B_STYLE), style("Valve Bloom")),
            (band(0, B_STYLE_B), style("Wave Fold")),
        ];
        all.extend_from_slice(edits);
        let mut device = saturator(&all);
        render(&mut device, &input, 480)
    };
    let corner_a = run(&[]);
    let corner_b = run(&[(band(0, B_BLEND_X), 100.0)]);
    let alone_b = run(&[(band(0, B_STYLE), style("Wave Fold"))]);
    let worst = corner_b
        .iter()
        .zip(&alone_b)
        .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
    assert!(worst < 1e-9, "corner B is not its style alone: {worst:e}");
    let halfway = run(&[(band(0, B_BLEND_X), 50.0)]);
    for index in 0..input.len() {
        let mean = 0.5 * (corner_a[index] + corner_b[index]);
        assert!((halfway[index] - mean).abs() < 1e-9, "at {index}");
    }
}

#[test]
fn the_character_pushes_a_style_harder_without_making_it_louder() {
    let input = sine(300.0, 0.3, 24_000, GATE_RATE);
    let run = |character: f64| {
        let mut device = saturator(&[
            (DYNAMICS, 0.0),
            (band(0, B_STYLE), style("Reel Clean")),
            (band(0, B_CHARACTER), character),
        ]);
        let out = render(&mut device, &input, 480);
        (
            third_db(&out[12_000..], 300.0),
            magnitude_at(&out[12_000..], 300.0, GATE_RATE),
        )
    };
    let (gentle, gentle_level) = run(0.0);
    let (hard, hard_level) = run(100.0);
    assert!(
        hard > gentle + 6.0,
        "character 100 made {hard:.1} dB of third against {gentle:.1}"
    );
    let louder = level::to_db(hard_level / gentle_level);
    assert!(louder.abs() < 3.0, "and its level moved {louder:.1} dB");
}

#[test]
fn the_default_oversampling_keeps_aliases_under_ninety_decibels() {
    // ⛔⛔ **TASK-641's Verify**: aliasing under −90 dB at the default oversampling (8×), a
    // 3.1 kHz tone through the device at its defaults (the Harmonics style) — and through the
    // styles whose curves are smooth enough to stay under it at 8× when driven 6 dB.
    let tone = 3_100.0;
    let input = sine(tone, 0.5, 49_152, GATE_RATE);
    let mut device = saturator(&[]);
    let output = render(&mut device, &input, 480);
    let worst = crate::testing::worst_alias_db(&output[16_384..], tone);
    assert!(worst < -90.0, "Harmonics: aliases at {worst:.1} dB");
    for name in [
        "Valve Glow",
        "Reel Hint",
        "Reel Clean",
        "Soft Clip Light",
        "Soft Clip Firm",
    ] {
        let mut device = saturator(&[(band(0, B_STYLE), style(name))]);
        let output = render(&mut device, &input, 480);
        let worst = crate::testing::worst_alias_db(&output[16_384..], tone);
        assert!(worst < -90.0, "{name}: aliases at {worst:.1} dB");
    }
}

#[test]
#[ignore = "a measurement, printed: every style's worst alias at 8× and 16×"]
fn measure_every_styles_aliasing() {
    let tone = 3_100.0;
    let input = sine(tone, 0.5, 49_152, GATE_RATE);
    for (index, name) in STYLE_NAMES.iter().enumerate() {
        let mut line = format!("{name:>18}");
        for choice in [3.0, 4.0] {
            #[allow(clippy::cast_precision_loss)]
            let mut device = saturator(&[(band(0, B_STYLE), index as f64), (OVERSAMPLE, choice)]);
            let output = render(&mut device, &input, 480);
            let worst = crate::testing::worst_alias_db(&output[16_384..], tone);
            line.push_str(&format!("  {worst:7.1}"));
        }
        println!("{line}");
    }
}

#[test]
fn the_latency_declared_is_the_latency_measured_at_every_setting() {
    // ⛔ § 4 gate 2 at every oversampling factor and both crossover phases, with three near-wire
    // bands so an impulse comes out an impulse.
    for choice in 0..FACTORS.len() {
        for (linear, post) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
            #[allow(clippy::cast_precision_loss)]
            let mut edits = vec![
                (OVERSAMPLE, choice as f64),
                (CROSSOVER_MODE, linear),
                (BANDS, 3.0),
                (DYNAMICS, 0.0),
                // ⚠ The post stage on — the filter wide open, the air at nothing — adds its own
                // round trip to what is declared.
                (FILTER_ON, post),
                (FILTER_CUTOFF, 20_000.0),
                (FILTER_RESONANCE, 0.0),
                (AIR_ON, post),
            ];
            for index in 0..3 {
                edits.extend(linear_band(index));
            }
            let mut device = saturator(&edits);
            let declared = device.latency_samples() as usize;
            let measured = measure_latency(&mut device, 16_384).expect("an impulse came out");
            assert!(
                measured.abs_diff(declared) <= 2,
                "oversampling {choice}, linear {linear}, post {post}: declared {declared}, measured {measured}"
            );
        }
    }
}

// ── Around the bands ────────────────────────────────────────────────────────────────────────

/// A one-tap impulse of `gain`, as a producer's file.
fn one_tap(gain: f32) -> Arc<SampleData> {
    Arc::new(SampleData::from_lanes(
        vec![gain; 1],
        vec![gain; 1],
        GATE_RATE,
    ))
}

/// The state bytes for these convolution corners, the steps at their defaults.
fn corners(corners: [u8; 4]) -> Vec<u8> {
    encode_state(&mod_matrix::default_steps(), corners)
}

#[test]
fn the_convolution_stage_blends_four_impulses_across_its_pad() {
    // ⛔ Four corners — a generated impulse or the producer's own file — blended across X and
    // Y, against the signal by their mix: the convolution is linear, so halfway across is the
    // two corners' mean exactly.
    let input = two_tones(12_000);
    let run = |x: f64| {
        let mut device = saturator(&[
            (CONVOLUTION, 1.0),
            (CONVOLUTION_MIX, 100.0),
            (CONVOLUTION_X, x),
        ]);
        device.load_sample(0, Some(one_tap(0.5)));
        assert!(device.load_state(&corners([USER_IMPULSE, 10, NO_IMPULSE, NO_IMPULSE])));
        render(&mut device, &input, 480)
    };
    let dry = {
        let mut device = saturator(&[]);
        render(&mut device, &input, 480)
    };
    let file = run(0.0);
    for (wet, plain) in file.iter().zip(&dry) {
        assert!(
            (wet - 0.5 * plain).abs() < 1e-9,
            "the file's one tap is not a gain of a half"
        );
    }
    let echoes = run(100.0);
    assert!(
        echoes
            .iter()
            .zip(&dry)
            .any(|(a, b)| (a - 0.5 * b).abs() > 1e-3),
        "corner B played corner A's impulse"
    );
    let halfway = run(50.0);
    for index in 0..input.len() {
        let mean = 0.5 * (file[index] + echoes[index]);
        assert!((halfway[index] - mean).abs() < 1e-9, "at {index}");
    }
}

#[test]
fn the_convolution_width_narrows_to_mono_and_the_order_swaps() {
    let tone = sine(300.0, 0.5, 12_000, GATE_RATE);
    let quiet: Vec<f64> = tone.iter().map(|x| 0.3 * x).collect();
    // Width 0: one channel's worth in both.
    let mut device = saturator(&[
        (CONVOLUTION, 1.0),
        (CONVOLUTION_MIX, 100.0),
        (CONVOLUTION_WIDTH, 0.0),
    ]);
    device.load_sample(0, Some(one_tap(1.0)));
    assert!(device.load_state(&corners([USER_IMPULSE, NO_IMPULSE, NO_IMPULSE, NO_IMPULSE])));
    let (left, right) = render_stereo(&mut device, &tone, &quiet, 480);
    for (l, r) in left.iter().zip(&right) {
        assert!((l - r).abs() < 1e-12);
    }
    // ⛔ The order: a one-tap file of a tenth turns the signal down BEFORE the drive when the
    // convolution comes first, so it distorts less.
    let third = |order: f64| {
        let mut device = saturator(&[
            (ORDER, order),
            (CONVOLUTION, 1.0),
            (CONVOLUTION_MIX, 100.0),
            (DYNAMICS, 0.0),
            (band(0, B_STYLE), style("Soft Clip Hard")),
        ]);
        device.load_sample(0, Some(one_tap(0.1)));
        assert!(device.load_state(&corners([USER_IMPULSE, NO_IMPULSE, NO_IMPULSE, NO_IMPULSE])));
        let out = render(&mut device, &tone, 480);
        third_db(&out[6_000..], 300.0)
    };
    assert!(
        third(1.0) < third(0.0) - 10.0,
        "first {:.1}, after {:.1}",
        third(1.0),
        third(0.0)
    );
}

#[test]
fn the_post_filter_sings_past_full_resonance() {
    // ⛔ The resonant low-pass after the bands: below full resonance an impulse dies away; at
    // full resonance the loop's gain passes one and it sings at its cutoff on its own, held at a
    // level by the saturated state.
    let mut kick = vec![0.0; 96_000];
    kick[100] = 0.5;
    let run = |resonance: f64| {
        let mut device = saturator(&[
            (FILTER_ON, 1.0),
            (FILTER_CUTOFF, 1_000.0),
            (FILTER_RESONANCE, resonance),
        ]);
        render(&mut device, &kick, 480)
    };
    let damped = run(60.0);
    assert!(
        rms_db(&damped[48_000..]) < -100.0,
        "a damped filter rang on"
    );
    let singing = run(100.0);
    let tail = &singing[48_000..];
    assert!(
        rms_db(tail) > -40.0,
        "at full resonance it fell to {:.1} dB",
        rms_db(tail)
    );
    assert!(magnitude_at(tail, 1_000.0, GATE_RATE) > 4.0 * magnitude_at(tail, 1_500.0, GATE_RATE));
    // Below resonance it is a low-pass.
    let low = |hz: f64| {
        let mut device = saturator(&[
            (FILTER_ON, 1.0),
            (FILTER_CUTOFF, 1_000.0),
            (FILTER_RESONANCE, 0.0),
            (DYNAMICS, 0.0),
        ]);
        let input = sine(hz, 0.05, 24_000, GATE_RATE);
        let out = render(&mut device, &input, 480);
        magnitude_at(&out[12_000..], hz, GATE_RATE)
    };
    assert!(level::to_db(low(8_000.0) / low(200.0)) < -24.0);
}

#[test]
fn the_air_stage_lifts_the_top_and_its_link_moves_both() {
    let gain = |edits: &[(usize, f64)], hz: f64| {
        let mut all = vec![(DYNAMICS, 0.0)];
        all.extend(linear_band(0));
        all.extend_from_slice(edits);
        let mut device = saturator(&all);
        let input = sine(hz, 0.1, 24_000, GATE_RATE);
        let out = render(&mut device, &input, 480);
        level::to_db(magnitude_at(&out[12_000..], hz, GATE_RATE) / 0.1)
    };
    let top = gain(&[(AIR_ON, 1.0), (AIR_TOP, 100.0)], 14_000.0) - gain(&[], 14_000.0);
    let body = gain(&[(AIR_ON, 1.0), (AIR_BODY, 100.0)], 3_500.0) - gain(&[], 3_500.0);
    let bass =
        gain(&[(AIR_ON, 1.0), (AIR_TOP, 100.0), (AIR_BODY, 100.0)], 100.0) - gain(&[], 100.0);
    assert!(top > 3.0, "Air Top lifted 14 kHz by {top:.1} dB");
    assert!(body > 3.0, "Air Body lifted 3.5 kHz by {body:.1} dB");
    assert!(bass.abs() < 0.5, "the air moved the bass by {bass:.2} dB");
    // ⛔ Linked, the top follows the body whatever the top is set to.
    let linked = gain(
        &[
            (AIR_ON, 1.0),
            (AIR_BODY, 100.0),
            (AIR_TOP, 0.0),
            (AIR_LINK, 1.0),
        ],
        14_000.0,
    ) - gain(&[], 14_000.0);
    assert!(linked > 3.0, "linked, the top moved by {linked:.1} dB");
}

#[test]
fn auto_gain_matches_the_level_it_was_given_and_the_limiter_holds_its_ceiling() {
    let input = sine(200.0, 0.1, 96_000, GATE_RATE);
    let mut device = saturator(&[
        (DRIVE, 30.0),
        (AUTO_GAIN, 1.0),
        (band(0, B_STYLE), style("Heavy Stack")),
    ]);
    let out = render(&mut device, &input, 480);
    let difference = rms_db(&out[72_000..]) - rms_db(&input[72_000..]);
    assert!(difference.abs() < 1.0, "matched to {difference:.2} dB");
    let loud = sine(200.0, 0.9, 24_000, GATE_RATE);
    let mut device = saturator(&[
        (OUTPUT, 12.0),
        (LIMITER, 1.0),
        (band(0, B_STYLE), style("Soft Clip Firm")),
    ]);
    let out = render(&mut device, &loud, 480);
    let ceiling = level::from_db(-0.3);
    assert!(
        out.iter().all(|s| s.abs() <= ceiling + 1e-12),
        "the limiter let a peak through"
    );
    assert!(out[12_000..].iter().fold(0.0_f64, |a, s| a.max(s.abs())) > 0.9 * ceiling);
}

#[test]
fn input_and_pan_act_before_the_bands() {
    let input = sine(500.0, 0.05, 24_000, GATE_RATE);
    let run = |edits: &[(usize, f64)]| {
        let mut all = vec![(DYNAMICS, 0.0)];
        all.extend(linear_band(0));
        all.extend_from_slice(edits);
        let mut device = saturator(&all);
        let (left, right) = render_stereo(&mut device, &input, &input, 480);
        (
            magnitude_at(&left[12_000..], 500.0, GATE_RATE),
            magnitude_at(&right[12_000..], 500.0, GATE_RATE),
        )
    };
    let (unity, _) = run(&[]);
    let (lifted, _) = run(&[(INPUT, 12.0)]);
    assert!((level::to_db(lifted / unity) - 12.0).abs() < 0.2);
    let (left, right) = run(&[(PAN, 100.0)]);
    assert!(left < 1e-9 && (right / unity - 1.0).abs() < 1e-3);
}

// ── Modulation ──────────────────────────────────────────────────────────────────────────────

/// The RMS of each `window` of `signal`, in decibels.
fn windows_db(signal: &[f64], window: usize) -> Vec<f64> {
    signal.chunks(window).map(rms_db).collect()
}

#[test]
fn an_lfo_moves_its_target_in_the_audio() {
    let input = sine(500.0, 0.1, 48_000, GATE_RATE);
    let mut edits = vec![
        (DYNAMICS, 0.0),
        (lfo(0, L_RATE), 4.0),
        (lfo(0, L_SMOOTH), 0.0),
        (slot(0, S_SOURCE), source_named("LFO 1")),
        (slot(0, S_TARGET), target_named("Output")),
        (slot(0, S_AMOUNT), 50.0),
    ];
    edits.extend(linear_band(0));
    let mut device = saturator(&edits);
    let out = render(&mut device, &input, 480);
    let levels = windows_db(&out[4_800..], 600);
    let (low, high) = levels
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    assert!(
        high - low > 24.0,
        "the LFO moved the output by {:.1} dB",
        high - low
    );
}

#[test]
fn midi_in_the_block_moves_the_controls_it_is_routed_to() {
    // ⛔ Velocity, a controller and the pitch wheel, as MIDI sources: notes placed in the block
    // by hand (the graph hands notes only to instruments today), each moving the output.
    let input = sine(500.0, 0.1, 28_800, GATE_RATE);
    let routed = |kind: f64, controller: f64| {
        let mut edits = vec![
            (DYNAMICS, 0.0),
            (midi(0, M_KIND), kind),
            (midi(0, M_CONTROLLER), controller),
            (slot(0, S_SOURCE), source_named("MIDI 1")),
            (slot(0, S_TARGET), target_named("Output")),
            // ⚠ A quarter of Output's 36 dB of travel: nine decibels, well under its top.
            (slot(0, S_AMOUNT), 25.0),
        ];
        edits.extend(linear_band(0));
        saturator(&edits)
    };
    let lift = |out: &[f64]| rms_db(&out[19_200..28_800]) - rms_db(&out[2_400..9_600]);
    let mut device = routed(0.0, 0.0);
    let out = render_with_notes(
        &mut device,
        &input,
        480,
        &[(9_600, NoteMessage::on(60, 1.0))],
    );
    assert!(
        (lift(&out) - 9.0).abs() < 0.5,
        "velocity lifted it {:.1} dB",
        lift(&out)
    );
    let mut device = routed(4.0, 74.0);
    let turn = NoteMessage::Channel(Expression::Controller {
        controller: 74,
        value: 127,
    });
    let out = render_with_notes(&mut device, &input, 480, &[(9_600, turn)]);
    assert!(
        (lift(&out) - 9.0).abs() < 0.5,
        "CC 74 lifted it {:.1} dB",
        lift(&out)
    );
    let mut device = routed(1.0, 0.0);
    let bend = NoteMessage::Channel(Expression::Bend {
        semitones: -2.0,
        position: -0.5,
    });
    let out = render_with_notes(&mut device, &input, 480, &[(9_600, bend)]);
    assert!(
        (lift(&out) + 4.5).abs() < 0.5,
        "the wheel moved it {:.1} dB",
        lift(&out)
    );
}

#[test]
fn an_envelope_rises_on_a_note_and_falls_on_its_release() {
    let input = sine(500.0, 0.1, 48_000, GATE_RATE);
    let mut edits = vec![
        (DYNAMICS, 0.0),
        (envelope(0, E_TRIGGER), 8.0),
        (envelope(0, E_ATTACK), 1.0),
        (envelope(0, E_DECAY), 1.0),
        (envelope(0, E_SUSTAIN), 100.0),
        (envelope(0, E_RELEASE), 20.0),
        (slot(0, S_SOURCE), source_named("Envelope 1")),
        (slot(0, S_TARGET), target_named("Output")),
        (slot(0, S_AMOUNT), 25.0),
    ];
    edits.extend(linear_band(0));
    let mut device = saturator(&edits);
    let out = render_with_notes(
        &mut device,
        &input,
        480,
        &[
            (9_600, NoteMessage::on(60, 0.7)),
            (24_000, NoteMessage::off(60)),
        ],
    );
    let before = rms_db(&out[2_400..9_600]);
    let held = rms_db(&out[14_400..24_000]);
    let after = rms_db(&out[36_000..48_000]);
    assert!(
        (held - before - 9.0).abs() < 0.5,
        "held: {:.1} dB up",
        held - before
    );
    assert!(
        (after - before).abs() < 0.5,
        "released: {:.1} dB off",
        after - before
    );
}

#[test]
fn a_follower_rides_the_level_it_follows() {
    // ⛔ An envelope follower on the input, routed against the output: a louder input is turned
    // down further than a quiet one — a compressor made of the matrix.
    let gain_at = |amplitude: f64| {
        let mut edits = vec![
            (DYNAMICS, 0.0),
            (follower(0, F_SOURCE), 0.0),
            (follower(0, F_ATTACK), 1.0),
            (follower(0, F_RELEASE), 50.0),
            (slot(0, S_SOURCE), source_named("Follower 1")),
            (slot(0, S_TARGET), target_named("Output")),
            (slot(0, S_AMOUNT), -50.0),
        ];
        edits.extend(linear_band(0));
        let mut device = saturator(&edits);
        let input = sine(500.0, amplitude, 24_000, GATE_RATE);
        let out = render(&mut device, &input, 480);
        level::to_db(magnitude_at(&out[12_000..], 500.0, GATE_RATE) / amplitude)
    };
    let squeeze = gain_at(0.5) - gain_at(0.01);
    assert!(
        squeeze < -8.0,
        "the follower moved the loud tone only {squeeze:.1} dB further"
    );
}

#[test]
fn the_tick_grid_makes_the_host_block_irrelevant() {
    // ⛔ Every source, every split and every corner run on an absolute 32-frame grid, so a busy
    // setting renders the same whether the host hands over one frame or 512.
    let input = two_tones(24_000);
    let edits = [
        (BANDS, 3.0),
        (band(1, B_STYLE), style("Amp Crunch")),
        (band(1, B_FEEDBACK), 40.0),
        (band(2, B_STYLE), style("Bit Crush")),
        (lfo(0, L_RATE), 3.0),
        (slot(0, S_SOURCE), 1.0),
        (slot(0, S_TARGET), target_named("Band 2 Drive")),
        (slot(0, S_AMOUNT), 40.0),
        (AIR_BODY, 40.0),
        (FILTER_ON, 1.0),
        (FILTER_RESONANCE, 70.0),
        (AUTO_GAIN, 1.0),
    ];
    let reference = {
        let mut device = saturator(&edits);
        render(&mut device, &input, 32)
    };
    for block in [1, 441, 480, 512] {
        let mut device = saturator(&edits);
        let out = render(&mut device, &input, block);
        let worst = out
            .iter()
            .zip(&reference)
            .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
        assert!(worst < 1e-12, "{block}-frame blocks differ by {worst:e}");
    }
}

// ── The shared matrix, through this device's layout ───────────────────────────────

/// A Saturator's controls with `edits` made, for the matrix alone.
fn matrix_params(edits: &[(usize, f64)]) -> Params {
    let spec = crate::registry::find("saturator").expect("in the roster");
    let mut params = Params::new(spec);
    for (index, value) in edits {
        params.set(*index, *value);
    }
    params
}

#[test]
fn a_free_lfo_completes_its_cycle_at_its_rate() {
    // ⛔ One hertz is one cycle a second: the default sine of sixteen steps is back where it
    // started after 48 000 samples, and halfway through it is at the other side.
    let p = matrix_params(&[(lfo(0, L_RATE), 1.0), (lfo(0, L_SMOOTH), 0.0)]);
    let mut modulation = Modulation::new(MATRIX_DOMAINS);
    modulation.prepare(48_000.0, COUNT);
    let context = Context::default();
    let mut seen = Vec::new();
    for tick in 0..1_500 {
        modulation.advance(&p, &MATRIX, &context, tick * TICK, TICK);
        seen.push(modulation.values[mod_matrix::FIRST_LFO]);
    }
    // Just past a quarter of the way in, the sine's top step; past three quarters, its
    // bottom one. (Inside the steps, not on their edges.)
    assert!((seen[380] - 1.0).abs() < 0.01, "{}", seen[380]);
    assert!((seen[1_130] + 1.0).abs() < 0.01, "{}", seen[1_130]);
}

#[test]
fn a_synced_lfo_follows_the_transport() {
    // ⛔ A one-bar LFO at 120 bpm is two seconds, and locked to the bar: the playhead half a
    // bar in puts it half a cycle in, whatever ran before.
    let p = matrix_params(&[(lfo(0, L_SYNC), 5.0), (lfo(0, L_SMOOTH), 0.0)]);
    let mut modulation = Modulation::new(MATRIX_DOMAINS);
    modulation.prepare(48_000.0, COUNT);
    let context = Context {
        rolling: true,
        playhead_ticks: 960 * 2 + 480,
        ..Context::default()
    };
    modulation.advance(&p, &MATRIX, &context, 0, TICK);
    // Two and a half beats of four: step 10 of 16 — the sine's value there.
    let expected = (core::f64::consts::TAU * 10.0 / 16.0).sin();
    assert!((modulation.values[mod_matrix::FIRST_LFO] - expected).abs() < 1e-9);
}

#[test]
fn a_random_step_is_the_seeds_and_only_the_seeds() {
    let p = matrix_params(&[(lfo(0, L_RATE), 20.0), (lfo(0, L_SMOOTH), 0.0)]);
    let take = |seed: u64| {
        let mut modulation = Modulation::new(MATRIX_DOMAINS);
        modulation.prepare(48_000.0, COUNT);
        for step in &mut modulation.steps[0] {
            step.random = true;
        }
        let context = Context {
            seed,
            ..Context::default()
        };
        (0..400)
            .map(|tick| {
                modulation.advance(&p, &MATRIX, &context, tick * TICK, TICK);
                modulation.values[mod_matrix::FIRST_LFO]
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(take(7), take(7));
    assert_ne!(take(7), take(8));
}

#[test]
fn an_envelope_follows_its_stages_on_a_midi_note() {
    let p = matrix_params(&[
        (envelope(0, E_TRIGGER), 8.0),
        (envelope(0, E_ATTACK), 10.0),
        (envelope(0, E_DECAY), 10.0),
        (envelope(0, E_SUSTAIN), 40.0),
        (envelope(0, E_RELEASE), 10.0),
    ]);
    let mut modulation = Modulation::new(MATRIX_DOMAINS);
    modulation.prepare(48_000.0, COUNT);
    let context = Context::default();
    modulation.hear(NoteMessage::on(60, 1.0));
    let mut values = Vec::new();
    for tick in 0..60 {
        if tick == 40 {
            modulation.hear(NoteMessage::off(60));
        }
        modulation.advance(&p, &MATRIX, &context, tick * TICK, TICK);
        values.push(modulation.values[mod_matrix::FIRST_ENVELOPE]);
    }
    let peak = values.iter().fold(0.0_f64, |a, v| a.max(*v));
    assert!((peak - 1.0).abs() < 0.05, "it peaked at {peak}");
    assert!((values[39] - 0.4).abs() < 1e-9, "sustain {}", values[39]);
    assert!(values[59] < 1e-9, "released to {}", values[59]);
}

#[test]
fn a_follower_reads_its_band() {
    let p = matrix_params(&[(follower(0, F_SOURCE), 4.0)]);
    let mut modulation = Modulation::new(MATRIX_DOMAINS);
    modulation.prepare(48_000.0, COUNT);
    let context = Context::default();
    for tick in 0..300 {
        // Band 3: after the input and the side chain.
        modulation.levels[HEARD_BANDS + 2] = 0.5;
        modulation.advance(&p, &MATRIX, &context, tick * TICK, TICK);
    }
    // −6 dB on a 60 dB scale.
    let expected = (60.0 + crate::level::to_db(0.5)) / 60.0;
    assert!((modulation.values[mod_matrix::FIRST_FOLLOWER] - expected).abs() < 0.01);
}

#[test]
fn a_slot_moves_its_target_in_travel_and_a_slot_can_move_a_slot() {
    let spec = crate::registry::find("saturator").expect("in the roster");
    // Macro 1 at full, routed at 50 % onto the first crossover: half its travel up.
    let crossover = super::controls::CROSSOVER_1;
    let target_index = super::controls::GLOBAL_TARGETS
        .iter()
        .position(|c| *c == crossover)
        .expect("a target");
    #[allow(clippy::cast_precision_loss)]
    let mut p = matrix_params(&[
        (macro_control(0, K_VALUE), 100.0),
        (slot(0, S_SOURCE), 11.0),
        (slot(0, S_TARGET), target_index as f64),
        (slot(0, S_AMOUNT), 50.0),
    ]);
    let mut modulation = Modulation::new(MATRIX_DOMAINS);
    modulation.prepare(48_000.0, COUNT);
    let mut effective = vec![0.0; COUNT];
    modulation.advance(&p, &MATRIX, &Context::default(), 0, TICK);
    modulation.apply(&p, &MATRIX, spec.params, &mut effective);
    let travel = spec.params[crossover].to_travel(spec.params[crossover].default) + 0.5;
    assert!((effective[crossover] - spec.params[crossover].from_travel(travel)).abs() < 1e-9);
    // Slot 2: Macro 2 at full, at −100 %, aimed at slot 1's amount — slot 1 now adds nothing.
    let slot_one_amount = super::controls::TARGETS
        .iter()
        .position(|name| *name == "Mod 1 Amount")
        .expect("a target");
    #[allow(clippy::cast_precision_loss)]
    for (index, value) in [
        (macro_control(1, K_VALUE), 100.0),
        (slot(1, S_SOURCE), 12.0),
        (slot(1, S_TARGET), slot_one_amount as f64),
        (slot(1, S_AMOUNT), -50.0),
    ] {
        p.set(index, value);
    }
    modulation.advance(&p, &MATRIX, &Context::default(), TICK, TICK);
    modulation.apply(&p, &MATRIX, spec.params, &mut effective);
    assert!((effective[crossover] - spec.params[crossover].default).abs() < 1e-6);
}

// ── The modulation, bit for bit ────────────────────────────────────────

/// FNV-1a over every sample's bits: one number for a render.
fn bits_of(signal: &[f64]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for sample in signal {
        for byte in sample.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// The next of a fixed sequence in `0.0 .. 1.0`: this test's own choices, never the engine's.
fn next_choice(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    #[allow(clippy::cast_precision_loss)]
    let unit = (*state >> 11) as f64 / (1_u64 << 53) as f64;
    unit
}

/// ⛔ A Saturator with EVERY control of its modulation set somewhere on its travel by `seed`
/// (four LFOs, two envelopes, two followers, two MIDI sources, six macros and all fifty slots,
/// their sources, targets and amounts), its LFOs' steps too, over three bands to move.
fn a_modulated_saturator(seed: u64) -> Saturator {
    let spec = crate::registry::find("saturator").expect("in the roster");
    let mut state = seed;
    let mut edits = vec![
        (BANDS, 3.0),
        (band(1, B_STYLE), style("Amp Crunch")),
        (band(2, B_STYLE), style("Bit Crush")),
        (FILTER_ON, 1.0),
    ];
    for index in LFO_BASE..COUNT {
        let value = spec.params[index].from_travel(next_choice(&mut state));
        edits.push((index, value));
    }
    let mut device = saturator(&edits);
    let mut steps = mod_matrix::default_steps();
    for lane in &mut steps {
        for step in lane.iter_mut() {
            step.value = next_choice(&mut state).mul_add(2.0, -1.0);
            step.random = next_choice(&mut state) < 0.25;
        }
    }
    assert!(device.load_state(&encode_state(
        &steps,
        [NO_IMPULSE, NO_IMPULSE, NO_IMPULSE, NO_IMPULSE]
    )));
    device
}

/// What each render of [`the_modulation_renders_the_bits_it_always_did`] is, in order: seed 1
/// in 480-frame blocks, seed 1 in 64-frame blocks, seed 2 … seed 4.
///
/// ⛔ **First recorded from `Wavelyne Saturator`'s own modulation engine, before it was ported
/// onto the shared matrix** (`devices::mod_matrix`, *never two of the same*): that port left
/// all eight as they were, which was its proof. A number here changes only with a deliberate
/// change of what the device renders.
///
/// ▶ **Re-recorded once, on purpose, 2026-11-16** (the gates of M12–M14, row 166: the band
/// split onto `crate::crossover::Tree`). These renders split three bands at 24 dB/oct, where
/// the tree's splits are the old ones to the bit and its all-pass is the same function as the
/// old split-again-and-add, rounded differently. Against the old renders, kept to compare, the
/// eight moved by at most −234 dB of their peak (a last digit in most samples): nothing an ear
/// or a converter resolves. They began `0x2b4b…f23a` before.
///
/// ⚠ **Taken on Windows, so held on Windows** (as `tests/the_granulars_measured.rs`'s
/// fingerprints are): the modulation calls the platform's `sin`, `exp` and `powf`, and glibc
/// rounds some of them differently in the last place from Windows' runtime, so Linux makes
/// Linux's bits, not these (676.5's `ci:linux`, 2026-11-19, the first Linux run since this test
/// landed). Every platform holds what else the bits meant: each render the same twice.
#[cfg(target_os = "windows")]
const MODULATED_BITS: [u64; 8] = [
    0xd763_68f4_3d39_daae,
    0xfe34_8549_ea74_83b2,
    0x26d2_a67c_1352_7ca3,
    0x8a65_6a6f_3bea_da00,
    0x9d82_5a4c_7bb8_993f,
    0x9d82_5a4c_7bb8_993f,
    0x6bc7_08e1_6d7e_6c26,
    0x2319_aaf1_ef57_7b29,
];

#[test]
fn the_modulation_renders_the_bits_it_always_did() {
    let input = two_tones(9_600);
    let notes = [
        (1_200, NoteMessage::on(60, 0.8)),
        (
            2_400,
            NoteMessage::Channel(Expression::Controller {
                controller: 74,
                value: 90,
            }),
        ),
        (
            3_600,
            NoteMessage::Channel(Expression::Bend {
                semitones: 1.0,
                position: 0.5,
            }),
        ),
        (6_000, NoteMessage::off(60)),
        (7_200, NoteMessage::on(67, 0.4)),
    ];
    let mut found = Vec::new();
    for seed in 1..=4_u64 {
        for block in [480, 64] {
            let mut device = a_modulated_saturator(seed);
            let out = render_with_notes(&mut device, &input, block, &notes);
            assert!(
                out.iter().all(|sample| sample.is_finite()),
                "seed {seed}, {block}-frame blocks: not a number"
            );
            // ⚠ A render that is silence or one value proves nothing about a modulation.
            let moved = out
                .windows(2)
                .filter(|pair| pair[0].to_bits() != pair[1].to_bits())
                .count();
            assert!(
                moved > out.len() / 2,
                "seed {seed}, {block}-frame blocks: the render barely moves ({moved} steps)"
            );
            // ⛔ On every platform: the same render, twice, the same bits.
            let again = render_with_notes(&mut a_modulated_saturator(seed), &input, block, &notes);
            assert_eq!(
                bits_of(&out),
                bits_of(&again),
                "seed {seed}, {block}-frame blocks: two renders differ"
            );
            found.push(bits_of(&out));
        }
    }
    #[cfg(target_os = "windows")]
    assert_eq!(
        found, MODULATED_BITS,
        "⛔ the modulation renders other bits than it did: {found:#x?}"
    );
    #[cfg(not(target_os = "windows"))]
    assert_eq!(found.len(), 8, "every seed at both block sizes");
}

// ── Its own data, the randomise, the readings ───────────────────────────────────────────────

#[test]
fn its_own_data_round_trips_and_a_bad_block_is_refused() {
    let mut steps = mod_matrix::default_steps();
    steps[2][5] = mod_matrix::Step {
        value: -0.25,
        random: true,
    };
    let bytes = encode_state(&steps, [3, NO_IMPULSE, USER_IMPULSE, 0]);
    let mut device = saturator(&[]);
    assert!(device.load_state(&bytes));
    assert_eq!(device.modulation.steps[2][5], steps[2][5]);
    assert_eq!(device.impulses, [3, NO_IMPULSE, USER_IMPULSE, 0]);
    assert!(
        !device.load_state(&bytes[..bytes.len() - 1]),
        "a short block was taken"
    );
    let mut wrong = bytes.clone();
    wrong[0] = b'X';
    assert!(
        !device.load_state(&wrong),
        "a block with no magic was taken"
    );
    let mut far = bytes;
    let last = far.len() - 1;
    far[last] = 200;
    assert!(
        !device.load_state(&far),
        "an impulse past the generated list was taken"
    );
}

#[test]
fn a_randomise_is_the_seeds_and_never_the_harmonics() {
    assert_eq!(random_styles(7), random_styles(7));
    assert_ne!(random_styles(7), random_styles(8));
    for (control, value) in random_styles(11) {
        assert!(value >= 1.0, "control {control} drew the Harmonics style");
        #[allow(clippy::cast_precision_loss)]
        let top = (STYLES.len() - 1) as f64;
        assert!(value <= top);
    }
}

#[test]
fn the_readings_report_the_input_the_output_and_each_band() {
    let input = two_tones(24_000);
    let mut device = saturator(&[
        (BANDS, 3.0),
        (CROSSOVER_1, 1_000.0),
        (CROSSOVER_1 + 1, 4_000.0),
    ]);
    let _ = render(&mut device, &input, 480);
    let mut readings = [0.0_f32; READINGS];
    assert!(device.readings(&mut readings));
    assert!(
        (readings[0] + 4.4).abs() < 1.5,
        "input read {} dB",
        readings[0]
    );
    // The 200 Hz tone in the first band, the 5 kHz one in the third.
    for band_index in [0, 2] {
        assert!(
            readings[2 + band_index] > -12.0,
            "band {band_index} read {}",
            readings[2 + band_index]
        );
    }
    assert!(readings[5] <= -119.0, "an unused band read {}", readings[5]);
}
