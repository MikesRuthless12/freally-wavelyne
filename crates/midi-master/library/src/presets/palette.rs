//! Which instruments belong in a genre, for the parts a model does not describe.
//!
//! ## ⛔⛔ THE DRAW HAD NO IDEA WHAT GENRE IT WAS DRAWING FOR
//!
//! [`super::super::library::random_for_role`] filters the 225 instruments by
//! *role* and nothing else, so all 77 that can carry a melody were equally
//! likely for every model on the roster. Measured on 2026-08-29: **Trap 2000s · 140 BPM · soft keys's
//! counter-melody was a Recorder** and **Trap 2010s · 140 BPM · pad's chords were a Solo
//! Tenor**. Mike's word for it was "toys", and he was describing a recorder.
//!
//! [`super::timbre`] fixed the parts a model's research actually describes —
//! 1,966 authored `timbreHint`s. This is for the rest: most models name a
//! timbre for their melody and nothing for the other three, so three parts in
//! four still come from a draw.
//!
//! ## Why a palette per genre rather than a table per genre
//!
//! ⚠ **Sixty-nine genres times four parts is 276 rows nobody would keep true.**
//! What actually distinguishes them is much coarser: a trap record and a drill
//! record reach for the same shelf, and a bluegrass record reaches for a
//! different one. Seven palettes cover the roster, and the genre-to-palette
//! match below is exhaustive — **the compiler refuses a new genre until somebody
//! says which shelf it plays from**, which is a stronger gate than any test.
//!
//! ⚠ **Named instruments, and the first cut of this module is why.** Filtering
//! by *family* looked like the cheaper answer and shipped two wrong sounds in
//! the same afternoon: the Keys family holds the bandoneon, so Trap 2000s · 140 BPM · soft keys's chords
//! came out a Bandoneon, and the Vocal family holds solo voices, so Trap 2010s
//! · 140 BPM · pad's came out a Whisper. A shortlist says what a producer would reach for;
//! a family says what a filing system thinks is similar.
//!
//! ⛔ **Bass is deliberately absent.** Every instrument in the Bass role is in
//! the Bass family — twelve of them, all electric — so a palette would either
//! say "Bass" for all seven or take instruments away from a part that has few
//! enough already.

use super::taxonomy::{Family, Genre, Instrument, Role};

/// The shelf a genre reaches for.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Palette {
    /// Four-on-the-floor and its neighbours: synthesized, and proud of it.
    Electronic,
    /// Trap, drill, phonk and the rest — keys, bells and chopped voices.
    HipHop,
    /// Guitars, in a room, with an amp.
    Band,
    /// Played on acoustic instruments from somewhere in particular.
    Roots,
    /// Rhodes, horns, strings and a singer.
    Soul,
    /// The same instruments played to make people move: slap, clav, brass.
    Funk,
    /// Written for an orchestra, or for a trailer pretending to have one.
    Cinematic,
    /// Pop and its dialects: whatever is on the radio, tuned bright.
    Pop,
}

/// Which palette a genre plays from.
///
/// ⛔ **Exhaustive on purpose.** A `_ =>` arm here would let a genre be added
/// with no decision made about it, and the failure would be silent: every model
/// under it drawing from the whole library again, which is the defect this
/// module exists to close.
#[must_use]
pub fn palette(genre: Genre) -> Palette {
    use Genre::*;
    match genre {
        House | DeepHouse | TechHouse | ProgressiveHouse | FutureHouse | AfroHouse
        | OrganicHouse | BigRoom | Techno | MelodicTechno | MinimalTechno | IndustrialTechno
        | Trance | UpliftingTrance | PsyTrance | Hardstyle | Hardcore | Dubstep | Riddim
        | MelodicDubstep | FutureBass | DrumAndBass | Neurofunk | LiquidDnb | Jungle
        | Breakbeat | UkGarage | Chiptune | Idm | Glitch | Experimental => Palette::Electronic,

        Trap | HipHop | LoFiHipHop | Drill | Phonk | Grime | TripHop | Downtempo => Palette::HipHop,

        Rock | Metal | Punk | Shoegaze | Blues => Palette::Band,

        Reggaeton | Afrobeats | Amapiano | Dancehall | Reggae | Latin | Bollywood => Palette::Roots,

        Rnb | Gospel | Soul | Jazz => Palette::Soul,

        Funk | Disco => Palette::Funk,

        Ambient | DarkAmbient | Cinematic | Orchestral => Palette::Cinematic,

        Pop | Kpop | Citypop | Hyperpop | Eurodance | Synthwave | Vaporwave | Chillwave => {
            Palette::Pop
        }
    }
}

/// The instruments a genre's melodic parts are drawn from.
///
/// ⛔⛔ **A CURATED SHORTLIST, NOT A FAMILY FILTER, AND THE FIRST CUT OF THIS
/// MODULE PROVES WHY.** Filtering by family was measurably better than nothing
/// and still wrong: the Keys family holds the bandoneon and the harmonium, so
/// **Trap 2000s · 140 BPM · soft keys's chords came out a Bandoneon**; the Vocal family holds solo voices,
/// so **Trap 2010s · 140 BPM · pad's were a Whisper** and Trap 2010s · 140 BPM · dark bell's a Solo Soprano. Every
/// one of those is a fine instrument somebody should be able to choose, and none
/// of them is what the app should choose *for* you.
///
/// ⚠ **This is the app choosing on the artist's behalf.** The browser still
/// lists all 225 and the dice still draws from the whole role pool — Mike's own
/// instruction for it. What is narrow here is only the default.
///
/// ⚠ **Bass is absent**, and the header says why: all twelve bass instruments
/// are already one family and one role.
#[must_use]
#[rustfmt::skip]
pub fn instruments_for(genre: Genre, role: Role) -> &'static [Instrument] {
    use Instrument::*;
    let lead: &'static [Instrument] = match palette(genre) {
        Palette::Electronic => &[
            SawLead, SquareLead, SuperSawLead, PluckLead, HardLead, ChipLead,
            Pluck, Bell, Glockenspiel, VocalLead, FluteLead,
        ],
        // ⚠ Keys, bells and a chopped voice — the three things a trap melody is
        // actually made of, and the distance between them and a recorder is the
        // whole reason this module exists.
        Palette::HipHop => &[
            ElectricPiano, AcousticPiano, Bell, Glockenspiel, Celesta, Vibraphone,
            Pluck, PluckLead, SawLead, VoxChop, MutedGuitar, Harp,
        ],
        Palette::Band => &[
            ElectricGuitar, Guitar, NylonGuitar, ElectricPiano, RockOrgan, Organ,
            Strings, Brass,
        ],
        Palette::Roots => &[
            NylonGuitar, Guitar, Marimba, Kalimba, Steelpan, Brass, Trumpet,
            Saxophone, Flute, ElectricPiano,
        ],
        Palette::Soul => &[
            ElectricPiano, GrandPiano, Wurlitzer, Clavinet, Saxophone, Trumpet,
            Brass, Vibraphone, Guitar, ElectricGuitar, Strings, VoxChop,
        ],
        Palette::Funk => &[
            Clavinet, ElectricPiano, Brass, Trumpet, Saxophone, ElectricGuitar,
            Guitar, Vibraphone, Strings, VoxChop,
        ],
        Palette::Cinematic => &[
            Strings, Violin, Cello, Flute, Oboe, Clarinet, FrenchHorn, GrandPiano,
            Celesta, Glockenspiel, Harp, Choir,
        ],
        Palette::Pop => &[
            SawLead, SuperSawLead, Pluck, PluckLead, ElectricPiano, GrandPiano,
            Bell, Glockenspiel, VocalLead, Guitar, ElectricGuitar,
        ],
    };
    let chords: &'static [Instrument] = match palette(genre) {
        Palette::Electronic => &[
            WarmPad, StringPad, GlassPad, EvolvingPad, ChoirPad, DarkPad,
            SuperSawLead, Pluck, ElectricPiano,
        ],
        Palette::HipHop => &[
            ElectricPiano, AcousticPiano, WarmPad, StringPad, ChoirPad, DarkPad,
            Strings, Organ, VoxChop, Pluck,
        ],
        Palette::Band => &[
            ElectricGuitar, Guitar, RockOrgan, Organ, ElectricPiano, AcousticPiano,
            Strings,
        ],
        Palette::Roots => &[
            NylonGuitar, Guitar, ElectricPiano, Organ, Strings, Brass, Accordion,
        ],
        Palette::Soul => &[
            ElectricPiano, GrandPiano, Wurlitzer, Organ, RockOrgan, Strings,
            ChoirPad, Guitar, Clavinet,
        ],
        Palette::Funk => &[
            Clavinet, ElectricPiano, RockOrgan, Organ, Brass, ElectricGuitar,
            Guitar, Strings,
        ],
        Palette::Cinematic => &[
            Strings, DarkStrings, StringPad, ChoirPad, Choir, GrandPiano, WarmPad,
            DronePad, Brass,
        ],
        Palette::Pop => &[
            ElectricPiano, GrandPiano, WarmPad, StringPad, ChoirPad, Guitar,
            ElectricGuitar, Strings, Pluck,
        ],
    };
    // ⛔⛔ **A BASS SHORTLIST AT LAST, AND THE HEADER USED TO ARGUE AGAINST ONE.**
    // The argument was that every bass instrument is one family and one role, so
    // narrowing could only take choices away. That is true of the *family* and
    // false of the *music*: a bluegrass model drawing a Wobble Bass and a
    // neurofunk model drawing an Upright are both wrong, and both were reachable.
    let bass: &'static [Instrument] = match palette(genre) {
        Palette::Electronic => &[SubBass, ReeseBass, GrowlBass, AcidBass, FmBass, WobbleBass, HardBass, DonkBass],
        Palette::HipHop => &[SubBass, ReeseBass, FmBass, HardBass, AcidBass],
        Palette::Band => &[UprightBass, SlapBass, PluckBass, SubBass],
        Palette::Roots => &[UprightBass, SlapBass, PluckBass, SubBass],
        Palette::Soul => &[UprightBass, PluckBass, SubBass, FmBass],
        Palette::Funk => &[SlapBass, PluckBass, UprightBass, FmBass],
        Palette::Cinematic => &[UprightBass, SubBass, PluckBass],
        Palette::Pop => &[SubBass, PluckBass, FmBass, ReeseBass, UprightBass],
    };
    // ⛔⛔ **A COUNTER HAS ITS OWN SHELF, AND THE FIRST CUT SHARED THE MELODY'S.**
    // 655 models author `countermelody.styles: sustain_pad` — the layer says of
    // itself that it is sustained — and not one lead list held a pad, a string
    // section or a choir. `preferring` then found nothing to narrow to, fell
    // back to the whole list, and answered a sustained layer with a Saw Lead.
    // `a_counter_that_says_it_is_a_pad_is_not_given_a_bell` is the gate that
    // caught it across two hundred models.
    //
    // ⚠ **The lead shelf plus what sustains**, rather than a list of its own
    // from nothing: an answering line is usually the same kind of instrument as
    // the tune, and the additions are what make the other four styles reachable.
    let counter: &'static [Instrument] = match palette(genre) {
        Palette::Electronic => &[
            SawLead, SquareLead, SuperSawLead, PluckLead, ChipLead, Pluck, Bell,
            Glockenspiel, VocalLead, WarmPad, StringPad, ChoirPad, Choir,
        ],
        Palette::HipHop => &[
            ElectricPiano, Bell, Glockenspiel, Celesta, Vibraphone, Pluck,
            PluckLead, VoxChop, MutedGuitar, Harp, WarmPad, StringPad, ChoirPad,
            Strings, Choir,
        ],
        Palette::Band => &[
            ElectricGuitar, Guitar, NylonGuitar, ElectricPiano, RockOrgan, Organ,
            Strings, Brass, StringPad, Choir,
        ],
        Palette::Roots => &[
            NylonGuitar, Guitar, Marimba, Kalimba, Steelpan, Brass, Trumpet,
            Saxophone, Flute, ElectricPiano, Strings, Choir, WarmPad,
        ],
        Palette::Soul => &[
            ElectricPiano, Wurlitzer, Clavinet, Saxophone, Trumpet, Brass,
            Vibraphone, Guitar, Strings, VoxChop, ChoirPad, Choir, StringPad,
        ],
        Palette::Funk => &[
            Clavinet, ElectricPiano, Brass, Trumpet, Saxophone, ElectricGuitar,
            Guitar, Vibraphone, Strings, VoxChop, ChoirPad,
        ],
        Palette::Cinematic => &[
            Strings, Violin, Cello, Flute, Oboe, Clarinet, FrenchHorn, Celesta,
            Glockenspiel, Harp, Choir, StringPad, ChoirPad, WarmPad,
        ],
        Palette::Pop => &[
            SawLead, SuperSawLead, Pluck, PluckLead, ElectricPiano, Bell,
            Glockenspiel, VocalLead, Guitar, ElectricGuitar, WarmPad, StringPad,
            ChoirPad, Strings,
        ],
    };
    match role {
        Role::Melody => lead,
        Role::Counter => counter,
        Role::Chords => chords,
        Role::Bass => bass,
        Role::None => &[],
    }
}

/// The shortlist narrowed to the families a part's own block asks for.
///
/// ⛔ **Falls back to the whole shortlist rather than to nothing.** A preference
/// is evidence about what a layer *is* — a `sustain_pad` counter is a pad — and
/// a genre whose shortlist holds no pad should still get a counter. Silence is
/// never the better answer to "we are not sure".
#[must_use]
pub fn preferring(shortlist: &'static [Instrument], families: &[Family]) -> Vec<Instrument> {
    if families.is_empty() {
        return shortlist.to_vec();
    }
    let narrowed: Vec<Instrument> = shortlist
        .iter()
        .copied()
        .filter(|instrument| families.contains(&instrument.family()))
        .collect();
    if narrowed.is_empty() {
        shortlist.to_vec()
    } else {
        narrowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔⛔ **NO GENRE MAY BE HANDED A BELL THAT IS NOT A BELL.**
    ///
    /// Mike, 2026-09-10: *"ensuring that the bells sounded ultra-realistic for
    /// all genres, not like a toy buzzing."* Measured the same night over every
    /// instrument in the library whose name says Bell or Chime:
    ///
    /// | | count | mean harmonicity | mean 40 dB decay |
    /// |---|---|---|---|
    /// | physically modelled (`EngineKind::Modal`) | 5 | 0.513 | 1.86 s |
    /// | wavetable default | **107** | **0.747** | **0.80 s** |
    ///
    /// A bell is *defined* by being inharmonic — a tuned tower bell rings at
    /// 1.2 and 4.2 as well as 1 and 2. The 107 are built from integer-semitone
    /// operator offsets, which are harmonic by construction, so they read as a
    /// chime-like organ tone rather than as a struck bell. **That is what a toy
    /// buzzing is.**
    ///
    /// ▶ **This is why the generators never produce one**, and it is what this
    /// test exists to keep true: the palettes name only modelled bells, so a
    /// genre cannot be given one of the 107 by a draw. They stay reachable by
    /// browsing the library or by a model naming one in `sounds`, which is a
    /// producer or an author choosing deliberately.
    ///
    /// ⚠ **Asserted over the shortlists rather than over the 107**, because
    /// re-voicing shipped instruments is the owner's call and this test must not
    /// quietly become a reason to do it.
    #[test]
    fn no_palette_offers_a_bell_that_is_not_modelled() {
        use super::super::engine_map::{engine_for, EngineChoice};
        let mut wrong = Vec::new();
        for &genre in Genre::ALL {
            for role in [Role::Melody, Role::Counter, Role::Chords] {
                for &inst in instruments_for(genre, role) {
                    let name = inst.name().to_lowercase();
                    if !name.contains("bell") && !name.contains("chime") {
                        continue;
                    }
                    // ⚠ **Matched on the variant, not on its `Debug` string.**
                    // A prefix test would allocate per instrument and would
                    // silently accept any future variant whose name happened to
                    // start "Modal".
                    if !matches!(engine_for(inst), Some(EngineChoice::Modal(_))) {
                        wrong.push(format!("{genre:?}/{role:?}: {}", inst.name()));
                    }
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "these genres can be handed a bell that is not on the modal              engine, and a wavetable bell is the 'toy buzzing' Mike reported:
  {}",
            wrong.join("
  ")
        );
    }

    /// ⛔⛔ **EVERY GENRE MUST BE ABLE TO FILL EVERY PITCHED PART.** An empty
    /// list would send that part back to the unconstrained draw — silently, and
    /// only for some genres, which is the hardest kind of this defect to spot.
    #[test]
    fn every_genre_can_fill_every_pitched_part_from_its_own_shortlist() {
        let mut empty = Vec::new();
        for &genre in Genre::ALL {
            for role in [Role::Melody, Role::Counter, Role::Chords] {
                if instruments_for(genre, role).is_empty() {
                    empty.push(format!("{genre:?}/{role:?}"));
                }
            }
        }
        assert!(empty.is_empty(), "these draw from nothing: {empty:?}");
    }

    /// ⛔⛔ **NOTHING ON A SHORTLIST MAY BE UNPITCHED.** `Role::None` covers
    /// risers, textures and percussion, and one of those on a melody is the
    /// failure `random_for_role` refuses at its own door.
    #[test]
    fn every_shortlisted_instrument_is_something_that_plays_notes() {
        for &genre in Genre::ALL {
            for role in [Role::Melody, Role::Counter, Role::Chords] {
                for instrument in instruments_for(genre, role) {
                    assert!(
                        !instrument.roles().is_empty(),
                        "{instrument:?} is on {genre:?}/{role:?} and plays no pitched part"
                    );
                }
            }
        }
    }

    /// ⛔ **Every counter shelf must hold something that sustains**, or a model
    /// whose `countermelody.styles` says `sustain_pad` gets a lead and the
    /// preference is inert. This is the gate for the defect
    /// `a_counter_that_says_it_is_a_pad_is_not_given_a_bell` found.
    #[test]
    fn every_counter_shelf_can_answer_a_sustained_layer() {
        let mut bare = Vec::new();
        for &genre in Genre::ALL {
            let sustained = instruments_for(genre, Role::Counter)
                .iter()
                .any(|i| matches!(i.family(), Family::Pad | Family::Orchestral | Family::Vocal));
            if !sustained {
                bare.push(format!("{genre:?}"));
            }
        }
        assert!(bare.is_empty(), "no sustained counter available: {bare:?}");
    }

    /// ⚠ The point of the exercise, in the cases that were measured.
    #[test]
    fn a_trap_part_is_no_longer_a_recorder_or_a_whisper() {
        let melody = instruments_for(Genre::Trap, Role::Melody);
        let chords = instruments_for(Genre::Trap, Role::Chords);
        for wrong in [
            Instrument::Recorder,
            Instrument::HandBell,
            Instrument::PanFlute,
        ] {
            assert!(!melody.contains(&wrong), "{wrong:?}");
        }
        for wrong in [
            Instrument::Whisper,
            Instrument::SoloSoprano,
            Instrument::Bandoneon,
        ] {
            assert!(!chords.contains(&wrong), "{wrong:?}");
        }
    }

    /// ⚠ …and what a cinematic part still can be, so this is not simply "no
    /// acoustic instruments anywhere".
    #[test]
    fn a_cinematic_melody_is_still_allowed_its_orchestra() {
        assert!(instruments_for(Genre::Cinematic, Role::Melody).contains(&Instrument::Violin));
        assert!(instruments_for(Genre::Jazz, Role::Chords).contains(&Instrument::ElectricPiano));
    }
}
