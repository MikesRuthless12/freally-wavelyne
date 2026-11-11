//! ⛔⛔ **WAVELYNE STORM'S SIXTY-TWO PRESETS** — TASK-469 (PRD FR-143; the plan's FR-024): rain,
//! thunder and full storms, each a set of controls and a map, **generated here in code** from a
//! short recipe — original, no sample and no imported template.
//!
//! ▶ A recipe names its surfaces, how many bolts it has and how far, and the knobs it moves off
//! the defaults; [`all`] lays its zones in a ring round the listener and draws its bolts from the
//! preset's own seed, so a preset is the same every time and no two are the same.

use super::controls;
use super::map::{Bolt, Listener, Point, Shape, StormMap, Surface, Zone, VERSION};

/// ⛔ **What a preset is for**, as the browser groups them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Rain alone, or nearly.
    Rain,
    /// Thunder alone, or nearly.
    Thunder,
    /// The whole storm.
    FullStorm,
}

impl Kind {
    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rain => "Rain",
            Self::Thunder => "Thunder",
            Self::FullStorm => "Full Storm",
        }
    }
}

/// ⛔ **One preset**: its name, what it is for, the controls it moves and its map.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    /// Its name.
    pub name: &'static str,
    /// What it is for.
    pub kind: Kind,
    /// `(control, value)` pairs off the defaults.
    pub controls: Vec<(usize, f64)>,
    /// Its map.
    pub map: StormMap,
}

impl Preset {
    /// ⛔ **Every control's value** — the defaults, with this preset's moved — as a recipe of the
    /// whole device (one undo step).
    #[must_use]
    pub fn values(&self, defaults: &[f64]) -> Vec<f64> {
        let mut values = defaults.to_vec();
        for (index, value) in &self.controls {
            if let Some(slot) = values.get_mut(*index) {
                *slot = *value;
            }
        }
        values
    }
}

/// A recipe, before it is laid out.
#[derive(Clone, Copy)]
struct Recipe {
    name: &'static str,
    kind: Kind,
    surfaces: &'static [Surface],
    /// Zones' distance from the listener, metres.
    reach: f64,
    /// Bolts, and how far the nearest is, km.
    bolts: usize,
    km: f64,
    knobs: &'static [(usize, f64)],
}

use controls as c;
use Surface::{Concrete, Leaf, Pond, Puddle, TinRoof, Umbrella, Window, WoodDeck};

/// The recipes, in the browser's order: rain, then thunder, then full storms.
const RECIPES: &[Recipe] = &[
    // ── Rain ──────────────────────────────────────────────────────────────────
    r(
        "Tin Roof Drizzle",
        Kind::Rain,
        &[TinRoof],
        3.0,
        0,
        0.0,
        &[(c::RAIN, 18.0), (c::WIND, 5.0)],
    ),
    r(
        "Tin Roof Deluge",
        Kind::Rain,
        &[TinRoof, TinRoof],
        3.0,
        0,
        0.0,
        &[(c::RAIN, 85.0), (c::DROP_SIZE, 30.0)],
    ),
    r(
        "Garden Leaves",
        Kind::Rain,
        &[Leaf, Leaf, Leaf],
        4.0,
        0,
        0.0,
        &[(c::RAIN, 45.0), (c::WIND, 15.0)],
    ),
    r(
        "Window Pane Shower",
        Kind::Rain,
        &[Window],
        1.5,
        0,
        0.0,
        &[(c::RAIN, 40.0)],
    ),
    r(
        "Umbrella Walk",
        Kind::Rain,
        &[Umbrella, Puddle],
        1.0,
        0,
        0.0,
        &[(c::RAIN, 50.0), (c::WIND, 10.0)],
    ),
    r(
        "Puddle Splashes",
        Kind::Rain,
        &[Puddle, Puddle, Concrete],
        2.5,
        0,
        0.0,
        &[(c::RAIN, 40.0), (c::BUBBLES, 70.0)],
    ),
    r(
        "Pond Plinks",
        Kind::Rain,
        &[Pond],
        4.0,
        0,
        0.0,
        &[(c::RAIN, 25.0), (c::BUBBLES, 95.0)],
    ),
    r(
        "Wooden Porch",
        Kind::Rain,
        &[WoodDeck, Leaf],
        3.0,
        0,
        0.0,
        &[(c::RAIN, 45.0)],
    ),
    r(
        "Concrete Yard",
        Kind::Rain,
        &[Concrete, Concrete, Puddle],
        5.0,
        0,
        0.0,
        &[(c::RAIN, 55.0)],
    ),
    r(
        "City Gutter Night",
        Kind::Rain,
        &[Concrete, Puddle, TinRoof],
        6.0,
        0,
        0.0,
        &[(c::RAIN, 50.0), (c::WIND, 12.0), (c::WIDTH, 120.0)],
    ),
    r(
        "Forest Canopy",
        Kind::Rain,
        &[Leaf, Leaf, Leaf, Leaf, Pond],
        8.0,
        0,
        0.0,
        &[(c::RAIN, 60.0), (c::WIND, 25.0)],
    ),
    r(
        "Greenhouse Glass",
        Kind::Rain,
        &[Window, Window, Window],
        3.0,
        0,
        0.0,
        &[(c::RAIN, 55.0)],
    ),
    r(
        "Camping Tarp",
        Kind::Rain,
        &[Umbrella, Leaf],
        1.5,
        0,
        0.0,
        &[(c::RAIN, 60.0), (c::DROP_SIZE, 20.0)],
    ),
    r(
        "Morning Mist",
        Kind::Rain,
        &[Leaf, Pond],
        6.0,
        0,
        0.0,
        &[(c::RAIN, 10.0), (c::DROP_SIZE, -60.0), (c::WIND, 5.0)],
    ),
    r(
        "Steady Rain",
        Kind::Rain,
        &[Concrete, Leaf, Puddle],
        5.0,
        0,
        0.0,
        &[(c::RAIN, 50.0)],
    ),
    r(
        "Heavy Rain",
        Kind::Rain,
        &[Concrete, TinRoof, Puddle, Leaf],
        5.0,
        0,
        0.0,
        &[(c::RAIN, 80.0), (c::DROP_SIZE, 25.0)],
    ),
    r(
        "Cloudburst",
        Kind::Rain,
        &[Concrete, Puddle, Puddle, TinRoof, Leaf],
        4.0,
        0,
        0.0,
        &[(c::RAIN, 100.0), (c::DROP_SIZE, 50.0)],
    ),
    r(
        "Spring Shower",
        Kind::Rain,
        &[Leaf, Puddle],
        4.0,
        0,
        0.0,
        &[(c::RAIN, 30.0), (c::WIND, 8.0)],
    ),
    r(
        "Tuned Pond in C",
        Kind::Rain,
        &[Pond, Pond],
        3.0,
        0,
        0.0,
        &[
            (c::RAIN, 30.0),
            (c::BUBBLES, 100.0),
            (c::KEY_SNAP, 100.0),
            (c::ROOT, 0.0),
            (c::SCALE, 1.0),
        ],
    ),
    r(
        "Minor Key Puddles",
        Kind::Rain,
        &[Puddle, Puddle, Pond],
        3.0,
        0,
        0.0,
        &[
            (c::RAIN, 35.0),
            (c::BUBBLES, 90.0),
            (c::KEY_SNAP, 85.0),
            (c::ROOT, 9.0),
            (c::SCALE, 2.0),
        ],
    ),
    r(
        "Pentatonic Drops",
        Kind::Rain,
        &[Pond, Puddle],
        2.5,
        0,
        0.0,
        &[
            (c::RAIN, 28.0),
            (c::BUBBLES, 100.0),
            (c::KEY_SNAP, 100.0),
            (c::ROOT, 2.0),
            (c::SCALE, 3.0),
        ],
    ),
    r(
        "Roof and Gutter",
        Kind::Rain,
        &[TinRoof, Puddle, Concrete],
        4.0,
        0,
        0.0,
        &[(c::RAIN, 65.0)],
    ),
    r(
        "Rain on the Deck",
        Kind::Rain,
        &[WoodDeck, WoodDeck],
        2.0,
        0,
        0.0,
        &[(c::RAIN, 55.0)],
    ),
    r(
        "Sideways Rain",
        Kind::Rain,
        &[Window, Concrete, Leaf],
        4.0,
        0,
        0.0,
        &[
            (c::RAIN, 70.0),
            (c::WIND, 75.0),
            (c::GUST, 80.0),
            (c::DIRECTION, 90.0),
        ],
    ),
    // ── Thunder ───────────────────────────────────────────────────────────────
    r(
        "Distant Rumble",
        Kind::Thunder,
        &[],
        0.0,
        1,
        9.0,
        &[
            (c::RAIN, 0.0),
            (c::WIND, 0.0),
            (c::CRACKLE, 20.0),
            (c::RUMBLE, 90.0),
        ],
    ),
    r(
        "Close Crack",
        Kind::Thunder,
        &[],
        0.0,
        1,
        0.6,
        &[
            (c::RAIN, 0.0),
            (c::WIND, 0.0),
            (c::CRACKLE, 100.0),
            (c::STROKES, 1.0),
        ],
    ),
    r(
        "Rolling Thunder",
        Kind::Thunder,
        &[],
        0.0,
        1,
        4.0,
        &[
            (c::RAIN, 0.0),
            (c::WIND, 0.0),
            (c::RUMBLE, 100.0),
            (c::ECHO, 70.0),
        ],
    ),
    r(
        "Valley Echo",
        Kind::Thunder,
        &[],
        0.0,
        1,
        3.0,
        &[(c::RAIN, 0.0), (c::WIND, 0.0), (c::ECHO, 100.0)],
    ),
    r(
        "Overhead Strike",
        Kind::Thunder,
        &[],
        0.0,
        1,
        0.3,
        &[
            (c::RAIN, 0.0),
            (c::WIND, 0.0),
            (c::CRACKLE, 90.0),
            (c::RUMBLE, 80.0),
        ],
    ),
    r(
        "Far Horizon Storm",
        Kind::Thunder,
        &[],
        0.0,
        2,
        14.0,
        &[
            (c::RAIN, 0.0),
            (c::WIND, 0.0),
            (c::RUMBLE, 100.0),
            (c::CRACKLE, 10.0),
        ],
    ),
    r(
        "Double Stroke",
        Kind::Thunder,
        &[],
        0.0,
        1,
        2.0,
        &[(c::RAIN, 0.0), (c::WIND, 0.0), (c::STROKES, 2.0)],
    ),
    r(
        "Six Strokes",
        Kind::Thunder,
        &[],
        0.0,
        1,
        1.5,
        &[(c::RAIN, 0.0), (c::WIND, 0.0), (c::STROKES, 6.0)],
    ),
    r(
        "Dry Summer Thunder",
        Kind::Thunder,
        &[],
        0.0,
        1,
        3.0,
        &[
            (c::RAIN, 0.0),
            (c::WIND, 0.0),
            (c::HUMIDITY, 20.0),
            (c::TEMPERATURE, 32.0),
        ],
    ),
    r(
        "Cold Front Crack",
        Kind::Thunder,
        &[],
        0.0,
        1,
        1.2,
        &[
            (c::RAIN, 0.0),
            (c::WIND, 0.0),
            (c::TEMPERATURE, 2.0),
            (c::CRACKLE, 95.0),
        ],
    ),
    r(
        "Mountain Echoes",
        Kind::Thunder,
        &[],
        0.0,
        2,
        5.0,
        &[
            (c::RAIN, 0.0),
            (c::WIND, 0.0),
            (c::ECHO, 90.0),
            (c::RUMBLE, 90.0),
        ],
    ),
    r(
        "Thunder Bed",
        Kind::Thunder,
        &[],
        0.0,
        3,
        6.0,
        &[(c::RAIN, 0.0), (c::WIND, 0.0), (c::FLASH_RATE, 8.0)],
    ),
    r(
        "Heat Lightning Murmur",
        Kind::Thunder,
        &[],
        0.0,
        2,
        16.0,
        &[
            (c::RAIN, 0.0),
            (c::WIND, 0.0),
            (c::CRACKLE, 0.0),
            (c::FLASH_RATE, 4.0),
        ],
    ),
    r(
        "Branching Crackle",
        Kind::Thunder,
        &[],
        0.0,
        1,
        0.9,
        &[
            (c::RAIN, 0.0),
            (c::WIND, 0.0),
            (c::CRACKLE, 100.0),
            (c::RUMBLE, 30.0),
        ],
    ),
    r(
        "Deep Trunk Roll",
        Kind::Thunder,
        &[],
        0.0,
        1,
        2.5,
        &[
            (c::RAIN, 0.0),
            (c::WIND, 0.0),
            (c::CRACKLE, 15.0),
            (c::RUMBLE, 100.0),
        ],
    ),
    r(
        "Four Bolt Barrage",
        Kind::Thunder,
        &[],
        0.0,
        4,
        2.0,
        &[(c::RAIN, 0.0), (c::WIND, 0.0), (c::FLASH_RATE, 14.0)],
    ),
    r(
        "Approaching Front",
        Kind::Thunder,
        &[],
        0.0,
        2,
        8.0,
        &[
            (c::RAIN, 0.0),
            (c::WIND, 0.0),
            (c::STORM, 60.0),
            (c::STORM_CURVE, 1.0),
        ],
    ),
    r(
        "After the Strike",
        Kind::Thunder,
        &[],
        0.0,
        1,
        1.0,
        &[
            (c::RAIN, 0.0),
            (c::WIND, 0.0),
            (c::ECHO, 80.0),
            (c::STROKES, 3.0),
        ],
    ),
    // ── Full storms ───────────────────────────────────────────────────────────
    r(
        "Summer Storm",
        Kind::FullStorm,
        &[Leaf, Concrete, Puddle],
        5.0,
        2,
        3.0,
        &[(c::RAIN, 55.0), (c::STORM, 40.0), (c::FLASH_RATE, 4.0)],
    ),
    r(
        "Monsoon",
        Kind::FullStorm,
        &[TinRoof, Puddle, Puddle, Leaf],
        4.0,
        2,
        2.0,
        &[
            (c::RAIN, 95.0),
            (c::STORM, 60.0),
            (c::WIND, 40.0),
            (c::DROP_SIZE, 40.0),
        ],
    ),
    r(
        "Night Storm",
        Kind::FullStorm,
        &[Window, Concrete],
        3.0,
        1,
        4.0,
        &[(c::RAIN, 50.0), (c::STORM, 30.0), (c::FLASH_RATE, 3.0)],
    ),
    r(
        "Squall Line",
        Kind::FullStorm,
        &[Concrete, Leaf, Window],
        5.0,
        3,
        2.5,
        &[
            (c::RAIN, 70.0),
            (c::STORM, 55.0),
            (c::WIND, 65.0),
            (c::GUST, 85.0),
        ],
    ),
    r(
        "Coastal Gale",
        Kind::FullStorm,
        &[Concrete, Pond],
        6.0,
        1,
        6.0,
        &[
            (c::RAIN, 45.0),
            (c::WIND, 90.0),
            (c::GUST, 90.0),
            (c::WHISTLE, 70.0),
        ],
    ),
    r(
        "Mountain Storm",
        Kind::FullStorm,
        &[Leaf, Leaf, Pond],
        7.0,
        2,
        3.5,
        &[(c::RAIN, 60.0), (c::STORM, 45.0), (c::ECHO, 90.0)],
    ),
    r(
        "Storm Passing Over",
        Kind::FullStorm,
        &[TinRoof, Leaf],
        4.0,
        2,
        1.5,
        &[(c::RAIN, 65.0), (c::STORM, 70.0), (c::STORM_CURVE, 3.0)],
    ),
    r(
        "Rooftop Tempest",
        Kind::FullStorm,
        &[TinRoof, TinRoof, Puddle],
        3.0,
        2,
        1.8,
        &[(c::RAIN, 85.0), (c::STORM, 65.0), (c::WIND, 55.0)],
    ),
    r(
        "Garden Thunderstorm",
        Kind::FullStorm,
        &[Leaf, Leaf, Puddle, WoodDeck],
        5.0,
        1,
        2.8,
        &[(c::RAIN, 60.0), (c::STORM, 40.0)],
    ),
    r(
        "Window Storm",
        Kind::FullStorm,
        &[Window, Window],
        2.0,
        2,
        3.2,
        &[(c::RAIN, 60.0), (c::STORM, 45.0), (c::WIND, 35.0)],
    ),
    r(
        "Prairie Storm",
        Kind::FullStorm,
        &[Leaf, Concrete],
        9.0,
        3,
        7.0,
        &[
            (c::RAIN, 40.0),
            (c::STORM, 35.0),
            (c::WIND, 50.0),
            (c::WIDTH, 140.0),
        ],
    ),
    r(
        "Tropical Rainstorm",
        Kind::FullStorm,
        &[Leaf, Leaf, Pond, Puddle],
        5.0,
        1,
        2.2,
        &[
            (c::RAIN, 100.0),
            (c::STORM, 50.0),
            (c::TEMPERATURE, 30.0),
            (c::HUMIDITY, 95.0),
        ],
    ),
    r(
        "Winter Rain and Wind",
        Kind::FullStorm,
        &[Concrete, Window],
        4.0,
        1,
        7.0,
        &[
            (c::RAIN, 45.0),
            (c::WIND, 70.0),
            (c::TEMPERATURE, 3.0),
            (c::DROP_SIZE, -30.0),
        ],
    ),
    r(
        "Gusty Showers",
        Kind::FullStorm,
        &[Leaf, Umbrella],
        3.0,
        1,
        5.0,
        &[(c::RAIN, 40.0), (c::WIND, 60.0), (c::GUST, 100.0)],
    ),
    r(
        "Distant Storm Rain",
        Kind::FullStorm,
        &[Leaf, Puddle],
        6.0,
        2,
        11.0,
        &[(c::RAIN, 35.0), (c::STORM, 20.0), (c::FLASH_RATE, 2.0)],
    ),
    r(
        "Storm Builds",
        Kind::FullStorm,
        &[Concrete, Leaf, TinRoof],
        5.0,
        2,
        4.0,
        &[(c::RAIN, 20.0), (c::STORM, 0.0), (c::STORM_CURVE, 1.0)],
    ),
    r(
        "Hurricane Edge",
        Kind::FullStorm,
        &[Concrete, Window, TinRoof, Puddle],
        5.0,
        2,
        3.0,
        &[
            (c::RAIN, 90.0),
            (c::WIND, 100.0),
            (c::GUST, 100.0),
            (c::WHISTLE, 85.0),
            (c::STORM, 50.0),
        ],
    ),
    r(
        "Rain Before Thunder",
        Kind::FullStorm,
        &[Leaf, Puddle],
        4.0,
        1,
        5.0,
        &[(c::RAIN, 50.0), (c::STORM, 10.0)],
    ),
    r(
        "Supercell",
        Kind::FullStorm,
        &[TinRoof, Concrete, Puddle, Leaf, Window],
        5.0,
        4,
        1.6,
        &[
            (c::RAIN, 100.0),
            (c::STORM, 90.0),
            (c::WIND, 70.0),
            (c::FLASH_RATE, 10.0),
        ],
    ),
    r(
        "Storm in the Pines",
        Kind::FullStorm,
        &[Leaf, Leaf, Leaf, WoodDeck],
        7.0,
        2,
        3.0,
        &[
            (c::RAIN, 55.0),
            (c::STORM, 40.0),
            (c::WIND, 45.0),
            (c::WHISTLE, 40.0),
        ],
    ),
];

/// A recipe, written short.
#[allow(clippy::too_many_arguments)]
const fn r(
    name: &'static str,
    kind: Kind,
    surfaces: &'static [Surface],
    reach: f64,
    bolts: usize,
    km: f64,
    knobs: &'static [(usize, f64)],
) -> Recipe {
    Recipe {
        name,
        kind,
        surfaces,
        reach,
        bolts,
        km,
        knobs,
    }
}

/// `value` to the nearest `1/per` — a figure a map's text holds exactly, so a preset reads back as
/// it was written.
fn to(value: f64, per: f64) -> f64 {
    (value * per).round() / per
}

/// ⛔ **Every preset**, laid out: its zones in a ring, its bolts drawn from its own seed.
#[must_use]
pub fn all() -> Vec<Preset> {
    RECIPES
        .iter()
        .enumerate()
        .map(|(index, recipe)| lay_out(index, recipe))
        .collect()
}

/// ⛔ **The preset at `index`**, laid out alone — [`all`]'s, without the others.
#[must_use]
pub fn at(index: usize) -> Option<Preset> {
    RECIPES.get(index).map(|recipe| lay_out(index, recipe))
}

/// One recipe, laid out.
fn lay_out(index: usize, recipe: &Recipe) -> Preset {
    let mut draw =
        Shape::from_state(0x57_0B_u64 ^ (index as u64).wrapping_mul(0xA24B_AED4_963E_E407));
    let count = recipe.surfaces.len();
    let zones = recipe
        .surfaces
        .iter()
        .enumerate()
        .map(|(at, surface)| {
            #[allow(clippy::cast_precision_loss)]
            let angle =
                core::f64::consts::TAU * (at as f64 + 0.25 * draw.unit()) / count.max(1) as f64;
            let reach = recipe.reach * (0.6 + 0.6 * draw.unit());
            Zone {
                x: to(reach * angle.sin(), 100.0),
                y: to(reach * angle.cos(), 100.0),
                radius: to((0.8 + 2.2 * draw.unit()).min(recipe.reach.max(1.0)), 100.0),
                surface: *surface,
                gain_db: to(-3.0 * draw.unit(), 10.0),
            }
        })
        .collect();
    let bolts = (0..recipe.bolts)
        .map(|at| {
            #[allow(clippy::cast_precision_loss)]
            let bearing = core::f64::consts::TAU * (0.1 + 0.8 * draw.unit() + at as f64 * 0.23);
            #[allow(clippy::cast_precision_loss)]
            let far = recipe.km * 1_000.0 * (1.0 + 0.35 * at as f64);
            let mut points = Vec::new();
            let (mut x, mut y) = (far * bearing.sin(), far * bearing.cos());
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let steps = 4 + (draw.unit() * 3.0) as usize;
            for _ in 0..steps {
                points.push(Point {
                    x: x.round(),
                    y: y.round(),
                });
                x += 450.0 * (draw.unit() - 0.5);
                y += 450.0 * (draw.unit() - 0.5);
            }
            let seed = u32::try_from(index * 7 + at + 1).unwrap_or(1);
            Bolt {
                points,
                energy: to(0.8 + 0.4 * draw.unit(), 100.0),
                seed,
            }
        })
        .collect();
    Preset {
        name: recipe.name,
        kind: recipe.kind,
        controls: recipe.knobs.to_vec(),
        map: StormMap {
            version: VERSION,
            listener: Listener {
                x: 0.0,
                y: 0.0,
                height: 1.7,
            },
            zones,
            bolts,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_sixty_or_more_presets_of_all_three_kinds() {
        let presets = all();
        assert!(presets.len() >= 60, "{} presets", presets.len());
        for kind in [Kind::Rain, Kind::Thunder, Kind::FullStorm] {
            assert!(
                presets.iter().filter(|p| p.kind == kind).count() >= 15,
                "{kind:?}"
            );
        }
        let mut names: Vec<&str> = presets.iter().map(|p| p.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), presets.len(), "two presets share a name");
    }

    #[test]
    fn every_presets_map_is_one_the_device_reads_whole() {
        for preset in all() {
            let back = StormMap::read(&preset.map.encode());
            assert_eq!(back.as_ref(), Some(&preset.map), "{}", preset.name);
            // ⚠ A thunder preset has a bolt; a rain preset has a zone.
            match preset.kind {
                Kind::Thunder => assert!(!preset.map.bolts.is_empty(), "{}", preset.name),
                Kind::Rain => assert!(!preset.map.zones.is_empty(), "{}", preset.name),
                Kind::FullStorm => assert!(
                    !preset.map.zones.is_empty() && !preset.map.bolts.is_empty(),
                    "{}",
                    preset.name
                ),
            }
        }
    }

    #[test]
    fn the_presets_are_the_same_every_time() {
        assert_eq!(all(), all());
        let laid: Vec<Preset> = (0..RECIPES.len()).filter_map(at).collect();
        assert_eq!(
            laid,
            all(),
            "one preset laid alone is not the same as in the list"
        );
        assert_eq!(at(RECIPES.len()), None);
    }
}
