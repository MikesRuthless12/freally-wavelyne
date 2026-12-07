//! ⛔⛔ **THE DRUM MACHINE'S PADS, AS ITS FACE SEES AND EDITS THEM** — TASK-380.
//!
//! The machine (`drum_machine`, `wavelyne_dsp::devices::drums`) keeps a pad's sound —
//! its layers, envelope, tune, filter and pan — in its own data, the block
//! `StockDevice::load_state` reads ([`PadsJson`]). This is the face's half:
//!
//! - [`pads_of`]: the block a device holds, read as the device reads it — a
//!   block that cannot be read is the defaults, never half of one;
//! - [`set_pads`]: a whole new block, **one edit, one undo step**, through
//!   TASK-378's `Target::DeviceState` (`chain::set_device_state`), checked by
//!   the device's own reader before anything is written;
//! - [`set_pads_over`]: the face's door to it — only over the block the face
//!   built its change on, else a quiet "moved" ([`PadsAnswer`], F4-1);
//! - [`kit_sounds`] and [`audition`]: the one-shots panel's kit side — what
//!   each of the four kits has, and a sound heard alone.
//!
//! ⚠ **The drum packs are the panel's other side** and need nothing here: they
//! are files the browser already lists and plays (`preview_home`,
//! `preview_file`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::Serialize;
use ts_rs::TS;

use wavelyne_dsp::devices::drums::{decode_pads, PadsJson};
use wavelyne_dsp::drumkits;
use wavelyne_project::id::DeviceId;
use wavelyne_project::op::OpKind;
use wavelyne_project::ops::Gesture;
use wavelyne_project::track::{Device, DeviceKind, Track};

/// The drum machine's `type_id` — the Pad Grid's, kept (TASK-380).
pub const TYPE_ID: &str = "drum_machine";

/// ⛔ **The pads block `device` holds**, or `None` for a device that is not a
/// drum machine. ⚠ A block that cannot be read is the defaults, exactly as the
/// device itself plays it.
#[must_use]
pub fn pads_of(device: &Device) -> Option<PadsJson> {
    let DeviceKind::Stock { type_id } = &device.kind else {
        return None;
    };
    if type_id != TYPE_ID {
        return None;
    }
    Some(decode_pads(&device.state).unwrap_or_else(|| decode_pads(&[]).unwrap_or_default()))
}

/// ⛔⛔ **A NEW PADS BLOCK, ONE UNDO STEP.**
///
/// ⛔ **Checked by the device's own reader first** ([`decode_pads`]): a block
/// the machine would refuse — a fifth layer, a sound no kit has — is refused
/// here in words, rather than written into the project for the rack to drop.
///
/// # Errors
/// A sentence the face can show.
pub fn set_pads(track: &Track, device: DeviceId, pads: &PadsJson) -> Result<Gesture, String> {
    if pads_of(device_in(track, device)?).is_none() {
        return Err(NOT_A_DRUM_MACHINE.to_owned());
    }
    let bytes = serde_json::to_vec(pads).map_err(|_| "those pads cannot be written".to_owned())?;
    if decode_pads(&bytes).is_none() {
        return Err("the drum machine cannot play those pads".to_owned());
    }
    let edit = wavelyne_project::chain::set_device_state(track, device, bytes)
        .ok_or_else(|| "those pads are too large".to_owned())?;
    Ok((OpKind::EditDeviceParam, vec![edit]))
}

/// ⛔ **What a pads write built on a block plans** ([`set_pads_over`]).
#[derive(Debug)]
pub enum PadsPlan {
    /// The new block, one undo step.
    Edit(Gesture),
    /// ⛔ The device's block is no longer the one the write was built on.
    Moved,
}

/// ⛔⛔ **A NEW PADS BLOCK — ONLY OVER THE BLOCK IT WAS BUILT ON** (F4-1, the
/// M3 review's fourth round, 2026-10-31): a compare-and-set.
///
/// ▶ The face writes a change as the WHOLE block: the change put on the block
/// it last saw (`drumPads.ts`). A knob coming to rest between an undo and the
/// face's read of it — or as a peer's edit landed — built its block on the one
/// from before, and [`set_pads`] wrote it: the undone edit came straight back,
/// the peer's was written over. ⛔ So the write names `built_on`, and when the
/// machine holds another block it is [`PadsPlan::Moved`] — not an error: the
/// face reads the block again and puts its change on that one.
///
/// ⚠ **Compared as the machine plays them** ([`as_played`]): both sides
/// through its own reader, the pads in pad order — a number the reader brings
/// into range, or the order the face keeps its pads in, is no move. A
/// `built_on` the machine could not play cannot be the block it holds: moved.
///
/// ⛔ Asked and committed under ONE hold of the session (`drum_pads_set`):
/// asked in one and committed in a second, an undo could land between them.
///
/// # Errors
/// As [`set_pads`] — a sentence the face can show.
pub fn set_pads_over(
    track: &Track,
    device: DeviceId,
    built_on: &PadsJson,
    pads: &PadsJson,
) -> Result<PadsPlan, String> {
    let held = device_in(track, device)?;
    let now = pads_of(held).ok_or_else(|| NOT_A_DRUM_MACHINE.to_owned())?;
    match (as_played(&now), as_played(built_on)) {
        (Some(now), Some(built_on)) if now == built_on => {
            set_pads(track, device, pads).map(PadsPlan::Edit)
        }
        _ => Ok(PadsPlan::Moved),
    }
}

/// ⛔ `pads` as the machine plays them: read by its own reader
/// ([`decode_pads`], which brings every number into range), the pads in pad
/// order. `None` for a block it would refuse.
fn as_played(pads: &PadsJson) -> Option<PadsJson> {
    let mut read = decode_pads(&serde_json::to_vec(pads).ok()?)?;
    read.pads.sort_by_key(|pad| pad.pad);
    Some(read)
}

/// The device `device` on `track`, or the sentence that says it is not.
fn device_in(track: &Track, device: DeviceId) -> Result<&Device, String> {
    track
        .chain
        .devices
        .iter()
        .find(|each| each.id == device)
        .ok_or_else(|| "that device is not on this track".to_owned())
}

/// The sentence for a device that is not a drum machine.
const NOT_A_DRUM_MACHINE: &str = "that device is not a drum machine";

/// ⛔ **The quiet answer of a pads write built on a block the machine no
/// longer holds** ([`PadsPlan::Moved`]) — F4-1. ⚠ Not an error, so never a
/// banner: the face reads the block again and puts its change on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PadsMoved {
    /// Always `true` — the marker the page tells this answer apart by.
    #[ts(type = "true")]
    moved: bool,
}

impl PadsMoved {
    /// The one value there is.
    pub const NOW: Self = Self { moved: true };
}

/// ⛔ **What `drum_pads_set` answers**: the panel as the write left it (one
/// round trip, as a knob's), or [`PadsMoved`]. ⚠ Boxed, so the quiet answer
/// is not the seam's size; the wire sees through it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(untagged)]
pub enum PadsAnswer {
    /// It landed.
    Written(Box<crate::ParamChanged>),
    /// It was built on a block the machine no longer holds.
    Moved(PadsMoved),
}

/// One sound of a kit, for the one-shots panel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct KitSound {
    /// Its id (`kick`, `hat_open`) — the panel names it `drums.sound.<id>`.
    pub id: String,
    /// The General MIDI notes it plays — a tom may answer two.
    pub notes: Vec<u8>,
    /// Its choke group, 0 for none.
    pub choke: u8,
}

/// ⛔ **What kit `id` has**, in its recipe's order — empty for a kit that is
/// not one of the machine's four. ⚠ Read from the recipes, not rendered.
#[must_use]
pub fn kit_sounds(id: &str) -> Vec<KitSound> {
    drumkits::sounds_of(id)
        .into_iter()
        .map(|(sound, notes, choke)| KitSound {
            id: sound.to_owned(),
            notes: notes.to_vec(),
            choke,
        })
        .collect()
}

/// ⛔ Which kits an [`audition`] has had rendered — read without waiting.
static AUDITIONED: [AtomicBool; drumkits::KITS.len()] =
    [const { AtomicBool::new(false) }; drumkits::KITS.len()];

/// ⛔⛔ **WHETHER KIT `kit` IS HERE ALREADY** — an [`audition`] of it is a
/// copy, not a render, so it need not wait for the auditions' renderer
/// (`auditions::Auditions::ready`, F2-3 of M3's closeout round two). ▶ Every
/// kit sound took the renderer's turn, and so waited behind whatever render
/// held it (a stale hover's `Wavelyne Modelled Synth` build, ~1.6 s) for a kit rendered long
/// before. ⚠ Answers without waiting, and only for a kit an audition has seen:
/// a kit the drum machine itself rendered first (`drumkits::kit_at`) answers
/// `false` until its first audition, which then waits its turn once — slower
/// than it need be, never wrong.
#[must_use]
pub fn kit_ready(kit: &str) -> bool {
    drumkits::index_of(kit)
        .and_then(|index| AUDITIONED.get(index))
        .is_some_and(|seen| seen.load(Ordering::Acquire))
}

/// ⛔ **One kit sound, heard alone**: its loudest layer's first take, as
/// interleaved stereo at its own rate — for the browser's preview voice.
/// `None` for a kit or a sound that is not one. ⚠ Off the audio thread: the
/// first call for a kit renders it ([`kit_ready`] says whether one will).
#[must_use]
pub fn audition(kit: &str, sound: &str) -> Option<(Arc<[f32]>, u32)> {
    let index = drumkits::index_of(kit)?;
    let rendered = drumkits::kit(index)?;
    if let Some(seen) = AUDITIONED.get(index) {
        seen.store(true, Ordering::Release);
    }
    let (_, found) = rendered.sound(sound)?;
    let take = &found.takes[drumkits::LAYERS - 1][0];
    let samples: Vec<f32> = take
        .lane(0)
        .iter()
        .zip(take.lane(1))
        .flat_map(|(left, right)| [*left, *right])
        .collect();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let rate = take.source_rate() as u32;
    Some((Arc::from(samples), rate))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_dsp::devices::drums::{LayerJson, PadJson, SampleJson};
    use wavelyne_project::track::{DeviceChain, TrackKind};
    use wavelyne_project::TrackId;

    fn machine_on_a_track() -> (Track, DeviceId) {
        let mut track = Track::new(TrackKind::Midi, "Drums");
        let device = crate::plugins::device_from(
            crate::plugins::stock_descriptor(TYPE_ID).expect("the drum machine"),
        );
        let id = device.id;
        track.chain = DeviceChain {
            devices: vec![device],
        };
        (track, id)
    }

    fn a_kick_on_pad(pad: u8, sound: &str) -> PadsJson {
        let mut pads = pads_of_default();
        pads.pads.push(PadJson {
            pad,
            layers: vec![LayerJson {
                sample: SampleJson::Own {
                    kit: "floor".to_owned(),
                    sound: sound.to_owned(),
                },
                gain_db: 0.0,
                pan: 0.0,
                tune: 0.0,
                start_ms: 0.0,
                vel_lo: 1,
                vel_hi: 127,
                edits: wavelyne_dsp::devices::drums::EditsJson::default(),
            }],
            round_robin: false,
            amp: wavelyne_dsp::devices::drums::AmpJson::default(),
            tune: 0.0,
            pitch_amount: 0.0,
            pitch_decay_ms: 100.0,
            filter: wavelyne_dsp::devices::drums::FilterJson::default(),
            pan: 0.0,
        });
        pads
    }

    fn pads_of_default() -> PadsJson {
        decode_pads(&[]).expect("the defaults")
    }

    #[test]
    fn a_pads_edit_is_one_undo_step_on_the_device() {
        let (track, id) = machine_on_a_track();
        let (_, edits) = set_pads(&track, id, &a_kick_on_pad(3, "kick")).expect("an edit");
        assert_eq!(edits.len(), 1, "one edit");
        assert!(matches!(
            edits[0].target,
            wavelyne_project::op::Target::DeviceState { device, .. } if device == id
        ));
    }

    #[test]
    fn pads_the_machine_would_refuse_are_refused_in_words() {
        let (track, id) = machine_on_a_track();
        let unknown = a_kick_on_pad(3, "no_such_sound");
        assert!(set_pads(&track, id, &unknown).is_err());
        let mut past = a_kick_on_pad(3, "kick");
        past.pads[0].pad = 16;
        assert!(set_pads(&track, id, &past).is_err());
        assert!(set_pads(&track, DeviceId::new(), &a_kick_on_pad(0, "kick")).is_err());
    }

    #[test]
    fn a_device_reads_back_the_block_it_was_given() {
        let (mut track, _) = machine_on_a_track();
        let pads = a_kick_on_pad(5, "snare");
        track.chain.devices[0].state = serde_json::to_vec(&pads).expect("written");
        assert_eq!(pads_of(&track.chain.devices[0]), Some(pads));
        // ⚠ A damaged block is the defaults, as the device plays it.
        track.chain.devices[0].state = b"{damaged".to_vec();
        assert_eq!(pads_of(&track.chain.devices[0]), Some(pads_of_default()));
    }

    /// The drum machine `device` on `track` in `session`, as it plays its pads.
    fn held(session: &crate::session::Session, track: TrackId, device: DeviceId) -> PadsJson {
        session
            .project()
            .track(track)
            .and_then(|found| found.chain.devices.iter().find(|each| each.id == device))
            .and_then(pads_of)
            .expect("the drum machine")
    }

    /// ⛔⛔ **A WRITE BUILT ON THE BLOCK FROM BEFORE AN UNDO NEVER PUTS THE
    /// UNDONE EDIT BACK** — F4-1, the M3 review's fourth round (2026-10-31).
    ///
    /// ▶ The face writes a pad's change as the WHOLE block — the change put on
    /// the block it last saw. A knob coming to rest between an undo and the
    /// face's read of it (or as a peer's edit lands) built its block on the
    /// one from before, and writing it wrote the undone tune straight back. ⛔
    /// The write carries the block it was built on, and is refused — quietly,
    /// as moved — when the machine holds another.
    #[test]
    fn a_write_built_on_the_block_from_before_an_undo_is_refused_as_moved() {
        let mut session = crate::session::Session::new(
            wavelyne_project::id::AuthorId::new(),
            &wavelyne_project::template::Template::factory(),
            0,
            None,
        );
        let (track, id) = machine_on_a_track();
        let track_id = track.id;
        session
            .commit(wavelyne_project::ops::add_track(track), 1)
            .expect("the track");
        let mut tuned = a_kick_on_pad(0, "kick");
        tuned.pads[0].tune = 5.0;
        let on = |session: &crate::session::Session| {
            session
                .project()
                .track(track_id)
                .cloned()
                .expect("the track")
        };
        let gesture = set_pads(&on(&session), id, &tuned).expect("the tune");
        session.commit(gesture, 2).expect("the tune lands");
        session.undo(3).expect("the undo");
        let undone = held(&session, track_id, id);
        assert_ne!(undone, tuned, "the undo took nothing back");

        // ⚠ The knob at rest: its turn, on the block it last saw — the tuned one.
        let mut panned = tuned.clone();
        panned.pads[0].pan = 0.5;
        let landed = match set_pads_over(&on(&session), id, &tuned, &panned)
            .expect("not refused in words")
        {
            PadsPlan::Edit(gesture) => {
                session.commit(gesture, 4).expect("it lands");
                true
            }
            PadsPlan::Moved => false,
        };
        assert_eq!(
            held(&session, track_id, id),
            undone,
            "⛔⛔ a write built on the block from before the undo landed and put the undone tune \
             back"
        );
        assert!(!landed, "⛔ it landed, and changed nothing only by luck");

        // ⚠ Built on the block the machine holds, it lands — and the order the
        // face keeps its pads in is not a move.
        let mut two = a_kick_on_pad(3, "snare");
        two.pads.extend(a_kick_on_pad(1, "kick").pads);
        let gesture = set_pads(&on(&session), id, &two).expect("two pads");
        session.commit(gesture, 5).expect("two pads land");
        let mut reordered = two.clone();
        reordered.pads.reverse();
        let mut next = reordered.clone();
        next.pads[0].pan = -0.5;
        assert!(
            matches!(
                set_pads_over(&on(&session), id, &reordered, &next),
                Ok(PadsPlan::Edit(_))
            ),
            "⛔ a write built on the block the machine holds was refused"
        );
    }

    /// ⚠ A damaged block is read as the defaults (`pads_of`), so a write built
    /// on the defaults is built on what the face was shown — not a move.
    #[test]
    fn a_write_built_on_a_damaged_blocks_defaults_lands() {
        let (mut track, id) = machine_on_a_track();
        track.chain.devices[0].state = b"{damaged".to_vec();
        assert!(matches!(
            set_pads_over(&track, id, &pads_of_default(), &a_kick_on_pad(2, "kick")),
            Ok(PadsPlan::Edit(_))
        ));
        assert!(matches!(
            set_pads_over(&track, id, &a_kick_on_pad(2, "kick"), &pads_of_default()),
            Ok(PadsPlan::Moved)
        ));
    }

    #[test]
    fn each_kit_lists_its_sounds_and_a_sound_is_heard_alone() {
        for kit in drumkits::KITS {
            let sounds = kit_sounds(kit);
            assert!(sounds.len() >= 20, "{kit} lists {}", sounds.len());
            assert!(sounds
                .iter()
                .any(|s| s.id == "kick" && s.notes.contains(&36)));
        }
        assert!(
            kit_sounds("studio").is_empty(),
            "the acoustic kit is the drummer's"
        );
        let (samples, rate) = audition("wire", "snare").expect("a snare");
        assert_eq!(rate, 48_000);
        assert!(samples.iter().any(|s| s.abs() > 0.1), "silent");
        assert!(audition("wire", "../snare").is_none());
    }
}
