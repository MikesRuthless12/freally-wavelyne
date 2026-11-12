//! ⛔ **The mixer's controls** — [`super::BlockId::Mixer`] (TASK-667). Each source's own level,
//! pan, output and sends are in its own block ([`super::osc`]); here are the filters' outputs,
//! the direct path and the two buses.

use super::ParamDef;

/// How the two filters are wired. ⚠ Order is [`crate::mixer::FilterRouting`]'s.
pub const FILTER_ROUTINGS: &[&str] = &["Series", "Parallel"];

/// Where bus 1 goes.
pub const BUS1_ROUTES: &[&str] = &["Master", "Bus 2"];

/// Series or parallel.
pub const FILTER_ROUTING: usize = 0;
/// Filter 1's level.
pub const FILTER1_LEVEL: usize = 1;
/// Its pan.
pub const FILTER1_PAN: usize = 2;
/// Its send to bus 1.
pub const FILTER1_BUS1: usize = 3;
/// Its send to bus 2.
pub const FILTER1_BUS2: usize = 4;
/// Filter 2's level.
pub const FILTER2_LEVEL: usize = 5;
/// Its pan.
pub const FILTER2_PAN: usize = 6;
/// Its send to bus 1.
pub const FILTER2_BUS1: usize = 7;
/// Its send to bus 2.
pub const FILTER2_BUS2: usize = 8;
/// The direct path's level.
pub const DIRECT_LEVEL: usize = 9;
/// Whether the direct path rides the amp envelope.
pub const DIRECT_ENVELOPE: usize = 10;
/// Bus 1's return level.
pub const BUS1_LEVEL: usize = 11;
/// Bus 2's return level.
pub const BUS2_LEVEL: usize = 12;
/// Where bus 1 goes: the master or bus 2.
pub const BUS1_ROUTE: usize = 13;
/// How many.
pub const FIELDS: usize = BUS1_ROUTE + 1;

/// The mixer's field `field`, as an index into [`super::PARAMS`].
#[must_use]
pub const fn index(field: usize) -> usize {
    super::base(super::BlockId::Mixer) + field
}

/// ⛔ The block.
pub const PARAMS: &[ParamDef] = &[
    ParamDef::choice("filter_routing", "Filter Routing", FILTER_ROUTINGS, 1.0),
    ParamDef::percent("filter1_level", "Filter 1 Level", 0.0, 100.0, 100.0),
    ParamDef::percent("filter1_pan", "Filter 1 Pan", -100.0, 100.0, 0.0),
    ParamDef::percent("filter1_bus1", "Filter 1 Bus 1", 0.0, 100.0, 0.0),
    ParamDef::percent("filter1_bus2", "Filter 1 Bus 2", 0.0, 100.0, 0.0),
    ParamDef::percent("filter2_level", "Filter 2 Level", 0.0, 100.0, 100.0),
    ParamDef::percent("filter2_pan", "Filter 2 Pan", -100.0, 100.0, 0.0),
    ParamDef::percent("filter2_bus1", "Filter 2 Bus 1", 0.0, 100.0, 0.0),
    ParamDef::percent("filter2_bus2", "Filter 2 Bus 2", 0.0, 100.0, 0.0),
    ParamDef::percent("direct_level", "Direct Level", 0.0, 100.0, 100.0),
    ParamDef::switch("direct_envelope", "Direct Envelope", true),
    ParamDef::percent("bus1_level", "Bus 1 Level", 0.0, 100.0, 100.0).fixed(),
    ParamDef::percent("bus2_level", "Bus 2 Level", 0.0, 100.0, 100.0).fixed(),
    ParamDef::choice("bus1_route", "Bus 1 Output", BUS1_ROUTES, 0.0),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::PARAMS as ALL;

    #[test]
    fn the_indices_name_the_controls_they_say() {
        let fields = [
            (FILTER_ROUTING, "filter_routing"),
            (FILTER1_LEVEL, "filter1_level"),
            (FILTER1_PAN, "filter1_pan"),
            (FILTER1_BUS1, "filter1_bus1"),
            (FILTER1_BUS2, "filter1_bus2"),
            (FILTER2_LEVEL, "filter2_level"),
            (FILTER2_PAN, "filter2_pan"),
            (FILTER2_BUS1, "filter2_bus1"),
            (FILTER2_BUS2, "filter2_bus2"),
            (DIRECT_LEVEL, "direct_level"),
            (DIRECT_ENVELOPE, "direct_envelope"),
            (BUS1_LEVEL, "bus1_level"),
            (BUS2_LEVEL, "bus2_level"),
            (BUS1_ROUTE, "bus1_route"),
        ];
        assert_eq!(fields.len(), FIELDS);
        for (field, id) in fields {
            assert_eq!(ALL[index(field)].id, id);
        }
    }
}
