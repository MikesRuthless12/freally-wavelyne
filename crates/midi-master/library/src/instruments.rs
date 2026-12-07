//! **The producer's own instrument library, shared by every Freally product on
//! the machine** (tag `shared-v11`): their favourite instruments, their own
//! samples, the drum kits they made of them and their sampler sounds — one
//! versioned, bounded file that each product reads and writes the same way.
//!
//! ▶ **Why: Freally Flipcopy (its TASK-083L; the owner's instruction 48:**
//! *"can we just import my library … so that way i can have the same library
//! for all my standalone's/plugins?"*). MIDI Master's instruments are already
//! the same library (this crate); what the producer adds to it is theirs, and
//! it lives in one file in a folder all the products share
//! ([`family_dir`]).
//!
//! ⛔ **Untrusted on every read.** Another product, an older or newer build, or
//! a hand edit may have written it. [`parse`] never panics, bounds the file and
//! every list, re-validates every entry (names, ids, paths, numbers) and drops
//! — and counts — what does not hold; a file that is not this format loads
//! empty, with a sentence ([`LoadProblem::sentence`]), never an error mid-copy.
//! A preset id this build does not know is **kept**, shown as *not in this
//! version* ([`Favourite::in_this_version`]), because a newer sibling may know
//! it.
//!
//! ⛔ **Paths are checked lexically here** — absolute, no NUL, never a network
//! (UNC) path, within a byte bound. Whether the file is still there, local and
//! decodable is the product's to check when a sample is added and whenever it
//! is used: this crate never touches the filesystem, except behind the
//! off-by-default `fs` feature ([`load`], [`save`]).
//!
//! ⚠ **A pure addition**: nothing that exists calls it.

use std::collections::BTreeMap;
#[cfg(feature = "fs")]
use std::path::Path;
use std::path::PathBuf;

use engine::pattern::Lane;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::drumkit::Machine;
use crate::pad_tweaks::PadTweaks;
use crate::sampled::SamplerSettings;

/// The file's format. A file of a newer one loads empty and is never written.
pub const FORMAT_VERSION: u16 = 1;
/// The file's name, in [`family_dir`].
pub const FILE_NAME: &str = "instruments.json";
/// The most bytes of the file read.
pub const MAX_FILE_BYTES: usize = 1 << 20;
/// MIDI Master's own bound on favourites (`plugin/src/favourites.rs`).
pub const MAX_FAVOURITES: usize = 500;
pub const MAX_SAMPLES: usize = 1_000;
pub const MAX_KITS: usize = 64;
pub const MAX_SAMPLERS: usize = 256;
pub const MAX_NAME_CHARS: usize = 80;
pub const MAX_ID_CHARS: usize = 64;
pub const MAX_PATH_BYTES: usize = 4_096;

/// The folder every Freally product on the machine shares, under the
/// platform's data folder `base` (`dirs::data_dir()` in a product):
/// `Freally`, lower-cased on Linux.
pub fn family_dir(base: &std::path::Path) -> PathBuf {
    // ⚠ One spelling, lower-cased on Linux (that platform's convention for data folders), so the
    // family word is written only as it is spelled.
    const FAMILY: &str = "Freally";
    if cfg!(target_os = "linux") {
        base.join(FAMILY.to_lowercase())
    } else {
        base.join(FAMILY)
    }
}

/// A starred instrument.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Favourite {
    /// A library instrument, by its address (`library::format_id`).
    Preset {
        id: String,
    },
    DrumMachine {
        machine: Machine,
    },
    Sample {
        sample: String,
    },
    Kit {
        kit: String,
    },
    Sampler {
        sampler: String,
    },
}

impl Favourite {
    /// Whether this build has it. ⛔ A preset this version lacks is kept and
    /// shown greyed — never dropped, never an error.
    pub fn in_this_version(&self) -> bool {
        match self {
            Favourite::Preset { id } => crate::library::parse_id(id).is_some(),
            _ => true,
        }
    }
}

/// The note a sample sounds at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RootNote {
    pub note: u8,
    /// −50..=50.
    pub cents: i8,
    /// Set by the producer, not read from the sample's pitch.
    pub set_by_producer: bool,
}

/// One of the producer's samples, by its path — never its audio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnSample {
    pub id: String,
    pub path: String,
    pub name: String,
    /// Of the file's bytes when it was added (lower-case hex), to tell a moved
    /// file from a replaced one.
    #[serde(default)]
    pub hash: Option<String>,
    pub sample_rate: u32,
    pub frames: u32,
    #[serde(default)]
    pub root: Option<RootNote>,
}

/// A drum kit of the producer's one-shots: a sample per drum lane.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnKit {
    pub id: String,
    pub name: String,
    /// Lane → sample id, and how it is shaped.
    pub pads: BTreeMap<Lane, KitPad>,
}

/// A kit's pad: which sample, and its tweaks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KitPad {
    pub sample: String,
    #[serde(default)]
    pub tweaks: PadTweaks,
}

/// A sampler sound: one sample across the keyboard, and its controls.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnSampler {
    pub id: String,
    pub name: String,
    pub sample: String,
    #[serde(default)]
    pub settings: SamplerSettings,
}

/// The whole file.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InstrumentLibrary {
    pub version: u16,
    pub favourites: Vec<Favourite>,
    pub samples: Vec<OwnSample>,
    pub kits: Vec<OwnKit>,
    pub samplers: Vec<OwnSampler>,
}

/// Why a file loaded as it did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadProblem {
    TooLarge {
        bytes: usize,
    },
    Corrupt(String),
    /// A newer product wrote it: read nothing, write nothing.
    Newer {
        found: u16,
    },
    /// Entries that did not hold, left out.
    Dropped {
        entries: usize,
    },
}

impl LoadProblem {
    /// What the product says (in English: the products translate by kind).
    pub fn sentence(&self) -> String {
        match self {
            LoadProblem::TooLarge { bytes } => {
                format!("The instrument library is {bytes} bytes, too large to read, so it was left as it is.")
            }
            LoadProblem::Corrupt(why) => {
                format!("The instrument library could not be read ({why}), so it starts empty.")
            }
            LoadProblem::Newer { found } => format!(
                "The instrument library was written by a newer Freally product (format {found}), so it was left as it is."
            ),
            LoadProblem::Dropped { entries } => {
                format!("{entries} entries of the instrument library did not hold and were left out.")
            }
        }
    }
}

/// A file, read.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    pub library: InstrumentLibrary,
    pub problem: Option<LoadProblem>,
    /// Whether this build may write it back: not over a newer format.
    pub writable: bool,
}

/// A name: trimmed, control characters out, bounded; empty is no name.
fn clean_name(name: &str) -> Option<String> {
    let clean: String = name
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
        .collect();
    let clean = clean.trim().to_owned();
    (!clean.is_empty()).then_some(clean)
}

/// An id: 1..=64 of `[A-Za-z0-9_.-]`.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_CHARS
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

/// A path, lexically: absolute, no NUL, never a network path, bounded.
pub fn valid_path(path: &str) -> bool {
    if path.is_empty() || path.len() > MAX_PATH_BYTES || path.contains('\0') {
        return false;
    }
    // ⛔ a UNC path's mere `stat` is a network request with the producer's
    // credentials — and either separator makes one: Windows reads
    // `/\server\share` as `\\server\share` (found by the RC mark, 2026-11-12)
    let separator = |at: usize| matches!(path.as_bytes().get(at), Some(b'\\' | b'/'));
    let unc = separator(0) && separator(1);
    let absolute = path.starts_with('/')
        || (path.len() >= 3
            && path.as_bytes()[0].is_ascii_alphabetic()
            && path.as_bytes()[1] == b':'
            && matches!(path.as_bytes()[2], b'\\' | b'/'));
    absolute && !unc
}

fn valid_sample(s: &mut OwnSample) -> bool {
    let Some(name) = clean_name(&s.name) else {
        return false;
    };
    s.name = name;
    if let Some(hash) = &s.hash {
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            s.hash = None;
        }
    }
    if let Some(root) = &mut s.root {
        root.note = root.note.min(127);
        root.cents = root.cents.clamp(-50, 50);
    }
    valid_id(&s.id)
        && valid_path(&s.path)
        && (8_000..=384_000).contains(&s.sample_rate)
        && s.frames > 0
}

/// Each element of `list` that deserialises and holds, at most `max`; the
/// count of those that did not.
fn take<T: for<'de> Deserialize<'de>>(
    list: Option<&Value>,
    max: usize,
    mut holds: impl FnMut(&mut T) -> bool,
    dropped: &mut usize,
) -> Vec<T> {
    let Some(Value::Array(items)) = list else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        // ⚠ Read in place: `from_value` took the entry by value, a deep copy
        // of every entry on every read.
        match T::deserialize(item) {
            Ok(mut entry) if out.len() < max => {
                if holds(&mut entry) {
                    out.push(entry);
                } else {
                    *dropped += 1;
                }
            }
            _ => *dropped += 1,
        }
    }
    out
}

/// ⛔ **A kit the library can keep**: a name and an id that hold, and only the
/// pads whose lane is a drum and whose sample the library holds, their tweaks
/// clamped. Answers how many pads it let go, or why the kit does not hold.
/// One rule for the reader and for [`apply`], like [`holds`]: nothing is
/// written that the next read would drop.
fn tidy_kit(kit: &mut OwnKit, samples: &[OwnSample]) -> Result<usize, &'static str> {
    kit.name = clean_name(&kit.name).ok_or("A kit needs a name.")?;
    if !valid_id(&kit.id) {
        return Err("That kit's id does not hold.");
    }
    let before = kit.pads.len();
    kit.pads.retain(|lane, pad| {
        engine::midi::gm_drum_note(*lane) != 0 && samples.iter().any(|s| s.id == pad.sample)
    });
    for pad in kit.pads.values_mut() {
        pad.tweaks = pad.tweaks.clamped();
    }
    Ok(before - kit.pads.len())
}

/// ⛔ **A sampler sound the library can keep**: a name, an id and a sample the
/// library holds, its settings clamped — [`tidy_kit`]'s rule for one sample.
fn tidy_sampler(sampler: &mut OwnSampler, samples: &[OwnSample]) -> Result<(), &'static str> {
    sampler.name = clean_name(&sampler.name).ok_or("A sampler sound needs a name.")?;
    if !valid_id(&sampler.id) || !samples.iter().any(|s| s.id == sampler.sample) {
        return Err("That sampler sound's entry does not hold.");
    }
    sampler.settings = sampler.settings.clamped();
    Ok(())
}

/// An empty library of this format, read with `problem`.
fn empty_library(problem: Option<LoadProblem>, writable: bool) -> Loaded {
    Loaded {
        library: InstrumentLibrary {
            version: FORMAT_VERSION,
            ..InstrumentLibrary::default()
        },
        problem,
        writable,
    }
}

/// **Read a library file.** Never panics; every entry re-validated; a file
/// that is not this format is empty, with its reason.
pub fn parse(bytes: &[u8]) -> Loaded {
    if bytes.len() > MAX_FILE_BYTES {
        return empty_library(Some(LoadProblem::TooLarge { bytes: bytes.len() }), false);
    }
    let value: Value = match serde_json::from_slice(bytes) {
        Ok(Value::Object(map)) => Value::Object(map),
        Ok(_) => {
            return empty_library(Some(LoadProblem::Corrupt("not an object".to_owned())), true)
        }
        Err(e) => return empty_library(Some(LoadProblem::Corrupt(e.to_string())), true),
    };
    let found = value
        .get("version")
        .and_then(Value::as_u64)
        .map_or(0, |v| u16::try_from(v).unwrap_or(u16::MAX));
    if found > FORMAT_VERSION {
        return empty_library(Some(LoadProblem::Newer { found }), false);
    }
    let mut dropped = 0;
    let samples: Vec<OwnSample> = take(
        value.get("samples"),
        MAX_SAMPLES,
        valid_sample,
        &mut dropped,
    );
    let mut pads_dropped = 0;
    let kits: Vec<OwnKit> = take(
        value.get("kits"),
        MAX_KITS,
        |k: &mut OwnKit| match tidy_kit(k, &samples) {
            Ok(pads) => {
                pads_dropped += pads;
                true
            }
            Err(_) => false,
        },
        &mut dropped,
    );
    dropped += pads_dropped;
    let samplers: Vec<OwnSampler> = take(
        value.get("samplers"),
        MAX_SAMPLERS,
        |s: &mut OwnSampler| tidy_sampler(s, &samples).is_ok(),
        &mut dropped,
    );
    let favourites: Vec<Favourite> = take(
        value.get("favourites"),
        MAX_FAVOURITES,
        |f: &mut Favourite| holds(f, &samples, &kits, &samplers),
        &mut dropped,
    );
    Loaded {
        library: InstrumentLibrary {
            version: FORMAT_VERSION,
            favourites,
            samples,
            kits,
            samplers,
        },
        problem: (dropped > 0).then_some(LoadProblem::Dropped { entries: dropped }),
        writable: true,
    }
}

/// The file's bytes: deterministic, readable.
pub fn to_json(library: &InstrumentLibrary) -> Vec<u8> {
    let mut out = serde_json::to_vec_pretty(library).unwrap_or_default();
    out.push(b'\n');
    out
}

/// One change to the library — applied to the file as it is on disk, so two
/// products changing it at once lose neither change.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    Star(Favourite),
    Unstar(Favourite),
    PutSample(OwnSample),
    RemoveSample(String),
    PutKit(OwnKit),
    RemoveKit(String),
    PutSampler(OwnSampler),
    RemoveSampler(String),
}

/// **Why an edit was refused** — by kind, so each product says it in its
/// own words; [`Refusal::sentence`] is the English.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// A list is at its bound.
    Full(String),
    /// The entry does not hold: a name, an id, or a sample it names.
    BadEntry(String),
    /// A newer product wrote the file, or it is too large to read: it is
    /// left as it is.
    LeftAlone(String),
    /// The file could not be written.
    Unwritable(String),
}

impl Refusal {
    /// What the product says (in English: the products translate by kind).
    pub fn sentence(&self) -> &str {
        match self {
            Refusal::Full(s)
            | Refusal::BadEntry(s)
            | Refusal::LeftAlone(s)
            | Refusal::Unwritable(s) => s,
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.sentence())
    }
}

/// ⛔ **A favourite the library can keep**: a preset's address within
/// [`MAX_ID_CHARS`], or a sample, kit or sampler sound the library holds. The
/// reader drops one that does not hold, and [`apply`] refuses to star it — one
/// rule, so nothing is written that the next read would drop.
fn holds(
    favourite: &Favourite,
    samples: &[OwnSample],
    kits: &[OwnKit],
    samplers: &[OwnSampler],
) -> bool {
    match favourite {
        Favourite::Preset { id } => !id.is_empty() && id.len() <= MAX_ID_CHARS,
        Favourite::DrumMachine { .. } => true,
        Favourite::Sample { sample } => samples.iter().any(|s| &s.id == sample),
        Favourite::Kit { kit } => kits.iter().any(|k| &k.id == kit),
        Favourite::Sampler { sampler } => samplers.iter().any(|s| &s.id == sampler),
    }
}

fn bad(why: &str) -> Refusal {
    Refusal::BadEntry(why.to_owned())
}

/// **Apply one edit**, held to the bounds.
pub fn apply(library: &mut InstrumentLibrary, edit: Edit) -> Result<(), Refusal> {
    fn put<T>(
        list: &mut Vec<T>,
        item: T,
        same: impl Fn(&T) -> bool,
        max: usize,
        what: &str,
    ) -> Result<(), Refusal> {
        if let Some(at) = list.iter().position(same) {
            list[at] = item;
            return Ok(());
        }
        if list.len() >= max {
            return Err(Refusal::Full(format!(
                "The library already holds {max} {what}."
            )));
        }
        list.push(item);
        Ok(())
    }
    match edit {
        Edit::Star(favourite) => {
            if library.favourites.contains(&favourite) {
                return Ok(());
            }
            if !holds(
                &favourite,
                &library.samples,
                &library.kits,
                &library.samplers,
            ) {
                return Err(bad("That favourite does not hold."));
            }
            if library.favourites.len() >= MAX_FAVOURITES {
                return Err(Refusal::Full(format!(
                    "You already have {MAX_FAVOURITES} favourites."
                )));
            }
            library.favourites.push(favourite);
        }
        Edit::Unstar(favourite) => library.favourites.retain(|f| *f != favourite),
        Edit::PutSample(mut sample) => {
            if !valid_sample(&mut sample) {
                return Err(bad("That sample's entry does not hold."));
            }
            let id = sample.id.clone();
            put(
                &mut library.samples,
                sample,
                |s| s.id == id,
                MAX_SAMPLES,
                "samples",
            )?;
        }
        Edit::RemoveSample(id) => {
            library.samples.retain(|s| s.id != id);
            for kit in &mut library.kits {
                kit.pads.retain(|_, pad| pad.sample != id);
            }
            library.samplers.retain(|s| s.sample != id);
            // ⛔ **Every star that no longer holds goes with it**, the sampler
            // sounds' as well as the sample's (found by the RC mark,
            // 2026-11-12) — [`holds`]' rule, so the next read drops nothing.
            let InstrumentLibrary {
                favourites,
                samples,
                kits,
                samplers,
                ..
            } = library;
            favourites.retain(|f| holds(f, samples, kits, samplers));
        }
        Edit::PutKit(mut kit) => {
            tidy_kit(&mut kit, &library.samples).map_err(bad)?;
            let id = kit.id.clone();
            put(&mut library.kits, kit, |k| k.id == id, MAX_KITS, "kits")?;
        }
        Edit::RemoveKit(id) => {
            library.kits.retain(|k| k.id != id);
            library
                .favourites
                .retain(|f| *f != Favourite::Kit { kit: id.clone() });
        }
        Edit::PutSampler(mut sampler) => {
            tidy_sampler(&mut sampler, &library.samples).map_err(bad)?;
            let id = sampler.id.clone();
            put(
                &mut library.samplers,
                sampler,
                |s| s.id == id,
                MAX_SAMPLERS,
                "sampler sounds",
            )?;
        }
        Edit::RemoveSampler(id) => {
            library.samplers.retain(|s| s.id != id);
            library.favourites.retain(|f| {
                *f != Favourite::Sampler {
                    sampler: id.clone(),
                }
            });
        }
    }
    Ok(())
}

/// The file at `path`, read and checked (a missing file is an empty library).
///
/// ⛔⛔ **Only a MISSING file is an empty one** (found by the RC mark,
/// 2026-11-12). Every open error read as "no file yet" and a read error as
/// `Corrupt`, both writable — so a library another program held open, or one
/// this user could not read, loaded empty and the next [`save`] replaced the
/// producer's whole library with that one edit. Now it is left alone.
#[cfg(feature = "fs")]
pub fn load(path: &Path) -> Loaded {
    use std::io::Read;
    let unreadable =
        |e: std::io::Error| empty_library(Some(LoadProblem::Corrupt(e.to_string())), false);
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return empty_library(None, true),
        Err(e) => return unreadable(e),
    };
    let mut bytes = Vec::new();
    if let Err(e) = file.take(MAX_FILE_BYTES as u64 + 1).read_to_end(&mut bytes) {
        return unreadable(e);
    }
    parse(&bytes)
}

/// **Change the file**: read it again, apply one edit, write it back
/// atomically (a temporary file beside it, then a rename). ⛔ Refused over a
/// newer format or a file too large to read; a corrupt file is kept beside
/// it as `<name>.corrupt` before it is replaced.
///
/// ⛔⛔ **One writer at a time, across every product** (found by the RC mark,
/// 2026-11-12): the read, the edit and the rename happen under a lock on a
/// file beside the library. Without it two products saving together each
/// renamed over the other's edit, and two saves in one process wrote one
/// temporary file. ⚠ Best effort where the folder cannot be locked at all: a
/// save is never refused for want of the lock.
#[cfg(feature = "fs")]
pub fn save(path: &Path, edit: Edit) -> Result<InstrumentLibrary, Refusal> {
    let unwritable = |e: std::io::Error| Refusal::Unwritable(e.to_string());
    let folder = path
        .parent()
        .ok_or_else(|| Refusal::Unwritable("The library has no folder.".to_owned()))?;
    std::fs::create_dir_all(folder).map_err(unwritable)?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join(format!(".{FILE_NAME}.lock")))
        .map_err(unwritable)?;
    // ⚠ Released when `lock` drops, at the end of this function.
    let _ = lock.lock();
    let loaded = load(path);
    if !loaded.writable {
        return Err(Refusal::LeftAlone(loaded.problem.map_or_else(
            || "The instrument library cannot be written.".to_owned(),
            |p| p.sentence(),
        )));
    }
    if let Some(LoadProblem::Corrupt(_)) = loaded.problem {
        let _ = std::fs::copy(path, path.with_extension("json.corrupt"));
    }
    let mut library = loaded.library;
    apply(&mut library, edit)?;
    // ⚠ The process's id is enough under the lock: one writer at a time.
    let temp = folder.join(format!(".{FILE_NAME}.{}.part", std::process::id()));
    std::fs::write(&temp, to_json(&library)).map_err(unwritable)?;
    if let Err(e) = std::fs::rename(&temp, path) {
        let _ = std::fs::remove_file(&temp);
        return Err(unwritable(e));
    }
    Ok(library)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: &str) -> OwnSample {
        OwnSample {
            id: id.to_owned(),
            path: "C:/Samples/kick.wav".to_owned(),
            name: "Kick".to_owned(),
            hash: None,
            sample_rate: 44_100,
            frames: 22_050,
            root: None,
        }
    }

    #[test]
    fn a_library_round_trips() {
        let mut lib = InstrumentLibrary {
            version: FORMAT_VERSION,
            ..InstrumentLibrary::default()
        };
        apply(&mut lib, Edit::PutSample(sample("kick"))).unwrap();
        apply(
            &mut lib,
            Edit::PutKit(OwnKit {
                id: "mine".into(),
                name: "  My kit\u{7}  ".into(),
                pads: [(
                    Lane::Kick,
                    KitPad {
                        sample: "kick".into(),
                        tweaks: PadTweaks::default(),
                    },
                )]
                .into(),
            }),
        )
        .unwrap();
        apply(&mut lib, Edit::Star(Favourite::Kit { kit: "mine".into() })).unwrap();
        apply(
            &mut lib,
            Edit::Star(Favourite::Preset {
                id: "0.0.0.0.0".into(),
            }),
        )
        .unwrap();
        let back = parse(&to_json(&lib));
        assert_eq!(back.problem, None);
        assert_eq!(back.library, lib);
        assert_eq!(back.library.kits[0].name, "My kit");
    }

    /// ⛔ Untrusted: what does not hold is left out and counted; what is not
    /// the format loads empty with a reason; a newer format is never written.
    #[test]
    fn a_bad_file_loads_empty_or_without_what_does_not_hold() {
        assert!(matches!(
            parse(b"nope").problem,
            Some(LoadProblem::Corrupt(_))
        ));
        assert!(matches!(
            parse(b"[]").problem,
            Some(LoadProblem::Corrupt(_))
        ));
        let newer = parse(br#"{"version": 9}"#);
        assert_eq!(newer.problem, Some(LoadProblem::Newer { found: 9 }));
        assert!(!newer.writable);
        let big = vec![b' '; MAX_FILE_BYTES + 1];
        assert!(matches!(
            parse(&big).problem,
            Some(LoadProblem::TooLarge { .. })
        ));
        let mixed = br#"{"version":1,"samples":[
            {"id":"ok","path":"C:/a.wav","name":"A","sampleRate":44100,"frames":10},
            {"id":"unc","path":"\\\\server\\a.wav","name":"B","sampleRate":44100,"frames":10},
            {"id":"rel","path":"a.wav","name":"C","sampleRate":44100,"frames":10},
            {"id":"bad id!","path":"C:/c.wav","name":"D","sampleRate":44100,"frames":10},
            {"garbage":true}],
          "favourites":[{"kind":"sample","sample":"ok"},{"kind":"sample","sample":"unc"},{"kind":"preset","id":"x.0.0.0.0"}]}"#;
        let loaded = parse(mixed);
        assert_eq!(loaded.library.samples.len(), 1);
        assert_eq!(
            loaded.library.favourites.len(),
            2,
            "a preset this build lacks is kept"
        );
        assert!(!loaded.library.favourites[1].in_this_version());
        assert_eq!(loaded.problem, Some(LoadProblem::Dropped { entries: 5 }));
    }

    #[test]
    fn bounds_and_references_hold_on_every_edit() {
        let mut lib = InstrumentLibrary::default();
        assert!(apply(
            &mut lib,
            Edit::PutSampler(OwnSampler {
                id: "s".into(),
                name: "Lead".into(),
                sample: "missing".into(),
                settings: SamplerSettings::default()
            })
        )
        .is_err());
        apply(&mut lib, Edit::PutSample(sample("a"))).unwrap();
        apply(
            &mut lib,
            Edit::Star(Favourite::Sample { sample: "a".into() }),
        )
        .unwrap();
        apply(&mut lib, Edit::RemoveSample("a".into())).unwrap();
        assert!(
            lib.favourites.is_empty(),
            "a removed sample takes its star with it"
        );
        for i in 0..MAX_FAVOURITES {
            apply(
                &mut lib,
                Edit::Star(Favourite::Preset { id: format!("{i}") }),
            )
            .unwrap();
        }
        assert!(matches!(
            apply(&mut lib, Edit::Star(Favourite::Preset { id: "x".into() })),
            Err(Refusal::Full(_))
        ));
    }

    /// ⛔ A star is held to what the reader keeps (Freally Flipcopy's bridge
    /// fuzz, 2026-10-06, wrote a 70 000-character preset id into the family
    /// file): an id too long or empty, or a sample, kit or sampler sound the
    /// library does not hold, is refused — never written and dropped later.
    #[test]
    fn a_star_the_reader_would_drop_is_refused() {
        let mut lib = InstrumentLibrary::default();
        for favourite in [
            Favourite::Preset {
                id: "x".repeat(MAX_ID_CHARS + 1),
            },
            Favourite::Preset { id: String::new() },
            Favourite::Sample {
                sample: "nowhere".into(),
            },
            Favourite::Kit {
                kit: "nowhere".into(),
            },
            Favourite::Sampler {
                sampler: "nowhere".into(),
            },
        ] {
            assert!(
                matches!(
                    apply(&mut lib, Edit::Star(favourite.clone())),
                    Err(Refusal::BadEntry(_))
                ),
                "{favourite:?}"
            );
        }
        assert!(lib.favourites.is_empty());
        apply(
            &mut lib,
            Edit::Star(Favourite::Preset {
                id: "x".repeat(MAX_ID_CHARS),
            }),
        )
        .unwrap();
        assert_eq!(lib.favourites.len(), 1);
    }

    #[test]
    fn a_path_is_local_and_absolute() {
        assert!(valid_path("C:\\Samples\\kick.wav"));
        assert!(valid_path("/Users/me/kick.wav"));
        assert!(!valid_path("\\\\server\\share\\kick.wav"));
        assert!(!valid_path("//server/share/kick.wav"));
        assert!(!valid_path("kick.wav"));
        assert!(!valid_path("C:/a\0b.wav"));
    }

    /// ⛔ **A removed sample takes every star that named it, a sampler sound's
    /// included** (found by the RC mark, 2026-11-12). The sampler sounds it
    /// played went and their stars stayed, so the file held favourites the
    /// next read dropped and reported as damage — the rule [`holds`] states.
    #[test]
    fn removing_a_sample_drops_the_stars_of_what_it_took_with_it() {
        let mut lib = InstrumentLibrary {
            version: FORMAT_VERSION,
            ..InstrumentLibrary::default()
        };
        apply(&mut lib, Edit::PutSample(sample("kick"))).unwrap();
        apply(
            &mut lib,
            Edit::PutSampler(OwnSampler {
                id: "lead".into(),
                name: "Lead".into(),
                sample: "kick".into(),
                settings: SamplerSettings::default(),
            }),
        )
        .unwrap();
        apply(
            &mut lib,
            Edit::Star(Favourite::Sampler {
                sampler: "lead".into(),
            }),
        )
        .unwrap();
        apply(&mut lib, Edit::RemoveSample("kick".into())).unwrap();
        assert!(lib.favourites.is_empty(), "{:?}", lib.favourites);
        assert_eq!(parse(&to_json(&lib)).problem, None);
    }

    /// ⛔⛔ **Two writers at once lose neither change** — what [`Edit`]
    /// promises (found by the RC mark, 2026-11-12). Nothing held the read, the
    /// edit and the rename together, so the last rename dropped the other
    /// writer's edit, and two saves in one process shared one temporary file.
    #[cfg(feature = "fs")]
    #[test]
    fn two_writers_at_once_lose_neither_change() {
        let folder =
            std::env::temp_dir().join(format!("fmm-rc-two-writers-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let path = folder.join(FILE_NAME);
        let writers: Vec<_> = (0..2)
            .map(|writer| {
                let path = path.clone();
                std::thread::spawn(move || {
                    (0..25)
                        .map(|n| save(&path, Edit::PutSample(sample(&format!("w{writer}-{n}")))))
                        .filter(Result::is_err)
                        .count()
                })
            })
            .collect();
        let refused: usize = writers.into_iter().map(|w| w.join().unwrap()).sum();
        let kept = load(&path).library.samples.len();
        std::fs::remove_dir_all(&folder).ok();
        assert_eq!((refused, kept), (0, 50), "edits were refused or lost");
    }

    /// ⛔⛔ **Either separator makes a UNC path** (found by the RC mark,
    /// 2026-11-12). Windows reads `/\server\share` as `\\server\share`, so a
    /// family file naming one passed this check and the product's `stat`
    /// authenticated to a stranger's server with the producer's credentials.
    #[test]
    fn a_unc_path_spelled_with_mixed_separators_is_refused() {
        assert!(!valid_path("/\\server\\share\\kick.wav"));
        assert!(!valid_path("\\/server/share/kick.wav"));
        // A local path that merely contains both is still local.
        assert!(valid_path("C:\\Samples/kick.wav"));
    }

    /// ⛔⛔ **A file that is there but cannot be read is never written over**
    /// (found by the RC mark, 2026-11-12). Every open error read as "no file
    /// yet", so a library held open by another program (or unreadable for any
    /// reason) loaded empty and writable — and the next edit replaced the
    /// producer's whole library with that one change. A read error mid-file
    /// did the same through `Corrupt`. A folder where the file should be fails
    /// the open on Windows and the read on Unix, so it stands in for both.
    #[cfg(feature = "fs")]
    #[test]
    fn a_library_that_cannot_be_read_is_never_written_over() {
        let folder = std::env::temp_dir().join(format!("fmm-rc-unreadable-{}", std::process::id()));
        let path = folder.join(FILE_NAME);
        std::fs::create_dir_all(&path).expect("a folder in the file's place");
        let loaded = load(&path);
        let saved = save(&path, Edit::PutSample(sample("kick")));
        std::fs::remove_dir_all(&folder).ok();
        assert!(!loaded.writable, "an unreadable library loaded as writable");
        assert!(
            matches!(saved, Err(Refusal::LeftAlone(_))),
            "an unreadable library was not left alone: {saved:?}"
        );
    }
}
