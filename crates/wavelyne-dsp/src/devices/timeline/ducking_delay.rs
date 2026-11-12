// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Ducking Delay
// ─────────────────────────────────────────────────────────────────────────────

use super::{approach, beats_away, ducking_delay, BEATS_PER_BAR};
use crate::delay::DelayLine;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::filter::{Band, Svf};
use crate::level;

/// The flat Q every simple filter here uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

// `Wavelyne Ducking Delay`'s control indices, in panel order.
/// Which division a repeat waits.
pub(super) const TIME: usize = 0;
/// How much comes back.
pub(super) const FEEDBACK: usize = 1;
/// What happens at the boundary.
pub(super) const ACTION: usize = 2;
/// How far before it starts happening.
pub(super) const APPROACH: usize = 3;
/// How far the tail ducks.
pub(super) const DUCK: usize = 4;
/// Low cut in the loop.
pub(super) const FILTER_LOW: usize = 5;
/// High cut in the loop.
pub(super) const FILTER_HIGH: usize = 6;
/// How far apart the two sides are.
pub(super) const SPREAD: usize = 7;
/// Dry/wet.
pub(super) const MIX: usize = 8;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIX + 1;

/// What `Wavelyne Ducking Delay` does at a boundary.
const ACTION_DUCK: usize = 0;

/// Halve the time into it.
const ACTION_HALVE: usize = 1;

/// Empty the line at it.
const ACTION_FLUSH: usize = 2;

/// The divisions it offers, in beats. ⚠ The same table every delay uses.
const DUCKING_DELAY_DIVISIONS: [f64; 6] = [0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 1.0, 2.0];

/// The longest it holds, in seconds.
const DUCKING_DELAY_MAX_S: f64 = 4.0;

/// `Wavelyne Ducking Delay` — the delay that clears itself before the drop.
pub(crate) struct DuckingDelay {
    /// Its controls.
    params: Params,
    /// The lines.
    lines: Vec<DelayLine>,
    /// The loop's tone, per channel.
    tone: [[Svf; 2]; CHANNELS],
    /// What came back last sample.
    returned: [f64; CHANNELS],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The boundary's own gain on the tail, smoothed.
    ducking: Smoothed,
    /// ⛔ How far the boundary was at the last sample, in beats — so a
    /// crossing is seen on the sample it happens.
    last_away: Option<f64>,
    /// ⛔ **Samples left of a flush**: the wet is silent and nothing is fed
    /// back until the line holds nothing from before the boundary.
    flushing: f64,
    /// ⚠ **Samples left in which nothing is written at all** — half a tick
    /// after a flush's crossing. The context counts the boundary in whole
    /// ticks, so the crossing can be seen up to half a tick early, and the
    /// build-up played in that half tick would otherwise be the one echo left
    /// on the drop.
    unwritten: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// ⛔ How long the boundary's own gain takes to follow a jump, in seconds —
/// per sample. ⚠ The approach is already a raised cosine; this only rounds
/// off a window opening or an action changing mid-approach.
const DUCKING_DELAY_DUCK_GLIDE_S: f64 = 0.03;

impl DuckingDelay {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            lines: Vec::new(),
            tone: [[Svf::default(); 2]; CHANNELS],
            returned: [0.0; CHANNELS],
            mix: Smoothed::glide(0.3),
            ducking: Smoothed::seconds(1.0, DUCKING_DELAY_DUCK_GLIDE_S),
            last_away: None,
            flushing: 0.0,
            unwritten: 0.0,
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for DuckingDelay {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (DUCKING_DELAY_MAX_S * sample_rate) as usize + 8;
        self.lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.returned = [0.0; CHANNELS];
        self.mix.prepare(sample_rate);
        self.ducking.prepare(sample_rate);
        self.ducking.jump(1.0);
        self.last_away = None;
        self.flushing = 0.0;
        self.unwritten = 0.0;
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(ducking_delay::MIX) / 100.0);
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
        for line in &mut self.lines {
            line.reset();
        }
        for channel in &mut self.tone {
            for filter in channel {
                filter.reset();
            }
        }
        self.returned = [0.0; CHANNELS];
        self.ducking.jump(1.0);
        self.last_away = None;
        self.flushing = 0.0;
        self.unwritten = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.lines.len() < CHANNELS {
            return;
        }
        let beats = DUCKING_DELAY_DIVISIONS
            .get(self.params.index_at(ducking_delay::TIME))
            .copied()
            .unwrap_or(0.5);
        let per_beat = self.sample_rate * 60.0 / block.context.tempo_bpm.max(1.0);
        let action = self.params.index_at(ducking_delay::ACTION);
        let window = self.params.get(ducking_delay::APPROACH) * BEATS_PER_BAR;
        let duck_db = self.params.get(ducking_delay::DUCK);
        let spread = self.params.get(ducking_delay::SPREAD) / 1_000.0 * self.sample_rate;
        let feedback_set = self.params.get(ducking_delay::FEEDBACK) / 100.0;
        let time_set = beats * per_beat;
        // ⚠ The furthest back a read reaches, so a flush knows when the line
        // holds nothing from before the boundary.
        let reach = time_set + spread + 8.0;
        // ⚠ Half a tick of the context's own resolution, in samples.
        let half_tick = per_beat / f64::from(block.context.ppq.max(1)) * 0.5;
        let section_ticks = block.context.lookahead.next_section_ticks;
        let context = block.context;

        for channel in 0..CHANNELS {
            self.tone[channel][0].set(
                Band::high_pass(self.params.get(ducking_delay::FILTER_LOW), FLAT_Q),
                self.sample_rate,
            );
            self.tone[channel][1].set(
                Band::low_pass(self.params.get(ducking_delay::FILTER_HIGH), FLAT_Q),
                self.sample_rate,
            );
        }
        self.mix.set(self.params.get(ducking_delay::MIX) / 100.0);

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔⛔ **THE BOUNDARY IS SCHEDULED, NOT REACTED TO — AND PER
            // SAMPLE.** A producer sets "flush on the bar line" and the tail is
            // gone *at* the line rather than a few milliseconds after it.
            //
            // ▶ The distance used to be read once per BLOCK, so Halve moved
            // the read head in a staircase — a jump every 480 frames, heard as
            // a click at the period, and a different staircase at every host.
            // The context says where the boundary is at the block's first
            // frame; every frame after it is that much closer.
            let away = beats_away(section_ticks, index, &context, self.sample_rate);
            let crossed = match (self.last_away, away) {
                (Some(before), now) if before > 0.0 && before <= window => match now {
                    Some(now) => now <= 0.0 || now > before + 0.5,
                    None => true,
                },
                _ => false,
            };
            self.last_away = away;

            let mut feedback = feedback_set;
            let mut time = time_set;
            let mut target_duck = 1.0;
            if let Some(away) = away.filter(|away| *away > 0.0) {
                if away <= window && window > 0.0 {
                    let travel = approach(1.0 - away / window);
                    match action {
                        ACTION_DUCK => target_duck = level::from_db(duck_db * travel),
                        // ⚠ Halving into the boundary is a real acceleration,
                        // not a jump: the repeats close up as the drop
                        // arrives.
                        ACTION_HALVE => time *= 1.0 - 0.5 * travel,
                        ACTION_FLUSH => {
                            // ⛔ **The feedback goes to nothing BEFORE the line
                            // is emptied**, so the tail runs out rather than
                            // being cut — a cut is a click, and this device
                            // exists to avoid exactly the mess a manual flush
                            // makes.
                            feedback *= 1.0 - travel;
                            target_duck = 1.0 - travel;
                        }
                        _ => {}
                    }
                }
            }
            if crossed && action == ACTION_FLUSH {
                // ⛔⛔ **AND THEN THE LINE IS EMPTIED.** It used to turn the
                // output back up past the boundary on a line still holding
                // everything written in the last beat before it — the echoes
                // of the build-up landed on the drop, which is what the
                // device exists to stop. Now nothing is heard or fed back
                // until every sample a read can reach was written after the
                // boundary.
                self.flushing = reach;
                self.unwritten = half_tick.ceil();
                for channel in &mut self.tone {
                    for filter in channel {
                        filter.reset();
                    }
                }
                self.returned = [0.0; CHANNELS];
            }
            let flushing = self.flushing > 0.0;
            if flushing {
                self.flushing -= 1.0;
                feedback = 0.0;
                target_duck = 0.0;
                self.ducking.jump(0.0);
            }
            self.ducking.set(target_duck);
            let ducked = self.ducking.advance();
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();

            let dry = [left[index], right[index]];
            let writing = if self.unwritten > 0.0 {
                self.unwritten -= 1.0;
                0.0
            } else {
                1.0
            };
            let mut wet = [0.0_f64; CHANNELS];
            for channel in 0..CHANNELS {
                let into = feedback.mul_add(self.returned[channel], dry[channel] * writing);
                self.lines[channel].write(into);
                #[allow(clippy::cast_precision_loss)]
                let offset = spread * channel as f64;
                let position = (time + offset).clamp(2.0, self.lines[channel].max_delay());
                // ⛔ **Nothing is read while a flush runs** — not merely nothing
                // heard. The tone filters used to go on running on the line's
                // pre-boundary content under the mute, and came out of the
                // flush still ringing with it: -75 dB of the build-up on the
                // drop.
                let heard = if flushing {
                    0.0
                } else {
                    self.lines[channel].read(position)
                };
                let cut = self.tone[channel][0].process(heard);
                let toned = self.tone[channel][1].process(cut);
                self.returned[channel] = if flushing { 0.0 } else { toned };
                wet[channel] = if flushing { 0.0 } else { toned * ducked };
            }
            left[index] = mix.mul_add(wet[0] - dry[0], dry[0]);
            right[index] = mix.mul_add(wet[1] - dry[1], dry[1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Context, Lookahead};
    use crate::devices::timeline::test_util::{device, render_with};
    use crate::testing::{sine, GATE_RATE};

    /// ⛔ Render through `device` with a section boundary at frame `boundary`,
    /// the context counting down to it block by block the way the engine
    /// does, and in blocks of `block`.
    fn render_towards(
        device: &mut dyn StockDevice,
        signal: &[f64],
        boundary: usize,
        block: usize,
        tempo_bpm: f64,
    ) -> Vec<f64> {
        let ppq = f64::from(Context::default().ppq);
        let per_beat = GATE_RATE * 60.0 / tempo_bpm;
        let mut scratch = vec![0.0_f64; block * CHANNELS];
        let mut out = Vec::with_capacity(signal.len());
        let mut at = 0;
        while at < signal.len() {
            let take = block.min(signal.len() - at);
            let next_section_ticks = (at <= boundary).then(|| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let ticks = ((boundary - at) as f64 / per_beat * ppq).round() as u64;
                ticks
            });
            let context = Context {
                sample_rate: GATE_RATE,
                tempo_bpm,
                rolling: true,
                lookahead: Lookahead {
                    next_section_ticks,
                    ..Lookahead::default()
                },
                ..Context::default()
            };
            scratch[..take].copy_from_slice(&signal[at..at + take]);
            scratch[block..block + take].copy_from_slice(&signal[at..at + take]);
            {
                let (head, rest) = scratch.split_at_mut(block);
                let mut frame = Block {
                    lanes: [&mut head[..take], &mut rest[..take]],
                    notes: &[],
                    context,
                };
                device.process(&mut frame);
            }
            out.extend_from_slice(&scratch[..take]);
            at += take;
        }
        out
    }

    #[test]
    fn halving_into_a_boundary_glides_rather_than_jumping_every_block() {
        // ⛔ **Wavelyne Ducking Delay's Halve recomputed the read head once a BLOCK**, so the
        // "acceleration into the drop" was a staircase — a jump in the read
        // position every 480 frames, heard as a click every 10 ms — and a
        // different staircase at every host period.
        //
        // ⚠ At 3 000 bpm a tick is exactly a sample, so the context the engine
        // would hand each block is exact at every block size and the only
        // thing that can differ is the device.
        let signal = sine(300.0, 0.4, 48_000, GATE_RATE);
        let run = |block: usize| -> Vec<f64> {
            let mut ducking_delay = device("ducking_delay");
            ducking_delay.set_param(ducking_delay::ACTION, 1.0); // halve
            ducking_delay.set_param(ducking_delay::APPROACH, 1.0);
            ducking_delay.set_param(ducking_delay::MIX, 100.0);
            render_towards(ducking_delay.as_mut(), &signal, 40_000, block, 3_000.0)
        };
        let reference = run(1);
        for block in [480_usize, 441] {
            let worst = run(block)
                .iter()
                .zip(&reference)
                .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
            assert!(
                worst < 1e-6,
                "halving in {block}-frame blocks differed from one frame at a time by {worst:.5}"
            );
        }
    }

    #[test]
    fn a_flush_leaves_nothing_from_before_the_boundary_after_it() {
        // ⛔ **Wavelyne Ducking Delay's Flush never emptied the line.** It turned the
        // feedback and the output down INTO the boundary — and then, past it,
        // turned the output back up on a line still holding everything that
        // was written in the last beat before the drop. The echoes of the
        // build-up landed on the drop, which is what the device exists to
        // stop.
        let boundary = 48_000;
        let mut signal = sine(500.0, 0.5, boundary, GATE_RATE);
        signal.extend(vec![0.0; 96_000]);
        let mut ducking_delay = device("ducking_delay");
        ducking_delay.set_param(ducking_delay::ACTION, 2.0); // flush
        ducking_delay.set_param(ducking_delay::APPROACH, 1.0);
        ducking_delay.set_param(ducking_delay::FEEDBACK, 70.0);
        ducking_delay.set_param(ducking_delay::MIX, 100.0);
        let out = render_towards(ducking_delay.as_mut(), &signal, boundary, 480, 120.0);
        let after = out[boundary + 480..]
            .iter()
            .fold(0.0_f64, |w, s| w.max(s.abs()));
        assert!(
            after < 1e-6,
            "past the boundary the flushed delay still played {after:.5}"
        );
    }

    #[test]
    fn a_delay_flushes_itself_into_the_boundary() {
        // ⛔ **The tail runs OUT rather than being cut.** A cut is a click, and
        // this device exists to avoid the mess a manual flush makes.
        let mut burst = vec![0.0_f64; 48_000];
        for (index, slot) in burst.iter_mut().take(2_400).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 500.0 * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }

        let settings = |device: &mut dyn StockDevice| {
            device.set_param(ducking_delay::FEEDBACK, 85.0);
            device.set_param(ducking_delay::MIX, 100.0);
            device.set_param(ducking_delay::ACTION, 2.0); // flush
            device.set_param(ducking_delay::APPROACH, 1.0);
        };

        let mut running = device("ducking_delay");
        settings(running.as_mut());
        let kept = render_with(running.as_mut(), &burst, Lookahead::default());

        let mut clearing = device("ducking_delay");
        settings(clearing.as_mut());
        let flushed = render_with(
            clearing.as_mut(),
            &burst,
            Lookahead {
                next_section_ticks: Some(480),
                ..Lookahead::default()
            },
        );

        let tail = |out: &[f64]| out[36_000..].iter().fold(0.0_f64, |w, s| w.max(s.abs()));
        assert!(tail(&kept) > 1e-3, "the delay had no tail to flush");
        assert!(
            tail(&flushed) < tail(&kept) * 0.25,
            "the flush left {:.6} against {:.6}",
            tail(&flushed),
            tail(&kept)
        );
    }
}
