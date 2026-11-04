//! ⛔⛔ **`Wavelyne Doubler` — Freally Handscore's doubler, as a device**
//! (TASK-415, FR-123; Handscore's FR-175).
//!
//! ▶ A part sung or played again by up to four voices just behind it, each a few
//! cents and milliseconds off and drifting its own slow way, spread across the
//! field: the double-tracked vocal or guitar without the second take. It goes on
//! any track, a bus or the master, at any point in a chain.
//!
//! ## ⛔ Handscore's, bit for bit
//!
//! The DSP is `wavelyne_studio::doubler` — Handscore's studio, imported in Phase
//! M1 and wired to nothing until now. This device only carries the lanes across:
//! each `f64` sample is narrowed to `f32`, run, and widened back, which is exact
//! both ways for anything that started as `f32` (everything the graph hands a
//! device). ⚠ **A sample the doubler left alone is not written back at all**, so
//! a Mix of zero passes any input bit for bit — a `-0.0`, or an `f64` no `f32`
//! can hold, included.
//!
//! ## ⛔ Seeded, so a print is the same every time
//!
//! Each voice's drift — its rate and where it starts — is drawn from a seed: the
//! project's (`Context::seed`) through this device's own domain
//! ([`DOMAIN`]) and its `Seed` control. A fresh device and a reset one start
//! every drift at its seeded place, so two prints of a project are the same
//! bytes; a new project seed, or another `Seed`, re-rolls the drift and nothing
//! else. ⚠ The seed is re-read every block and the voices reseeded only when it
//! changes (a compare); a reseed never allocates and never jumps a drift that is
//! already sounding.
//!
//! ## ⛔ Its presets, which are recipe lines
//!
//! A stock device's preset is its recipe line (TASK-084). Four, each parsed back
//! by a test:
//!
//! - **Tape Double** — one voice in the middle, 6 cents and 12 ms behind, half
//!   in: the classic automatic double. `wavelyne:1:doubler:MCw2LDEyLDAsNTAsMA`
//! - **Wide Double** — two voices hard left and right, 8 cents, 15 ms:
//!   `wavelyne:1:doubler:MSw4LDE1LDEwMCw1MCww`
//! - **Stack** — four voices, 14 cents, 22 ms, nearly full width, a little
//!   more in: a section from one take. `wavelyne:1:doubler:MywxNCwyMiw5MCw2MCww`
//! - **Subtle** — two voices, 3 cents, 8 ms, 60 % wide, 30 % in:
//!   `wavelyne:1:doubler:MSwzLDgsNjAsMzAsMA`
//!
//! ## ⛔ Its face
//!
//! `StereoField`: the correlation of what it puts out, measured. Spreading the
//! voices is what a doubler does to a part — and a correlation is the one
//! picture of that which is a measurement, and the one that says whether it
//! survives a mono fold.

use wavelyne_studio::doubler::{Doubler, DoublerSettings};
use wavelyne_studio::Processor;

use crate::device::{Block, DeviceSpec, StockDevice};
use crate::devices::{Narrowed, Params};
use crate::level::Correlation;

/// How long the correlation reading averages over, in seconds.
const METER_SECONDS: f64 = 0.3;

/// ⛔ The stream the doubler's seed is drawn from — its own, so re-rolling it
/// moves nothing else (Gate 4).
const DOMAIN: &str = "fx/doubler";

/// `Wavelyne Doubler`'s control indices.
mod controls {
    /// How many voices, as an index: 0 is one voice.
    pub(super) const VOICES: usize = 0;
    /// Each voice's drift, in cents.
    pub(super) const DETUNE: usize = 1;
    /// How far behind the part the voices sit, in milliseconds.
    pub(super) const DELAY: usize = 2;
    /// How wide they are spread, in percent.
    pub(super) const SPREAD: usize = 3;
    /// How much of them is added, in percent.
    pub(super) const MIX: usize = 4;
    /// Which drift, beside the project's seed.
    pub(super) const SEED: usize = 5;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = SEED + 1;
}

/// ⛔ **The doubler's seed for a project seeded `project_seed` and a `Seed`
/// control at `variation`.** ⚠ A `Seed` of 0 is the project's own stream.
fn seed_for(project_seed: u64, variation: u64) -> u64 {
    crate::rng::stream(
        project_seed ^ variation.wrapping_mul(0x9E37_79B9_7F4A_7C15),
        DOMAIN,
    )
    .next_u64()
}

/// `Wavelyne Doubler`.
pub(crate) struct WavelyneDoubler {
    /// Its controls.
    params: Params,
    /// ⛔ Handscore's doubler. Built in `prepare`, at the host's rate.
    core: Doubler,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// The seed the voices were last drawn from; `None` until the first block.
    seeded: Option<u64>,
    /// ⚠ Whether it has heard nothing since it was built or reset — a reseed
    /// then starts each drift at its new place, so a print starts where a
    /// fresh device at that seed would.
    fresh: bool,
    /// The lanes, carried to the core and back — only what it touched
    /// written back (see the module note on a Mix of zero).
    lanes: Narrowed,
    /// What the face reads.
    meter: Correlation,
    /// Its last reading.
    last_correlation: f64,
}

impl WavelyneDoubler {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            core: Doubler::new(48_000.0, 512, seed_for(0, 0)),
            sample_rate: 48_000.0,
            seeded: None,
            fresh: true,
            lanes: Narrowed::new(),
            meter: Correlation::new(METER_SECONDS, 48_000.0),
            last_correlation: 0.0,
        }
    }

    /// ⛔ **The controls, as the studio's doubler takes them** — one place, so
    /// the panel's units (an index, percent) are turned into the DSP's (a count,
    /// a share) once.
    fn settings(&self) -> DoublerSettings {
        #[allow(clippy::cast_possible_truncation)]
        let narrow = |value: f64| value as f32;
        DoublerSettings {
            voices: u8::try_from(self.params.index_at(controls::VOICES) + 1).unwrap_or(4),
            detune_cents: narrow(self.params.get(controls::DETUNE)),
            delay_ms: narrow(self.params.get(controls::DELAY)),
            spread: narrow(self.params.get(controls::SPREAD) / 100.0),
            mix: narrow(self.params.get(controls::MIX) / 100.0),
        }
    }

    /// The `Seed` control, as a whole number.
    fn variation(&self) -> u64 {
        u64::try_from(self.params.index_at(controls::SEED)).unwrap_or(0)
    }
}

impl StockDevice for WavelyneDoubler {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation)]
        let rate = sample_rate as f32;
        self.core = Doubler::new(rate, max_block, seed_for(0, self.variation()));
        self.core.set(&self.settings());
        self.seeded = None;
        self.meter = Correlation::new(METER_SECONDS, sample_rate);
        self.reset();
    }

    fn settle(&mut self) {
        // ⚠ Off the audio thread, before a sample is heard: every glide lands
        // where its control is (the line it clears is still empty).
        self.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        // ⚠ Arithmetic and glides only — a knob turned on the audio thread
        // glides there and allocates nothing.
        self.core.set(&self.settings());
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ The dry part passes at once; the voices' delay is the effect.
        0
    }

    fn correlation(&self) -> Option<f64> {
        Some(self.last_correlation)
    }

    fn reset(&mut self) {
        self.core.reset();
        self.fresh = true;
        self.meter = Correlation::new(METER_SECONDS, self.sample_rate);
        self.last_correlation = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        // ⛔ The project's seed and the Seed control, every block: a compare,
        // and a reseed only on the block either changes.
        let seed = seed_for(block.context.seed, self.variation());
        if self.seeded != Some(seed) {
            self.core.reseed(seed);
            if self.fresh {
                self.core.reset();
            }
            self.seeded = Some(seed);
        }
        self.fresh = false;
        let [left, right] = &mut block.lanes;
        // ⛔ Only what the doubler changed is written back — see the module
        // note on a Mix of zero.
        let core = &mut self.core;
        self.lanes
            .run_keeping_untouched(left, right, |left, right| core.process(left, right));
        for (l, r) in left.iter().zip(right.iter()) {
            self.meter.push(*l, *r);
        }
        self.last_correlation = self.meter.value();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Context, StockDevice};
    use crate::{preset, registry};

    const RATE: f64 = 48_000.0;

    /// The device, built through the one door with `controls` applied and
    /// settled, as the graph builds one.
    fn doubler(controls: &[(&str, f64)]) -> Box<dyn StockDevice> {
        let spec = registry::find("doubler").expect("the doubler is on the roster");
        let saved: Vec<(usize, f64)> = controls
            .iter()
            .map(|(id, value)| (spec.index_of(id).expect("a control it has"), *value))
            .collect();
        registry::build_with("doubler", &saved, RATE, 512).expect("it builds")
    }

    /// A 300 Hz sawtooth-ish tone with a little noise — every sample an `f32`.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn tone(frames: usize) -> Vec<f64> {
        let mut noise = crate::rng::stream(5, "test/doubler");
        (0..frames)
            .map(|n| {
                let t = n as f64 / RATE;
                let saw: f64 = (1..=8)
                    .map(|k| {
                        (core::f64::consts::TAU * 300.0 * f64::from(k) * t).sin() / f64::from(k)
                    })
                    .sum();
                f64::from((0.25 * saw + 0.001 * (noise.unit() - 0.5)) as f32)
            })
            .collect()
    }

    /// Both lanes through `device` in blocks of `block`, under the project seed `seed`.
    fn print(
        device: &mut dyn StockDevice,
        left: &[f64],
        right: &[f64],
        block: usize,
        seed: u64,
    ) -> (Vec<f64>, Vec<f64>) {
        let context = Context {
            sample_rate: RATE,
            rolling: true,
            seed,
            ..Context::default()
        };
        let (mut l, mut r) = (left.to_vec(), right.to_vec());
        let mut at = 0;
        while at < l.len() {
            let end = (at + block).min(l.len());
            let mut frame = Block {
                lanes: [&mut l[at..end], &mut r[at..end]],
                notes: &[],
                context,
            };
            device.process(&mut frame);
            at = end;
        }
        (l, r)
    }

    fn bits(signal: &[f64]) -> Vec<u64> {
        signal.iter().map(|sample| sample.to_bits()).collect()
    }

    #[test]
    fn the_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("doubler").expect("on the roster");
        assert_eq!(spec.params.len(), controls::COUNT);
        assert_eq!(spec.index_of("voices"), Some(controls::VOICES));
        assert_eq!(spec.index_of("detune"), Some(controls::DETUNE));
        assert_eq!(spec.index_of("delay"), Some(controls::DELAY));
        assert_eq!(spec.index_of("spread"), Some(controls::SPREAD));
        assert_eq!(spec.index_of("mix"), Some(controls::MIX));
        assert_eq!(spec.index_of("seed"), Some(controls::SEED));
    }

    /// ⛔ **The panel's ranges are the DSP's**: every control's ends and default,
    /// turned into the studio's settings, are what `DoublerSettings::clamped`
    /// keeps — so a knob at its end is the doubler at its end, not clamped again
    /// to something the readout does not say.
    #[test]
    fn the_controls_are_the_studios_ranges_and_defaults() {
        let at = |controls: &[(&str, f64)]| {
            let spec = registry::find("doubler").expect("on the roster");
            let mut device = WavelyneDoubler::new(spec);
            for (id, value) in controls {
                device.set_param(spec.index_of(id).expect("it has it"), *value);
            }
            device.settings()
        };
        assert_eq!(at(&[]), DoublerSettings::default());
        let low = at(&[
            ("voices", 0.0),
            ("detune", 0.0),
            ("delay", 5.0),
            ("spread", 0.0),
            ("mix", 0.0),
        ]);
        assert_eq!(low, low.clamped());
        assert_eq!((low.voices, low.delay_ms, low.mix), (1, 5.0, 0.0));
        let high = at(&[
            ("voices", 3.0),
            ("detune", 30.0),
            ("delay", 40.0),
            ("spread", 100.0),
            ("mix", 100.0),
        ]);
        assert_eq!(high, high.clamped());
        assert_eq!(
            (
                high.voices,
                high.detune_cents,
                high.delay_ms,
                high.spread,
                high.mix
            ),
            (4, 30.0, 40.0, 1.0, 1.0)
        );
    }

    /// ⛔⛔ **FR-123's gate: two prints, byte-identical** — two fresh devices, the
    /// same project seed, the same part, cut into blocks differently; and a
    /// device reset after a print prints it again.
    #[test]
    fn two_prints_are_byte_identical() {
        let part = tone(48_000);
        let controls = [("voices", 3.0), ("detune", 20.0), ("spread", 100.0)];
        let (a_l, a_r) = print(doubler(&controls).as_mut(), &part, &part, 128, 0xC0FFEE);
        let mut again = doubler(&controls);
        let (b_l, b_r) = print(again.as_mut(), &part, &part, 1_000, 0xC0FFEE);
        assert_eq!(bits(&a_l), bits(&b_l), "two prints differ on the left");
        assert_eq!(bits(&a_r), bits(&b_r), "two prints differ on the right");
        again.reset();
        let (c_l, c_r) = print(again.as_mut(), &part, &part, 333, 0xC0FFEE);
        assert_eq!(bits(&a_l), bits(&c_l), "a print after a reset differs");
        assert_eq!(bits(&a_r), bits(&c_r));
        // ⚠ The presence half: it doubled — the voices are in it, spread apart.
        assert_ne!(a_l, part);
        assert_ne!(a_l, a_r);
    }

    /// ⛔ **The seed is the drift**: another project seed, or another `Seed`,
    /// moves the voices; the same one does not.
    #[test]
    fn the_seed_and_the_seed_control_each_move_the_drift() {
        let part = tone(24_000);
        let with = |seed: u64, variation: f64| {
            let mut device = doubler(&[("voices", 3.0), ("detune", 20.0), ("seed", variation)]);
            print(device.as_mut(), &part, &part, 256, seed).0
        };
        let first = with(1, 0.0);
        assert_eq!(bits(&first), bits(&with(1, 0.0)));
        assert_ne!(first, with(2, 0.0), "the project's seed reached no voice");
        assert_ne!(first, with(1, 1.0), "the Seed control reached no voice");
    }

    /// ⛔⛔ **A Mix of zero passes the part bit for bit** — every sample, a
    /// negative zero and values no `f32` can hold among them.
    #[test]
    fn a_mix_of_zero_is_bit_exact() {
        let mut part: Vec<f64> = tone(9_600)
            .iter()
            .enumerate()
            .map(|(n, sample)| {
                #[allow(clippy::cast_precision_loss)]
                let off = n as f64 * 1e-12;
                sample + off
            })
            .collect();
        part[11] = -0.0;
        let mut device = doubler(&[("mix", 0.0), ("voices", 3.0)]);
        let (l, r) = print(device.as_mut(), &part, &part, 256, 7);
        assert_eq!(bits(&l), bits(&part));
        assert_eq!(bits(&r), bits(&part));
    }

    /// ⛔ **Handscore's doubler, bit for bit**: the device prints what the
    /// studio's code prints, at the seed the device draws.
    #[test]
    fn it_prints_what_handscores_doubler_prints() {
        let part = tone(24_000);
        let mut device = doubler(&[("voices", 2.0), ("detune", 12.0), ("delay", 20.0)]);
        let (l, r) = print(device.as_mut(), &part, &part, 512, 42);

        let mut studio = Doubler::new(48_000.0, 512, seed_for(42, 0));
        studio.set(&DoublerSettings {
            voices: 3,
            detune_cents: 12.0,
            delay_ms: 20.0,
            ..DoublerSettings::default()
        });
        studio.reset();
        #[allow(clippy::cast_possible_truncation)]
        let narrow: Vec<f32> = part.iter().map(|sample| *sample as f32).collect();
        let (mut sl, mut sr) = (narrow.clone(), narrow);
        studio.process(&mut sl, &mut sr);
        let widened = |side: &[f32]| {
            side.iter()
                .map(|s| f64::from(*s).to_bits())
                .collect::<Vec<_>>()
        };
        assert_eq!(bits(&l), widened(&sl));
        assert_eq!(bits(&r), widened(&sr));
    }

    /// ⛔ One voice in the middle stays in the middle: a mono part in, a mono
    /// double out — so the face's correlation reads it.
    #[test]
    fn one_centred_voice_stays_mono_and_the_face_reads_the_spread() {
        let part = tone(24_000);
        let mut centred = doubler(&[("voices", 0.0), ("spread", 0.0)]);
        let (l, r) = print(centred.as_mut(), &part, &part, 256, 3);
        assert_eq!(bits(&l), bits(&r));
        let mono = centred.correlation().expect("it measures one");
        assert!(mono > 0.999, "a centred double read {mono}");

        let mut wide = doubler(&[("voices", 1.0), ("spread", 100.0), ("mix", 100.0)]);
        let _ = print(wide.as_mut(), &part, &part, 256, 3);
        let spread = wide.correlation().expect("it measures one");
        assert!(spread < mono - 0.05, "two voices hard apart read {spread}");
    }

    /// ⛔ The four named in the module note, each parsed, applied and written
    /// back as itself.
    #[test]
    fn its_presets_parse_and_are_what_they_say() {
        for (name, line, values) in [
            (
                "Tape Double",
                "wavelyne:1:doubler:MCw2LDEyLDAsNTAsMA",
                [0.0, 6.0, 12.0, 0.0, 50.0, 0.0],
            ),
            (
                "Wide Double",
                "wavelyne:1:doubler:MSw4LDE1LDEwMCw1MCww",
                [1.0, 8.0, 15.0, 100.0, 50.0, 0.0],
            ),
            (
                "Stack",
                "wavelyne:1:doubler:MywxNCwyMiw5MCw2MCww",
                [3.0, 14.0, 22.0, 90.0, 60.0, 0.0],
            ),
            (
                "Subtle",
                "wavelyne:1:doubler:MSwzLDgsNjAsMzAsMA",
                [1.0, 3.0, 8.0, 60.0, 30.0, 0.0],
            ),
        ] {
            let recipe =
                preset::from_recipe(line).unwrap_or_else(|error| panic!("{name}: {error}"));
            let mut device = doubler(&[]);
            recipe
                .apply(device.as_mut())
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            for (index, value) in values.iter().enumerate() {
                assert!(
                    (device.param(index) - value).abs() < 1e-12,
                    "{name}'s control {index} is {}",
                    device.param(index)
                );
            }
            assert_eq!(preset::to_recipe(device.as_ref()), line, "{name}");
        }
    }
}
