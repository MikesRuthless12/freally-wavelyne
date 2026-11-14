//! `Wavelyne Wavetable` as a device: its controls on the roster, TASK-661's aliasing line, its
//! tables, its patch data and its notes.

use std::sync::Arc;

use wavelyne_wavetable::modulation::{Matrix, Slot, SourceId};
use wavelyne_wavetable::params::{core, filter, osc};
use wavelyne_wavetable::state::PatchState;

use super::*;
use crate::complex::Complex;
use crate::device::{Context, TimedNote, CHANNELS};
use crate::registry;

const RATE: f64 = 48_000.0;

fn device() -> Box<dyn StockDevice> {
    registry::build("wavetable", RATE, 512).expect("on the roster and built")
}

/// Render `frames` with `notes` (absolute frames) in blocks of 512; both channels.
fn play(
    device: &mut dyn StockDevice,
    notes: &[(usize, NoteMessage)],
    frames: usize,
) -> (Vec<f64>, Vec<f64>) {
    let block = 512;
    let context = Context {
        sample_rate: RATE,
        rolling: true,
        ..Context::default()
    };
    let mut scratch = vec![0.0; block * CHANNELS];
    let (mut left, mut right) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
    let mut at = 0;
    while at < frames {
        let take = block.min(frames - at);
        let here: Vec<TimedNote> = notes
            .iter()
            .filter(|(frame, _)| *frame >= at && *frame < at + take)
            .map(|(frame, message)| TimedNote {
                frame: u32::try_from(frame - at).expect("small"),
                message: *message,
            })
            .collect();
        {
            let (head, rest) = scratch.split_at_mut(block);
            let mut lanes = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &here,
                context,
            };
            device.process(&mut lanes);
        }
        left.extend_from_slice(&scratch[..take]);
        right.extend_from_slice(&scratch[block..block + take]);
        at += take;
    }
    (left, right)
}

fn index(id: &str) -> usize {
    registry::find("wavetable")
        .and_then(|spec| spec.index_of(id))
        .expect("a control")
}

#[test]
fn the_roster_carries_the_engines_controls_where_the_engine_reads_them() {
    let spec = registry::find("wavetable").expect("on the roster");
    assert_eq!(spec.params.len(), params::COUNT);
    assert_eq!(spec.name, "Wavelyne Wavetable");
    assert_eq!(index("voice_mode"), core::VOICE_MODE);
    assert_eq!(index("osc1_level"), osc::index(0, osc::LEVEL));
    assert_eq!(index("osc3_warp2_source"), osc::index(2, osc::WARP2_SOURCE));
    assert_eq!(index("sub_shape"), osc::sub(osc::SUB_SHAPE));
    assert_eq!(index("noise_pitch"), osc::noise(osc::NOISE_PITCH));
    assert_eq!(index("filter2_cutoff"), filter::index(1, filter::CUTOFF));
    assert_eq!(spec.samples.len(), SAMPLE_SLOTS.len());
    // ⚠ The browser's search finds it by what it is.
    for word in ["wavetable", "granular synth", "spectral synth", "supersaw"] {
        assert!(spec.what_it_is.contains(word), "{word}");
    }
}

/// A rectangular-window spectrum's power per bin, `n` a power of two.
fn power_spectrum(signal: &[f64]) -> Vec<f64> {
    let mut data: Vec<Complex> = signal.iter().map(|x| Complex::new(*x, 0.0)).collect();
    crate::fft::transform(&mut data);
    data.iter().map(|c| c.re * c.re + c.im * c.im).collect()
}

#[test]
fn a_saw_keeps_its_aliases_under_minus_ninety_db_across_the_mip_levels() {
    // ⛔⛔ TASK-661's Verify: aliasing under −90 dB at 48 kHz with the mipmaps.
    //
    // ▶ Each note is tuned (by the oscillator's own Coarse) onto an odd bin of a 65,536-point
    // transform, so the saw's harmonics AND everything that folds back land exactly on bins:
    // a rectangular window then separates them with no leakage at all. Aliasing is every bin up
    // to 20 kHz that is not a harmonic, summed, against the fundamental — from A0 to E9, every
    // mip level from the fullest to the last.
    const N: usize = 1 << 16;
    let mut worst = (0_u8, f64::NEG_INFINITY);
    for note in [
        21_u8, 28, 33, 40, 45, 52, 57, 64, 69, 76, 81, 88, 93, 100, 105, 112, 117,
    ] {
        let natural = 440.0 * ((f64::from(note) - 69.0) / 12.0).exp2();
        let mut bin = (natural * N as f64 / RATE).round() as usize;
        if bin.is_multiple_of(2) {
            bin += 1;
        }
        let tuned = bin as f64 * RATE / N as f64;
        let mut synth = device();
        synth.set_param(index("osc1_coarse"), 12.0 * (tuned / natural).log2());
        synth.set_param(index("osc1_random_phase"), 0.0);
        synth.settle();
        let skip = 9_600;
        let (left, _) = play(synth.as_mut(), &[(0, NoteMessage::on(note, 1.0))], skip + N);
        let spectrum = power_spectrum(&left[skip..]);
        let top = (20_000.0 * N as f64 / RATE) as usize;
        let fundamental = spectrum[bin];
        let alias: f64 = (1..=top)
            .filter(|k| k % bin != 0)
            .map(|k| spectrum[k])
            .sum();
        let db = 10.0 * (alias / fundamental).log10();
        if db > worst.1 {
            worst = (note, db);
        }
        assert!(
            db < -90.0,
            "note {note} ({tuned:.2} Hz): aliases at {db:.1} dB against the fundamental"
        );
    }
    eprintln!("worst alias: note {} at {:.1} dB", worst.0, worst.1);
}

#[test]
fn a_producers_own_table_plays_from_its_slot() {
    // A file of one frame of a sine, in the common layout.
    let frame: Vec<f32> = (0..2_048)
        .map(|n| {
            #[allow(clippy::cast_possible_truncation)]
            let value = (std::f64::consts::TAU * f64::from(n) / 2_048.0).sin() as f32;
            value
        })
        .collect();
    let mut synth = device();
    synth.load_sample(
        0,
        Some(Arc::new(SampleData::from_lanes(frame.clone(), frame, RATE))),
    );
    synth.set_param(index("osc1_table"), 0.0);
    let (left, _) = play(synth.as_mut(), &[(0, NoteMessage::on(69, 1.0))], 24_000);
    let spectrum = power_spectrum(&left[24_000 - 16_384..]);
    let peak = spectrum[1..8_192]
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(k, _)| k + 1);
    let hz = peak as f64 * RATE / 16_384.0;
    assert!((hz - 440.0).abs() < 3.0, "{hz}");
    // ⚠ And with no file, "From File" is silence, not a crash.
    let mut empty = device();
    empty.set_param(index("osc1_table"), 0.0);
    let (left, _) = play(empty.as_mut(), &[(0, NoteMessage::on(69, 1.0))], 4_800);
    assert!(left.iter().all(|x| *x == 0.0));
}

#[test]
fn the_patch_data_round_trips_and_a_hostile_block_is_refused() {
    let cutoff = u16::try_from(filter::index(0, filter::CUTOFF)).expect("small");
    let state = PatchState {
        matrix: Matrix::new(vec![Slot {
            source: SourceId::ENV1,
            destination: cutoff,
            amount: 0.5,
            curve: 0.0,
            aux: SourceId::NONE,
            bipolar: false,
        }])
        .expect("sound"),
        ..PatchState::default()
    };
    let mut synth = device();
    assert!(synth.recipe_leaves_out().is_none());
    assert!(synth.load_state(&state.encode()));
    assert_eq!(synth.recipe_leaves_out(), Some("wavetablePatch"));
    // A hostile block is refused, and what it had stays.
    let mut broken = state.encode();
    broken.truncate(broken.len() - 1);
    assert!(!synth.load_state(&broken));
    assert!(!synth.load_state(b"not a patch at all"));
    assert_eq!(synth.recipe_leaves_out(), Some("wavetablePatch"));
}

#[test]
fn the_engines_release_neutral_is_the_note_messages_and_reads_the_velocity_back() {
    // ⛔ TASK-669: the engine reads a release's velocity back from its stretch; the neutral it
    // reads it against must be the one the stretch was made from.
    use wavelyne_wavetable::modulation::RELEASE_NEUTRAL;
    #[allow(clippy::cast_possible_truncation)]
    let neutral = RELEASE_NEUTRAL as f32;
    assert_eq!(neutral, NoteMessage::DEFAULT_RELEASE);
    for velocity in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
        let stretch = f64::from(release_stretch(velocity));
        let back = (RELEASE_NEUTRAL - 0.5 * stretch.log2()).clamp(0.0, 1.0);
        assert!(
            (back - f64::from(velocity)).abs() < 1e-6,
            "{velocity} {back}"
        );
    }
}

#[test]
fn the_drawings_load_with_the_patch_and_a_hostile_drawing_is_refused() {
    use wavelyne_wavetable::modulation::mseg::Mseg;
    use wavelyne_wavetable::modulation::shape::{Point, Shape};
    use wavelyne_wavetable::state::{Envelopes, Lfos};
    let level = u16::try_from(osc::index(0, osc::LEVEL)).expect("small");
    let matrix = Matrix::new(vec![Slot::new(SourceId(9), level, -0.5)]).expect("sound");
    let mut lfos = Lfos::default();
    lfos.drawn[1] = Shape::new(vec![
        Point::at(0.0, 1.0),
        Point {
            step: true,
            ..Point::at(0.5, -1.0)
        },
    ])
    .expect("sound");
    let mut envelopes = Envelopes::default();
    envelopes.msegs[0] = Some(Mseg::default());
    envelopes.trackers[2] = Shape::line(1.0, 0.0);
    envelopes.voice_table = vec![[0.5, -0.5]];
    let drawn = PatchState {
        matrix: matrix.clone(),
        lfos,
        envelopes,
        ..PatchState::default()
    };
    let plain = PatchState {
        matrix,
        ..PatchState::default()
    };
    let render = |state: &PatchState| {
        let mut synth = device();
        synth.set_param(index("osc1_table"), 2.0);
        synth.set_param(index("lfo2_shape"), 6.0);
        synth.set_param(index("lfo2_mode"), 1.0);
        synth.set_param(index("lfo2_rate"), 3.0);
        assert!(synth.load_state(&state.encode()));
        assert_eq!(synth.recipe_leaves_out(), Some("wavetablePatch"));
        let (left, _) = play(synth.as_mut(), &[(0, NoteMessage::on(69, 1.0))], 24_000);
        (synth, left)
    };
    let (mut synth, with_drawing) = render(&drawn);
    let (_, with_sine) = render(&plain);
    // The square drawn into LFO 2 is not the sine it plays undrawn.
    let difference: f64 = with_drawing
        .iter()
        .zip(&with_sine)
        .map(|(a, b)| (a - b).abs())
        .sum();
    assert!(difference > 1.0, "{difference}");
    // A drawing that is not whole is refused, and the synth keeps what it had.
    let mut bytes = drawn.encode();
    let at = bytes
        .windows(4)
        .position(|tag| tag == b"LFOS")
        .expect("an LFOS section");
    bytes[at + 8] = 200;
    assert!(!synth.load_state(&bytes));
    assert_eq!(synth.recipe_leaves_out(), Some("wavetablePatch"));
}

#[test]
fn it_counts_its_voices_and_lets_every_note_up() {
    let mut synth = device();
    synth.set_param(index("env1_release"), 10.0);
    let chord = [
        (0, NoteMessage::on(60, 0.8)),
        (0, NoteMessage::on(64, 0.8)),
        (0, NoteMessage::on(67, 0.8)),
    ];
    play(synth.as_mut(), &chord, 1_024);
    let mut readings = [0.0; READINGS];
    assert!(synth.readings(&mut readings));
    assert!((readings[reading::VOICES] - 3.0).abs() < f32::EPSILON);
    let (left, _) = play(synth.as_mut(), &[(0, NoteMessage::AllOff)], 9_600);
    assert!(left[4_800..].iter().all(|x| *x == 0.0));
    synth.readings(&mut readings);
    assert_eq!(readings[reading::VOICES], 0.0);
}

/// A held tone of a few harmonics on `hz`, `seconds` long, at 48 kHz, as a sample.
fn tone_sample(hz: f64, seconds: f64) -> Arc<SampleData> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (seconds * RATE) as usize;
    let lane: Vec<f32> = (0..frames)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let t = n as f64 / RATE;
            let x = 0.4 * (std::f64::consts::TAU * hz * t).sin()
                + 0.2 * (std::f64::consts::TAU * 2.0 * hz * t).sin()
                + 0.1 * (std::f64::consts::TAU * 3.0 * hz * t).sin();
            #[allow(clippy::cast_possible_truncation)]
            let narrowed = x as f32;
            narrowed
        })
        .collect();
    Arc::new(SampleData::from_lanes(lane.clone(), lane, RATE))
}

/// The loudest bin's frequency in `signal`'s last 16,384 samples.
fn loudest_hz(signal: &[f64]) -> f64 {
    let spectrum = power_spectrum(&signal[signal.len() - 16_384..]);
    let peak = spectrum[1..8_192]
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(k, _)| k + 1);
    peak as f64 * RATE / 16_384.0
}

#[test]
fn a_sample_in_an_oscillators_spectral_slot_plays_at_the_notes_pitch() {
    // ⛔ TASK-666 through the whole synth: the slot is routed by its id, the sample analysed
    // there, and the Spectral kind plays it at the note — a fifth up from the sample's own A3 is
    // E4, its loudest partial the fundamental moved.
    let mut synth = device();
    let slot = SAMPLE_SLOTS
        .iter()
        .position(|slot| slot.id == "osc1_spectral")
        .expect("osc 1's spectral slot");
    synth.load_sample(slot, Some(tone_sample(220.0, 2.0)));
    synth.set_param(index("osc1_kind"), 4.0);
    synth.set_param(index("osc1_spectral_loop"), 1.0);
    let (left, _) = play(synth.as_mut(), &[(0, NoteMessage::on(64, 1.0))], 40_000);
    let hz = loudest_hz(&left);
    assert!((hz - 329.6).abs() < 4.0, "{hz}");
    // ⚠ The table slots are untouched by it: osc 1's table is still its factory one.
    let mut table = device();
    table.load_sample(slot, Some(tone_sample(220.0, 2.0)));
    let (left, _) = play(table.as_mut(), &[(0, NoteMessage::on(64, 1.0))], 9_600);
    assert!(left.iter().any(|x| x.abs() > 0.01));
    // An empty slot is no sample: the kind plays its harmonic series.
    let mut empty = device();
    empty.load_sample(slot, None);
    empty.set_param(index("osc1_kind"), 4.0);
    let (left, _) = play(empty.as_mut(), &[(0, NoteMessage::on(69, 1.0))], 24_000);
    assert!((loudest_hz(&left) - 440.0).abs() < 4.0);
}

#[test]
fn the_patchs_image_reaches_every_oscillators_spectral_kind() {
    // An image whose only lit row is harmonic 3, in a patch; the oscillator reading it plays
    // that harmonic loudest.
    use wavelyne_wavetable::state::{Spectral, SpectralImage, IMAGE_ROWS};
    let mut data = vec![0_u8; IMAGE_ROWS];
    data[2] = 255;
    let state = PatchState {
        spectral: Spectral {
            image: SpectralImage::new(1, data),
            ..Spectral::default()
        },
        ..PatchState::default()
    };
    let mut synth = device();
    assert!(synth.load_state(&state.encode()));
    assert_eq!(synth.recipe_leaves_out(), Some("wavetablePatch"));
    for oscillator in 1..=3 {
        synth.set_param(index(&format!("osc{oscillator}_on")), 0.0);
    }
    synth.set_param(index("osc2_on"), 1.0);
    synth.set_param(index("osc2_kind"), 4.0);
    synth.set_param(index("osc2_spectral_source"), 1.0);
    let (left, _) = play(synth.as_mut(), &[(0, NoteMessage::on(57, 1.0))], 24_000);
    let hz = loudest_hz(&left);
    assert!((hz - 660.0).abs() < 4.0, "{hz}");
}

#[test]
fn a_spectral_patch_sounds_the_same_at_every_block_size() {
    // ⛔ One frame a block against 512: the spectral kind's hops are the voice's own.
    let render = |block: usize| -> Vec<f64> {
        let mut synth = device();
        let slot = SAMPLE_SLOTS
            .iter()
            .position(|slot| slot.id == "osc1_spectral")
            .expect("osc 1's spectral slot");
        synth.load_sample(slot, Some(tone_sample(196.0, 1.0)));
        for (id, value) in [
            ("osc1_kind", 4.0),
            ("osc1_unison", 3.0),
            ("osc1_spectral_warp1", 1.0),
            ("osc1_spectral_warp1_amount", 30.0),
            ("osc1_spectral_filter", 1.0),
            ("osc2_on", 1.0),
            ("osc2_kind", 4.0),
            ("osc2_spectral_source", 3.0),
            ("osc2_spectral_warp2", 16.0),
            ("osc2_spectral_warp2_amount", 80.0),
            ("osc2_warp2_source", 0.0),
        ] {
            synth.set_param(index(id), value);
        }
        let notes = [
            NoteMessage::on(55, 0.9),
            NoteMessage::on(62, 0.7),
            NoteMessage::off(55),
        ];
        let context = Context {
            sample_rate: RATE,
            rolling: true,
            ..Context::default()
        };
        let frames = 12_000;
        let mut out = Vec::with_capacity(frames);
        let mut scratch = vec![0.0; block * CHANNELS];
        let mut at = 0;
        while at < frames {
            let take = block.min(frames - at);
            let here: Vec<TimedNote> = [(0, notes[0]), (700, notes[1]), (6_000, notes[2])]
                .iter()
                .filter(|(frame, _)| *frame >= at && *frame < at + take)
                .map(|(frame, message)| TimedNote {
                    frame: u32::try_from(frame - at).expect("small"),
                    message: *message,
                })
                .collect();
            let (head, rest) = scratch.split_at_mut(block);
            let mut lanes = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &here,
                context,
            };
            synth.process(&mut lanes);
            out.extend_from_slice(&head[..take]);
            at += take;
        }
        out
    };
    let whole = render(512);
    assert!(whole.iter().any(|x| x.abs() > 0.01));
    assert_eq!(render(1), whole);
    assert_eq!(render(37), whole);
}

#[test]
fn the_wheels_and_a_notes_own_expression_reach_the_voice() {
    // The pitch wheel bends: a semitone up moves A4 to B♭4.
    let mut synth = device();
    synth.set_param(index("osc1_table"), 2.0); // Basic Shapes: a sine first
    let notes = [
        (0, NoteMessage::on(69, 1.0)),
        (
            0,
            NoteMessage::Channel(Expression::Bend {
                semitones: 1.0,
                position: 0.5,
            }),
        ),
    ];
    let (left, _) = play(synth.as_mut(), &notes, 24_000);
    let spectrum = power_spectrum(&left[24_000 - 16_384..]);
    let peak = spectrum[1..8_192]
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(k, _)| k + 1);
    let hz = peak as f64 * RATE / 16_384.0;
    assert!((hz - 466.16).abs() < 3.0, "{hz}");
    assert_eq!(
        synth.note_axes(),
        NoteAxes {
            timbre: true,
            pressure: true
        }
    );
}

#[test]
fn the_device_installs_the_frequency_shifting_types() {
    // ⛔ TASK-668: the shifting types are the device's (on `crate::freqshift`), installed into the
    // engine's place for them — a 440 Hz sine through "Shift Up" with the cutoff at 320 Hz comes
    // out 300 Hz higher, not where it went in (the engine's own placeholder would pass it).
    let frame: Vec<f32> = (0..2_048)
        .map(|n| {
            #[allow(clippy::cast_possible_truncation)]
            let value = (std::f64::consts::TAU * f64::from(n) / 2_048.0).sin() as f32;
            value
        })
        .collect();
    let mut synth = device();
    synth.load_sample(
        0,
        Some(Arc::new(SampleData::from_lanes(frame.clone(), frame, RATE))),
    );
    synth.set_param(index("osc1_table"), 0.0);
    let shift_up = wavelyne_wavetable::filter::TYPE_NAMES
        .iter()
        .position(|name| *name == "Shift Up")
        .expect("a type");
    #[allow(clippy::cast_precision_loss)]
    synth.set_param(index("filter1_type"), shift_up as f64);
    synth.set_param(index("filter1_on"), 1.0);
    synth.set_param(index("filter1_cutoff"), 320.0);
    let (left, _) = play(synth.as_mut(), &[(0, NoteMessage::on(69, 1.0))], 24_000);
    let spectrum = power_spectrum(&left[24_000 - 16_384..]);
    let peak = spectrum[1..8_192]
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(k, _)| k + 1);
    #[allow(clippy::cast_precision_loss)]
    let hz = peak as f64 * RATE / 16_384.0;
    assert!((hz - 740.0).abs() < 3.0, "{hz}");
}
