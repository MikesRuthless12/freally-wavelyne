//! ⛔⛔ **WAVELYNE STUTTER'S FACE SIDE** — TASK-654 (Phase M13's faces).
//!
//! The step lanes play the device's own block ([`StutterState`]): twelve patterns, each lane's
//! blocks as two bit masks (the steps covered, the steps a block starts on), the lanes' order,
//! their mixers and the per-step locks. Without a face nothing paints a block, and the nineteen
//! lanes stay silent. This is what the face needs of it:
//!
//! - [`grid`]: the bank read as the device reads it — one it cannot read is the defaults, never
//!   half of one;
//! - [`edit`]: one of the editor's moves on the block, answered as the new block — a step
//!   toggled (a one-step block painted, or the block under it erased), a lane filled or cleared,
//!   a pattern cleared, copied, randomised or mutated. Each move is a pure function of the block,
//!   so the same block and the same move give the same answer, and a random move draws from a
//!   seed the block itself holds (the pattern's own seed), never from a clock;
//! - [`reading`]: where each of the device's live readings sits.
//!
//! ⚠ Off the audio thread, all of it: the app runs it under the session's hold and writes the
//! block as one undo step, and the rack hands the new block to the device (`load_state`).

use super::{block_at, StutterState, LANES, MAX_STEPS, PATTERNS};

/// How many lanes a pattern has.
pub const LANE_COUNT: usize = LANES;
/// The most steps a pattern has.
pub const STEP_COUNT: usize = MAX_STEPS;
/// How many patterns the bank holds.
pub const PATTERN_COUNT: usize = PATTERNS;

/// ⛔ **Where each of Wavelyne Stutter's live readings sits** (`StockDevice::readings`).
pub mod reading {
    /// The step the playhead is on, `0 ..` (meaningful while [`PLACED`] is 1).
    pub const STEP: usize = 0;
    /// How many lanes played a block in the last block.
    pub const LANES_PLAYING: usize = 1;
    /// The pattern playing, `0 .. 12` — a MIDI note's choice, or the Pattern Slot's.
    pub const PATTERN: usize = 2;
    /// 1 while the pattern is placed on the clock (the transport rolling, a note held or latched,
    /// or free), else 0 — so a stopped pattern is told from one on its first step.
    pub const PLACED: usize = 3;
}

/// ⛔ **The bank as the face draws it**: each pattern's lanes as two masks, and the lanes' order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    /// The steps each lane covers, per pattern (bit `n` is step `n`).
    pub on: [[u32; LANES]; PATTERNS],
    /// The steps each lane's blocks start on, per pattern.
    pub start: [[u32; LANES]; PATTERNS],
    /// The lanes' processing order, a permutation of `0 .. 19`.
    pub order: [u8; LANES],
}

/// ⛔ **One of the editor's moves.** Every index past its range is no move at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    /// A one-step block painted on an empty step, or the block under a covered one erased.
    Toggle {
        /// Which pattern, `0 .. 12`.
        pattern: usize,
        /// Which lane, `0 .. 19`.
        lane: usize,
        /// Which step, `0 .. 32`.
        step: usize,
    },
    /// One lane of a pattern emptied.
    Clear {
        /// Which pattern.
        pattern: usize,
        /// Which lane.
        lane: usize,
    },
    /// One lane filled with one-step blocks every `every` steps (1, 2, 4 or 8).
    Fill {
        /// Which pattern.
        pattern: usize,
        /// Which lane.
        lane: usize,
        /// How far apart.
        every: usize,
    },
    /// Every lane of a pattern emptied.
    ClearPattern {
        /// Which pattern.
        pattern: usize,
    },
    /// A pattern copied over another, its locks with it.
    Copy {
        /// The pattern copied.
        from: usize,
        /// The pattern it lands on.
        to: usize,
    },
    /// A pattern drawn again at random: `strength` lanes (1 to 3) given blocks.
    Randomise {
        /// Which pattern.
        pattern: usize,
        /// How many lanes at once, 1 to 3.
        strength: usize,
    },
    /// A pattern's blocks each nudged a step either way, or left.
    Mutate {
        /// Which pattern.
        pattern: usize,
    },
}

/// The block `state` holds, as the device reads it: one it cannot read is the defaults.
fn read(state: &[u8]) -> StutterState {
    StutterState::decode(state).unwrap_or_default()
}

/// ⛔ **The bank `state` holds, as the face draws it.**
#[must_use]
pub fn grid(state: &[u8]) -> Grid {
    let held = read(state);
    let mut out = Grid {
        on: [[0; LANES]; PATTERNS],
        start: [[0; LANES]; PATTERNS],
        order: held.order,
    };
    for (pattern, (on, start)) in held
        .patterns
        .iter()
        .zip(out.on.iter_mut().zip(out.start.iter_mut()))
    {
        *on = pattern.on;
        *start = pattern.start;
    }
    out
}

/// ⛔ **Whether two blocks hold the same bank** — each read as the device reads it and written out
/// again, so an empty block and the defaults written out are the same (a mixer's numbers are kept
/// as `f32`, so the defaults read back a unit in the last place away), and a move that changed
/// nothing is told apart from one that did (the app writes no undo step for it).
#[must_use]
pub fn same(a: &[u8], b: &[u8]) -> bool {
    read(a).encode() == read(b).encode()
}

/// ⚠ A seed of its own for each random move, drawn from the pattern's seed and its blocks: the
/// same block and the same move give the same answer, and the next press another.
fn next_seed(state: &StutterState, pattern: usize, salt: u64) -> u64 {
    let it = &state.patterns[pattern];
    let mut mixed = u64::from(it.seed) ^ salt;
    for (on, start) in it.on.iter().zip(&it.start) {
        mixed = mixed.rotate_left(7) ^ ((u64::from(*on) << 32) | u64::from(*start));
    }
    // ⚠ SplitMix64's finaliser, so neighbouring seeds land far apart.
    mixed = mixed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^ (mixed >> 31)
}

/// ⛔ The block under `step` on `lane` of `pattern` taken away (its covered steps and its start).
fn erase(state: &mut StutterState, pattern: usize, lane: usize, step: usize) {
    let it = &mut state.patterns[pattern];
    let Some((first, length)) = block_at(it.on[lane], it.start[lane], step, MAX_STEPS) else {
        return;
    };
    for at in first..first + length {
        it.on[lane] &= !(1 << at);
        it.start[lane] &= !(1 << at);
    }
}

/// ⛔⛔ **One of the editor's moves on `state`, answered as the new block** — the whole of it,
/// written as one undo step by the app. ⚠ A move whose indices are out of range answers the block
/// unchanged (read as the device reads it).
#[must_use]
pub fn edit(state: &[u8], edit: Edit) -> Vec<u8> {
    let mut held = read(state);
    match edit {
        Edit::Toggle {
            pattern,
            lane,
            step,
        } if pattern < PATTERNS && lane < LANES && step < MAX_STEPS => {
            if held.patterns[pattern].on[lane] & (1 << step) == 0 {
                held.paint(pattern, lane, step, 1);
            } else {
                erase(&mut held, pattern, lane, step);
            }
        }
        Edit::Clear { pattern, lane } => held.clear(pattern, lane),
        Edit::Fill {
            pattern,
            lane,
            every,
        } if pattern < PATTERNS && lane < LANES => held.fill(pattern, lane, every),
        Edit::ClearPattern { pattern } if pattern < PATTERNS => {
            for lane in 0..LANES {
                held.clear(pattern, lane);
            }
        }
        Edit::Copy { from, to } => held.copy(from, to),
        Edit::Randomise { pattern, strength } if pattern < PATTERNS => {
            let seed = next_seed(&held, pattern, 0x5241_4E44);
            held.randomise(pattern, seed, strength, &[1; LANES]);
        }
        Edit::Mutate { pattern } if pattern < PATTERNS => {
            let seed = next_seed(&held, pattern, 0x4D55_5441);
            held.mutate(pattern, seed);
        }
        _ => {}
    }
    held.encode()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bank's block with `edits` made in turn on an empty one.
    fn after(edits: &[Edit]) -> Vec<u8> {
        edits
            .iter()
            .fold(StutterState::default().encode(), |state, each| {
                edit(&state, *each)
            })
    }

    /// ⛔ An empty or unreadable block is the defaults, as the device plays it: nothing painted,
    /// the lanes in their own order.
    #[test]
    fn a_block_it_cannot_read_is_the_defaults() {
        for state in [Vec::new(), b"nonsense".to_vec()] {
            let read = grid(&state);
            assert!(read.on.iter().flatten().all(|mask| *mask == 0));
            assert!(read.start.iter().flatten().all(|mask| *mask == 0));
            let order: Vec<u8> = (0..19).collect();
            assert_eq!(read.order.to_vec(), order);
        }
    }

    /// ⛔ A toggle on an empty step paints a one-step block there; on a covered step it takes the
    /// whole block under it away, and leaves its neighbours.
    #[test]
    fn a_toggle_paints_a_step_and_erases_the_block_under_it() {
        let painted = after(&[Edit::Toggle {
            pattern: 2,
            lane: 5,
            step: 3,
        }]);
        let read = grid(&painted);
        assert_eq!(read.on[2][5], 1 << 3);
        assert_eq!(read.start[2][5], 1 << 3);
        assert_eq!(read.on[0][5], 0, "another pattern untouched");

        // A four-step block from step 4, and a one-step block on step 8 beside it.
        let mut state = StutterState::default();
        state.paint(0, 0, 4, 4);
        state.paint(0, 0, 8, 1);
        let erased = edit(
            &state.encode(),
            Edit::Toggle {
                pattern: 0,
                lane: 0,
                step: 6,
            },
        );
        let read = grid(&erased);
        assert_eq!(read.on[0][0], 1 << 8, "the block 4-7 gone, step 8 kept");
        assert_eq!(read.start[0][0], 1 << 8);
    }

    /// ⛔ Fill, clear, clear a pattern and copy do what they say, and an index out of range is no
    /// move at all.
    #[test]
    fn fill_clear_and_copy_and_nothing_out_of_range() {
        let filled = after(&[Edit::Fill {
            pattern: 1,
            lane: 2,
            every: 4,
        }]);
        assert_eq!(grid(&filled).on[1][2], 0x1111_1111);
        let copied = edit(&filled, Edit::Copy { from: 1, to: 7 });
        assert_eq!(grid(&copied).on[7][2], 0x1111_1111);
        let cleared = edit(
            &copied,
            Edit::Clear {
                pattern: 1,
                lane: 2,
            },
        );
        assert_eq!(grid(&cleared).on[1][2], 0);
        assert_eq!(grid(&cleared).on[7][2], 0x1111_1111, "the copy stays");
        let emptied = edit(&copied, Edit::ClearPattern { pattern: 7 });
        assert!(grid(&emptied).on[7].iter().all(|mask| *mask == 0));
        for out_of_range in [
            Edit::Toggle {
                pattern: 12,
                lane: 0,
                step: 0,
            },
            Edit::Toggle {
                pattern: 0,
                lane: 19,
                step: 0,
            },
            Edit::Toggle {
                pattern: 0,
                lane: 0,
                step: 32,
            },
            Edit::Fill {
                pattern: 0,
                lane: 19,
                every: 1,
            },
            Edit::ClearPattern { pattern: 12 },
            Edit::Copy { from: 1, to: 12 },
            Edit::Randomise {
                pattern: 12,
                strength: 1,
            },
            Edit::Mutate { pattern: 12 },
        ] {
            assert_eq!(
                grid(&edit(&filled, out_of_range)),
                grid(&filled),
                "{out_of_range:?}"
            );
        }
    }

    /// ⛔⛔ A random move is the block's own: the same block and the same move give the same
    /// answer, a second press gives another, and it paints at most `strength` lanes.
    #[test]
    fn a_random_move_repeats_from_the_same_block_and_moves_on_the_next_press() {
        let randomise = Edit::Randomise {
            pattern: 0,
            strength: 2,
        };
        let empty = StutterState::default().encode();
        let once = edit(&empty, randomise);
        assert_eq!(
            once,
            edit(&empty, randomise),
            "the same block, the same answer"
        );
        let twice = edit(&once, randomise);
        assert_ne!(
            grid(&once).on[0],
            grid(&twice).on[0],
            "the next press moves on"
        );
        let lanes = grid(&once).on[0].iter().filter(|mask| **mask != 0).count();
        assert!((1..=2).contains(&lanes), "{lanes} lanes painted");

        let mutate = Edit::Mutate { pattern: 0 };
        assert_eq!(edit(&once, mutate), edit(&once, mutate));
        // ⚠ A mutate keeps every block's length: the steps covered are as many as before.
        let ones = |state: &[u8]| -> u32 { grid(state).on[0].iter().map(|m| m.count_ones()).sum() };
        assert_eq!(ones(&edit(&once, mutate)), ones(&once));
    }

    /// ⛔ An empty block and the defaults written out are the same bank; a painted step is not.
    #[test]
    fn the_same_bank_is_told_from_another() {
        let empty = StutterState::default().encode();
        assert!(same(&[], &empty));
        let painted = after(&[Edit::Toggle {
            pattern: 0,
            lane: 0,
            step: 0,
        }]);
        assert!(!same(&empty, &painted));
        assert!(same(
            &edit(
                &[],
                Edit::Clear {
                    pattern: 0,
                    lane: 4
                }
            ),
            &[]
        ));
    }

    /// ⛔ The device reads what the face writes: a painted block plays on its step.
    #[test]
    fn the_device_reads_the_block_the_face_writes() {
        let state = after(&[Edit::Toggle {
            pattern: 0,
            lane: 18,
            step: 0,
        }]);
        assert!(StutterState::decode(&state).is_some());
        assert_eq!(
            block_at(grid(&state).on[0][18], grid(&state).start[0][18], 0, 16),
            Some((0, 1))
        );
    }
}
