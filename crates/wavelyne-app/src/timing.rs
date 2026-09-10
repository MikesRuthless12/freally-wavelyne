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
    TempoMap, TempoPoint, TimeSignature, TimeSignatureMap, Timing, MAX_BPM, MIN_BPM,
};
use wavelyne_project::project::{Project, TempoCurve, TimeSigMark};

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
    for mark in marks {
        map.set(TempoPoint {
            tick: mark.tick,
            bpm: mark.bpm.clamp(MIN_BPM, MAX_BPM),
            curve: match mark.curve {
                TempoCurve::Linear => wavelyne_audio::transport::TempoCurve::Linear,
                TempoCurve::Instant => wavelyne_audio::transport::TempoCurve::Instant,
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
        assert_eq!(
            timing.tempo.points()[1].curve,
            wavelyne_audio::transport::TempoCurve::Linear,
            "the curve is a wire value and it must not be dropped in translation"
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
