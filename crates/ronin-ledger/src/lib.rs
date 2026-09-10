//! # `ronin-ledger`
//!
//! The authorship ledger and the Split Sheet export.
//!
//! A third reading of `ronin-project`'s operation log. It derives who wrote what;
//! it never keeps a second record that could disagree with the first.
//!
//! # ⛔⛔ THIS CRATE HAD NO CALLER FOR NINE PHASES
//!
//! It was a workspace member from the first commit, its `[dependencies]` was
//! empty, and no crate declared it. Its only test asserted a string constant
//! against itself — a gate that matches its own text and could never go red for
//! anything that mattered. ▶ That is this project's most-recorded defect, and
//! TASK-115A exists to close it **before** the Split Sheet is derived, so that
//! the derivation lands into a seam that is already proven to reach the screen.
//!
//! # ⚠ WHAT IS HERE NOW, AND WHAT IS NOT
//!
//! The **shape** and the **path to the panel**, and deliberately nothing else.
//! [`SplitSheet::empty`] is what `split_sheet` returns today: a sheet with no
//! contributions and a `derived: false` that the panel renders as *"not
//! derived yet"* rather than as *"nobody wrote anything"*. ⛔ Those two are not
//! the same sentence and a document people **sign** must not confuse them.
//!
//! TASK-115 fills in the derivation. Until it does, there is no `derive`
//! function here, because a function nobody calls is the thing this file is an
//! apology for.

use serde::Serialize;

/// ⛔ **One producer's share of a project, as arithmetic over the log.**
///
/// ▶ `build-prompts-guide.md` § F-03. ⚠ **`parts` is `TrackId`s resolved to
/// names, not roles** — owner's decision, 2026-09-09. § F-03 models
/// `Drums|Melody|Chords|Bass|Counter|Vocal|Other` and **no such field exists**:
/// `TrackKind` is `Audio|Midi|Group|Master` and a `Track` has no role. Inferring
/// one from the drum kit or the instrument device is out by this project's own
/// *arithmetic, not a model* rule — a confidently wrong *"Melody"* in a document
/// people sign is exactly what that rule exists to prevent.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Contribution {
    /// The handle this author typed. ⚠ Unverified, like every handle in a room:
    /// there is no account and no signalling server, so nothing could verify it.
    pub author: String,
    /// How many admitted operations this author has in the log.
    pub operations: u32,
    /// ⚠ Track names, in the order the tracks sit in the project.
    pub parts: Vec<String>,
}

/// ⛔⛔ **THE SPLIT SHEET** — who wrote what, derived from the one operation log.
///
/// ⚠ **`derived` is not decoration.** An empty `contributions` can mean two
/// opposite things — *the derivation has not run* and *the derivation ran and
/// found nobody* — and a producer reading a credit document has to be able to
/// tell them apart. TASK-115A ships the first; only TASK-115 can ship the
/// second.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SplitSheet {
    /// ⛔ `false` until TASK-115 lands. The panel says so in those words.
    pub derived: bool,
    /// One row per author, highest share first once there is a share to sort by.
    pub contributions: Vec<Contribution>,
    /// The denominator every share is a fraction of.
    pub total_operations: u32,
}

impl SplitSheet {
    /// The sheet before anything has been derived.
    ///
    /// ⛔ Not `Default`. `Default` would read as *"the empty case"* and this is
    /// *"the not-yet case"*; the distinction is the whole reason [`Self::derived`]
    /// exists, and a trait implementation would invite `unwrap_or_default()`
    /// somewhere to erase it.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            derived: false,
            contributions: Vec::new(),
            total_operations: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ **The undrawn sheet says *not derived*, not *nobody contributed*.**
    ///
    /// ⚠ This replaces `crate_is_reachable`, which asserted `CRATE_NAME` against
    /// the literal `"ronin-ledger"` — the self-matching shape recorded in
    /// `[[ronin-gates-that-match-their-own-text]]`. Reachability is now proven by
    /// `src-tauri` failing to compile without this crate, which is the type
    /// system doing the job a string comparison pretended to do.
    #[test]
    fn the_empty_sheet_is_not_yet_rather_than_nobody() {
        let sheet = SplitSheet::empty();
        assert!(
            !sheet.derived,
            "an underived sheet must not claim to be derived"
        );
        assert!(sheet.contributions.is_empty());
        assert_eq!(sheet.total_operations, 0);
    }
}
