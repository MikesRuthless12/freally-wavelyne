//! ⛔ **Drawing a frame** (TASK-663): from points and curves ([`Path`]), with grid tools
//! ([`paint`]), a vertical nudge ([`nudge`]) and mirrored drawing ([`Mirror`]).
//!
//! ▶ Positions are fractions of the cycle (`x`, `0 ..= 1`) and levels are full scale
//! (`y`, `−1 ..= 1`). The face turns the pointer into these; a grid ([`Grid`]) snaps them to its
//! columns and rows the way a producer drawing on a grid expects. Every function here writes the
//! frame it is given and makes it a keyframe.

use super::{EditError, Frames};
use crate::noise::Random;
use crate::table::FRAME;

/// ⛔ The most points a drawing holds.
pub const MAX_NODES: usize = 64;

/// ⛔ The steepest a curved segment bends (`curve` = ±1).
const BEND: f64 = 8.0;

/// ⛔ How the stretch after a point reaches the next one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Segment {
    /// A straight line — or a curve, bent by the point's `curve` ([`bend`]).
    #[default]
    Line,
    /// The point's level held flat, then a step to the next.
    Hold,
    /// An S-shaped ease from one level to the next (a half cosine).
    Smooth,
}

impl Segment {
    /// Every segment, in the menu's order.
    pub const ALL: [Self; 3] = [Self::Line, Self::Hold, Self::Smooth];
}

/// ⛔ One point of a drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    /// Where in the cycle, `0 ..= 1`.
    pub x: f64,
    /// Its level, `−1 ..= 1`.
    pub y: f64,
    /// How the segment after it bends, `−1 ..= 1` (0 is straight).
    pub curve: f64,
    /// The segment after it.
    pub segment: Segment,
}

impl Node {
    /// A point with a straight line after it.
    #[must_use]
    pub const fn at(x: f64, y: f64) -> Self {
        Self {
            x,
            y,
            curve: 0.0,
            segment: Segment::Line,
        }
    }
}

/// ⛔ How a drawing is mirrored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mirror {
    /// As drawn.
    #[default]
    None,
    /// The first half drawn again, backwards, as the second (an even shape).
    Mirrored,
    /// The first half drawn again, backwards and upside down, as the second (an odd shape: no
    /// even harmonics' cosine parts, no DC).
    Inverted,
}

impl Mirror {
    /// Every mirror, in the menu's order.
    pub const ALL: [Self; 3] = [Self::None, Self::Mirrored, Self::Inverted];
}

/// ⛔ **A drawing: points joined by segments, round the cycle** — the last point's segment
/// reaches back to the first one, a cycle later.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    /// The points, in order of `x`.
    pub nodes: Vec<Node>,
}

impl Path {
    /// ⛔ Whether every point is a number in range, in order, and there are 1 to [`MAX_NODES`].
    ///
    /// # Errors
    ///
    /// [`EditError::BadPath`].
    pub fn check(&self) -> Result<(), EditError> {
        if self.nodes.is_empty() || self.nodes.len() > MAX_NODES {
            return Err(EditError::BadPath);
        }
        let mut last = 0.0;
        for node in &self.nodes {
            let numbers = node.x.is_finite() && node.y.is_finite() && node.curve.is_finite();
            if !numbers
                || !(0.0..=1.0).contains(&node.x)
                || !(-1.0..=1.0).contains(&node.y)
                || !(-1.0..=1.0).contains(&node.curve)
                || node.x < last
            {
                return Err(EditError::BadPath);
            }
            last = node.x;
        }
        Ok(())
    }
}

/// ⛔ **A curved ramp from 0 to 1** over `u` in `0 ..= 1`, bent by `curve` in `−1 ..= 1`:
/// straight at 0, slow then fast above it, fast then slow below.
#[must_use]
pub fn bend(u: f64, curve: f64) -> f64 {
    let k = BEND * curve.clamp(-1.0, 1.0);
    if k.abs() < 1e-9 {
        u
    } else {
        (k * u).exp_m1() / k.exp_m1()
    }
}

/// One segment's value at `u` of the way from `from` to `to`.
fn segment(kind: Segment, from: f64, to: f64, u: f64, curve: f64) -> f64 {
    match kind {
        Segment::Line => from + (to - from) * bend(u, curve),
        Segment::Hold => from,
        Segment::Smooth => from + (to - from) * 0.5 * (1.0 - (core::f64::consts::PI * u).cos()),
    }
}

/// ⛔⛔ **A frame from a drawing**, mirrored as asked.
///
/// # Errors
///
/// [`EditError::BadPath`] ([`Path::check`]).
pub fn render(path: &Path, mirror: Mirror) -> Result<Vec<f64>, EditError> {
    path.check()?;
    let nodes = &path.nodes;
    let count = nodes.len();
    let mut out = vec![0.0; FRAME];
    for (n, slot) in out.iter_mut().enumerate() {
        let x = n as f64 / FRAME as f64;
        // The last point at or before `x`; before the first point, the last one a cycle back.
        let (start, x) = match nodes.iter().rposition(|node| node.x <= x) {
            Some(index) => (index, x),
            None => (count - 1, x + 1.0),
        };
        let a = nodes[start];
        let (b, b_x) = if start + 1 < count {
            (nodes[start + 1], nodes[start + 1].x)
        } else {
            (nodes[0], nodes[0].x + 1.0)
        };
        let width = b_x - a.x;
        let u = if width > 0.0 {
            ((x - a.x) / width).clamp(0.0, 1.0)
        } else {
            0.0
        };
        *slot = segment(a.segment, a.y, b.y, u, a.curve);
    }
    reflect(&mut out, mirror);
    Ok(out)
}

/// ⛔ The second half of a frame made from its first, as `mirror` says.
fn reflect(frame: &mut [f64], mirror: Mirror) {
    let len = frame.len();
    let sign = match mirror {
        Mirror::None => return,
        Mirror::Mirrored => 1.0,
        Mirror::Inverted => -1.0,
    };
    for n in len / 2..len {
        frame[n] = sign * frame[len - n];
    }
    if mirror == Mirror::Inverted {
        // The two points that are their own mirror images sit on the axis.
        frame[0] = 0.0;
        frame[len / 2] = 0.0;
    }
}

/// ⛔ **Draw a frame from points** — written as a keyframe.
///
/// # Errors
///
/// [`EditError::NoSuchFrame`], [`EditError::BadPath`].
pub fn draw(
    frames: &mut Frames,
    index: usize,
    path: &Path,
    mirror: Mirror,
) -> Result<(), EditError> {
    if index >= frames.count() {
        return Err(EditError::NoSuchFrame);
    }
    let values = render(path, mirror)?;
    frames.write(index, &values)
}

/// ⛔ A grid to snap to: `columns` across the cycle, `rows` from −1 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    /// Columns across the cycle (1 to 256).
    pub columns: u16,
    /// Rows from −1 to 1 (1 to 256).
    pub rows: u16,
}

impl Grid {
    /// `x` on the nearest column line.
    #[must_use]
    pub fn snap_x(self, x: f64) -> f64 {
        let columns = f64::from(self.columns.clamp(1, 256));
        (x * columns).round() / columns
    }

    /// `y` on the nearest row line.
    #[must_use]
    pub fn snap_y(self, y: f64) -> f64 {
        let rows = f64::from(self.rows.clamp(1, 256));
        ((y + 1.0) * 0.5 * rows).round() / rows * 2.0 - 1.0
    }
}

/// ⛔ **The grid tools**: a shape painted over a stretch of the cycle, scaled by a height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// The height, held.
    Flat,
    /// One whole sine cycle across the stretch.
    Sine,
    /// A half sine: a hump (or, at a negative height, a dip).
    HalfSine,
    /// A quarter sine rising from zero to the height.
    QuarterRise,
    /// A quarter sine falling from the height to zero.
    QuarterFall,
    /// A straight slope from minus the height up to the height.
    SlopeUp,
    /// A straight slope from the height down to minus it.
    SlopeDown,
    /// Seeded noise within the height.
    Noise,
}

impl Tool {
    /// Every tool, in the menu's order.
    pub const ALL: [Self; 8] = [
        Self::Flat,
        Self::Sine,
        Self::HalfSine,
        Self::QuarterRise,
        Self::QuarterFall,
        Self::SlopeUp,
        Self::SlopeDown,
        Self::Noise,
    ];

    /// The shape at `u` of the way across, at unit height.
    fn shape(self, u: f64, random: &mut Random) -> f64 {
        let pi = core::f64::consts::PI;
        match self {
            Self::Flat => 1.0,
            Self::Sine => (2.0 * pi * u).sin(),
            Self::HalfSine => (pi * u).sin(),
            Self::QuarterRise => (0.5 * pi * u).sin(),
            Self::QuarterFall => (0.5 * pi * u).cos(),
            Self::SlopeUp => 2.0 * u - 1.0,
            Self::SlopeDown => 1.0 - 2.0 * u,
            Self::Noise => random.bipolar(),
        }
    }
}

/// ⛔ A stroke of a grid tool: where, what and how high.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// Where it starts, `0 ..= 1`.
    pub from: f64,
    /// Where it ends, `0 ..= 1` (after `from`).
    pub to: f64,
    /// The shape.
    pub tool: Tool,
    /// Its height, `−1 ..= 1`.
    pub height: f64,
    /// A grid to snap the stretch and the height to.
    pub grid: Option<Grid>,
    /// Drawn again mirrored.
    pub mirror: Mirror,
    /// The noise's seed.
    pub seed: u64,
}

/// The samples a stretch covers: `from` included, `to` not.
fn span(from: f64, to: f64) -> core::ops::Range<usize> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = |x: f64| ((x.clamp(0.0, 1.0) * FRAME as f64).round() as usize).min(FRAME);
    at(from)..at(to)
}

/// ⛔⛔ **Paint a stroke onto a frame** — and, mirrored, onto the stretch opposite it.
///
/// # Errors
///
/// [`EditError::NoSuchFrame`]; [`EditError::NotANumber`]; [`EditError::OutOfRange`] for a
/// stretch outside `0 ..= 1`, backwards or empty once snapped, or a height outside `−1 ..= 1`.
pub fn paint(frames: &mut Frames, index: usize, stroke: &Stroke) -> Result<(), EditError> {
    let (mut from, mut to, mut height) = (stroke.from, stroke.to, stroke.height);
    if !(from.is_finite() && to.is_finite() && height.is_finite()) {
        return Err(EditError::NotANumber);
    }
    if let Some(grid) = stroke.grid {
        from = grid.snap_x(from);
        to = grid.snap_x(to);
        height = grid.snap_y(height);
    }
    if !(0.0..=1.0).contains(&from) || !(0.0..=1.0).contains(&to) || !(-1.0..=1.0).contains(&height)
    {
        return Err(EditError::OutOfRange);
    }
    let range = span(from, to);
    if range.is_empty() {
        return Err(EditError::OutOfRange);
    }
    let mut values = frames.frame_f64(index).ok_or(EditError::NoSuchFrame)?;
    let mut random = Random::new(stroke.seed);
    let width = range.len() as f64;
    let start = range.start;
    for n in range {
        let u = (n - start) as f64 / width;
        let value = height * stroke.tool.shape(u, &mut random);
        values[n] = value;
        let opposite = (FRAME - n) % FRAME;
        match stroke.mirror {
            Mirror::None => {}
            Mirror::Mirrored => values[opposite] = value,
            Mirror::Inverted => values[opposite] = -value,
        }
    }
    frames.write(index, &values)
}

/// ⛔ **A vertical nudge**: a stretch of the frame moved up or down by `by`, held to full scale.
///
/// # Errors
///
/// [`EditError::NoSuchFrame`]; [`EditError::NotANumber`]; [`EditError::OutOfRange`] for a
/// stretch outside `0 ..= 1` or empty, or a nudge past ±2.
pub fn nudge(
    frames: &mut Frames,
    index: usize,
    from: f64,
    to: f64,
    by: f64,
) -> Result<(), EditError> {
    if !(from.is_finite() && to.is_finite() && by.is_finite()) {
        return Err(EditError::NotANumber);
    }
    if !(0.0..=1.0).contains(&from) || !(0.0..=1.0).contains(&to) || by.abs() > 2.0 {
        return Err(EditError::OutOfRange);
    }
    let range = span(from, to);
    if range.is_empty() {
        return Err(EditError::OutOfRange);
    }
    let mut values = frames.frame_f64(index).ok_or(EditError::NoSuchFrame)?;
    for value in &mut values[range] {
        *value = (*value + by).clamp(-1.0, 1.0);
    }
    frames.write(index, &values)
}

/// ⛔ **A frame drawn freehand**: the face's own samples, [`FRAME`] of them, held to full scale.
///
/// # Errors
///
/// [`EditError::NoSuchFrame`], [`EditError::WrongLength`], [`EditError::NotANumber`].
pub fn freehand(frames: &mut Frames, index: usize, samples: &[f32]) -> Result<(), EditError> {
    if samples.len() != FRAME {
        return Err(EditError::WrongLength);
    }
    if samples.iter().any(|value| !value.is_finite()) {
        return Err(EditError::NotANumber);
    }
    if index >= frames.count() {
        return Err(EditError::NoSuchFrame);
    }
    let values: Vec<f64> = samples
        .iter()
        .map(|value| f64::from(value.clamp(-1.0, 1.0)))
        .collect();
    frames.write(index, &values)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(frames: &Frames, x: f64) -> f64 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = (x * FRAME as f64) as usize;
        f64::from(frames.frame(0).expect("a frame")[n])
    }

    #[test]
    fn three_points_make_a_triangle_and_curves_bend_its_sides() {
        let path = Path {
            nodes: vec![Node::at(0.0, -1.0), Node::at(0.5, 1.0)],
        };
        let mut frames = Frames::silent(1);
        draw(&mut frames, 0, &path, Mirror::None).expect("a path");
        assert!((value(&frames, 0.25) - 0.0).abs() < 1e-6);
        assert!((value(&frames, 0.5) - 1.0).abs() < 1e-6);
        // The last point's segment wraps round to the first.
        assert!((value(&frames, 0.75) - 0.0).abs() < 1e-6);
        assert!(frames.is_key(0));
        // Bent up, the rise starts slow: under the straight line at its middle.
        let mut bent = path.clone();
        bent.nodes[0].curve = 0.8;
        draw(&mut frames, 0, &bent, Mirror::None).expect("a path");
        assert!(value(&frames, 0.25) < -0.5);
        bent.nodes[0].curve = -0.8;
        draw(&mut frames, 0, &bent, Mirror::None).expect("a path");
        assert!(value(&frames, 0.25) > 0.5);
        assert!((bend(0.0, 0.7)).abs() < 1e-12 && (bend(1.0, -0.7) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn held_and_smooth_segments_do_what_they_say() {
        let mut path = Path {
            nodes: vec![Node::at(0.0, 0.5), Node::at(0.5, -0.5)],
        };
        path.nodes[0].segment = Segment::Hold;
        let mut frames = Frames::silent(1);
        draw(&mut frames, 0, &path, Mirror::None).expect("a path");
        assert!((value(&frames, 0.4) - 0.5).abs() < 1e-6);
        path.nodes[0].segment = Segment::Smooth;
        draw(&mut frames, 0, &path, Mirror::None).expect("a path");
        assert!(value(&frames, 0.25).abs() < 1e-6);
        assert!(value(&frames, 0.05) > 0.45);
        // One point is a flat line.
        let flat = Path {
            nodes: vec![Node::at(0.3, 0.2)],
        };
        let rendered = render(&flat, Mirror::None).expect("a path");
        assert!(rendered.iter().all(|v| (v - 0.2).abs() < 1e-12));
    }

    #[test]
    fn a_bad_drawing_is_refused() {
        for nodes in [
            vec![],
            vec![Node::at(0.5, 0.0), Node::at(0.2, 0.0)],
            vec![Node::at(1.5, 0.0)],
            vec![Node::at(0.5, 2.0)],
            vec![Node::at(f64::NAN, 0.0)],
            vec![Node::at(0.0, 0.0); MAX_NODES + 1],
        ] {
            assert_eq!(
                render(&Path { nodes }, Mirror::None),
                Err(EditError::BadPath)
            );
        }
        let mut frames = Frames::silent(1);
        let ok = Path {
            nodes: vec![Node::at(0.0, 0.0)],
        };
        assert_eq!(
            draw(&mut frames, 3, &ok, Mirror::None),
            Err(EditError::NoSuchFrame)
        );
    }

    #[test]
    fn a_mirrored_drawing_is_even_and_an_inverted_one_odd() {
        let path = Path {
            nodes: vec![Node::at(0.0, 0.0), Node::at(0.2, 0.9), Node::at(0.5, 0.3)],
        };
        let even = render(&path, Mirror::Mirrored).expect("a path");
        let odd = render(&path, Mirror::Inverted).expect("a path");
        for n in 1..FRAME {
            assert_eq!(even[n], even[FRAME - n], "{n}");
            assert_eq!(odd[n], -odd[FRAME - n], "{n}");
        }
        // The first half is as drawn.
        let plain = render(&path, Mirror::None).expect("a path");
        assert_eq!(&even[..FRAME / 2], &plain[..FRAME / 2]);
    }

    #[test]
    fn each_grid_tool_paints_its_shape() {
        let stroke = |tool| Stroke {
            from: 0.25,
            to: 0.75,
            tool,
            height: 0.5,
            grid: None,
            mirror: Mirror::None,
            seed: 1,
        };
        let check = |tool, at: f64, want: f64| {
            let mut frames = Frames::silent(1);
            paint(&mut frames, 0, &stroke(tool)).expect("in range");
            assert!(
                (value(&frames, at) - want).abs() < 1e-3,
                "{tool:?} at {at}: {}",
                value(&frames, at)
            );
            // Outside the stretch nothing moved.
            assert_eq!(value(&frames, 0.1), 0.0);
            assert_eq!(value(&frames, 0.9), 0.0);
        };
        check(Tool::Flat, 0.4, 0.5);
        check(Tool::Sine, 0.375, 0.5);
        check(Tool::HalfSine, 0.5, 0.5);
        check(Tool::QuarterRise, 0.25, 0.0);
        check(Tool::QuarterFall, 0.25, 0.5);
        check(Tool::SlopeUp, 0.5, 0.0);
        check(Tool::SlopeDown, 0.25, 0.5);
        // Noise stays within its height and a seed paints it the same twice.
        let (mut one, mut two) = (Frames::silent(1), Frames::silent(1));
        paint(&mut one, 0, &stroke(Tool::Noise)).expect("in range");
        paint(&mut two, 0, &stroke(Tool::Noise)).expect("in range");
        assert_eq!(one, two);
        assert!(one.samples().iter().all(|v| v.abs() <= 0.5));
        assert!(one.samples().iter().any(|v| v.abs() > 0.1));
    }

    #[test]
    fn a_grid_snaps_the_stroke_and_a_mirror_paints_it_twice() {
        let mut frames = Frames::silent(1);
        let stroke = Stroke {
            from: 0.13,
            to: 0.24,
            tool: Tool::Flat,
            height: 0.62,
            grid: Some(Grid {
                columns: 8,
                rows: 4,
            }),
            mirror: Mirror::Inverted,
            seed: 0,
        };
        paint(&mut frames, 0, &stroke).expect("in range");
        // Snapped: 0.125 ..< 0.25 at a height of 0.5.
        assert!((value(&frames, 0.126) - 0.5).abs() < 1e-6);
        assert_eq!(value(&frames, 0.26), 0.0);
        // Mirrored upside down onto 0.75 ..< 0.875.
        assert!((value(&frames, 0.8) + 0.5).abs() < 1e-6);
        let backwards = Stroke {
            from: 0.6,
            to: 0.2,
            ..stroke
        };
        assert_eq!(
            paint(&mut frames, 0, &backwards),
            Err(EditError::OutOfRange)
        );
        let nan = Stroke {
            height: f64::NAN,
            ..stroke
        };
        assert_eq!(paint(&mut frames, 0, &nan), Err(EditError::NotANumber));
    }

    #[test]
    fn a_nudge_moves_a_stretch_and_freehand_samples_are_held_to_full_scale() {
        let mut frames = Frames::silent(1);
        nudge(&mut frames, 0, 0.5, 1.0, 0.3).expect("in range");
        assert!((value(&frames, 0.6) - 0.3).abs() < 1e-6);
        assert_eq!(value(&frames, 0.4), 0.0);
        nudge(&mut frames, 0, 0.5, 1.0, 1.5).expect("in range");
        assert_eq!(value(&frames, 0.6), 1.0);
        assert_eq!(
            nudge(&mut frames, 0, 0.5, 1.0, 3.0),
            Err(EditError::OutOfRange)
        );
        let mut drawn = vec![0.25_f32; FRAME];
        drawn[3] = 4.0;
        freehand(&mut frames, 0, &drawn).expect("whole");
        assert_eq!(frames.frame(0).expect("a frame")[3], 1.0);
        assert_eq!(frames.frame(0).expect("a frame")[4], 0.25);
        assert_eq!(
            freehand(&mut frames, 0, &drawn[..9]),
            Err(EditError::WrongLength)
        );
        drawn[0] = f32::NAN;
        assert_eq!(freehand(&mut frames, 0, &drawn), Err(EditError::NotANumber));
    }
}
