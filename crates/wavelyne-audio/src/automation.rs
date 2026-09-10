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
/// ⚠ `Copy` and fixed-size on purpose — see the module header. It is ~520 bytes,
/// which is the price of never touching an allocator in the callback.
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

        // ⚠ A forward walk, not a binary search: `MAX_BREAKPOINTS` is 64 and
        // the caller asks for ascending ticks, so this is one comparison per
        // sample in the ordinary case and never more than 64.
        let mut at = 0;
        while at < last && self.ticks[at + 1] <= tick {
            at += 1;
        }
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
