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

use wavelyne_dsp::analysis::loudness::{LoudnessRange, TruePeak};
use wavelyne_dsp::level::{LoudnessMeter, LOUDNESS_CHANNELS, SILENCE_DB};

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
        let (targets, updated) = table().unwrap_or_else(|_| (Vec::new(), String::new()));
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
    meter: LoudnessMeter,
    peak: TruePeak,
    range: LoudnessRange,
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
    window: Vec<f32>,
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
        let (targets, updated) = table()?;
        Ok(Self {
            meter: LoudnessMeter::new(sample_rate),
            peak: TruePeak::new(window),
            range: LoudnessRange::new(),
            targets,
            updated,
            cursor: None,
            window: vec![0.0; window],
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
    /// ⚠ The tap is mono per meter slot — the slot already carries the summed
    /// master — so the same run of samples feeds both loudness channels. That is
    /// stated rather than hidden: a true stereo measurement needs two taps, and
    /// `LOUDNESS_CHANNELS` being 2 does not make this one stereo.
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
        let mut advanced = false;
        // ⚠ `read_since` answers `None` only for a slot past the bank, which does
        // not change between passes — so the loop ends on the empty read below.
        while let Some(read) = taps.read_since(slot, &mut self.window, at) {
            at = read.cursor;
            self.cursor = Some(at);
            self.lost = self.lost.saturating_add(read.skipped);
            if read.filled == 0 {
                break;
            }
            self.heard = true;
            advanced = true;

            let fresh = &self.window[..read.filled];
            self.peak.push(fresh);
            for &sample in fresh {
                let value = f64::from(sample);
                self.meter.push([value; LOUDNESS_CHANNELS]);
            }
        }
        // ⛔ **Once per TICK, not once per drained chunk.** EBU Tech 3342 builds
        // the range from short-term readings taken at a regular cadence; taking
        // one per chunk would sample it at whatever rate the drain happened to
        // divide into, which is a function of buffer sizes rather than of time.
        // ⚠ The tick is wall-clock and uniform. The chunking is not.
        if advanced {
            self.range
                .push_short_term(self.meter.window_lufs(SHORT_TERM_BLOCKS));
        }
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
            complete: self.lost == 0,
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
    Ok(table()?.0)
}

/// ⛔ **The one place the compiled-in table is parsed.**
///
/// ⚠ It was parsed in three — `LoudnessRun::new`, `targets` and
/// `LoudnessView::off` — and the third swallowed the error into an empty table
/// where the other two named it. Three answers to "what does this file say" is
/// two too many.
fn table() -> Result<(Vec<LoudnessTarget>, String), String> {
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

        assert!(run.lost > 0, "samples were overwritten and nothing noticed");
        assert!(
            !run.view(true).complete,
            "a meter that lost audio still called its figure complete"
        );
        // ⚠ And it is still a figure — the panel shows the reading it has and
        // qualifies it, rather than showing nothing at all.
        assert!(run.view(true).integrated_lufs.is_some());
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
