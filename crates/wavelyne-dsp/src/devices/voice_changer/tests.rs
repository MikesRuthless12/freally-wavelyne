//! `Wavelyne Voice Changer`'s own behaviour (TASK-650): each mode, MIDI, the scale, the
//! formants, the drive, the mix and the latency, against measurements.

use super::*;
use crate::device::{Context, Expression, TimedNote};
use crate::registry;
use wavelyne_studio::yin::Yin;

const RATE: f64 = 48_000.0;
const BLOCK: usize = 256;

/// The device through the one door, `controls` applied and settled, as the graph builds one.
fn changer(controls: &[(&str, f64)]) -> Box<dyn StockDevice> {
    let spec = registry::find("voice_changer").expect("on the roster");
    let saved: Vec<(usize, f64)> = controls
        .iter()
        .map(|(id, value)| (spec.index_of(id).expect("a control it has"), *value))
        .collect();
    registry::build_with("voice_changer", &saved, RATE, 512).expect("it builds")
}

/// A sung "ah" whose pitch at frame `n` is `pitch(n)` Hz: every harmonic under 5 kHz at 1/k,
/// lifted by two formant humps at 700 and 1200 Hz. Every sample an `f32`, as the graph's are.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn sung(pitch: impl Fn(usize) -> f64, frames: usize) -> Vec<f64> {
    let hump = |f: f64, at: f64, width: f64| (-((f - at) / width).powi(2)).exp();
    let mut phase = 0.0f64;
    (0..frames)
        .map(|n| {
            let hz = pitch(n);
            phase = (phase + hz / RATE).fract();
            let mut x = 0.0;
            let mut k = 1.0;
            while k * hz < 5_000.0 {
                let f = k * hz;
                let amplitude =
                    (1.0 + 5.0 * hump(f, 700.0, 120.0) + 4.0 * hump(f, 1_200.0, 150.0)) / k;
                x += amplitude * (core::f64::consts::TAU * k * phase).sin();
                k += 1.0;
            }
            f64::from((0.08 * x) as f32)
        })
        .collect()
}

fn vowel(hz: f64, frames: usize) -> Vec<f64> {
    sung(|_| hz, frames)
}

/// `input` on both lanes through `device` in blocks of `block`, each note at its frame.
fn render(
    device: &mut dyn StockDevice,
    input: &[f64],
    notes: &[(usize, NoteMessage)],
    block: usize,
) -> Vec<f64> {
    let context = Context {
        sample_rate: RATE,
        rolling: true,
        ..Context::default()
    };
    let (mut left, mut right) = (input.to_vec(), input.to_vec());
    let mut at = 0;
    while at < left.len() {
        let end = (at + block).min(left.len());
        let these: Vec<TimedNote> = notes
            .iter()
            .filter(|(frame, _)| (at..end).contains(frame))
            .map(|(frame, message)| TimedNote {
                frame: u32::try_from(frame - at).expect("inside the block"),
                message: *message,
            })
            .collect();
        let mut frame = Block {
            lanes: [&mut left[at..end], &mut right[at..end]],
            notes: &these,
            context,
        };
        device.process(&mut frame);
        at = end;
    }
    assert!(
        left.iter()
            .zip(&right)
            .all(|(l, r)| l.to_bits() == r.to_bits()),
        "a mono voice came out two ways"
    );
    left
}

/// The pitch of the 8192 frames from `at`, read finely between `lo` and `hi` Hz.
#[allow(clippy::cast_possible_truncation)]
fn pitch_of(x: &[f64], at: usize, lo: f32, hi: f32) -> f32 {
    let frame: Vec<f32> = x[at..at + 8_192].iter().map(|v| *v as f32).collect();
    Yin::with_range(RATE as f32, 8_192, lo, hi)
        .detect(&frame)
        .unwrap_or_else(|| panic!("no pitch at {at}"))
        .0
}

fn cents(got: f32, want: f32) -> f32 {
    1_200.0 * (got / want).log2()
}

fn assert_sings(x: &[f64], at: usize, want: f32, what: &str) {
    let got = pitch_of(x, at, want * 0.7, want * 1.4);
    assert!(
        cents(got, want).abs() <= 2.0,
        "{what}: {got} Hz at {at}, {want} Hz wanted ({:.2} cents)",
        cents(got, want)
    );
}

fn latency(device: &dyn StockDevice) -> usize {
    device.latency_samples() as usize
}

fn bits(x: &[f64]) -> Vec<u64> {
    x.iter().map(|v| v.to_bits()).collect()
}

#[test]
fn the_indices_name_the_controls_the_registry_has() {
    let spec = registry::find("voice_changer").expect("on the roster");
    assert_eq!(spec.params.len(), controls::COUNT);
    for (id, index) in [
        ("mode", controls::MODE),
        ("pitch", controls::PITCH),
        ("formant", controls::FORMANT),
        ("formant_link", controls::FORMANT_LINK),
        ("root", controls::ROOT),
        ("scale", controls::SCALE),
        ("drive", controls::DRIVE),
        ("mix", controls::MIX),
        ("output", controls::OUTPUT),
        ("low_latency", controls::LOW_LATENCY),
    ] {
        assert_eq!(spec.index_of(id), Some(index), "{id}");
    }
    let modes = spec.params[controls::MODE].choices;
    assert_eq!(modes[mode::SHIFT], "Shift");
    assert_eq!(modes[mode::SNAP], "Snap to Scale");
    assert_eq!(modes[mode::MONOTONE], "Monotone");
    // ⛔ The Scale control names the crate's one table, row for row.
    assert_eq!(spec.params[controls::SCALE].choices.len(), SCALES.len());
    assert_eq!(spec.params[controls::SCALE].choices[7], "Chromatic");
    assert_eq!(SCALES[7].len(), 12);
    assert_eq!(spec.params[controls::ROOT].choices.len(), 12);
    // Pitch two octaves either way; the formants one.
    assert_eq!(
        (
            spec.params[controls::PITCH].min,
            spec.params[controls::PITCH].max
        ),
        (-24.0, 24.0)
    );
    assert_eq!(
        (
            spec.params[controls::FORMANT].min,
            spec.params[controls::FORMANT].max
        ),
        (-12.0, 12.0)
    );
}

#[test]
fn at_its_defaults_it_is_the_voice_delayed_bit_for_bit() {
    // Shift by nothing, the formants unmoved, no drive, all of it: the voice as it came, late by
    // exactly what it declares.
    let voice = vowel(220.0, 24_000);
    let mut device = changer(&[]);
    let late = latency(device.as_ref());
    assert_eq!(late, 1_959);
    let out = render(device.as_mut(), &voice, &[], BLOCK);
    assert!(out[..late].iter().all(|x| *x == 0.0));
    assert_eq!(bits(&out[late..]), bits(&voice[..voice.len() - late]));
}

#[test]
fn shift_moves_a_220_hz_vowel_seven_semitones_within_two_cents_in_both_modes() {
    // ⛔ TASK-650's Verify through the device: 220 Hz · 2^(7/12) = 329.63 Hz.
    let voice = vowel(220.0, 72_000);
    let want = 220.0 * (7.0f32 / 12.0).exp2();
    for low in [0.0, 1.0] {
        let mut device = changer(&[("pitch", 7.0), ("low_latency", low)]);
        let out = render(device.as_mut(), &voice, &[], BLOCK);
        let late = latency(device.as_ref());
        for at in [20_000, 40_000, 60_000] {
            assert_sings(&out, at + late, want, &format!("low latency {low}"));
        }
        // And down an octave and a fifth.
        let mut down = changer(&[("pitch", -19.0), ("low_latency", low)]);
        let out = render(down.as_mut(), &voice, &[], BLOCK);
        assert_sings(
            &out,
            40_000 + late,
            220.0 * (-19.0f32 / 12.0).exp2(),
            "down 19",
        );
    }
}

#[test]
fn snap_to_scale_takes_the_voice_to_the_nearest_note_of_its_key() {
    // A voice at 238 Hz: A#3 and 36 cents. Chromatic takes it to A#3 (233.08 Hz); C major has
    // no A#, and B3 (246.94 Hz) is nearer than A3; A# major has it again.
    let voice = vowel(238.0, 48_000);
    for (root, scale, pitch, want, what) in [
        (0.0, 7.0, 0.0, 233.082, "chromatic"),
        (0.0, 0.0, 0.0, 246.942, "C major"),
        (10.0, 0.0, 0.0, 233.082, "A# major"),
        (9.0, 6.0, 0.0, 220.0, "A minor pentatonic (A, C, D, E, G)"),
        // Moved up a tone first: 267.1 Hz, nearest C4.
        (0.0, 7.0, 2.0, 261.626, "chromatic, up a tone"),
    ] {
        let mut device = changer(&[
            ("mode", 1.0),
            ("root", root),
            ("scale", scale),
            ("pitch", pitch),
        ]);
        let out = render(device.as_mut(), &voice, &[], BLOCK);
        assert_sings(&out, 30_000 + latency(device.as_ref()), want, what);
    }
}

#[test]
#[allow(clippy::cast_precision_loss)]
fn a_voice_on_the_line_between_two_notes_keeps_one() {
    // ⛔ D14 (2026-12-07): a voice sitting half way between A#3 and B3, wavering a twentieth of a
    // semitone at 7 Hz (about 71 ms each side of the line, under the 80 ms a crossing must last),
    // is sung on one of them throughout — never warbling between the two.
    let line = hz_of(58.5);
    let voice = sung(
        |n| {
            let wobble = 0.05 * (core::f64::consts::TAU * 7.0 * n as f64 / RATE).sin();
            f64::from(line) * (wobble / 12.0).exp2()
        },
        96_000,
    );
    let mut device = changer(&[("mode", 1.0)]);
    let out = render(device.as_mut(), &voice, &[], BLOCK);
    let late = latency(device.as_ref());
    let first = pitch_of(&out, 12_000 + late, 200.0, 300.0);
    assert!(
        cents(first, hz_of(58.0)).abs() <= 2.0 || cents(first, hz_of(59.0)).abs() <= 2.0,
        "{first} Hz is neither note"
    );
    for at in (16_000..80_000).step_by(4_000) {
        assert_sings(&out, at + late, first, "the same note throughout");
    }
    // The rule itself: `a_crossing_counts_once_it_has_lasted_never_by_how_far`.
}

#[test]
#[allow(clippy::cast_precision_loss)]
fn monotone_sings_one_note_and_midi_plays_it() {
    // A voice gliding from 180 to 260 Hz over two seconds.
    let frames = 96_000;
    let glide = sung(|n| 180.0 + 80.0 * n as f64 / frames as f64, frames);
    // No key: the C an octave above middle C, moved by Pitch — an octave down, middle C.
    let mut device = changer(&[("mode", 2.0), ("pitch", -12.0)]);
    let out = render(device.as_mut(), &glide, &[], BLOCK);
    let late = latency(device.as_ref());
    for at in [10_000, 40_000, 80_000] {
        assert_sings(&out, at + late, hz_of(60.0), "no key, Pitch −12");
    }
    // ⛔ Keys in the block play it: E4, then G4 struck over it, G4 let go (back to E4), then
    // all let go (back to the Pitch control's note), then the wheel bends A3 up a tone.
    let notes = [
        (0, NoteMessage::on(64, 0.8)),
        (24_000, NoteMessage::on(67, 0.8)),
        (48_000, NoteMessage::off(67)),
        (60_000, NoteMessage::AllOff),
        (72_000, NoteMessage::on(57, 0.8)),
        (
            72_000,
            NoteMessage::Channel(Expression::Bend {
                semitones: 2.0,
                position: 1.0,
            }),
        ),
    ];
    let mut device = changer(&[("mode", 2.0), ("pitch", -12.0)]);
    let out = render(device.as_mut(), &glide, &notes, BLOCK);
    assert_sings(&out, 6_000 + late, hz_of(64.0), "E4 held");
    // ⛔ On the frame it is struck, in the voice's own time: E4 up to a period and a fade before
    // G4's frame, G4 from a period and a fade after it — not a latency's worth early.
    let edge = 240 + 2 * 220;
    assert_sings(
        &out,
        24_000 - 8_192 - edge + late,
        hz_of(64.0),
        "E4 to its last",
    );
    assert_sings(&out, 24_000 + edge + late, hz_of(67.0), "G4 from its frame");
    assert_sings(&out, 30_000 + late, hz_of(67.0), "G4 struck over it");
    assert_sings(&out, 50_000 + late, hz_of(64.0), "G4 let go");
    assert_sings(&out, 62_500 + late, hz_of(60.0), "all let go");
    assert_sings(&out, 80_000 + late, hz_of(59.0), "A3 bent a tone");
    let mut readings = [0.0; READINGS];
    assert!(device.readings(&mut readings));
    assert!((readings[reading::KEY] - 57.0).abs() < f32::EPSILON);
    assert!(
        (readings[reading::NOTE] - 59.0).abs() < 0.02,
        "{readings:?}"
    );
}

#[test]
fn a_held_key_sets_the_interval_in_shift_and_snap() {
    // Middle C is unison: G4 held is a fifth up, E4 a major third.
    let voice = vowel(220.0, 48_000);
    let mut shift = changer(&[("pitch", -5.0)]);
    let out = render(
        shift.as_mut(),
        &voice,
        &[(0, NoteMessage::on(67, 0.9))],
        BLOCK,
    );
    assert_sings(
        &out,
        24_000 + latency(shift.as_ref()),
        220.0 * (7.0f32 / 12.0).exp2(),
        "Shift, G4 held",
    );
    let mut snap = changer(&[("mode", 1.0)]);
    let out = render(
        snap.as_mut(),
        &voice,
        &[(0, NoteMessage::on(64, 0.9))],
        BLOCK,
    );
    assert_sings(
        &out,
        24_000 + latency(snap.as_ref()),
        hz_of(61.0),
        "Snap, E4 held: A3 up a major third is C#4",
    );
    // ⚠ A strike at velocity 0 is a release, as MIDI has it.
    let mut keys = Keys::default();
    keys.press(60);
    keys.press(64);
    keys.release(64);
    assert_eq!(keys.newest(), Some(60));
    for key in 0..20 {
        keys.press(key);
    }
    assert_eq!(keys.count, HELD_KEYS, "the oldest pushed out");
    assert_eq!(keys.newest(), Some(19));
    let mut device = VoiceChanger::new(registry::find("voice_changer").expect("on the roster"));
    device.hear(NoteMessage::on(70, 0.5));
    device.hear(NoteMessage::on(70, 0.0));
    assert_eq!(device.keys.newest(), None);
}

#[test]
fn formant_and_link_reach_the_engine_and_the_readings_say_so() {
    let voice = vowel(220.0, 36_000);
    let mut device = changer(&[("pitch", 5.0), ("formant", 3.0)]);
    let _ = render(device.as_mut(), &voice, &[], BLOCK);
    let mut readings = [0.0; READINGS];
    assert!(device.readings(&mut readings));
    assert!(
        (readings[reading::HEARD_HZ] - 220.0).abs() < 1.0,
        "{readings:?}"
    );
    let sung = 220.0 * (5.0f32 / 12.0).exp2();
    assert!(
        (readings[reading::SUNG_HZ] - sung).abs() < 1.0,
        "{readings:?}"
    );
    assert!(
        (readings[reading::SHIFT] - 5.0).abs() < 0.05,
        "{readings:?}"
    );
    assert!(
        (readings[reading::FORMANT] - 3.0).abs() < 1e-3,
        "{readings:?}"
    );
    assert!((readings[reading::VOICED] - 1.0).abs() < f32::EPSILON);
    assert!((readings[reading::KEY] + 1.0).abs() < f32::EPSILON);
    assert!(
        (readings[reading::LATENCY_MS] - 40.8125).abs() < 1e-3,
        "{readings:?}"
    );
    assert!((readings[reading::NOTE] - note_of(sung)).abs() < 0.05);
    // Linked, the formants go with the pitch as well: 3 + 5.
    let mut linked = changer(&[("pitch", 5.0), ("formant", 3.0), ("formant_link", 1.0)]);
    let _ = render(linked.as_mut(), &voice, &[], BLOCK);
    assert!(linked.readings(&mut readings));
    assert!(
        (readings[reading::FORMANT] - 8.0).abs() < 1e-3,
        "{readings:?}"
    );
    // Unvoiced, nothing is read.
    let mut quiet = changer(&[("pitch", 5.0)]);
    let _ = render(quiet.as_mut(), &vec![0.0; 12_000], &[], BLOCK);
    assert!(quiet.readings(&mut readings));
    assert_eq!(readings[reading::VOICED], 0.0);
    assert_eq!(readings[reading::HEARD_HZ], 0.0);
    assert_eq!(readings[reading::NOTE], -1.0);
}

#[test]
#[allow(clippy::cast_precision_loss)]
fn mix_blends_against_the_input_delayed_to_line_up() {
    // An input no `f32` can hold, so the dry is seen to pass in `f64`, bit for bit.
    let voice: Vec<f64> = vowel(220.0, 36_000)
        .iter()
        .enumerate()
        .map(|(n, x)| x + n as f64 * 1e-13)
        .collect();
    let mut dry_only = changer(&[("pitch", 7.0), ("mix", 0.0)]);
    let out = render(dry_only.as_mut(), &voice, &[], BLOCK);
    let late = latency(dry_only.as_ref());
    assert_eq!(bits(&out[late..]), bits(&voice[..voice.len() - late]));
    // Half and half is the two halves, sample for sample: the dry lines up with the voice.
    let mut wet_only = changer(&[("pitch", 7.0)]);
    let wet = render(wet_only.as_mut(), &voice, &[], BLOCK);
    let mut half = changer(&[("pitch", 7.0), ("mix", 50.0)]);
    let blended = render(half.as_mut(), &voice, &[], BLOCK);
    for n in late..voice.len() {
        let want = 0.5 * voice[n - late] + 0.5 * wet[n];
        assert!(
            (blended[n] - want).abs() < 1e-12,
            "{n}: {} against {want}",
            blended[n]
        );
    }
    // And Output is the level of the whole: −6 dB.
    let mut quieter = changer(&[("mix", 0.0), ("output", -6.0)]);
    let out = render(quieter.as_mut(), &voice, &[], BLOCK);
    let gain = from_db(-6.0);
    for n in late..voice.len() {
        assert!((out[n] - voice[n - late] * gain).abs() < 1e-15);
    }
}

/// How much of `hz` there is in `x`, by a Hann-windowed correlation.
#[allow(clippy::cast_precision_loss)]
fn content(x: &[f64], hz: f64) -> f64 {
    let (mut re, mut im, mut sum) = (0.0, 0.0, 0.0);
    for (n, v) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (core::f64::consts::TAU * n as f64 / x.len() as f64).cos();
        let phase = core::f64::consts::TAU * hz * n as f64 / RATE;
        re += v * w * phase.cos();
        im += v * w * phase.sin();
        sum += w;
    }
    2.0 * re.hypot(im) / sum
}

#[test]
#[allow(clippy::cast_precision_loss)]
fn drive_is_nothing_at_zero_and_grit_at_full() {
    // The stage alone: exactly nothing at 0, then harmonics the more it is driven — the second
    // (from the bias, a valve's even harmonic) as well as the third — and never past full scale.
    let sine: Vec<f64> = (0..48_000)
        .map(|n| 0.25 * (core::f64::consts::TAU * 220.0 * n as f64 / RATE).sin())
        .collect();
    let through = |amount: f64| {
        let mut stage = Drive::new(RATE);
        sine.iter()
            .map(|x| stage.run(*x, amount))
            .collect::<Vec<_>>()
    };
    assert_eq!(bits(&through(0.0)), bits(&sine));
    let mut last = 0.0;
    for amount in [0.3, 0.6, 1.0] {
        let out = through(amount);
        let steady = &out[24_000..];
        let (h1, h2, h3) = (
            content(steady, 220.0),
            content(steady, 440.0),
            content(steady, 660.0),
        );
        let (second, third) = (h2 / h1, h3 / h1);
        assert!(second > 0.01 && third > 0.01, "{amount}: {second} {third}");
        assert!(
            third > last,
            "{amount}: the grit did not grow ({third} after {last})"
        );
        last = third;
        assert!(
            steady.iter().all(|x| x.abs() < 1.0),
            "{amount}: past full scale"
        );
    }
    // Through the device: driven, the moved voice is another sound.
    let voice = vowel(220.0, 24_000);
    let clean = render(changer(&[("pitch", 3.0)]).as_mut(), &voice, &[], BLOCK);
    let driven = render(
        changer(&[("pitch", 3.0), ("drive", 100.0)]).as_mut(),
        &voice,
        &[],
        BLOCK,
    );
    assert_ne!(bits(&clean), bits(&driven));
    assert!(driven.iter().all(|x| x.is_finite() && x.abs() < 1.0));
}

#[test]
fn the_latency_is_declared_exactly_in_both_modes_and_moves_with_the_switch() {
    for (low, expected) in [(0.0, 1_959), (1.0, 642)] {
        let mut device = changer(&[("low_latency", low), ("pitch", 4.0)]);
        assert_eq!(latency(device.as_ref()), expected, "low latency {low}");
        let mut impulse = vec![0.0; 8_192];
        impulse[100] = 1.0;
        let out = render(device.as_mut(), &impulse, &[], 64);
        let loudest = out
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map(|(n, _)| n);
        assert_eq!(loudest, Some(100 + expected), "low latency {low}");
        let mut readings = [0.0; READINGS];
        assert!(device.readings(&mut readings));
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let ms = (expected as f64 * 1_000.0 / RATE) as f32;
        assert!((readings[reading::LATENCY_MS] - ms).abs() < 1e-3);
    }
    // The switch, turned on a running device, moves what it declares.
    let mut device = changer(&[]);
    device.set_param(controls::LOW_LATENCY, 1.0);
    assert_eq!(latency(device.as_ref()), 642);
    device.set_param(controls::LOW_LATENCY, 0.0);
    assert_eq!(latency(device.as_ref()), 1_959);
}

#[test]
fn notes_land_on_their_frames_however_the_block_is_cut() {
    let voice = vowel(196.0, 40_000);
    let notes = [
        (1_000, NoteMessage::on(62, 0.7)),
        (13_337, NoteMessage::on(69, 0.7)),
        (25_001, NoteMessage::off(69)),
        (33_000, NoteMessage::AllOff),
    ];
    let controls = [("mode", 2.0), ("formant", -2.0), ("drive", 30.0)];
    let whole = render(changer(&controls).as_mut(), &voice, &notes, 40_000);
    for block in [64, 333, 1_024] {
        let cut = render(changer(&controls).as_mut(), &voice, &notes, block);
        assert_eq!(bits(&cut), bits(&whole), "blocks of {block}");
    }
}

/// ⛔⛔ **D14 (the legal check of 2026-12-07, c1): a crossing counts once it has lasted, never by
/// how far past the line it is.** Snap to Scale kept the note it had while the voice stayed within
/// a tenth of a semitone past the line between two notes: a boundary moved by the note sung
/// before, which EP 2,747,074 B1 (to 2033-12-18) claims. Like Wavelyne Tune since 2026-12-05,
/// the lines stay the fixed midpoints, and a voice past one is taken over once it has stayed
/// there for 80 ms; a voice a semitone or more from its note is on another note, taken at once.
#[test]
fn a_crossing_counts_once_it_has_lasted_never_by_how_far() {
    let chromatic = 0x0fff;
    let ms = |m: u64| m * 48;
    let cross_for = ms(80);
    let mut state = Snapped::default();
    assert_eq!(snap(58.2, chromatic, &mut state, 0, cross_for), 58.0);
    // Just past the line (0.06), then back under it: the crossing ends there.
    assert_eq!(snap(58.56, chromatic, &mut state, ms(10), cross_for), 58.0);
    assert_eq!(snap(58.40, chromatic, &mut state, ms(50), cross_for), 58.0);
    // Past it again: the old note for 79 ms of staying, the new one from 80 ms on.
    assert_eq!(snap(58.56, chromatic, &mut state, ms(60), cross_for), 58.0);
    assert_eq!(snap(58.56, chromatic, &mut state, ms(139), cross_for), 58.0);
    assert_eq!(snap(58.56, chromatic, &mut state, ms(140), cross_for), 59.0);
    // And back down the same way, by time, never by how far.
    assert_eq!(snap(58.45, chromatic, &mut state, ms(150), cross_for), 59.0);
    assert_eq!(snap(58.3, chromatic, &mut state, ms(229), cross_for), 59.0);
    assert_eq!(snap(58.3, chromatic, &mut state, ms(230), cross_for), 58.0);
    // A semitone or more away: another note, at once.
    assert_eq!(snap(60.1, chromatic, &mut state, ms(231), cross_for), 60.0);
    // A tie goes up; a note the scale no longer has is let go at once.
    let mut fresh = Snapped::default();
    assert_eq!(
        snap(58.5, chromatic, &mut fresh, 0, cross_for),
        59.0,
        "a tie goes up"
    );
    let mut held = Snapped::default();
    assert_eq!(snap(58.2, chromatic, &mut held, 0, cross_for), 58.0);
    assert_eq!(
        snap(58.55, classes(0, 0), &mut held, ms(1), cross_for),
        59.0
    );
}
