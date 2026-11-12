// ─────────────────────────────────────────────────────────────────────────────
// Wear
// ─────────────────────────────────────────────────────────────────────────────

use super::{lo_fi, FLAT_Q};
use crate::delay::DelayLine;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed, Wobble};
use crate::filter::{Band, Svf};
use crate::{level, rng};

// `Wavelyne Lo-Fi`'s control indices, in panel order.
/// Which medium.
pub(super) const MEDIUM: usize = 0;
/// How old.
pub(super) const AGE: usize = 1;
/// How often it drops out.
pub(super) const DROPOUTS: usize = 2;
/// The slow wobble.
pub(super) const WOW: usize = 3;
/// The fast one.
pub(super) const FLUTTER: usize = 4;
/// Where the groove wear takes the top off.
pub(super) const WEAR_KHZ: usize = 5;
/// How many bits the converter has.
pub(super) const BITS: usize = 6;
/// Whether it is dithered.
pub(super) const DITHER: usize = 7;
/// How loud the crackle is.
pub(super) const CRACKLE: usize = 8;
/// Dry/wet.
pub(super) const MIX: usize = 9;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIX + 1;

/// `Wavelyne Lo-Fi` — tape, vinyl and converter aging, repeatably.
pub(crate) struct LoFi {
    /// Its controls.
    params: Params,
    /// The wobble's delay line, per channel.
    lines: Vec<DelayLine>,
    /// ⛔ **The transport's wobble — ONE, for both channels.** A dropout is the
    /// tape lifting off both, and a wobble is the tape moving under both.
    /// ⚠ There used to be one per channel, started, reset and advanced
    /// together with the same arguments — the same numbers twice.
    wobble: Wobble,
    /// The groove wear, per channel.
    groove: [Svf; CHANNELS],
    /// ⛔ **The defect map's stream.** Seeded, never from a clock.
    defects: rng::Stream,
    /// The crackle's stream.
    crackle: rng::Stream,
    /// The dither's.
    dither: rng::Stream,
    /// How many samples the current dropout has left.
    dropout: f64,
    /// How deep it is.
    dropout_depth: f64,
    /// ⛔ **How much has gone through lately**, which every noise here rides on.
    ///
    /// ▶ A real machine hisses, crackles and dithers whether or not anything is
    /// playing. A plugin that does is one a producer removes the first time they
    /// solo a quiet passage — and `silence_in_silence_out`, the gate that
    /// catches a device making noise out of nothing, fails on it. Same decision
    /// as `Wavelyne Tape Echo`'s hiss and the bucket line's clock whine, in the same words.
    activity: f64,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl LoFi {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            lines: Vec::new(),
            wobble: Wobble::default(),
            groove: [Svf::default(); CHANNELS],
            defects: rng::stream(0, "fx/wear/defect"),
            crackle: rng::stream(0, "fx/wear/crackle"),
            dither: rng::stream(0, "fx/wear/dither"),
            dropout: 0.0,
            dropout_depth: 1.0,
            activity: 0.0,
            mix: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }
}

/// ⛔⛔ **What each Medium IS — the transport, the surface and the gaps.**
///
/// ▶ The selector used to be read and dropped (`let _ = depth;`): Tape, Vinyl
/// and Converter rendered the same bytes. Each is now the machine its name
/// says:
///
/// - **Tape** — the transport as the controls set it, the head's wear, the tape
///   lifting off the head for a dropout. ⚠ Unchanged, so a session saved on the
///   default renders what it did.
/// - **Vinyl** — an off-centre record turning at 33⅓: the wow at the platter's
///   own 0.556 Hz rather than a capstan's, very little flutter (a platter has
///   mass a capstan does not), and the surface's crackle doubled.
/// - **Converter** — no transport at all, so no wow, no flutter and no surface;
///   what ages is the conversion, and a dropout is a digital mute rather than a
///   tape lifting.
#[derive(Clone, Copy, Debug)]
struct LoFiMedium {
    /// How much of the Wow control reaches the transport.
    wow: f64,
    /// And of the Flutter control.
    flutter: f64,
    /// How fast the transport turns against a tape machine's capstan.
    rate_scale: f64,
    /// How much of the Crackle control is heard.
    crackle: f64,
    /// Whether a dropout silences outright.
    mutes: bool,
}

impl LoFiMedium {
    /// The medium the selector's `index` names.
    const fn of(index: usize) -> Self {
        match index {
            // ⚠ 33⅓ rpm is 0.556 Hz, against the tape's 0.61 Hz wow.
            1 => Self {
                wow: 1.0,
                flutter: 0.25,
                rate_scale: 0.556 / 0.61,
                crackle: 2.0,
                mutes: false,
            },
            2 => Self {
                wow: 0.0,
                flutter: 0.0,
                rate_scale: 1.0,
                crackle: 0.0,
                mutes: true,
            },
            _ => Self {
                wow: 1.0,
                flutter: 1.0,
                rate_scale: 1.0,
                crackle: 1.0,
                mutes: false,
            },
        }
    }
}

impl StockDevice for LoFi {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (0.02 * sample_rate) as usize + 64;
        self.lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.mix.prepare(sample_rate);
        self.settle();
        self.reset();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(lo_fi::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ The wobble's read position is real delay — the same rule `Wavelyne Tape`
        // states — and it is declared.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = (WEAR_WOBBLE_S * self.sample_rate + 4.0).round().max(0.0) as u32;
        samples
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
        self.wobble.reset();
        for filter in &mut self.groove {
            filter.reset();
        }
        // ⛔ **Back to the start, so the same seed renders the same record.**
        self.defects = rng::stream(0, "fx/wear/defect");
        self.crackle = rng::stream(0, "fx/wear/crackle");
        self.dither = rng::stream(0, "fx/wear/dither");
        self.dropout = 0.0;
        self.dropout_depth = 1.0;
        self.activity = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.lines.len() < CHANNELS {
            return;
        }
        let medium = LoFiMedium::of(self.params.index_at(lo_fi::MEDIUM));
        let age = self.params.get(lo_fi::AGE) / 20.0;
        let per_minute = self.params.get(lo_fi::DROPOUTS);
        let wow = self.params.get(lo_fi::WOW) / 100.0 * medium.wow;
        let flutter = self.params.get(lo_fi::FLUTTER) / 100.0 * medium.flutter;
        let wear_hz = self.params.get(lo_fi::WEAR_KHZ) * 1_000.0;
        let bits = self.params.get(lo_fi::BITS);
        let dithering = self.params.on(lo_fi::DITHER);
        let crackle_db = self.params.get(lo_fi::CRACKLE);
        let crackle = if crackle_db <= -90.0 {
            0.0
        } else {
            level::from_db(crackle_db) * medium.crackle
        };
        self.mix.set(self.params.get(lo_fi::MIX) / 100.0);

        // ⛔ **A Poisson process, one draw per sample.** § 2 asks for a seeded
        // defect map at a rate per second; the probability that a defect starts
        // in any one sample is the rate over the sample rate, which is exactly
        // what a Poisson process is and costs one comparison.
        let chance = (per_minute / 60.0) / self.sample_rate;

        for channel in 0..CHANNELS {
            self.groove[channel].set(
                Band::low_pass(
                    (wear_hz * (1.0 - age * 0.6)).clamp(1_000.0, self.sample_rate * 0.45),
                    FLAT_Q,
                ),
                self.sample_rate,
            );
        }

        let wobble_depth = WEAR_WOBBLE_S * self.sample_rate;
        let centre = wobble_depth + 4.0;
        let steps = 2.0_f64.powf(bits.clamp(2.0, 24.0)) * 0.5;

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ **One defect map for both channels.** A dropout is the tape
            // lifting off the head, and it lifts off both.
            if self.dropout > 0.0 {
                self.dropout -= 1.0;
            } else if chance > 0.0 && self.defects.unit() < chance {
                // ⚠ 3 to 40 ms, which is § 2's range.
                let length = self.defects.range(3.0, 40.0) / 1_000.0 * self.sample_rate;
                self.dropout = length;
                let depth = self.defects.range(0.05, 0.6);
                // ⚠ A converter does not lift off a head: a dropout is a mute.
                self.dropout_depth = if medium.mutes { 0.0 } else { depth };
            } else {
                self.dropout_depth = 1.0;
            }
            let gap = if self.dropout > 0.0 {
                self.dropout_depth
            } else {
                1.0
            };

            // ⛔ Everything that adds noise rides on this — see
            // `LoFi::activity`.
            let loudest = left[index].abs().max(right[index].abs());
            self.activity = if loudest > self.activity {
                loudest
            } else {
                (self.activity - loudest).mul_add(0.9999, loudest)
            };
            let alive = self.activity > 1e-6;
            // ⚠ Once a frame, for both channels — see `LoFi::wobble` — and at
            // the medium's own speed.
            let wander =
                self.wobble
                    .advance_scaled(wow, flutter, self.sample_rate, medium.rate_scale);
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();

            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let dry = lane[index];
                self.lines[channel].write(dry);
                let mut signal =
                    self.lines[channel].read(wander.mul_add(wobble_depth, centre).max(1.0));
                signal = self.groove[channel].process(signal) * gap;

                // ⛔ **Requantisation, with the dither BEFORE the round.**
                // Dither added afterwards is noise; added before, it is what
                // turns quantisation distortion into noise — which is the whole
                // reason it exists.
                if bits < 24.0 {
                    let offset = if dithering && alive {
                        (self.dither.unit() + self.dither.unit() - 1.0) / steps
                    } else {
                        0.0
                    };
                    signal = ((signal + offset) * steps).round() / steps;
                }
                if alive && crackle > 0.0 && self.crackle.unit() < 0.0005 * (1.0 + age * 4.0) {
                    signal += self.crackle.bipolar() * crackle * self.activity.min(1.0);
                }
                lane[index] = mix.mul_add(signal - dry, dry);
            }
        }
    }
}

/// ⛔ **How far `Wavelyne Lo-Fi`'s wobble can pull the signal**, in seconds.
///
/// ⚠ It is also latency, for the same reason `Wavelyne Tape`'s is: the read head has to
/// sit back far enough to wander either way. Declared.
const WEAR_WOBBLE_S: f64 = 0.001;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::character::test_util::device;
    use crate::testing::{render, sine, GATE_RATE};

    #[test]
    fn the_medium_selector_is_a_different_machine() {
        // ⛔ **`let _ = depth;` — the Medium selector was read and dropped.**
        // Tape, Vinyl and Converter rendered the same bytes. Each medium now
        // wobbles at its own rate and depth and wears its own way, so the
        // selector is a machine rather than a label.
        let input = sine(3_000.0, 0.4, 48_000, GATE_RATE);
        let run = |medium: f64| -> Vec<f64> {
            let mut wear = device("lo_fi");
            wear.set_param(lo_fi::MEDIUM, medium);
            wear.set_param(lo_fi::DROPOUTS, 0.0);
            wear.set_param(lo_fi::CRACKLE, -90.0);
            render(wear.as_mut(), &input, 480)
        };
        let media: Vec<Vec<f64>> = (0..3).map(|medium| run(f64::from(medium))).collect();
        for first in 0..3 {
            for second in first + 1..3 {
                let apart = media[first]
                    .iter()
                    .zip(&media[second])
                    .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
                assert!(
                    apart > 0.01,
                    "media {first} and {second} rendered the same thing (max difference {apart:e})"
                );
            }
        }
    }

    #[test]
    fn requantisation_really_quantises() {
        // ⛔ A Bit Depth control that only added noise would be a noise
        // generator with a misleading name. ⚠ Dither off, so the steps are
        // steps: with it on they are deliberately smeared, which is what dither
        // is for.
        let input = sine(200.0, 0.5, 8_192, GATE_RATE);
        let mut wear = device("lo_fi");
        wear.set_param(lo_fi::BITS, 6.0);
        wear.set_param(lo_fi::DITHER, 0.0);
        wear.set_param(lo_fi::WOW, 0.0);
        wear.set_param(lo_fi::FLUTTER, 0.0);
        wear.set_param(lo_fi::DROPOUTS, 0.0);
        wear.set_param(lo_fi::CRACKLE, -90.0);
        wear.set_param(lo_fi::AGE, 0.0);
        wear.set_param(lo_fi::WEAR_KHZ, 20.0);
        let out = render(wear.as_mut(), &input, 128);
        let step = 1.0 / (2.0_f64.powi(6) * 0.5);
        let settled = &out[4_096..];
        let off_grid = settled
            .iter()
            .filter(|sample| {
                let steps = *sample / step;
                (steps - steps.round()).abs() > 1e-6
            })
            .count();
        assert_eq!(off_grid, 0, "{off_grid} samples were not on the 6-bit grid");
    }
}
