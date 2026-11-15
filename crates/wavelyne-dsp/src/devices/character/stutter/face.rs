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
//!   a pattern cleared, copied, randomised or mutated, one of a lane's mixer's seven set, a step
//!   locked to a value of one of its lane's controls or let go. Each move is a pure function of
//!   the block, so the same block and the same move give the same answer, and a random move draws
//!   from a seed the block itself holds (the pattern's own seed), never from a clock;
//! - [`MIXER`]: a lane's mixer described as controls, so the face draws its seven as it draws
//!   every knob and switch, read by the DSP's own formatter;
//! - [`reading`]: where each of the device's live readings sits.
//!
//! ⛔ **A lock belongs to its block**: the device reads a lock on the step a block starts on, for
//! the whole block. So a lock is set on the start of the block under the step the face names, a
//! block erased or cleared takes its locks with it (never left to come back under the next block
//! painted there), and a mutate moves each lane's locks with its blocks.
//!
//! ⚠ Off the audio thread, all of it: the app runs it under the session's hold and writes the
//! block as one undo step, and the rack hands the new block to the device (`load_state`).

use crate::device::{ParamSpec, Taper, Unit};

use super::{
    block_at, lane_controls, LaneMixer, StepLock, StutterState, LANES, MAX_LOCKS, MAX_STEPS,
    PATTERNS,
};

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

/// ⛔ Where each of a lane's mixer's seven sits in [`MIXER`] (and in [`Grid::mixers`]).
pub mod mixer {
    /// The filter: Off, Low Pass, High Pass, Band Pass or Notch.
    pub const FILTER: usize = 0;
    /// Its corner, in hertz.
    pub const FREQUENCY: usize = 1;
    /// Its resonance, as a Q.
    pub const RESONANCE: usize = 2;
    /// The lane's dry/wet, percent.
    pub const MIX: usize = 3;
    /// Its pan, percent either way.
    pub const PAN: usize = 4;
    /// Its level, percent (100 is as it plays).
    pub const LEVEL: usize = 5;
    /// Its timing: Even, Triplet, Dotted or Free.
    pub const TIMING: usize = 6;
    /// How many there are.
    pub const COUNT: usize = 7;
}

/// ⛔⛔ **A LANE'S MIXER, DESCRIBED AS CONTROLS** — its filter, its mix, pan and level, and its
/// timing: the seven [`super::LaneMixer`] holds, in [`mixer`]'s order. ▶ The face draws
/// each as it draws every knob and switch (the app makes each a panel control, its readout by the
/// DSP's own formatter), and a move names one of them in these units.
///
/// ⚠ Each range is the one the device's block reader accepts, so a move in range is a block the
/// device plays — never one it refuses whole.
pub const MIXER: [ParamSpec; mixer::COUNT] = [
    ParamSpec::choice(
        "lane_filter",
        "Filter",
        &["Off", "Low Pass", "High Pass", "Band Pass", "Notch"],
        0.0,
    ),
    ParamSpec::new(
        "lane_frequency",
        "Frequency",
        Unit::Hertz,
        20.0,
        20_000.0,
        1_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "lane_q",
        "Resonance",
        Unit::None,
        0.1,
        20.0,
        0.707,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "lane_mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "lane_pan",
        "Pan",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "lane_level",
        "Level",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "lane_timing",
        "Timing",
        &["Even", "Triplet", "Dotted", "Free"],
        0.0,
    ),
];

/// ⛔ **One per-step lock, as the face draws it** — on this pattern's lane, the block starting on
/// `step` holds the lane's control `control` (its `slot`-th) at `value`, in the control's own
/// units. ⚠ `moving` for a lock a preset gave a moving source (a ramp, an envelope, an LFO):
/// `value` is then its first number, and a move from the face makes it a held value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lock {
    /// Which pattern.
    pub pattern: usize,
    /// Which lane.
    pub lane: usize,
    /// The step its block starts on.
    pub step: usize,
    /// Which of the lane's controls, its place in the lane's list.
    pub slot: usize,
    /// That control's index in the device's own order.
    pub control: usize,
    /// Whether a preset gave it a moving source.
    pub moving: bool,
    /// The value it holds, in the control's units.
    pub value: f64,
}

/// ⛔ **The bank as the face draws it**: each pattern's lanes as two masks, the lanes' order,
/// each lane's mixer and the per-step locks the device plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    /// The steps each lane covers, per pattern (bit `n` is step `n`).
    pub on: [[u32; LANES]; PATTERNS],
    /// The steps each lane's blocks start on, per pattern.
    pub start: [[u32; LANES]; PATTERNS],
    /// The lanes' processing order, a permutation of `0 .. 19`.
    pub order: [u8; LANES],
    /// Each lane's mixer, in [`MIXER`]'s units and order.
    pub mixers: [[f64; mixer::COUNT]; LANES],
    /// ⚠ One per step at most, as the device reads them (a later lock on the same step wins),
    /// by pattern, lane and step.
    pub locks: Vec<Lock>,
}

/// ⛔ The control `slot` of `lane`, by its index in the device's own order.
#[must_use]
pub fn lane_control(lane: usize, slot: usize) -> Option<usize> {
    lane_controls(lane).get(slot).copied()
}

/// ⛔ **One of the editor's moves.** Every index past its range is no move at all.
#[derive(Clone, Copy, Debug, PartialEq)]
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
    /// A pattern's blocks each nudged a step either way, or left — each lane's locks with its
    /// blocks.
    Mutate {
        /// Which pattern.
        pattern: usize,
    },
    /// ⛔ One of a lane's mixer's seven set, in [`MIXER`]'s units (clamped to its range).
    Mixer {
        /// Which lane.
        lane: usize,
        /// Which of the seven ([`mixer`]).
        field: usize,
        /// Its new value.
        value: f64,
    },
    /// ⛔ The block under `step` held at `value` of its lane's control `slot` — in the control's
    /// own units — for the whole block, in place of any lock it had. ⚠ No move on a step no block
    /// covers: a lock on nothing plays nothing.
    Lock {
        /// Which pattern.
        pattern: usize,
        /// Which lane.
        lane: usize,
        /// Which step.
        step: usize,
        /// Which of the lane's controls.
        slot: usize,
        /// The value it holds.
        value: f64,
    },
    /// ⛔ The lock on the block under `step` let go.
    Unlock {
        /// Which pattern.
        pattern: usize,
        /// Which lane.
        lane: usize,
        /// Which step.
        step: usize,
    },
}

/// The block `state` holds, as the device reads it: one it cannot read is the defaults.
fn read(state: &[u8]) -> StutterState {
    StutterState::decode(state).unwrap_or_default()
}

/// ⛔ A lane's mixer, in [`MIXER`]'s units.
fn mixer_values(held: &LaneMixer) -> [f64; mixer::COUNT] {
    [
        f64::from(held.filter),
        held.frequency,
        held.q,
        held.mix * 100.0,
        held.pan * 100.0,
        held.volume * 100.0,
        f64::from(held.timing),
    ]
}

/// ⛔ One of a lane's mixer's seven set from [`MIXER`]'s units, clamped to its range.
fn set_mixer(held: &mut LaneMixer, field: usize, value: f64) {
    let Some(spec) = MIXER.get(field) else {
        return;
    };
    let value = spec.clamp(value);
    // ⚠ A choice's clamp is a whole number in its range: 0 ..= 4, 0 ..= 3.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = value as u8;
    match field {
        mixer::FILTER => held.filter = whole,
        mixer::FREQUENCY => held.frequency = value,
        mixer::RESONANCE => held.q = value,
        mixer::MIX => held.mix = value / 100.0,
        mixer::PAN => held.pan = value / 100.0,
        mixer::LEVEL => held.volume = value / 100.0,
        _ => held.timing = whole,
    }
}

/// ⛔ **The bank `state` holds, as the face draws it.**
#[must_use]
pub fn grid(state: &[u8]) -> Grid {
    let held = read(state);
    let mut out = Grid {
        on: [[0; LANES]; PATTERNS],
        start: [[0; LANES]; PATTERNS],
        order: held.order,
        mixers: [[0.0; mixer::COUNT]; LANES],
        locks: Vec::new(),
    };
    for (pattern, (on, start)) in held
        .patterns
        .iter()
        .zip(out.on.iter_mut().zip(out.start.iter_mut()))
    {
        *on = pattern.on;
        *start = pattern.start;
    }
    for (values, mixer) in out.mixers.iter_mut().zip(&held.mixers) {
        *values = mixer_values(mixer);
    }
    let spec = crate::registry::find("stutter");
    for lock in &held.locks {
        let (lane, slot) = (usize::from(lock.lane), usize::from(lock.slot));
        let Some(control) = lane_control(lane, slot) else {
            continue;
        };
        let value = spec
            .and_then(|spec| spec.params.get(control))
            .map_or(lock.a, |param| param.from_travel(lock.a));
        let shown = Lock {
            pattern: usize::from(lock.pattern),
            lane,
            step: usize::from(lock.step),
            slot,
            control,
            moving: lock.source != 0,
            value,
        };
        // ⚠ The device reads the last lock on a step: so does the face.
        out.locks.retain(|held| {
            (held.pattern, held.lane, held.step) != (shown.pattern, shown.lane, shown.step)
        });
        out.locks.push(shown);
    }
    out.locks
        .sort_by_key(|lock| (lock.pattern, lock.lane, lock.step));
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

/// ⛔ The block under `step` on `lane` of `pattern` taken away (its covered steps and its start),
/// its lock with it.
fn erase(state: &mut StutterState, pattern: usize, lane: usize, step: usize) {
    let it = &mut state.patterns[pattern];
    let Some((first, length)) = block_at(it.on[lane], it.start[lane], step, MAX_STEPS) else {
        return;
    };
    for at in first..first + length {
        it.on[lane] &= !(1 << at);
        it.start[lane] &= !(1 << at);
    }
    drop_locks(state, pattern, Some(lane), first..first + length);
}

/// ⛔ The locks of `pattern` (on `lane`, or every lane) on the steps `steps` taken away.
fn drop_locks(
    state: &mut StutterState,
    pattern: usize,
    lane: Option<usize>,
    steps: core::ops::Range<usize>,
) {
    state.locks.retain(|lock| {
        let here = usize::from(lock.pattern) == pattern
            && lane.is_none_or(|lane| usize::from(lock.lane) == lane)
            && steps.contains(&usize::from(lock.step));
        !here
    });
}

/// The step the block under `step` starts on, or `None` where no block covers it.
fn block_start(state: &StutterState, pattern: usize, lane: usize, step: usize) -> Option<usize> {
    let it = state.patterns.get(pattern)?;
    block_at(*it.on.get(lane)?, *it.start.get(lane)?, step, MAX_STEPS).map(|(first, _)| first)
}

/// ⛔ The block under `step` held at `value` of its lane's control `slot`, in place of any lock it
/// had — a fixed value (source 0), as a travel of the control's range, where the device reads it.
fn lock(state: &mut StutterState, at: (usize, usize, usize), slot: usize, value: f64) {
    let (pattern, lane, step) = at;
    let Some(first) = block_start(state, pattern, lane, step) else {
        return;
    };
    let Some(param) = lane_control(lane, slot)
        .and_then(|control| crate::registry::find("stutter")?.params.get(control))
    else {
        return;
    };
    drop_locks(state, pattern, Some(lane), first..first + 1);
    if state.locks.len() >= MAX_LOCKS {
        return;
    }
    let small = |value: usize| u8::try_from(value).unwrap_or(u8::MAX);
    state.locks.push(StepLock {
        pattern: small(pattern),
        lane: small(lane),
        step: small(first),
        slot: small(slot),
        source: 0,
        a: param.to_travel(value),
        b: 0.0,
        c: 1.0,
    });
}

/// ⛔ The lock on the block under `step` let go — or on `step` itself, where no block covers it.
fn unlock(state: &mut StutterState, pattern: usize, lane: usize, step: usize) {
    let first = block_start(state, pattern, lane, step).unwrap_or(step);
    drop_locks(state, pattern, Some(lane), first..first + 1);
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
        Edit::Clear { pattern, lane } if pattern < PATTERNS && lane < LANES => {
            held.clear(pattern, lane);
            drop_locks(&mut held, pattern, Some(lane), 0..MAX_STEPS);
        }
        Edit::Fill {
            pattern,
            lane,
            every,
        } if pattern < PATTERNS && lane < LANES => {
            held.fill(pattern, lane, every);
            drop_locks(&mut held, pattern, Some(lane), 0..MAX_STEPS);
        }
        Edit::ClearPattern { pattern } if pattern < PATTERNS => {
            for lane in 0..LANES {
                held.clear(pattern, lane);
            }
            drop_locks(&mut held, pattern, None, 0..MAX_STEPS);
        }
        Edit::Copy { from, to } => held.copy(from, to),
        Edit::Randomise { pattern, strength } if pattern < PATTERNS => {
            let seed = next_seed(&held, pattern, 0x5241_4E44);
            held.randomise(pattern, seed, strength, &[1; LANES]);
            // ⚠ Every lane is drawn again: no block a lock was on is left.
            drop_locks(&mut held, pattern, None, 0..MAX_STEPS);
        }
        Edit::Mutate { pattern } if pattern < PATTERNS => {
            let seed = next_seed(&held, pattern, 0x4D55_5441);
            held.mutate(pattern, seed);
        }
        Edit::Mixer { lane, field, value } if lane < LANES && value.is_finite() => {
            set_mixer(&mut held.mixers[lane], field, value);
        }
        Edit::Lock {
            pattern,
            lane,
            step,
            slot,
            value,
        } if value.is_finite() => lock(&mut held, (pattern, lane, step), slot, value),
        Edit::Unlock {
            pattern,
            lane,
            step,
        } if pattern < PATTERNS && lane < LANES && step < MAX_STEPS => {
            unlock(&mut held, pattern, lane, step);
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

    /// The device, prepared, its chance layer quiet and its Level lane's volume at `volume` %.
    fn stutter(volume: f64) -> super::super::Stutter {
        use crate::device::StockDevice;
        let spec = crate::registry::find("stutter").expect("in the roster");
        let mut it = super::super::Stutter::new(spec);
        it.prepare(crate::testing::GATE_RATE, 512);
        it.set_param(super::super::DENSITY, 0.0);
        it.set_param(super::super::LEVEL_VOLUME, volume);
        it
    }

    /// What `state` plays over a steady 0.8, the Level lane's volume at `volume` %.
    fn plays(state: &[u8], volume: f64) -> Vec<f64> {
        use crate::device::StockDevice;
        let mut it = stutter(volume);
        assert!(it.load_state(state), "the device refused the face's block");
        crate::testing::render(&mut it, &vec![0.8; 30_000], 128)
    }

    /// The Level lane's number.
    const LEVEL: usize = super::super::lane::LEVEL;

    /// ⛔⛔ A lane's mixer set on the face is heard: its level, its mix — and read back as set,
    /// clamped to its range, and no move at all past its lane or its seven.
    #[test]
    fn a_mixer_set_on_the_face_is_heard() {
        let block = after(&[Edit::Toggle {
            pattern: 0,
            lane: LEVEL,
            step: 0,
        }]);
        // ⚠ At 50 % the Level lane halves the 0.8 in the middle of its one-step block.
        assert!((plays(&block, 50.0)[3_000] - 0.4).abs() < 1e-9);
        let doubled = edit(
            &block,
            Edit::Mixer {
                lane: LEVEL,
                field: mixer::LEVEL,
                value: 200.0,
            },
        );
        let heard = plays(&doubled, 50.0)[3_000];
        assert!(
            (heard - 0.8).abs() < 1e-9,
            "the lane's level 200 % gave {heard}"
        );
        let dry = edit(
            &block,
            Edit::Mixer {
                lane: LEVEL,
                field: mixer::MIX,
                value: 0.0,
            },
        );
        let heard = plays(&dry, 50.0)[3_000];
        assert!(
            (heard - 0.8).abs() < 1e-9,
            "the lane's mix 0 % gave {heard}"
        );
        assert!((grid(&doubled).mixers[LEVEL][mixer::LEVEL] - 200.0).abs() < 1e-9);
        let over = edit(
            &block,
            Edit::Mixer {
                lane: LEVEL,
                field: mixer::LEVEL,
                value: 900.0,
            },
        );
        assert!((grid(&over).mixers[LEVEL][mixer::LEVEL] - 200.0).abs() < 1e-9);
        let timing = edit(
            &block,
            Edit::Mixer {
                lane: 3,
                field: mixer::TIMING,
                value: 2.0,
            },
        );
        assert!((grid(&timing).mixers[3][mixer::TIMING] - 2.0).abs() < 1e-9);
        for nothing in [
            Edit::Mixer {
                lane: LANES,
                field: mixer::LEVEL,
                value: 50.0,
            },
            Edit::Mixer {
                lane: LEVEL,
                field: mixer::COUNT,
                value: 50.0,
            },
            Edit::Mixer {
                lane: LEVEL,
                field: mixer::MIX,
                value: f64::NAN,
            },
        ] {
            assert!(same(&edit(&block, nothing), &block), "{nothing:?}");
        }
    }

    /// ⛔⛔ A lock set on the face holds its lane's control for its block, and only there; let go,
    /// the knob plays again; and a lock on a step no block covers is no move.
    #[test]
    fn a_lock_set_on_the_face_holds_its_control_on_its_block_only() {
        let blocks = after(&[
            Edit::Toggle {
                pattern: 0,
                lane: LEVEL,
                step: 0,
            },
            Edit::Toggle {
                pattern: 0,
                lane: LEVEL,
                step: 4,
            },
        ]);
        let locked = edit(
            &blocks,
            Edit::Lock {
                pattern: 0,
                lane: LEVEL,
                step: 0,
                slot: 0,
                value: 0.0,
            },
        );
        let out = plays(&locked, 50.0);
        assert!(
            out[3_000].abs() < 1e-9,
            "the locked block played {}",
            out[3_000]
        );
        assert!(
            (out[27_000] - 0.4).abs() < 1e-9,
            "the unlocked block moved: {}",
            out[27_000]
        );
        let shown = grid(&locked).locks;
        assert_eq!(shown.len(), 1);
        let lock = shown[0];
        assert_eq!(
            (lock.pattern, lock.lane, lock.step, lock.slot),
            (0, LEVEL, 0, 0)
        );
        assert_eq!(lock.control, super::super::LEVEL_VOLUME);
        assert!(!lock.moving);
        assert!(lock.value.abs() < 1e-9);

        let let_go = edit(
            &locked,
            Edit::Unlock {
                pattern: 0,
                lane: LEVEL,
                step: 0,
            },
        );
        assert!((plays(&let_go, 50.0)[3_000] - 0.4).abs() < 1e-9);
        assert!(grid(&let_go).locks.is_empty());

        // ⚠ A lock inside a longer block lands on the block's start, where the device reads it.
        let mut long = StutterState::default();
        long.paint(0, LEVEL, 4, 4);
        let inside = edit(
            &long.encode(),
            Edit::Lock {
                pattern: 0,
                lane: LEVEL,
                step: 6,
                slot: 0,
                value: 100.0,
            },
        );
        assert_eq!(grid(&inside).locks[0].step, 4);
        assert!((grid(&inside).locks[0].value - 100.0).abs() < 1e-6);
        // ⚠ And a second lock on the same block replaces the first.
        let again = edit(
            &inside,
            Edit::Lock {
                pattern: 0,
                lane: LEVEL,
                step: 5,
                slot: 1,
                value: 6.0,
            },
        );
        assert_eq!(grid(&again).locks.len(), 1);
        assert_eq!(grid(&again).locks[0].slot, 1);

        for nothing in [
            Edit::Lock {
                pattern: 0,
                lane: LEVEL,
                step: 2,
                slot: 0,
                value: 0.0,
            },
            Edit::Lock {
                pattern: 0,
                lane: LEVEL,
                step: 0,
                slot: 9,
                value: 0.0,
            },
            Edit::Unlock {
                pattern: 0,
                lane: LEVEL,
                step: 4,
            },
        ] {
            assert!(same(&edit(&blocks, nothing), &blocks), "{nothing:?}");
        }
    }

    /// ⛔⛔ A lock goes with its block: erased, cleared, filled over, the pattern cleared or drawn
    /// again, it goes; mutated, it moves with it; copied, it is copied.
    #[test]
    fn a_lock_goes_with_its_block() {
        let mut held = StutterState::default();
        held.paint(0, LEVEL, 4, 4);
        held.paint(0, 2, 8, 1);
        let lock = |state: &[u8], lane: usize, step: usize| {
            edit(
                state,
                Edit::Lock {
                    pattern: 0,
                    lane,
                    step,
                    slot: 0,
                    value: 10.0,
                },
            )
        };
        let locked = lock(&lock(&held.encode(), LEVEL, 4), 2, 8);
        assert_eq!(grid(&locked).locks.len(), 2);
        let erased = edit(
            &locked,
            Edit::Toggle {
                pattern: 0,
                lane: LEVEL,
                step: 6,
            },
        );
        assert_eq!(
            grid(&erased).locks.len(),
            1,
            "the erased block's lock stayed"
        );
        let cleared = edit(
            &locked,
            Edit::Clear {
                pattern: 0,
                lane: LEVEL,
            },
        );
        assert_eq!(grid(&cleared).locks.len(), 1);
        let filled = edit(
            &locked,
            Edit::Fill {
                pattern: 0,
                lane: LEVEL,
                every: 2,
            },
        );
        assert_eq!(grid(&filled).locks.len(), 1);
        for gone in [
            Edit::ClearPattern { pattern: 0 },
            Edit::Randomise {
                pattern: 0,
                strength: 3,
            },
        ] {
            assert!(grid(&edit(&locked, gone)).locks.is_empty(), "{gone:?}");
        }
        let copied = edit(&locked, Edit::Copy { from: 0, to: 5 });
        assert_eq!(grid(&copied).locks.len(), 4);
        // ⚠ Mutated a few times over: each lock is always on its block's start.
        let mut moved = locked;
        for _ in 0..6 {
            moved = edit(&moved, Edit::Mutate { pattern: 0 });
            let read = grid(&moved);
            assert_eq!(read.locks.len(), 2);
            for lock in &read.locks {
                assert_ne!(
                    read.start[0][lock.lane] & (1 << lock.step),
                    0,
                    "a lock left its block: {lock:?}"
                );
            }
        }
    }

    /// ⛔ The mixer's seven are the device's own ranges: each at its edges is a block the device
    /// reads, and each default is the mixer's own.
    #[test]
    fn the_mixers_edges_are_blocks_the_device_reads() {
        let defaults = grid(&[]).mixers[0];
        for (spec, value) in MIXER.iter().zip(defaults) {
            assert!((spec.default - value).abs() < 1e-6, "{}", spec.id);
            for edge in [spec.min, spec.max] {
                let field = MIXER
                    .iter()
                    .position(|each| each.id == spec.id)
                    .unwrap_or(0);
                let next = edit(
                    &[],
                    Edit::Mixer {
                        lane: 0,
                        field,
                        value: edge,
                    },
                );
                assert!(
                    StutterState::decode(&next).is_some(),
                    "{} at {edge}",
                    spec.id
                );
            }
        }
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
