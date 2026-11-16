//! ⛔⛔ **THE LISTENING CORRECTION, AS THE ENGINE HEARS IT** — TASK-868 (the owner, 2026-11-14:
//! *"on master - headphones toggle for picking your headphones that you own and it tuning the
//! master to your headphones type so mixes sound good everywhere"*).
//!
//! # ⛔ On what the producer hears, and never in a render
//!
//! ▶ A headphone's correction is `Wavelyne EQ` set to that model's curve
//! (`wavelyne_dsp::devices::eq_correction_controls`), run on the mix as it leaves for the
//! device. ⚠ It is a listening aid: the LIVE publish attaches a [`Correction`] to the plan
//! (`RenderPlan::set_correction`), and **a bounce, a stem, a freeze and a drag build their plans
//! and never attach one** — the rule the Audio ↔ MIDI balance keeps (`crate::balance`): what is
//! written to disk is the mix, not what the producer was listening to it with.
//!
//! ⛔ **Never a setting of the mixer.** A bounce CLONES the live mixer, so anything on the mixer
//! reaches an export. This is the plan's, attached at one door.
//!
//! # ⛔ After everything, before the device
//!
//! It runs on the plan's finished output: after the master, its chain and its meters, so no
//! meter, no loudness reading and no radar ever sees the corrected sound — they read the mix.
//!
//! # ⛔ Heard at once, never a click, and nothing built on the audio thread
//!
//! - **The key is an atomic** the seam writes ([`Correction::key`]): a toggle needs no plan, and
//!   it fades over [`GLIDE_SECONDS`]. Off and faded, the equaliser is not run at all.
//! - **Every plan brings its own equaliser, built off the audio thread.** At a swap
//!   (`RenderPlan::take_over`) a plan for the SAME curve takes the one that is playing, state
//!   and all (two pointers swapped), so a rebuild — a fader move rebuilds the plan — is not
//!   heard; the spare goes away with the old plan, off the thread. A plan for ANOTHER curve
//!   takes the playing one as its outgoing side and cross-fades to its own.
//! - **A device that is late (linear phase) is heard only once it has been fed as long as it
//!   is late**: until then what it hands back is its own silence, and a fade into that is a
//!   dropout.
//!   ⚠ In linear phase the fade itself is between the mix and the same mix a moment later, so
//!   a steady tone may dip for those 20 ms; it is never silence and never a click.
//!
//! ⚠ Linear phase makes what is HEARD later by the equaliser's latency, and nothing else: the
//! plan's own timing, its compensation and every export are untouched.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use wavelyne_dsp::device::{Block, Context, StockDevice};

/// ⛔ **How long the correction takes to fade in, out, or across to another curve**, seconds —
/// the balance's own glide.
pub const GLIDE_SECONDS: f64 = 0.02;

/// ⛔ **A listening correction attached to one plan.** Built off the audio thread
/// ([`Self::build`]); everything it does on the audio thread allocates nothing.
pub struct Correction {
    /// The equaliser this plan plays the curve with.
    device: Option<Box<dyn StockDevice>>,
    /// ⛔ The equaliser the plan before was playing ANOTHER curve with, while this plan's fades
    /// across to its own.
    outgoing: Option<Box<dyn StockDevice>>,
    /// Which curve, phase, rate and block the device was built for.
    print: u64,
    /// The key: whether what is heard is corrected.
    on: Arc<AtomicBool>,
    /// How much of the correction is heard, `0.0 ..= 1.0`.
    heard: f32,
    /// How far this plan's curve has taken over from the outgoing one, `0.0 ..= 1.0`.
    across: f32,
    /// ⛔ How many frames this plan's device must still be fed before it is heard: as many as
    /// it is late, after it starts from empty.
    warming: usize,
    /// ⛔ The device has gone unfed while the key was off, so what it holds is not the mix's
    /// last frames: it starts from empty when the key next goes on.
    cold: bool,
    /// The glide's share a frame.
    step: f32,
    /// The device's two lanes, `[left | right]`, a block long each.
    lanes: Vec<f64>,
    /// The outgoing device's.
    lanes_outgoing: Vec<f64>,
    /// The longest block it was built for.
    max_frames: usize,
}

impl std::fmt::Debug for Correction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Correction")
            .field("print", &self.print)
            .field("heard", &self.heard)
            .field("across", &self.across)
            .field("cold", &self.cold)
            .finish_non_exhaustive()
    }
}

/// ⛔ **Which curve a list of controls is**, with the rate and the block it plays at: two plans
/// with the same print play the same equaliser.
#[must_use]
pub fn print(controls: &[f64], sample_rate: f64, max_frames: usize) -> u64 {
    // FNV-1a over the bits: a fingerprint, never a secret.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |word: u64| {
        for byte in word.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    eat(sample_rate.to_bits());
    eat(max_frames as u64);
    for value in controls {
        eat(value.to_bits());
    }
    hash
}

impl Correction {
    /// ⛔⛔ **A CORRECTION FOR A PLAN — OFF THE AUDIO THREAD, ALWAYS.** It allocates: the
    /// equaliser built for `controls` (the device's whole list) at the plan's rate and block,
    /// settled there, and the two lanes it runs on. `None` when the equaliser cannot be built,
    /// which leaves the plan uncorrected rather than broken.
    ///
    /// `key` is the shared switch ([`Self::key`] makes one): the same one for every plan, so
    /// the seam flips it and the next block hears it.
    #[must_use]
    pub fn build(
        controls: &[f64],
        sample_rate: f64,
        max_frames: usize,
        key: Arc<AtomicBool>,
    ) -> Option<Self> {
        let max_frames = max_frames.max(1);
        // ⛔ Built by the equaliser's own door, which hands over how late it is with it — this
        // crate reaches into the registry in one place only, the render graph's
        // (`one_door_to_a_stock_device`).
        let (device, latency) =
            wavelyne_dsp::devices::eq_correction_device(controls, sample_rate, max_frames)?;
        let warming = latency as usize;
        #[allow(clippy::cast_possible_truncation)]
        let step = (1.0 / (GLIDE_SECONDS * sample_rate.max(1.0))) as f32;
        Some(Self {
            device: Some(device),
            outgoing: None,
            print: print(controls, sample_rate, max_frames),
            on: key,
            heard: 0.0,
            across: 1.0,
            warming,
            cold: false,
            step,
            lanes: vec![0.0; max_frames * 2],
            lanes_outgoing: vec![0.0; max_frames * 2],
            max_frames,
        })
    }

    /// A switch for [`Self::build`], off.
    #[must_use]
    pub fn key() -> Arc<AtomicBool> {
        Arc::new(AtomicBool::new(false))
    }

    /// Which curve this is — see [`print`].
    #[must_use]
    pub const fn print(&self) -> u64 {
        self.print
    }

    /// How late what is heard is made, in frames: the equaliser's own latency (nothing in
    /// zero-latency mode).
    #[must_use]
    pub fn latency_frames(&self) -> u32 {
        self.device
            .as_ref()
            .map_or(0, |device| device.latency_samples())
    }

    /// ⛔⛔ **TAKES OVER FROM THE PLAN BEFORE — THE AUDIO THREAD.** Pointers moved, nothing
    /// built and nothing freed: whatever is left behind goes away with the old plan, off the
    /// thread.
    ///
    /// - The same curve: the equaliser that is playing goes on playing, state and all.
    /// - Another curve, while it was heard: the playing one becomes this plan's outgoing side
    ///   and the two cross over [`GLIDE_SECONDS`].
    /// - Another curve, while the key was off: nothing to hand over.
    pub(crate) fn take_over(&mut self, old: &mut Self) {
        self.heard = old.heard;
        if self.print == old.print {
            core::mem::swap(&mut self.device, &mut old.device);
            core::mem::swap(&mut self.outgoing, &mut old.outgoing);
            self.across = old.across;
            self.warming = old.warming;
            self.cold = old.cold;
        } else if old.device.is_some() && !old.cold && old.heard > 0.0 {
            core::mem::swap(&mut self.outgoing, &mut old.device);
            self.across = 0.0;
        } else {
            self.across = 1.0;
            self.cold = old.cold;
        }
    }

    /// ⛔⛔ **THE CORRECTION, OVER THE BLOCK** — `output` is the plan's finished mix, frames
    /// interleaved across `channels`. The first two channels are corrected (a mono stream's
    /// one); any others pass.
    ///
    /// ⚠ Off and faded out, nothing is touched and the equaliser is not run.
    pub(crate) fn process(&mut self, output: &mut [f32], channels: u16, frames: usize) {
        let channels = usize::from(channels);
        let frames = frames.min(self.max_frames);
        if channels == 0 || frames == 0 || output.len() < frames * channels {
            return;
        }
        let Some(device) = self.device.as_mut() else {
            return;
        };
        let target: f32 = if self.on.load(Ordering::Relaxed) {
            1.0
        } else {
            0.0
        };
        if target == 0.0 && self.heard == 0.0 {
            self.cold = true;
            return;
        }
        if self.cold {
            device.reset();
            self.cold = false;
            self.warming = device.latency_samples() as usize;
            // ⚠ A curve left over from before the rest has nothing to hand over.
            self.across = 1.0;
        }
        let right = usize::from(channels > 1);
        let (left_lane, right_lane) = self.lanes[..frames * 2].split_at_mut(frames);
        for (frame, (l, r)) in left_lane.iter_mut().zip(right_lane.iter_mut()).enumerate() {
            *l = f64::from(output[frame * channels]);
            *r = f64::from(output[frame * channels + right]);
        }
        let crossing = self.across < 1.0;
        let outgoing = self.outgoing.as_mut().filter(|_| crossing);
        let (old_left, old_right) = self.lanes_outgoing[..frames * 2].split_at_mut(frames);
        let crossing = if let Some(outgoing) = outgoing {
            old_left.copy_from_slice(left_lane);
            old_right.copy_from_slice(right_lane);
            let mut block = Block {
                lanes: [&mut *old_left, &mut *old_right],
                notes: &[],
                context: Context::default(),
            };
            outgoing.process(&mut block);
            true
        } else {
            false
        };
        let mut block = Block {
            lanes: [&mut *left_lane, &mut *right_lane],
            notes: &[],
            context: Context::default(),
        };
        device.process(&mut block);
        // ⚠ While this plan's device is still being fed its latency, it is not heard: the
        // outgoing curve carries on, or the fade in waits.
        let warming = self.warming > 0;
        self.warming = self.warming.saturating_sub(frames);
        let step = self.step;
        for frame in 0..frames {
            if crossing {
                if !warming {
                    self.across = (self.across + step).min(1.0);
                }
            } else if !warming || target == 0.0 {
                // ⚠ To the target and no further: arrived, it stays.
                self.heard = if self.heard < target {
                    (self.heard + step).min(target)
                } else {
                    (self.heard - step).max(target)
                };
            }
            if crossing && target == 0.0 {
                self.heard = (self.heard - step).max(0.0);
            }
            let (heard, across) = (self.heard, self.across);
            for (channel, new, old) in [
                (0, left_lane[frame], old_left[frame]),
                (right, right_lane[frame], old_right[frame]),
            ]
            .into_iter()
            .take(right + 1)
            {
                let at = frame * channels + channel;
                let dry = output[at];
                #[allow(clippy::cast_possible_truncation)]
                let mut wet = new as f32;
                if crossing {
                    #[allow(clippy::cast_possible_truncation)]
                    let old = old as f32;
                    wet = across.mul_add(wet - old, old);
                }
                // ⚠ A sample that is not a number never reaches the device's output: the mix
                // itself passes.
                if !wet.is_finite() {
                    wet = dry;
                }
                // ⚠ All of one side is that side's own bits, never a sum.
                output[at] = if heard >= 1.0 {
                    wet
                } else if heard <= 0.0 {
                    dry
                } else {
                    heard.mul_add(wet - dry, dry)
                };
            }
        }
    }

    /// Whether the equaliser is being run — for the tests that hold *off costs nothing*.
    #[cfg(test)]
    fn resting(&self) -> bool {
        self.cold
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_dsp::devices::{eq_correction_controls, CorrectionBand, CorrectionShape};

    const RATE: f64 = 48_000.0;
    const BLOCK: usize = 256;

    /// ⚠ A made-up curve. Never a real model's numbers.
    fn curve(tilt: f64, linear_phase: bool) -> Vec<f64> {
        eq_correction_controls(
            &[
                CorrectionBand {
                    shape: CorrectionShape::LowShelf,
                    hz: 110.0,
                    gain_db: 6.0 * tilt,
                    q: 0.7,
                },
                CorrectionBand {
                    shape: CorrectionShape::Bell,
                    hz: 3_000.0,
                    gain_db: -4.0 * tilt,
                    q: 2.0,
                },
            ],
            -6.0,
            linear_phase,
        )
    }

    fn tone(hz: f64, frames: usize) -> Vec<f32> {
        (0..frames)
            .flat_map(|n| {
                #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                let sample = (0.5 * (core::f64::consts::TAU * hz * n as f64 / RATE).sin()) as f32;
                [sample, -sample]
            })
            .collect()
    }

    /// Runs a stereo buffer through, a block at a time.
    fn run(correction: &mut Correction, signal: &mut [f32]) {
        for block in signal.chunks_mut(BLOCK * 2) {
            let frames = block.len() / 2;
            correction.process(block, 2, frames);
        }
    }

    fn on(curve: &[f64]) -> Correction {
        let key = Correction::key();
        key.store(true, Ordering::Relaxed);
        Correction::build(curve, RATE, BLOCK, key).expect("built")
    }

    /// The equaliser itself over the same signal, for what the correction should be playing.
    fn equalised(curve: &[f64], signal: &[f32]) -> Vec<f32> {
        let (mut device, _) =
            wavelyne_dsp::devices::eq_correction_device(curve, RATE, BLOCK).expect("built");
        let mut out = Vec::with_capacity(signal.len());
        for block in signal.chunks(BLOCK * 2) {
            let frames = block.len() / 2;
            let mut lanes: Vec<f64> = (0..frames)
                .map(|n| f64::from(block[n * 2]))
                .chain((0..frames).map(|n| f64::from(block[n * 2 + 1])))
                .collect();
            let mut split = Block::split(&mut lanes, Context::default());
            device.process(&mut split);
            for n in 0..frames {
                #[allow(clippy::cast_possible_truncation)]
                out.extend([lanes[n] as f32, lanes[frames + n] as f32]);
            }
        }
        out
    }

    fn largest_step(signal: &[f32], from_frame: usize) -> f32 {
        (from_frame.max(1)..signal.len() / 2)
            .map(|n| (signal[n * 2] - signal[(n - 1) * 2]).abs())
            .fold(0.0, f32::max)
    }

    /// ⛔⛔ **ON, IT IS `Wavelyne EQ` SET TO THE CURVE** — once its fade has landed, the bits
    /// the equaliser itself puts out for the same mix.
    #[test]
    fn on_it_plays_the_equaliser_set_to_the_curve() {
        let curve = curve(1.0, false);
        let mut signal = tone(220.0, 48_000);
        let want = equalised(&curve, &signal);
        let mut correction = on(&curve);
        run(&mut correction, &mut signal);
        // ⚠ Past the 20 ms fade in.
        let from = 2 * 4_800;
        assert!(
            signal[from..]
                .iter()
                .zip(&want[from..])
                .all(|(got, want)| got.to_bits() == want.to_bits()),
            "⛔ the correction is not the equaliser's own output"
        );
        // ⚠ And it is a correction: this is not the mix.
        let mix = tone(220.0, 48_000);
        assert!(signal[from..]
            .iter()
            .zip(&mix[from..])
            .any(|(a, b)| (a - b).abs() > 1e-3));
    }

    /// ⛔ **Off, the mix is not touched and the equaliser is not run.**
    #[test]
    fn off_the_mix_is_untouched_and_nothing_runs() {
        let mut signal = tone(220.0, 24_000);
        let mix = signal.clone();
        let mut correction =
            Correction::build(&curve(1.0, false), RATE, BLOCK, Correction::key()).expect("built");
        run(&mut correction, &mut signal);
        assert!(signal
            .iter()
            .zip(&mix)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert!(correction.resting(), "off, the equaliser was still run");
    }

    /// ⛔ **The key, pressed while it plays, fades**: on, off and on again, no sample stepping
    /// further than the loudest side of the fade allows.
    #[test]
    fn the_key_fades_in_and_out_and_never_clicks() {
        for linear_phase in [false, true] {
            let curve = curve(1.0, linear_phase);
            let key = Correction::key();
            let mut correction =
                Correction::build(&curve, RATE, BLOCK, Arc::clone(&key)).expect("built");
            let late = correction.latency_frames() as usize;
            assert_eq!(late > 0, linear_phase);
            let mut signal = tone(100.0, 96_000);
            let steepest = 0.5 * core::f32::consts::TAU * 100.0 / 48_000.0;
            let (first, rest) = signal.split_at_mut(2 * 12_000);
            run(&mut correction, first);
            key.store(true, Ordering::Relaxed);
            let (second, rest) = rest.split_at_mut(2 * 36_000);
            run(&mut correction, second);
            key.store(false, Ordering::Relaxed);
            let (third, fourth) = rest.split_at_mut(2 * 24_000);
            run(&mut correction, third);
            assert!(correction.resting(), "off and faded, it was still run");
            key.store(true, Ordering::Relaxed);
            run(&mut correction, fourth);
            assert!(
                (correction.heard - 1.0).abs() < f32::EPSILON,
                "it never came back"
            );
            // ⚠ The curve lifts 100 Hz by a little under its shelf less its preamp, so a
            // sample may step a little further than the dry sine's own steepest step.
            let worst = largest_step(&signal, 1);
            assert!(
                worst <= 1.6 * steepest,
                "⛔ linear phase {linear_phase}: a sample stepped {worst:.4}; the sine steps {steepest:.4}"
            );
            // ⚠ And it never went away: every period carries the sine. ⚠ In linear phase the
            // fade is between the mix and the same mix made late by the equaliser, so a
            // steady tone may dip for the 20 ms it crosses (the two are partly out of
            // phase); it is never silence.
            let floor = if linear_phase { 0.05 } else { 0.2 };
            for (index, period) in signal.chunks_exact(2 * 480).enumerate() {
                let rms = (period.iter().step_by(2).map(|x| x * x).sum::<f32>() / 480.0).sqrt();
                assert!(
                    rms > floor,
                    "⛔ linear phase {linear_phase}: the mix dropped out in period {index} ({rms:.3})"
                );
            }
        }
    }

    /// ⛔⛔ **A PLAN REBUILT FOR THE SAME CURVE IS NOT HEARD** — the next plan takes the
    /// equaliser that is playing, so the sound is the bits one uninterrupted equaliser makes.
    #[test]
    fn a_rebuilt_plan_for_the_same_curve_goes_on_with_the_same_equaliser() {
        let curve = curve(1.0, false);
        let mut signal = tone(220.0, 48_000);
        let want = equalised(&curve, &signal);
        let key = Correction::key();
        key.store(true, Ordering::Relaxed);
        let mut playing = Correction::build(&curve, RATE, BLOCK, Arc::clone(&key)).expect("built");
        // A new plan every eight blocks, as a fader being moved makes them.
        for span in signal.chunks_mut(BLOCK * 2 * 8) {
            run(&mut playing, span);
            let mut next = Correction::build(&curve, RATE, BLOCK, Arc::clone(&key)).expect("built");
            assert_eq!(next.print(), playing.print());
            next.take_over(&mut playing);
            // ⚠ The spare stays behind in the old plan, to go away with it off the thread.
            assert!(
                playing.device.is_some(),
                "the old plan was left with nothing to drop"
            );
            playing = next;
        }
        let from = 2 * 4_800;
        assert!(
            signal[from..]
                .iter()
                .zip(&want[from..])
                .all(|(got, want)| got.to_bits() == want.to_bits()),
            "⛔ a rebuilt plan was heard"
        );
    }

    /// ⛔ **Another curve crosses over**: the plan for the new curve takes the playing
    /// equaliser as its outgoing side, never a step, and ends on the new curve's own bits.
    #[test]
    fn another_curve_crosses_over_and_never_clicks() {
        for linear_phase in [false, true] {
            let (before, after) = (curve(1.0, linear_phase), curve(-1.0, linear_phase));
            let key = Correction::key();
            key.store(true, Ordering::Relaxed);
            let mut signal = tone(100.0, 72_000);
            let steepest = 0.5 * core::f32::consts::TAU * 100.0 / 48_000.0;
            let mut playing =
                Correction::build(&before, RATE, BLOCK, Arc::clone(&key)).expect("built");
            let (first, second) = signal.split_at_mut(2 * 24_000);
            run(&mut playing, first);
            let mut next = Correction::build(&after, RATE, BLOCK, Arc::clone(&key)).expect("built");
            assert_ne!(next.print(), playing.print());
            next.take_over(&mut playing);
            assert!(next.outgoing.is_some() && next.across == 0.0);
            run(&mut next, second);
            assert!((next.across - 1.0).abs() < f32::EPSILON, "it never crossed");
            let worst = largest_step(&signal, 1);
            assert!(
                worst <= 2.2 * steepest,
                "⛔ linear phase {linear_phase}: a sample stepped {worst:.4}; the sine steps {steepest:.4}"
            );
            for (index, period) in signal.chunks_exact(2 * 480).enumerate().skip(12) {
                let rms = (period.iter().step_by(2).map(|x| x * x).sum::<f32>() / 480.0).sqrt();
                assert!(
                    rms > 0.1,
                    "⛔ linear phase {linear_phase}: the mix dropped out in period {index} ({rms:.3})"
                );
            }
        }
    }

    /// ⛔ The print is the curve, the rate and the block: any of them changed is another
    /// equaliser; the same three are the same one.
    #[test]
    fn the_print_is_the_curve_the_rate_and_the_block() {
        let a = curve(1.0, false);
        assert_eq!(print(&a, RATE, BLOCK), print(&a.clone(), RATE, BLOCK));
        assert_ne!(
            print(&a, RATE, BLOCK),
            print(&curve(1.0, true), RATE, BLOCK)
        );
        assert_ne!(
            print(&a, RATE, BLOCK),
            print(&curve(0.5, false), RATE, BLOCK)
        );
        assert_ne!(print(&a, RATE, BLOCK), print(&a, 44_100.0, BLOCK));
        assert_ne!(print(&a, RATE, BLOCK), print(&a, RATE, 512));
    }

    /// ⛔ A mono stream's one channel is corrected, and a stream with more than two keeps its
    /// others as they are.
    #[test]
    fn a_mono_stream_and_a_wider_one_are_both_handled() {
        let curve = curve(1.0, false);
        let stereo = tone(220.0, 12_000);
        let mono: Vec<f32> = stereo.iter().step_by(2).copied().collect();
        let mut got = mono.clone();
        let mut correction = on(&curve);
        for block in got.chunks_mut(BLOCK) {
            let frames = block.len();
            correction.process(block, 1, frames);
        }
        assert!(got[9_600..]
            .iter()
            .zip(&mono[9_600..])
            .any(|(a, b)| (a - b).abs() > 1e-3));
        // Four channels: the last two are the mix's own bits.
        let mut wide: Vec<f32> = stereo
            .chunks(2)
            .flat_map(|pair| [pair[0], pair[1], 0.25, -0.25])
            .collect();
        let mut correction = on(&curve);
        for block in wide.chunks_mut(BLOCK * 4) {
            let frames = block.len() / 4;
            correction.process(block, 4, frames);
        }
        assert!(wide
            .chunks(4)
            .all(|frame| frame[2] == 0.25 && frame[3] == -0.25));
        // A buffer shorter than it says is left alone rather than read past.
        let mut short = vec![0.5_f32; 10];
        on(&curve).process(&mut short, 2, 64);
        assert!(short.iter().all(|sample| *sample == 0.5));
    }
}
