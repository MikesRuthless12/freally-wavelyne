//! `Wavelyne Delay`'s own behaviour: the delay it always was (the tests it always had), then
//! TASK-642's two lines, routings, filters, taps, effects and modulation.

use super::*;
use crate::device::{Context, NoteMessage, TimedNote, CHANNELS};
use crate::devices::mod_matrix::{
    E_ATTACK, E_DECAY, E_RELEASE, E_SUSTAIN, E_TRIGGER, FIRST_ENVELOPE, FIRST_FOLLOWER, FIRST_LFO,
    FIRST_MACRO, F_SOURCE, K_VALUE, L_RATE, L_SMOOTH, S_AMOUNT, S_SOURCE, S_TARGET,
};
use crate::devices::Params;
use crate::registry;
use crate::testing::{render, sine, GATE_RATE};

#[test]
fn a_synced_delay_follows_the_sessions_tempo_and_not_its_own_knob() {
    // ⛔ The property that stops a device and a session disagreeing. The
    // Time knob is left alone; only the tempo moves.
    let spec = registry::find("delay").expect("in the roster");
    let echo_at = |tempo: f64| {
        let mut device = Delay::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(SYNC, 5.0); // 1/4
        device.set_param(FEEDBACK, 0.0);
        device.set_param(MIX, 100.0);
        device.set_param(LOW_CUT, 20.0);
        device.set_param(HIGH_CUT, 20_000.0);

        // ⚠ **Planar, so the flat buffer is not the signal.** A block is
        // the left channel then the right, so chunking one long array and
        // then scanning it end to end reads L, R, L, R in 256-frame
        // stripes — which is what made the first version of this test
        // report an echo at 47935 samples.
        let block = 512;
        let frames = 96_000;
        let context = Context {
            sample_rate: GATE_RATE,
            tempo_bpm: tempo,
            rolling: true,
            ..Context::default()
        };
        let mut scratch = vec![0.0_f64; block * crate::device::CHANNELS];
        let mut heard = Vec::with_capacity(frames);
        let mut at = 0;
        while at < frames {
            let take = block.min(frames - at);
            scratch.fill(0.0);
            if at == 0 {
                scratch[64] = 1.0;
                scratch[block + 64] = 1.0;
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
            heard.extend_from_slice(&scratch[..take]);
            at += take;
        }
        heard
            .iter()
            .enumerate()
            .skip(200)
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map(|(index, _)| index - 64)
    };
    // A quarter note at 120 bpm is 0.5 s; at 60 bpm it is 1.0 s.
    let fast = echo_at(120.0).expect("an echo");
    let slow = echo_at(60.0).expect("an echo");
    #[allow(clippy::cast_precision_loss)]
    let expected_fast = (0.5 * GATE_RATE) as usize;
    assert!(
        fast.abs_diff(expected_fast) < 2_000,
        "120 bpm echoed at {fast}, expected about {expected_fast}"
    );
    assert!(
        slow > fast * 3 / 2,
        "halving the tempo did not lengthen the delay ({fast} then {slow})"
    );
}

/// Where each of the first `count` repeats of an impulse lands, in samples
/// after the impulse.
fn repeats(device: &mut dyn StockDevice, count: usize, spacing: usize) -> Vec<usize> {
    let mut input = vec![0.0_f64; spacing * (count + 1) + 4_800];
    input[100] = 1.0;
    let output = render(device, &input, 480);
    (1..=count)
        .map(|repeat| {
            let expected = 100 + spacing * repeat;
            let from = expected - spacing / 2;
            let to = (expected + spacing / 2).min(output.len());
            let (at, _) = output[from..to]
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .expect("a window");
            from + at - 100
        })
        .collect()
}

#[test]
fn a_sixteenth_at_120_bpm_repeats_every_125_milliseconds() {
    // ⛔⛔ **CRD6 — THE DIFFUSERS WERE A SECOND DELAY IN THE LOOP.**
    //
    // ▶ Four all-passes sat between the line and the feedback, and an
    // all-pass at a Diffusion of zero is a PURE DELAY of its own length.
    // So every repeat came back 909 samples — 19 ms — later than the tempo
    // said, and the error ADDED UP: the fourth sixteenth landed a whole
    // 32nd late. A tempo-synced delay that drifts off the grid is the one
    // thing it must not do.
    let spec = registry::find("delay").expect("in the roster");
    let mut device = Delay::new(spec);
    device.prepare(GATE_RATE, 512);
    device.set_param(SYNC, 1.0); // 1/16
    device.set_param(FEEDBACK, 70.0);
    device.set_param(MIX, 100.0);
    device.set_param(LOW_CUT, 20.0);
    device.set_param(HIGH_CUT, 20_000.0);
    let spacing = 6_000; // 125 ms at 48 kHz
    for (repeat, at) in repeats(&mut device, 4, spacing).into_iter().enumerate() {
        let expected = spacing * (repeat + 1);
        assert!(
            at.abs_diff(expected) <= 1,
            "repeat {} landed at {at}, expected {expected}",
            repeat + 1
        );
    }
    // ⚠ And with the diffusers working, the repeats are still on time.
    //
    // ⛔ **Measured by where each repeat's ENERGY sits, not by its
    // loudest sample.** A diffused repeat is a smear, and its loudest
    // sample can land a diffuser's length either side of the beat
    // depending on how the smear's taps happen to add — the first version
    // of this check picked the peak and read 908 samples early on a
    // repeat that was on time. An all-pass's energy centroid is exactly
    // its own delay at every coefficient, which is the delay the line is
    // shortened by; so the centroid is the timing, and it is on the beat.
    let mut diffused = Delay::new(spec);
    diffused.prepare(GATE_RATE, 512);
    diffused.set_param(SYNC, 1.0);
    diffused.set_param(FEEDBACK, 70.0);
    diffused.set_param(DIFFUSION, 60.0);
    diffused.set_param(MIX, 100.0);
    diffused.set_param(LOW_CUT, 20.0);
    diffused.set_param(HIGH_CUT, 20_000.0);
    let mut input = vec![0.0_f64; spacing * 4 + 4_800];
    input[100] = 1.0;
    let output = render(&mut diffused, &input, 480);
    for repeat in 1..=3 {
        let expected = 100 + spacing * repeat;
        let (from, to) = (expected - spacing / 2, expected + spacing / 2);
        let (mut weighted, mut energy) = (0.0, 0.0);
        for (at, sample) in output.iter().enumerate().take(to).skip(from) {
            #[allow(clippy::cast_precision_loss)]
            let at = at as f64;
            weighted += at * sample * sample;
            energy += sample * sample;
        }
        let centroid = weighted / energy.max(1e-30);
        #[allow(clippy::cast_precision_loss)]
        let expected = expected as f64;
        assert!(
            (centroid - expected).abs() < 100.0,
            "diffused, repeat {repeat}'s energy sat at {centroid:.0}, expected {expected}"
        );
    }
}

#[test]
fn feedback_past_unity_saturates_rather_than_running_away() {
    // ⛔ **CRD14 — 110 % feedback and nothing to stop it.** Every repeat
    // was a tenth louder than the last, without limit, until the line held
    // infinities and then NaN — and a NaN in a feedback loop never leaves.
    let spec = registry::find("delay").expect("in the roster");
    let mut device = Delay::new(spec);
    device.prepare(GATE_RATE, 512);
    device.set_param(SYNC, 0.0);
    device.set_param(TIME, 50.0);
    device.set_param(FEEDBACK, 110.0);
    device.set_param(MIX, 100.0);
    device.set_param(LOW_CUT, 20.0);
    device.set_param(HIGH_CUT, 20_000.0);
    let mut input = vec![0.0_f64; 48_000 * 20];
    for (index, slot) in input.iter_mut().take(1_200).enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let phase = core::f64::consts::TAU * 440.0 * index as f64 / GATE_RATE;
        *slot = 0.5 * phase.sin();
    }
    let output = render(&mut device, &input, 480);
    let late = output[48_000 * 19..]
        .iter()
        .fold(0.0_f64, |worst, s| worst.max(s.abs()));
    assert!(
        late.is_finite() && late < 2.0,
        "twenty seconds in, the loop was at {late}"
    );
    assert!(
        late > 0.05,
        "past unity should self-oscillate, not die: {late}"
    );
}

#[test]
fn a_hot_input_is_echoed_whole_rather_than_saturated_at_no_feedback() {
    // ⛔⛔ **The loop's bound wrapped the INPUT too.** CRD14's first fix
    // bounded everything written to the line — dry plus feedback — so a
    // +6 dBFS peak went in as 1.48 even at zero feedback, and its echo
    // came back two and a half decibels low and tanh-bent. Only what
    // RECIRCULATES can run away; only that is bounded.
    let spec = registry::find("delay").expect("in the roster");
    let mut device = Delay::new(spec);
    device.prepare(GATE_RATE, 512);
    device.set_param(SYNC, 0.0);
    device.set_param(TIME, 50.0);
    device.set_param(FEEDBACK, 0.0);
    device.set_param(MIX, 100.0);
    device.set_param(LOW_CUT, 20.0);
    device.set_param(HIGH_CUT, 20_000.0);
    let mut input = vec![0.0_f64; 9_600];
    for (index, slot) in input.iter_mut().take(1_200).enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let phase = core::f64::consts::TAU * 440.0 * index as f64 / GATE_RATE;
        *slot = 2.0 * phase.sin();
    }
    let output = render(&mut device, &input, 480);
    // ⚠ 50 ms is 2 400 samples: the echo of the burst is 2 400..3 600.
    let echo = output[2_600..3_400]
        .iter()
        .fold(0.0_f64, |most, sample| most.max(sample.abs()));
    assert!(
        (echo - 2.0).abs() < 0.1,
        "a +6 dBFS input came back at {echo:.3} with no feedback"
    );
}

#[test]
fn a_nan_on_the_input_does_not_live_in_the_line_for_ever() {
    // ⛔ CRD14's other half: one bad sample from upstream is one bad
    // sample, not a delay that answers NaN until it is rebuilt.
    let spec = registry::find("delay").expect("in the roster");
    let mut device = Delay::new(spec);
    device.prepare(GATE_RATE, 512);
    device.set_param(SYNC, 0.0);
    device.set_param(TIME, 50.0);
    device.set_param(FEEDBACK, 60.0);
    let mut input = sine(440.0, 0.3, 48_000, GATE_RATE);
    input[1_000] = f64::NAN;
    let output = render(&mut device, &input, 480);
    assert!(
        output[4_800..].iter().all(|s| s.is_finite()),
        "a single NaN on the input was still coming out of the line"
    );
}

#[test]
fn a_delay_declares_no_latency_because_a_delay_is_not_latency() {
    // ⚠ Reporting the delay time would make the graph pull every other
    // track back by it, which is the opposite of what is wanted.
    let mut device = registry::build("delay", GATE_RATE, 512).expect("built");
    assert_eq!(device.latency_samples(), 0);
    device.set_param(TIME, 4_000.0);
    assert_eq!(device.latency_samples(), 0);
}

#[test]
fn freeze_holds_what_is_in_the_line_rather_than_letting_it_decay() {
    let spec = registry::find("delay").expect("in the roster");
    let mut device = Delay::new(spec);
    device.prepare(GATE_RATE, 512);
    device.set_param(SYNC, 0.0);
    device.set_param(TIME, 100.0);
    device.set_param(FEEDBACK, 50.0);
    device.set_param(MIX, 100.0);
    device.set_param(LOW_CUT, 20.0);
    device.set_param(HIGH_CUT, 20_000.0);

    let input = sine(440.0, 0.5, 24_000, GATE_RATE);
    let primed = render(&mut device, &input, 256);
    assert!(primed.iter().any(|sample| sample.abs() > 0.05));

    device.set_param(FREEZE, 1.0);
    let held = render(&mut device, &vec![0.0; 96_000], 256);
    let late = &held[80_000..];
    let energy = late.iter().map(|s| s * s).sum::<f64>() / late.len() as f64;
    assert!(
        energy.sqrt() > 0.001,
        "the freeze decayed to {}",
        energy.sqrt()
    );
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// TASK-642: the helpers
// ─────────────────────────────────────────────────────────────────────────────────────────────

/// ⛔ **A Delay with nothing in the way of a time**: free, no feedback, fully wet, the cuts wide
/// open and on what is fed back only (so the first echo is the line read clean) — then `edits`.
fn built(edits: &[(usize, f64)]) -> Box<dyn StockDevice> {
    let mut device = registry::build("delay", GATE_RATE, 512).expect("built");
    for (index, value) in [
        (SYNC, 0.0),
        (FEEDBACK, 0.0),
        (MIX, 100.0),
        (LOW_CUT, 20.0),
        (HIGH_CUT, 20_000.0),
        (FILTER_PLACE, 1.0),
    ] {
        device.set_param(index, value);
    }
    for (index, value) in edits {
        device.set_param(*index, *value);
    }
    device.settle();
    device
}

/// ⛔ **A stereo pair through `device` at `tempo`**, `notes` placed in the block holding each.
fn run(
    device: &mut dyn StockDevice,
    left: &[f64],
    right: &[f64],
    tempo: f64,
    block: usize,
    notes: &[(usize, NoteMessage)],
) -> (Vec<f64>, Vec<f64>) {
    let frames = left.len().min(right.len());
    let context = Context {
        sample_rate: GATE_RATE,
        tempo_bpm: tempo,
        rolling: true,
        ..Context::default()
    };
    let mut scratch = vec![0.0_f64; block * CHANNELS];
    let mut out = (Vec::with_capacity(frames), Vec::with_capacity(frames));
    let mut at = 0;
    while at < frames {
        let take = block.min(frames - at);
        scratch[..take].copy_from_slice(&left[at..at + take]);
        scratch[block..block + take].copy_from_slice(&right[at..at + take]);
        let timed: Vec<TimedNote> = notes
            .iter()
            .filter(|(frame, _)| *frame >= at && *frame < at + take)
            .map(|(frame, message)| TimedNote {
                frame: u32::try_from(frame - at).expect("in the block"),
                message: *message,
            })
            .collect();
        {
            let (head, rest) = scratch.split_at_mut(block);
            let mut frame = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &timed,
                context,
            };
            device.process(&mut frame);
        }
        out.0.extend_from_slice(&scratch[..take]);
        out.1.extend_from_slice(&scratch[block..block + take]);
        at += take;
    }
    out
}

/// An impulse at `at`, `frames` long.
fn impulse(frames: usize, at: usize) -> Vec<f64> {
    let mut signal = vec![0.0; frames];
    signal[at] = 1.0;
    signal
}

/// ⛔ **Where an echo of an impulse sits**: its first moment within `reach` of `around` — the
/// delay to a fraction of a sample (an interpolating read's weights reproduce a straight line).
fn moment(signal: &[f64], around: f64, reach: usize) -> f64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let centre = around.round() as usize;
    let (mut weighted, mut sum) = (0.0, 0.0);
    for (n, value) in signal
        .iter()
        .enumerate()
        .take(centre + reach + 1)
        .skip(centre - reach)
    {
        #[allow(clippy::cast_precision_loss)]
        let n = n as f64;
        weighted += n * value;
        sum += value;
    }
    weighted / sum
}

/// What an echo of an impulse adds up to within `reach` of `at`.
fn weight(signal: &[f64], at: f64, reach: usize) -> f64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let centre = at.round() as usize;
    signal[centre - reach..=centre + reach].iter().sum()
}

/// The loudest absolute value in `signal[from..to]`.
fn peak(signal: &[f64], from: usize, to: usize) -> f64 {
    signal[from..to.min(signal.len())]
        .iter()
        .fold(0.0_f64, |most, s| most.max(s.abs()))
}

/// The RMS of `signal[from..to]`.
fn rms(signal: &[f64], from: usize, to: usize) -> f64 {
    let window = &signal[from..to.min(signal.len())];
    #[allow(clippy::cast_precision_loss)]
    let count = window.len().max(1) as f64;
    (window.iter().map(|s| s * s).sum::<f64>() / count).sqrt()
}

/// Seeded noise.
fn noise(frames: usize, amplitude: f64, seed: u64) -> Vec<f64> {
    let mut stream = crate::rng::stream(seed, "test/relay/noise");
    (0..frames).map(|_| amplitude * stream.bipolar()).collect()
}

/// ⛔ The frequency of `signal[from..to]`: its upward zero crossings placed between samples.
fn frequency(signal: &[f64], from: usize, to: usize) -> f64 {
    let mut first = None;
    let mut last = 0.0;
    let mut cycles = 0_u32;
    for n in from..to - 1 {
        let (a, b) = (signal[n], signal[n + 1]);
        if a < 0.0 && b >= 0.0 {
            #[allow(clippy::cast_precision_loss)]
            let at = n as f64 + a / (a - b);
            if first.is_none() {
                first = Some(at);
            } else {
                cycles += 1;
            }
            last = at;
        }
    }
    let Some(first) = first else {
        return 0.0;
    };
    f64::from(cycles) / ((last - first) / GATE_RATE).max(1e-12)
}

/// Where a control sits in the Mod Target list.
fn target_of(control: usize) -> f64 {
    let at = registry::DELAY_TARGETS
        .iter()
        .position(|target| *target == mod_matrix::Target::Control(control))
        .expect("a target");
    #[allow(clippy::cast_precision_loss)]
    let at = at as f64;
    at
}

/// A source's place in the Mod Source list, as a control value.
fn source(index: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let at = index as f64;
    at
}

/// A filter's control.
const fn filter(n: usize, field: usize) -> usize {
    FILTER_BASE + n * FILTER_FIELDS + field
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// TASK-642: the controls
// ─────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn every_index_names_the_control_the_registry_has_there() {
    let spec = registry::find("delay").expect("in the roster");
    assert_eq!(spec.params.len(), COUNT);
    let named = [
        (TIME, "time"),
        (SYNC, "sync"),
        (FEEDBACK, "feedback"),
        (DIFFUSION, "diffusion"),
        (DUCK, "duck"),
        (DUCK_RELEASE, "duck_release"),
        (LOW_CUT, "low_cut"),
        (HIGH_CUT, "high_cut"),
        (FREEZE, "freeze"),
        (MIX, "mix"),
        (SYNC_OFFSET, "sync_offset"),
        (LINK, "link"),
        (TIME_OFFSET, "time_offset"),
        (TIME2, "time2"),
        (SYNC2, "sync2"),
        (TIME_CHANGE, "time_change"),
        (CHANNELS_MODE, "channels"),
        (ROUTING, "routing"),
        (CROSS_FEEDBACK, "cross_feedback"),
        (FEEDBACK_BALANCE, "feedback_balance"),
        (POLARITY, "polarity"),
        (FILTER_PLACE, "filter_place"),
        (FILTER_ROUTING, "filter_routing"),
        (OSCILLATION_MUTE, "oscillation_mute"),
        (DRIVE, "drive"),
        (LO_FI, "lo_fi"),
        (DIFFUSION_SIZE, "diffusion_size"),
        (DYNAMICS, "dynamics"),
        (PITCH, "pitch"),
        (PITCH_PLACE, "pitch_place"),
        (MIRROR, "mirror"),
        (WIDTH, "width"),
        (BALANCE, "balance"),
        (INPUT, "input"),
        (INPUT_PAN, "input_pan"),
        (OUTPUT, "output"),
        (TAPS, "taps"),
        (PRE_DELAY, "pre_delay"),
        (SPREAD, "spread"),
        (TAPER, "taper"),
        (CHOP, "chop"),
        (CHOP_SHAPE, "chop_shape"),
        (CHOP_RATE, "chop_rate"),
        (CHOP_SYNC, "chop_sync"),
        (SMEAR, "smear"),
        (TONE, "tone"),
        (TAP_WIDTH, "tap_width"),
        (TAP_FEEDBACK_MODE, "tap_feedback"),
    ];
    for (index, id) in named {
        assert_eq!(spec.params[index].id, id, "control {index}");
    }
    let fields = [
        (F_TYPE, "type"),
        (F_STYLE, "style"),
        (F_FREQUENCY, "cutoff"),
        (F_GAIN, "gain"),
        (F_Q, "q"),
        (F_SLOPE, "slope"),
        (F_PAN, "stereo"),
    ];
    for n in 0..FILTERS {
        for (field, id) in fields {
            assert_eq!(
                spec.params[filter(n, field)].id,
                format!("filter{}_{id}", n + 1)
            );
        }
    }
    // ⚠ The matrix's block, where its layout says.
    assert_eq!(spec.params[LAYOUT.lfo(0, L_RATE)].id, "lfo1_rate");
    assert_eq!(
        spec.params[LAYOUT.envelope(1, E_TRIGGER)].id,
        "env2_trigger"
    );
    assert_eq!(
        spec.params[LAYOUT.follower(0, F_SOURCE)].id,
        "follower1_source"
    );
    assert_eq!(spec.params[LAYOUT.macro_control(5, K_VALUE)].id, "macro6");
    assert_eq!(spec.params[LAYOUT.slot(49, S_AMOUNT)].id, "mod50_amount");
    assert_eq!(LAYOUT.slot(49, S_AMOUNT), COUNT - 1);
    // ⚠ The envelope's MIDI trigger is the choice the layout reads as MIDI.
    assert_eq!(
        spec.params[LAYOUT.envelope(0, E_TRIGGER)].choices[LAYOUT.midi_trigger],
        "MIDI"
    );
    // ⚠ The choice lists the device reads by number.
    assert_eq!(spec.params[filter(0, F_TYPE)].choices, FILTER_TYPES);
    assert_eq!(
        spec.params[filter(0, F_STYLE)].choices.len(),
        11,
        "one clean and ten styles"
    );
    assert_eq!(spec.params[CHOP_SHAPE].choices, CHOP_SHAPES);
    assert_eq!(
        spec.params[ROUTING].choices[PING_PONG_LEFT],
        "Ping-Pong Left"
    );
    assert_eq!(
        spec.params[ROUTING].choices[PING_PONG_RIGHT],
        "Ping-Pong Right"
    );
    for index in [LINK, OSCILLATION_MUTE, MIRROR, FREEZE] {
        assert_eq!(
            spec.params[index].choices,
            ["Off", "On"],
            "{}",
            spec.params[index].id
        );
    }
}

#[test]
fn the_targets_name_the_controls_they_move() {
    // ⛔ A Mod Target choice says a control's name and moves that control — the two lists held
    // together, so a renamed or a moved control cannot leave a slot moving something else.
    let spec = registry::find("delay").expect("in the roster");
    let choices = spec.params[LAYOUT.slot(0, S_TARGET)].choices;
    assert_eq!(choices.len(), registry::DELAY_TARGETS.len());
    for (at, target) in registry::DELAY_TARGETS.iter().enumerate() {
        match *target {
            mod_matrix::Target::Control(control) => {
                assert_eq!(choices[at], spec.params[control].name, "target {at}");
                assert!(
                    spec.params[control].choices.is_empty(),
                    "{} is a selector",
                    choices[at]
                );
                assert!(control < MOD_BASE, "a target inside the matrix's own block");
            }
            mod_matrix::Target::SlotAmount(slot) => {
                assert_eq!(choices[at], spec.params[LAYOUT.slot(slot, S_AMOUNT)].name);
            }
        }
    }
}

#[test]
fn the_old_controls_keep_their_places_ranges_and_defaults() {
    // ⛔ A project stores a control by its position and value. ⚠ One range moved on purpose:
    // Feedback, 0–110 % → 0–200 % (TASK-642, the references' 200 %), so an old automation lane
    // on it moves — the coordinator migrates lanes; a project's own value is unchanged.
    let spec = registry::find("delay").expect("in the roster");
    let p = |index: usize| {
        let param = spec.params[index];
        (param.min, param.max, param.default)
    };
    assert_eq!(p(TIME), (1.0, 4_000.0, 375.0));
    assert_eq!(p(FEEDBACK), (0.0, 200.0, 35.0));
    assert_eq!(p(DIFFUSION), (0.0, 100.0, 0.0));
    assert_eq!(p(DUCK), (0.0, 24.0, 0.0));
    assert_eq!(p(DUCK_RELEASE), (10.0, 1_000.0, 150.0));
    assert_eq!(p(LOW_CUT), (20.0, 2_000.0, 120.0));
    assert_eq!(p(HIGH_CUT), (500.0, 20_000.0, 8_000.0));
    assert_eq!(p(MIX), (0.0, 100.0, 30.0));
    assert_eq!(
        spec.params[SYNC].choices[..8],
        ["Free", "1/16", "1/8T", "1/8", "1/4T", "1/4", "1/2", "1/1"]
    );
    assert_eq!(
        &spec.params[SYNC].choices[8..],
        crate::devices::echo_kit::NOTE_EXTENSION
    );
}

/// ⛔ **The delay as it was before TASK-642**, line for line — the reference the defaults are
/// held to, bit for bit. ⚠ Its loops index the two channels as the old code did, on purpose.
#[allow(clippy::needless_range_loop)]
fn the_old_delay(
    edits: &[(usize, f64)],
    left: &[f64],
    right: &[f64],
    tempo: f64,
    block: usize,
) -> (Vec<f64>, Vec<f64>) {
    use crate::delay::AllPass;
    use crate::devices::{Smoothed, DIVISIONS};
    let spec = registry::find("delay").expect("in the roster");
    let mut params = Params::new(spec);
    for (index, value) in edits {
        params.set(*index, *value);
    }
    let rate = GATE_RATE;
    let lengths = [142.0, 107.0, 379.0, 277.0];
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let capacity = (MAX_DELAY_S * rate) as usize + 64;
    let mut lines: Vec<DelayLine> = (0..2).map(|_| DelayLine::new(capacity)).collect();
    let mut diffusers: Vec<[AllPass; 4]> = (0..2)
        .map(|_| core::array::from_fn(|i| AllPass::new(lengths[i], 0.0)))
        .collect();
    let mut lows = [Svf::new(Band::high_pass(120.0, 0.707), rate); 2];
    let mut highs = [Svf::new(Band::low_pass(8_000.0, 0.707), rate); 2];
    let diffuser_delay: f64 = lengths.iter().map(|l| l + 1.0).sum();
    let mut ducker = Follower::new(Detection::Peak, 0.002, 0.15, rate);
    let mut time = Smoothed::seconds(0.0, TIME_GLIDE_S);
    time.prepare(rate);
    let mut fresh = true;
    let mut heads = [SincKernel::new(), SincKernel::new()];
    let mut out = (Vec::new(), Vec::new());
    let mut at = 0;
    while at < left.len() {
        let take = block.min(left.len() - at);
        let feedback = params.get(FEEDBACK) / 100.0;
        let diffusion = params.get(DIFFUSION) / 100.0;
        let duck_db = params.get(DUCK);
        let mix = params.get(MIX) / 100.0;
        let seconds = match DIVISIONS.get(params.index_at(SYNC)).copied() {
            Some(division) if division > 0.0 => 60.0 / tempo * division,
            _ => params.get(TIME) / 1_000.0,
        };
        let target = (seconds * rate).clamp(1.0, lines[0].max_delay());
        if fresh {
            time.jump(target);
            fresh = false;
        }
        time.set(target);
        for channel in 0..2 {
            lows[channel].set(Band::high_pass(params.get(LOW_CUT), 0.707), rate);
            highs[channel].set(Band::low_pass(params.get(HIGH_CUT), 0.707), rate);
            for diffuser in &mut diffusers[channel] {
                diffuser.set_gain(0.7 * diffusion);
            }
        }
        ducker.set_times(0.002, params.get(DUCK_RELEASE) / 1_000.0, rate);
        for n in at..at + take {
            let inputs = [left[n], right[n]];
            let now = time.advance();
            let loudest = inputs[0].abs().max(inputs[1].abs());
            let loudest = if loudest.is_finite() { loudest } else { 0.0 };
            let envelope = ducker.process(loudest);
            let duck = if duck_db > 0.0 {
                level::from_db(-duck_db * envelope.min(1.0))
            } else {
                1.0
            };
            let mut outs = [0.0; 2];
            for channel in 0..2 {
                let dry = inputs[channel];
                let compensated = now - 1.0 - diffuser_delay;
                let [diffused_head, direct_head] = &mut heads;
                let mut diffused =
                    lines[channel].read_sinc_kept(compensated.max(SHORTEST_READ), diffused_head);
                for diffuser in &mut diffusers[channel] {
                    diffused = diffuser.process(diffused);
                }
                let mut wet = if compensated >= SHORTEST_READ || diffusion > 0.0 {
                    diffused
                } else {
                    lines[channel].read_sinc_kept(now - 1.0, direct_head)
                };
                let cut = lows[channel].process(wet);
                wet = highs[channel].process(cut);
                let arriving = if dry.is_finite() { dry } else { 0.0 };
                lines[channel].write(arriving + bound_feedback(feedback * wet));
                outs[channel] = mix.mul_add(wet * duck - dry, dry);
            }
            out.0.push(outs[0]);
            out.1.push(outs[1]);
        }
        at += take;
    }
    out
}

#[test]
fn at_its_defaults_it_is_the_delay_it_was_to_the_bit() {
    // ⛔⛔ **Old projects must not change sound on load.** Every stage TASK-642 added is skipped
    // at its default, so the delay renders the samples the old one did — at its defaults, synced
    // to a sixteenth with feedback and diffusion, past unity, and ducking through narrow cuts —
    // held against the old algorithm above, bit for bit.
    let left = noise(30_000, 0.5, 21);
    let right = noise(30_000, 0.5, 22);
    let settings: [&[(usize, f64)]; 4] = [
        &[],
        &[(SYNC, 1.0), (FEEDBACK, 70.0), (DIFFUSION, 60.0)],
        &[(TIME, 3.7), (FEEDBACK, 110.0), (MIX, 100.0)],
        &[
            (DUCK, 18.0),
            (DUCK_RELEASE, 40.0),
            (LOW_CUT, 400.0),
            (HIGH_CUT, 2_000.0),
        ],
    ];
    for edits in settings {
        let mut device = registry::build("delay", GATE_RATE, 512).expect("built");
        for (index, value) in edits {
            device.set_param(*index, *value);
        }
        device.settle();
        let new = run(device.as_mut(), &left, &right, 128.0, 480, &[]);
        let old = the_old_delay(edits, &left, &right, 128.0, 480);
        assert_eq!(new.0, old.0, "{edits:?}: the left moved");
        assert_eq!(new.1, old.1, "{edits:?}: the right moved");
    }
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// TASK-642: time — sample-accurate at any tempo
// ─────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn the_taps_land_to_a_hundredth_of_a_sample_at_any_tempo() {
    // ⛔⛔ **TASK-642's Verify.** Four taps over a synced quarter at tempos no grid lines up with:
    // each one's first moment where the tempo puts it, at two block sizes.
    for tempo in [73.3, 101.7, 128.0, 166.6] {
        for block in [64, 480] {
            let mut device = built(&[(SYNC, 5.0), (TAPS, 4.0)]);
            let period = 60.0 / tempo * GATE_RATE;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let frames = (100.0 + period) as usize + 400;
            let input = impulse(frames, 100);
            let (left, right) = run(device.as_mut(), &input, &input, tempo, block, &[]);
            for tap in 1..=4 {
                let at = 100.0 + period * f64::from(tap) / 4.0;
                for lane in [&left, &right] {
                    let found = moment(lane, at, 20);
                    assert!(
                        (found - at).abs() < 0.01,
                        "{tempo} bpm, block {block}: tap {tap} at {found:.4}, expected {at:.4}"
                    );
                    assert!(
                        (weight(lane, at, 20) - 0.5).abs() < 1e-3,
                        "tap {tap}'s level"
                    );
                }
            }
        }
    }
}

#[test]
fn every_note_value_and_the_sync_offset_land_where_they_say() {
    let tempo = 141.0;
    for (choice, beats) in crate::devices::echo_kit::NOTE_BEATS
        .iter()
        .enumerate()
        .skip(1)
    {
        let mut device = built(&[(SYNC, source(choice)), (SYNC_OFFSET, 150.0)]);
        let period = beats * 1.5 * 60.0 / tempo * GATE_RATE;
        if period > MAX_DELAY_S * GATE_RATE {
            continue;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (100.0 + period) as usize + 400;
        let input = impulse(frames, 100);
        let (left, _) = run(device.as_mut(), &input, &input, tempo, 256, &[]);
        let found = moment(&left, 100.0 + period, 20);
        assert!(
            (found - 100.0 - period).abs() < 0.01,
            "choice {choice}: {found}"
        );
    }
}

#[test]
fn line_two_follows_line_one_by_its_offset_or_keeps_its_own_time() {
    let input = impulse(48_000, 100);
    // ⚠ Linked, at 200 %: the right line twice the left's time.
    let mut device = built(&[(TIME, 100.0), (TIME_OFFSET, 200.0)]);
    let (left, right) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!((moment(&left, 4_900.0, 20) - 4_900.0).abs() < 0.01);
    assert!((moment(&right, 9_700.0, 20) - 9_700.0).abs() < 0.01);
    // ⚠ Unlinked: its own free time.
    let mut device = built(&[(TIME, 100.0), (LINK, 0.0), (TIME2, 250.0)]);
    let (_, right) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!((moment(&right, 12_100.0, 20) - 12_100.0).abs() < 0.01);
}

/// A held tone's echo with the time moved from 200 to 100 ms half a second in.
fn moved(change: f64) -> Vec<f64> {
    let mut device = built(&[(TIME, 200.0), (TIME_CHANGE, change)]);
    let input = sine(1_000.0, 0.5, 96_000, GATE_RATE);
    let (mut out, _) = run(
        device.as_mut(),
        &input[..24_000],
        &input[..24_000],
        120.0,
        256,
        &[],
    );
    device.set_param(TIME, 100.0);
    let (rest, _) = run(
        device.as_mut(),
        &input[24_000..],
        &input[24_000..],
        120.0,
        256,
        &[],
    );
    out.extend(rest);
    out
}

#[test]
fn a_bent_time_bends_the_pitch_a_faded_one_does_not_and_a_jumped_one_lands() {
    let pitch = frequency(&moved(0.0), 24_500, 30_000);
    assert!(pitch > 1_020.0, "a bend left the pitch at {pitch}");
    let pitch = frequency(&moved(1.0), 24_500, 30_000);
    assert!(
        (pitch - 1_000.0).abs() < 5.0,
        "a fade bent the pitch to {pitch}"
    );
    let pitch = frequency(&moved(2.0), 24_500, 30_000);
    assert!(
        (pitch - 1_000.0).abs() < 5.0,
        "a jump bent the pitch to {pitch}"
    );
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// TASK-642: the taps
// ─────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn spread_bunches_the_taps_and_taper_fades_them() {
    let input = impulse(24_000, 100);
    let span = 19_200.0;
    let mut device = built(&[(TIME, 400.0), (TAPS, 8.0), (SPREAD, 100.0)]);
    let (left, _) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
    for tap in 1..8 {
        let at = 100.0 + span * (f64::from(tap) / 8.0).powf(2f64.powf(1.5));
        assert!((moment(&left, at, 6) - at).abs() < 0.01, "spread tap {tap}");
    }
    let mut device = built(&[(TIME, 400.0), (TAPS, 8.0), (TAPER, 100.0)]);
    let (left, _) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
    let first = weight(&left, 100.0 + span / 8.0, 6);
    let last = weight(&left, 100.0 + span, 20);
    let db = crate::level::to_db(last / first);
    assert!(
        (db + 36.0).abs() < 0.05,
        "the taper fell {db} dB end to end"
    );
}

#[test]
fn sixty_four_taps_each_sound_and_a_pre_delay_starts_them_later() {
    let input = impulse(72_000, 100);
    let mut device = built(&[(TIME, 1_280.0), (TAPS, 64.0)]);
    let (left, _) = run(device.as_mut(), &input, &input, 120.0, 512, &[]);
    for tap in 1..=64 {
        let at = 100.0 + 960.0 * f64::from(tap);
        let heard = weight(&left, at, 20);
        assert!((heard - 0.125).abs() < 1e-3, "tap {tap} heard at {heard}");
    }
    let mut device = built(&[(TIME, 300.0), (TAPS, 2.0), (PRE_DELAY, 100.0)]);
    let (left, _) = run(device.as_mut(), &input, &input, 120.0, 512, &[]);
    assert!(
        (moment(&left, 9_700.0, 6) - 9_700.0).abs() < 0.01,
        "the first at 200 ms"
    );
    assert!(
        peak(&left, 7_000, 7_400) < 1e-12,
        "nothing at the even place"
    );
}

#[test]
fn the_chop_gates_the_taps_free_or_in_time() {
    let input = sine(1_000.0, 0.5, 96_000, GATE_RATE);
    let swing = |edits: &[(usize, f64)]| {
        let mut device = built(edits);
        let (left, _) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
        let windows: Vec<f64> = (24_000..95_000)
            .step_by(480)
            .map(|at| rms(&left, at, at + 480))
            .collect();
        let low = windows.iter().copied().fold(f64::INFINITY, f64::min);
        let high = windows.iter().copied().fold(0.0_f64, f64::max);
        (low, high)
    };
    let (low, high) = swing(&[
        (TIME, 50.0),
        (CHOP, 100.0),
        (CHOP_SHAPE, 3.0),
        (CHOP_RATE, 4.0),
    ]);
    assert!(low < 0.01 && high > 0.3, "a square chop: {low} to {high}");
    let (low, high) = swing(&[(TIME, 50.0)]);
    assert!(high - low < 0.01, "no chop moved it: {low} to {high}");
    // ⚠ Synced: a quarter at 120 bpm is half a second — the gate's halves a quarter second each.
    let mut device = built(&[
        (TIME, 50.0),
        (CHOP, 100.0),
        (CHOP_SHAPE, 3.0),
        (CHOP_SYNC, 5.0),
    ]);
    let (left, _) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
    let open = rms(&left, 48_000 + 1_000, 48_000 + 11_000);
    let shut = rms(&left, 48_000 + 13_000, 48_000 + 23_000);
    assert!(
        open > 0.3 && shut < 0.01,
        "synced: open {open}, shut {shut}"
    );
}

#[test]
fn tone_smear_and_width_shape_the_taps() {
    let bright = sine(8_000.0, 0.5, 24_000, GATE_RATE);
    let level = |edits: &[(usize, f64)]| {
        let mut device = built(edits);
        let (left, _) = run(device.as_mut(), &bright, &bright, 120.0, 256, &[]);
        rms(&left, 12_000, 24_000)
    };
    let dark = level(&[(TIME, 50.0), (TONE, -100.0)]);
    let open = level(&[(TIME, 50.0)]);
    assert!(
        dark < open * 0.01,
        "Tone dark left 8 kHz at {dark} of {open}"
    );
    let input = impulse(24_000, 100);
    let spread = |signal: &[f64], at: usize| -> usize {
        let window = &signal[at - 100..at + 3_000];
        let top = window.iter().fold(0.0_f64, |m, s| m.max(s.abs()));
        window.iter().filter(|s| s.abs() > top * 0.05).count()
    };
    let mut device = built(&[(TIME, 400.0), (TAPS, 2.0), (SMEAR, 100.0)]);
    let (left, _) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!(spread(&left, 9_700) > 50, "the smear did not blur the tap");
    assert!(spread(&left, 19_300) <= 25, "the last tap was smeared");
    // ⚠ Width: alternate taps hard left and right.
    let mut device = built(&[(TIME, 400.0), (TAPS, 4.0), (TAP_WIDTH, 100.0)]);
    let (left, right) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
    let first = (weight(&left, 4_900.0, 6), weight(&right, 4_900.0, 6));
    let second = (weight(&left, 9_700.0, 6), weight(&right, 9_700.0, 6));
    assert!(
        first.0 > 0.6 && first.1.abs() < 1e-9,
        "tap 1 not hard left: {first:?}"
    );
    assert!(
        second.1 > 0.6 && second.0.abs() < 1e-9,
        "tap 2 not hard right: {second:?}"
    );
}

#[test]
fn a_drawn_pattern_places_its_own_taps_and_travels_as_state() {
    let mut device = built(&[(TIME, 400.0)]);
    assert!(device.load_state(
        br#"{"version":1,"taps":[{"at":0.25,"db":-6},{"at":0.6,"db":0},{"at":1.0,"db":-12}]}"#
    ));
    assert_eq!(device.recipe_leaves_out(), Some("delayPattern"));
    let input = impulse(24_000, 100);
    let (left, _) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
    for (fraction, db) in [(0.25, -6.0), (0.6, 0.0), (1.0, -12.0)] {
        let at = 100.0 + 19_200.0 * fraction;
        assert!(
            (moment(&left, at, 20) - at).abs() < 0.01,
            "a drawn tap at {fraction}"
        );
        let heard = weight(&left, at, 20);
        assert!(
            (heard - crate::level::from_db(db)).abs() < 1e-3,
            "at {fraction}: {heard}"
        );
    }
    assert!(!device.load_state(b"{"), "a broken state is refused");
    assert!(device.load_state(br#"{"version":1}"#));
    assert!(
        device.recipe_leaves_out().is_none(),
        "an empty state is the default"
    );
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// TASK-642: the lines, the channels and the routings
// ─────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn mid_side_and_mono_put_the_lines_where_they_say() {
    let silent = vec![0.0; 24_000];
    let input = impulse(24_000, 100);
    // ⚠ Mid/side, the side line at twice the time: a left-only click is half mid and half side.
    let mut device = built(&[(TIME, 100.0), (TIME_OFFSET, 200.0), (CHANNELS_MODE, 1.0)]);
    let (left, right) = run(device.as_mut(), &input, &silent, 120.0, 256, &[]);
    assert!((weight(&left, 4_900.0, 20) - 0.5).abs() < 1e-3);
    assert!((weight(&right, 4_900.0, 20) - 0.5).abs() < 1e-3);
    assert!((weight(&left, 9_700.0, 20) - 0.5).abs() < 1e-3);
    assert!(
        (weight(&right, 9_700.0, 20) + 0.5).abs() < 1e-3,
        "the side comes back inverted"
    );
    // ⚠ Mono: a left-only click on both lines.
    let mut device = built(&[(TIME, 100.0), (CHANNELS_MODE, 2.0)]);
    let (left, right) = run(device.as_mut(), &input, &silent, 120.0, 256, &[]);
    assert!((weight(&left, 4_900.0, 20) - 0.5).abs() < 1e-3);
    assert!((weight(&right, 4_900.0, 20) - 0.5).abs() < 1e-3);
}

#[test]
fn the_routings_send_each_return_where_they_say() {
    let silent = vec![0.0; 48_000];
    let input = impulse(48_000, 100);
    let at = |repeat: f64| 100.0 + 4_800.0 * repeat;
    let render_with = |edits: &[(usize, f64)], left: &[f64], right: &[f64]| {
        let mut device = built(edits);
        run(device.as_mut(), left, right, 120.0, 256, &[])
    };
    // ⚠ Crossed: the left's echo returns on the right.
    let crossed = [(TIME, 100.0), (ROUTING, 1.0), (FEEDBACK, 50.0)];
    let (left, right) = render_with(&crossed, &input, &silent);
    assert!((weight(&left, at(1.0), 20) - 1.0).abs() < 0.05);
    assert!((weight(&right, at(2.0), 20) - 0.5).abs() < 0.05, "crossed");
    assert!(weight(&left, at(2.0), 20).abs() < 0.01);
    // ⚠ Ping-pong from either side: a right-only click starts on that side, at half (mono).
    for (choice, first) in [(5.0, 0_usize), (6.0, 1_usize)] {
        let edits = [(TIME, 100.0), (ROUTING, choice), (FEEDBACK, 50.0)];
        let (left, right) = render_with(&edits, &silent, &input);
        let lanes = [&left, &right];
        assert!(
            (weight(lanes[first], at(1.0), 20) - 0.5).abs() < 0.02,
            "ping {choice}"
        );
        assert!(weight(lanes[1 - first], at(1.0), 20).abs() < 0.01);
        assert!(
            (weight(lanes[1 - first], at(2.0), 20) - 0.25).abs() < 0.02,
            "pong {choice}"
        );
    }
    // ⚠ Mixed Stable: half of each to each — at full feedback a left click returns at half each.
    let stable = [(TIME, 100.0), (ROUTING, 3.0), (FEEDBACK, 100.0)];
    let (left, right) = render_with(&stable, &input, &silent);
    assert!((weight(&left, at(2.0), 20) - 0.5).abs() < 0.05);
    assert!((weight(&right, at(2.0), 20) - 0.5).abs() < 0.05);
    // ⚠ Series: line one into line two, and each to itself.
    let series = [(TIME, 100.0), (ROUTING, 4.0), (FEEDBACK, 50.0)];
    let (left, right) = render_with(&series, &input, &silent);
    assert!((weight(&left, at(2.0), 20) - 0.5).abs() < 0.05);
    assert!((weight(&right, at(2.0), 20) - 0.5).abs() < 0.05);
    // ⚠ Feedback Balance toward line two: line one's repeats are gone.
    let balanced = [(TIME, 100.0), (FEEDBACK, 50.0), (FEEDBACK_BALANCE, 100.0)];
    let (left, right) = render_with(&balanced, &input, &input);
    assert!(weight(&left, at(2.0), 20).abs() < 0.01);
    assert!((weight(&right, at(2.0), 20) - 0.5).abs() < 0.05);
    // ⚠ Polarity: line one inverted.
    let (left, right) = render_with(&[(TIME, 100.0), (POLARITY, 1.0)], &input, &input);
    assert!((weight(&left, at(1.0), 20) + 1.0).abs() < 1e-3);
    assert!((weight(&right, at(1.0), 20) - 1.0).abs() < 1e-3);
}

#[test]
fn feedback_at_and_past_full_is_bounded_by_the_limiter_in_the_loop() {
    // ⛔⛔ **TASK-642's Verify**, for every routing: at 100 % and at the control's 200 % top a loud
    // burst stays finite and under the loop's ceiling for ten seconds — what recirculates goes
    // through `bound_feedback`, whose knee never passes 1.5 — and at 200 % it self-oscillates at
    // a level rather than dying.
    let mut input = sine(330.0, 1.5, 48_000 * 10, GATE_RATE);
    for sample in input.iter_mut().skip(9_600) {
        *sample = 0.0;
    }
    for routing in 0..7 {
        for feedback in [100.0, 200.0] {
            let edits = [
                (TIME, 60.0),
                (ROUTING, source(routing)),
                (FEEDBACK, feedback),
            ];
            let mut device = built(&edits);
            let (left, right) = run(device.as_mut(), &input, &input, 120.0, 480, &[]);
            for lane in [&left, &right] {
                assert!(
                    lane.iter().all(|s| s.is_finite()),
                    "routing {routing} at {feedback}"
                );
                let late = peak(lane, 48_000 * 9, lane.len());
                assert!(
                    late <= 1.5 + 1e-9,
                    "routing {routing} at {feedback} %: {late}"
                );
                if feedback > 100.0 {
                    assert!(
                        late > 0.05,
                        "routing {routing} at {feedback} % died: {late}"
                    );
                }
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// TASK-642: the six filters in the feedback
// ─────────────────────────────────────────────────────────────────────────────────────────────

/// ⛔ **The first echo's level against the input's, in decibels, each side**, at `hz`, with the
/// filters on the echoes and `edits` on top.
fn response(edits: &[(usize, f64)], hz: f64) -> (f64, f64) {
    let mut device = built(&[(TIME, 10.0), (FILTER_PLACE, 0.0)]);
    for (index, value) in edits {
        device.set_param(*index, *value);
    }
    device.settle();
    let input = sine(hz, 0.25, 24_000, GATE_RATE);
    let (left, right) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
    let reference = rms(&input, 12_000, 24_000);
    (
        crate::level::to_db(rms(&left, 12_000, 24_000) / reference),
        crate::level::to_db(rms(&right, 12_000, 24_000) / reference),
    )
}

/// Filter one as `kind` at 1 kHz, with `extra` on top.
fn first_filter(kind: f64, extra: &[(usize, f64)]) -> Vec<(usize, f64)> {
    let mut edits = vec![(filter(0, F_TYPE), kind), (filter(0, F_FREQUENCY), 1_000.0)];
    edits.extend_from_slice(extra);
    edits
}

#[test]
fn each_filter_type_answers_its_own_curve() {
    let lp = first_filter(1.0, &[]);
    assert!(response(&lp, 250.0).0.abs() < 1.0);
    let found = response(&lp, 4_000.0).0;
    assert!(
        (found + 24.0).abs() < 3.0,
        "a low-pass two octaves up: {found}"
    );
    let hp = first_filter(2.0, &[]);
    assert!(response(&hp, 4_000.0).0.abs() < 1.0);
    assert!((response(&hp, 250.0).0 + 24.0).abs() < 3.0);
    let bp = first_filter(3.0, &[(filter(0, F_Q), 2.0)]);
    assert!(response(&bp, 1_000.0).0.abs() < 1.0);
    assert!(response(&bp, 4_000.0).0 < -10.0);
    let bell = first_filter(4.0, &[(filter(0, F_GAIN), 12.0), (filter(0, F_Q), 1.0)]);
    assert!((response(&bell, 1_000.0).0 - 12.0).abs() < 0.5);
    let low_shelf = first_filter(5.0, &[(filter(0, F_GAIN), 12.0)]);
    assert!((response(&low_shelf, 100.0).0 - 12.0).abs() < 1.0);
    let high_shelf = first_filter(6.0, &[(filter(0, F_GAIN), 12.0)]);
    assert!((response(&high_shelf, 10_000.0).0 - 12.0).abs() < 1.5);
    let notch = first_filter(7.0, &[(filter(0, F_Q), 2.0)]);
    assert!(response(&notch, 1_000.0).0 < -20.0);
    // ⚠ The slopes: 6, 12 and 24 dB an octave, two octaves up.
    for (slope, expected) in [(0.0, -12.3), (1.0, -24.1), (2.0, -48.0)] {
        let found = response(&first_filter(1.0, &[(filter(0, F_SLOPE), slope)]), 4_000.0).0;
        assert!(
            (found - expected).abs() < 4.0,
            "slope {slope}: {found} for {expected}"
        );
    }
}

#[test]
fn a_filters_stereo_parts_its_left_and_right_centres() {
    // ⛔ +12 semitones: the left centre half an octave down, the right half an octave up.
    let edits = first_filter(3.0, &[(filter(0, F_Q), 4.0), (filter(0, F_PAN), 12.0)]);
    let (low_left, low_right) = response(&edits, 707.0);
    let (high_left, high_right) = response(&edits, 1_414.0);
    assert!(
        low_left > high_left + 6.0,
        "the left is not lower: {low_left} vs {high_left}"
    );
    assert!(
        high_right > low_right + 6.0,
        "the right is not higher: {high_right} vs {low_right}"
    );
}

#[test]
fn the_filters_run_in_series_in_parallel_or_one_line_each() {
    let with = |routing: f64, hz: f64| {
        let edits = [
            (filter(0, F_TYPE), 1.0),
            (filter(0, F_FREQUENCY), 500.0),
            (filter(1, F_TYPE), 2.0),
            (filter(1, F_FREQUENCY), 500.0),
            (FILTER_ROUTING, routing),
        ];
        response(&edits, hz)
    };
    // ⚠ Series: a low-pass then a high-pass at one corner — both ends down.
    assert!(with(0.0, 4_000.0).0 < -15.0 && with(0.0, 60.0).0 < -15.0);
    // ⚠ Parallel: the two averaged — each end at about half.
    assert!((with(1.0, 4_000.0).0 + 6.0).abs() < 1.5);
    assert!((with(1.0, 60.0).0 + 6.0).abs() < 1.5);
    // ⚠ Per channel: the low-pass (filter one) on the left only, the high-pass on the right.
    let (left, right) = with(2.0, 4_000.0);
    assert!(
        left < -15.0 && right.abs() < 1.0,
        "per channel: {left} and {right}"
    );
}

/// A noise burst's echo through filter one as `style` at Q 40, Oscillation Mute at `mute`.
fn ring(style: f64, mute: f64) -> Vec<f64> {
    let mut burst = noise(96_000, 0.5, 4);
    for sample in burst.iter_mut().skip(480) {
        *sample = 0.0;
    }
    let mut device = built(&[
        (TIME, 10.0),
        (FILTER_PLACE, 0.0),
        (filter(0, F_TYPE), 1.0),
        (filter(0, F_STYLE), style),
        (filter(0, F_FREQUENCY), 1_000.0),
        (filter(0, F_Q), 40.0),
        (OSCILLATION_MUTE, mute),
    ]);
    let (left, _) = run(device.as_mut(), &burst, &burst, 120.0, 256, &[]);
    assert!(
        left.iter().all(|s| s.is_finite() && s.abs() < 10.0),
        "style {style}"
    );
    left
}

#[test]
fn a_resonant_style_self_oscillates_bounded_and_oscillation_mute_stops_it() {
    // ⚠ Biting, pushed past its damping: it rings on at its own frequency, a second later.
    let held = ring(7.0, 0.0);
    let late = rms(&held, 72_000, 96_000);
    assert!(late > 0.01, "no self-oscillation: {late}");
    let pitch = frequency(&held, 72_000, 96_000);
    assert!((pitch - 1_000.0).abs() < 150.0, "it rang at {pitch} Hz");
    // ⚠ Oscillation Mute: a quarter second of quiet and it is let die.
    assert!(rms(&ring(7.0, 1.0), 72_000, 96_000) < 1e-3);
    // ⚠ The clean style at the same Q decays by itself.
    assert!(rms(&ring(0.0, 0.0), 72_000, 96_000) < 1e-4);
}

#[test]
fn every_filter_style_is_its_own() {
    let input: Vec<f64> = (0..24_000)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let t = n as f64 / GATE_RATE;
            0.8f64.mul_add(
                (core::f64::consts::TAU * 300.0 * t).sin(),
                0.3 * (core::f64::consts::TAU * 1_100.0 * t).sin(),
            )
        })
        .collect();
    let heard: Vec<Vec<f64>> = (0..11)
        .map(|style| {
            let mut device = built(&[
                (TIME, 10.0),
                (FILTER_PLACE, 0.0),
                (filter(0, F_TYPE), 1.0),
                (filter(0, F_STYLE), f64::from(style)),
                (filter(0, F_FREQUENCY), 1_000.0),
                (filter(0, F_Q), 8.0),
            ]);
            run(device.as_mut(), &input, &input, 120.0, 256, &[]).0
        })
        .collect();
    for (style, a) in heard.iter().enumerate() {
        for (other, b) in heard.iter().enumerate().skip(style + 1) {
            let apart: Vec<f64> = a.iter().zip(b).map(|(x, y)| x - y).collect();
            let difference = rms(&apart, 12_000, 24_000);
            assert!(
                difference > 1e-3,
                "styles {style} and {other} are one: {difference}"
            );
        }
    }
}

#[test]
fn filters_on_the_feedback_only_leave_the_first_echo_clean() {
    let input = {
        let mut signal = sine(8_000.0, 0.5, 48_000, GATE_RATE);
        for sample in signal.iter_mut().skip(2_400) {
            *sample = 0.0;
        }
        signal
    };
    let echoes = |place: f64| {
        let mut device = built(&[
            (TIME, 100.0),
            (FEEDBACK, 100.0),
            (FILTER_PLACE, place),
            (filter(0, F_TYPE), 1.0),
            (filter(0, F_FREQUENCY), 500.0),
        ]);
        let (left, _) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
        (rms(&left, 5_000, 7_000), rms(&left, 9_800, 11_800))
    };
    let (first, second) = echoes(1.0);
    assert!(
        first > 0.3 && second < 0.02,
        "feedback only: {first} then {second}"
    );
    let (first, _) = echoes(0.0);
    assert!(
        first < 0.02,
        "on the echoes the first was not filtered: {first}"
    );
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// TASK-642: the effects and the levels
// ─────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn drive_lo_fi_and_dynamics_do_what_they_say() {
    let loud = sine(220.0, 0.8, 24_000, GATE_RATE);
    let echo_peak = |edits: &[(usize, f64)], input: &[f64]| {
        let mut device = built(edits);
        let (left, _) = run(device.as_mut(), input, input, 120.0, 256, &[]);
        peak(&left, 12_000, 24_000)
    };
    // ⚠ Drive at 24 dB: the line's input bent toward a sixteenth.
    assert!(echo_peak(&[(TIME, 50.0), (DRIVE, 24.0)], &loud) < 0.1);
    // ⚠ Dynamics up: pumped hard; down: a quiet input gated away.
    assert!(echo_peak(&[(TIME, 50.0), (DYNAMICS, 100.0)], &loud) < 0.1);
    let quiet = sine(220.0, 0.003, 24_000, GATE_RATE);
    let gated = echo_peak(&[(TIME, 50.0), (DYNAMICS, -100.0)], &quiet);
    assert!(gated < 0.003 * 0.05, "the gate let {gated} through");
    // ⚠ Lo-fi at full: four bits (steps of an eighth) held for sixteen samples.
    let slow = sine(50.0, 0.5, 24_000, GATE_RATE);
    let mut device = built(&[(TIME, 50.0), (FILTER_PLACE, 0.0), (LO_FI, 100.0)]);
    let (left, _) = run(device.as_mut(), &slow, &slow, 120.0, 256, &[]);
    let window = &left[12_000..14_000];
    let stepped = |s: &f64| ((s / 0.125).round() * 0.125 - s).abs() < 1e-9;
    assert!(window.iter().all(stepped), "not stepped to an eighth");
    let changes = window
        .windows(2)
        .filter(|pair| (pair[0] - pair[1]).abs() > 1e-9)
        .count();
    assert!(
        changes <= 2_000 / 16 + 1,
        "held for {changes} changes in 2 000 samples"
    );
}

#[test]
fn the_pitch_shifts_each_repeat_further_in_the_loop_and_once_after_it() {
    let input = {
        let mut signal = sine(440.0, 0.5, 144_000, GATE_RATE);
        for sample in signal.iter_mut().skip(19_200) {
            *sample = 0.0;
        }
        signal
    };
    let pitches = |place: f64, mirror: f64| {
        let mut device = built(&[
            (TIME, 600.0),
            (FEEDBACK, 100.0),
            (PITCH, 12.0),
            (PITCH_PLACE, place),
            (MIRROR, mirror),
        ]);
        let (left, right) = run(device.as_mut(), &input, &input, 120.0, 512, &[]);
        // ⚠ The strongest partial, not the crossings: a grain shifter's crossfades move a
        // crossing count, never where the energy is.
        let at = |lane: &[f64], repeat: usize| {
            let window = &lane[28_800 * repeat + 4_000..28_800 * repeat + 16_000];
            (100..2_000)
                .map(|step| f64::from(step) * 1.0)
                .map(|hz| (hz, crate::testing::magnitude_at(window, hz, GATE_RATE)))
                .fold(
                    (0.0, 0.0),
                    |best, (hz, level)| if level > best.1 { (hz, level) } else { best },
                )
                .0
        };
        ((at(&left, 1), at(&left, 2)), at(&right, 1))
    };
    // ⚠ Within 25 Hz a pass: the ONE shifter's two taps slip up to half a cycle at each
    // crossfade (a half grain), which moves a pure tone's strongest partial by as much — its own
    // sound — and a second pass shifts the first's slip again (4 % at most).
    let near = |found: f64, hz: f64| (found - hz).abs() < 25.0_f64.max(0.04 * hz);
    let ((first, second), _) = pitches(0.0, 0.0);
    assert!(near(first, 880.0), "in the loop, the first at {first}");
    assert!(near(second, 1_760.0), "in the loop, the second at {second}");
    let ((first, second), _) = pitches(1.0, 0.0);
    assert!(
        near(first, 880.0) && near(second, 880.0),
        "after: {first} then {second}"
    );
    let (_, mirrored) = pitches(1.0, 1.0);
    assert!(near(mirrored, 220.0), "the mirror at {mirrored}");
}

#[test]
fn width_balance_input_and_output_set_the_levels() {
    let input = impulse(24_000, 100);
    let silent = vec![0.0; 24_000];
    let mut device = built(&[(TIME, 100.0), (WIDTH, 0.0)]);
    let (left, right) = run(device.as_mut(), &input, &silent, 120.0, 256, &[]);
    assert!((weight(&left, 4_900.0, 20) - weight(&right, 4_900.0, 20)).abs() < 1e-12);
    let mut device = built(&[(TIME, 100.0), (BALANCE, -100.0)]);
    let (left, right) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!(weight(&right, 4_900.0, 20).abs() < 1e-12 && weight(&left, 4_900.0, 20) > 0.99);
    // ⚠ Input: the echoes only, the dry untouched at half mix.
    let mut device = built(&[(TIME, 100.0), (INPUT, -12.0), (MIX, 50.0)]);
    let (left, _) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!((left[100] - 0.5).abs() < 1e-12);
    let echo = weight(&left, 4_900.0, 20);
    assert!(
        (echo - 0.5 * crate::level::from_db(-12.0)).abs() < 1e-6,
        "{echo}"
    );
    // ⚠ Input Pan hard left: the right input never reaches its line.
    let mut device = built(&[(TIME, 100.0), (INPUT_PAN, -100.0)]);
    let (_, right) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!(weight(&right, 4_900.0, 20).abs() < 1e-12);
    // ⚠ Output: the whole output, dry and wet.
    let mut device = built(&[(TIME, 100.0), (OUTPUT, -6.0), (MIX, 50.0)]);
    let (left, _) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!((left[100] - 0.5 * crate::level::from_db(-6.0)).abs() < 1e-12);
}

#[test]
fn a_frozen_line_holds_for_good_and_takes_nothing_new() {
    // ⛔ An upgrade on purpose (the owner, 2026-11-14): Freeze used to send the read back
    // through the cuts every pass, so a frozen loop darkened and faded; it now goes round
    // exactly, a whole sample a period, and nothing new comes in.
    let mut device = built(&[(TIME, 250.0), (FEEDBACK, 50.0)]);
    let primed = noise(24_000, 0.4, 7);
    let _ = run(device.as_mut(), &primed, &primed, 120.0, 256, &[]);
    device.set_param(FREEZE, 1.0);
    let arriving = sine(3_000.0, 0.8, 48_000 * 10, GATE_RATE);
    let (left, _) = run(device.as_mut(), &arriving, &arriving, 120.0, 256, &[]);
    let early = rms(&left, 24_000, 48_000);
    let late = rms(&left, 48_000 * 9, 48_000 * 10);
    assert!(early > 0.05, "nothing held");
    assert!(
        (late / early - 1.0).abs() < 0.005,
        "the frozen loop moved from {early} to {late}"
    );
    assert!(crate::testing::magnitude_at(&left[48_000 * 9..], 3_000.0, GATE_RATE) < 0.01);
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// TASK-642: modulation sources dragged onto any knob
// ─────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_macro_slot_moves_its_knob_and_another_slot_can_move_the_slot() {
    let input = impulse(48_000, 100);
    let second_echo = |edits: &[(usize, f64)]| {
        let mut device = built(edits);
        let (left, _) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
        weight(&left, 9_700.0, 20)
    };
    let routed = [
        (TIME, 100.0),
        (LAYOUT.macro_control(0, K_VALUE), 100.0),
        (LAYOUT.slot(0, S_SOURCE), source(FIRST_MACRO)),
        (LAYOUT.slot(0, S_TARGET), target_of(FEEDBACK)),
        (LAYOUT.slot(0, S_AMOUNT), 25.0),
    ];
    assert!(
        second_echo(&[(TIME, 100.0)]).abs() < 1e-9,
        "no feedback, no second echo"
    );
    // ⚠ A quarter of the Feedback's travel up from zero: 50 % — the second echo exactly as the
    // knob set there by hand gives it.
    let moved = second_echo(&routed);
    let by_hand = second_echo(&[(TIME, 100.0), (FEEDBACK, 50.0)]);
    assert!(by_hand > 0.4, "the reference has no repeat: {by_hand}");
    assert!(
        (moved - by_hand).abs() < 1e-9,
        "the macro moved the feedback to {moved}, not {by_hand}"
    );
    // ⚠ Slot two, Macro 2 at full, aimed at slot one's amount at −25 %: slot one adds nothing.
    let mut cancelled = routed.to_vec();
    cancelled.extend_from_slice(&[
        (LAYOUT.macro_control(1, K_VALUE), 100.0),
        (LAYOUT.slot(1, S_SOURCE), source(FIRST_MACRO + 1)),
        (
            LAYOUT.slot(1, S_TARGET),
            source(registry::DELAY_TARGETS.len() - mod_matrix::SLOTS),
        ),
        (LAYOUT.slot(1, S_AMOUNT), -25.0),
    ]);
    assert!(
        second_echo(&cancelled).abs() < 1e-6,
        "the slot on the slot did not cancel it"
    );
}

#[test]
fn an_lfo_on_the_time_is_a_vibrato() {
    let input = sine(1_000.0, 0.4, 96_000, GATE_RATE);
    let mut device = built(&[
        (TIME, 50.0),
        (LAYOUT.lfo(0, L_RATE), 3.0),
        (LAYOUT.lfo(0, L_SMOOTH), 100.0),
        (LAYOUT.slot(0, S_SOURCE), source(FIRST_LFO)),
        (LAYOUT.slot(0, S_TARGET), target_of(TIME)),
        (LAYOUT.slot(0, S_AMOUNT), 5.0),
    ]);
    let (left, _) = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
    let pitches: Vec<f64> = (24_000..96_000)
        .step_by(2_400)
        .map(|at| frequency(&left, at, at + 2_400))
        .collect();
    let low = pitches.iter().copied().fold(f64::INFINITY, f64::min);
    let high = pitches.iter().copied().fold(0.0_f64, f64::max);
    assert!(
        high - low > 10.0,
        "the LFO did not move the pitch: {low}..{high}"
    );
    assert!(left.iter().all(|s| s.is_finite()));
}

#[test]
fn an_envelope_from_midi_notes_and_a_follower_from_the_input_move_their_knobs() {
    // ⛔ Today's graph gives notes only to instruments: proved with notes placed in the block.
    let input = sine(500.0, 0.5, 48_000, GATE_RATE);
    let mut device = built(&[
        (TIME, 20.0),
        (LAYOUT.envelope(0, E_TRIGGER), 2.0),
        (LAYOUT.envelope(0, E_ATTACK), 1.0),
        (LAYOUT.envelope(0, E_DECAY), 1.0),
        (LAYOUT.envelope(0, E_SUSTAIN), 100.0),
        (LAYOUT.envelope(0, E_RELEASE), 1.0),
        (LAYOUT.slot(0, S_SOURCE), source(FIRST_ENVELOPE)),
        (LAYOUT.slot(0, S_TARGET), target_of(INPUT)),
        (LAYOUT.slot(0, S_AMOUNT), -50.0),
    ]);
    let notes = [(24_000, NoteMessage::on(60, 1.0))];
    let (left, _) = run(device.as_mut(), &input, &input, 120.0, 256, &notes);
    let before = rms(&left, 12_000, 23_000);
    let after = rms(&left, 30_000, 48_000);
    // ⚠ Half the Input's travel down: −36 dB once the note's envelope is up.
    assert!(before > 0.3, "before the note: {before}");
    assert!(
        after < before * 0.03,
        "the note's envelope did not pull the input: {after}"
    );
    // ⚠ A follower on the input reads it (−6 dBFS: nine-tenths of its sixty-decibel scale) and
    // falls back to nothing in silence; aimed at the feedback, a loud input brings repeats.
    let spec = registry::find("delay").expect("in the roster");
    let mut delay = Delay::new(spec);
    delay.prepare(GATE_RATE, 512);
    for (index, value) in [
        (LAYOUT.slot(0, S_SOURCE), source(FIRST_FOLLOWER)),
        (LAYOUT.slot(0, S_TARGET), target_of(FEEDBACK)),
        (LAYOUT.slot(0, S_AMOUNT), 50.0),
        (MIX, 100.0),
    ] {
        delay.set_param(index, value);
    }
    let loud = vec![0.5; 9_600];
    let _ = run(&mut delay, &loud, &loud, 120.0, 256, &[]);
    let heard = delay.modulation.values[FIRST_FOLLOWER];
    let expected = (60.0 + crate::level::to_db(0.5)) / 60.0;
    assert!(
        (heard - expected).abs() < 0.02,
        "the follower read {heard}, not {expected}"
    );
    let quiet = vec![0.0; 96_000];
    let _ = run(&mut delay, &quiet, &quiet, 120.0, 256, &[]);
    assert!(
        delay.modulation.values[FIRST_FOLLOWER] < 0.05,
        "it did not fall back"
    );
}

#[test]
fn drawn_lfo_steps_travel_as_state() {
    let spec = registry::find("delay").expect("in the roster");
    let mut device = Delay::new(spec);
    device.prepare(GATE_RATE, 512);
    assert!(device
        .load_state(br#"{"version":1,"lfoSteps":[[{"value":1},{"value":-1,"random":true}]]}"#));
    assert!((device.modulation.steps[0][0].value - 1.0).abs() < 1e-15);
    assert!(device.modulation.steps[0][1].random);
    assert_eq!(device.recipe_leaves_out(), Some("delayPattern"));
}

#[test]
#[ignore = "a measurement, run by hand: the echoes' cost at their heaviest"]
fn measure_the_echoes_at_their_heaviest() {
    let input = noise(48_000 * 4, 0.3, 3);
    let time = |type_id: &str, edits: &[(&str, f64)]| {
        let spec = registry::find(type_id).expect("in the roster");
        let mut device = registry::build(type_id, GATE_RATE, 256).expect("built");
        for (id, value) in edits {
            device.set_param(spec.index_of(id).expect("a control"), *value);
        }
        device.settle();
        let started = std::time::Instant::now();
        let _ = run(device.as_mut(), &input, &input, 120.0, 256, &[]);
        let seconds = started.elapsed().as_secs_f64();
        eprintln!(
            "{type_id} {edits:?}: {:.1} % of a core",
            seconds / 4.0 * 100.0
        );
    };
    time("delay", &[]);
    time(
        "delay",
        &[
            ("taps", 64.0),
            ("smear", 50.0),
            ("tone", 30.0),
            ("chop", 50.0),
            ("filter1_type", 1.0),
            ("filter1_style", 9.0),
            ("filter2_type", 2.0),
            ("filter2_slope", 2.0),
            ("filter3_type", 3.0),
            ("filter4_type", 4.0),
            ("filter5_type", 5.0),
            ("filter6_type", 7.0),
            ("pitch", 7.0),
            ("lo_fi", 30.0),
            ("drive", 6.0),
            ("dynamics", 40.0),
            ("diffusion", 50.0),
            ("mod1_source", 1.0),
            ("mod1_amount", 10.0),
            ("mod2_source", 2.0),
            ("mod2_target", 14.0),
            ("mod2_amount", 20.0),
        ],
    );
    time("tape_echo", &[]);
    time(
        "tape_echo",
        &[
            ("mode", 3.0),
            ("repeats", 16.0),
            ("style", 1.0),
            ("wobble", 50.0),
            ("diffusion", 50.0),
        ],
    );
    time(
        "tape_echo",
        &[
            ("mode", 1.0),
            ("style", 43.0),
            ("heads", 3.0),
            ("wobble", 50.0),
        ],
    );
}
