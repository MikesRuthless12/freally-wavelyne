//! ⛔⛔ **THE ALARM PATTERN'S CLOCK** — TASK-461 (Freally Klaxon's plan, its FR-013): 16 to 32
//! steps at 1/4 to 1/32T, swung, and on the host's transport.
//!
//! ▶ **Where a step is, from the beat alone.** The pattern does not count steps as they go by: it
//! answers, for any beat, which step that beat is in and how far in — so a loop that jumps back,
//! a playhead dropped mid-bar and a render started at bar 40 all land on the step the transport
//! says, to the sample. While the transport is stopped the siren keeps its own beat, from the key.
//!
//! ⚠ **Swing moves every second step late** by its share of a step: 33 % is a triplet feel (the
//! pair split two to one), 75 % the most.

/// The Pattern Rate selector's labels.
pub(crate) const PATTERN_RATES: [&str; 7] =
    ["1/4", "1/8", "1/8T", "1/16", "1/16T", "1/32", "1/32T"];
/// Each Pattern Rate's step, in beats.
pub(crate) const PATTERN_BEATS: [f64; 7] =
    [1.0, 0.5, 1.0 / 3.0, 0.25, 1.0 / 6.0, 0.125, 1.0 / 12.0];
/// The Mod Seq Rate selector's labels.
pub(crate) const MOD_SEQ_RATES: [&str; 6] = ["1/32", "1/16", "1/8", "1/4", "1/2", "1 bar"];
/// Each Mod Seq Rate's step, in beats.
pub(crate) const MOD_SEQ_BEATS: [f64; 6] = [0.125, 0.25, 0.5, 1.0, 2.0, 4.0];
/// The LFO's Sync selector: `Free`, then a cycle of so many beats.
pub(crate) const LFO_SYNCS: [&str; 8] = [
    "Free", "1/16", "1/8", "1/4", "1/2", "1 bar", "2 bars", "4 bars",
];
/// Each Sync's cycle, in beats (index 0, Free, is never read).
pub(crate) const LFO_SYNC_BEATS: [f64; 8] = [0.0, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0];

/// ⛔ How much of its step a gated step sounds before it lets go — unless it is tied on.
pub(crate) const GATE_SHARE: f64 = 0.6;

/// ⚠ **A beat read a billionth late** — a fortieth of a sample at 120 BPM — so a boundary the
/// arithmetic lands a hair short of (`0.249 999…` for a quarter) is still struck on its own frame.
const EARLY: f64 = 1e-9;

/// ⛔ **Which step `beats` falls in** (counted from the transport's zero, so it can be negative
/// before it), and how far into it, `0.0 .. 1.0` — for steps of `step_beats`, swung by `swing`
/// (`0.0 ..= 0.75`).
#[must_use]
pub(crate) fn place(beats: f64, step_beats: f64, swing: f64) -> (i64, f64) {
    let beats = beats + EARLY;
    let step = step_beats.max(1e-6);
    let swing = swing.clamp(0.0, 0.75);
    let pair = 2.0 * step;
    let pairs = (beats / pair).floor();
    let into = beats - pairs * pair;
    let first = step * (1.0 + swing);
    #[allow(clippy::cast_possible_truncation)]
    let base = pairs as i64 * 2;
    if into < first {
        (base, (into / first).clamp(0.0, 1.0))
    } else {
        let second = (pair - first).max(1e-9);
        (base + 1, ((into - first) / second).clamp(0.0, 1.0))
    }
}

/// ⛔ **The step a global index plays**, among `steps` (`16 ..= 32`) — `rem_euclid`, so a step
/// before the transport's zero still lands on the pattern.
#[must_use]
pub(crate) fn step_of(index: i64, steps: usize) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = index.rem_euclid(i64::try_from(steps.max(1)).unwrap_or(1)) as usize;
    at
}

/// ⛔ **The sequencer's step at `beats`**, of [`super::state::MOD_STEPS`].
#[must_use]
pub(crate) fn mod_step(beats: f64, step_beats: f64) -> usize {
    #[allow(clippy::cast_possible_truncation)]
    let index = ((beats + EARLY) / step_beats.max(1e-6)).floor() as i64;
    step_of(index, super::state::MOD_STEPS)
}

/// ⛔ **A synced LFO at `beats`**: its phase in its cycle and which cycle it is.
#[must_use]
pub(crate) fn synced(beats: f64, cycle_beats: f64) -> (f64, u64) {
    let turns = (beats + EARLY) / cycle_beats.max(1e-6);
    let whole = turns.floor();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let cycle = whole.max(0.0) as u64;
    (turns - whole, cycle)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ Straight sixteenths: step `n` starts on beat `n/4` exactly, and its fraction runs to one.
    #[test]
    fn straight_steps_start_on_their_beats() {
        for n in 0..64_i64 {
            #[allow(clippy::cast_precision_loss)]
            let beat = n as f64 * 0.25;
            let (index, into) = place(beat, 0.25, 0.0);
            assert_eq!(index, n, "step {n}");
            assert!(into < 1e-6, "step {n} began {into} in");
            let (index, into) = place(beat + 0.125, 0.25, 0.0);
            assert_eq!(index, n);
            assert!((into - 0.5).abs() < 1e-6);
        }
    }

    /// ⛔ A third of swing is a triplet feel: the off-beat lands two thirds of the pair in.
    #[test]
    fn a_third_of_swing_is_a_triplet_feel() {
        let step = 0.5;
        let late = step * (1.0 + 1.0 / 3.0);
        let (index, into) = place(late, step, 1.0 / 3.0);
        assert_eq!(index, 1);
        assert!(into < 1e-6);
        let (index, _) = place(late - 1e-6, step, 1.0 / 3.0);
        assert_eq!(index, 0, "the off-beat came early");
        assert!(((late / (2.0 * step)) - 2.0 / 3.0).abs() < 1e-12);
    }

    /// ⛔ Before the transport's zero, and past the pattern's end, a step still lands on the
    /// pattern; sixteen to thirty-two steps wrap where they should.
    #[test]
    fn steps_wrap_onto_the_pattern() {
        assert_eq!(step_of(-1, 16), 15);
        assert_eq!(step_of(16, 16), 0);
        assert_eq!(step_of(31, 32), 31);
        assert_eq!(step_of(32, 32), 0);
        assert_eq!(place(-0.1, 0.25, 0.0).0, -1);
    }

    /// ⛔ The sequencer and a synced LFO read the same beat the same way.
    #[test]
    fn the_sequencer_and_a_synced_lfo_follow_the_beat() {
        assert_eq!(mod_step(0.0, 0.25), 0);
        assert_eq!(mod_step(3.99, 0.25), 15);
        assert_eq!(mod_step(4.0, 0.25), 0);
        let (phase, cycle) = synced(5.0, 4.0);
        assert!((phase - 0.25).abs() < 1e-8);
        assert_eq!(cycle, 1);
    }
}
