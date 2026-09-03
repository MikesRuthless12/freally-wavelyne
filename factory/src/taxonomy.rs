//! The instrument and genre taxonomy. Every entry here becomes a generatable
//! preset category, and the cross product (instrument x genre) defines the
//! preset space the browser and the sample-pack exporter draw from.

use serde::{Deserialize, Serialize};

/// A sound's musical role. Grouped into families so the generator can share
/// structural decisions (e.g. all percussion is one-shot and unpitched-ish).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Instrument {
    // --- Bass ---
    SubBass,
    ReeseBass,
    GrowlBass,
    AcidBass,
    FmBass,
    PluckBass,
    WobbleBass,
    HardBass,
    DonkBass,
    UprightBass,
    SlapBass,
    // --- Leads ---
    SawLead,
    SquareLead,
    SuperSawLead,
    PluckLead,
    HardLead,
    ChipLead,
    FluteLead,
    VocalLead,
    // --- Pads ---
    WarmPad,
    StringPad,
    ChoirPad,
    GlassPad,
    EvolvingPad,
    DronePad,
    // --- Keys ---
    ElectricPiano,
    AcousticPiano,
    Clavinet,
    Organ,
    Harpsichord,
    Accordion,
    // --- Plucked / strings ---
    Pluck,
    Guitar,
    MutedGuitar,
    Harp,
    Sitar,
    Koto,
    Banjo,
    // --- Mallets & bells ---
    Bell,
    Marimba,
    Kalimba,
    Vibraphone,
    Glockenspiel,
    MusicBox,
    Chime,
    Steelpan,
    // --- Orchestral & winds ---
    SynthBrass,
    Brass,
    FrenchHorn,
    Strings,
    Violin,
    Cello,
    Flute,
    Clarinet,
    Oboe,
    PanFlute,
    Saxophone,
    // --- Voice ---
    Choir,
    VoxChop,
    Formant,
    // --- Percussion (one-shots) ---
    Kick,
    Snare,
    Clap,
    HiHat,
    OpenHat,
    Tom,
    Rimshot,
    Cowbell,
    Cymbal,
    Percussion,
    Shaker,
    // --- Sequenced / rhythmic ---
    Arp,
    Stab,
    Chord,
    // --- Sound design / FX ---
    Riser,
    Downlifter,
    Impact,
    Sweep,
    Drone,
    Atmosphere,
    Texture,
    Noise,

    // --- Acoustic instruments added with the physically-modelled engines ---
    ChurchBell,
    TubularBells,
    HandBell,
    Xylophone,
    Gong,
    Handpan,
    Timpani,
    NylonGuitar,
    ElectricGuitar,
    Mandolin,
    Ukulele,
    Dulcimer,
    Viola,
    DoubleBass,
    Erhu,
    Fiddle,
    Piccolo,
    Recorder,
    Ocarina,
    Shakuhachi,
    EnglishHorn,
    Bassoon,
    Trumpet,
    Trombone,
    Tuba,
    UprightPiano,
    HonkyTonkPiano,
    Wurlitzer,
    Celesta,
    ToyPiano,
    RockOrgan,
    ChurchOrgan,
    Harmonium,
    Harmonica,
    Melodica,
    Bandoneon,
    MaleChoir,
    FemaleChoir,
    BoysChoir,
    SoloSoprano,
    SoloTenor,
    Whisper,
    ThroatSinging,

    // --- Classic drum machines ---
    Sub808,
    Kick808,
    Snare808,
    Hat808,
    Clap808,
    Cowbell808,
    Kick909,
    Snare909,
    Hat909,
    Clap909,
    Ride909,
    Kick707,
    Snare707,
    Kick606,
    Snare606,
    GrandPiano,
    DarkStrings,
    DarkPad,

    // --- Modelled acoustic percussion, world percussion, impacts and
    // --- signature character instruments ---
    AcousticSnare,
    AcousticKick,
    RackTom,
    FloorTom,
    Conga,
    Bongo,
    Djembe,
    Tabla,
    Cajon,
    Woodblock,
    Claves,
    Triangle,
    Tambourine,
    RideCymbal,
    CrashCymbal,
    HiHatClosed,
    HiHatOpen,
    AcCowbell,
    Agogo,
    Guiro,
    AcShaker,
    Cabasa,
    Caxixi,
    Castanets,
    Vibraslap,
    Maracas,
    SleighBells,
    FingerCymbals,
    BellTree,
    TempleBlocks,
    WoodFish,
    Anvil,
    RainStick,
    OceanDrum,
    Darbuka,
    Riq,
    FrameDrum,
    TalkingDrum,
    Udu,
    Surdo,
    Timbale,
    Cuica,
    Berimbau,
    ChauGong,
    OperaGongHigh,
    OperaGongLow,
    WindGong,
    NippleGong,
    TrailerBoom,
    SubDrop,
    Braam,
    MetalHit,
    GlassShatterHit,
    CinematicStab,
    WhooshImpact,
    ReverseImpact,
    DistortedSlam,
    TaikoHit,
    AnvilStrike,
    GranularCollapse,
    RiserImpact,
    ThunderCrack,
    ConcreteSlam,
    BellImpact,
    DoomsdayHit,
    ImpactStack,
    PaleHymnal,
    Augury,
    Glasswake,
    WoundMechanism,
    NextRoom,
    OxideBloom,
    Leviathan,
    Shatterpeal,
    Filament,
    NaveInhale,
    DrownedLyre,
    Loom,
    HeldBreath,
    BowedIron,
    Parallax,
    Undertow,
    // ⛔⛔ **APPENDED, NEVER INSERTED — AN INDEX IS A SAVED PROJECT'S ONLY NAME
    // FOR A SOUND.** These twenty-three first went in beside their own drum
    // machines, which read better and was silently destructive: `GrandPiano`
    // moved from index 140 to 163 and eighty-five instruments shifted with it.
    //
    // ⚠ **Two things break, and neither one says so.** `PartSound.preset` is
    // `format_id`'s dotted string whose first field is `index_of_instrument`, so
    // a project saved as `"140.3.0.0.0"` meaning Grand Piano reopens as an 808
    // Open Hat. And `PresetId::seed()` is a function of that index, so shifting
    // it re-rolls **85 × 69 × 24 = 140,760 presets** — exactly what `seed`'s own
    // doc forbids: *"moves any sound a producer has already saved to a different
    // patch under the same name — silently, on their next reopen."*
    //
    // ▶ **So this list is APPEND-ONLY**, the rule `ARTICULATIONS` already states
    // for itself. Grouping is what `family()` and the browser are for; the order
    // here is a wire format.
    //
    // ⚠ **What these are:** voices the DSP already made that nothing could reach
    // — each is a variant of an engine's own `Kind` that `engine_map` never
    // named, so a producer could not select an 808 open hat, a 909 tom or a 707
    // cowbell however hard they looked. Found by diffing each engine's `Kind`
    // against the map rather than by guessing at gaps.
    OpenHat808,
    Rimshot808,
    Clave808,
    Tom808,
    Conga808,
    Maraca808,
    Cymbal808,
    OpenHat909,
    Rimshot909,
    Tom909,
    Crash909,
    ClosedHat707,
    OpenHat707,
    Tom707,
    Cowbell707,
    Clap707,
    ClosedHat606,
    OpenHat606,
    Tom606,
    Cymbal606,
    SoloStrings,
    Whistle,
    CelestaBar,
}

impl Instrument {
    pub const ALL: &'static [Instrument] = &[
        Instrument::SubBass,
        Instrument::ReeseBass,
        Instrument::GrowlBass,
        Instrument::AcidBass,
        Instrument::FmBass,
        Instrument::PluckBass,
        Instrument::WobbleBass,
        Instrument::HardBass,
        Instrument::DonkBass,
        Instrument::UprightBass,
        Instrument::SlapBass,
        Instrument::SawLead,
        Instrument::SquareLead,
        Instrument::SuperSawLead,
        Instrument::PluckLead,
        Instrument::HardLead,
        Instrument::ChipLead,
        Instrument::FluteLead,
        Instrument::VocalLead,
        Instrument::WarmPad,
        Instrument::StringPad,
        Instrument::ChoirPad,
        Instrument::GlassPad,
        Instrument::EvolvingPad,
        Instrument::DronePad,
        Instrument::ElectricPiano,
        Instrument::AcousticPiano,
        Instrument::Clavinet,
        Instrument::Organ,
        Instrument::Harpsichord,
        Instrument::Accordion,
        Instrument::Pluck,
        Instrument::Guitar,
        Instrument::MutedGuitar,
        Instrument::Harp,
        Instrument::Sitar,
        Instrument::Koto,
        Instrument::Banjo,
        Instrument::Bell,
        Instrument::Marimba,
        Instrument::Kalimba,
        Instrument::Vibraphone,
        Instrument::Glockenspiel,
        Instrument::MusicBox,
        Instrument::Chime,
        Instrument::Steelpan,
        Instrument::SynthBrass,
        Instrument::Brass,
        Instrument::FrenchHorn,
        Instrument::Strings,
        Instrument::Violin,
        Instrument::Cello,
        Instrument::Flute,
        Instrument::Clarinet,
        Instrument::Oboe,
        Instrument::PanFlute,
        Instrument::Saxophone,
        Instrument::Choir,
        Instrument::VoxChop,
        Instrument::Formant,
        Instrument::Kick,
        Instrument::Snare,
        Instrument::Clap,
        Instrument::HiHat,
        Instrument::OpenHat,
        Instrument::Tom,
        Instrument::Rimshot,
        Instrument::Cowbell,
        Instrument::Cymbal,
        Instrument::Percussion,
        Instrument::Shaker,
        Instrument::Arp,
        Instrument::Stab,
        Instrument::Chord,
        Instrument::Riser,
        Instrument::Downlifter,
        Instrument::Impact,
        Instrument::Sweep,
        Instrument::Drone,
        Instrument::Atmosphere,
        Instrument::Texture,
        Instrument::Noise,
        Instrument::ChurchBell,
        Instrument::TubularBells,
        Instrument::HandBell,
        Instrument::Xylophone,
        Instrument::Gong,
        Instrument::Handpan,
        Instrument::Timpani,
        Instrument::NylonGuitar,
        Instrument::ElectricGuitar,
        Instrument::Mandolin,
        Instrument::Ukulele,
        Instrument::Dulcimer,
        Instrument::Viola,
        Instrument::DoubleBass,
        Instrument::Erhu,
        Instrument::Fiddle,
        Instrument::Piccolo,
        Instrument::Recorder,
        Instrument::Ocarina,
        Instrument::Shakuhachi,
        Instrument::EnglishHorn,
        Instrument::Bassoon,
        Instrument::Trumpet,
        Instrument::Trombone,
        Instrument::Tuba,
        Instrument::UprightPiano,
        Instrument::HonkyTonkPiano,
        Instrument::Wurlitzer,
        Instrument::Celesta,
        Instrument::ToyPiano,
        Instrument::RockOrgan,
        Instrument::ChurchOrgan,
        Instrument::Harmonium,
        Instrument::Harmonica,
        Instrument::Melodica,
        Instrument::Bandoneon,
        Instrument::MaleChoir,
        Instrument::FemaleChoir,
        Instrument::BoysChoir,
        Instrument::SoloSoprano,
        Instrument::SoloTenor,
        Instrument::Whisper,
        Instrument::ThroatSinging,
        Instrument::Sub808,
        Instrument::Kick808,
        Instrument::Snare808,
        Instrument::Hat808,
        Instrument::Clap808,
        Instrument::Cowbell808,
        Instrument::Kick909,
        Instrument::Snare909,
        Instrument::Hat909,
        Instrument::Clap909,
        Instrument::Ride909,
        Instrument::Kick707,
        Instrument::Snare707,
        Instrument::Kick606,
        Instrument::Snare606,
        Instrument::GrandPiano,
        Instrument::DarkStrings,
        Instrument::DarkPad,
        Instrument::AcousticSnare,
        Instrument::AcousticKick,
        Instrument::RackTom,
        Instrument::FloorTom,
        Instrument::Conga,
        Instrument::Bongo,
        Instrument::Djembe,
        Instrument::Tabla,
        Instrument::Cajon,
        Instrument::Woodblock,
        Instrument::Claves,
        Instrument::Triangle,
        Instrument::Tambourine,
        Instrument::RideCymbal,
        Instrument::CrashCymbal,
        Instrument::HiHatClosed,
        Instrument::HiHatOpen,
        Instrument::AcCowbell,
        Instrument::Agogo,
        Instrument::Guiro,
        Instrument::AcShaker,
        Instrument::Cabasa,
        Instrument::Caxixi,
        Instrument::Castanets,
        Instrument::Vibraslap,
        Instrument::Maracas,
        Instrument::SleighBells,
        Instrument::FingerCymbals,
        Instrument::BellTree,
        Instrument::TempleBlocks,
        Instrument::WoodFish,
        Instrument::Anvil,
        Instrument::RainStick,
        Instrument::OceanDrum,
        Instrument::Darbuka,
        Instrument::Riq,
        Instrument::FrameDrum,
        Instrument::TalkingDrum,
        Instrument::Udu,
        Instrument::Surdo,
        Instrument::Timbale,
        Instrument::Cuica,
        Instrument::Berimbau,
        Instrument::ChauGong,
        Instrument::OperaGongHigh,
        Instrument::OperaGongLow,
        Instrument::WindGong,
        Instrument::NippleGong,
        Instrument::TrailerBoom,
        Instrument::SubDrop,
        Instrument::Braam,
        Instrument::MetalHit,
        Instrument::GlassShatterHit,
        Instrument::CinematicStab,
        Instrument::WhooshImpact,
        Instrument::ReverseImpact,
        Instrument::DistortedSlam,
        Instrument::TaikoHit,
        Instrument::AnvilStrike,
        Instrument::GranularCollapse,
        Instrument::RiserImpact,
        Instrument::ThunderCrack,
        Instrument::ConcreteSlam,
        Instrument::BellImpact,
        Instrument::DoomsdayHit,
        Instrument::ImpactStack,
        Instrument::PaleHymnal,
        Instrument::Augury,
        Instrument::Glasswake,
        Instrument::WoundMechanism,
        Instrument::NextRoom,
        Instrument::OxideBloom,
        Instrument::Leviathan,
        Instrument::Shatterpeal,
        Instrument::Filament,
        Instrument::NaveInhale,
        Instrument::DrownedLyre,
        Instrument::Loom,
        Instrument::HeldBreath,
        Instrument::BowedIron,
        Instrument::Parallax,
        Instrument::Undertow,
        // ⚠ Appended, for the reason the enum states.
        Instrument::OpenHat808,
        Instrument::Rimshot808,
        Instrument::Clave808,
        Instrument::Tom808,
        Instrument::Conga808,
        Instrument::Maraca808,
        Instrument::Cymbal808,
        Instrument::OpenHat909,
        Instrument::Rimshot909,
        Instrument::Tom909,
        Instrument::Crash909,
        Instrument::ClosedHat707,
        Instrument::OpenHat707,
        Instrument::Tom707,
        Instrument::Cowbell707,
        Instrument::Clap707,
        Instrument::ClosedHat606,
        Instrument::OpenHat606,
        Instrument::Tom606,
        Instrument::Cymbal606,
        Instrument::SoloStrings,
        Instrument::Whistle,
        Instrument::CelestaBar,
    ];

    pub fn name(&self) -> &'static str {
        use Instrument::*;
        match self {
            SubBass => "Sub Bass",
            ReeseBass => "Reese Bass",
            GrowlBass => "Growl Bass",
            AcidBass => "Acid Bass",
            FmBass => "FM Bass",
            PluckBass => "Pluck Bass",
            WobbleBass => "Wobble Bass",
            HardBass => "Hard Bass",
            DonkBass => "Donk Bass",
            UprightBass => "Upright Bass",
            SlapBass => "Slap Bass",
            SawLead => "Saw Lead",
            SquareLead => "Square Lead",
            SuperSawLead => "Supersaw Lead",
            PluckLead => "Pluck Lead",
            HardLead => "Hard Lead",
            ChipLead => "Chip Lead",
            FluteLead => "Flute Lead",
            VocalLead => "Vocal Lead",
            WarmPad => "Warm Pad",
            StringPad => "String Pad",
            ChoirPad => "Choir Pad",
            GlassPad => "Glass Pad",
            EvolvingPad => "Evolving Pad",
            DronePad => "Drone Pad",
            ElectricPiano => "Electric Piano",
            AcousticPiano => "Acoustic Piano",
            Clavinet => "Clavinet",
            Organ => "Organ",
            Harpsichord => "Harpsichord",
            Accordion => "Accordion",
            Pluck => "Pluck",
            Guitar => "Guitar",
            MutedGuitar => "Muted Guitar",
            Harp => "Harp",
            Sitar => "Sitar",
            Koto => "Koto",
            Banjo => "Banjo",
            Bell => "Bell",
            Marimba => "Marimba",
            Kalimba => "Kalimba",
            Vibraphone => "Vibraphone",
            Glockenspiel => "Glockenspiel",
            MusicBox => "Music Box",
            Chime => "Chime",
            Steelpan => "Steelpan",
            SynthBrass => "Synth Brass",
            Brass => "Brass",
            FrenchHorn => "French Horn",
            Strings => "Strings",
            Violin => "Violin",
            Cello => "Cello",
            Flute => "Flute",
            Clarinet => "Clarinet",
            Oboe => "Oboe",
            PanFlute => "Pan Flute",
            Saxophone => "Saxophone",
            Choir => "Choir",
            VoxChop => "Vox Chop",
            Formant => "Formant",
            Kick => "Kick",
            Snare => "Snare",
            Clap => "Clap",
            HiHat => "Hi-Hat",
            OpenHat => "Open Hat",
            Tom => "Tom",
            Rimshot => "Rimshot",
            Cowbell => "Cowbell",
            Cymbal => "Cymbal",
            Percussion => "Percussion",
            Shaker => "Shaker",
            Arp => "Arp",
            Stab => "Stab",
            Chord => "Chord",
            Riser => "Riser",
            Downlifter => "Downlifter",
            Impact => "Impact",
            Sweep => "Sweep",
            Drone => "Drone",
            Atmosphere => "Atmosphere",
            Texture => "Texture",
            Noise => "Noise",
            ChurchBell => "Church Bell",
            TubularBells => "Tubular Bells",
            HandBell => "Hand Bell",
            Xylophone => "Xylophone",
            Gong => "Gong",
            Handpan => "Handpan",
            Timpani => "Timpani",
            NylonGuitar => "Nylon Guitar",
            ElectricGuitar => "Electric Guitar",
            Mandolin => "Mandolin",
            Ukulele => "Ukulele",
            Dulcimer => "Dulcimer",
            Viola => "Viola",
            DoubleBass => "Double Bass",
            Erhu => "Erhu",
            Fiddle => "Fiddle",
            Piccolo => "Piccolo",
            Recorder => "Recorder",
            Ocarina => "Ocarina",
            Shakuhachi => "Shakuhachi",
            EnglishHorn => "English Horn",
            Bassoon => "Bassoon",
            Trumpet => "Trumpet",
            Trombone => "Trombone",
            Tuba => "Tuba",
            UprightPiano => "Upright Piano",
            HonkyTonkPiano => "Honky-Tonk Piano",
            Wurlitzer => "Wurlitzer",
            Celesta => "Celesta",
            ToyPiano => "Toy Piano",
            RockOrgan => "Rock Organ",
            ChurchOrgan => "Church Organ",
            Harmonium => "Harmonium",
            Harmonica => "Harmonica",
            Melodica => "Melodica",
            Bandoneon => "Bandoneon",
            MaleChoir => "Male Choir",
            FemaleChoir => "Female Choir",
            BoysChoir => "Boys Choir",
            SoloSoprano => "Solo Soprano",
            SoloTenor => "Solo Tenor",
            Whisper => "Whisper",
            ThroatSinging => "Throat Singing",
            Sub808 => "808 Sub",
            Kick808 => "808 Kick",
            Snare808 => "808 Snare",
            Hat808 => "808 Hat",
            Clap808 => "808 Clap",
            Cowbell808 => "808 Cowbell",
            Kick909 => "909 Kick",
            Snare909 => "909 Snare",
            Hat909 => "909 Hat",
            Clap909 => "909 Clap",
            Ride909 => "909 Ride",
            Kick707 => "707 Kick",
            Snare707 => "707 Snare",
            Kick606 => "606 Kick",
            Snare606 => "606 Snare",
            OpenHat808 => "808 Open Hat",
            Rimshot808 => "808 Rimshot",
            Clave808 => "808 Clave",
            Tom808 => "808 Tom",
            Conga808 => "808 Conga",
            Maraca808 => "808 Maraca",
            Cymbal808 => "808 Cymbal",
            OpenHat909 => "909 Open Hat",
            Rimshot909 => "909 Rimshot",
            Tom909 => "909 Tom",
            Crash909 => "909 Crash",
            ClosedHat707 => "707 Closed Hat",
            OpenHat707 => "707 Open Hat",
            Tom707 => "707 Tom",
            Cowbell707 => "707 Cowbell",
            Clap707 => "707 Clap",
            ClosedHat606 => "606 Closed Hat",
            OpenHat606 => "606 Open Hat",
            Tom606 => "606 Tom",
            Cymbal606 => "606 Cymbal",
            SoloStrings => "Solo Strings",
            Whistle => "Whistle",
            CelestaBar => "Celesta Bar",
            GrandPiano => "Grand Piano",
            DarkStrings => "Dark Strings",
            DarkPad => "Dark Pad",
            AcousticSnare => "Acoustic Snare",
            AcousticKick => "Acoustic Kick",
            RackTom => "Rack Tom",
            FloorTom => "Floor Tom",
            Conga => "Conga",
            Bongo => "Bongo",
            Djembe => "Djembe",
            Tabla => "Tabla",
            Cajon => "Cajon",
            Woodblock => "Woodblock",
            Claves => "Claves",
            Triangle => "Triangle",
            Tambourine => "Tambourine",
            RideCymbal => "Ride Cymbal",
            CrashCymbal => "Crash Cymbal",
            HiHatClosed => "Hi Hat Closed",
            HiHatOpen => "Hi Hat Open",
            // ⛔⛔ **DISTINCT NAMES, BECAUSE THE BROWSER ADDRESSES BY NAME.**
            // These read "Cowbell" and "Shaker", identical to the two rhythmic
            // instruments above, and `packs.ts::filtersAt` walks its tree with
            // `find(node => node.name === step)` — so the first match won every
            // time and **`AcCowbell`'s and `AcShaker`'s 1,656 presets each were
            // unreachable from the tree**, with a duplicate-React-key warning
            // beside them.
            //
            // ⚠ It was also a plain UX bug: two rows reading "Cowbell" give a
            // producer no way to tell which is the acoustic one either. `Ac` is
            // what the variants have always meant — now it is what they say.
            AcCowbell => "Acoustic Cowbell",
            Agogo => "Agogo",
            Guiro => "Guiro",
            AcShaker => "Acoustic Shaker",
            Cabasa => "Cabasa",
            Caxixi => "Caxixi",
            Castanets => "Castanets",
            Vibraslap => "Vibraslap",
            Maracas => "Maracas",
            SleighBells => "Sleigh Bells",
            FingerCymbals => "Finger Cymbals",
            BellTree => "Bell Tree",
            TempleBlocks => "Temple Blocks",
            WoodFish => "Wood Fish",
            Anvil => "Anvil",
            RainStick => "Rain Stick",
            OceanDrum => "Ocean Drum",
            Darbuka => "Darbuka",
            Riq => "Riq",
            FrameDrum => "Frame Drum",
            TalkingDrum => "Talking Drum",
            Udu => "Udu",
            Surdo => "Surdo",
            Timbale => "Timbale",
            Cuica => "Cuica",
            Berimbau => "Berimbau",
            ChauGong => "Chau Gong",
            OperaGongHigh => "Opera Gong High",
            OperaGongLow => "Opera Gong Low",
            WindGong => "Wind Gong",
            NippleGong => "Nipple Gong",
            TrailerBoom => "Trailer Boom",
            SubDrop => "Sub Drop",
            Braam => "Braam",
            MetalHit => "Metal Hit",
            GlassShatterHit => "Glass Shatter Hit",
            CinematicStab => "Cinematic Stab",
            WhooshImpact => "Whoosh Impact",
            ReverseImpact => "Reverse Impact",
            DistortedSlam => "Distorted Slam",
            TaikoHit => "Taiko Hit",
            AnvilStrike => "Anvil Strike",
            GranularCollapse => "Granular Collapse",
            RiserImpact => "Riser Impact",
            ThunderCrack => "Thunder Crack",
            ConcreteSlam => "Concrete Slam",
            BellImpact => "Bell Impact",
            DoomsdayHit => "Doomsday Hit",
            ImpactStack => "Impact Stack",
            PaleHymnal => "Pale Hymnal",
            Augury => "Augury",
            Glasswake => "Glasswake",
            WoundMechanism => "Wound Mechanism",
            NextRoom => "Next Room",
            OxideBloom => "Oxide Bloom",
            Leviathan => "Leviathan",
            Shatterpeal => "Shatterpeal",
            Filament => "Filament",
            NaveInhale => "Nave Inhale",
            DrownedLyre => "Drowned Lyre",
            Loom => "Loom",
            HeldBreath => "Held Breath",
            BowedIron => "Bowed Iron",
            Parallax => "Parallax",
            Undertow => "Undertow",
        }
    }

    /// Which generator this instrument is *for* (TASK-191).
    ///
    /// ⛔⛔ **DERIVED FROM THE FAMILY, NEVER HAND-AUTHORED.** TASK-191 is
    /// explicit: with 225 instruments today and 975 after TASK-186, a
    /// hand-written role per instrument is a table that is wrong the day it is
    /// written and wronger every release. The family already answers it for
    /// almost everything — a bass is for the bass part — so this is one `match`
    /// over eleven families plus the handful that genuinely disagree.
    ///
    /// ⚠ **The overrides are the point, and each one is a real disagreement.**
    /// `Family::Keys` is chords by default, but a `Clavinet` is a rhythmic
    /// counter-line far more often than it is a pad of chords; `Family::Plucked`
    /// covers both a harp holding a chord and a guitar answering a vocal.
    ///
    /// ⚠ **A default, not a restriction.** This is what a randomize or a
    /// browser filter reaches for when the producer has not said otherwise —
    /// nothing here stops anybody loading a sub-bass onto the melody.
    pub fn role(&self) -> Role {
        use Instrument::*;
        // ⛔ The overrides first, so the family below is genuinely a default
        // rather than something this has to work around.
        match self {
            // A clav is a rhythm instrument that happens to have keys.
            Clavinet => return Role::Counter,
            // A pluck lead is named for its envelope, not its job.
            PluckBass => return Role::Bass,
            // Vocal leads carry the tune whatever family they are filed under.
            VocalLead | FluteLead => return Role::Melody,
            _ => {}
        }
        match self.family() {
            Family::Bass => Role::Bass,
            Family::Lead => Role::Melody,
            Family::Pad | Family::Keys | Family::Orchestral => Role::Chords,
            // ⚠ Plucked and mallet instruments answer rather than lead — a
            // marimba under a vocal is a counter-line, not the melody.
            Family::Plucked | Family::Mallet | Family::Vocal => Role::Counter,
            // ⚠ Percussion, rhythmic and FX have no pitched part of their own.
            // `None` is honest: a randomize that assigned a riser to the bass
            // would be worse than one that skipped it.
            Family::Percussion | Family::Rhythmic | Family::Fx => Role::None,
        }
    }

    /// **Every** generator this instrument is any good for (TASK-191).
    ///
    /// Mike, 2026-08-27: *"i also need stuff like 'Melody', 'Chords', etc. to
    /// filter them further, so that way someone can fine-tune their generators,
    /// not just use an instrument."*
    ///
    /// ⛔⛔ **A SET, BECAUSE THE RELATION IS MANY-TO-MANY, and treating it as one
    /// value is the trap this entry names.** A Pad serves Chords and never
    /// Bassline; a **Pluck serves Melody *or* Chords**; a sub serves Bassline
    /// alone. [`Self::role`] answers the *primary* one — what a randomize
    /// reaches for when nothing else is said — and this answers what a producer
    /// filtering the browser means.
    ///
    /// ⛔ **DERIVED WITH OVERRIDES, NEVER HAND-AUTHORED PER INSTRUMENT.** There
    /// are 225 instruments today and 975 after TASK-186; a written list is 975
    /// edits that rot the first time a family is re-balanced. The rule is the
    /// family, and [`Self::role`]'s override table is what a human maintains.
    ///
    /// ⚠ **The register is deliberately not in the rule yet.** The entry names
    /// "`Family` + the engine + the instrument's playable register"; there is no
    /// per-instrument range on this type, and inventing one to satisfy a
    /// sentence would be a second set of numbers to keep true. Family plus the
    /// overrides is what the data actually supports today.
    #[must_use]
    pub fn roles(&self) -> &'static [Role] {
        // ⛔ **The primary role always leads**, so a producer filtering by it
        // gets the instruments that are *for* that job before the ones that will
        // do it. `role()` carries the override table; this widens its answer.
        match self.role() {
            // Nothing a pitched generator wants. Honest rather than absent —
            // see `Role::None`.
            Role::None => &[],
            // ⚠ A sub is a bassline and nothing else. Widening this is how a
            // producer filtering for Chords meets a sub-bass.
            Role::Bass => &[Role::Bass],
            Role::Melody => match self.family() {
                // A lead can answer as well as lead.
                Family::Lead | Family::Orchestral => &[Role::Melody, Role::Counter],
                _ => &[Role::Melody],
            },
            Role::Counter => match self.family() {
                // ⚠ **A guitar strums and a harp holds**, which is the entry's
                // own example of why this is a set: "a Pluck serves Melody *or*
                // Chords".
                Family::Plucked => &[Role::Counter, Role::Melody, Role::Chords],
                Family::Mallet => &[Role::Counter, Role::Melody],
                // A choir holds a chord as readily as it answers a line.
                Family::Vocal => &[Role::Counter, Role::Chords],
                _ => &[Role::Counter],
            },
            Role::Chords => match self.family() {
                // A piano plays the tune. An organ and a harpsichord do too.
                Family::Keys => &[Role::Chords, Role::Melody, Role::Counter],
                // Strings hold the harmony and a violin carries a line.
                Family::Orchestral => &[Role::Chords, Role::Melody, Role::Counter],
                // ⚠ A pad is chords and only chords: that is what a pad is.
                _ => &[Role::Chords],
            },
        }
    }

    /// Broad family, used to share generator logic and to group the browser.
    pub fn family(&self) -> Family {
        use Instrument::*;
        match self {
            SubBass | ReeseBass | GrowlBass | AcidBass | FmBass | PluckBass | WobbleBass
            | HardBass | DonkBass | UprightBass | SlapBass => Family::Bass,
            SawLead | SquareLead | SuperSawLead | PluckLead | HardLead | ChipLead | FluteLead
            | VocalLead => Family::Lead,
            WarmPad | StringPad | ChoirPad | GlassPad | EvolvingPad | DronePad => Family::Pad,
            ElectricPiano | AcousticPiano | Clavinet | Organ | Harpsichord | Accordion => {
                Family::Keys
            }
            Pluck | Guitar | MutedGuitar | Harp | Sitar | Koto | Banjo => Family::Plucked,
            Bell | Marimba | Kalimba | Vibraphone | Glockenspiel | MusicBox | Chime | Steelpan => {
                Family::Mallet
            }
            SynthBrass | Brass | FrenchHorn | Strings | Violin | Cello | Flute | Clarinet
            | Oboe | PanFlute | Saxophone => Family::Orchestral,
            Choir | VoxChop | Formant => Family::Vocal,
            Kick | Snare | Clap | HiHat | OpenHat | Tom | Rimshot | Cowbell | Cymbal
            | Percussion | Shaker => Family::Percussion,
            Arp | Stab | Chord => Family::Rhythmic,
            Riser | Downlifter | Impact | Sweep | Drone | Atmosphere | Texture | Noise => {
                Family::Fx
            }

            // --- Modelled acoustic additions ---
            ChurchBell | TubularBells | HandBell | Xylophone | Gong | Handpan | Timpani => {
                Family::Mallet
            }
            NylonGuitar | ElectricGuitar | Mandolin | Ukulele | Dulcimer => Family::Plucked,
            Viola | DoubleBass | Erhu | Fiddle | Piccolo | Recorder | Ocarina | Shakuhachi
            | EnglishHorn | Bassoon | Trumpet | Trombone | Tuba => Family::Orchestral,
            UprightPiano | HonkyTonkPiano | Wurlitzer | Celesta | ToyPiano | RockOrgan
            | ChurchOrgan | Harmonium | Harmonica | Melodica | Bandoneon => Family::Keys,
            MaleChoir | FemaleChoir | BoysChoir | SoloSoprano | SoloTenor | Whisper
            | ThroatSinging => Family::Vocal,

            // --- Drum machines ---
            Sub808 => Family::Bass, // the 808 sub is played as a bass, not a drum
            Kick808 | Snare808 | Hat808 | Clap808 | Cowbell808 | Kick909 | Snare909 | Hat909
            | Clap909 | Ride909 | Kick707 | Snare707 | Kick606 | Snare606 | OpenHat808
            | Rimshot808 | Clave808 | Tom808 | Conga808 | Maraca808 | Cymbal808 | OpenHat909
            | Rimshot909 | Tom909 | Crash909 | ClosedHat707 | OpenHat707 | Tom707 | Cowbell707
            | Clap707 | ClosedHat606 | OpenHat606 | Tom606 | Cymbal606 => Family::Percussion,
            SoloStrings | Whistle => Family::Orchestral,
            CelestaBar => Family::Mallet,
            GrandPiano => Family::Keys,
            DarkStrings => Family::Orchestral,
            DarkPad => Family::Pad,
            AcousticSnare | AcousticKick | RackTom | FloorTom | Conga | Bongo | Djembe | Tabla
            | Cajon | Woodblock | Claves | Triangle | Tambourine | RideCymbal | CrashCymbal
            | HiHatClosed | HiHatOpen | AcCowbell | Agogo | Guiro | AcShaker | Cabasa | Caxixi
            | Castanets | Vibraslap | Maracas | SleighBells | FingerCymbals | BellTree
            | TempleBlocks | WoodFish | Anvil | RainStick | OceanDrum | Darbuka | Riq
            | FrameDrum | TalkingDrum | Udu | Surdo | Timbale | Cuica | Berimbau | ChauGong
            | OperaGongHigh | OperaGongLow | WindGong | NippleGong => Family::Percussion,
            TrailerBoom | SubDrop | Braam | MetalHit | GlassShatterHit | CinematicStab
            | WhooshImpact | ReverseImpact | DistortedSlam | TaikoHit | AnvilStrike
            | GranularCollapse | RiserImpact | ThunderCrack | ConcreteSlam | BellImpact
            | DoomsdayHit | ImpactStack | PaleHymnal | Augury | Glasswake | WoundMechanism
            | NextRoom | OxideBloom | Leviathan | Shatterpeal | Filament | NaveInhale
            | DrownedLyre | Loom | HeldBreath | BowedIron | Parallax | Undertow => Family::Fx,
        }
    }

    /// A sensible MIDI note to audition/render this instrument at.
    pub fn audition_note(&self) -> u8 {
        use Instrument::*;
        // ⛔⛔ **PER INSTRUMENT, NOT PER FAMILY** (Mike, 2026-08-29): *"they
        // should be in their best 'one shot' mode, which is the note that they
        // sound like a real instrument in, so if a violin goes to c3, then it is
        // in c3, but if a tuba goes to c5 for it's best lane, then it has a c5
        // one shot"*.
        //
        // ⚠ **What this replaced answered C4 for everything except a bass** — so
        // a tuba and a piccolo were auditioned on the same note, two octaves
        // from where either of them is convincing, and a double bass above its
        // own top string. `synth::audition` renders the browser's previews
        // through this, and `pack.rs` renders its slots through it, so the two
        // cannot disagree about what an instrument sounds like.
        match self {
            // ⚠ C1. A sub is felt rather than heard, and an octave up is a note
            // nobody writes on one.
            SubBass | Sub808 | SubDrop => 24,
            // C2, where the bass instruments in a record actually sit.
            ReeseBass | GrowlBass | AcidBass | FmBass | PluckBass | WobbleBass | HardBass
            | DonkBass | UprightBass | SlapBass | DoubleBass | Tuba | Trombone | Bassoon => 36,
            // C3 for the tenor voices: written low, and thin an octave up.
            Cello | FrenchHorn | Erhu | ThroatSinging | DronePad | DarkPad | DarkStrings
            | Harmonium | Bandoneon | Accordion | Timpani => 48,
            // C6 for the instruments that only sound like themselves up there.
            Piccolo | Glockenspiel | Celesta | MusicBox | Chime | TubularBells | HandBell
            | BellTree | FingerCymbals | Triangle => 84,
            // C5 for the bright half of the orchestra and the small mallets.
            Violin | Flute | Ocarina | PanFlute | Recorder | Shakuhachi | SoloSoprano
            | Xylophone | Kalimba | Marimba | Vibraphone | Steelpan | Handpan | Mandolin
            | Ukulele => 72,
            // ⚠ **C4 for everything else, and it is an answer rather than a
            // fallback**: keys, guitars, pads, leads, choirs and chopped voices
            // are all written around middle C, which is where a producer expects
            // a preview to land.
            _ => 60,
        }
    }

    /// How long a rendered one-shot should be gated and allowed to ring out.
    /// Returns `(gate_secs, tail_secs)`.
    pub fn render_time(&self) -> (f32, f32) {
        use Instrument::*;
        match self {
            Kick | Snare | Clap | Rimshot | Shaker | HiHat => (0.05, 0.95),
            OpenHat | Tom | Cowbell | Percussion => (0.15, 1.35),
            Cymbal | Impact => (0.1, 2.9),
            Riser | Downlifter | Sweep => (3.0, 1.0),
            Drone | Atmosphere | Texture | DronePad | EvolvingPad => (4.0, 2.0),
            Pluck | PluckBass | PluckLead | Kalimba | Glockenspiel | MusicBox => (0.3, 1.7),
            Bell | Chime | Vibraphone | Marimba | Steelpan => (0.5, 2.5),
            WarmPad | StringPad | ChoirPad | GlassPad | Strings | Choir => (2.5, 2.0),
            _ => (1.2, 1.3),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role {
    /// The tune.
    Melody,
    /// The answering line.
    Counter,
    /// The low end.
    Bass,
    /// The harmony.
    Chords,
    /// No pitched generator wants this — percussion, risers, textures.
    ///
    /// ⚠ **Honest rather than absent.** A randomize that quietly assigned a
    /// riser to the bass part would be worse than one that skipped it, and a
    /// browser that hid these would hide instruments a producer may want on a
    /// pad deliberately.
    None,
}

/// The four generator parts, for anything walking every role.
///
/// ⚠ Mirrors `state/partFx.ts`'s `TWEAKABLE_PARTS`, which is the same four in
/// the same order — the page and the plugin answering differently about what a
/// part is has been a bug in this codebase before (TASK-152).
impl Role {
    /// The generator name this role maps to, or `None`.
    #[must_use]
    pub fn part(self) -> Option<&'static str> {
        match self {
            Role::Melody => Some("melody"),
            Role::Counter => Some("counter"),
            Role::Bass => Some("bass"),
            Role::Chords => Some("chords"),
            Role::None => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Family {
    Bass,
    Lead,
    Pad,
    Keys,
    Plucked,
    Mallet,
    Orchestral,
    Vocal,
    Percussion,
    Rhythmic,
    Fx,
}

impl Family {
    pub const ALL: &'static [Family] = &[
        Family::Bass,
        Family::Lead,
        Family::Pad,
        Family::Keys,
        Family::Plucked,
        Family::Mallet,
        Family::Orchestral,
        Family::Vocal,
        Family::Percussion,
        Family::Rhythmic,
        Family::Fx,
    ];
    pub fn name(&self) -> &'static str {
        match self {
            Family::Bass => "Bass",
            Family::Lead => "Lead",
            Family::Pad => "Pad",
            Family::Keys => "Keys",
            Family::Plucked => "Plucked",
            Family::Mallet => "Mallet",
            Family::Orchestral => "Orchestral",
            Family::Vocal => "Vocal",
            Family::Percussion => "Percussion",
            Family::Rhythmic => "Rhythmic",
            Family::Fx => "FX",
        }
    }
}

/// Musical genre. Each maps to a [`GenreProfile`] that reshapes an instrument
/// archetype into something idiomatic for that style.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Genre {
    House,
    DeepHouse,
    TechHouse,
    ProgressiveHouse,
    FutureHouse,
    AfroHouse,
    OrganicHouse,
    BigRoom,
    Techno,
    MelodicTechno,
    MinimalTechno,
    IndustrialTechno,
    Trance,
    UpliftingTrance,
    PsyTrance,
    Hardstyle,
    Hardcore,
    Dubstep,
    Riddim,
    MelodicDubstep,
    FutureBass,
    DrumAndBass,
    Neurofunk,
    LiquidDnb,
    Jungle,
    Breakbeat,
    UkGarage,
    Grime,
    Trap,
    HipHop,
    LoFiHipHop,
    Drill,
    Phonk,
    Rnb,
    Gospel,
    Soul,
    Funk,
    Disco,
    Synthwave,
    Vaporwave,
    Chillwave,
    Ambient,
    DarkAmbient,
    Cinematic,
    Orchestral,
    Jazz,
    Blues,
    Rock,
    Metal,
    Punk,
    Shoegaze,
    Pop,
    Kpop,
    Citypop,
    Hyperpop,
    Eurodance,
    Reggaeton,
    Afrobeats,
    Amapiano,
    Dancehall,
    Reggae,
    Latin,
    Bollywood,
    Chiptune,
    Idm,
    Glitch,
    Downtempo,
    TripHop,
    Experimental,
}

impl Genre {
    pub const ALL: &'static [Genre] = &[
        Genre::House,
        Genre::DeepHouse,
        Genre::TechHouse,
        Genre::ProgressiveHouse,
        Genre::FutureHouse,
        Genre::AfroHouse,
        Genre::OrganicHouse,
        Genre::BigRoom,
        Genre::Techno,
        Genre::MelodicTechno,
        Genre::MinimalTechno,
        Genre::IndustrialTechno,
        Genre::Trance,
        Genre::UpliftingTrance,
        Genre::PsyTrance,
        Genre::Hardstyle,
        Genre::Hardcore,
        Genre::Dubstep,
        Genre::Riddim,
        Genre::MelodicDubstep,
        Genre::FutureBass,
        Genre::DrumAndBass,
        Genre::Neurofunk,
        Genre::LiquidDnb,
        Genre::Jungle,
        Genre::Breakbeat,
        Genre::UkGarage,
        Genre::Grime,
        Genre::Trap,
        Genre::HipHop,
        Genre::LoFiHipHop,
        Genre::Drill,
        Genre::Phonk,
        Genre::Rnb,
        Genre::Gospel,
        Genre::Soul,
        Genre::Funk,
        Genre::Disco,
        Genre::Synthwave,
        Genre::Vaporwave,
        Genre::Chillwave,
        Genre::Ambient,
        Genre::DarkAmbient,
        Genre::Cinematic,
        Genre::Orchestral,
        Genre::Jazz,
        Genre::Blues,
        Genre::Rock,
        Genre::Metal,
        Genre::Punk,
        Genre::Shoegaze,
        Genre::Pop,
        Genre::Kpop,
        Genre::Citypop,
        Genre::Hyperpop,
        Genre::Eurodance,
        Genre::Reggaeton,
        Genre::Afrobeats,
        Genre::Amapiano,
        Genre::Dancehall,
        Genre::Reggae,
        Genre::Latin,
        Genre::Bollywood,
        Genre::Chiptune,
        Genre::Idm,
        Genre::Glitch,
        Genre::Downtempo,
        Genre::TripHop,
        Genre::Experimental,
    ];

    pub fn name(&self) -> &'static str {
        use Genre::*;
        match self {
            House => "House",
            DeepHouse => "Deep House",
            TechHouse => "Tech House",
            ProgressiveHouse => "Progressive House",
            FutureHouse => "Future House",
            AfroHouse => "Afro House",
            OrganicHouse => "Organic House",
            BigRoom => "Big Room",
            Techno => "Techno",
            MelodicTechno => "Melodic Techno",
            MinimalTechno => "Minimal Techno",
            IndustrialTechno => "Industrial Techno",
            Trance => "Trance",
            UpliftingTrance => "Uplifting Trance",
            PsyTrance => "Psytrance",
            Hardstyle => "Hardstyle",
            Hardcore => "Hardcore",
            Dubstep => "Dubstep",
            Riddim => "Riddim",
            MelodicDubstep => "Melodic Dubstep",
            FutureBass => "Future Bass",
            DrumAndBass => "Drum & Bass",
            Neurofunk => "Neurofunk",
            LiquidDnb => "Liquid DnB",
            Jungle => "Jungle",
            Breakbeat => "Breakbeat",
            UkGarage => "UK Garage",
            Grime => "Grime",
            Trap => "Trap",
            HipHop => "Hip Hop",
            LoFiHipHop => "Lo-Fi Hip Hop",
            Drill => "Drill",
            Phonk => "Phonk",
            Rnb => "R&B",
            Gospel => "Gospel",
            Soul => "Soul",
            Funk => "Funk",
            Disco => "Disco",
            Synthwave => "Synthwave",
            Vaporwave => "Vaporwave",
            Chillwave => "Chillwave",
            Ambient => "Ambient",
            DarkAmbient => "Dark Ambient",
            Cinematic => "Cinematic",
            Orchestral => "Orchestral",
            Jazz => "Jazz",
            Blues => "Blues",
            Rock => "Rock",
            Metal => "Metal",
            Punk => "Punk",
            Shoegaze => "Shoegaze",
            Pop => "Pop",
            Kpop => "K-Pop",
            Citypop => "City Pop",
            Hyperpop => "Hyperpop",
            Eurodance => "Eurodance",
            Reggaeton => "Reggaeton",
            Afrobeats => "Afrobeats",
            Amapiano => "Amapiano",
            Dancehall => "Dancehall",
            Reggae => "Reggae",
            Latin => "Latin",
            Bollywood => "Bollywood",
            Chiptune => "Chiptune",
            Idm => "IDM",
            Glitch => "Glitch",
            Downtempo => "Downtempo",
            TripHop => "Trip Hop",
            Experimental => "Experimental",
        }
    }
}
