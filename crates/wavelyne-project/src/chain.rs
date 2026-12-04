//! ⛔ **The device chain, as operations** — TASK-071A.
//!
//! The *model* has been right since Phase 0: [`crate::track::Track::chain`] is
//! an ordered `[Device]`, each carrying `enabled`, `state`, `params`,
//! `presetName` and `latencySamples`. What did not exist was a way for a
//! producer to **change** it. This module is that, and
//! `src/components/devices/` is what draws it.
//!
//! ## ⛔ Every gesture here is one operation, so every gesture is one undo
//!
//! ⚠ **A device chain is not a `TrackField`.** That list is deliberately only
//! the scalars a producer drags — a fader move is not rare and a whole-track
//! value costs more bytes. Anything compound replaces the whole [`Track`]
//! through `Target::Track`, and `op.rs` says so. So each function here builds
//! the track it wants and hands it to [`crate::ops::replace_track`].
//!
//! ⛔ **Which is exactly what makes Remove one undo step that restores the
//! device WITH ITS STATE.** The `before` of a whole-track edit is the whole
//! previous track, `Device::state` and all. Losing an hour of tweaking to a
//! mis-click is not acceptable, and the model was arranged to make it
//! impossible rather than to make it recoverable.
//!
//! ## ⛔ § 2.4a: `Note* Instrument? Audio*`, and the drop target says why
//!
//! [`DeviceChain::is_valid`] is the rule and `Project::apply` refuses anything
//! that breaks it — so an invalid chain cannot reach the scheduler or the file.
//! ⚠ That is a *guard*, not an interface: a drop that is silently refused is § F-34's
//! complaint exactly. [`refusal_at`] is what the drop target asks so it can say
//! **"an arpeggiator cannot go after the instrument"** instead of shrugging.
//!
//! ## ⚠ Bypass is not remove, and the difference is the latency
//!
//! [`set_enabled`] writes `Device.enabled` and nothing else. ⛔ The device stays
//! **loaded** and its latency stays in the compensation graph, because a bypass
//! that changed the track's delay would move every other track relative to it.
//! That is the difference a producer notices, and it is why
//! `DeviceChain::latency_samples` deliberately counts only enabled devices while
//! `wavelyne_audio::mixer::Channel::device_latency` is fed from the *chain*, not
//! from the enabled subset — see `a_bypassed_device_keeps_its_place_in_the_delay`.

use crate::id::DeviceId;
use crate::op::{OpKind, Target, Value};
use crate::ops::{replace_track, Gesture};
use crate::track::{Device, DeviceChain, Domain, Track, TrackKind, MAX_CHAIN_LENGTH};

/// Why a device may not go where it was dropped.
///
/// ⛔ **Every variant is a sentence a drop target can show.** § F-34: a control
/// that will not accept something explains why.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// A note device after the instrument.
    #[error("a note device has to come before the instrument")]
    NoteAfterInstrument,
    /// A note device after an audio effect.
    #[error("a note device has to come before the audio effects")]
    NoteAfterAudio,
    /// ⛔ A second instrument, as an **insertion**.
    ///
    /// ⚠ **Not what the rack shows.** Dropping a second instrument is a *swap*
    /// and is never refused — see [`drop_refusal_at`]. This variant is the
    /// answer to `inserted`'s question, which is a different one, and it is what
    /// keeps `refusal_at` in step with `DeviceChain::is_valid`.
    #[error("a track has one instrument, and this one already has it")]
    SecondInstrument,
    /// An instrument after an audio effect.
    #[error("the instrument has to come before the audio effects")]
    InstrumentAfterAudio,
    /// ⛔ An instrument before a note device.
    ///
    /// ⚠ **The gap `refusal_at` used to approve.** `DeviceChain::is_valid`
    /// rejects `[Instrument, Note]`, so the rack lit the gap, `add_device`
    /// built the chain and `Project::apply` refused it — which is the silently
    /// refused drop this whole type exists to prevent.
    #[error("a note device has to come before the instrument")]
    InstrumentBeforeNote,
    /// An audio effect before the notes or the instrument.
    ///
    /// ⚠ Separate from [`Self::InstrumentAfterAudio`], which describes the
    /// *opposite* situation. Showing that sentence here was a drop target
    /// explaining the wrong rule.
    #[error("an audio effect has to come after the instrument")]
    AudioBeforeInstrument,
    /// An index past the end of the chain.
    #[error("there is no position {index} in a chain of {length}")]
    NoSuchPosition {
        /// Where the drop was.
        index: usize,
        /// How long the chain is.
        length: usize,
    },
    /// The device is not in this chain.
    #[error("that device is not on this track")]
    NoSuchDevice,
    /// The chain is already at [`crate::track::MAX_CHAIN_LENGTH`].
    #[error("{limit} devices is as long as a chain gets")]
    ChainTooLong {
        /// How many are allowed.
        limit: usize,
    },
    /// ⛔⛔ **An instrument or a note device on an AUDIO track.**
    ///
    /// ▶ Owner: *"you should only be able to add instruments to MIDI lanes,
    /// right, not to audio lanes, like Vocals"*. Correct, and nothing enforced
    /// it: every other variant here is about the **order** of a chain, and not
    /// one of them looks at what kind of track it is.
    ///
    /// ⚠ **An instrument on an audio track is silent and looks broken.** A
    /// recorded vocal is audio arriving from a clip; an instrument makes sound
    /// from notes, and an audio track has no notes to give it. The producer
    /// sees a device that renders nothing and no reason why.
    #[error("an instrument or a note device needs a MIDI track, not an audio one")]
    NeedsAMidiTrack,
}

/// ⛔ **Why a device of this domain may not be dropped at `index`** — or `None`
/// if it may.
///
/// ⚠ `index` is a *gap*, not a device: `0` is before everything and
/// `chain.devices.len()` is after everything, which is what a drop between two
/// cards means.
///
/// ⛔⛔ **`pub(crate)`, AND THAT IS THE FIX RATHER THAN THE DOC COMMENT.** Its
/// two callers outside this crate were the rack, and both were the bug: the
/// rack must ask [`drop_refusal_at`], which knows a second instrument is a swap.
/// Prose asking the next caller to pick the right one is a weaker gate than not
/// offering the wrong one.
#[must_use]
pub(crate) fn refusal_at(chain: &DeviceChain, domain: Domain, index: usize) -> Option<Refusal> {
    let length = chain.devices.len();
    if index > length {
        return Some(Refusal::NoSuchPosition { index, length });
    }
    let before = &chain.devices[..index];
    let after = &chain.devices[index..];
    match domain {
        Domain::Note => {
            if before
                .iter()
                .any(|device| device.domain == Domain::Instrument)
            {
                Some(Refusal::NoteAfterInstrument)
            } else if before.iter().any(|device| device.domain == Domain::Audio) {
                Some(Refusal::NoteAfterAudio)
            } else {
                None
            }
        }
        Domain::Instrument => {
            // ⚠ **An INSERTION of a second instrument is invalid**, and saying so
            // is what keeps this function in step with `DeviceChain::is_valid`.
            // The rack does not ask this question — see `drop_refusal_at`.
            if chain.instrument_index().is_some() {
                Some(Refusal::SecondInstrument)
            } else if before.iter().any(|device| device.domain == Domain::Audio) {
                Some(Refusal::InstrumentAfterAudio)
            } else if after.iter().any(|device| device.domain == Domain::Note) {
                // ⛔ **The arm that was missing.** Every other branch looks at
                // what is behind the gap; an instrument also has to look at
                // what is *ahead* of it, because a note device after it is the
                // one ordering `is_valid` rejects — and the rack was lighting
                // that gap.
                Some(Refusal::InstrumentBeforeNote)
            } else {
                None
            }
        }
        Domain::Audio => {
            // ⚠ An audio effect may go anywhere *after* the notes and the
            // instrument, and nowhere before them.
            if after.iter().any(|device| device.domain != Domain::Audio) {
                Some(Refusal::AudioBeforeInstrument)
            } else {
                None
            }
        }
    }
}

/// ⛔⛔ **WHY A DROP AT `index` WOULD BE REFUSED — THE RACK'S QUESTION.**
///
/// ▶ **Not the same question as [`refusal_at`], and that is the whole point.**
/// `refusal_at` answers *"may this be INSERTED here"*, which has to agree with
/// `DeviceChain::is_valid` or the rack lights a gap the model then rejects. A
/// second instrument is not an insertion at all: [`add_device`] **replaces** the
/// one already there, at its index, ignoring `index` entirely. So the drop is
/// always acceptable, and every gap means the same thing.
///
/// ⛔⛔ **The two disagreed, and the owner asked twice.** *"if you have one
/// plugin in the device rack, then another plugin should replace it like ableton
/// does"*, then *"did you ensure that adding a vst when one already exists
/// replaces it like Ableton does, like i asked?"* — because `add_device`
/// replaced while the rack, driven by `refusal_at`, greyed out every gap and
/// said *"a track has one instrument, and this one already has it"*. The replace
/// was built and correct and **unreachable by dragging**.
#[must_use]
pub fn drop_refusal_at(chain: &DeviceChain, domain: Domain, index: usize) -> Option<Refusal> {
    if domain == Domain::Instrument
        && index <= chain.devices.len()
        && chain.instrument_index().is_some()
    {
        return None;
    }
    refusal_at(chain, domain, index)
}

/// Every gap a device of this domain may be dropped into.
///
/// ⚠ What the rack highlights while a drag is in flight. A drop target that
/// lights up and then refuses is worse than one that never lit — which is why
/// this asks [`drop_refusal_at`] and not [`refusal_at`].
#[must_use]
pub fn droppable_positions(chain: &DeviceChain, domain: Domain) -> Vec<usize> {
    (0..=chain.devices.len())
        .filter(|index| drop_refusal_at(chain, domain, *index).is_none())
        .collect()
}

/// A chain with `device` inserted at `index`.
///
/// # Errors
/// [`Refusal`], naming which rule was broken.
pub fn inserted(chain: &DeviceChain, device: Device, index: usize) -> Result<DeviceChain, Refusal> {
    check_insertion(chain, device.domain, index)?;
    let mut next = chain.clone();
    next.devices.insert(index, device);
    Ok(next)
}

/// Whether a device of `domain` may be inserted at `index`: the length bound
/// first, then § 2.4a's ordering. ⚠ The one check [`inserted`] and
/// [`add_device`] both make.
fn check_insertion(chain: &DeviceChain, domain: Domain, index: usize) -> Result<(), Refusal> {
    if chain.devices.len() >= MAX_CHAIN_LENGTH {
        return Err(Refusal::ChainTooLong {
            limit: MAX_CHAIN_LENGTH,
        });
    }
    refusal_at(chain, domain, index).map_or(Ok(()), Err)
}

/// A chain with the device at `id` taken out, and the device itself.
///
/// ⛔ **The device comes back with it.** That is what makes Remove one undo step
/// that restores an hour of tweaking.
#[must_use]
pub fn removed(chain: &DeviceChain, id: DeviceId) -> Option<(DeviceChain, Device)> {
    let index = chain.devices.iter().position(|device| device.id == id)?;
    let mut next = chain.clone();
    let device = next.devices.remove(index);
    Some((next, device))
}

/// A chain with the device at `id` moved to the gap at `to`.
///
/// # Errors
/// [`Refusal::NoSuchDevice`], or whichever § 2.4a rule the move would break.
pub fn moved(chain: &DeviceChain, id: DeviceId, to: usize) -> Result<DeviceChain, Refusal> {
    let mut next = chain.clone();
    move_within(&mut next, id, to)?;
    Ok(next)
}

/// [`moved`], in place. ⚠ A refusal leaves `chain` without the device — every
/// caller edits a copy and throws it away on an error.
fn move_within(chain: &mut DeviceChain, id: DeviceId, to: usize) -> Result<(), Refusal> {
    let from = chain
        .devices
        .iter()
        .position(|device| device.id == id)
        .ok_or(Refusal::NoSuchDevice)?;
    let device = chain.devices.remove(from);
    // ⚠ The target gap shifts when the device is taken out from before it.
    let target = if to > from { to - 1 } else { to };
    if let Some(refusal) = refusal_at(chain, device.domain, target) {
        return Err(refusal);
    }
    chain.devices.insert(target, device);
    Ok(())
}

/// A chain with one device switched on or off.
///
/// ⛔ **The device stays loaded and its latency stays in the graph.** See the
/// module header.
#[must_use]
pub fn with_enabled(chain: &DeviceChain, id: DeviceId, enabled: bool) -> Option<DeviceChain> {
    let index = chain.devices.iter().position(|device| device.id == id)?;
    let mut next = chain.clone();
    next.devices[index].enabled = enabled;
    Some(next)
}

/// A chain with one device's opaque state replaced.
#[must_use]
pub fn with_state(chain: &DeviceChain, id: DeviceId, state: Vec<u8>) -> Option<DeviceChain> {
    let index = chain.devices.iter().position(|device| device.id == id)?;
    let mut next = chain.clone();
    next.devices[index].state = state;
    Some(next)
}

/// A chain with one device's reported latency replaced.
///
/// ⚠ Written back into the project because a plugin's latency can change while
/// it is loaded — a preset that switches to linear phase — and the *file* has to
/// carry it so a machine without the plugin still compensates for the delay it
/// had. That is what makes a missing-plugin placeholder keep the mix aligned.
#[must_use]
pub fn with_latency(chain: &DeviceChain, id: DeviceId, samples: u32) -> Option<DeviceChain> {
    let index = chain.devices.iter().position(|device| device.id == id)?;
    let mut next = chain.clone();
    next.devices[index].latency_samples = samples;
    Some(next)
}

/// ⛔ **The most controls one device may have.**
///
/// ⛔ **A bound against untrusted input, NOT a product limit** — the same
/// distinction [`MAX_CHAIN_LENGTH`] draws. A `.wavelyne` file is untrusted (§ 2.7)
/// and a whole-device list arrives in one piece (`set_params`, a whole track), so
/// without this an operation carrying four billion controls is an allocation of
/// thirty-two gigabytes. ⚠ A single-control write no longer grows the list at
/// all — CRAPP5. ⚠ The widest panel in the roster has twenty controls.
///
/// ▶ 256 → 1,024 on 2026-11-12 (Phase M14, TASK-661): Wavelyne Wavetable is a flagship synth whose
/// eight builders' blocks pass 256 controls between them (`wavelyne_wavetable::params`). Still
/// a bound: a list past it is 8 KiB, refused.
pub const MAX_DEVICE_PARAMS: usize = 1_024;

/// ⛔ **The most bytes a stock device keeps as its own data** — TASK-378's
/// drawn envelopes (`Target::DeviceState`). ⚠ The LARGEST any stock device's
/// own reader takes: Wavelyne Shaper's drawn curves, 512 KiB
/// (`wavelyne_dsp::devices::shaper::state::MAX_STATE_BYTES`; the envelopes'
/// reader takes 64 KiB). It was 64 KiB until 2026-11-15, which turned a busy
/// Shaper drawing away though the device reads it whole. ⚠ So this is the
/// edge's bound against a file or a peer claiming megabytes, not each
/// device's: a block between a device's own limit and this one is refused by
/// that device's reader (`StockDevice::load_state`), never trusted. A hosted
/// plugin's state is not written through this target and is not bound by it.
/// ⛔ R3-1: held wherever a stock device arrives — this target, and a whole
/// track or chain (`Project`'s `check_chain`) — since its state now crosses a
/// room (`Device::shared`). `the_project_holds_every_stock_devices_data` (in
/// `wavelyne-app`) pins it at or above every reader's limit.
pub const MAX_DEVICE_STATE: usize = 512 * 1024;

/// ⚠ The stock device `id` in `track`'s chain, or `None` — the one device the
/// two device-grained doors below open on.
fn stock_device(track: &Track, id: DeviceId) -> Option<&Device> {
    track
        .chain
        .devices
        .iter()
        .find(|device| device.id == id)
        .filter(|device| device.kind.is_stock())
}

/// ⛔⛔ **A STOCK DEVICE'S OWN DATA, REPLACED — one edit, the device's grain**
/// (TASK-378). ⚠ Not [`set_state`], a hosted plugin's blob written with its
/// whole track: this one touches the device and nothing else. The block is the
/// device's to read; this only addresses it. ⚠ `None` when the device is not
/// in the chain or the block is past [`MAX_DEVICE_STATE`].
///
/// ⛔⛔ **And `None` for a hosted plugin** — R3-1, the M3 review of 2026-10-31.
/// ▶ It built this edit for any kind, and `Value::State` crosses a room whole
/// (`Value::shared`), so a plugin's vendor blob could be written through the
/// one door SEC-R1's strip does not stand in. `Project::apply` refuses the
/// same edit from a file or a peer that skipped this.
#[must_use]
pub fn set_device_state(track: &Track, id: DeviceId, state: Vec<u8>) -> Option<crate::op::Edit> {
    if state.len() > MAX_DEVICE_STATE || stock_device(track, id).is_none() {
        return None;
    }
    Some(crate::ops::edit(
        Target::DeviceState {
            track: track.id,
            device: id,
        },
        Value::State(state),
    ))
}

/// ⛔ **The most sample slots a device keeps** — TASK-380D. ⚠ Wavelyne Multisampler, the
/// widest, has 64; a `.wavelyne` claiming more is refused, not allocated.
pub const MAX_DEVICE_SAMPLES: usize = 128;

/// ⛔⛔ **THE FILES A STOCK DEVICE PLAYS, REPLACED — one edit, the device's
/// grain** (TASK-380D, `Target::DeviceSamples`). ⚠ `None` when the device is
/// not in the chain, is not a stock device (R3-1 — a hosted plugin's files are
/// its own business), or the list is past [`MAX_DEVICE_SAMPLES`]; every source
/// named is checked against the project on apply.
#[must_use]
pub fn set_device_samples(
    track: &Track,
    id: DeviceId,
    samples: Vec<Option<crate::id::AudioSourceId>>,
) -> Option<crate::op::Edit> {
    if samples.len() > MAX_DEVICE_SAMPLES || stock_device(track, id).is_none() {
        return None;
    }
    Some(crate::ops::edit(
        Target::DeviceSamples {
            track: track.id,
            device: id,
        },
        Value::Samples(samples),
    ))
}

// ─────────────────────────────────────────────────────────────────────────────
// Gestures
// ─────────────────────────────────────────────────────────────────────────────

/// Put a device into a track's chain.
///
/// # Errors
/// [`Refusal`], so the drop target can say why.
pub fn add_device(track: &Track, device: Device, index: usize) -> Result<Gesture, Refusal> {
    // ⛔ **Before the ordering rules**, because "you cannot put that here at
    // all" is a different sentence from "not in that position", and a producer
    // told the second one about the first will keep trying other gaps.
    if let Some(refusal) = wrong_kind_of_track(track, device.domain) {
        return Err(refusal);
    }
    // ⛔⛔ **A SECOND INSTRUMENT REPLACES THE FIRST.**
    //
    // ▶ Owner: *"when you click add on one instrument, and then try to add
    // another, the second instrument should replace the first as well"*. It is
    // what Ableton does, and it is the only reading that makes sense: a track
    // has exactly one instrument, so asking for a different one is a change of
    // mind, not a mistake.
    //
    // ⚠ **One gesture, so one press of undo puts the old one back** — with its
    // settings, because the whole `Device` goes into the log. Refusing instead
    // (`Refusal::SecondInstrument`) made the producer remove the old one first,
    // which is two undo steps for one decision.
    if device.domain == Domain::Instrument {
        if let Some(at) = track.chain.instrument_index() {
            return Ok(edit_chain(track, |chain| chain.devices[at] = device));
        }
    }

    check_insertion(&track.chain, device.domain, index)?;
    Ok(edit_chain(track, |chain| {
        chain.devices.insert(index, device)
    }))
}

/// ⛔ **Whether this domain belongs on this kind of track at all.**
///
/// ⚠ Public so the rack can grey a drop target rather than accept it and then
/// refuse — the shape `InstrumentBeforeNote` exists to prevent, one level up.
#[must_use]
pub fn wrong_kind_of_track(track: &Track, domain: Domain) -> Option<Refusal> {
    // ⚠ One rule, asked in two places — see `fits_track_kind`.
    if fits_track_kind(track.kind, domain) {
        return None;
    }
    Some(Refusal::NeedsAMidiTrack)
}

/// ⛔⛔ **WHETHER A DEVICE OF THIS DOMAIN BELONGS ON THIS KIND OF LANE.**
///
/// ▶ **The primitive under [`wrong_kind_of_track`], and the browser asks it
/// too.** Owner, 2026-09-04: *"if a lane cannot use certain VST's because it's a
/// MIDI plugin, then that should not be in the list"*, and *"it just depends on
/// which lane is selected"*. Listing what a lane cannot take and refusing it on
/// drop are the same question, so they are the same function — spelling the
/// rule again in the browser is how the two answers start to disagree.
///
/// ⚠ **An instrument on an audio track is silent and looks broken.** A recorded
/// vocal is audio arriving from a clip; an instrument makes sound from notes,
/// and an audio track has no notes to give it.
///
/// ⚠ Audio effects fit everywhere, which is deliberate and is what the owner
/// asked for: *"you do not have to have the audio effects not show up if you
/// have a MIDI track selected"* — a MIDI lane is instrument then effects.
#[must_use]
pub fn fits_track_kind(kind: TrackKind, domain: Domain) -> bool {
    let needs_notes = matches!(domain, Domain::Instrument | Domain::Note);
    !(needs_notes && kind == TrackKind::Audio)
}

/// ⛔ **Take a device out — one undo step, and it comes back with its state.**
#[must_use]
pub fn remove_device(track: &Track, id: DeviceId) -> Option<Gesture> {
    let index = track
        .chain
        .devices
        .iter()
        .position(|device| device.id == id)?;
    Some(edit_chain(track, |chain| {
        chain.devices.remove(index);
    }))
}

/// Move a device to another position in the chain.
///
/// # Errors
/// [`Refusal`], so the drop target can say why.
pub fn move_device(track: &Track, id: DeviceId, to: usize) -> Result<Gesture, Refusal> {
    let mut next = track.clone();
    move_within(&mut next.chain, id, to)?;
    Ok(replace_track(next))
}

/// Bypass a device, or take it out of bypass.
#[must_use]
pub fn set_enabled(track: &Track, id: DeviceId, enabled: bool) -> Option<Gesture> {
    edit_device(track, id, |device| device.enabled = enabled)
}

/// Store a plugin's opaque state back into the project.
#[must_use]
pub fn set_state(track: &Track, id: DeviceId, state: Vec<u8>) -> Option<Gesture> {
    Some(with_chain(track, with_state(&track.chain, id, state)?))
}

/// ⛔ **Move one of a stock device's controls** — Phase 7.
///
/// ▶ **One operation, so one undo step**, exactly as every other gesture in
/// this module: a producer who nudges a threshold and changes their mind gets
/// it back with `Ctrl+Z` like everything else. ⚠ And it goes through
/// `replace_track` rather than a `TrackField`, for the reason at the top of
/// this file — the scalars a producer *drags* are deliberately a short list,
/// and a device's controls are compound.
///
/// ⛔⛔ **A control past the device's list is refused, NOT grown to fit** —
/// CRAPP5's root, RC review of 2026-09-24. ▶ This said the list was grown with
/// zeros *"which the device then clamps to its own default"* — and zero IS a
/// value to a device: a factory instrument saved with an empty list became a
/// different instrument (Engine 0) the first time any knob past it turned, and
/// undo put back only that knob. ⚠ The model cannot know a device's defaults,
/// so a short list is completed WHOLE, once, by whoever does —
/// `wavelyne_app::panel::set_param`, through [`set_param_completing`] — and
/// `Project::apply` refuses the single-control write this used to build.
#[must_use]
pub fn set_param(track: &Track, id: DeviceId, index: usize, value: f64) -> Option<Gesture> {
    // ⛔⛔ **ONE NUMBER, NOT A WHOLE TRACK** — owner report, 2026-09-06:
    // *"playing with the knobs for an instrument did nothing and it froze my
    // app."*
    //
    // ⛔ This used to be `with_chain(track, with_param(..))`, which is
    // `ops::replace_track` — so every pointermove of a knob emitted an
    // `OpKind::EditTrack` carrying a **cloned Track, device chain and all**.
    // Every operation is appended to the crash journal on disk as it happens,
    // so a single knob drag serialised hundreds of full tracks a second from
    // the UI thread. ▶ `Target::DeviceParam` carries the whole reasoning.
    //
    // ⚠ **The bounds are still checked here**, and against the same constant,
    // because the target is reachable from a `.wavelyne` file and a device that is
    // not in this chain must be a refusal rather than an edit that lands
    // nowhere.
    if index >= MAX_DEVICE_PARAMS {
        return None;
    }
    // ⛔ CRAPP5: the device, and a control it already has.
    if !track
        .chain
        .devices
        .iter()
        .any(|device| device.id == id && index < device.params.len())
    {
        return None;
    }
    Some((
        OpKind::EditDeviceParam,
        vec![crate::ops::edit(
            Target::DeviceParam {
                track: track.id,
                device: id,
                index: u32::try_from(index).ok()?,
            },
            Value::Real(value),
        )],
    ))
}

/// ⛔⛔ **ONE KNOB ON A DEVICE WHOSE LIST WAS NEVER WRITTEN — completed, as
/// the same gesture, on that device and nothing else.** Review of 2026-09-25
/// (R3, item 3).
///
/// ▶ A device saved before its controls were written has a short list, and
/// [`set_param`] refuses a control past it (CRAPP5). The app used to complete
/// the list with [`set_params`] — a whole-TRACK write — so the first knob drag
/// was two undo steps, the first to a value nobody chose, and in a room the
/// whole-track snapshot overwrote a peer's concurrent rename or device edit.
///
/// ⛔ **Two edits, one operation:** [`Target::DeviceParams`] takes the list
/// from what it was to `full` with the saved controls kept, then
/// [`Target::DeviceParam`] turns the knob. ⚠ Every later frame of the drag is
/// the plain [`set_param`] and COALESCES into this one
/// (`OperationLog::append_coalescing`), so one press of undo puts the device
/// back exactly as it was saved. `full` is what a freshly built device holds —
/// the caller knows the defaults and the model does not.
///
/// ⚠ `None` when the device is not in the chain, when its list is not short
/// of `full`, or when the control or the list is past the bound.
#[must_use]
pub fn set_param_completing(
    track: &Track,
    id: DeviceId,
    full: Vec<f64>,
    index: usize,
    value: f64,
) -> Option<Gesture> {
    if index >= full.len() || full.len() > MAX_DEVICE_PARAMS {
        return None;
    }
    let held = track.chain.devices.iter().find(|device| device.id == id)?;
    if held.params.len() >= full.len() {
        return None;
    }
    let mut completed = full;
    completed[..held.params.len()].copy_from_slice(&held.params);
    Some((
        OpKind::EditDeviceParam,
        vec![
            crate::ops::edit(
                Target::DeviceParams {
                    track: track.id,
                    device: id,
                },
                Value::Params(completed),
            ),
            crate::ops::edit(
                Target::DeviceParam {
                    track: track.id,
                    device: id,
                    index: u32::try_from(index).ok()?,
                },
                Value::Real(value),
            ),
        ],
    ))
}

/// ⛔ **Every one of a device's controls at once** — TASK-084, a pasted recipe.
///
/// ▶ **One gesture, so one undo step.** A recipe that arrived as twelve
/// `set_param` calls would take twelve presses of `Ctrl+Z` to get out of, and a
/// producer who pasted the wrong line into the wrong device would have to guess
/// how many. ⚠ Which is also why the whole list is *replaced* rather than
/// merged: a recipe describes a device completely, and leaving a control the
/// recipe did not mention at whatever it happened to be would produce a device
/// that is not the one that was shared.
///
/// ⚠ `None` if the device is not in this chain, or if the recipe carries more
/// controls than [`MAX_DEVICE_PARAMS`] — the bound against a hostile file, which
/// a pasted line is a second source of.
#[must_use]
pub fn set_params(track: &Track, id: DeviceId, values: Vec<f64>) -> Option<Gesture> {
    if values.len() > MAX_DEVICE_PARAMS {
        return None;
    }
    edit_device(track, id, |device| device.params = values)
}

/// ⛔ **A preset put on a device: every one of its controls at once, and the name it is worn
/// by** ([`Device::preset_name`]) — TASK-679C. [`set_params`], with the preset's name written
/// in the SAME edit of the track: a project opened again still says which preset each device
/// wears, and one undo takes the sound and the name back together. ⚠ Two edits of the track
/// could not do it: each is the whole track as it stood, and the second would undo the first.
///
/// ⚠ `None` as [`set_params`]: the device not in this chain, or more controls than
/// [`MAX_DEVICE_PARAMS`].
#[must_use]
pub fn set_preset(
    track: &Track,
    id: DeviceId,
    values: Vec<f64>,
    name: Option<String>,
) -> Option<Gesture> {
    if values.len() > MAX_DEVICE_PARAMS {
        return None;
    }
    edit_device(track, id, |device| {
        device.params = values;
        device.preset_name = name;
    })
}

/// ⛔ **Put a whole saved chain on a track** — TASK-084A, recalling a preset.
///
/// ▶ **One gesture, so one undo step.** A recall that arrived as one
/// `add_device` per device would take four presses of `Ctrl+Z` to get out of,
/// and a producer who recalled onto the wrong track would have to count them.
///
/// # Errors
/// [`Refusal`], so the menu can say why — a preset whose devices do not read
/// `Note* Instrument? Audio*` is not a chain, and `prd.md` § 2.4a makes that a
/// property of the type rather than a rule somebody remembers.
pub fn replace_chain(track: &Track, chain: DeviceChain) -> Result<Gesture, Refusal> {
    if chain.devices.len() > MAX_CHAIN_LENGTH {
        return Err(Refusal::ChainTooLong {
            limit: MAX_CHAIN_LENGTH,
        });
    }
    // ⛔ **Checked here rather than at the file's edge.** `chain_preset` reads a
    // file and does not know what a valid chain is; this module does, and it is
    // the only place that decides.
    if !chain.is_valid() {
        // ⚠ The sentence a producer reads for the commonest way a preset can be
        // out of order — a note device that ended up after the instrument.
        return Err(Refusal::NoteAfterInstrument);
    }
    // ⛔ **And the track has to be able to play it** — TASK-374A. `add_device`
    // refuses an instrument or a note device on an audio track; a whole chain
    // recalled onto one (a saved rig, or the browser's factory chains) went
    // through, and played nothing with no reason given. One rule, asked here
    // exactly as a single drop asks it (`wrong_kind_of_track`).
    if let Some(refusal) = chain
        .devices
        .iter()
        .find_map(|device| wrong_kind_of_track(track, device.domain))
    {
        return Err(refusal);
    }
    Ok(with_chain(track, chain))
}

/// Store a plugin's reported latency back into the project.
#[must_use]
pub fn set_latency(track: &Track, id: DeviceId, samples: u32) -> Option<Gesture> {
    edit_device(track, id, |device| device.latency_samples = samples)
}

/// The gesture that replaces a track's chain.
fn with_chain(track: &Track, chain: DeviceChain) -> Gesture {
    let mut next = track.clone();
    next.chain = chain;
    replace_track(next)
}

/// ⛔ **The gesture that edits a track's chain IN PLACE, on one copy of the
/// track.**
///
/// ▶ Building the new chain first and then a track around it copied the chain
/// twice — once edited, and once more inside the track clone whose chain it
/// then replaced, device state and all — so switching one device's bypass paid
/// for two copies of every plugin blob on the strip. Cloning the track and
/// editing its own chain is one.
fn edit_chain(track: &Track, edit: impl FnOnce(&mut DeviceChain)) -> Gesture {
    let mut next = track.clone();
    edit(&mut next.chain);
    replace_track(next)
}

/// [`edit_chain`] for one device, or `None` when it is not in this chain.
fn edit_device(track: &Track, id: DeviceId, edit: impl FnOnce(&mut Device)) -> Option<Gesture> {
    let index = track
        .chain
        .devices
        .iter()
        .position(|device| device.id == id)?;
    Some(edit_chain(track, |chain| edit(&mut chain.devices[index])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::{DeviceKind, PluginIdentity, TrackKind};

    /// What a test device is called, out of its identity.
    fn named(device: &Device) -> &str {
        match &device.kind {
            DeviceKind::Clap { identity } | DeviceKind::Vst3 { identity } => &identity.name,
            DeviceKind::Stock { type_id } => type_id,
        }
    }

    fn device(domain: Domain, name: &str) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Clap {
                identity: PluginIdentity {
                    uid: format!("com.example.{name}"),
                    name: name.to_owned(),
                    vendor: "Example".to_owned(),
                    version: "1".to_owned(),
                },
            },
            domain,
            enabled: true,
            state: Vec::new(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        }
    }

    fn chain_of(domains: &[Domain]) -> DeviceChain {
        DeviceChain {
            devices: domains
                .iter()
                .enumerate()
                .map(|(index, domain)| device(*domain, &format!("d{index}")))
                .collect(),
        }
    }

    /// ⛔ TASK-679C: a preset's controls and the name it is worn by are ONE edit of its track,
    /// the device's alone; a device that is not in the chain has none to make, and a list past
    /// the bound is refused as a recipe's is.
    #[test]
    fn a_preset_is_its_controls_and_its_name_in_one_edit_of_its_track() {
        let mut track = Track::new(TrackKind::Audio, "Vocal");
        track.chain = chain_of(&[Domain::Audio, Domain::Audio]);
        let id = track.chain.devices[1].id;
        let (_kind, edits) = set_preset(&track, id, vec![1.0, 2.0], Some("Vocal Hall".to_owned()))
            .expect("in the chain");
        assert_eq!(edits.len(), 1, "one edit, so one undo step");
        match &edits[0].after {
            crate::op::Value::Track(after) => {
                let worn = &after.chain.devices[1];
                assert_eq!(worn.preset_name.as_deref(), Some("Vocal Hall"));
                assert_eq!(worn.params, vec![1.0, 2.0]);
                assert_eq!(
                    after.chain.devices[0].preset_name, None,
                    "the other device's is its own"
                );
                assert!(after.chain.devices[0].params.is_empty());
            }
            other => panic!("{other:?}"),
        }
        assert!(set_preset(&track, DeviceId::new(), Vec::new(), None).is_none());
        assert!(set_preset(&track, id, vec![0.0; MAX_DEVICE_PARAMS + 1], None).is_none());
    }

    #[test]
    fn a_recalled_chain_arrives_in_one_gesture_and_in_order() {
        // ⛔ TASK-084A. **One gesture, so one press of `Ctrl+Z`.** A recall built
        // out of one `add_device` per device would take four.
        let track = Track::new(TrackKind::Midi, "Lead");
        let wanted = chain_of(&[Domain::Note, Domain::Instrument, Domain::Audio]);
        let (_kind, edits) = replace_chain(&track, wanted.clone()).expect("a valid chain");
        assert_eq!(edits.len(), 1, "one edit, so one undo step");
        match &edits[0].after {
            crate::op::Value::Track(after) => assert_eq!(after.chain, wanted),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_recalled_chain_that_is_not_a_chain_is_refused_with_the_reason() {
        // ⛔ **The file does not decide what a valid chain is; this module
        // does.** A preset somebody else wrote can say anything, and
        // `Note* Instrument? Audio*` is a property of the type rather than a
        // rule the reader remembers — § 2.4a.
        let track = Track::new(TrackKind::Midi, "Lead");
        let backwards = chain_of(&[Domain::Instrument, Domain::Note]);
        let refusal = replace_chain(&track, backwards).expect_err("refused");
        assert!(
            refusal.to_string().contains("before the instrument"),
            "{refusal}"
        );
    }

    #[test]
    fn a_recalled_chain_longer_than_a_chain_is_refused_before_it_is_built() {
        // ⚠ A shared preset is a file somebody else wrote — HANDOFF trap 3.
        let track = Track::new(TrackKind::Midi, "Lead");
        let domains = vec![Domain::Audio; MAX_CHAIN_LENGTH + 1];
        let refusal = replace_chain(&track, chain_of(&domains)).expect_err("refused");
        assert_eq!(
            refusal,
            Refusal::ChainTooLong {
                limit: MAX_CHAIN_LENGTH
            }
        );
    }

    #[test]
    fn a_recalled_instrument_chain_needs_a_midi_track() {
        // ⛔ TASK-374A: the browser's factory chains start with an instrument,
        // and so does many a saved preset. `add_device` refuses an instrument
        // on an audio track (`NeedsAMidiTrack`); a whole chain recalled onto
        // one was let through, and played nothing with no reason given.
        let vocals = Track::new(TrackKind::Audio, "Vocal");
        let rig = chain_of(&[Domain::Instrument, Domain::Audio]);
        assert_eq!(
            replace_chain(&vocals, rig.clone()).expect_err("refused"),
            Refusal::NeedsAMidiTrack
        );
        let notes = chain_of(&[Domain::Note, Domain::Audio]);
        assert_eq!(
            replace_chain(&vocals, notes).expect_err("refused"),
            Refusal::NeedsAMidiTrack
        );
        // ⚠ An audio chain is an audio track's, and the MIDI track takes the rig.
        assert!(replace_chain(&vocals, chain_of(&[Domain::Audio, Domain::Audio])).is_ok());
        assert!(replace_chain(&Track::new(TrackKind::Midi, "Lead"), rig).is_ok());
    }

    #[test]
    fn a_pasted_recipe_moves_every_control_in_one_gesture() {
        // ⛔ TASK-084. **Replaced rather than merged**: a recipe describes a
        // device completely, and a control it did not mention left wherever it
        // happened to be is a device that is not the one that was shared.
        let mut track = Track::new(TrackKind::Audio, "Vocal");
        let mut only = device(Domain::Audio, "eq");
        only.params = vec![1.0, 2.0, 3.0];
        let id = only.id;
        track.chain = DeviceChain {
            devices: vec![only],
        };
        let (_kind, edits) = set_params(&track, id, vec![9.0, 8.0]).expect("it is there");
        assert_eq!(edits.len(), 1, "one edit, so one undo step");
        match &edits[0].after {
            crate::op::Value::Track(after) => {
                assert_eq!(after.chain.devices[0].params, vec![9.0, 8.0]);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_recipe_naming_more_controls_than_any_device_has_is_refused() {
        // ⚠ The same bound `set_param` keeps, for the same reason: a pasted
        // line is a second source of a number an attacker chose.
        let mut track = Track::new(TrackKind::Audio, "Vocal");
        let only = device(Domain::Audio, "eq");
        let id = only.id;
        track.chain = DeviceChain {
            devices: vec![only],
        };
        assert!(set_params(&track, id, vec![0.0; MAX_DEVICE_PARAMS + 1]).is_none());
    }

    #[test]
    fn an_arpeggiator_cannot_be_dropped_after_the_instrument_and_it_says_why() {
        // ⛔ § F-34: a control that will not accept something explains why.
        let chain = chain_of(&[Domain::Instrument, Domain::Audio]);
        let refusal = refusal_at(&chain, Domain::Note, 1).expect("refused");
        assert_eq!(refusal, Refusal::NoteAfterInstrument);
        assert!(
            refusal.to_string().contains("before the instrument"),
            "{refusal}"
        );
    }

    #[test]
    fn an_arpeggiator_can_be_dropped_before_the_instrument() {
        let chain = chain_of(&[Domain::Instrument, Domain::Audio]);
        assert!(refusal_at(&chain, Domain::Note, 0).is_none());
    }

    #[test]
    fn an_instrument_cannot_be_dropped_after_a_note_device() {
        // ⛔ **The gap `is_valid` rejects and `refusal_at` approved.** A MIDI
        // track with an arpeggiator on it and no instrument yet: dropping the
        // instrument at 0 makes `[Instrument, Note]`, which § 2.4a forbids — so
        // the rack lit the gap, `add_device` built the chain, and
        // `Project::apply` refused it. A silently-refused drop is exactly what
        // this function exists to prevent.
        let chain = chain_of(&[Domain::Note]);
        assert_eq!(
            refusal_at(&chain, Domain::Instrument, 0),
            Some(Refusal::InstrumentBeforeNote)
        );
        assert!(
            refusal_at(&chain, Domain::Instrument, 1).is_none(),
            "and after the arpeggiator is where it belongs"
        );
    }

    #[test]
    fn an_audio_effect_dropped_before_the_notes_says_the_right_thing() {
        // ⚠ It used to answer `InstrumentAfterAudio` — a sentence about the
        // opposite situation. A drop target that explains the wrong rule is one
        // a producer reads twice and still cannot act on.
        let chain = chain_of(&[Domain::Note, Domain::Instrument]);
        assert_eq!(
            refusal_at(&chain, Domain::Audio, 0),
            Some(Refusal::AudioBeforeInstrument)
        );
        assert!(refusal_at(&chain, Domain::Audio, 2).is_none());
    }

    /// ⛔⛔ **THE DRAG PATH AND THE DOUBLE-CLICK PATH MUST AGREE.**
    ///
    /// ▶ Owner, twice: *"if you have one plugin in the device rack, then another
    /// plugin should replace it like ableton does"*, then *"did you ensure that
    /// adding a vst when one already exists replaces it like Ableton does, like i
    /// asked?"* — asked a second time because `add_device` replaced and the rack
    /// still refused.
    #[test]
    fn a_second_instrument_is_a_swap_and_no_gap_refuses_it() {
        let chain = chain_of(&[Domain::Instrument]);
        assert!(drop_refusal_at(&chain, Domain::Instrument, 0).is_none());
        assert!(drop_refusal_at(&chain, Domain::Instrument, 1).is_none());
        // ⚠ And `refusal_at` still says the INSERTION is invalid, because it
        // has to agree with `is_valid` — the two questions are different.
        assert_eq!(
            refusal_at(&chain, Domain::Instrument, 0),
            Some(Refusal::SecondInstrument)
        );
        // ⚠ And the rack lights every gap, so the producer can drop anywhere —
        // which is what Ableton does and why `add_device` ignores the index.
        assert_eq!(droppable_positions(&chain, Domain::Instrument), vec![0, 1]);
    }

    /// ⛔ **And the swap really happens**, at the old instrument's index, with
    /// the note and audio effects around it undisturbed.
    #[test]
    fn the_swap_keeps_the_effects_and_the_position() {
        let mut track = Track::new(TrackKind::Midi, "Lead");
        track.chain = chain_of(&[Domain::Note, Domain::Instrument, Domain::Audio]);
        let replacement = device(Domain::Instrument, "the new one");
        let id = replacement.id;
        // ⚠ Dropped at gap 0 — the FRONT of the chain — to prove the index is
        // ignored and the swap lands where the old instrument was, not where the
        // producer let go.
        let (_kind, edits) = add_device(&track, replacement, 0).expect("a swap is not refused");
        let crate::op::Value::Track(after) = &edits[0].after else {
            panic!("a track edit");
        };
        assert_eq!(
            after
                .chain
                .devices
                .iter()
                .map(|device| device.domain)
                .collect::<Vec<_>>(),
            vec![Domain::Note, Domain::Instrument, Domain::Audio],
            "the note effect before and the audio effect after are undisturbed"
        );
        assert_eq!(
            after.chain.devices[1].id, id,
            "and the instrument in the middle is the NEW one"
        );
        assert_eq!(edits.len(), 1, "one gesture, so one press of undo");
    }

    #[test]
    fn an_audio_effect_may_not_be_dropped_before_the_instrument() {
        let chain = chain_of(&[Domain::Note, Domain::Instrument]);
        assert!(refusal_at(&chain, Domain::Audio, 0).is_some());
        assert!(refusal_at(&chain, Domain::Audio, 1).is_some());
        assert!(refusal_at(&chain, Domain::Audio, 2).is_none());
    }

    #[test]
    fn a_position_past_the_end_is_refused_with_both_numbers_in_it() {
        let chain = chain_of(&[Domain::Audio]);
        let refusal = refusal_at(&chain, Domain::Audio, 9).expect("refused");
        assert!(refusal.to_string().contains('9'), "{refusal}");
        assert!(refusal.to_string().contains('1'), "{refusal}");
    }

    #[test]
    fn the_droppable_gaps_are_the_ones_the_rack_lights_up() {
        // ⚠ A drop target that lights up and then refuses is worse than one
        // that never lit.
        let chain = chain_of(&[Domain::Note, Domain::Instrument, Domain::Audio]);
        assert_eq!(droppable_positions(&chain, Domain::Note), vec![0, 1]);
        assert_eq!(droppable_positions(&chain, Domain::Audio), vec![2, 3]);
        // ⛔⛔ **EVERY gap, because a second instrument is a SWAP.** This used
        // to be empty, and that emptiness was the bug: the rack greyed out the
        // whole track while `add_device` would have replaced.
        assert_eq!(
            droppable_positions(&chain, Domain::Instrument),
            vec![0, 1, 2, 3]
        );
    }

    #[test]
    fn an_insert_that_would_break_the_rule_is_refused_and_the_chain_is_untouched() {
        let chain = chain_of(&[Domain::Instrument]);
        let refused = inserted(&chain, device(Domain::Note, "arp"), 1).expect_err("refused");
        assert_eq!(refused, Refusal::NoteAfterInstrument);
        assert_eq!(chain.devices.len(), 1);
    }

    #[test]
    fn every_chain_this_module_produces_is_valid() {
        // ⛔ The invariant `Project::apply` enforces, checked here so a refusal
        // is what a producer sees rather than a rejected operation.
        //
        // ⛔⛔ **DRIVEN THROUGH `add_device`, WHICH IS WHAT THE RACK CALLS.** It
        // used to call `inserted`, and that is why it went green while the rack
        // and the model disagreed about a second instrument: `inserted` is the
        // insertion half only, so a gap that the rack lights and `add_device`
        // turns into a *swap* was never exercised by this gate at all.
        let mut track = Track::new(TrackKind::Midi, "Lead");
        track.chain = chain_of(&[Domain::Note, Domain::Instrument, Domain::Audio]);
        for domain in [Domain::Note, Domain::Instrument, Domain::Audio] {
            for index in droppable_positions(&track.chain, domain) {
                let (_kind, edits) =
                    add_device(&track, device(domain, "x"), index).expect("droppable");
                let crate::op::Value::Track(after) = &edits[0].after else {
                    panic!("a track edit");
                };
                assert!(after.chain.is_valid(), "{domain:?} at {index}");
            }
        }
    }

    #[test]
    fn a_chain_stops_at_its_limit_and_says_the_number() {
        let mut chain = chain_of(&[]);
        for _ in 0..MAX_CHAIN_LENGTH {
            chain.devices.push(device(Domain::Audio, "fx"));
        }
        let refusal = inserted(&chain, device(Domain::Audio, "one more"), MAX_CHAIN_LENGTH)
            .expect_err("refused");
        assert_eq!(
            refusal,
            Refusal::ChainTooLong {
                limit: MAX_CHAIN_LENGTH
            }
        );
        assert!(refusal.to_string().contains("64"), "{refusal}");
    }

    #[test]
    fn refusal_at_and_is_valid_agree_about_every_chain_and_every_gap() {
        // ⛔⛔ **THE GATE, and it is the real fix rather than the one arm.**
        //
        // `refusal_at` decides what the rack *offers*; `DeviceChain::is_valid`
        // decides what `Project::apply` *accepts*. They are two readings of
        // § 2.4a's one rule, and the moment they disagree a producer either
        // gets a drop that is refused with no explanation (approved here,
        // rejected there) or a legal chain they are not allowed to build
        // (rejected here, accepted there). One arm of `refusal_at` was missing
        // and exactly the first of those happened.
        //
        // ⚠ Exhaustive rather than sampled: every chain of up to three devices
        // over three domains, every gap in it, every domain dropped. That is
        // 3⁰+3¹+3²+3³ = 40 chains and a few hundred gaps — small enough to
        // enumerate and large enough that no ordering is missing.
        let domains = [Domain::Note, Domain::Instrument, Domain::Audio];
        let mut shapes: Vec<Vec<Domain>> = vec![Vec::new()];
        for _ in 0..3 {
            let mut longer = Vec::new();
            for shape in &shapes {
                for domain in domains {
                    let mut next = shape.clone();
                    next.push(domain);
                    longer.push(next);
                }
            }
            shapes.extend(longer);
        }

        let mut checked = 0_usize;
        for shape in &shapes {
            let chain = chain_of(shape);
            // ⚠ Only chains that are legal to begin with: what `refusal_at`
            // says about a gap in an already-invalid chain is not a question
            // the product asks, because such a chain cannot be in a project.
            if !chain.is_valid() {
                continue;
            }
            for domain in domains {
                for index in 0..=chain.devices.len() {
                    let offered = refusal_at(&chain, domain, index).is_none();
                    let accepted = {
                        let mut next = chain.clone();
                        next.devices.insert(index, device(domain, "probe"));
                        next.is_valid()
                    };
                    assert_eq!(
                        offered, accepted,
                        "⛔ they disagree: dropping {domain:?} at {index} into {shape:?} is                          {} by the rack and {} by the project",
                        if offered { "offered" } else { "refused" },
                        if accepted { "accepted" } else { "rejected" },
                    );
                    checked += 1;
                }
            }
        }
        assert!(
            checked > 200,
            "only {checked} gaps were checked, which means the enumeration stopped rather than              passing"
        );
    }

    #[test]
    fn removing_gives_the_device_back_with_its_state() {
        // ⛔ Losing an hour of tweaking to a mis-click is not acceptable.
        let mut chain = chain_of(&[Domain::Audio, Domain::Audio]);
        chain.devices[0].state = b"an hour of tweaking".to_vec();
        chain.devices[0].preset_name = Some("Cathedral".to_owned());
        let id = chain.devices[0].id;

        let (without, taken) = removed(&chain, id).expect("it is there");
        assert_eq!(without.devices.len(), 1);
        assert_eq!(taken.state, b"an hour of tweaking");
        assert_eq!(taken.preset_name.as_deref(), Some("Cathedral"));
    }

    #[test]
    fn removing_something_that_is_not_there_is_none_rather_than_a_panic() {
        let chain = chain_of(&[Domain::Audio]);
        assert!(removed(&chain, DeviceId::new()).is_none());
    }

    #[test]
    fn a_move_forward_lands_where_the_producer_pointed() {
        // ⚠ The gap shifts when the device is taken out from before it, and
        // this is the off-by-one every reorder gets wrong.
        let chain = chain_of(&[Domain::Audio, Domain::Audio, Domain::Audio]);
        let first = chain.devices[0].id;
        let moved_chain = moved(&chain, first, 3).expect("valid");
        assert_eq!(moved_chain.devices[2].id, first);
        assert_eq!(moved_chain.devices.len(), 3);
    }

    #[test]
    fn a_move_backward_lands_where_the_producer_pointed() {
        let chain = chain_of(&[Domain::Audio, Domain::Audio, Domain::Audio]);
        let last = chain.devices[2].id;
        let moved_chain = moved(&chain, last, 0).expect("valid");
        assert_eq!(moved_chain.devices[0].id, last);
    }

    #[test]
    fn a_move_that_would_break_the_rule_is_refused() {
        let chain = chain_of(&[Domain::Note, Domain::Instrument]);
        let arp = chain.devices[0].id;
        assert_eq!(moved(&chain, arp, 2), Err(Refusal::NoteAfterInstrument));
    }

    #[test]
    fn moving_something_that_is_not_there_says_so() {
        let chain = chain_of(&[Domain::Audio]);
        assert_eq!(
            moved(&chain, DeviceId::new(), 0),
            Err(Refusal::NoSuchDevice)
        );
    }

    #[test]
    fn a_bypassed_device_keeps_its_place_in_the_delay() {
        // ⛔ **The difference between bypass and remove, and the one users
        // notice.** Bypass keeps the device loaded and its latency in the
        // compensation graph, because a bypass that changed the track's delay
        // would move every other track relative to it.
        let mut chain = chain_of(&[Domain::Audio]);
        chain.devices[0].latency_samples = 512;
        let id = chain.devices[0].id;

        let bypassed = with_enabled(&chain, id, false).expect("it is there");
        assert!(!bypassed.devices[0].enabled, "it is bypassed");
        assert_eq!(
            bypassed.devices[0].latency_samples, 512,
            "and it still declares its delay"
        );
        assert_eq!(bypassed.devices.len(), 1, "and it is still loaded");

        let (removed_chain, _) = removed(&chain, id).expect("it is there");
        assert!(
            removed_chain.devices.is_empty(),
            "remove is the other thing"
        );
    }

    #[test]
    fn a_state_write_touches_nothing_else() {
        let mut chain = chain_of(&[Domain::Audio, Domain::Audio]);
        chain.devices[1].preset_name = Some("Plate".to_owned());
        let id = chain.devices[1].id;
        let next = with_state(&chain, id, b"new state".to_vec()).expect("it is there");
        assert_eq!(next.devices[1].state, b"new state");
        assert_eq!(next.devices[1].preset_name.as_deref(), Some("Plate"));
        assert_eq!(next.devices[0], chain.devices[0]);
    }

    #[test]
    fn a_latency_write_survives_into_the_file() {
        // ⚠ So a machine without the plugin still compensates for the delay it
        // had — which is what keeps a missing-plugin placeholder aligned.
        let chain = chain_of(&[Domain::Audio]);
        let id = chain.devices[0].id;
        let next = with_latency(&chain, id, 1_024).expect("it is there");
        assert_eq!(next.devices[0].latency_samples, 1_024);
        assert_eq!(next.latency_samples(), 1_024);
    }

    #[test]
    fn every_gesture_replaces_the_whole_track_so_undo_restores_the_state() {
        // ⛔ The `before` of a whole-track edit is the whole previous track,
        // `Device::state` and all. That is what makes Remove recoverable.
        let mut track = Track::new(TrackKind::Midi, "Lead");
        let mut synth = device(Domain::Instrument, "synth");
        synth.state = b"an hour of tweaking".to_vec();
        track.chain.devices.push(synth.clone());

        let (_kind, edits) = remove_device(&track, synth.id).expect("it is there");
        assert_eq!(edits.len(), 1, "one edit, so one undo step");

        // The gesture carries the *new* track; the log's `before` is filled in
        // by `Project::apply`, which is where the old one with its state lives.
        match &edits[0].after {
            crate::op::Value::Track(after) => {
                assert!(after.chain.devices.is_empty(), "the device is gone");
                assert_eq!(after.id, track.id, "and it is the same track");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn adding_a_device_produces_one_edit_on_the_track() {
        let track = Track::new(TrackKind::Midi, "Lead");
        let (_kind, edits) =
            add_device(&track, device(Domain::Instrument, "synth"), 0).expect("valid");
        assert_eq!(edits.len(), 1);
        match &edits[0].after {
            crate::op::Value::Track(after) => {
                assert_eq!(after.chain.devices.len(), 1);
                assert!(after.chain.is_valid());
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn adding_a_device_where_it_may_not_go_produces_no_gesture_at_all() {
        let mut track = Track::new(TrackKind::Midi, "Lead");
        track
            .chain
            .devices
            .push(device(Domain::Instrument, "synth"));
        assert_eq!(
            add_device(&track, device(Domain::Note, "arp"), 1),
            Err(Refusal::NoteAfterInstrument)
        );
    }

    #[test]
    fn an_instrument_needs_a_midi_track_and_says_so() {
        // ⛔⛔ **OWNER RULE, AND NOTHING ENFORCED IT.**
        //
        // ▶ *"you should only be able to add instruments to MIDI lanes, right,
        // not to audio lanes, like Vocals"*. Every other `Refusal` in this file
        // is about the ORDER of a chain; not one of them looked at what kind of
        // track it was, so a Violin went onto a vocal take and rendered
        // silence — a device that looks broken with no reason given.
        let vocals = Track::new(TrackKind::Audio, "Vocal");
        let refusal =
            add_device(&vocals, device(Domain::Instrument, "violin"), 0).expect_err("refused");
        assert_eq!(refusal, Refusal::NeedsAMidiTrack);
        assert!(
            refusal.to_string().contains("MIDI track"),
            "the sentence has to name the thing it wants: {refusal}"
        );

        // ⚠ A note device is refused for the same reason — an audio track has
        // no notes for an arpeggiator to work on either.
        assert_eq!(
            add_device(&vocals, device(Domain::Note, "arp"), 0).expect_err("refused"),
            Refusal::NeedsAMidiTrack
        );

        // ⛔ **And the audio effects still go on**, or this rule has broken the
        // thing an audio track is FOR.
        assert!(add_device(&vocals, device(Domain::Audio, "eq"), 0).is_ok());
    }

    #[test]
    fn a_second_instrument_replaces_the_first_in_one_gesture() {
        // ⛔ Owner: *"when you click add on one instrument, and then try to add
        // another, the second instrument should replace the first as well"*.
        // ⚠ A track has exactly one instrument, so asking for a different one
        // is a change of mind. Refusing made the producer remove the old one
        // first — two undo steps for one decision.
        let mut lead = Track::new(TrackKind::Midi, "Lead");
        let first = device(Domain::Instrument, "violin");
        lead.chain = DeviceChain {
            devices: vec![first, device(Domain::Audio, "eq")],
        };

        let second = device(Domain::Instrument, "tuba");
        let (_kind, edits) = add_device(&lead, second, 0).expect("replaced, not refused");
        assert_eq!(edits.len(), 1, "one edit, so one press of undo");
        let after = match &edits[0].after {
            crate::op::Value::Track(after) => after,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            after.chain.devices.len(),
            2,
            "the replacement grew the chain instead of swapping"
        );
        // ⚠ Named through the identity, which is where a device's name lives.
        assert_eq!(named(&after.chain.devices[0]), "tuba");
        assert_eq!(
            named(&after.chain.devices[1]),
            "eq",
            "the audio effects after it were disturbed"
        );
    }
}
