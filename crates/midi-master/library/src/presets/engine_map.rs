//! Routes an [`Instrument`] to the synthesis engine that can actually reproduce
//! it.
//!
//! A wavetable through a filter makes a fine saw lead, but it cannot be a violin
//! or a church bell — those are defined by physics a table lookup does not have
//! (inharmonic partials, fixed body resonances, stick-slip bowing, stretched
//! piano-string partials). Every acoustic instrument here is therefore mapped to
//! a modelled engine; the electronic ones stay on the wavetable path, which is
//! what it is good at.
//!
//! Returning `None` means "keep the wavetable archetype".

use synth::bowed::BowedKind;
use synth::drummachine::DrumMachineKind;
use synth::engine_kind::EngineKind;
use synth::impact::ImpactKind;
use synth::modal::ModalKind;
use synth::patch::Patch;
use synth::percussion::PercKind;
use synth::piano::PianoKind;
use synth::reed::ReedKind;
use synth::signature::SignatureKind;
use synth::string_voice::StringKind;
use synth::vocal::VocalKind;
use synth::wind::WindKind;
use synth::worldperc::WorldPercKind;

use super::taxonomy::Instrument;

/// Which engine (and which variant within it) an instrument should use.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum EngineChoice {
    Modal(ModalKind),
    String(StringKind),
    Bowed(BowedKind),
    Wind(WindKind),
    Piano(PianoKind),
    Reed(ReedKind),
    Vocal(VocalKind),
    DrumMachine(DrumMachineKind),
    Percussion(PercKind),
    WorldPerc(WorldPercKind),
    Impact(ImpactKind),
    Signature(SignatureKind),
}

impl EngineChoice {
    pub fn engine(&self) -> EngineKind {
        match self {
            EngineChoice::Modal(_) => EngineKind::Modal,
            EngineChoice::String(_) => EngineKind::String,
            EngineChoice::Bowed(_) => EngineKind::Bowed,
            EngineChoice::Wind(_) => EngineKind::Wind,
            EngineChoice::Piano(_) => EngineKind::Piano,
            EngineChoice::Reed(_) => EngineKind::Reed,
            EngineChoice::Vocal(_) => EngineKind::Vocal,
            EngineChoice::DrumMachine(_) => EngineKind::DrumMachine,
            EngineChoice::Percussion(_) => EngineKind::Percussion,
            EngineChoice::WorldPerc(_) => EngineKind::WorldPerc,
            EngineChoice::Impact(_) => EngineKind::Impact,
            EngineChoice::Signature(_) => EngineKind::Signature,
        }
    }

    /// Stamp this choice onto a patch, selecting the engine and its variant.
    pub fn apply(&self, p: &mut Patch) {
        p.engine = self.engine();
        match *self {
            // ⛔⛔ **`for_kind`, NOT `.kind = k`, AND THAT ONE WORD IS WHY A
            // HARMONICA DID NOT SOUND LIKE A HARMONICA** — Mike, 2026-09-01: *"the
            // Harmonica's don't sound like Harmonica's at all, it sounds like
            // something completely different than an actual harmonica."*
            //
            // Setting only the kind selects the *spec* — the body filter, the
            // reed count, the formants — and leaves every **player-facing**
            // parameter at `Default::default()`. For a reed that default is
            // `for_kind(DrawbarOrgan)`: a Hammond's 888 registration, its key
            // click, its breath and its vibrato. So every harmonica, melodica and
            // accordion in the library has been a harmonica's body driven by an
            // organ's playing. The same held for every bell, every guitar and
            // every voice.
            //
            // ⚠ **These four are the models that publish per-kind values**, and
            // `for_kind` is documented as *"sensible starting points"* for exactly
            // this. `modelled_defaults` still layers each instrument's own
            // character on top afterwards.
            EngineChoice::Modal(k) => p.model.modal = synth::modal::ModalParams::for_kind(k),
            EngineChoice::String(k) => {
                p.model.string = synth::string_voice::StringParams::for_kind(k);
            }
            EngineChoice::Reed(k) => p.model.reed = synth::reed::ReedParams::for_kind(k),
            EngineChoice::Vocal(k) => p.model.vocal = synth::vocal::VocalParams::for_kind(k),
            // ⛔ **These two publish per-kind values now, and did not before.**
            // Their `spec(kind)` gave every instrument its own body and left all
            // sixteen winds and all eight bowed strings sharing one player — one
            // breath level, one vibrato, one attack. See the headers on
            // `WindParams::for_kind` and `BowedParams::for_kind`.
            EngineChoice::Bowed(k) => p.model.bowed = synth::bowed::BowedParams::for_kind(k),
            EngineChoice::Wind(k) => p.model.wind = synth::wind::WindParams::for_kind(k),
            // ⚠ The rest carry their tuning inside the voice's own `spec(kind)`
            // and expose no per-kind parameter set to copy.
            EngineChoice::Piano(k) => p.model.piano.kind = k,
            EngineChoice::DrumMachine(k) => p.model.drum_machine.kind = k,
            EngineChoice::Percussion(k) => p.model.percussion.kind = k,
            EngineChoice::WorldPerc(k) => p.model.worldperc.kind = k,
            EngineChoice::Impact(k) => p.model.impact.kind = k,
            EngineChoice::Signature(k) => p.model.signature.kind = k,
        }
    }
}

/// The instrument-to-engine routing table.
pub fn engine_for(inst: Instrument) -> Option<EngineChoice> {
    use EngineChoice as E;
    use Instrument::*;
    Some(match inst {
        // ---- Struck bars, plates and bells (inharmonic modal banks) ----
        Bell => E::Modal(ModalKind::ChurchBell),
        ChurchBell => E::Modal(ModalKind::ChurchBell),
        TubularBells => E::Modal(ModalKind::TubularBell),
        HandBell => E::Modal(ModalKind::HandBell),
        Chime => E::Modal(ModalKind::TubularBell),
        Glockenspiel => E::Modal(ModalKind::Glockenspiel),
        MusicBox => E::Modal(ModalKind::MusicBox),
        Marimba => E::Modal(ModalKind::Marimba),
        Xylophone => E::Modal(ModalKind::Xylophone),
        Vibraphone => E::Modal(ModalKind::Vibraphone),
        Kalimba => E::Modal(ModalKind::Kalimba),
        Steelpan => E::Modal(ModalKind::Steelpan),
        Gong => E::Modal(ModalKind::Gong),
        Handpan => E::Modal(ModalKind::Handpan),
        Timpani => E::Modal(ModalKind::Timpani),

        // ---- Plucked strings (waveguide + body resonance) ----
        Guitar => E::String(StringKind::AcousticGuitar),
        NylonGuitar => E::String(StringKind::NylonGuitar),
        ElectricGuitar => E::String(StringKind::ElectricGuitar),
        MutedGuitar => E::String(StringKind::MutedGuitar),
        Harp => E::String(StringKind::Harp),
        Koto => E::String(StringKind::Koto),
        Sitar => E::String(StringKind::Sitar),
        Banjo => E::String(StringKind::Banjo),
        Mandolin => E::String(StringKind::Mandolin),
        Ukulele => E::String(StringKind::Ukulele),
        Dulcimer => E::String(StringKind::Dulcimer),
        UprightBass => E::String(StringKind::UprightBass),
        // ⛔⛔ **A slap bass and a fingered pluck are one instrument played two
        // ways, and they were one *patch*** — Mike, 2026-08-31: *"the 'House Slap
        // Bass 1-24' sounds just like all the 'House Pluck Bass 1-24'."* They
        // shared an arm in `generator::archetype` — `PluckBass | SlapBass` — so
        // they were not similar, they were identical. Both are an electric bass
        // string; what separates them is where and how hard it is struck, which
        // is `modelled_defaults`' job below and a physical model's whole point.
        SlapBass => E::String(StringKind::Bass),
        PluckBass => E::String(StringKind::Bass),

        // ---- Bowed strings ----
        Violin => E::Bowed(BowedKind::Violin),
        Viola => E::Bowed(BowedKind::Viola),
        Cello => E::Bowed(BowedKind::Cello),
        DoubleBass => E::Bowed(BowedKind::DoubleBass),
        Erhu => E::Bowed(BowedKind::Erhu),
        Fiddle => E::Bowed(BowedKind::Fiddle),
        Strings => E::Bowed(BowedKind::StringSection),
        // "Dark Strings" is a real section; the Dark tone colour does the rest.
        DarkStrings => E::Bowed(BowedKind::StringSection),
        StringPad => E::Bowed(BowedKind::StringSection),

        // ---- Winds and brass ----
        Flute => E::Wind(WindKind::Flute),
        Piccolo => E::Wind(WindKind::Piccolo),
        PanFlute => E::Wind(WindKind::PanFlute),
        Recorder => E::Wind(WindKind::Recorder),
        Ocarina => E::Wind(WindKind::Ocarina),
        Shakuhachi => E::Wind(WindKind::Shakuhachi),
        Clarinet => E::Wind(WindKind::Clarinet),
        Oboe => E::Wind(WindKind::Oboe),
        Bassoon => E::Wind(WindKind::Bassoon),
        EnglishHorn => E::Wind(WindKind::EnglishHorn),
        Saxophone => E::Wind(WindKind::Saxophone),
        Trumpet => E::Wind(WindKind::Trumpet),
        Trombone => E::Wind(WindKind::Trombone),
        Tuba => E::Wind(WindKind::Tuba),
        Brass => E::Wind(WindKind::Trumpet),
        FrenchHorn => E::Wind(WindKind::FrenchHorn),
        FluteLead => E::Wind(WindKind::Flute),

        // ---- Struck-string keyboards ----
        GrandPiano => E::Piano(PianoKind::GrandPiano),
        AcousticPiano => E::Piano(PianoKind::GrandPiano),
        UprightPiano => E::Piano(PianoKind::UprightPiano),
        HonkyTonkPiano => E::Piano(PianoKind::HonkyTonk),
        ElectricPiano => E::Piano(PianoKind::RhodesEP),
        Wurlitzer => E::Piano(PianoKind::WurlitzerEP),
        Clavinet => E::Piano(PianoKind::Clavinet),
        Harpsichord => E::Piano(PianoKind::Harpsichord),
        Celesta => E::Piano(PianoKind::Celeste),
        ToyPiano => E::Piano(PianoKind::ToyPiano),

        // ---- Free reeds and organs ----
        Organ => E::Reed(ReedKind::DrawbarOrgan),
        RockOrgan => E::Reed(ReedKind::RockOrgan),
        ChurchOrgan => E::Reed(ReedKind::ChurchOrgan),
        Accordion => E::Reed(ReedKind::Accordion),
        Harmonium => E::Reed(ReedKind::Harmonium),
        Harmonica => E::Reed(ReedKind::Harmonica),
        Melodica => E::Reed(ReedKind::Melodica),
        Bandoneon => E::Reed(ReedKind::Bandoneon),

        // ---- Voices ----
        Choir => E::Vocal(VocalKind::Choir),
        MaleChoir => E::Vocal(VocalKind::MaleChoir),
        FemaleChoir => E::Vocal(VocalKind::FemaleChoir),
        BoysChoir => E::Vocal(VocalKind::BoysChoir),
        SoloSoprano => E::Vocal(VocalKind::SoloSoprano),
        SoloTenor => E::Vocal(VocalKind::SoloTenor),
        Whisper => E::Vocal(VocalKind::Whisper),
        ThroatSinging => E::Vocal(VocalKind::ThroatSinging),
        VocalLead => E::Vocal(VocalKind::SoloSoprano),
        ChoirPad => E::Vocal(VocalKind::VocalPad),
        Formant => E::Vocal(VocalKind::VoxHumana),

        // ---- Drum machines ----
        Sub808 => E::DrumMachine(DrumMachineKind::Sub808),
        Kick808 => E::DrumMachine(DrumMachineKind::Kick808),
        Snare808 => E::DrumMachine(DrumMachineKind::Snare808),
        Hat808 => E::DrumMachine(DrumMachineKind::ClosedHat808),
        Clap808 => E::DrumMachine(DrumMachineKind::Clap808),
        Cowbell808 => E::DrumMachine(DrumMachineKind::Cowbell808),
        Kick909 => E::DrumMachine(DrumMachineKind::Kick909),
        Snare909 => E::DrumMachine(DrumMachineKind::Snare909),
        Hat909 => E::DrumMachine(DrumMachineKind::ClosedHat909),
        Clap909 => E::DrumMachine(DrumMachineKind::Clap909),
        Ride909 => E::DrumMachine(DrumMachineKind::Ride909),
        Kick707 => E::DrumMachine(DrumMachineKind::Kick707),
        Snare707 => E::DrumMachine(DrumMachineKind::Snare707),
        Kick606 => E::DrumMachine(DrumMachineKind::Kick606),
        Snare606 => E::DrumMachine(DrumMachineKind::Snare606),
        OpenHat808 => E::DrumMachine(DrumMachineKind::OpenHat808),
        Rimshot808 => E::DrumMachine(DrumMachineKind::Rimshot808),
        Clave808 => E::DrumMachine(DrumMachineKind::Clave808),
        Tom808 => E::DrumMachine(DrumMachineKind::Tom808),
        Conga808 => E::DrumMachine(DrumMachineKind::Conga808),
        Maraca808 => E::DrumMachine(DrumMachineKind::Maraca808),
        Cymbal808 => E::DrumMachine(DrumMachineKind::Cymbal808),
        OpenHat909 => E::DrumMachine(DrumMachineKind::OpenHat909),
        Rimshot909 => E::DrumMachine(DrumMachineKind::Rimshot909),
        Tom909 => E::DrumMachine(DrumMachineKind::Tom909),
        Crash909 => E::DrumMachine(DrumMachineKind::Crash909),
        ClosedHat707 => E::DrumMachine(DrumMachineKind::ClosedHat707),
        OpenHat707 => E::DrumMachine(DrumMachineKind::OpenHat707),
        Tom707 => E::DrumMachine(DrumMachineKind::Tom707),
        Cowbell707 => E::DrumMachine(DrumMachineKind::Cowbell707),
        Clap707 => E::DrumMachine(DrumMachineKind::Clap707),
        ClosedHat606 => E::DrumMachine(DrumMachineKind::ClosedHat606),
        OpenHat606 => E::DrumMachine(DrumMachineKind::OpenHat606),
        Tom606 => E::DrumMachine(DrumMachineKind::Tom606),
        Cymbal606 => E::DrumMachine(DrumMachineKind::Cymbal606),
        SoloStrings => E::Bowed(BowedKind::SoloStrings),
        Whistle => E::Wind(WindKind::Whistle),
        CelestaBar => E::Modal(ModalKind::Celesta),

        // ---- Acoustic percussion, world percussion, impacts, signatures ----
        AcousticSnare => E::Percussion(PercKind::AcousticSnare),
        AcousticKick => E::Percussion(PercKind::AcousticKick),
        RackTom => E::Percussion(PercKind::RackTom),
        FloorTom => E::Percussion(PercKind::FloorTom),
        Conga => E::Percussion(PercKind::Conga),
        Bongo => E::Percussion(PercKind::Bongo),
        Djembe => E::Percussion(PercKind::Djembe),
        Tabla => E::Percussion(PercKind::Tabla),
        Cajon => E::Percussion(PercKind::Cajon),
        Woodblock => E::Percussion(PercKind::Woodblock),
        Claves => E::Percussion(PercKind::Claves),
        Triangle => E::Percussion(PercKind::Triangle),
        Tambourine => E::Percussion(PercKind::Tambourine),
        RideCymbal => E::Percussion(PercKind::RideCymbal),
        CrashCymbal => E::Percussion(PercKind::CrashCymbal),
        HiHatClosed => E::Percussion(PercKind::HiHatClosed),
        HiHatOpen => E::Percussion(PercKind::HiHatOpen),
        AcCowbell => E::Percussion(PercKind::Cowbell),
        Agogo => E::Percussion(PercKind::Agogo),
        Guiro => E::Percussion(PercKind::Guiro),
        AcShaker => E::Percussion(PercKind::Shaker),
        Cabasa => E::WorldPerc(WorldPercKind::Cabasa),
        Caxixi => E::WorldPerc(WorldPercKind::Caxixi),
        Castanets => E::WorldPerc(WorldPercKind::Castanets),
        Vibraslap => E::WorldPerc(WorldPercKind::Vibraslap),
        Maracas => E::WorldPerc(WorldPercKind::Maracas),
        SleighBells => E::WorldPerc(WorldPercKind::SleighBells),
        FingerCymbals => E::WorldPerc(WorldPercKind::FingerCymbals),
        BellTree => E::WorldPerc(WorldPercKind::BellTree),
        TempleBlocks => E::WorldPerc(WorldPercKind::TempleBlocks),
        WoodFish => E::WorldPerc(WorldPercKind::WoodFish),
        Anvil => E::WorldPerc(WorldPercKind::Anvil),
        RainStick => E::WorldPerc(WorldPercKind::RainStick),
        OceanDrum => E::WorldPerc(WorldPercKind::OceanDrum),
        Darbuka => E::WorldPerc(WorldPercKind::Darbuka),
        Riq => E::WorldPerc(WorldPercKind::Riq),
        FrameDrum => E::WorldPerc(WorldPercKind::FrameDrum),
        TalkingDrum => E::WorldPerc(WorldPercKind::TalkingDrum),
        Udu => E::WorldPerc(WorldPercKind::Udu),
        Surdo => E::WorldPerc(WorldPercKind::Surdo),
        Timbale => E::WorldPerc(WorldPercKind::Timbale),
        Cuica => E::WorldPerc(WorldPercKind::Cuica),
        Berimbau => E::WorldPerc(WorldPercKind::Berimbau),
        ChauGong => E::WorldPerc(WorldPercKind::ChauGong),
        OperaGongHigh => E::WorldPerc(WorldPercKind::OperaGongHigh),
        OperaGongLow => E::WorldPerc(WorldPercKind::OperaGongLow),
        WindGong => E::WorldPerc(WorldPercKind::WindGong),
        NippleGong => E::WorldPerc(WorldPercKind::NippleGong),
        TrailerBoom => E::Impact(ImpactKind::TrailerBoom),
        SubDrop => E::Impact(ImpactKind::SubDrop),
        Braam => E::Impact(ImpactKind::Braam),
        MetalHit => E::Impact(ImpactKind::MetalHit),
        GlassShatterHit => E::Impact(ImpactKind::GlassShatterHit),
        CinematicStab => E::Impact(ImpactKind::CinematicStab),
        WhooshImpact => E::Impact(ImpactKind::WhooshImpact),
        ReverseImpact => E::Impact(ImpactKind::ReverseImpact),
        DistortedSlam => E::Impact(ImpactKind::DistortedSlam),
        TaikoHit => E::Impact(ImpactKind::TaikoHit),
        AnvilStrike => E::Impact(ImpactKind::AnvilStrike),
        GranularCollapse => E::Impact(ImpactKind::GranularCollapse),
        RiserImpact => E::Impact(ImpactKind::RiserImpact),
        ThunderCrack => E::Impact(ImpactKind::ThunderCrack),
        ConcreteSlam => E::Impact(ImpactKind::ConcreteSlam),
        BellImpact => E::Impact(ImpactKind::BellImpact),
        DoomsdayHit => E::Impact(ImpactKind::DoomsdayHit),
        ImpactStack => E::Impact(ImpactKind::ImpactStack),
        PaleHymnal => E::Signature(SignatureKind::PaleHymnal),
        Augury => E::Signature(SignatureKind::Augury),
        Glasswake => E::Signature(SignatureKind::Glasswake),
        WoundMechanism => E::Signature(SignatureKind::WoundMechanism),
        NextRoom => E::Signature(SignatureKind::NextRoom),
        OxideBloom => E::Signature(SignatureKind::OxideBloom),
        Leviathan => E::Signature(SignatureKind::Leviathan),
        Shatterpeal => E::Signature(SignatureKind::Shatterpeal),
        Filament => E::Signature(SignatureKind::Filament),
        NaveInhale => E::Signature(SignatureKind::NaveInhale),
        DrownedLyre => E::Signature(SignatureKind::DrownedLyre),
        Loom => E::Signature(SignatureKind::Loom),
        HeldBreath => E::Signature(SignatureKind::HeldBreath),
        BowedIron => E::Signature(SignatureKind::BowedIron),
        Parallax => E::Signature(SignatureKind::Parallax),
        Undertow => E::Signature(SignatureKind::Undertow),

        // Everything else keeps the wavetable archetype, which is what it is
        // good at: synthetic basses, leads, pads and sound design.
        _ => return None,
    })
}
