//! ⛔⛔ **One round-robin cycle per device, stepped once per onset instant.**
//!
//! ▶ A round robin plays a note's alternate takes in turn, so a repeated note is never one sound
//! repeated. Wavelyne Drums, the Multisampler and the wavetable synth's Multisample (*Cycle*) kept
//! **a cycle per note or per zone**, each one's position moving only when that note played.
//! ⛔ That is what Fable Sounds' US 8,404,958 B2 claims (claim 1: a position stored for each note's
//! cycle, each updated when its own note is played, independently of the others; in force to
//! 2028-01-17), so it reads on per-note cycles. Changed 2026-12-07 by the owner's rule (*a live
//! patent that plainly reads is changed*): `docs/legal/decisions-2026-12-07.md` § 1.
//!
//! ▶ **What stands instead** is a sampler's long-standing group round robin: **one counter for the
//! whole device**, which every note reads (`take = turn mod its own count`). Nothing is stored per
//! note, and no note's step is its own: every start moves the one counter on.
//!
//! ⚠ **One step per instant, not per note**, so a chord is one step: every note that starts at
//! the same instant shares it, and the next chord is the next alternate of each — a repeated
//! chord walks its takes exactly as a repeated note does. A note struck twice at one instant
//! takes a new step for its second strike, so the two never double one take. The device says
//! when time has moved on ([`SharedRobin::close`]); until it does, starts are one instant.
//!
//! What changes against the per-note cycles: only notes that interleave (C, D, C, D …) see the
//! shared counter step between their own hits — measured in `decisions-2026-12-07.md` § 1.

/// ⛔ The device's one round-robin counter. See the module.
#[derive(Clone, Debug, Default)]
pub struct SharedRobin {
    /// The current step.
    turn: u64,
    /// Whether any note has started since the last reset (the first start is step 0).
    started: bool,
    /// Whether the current instant is still open: more starts now share its step.
    open: bool,
    /// The notes already started at the current instant, a bit each.
    notes: [u64; 2],
}

impl SharedRobin {
    /// ⛔ **A note starts: its step.** A start after [`Self::close`], or a note already started at
    /// this instant, moves the counter on; any other start shares the instant's step.
    pub fn turn(&mut self, note: u8) -> u64 {
        let bit = usize::from(note) % 128;
        let (word, mask) = (bit / 64, 1_u64 << (bit % 64));
        let repeated = self.notes[word] & mask != 0;
        if !self.open || repeated {
            if self.started {
                self.turn = self.turn.wrapping_add(1);
            }
            self.started = true;
            self.open = true;
            self.notes = [0; 2];
        }
        self.notes[word] |= mask;
        self.turn
    }

    /// ⛔ Time has moved on: the next start is a new instant.
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Back to the first step, as when the device is reset.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repeated_note_walks_one_step_a_hit() {
        let mut robin = SharedRobin::default();
        let turns: Vec<u64> = (0..4)
            .map(|_| {
                let t = robin.turn(60);
                robin.close();
                t
            })
            .collect();
        assert_eq!(turns, [0, 1, 2, 3]);
    }

    #[test]
    fn a_chord_is_one_step_and_the_next_chord_the_next() {
        let mut robin = SharedRobin::default();
        let first: Vec<u64> = [60, 64, 67].iter().map(|&n| robin.turn(n)).collect();
        robin.close();
        let second: Vec<u64> = [60, 64, 67].iter().map(|&n| robin.turn(n)).collect();
        assert_eq!(first, [0, 0, 0]);
        assert_eq!(second, [1, 1, 1]);
    }

    #[test]
    fn a_note_struck_twice_at_one_instant_takes_a_new_step() {
        let mut robin = SharedRobin::default();
        assert_eq!(robin.turn(38), 0);
        assert_eq!(
            robin.turn(38),
            1,
            "the second strike doubled the first's take"
        );
    }

    #[test]
    fn no_note_keeps_a_position_of_its_own() {
        // ⛔ The point of the change: another note's start moves this note's next step on.
        // A per-note cycle would give 60's second hit step 1; the shared one gives it 2.
        let mut robin = SharedRobin::default();
        assert_eq!(robin.turn(60), 0);
        robin.close();
        assert_eq!(robin.turn(62), 1);
        robin.close();
        assert_eq!(robin.turn(60), 2);
    }

    #[test]
    fn a_reset_starts_again_at_step_zero() {
        let mut robin = SharedRobin::default();
        robin.turn(60);
        robin.close();
        robin.turn(60);
        robin.reset();
        assert_eq!(robin.turn(60), 0);
    }

    /// The share of a note's hits that repeat its previous take, over `bars` repeats of `bar`
    /// (each entry the notes that start together), with `takes` takes.
    fn repeats(bar: &[&[u8]], bars: usize, takes: u64) -> f64 {
        let mut robin = SharedRobin::default();
        let mut last = [None; 128];
        let (mut same, mut hits) = (0_u32, 0_u32);
        for _ in 0..bars {
            for onset in bar {
                for &note in *onset {
                    let take = robin.turn(note) % takes;
                    if let Some(before) = last[usize::from(note)] {
                        hits += 1;
                        same += u32::from(before == take);
                    }
                    last[usize::from(note)] = Some(take);
                }
                robin.close();
            }
        }
        f64::from(same) / f64::from(hits.max(1))
    }

    #[test]
    fn the_shared_cycle_measured() {
        // ⛔ **The change's cost, measured and pinned** (`docs/legal/decisions-2026-12-07.md` § 1;
        // the owner's rule: a workaround says how close it comes in numbers). Per-note cycles never
        // repeated a take (0 %). The shared cycle repeats only where a note's hits fall a multiple
        // of the take count apart: so with two takes (the kits' own), a groove's kick and snare.
        const H: u8 = 42;
        const K: u8 = 36;
        const S: u8 = 38;
        let eighths: [&[u8]; 8] = [&[H, K], &[H], &[H, S], &[H], &[H, K], &[H], &[H, S], &[H]];
        let sixteenths: [&[u8]; 16] = [
            &[H, K],
            &[H],
            &[H],
            &[H],
            &[H, S],
            &[H],
            &[H],
            &[H, K],
            &[H, K],
            &[H],
            &[H],
            &[H],
            &[H, S],
            &[H],
            &[H],
            &[H],
        ];
        let floor: [&[u8]; 4] = [&[K], &[K], &[K], &[K]];
        let roll: [&[u8]; 8] = [&[S]; 8];
        let chords: [&[u8]; 4] = [&[60, 64, 67]; 4];
        let alternating: [&[u8]; 2] = [&[60], &[62]];
        let near = |got: f64, want: f64| (got - want).abs() < 0.005;
        // Two takes.
        assert!(
            near(repeats(&eighths, 16, 2), 0.328),
            "{}",
            repeats(&eighths, 16, 2)
        );
        assert!(
            near(repeats(&sixteenths, 16, 2), 0.138),
            "{}",
            repeats(&sixteenths, 16, 2)
        );
        assert!(near(repeats(&floor, 16, 2), 0.0));
        assert!(near(repeats(&roll, 16, 2), 0.0));
        assert!(near(repeats(&chords, 16, 2), 0.0));
        assert!(near(repeats(&alternating, 16, 2), 1.0));
        // Three takes: every groove here walks its takes with no repeat.
        for bar in [
            &eighths[..],
            &sixteenths[..],
            &floor[..],
            &roll[..],
            &chords[..],
            &alternating[..],
        ] {
            assert!(near(repeats(bar, 16, 3), 0.0));
        }
        // Eight takes (the Multisampler's most).
        assert!(near(repeats(&eighths, 16, 8), 0.0));
        assert!(near(repeats(&alternating, 16, 8), 0.0));
    }
}
