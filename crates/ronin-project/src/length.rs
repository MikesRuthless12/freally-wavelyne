//! ⛔ **How long a project may be, and the one place that decides.**
//!
//! **Owner's requirement, 2026-08-25 (TASK-045A).** The timeline is not fixed
//! at creation: the ruler grows as content is placed near its end, and a
//! producer can drag the end marker further out by hand.
//!
//! # ⛔ The ceiling is two hours, and it is a product decision
//!
//! Said out loud, enforced in one place, and **reported when it is reached
//! rather than silently refusing a drop**. At 960 PPQ and 120 BPM two hours is
//! 13 824 000 ticks, which fits in a `u32` with room to spare — so the limit
//! exists for a reason that has nothing to do with what the arithmetic can
//! hold.
//!
//! ⚠ **Why a limit at all.** The peak cache, the undo log and the arrangement's
//! virtualised window are all sized from the project's length. "Unbounded"
//! means the first person who types a large number into a project file
//! allocates until the process dies — HANDOFF trap 3, and `prd.md` § 2.7's rule
//! that a project file is untrusted input.
//!
//! ⚠ **The ceiling is in minutes, not in ticks**, because minutes are what the
//! message says and what a producer understands. Ticks per minute depend on the
//! tempo map, so [`max_ticks`] asks [`crate::timeline`] rather than multiplying
//! by a constant — a project at 5 BPM and one at 999 BPM have very different
//! tick ceilings and the same two-hour one.

use crate::project::TempoMark;
use crate::timeline;

/// ⛔ **Two hours.** The longest a Ronin project may be.
pub const MAX_LENGTH_MINUTES: u64 = 120;

/// The same ceiling in seconds, for the conversions.
pub const MAX_LENGTH_SECONDS: f64 = (MAX_LENGTH_MINUTES * 60) as f64;

/// How long a new project's timeline is before anybody drags it.
///
/// ⚠ Long enough that nothing a producer does in the first hour touches the
/// end, short enough that the ruler is not mostly empty on the first frame.
/// Five minutes at the project's own tempo, not five minutes of ticks.
pub const DEFAULT_LENGTH_MINUTES: u64 = 5;

/// The same, in seconds.
pub const DEFAULT_LENGTH_SECONDS: f64 = (DEFAULT_LENGTH_MINUTES * 60) as f64;

/// ⛔ **The shortest a project may be.** One bar at four-four.
///
/// ⚠ Not zero. A zero-length timeline divides by itself in every layout the
/// arrangement does — the scroll extent, the zoom-to-fit factor, the peak
/// cache's bucket size — and "the ruler disappeared" is what a producer would
/// report.
pub const MIN_LENGTH_TICKS: u64 = 3840;

/// ⛔ **The tick the two-hour ceiling falls on, for this tempo map.**
///
/// The one place the limit is computed. Everything that refuses a value —
/// [`crate::Project::apply`] for the project's own length, for a clip span and
/// for a marker — asks this rather than carrying a copy of the number.
#[must_use]
pub fn max_ticks(ppq: u32, tempo_map: &[TempoMark]) -> u64 {
    timeline::tick_at(MAX_LENGTH_SECONDS, ppq, tempo_map).max(MIN_LENGTH_TICKS)
}

/// The length a new project opens with, for this tempo map.
#[must_use]
pub fn default_ticks(ppq: u32, tempo_map: &[TempoMark]) -> u64 {
    timeline::tick_at(DEFAULT_LENGTH_SECONDS, ppq, tempo_map)
        .max(MIN_LENGTH_TICKS)
        .min(max_ticks(ppq, tempo_map))
}

/// Whether a tick is inside the two-hour ceiling.
#[must_use]
pub fn fits(tick: u64, ppq: u32, tempo_map: &[TempoMark]) -> bool {
    tick <= max_ticks(ppq, tempo_map)
}

/// ⛔ **What a producer is told when they reach the end.**
///
/// ⚠ It names the limit in minutes and says what happened, rather than being a
/// refusal with no number in it. The roadmap is explicit: *reported when it is
/// reached rather than silently refusing a drop*.
#[must_use]
pub fn too_long(tick: u64, ppq: u32, tempo_map: &[TempoMark]) -> String {
    let minutes = timeline::seconds_at(tick, ppq, tempo_map) / 60.0;
    format!("{minutes:.1} minutes in, and a Ronin project runs to {MAX_LENGTH_MINUTES} minutes")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{TempoCurve, PPQ};

    fn flat(bpm: f64) -> Vec<TempoMark> {
        vec![TempoMark {
            tick: 0,
            bpm,
            curve: TempoCurve::Instant,
        }]
    }

    #[test]
    fn two_hours_at_one_twenty_is_the_number_the_roadmap_names() {
        // 120 BPM = 2 beats a second = 1920 ticks a second at 960 PPQ.
        // 7200 seconds × 1920 = 13 824 000.
        assert_eq!(max_ticks(PPQ, &flat(120.0)), 13_824_000);
    }

    #[test]
    fn the_ceiling_is_two_hours_of_time_at_every_tempo() {
        // ⛔ The limit is two HOURS, not a tick count. A slow project and a fast
        // one have very different tick ceilings and the same two-hour one.
        for bpm in [5.0, 60.0, 120.0, 174.0, 999.0] {
            let map = flat(bpm);
            let ceiling = max_ticks(PPQ, &map);
            let minutes = timeline::seconds_at(ceiling, PPQ, &map) / 60.0;
            assert!(
                (minutes - MAX_LENGTH_MINUTES as f64).abs() < 0.01,
                "{bpm} BPM gave {minutes} minutes"
            );
        }
    }

    #[test]
    fn the_whole_ceiling_still_fits_in_a_u32() {
        // ⚠ The roadmap's own argument for why the limit is a product decision
        // rather than an arithmetic one. At the fastest tempo Ronin allows,
        // two hours is still comfortably inside 32 bits.
        assert!(u32::try_from(max_ticks(PPQ, &flat(MAX_BPM))).is_ok());
    }

    /// The fastest tempo a project may hold — mirrored so the test above reads
    /// as an argument rather than as a number.
    const MAX_BPM: f64 = crate::project::MAX_TEMPO;

    #[test]
    fn a_new_project_opens_shorter_than_the_ceiling_and_longer_than_a_bar() {
        let map = flat(120.0);
        let default = default_ticks(PPQ, &map);
        assert!(default >= MIN_LENGTH_TICKS);
        assert!(default < max_ticks(PPQ, &map));
    }

    #[test]
    fn a_hostile_tempo_map_still_produces_a_usable_ceiling() {
        // ⛔ Untrusted input, § 2.7. Every one of these is a shape a file could
        // carry, and not one of them may produce a zero or a `NaN` ceiling —
        // both divide by themselves in the arrangement's layout.
        for map in [Vec::new(), flat(f64::NAN), flat(0.0), flat(-1.0)] {
            let ceiling = max_ticks(PPQ, &map);
            assert!(ceiling >= MIN_LENGTH_TICKS, "{map:?} gave {ceiling}");
        }
        assert!(max_ticks(0, &flat(120.0)) >= MIN_LENGTH_TICKS);
    }

    #[test]
    fn the_refusal_names_the_limit_and_where_the_producer_was() {
        // ⚠ "Cannot do that" with no number in it is a message nobody can act
        // on. This is the sentence the arrangement shows when a drop lands past
        // the end.
        let message = too_long(20_000_000, PPQ, &flat(120.0));
        assert!(message.contains("120"), "{message}");
        assert!(message.contains("minutes"), "{message}");
    }

    #[test]
    fn what_fits_agrees_with_the_ceiling() {
        let map = flat(120.0);
        let ceiling = max_ticks(PPQ, &map);
        assert!(fits(ceiling, PPQ, &map));
        assert!(!fits(ceiling + 1, PPQ, &map));
    }
}
