//! ⛔⛔ **A PREVIEW BUTTON THAT PLAYS SILENCE IS WORSE THAN NO BUTTON.**
//!
//! ▶ A producer who presses play and hears nothing does not learn that the
//! device is quiet — they learn that Wavelyne is broken, and they are half right.
//! ⚠ The registry can declare an audition for any device; this is what says the
//! declaration produces sound.

use wavelyne_dsp::audition;
use wavelyne_dsp::device::{Category, Status};
use wavelyne_dsp::registry;

// ⚠ An integration test binary links the whole crate's dependency list.
use freally_library as _;
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_wavetable as _;
use wavelyne_tune as _;

const RATE: f64 = 48_000.0;

#[test]
fn every_declared_audition_actually_makes_a_sound() {
    let mut checked = 0;
    for spec in registry::ALL.iter().filter(|s| s.status == Status::Built) {
        let Some(audition) = spec.audition else {
            continue;
        };
        let rendered = audition::render(spec.type_id, RATE)
            .unwrap_or_else(|| panic!("{} declares an audition and did not render", spec.type_id));

        assert!(
            rendered.is_audible(),
            "⛔ {} renders its own demonstration as SILENCE — peak {:.6}. The \
             browser would show a play button that does nothing.",
            spec.type_id,
            rendered.peak()
        );
        assert!(
            rendered.samples.iter().all(|s| s.is_finite()),
            "{} rendered something that is not a number",
            spec.type_id
        );
        // ⛔ **Level-matched, so a producer comparing devices is comparing
        // their sound and not their gain staging.** ⚠ This is the assertion
        // that would catch `match_level` being dropped — three of the six
        // devices are respectively 34 dB over full scale and 26 dB under it,
        // and without the matching this list is unusable to compare with.
        let peak = rendered.peak();
        assert!(
            (audition::AUDITION_PEAK - peak).abs() < 1e-3,
            "{} demonstrates itself at {peak:.4}, not the common {:.4}",
            spec.type_id,
            audition::AUDITION_PEAK
        );

        let wanted = audition.frames(RATE);
        assert_eq!(
            rendered.frames(),
            wanted,
            "{} rendered {} frames for a {} ms audition",
            spec.type_id,
            rendered.frames(),
            audition.total_ms()
        );
        checked += 1;
    }
    assert!(checked >= 6, "only {checked} auditions were rendered");
}

#[test]
fn the_tail_is_where_the_sound_actually_is_for_a_struck_voice() {
    // ⛔ **The reason `hold_ms` and `tail_ms` are two numbers.** `Wavelyne FM Percussion` is
    // struck and released in 60 ms and rings for two and a half seconds; if the
    // release cut the voice off, the demonstration would be a click. ⚠ This
    // measures the second half of the buffer, which is entirely tail.
    let rendered = audition::render("fm_percussion", RATE).expect("built");
    let half = rendered.samples.len() / 2;
    let tail_peak = rendered.samples[half..]
        .iter()
        .fold(0.0_f32, |peak, s| peak.max(s.abs()));
    assert!(
        tail_peak > 1e-3,
        "sideband is silent through the whole tail it asks for — peak {tail_peak:.6}"
    );
}

#[test]
fn a_sampler_with_nothing_loaded_declares_no_audition() {
    // ⛔ **The honest half.** Four instruments cannot sound without a file, and
    // the product says so rather than offering a button that plays nothing.
    //
    // ⚠ **The drum machine (`drum_machine`, TASK-380) takes a file on a pad and needs
    // none**: its kits are its own. So it is held to the other half — it
    // demonstrates itself, audibly, with nothing loaded.
    //
    // ⚠ **Nor does Wavelyne Wavetable (TASK-661)**: its slots take a producer's own table, and
    // it plays its factory tables with none.
    let own_sounds = ["drum_machine", "wavetable"];
    let mut samplers = 0;
    for spec in registry::ALL.iter().filter(|s| s.status == Status::Built) {
        if spec.category != Category::Instrument || spec.samples.is_empty() {
            continue;
        }
        if own_sounds.contains(&spec.type_id) {
            let rendered = audition::render(spec.type_id, RATE).unwrap_or_else(|| {
                panic!("{} has its own sounds and no demonstration", spec.type_id)
            });
            assert!(
                rendered.is_audible(),
                "{} demonstrated silence",
                spec.type_id
            );
            continue;
        }
        assert!(
            spec.audition.is_none(),
            "{} needs a file loaded and yet claims it can demonstrate itself",
            spec.type_id
        );
        assert!(
            audition::render(spec.type_id, RATE).is_none(),
            "{} rendered a demonstration it has no sample for",
            spec.type_id
        );
        samplers += 1;
    }
    assert!(samplers >= 4, "only {samplers} samplers found");
}

#[test]
fn the_percussion_voices_are_not_level_calibrated_and_this_says_so() {
    // ⛔⛔ **A DEFECT THIS FEATURE FOUND, RECORDED RATHER THAN BURIED.**
    //
    // ▶ Nothing in this project had ever measured an instrument's output
    // level. The gate suite checks silence-in-silence-out with no notes, and
    // finiteness at every control extreme — neither of which listens. Rendering
    // a demonstration was the first thing that did, and it found that at their
    // defaults, at 48 kHz:
    //
    // | device     | raw peak | dBFS  |
    // |------------|----------|-------|
    // | `Wavelyne Drums`     |    52.85 |   +34 |
    // | `Wavelyne Cymbals`   |    12.04 |   +21 |
    // | `Wavelyne Modelled Synth` |     0.31 |   −10 |
    // | `Wavelyne Section Player`   |     0.32 |   −10 |
    // | `Wavelyne FM Percussion` |     0.05 |   −26 |
    //
    // ⚠ **The `Level` trims are applied and working** — `Wavelyne Drums` defaults to
    // −6 dB and `Wavelyne Cymbals` to −9. The modelled voices underneath them are simply
    // not calibrated, against full scale or against each other.
    //
    // ⛔ **This test asserts the CURRENT state, deliberately.** Retuning three
    // shipped devices changes every project that already uses them, so it is
    // the owner's call and not a silent fix. When they are calibrated this test
    // fails, and the failure is the reminder to update the table above and the
    // CHANGELOG entry that quotes it.
    let skin = audition::render_device(
        registry::build("drums", RATE, 512).expect("built").as_mut(),
        registry::find("drums")
            .and_then(|s| s.audition)
            .expect("has one"),
        RATE,
    );
    assert!(
        skin.raw_peak > 4.0,
        "skin now peaks at {:.2} rather than the 52.85 this table records — if          the percussion voices have been calibrated, update the table, the          CHANGELOG and delete this test",
        skin.raw_peak
    );
}

/// ⛔ **How loud the last tenth of a demonstration is**, against its own peak.
///
/// ⚠ Relative, because the six devices are decades apart in absolute level —
/// see the table above. A ratio is the only thing comparable across them.
fn tail_ratio(rendered: &audition::Rendered) -> f32 {
    let peak = rendered
        .samples
        .iter()
        .fold(0.0_f32, |peak, s| peak.max(s.abs()));
    if peak <= 0.0 {
        return 0.0;
    }
    let last_tenth = rendered.samples.len() - rendered.samples.len() / 10;
    let tail = rendered.samples[last_tenth..]
        .iter()
        .fold(0.0_f32, |peak, s| peak.max(s.abs()));
    tail / peak
}

#[test]
fn no_instrument_is_cut_off_while_it_is_still_sounding() {
    // ⛔⛔ **THE OWNER'S RULE, MEASURED INSTEAD OF ASSUMED.**
    //
    // ▶ *"ensure that if it calls for it that it plays a longer one shot like a
    // violin or a brass ensemble or whatever, not just like a 1 second one
    // shot, but like a 2-4 second one shot so that you can hear the ensemble or
    // the violin playing"*.
    //
    // ⛔ **The band on `total_ms` cannot express that.** `400..=6_000` passes a
    // sustaining instrument chopped at 400 ms — the exact thing being ruled
    // out — because a number in the registry says nothing about whether the
    // *sound* had finished. So this renders the audition and listens to the
    // end of it: if the last tenth is still within 30 dB of the peak, the
    // buffer ends mid-note and a producer hears a demonstration guillotined.
    //
    // ⚠ **It is deliberately a ratio, not a level.** Three of these six are
    // decades apart in absolute output (see the table above), and an absolute
    // threshold would only be re-measuring that defect.
    const STILL_SOUNDING: f32 = 0.031_6; // −30 dB relative to the peak.
    let mut checked = 0;
    for spec in registry::ALL.iter().filter(|s| s.status == Status::Built) {
        let Some(audition) = spec.audition else {
            continue;
        };
        let rendered = audition::render(spec.type_id, RATE).expect("declared");
        let ratio = tail_ratio(&rendered);
        assert!(
            ratio < STILL_SOUNDING,
            "⛔ {} is still sounding at {:.1} dB below its peak when its {} ms \
             demonstration ends — it is cut off mid-note. Lengthen `tail_ms` \
             until the sound has actually finished.",
            spec.type_id,
            20.0 * ratio.log10(),
            audition.total_ms()
        );
        checked += 1;
    }
    assert!(checked >= 6, "only {checked} auditions were listened to");
}

#[test]
fn an_instrument_that_holds_a_note_demonstrates_for_at_least_two_seconds() {
    // ⛔ **The other half of the same instruction.** A device that *holds* the
    // note is the violin-or-brass case the owner named: you cannot hear an
    // ensemble in a second. A struck voice — a hi-hat, a clap — is not, and
    // forcing four seconds of silence onto it would be worse.
    //
    // ⚠ **`hold_ms` is the checkable difference**, and it is not circular: it
    // says how long the *key is down*, while the assertion is about how long
    // the buffer is. A spec could hold a note for two seconds and render one,
    // which is precisely the cut-off this forbids.
    const HELD: u32 = 1_000;
    let mut held = 0;
    for spec in registry::ALL.iter().filter(|s| s.status == Status::Built) {
        let Some(audition) = spec.audition else {
            continue;
        };
        if audition.hold_ms < HELD {
            continue;
        }
        assert!(
            (2_000..=4_000).contains(&audition.total_ms()),
            "⛔ {} holds its note for {} ms and demonstrates for {} ms. A \
             sustaining instrument gets two to four seconds — long enough to \
             hear what it is, short enough to press twice.",
            spec.type_id,
            audition.hold_ms,
            audition.total_ms()
        );
        held += 1;
    }
    assert!(
        held >= 3,
        "⛔ only {held} instruments hold a note at all — the sustaining case \
         this rule exists for has stopped being represented, so the rule is \
         no longer being tested by anything"
    );
}
