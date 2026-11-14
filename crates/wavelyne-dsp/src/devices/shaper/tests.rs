//! `Wavelyne Shaper`'s own tests — each feature proved the way TASK-649 asks: an analytic answer,
//! a planted signal, a measured constant.

use super::controls::{self, common as offset, kind, specific, KINDS, KIND_IDS, STRIDE};
use super::curve::{fraction, Curve, Point, Segment, Table, TABLE_SIZE};
use super::shapes;
use super::state::{self, BankSlot, ShaperState, BANDS};
use super::timing::{self, Cycle};
use crate::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};
use crate::registry;
use crate::testing::{self, magnitude_at, sine, GATE_RATE};

const RATE: f64 = GATE_RATE;
/// One bar at the default 120 BPM in 4/4, frames.
const BAR: usize = 96_000;

/// The control index of `id`.
fn index(id: &str) -> usize {
    registry::find("shaper")
        .and_then(|spec| spec.index_of(id))
        .unwrap_or_else(|| panic!("the shaper has no control {id}"))
}

/// A shaper with `controls` set by id, built as the engine builds one. ⚠ Every kind is off unless
/// a control turns it on — the volume's default on is turned off here.
fn shaper(controls: &[(&str, f64)]) -> Box<dyn StockDevice> {
    let mut values: Vec<(usize, f64)> = vec![(index("volume_on"), 0.0)];
    values.extend(controls.iter().map(|(id, value)| (index(id), *value)));
    registry::build_with("shaper", &values, RATE, 512).expect("it builds")
}

/// Load `state` into `device` (whole, or the test fails).
fn load(device: &mut dyn StockDevice, state: &ShaperState) {
    assert!(
        device.load_state(&state::encode(state)),
        "the state was refused"
    );
}

/// A state with lane A of `kind`'s band 0 drawn as `curve`.
fn drawn(kind: usize, curve: Curve) -> ShaperState {
    let mut state = ShaperState::default();
    state.curves[kind][0][0] = Some(curve);
    state
}

/// The context every render here runs in: rolling at 120 BPM, the playhead not advancing (the
/// device's own clock counts).
fn context() -> Context<'static> {
    Context {
        sample_rate: RATE,
        rolling: true,
        ..Context::default()
    }
}

/// ⛔ Render a stereo pair in blocks of `block`, handing each block its notes (`(frame, message)`
/// in absolute frames) and, when given, a side-chain.
fn render(
    device: &mut dyn StockDevice,
    left: &[f64],
    right: &[f64],
    block: usize,
    notes: &[(usize, NoteMessage)],
    key: Option<(&[f64], &[f64])>,
) -> (Vec<f64>, Vec<f64>) {
    let frames = left.len().min(right.len());
    let mut out_l = Vec::with_capacity(frames);
    let mut out_r = Vec::with_capacity(frames);
    let mut scratch = vec![0.0_f64; block * CHANNELS];
    let mut at = 0;
    while at < frames {
        let take = block.min(frames - at);
        scratch[..take].copy_from_slice(&left[at..at + take]);
        scratch[block..block + take].copy_from_slice(&right[at..at + take]);
        let timed: Vec<TimedNote> = notes
            .iter()
            .filter(|(frame, _)| (at..at + take).contains(frame))
            .map(|(frame, message)| TimedNote {
                frame: u32::try_from(frame - at).expect("a frame"),
                message: *message,
            })
            .collect();
        {
            let (head, rest) = scratch.split_at_mut(block);
            let mut frame = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &timed,
                context: context(),
            };
            match key {
                Some((kl, kr)) => {
                    device.process_keyed(&mut frame, [&kl[at..at + take], &kr[at..at + take]])
                }
                None => device.process(&mut frame),
            }
        }
        out_l.extend_from_slice(&scratch[..take]);
        out_r.extend_from_slice(&scratch[block..block + take]);
        at += take;
    }
    (out_l, out_r)
}

/// A constant.
fn dc(level: f64, frames: usize) -> Vec<f64> {
    vec![level; frames]
}

/// Decibels of a ratio.
fn db(ratio: f64) -> f64 {
    20.0 * ratio.abs().max(1e-12).log10()
}

// ─────────────────────────────────────────────────────────────────────────────
// The controls
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn the_control_indices_name_the_registrys_controls() {
    let spec = registry::find("shaper").expect("on the roster");
    assert_eq!(spec.params.len(), controls::COUNT);
    for (at, id) in [
        (controls::MASTER_MIX, "master_mix"),
        (controls::OUTPUT, "output"),
        (controls::SWING, "swing"),
        (controls::PULSE_WIDTH, "pulse_width"),
        (controls::VELOCITY_WIDTH, "velocity_width"),
        (controls::NOTE_TRANSPOSE, "note_transpose"),
        (controls::DETECTOR, "detector"),
        (controls::DETECTOR_SOURCE, "detector_source"),
        (controls::DETECTOR_THRESHOLD, "detector_threshold"),
        (controls::DETECTOR_LOW_CUT, "detector_low_cut"),
        (controls::DETECTOR_HIGH_CUT, "detector_high_cut"),
        (controls::DETECTOR_SHIFT, "detector_shift"),
        (controls::DETECTOR_HOLD, "detector_hold"),
        (controls::FOLLOW_SOURCE, "follow_source"),
        (controls::BANK, "bank"),
        (controls::BANK_SYNC, "bank_sync"),
        (controls::SEED, "seed"),
    ] {
        assert_eq!(spec.params[at].id, id, "control {at}");
    }
    let suffixes = [
        (offset::ON, "on"),
        (offset::SYNC, "sync"),
        (offset::RATE, "rate"),
        (offset::TRIGGER, "trigger"),
        (offset::LOOP, "loop"),
        (offset::END, "end"),
        (offset::PHASE, "phase"),
        (offset::SMOOTHING, "smoothing"),
        (offset::DEPTH, "depth"),
        (offset::MIX, "mix"),
        (offset::BANDS, "bands"),
        (offset::CROSSOVER_1, "crossover_1"),
        (offset::CROSSOVER_2, "crossover_2"),
        (offset::BAND_SLOPE, "band_slope"),
        (offset::LOW_MIX, "low_mix"),
        (offset::MID_MIX, "mid_mix"),
        (offset::HIGH_MIX, "high_mix"),
        (offset::BAND_SOLO, "band_solo"),
        (offset::FOLLOW, "follow"),
        (offset::FOLLOW_ATTACK, "follow_attack"),
        (offset::FOLLOW_RELEASE, "follow_release"),
        (offset::FOLLOW_MODE, "follow_mode"),
    ];
    assert_eq!(suffixes.len(), STRIDE);
    for (kind, id) in KIND_IDS.iter().enumerate() {
        for (at, suffix) in suffixes {
            assert_eq!(
                spec.params[controls::at(kind, at)].id,
                format!("{id}_{suffix}"),
                "{id}'s {suffix}"
            );
        }
    }
    for (at, id) in [
        (specific::VOLUME_TRIM, "volume_trim"),
        (specific::VOLUME_DUCK, "volume_duck"),
        (specific::VOLUME_DUCK_LENGTH, "volume_duck_length"),
        (specific::PAN_LAW, "pan_law"),
        (specific::PAN_DELAY, "pan_delay"),
        (specific::PAN_DELAY_MIX, "pan_delay_mix"),
        (specific::PAN_OFFSET, "pan_offset"),
        (specific::PAN_RANDOM, "pan_random"),
        (specific::WIDTH_COMPENSATION, "width_compensation"),
        (specific::FILTER_TYPE, "filter_type"),
        (specific::FILTER_SLOPE, "filter_slope"),
        (specific::FILTER_CHARACTER, "filter_character"),
        (specific::FILTER_LOW, "filter_low"),
        (specific::FILTER_HIGH, "filter_high"),
        (specific::FILTER_RESONANCE, "filter_resonance"),
        (specific::FILTER_SPREAD, "filter_spread"),
        (specific::FILTER_DRIVE, "filter_drive"),
        (specific::FILTER_SELF_OSCILLATION, "filter_self_oscillation"),
        (specific::FILTER_KEY_TRACK, "filter_key_track"),
        (specific::FILTER_PEAK_GAIN, "filter_peak_gain"),
        (specific::TIME_RANGE, "time_range"),
        (specific::TIME_FADE, "time_fade"),
        (specific::TIME_QUALITY, "time_quality"),
        (specific::HALF_TIME, "half_time"),
        (specific::NOISE_TYPE, "noise_type"),
        (specific::NOISE_TRIM, "noise_trim"),
        (specific::NOISE_LOW_CUT, "noise_low_cut"),
        (specific::NOISE_HIGH_CUT, "noise_high_cut"),
        (specific::NOISE_PITCH, "noise_pitch"),
        (specific::NOISE_MONO, "noise_mono"),
        (specific::NOISE_ONLY, "noise_only"),
        (specific::CRUSH_BITS, "crush_bits"),
        (specific::CRUSH_RATE, "crush_sample_rate"),
        (specific::CRUSH_BIAS, "crush_bias"),
        (specific::CRUSH_DITHER, "crush_dither"),
        (specific::CRUSH_JITTER, "crush_jitter"),
        (specific::CRUSH_ANTI_ALIAS, "crush_anti_alias"),
        (specific::CRUSH_DARKEN, "crush_darken"),
        (specific::DRIVE_CURVE, "drive_curve"),
        (specific::DRIVE_GAIN, "drive_gain"),
        (specific::DRIVE_OUTPUT, "drive_output"),
        (specific::DRIVE_BIAS, "drive_bias"),
        (specific::DRIVE_TONE, "drive_tone"),
        (specific::DRIVE_ACCENT, "drive_accent"),
        (specific::DRIVE_EXPAND, "drive_expand"),
        (specific::PITCH_RANGE, "pitch_range"),
        (specific::PITCH_GRAIN, "pitch_grain"),
        (specific::PITCH_SNAP, "pitch_snap"),
        (specific::COMB_MODE, "comb_mode"),
        (specific::COMB_RANGE, "comb_range"),
        (specific::COMB_FEEDBACK, "comb_feedback"),
        (specific::REVERB_SIZE, "reverb_size"),
        (specific::REVERB_DECAY, "reverb_decay"),
        (specific::REVERB_PRE_DELAY, "reverb_pre_delay"),
        (specific::REVERB_WIDTH, "reverb_width"),
        (specific::REVERB_CLEAR, "reverb_clear"),
        (specific::BANK_SLOT, "bank_slot"),
        (specific::ACCENT, "accent"),
    ] {
        assert_eq!(spec.params[at].id, id, "control {at}");
    }
    // ⚠ The reverb's own ranges are the hosted reverb's, so a value set here is one it takes.
    let reverb = registry::find("reverb").expect("on the roster");
    for (own, theirs) in [
        ("reverb_size", "size"),
        ("reverb_decay", "decay"),
        ("reverb_pre_delay", "predelay"),
        ("reverb_width", "width"),
    ] {
        let a = spec.params[index(own)];
        let b = reverb.params[reverb.index_of(theirs).expect("the reverb has it")];
        assert_eq!(
            (a.min, a.max),
            (b.min, b.max),
            "{own} against the reverb's {theirs}"
        );
    }
}

#[test]
fn every_sync_names_its_cycle() {
    // 1/4 is a quarter note; dotted is half as long again; triplet two thirds; a bar four.
    assert_eq!(timing::cycle_of(16, 1.0, 1.0, 4.0), Cycle::Quarters(1.0));
    assert_eq!(timing::cycle_of(17, 1.0, 1.0, 4.0), Cycle::Quarters(1.5));
    assert_eq!(
        timing::cycle_of(18, 1.0, 1.0, 4.0),
        Cycle::Quarters(2.0 / 3.0)
    );
    assert_eq!(
        timing::cycle_of(1, 1.0, 1.0, 4.0),
        Cycle::Quarters(4.0 / 128.0)
    );
    assert_eq!(timing::cycle_of(22, 1.0, 1.0, 4.0), Cycle::Quarters(4.0));
    assert_eq!(timing::cycle_of(22, 1.0, 1.0, 3.0), Cycle::Quarters(3.0));
    assert_eq!(timing::cycle_of(37, 1.0, 1.0, 4.0), Cycle::Quarters(128.0));
    assert_eq!(timing::cycle_of(0, 3.5, 1.0, 4.0), Cycle::Hertz(3.5));
    assert_eq!(
        timing::cycle_of(controls::SYNCS.len() - 1, 1.0, 220.0, 4.0),
        Cycle::Hertz(220.0)
    );
    assert!((timing::note_hz(69, 0.0) - 440.0).abs() < 1e-9);
    assert!((timing::note_hz(57, 12.0) - 440.0).abs() < 1e-9);
}

#[test]
fn swing_and_pulse_width_bend_where_the_curve_is_read_and_nothing_else() {
    // Straight: the identity.
    for step in 0..=100 {
        let x = f64::from(step) / 100.0;
        assert!((timing::warp(x, 0.5, 0.0) - x).abs() < 1e-12);
    }
    // A pulse width of a quarter puts the cycle's middle a quarter of the way in.
    assert!((timing::warp(0.25, 0.25, 0.0) - 0.5).abs() < 1e-12);
    // Full swing (a third of a step): the second sixteenth starts two thirds of the pair in.
    let step = 1.0 / 16.0;
    assert!((timing::warp(step * 4.0 / 3.0, 0.5, 1.0 / 3.0) - step).abs() < 1e-12);
    // Monotonic, and the cycle still starts and ends where it did.
    let mut last = -1.0;
    for n in 0..=1_000 {
        let warped = timing::warp(f64::from(n) / 1_000.0, 0.3, 0.2);
        assert!(warped >= last, "the read went backwards at {n}");
        last = warped;
    }
    assert!(timing::warp(0.0, 0.3, 0.2).abs() < 1e-12);
}

// ─────────────────────────────────────────────────────────────────────────────
// The curves
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn every_shape_of_ours_is_a_sound_curve() {
    // ⚠ `shapes::of` falls back to a level line on a bad shape; none may.
    let mut all: Vec<Curve> = Vec::new();
    for kind in 0..KINDS {
        all.push(shapes::default_a(kind));
        all.push(shapes::default_b(kind));
    }
    all.extend((0..shapes::DUCKS).map(shapes::duck));
    all.extend([
        shapes::pump(),
        shapes::gate(16, 0.5),
        shapes::tape_stop(),
        shapes::half_time(0.5),
        shapes::stutter(4),
        shapes::reverse(),
        shapes::sine(),
        shapes::triangle(),
        shapes::ramp_up(),
        shapes::ramp_down(),
        shapes::square(),
    ]);
    let fallback = Curve::flat(1.0);
    for (at, curve) in all.iter().enumerate() {
        assert!(
            Curve::from_points(curve.points()).is_some(),
            "shape {at} is not sound"
        );
        // Only the level lines may be the fallback's twin.
        if *curve == fallback {
            assert!(curve.points().len() == 2, "shape {at} fell back");
        }
    }
    // ⚠ The sixteen ducks are sixteen shapes, not one.
    for a in 0..shapes::DUCKS {
        for b in (a + 1)..shapes::DUCKS {
            assert_ne!(
                shapes::duck(a),
                shapes::duck(b),
                "ducks {a} and {b} are one shape"
            );
        }
    }
    assert_eq!(controls::DUCKS.len(), shapes::DUCKS + 1);
}

#[test]
fn every_segment_runs_from_its_start_to_its_point() {
    for segment in Segment::ALL {
        for tension in [-1.0_f32, -0.4, 0.0, 0.5, 1.0] {
            assert!(
                fraction(segment, tension, 0.0).abs() < 1e-6,
                "{segment:?} at {tension} does not start at its start"
            );
            assert!(
                (fraction(segment, tension, 1.0) - 1.0).abs() < 1e-6,
                "{segment:?} at {tension} does not land on its point"
            );
        }
    }
    // A power of a third is the square law a tape stop needs (to the tension's f32).
    assert!((fraction(Segment::Power, 1.0 / 3.0, 0.5) - 0.25).abs() < 1e-6);
    // Four stairs at a tension of −1 + 2·(2/14)… two steps at −1: half way is one step up.
    assert!((fraction(Segment::Stairs, -1.0, 0.5) - 0.5).abs() < 1e-9);
    assert!((fraction(Segment::Stairs, -1.0, 0.49)).abs() < 1e-9);
}

#[test]
fn a_table_reads_its_curve_and_keeps_every_jump_where_it_is() {
    // A ramp with a cliff a third of a cell into cell 700, and a jump on a cell's edge.
    let edge = 512.0 / TABLE_SIZE as f32;
    let cliff = (700.0 + 1.0 / 3.0) / TABLE_SIZE as f32;
    let curve = Curve::from_points(&[
        Point::new(0.0, 0.2),
        Point::new(edge, 0.4),
        Point::new(edge, 0.9),
        Point::new(cliff, 0.7),
        Point::new(cliff, 0.1),
        Point::new(1.0, 0.6),
    ])
    .expect("sound");
    let table = Table::of(&curve);
    for n in 0..=20_000 {
        let x = f64::from(n) / 20_000.0;
        let exact = curve.value_at(x);
        let read = table.read(x);
        assert!(
            (exact - read).abs() < 1e-5,
            "at {x}: the curve is {exact}, the table reads {read}"
        );
    }
    // Just either side of each jump.
    let just = 1e-7;
    assert!((table.read(f64::from(edge) - just) - 0.4).abs() < 1e-3);
    assert!((table.read(f64::from(edge)) - 0.9).abs() < 1e-6);
    assert!((table.read(f64::from(cliff) - just) - 0.7).abs() < 1e-3);
    assert!((table.read(f64::from(cliff) + just) - 0.1).abs() < 1e-3);
}

#[test]
fn a_bad_curve_is_refused_whole() {
    assert!(Curve::from_points(&[]).is_none());
    assert!(Curve::from_points(&[Point::new(0.5, 1.2)]).is_none());
    assert!(Curve::from_points(&[Point::new(0.5, f32::NAN)]).is_none());
    assert!(Curve::from_points(&[Point::new(0.6, 0.0), Point::new(0.5, 0.0)]).is_none());
    assert!(Curve::from_points(&[
        Point::new(0.5, 0.0),
        Point::new(0.5, 1.0),
        Point::new(0.5, 0.5)
    ])
    .is_none());
    let too_many = vec![Point::new(0.0, 0.0); super::curve::MAX_POINTS + 1];
    assert!(Curve::from_points(&too_many).is_none());
}

#[test]
fn the_edits_do_what_their_names_say() {
    let ramp = shapes::ramp_up();
    // Upside down, twice, is itself.
    assert_eq!(ramp.flipped_level().flipped_level(), ramp);
    assert!((ramp.flipped_level().value_at(0.25) - 0.75).abs() < 1e-6);
    // Backwards: a rising ramp falls.
    assert!((ramp.flipped_time().value_at(0.25) - 0.75).abs() < 1e-6);
    // A bow backwards is the other bow: a fast-then-slow rise played backwards.
    let bow = Curve::from_points(&[
        Point::new(0.0, 0.0),
        Point::shaped(1.0, 1.0, Segment::Curve, -0.7),
    ])
    .expect("sound");
    for n in 1..10 {
        let x = f64::from(n) / 10.0;
        assert!(
            (bow.flipped_time().value_at(x) - bow.value_at(1.0 - x)).abs() < 1e-5,
            "at {x}"
        );
    }
    // Double time: the curve twice over.
    let twice = ramp.repeated(2).expect("room");
    assert!((twice.value_at(0.25) - 0.5).abs() < 1e-6);
    assert!((twice.value_at(0.75) - 0.5).abs() < 1e-6);
    // Nudged a quarter: what was at 0 is at a quarter.
    let nudged = ramp.shifted(0.25).expect("room");
    assert!((nudged.value_at(0.5) - ramp.value_at(0.25)).abs() < 1e-5);
    // To the grid.
    let loose = Curve::from_points(&[
        Point::new(0.0, 0.0),
        Point::new(0.26, 1.0),
        Point::new(1.0, 0.0),
    ])
    .expect("sound");
    let snapped = loose.quantised(4).expect("sound");
    assert!((snapped.points()[1].x - 0.25).abs() < 1e-6);
    // Scaled about the middle.
    assert!((ramp.scaled(0.5, 0.5).value_at(1.0) - 0.75).abs() < 1e-6);
    // Normalised: from the bottom to the top.
    let middle = ramp.scaled(0.5, 0.5).normalised();
    assert!((middle.value_at(0.0)).abs() < 1e-6 && (middle.value_at(1.0) - 1.0).abs() < 1e-6);
    assert_eq!(Curve::flat(0.3).normalised(), Curve::flat(0.3));
    // Smoothed: every segment an S.
    assert!(ramp
        .smoothed()
        .points()
        .iter()
        .all(|p| p.segment == Segment::SCurve));
    // Randomised from a seed: the same seed, the same curve; another seed, another.
    let sine = shapes::sine();
    assert_eq!(
        sine.randomised(7, 0.3, false),
        sine.randomised(7, 0.3, false)
    );
    assert_ne!(
        sine.randomised(7, 0.3, false),
        sine.randomised(8, 0.3, false)
    );
    // Heights only: the bows stay.
    let heights = sine.randomised(7, 0.3, true);
    assert!(heights
        .points()
        .iter()
        .zip(sine.points())
        .all(|(a, b)| a.tension == b.tension));
    // Decimated: the points a straight line already passes through go.
    let crowded = Curve::from_points(&[
        Point::new(0.0, 0.0),
        Point::new(0.25, 0.25),
        Point::new(0.5, 0.5),
        Point::new(1.0, 1.0),
    ])
    .expect("sound");
    assert_eq!(crowded.decimated(1e-4).points().len(), 2);
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ TASK-649's Verify: a curve's gain at every grid point within 0.1 dB
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn a_curves_gain_at_every_grid_point_is_within_a_tenth_of_a_decibel() {
    // ⛔ A one-bar volume curve with a different height at each of its sixteen grid points, drawn
    // as straight segments, the smoothing off. A constant through it reads the gain directly.
    let heights: [f32; 17] = [
        0.9, 0.1, 0.55, 1.0, 0.3, 0.75, 0.05, 0.6, 0.95, 0.2, 0.45, 0.8, 0.15, 0.7, 0.35, 1.0, 0.9,
    ];
    let points: Vec<Point> = heights
        .iter()
        .enumerate()
        .map(|(k, y)| Point::new(k as f32 / 16.0, *y))
        .collect();
    let curve = Curve::from_points(&points).expect("sound");
    for block in [1, 441, 512] {
        let mut device = shaper(&[
            ("volume_on", 1.0),
            ("volume_sync", controls::SYNC_BAR),
            ("volume_smoothing", 0.0),
        ]);
        load(device.as_mut(), &drawn(kind::VOLUME, curve));
        let input = dc(0.5, BAR + 1);
        let (out, _) = render(device.as_mut(), &input, &input, block, &[], None);
        for (k, y) in heights.iter().enumerate().take(16) {
            let frame = k * BAR / 16;
            let measured = db(out[frame] / 0.5);
            let wanted = db(f64::from(*y));
            assert!(
                (measured - wanted).abs() < 0.1,
                "blocks of {block}, grid point {k}: {measured:.3} dB, the curve says {wanted:.3}"
            );
        }
        // ⚠ And back on the downbeat of the next bar.
        assert!((db(out[BAR] / 0.5) - db(0.9)).abs() < 0.1);
    }
}

#[test]
fn a_duck_shape_pumps_on_the_beat_and_lets_go_over_its_length() {
    // Soft Pump over 60 % of a quarter note.
    let mut device = shaper(&[
        ("volume_on", 1.0),
        ("volume_sync", controls::SYNC_QUARTER),
        ("volume_smoothing", 0.0),
        ("volume_duck", 1.0),
        ("volume_duck_length", 60.0),
    ]);
    let quarter = BAR / 4;
    let input = dc(1.0, quarter * 2);
    let (out, _) = render(device.as_mut(), &input, &input, 480, &[], None);
    assert!(out[0].abs() < 1e-6, "the beat is not silent: {}", out[0]);
    // Past its length it is all the way back.
    let back = quarter * 7 / 10;
    assert!((out[back] - 1.0).abs() < 1e-6, "{}", out[back]);
    // Rising in between.
    assert!(out[quarter / 10] > out[0] && out[quarter / 4] > out[quarter / 10]);
    // And again on the next beat.
    assert!(out[quarter].abs() < 1e-6);
}

#[test]
fn the_depth_and_the_mix_scale_the_curve_and_the_master_mix_scales_every_mix() {
    let render_at = |controls: &[(&str, f64)]| {
        let mut all = vec![
            ("volume_on", 1.0),
            ("volume_sync", controls::SYNC_BAR),
            ("volume_smoothing", 0.0),
        ];
        all.extend_from_slice(controls);
        let mut device = shaper(&all);
        load(device.as_mut(), &drawn(kind::VOLUME, Curve::flat(0.25)));
        let input = dc(1.0, 4_800);
        render(device.as_mut(), &input, &input, 480, &[], None).0[4_000]
    };
    assert!((render_at(&[]) - 0.25).abs() < 1e-9);
    // Half the depth: half way to unity.
    assert!((render_at(&[("volume_depth", 50.0)]) - 0.625).abs() < 1e-9);
    // Half the mix: half the effect.
    assert!((render_at(&[("volume_mix", 50.0)]) - 0.625).abs() < 1e-6);
    // The master mix at zero: nothing.
    assert!((render_at(&[("master_mix", 0.0)]) - 1.0).abs() < 1e-6);
    // The trim lifts what is left.
    assert!((render_at(&[("volume_trim", 6.0)]) - 0.25 * 10f64.powf(0.3)).abs() < 1e-6);
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ TASK-649's Verify: the time shaper's tape stop lands on the bar
// ─────────────────────────────────────────────────────────────────────────────

/// A ramp: each sample is its own frame number, so what comes out says where it was read from.
fn ramp(frames: usize) -> Vec<f64> {
    (0..frames).map(|n| n as f64).collect()
}

#[test]
fn the_time_shapers_tape_stop_lands_on_the_bar() {
    // ⛔ A one-bar tape stop, the range the cycle, the jump instant: the read falls behind as
    // x²/2, so its speed falls evenly from one to nothing — and nothing is reached on the bar
    // line, where the next bar starts back in time, on the downbeat.
    for block in [1, 441, 512] {
        let mut device = shaper(&[
            ("time_on", 1.0),
            ("time_sync", controls::SYNC_BAR),
            ("time_fade", 0.0),
        ]);
        load(device.as_mut(), &drawn(kind::TIME, shapes::tape_stop()));
        let input = ramp(BAR * 2 + 10);
        let (out, _) = render(device.as_mut(), &input, &input, block, &[], None);
        let speed = |n: usize| out[n] - out[n - 1];
        // At the start it plays at speed.
        assert!(
            (speed(10) - 1.0).abs() < 0.01,
            "blocks of {block}: {}",
            speed(10)
        );
        // Half way, at half speed.
        assert!((speed(BAR / 2) - 0.5).abs() < 0.01, "{}", speed(BAR / 2));
        // ⛔ It stops ON the bar: the last frames before the line barely move …
        assert!(
            speed(BAR - 1) < 0.01,
            "still moving at the bar line: {}",
            speed(BAR - 1)
        );
        // … having fallen half a bar behind …
        let behind = (BAR - 1) as f64 - out[BAR - 1];
        assert!((behind - BAR as f64 / 2.0).abs() < 2.0, "{behind}");
        // … and the downbeat is back in time, to the frame.
        assert!(
            (out[BAR] - BAR as f64).abs() < 1e-6,
            "{} at the downbeat",
            out[BAR]
        );
        assert!((out[BAR + 5] - (BAR + 5) as f64).abs() < 0.01);
    }
}

#[test]
fn half_time_plays_at_half_speed_and_catches_up_every_cycle() {
    for (choice, speed) in [(1.0, 0.5), (2.0, 2.0 / 3.0), (3.0, 0.25)] {
        let mut device = shaper(&[
            ("time_on", 1.0),
            ("time_sync", controls::SYNC_QUARTER),
            ("time_fade", 0.0),
            ("half_time", choice),
        ]);
        let quarter = BAR / 4;
        let input = ramp(quarter * 2 + 10);
        let (out, _) = render(device.as_mut(), &input, &input, 512, &[], None);
        for n in [100, quarter / 2, quarter - 100] {
            let moved = out[n] - out[n - 1];
            assert!((moved - speed).abs() < 1e-6, "×{speed}: {moved} at {n}");
        }
        assert!(
            (out[quarter] - quarter as f64).abs() < 1e-6,
            "caught up at the cycle"
        );
    }
}

#[test]
fn a_stutter_replays_its_first_slice() {
    let mut device = shaper(&[
        ("time_on", 1.0),
        ("time_sync", controls::SYNC_BAR),
        ("time_fade", 0.0),
    ]);
    load(device.as_mut(), &drawn(kind::TIME, shapes::stutter(4)));
    let input = ramp(BAR);
    let (out, _) = render(device.as_mut(), &input, &input, 512, &[], None);
    let slice = BAR / 4;
    for k in 0..4 {
        for into in [0, 1_000, slice - 1] {
            let n = k * slice + into;
            assert!(
                (out[n] - into as f64).abs() < 1e-6,
                "slice {k}, {into} in: read {} rather than {into}",
                out[n]
            );
        }
    }
}

#[test]
fn the_click_guard_fades_out_into_every_jump_and_back_after_it() {
    // A stutter on a tone: with the guard the output falls to nothing at each jump and climbs
    // back; without it a jump is a step the tone never makes. ⚠ 347 Hz, so a jump lands mid-wave
    // rather than on two zero crossings.
    let tone = sine(347.0, 0.5, BAR, RATE);
    let step_of = |fade_ms: f64| {
        let mut device = shaper(&[
            ("time_on", 1.0),
            ("time_sync", controls::SYNC_BAR),
            ("time_fade", fade_ms),
        ]);
        load(device.as_mut(), &drawn(kind::TIME, shapes::stutter(8)));
        let (out, _) = render(device.as_mut(), &tone, &tone, 441, &[], None);
        let slice = BAR / 8;
        let jump = slice * 3;
        (
            out.windows(2)
                .skip(slice / 2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0_f64, f64::max),
            out[jump].abs(),
        )
    };
    let tone_step = tone
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0_f64, f64::max);
    let (guarded, at_jump) = step_of(2.0);
    let (bare, _) = step_of(0.0);
    assert!(at_jump < 1e-9, "the guard left {at_jump} on the jump");
    assert!(
        guarded <= tone_step * 1.05,
        "{guarded} against the tone's {tone_step}"
    );
    assert!(
        bare > tone_step * 2.0,
        "without the guard a jump should click: {bare}"
    );
}

#[test]
fn the_accent_stresses_or_drops_the_bars_first_beat() {
    // A volume curve at silence: stressed, only the first beat of each bar is silenced; dropped,
    // every beat but the first.
    let quarter = BAR / 4;
    let gains = |accent: f64| {
        let mut device = shaper(&[
            ("volume_on", 1.0),
            ("volume_smoothing", 0.0),
            ("accent", accent),
        ]);
        load(device.as_mut(), &drawn(kind::VOLUME, Curve::flat(0.0)));
        let input = dc(1.0, BAR);
        let (out, _) = render(device.as_mut(), &input, &input, 480, &[], None);
        [
            out[quarter / 2],
            out[quarter + quarter / 2],
            out[3 * quarter + 10],
        ]
    };
    assert_eq!(gains(0.0), [0.0, 0.0, 0.0]);
    let stressed = gains(100.0);
    assert!(
        stressed[0].abs() < 1e-12
            && (stressed[1] - 1.0).abs() < 1e-12
            && (stressed[2] - 1.0).abs() < 1e-12,
        "{stressed:?}"
    );
    let dropped = gains(-100.0);
    assert!(
        (dropped[0] - 1.0).abs() < 1e-12 && dropped[1].abs() < 1e-12,
        "{dropped:?}"
    );
    let half = gains(50.0);
    assert!(
        half[0].abs() < 1e-12 && (half[1] - 0.5).abs() < 1e-12,
        "{half:?}"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Triggers
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn a_midi_note_restarts_its_shaper_and_a_one_shot_holds_its_end() {
    // A falling ramp over a quarter, restarted by notes, once: it waits at its end until the
    // first note, falls from the note, and holds where its end is.
    let mut device = shaper(&[
        ("volume_on", 1.0),
        ("volume_sync", controls::SYNC_QUARTER),
        ("volume_trigger", 1.0),
        ("volume_loop", 1.0),
        ("volume_end", 50.0),
        ("volume_smoothing", 0.0),
    ]);
    load(device.as_mut(), &drawn(kind::VOLUME, shapes::ramp_down()));
    let quarter = BAR / 4;
    let strike = 10_000;
    let input = dc(1.0, strike + quarter);
    let notes = [(strike, NoteMessage::on(60, 0.8))];
    let (out, _) = render(device.as_mut(), &input, &input, 256, &notes, None);
    // Before the note: held at its end (a ramp down's half way).
    assert!((out[strike - 1] - 0.5).abs() < 1e-6, "{}", out[strike - 1]);
    // On the note: its start.
    assert!((out[strike] - 1.0).abs() < 1e-6, "{}", out[strike]);
    // A tenth of a quarter later: a tenth down.
    assert!((out[strike + quarter / 10] - 0.9).abs() < 1e-3);
    // Past its end: held there.
    assert!((out[strike + quarter * 3 / 4] - 0.5).abs() < 1e-6);
}

#[test]
fn the_note_gate_plays_the_curve_while_a_note_is_held_and_holds_its_end_after() {
    // A falling ramp over a quarter, restarted by notes, gated: its end (silence) before the
    // note, its cycle while the note is held, its end again once the note is let go.
    let mut device = shaper(&[
        ("volume_on", 1.0),
        ("volume_sync", controls::SYNC_QUARTER),
        ("volume_trigger", 1.0),
        ("volume_loop", 2.0),
        ("volume_smoothing", 0.0),
    ]);
    load(device.as_mut(), &drawn(kind::VOLUME, shapes::ramp_down()));
    let quarter = BAR / 4;
    let (strike, release) = (5_000, 5_000 + quarter + quarter / 2);
    let input = dc(1.0, release + 5_000);
    let notes = [
        (strike, NoteMessage::on(60, 0.8)),
        (release, NoteMessage::off(60)),
    ];
    let (out, _) = render(device.as_mut(), &input, &input, 256, &notes, None);
    assert!(
        out[strike - 1].abs() < 1e-9,
        "before the note: {}",
        out[strike - 1]
    );
    assert!((out[strike] - 1.0).abs() < 1e-9);
    // Held past one cycle, it loops: back at its start, never holding its end. ⚠ A frame past
    // the wrap — on the wrap's own frame the transport's beat may round either side of it.
    assert!(
        out[strike + quarter + 1] > 0.999,
        "one cycle on: {}",
        out[strike + quarter + 1]
    );
    assert!((out[strike + quarter + quarter / 4] - 0.75).abs() < 1e-3);
    // Let go: the end, held.
    assert!(out[release + 10].abs() < 1e-9 && out[release + 4_000].abs() < 1e-9);
}

#[test]
fn an_audio_hit_restarts_its_shaper_and_the_side_chain_can_be_the_one_heard() {
    // A quiet tone with hits; a ramp down restarted by them.
    let quarter = BAR / 4;
    let hits = [5_000, 21_000];
    let mut input = sine(110.0, 0.01, quarter * 2, RATE);
    for hit in hits {
        for n in 0..200 {
            input[hit + n] += 0.8 * (-(n as f64) / 40.0).exp();
        }
    }
    let controls_for = |source: f64| {
        vec![
            ("volume_on", 1.0),
            ("volume_sync", controls::SYNC_QUARTER),
            ("volume_trigger", 2.0),
            ("volume_smoothing", 0.0),
            ("detector_source", source),
        ]
    };
    // From the input.
    let mut device = shaper(&controls_for(0.0));
    load(device.as_mut(), &drawn(kind::VOLUME, shapes::ramp_down()));
    let flat = dc(1.0, input.len());
    let (out, _) = render(
        device.as_mut(),
        &flat,
        &flat,
        300,
        &[],
        Some((&input, &input)),
    );
    // ⚠ Listening to the input (a flat line): no hits, so the curve runs from the start.
    assert!(out[hits[0] + 10] < 0.9, "nothing should restart it");
    let mut device = shaper(&controls_for(0.0));
    load(device.as_mut(), &drawn(kind::VOLUME, shapes::ramp_down()));
    let (heard, _) = render(device.as_mut(), &input, &input, 300, &[], None);
    for hit in hits {
        let gain = heard[hit + 3] / input[hit + 3];
        assert!(
            gain > 0.99,
            "the hit at {hit} did not restart the curve: {gain}"
        );
    }
    // From the side-chain, onto a flat input.
    let mut device = shaper(&controls_for(1.0));
    load(device.as_mut(), &drawn(kind::VOLUME, shapes::ramp_down()));
    let (keyed, _) = render(
        device.as_mut(),
        &flat,
        &flat,
        300,
        &[],
        Some((&input, &input)),
    );
    for hit in hits {
        assert!(
            keyed[hit + 3] > 0.99,
            "the side-chain's hit at {hit}: {}",
            keyed[hit + 3]
        );
        assert!(keyed[hit - 3] < 0.95, "before it: {}", keyed[hit - 3]);
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Bands, followers
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn three_bands_at_a_level_curve_sum_back_to_the_input() {
    // At 6 dB/oct to the sample; at 24, flat in level across the band.
    let input = sine(70.0, 0.3, 9_600, RATE)
        .iter()
        .zip(sine(4_100.0, 0.2, 9_600, RATE))
        .map(|(a, b)| a + b)
        .collect::<Vec<_>>();
    let mut device = shaper(&[
        ("volume_on", 1.0),
        ("volume_bands", 1.0),
        ("volume_band_slope", 0.0),
    ]);
    load(device.as_mut(), &drawn(kind::VOLUME, Curve::flat(1.0)));
    let (out, _) = render(device.as_mut(), &input, &input, 512, &[], None);
    let worst = out
        .iter()
        .zip(&input)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f64, f64::max);
    assert!(worst < 1e-12, "{worst}");
    for freq in [60.0, 400.0, 1_500.0, 9_000.0] {
        let tone = sine(freq, 0.5, 24_000, RATE);
        let mut device = shaper(&[("volume_on", 1.0), ("volume_bands", 1.0)]);
        load(device.as_mut(), &drawn(kind::VOLUME, Curve::flat(1.0)));
        let (out, _) = render(device.as_mut(), &tone, &tone, 512, &[], None);
        let level =
            magnitude_at(&out[12_000..], freq, RATE) / magnitude_at(&tone[12_000..], freq, RATE);
        assert!(
            db(level).abs() < 0.1,
            "{freq} Hz came out {:.3} dB",
            db(level)
        );
    }
}

#[test]
fn each_band_plays_its_own_curve() {
    let mut state = ShaperState::default();
    state.curves[kind::VOLUME][0] = [
        Some(Curve::flat(0.0)),
        Some(Curve::flat(1.0)),
        Some(Curve::flat(1.0)),
    ];
    let low = sine(60.0, 0.5, 24_000, RATE);
    let high = sine(6_000.0, 0.5, 24_000, RATE);
    let level_of = |tone: &[f64], freq: f64| {
        let mut device = shaper(&[("volume_on", 1.0), ("volume_bands", 1.0)]);
        load(device.as_mut(), &state);
        let (out, _) = render(device.as_mut(), tone, tone, 512, &[], None);
        db(magnitude_at(&out[12_000..], freq, RATE) / magnitude_at(&tone[12_000..], freq, RATE))
    };
    assert!(
        level_of(&low, 60.0) < -30.0,
        "the low band's silence let 60 Hz through"
    );
    assert!(
        level_of(&high, 6_000.0).abs() < 0.2,
        "the high band was touched"
    );
    // ⚠ An undrawn band plays the band below it.
    let mut only_low = ShaperState::default();
    only_low.curves[kind::VOLUME][0][0] = Some(Curve::flat(0.0));
    assert_eq!(only_low.curve(kind::VOLUME, 0, 2), Curve::flat(0.0));
}

#[test]
fn the_follower_moves_the_curve_with_the_input() {
    // A volume at nothing, the follower adding the input's level: loud passes, quiet does not.
    let mut device = shaper(&[
        ("volume_on", 1.0),
        ("volume_smoothing", 0.0),
        ("volume_follow", 100.0),
        ("volume_follow_attack", 0.1),
        ("volume_follow_release", 5.0),
    ]);
    load(device.as_mut(), &drawn(kind::VOLUME, Curve::flat(0.0)));
    let mut input = dc(1.0, 9_600);
    for sample in &mut input[4_800..] {
        *sample = 0.001;
    }
    let (out, _) = render(device.as_mut(), &input, &input, 512, &[], None);
    assert!(out[4_000] > 0.95, "loud: {}", out[4_000]);
    assert!(out[9_500] / 0.001 < 0.05, "quiet: {}", out[9_500] / 0.001);
}

// ─────────────────────────────────────────────────────────────────────────────
// The other kinds
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn pan_moves_the_place_and_width_keeps_the_mid() {
    let tone = sine(440.0, 0.5, 9_600, RATE);
    // Hard right on a level curve at the top.
    let mut device = shaper(&[("pan_on", 1.0)]);
    load(device.as_mut(), &drawn(kind::PAN, Curve::flat(1.0)));
    let (l, r) = render(device.as_mut(), &tone, &tone, 512, &[], None);
    assert!(
        magnitude_at(&l[4_800..], 440.0, RATE) < 1e-6,
        "the left is not silent"
    );
    assert!(magnitude_at(&r[4_800..], 440.0, RATE) > 0.6);
    // The width at its top and bottom: the mid (the mono sum) never moves.
    let other = sine(660.0, 0.4, 9_600, RATE);
    for y in [0.0, 1.0] {
        let mut device = shaper(&[("width_on", 1.0)]);
        load(device.as_mut(), &drawn(kind::WIDTH, Curve::flat(y)));
        let (l, r) = render(device.as_mut(), &tone, &other, 512, &[], None);
        let worst = l
            .iter()
            .zip(&r)
            .zip(tone.iter().zip(&other))
            .map(|((a, b), (c, d))| ((a + b) - (c + d)).abs())
            .fold(0.0_f64, f64::max);
        assert!(worst < 1e-12, "width {y}: the mono sum moved {worst}");
    }
}

#[test]
fn a_smoothed_shaper_starts_where_its_curve_is_and_glides_only_after() {
    // Hard left on a level curve, smoothed over 100 ms: never a glide in from the right on its
    // first frame. Then turned off, redrawn hard right and turned on: never a glide in from
    // the left it last played.
    let input = dc(1.0, 4_800);
    let loudest = |lane: &[f64]| lane.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    let mut device = shaper(&[("pan_on", 1.0), ("pan_smoothing", 100.0)]);
    load(device.as_mut(), &drawn(kind::PAN, Curve::flat(0.0)));
    let (l, r) = render(device.as_mut(), &input, &input, 256, &[], None);
    assert!(loudest(&r) < 1e-9, "the right moved {}", loudest(&r));
    assert!(l[0] > 0.99, "the left starts at {}", l[0]);
    let on = index("pan_on");
    device.set_param(on, 0.0);
    let _ = render(device.as_mut(), &input, &input, 256, &[], None);
    load(device.as_mut(), &drawn(kind::PAN, Curve::flat(1.0)));
    device.set_param(on, 1.0);
    let (l, r) = render(device.as_mut(), &input, &input, 256, &[], None);
    assert!(loudest(&l) < 1e-9, "on again, the left moved {}", loudest(&l));
    assert!(r[0] > 0.99, "on again, the right starts at {}", r[0]);
}

#[test]
fn the_filter_follows_its_drawn_cutoff() {
    // A low-pass whose curve sits at its bottom (the low, 200 Hz) lets 100 Hz through and takes
    // 5 kHz away; at its top (12 kHz) both pass.
    let level = |y: f32, freq: f64| {
        let mut device = shaper(&[
            ("filter_on", 1.0),
            ("filter_low", 200.0),
            ("filter_resonance", 0.0),
        ]);
        load(device.as_mut(), &drawn(kind::FILTER, Curve::flat(y)));
        let tone = sine(freq, 0.5, 24_000, RATE);
        let (out, _) = render(device.as_mut(), &tone, &tone, 512, &[], None);
        db(magnitude_at(&out[12_000..], freq, RATE) / magnitude_at(&tone[12_000..], freq, RATE))
    };
    assert!(level(0.0, 100.0) > -3.5);
    assert!(level(0.0, 5_000.0) < -30.0);
    assert!(level(1.0, 5_000.0) > -1.0);
    // Clean, warm and hard are three characters, each bounded, at full resonance and drive.
    let character = |which: f64| {
        let mut device = shaper(&[
            ("filter_on", 1.0),
            ("filter_character", which),
            ("filter_resonance", 100.0),
            ("filter_drive", 18.0),
        ]);
        load(device.as_mut(), &drawn(kind::FILTER, Curve::flat(0.5)));
        let tone = sine(330.0, 0.8, 9_600, RATE);
        render(device.as_mut(), &tone, &tone, 512, &[], None).0
    };
    let (clean, warm, hard) = (character(0.0), character(1.0), character(2.0));
    for out in [&clean, &warm, &hard] {
        assert!(out.iter().all(|s| s.is_finite() && s.abs() < 20.0));
    }
    assert_ne!(clean, warm);
    assert_ne!(warm, hard);
}

#[test]
fn the_noise_rides_on_the_input_and_rerenders_from_its_seed() {
    let input = sine(220.0, 0.3, 9_600, RATE);
    let silence = dc(0.0, 9_600);
    let render_with = |seed: f64, signal: &[f64]| {
        let mut device = shaper(&[("noise_on", 1.0), ("noise_type", 0.0), ("seed", seed)]);
        load(device.as_mut(), &drawn(kind::NOISE, Curve::flat(1.0)));
        render(device.as_mut(), signal, signal, 512, &[], None).0
    };
    assert!(
        render_with(0.0, &silence).iter().all(|s| *s == 0.0),
        "noise out of silence"
    );
    let a = render_with(3.0, &input);
    let b = render_with(3.0, &input);
    let c = render_with(4.0, &input);
    assert_eq!(a, b, "one seed rendered two noises");
    assert_ne!(a, c, "two seeds rendered one noise");
    let added: f64 = a.iter().zip(&input).map(|(x, y)| (x - y).abs()).sum();
    assert!(added > 1.0, "no noise was added");
    // Every noise sounds, and none is louder than full scale for long (the last is a file).
    let made = u32::try_from(controls::NOISES.len() - 1).expect("a count");
    for noise in 0..made {
        let mut device = shaper(&[
            ("noise_on", 1.0),
            ("noise_type", f64::from(noise)),
            ("noise_only", 1.0),
            ("noise_trim", 0.0),
        ]);
        load(device.as_mut(), &drawn(kind::NOISE, Curve::flat(1.0)));
        let (out, _) = render(device.as_mut(), &input, &input, 512, &[], None);
        let rms = (out.iter().map(|s| s * s).sum::<f64>() / out.len() as f64).sqrt();
        assert!(rms > 0.003 && rms < 1.0, "noise {noise}: rms {rms}");
    }
}

#[test]
fn the_crusher_steps_to_its_bits_and_holds_at_its_rate() {
    let input = sine(97.0, 0.8, 9_600, RATE);
    let mut device = shaper(&[
        ("crush_on", 1.0),
        ("crush_bits", 3.0),
        ("crush_sample_rate", 1_000.0),
    ]);
    let mut state = drawn(kind::CRUSH, Curve::flat(0.0));
    state.curves[kind::CRUSH][1][0] = Some(Curve::flat(0.0));
    load(device.as_mut(), &state);
    let (out, _) = render(device.as_mut(), &input, &input, 512, &[], None);
    // Three bits: steps of a quarter.
    for sample in &out {
        assert!(
            ((sample * 4.0) - (sample * 4.0).round()).abs() < 1e-9,
            "{sample}"
        );
    }
    // A thousand hertz: a value held about 48 frames (⚠ to the mix's rounding, a part in 10¹⁶).
    let changes = out
        .windows(2)
        .filter(|w| (w[0] - w[1]).abs() > 1e-9)
        .count();
    assert!(changes < 9_600 / 40, "{changes} changes");
}

#[test]
fn every_drive_law_differentiates_back_to_its_curve_and_the_drive_is_silent_on_silence() {
    use crate::shaper::Curve as Law;
    for index in 0..controls::DRIVE_CURVES.len() {
        let law: Law = super::drive::law_of(index);
        let mut x = -3.3;
        while x < 3.3 {
            let h = 1e-5;
            let slope = (law.antiderivative(x + h) - law.antiderivative(x - h)) / (2.0 * h);
            let near_corner = [-3.0_f64, -1.0, 0.0, 1.0, 3.0]
                .iter()
                .any(|corner| (x - corner).abs() < 1e-3);
            if !near_corner {
                assert!(
                    (slope - law.evaluate(x)).abs() < 1e-4,
                    "{law:?} at {x}: F' {slope} against f {}",
                    law.evaluate(x)
                );
            }
            x += 0.0137;
        }
    }
    for curve in 0..controls::DRIVE_CURVES.len() {
        let mut device = shaper(&[
            ("drive_on", 1.0),
            ("drive_curve", curve as f64),
            ("drive_bias", 40.0),
            ("drive_tone", 50.0),
        ]);
        let silence = dc(0.0, 4_096);
        let (out, _) = render(device.as_mut(), &silence, &silence, 512, &[], None);
        assert!(
            out.iter().all(|s| *s == 0.0),
            "curve {curve} made a sound from silence"
        );
    }
}

#[test]
fn the_pitch_shaper_moves_a_tone_by_its_drawn_interval_and_declares_its_latency() {
    // The curve at its top, a range of twelve: an octave up.
    let mut device = shaper(&[("pitch_on", 1.0), ("pitch_range", 12.0)]);
    load(device.as_mut(), &drawn(kind::PITCH, Curve::flat(1.0)));
    let tone = sine(220.0, 0.5, 48_000, RATE);
    let (out, _) = render(device.as_mut(), &tone, &tone, 512, &[], None);
    // ⚠ **A granular shifter's honest limit, measured**: its two taps' crossfades move a pure
    // tone's phase at every grain, so on a sustained sine its line sits up to about a semitone
    // off (220 Hz up an octave measured 420 Hz, 42 upward crossings in a tenth of a second). The
    // curve's interval is what moves; the accurate, formant-keeping algorithms wait on the pitch
    // engine's real-time path (TASK-650), never a second engine here.
    let crossings = |signal: &[f64]| {
        signal
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count()
    };
    let up = crossings(&out[24_000..28_800]);
    assert!(
        (40..=48).contains(&up),
        "an octave up crossed {up} times in 0.1 s (44 is 440 Hz)"
    );
    let mut down = shaper(&[("pitch_on", 1.0), ("pitch_range", 12.0)]);
    load(down.as_mut(), &drawn(kind::PITCH, Curve::flat(0.0)));
    let (low, _) = render(down.as_mut(), &tone, &tone, 512, &[], None);
    let crossed = crossings(&low[24_000..33_600]);
    assert!(
        (18..=26).contains(&crossed),
        "an octave down crossed {crossed} times in 0.2 s (22 is 110 Hz)"
    );
    // At the middle (no shift) its latency is the one it declares.
    let mut level = shaper(&[("pitch_on", 1.0)]);
    load(level.as_mut(), &drawn(kind::PITCH, Curve::flat(0.5)));
    let declared = level.latency_samples() as usize;
    assert!(declared > 0);
    assert_eq!(
        testing::measure_latency(level.as_mut(), 8_192),
        Some(declared)
    );
    // Off, none.
    assert_eq!(shaper(&[]).latency_samples(), 0);
}

#[test]
fn the_comb_and_the_reverb_are_the_crates_own_devices_driven_by_curves() {
    let tone = sine(330.0, 0.4, 24_000, RATE);
    // The comb changes what it is fed.
    let mut comb = shaper(&[("comb_on", 1.0)]);
    let (out, _) = render(comb.as_mut(), &tone, &tone, 512, &[], None);
    let moved: f64 = out.iter().zip(&tone).map(|(a, b)| (a - b).abs()).sum();
    assert!(moved > 10.0, "the comb did nothing: {moved}");
    // The reverb rings on after its send has stopped feeding it.
    let mut burst = sine(500.0, 0.5, 24_000, RATE);
    for sample in &mut burst[4_800..] {
        *sample = 0.0;
    }
    let mut reverb = shaper(&[("reverb_on", 1.0)]);
    load(reverb.as_mut(), &drawn(kind::REVERB, Curve::flat(1.0)));
    let (wet, _) = render(reverb.as_mut(), &burst, &burst, 512, &[], None);
    let tail: f64 = wet[9_600..14_400].iter().map(|s| s.abs()).sum();
    assert!(tail > 1.0, "no tail: {tail}");
    // Its send at nothing: nothing reaches it.
    let mut dry = shaper(&[("reverb_on", 1.0)]);
    load(dry.as_mut(), &drawn(kind::REVERB, Curve::flat(0.0)));
    let (out, _) = render(dry.as_mut(), &burst, &burst, 512, &[], None);
    assert_eq!(out, burst);
}

// ─────────────────────────────────────────────────────────────────────────────
// The state, the bank
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn the_state_round_trips_and_a_bad_block_is_refused_whole() {
    let mut state = ShaperState {
        order: [10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
        ..ShaperState::default()
    };
    state.curves[kind::FILTER][1][2] = Some(shapes::triangle());
    state.curves[kind::TIME][0][0] = Some(shapes::tape_stop());
    state.bank[3] = Some(BankSlot {
        kind: kind::PAN,
        lane: 0,
        band: None,
        curve: shapes::square(),
    });
    let bytes = state::encode(&state);
    assert_eq!(*state::decode(&bytes).expect("it reads back"), state);
    // Nothing drawn is the empty block.
    assert!(state::encode(&ShaperState::default()).is_empty());
    assert_eq!(*state::decode(&[]).expect("empty"), ShaperState::default());
    // Refused: not JSON, another version, a kind nobody knows, a bad curve, a kind twice.
    for bad in [
        &b"not json"[..],
        br#"{"version":2}"#,
        br#"{"version":1,"order":["volume","tremble"]}"#,
        br#"{"version":1,"order":["volume","volume"]}"#,
        br#"{"version":1,"curves":{"pan":{"a":[{"points":[{"x":0.5,"y":3.0}]}]}}}"#,
        br#"{"version":1,"bank":[{"kind":"pan","lane":2,"points":[{"x":0,"y":0}]}]}"#,
    ] {
        assert!(
            state::decode(bad).is_none(),
            "{}",
            String::from_utf8_lossy(bad)
        );
    }
    // ⚠ An order that leaves kinds out gets them back, in the default order.
    let short = state::decode(br#"{"version":1,"order":["reverb"]}"#).expect("reads");
    assert_eq!(short.order[0], kind::REVERB);
    let mut sorted = short.order;
    sorted.sort_unstable();
    assert_eq!(sorted, core::array::from_fn::<usize, KINDS, _>(|k| k));
    // A device keeps what it had when handed a bad block, and says a drawn curve leaves the line.
    let mut device = shaper(&[]);
    load(device.as_mut(), &state);
    assert_eq!(device.recipe_leaves_out(), Some("drawnCurves"));
    assert!(!device.load_state(b"not json"));
    assert_eq!(device.recipe_leaves_out(), Some("drawnCurves"));
    assert!(device.load_state(&[]));
    assert_eq!(device.recipe_leaves_out(), None);
}

#[test]
fn a_bank_note_loads_its_slot_and_c_puts_the_drawn_curve_back() {
    // The volume drawn at full; slot 1 (D) a silence for it; latched.
    let mut state = drawn(kind::VOLUME, Curve::flat(1.0));
    state.bank[1] = Some(BankSlot {
        kind: kind::VOLUME,
        lane: 0,
        band: None,
        curve: Curve::flat(0.0),
    });
    let run = |mode: f64, notes: &[(usize, NoteMessage)]| {
        let mut device = shaper(&[
            ("volume_on", 1.0),
            ("volume_smoothing", 0.0),
            ("bank", mode),
        ]);
        load(device.as_mut(), &state);
        let input = dc(1.0, 12_000);
        render(device.as_mut(), &input, &input, 300, notes, None).0
    };
    // Latch: D at 2 000 loads the silence; C at 8 000 puts the drawn curve back.
    let latched = run(
        1.0,
        &[
            (2_000, NoteMessage::on(62, 0.8)),
            (3_000, NoteMessage::off(62)),
            (8_000, NoteMessage::on(60, 0.8)),
        ],
    );
    assert!((latched[1_999] - 1.0).abs() < 1e-9);
    assert!(latched[2_000].abs() < 1e-9 && latched[7_999].abs() < 1e-9);
    assert!((latched[8_000] - 1.0).abs() < 1e-9);
    // Momentary: let go of D and the drawn curve is back.
    let held = run(
        2.0,
        &[
            (2_000, NoteMessage::on(62, 0.8)),
            (3_000, NoteMessage::off(62)),
        ],
    );
    assert!(held[2_500].abs() < 1e-9 && (held[3_000] - 1.0).abs() < 1e-9);
    // Off: the note does nothing to the curve.
    let off = run(0.0, &[(2_000, NoteMessage::on(62, 0.8))]);
    assert!((off[2_500] - 1.0).abs() < 1e-9);
    // ⛔ By automation: the slot control turned to 2 between blocks loads slot 1 at the next
    // block; turned back off, the drawn curve returns.
    let mut device = shaper(&[("volume_on", 1.0), ("volume_smoothing", 0.0)]);
    load(device.as_mut(), &state);
    let input = dc(1.0, 1_000);
    let (before, _) = render(device.as_mut(), &input, &input, 500, &[], None);
    device.set_param(specific::BANK_SLOT, 2.0);
    let (during, _) = render(device.as_mut(), &input, &input, 500, &[], None);
    device.set_param(specific::BANK_SLOT, 0.0);
    let (after, _) = render(device.as_mut(), &input, &input, 500, &[], None);
    assert!((before[999] - 1.0).abs() < 1e-9);
    assert!(
        during.iter().all(|s| s.abs() < 1e-9),
        "slot 1 was not loaded"
    );
    assert!(
        after.iter().all(|s| (s - 1.0).abs() < 1e-9),
        "the drawn curve did not return"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// The whole device
// ─────────────────────────────────────────────────────────────────────────────

/// Every kind on, three bands where a kind has them, with movement in each.
fn everything_on() -> Vec<(&'static str, f64)> {
    let mut all: Vec<(&'static str, f64)> = Vec::new();
    for id in KIND_IDS {
        let on: &'static str = Box::leak(format!("{id}_on").into_boxed_str());
        let bands: &'static str = Box::leak(format!("{id}_bands").into_boxed_str());
        all.push((on, 1.0));
        all.push((bands, 1.0));
    }
    all.extend([
        ("pan_random", 50.0),
        ("pan_delay_mix", 50.0),
        ("crush_dither", 50.0),
        ("crush_jitter", 50.0),
        ("drive_bias", 30.0),
        ("swing", 40.0),
        ("pulse_width", 35.0),
    ]);
    all
}

#[test]
fn no_setting_depends_on_how_the_host_splits_the_stream() {
    let (left, right) = testing::host_signal(24_000);
    let saved: Vec<(usize, f64)> = everything_on()
        .iter()
        .map(|(id, value)| (index(id), *value))
        .collect();
    let (block, worst) =
        testing::block_size_deviation("shaper", &saved, &left, &right).expect("built");
    assert!(worst < 1e-9, "{block}-frame blocks differ by {worst:e}");
}

#[test]
fn everything_on_makes_no_sound_from_silence_and_renders_the_same_twice() {
    let silence = dc(0.0, 9_600);
    let settings = everything_on();
    let mut device = shaper(&settings);
    let (l, r) = render(device.as_mut(), &silence, &silence, 441, &[], None);
    assert!(
        l.iter().chain(&r).all(|s| *s == 0.0),
        "a sound out of silence"
    );
    let (input, other) = testing::host_signal(9_600);
    let mut a = shaper(&settings);
    let mut b = shaper(&settings);
    let first = render(a.as_mut(), &input, &other, 441, &[], None);
    let second = render(b.as_mut(), &input, &other, 441, &[], None);
    assert_eq!(first, second);
    assert!(first.0.iter().all(|s| s.is_finite()));
}

#[test]
fn the_readings_show_what_played() {
    let mut device = shaper(&[("volume_on", 1.0), ("volume_smoothing", 0.0)]);
    load(device.as_mut(), &drawn(kind::VOLUME, Curve::flat(0.25)));
    let input = dc(1.0, 4_800);
    let _ = render(device.as_mut(), &input, &input, 480, &[], None);
    let mut out = [0.0_f32; crate::device::READINGS];
    assert!(device.readings(&mut out));
    assert!((out[super::reading::VOLUME] - 0.25).abs() < 1e-6);
    assert!((out[super::reading::BANK] + 1.0).abs() < 1e-6);
}

#[test]
fn it_takes_a_side_chain_and_plays_the_producers_own_noise_file() {
    let device = shaper(&[]);
    assert!(device.takes_key());
    assert!(registry::takes_key("shaper"));
    assert_eq!(super::SAMPLE_SLOTS.len(), 1);
    assert_eq!(BANDS, 3);
    // A file of a 1 kHz tone, as the noise: heard, alone, at its own pitch at the curve's middle.
    let file: Vec<f32> = sine(1_000.0, 0.5, 4_800, RATE)
        .iter()
        .map(|s| *s as f32)
        .collect();
    #[allow(clippy::cast_precision_loss)]
    let your_file = (controls::NOISES.len() - 1) as f64;
    assert_eq!(controls::NOISES[controls::NOISES.len() - 1], "Your File");
    let mut device = shaper(&[
        ("noise_on", 1.0),
        ("noise_type", your_file),
        ("noise_only", 1.0),
        ("noise_trim", 0.0),
    ]);
    let mut state = drawn(kind::NOISE, Curve::flat(1.0));
    state.curves[kind::NOISE][1][0] = Some(Curve::flat(0.5));
    load(device.as_mut(), &state);
    device.load_sample(
        0,
        Some(std::sync::Arc::new(crate::sample::SampleData::from_lanes(
            file.clone(),
            file,
            RATE,
        ))),
    );
    let input = sine(100.0, 0.3, 24_000, RATE);
    let (out, _) = render(device.as_mut(), &input, &input, 512, &[], None);
    let heard = magnitude_at(&out[12_000..], 1_000.0, RATE);
    let input_left = magnitude_at(&out[12_000..], 100.0, RATE);
    assert!(heard > 0.4, "the file's tone came out at {heard}");
    assert!(
        input_left < 0.01,
        "Noise Only let the input through: {input_left}"
    );
}
