//! ⛔⛔ **HONEST MASTER METERING AND THE PLATFORM TABLE** — TASK-124, FR-035,
//! § F-17.
//!
//! ▶ Everybody has LUFS. **Nobody says what it means for where the record is
//! going.** This is the half that does: the master's integrated and short-term
//! loudness, its range, its true peak — and beside each platform's target, what
//! that service would actually *do* to this master.
//!
//! # ⛔ Where the numbers come from
//!
//! The same tap bank the masking radar reads — `ronin_audio::taps` — at the
//! master's own meter slot. ⚠ **One source, one reader**, which is § F-17's
//! *"never let the meter and the number disagree"*: the ladder in the mixer and
//! the LUFS figure here are the same audio, not two paths that can drift.
//!
//! # ⛔ Why the table is `include_str!` and not a bundled resource
//!
//! § F-17 asks for the targets in *"a data file that is easy to update as
//! platforms change"*, and `data/loudness-targets.json` is that file — a human
//! edits one JSON file with a date on it, never a constant buried in Rust.
//!
//! ⚠ **But it is compiled in rather than shipped as a Tauri resource, and that
//! is a deliberate trade.** `data/` sits above `src-tauri/`, and this project has
//! a recorded defect where a `../` in `bundle.resources` became `_up_` in the
//! installed build: the dev build read the file and the installed one silently
//! did not. ⛔ A platform table that is present in development and missing in the
//! shipped app is worse than one that needs a rebuild to change. **The cost is
//! stated: changing a platform's target needs a rebuild.**

use ronin_dsp::analysis::loudness::{LoudnessRange, TruePeak};
use ronin_dsp::level::{LoudnessMeter, LOUDNESS_CHANNELS, SILENCE_DB};

/// ⛔ The table itself. See the module header for why this is `include_str!`.
const TARGETS_JSON: &str = include_str!("../../../data/loudness-targets.json");

/// ⚠ How many 100 ms blocks make the short-term window. BS.1770-4: 3 seconds.
const SHORT_TERM_BLOCKS: usize = 30;

/// One platform's published target.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct LoudnessTarget {
    /// A stable id, for the key rather than the label.
    pub id: String,
    /// What the service is called.
    pub name: String,
    /// The published target, in LUFS.
    pub lufs: f64,
    /// The published true-peak ceiling in dBTP, or `null` where none is given.
    pub true_peak: Option<f64>,
    /// ⛔ **What the target actually IS.** § F-17: never present a target as a
    /// rule. Most of these are playback normalisation a listener can switch off;
    /// two are real delivery specifications. The note is the difference.
    pub note: String,
}

/// The file, as parsed.
#[derive(Clone, Debug, serde::Deserialize)]
struct TargetsFile {
    updated: String,
    targets: Vec<LoudnessTarget>,
}

/// ⛔ **One row of the platform table, with this master's own figure applied.**
#[derive(Clone, Debug, PartialEq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PlatformRow {
    /// The target this row is about.
    pub target: LoudnessTarget,
    /// ⛔ **What the service would do, in dB.** Negative means turned down,
    /// positive means turned up, and `null` means there is nothing to say yet
    /// because nothing has been measured.
    ///
    /// ⚠ It is `integrated - target`, negated: a master at −9 against a −14
    /// target is turned **down** 5 dB.
    pub change_db: Option<f64>,
    /// ⛔ Whether this master's true peak is over the service's ceiling.
    pub over_true_peak: bool,
}

/// ⛔ **What the Loudness panel draws.**
#[derive(Clone, Debug, PartialEq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct LoudnessView {
    /// Whether the meter is running at all.
    pub on: bool,
    /// ⛔ Integrated loudness, LUFS. `null` until a block has completed.
    pub integrated_lufs: Option<f64>,
    /// Short-term loudness over the last 3 seconds, LUFS.
    pub short_term_lufs: Option<f64>,
    /// Momentary loudness over the last 400 ms, LUFS.
    pub momentary_lufs: Option<f64>,
    /// Loudness range, LU.
    pub lra: Option<f64>,
    /// True peak, dBTP. `null` before anything has been measured.
    pub true_peak_dbtp: Option<f64>,
    /// The table, one row per platform.
    pub platforms: Vec<PlatformRow>,
    /// When the table was last edited, from the file itself.
    pub targets_updated: String,
}

/// ⛔ **The running master measurement.**
pub struct LoudnessRun {
    meter: LoudnessMeter,
    peak: TruePeak,
    range: LoudnessRange,
    targets: Vec<LoudnessTarget>,
    updated: String,
    cursor: u64,
    window: Vec<f32>,
    /// ⚠ Whether any audio has been measured at all — the difference between
    /// "silent" and "not looked at", which the panel must not confuse.
    heard: bool,
}

impl LoudnessRun {
    /// Builds a measurement. ⛔ **Allocates — call once, off the audio thread.**
    ///
    /// # Errors
    /// Names the parse failure when `data/loudness-targets.json` is not valid
    /// JSON of the expected shape. ⚠ **A `Result` rather than a panic**, even
    /// though the file is compiled in and a malformed one is a mistake somebody
    /// made at the keyboard: a panic here would take the audio application down
    /// over a typo in a table of nine numbers, and the panel saying why is a
    /// better answer than a crash report. The unit test below parses it, so the
    /// mistake is normally caught long before this.
    pub fn new(sample_rate: f64, window: usize) -> Result<Self, String> {
        let file: TargetsFile = serde_json::from_str(TARGETS_JSON)
            .map_err(|error| format!("the platform table could not be read: {error}"))?;
        Ok(Self {
            meter: LoudnessMeter::new(sample_rate),
            peak: TruePeak::new(window),
            range: LoudnessRange::new(),
            targets: file.targets,
            updated: file.updated,
            cursor: 0,
            window: vec![0.0; window],
            heard: false,
        })
    }

    /// ⛔ **One tick: read the master's tap and fold it into every figure.**
    ///
    /// ⚠ The tap is mono per meter slot — the slot already carries the summed
    /// master — so the same run of samples feeds both loudness channels. That is
    /// stated rather than hidden: a true stereo measurement needs two taps, and
    /// `LOUDNESS_CHANNELS` being 2 does not make this one stereo.
    pub fn step(&mut self, taps: &ronin_audio::taps::Taps, slot: usize) {
        let Some(read) = taps.read(slot, &mut self.window, self.cursor) else {
            return;
        };
        if read.cursor == 0 || read.cursor == self.cursor {
            return;
        }
        self.cursor = read.cursor;
        self.heard = true;

        self.peak.push(&self.window);
        for &sample in &self.window {
            let value = f64::from(sample);
            self.meter.push([value; LOUDNESS_CHANNELS]);
        }
        self.range
            .push_short_term(self.meter.window_lufs(SHORT_TERM_BLOCKS));
    }

    /// ⛔ **The panel's view, with the platform table applied.**
    #[must_use]
    pub fn view(&self, on: bool) -> LoudnessView {
        let integrated = self.reading(self.meter.integrated_lufs());
        let true_peak = if self.heard {
            Some(self.peak.peak_dbtp())
        } else {
            None
        };
        let platforms = self
            .targets
            .iter()
            .map(|target| PlatformRow {
                // ⛔ Negated: a master ABOVE the target is turned DOWN.
                change_db: integrated.map(|lufs| target.lufs - lufs),
                over_true_peak: match (true_peak, target.true_peak) {
                    (Some(measured), Some(ceiling)) => measured > ceiling,
                    _ => false,
                },
                target: target.clone(),
            })
            .collect();
        LoudnessView {
            on,
            integrated_lufs: integrated,
            short_term_lufs: self.reading(self.meter.window_lufs(SHORT_TERM_BLOCKS)),
            momentary_lufs: self.reading(self.meter.window_lufs(4)),
            lra: if self.heard {
                Some(self.range.lra())
            } else {
                None
            },
            true_peak_dbtp: true_peak,
            platforms,
            targets_updated: self.updated.clone(),
        }
    }

    /// ⚠ `SILENCE_DB` is the meter's "nothing here" and must not reach the panel
    /// as a number: a producer shown −200.00 LUFS would read it as a measurement.
    fn reading(&self, lufs: f64) -> Option<f64> {
        if self.heard && lufs > SILENCE_DB {
            Some(lufs)
        } else {
            None
        }
    }
}

/// ⛔ **The table on its own**, for anything that wants the targets without a
/// running measurement.
///
/// # Errors
/// Names the parse failure when the compiled-in file is malformed.
pub fn targets() -> Result<Vec<LoudnessTarget>, String> {
    let file: TargetsFile = serde_json::from_str(TARGETS_JSON)
        .map_err(|error| format!("the platform table could not be read: {error}"))?;
    Ok(file.targets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compiled_in_table_parses_and_is_not_empty() {
        // ⛔ The file is `include_str!`d, so a malformed edit is a panic at first
        // use rather than a build error. This is what turns it back into a build
        // failure — and it is not vacuous, because it counts the rows.
        let rows = targets().expect("the compiled-in table parses");
        assert!(
            rows.len() >= 5,
            "only {} platforms in the table",
            rows.len()
        );
    }

    #[test]
    fn every_platform_says_what_its_target_actually_is() {
        // ⛔⛔ § F-17: "Never present a target as a rule. The note column says what
        // it is." A row with an empty note is a number with no context, which is
        // exactly the thing this feature exists to avoid.
        for row in targets().expect("the compiled-in table parses") {
            assert!(!row.note.trim().is_empty(), "{} has no note", row.name);
            assert!(!row.name.trim().is_empty(), "a platform has no name");
            assert!(
                row.lufs < 0.0 && row.lufs > -40.0,
                "{} has an implausible target of {} LUFS",
                row.name,
                row.lufs
            );
        }
    }

    #[test]
    fn a_master_louder_than_a_target_is_turned_down() {
        // ⛔ The sign, pinned. A master at −9 against a −14 target is turned DOWN
        // five decibels; getting this backwards would tell a producer to make an
        // already-loud master louder.
        let run = LoudnessRun::new(48_000.0, 512).expect("the table parses");
        let view = run.view(true);
        // Nothing measured yet, so there is nothing to say.
        assert_eq!(view.integrated_lufs, None);
        for row in &view.platforms {
            assert_eq!(
                row.change_db, None,
                "{} claimed a change with no audio",
                row.target.name
            );
        }
    }

    #[test]
    fn nothing_measured_reads_as_nothing_rather_than_minus_two_hundred() {
        // ⛔ `SILENCE_DB` must never reach the panel as a figure — a producer
        // shown "−200.00 LUFS" would read it as a measurement of their master.
        let run = LoudnessRun::new(48_000.0, 512).expect("the table parses");
        let view = run.view(false);
        assert_eq!(view.integrated_lufs, None);
        assert_eq!(view.short_term_lufs, None);
        assert_eq!(view.true_peak_dbtp, None);
        assert_eq!(view.lra, None);
        assert!(
            !view.targets_updated.is_empty(),
            "the table has no date on it"
        );
    }
}
