//! Drum hits move in pitch (TASK-131D).
//!
//! ⛔ **Mike, 2026-08-05, twice:** "you cannot be just stuck on one line for the
//! entire drum pattern" and "hihat rolls can go up and down so can kicks, 808s,
//! snares, etc. in actual song arrangements". Measured that day: every roll note
//! in the shipped roster was written at one fixed pitch, because
//! `rolls::Roll::render` took it from `midi::gm_drum_note(lane)` — a constant.
//!
//! ⚠ **Chromatic semitones, by Mike's decision**, not scale degrees. The 808 is
//! a melodic generator and already follows the key; this is the percussion case,
//! and a pitched hat run is chromatic in practice.

use std::collections::BTreeSet;

use engine::context::SessionContext;
use engine::generators::drums::generate;
use engine::pattern::{Articulation, Lane};
use engine::StyleModel;

mod common;
use common::shipped_models as shipped;

/// The pitches a model's snare rolls actually reach.
fn roll_pitches(model: &StyleModel, seeds: u64) -> BTreeSet<u8> {
    let ctx = SessionContext {
        bars: 4,
        ..Default::default()
    };
    let mut seen = BTreeSet::new();
    for seed in 0..seeds {
        for track in generate(model, &ctx, seed) {
            if track.lane != Lane::Snare {
                continue;
            }
            for note in &track.notes {
                if note.articulation == Some(Articulation::Roll) {
                    seen.insert(note.pitch);
                }
            }
        }
    }
    seen
}

/// How far this model lets a roll travel, in semitones, if it says.
///
/// ⛔ **The authored span, not a list of ids — and that distinction is the
/// whole of this file's second bug.** The exemption below used to read
/// `id != "country-train"`, so the one genre that authors `pitchWalk: 0` was
/// excused and the **33 artists that extend it and author no `snareRoll` of
/// their own** were not: `country-train-beat-1990s-150-banjo-roll`, `country-train-beat-1990s-170-mandolin-and-fiddle`, `country-train-beat-1990s-164-clean-guitar` and the
/// rest of the bluegrass and country-train lane inherit that zero and were
/// reported as writing "a flat roll" for obeying it. The same rule the melody
/// variety gate states applies here — *the property is what is being excused,
/// so the property is what is tested* — and it also survives Phase 5's next
/// five hundred artists, which an id list would not.
fn authored_walk(model: &StyleModel) -> Option<u8> {
    model
        .blocks
        .get("drums")?
        .pointer("/snareRoll/pitchWalk")?
        .as_f64()
        .map(|walk| walk.round().clamp(0.0, 24.0) as u8)
}

#[test]
fn a_roll_climbs_and_falls_rather_than_sitting_on_one_note() {
    // ⛔ The gate for the whole task. Before it, this set had exactly one member
    // for every model on the roster.
    let models = shipped();
    let mut flat = Vec::new();

    for (id, model) in &models {
        // ⚠ **The floor is three pitches or whatever the model's own span can
        // reach, whichever is smaller.** `rolls::Roll::pitch_at` interpolates
        // across `0..=pitchWalk`, so a span of `w` can put a roll on exactly
        // `w + 1` notes and no arrangement of seeds makes it more: the six
        // models authoring `pitchWalk: 1` — `dance-pop-1990s-136-gated-saw-stab`, `dance-pop-1990s-134-supersaw-lead`,
        // `dance-pop-1990s-136-supersaw-lead-16th-note-hats`, `dance-pop-2000s-138-supersaw-lead`, `pop-2010s-125-church-organ`, `r-and-b-1990s-80-church-organ` —
        // reach two, which is a roll that moves rather than one sitting on a
        // note. A model that authors nothing still owes the full three; three
        // is what `_defaults` gives it.
        let walk = authored_walk(model);
        let floor = walk.map_or(3, |walk| usize::from(walk).saturating_add(1).min(3));
        let pitches = roll_pitches(model, 60);
        if pitches.is_empty() {
            continue;
        }
        if pitches.len() < floor {
            flat.push((id.clone(), pitches.len(), floor));
        }
        // The positive half: a model that says its snare does not pitch — a
        // train beat does not — must actually stay on one note.
        if walk == Some(0) {
            assert_eq!(
                pitches.len(),
                1,
                "{id} authors pitchWalk 0 and must stay on one note"
            );
        }
    }

    assert!(
        flat.is_empty(),
        "these models still write a flat roll, as (model, pitches reached, its own floor): {flat:?}"
    );
}

#[test]
fn how_far_a_roll_travels_is_the_artists_own_decision() {
    // ⛔ Otherwise the walk is one global effect wearing a per-artist name.
    // rage authors 8 semitones and Trap 2000s · 140 BPM · soft keys 2; if those came out the same, nothing
    // here would be per artist.
    let models = shipped();
    let span = |id: &str| -> u8 {
        let p = roll_pitches(&models[id], 120);
        p.last().copied().unwrap_or(0) - p.first().copied().unwrap_or(0)
    };

    let (wide, narrow) = (span("rage"), span("trap-2000s-140-soft-keys"));
    assert!(
        wide > narrow,
        "rage authors a wider walk than trap-2000s-140-soft-keys, got {wide} vs {narrow}"
    );
}

#[test]
fn traps_snare_plays_below_the_pitch_its_sample_was_recorded_at() {
    // `drums.snare.detuneSemis: [-2, -1]` — seven models author a tuning and
    // nothing read it. ⛔ **The register files this key under the 808**, where
    // writing it would have detuned a bassline: a wrong note rather than a
    // timbre.
    //
    // ⚠ Compared against the same model with the key taken out, because a trap
    // snare roll already walks in pitch: the claim is that every note moves by
    // one authored amount, not that the lane sits on one number.
    let trap = shipped().remove("trap").expect("trap ships");
    let mut flat = trap.clone();
    flat.blocks
        .get_mut("drums")
        .and_then(|d| d.get_mut("snare"))
        .and_then(serde_json::Value::as_object_mut)
        .expect("trap has a snare block")
        .remove("detuneSemis");

    let ctx = SessionContext {
        bars: 4,
        ..Default::default()
    };
    let snare_pitches = |model: &StyleModel, seed: u64| -> Vec<u8> {
        generate(model, &ctx, seed)
            .into_iter()
            .filter(|track| track.lane == Lane::Snare)
            .flat_map(|track| track.notes.into_iter().map(|n| n.pitch))
            .collect()
    };

    let mut offsets = std::collections::BTreeSet::new();
    for seed in 0..40u64 {
        let tuned = snare_pitches(&trap, seed);
        let plain = snare_pitches(&flat, seed);
        assert_eq!(
            tuned.len(),
            plain.len(),
            "seed {seed}: the tuning moved a hit"
        );
        let mut moved: std::collections::BTreeSet<i16> = std::collections::BTreeSet::new();
        for (a, b) in tuned.iter().zip(plain.iter()) {
            moved.insert(i16::from(*a) - i16::from(*b));
        }
        assert_eq!(
            moved.len(),
            1,
            "seed {seed}: two tunings in one take: {moved:?}"
        );
        offsets.extend(moved);
    }

    assert!(
        offsets.iter().all(|semis| (-2..=-1).contains(semis)),
        "trap's snare left its authored [-2, -1]: {offsets:?}"
    );
}

#[test]
fn a_detuned_snare_still_exports_as_the_general_midi_snare() {
    // ⛔ TASK-131D's rule, which this key has to obey: in a `.mid` a drum's note
    // number *is* which drum it is, so a tuning is an audio-domain effect. A
    // trap snare at 36 in the file would be a **kick** in the producer's rack.
    use engine::midi::pattern_to_smf;

    let trap = shipped().remove("trap").expect("trap ships");
    let ctx = SessionContext {
        bars: 4,
        ..Default::default()
    };
    let lanes = generate(&trap, &ctx, 9);
    let pattern = engine::pattern::Pattern {
        id: "detune".into(),
        part: engine::pattern::Part::Drums,
        artist_id: "trap".into(),
        seed: 9,
        song_seed: 9,
        bars: ctx.bars,
        bpm: ctx.bpm,
        time_sig_num: ctx.time_sig_num,
        time_sig_den: ctx.time_sig_den,
        key_root: ctx.key_root,
        scale: engine::pattern::Scale::NaturalMinor,
        lanes,
        ppq: engine::pattern::PPQ,
        clip_region: None,
        loop_region: None,
        mood: None,
    };

    let bytes = pattern_to_smf(&pattern);
    let parsed = midly::Smf::parse(&bytes).expect("our own output must parse");
    let gm_snare = engine::midi::gm_drum_note(Lane::Snare);
    let mut snares = 0;
    for track in &parsed.tracks {
        for event in track {
            if let midly::TrackEventKind::Midi {
                message: midly::MidiMessage::NoteOn { key, vel },
                ..
            } = event.kind
            {
                if vel.as_int() > 0 && key.as_int() == gm_snare {
                    snares += 1;
                }
            }
        }
    }
    assert!(
        snares > 0,
        "the detuned snare did not reach the file as GM 38"
    );
}
