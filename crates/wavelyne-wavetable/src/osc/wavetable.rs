//! ⛔⛔ **The wavetable kind** (TASK-661, TASK-662): every unison copy a phase through the table,
//! read band-limited between two frames, through the two warp slots, and — at 2× or 4×, or
//! whenever a sync warp asks (D9) — summed at the high rate and brought down by the half-band
//! decimator.
//!
//! ⚠ **Two loops, one result.** With no warp and no oversampling — most of a patch's voices —
//! the plain loop reads and adds, nothing else. Everything else takes the warped loop. The two
//! agree to the bit on a plain read (`the_plain_and_the_warped_loops_agree`).

use crate::halfband::Decimator;
use crate::noise::Random;
use crate::table::{level_for, read4, View};
use crate::unison::Layout;
use crate::warp::{self, Stage, Warp};
use crate::{MAX_UNISON, TICK};

use super::{OscFrame, OscKind, Start, WarpSlot};

/// The most a segment is oversampled.
const MAX_FACTOR: usize = 4;

/// One voice's state.
#[derive(Clone, Debug)]
struct Voice {
    /// Each copy's phase, in cycles.
    phase: [f64; MAX_UNISON],
    /// Each copy's last output, at the high rate — the "Self" source.
    last: [f64; MAX_UNISON],
    /// Each warp slot's filter state, per copy.
    filters: [[f64; MAX_UNISON]; 2],
    /// Each warp slot's source, its last value — what the high rate interpolates from.
    source_last: [f64; 2],
    /// Left and right, down from the high rate.
    decimators: [Decimator; 2],
}

impl Voice {
    fn new() -> Self {
        Self {
            phase: [0.0; MAX_UNISON],
            last: [0.0; MAX_UNISON],
            filters: [[0.0; MAX_UNISON]; 2],
            source_last: [0.0; 2],
            decimators: [Decimator::new(), Decimator::new()],
        }
    }

    fn clear(&mut self) {
        self.last = [0.0; MAX_UNISON];
        self.filters = [[0.0; MAX_UNISON]; 2];
        self.source_last = [0.0; 2];
        for decimator in &mut self.decimators {
            decimator.reset();
        }
    }
}

/// ⛔ The wavetable kind, for every voice of one oscillator. Also the sub oscillator.
#[derive(Debug, Default)]
pub struct WavetableOsc {
    /// One state per voice.
    voices: Vec<Voice>,
    /// The high-rate sum of every copy, left.
    high_left: Vec<f64>,
    /// And right.
    high_right: Vec<f64>,
    /// The sample rate.
    rate: f64,
}

/// ⛔ A copy's start phase: `phase`, plus `random` of a draw from `seed`.
#[must_use]
pub fn start_phase(phase: f64, random: f64, seed: u64, copy: usize) -> f64 {
    let mut draw = Random::new(seed ^ (copy as u64).wrapping_mul(0xA24B_AED4_963E_E407));
    let moved = random.clamp(0.0, 1.0).mul_add(draw.unit(), phase);
    moved - moved.floor()
}

/// Wrap a phase into `0 ..< 1` after one step.
///
/// ⚠ An ordinary step is under a cycle, and one cycle added or taken is the whole wrap. ⛔ Gemini's
/// review, B-19: a step can pass a cycle (a high pitch, steep or through-zero FM), and that phase
/// goes to [`inside`] (its fraction; nothing that is not a number), never out of the cycle.
#[inline]
fn wrap(phase: f64) -> f64 {
    if (1.0..2.0).contains(&phase) {
        phase - 1.0
    } else if (-1.0..0.0).contains(&phase) {
        phase + 1.0
    } else {
        inside(phase)
    }
}

/// A phase into `0 ..= 1` before a four-copy read (which reads only there): a number outside it
/// wrapped, anything not a number from the start.
#[inline]
fn inside(phase: f64) -> f64 {
    if (0.0..1.0).contains(&phase) {
        phase
    } else if phase.is_finite() {
        crate::warp::fraction(phase)
    } else {
        0.0
    }
}

/// A silent copy's phase moved through the segment (above the Nyquist frequency, it reads
/// nothing but keeps its place).
fn advance(mut phase: f64, steps: &[f64], ratio: f64) -> f64 {
    for step in steps {
        phase = wrap(phase + step * ratio);
    }
    phase
}

/// ⛔ One copy of the plain path, read through `view_at(i)` at each sample `i` of the segment.
fn read_one<'t>(
    state: &mut Voice,
    layout: &Layout,
    copy: usize,
    view_at: impl Fn(usize) -> View<'t>,
    steps: &[f64],
    left: &mut [f64],
    right: &mut [f64],
) {
    let ratio = layout.ratio[copy];
    let (gl, gr) = (layout.left[copy], layout.right[copy]);
    let mut phase = state.phase[copy];
    let mut y = 0.0;
    for (i, ((step, l), r)) in steps
        .iter()
        .zip(left.iter_mut())
        .zip(right.iter_mut())
        .enumerate()
    {
        y = view_at(i).read(phase);
        *l += y * gl;
        *r += y * gr;
        phase = wrap(phase + step * ratio);
    }
    state.phase[copy] = phase;
    state.last[copy] = y;
}

/// ⛔⛔ **Four copies of the plain path read at once** ([`read4`], TASK-675), through
/// `views_at(i)` at each sample `i`: the same values [`read_one`] makes for each, summed into
/// each sample in the same order of copies.
fn read_quad<'t>(
    state: &mut Voice,
    layout: &Layout,
    copies: [usize; 4],
    views_at: impl Fn(usize) -> [View<'t>; 4],
    steps: &[f64],
    left: &mut [f64],
    right: &mut [f64],
) {
    let ratios = copies.map(|copy| layout.ratio[copy]);
    let lefts = copies.map(|copy| layout.left[copy]);
    let rights = copies.map(|copy| layout.right[copy]);
    let mut phases = copies.map(|copy| inside(state.phase[copy]));
    let mut y = [0.0_f32; 4];
    for (i, ((step, l), r)) in steps
        .iter()
        .zip(left.iter_mut())
        .zip(right.iter_mut())
        .enumerate()
    {
        y = read4(&views_at(i), &phases);
        for ((((value, gl), gr), phase), ratio) in y
            .iter()
            .zip(&lefts)
            .zip(&rights)
            .zip(&mut phases)
            .zip(&ratios)
        {
            let value = f64::from(*value);
            *l += value * gl;
            *r += value * gr;
            *phase = wrap(*phase + step * ratio);
        }
    }
    for ((copy, phase), value) in copies.into_iter().zip(phases).zip(y) {
        state.phase[copy] = phase;
        state.last[copy] = f64::from(value);
    }
}

/// The fastest the table is swept under `slot`, at either end of the TICK — never the
/// segment's, so the level chosen is the same however the host cut the stream.
fn slot_factor(slot: &WarpSlot, spread: f64) -> f64 {
    let first = (slot.amount.at(0) + spread).clamp(0.0, 1.0);
    let last = (slot.amount.at(TICK - 1) + spread).clamp(0.0, 1.0);
    warp::rate_factor(slot.warp, first).max(warp::rate_factor(slot.warp, last))
}

impl OscKind for WavetableOsc {
    fn prepare(&mut self, rate: f64, voices: usize) {
        self.rate = rate;
        self.voices = (0..voices).map(|_| Voice::new()).collect();
        self.high_left = vec![0.0; TICK * MAX_FACTOR];
        self.high_right = vec![0.0; TICK * MAX_FACTOR];
    }

    fn reset(&mut self) {
        for voice in &mut self.voices {
            voice.phase = [0.0; MAX_UNISON];
            voice.clear();
        }
    }

    fn start(&mut self, voice: usize, start: &Start) {
        let Some(state) = self.voices.get_mut(voice) else {
            return;
        };
        if start.restart {
            for (copy, phase) in state.phase.iter_mut().enumerate() {
                *phase = start_phase(start.phase, start.random_phase, start.seed, copy);
            }
            state.clear();
        }
    }

    #[allow(clippy::too_many_lines)]
    fn render(&mut self, voice: usize, frame: &OscFrame<'_>, left: &mut [f64], right: &mut [f64]) {
        let Some(table) = frame.table else {
            return;
        };
        let Some(state) = self.voices.get_mut(voice) else {
            return;
        };
        let frames = left.len().min(right.len()).min(TICK);
        if frames == 0 {
            return;
        }
        let factor = match frame.factor {
            0 | 1 => 1,
            2 | 3 => 2,
            _ => MAX_FACTOR,
        };
        let [w1, w2] = frame.warps;
        let plain = w1.warp == Warp::Off && w2.warp == Warp::Off && factor == 1;
        let offset = frame.offset;
        let layout = frame.unison;
        let moving = frame.position.step != 0.0;
        let increments_at = |i: usize| frame.increment.at(offset + i);
        // ⛔ The mip level is chosen from the TICK's ends, not the segment's: a segment ends
        // wherever the host's block does, and a level that flipped there would make the sound
        // depend on the block size.
        let first_rate = frame
            .increment
            .at(0)
            .abs()
            .max(frame.increment.at(TICK - 1).abs());

        if plain {
            // ⛔ The fundamental's increments once a segment, for every copy (TASK-675): the
            // values `Ramp::at` gives, so each copy's phase moves as it did read sample by sample.
            let mut steps = [0.0_f64; TICK];
            for (i, step) in steps.iter_mut().take(frames).enumerate() {
                let increment = increments_at(i);
                // ⚠ Never a step that is not a number: a phase it reached would stay one.
                *step = if increment.is_finite() {
                    increment
                } else {
                    0.0
                };
            }
            let steps = &steps[..frames];
            // ⚠ Every copy that reads is read four at once, the last few one by one, in the same
            // order of copies — so every sample of `left` and `right` is summed copy by copy as it
            // always was. A still position's views are taken once a segment; a moving one's, a
            // sample at a time (the frames it falls between, and how far).
            let mut lanes = [(0_usize, 0_usize); MAX_UNISON];
            let mut count = 0;
            for copy in 0..layout.copies {
                if let Some(level) = level_for(first_rate * layout.ratio[copy]) {
                    lanes[count] = (copy, level);
                    count += 1;
                } else {
                    state.phase[copy] = advance(state.phase[copy], steps, layout.ratio[copy]);
                    state.last[copy] = 0.0;
                }
            }
            let start = frame.position.at(offset);
            let view_at = |copy: usize, level: usize, i: usize| {
                let position = if moving {
                    frame.position.at(offset + i)
                } else {
                    start
                };
                let (a, b, mix) =
                    table.frames_at((position + layout.position[copy]).clamp(0.0, 1.0));
                table.view(level, a, b, mix).unwrap_or(View::SILENT)
            };
            let mut quads = lanes[..count].chunks_exact(4);
            for quad in &mut quads {
                let copies: [usize; 4] = std::array::from_fn(|lane| quad[lane].0);
                let levels: [usize; 4] = std::array::from_fn(|lane| quad[lane].1);
                let at = |i: usize| {
                    let views: [View<'_>; 4] =
                        std::array::from_fn(|lane| view_at(copies[lane], levels[lane], i));
                    views
                };
                if moving {
                    read_quad(state, layout, copies, at, steps, left, right);
                } else {
                    let views = at(0);
                    read_quad(state, layout, copies, |_| views, steps, left, right);
                }
            }
            for &(copy, level) in quads.remainder() {
                if moving {
                    read_one(
                        state,
                        layout,
                        copy,
                        |i| view_at(copy, level, i),
                        steps,
                        left,
                        right,
                    );
                } else {
                    let view = view_at(copy, level, 0);
                    read_one(state, layout, copy, |_| view, steps, left, right);
                }
            }
            return;
        }

        let high = frames * factor;
        let (Some(high_left), Some(high_right)) = (
            self.high_left.get_mut(..high),
            self.high_right.get_mut(..high),
        ) else {
            return;
        };
        high_left.fill(0.0);
        high_right.fill(0.0);
        let filter_rate = self.rate * factor as f64;
        let warps = [w1, w2];
        let sources = frame.sources;
        let source_at = |slot: usize, i: usize, last: f64| -> f64 {
            if warps[slot].warp.takes_source() {
                sources[slot].get(i).copied().unwrap_or(last)
            } else {
                0.0
            }
        };

        for copy in 0..layout.copies {
            let ratio = layout.ratio[copy];
            let (gl, gr) = (layout.left[copy], layout.right[copy]);
            let shift = layout.position[copy];
            let spread = layout.warp[copy];
            let rate = first_rate
                * ratio
                * slot_factor(&w1, spread).max(1.0)
                * slot_factor(&w2, spread).max(1.0)
                / factor as f64;
            let level = level_for(rate);
            let coefficients = warps.map(|slot| {
                if slot.warp.stage() == Stage::Filter {
                    let amount = (slot.amount.at(0) + spread).clamp(0.0, 1.0);
                    warp::filter_coefficient(slot.warp, amount, filter_rate)
                } else {
                    0.0
                }
            });
            let fixed = table.frames_at((frame.position.at(offset) + shift).clamp(0.0, 1.0));
            let still = match level {
                Some(level) if !moving => table.view(level, fixed.0, fixed.1, fixed.2),
                _ => None,
            };
            let mut phase = state.phase[copy];
            let mut last = state.last[copy];
            let mut previous = state.source_last;
            for i in 0..frames {
                let at = offset + i;
                let amounts = [
                    (w1.amount.at(at) + spread).clamp(0.0, 1.0),
                    (w2.amount.at(at) + spread).clamp(0.0, 1.0),
                ];
                let now = [
                    if w1.warp.takes_source() && sources[0].is_empty() {
                        last
                    } else {
                        source_at(0, i, previous[0])
                    },
                    if w2.warp.takes_source() && sources[1].is_empty() {
                        last
                    } else {
                        source_at(1, i, previous[1])
                    },
                ];
                let mut increment = increments_at(i) * ratio;
                increment = warp::increment(w1.warp, increment, amounts[0], now[0]);
                increment = warp::increment(w2.warp, increment, amounts[1], now[1]);
                let step = increment / factor as f64;
                let (a, b, mix) = if moving {
                    table.frames_at((frame.position.at(at) + shift).clamp(0.0, 1.0))
                } else {
                    fixed
                };
                for k in 0..factor {
                    // ⚠ The sources move between their base-rate samples in a straight line.
                    let along = (k + 1) as f64 / factor as f64;
                    let source = [
                        (now[0] - previous[0]) * along + previous[0],
                        (now[1] - previous[1]) * along + previous[1],
                    ];
                    let theta = phase;
                    let moved = warp::phase(w1.warp, theta, amounts[0], source[0]);
                    let moved = warp::phase(w2.warp, moved, amounts[1], source[1]);
                    let mut y = match level {
                        Some(level) => {
                            let read = |t: f64| match still {
                                Some(view) => view.read(t),
                                None => table.read(level, a, b, mix, t),
                            };
                            let inner = |t: f64| warp::second_read(w2.warp, t, amounts[1], read);
                            warp::second_read(w1.warp, moved, amounts[0], inner)
                        }
                        None => 0.0,
                    };
                    for slot in 0..2 {
                        let kind = warps[slot].warp;
                        match kind.stage() {
                            Stage::Amplitude => {
                                y = warp::amplitude_drawn(
                                    kind,
                                    y,
                                    theta,
                                    amounts[slot],
                                    source[slot],
                                    frame.curves[slot],
                                );
                            }
                            Stage::Filter => {
                                y = warp::filter(
                                    kind,
                                    y,
                                    coefficients[slot],
                                    &mut state.filters[slot][copy],
                                );
                            }
                            Stage::Phase if kind == Warp::SoftSync => {
                                y = warp::amplitude(kind, y, theta, amounts[slot], source[slot]);
                            }
                            _ => {}
                        }
                    }
                    if !y.is_finite() {
                        y = 0.0;
                    }
                    let index = i * factor + k;
                    high_left[index] += y * gl;
                    high_right[index] += y * gr;
                    last = y;
                    phase = wrap(phase + step);
                }
                previous = now;
            }
            state.phase[copy] = phase;
            state.last[copy] = last;
            if copy + 1 == layout.copies {
                state.source_last = previous;
            }
        }
        for i in 0..frames {
            let span = i * factor..(i + 1) * factor;
            left[i] += state.decimators[0].take(&high_left[span.clone()], factor);
            right[i] += state.decimators[1].take(&high_right[span], factor);
        }
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osc::Ramp;

    /// ⛔ Gemini's review (2026-12-01), B-19: one subtraction wrapped a phase only when a step was
    /// under a cycle; a higher one (a high pitch, steep or through-zero FM) left it outside
    /// `0 ..< 1` and climbing, for every warp after it to read.
    #[test]
    fn a_step_past_one_cycle_still_wraps_into_the_cycle() {
        for (phase, wrapped) in [
            (2.5, 0.5),
            (7.25, 0.25),
            (-2.25, 0.75),
            (-0.5, 0.5),
            (1.5, 0.5),
        ] {
            assert!(
                (wrap(phase) - wrapped).abs() < 1e-12,
                "{phase} wrapped to {}",
                wrap(phase)
            );
        }
        assert_eq!(wrap(f64::NAN), 0.0);
        assert_eq!(wrap(f64::INFINITY), 0.0);
        assert_eq!(wrap(0.25), 0.25);
    }
    use crate::table::{build, factory, Harmonics, Normalise, Wavetable};
    use crate::testing::{amplitude_at, TestFourier};
    use crate::unison::{Layout, Settings};
    use crate::warp::CurveTable;
    use core::f64::consts::TAU;

    fn sine() -> Wavetable {
        build(
            &[Harmonics::sines(|h| if h == 1 { 1.0 } else { 0.0 })],
            Normalise::None,
            &mut TestFourier,
        )
    }

    fn render(
        osc: &mut WavetableOsc,
        table: &Wavetable,
        hz: f64,
        warps: [WarpSlot; 2],
        sources: [&[f64]; 2],
        factor: usize,
        frames: usize,
    ) -> Vec<f64> {
        render_with(osc, table, hz, warps, sources, [None, None], factor, frames)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_with(
        osc: &mut WavetableOsc,
        table: &Wavetable,
        hz: f64,
        warps: [WarpSlot; 2],
        sources: [&[f64]; 2],
        curves: [Option<&CurveTable>; 2],
        factor: usize,
        frames: usize,
    ) -> Vec<f64> {
        let layout = Layout::default();
        let mut out = Vec::with_capacity(frames);
        let mut at = 0;
        while at < frames {
            let take = TICK.min(frames - at);
            let mut left = vec![0.0; take];
            let mut right = vec![0.0; take];
            let sliced = sources.map(|s| if s.is_empty() { s } else { &s[at..at + take] });
            let frame = OscFrame {
                rate: 48_000.0,
                offset: 0,
                increment: Ramp::hold(hz / 48_000.0),
                position: Ramp::hold(0.0),
                warps,
                sources: sliced,
                curves,
                unison: &layout,
                factor,
                table: Some(table),
                controls: &[],
                held: true,
                tempo_bpm: 120.0,
            };
            osc.render(0, &frame, &mut left, &mut right);
            out.extend_from_slice(&left);
            at += take;
        }
        out
    }

    fn fresh() -> WavetableOsc {
        let mut osc = WavetableOsc::default();
        osc.prepare(48_000.0, 2);
        osc.start(
            0,
            &Start {
                restart: true,
                phase: 0.0,
                random_phase: 0.0,
                seed: 0,
                note: 60,
                velocity: 1.0,
            },
        );
        osc
    }

    #[test]
    fn a_sine_table_plays_a_sine_at_the_note() {
        let table = sine();
        let mut osc = fresh();
        let out = render(
            &mut osc,
            &table,
            440.0,
            [WarpSlot::default(); 2],
            [&[], &[]],
            1,
            4_800,
        );
        for (n, value) in out.iter().enumerate() {
            let want = (TAU * 440.0 * n as f64 / 48_000.0).sin();
            assert!((value - want).abs() < 1e-5, "{n}: {value} {want}");
        }
    }

    /// ⛔⛔ **A slot's drawn Curve Map is what the oscillator plays** (TASK-674): a curve drawn
    /// as `y → −y` turns the sine over exactly, at full amount; the same slot with nothing
    /// drawn plays the fixed S-curve, which is no sine turned over.
    #[test]
    fn a_drawn_curve_map_reaches_the_read() {
        use crate::modulation::shape::{Point, Shape};
        let table = sine();
        let turned = CurveTable::from_shape(
            &Shape::new(vec![Point::at(0.0, 1.0), Point::at(1.0, -1.0)]).expect("sound"),
        )
        .expect("drawn");
        let slot = WarpSlot {
            warp: Warp::CurveMap,
            amount: Ramp::hold(1.0),
        };
        let warps = [slot, WarpSlot::default()];
        let plain = render(
            &mut fresh(),
            &table,
            440.0,
            [WarpSlot::default(); 2],
            [&[], &[]],
            1,
            2_400,
        );
        let drawn = render_with(
            &mut fresh(),
            &table,
            440.0,
            warps,
            [&[], &[]],
            [Some(&turned), None],
            1,
            2_400,
        );
        for (n, (a, b)) in plain.iter().zip(&drawn).enumerate() {
            assert!((a + b).abs() < 1e-5, "{n}: {a} {b}");
        }
        let fixed = render(&mut fresh(), &table, 440.0, warps, [&[], &[]], 1, 2_400);
        let far = plain
            .iter()
            .zip(&fixed)
            .map(|(a, b)| (a + b).abs())
            .fold(0.0_f64, f64::max);
        assert!(far > 0.5, "the fixed S-curve is no sine turned over: {far}");
    }

    #[test]
    fn the_plain_and_the_warped_loops_agree() {
        // ⚠ A warp at no amount takes the warped loop and must read as the plain one.
        let table = factory::make(0, &mut TestFourier).expect("the saw");
        let plain = render(
            &mut fresh(),
            &table,
            330.0,
            [WarpSlot::default(); 2],
            [&[], &[]],
            1,
            3_000,
        );
        let slot = WarpSlot {
            warp: Warp::BendIn,
            amount: Ramp::hold(0.0),
        };
        let warped = render(
            &mut fresh(),
            &table,
            330.0,
            [slot, WarpSlot::default()],
            [&[], &[]],
            1,
            3_000,
        );
        for (a, b) in plain.iter().zip(&warped) {
            assert!((a - b).abs() < 1e-12);
        }
    }

    /// ⛔ TASK-675: the plain path reads its copies four at once (and the last few one by one);
    /// the warped loop, at no amount, reads every copy alone. Sixteen copies and seven, detuned,
    /// spread across the stereo field and a 32-frame table, its position still or moving, sound
    /// the same either way.
    #[test]
    fn copies_read_four_at_once_sound_as_copies_read_one_by_one() {
        let table = factory::make(4, &mut TestFourier).expect("a sweep");
        let moving = Ramp {
            origin: 0.2,
            step: 0.003,
        };
        for (copies, position) in [
            (16, Ramp::hold(0.4)),
            (7, Ramp::hold(0.4)),
            (16, moving),
            (7, moving),
        ] {
            let layout = Layout::new(
                &Settings {
                    copies,
                    detune: 0.4,
                    blend: 0.8,
                    width: 1.0,
                    position_spread: 0.5,
                    ..Settings::default()
                },
                &[0.0; MAX_UNISON],
            );
            let render = |warps: [WarpSlot; 2]| -> Vec<f64> {
                let mut osc = fresh();
                let mut out = Vec::new();
                for _ in 0..100 {
                    let (mut left, mut right) = (vec![0.0; TICK], vec![0.0; TICK]);
                    let frame = OscFrame {
                        rate: 48_000.0,
                        offset: 0,
                        increment: Ramp::hold(196.0 / 48_000.0),
                        position,
                        warps,
                        sources: [&[], &[]],
                        curves: [None, None],
                        unison: &layout,
                        factor: 1,
                        table: Some(&table),
                        controls: &[],
                        held: true,
                        tempo_bpm: 120.0,
                    };
                    osc.render(0, &frame, &mut left, &mut right);
                    out.extend(left.iter().zip(&right).flat_map(|(l, r)| [*l, *r]));
                }
                out
            };
            let plain = render([WarpSlot::default(); 2]);
            let one_by_one = render([
                WarpSlot {
                    warp: Warp::BendIn,
                    amount: Ramp::hold(0.0),
                },
                WarpSlot::default(),
            ]);
            assert!(plain.iter().any(|x| x.abs() > 0.1), "{copies}: it sounds");
            for (n, (a, b)) in plain.iter().zip(&one_by_one).enumerate() {
                assert!((a - b).abs() < 1e-12, "{copies} copies, {n}: {a} {b}");
            }
        }
    }

    #[test]
    fn phase_modulation_from_a_source_is_the_textbook_formula() {
        // ⛔ TASK-662's Verify, through the oscillator: a sine carrier at 440 Hz phase-modulated
        // by a sine source at 110 Hz, against sin(2π·440t + 2π·d·s(t)).
        let table = sine();
        let frames = 4_800;
        let source: Vec<f64> = (0..frames)
            .map(|n| (TAU * 110.0 * n as f64 / 48_000.0).sin())
            .collect();
        let slot = WarpSlot {
            warp: Warp::PhaseMod,
            amount: Ramp::hold(0.25),
        };
        let out = render(
            &mut fresh(),
            &table,
            440.0,
            [slot, WarpSlot::default()],
            [&source, &[]],
            1,
            frames,
        );
        for (n, value) in out.iter().enumerate() {
            let t = n as f64 / 48_000.0;
            let want = (TAU * 440.0 * t + TAU * warp::PM_DEPTH * 0.25 * source[n]).sin();
            assert!((value - want).abs() < 1e-4, "{n}: {value} {want}");
        }
    }

    #[test]
    fn linear_fm_moves_the_frequency_with_its_source() {
        // A constant source of +0.5 at amount 0.5 is a steady frequency of 440·(1 + 4·0.25).
        let table = sine();
        let frames = 9_600;
        let source = vec![0.5; frames];
        let slot = WarpSlot {
            warp: Warp::FmLinear,
            amount: Ramp::hold(0.5),
        };
        let out = render(
            &mut fresh(),
            &table,
            440.0,
            [slot, WarpSlot::default()],
            [&source, &[]],
            1,
            frames,
        );
        assert!(amplitude_at(&out, 880.0, 48_000.0) > 0.9);
        assert!(amplitude_at(&out, 440.0, 48_000.0) < 0.01);
    }

    #[test]
    fn ring_modulation_makes_the_sum_and_the_difference() {
        let table = sine();
        let frames = 9_600;
        let source: Vec<f64> = (0..frames)
            .map(|n| (TAU * 100.0 * n as f64 / 48_000.0).sin())
            .collect();
        let slot = WarpSlot {
            warp: Warp::RingMod,
            amount: Ramp::hold(1.0),
        };
        let out = render(
            &mut fresh(),
            &table,
            1_000.0,
            [slot, WarpSlot::default()],
            [&source, &[]],
            1,
            frames,
        );
        assert!((amplitude_at(&out, 900.0, 48_000.0) - 0.5).abs() < 0.02);
        assert!((amplitude_at(&out, 1_100.0, 48_000.0) - 0.5).abs() < 0.02);
        assert!(amplitude_at(&out, 1_000.0, 48_000.0) < 0.01);
    }

    #[test]
    fn oversampled_sync_is_the_synced_read_brought_down() {
        // ⛔ D9: at 2× the synced saw is the plain synced read low-passed by the half-band —
        // its low harmonics land where the synced phase puts them.
        let table = sine();
        let slot = WarpSlot {
            warp: Warp::HardSync,
            amount: Ramp::hold(0.25),
        };
        let out = render(
            &mut fresh(),
            &table,
            200.0,
            [slot, WarpSlot::default()],
            [&[], &[]],
            2,
            19_200,
        );
        // A sine synced at ratio 2 is a full sine twice per cycle: all its energy at 400 Hz.
        assert!(amplitude_at(&out[4_800..], 400.0, 48_000.0) > 0.95);
        assert!(amplitude_at(&out[4_800..], 200.0, 48_000.0) < 0.01);
    }

    #[test]
    fn unison_copies_detune_around_the_note() {
        let table = sine();
        let mut osc = fresh();
        let layout = Layout::new(
            &Settings {
                copies: 2,
                detune: 1.0,
                blend: 1.0,
                width: 0.0,
                ..Settings::default()
            },
            &[0.0; MAX_UNISON],
        );
        let frames = 48_000;
        let mut out = Vec::with_capacity(frames);
        for at in (0..frames).step_by(TICK) {
            let mut left = vec![0.0; TICK];
            let mut right = vec![0.0; TICK];
            let frame = OscFrame {
                rate: 48_000.0,
                offset: 0,
                increment: Ramp::hold(440.0 / 48_000.0),
                position: Ramp::hold(0.0),
                warps: [WarpSlot::default(); 2],
                sources: [&[], &[]],
                curves: [None, None],
                unison: &layout,
                factor: 1,
                table: Some(&table),
                controls: &[],
                held: true,
                tempo_bpm: 120.0,
            };
            osc.render(0, &frame, &mut left, &mut right);
            out.extend_from_slice(&left);
            let _ = at;
        }
        let low = 440.0 * (-1.0_f64 / 12.0).exp2();
        let high = 440.0 * (1.0_f64 / 12.0).exp2();
        assert!(amplitude_at(&out, low, 48_000.0) > 0.6);
        assert!(amplitude_at(&out, high, 48_000.0) > 0.6);
        assert!(amplitude_at(&out, 440.0, 48_000.0) < 0.1);
    }

    #[test]
    fn a_note_past_nyquist_is_silent_rather_than_aliased() {
        let table = sine();
        let out = render(
            &mut fresh(),
            &table,
            30_000.0,
            [WarpSlot::default(); 2],
            [&[], &[]],
            1,
            512,
        );
        assert!(out.iter().all(|x| *x == 0.0));
    }
}
