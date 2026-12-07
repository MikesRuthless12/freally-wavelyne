//! ⛔ **The touch planners** (Phase M14.2, TASK-950): the families the keyboard and the fretted
//! planners do not play — each note a touch ([`crate::model::TouchEvent`]) of a hand's finger, or
//! of what it holds, on a named part of the instrument's model.

pub mod brass;
pub mod hands;
pub mod mallets;
pub mod reeds;
pub mod strings;
pub mod winds;

use crate::model::{Arrangement, HandPlan, InstrumentId, MalletModel};

pub mod thumbs;

/// The notes `instrument` has a part for, lowest and highest (its bars, …).
pub fn range_of(instrument: InstrumentId) -> (u8, u8) {
    match instrument {
        InstrumentId::Mallets(model) => {
            let bars = mallets::bars_of(model);
            (bars.low, bars.high)
        }
        InstrumentId::Brass(model) => brass::range(model),
        InstrumentId::Winds(model) => winds::range(model),
        InstrumentId::Reeds(model) => reeds::range(model),
        InstrumentId::HandDrum(_) => (0, 127),
        InstrumentId::Strung(model) => strings::range(model),
        _ => (crate::model::PIANO_LOW, crate::model::PIANO_HIGH),
    }
}

/// The plan for `arrangement` on `instrument`, by its family's planner.
pub fn plan(arrangement: &Arrangement, instrument: InstrumentId) -> HandPlan {
    match instrument {
        InstrumentId::Mallets(MalletModel::Kalimba) => thumbs::plan(arrangement, instrument),
        InstrumentId::Mallets(model) => {
            mallets::plan(arrangement, instrument, mallets::bars_of(model))
        }
        InstrumentId::Brass(model) => brass::plan(arrangement, instrument, model),
        InstrumentId::Winds(model) => winds::plan(arrangement, instrument, model),
        InstrumentId::Reeds(model) => reeds::plan(arrangement, instrument, model),
        InstrumentId::HandDrum(model) => hands::plan(arrangement, instrument, model),
        InstrumentId::Strung(model) => strings::plan(arrangement, instrument, model),
        _ => HandPlan::new(arrangement.id, instrument),
    }
}
