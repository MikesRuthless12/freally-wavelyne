//! ⛔ **A drawn shape** — an LFO's drawn cycle, a two-dimensional path, a tracker's response
//! curve. Points joined by curved or stepped segments; data, built off the audio thread and read
//! on it as a pure function of where along it is.
//!
//! - **A point** sits at `t` (`0 ..= 1` along the shape) with a value `y` (`-1 ..= 1`) and, on a
//!   path, a horizontal `x`. The segment *after* it bends by its `curve` (`-1 ..= 1`; 0 is a
//!   straight line, positive starts fast, negative starts slow) or, stepped, holds its value
//!   until the next point.
//! - ⛔ **It passes through its points exactly**: read at a point's `t`, a shape answers that
//!   point's value bit for bit (TASK-669's Verify, `a_drawn_shape_reads_back_exactly`).
//! - **Cyclic** (an LFO, a path): the last point's segment runs to `t = 1` and arrives at the
//!   first point's value. **Open** (a tracker's curve): before the first point is the first
//!   value, after the last the last.
//!
//! - ⛔ **A point can ride a shape bus** (one of [`BUSES`], `Shape Bus 1–4`, modulation
//!   destinations): the bus's value moves it in level (a full bus the whole range) or in time (a
//!   full bus a quarter of the cycle, never past its neighbours, the first point never), so other
//!   sources reshape a drawn LFO as it plays ([`Shape::at_moved`]).
//!
//! ⚠ Untrusted when read from a patch: [`Shape::new`] refuses anything not sound, whole.

/// The most points one shape has.
pub const MAX_POINTS: usize = 64;

/// The bytes one point takes in the state blob.
pub const POINT_BYTES: usize = 17;

/// How many shape buses a point can ride.
pub const BUSES: usize = 4;

/// How far a full bus moves a point in time, of the cycle.
const BUS_TIME: f64 = 0.25;

/// ⛔ One point of a shape.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// Where along the shape, `0 ..= 1`.
    pub t: f32,
    /// A path's horizontal, `-1 ..= 1` (unused on a plain shape).
    pub x: f32,
    /// The value, `-1 ..= 1`.
    pub y: f32,
    /// How the segment after it bends, `-1 ..= 1`.
    pub curve: f32,
    /// Whether the segment after it holds its value (a step) rather than moving.
    pub step: bool,
    /// The shape bus it rides, 1 to [`BUSES`] (0: none).
    pub bus: u8,
    /// Whether its bus moves it in time (else in level).
    pub bus_time: bool,
}

impl Point {
    /// A point at `t` with value `y`, a straight segment after it.
    #[must_use]
    pub const fn at(t: f32, y: f32) -> Self {
        Self {
            t,
            x: 0.0,
            y,
            curve: 0.0,
            step: false,
            bus: 0,
            bus_time: false,
        }
    }
}

/// Why a shape was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeError {
    /// More than [`MAX_POINTS`].
    TooMany,
    /// Fewer than two points.
    TooFew,
    /// A point before the one ahead of it, or the first not at `t = 0`.
    OutOfOrder,
    /// A number that is not a number in range.
    BadValue,
    /// The bytes do not divide into points.
    Truncated,
}

/// ⛔ **A segment's progress `u` (`0 ..= 1`) bent by `curve` (`-1 ..= 1`)**: straight at 0,
/// fast-then-slow above, slow-then-fast below — `(1 − e^(−ku)) / (1 − e^(−k))`, `k = 8·curve`.
/// ⚠ Exactly 0 at 0 and exactly 1 at 1.
#[must_use]
pub fn bend(u: f64, curve: f64) -> f64 {
    let k = 8.0 * curve.clamp(-1.0, 1.0);
    if k.abs() < 1e-6 || u <= 0.0 {
        return u.max(0.0);
    }
    if u >= 1.0 {
        return 1.0;
    }
    (1.0 - (-k * u).exp()) / (1.0 - (-k).exp())
}

/// The segment `t` falls in among `points`: its first point and the point it runs to (`t_end`,
/// `x`, `y`).
fn segment(points: &[Point], t: f64, cyclic: bool) -> Option<(Point, f64, f32, f32)> {
    let first = *points.first()?;
    let last = *points.last()?;
    // The last point at or before `t`.
    let at = points
        .partition_point(|point| f64::from(point.t) <= t)
        .saturating_sub(1);
    let from = points[at];
    match points.get(at + 1) {
        Some(next) => Some((from, f64::from(next.t), next.x, next.y)),
        None if cyclic => Some((last, 1.0, first.x, first.y)),
        None => Some((last, f64::from(last.t), last.x, last.y)),
    }
}

/// ⛔ `points`' value and horizontal at `t` (see [`Shape::at`]).
fn sample(points: &[Point], t: f64, cyclic: bool) -> (f64, f64) {
    if !t.is_finite() {
        return (0.0, 0.0);
    }
    let t = if cyclic {
        t - crate::warp::floor(t)
    } else {
        t.clamp(0.0, 1.0)
    };
    let Some((from, end, next_x, next_y)) = segment(points, t, cyclic) else {
        return (0.0, 0.0);
    };
    let (x0, y0) = (f64::from(from.x), f64::from(from.y));
    if from.step {
        return (y0, x0);
    }
    let width = end - f64::from(from.t);
    if width <= 0.0 {
        return (y0, x0);
    }
    let u = bend((t - f64::from(from.t)) / width, f64::from(from.curve));
    (
        (f64::from(next_y) - y0) * u + y0,
        (f64::from(next_x) - x0) * u + x0,
    )
}

/// ⛔ **A drawn shape**, its points in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    /// The points, `t` non-decreasing, the first at 0.
    points: Vec<Point>,
}

/// Whether `value` is a number in `low ..= high`.
fn within(value: f32, low: f32, high: f32) -> bool {
    value.is_finite() && (low..=high).contains(&value)
}

impl Shape {
    /// ⛔ **A shape of `points`**, refused whole if any is not sound: two to [`MAX_POINTS`],
    /// the first at `t = 0`, none before the one ahead of it, every number in range.
    ///
    /// # Errors
    ///
    /// The first thing that is not sound.
    pub fn new(points: Vec<Point>) -> Result<Self, ShapeError> {
        if points.len() > MAX_POINTS {
            return Err(ShapeError::TooMany);
        }
        if points.len() < 2 {
            return Err(ShapeError::TooFew);
        }
        for point in &points {
            if !within(point.t, 0.0, 1.0)
                || !within(point.x, -1.0, 1.0)
                || !within(point.y, -1.0, 1.0)
                || !within(point.curve, -1.0, 1.0)
                || usize::from(point.bus) > BUSES
            {
                return Err(ShapeError::BadValue);
            }
        }
        if points[0].t != 0.0 || points.windows(2).any(|pair| pair[1].t < pair[0].t) {
            return Err(ShapeError::OutOfOrder);
        }
        Ok(Self { points })
    }

    /// ⛔ A straight line from `(0, from)` to `(1, to)` — a tracker's curve before it is drawn.
    #[must_use]
    pub fn line(from: f32, to: f32) -> Self {
        Self {
            points: vec![Point::at(0.0, from), Point::at(1.0, to)],
        }
    }

    /// The points.
    #[must_use]
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// Whether nothing is drawn.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// ⛔ **The value and the path's horizontal at `t`** (`0 ..= 1`; cyclic wraps it, open
    /// clamps it). An empty shape is `(0, 0)`.
    #[must_use]
    pub fn at(&self, t: f64, cyclic: bool) -> (f64, f64) {
        sample(&self.points, t, cyclic)
    }

    /// Whether any point rides a shape bus.
    #[must_use]
    pub fn rides_buses(&self) -> bool {
        self.points.iter().any(|point| point.bus != 0)
    }

    /// ⛔ **As [`Self::at`], each bus-riding point moved by its bus** (`buses`, `-1 ..= 1`
    /// each): in level by the bus's value, or in time by a quarter cycle of it, kept between its
    /// neighbours (the first point stays at the start). The audio thread: the moved points are
    /// on the stack.
    #[must_use]
    pub fn at_moved(&self, t: f64, cyclic: bool, buses: &[f64; BUSES]) -> (f64, f64) {
        if !self.rides_buses() || buses.iter().all(|bus| *bus == 0.0) {
            return self.at(t, cyclic);
        }
        let mut moved = [Point::default(); MAX_POINTS];
        let count = self.points.len().min(MAX_POINTS);
        for (index, point) in self.points.iter().take(count).enumerate() {
            let mut point = *point;
            if let Some(amount) = usize::from(point.bus)
                .checked_sub(1)
                .and_then(|bus| buses.get(bus))
                .filter(|amount| amount.is_finite())
            {
                if !point.bus_time {
                    #[allow(clippy::cast_possible_truncation)]
                    let y = (f64::from(point.y) + amount).clamp(-1.0, 1.0) as f32;
                    point.y = y;
                } else if index > 0 {
                    let low = f64::from(moved[index - 1].t);
                    let high = self
                        .points
                        .get(index + 1)
                        .map_or(1.0, |next| f64::from(next.t));
                    #[allow(clippy::cast_possible_truncation)]
                    let t = (f64::from(point.t) + amount * BUS_TIME).clamp(low, high) as f32;
                    point.t = t;
                }
            }
            moved[index] = point;
        }
        sample(&moved[..count], t, cyclic)
    }

    /// The value at `t` (see [`Self::at`]).
    #[must_use]
    pub fn value(&self, t: f64, cyclic: bool) -> f64 {
        self.at(t, cyclic).0
    }

    /// ⛔ **A cycle drawn from a wavetable frame** (or any one-cycle samples): `points` evenly
    /// spaced points read from it, clamped to `-1 ..= 1`. Off the audio thread.
    #[must_use]
    pub fn from_samples(samples: &[f32], points: usize) -> Self {
        let count = points.clamp(2, MAX_POINTS);
        if samples.is_empty() {
            return Self::default();
        }
        let points = (0..count)
            .map(|index| {
                let t = index as f64 / count as f64;
                let place = t * samples.len() as f64;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let whole = place as usize;
                let fraction = place - whole as f64;
                let a = f64::from(samples[whole % samples.len()]);
                let b = f64::from(samples[(whole + 1) % samples.len()]);
                #[allow(clippy::cast_possible_truncation)]
                let y = ((b - a) * fraction + a).clamp(-1.0, 1.0) as f32;
                #[allow(clippy::cast_possible_truncation)]
                let t = t as f32;
                Point::at(t, y)
            })
            .collect();
        Self { points }
    }

    /// ⛔ **One cycle rendered as `length` samples** — an LFO shape dropped into a wavetable
    /// frame. Off the audio thread.
    #[must_use]
    pub fn render(&self, length: usize) -> Vec<f32> {
        (0..length)
            .map(|index| {
                #[allow(clippy::cast_possible_truncation)]
                let value = self.value(index as f64 / length.max(1) as f64, true) as f32;
                value
            })
            .collect()
    }

    /// ⛔ The shape as bytes: a count, then each point.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(1 + self.points.len() * POINT_BYTES);
        out.push(u8::try_from(self.points.len()).unwrap_or(0));
        for point in &self.points {
            for value in [point.t, point.x, point.y, point.curve] {
                out.extend_from_slice(&value.to_le_bytes());
            }
            // Bit 0 the step, bits 1–3 the bus, bit 4 whether it moves in time.
            out.push(
                u8::from(point.step) | (point.bus.min(7) << 1) | (u8::from(point.bus_time) << 4),
            );
        }
        out
    }

    /// ⛔ A shape from the front of `bytes`, and how many it took; refused whole if not sound.
    ///
    /// # Errors
    ///
    /// [`ShapeError::Truncated`] if the bytes end early, otherwise as [`Self::new`].
    pub fn decode(bytes: &[u8]) -> Result<(Self, usize), ShapeError> {
        let count = usize::from(*bytes.first().ok_or(ShapeError::Truncated)?);
        if count > MAX_POINTS {
            return Err(ShapeError::TooMany);
        }
        let length = 1 + count * POINT_BYTES;
        let body = bytes.get(1..length).ok_or(ShapeError::Truncated)?;
        let mut points = Vec::with_capacity(count);
        for chunk in body.chunks_exact(POINT_BYTES) {
            let f = |at: usize| {
                f32::from_le_bytes([chunk[at], chunk[at + 1], chunk[at + 2], chunk[at + 3]])
            };
            let flags = chunk[16];
            if flags >= 1 << 5 {
                return Err(ShapeError::BadValue);
            }
            points.push(Point {
                t: f(0),
                x: f(4),
                y: f(8),
                curve: f(12),
                step: flags & 1 != 0,
                bus: (flags >> 1) & 7,
                bus_time: flags & (1 << 4) != 0,
            });
        }
        Ok((Self::new(points)?, length))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn() -> Shape {
        Shape::new(vec![
            Point::at(0.0, -0.25),
            Point {
                curve: 0.6,
                ..Point::at(0.125, 0.9)
            },
            Point {
                step: true,
                ..Point::at(0.4, -0.7)
            },
            Point {
                curve: -0.3,
                ..Point::at(0.55, 0.3)
            },
            Point::at(0.8, 1.0),
        ])
        .expect("sound")
    }

    #[test]
    fn a_drawn_shape_reads_back_exactly() {
        // ⛔ TASK-669's Verify: read at each point, the shape answers that point bit for bit;
        // between two straight points, the straight line; a step holds; the last runs home.
        let shape = drawn();
        for point in shape.points() {
            assert_eq!(
                shape.value(f64::from(point.t), true).to_bits(),
                f64::from(point.y).to_bits()
            );
        }
        // A straight segment: 0.8 → 1.0 (to the first, −0.25) half way along.
        let half = (0.8_f32 as f64 + 1.0) / 2.0;
        assert!((shape.value(half, true) - (1.0 + -0.25) / 2.0).abs() < 1e-6);
        // The step holds −0.7 all the way to 0.55.
        assert_eq!(shape.value(0.54, true), f64::from(-0.7_f32));
        // A positive curve is past half way at half its time.
        let mid = (0.125 + 0.4) / 2.0;
        let straight = (f64::from(0.9_f32) + f64::from(-0.7_f32)) / 2.0;
        assert!(shape.value(mid, true) < straight);
        // Cyclic: a cycle on is the same place.
        assert_eq!(shape.value(1.3, true), shape.value(0.3, true));
        // Its bytes round-trip bit for bit.
        let bytes = shape.encode();
        assert_eq!(Shape::decode(&bytes), Ok((shape.clone(), bytes.len())));
    }

    #[test]
    fn an_open_curve_holds_its_ends_and_a_path_moves_in_two() {
        let curve = Shape::new(vec![Point::at(0.0, 0.2), Point::at(0.5, 0.8)]).expect("sound");
        assert_eq!(curve.value(-1.0, false), f64::from(0.2_f32));
        assert_eq!(curve.value(0.9, false), f64::from(0.8_f32));
        let path = Shape::new(vec![
            Point {
                x: -1.0,
                ..Point::at(0.0, 0.0)
            },
            Point {
                x: 1.0,
                ..Point::at(0.5, 1.0)
            },
        ])
        .expect("sound");
        let (y, x) = path.at(0.25, true);
        assert!((x - 0.0).abs() < 1e-9 && (y - 0.5).abs() < 1e-9);
        let (y, x) = path.at(0.75, true);
        assert!((x - 0.0).abs() < 1e-9 && (y - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_hostile_shape_is_refused_whole() {
        assert_eq!(Shape::new(vec![]), Err(ShapeError::TooFew));
        assert_eq!(
            Shape::new(vec![Point::at(0.1, 0.0), Point::at(0.2, 0.0)]),
            Err(ShapeError::OutOfOrder)
        );
        assert_eq!(
            Shape::new(vec![
                Point::at(0.0, 0.0),
                Point::at(0.6, 0.0),
                Point::at(0.5, 0.0)
            ]),
            Err(ShapeError::OutOfOrder)
        );
        assert_eq!(
            Shape::new(vec![Point::at(0.0, f32::NAN), Point::at(1.0, 0.0)]),
            Err(ShapeError::BadValue)
        );
        assert_eq!(
            Shape::new(vec![Point::at(0.0, 2.0), Point::at(1.0, 0.0)]),
            Err(ShapeError::BadValue)
        );
        assert_eq!(
            Shape::new(vec![Point::default(); MAX_POINTS + 1]),
            Err(ShapeError::TooMany)
        );
        let bytes = drawn().encode();
        for cut in 0..bytes.len() {
            assert!(Shape::decode(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        let mut flag = bytes.clone();
        flag[POINT_BYTES] = 0x20;
        assert_eq!(Shape::decode(&flag), Err(ShapeError::BadValue));
        // A bus this build does not have.
        let mut bus = bytes;
        bus[POINT_BYTES] = 5 << 1;
        assert_eq!(Shape::decode(&bus), Err(ShapeError::BadValue));
    }

    #[test]
    fn a_point_on_a_bus_moves_with_it_and_only_then() {
        // ⛔ Serum's LFO points moved by modulation: point 2 rides bus 1 in level, point 3 bus 2
        // in time.
        let shape = Shape::new(vec![
            Point::at(0.0, 0.0),
            Point {
                bus: 1,
                ..Point::at(0.25, 0.5)
            },
            Point {
                bus: 2,
                bus_time: true,
                ..Point::at(0.5, -0.5)
            },
            Point::at(0.75, 0.0),
        ])
        .expect("sound");
        assert!(shape.rides_buses());
        let still = [0.0; BUSES];
        assert_eq!(shape.at_moved(0.3, true, &still), shape.at(0.3, true));
        // Bus 1 at +0.4: the point reads 0.9 at its place.
        let up = [0.4, 0.0, 0.0, 0.0];
        assert!((shape.at_moved(0.25, true, &up).0 - 0.9).abs() < 1e-6);
        // Bus 2 at +0.4: the point a tenth of the cycle later (a quarter of 0.4).
        let late = [0.0, 0.4, 0.0, 0.0];
        assert!((shape.at_moved(0.6, true, &late).0 + 0.5).abs() < 1e-6);
        assert!(shape.at_moved(0.5, true, &late).0 > -0.5);
        // Never past its neighbour: a full bus can only take it to 0.75.
        let far = [0.0, 1.0, 0.0, 0.0];
        assert!((shape.at_moved(0.75, true, &far).0).abs() < 1e-6);
        // Its bytes keep the bus.
        let bytes = shape.encode();
        assert_eq!(Shape::decode(&bytes), Ok((shape, bytes.len())));
    }

    #[test]
    fn a_wavetable_frame_becomes_a_shape_and_a_shape_a_frame() {
        let frame: Vec<f32> = (0..2_048)
            .map(|n| {
                #[allow(clippy::cast_possible_truncation)]
                let value = (std::f64::consts::TAU * f64::from(n) / 2_048.0).sin() as f32;
                value
            })
            .collect();
        let shape = Shape::from_samples(&frame, 64);
        assert_eq!(shape.points().len(), 64);
        assert!((shape.value(0.25, true) - 1.0).abs() < 1e-6);
        let back = shape.render(2_048);
        let worst = back
            .iter()
            .zip(&frame)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        // Sixty-four straight segments of a sine: within 0.13 % of full scale.
        assert!(worst < 0.0013, "{worst}");
        assert!((bend(0.5, 0.0) - 0.5).abs() < 1e-12);
        assert_eq!(bend(1.0, 0.7), 1.0);
        assert!(bend(0.5, 0.5) > 0.5 && bend(0.5, -0.5) < 0.5);
    }
}
