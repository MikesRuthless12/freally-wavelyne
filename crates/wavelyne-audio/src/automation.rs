//! ⛔ **Automation, as the audio thread reads it** — TASK-058, FR-021.
//!
//! ⛔ **SAMPLE-ACCURATE, and that is a specific claim.** A parameter that moved
//! once per block would step 187 times a second at 256 frames and 48 kHz, and a
//! stepping fader is a fader you can hear. What crosses to the audio thread is a
//! set of breakpoints, and the renderer reads one **per sample**.
//!
//! ⛔ **IT ALLOCATES NOTHING.** [`Curve`] is a fixed-size `Copy` value — arrays,
//! not a `Vec` — because Build Philosophy § 3 says the audio thread allocates
//! nothing, and `crates/wavelyne-audio/tests/audio_thread.rs` counts to make sure.
//!
//! ⛔ **The values are READ, never re-derived.** The project's own
//! `automation::value_at` produced them off the audio thread; nothing here
//! re-interpolates a tick into a value, because two answers to "where is the
//! fader" is the defect § 5 is written against.
//!
//! ⛔ **Keyed in SUBTICKS, not in frames.** A frame offset is only meaningful
//! inside one block, and a curve published every twenty milliseconds spans
//! several. Subticks are the transport's own unit and the playhead's, so a
//! curve is correct in every block it covers and needs no tempo map on this
//! side of the seam. See `transport::SUBTICKS_PER_TICK`.

/// The most breakpoints one published curve may carry.
///
/// ⛔ **A bound, because this is a fixed-size buffer on the audio thread.** A
/// publish covers about twenty milliseconds; 64 breakpoints inside that is a
/// curve drawn far finer than anything a producer can hear, and past it the
/// extra points are dropped rather than the block being late.
pub const MAX_BREAKPOINTS: usize = 64;

/// ⛔ **One parameter's movement across the span it was published for.**
///
/// ⚠ `Copy` and fixed-size on purpose — see the module header. It is 776 bytes
/// on a 64-bit target — sixty-four ticks, sixty-four values and a count — which
/// is the price of never touching an allocator in the callback.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    /// How many breakpoints are in use.
    count: usize,
    /// Where each sits, in subticks on the timeline.
    ticks: [u64; MAX_BREAKPOINTS],
    /// The value at each.
    values: [f32; MAX_BREAKPOINTS],
}

impl Default for Curve {
    fn default() -> Self {
        Self::flat(1.0)
    }
}

impl Curve {
    /// A curve that does not move, anchored at subtick zero.
    #[must_use]
    pub fn flat(value: f32) -> Self {
        Self::starting_at(0, value)
    }

    /// ⛔ **A curve that does not move, anchored WHERE THE SPAN BEGINS.**
    ///
    /// ⛔ **The anchor is not a detail.** A curve's first segment runs from
    /// its first breakpoint to its second, and `at` interpolates across it. A
    /// seed at subtick zero under a span that begins at bar 100 makes that
    /// segment the whole session: every sample of the block reads a value from
    /// almost the end of it, so the fader runs a beat ahead of the playhead and
    /// steps once per publish instead of sweeping. ⚠ A lane that is NOT
    /// moving is unaffected, which is why this was invisible — it is wrong in
    /// exactly the case the feature exists for. Found by the Phase Gate 5 review.
    #[must_use]
    pub fn starting_at(subtick: u64, value: f32) -> Self {
        let mut curve = Self {
            count: 0,
            ticks: [0; MAX_BREAKPOINTS],
            values: [0.0; MAX_BREAKPOINTS],
        };
        curve.push(subtick, value);
        curve
    }

    /// Adds a breakpoint. ⚠ Subticks must arrive in order; one that does not
    /// is dropped rather than sorted, because sorting is work nobody should be
    /// doing on this side of the seam.
    ///
    /// Answers whether it was taken.
    pub fn push(&mut self, tick: u64, value: f32) -> bool {
        if self.count >= MAX_BREAKPOINTS {
            return false;
        }
        if self.count > 0 && tick < self.ticks[self.count - 1] {
            return false;
        }
        // ⚠ A `NaN` here would multiply a track into silence for the rest of the
        // session. The model refuses one on the way in; this is the second wall,
        // because the cost of being wrong is the whole mix.
        if !value.is_finite() {
            return false;
        }
        self.ticks[self.count] = tick;
        self.values[self.count] = value;
        self.count += 1;
        true
    }

    /// How many breakpoints it holds.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.count
    }

    /// Whether it holds none. ⚠ Only a default-constructed one does.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// ⛔ **The value at one subtick.**
    ///
    /// ⚠ Linear between breakpoints. The curve's *shape* was resolved off the
    /// audio thread — see the module header — so what is left here is joining
    /// points that are already only a few samples apart.
    ///
    /// ⚠ Outside the span it was published for it holds its nearest value
    /// rather than guessing: a block past the end of the last publish is at most
    /// one worker tick stale, and a stale value is better than an invented one.
    #[must_use]
    pub fn at(&self, tick: u64) -> f32 {
        self.at_from(tick, &mut 0)
    }

    /// ⛔ **[`Self::at`], walking on from where the last call stopped.**
    ///
    /// ▶ **What the renderer calls once per frame of a moving fader.** `at`
    /// walks from the first breakpoint every time, so a block of 512 frames
    /// against a busy curve re-walked the same segments 512 times. `cursor` is
    /// the segment the previous call ended in: the caller starts it at zero and
    /// hands it back for each tick that follows, in ascending order.
    ///
    /// ⚠ **The same answer as `at`, bit for bit, whatever `cursor` holds.** A
    /// cursor already past `tick` — a caller that went backwards — is ignored
    /// and the walk starts from the first segment, which is what `at` does.
    pub fn at_from(&self, tick: u64, cursor: &mut usize) -> f32 {
        if self.count == 0 {
            return 1.0;
        }
        if tick <= self.ticks[0] {
            return self.values[0];
        }
        let last = self.count - 1;
        if tick >= self.ticks[last] {
            return self.values[last];
        }

        // ⚠ A forward walk from `cursor`, not a binary search: `MAX_BREAKPOINTS`
        // is 64 and the renderer asks for ascending ticks, so this is one
        // comparison per frame in the ordinary case and never more than 64.
        // ⛔ Starting at the cursor finds the segment starting at zero would:
        // the ticks never descend, so every segment before one that starts at
        // or before `tick` also ends at or before it.
        let mut at = if *cursor < last && self.ticks[*cursor] <= tick {
            *cursor
        } else {
            0
        };
        while at < last && self.ticks[at + 1] <= tick {
            at += 1;
        }
        *cursor = at;
        let (from_tick, to_tick) = (self.ticks[at], self.ticks[at + 1]);
        let span = to_tick.saturating_sub(from_tick);
        if span == 0 {
            // ⚠ Two breakpoints at one tick is a STEP, and the later one wins.
            return self.values[at + 1];
        }
        #[allow(clippy::cast_precision_loss)]
        let across = (tick - from_tick) as f32 / span as f32;
        self.values[at] + (self.values[at + 1] - self.values[at]) * across
    }

    /// ⛔ **Would a plan built with `other` render the same as one built with
    /// this?** — ST1's "did anything change".
    ///
    /// ⚠ Two FLAT curves at one value do, wherever they are anchored: the graph
    /// reads a flat curve's first value for every sample (see the `Gain` arm),
    /// so a lane that is not moving must not rebuild the plan fifty times a
    /// second merely because the playhead moved its anchor. Anything else is
    /// compared exactly — a moving lane is re-anchored every pass, and it does
    /// need the new one.
    #[must_use]
    pub fn sounds_like(&self, other: &Self) -> bool {
        if self.is_flat() && other.is_flat() && !self.is_empty() && !other.is_empty() {
            return self.values[0].to_bits() == other.values[0].to_bits();
        }
        self == other
    }

    /// Whether the value ever changes across the span.
    ///
    /// ⚠ What lets the renderer take the cheap path: a parameter that is not
    /// moving is a multiply by a constant, which is what every unautomated track
    /// in the session is.
    #[must_use]
    pub fn is_flat(&self) -> bool {
        if self.count <= 1 {
            return true;
        }
        let first = self.values[0];
        self.values[..self.count]
            .iter()
            .all(|value| (value - first).abs() < f32::EPSILON)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ **The cursor is an optimisation, not a second answer.** Every tick
    /// across and around a curve with a step, a flat and slopes reads the same
    /// bits through `at_from` as through `at` — ascending, which is what the
    /// renderer does, and after a jump backwards, which it must survive.
    #[test]
    fn walking_on_from_a_cursor_answers_exactly_what_at_does() {
        let mut curve = Curve::starting_at(1_000, 0.25);
        for (tick, value) in [
            (1_000, 0.5),
            (1_300, 0.75),
            (1_300, 0.1),
            (2_000, 0.1),
            (2_777, 0.9),
            (4_000, 0.0),
        ] {
            assert!(curve.push(tick, value));
        }

        let mut cursor = 0;
        for tick in (0..5_000).step_by(7) {
            assert_eq!(
                curve.at_from(tick, &mut cursor).to_bits(),
                curve.at(tick).to_bits(),
                "tick {tick}"
            );
        }
        // ⚠ A cursor left at the end of the curve, then asked about the start.
        for tick in [1_001, 1_299, 1_300, 2_500] {
            assert_eq!(
                curve.at_from(tick, &mut cursor).to_bits(),
                curve.at(tick).to_bits(),
                "tick {tick} after a jump back"
            );
        }
    }

    /// ⛔⛔ ST1 / SP24 — **"did anything change" is what stops a plan being
    /// rebuilt fifty times a second.** A lane that is not moving is re-anchored
    /// at the playhead on every worker pass; judged by `==`, every pass was a
    /// change and every change was a new plan.
    #[test]
    fn a_flat_lane_re_anchored_at_a_new_playhead_sounds_the_same() {
        let here = Curve::starting_at(1_000, 0.5);
        let later = Curve::starting_at(9_000, 0.5);
        assert_ne!(here, later, "the two anchors are meant to differ");
        assert!(
            here.sounds_like(&later),
            "an unmoving lane read as a change because the playhead moved"
        );
    }

    #[test]
    fn a_flat_lane_at_another_value_is_a_change() {
        assert!(!Curve::starting_at(0, 0.5).sounds_like(&Curve::starting_at(0, 0.25)));
    }

    #[test]
    fn a_moving_lane_re_anchored_is_a_change() {
        // ⚠ A ramp re-published for the next span has new breakpoints, and the
        // plan needs them — a moving fader that did not republish would hold.
        let mut first = Curve::starting_at(0, 1.0);
        assert!(first.push(1_000, 0.5));
        let mut next = Curve::starting_at(500, 0.75);
        assert!(next.push(1_500, 0.25));
        assert!(
            !first.sounds_like(&next),
            "a moving lane stopped being republished"
        );
        assert!(
            first.sounds_like(&first),
            "a curve is not the same as itself"
        );
    }
}
