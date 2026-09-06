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

    // --- The Factory Expansions (2026-09-04) ---
    //
    // 1,400 pitchable instruments over four packs. Their names, families,
    // shelves and every synthesis parameter live in the rosters under
    // `super::expansion_*`, so this list is the only place they are
    // spelled twice — the enum needs the variants and the tables need to
    // name them.
    LadderMono,
    LadderFat,
    LadderRound,
    LadderBite,
    LadderWool,
    LadderSteel,
    LadderGrowl,
    LadderHollow,
    LadderThump,
    LadderSquelch,
    LadderTape,
    LadderDrive,
    LadderGlass,
    LadderVelvet,
    LadderClank,
    LadderPillow,
    LadderRasp,
    LadderSubsonic,
    LadderNeon,
    LadderChalk,
    LadderCopper,
    LadderMidnight,
    LadderBrute,
    LadderSilk,
    AnalogSnarl,
    AnalogHorn,
    AnalogWhistle,
    AnalogReed,
    AnalogSync,
    AnalogBrassy,
    AnalogThin,
    AnalogCry,
    AnalogVox,
    AnalogFifth,
    AnalogOctave,
    AnalogSpit,
    AnalogRubber,
    AnalogTin,
    AnalogGauze,
    AnalogSiren,
    AnalogBellow,
    AnalogNeedle,
    AnalogHollowLead,
    AnalogChorusLead,
    AnalogWood,
    AnalogSaltLead,
    AnalogHeat,
    AnalogGhostLead,
    SubGlass,
    SubTape,
    SubDust,
    SubIron,
    SubBloom,
    SubKnock,
    SubRubber,
    SubMolasses,
    SubTar,
    SubClean,
    SubSaturate,
    SubHollowLow,
    SubVelour,
    SubGravel,
    SubBowstring,
    SubDrift,
    SubCathedral,
    SubPunch,
    SubSilkLow,
    SubMetalLow,
    PluckDrill,
    PluckBone,
    PluckGlassy,
    PluckNylonSyn,
    PluckSteelSyn,
    PluckHarpSyn,
    PluckDroplet,
    PluckBrittle,
    PluckWaxen,
    PluckMuteSyn,
    PluckCrystalline,
    PluckThumb,
    PluckWire,
    PluckBellDrop,
    PluckShardSyn,
    PluckWoodSyn,
    PluckPorcelain,
    PluckFrost,
    PluckGut,
    PluckSitarSyn,
    PluckCoin,
    PluckAshen,
    KeysSilkTine,
    KeysGlassTine,
    KeysWoolTine,
    KeysBarkTine,
    KeysVelvetRoom,
    KeysDustyTine,
    KeysChorusTine,
    KeysBellTine,
    KeysHollowKeys,
    KeysMoltenKeys,
    KeysSugarKeys,
    KeysNightKeys,
    KeysReedKeys,
    KeysWaxKeys,
    KeysAirKeys,
    KeysTackKeys,
    KeysSyrup,
    KeysGospel,
    KeysToyKeys,
    KeysSmokeKeys,
    KeysCrystalKeys,
    KeysBruisedKeys,
    NeuroTalk,
    NeuroChew,
    NeuroGrind,
    NeuroHowl,
    NeuroSpit,
    NeuroWarp,
    NeuroMetalBass,
    NeuroThroat,
    NeuroFold,
    NeuroSquall,
    NeuroSlab,
    NeuroBark,
    NeuroDrone,
    NeuroClatter,
    NeuroWasp,
    NeuroTrench,
    NeuroSteelBass,
    NeuroWobble,
    NeuroRipsaw,
    NeuroMurk,
    NeuroFlint,
    NeuroSermon,
    NeuroCollapse,
    NeuroBrine,
    ReeseFlat,
    ReeseWide,
    ReeseNarrow,
    ReeseSour,
    ReeseDeep,
    ReeseBright,
    ReeseGrimy,
    ReeseHollowBass,
    ReeseChoral,
    ReeseIce,
    ReeseTarpit,
    ReeseNeedlepoint,
    ReeseFogbank,
    ReeseBrass,
    ReeseSlate,
    ReeseUndertow,
    PianoFelt,
    PianoTack,
    PianoBroken,
    PianoUnderwater,
    PianoDetuned,
    PianoGlassPlate,
    PianoMusicBoxSyn,
    PianoDust,
    PianoPaper,
    PianoIron,
    PianoHollowPiano,
    PianoBell,
    PianoWax,
    PianoCathedralPiano,
    PianoWireBrush,
    PianoWarped,
    PianoCoffin,
    PianoToybox,
    PianoSaltPiano,
    PianoBowedPiano,
    PianoPrepared,
    PianoRust,
    PianoMoth,
    PianoStarlight,
    PianoLeadenPiano,
    PianoChapel,
    PianoCracked,
    PianoLullaby,
    PianoAshPiano,
    PianoSpindle,
    StringsDread,
    StringsSepulchre,
    StringsHollowStrings,
    StringsRazor,
    StringsWidow,
    StringsGrave,
    StringsFrostStrings,
    StringsAshenStrings,
    StringsIronStrings,
    StringsVeil,
    StringsTremor,
    StringsPonticello,
    StringsNocturne,
    StringsSaltStrings,
    StringsCrypt,
    StringsGauzeStrings,
    StringsBrassed,
    StringsGlassBow,
    StringsMourning,
    StringsSpiderSilk,
    StringsCinder,
    StringsHalo,
    StringsUnderStrings,
    StringsShiverStrings,
    StringsPlaintive,
    StringsBrineStrings,
    StringsCanticle,
    StringsWinterStrings,
    StringsBlackWater,
    StringsFilamentStrings,
    MalletGlassBar,
    MalletIronBar,
    MalletWoodBar,
    MalletCrystalBar,
    MalletBoneBar,
    MalletChimeBar,
    MalletThumbBar,
    MalletSteelDrumSyn,
    MalletTubeBar,
    MalletFrostBar,
    MalletDustBar,
    MalletPorcelainBar,
    MalletCoffinBell,
    MalletHaloBell,
    MalletTarBar,
    MalletShardBar,
    MalletTempleBar,
    MalletSaltBar,
    MalletMoonBar,
    MalletRustBar,
    MalletHollowBar,
    MalletVelvetBar,
    MalletSpindleBar,
    MalletEmberBar,
    MalletCavernBar,
    MalletFilamentBar,
    PadCathedralAir,
    PadTapeChoir,
    PadGlacier,
    PadUndertowPad,
    PadEmberField,
    PadStarfall,
    PadIronVeil,
    PadSaltMarsh,
    PadHymnal,
    PadFrostBloom,
    PadWidowsWalk,
    PadCopperSky,
    PadDrownedBells,
    PadNightGauze,
    PadSolarWind,
    PadTarPit,
    PadPaleChoir,
    PadWireField,
    PadMothlight,
    PadDeepChapel,
    PadSilverRain,
    PadAshfall,
    PadGlassSea,
    PadOldFilm,
    PadHollowVault,
    PadAuroraPad,
    PadBruise,
    PadFeltRoom,
    PadThoriumPad,
    PadLastLight,
    GuitarNeonSyn,
    GuitarGlassSlide,
    GuitarPalmSyn,
    GuitarTwelveSyn,
    GuitarFuzzSyn,
    GuitarBellSyn,
    GuitarDustBowl,
    GuitarSteelSlide,
    GuitarNylonRoom,
    GuitarIronPick,
    GuitarHarpString,
    GuitarWaxString,
    GuitarShardString,
    GuitarCryString,
    GuitarTarString,
    GuitarFrostPick,
    GuitarCopperString,
    GuitarMothString,
    GuitarSaltPick,
    GuitarChapelString,
    GuitarRustString,
    GuitarSpindleString,
    VoxHymn,
    VoxChopSyn,
    VoxGlassVoice,
    VoxDeepThroat,
    VoxWhisperSyn,
    VoxAngel,
    VoxIronVoice,
    VoxOwl,
    VoxMonk,
    VoxShrill,
    VoxTapeVoice,
    VoxHollowVoice,
    VoxChildVoice,
    VoxSaltVoice,
    VoxCavernVoice,
    VoxWireVoice,
    VoxEmberVoice,
    VoxSirenVoice,
    BrassNeonSection,
    BrassIronSection,
    BrassGlassSection,
    BrassLowSection,
    BrassStabSection,
    BrassSwellSection,
    BrassSaltSection,
    BrassMuteSection,
    WindFluteSyn,
    WindPanSyn,
    WindReedSyn,
    WindOcarinaSyn,
    WindBreathSyn,
    WindHollowPipe,
    WindFrostPipe,
    WindDeepPipe,
    WindCryPipe,
    WindEmberPipe,
    BrassCopperSection,
    BrassShadowSection,
    BrassRazorSection,
    BrassChoralSection,
    OrganSmokeRoom,
    OrganRockDrive,
    OrganChapelStack,
    OrganBrokenStack,
    OrganFifthStack,
    OrganDeepStack,
    OrganGlassStack,
    OrganTapeStack,
    OrganReedStack,
    OrganMemphis,
    OrganIronStack,
    OrganHollowStack,
    OrganVelvetStack,
    OrganFrostStack,
    OrganSaltStack,
    OrganCavernStack,
    OrganCarnival,
    OrganChoralStack,
    OrganEmberStack,
    OrganLastRites,
    FmTineBass,
    FmBellBass,
    FmClangBass,
    FmGlassBass,
    FmWireBass,
    FmSteelBass,
    FmChromeBass,
    FmSlateBass,
    FmIvoryBass,
    FmEmberBass,
    FmFrostBass,
    FmCopperBass,
    FmOnyxBass,
    FmQuartzBass,
    FmCobaltBass,
    FmPewterBass,
    FmBronzeBass,
    FmFlintBass,
    FmZincBass,
    FmCinderBass,
    FmFacetBass,
    FmLacquerBass,
    FmObsidianBass,
    FmNickelBass,
    FmBasaltBass,
    FmGraphiteBass,
    FmTineBark,
    FmTineGlass,
    FmTineWool,
    FmTineBloom,
    FmTineChime,
    FmTineFrost,
    FmTineAmber,
    FmTineVelvet,
    FmTineBite,
    FmTineHalo,
    FmTineSmoke,
    FmTineIvory,
    FmTineCopper,
    FmTineWax,
    FmTineRain,
    FmTineSpark,
    FmTineDusk,
    FmTineSilk,
    FmTineHammer,
    FmTineLantern,
    FmTinePearl,
    FmTineCocoa,
    FmTineChoir,
    FmTineIron,
    FmTineSugar,
    FmTineTremor,
    FmTineOpal,
    FmTineNectar,
    FmGlassBell,
    FmIronBell,
    FmTempleBell,
    FmIceBell,
    FmBronzeBell,
    FmVaporBell,
    FmCloudBell,
    FmStarBell,
    FmCinderBell,
    FmTinBell,
    FmMercuryBell,
    FmQuartzBell,
    FmSilverBell,
    FmRustBell,
    FmChapelBell,
    FmTundraBell,
    FmNickelBell,
    FmPagodaBell,
    FmMossBell,
    FmDawnBell,
    FmCometBell,
    FmLotusBell,
    FmOnyxBell,
    FmSableBell,
    FmBeaconBell,
    FmCobaltBell,
    FmThistleBell,
    FmAshBell,
    FmCrystalRain,
    FmCrystalColumn,
    FmCrystalShelf,
    FmCrystalDust,
    FmCrystalVein,
    FmCrystalFrost,
    FmCrystalSpire,
    FmCrystalLace,
    FmCrystalBloom,
    FmCrystalShard,
    FmCrystalWing,
    FmCrystalPool,
    FmCrystalMist,
    FmCrystalThread,
    FmCrystalGrain,
    FmCrystalFern,
    FmCrystalComb,
    FmCrystalFiligree,
    FmCrystalNova,
    FmCrystalDrift,
    FmCrystalSheen,
    FmCrystalHalo,
    FmCrystalSalt,
    FmCrystalEmber,
    FmStackHorn,
    FmGlassHorn,
    FmBronzeHorn,
    FmSolarHorn,
    FmRidgeHorn,
    FmFoilHorn,
    FmSteelHorn,
    FmEmberHorn,
    FmVaporHorn,
    FmLanternHorn,
    FmChromeHorn,
    FmSlateHorn,
    FmDawnHorn,
    FmIronHorn,
    FmQuartzHorn,
    FmPillarHorn,
    FmChoirHorn,
    FmFrostHorn,
    FmCopperHorn,
    FmDuskHorn,
    FmTowerHorn,
    FmBeamHorn,
    FmGlassMarimba,
    FmWoodMarimba,
    FmBoneMarimba,
    FmRubberMarimba,
    FmSteelMarimba,
    FmAmberMarimba,
    FmCoralMarimba,
    FmInkMarimba,
    FmBambooMarimba,
    FmFrostMarimba,
    FmPebbleMarimba,
    FmClayMarimba,
    FmAshMarimba,
    FmReedMarimba,
    FmTinMarimba,
    FmHuskMarimba,
    FmSandMarimba,
    FmSlateMarimba,
    FmCopperMarimba,
    FmIvoryMarimba,
    FmMintMarimba,
    FmCedarMarimba,
    FmOnyxMarimba,
    FmNickelMarimba,
    FmJadeMarimba,
    FmCocoaMarimba,
    FmSyncLead,
    FmRazorLead,
    FmNeonLead,
    FmGlassLead,
    FmBladeLead,
    FmChromeLead,
    FmCometLead,
    FmSignalLead,
    FmBeaconLead,
    FmSparkLead,
    FmFilamentLead,
    FmArcLead,
    FmFlareLead,
    FmQuicksilverLead,
    FmNeedleLead,
    FmTungstenLead,
    FmHalogenLead,
    FmCopperLead,
    FmPylonLead,
    FmKiteLead,
    FmTorchLead,
    FmSirenLead,
    FmCyanLead,
    FmPhotonLead,
    FmSableLead,
    FmVertexLead,
    FmGlassChoir,
    FmVaporChoir,
    FmFormantChoir,
    FmBellChoir,
    FmFrostChoir,
    FmEmberChoir,
    FmSilverChoir,
    FmLanternChoir,
    FmHollowChoir,
    FmAmberChoir,
    FmCloudChoir,
    FmIronChoir,
    FmAlabasterChoir,
    FmChapelChoir,
    FmTundraChoir,
    FmDawnChoir,
    FmNectarChoir,
    FmOnyxChoir,
    FmSolarChoir,
    FmMarbleChoir,
    FmWillowChoir,
    FmCinderChoir,
    FmIronGong,
    FmBronzeGong,
    FmSheetGong,
    FmAnvilGong,
    FmTempleGong,
    FmRustGong,
    FmStormGong,
    FmVoidGong,
    FmSlateGong,
    FmKilnGong,
    FmCauldronGong,
    FmMeteorGong,
    FmRidgeGong,
    FmAshGong,
    FmCobaltGong,
    FmBasaltGong,
    FmThunderGong,
    FmHarborGong,
    FmFoundryGong,
    FmChasmGong,
    FmLatticeGong,
    FmEmberGong,
    FmGlassAura,
    FmSolarAura,
    FmFrostAura,
    FmNeonAura,
    FmIvoryAura,
    FmCirrusAura,
    FmVaporAura,
    FmSilverAura,
    FmLanternAura,
    FmChapelAura,
    FmOpalAura,
    FmAmberAura,
    FmCobaltAura,
    FmZephyrAura,
    FmTundraAura,
    FmMeadowAura,
    FmEmberAura,
    FmCathedralAura,
    FmLatticeAura,
    FmHaloAura,
    FmDawnAura,
    FmPollenAura,
    FmMarbleAura,
    FmZenithAura,
    FmCinderAura,
    FmWillowAura,
    FmWireQuill,
    FmGlassQuill,
    FmBrassQuill,
    FmInkQuill,
    FmCourtQuill,
    FmSteelQuill,
    FmLacquerQuill,
    FmBoneQuill,
    FmReedQuill,
    FmChromeQuill,
    FmAshQuill,
    FmWaxQuill,
    FmAmberQuill,
    FmOnyxQuill,
    FmFeatherQuill,
    FmSlateQuill,
    FmClayQuill,
    FmIronQuill,
    FmPearlQuill,
    FmRosinQuill,
    FmCedarQuill,
    FmTinQuill,
    FmGlassWhistle,
    FmTinWhistle,
    FmVaporWhistle,
    FmReedWhistle,
    FmFrostWhistle,
    FmEmberWhistle,
    FmSilverWhistle,
    FmIvoryWhistle,
    FmKettleWhistle,
    FmWillowWhistle,
    FmCobaltWhistle,
    FmLarkWhistle,
    FmOpalWhistle,
    FmDawnWhistle,
    FmBoneWhistle,
    FmCedarWhistle,
    FmAmberWhistle,
    FmSteamWhistle,
    FmQuartzWhistle,
    FmFernWhistle,
    FmClapperChime,
    FmRivetChime,
    FmFoilChime,
    FmNailChime,
    FmCoinChime,
    FmPipeChime,
    FmSpringChime,
    FmCogChime,
    FmLadleChime,
    FmBracketChime,
    FmGirderChime,
    FmShackleChime,
    FmBoltChime,
    FmPanChime,
    FmTongChime,
    FmHingeChime,
    FmChiselChime,
    FmPulleyChime,
    FmGrateChime,
    FmRailChime,
    FmGlassPixel,
    FmChromePixel,
    FmAmberPixel,
    FmCyanPixel,
    FmRasterPixel,
    FmLatticePixel,
    FmGridPixel,
    FmRipplePixel,
    FmMarblePixel,
    FmEmberPixel,
    FmOnyxPixel,
    FmNeonPixel,
    FmSlatePixel,
    FmFrostPixel,
    FmCopperPixel,
    FmVioletPixel,
    FmScanlinePixel,
    FmQuartzPixel,
    FmTundraPixel,
    FmDuskPixel,
    FmIronFathom,
    FmGlassFathom,
    FmBellFathom,
    FmTineFathom,
    FmChromeFathom,
    FmSlateFathom,
    FmEmberFathom,
    FmFrostFathom,
    FmQuartzFathom,
    FmOnyxFathom,
    FmCopperFathom,
    FmVaporFathom,
    FmCobaltFathom,
    FmBasaltFathom,
    FmLanternFathom,
    FmPearlFathom,
    FmCinderFathom,
    FmNickelFathom,
    TxTapeBloom,
    TxWowAndFlutter,
    TxSpooledTine,
    TxReelKeys,
    TxOxideKeys,
    TxWarpedTine,
    TxHissKeys,
    TxCreasedKeys,
    TxSlowTine,
    TxBleachedKeys,
    TxMuffledTine,
    TxFadedKeys,
    TxScorchedTine,
    TxDampKeys,
    TxSmearedTine,
    TxLoungeTine,
    TxDrenchedKeys,
    TxCharredTine,
    TxSepiaKeys,
    TxWornTine,
    TxSaltedKeys,
    TxLoFiTine,
    TxDriftedKeys,
    TxAshenTine,
    TxVinylUpright,
    TxDustedGrand,
    TxAtticPiano,
    TxSootPiano,
    TxCrackleUpright,
    TxCellarPiano,
    TxLintPiano,
    TxPollenPiano,
    TxChalkUpright,
    TxGritGrand,
    TxSepiaGrand,
    TxPowderPiano,
    TxMothballUpright,
    TxSandPiano,
    TxCobwebGrand,
    TxAshUpright,
    TxDampGrand,
    TxFadedUpright,
    TxStaticPiano,
    TxHollowGrand,
    TxRainPiano,
    TxGrainPiano,
    TxMutedGrand,
    TxWaxCylinder,
    TxRubblePiano,
    TxSmokeGrand,
    TxBrokenZither,
    TxSnappedWire,
    TxCrackedBell,
    TxSplitReed,
    TxWarpedHarp,
    TxLooseString,
    TxFracturedLute,
    TxBentKalimba,
    TxTornBanjo,
    TxDentedCimbalom,
    TxFrayedSitar,
    TxChippedDulcimer,
    TxBuckledAutoharp,
    TxRuinedMandolin,
    TxFailingHarpsichord,
    TxRattledKoto,
    TxCollapsedGuitar,
    TxSplinteredOud,
    TxUnstrungLyre,
    TxSourPsaltery,
    TxAilingBalalaika,
    TxWreckedUkulele,
    TxWitheredHarp,
    TxFatiguedClavichord,
    TxHeldDrone,
    TxTectonicBass,
    TxDeepHum,
    TxFurnaceBass,
    TxCavernDrone,
    TxMineshaftBass,
    TxHullDrone,
    TxBitumenBass,
    TxFogDrone,
    TxIronDrone,
    TxStoneBass,
    TxEmberDrone,
    TxTidalBass,
    TxSlateDrone,
    TxAshDrone,
    TxPeatBass,
    TxBasaltDrone,
    TxSmoulderBass,
    TxLoamBass,
    TxTunnelDrone,
    TxCinderBass,
    TxTrenchHum,
    TxBoilerBass,
    TxMossDrone,
    TxDreadPulse,
    TxHeartbeatBass,
    TxSiegePulse,
    TxSlowAlarm,
    TxDistantEngine,
    TxBunkerPulse,
    TxWarningBass,
    TxPendulumBass,
    TxShudderPulse,
    TxTremorBass,
    TxOmenPulse,
    TxBreathBass,
    TxPressurePulse,
    TxUndertowPulse,
    TxDescentBass,
    TxVaultPulse,
    TxSignalBass,
    TxApproachPulse,
    TxGravePulse,
    TxPistonBass,
    TxNightfallBass,
    TxHollowPulse,
    TxSwellEnsemble,
    TxRisingViolas,
    TxBreathingCellos,
    TxSlowBows,
    TxTapeEnsemble,
    TxGreyViolins,
    TxSighingSection,
    TxDustEnsemble,
    TxBowedFog,
    TxLowSwell,
    TxAtticViolins,
    TxFrayedSection,
    TxWinterBows,
    TxGhostViolas,
    TxVaultEnsemble,
    TxSiltStrings,
    TxColdBows,
    TxWeatheredSection,
    TxTrembleEnsemble,
    TxMutedCellos,
    TxEmberViolins,
    TxFadingSection,
    TxHymnEnsemble,
    TxSmokeViolas,
    TxDrownedBows,
    TxElegyStrings,
    TxBreathChoir,
    TxDistantChapel,
    TxSighingChoir,
    TxDustyChorus,
    TxAirlessChoir,
    TxHollowChorus,
    TxWaxChoir,
    TxStoneChorus,
    TxFrostChoir,
    TxVowelCloud,
    TxMuffledChoir,
    TxAshenChorus,
    TxGrainChoir,
    TxCloisterVoices,
    TxFadingChorus,
    TxReverentHum,
    TxSiltChoir,
    TxWindChorus,
    TxLowCantor,
    TxBruisedChoir,
    TxTapeChorus,
    TxEmberChoir,
    TxDrownedChorus,
    TxVellumVoices,
    TxShimmerBed,
    TxGrainCloud,
    TxDustShimmer,
    TxFrozenCloud,
    TxParticlePad,
    TxSnowfieldPad,
    TxHaloCloud,
    TxPollenCloud,
    TxGlassMist,
    TxSilverDust,
    TxSiftedPad,
    TxStutterCloud,
    TxAshCloud,
    TxSpunGlass,
    TxVapourPad,
    TxCinderCloud,
    TxMicaPad,
    TxFilamentCloud,
    TxChalkMist,
    TxStaticBloom,
    TxFrayedHalo,
    TxSleetPad,
    TxEmberMist,
    TxQuartzCloud,
    TxDriftBloom,
    TxSaltShimmer,
    TxSunkenPad,
    TxDeepWater,
    TxFloodedRoom,
    TxHullSong,
    TxDrownedBell,
    TxKelpPad,
    TxUndertowChord,
    TxSiltPad,
    TxLagoonPad,
    TxTidePool,
    TxBrinePad,
    TxSonarTone,
    TxDivingBell,
    TxReefPad,
    TxTrenchPad,
    TxWetGlass,
    TxCurrentPad,
    TxBathysphere,
    TxMuddyWater,
    TxSinkingChoir,
    TxEstuaryPad,
    TxFathomTone,
    TxAirColumn,
    TxReedWhisper,
    TxBellowsPipe,
    TxBambooBreath,
    TxBoneFlute,
    TxCrackedWhistle,
    TxWindOrgan,
    TxStoneFlute,
    TxDraughtPipe,
    TxClayOcarina,
    TxChapelPipe,
    TxDustFlute,
    TxReedBank,
    TxBreathOrgan,
    TxHollowWhistle,
    TxColdPipe,
    TxMarshFlute,
    TxPaperPipe,
    TxAshFlute,
    TxLongBellows,
    TxWheezePipe,
    TxSeaWhistle,
    TxBowedPlate,
    TxSingingRail,
    TxBowedSaw,
    TxSteelBow,
    TxBowedGirder,
    TxWhiningWire,
    TxBowedBell,
    TxIronBow,
    TxBowedSpring,
    TxSheetMetal,
    TxBowedAnvil,
    TxZincBow,
    TxBowedPipe,
    TxCopperBow,
    TxBowedChain,
    TxGlassHarmonica,
    TxBowedBeam,
    TxTinBow,
    TxBowedCoil,
    TxBrassBow,
    TxBowedShard,
    TxLeadBow,
    TxWoundMusicBox,
    TxBrokenCarousel,
    TxToyGlockenspiel,
    TxSlippingCylinder,
    TxRustyChime,
    TxNurseryBell,
    TxClockworkBells,
    TxTinCeleste,
    TxDroppedXylophone,
    TxWonkyToyPiano,
    TxDollHouseBells,
    TxBentGlockenspiel,
    TxFairgroundChime,
    TxStickyMusicBox,
    TxWindUpToy,
    TxChippedCeleste,
    TxCrackedToybox,
    TxFadedCarousel,
    TxTiredChime,
    TxLullabyBox,
    TxLooseCogBells,
    TxAtticMusicBox,
    TxFarBells,
    TxNextRoom,
    TxDistantHarp,
    TxDownTheHall,
    TxAcrossWater,
    TxMuffledGuitar,
    TxBehindGlass,
    TxFarawayMarimba,
    TxBuriedLute,
    TxThroughWalls,
    TxValleyHorn,
    TxRemoteKalimba,
    TxUnderSnow,
    TxFogHarp,
    TxNeighbourPiano,
    TxCurtainStrings,
    TxVillageBells,
    TxAtticMandolin,
    TxBeyondTrees,
    TxBasementZither,
    TxDistantDulcimer,
    TxFaintHarpsichord,
    TxRustLead,
    TxCorrodedHorn,
    TxOxideLead,
    TxFlakingBrass,
    TxVerdigrisLead,
    TxScrapHorn,
    TxTarnishedReed,
    TxPittedMetal,
    TxSaltRot,
    TxIronBloom,
    TxWeatheredLead,
    TxAcidReed,
    TxFurnaceLead,
    TxGrindingHorn,
    TxCrumblingLead,
    TxSourMetal,
    TxBlisteredReed,
    TxScaleLead,
    TxRotWhistle,
    TxFerricLead,
    TxDampIron,
    TxDecayHorn,
    TxSlowBloom,
    TxDriftBed,
    TxLongWave,
    TxTideBed,
    TxBreathingBed,
    TxHarmonicFog,
    TxCreepingChord,
    TxGlacialBed,
    TxTurningBed,
    TxPatientChord,
    TxSlowCathedral,
    TxEveningBed,
    TxRollingBed,
    TxWideningChord,
    TxDuskBed,
    TxSedimentBed,
    TxUnfoldingChord,
    TxAshBed,
    TxDeepBed,
    TxHollowBed,
    TxEmberBed,
    TxLastWarmth,
    WvHummingVoice,
    WvBassVoice,
    WvBaritoneVoice,
    WvChestVoice,
    WvOpenThroat,
    WvTenorVoice,
    WvAltoVoice,
    WvCrooner,
    WvMezzoVoice,
    WvLamentVoice,
    WvNasalVoice,
    WvCantorVoice,
    WvBeltedVoice,
    WvCountertenor,
    WvReedyVoice,
    WvVelvetVoice,
    WvSmokedVoice,
    WvRoundedVoice,
    WvBrightVoice,
    WvCrackedVoice,
    WvSopranoVoice,
    WvClearVoice,
    WvHeadVoice,
    WvBoyTreble,
    WvFalsetto,
    WvThinVoice,
    WvDroneChoir,
    WvMonkChoir,
    WvDarkChoir,
    WvMensChoir,
    WvChantEnsemble,
    WvHymnChoir,
    WvMixedChoir,
    WvWarmChorus,
    WvChamberChoir,
    WvCloseChorus,
    WvWomensChoir,
    WvFolkChorus,
    WvGospelChoir,
    WvVeiledChoir,
    WvOpenChorus,
    WvRoomChoir,
    WvSoftChoir,
    WvWideChoir,
    WvBoyChoir,
    WvNarrowChoir,
    WvAiryChoir,
    WvBrightChorus,
    WvAncientChoir,
    WvGlassChoir,
    WvMurmurVoice,
    WvThroatWhisper,
    WvHushVoice,
    WvLowMurmur,
    WvSighVoice,
    WvHollowWhisper,
    WvCloseWhisper,
    WvBreathyAlto,
    WvSpokenTone,
    WvSpokenLow,
    WvBreathTone,
    WvAiryConsonant,
    WvSecretVoice,
    WvSoftAspiration,
    WvAspirateVoice,
    WvBreathyTreble,
    WvExhaleVoice,
    WvWindWhisper,
    WvGhostWhisper,
    WvPaperWhisper,
    WvVowelOo,
    WvLowVowel,
    WvVowelOh,
    WvVowelAh,
    WvReedVowel,
    WvVowelUh,
    WvDoubledVowel,
    WvFormantPad,
    WvFifthVowel,
    WvClosedFormant,
    WvTalkTone,
    WvNasalFormant,
    WvFourthVowel,
    WvVowelEh,
    WvOpenFormant,
    WvOctaveVowel,
    WvBandedVoice,
    WvFormantLead,
    WvTwinFormant,
    WvWoodVowel,
    WvSmokeVowel,
    WvVowelEe,
    WvHighVowel,
    WvGlassVowel,
    WvDroneLute,
    WvBassLute,
    WvGourdLute,
    WvGutLute,
    WvSkinLute,
    WvNylonLute,
    WvDampedLute,
    WvBowlLute,
    WvFretlessLute,
    WvLongNeckLute,
    WvDoubledLute,
    WvFrettedLute,
    WvRingingLute,
    WvShortNeckLute,
    WvSympatheticLute,
    WvBentLute,
    WvBoxLute,
    WvBrightLute,
    WvBuzzLute,
    WvSteelLute,
    WvSlideLute,
    WvTrebleLute,
    WvHarpLute,
    WvWireLute,
    WvThumbLute,
    WvNightLute,
    WvBassZither,
    WvDampedZither,
    WvFeltHammer,
    WvWoodHammer,
    WvBoardZither,
    WvStruckLongString,
    WvTrapezoidStrings,
    WvPlectrumZither,
    WvHammerZither,
    WvSoftHammer,
    WvCourseStrings,
    WvHarpZither,
    WvStruckZither,
    WvIronHammer,
    WvRingZither,
    WvChorusZither,
    WvBrassHammer,
    WvDeepHammer,
    WvSteelHammer,
    WvBrightZither,
    WvTrebleZither,
    WvTackHammer,
    WvGlassHammer,
    WvAncientZither,
    WvDroneFiddle,
    WvBassFiddle,
    WvVeiledFiddle,
    WvGourdFiddle,
    WvSlowBow,
    WvTwoStringBow,
    WvSoftBow,
    WvSpikeFiddle,
    WvKeyedFiddle,
    WvBoxFiddle,
    WvSingingBow,
    WvFolkFiddle,
    WvRosinBow,
    WvKneeFiddle,
    WvNasalFiddle,
    WvHardBow,
    WvChorusFiddle,
    WvHairBow,
    WvSoloFiddle,
    WvBrightFiddle,
    WvWailFiddle,
    WvTrebleFiddle,
    WvReedFiddle,
    WvGlassFiddle,
    WvClayFlute,
    WvBassFlute,
    WvCaneFlute,
    WvWoodFlute,
    WvRimBlownFlute,
    WvAltoFlute,
    WvNotchedFlute,
    WvVesselFlute,
    WvEndBlownFlute,
    WvDoubleFlute,
    WvBambooFlute,
    WvOctaveFlute,
    WvSideBlownFlute,
    WvOverblownFlute,
    WvBoneFlute,
    WvSlowAirFlute,
    WvBreathFlute,
    WvTremblingFlute,
    WvMetalFlute,
    WvPanPipes,
    WvWhistleFlute,
    WvHollowFlute,
    WvPiccoloFlute,
    WvGlassFlute,
    WvSoftFlute,
    WvReedlessFlute,
    WvDroneReed,
    WvBassReed,
    WvVeiledReed,
    WvSlowReed,
    WvBagDrone,
    WvHollowReed,
    WvCylindricalReed,
    WvSoftReed,
    WvReedPipe,
    WvWoodReed,
    WvDoubleReedPipe,
    WvSingingReed,
    WvBuzzReed,
    WvFifthReed,
    WvConicalReed,
    WvOctaveReed,
    WvNasalReed,
    WvSpitReed,
    WvHardReed,
    WvTrembleReed,
    WvTrebleReed,
    WvPipeChanter,
    WvBrightReed,
    WvGlassReed,
    WvDroneBellows,
    WvRoomBellows,
    WvBassBellows,
    WvVeiledBellows,
    WvWheezeReed,
    WvSingingBellows,
    WvButtonBellows,
    WvSoftBellows,
    WvBellowsReed,
    WvNasalBellows,
    WvHandBellows,
    WvFifthBellows,
    WvMouthReed,
    WvOctaveBellows,
    WvMusetteBellows,
    WvSlowBellows,
    WvTrebleBellows,
    WvHardBellows,
    WvBrightBellows,
    WvGlassBellows,
    WvDeepBowl,
    WvIronBody,
    WvSingingBowl,
    WvBrassBody,
    WvBowedBowl,
    WvCopperBody,
    WvBowedBronze,
    WvSilverBody,
    WvMetalBowl,
    WvBowedPlate,
    WvStruckBronze,
    WvMetalHarp,
    WvMetalTongue,
    WvStruckTube,
    WvSteelPlate,
    WvBowedTube,
    WvBellMetal,
    WvGlassMetal,
    WvTunedBronze,
    WvTempleBowl,
    WvHandBell,
    WvThinPlate,
    WvSmallBell,
    WvBrightBell,
    WvBassThumb,
    WvWoodTine,
    WvGourdThumbHarp,
    WvSoftTine,
    WvBoxThumbHarp,
    WvBuzzThumb,
    WvThumbHarp,
    WvDampedTine,
    WvBoardThumb,
    WvDoubledTine,
    WvTineHarp,
    WvFifthTine,
    WvRingTine,
    WvOctaveTine,
    WvTrebleThumb,
    WvDeepTine,
    WvSteelTine,
    WvBrightTine,
    WvGlassThumb,
    WvRoomThumb,
    WvBedrockTone,
    WvEarthDrone,
    WvMantleVoice,
    WvContraVoice,
    WvUnderChoir,
    WvContraBow,
    WvContraReed,
    WvFathomReed,
    WvCavernTube,
    WvContraFlute,
    WvTrenchBowl,
    WvGreatBellows,
    WvContraLute,
    WvDeepThumb,
    WvGroundZither,
    WvLowFiddle,
    WvStoneFlute,
    WvIronDepth,
    WvVelvetDepth,
    WvHollowDepth,
    WvSungDepth,
    WvBellDepth,
    WvReedDepth,
    WvPickedDepth,
    WvTopVoice,
    WvHighReed,
    WvTinyChoir,
    WvHighWhistle,
    WvDollVoice,
    WvIceFlute,
    WvCrystalVoice,
    WvPinFlute,
    WvSilverFlute,
    WvHighLute,
    WvGlassBird,
    WvHighBowl,
    WvTinyBell,
    WvMoonFlute,
    WvStarTine,
    WvHighZither,
    WvSpunGlass,
    WvNeedleFlute,
    WvFrostTine,
    WvGlassHarp,
    WvSparkTine,
    WvAirBell,
    WvThinTreble,
    WvKiteFlute,
    WvLowVoiceBow,
    WvChoirLute,
    WvWhisperLute,
    WvVoiceBow,
    WvSungLute,
    WvVoiceFlute,
    WvVowelLute,
    WvVoiceLute,
    WvSungFlute,
    WvVoiceReed,
    WvSungReed,
    WvVoiceZither,
    WvChoirReed,
    WvChoirBow,
    WvVoiceBell,
    WvSungBell,
    WvVoiceBellows,
    WvVoiceBowl,
    WvWhisperFlute,
    WvHighVoiceBell,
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
        // --- The Factory Expansions ---
        Instrument::LadderMono,
        Instrument::LadderFat,
        Instrument::LadderRound,
        Instrument::LadderBite,
        Instrument::LadderWool,
        Instrument::LadderSteel,
        Instrument::LadderGrowl,
        Instrument::LadderHollow,
        Instrument::LadderThump,
        Instrument::LadderSquelch,
        Instrument::LadderTape,
        Instrument::LadderDrive,
        Instrument::LadderGlass,
        Instrument::LadderVelvet,
        Instrument::LadderClank,
        Instrument::LadderPillow,
        Instrument::LadderRasp,
        Instrument::LadderSubsonic,
        Instrument::LadderNeon,
        Instrument::LadderChalk,
        Instrument::LadderCopper,
        Instrument::LadderMidnight,
        Instrument::LadderBrute,
        Instrument::LadderSilk,
        Instrument::AnalogSnarl,
        Instrument::AnalogHorn,
        Instrument::AnalogWhistle,
        Instrument::AnalogReed,
        Instrument::AnalogSync,
        Instrument::AnalogBrassy,
        Instrument::AnalogThin,
        Instrument::AnalogCry,
        Instrument::AnalogVox,
        Instrument::AnalogFifth,
        Instrument::AnalogOctave,
        Instrument::AnalogSpit,
        Instrument::AnalogRubber,
        Instrument::AnalogTin,
        Instrument::AnalogGauze,
        Instrument::AnalogSiren,
        Instrument::AnalogBellow,
        Instrument::AnalogNeedle,
        Instrument::AnalogHollowLead,
        Instrument::AnalogChorusLead,
        Instrument::AnalogWood,
        Instrument::AnalogSaltLead,
        Instrument::AnalogHeat,
        Instrument::AnalogGhostLead,
        Instrument::SubGlass,
        Instrument::SubTape,
        Instrument::SubDust,
        Instrument::SubIron,
        Instrument::SubBloom,
        Instrument::SubKnock,
        Instrument::SubRubber,
        Instrument::SubMolasses,
        Instrument::SubTar,
        Instrument::SubClean,
        Instrument::SubSaturate,
        Instrument::SubHollowLow,
        Instrument::SubVelour,
        Instrument::SubGravel,
        Instrument::SubBowstring,
        Instrument::SubDrift,
        Instrument::SubCathedral,
        Instrument::SubPunch,
        Instrument::SubSilkLow,
        Instrument::SubMetalLow,
        Instrument::PluckDrill,
        Instrument::PluckBone,
        Instrument::PluckGlassy,
        Instrument::PluckNylonSyn,
        Instrument::PluckSteelSyn,
        Instrument::PluckHarpSyn,
        Instrument::PluckDroplet,
        Instrument::PluckBrittle,
        Instrument::PluckWaxen,
        Instrument::PluckMuteSyn,
        Instrument::PluckCrystalline,
        Instrument::PluckThumb,
        Instrument::PluckWire,
        Instrument::PluckBellDrop,
        Instrument::PluckShardSyn,
        Instrument::PluckWoodSyn,
        Instrument::PluckPorcelain,
        Instrument::PluckFrost,
        Instrument::PluckGut,
        Instrument::PluckSitarSyn,
        Instrument::PluckCoin,
        Instrument::PluckAshen,
        Instrument::KeysSilkTine,
        Instrument::KeysGlassTine,
        Instrument::KeysWoolTine,
        Instrument::KeysBarkTine,
        Instrument::KeysVelvetRoom,
        Instrument::KeysDustyTine,
        Instrument::KeysChorusTine,
        Instrument::KeysBellTine,
        Instrument::KeysHollowKeys,
        Instrument::KeysMoltenKeys,
        Instrument::KeysSugarKeys,
        Instrument::KeysNightKeys,
        Instrument::KeysReedKeys,
        Instrument::KeysWaxKeys,
        Instrument::KeysAirKeys,
        Instrument::KeysTackKeys,
        Instrument::KeysSyrup,
        Instrument::KeysGospel,
        Instrument::KeysToyKeys,
        Instrument::KeysSmokeKeys,
        Instrument::KeysCrystalKeys,
        Instrument::KeysBruisedKeys,
        Instrument::NeuroTalk,
        Instrument::NeuroChew,
        Instrument::NeuroGrind,
        Instrument::NeuroHowl,
        Instrument::NeuroSpit,
        Instrument::NeuroWarp,
        Instrument::NeuroMetalBass,
        Instrument::NeuroThroat,
        Instrument::NeuroFold,
        Instrument::NeuroSquall,
        Instrument::NeuroSlab,
        Instrument::NeuroBark,
        Instrument::NeuroDrone,
        Instrument::NeuroClatter,
        Instrument::NeuroWasp,
        Instrument::NeuroTrench,
        Instrument::NeuroSteelBass,
        Instrument::NeuroWobble,
        Instrument::NeuroRipsaw,
        Instrument::NeuroMurk,
        Instrument::NeuroFlint,
        Instrument::NeuroSermon,
        Instrument::NeuroCollapse,
        Instrument::NeuroBrine,
        Instrument::ReeseFlat,
        Instrument::ReeseWide,
        Instrument::ReeseNarrow,
        Instrument::ReeseSour,
        Instrument::ReeseDeep,
        Instrument::ReeseBright,
        Instrument::ReeseGrimy,
        Instrument::ReeseHollowBass,
        Instrument::ReeseChoral,
        Instrument::ReeseIce,
        Instrument::ReeseTarpit,
        Instrument::ReeseNeedlepoint,
        Instrument::ReeseFogbank,
        Instrument::ReeseBrass,
        Instrument::ReeseSlate,
        Instrument::ReeseUndertow,
        Instrument::PianoFelt,
        Instrument::PianoTack,
        Instrument::PianoBroken,
        Instrument::PianoUnderwater,
        Instrument::PianoDetuned,
        Instrument::PianoGlassPlate,
        Instrument::PianoMusicBoxSyn,
        Instrument::PianoDust,
        Instrument::PianoPaper,
        Instrument::PianoIron,
        Instrument::PianoHollowPiano,
        Instrument::PianoBell,
        Instrument::PianoWax,
        Instrument::PianoCathedralPiano,
        Instrument::PianoWireBrush,
        Instrument::PianoWarped,
        Instrument::PianoCoffin,
        Instrument::PianoToybox,
        Instrument::PianoSaltPiano,
        Instrument::PianoBowedPiano,
        Instrument::PianoPrepared,
        Instrument::PianoRust,
        Instrument::PianoMoth,
        Instrument::PianoStarlight,
        Instrument::PianoLeadenPiano,
        Instrument::PianoChapel,
        Instrument::PianoCracked,
        Instrument::PianoLullaby,
        Instrument::PianoAshPiano,
        Instrument::PianoSpindle,
        Instrument::StringsDread,
        Instrument::StringsSepulchre,
        Instrument::StringsHollowStrings,
        Instrument::StringsRazor,
        Instrument::StringsWidow,
        Instrument::StringsGrave,
        Instrument::StringsFrostStrings,
        Instrument::StringsAshenStrings,
        Instrument::StringsIronStrings,
        Instrument::StringsVeil,
        Instrument::StringsTremor,
        Instrument::StringsPonticello,
        Instrument::StringsNocturne,
        Instrument::StringsSaltStrings,
        Instrument::StringsCrypt,
        Instrument::StringsGauzeStrings,
        Instrument::StringsBrassed,
        Instrument::StringsGlassBow,
        Instrument::StringsMourning,
        Instrument::StringsSpiderSilk,
        Instrument::StringsCinder,
        Instrument::StringsHalo,
        Instrument::StringsUnderStrings,
        Instrument::StringsShiverStrings,
        Instrument::StringsPlaintive,
        Instrument::StringsBrineStrings,
        Instrument::StringsCanticle,
        Instrument::StringsWinterStrings,
        Instrument::StringsBlackWater,
        Instrument::StringsFilamentStrings,
        Instrument::MalletGlassBar,
        Instrument::MalletIronBar,
        Instrument::MalletWoodBar,
        Instrument::MalletCrystalBar,
        Instrument::MalletBoneBar,
        Instrument::MalletChimeBar,
        Instrument::MalletThumbBar,
        Instrument::MalletSteelDrumSyn,
        Instrument::MalletTubeBar,
        Instrument::MalletFrostBar,
        Instrument::MalletDustBar,
        Instrument::MalletPorcelainBar,
        Instrument::MalletCoffinBell,
        Instrument::MalletHaloBell,
        Instrument::MalletTarBar,
        Instrument::MalletShardBar,
        Instrument::MalletTempleBar,
        Instrument::MalletSaltBar,
        Instrument::MalletMoonBar,
        Instrument::MalletRustBar,
        Instrument::MalletHollowBar,
        Instrument::MalletVelvetBar,
        Instrument::MalletSpindleBar,
        Instrument::MalletEmberBar,
        Instrument::MalletCavernBar,
        Instrument::MalletFilamentBar,
        Instrument::PadCathedralAir,
        Instrument::PadTapeChoir,
        Instrument::PadGlacier,
        Instrument::PadUndertowPad,
        Instrument::PadEmberField,
        Instrument::PadStarfall,
        Instrument::PadIronVeil,
        Instrument::PadSaltMarsh,
        Instrument::PadHymnal,
        Instrument::PadFrostBloom,
        Instrument::PadWidowsWalk,
        Instrument::PadCopperSky,
        Instrument::PadDrownedBells,
        Instrument::PadNightGauze,
        Instrument::PadSolarWind,
        Instrument::PadTarPit,
        Instrument::PadPaleChoir,
        Instrument::PadWireField,
        Instrument::PadMothlight,
        Instrument::PadDeepChapel,
        Instrument::PadSilverRain,
        Instrument::PadAshfall,
        Instrument::PadGlassSea,
        Instrument::PadOldFilm,
        Instrument::PadHollowVault,
        Instrument::PadAuroraPad,
        Instrument::PadBruise,
        Instrument::PadFeltRoom,
        Instrument::PadThoriumPad,
        Instrument::PadLastLight,
        Instrument::GuitarNeonSyn,
        Instrument::GuitarGlassSlide,
        Instrument::GuitarPalmSyn,
        Instrument::GuitarTwelveSyn,
        Instrument::GuitarFuzzSyn,
        Instrument::GuitarBellSyn,
        Instrument::GuitarDustBowl,
        Instrument::GuitarSteelSlide,
        Instrument::GuitarNylonRoom,
        Instrument::GuitarIronPick,
        Instrument::GuitarHarpString,
        Instrument::GuitarWaxString,
        Instrument::GuitarShardString,
        Instrument::GuitarCryString,
        Instrument::GuitarTarString,
        Instrument::GuitarFrostPick,
        Instrument::GuitarCopperString,
        Instrument::GuitarMothString,
        Instrument::GuitarSaltPick,
        Instrument::GuitarChapelString,
        Instrument::GuitarRustString,
        Instrument::GuitarSpindleString,
        Instrument::VoxHymn,
        Instrument::VoxChopSyn,
        Instrument::VoxGlassVoice,
        Instrument::VoxDeepThroat,
        Instrument::VoxWhisperSyn,
        Instrument::VoxAngel,
        Instrument::VoxIronVoice,
        Instrument::VoxOwl,
        Instrument::VoxMonk,
        Instrument::VoxShrill,
        Instrument::VoxTapeVoice,
        Instrument::VoxHollowVoice,
        Instrument::VoxChildVoice,
        Instrument::VoxSaltVoice,
        Instrument::VoxCavernVoice,
        Instrument::VoxWireVoice,
        Instrument::VoxEmberVoice,
        Instrument::VoxSirenVoice,
        Instrument::BrassNeonSection,
        Instrument::BrassIronSection,
        Instrument::BrassGlassSection,
        Instrument::BrassLowSection,
        Instrument::BrassStabSection,
        Instrument::BrassSwellSection,
        Instrument::BrassSaltSection,
        Instrument::BrassMuteSection,
        Instrument::WindFluteSyn,
        Instrument::WindPanSyn,
        Instrument::WindReedSyn,
        Instrument::WindOcarinaSyn,
        Instrument::WindBreathSyn,
        Instrument::WindHollowPipe,
        Instrument::WindFrostPipe,
        Instrument::WindDeepPipe,
        Instrument::WindCryPipe,
        Instrument::WindEmberPipe,
        Instrument::BrassCopperSection,
        Instrument::BrassShadowSection,
        Instrument::BrassRazorSection,
        Instrument::BrassChoralSection,
        Instrument::OrganSmokeRoom,
        Instrument::OrganRockDrive,
        Instrument::OrganChapelStack,
        Instrument::OrganBrokenStack,
        Instrument::OrganFifthStack,
        Instrument::OrganDeepStack,
        Instrument::OrganGlassStack,
        Instrument::OrganTapeStack,
        Instrument::OrganReedStack,
        Instrument::OrganMemphis,
        Instrument::OrganIronStack,
        Instrument::OrganHollowStack,
        Instrument::OrganVelvetStack,
        Instrument::OrganFrostStack,
        Instrument::OrganSaltStack,
        Instrument::OrganCavernStack,
        Instrument::OrganCarnival,
        Instrument::OrganChoralStack,
        Instrument::OrganEmberStack,
        Instrument::OrganLastRites,
        Instrument::FmTineBass,
        Instrument::FmBellBass,
        Instrument::FmClangBass,
        Instrument::FmGlassBass,
        Instrument::FmWireBass,
        Instrument::FmSteelBass,
        Instrument::FmChromeBass,
        Instrument::FmSlateBass,
        Instrument::FmIvoryBass,
        Instrument::FmEmberBass,
        Instrument::FmFrostBass,
        Instrument::FmCopperBass,
        Instrument::FmOnyxBass,
        Instrument::FmQuartzBass,
        Instrument::FmCobaltBass,
        Instrument::FmPewterBass,
        Instrument::FmBronzeBass,
        Instrument::FmFlintBass,
        Instrument::FmZincBass,
        Instrument::FmCinderBass,
        Instrument::FmFacetBass,
        Instrument::FmLacquerBass,
        Instrument::FmObsidianBass,
        Instrument::FmNickelBass,
        Instrument::FmBasaltBass,
        Instrument::FmGraphiteBass,
        Instrument::FmTineBark,
        Instrument::FmTineGlass,
        Instrument::FmTineWool,
        Instrument::FmTineBloom,
        Instrument::FmTineChime,
        Instrument::FmTineFrost,
        Instrument::FmTineAmber,
        Instrument::FmTineVelvet,
        Instrument::FmTineBite,
        Instrument::FmTineHalo,
        Instrument::FmTineSmoke,
        Instrument::FmTineIvory,
        Instrument::FmTineCopper,
        Instrument::FmTineWax,
        Instrument::FmTineRain,
        Instrument::FmTineSpark,
        Instrument::FmTineDusk,
        Instrument::FmTineSilk,
        Instrument::FmTineHammer,
        Instrument::FmTineLantern,
        Instrument::FmTinePearl,
        Instrument::FmTineCocoa,
        Instrument::FmTineChoir,
        Instrument::FmTineIron,
        Instrument::FmTineSugar,
        Instrument::FmTineTremor,
        Instrument::FmTineOpal,
        Instrument::FmTineNectar,
        Instrument::FmGlassBell,
        Instrument::FmIronBell,
        Instrument::FmTempleBell,
        Instrument::FmIceBell,
        Instrument::FmBronzeBell,
        Instrument::FmVaporBell,
        Instrument::FmCloudBell,
        Instrument::FmStarBell,
        Instrument::FmCinderBell,
        Instrument::FmTinBell,
        Instrument::FmMercuryBell,
        Instrument::FmQuartzBell,
        Instrument::FmSilverBell,
        Instrument::FmRustBell,
        Instrument::FmChapelBell,
        Instrument::FmTundraBell,
        Instrument::FmNickelBell,
        Instrument::FmPagodaBell,
        Instrument::FmMossBell,
        Instrument::FmDawnBell,
        Instrument::FmCometBell,
        Instrument::FmLotusBell,
        Instrument::FmOnyxBell,
        Instrument::FmSableBell,
        Instrument::FmBeaconBell,
        Instrument::FmCobaltBell,
        Instrument::FmThistleBell,
        Instrument::FmAshBell,
        Instrument::FmCrystalRain,
        Instrument::FmCrystalColumn,
        Instrument::FmCrystalShelf,
        Instrument::FmCrystalDust,
        Instrument::FmCrystalVein,
        Instrument::FmCrystalFrost,
        Instrument::FmCrystalSpire,
        Instrument::FmCrystalLace,
        Instrument::FmCrystalBloom,
        Instrument::FmCrystalShard,
        Instrument::FmCrystalWing,
        Instrument::FmCrystalPool,
        Instrument::FmCrystalMist,
        Instrument::FmCrystalThread,
        Instrument::FmCrystalGrain,
        Instrument::FmCrystalFern,
        Instrument::FmCrystalComb,
        Instrument::FmCrystalFiligree,
        Instrument::FmCrystalNova,
        Instrument::FmCrystalDrift,
        Instrument::FmCrystalSheen,
        Instrument::FmCrystalHalo,
        Instrument::FmCrystalSalt,
        Instrument::FmCrystalEmber,
        Instrument::FmStackHorn,
        Instrument::FmGlassHorn,
        Instrument::FmBronzeHorn,
        Instrument::FmSolarHorn,
        Instrument::FmRidgeHorn,
        Instrument::FmFoilHorn,
        Instrument::FmSteelHorn,
        Instrument::FmEmberHorn,
        Instrument::FmVaporHorn,
        Instrument::FmLanternHorn,
        Instrument::FmChromeHorn,
        Instrument::FmSlateHorn,
        Instrument::FmDawnHorn,
        Instrument::FmIronHorn,
        Instrument::FmQuartzHorn,
        Instrument::FmPillarHorn,
        Instrument::FmChoirHorn,
        Instrument::FmFrostHorn,
        Instrument::FmCopperHorn,
        Instrument::FmDuskHorn,
        Instrument::FmTowerHorn,
        Instrument::FmBeamHorn,
        Instrument::FmGlassMarimba,
        Instrument::FmWoodMarimba,
        Instrument::FmBoneMarimba,
        Instrument::FmRubberMarimba,
        Instrument::FmSteelMarimba,
        Instrument::FmAmberMarimba,
        Instrument::FmCoralMarimba,
        Instrument::FmInkMarimba,
        Instrument::FmBambooMarimba,
        Instrument::FmFrostMarimba,
        Instrument::FmPebbleMarimba,
        Instrument::FmClayMarimba,
        Instrument::FmAshMarimba,
        Instrument::FmReedMarimba,
        Instrument::FmTinMarimba,
        Instrument::FmHuskMarimba,
        Instrument::FmSandMarimba,
        Instrument::FmSlateMarimba,
        Instrument::FmCopperMarimba,
        Instrument::FmIvoryMarimba,
        Instrument::FmMintMarimba,
        Instrument::FmCedarMarimba,
        Instrument::FmOnyxMarimba,
        Instrument::FmNickelMarimba,
        Instrument::FmJadeMarimba,
        Instrument::FmCocoaMarimba,
        Instrument::FmSyncLead,
        Instrument::FmRazorLead,
        Instrument::FmNeonLead,
        Instrument::FmGlassLead,
        Instrument::FmBladeLead,
        Instrument::FmChromeLead,
        Instrument::FmCometLead,
        Instrument::FmSignalLead,
        Instrument::FmBeaconLead,
        Instrument::FmSparkLead,
        Instrument::FmFilamentLead,
        Instrument::FmArcLead,
        Instrument::FmFlareLead,
        Instrument::FmQuicksilverLead,
        Instrument::FmNeedleLead,
        Instrument::FmTungstenLead,
        Instrument::FmHalogenLead,
        Instrument::FmCopperLead,
        Instrument::FmPylonLead,
        Instrument::FmKiteLead,
        Instrument::FmTorchLead,
        Instrument::FmSirenLead,
        Instrument::FmCyanLead,
        Instrument::FmPhotonLead,
        Instrument::FmSableLead,
        Instrument::FmVertexLead,
        Instrument::FmGlassChoir,
        Instrument::FmVaporChoir,
        Instrument::FmFormantChoir,
        Instrument::FmBellChoir,
        Instrument::FmFrostChoir,
        Instrument::FmEmberChoir,
        Instrument::FmSilverChoir,
        Instrument::FmLanternChoir,
        Instrument::FmHollowChoir,
        Instrument::FmAmberChoir,
        Instrument::FmCloudChoir,
        Instrument::FmIronChoir,
        Instrument::FmAlabasterChoir,
        Instrument::FmChapelChoir,
        Instrument::FmTundraChoir,
        Instrument::FmDawnChoir,
        Instrument::FmNectarChoir,
        Instrument::FmOnyxChoir,
        Instrument::FmSolarChoir,
        Instrument::FmMarbleChoir,
        Instrument::FmWillowChoir,
        Instrument::FmCinderChoir,
        Instrument::FmIronGong,
        Instrument::FmBronzeGong,
        Instrument::FmSheetGong,
        Instrument::FmAnvilGong,
        Instrument::FmTempleGong,
        Instrument::FmRustGong,
        Instrument::FmStormGong,
        Instrument::FmVoidGong,
        Instrument::FmSlateGong,
        Instrument::FmKilnGong,
        Instrument::FmCauldronGong,
        Instrument::FmMeteorGong,
        Instrument::FmRidgeGong,
        Instrument::FmAshGong,
        Instrument::FmCobaltGong,
        Instrument::FmBasaltGong,
        Instrument::FmThunderGong,
        Instrument::FmHarborGong,
        Instrument::FmFoundryGong,
        Instrument::FmChasmGong,
        Instrument::FmLatticeGong,
        Instrument::FmEmberGong,
        Instrument::FmGlassAura,
        Instrument::FmSolarAura,
        Instrument::FmFrostAura,
        Instrument::FmNeonAura,
        Instrument::FmIvoryAura,
        Instrument::FmCirrusAura,
        Instrument::FmVaporAura,
        Instrument::FmSilverAura,
        Instrument::FmLanternAura,
        Instrument::FmChapelAura,
        Instrument::FmOpalAura,
        Instrument::FmAmberAura,
        Instrument::FmCobaltAura,
        Instrument::FmZephyrAura,
        Instrument::FmTundraAura,
        Instrument::FmMeadowAura,
        Instrument::FmEmberAura,
        Instrument::FmCathedralAura,
        Instrument::FmLatticeAura,
        Instrument::FmHaloAura,
        Instrument::FmDawnAura,
        Instrument::FmPollenAura,
        Instrument::FmMarbleAura,
        Instrument::FmZenithAura,
        Instrument::FmCinderAura,
        Instrument::FmWillowAura,
        Instrument::FmWireQuill,
        Instrument::FmGlassQuill,
        Instrument::FmBrassQuill,
        Instrument::FmInkQuill,
        Instrument::FmCourtQuill,
        Instrument::FmSteelQuill,
        Instrument::FmLacquerQuill,
        Instrument::FmBoneQuill,
        Instrument::FmReedQuill,
        Instrument::FmChromeQuill,
        Instrument::FmAshQuill,
        Instrument::FmWaxQuill,
        Instrument::FmAmberQuill,
        Instrument::FmOnyxQuill,
        Instrument::FmFeatherQuill,
        Instrument::FmSlateQuill,
        Instrument::FmClayQuill,
        Instrument::FmIronQuill,
        Instrument::FmPearlQuill,
        Instrument::FmRosinQuill,
        Instrument::FmCedarQuill,
        Instrument::FmTinQuill,
        Instrument::FmGlassWhistle,
        Instrument::FmTinWhistle,
        Instrument::FmVaporWhistle,
        Instrument::FmReedWhistle,
        Instrument::FmFrostWhistle,
        Instrument::FmEmberWhistle,
        Instrument::FmSilverWhistle,
        Instrument::FmIvoryWhistle,
        Instrument::FmKettleWhistle,
        Instrument::FmWillowWhistle,
        Instrument::FmCobaltWhistle,
        Instrument::FmLarkWhistle,
        Instrument::FmOpalWhistle,
        Instrument::FmDawnWhistle,
        Instrument::FmBoneWhistle,
        Instrument::FmCedarWhistle,
        Instrument::FmAmberWhistle,
        Instrument::FmSteamWhistle,
        Instrument::FmQuartzWhistle,
        Instrument::FmFernWhistle,
        Instrument::FmClapperChime,
        Instrument::FmRivetChime,
        Instrument::FmFoilChime,
        Instrument::FmNailChime,
        Instrument::FmCoinChime,
        Instrument::FmPipeChime,
        Instrument::FmSpringChime,
        Instrument::FmCogChime,
        Instrument::FmLadleChime,
        Instrument::FmBracketChime,
        Instrument::FmGirderChime,
        Instrument::FmShackleChime,
        Instrument::FmBoltChime,
        Instrument::FmPanChime,
        Instrument::FmTongChime,
        Instrument::FmHingeChime,
        Instrument::FmChiselChime,
        Instrument::FmPulleyChime,
        Instrument::FmGrateChime,
        Instrument::FmRailChime,
        Instrument::FmGlassPixel,
        Instrument::FmChromePixel,
        Instrument::FmAmberPixel,
        Instrument::FmCyanPixel,
        Instrument::FmRasterPixel,
        Instrument::FmLatticePixel,
        Instrument::FmGridPixel,
        Instrument::FmRipplePixel,
        Instrument::FmMarblePixel,
        Instrument::FmEmberPixel,
        Instrument::FmOnyxPixel,
        Instrument::FmNeonPixel,
        Instrument::FmSlatePixel,
        Instrument::FmFrostPixel,
        Instrument::FmCopperPixel,
        Instrument::FmVioletPixel,
        Instrument::FmScanlinePixel,
        Instrument::FmQuartzPixel,
        Instrument::FmTundraPixel,
        Instrument::FmDuskPixel,
        Instrument::FmIronFathom,
        Instrument::FmGlassFathom,
        Instrument::FmBellFathom,
        Instrument::FmTineFathom,
        Instrument::FmChromeFathom,
        Instrument::FmSlateFathom,
        Instrument::FmEmberFathom,
        Instrument::FmFrostFathom,
        Instrument::FmQuartzFathom,
        Instrument::FmOnyxFathom,
        Instrument::FmCopperFathom,
        Instrument::FmVaporFathom,
        Instrument::FmCobaltFathom,
        Instrument::FmBasaltFathom,
        Instrument::FmLanternFathom,
        Instrument::FmPearlFathom,
        Instrument::FmCinderFathom,
        Instrument::FmNickelFathom,
        Instrument::TxTapeBloom,
        Instrument::TxWowAndFlutter,
        Instrument::TxSpooledTine,
        Instrument::TxReelKeys,
        Instrument::TxOxideKeys,
        Instrument::TxWarpedTine,
        Instrument::TxHissKeys,
        Instrument::TxCreasedKeys,
        Instrument::TxSlowTine,
        Instrument::TxBleachedKeys,
        Instrument::TxMuffledTine,
        Instrument::TxFadedKeys,
        Instrument::TxScorchedTine,
        Instrument::TxDampKeys,
        Instrument::TxSmearedTine,
        Instrument::TxLoungeTine,
        Instrument::TxDrenchedKeys,
        Instrument::TxCharredTine,
        Instrument::TxSepiaKeys,
        Instrument::TxWornTine,
        Instrument::TxSaltedKeys,
        Instrument::TxLoFiTine,
        Instrument::TxDriftedKeys,
        Instrument::TxAshenTine,
        Instrument::TxVinylUpright,
        Instrument::TxDustedGrand,
        Instrument::TxAtticPiano,
        Instrument::TxSootPiano,
        Instrument::TxCrackleUpright,
        Instrument::TxCellarPiano,
        Instrument::TxLintPiano,
        Instrument::TxPollenPiano,
        Instrument::TxChalkUpright,
        Instrument::TxGritGrand,
        Instrument::TxSepiaGrand,
        Instrument::TxPowderPiano,
        Instrument::TxMothballUpright,
        Instrument::TxSandPiano,
        Instrument::TxCobwebGrand,
        Instrument::TxAshUpright,
        Instrument::TxDampGrand,
        Instrument::TxFadedUpright,
        Instrument::TxStaticPiano,
        Instrument::TxHollowGrand,
        Instrument::TxRainPiano,
        Instrument::TxGrainPiano,
        Instrument::TxMutedGrand,
        Instrument::TxWaxCylinder,
        Instrument::TxRubblePiano,
        Instrument::TxSmokeGrand,
        Instrument::TxBrokenZither,
        Instrument::TxSnappedWire,
        Instrument::TxCrackedBell,
        Instrument::TxSplitReed,
        Instrument::TxWarpedHarp,
        Instrument::TxLooseString,
        Instrument::TxFracturedLute,
        Instrument::TxBentKalimba,
        Instrument::TxTornBanjo,
        Instrument::TxDentedCimbalom,
        Instrument::TxFrayedSitar,
        Instrument::TxChippedDulcimer,
        Instrument::TxBuckledAutoharp,
        Instrument::TxRuinedMandolin,
        Instrument::TxFailingHarpsichord,
        Instrument::TxRattledKoto,
        Instrument::TxCollapsedGuitar,
        Instrument::TxSplinteredOud,
        Instrument::TxUnstrungLyre,
        Instrument::TxSourPsaltery,
        Instrument::TxAilingBalalaika,
        Instrument::TxWreckedUkulele,
        Instrument::TxWitheredHarp,
        Instrument::TxFatiguedClavichord,
        Instrument::TxHeldDrone,
        Instrument::TxTectonicBass,
        Instrument::TxDeepHum,
        Instrument::TxFurnaceBass,
        Instrument::TxCavernDrone,
        Instrument::TxMineshaftBass,
        Instrument::TxHullDrone,
        Instrument::TxBitumenBass,
        Instrument::TxFogDrone,
        Instrument::TxIronDrone,
        Instrument::TxStoneBass,
        Instrument::TxEmberDrone,
        Instrument::TxTidalBass,
        Instrument::TxSlateDrone,
        Instrument::TxAshDrone,
        Instrument::TxPeatBass,
        Instrument::TxBasaltDrone,
        Instrument::TxSmoulderBass,
        Instrument::TxLoamBass,
        Instrument::TxTunnelDrone,
        Instrument::TxCinderBass,
        Instrument::TxTrenchHum,
        Instrument::TxBoilerBass,
        Instrument::TxMossDrone,
        Instrument::TxDreadPulse,
        Instrument::TxHeartbeatBass,
        Instrument::TxSiegePulse,
        Instrument::TxSlowAlarm,
        Instrument::TxDistantEngine,
        Instrument::TxBunkerPulse,
        Instrument::TxWarningBass,
        Instrument::TxPendulumBass,
        Instrument::TxShudderPulse,
        Instrument::TxTremorBass,
        Instrument::TxOmenPulse,
        Instrument::TxBreathBass,
        Instrument::TxPressurePulse,
        Instrument::TxUndertowPulse,
        Instrument::TxDescentBass,
        Instrument::TxVaultPulse,
        Instrument::TxSignalBass,
        Instrument::TxApproachPulse,
        Instrument::TxGravePulse,
        Instrument::TxPistonBass,
        Instrument::TxNightfallBass,
        Instrument::TxHollowPulse,
        Instrument::TxSwellEnsemble,
        Instrument::TxRisingViolas,
        Instrument::TxBreathingCellos,
        Instrument::TxSlowBows,
        Instrument::TxTapeEnsemble,
        Instrument::TxGreyViolins,
        Instrument::TxSighingSection,
        Instrument::TxDustEnsemble,
        Instrument::TxBowedFog,
        Instrument::TxLowSwell,
        Instrument::TxAtticViolins,
        Instrument::TxFrayedSection,
        Instrument::TxWinterBows,
        Instrument::TxGhostViolas,
        Instrument::TxVaultEnsemble,
        Instrument::TxSiltStrings,
        Instrument::TxColdBows,
        Instrument::TxWeatheredSection,
        Instrument::TxTrembleEnsemble,
        Instrument::TxMutedCellos,
        Instrument::TxEmberViolins,
        Instrument::TxFadingSection,
        Instrument::TxHymnEnsemble,
        Instrument::TxSmokeViolas,
        Instrument::TxDrownedBows,
        Instrument::TxElegyStrings,
        Instrument::TxBreathChoir,
        Instrument::TxDistantChapel,
        Instrument::TxSighingChoir,
        Instrument::TxDustyChorus,
        Instrument::TxAirlessChoir,
        Instrument::TxHollowChorus,
        Instrument::TxWaxChoir,
        Instrument::TxStoneChorus,
        Instrument::TxFrostChoir,
        Instrument::TxVowelCloud,
        Instrument::TxMuffledChoir,
        Instrument::TxAshenChorus,
        Instrument::TxGrainChoir,
        Instrument::TxCloisterVoices,
        Instrument::TxFadingChorus,
        Instrument::TxReverentHum,
        Instrument::TxSiltChoir,
        Instrument::TxWindChorus,
        Instrument::TxLowCantor,
        Instrument::TxBruisedChoir,
        Instrument::TxTapeChorus,
        Instrument::TxEmberChoir,
        Instrument::TxDrownedChorus,
        Instrument::TxVellumVoices,
        Instrument::TxShimmerBed,
        Instrument::TxGrainCloud,
        Instrument::TxDustShimmer,
        Instrument::TxFrozenCloud,
        Instrument::TxParticlePad,
        Instrument::TxSnowfieldPad,
        Instrument::TxHaloCloud,
        Instrument::TxPollenCloud,
        Instrument::TxGlassMist,
        Instrument::TxSilverDust,
        Instrument::TxSiftedPad,
        Instrument::TxStutterCloud,
        Instrument::TxAshCloud,
        Instrument::TxSpunGlass,
        Instrument::TxVapourPad,
        Instrument::TxCinderCloud,
        Instrument::TxMicaPad,
        Instrument::TxFilamentCloud,
        Instrument::TxChalkMist,
        Instrument::TxStaticBloom,
        Instrument::TxFrayedHalo,
        Instrument::TxSleetPad,
        Instrument::TxEmberMist,
        Instrument::TxQuartzCloud,
        Instrument::TxDriftBloom,
        Instrument::TxSaltShimmer,
        Instrument::TxSunkenPad,
        Instrument::TxDeepWater,
        Instrument::TxFloodedRoom,
        Instrument::TxHullSong,
        Instrument::TxDrownedBell,
        Instrument::TxKelpPad,
        Instrument::TxUndertowChord,
        Instrument::TxSiltPad,
        Instrument::TxLagoonPad,
        Instrument::TxTidePool,
        Instrument::TxBrinePad,
        Instrument::TxSonarTone,
        Instrument::TxDivingBell,
        Instrument::TxReefPad,
        Instrument::TxTrenchPad,
        Instrument::TxWetGlass,
        Instrument::TxCurrentPad,
        Instrument::TxBathysphere,
        Instrument::TxMuddyWater,
        Instrument::TxSinkingChoir,
        Instrument::TxEstuaryPad,
        Instrument::TxFathomTone,
        Instrument::TxAirColumn,
        Instrument::TxReedWhisper,
        Instrument::TxBellowsPipe,
        Instrument::TxBambooBreath,
        Instrument::TxBoneFlute,
        Instrument::TxCrackedWhistle,
        Instrument::TxWindOrgan,
        Instrument::TxStoneFlute,
        Instrument::TxDraughtPipe,
        Instrument::TxClayOcarina,
        Instrument::TxChapelPipe,
        Instrument::TxDustFlute,
        Instrument::TxReedBank,
        Instrument::TxBreathOrgan,
        Instrument::TxHollowWhistle,
        Instrument::TxColdPipe,
        Instrument::TxMarshFlute,
        Instrument::TxPaperPipe,
        Instrument::TxAshFlute,
        Instrument::TxLongBellows,
        Instrument::TxWheezePipe,
        Instrument::TxSeaWhistle,
        Instrument::TxBowedPlate,
        Instrument::TxSingingRail,
        Instrument::TxBowedSaw,
        Instrument::TxSteelBow,
        Instrument::TxBowedGirder,
        Instrument::TxWhiningWire,
        Instrument::TxBowedBell,
        Instrument::TxIronBow,
        Instrument::TxBowedSpring,
        Instrument::TxSheetMetal,
        Instrument::TxBowedAnvil,
        Instrument::TxZincBow,
        Instrument::TxBowedPipe,
        Instrument::TxCopperBow,
        Instrument::TxBowedChain,
        Instrument::TxGlassHarmonica,
        Instrument::TxBowedBeam,
        Instrument::TxTinBow,
        Instrument::TxBowedCoil,
        Instrument::TxBrassBow,
        Instrument::TxBowedShard,
        Instrument::TxLeadBow,
        Instrument::TxWoundMusicBox,
        Instrument::TxBrokenCarousel,
        Instrument::TxToyGlockenspiel,
        Instrument::TxSlippingCylinder,
        Instrument::TxRustyChime,
        Instrument::TxNurseryBell,
        Instrument::TxClockworkBells,
        Instrument::TxTinCeleste,
        Instrument::TxDroppedXylophone,
        Instrument::TxWonkyToyPiano,
        Instrument::TxDollHouseBells,
        Instrument::TxBentGlockenspiel,
        Instrument::TxFairgroundChime,
        Instrument::TxStickyMusicBox,
        Instrument::TxWindUpToy,
        Instrument::TxChippedCeleste,
        Instrument::TxCrackedToybox,
        Instrument::TxFadedCarousel,
        Instrument::TxTiredChime,
        Instrument::TxLullabyBox,
        Instrument::TxLooseCogBells,
        Instrument::TxAtticMusicBox,
        Instrument::TxFarBells,
        Instrument::TxNextRoom,
        Instrument::TxDistantHarp,
        Instrument::TxDownTheHall,
        Instrument::TxAcrossWater,
        Instrument::TxMuffledGuitar,
        Instrument::TxBehindGlass,
        Instrument::TxFarawayMarimba,
        Instrument::TxBuriedLute,
        Instrument::TxThroughWalls,
        Instrument::TxValleyHorn,
        Instrument::TxRemoteKalimba,
        Instrument::TxUnderSnow,
        Instrument::TxFogHarp,
        Instrument::TxNeighbourPiano,
        Instrument::TxCurtainStrings,
        Instrument::TxVillageBells,
        Instrument::TxAtticMandolin,
        Instrument::TxBeyondTrees,
        Instrument::TxBasementZither,
        Instrument::TxDistantDulcimer,
        Instrument::TxFaintHarpsichord,
        Instrument::TxRustLead,
        Instrument::TxCorrodedHorn,
        Instrument::TxOxideLead,
        Instrument::TxFlakingBrass,
        Instrument::TxVerdigrisLead,
        Instrument::TxScrapHorn,
        Instrument::TxTarnishedReed,
        Instrument::TxPittedMetal,
        Instrument::TxSaltRot,
        Instrument::TxIronBloom,
        Instrument::TxWeatheredLead,
        Instrument::TxAcidReed,
        Instrument::TxFurnaceLead,
        Instrument::TxGrindingHorn,
        Instrument::TxCrumblingLead,
        Instrument::TxSourMetal,
        Instrument::TxBlisteredReed,
        Instrument::TxScaleLead,
        Instrument::TxRotWhistle,
        Instrument::TxFerricLead,
        Instrument::TxDampIron,
        Instrument::TxDecayHorn,
        Instrument::TxSlowBloom,
        Instrument::TxDriftBed,
        Instrument::TxLongWave,
        Instrument::TxTideBed,
        Instrument::TxBreathingBed,
        Instrument::TxHarmonicFog,
        Instrument::TxCreepingChord,
        Instrument::TxGlacialBed,
        Instrument::TxTurningBed,
        Instrument::TxPatientChord,
        Instrument::TxSlowCathedral,
        Instrument::TxEveningBed,
        Instrument::TxRollingBed,
        Instrument::TxWideningChord,
        Instrument::TxDuskBed,
        Instrument::TxSedimentBed,
        Instrument::TxUnfoldingChord,
        Instrument::TxAshBed,
        Instrument::TxDeepBed,
        Instrument::TxHollowBed,
        Instrument::TxEmberBed,
        Instrument::TxLastWarmth,
        Instrument::WvHummingVoice,
        Instrument::WvBassVoice,
        Instrument::WvBaritoneVoice,
        Instrument::WvChestVoice,
        Instrument::WvOpenThroat,
        Instrument::WvTenorVoice,
        Instrument::WvAltoVoice,
        Instrument::WvCrooner,
        Instrument::WvMezzoVoice,
        Instrument::WvLamentVoice,
        Instrument::WvNasalVoice,
        Instrument::WvCantorVoice,
        Instrument::WvBeltedVoice,
        Instrument::WvCountertenor,
        Instrument::WvReedyVoice,
        Instrument::WvVelvetVoice,
        Instrument::WvSmokedVoice,
        Instrument::WvRoundedVoice,
        Instrument::WvBrightVoice,
        Instrument::WvCrackedVoice,
        Instrument::WvSopranoVoice,
        Instrument::WvClearVoice,
        Instrument::WvHeadVoice,
        Instrument::WvBoyTreble,
        Instrument::WvFalsetto,
        Instrument::WvThinVoice,
        Instrument::WvDroneChoir,
        Instrument::WvMonkChoir,
        Instrument::WvDarkChoir,
        Instrument::WvMensChoir,
        Instrument::WvChantEnsemble,
        Instrument::WvHymnChoir,
        Instrument::WvMixedChoir,
        Instrument::WvWarmChorus,
        Instrument::WvChamberChoir,
        Instrument::WvCloseChorus,
        Instrument::WvWomensChoir,
        Instrument::WvFolkChorus,
        Instrument::WvGospelChoir,
        Instrument::WvVeiledChoir,
        Instrument::WvOpenChorus,
        Instrument::WvRoomChoir,
        Instrument::WvSoftChoir,
        Instrument::WvWideChoir,
        Instrument::WvBoyChoir,
        Instrument::WvNarrowChoir,
        Instrument::WvAiryChoir,
        Instrument::WvBrightChorus,
        Instrument::WvAncientChoir,
        Instrument::WvGlassChoir,
        Instrument::WvMurmurVoice,
        Instrument::WvThroatWhisper,
        Instrument::WvHushVoice,
        Instrument::WvLowMurmur,
        Instrument::WvSighVoice,
        Instrument::WvHollowWhisper,
        Instrument::WvCloseWhisper,
        Instrument::WvBreathyAlto,
        Instrument::WvSpokenTone,
        Instrument::WvSpokenLow,
        Instrument::WvBreathTone,
        Instrument::WvAiryConsonant,
        Instrument::WvSecretVoice,
        Instrument::WvSoftAspiration,
        Instrument::WvAspirateVoice,
        Instrument::WvBreathyTreble,
        Instrument::WvExhaleVoice,
        Instrument::WvWindWhisper,
        Instrument::WvGhostWhisper,
        Instrument::WvPaperWhisper,
        Instrument::WvVowelOo,
        Instrument::WvLowVowel,
        Instrument::WvVowelOh,
        Instrument::WvVowelAh,
        Instrument::WvReedVowel,
        Instrument::WvVowelUh,
        Instrument::WvDoubledVowel,
        Instrument::WvFormantPad,
        Instrument::WvFifthVowel,
        Instrument::WvClosedFormant,
        Instrument::WvTalkTone,
        Instrument::WvNasalFormant,
        Instrument::WvFourthVowel,
        Instrument::WvVowelEh,
        Instrument::WvOpenFormant,
        Instrument::WvOctaveVowel,
        Instrument::WvBandedVoice,
        Instrument::WvFormantLead,
        Instrument::WvTwinFormant,
        Instrument::WvWoodVowel,
        Instrument::WvSmokeVowel,
        Instrument::WvVowelEe,
        Instrument::WvHighVowel,
        Instrument::WvGlassVowel,
        Instrument::WvDroneLute,
        Instrument::WvBassLute,
        Instrument::WvGourdLute,
        Instrument::WvGutLute,
        Instrument::WvSkinLute,
        Instrument::WvNylonLute,
        Instrument::WvDampedLute,
        Instrument::WvBowlLute,
        Instrument::WvFretlessLute,
        Instrument::WvLongNeckLute,
        Instrument::WvDoubledLute,
        Instrument::WvFrettedLute,
        Instrument::WvRingingLute,
        Instrument::WvShortNeckLute,
        Instrument::WvSympatheticLute,
        Instrument::WvBentLute,
        Instrument::WvBoxLute,
        Instrument::WvBrightLute,
        Instrument::WvBuzzLute,
        Instrument::WvSteelLute,
        Instrument::WvSlideLute,
        Instrument::WvTrebleLute,
        Instrument::WvHarpLute,
        Instrument::WvWireLute,
        Instrument::WvThumbLute,
        Instrument::WvNightLute,
        Instrument::WvBassZither,
        Instrument::WvDampedZither,
        Instrument::WvFeltHammer,
        Instrument::WvWoodHammer,
        Instrument::WvBoardZither,
        Instrument::WvStruckLongString,
        Instrument::WvTrapezoidStrings,
        Instrument::WvPlectrumZither,
        Instrument::WvHammerZither,
        Instrument::WvSoftHammer,
        Instrument::WvCourseStrings,
        Instrument::WvHarpZither,
        Instrument::WvStruckZither,
        Instrument::WvIronHammer,
        Instrument::WvRingZither,
        Instrument::WvChorusZither,
        Instrument::WvBrassHammer,
        Instrument::WvDeepHammer,
        Instrument::WvSteelHammer,
        Instrument::WvBrightZither,
        Instrument::WvTrebleZither,
        Instrument::WvTackHammer,
        Instrument::WvGlassHammer,
        Instrument::WvAncientZither,
        Instrument::WvDroneFiddle,
        Instrument::WvBassFiddle,
        Instrument::WvVeiledFiddle,
        Instrument::WvGourdFiddle,
        Instrument::WvSlowBow,
        Instrument::WvTwoStringBow,
        Instrument::WvSoftBow,
        Instrument::WvSpikeFiddle,
        Instrument::WvKeyedFiddle,
        Instrument::WvBoxFiddle,
        Instrument::WvSingingBow,
        Instrument::WvFolkFiddle,
        Instrument::WvRosinBow,
        Instrument::WvKneeFiddle,
        Instrument::WvNasalFiddle,
        Instrument::WvHardBow,
        Instrument::WvChorusFiddle,
        Instrument::WvHairBow,
        Instrument::WvSoloFiddle,
        Instrument::WvBrightFiddle,
        Instrument::WvWailFiddle,
        Instrument::WvTrebleFiddle,
        Instrument::WvReedFiddle,
        Instrument::WvGlassFiddle,
        Instrument::WvClayFlute,
        Instrument::WvBassFlute,
        Instrument::WvCaneFlute,
        Instrument::WvWoodFlute,
        Instrument::WvRimBlownFlute,
        Instrument::WvAltoFlute,
        Instrument::WvNotchedFlute,
        Instrument::WvVesselFlute,
        Instrument::WvEndBlownFlute,
        Instrument::WvDoubleFlute,
        Instrument::WvBambooFlute,
        Instrument::WvOctaveFlute,
        Instrument::WvSideBlownFlute,
        Instrument::WvOverblownFlute,
        Instrument::WvBoneFlute,
        Instrument::WvSlowAirFlute,
        Instrument::WvBreathFlute,
        Instrument::WvTremblingFlute,
        Instrument::WvMetalFlute,
        Instrument::WvPanPipes,
        Instrument::WvWhistleFlute,
        Instrument::WvHollowFlute,
        Instrument::WvPiccoloFlute,
        Instrument::WvGlassFlute,
        Instrument::WvSoftFlute,
        Instrument::WvReedlessFlute,
        Instrument::WvDroneReed,
        Instrument::WvBassReed,
        Instrument::WvVeiledReed,
        Instrument::WvSlowReed,
        Instrument::WvBagDrone,
        Instrument::WvHollowReed,
        Instrument::WvCylindricalReed,
        Instrument::WvSoftReed,
        Instrument::WvReedPipe,
        Instrument::WvWoodReed,
        Instrument::WvDoubleReedPipe,
        Instrument::WvSingingReed,
        Instrument::WvBuzzReed,
        Instrument::WvFifthReed,
        Instrument::WvConicalReed,
        Instrument::WvOctaveReed,
        Instrument::WvNasalReed,
        Instrument::WvSpitReed,
        Instrument::WvHardReed,
        Instrument::WvTrembleReed,
        Instrument::WvTrebleReed,
        Instrument::WvPipeChanter,
        Instrument::WvBrightReed,
        Instrument::WvGlassReed,
        Instrument::WvDroneBellows,
        Instrument::WvRoomBellows,
        Instrument::WvBassBellows,
        Instrument::WvVeiledBellows,
        Instrument::WvWheezeReed,
        Instrument::WvSingingBellows,
        Instrument::WvButtonBellows,
        Instrument::WvSoftBellows,
        Instrument::WvBellowsReed,
        Instrument::WvNasalBellows,
        Instrument::WvHandBellows,
        Instrument::WvFifthBellows,
        Instrument::WvMouthReed,
        Instrument::WvOctaveBellows,
        Instrument::WvMusetteBellows,
        Instrument::WvSlowBellows,
        Instrument::WvTrebleBellows,
        Instrument::WvHardBellows,
        Instrument::WvBrightBellows,
        Instrument::WvGlassBellows,
        Instrument::WvDeepBowl,
        Instrument::WvIronBody,
        Instrument::WvSingingBowl,
        Instrument::WvBrassBody,
        Instrument::WvBowedBowl,
        Instrument::WvCopperBody,
        Instrument::WvBowedBronze,
        Instrument::WvSilverBody,
        Instrument::WvMetalBowl,
        Instrument::WvBowedPlate,
        Instrument::WvStruckBronze,
        Instrument::WvMetalHarp,
        Instrument::WvMetalTongue,
        Instrument::WvStruckTube,
        Instrument::WvSteelPlate,
        Instrument::WvBowedTube,
        Instrument::WvBellMetal,
        Instrument::WvGlassMetal,
        Instrument::WvTunedBronze,
        Instrument::WvTempleBowl,
        Instrument::WvHandBell,
        Instrument::WvThinPlate,
        Instrument::WvSmallBell,
        Instrument::WvBrightBell,
        Instrument::WvBassThumb,
        Instrument::WvWoodTine,
        Instrument::WvGourdThumbHarp,
        Instrument::WvSoftTine,
        Instrument::WvBoxThumbHarp,
        Instrument::WvBuzzThumb,
        Instrument::WvThumbHarp,
        Instrument::WvDampedTine,
        Instrument::WvBoardThumb,
        Instrument::WvDoubledTine,
        Instrument::WvTineHarp,
        Instrument::WvFifthTine,
        Instrument::WvRingTine,
        Instrument::WvOctaveTine,
        Instrument::WvTrebleThumb,
        Instrument::WvDeepTine,
        Instrument::WvSteelTine,
        Instrument::WvBrightTine,
        Instrument::WvGlassThumb,
        Instrument::WvRoomThumb,
        Instrument::WvBedrockTone,
        Instrument::WvEarthDrone,
        Instrument::WvMantleVoice,
        Instrument::WvContraVoice,
        Instrument::WvUnderChoir,
        Instrument::WvContraBow,
        Instrument::WvContraReed,
        Instrument::WvFathomReed,
        Instrument::WvCavernTube,
        Instrument::WvContraFlute,
        Instrument::WvTrenchBowl,
        Instrument::WvGreatBellows,
        Instrument::WvContraLute,
        Instrument::WvDeepThumb,
        Instrument::WvGroundZither,
        Instrument::WvLowFiddle,
        Instrument::WvStoneFlute,
        Instrument::WvIronDepth,
        Instrument::WvVelvetDepth,
        Instrument::WvHollowDepth,
        Instrument::WvSungDepth,
        Instrument::WvBellDepth,
        Instrument::WvReedDepth,
        Instrument::WvPickedDepth,
        Instrument::WvTopVoice,
        Instrument::WvHighReed,
        Instrument::WvTinyChoir,
        Instrument::WvHighWhistle,
        Instrument::WvDollVoice,
        Instrument::WvIceFlute,
        Instrument::WvCrystalVoice,
        Instrument::WvPinFlute,
        Instrument::WvSilverFlute,
        Instrument::WvHighLute,
        Instrument::WvGlassBird,
        Instrument::WvHighBowl,
        Instrument::WvTinyBell,
        Instrument::WvMoonFlute,
        Instrument::WvStarTine,
        Instrument::WvHighZither,
        Instrument::WvSpunGlass,
        Instrument::WvNeedleFlute,
        Instrument::WvFrostTine,
        Instrument::WvGlassHarp,
        Instrument::WvSparkTine,
        Instrument::WvAirBell,
        Instrument::WvThinTreble,
        Instrument::WvKiteFlute,
        Instrument::WvLowVoiceBow,
        Instrument::WvChoirLute,
        Instrument::WvWhisperLute,
        Instrument::WvVoiceBow,
        Instrument::WvSungLute,
        Instrument::WvVoiceFlute,
        Instrument::WvVowelLute,
        Instrument::WvVoiceLute,
        Instrument::WvSungFlute,
        Instrument::WvVoiceReed,
        Instrument::WvSungReed,
        Instrument::WvVoiceZither,
        Instrument::WvChoirReed,
        Instrument::WvChoirBow,
        Instrument::WvVoiceBell,
        Instrument::WvSungBell,
        Instrument::WvVoiceBellows,
        Instrument::WvVoiceBowl,
        Instrument::WvWhisperFlute,
        Instrument::WvHighVoiceBell,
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

            // ⛔ **The expansions delegate**, so 1,400 names are written
            // once — in each roster's `Spec::name`, beside the parameters
            // that make the instrument what it is. Listing the variants
            // here rather than reaching for a `_` arm keeps this match
            // exhaustive, which is what makes a future FACTORY instrument
            // with no name a compile error instead of a placeholder
            // somebody ships.
            LadderMono
            | LadderFat
            | LadderRound
            | LadderBite
            | LadderWool
            | LadderSteel
            | LadderGrowl
            | LadderHollow
            | LadderThump
            | LadderSquelch
            | LadderTape
            | LadderDrive
            | LadderGlass
            | LadderVelvet
            | LadderClank
            | LadderPillow
            | LadderRasp
            | LadderSubsonic
            | LadderNeon
            | LadderChalk
            | LadderCopper
            | LadderMidnight
            | LadderBrute
            | LadderSilk
            | AnalogSnarl
            | AnalogHorn
            | AnalogWhistle
            | AnalogReed
            | AnalogSync
            | AnalogBrassy
            | AnalogThin
            | AnalogCry
            | AnalogVox
            | AnalogFifth
            | AnalogOctave
            | AnalogSpit
            | AnalogRubber
            | AnalogTin
            | AnalogGauze
            | AnalogSiren
            | AnalogBellow
            | AnalogNeedle
            | AnalogHollowLead
            | AnalogChorusLead
            | AnalogWood
            | AnalogSaltLead
            | AnalogHeat
            | AnalogGhostLead
            | SubGlass
            | SubTape
            | SubDust
            | SubIron
            | SubBloom
            | SubKnock
            | SubRubber
            | SubMolasses
            | SubTar
            | SubClean
            | SubSaturate
            | SubHollowLow
            | SubVelour
            | SubGravel
            | SubBowstring
            | SubDrift
            | SubCathedral
            | SubPunch
            | SubSilkLow
            | SubMetalLow
            | PluckDrill
            | PluckBone
            | PluckGlassy
            | PluckNylonSyn
            | PluckSteelSyn
            | PluckHarpSyn
            | PluckDroplet
            | PluckBrittle
            | PluckWaxen
            | PluckMuteSyn
            | PluckCrystalline
            | PluckThumb
            | PluckWire
            | PluckBellDrop
            | PluckShardSyn
            | PluckWoodSyn
            | PluckPorcelain
            | PluckFrost
            | PluckGut
            | PluckSitarSyn
            | PluckCoin
            | PluckAshen
            | KeysSilkTine
            | KeysGlassTine
            | KeysWoolTine
            | KeysBarkTine
            | KeysVelvetRoom
            | KeysDustyTine
            | KeysChorusTine
            | KeysBellTine
            | KeysHollowKeys
            | KeysMoltenKeys
            | KeysSugarKeys
            | KeysNightKeys
            | KeysReedKeys
            | KeysWaxKeys
            | KeysAirKeys
            | KeysTackKeys
            | KeysSyrup
            | KeysGospel
            | KeysToyKeys
            | KeysSmokeKeys
            | KeysCrystalKeys
            | KeysBruisedKeys
            | NeuroTalk
            | NeuroChew
            | NeuroGrind
            | NeuroHowl
            | NeuroSpit
            | NeuroWarp
            | NeuroMetalBass
            | NeuroThroat
            | NeuroFold
            | NeuroSquall
            | NeuroSlab
            | NeuroBark
            | NeuroDrone
            | NeuroClatter
            | NeuroWasp
            | NeuroTrench
            | NeuroSteelBass
            | NeuroWobble
            | NeuroRipsaw
            | NeuroMurk
            | NeuroFlint
            | NeuroSermon
            | NeuroCollapse
            | NeuroBrine
            | ReeseFlat
            | ReeseWide
            | ReeseNarrow
            | ReeseSour
            | ReeseDeep
            | ReeseBright
            | ReeseGrimy
            | ReeseHollowBass
            | ReeseChoral
            | ReeseIce
            | ReeseTarpit
            | ReeseNeedlepoint
            | ReeseFogbank
            | ReeseBrass
            | ReeseSlate
            | ReeseUndertow
            | PianoFelt
            | PianoTack
            | PianoBroken
            | PianoUnderwater
            | PianoDetuned
            | PianoGlassPlate
            | PianoMusicBoxSyn
            | PianoDust
            | PianoPaper
            | PianoIron
            | PianoHollowPiano
            | PianoBell
            | PianoWax
            | PianoCathedralPiano
            | PianoWireBrush
            | PianoWarped
            | PianoCoffin
            | PianoToybox
            | PianoSaltPiano
            | PianoBowedPiano
            | PianoPrepared
            | PianoRust
            | PianoMoth
            | PianoStarlight
            | PianoLeadenPiano
            | PianoChapel
            | PianoCracked
            | PianoLullaby
            | PianoAshPiano
            | PianoSpindle
            | StringsDread
            | StringsSepulchre
            | StringsHollowStrings
            | StringsRazor
            | StringsWidow
            | StringsGrave
            | StringsFrostStrings
            | StringsAshenStrings
            | StringsIronStrings
            | StringsVeil
            | StringsTremor
            | StringsPonticello
            | StringsNocturne
            | StringsSaltStrings
            | StringsCrypt
            | StringsGauzeStrings
            | StringsBrassed
            | StringsGlassBow
            | StringsMourning
            | StringsSpiderSilk
            | StringsCinder
            | StringsHalo
            | StringsUnderStrings
            | StringsShiverStrings
            | StringsPlaintive
            | StringsBrineStrings
            | StringsCanticle
            | StringsWinterStrings
            | StringsBlackWater
            | StringsFilamentStrings
            | MalletGlassBar
            | MalletIronBar
            | MalletWoodBar
            | MalletCrystalBar
            | MalletBoneBar
            | MalletChimeBar
            | MalletThumbBar
            | MalletSteelDrumSyn
            | MalletTubeBar
            | MalletFrostBar
            | MalletDustBar
            | MalletPorcelainBar
            | MalletCoffinBell
            | MalletHaloBell
            | MalletTarBar
            | MalletShardBar
            | MalletTempleBar
            | MalletSaltBar
            | MalletMoonBar
            | MalletRustBar
            | MalletHollowBar
            | MalletVelvetBar
            | MalletSpindleBar
            | MalletEmberBar
            | MalletCavernBar
            | MalletFilamentBar
            | PadCathedralAir
            | PadTapeChoir
            | PadGlacier
            | PadUndertowPad
            | PadEmberField
            | PadStarfall
            | PadIronVeil
            | PadSaltMarsh
            | PadHymnal
            | PadFrostBloom
            | PadWidowsWalk
            | PadCopperSky
            | PadDrownedBells
            | PadNightGauze
            | PadSolarWind
            | PadTarPit
            | PadPaleChoir
            | PadWireField
            | PadMothlight
            | PadDeepChapel
            | PadSilverRain
            | PadAshfall
            | PadGlassSea
            | PadOldFilm
            | PadHollowVault
            | PadAuroraPad
            | PadBruise
            | PadFeltRoom
            | PadThoriumPad
            | PadLastLight
            | GuitarNeonSyn
            | GuitarGlassSlide
            | GuitarPalmSyn
            | GuitarTwelveSyn
            | GuitarFuzzSyn
            | GuitarBellSyn
            | GuitarDustBowl
            | GuitarSteelSlide
            | GuitarNylonRoom
            | GuitarIronPick
            | GuitarHarpString
            | GuitarWaxString
            | GuitarShardString
            | GuitarCryString
            | GuitarTarString
            | GuitarFrostPick
            | GuitarCopperString
            | GuitarMothString
            | GuitarSaltPick
            | GuitarChapelString
            | GuitarRustString
            | GuitarSpindleString
            | VoxHymn
            | VoxChopSyn
            | VoxGlassVoice
            | VoxDeepThroat
            | VoxWhisperSyn
            | VoxAngel
            | VoxIronVoice
            | VoxOwl
            | VoxMonk
            | VoxShrill
            | VoxTapeVoice
            | VoxHollowVoice
            | VoxChildVoice
            | VoxSaltVoice
            | VoxCavernVoice
            | VoxWireVoice
            | VoxEmberVoice
            | VoxSirenVoice
            | BrassNeonSection
            | BrassIronSection
            | BrassGlassSection
            | BrassLowSection
            | BrassStabSection
            | BrassSwellSection
            | BrassSaltSection
            | BrassMuteSection
            | WindFluteSyn
            | WindPanSyn
            | WindReedSyn
            | WindOcarinaSyn
            | WindBreathSyn
            | WindHollowPipe
            | WindFrostPipe
            | WindDeepPipe
            | WindCryPipe
            | WindEmberPipe
            | BrassCopperSection
            | BrassShadowSection
            | BrassRazorSection
            | BrassChoralSection
            | OrganSmokeRoom
            | OrganRockDrive
            | OrganChapelStack
            | OrganBrokenStack
            | OrganFifthStack
            | OrganDeepStack
            | OrganGlassStack
            | OrganTapeStack
            | OrganReedStack
            | OrganMemphis
            | OrganIronStack
            | OrganHollowStack
            | OrganVelvetStack
            | OrganFrostStack
            | OrganSaltStack
            | OrganCavernStack
            | OrganCarnival
            | OrganChoralStack
            | OrganEmberStack
            | OrganLastRites
            | FmTineBass
            | FmBellBass
            | FmClangBass
            | FmGlassBass
            | FmWireBass
            | FmSteelBass
            | FmChromeBass
            | FmSlateBass
            | FmIvoryBass
            | FmEmberBass
            | FmFrostBass
            | FmCopperBass
            | FmOnyxBass
            | FmQuartzBass
            | FmCobaltBass
            | FmPewterBass
            | FmBronzeBass
            | FmFlintBass
            | FmZincBass
            | FmCinderBass
            | FmFacetBass
            | FmLacquerBass
            | FmObsidianBass
            | FmNickelBass
            | FmBasaltBass
            | FmGraphiteBass
            | FmTineBark
            | FmTineGlass
            | FmTineWool
            | FmTineBloom
            | FmTineChime
            | FmTineFrost
            | FmTineAmber
            | FmTineVelvet
            | FmTineBite
            | FmTineHalo
            | FmTineSmoke
            | FmTineIvory
            | FmTineCopper
            | FmTineWax
            | FmTineRain
            | FmTineSpark
            | FmTineDusk
            | FmTineSilk
            | FmTineHammer
            | FmTineLantern
            | FmTinePearl
            | FmTineCocoa
            | FmTineChoir
            | FmTineIron
            | FmTineSugar
            | FmTineTremor
            | FmTineOpal
            | FmTineNectar
            | FmGlassBell
            | FmIronBell
            | FmTempleBell
            | FmIceBell
            | FmBronzeBell
            | FmVaporBell
            | FmCloudBell
            | FmStarBell
            | FmCinderBell
            | FmTinBell
            | FmMercuryBell
            | FmQuartzBell
            | FmSilverBell
            | FmRustBell
            | FmChapelBell
            | FmTundraBell
            | FmNickelBell
            | FmPagodaBell
            | FmMossBell
            | FmDawnBell
            | FmCometBell
            | FmLotusBell
            | FmOnyxBell
            | FmSableBell
            | FmBeaconBell
            | FmCobaltBell
            | FmThistleBell
            | FmAshBell
            | FmCrystalRain
            | FmCrystalColumn
            | FmCrystalShelf
            | FmCrystalDust
            | FmCrystalVein
            | FmCrystalFrost
            | FmCrystalSpire
            | FmCrystalLace
            | FmCrystalBloom
            | FmCrystalShard
            | FmCrystalWing
            | FmCrystalPool
            | FmCrystalMist
            | FmCrystalThread
            | FmCrystalGrain
            | FmCrystalFern
            | FmCrystalComb
            | FmCrystalFiligree
            | FmCrystalNova
            | FmCrystalDrift
            | FmCrystalSheen
            | FmCrystalHalo
            | FmCrystalSalt
            | FmCrystalEmber
            | FmStackHorn
            | FmGlassHorn
            | FmBronzeHorn
            | FmSolarHorn
            | FmRidgeHorn
            | FmFoilHorn
            | FmSteelHorn
            | FmEmberHorn
            | FmVaporHorn
            | FmLanternHorn
            | FmChromeHorn
            | FmSlateHorn
            | FmDawnHorn
            | FmIronHorn
            | FmQuartzHorn
            | FmPillarHorn
            | FmChoirHorn
            | FmFrostHorn
            | FmCopperHorn
            | FmDuskHorn
            | FmTowerHorn
            | FmBeamHorn
            | FmGlassMarimba
            | FmWoodMarimba
            | FmBoneMarimba
            | FmRubberMarimba
            | FmSteelMarimba
            | FmAmberMarimba
            | FmCoralMarimba
            | FmInkMarimba
            | FmBambooMarimba
            | FmFrostMarimba
            | FmPebbleMarimba
            | FmClayMarimba
            | FmAshMarimba
            | FmReedMarimba
            | FmTinMarimba
            | FmHuskMarimba
            | FmSandMarimba
            | FmSlateMarimba
            | FmCopperMarimba
            | FmIvoryMarimba
            | FmMintMarimba
            | FmCedarMarimba
            | FmOnyxMarimba
            | FmNickelMarimba
            | FmJadeMarimba
            | FmCocoaMarimba
            | FmSyncLead
            | FmRazorLead
            | FmNeonLead
            | FmGlassLead
            | FmBladeLead
            | FmChromeLead
            | FmCometLead
            | FmSignalLead
            | FmBeaconLead
            | FmSparkLead
            | FmFilamentLead
            | FmArcLead
            | FmFlareLead
            | FmQuicksilverLead
            | FmNeedleLead
            | FmTungstenLead
            | FmHalogenLead
            | FmCopperLead
            | FmPylonLead
            | FmKiteLead
            | FmTorchLead
            | FmSirenLead
            | FmCyanLead
            | FmPhotonLead
            | FmSableLead
            | FmVertexLead
            | FmGlassChoir
            | FmVaporChoir
            | FmFormantChoir
            | FmBellChoir
            | FmFrostChoir
            | FmEmberChoir
            | FmSilverChoir
            | FmLanternChoir
            | FmHollowChoir
            | FmAmberChoir
            | FmCloudChoir
            | FmIronChoir
            | FmAlabasterChoir
            | FmChapelChoir
            | FmTundraChoir
            | FmDawnChoir
            | FmNectarChoir
            | FmOnyxChoir
            | FmSolarChoir
            | FmMarbleChoir
            | FmWillowChoir
            | FmCinderChoir
            | FmIronGong
            | FmBronzeGong
            | FmSheetGong
            | FmAnvilGong
            | FmTempleGong
            | FmRustGong
            | FmStormGong
            | FmVoidGong
            | FmSlateGong
            | FmKilnGong
            | FmCauldronGong
            | FmMeteorGong
            | FmRidgeGong
            | FmAshGong
            | FmCobaltGong
            | FmBasaltGong
            | FmThunderGong
            | FmHarborGong
            | FmFoundryGong
            | FmChasmGong
            | FmLatticeGong
            | FmEmberGong
            | FmGlassAura
            | FmSolarAura
            | FmFrostAura
            | FmNeonAura
            | FmIvoryAura
            | FmCirrusAura
            | FmVaporAura
            | FmSilverAura
            | FmLanternAura
            | FmChapelAura
            | FmOpalAura
            | FmAmberAura
            | FmCobaltAura
            | FmZephyrAura
            | FmTundraAura
            | FmMeadowAura
            | FmEmberAura
            | FmCathedralAura
            | FmLatticeAura
            | FmHaloAura
            | FmDawnAura
            | FmPollenAura
            | FmMarbleAura
            | FmZenithAura
            | FmCinderAura
            | FmWillowAura
            | FmWireQuill
            | FmGlassQuill
            | FmBrassQuill
            | FmInkQuill
            | FmCourtQuill
            | FmSteelQuill
            | FmLacquerQuill
            | FmBoneQuill
            | FmReedQuill
            | FmChromeQuill
            | FmAshQuill
            | FmWaxQuill
            | FmAmberQuill
            | FmOnyxQuill
            | FmFeatherQuill
            | FmSlateQuill
            | FmClayQuill
            | FmIronQuill
            | FmPearlQuill
            | FmRosinQuill
            | FmCedarQuill
            | FmTinQuill
            | FmGlassWhistle
            | FmTinWhistle
            | FmVaporWhistle
            | FmReedWhistle
            | FmFrostWhistle
            | FmEmberWhistle
            | FmSilverWhistle
            | FmIvoryWhistle
            | FmKettleWhistle
            | FmWillowWhistle
            | FmCobaltWhistle
            | FmLarkWhistle
            | FmOpalWhistle
            | FmDawnWhistle
            | FmBoneWhistle
            | FmCedarWhistle
            | FmAmberWhistle
            | FmSteamWhistle
            | FmQuartzWhistle
            | FmFernWhistle
            | FmClapperChime
            | FmRivetChime
            | FmFoilChime
            | FmNailChime
            | FmCoinChime
            | FmPipeChime
            | FmSpringChime
            | FmCogChime
            | FmLadleChime
            | FmBracketChime
            | FmGirderChime
            | FmShackleChime
            | FmBoltChime
            | FmPanChime
            | FmTongChime
            | FmHingeChime
            | FmChiselChime
            | FmPulleyChime
            | FmGrateChime
            | FmRailChime
            | FmGlassPixel
            | FmChromePixel
            | FmAmberPixel
            | FmCyanPixel
            | FmRasterPixel
            | FmLatticePixel
            | FmGridPixel
            | FmRipplePixel
            | FmMarblePixel
            | FmEmberPixel
            | FmOnyxPixel
            | FmNeonPixel
            | FmSlatePixel
            | FmFrostPixel
            | FmCopperPixel
            | FmVioletPixel
            | FmScanlinePixel
            | FmQuartzPixel
            | FmTundraPixel
            | FmDuskPixel
            | FmIronFathom
            | FmGlassFathom
            | FmBellFathom
            | FmTineFathom
            | FmChromeFathom
            | FmSlateFathom
            | FmEmberFathom
            | FmFrostFathom
            | FmQuartzFathom
            | FmOnyxFathom
            | FmCopperFathom
            | FmVaporFathom
            | FmCobaltFathom
            | FmBasaltFathom
            | FmLanternFathom
            | FmPearlFathom
            | FmCinderFathom
            | FmNickelFathom
            | TxTapeBloom
            | TxWowAndFlutter
            | TxSpooledTine
            | TxReelKeys
            | TxOxideKeys
            | TxWarpedTine
            | TxHissKeys
            | TxCreasedKeys
            | TxSlowTine
            | TxBleachedKeys
            | TxMuffledTine
            | TxFadedKeys
            | TxScorchedTine
            | TxDampKeys
            | TxSmearedTine
            | TxLoungeTine
            | TxDrenchedKeys
            | TxCharredTine
            | TxSepiaKeys
            | TxWornTine
            | TxSaltedKeys
            | TxLoFiTine
            | TxDriftedKeys
            | TxAshenTine
            | TxVinylUpright
            | TxDustedGrand
            | TxAtticPiano
            | TxSootPiano
            | TxCrackleUpright
            | TxCellarPiano
            | TxLintPiano
            | TxPollenPiano
            | TxChalkUpright
            | TxGritGrand
            | TxSepiaGrand
            | TxPowderPiano
            | TxMothballUpright
            | TxSandPiano
            | TxCobwebGrand
            | TxAshUpright
            | TxDampGrand
            | TxFadedUpright
            | TxStaticPiano
            | TxHollowGrand
            | TxRainPiano
            | TxGrainPiano
            | TxMutedGrand
            | TxWaxCylinder
            | TxRubblePiano
            | TxSmokeGrand
            | TxBrokenZither
            | TxSnappedWire
            | TxCrackedBell
            | TxSplitReed
            | TxWarpedHarp
            | TxLooseString
            | TxFracturedLute
            | TxBentKalimba
            | TxTornBanjo
            | TxDentedCimbalom
            | TxFrayedSitar
            | TxChippedDulcimer
            | TxBuckledAutoharp
            | TxRuinedMandolin
            | TxFailingHarpsichord
            | TxRattledKoto
            | TxCollapsedGuitar
            | TxSplinteredOud
            | TxUnstrungLyre
            | TxSourPsaltery
            | TxAilingBalalaika
            | TxWreckedUkulele
            | TxWitheredHarp
            | TxFatiguedClavichord
            | TxHeldDrone
            | TxTectonicBass
            | TxDeepHum
            | TxFurnaceBass
            | TxCavernDrone
            | TxMineshaftBass
            | TxHullDrone
            | TxBitumenBass
            | TxFogDrone
            | TxIronDrone
            | TxStoneBass
            | TxEmberDrone
            | TxTidalBass
            | TxSlateDrone
            | TxAshDrone
            | TxPeatBass
            | TxBasaltDrone
            | TxSmoulderBass
            | TxLoamBass
            | TxTunnelDrone
            | TxCinderBass
            | TxTrenchHum
            | TxBoilerBass
            | TxMossDrone
            | TxDreadPulse
            | TxHeartbeatBass
            | TxSiegePulse
            | TxSlowAlarm
            | TxDistantEngine
            | TxBunkerPulse
            | TxWarningBass
            | TxPendulumBass
            | TxShudderPulse
            | TxTremorBass
            | TxOmenPulse
            | TxBreathBass
            | TxPressurePulse
            | TxUndertowPulse
            | TxDescentBass
            | TxVaultPulse
            | TxSignalBass
            | TxApproachPulse
            | TxGravePulse
            | TxPistonBass
            | TxNightfallBass
            | TxHollowPulse
            | TxSwellEnsemble
            | TxRisingViolas
            | TxBreathingCellos
            | TxSlowBows
            | TxTapeEnsemble
            | TxGreyViolins
            | TxSighingSection
            | TxDustEnsemble
            | TxBowedFog
            | TxLowSwell
            | TxAtticViolins
            | TxFrayedSection
            | TxWinterBows
            | TxGhostViolas
            | TxVaultEnsemble
            | TxSiltStrings
            | TxColdBows
            | TxWeatheredSection
            | TxTrembleEnsemble
            | TxMutedCellos
            | TxEmberViolins
            | TxFadingSection
            | TxHymnEnsemble
            | TxSmokeViolas
            | TxDrownedBows
            | TxElegyStrings
            | TxBreathChoir
            | TxDistantChapel
            | TxSighingChoir
            | TxDustyChorus
            | TxAirlessChoir
            | TxHollowChorus
            | TxWaxChoir
            | TxStoneChorus
            | TxFrostChoir
            | TxVowelCloud
            | TxMuffledChoir
            | TxAshenChorus
            | TxGrainChoir
            | TxCloisterVoices
            | TxFadingChorus
            | TxReverentHum
            | TxSiltChoir
            | TxWindChorus
            | TxLowCantor
            | TxBruisedChoir
            | TxTapeChorus
            | TxEmberChoir
            | TxDrownedChorus
            | TxVellumVoices
            | TxShimmerBed
            | TxGrainCloud
            | TxDustShimmer
            | TxFrozenCloud
            | TxParticlePad
            | TxSnowfieldPad
            | TxHaloCloud
            | TxPollenCloud
            | TxGlassMist
            | TxSilverDust
            | TxSiftedPad
            | TxStutterCloud
            | TxAshCloud
            | TxSpunGlass
            | TxVapourPad
            | TxCinderCloud
            | TxMicaPad
            | TxFilamentCloud
            | TxChalkMist
            | TxStaticBloom
            | TxFrayedHalo
            | TxSleetPad
            | TxEmberMist
            | TxQuartzCloud
            | TxDriftBloom
            | TxSaltShimmer
            | TxSunkenPad
            | TxDeepWater
            | TxFloodedRoom
            | TxHullSong
            | TxDrownedBell
            | TxKelpPad
            | TxUndertowChord
            | TxSiltPad
            | TxLagoonPad
            | TxTidePool
            | TxBrinePad
            | TxSonarTone
            | TxDivingBell
            | TxReefPad
            | TxTrenchPad
            | TxWetGlass
            | TxCurrentPad
            | TxBathysphere
            | TxMuddyWater
            | TxSinkingChoir
            | TxEstuaryPad
            | TxFathomTone
            | TxAirColumn
            | TxReedWhisper
            | TxBellowsPipe
            | TxBambooBreath
            | TxBoneFlute
            | TxCrackedWhistle
            | TxWindOrgan
            | TxStoneFlute
            | TxDraughtPipe
            | TxClayOcarina
            | TxChapelPipe
            | TxDustFlute
            | TxReedBank
            | TxBreathOrgan
            | TxHollowWhistle
            | TxColdPipe
            | TxMarshFlute
            | TxPaperPipe
            | TxAshFlute
            | TxLongBellows
            | TxWheezePipe
            | TxSeaWhistle
            | TxBowedPlate
            | TxSingingRail
            | TxBowedSaw
            | TxSteelBow
            | TxBowedGirder
            | TxWhiningWire
            | TxBowedBell
            | TxIronBow
            | TxBowedSpring
            | TxSheetMetal
            | TxBowedAnvil
            | TxZincBow
            | TxBowedPipe
            | TxCopperBow
            | TxBowedChain
            | TxGlassHarmonica
            | TxBowedBeam
            | TxTinBow
            | TxBowedCoil
            | TxBrassBow
            | TxBowedShard
            | TxLeadBow
            | TxWoundMusicBox
            | TxBrokenCarousel
            | TxToyGlockenspiel
            | TxSlippingCylinder
            | TxRustyChime
            | TxNurseryBell
            | TxClockworkBells
            | TxTinCeleste
            | TxDroppedXylophone
            | TxWonkyToyPiano
            | TxDollHouseBells
            | TxBentGlockenspiel
            | TxFairgroundChime
            | TxStickyMusicBox
            | TxWindUpToy
            | TxChippedCeleste
            | TxCrackedToybox
            | TxFadedCarousel
            | TxTiredChime
            | TxLullabyBox
            | TxLooseCogBells
            | TxAtticMusicBox
            | TxFarBells
            | TxNextRoom
            | TxDistantHarp
            | TxDownTheHall
            | TxAcrossWater
            | TxMuffledGuitar
            | TxBehindGlass
            | TxFarawayMarimba
            | TxBuriedLute
            | TxThroughWalls
            | TxValleyHorn
            | TxRemoteKalimba
            | TxUnderSnow
            | TxFogHarp
            | TxNeighbourPiano
            | TxCurtainStrings
            | TxVillageBells
            | TxAtticMandolin
            | TxBeyondTrees
            | TxBasementZither
            | TxDistantDulcimer
            | TxFaintHarpsichord
            | TxRustLead
            | TxCorrodedHorn
            | TxOxideLead
            | TxFlakingBrass
            | TxVerdigrisLead
            | TxScrapHorn
            | TxTarnishedReed
            | TxPittedMetal
            | TxSaltRot
            | TxIronBloom
            | TxWeatheredLead
            | TxAcidReed
            | TxFurnaceLead
            | TxGrindingHorn
            | TxCrumblingLead
            | TxSourMetal
            | TxBlisteredReed
            | TxScaleLead
            | TxRotWhistle
            | TxFerricLead
            | TxDampIron
            | TxDecayHorn
            | TxSlowBloom
            | TxDriftBed
            | TxLongWave
            | TxTideBed
            | TxBreathingBed
            | TxHarmonicFog
            | TxCreepingChord
            | TxGlacialBed
            | TxTurningBed
            | TxPatientChord
            | TxSlowCathedral
            | TxEveningBed
            | TxRollingBed
            | TxWideningChord
            | TxDuskBed
            | TxSedimentBed
            | TxUnfoldingChord
            | TxAshBed
            | TxDeepBed
            | TxHollowBed
            | TxEmberBed
            | TxLastWarmth
            | WvHummingVoice
            | WvBassVoice
            | WvBaritoneVoice
            | WvChestVoice
            | WvOpenThroat
            | WvTenorVoice
            | WvAltoVoice
            | WvCrooner
            | WvMezzoVoice
            | WvLamentVoice
            | WvNasalVoice
            | WvCantorVoice
            | WvBeltedVoice
            | WvCountertenor
            | WvReedyVoice
            | WvVelvetVoice
            | WvSmokedVoice
            | WvRoundedVoice
            | WvBrightVoice
            | WvCrackedVoice
            | WvSopranoVoice
            | WvClearVoice
            | WvHeadVoice
            | WvBoyTreble
            | WvFalsetto
            | WvThinVoice
            | WvDroneChoir
            | WvMonkChoir
            | WvDarkChoir
            | WvMensChoir
            | WvChantEnsemble
            | WvHymnChoir
            | WvMixedChoir
            | WvWarmChorus
            | WvChamberChoir
            | WvCloseChorus
            | WvWomensChoir
            | WvFolkChorus
            | WvGospelChoir
            | WvVeiledChoir
            | WvOpenChorus
            | WvRoomChoir
            | WvSoftChoir
            | WvWideChoir
            | WvBoyChoir
            | WvNarrowChoir
            | WvAiryChoir
            | WvBrightChorus
            | WvAncientChoir
            | WvGlassChoir
            | WvMurmurVoice
            | WvThroatWhisper
            | WvHushVoice
            | WvLowMurmur
            | WvSighVoice
            | WvHollowWhisper
            | WvCloseWhisper
            | WvBreathyAlto
            | WvSpokenTone
            | WvSpokenLow
            | WvBreathTone
            | WvAiryConsonant
            | WvSecretVoice
            | WvSoftAspiration
            | WvAspirateVoice
            | WvBreathyTreble
            | WvExhaleVoice
            | WvWindWhisper
            | WvGhostWhisper
            | WvPaperWhisper
            | WvVowelOo
            | WvLowVowel
            | WvVowelOh
            | WvVowelAh
            | WvReedVowel
            | WvVowelUh
            | WvDoubledVowel
            | WvFormantPad
            | WvFifthVowel
            | WvClosedFormant
            | WvTalkTone
            | WvNasalFormant
            | WvFourthVowel
            | WvVowelEh
            | WvOpenFormant
            | WvOctaveVowel
            | WvBandedVoice
            | WvFormantLead
            | WvTwinFormant
            | WvWoodVowel
            | WvSmokeVowel
            | WvVowelEe
            | WvHighVowel
            | WvGlassVowel
            | WvDroneLute
            | WvBassLute
            | WvGourdLute
            | WvGutLute
            | WvSkinLute
            | WvNylonLute
            | WvDampedLute
            | WvBowlLute
            | WvFretlessLute
            | WvLongNeckLute
            | WvDoubledLute
            | WvFrettedLute
            | WvRingingLute
            | WvShortNeckLute
            | WvSympatheticLute
            | WvBentLute
            | WvBoxLute
            | WvBrightLute
            | WvBuzzLute
            | WvSteelLute
            | WvSlideLute
            | WvTrebleLute
            | WvHarpLute
            | WvWireLute
            | WvThumbLute
            | WvNightLute
            | WvBassZither
            | WvDampedZither
            | WvFeltHammer
            | WvWoodHammer
            | WvBoardZither
            | WvStruckLongString
            | WvTrapezoidStrings
            | WvPlectrumZither
            | WvHammerZither
            | WvSoftHammer
            | WvCourseStrings
            | WvHarpZither
            | WvStruckZither
            | WvIronHammer
            | WvRingZither
            | WvChorusZither
            | WvBrassHammer
            | WvDeepHammer
            | WvSteelHammer
            | WvBrightZither
            | WvTrebleZither
            | WvTackHammer
            | WvGlassHammer
            | WvAncientZither
            | WvDroneFiddle
            | WvBassFiddle
            | WvVeiledFiddle
            | WvGourdFiddle
            | WvSlowBow
            | WvTwoStringBow
            | WvSoftBow
            | WvSpikeFiddle
            | WvKeyedFiddle
            | WvBoxFiddle
            | WvSingingBow
            | WvFolkFiddle
            | WvRosinBow
            | WvKneeFiddle
            | WvNasalFiddle
            | WvHardBow
            | WvChorusFiddle
            | WvHairBow
            | WvSoloFiddle
            | WvBrightFiddle
            | WvWailFiddle
            | WvTrebleFiddle
            | WvReedFiddle
            | WvGlassFiddle
            | WvClayFlute
            | WvBassFlute
            | WvCaneFlute
            | WvWoodFlute
            | WvRimBlownFlute
            | WvAltoFlute
            | WvNotchedFlute
            | WvVesselFlute
            | WvEndBlownFlute
            | WvDoubleFlute
            | WvBambooFlute
            | WvOctaveFlute
            | WvSideBlownFlute
            | WvOverblownFlute
            | WvBoneFlute
            | WvSlowAirFlute
            | WvBreathFlute
            | WvTremblingFlute
            | WvMetalFlute
            | WvPanPipes
            | WvWhistleFlute
            | WvHollowFlute
            | WvPiccoloFlute
            | WvGlassFlute
            | WvSoftFlute
            | WvReedlessFlute
            | WvDroneReed
            | WvBassReed
            | WvVeiledReed
            | WvSlowReed
            | WvBagDrone
            | WvHollowReed
            | WvCylindricalReed
            | WvSoftReed
            | WvReedPipe
            | WvWoodReed
            | WvDoubleReedPipe
            | WvSingingReed
            | WvBuzzReed
            | WvFifthReed
            | WvConicalReed
            | WvOctaveReed
            | WvNasalReed
            | WvSpitReed
            | WvHardReed
            | WvTrembleReed
            | WvTrebleReed
            | WvPipeChanter
            | WvBrightReed
            | WvGlassReed
            | WvDroneBellows
            | WvRoomBellows
            | WvBassBellows
            | WvVeiledBellows
            | WvWheezeReed
            | WvSingingBellows
            | WvButtonBellows
            | WvSoftBellows
            | WvBellowsReed
            | WvNasalBellows
            | WvHandBellows
            | WvFifthBellows
            | WvMouthReed
            | WvOctaveBellows
            | WvMusetteBellows
            | WvSlowBellows
            | WvTrebleBellows
            | WvHardBellows
            | WvBrightBellows
            | WvGlassBellows
            | WvDeepBowl
            | WvIronBody
            | WvSingingBowl
            | WvBrassBody
            | WvBowedBowl
            | WvCopperBody
            | WvBowedBronze
            | WvSilverBody
            | WvMetalBowl
            | WvBowedPlate
            | WvStruckBronze
            | WvMetalHarp
            | WvMetalTongue
            | WvStruckTube
            | WvSteelPlate
            | WvBowedTube
            | WvBellMetal
            | WvGlassMetal
            | WvTunedBronze
            | WvTempleBowl
            | WvHandBell
            | WvThinPlate
            | WvSmallBell
            | WvBrightBell
            | WvBassThumb
            | WvWoodTine
            | WvGourdThumbHarp
            | WvSoftTine
            | WvBoxThumbHarp
            | WvBuzzThumb
            | WvThumbHarp
            | WvDampedTine
            | WvBoardThumb
            | WvDoubledTine
            | WvTineHarp
            | WvFifthTine
            | WvRingTine
            | WvOctaveTine
            | WvTrebleThumb
            | WvDeepTine
            | WvSteelTine
            | WvBrightTine
            | WvGlassThumb
            | WvRoomThumb
            | WvBedrockTone
            | WvEarthDrone
            | WvMantleVoice
            | WvContraVoice
            | WvUnderChoir
            | WvContraBow
            | WvContraReed
            | WvFathomReed
            | WvCavernTube
            | WvContraFlute
            | WvTrenchBowl
            | WvGreatBellows
            | WvContraLute
            | WvDeepThumb
            | WvGroundZither
            | WvLowFiddle
            | WvStoneFlute
            | WvIronDepth
            | WvVelvetDepth
            | WvHollowDepth
            | WvSungDepth
            | WvBellDepth
            | WvReedDepth
            | WvPickedDepth
            | WvTopVoice
            | WvHighReed
            | WvTinyChoir
            | WvHighWhistle
            | WvDollVoice
            | WvIceFlute
            | WvCrystalVoice
            | WvPinFlute
            | WvSilverFlute
            | WvHighLute
            | WvGlassBird
            | WvHighBowl
            | WvTinyBell
            | WvMoonFlute
            | WvStarTine
            | WvHighZither
            | WvSpunGlass
            | WvNeedleFlute
            | WvFrostTine
            | WvGlassHarp
            | WvSparkTine
            | WvAirBell
            | WvThinTreble
            | WvKiteFlute
            | WvLowVoiceBow
            | WvChoirLute
            | WvWhisperLute
            | WvVoiceBow
            | WvSungLute
            | WvVoiceFlute
            | WvVowelLute
            | WvVoiceLute
            | WvSungFlute
            | WvVoiceReed
            | WvSungReed
            | WvVoiceZither
            | WvChoirReed
            | WvChoirBow
            | WvVoiceBell
            | WvSungBell
            | WvVoiceBellows
            | WvVoiceBowl
            | WvWhisperFlute
            | WvHighVoiceBell => {
                // Unreachable by construction: these variants ARE the
                // rosters' keys.
                super::expansion::spec(*self).map_or("Instrument", |spec| spec.name)
            }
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

            // --- The Factory Expansions, grouped by the family each
            // character was designed for. ⚠ Explicit arms rather than a
            // delegation because this match is exhaustive on purpose: an
            // instrument with no family does not compile.
            LadderMono | LadderFat | LadderRound | LadderBite | LadderWool | LadderSteel
            | LadderGrowl | LadderHollow | LadderThump | LadderSquelch | LadderTape
            | LadderDrive | LadderGlass | LadderVelvet | LadderClank | LadderPillow
            | LadderRasp | LadderSubsonic | LadderNeon | LadderChalk | LadderCopper
            | LadderMidnight | LadderBrute | LadderSilk | SubGlass | SubTape | SubDust
            | SubIron | SubBloom | SubKnock | SubRubber | SubMolasses | SubTar | SubClean
            | SubSaturate | SubHollowLow | SubVelour | SubGravel | SubBowstring | SubDrift
            | SubCathedral | SubPunch | SubSilkLow | SubMetalLow | NeuroTalk | NeuroChew
            | NeuroGrind | NeuroHowl | NeuroSpit | NeuroWarp | NeuroMetalBass | NeuroThroat
            | NeuroFold | NeuroSquall | NeuroSlab | NeuroBark | NeuroDrone | NeuroClatter
            | NeuroWasp | NeuroTrench | NeuroSteelBass | NeuroWobble | NeuroRipsaw | NeuroMurk
            | NeuroFlint | NeuroSermon | NeuroCollapse | NeuroBrine | ReeseFlat | ReeseWide
            | ReeseNarrow | ReeseSour | ReeseDeep | ReeseBright | ReeseGrimy | ReeseHollowBass
            | ReeseChoral | ReeseIce | ReeseTarpit | ReeseNeedlepoint | ReeseFogbank
            | ReeseBrass | ReeseSlate | ReeseUndertow | FmTineBass | FmBellBass | FmClangBass
            | FmGlassBass | FmWireBass | FmSteelBass | FmChromeBass | FmSlateBass | FmIvoryBass
            | FmEmberBass | FmFrostBass | FmCopperBass | FmOnyxBass | FmQuartzBass
            | FmCobaltBass | FmPewterBass | FmBronzeBass | FmFlintBass | FmZincBass
            | FmCinderBass | FmFacetBass | FmLacquerBass | FmObsidianBass | FmNickelBass
            | FmBasaltBass | FmGraphiteBass | FmIronFathom | FmGlassFathom | FmBellFathom
            | FmTineFathom | FmChromeFathom | FmSlateFathom | FmEmberFathom | FmFrostFathom
            | FmQuartzFathom | FmOnyxFathom | FmCopperFathom | FmVaporFathom | FmCobaltFathom
            | FmBasaltFathom | FmLanternFathom | FmPearlFathom | FmCinderFathom
            | FmNickelFathom | TxHeldDrone | TxTectonicBass | TxDeepHum | TxFurnaceBass
            | TxCavernDrone | TxMineshaftBass | TxHullDrone | TxBitumenBass | TxFogDrone
            | TxIronDrone | TxStoneBass | TxEmberDrone | TxTidalBass | TxSlateDrone
            | TxAshDrone | TxPeatBass | TxBasaltDrone | TxSmoulderBass | TxLoamBass
            | TxTunnelDrone | TxCinderBass | TxTrenchHum | TxBoilerBass | TxMossDrone
            | TxDreadPulse | TxHeartbeatBass | TxSiegePulse | TxSlowAlarm | TxDistantEngine
            | TxBunkerPulse | TxWarningBass | TxPendulumBass | TxShudderPulse | TxTremorBass
            | TxOmenPulse | TxBreathBass | TxPressurePulse | TxUndertowPulse | TxDescentBass
            | TxVaultPulse | TxSignalBass | TxApproachPulse | TxGravePulse | TxPistonBass
            | TxNightfallBass | TxHollowPulse | WvBedrockTone | WvEarthDrone | WvMantleVoice
            | WvContraVoice | WvUnderChoir | WvContraBow | WvContraReed | WvFathomReed
            | WvCavernTube | WvContraFlute | WvTrenchBowl | WvGreatBellows | WvContraLute
            | WvDeepThumb | WvGroundZither | WvLowFiddle | WvStoneFlute | WvIronDepth
            | WvVelvetDepth | WvHollowDepth | WvSungDepth | WvBellDepth | WvReedDepth
            | WvPickedDepth => Family::Bass,
            AnalogSnarl | AnalogHorn | AnalogWhistle | AnalogReed | AnalogSync | AnalogBrassy
            | AnalogThin | AnalogCry | AnalogVox | AnalogFifth | AnalogOctave | AnalogSpit
            | AnalogRubber | AnalogTin | AnalogGauze | AnalogSiren | AnalogBellow
            | AnalogNeedle | AnalogHollowLead | AnalogChorusLead | AnalogWood | AnalogSaltLead
            | AnalogHeat | AnalogGhostLead | FmSyncLead | FmRazorLead | FmNeonLead
            | FmGlassLead | FmBladeLead | FmChromeLead | FmCometLead | FmSignalLead
            | FmBeaconLead | FmSparkLead | FmFilamentLead | FmArcLead | FmFlareLead
            | FmQuicksilverLead | FmNeedleLead | FmTungstenLead | FmHalogenLead | FmCopperLead
            | FmPylonLead | FmKiteLead | FmTorchLead | FmSirenLead | FmCyanLead | FmPhotonLead
            | FmSableLead | FmVertexLead | FmGlassPixel | FmChromePixel | FmAmberPixel
            | FmCyanPixel | FmRasterPixel | FmLatticePixel | FmGridPixel | FmRipplePixel
            | FmMarblePixel | FmEmberPixel | FmOnyxPixel | FmNeonPixel | FmSlatePixel
            | FmFrostPixel | FmCopperPixel | FmVioletPixel | FmScanlinePixel | FmQuartzPixel
            | FmTundraPixel | FmDuskPixel | TxRustLead | TxCorrodedHorn | TxOxideLead
            | TxFlakingBrass | TxVerdigrisLead | TxScrapHorn | TxTarnishedReed | TxPittedMetal
            | TxSaltRot | TxIronBloom | TxWeatheredLead | TxAcidReed | TxFurnaceLead
            | TxGrindingHorn | TxCrumblingLead | TxSourMetal | TxBlisteredReed | TxScaleLead
            | TxRotWhistle | TxFerricLead | TxDampIron | TxDecayHorn | WvTopVoice | WvHighReed
            | WvTinyChoir | WvHighWhistle | WvDollVoice | WvIceFlute | WvCrystalVoice
            | WvPinFlute | WvSilverFlute | WvHighLute | WvGlassBird | WvHighBowl | WvTinyBell
            | WvMoonFlute | WvStarTine | WvHighZither | WvSpunGlass | WvNeedleFlute
            | WvFrostTine | WvGlassHarp | WvSparkTine | WvAirBell | WvThinTreble | WvKiteFlute => {
                Family::Lead
            }
            PluckDrill | PluckBone | PluckGlassy | PluckNylonSyn | PluckSteelSyn | PluckHarpSyn
            | PluckDroplet | PluckBrittle | PluckWaxen | PluckMuteSyn | PluckCrystalline
            | PluckThumb | PluckWire | PluckBellDrop | PluckShardSyn | PluckWoodSyn
            | PluckPorcelain | PluckFrost | PluckGut | PluckSitarSyn | PluckCoin | PluckAshen
            | GuitarNeonSyn | GuitarGlassSlide | GuitarPalmSyn | GuitarTwelveSyn
            | GuitarFuzzSyn | GuitarBellSyn | GuitarDustBowl | GuitarSteelSlide
            | GuitarNylonRoom | GuitarIronPick | GuitarHarpString | GuitarWaxString
            | GuitarShardString | GuitarCryString | GuitarTarString | GuitarFrostPick
            | GuitarCopperString | GuitarMothString | GuitarSaltPick | GuitarChapelString
            | GuitarRustString | GuitarSpindleString | FmGlassMarimba | FmWoodMarimba
            | FmBoneMarimba | FmRubberMarimba | FmSteelMarimba | FmAmberMarimba
            | FmCoralMarimba | FmInkMarimba | FmBambooMarimba | FmFrostMarimba
            | FmPebbleMarimba | FmClayMarimba | FmAshMarimba | FmReedMarimba | FmTinMarimba
            | FmHuskMarimba | FmSandMarimba | FmSlateMarimba | FmCopperMarimba | FmIvoryMarimba
            | FmMintMarimba | FmCedarMarimba | FmOnyxMarimba | FmNickelMarimba | FmJadeMarimba
            | FmCocoaMarimba | TxBrokenZither | TxSnappedWire | TxCrackedBell | TxSplitReed
            | TxWarpedHarp | TxLooseString | TxFracturedLute | TxBentKalimba | TxTornBanjo
            | TxDentedCimbalom | TxFrayedSitar | TxChippedDulcimer | TxBuckledAutoharp
            | TxRuinedMandolin | TxFailingHarpsichord | TxRattledKoto | TxCollapsedGuitar
            | TxSplinteredOud | TxUnstrungLyre | TxSourPsaltery | TxAilingBalalaika
            | TxWreckedUkulele | TxWitheredHarp | TxFatiguedClavichord | TxFarBells
            | TxNextRoom | TxDistantHarp | TxDownTheHall | TxAcrossWater | TxMuffledGuitar
            | TxBehindGlass | TxFarawayMarimba | TxBuriedLute | TxThroughWalls | TxValleyHorn
            | TxRemoteKalimba | TxUnderSnow | TxFogHarp | TxNeighbourPiano | TxCurtainStrings
            | TxVillageBells | TxAtticMandolin | TxBeyondTrees | TxBasementZither
            | TxDistantDulcimer | TxFaintHarpsichord | WvDroneLute | WvBassLute | WvGourdLute
            | WvGutLute | WvSkinLute | WvNylonLute | WvDampedLute | WvBowlLute | WvFretlessLute
            | WvLongNeckLute | WvDoubledLute | WvFrettedLute | WvRingingLute | WvShortNeckLute
            | WvSympatheticLute | WvBentLute | WvBoxLute | WvBrightLute | WvBuzzLute
            | WvSteelLute | WvSlideLute | WvTrebleLute | WvHarpLute | WvWireLute | WvThumbLute
            | WvNightLute | WvBassThumb | WvWoodTine | WvGourdThumbHarp | WvSoftTine
            | WvBoxThumbHarp | WvBuzzThumb | WvThumbHarp | WvDampedTine | WvBoardThumb
            | WvDoubledTine | WvTineHarp | WvFifthTine | WvRingTine | WvOctaveTine
            | WvTrebleThumb | WvDeepTine | WvSteelTine | WvBrightTine | WvGlassThumb
            | WvRoomThumb => Family::Plucked,
            KeysSilkTine | KeysGlassTine | KeysWoolTine | KeysBarkTine | KeysVelvetRoom
            | KeysDustyTine | KeysChorusTine | KeysBellTine | KeysHollowKeys | KeysMoltenKeys
            | KeysSugarKeys | KeysNightKeys | KeysReedKeys | KeysWaxKeys | KeysAirKeys
            | KeysTackKeys | KeysSyrup | KeysGospel | KeysToyKeys | KeysSmokeKeys
            | KeysCrystalKeys | KeysBruisedKeys | PianoFelt | PianoTack | PianoBroken
            | PianoUnderwater | PianoDetuned | PianoGlassPlate | PianoMusicBoxSyn | PianoDust
            | PianoPaper | PianoIron | PianoHollowPiano | PianoBell | PianoWax
            | PianoCathedralPiano | PianoWireBrush | PianoWarped | PianoCoffin | PianoToybox
            | PianoSaltPiano | PianoBowedPiano | PianoPrepared | PianoRust | PianoMoth
            | PianoStarlight | PianoLeadenPiano | PianoChapel | PianoCracked | PianoLullaby
            | PianoAshPiano | PianoSpindle | OrganSmokeRoom | OrganRockDrive | OrganChapelStack
            | OrganBrokenStack | OrganFifthStack | OrganDeepStack | OrganGlassStack
            | OrganTapeStack | OrganReedStack | OrganMemphis | OrganIronStack
            | OrganHollowStack | OrganVelvetStack | OrganFrostStack | OrganSaltStack
            | OrganCavernStack | OrganCarnival | OrganChoralStack | OrganEmberStack
            | OrganLastRites | FmTineBark | FmTineGlass | FmTineWool | FmTineBloom
            | FmTineChime | FmTineFrost | FmTineAmber | FmTineVelvet | FmTineBite | FmTineHalo
            | FmTineSmoke | FmTineIvory | FmTineCopper | FmTineWax | FmTineRain | FmTineSpark
            | FmTineDusk | FmTineSilk | FmTineHammer | FmTineLantern | FmTinePearl
            | FmTineCocoa | FmTineChoir | FmTineIron | FmTineSugar | FmTineTremor | FmTineOpal
            | FmTineNectar | FmCrystalRain | FmCrystalColumn | FmCrystalShelf | FmCrystalDust
            | FmCrystalVein | FmCrystalFrost | FmCrystalSpire | FmCrystalLace | FmCrystalBloom
            | FmCrystalShard | FmCrystalWing | FmCrystalPool | FmCrystalMist | FmCrystalThread
            | FmCrystalGrain | FmCrystalFern | FmCrystalComb | FmCrystalFiligree
            | FmCrystalNova | FmCrystalDrift | FmCrystalSheen | FmCrystalHalo | FmCrystalSalt
            | FmCrystalEmber | FmWireQuill | FmGlassQuill | FmBrassQuill | FmInkQuill
            | FmCourtQuill | FmSteelQuill | FmLacquerQuill | FmBoneQuill | FmReedQuill
            | FmChromeQuill | FmAshQuill | FmWaxQuill | FmAmberQuill | FmOnyxQuill
            | FmFeatherQuill | FmSlateQuill | FmClayQuill | FmIronQuill | FmPearlQuill
            | FmRosinQuill | FmCedarQuill | FmTinQuill | TxTapeBloom | TxWowAndFlutter
            | TxSpooledTine | TxReelKeys | TxOxideKeys | TxWarpedTine | TxHissKeys
            | TxCreasedKeys | TxSlowTine | TxBleachedKeys | TxMuffledTine | TxFadedKeys
            | TxScorchedTine | TxDampKeys | TxSmearedTine | TxLoungeTine | TxDrenchedKeys
            | TxCharredTine | TxSepiaKeys | TxWornTine | TxSaltedKeys | TxLoFiTine
            | TxDriftedKeys | TxAshenTine | TxVinylUpright | TxDustedGrand | TxAtticPiano
            | TxSootPiano | TxCrackleUpright | TxCellarPiano | TxLintPiano | TxPollenPiano
            | TxChalkUpright | TxGritGrand | TxSepiaGrand | TxPowderPiano | TxMothballUpright
            | TxSandPiano | TxCobwebGrand | TxAshUpright | TxDampGrand | TxFadedUpright
            | TxStaticPiano | TxHollowGrand | TxRainPiano | TxGrainPiano | TxMutedGrand
            | TxWaxCylinder | TxRubblePiano | TxSmokeGrand | WvBassZither | WvDampedZither
            | WvFeltHammer | WvWoodHammer | WvBoardZither | WvStruckLongString
            | WvTrapezoidStrings | WvPlectrumZither | WvHammerZither | WvSoftHammer
            | WvCourseStrings | WvHarpZither | WvStruckZither | WvIronHammer | WvRingZither
            | WvChorusZither | WvBrassHammer | WvDeepHammer | WvSteelHammer | WvBrightZither
            | WvTrebleZither | WvTackHammer | WvGlassHammer | WvAncientZither | WvDroneBellows
            | WvRoomBellows | WvBassBellows | WvVeiledBellows | WvWheezeReed | WvSingingBellows
            | WvButtonBellows | WvSoftBellows | WvBellowsReed | WvNasalBellows | WvHandBellows
            | WvFifthBellows | WvMouthReed | WvOctaveBellows | WvMusetteBellows | WvSlowBellows
            | WvTrebleBellows | WvHardBellows | WvBrightBellows | WvGlassBellows => Family::Keys,
            StringsDread
            | StringsSepulchre
            | StringsHollowStrings
            | StringsRazor
            | StringsWidow
            | StringsGrave
            | StringsFrostStrings
            | StringsAshenStrings
            | StringsIronStrings
            | StringsVeil
            | StringsTremor
            | StringsPonticello
            | StringsNocturne
            | StringsSaltStrings
            | StringsCrypt
            | StringsGauzeStrings
            | StringsBrassed
            | StringsGlassBow
            | StringsMourning
            | StringsSpiderSilk
            | StringsCinder
            | StringsHalo
            | StringsUnderStrings
            | StringsShiverStrings
            | StringsPlaintive
            | StringsBrineStrings
            | StringsCanticle
            | StringsWinterStrings
            | StringsBlackWater
            | StringsFilamentStrings
            | BrassNeonSection
            | BrassIronSection
            | BrassGlassSection
            | BrassLowSection
            | BrassStabSection
            | BrassSwellSection
            | BrassSaltSection
            | BrassMuteSection
            | WindFluteSyn
            | WindPanSyn
            | WindReedSyn
            | WindOcarinaSyn
            | WindBreathSyn
            | WindHollowPipe
            | WindFrostPipe
            | WindDeepPipe
            | WindCryPipe
            | WindEmberPipe
            | BrassCopperSection
            | BrassShadowSection
            | BrassRazorSection
            | BrassChoralSection
            | FmStackHorn
            | FmGlassHorn
            | FmBronzeHorn
            | FmSolarHorn
            | FmRidgeHorn
            | FmFoilHorn
            | FmSteelHorn
            | FmEmberHorn
            | FmVaporHorn
            | FmLanternHorn
            | FmChromeHorn
            | FmSlateHorn
            | FmDawnHorn
            | FmIronHorn
            | FmQuartzHorn
            | FmPillarHorn
            | FmChoirHorn
            | FmFrostHorn
            | FmCopperHorn
            | FmDuskHorn
            | FmTowerHorn
            | FmBeamHorn
            | FmGlassWhistle
            | FmTinWhistle
            | FmVaporWhistle
            | FmReedWhistle
            | FmFrostWhistle
            | FmEmberWhistle
            | FmSilverWhistle
            | FmIvoryWhistle
            | FmKettleWhistle
            | FmWillowWhistle
            | FmCobaltWhistle
            | FmLarkWhistle
            | FmOpalWhistle
            | FmDawnWhistle
            | FmBoneWhistle
            | FmCedarWhistle
            | FmAmberWhistle
            | FmSteamWhistle
            | FmQuartzWhistle
            | FmFernWhistle
            | TxSwellEnsemble
            | TxRisingViolas
            | TxBreathingCellos
            | TxSlowBows
            | TxTapeEnsemble
            | TxGreyViolins
            | TxSighingSection
            | TxDustEnsemble
            | TxBowedFog
            | TxLowSwell
            | TxAtticViolins
            | TxFrayedSection
            | TxWinterBows
            | TxGhostViolas
            | TxVaultEnsemble
            | TxSiltStrings
            | TxColdBows
            | TxWeatheredSection
            | TxTrembleEnsemble
            | TxMutedCellos
            | TxEmberViolins
            | TxFadingSection
            | TxHymnEnsemble
            | TxSmokeViolas
            | TxDrownedBows
            | TxElegyStrings
            | TxAirColumn
            | TxReedWhisper
            | TxBellowsPipe
            | TxBambooBreath
            | TxBoneFlute
            | TxCrackedWhistle
            | TxWindOrgan
            | TxStoneFlute
            | TxDraughtPipe
            | TxClayOcarina
            | TxChapelPipe
            | TxDustFlute
            | TxReedBank
            | TxBreathOrgan
            | TxHollowWhistle
            | TxColdPipe
            | TxMarshFlute
            | TxPaperPipe
            | TxAshFlute
            | TxLongBellows
            | TxWheezePipe
            | TxSeaWhistle
            | WvDroneFiddle
            | WvBassFiddle
            | WvVeiledFiddle
            | WvGourdFiddle
            | WvSlowBow
            | WvTwoStringBow
            | WvSoftBow
            | WvSpikeFiddle
            | WvKeyedFiddle
            | WvBoxFiddle
            | WvSingingBow
            | WvFolkFiddle
            | WvRosinBow
            | WvKneeFiddle
            | WvNasalFiddle
            | WvHardBow
            | WvChorusFiddle
            | WvHairBow
            | WvSoloFiddle
            | WvBrightFiddle
            | WvWailFiddle
            | WvTrebleFiddle
            | WvReedFiddle
            | WvGlassFiddle
            | WvClayFlute
            | WvBassFlute
            | WvCaneFlute
            | WvWoodFlute
            | WvRimBlownFlute
            | WvAltoFlute
            | WvNotchedFlute
            | WvVesselFlute
            | WvEndBlownFlute
            | WvDoubleFlute
            | WvBambooFlute
            | WvOctaveFlute
            | WvSideBlownFlute
            | WvOverblownFlute
            | WvBoneFlute
            | WvSlowAirFlute
            | WvBreathFlute
            | WvTremblingFlute
            | WvMetalFlute
            | WvPanPipes
            | WvWhistleFlute
            | WvHollowFlute
            | WvPiccoloFlute
            | WvGlassFlute
            | WvSoftFlute
            | WvReedlessFlute
            | WvDroneReed
            | WvBassReed
            | WvVeiledReed
            | WvSlowReed
            | WvBagDrone
            | WvHollowReed
            | WvCylindricalReed
            | WvSoftReed
            | WvReedPipe
            | WvWoodReed
            | WvDoubleReedPipe
            | WvSingingReed
            | WvBuzzReed
            | WvFifthReed
            | WvConicalReed
            | WvOctaveReed
            | WvNasalReed
            | WvSpitReed
            | WvHardReed
            | WvTrembleReed
            | WvTrebleReed
            | WvPipeChanter
            | WvBrightReed
            | WvGlassReed => Family::Orchestral,
            MalletGlassBar | MalletIronBar | MalletWoodBar | MalletCrystalBar | MalletBoneBar
            | MalletChimeBar | MalletThumbBar | MalletSteelDrumSyn | MalletTubeBar
            | MalletFrostBar | MalletDustBar | MalletPorcelainBar | MalletCoffinBell
            | MalletHaloBell | MalletTarBar | MalletShardBar | MalletTempleBar | MalletSaltBar
            | MalletMoonBar | MalletRustBar | MalletHollowBar | MalletVelvetBar
            | MalletSpindleBar | MalletEmberBar | MalletCavernBar | MalletFilamentBar
            | FmGlassBell | FmIronBell | FmTempleBell | FmIceBell | FmBronzeBell | FmVaporBell
            | FmCloudBell | FmStarBell | FmCinderBell | FmTinBell | FmMercuryBell
            | FmQuartzBell | FmSilverBell | FmRustBell | FmChapelBell | FmTundraBell
            | FmNickelBell | FmPagodaBell | FmMossBell | FmDawnBell | FmCometBell | FmLotusBell
            | FmOnyxBell | FmSableBell | FmBeaconBell | FmCobaltBell | FmThistleBell
            | FmAshBell | FmIronGong | FmBronzeGong | FmSheetGong | FmAnvilGong | FmTempleGong
            | FmRustGong | FmStormGong | FmVoidGong | FmSlateGong | FmKilnGong | FmCauldronGong
            | FmMeteorGong | FmRidgeGong | FmAshGong | FmCobaltGong | FmBasaltGong
            | FmThunderGong | FmHarborGong | FmFoundryGong | FmChasmGong | FmLatticeGong
            | FmEmberGong | FmClapperChime | FmRivetChime | FmFoilChime | FmNailChime
            | FmCoinChime | FmPipeChime | FmSpringChime | FmCogChime | FmLadleChime
            | FmBracketChime | FmGirderChime | FmShackleChime | FmBoltChime | FmPanChime
            | FmTongChime | FmHingeChime | FmChiselChime | FmPulleyChime | FmGrateChime
            | FmRailChime | TxBowedPlate | TxSingingRail | TxBowedSaw | TxSteelBow
            | TxBowedGirder | TxWhiningWire | TxBowedBell | TxIronBow | TxBowedSpring
            | TxSheetMetal | TxBowedAnvil | TxZincBow | TxBowedPipe | TxCopperBow
            | TxBowedChain | TxGlassHarmonica | TxBowedBeam | TxTinBow | TxBowedCoil
            | TxBrassBow | TxBowedShard | TxLeadBow | TxWoundMusicBox | TxBrokenCarousel
            | TxToyGlockenspiel | TxSlippingCylinder | TxRustyChime | TxNurseryBell
            | TxClockworkBells | TxTinCeleste | TxDroppedXylophone | TxWonkyToyPiano
            | TxDollHouseBells | TxBentGlockenspiel | TxFairgroundChime | TxStickyMusicBox
            | TxWindUpToy | TxChippedCeleste | TxCrackedToybox | TxFadedCarousel | TxTiredChime
            | TxLullabyBox | TxLooseCogBells | TxAtticMusicBox | WvDeepBowl | WvIronBody
            | WvSingingBowl | WvBrassBody | WvBowedBowl | WvCopperBody | WvBowedBronze
            | WvSilverBody | WvMetalBowl | WvBowedPlate | WvStruckBronze | WvMetalHarp
            | WvMetalTongue | WvStruckTube | WvSteelPlate | WvBowedTube | WvBellMetal
            | WvGlassMetal | WvTunedBronze | WvTempleBowl | WvHandBell | WvThinPlate
            | WvSmallBell | WvBrightBell => Family::Mallet,
            PadCathedralAir | PadTapeChoir | PadGlacier | PadUndertowPad | PadEmberField
            | PadStarfall | PadIronVeil | PadSaltMarsh | PadHymnal | PadFrostBloom
            | PadWidowsWalk | PadCopperSky | PadDrownedBells | PadNightGauze | PadSolarWind
            | PadTarPit | PadPaleChoir | PadWireField | PadMothlight | PadDeepChapel
            | PadSilverRain | PadAshfall | PadGlassSea | PadOldFilm | PadHollowVault
            | PadAuroraPad | PadBruise | PadFeltRoom | PadThoriumPad | PadLastLight
            | FmGlassAura | FmSolarAura | FmFrostAura | FmNeonAura | FmIvoryAura | FmCirrusAura
            | FmVaporAura | FmSilverAura | FmLanternAura | FmChapelAura | FmOpalAura
            | FmAmberAura | FmCobaltAura | FmZephyrAura | FmTundraAura | FmMeadowAura
            | FmEmberAura | FmCathedralAura | FmLatticeAura | FmHaloAura | FmDawnAura
            | FmPollenAura | FmMarbleAura | FmZenithAura | FmCinderAura | FmWillowAura
            | TxShimmerBed | TxGrainCloud | TxDustShimmer | TxFrozenCloud | TxParticlePad
            | TxSnowfieldPad | TxHaloCloud | TxPollenCloud | TxGlassMist | TxSilverDust
            | TxSiftedPad | TxStutterCloud | TxAshCloud | TxSpunGlass | TxVapourPad
            | TxCinderCloud | TxMicaPad | TxFilamentCloud | TxChalkMist | TxStaticBloom
            | TxFrayedHalo | TxSleetPad | TxEmberMist | TxQuartzCloud | TxDriftBloom
            | TxSaltShimmer | TxSunkenPad | TxDeepWater | TxFloodedRoom | TxHullSong
            | TxDrownedBell | TxKelpPad | TxUndertowChord | TxSiltPad | TxLagoonPad
            | TxTidePool | TxBrinePad | TxSonarTone | TxDivingBell | TxReefPad | TxTrenchPad
            | TxWetGlass | TxCurrentPad | TxBathysphere | TxMuddyWater | TxSinkingChoir
            | TxEstuaryPad | TxFathomTone | TxSlowBloom | TxDriftBed | TxLongWave | TxTideBed
            | TxBreathingBed | TxHarmonicFog | TxCreepingChord | TxGlacialBed | TxTurningBed
            | TxPatientChord | TxSlowCathedral | TxEveningBed | TxRollingBed | TxWideningChord
            | TxDuskBed | TxSedimentBed | TxUnfoldingChord | TxAshBed | TxDeepBed | TxHollowBed
            | TxEmberBed | TxLastWarmth | WvLowVoiceBow | WvChoirLute | WvWhisperLute
            | WvVoiceBow | WvSungLute | WvVoiceFlute | WvVowelLute | WvVoiceLute | WvSungFlute
            | WvVoiceReed | WvSungReed | WvVoiceZither | WvChoirReed | WvChoirBow | WvVoiceBell
            | WvSungBell | WvVoiceBellows | WvVoiceBowl | WvWhisperFlute | WvHighVoiceBell => {
                Family::Pad
            }
            VoxHymn | VoxChopSyn | VoxGlassVoice | VoxDeepThroat | VoxWhisperSyn | VoxAngel
            | VoxIronVoice | VoxOwl | VoxMonk | VoxShrill | VoxTapeVoice | VoxHollowVoice
            | VoxChildVoice | VoxSaltVoice | VoxCavernVoice | VoxWireVoice | VoxEmberVoice
            | VoxSirenVoice | FmGlassChoir | FmVaporChoir | FmFormantChoir | FmBellChoir
            | FmFrostChoir | FmEmberChoir | FmSilverChoir | FmLanternChoir | FmHollowChoir
            | FmAmberChoir | FmCloudChoir | FmIronChoir | FmAlabasterChoir | FmChapelChoir
            | FmTundraChoir | FmDawnChoir | FmNectarChoir | FmOnyxChoir | FmSolarChoir
            | FmMarbleChoir | FmWillowChoir | FmCinderChoir | TxBreathChoir | TxDistantChapel
            | TxSighingChoir | TxDustyChorus | TxAirlessChoir | TxHollowChorus | TxWaxChoir
            | TxStoneChorus | TxFrostChoir | TxVowelCloud | TxMuffledChoir | TxAshenChorus
            | TxGrainChoir | TxCloisterVoices | TxFadingChorus | TxReverentHum | TxSiltChoir
            | TxWindChorus | TxLowCantor | TxBruisedChoir | TxTapeChorus | TxEmberChoir
            | TxDrownedChorus | TxVellumVoices | WvHummingVoice | WvBassVoice | WvBaritoneVoice
            | WvChestVoice | WvOpenThroat | WvTenorVoice | WvAltoVoice | WvCrooner
            | WvMezzoVoice | WvLamentVoice | WvNasalVoice | WvCantorVoice | WvBeltedVoice
            | WvCountertenor | WvReedyVoice | WvVelvetVoice | WvSmokedVoice | WvRoundedVoice
            | WvBrightVoice | WvCrackedVoice | WvSopranoVoice | WvClearVoice | WvHeadVoice
            | WvBoyTreble | WvFalsetto | WvThinVoice | WvDroneChoir | WvMonkChoir | WvDarkChoir
            | WvMensChoir | WvChantEnsemble | WvHymnChoir | WvMixedChoir | WvWarmChorus
            | WvChamberChoir | WvCloseChorus | WvWomensChoir | WvFolkChorus | WvGospelChoir
            | WvVeiledChoir | WvOpenChorus | WvRoomChoir | WvSoftChoir | WvWideChoir
            | WvBoyChoir | WvNarrowChoir | WvAiryChoir | WvBrightChorus | WvAncientChoir
            | WvGlassChoir | WvMurmurVoice | WvThroatWhisper | WvHushVoice | WvLowMurmur
            | WvSighVoice | WvHollowWhisper | WvCloseWhisper | WvBreathyAlto | WvSpokenTone
            | WvSpokenLow | WvBreathTone | WvAiryConsonant | WvSecretVoice | WvSoftAspiration
            | WvAspirateVoice | WvBreathyTreble | WvExhaleVoice | WvWindWhisper
            | WvGhostWhisper | WvPaperWhisper | WvVowelOo | WvLowVowel | WvVowelOh | WvVowelAh
            | WvReedVowel | WvVowelUh | WvDoubledVowel | WvFormantPad | WvFifthVowel
            | WvClosedFormant | WvTalkTone | WvNasalFormant | WvFourthVowel | WvVowelEh
            | WvOpenFormant | WvOctaveVowel | WvBandedVoice | WvFormantLead | WvTwinFormant
            | WvWoodVowel | WvSmokeVowel | WvVowelEe | WvHighVowel | WvGlassVowel => Family::Vocal,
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

    /// Which shipped collection this instrument is in.
    ///
    /// ⚠ **Derived from the roster, never a second list.** Each expansion pack's
    /// table names its own collection on every row, so this reads the answer
    /// rather than deciding it — and `every_row_is_on_the_shelf_its_file_names` is
    /// what stops a row copy-pasted between packs claiming the wrong one.
    ///
    /// ⚠ **Not in a roster means Factory**, which is the honest default: the 248
    /// that shipped before 2026-09-04 have no roster row and never will.
    pub fn collection(&self) -> Collection {
        super::expansion::spec(*self).map_or(Collection::Factory, |spec| spec.collection)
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

/// Which shipped collection an instrument belongs to.
///
/// ⛔ Mike, 2026-09-04: *"put them as 'Factory Expansion' instead of in the
/// 'Instruments'"*. The browser groups by this **first** and by [`Family`] inside
/// it, so 1,400 new rows arrive as four shelves rather than making every folder a
/// producer already knows six times longer than they remember it.
///
/// ▶ **Why an enum and not a string.** He also said *"i will create more packs
/// that i can sell for like $19.99 with more expansions"*, so there will be more
/// than five. A variant per collection keeps every reader of it total — a pack that
/// forgets to name itself does not compile — and adding one is a line.
///
/// ⚠ **It carries no entitlement, and must not grow one.** Whether a producer has
/// *bought* a pack is a licensing question; this is a taxonomy. Folding them
/// together would make the folder tree depend on a purchase check, and the folder
/// tree is drawn before anything knows what was bought.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Collection {
    /// Everything the product shipped with before 2026-09-04. 248 instruments.
    Factory,
    /// Subtractive analog hardware — ladder basses, monosynth leads, trap subs
    /// and plucks, tine keys, neuro and reese basses, weird pianos, dark strings.
    Expansion,
    /// FM, phase-modulation-adjacent and early-digital character — operator
    /// stacks, glass and struck metal, sync leads, bright inharmonic bells.
    Expansion2,
    /// Texture, tape, dust and cinematic dread — slow, noisy, dark, drifting.
    Expansion3,
    /// Voice, world-adjacent plucked and blown bodies, and the two registers
    /// nothing else uses: the very bottom and the very top.
    Expansion4,
}

impl Collection {
    pub const ALL: &'static [Collection] = &[
        Collection::Factory,
        Collection::Expansion,
        Collection::Expansion2,
        Collection::Expansion3,
        Collection::Expansion4,
    ];

    /// What the browser calls this shelf.
    ///
    /// ⚠ **"Instruments" rather than "Factory"** for the first one, because that
    /// is what the folder has always been called on screen and renaming it would
    /// move something a producer already knows where to find.
    ///
    /// ⛔ **The numbering is Mike's, 2026-09-04**: *"call them 'Factory Expansion
    /// 2', 'Factory Expansion 3' and 'Factory Expansion 4'"* — so the first stays
    /// unnumbered and the rest count up from two. It reads oddly written down and
    /// correctly on screen, which is the only place it is read.
    pub fn name(&self) -> &'static str {
        match self {
            Collection::Factory => "Instruments",
            Collection::Expansion => "Factory Expansion",
            Collection::Expansion2 => "Factory Expansion 2",
            Collection::Expansion3 => "Factory Expansion 3",
            Collection::Expansion4 => "Factory Expansion 4",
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
