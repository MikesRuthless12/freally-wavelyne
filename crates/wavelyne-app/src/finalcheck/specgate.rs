//! ⛔⛔ **THE SPEC GATE** — Phase M6, TASK-419 (PRD FR-127), Freally Finalcheck's
//! plan (FR-010–FR-015, § 8) made Wavelyne's.
//!
//! ▶ An exported file measured against a delivery spec: PASS, FAIL, WARN or N/A
//! per rule, the measured value, the limit and the margin, the simplest fix for
//! each rule that missed, and — when one gain change satisfies every level rule —
//! that one gain (Finalcheck's magic moment: *"Reduce gain by 4.2 dB satisfies
//! both"*).
//!
//! # ⛔ Thirteen rule kinds ([`Rule`])
//!
//! integrated loudness (a target ± a tolerance), short-term max, momentary max,
//! loudness range max, true peak max, sample peak max, sample rate, bit depth,
//! channels (each a set allowed), length (a min and/or a max), leading and
//! trailing silence max, and the longest run of clipped samples. Each is a
//! *fail* or a *warn*. ⛔ **An unknown kind refuses the whole table** — a rule a
//! build does not understand is never quietly skipped (Finalcheck NFR-13).
//!
//! # ⛔ The gain-fix solver ([`gain_fix`])
//!
//! A gain of *g* dB moves the integrated, short-term, momentary, sample-peak and
//! true-peak figures by exactly *g*, so each level rule allows an interval of
//! gains; they are intersected and the gain nearest zero chosen, rounded AWAY
//! from zero to a tenth of a dB so the suggestion really passes. ⛔ An empty
//! intersection is said as one: gain alone cannot do it — it needs limiting or a
//! remaster. Never an invented fix.
//!
//! # ⛔ The targets are editable data ([`SpecTable`])
//!
//! `data/spec-targets.json` is shipped and never written; the producer's edits
//! are kept in this machine's data folder. Each target carries the day its
//! numbers were read and where (`lastVerified`, `sourceNote`); never verified,
//! or more than [`STALE_DAYS`] ago, it is shown unverified.
//!
//! # ⚠ Reading the file
//!
//! A WAV is read a block at a time (`wavelyne_explorer::stream::Source`, whose
//! guard refuses anything that is not a plain local file), so any length is
//! measured holding a block. Every other format goes through the extractor's
//! decode door (`freally_extract::decode`), which reads the file whole and is
//! bounded: 128 MB of file, [`MAX_DECODED_SECONDS`] of audio.
//!
//! ⚠ **Loudness is measured over the first two channels** — BS.1770's channel
//! weights for surround are not built (the studio's meter is stereo), so a
//! 5.1 file's loudness is its front pair's, and the facts still say six
//! channels. A mono file is one channel weighted 1, as BS.1770 has it.

use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use wavelyne_studio::loudness::PrintMeter;

use super::reading;

/// The shipped table, compiled in (a `../` in `bundle.resources` breaks an
/// installed build — see TASK-124).
const SHIPPED: &str = include_str!("../../../../data/spec-targets.json");

/// ⛔ The file the producer's edited table is kept in, in the data folder.
pub const USER_FILE: &str = "spec-targets.json";

/// A target older than this, in days, is shown unverified (Finalcheck FR-014).
pub const STALE_DAYS: i64 = 180;

/// The longest non-WAV file the decode door is asked for, seconds.
pub const MAX_DECODED_SECONDS: u32 = 1_800;

/// ⛔ **Silence**, for the leading- and trailing-silence rules: a sample under
/// −60 dBFS on every channel.
pub const SILENCE_DBFS: f64 = -60.0;

/// ⛔ **A clipped sample**: at or above this magnitude (−0.001 dBFS), so a
/// 16-bit full-scale sample, which decodes a hair under 1.0, still counts.
pub const CLIP_LEVEL: f32 = 0.999_9;

/// The 100 ms sub-blocks a print must fill before it has a momentary reading
/// (400 ms) and a short-term one and a range (3 s) — EBU Tech 3341's windows.
const MOMENTARY_SUBS: u64 = 4;
/// See [`MOMENTARY_SUBS`].
const SHORT_TERM_SUBS: u64 = 30;

/// FAIL or WARN when a rule is missed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    /// Missing it fails the file.
    Fail,
    /// Missing it is a warning.
    Warn,
}

/// ⛔⛔ **ONE RULE OF A DELIVERY SPEC — THE THIRTEEN KINDS.**
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Rule {
    /// The integrated loudness within `tolerance` LU of `target` LUFS.
    IntegratedLufs {
        /// LUFS.
        target: f64,
        /// LU, either side.
        tolerance: f64,
        /// Fail or warn.
        severity: Severity,
    },
    /// The loudest 3 s at most `max` LUFS.
    ShortTermMax {
        /// LUFS.
        max: f64,
        /// Fail or warn.
        severity: Severity,
    },
    /// The loudest 400 ms at most `max` LUFS.
    MomentaryMax {
        /// LUFS.
        max: f64,
        /// Fail or warn.
        severity: Severity,
    },
    /// The loudness range (EBU Tech 3342) at most `max` LU.
    RangeMax {
        /// LU.
        max: f64,
        /// Fail or warn.
        severity: Severity,
    },
    /// The true peak at most `max` dBTP.
    TruePeakMax {
        /// dBTP.
        max: f64,
        /// Fail or warn.
        severity: Severity,
    },
    /// The loudest sample at most `max` dBFS.
    SamplePeakMax {
        /// dBFS.
        max: f64,
        /// Fail or warn.
        severity: Severity,
    },
    /// The sample rate one of `allowed`, Hz.
    SampleRate {
        /// Hz.
        allowed: Vec<u32>,
        /// Fail or warn.
        severity: Severity,
    },
    /// The bit depth one of `allowed` (a lossy file has none: N/A).
    BitDepth {
        /// Bits.
        allowed: Vec<u16>,
        /// Fail or warn.
        severity: Severity,
    },
    /// The channel count one of `allowed`.
    Channels {
        /// Channels.
        allowed: Vec<u16>,
        /// Fail or warn.
        severity: Severity,
    },
    /// The length at least `min` and at most `max` seconds (either may be absent).
    Length {
        /// Seconds.
        min: Option<f64>,
        /// Seconds.
        max: Option<f64>,
        /// Fail or warn.
        severity: Severity,
    },
    /// At most `max` seconds of silence before the first sound.
    LeadingSilenceMax {
        /// Seconds.
        max: f64,
        /// Fail or warn.
        severity: Severity,
    },
    /// At most `max` seconds of silence after the last sound.
    TrailingSilenceMax {
        /// Seconds.
        max: f64,
        /// Fail or warn.
        severity: Severity,
    },
    /// No more than `max` samples in a row at full scale on any channel.
    ClippingRunMax {
        /// Samples.
        max: u32,
        /// Fail or warn.
        severity: Severity,
    },
}

impl Rule {
    /// Fail or warn.
    #[must_use]
    pub fn severity(&self) -> Severity {
        match self {
            Self::IntegratedLufs { severity, .. }
            | Self::ShortTermMax { severity, .. }
            | Self::MomentaryMax { severity, .. }
            | Self::RangeMax { severity, .. }
            | Self::TruePeakMax { severity, .. }
            | Self::SamplePeakMax { severity, .. }
            | Self::SampleRate { severity, .. }
            | Self::BitDepth { severity, .. }
            | Self::Channels { severity, .. }
            | Self::Length { severity, .. }
            | Self::LeadingSilenceMax { severity, .. }
            | Self::TrailingSilenceMax { severity, .. }
            | Self::ClippingRunMax { severity, .. } => *severity,
        }
    }
}

/// What kind of destination a target is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum SpecCategory {
    /// A streaming service.
    Streaming,
    /// A broadcaster.
    Broadcast,
    /// A disc.
    Disc,
    /// A distributor.
    Distributor,
    /// The producer's own.
    Custom,
}

/// ⛔ **One delivery spec.**
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct SpecTarget {
    /// A stable id.
    pub id: String,
    /// What it is called (a shipped one is shown in the producer's language by
    /// its id until they edit it).
    pub label: String,
    /// What kind of destination.
    pub category: SpecCategory,
    /// ⛔ The day its numbers were read, `YYYY-MM-DD`; `null` for never.
    pub last_verified: Option<String>,
    /// Where they were read.
    pub source_note: String,
    /// Whether the producer changed it.
    #[serde(default)]
    pub user_edited: bool,
    /// Its rules.
    pub rules: Vec<Rule>,
}

/// ⛔ **The table of targets.**
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct SpecTable {
    /// The file's schema.
    pub schema: u32,
    /// The table's own version (a date).
    pub table_version: String,
    /// Every target.
    pub targets: Vec<SpecTarget>,
}

/// ⛔ **The shipped table.**
///
/// # Panics
/// Never in a build whose tests pass: `the_shipped_table_is_valid` parses it.
#[must_use]
pub fn shipped() -> SpecTable {
    #[allow(clippy::expect_used)]
    let table: SpecTable = serde_json::from_str(SHIPPED).expect("the shipped spec table parses");
    table
}

/// ⛔ **The table in force**: the producer's edited one if it is there and valid,
/// else the shipped one — and, when theirs was there and refused, why (a JSON
/// path and a message). ⛔ Never half-applied: a table with one bad rule is
/// refused whole.
#[must_use]
pub fn in_force(document: Option<&str>) -> (SpecTable, Option<String>) {
    let Some(text) = document else {
        return (shipped(), None);
    };
    match parse(text) {
        Ok(table) => (table, None),
        Err(why) => (shipped(), Some(why)),
    }
}

/// A table from its JSON, validated.
///
/// # Errors
/// Where and why it is not a table.
pub fn parse(text: &str) -> Result<SpecTable, String> {
    let table: SpecTable = serde_json::from_str(text).map_err(|error| error.to_string())?;
    validate(&table)?;
    Ok(table)
}

/// ⛔ **A table checked rule by rule**, the first problem named by its path.
///
/// # Errors
/// `targets[2].rules[1]: …` — what is wrong and where.
pub fn validate(table: &SpecTable) -> Result<(), String> {
    if table.targets.is_empty() {
        return Err("targets: a table needs at least one target".to_owned());
    }
    for (at, target) in table.targets.iter().enumerate() {
        let here = |what: &str| format!("targets[{at}]: {what}");
        if target.id.trim().is_empty() || target.id.len() > 64 {
            return Err(here("an id is 1 to 64 characters"));
        }
        if table.targets[..at]
            .iter()
            .any(|other| other.id == target.id)
        {
            return Err(here("two targets share this id"));
        }
        if target.label.trim().is_empty() || target.label.chars().count() > 80 {
            return Err(here("a label is 1 to 80 characters"));
        }
        if target.source_note.chars().count() > 600 {
            return Err(here("the source note is longer than 600 characters"));
        }
        if let Some(date) = &target.last_verified {
            if days_of(date).is_none() {
                return Err(here("lastVerified is a date, YYYY-MM-DD"));
            }
        }
        if target.rules.len() > 32 {
            return Err(here("at most 32 rules"));
        }
        for (index, rule) in target.rules.iter().enumerate() {
            check_rule(rule).map_err(|why| format!("targets[{at}].rules[{index}]: {why}"))?;
        }
    }
    Ok(())
}

/// One rule's numbers, held to what a meter can read.
fn check_rule(rule: &Rule) -> Result<(), &'static str> {
    let level = |value: f64| value.is_finite() && (-70.0..=24.0).contains(&value);
    let positive = |value: f64| value.is_finite() && (0.0..=86_400.0).contains(&value);
    match rule {
        Rule::IntegratedLufs {
            target, tolerance, ..
        } => {
            if !level(*target) {
                return Err("target: a loudness between -70 and +24 LUFS");
            }
            if !(tolerance.is_finite() && (0.0..=24.0).contains(tolerance)) {
                return Err("tolerance: 0 to 24 LU");
            }
        }
        Rule::ShortTermMax { max, .. }
        | Rule::MomentaryMax { max, .. }
        | Rule::TruePeakMax { max, .. }
        | Rule::SamplePeakMax { max, .. } => {
            if !level(*max) {
                return Err("max: a level between -70 and +24");
            }
        }
        Rule::RangeMax { max, .. } => {
            if !(max.is_finite() && (0.0..=60.0).contains(max)) {
                return Err("max: 0 to 60 LU");
            }
        }
        Rule::SampleRate { allowed, .. } => {
            if allowed.is_empty()
                || allowed
                    .iter()
                    .any(|&rate| !(8_000..=384_000).contains(&rate))
            {
                return Err("allowed: rates from 8000 to 384000 Hz, at least one");
            }
        }
        Rule::BitDepth { allowed, .. } => {
            if allowed.is_empty() || allowed.iter().any(|&bits| !(8..=32).contains(&bits)) {
                return Err("allowed: depths from 8 to 32 bits, at least one");
            }
        }
        Rule::Channels { allowed, .. } => {
            if allowed.is_empty() || allowed.iter().any(|&count| !(1..=16).contains(&count)) {
                return Err("allowed: 1 to 16 channels, at least one");
            }
        }
        Rule::Length { min, max, .. } => {
            if min.is_none() && max.is_none() {
                return Err("a length rule needs a min or a max");
            }
            if min.is_some_and(|value| !positive(value))
                || max.is_some_and(|value| !positive(value))
            {
                return Err("min and max: 0 to 86400 seconds");
            }
            if let (Some(min), Some(max)) = (min, max) {
                if min > max {
                    return Err("min is over max");
                }
            }
        }
        Rule::LeadingSilenceMax { max, .. } | Rule::TrailingSilenceMax { max, .. } => {
            if !positive(*max) {
                return Err("max: 0 to 86400 seconds");
            }
        }
        Rule::ClippingRunMax { .. } => {}
    }
    Ok(())
}

/// ⛔ **What a file is**, before its sound.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct FileFacts {
    /// The file's name (never its folder).
    pub name: String,
    /// `WAV`, `FLAC`, `MP3` …
    pub container: String,
    /// Hz.
    pub sample_rate: u32,
    /// The bits a sample is stored in; `null` for a lossy file.
    pub bits: Option<u16>,
    /// Whether the samples are floats.
    pub float: bool,
    /// How many channels.
    pub channels: u16,
    /// How long, seconds.
    pub seconds: f64,
}

/// ⛔ **A file, measured.** A figure that cannot be measured is `null` — never a
/// number standing for nothing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Measurement {
    /// What it is.
    pub facts: FileFacts,
    /// Integrated loudness, LUFS (`null`: under 400 ms, or no signal over the gate).
    pub integrated_lufs: Option<f64>,
    /// The loudest 3 s, LUFS.
    pub short_term_max: Option<f64>,
    /// The loudest 400 ms, LUFS.
    pub momentary_max: Option<f64>,
    /// The loudness range, LU (`null` under 3 s).
    pub range_lu: Option<f64>,
    /// True peak, dBTP.
    pub true_peak_dbtp: Option<f64>,
    /// The loudest sample, dBFS.
    pub sample_peak_dbfs: Option<f64>,
    /// Seconds of silence before the first sound (the whole file when silent).
    pub leading_silence: f64,
    /// Seconds after the last.
    pub trailing_silence: f64,
    /// The longest run of clipped samples in a row, on any channel.
    pub clipping_run: u32,
}

/// ⛔ **The meter a file is streamed through**: the studio's loudness, and the
/// silence and clipping scans, a block at a time.
pub struct FileMeter {
    print: PrintMeter,
    rate: u32,
    frame: u64,
    first_sound: Option<u64>,
    last_sound: Option<u64>,
    runs: [u32; 2],
    longest: u32,
    silence: f32,
}

impl FileMeter {
    /// A file at `rate`.
    #[must_use]
    pub fn new(rate: u32) -> Self {
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let silence = 10f64.powf(SILENCE_DBFS / 20.0) as f32;
        Self {
            print: PrintMeter::new(super::hz(rate)),
            rate,
            frame: 0,
            first_sound: None,
            last_sound: None,
            runs: [0; 2],
            longest: 0,
            silence,
        }
    }

    /// The next stretch, the file's first two channels (a mono file's right
    /// channel silent).
    pub fn push(&mut self, left: &[f32], right: &[f32]) {
        self.print.push(left, right);
        for (&l, &r) in left.iter().zip(right) {
            if l.abs() >= self.silence || r.abs() >= self.silence {
                self.first_sound.get_or_insert(self.frame);
                self.last_sound = Some(self.frame);
            }
            for (run, sample) in self.runs.iter_mut().zip([l, r]) {
                if sample.abs() >= CLIP_LEVEL {
                    *run += 1;
                    self.longest = self.longest.max(*run);
                } else {
                    *run = 0;
                }
            }
            self.frame += 1;
        }
    }

    /// The measurement, with `facts` (whose length is this meter's).
    #[must_use]
    pub fn finish(self, mut facts: FileFacts) -> Measurement {
        let rate = f64::from(self.rate.max(1));
        #[allow(clippy::cast_precision_loss)]
        let seconds = |frames: u64| frames as f64 / rate;
        facts.seconds = seconds(self.frame);
        let subs = self.print.sub_blocks();
        let report = self.print.finish();
        let (leading, trailing) = match (self.first_sound, self.last_sound) {
            (Some(first), Some(last)) => (seconds(first), seconds(self.frame - 1 - last)),
            _ => (seconds(self.frame), seconds(self.frame)),
        };
        Measurement {
            facts,
            integrated_lufs: reading(report.integrated),
            short_term_max: if subs >= SHORT_TERM_SUBS {
                reading(report.short_term_max)
            } else {
                None
            },
            momentary_max: if subs >= MOMENTARY_SUBS {
                reading(report.momentary_max)
            } else {
                None
            },
            range_lu: (subs >= SHORT_TERM_SUBS).then(|| f64::from(report.range)),
            true_peak_dbtp: reading(report.true_peak_db),
            sample_peak_dbfs: reading(report.sample_peak_db),
            leading_silence: leading,
            trailing_silence: trailing,
            clipping_run: self.longest,
        }
    }
}

/// Why a file could not be measured.
#[derive(Debug, thiserror::Error)]
pub enum SpecError {
    /// The reader refused it.
    #[error("{0}")]
    Unreadable(String),
}

/// ⛔⛔ **AN EXPORTED FILE, MEASURED** — see the module's note on reading.
///
/// # Errors
/// [`SpecError::Unreadable`], naming why.
pub fn measure_file(path: &Path) -> Result<Measurement, SpecError> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let unreadable = |why: &dyn std::fmt::Display| SpecError::Unreadable(why.to_string());
    // ⛔ **A regular file on this machine, asked before anything opens it** (Gemini's
    // review, S-21): the WAV reader asked, the others did not, and on Windows an open
    // of `\\host\share\x.mp3` hands the producer's NetNTLMv2 hash to that host; on
    // Unix a FIFO waits for ever.
    if !wavelyne_explorer::peaks::is_local_file(path)
        || !std::fs::metadata(path).is_ok_and(|meta| meta.is_file())
    {
        return Err(SpecError::Unreadable(format!(
            "{name} is not a file on this machine, so it is not measured"
        )));
    }
    if extension == "wav" || extension == "wave" {
        let mut source =
            wavelyne_explorer::stream::Source::open(path).map_err(|e| unreadable(&e))?;
        let channels = usize::from(source.channels());
        let (bits, float) = source.bits();
        let rate = source.sample_rate();
        let mut meter = FileMeter::new(rate);
        let mut block = vec![0.0_f32; 8_192 * channels];
        let (mut left, mut right) = (Vec::new(), Vec::new());
        let mut at = 0_u64;
        loop {
            let read = source.read_at(at, &mut block).map_err(|e| unreadable(&e))?;
            if read == 0 {
                break;
            }
            left.clear();
            right.clear();
            for frame in block[..read * channels].chunks_exact(channels) {
                left.push(frame[0]);
                right.push(if channels > 1 { frame[1] } else { 0.0 });
            }
            meter.push(&left, &right);
            at += read as u64;
        }
        return Ok(meter.finish(FileFacts {
            name,
            container: "WAV".to_owned(),
            sample_rate: rate,
            bits: Some(bits),
            float,
            channels: source.channels(),
            seconds: 0.0,
        }));
    }
    let bytes = freally_extract::decode::read_bounded(path).map_err(|e| unreadable(&e))?;
    let (_, facts) =
        freally_extract::decode::decode_facts(bytes.clone(), Some(&extension), MAX_DECODED_SECONDS)
            .map_err(|e| unreadable(&e))?;
    let stereo =
        freally_extract::decode::decode_stereo_within(bytes, Some(&extension), MAX_DECODED_SECONDS)
            .map_err(|e| unreadable(&e))?;
    let mut meter = FileMeter::new(stereo.sample_rate);
    if facts.channels == 1 {
        let silent = vec![0.0; stereo.left.len()];
        meter.push(&stereo.left, &silent);
    } else {
        meter.push(&stereo.left, &stereo.right);
    }
    let container = match extension.as_str() {
        "aif" | "aiff" => "AIFF".to_owned(),
        "m4a" => "M4A".to_owned(),
        other => other.to_ascii_uppercase(),
    };
    Ok(meter.finish(FileFacts {
        name,
        container,
        sample_rate: stereo.sample_rate,
        bits: facts.bits,
        float: false,
        channels: facts.channels,
        seconds: 0.0,
    }))
}

/// A rule's verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum RuleStatus {
    /// Met.
    Pass,
    /// Missed, and the rule fails the file.
    Fail,
    /// Missed, and the rule warns.
    Warn,
    /// ⛔ Not measurable (never read as a pass): a file too short or too quiet.
    NotAvailable,
}

/// ⛔ **The simplest change that meets one rule** — words the page puts in the
/// producer's language.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Fix {
    /// Change the gain by `db`.
    Gain {
        /// dB; negative turns it down.
        db: f64,
    },
    /// Resample to `to` Hz.
    Resample {
        /// Hz.
        to: u32,
    },
    /// Export at `to` bits.
    Requantise {
        /// Bits.
        to: u16,
    },
    /// Export with `to` channels.
    Rechannel {
        /// Channels.
        to: u16,
    },
    /// Trim `seconds` of silence from the start.
    TrimStart {
        /// Seconds.
        seconds: f64,
    },
    /// Trim `seconds` of silence from the end.
    TrimEnd {
        /// Seconds.
        seconds: f64,
    },
    /// It is `seconds` too short.
    Lengthen {
        /// Seconds.
        seconds: f64,
    },
    /// It is `seconds` too long.
    Shorten {
        /// Seconds.
        seconds: f64,
    },
    /// Its dynamics need narrowing by `lu` (compression; gain cannot).
    Compress {
        /// LU.
        lu: f64,
    },
    /// ⛔ Clipped samples cannot be repaired by gain: export again with headroom.
    ReExport,
}

/// ⛔ **One rule, judged.**
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct RuleResult {
    /// The rule.
    pub rule: Rule,
    /// What was measured for it (in the rule's unit); `null` when unmeasured.
    pub measured: Option<f64>,
    /// ⛔ **The margin, in the rule's unit: positive is room to spare, negative
    /// is by how much it was missed.** `null` for a set rule or when unmeasured.
    pub margin: Option<f64>,
    /// The verdict.
    pub status: RuleStatus,
    /// The simplest change that meets it, when it was missed.
    pub fix: Option<Fix>,
}

/// ⛔ **One gain for every level rule** — see [`gain_fix`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(tag = "is", rename_all = "camelCase")]
pub enum GainFix {
    /// Every level rule is met (or none can be judged): no gain to suggest.
    NotNeeded,
    /// This one gain meets every level rule.
    Gain {
        /// dB.
        db: f64,
    },
    /// ⛔ No one gain does: it needs limiting or a remaster.
    Impossible,
}

/// Rounded to a tenth, away from zero — a value already on a tenth (to within
/// the arithmetic's own error) kept.
fn away_from_zero(value: f64) -> f64 {
    let tenths = value * 10.0;
    let near = tenths.round();
    let rounded = if (tenths - near).abs() < 1e-9 {
        near
    } else if value >= 0.0 {
        tenths.ceil()
    } else {
        tenths.floor()
    };
    rounded / 10.0
}

/// ⚠ How far inside an interval's edge the solver aims, dB — so a gain that
/// lands exactly on a limit is never judged a hair over it by the arithmetic.
const INSIDE_DB: f64 = 0.005;

/// The gains (an interval, dB) that meet one level rule, if it is one and was
/// measured.
fn gain_interval(rule: &Rule, m: &Measurement) -> Option<(f64, f64)> {
    let below = |max: f64, measured: Option<f64>| Some((f64::NEG_INFINITY, max - measured?));
    match rule {
        Rule::IntegratedLufs {
            target, tolerance, ..
        } => {
            let level = m.integrated_lufs?;
            Some((target - tolerance - level, target + tolerance - level))
        }
        Rule::ShortTermMax { max, .. } => below(*max, m.short_term_max),
        Rule::MomentaryMax { max, .. } => below(*max, m.momentary_max),
        Rule::TruePeakMax { max, .. } => below(*max, m.true_peak_dbtp),
        Rule::SamplePeakMax { max, .. } => below(*max, m.sample_peak_dbfs),
        _ => None,
    }
}

/// ⛔⛔ **THE ONE GAIN THAT MEETS EVERY LEVEL RULE** — Finalcheck TASK-037.
///
/// Each level rule allows an interval of gains; their intersection holds the
/// answers. The one nearest zero is chosen and rounded away from zero to a tenth
/// of a dB, so it lands inside rather than on the edge; an intersection too
/// narrow for a tenth gets its middle, to a hundredth.
#[must_use]
pub fn gain_fix(rules: &[Rule], m: &Measurement) -> GainFix {
    let intervals: Vec<(f64, f64)> = rules
        .iter()
        .filter_map(|rule| gain_interval(rule, m))
        .collect();
    if intervals.is_empty() {
        return GainFix::NotNeeded;
    }
    let lo = intervals
        .iter()
        .map(|&(lo, _)| lo)
        .fold(f64::NEG_INFINITY, f64::max);
    let hi = intervals
        .iter()
        .map(|&(_, hi)| hi)
        .fold(f64::INFINITY, f64::min);
    if lo > hi {
        return GainFix::Impossible;
    }
    if lo <= 0.0 && 0.0 <= hi {
        return GainFix::NotNeeded;
    }
    let (inner_lo, inner_hi) = if hi - lo > 2.0 * INSIDE_DB {
        (lo + INSIDE_DB, hi - INSIDE_DB)
    } else {
        (lo, hi)
    };
    let nearest = 0.0_f64.clamp(inner_lo, inner_hi);
    let rounded = away_from_zero(nearest);
    let db = if (lo..=hi).contains(&rounded) {
        rounded
    } else {
        (((lo + hi) / 2.0) * 100.0).round() / 100.0
    };
    GainFix::Gain { db }
}

/// ⛔⛔ **EVERY RULE OF `target` JUDGED AGAINST `m`.**
#[must_use]
pub fn evaluate(target: &SpecTarget, m: &Measurement) -> Vec<RuleResult> {
    target.rules.iter().map(|rule| judge(rule, m)).collect()
}

fn judge(rule: &Rule, m: &Measurement) -> RuleResult {
    let missed = |rule: &Rule| match rule.severity() {
        Severity::Fail => RuleStatus::Fail,
        Severity::Warn => RuleStatus::Warn,
    };
    // A maximum: the margin is room under it.
    let under = |max: f64, measured: Option<f64>, fix: &dyn Fn(f64) -> Fix| -> RuleResult {
        let Some(value) = measured else {
            return result(rule, None, None, RuleStatus::NotAvailable, None);
        };
        let margin = max - value;
        if margin >= 0.0 {
            result(rule, Some(value), Some(margin), RuleStatus::Pass, None)
        } else {
            result(
                rule,
                Some(value),
                Some(margin),
                missed(rule),
                Some(fix(margin)),
            )
        }
    };
    let gain = |margin: f64| Fix::Gain {
        db: away_from_zero(margin),
    };
    let one_of = |value: f64, allowed: bool, fix: Fix| {
        if allowed {
            result(rule, Some(value), None, RuleStatus::Pass, None)
        } else {
            result(rule, Some(value), None, missed(rule), Some(fix))
        }
    };
    match rule {
        Rule::IntegratedLufs {
            target, tolerance, ..
        } => {
            let Some(value) = m.integrated_lufs else {
                return result(rule, None, None, RuleStatus::NotAvailable, None);
            };
            let margin = tolerance - (value - target).abs();
            if margin >= 0.0 {
                result(rule, Some(value), Some(margin), RuleStatus::Pass, None)
            } else {
                // ⚠ To the target itself, to a tenth: the middle of the window.
                let db = ((target - value) * 10.0).round() / 10.0;
                result(
                    rule,
                    Some(value),
                    Some(margin),
                    missed(rule),
                    Some(Fix::Gain { db }),
                )
            }
        }
        Rule::ShortTermMax { max, .. } => under(*max, m.short_term_max, &gain),
        Rule::MomentaryMax { max, .. } => under(*max, m.momentary_max, &gain),
        Rule::TruePeakMax { max, .. } => under(*max, m.true_peak_dbtp, &gain),
        Rule::SamplePeakMax { max, .. } => under(*max, m.sample_peak_dbfs, &gain),
        Rule::RangeMax { max, .. } => under(*max, m.range_lu, &|margin| Fix::Compress {
            lu: away_from_zero(-margin),
        }),
        Rule::SampleRate { allowed, .. } => {
            let rate = m.facts.sample_rate;
            let to = if allowed.contains(&48_000) {
                48_000
            } else {
                allowed.first().copied().unwrap_or(48_000)
            };
            one_of(
                f64::from(rate),
                allowed.contains(&rate),
                Fix::Resample { to },
            )
        }
        Rule::BitDepth { allowed, .. } => {
            let Some(bits) = m.facts.bits else {
                return result(rule, None, None, RuleStatus::NotAvailable, None);
            };
            let to = if allowed.contains(&24) {
                24
            } else {
                allowed.iter().copied().max().unwrap_or(24)
            };
            one_of(
                f64::from(bits),
                allowed.contains(&bits),
                Fix::Requantise { to },
            )
        }
        Rule::Channels { allowed, .. } => {
            let count = m.facts.channels;
            let to = if allowed.contains(&2) {
                2
            } else {
                allowed.first().copied().unwrap_or(2)
            };
            one_of(
                f64::from(count),
                allowed.contains(&count),
                Fix::Rechannel { to },
            )
        }
        Rule::Length { min, max, .. } => {
            let seconds = m.facts.seconds;
            if let Some(min) = min.filter(|&min| seconds < min) {
                let short = seconds - min;
                return result(
                    rule,
                    Some(seconds),
                    Some(short),
                    missed(rule),
                    Some(Fix::Lengthen { seconds: -short }),
                );
            }
            if let Some(max) = max.filter(|&max| seconds > max) {
                let long = max - seconds;
                return result(
                    rule,
                    Some(seconds),
                    Some(long),
                    missed(rule),
                    Some(Fix::Shorten { seconds: -long }),
                );
            }
            let room = [min.map(|min| seconds - min), max.map(|max| max - seconds)]
                .into_iter()
                .flatten()
                .fold(f64::INFINITY, f64::min);
            result(
                rule,
                Some(seconds),
                room.is_finite().then_some(room),
                RuleStatus::Pass,
                None,
            )
        }
        Rule::LeadingSilenceMax { max, .. } => under(*max, Some(m.leading_silence), &|margin| {
            Fix::TrimStart { seconds: -margin }
        }),
        Rule::TrailingSilenceMax { max, .. } => under(*max, Some(m.trailing_silence), &|margin| {
            Fix::TrimEnd { seconds: -margin }
        }),
        Rule::ClippingRunMax { max, .. } => {
            under(f64::from(*max), Some(f64::from(m.clipping_run)), &|_| {
                Fix::ReExport
            })
        }
    }
}

fn result(
    rule: &Rule,
    measured: Option<f64>,
    margin: Option<f64>,
    status: RuleStatus,
    fix: Option<Fix>,
) -> RuleResult {
    RuleResult {
        rule: rule.clone(),
        measured,
        margin,
        status,
        fix,
    }
}

/// ⛔⛔ **THE SPEC GATE'S ANSWER** — everything a report carries (Finalcheck
/// FR-042): the file, the target, every rule, the one gain, the tool and the
/// standards, the table's version and verification, and the disclaimer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct SpecReport {
    /// The file, measured.
    pub measurement: Measurement,
    /// The target it was judged against.
    pub target: SpecTarget,
    /// Every rule, judged.
    pub results: Vec<RuleResult>,
    /// One gain for every level rule.
    pub gain_fix: GainFix,
    /// ⛔ No rule failed (warnings and N/A do not fail a file).
    pub passed: bool,
    /// ⛔ The target is unverified: never verified, or more than 180 days ago.
    pub unverified: bool,
    /// The day it was measured, `YYYY-MM-DD`.
    pub measured_on: String,
    /// The table's version.
    pub table_version: String,
    /// What measured it: `Freally Wavelyne <version>`.
    pub tool: String,
    /// The standards the measurements follow.
    pub standards: String,
    /// ⛔ The disclaimer every result carries.
    pub disclaimer: String,
}

/// ⛔ **A file judged against a target**, on `today` (`YYYY-MM-DD`).
#[must_use]
pub fn report(m: Measurement, target: &SpecTarget, table: &SpecTable, today: &str) -> SpecReport {
    let results = evaluate(target, &m);
    SpecReport {
        passed: results.iter().all(|r| r.status != RuleStatus::Fail),
        gain_fix: gain_fix(&target.rules, &m),
        unverified: stale(target.last_verified.as_deref(), today),
        results,
        measurement: m,
        target: target.clone(),
        measured_on: today.to_owned(),
        table_version: table.table_version.clone(),
        tool: format!("Freally Wavelyne {}", env!("CARGO_PKG_VERSION")),
        standards: super::STANDARDS.to_owned(),
        disclaimer: super::DISCLAIMER.to_owned(),
    }
}

/// ⛔ **Whether a target is shown unverified**: never verified, a date that is not
/// one, or more than [`STALE_DAYS`] before `today`.
#[must_use]
pub fn stale(last_verified: Option<&str>, today: &str) -> bool {
    match (last_verified.and_then(days_of), days_of(today)) {
        (Some(verified), Some(today)) => today - verified > STALE_DAYS,
        _ => true,
    }
}

/// Days since 1970-01-01 of a `YYYY-MM-DD` date (Howard Hinnant's
/// `days_from_civil`), or `None` for anything that is not one.
fn days_of(date: &str) -> Option<i64> {
    let mut parts = date.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    // ⛔ A year a calendar has (review 425.2): any `i64` was multiplied by the
    // days of an era and overflowed — a panic in a debug build, a nonsense date
    // validated in a release one.
    if parts.next().is_some()
        || !(1..=9_999).contains(&year)
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
    {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// `YYYY-MM-DD` of days since 1970-01-01 (Hinnant's `civil_from_days`).
fn date_of(days: i64) -> String {
    let (year, month, day) = crate::calendar::civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// ⛔ **Today, `YYYY-MM-DD`, in UTC**, from this machine's clock.
#[must_use]
pub fn today() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    date_of(i64::try_from(seconds / 86_400).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ Gemini's review (2026-12-01), S-21: a file not ending `.wav` was read with no
    /// question of where it is. On Windows opening `\\host\share\x.mp3` is an SMB
    /// session that hands over the producer's NetNTLMv2 hash, and on Unix a FIFO
    /// waits for ever. Only a regular file on this machine is measured. (The path here
    /// is this machine's own address, so the run before the fix sent nothing away.)
    #[test]
    fn only_a_file_on_this_machine_is_measured() {
        let refused = measure_file(Path::new(r"\\127.0.0.1\no-such-share-freally\mix.mp3"))
            .expect_err("a network path was measured");
        assert!(
            refused.to_string().contains("not a file on this machine"),
            "{refused}"
        );
    }

    fn facts() -> FileFacts {
        FileFacts {
            name: "song.wav".to_owned(),
            container: "WAV".to_owned(),
            sample_rate: 44_100,
            bits: Some(24),
            float: false,
            channels: 2,
            seconds: 200.0,
        }
    }

    /// Finalcheck's magic moment's master: −9.8 LUFS, +0.3 dBTP.
    fn loud() -> Measurement {
        Measurement {
            facts: facts(),
            integrated_lufs: Some(-9.8),
            short_term_max: Some(-7.0),
            momentary_max: Some(-5.5),
            range_lu: Some(6.0),
            true_peak_dbtp: Some(0.3),
            sample_peak_dbfs: Some(-0.1),
            leading_silence: 0.2,
            trailing_silence: 1.0,
            clipping_run: 0,
        }
    }

    fn target(id: &str) -> SpecTarget {
        shipped()
            .targets
            .into_iter()
            .find(|target| target.id == id)
            .expect("a shipped target")
    }

    #[test]
    fn the_shipped_table_is_valid_and_has_every_target_and_every_kind() {
        let table = shipped();
        validate(&table).expect("valid");
        let ids: Vec<&str> = table.targets.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "stream-loud",
                "stream-quiet",
                "ebu-r128",
                "us-broadcast",
                "cd",
                "distributor-wav",
                "custom"
            ]
        );
        let mut kinds: Vec<String> = table
            .targets
            .iter()
            .flat_map(|t| t.rules.iter())
            .map(|rule| {
                serde_json::to_value(rule).expect("serialises")["kind"]
                    .as_str()
                    .expect("a kind")
                    .to_owned()
            })
            .collect();
        kinds.sort();
        kinds.dedup();
        assert_eq!(kinds.len(), 13, "⛔ the shipped table uses {kinds:?}");
    }

    /// ⛔⛔ **Finalcheck's magic moment**: −9.8 LUFS against −14 ±1 and +0.3 dBTP
    /// against −1 — both fail, each with its own fix, and one gain fixes both.
    #[test]
    fn the_magic_moment_fails_both_and_one_gain_fixes_them() {
        let target = target("stream-loud");
        let results = evaluate(&target, &loud());
        let integrated = &results[0];
        assert_eq!(integrated.status, RuleStatus::Fail);
        assert_eq!(integrated.fix, Some(Fix::Gain { db: -4.2 }));
        assert!((integrated.margin.expect("measured") - -3.2).abs() < 1e-9);
        let peak = &results[1];
        assert_eq!(peak.status, RuleStatus::Fail);
        assert_eq!(peak.fix, Some(Fix::Gain { db: -1.3 }));
        // [−5.2, −3.2] for the loudness, under −1.3 for the peak: the end nearest
        // zero, aimed just inside it and rounded away from zero — −3.3, which
        // lands at −13.1 LUFS and −3.0 dBTP, both passing.
        assert_eq!(gain_fix(&target.rules, &loud()), GainFix::Gain { db: -3.3 });
    }

    /// ⛔ Finalcheck TASK-037's property: the suggested gain, applied, flips every
    /// level rule to a pass — over a spread of measurements and targets.
    #[test]
    fn the_suggested_gain_really_passes() {
        let custom = target("custom");
        for integrated in [-30.0, -20.5, -14.04, -9.8, -6.0] {
            for peak in [-6.0, -1.05, 0.3, 2.0] {
                let mut m = loud();
                m.integrated_lufs = Some(integrated);
                m.true_peak_dbtp = Some(peak);
                m.sample_peak_dbfs = Some(peak - 0.4);
                m.short_term_max = Some(integrated + 2.0);
                m.momentary_max = Some(integrated + 3.0);
                for target in [&custom, &target("stream-loud"), &target("ebu-r128")] {
                    match gain_fix(&target.rules, &m) {
                        GainFix::Gain { db } => {
                            let shift = |value: Option<f64>| value.map(|v| v + db);
                            let moved = Measurement {
                                integrated_lufs: shift(m.integrated_lufs),
                                true_peak_dbtp: shift(m.true_peak_dbtp),
                                sample_peak_dbfs: shift(m.sample_peak_dbfs),
                                short_term_max: shift(m.short_term_max),
                                momentary_max: shift(m.momentary_max),
                                ..m.clone()
                            };
                            for result in evaluate(target, &moved) {
                                if gain_interval(&result.rule, &moved).is_some() {
                                    assert_eq!(
                                        result.status,
                                        RuleStatus::Pass,
                                        "{} with {db} dB: {:?}",
                                        target.id,
                                        result.rule
                                    );
                                }
                            }
                        }
                        GainFix::Impossible => {
                            // ⛔ Only when the loudness wants up what the peak wants down.
                            let peak_room = target.rules.iter().find_map(|rule| match rule {
                                Rule::TruePeakMax { max, .. } => Some(max - peak),
                                _ => None,
                            });
                            assert!(
                                peak_room.is_some(),
                                "{}: impossible with no ceiling",
                                target.id
                            );
                        }
                        GainFix::NotNeeded => {}
                    }
                }
            }
        }
    }

    #[test]
    fn a_quiet_master_with_a_hot_peak_cannot_be_fixed_by_gain() {
        let mut m = loud();
        m.integrated_lufs = Some(-20.0);
        m.true_peak_dbtp = Some(-0.5);
        assert_eq!(
            gain_fix(&target("stream-loud").rules, &m),
            GainFix::Impossible
        );
    }

    /// ⛔ Each of the thirteen kinds, met and missed, with its fix.
    #[test]
    fn every_rule_kind_passes_fails_and_names_its_fix() {
        let fail = Severity::Fail;
        let m = loud();
        let cases: Vec<(Rule, RuleStatus, Option<Fix>)> = vec![
            (
                Rule::IntegratedLufs {
                    target: -10.0,
                    tolerance: 0.5,
                    severity: fail,
                },
                RuleStatus::Pass,
                None,
            ),
            (
                Rule::ShortTermMax {
                    max: -8.0,
                    severity: Severity::Warn,
                },
                RuleStatus::Warn,
                Some(Fix::Gain { db: -1.0 }),
            ),
            (
                Rule::MomentaryMax {
                    max: -5.0,
                    severity: fail,
                },
                RuleStatus::Pass,
                None,
            ),
            (
                Rule::RangeMax {
                    max: 4.5,
                    severity: fail,
                },
                RuleStatus::Fail,
                Some(Fix::Compress { lu: 1.5 }),
            ),
            (
                Rule::TruePeakMax {
                    max: 1.0,
                    severity: fail,
                },
                RuleStatus::Pass,
                None,
            ),
            (
                Rule::SamplePeakMax {
                    max: -0.3,
                    severity: fail,
                },
                RuleStatus::Fail,
                Some(Fix::Gain { db: -0.2 }),
            ),
            (
                Rule::SampleRate {
                    allowed: vec![48_000],
                    severity: fail,
                },
                RuleStatus::Fail,
                Some(Fix::Resample { to: 48_000 }),
            ),
            (
                Rule::BitDepth {
                    allowed: vec![16],
                    severity: fail,
                },
                RuleStatus::Fail,
                Some(Fix::Requantise { to: 16 }),
            ),
            (
                Rule::Channels {
                    allowed: vec![1, 2],
                    severity: fail,
                },
                RuleStatus::Pass,
                None,
            ),
            (
                Rule::Length {
                    min: Some(210.0),
                    max: None,
                    severity: fail,
                },
                RuleStatus::Fail,
                Some(Fix::Lengthen { seconds: 10.0 }),
            ),
            (
                Rule::LeadingSilenceMax {
                    max: 0.1,
                    severity: fail,
                },
                RuleStatus::Fail,
                Some(Fix::TrimStart { seconds: 0.1 }),
            ),
            (
                Rule::TrailingSilenceMax {
                    max: 2.0,
                    severity: fail,
                },
                RuleStatus::Pass,
                None,
            ),
            (
                Rule::ClippingRunMax {
                    max: 0,
                    severity: fail,
                },
                RuleStatus::Pass,
                None,
            ),
        ];
        assert_eq!(cases.len(), 13);
        for (rule, status, fix) in cases {
            let result = judge(&rule, &m);
            assert_eq!(result.status, status, "{rule:?}");
            let close = match (&result.fix, &fix) {
                (Some(Fix::TrimStart { seconds: a }), Some(Fix::TrimStart { seconds: b })) => {
                    (a - b).abs() < 1e-9
                }
                (got, want) => got == want,
            };
            assert!(close, "{rule:?}: {:?} against {fix:?}", result.fix);
        }
        let mut clipped = loud();
        clipped.clipping_run = 5;
        let result = judge(
            &Rule::ClippingRunMax {
                max: 0,
                severity: fail,
            },
            &clipped,
        );
        assert_eq!(
            (result.status, result.fix),
            (RuleStatus::Fail, Some(Fix::ReExport))
        );
        let mut too_long = loud();
        too_long.facts.seconds = 5_000.0;
        let result = judge(
            &Rule::Length {
                min: None,
                max: Some(4_740.0),
                severity: fail,
            },
            &too_long,
        );
        assert_eq!(result.fix, Some(Fix::Shorten { seconds: 260.0 }));
    }

    #[test]
    fn what_was_not_measured_is_never_a_pass() {
        let mut short = loud();
        short.integrated_lufs = None;
        short.range_lu = None;
        short.facts.bits = None;
        for rule in [
            Rule::IntegratedLufs {
                target: -14.0,
                tolerance: 1.0,
                severity: Severity::Fail,
            },
            Rule::RangeMax {
                max: 10.0,
                severity: Severity::Fail,
            },
            Rule::BitDepth {
                allowed: vec![24],
                severity: Severity::Fail,
            },
        ] {
            assert_eq!(
                judge(&rule, &short).status,
                RuleStatus::NotAvailable,
                "{rule:?}"
            );
        }
    }

    #[test]
    fn a_table_with_one_bad_rule_is_refused_whole_and_says_where() {
        let mut table = shipped();
        table.targets[2].rules[1] = Rule::TruePeakMax {
            max: f64::NAN,
            severity: Severity::Fail,
        };
        let why = validate(&table).expect_err("refused");
        assert!(why.starts_with("targets[2].rules[1]:"), "{why}");
        let text = SHIPPED.replace("\"truePeakMax\"", "\"truePeakish\"");
        assert!(
            parse(&text).is_err(),
            "⛔ an unknown kind was skipped rather than refused"
        );
        let (table, error) = in_force(Some("{ not json"));
        assert_eq!(
            table,
            shipped(),
            "a broken file falls back to the shipped table"
        );
        assert!(error.is_some());
        assert_eq!(in_force(None), (shipped(), None));
    }

    #[test]
    fn a_target_older_than_180_days_or_never_verified_is_unverified() {
        assert!(!stale(Some("2026-11-04"), "2026-11-04"));
        assert!(!stale(Some("2026-05-08"), "2026-11-04"), "180 days");
        assert!(stale(Some("2026-05-07"), "2026-11-04"), "181 days");
        assert!(stale(None, "2026-11-04"));
        assert!(stale(Some("yesterday"), "2026-11-04"));
        assert_eq!(
            date_of(days_of("2026-11-04").expect("a date")),
            "2026-11-04"
        );
        assert_eq!(
            date_of(days_of("2000-02-29").expect("a date")),
            "2000-02-29"
        );
        assert_eq!(days_of("1970-01-01"), Some(0));
        assert_eq!(today().len(), 10);
    }

    /// ⛔ **A year no calendar has is not a date** — review 425.2. ▶ `days_of`
    /// took any year an `i64` holds and multiplied it by the days of an era: a
    /// table the page sends (`finalcheck_spec_targets_save`) or a hand-edited
    /// one with `lastVerified` in the year 10^17 overflowed — a panic in a
    /// debug build, a nonsense date validated in a release one.
    #[test]
    fn a_year_no_calendar_has_is_not_a_date() {
        let absurd = "99999999999999999-01-01";
        assert_eq!(days_of(absurd), None);
        assert_eq!(days_of("0000-01-01"), None);
        assert_eq!(
            days_of("9999-12-31").map(date_of).as_deref(),
            Some("9999-12-31")
        );
        assert!(stale(Some(absurd), "2026-11-04"));
        let mut table = shipped();
        table.targets[0].last_verified = Some(absurd.to_owned());
        assert!(
            validate(&table).is_err(),
            "⛔ a date no calendar has was validated"
        );
    }

    /// ⛔ **A file that lies is refused, or measured for what is really there**
    /// — review 425.2 (security): the Spec Gate reads whatever file the
    /// producer picks. Words named as audio, a WAV claiming 65 535 channels, and
    /// a `data` chunk claiming four gigabytes over one frame: never a panic, and
    /// never an allocation or a length the header asked for.
    #[test]
    fn a_file_that_lies_is_refused_or_measured_for_what_is_there() {
        let dir =
            std::env::temp_dir().join(format!("wavelyne-specgate-lies-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        for name in [
            "words.wav",
            "words.flac",
            "words.mp3",
            "words.ogg",
            "words.aiff",
            "empty.wav",
        ] {
            let path = dir.join(name);
            let words: &[u8] = if name == "empty.wav" {
                b""
            } else {
                b"not audio at all"
            };
            std::fs::write(&path, words).expect("written");
            assert!(measure_file(&path).is_err(), "⛔ {name} was measured");
        }
        // A float WAV's header, `channels` wide, its data chunk claiming `claim`
        // bytes over `data`.
        let wav = |channels: u16, claim: u32, data: &[u8]| -> Vec<u8> {
            let mut out = Vec::new();
            out.extend_from_slice(b"RIFF");
            out.extend_from_slice(&u32::MAX.to_le_bytes());
            out.extend_from_slice(b"WAVEfmt ");
            out.extend_from_slice(&16_u32.to_le_bytes());
            out.extend_from_slice(&3_u16.to_le_bytes());
            out.extend_from_slice(&channels.to_le_bytes());
            out.extend_from_slice(&48_000_u32.to_le_bytes());
            out.extend_from_slice(
                &(48_000_u32 * 4)
                    .wrapping_mul(u32::from(channels))
                    .to_le_bytes(),
            );
            out.extend_from_slice(&4_u16.wrapping_mul(channels).to_le_bytes());
            out.extend_from_slice(&32_u16.to_le_bytes());
            out.extend_from_slice(b"data");
            out.extend_from_slice(&claim.to_le_bytes());
            out.extend_from_slice(data);
            out
        };
        let wide = dir.join("wide.wav");
        std::fs::write(&wide, wav(u16::MAX, 8, &[0; 8])).expect("written");
        assert!(measure_file(&wide).is_err(), "⛔ 65 535 channels were read");
        let short = dir.join("short.wav");
        let frame: Vec<u8> = [0.5_f32, -0.5]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        std::fs::write(&short, wav(2, 0xFFFF_FFF0, &frame)).expect("written");
        let m = measure_file(&short).expect("what is there is measured");
        assert!(
            (m.facts.seconds - 1.0 / 48_000.0).abs() < 1e-9,
            "⛔ the header's length was believed: {} s",
            m.facts.seconds
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ⛔ The file meter: silence at each end measured, clipped runs counted,
    /// and a file too short for a loudness reads none.
    #[test]
    fn the_file_meter_finds_the_silence_and_the_clipping() {
        let rate = 48_000;
        let mut meter = FileMeter::new(rate);
        let silence = vec![0.0_f32; 24_000];
        #[allow(clippy::cast_precision_loss)]
        let tone: Vec<f32> = (0..96_000).map(|n| 0.5 * (n as f32 * 0.05).sin()).collect();
        let mut clipped = tone.clone();
        for sample in &mut clipped[1_000..1_007] {
            *sample = 1.0;
        }
        meter.push(&silence, &silence);
        meter.push(&clipped, &tone);
        meter.push(&silence[..12_000], &silence[..12_000]);
        let m = meter.finish(facts());
        assert!(
            (m.leading_silence - 0.5).abs() < 1e-3,
            "{}",
            m.leading_silence
        );
        assert!(
            (m.trailing_silence - 0.25).abs() < 1e-3,
            "{}",
            m.trailing_silence
        );
        assert_eq!(m.clipping_run, 7);
        assert!((m.facts.seconds - 2.75).abs() < 1e-9);
        assert!(m.integrated_lufs.is_some());
        assert_eq!(m.range_lu, None, "under 3 s there is no range");

        let mut short = FileMeter::new(rate);
        short.push(&tone[..9_000], &tone[..9_000]);
        let m = short.finish(facts());
        assert_eq!(
            m.integrated_lufs, None,
            "under 400 ms there is no integrated loudness"
        );
        assert!(
            m.true_peak_dbtp.is_some(),
            "the true peak is still measured"
        );
    }
}
