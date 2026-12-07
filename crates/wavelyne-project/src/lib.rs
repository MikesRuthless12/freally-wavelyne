//! # `wavelyne-project`
//!
//! The `.wavelyne` project model, the operation log, undo/redo, autosave and
//! Session Rewind.
//!
//! ⛔ **Everything downstream — undo, redo, collaboration, Session Rewind and
//! the Split Sheet — is four readings of one log.** Build Philosophy § 4: every
//! mutation is an [`op::Operation`], and `tests/every_mutation_is_an_op.rs`
//! walks this crate's own source to prove no function bypasses it.
//!
//! # The three things that cannot be retrofitted
//!
//! This is the phase the roadmap calls out as unrecoverable if it is got wrong,
//! and there are exactly three decisions in it that a later phase cannot undo:
//!
//! 1. ⛔ **Every mutation is an operation.** [`Project::apply`] is the only
//!    function that changes project state, and it is enforced structurally —
//!    every field of [`Project`] is private and no accessor hands back a `&mut`.
//! 2. ⛔ **A clip references its content; it never owns it.** Both kinds. See
//!    [`source`] and `prd.md` § 2.4b.
//! 3. ⛔ **Undo is per author**, from the first commit, before there is anybody
//!    else in the session. See [`history`].
//!
//! # Where to start reading
//!
//! [`ops`] builds gestures, [`Project::commit`] stamps and applies them,
//! [`log`] keeps them, [`history`] reverses them and [`file`] writes them to
//! disk, [`io`] puts it on the file system and [`template`] decides what a new
//! session opens with. [`journal`] is what makes a crash cost nothing.

/// ⛔⛔ Several arrangements in one project, and merging them — TASK-437S.
pub mod arrangements;
pub mod automation;
pub mod chain;
pub mod chain_preset;
pub mod clip;
/// ⛔ Turning a clip into the other kind — TASK-099A.
pub mod convert;
pub mod cut;
pub mod file;
/// ⛔ Producer-defined groups over a device chain — TASK-102.
pub mod groups;
pub mod history;
pub mod id;
pub mod io;
pub mod journal;
pub mod kata;
/// ⛔⛔ **HAND A TRACK TO SOMEBODY, AND MEAN IT** — TASK-112, FR-C10, § F-02.
pub mod kumite;
pub mod length;
pub mod log;
/// ⛔ The Lyric Lane's line-and-syllable model — TASK-118, FR-025.
pub mod lyrics;
pub mod op;
pub mod ops;
pub mod pattern;
/// ⛔⛔ **WHO SENT AN OPERATION** — TASK-112A. The channel is the only identity
/// a room has, and the validator could not see it until this existed.
pub mod peer;
pub mod project;
/// ⛔⛔ **THE STOCK DEVICES' OLD IDS** — the 2026-11-12 rename's one table, read
/// as a module of this crate from the file `wavelyne-dsp` keeps it in, so the
/// project file's reader ([`track::DeviceKind`]) and the registry can never
/// disagree about what `whetstone` is now.
#[path = "../../wavelyne-dsp/src/renamed.rs"]
pub mod renamed;
pub mod rewind;
pub mod source;
pub mod sync;
pub mod takeover;
pub mod takes;
pub mod template;
pub mod timeline;
pub mod track;
pub mod transform;

pub use clip::{Clip, ClipContent};
pub use history::History;
pub use id::{
    ArrangementId, AudioSourceId, AuthorId, BranchId, ClipId, KataId, LyricTrackId, MidiSourceId,
    NoteId, OpId, TrackId,
};
pub use length::MAX_LENGTH_MINUTES;
pub use log::OperationLog;
pub use op::{Edit, OpKind, Operation, Target, Value};
pub use project::{ApplyError, Project, LANE_RANGES, SCHEMA_VERSION};
pub use source::{AudioSource, MidiSource, Need, Note};
pub use track::{Track, TrackKind};

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "wavelyne-project";

#[cfg(test)]
mod tests {
    use super::*;

    // ⚠ `syn` is a dev-dependency used only by `tests/every_mutation_is_an_op.rs`,
    // and the lib's own test binary links it too — so `unused_crate_dependencies`
    // fires here. Same idiom as `wavelyne-audio`'s gate: named, not `#[allow]`-ed,
    // so a dependency that becomes genuinely unused is still a build failure.
    use syn as _;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "wavelyne-project");
    }
}
