//! ⛔ **Wavelyne Wavetable's tables, made off the audio thread through the crate's one FFT.**
//!
//! - [`Fft`] hands the crate's FFT (`crate::fft::Plan`, planned once) to the engine's table builder
//!   (`wavelyne_wavetable::table::Fourier`) — the engine sits below this crate and keeps no FFT
//!   of its own (*never two of the same*).
//! - [`factory`] builds the factory tables and the sub's shapes **once per process** and shares
//!   them by `Arc`: every instance plays the same tables, and the second instance costs nothing.
//! - [`from_file`] turns a file loaded into an oscillator's slot into a table: frames of 2,048
//!   samples, the common layout a producer's own tables use (interoperability, § F-44).
//! - [`editor`] and [`import`]: the wavetable editor (TASK-663) — its commands, and audio, table
//!   files of any frame size and images brought in, all off the audio thread.

pub mod editor;
pub mod import;

use std::sync::{Arc, OnceLock};

use wavelyne_wavetable::table::{self, edit, factory as recipes, Fourier, Wavetable};

use crate::complex::Complex;
use crate::sample::SampleData;

/// ⛔ The crate's FFT, as the engine's table builder takes it — planned (TASK-675).
///
/// ▶ **On [`crate::fft::Plan`], its tables worked out once** and held, grown to the longest
/// length asked for (a plan reads any shorter power of two with a stride), so a table's hundreds
/// of transforms — ten levels a frame, a forward one a frame of a file — never work their
/// twiddles out again. Every `Fft` lives off the audio thread (it builds tables), so planning
/// here allocates nowhere the audio thread runs. The plan agrees with `crate::fft::transform`
/// to rounding (`the_plan_and_the_transform_agree`).
#[derive(Debug, Default)]
pub struct Fft {
    /// The transform's working buffer, grown to the longest length asked for.
    buffer: Vec<Complex>,
    /// The plan, as long as the longest transform asked for.
    plan: crate::fft::Plan,
}

impl Fft {
    /// Run the planned forward transform over `re`/`im`, conjugating around it for the inverse
    /// (unscaled, as the engine's `Fourier` takes it).
    fn run(&mut self, re: &mut [f64], im: &mut [f64], inverse: bool) {
        let len = re.len().min(im.len());
        if len > self.plan.size() {
            self.plan = crate::fft::Plan::new(len);
        }
        self.buffer.clear();
        let sign = if inverse { -1.0 } else { 1.0 };
        self.buffer.extend(
            re.iter()
                .zip(im.iter())
                .take(len)
                .map(|(r, i)| Complex::new(*r, sign * i)),
        );
        self.plan.forward(&mut self.buffer);
        for ((r, i), value) in re.iter_mut().zip(im.iter_mut()).zip(&self.buffer) {
            *r = value.re;
            *i = sign * value.im;
        }
    }
}

impl Fourier for Fft {
    fn forward(&mut self, re: &mut [f64], im: &mut [f64]) {
        self.run(re, im, false);
    }

    fn inverse(&mut self, re: &mut [f64], im: &mut [f64]) {
        self.run(re, im, true);
    }
}

/// ⛔ Every factory table, in the selector's order after "From File", and the sub's shapes.
#[derive(Debug)]
pub struct Factory {
    /// The factory tables.
    pub tables: Vec<Arc<Wavetable>>,
    /// The sub oscillator's shapes.
    pub sub: Arc<Wavetable>,
}

/// ⛔ **The factory tables, built the first time any instance needs them** and shared by every
/// one after. Off the audio thread (a device is built off it).
#[must_use]
pub fn factory() -> &'static Factory {
    static FACTORY: OnceLock<Factory> = OnceLock::new();
    FACTORY.get_or_init(|| {
        let mut fft = Fft::default();
        let tables = (0..recipes::NAMES.len())
            .filter_map(|index| recipes::make(index, &mut fft))
            .map(Arc::new)
            .collect();
        Factory {
            tables,
            sub: Arc::new(recipes::sub_shapes(&mut fft)),
        }
    })
}

/// ⛔ **A file loaded into an oscillator's slot, as a table**: its channels averaged, cut into
/// frames of 2,048 samples (at most 256), levelled as a whole — the path the editor's export
/// plays by too (`Frames::build`), so an edited table sounds as it was edited. ⚠ A file shorter
/// than one frame can only be one cycle, so it is one: resampled to a frame (TASK-663). `None` for
/// a file too short to be a cycle (`import::MIN_SIZE`) or with anything not a number in it.
#[must_use]
pub fn from_file(sample: &SampleData) -> Option<Wavetable> {
    let mono = import::mono(sample);
    let mut fft = Fft::default();
    if mono.len() < table::FRAME {
        let cycle = edit::import::import(
            &mono,
            sample.source_rate(),
            edit::import::Method::SingleCycle,
            None,
            1,
            &mut fft,
        )
        .ok()?;
        return Some(cycle.build(&mut fft));
    }
    table::from_samples(&mono, &mut fft)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crates_fft_runs_the_engines_transforms_both_ways() {
        let mut fft = Fft::default();
        let mut re: Vec<f64> = (0..256).map(|n| (f64::from(n) * 0.37).sin()).collect();
        let original = re.clone();
        let mut im = vec![0.0; 256];
        fft.forward(&mut re, &mut im);
        // A real signal's spectrum is conjugate-symmetric.
        assert!((re[3] - re[253]).abs() < 1e-9 && (im[3] + im[253]).abs() < 1e-9);
        fft.inverse(&mut re, &mut im);
        for (back, was) in re.iter().zip(&original) {
            assert!((back / 256.0 - was).abs() < 1e-9);
        }
        // ⚠ The sign: a cosine at bin 1 lands in bin 1 and bin N − 1, a sine's imaginary part
        // negative in bin 1, as the engine's builder assumes.
        let mut re: Vec<f64> = (0..64)
            .map(|n| (core::f64::consts::TAU * f64::from(n) / 64.0).sin())
            .collect();
        let mut im = vec![0.0; 64];
        fft.forward(&mut re, &mut im);
        assert!((im[1] + 32.0).abs() < 1e-9, "{}", im[1]);
    }

    /// The engine's builder on the unplanned `crate::fft::transform` — what [`Fft`] was before
    /// TASK-675 — to hold the planned one to.
    #[derive(Default)]
    struct Unplanned(Vec<Complex>);

    impl Fourier for Unplanned {
        fn forward(&mut self, re: &mut [f64], im: &mut [f64]) {
            self.0.clear();
            self.0
                .extend(re.iter().zip(im.iter()).map(|(r, i)| Complex::new(*r, *i)));
            crate::fft::transform(&mut self.0);
            for ((r, i), value) in re.iter_mut().zip(im.iter_mut()).zip(&self.0) {
                *r = value.re;
                *i = value.im;
            }
        }

        fn inverse(&mut self, re: &mut [f64], im: &mut [f64]) {
            self.0.clear();
            self.0
                .extend(re.iter().zip(im.iter()).map(|(r, i)| Complex::new(*r, -*i)));
            crate::fft::transform(&mut self.0);
            for ((r, i), value) in re.iter_mut().zip(im.iter_mut()).zip(&self.0) {
                *r = value.re;
                *i = -value.im;
            }
        }
    }

    /// ⛔ TASK-675: every factory table built through the planned transform is the table the
    /// unplanned one built, every level of every frame, to the stored samples' own rounding
    /// (2⁻²² of full scale: a few `f32` steps).
    #[test]
    fn a_table_built_through_the_plan_is_the_table_the_transform_built() {
        for (index, name) in recipes::NAMES.iter().enumerate() {
            let planned = recipes::make(index, &mut Fft::default()).expect("a table");
            let unplanned = recipes::make(index, &mut Unplanned::default()).expect("a table");
            assert_eq!(planned.frames(), unplanned.frames());
            let mut worst = 0.0_f32;
            for level in 0..table::LEVELS {
                let (a, b) = (
                    planned.level(level).expect("a level"),
                    unplanned.level(level).expect("a level"),
                );
                for frame in 0..planned.frames() {
                    for (x, y) in a.frame(frame).iter().zip(b.frame(frame)) {
                        worst = worst.max((x - y).abs());
                    }
                }
            }
            assert!(worst < 1.0 / 4_194_304.0, "{name}: {worst:e}");
        }
    }

    #[test]
    #[ignore = "a clock-reading measurement, run alone and by hand"]
    fn what_the_factory_tables_cost_to_build() {
        // ▶ TASK-675: the factory set, built through the planned transform and the unplanned
        // one, each the least of three — what a process pays the first time a synth is made.
        let time = |planned: bool| {
            (0..3)
                .map(|_| {
                    let started = std::time::Instant::now();
                    for index in 0..recipes::NAMES.len() {
                        let built = if planned {
                            recipes::make(index, &mut Fft::default())
                        } else {
                            recipes::make(index, &mut Unplanned::default())
                        };
                        assert!(built.is_some());
                    }
                    started.elapsed()
                })
                .min()
                .unwrap_or_default()
        };
        let (unplanned, planned) = (time(false), time(true));
        eprintln!(
            "the factory tables: unplanned {:.1} ms, planned {:.1} ms ({:.2}×)",
            unplanned.as_secs_f64() * 1e3,
            planned.as_secs_f64() * 1e3,
            unplanned.as_secs_f64() / planned.as_secs_f64().max(1e-9)
        );
    }

    #[test]
    fn the_factory_is_built_once_and_shared() {
        let first = factory();
        let second = factory();
        assert!(std::ptr::eq(first, second));
        assert_eq!(first.tables.len(), recipes::NAMES.len());
        assert_eq!(first.sub.frames(), recipes::SUB_SHAPES);
    }

    #[test]
    fn a_file_of_frames_becomes_a_table_and_a_short_one_does_not() {
        let frames = 3 * table::FRAME;
        let lane: Vec<f32> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
                let value = (core::f64::consts::TAU * (n % table::FRAME) as f64
                    / table::FRAME as f64)
                    .sin() as f32;
                value
            })
            .collect();
        let sample = SampleData::from_lanes(lane.clone(), lane, 48_000.0);
        let built = from_file(&sample).expect("three frames");
        assert_eq!(built.frames(), 3);
        let short = SampleData::from_lanes(vec![0.1; 10], vec![0.1; 10], 48_000.0);
        assert!(from_file(&short).is_none());
    }

    #[test]
    fn a_file_shorter_than_a_frame_plays_as_one_cycle() {
        // ⛔ TASK-663: a single cycle of any length dropped on the slot is a one-frame table at
        // its own shape, not silence.
        let cycle: Vec<f32> = (0..600)
            .map(|n| {
                #[allow(clippy::cast_possible_truncation)]
                let value = (0.9 * (core::f64::consts::TAU * f64::from(n) / 600.0).sin()) as f32;
                value
            })
            .collect();
        let sample = SampleData::from_lanes(cycle.clone(), cycle, 44_100.0);
        let built = from_file(&sample).expect("one cycle");
        assert_eq!(built.frames(), 1);
        // A sine: a quarter of the way through, its peak (levelled to one).
        let read = built.read(0, 0, 0, 0.0, 0.25);
        assert!((read - 1.0).abs() < 1e-3, "{read}");
        assert!(built.read(0, 0, 0, 0.0, 0.5).abs() < 1e-3);
    }
}
