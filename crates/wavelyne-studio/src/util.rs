//! What every processor shares: decibels, the glide, a detector's time constants, and a fixed
//! delay line (look-ahead).

/// Below this a level is silence (−∞ dB) everywhere in the studio.
pub const FLOOR_DB: f32 = -120.0;

/// The glide every knob takes, as the mixer's faders do (about 30 ms).
pub const GLIDE_MS: f32 = 30.0;

/// Decibels as a multiplier; at or below [`FLOOR_DB`] (or not a number), exactly nothing.
pub fn db_to_gain(db: f32) -> f32 {
    if db.is_nan() || db <= FLOOR_DB {
        0.0
    } else {
        10f32.powf(db / 20.0)
    }
}

/// A multiplier as decibels; nothing (or less) is [`FLOOR_DB`].
pub fn gain_to_db(gain: f32) -> f32 {
    if gain.is_nan() || gain <= 0.0 {
        FLOOR_DB
    } else {
        (20.0 * gain.log10()).max(FLOOR_DB)
    }
}

/// The one-pole coefficient that closes `1 − 1/e` of a gap in `ms` at `sample_rate`
/// (`y += (x − y) · (1 − coefficient)`); 0 ms is instant.
pub fn time_coefficient(ms: f32, sample_rate: f32) -> f32 {
    let samples = ms.max(0.0) * 0.001 * sample_rate.max(1.0);
    if samples < 1e-3 {
        0.0
    } else {
        (-1.0 / samples).exp()
    }
}

/// A value that glides to where it is set, one sample at a time, and lands exactly.
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    value: f32,
    target: f32,
    coefficient: f32,
}

impl Glide {
    /// Standing at `value`, gliding over [`GLIDE_MS`] at `sample_rate`.
    pub fn new(value: f32, sample_rate: f32) -> Self {
        Self {
            value,
            target: value,
            coefficient: time_coefficient(GLIDE_MS / 3.0, sample_rate),
        }
    }

    /// Where it glides to.
    pub fn set(&mut self, target: f32) {
        self.target = target;
    }

    /// Straight there: a reset.
    pub fn jump(&mut self, value: f32) {
        self.value = value;
        self.target = value;
    }

    /// The same glide time at a new rate; where it stands and where it goes kept.
    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.coefficient = time_coefficient(GLIDE_MS / 3.0, sample_rate);
    }

    /// Whether it still moves.
    pub fn moving(&self) -> bool {
        self.value != self.target
    }

    /// Where it glides to.
    pub fn target(&self) -> f32 {
        self.target
    }

    /// Where it stands now.
    pub fn value(&self) -> f32 {
        self.value
    }

    /// The next sample's value. Lands exactly on the target once within 1e-6 of it — or once a
    /// step no longer moves it: near a target far from zero the gap's last step rounds to
    /// nothing (gliding to 1.0 it would freeze about 1.4e-5 short, `moving()` true forever).
    #[inline]
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f32 {
        if self.value != self.target {
            let next = self.target + (self.value - self.target) * self.coefficient;
            self.value = if next == self.value || (next - self.target).abs() < 1e-6 {
                self.target
            } else {
                next
            };
        }
        self.value
    }

    /// `samples` steps of [`next`](Self::next) at once — a segment's worth, for a processor
    /// that recomputes its coefficients every so many samples rather than every sample — and
    /// whether it was moving when asked (so the caller knows to recompute).
    ///
    /// ⛔ **The one glide.** `eq.rs` kept its own `glide_next` / `glide_by` from before
    /// [`next`](Self::next) learned to land when a step no longer moves it; folded in here in
    /// Phase M1 (TASK-317), bit for bit the same steps, so there is one glide and not two that can
    /// disagree about where a knob is.
    #[inline]
    pub fn advance(&mut self, samples: usize) -> bool {
        if !self.moving() {
            return false;
        }
        for _ in 0..samples {
            self.next();
        }
        true
    }
}

/// An envelope follower's attack and release, as coefficients ([`time_coefficient`]).
#[derive(Clone, Copy, Debug)]
pub struct Ballistics {
    /// The coefficient while the input is above the state.
    pub attack: f32,
    /// The coefficient while the input is at or below it.
    pub release: f32,
}

impl Ballistics {
    /// From the attack's and the release's times, ms, at `sample_rate`.
    pub fn new(attack_ms: f32, release_ms: f32, sample_rate: f32) -> Self {
        Self {
            attack: time_coefficient(attack_ms, sample_rate),
            release: time_coefficient(release_ms, sample_rate),
        }
    }

    /// `state` followed toward `input`: the attack's coefficient rising, the release's falling.
    #[inline]
    pub fn follow(&self, state: f32, input: f32) -> f32 {
        let k = if input > state {
            self.attack
        } else {
            self.release
        };
        flush(input + (state - input) * k)
    }
}

/// A number too small to matter, made zero, so no state ever decays into the subnormals.
#[inline]
pub fn flush(x: f32) -> f32 {
    if x.abs() < 1e-20 {
        0.0
    } else {
        x
    }
}

/// A fixed delay of whole samples (a look-ahead), built once.
#[derive(Clone, Debug)]
pub struct DelayLine {
    buffer: Vec<f32>,
    at: usize,
}

impl DelayLine {
    /// `samples` long; 0 passes straight through.
    pub fn new(samples: usize) -> Self {
        Self {
            buffer: vec![0.0; samples],
            at: 0,
        }
    }

    /// The delay, samples.
    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    /// Whether it delays nothing.
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Back to silence.
    pub fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.at = 0;
    }

    /// `x` in, the sample from `len()` ago out.
    #[inline]
    pub fn push(&mut self, x: f32) -> f32 {
        if self.buffer.is_empty() {
            return x;
        }
        let out = self.buffer[self.at];
        self.buffer[self.at] = x;
        self.at += 1;
        if self.at == self.buffer.len() {
            self.at = 0;
        }
        out
    }
}

/// A seeded xorshift: the studio's only randomness (a doubler's drift, a reverb's diffusion),
/// so a print is the same bytes every time.
#[derive(Clone, Copy, Debug)]
pub struct Rng(u64);

impl Rng {
    /// From `seed` (0 is taken as 1: a xorshift at 0 stays there).
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    /// The next 64 bits.
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// Uniform in −1 … 1.
    #[inline]
    pub fn next_bipolar(&mut self) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let unit = (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32;
        unit * 2.0 - 1.0
    }
}

/// A settings field held to `lo..=hi`, its default `fallback` when not a finite number.
#[inline]
pub fn held(x: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if x.is_finite() {
        x.clamp(lo, hi)
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decibels_round_trip_and_the_floor_is_silence() {
        assert_eq!(db_to_gain(FLOOR_DB), 0.0);
        assert_eq!(db_to_gain(f32::NAN), 0.0);
        assert_eq!(db_to_gain(0.0), 1.0);
        assert!((gain_to_db(db_to_gain(-6.0)) + 6.0).abs() < 1e-4);
        assert_eq!(gain_to_db(0.0), FLOOR_DB);
    }

    #[test]
    fn a_glide_lands_exactly_where_it_is_set() {
        let mut g = Glide::new(0.0, 48_000.0);
        g.set(1.0);
        let mut last = 0.0;
        for _ in 0..48_000 {
            last = g.next();
        }
        assert_eq!(last, 1.0);
        assert!(!g.moving());
        // Far from zero, where the gap's last step rounds to nothing.
        let mut hz = Glide::new(200.0, 48_000.0);
        hz.set(7_000.0);
        for _ in 0..48_000 {
            hz.next();
        }
        assert_eq!(hz.value(), 7_000.0);
        assert!(!hz.moving());
    }

    #[test]
    fn a_delay_line_gives_back_what_went_in_its_length_later() {
        let mut d = DelayLine::new(3);
        let out: Vec<f32> = [1.0, 2.0, 3.0, 4.0, 5.0]
            .iter()
            .map(|&x| d.push(x))
            .collect();
        assert_eq!(out, vec![0.0, 0.0, 0.0, 1.0, 2.0]);
        let mut none = DelayLine::new(0);
        assert_eq!(none.push(7.0), 7.0);
    }

    #[test]
    fn the_seeded_noise_is_the_same_every_time_and_in_range() {
        let (mut a, mut b) = (Rng::new(42), Rng::new(42));
        for _ in 0..1000 {
            let x = a.next_bipolar();
            assert_eq!(x, b.next_bipolar());
            assert!((-1.0..=1.0).contains(&x));
        }
    }
}
