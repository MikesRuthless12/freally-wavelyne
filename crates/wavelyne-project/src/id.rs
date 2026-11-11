//! Identity for every entity in the project.
//!
//! ⛔ **Every id is a v4 UUID, and that is a collaboration decision rather than
//! a taste one.** Two peers in a room both press *Add track*. With a per-project
//! counter they both produce `track-7`, and last-writer-wins per target — which
//! is the whole conflict model in `prd.md` § 2.5 — then silently merges two
//! different tracks into one, because the protocol has no way to tell that the
//! two names mean different things. An id has to be unique **without anybody
//! being asked**, over a data channel that may be offline at the moment of the
//! edit.
//!
//! ⚠ Each entity gets its **own** id type rather than sharing one. A `ClipId`
//! that can be passed where a `TrackId` is expected is a bug the compiler could
//! have caught, and this crate addresses everything by id — `Target::Clip`,
//! `Target::Note`, the maps in [`crate::Project`] — so the opportunities are
//! everywhere.

use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Declares one id type: a newtype over a v4 UUID, serialised as a string.
///
/// ⚠ A macro rather than a generic `Id<T>`. A phantom type parameter would give
/// the same safety, but `ts-rs` would export it as one `Id` for every entity and
/// the front end would lose exactly the distinction this exists to keep.
macro_rules! id_type {
    ($name:ident, $what:literal) => {
        #[doc = concat!("Identifies ", $what, ".")]
        ///
        /// ⚠ Serialised as a hyphenated UUID string, on the wire and in the
        /// file. That is what makes an operation log readable when somebody has
        /// to debug a room, and it is stable across every language a peer could
        /// ever be written in.
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS,
        )]
        #[serde(transparent)]
        #[ts(export, export_to = "../../../src/bindings/", type = "string")]
        pub struct $name(Uuid);

        // ⛔ **`Default` is deliberately absent, and clippy is wrong here.**
        // `new()` mints a *random* id; a `Default` would have to be either that
        // — an id that appears by accident in a struct somebody forgot to fill
        // in — or `nil`, which would make `..Default::default()` silently give
        // forty entities one identity. Every entity in this crate is created by
        // an `Operation` that had to name one.
        #[allow(clippy::new_without_default)]
        impl $name {
            /// Mints a new one. ⛔ Never reuses, never counts.
            #[must_use]
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }

            /// The id that means "nothing", for a field that is genuinely empty.
            ///
            /// ⚠ Deliberately **not** `Default`: an id that defaults is an id
            /// that arrives by accident in a struct somebody forgot to fill in,
            /// and every entity in this crate is created by an `Operation` that
            /// had to name one.
            #[must_use]
            pub const fn nil() -> Self {
                Self(Uuid::nil())
            }

            /// Whether this is [`Self::nil`].
            #[must_use]
            pub fn is_nil(&self) -> bool {
                self.0.is_nil()
            }

            /// Rebuilds one from its 16 bytes — for the file format, which
            /// stores ids as bytes rather than as text.
            #[must_use]
            pub const fn from_bytes(bytes: [u8; 16]) -> Self {
                Self(Uuid::from_bytes(bytes))
            }

            /// The 16 bytes behind it.
            #[must_use]
            pub const fn to_bytes(self) -> [u8; 16] {
                *self.0.as_bytes()
            }

            /// Parses one from its hyphenated string form.
            ///
            /// ⛔ Returns `None` rather than a nil id on garbage. A parse
            /// failure that silently becomes [`Self::nil`] turns a corrupt file
            /// into a project where forty things share one identity.
            #[must_use]
            pub fn parse(text: &str) -> Option<Self> {
                Uuid::parse_str(text).ok().map(Self)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }
    };
}

id_type!(ProjectId, "a project");
id_type!(
    AuthorId,
    "one author — a person in a room, or the person at this machine"
);
id_type!(OpId, "a single operation in the log");
id_type!(TrackId, "a track");
id_type!(ClipId, "a clip — one placement of a source on a track");
id_type!(NoteId, "a note inside a `MidiSource`");
id_type!(AudioSourceId, "a set of samples that clips point at");
id_type!(
    MidiSourceId,
    // ⚠ **Called "a pattern" until OWNER-B3**, which was this codebase using
    // the word loosely for reusable material. A producer calls this "the notes";
    // what they call a pattern is `pattern::Pattern` — the rack with rows in it.
    "the notes that MIDI clips point at — one row of a pattern plays one"
);
id_type!(DeviceId, "one device in a chain");
id_type!(KataId, "a saved automation shape — TASK-062, FR-023");
id_type!(PatternId, "a named rack of rows — OWNER-B3");
id_type!(BranchId, "one fork of the session — TASK-063, FR-024");
id_type!(
    LyricTrackId,
    "one lyric track — the words for one vocal, TASK-118, FR-025"
);
id_type!(
    ArrangementId,
    "one of a project's arrangements — its own timeline of clips and markers, TASK-437S"
);

// ⚠ **`LaneId` and `TakeLaneId` are still deliberately NOT here**, and both
// tasks have now been built without them. An automation lane is addressed by its
// PARAMETER (`AutomationTarget`) and a take lane by its NUMBER — both of which
// are what a producer names them by, and neither of which a rename can detach.
// An id would have been a second name for the same thing.
//
// ⚠ `KataId` IS here, because a Kata is a named object a stamp REFERS to. It
// is the one place in this model where a reference rather than a value is the
// whole point — see `kata::Stamp`.
//
// ⚠ `LyricTrackId` is here for the SAME reason, and it is the second such
// place — TASK-118. A take's `Clip::lyric_snapshot` records which sheet it was
// cut against, and § F-14 forbids ever losing that: *"Never lose the lyric a
// take was cut against."* A sheet addressed by its linked track's name would
// stop meaning anything the moment the track was renamed or the take was moved
// to another lane, and a sheet copied into the clip would be a second set of
// words that no edit could reach.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_ids_minted_independently_never_collide() {
        // ⛔ The property the whole collaboration model rests on. A counter
        // would fail this the moment two peers counted from the same start.
        let a = TrackId::new();
        let b = TrackId::new();
        assert_ne!(a, b);
    }

    #[test]
    fn an_id_round_trips_through_its_string_form() {
        let id = ClipId::new();
        let text = id.to_string();
        assert_eq!(ClipId::parse(&text), Some(id));
    }

    #[test]
    fn an_id_round_trips_through_its_bytes() {
        // ⚠ The file format stores 16 bytes rather than 36 characters.
        let id = NoteId::new();
        assert_eq!(NoteId::from_bytes(id.to_bytes()), id);
    }

    #[test]
    fn garbage_parses_to_nothing_rather_than_to_nil() {
        // ⛔ A corrupt file must not resolve forty entities onto one identity.
        assert_eq!(TrackId::parse("not-a-uuid"), None);
        assert_eq!(TrackId::parse(""), None);
    }

    #[test]
    fn nil_is_recognisable_and_a_minted_id_is_not_nil() {
        assert!(TrackId::nil().is_nil());
        assert!(!TrackId::new().is_nil());
    }

    #[test]
    fn an_id_serialises_as_a_bare_string_not_as_an_object() {
        // ⛔ The wire format is the collaboration protocol (Phase 9). A
        // `#[serde(transparent)]` that got dropped would turn every id into
        // `{"0":"…"}` and break every peer written against the old shape.
        let id = TrackId::new();
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, format!("\"{id}\""));
    }
}
