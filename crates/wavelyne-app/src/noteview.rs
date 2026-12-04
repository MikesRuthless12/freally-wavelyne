//! ⛔⛔ **AN INSTRUMENT'S PICTURE, AS ITS CARD READS IT** — TASK-679C, the owner's note on the
//! look's samples (2026-11-15): *an instrument card with no picture (Grand Piano) leaves its body
//! empty — instruments need a picture too*.
//!
//! ▶ The picture is the instrument's own note, as it sounds NOW
//! (`wavelyne_dsp::devices::note_picture`): the device is built as the rack builds it — its
//! stored controls, who it is, its own data, the files its slots hold — and played its
//! demonstration; what comes out is measured. Never a shape drawn from the knobs.
//!
//! ⛔ **Two halves, because of the lock.** [`note_ask`] copies what the build needs under the
//! session's lock and reads no disk (the files are the cache's, `samples::decoded_slots`, as the
//! rack's are); [`note_view_of`] builds, plays and measures after the lock is given back.
//!
//! ⚠ **An instrument that sounds nothing answers a view with no bins**, never `None`: a sampler
//! holding no file is still an instrument, and its card says *no sound yet* instead of waiting
//! for a picture that will not come — and so is one this build declares and does not make yet
//! (Wavelyne Hardware). `None` is a device that is no stock instrument.

use std::sync::Arc;

use serde::Serialize;
use ts_rs::TS;

use wavelyne_dsp::device::Audition;
use wavelyne_dsp::devices::{note_picture, NotePicture, PLAIN_NOTE};
use wavelyne_dsp::sample::SampleData;
use wavelyne_project::id::DeviceId;
use wavelyne_project::track::{Device, DeviceKind, Domain, Track};
use wavelyne_project::Project;

use crate::plugins::device_in;

/// The rate a note's picture is rendered at — the pictures' own.
const RATE: f64 = 48_000.0;

/// ⛔⛔ **A note as an instrument plays it now**, for a card's small display and a face's large
/// one. Levels are dB under the note's own loudest bin (`0` there), on the pictures' floor.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct NoteView {
    /// The MIDI note sounded.
    pub note: u8,
    /// How long the key was held, seconds.
    pub held_s: f32,
    /// The time drawn, seconds.
    pub span_s: f32,
    /// ⛔ The note's level in each bin. **Empty when the instrument sounded nothing.**
    pub whole: Vec<f32>,
    /// Its low band's.
    pub low: Vec<f32>,
    /// Its middle band's.
    pub mid: Vec<f32>,
    /// Its high band's.
    pub high: Vec<f32>,
}

impl NoteView {
    /// ⛔ The view of an instrument that sounded nothing: the note it was asked, and no bins.
    fn silent(audition: Audition) -> Self {
        Self {
            note: audition.note,
            held_s: 0.0,
            span_s: 0.0,
            whole: Vec::new(),
            low: Vec::new(),
            mid: Vec::new(),
            high: Vec::new(),
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn of(picture: &NotePicture) -> Self {
        let narrow = |levels: &[f64]| levels.iter().map(|level| *level as f32).collect();
        Self {
            note: picture.note,
            held_s: picture.held_s as f32,
            span_s: picture.span_s as f32,
            whole: narrow(&picture.whole_db),
            low: narrow(&picture.bands_db[0]),
            mid: narrow(&picture.bands_db[1]),
            high: narrow(&picture.bands_db[2]),
        }
    }
}

/// ⛔ **What a note's picture needs of the project**, copied under the lock.
#[derive(Clone, Debug)]
pub struct NoteAsk {
    type_id: String,
    /// The device as the project holds it: its controls, its id, its own data.
    held: Device,
    /// What its slots hold, decoded — the cache's, as the rack's are.
    files: Vec<Option<Arc<SampleData>>>,
}

/// ⛔ **`device` on `track` as an instrument to draw** — `None` for anything that is no stock
/// instrument (an effect, a note device, a hosted plugin: the vendor's sound is not ours to
/// render offline). ⚠ Reads no disk.
///
/// # Errors
/// The device is not on the track.
pub fn note_ask(
    project: &Project,
    track: &Track,
    device: DeviceId,
) -> Result<Option<NoteAsk>, String> {
    let held = device_in(track, device)?;
    Ok(NoteAsk::of(
        held,
        crate::samples::decoded_slots(project, held),
    ))
}

impl NoteAsk {
    /// ⛔ **`held` as an instrument to draw**, with what its slots hold — `None` for anything
    /// that is no stock instrument. The one place that decides what is drawn as a note.
    #[must_use]
    pub fn of(held: &Device, files: Vec<Option<Arc<SampleData>>>) -> Option<Self> {
        match &held.kind {
            DeviceKind::Stock { type_id } if held.domain == Domain::Instrument => Some(Self {
                type_id: type_id.clone(),
                held: held.clone(),
                files,
            }),
            _ => None,
        }
    }
}

/// ⛔ **The note an instrument is drawn playing**: a factory instrument's own (the taxonomy's,
/// as the browser auditions it), the roster's declared demonstration, or — for one that declares
/// none because it is silent until it holds a file — middle C.
#[must_use]
pub fn note_for(type_id: &str) -> Audition {
    match wavelyne_dsp::secretarium::find(type_id) {
        Some(row) => Audition {
            note: row.note,
            ..PLAIN_NOTE
        },
        None => wavelyne_dsp::registry::find(type_id)
            .and_then(|spec| spec.audition)
            .unwrap_or(PLAIN_NOTE),
    }
}

/// ⛔⛔ **The instrument built, played its note and measured** — off the lock, off the audio
/// thread. ⚠ An instrument that sounds nothing, and one this build declares and cannot make yet,
/// answer the silent view: both make no sound, and a card that waited for them would wait for
/// ever.
#[must_use]
pub fn note_view_of(ask: &NoteAsk) -> NoteView {
    let audition = note_for(&ask.type_id);
    // ⛔ As the rack builds it, and as a conversion renders it: `clipconvert::built` is the one
    // offline build (controls, identity, data, files, settled).
    crate::clipconvert::built(Some(&ask.held), &ask.type_id, RATE, &ask.files)
        .and_then(|mut device| note_picture(device.as_mut(), audition))
        .map_or_else(
            || NoteView::silent(audition),
            |picture| NoteView::of(&picture),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::stock_device;
    use wavelyne_dsp::devices::NOTE_BINS;
    use wavelyne_project::id::AuthorId;
    use wavelyne_project::ops;
    use wavelyne_project::track::TrackKind;

    /// A project with one MIDI track holding `type_ids`' devices. Answers the devices' ids.
    fn project_with(type_ids: &[&str]) -> (Project, wavelyne_project::id::TrackId, Vec<DeviceId>) {
        let mut project = Project::new(AuthorId::nil(), "Pictures", 0);
        let mut track = Track::new(TrackKind::Midi, "Keys");
        let mut ids = Vec::new();
        for type_id in type_ids {
            let device =
                stock_device(type_id).unwrap_or_else(|| panic!("{type_id} is not on the roster"));
            ids.push(device.id);
            track.chain.devices.push(device);
        }
        let track_id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("valid")
            .expect("changed");
        (project, track_id, ids)
    }

    fn view(
        project: &Project,
        track: wavelyne_project::id::TrackId,
        device: DeviceId,
    ) -> Option<NoteView> {
        let found = project.track(track).expect("the track");
        note_ask(project, found, device)
            .expect("on the track")
            .map(|ask| note_view_of(&ask))
    }

    /// A factory instrument's id by its name.
    fn factory(name: &str) -> String {
        wavelyne_dsp::secretarium::all()
            .into_iter()
            .find(|row| row.name == name)
            .unwrap_or_else(|| panic!("no factory instrument is named {name}"))
            .id
    }

    #[test]
    fn an_instrument_is_drawn_and_an_effect_is_not() {
        // ▶ The owner's note: a Grand Piano's card had nothing in its body.
        let piano = factory("Grand Piano");
        let (project, track, ids) = project_with(&[&piano, "reverb"]);
        let drawn = view(&project, track, ids[0]).expect("an instrument");
        assert_eq!(drawn.whole.len(), NOTE_BINS);
        assert_eq!(drawn.low.len(), NOTE_BINS);
        assert_eq!(drawn.mid.len(), NOTE_BINS);
        assert_eq!(drawn.high.len(), NOTE_BINS);
        assert!(drawn.span_s > 0.0 && drawn.held_s > 0.0);
        assert!(drawn.whole.contains(&0.0), "its loudest bin");
        #[allow(clippy::cast_possible_truncation)]
        let floor = wavelyne_dsp::devices::FLOOR_DB as f32;
        assert!(drawn
            .whole
            .iter()
            .all(|level| (floor..=0.0).contains(level)));
        // ⚠ The note the browser auditions it on, never a guess.
        let row = wavelyne_dsp::secretarium::find(&piano).expect("a factory instrument");
        assert_eq!(drawn.note, row.note);
        // ⛔ An effect has no note: it is not asked, so its card draws its own picture or none.
        assert_eq!(view(&project, track, ids[1]), None);
    }

    #[test]
    fn the_picture_follows_the_controls_the_project_holds() {
        // ▶ Never a stand-in: the device is built with the PROJECT's controls, so the same
        // instrument with a control moved draws another note.
        let (mut project, track, ids) = project_with(&["modelled_synth"]);
        let before = view(&project, track, ids[0]).expect("an instrument");
        assert!(!before.whole.is_empty(), "the synth sounds at its defaults");
        let spec = wavelyne_dsp::registry::find("modelled_synth").expect("on the roster");
        let moved = spec.params.iter().enumerate().any(|(at, param)| {
            [param.min, param.max].into_iter().any(|value| {
                let Some(edit) = wavelyne_project::chain::set_param(
                    project.track(track).expect("there"),
                    ids[0],
                    at,
                    value,
                ) else {
                    return false;
                };
                let mut tried = project.clone();
                if tried.commit(edit, 2).is_err() {
                    return false;
                }
                view(&tried, track, ids[0]).is_some_and(|after| after != before)
            })
        });
        assert!(moved, "no stored control changed the synth's picture");
        // ⚠ And unmoved, it is the same picture: nothing in it is random.
        assert_eq!(view(&project, track, ids[0]), Some(before));
        let _ = &mut project;
    }

    #[test]
    fn an_instrument_that_sounds_nothing_says_so_with_no_bins() {
        // ▶ A sampler with no file is silent. Its card must say so, not wait for ever and not
        // draw a made-up shape.
        let (project, track, ids) = project_with(&["sampler"]);
        let silent = view(&project, track, ids[0]).expect("still an instrument");
        assert!(silent.whole.is_empty());
        assert!(silent.low.is_empty() && silent.mid.is_empty() && silent.high.is_empty());
        assert_eq!(silent.note, PLAIN_NOTE.note);
    }

    #[test]
    fn every_factory_family_and_every_roster_instrument_answers() {
        // ⛔ Every stock instrument a producer can put on a track gets an answer: drawn, or
        // silent with no bins. One of each factory family (the first), and the whole roster.
        let mut seen = std::collections::BTreeSet::new();
        let mut type_ids: Vec<String> = wavelyne_dsp::secretarium::all()
            .into_iter()
            .filter(|row| seen.insert(row.family.name()))
            .map(|row| row.id)
            .collect();
        type_ids.extend(
            wavelyne_dsp::registry::ALL
                .iter()
                .filter(|spec| spec.domain == wavelyne_dsp::device::Domain::Instrument)
                .map(|spec| spec.type_id.to_owned()),
        );
        let mut drawn = 0;
        for type_id in &type_ids {
            let Some(device) = stock_device(type_id) else {
                continue;
            };
            let mut project = Project::new(AuthorId::nil(), "Pictures", 0);
            let mut track = Track::new(TrackKind::Midi, "Keys");
            let id = device.id;
            track.chain.devices.push(device);
            let track_id = track.id;
            project
                .commit(ops::add_track(track), 1)
                .expect("valid")
                .expect("changed");
            let answered = view(&project, track_id, id)
                .unwrap_or_else(|| panic!("{type_id} is an instrument and was not answered"));
            assert!(
                answered.whole.is_empty() || answered.whole.len() == NOTE_BINS,
                "{type_id}"
            );
            drawn += usize::from(!answered.whole.is_empty());
        }
        // ⚠ Every factory family sounds; only the roster's file players, and what this build
        // declares and does not make yet, are silent.
        assert!(drawn >= seen.len(), "{drawn} drawn of {}", type_ids.len());
    }
}
