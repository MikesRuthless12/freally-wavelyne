//! What an artist's own research says their melody should sound like.
//!
//! ## ⛔⛔ THE DATA WAS THERE AND NOTHING READ IT
//!
//! `melody.timbreHint` is authored **1,966 times across 252 distinct values** in
//! `data/` — `rhodes`, `soft_keys`, `chopped_vocal`, `warm_grand_piano`,
//! `bright_bell` — and before 2026-08-29 `grep timbreHint` over the whole
//! workspace found it only in tests. Every model's sound was drawn instead by
//! [`super::super::library::random_for_role`], which picks from all 77
//! instruments that *serve* a pitched part with no reference to the model at
//! all.
//!
//! ⛔ **What that sounded like, measured rather than guessed:**
//!
//! | model | its research says | what it loaded |
//! |---|---|---|
//! | Trap 2000s · 140 BPM · soft keys | `soft_keys` | **Hand Bell** |
//! | West Coast Club 2010s · 95 BPM · pitched vocal chop | `pitched_vocal_chop` | **Harpsichord** |
//! | Trap 2010s · 138 BPM · bright bell | `bright_bell` | Dulcimer |
//! | Trap 2010s · 140 BPM · pad | `pad` | Electric Guitar |
//!
//! Mike, listening to exactly that: *"my instruments do not sound like real
//! instruments … they sound like toys instead of real instruments, especially
//! for Trap 2000s · 140 BPM · soft keys and West Coast Club 2010s · 95 BPM · pitched vocal chop"*. The engines were never the problem — 179 of the 225
//! instruments already route to a physical model. **The wrong instrument was
//! being chosen, and then a random variation of it.**
//!
//! ## Why keywords rather than a table of 252 rows
//!
//! ⚠ **The vocabulary is compositional and the table would rot.** The hints are
//! `<modifier>_<noun>`: `dark_bell`, `bright_bell`, `detuned_bell`,
//! `warbled_bell`, `soft_bell`, `icy_bell`, `murky_bell`, `glass_bell` are eight
//! authorings of one instrument in six colours. A row per hint would need a new
//! row for the next one anybody writes; a noun table answers those eight and the
//! ninth nobody has written yet.
//!
//! ⛔ **Longest match wins, and that is load-bearing.** `grand_piano` contains
//! `piano`, `pan_flute` contains `flute`, `electric_piano` contains both
//! `electric` and `piano`. Matching the first hit found would give the pan flute
//! a concert flute and the Rhodes an electric guitar.
//!
//! ⚠ **The modifier becomes a [`Tone`], which the preset space already has.**
//! `dark_bell` is not a different instrument from `bright_bell`; it is the same
//! instrument with the tone the taxonomy already models. That is what stops this
//! module inventing a second vocabulary beside the one the library uses.

use super::taxonomy::Instrument;
use super::tone::Tone;

/// The noun in a hint, as an instrument.
///
/// ⛔ **Ordered longest first at the point of use, not here.** [`resolve`] sorts
/// by length so `grand_piano` is tried before `piano`; keeping the list in
/// readable groups is worth more than encoding the order in the ordering.
#[rustfmt::skip]
const NOUNS: &[(&str, Instrument)] = &[
    // ── Keys ────────────────────────────────────────────────────────────────
    ("grand_piano", Instrument::GrandPiano),
    ("upright_piano", Instrument::UprightPiano),
    ("honky_tonk", Instrument::HonkyTonkPiano),
    ("toy_piano", Instrument::ToyPiano),
    ("toy_keyboard", Instrument::ToyPiano),
    ("electric_piano", Instrument::ElectricPiano),
    ("acoustic_piano", Instrument::AcousticPiano),
    ("wurlitzer", Instrument::Wurlitzer),
    ("rhodes", Instrument::ElectricPiano),
    ("clavinet", Instrument::Clavinet),
    ("clav", Instrument::Clavinet),
    ("harpsichord", Instrument::Harpsichord),
    ("celesta", Instrument::Celesta),
    ("piano", Instrument::AcousticPiano),
    ("keys", Instrument::ElectricPiano),
    // ── Organs and reeds ────────────────────────────────────────────────────
    ("church_organ", Instrument::ChurchOrgan),
    ("horror_organ", Instrument::ChurchOrgan),
    ("hammond_b3", Instrument::RockOrgan),
    ("hammond_organ", Instrument::RockOrgan),
    ("rock_organ", Instrument::RockOrgan),
    ("harmonium", Instrument::Harmonium),
    ("harmonica", Instrument::Harmonica),
    ("melodica", Instrument::Melodica),
    ("bandoneon", Instrument::Bandoneon),
    ("accordion", Instrument::Accordion),
    ("organ", Instrument::Organ),
    ("b3", Instrument::RockOrgan),
    // ── Guitars and the strings played like them ────────────────────────────
    ("nylon_guitar", Instrument::NylonGuitar),
    ("acoustic_guitar", Instrument::Guitar),
    ("muted_guitar", Instrument::MutedGuitar),
    ("electric_guitar", Instrument::ElectricGuitar),
    ("baritone_guitar", Instrument::ElectricGuitar),
    ("jazz_guitar", Instrument::ElectricGuitar),
    ("pedal_steel", Instrument::ElectricGuitar),
    ("lap_steel", Instrument::ElectricGuitar),
    ("slide_guitar", Instrument::ElectricGuitar),
    // ⚠ **A driven guitar is an electric one.** These fell through to `guitar`,
    // the acoustic, so an arena-rock style's researched fuzz riff (and 24 older models' fuzz,
    // distortion and overdrive) was strummed on a steel-string (TASK-231).
    ("fuzz_guitar", Instrument::ElectricGuitar),
    ("distorted_guitar", Instrument::ElectricGuitar),
    ("overdriven_guitar", Instrument::ElectricGuitar),
    ("saturated_guitar", Instrument::ElectricGuitar),
    ("power_chord", Instrument::ElectricGuitar),
    ("rock_guitar", Instrument::ElectricGuitar),
    ("drop_tuned_gain", Instrument::ElectricGuitar),
    // ⚠ An acoustic strummed or flat-picked is the steel-string (TASK-232).
    ("acoustic_strum", Instrument::Guitar),
    ("flatpicked_acoustic", Instrument::Guitar),
    ("twelve_string", Instrument::Guitar),
    ("mandolin", Instrument::Mandolin),
    ("ukulele", Instrument::Ukulele),
    ("dulcimer", Instrument::Dulcimer),
    ("banjo", Instrument::Banjo),
    ("dobro", Instrument::Guitar),
    ("ganjo", Instrument::Banjo),
    ("sitar", Instrument::Sitar),
    ("koto", Instrument::Koto),
    ("kora", Instrument::Harp),
    ("harp", Instrument::Harp),
    ("tele", Instrument::ElectricGuitar),
    ("electrics", Instrument::ElectricGuitar),
    ("electric", Instrument::ElectricGuitar),
    ("guitars", Instrument::ElectricGuitar),
    ("guitar", Instrument::Guitar),
    ("guit", Instrument::Guitar),
    // ── Bowed ───────────────────────────────────────────────────────────────
    ("pizzicato_strings", Instrument::Strings),
    ("cinematic_strings", Instrument::Strings),
    ("string_section", Instrument::Strings),
    ("disco_strings", Instrument::Strings),
    ("ribbon_strings", Instrument::Strings),
    ("mellotron", Instrument::Strings),
    ("strings", Instrument::Strings),
    ("fiddle", Instrument::Fiddle),
    ("violin", Instrument::Violin),
    ("viola", Instrument::Viola),
    ("cello", Instrument::Cello),
    ("erhu", Instrument::Erhu),
    // ── Struck and rung ─────────────────────────────────────────────────────
    ("orchestra_bells", Instrument::Glockenspiel),
    ("glockenspiel", Instrument::Glockenspiel),
    ("church_bell", Instrument::ChurchBell),
    ("tubular_bells", Instrument::TubularBells),
    ("hand_bell", Instrument::HandBell),
    ("music_box", Instrument::MusicBox),
    ("vibraphone", Instrument::Vibraphone),
    ("xylophone", Instrument::Xylophone),
    ("marimba", Instrument::Marimba),
    ("kalimba", Instrument::Kalimba),
    ("handpan", Instrument::Handpan),
    ("steel_pan", Instrument::Steelpan),
    ("steel_drum", Instrument::Steelpan),
    ("steelpan", Instrument::Steelpan),
    ("timpani", Instrument::Timpani),
    ("chime", Instrument::Chime),
    ("bells", Instrument::Bell),
    ("bell", Instrument::Bell),
    ("gong", Instrument::Gong),
    // ── Brass and winds ─────────────────────────────────────────────────────
    ("synth_brass", Instrument::SynthBrass),
    ("brass_section", Instrument::Brass),
    ("brass_stab", Instrument::Brass),
    ("french_horn", Instrument::FrenchHorn),
    ("english_horn", Instrument::EnglishHorn),
    ("horn_section", Instrument::Brass),
    ("horn_stab", Instrument::Brass),
    ("horn_riff", Instrument::Brass),
    ("trombone", Instrument::Trombone),
    ("trumpet", Instrument::Trumpet),
    ("tuba", Instrument::Tuba),
    ("brass", Instrument::Brass),
    ("horn", Instrument::Brass),
    ("bass_clarinet", Instrument::Clarinet),
    ("clarinet", Instrument::Clarinet),
    ("baritone_sax", Instrument::Saxophone),
    ("tenor_sax", Instrument::Saxophone),
    ("alto_sax", Instrument::Saxophone),
    ("saxophone", Instrument::Saxophone),
    ("sax", Instrument::Saxophone),
    ("bassoon", Instrument::Bassoon),
    ("pan_flute", Instrument::PanFlute),
    ("shakuhachi", Instrument::Shakuhachi),
    ("piccolo", Instrument::Piccolo),
    ("recorder", Instrument::Recorder),
    ("ocarina", Instrument::Ocarina),
    ("whistle", Instrument::FluteLead),
    ("flute", Instrument::Flute),
    ("oboe", Instrument::Oboe),
    // ── Voices ──────────────────────────────────────────────────────────────
    ("pitched_vocal_chop", Instrument::VoxChop),
    ("processed_vocal", Instrument::VoxChop),
    ("chopped_vocal", Instrument::VoxChop),
    ("vocal_chop", Instrument::VoxChop),
    ("chopped_soul", Instrument::VoxChop),
    // A chopped sample played as a line is the chop the factory has (TASK-232).
    ("sample_chop", Instrument::VoxChop),
    ("memphis_chop", Instrument::VoxChop),
    ("pitched_vocal", Instrument::VoxChop),
    ("autotuned_vocal", Instrument::VocalLead),
    ("breathy_vocal", Instrument::VoxChop),
    ("stacked_vocal", Instrument::ChoirPad),
    ("vocal_stack", Instrument::ChoirPad),
    ("four_part_vocal", Instrument::ChoirPad),
    ("vocoder_choir", Instrument::Formant),
    ("vocoder_lead", Instrument::Formant),
    ("female_choir", Instrument::FemaleChoir),
    ("male_choir", Instrument::MaleChoir),
    ("boys_choir", Instrument::BoysChoir),
    ("throat_singing", Instrument::ThroatSinging),
    ("solo_soprano", Instrument::SoloSoprano),
    ("solo_tenor", Instrument::SoloTenor),
    ("tenor_lead", Instrument::SoloTenor),
    ("group_chant", Instrument::MaleChoir),
    ("shout_chant", Instrument::MaleChoir),
    ("vocal_chant", Instrument::Choir),
    ("chant_stab", Instrument::Choir),
    ("whisper", Instrument::Whisper),
    ("vocoder", Instrument::Formant),
    ("larynx_synth", Instrument::Formant),
    ("formant", Instrument::Formant),
    ("vocal_lead", Instrument::VocalLead),
    ("choir", Instrument::Choir),
    ("chant", Instrument::Choir),
    ("vocal", Instrument::VoxChop),
    ("soul", Instrument::VoxChop),
    // ── Synthesized ─────────────────────────────────────────────────────────
    ("supersaw_lead", Instrument::SuperSawLead),
    ("supersaw_stab", Instrument::SuperSawLead),
    ("supersaw", Instrument::SuperSawLead),
    ("square_lead", Instrument::SquareLead),
    ("video_game_lead", Instrument::ChipLead),
    ("chip_lead", Instrument::ChipLead),
    ("hoover_saw", Instrument::SuperSawLead),
    ("saw_lead", Instrument::SawLead),
    ("saw_pad", Instrument::WarmPad),
    ("moog_lead", Instrument::SawLead),
    ("glide_lead", Instrument::SawLead),
    ("worm_lead", Instrument::SawLead),
    ("piercing_lead", Instrument::HardLead),
    ("pluck_lead", Instrument::PluckLead),
    ("hard_lead", Instrument::HardLead),
    ("marimba_pluck", Instrument::Marimba),
    ("plucked_synth", Instrument::Pluck),
    ("pluck_synth", Instrument::Pluck),
    ("nexus_pluck", Instrument::Pluck),
    ("trance_pluck", Instrument::Pluck),
    ("string_pad", Instrument::StringPad),
    ("glass_pad", Instrument::GlassPad),
    ("choir_pad", Instrument::ChoirPad),
    ("warm_pad", Instrument::WarmPad),
    ("drone_pad", Instrument::DronePad),
    ("dark_pad", Instrument::DarkPad),
    ("evolving", Instrument::EvolvingPad),
    ("granular", Instrument::EvolvingPad),
    ("atmosphere", Instrument::Atmosphere),
    ("texture", Instrument::Texture),
    ("sequence", Instrument::Arp),
    ("ostinato", Instrument::Arp),
    ("arp", Instrument::Arp),
    ("drone", Instrument::Drone),
    ("sweep", Instrument::Sweep),
    ("riser", Instrument::Riser),
    ("stab", Instrument::Stab),
    ("lead", Instrument::SawLead),
    ("synth", Instrument::SawLead),
    ("saw", Instrument::SawLead),
    ("pluck", Instrument::Pluck),
    ("pad", Instrument::WarmPad),
    // ── The bass family, which this table did not name at all ────────────
    //
    // ⛔⛔ **NOT ONE BASS INSTRUMENT WAS IN HERE.** The vocabulary was built
    // from `melody.timbreHint`, which is the only hint the research authors —
    // 1,237 models spell out a melody timbre and **zero** spell out a bass one.
    // So `resolve` could never answer a bass hint even if one existed, and
    // `hinted()` fell straight through to the seeded draw for every model in the
    // library. Mike, 2026-09-01: *"if the baseline for an artist/producer calls
    // for a reese bass, can we use that in there as well instead of always using
    // just 808s"* — it could not, and now it can.
    //
    // ⚠ **Longest-match keeps these apart from the melodic words above.**
    // `bass_clarinet` and `bassoon` both contain `bass`, and both are longer
    // than it, so the resolver's own rule already prefers them.
    ("upright_bass", Instrument::UprightBass),
    ("double_bass", Instrument::UprightBass),
    ("acoustic_bass", Instrument::UprightBass),
    ("slap_bass", Instrument::SlapBass),
    ("reese_bass", Instrument::ReeseBass),
    // ⛔⛔ **NO BARE `reese` OR `sub`, BECAUSE THE MATCHER IS A SUBSTRING SWEEP.**
    // `resolve` asks `hint.contains(word)`, so a two-word noun matches inside a
    // longer hint that means something else entirely. `("reese", ReeseBass)`
    // caught **`melody.timbreHint = "reese_stab"`** on `neurofunk-1990s-175-reese-stab`,
    // `uk-garage-1990s-127-reese-stab` and `jump-up-dnb` — a Reese-flavoured STAB, which is a lead
    // sound — and put a bass instrument on the melody lane of all three. Before
    // these bass nouns existed the hint matched nothing and fell through to the
    // genre palette, which was right.
    //
    // ⚠ **`sub` was the same trap one hint away**: any future `subtle_pad` or
    // `submarine_drone` would have resolved to a Sub Bass.
    //
    // ⚠ The explicit spellings stay — `reese_bass` and `sub_bass` say which
    // instrument they mean, and `resolve` prefers the longest match anyway, so a
    // real bass hint still lands.
    ("growl_bass", Instrument::GrowlBass),
    ("wobble_bass", Instrument::WobbleBass),
    ("wobble", Instrument::WobbleBass),
    ("acid_bass", Instrument::AcidBass),
    ("donk_bass", Instrument::DonkBass),
    ("hard_bass", Instrument::HardBass),
    ("fm_bass", Instrument::FmBass),
    ("pluck_bass", Instrument::PluckBass),
    ("sub_bass", Instrument::SubBass),
    // ── The research's bass types (TASK-231): `sub`, `808`, `reese`, `upright`,
    // `electric` and `synth`, each spelled with `_bass` for the reason above.
    //
    // ⚠ An electric bass is a fingered string, which is `PluckBass` (the slap
    // is the same string struck at the bridge; `engine_map` says so). Before
    // this, `electric_bass` matched `electric` and loaded an electric GUITAR.
    ("electric_bass", Instrument::PluckBass),
    ("bass_guitar", Instrument::PluckBass),
    ("finger_bass", Instrument::PluckBass),
    // ⚠ A keyboard synth bass (Juno, Minimoog, OB-Xd, Voyager in the research)
    // is the analog shelf's ladder mono, not a lead.
    ("synth_bass", Instrument::LadderMono),
    ("moog_bass", Instrument::LadderMono),
    // ⚠ The drum machine's own 808, played as a bass, not the plain sine sub.
    // ⛔ No `909_bass`: the 909 has no tuned sub voice, and no researched model
    // names one, so a hint for it would load nothing (TASK-232 refuses that).
    ("808_bass", Instrument::Sub808),
];

/// The modifier in a hint, as a tone the preset space already models.
#[rustfmt::skip]
const TONES: &[(&str, Tone)] = &[
    ("dark", Tone::Dark), ("murky", Tone::Dark), ("gloom", Tone::Dark),
    ("gothic", Tone::Dark), ("horror", Tone::Dark), ("drop_tuned", Tone::Dark),
    ("bright", Tone::Bright), ("icy", Tone::Bright), ("glitter", Tone::Bright),
    ("piercing", Tone::Bright), ("squeaky", Tone::Bright), ("crosspicked", Tone::Bright),
    ("warm", Tone::Warm), ("soulful", Tone::Warm), ("tape", Tone::Warm),
    ("analog", Tone::Warm), ("smooth", Tone::Warm), ("retro", Tone::Warm),
    ("soft", Tone::Soft), ("simple", Tone::Soft), ("plain", Tone::Soft),
    ("hazy", Tone::Soft), ("smeared", Tone::Soft), ("breathy", Tone::Soft),
    ("cinematic", Tone::Epic), ("orchestra", Tone::Epic), ("surging", Tone::Epic),
    ("layered", Tone::Epic), ("stacked", Tone::Epic), ("twin", Tone::Epic),
    ("close", Tone::Intimate), ("phone_recorded", Tone::Intimate), ("muted", Tone::Intimate),
    ("gritty", Tone::Gritty), ("dirty", Tone::Gritty), ("distorted", Tone::Gritty),
    ("overdriven", Tone::Gritty), ("fuzz", Tone::Gritty), ("saturated", Tone::Gritty),
    ("crunch", Tone::Gritty), ("chunky", Tone::Gritty), ("lofi", Tone::Gritty),
    ("treated", Tone::Gritty), ("warped", Tone::Gritty), ("detuned", Tone::Gritty),
    ("airy", Tone::Airy), ("spacey", Tone::Airy), ("delay_soaked", Tone::Airy),
    ("spring_reverb", Tone::Airy), ("glass", Tone::Airy),
    ("hollow", Tone::Hollow), ("wah", Tone::Hollow), ("filtered", Tone::Hollow),
    ("gated", Tone::Hollow), ("vocoder", Tone::Hollow), ("larynx_synth", Tone::Hollow),
];

/// Hints that describe **no instrument**: a sample, a vocal delivery, a band.
///
/// ⛔ TASK-232: a hint nothing can read fails the build, so each of these is a
/// decision, written down. The research says the part is a treated sample or a
/// deejay's chat; the factory has no instrument that is that, and inventing one
/// would be a wrong sound that looks deliberate. These leave the part to the
/// genre's default, exactly as a model that authored no hint.
pub const NOT_AN_INSTRUMENT: &[&str] = &[
    "treated_sample",
    "dusty_loop",
    "drowned_sample",
    "sampled_fragment",
    "pop_sample_flip",
    "eastern_sample",
    "sample_pack_loop",
    "designed_bass",
    "octave_doubled_riff",
    "jazz_motif",
    "live_instrumentation",
    "overhead_forward_band",
    "conversational_rap",
    "deejay_chat",
    "film_dialogue",
    "industrial_texture",
];

fn normalised(hint: &str) -> String {
    hint.trim().to_ascii_lowercase().replace([' ', '-'], "_")
}

/// Whether a hint is on [`NOT_AN_INSTRUMENT`].
#[must_use]
pub fn names_no_instrument(hint: &str) -> bool {
    NOT_AN_INSTRUMENT.contains(&normalised(hint).as_str())
}

/// Whether an instrument can carry a part a hint names.
///
/// ⚠ **Wider than [`Instrument::roles`], on purpose.** The role table files the
/// arp, the stab and the chord synth as *rhythmic* and the drone as an effect,
/// so the dice never deal them; but each is a pitched synth that plays the notes
/// it is given (`generator.rs`: the stab is a saw stack, the drone shares the
/// pads' archetype). When a model's own research names one, it plays.
#[must_use]
pub fn plays_a_part(instrument: Instrument) -> bool {
    use super::taxonomy::Family;
    !instrument.roles().is_empty()
        || instrument.family() == Family::Rhythmic
        || instrument == Instrument::Drone
}

/// The instrument and colour an authored `timbreHint` names.
///
/// `None` for a hint whose noun this does not know, or one on
/// [`NOT_AN_INSTRUMENT`] — the caller falls back to the genre's default.
#[must_use]
pub fn resolve(hint: &str) -> Option<(Instrument, Tone)> {
    let hint = normalised(hint);
    if hint.is_empty() || names_no_instrument(&hint) {
        return None;
    }

    // ⛔ **Longest first.** See this module's header: `grand_piano` contains
    // `piano`, and matching the shorter one would put a concert grand's sound on
    // an upright's row for every model that spelled it out.
    let instrument = NOUNS
        .iter()
        .filter(|(word, _)| hint.contains(word))
        .max_by_key(|(word, _)| word.len())
        .map(|(_, instrument)| *instrument)?;

    let tone = TONES
        .iter()
        .filter(|(word, _)| hint.contains(word))
        .max_by_key(|(word, _)| word.len())
        .map_or(Tone::Natural, |(_, tone)| *tone);

    Some((instrument, tone))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_models_this_was_written_for() {
        // ⛔ The measured failures from the module header, as a test.
        assert_eq!(
            resolve("soft_keys"),
            Some((Instrument::ElectricPiano, Tone::Soft))
        );
        assert_eq!(
            resolve("pitched_vocal_chop"),
            Some((Instrument::VoxChop, Tone::Natural))
        );
        assert_eq!(
            resolve("bright_bell"),
            Some((Instrument::Bell, Tone::Bright))
        );
        assert_eq!(resolve("pad"), Some((Instrument::WarmPad, Tone::Natural)));
    }

    /// ⛔ TASK-1401 (the owner, 2026-12-07, *"Plain words (Recommended)"*): the voice a mouth
    /// shapes a synth's sound into is called a **larynx synth**, never by another company's
    /// registered name, and it plays what that hint always played: the formant voice, hollow.
    #[test]
    fn a_larynx_synth_is_the_formant_voice() {
        assert_eq!(
            resolve("larynx_synth"),
            Some((Instrument::Formant, Tone::Hollow))
        );
    }

    #[test]
    fn the_longest_noun_wins_over_the_one_inside_it() {
        // ⛔ Each of these contains a shorter noun that would answer differently.
        assert_eq!(
            resolve("warm_grand_piano").unwrap().0,
            Instrument::GrandPiano
        );
        assert_eq!(resolve("pan_flute").unwrap().0, Instrument::PanFlute);
        assert_eq!(
            resolve("electric_piano").unwrap().0,
            Instrument::ElectricPiano
        );
        assert_eq!(resolve("bass_clarinet").unwrap().0, Instrument::Clarinet);
        assert_eq!(resolve("church_organ").unwrap().0, Instrument::ChurchOrgan);
        assert_eq!(resolve("music_box_pluck").unwrap().0, Instrument::MusicBox);
    }

    #[test]
    fn one_instrument_in_six_colours_is_one_instrument() {
        // ⚠ The reason this is keywords rather than a row per hint.
        for (hint, tone) in [
            ("dark_bell", Tone::Dark),
            ("bright_bell", Tone::Bright),
            ("soft_bell", Tone::Soft),
            ("icy_bell", Tone::Bright),
            ("murky_bell", Tone::Dark),
            ("detuned_bell", Tone::Gritty),
        ] {
            assert_eq!(resolve(hint), Some((Instrument::Bell, tone)), "{hint}");
        }
    }

    #[test]
    fn a_hint_it_does_not_know_is_refused_rather_than_guessed() {
        // ⛔ The caller falls back to the seeded draw. Answering "the first
        // instrument in the list" would be the silent wrong sound this module
        // exists to end.
        assert_eq!(resolve("kazoo_ensemble"), None);
        assert_eq!(resolve(""), None);
        assert_eq!(resolve("   "), None);
    }

    /// ⛔ The research's bass types land on basses (TASK-231). `electric_bass`
    /// loaded an electric GUITAR before this: `electric` was the only noun in it.
    #[test]
    fn every_researched_bass_type_is_a_bass() {
        for (hint, want) in [
            ("sub_bass", Instrument::SubBass),
            ("808_bass", Instrument::Sub808),
            ("reese_bass", Instrument::ReeseBass),
            ("upright_bass", Instrument::UprightBass),
            ("electric_bass", Instrument::PluckBass),
            ("fuzz_electric_bass", Instrument::PluckBass),
            ("synth_bass", Instrument::LadderMono),
            ("analog_synth_bass", Instrument::LadderMono),
            ("moog_bass", Instrument::LadderMono),
        ] {
            let (instrument, _) = resolve(hint).unwrap_or_else(|| panic!("{hint}"));
            assert_eq!(instrument, want, "{hint}");
            assert_eq!(
                instrument.roles(),
                &[crate::presets::taxonomy::Role::Bass],
                "{hint} must serve the bass part"
            );
        }
    }

    /// ⛔ TASK-232: a hint that names a sample or a delivery is refused by
    /// decision, never guessed into an instrument.
    #[test]
    fn a_sample_or_a_delivery_names_no_instrument() {
        for hint in ["treated_sample", "Deejay Chat", "industrial-texture"] {
            assert!(names_no_instrument(hint), "{hint}");
            assert_eq!(resolve(hint), None, "{hint}");
        }
        assert!(!names_no_instrument("rhodes"));
    }

    /// ⚠ A researched stab, arp or drone plays; a riser or a drum does not.
    #[test]
    fn a_pitched_synth_carries_a_part_and_an_effect_does_not() {
        for yes in [
            Instrument::Stab,
            Instrument::Arp,
            Instrument::Chord,
            Instrument::Drone,
        ] {
            assert!(plays_a_part(yes), "{}", yes.name());
        }
        for no in [Instrument::Riser, Instrument::Texture, Instrument::Kick] {
            assert!(!plays_a_part(no), "{}", no.name());
        }
    }

    #[test]
    fn a_driven_guitar_is_an_electric_one() {
        for hint in [
            "fuzz_guitar",
            "distorted_guitar",
            "overdriven_guitar",
            "power_chord_guitar",
        ] {
            assert_eq!(
                resolve(hint).unwrap().0,
                Instrument::ElectricGuitar,
                "{hint}"
            );
        }
        assert_eq!(resolve("acoustic_guitar").unwrap().0, Instrument::Guitar);
    }

    #[test]
    fn spelling_is_normalised_the_way_the_dataset_actually_varies() {
        assert_eq!(resolve("Warm Rhodes").unwrap().0, Instrument::ElectricPiano);
        assert_eq!(resolve("warm-rhodes").unwrap().0, Instrument::ElectricPiano);
    }
}
