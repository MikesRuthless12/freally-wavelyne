//! ⛔⛔ **THE LESSON'S OWN PROJECT: WHAT GOES INTO IT, AS REAL TRACKS** —
//! TASK-401, TASK-402, TASK-403 (owner, 2026-11-04).
//!
//! A lesson works in a **scratch project of its own** (the producer's is
//! parked, `super`). What it holds is ordinary Wavelyne material, so
//! Wavelyne's own transport plays it and the stage follows it:
//!
//! - **An exercise** ([`exercise`]): the Day's exercise realized
//!   (`wavelyne_score::lessons::realize`, then `lessons::song::song`) as **one
//!   MIDI track on the course's instrument** ([`instrument_for`]: the piano's
//!   courses the stock grand, the guitars their guitar, the bass its bass, the
//!   drum courses the drum machine flagged a kit), its tempo and metre the
//!   exercise's, armed so the learner's keyboard plays it. ⛔ **One bar before
//!   it is the count-in** ([`lead_of`]): the exercise starts on bar 2's line,
//!   so a take rolls from bar 1 with the click and the first beat lands on a
//!   bar line of the ruler (an upbeat sits at the end of bar 1).
//! - **A song** ([`song`]): a making step's start (a type-1 SMF baked from MIDI
//!   Master's Song Mode, TASK-401A) or the learner's working song — landed
//!   **through Wavelyne's own drop path** (`smf_import::shape` and
//!   `smf_import::land`), so its parts get their sounds the way a MIDI Master
//!   drag does and its sections become the arrangement's markers.
//!
//! ⛔ **Every change is one gesture on the scratch project**, committed through
//! `Session::commit` like any other — its undo is the lesson's own, and the
//! producer's project never sees it.

use wavelyne_project::lyrics::{LyricLine, LyricTrack};
use wavelyne_project::ops::{self, Gesture};
use wavelyne_project::project::{TempoCurve, TempoMark, TimeSigMark};
use wavelyne_project::track::{Device, DeviceKind};
use wavelyne_project::{
    Edit, LyricTrackId, MidiSource, OpKind, Project, Target, Track, TrackId, TrackKind, Value,
};
use wavelyne_score::lessons::realize::Drummer;
use wavelyne_score::lessons::song::LessonSong;
use wavelyne_score::lessons::work::StripState;
use wavelyne_score::lessons::{self, Course};
// The lessons' own ticks a quarter note — Handscore's and MIDI Master's, which
// is Wavelyne's too.
use wavelyne_score::model::{bar_ticks, InstrumentId, PartKind, PPQ as LESSON_PPQ};
use wavelyne_score::song::{SongDoc, SongPart};

use crate::smf_import::{self, Shape};

/// What stands for the lesson's track: its instrument, and the stand the page
/// asks the stage for.
pub(super) struct Instrument {
    /// The device it plays through.
    pub(super) device: Option<Device>,
    /// A drum track (the drum machine, flagged a kit).
    pub(super) drums: bool,
    /// ⚠ What the stage should stand for it (`stage_get`'s `instrument`):
    /// `kit` for the drum kit's course, `pads` for finger drumming, `None` for
    /// the instrument's own.
    pub(super) stand: Option<&'static str>,
}

/// ⛔ **The course's own instrument** — Handscore's rule
/// (`lessons::instrument_for`, TASK-265/266): the drums on the drum machine,
/// a guitar course on its guitar (the muted one for a palm-muted exercise), the
/// bass on its bass (the slap bass for a slapped one), every other course on
/// the stock grand.
pub(super) fn instrument_for(course: &Course, song: &LessonSong) -> Instrument {
    if let Some(drummer) = &song.drummer {
        return Instrument {
            device: crate::plugins::stock_device(crate::drumpads::TYPE_ID),
            drums: true,
            stand: Some(match drummer {
                Drummer::Kit(_) => "kit",
                Drummer::Pads(_) => "pads",
            }),
        };
    }
    let picking = song
        .fretted
        .as_ref()
        .and_then(|(_, written)| written.picking);
    let id = lessons::instrument_for(course.instruments, InstrumentId::default(), picking);
    // ⚠ The two rock guitars are the electric through the amp: a lesson
    // stands the clean electric, the instrument the course is played on.
    let library = if id.amped() {
        InstrumentId::ElectricGuitar.library()
    } else {
        id.library()
    };
    let type_id = wavelyne_dsp::secretarium::catalogue()
        .iter()
        .find(|row| row.instrument == library && row.is_signature())
        .map(|row| row.id.clone());
    Instrument {
        device: type_id.as_deref().and_then(crate::plugins::stock_device),
        drums: false,
        stand: None,
    }
}

/// ⛔ **Where the exercise starts in the scratch project**: one bar in — the
/// count-in — less its upbeat, so its first downbeat is bar 2's line.
pub(super) fn lead_of(meter: (u8, u8), pickup: u32) -> u64 {
    let bar = bar_ticks(meter).max(1);
    u64::from(bar - pickup % bar)
}

/// A tick of the lessons' clock on the project's.
fn on_project(tick: u32, project: &Project) -> u64 {
    smf_import::rescale(u64::from(tick), LESSON_PPQ, project.ppq())
}

/// What an exercise puts on the scratch project.
pub(super) struct Exercise<'a> {
    /// What sounds: the exercise as the stage plays it.
    pub(super) song: &'a LessonSong,
    /// Its course, for its instrument.
    pub(super) course: &'a Course,
    /// The tempo, BPM.
    pub(super) bpm: f32,
    /// The metre.
    pub(super) meter: (u8, u8),
    /// Its upbeat, in its own ticks.
    pub(super) pickup: u32,
    /// Its length, in its own ticks.
    pub(super) length: u32,
    /// ⛔ The stretch the transport loops, in its own ticks; `None` plays it
    /// once.
    pub(super) looping: Option<(u32, u32)>,
    /// Whether the click sounds (a take's count-in and its beat).
    pub(super) click: bool,
    /// The track's name.
    pub(super) name: &'a str,
}

/// The guide track's name beside the learner's.
const GUIDE: &str = "guide";

/// ⛔ **What the stage follows, once the exercise is on**: the track, where
/// the exercise starts (project ticks) and what stands for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Staged {
    /// The lesson's track.
    pub(super) track: TrackId,
    /// The exercise's first tick, in the project's ticks.
    pub(super) start: u64,
    /// ⚠ What the stage stands for it (`stage_get`'s `instrument`).
    pub(super) stand: Option<&'static str>,
}

/// ⛔ **The exercise as the scratch project's track** — one gesture: every
/// track the scratch held goes, the tempo and the metre become the
/// exercise's, the track comes on the course's instrument (armed: the
/// learner's keyboard plays it), its notes where they sound, the loop brace
/// over the stretch looped, and the click set.
///
/// ⚠ **A song the stage shows and does not play** (`LessonSong::unplayed`: a
/// drum pattern or a guitar's notes kept for the pads', the kit's and the
/// neck's guides while the learner plays all of it) is a **guide track of its
/// own, muted**, which the stage follows — and the learner's track beside it,
/// armed and empty, so their own keys sound through an unmuted strip.
///
/// ⛔ **The learner's track is handed to `monitor` before it is added** — the
/// lesson's ears (`super::Ears::stage`) name it as the one track the Monitor
/// switch may touch, and answer it routed while Monitor is on (TASK-400's
/// answer), so the input's patch and the amp land in this same gesture.
pub(super) fn exercise(
    project: &Project,
    asked: &Exercise<'_>,
    monitor: impl FnOnce(&Track) -> Option<Track>,
) -> (Gesture, Staged) {
    let mut edits = clear(project);
    edits.extend(unmarked(project));
    let lead = lead_of(asked.meter, asked.pickup);
    edits.extend(
        ops::set_tempo_map(vec![TempoMark {
            tick: 0,
            bpm: f64::from(asked.bpm),
            curve: TempoCurve::Instant,
        }])
        .1,
    );
    edits.extend(
        ops::set_time_sig_map(vec![TimeSigMark {
            tick: 0,
            numerator: asked.meter.0,
            denominator: asked.meter.1,
        }])
        .1,
    );
    let instrument = instrument_for(asked.course, asked.song);
    let mut source = MidiSource::empty(asked.name.to_owned(), 1);
    let a = &asked.song.arrangement;
    let mut length = on_project(asked.length, project).max(1);
    let notes = a
        .parts
        .iter()
        .flat_map(|part| &part.notes)
        .chain(a.drums.iter().flat_map(|drums| &drums.notes));
    for note in notes {
        let start = on_project(note.start_tick, project);
        let end = on_project(note.start_tick.saturating_add(note.len_ticks), project);
        let ends = smf_import::write_note(
            &mut source,
            project.author(),
            start,
            end,
            note.pitch,
            note.vel,
        );
        length = length.max(ends);
    }
    source.length_ticks = length;
    let guide = asked.song.unplayed && !source.notes.is_empty();
    let mut track = Track::new(TrackKind::Midi, if guide { GUIDE } else { asked.name });
    track.chain.devices.extend(instrument.device.clone());
    track.drum_kit = instrument.drums;
    track.armed = !guide;
    track.muted = guide;
    // ⛔ The learner's track, whichever it is, through the lesson's ears once.
    let mut monitor = Some(monitor);
    let mut learners = |track: Track| {
        monitor
            .take()
            .and_then(|monitor| monitor(&track))
            .filter(|routed| routed.id == track.id)
            .unwrap_or(track)
    };
    if !guide {
        track = learners(track);
    }
    let (track_id, source_id) = (track.id, source.id);
    edits.extend(ops::add_track(track).1);
    edits.push(ops::edit(
        Target::MidiSource { id: source_id },
        Value::MidiSource(Box::new(source)),
    ));
    edits.extend(ops::place_pattern(track_id, source_id, lead, length, asked.name).1);
    if guide {
        // ⛔ The learner's own: the course's instrument, armed, sounding.
        let mut own = Track::new(TrackKind::Midi, asked.name);
        let mut device = instrument.device;
        if let Some(device) = device.as_mut() {
            device.id = wavelyne_project::id::DeviceId::new();
        }
        own.chain.devices.extend(device);
        own.drum_kit = instrument.drums;
        own.armed = true;
        edits.extend(ops::add_track(learners(own)).1);
    }
    let (from, to) = asked.looping.map_or((lead, lead + length), |(from, to)| {
        (
            lead + on_project(from, project),
            lead + on_project(to, project),
        )
    });
    edits.extend(ops::set_loop(from, to.max(from + 1), asked.looping.is_some()).1);
    let mut settings = project.settings().clone();
    settings.metronome = asked.click;
    edits.extend(ops::set_settings(settings).1);
    (
        (OpKind::EditProject, edits),
        Staged {
            track: track_id,
            start: lead,
            stand: instrument.stand,
        },
    )
}

/// A song's sections taken off the timeline — an exercise has none.
fn unmarked(project: &Project) -> Vec<Edit> {
    if project.markers().is_empty() {
        Vec::new()
    } else {
        ops::set_markers(Vec::new()).1
    }
}

/// Every track of `project` taken away — the scratch's, never the producer's.
fn clear(project: &Project) -> Vec<Edit> {
    project
        .tracks()
        .into_iter()
        .flat_map(|track| ops::remove_track(project, track.id).1)
        .collect()
}

/// ⛔ **The scratch emptied**: no track, the loop off, the click off — what a
/// preview leaves when nothing was on before it.
pub(super) fn emptied(project: &Project) -> Gesture {
    let mut edits = clear(project);
    edits.extend(unmarked(project));
    let span = project.loop_span();
    edits.extend(ops::set_loop(span.start, span.end.max(span.start + 1), false).1);
    (OpKind::EditProject, edits)
}

/// ⛔ **A song's SMF as the scratch project** — one gesture: every track the
/// scratch held goes, and the file lands at bar 1 **through the drop's own
/// door** (`smf_import::shape`, `smf_import::land`, `Grid::edits`): a track a
/// part on its carried sound, its tempo and metres, its sections as markers.
/// `None` for bytes that do not read as a song of parts.
pub(super) fn song(project: &Project, bytes: &[u8], stem: &str) -> Option<Gesture> {
    let read = wavelyne_explorer::smf::read_song(bytes).ok()?;
    let Shape::Song(song) = smf_import::shape(read, stem) else {
        return None;
    };
    let mut edits = clear(project);
    // ⚠ The grid starts plain — 120 and 4/4, no marker — and the song brings
    // its own over its span.
    let mut grid = smf_import::Grid {
        tempo: vec![TempoMark {
            tick: 0,
            bpm: 120.0,
            curve: TempoCurve::Instant,
        }],
        metres: vec![TimeSigMark {
            tick: 0,
            numerator: 4,
            denominator: 4,
        }],
        markers: Vec::new(),
    };
    let landed = smf_import::land(project, &mut grid, &song, 0);
    let (maps, markers) = grid.edits(project);
    edits.extend(maps);
    edits.extend(landed.edits);
    edits.extend(markers);
    let mut settings = project.settings().clone();
    settings.metronome = false;
    edits.extend(ops::set_settings(settings).1);
    edits.extend(ops::set_loop(0, landed.length_ticks.max(1), false).1);
    Some((OpKind::EditProject, edits))
}

/// ⛔ **The working song as an SMF the drop reads** — its stage, its sections
/// as markers, each part named as the baked starts name theirs.
pub(super) fn song_bytes(doc: &SongDoc) -> Option<Vec<u8>> {
    let arrangement = doc.stage(None)?;
    let title = doc.title.clone().unwrap_or_default();
    Some(wavelyne_score::smf::song_to_smf_marked(
        &arrangement,
        &title,
        part_name,
        &doc.markers(),
    ))
}

/// ⛔ **A part's track name** — `chords`, `melody`, `counter`, `bass` — as the
/// baked starts and MIDI Master's Song Mode drag name theirs, and as
/// [`strip_of`] reads them back. ⚠ One spelling for every song a lesson writes.
pub(super) fn part_name(kind: PartKind) -> String {
    format!("{kind:?}").to_lowercase()
}

/// ⛔ **The working song's words on its melody's Lyric Lane** — a line to a bar
/// from bar 1, as Handscore kept them (`SongDoc::words`) and as the grade reads
/// them back (`grade::words_of`). `None` when the song has no words or no
/// melody track to hang them on.
pub(super) fn words(project: &Project, words: Option<&str>) -> Option<Gesture> {
    let text = words?.trim_end();
    if text.is_empty() {
        return None;
    }
    let melody = project
        .tracks()
        .into_iter()
        .find(|track| strip_of(&track.name) == Some(SongPart::Melody))
        .or_else(|| {
            project
                .tracks()
                .into_iter()
                .find(|track| track.kind == TrackKind::Midi && !track.drum_kit)
        })?;
    let bar = project
        .time_sig_map()
        .first()
        .map_or(u64::from(bar_ticks((4, 4))), |metre| {
            wavelyne_project::timeline::ticks_per_bar(*metre, project.ppq())
        });
    let lines = text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(at, line)| {
            let start = bar * u64::try_from(at).unwrap_or(0);
            LyricLine {
                start_tick: start,
                end_tick: start + bar,
                text: line.trim().to_owned(),
                syllables: Vec::new(),
            }
        })
        .collect();
    Some(ops::set_lyrics(LyricTrack {
        id: LyricTrackId::new(),
        linked_track_id: melody.id,
        name: melody.name.clone(),
        lines,
    }))
}

/// ⛔ **Which part a track is, by its name** — the baked starts and the working
/// song name their tracks after their parts (`melody`, `chords`, `counter`,
/// `bass`, `drums`), as MIDI Master's Song Mode drag does.
pub(super) fn strip_of(name: &str) -> Option<SongPart> {
    let name = name.to_lowercase();
    [
        ("melody", SongPart::Melody),
        ("chord", SongPart::Chords),
        ("counter", SongPart::Counter),
        ("bass", SongPart::Bass),
        ("drum", SongPart::Drums),
    ]
    .into_iter()
    .find_map(|(word, part)| name.contains(word).then_some(part))
}

/// The Wavelyne Compressor's type id (`wavelyne_dsp::registry`).
const COMPRESSOR: &str = "compressor";

/// ⛔ **The scratch project's mix, strip by strip**, as a mixing lesson checks
/// it — Wavelyne's own mixer read as Handscore's strips: each part's track
/// (by [`strip_of`]), its fader and pan, its strip's three EQ bands and its
/// room and echo sends, its compressor (an Wavelyne Compressor on its chain,
/// switched on), its mute.
pub(super) fn strips(project: &Project) -> Vec<(SongPart, StripState)> {
    project
        .tracks()
        .into_iter()
        .filter_map(|track| {
            let part = strip_of(&track.name)?;
            let finite = |value: f32| if value.is_finite() { value } else { 0.0 };
            Some((
                part,
                StripState {
                    level: finite(track.gain_db),
                    pan: finite(track.pan).clamp(-1.0, 1.0),
                    low: finite(track.fx.eq_low_db),
                    mid: finite(track.fx.eq_mid_db),
                    high: finite(track.fx.eq_high_db),
                    comp: track.chain.devices.iter().any(|device| {
                        device.enabled
                            && matches!(&device.kind, DeviceKind::Stock { type_id } if type_id == COMPRESSOR)
                    }),
                    room: finite(track.fx.room),
                    echo: finite(track.fx.echo),
                    muted: track.muted,
                },
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_in_is_one_bar_less_its_upbeat() {
        assert_eq!(lead_of((4, 4), 0), 3_840);
        assert_eq!(lead_of((3, 4), 0), 2_880);
        // ⚠ A quarter's upbeat ends bar 1: the downbeat is bar 2's line.
        assert_eq!(lead_of((4, 4), 960), 2_880);
    }

    #[test]
    fn a_track_is_its_part_by_name() {
        assert_eq!(strip_of("melody"), Some(SongPart::Melody));
        assert_eq!(strip_of("Chords"), Some(SongPart::Chords));
        assert_eq!(strip_of("808 Bass"), Some(SongPart::Bass));
        assert_eq!(strip_of("Drums"), Some(SongPart::Drums));
        assert_eq!(strip_of("Vocal"), None);
    }

    /// ⛔ Each course stands on its own instrument (owner, 2026-11-04).
    #[test]
    fn each_course_stands_on_its_own_instrument() {
        for course in &lessons::COURSES {
            let day = course.days().first().expect("every course has a Day");
            let Some(exercise) = day.exercises.first() else {
                continue;
            };
            let item = course.item_of(day.day, &exercise.id);
            let Some((_, _, _, score)) = super::super::run::exercise_of(&item) else {
                continue;
            };
            let song = lessons::song::song(&score, &item, f32::from(exercise.tempo));
            let stands = instrument_for(course, &song);
            assert!(
                stands.device.is_some(),
                "{}: the course's instrument is a factory device",
                course.id
            );
            if matches!(course.id, "drumkit" | "fingerdrumming") && song.drummer.is_some() {
                assert!(stands.drums, "{}: the drums", course.id);
            }
        }
    }
}
