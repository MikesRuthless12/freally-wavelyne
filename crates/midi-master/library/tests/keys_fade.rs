//! ⛔ **A struck Ivory Hall key's tone darkens as its note dies** (Mike,
//! 2026-10-12): *"what about Ivory Hall Instruments like the 'Trap Ancient
//! Zither' and 'Trap Brass Hammer', do those all carry those same fixes"*. See
//! `presets::expansion::keys_darken_as_they_die`.

use freally_library::audition::{preset_seed, NoteEvent, NoteRenderer};
use freally_library::presets::{
    expansion, Articulation, Family, Genre, Instrument, PianoVoice, PresetId, Tone,
};

const SR: f32 = 48_000.0;

/// The share of a 4096-sample window's energy above 1 kHz.
fn bright(window: &[f32]) -> f32 {
    let mag = synth::fft::magnitude_spectrum(window);
    let corner = (1000.0 * window.len() as f32 / SR) as usize;
    let (mut above, mut all) = (0.0f64, 0.0f64);
    for (k, &m) in mag.iter().enumerate().skip(1) {
        let e = f64::from(m * m);
        all += e;
        if k >= corner {
            above += e;
        }
    }
    (above / all) as f32
}

fn instrument(name: &str) -> Instrument {
    *Instrument::ALL.iter().find(|i| i.name() == name).unwrap()
}

/// Measured on a firm, held C4: each kept 1.01–1.15 of its strike's brightness
/// two seconds in; now 0.06–0.24.
#[test]
fn a_struck_key_loses_its_buzz_as_it_dies() {
    let note = [NoteEvent {
        at: 0.0,
        hold: 2.4,
        pitch: 60,
        velocity: 100,
    }];
    for name in [
        "Brass Hammer",
        "Ancient Zither",
        "Steel Hammer",
        "Tack Hammer",
    ] {
        let id = PresetId::new(instrument(name), Genre::Trap, 0);
        let left = NoteRenderer::new(SR)
            .render_patch(&id.build(), preset_seed(id), &note, &[], 0.1)
            .left;
        let at = |t: f32| &left[(t * SR) as usize..(t * SR) as usize + 4096];
        let (strike, two) = (bright(at(0.02)), bright(at(2.0)));
        assert!(
            two < strike * 0.35,
            "Trap {name} kept {:.2} of its strike's brightness two seconds in",
            two / strike
        );
    }
}

/// An organ, a bellows, an electric piano held at half and a piano that swells
/// are built exactly as they were: their notes do not die, or their onset is
/// their own. ⚠ Decided by `expansion::struck` on the built patch — the rule
/// itself, not a copy of its numbers.
#[test]
fn a_held_or_swelling_key_is_untouched() {
    let mut untouched = 0;
    for &inst in Instrument::ALL {
        let Some(spec) = expansion::spec(inst) else {
            continue;
        };
        if spec.family != Family::Keys {
            continue;
        }
        let id = PresetId::new(inst, Genre::Trap, 0);
        let classic = id.build_with(PianoVoice::Classic);
        if expansion::struck(&classic) {
            continue;
        }
        let json = |patch: &synth::patch::Patch| serde_json::to_string(patch).unwrap();
        assert_eq!(json(&id.build()), json(&classic), "{} changed", inst.name());
        untouched += 1;
    }
    // ⚠ So an empty roster cannot pass.
    assert!(untouched > 50, "only {untouched} held or swelling keys");
}

/// The cutoff a firm strike opens to: the base, raised by the velocity's routes
/// at 0.8 and the amp envelope's at the top of the strike. The voice adds these
/// in octaves (±8 a unit), and the darkening must leave the sum where the
/// patch had it — it only takes brightness away as the note dies.
fn strike_cutoff(p: &synth::patch::Patch) -> f32 {
    use synth::modulation::{ModDest, ModSource};
    let octaves: f32 = p
        .mod_matrix
        .iter()
        .filter(|r| r.enabled && r.dest == ModDest::FilterCutoff)
        .map(|r| match r.source {
            ModSource::Velocity => 0.8 * r.amount,
            ModSource::AmpEnv => r.amount,
            _ => 0.0,
        })
        .sum();
    p.filter.cutoff * (8.0 * octaves).exp2()
}

/// ⛔ The tone and the technique are read, not overridden (review, 2026-10-12).
/// Darkened inside the row's own build, a tone that floors the cutoff lifted the
/// lowered one back up, so the strike opened octaves past the row's; and a
/// Swell or a Legato turned the route into a filter sweep.
#[test]
fn a_tone_or_an_articulation_does_not_undo_the_strike() {
    let brass = instrument("Brass Hammer");
    for tone in [
        Tone::Natural,
        Tone::Dark,
        Tone::Bright,
        Tone::Warm,
        Tone::Soft,
    ] {
        let id = PresetId {
            tone,
            ..PresetId::new(brass, Genre::Trap, 0)
        };
        let (was, now) = (
            strike_cutoff(&id.build_with(PianoVoice::Classic)),
            strike_cutoff(&id.build()),
        );
        assert!(
            (now / was).log2().abs() < 0.01,
            "{tone:?} Brass Hammer struck at {now:.0} Hz where its row strikes at {was:.0}"
        );
    }
    for articulation in [Articulation::Swell, Articulation::Legato] {
        let id = PresetId {
            articulation,
            ..PresetId::new(brass, Genre::Trap, 0)
        };
        assert_eq!(
            serde_json::to_string(&id.build()).unwrap(),
            serde_json::to_string(&id.build_with(PianoVoice::Classic)).unwrap(),
            "{articulation:?} Brass Hammer was darkened"
        );
    }
}
