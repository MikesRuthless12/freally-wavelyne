//! ⛔⛔ **THE STORM MAP — THE LISTENER, EIGHT ZONES AND FOUR BOLTS** — TASK-467 (PRD FR-143).
//!
//! The one space rain, wind, flash and thunder share, so they agree: a top-down plan holding the
//! listener, up to eight rain zones (each over a surface) and up to four lightning bolts. It is
//! Wavelyne Storm's own data — what its controls cannot hold — kept in the project beside its
//! controls (`StockDevice::load_state`), drawn and edited on its face.
//!
//! - **Zones** are near: metres around the listener, where the drops land.
//! - **Bolts** are far: a drawn path in metres (kilometres away), from the cloud base at its first
//!   point to the ground at its last. Its branches and its tortuosity are drawn from the bolt's own
//!   seed, so the same drawing is the same thunder every time (FR-010).
//!
//! ⛔ **Untrusted**: a map arrives from a `.wavelyne` file or a room peer, so [`StormMap::read`]
//! refuses one it cannot hold whole — too many zones or bolts, a bolt of fewer than two points, a
//! number that is not finite — rather than taking part of it; and brings every position into its
//! range.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The most rain zones a map holds.
pub const MAX_ZONES: usize = 8;
/// The most lightning bolts.
pub const MAX_BOLTS: usize = 4;
/// The most points a drawn bolt has.
pub const MAX_BOLT_POINTS: usize = 24;
/// How far from the listener a zone or the listener may be, metres.
pub const NEAR_REACH_M: f64 = 60.0;
/// How far a bolt's point may be, metres.
pub const FAR_REACH_M: f64 = 20_000.0;
/// The cloud base a bolt starts from, metres.
pub const CLOUD_BASE_M: f64 = 2_500.0;
/// The format this file writes.
pub const VERSION: u32 = 1;

/// ⛔ **What a zone's drops land on** — the eight surfaces, each its own impact model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "StormSurface")]
#[serde(rename_all = "camelCase")]
pub enum Surface {
    /// Leaves: a soft tap, two low modes and a rustle.
    Leaf,
    /// A tin roof: a plate of inharmonic modes.
    TinRoof,
    /// A puddle: a splash, and bubbles.
    Puddle,
    /// A window: high glass modes and a click.
    Window,
    /// An umbrella: a stretched membrane.
    Umbrella,
    /// A wooden deck: a few low, short modes.
    WoodDeck,
    /// Concrete: a dry click.
    Concrete,
    /// A pond: deep water, bubbles above all.
    Pond,
}

impl Surface {
    /// All eight, in the order the face offers them.
    pub const ALL: [Self; 8] = [
        Self::Leaf,
        Self::TinRoof,
        Self::Puddle,
        Self::Window,
        Self::Umbrella,
        Self::WoodDeck,
        Self::Concrete,
        Self::Pond,
    ];

    /// Its place in [`Self::ALL`].
    #[must_use]
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    /// ⛔ Whether a drop landing on it can trap a bubble: water.
    #[must_use]
    pub const fn is_water(self) -> bool {
        matches!(self, Self::Puddle | Self::Pond)
    }
}

/// ⛔ **Where the storm is heard from.**
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "StormListener")]
#[serde(rename_all = "camelCase")]
pub struct Listener {
    /// East of the map's centre, metres.
    pub x: f64,
    /// North, metres.
    pub y: f64,
    /// Above the ground, metres.
    pub height: f64,
}

/// ⛔ **A rain zone**: a circle of ground the drops land on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "StormZone")]
#[serde(rename_all = "camelCase")]
pub struct Zone {
    /// Its centre, east, metres.
    pub x: f64,
    /// Its centre, north, metres.
    pub y: f64,
    /// Its radius, metres (0.3–8).
    pub radius: f64,
    /// What it is.
    pub surface: Surface,
    /// Its own level, dB (−24–+6).
    pub gain_db: f64,
}

/// One point of a drawn bolt, metres.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "StormPoint")]
#[serde(rename_all = "camelCase")]
pub struct Point {
    /// East, metres.
    pub x: f64,
    /// North, metres.
    pub y: f64,
}

/// ⛔ **A lightning bolt**: the path drawn on the map, how hard it strikes and the seed its
/// branches and kinks are drawn from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "StormBolt")]
#[serde(rename_all = "camelCase")]
pub struct Bolt {
    /// From the cloud base to the ground: two points or more.
    pub points: Vec<Point>,
    /// Its energy, `0.1 ..= 2.0`.
    pub energy: f64,
    /// The seed its branches and tortuosity come from.
    pub seed: u32,
}

/// ⛔⛔ **THE MAP** — what the face draws and the device plays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "StormMap")]
#[serde(rename_all = "camelCase")]
pub struct StormMap {
    /// The format: [`VERSION`].
    pub version: u32,
    /// Where it is heard from.
    pub listener: Listener,
    /// Up to [`MAX_ZONES`].
    pub zones: Vec<Zone>,
    /// Up to [`MAX_BOLTS`].
    pub bolts: Vec<Bolt>,
}

impl Default for StormMap {
    /// ⛔ **The map a new Storm opens on**: a tin roof, leaves and a puddle around the listener,
    /// and one crooked bolt three kilometres off to the north-east.
    fn default() -> Self {
        Self {
            version: VERSION,
            listener: Listener {
                x: 0.0,
                y: 0.0,
                height: 1.7,
            },
            zones: vec![
                Zone {
                    x: -4.0,
                    y: 3.0,
                    radius: 2.0,
                    surface: Surface::TinRoof,
                    gain_db: -3.0,
                },
                Zone {
                    x: 5.0,
                    y: 4.0,
                    radius: 3.0,
                    surface: Surface::Leaf,
                    gain_db: 0.0,
                },
                Zone {
                    x: 1.0,
                    y: -3.0,
                    radius: 1.5,
                    surface: Surface::Puddle,
                    gain_db: 0.0,
                },
            ],
            bolts: vec![Bolt {
                points: vec![
                    Point {
                        x: 1_900.0,
                        y: 2_900.0,
                    },
                    Point {
                        x: 2_250.0,
                        y: 2_500.0,
                    },
                    Point {
                        x: 2_050.0,
                        y: 2_150.0,
                    },
                    Point {
                        x: 2_400.0,
                        y: 1_750.0,
                    },
                ],
                energy: 1.0,
                seed: 11,
            }],
        }
    }
}

impl StormMap {
    /// ⛔⛔ **A map from its bytes, whole or not at all.** Empty bytes are the default map (a
    /// device with no data of its own). ⚠ Everything is brought into its range.
    #[must_use]
    pub fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.is_empty() {
            return Some(Self::default());
        }
        let map: Self = serde_json::from_slice(bytes).ok()?;
        map.checked()
    }

    /// ⛔ **This map, refused or brought into range** — the same rule [`Self::read`] applies, for
    /// a map that arrived as a value (the face's command).
    #[must_use]
    pub fn checked(mut self) -> Option<Self> {
        if self.version != VERSION || self.zones.len() > MAX_ZONES || self.bolts.len() > MAX_BOLTS {
            return None;
        }
        let near = |v: f64| v.is_finite().then(|| v.clamp(-NEAR_REACH_M, NEAR_REACH_M));
        let far = |v: f64| v.is_finite().then(|| v.clamp(-FAR_REACH_M, FAR_REACH_M));
        self.listener.x = near(self.listener.x)?;
        self.listener.y = near(self.listener.y)?;
        self.listener.height = self
            .listener
            .height
            .is_finite()
            .then(|| self.listener.height.clamp(0.0, 30.0))?;
        for zone in &mut self.zones {
            zone.x = near(zone.x)?;
            zone.y = near(zone.y)?;
            zone.radius = zone
                .radius
                .is_finite()
                .then(|| zone.radius.clamp(0.3, 8.0))?;
            zone.gain_db = zone
                .gain_db
                .is_finite()
                .then(|| zone.gain_db.clamp(-24.0, 6.0))?;
        }
        for bolt in &mut self.bolts {
            if bolt.points.len() < 2 || bolt.points.len() > MAX_BOLT_POINTS {
                return None;
            }
            for point in &mut bolt.points {
                point.x = far(point.x)?;
                point.y = far(point.y)?;
            }
            bolt.energy = bolt
                .energy
                .is_finite()
                .then(|| bolt.energy.clamp(0.1, 2.0))?;
        }
        Some(self)
    }

    /// ⛔ **Its bytes**, as the project keeps them.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
}

/// ⛔ **One stretch of a bolt's channel**, in three dimensions, metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Segment {
    /// Its middle, east.
    pub x: f64,
    /// Its middle, north.
    pub y: f64,
    /// Its middle, above the ground.
    pub z: f64,
    /// How long it is.
    pub length: f64,
    /// 0 for the trunk (rumble), 1 or more for a branch (crackle).
    pub order: u8,
}

/// ⛔ **A bolt's channel as paths**: the trunk first (order 0), then its branches — before any
/// segmenting, so every quality tier cuts the same channel. Each point is `(x, y, z)`, metres.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    /// From its start, downwards.
    pub points: Vec<[f64; 3]>,
    /// 0 for the trunk.
    pub order: u8,
}

/// A small deterministic generator for the channel's shape, and the presets' maps
/// (`SplitMix64`).
#[derive(Clone, Copy, Debug)]
pub(super) struct Shape(u64);

impl Shape {
    fn new(seed: u32, salt: u64) -> Self {
        Self::from_state(u64::from(seed) ^ salt ^ 0x5DEE_CE66_D1CE_4E5B)
    }

    /// From its raw state.
    pub(super) const fn from_state(state: u64) -> Self {
        Self(state)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[allow(clippy::cast_precision_loss)]
    pub(super) fn unit(&mut self) -> f64 {
        ((self.next() >> 11) as f64) * (1.0 / 9_007_199_254_740_992.0)
    }

    fn bipolar(&mut self) -> f64 {
        self.unit().mul_add(2.0, -1.0)
    }
}

/// ⛔⛔ **A BOLT'S CHANNEL — ITS TRUNK AND ITS BRANCHES** (FR-010): deterministic from the drawn
/// points and the bolt's seed.
///
/// ▶ The trunk is the drawn path, its height falling from the cloud base at the first point to
/// the ground at the last in proportion to the distance drawn. A branch leaves a trunk vertex
/// (or a point between two) with a chance drawn from the seed, heads off at 20–55° from the
/// trunk's way, falls more steeply, and runs 250–900 m; a branch may fork once more (order 2).
#[must_use]
pub fn channel(bolt: &Bolt) -> Vec<Path> {
    let mut paths = Vec::new();
    if bolt.points.len() < 2 {
        return paths;
    }
    let mut drawn = 0.0;
    let mut lengths = vec![0.0];
    for pair in bolt.points.windows(2) {
        drawn += (pair[1].x - pair[0].x).hypot(pair[1].y - pair[0].y);
        lengths.push(drawn);
    }
    let total = drawn.max(1.0);
    let trunk: Vec<[f64; 3]> = bolt
        .points
        .iter()
        .zip(&lengths)
        .map(|(point, along)| [point.x, point.y, CLOUD_BASE_M * (1.0 - along / total)])
        .collect();
    let mut shape = Shape::new(bolt.seed, 0xB01D);
    // ⚠ Candidate branch roots: every trunk vertex but the last, and the middle of each stretch.
    let mut roots: Vec<([f64; 3], [f64; 3])> = Vec::new();
    for pair in trunk.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let mid = [
            (a[0] + b[0]) / 2.0,
            (a[1] + b[1]) / 2.0,
            (a[2] + b[2]) / 2.0,
        ];
        roots.push((a, b));
        roots.push((mid, b));
    }
    paths.push(Path {
        points: trunk,
        order: 0,
    });
    for (root, toward) in roots {
        if shape.unit() > 0.55 || root[2] < 200.0 {
            continue;
        }
        let branch = branch_from(root, toward, 1, &mut shape);
        // ⚠ A fork of the branch, now and then.
        if shape.unit() < 0.35 && branch.len() >= 2 {
            let at = branch[branch.len() / 2];
            let next = branch[branch.len() / 2 + 1];
            let fork = branch_from(at, next, 2, &mut shape);
            paths.push(Path {
                points: branch,
                order: 1,
            });
            paths.push(Path {
                points: fork,
                order: 2,
            });
        } else {
            paths.push(Path {
                points: branch,
                order: 1,
            });
        }
    }
    paths
}

/// One branch from `root`, heading off from the way to `toward`.
fn branch_from(root: [f64; 3], toward: [f64; 3], order: u8, shape: &mut Shape) -> Vec<[f64; 3]> {
    let heading = (toward[1] - root[1]).atan2(toward[0] - root[0]);
    let side = if shape.unit() < 0.5 { -1.0 } else { 1.0 };
    let turn = side * (20.0 + 35.0 * shape.unit()).to_radians();
    let length = 250.0 + 650.0 * shape.unit() / f64::from(order);
    let fall = length * (0.6 + 0.6 * shape.unit());
    let steps = 3;
    let mut points = vec![root];
    for step in 1..=steps {
        let t = f64::from(step) / f64::from(steps);
        let wander = 0.25 * shape.bipolar();
        let angle = heading + turn + wander;
        let previous = points[points.len() - 1];
        let reach = length / f64::from(steps);
        points.push([
            previous[0] + reach * angle.cos(),
            previous[1] + reach * angle.sin(),
            (root[2] - fall * t).max(0.0),
        ]);
    }
    points
}

/// ⛔⛔ **A CHANNEL CUT INTO SEGMENTS OF ABOUT `step` METRES**, kinked by the bolt's seed — what a
/// strike's bursts are emitted from. ⚠ At most `cap` segments: past it, the step grows until the
/// channel fits, so a long bolt at a fine tier is coarser rather than cut short.
#[must_use]
pub fn segments(paths: &[Path], seed: u32, step: f64, cap: usize) -> Vec<Segment> {
    let mut length = 0.0;
    let mut stretches = 0_usize;
    for path in paths {
        for pair in path.points.windows(2) {
            length += distance3(pair[0], pair[1]);
            stretches += 1;
        }
    }
    // ⚠ Each stretch rounds its pieces up, so the step leaves one piece of room per stretch.
    #[allow(clippy::cast_precision_loss)]
    let fits = length / cap.saturating_sub(stretches).max(1) as f64;
    let step = step.max(fits).max(1.0);
    let mut shape = Shape::new(seed, 0x5E6);
    let mut out = Vec::new();
    for path in paths {
        for pair in path.points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let stretch = distance3(a, b);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let pieces = ((stretch / step).ceil() as usize).max(1);
            let mut previous = a;
            for piece in 1..=pieces {
                #[allow(clippy::cast_precision_loss)]
                let t = piece as f64 / pieces as f64;
                let mut next = [
                    a[0] + (b[0] - a[0]) * t,
                    a[1] + (b[1] - a[1]) * t,
                    a[2] + (b[2] - a[2]) * t,
                ];
                // ⚠ Tortuosity: every inner point kinked across the way, by up to a third of a
                // step; the ends stay where the path is.
                if piece < pieces {
                    let kink = step / 3.0;
                    next[0] += kink * shape.bipolar();
                    next[1] += kink * shape.bipolar();
                    next[2] = (next[2] + 0.5 * kink * shape.bipolar()).max(0.0);
                }
                if out.len() < cap {
                    out.push(Segment {
                        x: (previous[0] + next[0]) / 2.0,
                        y: (previous[1] + next[1]) / 2.0,
                        z: (previous[2] + next[2]) / 2.0,
                        length: distance3(previous, next),
                        order: path.order,
                    });
                }
                previous = next;
            }
        }
    }
    out
}

/// The distance between two points, metres.
fn distance3(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_round_trips_through_its_bytes() {
        let map = StormMap::default();
        let back = StormMap::read(&map.encode());
        assert_eq!(back, Some(map));
        assert_eq!(StormMap::read(&[]), Some(StormMap::default()));
    }

    #[test]
    fn a_map_it_cannot_hold_whole_is_refused() {
        let mut nine = StormMap::default();
        nine.zones = vec![nine.zones[0]; MAX_ZONES + 1];
        assert!(StormMap::read(&nine.encode()).is_none(), "nine zones");
        let mut five = StormMap::default();
        five.bolts = vec![five.bolts[0].clone(); MAX_BOLTS + 1];
        assert!(StormMap::read(&five.encode()).is_none(), "five bolts");
        let mut dot = StormMap::default();
        dot.bolts[0].points.truncate(1);
        assert!(
            StormMap::read(&dot.encode()).is_none(),
            "a bolt of one point"
        );
        assert!(StormMap::read(b"{not json").is_none());
        let later = StormMap {
            version: 2,
            ..StormMap::default()
        };
        assert!(StormMap::read(&later.encode()).is_none(), "a later format");
    }

    #[test]
    fn a_map_far_out_of_range_is_brought_back_into_it() {
        let mut wild = StormMap::default();
        wild.listener.x = 9_999.0;
        wild.zones[0].radius = 100.0;
        wild.bolts[0].points[0].x = 1e9;
        wild.bolts[0].energy = 50.0;
        let held = StormMap::read(&wild.encode()).expect("held");
        assert_eq!(held.listener.x, NEAR_REACH_M);
        assert_eq!(held.zones[0].radius, 8.0);
        assert_eq!(held.bolts[0].points[0].x, FAR_REACH_M);
        assert_eq!(held.bolts[0].energy, 2.0);
    }

    #[test]
    fn a_bolts_channel_is_the_same_from_the_same_drawing_and_seed() {
        // ⛔ FR-010: deterministic from geometry and seed; another seed, another channel.
        let bolt = StormMap::default().bolts[0].clone();
        let one = channel(&bolt);
        assert_eq!(one, channel(&bolt));
        assert!(one.len() >= 2, "the default bolt has a branch");
        assert_eq!(one[0].order, 0);
        let mut other = bolt.clone();
        other.seed += 1;
        assert_ne!(channel(&other), one);
        // ⚠ The trunk falls from the cloud base to the ground.
        let trunk = &one[0].points;
        assert_eq!(trunk.first().map(|p| p[2]), Some(CLOUD_BASE_M));
        assert_eq!(trunk.last().map(|p| p[2]), Some(0.0));
        let cut = segments(&one, bolt.seed, 30.0, 4_096);
        assert_eq!(cut, segments(&one, bolt.seed, 30.0, 4_096));
        assert!(cut.iter().any(|s| s.order == 0) && cut.iter().any(|s| s.order >= 1));
    }

    #[test]
    fn a_long_channel_at_a_fine_step_is_coarsened_to_fit() {
        let bolt = StormMap::default().bolts[0].clone();
        let paths = channel(&bolt);
        let cut = segments(&paths, bolt.seed, 1.0, 64);
        assert!(cut.len() <= 64);
        assert!(cut.len() > 40, "{} segments", cut.len());
    }
}
