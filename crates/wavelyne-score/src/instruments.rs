//! Every instrument the stage can show: its identity in Handscore
//! ([`InstrumentId`]), its sound (MIDI Master's `freally_library` `Instrument`),
//! its look (`public/models/<asset>.glb`), its name, and its [`InstrumentSpec`].
//!
//! ⛔ **Data, never a rewrite.** Everything that differs between instruments —
//! range, key style, manuals, pedalboard, velocity response, sustain, family,
//! fretboard — lives in the spec, so a new instrument is a row here plus a
//! Blender model. Phase 1 ships the four pianos; the guitars and basses
//! (Phases 5–6) are already rows, so their phases add models, not types.

use freally_library::audition::NoteEvent;
use freally_library::presets::{Genre, Instrument, PresetId};

use crate::model::{
    BrassModel, FretWire, FrettedSpec, HandDrumModel, InstrumentId, InstrumentSpec, MalletModel,
    PartAssignment, PartKind, PianoModel, ReedModel, SmallPercussion, StrungModel, View, WindModel,
    PIANO_HIGH, PIANO_LOW,
};

/// Every instrument, in the picker's order.
pub const ALL: [InstrumentId; 87] = [
    InstrumentId::Piano(PianoModel::Grand),
    InstrumentId::Piano(PianoModel::Acoustic),
    InstrumentId::Piano(PianoModel::Upright),
    InstrumentId::Piano(PianoModel::HonkyTonk),
    InstrumentId::Piano(PianoModel::ElectricPiano),
    InstrumentId::Piano(PianoModel::Wurlitzer),
    InstrumentId::Piano(PianoModel::Clavinet),
    InstrumentId::Piano(PianoModel::Harpsichord),
    InstrumentId::Piano(PianoModel::Celesta),
    InstrumentId::Piano(PianoModel::ToyPiano),
    InstrumentId::Piano(PianoModel::Organ),
    InstrumentId::Piano(PianoModel::ChurchOrgan),
    InstrumentId::Piano(PianoModel::Harmonium),
    InstrumentId::Piano(PianoModel::Synth),
    InstrumentId::Guitar,
    InstrumentId::NylonGuitar,
    InstrumentId::ElectricGuitar,
    InstrumentId::MutedGuitar,
    InstrumentId::OverdrivenGuitar,
    InstrumentId::DistortionGuitar,
    InstrumentId::PluckBass,
    InstrumentId::SlapBass,
    InstrumentId::UprightBass,
    InstrumentId::Mallets(MalletModel::Marimba),
    InstrumentId::Mallets(MalletModel::Xylophone),
    InstrumentId::Mallets(MalletModel::Vibraphone),
    InstrumentId::Mallets(MalletModel::Glockenspiel),
    InstrumentId::Mallets(MalletModel::TubularBells),
    InstrumentId::Mallets(MalletModel::Timpani),
    InstrumentId::Mallets(MalletModel::Steelpan),
    InstrumentId::Mallets(MalletModel::Gong),
    InstrumentId::Mallets(MalletModel::Kalimba),
    InstrumentId::Brass(BrassModel::Trumpet),
    InstrumentId::Brass(BrassModel::Trombone),
    InstrumentId::Brass(BrassModel::FrenchHorn),
    InstrumentId::Brass(BrassModel::Tuba),
    InstrumentId::Winds(WindModel::Saxophone),
    InstrumentId::Winds(WindModel::Flute),
    InstrumentId::Winds(WindModel::Piccolo),
    InstrumentId::Winds(WindModel::Clarinet),
    InstrumentId::Winds(WindModel::Oboe),
    InstrumentId::Winds(WindModel::EnglishHorn),
    InstrumentId::Winds(WindModel::Bassoon),
    InstrumentId::Winds(WindModel::Recorder),
    InstrumentId::Winds(WindModel::PanFlute),
    InstrumentId::Winds(WindModel::Ocarina),
    InstrumentId::Winds(WindModel::Shakuhachi),
    InstrumentId::Winds(WindModel::Whistle),
    InstrumentId::Reeds(ReedModel::Accordion),
    InstrumentId::Reeds(ReedModel::Bandoneon),
    InstrumentId::Reeds(ReedModel::Melodica),
    InstrumentId::Reeds(ReedModel::Harmonica),
    InstrumentId::HandDrum(HandDrumModel::Congas),
    InstrumentId::HandDrum(HandDrumModel::Bongos),
    InstrumentId::HandDrum(HandDrumModel::Djembe),
    InstrumentId::HandDrum(HandDrumModel::Tabla),
    InstrumentId::HandDrum(HandDrumModel::Cajon),
    InstrumentId::HandDrum(HandDrumModel::Darbuka),
    InstrumentId::HandDrum(HandDrumModel::FrameDrum),
    InstrumentId::HandDrum(HandDrumModel::Handpan),
    InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::Woodblock)),
    InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::Claves)),
    InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::Triangle)),
    InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::Tambourine)),
    InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::Cowbell)),
    InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::Agogo)),
    InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::Guiro)),
    InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::Shaker)),
    InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::Castanets)),
    InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::Vibraslap)),
    InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::SleighBells)),
    InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::FingerCymbals)),
    InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::BellTree)),
    InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::TempleBlocks)),
    InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::Timbales)),
    InstrumentId::Strung(StrungModel::Ukulele),
    InstrumentId::Strung(StrungModel::Mandolin),
    InstrumentId::Strung(StrungModel::Banjo),
    InstrumentId::Strung(StrungModel::Dulcimer),
    InstrumentId::Strung(StrungModel::Sitar),
    InstrumentId::Strung(StrungModel::Koto),
    InstrumentId::Strung(StrungModel::Harp),
    InstrumentId::Strung(StrungModel::Violin),
    InstrumentId::Strung(StrungModel::Viola),
    InstrumentId::Strung(StrungModel::Cello),
    InstrumentId::Strung(StrungModel::DoubleBass),
    InstrumentId::Strung(StrungModel::Erhu),
];

impl InstrumentId {
    /// MIDI Master's instrument — the voice this one sounds with.
    pub fn library(self) -> Instrument {
        match self {
            Self::Piano(PianoModel::Grand) => Instrument::GrandPiano,
            Self::Piano(PianoModel::Acoustic) => Instrument::AcousticPiano,
            Self::Piano(PianoModel::Upright) => Instrument::UprightPiano,
            Self::Piano(PianoModel::HonkyTonk) => Instrument::HonkyTonkPiano,
            // ⚠ A stand for many sounds ([`synth_sound`]), named for the classic one.
            Self::Piano(PianoModel::Synth) => Instrument::SawLead,
            Self::Piano(PianoModel::ElectricPiano) => Instrument::ElectricPiano,
            Self::Piano(PianoModel::Wurlitzer) => Instrument::Wurlitzer,
            Self::Piano(PianoModel::Organ) => Instrument::Organ,
            Self::Piano(PianoModel::ChurchOrgan) => Instrument::ChurchOrgan,
            Self::Piano(PianoModel::Harmonium) => Instrument::Harmonium,
            Self::Piano(PianoModel::Harpsichord) => Instrument::Harpsichord,
            Self::Piano(PianoModel::Clavinet) => Instrument::Clavinet,
            Self::Piano(PianoModel::Celesta) => Instrument::Celesta,
            Self::Piano(PianoModel::ToyPiano) => Instrument::ToyPiano,
            Self::Guitar => Instrument::Guitar,
            Self::NylonGuitar => Instrument::NylonGuitar,
            Self::ElectricGuitar => Instrument::ElectricGuitar,
            Self::MutedGuitar => Instrument::MutedGuitar,
            Self::PluckBass => Instrument::PluckBass,
            Self::SlapBass => Instrument::SlapBass,
            Self::UprightBass => Instrument::UprightBass,
            Self::Mallets(MalletModel::Marimba) => Instrument::Marimba,
            Self::Mallets(MalletModel::Xylophone) => Instrument::Xylophone,
            Self::Mallets(MalletModel::Vibraphone) => Instrument::Vibraphone,
            Self::Mallets(MalletModel::Glockenspiel) => Instrument::Glockenspiel,
            Self::Mallets(MalletModel::TubularBells) => Instrument::TubularBells,
            Self::Mallets(MalletModel::Timpani) => Instrument::Timpani,
            Self::Mallets(MalletModel::Steelpan) => Instrument::Steelpan,
            Self::Mallets(MalletModel::Gong) => Instrument::Gong,
            Self::Mallets(MalletModel::Kalimba) => Instrument::Kalimba,
            Self::Brass(BrassModel::Trumpet) => Instrument::Trumpet,
            Self::Brass(BrassModel::Trombone) => Instrument::Trombone,
            Self::Brass(BrassModel::FrenchHorn) => Instrument::FrenchHorn,
            Self::Brass(BrassModel::Tuba) => Instrument::Tuba,
            Self::Winds(WindModel::Saxophone) => Instrument::Saxophone,
            Self::Winds(WindModel::Flute) => Instrument::Flute,
            Self::Winds(WindModel::Piccolo) => Instrument::Piccolo,
            Self::Winds(WindModel::Clarinet) => Instrument::Clarinet,
            Self::Winds(WindModel::Oboe) => Instrument::Oboe,
            Self::Winds(WindModel::EnglishHorn) => Instrument::EnglishHorn,
            Self::Winds(WindModel::Bassoon) => Instrument::Bassoon,
            Self::Winds(WindModel::Recorder) => Instrument::Recorder,
            Self::Winds(WindModel::PanFlute) => Instrument::PanFlute,
            Self::Winds(WindModel::Ocarina) => Instrument::Ocarina,
            Self::Winds(WindModel::Shakuhachi) => Instrument::Shakuhachi,
            Self::Winds(WindModel::Whistle) => Instrument::Whistle,
            Self::Reeds(ReedModel::Accordion) => Instrument::Accordion,
            Self::Reeds(ReedModel::Bandoneon) => Instrument::Bandoneon,
            Self::Reeds(ReedModel::Melodica) => Instrument::Melodica,
            Self::Reeds(ReedModel::Harmonica) => Instrument::Harmonica,
            Self::HandDrum(HandDrumModel::Congas) => Instrument::Conga,
            Self::HandDrum(HandDrumModel::Bongos) => Instrument::Bongo,
            Self::HandDrum(HandDrumModel::Djembe) => Instrument::Djembe,
            Self::HandDrum(HandDrumModel::Tabla) => Instrument::Tabla,
            Self::HandDrum(HandDrumModel::Cajon) => Instrument::Cajon,
            Self::HandDrum(HandDrumModel::Darbuka) => Instrument::Darbuka,
            Self::HandDrum(HandDrumModel::FrameDrum) => Instrument::FrameDrum,
            Self::HandDrum(HandDrumModel::Handpan) => Instrument::Handpan,
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Woodblock)) => {
                Instrument::Woodblock
            }
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Claves)) => Instrument::Claves,
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Triangle)) => Instrument::Triangle,
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Tambourine)) => {
                Instrument::Tambourine
            }
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Cowbell)) => Instrument::AcCowbell,
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Agogo)) => Instrument::Agogo,
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Guiro)) => Instrument::Guiro,
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Shaker)) => Instrument::AcShaker,
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Castanets)) => {
                Instrument::Castanets
            }
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Vibraslap)) => {
                Instrument::Vibraslap
            }
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::SleighBells)) => {
                Instrument::SleighBells
            }
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::FingerCymbals)) => {
                Instrument::FingerCymbals
            }
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::BellTree)) => Instrument::BellTree,
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::TempleBlocks)) => {
                Instrument::TempleBlocks
            }
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Timbales)) => Instrument::Timbale,
            Self::Strung(StrungModel::Ukulele) => Instrument::Ukulele,
            Self::Strung(StrungModel::Mandolin) => Instrument::Mandolin,
            Self::Strung(StrungModel::Banjo) => Instrument::Banjo,
            Self::Strung(StrungModel::Dulcimer) => Instrument::Dulcimer,
            Self::Strung(StrungModel::Sitar) => Instrument::Sitar,
            Self::Strung(StrungModel::Koto) => Instrument::Koto,
            Self::Strung(StrungModel::Harp) => Instrument::Harp,
            Self::Strung(StrungModel::Violin) => Instrument::Violin,
            Self::Strung(StrungModel::Viola) => Instrument::Viola,
            Self::Strung(StrungModel::Cello) => Instrument::Cello,
            Self::Strung(StrungModel::DoubleBass) => Instrument::DoubleBass,
            Self::Strung(StrungModel::Erhu) => Instrument::Erhu,
            // ⛔ MIDI Master's electric-guitar string, untouched; the scream is Handscore's
            // own amp after it (owner instructions 46 and 126).
            Self::OverdrivenGuitar | Self::DistortionGuitar => Instrument::ElectricGuitar,
        }
    }

    /// ⛔ **MIDI Master's own name, never retyped** — "Grand Piano",
    /// "Honky-Tonk Piano": a readout that can lie will. The two rock guitars are Handscore's
    /// own voices (owner instruction 126), so their names are Handscore's.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::OverdrivenGuitar => "Overdriven Guitar",
            Self::DistortionGuitar => "Distortion Guitar",
            // ⛔ The stage's own keyboard every synth sound stands on (TASK-951), not one sound.
            Self::Piano(PianoModel::Synth) => "Synth",
            _ => self.library().name(),
        }
    }

    /// The voice of Handscore's own amp it plays through after MIDI Master's string (the rock
    /// guitars, owner instruction 126); none for MIDI Master's voice alone.
    pub fn amp(self) -> Option<AmpVoice> {
        match self {
            Self::OverdrivenGuitar => Some(AmpVoice::Crunch),
            Self::DistortionGuitar => Some(AmpVoice::HighGain),
            _ => None,
        }
    }

    /// Whether it plays through Handscore's own amp ([`InstrumentId::amp`]).
    pub fn amped(self) -> bool {
        self.amp().is_some()
    }

    /// The asset id: `public/models/<id>.glb`, the picker's thumbnails, the spec's id.
    pub fn asset(self) -> &'static str {
        match self {
            Self::Piano(PianoModel::Grand) => "grand",
            Self::Piano(PianoModel::Acoustic) => "acoustic",
            Self::Piano(PianoModel::Upright) => "upright",
            Self::Piano(PianoModel::HonkyTonk) => "honkytonk",
            Self::Piano(PianoModel::Synth) => "synth",
            Self::Piano(PianoModel::ElectricPiano) => "epiano",
            Self::Piano(PianoModel::Wurlitzer) => "wurlitzer",
            Self::Piano(PianoModel::Organ) => "organ",
            Self::Piano(PianoModel::ChurchOrgan) => "churchorgan",
            Self::Piano(PianoModel::Harmonium) => "harmonium",
            Self::Piano(PianoModel::Harpsichord) => "harpsichord",
            Self::Piano(PianoModel::Clavinet) => "clavinet",
            Self::Piano(PianoModel::Celesta) => "celesta",
            Self::Piano(PianoModel::ToyPiano) => "toypiano",
            Self::Guitar => "guitar",
            Self::NylonGuitar => "nylon",
            Self::ElectricGuitar => "electric",
            Self::MutedGuitar => "muted",
            Self::PluckBass => "pluckBass",
            Self::SlapBass => "slapBass",
            Self::UprightBass => "uprightBass",
            Self::OverdrivenGuitar => "overdriven",
            Self::DistortionGuitar => "distortion",
            Self::Mallets(MalletModel::Marimba) => "marimba",
            Self::Mallets(MalletModel::Xylophone) => "xylophone",
            Self::Mallets(MalletModel::Vibraphone) => "vibraphone",
            Self::Mallets(MalletModel::Glockenspiel) => "glockenspiel",
            Self::Mallets(MalletModel::TubularBells) => "tubularbells",
            Self::Mallets(MalletModel::Timpani) => "timpani",
            Self::Mallets(MalletModel::Steelpan) => "steelpan",
            Self::Mallets(MalletModel::Gong) => "gong",
            Self::Mallets(MalletModel::Kalimba) => "kalimba",
            Self::Brass(BrassModel::Trumpet) => "trumpet",
            Self::Brass(BrassModel::Trombone) => "trombone",
            Self::Brass(BrassModel::FrenchHorn) => "frenchhorn",
            Self::Brass(BrassModel::Tuba) => "tuba",
            Self::Winds(WindModel::Saxophone) => "saxophone",
            Self::Winds(WindModel::Flute) => "flute",
            Self::Winds(WindModel::Piccolo) => "piccolo",
            Self::Winds(WindModel::Clarinet) => "clarinet",
            Self::Winds(WindModel::Oboe) => "oboe",
            Self::Winds(WindModel::EnglishHorn) => "englishhorn",
            Self::Winds(WindModel::Bassoon) => "bassoon",
            Self::Winds(WindModel::Recorder) => "recorder",
            Self::Winds(WindModel::PanFlute) => "panflute",
            Self::Winds(WindModel::Ocarina) => "ocarina",
            Self::Winds(WindModel::Shakuhachi) => "shakuhachi",
            Self::Winds(WindModel::Whistle) => "whistle",
            Self::Reeds(ReedModel::Accordion) => "accordion",
            Self::Reeds(ReedModel::Bandoneon) => "bandoneon",
            Self::Reeds(ReedModel::Melodica) => "melodica",
            Self::Reeds(ReedModel::Harmonica) => "harmonica",
            Self::HandDrum(HandDrumModel::Congas) => "congas",
            Self::HandDrum(HandDrumModel::Bongos) => "bongos",
            Self::HandDrum(HandDrumModel::Djembe) => "djembe",
            Self::HandDrum(HandDrumModel::Tabla) => "tabla",
            Self::HandDrum(HandDrumModel::Cajon) => "cajon",
            Self::HandDrum(HandDrumModel::Darbuka) => "darbuka",
            Self::HandDrum(HandDrumModel::FrameDrum) => "framedrum",
            Self::HandDrum(HandDrumModel::Handpan) => "handpan",
            // ⛔ Every small instrument its own, all on the one table (`spec().model`).
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Woodblock)) => "woodblock",
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Claves)) => "claves",
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Triangle)) => "triangle",
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Tambourine)) => "tambourine",
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Cowbell)) => "cowbell",
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Agogo)) => "agogo",
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Guiro)) => "guiro",
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Shaker)) => "shaker",
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Castanets)) => "castanets",
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Vibraslap)) => "vibraslap",
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::SleighBells)) => "sleighBells",
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::FingerCymbals)) => "fingerCymbals",
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::BellTree)) => "bellTree",
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::TempleBlocks)) => "templeBlocks",
            Self::HandDrum(HandDrumModel::Table(SmallPercussion::Timbales)) => "timbales",
            Self::Strung(StrungModel::Ukulele) => "ukulele",
            Self::Strung(StrungModel::Mandolin) => "mandolin",
            Self::Strung(StrungModel::Banjo) => "banjo",
            Self::Strung(StrungModel::Dulcimer) => "dulcimer",
            Self::Strung(StrungModel::Sitar) => "sitar",
            Self::Strung(StrungModel::Koto) => "koto",
            Self::Strung(StrungModel::Harp) => "harp",
            Self::Strung(StrungModel::Violin) => "violin",
            Self::Strung(StrungModel::Viola) => "viola",
            Self::Strung(StrungModel::Cello) => "cello",
            Self::Strung(StrungModel::DoubleBass) => "doublebass",
            Self::Strung(StrungModel::Erhu) => "erhu",
        }
    }

    /// The instrument with this asset id.
    pub fn from_asset(asset: &str) -> Option<Self> {
        ALL.into_iter().find(|id| id.asset() == asset)
    }

    /// Whether it is played on a fretboard (the guitars and the basses).
    pub fn is_fretted(self) -> bool {
        matches!(
            self,
            Self::Guitar
                | Self::NylonGuitar
                | Self::ElectricGuitar
                | Self::MutedGuitar
                | Self::OverdrivenGuitar
                | Self::DistortionGuitar
                | Self::PluckBass
                | Self::SlapBass
                | Self::UprightBass
        )
    }

    /// ⛔ Whether the touch planners play it (Phase M14.2, TASK-950): no keyboard, no fretboard.
    pub fn is_touched(self) -> bool {
        matches!(
            self,
            Self::Mallets(_)
                | Self::Brass(_)
                | Self::Winds(_)
                | Self::Reeds(_)
                | Self::HandDrum(_)
                | Self::Strung(_)
        )
    }

    /// Whether it is a bass, which plays the Bass part alone (the bass guitars and the upright).
    pub fn is_bass(self) -> bool {
        matches!(self, Self::PluckBass | Self::SlapBass | Self::UprightBass)
    }

    /// The strings the producer may choose from (owner instruction 124): a bass guitar's 4 or
    /// 5, none for any other.
    pub fn string_choices(self) -> &'static [u8] {
        if matches!(self, Self::PluckBass | Self::SlapBass) {
            &[4, 5]
        } else {
            &[]
        }
    }

    /// Whether the producer may choose its strings: the bass guitars.
    pub fn has_five_strings(self) -> bool {
        self.string_choices().contains(&5)
    }

    /// The parts it can play (PRD FR-063): a keyboard all four, a guitar one of the Chords,
    /// the Melody and the Counter, a bass the Bass.
    pub fn parts(self) -> &'static [PartKind] {
        if self.is_bass() {
            &[PartKind::Bass]
        } else if self.is_fretted() {
            &[PartKind::Chords, PartKind::Melody, PartKind::Counter]
        } else {
            &EVERY_PART
        }
    }

    /// Everything about how this instrument is played and drawn, on `strings` strings where
    /// it can have five (owner instruction 124; else its own).
    // ⚠ Only a bass guitar has five strings, and every bass guitar's spec is fretted.
    #[allow(clippy::expect_used)]
    pub fn spec_strung(self, strings: u8) -> InstrumentSpec {
        let spec = self.spec();
        if strings != 5 || !self.has_five_strings() {
            return spec;
        }
        let mut fretted = spec.fretted.clone().expect("a bass guitar is fretted");
        fretted.tuning = BASS_FIVE.to_vec();
        fretted.nut_width_mm = 45.0;
        InstrumentSpec {
            manuals: vec![range_of(&fretted)],
            model: format!("{}5", spec.model),
            fretted: Some(fretted),
            ..spec
        }
    }

    /// Everything about how this instrument is played and drawn.
    pub fn spec(self) -> InstrumentSpec {
        let keyboard = |family: &str| InstrumentSpec {
            id: self.asset().into(),
            display_name: self.display_name().into(),
            family: family.into(),
            library_instrument: format!("{:?}", self.library()),
            manuals: vec![(PIANO_LOW, PIANO_HIGH)],
            pedalboard: None,
            key_style: "piano".into(),
            white_key_pitch_mm: 23.5,
            velocity_sensitive: true,
            sustain: "damperPedal".into(),
            model: self.asset().into(),
            fretted: None,
            // Then each hand close, the camera following it (owner instruction 135).
            shots: vec![
                View::Front,
                View::Top,
                View::Side,
                View::LeftHand,
                View::RightHand,
            ],
        };
        let fretted = |family: &str, fretted: FrettedSpec| InstrumentSpec {
            manuals: vec![range_of(&fretted)],
            key_style: "frets".into(),
            white_key_pitch_mm: 0.0,
            sustain: "none".into(),
            fretted: Some(fretted),
            shots: vec![
                View::Front,
                View::Top,
                View::Side,
                View::FrettingHand,
                View::PickingHand,
            ],
            ..keyboard(family)
        };
        match self {
            // ⛔ 61 keys, C2 to C7 (TASK-951): a line past them is played with the octave
            // buttons (`hands::keys::onto`).
            Self::Piano(PianoModel::Synth) => InstrumentSpec {
                manuals: vec![SYNTH_KEYS],
                key_style: "synth".into(),
                ..keyboard("synths")
            },
            // ⛔ The keys family (TASK-952): each its own keys; the organs held, never struck.
            Self::Piano(
                model @ (PianoModel::Organ | PianoModel::ChurchOrgan | PianoModel::Harmonium),
            ) => InstrumentSpec {
                manuals: vec![crate::hands::plan::keys_of(Self::Piano(model))],
                key_style: "waterfall".into(),
                velocity_sensitive: false,
                sustain: "held".into(),
                ..keyboard("organs")
            },
            Self::Piano(model @ PianoModel::Harpsichord) => InstrumentSpec {
                manuals: vec![crate::hands::plan::keys_of(Self::Piano(model))],
                key_style: "reversed".into(),
                velocity_sensitive: false,
                sustain: "none".into(),
                ..keyboard("keys")
            },
            Self::Piano(
                model @ (PianoModel::ElectricPiano
                | PianoModel::Wurlitzer
                | PianoModel::Clavinet
                | PianoModel::Celesta
                | PianoModel::ToyPiano),
            ) => InstrumentSpec {
                manuals: vec![crate::hands::plan::keys_of(Self::Piano(model))],
                ..keyboard("keys")
            },
            Self::Piano(_) => keyboard("pianos"),
            // ⛔ The mallets (TASK-956): bars, struck, the three shots and the two hands.
            Self::Mallets(_) => InstrumentSpec {
                manuals: vec![crate::touch::range_of(self)],
                key_style: "bars".into(),
                sustain: if self == Self::Mallets(MalletModel::Vibraphone) {
                    "damperPedal".into()
                } else {
                    "none".into()
                },
                shots: vec![View::Front, View::Top, View::Side, View::Hands],
                ..keyboard("mallets")
            },
            // ⛔ The brass (TASK-959) and the woodwinds (TASK-958): one note at a time, held by
            // the breath.
            // ⛔ The other strings (TASK-954, TASK-955, TASK-957): a bowed note held, a plucked
            // one let ring.
            Self::Strung(model) => InstrumentSpec {
                manuals: vec![crate::touch::range_of(self)],
                key_style: "strings".into(),
                sustain: if crate::touch::strings::strung(model).played
                    == crate::touch::strings::Played::Bowed
                {
                    "held".into()
                } else {
                    "none".into()
                },
                shots: vec![View::Front, View::Top, View::Side, View::Hands],
                ..keyboard("strings")
            },
            // ⛔ The hand percussion (TASK-960): struck, let ring.
            Self::HandDrum(model) => InstrumentSpec {
                model: if matches!(model, HandDrumModel::Table(_)) {
                    "perctable".into()
                } else {
                    self.asset().into()
                },
                manuals: vec![(0, 127)],
                key_style: "pads".into(),
                sustain: "none".into(),
                shots: vec![View::Front, View::Top, View::Side, View::Hands],
                ..keyboard("handdrums")
            },
            // ⛔ The free reeds (TASK-953): keys and buttons held as the bellows breathe.
            Self::Reeds(_) => InstrumentSpec {
                manuals: vec![crate::touch::range_of(self)],
                key_style: "keys".into(),
                sustain: "held".into(),
                shots: vec![View::Front, View::Top, View::Side, View::Hands],
                ..keyboard("reeds")
            },
            Self::Winds(_) => InstrumentSpec {
                manuals: vec![crate::touch::range_of(self)],
                key_style: "keys".into(),
                sustain: "held".into(),
                shots: vec![View::Front, View::Top, View::Side, View::Hands],
                ..keyboard("woodwinds")
            },
            Self::Brass(_) => InstrumentSpec {
                manuals: vec![crate::touch::range_of(self)],
                key_style: "valves".into(),
                sustain: "held".into(),
                shots: vec![View::Front, View::Top, View::Side, View::Hands],
                ..keyboard("brass")
            },
            Self::Guitar => fretted(
                "guitars",
                frets(
                    GUITAR,
                    20,
                    645.0,
                    43.0,
                    &["pick", "strum", "fingerstyle"],
                    "strum",
                    VINTAGE,
                ),
            ),
            Self::NylonGuitar => fretted(
                "guitars",
                frets(
                    GUITAR,
                    19,
                    650.0,
                    52.0,
                    &["fingerstyle"],
                    "fingerstyle",
                    VINTAGE,
                ),
            ),
            Self::ElectricGuitar => fretted(
                "guitars",
                frets(
                    GUITAR,
                    22,
                    648.0,
                    42.0,
                    &["pick", "strum"],
                    "pick",
                    MEDIUM_JUMBO,
                ),
            ),
            // the electric model, palm-muted picking
            Self::MutedGuitar => InstrumentSpec {
                model: Self::ElectricGuitar.asset().into(),
                ..fretted(
                    "guitars",
                    frets(
                        GUITAR,
                        22,
                        648.0,
                        42.0,
                        &["palmMute"],
                        "palmMute",
                        MEDIUM_JUMBO,
                    ),
                )
            },
            Self::PluckBass => fretted(
                "basses",
                frets(
                    BASS,
                    20,
                    864.0,
                    38.0,
                    &["fingerBass"],
                    "fingerBass",
                    MEDIUM_JUMBO,
                ),
            ),
            // the same bass, slapped
            Self::SlapBass => InstrumentSpec {
                model: Self::PluckBass.asset().into(),
                ..fretted(
                    "basses",
                    frets(BASS, 20, 864.0, 38.0, &["slap"], "slap", MEDIUM_JUMBO),
                )
            },
            // a 3/4 double bass, fretless: its "frets" are where a finger stops the string
            Self::UprightBass => fretted(
                "basses",
                FrettedSpec {
                    fret_wire: None,
                    ..frets(
                        BASS,
                        19,
                        1060.0,
                        44.0,
                        &["pizzicato"],
                        "pizzicato",
                        MEDIUM_JUMBO,
                    )
                },
            ),
            // one rock guitar of our own, two amps (owner instruction 126)
            Self::OverdrivenGuitar | Self::DistortionGuitar => InstrumentSpec {
                model: "rock".into(),
                ..fretted(
                    "guitars",
                    frets(
                        GUITAR,
                        22,
                        648.0,
                        42.0,
                        &["pick", "strum", "palmMute"],
                        "pick",
                        JUMBO,
                    ),
                )
            },
        }
    }
}

/// ⛔ The synth's keys (TASK-951): C2 to C7, 61 of them.
pub const SYNTH_KEYS: (u8, u8) = (36, 96);

/// ⛔⛔ **WHETHER A LIBRARY SOUND STANDS ON THE SYNTH** (TASK-951, the owner's 2026-11-18:
/// *"a synth keyboard … ULTRA-REALISTIC"*, every synth sound on it).
///
/// ▶ Read off MIDI Master's own engine map, never a list of names here: an instrument it does
/// not route to a modelled engine keeps the wavetable (*"the electronic ones stay on the
/// wavetable path"*), and the expansions' signature voices and the impacts are made on a
/// synth's engines too. Every modelled one — a piano, a string, a bow, a breath, a reed, a
/// bar, a voice, a drum — is an acoustic instrument, which stands its own family's model.
pub fn synth_sound(instrument: Instrument) -> bool {
    use freally_library::presets::engine_map::{engine_for, EngineChoice};
    matches!(
        engine_for(instrument),
        None | Some(EngineChoice::Signature(_)) | Some(EngineChoice::Impact(_))
    )
}

/// ⛔⛔ **THE STAGE'S INSTRUMENT FOR A LIBRARY SOUND** — the one the sound is (its own row
/// of [`ALL`], by [`InstrumentId::library`]), else the synth for a synth's sound
/// ([`synth_sound`]), else none (the caller's default keyboard).
///
/// ⚠ Not the two rock guitars: their `library()` is the electric's own string, and they are
/// the electric only through the amp — nor the synth, whose `library()` names one of many.
pub fn standing_for(instrument: Instrument) -> Option<InstrumentId> {
    ALL.into_iter()
        .find(|id| {
            !id.amped()
                && *id != InstrumentId::Piano(PianoModel::Synth)
                && id.library() == instrument
        })
        .or_else(|| {
            ALSO.iter()
                .find(|(sound, _)| *sound == instrument)
                .map(|&(_, id)| id)
        })
        .or_else(|| synth_sound(instrument).then_some(InstrumentId::Piano(PianoModel::Synth)))
}

/// ⛔ The library sounds that stand another's model (TASK-952): the Rock Organ the organ; a
/// section its lead instrument (the owner's answer of 2026-11-18): a brass section the trumpet.
const ALSO: [(Instrument, InstrumentId); 27] = [
    (
        Instrument::RockOrgan,
        InstrumentId::Piano(PianoModel::Organ),
    ),
    (Instrument::Brass, InstrumentId::Brass(BrassModel::Trumpet)),
    // ⛔ TASK-956: the bells on the chimes, the music box on the glockenspiel, the celesta's bar
    // on the celesta, every gong on the gong.
    (
        Instrument::ChurchBell,
        InstrumentId::Mallets(MalletModel::TubularBells),
    ),
    (
        Instrument::HandBell,
        InstrumentId::Mallets(MalletModel::TubularBells),
    ),
    (
        Instrument::Chime,
        InstrumentId::Mallets(MalletModel::TubularBells),
    ),
    (
        Instrument::MusicBox,
        InstrumentId::Mallets(MalletModel::Glockenspiel),
    ),
    (
        Instrument::CelestaBar,
        InstrumentId::Piano(PianoModel::Celesta),
    ),
    (
        Instrument::ChauGong,
        InstrumentId::Mallets(MalletModel::Gong),
    ),
    (
        Instrument::OperaGongHigh,
        InstrumentId::Mallets(MalletModel::Gong),
    ),
    (
        Instrument::OperaGongLow,
        InstrumentId::Mallets(MalletModel::Gong),
    ),
    (
        Instrument::WindGong,
        InstrumentId::Mallets(MalletModel::Gong),
    ),
    (
        Instrument::NippleGong,
        InstrumentId::Mallets(MalletModel::Gong),
    ),
    // ⛔ TASK-960: the hand percussion's kin on the nearest drum, the shakers on the table's.
    (
        Instrument::Riq,
        InstrumentId::HandDrum(HandDrumModel::FrameDrum),
    ),
    (
        Instrument::OceanDrum,
        InstrumentId::HandDrum(HandDrumModel::FrameDrum),
    ),
    (
        Instrument::TalkingDrum,
        InstrumentId::HandDrum(HandDrumModel::Djembe),
    ),
    (
        Instrument::Surdo,
        InstrumentId::HandDrum(HandDrumModel::Djembe),
    ),
    (
        Instrument::Udu,
        InstrumentId::HandDrum(HandDrumModel::Darbuka),
    ),
    (
        Instrument::Cuica,
        InstrumentId::HandDrum(HandDrumModel::Congas),
    ),
    (
        Instrument::Cabasa,
        InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::Shaker)),
    ),
    (
        Instrument::Caxixi,
        InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::Shaker)),
    ),
    (
        Instrument::Maracas,
        InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::Shaker)),
    ),
    (
        Instrument::RainStick,
        InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::Shaker)),
    ),
    (
        Instrument::WoodFish,
        InstrumentId::HandDrum(HandDrumModel::Table(SmallPercussion::TempleBlocks)),
    ),
    // ⛔ TASK-957: the fiddle and the sections on their lead instrument (the owner's answer of
    // 2026-11-18), the dark section's on the cello.
    (
        Instrument::Fiddle,
        InstrumentId::Strung(StrungModel::Violin),
    ),
    (
        Instrument::Strings,
        InstrumentId::Strung(StrungModel::Violin),
    ),
    (
        Instrument::SoloStrings,
        InstrumentId::Strung(StrungModel::Violin),
    ),
    (
        Instrument::DarkStrings,
        InstrumentId::Strung(StrungModel::Cello),
    ),
];

/// A fretted instrument's range: its lowest open string to its top fret on the highest.
fn range_of(fretted: &FrettedSpec) -> (u8, u8) {
    (
        fretted.tuning[0],
        fretted.tuning[fretted.tuning.len() - 1] + fretted.frets,
    )
}

/// Every part, in [`PartKind`] order.
const EVERY_PART: [PartKind; 4] = [
    PartKind::Chords,
    PartKind::Melody,
    PartKind::Counter,
    PartKind::Bass,
];

impl PartAssignment {
    /// What `instrument` plays when nothing chose otherwise (PRD FR-063): a keyboard every
    /// part with its two hands, a guitar the Chords (strummed or fingerpicked by the style), a
    /// bass the Bass — Backing off (Open Question 18; owner instruction 120).
    pub fn default_for(instrument: InstrumentId) -> Self {
        let plays = if instrument.is_bass() {
            vec![PartKind::Bass]
        } else if instrument.is_fretted() {
            vec![PartKind::Chords]
        } else {
            EVERY_PART.to_vec()
        };
        Self {
            instrument,
            plays,
            backing: false,
            strings: crate::model::four_strings(),
        }
    }

    /// Everything about how its instrument is played and drawn, on its strings.
    pub fn spec(&self) -> InstrumentSpec {
        self.instrument.spec_strung(self.strings)
    }

    /// Whether `plays` is what its instrument can play ([`InstrumentId::parts`]): a keyboard
    /// any of them, each once, in their order; a guitar or a bass one of them.
    pub fn is_sound(&self) -> bool {
        let parts = self.instrument.parts();
        if self.instrument.is_fretted() {
            matches!(self.plays.as_slice(), [part] if parts.contains(part))
        } else {
            !self.plays.is_empty() && self.plays.windows(2).all(|w| w[0] < w[1])
        }
    }

    /// Held to what this build can play: parts its instrument cannot play are that
    /// instrument's own, strings other than 5 are 4 (a project file is not to be trusted).
    pub fn checked(self) -> Self {
        let strings = if self.strings == 5 { 5 } else { 4 };
        if self.is_sound() {
            Self { strings, ..self }
        } else {
            Self {
                backing: self.backing,
                strings,
                ..Self::default_for(self.instrument)
            }
        }
    }

    /// `instrument` on stage instead: the parts kept where it is the same kind of
    /// instrument (a guitar for a guitar keeps its Melody), else that instrument's own.
    pub fn switched_to(&self, instrument: InstrumentId) -> Self {
        let kept = Self {
            instrument,
            ..self.clone()
        };
        let same_kind = (instrument.is_fretted(), instrument.is_bass())
            == (self.instrument.is_fretted(), self.instrument.is_bass());
        if same_kind && kept.is_sound() {
            kept
        } else {
            Self {
                backing: self.backing,
                strings: self.strings,
                ..Self::default_for(instrument)
            }
        }
    }

    /// Whether the instrument on stage plays `part`.
    pub fn plays(&self, part: PartKind) -> bool {
        self.plays.contains(&part)
    }
}

/// The genre whose preset an instrument sounds with when no style chose one:
/// live playing, the picker's preview, imports and classics (PRD FR-006).
///
/// ⛔ **Jazz, because it is MIDI Master's reference voice**: its instrument bench
/// (`plugin/src/synth/bench.rs`) measures every instrument's preset at
/// `Genre::Jazz`, so this is the acoustic voice as MIDI Master measured it. A
/// generated style's own genre (`style_sound::genre_of`) replaces it from Phase 3.
pub const SOUND_GENRE: Genre = Genre::Jazz;

/// The preset `id` sounds with: MIDI Master's `instrument` in `genre`, variation 0.
pub fn preset(id: InstrumentId, genre: Genre) -> PresetId {
    PresetId::new(id.library(), genre, 0)
}

/// One note of a fixed phrase, as the library's renderer takes it: when it
/// starts and how long it is held (seconds), its key and how hard.
const fn demo(at: f64, hold: f64, pitch: u8, velocity: u8) -> NoteEvent {
    NoteEvent {
        at,
        hold,
        pitch,
        velocity,
    }
}

/// The picker's preview phrase (PRD FR-007): four seconds, a voiced I–vi–IV–V
/// cadence in C under a right-hand arpeggio, a second a chord. The chord is
/// held its whole second; the arpeggio is eighth notes at 120 BPM.
pub const DEMO: &[NoteEvent] = &[
    // C: C3 G3 E4, then C5 E5 G5 E5
    demo(0.0, 0.98, 48, 78),
    demo(0.0, 0.98, 55, 74),
    demo(0.0, 0.98, 64, 74),
    demo(0.0, 0.24, 72, 92),
    demo(0.25, 0.24, 76, 86),
    demo(0.5, 0.24, 79, 90),
    demo(0.75, 0.24, 76, 84),
    // Am: A2 E3 C4, then A4 C5 E5 C5
    demo(1.0, 0.98, 45, 78),
    demo(1.0, 0.98, 52, 74),
    demo(1.0, 0.98, 60, 74),
    demo(1.0, 0.24, 69, 92),
    demo(1.25, 0.24, 72, 86),
    demo(1.5, 0.24, 76, 90),
    demo(1.75, 0.24, 72, 84),
    // F: F2 C3 A3, then A4 C5 F5 C5
    demo(2.0, 0.98, 41, 78),
    demo(2.0, 0.98, 48, 74),
    demo(2.0, 0.98, 57, 74),
    demo(2.0, 0.24, 69, 92),
    demo(2.25, 0.24, 72, 86),
    demo(2.5, 0.24, 77, 90),
    demo(2.75, 0.24, 72, 84),
    // G: G2 D3 B3, then B4 D5 G5 D5
    demo(3.0, 0.98, 43, 80),
    demo(3.0, 0.98, 50, 76),
    demo(3.0, 0.98, 59, 76),
    demo(3.0, 0.24, 71, 94),
    demo(3.25, 0.24, 74, 88),
    demo(3.5, 0.24, 79, 92),
    demo(3.75, 0.24, 74, 86),
];

/// How long the preview phrase lasts, seconds.
pub const DEMO_SECONDS: f64 = 4.0;

/// One string of a down-strum: `string` strings after the first, 12 ms apart (PRD FR-064).
const fn strum(at: f64, string: u8, pitch: u8) -> NoteEvent {
    demo(
        at + 0.012 * string as f64,
        0.95 - 0.012 * string as f64,
        pitch,
        84,
    )
}

/// The guitars' preview phrase (FR-007, FR-063): the same I–vi–IV–V in C, a second a chord,
/// each strummed down in the open position a beginner learns it — C, A minor, the small F, G.
pub const STRUM_DEMO: &[NoteEvent] = &[
    // C: x32010
    strum(0.0, 0, 48),
    strum(0.0, 1, 52),
    strum(0.0, 2, 55),
    strum(0.0, 3, 60),
    strum(0.0, 4, 64),
    // Am: x02210
    strum(1.0, 0, 45),
    strum(1.0, 1, 52),
    strum(1.0, 2, 57),
    strum(1.0, 3, 60),
    strum(1.0, 4, 64),
    // F: xx3211
    strum(2.0, 0, 53),
    strum(2.0, 1, 57),
    strum(2.0, 2, 60),
    strum(2.0, 3, 65),
    // G: 320003
    strum(3.0, 0, 43),
    strum(3.0, 1, 47),
    strum(3.0, 2, 50),
    strum(3.0, 3, 55),
    strum(3.0, 4, 59),
    strum(3.0, 5, 67),
];

/// The basses' preview phrase (FR-063): the same I–vi–IV–V in C, a second a chord, as a
/// bassist walks it — the root held, the fifth and the octave above it — every note on the
/// 4-string's neck.
pub const BASS_DEMO: &[NoteEvent] = &[
    // C: C2 G2 C3
    demo(0.0, 0.45, 36, 96),
    demo(0.5, 0.2, 43, 84),
    demo(0.75, 0.2, 48, 88),
    // Am: A1 E2 A2
    demo(1.0, 0.45, 33, 96),
    demo(1.5, 0.2, 40, 84),
    demo(1.75, 0.2, 45, 88),
    // F: F1 C2 F2
    demo(2.0, 0.45, 29, 96),
    demo(2.5, 0.2, 36, 84),
    demo(2.75, 0.2, 41, 88),
    // G: G1 D2 G2
    demo(3.0, 0.45, 31, 98),
    demo(3.5, 0.2, 38, 86),
    demo(3.75, 0.2, 43, 90),
];

/// The two settings of Handscore's own amp (owner instruction 126; the `handscore-amp`
/// crate's voices, kept apart from it so that crate holds no Handscore type).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmpVoice {
    /// Crunchy classic hard rock: the Overdriven Guitar.
    Crunch,
    /// High-gain metal: the Distortion Guitar.
    HighGain,
}

/// Which preview phrase an instrument plays (FR-007, FR-063), numbered in [`Phrase::ALL`]'s
/// order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Phrase {
    /// The pianos' arpeggiated cadence ([`DEMO`]).
    Cadence,
    /// The guitars' strums ([`STRUM_DEMO`]).
    Strums,
    /// The basses' line ([`BASS_DEMO`]).
    Bassline,
}

impl Phrase {
    /// Every phrase, each at its own number.
    pub const ALL: [Self; 3] = [Self::Cadence, Self::Strums, Self::Bassline];

    /// The phrase `id` plays.
    pub fn of(id: InstrumentId) -> Self {
        if id.is_bass() {
            Self::Bassline
        } else if id.is_fretted() {
            Self::Strums
        } else {
            Self::Cadence
        }
    }

    /// Its notes.
    pub fn notes(self) -> &'static [NoteEvent] {
        match self {
            Self::Cadence => DEMO,
            Self::Strums => STRUM_DEMO,
            Self::Bassline => BASS_DEMO,
        }
    }
}

/// The preview phrase `id` plays: the pianos' arpeggiated cadence, the guitars' strums or the
/// basses' line.
pub fn preview_phrase(id: InstrumentId) -> &'static [NoteEvent] {
    Phrase::of(id).notes()
}

/// Standard tuning, low → high: E2 A2 D3 G3 B3 E4 (the shape table's).
const GUITAR: &[u8] = &crate::arrange::shapes::STANDARD;
/// Standard bass tuning, low to high: E1 A1 D2 G2 (the bass course's TAB reads on it too).
pub const BASS_TUNING: [u8; 4] = [28, 33, 38, 43];
const BASS: &[u8] = &BASS_TUNING;
/// The 5-string's: the low B under it, B0 E1 A1 D2 G2 (owner instruction 124).
const BASS_FIVE: &[u8] = &[23, 28, 33, 38, 43];

/// Fret-wire profiles (FR-068): (profile, crown width, crown height), in mm.
const VINTAGE: (&str, f32, f32) = ("vintage", 1.98, 1.09);
const MEDIUM_JUMBO: (&str, f32, f32) = ("mediumJumbo", 2.69, 0.91);
const JUMBO: (&str, f32, f32) = ("jumbo", 2.79, 1.40);

fn frets(
    tuning: &[u8],
    frets: u8,
    scale_length_mm: f32,
    nut_width_mm: f32,
    techniques: &[&str],
    default_technique: &str,
    (profile, crown_width_mm, crown_height_mm): (&str, f32, f32),
) -> FrettedSpec {
    // Every fretted technique also slides, hammers on and pulls off (FR-067).
    let mut all: Vec<String> = techniques.iter().map(|t| (*t).to_owned()).collect();
    all.extend(["hammer", "pull", "slide"].map(str::to_owned));
    FrettedSpec {
        tuning: tuning.to_vec(),
        frets,
        scale_length_mm,
        nut_width_mm,
        techniques: all,
        default_technique: default_technique.into(),
        fret_wire: Some(FretWire {
            profile: profile.into(),
            crown_width_mm,
            crown_height_mm,
            material: "nickelSilver".into(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every instrument's shots begin with the standard three, in V's order (PRD FR-030).
    #[test]
    fn every_instrument_is_seen_from_the_front_the_top_and_the_side() {
        for id in ALL {
            assert_eq!(
                id.spec().shots[..3],
                [View::Front, View::Top, View::Side],
                "{id:?}"
            );
        }
    }

    /// Then each hand close (owner instruction 135): a keyboard's left and right, a guitar's
    /// or a bass's fretting and picking hand.
    #[test]
    fn every_instrument_has_its_hand_shots_after_the_three() {
        for id in ALL {
            let spec = id.spec();
            let hands: &[View] = if spec.fretted.is_some() {
                &[View::FrettingHand, View::PickingHand]
            } else if id.is_touched() {
                // ⛔ Phase M14.2: both hands and what they play, as at the pads.
                &[View::Hands]
            } else {
                &[View::LeftHand, View::RightHand]
            };
            assert_eq!(spec.shots[3..], *hands, "{id:?}");
        }
    }

    /// MIDI Master's names, exactly (PRD § 3).
    #[test]
    fn the_four_pianos_carry_midi_masters_names() {
        let names: Vec<_> = ALL[..4].iter().map(|id| id.display_name()).collect();
        assert_eq!(
            names,
            [
                "Grand Piano",
                "Acoustic Piano",
                "Upright Piano",
                "Honky-Tonk Piano"
            ]
        );
    }

    #[test]
    fn every_asset_id_is_unique_and_round_trips() {
        for id in ALL {
            assert_eq!(InstrumentId::from_asset(id.asset()), Some(id));
            assert_eq!(id.spec().id, id.asset());
        }
        let mut assets: Vec<_> = ALL.iter().map(|id| id.asset()).collect();
        assets.sort_unstable();
        assets.dedup();
        assert_eq!(assets.len(), ALL.len());
    }

    /// ⛔ TASK-951, TASK-952: every keyboard's spec holds the keys the planner plays on.
    #[test]
    fn every_keyboard_spec_holds_the_keys_its_planner_plays() {
        for id in ALL
            .into_iter()
            .filter(|id| matches!(id, InstrumentId::Piano(_)))
        {
            let (low, high) = crate::hands::plan::keys_of(id);
            assert_eq!(id.spec().manuals, vec![(low, high)], "{id:?}");
            assert!((PIANO_LOW..=PIANO_HIGH).contains(&low), "{id:?}");
            assert!((PIANO_LOW..=PIANO_HIGH).contains(&high), "{id:?}");
        }
        assert_eq!(
            InstrumentId::Piano(PianoModel::Synth).spec().manuals,
            vec![SYNTH_KEYS]
        );
        for id in ALL.into_iter().filter(|id| id.is_touched()) {
            assert_eq!(
                id.spec().manuals,
                vec![crate::touch::range_of(id)],
                "{id:?}"
            );
        }
        assert_eq!(SYNTH_KEYS.1 - SYNTH_KEYS.0 + 1, 61);
    }

    /// ⛔⛔ TASK-951: every synth sound stands the synth; a sound with a row of its own stands
    /// that; the Rock Organ the organ (TASK-952); a modelled acoustic sound without a model yet
    /// stands none (the default keyboard).
    #[test]
    fn a_sound_stands_its_own_row_else_the_synth_for_a_synth_sound() {
        let synth = Some(InstrumentId::Piano(PianoModel::Synth));
        for sound in [
            Instrument::SawLead,
            Instrument::SuperSawLead,
            Instrument::WarmPad,
            Instrument::ReeseBass,
        ] {
            assert!(synth_sound(sound), "{sound:?}");
            assert_eq!(standing_for(sound), synth, "{sound:?}");
        }
        assert_eq!(
            standing_for(Instrument::GrandPiano),
            Some(InstrumentId::Piano(PianoModel::Grand))
        );
        assert_eq!(standing_for(Instrument::Guitar), Some(InstrumentId::Guitar));
        assert_eq!(
            standing_for(Instrument::RockOrgan),
            Some(InstrumentId::Piano(PianoModel::Organ))
        );
        assert_eq!(
            standing_for(Instrument::Harpsichord),
            Some(InstrumentId::Piano(PianoModel::Harpsichord))
        );
        // A violin is modelled (MIDI Master's bowed engine): no synth, and no model of its own yet.
        assert!(!synth_sound(Instrument::Violin));
        // ⚠ Never the two rock guitars by their library voice: the electric's own string.
        assert_ne!(
            standing_for(Instrument::ElectricGuitar),
            Some(InstrumentId::OverdrivenGuitar)
        );
    }

    /// ⛔ Every library sound is answered: a row, the synth, or none — and the synth stands
    /// for at least the whole of the expansions' wavetable patches.
    #[test]
    fn the_synth_stands_for_most_of_the_library() {
        let all = freally_library::presets::Instrument::ALL;
        let on_synth = all
            .iter()
            .filter(|&&i| standing_for(i) == Some(InstrumentId::Piano(PianoModel::Synth)));
        assert!(on_synth.count() > all.len() / 2);
    }

    #[test]
    fn a_piano_is_88_keys_with_a_damper_pedal() {
        let spec = InstrumentId::Piano(PianoModel::Upright).spec();
        assert_eq!(spec.manuals, vec![(21, 108)]);
        assert_eq!(spec.manuals[0].1 - spec.manuals[0].0 + 1, 88);
        assert_eq!(spec.sustain, "damperPedal");
        assert!(spec.velocity_sensitive && spec.fretted.is_none());
        assert_eq!(spec.library_instrument, "UprightPiano");
    }

    /// FR-006: which genre colours the sound when no style chose one.
    #[test]
    fn the_sound_without_a_style_is_midi_masters_reference_voice() {
        assert_eq!(SOUND_GENRE, Genre::Jazz);
        let grand = preset(ALL[0], SOUND_GENRE);
        assert_eq!(grand.instrument, Instrument::GrandPiano);
        assert_eq!((grand.genre, grand.variation), (Genre::Jazz, 0));
    }

    #[test]
    fn the_preview_is_four_seconds_on_the_piano_and_in_order() {
        assert!(DEMO.windows(2).all(|w| w[0].at <= w[1].at));
        for note in DEMO {
            assert!((PIANO_LOW..=PIANO_HIGH).contains(&note.pitch), "{note:?}");
            assert!((1..=127).contains(&note.velocity), "{note:?}");
            assert!(note.at + note.hold <= DEMO_SECONDS, "{note:?}");
        }
        // Each bar: a three-note chord and four arpeggio notes.
        assert_eq!(DEMO.len(), 4 * (3 + 4));
    }

    /// PRD FR-063: a keyboard plays every part, a guitar the Chords, a bass the Bass, and
    /// Backing is off (owner instruction 120).
    #[test]
    fn each_kind_of_instrument_plays_its_own_parts() {
        use PartKind::{Bass, Chords, Counter, Melody};
        let grand = PartAssignment::default_for(ALL[0]);
        assert_eq!(grand.plays, [Chords, Melody, Counter, Bass]);
        assert!(!grand.backing && grand.is_sound());
        let guitars = ALL.iter().filter(|id| id.is_fretted() && !id.is_bass());
        assert_eq!(
            guitars.clone().count(),
            6,
            "four guitars and the two rock guitars"
        );
        for guitar in guitars {
            let a = PartAssignment::default_for(*guitar);
            assert_eq!(a.plays, [Chords], "{guitar:?}");
            assert!(a.is_sound() && !a.backing);
            for part in [Melody, Counter] {
                let mut line = a.clone();
                line.plays = vec![part];
                assert!(line.is_sound(), "{guitar:?} plays the {part:?}");
            }
            for plays in [vec![], vec![Bass], vec![Chords, Melody]] {
                let mut bad = a.clone();
                bad.plays = plays;
                assert!(!bad.is_sound(), "{guitar:?} plays {:?}", bad.plays);
            }
        }
        for bass in ALL.iter().filter(|id| id.is_bass()) {
            assert_eq!(PartAssignment::default_for(*bass).plays, [Bass]);
        }
        let mut twice = grand.clone();
        twice.plays = vec![Melody, Melody];
        assert!(!twice.is_sound(), "a part once");
    }

    /// A guitar for a guitar keeps its part; a piano after a guitar plays every part again.
    #[test]
    fn switching_keeps_the_part_only_for_the_same_kind() {
        let mut nylon = PartAssignment::default_for(InstrumentId::NylonGuitar);
        nylon.plays = vec![PartKind::Melody];
        nylon.backing = true;
        let electric = nylon.switched_to(InstrumentId::ElectricGuitar);
        assert_eq!(electric.plays, [PartKind::Melody]);
        assert!(electric.backing);
        let grand = electric.switched_to(ALL[0]);
        assert_eq!(grand.plays.len(), 4);
        assert!(grand.backing, "Backing is the producer's, kept");
        let guitar = grand.switched_to(InstrumentId::Guitar);
        assert_eq!(guitar.plays, [PartKind::Chords]);
    }

    /// ⛔ A project file is not to be trusted: what this build cannot play opens as it can.
    #[test]
    fn an_assignment_is_held_to_what_this_build_plays() {
        let bass = PartAssignment::default_for(InstrumentId::SlapBass).checked();
        assert_eq!(bass.plays, [PartKind::Bass]);
        // a bass's strings: 4 or 5, anything else 4
        let odd = PartAssignment {
            strings: 7,
            ..PartAssignment::default_for(InstrumentId::PluckBass)
        };
        assert_eq!(odd.checked().strings, 4);
        let five = PartAssignment {
            strings: 5,
            ..PartAssignment::default_for(InstrumentId::PluckBass)
        };
        assert_eq!(five.clone().checked(), five);
        // a bass asked for the Chords plays the Bass
        let chords = PartAssignment {
            plays: vec![PartKind::Chords],
            ..PartAssignment::default_for(InstrumentId::UprightBass)
        };
        assert_eq!(chords.checked().plays, [PartKind::Bass]);
        let mut four = PartAssignment::default_for(InstrumentId::Guitar);
        four.plays = PartAssignment::default_for(ALL[0]).plays;
        four.backing = true;
        let held = four.checked();
        assert_eq!(held.plays, [PartKind::Chords]);
        assert!(held.backing);
        let fine = PartAssignment::default_for(InstrumentId::MutedGuitar);
        assert_eq!(fine.clone().checked(), fine);
    }

    /// The guitars' phrase: on every guitar's neck, in order, a second a chord, a strum's
    /// strings 12 ms apart (FR-064's 8–25 ms).
    #[test]
    fn the_guitars_preview_is_four_strums_on_every_neck() {
        assert!(STRUM_DEMO.windows(2).all(|w| w[0].at <= w[1].at));
        for id in ALL.iter().filter(|id| id.is_fretted()) {
            let (low, high) = id.spec().manuals[0];
            assert!(
                preview_phrase(*id)
                    .iter()
                    .all(|n| (low..=high).contains(&n.pitch)),
                "{id:?}"
            );
        }
        for n in STRUM_DEMO {
            assert!(n.at + n.hold <= DEMO_SECONDS, "{n:?}");
        }
        assert_eq!(preview_phrase(ALL[0]).len(), DEMO.len());
    }

    #[test]
    fn a_guitar_spans_its_open_low_e_to_its_top_fret() {
        let spec = InstrumentId::Guitar.spec();
        assert_eq!(spec.manuals, vec![(40, 64 + 20)]);
        let fretted = spec.fretted.unwrap();
        assert!(fretted.techniques.iter().any(|t| t == "slide"));
        assert_eq!(InstrumentId::MutedGuitar.spec().model, "electric");
        assert_eq!(InstrumentId::SlapBass.spec().model, "pluckBass");
    }

    /// Owner instruction 124: the bass guitars on five strings are the 5-string — the low B
    /// under the E, its own model and a wider nut — and nothing else has five.
    #[test]
    fn a_bass_guitar_on_five_strings_is_the_5_string() {
        let five = InstrumentId::SlapBass.spec_strung(5);
        assert_eq!(five.model, "pluckBass5");
        let fretted = five.fretted.unwrap();
        assert_eq!(fretted.tuning, [23, 28, 33, 38, 43]);
        assert_eq!(five.manuals, vec![(23, 43 + 20)]);
        assert!(fretted.nut_width_mm > 38.0);
        assert_eq!(
            InstrumentId::PluckBass.spec_strung(4),
            InstrumentId::PluckBass.spec()
        );
        assert_eq!(
            InstrumentId::UprightBass.spec_strung(5),
            InstrumentId::UprightBass.spec()
        );
        assert_eq!(
            InstrumentId::Guitar.spec_strung(5),
            InstrumentId::Guitar.spec()
        );
    }

    /// The upright is fretless (owner instruction 124) and the rock guitars are one model of
    /// Handscore's own, its two amps (instruction 126), named by Handscore.
    #[test]
    fn the_upright_is_fretless_and_the_rock_guitars_share_a_model() {
        let upright = InstrumentId::UprightBass.spec();
        assert!(upright.fretted.as_ref().unwrap().fret_wire.is_none());
        assert_eq!(upright.family, "basses");
        for id in [
            InstrumentId::OverdrivenGuitar,
            InstrumentId::DistortionGuitar,
        ] {
            assert_eq!(id.spec().model, "rock");
            assert_eq!(id.spec().family, "guitars");
            assert!(id.amped());
        }
        assert_eq!(
            InstrumentId::OverdrivenGuitar.display_name(),
            "Overdriven Guitar"
        );
        assert_eq!(
            InstrumentId::DistortionGuitar.display_name(),
            "Distortion Guitar"
        );
        assert!(!InstrumentId::ElectricGuitar.amped());
    }
}
