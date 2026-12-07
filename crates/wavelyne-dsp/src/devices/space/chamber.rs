//! ⛔⛔ **`Wavelyne Room`'s chambers — modelled, never captured** (TASK-643).
//!
//! ▶ **A chamber is a room, a loudspeaker and microphones, and all three are
//! placed here in metres.** The register's reference ships three studio echo
//! chambers as recordings of the real rooms; the rules take no impulse
//! response from anywhere (§ F-43), so these are rooms of ours built from what
//! the reference describes — a large half-tiled room with pillars that favours
//! the low mids, a small bright room glazed on every surface, a small dark one
//! of stone — and heard through a model:
//!
//! - **the early field** is the image-source method to the second order
//!   (a 1979 J. Acoust. Soc. Am. paper): every mirror image of the loudspeaker in the
//!   walls, floor and ceiling, each heard at each microphone after its own
//!   path, `1/r` quieter, the walls' reflection taken once per bounce, and
//!   the loudspeaker's directivity read along the mirrored direction — so
//!   turning it to face the wall turns the direct sound away and the wall's
//!   reflection towards the microphones;
//! - **the late field** is the crate's one network (`crate::fdn`), its decay
//!   the room's own by Sabine's formula in three bands — the tail of a
//!   12 × 7 × 4 m room of tile is longer than a stone one's, and darker or
//!   brighter as its surfaces say.
//!
//! ⛔ Nothing here is a recording: every number is a dimension, a position, an
//! absorption coefficient or a filter's corner (`no_device_carries_an_impulse_response`).

use crate::delay::DelayLine;
use crate::filter::{Band, Svf};

/// The speed of sound, in metres per second.
const SPEED_OF_SOUND: f64 = 343.0;

/// ⛔ How many images each microphone hears: the direct path, six first-order
/// and eighteen second-order reflections.
pub(super) const IMAGES: usize = 25;

/// The microphones: left, centre, right.
pub(super) const MICS: usize = 3;

/// One point in a room, in metres.
type Point = [f64; 3];

/// ⛔ **One chamber**: its size, its surfaces, and where everything stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ChamberShape {
    /// Length, width and height, in metres.
    pub(super) dims: Point,
    /// The surfaces' mean absorption: below 300 Hz, the middle, above 3 kHz.
    pub(super) absorption: [f64; 3],
    /// How much the room scatters rather than reflects — its pillars.
    pub(super) scatter: f64,
    /// Where the loudspeaker stands.
    pub(super) speaker: Point,
    /// The three microphone positions, each left, centre and right.
    pub(super) positions: [[Point; MICS]; 3],
    /// Whether the third position is behind a pillar.
    pub(super) pillar: bool,
}

/// ⛔ **The three chambers**, in the Chamber selector's order after `Your Room`.
pub(super) const CHAMBERS: [ChamberShape; 3] = [
    // Large and half-tiled, its pillars diffusing; the low mids carry.
    ChamberShape {
        dims: [12.0, 7.0, 4.0],
        absorption: [0.04, 0.05, 0.09],
        scatter: 0.35,
        speaker: [1.5, 3.5, 1.5],
        positions: [
            [[4.5, 2.3, 1.6], [4.5, 3.5, 1.6], [4.5, 4.7, 1.6]],
            [[11.0, 2.0, 1.8], [11.0, 3.5, 1.8], [11.0, 5.0, 1.8]],
            [[7.2, 1.6, 1.6], [8.0, 1.6, 1.6], [8.8, 1.6, 1.6]],
        ],
        pillar: true,
    },
    // Small, glazed on every surface: very bright.
    ChamberShape {
        dims: [4.0, 3.0, 2.8],
        absorption: [0.10, 0.035, 0.02],
        scatter: 0.05,
        speaker: [0.6, 1.5, 1.2],
        positions: [
            [[2.0, 1.0, 1.4], [2.0, 1.5, 1.4], [2.0, 2.0, 1.4]],
            [[3.5, 0.9, 1.5], [3.5, 1.5, 1.5], [3.5, 2.1, 1.5]],
            [[3.0, 0.4, 2.2], [3.4, 0.5, 2.2], [3.6, 0.8, 2.2]],
        ],
        pillar: false,
    },
    // Small, of stone: dark.
    ChamberShape {
        dims: [4.5, 3.5, 3.0],
        absorption: [0.03, 0.05, 0.12],
        scatter: 0.15,
        speaker: [0.7, 1.75, 1.3],
        positions: [
            [[2.2, 1.25, 1.5], [2.2, 1.75, 1.5], [2.2, 2.25, 1.5]],
            [[3.9, 1.05, 1.6], [3.9, 1.75, 1.6], [3.9, 2.45, 1.6]],
            [[3.4, 0.5, 2.4], [3.8, 0.6, 2.4], [4.1, 0.9, 2.4]],
        ],
        pillar: false,
    },
];

impl ChamberShape {
    /// Its volume, in cubic metres.
    pub(super) fn volume(&self) -> f64 {
        self.dims[0] * self.dims[1] * self.dims[2]
    }

    /// Its surface, in square metres.
    fn surface(&self) -> f64 {
        let [l, w, h] = self.dims;
        2.0 * (l * w + l * h + w * h)
    }

    /// ⛔ **Sabine's RT60 in one of the three bands**, in seconds:
    /// `0.161·V / (S·α + 4·m·V)`, the air's `m` counted in the top band.
    pub(super) fn sabine(&self, band: usize) -> f64 {
        let air = if band == 2 { 0.0025 } else { 0.0 };
        let volume = self.volume();
        0.161 * volume / (self.surface() * self.absorption[band.min(2)] + 4.0 * air * volume)
    }
}

/// One image as a microphone hears it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Tap {
    /// How late, in whole samples.
    delay: usize,
    /// How loud.
    gain: f64,
    /// How many bounces.
    order: usize,
}

/// ⛔ **What the model was designed for**: the chamber, the microphone
/// position, the loudspeaker facing the wall, the old monitor, the rate.
type Design = (usize, usize, bool, bool, u64);

/// ⛔ **The early field of a chamber**, designed from its geometry.
#[derive(Clone, Debug)]
pub(super) struct ChamberModel {
    /// Each microphone's images.
    taps: [[Tap; IMAGES]; MICS],
    /// Each microphone's surfaces, per bounce count: a low and a high shelf
    /// for one bounce, and the same for two.
    surfaces: [[Svf; 4]; MICS],
    /// The occluded direct path behind a pillar, per microphone.
    occlusion: [Svf; MICS],
    /// Whether the direct path is occluded.
    occluded: bool,
    /// What it was designed for.
    designed: Option<Design>,
    /// The loudspeaker's line: what it plays, every image read from it.
    line: DelayLine,
}

impl ChamberModel {
    /// A model at `sample_rate`. Allocates its line.
    pub(super) fn new(sample_rate: f64) -> Self {
        // ⚠ The furthest second-order image in the largest chamber, and room.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = (0.2 * sample_rate) as usize + 16;
        Self {
            taps: [[Tap::default(); IMAGES]; MICS],
            surfaces: [[Svf::default(); 4]; MICS],
            occlusion: [Svf::default(); MICS],
            occluded: false,
            designed: None,
            line: DelayLine::new(samples),
        }
    }

    /// Empty.
    pub(super) fn reset(&mut self) {
        self.line.reset();
        for filter in self
            .surfaces
            .iter_mut()
            .flatten()
            .chain(self.occlusion.iter_mut())
        {
            filter.reset();
        }
    }

    /// ⛔ **The images, designed** — only when something moved.
    pub(super) fn design(
        &mut self,
        chamber: usize,
        position: usize,
        at_wall: bool,
        old_monitor: bool,
        sample_rate: f64,
    ) {
        let key = (
            chamber,
            position,
            at_wall,
            old_monitor,
            sample_rate.to_bits(),
        );
        if self.designed == Some(key) {
            return;
        }
        self.designed = Some(key);
        let shape = CHAMBERS[chamber.min(CHAMBERS.len() - 1)];
        let mics = shape.positions[position.min(2)];
        // ⛔ The loudspeaker's axis: at the microphones, or turned to the wall
        // behind it.
        let centre = mics[1];
        let mut axis = [
            centre[0] - shape.speaker[0],
            centre[1] - shape.speaker[1],
            centre[2] - shape.speaker[2],
        ];
        if at_wall {
            axis = [-axis[0], -axis[1], -axis[2]];
        }
        let axis = normalised(axis);
        let reflect = |alpha: f64| (1.0 - alpha).max(0.0).sqrt();
        let mid = reflect(shape.absorption[1]) * (1.0 - shape.scatter).sqrt();
        for (mic, taps) in mics.iter().zip(self.taps.iter_mut()) {
            let mut count = 0;
            for nx in -1_i32..=1 {
                for px in 0..2_i32 {
                    for ny in -1_i32..=1 {
                        for py in 0..2_i32 {
                            for nz in -1_i32..=1 {
                                for pz in 0..2_i32 {
                                    let bounces = [
                                        (2 * nx - px).unsigned_abs(),
                                        (2 * ny - py).unsigned_abs(),
                                        (2 * nz - pz).unsigned_abs(),
                                    ];
                                    let order = (bounces[0] + bounces[1] + bounces[2]) as usize;
                                    if order > 2 || count >= IMAGES {
                                        continue;
                                    }
                                    let image = [
                                        image_coordinate(shape.speaker[0], shape.dims[0], nx, px),
                                        image_coordinate(shape.speaker[1], shape.dims[1], ny, py),
                                        image_coordinate(shape.speaker[2], shape.dims[2], nz, pz),
                                    ];
                                    let path =
                                        [mic[0] - image[0], mic[1] - image[1], mic[2] - image[2]];
                                    let distance = length(path).max(0.3);
                                    // ⛔ The mirrored axis: an odd number of
                                    // bounces on an axis flips it there.
                                    let mirrored = [
                                        if bounces[0] % 2 == 1 {
                                            -axis[0]
                                        } else {
                                            axis[0]
                                        },
                                        if bounces[1] % 2 == 1 {
                                            -axis[1]
                                        } else {
                                            axis[1]
                                        },
                                        if bounces[2] % 2 == 1 {
                                            -axis[2]
                                        } else {
                                            axis[2]
                                        },
                                    ];
                                    let cosine = dot(mirrored, normalised(path));
                                    let cardioid = 0.5f64.mul_add(cosine, 0.5);
                                    let directivity = if old_monitor {
                                        0.15f64.max(cardioid.powf(1.5))
                                    } else {
                                        0.15f64.max(cardioid)
                                    };
                                    #[allow(
                                        clippy::cast_possible_wrap,
                                        clippy::cast_possible_truncation
                                    )]
                                    let walls = mid.powi(order as i32);
                                    #[allow(
                                        clippy::cast_possible_truncation,
                                        clippy::cast_sign_loss
                                    )]
                                    let delay =
                                        (distance / SPEED_OF_SOUND * sample_rate).round() as usize;
                                    taps[count] = Tap {
                                        delay: delay.max(1),
                                        gain: directivity * walls / distance,
                                        order,
                                    };
                                    count += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        // ⛔ The surfaces' colour, per bounce: each bounce takes the low and
        // the high band by their own reflection against the middle's.
        let low = 20.0 * (reflect(shape.absorption[0]) / reflect(shape.absorption[1])).log10();
        let high = 20.0 * (reflect(shape.absorption[2]) / reflect(shape.absorption[1])).log10();
        for filters in &mut self.surfaces {
            for (bounce, pair) in filters.chunks_mut(2).enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let times = (bounce + 1) as f64;
                pair[0].set(Band::low_shelf(300.0, 0.7, low * times), sample_rate);
                pair[1].set(Band::high_shelf(3_000.0, 0.7, high * times), sample_rate);
            }
        }
        self.occluded = shape.pillar && position == 2;
        if self.occluded {
            for filter in &mut self.occlusion {
                filter.set(Band::high_shelf(1_500.0, 0.7, -10.0), sample_rate);
            }
        }
    }

    /// ⛔ **One sample of what the loudspeaker plays, and the three
    /// microphones' early fields** — left, centre, right.
    pub(super) fn process(&mut self, speaker: f64) -> [f64; MICS] {
        self.line.write(speaker);
        let mut out = [0.0_f64; MICS];
        for (mic, slot) in out.iter_mut().enumerate() {
            let mut orders = [0.0_f64; 3];
            for tap in &self.taps[mic] {
                orders[tap.order.min(2)] = self
                    .line
                    .read_integer(tap.delay)
                    .mul_add(tap.gain, orders[tap.order.min(2)]);
            }
            let mut direct = orders[0];
            if self.occluded {
                // ⛔ Behind a pillar: the direct path a quarter as loud, its
                // top shadowed.
                direct = self.occlusion[mic].process(direct * 0.25);
            }
            let [low_once, high_once, low_twice, high_twice] = &mut self.surfaces[mic];
            let once = high_once.process(low_once.process(orders[1]));
            let twice = high_twice.process(low_twice.process(orders[2]));
            *slot = direct + once + twice;
        }
        out
    }

    /// The first arrival at the centre microphone, in samples — the direct path.
    #[cfg(test)]
    pub(super) fn direct_delay(&self) -> usize {
        self.taps[1]
            .iter()
            .filter(|tap| tap.order == 0)
            .map(|tap| tap.delay)
            .min()
            .unwrap_or(0)
    }
}

/// One image's coordinate along an axis of length `size`: `n` room-lengths
/// over, mirrored when `p` is one.
fn image_coordinate(source: f64, size: f64, n: i32, p: i32) -> f64 {
    let mirrored = if p == 1 { -source } else { source };
    2.0f64.mul_add(f64::from(n) * size, mirrored)
}

/// A vector's length.
fn length(vector: Point) -> f64 {
    dot(vector, vector).sqrt()
}

/// Two vectors' dot product.
fn dot(a: Point, b: Point) -> f64 {
    a[0].mul_add(b[0], a[1].mul_add(b[1], a[2] * b[2]))
}

/// A vector of length one, or the x axis for nothing.
fn normalised(vector: Point) -> Point {
    let size = length(vector);
    if size < 1e-12 {
        [1.0, 0.0, 0.0]
    } else {
        [vector[0] / size, vector[1] / size, vector[2] / size]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_image_is_counted_once_and_the_orders_are_the_box() {
        // ⛔ Twenty-five images to the second order, as a box has: one direct,
        // six off the six surfaces, eighteen off two.
        let mut model = ChamberModel::new(48_000.0);
        model.design(0, 0, false, false, 48_000.0);
        for mic in 0..MICS {
            let mut counts = [0; 3];
            for tap in &model.taps[mic] {
                counts[tap.order] += 1;
            }
            assert_eq!(counts, [1, 6, 18], "microphone {mic}");
        }
    }

    #[test]
    fn the_direct_path_is_the_geometry() {
        // ⛔ The Vault spec's first-reflection check, on the direct path: the
        // centre microphone hears the loudspeaker after its distance over the
        // speed of sound, to within a tenth of a millisecond.
        for (chamber, shape) in CHAMBERS.iter().enumerate() {
            let mut model = ChamberModel::new(48_000.0);
            model.design(chamber, 0, false, true, 48_000.0);
            let mic = shape.positions[0][1];
            let path = [
                mic[0] - shape.speaker[0],
                mic[1] - shape.speaker[1],
                mic[2] - shape.speaker[2],
            ];
            let expected = length(path) / SPEED_OF_SOUND;
            #[allow(clippy::cast_precision_loss)]
            let heard = model.direct_delay() as f64 / 48_000.0;
            assert!(
                (heard - expected).abs() < 1e-4,
                "{chamber}: {heard} against {expected}"
            );
        }
    }

    #[test]
    fn the_large_room_rings_longest_the_bright_one_brightest_the_stone_one_darkest() {
        let [large, bright, dark] = CHAMBERS;
        assert!(large.sabine(1) > bright.sabine(1) && large.sabine(1) > dark.sabine(1));
        assert!(
            bright.sabine(2) > bright.sabine(1),
            "the glazed room's top dies first"
        );
        assert!(
            dark.sabine(2) < dark.sabine(1) * 0.6,
            "the stone room is not dark"
        );
        assert!(
            large.sabine(0) > large.sabine(2),
            "the tiled room does not favour its lows"
        );
    }

    #[test]
    fn turning_the_speaker_to_the_wall_turns_the_direct_sound_away() {
        let direct_gain = |at_wall: bool| -> f64 {
            let mut model = ChamberModel::new(48_000.0);
            model.design(0, 0, at_wall, false, 48_000.0);
            model.taps[1]
                .iter()
                .find(|tap| tap.order == 0)
                .map_or(0.0, |tap| tap.gain)
        };
        assert!(direct_gain(true) < direct_gain(false) * 0.3);
    }
}
