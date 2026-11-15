//! ⛔⛔ **WAVELYNE PITCH DELAY'S, LO-FI'S AND STUTTER'S FACES — THEIR HALF HERE** (Phase M13,
//! TASK-654).
//!
//! - [`stutter_grid`]: Wavelyne Stutter's bank as its face draws it — each pattern's lanes as the
//!   steps they cover and the steps their blocks start on, each lane's mixer and the per-step
//!   locks, read as the device reads its block (`wavelyne_dsp::devices::stutter_face`);
//! - [`stutter_edit`]: one of the editor's moves on that block — a step toggled, a lane filled or
//!   cleared, a pattern cleared, copied, randomised or mutated, a lane's mixer set, a step locked
//!   or let go;
//! - [`lo_fi_modules`] and [`lo_fi_edit`]: Wavelyne Lo-Fi's module order and locks, and a module
//!   moved or locked (`wavelyne_dsp::devices::lo_fi_face`); [`hold_locked_modules`], what a
//!   factory preset leaves alone on a Lo-Fi;
//! - [`pitch_delay_morph`] and [`pitch_delay_edit`]: Wavelyne Pitch Delay's morph corners and
//!   drawn shapes, and a control set at a corner or given to a shape
//!   (`wavelyne_dsp::devices::pitch_delay_face`);
//! - the faces' test fixture: the three devices' controls at their defaults, as the page receives
//!   them, and where each of their readings sits.
//!
//! ⛔⛔ **Every move: one edit, one undo step**, worked out from the block the device holds when
//! it lands (never a block the face built before an undo), and nothing at all when the move
//! changes nothing ([`edit_block`]).
//!
//! ⛔ Every value a face draws here is a panel control ([`PanelParam`]): its readout is the DSP's
//! own formatter's, and its knob turns through the same taper as every other.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_dsp::devices::lo_fi_face;
use wavelyne_dsp::devices::pitch_delay_face;
use wavelyne_dsp::devices::stutter_face::{self, Edit, Grid};
use wavelyne_dsp::registry;
use wavelyne_project::id::DeviceId;
use wavelyne_project::op::OpKind;
use wavelyne_project::ops::Gesture;
use wavelyne_project::track::{Device, Track};

use crate::panel::{panel_param, PanelParam};
use crate::plugins::{device_in, is_stock};

/// Wavelyne Stutter's `type_id`.
pub const STUTTER: &str = "stutter";

/// Wavelyne Lo-Fi's `type_id`.
pub const LO_FI: &str = "lo_fi";

/// Wavelyne Pitch Delay's `type_id`.
pub const PITCH_DELAY: &str = "pitch_delay";

/// The sentence for a device that is not Wavelyne Stutter.
const NOT_A_STUTTER: &str = "that device is not Wavelyne Stutter";

/// The sentence for a device that is not Wavelyne Lo-Fi.
const NOT_A_LO_FI: &str = "that device is not Wavelyne Lo-Fi";

/// The sentence for a device that is not Wavelyne Pitch Delay.
const NOT_A_PITCH_DELAY: &str = "that device is not Wavelyne Pitch Delay";

/// The sentence for a control neither a corner nor a shape may move.
const NOT_MOVABLE: &str = "the morph and the shapes cannot move that control";

/// The sentence for a ninth control given to a shape.
const SHAPE_FULL: &str = "a shape moves at most eight controls";

/// ⛔ **One pattern of the bank**: each lane's steps as bits (bit `n` is step `n`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct StutterPatternView {
    /// The steps each lane covers, nineteen lanes in their own numbering.
    pub on: Vec<u32>,
    /// The steps each lane's blocks start on.
    pub start: Vec<u32>,
}

/// ⛔ **One per-step lock, as the face draws it**: on this pattern's lane, the block starting on
/// `step` holds its lane's `slot`-th control at the value `control` carries.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct StutterLockView {
    /// Which pattern.
    pub pattern: u8,
    /// Which lane.
    pub lane: u8,
    /// The step its block starts on.
    pub step: u8,
    /// Which of the lane's controls.
    pub slot: u8,
    /// ⚠ A preset's moving lock (a ramp, an envelope, an LFO): `control` carries its first value,
    /// and a turn from the face holds it at one.
    pub moving: bool,
    /// The control it holds, at the value it holds it at.
    pub control: PanelParam,
}

/// ⛔⛔ **Wavelyne Stutter's bank, as its face draws it.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct StutterGridView {
    /// The twelve patterns.
    pub patterns: Vec<StutterPatternView>,
    /// The lanes' processing order, a permutation of their numbers.
    pub order: Vec<u8>,
    /// ⛔ Each lane's mixer: its seven as panel controls, in `stutter_face::mixer`'s order —
    /// Filter, Frequency, Resonance, Mix, Pan, Level, Timing.
    pub mixers: Vec<Vec<PanelParam>>,
    /// ⛔ The per-step locks the device plays, one per block at most.
    pub locks: Vec<StutterLockView>,
}

/// ⛔ **One of the editor's moves, as the page sends it.** ⚠ A number past its range is no move.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, TS)]
#[serde(tag = "do", rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum StutterEdit {
    /// A one-step block painted on an empty step, or the block under a covered one erased.
    Toggle {
        /// Which pattern, `0 .. 12`.
        pattern: u8,
        /// Which lane, `0 .. 19`.
        lane: u8,
        /// Which step, `0 .. 32`.
        step: u8,
    },
    /// One lane of a pattern emptied.
    Clear {
        /// Which pattern.
        pattern: u8,
        /// Which lane.
        lane: u8,
    },
    /// One lane filled with one-step blocks every `every` steps (1, 2, 4 or 8).
    Fill {
        /// Which pattern.
        pattern: u8,
        /// Which lane.
        lane: u8,
        /// How far apart.
        every: u8,
    },
    /// Every lane of a pattern emptied.
    ClearPattern {
        /// Which pattern.
        pattern: u8,
    },
    /// A pattern copied over another.
    Copy {
        /// The pattern copied.
        from: u8,
        /// The pattern it lands on.
        to: u8,
    },
    /// A pattern drawn again at random, `strength` lanes (1 to 3) at once.
    Randomise {
        /// Which pattern.
        pattern: u8,
        /// How many lanes, 1 to 3.
        strength: u8,
    },
    /// A pattern's blocks each nudged a step either way, or left — their locks with them.
    Mutate {
        /// Which pattern.
        pattern: u8,
    },
    /// ⛔ One of a lane's mixer's seven set, in its own units (its panel control's).
    Mixer {
        /// Which lane.
        lane: u8,
        /// Which of the seven, in `stutter_face::mixer`'s order.
        field: u8,
        /// Its new value.
        value: f64,
    },
    /// ⛔ The block under a step held at a value of one of its lane's controls (its own units).
    /// ⚠ No move where no block covers the step.
    Lock {
        /// Which pattern.
        pattern: u8,
        /// Which lane.
        lane: u8,
        /// Which step.
        step: u8,
        /// Which of the lane's controls.
        slot: u8,
        /// The value it holds.
        value: f64,
    },
    /// ⛔ The lock on the block under a step let go.
    Unlock {
        /// Which pattern.
        pattern: u8,
        /// Which lane.
        lane: u8,
        /// Which step.
        step: u8,
    },
}

impl From<StutterEdit> for Edit {
    fn from(edit: StutterEdit) -> Self {
        let at = usize::from;
        match edit {
            StutterEdit::Toggle {
                pattern,
                lane,
                step,
            } => Self::Toggle {
                pattern: at(pattern),
                lane: at(lane),
                step: at(step),
            },
            StutterEdit::Clear { pattern, lane } => Self::Clear {
                pattern: at(pattern),
                lane: at(lane),
            },
            StutterEdit::Fill {
                pattern,
                lane,
                every,
            } => Self::Fill {
                pattern: at(pattern),
                lane: at(lane),
                every: at(every),
            },
            StutterEdit::ClearPattern { pattern } => Self::ClearPattern {
                pattern: at(pattern),
            },
            StutterEdit::Copy { from, to } => Self::Copy {
                from: at(from),
                to: at(to),
            },
            StutterEdit::Randomise { pattern, strength } => Self::Randomise {
                pattern: at(pattern),
                strength: at(strength),
            },
            StutterEdit::Mutate { pattern } => Self::Mutate {
                pattern: at(pattern),
            },
            StutterEdit::Mixer { lane, field, value } => Self::Mixer {
                lane: at(lane),
                field: at(field),
                value,
            },
            StutterEdit::Lock {
                pattern,
                lane,
                step,
                slot,
                value,
            } => Self::Lock {
                pattern: at(pattern),
                lane: at(lane),
                step: at(step),
                slot: at(slot),
                value,
            },
            StutterEdit::Unlock {
                pattern,
                lane,
                step,
            } => Self::Unlock {
                pattern: at(pattern),
                lane: at(lane),
                step: at(step),
            },
        }
    }
}

/// A small number the page reads, from one of the DSP's (never past `u8`: lanes, steps, slots).
fn small(value: usize) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}

/// The page's view of the bank.
fn view_of(grid: &Grid) -> StutterGridView {
    let spec = registry::find(STUTTER);
    StutterGridView {
        patterns: grid
            .on
            .iter()
            .zip(&grid.start)
            .map(|(on, start)| StutterPatternView {
                on: on.to_vec(),
                start: start.to_vec(),
            })
            .collect(),
        order: grid.order.to_vec(),
        mixers: grid
            .mixers
            .iter()
            .map(|values| {
                stutter_face::MIXER
                    .iter()
                    .zip(values)
                    .map(|(control, value)| panel_param(control, *value))
                    .collect()
            })
            .collect(),
        locks: grid
            .locks
            .iter()
            .filter_map(|lock| {
                let control = spec?.params.get(lock.control)?;
                Some(StutterLockView {
                    pattern: small(lock.pattern),
                    lane: small(lock.lane),
                    step: small(lock.step),
                    slot: small(lock.slot),
                    moving: lock.moving,
                    control: panel_param(control, lock.value),
                })
            })
            .collect(),
    }
}

/// ⛔ **The bank `device` holds**, or `None` for a device that is not Wavelyne Stutter. ⚠ A block
/// it cannot read is the defaults, exactly as the device plays it.
#[must_use]
pub fn stutter_grid(device: &Device) -> Option<StutterGridView> {
    is_stock(device, STUTTER).then(|| view_of(&stutter_face::grid(&device.state)))
}

/// ⛔⛔ **ONE MOVE ON A DEVICE'S OWN BLOCK, ONE UNDO STEP** — `next` worked out from the block the
/// device holds now, so a move made after an undo (or a peer's edit) lands on what is there.
/// `None` when the move changes nothing (`same`): no undo step for nothing. Synced in a room as
/// any edit, by the session's commit.
fn edit_block(
    track: &Track,
    device: DeviceId,
    type_id: &str,
    refusal: &str,
    next: impl FnOnce(&[u8]) -> Result<Vec<u8>, String>,
    same: fn(&[u8], &[u8]) -> bool,
) -> Result<Option<Gesture>, String> {
    let found = device_in(track, device)?;
    if !is_stock(found, type_id) {
        return Err(refusal.to_owned());
    }
    let next = next(&found.state)?;
    if same(&next, &found.state) {
        return Ok(None);
    }
    let change = wavelyne_project::chain::set_device_state(track, device, next)
        .ok_or_else(|| "that block is too large".to_owned())?;
    Ok(Some((OpKind::EditDeviceParam, vec![change])))
}

/// ⛔⛔ **ONE OF THE EDITOR'S MOVES, ONE UNDO STEP** ([`edit_block`]). `None` when the move
/// changes nothing (an empty lane cleared, a pattern copied onto itself, a lock on an empty step).
///
/// # Errors
/// A sentence the face can show: the device has gone, is not Wavelyne Stutter, or the block
/// would be too large.
pub fn stutter_edit(
    track: &Track,
    device: DeviceId,
    edit: StutterEdit,
) -> Result<Option<Gesture>, String> {
    edit_block(
        track,
        device,
        STUTTER,
        NOT_A_STUTTER,
        |state| Ok(stutter_face::edit(state, edit.into())),
        stutter_face::same,
    )
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ Wavelyne Lo-Fi: the module order and the locks
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **Wavelyne Lo-Fi's module order and locks, as its face draws them.** ⚠ The face's
/// numbering throughout: 0 Surface, 1 Drift, 2 Grit, 3 Crush, 4 Ambience, 5 Loss.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LoFiModulesView {
    /// The five movable modules in the order they run (Surface goes before them all or after the
    /// finish, by its Noise Routing control).
    pub order: Vec<u8>,
    /// Whether each of the six is locked against a preset load.
    pub locked: Vec<bool>,
}

/// ⛔ **One of the Lo-Fi face's moves, as the page sends it.** ⚠ A number past its range is no
/// move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "do", rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum LoFiEdit {
    /// A movable module (1 Drift … 5 Loss) put at a place among the five (0 runs first).
    Move {
        /// Which module.
        module: u8,
        /// Where among the five.
        place: u8,
    },
    /// A module (0 Surface … 5 Loss) locked against a preset load, or let go.
    Lock {
        /// Which module.
        module: u8,
        /// Locked or not — the value the press showed.
        locked: bool,
    },
}

impl From<LoFiEdit> for lo_fi_face::Edit {
    fn from(edit: LoFiEdit) -> Self {
        match edit {
            LoFiEdit::Move { module, place } => Self::Move {
                module: usize::from(module),
                place: usize::from(place),
            },
            LoFiEdit::Lock { module, locked } => Self::Lock {
                module: usize::from(module),
                locked,
            },
        }
    }
}

/// ⛔ **The order and locks `device` holds**, or `None` for a device that is not Wavelyne Lo-Fi.
#[must_use]
pub fn lo_fi_modules(device: &Device) -> Option<LoFiModulesView> {
    is_stock(device, LO_FI).then(|| {
        let read = lo_fi_face::modules(&device.state);
        LoFiModulesView {
            order: read.order.iter().map(|module| small(*module)).collect(),
            locked: read.locked.to_vec(),
        }
    })
}

/// ⛔⛔ **A module moved or locked on Lo-Fi's face — one undo step** ([`edit_block`]); `None` when
/// nothing changes.
///
/// # Errors
/// A sentence the face can show: the device has gone, is not Wavelyne Lo-Fi, or the block would
/// be too large.
pub fn lo_fi_edit(
    track: &Track,
    device: DeviceId,
    edit: LoFiEdit,
) -> Result<Option<Gesture>, String> {
    edit_block(
        track,
        device,
        LO_FI,
        NOT_A_LO_FI,
        |state| Ok(lo_fi_face::edit(state, edit.into())),
        lo_fi_face::same,
    )
}

/// ⛔⛔ **What a factory preset leaves alone on an Wavelyne Lo-Fi: its locked modules' controls**
/// (`factory::apply_preset`) — a lock is a promise about loading, so it is kept where loading
/// happens. ⚠ Every other device: nothing.
pub(crate) fn hold_locked_modules(device: &Device, values: &mut [f64]) {
    if !is_stock(device, LO_FI) {
        return;
    }
    let Some(spec) = registry::find(LO_FI) else {
        return;
    };
    // ⚠ A control never written reads its default, as the panel and the rack read it.
    let mut current = spec.defaults();
    for (slot, held) in current.iter_mut().zip(&device.params) {
        *slot = *held;
    }
    lo_fi_face::hold_locked(&device.state, &current, values);
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ Wavelyne Pitch Delay: the morph's corners and the shapes' targets
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **A control a drawn shape moves**, and how far.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PitchTargetView {
    /// The control's id.
    pub control: String,
    /// Its depth, as a panel control (percent of the control's range, either way).
    pub depth: PanelParam,
}

/// ⛔ **One drawn shape, as the face draws it.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PitchShapeView {
    /// Which of the forms its points are, or `None` for one drawn some other way (or not yet).
    pub form: Option<u8>,
    /// Whether it has points at all.
    pub drawn: bool,
    /// The controls it moves.
    pub targets: Vec<PitchTargetView>,
}

/// ⛔⛔ **Wavelyne Pitch Delay's morph corners and drawn shapes, as its face draws them.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PitchMorphView {
    /// Each corner's controls, as panel controls at the values the corner holds — corners
    /// (0, 0), (1, 0), (0, 1) and (1, 1) of Morph X and Y.
    pub corners: Vec<Vec<PanelParam>>,
    /// The two shapes.
    pub shapes: Vec<PitchShapeView>,
    /// The ids of the controls a corner or a shape may move, in the device's own order.
    pub movable: Vec<String>,
    /// The forms a shape may take, as a selector (its choices; the value is no shape's).
    pub forms: PanelParam,
    /// The most controls one shape moves.
    pub max_targets: u8,
}

/// ⛔ **One of the Pitch Delay face's moves, as the page sends it**, each control by its id.
#[derive(Clone, Debug, PartialEq, Deserialize, TS)]
#[serde(tag = "do", rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum PitchDelayEdit {
    /// A control held at a value (its own units) at a corner.
    Corner {
        /// Which corner, `0 .. 4`.
        corner: u8,
        /// Which control, by id.
        control: String,
        /// The value.
        value: f64,
    },
    /// A control taken off a corner.
    Uncorner {
        /// Which corner.
        corner: u8,
        /// Which control.
        control: String,
    },
    /// Every control taken off a corner.
    ClearCorner {
        /// Which corner.
        corner: u8,
    },
    /// A control moved by a shape at a depth, percent of its range either way.
    Target {
        /// Which shape, `0 .. 2`.
        shape: u8,
        /// Which control.
        control: String,
        /// How far.
        depth: f64,
    },
    /// A control taken from a shape.
    Untarget {
        /// Which shape.
        shape: u8,
        /// Which control.
        control: String,
    },
    /// A shape drawn as one of the forms.
    Form {
        /// Which shape.
        shape: u8,
        /// Which form.
        form: u8,
    },
}

/// The device's index of control `id`, if a corner or a shape may move it.
fn movable_index(id: &str) -> Result<usize, String> {
    registry::find(PITCH_DELAY)
        .and_then(|spec| spec.index_of(id))
        .filter(|index| pitch_delay_face::movable_controls().contains(index))
        .ok_or_else(|| NOT_MOVABLE.to_owned())
}

impl PitchDelayEdit {
    /// The DSP's move, or why there is none.
    fn read(&self) -> Result<pitch_delay_face::Edit, String> {
        use pitch_delay_face::Edit as Dsp;
        let at = usize::from;
        Ok(match self {
            Self::Corner {
                corner,
                control,
                value,
            } => Dsp::Corner {
                corner: at(*corner),
                control: movable_index(control)?,
                value: *value,
            },
            Self::Uncorner { corner, control } => Dsp::Uncorner {
                corner: at(*corner),
                control: movable_index(control)?,
            },
            Self::ClearCorner { corner } => Dsp::ClearCorner {
                corner: at(*corner),
            },
            Self::Target {
                shape,
                control,
                depth,
            } => Dsp::Target {
                shape: at(*shape),
                control: movable_index(control)?,
                depth: *depth,
            },
            Self::Untarget { shape, control } => Dsp::Untarget {
                shape: at(*shape),
                control: movable_index(control)?,
            },
            Self::Form { shape, form } => Dsp::Form {
                shape: at(*shape),
                form: at(*form),
            },
        })
    }
}

/// ⛔ **The morph and the shapes `device` holds**, or `None` for a device that is not Wavelyne
/// Pitch Delay.
#[must_use]
pub fn pitch_delay_morph(device: &Device) -> Option<PitchMorphView> {
    if !is_stock(device, PITCH_DELAY) {
        return None;
    }
    let spec = registry::find(PITCH_DELAY)?;
    let read = pitch_delay_face::morph(&device.state);
    let control = |index: usize, value: f64| spec.params.get(index).map(|p| panel_param(p, value));
    let id = |index: usize| spec.params.get(index).map(|param| param.id.to_owned());
    Some(PitchMorphView {
        corners: read
            .corners
            .iter()
            .map(|held| {
                held.iter()
                    .filter_map(|(index, value)| control(*index, *value))
                    .collect()
            })
            .collect(),
        shapes: read
            .shapes
            .iter()
            .map(|shape| PitchShapeView {
                form: shape.form.map(small),
                drawn: shape.drawn,
                targets: shape
                    .targets
                    .iter()
                    .filter_map(|(index, depth)| {
                        Some(PitchTargetView {
                            control: id(*index)?,
                            depth: panel_param(&pitch_delay_face::DEPTH, *depth),
                        })
                    })
                    .collect(),
            })
            .collect(),
        movable: pitch_delay_face::movable_controls()
            .into_iter()
            .filter_map(id)
            .collect(),
        forms: panel_param(&pitch_delay_face::FORMS, 0.0),
        max_targets: small(pitch_delay_face::MAX_TARGETS),
    })
}

/// ⛔⛔ **A control set at a corner or given to a shape on Pitch Delay's face — one undo step**
/// ([`edit_block`]); `None` when nothing changes.
///
/// # Errors
/// A sentence the face can show: the device has gone or is not Wavelyne Pitch Delay, the control
/// is one the morph and the shapes cannot move, a shape already moves eight, or the block would
/// be too large.
pub fn pitch_delay_edit(
    track: &Track,
    device: DeviceId,
    edit: &PitchDelayEdit,
) -> Result<Option<Gesture>, String> {
    let dsp = edit.read()?;
    edit_block(
        track,
        device,
        PITCH_DELAY,
        NOT_A_PITCH_DELAY,
        |state| {
            if let pitch_delay_face::Edit::Target { shape, control, .. } = dsp {
                let held = pitch_delay_face::morph(state);
                if let Some(targets) = held.shapes.get(shape).map(|each| &each.targets) {
                    let new = !targets.iter().any(|(index, _)| *index == control);
                    if new && targets.len() >= pitch_delay_face::MAX_TARGETS {
                        return Err(SHAPE_FULL.to_owned());
                    }
                }
            }
            Ok(pitch_delay_face::edit(state, dsp))
        },
        pitch_delay_face::same,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    use wavelyne_dsp::devices::stutter_face::reading;
    use wavelyne_project::track::{DeviceChain, TrackKind};

    use crate::plugins::stock_device;

    /// A track holding one `type_id`, and its id.
    fn on_a_track(type_id: &str) -> (Track, DeviceId) {
        let mut track = Track::new(TrackKind::Audio, "Glitch");
        let device = stock_device(type_id).expect("on the roster");
        let id = device.id;
        track.chain = DeviceChain {
            devices: vec![device],
        };
        (track, id)
    }

    /// The track with `gesture` applied to its stutter's block.
    fn landed(track: &mut Track, device: DeviceId, gesture: &Gesture) {
        use wavelyne_project::op::Value;
        for edit in &gesture.1 {
            if let Value::State(state) = &edit.after {
                if let Some(found) = track.chain.devices.iter_mut().find(|d| d.id == device) {
                    found.state.clone_from(state);
                }
            }
        }
    }

    /// ⛔ A fresh Stutter's bank is empty and its lanes in their own order; a device that is not
    /// one has no bank.
    #[test]
    fn a_fresh_bank_is_empty_and_another_device_has_none() {
        let (track, _) = on_a_track(STUTTER);
        let grid = stutter_grid(&track.chain.devices[0]).expect("a stutter");
        assert_eq!(grid.patterns.len(), 12);
        assert!(grid
            .patterns
            .iter()
            .all(|p| p.on.len() == 19 && p.on.iter().all(|m| *m == 0)));
        assert_eq!(grid.order, (0..19).collect::<Vec<u8>>());
        let (other, _) = on_a_track("lo_fi");
        assert!(stutter_grid(&other.chain.devices[0]).is_none());
    }

    /// ⛔⛔ A toggle is one undo step that paints the step the face named, and a move that changes
    /// nothing is no step at all.
    #[test]
    fn a_toggle_is_one_step_and_a_move_that_changes_nothing_is_none() {
        let (mut track, id) = on_a_track(STUTTER);
        let toggle = StutterEdit::Toggle {
            pattern: 0,
            lane: 3,
            step: 5,
        };
        let gesture = stutter_edit(&track, id, toggle)
            .expect("allowed")
            .expect("a change");
        assert_eq!(gesture.0, OpKind::EditDeviceParam);
        assert_eq!(gesture.1.len(), 1);
        landed(&mut track, id, &gesture);
        let grid = stutter_grid(&track.chain.devices[0]).expect("a stutter");
        assert_eq!(grid.patterns[0].on[3], 1 << 5);
        assert_eq!(grid.patterns[0].start[3], 1 << 5);
        assert!(stutter_edit(
            &track,
            id,
            StutterEdit::Clear {
                pattern: 0,
                lane: 4
            }
        )
        .expect("allowed")
        .is_none());
        // ⚠ Nor on a fresh device, whose block is empty: no undo step for nothing.
        let (fresh, fresh_id) = on_a_track(STUTTER);
        assert!(
            stutter_edit(&fresh, fresh_id, StutterEdit::ClearPattern { pattern: 3 })
                .expect("allowed")
                .is_none()
        );
    }

    /// ⛔ The page's move, as it sends it, reads as the move it means.
    #[test]
    fn the_pages_move_reads_as_it_is_sent() {
        let sent: StutterEdit =
            serde_json::from_str(r#"{"do":"clearPattern","pattern":2}"#).expect("a move");
        assert_eq!(sent, StutterEdit::ClearPattern { pattern: 2 });
        let sent: StutterEdit =
            serde_json::from_str(r#"{"do":"fill","pattern":1,"lane":18,"every":4}"#)
                .expect("a move");
        assert_eq!(
            Edit::from(sent),
            Edit::Fill {
                pattern: 1,
                lane: 18,
                every: 4
            }
        );
        assert!(serde_json::from_str::<StutterEdit>(r#"{"do":"toggle","pattern":300}"#).is_err());
    }

    /// ⛔ A device that is not Wavelyne Stutter is refused in words.
    #[test]
    fn another_device_is_refused_in_words() {
        let (track, id) = on_a_track("lo_fi");
        assert_eq!(
            stutter_edit(&track, id, StutterEdit::Mutate { pattern: 0 }),
            Err(NOT_A_STUTTER.to_owned())
        );
        let (track, id) = on_a_track(STUTTER);
        assert_eq!(
            lo_fi_edit(
                &track,
                id,
                LoFiEdit::Lock {
                    module: 0,
                    locked: true
                }
            ),
            Err(NOT_A_LO_FI.to_owned())
        );
        assert_eq!(
            pitch_delay_edit(&track, id, &PitchDelayEdit::ClearCorner { corner: 0 }),
            Err(NOT_A_PITCH_DELAY.to_owned())
        );
        assert!(lo_fi_modules(&track.chain.devices[0]).is_none());
        assert!(pitch_delay_morph(&track.chain.devices[0]).is_none());
    }

    /// The value of the control `id` among `controls`.
    fn value_of(controls: &[PanelParam], id: &str) -> f64 {
        controls
            .iter()
            .find(|control| control.id == id)
            .map_or(f64::NAN, |control| control.value)
    }

    /// ⛔⛔ A lane's mixer set and a step locked are each one undo step, read back as panel
    /// controls; a lock on an empty step is no step at all, and letting it go is one.
    #[test]
    fn a_mixer_move_and_a_lock_are_each_one_step_and_read_back() {
        let (mut track, id) = on_a_track(STUTTER);
        let fresh = stutter_grid(&track.chain.devices[0]).expect("a stutter");
        assert_eq!(fresh.mixers.len(), 19);
        assert_eq!(
            fresh.mixers[0]
                .iter()
                .map(|control| control.id.as_str())
                .collect::<Vec<_>>(),
            [
                "lane_filter",
                "lane_frequency",
                "lane_q",
                "lane_mix",
                "lane_pan",
                "lane_level",
                "lane_timing"
            ]
        );
        assert!((value_of(&fresh.mixers[18], "lane_level") - 100.0).abs() < 1e-9);
        assert!(fresh.locks.is_empty());

        let level = StutterEdit::Mixer {
            lane: 18,
            field: 5,
            value: 150.0,
        };
        let gesture = stutter_edit(&track, id, level)
            .expect("allowed")
            .expect("a change");
        assert_eq!(gesture.0, OpKind::EditDeviceParam);
        assert_eq!(gesture.1.len(), 1);
        landed(&mut track, id, &gesture);
        let read = stutter_grid(&track.chain.devices[0]).expect("a stutter");
        assert!((value_of(&read.mixers[18], "lane_level") - 150.0).abs() < 1e-9);
        assert_eq!(read.mixers[18][5].readout, "150 %");
        assert!(
            stutter_edit(&track, id, level).expect("allowed").is_none(),
            "the same level again is no step"
        );

        let lock = StutterEdit::Lock {
            pattern: 0,
            lane: 18,
            step: 3,
            slot: 0,
            value: 25.0,
        };
        assert!(
            stutter_edit(&track, id, lock).expect("allowed").is_none(),
            "a lock on an empty step"
        );
        let painted = stutter_edit(
            &track,
            id,
            StutterEdit::Toggle {
                pattern: 0,
                lane: 18,
                step: 3,
            },
        )
        .expect("allowed")
        .expect("a change");
        landed(&mut track, id, &painted);
        let locked = stutter_edit(&track, id, lock)
            .expect("allowed")
            .expect("a change");
        assert_eq!(locked.1.len(), 1);
        landed(&mut track, id, &locked);
        let read = stutter_grid(&track.chain.devices[0]).expect("a stutter");
        assert_eq!(read.locks.len(), 1);
        let shown = &read.locks[0];
        assert_eq!(
            (shown.pattern, shown.lane, shown.step, shown.slot),
            (0, 18, 3, 0)
        );
        assert_eq!(shown.control.id, "level_volume");
        assert!((shown.control.value - 25.0).abs() < 1e-3);
        assert!(!shown.moving);
        let let_go = stutter_edit(
            &track,
            id,
            StutterEdit::Unlock {
                pattern: 0,
                lane: 18,
                step: 3,
            },
        )
        .expect("allowed")
        .expect("a change");
        landed(&mut track, id, &let_go);
        assert!(stutter_grid(&track.chain.devices[0])
            .expect("a stutter")
            .locks
            .is_empty());
    }

    /// ⛔ The page's new moves read as they are sent.
    #[test]
    fn the_pages_new_moves_read_as_they_are_sent() {
        let sent: StutterEdit =
            serde_json::from_str(r#"{"do":"mixer","lane":4,"field":3,"value":40}"#)
                .expect("a move");
        assert_eq!(
            Edit::from(sent),
            Edit::Mixer {
                lane: 4,
                field: 3,
                value: 40.0
            }
        );
        let sent: StutterEdit = serde_json::from_str(
            r#"{"do":"lock","pattern":1,"lane":2,"step":3,"slot":0,"value":0.5}"#,
        )
        .expect("a move");
        assert_eq!(
            sent,
            StutterEdit::Lock {
                pattern: 1,
                lane: 2,
                step: 3,
                slot: 0,
                value: 0.5
            }
        );
        let sent: LoFiEdit =
            serde_json::from_str(r#"{"do":"move","module":3,"place":0}"#).expect("a move");
        assert_eq!(
            sent,
            LoFiEdit::Move {
                module: 3,
                place: 0
            }
        );
        let sent: PitchDelayEdit =
            serde_json::from_str(r#"{"do":"target","shape":1,"control":"feedback","depth":-40}"#)
                .expect("a move");
        assert_eq!(
            sent,
            PitchDelayEdit::Target {
                shape: 1,
                control: "feedback".to_owned(),
                depth: -40.0
            }
        );
        assert!(
            serde_json::from_str::<PitchDelayEdit>(r#"{"do":"clearCorner","corner":2}"#).is_ok()
        );
    }

    /// ⛔⛔ A Lo-Fi module moved and one locked are each one undo step, read back; the same move
    /// again is none.
    #[test]
    fn a_lo_fi_move_and_a_lock_are_each_one_step() {
        let (mut track, id) = on_a_track(LO_FI);
        let fresh = lo_fi_modules(&track.chain.devices[0]).expect("a lo-fi");
        assert_eq!(fresh.order, [1, 2, 5, 3, 4]);
        assert_eq!(fresh.locked, [false; 6]);
        let crush_first = LoFiEdit::Move {
            module: 3,
            place: 0,
        };
        let gesture = lo_fi_edit(&track, id, crush_first)
            .expect("allowed")
            .expect("a change");
        assert_eq!(gesture.0, OpKind::EditDeviceParam);
        assert_eq!(gesture.1.len(), 1);
        landed(&mut track, id, &gesture);
        assert_eq!(
            lo_fi_modules(&track.chain.devices[0])
                .expect("a lo-fi")
                .order,
            [3, 1, 2, 5, 4]
        );
        assert!(lo_fi_edit(&track, id, crush_first)
            .expect("allowed")
            .is_none());
        let lock = LoFiEdit::Lock {
            module: 0,
            locked: true,
        };
        let gesture = lo_fi_edit(&track, id, lock)
            .expect("allowed")
            .expect("a change");
        landed(&mut track, id, &gesture);
        assert_eq!(
            lo_fi_modules(&track.chain.devices[0])
                .expect("a lo-fi")
                .locked,
            [true, false, false, false, false, false]
        );
    }

    /// ⛔⛔ What a factory preset leaves alone on a Lo-Fi: its locked modules' controls — and on
    /// any other device, nothing.
    #[test]
    fn a_preset_leaves_a_locked_lo_fi_modules_controls() {
        let (mut track, id) = on_a_track(LO_FI);
        let spec = registry::find(LO_FI).expect("on the roster");
        let drive = spec.index_of("grit_drive").expect("a control");
        let bits = spec.index_of("bits").expect("a control");
        track.chain.devices[0].params = spec.defaults();
        track.chain.devices[0].params[drive] = 24.0;
        let locked = lo_fi_edit(
            &track,
            id,
            LoFiEdit::Lock {
                module: 2,
                locked: true,
            },
        )
        .expect("allowed")
        .expect("a change");
        landed(&mut track, id, &locked);
        let mut preset = spec.defaults();
        preset[bits] = 8.0;
        let mut values = preset.clone();
        hold_locked_modules(&track.chain.devices[0], &mut values);
        assert!(
            (values[drive] - 24.0).abs() < 1e-12,
            "the locked grit moved"
        );
        assert!((values[bits] - 8.0).abs() < 1e-12, "the crush did not load");
        let (other, _) = on_a_track(STUTTER);
        let mut untouched = preset.clone();
        hold_locked_modules(&other.chain.devices[0], &mut untouched);
        assert_eq!(untouched, preset);
    }

    /// ⛔⛔ A Pitch Delay corner set and a control given to a shape are each one undo step, read
    /// back as panel controls; a control they cannot move and a ninth target are refused in words.
    #[test]
    fn a_corner_and_a_target_are_each_one_step_and_refusals_are_words() {
        let (mut track, id) = on_a_track(PITCH_DELAY);
        let fresh = pitch_delay_morph(&track.chain.devices[0]).expect("a pitch delay");
        assert_eq!(fresh.corners.len(), 4);
        assert!(fresh.corners.iter().all(Vec::is_empty));
        assert_eq!(fresh.shapes.len(), 2);
        assert!(fresh.movable.contains(&"feedback".to_owned()));
        assert!(!fresh.movable.contains(&"morph_x".to_owned()));
        assert!(!fresh.movable.contains(&"engine".to_owned()));
        assert_eq!(fresh.forms.choices.len(), 5);
        assert_eq!(fresh.max_targets, 8);

        let corner = PitchDelayEdit::Corner {
            corner: 3,
            control: "feedback".to_owned(),
            value: 85.0,
        };
        let gesture = pitch_delay_edit(&track, id, &corner)
            .expect("allowed")
            .expect("a change");
        assert_eq!(gesture.0, OpKind::EditDeviceParam);
        assert_eq!(gesture.1.len(), 1);
        landed(&mut track, id, &gesture);
        let read = pitch_delay_morph(&track.chain.devices[0]).expect("a pitch delay");
        assert_eq!(read.corners[3].len(), 1);
        assert_eq!(read.corners[3][0].id, "feedback");
        assert!((read.corners[3][0].value - 85.0).abs() < 1e-9);
        assert!(pitch_delay_edit(&track, id, &corner)
            .expect("allowed")
            .is_none());

        let target = PitchDelayEdit::Target {
            shape: 0,
            control: "time".to_owned(),
            depth: 30.0,
        };
        let gesture = pitch_delay_edit(&track, id, &target)
            .expect("allowed")
            .expect("a change");
        landed(&mut track, id, &gesture);
        let read = pitch_delay_morph(&track.chain.devices[0]).expect("a pitch delay");
        assert_eq!(read.shapes[0].targets[0].control, "time");
        assert!((read.shapes[0].targets[0].depth.value - 30.0).abs() < 1e-4);
        assert_eq!(read.shapes[0].form, Some(0), "given a triangle to move by");

        assert_eq!(
            pitch_delay_edit(
                &track,
                id,
                &PitchDelayEdit::Corner {
                    corner: 0,
                    control: "engine".to_owned(),
                    value: 1.0
                }
            ),
            Err(NOT_MOVABLE.to_owned())
        );
        for name in read.movable.iter().skip(1).take(7) {
            let gesture = pitch_delay_edit(
                &track,
                id,
                &PitchDelayEdit::Target {
                    shape: 0,
                    control: name.clone(),
                    depth: 10.0,
                },
            )
            .expect("allowed");
            if let Some(gesture) = gesture {
                landed(&mut track, id, &gesture);
            }
        }
        let ninth = read
            .movable
            .iter()
            .find(|name| {
                !pitch_delay_morph(&track.chain.devices[0])
                    .expect("a pitch delay")
                    .shapes[0]
                    .targets
                    .iter()
                    .any(|held| &held.control == *name)
            })
            .expect("a control not yet given")
            .clone();
        assert_eq!(
            pitch_delay_edit(
                &track,
                id,
                &PitchDelayEdit::Target {
                    shape: 0,
                    control: ninth,
                    depth: 10.0
                }
            ),
            Err(SHAPE_FULL.to_owned())
        );
    }

    /// The face's test fixture (`src/components/devices/m13c/controls.fixture.json`).
    fn fixture_path() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/components/devices/m13c/controls.fixture.json")
    }

    /// The fixture as it should be now: each device's controls at their defaults as the page
    /// receives them, and where each of its readings sits.
    fn fixture_now() -> serde_json::Value {
        let params = |type_id: &str| {
            let device = stock_device(type_id).expect("on the roster");
            let panel = crate::panel::device_panel(&device, 48_000).expect("a panel");
            serde_json::to_value(&panel.params).expect("serialised")
        };
        use wavelyne_dsp::devices::{lo_fi_reading as lo_fi, pitch_delay_reading as pitch};
        // ⛔ The seams' own controls, as the page receives them: a Stutter lane's mixer at its
        // defaults, a Pitch Delay shape's forms and a target's depth at half.
        let mixer: Vec<PanelParam> = stutter_face::MIXER
            .iter()
            .map(|control| panel_param(control, control.default))
            .collect();
        serde_json::json!({
            "seams": {
                "mixer": mixer,
                "forms": panel_param(&pitch_delay_face::FORMS, 0.0),
                "depth": panel_param(&pitch_delay_face::DEPTH, 50.0),
                "maxTargets": pitch_delay_face::MAX_TARGETS,
            },
            "pitch_delay": {
                "params": params("pitch_delay"),
                "readings": {
                    "delayMs": pitch::DELAY_MS,
                    "pitchSt": pitch::PITCH_ST,
                    "feedback": pitch::FEEDBACK,
                    "morphX": pitch::MORPH_X,
                    "morphY": pitch::MORPH_Y,
                    "gate": pitch::GATE,
                    "spliceMs": pitch::SPLICE_MS,
                    "voices": pitch::VOICES,
                },
            },
            "lo_fi": {
                "params": params("lo_fi"),
                "readings": {
                    "surface": lo_fi::SURFACE,
                    "drift": lo_fi::DRIFT,
                    "grit": lo_fi::GRIT,
                    "crush": lo_fi::CRUSH,
                    "ambience": lo_fi::AMBIENCE,
                    "loss": lo_fi::LOSS,
                    "platter": lo_fi::PLATTER,
                    "head": lo_fi::HEAD,
                },
            },
            "stutter": {
                "params": params(STUTTER),
                "readings": {
                    "step": reading::STEP,
                    "lanesPlaying": reading::LANES_PLAYING,
                    "pattern": reading::PATTERN,
                    "placed": reading::PLACED,
                },
                "lanes": stutter_face::LANE_COUNT,
                "steps": stutter_face::STEP_COUNT,
                "patterns": stutter_face::PATTERN_COUNT,
            },
        })
    }

    /// ⚠ Writes the fixture. Run by hand when a device's controls or readings change:
    /// `cargo test -p wavelyne-app --lib m13cview::tests::write_the_faces_fixture -- --ignored`.
    #[test]
    #[ignore = "writes the faces' fixture"]
    fn write_the_faces_fixture() {
        let text = serde_json::to_string_pretty(&fixture_now()).expect("serialised");
        std::fs::write(fixture_path(), format!("{text}\n")).expect("written");
    }

    /// ⛔ The faces' fixture is the roster's: each device's controls, in order, and its readings'
    /// places — so the faces' tests that every control is reachable test the controls the devices
    /// have, and every reading is read from its own place.
    #[test]
    fn the_faces_fixture_is_the_rosters() {
        let text = std::fs::read_to_string(fixture_path()).expect("the fixture");
        let held: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        assert_eq!(
            rounded(&held),
            rounded(&fixture_now()),
            "a device's controls or readings moved: write the fixture again"
        );
    }

    /// ⚠ `value` with every real rounded to six places: JSON's text of a float reads back a unit
    /// in the last place away, which is no change to a control.
    fn rounded(value: &serde_json::Value) -> serde_json::Value {
        use serde_json::Value;
        match value {
            Value::Number(number) if number.is_f64() => {
                let real = number.as_f64().unwrap_or(f64::NAN);
                serde_json::json!((real * 1e6).round() / 1e6)
            }
            Value::Array(items) => Value::Array(items.iter().map(rounded).collect()),
            Value::Object(fields) => Value::Object(
                fields
                    .iter()
                    .map(|(key, each)| (key.clone(), rounded(each)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}
