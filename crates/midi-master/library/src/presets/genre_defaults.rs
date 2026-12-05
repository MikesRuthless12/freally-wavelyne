//! Every genre's default instrument per part, from the factory (TASK-234).
//!
//! ⛔⛔ **THE OWNER'S EAR CHOSE THESE.** Mike, 2026-09-30: *"the "Freally
//! Default" instruments sound like crap"*. Before this, a part with nothing
//! assigned played its genre kit's kitgen one-shots, and a style the research
//! says nothing about got a seeded draw. This table replaces both: per taxonomy
//! genre and part, a factory instrument that passed Phase 4.8's realism gates
//! and that Mike listened to in that genre. The candidates were picked by
//! `plugin/examples/genre_default_sheet.rs` (2026-10-28) and approved on
//! 2026-11-02: *"yes and they all sound good"*.
//!
//! ⚠ **It reads no style model**, so Freally Wavelyne takes it with the
//! library (TASK-237) without the dataset.
//!
//! ⚠ **The bass column is mostly the 808 Sub**, and that is the sheet's own
//! finding: when it was made the wavetable synth basses sounded an octave under
//! the written note, so none of them passed the pitch gate. They play the
//! written note since TASK-252 (`expansion::a_bass_plays_the_written_note`);
//! the table stays as the owner approved it, and a synth bass in place of an
//! 808 is his to choose by ear.
//!
//! ⚠ **31 of the taxonomy's 69 genres**: the ones the roster reaches
//! (`style_sound::taxonomy_genre`). A genre with no row answers `None`, and the
//! caller keeps the seeded draw, which no shipped model can reach.

use super::taxonomy::{Genre, Instrument, Role};

/// `(genre, [melody, counter, chords, bass])`, in the sheet's order.
#[rustfmt::skip]
pub const TABLE: &[(Genre, [Instrument; 4])] = &[
    (Genre::House, [Instrument::PluckLead, Instrument::StringPad, Instrument::ElectricPiano, Instrument::Sub808]),
    (Genre::AfroHouse, [Instrument::FluteLead, Instrument::Pluck, Instrument::ElectricPiano, Instrument::Sub808]),
    (Genre::Techno, [Instrument::SquareLead, Instrument::Pluck, Instrument::DarkPad, Instrument::Sub808]),
    (Genre::FutureBass, [Instrument::PluckLead, Instrument::Glockenspiel, Instrument::GlassPad, Instrument::Sub808]),
    (Genre::DrumAndBass, [Instrument::SawLead, Instrument::Pluck, Instrument::StringPad, Instrument::Sub808]),
    (Genre::Neurofunk, [Instrument::HardLead, Instrument::Pluck, Instrument::DarkPad, Instrument::Sub808]),
    (Genre::LiquidDnb, [Instrument::Pluck, Instrument::StringPad, Instrument::ElectricPiano, Instrument::Sub808]),
    (Genre::Jungle, [Instrument::Pluck, Instrument::ChoirPad, Instrument::StringPad, Instrument::Sub808]),
    (Genre::Breakbeat, [Instrument::SquareLead, Instrument::Pluck, Instrument::Pluck, Instrument::Sub808]),
    (Genre::UkGarage, [Instrument::PluckLead, Instrument::Glockenspiel, Instrument::ElectricPiano, Instrument::Sub808]),
    (Genre::Trap, [Instrument::Glockenspiel, Instrument::Choir, Instrument::DarkPad, Instrument::Sub808]),
    (Genre::HipHop, [Instrument::Vibraphone, Instrument::MutedGuitar, Instrument::ElectricPiano, Instrument::UprightBass]),
    (Genre::LoFiHipHop, [Instrument::MutedGuitar, Instrument::Vibraphone, Instrument::ElectricPiano, Instrument::UprightBass]),
    (Genre::Drill, [Instrument::AcousticPiano, Instrument::Strings, Instrument::ChoirPad, Instrument::Sub808]),
    (Genre::Phonk, [Instrument::AcousticPiano, Instrument::VoxChop, Instrument::DarkPad, Instrument::Sub808]),
    (Genre::Grime, [Instrument::SawLead, Instrument::Strings, Instrument::DarkPad, Instrument::Sub808]),
    (Genre::Rock, [Instrument::ElectricGuitar, Instrument::Guitar, Instrument::ElectricGuitar, Instrument::PluckBass]),
    (Genre::Metal, [Instrument::ElectricGuitar, Instrument::Strings, Instrument::ElectricGuitar, Instrument::PluckBass]),
    (Genre::Blues, [Instrument::Guitar, Instrument::ElectricGuitar, Instrument::AcousticPiano, Instrument::UprightBass]),
    (Genre::Reggaeton, [Instrument::NylonGuitar, Instrument::Marimba, Instrument::ElectricPiano, Instrument::Sub808]),
    (Genre::Afrobeats, [Instrument::Marimba, Instrument::Guitar, Instrument::ElectricPiano, Instrument::Sub808]),
    (Genre::Amapiano, [Instrument::Flute, Instrument::Saxophone, Instrument::ElectricPiano, Instrument::Sub808]),
    (Genre::Dancehall, [Instrument::Steelpan, Instrument::Brass, Instrument::Guitar, Instrument::Sub808]),
    (Genre::Latin, [Instrument::Brass, Instrument::Strings, Instrument::ElectricPiano, Instrument::Sub808]),
    (Genre::Rnb, [Instrument::GrandPiano, Instrument::Strings, Instrument::ElectricPiano, Instrument::Sub808]),
    (Genre::Soul, [Instrument::ElectricGuitar, Instrument::Wurlitzer, Instrument::ElectricPiano, Instrument::PluckBass]),
    (Genre::Jazz, [Instrument::Saxophone, Instrument::Vibraphone, Instrument::GrandPiano, Instrument::UprightBass]),
    (Genre::Funk, [Instrument::Brass, Instrument::ElectricGuitar, Instrument::Clavinet, Instrument::SlapBass]),
    (Genre::Disco, [Instrument::Strings, Instrument::Brass, Instrument::ElectricPiano, Instrument::PluckBass]),
    (Genre::Pop, [Instrument::PluckLead, Instrument::Pluck, Instrument::GrandPiano, Instrument::Sub808]),
    (Genre::Hyperpop, [Instrument::SawLead, Instrument::Glockenspiel, Instrument::Pluck, Instrument::Sub808]),
];

/// The genre's approved instrument for a pitched part, if it has a row.
#[must_use]
pub fn default_for(genre: Genre, role: Role) -> Option<Instrument> {
    let at = match role {
        Role::Melody => 0,
        Role::Counter => 1,
        Role::Chords => 2,
        Role::Bass => 3,
        Role::None => return None,
    };
    TABLE
        .iter()
        .find(|(g, _)| *g == genre)
        .map(|(_, parts)| parts[at])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::taxonomy::Family;

    /// ⛔⛔ **TASK-234'S GATE: EVERY GENRE DEFAULT IS A REAL FACTORY INSTRUMENT.**
    /// Each row's instrument serves its part (a bass is a bass), and it renders
    /// above the silence floor in its genre at the signature variation.
    #[test]
    fn every_genre_default_is_a_real_factory_instrument() {
        let mut wrong = Vec::new();
        let mut engine = synth::engine::SynthEngine::new(22_050.0);
        for (genre, parts) in TABLE {
            for (role, instrument) in [Role::Melody, Role::Counter, Role::Chords, Role::Bass]
                .into_iter()
                .zip(parts.iter().copied())
            {
                if role == Role::Bass && instrument.family() != Family::Bass {
                    wrong.push(format!("{} bass is {}", genre.name(), instrument.name()));
                }
                if !super::super::timbre::plays_a_part(instrument) {
                    wrong.push(format!(
                        "{} {role:?} is {}, which plays no part",
                        genre.name(),
                        instrument.name()
                    ));
                }
                let preset = super::super::PresetId::new(instrument, *genre, 0);
                let peak = crate::slot::render_slot_held(&mut engine, preset, 0.35, 0.15)
                    .map_or(0.0, |slot| {
                        slot.samples.iter().fold(0.0f32, |p, s| p.max(s.abs()))
                    });
                if peak < 1e-3 {
                    wrong.push(format!(
                        "{} {role:?}: {} renders silent",
                        genre.name(),
                        instrument.name()
                    ));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// ⛔ **No kit ships a kitgen oscillator voice on a melodic pad.** Each of
    /// the eleven `*-default` kits' lead, bell, bass and keys pads names the
    /// preset it was rendered from (`tools/kitgen`), and that preset is its
    /// genre's approved default for the part.
    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn every_default_kit_plays_its_genre_defaults() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/kits");
        let mut kits = 0usize;
        let mut wrong = Vec::new();
        for entry in std::fs::read_dir(dir).expect("data/kits") {
            let path = entry.expect("an entry").path();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_owned();
            if !name.ends_with("-default") {
                continue;
            }
            kits += 1;
            let manifest: serde_json::Value = serde_json::from_str(
                &std::fs::read_to_string(path.join("kit.json")).expect("kit.json"),
            )
            .expect("kit.json parses");
            for pad in manifest["pads"].as_array().expect("pads") {
                let role = match pad["lane"].as_str() {
                    Some("melody") => Role::Melody,
                    Some("counter") => Role::Counter,
                    Some("chords") => Role::Chords,
                    Some("bass") => Role::Bass,
                    _ => continue,
                };
                let Some(preset) = pad["preset"].as_str().and_then(crate::library::parse_id) else {
                    wrong.push(format!(
                        "{name} {role:?}: names no preset (an oscillator voice?)"
                    ));
                    continue;
                };
                if default_for(preset.genre, role) != Some(preset.instrument) {
                    wrong.push(format!(
                        "{name} {role:?}: {} is not {}'s default",
                        preset.instrument.name(),
                        preset.genre.name()
                    ));
                }
            }
        }
        assert_eq!(kits, 11, "the default kits moved");
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// ⚠ One row per genre, and every genre the roster reaches has one, or a
    /// style in it would keep the dice the owner asked to be rid of.
    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn every_genre_the_roster_reaches_has_one_row() {
        let mut seen = std::collections::BTreeSet::new();
        for (genre, _) in TABLE {
            assert!(seen.insert(genre.name()), "{} has two rows", genre.name());
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/genres");
        let mut missing = Vec::new();
        for entry in std::fs::read_dir(dir).expect("data/genres") {
            let path = entry.expect("an entry").path();
            let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if let Some(genre) = super::super::style_sound::taxonomy_genre(id) {
                if default_for(genre, Role::Melody).is_none() {
                    missing.push(format!("{id} -> {}", genre.name()));
                }
            }
        }
        assert!(missing.is_empty(), "no default row: {missing:?}");
    }
}
