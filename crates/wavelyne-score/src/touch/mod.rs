//! ⛔ **The touch planners** (Phase M14.2, TASK-950): the families the keyboard and the fretted
//! planners do not play — each note a touch ([`crate::model::TouchEvent`]) of a hand's finger, or
//! of what it holds, on a named part of the instrument's model.

pub mod brass;
pub mod mallets;

use crate::model::{Arrangement, HandPlan, InstrumentId, MalletModel};

/// The notes `instrument` has a part for, lowest and highest (its bars, …).
pub fn range_of(instrument: InstrumentId) -> (u8, u8) {
    match instrument {
        InstrumentId::Mallets(MalletModel::Marimba) => (36, 96),
        InstrumentId::Mallets(MalletModel::Xylophone) => (53, 96),
        InstrumentId::Mallets(MalletModel::Vibraphone) => (53, 89),
        InstrumentId::Mallets(MalletModel::Glockenspiel) => (55, 84),
        InstrumentId::Brass(model) => brass::range(model),
        _ => (crate::model::PIANO_LOW, crate::model::PIANO_HIGH),
    }
}

/// The plan for `arrangement` on `instrument`, by its family's planner.
pub fn plan(arrangement: &Arrangement, instrument: InstrumentId) -> HandPlan {
    match instrument {
        InstrumentId::Mallets(_) => mallets::plan(arrangement, instrument, range_of(instrument)),
        InstrumentId::Brass(model) => brass::plan(arrangement, instrument, model),
        _ => HandPlan::new(arrangement.id, instrument),
    }
}
