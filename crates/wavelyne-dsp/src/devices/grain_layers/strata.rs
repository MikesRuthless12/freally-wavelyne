//! ⛔⛔ **THE COLUMN'S GEOMETRY** — the drill, its kernel, Erosion, Uplift, Fold, Fault and
//! the Unconformity (TASK-464; Freally Stratum's plan, A7 *"the kernel maths, fixed here so
//! tasks can implement it"*, FR-006–FR-012).
//!
//! Pure functions of numbers, and that is the design: the engine asks them per voice at every
//! control tick, and the face draws the very same column from the very same answers
//! (`section.fixture.json` holds the face's port to these).
//!
//! - **The column**: layers top to bottom, each its thickness less what erosion has worn off
//!   it. Boundaries `B₀ = 0, Bᵢ = Σⱼ<ᵢ tⱼ'`, centres `cᵢ`, half-heights `hᵢ = tᵢ'/2`, total `T`.
//! - **The drill's coordinate**: `z₀ = (drill + uplift)·T`, reflected into the column; folded,
//!   `z₁ = (1 − a)·z₀ + a·F(z₀)` with `F(z) = T·tri((count + 1)·z/T)`, `tri(v) = 1 − |1 − (v mod 2)|`
//!   (so `count` turning points); faulted, `z₂ = z₁ + throw·T` below the fault, clamped.
//! - **The weight**: `wᵢ = K((z₂ − cᵢ) / (width·T + ¼·hᵢ))`, the argument sharpened by
//!   `(1 + 19·sharpness)²`; normalised equal-power, equal-amplitude or not at all. ⛔ No dead
//!   zone: when every weight is under 10⁻⁶ the layer the drill is in (or the nearest) takes 1.
//! - **Erosion**: an effort worn from the top down, a layer costing its thickness times its
//!   hardness — so a layer starts wearing only once the layers above it are worn through.

/// How many layers.
pub const LAYERS: usize = super::controls::LAYERS;

/// How many kernel shapes.
pub const KERNELS: usize = 4;

/// ⛔ Under this a weight is nothing.
const NOTHING: f64 = 1e-6;

/// ⛔ **How far a layer's own half-height widens the kernel over it.** ⚠ A quarter: a whole one
/// (the first reading) kept a 2 % kernel a third of a layer wide, and its neighbours were heard at
/// a quarter of its weight — `a_narrow_kernel_on_one_layer_gives_the_others_almost_nothing`.
const BLEED: f64 = 0.25;

/// The kernel's shape — `controls::KERNELS`' order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kernel {
    /// `exp(−x²/2)`.
    #[default]
    Gaussian,
    /// `½(1 + cos πx)` inside `|x| < 1`.
    RaisedCosine,
    /// `1 − |x|` inside `|x| < 1`.
    Triangular,
    /// Flat inside `|x| < ½`, a cosine roll-off to `|x| = 1`.
    FlatTop,
}

impl Kernel {
    /// The shape a selector's index names.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::RaisedCosine,
            2 => Self::Triangular,
            3 => Self::FlatTop,
            _ => Self::Gaussian,
        }
    }

    /// ⛔ **`K(x)`.**
    #[must_use]
    pub fn at(self, x: f64) -> f64 {
        let x = x.abs();
        match self {
            Self::Gaussian => (-0.5 * x * x).exp(),
            Self::RaisedCosine => {
                if x < 1.0 {
                    0.5 * (1.0 + (core::f64::consts::PI * x).cos())
                } else {
                    0.0
                }
            }
            Self::Triangular => (1.0 - x).max(0.0),
            Self::FlatTop => {
                if x < 0.5 {
                    1.0
                } else if x < 1.0 {
                    0.5 * (1.0 + (core::f64::consts::PI * (x - 0.5) / 0.5).cos())
                } else {
                    0.0
                }
            }
        }
    }
}

/// How the weights are normalised — `controls::NORMALISATIONS`' order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Normalise {
    /// `gᵢ = wᵢ / √Σw²`: the sum of squares is one.
    #[default]
    EqualPower,
    /// `gᵢ = wᵢ / Σw`: the sum is one.
    EqualAmplitude,
    /// `gᵢ = wᵢ`.
    None,
}

impl Normalise {
    /// The normalisation a selector's index names.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::EqualAmplitude,
            2 => Self::None,
            _ => Self::EqualPower,
        }
    }
}

/// ⛔ **Where the column is cut and bent** — everything the drill's coordinate depends on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    /// The drill, `0.0` (top) `..= 1.0` (bottom).
    pub drill: f64,
    /// Uplift, `-1.0 ..= 1.0` of the column: positive brings deeper layers to the drill.
    pub uplift: f64,
    /// The fold's amount, `0.0 ..= 1.0`.
    pub fold: f64,
    /// How many turning points the fold makes, `1 ..= 4`.
    pub fold_count: u32,
    /// Where the fault cuts, `0.0 ..= 1.0` down the column.
    pub fault: f64,
    /// How far below it is thrown, `-1.0 ..= 1.0` of the column.
    pub throw: f64,
    /// The kernel.
    pub kernel: Kernel,
    /// How far it reaches, `0.02 ..= 1.0` of the column.
    pub width: f64,
    /// The unconformity's sharpness, `0.0 ..= 1.0`.
    pub sharpness: f64,
    /// How the weights are normalised.
    pub normalise: Normalise,
}

/// ⛔ **`tri(v) = 1 − |1 − (v mod 2)|`** — the fold's triangle, `0 → 1 → 0` over every two.
#[must_use]
pub fn tri(v: f64) -> f64 {
    1.0 - (1.0 - v.rem_euclid(2.0)).abs()
}

/// ⛔ **`x` reflected into `0 ..= total`** — a coordinate pushed past either end of the column
/// comes back off it, as a drill pushed through the floor of a fold would.
#[must_use]
pub fn reflect(x: f64, total: f64) -> f64 {
    if total <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let folded = x.rem_euclid(2.0 * total);
    if folded > total {
        2.0 * total - folded
    } else {
        folded
    }
}

/// ⛔ **The fold: `z₁ = (1 − a)·z₀ + a·T·tri((count + 1)·z₀/T)`.** ⚠ The identity at `a = 0`.
#[must_use]
pub fn fold(z: f64, total: f64, amount: f64, count: u32) -> f64 {
    if total <= 0.0 {
        return 0.0;
    }
    let turns = f64::from(count.clamp(1, 4) + 1);
    let folded = total * tri(turns * z / total);
    (1.0 - amount).mul_add(z, amount * folded)
}

/// ⛔ **The fault: everything below `fault·T` thrown by `throw·T`**, clamped into the column.
#[must_use]
pub fn fault(z: f64, total: f64, at: f64, throw: f64) -> f64 {
    let thrown = if z > at * total {
        throw.mul_add(total, z)
    } else {
        z
    };
    thrown.clamp(0.0, total.max(0.0))
}

/// ⛔ **The drill's coordinate, `z₂`**, in column units `0 ..= total`.
#[must_use]
pub fn coordinate(shape: &Shape, total: f64) -> f64 {
    if total <= 0.0 {
        return 0.0;
    }
    let z0 = reflect((shape.drill + shape.uplift) * total, total);
    let z1 = fold(z0, total, shape.fold.clamp(0.0, 1.0), shape.fold_count);
    fault(z1, total, shape.fault, shape.throw)
}

/// ⛔ **What erosion has worn off each layer** for an `effort`, in column units, worn from the
/// top: a layer costs its thickness times its hardness, and a layer is worn only once every one
/// above it is worn through. ⚠ A layer that is not there costs nothing and is skipped.
#[must_use]
pub fn eroded(
    thickness: &[f64; LAYERS],
    hardness: &[f64; LAYERS],
    present: &[bool; LAYERS],
    effort: f64,
) -> [f64; LAYERS] {
    let mut worn = [0.0; LAYERS];
    let mut left = effort.max(0.0);
    for index in 0..LAYERS {
        if !present[index] || left <= 0.0 {
            continue;
        }
        let hard = hardness[index].max(0.01);
        let whole = thickness[index].max(0.0);
        let cost = whole * hard;
        if left >= cost {
            worn[index] = whole;
            left -= cost;
        } else {
            worn[index] = left / hard;
            left = 0.0;
        }
    }
    worn
}

/// ⛔ **The column as it stands**: each present layer's boundaries, in column units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Column {
    /// Each layer's thickness now, worn — `0.0` for one not there.
    pub thickness: [f64; LAYERS],
    /// Where each layer starts, from the top.
    pub top: [f64; LAYERS],
    /// The whole column's height.
    pub total: f64,
}

impl Column {
    /// ⛔ **The column from each layer's thickness less what is worn.**
    #[must_use]
    pub fn of(thickness: &[f64; LAYERS], worn: &[f64; LAYERS], present: &[bool; LAYERS]) -> Self {
        let mut column = Self::default();
        let mut at = 0.0;
        for index in 0..LAYERS {
            column.top[index] = at;
            if present[index] {
                let left = (thickness[index] - worn[index]).max(0.0);
                column.thickness[index] = left;
                at += left;
            }
        }
        column.total = at;
        column
    }

    /// A layer's centre.
    #[must_use]
    pub fn centre(&self, index: usize) -> f64 {
        0.5f64.mul_add(self.thickness[index], self.top[index])
    }

    /// ⛔ The layer `z` lies in, or the nearest by centre — `None` for an empty column.
    #[must_use]
    pub fn at(&self, z: f64) -> Option<usize> {
        let mut nearest: Option<(usize, f64)> = None;
        for index in 0..LAYERS {
            let thick = self.thickness[index];
            if thick <= 0.0 {
                continue;
            }
            if z >= self.top[index] && z <= self.top[index] + thick {
                return Some(index);
            }
            let distance = (z - self.centre(index)).abs();
            if nearest.is_none_or(|(_, best)| distance < best) {
                nearest = Some((index, distance));
            }
        }
        nearest.map(|(index, _)| index)
    }
}

/// ⛔⛔ **EACH LAYER'S WEIGHT AT THE DRILL**, normalised — every layer not there, or worn
/// through, weighs nothing.
#[must_use]
pub fn weights(column: &Column, z: f64, shape: &Shape) -> [f64; LAYERS] {
    let mut raw = [0.0; LAYERS];
    if column.total <= 0.0 {
        return raw;
    }
    let sharpen = 19.0f64
        .mul_add(shape.sharpness.clamp(0.0, 1.0), 1.0)
        .powi(2);
    let reach = shape.width.clamp(0.02, 1.0) * column.total;
    let mut any = false;
    for (index, slot) in raw.iter_mut().enumerate() {
        let thick = column.thickness[index];
        if thick <= 0.0 {
            continue;
        }
        let x = (z - column.centre(index)) / ((0.5 * BLEED).mul_add(thick, reach));
        let weight = shape.kernel.at(x * sharpen);
        if weight >= NOTHING {
            any = true;
        }
        *slot = if weight >= NOTHING { weight } else { 0.0 };
    }
    // ⛔ No dead zone: the layer the drill is in takes it all.
    if !any {
        if let Some(index) = column.at(z) {
            raw[index] = 1.0;
        }
    }
    let norm = match shape.normalise {
        Normalise::EqualPower => raw.iter().map(|w| w * w).sum::<f64>().sqrt(),
        Normalise::EqualAmplitude => raw.iter().sum::<f64>(),
        Normalise::None => 1.0,
    };
    if norm > 0.0 {
        for weight in &mut raw {
            *weight /= norm;
        }
    }
    raw
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_present() -> [bool; LAYERS] {
        [true; LAYERS]
    }

    fn even_column(count: usize) -> Column {
        let mut present = [false; LAYERS];
        present[..count].fill(true);
        Column::of(&[1.0; LAYERS], &[0.0; LAYERS], &present)
    }

    #[test]
    fn equal_power_weights_square_to_one_and_equal_amplitude_sum_to_one() {
        // ⛔ FR-006's acceptance: the maths of the weights.
        let column = even_column(6);
        for kernel in [
            Kernel::Gaussian,
            Kernel::RaisedCosine,
            Kernel::Triangular,
            Kernel::FlatTop,
        ] {
            for drill in [0.0, 0.13, 0.5, 0.77, 1.0] {
                let mut shape = Shape {
                    drill,
                    kernel,
                    width: 0.3,
                    fold_count: 1,
                    ..Shape::default()
                };
                let z = coordinate(&shape, column.total);
                let power: f64 = weights(&column, z, &shape).iter().map(|g| g * g).sum();
                assert!(
                    (power - 1.0).abs() < 1e-12,
                    "{kernel:?} at {drill}: {power}"
                );
                shape.normalise = Normalise::EqualAmplitude;
                let sum: f64 = weights(&column, z, &shape).iter().sum();
                assert!((sum - 1.0).abs() < 1e-12, "{kernel:?} at {drill}: {sum}");
            }
        }
    }

    #[test]
    fn the_weights_move_continuously_with_the_drill() {
        // ⛔ FR-006's continuity: a drill dragged a hair moves every weight a hair.
        let column = even_column(5);
        let shape = Shape {
            width: 0.2,
            fold_count: 1,
            ..Shape::default()
        };
        let mut last = weights(&column, coordinate(&shape, column.total), &shape);
        for step in 1..=1_000 {
            let moved = Shape {
                drill: f64::from(step) / 1_000.0,
                ..shape
            };
            let now = weights(&column, coordinate(&moved, column.total), &moved);
            for (a, b) in now.iter().zip(&last) {
                assert!(
                    (a - b).abs() < 0.02,
                    "a step of the drill jumped a weight {a} → {b}"
                );
            }
            last = now;
        }
    }

    #[test]
    fn a_narrow_kernel_on_one_layer_gives_the_others_almost_nothing() {
        // ⛔ FR-007's premise: centred on layer k, narrow, the others weigh under a percent.
        let column = even_column(6);
        let shape = Shape {
            drill: column.centre(2) / column.total,
            width: 0.02,
            fold_count: 1,
            ..Shape::default()
        };
        let weights = weights(&column, coordinate(&shape, column.total), &shape);
        let others: f64 = weights
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != 2)
            .map(|(_, w)| w)
            .sum();
        assert!(weights[2] > 0.99, "{weights:?}");
        assert!(others < 0.01, "{weights:?}");
    }

    #[test]
    fn there_is_no_dead_zone_however_sharp_the_kernel() {
        let column = even_column(4);
        let shape = Shape {
            drill: 0.6,
            width: 0.02,
            sharpness: 1.0,
            fold_count: 1,
            ..Shape::default()
        };
        let z = coordinate(&shape, column.total);
        let weights = weights(&column, z, &shape);
        assert_eq!(weights.iter().filter(|w| **w > 0.0).count(), 1);
        assert_eq!(column.at(z), Some(2));
        assert!((weights[2] - 1.0).abs() < 1e-12, "{weights:?}");
    }

    #[test]
    fn the_fold_is_monotonic_at_zero_and_its_closed_form_otherwise() {
        // ⛔ FR-010: monotonic when the amount is zero; the closed form otherwise.
        let total = 6.0;
        let mut last = -1.0;
        for step in 0..=600 {
            let z = f64::from(step) / 100.0;
            let folded = fold(z, total, 0.0, 3);
            assert!(folded >= last);
            assert!((folded - z).abs() < 1e-12);
            last = folded;
        }
        // ⚠ Fully folded, one turn: up to the floor at the middle and back to the top.
        assert!((fold(0.0, total, 1.0, 1) - 0.0).abs() < 1e-12);
        assert!((fold(3.0, total, 1.0, 1) - 6.0).abs() < 1e-12);
        assert!((fold(6.0, total, 1.0, 1) - 0.0).abs() < 1e-12);
        assert!((fold(1.5, total, 1.0, 1) - 3.0).abs() < 1e-12);
        // ⚠ Two turns: the floor at a third, the top at two thirds.
        assert!((fold(2.0, total, 1.0, 2) - 6.0).abs() < 1e-12);
        assert!((fold(4.0, total, 1.0, 2) - 0.0).abs() < 1e-12);
        // ⚠ Halfway: the mean of the straight and the folded.
        assert!((fold(1.5, total, 0.5, 1) - 2.25).abs() < 1e-12);
    }

    #[test]
    fn the_faults_jump_is_its_throw() {
        // ⛔ FR-011: the coordinate jumps by the throw at the fault, within 10⁻⁶.
        let total = 5.0;
        let at = 0.4;
        for throw in [-0.3, 0.1, 0.25] {
            let above = fault(at * total - 1e-9, total, at, throw);
            let below = fault(at * total + 1e-9, total, at, throw);
            assert!(
                ((below - above) - throw * total).abs() < 1e-6,
                "{throw}: {above} → {below}"
            );
        }
        // ⚠ Never thrown out of the column.
        assert!((fault(4.9, total, 0.1, 0.9) - total).abs() < 1e-12);
        assert!(fault(4.9, total, 0.1, -1.0) >= 0.0);
    }

    #[test]
    fn uplift_brings_deeper_layers_to_the_drill_and_reflects_at_the_floor() {
        // ⛔ FR-009: the coordinate's mapping at the boundaries.
        let total = 4.0;
        let base = Shape {
            drill: 0.25,
            fold_count: 1,
            ..Shape::default()
        };
        assert!((coordinate(&base, total) - 1.0).abs() < 1e-12);
        let raised = Shape {
            uplift: 0.5,
            ..base
        };
        assert!((coordinate(&raised, total) - 3.0).abs() < 1e-12);
        // ⚠ Past the floor it comes back up; past the top, down.
        let through = Shape {
            uplift: 1.0,
            ..base
        };
        assert!((coordinate(&through, total) - 3.0).abs() < 1e-12);
        let above = Shape {
            uplift: -0.5,
            ..base
        };
        assert!((coordinate(&above, total) - 1.0).abs() < 1e-12);
        assert!((reflect(-1.0, total) - 1.0).abs() < 1e-12);
        assert!((reflect(9.0, total) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn erosion_wears_from_the_top_and_a_hard_layer_slowly() {
        // ⛔ FR-008's wear model: the top first; hardness is cost.
        let thickness = [1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
        let mut hardness = [1.0; LAYERS];
        hardness[1] = 4.0;
        let present = all_present();
        let worn = eroded(&thickness, &hardness, &present, 0.5);
        assert_eq!(worn[0], 0.5);
        assert_eq!(worn[1], 0.0);
        let worn = eroded(&thickness, &hardness, &present, 3.0);
        // ⚠ The top layer through (1), then two of the second's eight units of effort: half of it.
        assert_eq!(worn[0], 1.0);
        assert!((worn[1] - 0.5).abs() < 1e-12);
        assert_eq!(worn[2], 0.0);
        // ⚠ A pure function of its effort: the same twice.
        assert_eq!(eroded(&thickness, &hardness, &present, 3.0), worn);
        // ⚠ A layer not there is skipped, not worn.
        let mut gaps = present;
        gaps[0] = false;
        let worn = eroded(&thickness, &hardness, &gaps, 1.0);
        assert_eq!(worn[0], 0.0);
        assert!((worn[1] - 0.25).abs() < 1e-12);
        // ⚠ And the column shrinks by what is worn.
        let column = Column::of(&thickness, &worn, &gaps);
        assert!((column.total - (2.0 - 0.25 + 6.0)).abs() < 1e-12);
    }

    #[test]
    fn a_fully_eroded_column_weighs_nothing() {
        let column = Column::of(&[1.0; LAYERS], &[1.0; LAYERS], &all_present());
        assert_eq!(column.total, 0.0);
        let shape = Shape {
            fold_count: 1,
            ..Shape::default()
        };
        assert_eq!(weights(&column, 0.0, &shape), [0.0; LAYERS]);
    }
}
