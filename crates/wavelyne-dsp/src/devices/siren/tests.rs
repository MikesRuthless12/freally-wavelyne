//! ⛔ Wavelyne Siren's tests — each behaviour TASK-461 names, read off the engine it plays.

use super::state::{SirenDestination, SirenSlot, SirenSource, SirenState, SirenStep};
use super::*;
use crate::device::{Context, Expression, NoteMessage, TimedNote, CHANNELS};
use crate::registry;

const RATE: f64 = 48_000.0;

/// A siren built with `set` (by id) over its defaults, settled.
fn siren(set: &[(&str, f64)]) -> Siren {
    let spec = registry::find("siren").expect("on the roster");
    let mut device = Siren::new(spec);
    for (id, value) in set {
        let at = spec
            .index_of(id)
            .unwrap_or_else(|| panic!("no control {id}"));
        device.set_param(at, *value);
    }
    device.settle();
    device
}

/// What a test plays: messages at absolute frames.
type Script = [(usize, NoteMessage)];

/// ⛔ **Render `frames` in blocks of `block`**, the transport rolling at 120 BPM from `from_beat`
/// with its playhead advancing as the engine's does (whole ticks), and `probe` called once a block
/// with the device and the frame the block ended on.
fn play(
    device: &mut Siren,
    script: &Script,
    frames: usize,
    block: usize,
    rolling: bool,
    from_beat: f64,
    mut probe: impl FnMut(&Siren, usize),
) -> Vec<f64> {
    let mut out = Vec::with_capacity(frames);
    let mut scratch = vec![0.0; block * CHANNELS];
    let mut notes: Vec<TimedNote> = Vec::new();
    let mut at = 0;
    while at < frames {
        let take = block.min(frames - at);
        notes.clear();
        for (frame, message) in script {
            if *frame >= at && *frame < at + take {
                notes.push(TimedNote {
                    frame: u32::try_from(*frame - at).expect("small"),
                    message: *message,
                });
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let beat = from_beat + at as f64 * 2.0 / RATE;
        let context = Context {
            sample_rate: RATE,
            tempo_bpm: 120.0,
            rolling,
            ppq: 960,
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            playhead_ticks: (beat * 960.0).floor() as u64,
            seed: 11,
            ..Context::default()
        };
        scratch.fill(0.0);
        {
            let (head, rest) = scratch.split_at_mut(block);
            let mut frame = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &notes,
                context,
            };
            device.process(&mut frame);
        }
        out.extend_from_slice(&scratch[..take]);
        at += take;
        probe(device, at);
    }
    out
}

/// The first voice's pitch now, as a MIDI note, read off its oscillator's step.
fn pitch_of(device: &Siren, voice: usize) -> f64 {
    let factor = FACTORS[device.factor_index()];
    #[allow(clippy::cast_precision_loss)]
    let hz = device.engine.voices[voice].last_step * RATE * factor as f64;
    69.0 + 12.0 * (hz / 440.0).log2()
}

fn on(note: u8) -> NoteMessage {
    NoteMessage::on(note, 0.8)
}

fn off(note: u8) -> NoteMessage {
    NoteMessage::off(note)
}

/// A plain electronic siren: no rotor, at 1×, so a pitch read is the pitch asked for.
fn plain(kind: f64, extra: &[(&str, f64)]) -> Siren {
    let mut set = vec![
        ("type", kind),
        ("rotor", 0.0),
        ("oversampling", 0.0),
        ("glide", 0.0),
    ];
    set.extend_from_slice(extra);
    siren(&set)
}

/// The pitch at each of `times` seconds, a note held from the top.
fn pitches_at(device: &mut Siren, note: u8, times: &[f64]) -> Vec<f64> {
    let mut found = vec![f64::NAN; times.len()];
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (times.iter().fold(0.0_f64, |a, b| a.max(*b)) * RATE) as usize + 2;
    let script = [(0, on(note))];
    play(device, &script, frames, 1, false, 0.0, |siren, at| {
        for (slot, time) in found.iter_mut().zip(times) {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            if at == (time * RATE) as usize {
                *slot = pitch_of(siren, 0);
            }
        }
    });
    found
}

#[test]
fn the_indices_name_the_controls_the_registry_has() {
    let spec = registry::find("siren").expect("on the roster");
    assert_eq!(spec.params.len(), controls::COUNT);
    for (id, index) in [
        ("type", controls::TYPE),
        ("shape", controls::SHAPE),
        ("range", controls::RANGE),
        ("rate", controls::RATE),
        ("rotor", controls::ROTOR),
        ("spin_down", controls::SPIN_DOWN),
        ("mode", controls::MODE),
        ("glide", controls::GLIDE),
        ("glide_mode", controls::GLIDE_MODE),
        ("lfo_shape", controls::LFO_SHAPE),
        ("sync", controls::SYNC),
        ("interval", controls::INTERVAL),
        ("pitch_env", controls::PITCH_ENV),
        ("pitch_env_time", controls::PITCH_ENV_TIME),
        ("attack", controls::ATTACK),
        ("decay", controls::DECAY),
        ("sustain", controls::SUSTAIN),
        ("release", controls::RELEASE),
        ("env2_attack", controls::ENV2_ATTACK),
        ("env2_decay", controls::ENV2_DECAY),
        ("env2_sustain", controls::ENV2_SUSTAIN),
        ("env2_release", controls::ENV2_RELEASE),
        ("lfo2_rate", controls::LFO2_RATE),
        ("lfo2_shape", controls::LFO2_SHAPE),
        ("lfo3_rate", controls::LFO3_RATE),
        ("lfo3_shape", controls::LFO3_SHAPE),
        ("mod_seq_rate", controls::MOD_SEQ_RATE),
        ("pattern", controls::PATTERN),
        ("steps", controls::STEPS),
        ("pattern_rate", controls::PATTERN_RATE),
        ("swing", controls::SWING),
        ("tone", controls::TONE),
        ("velocity", controls::VELOCITY),
        ("oversampling", controls::OVERSAMPLING),
        ("level", controls::LEVEL),
    ] {
        assert_eq!(spec.index_of(id), Some(index), "{id}");
    }
    let rotor = &spec.params[controls::ROTOR];
    assert_eq!(rotor.choices.len(), 13, "Off and the twelve rotors");
}

/// ⛔⛔ **The four sirens, each its own pitch path** — Police Wail a triangle, Two-Tone two
/// pitches, Air-Raid a rise, a plateau and a fall, Dub the LFO shape chosen.
#[test]
fn the_four_sirens_move_their_pitch_four_ways() {
    let near = |got: f64, want: f64, what: &str| {
        assert!((got - want).abs() < 0.05, "{what}: {got:.3}, not {want}");
    };
    let wail = pitches_at(
        &mut plain(0.0, &[("rate", 1.0), ("range", 12.0)]),
        60,
        &[0.25, 0.5, 0.75],
    );
    near(wail[0], 66.0, "the wail a quarter in");
    near(wail[1], 72.0, "the wail at its top");
    near(wail[2], 66.0, "the wail on its way down");
    let two = pitches_at(
        &mut plain(2.0, &[("rate", 1.0), ("interval", 5.0)]),
        60,
        &[0.1, 0.6],
    );
    near(two[0], 65.0, "the high tone");
    near(two[1], 60.0, "the low tone");
    let raid = pitches_at(
        &mut plain(1.0, &[("rate", 0.5), ("range", 12.0)]),
        60,
        &[0.4, 1.0, 1.6],
    );
    near(raid[0], 66.0, "the raid rising");
    near(raid[1], 72.0, "the raid's plateau");
    near(raid[2], 66.0, "the raid falling");
    let dub = pitches_at(
        &mut plain(3.0, &[("rate", 2.0), ("range", 7.0), ("lfo_shape", 2.0)]),
        60,
        &[0.125],
    );
    near(dub[0], 61.75, "the dub saw a quarter in");
}

/// ⛔ **The LFO from 0.01 Hz to 40 Hz**: the wail turns that many times a second.
#[test]
fn the_sweep_runs_from_a_hundredth_of_a_hertz_to_forty() {
    let mut fast = plain(0.0, &[("rate", 40.0), ("range", 12.0)]);
    let mut tops = 0;
    let mut last = (0.0, 0.0);
    play(
        &mut fast,
        &[(0, on(60))],
        48_000,
        1,
        false,
        0.0,
        |siren, _| {
            let now = pitch_of(siren, 0);
            if last.1 > last.0 && last.1 > now {
                tops += 1;
            }
            last = (last.1, now);
        },
    );
    assert!((39..=41).contains(&tops), "forty hertz turned {tops} times");
    let mut slow = plain(0.0, &[("rate", 0.01), ("range", 12.0)]);
    play(
        &mut slow,
        &[(0, on(60))],
        480_000,
        512,
        false,
        0.0,
        |_, _| {},
    );
    let phase = slow.engine.voices[0].sweep.phase;
    assert!(
        (phase - 0.1).abs() < 1e-3,
        "a hundredth of a hertz moved {phase} in 10 s"
    );
}

/// ⛔ **The pitch envelope's time is its time constant** (FR-003: within 2 %).
#[test]
fn the_pitch_envelope_takes_the_time_it_says() {
    for time in [5.0, 100.0, 2_000.0] {
        let mut device = plain(
            0.0,
            &[
                ("range", 0.0),
                ("pitch_env", 12.0),
                ("pitch_env_time", time),
            ],
        );
        let at = pitches_at(&mut device, 60, &[time / 1_000.0]);
        let offset = at[0] - 60.0;
        let want = 12.0 * (-1.0_f64).exp();
        assert!(
            (offset - want).abs() < want * 0.02,
            "{time} ms: {offset:.3} st, not {want:.3}"
        );
    }
}

/// ⛔ **Glide, constant-time and constant-rate** (FR-011: within 2 %).
#[test]
fn glide_takes_its_time_or_keeps_its_rate() {
    let arrive = |mode: f64, from: u8, to: u8| -> f64 {
        let mut device = plain(
            0.0,
            &[("range", 0.0), ("glide", 200.0), ("glide_mode", mode)],
        );
        let script = [(0, on(from)), (4_800, on(to))];
        let mut reached = None;
        play(&mut device, &script, 96_000, 1, false, 0.0, |siren, at| {
            if reached.is_none() && at > 4_800 && (pitch_of(siren, 0) - f64::from(to)).abs() < 1e-6
            {
                reached = Some(at - 4_801);
            }
        });
        #[allow(clippy::cast_precision_loss)]
        let seconds = reached.expect("it arrived") as f64 / RATE;
        seconds
    };
    let time = arrive(0.0, 60, 72);
    assert!(
        (time - 0.2).abs() < 0.2 * 0.02,
        "an octave in Time took {time:.4} s"
    );
    let wide = arrive(0.0, 48, 84);
    assert!(
        (wide - 0.2).abs() < 0.2 * 0.02,
        "three octaves in Time took {wide:.4} s"
    );
    let rate = arrive(1.0, 60, 84);
    assert!(
        (rate - 0.4).abs() < 0.4 * 0.02,
        "two octaves at a 200 ms octave took {rate:.4} s"
    );
}

/// ⛔⛔ **The rotor's inertia, heard**: struck, the pitch lags its motor; let go, it falls through
/// the rotor's drag along its closed form.
#[test]
fn a_key_let_go_falls_through_the_rotor() {
    let mut device = siren(&[
        ("type", 0.0),
        ("range", 0.0),
        ("rotor", 1.0),
        ("spin_down", 1.0),
        ("release", 10_000.0),
        ("oversampling", 0.0),
    ]);
    let script = [(0, on(69)), (96_000, off(69))];
    let mut early = 0.0;
    let mut held = 0.0;
    let mut after = Vec::new();
    play(
        &mut device,
        &script,
        96_000 + 48_000,
        1,
        false,
        0.0,
        |siren, at| {
            let speed = siren.engine.voices[0].rotor.speed;
            if at == 2_400 {
                early = speed;
            }
            if at == 96_000 {
                held = speed;
            }
            if at > 96_000 && at % 4_800 == 0 {
                after.push((at - 96_000, speed));
            }
        },
    );
    assert!(early < 0.5, "50 ms in, the rotor was already at {early}");
    assert!(
        (held - 1.0).abs() < 0.01,
        "held two seconds, the rotor turned at {held}"
    );
    let model = &ROTOR_MODELS[0];
    let b = 1.0;
    let c = model.drag * b;
    for (frames, speed) in after {
        #[allow(clippy::cast_precision_loss)]
        let t = frames as f64 / RATE;
        let fall = (-b * t).exp();
        let want = b * held * fall / (b + c * held * (1.0 - fall));
        assert!(
            (speed - want).abs() < want * 0.005,
            "{t:.2} s after: {speed:.4}, not {want:.4}"
        );
    }
}

/// ⛔ **Mono: the last key wins, and the one under it comes back.**
#[test]
fn mono_plays_the_last_key_and_falls_back() {
    let mut device = plain(0.0, &[("range", 0.0), ("mode", 0.0)]);
    let script = [
        (0, on(60)),
        (4_800, on(64)),
        (9_600, off(64)),
        (14_400, off(60)),
    ];
    let mut seen = Vec::new();
    play(&mut device, &script, 19_200, 1, false, 0.0, |siren, at| {
        if at % 4_800 == 2_400 {
            seen.push((pitch_of(siren, 0), siren.engine.voices[0].held));
        }
    });
    assert!((seen[0].0 - 60.0).abs() < 1e-6 && (seen[1].0 - 64.0).abs() < 1e-6);
    assert!(
        (seen[2].0 - 60.0).abs() < 1e-6,
        "the held key did not come back"
    );
    assert!(!seen[3].1, "the last key up did not let go");
    assert!(device.engine.voices.iter().skip(1).all(|voice| !voice.on));
}

/// ⛔ **Legato does not strike again under a held key; Mono does.**
#[test]
fn legato_glides_without_a_strike_and_mono_strikes() {
    let peak_after_second = |mode: f64| {
        let mut device = plain(
            0.0,
            &[
                ("range", 0.0),
                ("mode", mode),
                ("sustain", 50.0),
                ("decay", 20.0),
            ],
        );
        let script = [(0, on(60)), (9_600, on(64))];
        let mut peak = 0.0_f64;
        play(&mut device, &script, 14_400, 1, false, 0.0, |siren, at| {
            if at > 9_600 {
                peak = peak.max(siren.engine.voices[0].amp.level);
            }
        });
        peak
    };
    let legato = peak_after_second(1.0);
    let mono = peak_after_second(0.0);
    assert!(legato < 0.52, "Legato struck the second key ({legato})");
    assert!(mono > 0.98, "Mono did not strike the second key ({mono})");
}

/// ⛔ **Poly 8: eight voices, and the ninth takes the oldest.**
#[test]
fn poly_plays_eight_and_steals_the_oldest() {
    let mut device = plain(0.0, &[("range", 0.0), ("mode", 2.0)]);
    let mut script: Vec<(usize, NoteMessage)> = (0..9_u8)
        .map(|n| (usize::from(n) * 100, on(48 + n)))
        .collect();
    script.push((2_000, off(50)));
    script.push((2_100, on(70)));
    play(&mut device, &script, 3_000, 64, false, 0.0, |_, _| {});
    let notes: Vec<u8> = device
        .engine
        .voices
        .iter()
        .filter(|voice| voice.held)
        .map(|voice| voice.note)
        .collect();
    assert_eq!(notes.len(), 8);
    assert!(!notes.contains(&48), "the oldest was kept: {notes:?}");
    assert!(notes.contains(&56) && notes.contains(&70), "{notes:?}");
    assert!(
        !notes.contains(&50),
        "a let-go voice was not the one reused: {notes:?}"
    );
}

/// ⛔ **Latch: a key starts it, the same key stops it, and an all-off lets it go.**
#[test]
fn latch_holds_until_the_same_key_again() {
    let mut device = plain(0.0, &[("range", 0.0), ("mode", 3.0)]);
    let script = [(0, on(60)), (100, off(60))];
    play(&mut device, &script, 24_000, 128, false, 0.0, |_, _| {});
    assert!(
        device.engine.voices[0].held,
        "the latch let go with the key"
    );
    let script = [(0, on(60))];
    play(&mut device, &script, 128, 128, false, 0.0, |_, _| {});
    assert!(
        !device.engine.voices[0].held,
        "the same key did not stop it"
    );
    let script = [(0, on(62)), (50, off(62)), (60, NoteMessage::AllOff)];
    play(&mut device, &script, 128, 128, false, 0.0, |_, _| {});
    assert!(!device.engine.voices[0].held, "an all-off left it latched");
    assert!(
        device.engine.voices[0].on,
        "an all-off cut it rather than let it go"
    );
}

/// Where each burst after silence starts, in frames.
fn onsets(signal: &[f64]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut quiet = 100;
    for (at, sample) in signal.iter().enumerate() {
        if *sample == 0.0 {
            quiet += 1;
        } else {
            if quiet >= 100 {
                found.push(at);
            }
            quiet = 0;
        }
    }
    found
}

/// A short, struck pattern siren: every strike a burst, silence between.
fn pattern_siren(swing: f64) -> Siren {
    let mut device = plain(
        0.0,
        &[
            ("range", 0.0),
            ("pattern", 1.0),
            ("pattern_rate", 3.0),
            ("swing", swing),
            ("attack", 0.5),
            ("decay", 5.0),
            ("sustain", 0.0),
            ("release", 5.0),
        ],
    );
    let mut state = SirenState::default();
    for (at, step) in state.pattern.iter_mut().enumerate() {
        *step = SirenStep {
            gate: at % 4 != 3,
            #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
            pitch: (at % 16) as i8,
            accent: false,
            tie: false,
        };
    }
    assert!(device.load_state(&state.encode()));
    device
}

/// ⛔⛔ **The alarm pattern plays sample-accurately against the transport** (FR-013): each struck
/// step lands on the frame its beat falls on — at one frame a block and at 480 — and swing moves
/// every second step by its share.
#[test]
fn the_pattern_lands_on_its_beats_to_the_sample() {
    for block in [1, 480] {
        let mut device = pattern_siren(0.0);
        let out = play(
            &mut device,
            &[(0, on(60))],
            48_000,
            block,
            true,
            0.0,
            |_, _| {},
        );
        // ⚠ A sixteenth at 120 BPM is 6 000 frames; every fourth step rests.
        let want: Vec<usize> = (1..8).filter(|k| k % 4 != 3).map(|k| k * 6_000).collect();
        let got: Vec<usize> = onsets(&out).into_iter().filter(|at| *at > 100).collect();
        assert_eq!(got, want, "at {block}-frame blocks");
    }
    let mut device = pattern_siren(100.0 / 3.0);
    let out = play(
        &mut device,
        &[(0, on(60))],
        48_000,
        256,
        true,
        0.0,
        |_, _| {},
    );
    let got: Vec<usize> = onsets(&out).into_iter().filter(|at| *at > 100).collect();
    assert_eq!(
        got[..2],
        [8_000, 12_000],
        "a third of swing put the off-beat at {got:?}"
    );
}

/// ⛔ **And the step it plays is the transport's**: started at beat two, it strikes step eight.
#[test]
fn the_pattern_follows_the_playhead_it_is_handed() {
    let mut device = pattern_siren(0.0);
    let mut first = None;
    play(
        &mut device,
        &[(0, on(60))],
        2_000,
        64,
        true,
        2.0,
        |siren, _| {
            if first.is_none() && siren.engine.voices[0].amp.level > 0.0 {
                first = Some(pitch_of(siren, 0));
            }
        },
    );
    let pitch = first.expect("it struck");
    assert!(
        (pitch - 68.0).abs() < 1e-6,
        "beat two struck {pitch}, not step eight's 68"
    );
}

/// ⛔ **A routed matrix moves what it routes**: LFO 2 on the pitch, a sixth either way.
#[test]
fn the_matrix_moves_the_pitch_by_its_depth() {
    let mut device = plain(
        0.0,
        &[("range", 0.0), ("lfo2_rate", 1.0), ("lfo2_shape", 0.0)],
    );
    let mut state = SirenState::default();
    state.matrix[4] = SirenSlot {
        source: SirenSource::Lfo2,
        destination: SirenDestination::Pitch,
        depth: 0.25,
    };
    assert!(device.load_state(&state.encode()));
    let at = pitches_at(&mut device, 60, &[0.25, 0.75]);
    assert!((at[0] - 66.0).abs() < 0.05, "{}", at[0]);
    assert!((at[1] - 54.0).abs() < 0.05, "{}", at[1]);
}

/// ⛔ A block it cannot read is refused, and what it had is kept.
#[test]
fn a_bad_block_is_refused_and_the_old_one_kept() {
    let mut device = pattern_siren(0.0);
    let before = device.engine.laid;
    assert!(!device.load_state(b"{\"version\":9}"));
    assert_eq!(device.engine.laid, before);
    assert_eq!(device.recipe_leaves_out(), Some("sirenPattern"));
    let mut fresh = siren(&[]);
    assert!(fresh.load_state(&SirenState::default().encode()));
    assert_eq!(fresh.recipe_leaves_out(), None);
}

/// ⛔ **The wheels**: the pitch wheel bends every voice, and the mod wheel widens the sweep.
#[test]
fn the_wheels_bend_and_widen() {
    let mut device = plain(0.0, &[("rate", 1.0), ("range", 6.0)]);
    let script = [
        (
            0,
            NoteMessage::Channel(Expression::Bend {
                semitones: 2.0,
                position: 1.0,
            }),
        ),
        (
            0,
            NoteMessage::Channel(Expression::Modulation { amount: 1.0 }),
        ),
        (0, on(60)),
    ];
    let mut top = 0.0;
    play(&mut device, &script, 24_001, 1, false, 0.0, |siren, at| {
        if at == 24_000 {
            top = pitch_of(siren, 0);
        }
    });
    assert!(
        (top - 74.0).abs() < 0.05,
        "bent two and widened to twelve: {top}"
    );
}

/// ⛔ **An all-off lets go; a reset is silence at once.**
#[test]
fn an_all_off_releases_and_a_reset_silences() {
    let mut device = plain(0.0, &[("release", 500.0)]);
    let out = play(
        &mut device,
        &[(0, on(60)), (4_800, NoteMessage::AllOff)],
        9_600,
        128,
        false,
        0.0,
        |_, _| {},
    );
    let tail = out[5_000..5_200]
        .iter()
        .fold(0.0_f64, |a, b| a.max(b.abs()));
    assert!(tail > 0.01, "the all-off cut it ({tail})");
    device.reset();
    let out = play(&mut device, &[], 512, 128, false, 0.0, |_, _| {});
    assert!(out.iter().all(|sample| *sample == 0.0));
}

/// ⛔⛔ **The declared latency is the real one**: the same note at 1× and at 4× lines up when the
/// 4× one is pulled early by the difference the device declares.
#[test]
fn the_latency_it_declares_is_the_one_it_has() {
    let render = |oversampling: f64| -> (Vec<f64>, u32) {
        let mut device = plain(
            0.0,
            &[
                ("range", 0.0),
                ("oversampling", oversampling),
                ("shape", 0.0),
                ("tone", 20_000.0),
            ],
        );
        let latency = device.latency_samples();
        (
            play(
                &mut device,
                &[(1_000, on(57))],
                8_000,
                256,
                false,
                0.0,
                |_, _| {},
            ),
            latency,
        )
    };
    let (once, once_latency) = render(0.0);
    let (four, four_latency) = render(2.0);
    assert_eq!(once_latency, 2);
    assert_eq!(four_latency, 25);
    let shift = usize::try_from(four_latency - once_latency).expect("later");
    let gap = once[1_200..6_000]
        .iter()
        .zip(&four[1_200 + shift..6_000 + shift])
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f64, f64::max);
    let peak = once[1_200..6_000]
        .iter()
        .fold(0.0_f64, |a, b| a.max(b.abs()));
    assert!(
        gap < peak * 0.03,
        "aligned by the declared {shift}, they still differ by {gap} of {peak}"
    );
}

/// ⛔⛔ **The whole device at a 4 kHz fundamental, at 4×**: under −80 dB of aliasing, every stepped
/// shape, the bend putting the note off the sample rate's grid.
#[test]
fn the_siren_aliases_under_eighty_decibels_at_four_times() {
    for shape in [2.0, 3.0] {
        let mut device = plain(
            0.0,
            &[
                ("range", 0.0),
                ("shape", shape),
                ("tone", 20_000.0),
                ("oversampling", 2.0),
            ],
        );
        let script = [
            (
                0,
                NoteMessage::Channel(Expression::Bend {
                    semitones: 0.27,
                    position: 0.1,
                }),
            ),
            (0, on(107)),
        ];
        let out = play(
            &mut device,
            &script,
            (1 << 16) + 9_600,
            512,
            false,
            0.0,
            |_, _| {},
        );
        let hz = 440.0 * ((107.27_f64 - 69.0) / 12.0).exp2();
        let (worst, sum) = osc::tests::aliasing_db(&out[9_600..], hz, RATE);
        assert!(
            worst < -80.0 && sum < -80.0,
            "shape {shape}: worst {worst:.1} dB, sum {sum:.1} dB"
        );
    }
}
