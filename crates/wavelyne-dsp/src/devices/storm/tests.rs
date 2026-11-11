//! ⛔⛔ **WAVELYNE STORM, HELD TO ITS FORMULAS AND ITS PLAYING** — TASK-467–469.
//!
//! The Verify lines: a bubble's frequency for its radius, thunder's arrival by distance (467);
//! notes, CC 1 / 11 / 74, bend and the three layers summing to the storm (468); every preset
//! sounding and a tier change that is a number, never a table (469).

use super::*;
use crate::device::{Context, TimedNote, CHANNELS};
use crate::registry;

const RATE: f64 = 48_000.0;
const BLOCK: usize = 256;

/// A storm built through the roster's own spec, prepared, with `set` moved.
fn storm(set: &[(usize, f64)]) -> Storm {
    let spec = registry::find("storm").expect("on the roster");
    let mut device = Storm::new(spec);
    device.prepare(RATE, BLOCK);
    for (index, value) in set {
        device.set_param(*index, *value);
    }
    device.settle();
    device
}

/// `frames` of `device`, notes at absolute frames, in blocks of [`BLOCK`]: left and right.
fn play(
    device: &mut Storm,
    script: &[(usize, NoteMessage)],
    frames: usize,
) -> (Vec<f64>, Vec<f64>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    let mut scratch = vec![0.0_f64; BLOCK * CHANNELS];
    let mut notes: Vec<TimedNote> = Vec::new();
    let mut at = 0;
    while at < frames {
        let take = BLOCK.min(frames - at);
        notes.clear();
        for (frame, message) in script {
            if *frame >= at && *frame < at + take {
                notes.push(TimedNote {
                    frame: u32::try_from(*frame - at).unwrap_or(0),
                    message: *message,
                });
            }
        }
        let (head, rest) = scratch.split_at_mut(BLOCK);
        let mut block = Block {
            lanes: [&mut head[..take], &mut rest[..take]],
            notes: &notes,
            context: Context {
                sample_rate: RATE,
                rolling: true,
                ..Context::default()
            },
        };
        device.process(&mut block);
        left.extend_from_slice(&scratch[..take]);
        right.extend_from_slice(&scratch[BLOCK..BLOCK + take]);
        at += take;
    }
    (left, right)
}

fn on(note: u8, velocity: f32) -> NoteMessage {
    NoteMessage::on(note, velocity)
}

fn energy(signal: &[f64]) -> f64 {
    signal.iter().map(|x| x * x).sum()
}

fn first_sound(signal: &[f64]) -> Option<usize> {
    signal.iter().position(|x| x.abs() > 0.0)
}

#[test]
fn the_control_indices_name_the_controls_they_say() {
    let spec = registry::find("storm").expect("on the roster");
    for (id, index) in [
        ("rain", controls::RAIN),
        ("storm", controls::STORM),
        ("storm_curve", controls::STORM_CURVE),
        ("drop_size", controls::DROP_SIZE),
        ("bubbles", controls::BUBBLES),
        ("root", controls::ROOT),
        ("scale", controls::SCALE),
        ("key_snap", controls::KEY_SNAP),
        ("wind", controls::WIND),
        ("direction", controls::DIRECTION),
        ("gust", controls::GUST),
        ("whistle", controls::WHISTLE),
        ("flash_rate", controls::FLASH_RATE),
        ("distance", controls::DISTANCE),
        ("rumble", controls::RUMBLE),
        ("crackle", controls::CRACKLE),
        ("strokes", controls::STROKES),
        ("echo", controls::ECHO),
        ("temperature", controls::TEMPERATURE),
        ("humidity", controls::HUMIDITY),
        ("split", controls::SPLIT),
        ("layer", controls::LAYER),
        ("quality", controls::QUALITY),
        ("release", controls::RELEASE),
        ("width", controls::WIDTH),
        ("seed", controls::SEED),
        ("level", controls::LEVEL),
    ] {
        assert_eq!(spec.index_of(id), Some(index), "{id}");
    }
    assert_eq!(spec.params.len(), 27);
    // ⚠ Output's choices are [`Layer`]'s, in its order; Quality's are the tiers'.
    let layer = &spec.params[controls::LAYER];
    for stem in [Layer::Full, Layer::Rain, Layer::Thunder, Layer::Wind] {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at = stem.choice() as usize;
        assert!(
            layer.choices[at].contains(stem.name()) || at == 0,
            "{stem:?}"
        );
        assert_eq!(Layer::from_choice(at), stem);
    }
    let quality = &spec.params[controls::QUALITY];
    for (at, tier) in TIERS.iter().enumerate() {
        assert_eq!(quality.choices[at], tier.name);
    }
}

#[test]
fn a_bubble_rings_at_minnaerts_frequency_for_its_radius_and_dies_by_its_damping() {
    // ⛔ TASK-467's Verify (FR-005): rendered with the chirp held at zero, each radius from 0.5 to
    // 5 mm rings within 1 % of Minnaert's frequency and falls within 10 % of its damping law.
    for radius in [0.000_5, 0.001, 0.002, 0.003_5, 0.005] {
        let mut device = storm(&[(controls::LAYER, Layer::Rain.choice())]);
        device.bubble_chirping(0, radius, 0.5, 0.0, 0, false, 0.0);
        let frames = (RATE * 0.25) as usize;
        let (left, right) = play(&mut device, &[], frames);
        let mono: Vec<f64> = left
            .iter()
            .zip(&right)
            .map(|(l, r)| 0.5 * (l + r))
            .collect();
        let want = physics::minnaert_hz(radius);
        // The loudest frequency, searched finely around the formula's.
        let mut best = (0.0, 0.0);
        for step in -400..=400 {
            let f = want * (1.0 + f64::from(step) * 0.000_1);
            let (mut re, mut im) = (0.0, 0.0);
            for (n, x) in mono.iter().enumerate() {
                let phase = TAU * f * n as f64 / RATE;
                re += x * phase.cos();
                im += x * phase.sin();
            }
            let magnitude = re.hypot(im);
            if magnitude > best.1 {
                best = (f, magnitude);
            }
        }
        assert!(
            (best.0 - want).abs() / want < 0.01,
            "{radius} m rang at {:.1} Hz, Minnaert {want:.1}",
            best.0
        );
        // Its decay: the envelope's slope between two windows.
        let beta = physics::bubble_damping(radius);
        let window = (RATE * 0.25 / beta).max(32.0) as usize;
        let level = |from: usize| -> f64 {
            (mono[from..from + window].iter().map(|x| x * x).sum::<f64>() / window as f64).sqrt()
        };
        let (t1, t2) = (window, window + (RATE * 1.5 / beta) as usize);
        let measured = (level(t1) / level(t2)).ln() / ((t2 - t1) as f64 / RATE);
        assert!(
            (measured - beta).abs() / beta < 0.1,
            "{radius} m decayed at {measured:.1}/s, the law says {beta:.1}/s"
        );
    }
}

#[test]
fn a_bubbles_chirp_rises() {
    // ⚠ The ring rises as it dies, f(t) = f₀(1 + ξβt): the second half crosses zero faster.
    let mut device = storm(&[(controls::LAYER, Layer::Rain.choice())]);
    let radius = 0.002;
    device.bubble(0, radius, 0.5, 0.0, 0, false);
    let life = (3.0 / physics::bubble_damping(radius) * RATE) as usize;
    let (left, _) = play(&mut device, &[], life);
    let crossings = |part: &[f64]| {
        part.windows(2)
            .filter(|w| (w[0] >= 0.0) != (w[1] >= 0.0))
            .count()
    };
    let (early, late) = left.split_at(life / 2);
    assert!(crossings(late) > crossings(early), "the chirp did not rise");
}

/// A storm whose one bolt is a short vertical channel `north` metres ahead.
fn single_bolt(north: f64) -> Storm {
    let mut device = storm(&[
        (controls::LAYER, Layer::Thunder.choice()),
        (controls::STROKES, 1.0),
        (controls::ECHO, 0.0),
        (controls::QUALITY, 1.0),
    ]);
    let mut map = StormMap::default();
    map.zones.clear();
    map.bolts = vec![map::Bolt {
        points: vec![
            map::Point { x: 0.0, y: north },
            map::Point {
                x: 0.0,
                y: north + 1.0,
            },
        ],
        energy: 1.0,
        seed: 3,
    }];
    assert!(device.load_state(&map.encode()));
    device
}

#[test]
fn thunder_arrives_when_its_sound_has_crossed_the_air() {
    // ⛔ TASK-467's Verify (FR-011): the first segment's burst begins at its distance over the
    // speed of sound, and the last segment's is emitted at its own, both within 0.1 ms.
    let device = single_bolt(2_000.0);
    let c = physics::speed_of_sound(device.params.get(controls::TEMPERATURE));
    let tier = device.tier_index();
    let rows = device.bolts[0][tier].clone();
    let (nearest, farthest) = (rows[0].distance, rows[rows.len() - 1].distance);
    assert!(nearest >= 2_000.0 - 50.0 && farthest > nearest);
    let mut strike = device;
    let frames = ((farthest / c + 0.3) * RATE) as usize;
    let mut emitted_last = None;
    let mut left = Vec::with_capacity(frames);
    let mut at = 0;
    let script = [(0_usize, on(36, 1.0))];
    while at < frames {
        let (l, _) = play(&mut strike, if at == 0 { &script } else { &[] }, 1);
        left.extend(l);
        if emitted_last.is_none() && !strike.strikes[0].active && at > 0 {
            emitted_last = Some(at);
        }
        at += 1;
    }
    let onset = first_sound(&left).expect("the strike was heard");
    let tolerance = 0.000_1 * RATE;
    let want_first = nearest / c * RATE;
    assert!(
        (onset as f64 - want_first).abs() <= tolerance + 1.0,
        "the first burst began at {onset}, r/c is {want_first:.1}"
    );
    let last = emitted_last.expect("every segment was emitted");
    let want_last = farthest / c * RATE;
    assert!(
        (last as f64 - want_last).abs() <= tolerance + 1.0,
        "the last segment was emitted at {last}, r/c is {want_last:.1}"
    );
}

#[test]
fn a_bolt_twice_as_far_arrives_twice_as_late_and_darker() {
    // ⛔ The plan's own sentence: a bolt drawn twice as far arrives twice as late and thinner in
    // the highs.
    let onset_and_brightness = |north: f64| {
        let mut device = single_bolt(north);
        let frames = ((north * 1.6 / 340.0 + 0.5) * RATE) as usize;
        let (left, _) = play(&mut device, &[(0, on(36, 1.0))], frames);
        let onset = first_sound(&left).expect("heard");
        let tail = &left[onset..];
        let crossings = tail
            .windows(2)
            .filter(|w| (w[0] >= 0.0) != (w[1] >= 0.0))
            .count();
        (onset, crossings as f64 / tail.len() as f64)
    };
    let (near, near_bright) = onset_and_brightness(1_000.0);
    let (far, far_bright) = onset_and_brightness(2_000.0);
    let ratio = far as f64 / near as f64;
    assert!(
        (1.5..2.2).contains(&ratio),
        "twice as far arrived {ratio:.2} times as late"
    );
    assert!(far_bright < near_bright, "the far bolt was not darker");
}

#[test]
fn the_wheel_moves_the_listener_from_the_storm() {
    // ⛔ TASK-468: two semitones of bend double the distance, and the thunder's delay with it.
    let onset = |bend: f32| {
        let mut device = single_bolt(1_000.0);
        let script = [
            (
                0,
                NoteMessage::Channel(Expression::Bend {
                    semitones: bend,
                    position: 0.0,
                }),
            ),
            (4_800, on(36, 1.0)),
        ];
        let (left, _) = play(&mut device, &script, (RATE * 9.0) as usize);
        first_sound(&left).expect("heard") - 4_800
    };
    let rest = onset(0.0) as f64;
    let bent = onset(2.0) as f64;
    assert!(
        (bent / rest - 2.0).abs() < 0.05,
        "bent {bent} against {rest}"
    );
}

#[test]
fn a_key_below_split_strikes_and_a_key_above_runs_the_weather() {
    let mut device = storm(&[]);
    let _ = play(&mut device, &[(0, on(36, 0.9))], 64);
    assert!(
        device.strikes.iter().any(|s| s.active),
        "a low key struck nothing"
    );
    assert_eq!(device.held_count, 0);
    let mut weather = storm(&[(controls::LAYER, Layer::Rain.choice())]);
    let (left, _) = play(&mut weather, &[(0, on(60, 0.9))], (RATE * 0.5) as usize);
    assert_eq!(weather.held_count, 1);
    assert!(energy(&left) > 0.0, "the held key brought no rain");
    assert!(weather.landed > 10, "only {} drops landed", weather.landed);
    // ⚠ Let go, and the rain stops: after the release, exact silence.
    let mut released = storm(&[
        (controls::RELEASE, 0.2),
        (controls::LAYER, Layer::Rain.choice()),
    ]);
    let script = [(0, on(60, 0.9)), (4_800, NoteMessage::off(60))];
    let (left, right) = play(&mut released, &script, (RATE * 4.0) as usize);
    let tail = (RATE * 3.8) as usize;
    assert!(
        left[tail..].iter().chain(&right[tail..]).all(|x| *x == 0.0),
        "the rain did not stop to exact silence"
    );
}

#[test]
fn the_three_layers_sum_to_the_full_storm() {
    // ⛔ TASK-468: the render option — rain, thunder and wind rendered alone from the SAME
    // simulation, summing to the full storm within −120 dBFS (the plan's FR-022).
    let script = [
        (0, on(60, 0.8)),
        (100, on(37, 1.0)),
        (24_000, on(38, 0.7)),
        (40_000, NoteMessage::off(60)),
    ];
    let set = |layer: Layer| {
        vec![
            (controls::LAYER, layer.choice()),
            (controls::WIND, 60.0),
            (controls::STORM, 50.0),
            (controls::FLASH_RATE, 20.0),
        ]
    };
    let mut full = storm(&set(Layer::Full));
    let mut map = StormMap::default();
    map.bolts[0].points.iter_mut().for_each(|p| {
        p.x /= 6.0;
        p.y /= 6.0;
    });
    assert!(full.load_state(&map.encode()));
    let frames = (RATE * 3.0) as usize;
    let (fl, fr) = play(&mut full, &script, frames);
    let mut sum_l = vec![0.0; frames];
    let mut sum_r = vec![0.0; frames];
    for layer in Layer::STEMS {
        let mut device = storm(&set(layer));
        assert!(device.load_state(&map.encode()));
        let (l, r) = play(&mut device, &script, frames);
        assert!(energy(&l) > 0.0, "{layer:?} was silent");
        for n in 0..frames {
            sum_l[n] += l[n];
            sum_r[n] += r[n];
        }
    }
    let worst = fl
        .iter()
        .zip(&sum_l)
        .chain(fr.iter().zip(&sum_r))
        .fold(0.0_f64, |worst, (a, b)| worst.max((a - b).abs()));
    assert!(
        worst < 1e-6,
        "the layers differed from the storm by {worst:e}"
    );
}

#[test]
fn cc_one_brings_the_storm_cc_eleven_the_rain_and_cc_seventy_four_the_wind() {
    // ⚠ The rain counted in drops landed (the played drop's own bubble is not rain), the wind in
    // its energy.
    let heard = |layer: Layer, message: Option<NoteMessage>| {
        let mut device = storm(&[(controls::LAYER, layer.choice()), (controls::WIND, 30.0)]);
        let mut script = vec![(0, on(64, 0.8))];
        if let Some(message) = message {
            script.insert(0, (0, message));
        }
        let (left, right) = play(&mut device, &script, (RATE * 1.0) as usize);
        (device.landed as f64, energy(&left) + energy(&right))
    };
    let cc = |controller: u8, value: u8| {
        Some(NoteMessage::Channel(Expression::Controller {
            controller,
            value,
        }))
    };
    let (rain, _) = heard(Layer::Rain, None);
    let (dry, _) = heard(Layer::Rain, cc(11, 0));
    assert!(rain > 100.0, "only {rain} drops landed");
    assert!(
        dry < 0.05 * rain,
        "CC 11 at zero still let {dry} of {rain} drops land"
    );
    let (_, calm) = heard(Layer::Wind, cc(74, 0));
    let (_, gale) = heard(Layer::Wind, cc(74, 127));
    assert!(gale > 2.0 * calm, "CC 74 up brought {gale} against {calm}");
    let (wheel, _) = heard(
        Layer::Rain,
        Some(NoteMessage::Channel(Expression::Modulation { amount: 1.0 })),
    );
    assert!(
        wheel > 1.5 * rain,
        "CC 1 brought {wheel} drops against {rain}"
    );
}

#[test]
fn the_rain_macro_runs_from_drips_to_a_downpour() {
    // ⛔ FR-007: drops a second over the default map rise with Rain, from a drip to thousands.
    let landed = |rain: f64| {
        let mut device = storm(&[(controls::RAIN, rain)]);
        let _ = play(&mut device, &[(0, on(60, 0.8))], (RATE * 2.0) as usize);
        device.landed as f64 / 2.0
    };
    let mut last = -1.0;
    for rain in [1.0, 10.0, 40.0, 70.0, 100.0] {
        let rate = landed(rain);
        assert!(rate >= last, "{rain} % landed {rate}/s after {last}/s");
        last = rate;
    }
    assert!(landed(1.0) < 2.0, "a drip landed {}/s", landed(1.0));
    assert!(
        landed(100.0) >= 5_000.0,
        "a downpour landed only {}/s",
        landed(100.0)
    );
    assert_eq!(landed(0.0), 0.0);
}

#[test]
fn drops_arrive_as_a_poisson_process() {
    // ⛔ FR-002: inter-arrival coefficient of variation 1.00 ± 0.03 over 100 000 events.
    let mut stream = rng::stream(9, "storm/test/poisson");
    let mut hazard = Hazard::new(&mut stream);
    let mut gaps = Vec::with_capacity(100_000);
    let mut since = 0_u64;
    while gaps.len() < 100_000 {
        hazard.add(0.002);
        since += 1;
        while hazard.fire(&mut stream) {
            gaps.push(since as f64);
            since = 0;
        }
    }
    let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
    let var = gaps.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / gaps.len() as f64;
    let cv = var.sqrt() / mean;
    assert!((cv - 1.0).abs() < 0.03, "CV {cv}");
    assert!((mean - 500.0).abs() < 10.0, "mean gap {mean}");
}

#[test]
fn the_wind_slants_the_rain_downwind() {
    // ⛔ FR-016: the rain's weight moves to the side the wind blows toward.
    let balance = |from: f64| {
        let mut device = storm(&[
            (controls::LAYER, Layer::Rain.choice()),
            (controls::WIND, 100.0),
            (controls::DIRECTION, from),
        ]);
        let mut map = StormMap::default();
        map.zones = vec![map::Zone {
            x: 0.0,
            y: 6.0,
            radius: 2.0,
            surface: Surface::WoodDeck,
            gain_db: 0.0,
        }];
        assert!(device.load_state(&map.encode()));
        let (left, right) = play(&mut device, &[(0, on(60, 0.8))], (RATE * 1.5) as usize);
        let from = (RATE * 0.25) as usize;
        energy(&right[from..]) / energy(&left[from..])
    };
    let from_west = balance(270.0);
    let from_east = balance(90.0);
    assert!(
        from_west > 1.2 && from_east < 1.0 / 1.2,
        "west {from_west}, east {from_east}"
    );
}

#[test]
fn the_bubbles_snap_onto_the_key() {
    // ⛔ FR-006: at 100 % every bubble lies on a degree of the scale; at 0 % none moves.
    let snapped = storm(&[
        (controls::KEY_SNAP, 100.0),
        (controls::ROOT, 0.0),
        (controls::SCALE, 1.0),
    ]);
    let free = storm(&[(controls::KEY_SNAP, 0.0)]);
    let mut stream = rng::stream(4, "storm/test/snap");
    for _ in 0..500 {
        let hz = stream.range(700.0, 6_000.0);
        let note = 69.0 + 12.0 * (snapped.snap(hz) / 440.0).log2();
        let class = (note.round() as i64).rem_euclid(12);
        assert!(
            (note - note.round()).abs() < 1e-6,
            "{hz} Hz snapped to {note}"
        );
        assert!(
            [0, 2, 4, 5, 7, 9, 11].contains(&class),
            "{hz} Hz snapped off C major"
        );
        assert_eq!(free.snap(hz), hz);
    }
}

#[test]
fn a_tier_change_is_a_number_never_a_table() {
    // ⛔ TASK-469: every pool and table is sized for Ultra in `prepare`, so Draft → Ultra → Normal
    // moves nothing in memory. (No allocation on the audio thread: `wavelyne-audio`'s
    // `audio_thread.rs`, `wavelyne_storm_allocates_nothing_on_its_own_paths`.)
    let mut device = storm(&[(controls::QUALITY, 0.0)]);
    let before = (
        device.drops.sr.as_ptr(),
        device.far.slots.active.as_ptr(),
        device.bursts.slots.active.as_ptr(),
        device.kernels.samples.as_ptr(),
        device.bolts[0][2].capacity(),
    );
    let _ = play(&mut device, &[(0, on(60, 1.0)), (10, on(36, 1.0))], 4_096);
    for tier in [2.0, 1.0, 0.0, 2.0] {
        device.set_param(controls::QUALITY, tier);
        let _ = play(&mut device, &[(0, on(37, 1.0))], 2_048);
        let after = (
            device.drops.sr.as_ptr(),
            device.far.slots.active.as_ptr(),
            device.bursts.slots.active.as_ptr(),
            device.kernels.samples.as_ptr(),
            device.bolts[0][2].capacity(),
        );
        assert_eq!(before, after, "a tier change at {tier} moved a table");
    }
}

#[test]
fn a_map_it_cannot_read_is_refused_and_the_old_one_kept() {
    let mut device = storm(&[]);
    let mut map = StormMap::default();
    map.zones.truncate(1);
    assert!(device.load_state(&map.encode()));
    assert_eq!(device.map().zones.len(), 1);
    assert!(!device.load_state(b"{\"version\": 9}"));
    assert_eq!(
        device.map().zones.len(),
        1,
        "a refused map replaced the one it had"
    );
}

#[test]
fn a_reset_storm_is_silent_at_once() {
    let mut device = storm(&[]);
    let _ = play(&mut device, &[(0, on(60, 1.0)), (0, on(36, 1.0))], 24_000);
    device.reset();
    let (left, right) = play(&mut device, &[], 4_800);
    assert!(left.iter().chain(&right).all(|x| *x == 0.0));
}

#[test]
fn every_preset_sounds() {
    // ⛔ TASK-469's Verify: every one of the sixty-two, held and struck, makes a finite sound —
    // a thunder preset waits for its bolt's arrival.
    let presets = presets::all();
    let failures: Vec<String> = crate::testing::in_parallel(&presets, |preset| {
        // ⚠ Each preset heard for what it is: a thunder preset's thunder, a rain preset's rain.
        let mut set = preset.controls.clone();
        let layer = match preset.kind {
            presets::Kind::Rain => Layer::Rain,
            presets::Kind::Thunder => Layer::Thunder,
            presets::Kind::FullStorm => Layer::Full,
        };
        set.push((controls::LAYER, layer.choice()));
        let mut device = storm(&set);
        if !device.load_state(&preset.map.encode()) {
            return Some(format!("{}: its map was refused", preset.name));
        }
        let script = [(0, on(64, 0.9)), (0, on(36, 1.0)), (0, on(37, 1.0))];
        let mut loudest = 0.0_f64;
        let mut at = 0;
        let cap = (RATE * 60.0) as usize;
        while at < cap {
            let (left, right) = play(&mut device, if at == 0 { &script } else { &[] }, 4_800);
            for x in left.iter().chain(&right) {
                if !x.is_finite() {
                    return Some(format!("{}: a sample was not finite", preset.name));
                }
                loudest = loudest.max(x.abs());
            }
            if loudest > 1e-3 {
                break;
            }
            at += 4_800;
        }
        (loudest <= 1e-3).then(|| format!("{}: silent ({loudest:e})", preset.name))
    });
    assert!(
        failures.is_empty(),
        "presets that do not sound:\n{}",
        failures.join("\n")
    );
}

#[test]
fn a_full_storm_stays_inside_full_scale() {
    // ⚠ The loudest preset, held and struck at its heaviest, peaks under 0 dBFS.
    let mut device = storm(&[
        (controls::RAIN, 100.0),
        (controls::STORM, 100.0),
        (controls::WIND, 100.0),
        (controls::GUST, 100.0),
        (controls::QUALITY, 2.0),
    ]);
    let mut map = StormMap::default();
    map.bolts[0].points.iter_mut().for_each(|p| {
        p.x /= 10.0;
        p.y /= 10.0;
    });
    assert!(device.load_state(&map.encode()));
    let script = [(0, on(64, 1.0)), (0, on(36, 1.0)), (9_600, on(37, 1.0))];
    let (left, right) = play(&mut device, &script, (RATE * 4.0) as usize);
    let peak = left
        .iter()
        .chain(&right)
        .fold(0.0_f64, |p, x| p.max(x.abs()));
    assert!(peak > 0.05 && peak < 1.0, "the storm peaked at {peak}");
}

#[test]
#[ignore = "a calibration print, run by hand"]
fn print_the_levels() {
    let report = |name: &str,
                  set: &[(usize, f64)],
                  scale: f64,
                  script: &[(usize, NoteMessage)],
                  seconds: f64| {
        for layer in [Layer::Rain, Layer::Thunder, Layer::Wind, Layer::Full] {
            let mut s = set.to_vec();
            s.push((controls::LAYER, layer.choice()));
            let mut device = storm(&s);
            let mut map = StormMap::default();
            map.bolts[0].points.iter_mut().for_each(|p| {
                p.x /= scale;
                p.y /= scale;
            });
            assert!(device.load_state(&map.encode()));
            let (l, r) = play(&mut device, script, (RATE * seconds) as usize);
            let peak = l.iter().chain(&r).fold(0.0_f64, |p, x| p.max(x.abs()));
            let rms = (energy(&l) / l.len() as f64).sqrt();
            println!("{name:>14} {layer:?}: peak {peak:.3} rms {rms:.4}");
        }
    };
    let held = [(0, on(64, 0.8))];
    let struck = [(0, on(64, 0.8)), (0, on(36, 1.0))];
    report("default", &[], 1.0, &struck, 12.0);
    report("heavy rain", &[(controls::RAIN, 100.0)], 1.0, &held, 2.0);
    report(
        "close strike",
        &[(controls::QUALITY, 2.0)],
        10.0,
        &struck,
        4.0,
    );
    report(
        "gale",
        &[(controls::WIND, 100.0), (controls::GUST, 100.0)],
        1.0,
        &held,
        3.0,
    );
    report(
        "heaviest",
        &[
            (controls::RAIN, 100.0),
            (controls::STORM, 100.0),
            (controls::WIND, 100.0),
            (controls::GUST, 100.0),
            (controls::QUALITY, 2.0),
        ],
        10.0,
        &[(0, on(64, 1.0)), (0, on(36, 1.0)), (9_600, on(37, 1.0))],
        4.0,
    );
}
