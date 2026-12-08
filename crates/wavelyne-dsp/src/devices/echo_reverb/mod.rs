//! ⛔⛔ **`Wavelyne Echo Reverb`** — Phase M13, TASK-651 (`build-prompts-guide.md` § F-43):
//! echoes that turn into reverb, and reverbs that never end.
//!
//! ▶ **One network, never a second.** Sixteen lines of the crate's own feedback delay network
//! (`crate::fdn`), each reaching two seconds ([`Fdn::with_reach`]), wired per mode
//! ([`modes`]) and run through [`Fdn::process_with`]. Around it:
//!
//! | in front | in the loop | after |
//! |---|---|---|
//! | Mono Input, Input Mute and Freeze's gate, the pre-delay and its echoes, a mode's diffusers | the decay gains (`fdn`), a mode's cuts, Colour, Shimmer, the limiter | a mode's cuts, Resonance, Swell, Space Level, Width, Mix |
//!
//! - **Delay** is the longest line, in milliseconds or synced (`devices::DIVISIONS`, the one
//!   table, with a dotted switch); **Warp** spreads the lines shorter (at 0 % every line is the
//!   Delay: one clean echo); **Density** turns the mix from lines running apart to every line
//!   in every other; **Feedback** is the longest line's gain each pass, to 100 % — an endless
//!   tail, held by [`bound_feedback`] on every line inside the loop.
//! - **Freeze** fades the input out and the loop's losses with it — the gains to one, the cuts,
//!   Colour, Shimmer and the wander out of the loop, the lines on whole samples — and holds: a
//!   lossless orthogonal loop (`freeze_holds_its_energy_within_half_a_decibel_for_a_minute`).
//! - **Shimmer** moves the pitch inside the loop on the crate's one shifter ([`shimmer`]).
//! - **Swell** is the inverted decay ([`swell`]).
//!
//! ⛔ **Latency: none.** The wet path is late on purpose; the dry path is not late at all.

/// ⛔ What its face reads: its readings' places and its network's wiring (TASK-654).
pub mod face;
mod modes;
mod shimmer;
mod swell;
#[cfg(test)]
mod tests;

use face::reading;
use modes::{voicing, Cuts, Voicing};
use shimmer::{Shimmer, Way};
use swell::Swell;

use super::reverb::widen;
use crate::delay::{AllPass, DelayLine};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{bound_feedback, usable_rate, Params, Smoothed, DIVISIONS};
use crate::fdn::{Fdn, Wiring, LINES};
use crate::filter::{flush_denormal, Band, OnePole, Svf};

// ─── The control indices, in panel order (`registry::ECHO_REVERB_PARAMS`) ───────────────────
/// Which of the twenty-two modes.
pub(super) const MODE: usize = 0;
/// Dry/wet, equal power.
pub(super) const MIX: usize = 1;
/// The longest line, in milliseconds.
pub(super) const DELAY: usize = 2;
/// ⛔ Warp's slot, retired 2026-12-07 (a room-size control): the device reads it no more; the
/// tests set it to prove it moves nothing.
#[cfg(test)]
pub(super) const WARP: usize = 3;
/// The longest line's gain each pass.
pub(super) const FEEDBACK: usize = 4;
/// How far the lines are mixed.
pub(super) const DENSITY: usize = 5;
/// The Delay synced, or Free.
pub(super) const SYNC: usize = 6;
/// The synced Delay half again as long.
pub(super) const DOTTED: usize = 7;
/// Stereo, mono, swapped.
pub(super) const WIDTH: usize = 8;
/// The low cut's corner.
pub(super) const LOW_CUT: usize = 9;
/// The high cut's corner.
pub(super) const HIGH_CUT: usize = 10;
/// A lift at both cuts' corners.
pub(super) const RESONANCE: usize = 11;
/// The loop's own darkening.
pub(super) const COLOUR: usize = 12;
/// How fast the lines wander.
pub(super) const MOD_RATE: usize = 13;
/// How far.
pub(super) const MOD_DEPTH: usize = 14;
/// How the shimmer shifts.
pub(super) const SHIMMER_MODE: usize = 15;
/// How much of each pass it shifts.
pub(super) const SHIMMER: usize = 16;
/// By what interval.
pub(super) const SHIMMER_PITCH: usize = 17;
/// Hold the tail.
pub(super) const FREEZE: usize = 18;
/// Stop feeding the reverb, the tail playing on.
pub(super) const INPUT_MUTE: usize = 19;
/// The inverted decay.
pub(super) const SWELL: usize = 20;
/// The gap before the space, in milliseconds.
pub(super) const PREDELAY: usize = 21;
/// The gap synced, or Free.
pub(super) const PREDELAY_SYNC: usize = 22;
/// The gap's own echoes.
pub(super) const PREDELAY_FEEDBACK: usize = 23;
/// Whether those echoes come back through the space.
pub(super) const ECHO_PATH: usize = 24;
/// How much of the wet is the space, the rest the pre-delay's echoes.
pub(super) const SPACE_LEVEL: usize = 25;
/// The input summed to mono.
pub(super) const MONO_INPUT: usize = 26;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MONO_INPUT + 1;

// ─── Its constants ──────────────────────────────────────────────────────────────────────────
/// ⛔ The longest any line reaches, in seconds — the reference's two.
const LONGEST_S: f64 = 2.0;
/// The shortest Delay, in seconds.
const SHORTEST_S: f64 = 0.01;
/// ⛔ The most a line wanders at Mod Depth 100 %, in seconds.
const WANDER_S: f64 = 0.003;
/// The longest pre-delay, in seconds.
const PREDELAY_MOST_S: f64 = 2.0;
/// ⛔ How often the costly numbers are solved again, in frames — counted from the device's
/// own first frame, never from a block's, so the host's block size changes nothing.
const CONTROL: u64 = 32;
/// How long the Delay and Warp glide (their time constant), in seconds.
const GLIDE_LINES_S: f64 = 0.08;
/// How long Freeze, Input Mute, Mono Input and the slow controls take to arrive.
const GLIDE_HOLD_S: f64 = 0.02;
/// ⛔ A mode switch's fade, in frames, down and then up again.
const SWITCH: u32 = 256;
/// The diffusers' delays, in samples at 48 kHz: 2.4 to 7 ms, mutually prime.
const DIFFUSER_SAMPLES: [f64; 4] = [113.0, 167.0, 241.0, 337.0];
/// ⛔ Colour's corners inside the loop, Bright first (none).
const COLOUR_HZ: [Option<f64>; 4] = [None, Some(9_000.0), Some(4_500.0), Some(2_200.0)];
/// Resonance at 100 %: the lift at each cut's corner.
const RESONANCE_DB: f64 = 12.0;
/// Its width.
const RESONANCE_Q: f64 = 2.0;
/// ⛔ Below this much Feedback the loop's gain falls to nothing, so 0 % is one pass, not the
/// network's shortest tail.
const ONE_PASS_BELOW: f64 = 0.02;
/// How much Swell shortens the network's own tail at 100 %.
const SWELL_SHORTENS: f64 = 0.9;
/// ⛔ How much Density adds to a growing mode's decay, in Delays, at 100 %, whatever Feedback.
const GROWS_DELAYS: f64 = 12.0;
/// ⛔ The loop's own filters, one of each a line.
#[derive(Clone, Debug)]
struct LoopFilters {
    /// The low cut, as a one-pole whose output is taken away.
    low: [OnePole; LINES],
    /// The steeper low cut's second pole.
    low2: [OnePole; LINES],
    /// The high cut.
    high: [OnePole; LINES],
    /// The steeper high cut's second pole.
    high2: [OnePole; LINES],
    /// Colour's darkening.
    colour: [OnePole; LINES],
}

impl LoopFilters {
    /// Every filter at rest.
    fn new() -> Self {
        Self {
            low: [OnePole::default(); LINES],
            low2: [OnePole::default(); LINES],
            high: [OnePole::default(); LINES],
            high2: [OnePole::default(); LINES],
            colour: [OnePole::default(); LINES],
        }
    }

    /// Every filter, for a sweep.
    fn all(&mut self) -> impl Iterator<Item = &mut OnePole> {
        self.low
            .iter_mut()
            .chain(&mut self.low2)
            .chain(&mut self.high)
            .chain(&mut self.high2)
            .chain(&mut self.colour)
    }

    /// Empty them.
    fn reset(&mut self) {
        for filter in self.all() {
            filter.reset();
        }
    }
}

/// ⛔ What the loop is asked to do this frame.
#[derive(Clone, Copy, Debug)]
struct LoopNow {
    /// Where the cuts sit.
    cuts: Cuts,
    /// ⛔ Whether the low cut is in at all — at the bottom of its travel it leaves the path,
    /// so a clean echo is clean to the sample rather than carrying a 10 Hz pole's tail.
    low: bool,
    /// Whether the high cut is in at all — at the top of its travel it leaves the path.
    high: bool,
    /// Whether Colour darkens the loop.
    colour: bool,
    /// ⛔ How much of the loop's own losses are kept, `1 − Freeze`: at 0 the loop is lossless.
    keep: f64,
    /// The loop's gain under [`ONE_PASS_BELOW`]; one above it.
    pass: f64,
    /// How much of each shifted line is shifted.
    shimmer: f64,
}

/// ⛔⛔ **The loop, in place** — what every line gives back on its way round, after its decay
/// gain and before the mix. The audio thread: nothing allocated.
fn run_loop(
    state: &mut [f64; LINES],
    filters: &mut LoopFilters,
    shimmer: &mut Shimmer,
    now: LoopNow,
) {
    for (index, value) in state.iter_mut().enumerate() {
        let before = *value;
        let mut shaped = before;
        // ⚠ Interleaved: the high cut on the even lines, the low cut on the odd ones.
        let (low, high) = match now.cuts {
            Cuts::Output => (false, false),
            Cuts::Loop | Cuts::LoopSteep => (now.low, now.high),
            Cuts::Interleaved => (now.low && index % 2 == 1, now.high && index % 2 == 0),
        };
        let steep = now.cuts == Cuts::LoopSteep;
        if low {
            shaped -= filters.low[index].process(shaped);
            if steep {
                shaped -= filters.low2[index].process(shaped);
            }
        }
        if high {
            shaped = filters.high[index].process(shaped);
            if steep {
                shaped = filters.high2[index].process(shaped);
            }
        }
        if now.colour {
            shaped = filters.colour[index].process(shaped);
        }
        // ⛔ Frozen (`keep` 0), the loop gives back exactly what it was given.
        *value = now.keep.mul_add(shaped - before, before) * now.pass;
    }
    if shimmer.on() {
        shimmer.run(state, now.shimmer * now.keep);
    }
    // ⛔⛔ The limiter inside the loop: the identity below full scale, a knee above it — so
    // 100 % Feedback under a held note settles at a level instead of running away, and a
    // non-finite sample is one silent sample rather than a loop of NaN (CRD14).
    for value in state.iter_mut() {
        *value = bound_feedback(*value);
    }
}

/// ⛔ Where every smoothed control is going, read from the controls.
#[derive(Clone, Copy, Debug)]
struct Targets {
    /// Dry/wet, `0 ..= 1`.
    mix: f64,
    /// Width, `−1 ..= 1`.
    width: f64,
    /// The Delay, in samples.
    delay: f64,
    /// Warp, `0 ..= 1`.
    warp: f64,
    /// Feedback, `0 ..= 1`.
    feedback: f64,
    /// Density, `0 ..= 1`.
    density: f64,
    /// Freeze, 0 or 1.
    freeze: f64,
    /// Input Mute, 0 or 1.
    mute: f64,
    /// Mono Input, 0 or 1.
    mono: f64,
    /// Swell, `0 ..= 1`.
    swell: f64,
    /// Shimmer, `0 ..= 1`.
    shimmer: f64,
    /// The pre-delay, in samples.
    predelay: f64,
    /// The pre-delay's echoes, `0 ..= 0.95`.
    echoes: f64,
    /// Space Level, `0 ..= 1`.
    space: f64,
    /// Mod Depth, `0 ..= 1`.
    mod_depth: f64,
    /// The low cut, in hertz.
    low_cut: f64,
    /// The high cut, in hertz.
    high_cut: f64,
    /// Resonance, `0 ..= 1`.
    resonance: f64,
}

/// ⛔ A time control, synced or free, in seconds: `ms` when `sync` is Free, else the division
/// at `tempo` (half again with `dotted`), within `shortest ..= longest`.
fn time_s(ms: f64, sync: usize, dotted: bool, tempo: f64, shortest: f64, longest: f64) -> f64 {
    let seconds = match DIVISIONS.get(sync) {
        Some(beats) if sync > 0 => {
            let tempo = if tempo.is_finite() && tempo > 0.0 {
                tempo
            } else {
                120.0
            };
            beats * if dotted { 1.5 } else { 1.0 } * 60.0 / tempo
        }
        _ => ms / 1_000.0,
    };
    seconds.clamp(shortest, longest)
}

/// ⛔⛔ `Wavelyne Echo Reverb`.
pub(crate) struct EchoReverb {
    /// Its controls.
    params: Params,
    /// The rate it was prepared at.
    rate: f64,
    /// ⛔ The network — the crate's one.
    tank: Fdn,
    /// The mode wired now.
    mode: usize,
    /// Its wiring, at the Density last solved for.
    wiring: Wiring,
    /// The Density the wiring was solved for, as bits.
    wired_density: u64,
    /// ⛔ Where a mode switch's fade is: [`SWITCH`] at rest.
    fade: u32,
    /// Whether the fade is going down toward a switch.
    falling: bool,
    /// The loop's filters.
    filters: LoopFilters,
    /// The loop's shifters.
    shimmer: Shimmer,
    /// The pre-delay, a line a side.
    predelay: Vec<DelayLine>,
    /// The pre-delay's echoes' low and high cuts, `[side][low, high]`.
    echo_tone: [[OnePole; 2]; CHANNELS],
    /// A mode's diffusers, `[side][stage]`.
    diffusers: Vec<[AllPass; 4]>,
    /// The output's low cuts, a side each.
    out_low: [OnePole; CHANNELS],
    /// The output's high cuts.
    out_high: [OnePole; CHANNELS],
    /// Resonance's lifts, `[side][low, high]`.
    bells: [[Svf; 2]; CHANNELS],
    /// The inverted decay.
    swell: Swell,
    /// Dry/wet.
    mix: Smoothed,
    /// Width.
    width: Smoothed,
    /// ⛔ The Delay, in samples.
    delay: Smoothed,
    /// Warp.
    warp: Smoothed,
    /// Feedback.
    feedback: Smoothed,
    /// Density.
    density: Smoothed,
    /// ⛔ Freeze.
    freeze: Smoothed,
    /// Input Mute.
    mute: Smoothed,
    /// Mono Input.
    mono: Smoothed,
    /// Swell.
    swell_amount: Smoothed,
    /// Shimmer.
    shimmer_amount: Smoothed,
    /// The pre-delay, in samples.
    predelay_time: Smoothed,
    /// The pre-delay's echoes.
    echo_feedback: Smoothed,
    /// Space Level.
    space: Smoothed,
    /// Mod Depth.
    mod_depth: Smoothed,
    /// The low cut's corner.
    low_cut: Smoothed,
    /// The high cut's corner.
    high_cut: Smoothed,
    /// Resonance.
    resonance: Smoothed,
    /// Where the lines' wander has got to, in cycles.
    phase: f64,
    /// ⛔ Frames since the device began — what [`CONTROL`] counts.
    frame: u64,
    /// Where every line is placed, in samples.
    lengths: [f64; LINES],
    /// The Delay, Warp and landing the lines were placed for.
    placed: (u64, u64, bool),
    /// The wet frame before this one, for the echoes that come back through the space.
    last_wet: [f64; CHANNELS],
    /// The tempo the last block played at.
    tempo: f64,
    /// The corners and lift the filters were last set to, as bits.
    tuned: (u64, u64, u64),
    /// The decay the network was last set to, in seconds.
    decay_s: f64,
    /// The wander, in samples, solved at the last control frame.
    wander: f64,
    /// The loop's settings, solved at the last control frame.
    loop_now: LoopNow,
    /// Where the Delay is going, in samples, and Warp — read once a block.
    goals: (f64, f64),
    /// Whether the pre-delay's echoes come back through the space — read once a block.
    through_space: bool,
    /// The Colour the loop's darkening was last set for.
    coloured: usize,
    /// ⛔ Each four lines' energy this block: the sum of the squares of what each line gave back
    /// on its way round (TASK-654, the face's picture of the network).
    energy: [f64; reading::GROUPS],
    /// The RMS of each four lines over the last block — what the face is handed.
    energy_now: [f32; reading::GROUPS],
}

/// A small line, until [`StockDevice::prepare`] sizes the real ones.
const UNPREPARED: f64 = 1_000.0;

impl EchoReverb {
    /// A new one at its defaults. ⚠ Small: `prepare` (which the one door always calls)
    /// reserves the long lines for the running rate.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let rate = 48_000.0;
        Self {
            params: Params::new(spec),
            rate,
            tank: Fdn::with_reach(rate, 0.01),
            mode: 0,
            wiring: Wiring::every_line(),
            wired_density: u64::MAX,
            fade: SWITCH,
            falling: false,
            filters: LoopFilters::new(),
            shimmer: Shimmer::new(UNPREPARED),
            predelay: (0..CHANNELS).map(|_| DelayLine::new(8)).collect(),
            echo_tone: [[OnePole::default(); 2]; CHANNELS],
            diffusers: (0..CHANNELS)
                .map(|_| core::array::from_fn(|stage| AllPass::new(DIFFUSER_SAMPLES[stage], 0.5)))
                .collect(),
            out_low: [OnePole::default(); CHANNELS],
            out_high: [OnePole::default(); CHANNELS],
            bells: [[Svf::default(); 2]; CHANNELS],
            swell: Swell::new(UNPREPARED),
            mix: Smoothed::glide(0.5),
            width: Smoothed::glide(1.0),
            delay: Smoothed::seconds(12_000.0, GLIDE_LINES_S),
            warp: Smoothed::seconds(0.4, GLIDE_LINES_S),
            feedback: Smoothed::seconds(0.6, GLIDE_HOLD_S),
            density: Smoothed::seconds(0.7, GLIDE_HOLD_S),
            freeze: Smoothed::seconds(0.0, GLIDE_HOLD_S),
            mute: Smoothed::seconds(0.0, GLIDE_HOLD_S),
            mono: Smoothed::seconds(0.0, GLIDE_HOLD_S),
            swell_amount: Smoothed::glide(0.0),
            shimmer_amount: Smoothed::glide(0.5),
            predelay_time: Smoothed::seconds(0.0, GLIDE_LINES_S),
            echo_feedback: Smoothed::glide(0.0),
            space: Smoothed::glide(1.0),
            mod_depth: Smoothed::seconds(0.3, GLIDE_HOLD_S),
            low_cut: Smoothed::seconds(20.0, GLIDE_HOLD_S),
            high_cut: Smoothed::seconds(10_000.0, GLIDE_HOLD_S),
            resonance: Smoothed::glide(0.0),
            phase: 0.0,
            frame: 0,
            lengths: [2.0; LINES],
            placed: (u64::MAX, u64::MAX, false),
            last_wet: [0.0; CHANNELS],
            tempo: 120.0,
            tuned: (u64::MAX, u64::MAX, u64::MAX),
            decay_s: 0.0,
            wander: 0.0,
            loop_now: LoopNow {
                cuts: Cuts::Output,
                low: false,
                high: false,
                colour: false,
                keep: 1.0,
                pass: 1.0,
                shimmer: 0.0,
            },
            goals: (12_000.0, 0.4),
            through_space: false,
            coloured: usize::MAX,
            energy: [0.0; reading::GROUPS],
            energy_now: [0.0; reading::GROUPS],
        }
    }

    /// The mode wired now.
    fn voicing(&self) -> &'static Voicing {
        voicing(self.mode)
    }

    /// ⛔ Where every smoothed control is going, from the controls and the tempo.
    fn targets(&self) -> Targets {
        let p = &self.params;
        let percent = |index: usize| p.get(index) / 100.0;
        let delay_s = time_s(
            p.get(DELAY),
            p.index_at(SYNC),
            p.on(DOTTED),
            self.tempo,
            SHORTEST_S,
            LONGEST_S,
        );
        let predelay_s = time_s(
            p.get(PREDELAY),
            p.index_at(PREDELAY_SYNC),
            false,
            self.tempo,
            0.0,
            PREDELAY_MOST_S,
        );
        Targets {
            mix: percent(MIX),
            width: percent(WIDTH),
            delay: (delay_s * self.rate).round(),
            // ⛔ Warp retired (2026-12-07): the lines sit at the mode's one fixed spread.
            warp: self.voicing().spread,
            feedback: percent(FEEDBACK),
            density: percent(DENSITY),
            freeze: if p.on(FREEZE) { 1.0 } else { 0.0 },
            mute: if p.on(INPUT_MUTE) { 1.0 } else { 0.0 },
            mono: if p.on(MONO_INPUT) { 1.0 } else { 0.0 },
            swell: percent(SWELL),
            shimmer: percent(SHIMMER),
            predelay: (predelay_s * self.rate).round(),
            echoes: percent(PREDELAY_FEEDBACK),
            space: percent(SPACE_LEVEL),
            mod_depth: percent(MOD_DEPTH),
            low_cut: p.get(LOW_CUT),
            high_cut: p.get(HIGH_CUT),
            resonance: percent(RESONANCE),
        }
    }

    /// ⛔ Every smoothed control aimed at the controls — or, with `jump`, put there now.
    fn aim(&mut self, jump: bool) {
        let t = self.targets();
        self.goals = (t.delay, t.warp);
        self.through_space = self.params.index_at(ECHO_PATH) == 1;
        for (smoothed, target) in [
            (&mut self.mix, t.mix),
            (&mut self.width, t.width),
            (&mut self.delay, t.delay),
            (&mut self.warp, t.warp),
            (&mut self.feedback, t.feedback),
            (&mut self.density, t.density),
            (&mut self.freeze, t.freeze),
            (&mut self.mute, t.mute),
            (&mut self.mono, t.mono),
            (&mut self.swell_amount, t.swell),
            (&mut self.shimmer_amount, t.shimmer),
            (&mut self.predelay_time, t.predelay),
            (&mut self.echo_feedback, t.echoes),
            (&mut self.space, t.space),
            (&mut self.mod_depth, t.mod_depth),
            (&mut self.low_cut, t.low_cut),
            (&mut self.high_cut, t.high_cut),
            (&mut self.resonance, t.resonance),
        ] {
            if jump {
                smoothed.jump(target);
            } else {
                smoothed.set(target);
            }
        }
    }

    /// ⛔ **The mode the Mode control names, wired now** — its lines placed, its diffusers
    /// set, everything it changes solved — with the network and the loop emptied, so nothing
    /// of the old wiring rings through the new one.
    fn switch_mode(&mut self) {
        self.mode = self.params.index_at(MODE).min(modes::MODES.len() - 1);
        self.tank.reset();
        self.filters.reset();
        self.shimmer.reset();
        for stages in &mut self.diffusers {
            for stage in stages {
                stage.reset();
            }
        }
        self.wired_density = u64::MAX;
        self.placed = (u64::MAX, u64::MAX, false);
        self.place_lines();
        self.control();
    }

    /// ⛔ **Every line placed** for the Delay and Warp now: on whole samples once both have
    /// arrived, so a still network reads without interpolating (and a frozen one holds every
    /// bit), and fractionally while they glide, so a moving Delay bends rather than steps.
    /// ⚠ One sample short of each length: a line is heard one frame after its length
    /// ([`Fdn::set_lengths`]).
    fn place_lines(&mut self) {
        let delay = self.delay.now();
        let warp = self.warp.now();
        let landed = self.delay.rests_at(self.goals.0) && self.warp.rests_at(self.goals.1);
        let key = (delay.to_bits(), warp.to_bits(), landed);
        if key == self.placed {
            return;
        }
        self.placed = key;
        let ratios = self.voicing().ratios(warp);
        for (length, ratio) in self.lengths.iter_mut().zip(ratios) {
            let exact = delay * ratio;
            let at = if landed { exact.round() } else { exact };
            *length = (at - 1.0).max(2.0);
        }
        self.tank.set_lengths(&self.lengths);
    }

    /// ⛔ **The decay the network is asked for**, in seconds — `f64::INFINITY` for an endless
    /// one. Feedback is the longest line's gain each pass; the mode scales it, a growing mode
    /// adds Density's share whatever Feedback is, Swell shortens it, and Freeze takes it to
    /// endless as it arrives.
    fn decay_now(&self) -> f64 {
        let voicing = self.voicing();
        let longest_s = self.delay.now() * voicing.size / self.rate;
        let gain = self.feedback.now();
        let from_feedback = if gain >= 1.0 {
            f64::INFINITY
        } else if gain <= 0.0 {
            0.0
        } else {
            3.0 * longest_s / -gain.log10()
        };
        let density = self.density.now();
        let mut decay = from_feedback * voicing.decay;
        if voicing.grows {
            decay = (density * density * GROWS_DELAYS).mul_add(longest_s, decay);
        }
        decay *= SWELL_SHORTENS.mul_add(-self.swell_amount.now(), 1.0);
        let freeze = self.freeze.now();
        if freeze >= 1.0 {
            f64::INFINITY
        } else {
            decay / (1.0 - freeze)
        }
    }

    /// ⛔⛔ **The costly numbers, solved again** — every [`CONTROL`] frames: the decay's
    /// gains, the wiring at the Density now, the filters' corners and lifts, the swell's
    /// taps, the wander, the shimmer's tuning and the loop's settings.
    fn control(&mut self) {
        let voicing = self.voicing();
        let decay = self.decay_now();
        self.decay_s = decay;
        self.tank.set_decay(decay, self.rate);
        let freeze = self.freeze.now();
        self.tank.set_frozen(freeze >= 1.0);

        let density = self.density.now();
        if density.to_bits() != self.wired_density {
            self.wired_density = density.to_bits();
            self.wiring = voicing.wiring(density);
            let diffusion = voicing.diffusion * 0.4f64.mul_add(density, 0.6);
            for stages in &mut self.diffusers {
                for stage in stages {
                    stage.set_gain(diffusion);
                }
            }
        }

        let (low, high, lift) = (
            self.low_cut.now(),
            self.high_cut.now(),
            self.resonance.now(),
        );
        if (low.to_bits(), high.to_bits(), lift.to_bits()) != self.tuned {
            self.tuned = (low.to_bits(), high.to_bits(), lift.to_bits());
            let rate = self.rate;
            for filter in self
                .filters
                .low
                .iter_mut()
                .chain(&mut self.filters.low2)
                .chain(&mut self.out_low)
            {
                filter.set_frequency(low, rate);
            }
            for filter in self
                .filters
                .high
                .iter_mut()
                .chain(&mut self.filters.high2)
                .chain(&mut self.out_high)
            {
                filter.set_frequency(high, rate);
            }
            for tone in &mut self.echo_tone {
                tone[0].set_frequency(low, rate);
                tone[1].set_frequency(high, rate);
            }
            let gain_db = lift * RESONANCE_DB;
            for bells in &mut self.bells {
                bells[0].set(Band::bell(low, RESONANCE_Q, gain_db), rate);
                bells[1].set(Band::bell(high, RESONANCE_Q, gain_db), rate);
            }
        }

        // ⚠ The swell spans the tail Feedback asked for, before Swell shortened it.
        let unshortened = decay / SWELL_SHORTENS.mul_add(-self.swell_amount.now(), 1.0);
        let span_s = if unshortened.is_finite() {
            unshortened
        } else {
            swell::LONGEST_S
        };
        self.swell
            .lay(span_s.clamp(0.05, swell::LONGEST_S) * self.rate);

        self.wander =
            self.mod_depth.now() * WANDER_S * self.rate * voicing.modulation * (1.0 - freeze);

        self.shimmer.tune(
            Way::from_index(self.params.index_at(SHIMMER_MODE)),
            self.params.get(SHIMMER_PITCH),
        );

        let chosen = self.params.index_at(COLOUR);
        let colour = COLOUR_HZ.get(chosen).copied().flatten();
        if chosen != self.coloured {
            self.coloured = chosen;
            if let Some(corner) = colour {
                for filter in &mut self.filters.colour {
                    filter.set_frequency(corner, self.rate);
                }
            }
        }
        let feedback = self.feedback.now();
        let pass = if voicing.grows {
            1.0
        } else {
            (feedback / ONE_PASS_BELOW).min(1.0)
        };
        let cuts = &self.params.spec().params;
        self.loop_now = LoopNow {
            cuts: voicing.cuts,
            low: low > cuts[LOW_CUT].min,
            high: high < cuts[HIGH_CUT].max,
            colour: colour.is_some(),
            keep: 1.0 - freeze,
            pass: freeze.mul_add(1.0 - pass, pass),
            shimmer: self.shimmer_amount.now(),
        };
    }

    /// ⛔ One frame of the fade a mode switch makes: down to nothing, the switch, back up.
    /// Answers the wet's gain.
    fn fade_frame(&mut self) -> f64 {
        if self.falling {
            self.fade = self.fade.saturating_sub(1);
            if self.fade == 0 {
                self.falling = false;
                self.switch_mode();
            }
        } else if self.fade < SWITCH {
            self.fade += 1;
        }
        f64::from(self.fade) / f64::from(SWITCH)
    }

    /// ⛔⛔ **One frame through the device.**
    fn frame(&mut self, dry: [f64; CHANNELS]) -> [f64; CHANNELS] {
        if self.frame.is_multiple_of(CONTROL) {
            self.control();
        }
        self.frame = self.frame.wrapping_add(1);

        let mix = self.mix.advance();
        let width = self.width.advance();
        self.delay.advance();
        self.warp.advance();
        self.feedback.advance();
        self.density.advance();
        let freeze = self.freeze.advance();
        let mute = self.mute.advance();
        let mono = self.mono.advance();
        let swell = self.swell_amount.advance();
        let shimmer = self.shimmer_amount.advance();
        let predelay = self.predelay_time.advance();
        let echoes = self.echo_feedback.advance();
        let space = self.space.advance();
        self.mod_depth.advance();
        self.low_cut.advance();
        self.high_cut.advance();
        let resonance = self.resonance.advance();
        self.loop_now.shimmer = shimmer;
        self.place_lines();
        let duck = self.fade_frame();

        // ⛔ A non-finite input is silence, here, before it can reach a single state.
        let clean = dry.map(|sample| if sample.is_finite() { sample } else { 0.0 });
        let centre = (clean[0] + clean[1]) * 0.5;
        let input = clean.map(|sample| mono.mul_add(centre - sample, sample));

        // ── The pre-delay and its echoes ──
        let gate = (1.0 - freeze) * (1.0 - mute);
        let through_space = self.through_space;
        let mut echo = [0.0; CHANNELS];
        for channel in 0..CHANNELS {
            let line = &mut self.predelay[channel];
            // ⚠ Read before the write, one short: what was written `predelay` frames ago.
            echo[channel] = if predelay >= 1.0 {
                line.read(predelay - 1.0)
            } else {
                input[channel] * gate
            };
            let mut toned = if through_space {
                self.last_wet[channel]
            } else {
                echo[channel]
            };
            let [low, high] = &mut self.echo_tone[channel];
            if self.loop_now.low {
                toned -= low.process(toned);
            }
            if self.loop_now.high {
                toned = high.process(toned);
            }
            let back = if echoes > 0.0 && predelay >= 1.0 {
                bound_feedback(echoes * toned)
            } else {
                0.0
            };
            line.write(input[channel].mul_add(gate, back));
        }

        // ── Into the network ──
        let voicing = self.voicing();
        let mut into = echo.map(|sample| sample * (1.0 - freeze));
        if voicing.diffusion > 0.0 {
            for (sample, stages) in into.iter_mut().zip(&mut self.diffusers) {
                for stage in stages {
                    *sample = stage.process(*sample);
                }
                // ⛔ The diffusers' own decay goes subnormal on silence; the network never
                // sees it (CRD20).
                *sample = flush_denormal(*sample);
            }
        }
        let now = self.loop_now;
        let (filters, shimmer_slots) = (&mut self.filters, &mut self.shimmer);
        let energy = &mut self.energy;
        let mut out =
            self.tank
                .process_with(into, self.wander, self.phase, &self.wiring, |state| {
                    run_loop(state, filters, shimmer_slots, now);
                    // ⛔ What each line gives back, measured where it is: the face's energy.
                    for (line, value) in state.iter().enumerate() {
                        let group = &mut energy[line / reading::GROUP];
                        *group = value.mul_add(*value, *group);
                    }
                });
        let rate = self.params.get(MOD_RATE);
        self.phase = (self.phase + rate / self.rate).fract();

        // ── After it ──
        if voicing.cuts == Cuts::Output {
            for (channel, sample) in out.iter_mut().enumerate() {
                if now.low {
                    *sample -= self.out_low[channel].process(*sample);
                }
                if now.high {
                    *sample = self.out_high[channel].process(*sample);
                }
            }
        }
        if resonance > 0.0 {
            for (sample, [low, high]) in out.iter_mut().zip(&mut self.bells) {
                *sample = high.process(low.process(*sample));
            }
        }
        let swelled = self.swell.process(out, swell > 0.0);
        if swell > 0.0 {
            for (sample, swelled) in out.iter_mut().zip(swelled) {
                *sample = swell.mul_add(swelled - *sample, *sample);
            }
        }
        let wet: [f64; CHANNELS] = core::array::from_fn(|channel| {
            flush_denormal(space.mul_add(out[channel] - echo[channel], echo[channel]))
        });
        self.last_wet = wet;
        let wide = widen(wet, width);

        // ⛔ Equal power: at 0 % the dry passes untouched, at 100 % only the wet is heard.
        let angle = mix * core::f64::consts::FRAC_PI_2;
        let (dry_gain, wet_gain) = if mix >= 1.0 {
            (0.0, 1.0)
        } else {
            (angle.cos(), angle.sin())
        };
        core::array::from_fn(|channel| {
            (wide[channel] * duck).mul_add(wet_gain, clean[channel] * dry_gain)
        })
    }
}

impl StockDevice for EchoReverb {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        let rate = usable_rate(sample_rate);
        self.rate = rate;
        // ⚠ Every line reserved for the longest Delay plus the most it wanders.
        self.tank = Fdn::with_reach(rate, LONGEST_S + WANDER_S * 2.0);
        self.tank.set_damping(rate, rate);
        self.tank.set_low_decay(1.0, 200.0, rate);
        self.shimmer = Shimmer::new(rate);
        self.swell = Swell::new(rate);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (PREDELAY_MOST_S * rate).ceil() as usize + 8;
        self.predelay = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        let scale = rate / 48_000.0;
        self.diffusers = (0..CHANNELS)
            .map(|_| {
                core::array::from_fn(|stage| AllPass::new(DIFFUSER_SAMPLES[stage] * scale, 0.5))
            })
            .collect();
        for smoothed in [
            &mut self.mix,
            &mut self.width,
            &mut self.delay,
            &mut self.warp,
            &mut self.feedback,
            &mut self.density,
            &mut self.freeze,
            &mut self.mute,
            &mut self.mono,
            &mut self.swell_amount,
            &mut self.shimmer_amount,
            &mut self.predelay_time,
            &mut self.echo_feedback,
            &mut self.space,
            &mut self.mod_depth,
            &mut self.low_cut,
            &mut self.high_cut,
            &mut self.resonance,
        ] {
            smoothed.prepare(rate);
        }
        self.tuned = (u64::MAX, u64::MAX, u64::MAX);
        self.coloured = usize::MAX;
        self.reset();
    }

    fn settle(&mut self) {
        self.aim(true);
        self.fade = SWITCH;
        self.falling = false;
        self.switch_mode();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ The pre-delay and the lines are the sound, not latency: compensating them would
        // pull every other track back by the very thing the producer set.
        0
    }

    fn reset(&mut self) {
        for line in &mut self.predelay {
            line.reset();
        }
        for tone in &mut self.echo_tone {
            for filter in tone {
                filter.reset();
            }
        }
        for filter in self.out_low.iter_mut().chain(&mut self.out_high) {
            filter.reset();
        }
        for bells in &mut self.bells {
            for bell in bells {
                bell.reset();
            }
        }
        self.swell.reset();
        self.phase = 0.0;
        self.frame = 0;
        self.last_wet = [0.0; CHANNELS];
        self.energy = [0.0; reading::GROUPS];
        self.energy_now = [0.0; reading::GROUPS];
        // ⚠ A reset device is a fresh one: its controls where they are set, its mode wired
        // (which empties the network, the loop and the diffusers).
        self.settle();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let tempo = block.context.tempo_bpm;
        if tempo.is_finite() && tempo > 0.0 {
            self.tempo = tempo;
        }
        if self.frame == 0 {
            // ⛔ The first block since a build or a reset is the first time the session's tempo
            // is known: a synced Delay or pre-delay starts ON its division rather than gliding
            // to it from the one it was settled at.
            self.aim(true);
            self.placed = (u64::MAX, u64::MAX, false);
            self.place_lines();
            self.control();
        } else {
            self.aim(false);
        }
        if self.params.index_at(MODE) != self.mode && !self.falling {
            self.falling = true;
        }
        let frames = block.frames();
        self.energy = [0.0; reading::GROUPS];
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let out = self.frame([left[index], right[index]]);
            left[index] = out[0];
            right[index] = out[1];
        }
        if frames > 0 {
            #[allow(clippy::cast_precision_loss)]
            let samples = (frames * reading::GROUP) as f64;
            for (now, sum) in self.energy_now.iter_mut().zip(self.energy) {
                #[allow(clippy::cast_possible_truncation)]
                {
                    *now = (sum / samples).sqrt() as f32;
                }
            }
        }
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        // ⚠ What the face needs and cannot work out: the Delay and pre-delay as played (synced
        // at the session's tempo), the decay asked of the network (endless as infinity), how
        // far Freeze has arrived, and how much each four lines hold (`face::reading`).
        #[allow(clippy::cast_possible_truncation)]
        {
            out[reading::DELAY_MS] = (self.delay.now() / self.rate * 1_000.0) as f32;
            out[reading::PREDELAY_MS] = (self.predelay_time.now() / self.rate * 1_000.0) as f32;
            out[reading::DECAY_S] = self.decay_s as f32;
            out[reading::FREEZE] = self.freeze.now() as f32;
        }
        out[reading::ENERGY..reading::ENERGY + reading::GROUPS].copy_from_slice(&self.energy_now);
        true
    }
}
