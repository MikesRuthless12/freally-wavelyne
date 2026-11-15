//! ⛔ **The synth's own filter, as an effect** (TASK-671) — the reference's "the full filter set as
//! a master effect": one of the voice filter's types ([`wavelyne_wavetable::filter::TYPES`]) run
//! over a bus, in a slot of its own.
//!
//! ▶ **The same models the voices run** — never a second set of filters. Each model is built for
//! one "voice", the bus, by [`crate::devices::wavetable::filters::model`]: the engine's own
//! constructors ([`wavelyne_wavetable::filter::MODELS`]), and this crate's where the device
//! installs its own (the frequency-shifting types, TASK-668).
//!
//! ⛔ **Every field of [`FilterSettings`] from a control of its own**, as a voice sets it: the
//! type's mode, Cutoff, Resonance, Drive and Mix, then Shape, Stereo and Clean Drive (appended,
//! the integration follow-ups) — written out field by field, never `..Default`, so a field the
//! filters gain stops this file compiling until the rack decides what sets it. A module saved
//! before the three existed reads them at their defaults: the sound it was saved with.

use wavelyne_wavetable::filter::{self, FilterModel, FilterSettings};
use wavelyne_wavetable::state::rack::Module;

use crate::device::Context;

use super::units::{self, FILTER_PARAMS};
use super::{control, Build, Moment, RackUnit};

/// ⛔ The synth's filter in a rack.
pub(crate) struct FilterUnit {
    /// The model, built for one voice; `None` for a type with no constructor here.
    model: Option<Box<dyn FilterModel>>,
    /// What it is told.
    settings: FilterSettings,
}

impl FilterUnit {
    /// ⛔ Built from its module. Off the audio thread.
    pub(crate) fn new(module: &Module, build: &Build<'_>) -> Self {
        let params = FILTER_PARAMS;
        let value = |index| control(module, params, index);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let kind = filter::type_at(value(units::filter::TYPE) as usize);
        let model = crate::devices::wavetable::filters::model(kind.model).map(|mut model| {
            model.prepare(build.rate, 1);
            model
        });
        Self {
            model,
            settings: FilterSettings {
                mode: kind.mode,
                cutoff: value(units::filter::CUTOFF).min(0.45 * build.rate),
                resonance: value(units::filter::RESONANCE) / 100.0,
                drive: value(units::filter::DRIVE) / 100.0,
                mix: value(units::filter::MIX) / 100.0,
                rate: build.rate,
                shape: value(units::filter::SHAPE) / 100.0,
                stereo: value(units::filter::STEREO),
                clean: value(units::filter::CLEAN) >= 0.5,
            },
        }
    }
}

impl RackUnit for FilterUnit {
    fn latency(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        if let Some(model) = &mut self.model {
            model.reset();
        }
    }

    fn is_live(&self, index: usize) -> bool {
        matches!(
            index,
            units::filter::CUTOFF
                | units::filter::RESONANCE
                | units::filter::DRIVE
                | units::filter::MIX
                | units::filter::SHAPE
                | units::filter::STEREO
                | units::filter::CLEAN
        )
    }

    fn set_control(&mut self, index: usize, value: f64) {
        match index {
            units::filter::CUTOFF => {
                self.settings.cutoff = value.min(0.45 * self.settings.rate);
            }
            units::filter::RESONANCE => self.settings.resonance = (value / 100.0).clamp(0.0, 1.0),
            units::filter::DRIVE => self.settings.drive = (value / 100.0).clamp(0.0, 1.0),
            units::filter::MIX => self.settings.mix = (value / 100.0).clamp(0.0, 1.0),
            units::filter::SHAPE => self.settings.shape = (value / 100.0).clamp(-1.0, 1.0),
            units::filter::STEREO => self.settings.stereo = value.clamp(-24.0, 24.0),
            units::filter::CLEAN => self.settings.clean = value >= 0.5,
            _ => {}
        }
    }

    fn process(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        _moment: &Moment,
        _context: &Context<'_>,
    ) {
        if let Some(model) = &mut self.model {
            let frames = left.len().min(right.len());
            model.process(0, &self.settings, &mut left[..frames], &mut right[..frames]);
        }
    }
}
