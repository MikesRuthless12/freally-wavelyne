//! ⛔⛔ **THE DRUM PACKS AND THE DRUM ONE-SHOTS, IMPORTED.**
//!
//! ▶ Owner instruction, 2026-09-02: *"don't forget the 'Drum Packs' and 'Drum
//! One Shots' libraries that 'Freally MIDI Master' has, so that way i can have
//! an actual good 'Drum' library for my app"*, and then *"that's for 'Freally
//! Wavelyne' not for 'Freally Secretarium'"*.
//!
//! ⚠ **This reverses TASK-195's recorded narrowing**, which said *"instruments
//! only … he had earlier asked for loops and kits too and then narrowed it to
//! this"*. The owner's later instruction re-opens the kits — recorded here and
//! in the roadmap so the history is not re-litigated a third time. ⛔ Loops are
//! still out; nothing here reads `data/loops`.
//!
//! ## ⛔ Why the audio was copied and the generator was not
//!
//! `Freally MIDI Master` builds these with `tools/kitgen`, and porting it looked
//! like the tidier answer — this repository's own `.gitignore` says baked audio
//! *"a command reproduces exactly"* is a build output rather than a source.
//!
//! ▶ **It does not reproduce exactly here, and that is the whole reason.**
//! `kitgen` draws every sample from `engine::rng::stream`, which is a
//! **ChaCha8** generator; Wavelyne's `rng::stream` is **SplitMix64**. The same
//! recipe through the two produces entirely different noise, so a ported
//! generator would make *a different drum library under the same eleven names*
//! — the "writing a violin twice" failure, arriving through a door marked
//! "cleaner". ⚠ Porting `rand` + `rand_chacha` to avoid that would put two
//! generators in one workspace and a permanent question about which one a given
//! sound came from.
//!
//! So the audio itself is the import, exactly as MIDI Master's shared `synth`
//! and `freally_library::presets` are, pinned at `shared-v25`.
//!
//! ## ⚠ Every sample is CC0 by construction
//!
//! Each `kit.json` carries the notice `kitgen` wrote: *"Every sample here is
//! synthesized from oscillators and filtered noise … No recorded material is
//! used, so the kit carries no third-party rights."* ⛔ That is what makes them
//! shippable at all, and [`Kit::notice`] keeps it attached to the audio rather
//! than in a file somebody has to remember to look at.

use std::path::{Path, PathBuf};

/// ⛔ **One pad in a kit**, as its manifest describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Pad {
    /// Stable id, and the file's stem — `kick`, `808`, `closed-hat`.
    pub id: String,
    /// The file, relative to the kit's own folder.
    pub file: String,
    /// Which of the engine's lanes this pad plays.
    pub lane: String,
    /// Where it sits on a sixteen-pad grid.
    pub pad_index: u8,
    /// ⛔ **Pads sharing a group cut each other off**, as a real hi-hat does.
    pub choke_group: Option<u8>,
    /// Its trim, in decibels.
    pub gain_db: f32,
    /// Its position, −1 to +1.
    pub pan: f32,
    /// A fixed transpose, in semitones.
    pub pitch_semis: i8,
    /// ⛔ **The note this sample was synthesised at**, for pads that carry pitch.
    ///
    /// ⚠ `None` for percussion, which has no pitch to transpose from. Without
    /// it a sampler has no way to play an 808 line in the session's key — every
    /// note would sound at whatever pitch the file happens to be, and a
    /// bassline would come out monotone.
    pub root_note: Option<u8>,
}

/// ⛔ **One drum pack.**
#[derive(Clone, Debug, PartialEq)]
pub struct Kit {
    /// Stable id, and the folder's name — `trap-default`.
    pub id: String,
    /// What a producer sees — `Trap Default`.
    pub name: String,
    /// Its pads, in pad-grid order.
    pub pads: Vec<Pad>,
    /// ⛔ **The licence the generator recorded**, carried with the audio.
    pub licence: String,
    /// ⛔ **Why it carries no third-party rights**, in the generator's own words.
    pub notice: String,
    /// Where the folder is, so a pad's file can be opened.
    pub folder: PathBuf,
}

impl Kit {
    /// One pad by its id.
    #[must_use]
    pub fn pad(&self, id: &str) -> Option<&Pad> {
        self.pads.iter().find(|pad| pad.id == id)
    }

    /// The full path of one pad's sample.
    #[must_use]
    pub fn sample(&self, pad: &Pad) -> PathBuf {
        self.folder.join(&pad.file)
    }
}

/// ⛔ **Read every kit under `root`**, in name order.
///
/// ⚠ **A folder that is not a kit is skipped, not an error.** The producer's own
/// folders sit beside these in the browser, and a directory without a
/// `kit.json` is simply not one of ours.
///
/// ⚠ **Sorted by id**, so the browser's order is the same on every machine —
/// `read_dir` is not ordered, and a list that reshuffles between launches is one
/// nobody can learn.
#[must_use]
pub fn read_all(root: &Path) -> Vec<Kit> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut kits: Vec<Kit> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| read_one(&entry.path()))
        .collect();
    kits.sort_by(|a, b| a.id.cmp(&b.id));
    kits
}

/// Read one kit folder, or `None` if it does not hold a readable manifest.
#[must_use]
pub fn read_one(folder: &Path) -> Option<Kit> {
    let manifest = folder.join("kit.json");
    let bytes = std::fs::read(&manifest).ok()?;
    // ⛔ **`serde_json::Value`, not a derived struct, and that is deliberate.**
    // The manifest is written by another product's generator; a field it gains
    // must not stop this one reading the file, and a field it loses must leave a
    // kit that still plays rather than a kit that vanishes. Every read below
    // names its own fallback.
    let json: serde_json::Value = serde_json::from_slice(&bytes).ok()?;

    let id = json
        .get("id")
        .and_then(serde_json::Value::as_str)
        // ⚠ The folder's name is the id `kitgen` writes anyway, so it is a
        // fallback that agrees rather than a guess.
        .map_or_else(
            || {
                folder
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            },
            |id| Some(id.to_owned()),
        )?;

    let pads = json
        .get("pads")
        .and_then(serde_json::Value::as_array)
        .map(|pads| pads.iter().filter_map(read_pad).collect::<Vec<Pad>>())
        .unwrap_or_default();

    // ⛔ **A kit with no pads is not a kit.** It would draw a name in the
    // browser and play nothing, which is this project's most repeated defect.
    if pads.is_empty() {
        return None;
    }

    Some(Kit {
        name: json
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(&id)
            .to_owned(),
        licence: json
            .get("license")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_owned(),
        notice: json
            .get("notice")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_owned(),
        id,
        pads,
        folder: folder.to_path_buf(),
    })
}

/// One pad out of the manifest. ⚠ `None` for an entry with no file to play.
fn read_pad(value: &serde_json::Value) -> Option<Pad> {
    let file = value.get("file").and_then(serde_json::Value::as_str)?;
    // ⛔⛔ **A FILE NAME, NEVER A PATH.**
    //
    // ▶ This manifest is read from disk and its `file` becomes a path the
    // application opens. A `../` in it would reach outside the kit folder, and
    // `SECURITY.md`'s rule is that a path arriving from a file is untrusted
    // input exactly like one arriving from a page. ⚠ Refused rather than
    // sanitised: `kitgen` writes plain stems, so anything else is not a kit of
    // ours and guessing what it meant is how a sanitiser becomes a bypass.
    if file.contains('/') || file.contains('\\') || file.contains("..") || file.is_empty() {
        return None;
    }
    Some(Pad {
        id: value
            .get("id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(file)
            .to_owned(),
        file: file.to_owned(),
        lane: value
            .get("lane")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_owned(),
        pad_index: value
            .get("padIndex")
            .and_then(serde_json::Value::as_u64)
            .and_then(|at| u8::try_from(at).ok())
            .unwrap_or(0),
        choke_group: value
            .get("chokeGroup")
            .and_then(serde_json::Value::as_u64)
            .and_then(|group| u8::try_from(group).ok()),
        #[allow(clippy::cast_possible_truncation)]
        gain_db: value
            .get("gainDb")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0) as f32,
        #[allow(clippy::cast_possible_truncation)]
        pan: value
            .get("pan")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0) as f32,
        pitch_semis: value
            .get("pitchSemis")
            .and_then(serde_json::Value::as_i64)
            .and_then(|semis| i8::try_from(semis).ok())
            .unwrap_or(0),
        root_note: value
            .get("rootNote")
            .and_then(serde_json::Value::as_u64)
            .and_then(|note| u8::try_from(note).ok()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kits as they sit in the workspace. ⚠ `None` on a machine that has not
    /// got them, so these skip loudly rather than failing.
    fn bundled() -> Option<PathBuf> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()?
            .parent()?
            .join("src-tauri")
            .join("assets")
            .join("kits");
        root.is_dir().then_some(root)
    }

    #[test]
    fn all_eleven_kits_read() {
        let Some(root) = bundled() else {
            eprintln!(
                "⚠ `src-tauri/assets/kits` is not on this machine, so the kit gate did not run."
            );
            return;
        };
        let kits = read_all(&root);
        assert_eq!(kits.len(), 11, "a drum pack went missing");

        // ⚠ Sorted by id, so the browser's order is the same everywhere.
        let ids: Vec<&str> = kits.iter().map(|kit| kit.id.as_str()).collect();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        assert_eq!(ids, sorted, "the kits came back out of order");
        assert!(ids.contains(&"trap-default"));
        assert!(ids.contains(&"boom-bap-default"));
    }

    #[test]
    fn every_pad_names_a_file_that_is_there() {
        // ⛔ **The failure this project produces most often.** A kit that lists a
        // pad whose sample is missing draws a full grid and plays silence on one
        // of them, and nothing says so.
        let Some(root) = bundled() else { return };
        let mut missing = Vec::new();
        let mut pads = 0;
        for kit in read_all(&root) {
            for pad in &kit.pads {
                pads += 1;
                let path = kit.sample(pad);
                if !path.exists() {
                    missing.push(format!("{}/{}", kit.id, pad.file));
                }
            }
        }
        assert!(pads > 300, "only {pads} pads across the library");
        assert!(
            missing.is_empty(),
            "⛔ {} pads name a sample that is not there:\n  {}",
            missing.len(),
            missing.join("\n  ")
        );
    }

    #[test]
    fn every_kit_carries_the_licence_that_makes_it_shippable() {
        // ⛔ **CC0 by construction, and the notice travels with the audio.** A
        // kit whose provenance is not stated is one nobody can prove is clear —
        // and this product's charter is that nothing is borrowed.
        let Some(root) = bundled() else { return };
        for kit in read_all(&root) {
            assert_eq!(kit.licence, "CC0-1.0", "{} has no licence", kit.id);
            assert!(
                kit.notice.contains("synthesized"),
                "{} does not say where its audio came from",
                kit.id
            );
        }
    }

    #[test]
    fn a_pad_that_names_a_path_is_refused() {
        // ⛔⛔ **A MANIFEST IS UNTRUSTED INPUT.** `file` becomes a path the
        // application opens, and `..` in it reaches outside the kit folder.
        // ⚠ Refused rather than sanitised — see `read_pad`.
        for hostile in [
            r#"{"file":"../../../secrets.wav"}"#,
            r#"{"file":"sub/kick.wav"}"#,
            r#"{"file":"..\\windows\\system32\\x.wav"}"#,
            r#"{"file":""}"#,
        ] {
            let value: serde_json::Value = serde_json::from_str(hostile).expect("bad fixture");
            assert!(
                read_pad(&value).is_none(),
                "a pad naming {hostile} was accepted"
            );
        }
        // ⚠ And a plain stem still works, or the check would be refusing
        // everything and this test would pass for the wrong reason.
        let good: serde_json::Value =
            serde_json::from_str(r#"{"file":"kick.wav","id":"kick"}"#).expect("bad fixture");
        assert!(read_pad(&good).is_some());
    }

    #[test]
    fn the_choke_groups_and_root_notes_survived_the_import() {
        // ⚠ **The two fields that are not decoration.** A hi-hat that does not
        // choke is two hats ringing together, and an 808 with no root note plays
        // a monotone bassline.
        let Some(root) = bundled() else { return };
        let kits = read_all(&root);
        let trap = kits
            .iter()
            .find(|kit| kit.id == "trap-default")
            .expect("trap-default is missing");

        let sub = trap.pad("808").expect("the 808 pad is missing");
        assert!(
            sub.root_note.is_some(),
            "the 808 lost its root note, so it cannot play in key"
        );
        assert!(
            trap.pads.iter().any(|pad| pad.choke_group.is_some()),
            "no pad in trap-default chokes"
        );
    }
}
