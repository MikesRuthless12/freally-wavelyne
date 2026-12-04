//! ⛔ **The spectral kind's arithmetic, without the C runtime** — a sine and cosine, a `log2` and
//! an `exp2`, and phases kept as 16-bit turns.
//!
//! ▶ The kind turns a partial's phase into a rotation once per partial per unison copy per hop:
//! tens of thousands a hop at full unison. On baseline x86-64 `sin_cos`, `log2`, `exp2`, `floor`
//! and `mul_add` are each a call into the C runtime (SEAMS.md, *Speed*), so these are written as
//! a truncation and a polynomial. Each is held to its library twin by
//! `the_fast_arithmetic_matches_the_library` — the sine and cosine to `1e-11`, the logarithm and
//! power to `2e-7` relative (they shape gains, where a part in five million is nothing).

use core::f64::consts::{FRAC_2_PI, TAU};

/// `π / 2`, split in two for the reduction: the high part exact in its bits, the low the rest.
const HALF_PI_HIGH: f64 = 1.570_796_326_734_125_6;
/// The rest of `π / 2`.
const HALF_PI_LOW: f64 = 6.077_100_506_506_192e-11;

/// A whole number's worth of the argument, rounded half away from zero, by truncation.
#[inline]
fn nearest(x: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    let whole = if x >= 0.0 { x + 0.5 } else { x - 0.5 } as i64;
    whole
}

/// ⛔ **`(sin x, cos x)`** — reduced to a quarter turn either side of zero and summed as two
/// polynomials. A value that is not a number, or past `1e9`, takes the library's.
#[inline]
#[must_use]
pub fn sin_cos(x: f64) -> (f64, f64) {
    if x.is_nan() || x.abs() >= 1e9 {
        return if x.is_finite() {
            x.sin_cos()
        } else {
            (0.0, 1.0)
        };
    }
    let quadrant = nearest(x * FRAC_2_PI);
    #[allow(clippy::cast_precision_loss)]
    let q = quadrant as f64;
    let r = (x - q * HALF_PI_HIGH) - q * HALF_PI_LOW;
    let r2 = r * r;
    let sin = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0
                        + r2 * (1.0 / 362_880.0 + r2 * (-1.0 / 39_916_800.0))))));
    let cos = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0
                    + r2 * (1.0 / 40_320.0
                        + r2 * (-1.0 / 3_628_800.0 + r2 * (1.0 / 479_001_600.0))))));
    match quadrant & 3 {
        0 => (sin, cos),
        1 => (cos, -sin),
        2 => (-sin, -cos),
        _ => (-cos, sin),
    }
}

/// ⛔ **`log2 x`** for `x > 0`; anything else answers `-1074` (the smallest there is).
#[inline]
#[must_use]
pub fn log2(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return if x == f64::INFINITY { 1024.0 } else { -1074.0 };
    }
    let bits = x.to_bits();
    #[allow(clippy::cast_possible_wrap)]
    let exponent = ((bits >> 52) & 0x7FF) as i64;
    if exponent == 0 {
        // ⚠ A subnormal: under any gain this kind keeps.
        return -1074.0;
    }
    let mut e = exponent - 1023;
    let mut m = f64::from_bits((bits & 0x000F_FFFF_FFFF_FFFF) | 0x3FF0_0000_0000_0000);
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    // ln m = 2·atanh(t), t = (m − 1)/(m + 1) in ±0.172.
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let ln = 2.0 * t * (1.0 + t2 * (1.0 / 3.0 + t2 * (0.2 + t2 * (1.0 / 7.0 + t2 * (1.0 / 9.0)))));
    #[allow(clippy::cast_precision_loss)]
    let whole = e as f64;
    whole + ln * core::f64::consts::LOG2_E
}

/// ⛔ **`2^x`**, held to `2^±1000`.
#[inline]
#[must_use]
pub fn exp2(x: f64) -> f64 {
    if x.is_nan() {
        return 0.0;
    }
    let x = x.clamp(-1_000.0, 1_000.0);
    #[allow(clippy::cast_possible_truncation)]
    let mut whole = x as i64;
    #[allow(clippy::cast_precision_loss)]
    if (whole as f64) > x {
        whole -= 1;
    }
    #[allow(clippy::cast_precision_loss)]
    let f = (x - whole as f64) * core::f64::consts::LN_2;
    // e^f for f in [0, ln 2), Taylor to the tenth power.
    let power = 1.0
        + f * (1.0
            + f * (0.5
                + f * (1.0 / 6.0
                    + f * (1.0 / 24.0
                        + f * (1.0 / 120.0
                            + f * (1.0 / 720.0
                                + f * (1.0 / 5_040.0
                                    + f * (1.0 / 40_320.0
                                        + f * (1.0 / 362_880.0 + f * (1.0 / 3_628_800.0))))))))));
    let mut scale = 1.0;
    let mut left = whole;
    // ⚠ Two steps when the exponent is past one double's range of powers.
    while !(-1_000..=1_000).contains(&left) {
        let step = left.clamp(-1_000, 1_000);
        scale *= power_of_two(step);
        left -= step;
    }
    power * scale * power_of_two(left)
}

/// `2^n` for a whole `n` in `±1022`, built in its bits.
#[inline]
fn power_of_two(n: i64) -> f64 {
    let n = n.clamp(-1_022, 1_023);
    #[allow(clippy::cast_sign_loss)]
    let bits = ((n + 1_023) as u64) << 52;
    f64::from_bits(bits)
}

/// ⛔ **A phase as a 16-bit fraction of a turn** (`0 ..= 65535` over `0 ..= 2π`): what a voice
/// keeps per partial per copy — two bytes, and its sums wrap for free.
pub const TURN: f64 = 65_536.0;

/// Radians to 16-bit turns, wrapped.
#[inline]
#[must_use]
pub fn turns(radians: f64) -> u16 {
    let x = radians * (TURN / TAU);
    if x.is_nan() || x.abs() >= 9.0e15 {
        return 0;
    }
    // ⚠ The wrap is the cast: an `i64` narrowed to `u16` keeps its value modulo 65,536.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let wrapped = nearest(x) as u16;
    wrapped
}

/// 16-bit turns to radians, `0 ..< 2π`.
#[inline]
#[must_use]
pub fn radians(turns: u16) -> f64 {
    f64::from(turns) * (TAU / TURN)
}

/// ⛔ **A whole number of turns in `cycles`, dropped, as 16-bit turns** — a partial's advance
/// over one hop (`f · hop / rate` cycles, any size), ready to add with a wrap.
#[inline]
#[must_use]
pub fn cycles(cycles: f64) -> u16 {
    let x = cycles * TURN;
    if x.is_nan() || x.abs() >= 9.0e15 {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let wrapped = nearest(x) as u16;
    wrapped
}

/// ⛔ **`x − ⌊x⌋`** by truncation (`f64::floor` is a C-runtime call on baseline x86-64).
#[inline]
#[must_use]
pub fn fraction(x: f64) -> f64 {
    x - floor(x)
}

/// ⛔ **`⌊x⌋`** by truncation, exact for every value this kind holds.
#[inline]
#[must_use]
pub fn floor(x: f64) -> f64 {
    if x.is_nan() || x.abs() >= 4.5e15 {
        return x;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let whole = x as i64 as f64;
    if whole > x {
        whole - 1.0
    } else {
        whole
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fast_arithmetic_matches_the_library() {
        let mut x = -200.0;
        while x < 200.0 {
            let (s, c) = sin_cos(x);
            assert!((s - x.sin()).abs() < 1e-11, "sin {x}");
            assert!((c - x.cos()).abs() < 1e-11, "cos {x}");
            x += 0.013_7;
        }
        assert_eq!(sin_cos(f64::NAN), (0.0, 1.0));
        for exponent in -60..60 {
            for mantissa in [1.0, 1.1, 1.3, 1.41, 1.5, 1.7, 1.99] {
                let value = mantissa * 2f64.powi(exponent);
                let want = value.log2();
                assert!((log2(value) - want).abs() < 2e-7, "log2 {value}");
                let back = exp2(want);
                assert!((back / value - 1.0).abs() < 2e-7, "exp2 {want}");
            }
        }
        assert_eq!(log2(0.0), -1074.0);
        assert_eq!(log2(-3.0), -1074.0);
        assert!(exp2(-2_000.0) >= 0.0 && exp2(-2_000.0) < 1e-300);
        assert_eq!(exp2(f64::NAN), 0.0);
        for value in [-7.5, -0.25, 0.0, 0.999, 3.0, 1e6] {
            assert_eq!(floor(value), value.floor());
            assert!((fraction(value) - (value - value.floor())).abs() < 1e-12);
        }
    }

    #[test]
    fn a_phase_in_turns_wraps_and_reads_back() {
        assert_eq!(turns(0.0), 0);
        assert_eq!(turns(core::f64::consts::PI), 32_768);
        assert_eq!(turns(-core::f64::consts::FRAC_PI_2), 49_152);
        assert_eq!(turns(TAU * 3.0 + 0.5 * core::f64::consts::PI), 16_384);
        assert!((radians(16_384) - core::f64::consts::FRAC_PI_2).abs() < 1e-12);
        // ⚠ A hop's advance keeps only its fraction of a turn.
        assert_eq!(cycles(106.25), 16_384);
        assert_eq!(cycles(f64::NAN), 0);
        assert_eq!(16_384_u16.wrapping_add(cycles(0.75)), 0);
    }
}
