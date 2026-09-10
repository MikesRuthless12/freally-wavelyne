//! ⛔ **The stock devices themselves**, and the one place a `Box<dyn
//! StockDevice>` is made.
//!
//! ## ⛔ Why the indices are constants and there is a test for each
//!
//! A device reads its controls by index on the audio thread, because a string
//! lookup per block per control is a real cost and a `String` is forbidden
//! there anyway. So each device declares `const P_THRESHOLD: usize = 0;` and so
//! on — and each one has a test asserting the constant names the control the
//! registry has at that position. *"When two pieces of code can answer the same
//! question, add a test that they agree."* Reordering a panel without moving
//! the constants would otherwise silently point the threshold knob at the
//! ratio, which is a device that works and is wrong.
//!
//! ## ⚠ What every device in here does the same way
//!
//! - **`prepare` allocates; `process` does not.** Every buffer, every delay
//!   line, every oversampler is sized there and refuses to grow.
//! - **Latency is declared and measured.** [`crate::device::StockDevice::latency_samples`]
//!   is asserted against an impulse in `tests/latency.rs` for every device.
//! - **A `Mix` control is dry/wet against a DELAY-MATCHED dry**, so a device
//!   with latency at 50 % mix does not comb-filter itself. ⛔ The single most
//!   common bug in a parallel path, and the reason [`DryPath`] exists.

use crate::device::{DeviceSpec, StockDevice};

mod amp;
mod character;
mod drive;
mod dynamics;
mod echo;
mod eq;
pub mod instrument;
mod multiband;
mod note;
mod percussion;
mod resonant;
mod reverb;
pub mod sampler;
mod space;
mod spectral;
mod stereo;
mod time;
mod timeline;

/// ⛔ **The factory.** See [`crate::registry::build`], which is the only caller.
pub(crate) fn construct(spec: &'static DeviceSpec) -> Option<Box<dyn StockDevice>> {
    Some(match spec.type_id {
        "whetstone" => Box::new(eq::Whetstone::new(spec)) as Box<dyn StockDevice>,
        "hilt" => Box::new(eq::Hilt::new(spec)),
        "temper" => Box::new(eq::Temper::new(spec)),
        "vise" => Box::new(dynamics::Vise::new(spec)),
        "weld" => Box::new(dynamics::Weld::new(spec)),
        "strata" => Box::new(multiband::Strata::new(spec)),
        "parry" => Box::new(dynamics::Parry::new(spec)),
        "ceiling" => Box::new(dynamics::Ceiling::new(spec)),
        "peen" => Box::new(dynamics::Peen::new(spec)),
        "quench" => Box::new(dynamics::Quench::new(spec)),
        "shear" => Box::new(drive::Shear::new(spec)),
        "triode" => Box::new(drive::Triode::new(spec)),
        "rasp" => Box::new(drive::Rasp::new(spec)),
        "fold" => Box::new(drive::Fold::new(spec)),
        "relay" => Box::new(time::Relay::new(spec)),
        "veer" => Box::new(time::Veer::new(spec)),
        "edge" => Box::new(resonant::Edge::new(spec)),
        "stance" => Box::new(stereo::Stance::new(spec)),
        "chamber" => Box::new(reverb::Chamber::new(spec)),
        "foil" => Box::new(reverb::Foil::new(spec)),
        "coil" => Box::new(reverb::Coil::new(spec)),
        "spool" => Box::new(echo::Spool::new(spec)),
        "sparks" => Box::new(echo::Sparks::new(spec)),
        "comb" => Box::new(echo::Comb::new(spec)),
        "shoal" => Box::new(echo::Shoal::new(spec)),
        "oxide" => Box::new(amp::Oxide::new(spec)),
        "furnace" => Box::new(amp::Furnace::new(spec)),
        "baffle" => Box::new(amp::Baffle::new(spec)),
        "runner" => Box::new(note::Runner::new(spec)),
        "weight" => Box::new(note::Weight::new(spec)),
        "hold" => Box::new(note::Hold::new(spec)),
        "scatter" => Box::new(note::Scatter::new(spec)),
        "trail" => Box::new(note::Trail::new(spec)),
        "hone" => Box::new(note::Hone::new(spec)),
        "stack" => Box::new(note::Stack::new(spec)),
        "hand" => Box::new(note::Hand::new(spec)),
        "rake" => Box::new(note::Rake::new(spec)),
        "turn" => Box::new(note::Turn::new(spec)),
        "approach" => Box::new(note::Approach::new(spec)),
        "weave" => Box::new(note::Weave::new(spec)),
        "tread" => Box::new(note::Tread::new(spec)),
        "revoice" => Box::new(note::Revoice::new(spec)),
        "skin" => Box::new(percussion::Skin::new(spec)),
        "bronze" => Box::new(percussion::Bronze::new(spec)),
        "sideband" => Box::new(percussion::Sideband::new(spec)),
        "waypoint" => Box::new(timeline::Waypoint::new(spec)),
        "guard" => Box::new(timeline::Guard::new(spec)),
        "lantern" => Box::new(timeline::Lantern::new(spec)),
        "gild" => Box::new(character::Gild::new(spec)),
        "wear" => Box::new(character::Wear::new(spec)),
        "feint" => Box::new(character::Feint::new(spec)),
        "skywave" => Box::new(character::Skywave::new(spec)),
        "toll" => Box::new(space::Toll::new(spec)),
        "vault" => Box::new(space::Vault::new(spec)),
        "cleave" => Box::new(spectral::Cleave::new(spec)),
        "strand" => Box::new(spectral::Strand::new(spec)),
        "crucible" => Box::new(instrument::Crucible::new(spec)),
        "flint" => Box::new(instrument::Flint::new(spec)),
        "hammer" => Box::new(instrument::Hammer::new(spec)),
        "bench" => Box::new(instrument::Bench::new(spec)),
        "filings" => Box::new(instrument::Filings::new(spec)),
        "armory" => Box::new(instrument::Armory::new(spec)),
        "sift" => Box::new(spectral::Sift::new(spec)),
        "yield" => Box::new(note::Yield::new(spec)),
        "press" => Box::new(note::Press::new(spec)),
        "ply" => Box::new(spectral::Ply::new(spec)),
        "rein" => Box::new(timeline::Rein::new(spec)),
        "muster" => Box::new(instrument::Muster::new(spec)),
        "quiver" => Box::new(instrument::Quiver::new(spec)),
        _ => return None,
    })
}

/// ⛔ **Every control's current value, by index.**
///
/// ⚠ Clamped on the way in, once, by [`crate::device::ParamSpec::clamp`] — so
/// nothing downstream has to re-check and the readout and the DSP cannot
/// disagree about what a knob at its end is set to.
#[derive(Clone, Debug)]
pub(crate) struct Params {
    /// What the controls are.
    spec: &'static DeviceSpec,
    /// Where they are.
    values: Vec<f64>,
}

impl Params {
    /// Every control at its default.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            spec,
            values: spec.defaults(),
        }
    }

    /// What it describes.
    pub(crate) const fn spec(&self) -> &'static DeviceSpec {
        self.spec
    }

    /// Move one. ⚠ An index this device does not have is ignored: it arrives
    /// from a `.wavelyne` file written by another version.
    pub(crate) fn set(&mut self, index: usize, value: f64) {
        let Some(param) = self.spec.params.get(index) else {
            return;
        };
        if let Some(slot) = self.values.get_mut(index) {
            *slot = param.clamp(value);
        }
    }

    /// Read one. ⚠ An index that is not there answers zero rather than
    /// panicking, for the same reason.
    pub(crate) fn get(&self, index: usize) -> f64 {
        self.values.get(index).copied().unwrap_or(0.0)
    }

    /// Read one as a whole number — a selector, a count, a factor.
    pub(crate) fn index_at(&self, index: usize) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let rounded = self.get(index).round().max(0.0) as usize;
        rounded
    }

    /// Read one as a switch. ⚠ Every two-state control in this crate is
    /// `["Off", "On"]`, so index 1 is on. Asserted per device.
    pub(crate) fn on(&self, index: usize) -> bool {
        self.index_at(index) >= 1
    }
}

/// ⛔ **A dry path delayed to match a wet one.**
///
/// ▶ **Why a device with latency cannot just keep its input around.** A `Mix`
/// control blends the processed signal against the unprocessed one. If the
/// processing is late by even a handful of samples — an oversampler, a
/// look-ahead, a linear-phase filter — then a 50 % blend is a comb filter with
/// its first notch at half the latency, and the device sounds thin in a way its
/// panel gives no clue about. ⚠ It is the single most common bug in a parallel
/// path and it is invisible at 100 % wet, which is where everybody tests.
#[derive(Clone, Debug, Default)]
pub(crate) struct DryPath {
    /// The line.
    buffer: Vec<f64>,
    /// Write cursor.
    cursor: usize,
    /// How far back to read.
    delay: usize,
}

impl DryPath {
    /// A path able to hold `max_delay` samples.
    pub(crate) fn prepare(&mut self, max_delay: usize) {
        self.buffer = vec![0.0; max_delay.max(1).next_power_of_two()];
        self.cursor = 0;
        self.delay = 0;
    }

    /// Match the wet path's latency. ⚠ Clamped to what was reserved rather than
    /// growing, which would allocate on the audio thread.
    pub(crate) fn set_delay(&mut self, delay: usize) {
        self.delay = delay.min(self.buffer.len().saturating_sub(1));
    }

    /// Empty it.
    pub(crate) fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.cursor = 0;
    }

    /// Put one sample in and take the delayed one out.
    pub(crate) fn tick(&mut self, sample: f64) -> f64 {
        if self.buffer.is_empty() {
            return sample;
        }
        let mask = self.buffer.len() - 1;
        self.buffer[self.cursor] = sample;
        let read = (self.cursor + self.buffer.len() - self.delay) & mask;
        self.cursor = (self.cursor + 1) & mask;
        self.buffer[read]
    }
}

/// ⛔ **A multi-rate wow and flutter generator**, shared by `Spool` and
/// `Oxide`.
///
/// ⚠ **One generator, because a machine is a machine.** A tape echo and a tape
/// saturator are the same transport with different things hanging off it; two
/// generators would be two answers to what 20 % wow sounds like, found by
/// putting both on a track.
///
/// ▶ **One rate is not tape.** A capstan's own rotation, the pinch roller, the
/// reel and the scrape of the tape over the head are four different periods, and
/// what a listener hears as "wow and flutter" is their sum. A single sine gives
/// a vibrato, which is the sound of an emulation rather than of a machine.
///
/// ⚠ § 2 asks `Spool` for a flutter spectrum peaking at **6 Hz ±0.5** — that is
/// the second rate below, and it is the one the Flutter control scales.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Wobble {
    /// Where each component has got to, in cycles.
    phase: [f64; 4],
}

/// The four rates, in hertz. ⚠ Mutually irrational-ish, so the sum never
/// repeats on a period anybody can hear.
const WOBBLE_RATES: [f64; 4] = [0.61, 6.0, 17.3, 41.7];

/// How much of the total each rate contributes.
///
/// ⛔ The first two are wow, the last two are flutter and scrape. The Wow and
/// Flutter controls scale them in pairs.
const WOBBLE_WEIGHTS: [f64; 4] = [1.0, 0.55, 0.22, 0.09];

impl Wobble {
    /// Advance one sample and answer the displacement, `-1.0 ..= 1.0`.
    pub(crate) fn advance(&mut self, wow: f64, flutter: f64, sample_rate: f64) -> f64 {
        let mut total = 0.0;
        for (index, rate) in WOBBLE_RATES.iter().enumerate() {
            self.phase[index] = (self.phase[index] + rate / sample_rate).fract();
            let depth = if index < 2 { wow } else { flutter };
            total +=
                WOBBLE_WEIGHTS[index] * depth * (core::f64::consts::TAU * self.phase[index]).sin();
        }
        let sum: f64 = WOBBLE_WEIGHTS.iter().sum();
        total / sum
    }

    /// Put every component back at the start.
    pub(crate) fn reset(&mut self) {
        self.phase = [0.0; 4];
    }
}

/// A parameter that must not step, because a producer is dragging it.
///
/// ⚠ **Per block, not per sample.** A control moved once per block and smoothed
/// over 5 ms is inaudible; smoothing per sample costs a multiply on every
/// control of every device for a difference nobody can hear.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Smoothed {
    /// Where it is.
    current: f64,
    /// Where it is going.
    target: f64,
    /// Per-block coefficient.
    coefficient: f64,
}

impl Smoothed {
    /// A value that reaches 63 % of a move in `blocks` blocks.
    pub(crate) fn new(value: f64, blocks: f64) -> Self {
        Self {
            current: value,
            target: value,
            coefficient: if blocks <= 0.0 {
                0.0
            } else {
                (-1.0 / blocks).exp()
            },
        }
    }

    /// Aim somewhere.
    pub(crate) const fn set(&mut self, target: f64) {
        self.target = target;
    }

    /// Go there now. For a preset recall, where a slide would be wrong.
    pub(crate) const fn jump(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    /// Advance one block and answer where it is.
    pub(crate) fn advance(&mut self) -> f64 {
        self.current = self
            .coefficient
            .mul_add(self.current - self.target, self.target);
        self.current
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;

    #[test]
    fn a_dry_path_lines_up_with_the_latency_it_was_told() {
        let mut dry = DryPath::default();
        dry.prepare(64);
        dry.set_delay(10);
        let mut out = Vec::new();
        for n in 0..32 {
            out.push(dry.tick(f64::from(n)));
        }
        // The first ten are the empty line; then the input, ten late.
        assert!(out[..10].iter().all(|value| *value == 0.0));
        assert!((out[10] - 0.0).abs() < 1e-12);
        assert!((out[20] - 10.0).abs() < 1e-12);
    }

    #[test]
    fn a_dry_path_asked_for_more_than_it_reserved_clamps_rather_than_growing() {
        let mut dry = DryPath::default();
        dry.prepare(16);
        dry.set_delay(10_000);
        for n in 0..64 {
            assert!(dry.tick(f64::from(n)).is_finite());
        }
    }

    #[test]
    fn params_clamp_once_on_the_way_in() {
        let spec = registry::find("vise").expect("in the roster");
        let mut params = Params::new(spec);
        params.set(0, 1_000.0);
        assert!((params.get(0) - spec.params[0].max).abs() < 1e-9);
        params.set(0, f64::NAN);
        assert!((params.get(0) - spec.params[0].default).abs() < 1e-9);
    }

    #[test]
    fn an_index_a_device_does_not_have_is_ignored_rather_than_a_panic() {
        // ⚠ It arrives from a `.wavelyne` file written by another version.
        let spec = registry::find("hilt").expect("in the roster");
        let mut params = Params::new(spec);
        params.set(9_999, 1.0);
        assert_eq!(params.get(9_999), 0.0);
    }

    #[test]
    fn a_smoothed_value_arrives_and_a_jump_is_immediate() {
        let mut smoothed = Smoothed::new(0.0, 4.0);
        smoothed.set(1.0);
        let mut arrived = 0.0;
        for _ in 0..200 {
            arrived = smoothed.advance();
        }
        assert!((arrived - 1.0).abs() < 1e-6, "{arrived}");
        smoothed.jump(-3.0);
        assert!((smoothed.advance() - -3.0).abs() < 1e-12);
    }

    #[test]
    fn every_switch_in_the_crate_reads_off_then_on() {
        // ⚠ `Params::on` assumes it. A device whose switch read ["On", "Off"]
        // would be inverted, would still work, and would be found by a
        // producer rather than by a test.
        //
        // ⚠ **Not every two-choice control is a switch.** `Vise`'s topology is
        // ["Feed forward", "Feed back"], which is a genuine either/or and not
        // an on/off — so the rule is about the WORD "Off", not about the
        // count. A control that offers "Off" must offer "On" opposite it.
        for spec in registry::ALL {
            for param in spec.params {
                // ⛔ **The invariant `Params::on` actually needs is that
                // "Off" is at index 0**, because it answers `index >= 1`.
                // ⚠ It is NOT that the alternative is called "On":
                // `Parry`'s Listen offers ["Off", "Sidechain"] and `Quench`'s
                // offers three, and both are correct. Asserting the label
                // would have been asserting a naming habit rather than the
                // thing that can break.
                if let Some(position) = param.choices.iter().position(|label| *label == "Off") {
                    assert_eq!(
                        position, 0,
                        "{}.{} offers Off at index {position}",
                        spec.type_id, param.id
                    );
                }
            }
        }
    }
}
