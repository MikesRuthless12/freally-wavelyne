// ─────────────────────────────────────────────────────────────────────────────
// Spool
// ─────────────────────────────────────────────────────────────────────────────

use super::{delay_samples, tape_echo, MAX_DELAY_S, TAPE_ECHO_STAGES};
use crate::delay::{Bucket, DelayLine};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed, Wobble};
use crate::filter::OnePole;
use crate::shaper::{Curve, Shaper};
use crate::{level, rng};

// `Wavelyne Tape Echo`'s control indices, in panel order.
/// The free-running time.
pub(super) const TIME: usize = 0;
/// Which division, or free.
pub(super) const SYNC: usize = 1;
/// How much comes back.
pub(super) const FEEDBACK: usize = 2;
/// Tape or bucket brigade.
pub(super) const MEDIUM: usize = 3;
/// How many buckets, when it is one.
pub(super) const STAGES: usize = 4;
/// How many playback heads.
pub(super) const HEADS: usize = 5;
/// The slow wobble.
pub(super) const WOW: usize = 6;
/// The fast one.
pub(super) const FLUTTER: usize = 7;
/// How worn the machine is.
pub(super) const AGE: usize = 8;
/// How hard the repeats are driven.
pub(super) const SATURATION: usize = 9;
/// The noise floor.
pub(super) const NOISE: usize = 10;
/// Dry/wet.
pub(super) const MIX: usize = 11;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIX + 1;

/// What `Wavelyne Tape Echo`'s Medium selector offers.
const MEDIUM_TAPE: usize = 0;

/// ⛔ **Where the extra heads sit**, as a fraction of the set time.
///
/// ⚠ A tape echo's heads are at fixed distances down the tape, so head two is
/// not "the delay again" — it is a shorter tap of the same line. That is why a
/// three-head machine is a rhythm rather than a repeat.
const HEAD_TAPS: [f64; 3] = [1.0, 0.5, 0.75];

/// Everything `Wavelyne Tape Echo` needs one of per channel.
struct TapeEchoChannel {
    /// The tape path.
    tape: DelayLine,
    /// The bucket path.
    buckets: Bucket,
    /// The repeats' saturation.
    shaper: Shaper,
    /// The head's gap loss, which is what makes an old machine dull.
    gap: OnePole,
    /// ⛔ **How much has passed through lately**, which is what the hiss rides
    /// on — see the note where it is used.
    activity: f64,
    /// The noise generator's stream.
    ///
    /// ⛔ **Seeded per channel and never from a clock.** Two channels sharing a
    /// stream would put the same hiss on both, which is hiss up the middle
    /// rather than hiss; and a clock-seeded stream would make a bounce differ
    /// from what was heard.
    hiss: rng::Stream,
}

impl TapeEchoChannel {
    /// A channel sized for the rate.
    fn new(sample_rate: f64, seed: u64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (MAX_DELAY_S * sample_rate) as usize + 8;
        Self {
            tape: DelayLine::new(reserve),
            buckets: Bucket::new(reserve, sample_rate),
            shaper: Shaper::new(Curve::Tanh),
            gap: OnePole::new(12_000.0, sample_rate),
            activity: 0.0,
            hiss: rng::stream(seed, "spool/hiss"),
        }
    }

    /// Empty everything.
    fn reset(&mut self) {
        self.tape.reset();
        self.buckets.reset();
        self.shaper.reset();
        self.gap.reset();
        self.activity = 0.0;
    }
}

/// `Wavelyne Tape Echo` — the modelled tape and bucket-brigade echo.
pub(crate) struct TapeEcho {
    /// Its controls.
    params: Params,
    /// One of everything per channel.
    channels: Vec<TapeEchoChannel>,
    /// ⛔ **The transport's wobble — ONE, for both channels.**
    ///
    /// ⚠ Both channels ride the same tape past the same capstan, so they warble
    /// in lock step, and they always did: there used to be one generator per
    /// channel under a note saying it was so that they would NOT, but the two
    /// started together, were reset together and were advanced with the same
    /// arguments, so they drew the same numbers. One generator, advanced once a
    /// frame, is the same sound at half the `sin`s.
    wobble: Wobble,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// Feedback, smoothed — a drag across it is a very audible step.
    feedback: Smoothed,
    /// What went back into the line last sample, per channel.
    returned: [f64; CHANNELS],
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl TapeEcho {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: Vec::new(),
            wobble: Wobble::default(),
            mix: Smoothed::glide(0.3),
            feedback: Smoothed::glide(0.35),
            returned: [0.0; CHANNELS],
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for TapeEcho {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.channels = (0..CHANNELS)
            .map(|index| TapeEchoChannel::new(sample_rate, index as u64 + 1))
            .collect();
        self.wobble.reset();
        self.mix.prepare(sample_rate);
        self.feedback.prepare(sample_rate);
        self.settle();
        self.returned = [0.0; CHANNELS];
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(tape_echo::MIX) / 100.0);
        self.feedback
            .jump(self.params.get(tape_echo::FEEDBACK) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **A delay is not latency.** Its output is late because that is what
        // was asked for; the dry path is not late at all. Same rule `Wavelyne Delay`
        // states.
        0
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
        self.wobble.reset();
        self.returned = [0.0; CHANNELS];
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.channels.len() < CHANNELS {
            return;
        }
        let max_samples = MAX_DELAY_S * self.sample_rate - 4.0;
        let base = delay_samples(
            self.params.index_at(tape_echo::SYNC),
            self.params.get(tape_echo::TIME),
            &block.context,
            self.sample_rate,
            max_samples,
        );
        let bucketed = self.params.index_at(tape_echo::MEDIUM) != MEDIUM_TAPE;
        let stages = TAPE_ECHO_STAGES
            .get(self.params.index_at(tape_echo::STAGES))
            .copied()
            .unwrap_or(1_024);
        let heads = self.params.index_at(tape_echo::HEADS).clamp(0, 2) + 1;
        let wow = self.params.get(tape_echo::WOW) / 100.0;
        let flutter = self.params.get(tape_echo::FLUTTER) / 100.0;
        let age = self.params.get(tape_echo::AGE);
        let drive = level::from_db(self.params.get(tape_echo::SATURATION));
        let hiss = level::from_db(self.params.get(tape_echo::NOISE));

        self.mix.set(self.params.get(tape_echo::MIX) / 100.0);
        self.feedback
            .set(self.params.get(tape_echo::FEEDBACK) / 100.0);

        // ⛔ **Age is the gap loss.** A worn head has a wider effective gap, and
        // a wider gap cannot resolve short wavelengths — which is why an old
        // machine's repeats get duller each time round rather than quieter.
        let gap_hz = (14_000.0 * (1.0 - age * 0.85)).clamp(1_200.0, self.sample_rate * 0.45);
        // ⚠ **Depth in samples, not per cent of the delay.** A machine's
        // flutter is a fixed physical wobble; scaling it with the delay time
        // would make a long echo warble like a broken one.
        let wobble_depth = 0.0015 * self.sample_rate;

        for channel in &mut self.channels {
            channel.gap.set_frequency(gap_hz, self.sample_rate);
            if bucketed {
                channel.buckets.set_delay(base, stages);
                // ⚠ The clock whine rides on the Noise control, because on a
                // real part they come from the same place.
                channel
                    .buckets
                    .set_whine_db(self.params.get(tape_echo::NOISE) - 12.0);
            }
        }

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let feedback = self.feedback.advance();
            let dry = [left[index], right[index]];
            let mut wet = [0.0_f64; CHANNELS];
            // ⚠ Once a frame, for both channels — see `TapeEcho::wobble`.
            let wander = self.wobble.advance(wow, flutter, self.sample_rate);
            let position = (base + wander * wobble_depth).clamp(2.0, max_samples);
            // ⛔ Every head's tap, once a frame: the set time, then the
            // shorter taps OF THE SAME LINE — see `HEAD_TAPS`.
            let mut taps = [(0.0_f64, 0.0_f64); 3];
            for (which, (slot, tap)) in taps.iter_mut().zip(HEAD_TAPS).enumerate() {
                let level = if which == 0 { 1.0 } else { 0.6 };
                *slot = ((position * tap).max(2.0), level);
            }
            for (channel, state) in self.channels.iter_mut().enumerate().take(CHANNELS) {
                let (channel_index, state) = (channel, state);

                let into = dry[channel_index] + self.returned[channel_index] * feedback;
                let mut heard = 0.0;
                if bucketed {
                    // ⛔ **The bucket line is the whole path**, filters and all
                    // — see `Bucket`. Taps off it are still taps off one line.
                    //
                    // ⛔⛔ **CRD15 — AND IT IS WRITTEN ONCE.** Each extra head
                    // used to call `process` again, which WROTE the line again
                    // and advanced it: with three heads the "100 ms" echo came
                    // back at a third of that. One write, every tap read.
                    heard = state.buckets.process_taps(into, &taps[..heads]);
                } else {
                    state.tape.write(into);
                    for (tap, level) in &taps[..heads] {
                        heard += state.tape.read(*tap) * level;
                    }
                    heard = state.gap.process(heard);
                }

                // ⛔ **The saturation is INSIDE the loop.** A tape echo that
                // distorted on the way out would sound the same on every
                // repeat; the reason the fifth repeat is a smear is that each
                // one goes through the record stage again.
                let driven = state.shaper.process(heard * drive) / drive;
                // ⛔ **The hiss follows what is going through**, and that is a
                // product decision rather than a physical one.
                //
                // ▶ A real machine hisses whether or not anything is playing.
                // A plugin that hisses on a silent track is one a producer
                // removes the first time they solo a quiet passage and hear it
                // — and every tape emulation that ships does what this does.
                // ⚠ It also has to be true, or `silence_in_silence_out` fails,
                // which is the gate that catches a device making noise out of
                // nothing.
                let level = dry[channel_index].abs().max(driven.abs());
                state.activity = if level > state.activity {
                    level
                } else {
                    (state.activity - level).mul_add(0.9999, level)
                };
                let noise = if hiss > 1e-9 && state.activity > 1e-6 {
                    state.hiss.bipolar() * hiss * state.activity.min(1.0)
                } else {
                    0.0
                };
                wet[channel_index] = driven + noise;
                self.returned[channel_index] = driven;
            }
            left[index] = mix.mul_add(wet[0] - dry[0], dry[0]);
            right[index] = mix.mul_add(wet[1] - dry[1], dry[1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::echo::test_util::device;
    use crate::testing::{render, GATE_RATE};

    #[test]
    fn a_tape_echo_gets_duller_every_time_round() {
        // ⛔ **The saturation and the gap loss are INSIDE the loop.** A tape
        // echo whose repeats came back identical would be a digital delay with
        // hiss on it; the reason the fifth repeat is a smear is that every one
        // goes through the record stage and the head again.
        let mut spool = device("tape_echo");
        spool.set_param(tape_echo::SYNC, 0.0);
        spool.set_param(tape_echo::TIME, 100.0);
        spool.set_param(tape_echo::FEEDBACK, 80.0);
        spool.set_param(tape_echo::MIX, 100.0);
        spool.set_param(tape_echo::WOW, 0.0);
        spool.set_param(tape_echo::FLUTTER, 0.0);
        spool.set_param(tape_echo::NOISE, -96.0);

        // A burst of 6 kHz, then silence long enough for several repeats.
        let frames = 48_000;
        let mut input = vec![0.0_f64; frames];
        for (index, slot) in input.iter_mut().take(2_400).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 6_000.0 * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }
        let output = render(spool.as_mut(), &input, 128);
        let energy = |from: usize, to: usize| -> f64 {
            output[from..to].iter().map(|s| s * s).sum::<f64>().sqrt()
        };
        // ⚠ The first repeat lands at 100 ms = 4 800 samples; the fifth at
        // 24 000. Both windows are one burst long.
        let first = energy(4_800, 7_200);
        let fifth = energy(24_000, 26_400);
        assert!(first > 1e-4, "there were no repeats at all: {first}");
        assert!(
            fifth < first * 0.5,
            "the fifth repeat held {fifth:.5} of 6 kHz against the first's {first:.5}"
        );
    }

    #[test]
    fn a_bucket_echo_is_darker_than_a_tape_one_at_the_same_time() {
        // ⚠ The Medium selector has to be a different machine, not a label.
        let bright = |bucketed: bool| -> f64 {
            let mut spool = device("tape_echo");
            spool.set_param(tape_echo::SYNC, 0.0);
            spool.set_param(tape_echo::TIME, 400.0);
            spool.set_param(tape_echo::MEDIUM, if bucketed { 1.0 } else { 0.0 });
            spool.set_param(tape_echo::FEEDBACK, 0.0);
            spool.set_param(tape_echo::MIX, 100.0);
            spool.set_param(tape_echo::WOW, 0.0);
            spool.set_param(tape_echo::FLUTTER, 0.0);
            spool.set_param(tape_echo::AGE, 0.0);
            spool.set_param(tape_echo::NOISE, -96.0);
            let frames = 48_000;
            let input: Vec<f64> = (0..frames)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let phase = core::f64::consts::TAU * 8_000.0 * n as f64 / GATE_RATE;
                    0.5 * phase.sin()
                })
                .collect();
            let output = render(spool.as_mut(), &input, 128);
            output[24_000..]
                .iter()
                .fold(0.0_f64, |worst, s| worst.max(s.abs()))
        };
        let tape = bright(false);
        let bbd = bright(true);
        assert!(
            bbd < tape * 0.6,
            "8 kHz came back at {tape:.4} on tape and {bbd:.4} on buckets"
        );
    }

    #[test]
    fn a_bucket_brigade_with_three_heads_still_repeats_at_the_set_time() {
        // ⛔ **CRD15 — every extra head WROTE the line again.** A bucket line
        // is one line; three heads are three taps off it. Writing once per
        // head advanced the line three times a sample, so the "100 ms" echo
        // came back at a third of that.
        let mut spool = device("tape_echo");
        spool.set_param(tape_echo::SYNC, 0.0);
        spool.set_param(tape_echo::TIME, 100.0);
        spool.set_param(tape_echo::MEDIUM, 1.0);
        spool.set_param(tape_echo::STAGES, 2.0);
        spool.set_param(tape_echo::HEADS, 2.0);
        spool.set_param(tape_echo::FEEDBACK, 0.0);
        spool.set_param(tape_echo::MIX, 100.0);
        spool.set_param(tape_echo::WOW, 0.0);
        spool.set_param(tape_echo::FLUTTER, 0.0);
        spool.set_param(tape_echo::NOISE, -96.0);
        // ⚠ Noise, and the echoes found by correlation: a lone click would
        // have its repeat squashed by the compander, whose envelope has long
        // let go by the time the repeat comes back.
        let mut rng = crate::rng::stream(4, "test/spool/heads");
        let input: Vec<f64> = (0..48_000).map(|_| 0.3 * rng.bipolar()).collect();
        let output = render(spool.as_mut(), &input, 480);
        let correlation_at = |lag: usize| -> f64 {
            let mut cross = 0.0;
            let mut power_out = 0.0;
            let mut power_in = 0.0;
            for n in 12_000..48_000 {
                cross += output[n] * input[n - lag];
                power_out += output[n] * output[n];
                power_in += input[n - lag] * input[n - lag];
            }
            cross / (power_out * power_in).sqrt().max(1e-30)
        };
        let strongest_near = |ms: f64| -> f64 {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let centre = (ms / 1_000.0 * GATE_RATE) as usize;
            (centre - 40..centre + 40)
                .map(|lag| correlation_at(lag).abs())
                .fold(0.0_f64, f64::max)
        };
        // ⚠ The main head at the set time, and the other two as shorter taps
        // OF THE SAME LINE, at half and three quarters of it.
        for ms in [100.0, 50.0, 75.0] {
            let found = strongest_near(ms);
            assert!(
                found > 0.15,
                "no head at {ms} ms (correlation {found:.3}); at a third of the time: {:.3}",
                strongest_near(ms / 3.0)
            );
        }
    }
}
