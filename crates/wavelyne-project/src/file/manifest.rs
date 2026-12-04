//! The manifest — the project itself, as JSON, inside the container.
//!
//! ⛔ **A project written by a newer Wavelyne refuses to open, names both versions,
//! and offers read-only where the manifest allows it** — FR-010 and `prd.md`
//! § 12. ⚠ And it **never silently drops fields it does not understand**, which
//! is a stronger requirement than the refusal and is easy to get wrong in the
//! opposite direction: a `serde` struct quietly discards unknown keys on the way
//! in, so a same-version file written by a build with an extra field would lose
//! it on the next save.

use serde::Deserialize;

use thiserror::Error;

use crate::project::{Project, SCHEMA_VERSION};

/// What the manifest says about itself before anything tries to read the project.
///
/// ⛔ **Parsed first, on its own.** The version has to be readable even when the
/// rest of the document is a shape this build has never seen — which is exactly
/// the case when the file is from a newer Wavelyne, and exactly when a useful error
/// matters most.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Envelope {
    schema_version: u32,
    #[serde(default)]
    wavelyne_version: String,
    /// Whether a reader that does not understand this schema may still show it.
    ///
    /// ⚠ Written by the build that saved the file, so a **future** Wavelyne can
    /// say "this one is safe to open read-only" about its own format. This build
    /// writes `true`, because schema 1 is the first and nothing about it is
    /// unreadable.
    #[serde(default)]
    readable_by_older: bool,
}

/// Why a manifest could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ManifestError {
    /// It is not JSON, or not the shape a manifest has.
    #[error("the project manifest could not be read: {0}")]
    Malformed(String),
    /// It is from a newer Wavelyne.
    ///
    /// ⛔ **Both versions are in the message.** *"Cannot open this file"* with no
    /// numbers is a support ticket nobody can answer.
    #[error(
        "this project was saved by Wavelyne {wrote_it} using project format {found}, and this \
         Wavelyne reads format {ours}. {}",
        if *.read_only_possible {
            "It can be opened read-only."
        } else {
            "It cannot be opened by this version."
        }
    )]
    SchemaTooNew {
        /// The schema the file declares.
        found: u32,
        /// The schema this build understands.
        ours: u32,
        /// Which Wavelyne wrote it.
        wrote_it: String,
        /// Whether the file says an older reader may still show it.
        read_only_possible: bool,
    },
    /// ⛔ **The project inside is damaged past repair** — CRPA14, RC review of
    /// 2026-09-24.
    ///
    /// ⚠ Structural damage only — an entity under an id it does not carry, a
    /// clip on a track that is not there, a count past its bound. A number out
    /// of range is clamped instead and reported in [`Opened::repairs`]; see
    /// `Project::repaired` for the rule.
    #[error("this project is damaged and cannot be opened safely: {0}")]
    Invalid(String),
}

/// How a manifest was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Openness {
    /// This build understands the schema. Everything works.
    Editable,
    /// ⚠ A newer schema the file itself says is safe to show. It can be read and
    /// **must never be saved over** — a save from here would write this build's
    /// schema and drop everything it did not understand.
    ReadOnly,
}

/// A manifest that was read, and how far it may be trusted.
#[derive(Debug, Clone)]
pub struct Opened {
    /// The project.
    pub project: Project,
    /// Whether it may be edited.
    pub openness: Openness,
    /// ⛔ **Every key this build did not recognise, kept verbatim.**
    ///
    /// FR-010: *"Never silently drop fields it does not understand."* A `serde`
    /// struct discards unknown keys on the way in, so without this a file
    /// written by a build with one extra field would lose it on the next save —
    /// silently, and permanently.
    pub unknown_keys: serde_json::Map<String, serde_json::Value>,
    /// ⛔ **What was clamped, sorted or repaired on the way in**, one line each
    /// — CRPA14, RC review of 2026-09-24.
    ///
    /// ▶ A file and a peer's snapshot used to reach the session with no check
    /// at all. They now pass `Project::repaired`: structural damage refuses the
    /// whole read ([`ManifestError::Invalid`]), and a value outside its range is
    /// brought inside it and NAMED here, so the caller can tell the producer
    /// what changed rather than their mix quietly sounding different. ⚠ Empty
    /// for an honest file.
    pub repairs: Vec<String>,
    /// ⛔ **Every chunk besides the manifest, kept byte for byte** — CRPA20, RC
    /// review of 2026-09-24.
    ///
    /// ▶ `ChunkKind` promised an unknown kind *"round-trips through a save
    /// rather than vanishing"* (FR-010) and a save wrote the manifest alone, so
    /// a chunk a newer Wavelyne wrote was gone after one save here. ⚠ Filled by
    /// [`crate::file::from_bytes`]; a manifest read on its own — a snapshot —
    /// has none. Hand it back to [`crate::file::to_bytes_keeping`].
    pub chunks: Vec<super::KeptChunk>,
}

/// Turns a project into the bytes of a manifest chunk.
///
/// ⛔⛔ **WITHOUT ITS BATTLE** — S1, review of 2026-09-25 (item 3). ▶ A battle
/// belongs to a room, and this is the FILE's manifest: a project saved
/// mid-battle reopened into it, and every later room on it refused the other
/// producers' clips in those bars. ⚠ The key is still written — as `null` —
/// because the reader derives the keys this build owns from what it writes;
/// [`write_shared`] keeps the battle, because a joiner mid-battle needs it.
#[must_use]
pub fn write(
    project: &Project,
    unknown_keys: &serde_json::Map<String, serde_json::Value>,
) -> Vec<u8> {
    let mut value = serde_json::to_value(project).unwrap_or(serde_json::Value::Null);
    if let Some(object) = value.as_object_mut() {
        object.insert("battle".to_owned(), serde_json::Value::Null);
    }
    manifest_bytes(value, unknown_keys)
}

/// ⛔ The bytes of a manifest, from the project's JSON and the keys to keep.
fn manifest_bytes(
    mut value: serde_json::Value,
    unknown_keys: &serde_json::Map<String, serde_json::Value>,
) -> Vec<u8> {
    if let Some(object) = value.as_object_mut() {
        // ⚠ `readableByOlder` is written by us for a future reader, and is not
        // part of `Project` — it is a statement about the *format*, not about
        // the music.
        object.insert("readableByOlder".to_owned(), serde_json::Value::Bool(true));

        // ⛔ Unknown keys go back exactly as they arrived, and they do not
        // overwrite anything this build owns.
        for (key, held) in unknown_keys {
            object.entry(key.clone()).or_insert_with(|| held.clone());
        }
    }

    // ⚠ `to_vec`, not `to_vec_pretty`. The manifest sits inside a binary
    // container that no text editor opens, and pretty-printing added 30–50 % to
    // every byte written and fsynced on every save.
    serde_json::to_vec(&value).unwrap_or_default()
}

/// ⛔⛔ **THE ONLY BYTES ALLOWED ONTO A WIRE** — TASK-106B.
///
/// ⛔⛔ **`write` IS NOT SAFE TO SEND, AND THAT WAS NOT OBVIOUS.** The licence
/// boundary is enforced over the typed [`Project`] by `Project::shared`, but the
/// bytes `write` actually produces are that struct **merged with
/// `unknown_keys`** — arbitrary unrecognised JSON that no stripping has ever
/// looked at. ▶ Found by review: the boundary held over the model and the
/// untyped passthrough rode out beside it.
///
/// ⚠ **Unknown keys are dropped here rather than stripped**, and the two cases
/// are genuinely different:
///
/// - **Saving a file you own** keeps them, because FR-010 is a promise that a
///   project written by a newer Wavelyne round-trips through this one without
///   losing anything. That is [`write`].
/// - **Handing bytes to a stranger** keeps nothing it cannot account for. A key
///   this build does not understand cannot be checked for a path, a sample or
///   anything else, and relaying a *peer's* unknown keys — which `adopt_snapshot`
///   would otherwise store, write to disk and re-send — turns every machine in
///   the room into a carrier for content none of them can read.
#[must_use]
pub fn write_shared(project: &Project) -> Vec<u8> {
    // ⚠ Not `write`: a snapshot is how somebody joins a room mid-battle, and
    // the battle is the one thing `write` leaves out.
    manifest_bytes(
        serde_json::to_value(project.shared()).unwrap_or(serde_json::Value::Null),
        &serde_json::Map::new(),
    )
}

/// Reads a manifest chunk.
///
/// ⛔ **The version is checked before the project is parsed**, so a newer file
/// produces the version error rather than a confusing shape error from a field
/// this build has never heard of.
pub fn read(bytes: &[u8]) -> Result<Opened, ManifestError> {
    parse(bytes, Openness::Editable)
}

/// Reads a newer manifest as far as it can, for the read-only offer.
///
/// ⚠ Deliberately a separate door from [`read`]. A caller has to *ask* for
/// read-only after being told the file is newer, which is what stops a newer
/// project being opened, edited and saved back with half its fields gone.
pub fn read_read_only(bytes: &[u8]) -> Result<Opened, ManifestError> {
    parse(bytes, Openness::ReadOnly)
}

/// ⛔ **The one reader.** [`read`] and [`read_read_only`] differ in exactly one
/// thing — whether a newer schema is refused — and that difference is this
/// parameter rather than a second copy of the function. ⚠ They used to be two
/// near-identical bodies, which is how a bounds fix reaches one and not the
/// other.
fn parse(bytes: &[u8], openness: Openness) -> Result<Opened, ManifestError> {
    parse_within(bytes, openness, MAX_MANIFEST_BYTES)
}

/// ⛔ **The largest manifest a project may carry: 512 MiB** (Gemini's review, S-22).
///
/// ▶ It was parsed whatever its size, up to the whole file's 2 GiB, and a
/// `serde_json::Value` is many times its text in memory. ⚠ Twice the manifest of a
/// project at every count's bound (`project::whole`'s `MAX_CLIPS` and the rest), so
/// nothing this app can save is refused.
pub const MAX_MANIFEST_BYTES: usize = 512 * 1024 * 1024;

/// [`parse`], with the size asked first: a manifest past `max` is refused before a
/// byte of it is parsed.
fn parse_within(bytes: &[u8], openness: Openness, max: usize) -> Result<Opened, ManifestError> {
    if bytes.len() > max {
        return Err(ManifestError::Invalid(format!(
            "its manifest is {} bytes, and a project's is at most {max}",
            bytes.len()
        )));
    }
    let value: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|error| ManifestError::Malformed(error.to_string()))?;

    if openness == Openness::Editable {
        // ⚠ `Deserialize::deserialize(&value)` rather than `from_value(clone)`:
        // serde_json deserializes straight from a borrowed `Value`, and this
        // tree is the largest thing in the open path — a 400,000-clip project
        // is hundreds of megabytes as a `Value` and cloning it twice was the
        // single biggest memory event in the reader.
        let envelope = Envelope::deserialize(&value)
            .map_err(|error| ManifestError::Malformed(error.to_string()))?;

        if envelope.schema_version > SCHEMA_VERSION {
            return Err(ManifestError::SchemaTooNew {
                found: envelope.schema_version,
                ours: SCHEMA_VERSION,
                wrote_it: if envelope.wavelyne_version.is_empty() {
                    "an unknown version".to_owned()
                } else {
                    envelope.wavelyne_version
                },
                read_only_possible: envelope.readable_by_older,
            });
        }
    }

    // ⚠ The unknown keys are read **before** the tree is consumed, so the
    // second clone goes too.
    let unknown_keys = unknown_keys_in(&value);
    let mut project: Project = serde_json::from_value(value)
        .map_err(|error| ManifestError::Malformed(error.to_string()))?;
    // ⛔ **One of the two doors a `Project` arrives through from disk**, and the
    // derived per-track clip index is not in the file — it is rebuilt from the
    // clips that are. ⚠ Forgetting this is caught loudly rather than quietly:
    // the index takes part in `PartialEq`, so the round-trip test fails.
    project.reindex();
    // ⛔⛔ **AND THEN CHECKED, AS AN OPERATION IS** — CRPA14, RC review of
    // 2026-09-24. ▶ This was the whole of the check a file and a peer's snapshot
    // got: a fader at +1000 dB, a lane point at 1000 (+60 dB on the audio
    // thread) and a million unsorted tempo marks all opened. ⚠ Here, in the ONE
    // reader, so `Session::adopt` and `Session::adopt_snapshot` both pass through
    // it without either having to remember.
    let (project, repairs) = project
        .repaired()
        .map_err(|error| ManifestError::Invalid(error.to_string()))?;

    Ok(Opened {
        project,
        openness,
        unknown_keys,
        repairs,
        chunks: Vec::new(),
    })
}

/// The keys in a manifest that this build's `Project` does not have a field for.
fn unknown_keys_in(value: &serde_json::Value) -> serde_json::Map<String, serde_json::Value> {
    let Some(object) = value.as_object() else {
        return serde_json::Map::new();
    };

    // ⚠ "What this build owns" is derived from a round trip rather than from a
    // hand-maintained list of field names. A list would go stale the first time
    // somebody added a field and forgot, and the failure would be silent data
    // loss — the exact thing this function exists to prevent.
    //
    // ⚠ Computed once. It is a constant of the struct, and it used to build and
    // serialise a throwaway `Project` on every manifest read.
    static OURS: std::sync::OnceLock<std::collections::BTreeSet<String>> =
        std::sync::OnceLock::new();
    let ours = OURS.get_or_init(|| {
        serde_json::to_value(Project::new(crate::id::AuthorId::nil(), String::new(), 0))
            .ok()
            .and_then(|value| {
                value
                    .as_object()
                    .map(|object| object.keys().cloned().collect())
            })
            .unwrap_or_default()
    });

    object
        .iter()
        .filter(|(key, _)| !ours.contains(key.as_str()) && key.as_str() != "readableByOlder")
        .map(|(key, held)| (key.clone(), held.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::AuthorId;
    use crate::ops;
    use crate::track::{Track, TrackKind};

    fn a_project() -> Project {
        let author = AuthorId::new();
        let mut project = Project::new(author, "Manifest test", 1_700_000_000_000);
        project
            .commit(ops::add_track(Track::new(TrackKind::Audio, "Vocal")), 1)
            .unwrap()
            .unwrap();
        project
    }

    /// ⛔ Gemini's review (2026-12-01), S-22: the manifest was parsed whatever its size, up to
    /// the whole file's 2 GiB, and a `serde_json::Value` of that is many times larger in
    /// memory. A manifest past its bound is refused before a byte of it is parsed.
    #[test]
    fn a_manifest_past_its_size_is_refused_before_it_is_parsed() {
        let bytes = write(&a_project(), &serde_json::Map::new());
        assert!(parse_within(&bytes, Openness::Editable, bytes.len()).is_ok());
        let refused = parse_within(&bytes, Openness::Editable, bytes.len() - 1)
            .expect_err("a manifest one byte past its bound was parsed");
        assert!(matches!(refused, ManifestError::Invalid(_)), "{refused:?}");
        // ⚠ Refused on its size alone: not JSON at all, and still the size is what is said.
        let junk = vec![b'{'; 64];
        let said = parse_within(&junk, Openness::Editable, 63).expect_err("refused");
        assert!(said.to_string().contains("64 bytes"), "{said}");
        assert_eq!(MAX_MANIFEST_BYTES, 512 * 1024 * 1024);
    }

    #[test]
    fn a_manifest_round_trips() {
        let project = a_project();
        let bytes = write(&project, &serde_json::Map::new());
        let opened = read(&bytes).unwrap();

        assert_eq!(opened.openness, Openness::Editable);
        assert_eq!(opened.project.name(), "Manifest test");
        assert_eq!(opened.project.track_count(), 1);
        assert_eq!(opened.project.log().len(), 1);
    }

    #[test]
    fn a_newer_schema_refuses_and_names_both_versions() {
        // ⛔ FR-010, and the message is the requirement as much as the refusal.
        let project = a_project();
        let mut value: serde_json::Value =
            serde_json::from_slice(&write(&project, &serde_json::Map::new())).unwrap();
        value["schemaVersion"] = serde_json::json!(SCHEMA_VERSION + 3);
        value["wavelyneVersion"] = serde_json::json!("9.9.9");
        let bytes = serde_json::to_vec(&value).unwrap();

        let error = read(&bytes).unwrap_err();
        let text = error.to_string();
        assert!(text.contains(&(SCHEMA_VERSION + 3).to_string()), "{text}");
        assert!(text.contains(&SCHEMA_VERSION.to_string()), "{text}");
        assert!(text.contains("9.9.9"), "{text}");
        assert!(text.contains("read-only"), "{text}");
    }

    #[test]
    fn a_newer_schema_that_says_it_is_not_readable_offers_nothing() {
        let project = a_project();
        let mut value: serde_json::Value =
            serde_json::from_slice(&write(&project, &serde_json::Map::new())).unwrap();
        value["schemaVersion"] = serde_json::json!(SCHEMA_VERSION + 1);
        value["readableByOlder"] = serde_json::json!(false);
        let bytes = serde_json::to_vec(&value).unwrap();

        let text = read(&bytes).unwrap_err().to_string();
        assert!(text.contains("cannot be opened"), "{text}");
    }

    #[test]
    fn a_field_this_build_does_not_understand_survives_a_save() {
        // ⛔ FR-010's second half, and the one that loses data rather than
        // refusing to open. `serde` discards unknown keys silently on the way
        // in, so without `unknown_keys` a project saved by a slightly newer
        // build would come back permanently shorter.
        let project = a_project();
        let mut value: serde_json::Value =
            serde_json::from_slice(&write(&project, &serde_json::Map::new())).unwrap();
        value["kumiteState"] = serde_json::json!({ "round": 3, "bars": 8 });
        let bytes = serde_json::to_vec(&value).unwrap();

        let opened = read(&bytes).unwrap();
        assert!(opened.unknown_keys.contains_key("kumiteState"));

        let saved_again = write(&opened.project, &opened.unknown_keys);
        let back: serde_json::Value = serde_json::from_slice(&saved_again).unwrap();
        assert_eq!(
            back["kumiteState"],
            serde_json::json!({ "round": 3, "bars": 8 })
        );
    }

    #[test]
    fn an_unknown_key_never_overwrites_one_this_build_owns() {
        // ⚠ The safety half of the round trip. A hostile file could otherwise
        // hold a stale `name` in its unknown set and have it win on save.
        let project = a_project();
        let mut held = serde_json::Map::new();
        held.insert("name".to_owned(), serde_json::json!("hijacked"));

        let bytes = write(&project, &held);
        let back: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(back["name"], serde_json::json!("Manifest test"));
    }

    #[test]
    fn garbage_errors_rather_than_panicking() {
        assert!(matches!(
            read(b"not json at all"),
            Err(ManifestError::Malformed(_))
        ));
        assert!(matches!(read(b""), Err(ManifestError::Malformed(_))));
        assert!(matches!(read(b"[1,2,3]"), Err(ManifestError::Malformed(_))));
        assert!(matches!(read(b"{}"), Err(ManifestError::Malformed(_))));
    }

    #[test]
    fn read_only_reads_a_newer_file_and_marks_it_unsaveable() {
        let project = a_project();
        let mut value: serde_json::Value =
            serde_json::from_slice(&write(&project, &serde_json::Map::new())).unwrap();
        value["schemaVersion"] = serde_json::json!(SCHEMA_VERSION + 1);
        let bytes = serde_json::to_vec(&value).unwrap();

        // ⚠ The plain read still refuses; read-only has to be asked for.
        assert!(read(&bytes).is_err());

        let opened = read_read_only(&bytes).unwrap();
        assert_eq!(opened.openness, Openness::ReadOnly);
        assert_eq!(opened.project.name(), "Manifest test");
    }
}
