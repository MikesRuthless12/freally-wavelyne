//! ⛔⛔ **THE FINAL CHECK** — Phase M6 (PRD FR-125–127, FR-129; TASK-417–419,
//! TASK-422).
//!
//! ▶ Owner, 2026-11-04 (TASK-410's answer): *"one Final check window"*, like the
//! Mixer — a titlebar key and View ▸ Final check — with three tabs: the speakers
//! (the car and phone checks and *hear it as*), the Loudness Staircase and the
//! Spec Gate. Freally Finalcheck's plan (`product-roadmap.md` § 1–15, never
//! built) is the specification for the last two; Freally Handscore's studio
//! (`wavelyne-studio`) is the measurement under all of them.
//!
//! - [`masters`] — **a master for each destination** (TASK-417): the platform
//!   table's rows ticked, one master each from the same mix, exported together,
//!   each landed on its row's loudness under its ceiling and checked as a phone
//!   and a car would play it (TASK-418).
//! - [`staircase`] — **the Loudness Staircase** (TASK-419): per-section loudness
//!   from the arrangement's markers, against a target, a tolerance and the
//!   chorus-over-verse margin.
//! - [`specgate`] — **the Spec Gate** (TASK-419): an exported file measured
//!   against a delivery spec of thirteen rule kinds, with the simplest fix for
//!   each and one gain that fixes every level rule when one exists.
//! - [`speakers`] — *hear it as*: the speaker keys and the A/B onto the monitor (TASK-418).
//! - [`report`] — the Spec Gate's report, saved as HTML, JSON or PDF.
//! - [`state`] — what the window remembers on this machine.
//!
//! ⛔ **Nothing here changes the project** — no `Operation`, nothing undone: a
//! master, a measurement and a report are files and readings, not edits.
//! ⛔ **Nothing here is ever heard live** — the monitor's *hear it as* is the
//! audio engine's alone (`wavelyne_audio::engine::HearAs`), built only in the
//! live stream, so no file this module writes can carry it.
//! ⛔ No AI or ML (the charter): filters, meters and written rules.

pub mod masters;
pub mod report;
pub mod speakers;
pub mod specgate;
pub mod staircase;
pub mod state;

/// ⛔ **The disclaimer every result carries** (Finalcheck FR-015): a pass is a
/// measurement against a table that can be edited and may be out of date. ⚠
/// English, for the files written; the page shows its own translation.
pub const DISCLAIMER: &str = "A pass means this file met the rules in the table you selected, which you can edit and which may be out of date. It does not guarantee that any service will accept the file or leave it unprocessed.";

/// The standards the measurements follow, named in every report.
pub const STANDARDS: &str = "ITU-R BS.1770-5 (loudness, true peak), EBU Tech 3341 and 3342 (momentary, short-term, loudness range)";

/// ⛔ **A meter's reading, or nothing**: a figure at or under the studio meter's
/// floor (`FLOOR_DB`: silence, or too little to measure) is never shown as a
/// number — the staircase's and the Spec Gate's one rule.
pub(crate) fn reading(value: f32) -> Option<f64> {
    (value > wavelyne_studio::util::FLOOR_DB).then(|| f64::from(value))
}

/// ⛔ **The Spec Gate's targets as the page draws them**: the table in force,
/// why a hand-edited one was refused (if it was), and which targets are
/// unverified today.
///
/// ⛔⛔ **Defined here, beside the types it carries, not in the Tauri crate** —
/// 425.5: ts-rs writes a type's dependencies with THEIR `export_to`, taken from
/// the crate being exported. From `src-tauri` this crate's
/// `../../../src/bindings/` landed one folder above the repository, and the
/// page's file imported it from there — which compiled on the one machine that
/// had the stray folder and nowhere else (`ci:linux`'s TypeScript gate).
#[derive(Clone, Debug, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct SpecTargets {
    /// The table in force.
    pub table: specgate::SpecTable,
    /// ⛔ Why this machine's edited table was refused, if it was (the shipped one
    /// is in force instead).
    pub refused: Option<String>,
    /// The ids shown unverified: never verified, or more than 180 days ago.
    pub unverified: Vec<String>,
    /// Whether the table in force is the producer's own (edited) one.
    pub edited: bool,
}

/// ⛔ **Everything the Final check window opens with.** Defined here for the
/// same reason as [`SpecTargets`].
#[derive(Clone, Debug, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct FinalCheckOpen {
    /// What this machine remembers.
    pub state: state::FinalCheckState,
    /// ⛔ TASK-417: the platform table's destinations — the rows a master can be
    /// made for, each with its file, its sources and the day they were read.
    pub destinations: Vec<crate::loudness::LoudnessTarget>,
    /// The day the platform table was last brought up to date.
    pub table_updated: String,
    /// The Spec Gate's targets.
    pub targets: SpecTargets,
    /// ⛔ TASK-418: what the monitor is heard as.
    pub hear_as: speakers::HearAsView,
}

/// A sample rate as the studio's meters and checks take it, Hz.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn hz(rate: u32) -> f32 {
    rate as f32
}

/// Left and right out of interleaved stereo, into `left` and `right` (cleared
/// first); a short last frame is dropped.
pub(crate) fn split(interleaved: &[f32], left: &mut Vec<f32>, right: &mut Vec<f32>) {
    left.clear();
    right.clear();
    for frame in interleaved.chunks_exact(2) {
        left.push(frame[0]);
        right.push(frame[1]);
    }
}
