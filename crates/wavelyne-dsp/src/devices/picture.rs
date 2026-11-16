//! ⛔⛔ **THE PICTURE A TIME DEVICE DRAWS: ITS OWN ANSWER TO ONE HIT** — TASK-679C (the look
//! samples: Wavelyne Reverb's and Wavelyne Delay's faces).
//!
//! ▶ The owner, 2026-11-14: *"i want my plugins to look "REALLY GOOD" like Ableton's and FL
//! Studio's"*, and the bar he set with it: **the picture is the device**, one large display from
//! the engine — a reverb's early reflections and its tail decaying over time, a delay's echoes on
//! a time line falling by the feedback and the filter. ⛔ Never a stand-in drawn from the knobs.
//!
//! ▶ **So the device is asked.** It is built with the producer's stored controls, settled, and
//! sent one hit (half full scale, both sides); what comes out is measured: its energy over time in
//! three bands (low, middle, high) on each side, and the moments it peaks — each echo, with its own
//! three bands, so a high cut in the loop shows as the echoes losing their top one by one. The
//! reverb also reports the early reflections it designed (`Reverb::early_taps`): where each wall
//! answers and how loud, after the pre-delay and at its Early Size.
//!
//! ⚠ **Two controls are set aside for the drawing, and only for it:** the Mix (the picture is
//! the wet path, so a 10 % mix draws the space it adds rather than a faint one) and the Freeze
//! (frozen, nothing new enters a reverb or a delay, so a hit would draw nothing — the face says
//! FROZEN over the space it holds instead). The bypass, where a device has one, is set aside too.
//!
//! ⛔ Off the audio thread: it allocates a device and renders seconds of sound. A face asks again
//! when a control moves, one question in flight (`wavelyne_app`'s view command).

use crate::device::{Block, Context, StockDevice, CHANNELS};
use crate::filter::{Band, Svf};
use crate::registry;

use super::reverb::{Reverb, EARLY_TAPS};

/// The rate the picture is rendered at.
pub const RATE: f64 = 48_000.0;
/// The block it is rendered in.
const BLOCK: usize = 512;
/// The hit's level: half full scale, so a drive or a compressor hears a real hit, not a clip.
const HIT: f64 = 0.5;
/// ⛔ One measuring step, seconds: a millisecond.
pub const STEP_S: f64 = 0.001;
/// How many samples a step is.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) const STEP: usize = (STEP_S * RATE) as usize;
/// ⛔ The fine window's length, seconds — the early field, drawn a step at a time.
pub const FINE_S: f64 = 0.3;
/// ⛔ How many coarse bins the whole picture is drawn in.
pub const COARSE_BINS: usize = 240;
/// The quietest a level is reported at, dB re the hit.
pub const FLOOR_DB: f64 = -96.0;
/// How far below the loudest moment an echo may be and still be one, dB.
const ECHO_RANGE_DB: f64 = 72.0;
/// ⛔ How many echoes a side reports at most — the loudest kept.
pub const MOST_ECHOES: usize = 160;
/// How far either side a step must be the loudest to be a peak, steps.
const PEAK_REACH: usize = 3;
/// The band splits, Hz: under the first is low, over the second high.
pub const SPLITS_HZ: [f64; 2] = [250.0, 4_000.0];
/// The silence a device is warmed with before the hit, samples.
const WARM: usize = 4_096;

/// ⛔ **Whether a device's answer is echoes** — a delay's discrete repeats, each found and
/// measured; a reverb's is a dense tail, drawn as its energy alone.
fn echoes(type_id: &str) -> bool {
    matches!(
        type_id,
        "delay" | "tape_echo" | "pitch_delay" | "ducking_delay"
    )
}

/// ⛔ **How long each device's picture may run**, seconds, at most: a reverb's long tail, a
/// delay's long feedback. ⚠ It stops sooner once everything has died away.
fn longest_s(type_id: &str) -> f64 {
    match type_id {
        "reverb" | "plate" | "room" | "spring" | "echo_reverb" => 10.0,
        "delay" | "tape_echo" | "pitch_delay" => 8.0,
        _ => 4.0,
    }
}

/// One side's energy over time in the three bands, dB re the hit's energy, a value per bin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bands {
    /// Under [`SPLITS_HZ`]'s first.
    pub low: Vec<f64>,
    /// Between the two.
    pub mid: Vec<f64>,
    /// Over the second.
    pub high: Vec<f64>,
}

/// ⛔ **One echo**: where it is heard, which side, how loud, and its three bands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Echo {
    /// Seconds after the hit.
    pub at_s: f64,
    /// 0 the left, 1 the right.
    pub side: usize,
    /// Its level, dB re the hit.
    pub db: f64,
    /// Its low, middle and high bands, dB re the hit.
    pub bands_db: [f64; 3],
}

/// ⛔ **One early reflection as the reverb designed it**: its arrival and its gain on each side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EarlyTap {
    /// Seconds after the hit.
    pub at_s: f64,
    /// Its level, dB re the hit, on the side it is heard.
    pub db: f64,
    /// 0 the left, 1 the right.
    pub side: usize,
}

/// ⛔⛔ **A time device's picture**, as its face draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// What the coarse bins span, seconds: where the answer has died away, rounded up.
    pub span_s: f64,
    /// The fine window, a step a bin: the first [`FINE_S`], each side.
    pub fine: [Bands; CHANNELS],
    /// The whole answer in [`COARSE_BINS`] bins over `span_s`, each side.
    pub coarse: [Bands; CHANNELS],
    /// Each side's echoes, in time order — a delay's; empty for a reverb, whose tail is dense.
    pub echoes: Vec<Echo>,
    /// The early reflections the device designed — a reverb's; empty for the rest.
    pub early: Vec<EarlyTap>,
}

/// Energy as decibels re the hit's, floored.
fn db_of(energy: f64) -> f64 {
    if energy <= 0.0 {
        FLOOR_DB
    } else {
        (10.0 * (energy / (HIT * HIT)).log10()).max(FLOOR_DB)
    }
}

/// ⛔ **Three bands of one side**: a low pass, a band, a high pass — each two poles. ⚠ Shared
/// with an instrument's note (`notepicture.rs`): one set of bands for every picture.
pub(super) struct Splitter {
    low: Svf,
    mid: [Svf; 2],
    high: Svf,
}

impl Splitter {
    pub(super) fn new() -> Self {
        let q = core::f64::consts::FRAC_1_SQRT_2;
        Self {
            low: Svf::new(Band::low_pass(SPLITS_HZ[0], q), RATE),
            mid: [
                Svf::new(Band::high_pass(SPLITS_HZ[0], q), RATE),
                Svf::new(Band::low_pass(SPLITS_HZ[1], q), RATE),
            ],
            high: Svf::new(Band::high_pass(SPLITS_HZ[1], q), RATE),
        }
    }

    /// One sample's three bands.
    pub(super) fn split(&mut self, x: f64) -> [f64; 3] {
        let low = self.low.process(x);
        let above = self.mid[0].process(x);
        let mid = self.mid[1].process(above);
        let high = self.high.process(x);
        [low, mid, high]
    }
}

/// The steps' energies: each step's broadband and three bands, each side.
#[derive(Default)]
struct Steps {
    /// `[side][step]`.
    whole: [Vec<f64>; CHANNELS],
    /// `[side][band][step]`.
    bands: [[Vec<f64>; 3]; CHANNELS],
}

impl Steps {
    fn len(&self) -> usize {
        self.whole[0].len()
    }

    /// The loudest step, either side.
    fn loudest(&self) -> f64 {
        self.whole.iter().flatten().copied().fold(0.0_f64, f64::max)
    }

    /// The energy of steps `from .. to` of `side`'s band `band` (`None` the broadband), summed.
    fn sum(&self, side: usize, band: Option<usize>, from: usize, to: usize) -> f64 {
        let lane = match band {
            Some(band) => &self.bands[side][band],
            None => &self.whole[side],
        };
        lane.get(from.min(lane.len())..to.min(lane.len()))
            .map_or(0.0, |steps| steps.iter().sum())
    }
}

/// The span shown: where the answer has died away, rounded up to a figure a ruler reads.
fn span_for(steps: &Steps, longest: f64) -> f64 {
    let loudest = steps.loudest();
    if loudest <= 0.0 {
        return longest.min(1.0);
    }
    // ⚠ The last step within 60 dB of the loudest, either side.
    let floor = loudest * 1e-6;
    let last = (0..steps.len())
        .rev()
        .find(|&at| steps.whole[0][at] > floor || steps.whole[1][at] > floor)
        .unwrap_or(0);
    #[allow(clippy::cast_precision_loss)]
    let heard = (last + 1) as f64 * STEP_S * 1.1;
    nice_span(heard, longest)
}

/// ⛔ **`heard` seconds rounded up to a figure a ruler reads**, never past `longest` — one
/// rounding for every picture (a time device's answer here, an instrument's note in
/// `notepicture.rs`).
pub(super) fn nice_span(heard: f64, longest: f64) -> f64 {
    const NICE: [f64; 13] = [
        0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0,
    ];
    NICE.iter()
        .copied()
        .find(|nice| *nice >= heard)
        .unwrap_or(longest)
        .min(longest)
}

/// `side`'s energy in `bins` equal bins over `span_s`, three bands.
fn binned(steps: &Steps, side: usize, bins: usize, span_s: f64) -> Bands {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let edge = |bin: usize| ((bin as f64 / bins as f64) * span_s / STEP_S).round() as usize;
    let lane = |band: usize| -> Vec<f64> {
        (0..bins)
            .map(|bin| {
                let (from, to) = (edge(bin), edge(bin + 1).max(edge(bin) + 1));
                #[allow(clippy::cast_precision_loss)]
                let mean = steps.sum(side, Some(band), from, to) / (to - from) as f64;
                db_of(mean)
            })
            .collect()
    };
    Bands {
        low: lane(0),
        mid: lane(1),
        high: lane(2),
    }
}

/// ⛔ **Each side's echoes**: the steps louder than every step [`PEAK_REACH`] either side, within
/// [`ECHO_RANGE_DB`] of the loudest — the loudest [`MOST_ECHOES`] a side kept, in time order.
fn echoes_of(steps: &Steps) -> Vec<Echo> {
    let loudest = steps.loudest();
    if loudest <= 0.0 {
        return Vec::new();
    }
    let floor = loudest * 10f64.powf(-ECHO_RANGE_DB / 10.0);
    let mut all = Vec::new();
    for side in 0..CHANNELS {
        let lane = &steps.whole[side];
        let mut found: Vec<Echo> = Vec::new();
        for at in 0..lane.len() {
            let here = lane[at];
            if here <= floor {
                continue;
            }
            let from = at.saturating_sub(PEAK_REACH);
            let to = (at + PEAK_REACH + 1).min(lane.len());
            // ⚠ The first of a flat top is the peak; a later step equal to an earlier one is not.
            let peak = (from..to).all(|other| {
                other == at || lane[other] < here || (lane[other] == here && other > at)
            });
            if !peak {
                continue;
            }
            // ⚠ An echo's energy is its step and the two beside it: a read between two samples
            // can fall across a step's edge.
            let (near_from, near_to) = (at.saturating_sub(1), (at + 2).min(lane.len()));
            #[allow(clippy::cast_precision_loss)]
            let at_s = at as f64 * STEP_S;
            found.push(Echo {
                at_s,
                side,
                db: db_of(steps.sum(side, None, near_from, near_to)),
                bands_db: core::array::from_fn(|band| {
                    db_of(steps.sum(side, Some(band), near_from, near_to))
                }),
            });
        }
        if found.len() > MOST_ECHOES {
            found.sort_by(|a, b| b.db.total_cmp(&a.db));
            found.truncate(MOST_ECHOES);
            found.sort_by(|a, b| a.at_s.total_cmp(&b.at_s));
        }
        all.extend(found);
    }
    all
}

/// ⛔ The controls set aside for the drawing: the mix at its wettest, freeze and bypass off.
fn for_the_drawing(spec: &crate::device::DeviceSpec, values: &mut [f64]) {
    for (at, param) in spec.params.iter().enumerate() {
        let Some(value) = values.get_mut(at) else {
            break;
        };
        match param.id {
            "mix" => *value = param.max,
            "freeze" | "bypass" => *value = param.min,
            _ => {}
        }
    }
}

/// `device`'s answer to one hit, measured a step at a time, for at most `longest` seconds.
fn render(device: &mut dyn StockDevice, tempo_bpm: f64, longest: f64) -> Steps {
    let context = Context {
        sample_rate: RATE,
        tempo_bpm,
        rolling: true,
        ..Context::default()
    };
    let mut buffer = vec![0.0_f64; BLOCK * CHANNELS];
    // ── Warmed: smoothed controls arrive, lines settle ──
    let mut warmed = 0;
    while warmed < WARM {
        buffer.fill(0.0);
        device.process(&mut Block::split(&mut buffer, context));
        warmed += BLOCK;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let total = (longest * RATE) as usize;
    let mut splitters = [Splitter::new(), Splitter::new()];
    let mut steps = Steps::default();
    let mut step = [0.0_f64; CHANNELS];
    let mut step_bands = [[0.0_f64; 3]; CHANNELS];
    let mut in_step = 0;
    let mut done = 0;
    // ⚠ Stopped early once a whole second has stayed 90 dB under the loudest step.
    let mut quiet_steps = 0;
    let mut loudest = 0.0_f64;
    while done < total {
        buffer.fill(0.0);
        if done == 0 {
            buffer[0] = HIT;
            buffer[BLOCK] = HIT;
        }
        device.process(&mut Block::split(&mut buffer, context));
        for frame in 0..BLOCK {
            for side in 0..CHANNELS {
                let sample = buffer[side * BLOCK + frame];
                let sample = if sample.is_finite() { sample } else { 0.0 };
                step[side] = sample.mul_add(sample, step[side]);
                for (band, part) in splitters[side].split(sample).into_iter().enumerate() {
                    step_bands[side][band] = part.mul_add(part, step_bands[side][band]);
                }
            }
            in_step += 1;
            if in_step == STEP {
                for ((whole, bands), (energy, parts)) in steps
                    .whole
                    .iter_mut()
                    .zip(steps.bands.iter_mut())
                    .zip(step.iter().zip(step_bands.iter()))
                {
                    whole.push(*energy);
                    for (lane, part) in bands.iter_mut().zip(parts) {
                        lane.push(*part);
                    }
                }
                let now = step[0].max(step[1]);
                // ⚠ The loudest so far, kept as it goes: asking every step for it again was a
                // pass over every step before it, a millisecond at a time.
                let before = loudest;
                loudest = loudest.max(now);
                quiet_steps = if before > 0.0 && now < before * 1e-9 {
                    quiet_steps + 1
                } else {
                    0
                };
                step = [0.0; CHANNELS];
                step_bands = [[0.0; 3]; CHANNELS];
                in_step = 0;
            }
        }
        done += BLOCK;
        #[allow(clippy::cast_precision_loss)]
        if quiet_steps as f64 * STEP_S >= 1.0 {
            break;
        }
    }
    steps
}

/// ⛔⛔ **`type_id`'s picture** with `values` its stored controls (in panel order) at `tempo_bpm` —
/// `None` for a device the roster cannot build.
#[must_use]
pub fn time_picture(type_id: &str, values: &[f64], tempo_bpm: f64) -> Option<Picture> {
    let spec = registry::find(type_id)?;
    let mut values: Vec<f64> = values.iter().take(spec.params.len()).copied().collect();
    for_the_drawing(spec, &mut values);
    let tempo = if tempo_bpm.is_finite() && tempo_bpm > 0.0 {
        tempo_bpm
    } else {
        120.0
    };
    let longest = longest_s(type_id);
    let mut reverb = (type_id == "reverb").then(|| Reverb::new(spec));
    let mut built;
    let device: &mut dyn StockDevice = if let Some(reverb) = reverb.as_mut() {
        reverb
    } else {
        built = registry::build(type_id, RATE, BLOCK)?;
        built.as_mut()
    };
    device.prepare(RATE, BLOCK);
    for (at, value) in values.iter().enumerate() {
        device.set_param(at, *value);
    }
    device.settle();
    let steps = render(device, tempo, longest);
    let span_s = span_for(&steps, longest);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fine_steps = (FINE_S / STEP_S).round() as usize;
    let fine = core::array::from_fn(|side| binned(&steps, side, fine_steps, FINE_S));
    let coarse = core::array::from_fn(|side| binned(&steps, side, COARSE_BINS, span_s));
    let early = reverb.as_ref().map_or_else(Vec::new, |reverb| {
        let mut taps = [[(0.0, 0.0); EARLY_TAPS]; CHANNELS];
        let count = reverb.early_taps(&mut taps);
        let mut all: Vec<EarlyTap> = (0..CHANNELS)
            .flat_map(|side| {
                taps[side]
                    .iter()
                    .take(count)
                    .map(move |(at_s, gain)| EarlyTap {
                        at_s: *at_s,
                        db: (20.0 * (gain.abs()).max(1e-9).log10()).max(FLOOR_DB),
                        side,
                    })
            })
            .collect();
        all.sort_by(|a, b| a.at_s.total_cmp(&b.at_s));
        all
    });
    Some(Picture {
        span_s,
        fine,
        coarse,
        echoes: if echoes(type_id) {
            echoes_of(&steps)
        } else {
            Vec::new()
        },
        early,
    })
}

/// ⛔ **Where `Wavelyne Delay`'s live readings sit** (`StockDevice::readings`), as its face
/// reads them — held by `the_delay_reports_where_its_lines_are`.
pub mod delay_readings {
    /// Line 1's time now, seconds — the modulation in it.
    pub const LINE1_S: usize = 0;
    /// Line 2's.
    pub const LINE2_S: usize = 1;
    /// Line 1's feedback now, `0 ..= 2`.
    pub const FEED1: usize = 2;
    /// Line 2's.
    pub const FEED2: usize = 3;
    /// What the ducking takes off now, dB (≥ 0).
    pub const DUCK_DB: usize = 4;
    /// The input's peak this block, linear.
    pub const IN_PEAK: usize = 5;
    /// The echoes' peak this block, linear — before the mix.
    pub const ECHO_PEAK: usize = 6;
    /// 1 while frozen.
    pub const FROZEN: usize = 7;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index_of(type_id: &str, id: &str) -> usize {
        registry::find(type_id)
            .expect("on the roster")
            .params
            .iter()
            .position(|param| param.id == id)
            .unwrap_or_else(|| panic!("{type_id} has no {id}"))
    }

    fn defaults(type_id: &str) -> Vec<f64> {
        registry::find(type_id).expect("on the roster").defaults()
    }

    /// ⛔ **A delay's echoes are where its time puts them, each quieter by its feedback.**
    #[test]
    fn a_delays_echoes_fall_on_its_time_by_its_feedback() {
        let mut values = defaults("delay");
        values[index_of("delay", "time")] = 250.0;
        values[index_of("delay", "sync")] = 0.0;
        values[index_of("delay", "feedback")] = 50.0;
        let picture = time_picture("delay", &values, 120.0).expect("a picture");
        let left: Vec<&Echo> = picture
            .echoes
            .iter()
            .filter(|echo| echo.side == 0)
            .collect();
        assert!(left.len() >= 4, "{left:?}");
        for (n, echo) in left.iter().take(4).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let expected = 0.25 * (n + 1) as f64;
            assert!(
                (echo.at_s - expected).abs() <= 0.002,
                "echo {n} at {:.4} s, not {expected} s: {left:?}",
                echo.at_s
            );
        }
        // ⚠ Half the feedback: each echo about 6 dB under the one before.
        for pair in left.windows(2).take(3) {
            let fall = pair[0].db - pair[1].db;
            assert!((fall - 6.02).abs() < 1.0, "fell {fall:.2} dB: {left:?}");
        }
    }

    /// ⛔ **The filter in the loop is in the picture**: with a high cut the echoes lose their top.
    #[test]
    fn a_high_cut_in_the_loop_takes_each_echoes_top_away() {
        let mut values = defaults("delay");
        values[index_of("delay", "time")] = 200.0;
        values[index_of("delay", "sync")] = 0.0;
        values[index_of("delay", "feedback")] = 70.0;
        values[index_of("delay", "high_cut")] = 1_500.0;
        let picture = time_picture("delay", &values, 120.0).expect("a picture");
        let left: Vec<&Echo> = picture
            .echoes
            .iter()
            .filter(|echo| echo.side == 0)
            .collect();
        let tilt = |echo: &Echo| echo.bands_db[2] - echo.bands_db[1];
        assert!(left.len() >= 3, "{left:?}");
        assert!(
            tilt(left[2]) < tilt(left[0]) - 6.0,
            "the third echo is no darker than the first: {left:?}"
        );
    }

    /// ⛔ **A reverb's picture is its tail**: a longer Decay draws a longer span, a darker
    /// Damping a high band that falls first, and its early taps arrive after the pre-delay.
    #[test]
    fn a_reverbs_picture_is_its_decay_its_damping_and_its_walls() {
        let mut short = defaults("reverb");
        short[index_of("reverb", "decay")] = 0.6;
        let mut long = short.clone();
        long[index_of("reverb", "decay")] = 4.0;
        let short_picture = time_picture("reverb", &short, 120.0).expect("a picture");
        let long_picture = time_picture("reverb", &long, 120.0).expect("a picture");
        assert!(
            long_picture.span_s > short_picture.span_s,
            "{} s against {} s",
            long_picture.span_s,
            short_picture.span_s
        );
        // ⚠ Damped: the high band falls away faster than the middle.
        let mut damped = long.clone();
        damped[index_of("reverb", "damping")] = 1_500.0;
        let picture = time_picture("reverb", &damped, 120.0).expect("a picture");
        let late = COARSE_BINS / 2;
        let gap = picture.coarse[0].mid[late] - picture.coarse[0].high[late];
        let early_gap = picture.coarse[0].mid[4] - picture.coarse[0].high[4];
        assert!(
            gap > early_gap + 6.0,
            "late gap {gap:.1} dB, early {early_gap:.1} dB"
        );
        // ⛔ The walls: in a mode with early reflections (Live Room; Grand Hall has none), each
        // arrives after the pre-delay.
        let mut walls = defaults("reverb");
        walls[index_of("reverb", "mode")] = 3.0;
        walls[index_of("reverb", "early_level")] = 0.0;
        walls[index_of("reverb", "predelay")] = 40.0;
        let picture = time_picture("reverb", &walls, 120.0).expect("a picture");
        assert!(!picture.early.is_empty(), "no early taps");
        assert!(
            picture.early.iter().all(|tap| tap.at_s >= 0.040 - 1e-9),
            "{:?}",
            picture.early
        );
    }

    /// ⛔ **Frozen draws the space it holds, not nothing** — and the mix is the drawing's own.
    #[test]
    fn freeze_and_a_dry_mix_still_draw_the_space() {
        let mut values = defaults("reverb");
        values[index_of("reverb", "freeze")] = 1.0;
        values[index_of("reverb", "mix")] = 0.0;
        let picture = time_picture("reverb", &values, 120.0).expect("a picture");
        let loudest = picture.coarse[0]
            .mid
            .iter()
            .copied()
            .fold(FLOOR_DB, f64::max);
        assert!(loudest > -60.0, "the tail is not drawn: {loudest:.1} dB");
    }

    /// ⛔ Not a device on the roster: no picture.
    #[test]
    fn a_device_off_the_roster_has_no_picture() {
        assert!(time_picture("no such device", &[], 120.0).is_none());
    }

    /// ⛔ **The delay's live readings sit where its face reads them**: each line's time and
    /// feedback, the input's and the echoes' peaks, the freeze.
    #[test]
    fn the_delay_reports_where_its_lines_are() {
        let mut device = registry::build("delay", RATE, BLOCK).expect("built");
        device.set_param(index_of("delay", "time"), 300.0);
        device.set_param(index_of("delay", "sync"), 0.0);
        device.set_param(index_of("delay", "feedback"), 50.0);
        device.set_param(index_of("delay", "link"), 0.0);
        device.set_param(index_of("delay", "time2"), 450.0);
        device.set_param(index_of("delay", "sync2"), 0.0);
        device.settle();
        let context = Context {
            sample_rate: RATE,
            ..Context::default()
        };
        let mut buffer = vec![0.0_f64; BLOCK * CHANNELS];
        let mut readings = [0.0_f32; crate::device::READINGS];
        // ⚠ A second of a steady tone, so the echoes are heard.
        for block in 0..96 {
            for frame in 0..BLOCK {
                #[allow(clippy::cast_precision_loss)]
                let t = (block * BLOCK + frame) as f64 / RATE;
                let sample = 0.25 * (core::f64::consts::TAU * 220.0 * t).sin();
                buffer[frame] = sample;
                buffer[BLOCK + frame] = sample;
            }
            device.process(&mut Block::split(&mut buffer, context));
        }
        assert!(device.readings(&mut readings), "the delay reports readings");
        let seen = readings;
        let at = |slot: usize| f64::from(seen[slot]);
        assert!((at(delay_readings::LINE1_S) - 0.3).abs() < 1e-3, "{seen:?}");
        assert!(
            (at(delay_readings::LINE2_S) - 0.45).abs() < 1e-3,
            "{seen:?}"
        );
        assert!(at(delay_readings::FEED1) > 0.0, "{seen:?}");
        assert!(
            (at(delay_readings::IN_PEAK) - 0.25).abs() < 0.01,
            "{seen:?}"
        );
        assert!(at(delay_readings::ECHO_PEAK) > 0.05, "{seen:?}");
        assert!(at(delay_readings::FROZEN).abs() < f64::EPSILON, "{seen:?}");
        device.set_param(index_of("delay", "freeze"), 1.0);
        device.process(&mut Block::split(&mut buffer, context));
        assert!(device.readings(&mut readings));
        assert!(
            (f64::from(readings[delay_readings::FROZEN]) - 1.0).abs() < f64::EPSILON,
            "{readings:?}"
        );
    }
}
