//! Mix and Tracking (PRD FR-042, FR-004; roadmap TASK-048): what each mode
//! costs in latency and what it buys.
//!
//! ⛔ **Mix** reports a fixed latency (≤ 1024 frames at 48 kHz) so the host can
//! line the tuned vocal up with the beat: long enough that every grain of the
//! shifter is cut around the pitch mark nearest where it is laid down, and that
//! the pitch read for each moment is read from audio on both sides of it.
//! **Tracking** — a singer hearing themself through the chain — reports a few
//! milliseconds (the whole plugin stays ≤ 288 frames at 48 kHz) and pays for
//! it with grains cut from marks a period or two back, the newest it has
//! heard, and a pitch read from audio on one side only.

/// How Tune trades latency for quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// The fixed, reported latency: best quality, for mixing.
    #[default]
    Mix,
    /// A few milliseconds: for recording through the chain.
    Tracking,
}

/// Mix's latency, in seconds: 21 ms (1,008 frames at 48 kHz).
const MIX_LATENCY: f32 = 0.021;
/// Tracking's: 4 ms (192 frames at 48 kHz) — with the Limiter's 1.5 ms of
/// look-ahead, the whole Joint stays under 288 frames.
const TRACKING_LATENCY: f32 = 0.004;

/// How often the pitch is read, in seconds.
const MIX_HOP: f32 = 0.006;
const TRACKING_HOP: f32 = 0.004;

impl Mode {
    /// The frames of latency this mode reports at `sample_rate`.
    pub fn latency(self, sample_rate: f32) -> usize {
        let seconds = match self {
            Self::Mix => MIX_LATENCY,
            Self::Tracking => TRACKING_LATENCY,
        };
        (seconds * sample_rate).round() as usize
    }

    /// Frames between two pitch readings at `sample_rate`.
    pub fn hop(self, sample_rate: f32) -> usize {
        let seconds = match self {
            Self::Mix => MIX_HOP,
            Self::Tracking => TRACKING_HOP,
        };
        ((seconds * sample_rate).round() as usize).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ FR-042's bounds at 48 kHz: Mix ≤ 1024 frames, and Tracking leaves room
    /// for the Limiter's look-ahead (79 frames) under the Joint's 288.
    #[test]
    fn each_mode_keeps_its_bound() {
        assert_eq!(Mode::Mix.latency(48_000.0), 1_008);
        assert!(Mode::Mix.latency(48_000.0) <= 1_024);
        assert_eq!(Mode::Tracking.latency(48_000.0), 192);
        assert!(Mode::Tracking.latency(48_000.0) + 79 <= 288);
    }
}
