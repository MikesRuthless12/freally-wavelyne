//! ⛔⛔ **WAVELYNE GROOVE'S LIBRARY AND ITS PRINT** — TASK-447 (Freally Feel's plan, its FR-011,
//! FR-015 and FR-016).
//!
//! - **The library**: the forty factory feels (read-only, in the device) and the producer's
//!   own, each a `.feel.toml` in Wavelyne's data folder under `feels/` ([`library`]). A file
//!   that does not read is listed with its reason, never skipped in silence; a save is refused
//!   whole if it does not read back, names an outside source, or would take a factory feel's id.
//! - **The print**: a drum clip re-timed by a track's Groove, written as a new MIDI clip right
//!   after it ([`print_clip`]) — non-destructive, one undo — so the feel can be kept with the
//!   device taken away.
//!
//! ⚠ Off the audio thread, and reading the disk: the commands that call this are `async`.

use std::path::PathBuf;

use wavelyne_dsp::devices::groove::{self, feel::Feel};
use wavelyne_project::id::{ClipId, DeviceId};
use wavelyne_project::ops::Gesture;
use wavelyne_project::track::Track;
use wavelyne_project::{ClipContent, Project};
use serde::Serialize;
use ts_rs::TS;

/// The folder a producer's feels live in, under Wavelyne's data folder.
const FOLDER: &str = "feels";
/// The most user feels read.
const MOST: usize = 500;
/// Wavelyne Groove's `type_id`.
const GROOVE: &str = "groove";
/// Wavelyne Groove Kit's `type_id`.
const GROOVE_KIT: &str = "groove_kit";

/// ⛔ **One feel of the library, as the face lists it.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct GrooveFeelEntry {
    /// Its id — a factory feel's, or the producer's file's.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its genres.
    pub genre: Vec<String>,
    /// One of the forty, read-only.
    pub factory: bool,
    /// Whether the owner has judged it by ear (a factory feel; a user's own is theirs).
    pub reviewed: bool,
    /// ⛔ Why a user's file does not read, when it does not — the parser's words.
    pub problem: Option<String>,
}

/// The user's folder, or `None` with no data folder.
fn folder() -> Option<PathBuf> {
    crate::store::data_dir().map(|dir| dir.join(FOLDER))
}

/// ⛔ **A producer's own feel, listed** — theirs, so judged by them.
fn own_entry(feel: Feel) -> GrooveFeelEntry {
    GrooveFeelEntry {
        id: feel.id,
        name: feel.name,
        genre: feel.genre,
        factory: false,
        reviewed: true,
        problem: None,
    }
}

/// ⛔ **A producer's file that does not read, listed by its name** with the reason.
fn unreadable(stem: &str, problem: String) -> GrooveFeelEntry {
    GrooveFeelEntry {
        id: stem.to_owned(),
        name: stem.to_owned(),
        genre: Vec::new(),
        factory: false,
        reviewed: false,
        problem: Some(problem),
    }
}

/// ⛔⛔ **THE LIBRARY**: the forty, then the producer's own, by name.
#[must_use]
pub fn library() -> Vec<GrooveFeelEntry> {
    let mut entries: Vec<GrooveFeelEntry> = groove::factory()
        .iter()
        .map(|feel| GrooveFeelEntry {
            id: feel.id.clone(),
            name: feel.name.clone(),
            genre: feel.genre.clone(),
            factory: true,
            reviewed: feel.provenance.reviewed,
            problem: None,
        })
        .collect();
    let mut own = Vec::new();
    if let Some(dir) = folder() {
        if let Ok(read) = std::fs::read_dir(dir) {
            for entry in read.flatten().take(MOST) {
                let path = entry.path();
                let Some(stem) = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .and_then(|name| name.strip_suffix(".feel.toml"))
                else {
                    continue;
                };
                let text = std::fs::read(&path)
                    .ok()
                    .filter(|bytes| bytes.len() <= groove::feel::MAX_FILE_BYTES)
                    .and_then(|bytes| String::from_utf8(bytes).ok());
                own.push(match text.as_deref().map(Feel::parse) {
                    Some(Ok(feel)) => own_entry(feel),
                    Some(Err(error)) => unreadable(stem, error.to_string()),
                    None => unreadable(stem, "not a readable text file".to_owned()),
                });
            }
        }
    }
    own.sort_by_cached_key(|entry| entry.name.to_lowercase());
    entries.extend(own);
    entries
}

/// ⛔ **A feel's file, by id** — a factory feel's own text, or the producer's file.
///
/// # Errors
///
/// No such feel, or one that does not read.
pub fn read(id: &str) -> Result<String, String> {
    if let Some((_, text)) = groove::FACTORY.iter().find(|(factory, _)| *factory == id) {
        return Ok((*text).to_owned());
    }
    // ⚠ The id is checked as a feel's id is, so no path can be built from it.
    if !groove::feel::is_id(id) {
        return Err("not a feel".to_owned());
    }
    let dir = folder().ok_or_else(|| "no data folder".to_owned())?;
    let text = std::fs::read_to_string(dir.join(format!("{id}.feel.toml")))
        .map_err(|error| error.to_string())?;
    Feel::parse(&text).map_err(|error| error.to_string())?;
    Ok(text)
}

/// ⛔⛔ **A FEEL SAVED TO THE LIBRARY** — read first, refused whole if it does not read back,
/// names an outside source, or would take one of the forty's ids.
///
/// # Errors
///
/// The reason, in the parser's words or in plain ones.
pub fn save(text: &str) -> Result<GrooveFeelEntry, String> {
    let feel = Feel::parse(text).map_err(|error| error.to_string())?;
    if groove::FACTORY.iter().any(|(id, _)| *id == feel.id) {
        return Err(format!(
            "{} is one of the factory feels: give yours its own id",
            feel.id
        ));
    }
    let written = feel.to_toml();
    if Feel::parse(&written).as_ref() != Ok(&feel) {
        return Err("the feel did not read back as written".to_owned());
    }
    let dir = folder().ok_or_else(|| "no data folder".to_owned())?;
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    std::fs::write(dir.join(format!("{}.feel.toml", feel.id)), written)
        .map_err(|error| error.to_string())?;
    Ok(own_entry(feel))
}

/// ⛔ **A feel's id from its name**: lower case, words joined by dashes, nothing else.
#[must_use]
pub fn id_for(name: &str) -> String {
    let mut id = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            id.push(c.to_ascii_lowercase());
        } else if !id.is_empty() && !id.ends_with('-') {
            id.push('-');
        }
    }
    let id = id
        .trim_end_matches('-')
        .chars()
        .take(56)
        .collect::<String>();
    if id.is_empty() {
        "my-feel".to_owned()
    } else {
        format!("my-{id}")
    }
}

/// ⛔⛔ **WHAT A TRACK'S GROOVE PLAYS NOW, SAVED AS A FEEL OF THE PRODUCER'S** — baked from its
/// controls (`groove::bake`) and saved to the library.
///
/// # Errors
///
/// No such Groove, or a save refused (see [`save`]).
pub fn save_current(
    project: &Project,
    track: wavelyne_project::TrackId,
    device: DeviceId,
    name: &str,
) -> Result<GrooveFeelEntry, String> {
    save(&baked(project, track, device, name)?.to_toml())
}

/// ⛔ **What [`save_current`] saves**, baked and not yet written.
///
/// ⛔ R4-10: a Groove Kit's controls are read as the kit's ([`kit_as_groove`]). ▶ They were read
/// by Groove's indices — the kit's Pattern as Feel A, its Blend as the Depth — so the kit's
/// *Save as a feel* saved another feel: at the kit's own defaults (Laid-Back Backbeat, Depth
/// 100 %), a flat grid.
fn baked(
    project: &Project,
    track: wavelyne_project::TrackId,
    device: DeviceId,
    name: &str,
) -> Result<Feel, String> {
    let held = project
        .track(track)
        .and_then(|found| found.chain.devices.iter().find(|d| d.id == device))
        .ok_or_else(|| "no such Groove on this track".to_owned())?;
    let kit_params;
    let params: &[f64] = if crate::plugins::is_stock(held, GROOVE) {
        &held.params
    } else if crate::plugins::is_stock(held, GROOVE_KIT) {
        kit_params = kit_as_groove(&held.params);
        &kit_params
    } else {
        return Err("that device is not Wavelyne Groove or its kit".to_owned());
    };
    let custom = groove::custom_from_state(&held.state).unwrap_or_else(Feel::grid);
    let name = name.trim();
    let name = if name.is_empty() { "My Feel" } else { name };
    Ok(groove::bake(
        params,
        &custom,
        &id_for(name),
        name,
        "you",
        &crate::finalcheck::specgate::today(),
    ))
}

/// ⛔ **A Groove Kit's controls, where Groove keeps the same ones** — Feel A, Feel B, Blend and
/// Depth by their ids, Between Steps on Interpolate (the kit always reads between the steps), and
/// every lane at its default (the kit has no lane controls) — so one bake reads them both.
fn kit_as_groove(held: &[f64]) -> Vec<f64> {
    let (Some(kit), Some(groove_spec)) = (
        wavelyne_dsp::registry::find(GROOVE_KIT),
        wavelyne_dsp::registry::find(GROOVE),
    ) else {
        return Vec::new();
    };
    let kit_values = kit.completed(held);
    let mut values = groove_spec.defaults();
    for id in ["feel_a", "feel_b", "blend", "depth"] {
        let value = kit.index_of(id).and_then(|at| kit_values.get(at));
        let slot = groove_spec.index_of(id).and_then(|at| values.get_mut(at));
        if let (Some(value), Some(slot)) = (value, slot) {
            *slot = *value;
        }
    }
    if let Some(slot) = groove_spec
        .index_of("between")
        .and_then(|at| values.get_mut(at))
    {
        *slot = 1.0;
    }
    values
}

/// ⛔⛔ **A DRUM CLIP PRINTED IN ITS TRACK'S FEEL** — a new MIDI clip, right after `clip` on
/// its track, holding its notes re-timed and re-weighted as `device` (an Wavelyne Groove on
/// that track) plays them there. ⚠ The original is untouched: one undo takes the print away.
///
/// # Errors
///
/// No such clip, not a MIDI clip, or no such Groove on its track.
pub fn print_clip(project: &Project, clip: ClipId, device: DeviceId) -> Result<Gesture, String> {
    let found = project
        .clip(clip)
        .ok_or_else(|| "no such clip".to_owned())?;
    let ClipContent::Midi { source_id, .. } = &found.content else {
        return Err("only a MIDI clip can be printed in a feel".to_owned());
    };
    let source = project
        .midi_source(*source_id)
        .ok_or_else(|| "the clip's notes are gone".to_owned())?;
    let track = project
        .track(found.track_id)
        .ok_or_else(|| "the clip's track is gone".to_owned())?;
    // ⚠ Only a Groove re-times a clip: the kit plays what arrives where it arrives.
    let groove_device = track
        .chain
        .devices
        .iter()
        .find(|d| d.id == device && crate::plugins::is_stock(d, GROOVE))
        .ok_or_else(|| "no such Groove on the clip's track".to_owned())?;
    let custom = groove::custom_from_state(&groove_device.state).unwrap_or_else(Feel::grid);
    // ⚠ The controls read once, for every note of the clip.
    let (feel_a, feel_b, settings) = groove::settings_of(&groove_device.params);
    let feel_name = groove::factory()
        .get(feel_a)
        .map_or_else(|| custom.name.clone(), |feel| feel.name.clone());
    let ppq = f64::from(wavelyne_project::project::PPQ);
    let start = found.start_tick.saturating_add(found.length_ticks);
    // ⛔ R4-9: what the clip PLAYS, as the device hears it — through the one placement
    // (`clipwindow::notes_in_window`): the pitch that sounds (the track's Drum Map, the
    // placement's transposition) picks the lane, and only the notes inside the clip's window
    // move. ▶ Every note of the pattern was read by its stored pitch: a kick the clip transposes
    // onto the snare was printed in the kick's feel, and a note the trim hid was moved into the
    // window and printed audible.
    let mut moved = source.clone();
    for heard in crate::clipwindow::notes_in_window(project, found) {
        let Some(lane) = groove::feel::lane_of(heard.pitch) else {
            continue;
        };
        // ⚠ Where the note will sound in the printed clip — what the feel reads.
        let song = start.saturating_add(heard.on_tick.saturating_sub(found.start_tick));
        #[allow(clippy::cast_precision_loss)]
        let quarters = song as f64 / ppq;
        let tempo = wavelyne_project::timeline::tempo_at(song, project.tempo_map());
        let (offset_ms, ratio) =
            groove::shape_in(&custom, feel_a, feel_b, &settings, lane, quarters, tempo);
        let ticks = offset_ms * 0.001 * tempo / 60.0 * ppq;
        let Some(note) = moved.notes.get_mut(&heard.note.id) else {
            continue;
        };
        // ⚠ Never moved before the window, where the trim would hide it.
        #[allow(clippy::cast_precision_loss)]
        let earliest = found.content_offset_ticks as f64;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let to = (note.start_tick as f64 + ticks).round().max(earliest) as u64;
        note.start_tick = to;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let velocity = (f64::from(note.velocity) * ratio).round().clamp(1.0, 127.0) as u8;
        note.velocity = velocity;
    }
    let printed = moved.forked(format!("{} ({feel_name})", source.name));
    let mut placed = found.clone();
    placed.id = ClipId::new();
    placed.start_tick = start;
    if let ClipContent::Midi { source_id, .. } = &mut placed.content {
        *source_id = printed.id;
    }
    Ok(wavelyne_project::ops::capture_take(printed, placed))
}

/// ⛔⛔ **A FEEL FROM THE LIBRARY, PUT ON A TRACK'S GROOVE — ONE UNDO STEP**, as every preset is:
/// its text into the device's Custom, and the feel control (`feel_param`: Feel A on Groove, the
/// kit's own Feel on Groove Kit) turned to Custom, in ONE operation. ▶ It was two commits — the
/// face set the text, then turned the knob — so one Ctrl+Z left the feel loaded and the knob on
/// another (found by `probe-m7`'s preset check). ⚠ Refused whole when the feel does not read.
pub fn load_feel(
    track: &Track,
    device: DeviceId,
    text: &str,
    feel_param: usize,
    custom: f64,
) -> Result<Gesture, String> {
    Feel::parse(text).map_err(|error| error.to_string())?;
    // ⛔ The device's own data, by its own grain (`set_device_state`) — NOT `chain::set_state`,
    // a whole-track replace: that keeps a stored state against an incoming empty one (what a
    // room's stripped copy looks like), so its undo never took a loaded feel back.
    let state = wavelyne_project::chain::set_device_state(track, device, text.as_bytes().to_vec())
        .ok_or_else(|| "that device is not on this track, or the feel is too large".to_owned())?;
    // And the knob turned to it, as a knob turns (a short list completed from the device's own
    // defaults) — in the same operation.
    let (kind, mut edits) = crate::panel::set_param(track, device, feel_param, custom)
        .ok_or_else(|| "that control is not on this device".to_owned())?;
    edits.insert(0, state);
    Ok((kind, edits))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::MidiSource;

    #[test]
    fn the_factory_forty_are_in_the_library_first() {
        let entries = library();
        assert!(entries.len() >= 40);
        assert!(entries[..40]
            .iter()
            .all(|entry| entry.factory && entry.problem.is_none()));
        assert_eq!(entries[1].name, "Laid-Back Backbeat");
        assert!(read("laid-back-backbeat").is_ok());
        assert!(read("../escape").is_err(), "a path was built from an id");
    }

    /// ⛔ One Ctrl+Z after a library feel takes back the feel AND the knob turned to it.
    #[test]
    fn a_feel_from_the_library_is_one_undo_step() {
        use wavelyne_project::template::Template;
        use wavelyne_project::track::{Device, DeviceKind, Domain, TrackKind};
        use wavelyne_project::{ops, AuthorId};
        let mut session =
            crate::session::Session::new(AuthorId::new(), &Template::factory(), 0, None);
        let track = Track::new(TrackKind::Midi, "Beat");
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).expect("a track");
        let device = Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: "groove".to_owned(),
            },
            domain: Domain::Note,
            enabled: true,
            state: Vec::new(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        };
        let device_id = device.id;
        let added = wavelyne_project::chain::add_device(
            session.project().track(track_id).expect("the track"),
            device,
            0,
        )
        .expect("a device");
        session.commit(added, 2).expect("added");
        let held = |session: &crate::session::Session| {
            let track = session.project().track(track_id).expect("the track");
            let device = track
                .chain
                .devices
                .iter()
                .find(|each| each.id == device_id)
                .expect("the device");
            (device.state.clone(), device.params.first().copied())
        };
        let text = read("laid-back-backbeat").expect("a factory feel");
        let custom = 40.0;
        let gesture = load_feel(
            session.project().track(track_id).expect("the track"),
            device_id,
            &text,
            0,
            custom,
        )
        .expect("a gesture");
        session.commit(gesture, 3).expect("loaded");
        let (state, feel) = held(&session);
        assert_eq!(
            state,
            text.as_bytes(),
            "the feel's text is the device's Custom"
        );
        assert_eq!(
            feel,
            Some(custom),
            "⛔ Feel A was not turned to Custom with it"
        );
        session.undo(4).expect("undone");
        let (state, feel) = held(&session);
        assert!(state.is_empty(), "⛔ one undo left the feel loaded");
        assert_ne!(feel, Some(custom), "⛔ one undo left Feel A on Custom");
    }

    /// ⛔ R4-9: a print moves what the clip plays, as the device hears it — the pitch that
    /// sounds (the placement's transposition, the track's Drum Map) and only the notes inside
    /// the clip's window. ▶ It read every note of the pattern by its stored pitch: a kick
    /// transposed onto the snare was printed in the kick's feel, and a hat hidden before a
    /// trimmed clip's start was moved into it and printed audible.
    #[test]
    fn a_print_moves_what_the_clip_plays_as_it_plays_it() {
        use wavelyne_project::clip::{Clip, Fade};
        use wavelyne_project::id::NoteId;
        use wavelyne_project::op::Value;
        use wavelyne_project::source::{Note, FULL_CHANCE};
        use wavelyne_project::template::Template;
        use wavelyne_project::track::{Device, DeviceKind, Domain, TrackKind};
        use wavelyne_project::{ops, AuthorId};
        let mut session =
            crate::session::Session::new(AuthorId::new(), &Template::factory(), 0, None);
        let track = Track::new(TrackKind::Midi, "Beat");
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).expect("a track");
        // ⚠ Groove at its defaults: Feel A is Laid-Back Backbeat — the snare on two 20 ms late.
        let device = Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: "groove".to_owned(),
            },
            domain: Domain::Note,
            enabled: true,
            state: Vec::new(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        };
        let device_id = device.id;
        let added = wavelyne_project::chain::add_device(
            session.project().track(track_id).expect("the track"),
            device,
            0,
        )
        .expect("a device");
        session.commit(added, 2).expect("added");
        let note = |start: u64, pitch: u8| Note {
            id: NoteId::new(),
            start_tick: start,
            length_ticks: 120,
            pitch,
            velocity: 100,
            release_velocity: 64,
            channel: 0,
            chance: FULL_CHANCE,
            velocity_deviation: 0,
            pan: 0,
            fine: 0,
            expression: Default::default(),
            group: 0,
            author: AuthorId::new(),
        };
        let mut source = MidiSource::empty("Beat", 3_840);
        // ⚠ A hat five ticks before the window (the clip is trimmed to start at 480), and a
        // kick that the clip's +2 transposition sounds as the snare — on two of the printed
        // clip's bar (it starts at 3,360, so the kick at 1,920 sounds at 4,800: bar 2, beat 2).
        for each in [note(475, 42), note(1_920, 36)] {
            source.notes.insert(each.id, each);
        }
        let clip = Clip {
            id: ClipId::new(),
            track_id,
            start_tick: 0,
            length_ticks: 3_360,
            content_offset_ticks: 480,
            loop_enabled: false,
            fade_in: Fade::default(),
            fade_out: Fade::default(),
            gain_db: 0.0,
            color: None,
            name: "Beat".to_owned(),
            muted: false,
            gain_points: Vec::new(),
            dc_offset: 0.0,
            take_lane: 0,
            lyric_snapshot: None,
            content: ClipContent::Midi {
                source_id: source.id,
                transpose_semis: 2,
            },
        };
        let clip_id = clip.id;
        session
            .commit(ops::capture_take(source.clone(), clip), 3)
            .expect("the clip");
        let (_, edits) = print_clip(session.project(), clip_id, device_id).expect("a print");
        let printed = edits
            .iter()
            .find_map(|edit| match &edit.after {
                Value::MidiSource(printed) => Some(printed.clone()),
                _ => None,
            })
            .expect("the printed notes");
        let start_of = |pitch: u8| {
            printed
                .notes
                .values()
                .find(|each| each.pitch == pitch)
                .map(|each| each.start_tick)
                .expect("the note")
        };
        let (hat, kick) = (start_of(42), start_of(36));
        assert!(
            hat == 475 && kick > 1_920 + 20,
            "the hidden hat was printed at {hat} (not 475: moved into the clip); the kick that \
             sounds as the snare on two at {kick} (not past 1,940: in the kick's feel)"
        );
    }

    /// A project with one MIDI track holding a stock `type_id` at its defaults, and the ids.
    fn with_device(type_id: &str) -> (Project, wavelyne_project::TrackId, DeviceId) {
        use wavelyne_project::track::{DeviceChain, TrackKind};
        let mut track = Track::new(TrackKind::Midi, "Beat");
        let device =
            crate::plugins::device_from(crate::plugins::stock_descriptor(type_id).expect(type_id));
        let ids = (track.id, device.id);
        track.chain = DeviceChain {
            devices: vec![device],
        };
        let mut session = crate::session::Session::new(
            wavelyne_project::AuthorId::new(),
            &wavelyne_project::template::Template::factory(),
            0,
            None,
        );
        session
            .commit(wavelyne_project::ops::add_track(track), 1)
            .expect("the track");
        (session.project().clone(), ids.0, ids.1)
    }

    /// ⛔ R4-10: the Groove Kit's *Save as a feel* keeps what the kit plays. ▶ Its controls were
    /// read by Groove's indices — the kit's Pattern as Feel A, its Blend as the Depth — so at
    /// the kit's own defaults (Laid-Back Backbeat, Depth 100 %) a flat grid was saved.
    #[test]
    fn the_kits_save_keeps_what_the_kit_plays() {
        let (project, track, device) = with_device("groove_kit");
        let feel = baked(&project, track, device, "Kit Feel").expect("a feel");
        let laid_back = &groove::factory()[1];
        assert_eq!(laid_back.id, "laid-back-backbeat");
        let snare = |of: &Feel| of.lanes[1].offset_ms[4];
        assert!(
            feel.provenance.derived_from == vec![laid_back.id.clone()]
                && (snare(&feel) - snare(laid_back)).abs() < 0.051,
            "the kit saved a feel from {:?} with the snare on two at {} ms, not Laid-Back \
             Backbeat's {} ms",
            feel.provenance.derived_from,
            snare(&feel),
            snare(laid_back)
        );
    }

    #[test]
    fn a_name_makes_an_id_of_its_own() {
        assert_eq!(id_for("Late Snare, Mine!"), "my-late-snare-mine");
        assert_eq!(id_for("  "), "my-feel");
        assert!(groove::FACTORY.iter().all(|(id, _)| !id.starts_with("my-")));
    }

    /// ⛔ The knobs baked into a feel play what the knobs played: the baked feel, alone at
    /// depth 100 %, moves a step as the blend of two feels did.
    #[test]
    fn a_baked_feel_plays_what_the_controls_played() {
        let spec = wavelyne_dsp::registry::find("groove").expect("on the roster");
        let mut params = spec.defaults();
        params[1] = 2.0; // Feel B: Pushed Backbeat
        params[2] = 50.0; // Blend half way
        let grid = Feel::grid();
        let baked = groove::bake(&params, &grid, "my-test", "Test", "you", "2026-11-04");
        let reread = Feel::parse(&baked.to_toml()).expect("a baked feel reads");
        let quarters = 1.0;
        let tempo = reread.reference_bpm;
        let (want, _) = groove::shape_saved(&params, &grid, 1, quarters, tempo);
        let (got, _) = reread.at(1, quarters, tempo, true);
        assert!(
            (want - got).abs() <= 0.051,
            "the controls moved the snare {want} ms, the baked feel {got}"
        );
    }

    #[test]
    fn a_save_that_takes_a_factory_id_or_names_a_source_is_refused() {
        let text = groove::FACTORY[1].1;
        assert!(save(text).is_err(), "a factory id was taken");
        let imported = text
            .replace("id = \"laid-back-backbeat\"", "id = \"mine\"")
            .replace(
                "external_sources = []",
                "external_sources = [\"a template\"]",
            );
        assert!(save(&imported).is_err(), "a feel naming a source was saved");
    }
}
