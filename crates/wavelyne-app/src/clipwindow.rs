//! ⛔⛔ **WHERE A CLIP'S WINDOW OVER ITS SOURCE BEGINS — ONE ANSWER.**
//!
//! # ⛔ The defect this module exists to close
//!
//! An audio clip carries **two** fields that both mean "start further into the
//! material", and until 2026-09-17 the engine read one of them and every edit
//! wrote the other.
//!
//! - [`Clip::content_offset_ticks`] is the general one. Its own documentation
//!   says *"this is what a trim from the left changes"*, and `ops::trim_clip`,
//!   `ops::tail_of`, `clear_span` and `record_over` all write it, whatever the
//!   clip holds.
//! - `ClipContent::Audio::source_start_frame` is the sample-accurate one, in the
//!   **file's own frames**. It is written when a clip is created, by a bounce,
//!   and by the slip edit (`AudioEditorEdit::MoveStart`) — and by nothing else.
//!
//! ⛔ `Playback::piece_of` read only the second. So **splitting an audio clip
//! produced two clips that both played from the same place**: cut an eight-bar
//! take at bar five and bars one to four sounded again over bars five to eight,
//! while the take's real ending became unreachable. The same path is `ops::cut`,
//! `clear_span`, recording over a take, and dragging a clip's left edge — which
//! moved the audio along instead of trimming it.
//!
//! ⚠ **`tail_of`'s own doc comment asserted the opposite**: *"the material moves
//! with the edge … or the tail replays the clip's opening"*. It was right about
//! what had to happen and wrong about whether it did, because no test ever
//! looked at where the tail actually read from. The MIDI half was fine
//! throughout — `plan_notes` subtracts `content_offset_ticks` — which is why a
//! split felt correct in the piano roll and wrong in the arrangement.
//!
//! # ⚠ Why the fix is here and not in `ops`
//!
//! ▶ **`ops` cannot convert ticks to frames.** It would need the tempo map
//! *and* the source file's sample rate at the moment the edit is built, and it
//! would then have to keep two fields in step for ever — which is the second
//! place that knows the shape, and the thing every gate in this project exists
//! to prevent. ⛔ So the edits go on writing the one field the model documents,
//! and the readers — the engine (`Playback::piece_of`) and the audio editor's
//! waveform (`editor::audio_view`) — ask this module the same question and get
//! the same answer.
//!
//! `clipconvert::reading` asks too (IA4). ⚠ `editor::transients` still takes
//! `source_start_frame` on its own — another owner's file, reported.

use wavelyne_project::clip::{Clip, ClipContent, StretchMode, WarpMarker};
use wavelyne_project::source::Note;
use wavelyne_project::track::{DrumLane, DrumMap, Track};
use wavelyne_project::{AudioSourceId, Project};

/// The frames between two ticks, at a given sample rate.
///
/// ⚠ Through the tempo map, so a rate written mid-clip is honoured. Clamped at
/// zero: `to_tick` before `from_tick` is a caller's mistake, not a negative
/// number of frames.
#[must_use]
pub fn frames_between(project: &Project, from_tick: u64, to_tick: u64, rate: u32) -> u64 {
    let map = project.tempo_map();
    let ppq = project.ppq();
    let span = wavelyne_project::timeline::seconds_at(to_tick, ppq, map)
        - wavelyne_project::timeline::seconds_at(from_tick, ppq, map);
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let frames = (span.max(0.0) * f64::from(rate)) as u64;
    frames
}

/// ⛔ **The frame in the source file this clip's material begins at**, with both
/// halves of the answer folded together.
///
/// `rate` is the **source file's** sample rate, because that is the unit
/// `source_start_frame` is already in — the caller converts to the session's
/// rate afterwards if it needs to, exactly as it did before.
///
/// ⛔ **Measured BACKWARD from the clip's start, not forward from it.** The
/// material this skips was laid down *before* where the clip now begins, so the
/// tempo that governs its length is the tempo over `[start − offset, start)`.
/// ⚠ Measuring `[start, start + offset)` instead gives the same answer at a
/// constant tempo and the wrong one across a tempo change — which is precisely
/// the session where a producer would never think to look.
///
/// ⛔⛔ **CR4 — A TRIM LONGER THAN THE CLIP'S DISTANCE FROM BAR ONE IS STILL A
/// TRIM.** Trim four bars off the front and then drag the clip to bar one, and
/// the window's origin is before the start of the song. This used to
/// `saturating_sub` the origin to tick zero, which measured the skip from bar
/// one instead of from where the material really began — so the trim silently
/// shrank and the clip replayed the part the producer cut. ⚠ The ticks before
/// zero are counted at the OPENING tempo: they are not on the timeline, and the
/// tempo in force where the song begins is the only one that can have laid
/// them down.
///
/// ⛔⛔ **AND AT THE CLIP'S OWN RATE.** A clip repitched an octave up reads two
/// source frames per output frame, so trimming half a second of the timeline
/// skips a whole second of its file — see [`repitch_rate`]. Measured 1:1, the
/// window of every trimmed repitched clip began half-way through the bar the
/// producer had cut.
///
/// ⚠ Returns `0` for a clip that holds notes. A MIDI clip's offset is honoured
/// in **ticks** by `plan_notes`, and converting it to frames here would be a
/// second, wrong answer to a question that already has a right one.
#[must_use]
pub fn source_start_of(project: &Project, clip: &Clip, rate: u32) -> u64 {
    let ClipContent::Audio {
        source_start_frame, ..
    } = clip.content
    else {
        return 0;
    };
    let offset = clip.content_offset_ticks;
    let map = project.tempo_map();
    let ppq = project.ppq();
    // The part of the skipped material that lies on the timeline...
    let origin = clip.start_tick.saturating_sub(offset);
    let mut seconds = (wavelyne_project::timeline::seconds_at(clip.start_tick, ppq, map)
        - wavelyne_project::timeline::seconds_at(origin, ppq, map))
    .max(0.0);
    // ...and the part before tick zero, at the opening tempo.
    let before_zero = offset.saturating_sub(clip.start_tick);
    if before_zero > 0 {
        let opening = wavelyne_project::timeline::tempo_at(0, map);
        #[allow(clippy::cast_precision_loss)]
        let quarters = before_zero as f64 / f64::from(ppq.max(1));
        seconds += quarters * 60.0 / opening;
    }
    // ⚠ `rate` stands in for the session's: the ratio is source time over
    // timeline time, and measuring both sides at one rate is that ratio exactly.
    // ⛔ **`warp_rate`, so a STRETCHED clip skips its trim at its rate too**
    // (TASK-413): it walks its material `r` times as fast as the timeline, the
    // way a repitched one does — only its pitch stays.
    let ratio = warp_rate(project, clip, rate);
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let skipped = (seconds * f64::from(rate) * ratio) as u64;
    source_start_frame.saturating_add(skipped)
}

/// ⛔⛔ **HOW FAR A REPITCH MAY GO, EITHER WAY.**
///
/// ⚠ Two octaves up and two down. ▶ Not a taste: the worker asks for
/// `run * rate` source frames for one block, so an unbounded ratio is an
/// unbounded read -- and a warp mark dragged next to its neighbour produces
/// exactly that. Musically, four octaves is already past where repitching
/// material is anything but an effect.
pub const REPITCH_RANGE: std::ops::RangeInclusive<f64> = 0.25..=4.0;

/// ⛔ **A frame count at one rate, as a frame count at another.**
///
/// ⚠ **One function, every caller** — the clip's start in its source, the
/// source's own length, the loop's length and the repitch ratio. Copies of a
/// rounding rule are places for a 44.1 kHz sample to end up one frame short of
/// where the loop expects it. ⚠ Equal rates pass straight through, which is the
/// overwhelmingly common case and must cost nothing.
#[must_use]
pub fn at_session_rate(frames: u64, source_rate: u32, session_rate: u32) -> u64 {
    // ⛔ **It has to agree with `Resampler::new` about what gets converted.**
    // The resampler refuses a ratio outside `MAX_RATIO` and the source then
    // reads at the file's own rate — so scaling here anyway would break the
    // *"everything past this point is in session frames"* invariant the whole
    // worker rests on, for exactly the files that are already odd.
    if wavelyne_explorer::resample::Resampler::new(source_rate, session_rate).is_none() {
        return frames;
    }
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    {
        (frames as f64 * f64::from(session_rate) / f64::from(source_rate)) as u64
    }
}

/// ⛔⛔ **WHAT RATE A CLIP PLAYS ITS SOURCE AT, FROM ITS WARP MARKS** — source
/// frames per output frame, with the source read at `session_rate`.
///
/// ▶ Two marks tie two source frames to two ticks. The source distance
/// between them, at the session's rate, over the grid distance between them in
/// frames, IS the ratio -- that is the whole of "follow the tempo", and it
/// re-derives itself whenever the tempo map moves.
///
/// ⛔ **Here rather than on the playback worker, because two things need it.**
/// The worker reads at this rate, and [`source_start_of`] has to skip a trim at
/// it: a clip repitched an octave up that was trimmed by one bar has skipped
/// TWO bars of its file, and a window that skipped one replayed the bar the
/// producer cut.
///
/// ⚠ **`Off` and `Stretch` both answer 1.0, for different reasons.** `Off` is
/// the producer asking for the samples at their own rate. `Stretch` keeps its
/// pitch: its material is read from a RENDITION already stretched by
/// [`stretch_rate`] (TASK-413, `rendition`), at 1:1 — so the READ is never
/// resampled, and resampling it would move the pitch the stretch kept.
/// [`warp_rate`] is the rate the material is walked at, for both.
///
/// ⛔⛔ **A REVERSED OR LOOPING CLIP PLAYS AT ITS OWN RATE, FULL STOP.**
/// `AudioEditorView::can_repitch` is `!reversed && !loop_enabled`, and the
/// reversed read recovers its anchor by subtracting an UNSCALED distance — so a
/// reversed repitched clip walked forward through its file and off the end.
///
/// ⚠ **Fewer than two marks is 1.0 too.** One mark fixes a point and says
/// nothing about a rate.
#[must_use]
pub fn repitch_rate(project: &Project, clip: &Clip, session_rate: u32) -> f64 {
    let ClipContent::Audio { stretch, .. } = clip.content else {
        return 1.0;
    };
    if stretch == StretchMode::Repitch {
        marks_rate(project, clip, session_rate)
    } else {
        1.0
    }
}

/// ⛔⛔ **HOW FAST A WARPED CLIP WALKS ITS MATERIAL**, source time over timeline
/// time — [`repitch_rate`] for `Repitch`, [`stretch_rate`] for `Stretch`, 1.0
/// for `Off`. What a trim skips at ([`source_start_of`]) and where a pitch move
/// drawn on the timeline lands in the file (`editor::pitch_move_gesture`).
#[must_use]
pub fn warp_rate(project: &Project, clip: &Clip, session_rate: u32) -> f64 {
    let ClipContent::Audio { stretch, .. } = clip.content else {
        return 1.0;
    };
    match stretch {
        StretchMode::Repitch => marks_rate(project, clip, session_rate),
        StretchMode::Stretch => stretch_rate(project, clip).unwrap_or(1.0),
        StretchMode::Off => 1.0,
    }
}

/// ⛔⛔ **THE RATE A STRETCHED CLIP FOLLOWS THE TEMPO AT** — TASK-413, or
/// `None` when it is not stretched (another mode, reversed, looping, fewer than
/// two marks, or marks that ask for no change).
///
/// ⚠ **Measured in SECONDS, not at a session rate**, unlike the repitch read's:
/// it names the clip's rendition (`rendition::plan`), and a rendition made at
/// 48 kHz has to be the same file an export at 96 kHz asks for. The source span
/// over its own rate, against the grid span through the tempo map — the same
/// ratio, with nothing truncated to a frame on either side.
#[must_use]
pub fn stretch_rate(project: &Project, clip: &Clip) -> Option<f64> {
    let ClipContent::Audio { stretch, .. } = clip.content else {
        return None;
    };
    if stretch != StretchMode::Stretch {
        return None;
    }
    let (first, last, source_id) = warp_span(clip)?;
    let source_rate = project.audio_source(source_id)?.sample_rate;
    if source_rate == 0 {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let span = (last.source_frame - first.source_frame) as f64 / f64::from(source_rate);
    let map = project.tempo_map();
    let grid = wavelyne_project::timeline::seconds_at(last.tick, project.ppq(), map)
        - wavelyne_project::timeline::seconds_at(first.tick, project.ppq(), map);
    if grid.is_nan() || grid <= 0.0 || span <= 0.0 {
        return None;
    }
    let rate = (span / grid).clamp(*REPITCH_RANGE.start(), *REPITCH_RANGE.end());
    // ⚠ To a millionth, so float noise in the tempo map never names a second
    // rendition of the same stretch. A millionth of a 3-minute clip is 0.2 ms.
    let rate = (rate * 1e6).round() / 1e6;
    (rate.to_bits() != 1.0_f64.to_bits()).then_some(rate)
}

/// ⛔ **The two warp marks that tie a clip's material to the grid**, first and
/// last, and the source they are in — `None` for a clip that holds notes, a
/// reversed or looping one (see [`repitch_rate`]), fewer than two marks, or
/// marks that span nothing. ⚠ One answer for both of the rates read from them,
/// [`marks_rate`] and [`stretch_rate`].
fn warp_span(clip: &Clip) -> Option<(&WarpMarker, &WarpMarker, AudioSourceId)> {
    let ClipContent::Audio {
        reversed,
        ref warp_markers,
        source_id,
        ..
    } = clip.content
    else {
        return None;
    };
    if reversed || clip.loop_enabled {
        return None;
    }
    let (first, last) = (warp_markers.first()?, warp_markers.last()?);
    // ⚠ One mark, or two on the same frame, is no span.
    (last.source_frame > first.source_frame && last.tick > first.tick)
        .then_some((first, last, source_id))
}

/// The rate a clip's warp marks describe, whatever its mode — the shared half
/// of [`repitch_rate`] and [`warp_rate`]: 1.0 for a reversed or looping clip or
/// fewer than two marks ([`warp_span`]).
fn marks_rate(project: &Project, clip: &Clip, session_rate: u32) -> f64 {
    let Some((first, last, source_id)) = warp_span(clip) else {
        return 1.0;
    };

    // ⛔ **Source frames are FILE frames and the grid is in SESSION frames.**
    // Dividing one by the other without converting is the 44.1-in-48 bug.
    let source = project.audio_source(source_id);
    let span = source.map_or(last.source_frame - first.source_frame, |source| {
        at_session_rate(
            last.source_frame - first.source_frame,
            source.sample_rate,
            session_rate,
        )
    });
    let grid = frames_between(project, first.tick, last.tick, session_rate);
    if grid == 0 || span == 0 {
        return 1.0;
    }

    #[allow(clippy::cast_precision_loss)]
    let rate = span as f64 / grid as f64;
    rate.clamp(*REPITCH_RANGE.start(), *REPITCH_RANGE.end())
}

/// ⛔⛔ **A KIT'S OWN CONTROLS SPEAK ONLY WHILE THE TRACK IS A KIT** — R4-9,
/// M3's closeout (2026-10-31; the owner's call: *what you see is what you
/// hear*).
///
/// ▶ The Drum Map, and each lane's mute, solo and choke, are drawn only in the
/// drum view (`drummap::map_view`, the drum grid). With the view turned off the
/// roll draws every note at its own pitch and no lane at all — and a soloed
/// lane kept every other pitch silent, a map kept moving notes, with nothing on
/// screen to say why. So every reader that plays — playback, the export,
/// clip conversion, the browser's audition and, through [`placed_notes`], the
/// stage — asks here, and hears what the roll draws. ⚠ Kept, never cleared:
/// the view turned back on brings them back as they were.
#[must_use]
pub fn kit_lanes(track: &Track) -> &[DrumLane] {
    if track.drum_kit {
        &track.drum_lanes
    } else {
        &[]
    }
}

/// ⛔ **The track's Drum Map, while it is a kit** — see [`kit_lanes`].
#[must_use]
pub fn drum_map(track: &Track) -> Option<&DrumMap> {
    track.drum_map.as_ref().filter(|_| track.drum_kit)
}

/// ⛔⛔ **ONE NOTE OF A MIDI CLIP, WHERE IT ACTUALLY SOUNDS ON THE TIMELINE.**
#[derive(Clone, Copy, Debug)]
pub struct PlacedNote<'a> {
    /// The note as the pattern holds it — for its velocity, its chance and its
    /// deviation, which stay each caller's own policy.
    pub note: &'a Note,
    /// ⛔ **The pitch that sounds** — the pattern's, transposed by the
    /// PLACEMENT. Two clips of one pattern can sit a fifth apart.
    pub pitch: u8,
    /// Where it starts, in project ticks.
    pub on_tick: u64,
    /// Where it stops, in project ticks — never past the clip's end, and at
    /// least one tick after `on_tick`.
    pub off_tick: u64,
}

/// ⛔⛔ **EVERY NOTE A MIDI CLIP ACTUALLY PLAYS, WHERE IT PLAYS IT** — SP2,
/// IA3, IA10.
///
/// ▶ Placement was written five times with five rules. The playback worker had
/// it right; the lookahead index (`mixer::arrangement_index`) ignored the
/// transposition and heard muted clips; the companion export subtracted a trim
/// AFTER adding the note, so a note the trim had cut away landed BEFORE the clip
/// in a MIDI file a collaborator opens; and the clip conversion ignored the
/// trim, the transposition and the clip's end. ⛔ This is the one answer, and
/// every reader asks it:
///
/// - **A muted clip plays nothing.**
/// - **A left trim hides what it cut.** `content_offset_ticks` is subtracted
///   from the note's own tick with `checked_sub`: a note that starts before the
///   window is not there, rather than saturated onto the clip's first tick.
/// - **A note stops where its clip does**, and one that starts at or past the
///   clip's end is not there at all. ⚠ At least one tick long either way.
/// - **Transposed by the PLACEMENT** — `ClipContent::Midi::transpose_semis` —
///   and a note pushed off the keyboard is dropped, never wrapped: a wrapped
///   130 is a bass note where a cymbal was.
/// - ⛔⛔ **Through the track's Drum Map** (TASK-380B), before the
///   transposition: an imported row sounds as the kit piece the map says it
///   plays — Toontrack's 22 as the closed hat — so playback, the export, the
///   preview and the stage hear and see the same piece, and the pattern keeps
///   its notes as they came. ⚠ The map's table is built once per clip placed,
///   never per note.
///
/// ⚠ **What is NOT decided here** is each caller's own policy: a note's chance
/// and deviation (`Note::plays_at` is per pass), and a kit's muted lanes. Those
/// ride on [`PlacedNote::note`] and the caller's track.
///
/// ⚠ In the source's own order, not time order — sort if it matters.
pub fn placed_notes<'a>(
    project: &'a Project,
    clip: &'a Clip,
) -> impl Iterator<Item = PlacedNote<'a>> + 'a {
    notes_in_window(project, clip).filter(move |_| !clip.muted)
}

/// ⚠ **[`placed_notes`] with the clip's own mute left out** — every other rule
/// the same.
///
/// ▶ For the readers of the MATERIAL rather than what is heard: `clipconvert`
/// turns a clip into audio, and a producer converting a muted clip is asking
/// for its notes, not for a refusal that it has none; and *Rap it*
/// (`lyrics::rap_plan`) times a tapped take, which a producer mutes to rap over
/// the beat (R4, the M4 code review). Nothing that plays, meters or exports
/// may use this.
pub fn notes_in_window<'a>(
    project: &'a Project,
    clip: &'a Clip,
) -> impl Iterator<Item = PlacedNote<'a>> + 'a {
    let (notes, transpose) = match clip.content {
        ClipContent::Midi {
            source_id,
            transpose_semis,
        } => (
            project
                .midi_source(source_id)
                .map(|source| source.notes.values()),
            transpose_semis,
        ),
        _ => (None, 0),
    };
    let clip_end = clip.end_tick();
    let map = project
        .track(clip.track_id)
        .and_then(drum_map)
        .map(crate::drummap::table);
    notes.into_iter().flatten().filter_map(move |note| {
        let into_clip = note.start_tick.checked_sub(clip.content_offset_ticks)?;
        let on_tick = clip.start_tick.saturating_add(into_clip);
        if on_tick >= clip_end {
            return None;
        }
        let row = map
            .and_then(|plays| plays.get(usize::from(note.pitch)).copied())
            .unwrap_or(note.pitch);
        let pitch = u8::try_from(i32::from(row).saturating_add(i32::from(transpose)))
            .ok()
            .filter(|pitch| *pitch <= wavelyne_audio::notes::MAX_PITCH)?;
        Some(PlacedNote {
            note,
            pitch,
            on_tick,
            off_tick: on_tick
                .saturating_add(note.length_ticks.max(1))
                .min(clip_end),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::source::MidiSource;
    use wavelyne_project::track::{Track, TrackKind};
    use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId, ClipId, TrackId};

    fn commit(
        project: &mut Project,
        gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    ) {
        match project.commit(gesture, 1) {
            Ok(Some(_)) => {}
            Ok(None) => panic!("the gesture changed nothing"),
            Err(error) => panic!("the project refused the gesture: {error}"),
        }
    }

    /// A MIDI track with one clip of `notes` (start, length, pitch), placed at
    /// `start` for `length` ticks.
    fn midi(notes: &[(u64, u64, u8)], start: u64, length: u64) -> (Project, ClipId) {
        let mut project = Project::new(AuthorId::nil(), "Placed", 0);
        let track = Track::new(TrackKind::Midi, "Keys");
        let track_id = track.id;
        commit(&mut project, ops::add_track(track));
        let mut source = MidiSource::empty("Riff", 7_680);
        for (at, long, pitch) in notes {
            let note = ops::note(AuthorId::nil(), *at, *long, *pitch, 100);
            source.notes.insert(note.id, note);
        }
        let source_id = source.id;
        commit(&mut project, ops::add_midi_source(source));
        commit(
            &mut project,
            ops::place_pattern(track_id, source_id, start, length, "Riff"),
        );
        let clip = project.clips_on(track_id)[0].id;
        (project, clip)
    }

    fn placed(project: &Project, clip: ClipId) -> Vec<(u64, u64, u8)> {
        let Some(clip) = project.clip(clip) else {
            panic!("the clip is gone");
        };
        let mut out: Vec<(u64, u64, u8)> = placed_notes(project, clip)
            .map(|placed| (placed.on_tick, placed.off_tick, placed.pitch))
            .collect();
        out.sort_unstable();
        out
    }

    /// ⛔ **A clip trimmed from the left plays what it SHOWS.** The companion
    /// export subtracted the trim with `saturating_sub` after adding the note,
    /// so a note the trim had cut away landed BEFORE the clip — in a MIDI file a
    /// collaborator opens, a part that starts early.
    #[test]
    fn a_left_trimmed_clip_places_only_what_it_shows() {
        let (mut project, clip) = midi(
            &[(0, 480, 60), (960, 480, 62), (1_920, 480, 64)],
            3_840,
            3_840,
        );
        let trim = ops::trim_clip(&project, clip, 4_800, 2_880, 960);
        commit(&mut project, trim);
        assert_eq!(
            placed(&project, clip),
            vec![(4_800, 5_280, 62), (5_760, 6_240, 64)],
            "the trimmed-away note is back, or the kept ones moved"
        );
    }

    /// ⛔ **Transposed by the placement, and a note pushed off the keyboard is
    /// dropped rather than wrapped** — a wrapped 130 is a bass note where a
    /// cymbal was.
    #[test]
    fn a_transposed_clip_moves_its_pitches_and_drops_what_falls_off_the_keyboard() {
        let (mut project, clip) = midi(&[(0, 480, 60), (960, 480, 125)], 0, 3_840);
        commit(&mut project, ops::transpose_clip(clip, 5));
        assert_eq!(placed(&project, clip), vec![(0, 480, 65)]);
    }

    /// ⛔ **A muted clip places nothing** — it is silent on the timeline, so
    /// every reader that asks what sounds must hear nothing.
    #[test]
    fn a_muted_clip_places_nothing() {
        let (mut project, clip) = midi(&[(0, 480, 60)], 0, 3_840);
        commit(&mut project, ops::set_clip_muted(clip, true));
        assert!(
            placed(&project, clip).is_empty(),
            "a muted clip still sounds"
        );
    }

    /// ⛔⛔ **R4-9 — THE DRUM MAP SPEAKS ONLY WHILE THE TRACK IS A KIT.** ▶ It
    /// kept moving notes after the drum view was turned off, where the roll
    /// draws a note at its own pitch and no map at all: the roll showed one
    /// pitch and the track played another. What you see is what you hear.
    #[test]
    fn the_drum_map_plays_only_while_the_track_is_a_kit() {
        let (mut project, clip) = midi(&[(0, 240, 22)], 0, 3_840);
        let Some(track) = project.clip(clip).map(|found| found.track_id) else {
            panic!("the clip is gone");
        };
        commit(&mut project, ops::set_drum_kit(track, true));
        let map = wavelyne_project::track::DrumMap {
            preset: wavelyne_project::track::DrumMapPreset::Toontrack,
            rows: Vec::new(),
        };
        commit(&mut project, ops::set_drum_map(track, Some(map)));
        assert_ne!(
            placed(&project, clip),
            vec![(0, 240, 22)],
            "the map moved nothing — the fixture proves nothing"
        );
        commit(&mut project, ops::set_drum_kit(track, false));
        assert_eq!(
            placed(&project, clip),
            vec![(0, 240, 22)],
            "⛔ the map still moves a note on a track that is no longer a kit"
        );
    }

    /// ⛔ **A note stops where its clip does, and one past the end is not
    /// there at all.**
    #[test]
    fn a_note_past_the_clip_end_is_cut_or_dropped() {
        let (project, clip) = midi(&[(0, 480, 60), (960, 960, 62), (1_920, 480, 64)], 0, 1_440);
        assert_eq!(
            placed(&project, clip),
            vec![(0, 480, 60), (960, 1_440, 62)],
            "a note ran past its clip, or one after it was placed"
        );
    }

    /// An audio track with one clip of a 192 000-frame, 48 kHz source.
    fn audio() -> (Project, ClipId, TrackId) {
        let mut project = Project::new(AuthorId::nil(), "Window", 0);
        let track = Track::new(TrackKind::Audio, "Vox");
        let track_id = track.id;
        commit(&mut project, ops::add_track(track));
        let source = AudioSource {
            id: AudioSourceId::new(),
            name: "take".to_owned(),
            path: None,
            embedded: false,
            channels: 1,
            sample_rate: 48_000,
            frames: 192_000,
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        };
        commit(
            &mut project,
            ops::import_audio(source, track_id, 1_920, 3_840, "take"),
        );
        let clip = project.clips_on(track_id)[0].id;
        (project, clip, track_id)
    }

    /// ⛔⛔ **CR4 — A TRIM LONGER THAN THE CLIP'S DISTANCE FROM BAR ONE IS
    /// STILL A TRIM.** `saturating_sub` measured the skipped material from tick
    /// zero instead of from where it really began, so a clip trimmed by more
    /// than its own start silently replayed the part the producer cut.
    #[test]
    fn a_trim_longer_than_the_clips_start_still_skips_all_of_it() {
        let (mut project, clip, _) = audio();
        // At tick 480, trimmed by 960 ticks — half a second at 120 BPM.
        let trim = ops::trim_clip(&project, clip, 480, 1_920, 960);
        commit(&mut project, trim);
        let Some(held) = project.clip(clip) else {
            panic!("the clip is gone");
        };
        assert_eq!(
            source_start_of(&project, held, 48_000),
            24_000,
            "the trim was measured from tick zero"
        );
    }

    /// ⛔⛔ **CR4 — A REPITCHED CLIP SKIPS ITS TRIM AT ITS OWN RATE.** An
    /// octave up reads two source frames per output frame, so trimming half a
    /// second of the timeline skips a whole second of the file.
    #[test]
    fn a_repitched_clip_skips_its_trim_at_its_own_rate() {
        let (mut project, clip, _) = audio();
        let marks = vec![
            wavelyne_project::clip::WarpMarker {
                source_frame: 0,
                tick: 1_920,
            },
            wavelyne_project::clip::WarpMarker {
                source_frame: 96_000,
                tick: 3_840,
            },
        ];
        for change in [
            ops::AudioClipEdit::Stretch(StretchMode::Repitch),
            ops::AudioClipEdit::WarpMarkers(marks),
        ] {
            let Some(gesture) = ops::edit_audio_clip(&project, clip, change) else {
                panic!("the edit was refused");
            };
            commit(&mut project, gesture);
        }
        // Trim half a second off the front.
        let trim = ops::trim_clip(&project, clip, 2_880, 2_880, 960);
        commit(&mut project, trim);
        let Some(held) = project.clip(clip) else {
            panic!("the clip is gone");
        };
        assert!((repitch_rate(&project, held, 48_000) - 2.0).abs() < 1e-9);
        assert_eq!(
            source_start_of(&project, held, 48_000),
            48_000,
            "the trim was skipped at 1:1 on a clip playing at 2:1"
        );
    }
}
