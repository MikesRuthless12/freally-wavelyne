//! The time-based devices: `Relay` and `Veer`.
//!
//! ⛔ **`Relay` syncs to the transport's tempo**, and it does it from
//! [`crate::device::Context::tempo_bpm`] rather than from a number a producer
//! typed twice. A delay whose sync setting reads a stale tempo is the classic
//! way a device and the session disagree about the same thing.

use crate::delay::{AllPass, DelayLine, SincKernel};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{bound_feedback, Params, Smoothed, DIVISIONS};
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, Svf};
use crate::level;

/// The longest delay `Relay` offers, in seconds. ⚠ The line is reserved from
/// this once, at `prepare`.
const MAX_DELAY_S: f64 = 4.0;

/// ⛔ The diffusers' lengths in samples at 48 kHz — mutually prime, and
/// scaled to the running rate at `prepare` (CRD20) so a diffusion setting is
/// the same smear at every rate.
const DIFFUSER_LENGTHS: [f64; 4] = [142.0, 107.0, 379.0, 277.0];

/// ⚠ The shortest read the line's sinc head can make, in samples: the kernel
/// reaches fifteen samples either side.
const SHORTEST_READ: f64 = 15.0;

/// ⛔ How long `Relay`'s time takes to glide to a new setting, in seconds —
/// per SAMPLE, so it is the same glide at every period (CRD16). ⚠ About what
/// it was at a 480-frame period when it was counted in blocks.
const TIME_GLIDE_S: f64 = 0.64;

/// ⛔ **One delay line per channel — which is what makes it a stereo delay.**
///
/// ▶ Before the graph could carry two channels this was one line, so a stereo
/// source went in as a mono sum and came back mono. A delay is the device a
/// producer most expects to hear *across* the image, and now it can be.
///
/// ⚠ The diffusers' lengths are mutually prime so the four do not reinforce
/// each other into a pitched ring, and each channel gets its own set.
#[derive(Clone, Debug)]
struct RelayChannel {
    /// The line.
    line: DelayLine,
    /// The diffusion all-passes.
    diffusers: [AllPass; 4],
    /// The feedback path's low cut.
    low_cut: Svf,
    /// The feedback path's high cut.
    high_cut: Svf,
}

impl RelayChannel {
    /// A channel with its lines and filters at their defaults.
    fn new() -> Self {
        Self {
            line: DelayLine::new(8),
            diffusers: Self::diffusers_at(48_000.0),
            low_cut: Svf::default(),
            high_cut: Svf::default(),
        }
    }

    /// The four diffusers, their lengths scaled to `sample_rate` and rounded
    /// to whole samples — an all-pass at a whole-sample length skips the
    /// interpolator.
    fn diffusers_at(sample_rate: f64) -> [AllPass; 4] {
        core::array::from_fn(|index| {
            let length = (DIFFUSER_LENGTHS[index] * sample_rate / 48_000.0)
                .round()
                .max(1.0);
            // ⚠ At a coefficient of zero: `process` sets it from the
            // Diffusion control every block.
            AllPass::new(length, 0.0)
        })
    }

    /// ⛔ **How late the four diffusers make a sample**, in samples, as a pure
    /// delay — each all-pass reads its line before it writes, so a length of
    /// `n` is `n + 1` samples late at a coefficient of zero.
    fn diffuser_delay(sample_rate: f64) -> f64 {
        DIFFUSER_LENGTHS
            .iter()
            .map(|length| (length * sample_rate / 48_000.0).round().max(1.0) + 1.0)
            .sum()
    }

    /// Empty everything.
    fn reset(&mut self) {
        self.line.reset();
        for diffuser in &mut self.diffusers {
            diffuser.reset();
        }
        self.low_cut.reset();
        self.high_cut.reset();
    }
}

/// `Relay` — the clean tempo-synced digital delay.
pub(crate) struct Relay {
    /// Its controls.
    params: Params,
    /// One line and one set of filters per channel.
    channels: [RelayChannel; CHANNELS],
    /// ⛔ What the ducker listens to — **shared**, because the ducking is a
    /// property of the source rather than of a side. Two duckers would move the
    /// image every time a vocal favoured one channel.
    ducker: Follower,
    /// The delay time, smoothed so a knob move glides rather than clicking.
    time: Smoothed,
    /// ⛔ How late the diffusers make a sample — see
    /// [`RelayChannel::diffuser_delay`] and CRD6 in `process`.
    diffuser_delay: f64,
    /// ⚠ **Whether the next block starts the time where it IS rather than
    /// gliding to it** — true after `prepare`, `settle` and `reset`, which do
    /// not know the session's tempo; the first block does (CRD16).
    fresh: bool,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// ⛔ **The sinc head's weights, kept while the read's fraction holds** —
    /// TASK-424: a held delay reads the same fraction frame after frame, and
    /// solving its 32 weights twice a frame a channel was a quarter of the
    /// period. ⚠ Two: the read through the diffusers and the direct read sit
    /// a whole number of samples apart, but a float's rounding can give them
    /// fractions a bit apart, and one kernel would then be solved every read.
    /// Both channels read the same fraction, so they share them.
    heads: [SincKernel; 2],
}

/// `Relay`'s control indices, in panel order.
mod relay {
    /// Free-running time.
    pub(super) const TIME: usize = 0;
    /// Which division, or Free.
    pub(super) const SYNC: usize = 1;
    /// Feedback.
    pub(super) const FEEDBACK: usize = 2;
    /// Diffusion.
    pub(super) const DIFFUSION: usize = 3;
    /// How far the dry input ducks the wet return.
    pub(super) const DUCK: usize = 4;
    /// How fast the ducking lets go.
    pub(super) const DUCK_RELEASE: usize = 5;
    /// Low cut in the feedback path.
    pub(super) const LOW_CUT: usize = 6;
    /// High cut in the feedback path.
    pub(super) const HIGH_CUT: usize = 7;
    /// Hold what is in the line.
    pub(super) const FREEZE: usize = 8;
    /// Dry/wet.
    pub(super) const MIX: usize = 9;
}

impl Relay {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: core::array::from_fn(|_| RelayChannel::new()),
            ducker: Follower::new(Detection::Peak, 0.002, 0.15, 48_000.0),
            time: Smoothed::seconds(0.0, TIME_GLIDE_S),
            diffuser_delay: RelayChannel::diffuser_delay(48_000.0),
            fresh: true,
            sample_rate: 48_000.0,
            heads: [SincKernel::new(), SincKernel::new()],
        }
    }

    /// ⛔ **The delay in samples the controls and the session ask for.**
    ///
    /// ⚠ The sync setting reads the *session's* tempo, so a tempo change moves
    /// the delay without anybody touching the device. A device that cached a
    /// tempo would be the second opinion this avoids.
    fn target_samples(&self, tempo_bpm: f64) -> f64 {
        let choice = self.params.index_at(relay::SYNC);
        let seconds = match DIVISIONS.get(choice).copied() {
            Some(division) if division > 0.0 => {
                let beat = 60.0 / tempo_bpm.clamp(20.0, 400.0);
                beat * division
            }
            _ => self.params.get(relay::TIME) / 1_000.0,
        };
        (seconds * self.sample_rate).clamp(1.0, self.channels[0].line.max_delay())
    }
}

impl StockDevice for Relay {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let capacity = (MAX_DELAY_S * sample_rate) as usize + 64;
        for channel in &mut self.channels {
            channel.line = DelayLine::new(capacity);
            channel.diffusers = RelayChannel::diffusers_at(sample_rate);
            channel.low_cut = Svf::new(Band::high_pass(120.0, 0.707), sample_rate);
            channel.high_cut = Svf::new(Band::low_pass(8_000.0, 0.707), sample_rate);
        }
        self.diffuser_delay = RelayChannel::diffuser_delay(sample_rate);
        self.ducker = Follower::new(Detection::Peak, 0.002, 0.15, sample_rate);
        self.time.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        // ⚠ The tempo is the session's and arrives with the first block, so
        // the time is put where it is THEN rather than at a guessed 120.
        self.fresh = true;
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ A delay is not latency. The dry path through this device is
        // instantaneous; the wet path is late on purpose and the producer set
        // how late. Reporting the delay time here would make the graph pull
        // every other track back by it, which is the opposite of what is
        // wanted.
        0
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
        self.ducker.reset();
        self.fresh = true;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let feedback = self.params.get(relay::FEEDBACK) / 100.0;
        let diffusion = self.params.get(relay::DIFFUSION) / 100.0;
        let duck_db = self.params.get(relay::DUCK);
        let freeze = self.params.on(relay::FREEZE);
        let mix = self.params.get(relay::MIX) / 100.0;

        let target = self.target_samples(block.context.tempo_bpm);
        if self.fresh {
            self.time.jump(target);
            self.fresh = false;
        }
        self.time.set(target);
        let diffuser_delay = self.diffuser_delay;
        for channel in &mut self.channels {
            channel.low_cut.set(
                Band::high_pass(self.params.get(relay::LOW_CUT), 0.707),
                self.sample_rate,
            );
            channel.high_cut.set(
                Band::low_pass(self.params.get(relay::HIGH_CUT), 0.707),
                self.sample_rate,
            );
            for diffuser in &mut channel.diffusers {
                diffuser.set_gain(0.7 * diffusion);
            }
        }
        self.ducker.set_times(
            0.002,
            self.params.get(relay::DUCK_RELEASE) / 1_000.0,
            self.sample_rate,
        );

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let inputs = [left[index], right[index]];
            // ⚠ **The time advances ONCE per frame**, not once per channel: two
            // advances would glide at twice the rate, and the two channels
            // would read the line at different distances — which is a chorus,
            // not a delay.
            let time = self.time.advance();

            // ⛔ **The ducker's envelope comes from the DRY input, not from the
            // wet return** — the row says so, and it is the difference between
            // a delay that gets out of the way of a vocal and one that ducks
            // itself into silence. ⚠ From the louder side, so the ducking does
            // not move the image.
            let loudest = inputs[0].abs().max(inputs[1].abs());
            // ⚠ A NaN on the input must not become a ducker stuck at NaN.
            let loudest = if loudest.is_finite() { loudest } else { 0.0 };
            let envelope = self.ducker.process(loudest);
            let duck = if duck_db > 0.0 {
                level::from_db(-duck_db * envelope.min(1.0))
            } else {
                1.0
            };

            for (index_of, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let channel = &mut self.channels[index_of];
                let dry = inputs[index_of];
                // ⛔ **The sinc head, because a moving read is what a delay
                // does.** The Lagrange head is 45 dB accurate; on a time knob
                // being dragged that is audible as a dull sweep. See
                // `crate::delay`.
                //
                // ⛔⛔ **CRD6 — THE DIFFUSERS ARE IN THE LOOP, SO THEIR DELAY
                // COMES OFF THE LINE'S.** An all-pass at a Diffusion of zero is
                // a pure delay of its own length, and four of them sat between
                // the line and the feedback: every repeat came back 909
                // samples late and the error ADDED UP — the fourth sixteenth
                // landed a 32nd late. The line is now read that much sooner
                // (and one sample sooner for its own read-before-write), so
                // the repeats land on the grid with the diffusers at any
                // setting. ⚠ A time shorter than the diffusers themselves
                // cannot be shortened by them: at a Diffusion of zero it reads
                // the line direct instead, and above zero it is as close as
                // the diffusers allow.
                // ⛔ TASK-424: `read_sinc_kept`, `read_sinc`'s own bits.
                let compensated = time - 1.0 - diffuser_delay;
                let [diffused_head, direct_head] = &mut self.heads;
                let mut diffused = channel
                    .line
                    .read_sinc_kept(compensated.max(SHORTEST_READ), diffused_head);
                for diffuser in &mut channel.diffusers {
                    diffused = diffuser.process(diffused);
                }
                let mut wet = if compensated >= SHORTEST_READ || diffusion > 0.0 {
                    diffused
                } else {
                    channel.line.read_sinc_kept(time - 1.0, direct_head)
                };
                let cut = channel.low_cut.process(wet);
                wet = channel.high_cut.process(cut);

                // ⛔⛔ **Only what RECIRCULATES is bounded — CRD14.** The first
                // fix bounded dry and feedback together, so a +6 dBFS input
                // went into the line at 1.48 even at zero feedback and its
                // echo came back two and a half decibels low and tanh-bent.
                // The input is written as it came — only a non-finite sample
                // is written as silence, or it would live in the diffusers'
                // own loops for ever — and only the fed-back part, which is
                // what can run away, goes through [`bound_feedback`].
                let recirculating = if freeze {
                    // ⚠ Freeze holds what is there rather than muting the
                    // input: a freeze that stopped writing AND stopped feeding
                    // back would decay to nothing, which is not what the word
                    // means.
                    wet
                } else {
                    feedback * wet
                };
                let arriving = if freeze || !dry.is_finite() { 0.0 } else { dry };
                channel.line.write(arriving + bound_feedback(recirculating));
                lane[index] = mix.mul_add(wet * duck - dry, dry);
            }
        }
    }
}

/// ⛔ **One ladder of all-passes per channel, ONE LFO for both.**
///
/// ⚠ Two free-running LFOs would drift apart and turn a phaser into two
/// phasers; one LFO with a per-channel offset is how a stereo phaser is built,
/// and the offset arrives with the Stereo Offset control its row names.
#[derive(Clone, Copy, Debug)]
struct VeerChannel {
    /// Up to twenty-four one-pole all-pass stages.
    stages: [Svf; 24],
    /// The feedback store.
    feedback_store: f64,
    /// The envelope follower, for the Envelope Amount control.
    follower: Follower,
}

/// `Veer` — the phaser.
pub(crate) struct Veer {
    /// Its controls.
    params: Params,
    /// One ladder per channel.
    channels: [VeerChannel; CHANNELS],
    /// The LFO's phase, in turns. ⚠ Shared — see [`VeerChannel`].
    phase: f64,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// `Veer`'s control indices, in panel order.
mod veer {
    /// How many stages.
    pub(super) const STAGES: usize = 0;
    /// LFO rate.
    pub(super) const RATE: usize = 1;
    /// LFO depth.
    pub(super) const DEPTH: usize = 2;
    /// Centre frequency.
    pub(super) const CENTRE: usize = 3;
    /// How far the notches spread.
    pub(super) const SPREAD: usize = 4;
    /// Resonant feedback.
    pub(super) const FEEDBACK: usize = 5;
    /// How much the input's envelope moves the centre.
    pub(super) const ENVELOPE: usize = 6;
    /// Dry/wet.
    pub(super) const MIX: usize = 7;
    /// Output.
    pub(super) const OUTPUT: usize = 8;
}

impl Veer {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: [VeerChannel {
                stages: [Svf::default(); 24],
                feedback_store: 0.0,
                follower: Follower::new(Detection::Rms, 0.01, 0.1, 48_000.0),
            }; CHANNELS],
            phase: 0.0,
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Veer {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        for channel in &mut self.channels {
            channel.follower = Follower::new(Detection::Rms, 0.01, 0.1, sample_rate);
            for stage in &mut channel.stages {
                *stage = Svf::new(
                    Band {
                        shape: crate::filter::Shape::AllPass,
                        freq_hz: 900.0,
                        q: 0.5,
                        gain_db: 0.0,
                    },
                    sample_rate,
                );
            }
        }
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(veer::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            for stage in &mut channel.stages {
                stage.reset();
            }
            channel.feedback_store = 0.0;
            channel.follower.reset();
        }
        self.phase = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let count = self.params.index_at(veer::STAGES).clamp(4, 24);
        let rate = self.params.get(veer::RATE);
        let depth = self.params.get(veer::DEPTH) / 100.0;
        let centre = self.params.get(veer::CENTRE);
        let spread = self.params.get(veer::SPREAD);
        let feedback = self.params.get(veer::FEEDBACK) / 100.0;
        let envelope_amount = self.params.get(veer::ENVELOPE) / 100.0;
        let mix = self.params.get(veer::MIX) / 100.0;
        self.output
            .set(level::from_db(self.params.get(veer::OUTPUT)));
        let phase_step = rate / self.sample_rate;

        // ⛔ **How far above the sweep each stage sits** — a per-block table.
        // ⚠ It depends on the stage and the Spread control and nothing else, so
        // solving its `powf` per stage per sample was twenty-four of them a
        // frame for numbers that cannot change inside a block.
        let mut fan = [0.0_f64; 24];
        for (at, ratio) in fan.iter_mut().take(count).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let fraction = at as f64 / count.max(1) as f64;
            *ratio = 2.0_f64.powf(fraction * spread);
        }

        let frames = block.frames();
        let sample_rate = self.sample_rate;
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⚠ **One LFO, advanced once per frame.** Advancing it inside each
            // channel's loop would run it at twice the rate a producer set.
            self.phase = (self.phase + phase_step).fract();
            let lfo = (core::f64::consts::TAU * self.phase).sin();
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let output = self.output.advance();

            for (which, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let channel = &mut self.channels[which];
                let dry = lane[index];
                let envelope = channel.follower.process(dry);
                // ⛔ **The notches move together**, which is what an all-pass
                // chain does and a bank of independent notches does not: one
                // sweep value sets the whole ladder and the spread fans them
                // across it.
                let sweep = depth.mul_add(lfo, envelope_amount * envelope.min(1.0));
                let base = centre * 2.0_f64.powf(sweep * spread * 0.5);

                // ⛔ Feedback taken BEFORE the last stage, per the row.
                let mut signal = feedback.mul_add(channel.feedback_store, dry);
                let mut before_last = signal;
                for (at, (stage, ratio)) in
                    channel.stages.iter_mut().zip(fan).take(count).enumerate()
                {
                    let freq = (base * ratio).clamp(20.0, 20_000.0);
                    stage.set(
                        Band {
                            shape: crate::filter::Shape::AllPass,
                            freq_hz: freq,
                            q: 0.5,
                            gain_db: 0.0,
                        },
                        sample_rate,
                    );
                    if at + 1 == count {
                        before_last = signal;
                    }
                    signal = stage.process(signal);
                }
                channel.feedback_store = before_last;
                lane[index] = mix.mul_add(signal - dry, dry) * output;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Context;
    use crate::registry;
    use crate::testing::{render, silence_in_silence_out, sine, GATE_RATE};

    #[test]
    fn the_index_constants_name_the_controls_the_registry_has() {
        let check = |type_id: &str, ids: &[&str]| {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), ids.len(), "{type_id}");
            for (index, id) in ids.iter().enumerate() {
                assert_eq!(spec.params[index].id, *id, "{type_id} at {index}");
            }
        };
        check(
            "relay",
            &[
                "time",
                "sync",
                "feedback",
                "diffusion",
                "duck",
                "duck_release",
                "low_cut",
                "high_cut",
                "freeze",
                "mix",
            ],
        );
        assert_eq!(relay::MIX, 9);
        check(
            "veer",
            &[
                "stages", "rate", "depth", "centre", "spread", "feedback", "envelope", "mix",
                "output",
            ],
        );
        assert_eq!(veer::OUTPUT, 8);
    }

    #[test]
    fn a_synced_delay_follows_the_sessions_tempo_and_not_its_own_knob() {
        // ⛔ The property that stops a device and a session disagreeing. The
        // Time knob is left alone; only the tempo moves.
        let spec = registry::find("relay").expect("in the roster");
        let echo_at = |tempo: f64| {
            let mut device = Relay::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(relay::SYNC, 5.0); // 1/4
            device.set_param(relay::FEEDBACK, 0.0);
            device.set_param(relay::MIX, 100.0);
            device.set_param(relay::LOW_CUT, 20.0);
            device.set_param(relay::HIGH_CUT, 20_000.0);

            // ⚠ **Planar, so the flat buffer is not the signal.** A block is
            // the left channel then the right, so chunking one long array and
            // then scanning it end to end reads L, R, L, R in 256-frame
            // stripes — which is what made the first version of this test
            // report an echo at 47935 samples.
            let block = 512;
            let frames = 96_000;
            let context = Context {
                sample_rate: GATE_RATE,
                tempo_bpm: tempo,
                rolling: true,
                ..Context::default()
            };
            let mut scratch = vec![0.0_f64; block * crate::device::CHANNELS];
            let mut heard = Vec::with_capacity(frames);
            let mut at = 0;
            while at < frames {
                let take = block.min(frames - at);
                scratch.fill(0.0);
                if at == 0 {
                    scratch[64] = 1.0;
                    scratch[block + 64] = 1.0;
                }
                {
                    let (head, rest) = scratch.split_at_mut(block);
                    let mut frame = Block {
                        lanes: [&mut head[..take], &mut rest[..take]],
                        notes: &[],
                        context,
                    };
                    device.process(&mut frame);
                }
                heard.extend_from_slice(&scratch[..take]);
                at += take;
            }
            heard
                .iter()
                .enumerate()
                .skip(200)
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .map(|(index, _)| index - 64)
        };
        // A quarter note at 120 bpm is 0.5 s; at 60 bpm it is 1.0 s.
        let fast = echo_at(120.0).expect("an echo");
        let slow = echo_at(60.0).expect("an echo");
        #[allow(clippy::cast_precision_loss)]
        let expected_fast = (0.5 * GATE_RATE) as usize;
        assert!(
            fast.abs_diff(expected_fast) < 2_000,
            "120 bpm echoed at {fast}, expected about {expected_fast}"
        );
        assert!(
            slow > fast * 3 / 2,
            "halving the tempo did not lengthen the delay ({fast} then {slow})"
        );
    }

    /// Where each of the first `count` repeats of an impulse lands, in samples
    /// after the impulse.
    fn repeats(device: &mut dyn StockDevice, count: usize, spacing: usize) -> Vec<usize> {
        let mut input = vec![0.0_f64; spacing * (count + 1) + 4_800];
        input[100] = 1.0;
        let output = render(device, &input, 480);
        (1..=count)
            .map(|repeat| {
                let expected = 100 + spacing * repeat;
                let from = expected - spacing / 2;
                let to = (expected + spacing / 2).min(output.len());
                let (at, _) = output[from..to]
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                    .expect("a window");
                from + at - 100
            })
            .collect()
    }

    #[test]
    fn a_sixteenth_at_120_bpm_repeats_every_125_milliseconds() {
        // ⛔⛔ **CRD6 — THE DIFFUSERS WERE A SECOND DELAY IN THE LOOP.**
        //
        // ▶ Four all-passes sat between the line and the feedback, and an
        // all-pass at a Diffusion of zero is a PURE DELAY of its own length.
        // So every repeat came back 909 samples — 19 ms — later than the tempo
        // said, and the error ADDED UP: the fourth sixteenth landed a whole
        // 32nd late. A tempo-synced delay that drifts off the grid is the one
        // thing it must not do.
        let spec = registry::find("relay").expect("in the roster");
        let mut device = Relay::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(relay::SYNC, 1.0); // 1/16
        device.set_param(relay::FEEDBACK, 70.0);
        device.set_param(relay::MIX, 100.0);
        device.set_param(relay::LOW_CUT, 20.0);
        device.set_param(relay::HIGH_CUT, 20_000.0);
        let spacing = 6_000; // 125 ms at 48 kHz
        for (repeat, at) in repeats(&mut device, 4, spacing).into_iter().enumerate() {
            let expected = spacing * (repeat + 1);
            assert!(
                at.abs_diff(expected) <= 1,
                "repeat {} landed at {at}, expected {expected}",
                repeat + 1
            );
        }
        // ⚠ And with the diffusers working, the repeats are still on time.
        //
        // ⛔ **Measured by where each repeat's ENERGY sits, not by its
        // loudest sample.** A diffused repeat is a smear, and its loudest
        // sample can land a diffuser's length either side of the beat
        // depending on how the smear's taps happen to add — the first version
        // of this check picked the peak and read 908 samples early on a
        // repeat that was on time. An all-pass's energy centroid is exactly
        // its own delay at every coefficient, which is the delay the line is
        // shortened by; so the centroid is the timing, and it is on the beat.
        let mut diffused = Relay::new(spec);
        diffused.prepare(GATE_RATE, 512);
        diffused.set_param(relay::SYNC, 1.0);
        diffused.set_param(relay::FEEDBACK, 70.0);
        diffused.set_param(relay::DIFFUSION, 60.0);
        diffused.set_param(relay::MIX, 100.0);
        diffused.set_param(relay::LOW_CUT, 20.0);
        diffused.set_param(relay::HIGH_CUT, 20_000.0);
        let mut input = vec![0.0_f64; spacing * 4 + 4_800];
        input[100] = 1.0;
        let output = render(&mut diffused, &input, 480);
        for repeat in 1..=3 {
            let expected = 100 + spacing * repeat;
            let (from, to) = (expected - spacing / 2, expected + spacing / 2);
            let (mut weighted, mut energy) = (0.0, 0.0);
            for (at, sample) in output.iter().enumerate().take(to).skip(from) {
                #[allow(clippy::cast_precision_loss)]
                let at = at as f64;
                weighted += at * sample * sample;
                energy += sample * sample;
            }
            let centroid = weighted / energy.max(1e-30);
            #[allow(clippy::cast_precision_loss)]
            let expected = expected as f64;
            assert!(
                (centroid - expected).abs() < 100.0,
                "diffused, repeat {repeat}'s energy sat at {centroid:.0}, expected {expected}"
            );
        }
    }

    #[test]
    fn feedback_past_unity_saturates_rather_than_running_away() {
        // ⛔ **CRD14 — 110 % feedback and nothing to stop it.** Every repeat
        // was a tenth louder than the last, without limit, until the line held
        // infinities and then NaN — and a NaN in a feedback loop never leaves.
        let spec = registry::find("relay").expect("in the roster");
        let mut device = Relay::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(relay::SYNC, 0.0);
        device.set_param(relay::TIME, 50.0);
        device.set_param(relay::FEEDBACK, 110.0);
        device.set_param(relay::MIX, 100.0);
        device.set_param(relay::LOW_CUT, 20.0);
        device.set_param(relay::HIGH_CUT, 20_000.0);
        let mut input = vec![0.0_f64; 48_000 * 20];
        for (index, slot) in input.iter_mut().take(1_200).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 440.0 * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }
        let output = render(&mut device, &input, 480);
        let late = output[48_000 * 19..]
            .iter()
            .fold(0.0_f64, |worst, s| worst.max(s.abs()));
        assert!(
            late.is_finite() && late < 2.0,
            "twenty seconds in, the loop was at {late}"
        );
        assert!(
            late > 0.05,
            "past unity should self-oscillate, not die: {late}"
        );
    }

    #[test]
    fn a_hot_input_is_echoed_whole_rather_than_saturated_at_no_feedback() {
        // ⛔⛔ **The loop's bound wrapped the INPUT too.** CRD14's first fix
        // bounded everything written to the line — dry plus feedback — so a
        // +6 dBFS peak went in as 1.48 even at zero feedback, and its echo
        // came back two and a half decibels low and tanh-bent. Only what
        // RECIRCULATES can run away; only that is bounded.
        let spec = registry::find("relay").expect("in the roster");
        let mut device = Relay::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(relay::SYNC, 0.0);
        device.set_param(relay::TIME, 50.0);
        device.set_param(relay::FEEDBACK, 0.0);
        device.set_param(relay::MIX, 100.0);
        device.set_param(relay::LOW_CUT, 20.0);
        device.set_param(relay::HIGH_CUT, 20_000.0);
        let mut input = vec![0.0_f64; 9_600];
        for (index, slot) in input.iter_mut().take(1_200).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 440.0 * index as f64 / GATE_RATE;
            *slot = 2.0 * phase.sin();
        }
        let output = render(&mut device, &input, 480);
        // ⚠ 50 ms is 2 400 samples: the echo of the burst is 2 400..3 600.
        let echo = output[2_600..3_400]
            .iter()
            .fold(0.0_f64, |most, sample| most.max(sample.abs()));
        assert!(
            (echo - 2.0).abs() < 0.1,
            "a +6 dBFS input came back at {echo:.3} with no feedback"
        );
    }

    #[test]
    fn a_nan_on_the_input_does_not_live_in_the_line_for_ever() {
        // ⛔ CRD14's other half: one bad sample from upstream is one bad
        // sample, not a delay that answers NaN until it is rebuilt.
        let spec = registry::find("relay").expect("in the roster");
        let mut device = Relay::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(relay::SYNC, 0.0);
        device.set_param(relay::TIME, 50.0);
        device.set_param(relay::FEEDBACK, 60.0);
        let mut input = sine(440.0, 0.3, 48_000, GATE_RATE);
        input[1_000] = f64::NAN;
        let output = render(&mut device, &input, 480);
        assert!(
            output[4_800..].iter().all(|s| s.is_finite()),
            "a single NaN on the input was still coming out of the line"
        );
    }

    #[test]
    fn a_delay_declares_no_latency_because_a_delay_is_not_latency() {
        // ⚠ Reporting the delay time would make the graph pull every other
        // track back by it, which is the opposite of what is wanted.
        let mut device = registry::build("relay", GATE_RATE, 512).expect("built");
        assert_eq!(device.latency_samples(), 0);
        device.set_param(relay::TIME, 4_000.0);
        assert_eq!(device.latency_samples(), 0);
    }

    #[test]
    fn freeze_holds_what_is_in_the_line_rather_than_letting_it_decay() {
        let spec = registry::find("relay").expect("in the roster");
        let mut device = Relay::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(relay::SYNC, 0.0);
        device.set_param(relay::TIME, 100.0);
        device.set_param(relay::FEEDBACK, 50.0);
        device.set_param(relay::MIX, 100.0);
        device.set_param(relay::LOW_CUT, 20.0);
        device.set_param(relay::HIGH_CUT, 20_000.0);

        let input = sine(440.0, 0.5, 24_000, GATE_RATE);
        let primed = render(&mut device, &input, 256);
        assert!(primed.iter().any(|sample| sample.abs() > 0.05));

        device.set_param(relay::FREEZE, 1.0);
        let held = render(&mut device, &vec![0.0; 96_000], 256);
        let late = &held[80_000..];
        let energy = late.iter().map(|s| s * s).sum::<f64>() / late.len() as f64;
        assert!(
            energy.sqrt() > 0.001,
            "the freeze decayed to {}",
            energy.sqrt()
        );
    }

    #[test]
    fn a_phaser_moves_and_a_stopped_one_does_not() {
        // ⚠ **The control: a phaser whose LFO did nothing would still colour
        // the signal**, so "it changed the sound" is not the test. The output
        // has to change OVER TIME — which is the spread of its own level across
        // many short windows, not the difference between two of them. Two
        // windows can land on the same point of the sweep and read as static.
        let spec = registry::find("veer").expect("in the roster");
        let movement = |rate: f64| {
            let mut device = Veer::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(veer::RATE, rate);
            device.set_param(veer::DEPTH, 100.0);
            device.set_param(veer::MIX, 50.0);
            let input = sine(700.0, 0.5, 192_000, GATE_RATE);
            let output = render(&mut device, &input, 256);
            let levels: Vec<f64> = output[48_000..]
                .chunks(4_000)
                .map(|slice| crate::testing::magnitude_at(slice, 700.0, GATE_RATE))
                .collect();
            let high = levels.iter().copied().fold(0.0_f64, f64::max);
            let low = levels.iter().copied().fold(f64::MAX, f64::min);
            high - low
        };
        let moving = movement(2.0);
        let still = movement(0.01);
        assert!(
            moving > still + 0.01,
            "the LFO rate changed nothing (moving {moving:.4}, still {still:.4})"
        );
    }

    #[test]
    fn neither_time_device_makes_a_sound_out_of_silence() {
        for type_id in ["relay", "veer"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }
}
