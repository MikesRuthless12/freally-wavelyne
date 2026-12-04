//! ⛔⛔ ***MIX IT FOR ME*** — TASK-420 (PRD FR-128; Handscore's planned TASK-409, its FR-184).
//!
//! ▶ *"One key sets the whole mix and master for the ticked destinations, as one undoable
//! `Operation`."* Handscore's plan: *"each strip's level by its role, its EQ, compression and
//! sends … the master chain and the limiter for the first destination — as one undo step, every
//! setting then free to change; nothing on a strip the producer locked."*
//!
//! # ⛔ What it sets, in order, on a copy, so each step hears the last
//!
//! 1. **Every card's suggestion**, part by part, device by device in chain order — each device
//!    hearing the ones ahead of it as they will be ([`super::for_device`]'s rule, on the copy).
//! 2. **Each part's level by its role** ([`Role::level_lufs`]): the part rendered as the mix
//!    hears it before its fader, measured (BS.1770-5), its fader the difference. A group's fader
//!    goes to 0 dB, so a part lands where it was set.
//! 3. **The master, landed on the first ticked destination** (in the platform table's order): the
//!    whole mix rendered once to a spool on disk (across the cores, as the masters render it),
//!    then the same search the masters use
//!    (`finalcheck::masters::fit`, through the same `Wavelyne Limiter` at the row's ceiling) finds
//!    the gain; the limiter goes at the end of the master's chain at that gain (a cut is the
//!    master fader's, after it). ⚠ The masters export still lands every ticked row on its own
//!    (TASK-417); this is the mix as it plays.
//!
//! ⛔ **Nothing on a locked track** (TASK-393A's lock; Handscore's *"nothing on a strip the
//! producer locked"*), nothing on a muted one, no fader whose level is automated, no card that is
//! not heard (switched off, on its own or by its group). ⛔ A solo is the producer listening: the
//! master lands the whole mix, soloed or not (425.2).
//! ⛔ **One [`OpKind::MixItForMe`]** ([`gesture`]): one press of undo puts every level, every
//! card and the master back. ⛔ **The same mix, the same result**: every render is at
//! [`listen::RATE`], every rule deterministic.

use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_project::automation::AutomationTarget;
use wavelyne_project::groups::silenced_by_group;
use wavelyne_project::id::DeviceId;
use wavelyne_project::op::{Edit, OpKind, ProjectField, Target, TrackField, Value};
use wavelyne_project::ops::{self, Gesture};
use wavelyne_project::project::{Project, ProjectSettings};
use wavelyne_project::track::{Device, DeviceChain, DeviceKind, TrackKind};
use wavelyne_project::TrackId;
use wavelyne_studio::util::FLOOR_DB;

use crate::bounce::{BounceError, Plugins, Reading};
use crate::finalcheck::masters::{self, MasterError};
use crate::loudness::LoudnessTarget;

use super::listen::{self, Point, RATE};
use super::role::{is_a_part, Role};
use super::rules::{self, Job};
use super::{params_edit, rule_for, stock_of, SuggestError};

/// The limiter the master lands through: the roster's `Wavelyne Limiter`, as the masters use.
const LIMITER: &str = "limiter";

/// ⛔ **One part's level, as *Mix it for me* set it.**
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PartLevel {
    /// The track.
    pub track: TrackId,
    /// Its name.
    pub name: String,
    /// What it was heard as.
    pub role: Role,
    /// Its fader before, dB.
    pub from_db: f64,
    /// Its fader now, dB.
    pub to_db: f64,
}

/// ⛔⛔ **WHAT *MIX IT FOR ME* DID** — for the window to say, every figure measured.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct MixReport {
    /// The destination the master landed on: its platform table id.
    pub destination: String,
    /// Its name.
    pub name: String,
    /// Its loudness target, LUFS.
    pub target_lufs: f64,
    /// How close it has to land, LU.
    pub tolerance_lu: f64,
    /// Its ceiling, dBTP.
    pub ceiling_dbtp: f64,
    /// The master limiter's gain, dB.
    pub limiter_gain_db: f64,
    /// The master fader, dB.
    pub master_gain_db: f64,
    /// ⛔ The master as it will play, measured offline: integrated loudness, LUFS.
    pub integrated_lufs: f64,
    /// Its true peak, dBTP.
    pub true_peak_dbtp: f64,
    /// ⛔ Whether it lands: within the tolerance, under the ceiling.
    pub lands: bool,
    /// Each part's level.
    pub parts: Vec<PartLevel>,
    /// How many cards took their suggestion.
    pub cards: u32,
    /// The tracks left as they were: locked, or their fader automated.
    pub left_alone: Vec<String>,
    /// ⛔ Whether the master's Granular was turned off: it plays after the limiter, so a landing
    /// with it on would not land.
    pub granular_off: bool,
}

/// ⛔ **Everything *Mix it for me* will set** — the edits' afters, by id, and what it measured.
#[derive(Clone, Debug, PartialEq)]
pub struct MixPlan {
    /// Every card's controls, whole.
    pub devices: Vec<(TrackId, DeviceId, Vec<f64>)>,
    /// Every fader it moves.
    pub faders: Vec<(TrackId, f32)>,
    /// The master's chain, the limiter at its end.
    pub master_chain: DeviceChain,
    /// The master fader.
    pub master_gain: f32,
    /// What it did.
    pub report: MixReport,
}

/// ⛔ **Why *Mix it for me* could not**, in words.
#[derive(Debug, thiserror::Error)]
pub enum MixError {
    /// No destination ticked.
    #[error("tick a destination first: the master lands on the first one ticked")]
    NothingTicked,
    /// No part left to mix.
    #[error("there is no unlocked, unmuted part that plays to mix")]
    NothingToMix,
    /// The mix is silent.
    #[error("the mix is silent, so there is nothing to bring to a loudness")]
    Silent,
    /// A card or a render refused.
    #[error(transparent)]
    Suggest(#[from] SuggestError),
    /// The master's search refused.
    #[error("{0}")]
    Master(String),
}

impl From<BounceError> for MixError {
    fn from(error: BounceError) -> Self {
        Self::Suggest(SuggestError::Render(error))
    }
}

impl From<MasterError> for MixError {
    fn from(error: MasterError) -> Self {
        Self::Master(error.to_string())
    }
}

impl From<std::io::Error> for MixError {
    fn from(error: std::io::Error) -> Self {
        Self::Master(error.to_string())
    }
}

impl From<MixError> for String {
    fn from(error: MixError) -> Self {
        error.to_string()
    }
}

/// ⛔ **The destination the master lands on**: the first of the platform table's rows that is
/// ticked — the table's order, not the order they were ticked in, so the same ticks land the
/// same way.
#[must_use]
pub fn first_ticked<'a>(
    rows: &'a [LoudnessTarget],
    ticked: &[String],
) -> Option<&'a LoudnessTarget> {
    rows.iter()
        .find(|row| row.master.is_some() && ticked.contains(&row.id))
}

/// A gesture onto the copy; a copy that refuses its own step is a step not taken.
fn commit(working: &mut Project, edits: Vec<Edit>) {
    if !edits.is_empty() {
        let _ = working.commit((OpKind::MixItForMe, edits), 0);
    }
}

/// Whether a track's fader is automated (a level set there would be overruled).
fn fader_automated(track: &wavelyne_project::track::Track) -> bool {
    track
        .automation
        .iter()
        .any(|lane| lane.target == AutomationTarget::Volume && !lane.points.is_empty())
}

/// ⛔ **The limiter at the end of the master's chain** — made through the one door a stock device
/// is made by ([`crate::plugins::stock_device`]: its defaults, its slots and ⛔ its latency), its
/// ceiling and its gain set, its release the masters' 100 ms. `keep` is the id of the one a last
/// *Mix it for me* left there, so a second press moves it rather than adding another.
///
/// ⛔ 425.2 (G-R1): it was built by hand with `latency_samples: 0`, so the saved project carried a
/// delay that was not the device's (72 samples at its defaults) — the figure a placeholder of it
/// keeps when it cannot be built, and plugin-delay compensation's when it is not rendered.
fn limiter_device(ceiling: f64, gain: f64, keep: Option<DeviceId>) -> Option<Device> {
    let spec = wavelyne_dsp::registry::find(LIMITER)?;
    let mut device = crate::plugins::stock_device(LIMITER)?;
    for (id, value) in [("ceiling", ceiling), ("gain", gain), ("release", 100.0)] {
        let at = spec.params.iter().position(|param| param.id == id)?;
        *device.params.get_mut(at)? = spec.params[at].clamp(value);
    }
    if let Some(id) = keep {
        device.id = id;
    }
    Some(device)
}

/// The master's chain without a limiter a last *Mix it for me* left at its end, and that
/// limiter's id.
fn chain_before_limiter(chain: &DeviceChain) -> (DeviceChain, Option<DeviceId>) {
    let mut kept = chain.clone();
    let last = kept.devices.last().filter(
        |device| matches!(&device.kind, DeviceKind::Stock { type_id } if type_id == LIMITER),
    );
    let id = last.map(|device| device.id);
    if id.is_some() {
        kept.devices.pop();
    }
    (kept, id)
}

/// ⛔⛔ **THE PLAN** — every card, every level and the master landed on `row`, worked out on a
/// copy of `project` (never touched). `spool_at` is a file the whole mix is spooled to while
/// the master is landed (removed after); `progress` is told each step of how many.
///
/// # Errors
/// [`MixError`] — nothing to mix, a silent mix, a render or the spool refused.
#[allow(clippy::too_many_lines)]
pub fn plan(
    project: &Project,
    row: &LoudnessTarget,
    plugins: &mut dyn Plugins,
    spool_at: &Path,
    progress: &dyn Fn(u32, u32),
) -> Result<MixPlan, MixError> {
    // ⚠ Without the producer's history (425.2, G-R5): the plan is worked out on it and the copy
    // thrown away; nothing in it is ever undone.
    let mut working = project.without_history();
    let parts: Vec<TrackId> = project
        .tracks()
        .into_iter()
        .filter(|track| is_a_part(track.kind) && !track.locked && !track.muted)
        .map(|track| track.id)
        .collect();
    if parts.is_empty() {
        return Err(MixError::NothingToMix);
    }
    let mut left_alone: Vec<String> = project
        .tracks()
        .into_iter()
        .filter(|track| track.locked)
        .map(|track| track.name.clone())
        .collect();
    let cards_ahead: usize = parts
        .iter()
        .filter_map(|id| project.track(*id))
        .map(|track| track.chain.devices.len())
        .sum();
    let steps = u32::try_from(cards_ahead + parts.len() + 1).unwrap_or(u32::MAX);
    let mut step = 0u32;
    let mut tick = || {
        step = step.saturating_add(1);
        progress(step, steps);
    };

    // 1. Every card's suggestion, each device hearing the ones ahead of it as they will be.
    let mut devices = Vec::new();
    let mut cards = 0u32;
    for &part in &parts {
        let ids: Vec<DeviceId> = working
            .track(part)
            .map(|track| track.chain.devices.iter().map(|device| device.id).collect())
            .unwrap_or_default();
        for device in ids {
            tick();
            let Some(track) = working.track(part) else {
                continue;
            };
            let Some(held) = track.chain.devices.iter().find(|each| each.id == device) else {
                continue;
            };
            // ⛔ A card that is not heard is left as it is: switched off on its own, or ⛔ by its
            // group (425.2, G-R4: `silenced_by_group`, the one answer the mixer, the rack and the
            // bounce share — a card in a group switched off took a suggestion and was counted).
            if !held.enabled || silenced_by_group(track, held) {
                continue;
            }
            let Ok((type_id, spec, values)) = stock_of(held) else {
                continue;
            };
            // ⚠ A matter of taste never moves a control, heard or not: nothing to render.
            if rules::job_of(type_id, spec) == Job::Taste {
                continue;
            }
            let Some(heard) = listen::listen(
                &working,
                part,
                Point::Before(device),
                plugins,
                crate::exporting::silent(),
            )?
            else {
                continue;
            };
            let outcome = rule_for(&working, track, type_id, spec, &values, &heard, plugins)?;
            if outcome.to.is_empty() {
                continue;
            }
            let edit = params_edit(part, device, spec, values, outcome.to);
            if let Value::Params(values) = &edit.after {
                devices.push((part, device, values.clone()));
            }
            commit(&mut working, vec![edit]);
            cards += 1;
        }
    }

    // 2. Each part's level by its role.
    let mut faders = Vec::new();
    let mut levels = Vec::new();
    for &part in &parts {
        tick();
        let Some(track) = working.track(part) else {
            continue;
        };
        if fader_automated(track) {
            left_alone.push(track.name.clone());
            continue;
        }
        let Some(report) = listen::loudness(&working, part, Point::Part, plugins)? else {
            continue;
        };
        // ⚠ Silence, as the masters test it: an integrated loudness is over BS.1770's −70 LUFS
        // gate, or the floor.
        if report.integrated <= FLOOR_DB {
            continue;
        }
        let measured = f64::from(report.integrated);
        let role = Role::of(track);
        #[allow(clippy::cast_possible_truncation)]
        let to = (((role.level_lufs() - measured).clamp(-40.0, 12.0) * 10.0).round() / 10.0) as f32;
        faders.push((part, to));
        levels.push(PartLevel {
            track: part,
            name: track.name.clone(),
            role,
            from_db: f64::from(track.gain_db),
            to_db: f64::from(to),
        });
        commit(&mut working, ops::set_track_gain(part, to).1);
    }
    if levels.is_empty() {
        return Err(MixError::Silent);
    }
    // A group's fader to 0 dB, so a part lands where it was set.
    let groups: Vec<(TrackId, f32)> = working
        .tracks()
        .into_iter()
        .filter(|track| track.kind == TrackKind::Group && !track.locked)
        .filter(|track| track.gain_db.abs() > f32::EPSILON && !fader_automated(track))
        .map(|track| (track.id, 0.0))
        .collect();
    for &(group, gain) in &groups {
        commit(&mut working, ops::set_track_gain(group, gain).1);
    }
    faders.extend(groups);

    // 3. The master, landed on the row.
    tick();
    // ⛔ A solo is the producer listening, never the mix (425.2, G-R2): every part above was
    // levelled soloed or not, so the master lands the WHOLE mix — the copy heard with nothing
    // soloed. ▶ It landed the soloed part alone and said it landed; unsoloed, the mix missed.
    let solos: Vec<Edit> = working
        .tracks()
        .into_iter()
        .filter(|track| track.soloed)
        .flat_map(|track| ops::set_track_flag(track.id, TrackField::Soloed, false).1)
        .collect();
    commit(&mut working, solos);
    let (before_limiter, keep) = chain_before_limiter(working.master_chain());
    let granular_off = working.master_granular() > 0.0;
    // ⛔ TASK-869: a master whose effects are held off would not play the limiter
    // this is about to set, so the landing brings them back on.
    let held_off = working.settings().master_effects_off;
    let mut master_edits = ops::set_master_chain(before_limiter.clone()).1;
    master_edits.extend(ops::set_master_gain(0.0).1);
    if granular_off {
        master_edits.extend(ops::set_master_granular(0.0).1);
    }
    if held_off {
        master_edits.extend(ops::set_settings(effects_playing(working.settings())).1);
    }
    commit(&mut working, master_edits);
    let ceiling = row.ceiling_dbtp();
    let tolerance = row.tolerance_lu();
    let (mixer, projection) = listen::wired(&working);
    // ⛔ TASK-424's road, as the masters take it: the whole mix across the cores, on a pool of its
    // own — the same bits as one thread (`bounce::render_streaming_on`). Its workers go with it.
    let pool = std::sync::Arc::new(wavelyne_audio::pool::RenderPool::new(
        wavelyne_audio::pool::RenderPool::default_workers(),
    ));
    // ⛔ The masters' own step 1: the mix onto a spool on disk, measured as it goes.
    let (mut spool, mix) = masters::mix_onto_spool(spool_at, RATE, &mut |sink| {
        crate::bounce::render_streaming_on(
            &pool,
            &working,
            &mixer,
            &projection,
            RATE,
            None,
            Reading::Audible,
            0,
            plugins,
            crate::exporting::silent(),
            sink,
        )
    })
    // ⚠ A refused render or disk said as *Mix it for me* has always said them, not as a master.
    .map_err(|error| match error {
        MasterError::Bounce(error) => MixError::from(error),
        MasterError::Io(error) => MixError::from(error),
        other => MixError::from(other),
    })?;
    if mix.integrated <= FLOOR_DB {
        return Err(MixError::Silent);
    }
    spool.seal()?;
    let found = masters::fit(&spool, RATE, &mix, row.lufs, ceiling)?;
    let (limiter_gain, master_gain, landed) = if found >= 0.0 {
        let gain = ((found.min(24.0)) * 100.0).round() / 100.0;
        let landed = masters::pass(&spool, RATE, gain, ceiling, &mut |_, _, _| Ok(()))?;
        (
            gain,
            0.0,
            (f64::from(landed.integrated), f64::from(landed.true_peak_db)),
        )
    } else {
        // ⚠ The limiter cannot cut: it holds the ceiling at no gain, and the master fader after
        // it takes the rest down — loudness and peak together.
        let at_zero = masters::pass(&spool, RATE, 0.0, ceiling, &mut |_, _, _| Ok(()))?;
        let fader = ((row.lufs - f64::from(at_zero.integrated)).max(-40.0) * 100.0).round() / 100.0;
        (
            0.0,
            fader,
            (
                f64::from(at_zero.integrated) + fader,
                f64::from(at_zero.true_peak_db) + fader,
            ),
        )
    };
    drop(spool);
    let mut master_chain = before_limiter;
    master_chain
        .devices
        .extend(limiter_device(ceiling, limiter_gain, keep));
    #[allow(clippy::cast_possible_truncation)]
    let master_gain_f32 = master_gain as f32;
    Ok(MixPlan {
        devices,
        faders,
        master_chain,
        master_gain: master_gain_f32,
        report: MixReport {
            destination: row.id.clone(),
            name: row.name.clone(),
            target_lufs: row.lufs,
            tolerance_lu: tolerance,
            ceiling_dbtp: ceiling,
            limiter_gain_db: limiter_gain,
            master_gain_db: master_gain,
            integrated_lufs: (landed.0 * 100.0).round() / 100.0,
            true_peak_dbtp: (landed.1 * 100.0).round() / 100.0,
            lands: (landed.0 - row.lufs).abs() <= tolerance && landed.1 <= ceiling + 1e-6,
            parts: levels,
            cards,
            left_alone,
            granular_off,
        },
    })
}

/// The project's settings with the master's effects playing (TASK-869).
fn effects_playing(settings: &ProjectSettings) -> ProjectSettings {
    ProjectSettings {
        master_effects_off: false,
        ..settings.clone()
    }
}

/// ⛔⛔ **THE ONE OPERATION** — every card, every fader and the master of `plan`, against the
/// project as it is now (a track or a device gone since is left out, never an edit that lands
/// nowhere). One [`OpKind::MixItForMe`]: one press of undo puts the whole mix back.
#[must_use]
pub fn gesture(project: &Project, plan: &MixPlan) -> Gesture {
    let mut edits = Vec::new();
    for (track, device, values) in &plan.devices {
        let present = project
            .track(*track)
            .is_some_and(|held| held.chain.devices.iter().any(|each| each.id == *device));
        if present {
            edits.push(ops::edit(
                Target::DeviceParams {
                    track: *track,
                    device: *device,
                },
                Value::Params(values.clone()),
            ));
        }
    }
    for &(track, gain) in &plan.faders {
        if project.track(track).is_some() {
            edits.push(ops::edit(
                Target::TrackField {
                    id: track,
                    field: TrackField::GainDb,
                },
                Value::Real(f64::from(gain)),
            ));
        }
    }
    if plan.report.granular_off {
        edits.push(ops::edit(
            Target::ProjectField {
                field: ProjectField::MasterGranular,
            },
            Value::Real(0.0),
        ));
    }
    // ⛔ TASK-869: with the master's effects held off the limiter set below would
    // not be heard, and the mix would not land where the report says it does.
    if project.settings().master_effects_off {
        edits.extend(ops::set_settings(effects_playing(project.settings())).1);
    }
    edits.push(ops::edit(
        Target::ProjectField {
            field: ProjectField::MasterChain,
        },
        Value::Chain(Box::new(plan.master_chain.clone())),
    ));
    edits.push(ops::edit(
        Target::ProjectField {
            field: ProjectField::MasterGainDb,
        },
        Value::Real(f64::from(plan.master_gain)),
    ));
    (OpKind::MixItForMe, edits)
}

/// ⛔ **A plan's settings without its ids** — what the same mix must give again, every time.
#[derive(Clone, Debug, PartialEq)]
pub struct MixSettings {
    /// Every card's controls, in the plan's order.
    pub devices: Vec<Vec<f64>>,
    /// Every fader, in the plan's order.
    pub faders: Vec<f32>,
    /// The master chain's devices' controls.
    pub master_chain: Vec<Vec<f64>>,
    /// The master fader.
    pub master_gain: f32,
}

/// ⛔ **The plan's settings without its ids** — what the same mix must give again, every time.
#[must_use]
pub fn settings_of(plan: &MixPlan) -> MixSettings {
    MixSettings {
        devices: plan
            .devices
            .iter()
            .map(|(_, _, values)| values.clone())
            .collect(),
        faders: plan.faders.iter().map(|(_, gain)| *gain).collect(),
        master_chain: plan
            .master_chain
            .devices
            .iter()
            .map(|device| device.params.clone())
            .collect(),
        master_gain: plan.master_gain,
    }
}
