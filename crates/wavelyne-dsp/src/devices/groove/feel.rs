//! ⛔⛔ **A FEEL — THE FORMAT AND THE ENGINE** (TASK-445; Freally Feel's plan, its FR-001–FR-006
//! and its § 9, *Core maths*, read in that plan's own folder).
//!
//! A feel is a small table a person can read: for every drum lane and every step of a bar (12 or
//! 16 steps, one, two or four bars), how many milliseconds early or late it sits (`offset_ms`) and
//! how much harder or softer (`vel_ratio`), measured at the feel's own reference tempo. It is a
//! `.feel.toml` file:
//!
//! ```toml
//! format_version = 1
//!
//! [meta]
//! id = "laid-back-backbeat"
//! name = "Laid-Back Backbeat"
//! genre = ["pop", "rock", "soul"]
//! reference_bpm = 90
//! time_signature = [4, 4]
//! steps = 16
//! bars = 1
//! description = "The snare settles behind the beat; the kick on it; the hats a touch late."
//!
//! [provenance]
//! author = "…"
//! method = "…"
//! authored_on = "2026-11-04"
//! external_sources = []
//! derived_from = []
//! reviewed = false
//!
//! [scaling]
//! default_k = 0.4
//!
//! [lane.snare]
//! k = 0.35
//! offset_ms = [0, 0, 0, 0, 18, 0, …]
//! vel_ratio = [1, 1, 1, 1, 1, 1, …]
//! ```
//!
//! ## ⛔ The maths, in the plan's order — every step of it tested
//!
//! 1. **Tempo**: at tempo `T` a lane's offset is `offset_ms · (reference_bpm / T)^k`, `k` in
//!    `0 ..= 1` — `0` a drummer's lateness in plain milliseconds, `1` a fixed share of the step
//!    (swing). At the reference tempo it is the table, exactly.
//! 2. **Between steps**: *Snap* takes the nearest step; *Interpolate* runs linearly from one
//!    step to the next (velocities in log space), equal to the table on the grid.
//! 3. **Blend** two feels: offsets linearly, `(1−b)·A + b·B`; velocities in log space,
//!    `A^(1−b) · B^b`. Each feel is read on its own grid, so a 12-step feel blends with a
//!    16-step one by where the note falls in time.
//! 4. **Depth** `d`: `offset·d`, `ratio^d`.
//! 5. **Each lane's** depth and offset: `offset·lane_depth + lane_offset`, `ratio^lane_depth`.
//! 6. **Clamped** to `−lookahead ..= +250 ms`; a velocity to `1/127 ..= 1`.
//!
//! ## ⛔ Provenance, and the gate on it
//!
//! Every feel carries who made it, how, and when, and `external_sources` **must be empty** —
//! a feel is authored, never imported from another product's groove template or measured off a
//! recording. [`Feel::parse`] refuses one that names a source; `groove`'s
//! `every_factory_feel_is_authored_here` holds the forty to it.

use serde::Deserialize;

/// ⛔ The twelve lanes, in the order every table and the device's controls use.
pub const LANES: [&str; 12] = [
    "kick",
    "snare",
    "clap",
    "rim",
    "hat_closed",
    "hat_open",
    "ride",
    "crash",
    "tom_lo",
    "tom_mid",
    "tom_hi",
    "perc",
];

/// How many lanes.
pub const LANE_COUNT: usize = LANES.len();

/// The most steps a feel can hold: sixteen a bar, four bars.
pub const MAX_STEPS: usize = 64;

/// The only format this build reads.
pub const FORMAT_VERSION: u32 = 1;

/// The latest any note may be moved, in milliseconds.
pub const LATEST_MS: f64 = 250.0;

/// The smallest velocity ratio a feel may hold — the log blend needs a ratio above zero.
pub const LEAST_RATIO: f64 = 0.02;

/// The largest file read, in bytes: a feel is a few kilobytes, and a hostile one is refused
/// before it is parsed.
pub const MAX_FILE_BYTES: usize = 128 * 1024;

/// ⛔ **Why a feel was refused** — naming the field, so a producer editing one by hand can fix it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FeelError {
    /// Larger than [`MAX_FILE_BYTES`].
    #[error("the feel is {0} bytes; a feel is at most {MAX_FILE_BYTES}")]
    TooLarge(usize),
    /// Not TOML, or a field of the wrong type — the parser's own words, line and column included.
    #[error("{0}")]
    Unreadable(String),
    /// A format this build cannot read.
    #[error(
        "format_version {0} needs a newer Wavelyne (this one reads version {FORMAT_VERSION})"
    )]
    FromTheFuture(u32),
    /// A field out of its range.
    #[error("{field}: {why}")]
    Field {
        /// Which field, as the file spells it.
        field: String,
        /// What is wrong with it.
        why: String,
    },
    /// ⛔ The provenance gate: a feel that names an outside source.
    #[error("provenance.external_sources must be empty: a feel is authored, never imported ({0})")]
    Imported(String),
}

/// ⛔ Who made a feel, how, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provenance {
    /// Who.
    pub author: String,
    /// How.
    pub method: String,
    /// When, `YYYY-MM-DD`.
    pub authored_on: String,
    /// ⛔ Always empty — see the module note.
    pub external_sources: Vec<String>,
    /// Other feels of Wavelyne's it was made from, by id.
    pub derived_from: Vec<String>,
    /// Whether the owner has judged it by ear.
    pub reviewed: bool,
}

/// One lane of a feel.
#[derive(Debug, Clone, PartialEq)]
pub struct Lane {
    /// Its tempo exponent.
    pub k: f64,
    /// Whether the file set `k` for this lane, or it came from `default_k`.
    pub k_set: bool,
    /// Whether the file wrote this lane at all.
    pub written: bool,
    /// Each step's offset, in milliseconds at the reference tempo; past `steps · bars` unused.
    pub offset_ms: [f64; MAX_STEPS],
    /// Each step's velocity ratio.
    pub vel_ratio: [f64; MAX_STEPS],
}

impl Lane {
    /// A lane on the grid, its velocities untouched.
    fn grid(k: f64) -> Self {
        Self {
            k,
            k_set: false,
            written: false,
            offset_ms: [0.0; MAX_STEPS],
            vel_ratio: [1.0; MAX_STEPS],
        }
    }
}

/// ⛔⛔ **ONE FEEL**, read and checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Feel {
    /// Kebab-case, unique.
    pub id: String,
    /// What a producer reads.
    pub name: String,
    /// The genres it suits.
    pub genre: Vec<String>,
    /// The tempo its offsets were set at.
    pub reference_bpm: f64,
    /// Its bar: beats over the note value.
    pub time_signature: (u16, u16),
    /// Steps per bar: 12 or 16.
    pub steps: usize,
    /// Bars: 1, 2 or 4.
    pub bars: usize,
    /// What it encodes, in a sentence.
    pub description: String,
    /// Who made it.
    pub provenance: Provenance,
    /// The tempo exponent for a lane that sets none.
    pub default_k: f64,
    /// The twelve lanes, in [`LANES`]' order.
    pub lanes: [Lane; LANE_COUNT],
}

/// The file as TOML reads it, before it is checked.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFeel {
    format_version: u32,
    meta: RawMeta,
    provenance: RawProvenance,
    scaling: Option<RawScaling>,
    #[serde(default)]
    lane: std::collections::BTreeMap<String, RawLane>,
}

#[derive(Deserialize)]
struct RawMeta {
    id: String,
    name: String,
    #[serde(default)]
    genre: Vec<String>,
    reference_bpm: f64,
    time_signature: [u16; 2],
    steps: usize,
    bars: usize,
    #[serde(default)]
    description: String,
}

#[derive(Deserialize)]
struct RawProvenance {
    author: String,
    method: String,
    authored_on: String,
    #[serde(default)]
    external_sources: Vec<String>,
    #[serde(default)]
    derived_from: Vec<String>,
    #[serde(default)]
    reviewed: bool,
}

#[derive(Deserialize)]
struct RawScaling {
    default_k: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLane {
    k: Option<f64>,
    offset_ms: Vec<f64>,
    vel_ratio: Vec<f64>,
}

/// ⛔ **Whether `id` is a feel's id**: lower-case letters, digits and dashes, 1 to 64 of them —
/// so no path can be built from one (`wavelyne_app::groove::read` asks the same).
#[must_use]
pub fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A field refused.
fn refused(field: impl Into<String>, why: impl Into<String>) -> FeelError {
    FeelError::Field {
        field: field.into(),
        why: why.into(),
    }
}

impl Feel {
    /// ⛔⛔ **A `.feel.toml`, read and checked** — or refused, naming the field.
    ///
    /// # Errors
    ///
    /// [`FeelError`] for a file too large, not TOML, from a newer format, with a field out of
    /// range, or naming an outside source.
    pub fn parse(text: &str) -> Result<Self, FeelError> {
        if text.len() > MAX_FILE_BYTES {
            return Err(FeelError::TooLarge(text.len()));
        }
        // ⚠ The version first, alone: a newer file is refused by its version, not by whichever
        // new field the strict read would trip on.
        if let Ok(table) = text.parse::<toml::Table>() {
            if let Some(version) = table
                .get("format_version")
                .and_then(toml::Value::as_integer)
            {
                let version = u32::try_from(version).unwrap_or(u32::MAX);
                if version > FORMAT_VERSION {
                    return Err(FeelError::FromTheFuture(version));
                }
            }
        }
        let raw: RawFeel =
            toml::from_str(text).map_err(|error| FeelError::Unreadable(error.to_string()))?;
        if raw.format_version != FORMAT_VERSION {
            return Err(FeelError::FromTheFuture(raw.format_version));
        }
        let meta = raw.meta;
        if !is_id(&meta.id) {
            return Err(refused(
                "meta.id",
                "lower-case letters, digits and dashes, 1 to 64",
            ));
        }
        if meta.name.trim().is_empty() || meta.name.chars().count() > 64 {
            return Err(refused("meta.name", "a name of 1 to 64 characters"));
        }
        if !(20.0..=400.0).contains(&meta.reference_bpm) {
            return Err(refused("meta.reference_bpm", "between 20 and 400"));
        }
        if !matches!(meta.steps, 12 | 16) {
            return Err(refused("meta.steps", "12 or 16"));
        }
        if !matches!(meta.bars, 1 | 2 | 4) {
            return Err(refused("meta.bars", "1, 2 or 4"));
        }
        let [beats, value] = meta.time_signature;
        if !(1..=32).contains(&beats) || !matches!(value, 1 | 2 | 4 | 8 | 16) {
            return Err(refused(
                "meta.time_signature",
                "beats 1 to 32 over 1, 2, 4, 8 or 16",
            ));
        }
        let provenance = raw.provenance;
        if let Some(source) = provenance.external_sources.first() {
            return Err(FeelError::Imported(source.clone()));
        }
        if provenance.author.trim().is_empty() {
            return Err(refused("provenance.author", "who made it"));
        }
        if provenance.method.trim().is_empty() {
            return Err(refused("provenance.method", "how it was made"));
        }
        let default_k = raw.scaling.map_or(0.0, |scaling| scaling.default_k);
        if !(0.0..=1.0).contains(&default_k) {
            return Err(refused("scaling.default_k", "between 0 and 1"));
        }
        let length = meta.steps * meta.bars;
        let mut lanes: [Lane; LANE_COUNT] = core::array::from_fn(|_| Lane::grid(default_k));
        for (name, raw_lane) in raw.lane {
            let Some(index) = LANES.iter().position(|lane| *lane == name) else {
                return Err(refused(format!("lane.{name}"), "not a lane"));
            };
            let field = |part: &str| format!("lane.{name}.{part}");
            if raw_lane.offset_ms.len() != length {
                return Err(refused(
                    field("offset_ms"),
                    format!("{length} steps (steps × bars)"),
                ));
            }
            if raw_lane.vel_ratio.len() != length {
                return Err(refused(
                    field("vel_ratio"),
                    format!("{length} steps (steps × bars)"),
                ));
            }
            let lane = &mut lanes[index];
            if let Some(k) = raw_lane.k {
                if !(0.0..=1.0).contains(&k) {
                    return Err(refused(field("k"), "between 0 and 1"));
                }
                lane.k = k;
                lane.k_set = true;
            }
            lane.written = true;
            for (step, offset) in raw_lane.offset_ms.iter().enumerate() {
                if !offset.is_finite() || offset.abs() > LATEST_MS {
                    return Err(refused(
                        field("offset_ms"),
                        format!("step {step}: within ±250 ms"),
                    ));
                }
                lane.offset_ms[step] = *offset;
            }
            for (step, ratio) in raw_lane.vel_ratio.iter().enumerate() {
                if !ratio.is_finite() || !(LEAST_RATIO..=4.0).contains(ratio) {
                    return Err(refused(
                        field("vel_ratio"),
                        format!("step {step}: 0.02 to 4"),
                    ));
                }
                lane.vel_ratio[step] = *ratio;
            }
        }
        Ok(Self {
            id: meta.id,
            name: meta.name.trim().to_owned(),
            genre: meta.genre,
            reference_bpm: meta.reference_bpm,
            time_signature: (beats, value),
            steps: meta.steps,
            bars: meta.bars,
            description: meta.description,
            provenance: Provenance {
                author: provenance.author,
                method: provenance.method,
                authored_on: provenance.authored_on,
                external_sources: provenance.external_sources,
                derived_from: provenance.derived_from,
                reviewed: provenance.reviewed,
            },
            default_k,
            lanes,
        })
    }

    /// ⛔ **The grid itself** — every offset zero, every ratio one.
    #[must_use]
    pub fn grid() -> Self {
        Self {
            id: "grid".to_owned(),
            name: "Grid".to_owned(),
            genre: Vec::new(),
            reference_bpm: 120.0,
            time_signature: (4, 4),
            steps: 16,
            bars: 1,
            description: String::new(),
            provenance: Provenance {
                author: "Freally Wavelyne".to_owned(),
                method: "the grid".to_owned(),
                authored_on: String::new(),
                external_sources: Vec::new(),
                derived_from: Vec::new(),
                reviewed: true,
            },
            default_k: 0.0,
            lanes: core::array::from_fn(|_| Lane::grid(0.0)),
        }
    }

    /// How many steps the table runs before it repeats.
    #[must_use]
    pub const fn length(&self) -> usize {
        self.steps * self.bars
    }

    /// ⛔ **How long one step is, in quarter notes** — the feel's own bar over its steps.
    #[must_use]
    pub fn step_quarters(&self) -> f64 {
        let (beats, value) = self.time_signature;
        let bar = f64::from(beats) * 4.0 / f64::from(value.max(1));
        #[allow(clippy::cast_precision_loss)]
        let steps = self.steps as f64;
        bar / steps
    }

    /// ⛔⛔ **The file, written back** in the one layout the factory feels are written in, so a
    /// feel read and written is the same bytes (`a_feel_round_trips_byte_for_byte`).
    #[must_use]
    pub fn to_toml(&self) -> String {
        let quote = |text: &str| {
            let mut out = String::from("\"");
            for c in text.chars() {
                match c {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    _ => out.push(c),
                }
            }
            out.push('"');
            out
        };
        let list = |items: &[String]| {
            let quoted: Vec<String> = items.iter().map(|item| quote(item)).collect();
            format!("[{}]", quoted.join(", "))
        };
        let numbers = |values: &[f64]| {
            let written: Vec<String> = values.iter().map(|value| format!("{value}")).collect();
            format!("[{}]", written.join(", "))
        };
        let mut out = String::new();
        out.push_str(&format!("format_version = {FORMAT_VERSION}\n\n[meta]\n"));
        out.push_str(&format!("id = {}\n", quote(&self.id)));
        out.push_str(&format!("name = {}\n", quote(&self.name)));
        out.push_str(&format!("genre = {}\n", list(&self.genre)));
        out.push_str(&format!("reference_bpm = {}\n", self.reference_bpm));
        out.push_str(&format!(
            "time_signature = [{}, {}]\n",
            self.time_signature.0, self.time_signature.1
        ));
        out.push_str(&format!("steps = {}\nbars = {}\n", self.steps, self.bars));
        out.push_str(&format!(
            "description = {}\n\n[provenance]\n",
            quote(&self.description)
        ));
        let p = &self.provenance;
        out.push_str(&format!("author = {}\n", quote(&p.author)));
        out.push_str(&format!("method = {}\n", quote(&p.method)));
        out.push_str(&format!("authored_on = {}\n", quote(&p.authored_on)));
        out.push_str(&format!(
            "external_sources = {}\n",
            list(&p.external_sources)
        ));
        out.push_str(&format!("derived_from = {}\n", list(&p.derived_from)));
        out.push_str(&format!("reviewed = {}\n\n[scaling]\n", p.reviewed));
        out.push_str(&format!("default_k = {}\n", self.default_k));
        let length = self.length();
        for (index, lane) in self.lanes.iter().enumerate() {
            if !lane.written {
                continue;
            }
            out.push_str(&format!("\n[lane.{}]\n", LANES[index]));
            if lane.k_set {
                out.push_str(&format!("k = {}\n", lane.k));
            }
            out.push_str(&format!(
                "offset_ms = {}\n",
                numbers(&lane.offset_ms[..length])
            ));
            out.push_str(&format!(
                "vel_ratio = {}\n",
                numbers(&lane.vel_ratio[..length])
            ));
        }
        out
    }

    /// ⛔ **One lane at a point of the bar**: the offset in milliseconds (tempo-scaled) and the
    /// velocity ratio, at `quarters` into the song. ⚠ Steps 1 and 2 of the maths.
    #[must_use]
    pub fn at(&self, lane: usize, quarters: f64, tempo_bpm: f64, interpolate: bool) -> (f64, f64) {
        let Some(lane) = self.lanes.get(lane) else {
            return (0.0, 1.0);
        };
        let length = self.length();
        #[allow(clippy::cast_precision_loss)]
        let span = length as f64;
        let position = (quarters / self.step_quarters()).rem_euclid(span);
        let tempo = if tempo_bpm.is_finite() && tempo_bpm > 0.0 {
            tempo_bpm
        } else {
            self.reference_bpm
        };
        let scale = (self.reference_bpm / tempo).powf(lane.k);
        let (offset, ratio) = if interpolate {
            let floor = position.floor();
            let fraction = position - floor;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let step = (floor as usize) % length;
            let next = (step + 1) % length;
            let offset =
                (1.0 - fraction).mul_add(lane.offset_ms[step], fraction * lane.offset_ms[next]);
            let ratio = (1.0 - fraction)
                .mul_add(
                    lane.vel_ratio[step].ln(),
                    fraction * lane.vel_ratio[next].ln(),
                )
                .exp();
            (offset, ratio)
        } else {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let step = (position.round() as usize) % length;
            (lane.offset_ms[step], lane.vel_ratio[step])
        };
        (offset * scale, ratio)
    }
}

/// ⛔⛔ **WHAT A NOTE IS MOVED BY** — steps 3 to 6 of the maths over two feels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// `0.0 ..= 1.0`: A to B.
    pub blend: f64,
    /// `0.0 ..= 2.0`.
    pub depth: f64,
    /// Snap or interpolate.
    pub interpolate: bool,
    /// The earliest a note may go, in milliseconds (the lookahead, or read-ahead).
    pub earliest_ms: f64,
    /// Each lane's depth, `0.0 ..= 2.0`.
    pub lane_depth: [f64; LANE_COUNT],
    /// Each lane's own offset, in milliseconds.
    pub lane_offset_ms: [f64; LANE_COUNT],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            blend: 0.0,
            depth: 1.0,
            interpolate: true,
            earliest_ms: 20.0,
            lane_depth: [1.0; LANE_COUNT],
            lane_offset_ms: [0.0; LANE_COUNT],
        }
    }
}

/// ⛔⛔ **A NOTE OF `lane`, AT `quarters` INTO THE SONG, MOVED** — its offset in milliseconds
/// and its velocity ratio, through both feels and every control, in the plan's order.
#[must_use]
pub fn shape(
    a: &Feel,
    b: &Feel,
    settings: &Settings,
    lane: usize,
    quarters: f64,
    tempo_bpm: f64,
) -> (f64, f64) {
    let lane = lane.min(LANE_COUNT - 1);
    let (offset_a, ratio_a) = a.at(lane, quarters, tempo_bpm, settings.interpolate);
    let (offset_b, ratio_b) = b.at(lane, quarters, tempo_bpm, settings.interpolate);
    let blend = settings.blend.clamp(0.0, 1.0);
    // ⛔ Step 3: offsets linearly, ratios in log space. ⚠ At 0 and 1 the feel itself, exactly.
    let (offset, ratio) = if blend <= 0.0 {
        (offset_a, ratio_a)
    } else if blend >= 1.0 {
        (offset_b, ratio_b)
    } else {
        (
            (1.0 - blend).mul_add(offset_a, blend * offset_b),
            (1.0 - blend)
                .mul_add(
                    ratio_a.max(LEAST_RATIO).ln(),
                    blend * ratio_b.max(LEAST_RATIO).ln(),
                )
                .exp(),
        )
    };
    // ⛔ Steps 4 and 5: the depth, then the lane's.
    let depth = settings.depth.clamp(0.0, 2.0);
    let lane_depth = settings.lane_depth[lane].clamp(0.0, 2.0);
    let offset = (offset * depth).mul_add(lane_depth, settings.lane_offset_ms[lane]);
    let ratio = ratio.max(LEAST_RATIO).powf(depth * lane_depth);
    // ⛔ Step 6: clamped.
    (
        offset.clamp(-settings.earliest_ms.max(0.0), LATEST_MS),
        ratio,
    )
}

/// ⛔ **A General MIDI drum note's lane**, or `None` for a note no lane plays (it passes through).
#[must_use]
pub const fn lane_of(note: u8) -> Option<usize> {
    Some(match note {
        35 | 36 => 0,
        38 | 40 => 1,
        39 => 2,
        37 => 3,
        42 | 44 => 4,
        46 => 5,
        51 | 53 | 59 => 6,
        49 | 52 | 55 | 57 => 7,
        41 | 43 | 45 => 8,
        47 | 48 => 9,
        50 => 10,
        54 | 56 | 58 | 60..=81 => 11,
        _ => return None,
    })
}

/// ⛔ **The note a lane plays** — its General MIDI drum.
#[must_use]
pub const fn note_of(lane: usize) -> u8 {
    match lane {
        0 => 36,
        1 => 38,
        2 => 39,
        3 => 37,
        4 => 42,
        5 => 46,
        6 => 51,
        7 => 49,
        8 => 45,
        9 => 47,
        10 => 50,
        _ => 56,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small feel, written out by hand.
    const SAMPLE: &str = "format_version = 1

[meta]
id = \"test-feel\"
name = \"Test Feel\"
genre = [\"test\"]
reference_bpm = 90
time_signature = [4, 4]
steps = 16
bars = 1
description = \"A snare late on two and four.\"

[provenance]
author = \"Freally Wavelyne\"
method = \"hand-authored for a test\"
authored_on = \"2026-11-04\"
external_sources = []
derived_from = []
reviewed = false

[scaling]
default_k = 0.4

[lane.snare]
k = 0.5
offset_ms = [0, 0, 0, 0, 18, 0, 0, 0, 0, 0, 0, 0, 22, 0, 0, 0]
vel_ratio = [1, 1, 1, 1, 1.1, 1, 1, 1, 1, 1, 1, 1, 0.9, 1, 1, 1]
";

    fn sample() -> Feel {
        Feel::parse(SAMPLE).expect("the sample reads")
    }

    #[test]
    fn a_feel_round_trips_byte_for_byte() {
        let feel = sample();
        assert_eq!(feel.to_toml(), SAMPLE);
        assert_eq!(Feel::parse(&feel.to_toml()).expect("reads back"), feel);
    }

    /// ⛔⛔ **TASK-445's Verify: a feel at its reference tempo is unscaled** — and scaled by the
    /// written formula elsewhere, to 1e-9.
    #[test]
    fn at_its_reference_tempo_a_feel_is_its_table() {
        let feel = sample();
        let (offset, ratio) = feel.at(1, 1.0, 90.0, false);
        assert_eq!(offset, 18.0);
        assert_eq!(ratio, 1.1);
        for tempo in [60.0, 120.0, 200.0] {
            let (offset, _) = feel.at(1, 1.0, tempo, false);
            let want = 18.0 * (90.0_f64 / tempo).powf(0.5);
            assert!((offset - want).abs() < 1e-9, "{tempo}: {offset} vs {want}");
        }
        // ⚠ A lane that sets no k takes the default.
        assert_eq!(feel.lanes[0].k, 0.4);
    }

    /// ⛔⛔ **TASK-445's Verify: a blend at 0.5 is the midpoint** — offsets halfway, ratios at
    /// their geometric mean; 0 is A exactly and 1 is B.
    #[test]
    fn a_blend_at_a_half_is_the_midpoint() {
        let a = sample();
        let mut b = sample();
        b.lanes[1].offset_ms[4] = -10.0;
        b.lanes[1].vel_ratio[4] = 0.5;
        let mut settings = Settings {
            earliest_ms: 80.0,
            ..Settings::default()
        };
        settings.blend = 0.5;
        let (offset, ratio) = shape(&a, &b, &settings, 1, 1.0, 90.0);
        assert!((offset - 4.0).abs() < 1e-12, "{offset}");
        assert!((ratio - (1.1_f64 * 0.5).sqrt()).abs() < 1e-12, "{ratio}");
        settings.blend = 0.0;
        assert_eq!(shape(&a, &b, &settings, 1, 1.0, 90.0), (18.0, 1.1));
        settings.blend = 1.0;
        assert_eq!(shape(&a, &b, &settings, 1, 1.0, 90.0), (-10.0, 0.5));
    }

    /// ⛔ Depth 0 is the grid; the lane's depth and offset come after, in that order; the clamp
    /// is last.
    #[test]
    fn depth_then_the_lane_then_the_clamp() {
        let feel = sample();
        let mut settings = Settings {
            depth: 0.0,
            ..Settings::default()
        };
        assert_eq!(shape(&feel, &feel, &settings, 1, 1.0, 90.0), (0.0, 1.0));
        settings.depth = 2.0;
        settings.lane_depth[1] = 0.5;
        settings.lane_offset_ms[1] = 3.0;
        let (offset, ratio) = shape(&feel, &feel, &settings, 1, 1.0, 90.0);
        assert!((offset - (18.0 * 2.0 * 0.5 + 3.0)).abs() < 1e-12);
        assert!((ratio - 1.1_f64.powf(1.0)).abs() < 1e-12);
        settings.lane_offset_ms[1] = -60.0;
        settings.earliest_ms = 20.0;
        assert_eq!(shape(&feel, &feel, &settings, 1, 1.0, 90.0).0, -20.0);
    }

    /// ⛔ Interpolate is the table on the grid and continuous between; Snap takes the nearest.
    #[test]
    fn between_steps_the_offset_runs_continuously() {
        let feel = sample();
        let step = feel.step_quarters();
        assert_eq!(feel.at(1, 4.0 * step, 90.0, true).0, 18.0);
        let half = feel.at(1, 4.5 * step, 90.0, true).0;
        assert!((half - 9.0).abs() < 1e-9, "{half}");
        assert_eq!(feel.at(1, 4.4 * step, 90.0, false).0, 18.0);
        assert_eq!(feel.at(1, 4.6 * step, 90.0, false).0, 0.0);
        let mut previous = feel.at(1, 0.0, 90.0, true).0;
        for n in 1..=1_600 {
            let now = feel.at(1, f64::from(n) * step / 100.0, 90.0, true).0;
            assert!(
                (now - previous).abs() <= 22.0 / 100.0 + 1e-9,
                "a jump at {n}"
            );
            previous = now;
        }
    }

    /// ⛔ The provenance gate, and every refusal naming its field.
    #[test]
    fn a_feel_that_names_a_source_or_breaks_a_range_is_refused_by_name() {
        let imported = SAMPLE.replace(
            "external_sources = []",
            "external_sources = [\"a template\"]",
        );
        assert_eq!(
            Feel::parse(&imported),
            Err(FeelError::Imported("a template".to_owned()))
        );
        let newer = SAMPLE.replace("format_version = 1", "format_version = 2");
        assert_eq!(Feel::parse(&newer), Err(FeelError::FromTheFuture(2)));
        for (from, to, field) in [
            ("steps = 16", "steps = 15", "meta.steps"),
            ("bars = 1", "bars = 3", "meta.bars"),
            (
                "reference_bpm = 90",
                "reference_bpm = 1000",
                "meta.reference_bpm",
            ),
            ("k = 0.5", "k = 2", "lane.snare.k"),
            ("18, 0, 0, 0, 0", "18, 0, 0, 0", "lane.snare.offset_ms"),
            ("1.1, 1, 1", "0, 1, 1", "lane.snare.vel_ratio"),
            ("id = \"test-feel\"", "id = \"Test Feel\"", "meta.id"),
        ] {
            match Feel::parse(&SAMPLE.replace(from, to)) {
                Err(FeelError::Field { field: named, .. }) => assert_eq!(named, field, "{to}"),
                other => panic!("{to}: {other:?}"),
            }
        }
        assert!(matches!(
            Feel::parse("not toml ["),
            Err(FeelError::Unreadable(_))
        ));
        assert!(matches!(
            Feel::parse(&"#".repeat(MAX_FILE_BYTES + 1)),
            Err(FeelError::TooLarge(_))
        ));
    }

    #[test]
    fn every_lane_has_a_drum_and_every_drum_its_lane() {
        for lane in 0..LANE_COUNT {
            assert_eq!(lane_of(note_of(lane)), Some(lane));
        }
        assert_eq!(lane_of(30), None);
        assert_eq!(lane_of(96), None);
    }
}
