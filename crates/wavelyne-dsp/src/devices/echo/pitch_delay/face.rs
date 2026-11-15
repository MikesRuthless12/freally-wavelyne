//! ⛔⛔ **WAVELYNE PITCH DELAY'S FACE SIDE** — the morph's corners and the drawn shapes' targets
//! (TASK-654's seams).
//!
//! The device's own data ([`PitchDelayState`]) is what its controls cannot hold: the four corners
//! of the X/Y morph, each any number of continuous controls at a value, and the two drawn,
//! looping shapes, each its points and the controls it moves at a depth. Without a face nothing
//! wrote either, so the morph pad and the two shapes moved nothing a preset had not set. This is
//! what the face needs of it:
//!
//! - [`morph`]: the corners and the shapes read as the device reads them — a block it cannot read
//!   is the defaults, never half of one;
//! - [`edit`]: one of the face's moves, answered as the new block — a control set at a corner or
//!   taken off it, a corner cleared, a control given to a shape at a depth or taken from it, a
//!   shape's form chosen. A pure function of the block;
//! - [`FORMS`] and [`DEPTH`]: a shape's form and a target's depth described as controls, so the
//!   face draws them as it draws every switch and knob, read by the DSP's own formatter;
//! - [`movable_controls`]: the controls a corner or a shape may move — continuous, and not the
//!   morph's own two, the seed or the octave.
//!
//! ⛔ **A shape moves only what it has points for**: a shape given its first control with no
//! points drawn is given a triangle, so the control moves the moment it is given, never silently.
//!
//! ⚠ Off the audio thread, all of it: the app runs it under the session's hold and writes the
//! block as one undo step, and the rack builds the device again with it (`load_state`).

use crate::device::{ParamSpec, Taper, Unit};

use super::{movable, PitchDelayState, ShapePoint, MAX_SHAPE_TARGETS};

/// How many corners the morph has: (0, 0), (1, 0), (0, 1) and (1, 1) of Morph X and Y.
pub const CORNERS: usize = 4;

/// How many drawn shapes there are.
pub const SHAPES: usize = 2;

/// The most controls one shape moves.
pub const MAX_TARGETS: usize = MAX_SHAPE_TARGETS;

/// ⛔ Where each form sits in [`FORMS`].
pub mod form {
    /// Up and back down.
    pub const TRIANGLE: usize = 0;
    /// A ramp up, then back to the bottom.
    pub const SAW_UP: usize = 1;
    /// A ramp down, then back to the top.
    pub const SAW_DOWN: usize = 2;
    /// High for half the cycle, low for the other.
    pub const SQUARE: usize = 3;
    /// A sine, drawn through 24 points.
    pub const SINE: usize = 4;
    /// How many there are.
    pub const COUNT: usize = 5;
}

/// ⛔ **A shape's form, described as a selector** — what the face draws to choose one.
pub const FORMS: ParamSpec = ParamSpec::choice(
    "shape_form",
    "Shape",
    &["Triangle", "Saw Up", "Saw Down", "Square", "Sine"],
    0.0,
);

/// ⛔ **A target's depth, described as a control**: how far the shape moves it, percent of its
/// range either way (a negative depth moves it down as the shape rises).
pub const DEPTH: ParamSpec = ParamSpec::new(
    "shape_depth",
    "Depth",
    Unit::Percent,
    -100.0,
    100.0,
    0.0,
    Taper::Linear,
    0,
);

/// ⛔ **One drawn shape, as the face draws it.**
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// Which of [`FORMS`] its points are, or `None` for a shape a preset drew its own way (or
    /// none at all).
    pub form: Option<usize>,
    /// Whether it has points.
    pub drawn: bool,
    /// The controls it moves, each `(control, depth)`, the depth in [`DEPTH`]'s units.
    pub targets: Vec<(usize, f64)>,
}

/// ⛔ **The morph's corners and the shapes, as the face draws them.**
#[derive(Clone, Debug, PartialEq)]
pub struct Morph {
    /// Each corner's controls, `(control, value)` in the control's own units.
    pub corners: [Vec<(usize, f64)>; CORNERS],
    /// The two shapes.
    pub shapes: [Shape; SHAPES],
}

/// ⛔ **One of the face's moves.** A corner, a shape, a form or a control out of range is no
/// move at all; so is a control neither a corner nor a shape may move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    /// `control` held at `value` (its own units, clamped to its range) at `corner`.
    Corner {
        /// Which corner, `0 .. 4`.
        corner: usize,
        /// Which control, its index in the device's own order.
        control: usize,
        /// The value the corner holds it at.
        value: f64,
    },
    /// `control` taken off `corner`: there it stands at its knob again.
    Uncorner {
        /// Which corner.
        corner: usize,
        /// Which control.
        control: usize,
    },
    /// Every control taken off `corner`.
    ClearCorner {
        /// Which corner.
        corner: usize,
    },
    /// `control` moved by `shape` at `depth` ([`DEPTH`]'s units). ⚠ No move for a ninth.
    Target {
        /// Which shape, `0 .. 2`.
        shape: usize,
        /// Which control.
        control: usize,
        /// How far, percent of its range either way.
        depth: f64,
    },
    /// `control` taken from `shape`.
    Untarget {
        /// Which shape.
        shape: usize,
        /// Which control.
        control: usize,
    },
    /// `shape` drawn as one of [`FORMS`].
    Form {
        /// Which shape.
        shape: usize,
        /// Which form.
        form: usize,
    },
}

/// The block `state` holds, as the device reads it: one it cannot read is the defaults.
fn read(state: &[u8]) -> PitchDelayState {
    PitchDelayState::decode(state).unwrap_or_default()
}

/// ⛔ **The controls a corner or a shape may move**, in the device's own order.
#[must_use]
pub fn movable_controls() -> Vec<usize> {
    let count = crate::registry::find("pitch_delay").map_or(0, |spec| spec.params.len());
    (0..count).filter(|index| movable(*index)).collect()
}

/// A point of a form: where, how high, flat.
const fn point(at: f64, value: f64) -> ShapePoint {
    ShapePoint {
        at,
        value,
        tension: 0.0,
    }
}

/// How many points the sine is drawn through.
const SINE_POINTS: u32 = 24;

/// ⛔ **The points of form `which`** ([`form`]), or none past the list.
fn points_of(which: usize) -> Vec<ShapePoint> {
    match which {
        form::TRIANGLE => vec![point(0.0, 0.0), point(0.5, 1.0)],
        form::SAW_UP => vec![point(0.0, 0.0), point(1.0, 1.0)],
        form::SAW_DOWN => vec![point(0.0, 1.0), point(1.0, 0.0)],
        form::SQUARE => vec![
            point(0.0, 1.0),
            point(0.5, 1.0),
            point(0.5, 0.0),
            point(1.0, 0.0),
        ],
        form::SINE => (0..SINE_POINTS)
            .map(|n| {
                let at = f64::from(n) / f64::from(SINE_POINTS);
                point(at, 0.5f64.mul_add((core::f64::consts::TAU * at).sin(), 0.5))
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// ⚠ The points as the block keeps them (each number an `f32`), so a form is told by what reads
/// back.
fn kept(points: &[ShapePoint]) -> Vec<ShapePoint> {
    #[allow(clippy::cast_possible_truncation)]
    let narrow = |value: f64| f64::from(value as f32);
    points
        .iter()
        .map(|each| ShapePoint {
            at: narrow(each.at),
            value: narrow(each.value),
            tension: narrow(each.tension),
        })
        .collect()
}

/// Which form `points` are, if any.
fn form_of(points: &[ShapePoint]) -> Option<usize> {
    if points.is_empty() {
        return None;
    }
    let held = kept(points);
    (0..form::COUNT).find(|which| kept(&points_of(*which)) == held)
}

/// ⛔ **The morph's corners and the shapes `state` holds, as the face draws them.**
#[must_use]
pub fn morph(state: &[u8]) -> Morph {
    let held = read(state);
    let shape = |which: usize| Shape {
        form: form_of(&held.shapes[which]),
        drawn: !held.shapes[which].is_empty(),
        targets: held.targets[which]
            .iter()
            .map(|(control, depth)| (*control, depth * 100.0))
            .collect(),
    };
    Morph {
        corners: held.corners.clone(),
        shapes: [shape(0), shape(1)],
    }
}

/// ⛔ **Whether two blocks hold the same morph and shapes** — each read as the device reads it
/// and written out again, so an empty block and the defaults written out are the same, and a move
/// that changed nothing is told apart from one that did (the app writes no undo step for it).
#[must_use]
pub fn same(a: &[u8], b: &[u8]) -> bool {
    read(a).encode() == read(b).encode()
}

/// ⛔⛔ **One of the face's moves on `state`, answered as the new block** — the whole of it,
/// written as one undo step by the app.
#[must_use]
pub fn edit(state: &[u8], edit: Edit) -> Vec<u8> {
    let mut held = read(state);
    let spec = crate::registry::find("pitch_delay");
    match edit {
        Edit::Corner {
            corner,
            control,
            value,
        } if corner < CORNERS && movable(control) && value.is_finite() => {
            let value = spec
                .and_then(|spec| spec.params.get(control))
                .map_or(value, |param| param.clamp(value));
            let at = &mut held.corners[corner];
            match at.iter_mut().find(|(index, _)| *index == control) {
                Some(slot) => slot.1 = value,
                None => at.push((control, value)),
            }
        }
        Edit::Uncorner { corner, control } if corner < CORNERS => {
            held.corners[corner].retain(|(index, _)| *index != control);
        }
        Edit::ClearCorner { corner } if corner < CORNERS => held.corners[corner].clear(),
        Edit::Target {
            shape,
            control,
            depth,
        } if shape < SHAPES && movable(control) && depth.is_finite() => {
            let depth = DEPTH.clamp(depth) / 100.0;
            let targets = &mut held.targets[shape];
            if let Some(slot) = targets.iter_mut().find(|(index, _)| *index == control) {
                slot.1 = depth;
            } else if targets.len() < MAX_TARGETS {
                targets.push((control, depth));
                // ⛔ A shape with no points moves nothing: given its first control, it is drawn
                // as a triangle, so the control moves the moment it is given.
                if held.shapes[shape].is_empty() {
                    held.shapes[shape] = points_of(form::TRIANGLE);
                }
            }
        }
        Edit::Untarget { shape, control } if shape < SHAPES => {
            held.targets[shape].retain(|(index, _)| *index != control);
        }
        Edit::Form { shape, form } if shape < SHAPES && form < form::COUNT => {
            held.shapes[shape] = points_of(form);
        }
        _ => {}
    }
    held.encode()
}

#[cfg(test)]
mod tests {
    use super::super::{FEEDBACK, LFO1_RATE, MIX, MORPH_X, MORPH_Y, PITCH};
    use super::*;
    use crate::device::{StockDevice, READINGS};
    use crate::devices::echo::pitch_delay_reading as at;
    use crate::testing::{render, sine, GATE_RATE};

    /// The device, prepared, fully wet.
    fn concrete() -> super::super::PitchDelay {
        let spec = crate::registry::find("pitch_delay").expect("in the roster");
        let mut it = super::super::PitchDelay::new(spec);
        it.prepare(GATE_RATE, 512);
        it.set_param(MIX, 100.0);
        it
    }

    /// The device with `state` loaded at Morph X `x`: what it plays over a second of a sine,
    /// and the feedback it says it is using.
    fn plays(state: &[u8], x: f64) -> (Vec<f64>, f32) {
        let mut it = concrete();
        it.set_param(MORPH_X, x);
        if !state.is_empty() {
            assert!(it.load_state(state), "the device refused the face's block");
        }
        let out = render(&mut it, &sine(220.0, 0.5, 48_000, GATE_RATE), 480);
        let mut readings = [0.0_f32; READINGS];
        assert!(it.readings(&mut readings));
        (out, readings[at::FEEDBACK])
    }

    /// The largest difference between two takes.
    fn apart(a: &[f64], b: &[f64]) -> f64 {
        a.iter()
            .zip(b)
            .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()))
    }

    /// ⛔⛔ A corner set on the face moves the sound under the morph: the feedback the corner
    /// holds is the feedback the engine uses there, and the sound is another — while at the
    /// corner that names nothing the device stands at its knob.
    #[test]
    fn a_corner_set_on_the_face_moves_the_sound_under_the_morph() {
        let corner = edit(
            &[],
            Edit::Corner {
                corner: 1,
                control: FEEDBACK,
                value: 90.0,
            },
        );
        assert_eq!(morph(&corner).corners[1], vec![(FEEDBACK, 90.0)]);
        let (at_knob, knob_feedback) = plays(&corner, 0.0);
        let (at_corner, corner_feedback) = plays(&corner, 100.0);
        assert!((knob_feedback - 30.0).abs() < 1e-3, "{knob_feedback}");
        assert!((corner_feedback - 90.0).abs() < 1e-3, "{corner_feedback}");
        assert!(
            apart(&at_knob, &at_corner) > 1e-3,
            "the corner was not heard"
        );
        // ⚠ A value past the control's range is held at its edge.
        let over = edit(
            &[],
            Edit::Corner {
                corner: 2,
                control: PITCH,
                value: 400.0,
            },
        );
        let range = crate::registry::find("pitch_delay")
            .expect("in the roster")
            .params[PITCH];
        assert_eq!(morph(&over).corners[2], vec![(PITCH, range.max)]);
        // ⚠ Set again, the corner's value moves; it is never named twice.
        let again = edit(
            &corner,
            Edit::Corner {
                corner: 1,
                control: FEEDBACK,
                value: 10.0,
            },
        );
        assert_eq!(morph(&again).corners[1], vec![(FEEDBACK, 10.0)]);
    }

    /// ⛔⛔ A shape given a control on the face moves it round its loop — drawn as a triangle when
    /// it had no points — and the engine's feedback is heard rising and falling.
    #[test]
    fn a_shape_given_a_target_moves_it_round_its_loop() {
        let given = edit(
            &[],
            Edit::Target {
                shape: 0,
                control: FEEDBACK,
                depth: 50.0,
            },
        );
        let read = morph(&given);
        assert_eq!(read.shapes[0].targets, vec![(FEEDBACK, 50.0)]);
        assert_eq!(read.shapes[0].form, Some(form::TRIANGLE));
        assert!(read.shapes[0].drawn);
        let mut it = concrete();
        assert!(it.load_state(&given));
        it.set_param(LFO1_RATE, 1.0);
        let input = sine(220.0, 0.5, 480, GATE_RATE);
        let mut seen = Vec::new();
        for _ in 0..100 {
            let _ = render(&mut it, &input, 480);
            let mut readings = [0.0_f32; READINGS];
            assert!(it.readings(&mut readings));
            seen.push(readings[at::FEEDBACK]);
        }
        let low = seen.iter().copied().fold(f32::INFINITY, f32::min);
        let high = seen.iter().copied().fold(0.0_f32, f32::max);
        assert!(
            low < 35.0 && high > 75.0,
            "the feedback moved between {low} and {high}"
        );
    }

    /// ⛔ Each form is its own shape, read back as itself; a shape drawn some other way reads as
    /// none of them.
    #[test]
    fn each_form_is_its_own_shape() {
        let mut tables = Vec::new();
        for which in 0..form::COUNT {
            let drawn = edit(
                &[],
                Edit::Form {
                    shape: 1,
                    form: which,
                },
            );
            assert_eq!(morph(&drawn).shapes[1].form, Some(which), "form {which}");
            let points = read(&drawn).shapes[1].clone();
            tables.push(
                (0..32)
                    .map(|n| super::super::shape_at(&points, f64::from(n) / 32.0))
                    .collect::<Vec<f64>>(),
            );
        }
        for a in 0..tables.len() {
            for b in a + 1..tables.len() {
                assert!(apart(&tables[a], &tables[b]) > 0.1, "forms {a} and {b}");
            }
        }
        // ⚠ The sine is a sine.
        for (n, value) in tables[form::SINE].iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let expected = 0.5 + 0.5 * (core::f64::consts::TAU * n as f64 / 32.0).sin();
            assert!(
                (value - expected).abs() < 0.02,
                "{n}: {value} against {expected}"
            );
        }
        let custom = PitchDelayState {
            shapes: [
                vec![],
                vec![
                    ShapePoint {
                        at: 0.0,
                        value: 0.3,
                        tension: 0.5,
                    },
                    ShapePoint {
                        at: 0.7,
                        value: 0.9,
                        tension: 0.0,
                    },
                ],
            ],
            ..PitchDelayState::default()
        };
        assert_eq!(morph(&custom.encode()).shapes[1].form, None);
    }

    /// ⛔ A control taken off, a corner cleared and a target taken away are gone; a selector, the
    /// morph's own two, a ninth target and anything out of range are no move at all.
    #[test]
    fn what_is_taken_away_is_gone_and_nothing_else_moves() {
        let mut state = edit(
            &[],
            Edit::Corner {
                corner: 3,
                control: FEEDBACK,
                value: 70.0,
            },
        );
        state = edit(
            &state,
            Edit::Corner {
                corner: 3,
                control: PITCH,
                value: 5.0,
            },
        );
        let taken = edit(
            &state,
            Edit::Uncorner {
                corner: 3,
                control: FEEDBACK,
            },
        );
        assert_eq!(morph(&taken).corners[3], vec![(PITCH, 5.0)]);
        let cleared = edit(&state, Edit::ClearCorner { corner: 3 });
        assert!(same(&cleared, &[]));
        let movable = movable_controls();
        let mut full = Vec::new();
        for control in movable.iter().take(MAX_TARGETS) {
            full = edit(
                &full,
                Edit::Target {
                    shape: 1,
                    control: *control,
                    depth: 20.0,
                },
            );
        }
        assert_eq!(morph(&full).shapes[1].targets.len(), MAX_TARGETS);
        let untargeted = edit(
            &full,
            Edit::Untarget {
                shape: 1,
                control: movable[0],
            },
        );
        assert_eq!(morph(&untargeted).shapes[1].targets.len(), MAX_TARGETS - 1);
        for nothing in [
            Edit::Target {
                shape: 1,
                control: movable[MAX_TARGETS],
                depth: 20.0,
            },
            Edit::Corner {
                corner: 0,
                control: super::super::ENGINE,
                value: 1.0,
            },
            Edit::Corner {
                corner: 0,
                control: MORPH_X,
                value: 1.0,
            },
            Edit::Corner {
                corner: 4,
                control: FEEDBACK,
                value: 1.0,
            },
            Edit::Corner {
                corner: 0,
                control: FEEDBACK,
                value: f64::NAN,
            },
            Edit::Target {
                shape: 2,
                control: FEEDBACK,
                depth: 20.0,
            },
            Edit::Form { shape: 0, form: 5 },
            Edit::Untarget {
                shape: 0,
                control: FEEDBACK,
            },
        ] {
            assert!(same(&edit(&full, nothing), &full), "{nothing:?}");
        }
        assert!(!movable.contains(&MORPH_Y));
    }
}
