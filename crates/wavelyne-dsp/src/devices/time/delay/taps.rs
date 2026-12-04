//! ⛔⛔ **`Wavelyne Delay`'s taps** (TASK-642): up to sixty-four reads of each line between the
//! Pre-Delay and the line's time — spread evenly, bunched early or late, faded up or down, chopped
//! by a volume LFO or an envelope, panned alternately, and fed back as the last tap or the whole
//! pattern.
//!
//! ▶ **One tap is the delay it always was**: the last tap IS the line's time, so a Taps of one
//! reads exactly where the old device read. ⛔ A drawn pattern (up to sixty-four taps, each a
//! fraction of the line's time with a level, a pan and a switch) travels as the device's state
//! and replaces the spread layout's places and levels.

use serde::Deserialize;

use crate::devices::mod_matrix::{LFOS, STEPS};
use crate::rng;

/// The most taps.
pub(crate) const MAX_TAPS: usize = 64;

/// ⛔ The Chop Shape choices: five volume LFOs, then the two envelopes.
pub(crate) const CHOP_SHAPES: &[&str] = &[
    "Triangle", "Saw", "Ramp", "Square", "Random", "Swell", "Gate",
];

/// The Tap Feedback choices.
pub(crate) const TAP_FEEDBACK: &[&str] = &["Last Tap", "All Taps"];

/// ⛔ **The taps a producer drew**: each a fraction of the line's time, a level and a pan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Drawn {
    /// Where each sits, `0 < at <= 1` of the line's time.
    pub(super) at: [f64; MAX_TAPS],
    /// How loud, decibels.
    pub(super) db: [f64; MAX_TAPS],
    /// Where, `-1 ..= 1`.
    pub(super) pan: [f64; MAX_TAPS],
    /// How many (zero: none drawn — the spread layout).
    pub(super) count: usize,
}

impl Default for Drawn {
    fn default() -> Self {
        Self {
            at: [0.0; MAX_TAPS],
            db: [0.0; MAX_TAPS],
            pan: [0.0; MAX_TAPS],
            count: 0,
        }
    }
}

/// One drawn tap as the state carries it.
#[derive(Deserialize)]
struct TapJson {
    /// Its place, a fraction of the line's time.
    at: f64,
    /// Its level.
    #[serde(default)]
    db: f64,
    /// Its pan.
    #[serde(default)]
    pan: f64,
    /// Whether it plays.
    #[serde(default = "on")]
    on: bool,
}

/// A drawn tap plays unless it says otherwise.
const fn on() -> bool {
    true
}

/// One LFO step as the state carries it.
#[derive(Deserialize)]
struct StepJson {
    /// Its value, `-1 ..= 1`.
    #[serde(default)]
    value: f64,
    /// Drawn anew each pass.
    #[serde(default)]
    random: bool,
}

/// The state as it travels.
#[derive(Deserialize)]
struct StateJson {
    /// The format.
    version: u32,
    /// The drawn taps.
    #[serde(default)]
    taps: Vec<TapJson>,
    /// The LFOs' steps, one list each.
    #[serde(default, rename = "lfoSteps")]
    lfo_steps: Vec<Vec<StepJson>>,
}

/// ⛔ **The device's state, read whole or refused** (untrusted: it arrives from a file or a
/// peer): the drawn taps and the LFOs' steps.
pub(super) fn parse(
    bytes: &[u8],
) -> Option<(
    Drawn,
    Option<[[crate::devices::mod_matrix::Step; STEPS]; LFOS]>,
)> {
    let json: StateJson = serde_json::from_slice(bytes).ok()?;
    if json.version != 1 || json.taps.len() > MAX_TAPS || json.lfo_steps.len() > LFOS {
        return None;
    }
    let mut taps: Vec<(f64, f64, f64)> = Vec::with_capacity(json.taps.len());
    for tap in &json.taps {
        let fine = tap.at.is_finite() && tap.db.is_finite() && tap.pan.is_finite();
        if !fine || tap.at <= 0.0 || tap.at > 1.0 {
            return None;
        }
        if tap.on {
            taps.push((tap.at, tap.db.clamp(-60.0, 12.0), tap.pan.clamp(-1.0, 1.0)));
        }
    }
    taps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut drawn = Drawn::default();
    for (slot, (at, db, pan)) in taps.into_iter().enumerate() {
        drawn.at[slot] = at;
        drawn.db[slot] = db;
        drawn.pan[slot] = pan;
        drawn.count = slot + 1;
    }
    let steps = if json.lfo_steps.is_empty() {
        None
    } else {
        let mut steps = crate::devices::mod_matrix::default_steps();
        for (lane, list) in steps.iter_mut().zip(&json.lfo_steps) {
            if list.len() > STEPS {
                return None;
            }
            for (step, read) in lane.iter_mut().zip(list) {
                if !read.value.is_finite() {
                    return None;
                }
                step.value = read.value.clamp(-1.0, 1.0);
                step.random = read.random;
            }
        }
        Some(steps)
    };
    Some((drawn, steps))
}

/// ⛔ **The pattern as fractions of the span** — where each tap sits between the Pre-Delay
/// (`0`) and the line's time (`1`), its gain and its pan. Laid once a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layout {
    /// Each tap's place in the span; the last is one (the line's time).
    pub(super) at: [f64; MAX_TAPS],
    /// Each tap's gain.
    pub(super) gain: [f64; MAX_TAPS],
    /// Each tap's pan.
    pub(super) pan: [f64; MAX_TAPS],
    /// How many.
    pub(super) count: usize,
    /// Whether the places are drawn ones (fractions of the line's time, Pre-Delay aside).
    pub(super) drawn: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            at: [1.0; MAX_TAPS],
            gain: [1.0; MAX_TAPS],
            pan: [0.0; MAX_TAPS],
            count: 1,
            drawn: false,
        }
    }
}

/// ⛔⛔ **Lay the taps out**: `count` of them, `spread` (`-1 ..= 1`: even at zero, bunched late
/// below, early above), `taper` (`-1 ..= 1`: fading up below, down above, 36 dB end to end),
/// `width` (`0 ..= 1`: alternate taps toward the left and the right) — or the drawn ones.
pub(super) fn layout(count: usize, spread: f64, taper: f64, width: f64, drawn: &Drawn) -> Layout {
    let mut out = Layout::default();
    if drawn.count > 0 {
        out.count = drawn.count;
        out.drawn = true;
        for tap in 0..drawn.count {
            out.at[tap] = drawn.at[tap];
            out.gain[tap] = crate::level::from_db(drawn.db[tap]);
            out.pan[tap] = drawn.pan[tap];
        }
        return out;
    }
    let count = count.clamp(1, MAX_TAPS);
    out.count = count;
    if count == 1 {
        return out;
    }
    // ⛔ Spread: an exponent on the even places — above one bunches them toward the start.
    let exponent = (1.5 * spread.clamp(-1.0, 1.0)).exp2();
    let taper = taper.clamp(-1.0, 1.0);
    #[allow(clippy::cast_precision_loss)]
    let last = (count - 1) as f64;
    // ⚠ Unity loudness: the sum of `count` taps of noise is √count louder.
    #[allow(clippy::cast_precision_loss)]
    let norm = 1.0 / (count as f64).sqrt();
    for tap in 0..count {
        #[allow(clippy::cast_precision_loss)]
        let place = (tap + 1) as f64 / count as f64;
        out.at[tap] = place.powf(exponent);
        #[allow(clippy::cast_precision_loss)]
        let along = tap as f64 / last;
        let db = if taper >= 0.0 {
            -36.0 * taper * along
        } else {
            36.0 * taper * (1.0 - along)
        };
        out.gain[tap] = crate::level::from_db(db) * norm;
        let alternate = if tap % 2 == 0 { -1.0 } else { 1.0 };
        out.pan[tap] = alternate * width.clamp(0.0, 1.0);
    }
    out
}

/// ⛔ **The chop**: a volume LFO (five shapes, the random one seeded) or an envelope on each
/// input onset (a swell in, or a gate that cuts the tails), on the taps' sum.
#[derive(Clone, Copy, Debug)]
pub(super) struct Chop {
    /// The LFO's phase, turns.
    phase: f64,
    /// The random shape's value.
    held: f64,
    /// Its stream.
    stream: rng::Stream,
    /// The stream as made, for a reset.
    origin: rng::Stream,
    /// Seconds since the last onset.
    since: f64,
    /// The input's envelope: a peak with a 30 ms fall, so a waveform's own zero crossings are
    /// not onsets.
    envelope: f64,
    /// Whether the input is above the onset threshold.
    loud: bool,
    /// The gain, smoothed so a square never clicks.
    gain: f64,
    /// The rate the poles below were solved for.
    rate: f64,
    /// The onset envelope's 30 ms fall and the gain's 2 ms glide, a sample.
    poles: (f64, f64),
}

impl Chop {
    /// A chop drawing from `seed`.
    pub(super) fn new(seed: u64) -> Self {
        let stream = rng::stream(seed, "relay/chop");
        Self {
            phase: 0.0,
            held: 1.0,
            stream,
            origin: stream,
            since: f64::INFINITY,
            envelope: 0.0,
            loud: false,
            gain: 1.0,
            rate: 0.0,
            poles: (0.0, 0.0),
        }
    }

    /// Back to the start, the stream with it.
    pub(super) fn reset(&mut self) {
        *self = Self {
            stream: self.origin,
            ..Self::new(0)
        };
        self.origin = self.stream;
    }

    /// ⛔ **One sample of the chop's gain**: `shape` of [`CHOP_SHAPES`], `depth` `0 ..= 1`,
    /// `hz` the LFO's rate (or one over the envelope's time), `level` the input's peak.
    pub(super) fn advance(
        &mut self,
        shape: usize,
        depth: f64,
        hz: f64,
        level: f64,
        rate: f64,
    ) -> f64 {
        let step = 1.0 / rate.max(1.0);
        if rate != self.rate {
            // ⚠ Solved when the rate changes: a frame pays a compare, not two `exp`s.
            let rate = rate.max(1.0);
            self.rate = rate;
            self.poles = (
                crate::filter::time_coefficient(0.03, rate),
                crate::filter::time_coefficient(0.002, rate),
            );
        }
        let (fall, glide) = self.poles;
        self.envelope = crate::filter::flush_denormal(level.max(self.envelope * fall));
        // ⛔ An onset: the input's envelope rising through −40 dBFS from under −50. ⚠ The LFO
        // shapes run free (a chop in time with the session, not with the playing).
        if !self.loud && self.envelope > 0.01 {
            self.loud = true;
            self.since = 0.0;
        } else if self.loud && self.envelope < 0.003 {
            self.loud = false;
        }
        self.since += step;
        let period = 1.0 / hz.max(1e-3);
        let target = match shape {
            0..=4 => {
                self.phase += hz * step;
                if self.phase >= 1.0 {
                    self.phase -= self.phase.floor();
                    self.held = self.stream.unit();
                }
                let p = self.phase;
                match shape {
                    0 => 1.0 - (2.0 * p - 1.0).abs(),
                    1 => 1.0 - p,
                    2 => p,
                    3 => {
                        if p < 0.5 {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    _ => self.held,
                }
            }
            // ⛔ Swell: in from silence over the period after each onset.
            5 => (self.since / period).min(1.0),
            // ⛔ Gate: open for the period after each onset, then shut.
            _ => {
                if self.since < period {
                    1.0
                } else {
                    0.0
                }
            }
        };
        let wanted = 1.0 - depth.clamp(0.0, 1.0) * (1.0 - target);
        // ⚠ Two milliseconds of glide: a square's edge is a ramp, not a click.
        self.gain = crate::filter::flush_denormal(glide.mul_add(self.gain - wanted, wanted));
        self.gain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_tap_is_the_line_and_an_even_spread_is_even() {
        let one = layout(1, 0.7, 0.4, 1.0, &Drawn::default());
        assert_eq!(one.count, 1);
        assert!((one.at[0] - 1.0).abs() < 1e-15 && (one.gain[0] - 1.0).abs() < 1e-15);
        assert!(one.pan[0].abs() < 1e-15);
        let even = layout(4, 0.0, 0.0, 0.0, &Drawn::default());
        assert_eq!(&even.at[..4], &[0.25, 0.5, 0.75, 1.0]);
        assert!(even.gain[..4].iter().all(|g| (g - 0.5).abs() < 1e-12));
    }

    #[test]
    fn spread_bunches_and_taper_fades() {
        let early = layout(8, 1.0, 0.0, 0.0, &Drawn::default());
        let late = layout(8, -1.0, 0.0, 0.0, &Drawn::default());
        // ⚠ Bunched early: the first half of the taps in the first quarter of the span.
        assert!(
            early.at[3] < 0.25 && late.at[3] > 0.6,
            "{} {}",
            early.at[3],
            late.at[3]
        );
        assert!((early.at[7] - 1.0).abs() < 1e-12 && (late.at[7] - 1.0).abs() < 1e-12);
        let down = layout(8, 0.0, 1.0, 0.0, &Drawn::default());
        let up = layout(8, 0.0, -1.0, 0.0, &Drawn::default());
        let db = |g: f64| crate::level::to_db(g * 8f64.sqrt());
        assert!(db(down.gain[0]).abs() < 1e-9 && (db(down.gain[7]) + 36.0).abs() < 1e-9);
        assert!((db(up.gain[0]) + 36.0).abs() < 1e-9 && db(up.gain[7]).abs() < 1e-9);
        let wide = layout(4, 0.0, 0.0, 1.0, &Drawn::default());
        assert_eq!(&wide.pan[..4], &[-1.0, 1.0, -1.0, 1.0]);
    }

    #[test]
    fn a_state_is_read_whole_or_refused() {
        let (drawn, steps) = parse(
            br#"{"version":1,"taps":[{"at":0.5,"db":-6,"pan":0.5},{"at":0.25,"on":false},{"at":1}],
                "lfoSteps":[[{"value":1},{"value":-1,"random":true}]]}"#,
        )
        .expect("a state");
        assert_eq!(drawn.count, 2, "the switched-off tap is left out");
        assert_eq!(&drawn.at[..2], &[0.5, 1.0]);
        let steps = steps.expect("steps");
        assert!((steps[0][0].value - 1.0).abs() < 1e-15 && steps[0][1].random);
        assert!(parse(b"{").is_none());
        assert!(parse(br#"{"version":2}"#).is_none());
        assert!(parse(br#"{"version":1,"taps":[{"at":0}]}"#).is_none());
        assert!(parse(br#"{"version":1,"taps":[{"at":1.5}]}"#).is_none());
    }

    #[test]
    fn every_chop_shape_moves_the_gain_and_the_random_one_is_seeded() {
        let rate = 48_000.0;
        for shape in 0..5 {
            let mut chop = Chop::new(3);
            let gains: Vec<f64> = (0..48_000)
                .map(|_| chop.advance(shape, 1.0, 4.0, 0.0, rate))
                .collect();
            let lowest = gains.iter().copied().fold(f64::INFINITY, f64::min);
            let highest = gains.iter().copied().fold(0.0_f64, f64::max);
            assert!(
                highest - lowest > 0.5,
                "shape {shape} hardly moved: {lowest}..{highest}"
            );
            assert!(gains.iter().all(|g| (0.0..=1.0 + 1e-12).contains(g)));
        }
        let draw = |seed: u64| {
            let mut chop = Chop::new(seed);
            (0..48_000)
                .map(|_| chop.advance(4, 1.0, 8.0, 0.0, rate))
                .collect::<Vec<_>>()
        };
        assert_eq!(draw(5), draw(5));
        assert_ne!(draw(5), draw(6));
        // ⚠ Swell: silent at an onset, open a period later; Gate: the reverse.
        let mut swell = Chop::new(1);
        let mut gate = Chop::new(1);
        let mut at_onset = (0.0, 0.0);
        let mut later = (0.0, 0.0);
        for n in 0..48_000 {
            let level = if n >= 1_000 { 0.5 } else { 0.0 };
            let pair = (
                swell.advance(5, 1.0, 4.0, level, rate),
                gate.advance(6, 1.0, 4.0, level, rate),
            );
            if n == 1_600 {
                at_onset = pair;
            }
            if n == 30_000 {
                later = pair;
            }
        }
        assert!(
            at_onset.0 < 0.1 && later.0 > 0.99,
            "swell {at_onset:?} {later:?}"
        );
        assert!(
            at_onset.1 > 0.99 && later.1 < 0.01,
            "gate {at_onset:?} {later:?}"
        );
    }
}
