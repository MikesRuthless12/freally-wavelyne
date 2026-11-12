//! ⛔⛔ **THE DRUM GRID'S STEP SEQUENCER** — TASK-380A (Freally Handscore's
//! FR-147 step sequencer, folded into Wavelyne's drum grid rather than brought
//! as a second surface; its `Sequencer.tsx` did not come).
//!
//! The grid itself is the piano roll's notes drawn as steps
//! (`components/editors/drumgrid`). This is the half that needs the model:
//!
//! - [`swing_gesture`]: **Swing, 50–75 %**, on `wavelyne_score::drums::edit`'s
//!   rule — the pattern's swing and the off-beat hits it moves, one undo step;
//! - [`machine_of`]: **the track's drum machine**, when its instrument is one,
//!   so the grid names its rows by the machine's pads;
//! - [`pad_choke_gesture`]: **the choke picker on a drum-machine track** writes
//!   the pad's own Choke control (TASK-380's decision: one choke, one home).
//!
//! ⚠ Mute and solo are the lanes' (`Track::drum_lanes`, `track::kit_plays`),
//! asked by playback, the export and the preview alike — nothing here.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_dsp::devices::drums::SampleJson;
use wavelyne_project::id::{MidiSourceId, TrackId};
use wavelyne_project::op::OpKind;
use wavelyne_project::ops::{self, Gesture};
use wavelyne_project::project::Project;
use wavelyne_project::track::Track;
use wavelyne_score::drums::edit::{step_of, step_tick, STEP};

use crate::arrangement::EditError;

/// ⛔ **The track's drum machine, as the grid reads it** — TASK-380A.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorDrumMachine {
    /// Which device it is.
    pub device: String,
    /// Its Root Note: the note pad 1 plays.
    pub root: u8,
    /// Its sixteen pads, pad 1 first. ⚠ Fewer when the root sits so high that
    /// the top pads would be past MIDI's last note.
    pub pads: Vec<EditorPad>,
}

/// ⛔ **One pad, as the grid names a row by it.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorPad {
    /// The note it plays.
    pub note: u8,
    /// ⚠ The kit sound it plays (`kick`, `hat_open`) — the page names it
    /// `score:drums.sound.<id>`, in the producer's language. `None` for a file.
    pub sound: Option<String>,
    /// ⚠ The file it plays, by the name the project keeps for it (TASK-380D).
    pub file: Option<String>,
    /// ⛔ Its Choke control: 0 none, else the group.
    pub choke: u8,
}

/// ⛔ **The track's drum machine** — `None` when its instrument is not one.
///
/// ⚠ **The instrument the track sounds through** (`clipconvert::instrument_of`:
/// the one in the slot, switched on), so a machine switched off names nothing.
/// ⚠ A pad is named as the machine plays it: its first layer's sound or its
/// file when it is shaped; else its file; else its kit's own sound for its
/// note (`drums::strike`'s order).
#[must_use]
pub fn machine_of(project: &Project, track: &Track) -> Option<EditorDrumMachine> {
    let device = crate::clipconvert::instrument_of(track)?;
    let pads = crate::drumpads::pads_of(device)?;
    let spec = wavelyne_dsp::registry::find(crate::drumpads::TYPE_ID)?;
    let value = |index: usize| {
        device
            .params
            .get(index)
            .copied()
            .or_else(|| spec.params.get(index).map(|param| param.default))
            .unwrap_or(0.0)
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let root = value(ROOT).round().clamp(0.0, 127.0) as u8;
    let kit = pads
        .kit
        .clone()
        .unwrap_or_else(|| wavelyne_dsp::drumkits::KITS[0].to_owned());
    let sounds = wavelyne_dsp::drumkits::sounds_of(&kit);
    let file = |pad: usize| crate::samples::file_on(project, device, pad);
    let pads = (0..PADS)
        .filter_map(|pad| {
            let note = root.checked_add(u8::try_from(pad).ok()?)?;
            if note > 127 {
                return None;
            }
            let shaped = pads
                .pads
                .iter()
                .find(|each| usize::from(each.pad) == pad)
                .and_then(|each| each.layers.first());
            let (sound, file) = match shaped.map(|layer| &layer.sample) {
                Some(SampleJson::Own { sound, .. }) => (Some(sound.clone()), None),
                Some(SampleJson::Slot) => (None, file(pad)),
                None => match file(pad) {
                    Some(name) => (None, Some(name)),
                    None => (
                        sounds
                            .iter()
                            .find(|(_, notes, _)| notes.contains(&note))
                            .map(|(id, _, _)| (*id).to_owned()),
                        None,
                    ),
                },
            };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let choke = value(choke_index(pad)).round().clamp(0.0, 15.0) as u8;
            Some(EditorPad {
                note,
                sound,
                file,
                choke,
            })
        })
        .collect();
    Some(EditorDrumMachine {
        device: device.id.to_string(),
        root,
        pads,
    })
}

/// The drum machine's Root Note control (`Wavelyne Drum Machine`'s index 0, kept).
const ROOT: usize = 0;
/// How many pads.
const PADS: usize = 16;
/// The highest Choke group (the control's range, 0–15).
const MAX_CHOKE: u8 = 15;

/// ⛔ **Pad `pad`'s Choke control** — `Wavelyne Drum Machine`'s indices, which the machine
/// keeps: Root, Choke Fade, Level, sixteen Levels, then sixteen Chokes. ⚠ The
/// test below holds it to the registry's `choke1`…`choke16`.
const fn choke_index(pad: usize) -> usize {
    3 + PADS + pad
}

/// ⛔⛔ **A NEW SWING FOR A PATTERN, ONE UNDO STEP** — TASK-380A.
///
/// ⛔ **`wavelyne_score::drums::edit`'s rule, on Wavelyne's notes** (the same
/// 960 PPQ): a step is a sixteenth, the odd ones the swing's share of a
/// sixteenth late; a hit sits in its nearest step. A hit **exactly** on an
/// off-beat step moves to where the new swing puts that step — so swinging
/// back returns it exactly — and one played off the grid stays where it was
/// played. A step the swing would push past the pattern's end stays.
///
/// ⚠ The swing and every move are ONE gesture: one press of undo puts the
/// grid and its hits back together.
///
/// # Errors
/// A sentence the grid can show: no such pattern, or a swing past 75 %.
pub fn swing_gesture(project: &Project, id: MidiSourceId, swing: u8) -> Result<Gesture, EditError> {
    let pattern = project
        .midi_source(id)
        .ok_or_else(|| "there is no such pattern".to_owned())?;
    if swing > wavelyne_project::source::MAX_SWING {
        return Err("a swing runs from 50 to 75 percent".to_owned());
    }
    let amount = |percent: u8| f32::from(percent) / 50.0;
    let (before, after) = (amount(pattern.swing), amount(swing));
    let length = u32::try_from(pattern.length_ticks).unwrap_or(u32::MAX);
    let steps = length.div_ceil(STEP);
    let moves: Vec<_> = pattern
        .notes
        .values()
        .filter_map(|note| {
            let start = u32::try_from(note.start_tick).ok()?;
            let step = step_of(start, before, steps);
            if step.is_multiple_of(2) || start != step_tick(step, before) {
                return None;
            }
            let to = step_tick(step, after);
            (to < length && to != start).then_some((note.id, u64::from(to)))
        })
        .collect();
    let (_, mut edits) = ops::set_pattern_swing(id, swing);
    if !moves.is_empty() {
        edits.extend(ops::move_notes(id, &moves).1);
    }
    Ok((OpKind::EditNotes, edits))
}

/// ⛔⛔ **THE CHOKE PICKER ON A DRUM-MACHINE ROW** — TASK-380A.
///
/// ⛔ The pad's own **Choke** control is written (`panel::set_param`, which
/// completes a short list first, so one undo step), and a group the lane had
/// is cleared in the same gesture: a pad choked twice — by the lane's note-offs
/// and by the machine's fade — would be two answers to one question.
///
/// # Errors
/// A sentence the grid can show: no drum machine, a note no pad plays, or a
/// group past the control's 15.
pub fn pad_choke_gesture(
    project: &Project,
    track: TrackId,
    pitch: u8,
    group: Option<u8>,
) -> Result<Gesture, EditError> {
    let held = project
        .track(track)
        .ok_or_else(|| "there is no such track".to_owned())?;
    let machine = machine_of(project, held)
        .ok_or_else(|| "this track's instrument is not a drum machine".to_owned())?;
    let pad = machine
        .pads
        .iter()
        .position(|pad| pad.note == pitch)
        .ok_or_else(|| "no pad of the drum machine plays that note".to_owned())?;
    let group = group.unwrap_or(0);
    if group > MAX_CHOKE {
        return Err("a pad's choke group runs from 1 to 15".to_owned());
    }
    let device = crate::clipconvert::instrument_of(held)
        .map(|device| device.id)
        .ok_or_else(|| "this track's instrument is not a drum machine".to_owned())?;
    let (kind, mut edits) =
        crate::panel::set_param(held, device, choke_index(pad), f64::from(group))
            .ok_or_else(|| "the pad's choke cannot be written".to_owned())?;
    if let Some(lane) = wavelyne_project::track::lane_for(&held.drum_lanes, pitch)
        .filter(|lane| lane.choke_group.is_some())
    {
        let cleared = wavelyne_project::track::DrumLane {
            choke_group: None,
            ..lane.clone()
        };
        edits.extend(ops::set_drum_lane(track, cleared).1);
    }
    Ok((kind, edits))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_dsp::devices::drums::{
        decode_pads, AmpJson, EditsJson, FilterJson, LayerJson, PadJson, SampleJson,
    };
    use wavelyne_project::source::MidiSource;
    use wavelyne_project::track::{DeviceChain, DrumLane, TrackKind};
    use wavelyne_project::AuthorId;

    fn commit(project: &mut Project, gesture: Gesture, at: i64) {
        match project.commit(gesture, at) {
            Ok(Some(_)) => {}
            Ok(None) => panic!("the gesture changed nothing"),
            Err(error) => panic!("refused: {error}"),
        }
    }

    /// A drum track holding a drum machine, and a one-bar pattern of `hits`
    /// (tick, pitch).
    fn kit(hits: &[(u64, u8)]) -> (Project, TrackId, MidiSourceId) {
        let mut project = Project::new(AuthorId::nil(), "Beat", 0);
        let mut track = Track::new(TrackKind::Midi, "Drums");
        track.chain = DeviceChain {
            devices: vec![crate::plugins::device_from(
                crate::plugins::stock_descriptor(crate::drumpads::TYPE_ID)
                    .expect("the drum machine"),
            )],
        };
        let track_id = track.id;
        commit(&mut project, ops::add_track(track), 1);
        let mut pattern = MidiSource::empty("Beat", 3_840);
        let source = pattern.id;
        for (tick, pitch) in hits {
            let note = ops::note(AuthorId::nil(), *tick, 120, *pitch, 100);
            pattern.notes.insert(note.id, note);
        }
        commit(&mut project, ops::add_midi_source(pattern), 2);
        (project, track_id, source)
    }

    fn starts(project: &Project, source: MidiSourceId) -> Vec<(u64, u8)> {
        let pattern = project.midi_source(source).expect("the pattern");
        let mut out: Vec<(u64, u8)> = pattern
            .notes
            .values()
            .map(|note| (note.start_tick, note.pitch))
            .collect();
        out.sort_unstable();
        out
    }

    /// ⛔ **Swing moves only what the grid holds, and swinging back returns it
    /// exactly** — `drums::edit`'s rule, on Wavelyne's notes.
    #[test]
    fn swing_moves_the_off_beats_on_the_grid_and_back_exactly() {
        // A kick on the beat, a hat on the off-beat sixteenth, a hat played
        // 10 ticks late of the next off-beat (off the grid) and a snare.
        let (mut project, _, source) = kit(&[(0, 36), (240, 42), (730, 42), (960, 38)]);
        let gesture = swing_gesture(&project, source, 16).expect("a swing");
        assert_eq!(gesture.1.len(), 2, "the swing and the one hit it moves");
        commit(&mut project, gesture, 3);
        assert_eq!(project.midi_source(source).map(|p| p.swing), Some(16));
        // ⚠ 66 %: 16 × 4.8 = 76.8, the late part rounded as `step_tick` does.
        assert_eq!(
            starts(&project, source),
            vec![(0, 36), (317, 42), (730, 42), (960, 38)],
            "the swing moved the wrong hits"
        );

        let back = swing_gesture(&project, source, 0).expect("back");
        commit(&mut project, back, 4);
        assert_eq!(
            starts(&project, source),
            vec![(0, 36), (240, 42), (730, 42), (960, 38)],
            "swinging back did not return the hat exactly"
        );
        assert!(swing_gesture(&project, source, 26).is_err(), "past 75 %");
    }

    /// ⛔ **The grid's rows are named by the machine's pads** — its kit's
    /// sound for an unshaped pad, the first layer's for a shaped one.
    #[test]
    fn the_rows_are_named_by_the_machines_pads() {
        let (mut project, track_id, _) = kit(&[]);
        let track = project.track(track_id).expect("the track").clone();
        let device = track.chain.devices[0].id;
        let machine = machine_of(&project, &track).expect("a drum machine");
        assert_eq!(machine.device, device.to_string());
        assert_eq!(machine.root, 36);
        assert_eq!(machine.pads.len(), 16);
        assert_eq!(machine.pads[0].note, 36);
        assert_eq!(machine.pads[0].sound.as_deref(), Some("kick"));
        // ⚠ The hats choke by default (TASK-380).
        assert_eq!(machine.pads[6].choke, 1);

        let mut pads = decode_pads(&[]).expect("the defaults");
        pads.pads.push(PadJson {
            pad: 0,
            layers: vec![LayerJson {
                sample: SampleJson::Own {
                    kit: "floor".to_owned(),
                    sound: "snare".to_owned(),
                },
                gain_db: 0.0,
                pan: 0.0,
                tune: 0.0,
                start_ms: 0.0,
                vel_lo: 1,
                vel_hi: 127,
                edits: EditsJson::default(),
            }],
            round_robin: false,
            amp: AmpJson::default(),
            tune: 0.0,
            pitch_amount: 0.0,
            pitch_decay_ms: 100.0,
            filter: FilterJson::default(),
            pan: 0.0,
        });
        let set = crate::drumpads::set_pads(&track, device, &pads).expect("pads");
        commit(&mut project, set, 3);
        let track = project.track(track_id).expect("the track").clone();
        let machine = machine_of(&project, &track).expect("a drum machine");
        assert_eq!(machine.pads[0].sound.as_deref(), Some("snare"));

        let plain = Track::new(TrackKind::Midi, "Keys");
        assert_eq!(machine_of(&project, &plain), None, "no machine, no pads");
    }

    /// ⛔ **The choke picker on a pad's row writes the pad's Choke control**,
    /// and a group the lane already had goes in the same undo step.
    #[test]
    fn the_choke_picker_writes_the_pads_choke_control() {
        let (mut project, track_id, _) = kit(&[]);
        commit(
            &mut project,
            ops::set_drum_lane(
                track_id,
                DrumLane {
                    pitch: 38,
                    name: String::new(),
                    muted: false,
                    choke_group: Some(2),
                    soloed: false,
                },
            ),
            3,
        );
        let gesture = pad_choke_gesture(&project, track_id, 38, Some(3)).expect("a pad's choke");
        commit(&mut project, gesture, 4);
        let track = project.track(track_id).expect("the track").clone();
        let machine = machine_of(&project, &track).expect("a drum machine");
        assert_eq!(
            machine.pads[2].choke, 3,
            "the snare pad's Choke was not written"
        );
        assert_eq!(
            track.drum_lanes[0].choke_group, None,
            "the lane kept a second choke"
        );
        assert!(
            pad_choke_gesture(&project, track_id, 20, Some(1)).is_err(),
            "a note below the pads"
        );
        assert!(
            pad_choke_gesture(&project, track_id, 38, Some(16)).is_err(),
            "a group past the control's 15"
        );
    }

    /// ⚠ `choke_index` and `ROOT` are `Wavelyne Drum Machine`'s indices: held to the registry.
    #[test]
    fn the_pad_controls_are_the_registrys() {
        let spec = wavelyne_dsp::registry::find(crate::drumpads::TYPE_ID).expect("drum_machine");
        assert_eq!(spec.params[ROOT].id, "root");
        for pad in 0..PADS {
            assert_eq!(
                spec.params[choke_index(pad)].id,
                format!("choke{}", pad + 1)
            );
        }
    }
}
