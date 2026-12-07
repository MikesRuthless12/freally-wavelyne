//! ⛔⛔ **A MASTER FOR EACH DESTINATION** — Phase M6, TASK-417 (PRD FR-125), with
//! TASK-418's car and phone checks of every master (FR-126).
//!
//! ▶ *"Tick destinations from the platform table (each row's loudness, ceiling
//! and file, its source and date); one master each from the same mix, exported
//! together."* The table is `data/loudness-targets.json` — the Mixer's loudness
//! panel's own (TASK-124), extended with each row's file, tolerance, sources and
//! the day they were read — so there is one table, never two.
//!
//! # ⛔ How one master is made
//!
//! 1. **The mix, rendered once per sample rate the ticked rows ask for**, through
//!    the session's own master chain and plugins, written as it renders into a
//!    spool on disk (`crate::spool`) and measured as it goes. ⚠ *The same mix*:
//!    one project, one mixer, one render per rate — never a render per row.
//! 2. **Its gain found, row by row**: the spool is passed through a gain and
//!    `Wavelyne Limiter` (`ceiling`, the roster's own, its ceiling the row's —
//!    since TASK-411 running the studio limiter's detector and hold, which held
//!    a ceiling by BS.1770's meter where the device's own let 0.08 dB over,
//!    `wavelyne-dsp/tests/never_two_of_the_same.rs`) and measured
//!    (`wavelyne_studio::loudness::PrintMeter`, BS.1770-5);
//!    the gain is corrected until the integrated loudness lands within a tenth
//!    of a LU of the row's target (a secant on the measured answer, because the
//!    limiter makes the loudness bend under the gain), at most [`MAX_PASSES`]
//!    passes.
//! 3. **Written** in the row's format through the product's one streaming writer
//!    (`wavelyne_audio::export::FileWriter`), measured once more and checked as
//!    a phone and a car would play it (`wavelyne_studio::checks::Checker`) —
//!    all in the same pass, a block at a time.
//!
//! ⚠ **What it holds is a block**, whatever the song's length (TASK-422): the
//! render, every pass and the writer all stream. The spool is disk: eight bytes
//! a frame, removed when the export ends, whatever happened.
//!
//! ⛔ **A row the mix cannot reach is still written, and says so** — a quiet,
//! dynamic mix asked for −8 LUFS may need more limiting than it can take.
//! `meets` is the measurement of the written file, never the target restated.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use wavelyne_audio::export::{Depth, FileWriter, Format, Plan, Range};
use wavelyne_audio::mixer::Mixer;
use wavelyne_dsp::device::{Block, Context, StockDevice};
use wavelyne_project::project::Project;
use wavelyne_studio::checks::{CheckNote, Checker, Checks};
use wavelyne_studio::loudness::{LoudnessReport, PrintMeter};
use wavelyne_studio::util::{db_to_gain, FLOOR_DB};

use super::hz;
use crate::bounce::{BlockSink, BounceError, Plugins, Reading};
use crate::exporting::Bouncing;
use crate::loudness::{LoudnessTarget, MasterFormat};
use crate::mixer::Projection;
use crate::spool::{Spool, READ_FRAMES};

/// ⛔ **The most passes a master's gain is searched over.** Each is a read of
/// the spool through the limiter and the meter; a mix that has not landed by
/// then is limited past what gain can move, and is written as it stands.
pub const MAX_PASSES: usize = 8;

/// How close the search aims, LU — well inside any row's tolerance.
const AIM_LU: f64 = 0.05;

/// ⛔ **One destination's master, as measured from what was written.**
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct MasterRow {
    /// The platform table's row id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The file written, for a report and for the Spec Gate to check.
    pub file: String,
    /// What it was written as.
    pub format: MasterFormat,
    /// The row's target, LUFS.
    pub target_lufs: f64,
    /// How close it had to land, LU.
    pub tolerance_lu: f64,
    /// The ceiling it was limited under, dBTP.
    pub ceiling_dbtp: f64,
    /// The gain the mix was given before the limiter, dB.
    pub gain_db: f64,
    /// ⛔ **Measured on the written master**: integrated loudness, LUFS.
    pub integrated_lufs: f64,
    /// Its true peak, dBTP.
    pub true_peak_dbtp: f64,
    /// Its loudest sample, dBFS.
    pub sample_peak_dbfs: f64,
    /// Its loudness range, LU.
    pub range_lu: f64,
    /// ⛔ **Whether it met its row**: within the tolerance, under the ceiling.
    pub meets: bool,
    /// ⛔ TASK-418: as a phone's speaker would play it.
    pub phone: SpeakerCheck,
    /// ⛔ TASK-418: as a car's cabin would play it.
    pub car: SpeakerCheck,
}

/// ⛔ **One of TASK-418's checks of a master**: passed, the readings it judged
/// by, and what to change — words the page puts in the producer's language.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct SpeakerCheck {
    /// Nothing to change.
    pub passed: bool,
    /// The readings, by name, dB (or a correlation, −1 to +1).
    pub readings: Vec<CheckReading>,
    /// What to change, in the order found.
    pub notes: Vec<CheckAdvice>,
}

/// A reading a check judged by.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct CheckReading {
    /// Which reading.
    pub what: ReadingKind,
    /// Its value.
    pub value: f64,
}

/// The readings TASK-418's checks report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum ReadingKind {
    /// The bass's harmonics (200–700 Hz) against its fundamentals, dB.
    BassHarmonics,
    /// The channels' correlation.
    Correlation,
    /// How far the mono sum falls under the stereo, dB.
    MonoLoss,
    /// The side's low end against the mid's, dB.
    LowEndSide,
    /// The 80–150 Hz build-up over the mix's own slope, dB.
    Boom,
    /// The 200–400 Hz build-up, dB.
    LowMids,
}

/// What a failed check suggests changing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum CheckAdvice {
    /// The bass lives in fundamentals a phone cannot play.
    AddBassHarmonics,
    /// The mix cancels summed to mono.
    FixPhase,
    /// The low end is stereo.
    NarrowLowEnd,
    /// It booms at 80–150 Hz.
    CutBoom,
    /// It is muddy at 200–400 Hz.
    CutLowMids,
}

impl From<CheckNote> for CheckAdvice {
    fn from(note: CheckNote) -> Self {
        match note {
            CheckNote::AddBassHarmonics => Self::AddBassHarmonics,
            CheckNote::FixPhase => Self::FixPhase,
            CheckNote::NarrowLowEnd => Self::NarrowLowEnd,
            CheckNote::CutBoom => Self::CutBoom,
            CheckNote::CutLowMids => Self::CutLowMids,
        }
    }
}

/// TASK-418's two checks, as the page reads them.
fn speaker_checks(checks: &Checks) -> (SpeakerCheck, SpeakerCheck) {
    let notes = |found: &[Option<CheckNote>; 4]| -> Vec<CheckAdvice> {
        found.iter().flatten().map(|&note| note.into()).collect()
    };
    let reading = |what, value: f32| CheckReading {
        what,
        value: f64::from(value),
    };
    let phone = SpeakerCheck {
        passed: checks.phone.passed,
        readings: vec![
            reading(
                ReadingKind::BassHarmonics,
                checks.phone.bass_through_harmonics_db,
            ),
            reading(ReadingKind::Correlation, checks.phone.correlation),
            reading(ReadingKind::MonoLoss, checks.phone.mono_loss_db),
            reading(ReadingKind::LowEndSide, checks.phone.low_end_side_db),
        ],
        notes: notes(&checks.phone.notes),
    };
    let car = SpeakerCheck {
        passed: checks.car.passed,
        readings: vec![
            reading(ReadingKind::Boom, checks.car.buildup_80_150_db),
            reading(ReadingKind::LowMids, checks.car.buildup_200_400_db),
        ],
        notes: notes(&checks.car.notes),
    };
    (phone, car)
}

/// ⛔ **What one export of masters made.**
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct MastersReport {
    /// The folder they were written into.
    pub folder: String,
    /// One per destination, in the table's order.
    pub masters: Vec<MasterRow>,
}

/// Why the masters could not be made.
#[derive(Debug, thiserror::Error)]
pub enum MasterError {
    /// No destination was ticked.
    #[error("tick at least one destination to make its master")]
    NothingTicked,
    /// A ticked row has no file to be written as.
    #[error("{0} is not a destination a master can be made for")]
    NotADestination(String),
    /// ⛔ The mix measured as silence: there is nothing to bring to a loudness.
    #[error("the mix is silent, so there is no loudness to bring to a target")]
    Silent,
    /// The render refused.
    #[error("{0}")]
    Bounce(#[from] BounceError),
    /// The disk or the writer refused.
    #[error("the master could not be written: {0}")]
    Io(#[from] std::io::Error),
}

/// ⛔ **The masters' folder** — inside the one the producer chose, named from the
/// project through the export's own scrubbing (`companion::safe`), so a project
/// name cannot steer it anywhere else.
#[must_use]
pub fn folder_in(chosen: &Path, project: &Project) -> PathBuf {
    chosen.join(format!(
        "{} masters",
        crate::companion::safe(project.name())
    ))
}

/// The file one destination's master is written to.
fn file_for(folder: &Path, project: &Project, row: &LoudnessTarget, format: Format) -> PathBuf {
    folder.join(format!(
        "{} - {}.{}",
        crate::companion::safe(project.name()),
        crate::companion::safe(&row.name),
        format.extension()
    ))
}

/// A row's export format and depth, as the writer takes them: WAV for a format
/// nothing knows, 24-bit for a depth no encoder writes.
fn format_of(master: &MasterFormat) -> (Format, Depth) {
    let format = Format::from_token(&master.format).unwrap_or(Format::Wav);
    let depth = Depth::from_bits(master.depth).unwrap_or(Depth::Int24);
    (format, format.written_depth(depth))
}

/// ⛔⛔ **EVERY TICKED DESTINATION'S MASTER, FROM ONE MIX, INTO ONE FOLDER.**
///
/// `rows` are the ticked rows of the platform table, in its order; `into` the
/// folder to create (see [`folder_in`]); `tail_seconds` how long the song rings
/// past its last clip. `plugins_at` starts the session's hosted plugins for one
/// render at a sample rate (TASK-368's rule: the export's own instances) — ⛔ a
/// plugin is told its rate when it starts, so each rate's render gets its own.
/// `report` is told each file as it begins and the blocks of it as they land:
/// the renders first, then the masters.
///
/// # Errors
/// [`MasterError`] — nothing ticked, the mix silent, the render or the disk.
#[allow(clippy::too_many_arguments)]
pub fn export(
    project: &Project,
    mixer: &Mixer,
    projection: &Projection,
    into: &Path,
    rows: &[LoudnessTarget],
    tail_seconds: f64,
    plugins_at: &mut dyn FnMut(u32) -> Box<dyn Plugins>,
    report: &dyn Fn(Bouncing),
) -> Result<MastersReport, MasterError> {
    if rows.is_empty() {
        return Err(MasterError::NothingTicked);
    }
    let mut by_rate: BTreeMap<u32, Vec<(usize, &LoudnessTarget, &MasterFormat)>> = BTreeMap::new();
    for (at, row) in rows.iter().enumerate() {
        let Some(master) = row.master.as_ref() else {
            return Err(MasterError::NotADestination(row.name.clone()));
        };
        by_rate
            .entry(master.sample_rate)
            .or_default()
            .push((at, row, master));
    }
    // ⚠ Refused before the folder exists: an empty arrangement — and (review
    // 425.2) a master its file's header cannot measure: a WAV's lengths are
    // 32-bit, and that was asked only when the master was finished, after the
    // whole mix had rendered.
    for (&rate, group) in &by_rate {
        let frames =
            crate::bounce::preflight_streaming(project, rate, tail_frames(tail_seconds, rate))?;
        for &(_, _, master) in group {
            let (format, depth) = format_of(master);
            Plan {
                path: PathBuf::new(),
                format,
                depth,
                sample_rate: rate,
                channels: 2,
                range: Range::all(),
                dither: false,
            }
            .holds(frames as u64)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        }
    }
    std::fs::create_dir_all(into)?;

    let files = u32::try_from(by_rate.len() + rows.len()).unwrap_or(u32::MAX);
    // ⛔⛔ TASK-424 (PRD § 7: *"masters made at ≥ 4× real time"*): **the mix
    // renders across the cores**, on a pool of the export's own, the live
    // stream's size — the same bits as one thread (`bounce::render_streaming_on`).
    // ⚠ Its workers go when the export does.
    let pool = std::sync::Arc::new(wavelyne_audio::pool::RenderPool::new(
        wavelyne_audio::pool::RenderPool::default_workers(),
    ));
    let mut file = 0_u32;
    let mut made: Vec<(usize, MasterRow)> = Vec::new();
    for (&rate, group) in &by_rate {
        file += 1;
        let this = file;
        report(Bouncing {
            file: this,
            files,
            permille: 0,
        });
        // 1. The mix, once at this rate, to disk — its plugins started for this
        // render and closed when it ends.
        let (mut spool, mix) =
            mix_onto_spool(&into.join(format!(".mix-{rate}.part")), rate, &mut |sink| {
                let mut plugins = plugins_at(rate);
                crate::bounce::render_streaming_on(
                    &pool,
                    project,
                    mixer,
                    projection,
                    rate,
                    None,
                    Reading::Audible,
                    tail_frames(tail_seconds, rate),
                    plugins.as_mut(),
                    &|permille| {
                        report(Bouncing {
                            file: this,
                            files,
                            permille,
                        });
                    },
                    sink,
                )
            })?;
        if !audible(mix.integrated) {
            return Err(MasterError::Silent);
        }
        spool.seal()?;
        // 2. and 3. ⛔⛔ TASK-424 (PRD § 7, the masters at ≥ 4× real time):
        // **each row's master from it on a thread of its own**, side by side —
        // every pass reads the sealed spool through its own file and a row's
        // search, limiter and meter are its alone, so each master is the same
        // bits as when the rows took turns. Said begun on this thread as each
        // starts; the first refusal, in the rows' order, is the export's.
        let (spool, mix) = (&spool, &mix);
        let rows_made = std::thread::scope(|scope| {
            let (began, begins) = std::sync::mpsc::channel::<u32>();
            // ⚠ The rows' files follow this rate's render, in the table's order.
            let threads: Vec<_> = (this + 1..)
                .zip(group)
                .map(|(this, &(at, row, master))| {
                    let began = began.clone();
                    scope.spawn(move || {
                        let _ = began.send(this);
                        master_one(spool, rate, mix, project, into, row, master)
                            .map(|made_row| (at, made_row))
                    })
                })
                .collect();
            drop(began);
            for this in begins {
                report(Bouncing {
                    file: this,
                    files,
                    permille: 0,
                });
            }
            threads
                .into_iter()
                .map(|thread| {
                    thread.join().unwrap_or_else(|_| {
                        Err(MasterError::from(std::io::Error::other(
                            "a master's thread stopped",
                        )))
                    })
                })
                .collect::<Vec<_>>()
        });
        file += u32::try_from(group.len()).unwrap_or(u32::MAX);
        for made_row in rows_made {
            made.push(made_row?);
        }
    }
    made.sort_by_key(|(at, _)| *at);
    Ok(MastersReport {
        folder: into.display().to_string(),
        masters: made.into_iter().map(|(_, row)| row).collect(),
    })
}

/// ⛔ **The mix, rendered once onto a spool on disk and measured as it goes** —
/// step 1 of every master (see the module's note), and of *Mix it for me*
/// (TASK-420), whose master is landed by [`fit`] and [`pass`] from the same
/// spool. `render` is the render, handed the sink each block goes to. ⚠ The
/// spool comes back unsealed: [`Spool::seal`] it before reading it.
///
/// # Errors
/// [`MasterError`] — the disk, or the render.
pub(crate) fn mix_onto_spool(
    at: &Path,
    rate: u32,
    render: &mut dyn FnMut(BlockSink<'_>) -> Result<usize, BounceError>,
) -> Result<(Spool, LoudnessReport), MasterError> {
    let mut spool = Spool::create(at, usize::from(crate::bounce::CHANNELS))?;
    let mut meter = PrintMeter::new(hz(rate));
    let (mut left, mut right) = (Vec::new(), Vec::new());
    render(&mut |block| {
        spool
            .push(block)
            .map_err(|error| BounceError::Write(error.to_string()))?;
        super::split(block, &mut left, &mut right);
        meter.push(&left, &right);
        Ok(())
    })?;
    Ok((spool, meter.finish()))
}

/// Whether a mix's integrated loudness is something to master.
///
/// ⛔ Gemini's review, B-23: **a number, and above the floor.** `NaN <= FLOOR_DB` is false, so a
/// loudness that is not a number passed a `<=` guard as not silent, and every master took a gain
/// that is not a number from it.
fn audible(integrated: f32) -> bool {
    integrated.is_finite() && integrated > FLOOR_DB
}

/// `seconds` of tail at `rate`, in frames.
fn tail_frames(seconds: f64, rate: u32) -> usize {
    let seconds = if seconds.is_finite() {
        seconds.clamp(0.0, crate::exporting::MAX_TAIL_SECONDS)
    } else {
        0.0
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (seconds * f64::from(rate)).round() as usize;
    frames
}

/// ⛔⛔ **THE MASTER'S LIMITER IS `Wavelyne Limiter`** (`ceiling`) — TASK-411,
/// *never two of the same*. ▶ The masters were made through Handscore's studio
/// limiter; M6 measured it against the roster's: by BS.1770's own meter the
/// studio's held a −1 dBTP ceiling and the device let −0.92 dBTP out, and the
/// studio's cost a quarter as much — so its detector and hold went INSIDE the
/// device, and the device is the one limiter, here as on a chain: built
/// through the registry at its defaults (8× detection, 1.5 ms look-ahead,
/// Transparent), its ceiling the row's and its release the studio's 100 ms.
struct Limit {
    device: Box<dyn StockDevice>,
    rate: f64,
    /// One block of both lanes, widened: left then right.
    scratch: Vec<f64>,
}

impl Limit {
    /// The limiter for a row's `ceiling` (dBTP) at `rate`.
    fn new(rate: u32, ceiling: f64) -> Result<Self, MasterError> {
        let rate = f64::from(rate);
        let mut device = wavelyne_dsp::registry::build("limiter", rate, READ_FRAMES)
            .ok_or_else(|| std::io::Error::other("the Wavelyne Limiter is not built"))?;
        let spec = device.spec();
        for (id, value) in [("ceiling", ceiling), ("gain", 0.0), ("release", 100.0)] {
            if let Some(index) = spec.params.iter().position(|param| param.id == id) {
                device.set_param(index, value);
            }
        }
        device.settle();
        Ok(Self {
            device,
            rate,
            scratch: vec![0.0; READ_FRAMES * 2],
        })
    }

    /// The samples it delays the master by.
    fn latency(&self) -> usize {
        self.device.latency_samples() as usize
    }

    /// One stretch of both lanes, limited in place, a block at a time.
    #[allow(clippy::cast_possible_truncation)]
    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let context = Context {
            sample_rate: self.rate,
            rolling: true,
            ..Context::default()
        };
        for (l, r) in left
            .chunks_mut(READ_FRAMES)
            .zip(right.chunks_mut(READ_FRAMES))
        {
            let frames = l.len();
            let (lanes_l, lanes_r) = self.scratch.split_at_mut(READ_FRAMES);
            for (to, from) in lanes_l.iter_mut().zip(l.iter()) {
                *to = f64::from(*from);
            }
            for (to, from) in lanes_r.iter_mut().zip(r.iter()) {
                *to = f64::from(*from);
            }
            let mut block = Block {
                lanes: [&mut lanes_l[..frames], &mut lanes_r[..frames]],
                notes: &[],
                context,
            };
            self.device.process(&mut block);
            for (to, from) in l.iter_mut().zip(lanes_l.iter()) {
                *to = *from as f32;
            }
            for (to, from) in r.iter_mut().zip(lanes_r.iter()) {
                *to = *from as f32;
            }
        }
    }
}

/// ⛔ **One destination's master**: its gain searched, then written, measured
/// and checked in one more pass.
fn master_one(
    spool: &Spool,
    rate: u32,
    mix: &LoudnessReport,
    project: &Project,
    into: &Path,
    row: &LoudnessTarget,
    master: &MasterFormat,
) -> Result<MasterRow, MasterError> {
    let ceiling = row.ceiling_dbtp();
    let tolerance = row.tolerance_lu();
    let gain_db = fit(spool, rate, mix, row.lufs, ceiling)?;

    let (format, depth) = format_of(master);
    let path = file_for(into, project, row, format);
    let plan = Plan {
        path: path.clone(),
        format,
        depth,
        sample_rate: rate,
        channels: 2,
        range: Range::all(),
        dither: master.dither,
    };
    let refused =
        |error: wavelyne_audio::export::ExportError| std::io::Error::other(error.to_string());
    let mut writer = FileWriter::create(&plan).map_err(refused)?;
    let mut checker = Checker::new(hz(rate));
    let measured = pass(
        spool,
        rate,
        gain_db,
        ceiling,
        &mut |left, right, interleaved| {
            checker.push(left, right);
            writer.push(interleaved).map_err(refused)
        },
    )?;
    writer.finish().map_err(refused)?;
    let (phone, car) = speaker_checks(&checker.finish());

    let integrated = f64::from(measured.integrated);
    let true_peak = f64::from(measured.true_peak_db);
    Ok(MasterRow {
        id: row.id.clone(),
        name: row.name.clone(),
        file: path.display().to_string(),
        format: master.clone(),
        target_lufs: row.lufs,
        tolerance_lu: tolerance,
        ceiling_dbtp: ceiling,
        gain_db,
        integrated_lufs: integrated,
        true_peak_dbtp: true_peak,
        sample_peak_dbfs: f64::from(measured.sample_peak_db),
        range_lu: f64::from(measured.range),
        meets: (integrated - row.lufs).abs() <= tolerance && true_peak <= ceiling,
        phone,
        car,
    })
}

/// ⛔ **The gain that lands the master on `target`**, searched by passes over
/// the spool through the limiter: first the plain difference, then a secant on
/// what each pass measured — the limiter bends the loudness under the gain, so
/// the plain difference undershoots a loud target. ⚠ Also *Mix it for me*'s
/// (TASK-420): the master it lands is this one.
pub(crate) fn fit(
    spool: &Spool,
    rate: u32,
    mix: &LoudnessReport,
    target: f64,
    ceiling: f64,
) -> Result<f64, MasterError> {
    let measure = |gain: f64| -> Result<f64, MasterError> {
        let report = pass(spool, rate, gain, ceiling, &mut |_, _, _| Ok(()))?;
        Ok(f64::from(report.integrated))
    };
    let mut gain = target - f64::from(mix.integrated);
    let mut got = measure(gain)?;
    let mut last: Option<(f64, f64)> = None;
    for _ in 1..MAX_PASSES {
        let miss = target - got;
        if miss.abs() <= AIM_LU {
            break;
        }
        // ⚠ How much loudness a dB of gain buys here: a secant over the last two
        // passes, kept between a tenth and one (gain never buys more than itself).
        let slope = last
            .and_then(|(was_gain, was_got)| {
                let moved = gain - was_gain;
                (moved.abs() > 1e-6).then(|| ((got - was_got) / moved).clamp(0.1, 1.0))
            })
            .unwrap_or(1.0);
        last = Some((gain, got));
        // ⚠ Never more than 24 dB in one step: a near-silent mix must not leap.
        gain += (miss / slope).clamp(-24.0, 24.0);
        got = measure(gain)?;
    }
    Ok(gain)
}

/// What a pass hands each block to: left, right, and the two interleaved.
pub(crate) type Each<'a> = dyn FnMut(&[f32], &[f32], &[f32]) -> std::io::Result<()> + 'a;

/// ⛔ **One pass over the spool**: `gain_db`, then the true-peak limiter under
/// `ceiling`, its look-ahead taken back off the front and flushed through at
/// the end so the master is exactly as long as the mix; every block measured
/// and handed to `each` (left, right, interleaved). Answers the measurement.
pub(crate) fn pass(
    spool: &Spool,
    rate: u32,
    gain_db: f64,
    ceiling: f64,
    each: &mut Each<'_>,
) -> Result<LoudnessReport, MasterError> {
    let mut limiter = Limit::new(rate, ceiling)?;
    let latency = limiter.latency();
    let mut skip = latency;
    #[allow(clippy::cast_possible_truncation)]
    let gain = db_to_gain(gain_db as f32);
    let mut meter = PrintMeter::new(hz(rate));
    let mut out = Vec::new();
    // Each stretch limited, its look-ahead's share skipped, the rest measured
    // and handed on.
    let mut emit = |left: &mut [f32], right: &mut [f32]| -> std::io::Result<()> {
        limiter.process(left, right);
        let from = skip.min(left.len());
        skip -= from;
        let (l, r) = (&left[from..], &right[from..]);
        if l.is_empty() {
            return Ok(());
        }
        meter.push(l, r);
        out.clear();
        for (&a, &b) in l.iter().zip(r) {
            out.extend_from_slice(&[a, b]);
        }
        each(l, r, &out)
    };
    let (mut left, mut right) = (Vec::new(), Vec::new());
    spool.read_shared(&mut |block| {
        super::split(block, &mut left, &mut right);
        for sample in left.iter_mut().chain(right.iter_mut()) {
            *sample *= gain;
        }
        emit(&mut left, &mut right)
    })?;
    // ⚠ The look-ahead's last samples, flushed through with silence.
    left.clear();
    right.clear();
    left.resize(latency, 0.0);
    right.resize(latency, 0.0);
    emit(&mut left, &mut right)?;
    Ok(meter.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ Gemini's review (2026-12-01), B-23: a loudness that is not a number (audio that is not,
    /// or nothing to measure) passed `<= FLOOR_DB` as not silent, and every master took a gain
    /// that is not a number from it.
    #[test]
    fn a_loudness_that_is_not_a_number_is_nothing_to_master() {
        assert!(!audible(f32::NAN));
        assert!(!audible(f32::NEG_INFINITY));
        assert!(!audible(FLOOR_DB));
        assert!(audible(-14.0));
    }
    #[test]
    fn a_row_is_written_in_the_format_it_names() {
        let wav16 = MasterFormat {
            format: "wav".to_owned(),
            sample_rate: 44_100,
            depth: 16,
            dither: true,
        };
        assert_eq!(format_of(&wav16), (Format::Wav, Depth::Int16));
        let flac_float = MasterFormat {
            format: "flac".to_owned(),
            sample_rate: 48_000,
            depth: 32,
            dither: false,
        };
        // ⚠ FLAC is integer-only: float asked of it is written at 24 bits.
        assert_eq!(format_of(&flac_float), (Format::Flac, Depth::Int24));
        let unknown = MasterFormat {
            format: "tape".to_owned(),
            sample_rate: 48_000,
            depth: 20,
            dither: false,
        };
        assert_eq!(format_of(&unknown), (Format::Wav, Depth::Int24));
    }

    #[test]
    fn every_destination_in_the_table_names_its_file_its_sources_and_the_day() {
        let (rows, updated) = crate::loudness::table_and_date().expect("the table parses");
        assert_eq!(updated, "2026-11-04");
        let destinations: Vec<_> = rows.iter().filter(|row| row.master.is_some()).collect();
        assert!(
            destinations.len() >= 11,
            "{} destinations",
            destinations.len()
        );
        for row in destinations {
            let master = row.master.as_ref().expect("filtered");
            assert!(
                Format::ALL
                    .iter()
                    .any(|format| format.token() == master.format),
                "{}: {} is not a format the writer has",
                row.name,
                master.format
            );
            assert!(
                wavelyne_audio::device::PREFERRED_RATES.contains(&master.sample_rate),
                "{}: {} Hz",
                row.name,
                master.sample_rate
            );
            assert!(!row.sources.is_empty(), "{} names no source", row.name);
            assert!(
                row.sources
                    .iter()
                    .all(|source| source.starts_with("https://")),
                "{}: a source that is not a page",
                row.name
            );
            assert!(row.checked.is_some(), "{} has no date", row.name);
            assert!(
                row.true_peak.is_some_and(|tp| (-3.0..=-0.1).contains(&tp)),
                "{}: a ceiling the limiter cannot hold",
                row.name
            );
            assert!(!row.note.is_empty());
        }
        for id in [
            "spotify",
            "apple-music",
            "youtube",
            "amazon-music",
            "tidal",
            "deezer",
            "soundcloud",
            "cd",
            "club",
            "broadcast-ebu",
            "broadcast-atsc",
        ] {
            assert!(rows.iter().any(|row| row.id == id), "{id} is missing");
        }
        let cd = rows.iter().find(|row| row.id == "cd").expect("the CD row");
        let master = cd.master.as_ref().expect("a CD has a file");
        assert_eq!(
            (master.sample_rate, master.depth, master.format.as_str()),
            (44_100, 16, "wav"),
            "a CD is 16-bit 44.1 kHz PCM"
        );
    }
}
