//! ⛔ **The grand rings out like Mike's reference** (2026-10-12): a recorded
//! grand's middle C, given as *"how a piano should sound completely for about 7
//! seconds and fading all the way to the end of the waveform"*. See
//! `synth::piano::PianoParams::repedal` and `audition::RING_OUT_TAIL_SECS`.

use freally_library::audition::{self, preset_seed, NoteEvent, NoteRenderer};
use freally_library::presets::{Genre, Instrument, PresetId};

const SR: f32 = 48_000.0;

/// The reference's level every half second from 0.5 s to 6 s, in dB under its
/// loudest 85 ms. Measured off the recording, which is not in the repository.
const REFERENCE: [f32; 12] = [
    -7.0, -11.0, -15.0, -19.0, -22.0, -24.0, -26.0, -28.0, -31.0, -35.0, -38.0, -40.0,
];

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt()
}

#[test]
fn a_held_grand_note_decays_like_the_reference() {
    let id = PresetId::new(Instrument::GrandPiano, Genre::Trap, 0);
    let note = [NoteEvent {
        at: 0.0,
        hold: 7.0,
        pitch: 60,
        velocity: 100,
    }];
    let left = NoteRenderer::new(SR)
        .render_patch(&id.build(), preset_seed(id), &note, &[], 0.5)
        .left;
    let at = |t: f32| rms(&left[(t * SR) as usize..(t * SR) as usize + 4096]);
    let loudest = (0..8).map(|i| at(i as f32 * 0.04)).fold(0.0f32, f32::max);
    let ours: Vec<f32> = (1..=12)
        .map(|i| 20.0 * (at(i as f32 * 0.5) / loudest).log10())
        .collect();
    let error = (ours
        .iter()
        .zip(REFERENCE)
        .map(|(a, b)| (a - b) * (a - b))
        .sum::<f32>()
        / 12.0)
        .sqrt();
    // At a 3 s T60 (before) it was 5.6 dB, and 8 dB short at four seconds.
    assert!(
        error < 2.5,
        "{error:.1} dB rms from the reference: {ours:?}"
    );
}

/// ⛔ A short articulation is a damped note (review, 2026-10-12): the pedal is
/// only down where a note is meant to ring.
#[test]
fn a_short_articulation_is_damped() {
    use freally_library::presets::Articulation;
    let at = |articulation| {
        PresetId {
            articulation,
            ..PresetId::new(Instrument::GrandPiano, Genre::Jazz, 0)
        }
        .build()
    };
    assert!(at(Articulation::Sustain).model.piano.repedal);
    for short in [Articulation::Staccato, Articulation::Mute] {
        assert!(!at(short).model.piano.repedal, "{short:?} rings on");
    }
    // a Pizzicato piano is a harp: its preview is not given the ring-out tail
    let harp = PresetId {
        articulation: Articulation::Pizzicato,
        ..PresetId::new(Instrument::GrandPiano, Genre::Jazz, 0)
    };
    let seconds = audition::render(harp, SR).map_or(0, |clip| clip.len()) as f32 / SR;
    assert!(
        seconds < 4.5,
        "a pizzicato piano previewed for {seconds:.2} s"
    );
}

/// ⛔ **One rule for a damped note** (Q14; Mike, 2026-11-14: *"unify"*): the
/// pedal is up for exactly the articulations `is_short` and `is_muted` name (a
/// piano's sordino is its dampers). The build kept a list of its own, which
/// left Pizzicato out, so the preview had to read the engine as well.
#[test]
fn the_damped_articulations_are_the_short_and_the_muted() {
    use freally_library::presets::Articulation;
    for &articulation in Articulation::ALL {
        let patch = PresetId {
            articulation,
            ..PresetId::new(Instrument::GrandPiano, Genre::Jazz, 0)
        }
        .build();
        assert_eq!(
            patch.model.piano.repedal,
            !(articulation.is_short() || articulation.is_muted()),
            "{articulation:?}"
        );
    }
}

/// The preview plays the whole note, and the ring-out does not lift it into
/// the clamp. Before: the dampers stopped it at 1.54 s.
#[test]
fn a_piano_preview_rings_out_and_does_not_clip() {
    for (instrument, at_least) in [
        (Instrument::GrandPiano, 7.0),
        (Instrument::UprightPiano, 5.5),
    ] {
        for genre in [Genre::Trap, Genre::Jazz] {
            let clip = audition::render(PresetId::new(instrument, genre, 0), SR).unwrap();
            // ⚠ The clip ends where the note falls under the silence floor
            // (`slot::trim_tail`), so its length is how long it sounds.
            let seconds = clip.len() as f32 / SR;
            assert!(
                seconds >= at_least,
                "{genre:?} {} sounded for {seconds:.2} s",
                instrument.name()
            );
            if instrument == Instrument::GrandPiano {
                assert!(
                    !clip.iter().any(|s| s.abs() >= 0.999),
                    "{genre:?} {} clipped",
                    instrument.name()
                );
            }
        }
    }
}
