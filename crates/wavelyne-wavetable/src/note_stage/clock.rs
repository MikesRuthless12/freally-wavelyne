//! ⛔⛔ **The note stage's beat clock — locked to the transport, exact between anchors**
//! (TASK-670's Verify: sample-accurate against the transport, at tempo changes too).
//!
//! ▶ The rule `wavelyne_dsp::devices::note`'s step clock keeps (CRD17), kept here for the synth's
//! own stage (this crate cannot reach that one): the host hands the playhead in whole ticks of
//! the project's 960 to a beat, truncated — up to 25 frames early at 120 BPM — so reading it each
//! block would move every step by a different amount at 480 frames than at 441. The clock takes an
//! **anchor** (a frame and the beat it sits on) and counts frames from it, so a step lands on the
//! same sample whatever the block size. It re-anchors:
//!
//! - **at a tempo change** — at its own position, the rate changing from there (so the steps
//!   after it fall where the new tempo puts them, to the sample);
//! - **when the transport starts, or jumps** (a locate, a loop's wrap) — a playhead that moved
//!   and disagrees by more than [`RESYNC_BEATS`]; truncation alone is under one tick;
//! - never while a playhead stands still with frames passing (a host not advancing it: a preview,
//!   a test) — the clock free-runs, as it does with the transport stopped, so a producer playing
//!   into a stopped song still gets a pattern.
//!
//! A re-anchor that moves the position answers the distance ([`Clock::begin`]), so whatever the
//! stage has scheduled in beats moves with the song.

use crate::event::Transport;

/// ⛔ How far the host's playhead may disagree before it is a jump: two of the project's
/// 960-a-beat ticks.
pub const RESYNC_BEATS: f64 = 2.0 / 960.0;

/// ⛔ **The clock.**
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    /// Frames the stage has processed.
    now: u64,
    /// The beat the anchor frame sits on.
    anchor_beat: f64,
    /// The frame the anchor was taken at.
    anchor_frame: u64,
    /// Frames a beat since the anchor.
    per_beat: f64,
    /// Whether there is an anchor.
    anchored: bool,
    /// Whether the transport rolled last block.
    was_rolling: bool,
    /// The host's beat last block.
    last_host: f64,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            now: 0,
            anchor_beat: 0.0,
            anchor_frame: 0,
            per_beat: 24_000.0,
            anchored: false,
            was_rolling: false,
            last_host: 0.0,
        }
    }
}

impl Clock {
    /// Forget the anchor: the next block takes a new one.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Take the anchor: the frame now is on `beat`.
    fn anchor(&mut self, beat: f64, per_beat: f64) {
        self.anchor_beat = beat;
        self.anchor_frame = self.now;
        self.per_beat = per_beat.max(1e-9);
        self.anchored = true;
    }

    /// ⛔ **At the top of every block.** Answers how far the position moved, in beats, when it
    /// re-anchored to the host (zero otherwise).
    pub fn begin(&mut self, transport: &Transport) -> f64 {
        let per_beat = transport.sample_rate.max(1.0) * 60.0 / transport.tempo_bpm.max(1.0);
        let host = if transport.beat.is_finite() {
            transport.beat
        } else {
            0.0
        };
        let mut jump = 0.0;
        if self.anchored {
            let here = self.beat_at(0);
            if (per_beat - self.per_beat).abs() > 1e-9 {
                // ⚠ A tempo change keeps the position and changes the rate from here on.
                self.anchor(here, per_beat);
            }
            let moved = (host - self.last_host).abs() > 1e-12;
            if transport.rolling
                && (!self.was_rolling || (moved && (here - host).abs() > RESYNC_BEATS))
            {
                jump = host - here;
                self.anchor(host, per_beat);
            }
        } else {
            self.anchor(if transport.rolling { host } else { 0.0 }, per_beat);
        }
        self.was_rolling = transport.rolling;
        self.last_host = host;
        jump
    }

    /// ⛔ The beat frame `frame` of this block sits on.
    #[must_use]
    pub fn beat_at(&self, frame: u32) -> f64 {
        let since = (self.now + u64::from(frame)).saturating_sub(self.anchor_frame);
        self.anchor_beat + since as f64 / self.per_beat
    }

    /// ⛔ **The first frame of this block at or after `beat`** — signed: a beat already past is
    /// a frame before the block, and reads as one.
    #[must_use]
    pub fn frame_of(&self, beat: f64) -> i64 {
        let offset = ((beat - self.anchor_beat) * self.per_beat - 1e-6).ceil();
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
        let frame = self.anchor_frame as i64 + offset as i64 - self.now as i64;
        frame
    }

    /// Frames a beat now.
    #[must_use]
    pub const fn frames_per_beat(&self) -> f64 {
        self.per_beat
    }

    /// The block is over.
    pub fn end(&mut self, frames: usize) {
        self.now += frames as u64;
    }
}

/// ⛔ **A beat pushed by swing**: on a grid of `grid` beats, every second line moves late by
/// `amount` of a line (`-0.75 ..= 0.75`; negative is early), and the time between moves with it
/// in a straight line — so a step, a clip note and a note's end all swing the same way, and the
/// order of things never changes. ⚠ The parity is the song's grid, not a pattern's.
#[must_use]
pub fn swung(beat: f64, grid: f64, amount: f64) -> f64 {
    if amount == 0.0 || grid <= 0.0 || !beat.is_finite() {
        return beat;
    }
    let amount = amount.clamp(-0.75, 0.75);
    let pair = 2.0 * grid;
    let start = (beat / pair).floor() * pair;
    let within = beat - start;
    let middle = grid * (1.0 + amount);
    let moved = if within < grid {
        within * middle / grid
    } else {
        middle + (within - grid) * (pair - middle) / grid
    };
    start + moved
}

/// ⛔ **The beat that swings to `beat`** — [`swung`] undone, so a moment heard (a key's frame)
/// can be placed on the unswung timeline the patterns are laid on.
#[must_use]
pub fn unswung(beat: f64, grid: f64, amount: f64) -> f64 {
    if amount == 0.0 || grid <= 0.0 || !beat.is_finite() {
        return beat;
    }
    let amount = amount.clamp(-0.75, 0.75);
    let pair = 2.0 * grid;
    let start = (beat / pair).floor() * pair;
    let within = beat - start;
    let middle = grid * (1.0 + amount);
    let back = if within < middle {
        within * grid / middle
    } else {
        grid + (within - middle) * grid / (pair - middle)
    };
    start + back
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unswinging_undoes_the_swing() {
        for amount in [-0.6, -0.1, 0.0, 0.3, 0.75] {
            for step in 0..300 {
                let beat = f64::from(step) * 0.013 - 0.7;
                let there = swung(beat, 0.25, amount);
                assert!(
                    (unswung(there, 0.25, amount) - beat).abs() < 1e-12,
                    "{amount} {beat}"
                );
            }
        }
    }

    fn rolling(beat: f64, tempo: f64) -> Transport {
        Transport {
            sample_rate: 48_000.0,
            tempo_bpm: tempo,
            beat,
            rolling: true,
            seed: 0,
        }
    }

    #[test]
    fn the_clock_counts_frames_through_truncated_playheads_and_follows_a_jump() {
        let mut clock = Clock::default();
        // 120 BPM: 24,000 frames a beat. The host's playhead truncated to ticks.
        let tick = |frames: u64| (frames as f64 / 24_000.0 * 960.0).floor() / 960.0;
        let mut at = 0_u64;
        for block in [441_usize, 480, 512, 37] {
            assert_eq!(clock.begin(&rolling(tick(at), 120.0)), 0.0);
            assert!((clock.beat_at(0) - at as f64 / 24_000.0).abs() < 1e-12);
            clock.end(block);
            at += block as u64;
        }
        // Beat 2 falls on frame 48,000 exactly.
        clock.begin(&rolling(tick(at), 120.0));
        assert_eq!(clock.frame_of(2.0), 48_000 - at as i64);
        clock.end(100);
        // A locate to beat 10: a jump of the difference.
        let here = clock.beat_at(0);
        let jump = clock.begin(&rolling(10.0, 120.0));
        assert!((jump - (10.0 - here)).abs() < 1e-12);
        assert!((clock.beat_at(0) - 10.0).abs() < 1e-12);
    }

    #[test]
    fn a_tempo_change_keeps_the_position_and_changes_the_rate() {
        let mut clock = Clock::default();
        clock.begin(&rolling(0.0, 120.0));
        clock.end(24_000); // one beat
                           // The host now says 60 BPM, at beat one: no jump, and a beat is twice as long.
        assert_eq!(clock.begin(&rolling(1.0, 60.0)), 0.0);
        assert_eq!(clock.frame_of(2.0), 48_000);
        assert!((clock.frames_per_beat() - 48_000.0).abs() < 1e-9);
    }

    #[test]
    fn a_stopped_or_unmoving_host_free_runs() {
        let mut clock = Clock::default();
        let stopped = Transport::default();
        clock.begin(&stopped);
        clock.end(12_000);
        clock.begin(&stopped);
        assert!((clock.beat_at(0) - 0.5).abs() < 1e-12);
        clock.end(12_000);
        // A rolling host that never moves its playhead: free-runs after the first anchor.
        let mut still = Clock::default();
        for _ in 0..4 {
            still.begin(&rolling(3.0, 120.0));
            still.end(24_000);
        }
        assert!((still.beat_at(0) - 7.0).abs() < 1e-12);
    }

    #[test]
    fn swing_moves_every_second_line_and_keeps_the_order() {
        let grid = 0.25;
        assert_eq!(swung(0.0, grid, 0.5), 0.0);
        assert!((swung(0.25, grid, 0.5) - 0.375).abs() < 1e-12);
        assert!((swung(0.5, grid, 0.5) - 0.5).abs() < 1e-12);
        assert!((swung(0.75, grid, -0.5) - 0.625).abs() < 1e-12);
        assert_eq!(swung(0.3, grid, 0.0), 0.3);
        let mut last = f64::NEG_INFINITY;
        for step in 0..400 {
            let beat = f64::from(step) * 0.01 - 1.0;
            let moved = swung(beat, grid, 0.75);
            assert!(moved >= last);
            last = moved;
        }
    }
}
