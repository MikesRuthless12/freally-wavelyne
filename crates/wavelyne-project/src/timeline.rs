//! ⛔ **Ticks are the truth; seconds are derived.** `prd.md` § 6.
//!
//! Everything in a Wavelyne project is stored in ticks — clip positions, note
//! starts, markers, the loop brace, the project's own length. Seconds exist
//! only where a human has to read one, and they are computed **here**, from the
//! tempo map, rather than being stored anywhere.
//!
//! ⚠ **The alternative — storing both — is the bug this module exists to make
//! unrepresentable.** A clip that knows it starts at bar 5 *and* at 8.2 seconds
//! disagrees with itself the moment the tempo changes, and the disagreement is
//! silent: the arrangement draws one answer and the scheduler plays the other.
//!
//! # What is deliberately NOT here
//!
//! ⚠ **Bars and beats.** Those are a function of the *time-signature* map and
//! involve no tempo at all — a bar is `numerator × (4 / denominator) × ppq`
//! ticks whatever the tempo is doing. The ruler needs that answer sixty times a
//! second while it draws, so it lives on the front end (`src/lib/bars.ts`), and
//! it is not a second copy of anything in this file. See that module's header.

use crate::project::{TempoCurve, TempoMark, TimeSigMark, MAX_TEMPO, MIN_TEMPO};

/// Seconds per minute, named so the conversions below read as arithmetic
/// rather than as a magic 60.
const SECONDS_PER_MINUTE: f64 = 60.0;

/// The tempo used when a project has no tempo map at all.
///
/// ⚠ A project always has one — [`crate::Project::new`] seeds it — so this is
/// the answer for a **hostile file** whose map is empty, not a default anybody
/// reaches on purpose. Returning a tempo rather than an error keeps every
/// caller here total: a corrupt map must not make the ruler refuse to draw.
const FALLBACK_BPM: f64 = 120.0;

/// The tempo in force at a tick, following the map's curves.
///
/// ⚠ Clamped to the project's own tempo range on the way out. The map is
/// validated on the way in by [`crate::Project::apply`], but a linear ramp
/// evaluated between two valid marks cannot leave the range anyway — the clamp
/// is here so that a division by this value is provably safe rather than
/// safe-by-argument.
#[must_use]
pub fn tempo_at(tick: u64, map: &[TempoMark]) -> f64 {
    let Some(first) = map.first() else {
        return FALLBACK_BPM;
    };
    if tick <= first.tick {
        return clamp_bpm(first.bpm);
    }

    for pair in map.windows(2) {
        let (left, right) = (pair[0], pair[1]);
        if tick >= right.tick {
            continue;
        }
        return match right.curve {
            // ⛔ The tempo does not move until the mark arrives.
            TempoCurve::Instant => clamp_bpm(left.bpm),
            TempoCurve::Linear => {
                let span = right.tick.saturating_sub(left.tick);
                if span == 0 {
                    clamp_bpm(right.bpm)
                } else {
                    let travelled = (tick - left.tick) as f64 / span as f64;
                    clamp_bpm(left.bpm + (right.bpm - left.bpm) * travelled)
                }
            }
        };
    }

    // Past the last mark, the last mark's tempo holds for ever.
    map.last().map_or(FALLBACK_BPM, |mark| clamp_bpm(mark.bpm))
}

/// How many seconds into the session a tick falls.
///
/// ⛔ **Integrated over the map, not multiplied by one tempo.** A project whose
/// tempo changes at bar 33 has a different number of seconds before bar 65 than
/// the same project at a single tempo, and a playhead that used one tempo would
/// drift further from the audio the longer the session ran.
#[must_use]
pub fn seconds_at(tick: u64, ppq: u32, map: &[TempoMark]) -> f64 {
    let quarters_per_tick = quarters_per_tick(ppq);
    if map.is_empty() {
        return tick as f64 * quarters_per_tick * SECONDS_PER_MINUTE / FALLBACK_BPM;
    }

    let mut seconds = 0.0_f64;
    let mut cursor = 0_u64;

    for pair in map.windows(2) {
        let (left, right) = (pair[0], pair[1]);
        if right.tick <= cursor {
            continue;
        }
        let segment_end = right.tick.min(tick);
        if segment_end > cursor {
            seconds += segment_seconds(cursor, segment_end, left, right, quarters_per_tick);
        }
        if tick <= right.tick {
            return seconds;
        }
        cursor = right.tick;
    }

    // ⚠ The tail past the last mark, at that mark's tempo. Also the whole
    // answer for the single-tempo project, which is almost every project.
    let last = map.last().map_or(FALLBACK_BPM, |mark| clamp_bpm(mark.bpm));
    if tick > cursor {
        seconds += (tick - cursor) as f64 * quarters_per_tick * SECONDS_PER_MINUTE / last;
    }
    seconds
}

/// The tick a number of seconds into the session lands on.
///
/// ⛔ **The inverse of [`seconds_at`], and it walks the same map** rather than
/// dividing by an average. ⚠ Rounded **down**: this is what the 120-minute
/// ceiling is computed with, and a ceiling that rounded up would be a ceiling
/// one tick above the limit it names.
#[must_use]
pub fn tick_at(seconds: f64, ppq: u32, map: &[TempoMark]) -> u64 {
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    let quarters_per_tick = quarters_per_tick(ppq);
    let mut remaining = seconds;
    let mut cursor = 0_u64;

    for pair in map.windows(2) {
        let (left, right) = (pair[0], pair[1]);
        if right.tick <= cursor {
            continue;
        }
        let span = segment_seconds(cursor, right.tick, left, right, quarters_per_tick);
        if span >= remaining {
            // ⚠ Inside this segment. A linear ramp is inverted by bisection
            // rather than by the closed form: the closed form needs a `ln` and
            // a division by `b1 - b0`, both of which lose precision exactly
            // where the two tempi are nearly equal — which is the common case.
            return cursor
                + bisect(
                    cursor,
                    right.tick,
                    remaining,
                    left,
                    right,
                    quarters_per_tick,
                );
        }
        remaining -= span;
        cursor = right.tick;
    }

    let last = map.last().map_or(FALLBACK_BPM, |mark| clamp_bpm(mark.bpm));
    let ticks = remaining * last / (SECONDS_PER_MINUTE * quarters_per_tick);
    cursor.saturating_add(ticks.max(0.0) as u64)
}

/// How long the stretch between two ticks lasts, under one pair of marks.
fn segment_seconds(
    from: u64,
    to: u64,
    left: TempoMark,
    right: TempoMark,
    quarters_per_tick: f64,
) -> f64 {
    let ticks = to.saturating_sub(from) as f64;
    if ticks <= 0.0 {
        return 0.0;
    }
    let start_bpm = clamp_bpm(left.bpm);

    match right.curve {
        TempoCurve::Instant => ticks * quarters_per_tick * SECONDS_PER_MINUTE / start_bpm,
        TempoCurve::Linear => {
            let end_bpm = clamp_bpm(right.bpm);
            let span = right.tick.saturating_sub(left.tick) as f64;
            if span <= 0.0 {
                return ticks * quarters_per_tick * SECONDS_PER_MINUTE / end_bpm;
            }
            // The tempo at each end of the stretch we are actually measuring,
            // which may be a slice out of the middle of the ramp.
            let at = |tick: u64| {
                let travelled = (tick.saturating_sub(left.tick)) as f64 / span;
                start_bpm + (end_bpm - start_bpm) * travelled
            };
            let (b0, b1) = (at(from), at(to));
            // ⚠ `∫ dt / b(t)` with `b` linear in ticks is `T·ln(b1/b0)/(b1−b0)`.
            // ⛔ The guard is not a nicety: with `b1 == b0` that expression is
            // `0/0`, which is a `NaN` seconds reading in every single-tempo
            // project — i.e. in almost all of them.
            let quarters = ticks * quarters_per_tick;
            if (b1 - b0).abs() < f64::EPSILON * b0.max(1.0) {
                quarters * SECONDS_PER_MINUTE / b0
            } else {
                quarters * SECONDS_PER_MINUTE * (b1 / b0).ln() / (b1 - b0)
            }
        }
    }
}

/// Finds the tick inside one segment at which `target` seconds have elapsed.
///
/// ⚠ Bisection over at most 64 halvings, which is bounded work and cannot spin
/// — the Phase Gate 2 lesson about a loop on a path that must always terminate.
fn bisect(
    from: u64,
    to: u64,
    target: f64,
    left: TempoMark,
    right: TempoMark,
    quarters_per_tick: f64,
) -> u64 {
    let (mut low, mut high) = (0_u64, to.saturating_sub(from));
    while low < high {
        let middle = low + (high - low) / 2;
        let seconds = segment_seconds(from, from + middle, left, right, quarters_per_tick);
        if seconds < target {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}

/// Quarter notes per tick. ⚠ Guarded, because `ppq` arrives from a file.
fn quarters_per_tick(ppq: u32) -> f64 {
    if ppq == 0 {
        return 0.0;
    }
    1.0 / f64::from(ppq)
}

/// ⛔ Keeps every division below provably away from zero.
fn clamp_bpm(bpm: f64) -> f64 {
    if bpm.is_finite() {
        bpm.clamp(MIN_TEMPO, MAX_TEMPO)
    } else {
        FALLBACK_BPM
    }
}

/// ⛔⛔ **THE SIGNATURE IN FORCE AT A TICK.**
///
/// ⚠ **`src/lib/bars.ts` carries the twin of this and of
/// [`ticks_per_bar`]**, because the ruler draws bars in the page and the page
/// has the map. ▶ They are kept identical deliberately: same fallback of 4/4
/// when a project carries no map, same guards against a zero numerator or
/// denominator, same rounding. `timeline.bars.test.rs` pins the pair that
/// matters. A third copy is what the header of `scripts/lib/files.mjs` is about.
#[must_use]
pub fn signature_at(tick: u64, map: &[TimeSigMark]) -> TimeSigMark {
    // ⛔⛔ **THE MARK THAT STARTED LAST, WHATEVER ORDER THE LIST IS IN — AND
    // BEFORE EVERY MARK, THE EARLIEST MARK'S METRE** — P8, RC review of
    // 2026-09-24.
    //
    // ▶ The early `break` read the list as though it were sorted, so a map out
    // of order — a file read before it was repaired, a page's own copy —
    // answered the wrong metre from its first inversion on. ⚠ And *before the
    // first mark* is this function's answer to define, because the transport
    // seeds tick 0 with the opening mark (`wavelyne_app::timing`) and
    // `src/lib/bars.ts` answers the first mark too: the earliest mark's metre is
    // in force before it. `Session::ticks_per_bar` answered 4/4 there, so a
    // battle's windows were sized in a metre the ruler was not drawing; the
    // application is to ask this rather than keep its own.
    //
    // ⚠ Of two marks on one tick the LATER in the list wins — the rule
    // `ops::set_time_sig_map` keeps (`max_by_key` answers the last maximum).
    map.iter()
        .filter(|mark| mark.tick <= tick)
        .max_by_key(|mark| mark.tick)
        .or_else(|| map.iter().max_by_key(|mark| std::cmp::Reverse(mark.tick)))
        .copied()
        .unwrap_or(FOUR_FOUR)
}

/// ⛔⛔ **HOW MANY TICKS ONE BAR OF A SIGNATURE LASTS.**
///
/// ⚠ Guarded against a zero numerator or denominator, both of which a project
/// FILE can carry: a bar of zero ticks is a loop that never advances, and a
/// ruler drawn from it hangs the window rather than drawing wrongly. The same
/// guard, for the same reason, as the TypeScript twin.
#[must_use]
pub fn ticks_per_bar(signature: TimeSigMark, ppq: u32) -> u64 {
    let numerator = u64::from(signature.numerator.max(1));
    let denominator = u64::from(signature.denominator.max(1));
    (u64::from(ppq) * 4 * numerator / denominator).max(1)
}

/// What a time signature is worth when a project carries none at all.
const FOUR_FOUR: TimeSigMark = TimeSigMark {
    tick: 0,
    numerator: 4,
    denominator: 4,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::PPQ;

    fn instant(tick: u64, bpm: f64) -> TempoMark {
        TempoMark {
            tick,
            bpm,
            curve: TempoCurve::Instant,
        }
    }

    fn ramp(tick: u64, bpm: f64) -> TempoMark {
        TempoMark {
            tick,
            bpm,
            curve: TempoCurve::Linear,
        }
    }

    #[test]
    fn one_bar_at_one_twenty_is_two_seconds() {
        // Four beats at 120 BPM. The arithmetic everybody checks a DAW against.
        let map = [instant(0, 120.0)];
        let seconds = seconds_at(u64::from(PPQ) * 4, PPQ, &map);
        assert!((seconds - 2.0).abs() < 1e-9, "{seconds}");
    }

    #[test]
    fn a_tempo_change_part_way_through_changes_the_answer() {
        // ⛔ The reason this is integrated rather than multiplied. Two bars at
        // 120 then two at 240 is 2 + 1 seconds, not 4 × either.
        let map = [instant(0, 120.0), instant(u64::from(PPQ) * 8, 240.0)];
        let two_bars = seconds_at(u64::from(PPQ) * 8, PPQ, &map);
        let four_bars = seconds_at(u64::from(PPQ) * 16, PPQ, &map);
        assert!((two_bars - 4.0).abs() < 1e-9, "{two_bars}");
        assert!((four_bars - 6.0).abs() < 1e-9, "{four_bars}");
    }

    #[test]
    fn a_linear_ramp_lands_between_the_two_flat_answers() {
        // A ramp from 120 to 240 over four beats takes longer than four beats
        // at 240 and less time than four beats at 120. Bracketing it is a
        // stronger test than asserting the closed form, which would just be the
        // implementation written twice.
        let end = u64::from(PPQ) * 4;
        let ramped = seconds_at(end, PPQ, &[instant(0, 120.0), ramp(end, 240.0)]);
        let fast = seconds_at(end, PPQ, &[instant(0, 240.0)]);
        let slow = seconds_at(end, PPQ, &[instant(0, 120.0)]);
        assert!(ramped > fast, "{ramped} vs {fast}");
        assert!(ramped < slow, "{ramped} vs {slow}");
    }

    #[test]
    fn a_ramp_between_two_equal_tempi_is_not_nan() {
        // ⛔ `T·ln(b1/b0)/(b1−b0)` is `0/0` when the two tempi are equal, and
        // "equal" is the normal case — a map whose marks happen to agree. A
        // `NaN` here would put the playhead at `NaN` pixels, which draws
        // nothing at all and looks like the transport is dead.
        let end = u64::from(PPQ) * 4;
        let seconds = seconds_at(end, PPQ, &[instant(0, 120.0), ramp(end, 120.0)]);
        assert!(seconds.is_finite(), "{seconds}");
        assert!((seconds - 2.0).abs() < 1e-9, "{seconds}");
    }

    #[test]
    fn ticks_and_seconds_are_inverses_across_a_tempo_map() {
        // ⛔ The property that matters: the ceiling is computed with `tick_at`
        // and reported with `seconds_at`, so a drift between them would put the
        // limit somewhere other than where the message says it is.
        let map = [
            instant(0, 90.0),
            ramp(u64::from(PPQ) * 16, 174.0),
            instant(u64::from(PPQ) * 64, 128.0),
        ];
        for tick in [0_u64, 480, 15_360, 61_440, 240_000, 1_000_000] {
            let seconds = seconds_at(tick, PPQ, &map);
            let back = tick_at(seconds, PPQ, &map);
            // ⚠ Within one tick: `tick_at` rounds down by design.
            assert!(
                back.abs_diff(tick) <= 1,
                "tick {tick} → {seconds}s → {back}"
            );
        }
    }

    #[test]
    fn an_empty_or_hostile_tempo_map_still_answers() {
        // ⛔ A corrupt map must not make the ruler refuse to draw. Every one of
        // these is a shape a file could carry.
        assert!(seconds_at(96_000, PPQ, &[]).is_finite());
        assert!(seconds_at(96_000, PPQ, &[instant(0, f64::NAN)]).is_finite());
        assert!(seconds_at(96_000, PPQ, &[instant(0, 0.0)]).is_finite());
        assert!(seconds_at(96_000, 0, &[instant(0, 120.0)]).is_finite());
        assert_eq!(tick_at(f64::NAN, PPQ, &[instant(0, 120.0)]), 0);
        assert_eq!(tick_at(-5.0, PPQ, &[instant(0, 120.0)]), 0);
    }

    #[test]
    fn the_tempo_in_force_follows_the_curve_rather_than_the_nearest_mark() {
        let end = u64::from(PPQ) * 4;
        let instant_map = [instant(0, 120.0), instant(end, 240.0)];
        // ⛔ Instant means the old tempo holds right up to the mark.
        assert!((tempo_at(end - 1, &instant_map) - 120.0).abs() < 1e-9);
        assert!((tempo_at(end, &instant_map) - 240.0).abs() < 1e-9);

        let ramp_map = [instant(0, 120.0), ramp(end, 240.0)];
        let halfway = tempo_at(end / 2, &ramp_map);
        assert!((halfway - 180.0).abs() < 1e-6, "{halfway}");
    }
    /// ⛔⛔ **THE BAR MATHS AGREES WITH `src/lib/bars.ts`.**
    ///
    /// ▶ The page draws the ruler from its own copy and Rust warps a clip
    /// from this one. ⚠ These are the values the TypeScript produces for the
    /// same inputs -- `ppq * 4 * numerator / denominator`, floored at 1, with
    /// 4/4 when the map is empty. A change here that is not made there puts the
    /// grid a producer SEES out of step with the grid a clip is warped to.
    #[test]
    fn a_bar_is_the_same_length_here_as_it_is_in_the_page() {
        let four_four = TimeSigMark {
            tick: 0,
            numerator: 4,
            denominator: 4,
        };
        assert_eq!(ticks_per_bar(four_four, PPQ), u64::from(PPQ) * 4);

        let three_four = TimeSigMark {
            tick: 0,
            numerator: 3,
            denominator: 4,
        };
        assert_eq!(ticks_per_bar(three_four, PPQ), u64::from(PPQ) * 3);

        let six_eight = TimeSigMark {
            tick: 0,
            numerator: 6,
            denominator: 8,
        };
        assert_eq!(ticks_per_bar(six_eight, PPQ), u64::from(PPQ) * 3);
    }

    /// ⚠ **A project file can carry a zero.** A bar of zero ticks is a loop
    /// that never advances; the page guards it for the ruler and this guards it
    /// for the warp.
    #[test]
    fn a_zero_in_the_signature_is_a_bar_of_one_tick_not_of_none() {
        let broken = TimeSigMark {
            tick: 0,
            numerator: 0,
            denominator: 0,
        };
        assert!(ticks_per_bar(broken, PPQ) >= 1);
    }

    /// ⛔ **An empty map is 4/4**, the same fallback the page uses. A project
    /// with no time-signature map is ordinary, not broken.
    #[test]
    fn no_map_at_all_is_four_four() {
        let found = signature_at(0, &[]);
        assert_eq!(found.numerator, 4);
        assert_eq!(found.denominator, 4);
    }

    /// ⚠ The mark in force is the LAST one at or before the tick, not the
    /// first one after it.
    #[test]
    fn the_signature_in_force_is_the_last_one_that_started() {
        let map = [
            TimeSigMark {
                tick: 0,
                numerator: 4,
                denominator: 4,
            },
            TimeSigMark {
                tick: 1_000,
                numerator: 3,
                denominator: 4,
            },
        ];
        assert_eq!(signature_at(999, &map).numerator, 4);
        assert_eq!(signature_at(1_000, &map).numerator, 3);
        assert_eq!(signature_at(5_000, &map).numerator, 3);
    }

    /// ⛔⛔ **BEFORE THE FIRST MARK, THE FIRST MARK'S METRE** — P8.
    ///
    /// ▶ Three places answered *"what metre is in force at tick 0"* for a map
    /// whose first mark is later, and they did not agree: this function and
    /// `src/lib/bars.ts` answer the first mark; the transport seeds tick 0 with
    /// the opening mark (`wavelyne_app::timing::signatures_of`), which is the
    /// same answer; and `Session::ticks_per_bar` answered **4/4** — so a battle's
    /// windows were sized in a metre the ruler was not drawing. ⛔ This is the
    /// answer, and the app is to ask it rather than keep its own.
    #[test]
    fn before_the_first_mark_the_first_marks_metre_is_in_force() {
        let map = [TimeSigMark {
            tick: 3_840,
            numerator: 7,
            denominator: 8,
        }];
        assert_eq!(signature_at(0, &map).numerator, 7);
        assert_eq!(ticks_per_bar(signature_at(0, &map), PPQ), 3_360);
    }

    /// ⚠ **A map out of order still answers the mark that STARTED last.**
    ///
    /// ▶ The model refuses an unsorted map now (IPA5), but this is also read
    /// from a file before it is repaired, and from a page's own copy. The early
    /// `break` read an unsorted map as though it were sorted and answered the
    /// wrong metre.
    #[test]
    fn a_map_out_of_order_still_answers_the_mark_in_force() {
        let map = [
            TimeSigMark {
                tick: 1_000,
                numerator: 3,
                denominator: 4,
            },
            TimeSigMark {
                tick: 0,
                numerator: 4,
                denominator: 4,
            },
        ];
        assert_eq!(signature_at(2_000, &map).numerator, 3);
        assert_eq!(signature_at(500, &map).numerator, 4);
    }
}
