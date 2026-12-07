//! The project's tempo map and metre map, as the audio engine reads them.
//!
//! ⛔ **Nothing in the product carried these across until now, and the gap was
//! invisible.** `wavelyne_audio::transport::Transport` owns a `TempoMap` and a
//! `TimeSignatureMap`, has `set_tempo` and `set_signatures` marked *off the
//! audio thread*, and **not one caller anywhere in the workspace ever called
//! either**. So the engine ran at its default 120 BPM in 4/4 whatever the
//! project said: the playhead moved at the wrong speed, the bar-and-beat
//! readout was wrong, the metronome clicked in a metre nobody had chosen, and
//! the arrangement's tempo field changed a number that reached nothing.
//!
//! ⚠ **It survived every gate because every test set the maps directly.** The
//! transport's own tests build a transport and call `set_signatures`; the
//! seam's tests assert on what the *project* holds. Both halves were covered
//! and the seam between them was not — HANDOFF trap 8, in the same shape as
//! the recording tap that was never passed and the meter slot that was only
//! ever assigned to the master.
//!
//! ⛔ **This module is the crossing, and it is one direction only.** The project
//! is the truth; the engine is a projection of it, exactly as
//! [`crate::mixer::Projection`] makes the engine's mixer a projection of the
//! project's tracks. Nothing here reads the engine back.

use wavelyne_audio::transport::{
    LoopRegion, MarkAction, MarkerMap, TempoMap, TempoPoint, TimeSignature, TimeSignatureMap,
    Timing, MAX_BPM, MIN_BPM,
};
use wavelyne_project::project::{MarkerAction, Project, TempoCurve, TimeSigMark};

/// ⛔ **Both sides count 960 ticks to the quarter, and this is where that is
/// checked.**
///
/// ⚠ A `const` assertion rather than a comment: the two constants are declared
/// in crates that do not import each other, so nothing but this would notice if
/// one of them moved. A drift would put every tempo change at the wrong tick,
/// which sounds like a project that gradually goes out of time.
const _: () = assert!(wavelyne_project::project::PPQ == wavelyne_audio::transport::PPQ);

/// The project's timing, as the engine reads it.
///
/// ⚠ **Rebuilt whole rather than diffed.** A tempo map is a handful of points;
/// working out which ones changed would be more code than rebuilding it, and
/// the handover transfers ownership either way — see `wavelyne_audio::schedule`.
#[must_use]
pub fn timing_of(project: &Project) -> Timing {
    Timing {
        tempo: tempo_of(project),
        signatures: signatures_of(project),
        loop_region: Some(loop_of(project)),
        markers: markers_of(project),
    }
}

/// ⛔⛔ **THE TIME MARKERS' ACTIONS** — TASK-437S, compiled here, off the audio
/// thread, so the callback only searches them. Ticks, as the brace crosses;
/// the transport converts to subticks where it cuts a block.
///
/// ⛔ **The song's end is where its content ends** — `content_end_tick`, the
/// end a bounce renders to — and that is where a Loop marker with no marker
/// after it goes back from. ⚠ Not `length_ticks`: that is the ruler's extent,
/// five minutes on a project nobody has dragged, and a last Loop marker would
/// play minutes of silence before going round.
fn markers_of(project: &Project) -> MarkerMap {
    let marks: Vec<(u64, MarkAction)> = project
        .markers()
        .iter()
        .map(|marker| {
            let action = match marker.action {
                MarkerAction::None => MarkAction::None,
                MarkerAction::Start => MarkAction::Start,
                MarkerAction::Loop => MarkAction::Loop,
                MarkerAction::Skip => MarkAction::Skip,
                MarkerAction::Pause => MarkAction::Pause,
            };
            (marker.tick, action)
        })
        .collect();
    MarkerMap::new(&marks, project.content_end_tick())
}

/// ⛔⛔ **THE LOOP BRACE, WHICH HAD NO CROSSING AT ALL.**
///
/// ▶ `Transport::set_loop` was called by tests and by nothing else, so the
/// ruler's loop region drew, saved, undid and synced — and the transport played
/// straight through it. ⚠ It rides the timing handover because it changes on the
/// same path (a committed edit) and must reach the audio thread without
/// allocating; `retime` already compares and publishes this struct.
///
/// ⚠ **Always `Some`, with `enabled` carried as it is.** Switching the brace off
/// is then a change `retime` sees and hands over, rather than a `None` that
/// could equally mean "nothing said". The transport refuses a span whose end is
/// not past its start — see `Transport::swap_timing`.
fn loop_of(project: &Project) -> LoopRegion {
    let span = project.loop_span();
    LoopRegion {
        start: span.start,
        end: span.end,
        enabled: span.enabled,
    }
}

/// The tempo map. ⚠ Never empty: a map with no points has no tempo at all.
fn tempo_of(project: &Project) -> TempoMap {
    let marks = project.tempo_map();
    // ⛔ **The first mark seeds the map rather than being pushed into a
    // default.** `TempoMap::new` plants a point at tick 0, and a project whose
    // first mark is *not* at tick 0 would otherwise play its opening bars at
    // 120 BPM before jumping — which reads as the file being corrupt.
    let mut map = TempoMap::new(marks.first().map_or(120.0, |mark| mark.bpm));
    for (at, mark) in marks.iter().enumerate() {
        // ⛔⛔ **IPA1 — THE CURVE BELONGS TO THE SEGMENT, AND THE TWO SIDES FILE
        // IT UNDER DIFFERENT ENDS.** The project's `Linear` on a mark means
        // *"ramp FROM the previous mark TO this one"* (`timeline::tempo_at`
        // reads `right.curve`); the transport's `Linear` on a point means
        // *"ramp FROM this point TO the next"* (`TempoMap::bpm_at`). Copied
        // across unchanged, every ramp played one segment late — flat through
        // the bars the producer drew it over, then ramping after the mark
        // towards the one after — and the playhead, the metronome and every
        // tempo-synced device disagreed with the ruler by up to a second. So a
        // point takes the curve of the mark AFTER it, and the last point, with
        // nothing to ramp to, holds.
        let ramps_on = marks
            .get(at + 1)
            .is_some_and(|next| next.curve == TempoCurve::Linear);
        map.set(TempoPoint {
            tick: mark.tick,
            bpm: mark.bpm.clamp(MIN_BPM, MAX_BPM),
            curve: if ramps_on {
                wavelyne_audio::transport::TempoCurve::Linear
            } else {
                wavelyne_audio::transport::TempoCurve::Instant
            },
        });
    }
    map
}

/// The metre map. ⚠ Same rule: the opening metre seeds it.
fn signatures_of(project: &Project) -> TimeSignatureMap {
    let marks = project.time_sig_map();
    let opening = marks.first().copied().unwrap_or(TimeSigMark {
        tick: 0,
        numerator: 4,
        denominator: 4,
    });
    // ⚠ `TimeSignature::new` bounds both halves — a denominator that is not a
    // power of two is not a time signature, and a numerator of zero is a bar of
    // no beats, which is an infinite loop in every bar-counting routine
    // downstream. Both come out of untrusted project files.
    let mut map = TimeSignatureMap::new(TimeSignature::new(opening.numerator, opening.denominator));
    for mark in marks {
        map.set(
            mark.tick,
            TimeSignature::new(mark.numerator, mark.denominator),
        );
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::{ops, AuthorId};

    fn project() -> Project {
        Project::new(AuthorId::nil(), "Timing", 0)
    }

    fn commit(
        project: &mut Project,
        gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    ) {
        project
            .commit(gesture, 1)
            .expect("commits")
            .expect("applies");
    }

    #[test]
    fn the_engine_reads_the_project_tempo_and_not_its_own_default() {
        // ⛔ The defect this module exists for. The engine ran at 120 BPM
        // whatever the arrangement's tempo field said, because nothing carried
        // the number across.
        let mut project = project();
        commit(&mut project, ops::set_tempo(60.0));

        let timing = timing_of(&project);
        assert!(
            (timing.tempo.bpm_at(0) - 60.0).abs() < f64::EPSILON,
            "the engine would still be at {}",
            timing.tempo.bpm_at(0)
        );
    }

    #[test]
    fn a_project_whose_first_mark_is_not_at_tick_zero_still_opens_in_tempo() {
        // ⚠ Otherwise the opening bars play at 120 and then jump, which reads as
        // a corrupt file rather than as a missing point.
        let mut project = project();
        commit(
            &mut project,
            ops::set_tempo_map(vec![wavelyne_project::project::TempoMark {
                tick: 3840,
                bpm: 90.0,
                curve: TempoCurve::Instant,
            }]),
        );

        let timing = timing_of(&project);
        assert!((timing.tempo.bpm_at(0) - 90.0).abs() < f64::EPSILON);
        assert!((timing.tempo.bpm_at(4000) - 90.0).abs() < f64::EPSILON);
    }

    #[test]
    fn every_tempo_change_survives_the_crossing() {
        let mut project = project();
        commit(
            &mut project,
            ops::set_tempo_map(vec![
                wavelyne_project::project::TempoMark {
                    tick: 0,
                    bpm: 100.0,
                    curve: TempoCurve::Instant,
                },
                wavelyne_project::project::TempoMark {
                    tick: 1920,
                    bpm: 140.0,
                    curve: TempoCurve::Linear,
                },
            ]),
        );

        let timing = timing_of(&project);
        assert_eq!(timing.tempo.points().len(), 2);
        assert!((timing.tempo.bpm_at(0) - 100.0).abs() < f64::EPSILON);
        assert!((timing.tempo.bpm_at(1920) - 140.0).abs() < f64::EPSILON);
        // ⛔⛔ **THE RAMP IS NOT DROPPED, AND IT IS IN THE RIGHT SEGMENT.**
        //
        // ▶ This asserted `points()[1].curve == Linear`, which is the IPA1
        // defect written down as the expected answer: the project's `Linear`
        // on a mark means *"ramps FROM the previous mark"*, the transport's on
        // a point means *"ramps TO the next one"*, so a curve copied across
        // unchanged ramped from 1920 onwards — past the last point, where
        // there is nothing to ramp to — and the accelerando the producer drew
        // over bars 1–2 played as a flat 100 and a step. ⚠ The claim that
        // matters is the tempo half-way through the ramp.
        assert!(
            (timing.tempo.bpm_at(960) - 120.0).abs() < 1e-9,
            "half-way through the ramp the engine plays {} BPM",
            timing.tempo.bpm_at(960)
        );
    }

    /// ⛔⛔ **IPA1 — THE ENGINE'S CLOCK AND THE PROJECT'S CLOCK AGREE MID-RAMP.**
    ///
    /// ▶ The ruler, the clips and every frame conversion in `wavelyne-app` use
    /// `wavelyne_project::timeline`; the playhead and the audio thread use the
    /// transport's map. With the ramp a segment late, the two disagreed by up to
    /// a second over a four-bar rallentando — the playhead ran ahead of the
    /// audio it was drawn over.
    #[test]
    fn the_playhead_seconds_match_the_projects_seconds_through_a_ramp() {
        let mut project = project();
        let marks = vec![
            wavelyne_project::project::TempoMark {
                tick: 0,
                bpm: 120.0,
                curve: TempoCurve::Instant,
            },
            // ⚠ A four-bar rallentando to 60, then 60 holds.
            wavelyne_project::project::TempoMark {
                tick: 7_680 * 2,
                bpm: 60.0,
                curve: TempoCurve::Linear,
            },
        ];
        commit(&mut project, ops::set_tempo_map(marks.clone()));
        let timing = timing_of(&project);
        for tick in [960, 3_840, 7_680, 11_520, 15_360, 19_200] {
            let engine = timing.tempo.seconds_at(tick);
            let drawn = wavelyne_project::timeline::seconds_at(tick, project.ppq(), &marks);
            assert!(
                (engine - drawn).abs() < 1e-6,
                "at tick {tick} the playhead says {engine:.6} s and the ruler {drawn:.6} s"
            );
            let bpm = timing.tempo.bpm_at(tick);
            let drawn_bpm = wavelyne_project::timeline::tempo_at(tick, &marks);
            assert!(
                (bpm - drawn_bpm).abs() < 1e-6,
                "at tick {tick} the engine plays {bpm} BPM and the project says {drawn_bpm}"
            );
        }
    }

    /// ⛔⛔ **THE LOOP BRACE CROSSES WITH THE TIMING** — it had no crossing at
    /// all, so the ruler's loop region never looped anything.
    #[test]
    fn the_loop_brace_crosses_on_and_off() {
        let mut project = project();
        commit(&mut project, ops::set_loop(1_920, 7_680, true));
        assert_eq!(
            timing_of(&project).loop_region,
            Some(wavelyne_audio::transport::LoopRegion {
                start: 1_920,
                end: 7_680,
                enabled: true,
            }),
            "the loop the producer switched on never reached the engine"
        );

        // ⚠ Off is carried rather than dropped, so switching it off is a change
        // `retime` sees and hands over.
        commit(&mut project, ops::set_loop(1_920, 7_680, false));
        let off = timing_of(&project).loop_region;
        assert_eq!(off.map(|region| region.enabled), Some(false));
    }

    /// ⛔⛔ **TASK-437S — THE MARKERS' ACTIONS CROSS WITH THE TIMING**, the last
    /// Loop marker going back from the song's end: where its last clip ends.
    #[test]
    fn the_markers_actions_cross_with_the_timing() {
        use wavelyne_audio::transport::{Cue, CueKind};
        use wavelyne_project::project::Marker;
        use wavelyne_project::source::MidiSource;
        use wavelyne_project::track::{Track, TrackKind};

        const BAR: u64 = 3_840;
        let mark = |tick, action| Marker {
            tick,
            name: "Part".to_owned(),
            color: 0,
            action,
        };
        let mut project = project();
        let labels = vec![mark(0, MarkerAction::None), mark(BAR, MarkerAction::None)];
        commit(&mut project, ops::set_markers(labels));
        assert_eq!(
            timing_of(&project).markers,
            MarkerMap::default(),
            "a project of labels hands the transport nothing to do"
        );

        // ⚠ The song runs to bar 9: one clip, bar 1 to bar 9.
        let track = Track::new(TrackKind::Midi, "Keys");
        let id = track.id;
        commit(&mut project, ops::add_track(track));
        let source = MidiSource::empty("Hook", BAR);
        let source_id = source.id;
        commit(&mut project, ops::add_midi_source(source));
        commit(
            &mut project,
            ops::place_pattern(id, source_id, 0, 8 * BAR, "Hook"),
        );
        commit(
            &mut project,
            ops::set_markers(vec![
                mark(4 * BAR, MarkerAction::Loop),
                mark(0, MarkerAction::None),
                mark(BAR / 2, MarkerAction::Start),
                mark(BAR, MarkerAction::Skip),
                mark(2 * BAR, MarkerAction::Pause),
            ]),
        );
        let timing = timing_of(&project);
        assert_eq!(timing.markers.start(), Some(BAR / 2));
        assert_eq!(
            timing.markers.cues(),
            &[
                Cue {
                    at: BAR,
                    kind: CueKind::Jump { to: 2 * BAR }
                },
                Cue {
                    at: 2 * BAR,
                    kind: CueKind::Pause
                },
                Cue {
                    at: 8 * BAR,
                    kind: CueKind::Wrap { start: 4 * BAR }
                },
            ],
            "⛔ the markers' actions never reached the engine"
        );
    }

    #[test]
    fn the_metre_crosses_too_and_a_hostile_one_is_bounded() {
        // ⛔ A denominator that is not a power of two is not a time signature,
        // and a numerator of zero is a bar of no beats. Both come out of a file.
        let map = signatures_of(&project());
        assert_eq!(map.at(0), TimeSignature::new(4, 4));

        assert_eq!(TimeSignature::new(0, 4).numerator, 1);
        assert_eq!(TimeSignature::new(4, 5).denominator, 4);
    }
}
