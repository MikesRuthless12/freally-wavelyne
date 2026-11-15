//! ⛔⛔ **WAVELYNE LO-FI'S FACE SIDE** — the module order and the locks (TASK-654's seams).
//!
//! The device's own data ([`LoFiState`]) is the order the five movable modules run in (Surface
//! is placed by its Noise Routing control: before them all, or after the finish) and which of
//! the six are locked against a preset load. Without a face nothing wrote either. This is what
//! the face needs of it:
//!
//! - [`modules`]: the order and the locks read as the device reads them — a block it cannot
//!   read is the defaults, never half of one;
//! - [`edit`]: one of the face's moves, answered as the new block — a movable module put at a
//!   place among the five, or a module locked or let go. A pure function of the block;
//! - [`hold_locked`]: a preset's controls laid over the device's, the locked modules' controls
//!   kept — what loading a factory preset hands the device, so a lock does what it says.
//!
//! ⚠ **The face's numbering is the locks' bits**: 0 Surface, 1 Drift, 2 Grit, 3 Crush,
//! 4 Ambience, 5 Loss. The block numbers the movable five from 0 (Drift) — one less.
//!
//! ⚠ Off the audio thread, all of it: the app runs it under the session's hold and writes the
//! block as one undo step, and the rack builds the device again with it (`load_state`).

use super::{keep_locked, LoFiState};

/// How many modules there are, Surface first.
pub const MODULES: usize = 6;

/// How many of them the order moves (all but Surface).
pub const MOVABLE: usize = 5;

/// ⛔ **The modules' order and locks, as the face draws them.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modules {
    /// The five movable modules in the order they run, by the face's numbers (1 Drift … 5 Loss).
    pub order: [usize; MOVABLE],
    /// Whether each module is locked, by the face's numbers (0 Surface … 5 Loss).
    pub locked: [bool; MODULES],
}

/// ⛔ **One of the face's moves.** A module or a place past its range is no move at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    /// A movable module (1 Drift … 5 Loss) put at `place` among the five (0 runs first).
    Move {
        /// Which module, by the face's number.
        module: usize,
        /// Where among the five, `0 .. 5`.
        place: usize,
    },
    /// A module (0 Surface … 5 Loss) locked against a preset load, or let go.
    Lock {
        /// Which module, by the face's number.
        module: usize,
        /// Locked or not — the value the press showed, never "the other one".
        locked: bool,
    },
}

/// The block `state` holds, as the device reads it: one it cannot read is the defaults.
fn read(state: &[u8]) -> LoFiState {
    LoFiState::decode(state).unwrap_or_default()
}

/// ⛔ **The order and the locks `state` holds, as the face draws them.**
#[must_use]
pub fn modules(state: &[u8]) -> Modules {
    let held = read(state);
    let mut order = [0; MOVABLE];
    for (slot, module) in order.iter_mut().zip(held.order) {
        *slot = usize::from(module) + 1;
    }
    let mut locked = [false; MODULES];
    for (bit, slot) in locked.iter_mut().enumerate() {
        *slot = held.locks & (1 << bit) != 0;
    }
    Modules { order, locked }
}

/// ⛔ **Whether two blocks hold the same order and locks** — each read as the device reads it,
/// so an empty block and the defaults written out are the same, and a move that changed nothing
/// is told apart from one that did (the app writes no undo step for it).
#[must_use]
pub fn same(a: &[u8], b: &[u8]) -> bool {
    read(a) == read(b)
}

/// ⛔⛔ **One of the face's moves on `state`, answered as the new block** — the whole of it,
/// written as one undo step by the app.
#[must_use]
pub fn edit(state: &[u8], edit: Edit) -> Vec<u8> {
    let mut held = read(state);
    match edit {
        Edit::Move { module, place } if (1..=MOVABLE).contains(&module) && place < MOVABLE => {
            // ⚠ The block's numbers are the face's less one (Surface has none).
            let Ok(number) = u8::try_from(module - 1) else {
                return held.encode();
            };
            let mut order: Vec<u8> = held
                .order
                .iter()
                .copied()
                .filter(|each| *each != number)
                .collect();
            order.insert(place.min(order.len()), number);
            if let Ok(order) = <[u8; MOVABLE]>::try_from(order) {
                held.order = order;
            }
        }
        Edit::Lock { module, locked } if module < MODULES => {
            if locked {
                held.locks |= 1 << module;
            } else {
                held.locks &= !(1 << module);
            }
        }
        _ => {}
    }
    held.encode()
}

/// ⛔⛔ **A preset's controls laid over the device's, its locked modules' controls kept** — what
/// loading a factory preset hands the device (`wavelyne_app::factory::apply_preset`). `current`
/// is the device's controls now, `incoming` the preset's, both in the device's own order.
pub fn hold_locked(state: &[u8], current: &[f64], incoming: &mut [f64]) {
    let locks = read(state).locks;
    if locks == 0 {
        return;
    }
    let kept = keep_locked(current, incoming, locks);
    for (slot, value) in incoming.iter_mut().zip(kept) {
        *slot = value;
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        AGE, AMBIENCE, BITS, CRACKLE, CRUSH, DEFAULT_ORDER, DITHER, DRIFT, DROPOUTS, GRIT,
        GRIT_DRIVE, LOSS, MODULE_AMBIENCE, MODULE_CRUSH, MODULE_DRIFT, MODULE_GRIT, MODULE_LOSS,
        SURFACE, WEAR_KHZ,
    };
    use super::*;
    use crate::device::StockDevice;
    use crate::testing::{render, sine, GATE_RATE};

    /// The device, prepared, with only Grit (driven hard) and Crush (six bits) sounding — so the
    /// order between the two is heard.
    fn grit_and_crush() -> super::super::LoFi {
        let spec = crate::registry::find("lo_fi").expect("in the roster");
        let mut it = super::super::LoFi::new(spec);
        it.prepare(GATE_RATE, 512);
        for (index, on) in [
            (SURFACE, 0.0),
            (DRIFT, 0.0),
            (GRIT, 1.0),
            (CRUSH, 1.0),
            (AMBIENCE, 0.0),
            (LOSS, 0.0),
        ] {
            it.set_param(index, on);
        }
        it.set_param(DROPOUTS, 0.0);
        it.set_param(CRACKLE, -90.0);
        it.set_param(WEAR_KHZ, 20.0);
        it.set_param(AGE, 0.0);
        it.set_param(GRIT_DRIVE, 24.0);
        it.set_param(BITS, 6.0);
        it.set_param(DITHER, 0.0);
        it
    }

    /// What `state` plays, through [`grit_and_crush`].
    fn plays(state: &[u8]) -> Vec<f64> {
        let mut it = grit_and_crush();
        if !state.is_empty() {
            assert!(it.load_state(state), "the device refused the face's block");
        }
        render(&mut it, &sine(220.0, 0.5, 24_000, GATE_RATE), 128)
    }

    /// The largest difference between two takes.
    fn apart(a: &[f64], b: &[f64]) -> f64 {
        a.iter()
            .zip(b)
            .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()))
    }

    /// ⛔ A fresh device's order is the old one and nothing is locked; a block it cannot read is
    /// the same.
    #[test]
    fn a_fresh_device_reads_the_old_order_and_no_locks() {
        for state in [Vec::new(), b"nonsense".to_vec()] {
            let read = modules(&state);
            let expected: Vec<usize> = DEFAULT_ORDER.iter().map(|m| usize::from(*m) + 1).collect();
            assert_eq!(read.order.to_vec(), expected);
            assert_eq!(read.locked, [false; MODULES]);
        }
    }

    /// ⛔⛔ A module moved on the face is heard: Crush put before Grit crushes the clean sound and
    /// then drives it — and it is exactly the device playing that order.
    #[test]
    fn a_module_moved_on_the_face_is_heard() {
        let moved = edit(
            &[],
            Edit::Move {
                module: usize::from(MODULE_CRUSH) + 1,
                place: 0,
            },
        );
        assert_eq!(modules(&moved).order, [3, 1, 2, 5, 4]);
        let as_written = LoFiState {
            order: [
                MODULE_CRUSH,
                MODULE_DRIFT,
                MODULE_GRIT,
                MODULE_LOSS,
                MODULE_AMBIENCE,
            ],
            locks: 0,
        };
        assert!(
            apart(&plays(&[]), &plays(&moved)) > 1e-3,
            "the order was not heard"
        );
        assert_eq!(plays(&moved), plays(&as_written.encode()));
        // ⚠ Moved back, it is the old order again: the same bank as an empty block.
        let back = edit(
            &moved,
            Edit::Move {
                module: usize::from(MODULE_CRUSH) + 1,
                place: 3,
            },
        );
        assert!(same(&back, &[]));
        // ⚠ Surface is placed by its routing, never by the order; a place or a module past its
        // range is no move.
        for nothing in [
            Edit::Move {
                module: 0,
                place: 2,
            },
            Edit::Move {
                module: 6,
                place: 2,
            },
            Edit::Move {
                module: 2,
                place: 5,
            },
            Edit::Lock {
                module: 6,
                locked: true,
            },
        ] {
            assert!(same(&edit(&moved, nothing), &moved), "{nothing:?}");
        }
    }

    /// ⛔⛔ A module locked on the face keeps its controls through a preset load, and is heard
    /// keeping them; let go, the preset's are loaded.
    #[test]
    fn a_module_locked_on_the_face_keeps_its_controls_through_a_preset() {
        let spec = crate::registry::find("lo_fi").expect("in the roster");
        let grit = usize::from(MODULE_GRIT) + 1;
        let locked = edit(
            &[],
            Edit::Lock {
                module: grit,
                locked: true,
            },
        );
        assert_eq!(
            modules(&locked).locked,
            [false, false, true, false, false, false]
        );
        // The device's grit driven at 24 dB; a preset that drives it at nothing and crushes to 8.
        let mut current = spec.defaults();
        current[GRIT_DRIVE] = 24.0;
        let mut preset = spec.defaults();
        preset[GRIT_DRIVE] = 0.0;
        preset[BITS] = 8.0;
        let mut loaded = preset.clone();
        hold_locked(&locked, &current, &mut loaded);
        assert!(
            (loaded[GRIT_DRIVE] - 24.0).abs() < 1e-12,
            "the locked grit moved"
        );
        assert!(
            (loaded[BITS] - 8.0).abs() < 1e-12,
            "an unlocked module did not load"
        );
        // ⛔ Heard: the device with the loaded controls drives as it did, not as the preset says.
        let heard = |values: &[f64]| -> Vec<f64> {
            let mut it = grit_and_crush();
            it.set_param(GRIT_DRIVE, values[GRIT_DRIVE]);
            it.set_param(BITS, values[BITS]);
            render(&mut it, &sine(220.0, 0.5, 24_000, GATE_RATE), 128)
        };
        assert!(apart(&heard(&loaded), &heard(&preset)) > 1e-3);
        // Let go, the preset loads whole.
        let free = edit(
            &locked,
            Edit::Lock {
                module: grit,
                locked: false,
            },
        );
        assert!(same(&free, &[]));
        let mut loaded = preset.clone();
        hold_locked(&free, &current, &mut loaded);
        assert_eq!(loaded, preset);
    }
}
