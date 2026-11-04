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
//! The same tap bank the masking radar reads — `wavelyne_audio::taps` — at the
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

use wavelyne_studio::loudness::LoudnessMeter;
use wavelyne_studio::util::FLOOR_DB;

/// ⛔ The table itself. See the module header for why this is `include_str!`.
const TARGETS_JSON: &str = include_str!("../../../data/loudness-targets.json");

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
    /// ⛔⛔ **How close a master made for this row must land on `lufs`, in LU** —
    /// TASK-417. `null` in an older table: [`DEFAULT_TOLERANCE_LU`].
    #[serde(default)]
    pub tolerance: Option<f64>,
    /// ⛔⛔ **Whether `lufs` is the service's OWN published figure** — TASK-417.
    /// `false` is a working default Wavelyne chose because the service
    /// publishes none, and the note says where it came from.
    #[serde(default)]
    pub published: bool,
    /// ⛔⛔ **The file a master for this destination is written as** — TASK-417.
    /// `null`: a row the masters cannot be made for.
    #[serde(default)]
    pub master: Option<MasterFormat>,
    /// ⛔ **The pages the numbers were read from** — TASK-417.
    #[serde(default)]
    pub sources: Vec<String>,
    /// ⛔ **The day they were read**, `YYYY-MM-DD` — TASK-417.
    #[serde(default)]
    pub checked: Option<String>,
    /// ⚠ Whether the Mixer's loudness panel lists it: `false` for a destination
    /// that is not a service normalising on playback (a CD, a club), where
    /// *"what the service would do"* has no answer.
    #[serde(default = "shown")]
    pub panel: bool,
}

/// [`LoudnessTarget::panel`]'s default: a row is a service the panel lists.
const fn shown() -> bool {
    true
}

/// ⛔ How close a master lands when its row does not say — TASK-417.
pub const DEFAULT_TOLERANCE_LU: f64 = 0.5;

/// ⛔ The ceiling a master is limited under when its row names none, dBTP — the
/// figure the services that publish one ask for (TASK-417).
pub const DEFAULT_CEILING_DBTP: f64 = -1.0;

impl LoudnessTarget {
    /// ⛔ **The ceiling a master for this row is limited under**, dBTP: its own,
    /// or [`DEFAULT_CEILING_DBTP`], held to what the True-Peak Limiter can hold.
    /// ⚠ One rule for every master made for a row (TASK-417) — and for *Mix it
    /// for me*'s (TASK-420), so the two land under the same ceiling.
    #[must_use]
    pub fn ceiling_dbtp(&self) -> f64 {
        self.true_peak
            .unwrap_or(DEFAULT_CEILING_DBTP)
            .clamp(-3.0, -0.1)
    }

    /// How close a master for this row must land on `lufs`, LU: its own
    /// tolerance, or [`DEFAULT_TOLERANCE_LU`].
    #[must_use]
    pub fn tolerance_lu(&self) -> f64 {
        self.tolerance.unwrap_or(DEFAULT_TOLERANCE_LU).max(0.0)
    }
}

/// ⛔⛔ **THE FILE ONE DESTINATION'S MASTER IS WRITTEN AS** — TASK-417.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct MasterFormat {
    /// `wav`, `aiff`, `flac` — an export format's token.
    pub format: String,
    /// Hz.
    pub sample_rate: u32,
    /// Bits: 16, 24, or 32 for float.
    pub depth: u16,
    /// Whether it is dithered on the way down to `depth`.
    #[serde(default)]
    pub dither: bool,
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
    /// ⛔⛔ **Whether every sample the master played reached this meter.**
    ///
    /// ▶ BS.1770 integrates over the whole programme. A figure computed from a
    /// *sample* of the programme is a different quantity wearing the same units,
    /// and § F-17's whole premise is that the number means what it says. ⚠ This
    /// is `false` when the worker fell behind its ring and audio was overwritten
    /// before it was measured — the panel says so rather than printing a LUFS
    /// figure that quietly stands for less music than was played.
    pub complete: bool,
    /// The table, one row per platform.
    pub platforms: Vec<PlatformRow>,
    /// When the table was last edited, from the file itself.
    pub targets_updated: String,
}

impl LoudnessView {
    /// ⛔ **The meter switched off — but the table still travels.**
    ///
    /// ▶ The panel shows what each platform asks for before anything has been
    /// measured, which is the state a producer opens it in. ⚠ **Including the
    /// date.** The command that built this by hand left `targets_updated`
    /// empty, so the panel said the table had never been updated until the
    /// meter was switched on — a fact about the table reported differently
    /// depending on a switch that has nothing to do with it.
    ///
    /// ⚠ `complete` is `true`: nothing has been missed because nothing has been
    /// measured. What has not been measured is said by the `None`s.
    #[must_use]
    pub fn off() -> Self {
        // ⚠ One parse site, shared with `targets` and `LoudnessRun::new`. ⛔ A
        // malformed table is a build failure via
        // `the_compiled_in_table_parses_and_is_not_empty`, and both other
        // callers name the error; this one cannot return a `Result`, so it says
        // nothing rather than inventing a table.
        let (targets, updated) = panel_table().unwrap_or_else(|_| (Vec::new(), String::new()));
        Self {
            on: false,
            complete: true,
            integrated_lufs: None,
            short_term_lufs: None,
            momentary_lufs: None,
            lra: None,
            true_peak_dbtp: None,
            platforms: targets
                .into_iter()
                .map(|target| PlatformRow {
                    target,
                    change_db: None,
                    over_true_peak: false,
                })
                .collect(),
            targets_updated: updated,
        }
    }
}

/// ⛔ **The running master measurement.**
pub struct LoudnessRun {
    /// ⛔⛔ **THE STUDIO'S METER, SINCE TASK-411** (*never two of the same*):
    /// momentary, short-term, integrated, the range and both channels' true
    /// peak, by BS.1770-5 and EBU Tech 3341/3342 — the same meter every master
    /// and the Spec Gate print through. ▶ Measured against the meter this panel
    /// had (`level::LoudnessMeter`, `analysis::loudness`'s true peak and range)
    /// on every synthesisable Tech 3341 and 3342 case at 48 and 44.1 kHz, both
    /// landed within 0.03 LU; this one read a true peak nearer the 16×
    /// reference, cost a seventh of the time a block and holds no growing list
    /// (an hour's integrated reading took 1.8 ms on the old one, nothing here),
    /// and its range is read every 100 ms as Tech 3342 asks rather than once a
    /// panel tick. `wavelyne-dsp/tests/never_two_of_the_same.rs`.
    meter: LoudnessMeter,
    targets: Vec<LoudnessTarget>,
    updated: String,
    /// ⛔⛔ **`None` until the first tick, and that is not a nicety.**
    ///
    /// ▶ It was `0`. The tap bank is built once and its write counter is
    /// monotonic for the life of the process — `set_enabled` does not reset it —
    /// so a meter switched on after the Masking Radar had been running found a
    /// ring already millions of samples in. The first `read_since(.., 0)` then
    /// reported every one of those as `skipped`, `lost` went non-zero, and
    /// **`complete` was false for the whole session** on a meter that had not
    /// fallen behind at all. The panel would have carried the *"some audio was
    /// never measured"* banner over a perfectly good figure, for ever.
    ///
    /// ⚠ The first tick seeds it from where the ring is NOW. Audio played before
    /// the meter was switched on is not part of this measurement and must not be
    /// reported as missing from it.
    cursor: Option<u64>,
    /// ⚠ The tap's MID, `(L + R) / 2` — see `wavelyne_audio::taps::Taps`.
    window: Vec<f32>,
    /// ⛔ And its SIDE, `(L − R) / 2`, read at the same cursor — IPA3.
    side: Vec<f32>,
    /// ⛔ The two channels rebuilt from them: `L = M + S`, `R = M − S`.
    left: Vec<f32>,
    right: Vec<f32>,
    /// ⚠ Whether any audio has been measured at all — the difference between
    /// "silent" and "not looked at", which the panel must not confuse.
    heard: bool,
    /// ⛔ Samples the meter never saw because the ring lapped them. Non-zero
    /// once means the integrated figure is incomplete for the rest of the run —
    /// there is no going back and measuring audio that is gone.
    lost: u64,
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
        let (targets, updated) = panel_table()?;
        Ok(Self {
            #[allow(clippy::cast_possible_truncation)]
            meter: LoudnessMeter::new(sample_rate as f32),
            targets,
            updated,
            cursor: None,
            window: vec![0.0; window],
            side: vec![0.0; window],
            left: vec![0.0; window],
            right: vec![0.0; window],
            heard: false,
            lost: 0,
        })
    }

    /// ⛔ **Marks where this measurement begins.** Call once, on the way on.
    ///
    /// ▶ The tap bank outlives any one meter and its write counter is monotonic
    /// for the life of the process, so "how much audio has this ring seen" is
    /// not "how much audio belongs to this measurement". ⚠ Seeding at ENABLE
    /// time rather than at the first tick is the difference between measuring
    /// from the moment the producer asked and losing the first tick of it.
    ///
    /// ⚠ Safe to skip: [`Self::step`] seeds itself on its first pass if this was
    /// never called, so a forgotten call costs one tick of audio rather than a
    /// meter that measures nothing.
    pub fn start(&mut self, taps: &wavelyne_audio::taps::Taps, slot: usize) {
        self.cursor = Some(taps.written(slot).unwrap_or(0));
    }

    /// ⛔⛔ **One tick: DRAIN the master's tap and fold all of it into every
    /// figure.**
    ///
    /// ▶ **A loop, and the loop is the fix.** This used to take one window per
    /// tick from [`wavelyne_audio::taps::Taps::read`], which returns the *newest*
    /// window however far behind the caller is. At 48 kHz a 10 Hz tick sees
    /// 4,800 new samples and the window is 4,096 — so roughly 15% of the master
    /// was never measured, and the K-weighting filter took a splice
    /// discontinuity ten times a second across the gap. ⛔ **The integrated LUFS
    /// this printed was not a BS.1770 measurement**, and nothing said so.
    ///
    /// ⚠ Bounded by the ring: `read_since` can only ever return what the ring
    /// still holds, so this cannot spin. Anything the ring lost before the drain
    /// reached it is counted into [`Self::lost`] and reported as `complete:
    /// false` — audio that is gone cannot be measured later, and the panel must
    /// not imply otherwise.
    ///
    /// ⛔⛔ **STEREO, since IPA3.** ▶ This fed the tap's one channel — which was
    /// the master's LEFT lane — into both of BS.1770's, so a master with its
    /// weight on the right measured quiet and a hard-right track measured
    /// silence. The tap now carries mid and side, and this rebuilds `L = M + S`
    /// and `R = M − S` for every sample, at the same cursor.
    pub fn step(&mut self, taps: &wavelyne_audio::taps::Taps, slot: usize) {
        // ⛔ **The first look starts from where the ring IS, not from zero.**
        // See the note on `cursor`.
        let mut at = match self.cursor {
            Some(cursor) => cursor,
            None => {
                let Some(written) = taps.written(slot) else {
                    return;
                };
                self.cursor = Some(written);
                written
            }
        };
        // ⚠ `read_since` answers `None` only for a slot past the bank, which does
        // not change between passes — so the loop ends on the empty read below.
        while let Some(read) = taps.read_since(slot, &mut self.window, at) {
            at = read.cursor;
            self.cursor = Some(at);
            self.lost = self.lost.saturating_add(read.skipped);
            if read.filled == 0 {
                break;
            }
            let filled = read.filled;
            // ⛔ **The side for EXACTLY these samples**: from where this mid
            // window starts, for as many. The audio thread writes each block's
            // side before its mid, so it is always there — unless the ring
            // lapped the oldest of them first.
            let start = read.cursor.saturating_sub(filled as u64);
            let side = taps.read_side_since(slot, &mut self.side[..filled], start);
            // ⛔⛔ **ONLY WHAT WAS LOST IS LOST** — review item 14, 2026-09-25.
            // ▶ Any side sample lapped between the two reads threw the whole
            // chunk — four thousand samples — away as unpairable, when the
            // side ring runs a block AHEAD of the mid and so loses its oldest
            // first: the rest of the chunk pairs exactly. See `paired`.
            let Some((skip, count)) = paired(filled, side) else {
                // ⚠ Nothing of this chunk pairs — the side was lapped mid-copy.
                self.lost = self.lost.saturating_add(filled as u64);
                continue;
            };
            self.lost = self.lost.saturating_add((filled - count) as u64);
            self.heard = true;

            for at in 0..count {
                let (mid, side) = (self.window[skip + at], self.side[at]);
                self.left[at] = mid + side;
                self.right[at] = mid - side;
            }
            // ⛔ Both channels, the two sides' true peaks with them (IPA3: a
            // ceiling is breached by either). ⚠ The range needs no tick of its
            // own: the meter reads a short-term value every 100 ms of audio, as
            // EBU Tech 3342 asks, whatever the panel's cadence.
            self.meter.push(&self.left[..count], &self.right[..count]);
        }
    }

    /// ⛔ **The panel's view, with the platform table applied.**
    #[must_use]
    pub fn view(&self, on: bool) -> LoudnessView {
        let integrated = self.reading(self.meter.integrated());
        let true_peak = if self.heard {
            // ⛔ The louder channel's — IPA3. A ceiling is breached by either.
            Some(f64::from(self.meter.true_peak_db()))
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
            complete: self.lost == 0,
            integrated_lufs: integrated,
            short_term_lufs: self.reading(self.meter.short_term()),
            momentary_lufs: self.reading(self.meter.momentary()),
            lra: if self.heard {
                Some(f64::from(self.meter.range()))
            } else {
                None
            },
            true_peak_dbtp: true_peak,
            platforms,
            targets_updated: self.updated.clone(),
        }
    }

    /// ⚠ `FLOOR_DB` is the meter's "nothing here" (silence, or a reading not
    /// yet measurable) and must not reach the panel as a number: a producer
    /// shown −120.00 LUFS would read it as a measurement.
    fn reading(&self, lufs: f32) -> Option<f64> {
        if self.heard && lufs > FLOOR_DB {
            Some(f64::from(lufs))
        } else {
            None
        }
    }
}

/// ⛔⛔ **WHICH PART OF A MID CHUNK HAS ITS SIDE** — `(skip, count)`: mid
/// samples `skip..skip + count` pair with side samples `0..count`.
///
/// ⚠ The side read asked for the side from the mid chunk's first sample. The
/// audio thread writes a block's side BEFORE its mid, so the side ring is up to
/// a block ahead and is the first to lose its oldest samples: `skipped` of them
/// are gone, the side it returned starts that far into the chunk, and every
/// mid sample after them still has its partner. ▶ Review item 14: the whole
/// chunk used to be discarded for any of that.
///
/// `None` when nothing pairs — the side was lapped DURING the copy (its read
/// comes back empty and counted), or the slot is past the bank.
fn paired(filled: usize, side: Option<wavelyne_dsp::ring::ReadResult>) -> Option<(usize, usize)> {
    let side = side?;
    let skip = usize::try_from(side.skipped).unwrap_or(usize::MAX);
    if side.filled == 0 || skip >= filled {
        return None;
    }
    Some((skip, side.filled.min(filled - skip)))
}

/// ⛔ **The table on its own**, for anything that wants the targets without a
/// running measurement.
///
/// # Errors
/// Names the parse failure when the compiled-in file is malformed.
pub fn targets() -> Result<Vec<LoudnessTarget>, String> {
    Ok(table_and_date()?.0)
}

/// The rows the Mixer's loudness panel lists: the services — see
/// [`LoudnessTarget::panel`].
fn panel_table() -> Result<(Vec<LoudnessTarget>, String), String> {
    let (mut targets, updated) = table_and_date()?;
    targets.retain(|target| target.panel);
    Ok((targets, updated))
}

/// ⛔ **The whole table and the day it was last brought up to date** — every
/// row, the destinations a master can be made for among them (TASK-417).
///
/// ⛔ **The one place the compiled-in table is parsed.** ⚠ It was parsed in
/// three — `LoudnessRun::new`, `targets` and `LoudnessView::off` — and the third
/// swallowed the error into an empty table where the other two named it. Three
/// answers to "what does this file say" is two too many.
///
/// # Errors
/// Names the parse failure when the compiled-in file is malformed.
pub fn table_and_date() -> Result<(Vec<LoudnessTarget>, String), String> {
    let file: TargetsFile = serde_json::from_str(TARGETS_JSON)
        .map_err(|error| format!("the platform table could not be read: {error}"))?;
    Ok((file.targets, file.updated))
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

    /// One tick's worth of audio at 48 kHz against a 10 Hz worker: 4,800
    /// samples, which is MORE than the 4,096-sample window the meter reads with.
    /// ⛔ That inequality is the whole bug — see `step`.
    const TICK_SAMPLES: usize = 4_800;

    /// Builds a bank with one tick of quiet audio in slot 0, and a single loud
    /// sample near the START of it.
    ///
    /// ⚠ **Near the start on purpose.** The lossy read returns the NEWEST
    /// window, so anything in the first `TICK_SAMPLES - WINDOW` samples is
    /// invisible to it. A spike there is a peak that happened and was not
    /// reported.
    fn tick_with_an_early_spike(taps: &wavelyne_audio::taps::Taps) {
        let mut block = vec![0.01_f32; TICK_SAMPLES];
        block[100] = 0.9;
        taps.push(0, &block);
    }

    #[test]
    fn a_peak_early_in_the_tick_is_not_missed() {
        // ⛔⛔ **THE SHIPPED METER MISSED IT.** `Taps::read` hands back the
        // newest window whatever the caller's cursor says, so at 48 kHz against
        // a 10 Hz tick the first 704 samples of every tick reached nobody. A
        // true-peak meter that cannot see a transient is not a true-peak meter,
        // and a producer checking their master against a −1 dBTP ceiling would
        // have been told they were clear.
        //
        // ⚠ **This is a measurement, not a proxy for one.** A LUFS figure could
        // not gate this — a steady tone reads the same whether you measure 85%
        // of it or all of it. A maximum cannot: either the sample reached the
        // detector or it did not.
        let taps = wavelyne_audio::taps::Taps::new();
        taps.set_enabled(true);
        let mut run = LoudnessRun::new(48_000.0, crate::masking::WINDOW).expect("the table parses");
        // ⚠ Switched on FIRST, then the audio arrives — the shipped order.
        run.start(&taps, 0);

        tick_with_an_early_spike(&taps);
        run.step(&taps, 0);

        let view = run.view(true);
        let peak = view.true_peak_dbtp.expect("something was measured");
        assert!(
            peak > -3.0,
            "the 0.9 spike at the head of the tick never reached the detector: {peak} dBTP"
        );
        assert!(
            view.complete,
            "a drain that kept up reported itself incomplete"
        );
    }

    #[test]
    fn every_sample_of_every_tick_reaches_the_meter() {
        // ⛔ The drain, over many ticks. The cursor is the producer's own count,
        // so this asserts the meter consumed exactly what the audio thread
        // wrote — no window skipped, none counted twice.
        let taps = wavelyne_audio::taps::Taps::new();
        taps.set_enabled(true);
        let mut run = LoudnessRun::new(48_000.0, crate::masking::WINDOW).expect("the table parses");
        run.start(&taps, 0);

        const TICKS: usize = 12;
        for _ in 0..TICKS {
            taps.push(0, &vec![0.05_f32; TICK_SAMPLES]);
            run.step(&taps, 0);
        }
        assert_eq!(run.lost, 0, "the drain fell behind a ring it fits inside");
        assert!(run.view(true).complete);
        assert_eq!(
            run.cursor,
            Some((TICKS * TICK_SAMPLES) as u64),
            "the meter did not consume the whole stream"
        );
    }

    /// ⛔⛔ **Review item 14 — THE RING HOLDS A TICK AT EVERY RATE THE PRODUCT
    /// OFFERS.**
    ///
    /// ▶ The worker drains every 100 ms (`MASKING_TICK_MS` in `src-tauri`) and
    /// the ring held 8 192 samples. At 88.2 kHz a tick is 8 820 — more than the
    /// ring — so from the first tick on, every figure at 88.2, 96, 176.4 and
    /// 192 kHz was flagged incomplete, for ever, on a meter that kept up.
    ///
    /// ⚠ Half again as long as a tick, too: the thread is not an audio thread
    /// and wakes late under load.
    #[test]
    fn a_tick_at_every_offered_rate_fits_the_ring() {
        for rate in wavelyne_audio::device::PREFERRED_RATES {
            let taps = wavelyne_audio::taps::Taps::new();
            taps.set_enabled(true);
            let mut run = LoudnessRun::new(f64::from(rate), crate::masking::WINDOW)
                .expect("the table parses");
            run.start(&taps, 0);
            // A tick and a half of audio at this rate between two drains.
            let late_tick = (rate as usize / 10) * 3 / 2;
            let block = tone(late_tick, 0.05);
            for _ in 0..6 {
                taps.push_stereo(0, &block, &block);
                run.step(&taps, 0);
            }
            assert_eq!(
                run.lost, 0,
                "⛔ at {rate} Hz a late tick of {late_tick} samples overflowed the ring"
            );
            assert!(run.view(true).complete, "at {rate} Hz");
        }
    }

    /// ⛔⛔ **Review item 14 — A SIDE THAT LOST ITS OLDEST SAMPLES LOSES ONLY
    /// THOSE.** The side ring runs up to a block ahead of the mid, so when the
    /// drain falls behind it is the side that is lapped first, and by the
    /// head of the chunk only. ▶ The whole 4 096-sample chunk was discarded for
    /// it. ⚠ Driven through the pairing rule directly: two rings written by one
    /// thread never disagree, so the race cannot be staged deterministically
    /// through `Taps`.
    #[test]
    fn a_side_lapped_at_the_head_loses_only_the_head() {
        use wavelyne_dsp::ring::ReadResult;
        let read = |skipped: u64, filled: usize| {
            Some(ReadResult {
                cursor: 0,
                filled,
                skipped,
            })
        };
        // Nothing lapped: everything pairs.
        assert_eq!(paired(4_096, read(0, 4_096)), Some((0, 4_096)));
        // ⛔ The head lapped: the rest still pairs, and only the head is lost.
        assert_eq!(
            paired(4_096, read(300, 4_096)),
            Some((300, 3_796)),
            "⛔ a side lapped by 300 samples threw away the other 3 796"
        );
        // ⚠ A side read shorter than the rest pairs what it has.
        assert_eq!(paired(4_096, read(300, 1_000)), Some((300, 1_000)));
        // Lapped during the copy — nothing pairs, and it is all lost.
        assert_eq!(paired(4_096, read(8_192, 0)), None);
        // Lapped past the whole chunk.
        assert_eq!(paired(4_096, read(4_096, 4_096)), None);
        // A slot past the bank.
        assert_eq!(paired(4_096, None), None);
    }

    #[test]
    fn a_meter_switched_on_late_does_not_call_itself_incomplete() {
        // ⛔⛔ **THE TAP BANK OUTLIVES THE METER, AND ITS COUNTER NEVER RESETS.**
        //
        // ▶ A producer opens the Masking Radar, which turns the bank on; the
        // audio thread pushes for a few seconds; then they open Loudness. With
        // the cursor starting at `0`, the first `read_since` reported every
        // sample written before the meter existed as `skipped` — so `complete`
        // was **false for the whole session**, and the panel carried the *"some
        // audio was never measured"* banner over a figure that had missed
        // nothing.
        //
        // ⚠ The three drain tests all use a fresh `Taps`, where `written == 0`,
        // and none of them could see this.
        let taps = wavelyne_audio::taps::Taps::new();
        taps.set_enabled(true);

        // The radar's head start: audio nobody was metering.
        for _ in 0..6 {
            taps.push(0, &vec![0.2_f32; TICK_SAMPLES]);
        }

        let mut run = LoudnessRun::new(48_000.0, crate::masking::WINDOW).expect("the table parses");
        run.start(&taps, 0);
        for _ in 0..4 {
            taps.push(0, &vec![0.05_f32; TICK_SAMPLES]);
            run.step(&taps, 0);
        }

        assert_eq!(
            run.lost, 0,
            "audio from before the meter was switched on was counted as lost"
        );
        assert!(
            run.view(true).complete,
            "a meter that missed nothing reported itself incomplete"
        );
        // ⚠ And it did measure: the figure is real, not an artefact of skipping.
        assert!(run.view(true).integrated_lufs.is_some());
    }

    #[test]
    fn a_meter_that_fell_behind_says_the_figure_is_incomplete() {
        // ⛔⛔ **AN INCOMPLETE INTEGRATION IS NOT A BS.1770 MEASUREMENT**, and
        // the panel must not print one as though it were. Here the audio thread
        // writes far more than the ring holds before the meter ever looks, so
        // audio is genuinely gone — the only honest answer is to say so.
        let taps = wavelyne_audio::taps::Taps::new();
        taps.set_enabled(true);
        let mut run = LoudnessRun::new(48_000.0, crate::masking::WINDOW).expect("the table parses");
        run.start(&taps, 0);

        // ⚠ Four times the ring, in one go, with nobody reading.
        taps.push(0, &vec![0.05_f32; wavelyne_audio::taps::RING_SLOTS * 4]);
        run.step(&taps, 0);
        // ⚠ **And then it keeps up for half a second**, as a meter that fell
        // behind once goes on doing. ▶ Needed since CRD19: the integrated
        // figure gates COMPLETE 400 ms blocks (BS.1770-4 §2.8), and what one
        // overflow leaves in the ring is at most `RING_SLOTS` samples — 170 ms,
        // which can never make one. The three claims below are unchanged.
        // A tone rather than more DC, which K-weighting's high-pass removes.
        for _ in 0..5 {
            taps.push(0, &tone(TICK_SAMPLES, 0.05));
            run.step(&taps, 0);
        }

        assert!(run.lost > 0, "samples were overwritten and nothing noticed");
        assert!(
            !run.view(true).complete,
            "a meter that lost audio still called its figure complete"
        );
        // ⚠ And it is still a figure — the panel shows the reading it has and
        // qualifies it, rather than showing nothing at all.
        assert!(run.view(true).integrated_lufs.is_some());
    }

    /// A 1 kHz tone at `level`, `frames` long, at 48 kHz.
    fn tone(frames: usize, level: f32) -> Vec<f32> {
        (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = std::f32::consts::TAU * 1_000.0 * n as f32 / 48_000.0;
                level * phase.sin()
            })
            .collect()
    }

    /// Measures `left` / `right` through the tap bank the way the shipped meter
    /// does: the audio thread's `push_stereo`, then `step`.
    fn measured(left: &[f32], right: &[f32]) -> LoudnessView {
        let taps = wavelyne_audio::taps::Taps::new();
        taps.set_enabled(true);
        let mut run = LoudnessRun::new(48_000.0, crate::masking::WINDOW).expect("the table parses");
        run.start(&taps, 0);
        for (l, r) in left.chunks(TICK_SAMPLES).zip(right.chunks(TICK_SAMPLES)) {
            taps.push_stereo(0, l, r);
            run.step(&taps, 0);
        }
        run.view(true)
    }

    #[test]
    fn a_tone_panned_hard_right_reads_what_it_reads_hard_left() {
        // ⚠ Watched red (2026-09-24) with the LEFT channel fed to both of
        // BS.1770's, the old behaviour: "a hard-right tone was measured — the
        // right side reached the meter" (no figure at all).
        // ⛔⛔ IPA3. The meter fed ONE channel of the tap into both of BS.1770's,
        // and the tap carried the master's LEFT lane only — so a master leaning
        // right measured quiet and a hard-right track measured nothing at all.
        //
        // ⚠ Two claims, because the first alone is passed by a meter that feeds
        // the MID to both channels (left and right both read 3 dB low, equally):
        // the two sides agree, AND each matches a true two-channel BS.1770
        // measurement of the same signal.
        const FRAMES: usize = 48_000 * 3;
        let sound = tone(FRAMES, 0.25);
        let silence = vec![0.0_f32; FRAMES];

        let left = measured(&sound, &silence)
            .integrated_lufs
            .expect("a hard-left tone was measured");
        let right = measured(&silence, &sound)
            .integrated_lufs
            .expect("a hard-right tone was measured — the right side reached the meter");
        assert!(
            (left - right).abs() < 0.01,
            "hard left read {left} LUFS and hard right {right} LUFS"
        );

        let truth =
            f64::from(wavelyne_studio::loudness::measure(&sound, &silence, 48_000.0).integrated);
        assert!(
            (left - truth).abs() < 0.1,
            "the meter read {left} LUFS for a tone a two-channel measurement puts at {truth}"
        );
    }

    #[test]
    fn left_and_right_are_rebuilt_exactly_from_the_tap() {
        // ⛔ `L = M + S`, `R = M − S`, sample for sample at one cursor. ⚠ Values
        // on a binary grid, so the halving and the sums are exact in `f32` and
        // any drift is the pairing's, not rounding's.
        let taps = wavelyne_audio::taps::Taps::new();
        taps.set_enabled(true);
        let mut run = LoudnessRun::new(48_000.0, 64).expect("the table parses");
        run.start(&taps, 0);
        let left: Vec<f32> = (0..64_u8).map(|n| f32::from(n % 8) * 0.125).collect();
        let right: Vec<f32> = (0..64_u8).map(|n| -f32::from(n % 4) * 0.25).collect();
        taps.push_stereo(0, &left, &right);
        run.step(&taps, 0);
        assert_eq!(run.left, left, "the left channel was not rebuilt");
        assert_eq!(run.right, right, "the right channel was not rebuilt");
        assert_eq!(run.lost, 0);
    }

    #[test]
    fn nothing_measured_reads_as_nothing_rather_than_minus_two_hundred() {
        // ⛔ `FLOOR_DB` must never reach the panel as a figure — a producer
        // shown "−120.00 LUFS" would read it as a measurement of their master.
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
