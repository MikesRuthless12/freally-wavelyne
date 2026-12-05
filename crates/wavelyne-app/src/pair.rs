//! ⛔⛔ **THE LOW-END PAIR, LINKED** — Phase M11, TASK-610 (PRD FR-197; `build-prompts-guide.md`
//! § F-41).
//!
//! `Wavelyne Sub` and `Wavelyne Width` share **one crossover**: under it Sub makes the low end
//! and Width widens nothing. The link is the Width's — it is the one that needs to know:
//!
//! - **which Sub it pairs with**, by track and device, in the Width's own state ([`encode`]):
//!   the Sub may be on the same track or another, chosen by the track's name as the ducker chooses
//!   its key (TASK-600 (d)); the ids are what is kept, so a rename keeps the link;
//! - its **Link** switch on, and its **Crossover 1** the Sub's **Crossover**.
//!
//! ⛔ A Width is linked when BOTH say so — its Link on and its state naming a Sub
//! ([`linked_sub`]), the one predicate every reader here asks.
//!
//! ⛔ **Linking, unlinking and every move of the shared crossover are one undo step each**
//! ([`link`], [`unlink`], [`follow`]) whichever tracks the two are on: one gesture carries both
//! devices' edits. ⛔ A Sub that has gone (deleted, or its track) leaves its Width unlinked in
//! sound but not in the file: the face says the partner has gone (`PairView::gone`), as the
//! ducker's card says its key has.
//!
//! *Insert the pair* ([`insert_pair`]) puts a Sub, then a Width linked to it, on one track — one
//! gesture. A pair preset ([`apply_pair_preset`]) sets both devices and links them — one gesture.
//! A Sub's or a Width's own library is `crate::factory`'s, which asks [`hold_for_preset`] what a
//! preset leaves alone.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_dsp::registry;
use wavelyne_project::chain;
use wavelyne_project::id::{DeviceId, TrackId};
use wavelyne_project::op::{Edit, OpKind, Target, Value};
use wavelyne_project::ops::{self, Gesture};
use wavelyne_project::project::Project;
use wavelyne_project::track::{Device, Track};

use crate::factory;
use crate::plugins::{device_in, is_stock, stock_device, stock_device_in};

/// Wavelyne Sub's `type_id`.
pub const SUB: &str = "sub";
/// Wavelyne Width's `type_id`.
pub const WIDTH: &str = "width";
/// The pair library's id.
pub const PAIR: &str = "pair";

/// What the face says of a device that should be a Sub.
const NOT_A_SUB: &str = "that device is not an Wavelyne Sub";
/// What the face says of a device that should be a Width.
const NOT_A_WIDTH: &str = "that device is not an Wavelyne Width";
/// What the face says of a track that has gone.
const TRACK_GONE: &str = "that track has gone";

/// Which Sub a Width is linked to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairRef {
    /// The Sub's track.
    pub track: TrackId,
    /// The Sub on it.
    pub device: DeviceId,
}

/// ⛔ The link as the Width's state: a tagged line, so a block that is not one reads as no link.
const TAG: &str = "wavelyne-pair:1:";

/// The Width's state for a link to `link`. ⚠ No link is an empty state ([`unlink`]).
#[must_use]
pub fn encode(link: PairRef) -> Vec<u8> {
    format!("{TAG}{}", serde_json::to_string(&link).unwrap_or_default()).into_bytes()
}

/// The Sub a Width's state names, if it names one.
#[must_use]
pub fn decode(state: &[u8]) -> Option<PairRef> {
    let text = std::str::from_utf8(state).ok()?;
    serde_json::from_str(text.strip_prefix(TAG)?).ok()
}

/// A control's index on a device of `type_id`.
fn control_index(type_id: &str, control: &str) -> Option<usize> {
    registry::find(type_id)?.index_of(control)
}

/// A control from a device's list of controls, its default where the list was never written.
fn read(list: &[f64], type_id: &str, control: &str) -> Option<f64> {
    let spec = registry::find(type_id)?;
    let at = spec.index_of(control)?;
    Some(list.get(at).copied().unwrap_or(spec.params[at].default))
}

/// A device's control, its default where the list was never written.
fn value_of(device: &Device, type_id: &str, control: &str) -> Option<f64> {
    read(&device.params, type_id, control)
}

/// Whether a Width's **Link** switch is on. ⚠ Half of "linked" only — see [`linked_sub`].
fn link_on(width: &Device) -> bool {
    value_of(width, WIDTH, "link").is_some_and(|on| on >= 0.5)
}

/// ⛔⛔ **THE SUB A WIDTH IS LINKED TO — the one predicate for "linked".** Its Link on AND its
/// state naming a Sub, never either alone: the DSP reads the switch (it engages the low floor),
/// the face and the shared crossover read the state, and a reader that asked only one of them
/// called a Width linked that the other called free. `None` for any other device.
fn linked_sub(width: &Device) -> Option<PairRef> {
    if !is_stock(width, WIDTH) || !link_on(width) {
        return None;
    }
    decode(&width.state)
}

/// The device `device` on `track` as the project holds it.
fn device_at(project: &Project, track: TrackId, device: DeviceId) -> Option<&Device> {
    device_in(project.track(track)?, device).ok()
}

/// The device a reference names, if it is still a Sub.
fn sub_at(project: &Project, link: PairRef) -> Option<&Device> {
    device_at(project, link.track, link.device).filter(|held| is_stock(held, SUB))
}

/// ⛔ **Every Width linked to the Sub at (`track`, `device`)**, with its track.
#[must_use]
pub fn widths_of(project: &Project, track: TrackId, device: DeviceId) -> Vec<(TrackId, DeviceId)> {
    widths_after(project, &[], PairRef { track, device })
}

/// One device-grain write of a device's whole list of controls.
fn params_edit(track: TrackId, device: DeviceId, values: Vec<f64>) -> Edit {
    ops::edit(
        Target::DeviceParams { track, device },
        Value::Params(values),
    )
}

/// What the face says when a Width cannot be linked: the roster has lost a control the link needs.
const CANNOT_LINK: &str =
    "Wavelyne Width cannot be linked: a control the link needs is not on the roster";

/// ⛔⛔ **A WIDTH MADE LINKED TO A SUB — the one place it is done** ([`link`], [`insert_pair`],
/// [`apply_pair_preset`]): the Width's controls (`width`) completed, its Link on and its
/// Crossover 1 the Sub's Crossover (read from the Sub's controls, `sub_params`); and its state,
/// naming `sub`. ⚠ It was written out three times, each refusing in words of its own.
///
/// # Errors
/// [`CANNOT_LINK`].
fn linked_width(
    width: &[f64],
    sub: PairRef,
    sub_params: &[f64],
) -> Result<(Vec<f64>, Vec<u8>), String> {
    let spec = registry::find(WIDTH).ok_or(CANNOT_LINK)?;
    let (Some(link), Some(crossover1), Some(crossover)) = (
        spec.index_of("link"),
        spec.index_of("crossover1"),
        read(sub_params, SUB, "crossover"),
    ) else {
        return Err(CANNOT_LINK.to_owned());
    };
    let mut params = spec.completed(width);
    params[link] = 1.0;
    params[crossover1] = crossover;
    Ok((params, encode(sub)))
}

/// ⛔⛔ **LINK A WIDTH TO A SUB — one undo step.** The Width learns which Sub, its Link goes on
/// and its Crossover 1 takes the Sub's Crossover.
///
/// ⚠ The Width's controls are written as ONE device-grain list (`Target::DeviceParams`),
/// completed once with both controls set — never two knob edits, the second built on a copy of
/// the track made to look as the first would leave it.
///
/// # Errors
/// A sentence the face can show: a device that is not what it should be, or has gone.
pub fn link(
    project: &Project,
    width_track: TrackId,
    width: DeviceId,
    sub_track: TrackId,
    sub: DeviceId,
) -> Result<Gesture, String> {
    let on = project.track(width_track).ok_or(TRACK_GONE)?;
    let held = stock_device_in(on, width, WIDTH, NOT_A_WIDTH)?;
    let partner = stock_device_in(
        project.track(sub_track).ok_or(TRACK_GONE)?,
        sub,
        SUB,
        NOT_A_SUB,
    )?;
    let (params, state) = linked_width(
        &held.params,
        PairRef {
            track: sub_track,
            device: sub,
        },
        &partner.params,
    )?;
    Ok((
        OpKind::LinkPair,
        vec![
            state_edit(on, width, state)?,
            params_edit(width_track, width, params),
        ],
    ))
}

/// ⛔ **Unlink a Width — one undo step.** Its Link goes off and it forgets its Sub; its crossover
/// stays where it was.
///
/// # Errors
/// A sentence the face can show.
pub fn unlink(project: &Project, width_track: TrackId, width: DeviceId) -> Result<Gesture, String> {
    let on = project.track(width_track).ok_or(TRACK_GONE)?;
    stock_device_in(on, width, WIDTH, NOT_A_WIDTH)?;
    let link_at = control_index(WIDTH, "link").ok_or("Wavelyne Width has no link")?;
    let mut all =
        vec![chain::set_device_state(on, width, Vec::new())
            .ok_or("that link could not be cleared")?];
    all.extend(
        crate::panel::set_param(on, width, link_at, 0.0)
            .map(|(_, more)| more)
            .unwrap_or_default(),
    );
    Ok((OpKind::LinkPair, all))
}

/// What the face says of a Width switched to Link with no Sub named.
const LINK_NAMES_ITS_SUB: &str =
    "Wavelyne Width links from its face, where its Sub is chosen: Link alone cannot say which Sub";

/// ⛔⛔ **THE PAIR FOLLOWS EVERY LOCAL GESTURE** — carried to the other device in the same
/// gesture, so one press of undo puts both back and a drag coalesces as one. Run over every
/// gesture this machine commits (the app's `commit`), before it is committed: a knob on either
/// face, a pasted recipe (`chain::set_params`, a whole track), a factory preset, a chain recalled.
///
/// - A Sub's **Crossover** moved moves every Width linked to it (held to the Sub's own range).
/// - A linked Width's **Crossover 1** moved moves its Sub — held to the Sub's range, the Width
///   with it — and the Sub's other Widths. ⚠ When the gesture moves both, the Sub's wins.
/// - A Width that has just been linked, or arrives linked, takes its Sub's crossover.
/// - A Width's **Link** turned off forgets its Sub (its state is cleared as the same gesture);
///   turned on with no Sub named, the gesture is refused — a Width links from its face
///   ([`link`]), which names the Sub.
///
/// ⛔ **A partner's control is written into the gesture's own write of it when it has one** —
/// a room refuses an operation that writes one place twice (`sync::writes_a_place_twice`), and a
/// knob edit after a whole track's would land on the value the track write put there anyway —
/// else as one more edit (`panel::set_param`, which completes a short list).
///
/// ⚠ **Cheap for everything else**: a gesture that reaches no Sub and no Width is looked at once
/// and handed back untouched — no project copy, no roster lookup.
///
/// # Errors
/// A sentence the face can show, for a gesture that would switch Link on with no Sub named.
pub fn follow(project: &Project, edits: &mut Vec<Edit>) -> Result<(), String> {
    let touched = touched(project, edits);
    if touched.is_empty() {
        return Ok(());
    }
    // ⛔ The Link switches first: who is linked after the gesture decides who follows.
    for &(track, device) in &touched {
        let Some(after) = after_gesture(project, edits, track, device) else {
            continue;
        };
        if !is_stock(&after, WIDTH) {
            continue;
        }
        let before = device_at(project, track, device);
        let named = decode(&after.state).is_some();
        // ⚠ Only a gesture that MAKES a Width switched on with no Sub named is refused — one that
        // finds it so (a file from before the link was the Width's) is let through.
        let already = before.is_some_and(|held| link_on(held) && decode(&held.state).is_none());
        if link_on(&after) && !named && !already {
            return Err(LINK_NAMES_ITS_SUB.to_owned());
        }
        if !link_on(&after) && named && before.is_some_and(link_on) {
            put_state(project, edits, track, device, Vec::new())?;
        }
    }

    let (Some(sub_cross), Some(width_cross), Some(sub_spec)) = (
        control_index(SUB, "crossover"),
        control_index(WIDTH, "crossover1"),
        registry::find(SUB),
    ) else {
        return Ok(());
    };
    let range = &sub_spec.params[sub_cross];
    let mut moving: Vec<Move> = Vec::new();
    for &(track, device) in &touched {
        let Some(after) = after_gesture(project, edits, track, device) else {
            continue;
        };
        if !is_stock(&after, SUB) {
            continue;
        }
        if let Some(hz) = moved_to(project, edits, &after, (track, device), SUB, sub_cross) {
            moving.push(Move {
                sub: PairRef { track, device },
                hz: hz.clamp(range.min, range.max),
                by: None,
            });
        }
    }
    for &(track, device) in &touched {
        let Some(after) = after_gesture(project, edits, track, device) else {
            continue;
        };
        let Some(mut link) = linked_sub(&after) else {
            continue;
        };
        // ⛔ Brought in by the gesture (a cloned track, a recalled chain), it is linked to the Sub
        // that came in beside it — see [`sibling_of`].
        if device_at(project, track, device).is_none() {
            if let Some(sibling) = sibling_of(project, edits, (track, device), link) {
                if put_state(project, edits, track, device, encode(sibling)).is_ok() {
                    link = sibling;
                }
            }
        }
        // ⚠ Its Sub moved too, or another of its Widths did first: that move is the pair's.
        if moving.iter().any(|each| each.sub == link) {
            continue;
        }
        let Some(sub) = after_gesture(project, edits, link.track, link.device)
            .filter(|held| is_stock(held, SUB))
        else {
            continue;
        };
        if device_at(project, track, device).and_then(linked_sub) != Some(link) {
            // ⚠ Just linked, or brought in linked: it takes its Sub's crossover.
            let hz = value_of(&sub, SUB, "crossover");
            if let Some(hz) = hz.filter(|hz| value_of(&after, WIDTH, "crossover1") != Some(*hz)) {
                put_param(
                    project,
                    edits,
                    (track, device),
                    WIDTH,
                    width_cross,
                    hz,
                    None,
                );
            }
            continue;
        }
        if let Some(hz) = moved_to(project, edits, &after, (track, device), WIDTH, width_cross) {
            moving.push(Move {
                sub: link,
                hz: hz.clamp(range.min, range.max),
                by: Some((track, device)),
            });
        }
    }

    for Move { sub, hz, by } in moving {
        if let Some(width) = by {
            // ⚠ The Width that moved its Sub is held to the Sub's range, and the Sub's edit goes
            // in just before the Width's: a drag on either face writes the pair in one order, so
            // a move on one face and then the other coalesce into one undo step.
            put_param(project, edits, width, WIDTH, width_cross, hz, None);
            let at = edits
                .iter()
                .rposition(|edit| writes_param(edit, width, width_cross));
            put_param(
                project,
                edits,
                (sub.track, sub.device),
                SUB,
                sub_cross,
                hz,
                at,
            );
        }
        // ⚠ Every Width written, every frame, even one already there: a drag's frames keep one
        // shape, which is what lets them coalesce.
        for width in widths_after(project, edits, sub) {
            if Some(width) != by {
                put_param(project, edits, width, WIDTH, width_cross, hz, None);
            }
        }
    }
    Ok(())
}

/// A Sub a gesture moves, to where — and, when a Width moved it, which Width.
struct Move {
    /// The Sub.
    sub: PairRef,
    /// Where its crossover goes, held to its range, Hz.
    hz: f64,
    /// The Width that moved it, on its track.
    by: Option<(TrackId, DeviceId)>,
}

/// Whether `device` is one of the pair's two.
fn is_pair(device: &Device) -> bool {
    is_stock(device, SUB) || is_stock(device, WIDTH)
}

/// ⛔ **Every Sub and Width a gesture reaches**, by the track it writes them on — the cheap first
/// look [`follow`] takes: a type compare per device the gesture names, nothing more.
fn touched(project: &Project, edits: &[Edit]) -> Vec<(TrackId, DeviceId)> {
    let mut found: Vec<(TrackId, DeviceId)> = Vec::new();
    let mut note = |key| {
        if !found.contains(&key) {
            found.push(key);
        }
    };
    for edit in edits {
        match (&edit.target, &edit.after) {
            (
                Target::DeviceParam { track, device, .. }
                | Target::DeviceParams { track, device }
                | Target::DeviceState { track, device },
                _,
            ) => {
                if device_at(project, *track, *device).is_some_and(is_pair) {
                    note((*track, *device));
                }
            }
            (Target::Track { id }, Value::Track(whole)) => {
                for held in whole.chain.devices.iter().filter(|held| is_pair(held)) {
                    note((*id, held.id));
                }
            }
            _ => {}
        }
    }
    found
}

/// ⛔ **A device as the gesture leaves it** — the project's, with every edit of the gesture that
/// reaches it applied in order; borrowed when none does. `None` when the gesture takes it away
/// (or it never was).
fn after_gesture<'p>(
    project: &'p Project,
    edits: &[Edit],
    track: TrackId,
    device: DeviceId,
) -> Option<Cow<'p, Device>> {
    let mut held = device_at(project, track, device).map(Cow::Borrowed);
    let here = |t: &TrackId, d: &DeviceId| *t == track && *d == device;
    for edit in edits {
        match (&edit.target, &edit.after) {
            (Target::Track { id }, after) if *id == track => {
                held = match after {
                    Value::Track(whole) => device_in(whole, device).ok().cloned().map(Cow::Owned),
                    _ => None,
                };
            }
            (
                Target::DeviceParams {
                    track: t,
                    device: d,
                },
                Value::Params(list),
            ) if here(t, d) => {
                if let Some(held) = held.as_mut() {
                    held.to_mut().params.clone_from(list);
                }
            }
            (
                Target::DeviceParam {
                    track: t,
                    device: d,
                    index,
                },
                Value::Real(value),
            ) if here(t, d) => {
                let at = usize::try_from(*index).unwrap_or(usize::MAX);
                if let Some(slot) = held
                    .as_mut()
                    .and_then(|held| held.to_mut().params.get_mut(at))
                {
                    *slot = *value;
                }
            }
            (
                Target::DeviceState {
                    track: t,
                    device: d,
                },
                Value::State(bytes),
            ) if here(t, d) => {
                if let Some(held) = held.as_mut() {
                    held.to_mut().state.clone_from(bytes);
                }
            }
            _ => {}
        }
    }
    held
}

/// ⛔ **Every Width linked to `sub` as the gesture leaves them** — the project's and any the
/// gesture brings in, in the project's order.
fn widths_after(project: &Project, edits: &[Edit], sub: PairRef) -> Vec<(TrackId, DeviceId)> {
    let mut widths: Vec<(TrackId, DeviceId)> = project
        .tracks()
        .into_iter()
        .flat_map(|each| {
            each.chain
                .devices
                .iter()
                .filter(|held| is_stock(held, WIDTH))
                .map(move |held| (each.id, held.id))
        })
        .collect();
    for edit in edits {
        if let (Target::Track { id }, Value::Track(whole)) = (&edit.target, &edit.after) {
            for held in whole.chain.devices.iter().filter(|h| is_stock(h, WIDTH)) {
                if !widths.contains(&(*id, held.id)) {
                    widths.push((*id, held.id));
                }
            }
        }
    }
    widths.retain(|(track, device)| {
        after_gesture(project, edits, *track, *device)
            .as_deref()
            .and_then(linked_sub)
            == Some(sub)
    });
    widths
}

/// ⛔ **Where the gesture moves control `index` of a device, if it moves it** — written by the
/// knob itself (every frame of a drag counts, even one that lands where the last did, so a
/// drag's frames keep one shape), or left elsewhere than the project holds it by a wider write.
fn moved_to(
    project: &Project,
    edits: &[Edit],
    after: &Device,
    (track, device): (TrackId, DeviceId),
    type_id: &str,
    index: usize,
) -> Option<f64> {
    let spec = registry::find(type_id)?;
    let read = |held: &Device| {
        held.params
            .get(index)
            .copied()
            .or_else(|| spec.params.get(index).map(|param| param.default))
    };
    let now = read(after)?;
    let knob = edits.iter().any(|edit| {
        matches!(edit.target, Target::DeviceParam { .. })
            && writes_param(edit, (track, device), index)
    });
    let was = device_at(project, track, device).and_then(read);
    (knob || was != Some(now)).then_some(now)
}

/// Whether `edit` writes control `index` of the device — the control itself, the device's whole
/// list, or its whole track.
fn writes_param(edit: &Edit, (track, device): (TrackId, DeviceId), index: usize) -> bool {
    match edit.target {
        Target::DeviceParam {
            track: t,
            device: d,
            index: i,
        } => t == track && d == device && usize::try_from(i).ok() == Some(index),
        Target::DeviceParams {
            track: t,
            device: d,
        } => t == track && d == device,
        Target::Track { id } => id == track,
        _ => false,
    }
}

/// `list` completed to the device's whole list where it is short of `index`, and control
/// `index` set.
fn set_completed(list: &mut Vec<f64>, type_id: &str, index: usize, value: f64) {
    if list.len() <= index {
        if let Some(spec) = registry::find(type_id) {
            *list = spec.completed(list);
        }
    }
    if let Some(slot) = list.get_mut(index) {
        *slot = value;
    }
}

/// ⛔⛔ **CONTROL `index` OF A DEVICE SET TO `value`, WITHIN THE GESTURE** — into the gesture's
/// own last write of it when it has one, else as one more edit put at `at` (or the end). See
/// [`follow`] for why never a second write of one place.
fn put_param(
    project: &Project,
    edits: &mut Vec<Edit>,
    (track, device): (TrackId, DeviceId),
    type_id: &str,
    index: usize,
    value: f64,
    at: Option<usize>,
) {
    if let Some(found) = edits
        .iter()
        .rposition(|edit| writes_param(edit, (track, device), index))
    {
        match &mut edits[found].after {
            Value::Real(slot) => *slot = value,
            Value::Params(list) => set_completed(list, type_id, index, value),
            Value::Track(whole) => {
                if let Some(held) = whole.chain.devices.iter_mut().find(|h| h.id == device) {
                    set_completed(&mut held.params, type_id, index, value);
                }
            }
            _ => {}
        }
        return;
    }
    let Some((_, more)) = project
        .track(track)
        .and_then(|on| crate::panel::set_param(on, device, index, value))
    else {
        return;
    };
    let at = at.unwrap_or(edits.len()).min(edits.len());
    edits.splice(at..at, more);
}

/// ⛔ **A Width's state set within the gesture** — its link forgotten (an empty state) or a Sub
/// named — in the gesture's own write of it when it has one, else as one more edit.
fn put_state(
    project: &Project,
    edits: &mut Vec<Edit>,
    track: TrackId,
    device: DeviceId,
    state: Vec<u8>,
) -> Result<(), String> {
    let writes = |edit: &Edit| match edit.target {
        Target::DeviceState {
            track: t,
            device: d,
        } => t == track && d == device,
        Target::Track { id } => id == track,
        _ => false,
    };
    if let Some(found) = edits.iter().rposition(writes) {
        match &mut edits[found].after {
            Value::State(bytes) => *bytes = state,
            Value::Track(whole) => {
                if let Some(held) = whole.chain.devices.iter_mut().find(|h| h.id == device) {
                    held.state = state;
                }
            }
            _ => {}
        }
        return Ok(());
    }
    edits.push(state_edit(
        project.track(track).ok_or(TRACK_GONE)?,
        device,
        state,
    )?);
    Ok(())
}

/// One device-grain write of a Width's state.
fn state_edit(on: &Track, width: DeviceId, state: Vec<u8>) -> Result<Edit, String> {
    chain::set_device_state(on, width, state)
        .ok_or_else(|| "that link could not be written".to_owned())
}

/// ⛔⛔ **THE SUB A WIDTH THE GESTURE BRINGS IN IS LINKED TO, WHEN IT IS NOT THE ONE ITS STATE
/// NAMES** — `Some` only to relink it. A cloned track (`playlist::clone_track`) and a recalled
/// chain (`chain_preset::load`) give every device a new id and copy the Width's state byte for
/// byte, so the copy still named the Sub it was copied beside: the copy's Sub moved no Width and
/// the original's moved both. ▶ It is linked to the Sub the same gesture brings in on its own
/// track, its sibling — and left naming what it names (`None`) when:
///
/// - no Sub came in with it: a Width linked to a Sub on another track, copied, is that Sub's
///   second Width ([`widths_of`] allows several), and one whose Sub is nowhere says it has gone;
/// - it names one that came in with it already (*Insert the pair*);
/// - ⚠ the Sub it names is still there and has no Width on its own track: the Width it was copied
///   from was linked across tracks, and a Sub of its own track's is not its partner.
///
/// ⚠ Of several that came in: the one standing where its named Sub stands on that Sub's track (a
/// clone, a chain recalled as it was saved), else the nearest before it — where *Insert the pair*
/// puts a Sub — else the first after.
fn sibling_of(
    project: &Project,
    edits: &[Edit],
    (track, width): (TrackId, DeviceId),
    named: PairRef,
) -> Option<PairRef> {
    // ⚠ A device comes in only with a whole write of its track: the gesture's last one.
    let chain = edits
        .iter()
        .rev()
        .find_map(|edit| match (&edit.target, &edit.after) {
            (Target::Track { id }, Value::Track(whole)) if *id == track => {
                Some(&whole.chain.devices)
            }
            _ => None,
        })?;
    let came_in: Vec<(usize, DeviceId)> = chain
        .iter()
        .enumerate()
        .filter(|(_, held)| is_stock(held, SUB) && device_at(project, track, held.id).is_none())
        .map(|(at, held)| (at, held.id))
        .collect();
    let names_one_of_them =
        named.track == track && came_in.iter().any(|&(_, id)| id == named.device);
    if came_in.is_empty() || names_one_of_them {
        return None;
    }
    let stays = after_gesture(project, edits, named.track, named.device)
        .is_some_and(|held| is_stock(&held, SUB));
    if stays
        && !widths_of(project, named.track, named.device)
            .iter()
            .any(|&(on, _)| on == named.track)
    {
        return None;
    }
    let stood = project.track(named.track).and_then(|on| {
        on.chain
            .devices
            .iter()
            .position(|held| held.id == named.device)
    });
    let mine = chain
        .iter()
        .position(|held| held.id == width)
        .unwrap_or(chain.len());
    came_in
        .iter()
        .find(|&&(at, _)| Some(at) == stood)
        .or_else(|| came_in.iter().rev().find(|&&(at, _)| at < mine))
        .or_else(|| came_in.first())
        .map(|&(_, device)| PairRef { track, device })
}

/// ⛔⛔ **INSERT THE PAIR — a Sub, then a Width linked to it, on one track: one undo step.**
///
/// # Errors
/// The chain's own refusal, in words; or [`CANNOT_LINK`].
pub fn insert_pair(track: &Track, at: usize) -> Result<Gesture, String> {
    let sub = stock_device(SUB).ok_or("Wavelyne Sub is not on the roster")?;
    let mut width = stock_device(WIDTH).ok_or("Wavelyne Width is not on the roster")?;
    (width.params, width.state) = linked_width(
        &width.params,
        PairRef {
            track: track.id,
            device: sub.id,
        },
        &sub.params,
    )?;
    // ⛔ Two audio effects: never ahead of the track's last note device or instrument, whatever
    // place was asked — the browser's key asks for the one its window's rack store names, which
    // can be empty (`insert_the_pair_never_lands_ahead_of_the_tracks_instrument`, red first). A
    // place among the effects is kept.
    let earliest = track
        .chain
        .devices
        .iter()
        .rposition(|device| device.domain != wavelyne_project::track::Domain::Audio)
        .map_or(0, |last| last + 1);
    let at = at.clamp(earliest, track.chain.devices.len());
    let with_sub =
        chain::inserted(&track.chain, sub, at).map_err(|refusal| format!("{refusal:?}"))?;
    let both =
        chain::inserted(&with_sub, width, at + 1).map_err(|refusal| format!("{refusal:?}"))?;
    chain::replace_chain(track, both).map_err(|refusal| format!("{refusal:?}"))
}

/// ⛔ **What a factory preset leaves alone on a pair's device** (`factory::apply_preset`): a
/// linked Width keeps its Link and its shared crossover — a preset never breaks a pair a
/// producer made. ⚠ A Sub's crossover is its preset's: [`follow`] carries it to the Sub's
/// Widths. ▶ It was held too, so the three Sub presets with Low Mute and a crossover of their own
/// (Bass Muddy Rebuild 100 Hz, Reese Foundation 140, DnB Sub Line 160, 150 since 2026-12-05) never got it in the app,
/// while the preset gate rendered them with it.
pub(crate) fn hold_for_preset(device: &Device, values: &mut [f64]) {
    if linked_sub(device).is_none() {
        return;
    }
    for control in ["link", "crossover1"] {
        if let (Some(at), Some(kept)) = (
            control_index(WIDTH, control),
            value_of(device, WIDTH, control),
        ) {
            if let Some(slot) = values.get_mut(at) {
                *slot = kept;
            }
        }
    }
}

/// ⛔⛔ **A PAIR PRESET — both devices set and linked: one undo step.** The Sub's crossover is the
/// preset's, and the Width takes it.
///
/// ⚠ Each device's controls are written at the device's grain (`Target::DeviceParams`), never as
/// its whole track: for a pair on ONE track (*Insert the pair*), two whole-track writes were
/// each built on the track from before the gesture, so the Width's put the Sub's old controls
/// back — and a room refuses an operation that writes one place twice.
///
/// # Errors
/// A sentence the face can show.
pub fn apply_pair_preset(
    project: &Project,
    sub_track: TrackId,
    sub: DeviceId,
    width_track: TrackId,
    width: DeviceId,
    index: usize,
) -> Result<Gesture, String> {
    let preset = factory::preset_at(PAIR, index)?;
    stock_device_in(
        project.track(sub_track).ok_or(TRACK_GONE)?,
        sub,
        SUB,
        NOT_A_SUB,
    )?;
    let width_on = project.track(width_track).ok_or(TRACK_GONE)?;
    stock_device_in(width_on, width, WIDTH, NOT_A_WIDTH)?;
    let sub_values = factory::values_for(preset, SUB)?;
    let (width_values, state) = linked_width(
        &factory::values_for(preset, WIDTH)?,
        PairRef {
            track: sub_track,
            device: sub,
        },
        &sub_values,
    )?;
    let state = state_edit(width_on, width, state)?;
    Ok((
        OpKind::LinkPair,
        vec![
            params_edit(sub_track, sub, sub_values),
            params_edit(width_track, width, width_values),
            state,
        ],
    ))
}

/// ⛔ **A partner as the face names it** — a Sub a Width may be linked to (its picker's rows),
/// or the device on the other side of a link.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PairCandidate {
    /// Its track, as the page addresses one.
    pub track: String,
    /// The track's name — how a producer chooses.
    pub track_name: String,
    /// The device.
    pub device: String,
}

impl PairCandidate {
    /// `device` on `track`, as the face names it.
    fn of(track: &Track, device: DeviceId) -> Self {
        Self {
            track: track.id.to_string(),
            track_name: track.name.clone(),
            device: device.to_string(),
        }
    }
}

/// ⛔ **What each face shows of the other** (TASK-610): Width's face shades the band Sub makes;
/// Sub's marks Width's bands.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PairView {
    /// Whether this device is linked.
    pub linked: bool,
    /// ⚠ Linked to a Sub that has gone.
    pub gone: bool,
    /// ⛔ The device on the other side, by its ids — never found again by a name two tracks can
    /// share: for a Width, the Sub it is linked to; for a Sub, its first linked Width. `None`
    /// while unlinked, and for a Width whose Sub has gone.
    pub partner: Option<PairCandidate>,
    /// The shared crossover, Hz.
    pub crossover_hz: Option<f64>,
    /// For a Width: the band its Sub generates, low and high, Hz.
    pub sub_band: Option<(f64, f64)>,
    /// For a Sub: its Width's two crossovers and three widths (0–200 %).
    pub width_bands: Option<(f64, f64, [f64; 3])>,
    /// For a Width: every Sub in the project it could be linked to.
    pub candidates: Vec<PairCandidate>,
}

/// The band a Sub generates, from its controls: its Sub 1 range and Sub 2's landing band.
fn band_of(sub: &Device) -> (f64, f64) {
    let freq = value_of(sub, SUB, "sub2_freq").unwrap_or(50.0);
    let width = value_of(sub, SUB, "sub2_width").unwrap_or(1.0);
    let crossover = value_of(sub, SUB, "crossover").unwrap_or(120.0);
    let half = (width / 2.0).exp2();
    (
        (freq / half).max(20.0).min(crossover),
        crossover.max(freq * half),
    )
}

/// ⛔ **The pair as the face of (`track`, `device`) sees it.**
#[must_use]
pub fn view(project: &Project, track: TrackId, device: DeviceId) -> Option<PairView> {
    let held = device_at(project, track, device)?;
    if is_stock(held, WIDTH) {
        let link = linked_sub(held);
        let sub = link.and_then(|link| sub_at(project, link));
        let candidates = project
            .tracks()
            .into_iter()
            .flat_map(|each| {
                each.chain
                    .devices
                    .iter()
                    .filter(|d| is_stock(d, SUB))
                    .map(move |d| PairCandidate::of(each, d.id))
            })
            .collect();
        let partner = link
            .filter(|_| sub.is_some())
            .and_then(|link| Some(PairCandidate::of(project.track(link.track)?, link.device)));
        return Some(PairView {
            linked: link.is_some(),
            gone: link.is_some() && sub.is_none(),
            partner,
            crossover_hz: sub.and_then(|s| value_of(s, SUB, "crossover")),
            sub_band: sub.map(band_of),
            width_bands: None,
            candidates,
        });
    }
    if is_stock(held, SUB) {
        let first = widths_of(project, track, device)
            .into_iter()
            .find_map(|(t, d)| {
                let width_track = project.track(t)?;
                Some((width_track, device_in(width_track, d).ok()?))
            });
        return Some(PairView {
            linked: first.is_some(),
            gone: false,
            partner: first.map(|(t, w)| PairCandidate::of(t, w.id)),
            crossover_hz: value_of(held, SUB, "crossover"),
            sub_band: Some(band_of(held)),
            width_bands: first.map(|(_, w)| {
                let get = |c: &str| value_of(w, WIDTH, c).unwrap_or(0.0);
                (
                    get("crossover1"),
                    get("crossover2"),
                    [get("low_width"), get("mid_width"), get("high_width")],
                )
            }),
            candidates: Vec::new(),
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;
    use wavelyne_project::id::AuthorId;
    use wavelyne_project::template::Template;
    use wavelyne_project::track::{Domain, TrackKind};

    /// A session with one audio track per entry, each holding those stock devices: the session,
    /// the tracks, and each track's devices.
    fn session_with(tracks: &[(&str, &[&str])]) -> (Session, Vec<TrackId>, Vec<Vec<DeviceId>>) {
        let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
        let mut ids = Vec::new();
        let mut devices = Vec::new();
        for (now, (name, types)) in (1..).zip(tracks) {
            let mut track = Track::new(TrackKind::Audio, *name);
            let mut held = Vec::new();
            for type_id in *types {
                let device = stock_device(type_id).expect("on the roster");
                held.push(device.id);
                track.chain.devices.push(device);
            }
            ids.push(track.id);
            devices.push(held);
            session
                .commit(wavelyne_project::ops::add_track(track), now)
                .expect("the track");
        }
        (session, ids, devices)
    }

    fn device(session: &Session, track: TrackId, device: DeviceId) -> &Device {
        device_at(session.project(), track, device).expect("device")
    }

    fn param(session: &Session, track: TrackId, id: DeviceId, type_id: &str, control: &str) -> f64 {
        value_of(device(session, track, id), type_id, control).expect("control")
    }

    /// A gesture as the app commits it: [`follow`] run over it first.
    fn followed(session: &Session, gesture: Gesture) -> Result<Gesture, String> {
        let (kind, mut edits) = gesture;
        follow(session.project(), &mut edits)?;
        Ok((kind, edits))
    }

    /// A knob turned on a face, as the app commits it.
    fn turned(
        session: &Session,
        track: TrackId,
        device: DeviceId,
        type_id: &str,
        control: &str,
        value: f64,
    ) -> Result<Gesture, String> {
        let at = control_index(type_id, control).expect("a control");
        let on = session.project().track(track).expect("track");
        followed(
            session,
            crate::panel::set_param(on, device, at, value).expect("a knob"),
        )
    }

    /// A Sub on `808` and a Width on `Pad`, linked: the session, the two tracks, the Sub, the Width.
    fn linked_pair() -> (Session, [TrackId; 2], DeviceId, DeviceId) {
        let (mut session, tracks, devices) =
            session_with(&[("808", &["sub"]), ("Pad", &["width"])]);
        let (sub, width) = (devices[0][0], devices[1][0]);
        let gesture = link(session.project(), tracks[1], width, tracks[0], sub).expect("it links");
        session.commit(gesture, 10).expect("applied");
        (session, [tracks[0], tracks[1]], sub, width)
    }

    /// ⛔⛔ **Linked across two tracks, by one gesture; the crossover moved on either face moves
    /// both, one undo step each; unlinked, the Width forgets.**
    #[test]
    fn the_pair_links_across_tracks_and_moves_as_one() {
        let (mut session, tracks, devices) =
            session_with(&[("808", &["sub"]), ("Pad", &["width"])]);
        let (sub, width) = (devices[0][0], devices[1][0]);
        let gesture = link(session.project(), tracks[1], width, tracks[0], sub).expect("it links");
        assert_eq!(gesture.0, OpKind::LinkPair);
        session.commit(gesture, 10).expect("applied");
        assert_eq!(param(&session, tracks[1], width, WIDTH, "link"), 1.0);
        assert_eq!(
            param(&session, tracks[1], width, WIDTH, "crossover1"),
            120.0
        );
        assert_eq!(
            widths_of(session.project(), tracks[0], sub),
            vec![(tracks[1], width)]
        );

        // The Sub's crossover moves the Width's.
        let moved = turned(&session, tracks[0], sub, SUB, "crossover", 90.0).expect("moved");
        assert_eq!(moved.1.len(), 2, "one gesture, both devices");
        session.commit(moved, 11).expect("applied");
        assert_eq!(param(&session, tracks[1], width, WIDTH, "crossover1"), 90.0);
        // The Width's moves the Sub's, held to the Sub's range.
        let moved = turned(&session, tracks[1], width, WIDTH, "crossover1", 900.0).expect("moved");
        assert_eq!(
            moved.1.len(),
            2,
            "one gesture, both devices, each written once"
        );
        session.commit(moved, 12).expect("applied");
        // ⚠ 150 Hz, the shared crossover's top since 2026-12-05 (no live patent: nothing held
        // back from a widening above 150 Hz).
        assert_eq!(param(&session, tracks[0], sub, SUB, "crossover"), 150.0);
        assert_eq!(
            param(&session, tracks[1], width, WIDTH, "crossover1"),
            150.0
        );
        // ⚠ One undo puts BOTH devices back — and to where the first move began: two moves of the
        // one shared control in a row coalesce into one step, as a knob's drag does.
        session.undo(13).expect("undone");
        assert_eq!(param(&session, tracks[0], sub, SUB, "crossover"), 120.0);
        assert_eq!(
            param(&session, tracks[1], width, WIDTH, "crossover1"),
            120.0
        );

        let gesture = unlink(session.project(), tracks[1], width).expect("unlinks");
        session.commit(gesture, 14).expect("applied");
        assert_eq!(param(&session, tracks[1], width, WIDTH, "link"), 0.0);
        assert!(widths_of(session.project(), tracks[0], sub).is_empty());
        // Unlinked, the Sub's crossover moves the Sub alone.
        let moved = turned(&session, tracks[0], sub, SUB, "crossover", 60.0).expect("moved");
        assert_eq!(moved.1.len(), 1);
    }

    /// ⛔ A pasted recipe is a whole-track write (`chain::set_params`): a linked Sub's crossover
    /// moved by one carries to its Width as the same gesture, and a linked Width's moves its Sub.
    #[test]
    fn a_whole_track_write_that_moves_the_crossover_carries_it_across() {
        let (mut session, tracks, sub, width) = linked_pair();
        let at = control_index(SUB, "crossover").expect("a crossover");
        let mut values = registry::find(SUB)
            .expect("Sub")
            .completed(&device(&session, tracks[0], sub).params);
        values[at] = 80.0;
        let recipe = chain::set_params(
            session.project().track(tracks[0]).expect("track"),
            sub,
            values,
        )
        .expect("a recipe");
        let gesture = followed(&session, recipe).expect("followed");
        assert_eq!(gesture.1.len(), 2, "the track, and the Width's crossover");
        assert!(!wavelyne_project::sync::writes_a_place_twice(&gesture.1));
        session.commit(gesture, 11).expect("applied");
        assert_eq!(param(&session, tracks[0], sub, SUB, "crossover"), 80.0);
        assert_eq!(param(&session, tracks[1], width, WIDTH, "crossover1"), 80.0);
        session.undo(12).expect("undone");
        assert_eq!(
            param(&session, tracks[1], width, WIDTH, "crossover1"),
            120.0,
            "one undo puts both back"
        );

        // And from the Width's side, held to the Sub's range.
        let at = control_index(WIDTH, "crossover1").expect("a crossover");
        let mut values = registry::find(WIDTH)
            .expect("Width")
            .completed(&device(&session, tracks[1], width).params);
        values[at] = 900.0;
        let recipe = chain::set_params(
            session.project().track(tracks[1]).expect("track"),
            width,
            values,
        )
        .expect("a recipe");
        session
            .commit(followed(&session, recipe).expect("followed"), 13)
            .expect("applied");
        // ⚠ 150 Hz, the shared crossover's top since 2026-12-05 (no live patent: nothing held
        // back from a widening above 150 Hz).
        assert_eq!(param(&session, tracks[0], sub, SUB, "crossover"), 150.0);
        assert_eq!(
            param(&session, tracks[1], width, WIDTH, "crossover1"),
            150.0
        );
    }

    /// ⛔ A Sub preset with a crossover of its own lands with it — and its Width follows.
    #[test]
    fn a_sub_presets_crossover_lands_and_its_width_follows() {
        let (mut session, tracks, sub, width) = linked_pair();
        let index = factory::presets(SUB)
            .iter()
            .position(|entry| entry.name == "Bass Muddy Rebuild")
            .expect("the preset");
        let gesture = factory::apply_preset(
            session.project().track(tracks[0]).expect("track"),
            sub,
            index,
        )
        .expect("a preset");
        session
            .commit(followed(&session, gesture).expect("followed"), 11)
            .expect("applied");
        assert_eq!(param(&session, tracks[0], sub, SUB, "crossover"), 100.0);
        assert_eq!(
            param(&session, tracks[1], width, WIDTH, "crossover1"),
            100.0
        );

        // ⚠ A Width preset keeps the link and the shared crossover.
        let gesture =
            factory::apply_preset(session.project().track(tracks[1]).expect("track"), width, 0)
                .expect("a preset");
        session
            .commit(followed(&session, gesture).expect("followed"), 12)
            .expect("applied");
        assert_eq!(param(&session, tracks[1], width, WIDTH, "link"), 1.0);
        assert_eq!(
            param(&session, tracks[1], width, WIDTH, "crossover1"),
            100.0
        );
        assert_eq!(
            widths_of(session.project(), tracks[0], sub),
            vec![(tracks[1], width)]
        );
    }

    /// ⛔ Link switched off on the panel forgets the Sub, as the same gesture; switched on with no
    /// Sub named, the gesture is refused in words.
    #[test]
    fn link_off_forgets_the_sub_and_link_on_with_none_named_is_refused() {
        let (mut session, tracks, sub, width) = linked_pair();
        let gesture = turned(&session, tracks[1], width, WIDTH, "link", 0.0).expect("off");
        assert!(gesture
            .1
            .iter()
            .any(|edit| matches!(edit.target, Target::DeviceState { .. })));
        session.commit(gesture, 11).expect("applied");
        assert_eq!(decode(&device(&session, tracks[1], width).state), None);
        assert!(widths_of(session.project(), tracks[0], sub).is_empty());
        let seen = view(session.project(), tracks[1], width).expect("the Width's view");
        assert!(!seen.linked && !seen.gone && seen.partner.is_none());

        assert_eq!(
            turned(&session, tracks[1], width, WIDTH, "link", 1.0)
                .err()
                .as_deref(),
            Some(LINK_NAMES_ITS_SUB)
        );
    }

    /// ⛔ A gesture that reaches no Sub and no Width is handed back exactly as it came.
    #[test]
    fn a_gesture_reaching_neither_device_is_left_alone() {
        let (mut session, tracks, devices) = session_with(&[
            ("808", &["sub"]),
            ("Pad", &["width"]),
            ("Bus", &["limiter"]),
        ]);
        let gesture = link(
            session.project(),
            tracks[1],
            devices[1][0],
            tracks[0],
            devices[0][0],
        )
        .expect("it links");
        session.commit(gesture, 10).expect("applied");
        let renamed = wavelyne_project::ops::rename_track(tracks[0], "Kick");
        let (_, mut edits) = renamed.clone();
        follow(session.project(), &mut edits).expect("followed");
        assert_eq!(edits, renamed.1);

        let on = session.project().track(tracks[2]).expect("track");
        let knob = crate::panel::set_param(on, devices[2][0], 0, -3.0).expect("a knob");
        let (_, mut edits) = knob.clone();
        follow(session.project(), &mut edits).expect("followed");
        assert_eq!(edits, knob.1);
        let whole = chain::set_enabled(on, devices[2][0], false).expect("a bypass");
        let (_, mut edits) = whole.clone();
        follow(session.project(), &mut edits).expect("followed");
        assert_eq!(edits, whole.1);
    }

    /// ⛔ A pair preset on a pair that shares one track sets BOTH devices: each is written at its
    /// own grain, so the Width's write cannot put the Sub's old controls back.
    #[test]
    fn a_pair_preset_on_one_track_sets_both() {
        let (mut session, tracks, _) = session_with(&[("Bass", &[])]);
        let track = session.project().track(tracks[0]).expect("track").clone();
        session
            .commit(insert_pair(&track, 0).expect("inserted"), 10)
            .expect("applied");
        let chain = &session
            .project()
            .track(tracks[0])
            .expect("track")
            .chain
            .devices;
        let (sub, width) = (chain[0].id, chain[1].id);
        let gesture = apply_pair_preset(session.project(), tracks[0], sub, tracks[0], width, 1)
            .expect("a pair preset");
        assert!(!wavelyne_project::sync::writes_a_place_twice(&gesture.1));
        session
            .commit(followed(&session, gesture).expect("followed"), 11)
            .expect("applied");
        assert_eq!(param(&session, tracks[0], sub, SUB, "crossover"), 140.0);
        assert_eq!(
            param(&session, tracks[0], width, WIDTH, "crossover1"),
            140.0
        );
        assert_eq!(
            linked_sub(device(&session, tracks[0], width)),
            Some(PairRef {
                track: tracks[0],
                device: sub
            })
        );
    }

    /// ⛔⛔ **INSERT THE PAIR NEVER LANDS AHEAD OF THE TRACK'S INSTRUMENT** — found by the release
    /// window's probe (`probe-m11`): the browser's key asks for the place its window's rack store
    /// names, which can be empty — 0 — and the pair, two audio effects, was refused there on any
    /// track with an instrument ("AudioBeforeInstrument"). ⛔ It goes no earlier than the first
    /// place an audio effect may take; a place among the effects is kept.
    #[test]
    fn insert_the_pair_never_lands_ahead_of_the_tracks_instrument() {
        let (session, tracks, _) = session_with(&[("Keys", &["sub"])]);
        let mut track = session.project().track(tracks[0]).expect("track").clone();
        // ⚠ A MIDI track whose first device is an instrument, as a hosted synth or a factory
        // one is.
        track.kind = TrackKind::Midi;
        track.chain.devices[0].domain = Domain::Instrument;
        let gesture =
            insert_pair(&track, 0).expect("⛔ the pair was refused ahead of the instrument");
        let mut session = session;
        session.commit(gesture, 10).expect("applied");
        let chain = &session
            .project()
            .track(tracks[0])
            .expect("track")
            .chain
            .devices;
        assert_eq!(chain.len(), 3);
        assert_eq!(
            chain[0].domain,
            Domain::Instrument,
            "the instrument stays first"
        );
        assert!(is_stock(&chain[1], SUB) && is_stock(&chain[2], WIDTH));
    }

    #[test]
    fn insert_the_pair_is_one_gesture_and_they_come_in_linked() {
        let (mut session, tracks, _) = session_with(&[("Bass", &[])]);
        let track = session.project().track(tracks[0]).expect("track").clone();
        let gesture = followed(&session, insert_pair(&track, 0).expect("inserted")).expect("ok");
        assert_eq!(
            gesture.1.len(),
            1,
            "the one track write, nothing added to it"
        );
        session.commit(gesture, 10).expect("applied");
        let chain = session
            .project()
            .track(tracks[0])
            .expect("track")
            .chain
            .devices
            .clone();
        assert_eq!(chain.len(), 2);
        assert!(is_stock(&chain[0], SUB) && is_stock(&chain[1], WIDTH));
        assert_eq!(
            decode(&chain[1].state),
            Some(PairRef {
                track: tracks[0],
                device: chain[0].id
            })
        );
        let seen = view(session.project(), tracks[0], chain[0].id).expect("the Sub's view");
        assert!(seen.linked && seen.width_bands.is_some());
        assert_eq!(
            seen.partner.map(|partner| partner.device),
            Some(chain[1].id.to_string()),
            "a Sub's partner is its Width"
        );
        session.undo(11).expect("undone");
        assert!(
            session
                .project()
                .track(tracks[0])
                .expect("track")
                .chain
                .devices
                .is_empty(),
            "one undo takes both out"
        );
    }

    #[test]
    fn a_link_reads_back_and_a_block_that_is_not_one_is_no_link() {
        let (_, tracks, devices) = session_with(&[("808", &["sub"])]);
        let link = PairRef {
            track: tracks[0],
            device: devices[0][0],
        };
        assert_eq!(decode(&encode(link)), Some(link));
        assert_eq!(decode(&[]), None);
        assert_eq!(decode(b"wavelyne-pair:1:{not json"), None);
        assert_eq!(decode(&[0xff, 0xfe]), None);
    }

    #[test]
    fn a_width_whose_sub_has_gone_says_so() {
        let (mut session, tracks, sub, width) = linked_pair();
        let track = session.project().track(tracks[0]).expect("track").clone();
        session
            .commit(chain::remove_device(&track, sub).expect("removed"), 11)
            .expect("applied");
        let seen = view(session.project(), tracks[1], width).expect("the Width's view");
        assert!(seen.linked && seen.gone);
        assert_eq!(seen.crossover_hz, None);
        assert_eq!(seen.partner, None);
    }

    /// The Sub and the Width on `track`, as the project holds them.
    fn pair_on(session: &Session, track: TrackId) -> (DeviceId, DeviceId) {
        let devices = &session.project().track(track).expect("track").chain.devices;
        let find = |type_id| {
            devices
                .iter()
                .find(|held| is_stock(held, type_id))
                .map(|held| held.id)
                .expect("the pair")
        };
        (find(SUB), find(WIDTH))
    }

    /// The track a gesture brought in: the one the session holds that `before` did not.
    fn new_track(session: &Session, before: &[TrackId]) -> TrackId {
        session
            .project()
            .tracks()
            .into_iter()
            .map(|each| each.id)
            .find(|id| !before.contains(id))
            .expect("a new track")
    }

    /// 'Bass' holding *Insert the pair*, committed as the app commits it: the session, the track,
    /// its Sub and its Width.
    fn bass_with_the_pair(more: &[(&str, &[&str])]) -> (Session, Vec<TrackId>, DeviceId, DeviceId) {
        let mut tracks: Vec<(&str, &[&str])> = vec![("Bass", &[])];
        tracks.extend_from_slice(more);
        let (mut session, ids, _) = session_with(&tracks);
        let track = session.project().track(ids[0]).expect("track").clone();
        let gesture = followed(&session, insert_pair(&track, 0).expect("inserted")).expect("ok");
        session.commit(gesture, 10).expect("applied");
        let (sub, width) = pair_on(&session, ids[0]);
        (session, ids, sub, width)
    }

    /// ⛔⛔ **A cloned track's pair is its own** — the copy's Width is linked to the copy's Sub, and
    /// each Sub's crossover moves only its own Width. ▶ The copy's Width came in still linked to
    /// the ORIGINAL's Sub (`playlist::clone_track` gives every device a new id and copies the
    /// Width's state byte for byte): the copy's Sub moved no Width, and the original's moved both.
    #[test]
    fn a_cloned_tracks_width_is_linked_to_the_clones_own_sub() {
        let (mut session, tracks, sub, width) = bass_with_the_pair(&[]);
        let before: Vec<TrackId> = session.project().tracks().iter().map(|t| t.id).collect();
        let clone = crate::playlist::clone_track(session.project(), &tracks[0].to_string())
            .expect("a clone");
        session
            .commit(followed(&session, clone).expect("followed"), 11)
            .expect("applied");
        let copy = new_track(&session, &before);
        let (copy_sub, copy_width) = pair_on(&session, copy);
        assert_eq!(
            linked_sub(device(&session, copy, copy_width)),
            Some(PairRef {
                track: copy,
                device: copy_sub
            }),
            "the clone's Width is linked to the clone's Sub"
        );
        assert_eq!(
            widths_of(session.project(), tracks[0], sub),
            vec![(tracks[0], width)]
        );
        assert_eq!(
            widths_of(session.project(), copy, copy_sub),
            vec![(copy, copy_width)]
        );

        // Each Sub moves its own Width, and only its own.
        let moved = turned(&session, copy, copy_sub, SUB, "crossover", 90.0).expect("moved");
        session.commit(moved, 12).expect("applied");
        assert_eq!(param(&session, copy, copy_width, WIDTH, "crossover1"), 90.0);
        assert_eq!(
            param(&session, tracks[0], width, WIDTH, "crossover1"),
            120.0
        );
        let moved = turned(&session, tracks[0], sub, SUB, "crossover", 70.0).expect("moved");
        session.commit(moved, 13).expect("applied");
        assert_eq!(param(&session, tracks[0], width, WIDTH, "crossover1"), 70.0);
        assert_eq!(param(&session, copy, copy_width, WIDTH, "crossover1"), 90.0);
    }

    /// ⛔ **A Width linked to a Sub on another track, cloned, is that Sub's second Width** — even
    /// when its own track holds a Sub of its own, which the copy brings in beside it.
    #[test]
    fn a_cloned_width_linked_across_tracks_stays_with_that_sub() {
        let (mut session, tracks, devices) =
            session_with(&[("808", &["sub"]), ("Pad", &["sub", "width"])]);
        let (sub, width) = (devices[0][0], devices[1][1]);
        let gesture = link(session.project(), tracks[1], width, tracks[0], sub).expect("it links");
        session.commit(gesture, 10).expect("applied");
        let before: Vec<TrackId> = session.project().tracks().iter().map(|t| t.id).collect();
        let clone = crate::playlist::clone_track(session.project(), &tracks[1].to_string())
            .expect("a clone");
        session
            .commit(followed(&session, clone).expect("followed"), 11)
            .expect("applied");
        let copy = new_track(&session, &before);
        let (_, copy_width) = pair_on(&session, copy);
        assert_eq!(
            widths_of(session.project(), tracks[0], sub),
            vec![(tracks[1], width), (copy, copy_width)],
            "the 808's Sub has two Widths"
        );
    }

    /// ⛔⛔ **A recalled chain's pair is its own** — a chain saved with the pair and recalled onto
    /// another track comes in linked to the Sub it brought, not the one it was saved beside.
    #[test]
    fn a_recalled_chain_brings_its_pair_in_linked_to_its_own_sub() {
        let (mut session, tracks, sub, width) = bass_with_the_pair(&[("Bass Two", &[])]);
        let saved = wavelyne_project::chain_preset::save(
            "Low end",
            &session.project().track(tracks[0]).expect("track").chain,
            &|_| None,
        );
        let loaded = wavelyne_project::chain_preset::load(&saved, &|_| None).expect("it loads");
        let recall = chain::replace_chain(
            session.project().track(tracks[1]).expect("track"),
            loaded.chain,
        )
        .expect("recalled");
        session
            .commit(followed(&session, recall).expect("followed"), 11)
            .expect("applied");
        let (recalled_sub, recalled_width) = pair_on(&session, tracks[1]);
        assert_eq!(
            linked_sub(device(&session, tracks[1], recalled_width)),
            Some(PairRef {
                track: tracks[1],
                device: recalled_sub
            }),
            "the recalled Width is linked to the recalled Sub"
        );
        assert_eq!(
            widths_of(session.project(), tracks[0], sub),
            vec![(tracks[0], width)]
        );

        // And recalled over the very track it was saved from, it is linked to the Sub it brought.
        let recall = chain::replace_chain(
            session.project().track(tracks[0]).expect("track"),
            wavelyne_project::chain_preset::load(&saved, &|_| None)
                .expect("it loads")
                .chain,
        )
        .expect("recalled");
        session
            .commit(followed(&session, recall).expect("followed"), 12)
            .expect("applied");
        let (again_sub, again_width) = pair_on(&session, tracks[0]);
        assert_eq!(
            widths_of(session.project(), tracks[0], again_sub),
            vec![(tracks[0], again_width)]
        );
    }
}
