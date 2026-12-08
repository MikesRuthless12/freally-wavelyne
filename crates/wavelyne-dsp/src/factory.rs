//! ⛔⛔ **THE FACTORY LIBRARIES — presets as data, and the gate every one passes** (TASK-604;
//! PRD FR-194; `build-prompts-guide.md` § F-48).
//!
//! ▶ *"Upgrade all my project's stock presets to be just as good as all these and more across
//! the board"* (the owner, 2026-10-31). A flagship device ships as many factory presets as its
//! reference, and a count that large is only worth having if every one of them is **useful,
//! distinct, level-matched, named by us and made from allowed sources**. So a library is data —
//! `crates/wavelyne-dsp/presets/<id>.toml`, one `[[preset]]` table each — read by this module,
//! by the register's gate (which counts them) and by the clean-room gate (which reads their
//! names), and every preset in it goes through [`gate`] before it ships.
//!
//! ## A library file
//!
//! ```toml
//! [library]
//! device = "sub"            # a roster type id, or a name of its own for a chain
//! category = "low-end"      # which test phrase, and which loudness window (phrase::of)
//! # chain = ["sub", "width"]   # only for a library of chains: the devices, in order
//!
//! [[preset]]
//! name = "Deep Follow"
//! tags = { type = ["808"], genre = ["trap"], character = ["deep"] }
//! macros = [{ label = "Depth", param = "sub1_gain" }]
//! provenance = "code:wavelyne-authored"
//! # state = "T1NXVAEA…"     # a one-device preset's own device data, base64 (TASK-673)
//! [preset.set]                 # a chain's preset has [preset.chain.<device>] tables instead
//! sub1_gain = -6.0
//! ```
//!
//! ⛔ Two keys a preset may add (TASK-634, Phase M12's second libraries), each read by the gate:
//!
//! - `phrase = "vocal"` — **the material its job is for**, when the library's own phrase is not
//!   (a channel strip's vocal preset in a library whose phrase is the mix). Its render through
//!   that phrase is what rules 1 and 2 hold; rule 3 still hears it through the library's phrase
//!   beside every other preset ([`gate`]).
//! - `level = -6.0` — **a level change that is its job** (a utility's trim, its mid/side
//!   encode's), in dB: its window is that far from the dry phrase's loudness and narrower
//!   ([`gate::LEVEL_LU`]), never wider.
//!
//! ⚠ `state` is what a control cannot hold — a synth's matrix, drawn shapes, patterns, racks —
//! handed to the device's own `load_state` by [`Part::build`]; a blob the device refuses is
//! [`FactoryError::BadState`], never a preset played without it.
//!
//! Every control left out is its default. ⛔ **A value outside its control's range is refused,
//! never clamped**, and so is a control the device has not got — the rule recipe lines keep
//! (`crate::preset`), for the same reason: a clamped preset looks fine and sounds wrong.
//!
//! ## ⛔ Where the sounds come from (THE FLAGSHIP STANDARD rule 5)
//!
//! `provenance` is `midi-master-library@<tag>` (MIDI Master's library: since its crates came
//! into this workspace, [`LIBRARY_IN_TREE`]) or
//! `code:<generator>` (made here). Nothing else passes [`gate::provenance`] — no outside sample,
//! impulse response, wavetable or preset, whatever its licence.
//!
//! ⚠ Nothing here runs on the audio thread: a library is parsed once, off it, and a preset is
//! applied through the device's own `set_param`, like a recipe line.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::device::DeviceSpec;
use crate::registry;

pub mod gate;
pub mod phrase;

/// ⛔ **Every library this build ships**, by the id it is asked for and its file. ⚠ A file in
/// `presets/` that is not listed here ships nothing, so `every_library_file_is_listed` holds the
/// two together.
pub const FILES: &[(&str, &str)] = &[
    ("sub", include_str!("../presets/sub.toml")),
    ("width", include_str!("../presets/width.toml")),
    ("pair", include_str!("../presets/pair.toml")),
    // ⛔ Phase M12 (TASK-634): ten devices' libraries, composed and level-matched by
    // `scripts/presets/m12-libraries.mjs`.
    ("eq", include_str!("../presets/eq.toml")),
    ("resonance", include_str!("../presets/resonance.toml")),
    ("compressor", include_str!("../presets/compressor.toml")),
    (
        "bus_compressor",
        include_str!("../presets/bus_compressor.toml"),
    ),
    ("limiter", include_str!("../presets/limiter.toml")),
    ("multiband", include_str!("../presets/multiband.toml")),
    ("de_esser", include_str!("../presets/de_esser.toml")),
    ("gate", include_str!("../presets/gate.toml")),
    ("smart_gate", include_str!("../presets/smart_gate.toml")),
    (
        "transient_shaper",
        include_str!("../presets/transient_shaper.toml"),
    ),
    // ⛔ TASK-634's rest: three more, each preset heard through its own source's phrase.
    ("program_eq", include_str!("../presets/program_eq.toml")),
    (
        "channel_strip",
        include_str!("../presets/channel_strip.toml"),
    ),
    ("utility", include_str!("../presets/utility.toml")),
    // ⛔ Phase M13 (TASK-653): scripts/presets/m13a-libraries.mjs writes these eleven.
    ("tape", include_str!("../presets/tape.toml")),
    ("clipper", include_str!("../presets/clipper.toml")),
    ("chorus", include_str!("../presets/chorus.toml")),
    ("phaser", include_str!("../presets/phaser.toml")),
    ("flanger", include_str!("../presets/flanger.toml")),
    ("filter", include_str!("../presets/filter.toml")),
    (
        "voice_changer",
        include_str!("../presets/voice_changer.toml"),
    ),
    ("reverb", include_str!("../presets/reverb.toml")),
    ("plate", include_str!("../presets/plate.toml")),
    ("room", include_str!("../presets/room.toml")),
    ("echo_reverb", include_str!("../presets/echo_reverb.toml")),
    ("wavetable", include_str!("../presets/wavetable.toml")),
    // ⛔ Phase M13 (TASK-653): scripts/presets/m13b-libraries.mjs writes these four. The Shaper's
    // presets carry their drawn curves and the Stutter's their step patterns, as device data.
    ("shaper", include_str!("../presets/shaper.toml")),
    ("pitch_delay", include_str!("../presets/pitch_delay.toml")),
    ("lo_fi", include_str!("../presets/lo_fi.toml")),
    ("stutter", include_str!("../presets/stutter.toml")),
    // ⛔ Phase M13 (TASK-653): scripts/presets/m13c-libraries.mjs writes these three, the
    // saturators TASK-641 raised. Each preset is heard through the source its job is for; the
    // Saturator's carry their drawn LFO steps and convolution corners as device data.
    ("saturator", include_str!("../presets/saturator.toml")),
    ("drive", include_str!("../presets/drive.toml")),
    (
        "tube_saturator",
        include_str!("../presets/tube_saturator.toml"),
    ),
    // ⛔ Phase M13 (TASK-653): scripts/presets/m13d-libraries.mjs writes these two. A Tape Echo
    // rhythm preset carries its drawn taps, a Delay preset its drawn taps and its LFOs' steps.
    ("tape_echo", include_str!("../presets/tape_echo.toml")),
    ("delay", include_str!("../presets/delay.toml")),
    // ⛔ Phase M13 (TASK-653): scripts/presets/amp-libraries.mjs writes these four — the amp line
    // TASK-648 raised and Wavelyne Doubler's Voices mode, each preset heard through its source.
    // The Guitar Amp's that are wired otherwise carry their pedal order, as device data.
    ("guitar_amp", include_str!("../presets/guitar_amp.toml")),
    ("amp_head", include_str!("../presets/amp_head.toml")),
    ("cabinet", include_str!("../presets/cabinet.toml")),
    ("doubler", include_str!("../presets/doubler.toml")),
];

/// What can be wrong with a library.
#[derive(Clone, Debug, PartialEq)]
pub enum FactoryError {
    /// The file is not the TOML this module reads.
    Malformed {
        /// Which library.
        library: String,
        /// What the parser said.
        detail: String,
    },
    /// A preset names a device the roster has not got.
    UnknownDevice {
        /// The preset.
        preset: String,
        /// The type id it named.
        device: String,
    },
    /// A preset sets a control its device has not got.
    UnknownControl {
        /// The preset.
        preset: String,
        /// The device.
        device: String,
        /// The control id.
        control: String,
    },
    /// A preset's value lies outside its control's range — refused, never clamped.
    OutOfRange {
        /// The preset.
        preset: String,
        /// The control id.
        control: String,
        /// The value.
        value: f64,
        /// The range.
        range: (f64, f64),
    },
    /// ⛔ A preset's device data that its device refused (`StockDevice::load_state`) — never
    /// played without it, since a patch missing its matrix sounds like a different preset.
    BadState {
        /// The preset.
        preset: String,
        /// The device.
        device: String,
    },
}

impl fmt::Display for FactoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed { library, detail } => write!(f, "library {library}: {detail}"),
            Self::UnknownDevice { preset, device } => {
                write!(f, "{preset}: no device on the roster is called {device}")
            }
            Self::UnknownControl {
                preset,
                device,
                control,
            } => write!(f, "{preset}: {device} has no control {control}"),
            Self::OutOfRange {
                preset,
                control,
                value,
                range,
            } => write!(
                f,
                "{preset}: {control} = {value} is outside {} … {}",
                range.0, range.1
            ),
            Self::BadState { preset, device } => {
                write!(f, "{preset}: {device} refused the preset's data")
            }
        }
    }
}

/// ⛔ **Which test phrase a library is rendered through, and which loudness window it keeps.**
///
/// ⚠ Each window is its own phrase's integrated loudness ± [`gate::WINDOW_LU`] (rule 2), so a
/// library is level-matched to the material its devices are for. The four Phase M12 added
/// (TASK-634) sit at: Mix −18.5 LUFS, Master −13.5 LUFS, Vocal −17.6 LUFS, Drums −21.8 LUFS
/// (`gate::tests::each_phrase_sits_where_its_window_says`), and the three the channel strip's
/// sources added after them: Bass −17.9 LUFS, Guitar −21.2 LUFS, Keys −18.9 LUFS.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    /// Bass, 808 and kick: what a low-end device is for ([`phrase::low_end`]).
    LowEnd,
    /// A pad, a pluck and drums, both sides: what a stereo device is for ([`phrase::stereo`]).
    Stereo,
    /// A whole song's parts at mix level — drums, bass, chords and a sung line: what an EQ, a
    /// compressor or a resonance tamer on a track or a bus is for ([`phrase::mix`]).
    Mix,
    /// The same mix finished hot, peaking at −1 dBFS: what a limiter is for ([`phrase::master`]).
    Master,
    /// A sung line alone, its sibilants hard against its vowels: what a de-esser is for
    /// ([`phrase::vocal`]).
    Vocal,
    /// A drum kit in a room — ghost notes, tom tails, a crash and the room's own noise between the
    /// hits: what a gate and a transient shaper are for ([`phrase::drums`]).
    Drums,
    /// ⛔ A fingered bass guitar, direct: what a channel strip's bass presets are for
    /// ([`phrase::bass`]; TASK-634, Phase M12's second libraries).
    Bass,
    /// A clean electric guitar strummed, double-tracked left and right: what its guitar presets
    /// are for ([`phrase::guitar`]).
    Guitar,
    /// A piano — the left hand's roots, the right hand's chords and a melody: what its keys
    /// presets are for ([`phrase::keys`]).
    Keys,
    /// ⛔ **Notes, not audio: what an instrument is for** (TASK-673) — a bass line, held chords,
    /// a lead line and a staccato run over MIDI 28–96 ([`phrase::INSTRUMENT`]), played into a
    /// silent input. Its window is absolute ([`gate::INSTRUMENT_LUFS`]), since there is no dry
    /// audio to match.
    Instrument,
    /// ⛔ **A one-shot hit played across the keys** (TASK-673) — the instrument phrase's notes,
    /// its level held by sample peak ([`gate::PERCUSSIVE_PEAK_DB`]) the way one-shots are matched,
    /// and proved a one-shot by the gate ([`gate::one_shot_fall_db`]) — never trusted on its tag.
    /// ⚠ Given per preset (`category = "percussive"`) inside an instrument's library.
    Percussive,
}

impl Category {
    /// Whether it plays its devices notes rather than audio.
    #[must_use]
    pub const fn plays_notes(self) -> bool {
        matches!(self, Self::Instrument | Self::Percussive)
    }
}

/// A preset's description, so the browser can be searched.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Tags {
    /// What it is for — `808`, `bass`, `pad`, `bus`.
    #[serde(rename = "type", default)]
    pub kind: Vec<String>,
    /// Which music.
    #[serde(default)]
    pub genre: Vec<String>,
    /// How it sounds.
    #[serde(default)]
    pub character: Vec<String>,
}

/// One of a preset's quick controls: a label of ours over one of its device's controls.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Macro {
    /// What the browser calls it.
    pub label: String,
    /// The control it moves.
    pub param: String,
    /// In a chain's preset, which device's control.
    #[serde(default)]
    pub device: Option<String>,
}

/// One device's part of a preset: its controls, by id, every other at its default.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// The roster type id.
    pub type_id: String,
    /// Control id → value.
    pub set: Vec<(String, f64)>,
    /// ⛔ **The device's own data** (`StockDevice::load_state`) — what a control cannot hold: a
    /// synth's modulation matrix, its drawn shapes, its patterns, its racks. Empty for a device
    /// whose sound is its controls alone. Written in the file as `state = "<base64>"`.
    pub state: Vec<u8>,
}

impl Part {
    /// ⛔ **The part's device, built and handed its values and its data** — the one way a
    /// preset is made into sound (the gate's render, and the app's preview).
    ///
    /// # Errors
    /// [`Part::values`]'s errors, [`FactoryError::UnknownDevice`], or
    /// [`FactoryError::BadState`] when the device refuses the data.
    pub fn build(
        &self,
        preset: &str,
        rate: f64,
        max_block: usize,
    ) -> Result<Box<dyn crate::device::StockDevice>, FactoryError> {
        let values = self.values(preset)?;
        let mut device =
            registry::build_with(&self.type_id, &values, rate, max_block).ok_or_else(|| {
                FactoryError::UnknownDevice {
                    preset: preset.to_owned(),
                    device: self.type_id.clone(),
                }
            })?;
        if !self.state.is_empty() && !device.load_state(&self.state) {
            return Err(FactoryError::BadState {
                preset: preset.to_owned(),
                device: self.type_id.clone(),
            });
        }
        Ok(device)
    }

    /// ⛔ **The part as `(index, value)` pairs its device takes** — every id found and every value
    /// in its range, or the first that is not.
    ///
    /// # Errors
    /// [`FactoryError::UnknownDevice`], [`FactoryError::UnknownControl`] or
    /// [`FactoryError::OutOfRange`], naming the preset.
    pub fn values(&self, preset: &str) -> Result<Vec<(usize, f64)>, FactoryError> {
        let spec = self.spec(preset)?;
        self.set
            .iter()
            .map(|(id, value)| {
                let index = spec
                    .index_of(id)
                    .ok_or_else(|| FactoryError::UnknownControl {
                        preset: preset.to_owned(),
                        device: self.type_id.clone(),
                        control: id.clone(),
                    })?;
                let param = &spec.params[index];
                if !value.is_finite() || *value < param.min || *value > param.max {
                    return Err(FactoryError::OutOfRange {
                        preset: preset.to_owned(),
                        control: id.clone(),
                        value: *value,
                        range: (param.min, param.max),
                    });
                }
                Ok((index, *value))
            })
            .collect()
    }

    /// The device's spec.
    ///
    /// # Errors
    /// [`FactoryError::UnknownDevice`] when the roster has none of that id.
    pub fn spec(&self, preset: &str) -> Result<&'static DeviceSpec, FactoryError> {
        registry::find(&self.type_id).ok_or_else(|| FactoryError::UnknownDevice {
            preset: preset.to_owned(),
            device: self.type_id.clone(),
        })
    }
}

/// ⛔ **One factory preset.**
#[derive(Clone, Debug, PartialEq)]
pub struct FactoryPreset {
    /// Its name — ours, through the clean-room list.
    pub name: String,
    /// Its description.
    pub tags: Tags,
    /// Its quick controls.
    pub macros: Vec<Macro>,
    /// Where it came from.
    pub provenance: String,
    /// Each device's part, in chain order (one for a single device).
    pub parts: Vec<Part>,
    /// ⛔ The phrase its job is for, when it is not its library's ([`gate`]'s rules 1 and 2).
    pub phrase: Option<Category>,
    /// ⛔ A level change that is its job, dB ([`gate::LEVEL_LU`]).
    pub level: Option<f64>,
    /// ⛔ Its own category where it is measured otherwise than its library (TASK-673: a
    /// one-shot in an instrument's library, `category = "percussive"`); `None` is the library's.
    pub category: Option<Category>,
}

impl FactoryPreset {
    /// The category it is measured by: its own, or its library's.
    #[must_use]
    pub fn category_in(&self, library: &Library) -> Category {
        self.category.unwrap_or(library.category)
    }
}

/// ⛔ **One library: a device's (or a chain's) factory presets.**
#[derive(Clone, Debug, PartialEq)]
pub struct Library {
    /// What it is asked for by — a type id, or a chain's own name.
    pub id: String,
    /// Its test phrase and loudness window.
    pub category: Category,
    /// The devices a preset's parts run through, in order.
    pub chain: Vec<String>,
    /// The presets, in the file's order.
    pub presets: Vec<FactoryPreset>,
}

/// The file's shape, before it is checked.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    library: Head,
    #[serde(default)]
    preset: Vec<RawPreset>,
}

/// The `[library]` table.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Head {
    device: String,
    category: Category,
    #[serde(default)]
    chain: Vec<String>,
}

/// One `[[preset]]` table.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPreset {
    name: String,
    #[serde(default)]
    tags: Tags,
    #[serde(default)]
    macros: Vec<Macro>,
    #[serde(default)]
    provenance: String,
    #[serde(default)]
    set: BTreeMap<String, f64>,
    #[serde(default)]
    chain: BTreeMap<String, BTreeMap<String, f64>>,
    #[serde(default)]
    phrase: Option<Category>,
    #[serde(default)]
    level: Option<f64>,
    /// A one-device preset's device data, base64 (RFC 4648, padded).
    #[serde(default)]
    state: String,
    /// Its own category, where it differs from its library's (a one-shot in an instrument's).
    #[serde(default)]
    category: Option<Category>,
}

/// ⛔ **Base64 (RFC 4648's alphabet, padded) to bytes**, or `None` for anything else — a
/// preset's device data is a third smaller written this way than in hex.
fn base64(text: &str) -> Option<Vec<u8>> {
    let digit = |c: u8| -> Option<u32> {
        Some(u32::from(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        }))
    };
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for (at, quad) in bytes.chunks_exact(4).enumerate() {
        let last = at + 1 == bytes.len() / 4;
        let pad = quad.iter().rev().take_while(|c| **c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut word = 0u32;
        for c in &quad[..4 - pad] {
            word = (word << 6) | digit(*c)?;
        }
        word <<= 6 * pad;
        let three = word.to_be_bytes();
        out.extend_from_slice(&three[1..4 - pad]);
    }
    Some(out)
}

/// ⛔ **A library from its file's text.** ⚠ A chain's preset that leaves out a device of the
/// chain gives it an empty part — that device at its defaults — rather than skipping it.
///
/// # Errors
/// [`FactoryError::Malformed`] for a file that is not this shape, or a chain preset naming a
/// device outside its chain.
pub fn parse(id: &str, text: &str) -> Result<Library, FactoryError> {
    let malformed = |detail: String| FactoryError::Malformed {
        library: id.to_owned(),
        detail,
    };
    let file: File = toml::from_str(text).map_err(|error| malformed(error.to_string()))?;
    let single = file.library.chain.is_empty();
    let chain = if single {
        vec![file.library.device.clone()]
    } else {
        file.library.chain
    };
    let mut presets = Vec::with_capacity(file.preset.len());
    for raw in file.preset {
        let parts = if single {
            if !raw.chain.is_empty() {
                return Err(malformed(format!(
                    "{}: a one-device library sets [preset.set], not a chain",
                    raw.name
                )));
            }
            let state = base64(raw.state.trim())
                .ok_or_else(|| malformed(format!("{}: its state is not base64", raw.name)))?;
            vec![Part {
                type_id: chain[0].clone(),
                set: raw.set.into_iter().collect(),
                state,
            }]
        } else {
            if !raw.state.is_empty() {
                return Err(malformed(format!(
                    "{}: a chain's preset carries no device data",
                    raw.name
                )));
            }
            if !raw.set.is_empty() {
                return Err(malformed(format!(
                    "{}: a chain's preset sets [preset.chain.<device>]",
                    raw.name
                )));
            }
            if let Some(stray) = raw.chain.keys().find(|device| !chain.contains(device)) {
                return Err(malformed(format!(
                    "{}: {stray} is not in the chain",
                    raw.name
                )));
            }
            chain
                .iter()
                .map(|device| Part {
                    type_id: device.clone(),
                    set: raw
                        .chain
                        .get(device)
                        .map(|set| set.iter().map(|(k, v)| (k.clone(), *v)).collect())
                        .unwrap_or_default(),
                    state: Vec::new(),
                })
                .collect()
        };
        if raw.level.is_some_and(|db| !db.is_finite() || db == 0.0) {
            return Err(malformed(format!(
                "{}: a declared level is a change, in dB",
                raw.name
            )));
        }
        // ⚠ A preset's own category plays the same notes as its library's, or the library's
        // phrase would not be what it was measured by.
        if let Some(own) = raw.category {
            if !(own.plays_notes() && file.library.category.plays_notes()) {
                return Err(malformed(format!(
                    "{}: a preset's own category plays notes, in a library that plays notes",
                    raw.name
                )));
            }
        }
        presets.push(FactoryPreset {
            name: raw.name,
            tags: raw.tags,
            macros: raw.macros,
            provenance: raw.provenance,
            parts,
            phrase: raw.phrase,
            level: raw.level,
            category: raw.category,
        });
    }
    Ok(Library {
        id: file.library.device,
        category: file.library.category,
        chain,
        presets,
    })
}

/// ⛔ **Every library, parsed — or the first that would not parse.** Off the audio thread.
///
/// # Errors
/// The first [`FactoryError`] any built-in file has.
pub fn load() -> Result<Vec<Library>, FactoryError> {
    FILES.iter().map(|(id, text)| parse(id, text)).collect()
}

/// ⛔ **Every library this build ships**, parsed once. ⚠ A built-in file that will not parse
/// is a bug the gate catches (`the_preset_gate.rs` calls [`load`]); here it ships no library
/// rather than a panic in the browser.
#[must_use]
pub fn libraries() -> &'static [Library] {
    static LIBRARIES: OnceLock<Vec<Library>> = OnceLock::new();
    LIBRARIES.get_or_init(|| load().unwrap_or_default())
}

/// The library asked for by `id`, if this build ships one.
#[must_use]
pub fn library(id: &str) -> Option<&'static Library> {
    libraries().iter().find(|library| library.id == id)
}

/// ⛔ **The library a library-sourced preset names**: Freally MIDI Master's instrument library,
/// whose crates are in this workspace since 2026-12-04 (`crates/midi-master/library`). It was
/// once a tag of MIDI Master's own repository (`shared-v31` for Wavelyne Wavetable's library);
/// that repository is private and is to go once its work is all here, so a preset names the
/// library it is built against, in this tree (the legal check of 2026-12-07, c12).
pub const LIBRARY_IN_TREE: &str = "in-tree";

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ c12 (the legal check of 2026-12-07): every library-sourced preset names the library in
    /// this tree, never a tag of a repository the public can't read.
    #[test]
    fn a_library_preset_names_the_library_in_this_tree() {
        let mut stale = Vec::new();
        for library in load().expect("every built-in library parses") {
            for preset in &library.presets {
                if let Some(tag) = preset.provenance.strip_prefix("midi-master-library@") {
                    if tag != LIBRARY_IN_TREE {
                        stale.push(format!("{} · {}: {tag}", library.id, preset.name));
                    }
                }
            }
        }
        assert!(
            stale.is_empty(),
            "{} preset(s) name another library: {:?}",
            stale.len(),
            &stale[..stale.len().min(3)]
        );
    }

    #[test]
    fn every_built_in_library_parses_and_every_value_is_in_range() {
        let libraries = load().expect("every built-in library parses");
        assert_eq!(libraries.len(), FILES.len());
        for library in &libraries {
            for preset in &library.presets {
                for part in &preset.parts {
                    part.values(&preset.name)
                        .unwrap_or_else(|error| panic!("{}: {error}", library.id));
                }
            }
        }
    }

    /// ⛔⛔ **No preset sets a retired control, and no macro moves one** (the owner, 2026-12-05:
    /// no live patent in any app; `ParamSpec::retired`). A preset that set one would carry a
    /// value nothing reads; a macro on one would be a knob in the browser that does nothing.
    #[test]
    fn no_preset_sets_or_moves_a_retired_control() {
        let mut found = Vec::new();
        for library in load().expect("every built-in library parses") {
            for preset in &library.presets {
                for part in &preset.parts {
                    let spec = part.spec(&preset.name).expect("on the roster");
                    for id in part.set.iter().map(|(id, _)| id) {
                        if spec.index_of(id).is_some_and(|at| spec.params[at].retired) {
                            found.push(format!("{} · {} sets {id}", library.id, preset.name));
                        }
                    }
                }
                for one in &preset.macros {
                    let owner = one
                        .device
                        .as_deref()
                        .or_else(|| preset.parts.first().map(|part| part.type_id.as_str()));
                    let spec = owner.and_then(crate::registry::find);
                    if spec
                        .and_then(|spec| spec.index_of(&one.param).map(|at| spec.params[at]))
                        .is_some_and(|param| param.retired)
                    {
                        found.push(format!(
                            "{} · {}: the macro {} moves {}",
                            library.id, preset.name, one.label, one.param
                        ));
                    }
                }
            }
        }
        assert!(
            found.is_empty(),
            "{} found:
{}",
            found.len(),
            found.join(
                "
"
            )
        );
    }

    /// ⛔ The libraries' folder and [`FILES`] hold the same files: one dropped in the folder and
    /// not listed would ship nothing, and nothing else would say so.
    #[test]
    fn every_library_file_is_listed() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("presets");
        let mut on_disk: Vec<String> = std::fs::read_dir(folder)
            .expect("the presets folder")
            .filter_map(|entry| {
                let name = entry.ok()?.file_name().into_string().ok()?;
                name.strip_suffix(".toml").map(str::to_owned)
            })
            .collect();
        on_disk.sort();
        let mut listed: Vec<String> = FILES.iter().map(|(id, _)| (*id).to_owned()).collect();
        listed.sort();
        assert_eq!(on_disk, listed);
    }

    #[test]
    fn a_value_out_of_range_or_a_control_it_has_not_got_is_refused_never_clamped() {
        let text = r#"
            [library]
            device = "utility"
            category = "stereo"
            [[preset]]
            name = "Too Loud"
            provenance = "code:test"
            [preset.set]
            gain = 400.0
        "#;
        let library = parse("t", text).expect("it parses");
        let error = library.presets[0].parts[0].values("Too Loud").unwrap_err();
        assert!(matches!(error, FactoryError::OutOfRange { .. }), "{error}");

        let text = text.replace("gain = 400.0", "loudness = 1.0");
        let library = parse("t", &text).expect("it parses");
        let error = library.presets[0].parts[0].values("Too Loud").unwrap_err();
        assert!(
            matches!(error, FactoryError::UnknownControl { .. }),
            "{error}"
        );
    }

    #[test]
    fn a_chain_preset_runs_every_device_of_its_chain_in_order() {
        let text = r#"
            [library]
            device = "two"
            category = "stereo"
            chain = ["utility", "eq"]
            [[preset]]
            name = "Both"
            provenance = "code:test"
            [preset.chain.eq]
            [preset.chain.utility]
            gain = -3.0
        "#;
        let library = parse("two", text).expect("it parses");
        let parts = &library.presets[0].parts;
        assert_eq!(parts[0].type_id, "utility");
        assert_eq!(parts[1].type_id, "eq");
        assert_eq!(parts[0].set, vec![("gain".to_owned(), -3.0)]);
        assert!(parts[1].set.is_empty());

        let stray = text.replace("[preset.chain.eq]", "[preset.chain.compressor]");
        assert!(matches!(
            parse("two", &stray),
            Err(FactoryError::Malformed { .. })
        ));
    }

    /// ⛔ A preset's own phrase and its declared level are read; a level of nothing is refused.
    #[test]
    fn a_presets_own_phrase_and_declared_level_are_read() {
        let text =
            "[library]\ndevice = \"utility\"\ncategory = \"mix\"\n[[preset]]\nname = \"Trim\"\n\
                    phrase = \"keys\"\nlevel = -6.0\n[preset.set]\ngain = -6.0\n";
        let library = parse("t", text).expect("it parses");
        assert_eq!(library.presets[0].phrase, Some(Category::Keys));
        assert_eq!(library.presets[0].level, Some(-6.0));
        assert!(matches!(
            parse("t", &text.replace("level = -6.0", "level = 0.0")),
            Err(FactoryError::Malformed { .. })
        ));
        assert!(matches!(
            parse("t", &text.replace("\"keys\"", "\"kazoo\"")),
            Err(FactoryError::Malformed { .. })
        ));
    }

    /// Bytes as padded base64, for the tests' own files.
    fn to_base64(bytes: &[u8]) -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let word = chunk
                .iter()
                .enumerate()
                .fold(0u32, |w, (at, b)| w | (u32::from(*b) << (16 - 8 * at)));
            for at in 0..4 {
                if at <= chunk.len() {
                    out.push(char::from(
                        ALPHABET[((word >> (18 - 6 * at)) & 63) as usize],
                    ));
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    #[test]
    fn base64_reads_every_padding_and_refuses_what_is_not_it() {
        for bytes in [&b""[..], b"O", b"OS", b"OSW", b"OSWT\x01\x00"] {
            assert_eq!(base64(&to_base64(bytes)).as_deref(), Some(bytes));
        }
        for bad in ["QQ", "QQ=", "Q===", "QQ==QQ==", "QQ!=", "a b="] {
            assert_eq!(base64(bad), None, "{bad:?}");
        }
    }

    /// ⛔⛔ TASK-673: **a preset carries its device's own data**, the device is built with it,
    /// and a blob its device refuses is refused, never played without it.
    #[test]
    fn a_preset_carries_its_device_data_and_a_blob_its_device_refuses_is_refused() {
        use wavelyne_wavetable::modulation::{Matrix, Slot, SourceId};
        use wavelyne_wavetable::state::PatchState;

        let spec = registry::find("wavetable").expect("on the roster");
        let cutoff = spec.index_of("filter1_cutoff").expect("a control");
        let patch = PatchState {
            matrix: Matrix::new(vec![Slot::new(
                SourceId::MACRO1,
                u16::try_from(cutoff).expect("small"),
                0.5,
            )])
            .expect("a matrix"),
            ..PatchState::default()
        };
        let blob = patch.encode();
        let file = |state: &str| {
            format!(
                "[library]\ndevice = \"wavetable\"\ncategory = \"instrument\"\n[[preset]]\n\
                 name = \"Data\"\nprovenance = \"code:test\"\nstate = \"{state}\"\n[preset.set]\n\
                 filter1_on = 1.0\n"
            )
        };
        let library = parse("wavetable", &file(&to_base64(&blob))).expect("it parses");
        assert_eq!(library.category, Category::Instrument);
        let part = &library.presets[0].parts[0];
        assert_eq!(part.state, blob);
        let device = part.build("Data", 48_000.0, 512).expect("it builds");
        assert_eq!(device.recipe_leaves_out(), Some("wavetablePatch"));

        // Not base64: the file is malformed.
        assert!(matches!(
            parse("wavetable", &file("not base64!")),
            Err(FactoryError::Malformed { .. })
        ));
        // Base64 of a blob the device refuses: refused when it is built.
        let refused =
            parse("wavetable", &file(&to_base64(b"OSWT\x09\x00\x00\x00"))).expect("it parses");
        assert!(matches!(
            refused.presets[0].parts[0].build("Data", 48_000.0, 512),
            Err(FactoryError::BadState { .. })
        ));
        // A chain's preset carries none.
        let chain = "[library]\ndevice = \"two\"\ncategory = \"stereo\"\nchain = [\"utility\"]\n\
                     [[preset]]\nname = \"x\"\nstate = \"QQ==\"\n";
        assert!(matches!(
            parse("two", chain),
            Err(FactoryError::Malformed { .. })
        ));
    }

    #[test]
    fn a_field_this_module_does_not_read_is_refused() {
        let text = "[library]\ndevice = \"utility\"\ncategory = \"stereo\"\n[[preset]]\nname = \"x\"\nauthor = \"someone\"\n";
        assert!(matches!(
            parse("t", text),
            Err(FactoryError::Malformed { .. })
        ));
    }
}
