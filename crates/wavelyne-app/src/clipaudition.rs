//! ⛔⛔ **ONE CLIP, HEARD ALONE** — TASK-437S (FL Studio's playback tool, by function: press a
//! clip in the playlist and hear it, and only it).
//!
//! ⚠ **Through the browser's audition door**, never the transport: an audio clip's samples are
//! read from where it starts in its file, a pattern clip's notes are rendered through its
//! track's instrument (`preview::hear_phrase`, the road the browser's *hear it on this track*
//! takes) — and either is handed to the preview voice (`land_preview` at the seam), so nothing in
//! the song moves, plays or changes. ⚠ A clip auditioned while muted is heard: the producer
//! pressed it to hear it.
//!
//! ⚠ What it does NOT do: a stretched audio clip is heard at its file's own rate (its rendition
//! is the engine's), and the track's effects are not in the audition — the instrument alone, as
//! the browser's audition is.

use std::path::PathBuf;

use wavelyne_project::clip::ClipContent;
use wavelyne_project::track::{DeviceKind, Domain};
use wavelyne_project::Project;

use crate::arrangement::{clip_id, EditError};
use crate::palette::PaletteKind;
use crate::preview::{MidiPreview, Phrase};

/// What one clip's audition plays.
#[derive(Clone, Debug, PartialEq)]
pub enum ClipAudition {
    /// An audio clip: its file, from where the clip starts in it, for as long as it plays.
    Samples {
        /// The file, as the project records it.
        path: PathBuf,
        /// Where the clip's material starts, in the file's own frames.
        from_frame: u64,
        /// How many of the file's frames it plays.
        frames: u64,
        /// The file's own rate.
        source_rate: u32,
        /// The clip's gain, in decibels.
        gain_db: f32,
        /// Whether it plays backwards.
        reversed: bool,
    },
    /// A pattern clip: its notes, from its own start, and the instrument to play them on.
    Notes {
        /// The notes, in seconds from the clip's start.
        phrase: Phrase,
        /// The track's instrument, or the default one.
        type_id: String,
        /// That instrument's settings, when it is the track's own.
        settings: Option<Vec<f64>>,
    },
}

/// ⚠ The longest one audition plays, in seconds — the browser's `.mid` bound.
pub const CLIP_AUDITION_SECONDS: f64 = crate::preview::MIDI_MAX_SECONDS;

/// ⛔ **What pressing `clip` plays.**
///
/// # Errors
/// No such clip, a blank one (nothing to hear), a recording whose file is not where it was, or
/// a pattern with no notes in the clip.
pub fn clip_audition(project: &Project, clip: &str) -> Result<ClipAudition, EditError> {
    let id = clip_id(clip)?;
    let found = project
        .clip(id)
        .ok_or_else(|| "there is no such clip".to_owned())?;
    match &found.content {
        ClipContent::Audio {
            source_id,
            reversed,
            ..
        } => {
            let source = project
                .audio_source(*source_id)
                .ok_or_else(|| "that recording is not where it was".to_owned())?;
            let path = source
                .path
                .clone()
                .ok_or_else(|| "that recording is not where it was".to_owned())?;
            let rate = source.sample_rate;
            let from_frame = crate::clipwindow::source_start_of(project, found, rate);
            let played = crate::playlist::frames_played(project, found, rate);
            Ok(ClipAudition::Samples {
                path: PathBuf::from(path),
                from_frame,
                frames: played.min(source.frames.saturating_sub(from_frame)),
                source_rate: rate,
                gain_db: found.gain_db,
                reversed: *reversed,
            })
        }
        ClipContent::Midi { .. } => {
            let phrase = clip_phrase(project, found)
                .ok_or_else(|| "that pattern clip plays no notes".to_owned())?;
            let (type_id, settings) = instrument_of(project.track(found.track_id));
            Ok(ClipAudition::Notes {
                phrase,
                type_id,
                settings,
            })
        }
        ClipContent::Blank => Err("a blank clip has nothing in it to hear yet".to_owned()),
    }
}

/// ⛔ **A pattern clip's notes as the track plays them**, in seconds from the clip's own start —
/// the rules `preview::track_phrase` keeps (`preview::notes_as_heard`) over one clip, its mute
/// aside, cut at [`CLIP_AUDITION_SECONDS`].
fn clip_phrase(project: &Project, clip: &wavelyne_project::Clip) -> Option<Phrase> {
    let track = project.track(clip.track_id)?;
    let placed = crate::preview::notes_as_heard(
        crate::clipwindow::kit_lanes(track),
        crate::clipwindow::notes_in_window(project, clip),
    );
    crate::preview::phrase_from(project, clip.start_tick, placed, CLIP_AUDITION_SECONDS)
}

/**
 * ⛔⛔ **A PICKER ENTRY, HEARD FROM THE LIST** — TASK-437S (FL's picker previews a clip): an audio
 * clip as [`clip_audition`] hears it, a pattern as one of its placements plays (or from its own
 * start when it has none), a Pattern Rack pattern by its first row's part on that row's track.
 *
 * # Errors
 * An entry no longer in the project, or one with nothing to hear.
 */
pub fn palette_audition(
    project: &Project,
    kind: PaletteKind,
    id: &str,
) -> Result<ClipAudition, EditError> {
    match kind {
        PaletteKind::Audio => clip_audition(project, id),
        PaletteKind::Pattern => {
            let source = crate::palette::pattern_entry(project, id)?;
            // ⚠ A placement of it is heard as the arrangement plays it — its track's instrument,
            // its trim; an unplaced one on the default instrument, from its start.
            let placed = project
                .tracks()
                .into_iter()
                .flat_map(|track| project.clips_on(track.id))
                .find(|clip| clip.content.midi_source() == Some(source.id));
            match placed {
                Some(clip) => clip_audition(project, &clip.id.to_string()),
                None => notes_of(project, source, None),
            }
        }
        PaletteKind::Rack => {
            let pattern = wavelyne_project::id::PatternId::parse(id)
                .and_then(|pattern| project.pattern(pattern))
                .ok_or_else(|| "that pattern is no longer in the project".to_owned())?;
            // ⚠ Its first row that holds notes, on that row's own track.
            crate::patternrack::parts_of(project, pattern)
                .into_iter()
                .find_map(|part| {
                    let source = project.midi_source(part.source)?;
                    notes_of(project, source, project.track(part.track)).ok()
                })
                .ok_or_else(|| "that pattern plays no notes yet".to_owned())
        }
    }
}

/// ⛔ A pattern's notes from its own start, on `track`'s instrument or the default one.
fn notes_of(
    project: &Project,
    source: &wavelyne_project::source::MidiSource,
    track: Option<&wavelyne_project::track::Track>,
) -> Result<ClipAudition, EditError> {
    let mut notes: Vec<_> = source.notes.values().collect();
    notes.sort_by_key(|note| (note.start_tick, note.pitch));
    let phrase = crate::preview::phrase_from(
        project,
        0,
        notes.into_iter().map(|note| {
            (
                note.start_tick,
                note.start_tick.saturating_add(note.length_ticks),
                note.pitch,
                note.velocity,
            )
        }),
        CLIP_AUDITION_SECONDS,
    )
    .ok_or_else(|| "that pattern plays no notes yet".to_owned())?;
    let (type_id, settings) = instrument_of(track);
    Ok(ClipAudition::Notes {
        phrase,
        type_id,
        settings,
    })
}

/// ⚠ A track's stock instrument and its settings, or the default instrument — a hosted plugin
/// only the engine can play.
fn instrument_of(track: Option<&wavelyne_project::track::Track>) -> (String, Option<Vec<f64>>) {
    track
        .and_then(|track| {
            track
                .chain
                .devices
                .iter()
                .find(|device| device.domain == Domain::Instrument)
        })
        .and_then(|device| match &device.kind {
            DeviceKind::Stock { type_id } => Some((type_id.clone(), Some(device.params.clone()))),
            _ => None,
        })
        .unwrap_or_else(|| (crate::preview::MIDI_DEFAULT_INSTRUMENT.to_owned(), None))
}

impl ClipAudition {
    /// ⛔ What the browser's strip draws for it — the notes for a pattern, nothing for samples.
    #[must_use]
    pub fn preview(&self) -> MidiPreview {
        match self {
            Self::Notes { phrase, .. } => crate::preview::phrase_preview(phrase),
            Self::Samples { .. } => MidiPreview::default(),
        }
    }

    /// ⛔ **Renders it**, interleaved stereo at `session_rate` — or `None` when nothing came out.
    /// ⚠ A file read or a render: call it off the UI thread.
    #[must_use]
    pub fn render(&self, session_rate: f64) -> Option<Vec<f32>> {
        match self {
            Self::Notes {
                phrase,
                type_id,
                settings,
            } => crate::preview::hear_phrase(type_id, settings.as_deref(), phrase, session_rate)
                // ⚠ An instrument its saved settings cannot rebuild still plays as it ships.
                .or_else(|| {
                    settings.as_ref().and_then(|_| {
                        crate::preview::hear_phrase(type_id, None, phrase, session_rate)
                    })
                }),
            Self::Samples {
                path,
                from_frame,
                frames,
                source_rate,
                gain_db,
                reversed,
            } => {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let rate = session_rate.round().max(1.0) as u32;
                let mut source = wavelyne_explorer::stream::Source::open_at(path, rate).ok()?;
                let channels = usize::from(source.channels().max(1));
                let start = crate::clipwindow::at_session_rate(*from_frame, *source_rate, rate);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let most = (CLIP_AUDITION_SECONDS * f64::from(rate)) as u64;
                let wanted = usize::try_from(
                    crate::clipwindow::at_session_rate(*frames, *source_rate, rate).min(most),
                )
                .ok()?;
                let mut interleaved = vec![0.0_f32; wanted * channels];
                let read = source.read_at(start, &mut interleaved).ok()?;
                if read == 0 {
                    return None;
                }
                let gain = 10.0_f32.powf(*gain_db / 20.0);
                let mut stereo: Vec<[f32; 2]> = (0..read)
                    .map(|frame| {
                        let base = frame * channels;
                        let left = interleaved.get(base).copied().unwrap_or(0.0);
                        let right = if channels > 1 {
                            interleaved.get(base + 1).copied().unwrap_or(left)
                        } else {
                            left
                        };
                        [left * gain, right * gain]
                    })
                    .collect();
                if *reversed {
                    stereo.reverse();
                }
                Some(stereo.into_iter().flatten().collect())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::id::AuthorId;
    use wavelyne_project::ops;
    use wavelyne_project::source::MidiSource;
    use wavelyne_project::track::{Track, TrackKind};

    const BAR: u64 = 3_840;

    fn project_with(kind: TrackKind) -> (Project, wavelyne_project::TrackId) {
        let mut project = Project::new(AuthorId::new(), "Audition", 0);
        let track = Track::new(kind, "Lane");
        let id = track.id;
        project.commit(ops::add_track(track), 1).unwrap().unwrap();
        (project, id)
    }

    #[test]
    fn a_pattern_clip_is_its_own_notes_from_its_own_start_on_the_default_instrument() {
        let (mut project, track) = project_with(TrackKind::Midi);
        let mut source = MidiSource::empty("Hook", BAR);
        for (tick, pitch) in [(0, 60), (960, 64)] {
            let note = ops::note(AuthorId::nil(), tick, 480, pitch, 100);
            source.notes.insert(note.id, note);
        }
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 2)
            .unwrap()
            .unwrap();
        project
            .commit(
                ops::place_pattern(track, source_id, BAR * 8, BAR, "Hook"),
                3,
            )
            .unwrap()
            .unwrap();
        let clip = project.clips_on(track)[0].id;
        // ⚠ Muted, and still heard: it was pressed to be heard.
        project
            .commit(ops::set_clip_muted(clip, true), 4)
            .unwrap()
            .unwrap();

        let ClipAudition::Notes {
            phrase,
            type_id,
            settings,
        } = clip_audition(&project, &clip.to_string()).unwrap()
        else {
            panic!("a pattern is heard as notes");
        };
        assert_eq!(
            type_id,
            crate::preview::MIDI_DEFAULT_INSTRUMENT,
            "no instrument on the track"
        );
        assert_eq!(settings, None);
        let heard: Vec<(u8, f64)> = phrase
            .notes
            .iter()
            .map(|note| (note.pitch, note.at))
            .collect();
        // ⛔ From the CLIP's start (bar 9), not the song's: 0 s and half a second at 120 BPM.
        assert_eq!(heard.len(), 2);
        assert_eq!(heard[0].0, 60);
        assert!(heard[0].1.abs() < 1e-9);
        assert_eq!(heard[1].0, 64);
        assert!((heard[1].1 - 0.5).abs() < 1e-9, "{}", heard[1].1);
    }

    #[test]
    fn an_audio_clip_starts_where_its_trim_does() {
        let (mut project, track) = project_with(TrackKind::Audio);
        let source = wavelyne_project::AudioSource {
            id: wavelyne_project::AudioSourceId::new(),
            name: "Vox".to_owned(),
            path: Some("C:/takes/vox.wav".to_owned()),
            embedded: false,
            channels: 1,
            sample_rate: 48_000,
            frames: 480_000,
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        };
        project
            .commit(ops::import_audio(source, track, 0, BAR * 2, "Vox"), 2)
            .unwrap()
            .unwrap();
        let clip = project.clips_on(track)[0].clone();
        // ⚠ A bar trimmed off the front: at 120 BPM, two seconds of the file.
        project
            .commit(ops::trim_clip(&project, clip.id, BAR, BAR, BAR), 3)
            .unwrap()
            .unwrap();
        let ClipAudition::Samples {
            from_frame, frames, ..
        } = clip_audition(&project, &clip.id.to_string()).unwrap()
        else {
            panic!("audio is heard as samples");
        };
        assert_eq!(from_frame, 96_000);
        assert_eq!(frames, 96_000);
    }

    #[test]
    fn an_unplaced_pattern_is_heard_from_its_own_start_on_the_default_instrument() {
        let (mut project, _) = project_with(TrackKind::Midi);
        let mut source = MidiSource::empty("Idea", BAR);
        let note = ops::note(AuthorId::nil(), 960, 480, 67, 90);
        source.notes.insert(note.id, note);
        let id = source.id.to_string();
        project
            .commit(ops::add_midi_source(source), 2)
            .unwrap()
            .unwrap();
        let ClipAudition::Notes {
            phrase, type_id, ..
        } = palette_audition(&project, PaletteKind::Pattern, &id).unwrap()
        else {
            panic!("a pattern is heard as notes");
        };
        assert_eq!(type_id, crate::preview::MIDI_DEFAULT_INSTRUMENT);
        assert_eq!(phrase.notes.len(), 1);
        assert_eq!(phrase.notes[0].pitch, 67);
        assert!((phrase.notes[0].at - 0.5).abs() < 1e-9);
        assert!(palette_audition(&project, PaletteKind::Pattern, "not-an-id").is_err());
    }

    #[test]
    fn a_blank_clip_has_nothing_to_hear() {
        let (mut project, track) = project_with(TrackKind::Audio);
        project
            .commit(ops::add_clip(ops::blank_clip(track, 0, BAR, "Take")), 2)
            .unwrap()
            .unwrap();
        let clip = project.clips_on(track)[0].id;
        assert!(clip_audition(&project, &clip.to_string()).is_err());
    }
}
