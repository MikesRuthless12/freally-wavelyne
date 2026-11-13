//! ⛔⛔ **`Wavelyne Shaper`'s curves** — the drawn line every shaper plays, and the table the audio
//! thread reads it from (TASK-649).
//!
//! A curve is up to [`MAX_POINTS`] points across one cycle (`x` 0 → 1, `y` 0 → 1), and **each
//! segment is shaped by the point it runs to**: a bow by its tension, an S, a hold, a power law,
//! stairs, smooth stairs, a pulse train, a wave or a half-sine arc. Two points at one `x` are a
//! jump.
//!
//! ## ⛔ The audio thread reads a table, never the points
//!
//! [`Table::fill`] samples the curve at [`TABLE_SIZE`] cells off the audio thread (`load_state`,
//! the factory shapes at construction) and keeps **every jump exactly**: a cell a jump falls in
//! remembers where and between which two levels, so a vertical step in a 32-bar curve is a step,
//! not a 23 ms ramp ([`Table::read`]). A curve the producer edits is a new set of tables, swapped
//! in whole by `load_state`; the old one is dropped there, off the audio thread.
//!
//! ⚠ **The segment math is `crate::contour`'s** for the three shapes it has (a bow, an S, a step):
//! one curve law in the crate, never a second.

use serde::{Deserialize, Serialize};

use crate::contour::{self, Bend};

/// The most points one curve holds.
pub const MAX_POINTS: usize = 64;
/// ⛔ How many cells a table samples a cycle at.
pub const TABLE_SIZE: usize = 2048;
/// The most jumps a table keeps exactly; past it a jump is the one-cell ramp the table draws.
pub const MAX_JUMPS: usize = 64;

/// ⛔ **How a segment runs from the point before to its own point.** Spelled across the seam in
/// camelCase, as the state block writes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Segment {
    /// A bow by the tension: −1 fast then slow, 0 straight, 1 slow then fast.
    #[default]
    Curve,
    /// Eased at both ends, more as the tension grows.
    SCurve,
    /// Held at the level before, then a jump at its own point.
    Hold,
    /// `t^p`, the power `p` from ⅛ (tension −1) to 8 (tension 1), straight at 0 — a tape stop's
    /// even slow-down is ⅓ (a square law).
    Power,
    /// 2 to 16 even steps (by the tension).
    Stairs,
    /// The same steps, each eased in.
    SmoothStairs,
    /// 1 to 16 square pulses between the two levels (by the tension).
    Pulse,
    /// 1 to 8 cosine swells, odd half-cycles so it lands on its point (by the tension).
    Wave,
    /// The straight line plus a half-sine arc, bulging up (tension > 0) or down.
    HalfSine,
}

impl Segment {
    /// Every shape, in the editor's order.
    pub const ALL: [Self; 9] = [
        Self::Curve,
        Self::SCurve,
        Self::Hold,
        Self::Power,
        Self::Stairs,
        Self::SmoothStairs,
        Self::Pulse,
        Self::Wave,
        Self::HalfSine,
    ];
}

/// ⛔ **One point**: where in the cycle, how high, and how the segment that ends here runs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    /// Across the cycle, 0 to 1.
    pub x: f32,
    /// Up the graph, 0 to 1.
    pub y: f32,
    /// −1 to 1: the bend, or the count, of the segment ending here.
    #[serde(default)]
    pub tension: f32,
    /// The segment ending here.
    #[serde(default)]
    pub segment: Segment,
}

impl Point {
    /// A straight segment to (`x`, `y`).
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            tension: 0.0,
            segment: Segment::Curve,
        }
    }

    /// A shaped segment to (`x`, `y`).
    #[must_use]
    pub const fn shaped(x: f32, y: f32, segment: Segment, tension: f32) -> Self {
        Self {
            x,
            y,
            tension,
            segment,
        }
    }
}

/// ⛔ **A drawn curve** — `Copy`, its points in a fixed array, so a shaper's curves can be held and
/// edited without an allocator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    /// The points, `count` of them used.
    points: [Point; MAX_POINTS],
    /// How many.
    count: u8,
}

/// A count of 1 to `high` from `low`, by a tension of −1 to 1.
fn count_of(tension: f32, low: f64, high: f64) -> f64 {
    let travel = (f64::from(tension.clamp(-1.0, 1.0)) + 1.0) * 0.5;
    travel.mul_add(high - low, low).round()
}

/// ⛔ **How far along a segment of `segment` (with `tension`) `t` is**, 0 → 1 — the one segment
/// law, read by the table and by every edit.
#[must_use]
pub fn fraction(segment: Segment, tension: f32, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    match segment {
        Segment::Curve | Segment::SCurve | Segment::Hold => {
            let bend = match segment {
                Segment::SCurve => Bend::SCurve,
                Segment::Hold => Bend::Step,
                _ => Bend::Tension,
            };
            let point = contour::Point {
                time: 0.0,
                level: 0.0,
                tension: tension.clamp(-1.0, 1.0),
                bend,
            };
            #[allow(clippy::cast_possible_truncation)]
            let at = t as f32;
            f64::from(contour::bent(&point, contour::tension_curve(tension), at))
        }
        Segment::Power => t.powf((3.0 * f64::from(tension.clamp(-1.0, 1.0))).exp2()),
        Segment::Stairs => {
            let n = count_of(tension, 2.0, 16.0);
            if t >= 1.0 {
                1.0
            } else {
                (t * n).floor() / n
            }
        }
        Segment::SmoothStairs => {
            let n = count_of(tension, 2.0, 16.0);
            if t >= 1.0 {
                return 1.0;
            }
            let k = (t * n).floor();
            let u = t.mul_add(n, -k);
            (u * u).mul_add(-2.0f64.mul_add(u, -3.0), k) / n
        }
        Segment::Pulse => {
            let n = count_of(tension, 1.0, 16.0);
            if t >= 1.0 || (t * n).fract() >= 0.5 {
                1.0
            } else {
                0.0
            }
        }
        Segment::Wave => {
            let half_cycles = 2.0f64.mul_add(count_of(tension, 1.0, 8.0), -1.0);
            0.5f64.mul_add(-(core::f64::consts::PI * half_cycles * t).cos(), 0.5)
        }
        Segment::HalfSine => {
            f64::from(tension.clamp(-1.0, 1.0)).mul_add((core::f64::consts::PI * t).sin(), t)
        }
    }
}

impl Curve {
    /// ⛔ **A curve from points — whole, or `None`.** At least one point, at most [`MAX_POINTS`];
    /// every number finite, `x` and `y` within 0 → 1 and the tension within −1 → 1; `x` never
    /// falling; and never three points at one `x` (a jump has two ends, not three). ⚠ The points
    /// arrive from a project file or a peer, so anything else is refused, not repaired.
    #[must_use]
    pub fn from_points(points: &[Point]) -> Option<Self> {
        if points.is_empty() || points.len() > MAX_POINTS {
            return None;
        }
        let sound = |p: &Point| {
            p.x.is_finite()
                && p.y.is_finite()
                && p.tension.is_finite()
                && (0.0..=1.0).contains(&p.x)
                && (0.0..=1.0).contains(&p.y)
                && (-1.0..=1.0).contains(&p.tension)
        };
        if !points.iter().all(sound) {
            return None;
        }
        if points.windows(2).any(|pair| pair[1].x < pair[0].x) {
            return None;
        }
        if points.windows(3).any(|three| three[0].x == three[2].x) {
            return None;
        }
        let mut curve = Self {
            points: [Point::new(0.0, 0.0); MAX_POINTS],
            count: 0,
        };
        curve.points[..points.len()].copy_from_slice(points);
        #[allow(clippy::cast_possible_truncation)]
        let count = points.len() as u8;
        curve.count = count;
        Some(curve)
    }

    /// ⛔ A level line at `y` — what an undrawn lane plays.
    #[must_use]
    pub fn flat(y: f32) -> Self {
        let y = y.clamp(0.0, 1.0);
        let mut curve = Self {
            points: [Point::new(0.0, 0.0); MAX_POINTS],
            count: 2,
        };
        curve.points[0] = Point::new(0.0, y);
        curve.points[1] = Point::new(1.0, y);
        curve
    }

    /// The points, in order.
    #[must_use]
    pub fn points(&self) -> &[Point] {
        &self.points[..usize::from(self.count)]
    }

    /// ⛔ **The curve's level at `x`** — exactly, from the points (a jump answers the level after
    /// it). ⚠ Before the first point the curve holds the first level; after the last, the last.
    #[must_use]
    pub fn value_at(&self, x: f64) -> f64 {
        let points = self.points();
        let first = points[0];
        if x < f64::from(first.x) {
            return f64::from(first.y);
        }
        let mut at = 0;
        while at + 1 < points.len() && f64::from(points[at + 1].x) <= x {
            at += 1;
        }
        if at + 1 >= points.len() {
            return f64::from(points[at].y);
        }
        let (a, b) = (points[at], points[at + 1]);
        let (x0, x1) = (f64::from(a.x), f64::from(b.x));
        let t = (x - x0) / (x1 - x0);
        let f = fraction(b.segment, b.tension, t);
        f64::from(b.y - a.y)
            .mul_add(f, f64::from(a.y))
            .clamp(0.0, 1.0)
    }

    /// ⛔ **Every jump the curve makes**, left to right: where (`x`), the level just before and the
    /// level after — a vertical pair of points, and the steps inside a hold, a staircase or a
    /// pulse train. ⚠ Only real jumps: equal levels either side are not one.
    pub fn for_each_jump(&self, mut each: impl FnMut(f64, f64, f64)) {
        let points = self.points();
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (x0, x1) = (f64::from(a.x), f64::from(b.x));
            let (y0, y1) = (f64::from(a.y), f64::from(b.y));
            let mut emit = |x: f64, before: f64, after: f64| {
                if (before - after).abs() > 1e-9 {
                    each(x, before, after);
                }
            };
            if x1 <= x0 {
                emit(x0, y0, y1);
                continue;
            }
            let at = |t: f64| (x1 - x0).mul_add(t, x0);
            let level = |f: f64| (y1 - y0).mul_add(f, y0).clamp(0.0, 1.0);
            match b.segment {
                Segment::Hold => emit(x1, y0, y1),
                Segment::Stairs => {
                    let n = count_of(b.tension, 2.0, 16.0);
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let steps = n as u32;
                    for k in 1..steps {
                        let k = f64::from(k);
                        emit(at(k / n), level((k - 1.0) / n), level(k / n));
                    }
                    emit(x1, level((n - 1.0) / n), y1);
                }
                Segment::Pulse => {
                    let n = count_of(b.tension, 1.0, 16.0);
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let pulses = n as u32;
                    for j in 0..pulses {
                        let j = f64::from(j);
                        if j > 0.0 {
                            emit(at(j / n), y1, y0);
                        }
                        emit(at((j + 0.5) / n), y0, y1);
                    }
                }
                _ => {}
            }
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // The edits — each a new curve, so the face's undo is the old one kept.
    // ─────────────────────────────────────────────────────────────────────────

    /// The same curve upside down.
    #[must_use]
    pub fn flipped_level(&self) -> Self {
        let mut out = *self;
        for point in &mut out.points[..usize::from(self.count)] {
            point.y = 1.0 - point.y;
        }
        out
    }

    /// ⛔ **The same curve backwards in time.** ⚠ A segment's shape belongs to the point it runs
    /// to, so each shape moves to the other end of its segment, and a bow's tension turns over
    /// (a fast-then-slow bow played backwards is slow then fast).
    #[must_use]
    pub fn flipped_time(&self) -> Self {
        let points = self.points();
        let n = points.len();
        let mut out = *self;
        for (k, slot) in out.points[..n].iter_mut().enumerate() {
            let source = points[n - 1 - k];
            *slot = Point::new(1.0 - source.x, source.y);
        }
        for k in 1..n {
            // The segment q[k−1] → q[k] was p[n−k] → p[n−k−1]'s, owned by p[n−k].
            let owner = points[n - k];
            out.points[k].segment = owner.segment;
            out.points[k].tension = match owner.segment {
                Segment::Curve | Segment::Power | Segment::HalfSine => -owner.tension,
                _ => owner.tension,
            };
        }
        out
    }

    /// ⛔ **Double or triple time** (`times` of 2 or 3, or more): the whole curve squeezed into
    /// `1/times` of the cycle and played `times` over. `None` when it would need more than
    /// [`MAX_POINTS`].
    #[must_use]
    pub fn repeated(&self, times: usize) -> Option<Self> {
        let points = self.points();
        if times == 0 || points.len() * times > MAX_POINTS {
            return None;
        }
        let mut out: [Point; MAX_POINTS] = [Point::new(0.0, 0.0); MAX_POINTS];
        let mut count = 0;
        #[allow(clippy::cast_precision_loss)]
        let width = 1.0 / times as f32;
        for copy in 0..times {
            #[allow(clippy::cast_precision_loss)]
            let start = copy as f32 * width;
            for point in points {
                out[count] = Point {
                    x: point.x.mul_add(width, start).min(1.0),
                    ..*point
                };
                count += 1;
            }
        }
        Self::from_points(&out[..count])
    }

    /// ⛔ **Nudged along the cycle by `dx`**, wrapping round: what leaves one end comes in at the
    /// other, with a point placed at each edge so the curve is the same curve moved.
    #[must_use]
    pub fn shifted(&self, dx: f64) -> Option<Self> {
        let dx = dx.rem_euclid(1.0);
        let points = self.points();
        if dx == 0.0 || points.len() + 2 > MAX_POINTS {
            return Some(*self);
        }
        #[allow(clippy::cast_possible_truncation)]
        let edge = self.value_at(1.0 - dx) as f32;
        let mut moved: [Point; MAX_POINTS] = [Point::new(0.0, 0.0); MAX_POINTS];
        let mut count = 0;
        moved[count] = Point::new(0.0, edge);
        count += 1;
        let mut wrapped: [Point; MAX_POINTS] = [Point::new(0.0, 0.0); MAX_POINTS];
        let mut later = 0;
        for point in points {
            #[allow(clippy::cast_possible_truncation)]
            let x = (f64::from(point.x) + dx) as f32;
            if x < 1.0 {
                wrapped[later] = Point { x, ..*point };
                later += 1;
            } else {
                moved[count] = Point {
                    x: x - 1.0,
                    ..*point
                };
                count += 1;
            }
        }
        // ⚠ The wrapped part (points that crossed the end) comes first, then the rest.
        let tail = Point::new(1.0, edge);
        let mut all: [Point; MAX_POINTS] = [Point::new(0.0, 0.0); MAX_POINTS];
        let mut total = 0;
        for (slot, point) in all.iter_mut().zip(
            moved[..count]
                .iter()
                .chain(&wrapped[..later])
                .chain([&tail]),
        ) {
            *slot = *point;
            total += 1;
        }
        all[..total].sort_by(|a, b| a.x.total_cmp(&b.x));
        Self::from_points(&all[..total]).or(Some(*self))
    }

    /// ⛔ **Every point moved to the nearest of `grid` lines** across the cycle; a third point
    /// landing on one line is dropped.
    #[must_use]
    pub fn quantised(&self, grid: usize) -> Option<Self> {
        if grid == 0 {
            return None;
        }
        #[allow(clippy::cast_precision_loss)]
        let lines = grid as f32;
        let mut out: [Point; MAX_POINTS] = [Point::new(0.0, 0.0); MAX_POINTS];
        let mut count = 0;
        for point in self.points() {
            let x = ((point.x * lines).round() / lines).clamp(0.0, 1.0);
            if count >= 2 && out[count - 1].x == x && out[count - 2].x == x {
                out[count - 1] = Point { x, ..*point };
                continue;
            }
            out[count] = Point { x, ..*point };
            count += 1;
        }
        Self::from_points(&out[..count])
    }

    /// The levels scaled by `factor` about `about` (0 → 1), clamped to the graph.
    #[must_use]
    pub fn scaled(&self, factor: f32, about: f32) -> Self {
        let mut out = *self;
        for point in &mut out.points[..usize::from(self.count)] {
            point.y = ((point.y - about).mul_add(factor, about)).clamp(0.0, 1.0);
        }
        out
    }

    /// ⛔ **Normalised**: the levels stretched so the lowest point is at the bottom and the highest
    /// at the top. A level line stays where it is.
    #[must_use]
    pub fn normalised(&self) -> Self {
        let points = self.points();
        let low = points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        let high = points.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
        if high - low <= f32::EPSILON {
            return *self;
        }
        let mut out = *self;
        for point in &mut out.points[..usize::from(self.count)] {
            point.y = ((point.y - low) / (high - low)).clamp(0.0, 1.0);
        }
        out
    }

    /// ⛔ **Every segment eased** — the editor's *all points smooth*.
    #[must_use]
    pub fn smoothed(&self) -> Self {
        let mut out = *self;
        for point in &mut out.points[..usize::from(self.count)] {
            point.segment = Segment::SCurve;
            point.tension = 0.0;
        }
        out
    }

    /// ⛔ **Randomised from `seed`** — every level moved by up to `amount` (0 → 1) either way,
    /// and, unless `heights_only`, every bow too. ⚠ Seeded: the same seed moves the same points
    /// the same way, on every machine.
    #[must_use]
    pub fn randomised(&self, seed: u64, amount: f32, heights_only: bool) -> Self {
        let mut draw = crate::rng::stream(seed, "fx/shaper/randomise");
        let amount = amount.clamp(0.0, 1.0);
        let mut out = *self;
        for point in &mut out.points[..usize::from(self.count)] {
            #[allow(clippy::cast_possible_truncation)]
            let nudge = draw.bipolar() as f32;
            point.y = nudge.mul_add(amount, point.y).clamp(0.0, 1.0);
            if !heights_only {
                #[allow(clippy::cast_possible_truncation)]
                let bend = draw.bipolar() as f32;
                point.tension = bend.mul_add(amount, point.tension).clamp(-1.0, 1.0);
            }
        }
        out
    }

    /// ⛔ **Fewer points** — each inside point whose removal moves the curve at it by less than
    /// `tolerance` (0 → 1) is dropped, one at a time, left to right.
    #[must_use]
    pub fn decimated(&self, tolerance: f64) -> Self {
        let mut current = *self;
        let mut at = 1;
        while at + 1 < usize::from(current.count) {
            let points = current.points();
            let mut fewer: [Point; MAX_POINTS] = [Point::new(0.0, 0.0); MAX_POINTS];
            let mut count = 0;
            for (index, point) in points.iter().enumerate() {
                if index != at {
                    fewer[count] = *point;
                    count += 1;
                }
            }
            let removed = points[at];
            match Self::from_points(&fewer[..count]) {
                Some(candidate)
                    if (candidate.value_at(f64::from(removed.x)) - f64::from(removed.y)).abs()
                        < tolerance =>
                {
                    current = candidate;
                }
                _ => at += 1,
            }
        }
        current
    }
}

/// ⛔ One jump a table keeps exactly: where in its cell (0 → 1), and the two levels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Jump {
    /// Where in the cell.
    at: f32,
    /// The level just before.
    before: f32,
    /// The level after.
    after: f32,
}

/// ⛔⛔ **A curve as the audio thread reads it**: its level at every cell edge, and every jump
/// kept where it is. ⚠ About eleven kilobytes, so tables live in a boxed slice built off the audio
/// thread, never on the stack of `process`.
#[derive(Clone, Debug)]
pub struct Table {
    /// The level at each cell's edge, `x = i / TABLE_SIZE` (the level after a jump there).
    values: [f32; TABLE_SIZE + 1],
    /// Each cell's jump, as its index + 1 (0: none).
    cell_jump: [u8; TABLE_SIZE],
    /// The jumps.
    jumps: [Jump; MAX_JUMPS],
}

impl Table {
    /// ⛔ A table of a level line.
    #[must_use]
    pub fn flat(y: f32) -> Self {
        Self {
            values: [y.clamp(0.0, 1.0); TABLE_SIZE + 1],
            cell_jump: [0; TABLE_SIZE],
            jumps: [Jump::default(); MAX_JUMPS],
        }
    }

    /// ⛔ **The table of `curve`**, in place. Off the audio thread: two thousand evaluations.
    pub fn fill(&mut self, curve: &Curve) {
        #[allow(clippy::cast_precision_loss)]
        let cells = TABLE_SIZE as f64;
        for (index, value) in self.values.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let level = curve.value_at(index as f64 / cells) as f32;
            *value = level;
        }
        self.cell_jump.fill(0);
        let mut count = 0;
        let (cell_jump, jumps) = (&mut self.cell_jump, &mut self.jumps);
        curve.for_each_jump(|x, before, after| {
            if count >= MAX_JUMPS || x <= 0.0 || x > 1.0 {
                return;
            }
            let position = x * cells;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let mut cell = position.floor() as usize;
            #[allow(clippy::cast_precision_loss)]
            let mut at = position - cell as f64;
            // ⚠ A jump ON a cell's edge belongs to the cell before it, at its end: the edge's
            // stored level is already the level after.
            if at == 0.0 && cell > 0 {
                cell -= 1;
                at = 1.0;
            }
            if cell >= TABLE_SIZE || cell_jump[cell] != 0 {
                return;
            }
            #[allow(clippy::cast_possible_truncation)]
            let jump = Jump {
                at: at as f32,
                before: before as f32,
                after: after as f32,
            };
            jumps[count] = jump;
            count += 1;
            #[allow(clippy::cast_possible_truncation)]
            let index = count as u8;
            cell_jump[cell] = index;
        });
    }

    /// ⛔ **The table of `curve`.**
    #[must_use]
    pub fn of(curve: &Curve) -> Self {
        let mut table = Self::flat(0.0);
        table.fill(curve);
        table
    }

    /// ⛔⛔ **The level at `x` (0 → 1)** — the audio thread's read: a cell, and a straight line
    /// across it, or across the part of it either side of its jump. No allocation, no branch on
    /// the points.
    #[inline]
    #[must_use]
    pub fn read(&self, x: f64) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let position = x.clamp(0.0, 1.0) * TABLE_SIZE as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let cell = (position as usize).min(TABLE_SIZE - 1);
        #[allow(clippy::cast_precision_loss)]
        let frac = position - cell as f64;
        let (start, end) = (
            f64::from(self.values[cell]),
            f64::from(self.values[cell + 1]),
        );
        let jump = self.cell_jump[cell];
        if jump == 0 {
            return (end - start).mul_add(frac, start);
        }
        let Jump { at, before, after } = self.jumps[usize::from(jump) - 1];
        let at = f64::from(at);
        if frac < at {
            let u = if at > 0.0 { frac / at } else { 0.0 };
            (f64::from(before) - start).mul_add(u, start)
        } else {
            let u = if at < 1.0 {
                (frac - at) / (1.0 - at)
            } else {
                1.0
            };
            (end - f64::from(after)).mul_add(u, f64::from(after))
        }
    }
}
