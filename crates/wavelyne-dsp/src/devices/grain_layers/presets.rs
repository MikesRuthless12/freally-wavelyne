//! ⛔⛔ **THE TWELVE FACTORY PRESETS, AND THE LAYERS THEY ARE BUILT FROM** — TASK-466 (Freally
//! Stratum's plan, FR-023: *"shipped factory presets use only"* material synthesized in code).
//!
//! ▶ **No sample is taken from anywhere.** Every layer a preset stacks is rendered here, from
//! a written recipe and a fixed seed — an additive drone, a pulse through vowel formants, an
//! inharmonic bar, a plucked string, filtered noise — at 48 kHz, so a preset sounds the same on
//! every machine and at every session rate (the read head reconciles the rates).
//!
//! ⚠ **A preset is controls and a name.** Its controls are a list over the defaults; its layers
//! are the device's own data (`{"factory":"<id>"}`), so a project carries a preset in a few
//! bytes and reopens on any profile with it whole. A layer of the producer's own on a slot is
//! heard instead of that slot's factory layer.
//!
//! ⛔ Rendered off the audio thread (`load_state`), once a process per preset: held by `Weak`,
//! so a preset no device plays any more is freed.

use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use super::controls::{self as c, layer};
use super::grain::LayerData;
use super::pcg::Pcg32;
use crate::sample::SampleData;

/// The rate every factory layer is rendered at.
pub const RATE: f64 = 48_000.0;
/// How long each one is, in seconds.
const SECONDS: f64 = 4.0;

/// ⛔ **What a factory layer is made of.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Recipe {
    /// Detuned saw-like partials, slowly beating.
    Drone {
        /// The fundamental, Hz.
        freq: f64,
    },
    /// A sine with its octave, breathing slowly.
    Sub {
        /// The fundamental, Hz.
        freq: f64,
    },
    /// A pulse train through three vowel formants.
    Choir {
        /// The fundamental, Hz.
        freq: f64,
        /// Which vowel: 0 a, 1 e, 2 i, 3 o, 4 u.
        vowel: usize,
    },
    /// High partials shimmering against each other.
    Glass {
        /// The lowest, Hz.
        freq: f64,
    },
    /// Struck inharmonic partials, ringing out.
    Bell {
        /// The strike, Hz.
        freq: f64,
    },
    /// A free bar's partials (1, 2.756, 5.404, 8.933), struck again and again.
    Rods {
        /// The first, Hz.
        freq: f64,
    },
    /// A plucked string (a delay loop with a filter in it), plucked four times.
    Pluck {
        /// The string, Hz.
        freq: f64,
    },
    /// Drops: short pitched blips at random.
    Rain,
    /// Sparse clicks.
    Crackle,
    /// Noise through a one-pole low-pass at `cutoff`.
    Noise {
        /// Where it rolls off, Hz.
        cutoff: f64,
    },
    /// Noise through a slowly swept band.
    Wind,
    /// Noise through a band, breathing.
    Breath,
}

/// ⛔ **One factory preset.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    /// ⛔ Stable for ever: a project stores it.
    pub id: &'static str,
    /// What the menu calls it.
    pub name: &'static str,
    /// Its layers, top to bottom.
    pub layers: &'static [Recipe],
    /// Its controls, as `(index, value)` over the defaults.
    pub controls: &'static [(usize, f64)],
}

/// ⛔ **The twelve.**
pub const PRESETS: [Preset; 12] = [
    Preset {
        id: "basalt-drone",
        name: "Basalt Drone",
        layers: &[
            Recipe::Sub { freq: 55.0 },
            Recipe::Drone { freq: 110.0 },
            Recipe::Drone { freq: 165.0 },
            Recipe::Noise { cutoff: 600.0 },
        ],
        controls: &[
            (c::DRILL, 20.0),
            (c::KERNEL_WIDTH, 25.0),
            (c::EROSION, 30.0),
            (c::EROSION_TIME, 90.0),
            (c::ATTACK, 400.0),
            (c::RELEASE, 2_500.0),
            (layer(0, c::L_SIZE), 300.0),
            (layer(1, c::L_SIZE), 220.0),
            (layer(3, c::L_LEVEL), -12.0),
        ],
    },
    Preset {
        id: "sandstone-choir",
        name: "Sandstone Choir",
        layers: &[
            Recipe::Choir {
                freq: 220.0,
                vowel: 0,
            },
            Recipe::Choir {
                freq: 220.0,
                vowel: 3,
            },
            Recipe::Choir {
                freq: 330.0,
                vowel: 1,
            },
            Recipe::Breath,
        ],
        controls: &[
            (c::DRILL, 30.0),
            (c::KERNEL_WIDTH, 20.0),
            (c::SCAN_SPEED, 0.5),
            (c::ATTACK, 250.0),
            (c::RELEASE, 1_800.0),
            (layer(0, c::L_SIZE), 140.0),
            (layer(1, c::L_SIZE), 140.0),
            (layer(2, c::L_SIZE), 140.0),
            (layer(3, c::L_LEVEL), -9.0),
        ],
    },
    Preset {
        id: "chalk-glass",
        name: "Chalk Glass",
        layers: &[
            Recipe::Glass { freq: 880.0 },
            Recipe::Glass { freq: 1_320.0 },
            Recipe::Bell { freq: 660.0 },
            Recipe::Noise { cutoff: 8_000.0 },
        ],
        controls: &[
            (c::QUALITY, 2.0),
            (c::DRILL, 15.0),
            (layer(0, c::L_SIZE), 60.0),
            (layer(0, c::L_DENSITY), 40.0),
            (layer(1, c::L_PITCH), 12.0),
            (layer(3, c::L_LEVEL), -18.0),
            (c::RELEASE, 1_200.0),
        ],
    },
    Preset {
        id: "shale-rain",
        name: "Shale Rain",
        layers: &[
            Recipe::Rain,
            Recipe::Crackle,
            Recipe::Noise { cutoff: 2_500.0 },
            Recipe::Pluck { freq: 330.0 },
        ],
        controls: &[
            (c::DRILL, 40.0),
            (c::KERNEL_WIDTH, 40.0),
            (layer(0, c::L_DENSITY), 80.0),
            (layer(0, c::L_SIZE), 20.0),
            (layer(0, c::L_SPRAY), 60.0),
            (layer(1, c::L_SPRAY), 80.0),
            (layer(2, c::L_LEVEL), -12.0),
        ],
    },
    Preset {
        id: "coal-seam-sub",
        name: "Coal Seam Sub",
        layers: &[
            Recipe::Sub { freq: 41.2 },
            Recipe::Sub { freq: 55.0 },
            Recipe::Drone { freq: 82.4 },
            Recipe::Crackle,
        ],
        controls: &[
            (c::ROOT_KEY, 36.0),
            (c::ATTACK, 50.0),
            (c::DRILL, 10.0),
            (layer(0, c::L_SIZE), 300.0),
            (layer(0, c::L_DENSITY), 8.0),
            (layer(1, c::L_SIZE), 300.0),
            (layer(1, c::L_DENSITY), 8.0),
            (layer(3, c::L_LEVEL), -15.0),
        ],
    },
    Preset {
        id: "limestone-bells",
        name: "Limestone Bells",
        layers: &[
            Recipe::Bell { freq: 440.0 },
            Recipe::Bell { freq: 660.0 },
            Recipe::Bell { freq: 990.0 },
            Recipe::Rods { freq: 300.0 },
        ],
        controls: &[
            (c::DRILL, 35.0),
            (c::KERNEL, 1.0),
            (layer(0, c::L_SIZE), 200.0),
            (layer(0, c::L_DENSITY), 12.0),
            (layer(1, c::L_REVERSE), 20.0),
            (layer(2, c::L_REVERSE), 20.0),
            (c::RELEASE, 2_000.0),
        ],
    },
    Preset {
        id: "ironstone-rods",
        name: "Ironstone Rods",
        layers: &[
            Recipe::Rods { freq: 180.0 },
            Recipe::Rods { freq: 270.0 },
            Recipe::Pluck { freq: 90.0 },
            Recipe::Noise { cutoff: 1_200.0 },
        ],
        controls: &[
            (c::FAULT, 50.0),
            (c::THROW, 30.0),
            (c::SHARPNESS, 60.0),
            (c::CRACK, 1.0),
            (c::DRILL, 45.0),
            (layer(3, c::L_LEVEL), -12.0),
        ],
    },
    Preset {
        id: "greensand-breath",
        name: "Greensand Breath",
        layers: &[
            Recipe::Breath,
            Recipe::Wind,
            Recipe::Choir {
                freq: 196.0,
                vowel: 4,
            },
            Recipe::Drone { freq: 98.0 },
        ],
        controls: &[
            (c::EROSION, 60.0),
            (c::EROSION_TIME, 45.0),
            (c::UPLIFT_RATE, 2.0),
            (c::ATTACK, 600.0),
            (c::RELEASE, 3_000.0),
        ],
    },
    Preset {
        id: "slate-plucks",
        name: "Slate Plucks",
        layers: &[
            Recipe::Pluck { freq: 220.0 },
            Recipe::Pluck { freq: 330.0 },
            Recipe::Pluck { freq: 440.0 },
            Recipe::Rain,
        ],
        controls: &[
            (c::ATTACK, 1.0),
            (c::RELEASE, 300.0),
            (layer(0, c::L_SIZE), 40.0),
            (layer(0, c::L_DENSITY), 50.0),
            (layer(0, c::L_JITTER), 50.0),
            (layer(1, c::L_SIZE), 40.0),
            (layer(1, c::L_DENSITY), 50.0),
            (layer(3, c::L_LEVEL), -9.0),
        ],
    },
    Preset {
        id: "ochre-voices",
        name: "Ochre Voices",
        layers: &[
            Recipe::Choir {
                freq: 165.0,
                vowel: 0,
            },
            Recipe::Choir {
                freq: 247.0,
                vowel: 1,
            },
            Recipe::Choir {
                freq: 330.0,
                vowel: 2,
            },
            Recipe::Choir {
                freq: 196.0,
                vowel: 3,
            },
            Recipe::Choir {
                freq: 262.0,
                vowel: 4,
            },
        ],
        controls: &[
            (c::FOLD, 60.0),
            (c::FOLD_COUNT, 2.0),
            (c::lfo(0, c::LFO_RATE), 0.1),
            (c::slot(0, c::M_SOURCE), 1.0),
            (c::slot(0, c::M_TARGET), 0.0),
            (c::slot(0, c::M_AMOUNT), 30.0),
            (c::ATTACK, 300.0),
            (c::RELEASE, 2_000.0),
        ],
    },
    Preset {
        id: "fault-line",
        name: "Fault Line",
        layers: &[
            Recipe::Drone { freq: 130.0 },
            Recipe::Bell { freq: 520.0 },
            Recipe::Wind,
            Recipe::Rods { freq: 390.0 },
            Recipe::Crackle,
        ],
        controls: &[
            (c::FAULT, 40.0),
            (c::THROW, -40.0),
            (c::CRACK, 1.0),
            (c::SHARPNESS, 80.0),
            (c::lfo(1, c::LFO_SHAPE), 5.0),
            (c::lfo(1, c::LFO_RATE), 0.5),
            (c::slot(0, c::M_SOURCE), 2.0),
            (c::slot(0, c::M_TARGET), 0.0),
            (c::slot(0, c::M_AMOUNT), 40.0),
        ],
    },
    Preset {
        id: "deep-time",
        name: "Deep Time",
        layers: &[
            Recipe::Sub { freq: 55.0 },
            Recipe::Drone { freq: 110.0 },
            Recipe::Choir {
                freq: 220.0,
                vowel: 3,
            },
            Recipe::Breath,
            Recipe::Glass { freq: 1_760.0 },
            Recipe::Bell { freq: 880.0 },
            Recipe::Wind,
            Recipe::Crackle,
        ],
        controls: &[
            (c::EROSION, 50.0),
            (c::EROSION_TIME, 120.0),
            (c::UPLIFT_RATE, 1.0),
            (c::FOLD, 30.0),
            (c::ATTACK, 800.0),
            (c::RELEASE, 4_000.0),
        ],
    },
];

/// ⛔ The preset with this id, or `None`.
#[must_use]
pub fn find(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|preset| preset.id == id)
}

impl Preset {
    /// ⛔ **Its every control**: the defaults with its own over them.
    #[must_use]
    pub fn values(&self) -> Vec<f64> {
        let mut values: Vec<f64> = c::PARAMS.iter().map(|param| param.default).collect();
        for (index, value) in self.controls {
            if let (Some(slot), Some(param)) = (values.get_mut(*index), c::PARAMS.get(*index)) {
                *slot = param.clamp(*value);
            }
        }
        values
    }

    /// ⛔ **What the device keeps for it** — the state that names its layers.
    #[must_use]
    pub fn state(&self) -> Vec<u8> {
        format!("{{\"factory\":\"{}\"}}", self.id).into_bytes()
    }
}

/// The vowels' first three formants, Hz.
const VOWELS: [[f64; 3]; 5] = [
    [800.0, 1_150.0, 2_900.0],
    [400.0, 1_600.0, 2_700.0],
    [270.0, 2_300.0, 3_000.0],
    [450.0, 800.0, 2_830.0],
    [325.0, 700.0, 2_530.0],
];

/// A two-pole resonator: a band at `freq` of bandwidth `width`, Hz.
struct Resonator {
    /// Its feedback coefficients.
    a1: f64,
    a2: f64,
    /// Its gain.
    gain: f64,
    /// Its state.
    y1: f64,
    y2: f64,
}

impl Resonator {
    fn new(freq: f64, width: f64) -> Self {
        let radius = (-core::f64::consts::PI * width / RATE).exp();
        let theta = core::f64::consts::TAU * freq / RATE;
        Self {
            a1: 2.0 * radius * theta.cos(),
            a2: -radius * radius,
            gain: 1.0 - radius,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn tick(&mut self, x: f64) -> f64 {
        let y = self
            .gain
            .mul_add(x, self.a1.mul_add(self.y1, self.a2 * self.y2));
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// ⛔ **One factory layer, rendered** — `seed` decorrelates the two lanes and the noise.
#[must_use]
pub fn render(recipe: Recipe, seed: u64) -> SampleData {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (SECONDS * RATE) as usize;
    let mut lanes = [vec![0.0f32; frames], vec![0.0f32; frames]];
    for (channel, lane) in lanes.iter_mut().enumerate() {
        let mut noise = Pcg32::new(seed, 1 + channel as u64);
        let spread = if channel == 0 { -1.0 } else { 1.0 };
        fill(recipe, lane, &mut noise, spread);
    }
    // ⚠ Each layer peaks at −3 dBFS, so presets mix by their own levels, not by recipe.
    let peak = lanes
        .iter()
        .flat_map(|lane| lane.iter())
        .fold(0.0f32, |top, x| top.max(x.abs()));
    if peak > 0.0 {
        let scale = 0.707 / peak;
        for sample in lanes.iter_mut().flat_map(|lane| lane.iter_mut()) {
            *sample *= scale;
        }
    }
    let [left, right] = lanes;
    SampleData::from_lanes(left, right, RATE)
}

/// One lane of a recipe. `spread` is −1 on the left and 1 on the right.
#[allow(clippy::too_many_lines)]
fn fill(recipe: Recipe, lane: &mut [f32], noise: &mut Pcg32, spread: f64) {
    let tau = core::f64::consts::TAU;
    let frames = lane.len();
    #[allow(clippy::cast_precision_loss)]
    let time = |n: usize| n as f64 / RATE;
    // ⚠ A gentle fade at both ends, so a grain read across them never clicks.
    #[allow(clippy::cast_precision_loss)]
    let fade = |n: usize| {
        let edge = (0.02 * RATE) as usize;
        let from_end = frames - 1 - n;
        (n.min(from_end) as f64 / edge as f64).min(1.0)
    };
    match recipe {
        Recipe::Drone { freq } => {
            for (n, out) in lane.iter_mut().enumerate() {
                let t = time(n);
                let mut sum = 0.0;
                for k in 1..=12 {
                    let partial = f64::from(k);
                    let detune = 1.0 + spread * 0.0015 * (tau * 0.13 * partial * t).sin();
                    sum += (tau * freq * partial * detune * t).sin() / partial;
                }
                #[allow(clippy::cast_possible_truncation)]
                let value = (sum * fade(n)) as f32;
                *out = value;
            }
        }
        Recipe::Sub { freq } => {
            for (n, out) in lane.iter_mut().enumerate() {
                let t = time(n);
                let swell = 0.75 + 0.25 * (tau * 0.25 * t).sin();
                let value =
                    (tau * freq * t).sin() + 0.3 * (tau * 2.0 * freq * t + 0.4 * spread).sin();
                #[allow(clippy::cast_possible_truncation)]
                let value = (value * swell * fade(n)) as f32;
                *out = value;
            }
        }
        Recipe::Choir { freq, vowel } => {
            let formants = VOWELS[vowel.min(VOWELS.len() - 1)];
            let mut bands: Vec<Resonator> =
                formants.iter().map(|f| Resonator::new(*f, 90.0)).collect();
            let mut phase = 0.0;
            for (n, out) in lane.iter_mut().enumerate() {
                let t = time(n);
                let vibrato = 1.0 + 0.006 * (tau * 5.1 * t + spread).sin();
                phase += freq * vibrato / RATE;
                let pulse = if phase >= 1.0 {
                    phase -= 1.0;
                    1.0
                } else {
                    0.0
                };
                let breath = 0.02 * noise.bipolar();
                let source = pulse + breath;
                let sum: f64 = bands
                    .iter_mut()
                    .enumerate()
                    .map(|(k, band)| band.tick(source) / (1.0 + k as f64))
                    .sum();
                #[allow(clippy::cast_possible_truncation)]
                let value = (sum * fade(n)) as f32;
                *out = value;
            }
        }
        Recipe::Glass { freq } => {
            for (n, out) in lane.iter_mut().enumerate() {
                let t = time(n);
                let mut sum = 0.0;
                for (k, ratio) in [1.0, 1.5, 2.01, 2.99, 4.02].iter().enumerate() {
                    let shimmer = 1.0 + 0.002 * spread * (tau * (0.3 + 0.1 * k as f64) * t).sin();
                    sum += (tau * freq * ratio * shimmer * t).sin() / (1.0 + k as f64);
                }
                #[allow(clippy::cast_possible_truncation)]
                let value = (sum * fade(n)) as f32;
                *out = value;
            }
        }
        Recipe::Bell { freq } => {
            let ratios = [1.0, 2.0, 2.4, 3.0, 4.5, 5.33];
            for (n, out) in lane.iter_mut().enumerate() {
                let t = time(n);
                let struck = t % 2.0;
                let mut sum = 0.0;
                for (k, ratio) in ratios.iter().enumerate() {
                    let decay = (-struck * (1.2 + 0.8 * k as f64)).exp();
                    sum += decay * (tau * freq * ratio * struck + 0.2 * spread * k as f64).sin();
                }
                #[allow(clippy::cast_possible_truncation)]
                let value = (sum * fade(n)) as f32;
                *out = value;
            }
        }
        Recipe::Rods { freq } => {
            let ratios = [1.0, 2.756, 5.404, 8.933];
            for (n, out) in lane.iter_mut().enumerate() {
                let t = time(n);
                let struck = t % 0.5;
                let mut sum = 0.0;
                for (k, ratio) in ratios.iter().enumerate() {
                    let decay = (-struck * (3.0 + 4.0 * k as f64)).exp();
                    sum += decay * (tau * freq * ratio * struck + 0.3 * spread).sin()
                        / (1.0 + k as f64);
                }
                #[allow(clippy::cast_possible_truncation)]
                let value = (sum * fade(n)) as f32;
                *out = value;
            }
        }
        Recipe::Pluck { freq } => {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let period = ((RATE / freq).round() as usize).max(2);
            let mut line = vec![0.0f64; period];
            let mut at = 0;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let every = frames / 4;
            for (n, out) in lane.iter_mut().enumerate() {
                if n % every == 0 {
                    for slot in &mut line {
                        *slot = noise.bipolar();
                    }
                }
                let next = (at + 1) % period;
                let value = 0.498 * (line[at] + line[next]);
                line[at] = value;
                at = next;
                #[allow(clippy::cast_possible_truncation)]
                let value = (value * fade(n)) as f32;
                *out = value;
            }
        }
        Recipe::Rain => {
            let mut left = 0usize;
            let mut drop_freq = 0.0;
            let mut drop_at = 0usize;
            for (n, out) in lane.iter_mut().enumerate() {
                if left == 0 {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let gap = (noise.unit() * 0.08 * RATE) as usize + 200;
                    left = gap;
                    drop_freq = noise.unit().mul_add(2_400.0, 1_200.0);
                    drop_at = n;
                }
                left -= 1;
                #[allow(clippy::cast_precision_loss)]
                let age = (n - drop_at) as f64 / RATE;
                let value = (-age * 90.0).exp() * (tau * drop_freq * (1.0 + 2.0 * age) * age).sin();
                #[allow(clippy::cast_possible_truncation)]
                let value = (value * fade(n)) as f32;
                *out = value;
            }
        }
        Recipe::Crackle => {
            let mut last = 0.0;
            for (n, out) in lane.iter_mut().enumerate() {
                let click = if noise.unit() < 0.0015 {
                    noise.bipolar()
                } else {
                    0.0
                };
                let value = click - 0.6 * last;
                last = click;
                #[allow(clippy::cast_possible_truncation)]
                let value = (value * fade(n)) as f32;
                *out = value;
            }
        }
        Recipe::Noise { cutoff } => {
            let a = 1.0 - (-tau * cutoff / RATE).exp();
            let mut y = 0.0;
            for (n, out) in lane.iter_mut().enumerate() {
                y += a * (noise.bipolar() - y);
                #[allow(clippy::cast_possible_truncation)]
                let value = (y * fade(n)) as f32;
                *out = value;
            }
        }
        Recipe::Wind => {
            let mut band = Resonator::new(500.0, 200.0);
            for (n, out) in lane.iter_mut().enumerate() {
                if n % 256 == 0 {
                    let t = time(n);
                    let centre = 500.0 + 350.0 * (tau * 0.17 * t + spread).sin();
                    let (y1, y2) = (band.y1, band.y2);
                    band = Resonator::new(centre, 220.0);
                    band.y1 = y1;
                    band.y2 = y2;
                }
                let value = band.tick(noise.bipolar());
                #[allow(clippy::cast_possible_truncation)]
                let value = (value * fade(n)) as f32;
                *out = value;
            }
        }
        Recipe::Breath => {
            let mut band = Resonator::new(1_400.0, 900.0);
            for (n, out) in lane.iter_mut().enumerate() {
                let t = time(n);
                let swell = 0.5 + 0.5 * (tau * 0.4 * t).sin().abs();
                let value = band.tick(noise.bipolar()) * swell;
                #[allow(clippy::cast_possible_truncation)]
                let value = (value * fade(n)) as f32;
                *out = value;
            }
        }
    }
}

/// ⛔ **A preset's layers, ready to read**, by slot.
pub struct FactorySet {
    /// The preset.
    pub preset: &'static Preset,
    /// Each slot's layer, top to bottom; `None` past the preset's last.
    pub layers: [Option<Arc<LayerData>>; c::LAYERS],
}

/// ⛔⛔ **A preset's layers, rendered once a process** — off the audio thread. ⚠ Held by
/// `Weak`, so a preset no device plays any more is freed.
#[must_use]
pub fn layers(preset: &'static Preset) -> Arc<FactorySet> {
    /// Each preset's id and its rendered set, held weakly.
    type Rendered = Mutex<Vec<(&'static str, Weak<FactorySet>)>>;
    static RENDERED: OnceLock<Rendered> = OnceLock::new();
    let cache = RENDERED.get_or_init(|| Mutex::new(Vec::new()));
    {
        let mut held = cache.lock().unwrap_or_else(PoisonError::into_inner);
        held.retain(|(_, set)| set.strong_count() > 0);
        if let Some(set) = held
            .iter()
            .find(|(id, _)| *id == preset.id)
            .and_then(|(_, set)| set.upgrade())
        {
            return set;
        }
    }
    let mut layers: [Option<Arc<LayerData>>; c::LAYERS] = Default::default();
    for (index, recipe) in preset.layers.iter().enumerate().take(c::LAYERS) {
        let seed = super::pcg::mix(&[0x6772_6169_6e73, index as u64, preset.id.len() as u64]);
        let data = Arc::new(render(*recipe, seed));
        layers[index] = Some(Arc::new(LayerData::build(data)));
    }
    let set = Arc::new(FactorySet { preset, layers });
    cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push((preset.id, Arc::downgrade(&set)));
    set
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_twelve_each_named_once_and_none_names_a_pack() {
        assert_eq!(PRESETS.len(), 12);
        let mut ids: Vec<&str> = PRESETS.iter().map(|preset| preset.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 12);
        for preset in &PRESETS {
            assert!(
                !preset.layers.is_empty() && preset.layers.len() <= c::LAYERS,
                "{}",
                preset.id
            );
            assert_eq!(find(preset.id).map(|found| found.name), Some(preset.name));
            for (index, _) in preset.controls {
                assert!(*index < c::COUNT, "{}: control {index}", preset.id);
            }
            assert_eq!(preset.values().len(), c::COUNT);
        }
        assert!(find("nothing").is_none());
    }

    #[test]
    fn every_factory_layer_is_rendered_the_same_every_time_and_is_sound() {
        // ⛔ Synthesized, so deterministic: the same seed, the same bytes.
        for preset in &PRESETS {
            for (index, recipe) in preset.layers.iter().enumerate() {
                let a = render(*recipe, index as u64 + 1);
                let b = render(*recipe, index as u64 + 1);
                assert_eq!(a, b, "{} layer {index}", preset.id);
                let peak = a.peak();
                assert!(
                    (0.6..=0.71).contains(&peak),
                    "{} layer {index} peaks at {peak}",
                    preset.id
                );
                assert!(
                    a.rms() > 0.01,
                    "{} layer {index} is nearly silent",
                    preset.id
                );
                assert!((a.source_rate() - RATE).abs() < f64::EPSILON);
            }
        }
    }

    #[test]
    fn a_presets_layers_are_built_once_and_freed_with_their_last_player() {
        let preset = find("slate-plucks").expect("a preset");
        let first = layers(preset);
        let again = layers(preset);
        assert!(Arc::ptr_eq(&first, &again));
        assert!(first.layers[..preset.layers.len()]
            .iter()
            .all(Option::is_some));
        assert!(first.layers[preset.layers.len()..]
            .iter()
            .all(Option::is_none));
        let weak = Arc::downgrade(&first);
        drop((first, again));
        assert!(weak.upgrade().is_none());
        assert_eq!(preset.state(), br#"{"factory":"slate-plucks"}"#.to_vec());
    }
}
