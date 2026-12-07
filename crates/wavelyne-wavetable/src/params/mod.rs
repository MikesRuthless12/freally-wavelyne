//! ⛔⛔ **Every control of Wavelyne Wavetable, described once, in blocks** — the table the
//! device's `DeviceSpec::params` is made from (`wavelyne_dsp::devices::wavetable::params`).
//!
//! ## ⛔ Blocks, in a fixed order, each owned by one builder
//!
//! The synth has hundreds of controls, written by eight builders at once. So the table is cut
//! into [`BlockId`]s, each its own `const` slice in its own file of this module, and the whole
//! table ([`PARAMS`]) is those slices laid end to end **in [`BlockId::ALL`]'s order**, at compile
//! time. Each block's first index is [`base`]`(block)`, computed from the lengths before it, and
//! every reader adds its field to that base (`osc::index(1, osc::LEVEL)`). So:
//!
//! - **A builder appends inside their own block, in their own file**, and nobody renumbers by
//!   hand: the blocks after it move with it, because every index is computed.
//! - ⛔ **When `v0.20.0` ships, the layout freezes.** A project stores a stock device's controls
//!   by position (`Device::params`), so from that release a block never grows again: a control
//!   added later goes in [`BlockId::Appendix`], at the very end, like any other device's.
//!
//! ⚠ Why not gaps of reserved placeholder controls between the blocks: every placeholder would be
//! a real control to the project file, the gate suite, the panel and the automation list, for
//! ever. Computed bases give each builder the same independence with nothing to hide.
//!
//! ## ⛔ How a control says it is modulatable
//!
//! [`ParamDef::modulatable`]. A continuous control is a modulation destination unless it is
//! marked [`ParamDef::fixed`]; a selector and a switch never are. The matrix moves a destination
//! in **travel** — a fraction of the knob's own sweep, through its taper — so a modulation
//! amount means the same on a cutoff and on a level ([`ParamDef::with_travel_offset`]).

pub mod core;
pub mod filter;
pub mod granular;
pub mod kinds;
pub mod mixer;
pub mod modulation;
pub mod osc;
pub mod sample;
pub mod sequencing;
pub mod tuning;

/// What a number means. ⚠ Mirrors `wavelyne_dsp::device::Unit` variant for variant — the
/// device converts with an exhaustive `match`, so a variant added on one side stops the
/// other compiling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    /// A bare number.
    None,
    /// `dB`.
    Decibels,
    /// `Hz`.
    Hertz,
    /// `ms`.
    Milliseconds,
    /// `s`.
    Seconds,
    /// `%`.
    Percent,
    /// `st`.
    Semitones,
    /// `¢`.
    Cents,
    /// `°`.
    Degrees,
    /// `oct`.
    Octaves,
    /// A count of things.
    Count,
    /// One of a fixed list.
    Choice,
}

/// How a control's travel maps onto its value. ⚠ Mirrors `wavelyne_dsp::device::Taper`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taper {
    /// Travel and value move together.
    Linear,
    /// Equal travel is equal ratio. ⚠ `min > 0`.
    Logarithmic,
    /// Travel squared: resolution at the bottom.
    Squared,
    /// Whole numbers only.
    Stepped,
}

/// The two labels every switch offers. ⚠ "Off" first: `wavelyne_dsp`'s gate holds it.
pub const SWITCH: &[&str] = &["Off", "On"];

/// ⛔ **One control, described once** — what `wavelyne_dsp::device::ParamSpec` is made from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamDef {
    /// Stable for ever: it is in a saved project.
    pub id: &'static str,
    /// What the panel calls it, in English (its locale key is derived from this).
    pub name: &'static str,
    /// What the number means.
    pub unit: Unit,
    /// The smallest value.
    pub min: f64,
    /// The largest value.
    pub max: f64,
    /// Where a double-click returns to.
    pub default: f64,
    /// How travel maps to value.
    pub taper: Taper,
    /// Decimal places in a readout.
    pub decimals: u8,
    /// The labels, for [`Unit::Choice`].
    pub choices: &'static [&'static str],
    /// ⛔ Whether the modulation matrix may move it.
    pub modulatable: bool,
    /// ⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): kept in its place so a
    /// saved project's later controls stay theirs, read as its default, on no panel
    /// (`wavelyne_dsp::device::ParamSpec::retired`, which this becomes).
    pub retired: bool,
}

impl ParamDef {
    /// A continuous control — modulatable unless [`Self::fixed`] says otherwise.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        id: &'static str,
        name: &'static str,
        unit: Unit,
        min: f64,
        max: f64,
        default: f64,
        taper: Taper,
        decimals: u8,
    ) -> Self {
        Self {
            id,
            name,
            unit,
            min,
            max,
            default,
            taper,
            decimals,
            choices: &[],
            modulatable: !matches!(taper, Taper::Stepped),
            retired: false,
        }
    }

    /// A percentage, `min ..= max`, linear, no decimals.
    #[must_use]
    pub const fn percent(
        id: &'static str,
        name: &'static str,
        min: f64,
        max: f64,
        default: f64,
    ) -> Self {
        Self::new(id, name, Unit::Percent, min, max, default, Taper::Linear, 0)
    }

    /// A selector over a fixed list. ⚠ Never modulatable.
    #[must_use]
    pub const fn choice(
        id: &'static str,
        name: &'static str,
        choices: &'static [&'static str],
        default: f64,
    ) -> Self {
        Self {
            id,
            name,
            unit: Unit::Choice,
            min: 0.0,
            max: if choices.is_empty() {
                0.0
            } else {
                (choices.len() - 1) as f64
            },
            default,
            taper: Taper::Stepped,
            decimals: 0,
            choices,
            modulatable: false,
            retired: false,
        }
    }

    /// An Off / On switch.
    #[must_use]
    pub const fn switch(id: &'static str, name: &'static str, on: bool) -> Self {
        Self::choice(id, name, SWITCH, if on { 1.0 } else { 0.0 })
    }

    /// ⛔ The same control, **retired**: kept in its place, read as its default, on no panel.
    #[must_use]
    pub const fn retired(mut self) -> Self {
        self.retired = true;
        self
    }

    /// ⛔ The same control, **not** a modulation destination.
    #[must_use]
    pub const fn fixed(mut self) -> Self {
        self.modulatable = false;
        self
    }

    /// ⛔ **The clamp, once.** A NaN answers the default. ⚠ The same rule as
    /// `wavelyne_dsp::device::ParamSpec::clamp`, pinned to it by the device's tests.
    #[must_use]
    pub fn clamp(&self, value: f64) -> f64 {
        if value.is_nan() {
            return self.default;
        }
        let clamped = value.clamp(self.min.min(self.max), self.max.max(self.min));
        if matches!(self.taper, Taper::Stepped) {
            clamped.round()
        } else {
            clamped
        }
    }

    /// Value from travel in `0 ..= 1`. ⚠ `ParamSpec::from_travel`'s law, pinned to it.
    #[must_use]
    pub fn value_at(&self, travel: f64) -> f64 {
        let travel = if travel.is_nan() {
            0.0
        } else {
            travel.clamp(0.0, 1.0)
        };
        let value = match self.taper {
            Taper::Linear | Taper::Stepped => travel.mul_add(self.max - self.min, self.min),
            Taper::Squared => (travel * travel).mul_add(self.max - self.min, self.min),
            Taper::Logarithmic => {
                if self.min <= 0.0 || self.max <= 0.0 {
                    travel.mul_add(self.max - self.min, self.min)
                } else {
                    self.min * (self.max / self.min).powf(travel)
                }
            }
        };
        self.clamp(value)
    }

    /// Travel in `0 ..= 1` from a value. ⚠ `ParamSpec::to_travel`'s law, pinned to it.
    #[must_use]
    pub fn travel_of(&self, value: f64) -> f64 {
        let value = self.clamp(value);
        let span = self.max - self.min;
        if span.abs() < f64::EPSILON {
            return 0.0;
        }
        let travel = match self.taper {
            Taper::Linear | Taper::Stepped => (value - self.min) / span,
            Taper::Squared => ((value - self.min) / span).max(0.0).sqrt(),
            Taper::Logarithmic => {
                if self.min <= 0.0 || self.max <= 0.0 {
                    (value - self.min) / span
                } else {
                    (value / self.min).ln() / (self.max / self.min).ln()
                }
            }
        };
        travel.clamp(0.0, 1.0)
    }

    /// ⛔ **A value moved by modulation**: `travel` (the control's own) plus `offset`, in
    /// fractions of the sweep, clamped to the sweep. A modulation of `+0.25` is a quarter of
    /// the knob whatever the control is.
    #[must_use]
    pub fn with_travel_offset(&self, travel: f64, offset: f64) -> f64 {
        self.value_at(travel + offset)
    }
}

/// ⛔ **The blocks, in the order they are laid end to end.** See the module header.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BlockId {
    /// The voice engine: mode, voices, glide, bend, quality, velocity, output (TASK-661).
    Core,
    /// The three main oscillators (TASK-661, TASK-662).
    Oscillators,
    /// The sub oscillator (TASK-661).
    Sub,
    /// The noise source (TASK-661).
    Noise,
    /// Routing, the filters' outputs and the buses (TASK-667).
    Mixer,
    /// The two filter units (TASK-668's builder; a working state-variable filter seeded here).
    Filters,
    /// Envelopes, LFOs and macros (TASK-669's builder; one envelope, one LFO and the eight
    /// macros seeded here).
    Modulation,
    /// Sample and Multisample modes (TASK-664's builder).
    Sample,
    /// Granular mode (TASK-665's builder).
    Granular,
    /// Spectral mode (TASK-666's builder).
    Spectral,
    /// The wavetable editor's controls, if it has any (TASK-663's builder).
    Editor,
    /// The arpeggiator and the clip sequencer (TASK-670's builder).
    Sequencing,
    /// The effects rack's controls (TASK-671's builder).
    Effects,
    /// Tunings, layers and expression (TASK-672's builder).
    Tuning,
    /// ⛔ Everything added after `v0.20.0` ships, from every builder, in the order it came.
    Appendix,
}

impl BlockId {
    /// Every block, in table order. ⛔ Never reordered.
    pub const ALL: [Self; 15] = [
        Self::Core,
        Self::Oscillators,
        Self::Sub,
        Self::Noise,
        Self::Mixer,
        Self::Filters,
        Self::Modulation,
        Self::Sample,
        Self::Granular,
        Self::Spectral,
        Self::Editor,
        Self::Sequencing,
        Self::Effects,
        Self::Tuning,
        Self::Appendix,
    ];

    /// The block's controls.
    #[must_use]
    pub const fn params(self) -> &'static [ParamDef] {
        match self {
            Self::Core => core::PARAMS,
            Self::Oscillators => &osc::PARAMS,
            Self::Sub => osc::SUB_PARAMS,
            Self::Noise => osc::NOISE_PARAMS,
            Self::Mixer => mixer::PARAMS,
            Self::Filters => &filter::PARAMS,
            Self::Modulation => modulation::PARAMS,
            Self::Sample => kinds::SAMPLE_PARAMS,
            Self::Granular => kinds::GRANULAR_PARAMS,
            Self::Spectral => kinds::SPECTRAL_PARAMS,
            Self::Editor => kinds::EDITOR_PARAMS,
            Self::Sequencing => sequencing::PARAMS,
            Self::Effects => sequencing::EFFECTS_PARAMS,
            Self::Tuning => tuning::PARAMS,
            Self::Appendix => tuning::APPENDIX_PARAMS,
        }
    }

    /// Where the block sits in [`BlockId::ALL`].
    #[must_use]
    pub const fn position(self) -> usize {
        let mut at = 0;
        while at < Self::ALL.len() {
            if Self::ALL[at] as u8 == self as u8 {
                return at;
            }
            at += 1;
        }
        Self::ALL.len()
    }

    /// The block's short name, for the face and for a refusal.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Oscillators => "oscillators",
            Self::Sub => "sub",
            Self::Noise => "noise",
            Self::Mixer => "mixer",
            Self::Filters => "filters",
            Self::Modulation => "modulation",
            Self::Sample => "sample",
            Self::Granular => "granular",
            Self::Spectral => "spectral",
            Self::Editor => "editor",
            Self::Sequencing => "sequencing",
            Self::Effects => "effects",
            Self::Tuning => "tuning",
            Self::Appendix => "appendix",
        }
    }
}

/// ⛔ **Where `block`'s first control sits** in [`PARAMS`].
#[must_use]
pub const fn base(block: BlockId) -> usize {
    let mut sum = 0;
    let mut at = 0;
    let end = block.position();
    while at < end {
        sum += BlockId::ALL[at].params().len();
        at += 1;
    }
    sum
}

/// ⛔ **How many controls the synth has**, every block counted.
pub const COUNT: usize = base(BlockId::Appendix) + BlockId::Appendix.params().len();

/// A placeholder the table is filled over at compile time; never left in it.
const UNSET: ParamDef = ParamDef::percent("", "", 0.0, 1.0, 0.0);

/// ⛔ **Every control, in panel and storage order** — the blocks laid end to end.
///
/// ⚠ A `const`, not a `static`, however large it grows: the device converts it to the roster's
/// specs at compile time (`wavelyne_dsp::devices::wavetable::params`), which a static cannot
/// feed.
#[allow(clippy::large_const_arrays)]
pub const PARAMS: [ParamDef; COUNT] = {
    let mut out = [UNSET; COUNT];
    let mut at = 0;
    let mut block = 0;
    while block < BlockId::ALL.len() {
        let params = BlockId::ALL[block].params();
        let mut field = 0;
        while field < params.len() {
            out[at] = params[field];
            at += 1;
            field += 1;
        }
        block += 1;
    }
    out
};

/// Which block a control index falls in, or `None` past the end.
#[must_use]
pub fn block_of(index: usize) -> Option<BlockId> {
    BlockId::ALL.iter().copied().find(|block| {
        let start = base(*block);
        index >= start && index < start + block.params().len()
    })
}

/// Every control's default, in order. ⚠ Allocates: off the audio thread.
#[must_use]
pub fn defaults() -> Vec<f64> {
    PARAMS.iter().map(|param| param.default).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_blocks_lie_end_to_end_with_nothing_lost_or_doubled() {
        let mut at = 0;
        for block in BlockId::ALL {
            assert_eq!(
                base(block),
                at,
                "{} starts in the wrong place",
                block.name()
            );
            for (field, param) in block.params().iter().enumerate() {
                assert_eq!(PARAMS[at + field], *param, "{}[{field}]", block.name());
            }
            at += block.params().len();
        }
        assert_eq!(at, COUNT);
        assert!(PARAMS.iter().all(|param| !param.id.is_empty()));
    }

    #[test]
    fn every_id_is_unique_and_every_default_is_in_range() {
        let ids: HashSet<_> = PARAMS.iter().map(|param| param.id).collect();
        assert_eq!(ids.len(), COUNT);
        for param in &PARAMS {
            assert!(
                param.default >= param.min && param.default <= param.max,
                "{}",
                param.id
            );
            assert!(
                !matches!(param.taper, Taper::Logarithmic) || param.min > 0.0,
                "{}",
                param.id
            );
            if param.unit == Unit::Choice {
                assert!(!param.modulatable, "{} is a selector", param.id);
            }
        }
    }

    #[test]
    fn travel_round_trips_through_every_control() {
        for param in &PARAMS {
            for step in 0..=32 {
                let travel = f64::from(step) / 32.0;
                let value = param.value_at(travel);
                assert!(value >= param.min - 1e-9 && value <= param.max + 1e-9);
                if !matches!(param.taper, Taper::Stepped) {
                    assert!(
                        (param.travel_of(value) - travel).abs() < 1e-9,
                        "{}",
                        param.id
                    );
                }
            }
        }
    }

    #[test]
    fn a_control_is_found_in_its_own_block() {
        assert_eq!(block_of(0), Some(BlockId::Core));
        assert_eq!(block_of(base(BlockId::Mixer)), Some(BlockId::Mixer));
        assert_eq!(block_of(COUNT), None);
    }
}
