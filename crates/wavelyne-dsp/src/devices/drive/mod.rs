//! The drive devices: `Wavelyne Clipper`, `Wavelyne Tube Saturator`, `Wavelyne Drive`, `Wavelyne Wavefolder`.
//!
//! ⛔ **All four are oversampled, all four use antiderivative anti-aliasing,
//! and all four report the latency that costs.** § 4 gate 2 measures the
//! reported figure against an impulse, and an oversampled device that claimed
//! zero would put every other track a few samples out of line with it for the
//! whole session.
//!
//! ⚠ **The oversampler is built at its widest in `prepare` and never in
//! `process`.** A factor control therefore selects between *prepared* factors
//! rather than constructing one — which is why each channel holds an array of
//! oversamplers rather than one it re-makes.
//!
//! ## ⛔ One [`DriveChannel`] per channel, and the controls read once
//!
//! ▶ **Every one of these is a few fields of state and a page of arithmetic,
//! and the state has to exist twice.** An oversampler has delay lines, a shaper
//! has a previous sample and a DC blocker has two — running two channels
//! through one set of them is not a stereo device, it is a mono sum with the
//! other channel's history in it. ⚠ It is invisible on a mono signal, which is
//! what `the_two_channels_do_not_share_an_oversampler` exists to catch.
//!
//! ⚠ So the shape is the same in all four: read the controls into a plain
//! `Copy` struct once per block, then hand that struct to each channel's own
//! state. It keeps the borrow checker out of the way and it makes it obvious
//! which numbers are *design* — shared — and which are *signal*, which are not.

mod clipper;
mod drive_device;
pub(crate) mod kernels;
mod tube_saturator;
mod wavefolder;

pub(crate) use clipper::{strip_voicing as clipper_strip_voicing, Clipper};
pub(crate) use drive_device::Drive;
pub(crate) use tube_saturator::{strip_voicing as tube_strip_voicing, TubeSaturator};
pub(crate) use wavefolder::Wavefolder;

use crate::devices::DryPath;
use crate::filter::{DcBlocker, Svf};
use crate::oversample::Oversampler;
use crate::shaper::Shaper;

/// The factors the drive devices offer, and the order every one of their
/// selectors lists them in.
const FACTORS: [usize; 3] = [4, 8, 16];

/// The most fold stages any device in this module cascades.
const MAX_STAGES: usize = 6;

/// The Q every Butterworth-ish single section in this module uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// ⛔⛔ **A supply-sag envelope's pole, at the rate it RUNS — SD24.**
///
/// ▶ The envelope follows the oversampled signal, one step per oversampled
/// sample, and its pole used to be solved at the base rate: `Wavelyne Tube Saturator`'s "40 ms"
/// recovery was 5 ms at 8× and 2.5 ms at 16×, and a supply that recovers
/// between the cycles of a bass note does not sag, it buzzes. `choice` is the
/// Oversampling selector's position in [`FACTORS`].
fn sag_pole(seconds: f64, sample_rate: f64, choice: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let factor = FACTORS.get(choice).copied().unwrap_or(1) as f64;
    (-1.0 / (seconds * sample_rate * factor)).exp()
}

/// ⛔ **A bank of prepared oversamplers**, one per offered factor.
///
/// ▶ **Why a bank rather than one that is rebuilt.** `Oversampler::new`
/// allocates its delay lines and designs its taps; doing that when a producer
/// turns the oversampling knob would be an allocation on the audio thread, and
/// the knob is exactly the kind of thing somebody turns while the transport is
/// rolling. Preparing all of them costs a few kilobytes once.
///
/// ⚠ `pub(crate)` since TASK-622: `Wavelyne Compressor`'s oversampled gain stage takes the
/// same bank rather than a second one.
#[derive(Clone, Debug, Default)]
pub(crate) struct OversamplerBank {
    /// One per offered factor.
    banks: Vec<Oversampler>,
}

impl OversamplerBank {
    /// Build one oversampler per factor in `factors`, sized for `max_block`.
    pub(crate) fn prepare(&mut self, factors: &[usize], max_block: usize) {
        self.banks = factors
            .iter()
            .map(|factor| Oversampler::new(*factor, max_block))
            .collect();
    }

    /// Empty every stage of every one.
    pub(crate) fn reset(&mut self) {
        for bank in &mut self.banks {
            bank.reset();
        }
    }

    /// The latency of the one at `choice`, in samples at the base rate.
    pub(crate) fn latency(&self, choice: usize) -> f64 {
        self.banks
            .get(choice)
            .map_or(0.0, Oversampler::latency_samples)
    }

    /// Run a block through the one at `choice`.
    ///
    /// ⚠ A choice the bank does not have runs the kernel unoversampled rather
    /// than doing nothing, because doing nothing is a device that went silent.
    pub(crate) fn run<F: FnMut(&mut [f64])>(
        &mut self,
        choice: usize,
        block: &mut [f64],
        mut kernel: F,
    ) {
        if let Some(bank) = self.banks.get_mut(choice) {
            if bank.run(block, &mut kernel).is_ok() {
                return;
            }
        }
        kernel(block);
    }
}

/// ⛔ **Everything a drive device needs ONE OF PER CHANNEL.**
///
/// ⚠ Shared by all four rather than written four times, because they genuinely
/// need the same things: something to oversample with, something to shape with,
/// somewhere to keep the dry path, a DC blocker for the offset a Bias control
/// makes, and one or two filters of their own.
#[derive(Clone, Debug, Default)]
struct DriveChannel {
    /// One per offered factor.
    oversamplers: OversamplerBank,
    /// The nonlinearity. ⚠ `Wavelyne Wavefolder` cascades all six; the rest use the first.
    shapers: [Shaper; MAX_STAGES],
    /// Removes the offset a Bias or an Offset makes.
    blocker: DcBlocker,
    /// The dry path, delayed to match the wet one.
    dry: DryPath,
    /// The delayed dry, captured before the wet pass overwrites the lane.
    dry_scratch: Vec<f64>,
    /// The device's own filters — a tilt, a low cut, a post filter.
    filters: [Svf; 2],
    /// The supply-sag envelope, for the devices that model one.
    sag: f64,
    /// ⛔ **The controls the shapers' priming depends on.**
    ///
    /// ⚠ A Bias control moves what "silence" looks like to a shaper, and
    /// `Wavelyne Wavefolder`'s four controls each move where a later stage rests. Priming on
    /// the wrong key leaves a click nobody can trace — see
    /// [`crate::shaper::Shaper::prime`].
    primed_at: (f64, f64, usize, f64),
}

impl DriveChannel {
    /// Size everything for a rate and a block.
    fn prepare(&mut self, factors: &[usize], sample_rate: f64, max_block: usize, blocker_hz: f64) {
        self.oversamplers.prepare(factors, max_block);
        self.dry.prepare(512);
        self.dry_scratch = vec![0.0; max_block];
        self.blocker = DcBlocker::new(blocker_hz, sample_rate);
        self.sag = 0.0;
        self.primed_at = (f64::NAN, f64::NAN, 0, f64::NAN);
    }

    /// Empty every buffer.
    fn reset(&mut self) {
        self.oversamplers.reset();
        for shaper in &mut self.shapers {
            shaper.reset();
        }
        self.blocker.reset();
        self.dry.reset();
        self.dry_scratch.fill(0.0);
        for filter in &mut self.filters {
            filter.reset();
        }
        self.sag = 0.0;
        self.primed_at = (f64::NAN, f64::NAN, 0, f64::NAN);
    }

    /// ⛔⛔ **The DC blocker, at the BASE rate, after the decimator — SD24.**
    ///
    /// ▶ It used to run inside the oversampled kernel with a pole designed for
    /// the base rate, so at 8× or 16× its corner sat eight or sixteen times
    /// higher: a "5 Hz" blocker cut at 40 or 80 Hz, a clean 60 Hz tone through
    /// `Wavelyne Clipper` at 16× came out ten decibels down, and every Oversampling
    /// setting was a different bass cut. A blocker is linear, so it does the
    /// same job after the decimator — at the rate it was designed for.
    fn block_dc(&mut self, lane: &mut [f64]) {
        for sample in lane {
            *sample = self.blocker.process(*sample);
        }
    }

    /// ⛔ **Capture the delayed dry BEFORE the wet pass**, which works in place.
    ///
    /// Reading it afterwards is the bug that makes a Mix control blend the
    /// output against itself and do nothing. Answers how many frames it holds.
    fn capture_dry(&mut self, lane: &[f64], latency: usize) -> usize {
        self.dry.set_delay(latency);
        let frames = lane.len().min(self.dry_scratch.len());
        for (slot, sample) in self.dry_scratch[..frames].iter_mut().zip(lane) {
            *slot = self.dry.tick(*sample);
        }
        frames
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::StockDevice;
    use crate::registry;
    use crate::testing::{
        measure_latency, render, render_stereo, silence_in_silence_out, sine, GATE_RATE,
    };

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
            "clipper",
            &[
                "drive",
                "ceiling",
                "knee",
                "oversample",
                "bias",
                "delta",
                "mix",
                "output",
                "mode",
                "knee_width",
                "curve",
                "internal_headroom",
                "bands",
                "squash",
                "grit",
                "release",
                "high_cut",
                "channel_link",
            ],
        );
        assert_eq!(clipper::OUTPUT, 7);
        assert_eq!(clipper::MODE, 8);
        assert_eq!(clipper::CHANNEL_LINK, 17);
        assert_eq!(
            [
                clipper::KNEE_WIDTH,
                clipper::CURVE,
                clipper::INTERNAL_HEADROOM,
                clipper::BANDS,
                clipper::SQUASH,
                clipper::GRIT,
                clipper::RELEASE,
                clipper::HIGH_CUT,
            ],
            [9, 10, 11, 12, 13, 14, 15, 16]
        );
        check(
            "tube_saturator",
            &[
                "drive",
                "bias",
                "tone_tilt",
                "sag",
                "oversample",
                "mix",
                "output",
                "stages",
                "second_stage",
                "input_type",
                "circuit_noise",
                "bass",
                "treble",
                "auto_gain",
            ],
        );
        assert_eq!(tube_saturator::OUTPUT, 6);
        assert_eq!(tube_saturator::TREBLE, 12);
        assert_eq!(tube_saturator::AUTO_GAIN, 13);
        check(
            "drive",
            &[
                "drive",
                "bias",
                "diode",
                "crossover",
                "sag",
                "tilt",
                "low_cut",
                "oversample",
                "mix",
                "output",
                "circuit",
                "boost",
                "low_bump",
                "high_cut",
                "steep",
                "auto_gain",
            ],
        );
        assert_eq!(drive_device::OUTPUT, 9);
        assert_eq!(drive_device::AUTO_GAIN, 15);
        check(
            "wavefolder",
            &[
                "folds",
                "drive",
                "symmetry",
                "offset",
                "stage_gain",
                "post_filter",
                "oversample",
                "mix",
                "output",
            ],
        );
        assert_eq!(wavefolder::OUTPUT, 8);
    }

    #[test]
    fn every_drive_device_declares_the_latency_it_measures() {
        // ⛔ § 4 gate 2. An oversampled device claiming zero would put every
        // other track out of line with it for the whole session.
        for type_id in ["clipper", "tube_saturator", "drive", "wavefolder"] {
            let mut device = registry::build(type_id, GATE_RATE, 512).expect("built");
            let declared = device.latency_samples() as usize;
            assert!(declared > 0, "{type_id} claims to be oversampled and free");
            let measured = measure_latency(device.as_mut(), 16_384);
            assert_eq!(
                Some(declared),
                measured,
                "{type_id} declared {declared} and measured {measured:?}"
            );
        }
    }

    #[test]
    fn the_two_channels_do_not_share_an_oversampler() {
        // ⛔ **The bug ONE set of state would have**, and it is invisible on a
        // mono signal: an oversampler has delay lines and a shaper has a
        // previous sample, so two channels through one of each is a mono sum
        // with the other channel's history in it. Feed one side a tone and the
        // other silence — shared state leaks.
        for type_id in ["clipper", "tube_saturator", "drive", "wavefolder"] {
            let mut device = registry::build(type_id, GATE_RATE, 512).expect("built");
            let tone = sine(300.0, 0.6, 8_192, GATE_RATE);
            let quiet = vec![0.0_f64; 8_192];
            let (left, right) = render_stereo(device.as_mut(), &tone, &quiet, 128);
            let passed = left.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
            let leaked = right.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
            assert!(passed > 0.05, "{type_id} passed nothing: {passed}");
            assert!(
                leaked < passed * 1e-3,
                "{type_id} leaks between channels: {leaked} against {passed}"
            );
        }
    }

    #[test]
    fn the_dc_blocker_blocks_dc_and_not_the_bass() {
        // ⛔⛔ **SD24 — THE DC BLOCKER RAN INSIDE THE OVERSAMPLED KERNEL WITH A
        // BASE-RATE DESIGN.** Its pole was placed for 5 Hz at 48 kHz and then
        // stepped at 384 or 768 kHz, which puts the corner at 40 or 80 Hz: a
        // clean 60 Hz tone through `Wavelyne Clipper` at 16× came out ten decibels down,
        // and every Oversampling setting was a different bass cut. A blocker
        // is linear; it belongs after the decimator, at the rate it was
        // designed for.
        let amplitude_db = -26.0;
        for (type_id, choices) in [
            ("clipper", 4_usize),
            ("tube_saturator", 3),
            ("drive", 3),
            ("wavefolder", 3),
        ] {
            for choice in 0..choices {
                #[allow(clippy::cast_precision_loss)]
                let choice_value = choice as f64;
                let tilt = |freq_hz: f64| -> f64 {
                    let mut device = registry::build(type_id, GATE_RATE, 512).expect("built");
                    let spec = device.spec();
                    let index_of = |id: &str| spec.index_of(id).expect("a control");
                    device.set_param(index_of("oversample"), choice_value);
                    if type_id == "drive" {
                        device.set_param(index_of("crossover"), 0.0);
                        device.set_param(index_of("sag"), 0.0);
                    }
                    if type_id == "tube_saturator" {
                        device.set_param(index_of("sag"), 0.0);
                    }
                    crate::testing::measure_db_at_level(
                        device.as_mut(),
                        freq_hz,
                        GATE_RATE,
                        amplitude_db,
                    )
                };
                let bass = tilt(60.0) - tilt(1_000.0);
                assert!(
                    bass.abs() < 0.4,
                    "{type_id} at oversampling choice {choice} took {bass:.2} dB off 60 Hz"
                );
            }
        }
    }

    #[test]
    fn the_supply_sag_recovers_over_the_time_the_row_names() {
        // ⛔ **SD24 — the sag envelope's pole was designed at the base rate
        // and stepped at the oversampled one**, so `Wavelyne Tube Saturator`'s "40 ms" recovery
        // was 5 ms at 8× and 2.5 ms at 16× — a supply that recovered between
        // the cycles of a bass note does not sag, it buzzes.
        for (type_id, seconds) in [("tube_saturator", 0.040_f64), ("drive", 0.030)] {
            let spec = registry::find(type_id).expect("in the roster");
            let tone = sine(1_000.0, 0.5, 9_600, GATE_RATE);
            let silence_frames = (seconds * GATE_RATE).round() as usize;
            let silence = vec![0.0_f64; silence_frames];
            let settle = vec![0.0_f64; 96];
            let (before, after) = if type_id == "tube_saturator" {
                let mut device = TubeSaturator::new(spec);
                device.prepare(GATE_RATE, 512);
                device.set_param(tube_saturator::SAG, 100.0);
                let _ = render(&mut device, &tone, 480);
                let _ = render(&mut device, &settle, 480);
                let before = device.channels[0].sag;
                let _ = render(&mut device, &silence, 480);
                (before, device.channels[0].sag)
            } else {
                let mut device = Drive::new(spec);
                device.prepare(GATE_RATE, 512);
                device.set_param(drive_device::SAG, 100.0);
                let _ = render(&mut device, &tone, 480);
                let _ = render(&mut device, &settle, 480);
                let before = device.channels[0].sag;
                let _ = render(&mut device, &silence, 480);
                (before, device.channels[0].sag)
            };
            let ratio = after / before;
            assert!(
                (ratio - (-1.0_f64).exp()).abs() < 0.08,
                "{type_id}'s sag fell to {ratio:.4} of itself in its own time constant, not 1/e"
            );
        }
    }

    #[test]
    fn no_drive_device_makes_a_sound_out_of_silence() {
        // ⚠ A bias control makes a constant out of nothing, which is exactly
        // what the DC blocker and the shaper priming in each of these are for.
        for type_id in ["clipper", "tube_saturator", "drive", "wavefolder"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }
}
