//! ⛔ **WHAT THE FINAL CHECK WINDOW REMEMBERS ON THIS MACHINE** — Phase M6.
//!
//! The destinations ticked (TASK-417), the staircase's targets (TASK-419) and
//! the last masters made, so the window reopens where it was left. ⚠ **Per
//! machine, never in the project**: where a producer delivers and how loud they
//! like a chorus are facts about them, not about a song — and nothing here is an
//! edit, so nothing here is an `Operation`.
//!
//! ⚠ The file is the window's own (`finalcheck.json` in the data folder), so it
//! shares no keys with `preferences.json`. A document that is not this shape is
//! read as the defaults rather than refused: a window that would not open over
//! a hand-edited file would be worse than one that forgot.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::masters::MastersReport;
use super::staircase::StaircaseSettings;

/// ⛔ The file, in the data folder.
pub const FILE: &str = "finalcheck.json";

/// ⛔ **What the window remembers.**
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase", default)]
pub struct FinalCheckState {
    /// The platform table's rows ticked, by id.
    pub destinations: Vec<String>,
    /// The staircase's targets, tolerance and margin.
    pub staircase: StaircaseSettings,
    /// The last masters made, if any.
    pub masters: Option<MastersReport>,
    /// The Spec Gate's target last chosen, by id.
    pub spec_target: Option<String>,
}

/// The most destinations remembered (the table has a dozen rows).
const MOST_DESTINATIONS: usize = 64;

impl FinalCheckState {
    /// ⛔ **The state a document holds**, or the defaults for anything that is
    /// not one — and every value held to its range.
    #[must_use]
    pub fn read(document: Option<&str>) -> Self {
        let read: Self = document
            .and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_default();
        read.sane()
    }

    /// Every value held to its range: the staircase clamped, the destinations
    /// de-duplicated and bounded.
    #[must_use]
    pub fn sane(mut self) -> Self {
        self.staircase = self.staircase.clamped();
        let mut seen = Vec::new();
        for id in self.destinations {
            if id.len() <= 64 && !seen.contains(&id) && seen.len() < MOST_DESTINATIONS {
                seen.push(id);
            }
        }
        self.destinations = seen;
        self.spec_target = self.spec_target.filter(|id| id.len() <= 64);
        self
    }

    /// The document to write.
    ///
    /// # Errors
    /// Never, in practice: every field serialises.
    pub fn document(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|error| error.to_string())
    }

    /// ⛔⛔ **ONE PART OF THE STATE CHANGED, ON THE DOCUMENT AS IT IS NOW** —
    /// CR8, 425.2's review (2026-11-04).
    ///
    /// ▶ `finalcheck_masters` and `finalcheck_spec_check` read the whole state
    /// when they started and wrote all of it back when they finished — minutes
    /// later for a set of masters — while the destinations stayed live in the
    /// window: a destination unticked during the render came back ticked. ⛔ So a
    /// change is made to `document` as it is on disk at the moment of writing,
    /// `change` touches only the part its command owns, the rest is kept as it
    /// is there, and every value is held to its range. Answers the state and the
    /// text to write (`None` only if it cannot be written, never in practice).
    #[must_use]
    pub fn changed(
        document: Option<&str>,
        change: impl FnOnce(&mut Self),
    ) -> (Self, Option<String>) {
        let mut state = Self::read(document);
        change(&mut state);
        let state = state.sane();
        let text = state.document().ok();
        (state, text)
    }

    /// ⛔⛔ **THE STATE CHANGED AND WRITTEN AS ONE STEP** — [`Self::changed`]
    /// through [`crate::store::update_document`], whose lock makes the read and
    /// the write one step for every writer of a document in this process (the
    /// window's toggles and every command that lands). The only way the Final
    /// check window's commands write `finalcheck.json`. Answers the state written.
    ///
    /// # Errors
    /// The document could not be written.
    pub fn update(change: impl FnOnce(&mut Self)) -> Result<Self, String> {
        let mut kept = None;
        crate::store::update_document(FILE, |on_disk| {
            let (state, text) = Self::changed(on_disk, change);
            kept = text.is_some().then_some(state);
            text
        })
        .map_err(|error| error.to_string())?;
        kept.ok_or_else(|| "the Final check window's state could not be written".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_that_is_not_the_state_reads_as_the_defaults() {
        assert_eq!(FinalCheckState::read(None), FinalCheckState::default());
        assert_eq!(
            FinalCheckState::read(Some("[1, 2")),
            FinalCheckState::default()
        );
        assert_eq!(
            FinalCheckState::read(Some(r#"{"destinations": "spotify"}"#)),
            FinalCheckState::default()
        );
    }

    #[test]
    fn the_state_survives_a_round_trip_and_is_held_to_its_ranges() {
        let state = FinalCheckState {
            destinations: vec!["spotify".to_owned(), "cd".to_owned(), "spotify".to_owned()],
            staircase: StaircaseSettings {
                margin: 50.0,
                ..StaircaseSettings::default()
            },
            masters: None,
            spec_target: Some("ebu-r128".to_owned()),
        };
        let read = FinalCheckState::read(Some(&state.document().expect("serialises")));
        assert_eq!(read.destinations, ["spotify", "cd"]);
        assert!((read.staircase.margin - 6.0).abs() < f64::EPSILON);
        assert_eq!(read.spec_target.as_deref(), Some("ebu-r128"));
    }

    /// ⛔⛔ CR8 (425.2): a command that lands minutes after it started changes only what it owns,
    /// on the document as it is when it lands — so a destination unticked while the masters
    /// rendered stays unticked, and a target chosen meanwhile stays chosen. (The seam's half —
    /// every write through [`FinalCheckState::update`] — is gated in
    /// `src-tauri/tests/the_final_check_keeps_its_ground.rs`, seen failing first.)
    #[test]
    fn a_command_that_lands_late_keeps_what_changed_while_it_ran() {
        // The masters started with Spotify and the CD ticked.
        let at_the_press = FinalCheckState {
            destinations: vec!["spotify".to_owned(), "cd".to_owned()],
            ..FinalCheckState::default()
        }
        .document()
        .expect("serialises");
        // While they render, the producer unticks the CD and a Spec Gate check lands.
        let (_, unticked) = FinalCheckState::changed(Some(&at_the_press), |state| {
            state.destinations = vec!["spotify".to_owned()];
        });
        let (_, checked) = FinalCheckState::changed(unticked.as_deref(), |state| {
            state.spec_target = Some("ebu-r128".to_owned());
        });
        // The masters land.
        let made = MastersReport {
            folder: "Masters".to_owned(),
            masters: Vec::new(),
        };
        let (landed, text) = FinalCheckState::changed(checked.as_deref(), |state| {
            state.masters = Some(made.clone());
        });
        assert_eq!(
            landed.destinations,
            ["spotify"],
            "the CD unticked during the render came back ticked"
        );
        assert_eq!(landed.spec_target.as_deref(), Some("ebu-r128"));
        assert_eq!(landed.masters, Some(made));
        assert_eq!(
            FinalCheckState::read(text.as_deref()),
            landed,
            "what is written is what is answered"
        );
    }

    /// ⛔ A change is held to the ranges a read is held to: what a command writes is never a
    /// state the next read would correct.
    #[test]
    fn a_change_is_held_to_the_ranges() {
        let (state, _) = FinalCheckState::changed(Some("not json"), |state| {
            state.destinations = vec!["cd".to_owned(), "cd".to_owned(), "x".repeat(65)];
            state.staircase.margin = 50.0;
        });
        assert_eq!(state.destinations, ["cd"]);
        assert!((state.staircase.margin - 6.0).abs() < f64::EPSILON);
    }
}
