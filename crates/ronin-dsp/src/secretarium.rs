//! ⛔⛔ **FREALLY SECRETARIUM'S INSTRUMENTS, NOT INVENTED ONES.**
//!
//! ▶ Owner instruction, said three times: *"i was supposed to have all the same
//! instruments as Freally MIDI Master"*, *"and Freally Secretarium"*, *"those
//! instruments, not made up ones"*.
//!
//! ⛔ **The whole catalogue was already compiled into Ronin and nothing showed
//! it.** `synth/` in this workspace **is** Secretarium's `havoc_dsp`, module for
//! module — twelve modelled engines carrying Violin, Cello, Tuba, Grand Piano,
//! Rhodes, Accordion and a hundred and fifty more. The browser listed eleven
//! devices with invented names (`Quiver`, `Muster`, `Crucible`) and not one of
//! the real ones. ⚠ **The sixth instance in this project of a mechanism that is
//! correct with nothing calling it**, and by far the largest.
//!
//! ⚠ **Nothing here hard-codes a name.** The catalogue is built by walking each
//! engine's own `Kind::ALL` and asking it its `name()`, so it *is* Secretarium's
//! list by construction — a kind added there appears here without anybody
//! editing this file, and a name cannot drift out of step.

use ronin_synth::engine_kind::EngineKind;
use ronin_synth::patch::Patch;

/// ⛔ **The family a producer looks under**, which is not the engine that
/// renders it: `String Section` is bowed and `Harp` is plucked, and both belong
/// under *Strings* in a browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// Bowed and plucked: violin through bass guitar.
    Strings,
    /// Blown: flutes, reeds and brass.
    Winds,
    /// Struck-string keyboards, and the free reeds and organs beside them.
    Keys,
    /// Solo voices and choirs.
    Vocal,
    /// Struck bars, plates and bells.
    Mallets,
    /// The acoustic kit and hand percussion.
    Percussion,
    /// World and hand percussion.
    World,
    /// Layered cinematic hits.
    Impacts,
    /// TR-808, 909, 707 and 606 circuits.
    DrumMachines,
    /// Character instruments built from the effects toolkit.
    Signature,
}

impl Family {
    #[must_use]
    /// What the family is called in the browser.
    pub const fn name(self) -> &'static str {
        match self {
            Family::Strings => "Strings",
            Family::Winds => "Winds & Brass",
            Family::Keys => "Keys & Organs",
            Family::Vocal => "Voices",
            Family::Mallets => "Mallets & Bells",
            Family::Percussion => "Percussion",
            Family::World => "World Percussion",
            Family::Impacts => "Impacts",
            Family::DrumMachines => "Drum Machines",
            Family::Signature => "Signature",
        }
    }
}

/// One playable instrument out of Secretarium.
#[derive(Clone, Debug)]
pub struct Instrument {
    /// Stable id, `engine.index` — e.g. `bowed.0`.
    pub id: String,
    /// What Secretarium calls it. ⚠ Taken from the engine, never written here.
    pub name: &'static str,
    /// Which family a producer would look under.
    pub family: Family,
    /// Which Secretarium engine renders it.
    pub engine: EngineKind,
    /// Index into that engine's `Kind::ALL`.
    pub index: usize,
    /// ⛔ **The note it is auditioned at** — see [`natural_note`].
    pub note: u8,
    /// Whether pitch means anything for it. ⚠ A cabasa has no key.
    pub pitched: bool,
}

/// ⛔⛔ **THE KEY A ONE-SHOT WOULD NATURALLY BE IN.**
///
/// ▶ Owner instruction: *"they were supposed to have the samples load in their
/// right key and scale that they would normally be a one shot in"*. A tuba
/// auditioned at C4 sounds like a kazoo; a piccolo at C2 is nothing at all.
///
/// ⚠ **These are the instruments' real tessituras** — the centre of where each
/// one actually lives, in MIDI note numbers (C4 = 60). Unpitched percussion is
/// marked as such rather than given a fake key.
fn natural_note(name: &str, family: Family) -> (u8, bool) {
    let by_name = match name {
        "Double Bass" | "Upright Bass" | "Bass" => Some(40),
        "Cello" => Some(48),
        "Viola" => Some(55),
        "Violin" | "Fiddle" | "Solo Strings" => Some(67),
        "String Section" => Some(60),
        "Erhu" => Some(64),
        "Harp" | "Koto" | "Dulcimer" => Some(60),
        "Sitar" | "Banjo" | "Mandolin" | "Ukulele" => Some(62),
        "Acoustic Guitar" | "Nylon Guitar" | "Electric Guitar" | "Muted Guitar" => Some(52),
        "Tuba" => Some(36),
        "Trombone" | "Bassoon" => Some(46),
        "French Horn" | "English Horn" => Some(53),
        "Saxophone" | "Clarinet" => Some(56),
        "Trumpet" | "Oboe" => Some(65),
        "Flute" | "Recorder" | "Pan Flute" | "Shakuhachi" | "Ocarina" => Some(72),
        "Piccolo" | "Whistle" => Some(84),
        "Solo Bass" => Some(45),
        "Solo Tenor" | "Male Choir" | "Throat Singing" => Some(52),
        "Solo Alto" | "Boys Choir" => Some(60),
        "Solo Soprano" | "Female Choir" => Some(67),
        _ => None,
    };
    if let Some(note) = by_name {
        return (note, true);
    }
    match family {
        Family::Strings => (55, true),
        Family::Winds | Family::Keys | Family::Vocal | Family::Signature => (60, true),
        Family::Mallets => (72, true),
        Family::Percussion | Family::World | Family::DrumMachines => (48, false),
        Family::Impacts => (36, false),
    }
}

/// The short token used in an id, so `bowed.0` is readable in a project file.
const fn engine_id(engine: EngineKind) -> &'static str {
    match engine {
        EngineKind::Wavetable => "wavetable",
        EngineKind::Modal => "modal",
        EngineKind::String => "string",
        EngineKind::Bowed => "bowed",
        EngineKind::Wind => "wind",
        EngineKind::Piano => "piano",
        EngineKind::Reed => "reed",
        EngineKind::Vocal => "vocal",
        EngineKind::Percussion => "percussion",
        EngineKind::WorldPerc => "worldperc",
        EngineKind::Impact => "impact",
        EngineKind::DrumMachine => "drummachine",
        EngineKind::Signature => "signature",
    }
}

/// ⛔ **Every instrument Secretarium has**, walked out of the engines themselves.
#[must_use]
pub fn all() -> Vec<Instrument> {
    use ronin_synth::bowed::BowedKind;
    use ronin_synth::drummachine::DrumMachineKind;
    use ronin_synth::impact::ImpactKind;
    use ronin_synth::modal::ModalKind;
    use ronin_synth::percussion::PercKind;
    use ronin_synth::piano::PianoKind;
    use ronin_synth::reed::ReedKind;
    use ronin_synth::signature::SignatureKind;
    use ronin_synth::string_voice::StringKind;
    use ronin_synth::vocal::VocalKind;
    use ronin_synth::wind::WindKind;
    use ronin_synth::worldperc::WorldPercKind;

    let groups: Vec<(EngineKind, Family, Vec<&'static str>)> = vec![
        (
            EngineKind::Bowed,
            Family::Strings,
            BowedKind::ALL.iter().map(BowedKind::name).collect(),
        ),
        (
            EngineKind::String,
            Family::Strings,
            StringKind::ALL.iter().map(StringKind::name).collect(),
        ),
        (
            EngineKind::Wind,
            Family::Winds,
            WindKind::ALL.iter().map(WindKind::name).collect(),
        ),
        (
            EngineKind::Piano,
            Family::Keys,
            PianoKind::ALL.iter().map(PianoKind::name).collect(),
        ),
        (
            EngineKind::Reed,
            Family::Keys,
            ReedKind::ALL.iter().map(ReedKind::name).collect(),
        ),
        (
            EngineKind::Vocal,
            Family::Vocal,
            VocalKind::ALL.iter().map(VocalKind::name).collect(),
        ),
        (
            EngineKind::Modal,
            Family::Mallets,
            ModalKind::ALL.iter().map(ModalKind::name).collect(),
        ),
        (
            EngineKind::Percussion,
            Family::Percussion,
            PercKind::ALL.iter().map(PercKind::name).collect(),
        ),
        (
            EngineKind::WorldPerc,
            Family::World,
            WorldPercKind::ALL.iter().map(WorldPercKind::name).collect(),
        ),
        (
            EngineKind::Impact,
            Family::Impacts,
            ImpactKind::ALL.iter().map(ImpactKind::name).collect(),
        ),
        (
            EngineKind::DrumMachine,
            Family::DrumMachines,
            DrumMachineKind::ALL
                .iter()
                .map(DrumMachineKind::name)
                .collect(),
        ),
        (
            EngineKind::Signature,
            Family::Signature,
            SignatureKind::ALL.iter().map(SignatureKind::name).collect(),
        ),
    ];

    let mut out = Vec::new();
    for (engine, family, names) in groups {
        for (index, name) in names.into_iter().enumerate() {
            let (note, pitched) = natural_note(name, family);
            out.push(Instrument {
                id: format!("{}.{index}", engine_id(engine)),
                name,
                family,
                engine,
                index,
                note,
                pitched,
            });
        }
    }
    out
}

/// Look one up by id.
#[must_use]
pub fn find(id: &str) -> Option<Instrument> {
    all().into_iter().find(|i| i.id == id)
}

/// ⛔ **A patch that plays this instrument and nothing else.**
///
/// ⚠ The engine is selected *and* the kind inside it — setting only
/// `patch.engine` gives whichever kind is that engine's default, which is how
/// every bowed instrument would come out a violin.
#[must_use]
pub fn patch_for(instrument: &Instrument) -> Patch {
    use ronin_synth::bowed::BowedKind;
    use ronin_synth::drummachine::DrumMachineKind;
    use ronin_synth::impact::ImpactKind;
    use ronin_synth::modal::ModalKind;
    use ronin_synth::percussion::PercKind;
    use ronin_synth::piano::PianoKind;
    use ronin_synth::reed::ReedKind;
    use ronin_synth::signature::SignatureKind;
    use ronin_synth::string_voice::StringKind;
    use ronin_synth::vocal::VocalKind;
    use ronin_synth::wind::WindKind;
    use ronin_synth::worldperc::WorldPercKind;

    let mut patch = Patch {
        name: instrument.name.to_owned(),
        instrument: instrument.name.to_owned(),
        engine: instrument.engine,
        ..Patch::default()
    };
    let i = instrument.index;
    match instrument.engine {
        EngineKind::Bowed => patch.model.bowed.kind = BowedKind::ALL[i],
        EngineKind::String => patch.model.string.kind = StringKind::ALL[i],
        EngineKind::Wind => patch.model.wind.kind = WindKind::ALL[i],
        EngineKind::Piano => patch.model.piano.kind = PianoKind::ALL[i],
        EngineKind::Reed => patch.model.reed.kind = ReedKind::ALL[i],
        EngineKind::Vocal => patch.model.vocal.kind = VocalKind::ALL[i],
        EngineKind::Modal => patch.model.modal.kind = ModalKind::ALL[i],
        EngineKind::Percussion => patch.model.percussion.kind = PercKind::ALL[i],
        EngineKind::WorldPerc => patch.model.worldperc.kind = WorldPercKind::ALL[i],
        EngineKind::Impact => patch.model.impact.kind = ImpactKind::ALL[i],
        EngineKind::DrumMachine => patch.model.drum_machine.kind = DrumMachineKind::ALL[i],
        EngineKind::Signature => patch.model.signature.kind = SignatureKind::ALL[i],
        EngineKind::Wavetable => {}
    }
    patch
}
