//! ⛔ **WHAT THE FINAL CHECK WINDOW REMEMBERS ON THIS MACHINE** — Phase M6.
//!
//! The masters the producer sets (TASK-417; ⛔ numbers they set, never ticked platforms, since
//! 2026-12-05 night), the staircase's targets (TASK-419) and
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
use crate::loudness::{LoudnessTarget, MasterFormat};

/// ⛔ The file, in the data folder.
pub const FILE: &str = "finalcheck.json";

/// ⛔⛔ **A MASTER THE PRODUCER SETS** — TASK-417, as the owner chose on 2026-12-05 night
/// (*"Numbers you set"*): its name, the loudness it lands on, its ceiling, how close it must land
/// and the file it is written as, every number typed by the producer. The platforms' published
/// figures are shown beside them as text, and ⛔ nothing picks a setting by a platform's name
/// (Landr's US 9,304,988 B2 counts the destination as information about the audio;
/// `docs/legal/decisions-2026-12-05.md` § 16).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct MasterTarget {
    /// What the producer calls it; its file is named after it.
    pub name: String,
    /// The integrated loudness it lands on, LUFS.
    pub lufs: f64,
    /// Its true-peak ceiling, dBTP.
    pub ceiling_dbtp: f64,
    /// How close it must land on `lufs`, LU.
    pub tolerance_lu: f64,
    /// The file it is written as.
    pub format: MasterFormat,
}

/// The most masters a set holds.
pub const MOST_TARGETS: usize = 16;

impl Default for MasterTarget {
    /// ⚠ Wavelyne's own working default, never a platform's row: −14 LUFS, −1 dBTP, within
    /// 1 LU, a 24-bit WAV at 48 kHz. The producer changes any of it.
    fn default() -> Self {
        Self {
            name: "Master".to_owned(),
            lufs: -14.0,
            ceiling_dbtp: -1.0,
            tolerance_lu: 1.0,
            format: MasterFormat {
                format: "wav".to_owned(),
                sample_rate: 48_000,
                depth: 24,
                dither: false,
            },
        }
    }
}

impl MasterTarget {
    /// Every value held to what the export and the limiter can do.
    #[must_use]
    pub fn sane(mut self, index: usize) -> Self {
        let fallback = || format!("Master {}", index + 1);
        let name: String = self.name.trim().chars().take(64).collect();
        self.name = if name.is_empty() { fallback() } else { name };
        self.lufs = if self.lufs.is_finite() {
            self.lufs.clamp(-40.0, 0.0)
        } else {
            -14.0
        };
        self.ceiling_dbtp = if self.ceiling_dbtp.is_finite() {
            self.ceiling_dbtp.clamp(-12.0, 0.0)
        } else {
            -1.0
        };
        self.tolerance_lu = if self.tolerance_lu.is_finite() {
            self.tolerance_lu.clamp(0.1, 6.0)
        } else {
            1.0
        };
        if !matches!(self.format.format.as_str(), "wav" | "aiff" | "flac") {
            self.format.format = "wav".to_owned();
        }
        if ![44_100, 48_000, 88_200, 96_000].contains(&self.format.sample_rate) {
            self.format.sample_rate = 48_000;
        }
        if ![16, 24, 32].contains(&self.format.depth) {
            self.format.depth = 24;
        }
        self
    }

    /// ⛔ **The row the masters are made from**: this master's own numbers, `published` false
    /// and no source, since they are the producer's.
    #[must_use]
    pub fn row(&self, index: usize) -> LoudnessTarget {
        LoudnessTarget {
            id: format!("master-{}", index + 1),
            name: self.name.clone(),
            lufs: self.lufs,
            true_peak: Some(self.ceiling_dbtp),
            note: String::new(),
            tolerance: Some(self.tolerance_lu),
            published: false,
            master: Some(self.format.clone()),
            sources: Vec::new(),
            checked: None,
            panel: true,
        }
    }
}

/// ⛔ **What the window remembers.**
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase", default)]
pub struct FinalCheckState {
    /// ⛔ The masters the producer sets, in order; the first is the one *Land the master* uses.
    /// ⚠ A file from before keeps its ticked platforms under `destinations`, which is read past:
    /// a platform's name never becomes a master's numbers.
    pub targets: Vec<MasterTarget>,
    /// The staircase's targets, tolerance and margin.
    pub staircase: StaircaseSettings,
    /// The last masters made, if any.
    pub masters: Option<MastersReport>,
    /// The Spec Gate's target last chosen, by id.
    pub spec_target: Option<String>,
}

impl Default for FinalCheckState {
    fn default() -> Self {
        Self {
            targets: vec![MasterTarget::default()],
            staircase: StaircaseSettings::default(),
            masters: None,
            spec_target: None,
        }
    }
}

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

    /// Every value held to its range: the staircase clamped, the masters held and bounded (at
    /// least one).
    #[must_use]
    pub fn sane(mut self) -> Self {
        self.staircase = self.staircase.clamped();
        self.targets = std::mem::take(&mut self.targets)
            .into_iter()
            .take(MOST_TARGETS)
            .enumerate()
            .map(|(index, target)| target.sane(index))
            .collect();
        if self.targets.is_empty() {
            self.targets.push(MasterTarget::default());
        }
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
            FinalCheckState::read(Some(r#"{"targets": "loud"}"#)),
            FinalCheckState::default()
        );
    }

    /// ⛔⛔ A file from before kept ticked platforms: they are read past, never turned into a
    /// master's numbers (the owner's *"Numbers you set"*, 2026-12-05 night).
    #[test]
    fn ticked_platforms_from_before_never_become_numbers() {
        let read = FinalCheckState::read(Some(r#"{"destinations": ["spotify", "cd"]}"#));
        assert_eq!(read.targets, vec![MasterTarget::default()]);
        assert!(!read.document().expect("serialises").contains("spotify"));
    }

    #[test]
    fn the_state_survives_a_round_trip_and_is_held_to_its_ranges() {
        let state = FinalCheckState {
            targets: vec![
                MasterTarget {
                    name: "  Loud  ".to_owned(),
                    lufs: -9.0,
                    ..MasterTarget::default()
                },
                MasterTarget {
                    lufs: -99.0,
                    ceiling_dbtp: 3.0,
                    ..MasterTarget::default()
                },
            ],
            staircase: StaircaseSettings {
                margin: 50.0,
                ..StaircaseSettings::default()
            },
            masters: None,
            spec_target: Some("ebu-r128".to_owned()),
        };
        let read = FinalCheckState::read(Some(&state.document().expect("serialises")));
        assert_eq!(read.targets[0].name, "Loud");
        assert!((read.targets[0].lufs + 9.0).abs() < f64::EPSILON);
        assert!((read.targets[1].lufs + 40.0).abs() < f64::EPSILON);
        assert!((read.targets[1].ceiling_dbtp).abs() < f64::EPSILON);
        assert!((read.staircase.margin - 6.0).abs() < f64::EPSILON);
        assert_eq!(read.spec_target.as_deref(), Some("ebu-r128"));
    }

    /// ⛔⛔ CR8 (425.2): a command that lands minutes after it started changes only what it owns,
    /// on the document as it is when it lands — so a destination unticked while the masters
    /// rendered stays removed, and a target chosen meanwhile stays chosen. (The seam's half —
    /// every write through [`FinalCheckState::update`] — is gated in
    /// `src-tauri/tests/the_final_check_keeps_its_ground.rs`, seen failing first.)
    #[test]
    fn a_command_that_lands_late_keeps_what_changed_while_it_ran() {
        // The masters started with two set.
        let two = vec![
            MasterTarget::default(),
            MasterTarget {
                name: "Quiet".to_owned(),
                lufs: -23.0,
                ..MasterTarget::default()
            },
        ];
        let at_the_press = FinalCheckState {
            targets: two.clone(),
            ..FinalCheckState::default()
        }
        .document()
        .expect("serialises");
        // While they render, the producer removes the second and a Spec Gate check lands.
        let (_, unticked) = FinalCheckState::changed(Some(&at_the_press), |state| {
            state.targets.truncate(1);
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
            landed.targets,
            two[..1],
            "the master removed during the render came back"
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
            state.targets = vec![
                MasterTarget {
                    name: "x".repeat(80),
                    ..MasterTarget::default()
                };
                20
            ];
            state.staircase.margin = 50.0;
        });
        assert_eq!(state.targets.len(), MOST_TARGETS);
        assert_eq!(state.targets[0].name.chars().count(), 64);
        assert!((state.staircase.margin - 6.0).abs() < f64::EPSILON);
    }
}
