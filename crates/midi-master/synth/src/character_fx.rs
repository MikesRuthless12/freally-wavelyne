//! Character effects — the "cool little tricks" layer that turns a correct but
//! sterile instrument into one with an identity.
//!
//! Every block here is an independent, composable processor: construct it with a
//! sample rate, set parameters, then call `process` per sample. Nothing allocates
//! or locks after `new`/`set_sample_rate`, nothing panics, and every feedback
//! path is bounded twice over — once by an analytic loop-gain budget (the sum of
//! all gains around any loop is held strictly below 1) and again by a hard
//! `soft_clip` on whatever is written back into a delay line. That belt-and-
//! braces approach matters because several of these blocks are *time-varying*
//! (drifting delay lengths, granular crossfades), and the usual "poles inside the
//! unit circle" argument does not by itself prove stability for a time-varying
//! system. Clipping the state a loop can accumulate does.
//!
//! Design notes worth knowing before composing these:
//!
//! * `ShimmerReverb` is the centrepiece of the ethereal sound — a 4×4 feedback
//!   delay network whose feedback is partly routed through an octave-up pitch
//!   shifter, so each pass through the tail climbs and the reverb blooms upward.
//! * `ResonatorBank` responds like a real sympathetic resonator: it barely reacts
//!   to a transient but sings when driven near one of its tunings. Use `strike`
//!   for percussive excitation and `process` for sympathetic ringing.
//! * `Drift` (smooth low-frequency random walk) and `soft_clip`/`saturate` are
//!   shared helpers; the instrument layer is welcome to use them directly.

use core::f32::consts::TAU;

use crate::note::{cents_to_ratio, note_to_hz, semitones_to_ratio};
use crate::resonator::{Biquad, DelayLine, Mode, OnePole};
use crate::rng::Rng;

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

/// Cubic soft clip: unity slope through the origin, hard-bounded to ±1, and
/// C¹-continuous at the knee so it never clicks. Non-finite input collapses to
/// zero, which is what makes this safe to drop into a feedback path: one stray
/// NaN cannot poison the loop forever.
#[inline]
pub fn soft_clip(x: f32) -> f32 {
    if x >= 1.5 {
        1.0
    } else if x <= -1.5 {
        -1.0
    } else if x.is_finite() {
        x - (4.0 / 27.0) * x * x * x
    } else {
        0.0
    }
}

/// Tape/tube-flavoured saturation. `drive` 0..1 goes from transparent to heavily
/// compressed; a partial makeup gain keeps the perceived level roughly steady.
/// Output is bounded to ±1 for any input.
#[inline]
pub fn saturate(x: f32, drive: f32) -> f32 {
    let d = drive.clamp(0.0, 1.0);
    if d <= 1e-4 {
        return soft_clip(x);
    }
    let k = 1.0 + d * 8.0;
    soft_clip(x * k) * (0.35 + 0.65 / k)
}

/// Final defensive stage for every block: guarantees the documented ±1.5 bound
/// and scrubs any non-finite value that a pathological parameter set produced.
#[inline]
pub fn clamp_out(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(-1.5, 1.5)
    } else {
        0.0
    }
}

/// Input guard for every block. A finite check alone is not enough: several
/// blocks front their loops with a DC blocker, whose state is unbounded and
/// sits *before* the first `soft_clip`. Feeding it a wildly out-of-range but
/// still finite sample (`x - x1` overflowing f32) drives that state to infinity,
/// where it stays — permanently silencing the block. Clamping to a range no
/// musical signal ever leaves closes that off; the output is bounded to ±1.5
/// anyway, so this is inaudible for any sane input.
#[inline]
fn sanitize(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(-8.0, 8.0)
    } else {
        0.0
    }
}

/// Sample rates are turned into filter coefficients and buffer lengths all over
/// this module, and the shared `Biquad` clamps its cutoff into
/// `[10, sr * 0.49]` — a range that inverts (and therefore panics inside
/// `f32::clamp`) once `sr` drops below ~20 Hz. A NaN sample rate lands in the
/// same place. Nothing here is meaningful below a few hundred hertz anyway, so
/// clamp once, at the boundary.
#[inline]
fn sane_sr(sample_rate: f32) -> f32 {
    if sample_rate.is_finite() {
        sample_rate.clamp(1000.0, 768_000.0)
    } else {
        48_000.0
    }
}

/// Inaudible alternating offset injected into every feedback loop.
///
/// A decaying tail eventually reaches the denormal range, and denormal
/// arithmetic costs 10-100× on x86 unless the host has set FTZ/DAZ (Rust never
/// does). A reverb tail therefore spends *seconds* per note in a mode that can
/// starve the audio thread. Keeping every loop's state above the denormal floor
/// costs one add per sample; the level is -360 dBFS, so it changes nothing else.
/// The sign alternates so the offset cannot integrate into a DC term.
const ANTI_DENORMAL: f32 = 1e-18;

/// Interpolated read from a circular buffer at an arbitrary (possibly negative
/// or huge) float position. Wrapping is done with `rem_euclid`, so a reverse or
/// fractional-rate read head can never index out of bounds.
#[inline]
pub(crate) fn read_circ(buf: &[f32], pos: f32) -> f32 {
    let len = buf.len();
    if len < 2 || !pos.is_finite() {
        return 0.0;
    }
    let p = pos.rem_euclid(len as f32);
    let i0 = (p as usize).min(len - 1);
    let i1 = if i0 + 1 == len { 0 } else { i0 + 1 };
    let f = p - i0 as f32;
    buf[i0] * (1.0 - f) + buf[i1] * f
}

/// Hann window, `phase` in 0..1. Two of these at half-period offset sum to
/// exactly 1, which is why every crossfade in this module uses it: the summed
/// amplitude of the two branches is provably never above the input peak.
#[inline]
pub(crate) fn hann(phase: f32) -> f32 {
    0.5 - 0.5 * (TAU * phase).cos()
}

/// A smooth low-frequency random walk in [-1, 1].
///
/// Several blocks need "slowly wandering, never repeating, never jumping".
/// Implemented as smoothstep interpolation between successive random targets
/// rather than filtered noise, so the output is analytically bounded by ±1 and
/// exactly reproducible from the seed.
pub struct Drift {
    a: f32,
    b: f32,
    phase: f32,
    inc: f32,
    rate: f32,
    seed: u64,
    rng: Rng,
}

impl Drift {
    /// `rate_hz` is roughly how many new random targets are reached per second.
    pub fn new(rate_hz: f32, sample_rate: f32, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let a = rng.bipolar();
        let b = rng.bipolar();
        let mut d = Drift {
            a,
            b,
            phase: 0.0,
            inc: 0.0,
            rate: rate_hz,
            seed,
            rng,
        };
        d.set_sample_rate(sample_rate);
        d
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sane_sr(sample_rate);
        self.inc = (self.rate.clamp(0.0001, 200.0) / sr).clamp(1e-9, 0.5);
    }

    pub fn set_rate(&mut self, rate_hz: f32, sample_rate: f32) {
        self.rate = rate_hz;
        self.set_sample_rate(sample_rate);
    }

    /// Restores the exact starting state, so a re-triggered render is identical.
    pub fn reset(&mut self) {
        self.rng = Rng::new(self.seed);
        self.a = self.rng.bipolar();
        self.b = self.rng.bipolar();
        self.phase = 0.0;
    }

    #[inline]
    pub fn process(&mut self) -> f32 {
        let t = self.phase;
        let s = t * t * (3.0 - 2.0 * t); // smoothstep: zero slope at both ends
        let v = self.a + (self.b - self.a) * s;
        self.phase += self.inc;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.a = self.b;
            self.b = self.rng.bipolar();
        }
        v
    }
}

/// Plain sine LFO. Phase-accumulator based so it is sample-rate independent and
/// cheap to retune.
#[derive(Clone, Copy, Default)]
struct SineLfo {
    phase: f32,
    inc: f32,
}

impl SineLfo {
    fn new(freq: f32, sample_rate: f32, phase: f32) -> Self {
        let mut l = SineLfo { phase, inc: 0.0 };
        l.set_freq(freq, sample_rate);
        l
    }
    #[inline]
    fn set_freq(&mut self, freq: f32, sample_rate: f32) {
        self.inc = (freq.clamp(0.0, 500.0) / sane_sr(sample_rate)).clamp(0.0, 0.45);
    }
    #[inline]
    fn process(&mut self) -> f32 {
        let y = (TAU * self.phase).sin();
        self.phase += self.inc;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        y
    }
}

/// One-pole DC blocker. Inside a long feedback loop even a tiny offset
/// integrates into a rail-parked reverb, so every loop here starts with one.
///
/// ⛔⛔ **AND SINCE 2026-09-05 IT ALSO SITS ON THE VOICE OUTPUT** — see
/// [`crate::voice::Voice::render`]. `WarpMode::Bend` skews the phase, so a
/// symmetric wave spends unequal time in its two lobes and the mean walks off
/// zero; *Current Pad* measured **−0.262** and thirteen more were within 0.1 of
/// it. That is an oscillator artefact, and it is removed where every other
/// synth removes it rather than being tuned out of one preset at a time.
///
/// ⚠ **`pub(crate)` rather than a second copy in `voice.rs`.** Build Philosophy
/// § 5: one function answering a question two callers ask. A blocker written
/// twice is two corner frequencies to keep in agreement, and the second one
/// always drifts.
#[derive(Clone, Copy, Default)]
pub(crate) struct DcBlock {
    x1: f32,
    y1: f32,
    r: f32,
}

impl DcBlock {
    pub(crate) fn new(sample_rate: f32) -> Self {
        // ~10 Hz corner regardless of sample rate.
        let r = 1.0 - (TAU * 10.0 / sane_sr(sample_rate)).min(0.5);
        DcBlock {
            x1: 0.0,
            y1: 0.0,
            r,
        }
    }
    #[inline]
    pub(crate) fn process(&mut self, x: f32) -> f32 {
        let y = x - self.x1 + self.r * self.y1;
        // Self-healing: this filter has unbounded state and runs ahead of the
        // first soft_clip, so a non-finite value here would otherwise stick
        // forever and mute everything downstream.
        if !y.is_finite() {
            self.x1 = 0.0;
            self.y1 = 0.0;
            return 0.0;
        }
        self.x1 = x;
        self.y1 = y;
        y
    }
    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

// ---------------------------------------------------------------------------
// PitchShifter
// ---------------------------------------------------------------------------

/// Two-tap crossfading delay-line pitch shifter — the classic "granular"
/// shifter used inside shimmer reverbs.
///
/// A single read tap sliding through a delay line at rate `ratio` transposes
/// perfectly but must jump back when it runs out of line. Two taps half a window
/// apart, crossfaded with Hann windows (which sum to exactly 1), hide that jump:
/// whichever tap is wrapping is at zero gain. The cost is a slight comb-flutter
/// on sustained tones, which is inaudible in a reverb tail — exactly where we
/// use it — and the benefit is that the output magnitude can never exceed the
/// delay line's contents, so it is safe inside a feedback loop.
pub struct PitchShifter {
    line: DelayLine,
    window: f32,
    phase: f32,
    inc: f32,
    ratio: f32,
    window_ms: f32,
}

impl PitchShifter {
    pub fn new(sample_rate: f32, window_ms: f32) -> Self {
        let sr = sane_sr(sample_rate);
        let window = (window_ms.clamp(5.0, 200.0) * 0.001 * sr).max(8.0);
        let mut ps = PitchShifter {
            line: DelayLine::new(window as usize * 2 + 8),
            window,
            phase: 0.0,
            inc: 0.0,
            ratio: 2.0,
            window_ms,
        };
        ps.set_ratio(2.0);
        ps
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sane_sr(sample_rate);
        self.window = (self.window_ms.clamp(5.0, 200.0) * 0.001 * sr).max(8.0);
        self.line = DelayLine::new(self.window as usize * 2 + 8);
        self.phase = 0.0;
        self.set_ratio(self.ratio);
    }

    /// Frequency multiplier; clamped to ±2 octaves so `inc` stays sane.
    pub fn set_ratio(&mut self, ratio: f32) {
        let r = if ratio.is_finite() {
            ratio.clamp(0.25, 4.0)
        } else {
            1.0
        };
        self.ratio = r;
        // Read pointer must traverse the window at (r - 1) samples per sample.
        self.inc = (r - 1.0) / self.window;
    }

    pub fn set_semitones(&mut self, semis: f32) {
        self.set_ratio(semitones_to_ratio(semis.clamp(-24.0, 24.0)));
    }

    pub fn reset(&mut self) {
        self.line.clear();
        self.phase = 0.0;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        self.line.write(sanitize(x));
        let w = self.window;
        let p1 = self.phase;
        let p2 = if p1 >= 0.5 { p1 - 0.5 } else { p1 + 0.5 };
        // Delay shrinks as phase grows -> reads faster than write -> pitch up.
        let d1 = 2.0 + w * (1.0 - p1);
        let d2 = 2.0 + w * (1.0 - p2);
        let y = self.line.read(d1) * hann(p1) + self.line.read(d2) * hann(p2);
        self.phase += self.inc;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        } else if self.phase < 0.0 {
            self.phase += 1.0;
        }
        y
    }
}

// ---------------------------------------------------------------------------
// ShimmerReverb
// ---------------------------------------------------------------------------

const FDN: usize = 4;
/// Delay lengths in seconds at size = 1.0. Mutually prime-ish so the modal
/// density builds instead of forming an obvious repeating pattern.
const FDN_TIMES: [f32; FDN] = [0.0431, 0.0537, 0.0631, 0.0739];
/// ⛔⛔ **The lines' one fixed scale** over [`FDN_TIMES`] — no size moves them (the owner,
/// 2026-12-05: no live patent in any app; US 10,559,295 B1, claim 10 claims a room-size control
/// that moves a reverberation network's lines). 1.5: near the middle of what the thirteen
/// signature sounds each set (0.9–2.0, the median 1.4), so they move least, and long enough that
/// a full shimmer keeps its tail (`shimmer_does_not_delete_the_reverb_tail`: at 1.0 each pass
/// through the shifter came round so often the tail collapsed).
const LINE_SCALE: f32 = 1.5;
/// Ceiling on the total gain around any loop. Everything else is a share of it.
const LOOP_BUDGET: f32 = 0.90;
/// Slice of [`LOOP_BUDGET`] handed to the pitch-shifted branch at
/// `set_shimmer(1.0)`.
///
/// This is deliberately a small fixed slice rather than a large proportional
/// one, because the two branches are not interchangeable. Whatever goes round
/// the *direct* path comes back at the same frequency and keeps the tail alive;
/// whatever goes round the *shifted* path comes back an octave higher, where
/// the in-loop damping is waiting for it, so within a few passes it has climbed
/// out of the band entirely. Gain spent on the shifted branch buys sparkle, not
/// length. Splitting the budget proportionally therefore does not trade one for
/// the other — it simply shortens the reverb, and at full shimmer it used to
/// leave the direct path at 0.36, which turns a requested 12-second RT60 into
/// roughly a third of a second and a measured tail 100 dB below the same
/// setting with shimmer off. The decay control now gets everything the shimmer
/// does not need.
///
/// The shimmer branch still cannot be given *more* than the budget leaves —
/// `shim / (1 - fb)` is the gain of the shimmer's own sub-loop (shifted signal
/// rings up in the network, gets shifted again), so `fb + shim < 1` really is a
/// hard requirement and not conservatism. At this value that sub-loop sits at
/// 0.2/0.3 = 0.67, which climbs for five or six octaves before it dies: a
/// shimmer, not a hint of one.
const SHIMMER_SHARE: f32 = 0.20;

/// Feedback-delay-network reverb with a pitch-shifted feedback path: part of
/// each pass around the loop is transposed up an octave, so the tail keeps
/// climbing and dissolves into a glassy cloud.
///
/// Stability: the 4×4 normalised Hadamard mixing matrix is orthonormal (energy
/// preserving), the in-loop damping filter has magnitude ≤ 1 everywhere, and the
/// pitch shifter's Hann crossfade sums to unity — so the loop gain is exactly
/// `feedback + shimmer`, which is held at or below `LOOP_BUDGET` = 0.9. Because
/// the delay lengths are modulated (time-varying), that argument is backed up by
/// a `soft_clip` on every delay-line write, hard-bounding the state at ±1.
///
/// How the budget is divided matters as much as its size — see
/// [`SHIMMER_SHARE`]. Note also that because the budget caps the per-pass gain,
/// [`ShimmerReverb::set_decay`] saturates: at `size = 1.0` the longest tail the
/// network can produce is around four seconds, and every `set_decay` value
/// above roughly that produces the same tail.
pub struct ShimmerReverb {
    lines: [DelayLine; FDN],
    damp: [OnePole; FDN],
    mod_lfo: [SineLfo; FDN],
    drift: [Drift; FDN],
    diffuse: [DelayLine; 2],
    shifter: PitchShifter,
    shimmer_lp: OnePole,
    dc: DcBlock,
    delay_samples: [f32; FDN],
    sample_rate: f32,
    decay: f32,
    shimmer: f32,
    damping_hz: f32,
    mod_depth: f32,
    /// Direct feedback share of the loop budget.
    fb: f32,
    /// Pitch-shifted share of the loop budget.
    shim: f32,
    mix: f32,
    /// Sign-alternating anti-denormal offset (see [`ANTI_DENORMAL`]).
    dn: f32,
}

impl ShimmerReverb {
    pub fn new(sample_rate: f32, seed: u64) -> Self {
        let sr = sane_sr(sample_rate);
        let max = (sr * 0.25) as usize + 8;
        let mut r = ShimmerReverb {
            lines: [
                DelayLine::new(max),
                DelayLine::new(max),
                DelayLine::new(max),
                DelayLine::new(max),
            ],
            damp: [OnePole::default(); FDN],
            mod_lfo: [
                SineLfo::new(0.11, sr, 0.0),
                SineLfo::new(0.17, sr, 0.25),
                SineLfo::new(0.23, sr, 0.5),
                SineLfo::new(0.31, sr, 0.75),
            ],
            drift: [
                Drift::new(0.13, sr, seed ^ 0x11),
                Drift::new(0.19, sr, seed ^ 0x22),
                Drift::new(0.29, sr, seed ^ 0x33),
                Drift::new(0.37, sr, seed ^ 0x44),
            ],
            // Short input diffusers smear the transient so the shimmer has a
            // dense cloud to work on rather than discrete echoes.
            diffuse: [
                DelayLine::new((sr * 0.0113) as usize + 4),
                DelayLine::new((sr * 0.0071) as usize + 4),
            ],
            shifter: PitchShifter::new(sr, 60.0),
            shimmer_lp: OnePole::default(),
            dc: DcBlock::new(sr),
            delay_samples: [0.0; FDN],
            sample_rate: sr,
            decay: 4.0,
            shimmer: 0.5,
            damping_hz: 4500.0,
            mod_depth: 0.0018,
            fb: 0.0,
            shim: 0.0,
            mix: 0.4,
            dn: ANTI_DENORMAL,
        };
        r.shifter.set_semitones(12.0);
        r.recompute();
        r
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sane_sr(sample_rate);
        let max = (sr * 0.25) as usize + 8;
        for l in self.lines.iter_mut() {
            *l = DelayLine::new(max);
        }
        self.diffuse[0] = DelayLine::new((sr * 0.0113) as usize + 4);
        self.diffuse[1] = DelayLine::new((sr * 0.0071) as usize + 4);
        for (i, l) in self.mod_lfo.iter_mut().enumerate() {
            l.set_freq(0.11 + 0.06 * i as f32, sr);
        }
        for d in self.drift.iter_mut() {
            d.set_sample_rate(sr);
        }
        self.shifter.set_sample_rate(sr);
        self.dc = DcBlock::new(sr);
        self.sample_rate = sr;
        self.recompute();
    }

    /// Tail length in seconds (RT60). Long values are honoured only as far as
    /// the loop budget allows; the tail is dense enough that this reads as
    /// "infinite" well before the budget is reached.
    pub fn set_decay(&mut self, seconds: f32) {
        self.decay = seconds.clamp(0.1, 60.0);
        self.recompute();
    }

    /// 0 = plain reverb, 1 = maximum share of the loop routed through the
    /// octave-up shifter.
    pub fn set_shimmer(&mut self, amount: f32) {
        self.shimmer = amount.clamp(0.0, 1.0);
        self.recompute();
    }

    /// Transposition of the shimmer path in semitones (+12 is the classic).
    pub fn set_shimmer_pitch(&mut self, semitones: f32) {
        self.shifter.set_semitones(semitones);
    }

    /// In-loop low-pass corner: lower = darker, faster-dying highs.
    pub fn set_damping(&mut self, hz: f32) {
        self.damping_hz = hz.clamp(200.0, 18000.0);
        self.recompute();
    }

    pub fn set_mix(&mut self, mix: f32) {
        self.mix = mix.clamp(0.0, 1.0);
    }

    /// [`Self::set_decay`], [`Self::set_damping`] and [`Self::set_shimmer`] at
    /// once, paying one `recompute` rather than three: it rewrites everything it
    /// touches from these fields, so the result is the three calls' bit for bit
    /// (the RC mark, 2026-11-12, for Pitch Mod's retune every 64 samples).
    pub fn set_room(&mut self, decay: f32, damping_hz: f32, shimmer: f32) {
        self.decay = decay.clamp(0.1, 60.0);
        self.damping_hz = damping_hz.clamp(200.0, 18000.0);
        self.shimmer = shimmer.clamp(0.0, 1.0);
        self.recompute();
    }

    fn recompute(&mut self) {
        let sr = self.sample_rate;
        // ⛔⛔ The lines are always `FDN_TIMES`: no size moves them (the owner,
        // 2026-12-05: no live patent in any app — a control that moves a
        // reverberation network's lines from their nominal lengths is claimed,
        // US 10,559,295 B1, claim 10). The room is set by its decay and damping.
        let mean = FDN_TIMES.iter().sum::<f32>() / FDN as f32 * LINE_SCALE;
        // Gain per pass that yields the requested RT60 for the mean delay.
        let g = (10.0f32).powf(-3.0 * mean / self.decay.max(0.05));
        let g = if g.is_finite() {
            g.clamp(0.0, LOOP_BUDGET)
        } else {
            0.5
        };
        // Shimmer takes a fixed slice off the top (see `SHIMMER_SHARE`); the
        // decay control keeps the whole of the rest, so turning shimmer up adds
        // a rising layer instead of deleting the reverb. `fb + shim` is still
        // held at or below `LOOP_BUDGET`, which is what the stability argument
        // in this type's doc comment rests on.
        let shim = self.shimmer * SHIMMER_SHARE;
        self.shim = shim;
        self.fb = g.min(LOOP_BUDGET - shim).max(0.0);
        for i in 0..FDN {
            let d = FDN_TIMES[i] * LINE_SCALE * sr;
            self.delay_samples[i] = d.clamp(4.0, (self.lines[i].len() - 4) as f32);
            // Stagger damping slightly per line: the longer lines lose highs
            // faster, which is what a real room does.
            self.damp[i].set_cutoff(self.damping_hz * (1.0 - 0.12 * i as f32), sr);
        }
        // The octave-up path is deliberately darker than the main loop; without
        // this the transposed highs stack up an octave at a time into hiss.
        self.shimmer_lp
            .set_cutoff((self.damping_hz * 0.55).clamp(200.0, sr * 0.45), sr);
    }

    pub fn reset(&mut self) {
        for l in self.lines.iter_mut() {
            l.clear();
        }
        for l in self.diffuse.iter_mut() {
            l.clear();
        }
        for d in self.damp.iter_mut() {
            d.reset();
        }
        for d in self.drift.iter_mut() {
            d.reset();
        }
        self.shifter.reset();
        self.shimmer_lp.reset();
        self.dc.reset();
    }

    /// Mono convenience wrapper around [`ShimmerReverb::process_stereo`].
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let (l, r) = self.process_stereo(x, x);
        clamp_out((l + r) * 0.5)
    }

    #[inline]
    pub fn process_stereo(&mut self, inl: f32, inr: f32) -> (f32, f32) {
        let dry_l = sanitize(inl);
        let dry_r = sanitize(inr);
        let mut inp = self.dc.process((dry_l + dry_r) * 0.5);

        // Two diffusion all-passes of input diffusion.
        for ap in self.diffuse.iter_mut() {
            let d = (ap.len() - 3) as f32;
            let buffered = ap.read(d);
            let v = inp + buffered * 0.5;
            ap.write(soft_clip(v));
            inp = buffered - v * 0.5;
        }
        inp = soft_clip(inp * 0.5);

        // Read the network, modulating each length so the tail never settles
        // into a static comb pattern.
        let mut t = [0.0f32; FDN];
        for i in 0..FDN {
            let m = (self.mod_lfo[i].process() + self.drift[i].process() * 0.5)
                * self.mod_depth
                * self.sample_rate;
            t[i] = self.lines[i].read(self.delay_samples[i] + m);
        }

        // Damping inside the loop, then a normalised Hadamard mix (orthonormal:
        // it redistributes energy between lines without creating any).
        let d0 = self.damp[0].process(t[0]);
        let d1 = self.damp[1].process(t[1]);
        let d2 = self.damp[2].process(t[2]);
        let d3 = self.damp[3].process(t[3]);
        let a = d0 + d1;
        let b = d2 + d3;
        let c = d0 - d1;
        let e = d2 - d3;
        let m = [(a + b) * 0.5, (a - b) * 0.5, (c + e) * 0.5, (c - e) * 0.5];

        // Shimmer: transpose the summed tail and feed it back alongside the
        // direct path. fb + shim <= LOOP_BUDGET < 1, so this cannot run away.
        let tail = (t[0] + t[1] + t[2] + t[3]) * 0.25;
        let shifted = self.shimmer_lp.process(self.shifter.process(tail));

        self.dn = -self.dn;
        for i in 0..FDN {
            self.lines[i].write(soft_clip(inp + m[i] * self.fb + shifted * self.shim) + self.dn);
        }

        let wet_l = (t[0] + t[2]) * 0.5;
        let wet_r = (t[1] + t[3]) * 0.5;
        (
            clamp_out(dry_l * (1.0 - self.mix) + wet_l * self.mix),
            clamp_out(dry_r * (1.0 - self.mix) + wet_r * self.mix),
        )
    }
}

// ---------------------------------------------------------------------------
// ResonatorBank
// ---------------------------------------------------------------------------

/// How a [`ResonatorBank`]'s partials are laid out above the root.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BankTuning {
    /// Integer harmonic series (1, 2, 3, …) — a singing, pitched bloom.
    Harmonic,
    /// A fixed chord or scale: the semitone offsets given to
    /// [`ResonatorBank::set_chord`], repeating upward in octaves.
    Chord,
    /// Stretched, stiff-string partials (bell/plate-like); see
    /// [`ResonatorBank::set_inharmonicity`].
    Inharmonic,
}

const MAX_MODES: usize = 24;
const MAX_CHORD: usize = 12;

/// A bank of tuned resonators that rings in sympathy with whatever passes
/// through it — the block that turns a dry strike into a haunted, singing bloom.
///
/// Excitation is normalised by `(1 - pole radius)`, so the steady-state gain of
/// a mode driven at its own frequency is finite and roughly independent of the
/// decay time. That gives the physically correct behaviour of a sympathetic
/// string: nearly no response to a click, a huge response to sustained energy at
/// its tuning. For percussive use call [`ResonatorBank::strike`], which injects
/// energy into the mode states directly.
pub struct ResonatorBank {
    modes: [Mode; MAX_MODES],
    gains: [f32; MAX_MODES],
    in_gain: [f32; MAX_MODES],
    detune: [f32; MAX_MODES],
    chord: [f32; MAX_CHORD],
    chord_len: usize,
    count: usize,
    root: f32,
    /// Pitch multiplier from the producer's wheel. 1.0 is unbent.
    ///
    /// ⛔⛔ **THIS BANK IS THE INSTRUMENT, NOT THE ROOM.** Every other
    /// character block here — the reverb, the tape wow, the air bloom — is a
    /// medium the note passes through and must NOT follow a bend. This one is
    /// tuned by `set_root` to the played note, so on the kinds built around it
    /// (Pale Hymnal's sympathetic cloud is the loudest part of the sound) a
    /// bank left behind means the wheel moves the source and the sustain
    /// stays put: the chord detunes against itself. Measured before this: the
    /// whole kind read x1.000 to a fifth of bend.
    bend: f32,
    decay: f32,
    decay_tilt: f32,
    spread: f32,
    inharmonicity: f32,
    excite: f32,
    tuning: BankTuning,
    mix: f32,
    damp: OnePole,
    drive_gain: f32,
    /// Sign-alternating anti-denormal offset (see [`ANTI_DENORMAL`]).
    dn: f32,
    sample_rate: f32,
}

impl ResonatorBank {
    /// `count` is clamped to 1..=24 modes.
    pub fn new(sample_rate: f32, count: usize, seed: u64) -> Self {
        let sr = sane_sr(sample_rate);
        let mut rng = Rng::new(seed);
        let mut detune = [0.0f32; MAX_MODES];
        for d in detune.iter_mut() {
            *d = rng.bipolar();
        }
        let mut chord = [0.0f32; MAX_CHORD];
        // Default: a minor-add9 voicing — the stock "haunted" colour.
        for (i, v) in [0.0, 3.0, 7.0, 10.0, 14.0].iter().enumerate() {
            chord[i] = *v;
        }
        let mut damp = OnePole::default();
        damp.set_cutoff(7000.0f32.min(sr * 0.45), sr);
        let mut b = ResonatorBank {
            modes: [Mode::default(); MAX_MODES],
            gains: [0.0; MAX_MODES],
            in_gain: [0.0; MAX_MODES],
            detune,
            chord,
            chord_len: 5,
            count: count.clamp(1, MAX_MODES),
            root: 220.0,
            bend: 1.0,
            decay: 2.5,
            decay_tilt: 0.55,
            spread: 0.0,
            inharmonicity: 0.0008,
            excite: 6.0,
            tuning: BankTuning::Harmonic,
            mix: 0.5,
            damp,
            drive_gain: 1.0,
            dn: ANTI_DENORMAL,
            sample_rate: sr,
        };
        b.retune();
        b
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sane_sr(sample_rate);
        self.sample_rate = sr;
        self.damp.set_cutoff(7000.0f32.min(sr * 0.45), sr);
        self.retune();
    }

    /// Root frequency in Hz.
    pub fn set_root(&mut self, hz: f32) {
        self.root = if hz.is_finite() {
            hz.clamp(20.0, 8000.0)
        } else {
            220.0
        };
        self.retune();
    }

    /// Bend the whole bank to `ratio` x its root, keeping the root itself.
    ///
    /// ⚠ **A multiplier rather than a new root**, so the bend is always
    /// relative to the note and cannot compound: writing it into `root` would
    /// bend the already-bent bank again on the next wheel move.
    ///
    /// ⚠ Click-free: `retune` writes only the modes' coefficients and leaves
    /// their ringing state alone.
    pub fn set_bend(&mut self, ratio: f32) {
        let next = if ratio.is_finite() && ratio > 0.0 {
            ratio
        } else {
            1.0
        };
        if next == self.bend {
            return;
        }
        self.bend = next;
        self.retune();
    }

    /// Root as a (possibly fractional) MIDI note.
    pub fn set_root_note(&mut self, midi: f32) {
        self.set_root(note_to_hz(midi));
    }

    pub fn set_tuning(&mut self, tuning: BankTuning) {
        self.tuning = tuning;
        self.retune();
    }

    /// Semitone offsets used by [`BankTuning::Chord`], e.g. `[0.0, 3.0, 7.0]`.
    /// Up to 12 entries; extra modes repeat the set an octave higher each time.
    pub fn set_chord(&mut self, semitones: &[f32]) {
        self.chord_len = semitones.len().clamp(1, MAX_CHORD);
        for i in 0..self.chord_len {
            self.chord[i] = semitones[i];
        }
        self.tuning = BankTuning::Chord;
        self.retune();
    }

    /// T60 of the lowest mode, in seconds. Higher modes decay faster by
    /// `decay_tilt` (see [`ResonatorBank::set_decay_tilt`]).
    pub fn set_decay(&mut self, seconds: f32) {
        self.decay = seconds.clamp(0.01, 30.0);
        self.retune();
    }

    /// 0 = every mode decays together, 1 = high modes die almost immediately.
    pub fn set_decay_tilt(&mut self, tilt: f32) {
        self.decay_tilt = tilt.clamp(0.0, 1.0);
        self.retune();
    }

    /// Random per-mode detune in cents — the difference between a choir and a
    /// synthesizer. Deterministic from the bank's seed.
    pub fn set_spread(&mut self, cents: f32) {
        self.spread = cents.clamp(0.0, 200.0);
        self.retune();
    }

    /// Stiff-string coefficient for [`BankTuning::Inharmonic`]: partial *n* sits
    /// at `n * sqrt(1 + B n²)`. 0.0005 is piano-like, 0.02 is bell-like.
    pub fn set_inharmonicity(&mut self, b: f32) {
        self.inharmonicity = b.clamp(0.0, 0.05);
        self.retune();
    }

    /// How hard the input drives the modes (1..16-ish). Bounded internally.
    pub fn set_excite(&mut self, excite: f32) {
        self.excite = excite.clamp(0.1, 16.0);
        self.retune();
    }

    pub fn set_mix(&mut self, mix: f32) {
        self.mix = mix.clamp(0.0, 1.0);
    }

    pub fn set_count(&mut self, count: usize) {
        self.count = count.clamp(1, MAX_MODES);
        self.retune();
    }

    fn retune(&mut self) {
        let sr = self.sample_rate;
        let nyq = sr * 0.45;
        for i in 0..self.count {
            let n = i + 1;
            let base = match self.tuning {
                BankTuning::Harmonic => n as f32,
                BankTuning::Chord => {
                    let oct = (i / self.chord_len) as f32;
                    semitones_to_ratio(self.chord[i % self.chord_len] + 12.0 * oct)
                }
                BankTuning::Inharmonic => {
                    let nf = n as f32;
                    nf * (1.0 + self.inharmonicity * nf * nf).max(0.0).sqrt()
                }
            };
            let ratio = base * cents_to_ratio(self.spread * self.detune[i]);
            let freq = self.root * ratio * self.bend;
            // Modes above Nyquist are muted rather than folded down.
            if !freq.is_finite() || freq > nyq || freq < 20.0 {
                self.gains[i] = 0.0;
                self.in_gain[i] = 0.0;
                self.modes[i].set(1000.0, 0.1, sr);
                continue;
            }
            let f = freq.clamp(30.0, nyq);
            let t60 = (self.decay * (1.0 - self.decay_tilt * (i as f32 / MAX_MODES as f32)))
                .clamp(0.01, 30.0);
            self.modes[i].set(f, t60, sr);
            // Pole radius for this T60 — used to normalise the drive so that a
            // long decay does not also mean an enormous resonant gain.
            let r = (-6.9078 / (t60 * sr)).exp().clamp(0.0, 0.999999);
            self.gains[i] = 1.0 / (n as f32).powf(0.7);
            self.in_gain[i] = (1.0 - r) * self.excite;
        }
        for i in self.count..MAX_MODES {
            self.gains[i] = 0.0;
            self.in_gain[i] = 0.0;
        }
        // Normalise the summed output level.
        let total: f32 = self.gains[..self.count].iter().sum();
        if total > 0.0 {
            let inv = 1.0 / total;
            for g in self.gains[..self.count].iter_mut() {
                *g *= inv;
            }
        }
    }

    /// Percussive excitation: dump energy straight into the mode states.
    pub fn strike(&mut self, energy: f32) {
        let e = if energy.is_finite() {
            energy.clamp(-4.0, 4.0)
        } else {
            0.0
        };
        for i in 0..self.count {
            self.modes[i].strike(e * self.gains[i] * (self.count as f32).min(8.0));
        }
    }

    pub fn reset(&mut self) {
        for m in self.modes.iter_mut() {
            m.reset();
        }
        self.damp.reset();
        self.drive_gain = 1.0;
        // ⛔⛔ **THE BEND GOES BACK TO CENTRE WITH EVERYTHING ELSE, AND
        // FORGETTING IT LEFT A PERMANENT DETUNE.** A bank is struck through
        // `SignatureVoice::note_on`, which calls `reset()` and then
        // `set_root(f)` — and `f` already carries the wheel, because
        // `Voice::note_on` folds it into the frequency. So a stale multiplier
        // here bent an already-bent root a second time, and `Voice` never
        // corrected it: the wheel had not *moved*, so `set_bend` was never
        // called again. The sympathetic cloud sat a fifth above the piano it
        // is supposed to ring with, for the life of the note.
        //
        // ⚠ **Only reachable since the keyboard knob stopped springing back**
        // (2026-09-10), because before that a wheel could not still be held
        // when the next key went down. Pinned by
        // `a_second_note_on_a_held_wheel_is_not_double_bent`.
        self.bend = 1.0;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let dry = sanitize(x);
        let drive = dry * self.drive_gain;
        let mut sum = 0.0f32;
        let mut hot = 0.0f32;
        self.dn = -self.dn;
        for i in 0..self.count {
            let y = self.modes[i].process_driven(drive * self.in_gain[i] + self.dn);
            sum += y * self.gains[i];
            let e = y.abs();
            if e > hot {
                hot = e;
            }
        }
        // Excitation limiter. A high-Q mode driven exactly at its own frequency
        // integrates energy for as long as the drive lasts; backing the drive
        // off once any mode gets hot bounds the state without the zipper noise
        // (or the harmonic mess) of clipping the modes themselves.
        let target = if hot > 4.0 && hot.is_finite() {
            4.0 / hot
        } else {
            1.0
        };
        self.drive_gain += (target - self.drive_gain) * 0.002;
        self.drive_gain = self.drive_gain.clamp(0.0, 1.0);

        let wet = self.damp.process(soft_clip(sum));
        clamp_out(dry * (1.0 - self.mix) + wet * self.mix)
    }

    /// Ring the bank with no new input (for tails after note-off).
    #[inline]
    pub fn process_tail(&mut self) -> f32 {
        self.process(0.0)
    }
}

// ---------------------------------------------------------------------------
// TapeWowFlutter
// ---------------------------------------------------------------------------

/// Tape transport instability: slow "wow" (≈0.6 Hz, capstan eccentricity) plus
/// faster "flutter" (≈7 Hz, guide/roller chatter), both as pitch modulation of a
/// fractional delay, with optional saturation and high-frequency loss.
///
/// A pure pair of sine modulators sounds mechanical, so a slow random walk is
/// added to each rate; real tape never wobbles at exactly one frequency. There
/// is no feedback path at all here, so the block is unconditionally stable.
pub struct TapeWowFlutter {
    line: DelayLine,
    wow: SineLfo,
    flutter: SineLfo,
    wow_drift: Drift,
    flutter_drift: Drift,
    hf: OnePole,
    dc: DcBlock,
    base_delay: f32,
    wow_depth: f32,
    flutter_depth: f32,
    drive: f32,
    hf_hz: f32,
    wow_hz: f32,
    flutter_hz: f32,
    mix: f32,
    /// Sign-alternating anti-denormal offset (see [`ANTI_DENORMAL`]).
    dn: f32,
    sample_rate: f32,
}

impl TapeWowFlutter {
    pub fn new(sample_rate: f32, seed: u64) -> Self {
        let sr = sane_sr(sample_rate);
        let mut t = TapeWowFlutter {
            line: DelayLine::new((sr * 0.09) as usize + 8),
            wow: SineLfo::new(0.63, sr, 0.0),
            flutter: SineLfo::new(7.3, sr, 0.37),
            wow_drift: Drift::new(0.07, sr, seed ^ 0xA1),
            flutter_drift: Drift::new(0.9, sr, seed ^ 0xB2),
            hf: OnePole::default(),
            dc: DcBlock::new(sr),
            base_delay: sr * 0.02,
            wow_depth: sr * 0.0025,
            flutter_depth: sr * 0.00035,
            drive: 0.15,
            hf_hz: 9000.0,
            wow_hz: 0.63,
            flutter_hz: 7.3,
            mix: 1.0,
            dn: ANTI_DENORMAL,
            sample_rate: sr,
        };
        t.hf.set_cutoff(t.hf_hz.min(sr * 0.45), sr);
        t.update_base_delay();
        t
    }

    /// The two modulators can swing the read head by `1.4 * (wow + flutter)`
    /// samples — the `1.4` is the ±40 % drift multiplier applied to each. If
    /// that swing exceeds the nominal delay the read head hits the floor of the
    /// line and the wobble flattens on one side into a hard, buzzing clamp
    /// (12 ms of wow plus 3 ms of flutter needs 21 ms, more than the 20 ms
    /// nominal). Push the nominal delay out far enough to hold the whole swing.
    /// At sane depths this is exactly the original 20 ms; it only grows when the
    /// caller asks for a genuinely broken transport.
    fn update_base_delay(&mut self) {
        let swing = 1.4 * (self.wow_depth + self.flutter_depth);
        let ceiling = ((self.line.len() as f32 - 8.0) - swing).max(4.0);
        self.base_delay = (swing + 4.0).max(self.sample_rate * 0.02).min(ceiling);
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sane_sr(sample_rate);
        let (wd, fd) = (
            self.wow_depth / self.sample_rate,
            self.flutter_depth / self.sample_rate,
        );
        self.line = DelayLine::new((sr * 0.09) as usize + 8);
        self.wow.set_freq(self.wow_hz, sr);
        self.flutter.set_freq(self.flutter_hz, sr);
        self.wow_drift.set_sample_rate(sr);
        self.flutter_drift.set_sample_rate(sr);
        self.dc = DcBlock::new(sr);
        self.wow_depth = wd * sr;
        self.flutter_depth = fd * sr;
        self.sample_rate = sr;
        self.hf.set_cutoff(self.hf_hz.min(sr * 0.45), sr);
        self.update_base_delay();
    }

    /// Slow pitch wander. `depth_ms` of delay swing; 2.5 ms is a tired cassette.
    pub fn set_wow(&mut self, rate_hz: f32, depth_ms: f32) {
        self.wow_hz = rate_hz.clamp(0.02, 5.0);
        self.wow.set_freq(self.wow_hz, self.sample_rate);
        self.wow_depth = depth_ms.clamp(0.0, 12.0) * 0.001 * self.sample_rate;
        self.update_base_delay();
    }

    /// Fast pitch chatter, typically 6-10 Hz and well under a millisecond.
    pub fn set_flutter(&mut self, rate_hz: f32, depth_ms: f32) {
        self.flutter_hz = rate_hz.clamp(0.5, 40.0);
        self.flutter.set_freq(self.flutter_hz, self.sample_rate);
        self.flutter_depth = depth_ms.clamp(0.0, 3.0) * 0.001 * self.sample_rate;
        self.update_base_delay();
    }

    /// 0..1 tape saturation.
    pub fn set_saturation(&mut self, drive: f32) {
        self.drive = drive.clamp(0.0, 1.0);
    }

    /// Corner of the high-frequency loss (worn tape / narrow gap).
    pub fn set_hf_loss(&mut self, cutoff_hz: f32) {
        self.hf_hz = cutoff_hz.clamp(500.0, 20000.0);
        self.hf
            .set_cutoff(self.hf_hz.min(self.sample_rate * 0.45), self.sample_rate);
    }

    pub fn set_mix(&mut self, mix: f32) {
        self.mix = mix.clamp(0.0, 1.0);
    }

    pub fn reset(&mut self) {
        self.line.clear();
        self.hf.reset();
        self.dc.reset();
        self.wow_drift.reset();
        self.flutter_drift.reset();
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let dry = sanitize(x);
        let sat = saturate(dry, self.drive);
        self.dn = -self.dn;
        self.line.write(sat + self.dn);

        // Drift perturbs both the depth and the instantaneous phase-rate feel;
        // ±40% wander is enough to kill the "one sine" impression.
        let w = self.wow.process() * (1.0 + 0.4 * self.wow_drift.process());
        let f = self.flutter.process() * (1.0 + 0.4 * self.flutter_drift.process());
        let d = self.base_delay + w * self.wow_depth + f * self.flutter_depth;
        let y = self.line.read(d.clamp(2.0, (self.line.len() - 4) as f32));
        let y = self.dc.process(self.hf.process(y));
        clamp_out(dry * (1.0 - self.mix) + y * self.mix)
    }
}

// ---------------------------------------------------------------------------
// GranularStutter
// ---------------------------------------------------------------------------

const MAX_GRAINS: usize = 12;
/// Longest grain [`GranularStutter::set_grain_size`] accepts, in seconds.
const GRAIN_MAX_SECONDS: f32 = 1.0;
/// Fastest playback rate a grain can be given (+24 semitones).
const GRAIN_MAX_RATE: f32 = 4.0;
/// Largest position spread [`GranularStutter::set_jitter`] accepts, in seconds.
const GRAIN_MAX_JITTER: f32 = 1.5;
/// Length of the rolling capture buffer, in seconds.
///
/// A grain is not a point in the buffer. It starts `back` samples behind the
/// write head and then sweeps `rate * size` samples of source while the write
/// head advances a further `size`. For it to read nothing but history that is
/// still valid when the grain *retires*, the buffer has to span that entire
/// excursion — `(1 + max rate) * max size` — plus the jitter range and slack.
/// Anything shorter fails silently: the read head laps the write head partway
/// through and starts replaying audio a whole buffer-length old, which is a
/// discontinuity in the middle of a grain, not a glitch anyone asked for.
const GRAIN_BUF_SECONDS: f32 = GRAIN_MAX_SECONDS * (1.0 + GRAIN_MAX_RATE) + GRAIN_MAX_JITTER + 0.25;

#[derive(Clone, Copy, Default)]
struct Grain {
    active: bool,
    pos: f32,
    step: f32,
    phase: f32,
    inc: f32,
    gain: f32,
}

/// Rolling-buffer granulator: replays short windowed fragments of the recent
/// past with controllable size, density, pitch, randomised position and
/// direction. Used for fractured/glitched textures, and — with `set_freeze` —
/// for suspending a moment into a cloud.
///
/// Grains are Hann-windowed, so each one is bounded by the buffer peak, and the
/// buffer itself is soft-clipped on write. With density capped so that at most
/// `MAX_GRAINS` overlap, the summed output is bounded by construction.
pub struct GranularStutter {
    buf: Vec<f32>,
    write: usize,
    grains: [Grain; MAX_GRAINS],
    spawn_acc: f32,
    rng: Rng,
    size: f32,
    density: f32,
    ratio: f32,
    pos_jitter: f32,
    pitch_jitter: f32,
    reverse_chance: f32,
    spray: f32,
    frozen: bool,
    mix: f32,
    sample_rate: f32,
    seed: u64,
}

impl GranularStutter {
    pub fn new(sample_rate: f32, seed: u64) -> Self {
        let sr = sane_sr(sample_rate);
        GranularStutter {
            buf: vec![0.0; (sr * GRAIN_BUF_SECONDS) as usize + 8],
            write: 0,
            grains: [Grain::default(); MAX_GRAINS],
            spawn_acc: 0.0,
            rng: Rng::new(seed),
            size: sr * 0.08,
            density: 14.0,
            ratio: 1.0,
            pos_jitter: sr * 0.05,
            pitch_jitter: 0.0,
            reverse_chance: 0.0,
            spray: 0.25,
            frozen: false,
            mix: 1.0,
            sample_rate: sr,
            seed,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sane_sr(sample_rate);
        let (size_s, jit_s) = (
            self.size / self.sample_rate,
            self.pos_jitter / self.sample_rate,
        );
        self.buf = vec![0.0; (sr * GRAIN_BUF_SECONDS) as usize + 8];
        self.write = 0;
        self.grains = [Grain::default(); MAX_GRAINS];
        self.size = size_s * sr;
        self.pos_jitter = jit_s * sr;
        self.sample_rate = sr;
    }

    /// Grain length in seconds (5 ms..1 s). Short = granular dust, long = a
    /// recognisable stutter of the source.
    pub fn set_grain_size(&mut self, seconds: f32) {
        self.size = (seconds.clamp(0.005, GRAIN_MAX_SECONDS) * self.sample_rate).max(8.0);
    }

    /// Grains launched per second. Clamped so overlap stays within the voice
    /// budget, which is what keeps the sum bounded.
    pub fn set_density(&mut self, grains_per_sec: f32) {
        self.density = grains_per_sec.clamp(0.5, 200.0);
    }

    /// Playback transposition of every grain, in semitones.
    pub fn set_pitch(&mut self, semitones: f32) {
        self.ratio = semitones_to_ratio(semitones.clamp(-24.0, 24.0));
    }

    /// Random spread of grain start points (seconds) and pitch (semitones).
    pub fn set_jitter(&mut self, position_seconds: f32, pitch_semitones: f32) {
        self.pos_jitter = position_seconds.clamp(0.0, GRAIN_MAX_JITTER) * self.sample_rate;
        self.pitch_jitter = pitch_semitones.clamp(0.0, 24.0);
    }

    /// Probability (0..1) that any given grain plays backwards.
    pub fn set_reverse_chance(&mut self, p: f32) {
        self.reverse_chance = p.clamp(0.0, 1.0);
    }

    /// Random per-grain amplitude variation, 0..1. Keeps clouds from pulsing.
    pub fn set_spray(&mut self, amount: f32) {
        self.spray = amount.clamp(0.0, 1.0);
    }

    /// While frozen the buffer stops recording, so the grains keep circling the
    /// captured moment forever.
    pub fn set_freeze(&mut self, frozen: bool) {
        self.frozen = frozen;
    }

    pub fn is_frozen(&self) -> bool {
        self.frozen
    }

    pub fn set_mix(&mut self, mix: f32) {
        self.mix = mix.clamp(0.0, 1.0);
    }

    pub fn reset(&mut self) {
        for v in self.buf.iter_mut() {
            *v = 0.0;
        }
        self.write = 0;
        self.grains = [Grain::default(); MAX_GRAINS];
        self.spawn_acc = 0.0;
        self.frozen = false;
        self.rng = Rng::new(self.seed);
    }

    fn spawn(&mut self) {
        let slot = match self.grains.iter().position(|g| !g.active) {
            Some(s) => s,
            None => return, // voice budget full: drop the grain, never allocate
        };
        let len = self.buf.len() as f32;
        let semis = self.pitch_jitter * self.rng.bipolar();
        let rate = (self.ratio * semitones_to_ratio(semis)).clamp(0.25, GRAIN_MAX_RATE);
        let reverse = self.rng.chance(self.reverse_chance);
        let size = self.size.max(8.0);

        // Pick a start offset that keeps the *whole* sweep inside valid
        // history. The grain lives `size` samples, during which the write head
        // also advances `size`, so by the time it retires the newest readable
        // sample is `write + size` and the oldest is `write + size - len`.
        // The head itself covers `rate * size` samples of source.
        //
        // A fixed lookback (the obvious `1.5 * size`) is wrong for anything but
        // rate 1: a forward grain closes on the write head at `rate - 1`
        // samples per sample, so at +24 semitones a 1.5-grain head start is
        // consumed halfway through and the rest of the grain reads audio a full
        // buffer old. Reverse grains have the mirror problem at the tail.
        //
        // The grain's lifetime is governed by a float phase accumulator, and
        // summing `1 / size` that many times drifts by a few tenths of a
        // percent, so budget for it outliving `size` slightly — at a one-second
        // grain that rounding is worth several hundred samples, which is more
        // than enough to walk it off the end of an exactly-sized window.
        let life = size * 1.02 + 16.0;
        let travel = rate * life;
        let margin = 16.0;
        let (lo, hi) = if reverse {
            // Sweeps backwards, so it is the end of the sweep that must clear
            // the oldest valid sample.
            (margin, len - life - travel - margin)
        } else {
            // Sweeps forwards faster than the write head, so it must start far
            // enough back that the end of the sweep is still behind it.
            (travel - life + margin, len - life - margin)
        };
        let lo = lo.max(margin);
        let hi = hi.max(lo);
        // Nominal 1.5-grain lookback wherever the geometry leaves room for it,
        // which is every setting short of the extremes.
        let back = (size * 1.5 + self.rng.next_f32() * self.pos_jitter).clamp(lo, hi);

        let g = &mut self.grains[slot];
        g.active = true;
        g.pos = (self.write as f32 - back).rem_euclid(len);
        g.step = if reverse { -rate } else { rate };
        g.phase = 0.0;
        g.inc = 1.0 / size;
        g.gain = 1.0 - self.spray * self.rng.next_f32();
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let dry = sanitize(x);
        if !self.frozen {
            let len = self.buf.len();
            self.buf[self.write] = soft_clip(dry);
            self.write = (self.write + 1) % len;
        }

        self.spawn_acc += self.density / self.sample_rate;
        if self.spawn_acc >= 1.0 {
            // At most one launch per sample; the rest is discarded rather than
            // looping (density is clamped well below the sample rate anyway).
            self.spawn_acc -= 1.0;
            if self.spawn_acc > 1.0 {
                self.spawn_acc = 1.0;
            }
            self.spawn();
        }

        let mut wet = 0.0f32;
        for g in self.grains.iter_mut() {
            if !g.active {
                continue;
            }
            wet += read_circ(&self.buf, g.pos) * hann(g.phase) * g.gain;
            g.pos += g.step;
            g.phase += g.inc;
            if g.phase >= 1.0 {
                g.active = false;
            }
        }
        let wet = soft_clip(wet * 0.6);
        clamp_out(dry * (1.0 - self.mix) + wet * self.mix)
    }
}

#[cfg(test)]
impl GranularStutter {
    /// Every active grain's read head, expressed as samples *behind* the write
    /// head, paired with its window phase.
    ///
    /// A grain that crosses the write head shows up as this lag wrapping from
    /// ~0 straight to ~`buf.len()` (or the reverse for a backwards grain) —
    /// a jump of a whole buffer in a single sample, where the legal per-sample
    /// change is at most `1 + rate`. That is precisely the failure the buffer
    /// geometry in `spawn` exists to prevent, so the invariant is worth
    /// asserting directly rather than inferring it from the audio.
    fn grain_lag(&self) -> [Option<(f32, f32)>; MAX_GRAINS] {
        let len = self.buf.len() as f32;
        let mut out = [None; MAX_GRAINS];
        for (i, g) in self.grains.iter().enumerate() {
            if g.active {
                out[i] = Some(((self.write as f32 - g.pos).rem_euclid(len), g.phase));
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// SpectralFreeze
// ---------------------------------------------------------------------------

/// Captures a moment and sustains it indefinitely as a slowly evolving pad.
///
/// The name is aspirational: this is *not* an FFT freeze. It is the time-domain
/// equivalent — a long capture buffer replayed by two long grains at 50% overlap
/// with Hann crossfades (which sum to exactly 1), each grain jumping to a fresh
/// randomised start point when it retires. That randomisation is what removes
/// the loop point; a plain loop at gain 1.0 announces its period within two
/// passes.
///
/// Crucially there is **no feedback path**: the sustain comes from re-reading a
/// static buffer, not from a loop with gain ≈ 1. The output therefore cannot
/// exceed the captured peak no matter how long it runs, which is a much stronger
/// guarantee than clamping a runaway loop after the fact. An optional decay is
/// applied as an output envelope, never by multiplying the buffer, so it cannot
/// compound into denormals or silence-then-blowup behaviour.
pub struct SpectralFreeze {
    buf: Vec<f32>,
    write: usize,
    frozen: bool,
    heads: [FreezeHead; 2],
    lp: Biquad,
    lp_drift: Drift,
    rate_drift: Drift,
    ctl: u32,
    /// Attack/release ramp for the frozen layer, 0..1.
    gate: f32,
    gate_target: f32,
    /// Independent one-way decay multiplier. Kept separate from `gate` so the
    /// attack ramp cannot replenish a fading tail into a steady state.
    decay_gain: f32,
    decay_coeff: f32,
    loop_len: f32,
    seg_len: f32,
    tone: f32,
    wander: f32,
    mix: f32,
    rng: Rng,
    sample_rate: f32,
    seed: u64,
}

#[derive(Clone, Copy, Default)]
struct FreezeHead {
    pos: f32,
    phase: f32,
    inc: f32,
    rate: f32,
}

impl SpectralFreeze {
    pub fn new(sample_rate: f32, seed: u64) -> Self {
        let sr = sane_sr(sample_rate);
        let mut f = SpectralFreeze {
            buf: vec![0.0; (sr * 3.0) as usize + 8],
            write: 0,
            frozen: false,
            heads: [FreezeHead::default(); 2],
            lp: Biquad::default(),
            lp_drift: Drift::new(0.09, sr, seed ^ 0xC3),
            rate_drift: Drift::new(0.05, sr, seed ^ 0xD4),
            ctl: 0,
            gate: 0.0,
            gate_target: 0.0,
            decay_gain: 1.0,
            decay_coeff: 1.0,
            loop_len: sr * 1.2,
            seg_len: sr * 0.7,
            tone: 6000.0,
            wander: 0.15,
            mix: 1.0,
            rng: Rng::new(seed ^ 0xE5),
            sample_rate: sr,
            seed,
        };
        f.lp.lowpass(f.tone.min(sr * 0.45), 0.707, sr);
        f.set_decay(f32::INFINITY);
        f
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sane_sr(sample_rate);
        let (loop_s, seg_s) = (
            self.loop_len / self.sample_rate,
            self.seg_len / self.sample_rate,
        );
        self.buf = vec![0.0; (sr * 3.0) as usize + 8];
        self.write = 0;
        self.frozen = false;
        self.heads = [FreezeHead::default(); 2];
        self.lp_drift.set_sample_rate(sr);
        self.rate_drift.set_sample_rate(sr);
        self.loop_len = loop_s * sr;
        self.seg_len = seg_s * sr;
        self.sample_rate = sr;
        self.lp.lowpass(self.tone.min(sr * 0.45), 0.707, sr);
    }

    /// How much recent audio [`SpectralFreeze::freeze`] grabs (0.1..3 s).
    pub fn set_loop_len(&mut self, seconds: f32) {
        let max = (self.buf.len() as f32 / self.sample_rate) - 0.05;
        self.loop_len = (seconds.clamp(0.1, max.max(0.15)) * self.sample_rate).max(64.0);
        self.seg_len = (self.loop_len * 0.6).max(64.0);
    }

    /// Playback-rate wander, 0..1 — a few cents of drift that keeps the pad
    /// breathing instead of standing still.
    pub fn set_wander(&mut self, amount: f32) {
        self.wander = amount.clamp(0.0, 1.0);
    }

    /// Low-pass corner applied to the sustained layer.
    pub fn set_tone(&mut self, hz: f32) {
        self.tone = hz.clamp(200.0, 20000.0);
        self.lp.lowpass(
            self.tone.min(self.sample_rate * 0.45),
            0.707,
            self.sample_rate,
        );
    }

    /// T60 of the sustained layer. Pass `f32::INFINITY` (the default) to hold
    /// forever; the envelope is applied at the output, so "forever" is a gain of
    /// exactly 1.0 and never more.
    pub fn set_decay(&mut self, seconds: f32) {
        let c = if seconds.is_finite() && seconds > 0.0 {
            (-6.9078 / (seconds.max(0.01) * self.sample_rate)).exp()
        } else {
            1.0
        };
        self.decay_coeff = if c.is_finite() {
            c.clamp(0.0, 1.0)
        } else {
            1.0
        };
    }

    pub fn set_mix(&mut self, mix: f32) {
        self.mix = mix.clamp(0.0, 1.0);
    }

    /// Snapshot the last `loop_len` seconds and start sustaining it.
    pub fn freeze(&mut self) {
        self.frozen = true;
        self.gate_target = 1.0;
        self.decay_gain = 1.0;
        let start = self.write as f32 - self.loop_len;
        for (i, h) in self.heads.iter_mut().enumerate() {
            h.pos = start;
            h.rate = 1.0;
            h.inc = 1.0 / self.seg_len.max(64.0);
            // Second head starts half a segment in, so the pair always crossfades.
            h.phase = if i == 0 { 0.0 } else { 0.5 };
        }
    }

    /// Fade the sustained layer out (~1.3 s, deliberately slow so a released
    /// pad dissolves rather than stops) and then resume recording.
    pub fn release(&mut self) {
        self.gate_target = 0.0;
    }

    pub fn is_frozen(&self) -> bool {
        self.frozen
    }

    pub fn reset(&mut self) {
        for v in self.buf.iter_mut() {
            *v = 0.0;
        }
        self.write = 0;
        self.frozen = false;
        self.gate = 0.0;
        self.gate_target = 0.0;
        self.decay_gain = 1.0;
        self.heads = [FreezeHead::default(); 2];
        self.lp.reset();
        self.lp_drift.reset();
        self.rate_drift.reset();
        self.rng = Rng::new(self.seed ^ 0xE5);
        self.ctl = 0;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let dry = sanitize(x);
        if !self.frozen {
            let len = self.buf.len();
            self.buf[self.write] = soft_clip(dry);
            self.write = (self.write + 1) % len;
        }

        // Level envelope, applied to the output only — never to the buffer, so
        // it can neither compound nor feed back. The ramp and the decay are
        // multiplied rather than sharing one state: a single state driven both
        // toward 1.0 and downward settles at a non-zero equilibrium and never
        // actually fades.
        if self.gate_target > self.gate {
            self.gate += (self.gate_target - self.gate) * 0.0008;
        } else if self.gate_target < self.gate {
            self.gate += (self.gate_target - self.gate) * 0.0002;
        }
        self.gate = self.gate.clamp(0.0, 1.0);
        if self.frozen {
            self.decay_gain *= self.decay_coeff;
            if self.decay_gain < 1e-9 {
                self.decay_gain = 0.0; // avoid grinding through denormals
            }
        }
        let env = (self.gate * self.decay_gain).clamp(0.0, 1.0);
        if self.frozen && env < 1e-5 && (self.gate_target <= 0.0 || self.decay_gain < 1e-5) {
            self.frozen = false;
            self.gate = 0.0;
        }

        if !self.frozen {
            return clamp_out(dry);
        }

        // Control-rate modulation: recomputing a biquad per sample is wasteful
        // and the wander is sub-audio anyway.
        let wobble = self.rate_drift.process();
        // The drift must advance every sample. Stepping it inside the
        // control-rate branch below divides its rate by the stride, turning the
        // nominal 0.09 Hz wander into one new target every twelve minutes — a
        // cutoff that is, for any musical purpose, frozen. Only the biquad
        // recomputation belongs behind the stride.
        let d = self.lp_drift.process();
        if self.ctl == 0 {
            let f = (self.tone * (1.0 + 0.35 * d)).clamp(200.0, self.sample_rate * 0.45);
            self.lp.lowpass(f, 0.707, self.sample_rate);
        }
        self.ctl = (self.ctl + 1) & 63;

        let rate = 1.0 + wobble * self.wander * 0.01; // ±17 cents at full wander
        let start = self.write as f32 - self.loop_len;
        let mut wet = 0.0f32;
        for h in self.heads.iter_mut() {
            wet += read_circ(&self.buf, h.pos) * hann(h.phase);
            h.pos += rate * h.rate;
            h.phase += h.inc;
            if h.phase >= 1.0 {
                h.phase -= 1.0;
                // New random start inside the captured window: this is what
                // dissolves the loop point.
                let jitter = self.rng.next_f32() * (self.loop_len - self.seg_len).max(0.0);
                h.pos = start + jitter;
            }
        }

        let wet = self.lp.process(soft_clip(wet)) * env;
        clamp_out(dry * (1.0 - self.mix) + wet * self.mix)
    }
}

// ---------------------------------------------------------------------------
// ReverseSwell
// ---------------------------------------------------------------------------

/// Longest swell [`ReverseSwell::set_length`] accepts, in seconds.
const SWELL_MAX_SECONDS: f32 = 3.5;
/// Length of the rolling capture buffer, in seconds.
///
/// While the swell plays, the read head walks backwards one sample per sample
/// while the record head keeps walking forwards one sample per sample: they
/// separate at *two* samples per sample. A buffer of `n` seconds therefore only
/// supports a swell of `n / 2` seconds — past that the read head laps the
/// record head and spends the rest of the swell replaying whatever was written
/// during it, which under the documented note-on pattern is the note itself, or
/// silence. Since the swell's envelope is convex-rising, the part that is lost
/// is precisely its climax. The buffer must hold the reversed material *and*
/// everything recorded over the top of it.
const SWELL_BUF_SECONDS: f32 = SWELL_MAX_SECONDS * 2.0 + 0.5;

/// A backwards-sounding swell leading into a note.
///
/// **Why this approach.** A true reverse needs the whole gesture before it can
/// be played back, which means latency of at least the swell length — fine for
/// the offline sample-pack renderer, unusable in a live plugin. Instead this
/// block keeps a rolling buffer and, when triggered, walks a read head
/// *backwards* through it. The audio really is time-reversed (not merely
/// fade-in-shaped), it just comes from the recent past rather than the future.
///
/// The intended usage for an instrument voice is [`ReverseSwell::trigger_in`]:
/// arm it at note-on with a delay equal to the swell length, and the swell then
/// reverse-plays the note's own opening and resolves exactly at the trigger
/// point. On top of the reversal it applies the two cues the ear actually uses
/// to hear "backwards" — a convex rising envelope and an upward filter sweep —
/// followed by a hard cut with a 1 ms de-click ramp.
pub struct ReverseSwell {
    buf: Vec<f32>,
    write: usize,
    pos: f32,
    elapsed: f32,
    length: f32,
    pending: f32,
    armed: bool,
    active: bool,
    lp: Biquad,
    ctl: u32,
    from_hz: f32,
    to_hz: f32,
    curve: f32,
    mix: f32,
    sample_rate: f32,
}

impl ReverseSwell {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sane_sr(sample_rate);
        let mut s = ReverseSwell {
            buf: vec![0.0; (sr * SWELL_BUF_SECONDS) as usize + 8],
            write: 0,
            pos: 0.0,
            elapsed: 0.0,
            length: sr * 0.8,
            pending: 0.0,
            armed: false,
            active: false,
            lp: Biquad::default(),
            ctl: 0,
            from_hz: 250.0,
            to_hz: 9000.0,
            curve: 2.5,
            mix: 0.7,
            sample_rate: sr,
        };
        s.lp.lowpass(s.from_hz, 0.707, sr);
        s
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sane_sr(sample_rate);
        let len_s = self.length / self.sample_rate;
        self.buf = vec![0.0; (sr * SWELL_BUF_SECONDS) as usize + 8];
        self.write = 0;
        self.active = false;
        self.armed = false;
        self.length = len_s * sr;
        self.sample_rate = sr;
        self.lp.lowpass(self.from_hz, 0.707, sr);
    }

    /// Swell duration in seconds (0.05..3.5).
    pub fn set_length(&mut self, seconds: f32) {
        self.length = (seconds.clamp(0.05, SWELL_MAX_SECONDS) * self.sample_rate).max(64.0);
    }

    /// Endpoints of the upward filter sweep.
    pub fn set_sweep(&mut self, from_hz: f32, to_hz: f32) {
        self.from_hz = from_hz.clamp(60.0, 18000.0);
        self.to_hz = to_hz.clamp(self.from_hz, 20000.0);
    }

    /// Envelope exponent: 1 is linear, 2.5 (default) holds back then rushes in,
    /// which is the shape a reversed decay actually has.
    pub fn set_curve(&mut self, curve: f32) {
        self.curve = curve.clamp(1.0, 6.0);
    }

    pub fn set_mix(&mut self, mix: f32) {
        self.mix = mix.clamp(0.0, 1.0);
    }

    /// Start the swell now, reverse-reading the audio just recorded.
    pub fn trigger(&mut self) {
        self.pos = self.write as f32;
        self.elapsed = 0.0;
        self.active = true;
        self.armed = false;
        self.lp.reset();
        self.lp.lowpass(self.from_hz, 0.707, self.sample_rate);
    }

    /// Arm the swell to fire `seconds` from now. Call this at note-on with
    /// `seconds == length` so the swell reverse-plays the note's own attack.
    pub fn trigger_in(&mut self, seconds: f32) {
        self.pending = seconds.clamp(0.0, SWELL_MAX_SECONDS) * self.sample_rate;
        self.armed = true;
    }

    pub fn is_active(&self) -> bool {
        self.active || self.armed
    }

    pub fn reset(&mut self) {
        for v in self.buf.iter_mut() {
            *v = 0.0;
        }
        self.write = 0;
        self.active = false;
        self.armed = false;
        self.elapsed = 0.0;
        self.lp.reset();
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let dry = sanitize(x);
        let len = self.buf.len();
        self.buf[self.write] = soft_clip(dry);
        self.write = (self.write + 1) % len;

        if self.armed {
            self.pending -= 1.0;
            if self.pending <= 0.0 {
                self.trigger();
            }
        }
        if !self.active {
            return clamp_out(dry);
        }

        let p = (self.elapsed / self.length).clamp(0.0, 1.0);
        // Convex rise, then a 1 ms de-click ramp so the abrupt reverse "cut"
        // into the note does not become an actual click.
        let tail = ((1.0 - p) * self.length / (self.sample_rate * 0.001)).clamp(0.0, 1.0);
        let env = p.powf(self.curve) * tail;

        if self.ctl == 0 {
            // Exponential sweep: linear in Hz sounds like it stalls at the top.
            let f = self.from_hz * (self.to_hz / self.from_hz).powf(p);
            self.lp.lowpass(
                f.clamp(60.0, self.sample_rate * 0.45),
                0.707,
                self.sample_rate,
            );
        }
        self.ctl = (self.ctl + 1) & 31;

        let raw = read_circ(&self.buf, self.pos);
        self.pos -= 1.0; // backwards through time
        self.elapsed += 1.0;
        if self.elapsed >= self.length {
            self.active = false;
        }

        let wet = self.lp.process(raw) * env;
        clamp_out(dry + soft_clip(wet) * self.mix)
    }
}

// ---------------------------------------------------------------------------
// CombDrift
// ---------------------------------------------------------------------------

const COMB_STAGES: usize = 2;

/// Slowly drifting comb filter — a chorus/flanger hybrid where nothing ever
/// settles. Two stages with different (mutually irrational) drift rates give the
/// seasick, unstable movement of a warped record rather than the tidy periodic
/// sweep of a normal flanger.
///
/// Stability: feedback is clamped to ±0.85, an in-loop one-pole removes the
/// high-frequency ring-up that makes flangers scream, a DC blocker stops offsets
/// integrating, and the write into each line is soft-clipped, so the state is
/// hard-bounded at ±1 even while the delay length is being modulated.
pub struct CombDrift {
    lines: [DelayLine; COMB_STAGES],
    damp: [OnePole; COMB_STAGES],
    lfo: [SineLfo; COMB_STAGES],
    drift: [Drift; COMB_STAGES],
    dc: DcBlock,
    base_ms: f32,
    depth_ms: f32,
    rate_hz: f32,
    feedback: f32,
    mix: f32,
    spread: f32,
    /// Sign-alternating anti-denormal offset (see [`ANTI_DENORMAL`]).
    dn: f32,
    sample_rate: f32,
}

impl CombDrift {
    pub fn new(sample_rate: f32, seed: u64) -> Self {
        let sr = sane_sr(sample_rate);
        let max = (sr * 0.06) as usize + 8;
        CombDrift {
            lines: [DelayLine::new(max), DelayLine::new(max)],
            damp: [OnePole::default(); COMB_STAGES],
            lfo: [SineLfo::new(0.21, sr, 0.0), SineLfo::new(0.13, sr, 0.41)],
            drift: [
                Drift::new(0.08, sr, seed ^ 0x5A),
                Drift::new(0.05, sr, seed ^ 0x6B),
            ],
            dc: DcBlock::new(sr),
            base_ms: 7.0,
            depth_ms: 4.0,
            rate_hz: 0.21,
            feedback: 0.5,
            mix: 0.5,
            spread: 0.35,
            dn: ANTI_DENORMAL,
            sample_rate: sr,
        }
        .init()
    }

    fn init(mut self) -> Self {
        for (i, d) in self.damp.iter_mut().enumerate() {
            d.set_cutoff(
                (6000.0 - 800.0 * i as f32).min(self.sample_rate * 0.45),
                self.sample_rate,
            );
        }
        self
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sane_sr(sample_rate);
        let max = (sr * 0.06) as usize + 8;
        for l in self.lines.iter_mut() {
            *l = DelayLine::new(max);
        }
        for (i, l) in self.lfo.iter_mut().enumerate() {
            l.set_freq(self.rate_hz * if i == 0 { 1.0 } else { 0.62 }, sr);
        }
        for d in self.drift.iter_mut() {
            d.set_sample_rate(sr);
        }
        self.dc = DcBlock::new(sr);
        self.sample_rate = sr;
        for (i, d) in self.damp.iter_mut().enumerate() {
            d.set_cutoff((6000.0 - 800.0 * i as f32).min(sr * 0.45), sr);
        }
    }

    /// Nominal delay (0.3..25 ms). Under ~2 ms it flangers, above ~8 ms it
    /// chorusses.
    pub fn set_base_delay(&mut self, ms: f32) {
        self.base_ms = ms.clamp(0.3, 25.0);
    }

    /// Sweep depth in milliseconds; internally limited so the delay stays
    /// positive and inside the allocated line.
    pub fn set_depth(&mut self, ms: f32) {
        self.depth_ms = ms.clamp(0.0, 20.0);
    }

    pub fn set_rate(&mut self, hz: f32) {
        self.rate_hz = hz.clamp(0.01, 8.0);
        for (i, l) in self.lfo.iter_mut().enumerate() {
            l.set_freq(
                self.rate_hz * if i == 0 { 1.0 } else { 0.62 },
                self.sample_rate,
            );
        }
    }

    /// Feedback, -1..1 (negative inverts, giving the hollow flanger colour).
    /// Clamped to ±0.85 internally.
    pub fn set_feedback(&mut self, fb: f32) {
        self.feedback = fb.clamp(-1.0, 1.0) * 0.85;
    }

    /// How much the random walk overrides the sine sweep, 0..1. At 1 the
    /// movement is fully aperiodic.
    pub fn set_drift(&mut self, amount: f32) {
        self.spread = amount.clamp(0.0, 1.0);
    }

    pub fn set_mix(&mut self, mix: f32) {
        self.mix = mix.clamp(0.0, 1.0);
    }

    pub fn reset(&mut self) {
        for l in self.lines.iter_mut() {
            l.clear();
        }
        for d in self.damp.iter_mut() {
            d.reset();
        }
        for d in self.drift.iter_mut() {
            d.reset();
        }
        self.dc.reset();
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let dry = sanitize(x);
        let inp = self.dc.process(dry);
        let sr_ms = self.sample_rate * 0.001;
        let mut wet = 0.0f32;
        self.dn = -self.dn;
        for i in 0..COMB_STAGES {
            let sine = self.lfo[i].process();
            let walk = self.drift[i].process();
            let m = sine * (1.0 - self.spread) + walk * self.spread;
            let d = (self.base_ms + self.depth_ms * m) * sr_ms;
            let d = d.clamp(2.0, (self.lines[i].len() - 4) as f32);
            let y = self.lines[i].read(d);
            let damped = self.damp[i].process(y);
            self.lines[i].write(soft_clip(inp + damped * self.feedback) + self.dn);
            wet += y;
        }
        wet *= 1.0 / COMB_STAGES as f32;
        clamp_out(dry * (1.0 - self.mix) + wet * self.mix)
    }
}

// ---------------------------------------------------------------------------
// AirBloom
// ---------------------------------------------------------------------------

const AIR_BANDS: usize = 3;

/// A diffuse high-frequency "breath" layer keyed to the input's envelope: the
/// ghost of a sound sitting just behind it.
///
/// The trick to not sounding like tape hiss is twofold. First the noise is split
/// into three narrow bands whose centres wander independently (a static
/// band-passed noise reads as "hiss"; a moving one reads as "air"). Second the
/// envelope follower has a deliberately slow attack, so the layer *blooms in*
/// behind the transient instead of tracking it — the ear reads a noise that
/// arrives with the note as part of the instrument, and a noise that arrives
/// after it as the room.
///
/// No feedback anywhere; the air level is bounded by `0.35 * amount * envelope`.
pub struct AirBloom {
    bands: [Biquad; AIR_BANDS],
    drifts: [Drift; AIR_BANDS],
    contour: Drift,
    hp: Biquad,
    rng: Rng,
    env: f32,
    atk: f32,
    rel: f32,
    amount: f32,
    tone: f32,
    q: f32,
    ctl: u32,
    sample_rate: f32,
    seed: u64,
}

/// Band centres as multiples of the `tone` control.
const AIR_RATIOS: [f32; AIR_BANDS] = [0.55, 1.0, 1.85];

impl AirBloom {
    pub fn new(sample_rate: f32, seed: u64) -> Self {
        let sr = sane_sr(sample_rate);
        let mut a = AirBloom {
            bands: [Biquad::default(); AIR_BANDS],
            drifts: [
                Drift::new(0.23, sr, seed ^ 0x7C),
                Drift::new(0.31, sr, seed ^ 0x8D),
                Drift::new(0.17, sr, seed ^ 0x9E),
            ],
            contour: Drift::new(0.4, sr, seed ^ 0xAF),
            hp: Biquad::default(),
            rng: Rng::new(seed ^ 0xB0),
            env: 0.0,
            atk: 0.0,
            rel: 0.0,
            amount: 0.35,
            tone: 5200.0,
            q: 1.6,
            ctl: 0,
            sample_rate: sr,
            seed,
        };
        a.set_response(0.07, 0.45);
        a.update_bands();
        a.hp.highpass((sr * 0.45).min(1200.0), 0.707, sr);
        a
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sane_sr(sample_rate);
        let (atk_s, rel_s) = (self.atk_seconds(), self.rel_seconds());
        self.sample_rate = sr;
        for d in self.drifts.iter_mut() {
            d.set_sample_rate(sr);
        }
        self.contour.set_sample_rate(sr);
        self.set_response(atk_s, rel_s);
        self.update_bands();
        self.hp.highpass((sr * 0.45).min(1200.0), 0.707, sr);
    }

    fn atk_seconds(&self) -> f32 {
        if self.atk > 0.0 {
            1.0 / (self.atk * self.sample_rate)
        } else {
            0.07
        }
    }
    fn rel_seconds(&self) -> f32 {
        if self.rel > 0.0 {
            1.0 / (self.rel * self.sample_rate)
        } else {
            0.45
        }
    }

    /// Envelope-follower times in seconds. A slow attack is what makes the layer
    /// bloom rather than click.
    pub fn set_response(&mut self, attack_s: f32, release_s: f32) {
        self.atk = 1.0 / (attack_s.clamp(0.001, 2.0) * self.sample_rate);
        self.rel = 1.0 / (release_s.clamp(0.001, 5.0) * self.sample_rate);
        self.atk = self.atk.clamp(1e-6, 1.0);
        self.rel = self.rel.clamp(1e-6, 1.0);
    }

    /// Level of the air layer, 0..1.
    pub fn set_amount(&mut self, amount: f32) {
        self.amount = amount.clamp(0.0, 1.0);
    }

    /// Centre of the air band in Hz (3-9 kHz is the useful range).
    pub fn set_tone(&mut self, hz: f32) {
        self.tone = hz.clamp(500.0, 16000.0);
        self.update_bands();
    }

    /// Band Q: low is airy and wide, high is whistly and vocal.
    pub fn set_q(&mut self, q: f32) {
        self.q = q.clamp(0.4, 12.0);
        self.update_bands();
    }

    fn update_bands(&mut self) {
        let sr = self.sample_rate;
        for i in 0..AIR_BANDS {
            let f = (self.tone * AIR_RATIOS[i]).clamp(100.0, sr * 0.45);
            self.bands[i].bandpass(f, self.q, sr);
        }
    }

    pub fn reset(&mut self) {
        for b in self.bands.iter_mut() {
            b.reset();
        }
        for d in self.drifts.iter_mut() {
            d.reset();
        }
        self.contour.reset();
        self.hp.reset();
        self.rng = Rng::new(self.seed ^ 0xB0);
        self.env = 0.0;
        self.ctl = 0;
    }

    /// Returns the wet air layer alone (useful for sending it somewhere else,
    /// e.g. into a `ShimmerReverb`).
    #[inline]
    pub fn air(&mut self, x: f32) -> f32 {
        let dry = sanitize(x);
        let a = dry.abs().min(1.5);
        // Slow-attack / slower-release follower.
        if a > self.env {
            self.env += (a - self.env) * self.atk;
        } else {
            self.env += (a - self.env) * self.rel;
        }
        // Flush rather than letting the follower grind through the denormal
        // range for seconds after every note (see `ANTI_DENORMAL`).
        self.env = if self.env > 1e-20 {
            self.env.min(1.5)
        } else {
            0.0
        };

        let d0 = self.drifts[0].process();
        let d1 = self.drifts[1].process();
        let d2 = self.drifts[2].process();
        if self.ctl == 0 {
            let sr = self.sample_rate;
            for (i, d) in [d0, d1, d2].iter().enumerate() {
                let f = (self.tone * AIR_RATIOS[i] * (1.0 + 0.3 * d)).clamp(100.0, sr * 0.45);
                self.bands[i].bandpass(f, self.q, sr);
            }
        }
        self.ctl = (self.ctl + 1) & 63;

        let n = self.rng.bipolar();
        let mut band_sum = 0.0f32;
        for b in self.bands.iter_mut() {
            band_sum += b.process(n);
        }
        // Slow contour keeps the breath from being a constant wash.
        let contour = 0.75 + 0.25 * self.contour.process();
        let air = soft_clip(band_sum * 0.9) * self.env * self.amount * contour * 0.35;
        self.hp.process(air)
    }

    /// Dry plus air.
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let dry = sanitize(x);
        clamp_out(dry + self.air(dry))
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::dominant_bin;

    const RATES: [f32; 2] = [44100.0, 96000.0];

    /// Musical-ish test signal: a decaying two-partial tone plus a transient, so
    /// blocks see both a click and a sustained pitch.
    fn test_signal(sr: f32, seconds: f32) -> Vec<f32> {
        let n = (sr * seconds) as usize;
        let mut v = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f32 / sr;
            let env = (-3.0 * t).exp();
            let s = (TAU * 220.0 * t).sin() * 0.6 + (TAU * 440.0 * t).sin() * 0.25;
            let click = if i < 8 { 0.5 } else { 0.0 };
            v.push(s * env * 0.8 + click);
        }
        v
    }

    /// Steady inharmonic drone — used where a *constant* level matters, so that
    /// window-to-window comparisons measure the block and not the source.
    fn steady_signal(sr: f32, seconds: f32) -> Vec<f32> {
        let n = (sr * seconds) as usize;
        (0..n)
            .map(|i| {
                let t = i as f32 / sr;
                ((TAU * 220.0 * t).sin() + (TAU * 331.0 * t).sin() + (TAU * 517.0 * t).sin()) * 0.22
            })
            .collect()
    }

    fn peak(buf: &[f32]) -> f32 {
        buf.iter().fold(0.0f32, |m, &x| m.max(x.abs()))
    }

    fn rms(buf: &[f32]) -> f32 {
        if buf.is_empty() {
            return 0.0;
        }
        (buf.iter().map(|&x| x * x).sum::<f32>() / buf.len() as f32).sqrt()
    }

    fn assert_sane(name: &str, buf: &[f32]) {
        for (i, &s) in buf.iter().enumerate() {
            assert!(s.is_finite(), "{name}: non-finite sample at {i}: {s}");
        }
        let p = peak(buf);
        assert!(p <= 1.5001, "{name}: peak {p} exceeds 1.5");
    }

    fn assert_changed(name: &str, dry: &[f32], wet: &[f32]) {
        let diff: f32 = dry
            .iter()
            .zip(wet)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(
            diff > 0.01,
            "{name}: output is indistinguishable from input (max diff {diff})"
        );
    }

    /// Impulse, then a very long silence. Returns (peak of second 1..2, peak of
    /// the final second, overall peak) so callers can assert on the tail shape.
    fn tail_probe<F: FnMut(f32) -> f32>(sr: f32, seconds: f32, mut f: F) -> (f32, f32, f32) {
        let n = (sr * seconds) as usize;
        let mut early = 0.0f32;
        let mut late = 0.0f32;
        let mut overall = 0.0f32;
        let one = sr as usize;
        for i in 0..n {
            let x = if i == 0 { 1.0 } else { 0.0 };
            let y = f(x);
            assert!(y.is_finite(), "non-finite tail sample at {i}: {y}");
            let a = y.abs();
            overall = overall.max(a);
            if i >= one && i < 2 * one {
                early = early.max(a);
            }
            if i + one >= n {
                late = late.max(a);
            }
        }
        (early, late, overall)
    }

    fn assert_tail_stable(name: &str, early: f32, late: f32, overall: f32) {
        assert!(overall <= 1.5001, "{name}: tail peak {overall} exceeds 1.5");
        assert!(
            late <= early + 1e-4,
            "{name}: tail grew from {early} to {late}"
        );
    }

    // ---- helpers ----

    #[test]
    fn soft_clip_is_bounded_and_finite() {
        for &x in &[
            0.0,
            0.5,
            1.0,
            1.4999,
            1.5,
            100.0,
            -100.0,
            1e30,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
        ] {
            let y = soft_clip(x);
            assert!(y.is_finite(), "soft_clip({x}) = {y}");
            assert!(y.abs() <= 1.0 + 1e-6, "soft_clip({x}) = {y}");
        }
        // Unity slope through the origin.
        assert!((soft_clip(0.001) - 0.001).abs() < 1e-6);
        // C1 continuity at the knee.
        assert!((soft_clip(1.4999) - 1.0).abs() < 1e-3);
        for d in 0..=10 {
            let y = saturate(1.0, d as f32 / 10.0);
            assert!(y.is_finite() && y.abs() <= 1.0);
        }
    }

    #[test]
    fn drift_is_smooth_bounded_and_reproducible() {
        for &sr in &RATES {
            let mut d = Drift::new(0.5, sr, 7);
            let mut prev = d.process();
            let mut max_step = 0.0f32;
            let mut vals = Vec::new();
            for _ in 0..(sr as usize * 4) {
                let v = d.process();
                assert!(v.is_finite() && v.abs() <= 1.0, "drift out of range: {v}");
                max_step = max_step.max((v - prev).abs());
                prev = v;
                vals.push(v);
            }
            assert!(max_step < 0.01, "drift jumped by {max_step}");
            // Actually moves.
            assert!(peak(&vals) > 0.05, "drift is stuck at zero");
            d.reset();
            let replay: Vec<f32> = (0..1000).map(|_| d.process()).collect();
            let mut d2 = Drift::new(0.5, sr, 7);
            let fresh: Vec<f32> = (0..1000).map(|_| d2.process()).collect();
            assert_eq!(replay, fresh, "drift is not reproducible from its seed");
        }
    }

    #[test]
    fn pitch_shifter_transposes_up_an_octave() {
        let sr = 44100.0;
        let mut ps = PitchShifter::new(sr, 60.0);
        ps.set_semitones(12.0);
        let mut out = Vec::new();
        for i in 0..(8192 * 3) {
            let t = i as f32 / sr;
            let y = ps.process((TAU * 220.0 * t).sin() * 0.8);
            if i >= 8192 * 2 {
                out.push(y);
            }
        }
        assert_sane("PitchShifter", &out);
        let bin = dominant_bin(&out[..8192]);
        let expect = 440.0 / (sr / 8192.0);
        assert!(
            (bin as f32 - expect).abs() < 5.0,
            "expected bin ~{expect}, got {bin}"
        );
    }

    // ---- ShimmerReverb ----

    #[test]
    fn shimmer_reverb_is_bounded_and_wet() {
        for &sr in &RATES {
            let mut r = ShimmerReverb::new(sr, 1);
            r.set_decay(6.0);
            r.set_shimmer(1.0);
            r.set_mix(1.0);
            let dry = test_signal(sr, 2.0);
            let wet: Vec<f32> = dry.iter().map(|&x| r.process(x)).collect();
            assert_sane("ShimmerReverb", &wet);
            assert_changed("ShimmerReverb", &dry, &wet);
            assert!(rms(&wet) > 1e-4, "ShimmerReverb produced silence");
        }
    }

    #[test]
    fn shimmer_reverb_tail_never_runs_away() {
        // Worst case: maximum decay, maximum shimmer — the classic blow-up.
        for &sr in &RATES {
            let mut r = ShimmerReverb::new(sr, 2);
            r.set_decay(60.0);
            r.set_shimmer(1.0);
            r.set_mix(1.0);
            let (early, late, overall) = tail_probe(sr, 12.0, |x| r.process(x));
            assert_tail_stable("ShimmerReverb", early, late, overall);
        }
    }

    #[test]
    fn shimmer_reverb_survives_sustained_full_scale_input() {
        // Feeding it a continuous full-scale tone is the other way loops die.
        let sr = 48000.0;
        let mut r = ShimmerReverb::new(sr, 3);
        r.set_decay(30.0);
        r.set_shimmer(1.0);
        r.set_mix(1.0);
        let mut out = Vec::new();
        for i in 0..(sr as usize * 6) {
            let t = i as f32 / sr;
            out.push(r.process((TAU * 330.0 * t).sin()));
        }
        assert_sane("ShimmerReverb sustained", &out);
    }

    #[test]
    fn shimmer_reverb_stereo_is_bounded() {
        let sr = 44100.0;
        let mut r = ShimmerReverb::new(sr, 4);
        r.set_mix(1.0);
        r.set_shimmer(0.8);
        let dry = test_signal(sr, 1.0);
        let mut l = Vec::new();
        let mut rr = Vec::new();
        for &x in &dry {
            let (a, b) = r.process_stereo(x, x * 0.8);
            l.push(a);
            rr.push(b);
        }
        assert_sane("ShimmerReverb L", &l);
        assert_sane("ShimmerReverb R", &rr);
    }

    // ---- ResonatorBank ----

    #[test]
    fn resonator_bank_all_tunings_are_bounded_and_wet() {
        for &sr in &RATES {
            for tuning in [
                BankTuning::Harmonic,
                BankTuning::Chord,
                BankTuning::Inharmonic,
            ] {
                let mut b = ResonatorBank::new(sr, 12, 9);
                b.set_root(220.0);
                b.set_tuning(tuning);
                b.set_decay(4.0);
                b.set_spread(9.0);
                b.set_mix(1.0);
                let dry = test_signal(sr, 2.0);
                let wet: Vec<f32> = dry.iter().map(|&x| b.process(x)).collect();
                assert_sane("ResonatorBank", &wet);
                assert_changed("ResonatorBank", &dry, &wet);
                assert!(rms(&wet) > 1e-5, "ResonatorBank {tuning:?} was silent");
            }
        }
    }

    #[test]
    fn resonator_bank_tail_decays() {
        for &sr in &RATES {
            let mut b = ResonatorBank::new(sr, 16, 11);
            b.set_root(110.0);
            b.set_tuning(BankTuning::Inharmonic);
            b.set_decay(3.0);
            b.set_mix(1.0);
            b.strike(1.0);
            let (early, late, overall) = tail_probe(sr, 12.0, |x| b.process(x));
            assert_tail_stable("ResonatorBank", early, late, overall);
            assert!(late < 1e-3, "ResonatorBank tail failed to decay: {late}");
        }
    }

    #[test]
    fn resonator_bank_survives_on_resonance_drive() {
        // A sine sitting exactly on a mode is the pathological case for a
        // high-Q resonator; the excitation limiter has to hold it.
        let sr = 44100.0;
        let mut b = ResonatorBank::new(sr, 8, 13);
        b.set_root(220.0);
        b.set_tuning(BankTuning::Harmonic);
        b.set_decay(20.0);
        b.set_spread(0.0);
        b.set_mix(1.0);
        let mut out = Vec::new();
        for i in 0..(sr as usize * 8) {
            let t = i as f32 / sr;
            out.push(b.process((TAU * 220.0 * t).sin()));
        }
        assert_sane("ResonatorBank on-resonance", &out);
    }

    #[test]
    fn resonator_bank_chord_tuning_rings_at_chord_tones() {
        let sr = 44100.0;
        let mut b = ResonatorBank::new(sr, 4, 17);
        b.set_root(220.0);
        b.set_chord(&[0.0, 3.0, 7.0]);
        b.set_decay(2.0);
        b.set_mix(1.0);
        b.strike(1.0);
        let out: Vec<f32> = (0..8192).map(|_| b.process_tail()).collect();
        assert_sane("ResonatorBank chord", &out);
        assert!(rms(&out) > 1e-4, "struck chord bank was silent");
        let bin = dominant_bin(&out);
        let root_bin = 220.0 / (sr / 8192.0);
        assert!(
            (bin as f32 - root_bin).abs() < 6.0,
            "chord bank rang at bin {bin}, expected near {root_bin}"
        );
    }

    // ---- TapeWowFlutter ----

    #[test]
    fn tape_wow_flutter_is_bounded_and_warps() {
        for &sr in &RATES {
            let mut t = TapeWowFlutter::new(sr, 21);
            t.set_wow(0.7, 4.0);
            t.set_flutter(8.0, 0.5);
            t.set_saturation(0.5);
            t.set_hf_loss(6000.0);
            let dry = test_signal(sr, 3.0);
            let wet: Vec<f32> = dry.iter().map(|&x| t.process(x)).collect();
            assert_sane("TapeWowFlutter", &wet);
            assert_changed("TapeWowFlutter", &dry, &wet);
        }
    }

    #[test]
    fn tape_wow_flutter_tail_is_silent() {
        for &sr in &RATES {
            let mut t = TapeWowFlutter::new(sr, 22);
            let (early, late, overall) = tail_probe(sr, 11.0, |x| t.process(x));
            assert_tail_stable("TapeWowFlutter", early, late, overall);
            assert!(late < 1e-4, "TapeWowFlutter kept ringing: {late}");
        }
    }

    // ---- GranularStutter ----

    #[test]
    fn granular_stutter_is_bounded_and_glitches() {
        for &sr in &RATES {
            let mut g = GranularStutter::new(sr, 31);
            g.set_grain_size(0.06);
            g.set_density(40.0);
            g.set_pitch(7.0);
            g.set_jitter(0.2, 3.0);
            g.set_reverse_chance(0.5);
            g.set_mix(1.0);
            let dry = test_signal(sr, 2.0);
            let wet: Vec<f32> = dry.iter().map(|&x| g.process(x)).collect();
            assert_sane("GranularStutter", &wet);
            assert_changed("GranularStutter", &dry, &wet);
            assert!(rms(&wet) > 1e-4, "GranularStutter was silent");
        }
    }

    #[test]
    fn granular_stutter_freeze_is_bounded_forever() {
        let sr = 44100.0;
        let mut g = GranularStutter::new(sr, 32);
        g.set_density(60.0);
        g.set_mix(1.0);
        for &x in &test_signal(sr, 1.0) {
            g.process(x);
        }
        g.set_freeze(true);
        let mut early = 0.0f32;
        let mut late = 0.0f32;
        let n = sr as usize * 12;
        for i in 0..n {
            let y = g.process(0.0);
            assert!(y.is_finite());
            if i < sr as usize {
                early = early.max(y.abs());
            }
            if i + sr as usize >= n {
                late = late.max(y.abs());
            }
        }
        assert!(late <= 1.5001, "frozen cloud peak {late}");
        assert!(late <= early + 1e-3, "frozen cloud grew: {early} -> {late}");
        assert!(late > 1e-4, "frozen cloud died, so it is not freezing");
    }

    #[test]
    fn granular_stutter_tail_decays_when_not_frozen() {
        for &sr in &RATES {
            let mut g = GranularStutter::new(sr, 33);
            g.set_density(30.0);
            g.set_mix(1.0);
            let (early, late, overall) = tail_probe(sr, 11.0, |x| g.process(x));
            assert_tail_stable("GranularStutter", early, late, overall);
        }
    }

    // ---- SpectralFreeze ----

    #[test]
    fn spectral_freeze_sustains_without_running_away() {
        for &sr in &RATES {
            let mut f = SpectralFreeze::new(sr, 41);
            f.set_loop_len(1.0);
            f.set_mix(1.0);
            f.set_wander(0.8);
            // Steady, inharmonic source: the level of the sustained layer then
            // reflects the block's behaviour rather than the source's envelope,
            // and no single random loop point can phase-cancel the whole thing.
            let dry = steady_signal(sr, 1.5);
            let wet: Vec<f32> = dry.iter().map(|&x| f.process(x)).collect();
            assert_sane("SpectralFreeze pass-through", &wet);
            let captured = peak(&wet);
            f.freeze();
            let mut early = 0.0f32;
            let mut late = 0.0f32;
            let n = sr as usize * 14;
            let win = sr as usize * 3;
            for i in 0..n {
                let y = f.process(0.0);
                assert!(y.is_finite(), "SpectralFreeze non-finite at {i}");
                assert!(y.abs() <= 1.5001, "SpectralFreeze peak {y} at {i}");
                if i >= sr as usize && i < sr as usize + win {
                    early = early.max(y.abs());
                }
                if i + win >= n {
                    late = late.max(y.abs());
                }
                // The strongest guarantee: a buffer replay can never exceed what
                // was captured, no matter how long it runs.
                assert!(
                    y.abs() <= captured * 1.1 + 1e-3,
                    "freeze exceeded the captured peak {captured}: {y} at {i}"
                );
            }
            assert!(
                late <= early * 1.25 + 1e-3,
                "freeze grew: {early} -> {late}"
            );
            assert!(late > 1e-4, "freeze did not sustain: {late}");
        }
    }

    #[test]
    fn spectral_freeze_release_returns_to_dry() {
        let sr = 48000.0;
        let mut f = SpectralFreeze::new(sr, 42);
        f.set_loop_len(0.5);
        f.set_mix(1.0);
        for &x in &test_signal(sr, 1.0) {
            f.process(x);
        }
        f.freeze();
        for _ in 0..(sr as usize) {
            f.process(0.0);
        }
        f.release();
        let mut last = 0.0f32;
        for _ in 0..(sr as usize * 30) {
            last = f.process(0.0);
        }
        assert!(last.abs() < 1e-3, "release left {last} ringing");
        assert!(!f.is_frozen(), "release did not clear the freeze");
    }

    #[test]
    fn spectral_freeze_decay_fades_out() {
        let sr = 44100.0;
        let mut f = SpectralFreeze::new(sr, 43);
        f.set_loop_len(0.5);
        f.set_mix(1.0);
        f.set_decay(2.0);
        for &x in &steady_signal(sr, 1.0) {
            f.process(x);
        }
        f.freeze();
        let mut late = 0.0f32;
        for i in 0..(sr as usize * 10) {
            let y = f.process(0.0);
            if i > sr as usize * 8 {
                late = late.max(y.abs());
            }
        }
        assert!(late < 1e-3, "finite decay never faded: {late}");
    }

    // ---- ReverseSwell ----

    #[test]
    fn reverse_swell_is_bounded_and_audible() {
        for &sr in &RATES {
            let mut s = ReverseSwell::new(sr);
            s.set_length(0.5);
            s.set_mix(1.0);
            s.trigger_in(0.5);
            let dry = test_signal(sr, 3.0);
            let wet: Vec<f32> = dry.iter().map(|&x| s.process(x)).collect();
            assert_sane("ReverseSwell", &wet);
            assert_changed("ReverseSwell", &dry, &wet);
            assert!(!s.is_active(), "swell never finished");
        }
    }

    #[test]
    fn reverse_swell_envelope_rises() {
        let sr = 44100.0;
        let mut s = ReverseSwell::new(sr);
        s.set_length(1.0);
        s.set_mix(1.0);
        // Fill the buffer with steady material so the shape comes from the
        // envelope, not the source.
        for i in 0..(sr as usize * 2) {
            let t = i as f32 / sr;
            s.process((TAU * 300.0 * t).sin() * 0.6);
        }
        s.trigger();
        let n = sr as usize;
        let mut first = Vec::new();
        let mut last = Vec::new();
        for i in 0..n {
            let y = s.process(0.0);
            assert!(y.is_finite() && y.abs() <= 1.5001);
            if i < n / 8 {
                first.push(y);
            }
            if i > n * 7 / 8 && i < n - (sr as usize / 200) {
                last.push(y);
            }
        }
        assert!(
            rms(&last) > rms(&first) * 3.0,
            "swell did not rise: {} -> {}",
            rms(&first),
            rms(&last)
        );
    }

    #[test]
    fn reverse_swell_tail_is_silent() {
        for &sr in &RATES {
            let mut s = ReverseSwell::new(sr);
            s.set_length(0.4);
            s.trigger();
            let (early, late, overall) = tail_probe(sr, 11.0, |x| s.process(x));
            assert_tail_stable("ReverseSwell", early, late, overall);
            assert!(late < 1e-4, "ReverseSwell kept sounding: {late}");
        }
    }

    // ---- CombDrift ----

    #[test]
    fn comb_drift_is_bounded_and_moves() {
        for &sr in &RATES {
            for fb in [-1.0f32, 1.0] {
                let mut c = CombDrift::new(sr, 51);
                c.set_feedback(fb);
                c.set_depth(6.0);
                c.set_rate(0.5);
                c.set_drift(0.7);
                c.set_mix(1.0);
                let dry = test_signal(sr, 2.0);
                let wet: Vec<f32> = dry.iter().map(|&x| c.process(x)).collect();
                assert_sane("CombDrift", &wet);
                assert_changed("CombDrift", &dry, &wet);
            }
        }
    }

    #[test]
    fn comb_drift_tail_decays() {
        for &sr in &RATES {
            let mut c = CombDrift::new(sr, 52);
            c.set_feedback(1.0);
            c.set_depth(8.0);
            c.set_mix(1.0);
            let (early, late, overall) = tail_probe(sr, 11.0, |x| c.process(x));
            assert_tail_stable("CombDrift", early, late, overall);
            assert!(late < 1e-3, "CombDrift tail failed to decay: {late}");
        }
    }

    // ---- AirBloom ----

    #[test]
    fn air_bloom_is_bounded_and_adds_air() {
        for &sr in &RATES {
            let mut a = AirBloom::new(sr, 61);
            a.set_amount(1.0);
            a.set_tone(6000.0);
            let dry = test_signal(sr, 2.0);
            let wet: Vec<f32> = dry.iter().map(|&x| a.process(x)).collect();
            assert_sane("AirBloom", &wet);
            assert_changed("AirBloom", &dry, &wet);
        }
    }

    #[test]
    fn air_bloom_is_silent_without_input() {
        for &sr in &RATES {
            let mut a = AirBloom::new(sr, 62);
            a.set_amount(1.0);
            let (early, late, overall) = tail_probe(sr, 11.0, |x| a.process(x));
            assert_tail_stable("AirBloom", early, late, overall);
            assert!(late < 1e-3, "AirBloom hissed into silence: {late}");
        }
    }

    // ---- composition ----

    #[test]
    fn full_chain_stays_bounded() {
        // The chain the instrument layer is most likely to build.
        for &sr in &RATES {
            let mut bank = ResonatorBank::new(sr, 12, 71);
            bank.set_root_note(57.0);
            bank.set_tuning(BankTuning::Inharmonic);
            bank.set_decay(5.0);
            bank.set_mix(0.6);
            let mut tape = TapeWowFlutter::new(sr, 72);
            tape.set_saturation(0.4);
            let mut comb = CombDrift::new(sr, 73);
            comb.set_feedback(0.8);
            let mut air = AirBloom::new(sr, 74);
            air.set_amount(0.6);
            let mut rev = ShimmerReverb::new(sr, 75);
            rev.set_decay(20.0);
            rev.set_shimmer(1.0);
            rev.set_mix(0.6);
            let mut gran = GranularStutter::new(sr, 76);
            gran.set_mix(0.3);
            gran.set_density(25.0);

            let dry = test_signal(sr, 2.0);
            let mut out = Vec::with_capacity(dry.len() + sr as usize * 4);
            for &x in &dry {
                let y = rev.process(air.process(comb.process(tape.process(bank.process(x)))));
                out.push(gran.process(y));
            }
            // Four seconds of silence afterwards to catch a slow blow-up.
            for _ in 0..(sr as usize * 4) {
                let y = rev.process(air.process(comb.process(tape.process(bank.process(0.0)))));
                out.push(gran.process(y));
            }
            assert_sane("full chain", &out);
            assert!(rms(&out) > 1e-4, "full chain was silent");
        }
    }

    // -----------------------------------------------------------------
    // Regression tests for defects found by adversarial review
    // -----------------------------------------------------------------

    /// The read head walks backwards while the record head walks forwards, so
    /// they separate at two samples per sample. With a buffer only as long as
    /// the swell, the head is lapped halfway through and the rest of the swell
    /// replays whatever was recorded over the top of it — under the documented
    /// note-on pattern, silence. Because the envelope is convex-rising, what is
    /// lost is exactly the climax: at 2.5 s and beyond the swell used to end in
    /// total silence.
    #[test]
    fn reverse_swell_swells_at_every_documented_length() {
        for &sr in &RATES {
            for &len in &[0.5f32, 1.0, 2.0, 2.5, 3.0, SWELL_MAX_SECONDS] {
                let mut s = ReverseSwell::new(sr);
                s.set_length(len);
                s.set_mix(1.0);
                for i in 0..(sr as usize * 4) {
                    let t = i as f32 / sr;
                    s.process((TAU * 300.0 * t).sin() * 0.6);
                }
                s.trigger();
                // Silence from here on: anything the read head picks up after
                // lapping the record head is this silence, not the recording.
                let n = (sr * len) as usize;
                let mut first = Vec::new();
                let mut last = Vec::new();
                for i in 0..n {
                    let y = s.process(0.0);
                    assert!(y.is_finite() && y.abs() <= 1.5001);
                    if i < n / 8 {
                        first.push(y);
                    }
                    if i > n * 7 / 8 && i < n - (sr as usize / 200) {
                        last.push(y);
                    }
                }
                assert!(
                    rms(&last) > rms(&first) * 3.0 && rms(&last) > 0.05,
                    "swell of {len}s at {sr} Hz did not reach its climax: {} -> {}",
                    rms(&first),
                    rms(&last)
                );
            }
        }
    }

    /// A grain must only ever read history that is still valid when it retires.
    /// A fixed lookback is wrong for any rate but 1: a forward grain closes on
    /// the write head at `rate - 1` samples per sample, so at +24 semitones a
    /// 1.5-grain head start is used up halfway through and the rest of the
    /// grain reads audio a whole buffer old. Backwards grains run off the other
    /// end. Either way the lag jumps by a whole buffer in one sample, which is
    /// what this asserts against.
    #[test]
    fn granular_grains_never_cross_the_write_head() {
        for &sr in &RATES {
            for &(size, semis, rev, jit) in &[
                (GRAIN_MAX_SECONDS, 24.0f32, 0.0f32, 0.0f32),
                (GRAIN_MAX_SECONDS, 24.0, 1.0, 0.0),
                (GRAIN_MAX_SECONDS, 24.0, 0.5, GRAIN_MAX_JITTER),
                (GRAIN_MAX_SECONDS, -24.0, 1.0, GRAIN_MAX_JITTER),
                (0.5, 19.0, 0.0, 0.3),
                (0.14, 19.0, 0.0, 0.02),
                (0.005, 24.0, 1.0, GRAIN_MAX_JITTER),
            ] {
                let mut g = GranularStutter::new(sr, 32);
                g.set_grain_size(size);
                g.set_density(200.0);
                g.set_pitch(semis);
                g.set_jitter(jit, 6.0);
                g.set_reverse_chance(rev);
                g.set_mix(1.0);
                let mut rng = Rng::new(4);
                let mut prev: [Option<(f32, f32)>; MAX_GRAINS] = [None; MAX_GRAINS];
                for i in 0..(sr as usize * 3) {
                    g.process(rng.bipolar() * 0.5);
                    let now = g.grain_lag();
                    for k in 0..MAX_GRAINS {
                        if let (Some((la, pa)), Some((lb, pb))) = (prev[k], now[k]) {
                            // Same grain still running (phase advanced, not reset).
                            if pb > pa {
                                assert!(
                                    (lb - la).abs() < 16.0,
                                    "grain {k} crossed the write head at sample {i} \
                                     (size={size} semis={semis} rev={rev} sr={sr}): \
                                     lag {la} -> {lb}"
                                );
                            }
                        }
                    }
                    prev = now;
                }
            }
        }
    }

    /// Denormal arithmetic costs 10-100x on x86 and Rust never enables FTZ, so
    /// a feedback tail that decays into the denormal range can starve the audio
    /// thread for seconds after every note. Both loops used to spend several
    /// seconds there per impulse.
    #[test]
    fn feedback_loops_never_produce_denormals() {
        let sr = 44100.0;
        fn count(name: &str, f: &mut dyn FnMut(f32) -> f32, sr: f32, secs: f32) {
            let mut denorm = 0usize;
            for i in 0..((sr * secs) as usize) {
                let y = f(if i == 0 { 1.0 } else { 0.0 });
                if y != 0.0 && y.abs() < f32::MIN_POSITIVE {
                    denorm += 1;
                }
            }
            assert_eq!(denorm, 0, "{name}: {denorm} denormal output samples");
        }

        let mut c = CombDrift::new(sr, 1);
        c.set_feedback(1.0);
        c.set_mix(1.0);
        count("CombDrift", &mut |x| c.process(x), sr, 8.0);

        let mut r = ShimmerReverb::new(sr, 1);
        r.set_decay(2.0);
        r.set_mix(1.0);
        count("ShimmerReverb", &mut |x| r.process(x), sr, 20.0);

        let mut b = ResonatorBank::new(sr, 12, 1);
        b.set_decay(1.0);
        b.set_mix(1.0);
        b.strike(1.0);
        count("ResonatorBank", &mut |x| b.process(x), sr, 12.0);

        let mut t = TapeWowFlutter::new(sr, 1);
        count("TapeWowFlutter", &mut |x| t.process(x), sr, 4.0);

        let mut a = AirBloom::new(sr, 1);
        a.set_amount(1.0);
        count("AirBloom", &mut |x| a.process(x), sr, 12.0);
    }

    /// A finite check is not enough on its own: the DC blockers that front
    /// several of these loops hold unbounded state and run *ahead* of the first
    /// `soft_clip`, so a single wildly out-of-range but finite sample used to
    /// drive that state to infinity and leave it there. `CombDrift` went
    /// permanently and silently dead; `ShimmerReverb` lost 99.8% of its output.
    #[test]
    fn blocks_recover_from_out_of_range_input() {
        let sr = 48000.0;
        let nasty = [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            1e38,
            -1e38,
            3.4e38,
            -3.4e38,
        ];
        macro_rules! check {
            ($name:expr, $mk:expr) => {{
                let mut hurt = $mk;
                let mut clean = $mk;
                for k in 0..4000usize {
                    let y = hurt.process(nasty[k % nasty.len()]);
                    assert!(y.is_finite() && y.abs() <= 1.5001, "{}: bad output {y}", $name);
                    clean.process(0.0);
                }
                let (mut eh, mut ec) = (0.0f32, 0.0f32);
                for i in 0..(sr as usize * 2) {
                    let x = (TAU * 220.0 * (i as f32 / sr)).sin() * 0.5;
                    let (a, b) = (hurt.process(x), clean.process(x));
                    assert!(a.is_finite(), "{}: poisoned output {a}", $name);
                    eh += a * a;
                    ec += b * b;
                }
                assert!(
                    eh > ec * 0.25,
                    "{}: still crippled after out-of-range input (energy {eh} vs {ec} for an untouched instance)",
                    $name
                );
            }};
        }
        check!("ShimmerReverb", {
            let mut r = ShimmerReverb::new(sr, 1);
            r.set_mix(1.0);
            r.set_shimmer(1.0);
            r
        });
        check!("CombDrift", {
            let mut c = CombDrift::new(sr, 1);
            c.set_mix(1.0);
            c.set_feedback(1.0);
            c
        });
        check!("TapeWowFlutter", TapeWowFlutter::new(sr, 1));
        check!("ResonatorBank", {
            let mut b = ResonatorBank::new(sr, 12, 1);
            b.set_mix(1.0);
            b
        });
    }

    /// Gain spent on the shifted branch buys sparkle, not length — it comes
    /// back an octave up where the damping removes it. Splitting the budget
    /// proportionally therefore did not trade tail length for shimmer, it just
    /// deleted the reverb: at `set_shimmer(1.0)` the tail measured 100 dB below
    /// the same patch with shimmer off, and its peak over an 8192-sample window
    /// a second after the source stopped rounded to zero.
    #[test]
    fn shimmer_does_not_delete_the_reverb_tail() {
        let sr = 44100.0;
        let mut level = Vec::new();
        for &sh in &[0.0f32, 0.5, 1.0] {
            let mut r = ShimmerReverb::new(sr, 9);
            r.set_decay(20.0);
            r.set_shimmer(sh);
            r.set_mix(1.0);
            for i in 0..(sr as usize / 4) {
                let t = i as f32 / sr;
                r.process((TAU * 220.0 * t).sin() * 0.9 * (1.0 - 4.0 * t).max(0.0));
            }
            let mut at_one_second = 0.0f32;
            for i in 0..(sr as usize * 2) {
                let y = r.process(0.0);
                assert!(y.is_finite() && y.abs() <= 1.5001);
                if i >= sr as usize {
                    at_one_second = at_one_second.max(y.abs());
                }
            }
            level.push(at_one_second);
        }
        assert!(level[0] > 1e-3, "plain reverb tail is missing: {:?}", level);
        assert!(
            level[2] > level[0] * 0.05,
            "full shimmer collapsed the tail: dry-reverb {} vs shimmer {} ({:?})",
            level[0],
            level[2],
            level
        );
        assert!(
            level[1] > level[2],
            "tail should shorten monotonically with shimmer: {:?}",
            level
        );
    }

    /// The pitch-shifted branch feeds itself, so the loop has to decay for
    /// *every* transposition the API accepts, not just the default octave up.
    /// Downward shifts are the awkward case: reading the line slower than it is
    /// written replays each sample more than once, which adds energy even
    /// though the crossfade's amplitude gain is one.
    #[test]
    fn shimmer_tail_decays_at_every_shift() {
        let sr = 44100.0;
        for &semis in &[-24.0f32, -12.0, -7.0, -1.0, 0.0, 1.0, 7.0, 12.0, 19.0, 24.0] {
            let mut r = ShimmerReverb::new(sr, 2);
            r.set_decay(60.0);
            r.set_shimmer(1.0);
            r.set_shimmer_pitch(semis);
            r.set_mix(1.0);
            let one = sr as usize;
            let mut win = [0.0f32; 30];
            for i in 0..(one * 30) {
                let y = r.process(if i == 0 { 1.0 } else { 0.0 });
                assert!(
                    y.is_finite() && y.abs() <= 1.5001,
                    "shimmer {semis} st: bad sample {y} at {i}"
                );
                win[i / one] = win[i / one].max(y.abs());
            }
            // Every second after the first must be quieter than the one before.
            for k in 2..30 {
                assert!(
                    win[k] <= win[k - 1] + 1e-9,
                    "shimmer {semis} st: tail grew in second {k}: {:?}",
                    win
                );
            }
            assert!(
                win[29] < win[1] * 1e-3,
                "shimmer {semis} st: tail is not decaying: {:?}",
                win
            );
        }
    }

    /// Both modulators are scaled by `1 + 0.4 * drift`, so the read head's
    /// worst-case excursion is 1.4x the summed depth. Against a fixed 20 ms
    /// nominal delay the documented maximum depths (12 ms wow + 3 ms flutter)
    /// need 21 ms, so the head ran off the front of the line and the wobble
    /// flattened on one side into a hard clamp.
    #[test]
    fn tape_delay_always_has_room_for_its_own_modulation() {
        for &sr in &RATES {
            for &(wow, fl) in &[(0.0f32, 0.0f32), (2.5, 0.35), (4.0, 0.5), (12.0, 3.0)] {
                let mut t = TapeWowFlutter::new(sr, 21);
                t.set_wow(0.7, wow);
                t.set_flutter(8.0, fl);
                let swing = 1.4 * (t.wow_depth + t.flutter_depth);
                assert!(
                    t.base_delay >= swing + 2.0,
                    "wow={wow}ms flutter={fl}ms at {sr} Hz: {} sample nominal delay \
                     cannot hold a {swing} sample swing",
                    t.base_delay
                );
                assert!(
                    t.base_delay + swing <= (t.line.len() - 4) as f32,
                    "wow={wow}ms flutter={fl}ms at {sr} Hz: modulation runs off the \
                     end of a {} sample line",
                    t.line.len()
                );
            }
        }
    }

    /// ...and the modulation has to actually be there: a steady tone in must
    /// come back out with a wandering period.
    #[test]
    fn tape_really_modulates_the_delay_time() {
        let sr = 44100.0;
        for &(wow, fl, want) in &[
            (0.0f32, 0.0f32, 0.005f32),
            (4.0, 0.5, 0.02),
            (12.0, 3.0, 0.1),
        ] {
            let mut t = TapeWowFlutter::new(sr, 21);
            t.set_wow(0.7, wow);
            t.set_flutter(8.0, fl);
            t.set_saturation(0.0);
            t.set_mix(1.0);
            let mut prev = 0.0f32;
            let mut last_cross = 0.0f32;
            let mut periods: Vec<f32> = Vec::new();
            for i in 0..(sr as usize * 6) {
                let ti = i as f32 / sr;
                let y = t.process((TAU * 400.0 * ti).sin() * 0.7);
                assert!(y.is_finite() && y.abs() <= 1.5001);
                if prev < 0.0 && y >= 0.0 && i > sr as usize {
                    let frac = i as f32 - y / (y - prev);
                    if last_cross > 0.0 {
                        periods.push(frac - last_cross);
                    }
                    last_cross = frac;
                }
                prev = y;
            }
            let mean = periods.iter().sum::<f32>() / periods.len() as f32;
            let dev = periods.iter().fold(0.0f32, |m, &p| m.max((p - mean).abs())) / mean;
            if wow == 0.0 {
                assert!(dev < want, "unmodulated tape wobbled by {dev}");
            } else {
                assert!(
                    dev > want,
                    "wow={wow}ms flutter={fl}ms barely moved the delay ({:.2}% pitch swing)",
                    100.0 * dev
                );
            }
        }
    }

    /// Every setter, at and past both ends of its documented range, across
    /// every sample rate the host might hand us — including ones low enough to
    /// invert the shared `Biquad`'s internal cutoff clamp, which used to panic
    /// inside `f32::clamp`.
    #[test]
    fn parameter_extremes_stay_bounded_at_every_rate() {
        for &sr in &[
            1.0f32, 100.0, 8000.0, 22050.0, 44100.0, 48000.0, 96000.0, 192000.0,
        ] {
            let mut rng = Rng::new(0xDEAD_BEEF);
            for trial in 0..8 {
                let mut r = ShimmerReverb::new(sr, trial);
                r.set_decay(rng.range(0.05, 70.0));
                r.set_shimmer(rng.range(0.0, 1.0));
                r.set_shimmer_pitch(rng.range(-26.0, 26.0));
                r.set_damping(rng.range(100.0, 20000.0));
                r.set_mix(1.0);
                let mut c = CombDrift::new(sr, trial);
                c.set_base_delay(rng.range(0.2, 26.0));
                c.set_depth(rng.range(0.0, 21.0));
                c.set_rate(rng.range(0.0, 9.0));
                c.set_feedback(rng.range(-1.2, 1.2));
                c.set_drift(rng.range(0.0, 1.0));
                c.set_mix(1.0);
                let mut t = TapeWowFlutter::new(sr, trial);
                t.set_wow(rng.range(0.0, 6.0), rng.range(0.0, 13.0));
                t.set_flutter(rng.range(0.0, 45.0), rng.range(0.0, 4.0));
                t.set_saturation(rng.range(0.0, 1.0));
                t.set_hf_loss(rng.range(100.0, 25000.0));
                let mut g = GranularStutter::new(sr, trial);
                g.set_grain_size(rng.range(0.001, 1.2));
                g.set_density(rng.range(0.1, 250.0));
                g.set_pitch(rng.range(-26.0, 26.0));
                g.set_jitter(rng.range(0.0, 1.6), rng.range(0.0, 26.0));
                g.set_reverse_chance(rng.range(0.0, 1.0));
                g.set_spray(rng.range(0.0, 1.0));
                g.set_mix(1.0);
                let mut bank = ResonatorBank::new(sr, rng.below(30) + 1, trial);
                bank.set_root(rng.range(10.0, 9000.0));
                bank.set_tuning(BankTuning::Inharmonic);
                bank.set_decay(rng.range(0.005, 35.0));
                bank.set_decay_tilt(rng.range(0.0, 1.0));
                bank.set_spread(rng.range(0.0, 250.0));
                bank.set_inharmonicity(rng.range(0.0, 0.06));
                bank.set_excite(rng.range(0.0, 20.0));
                bank.set_mix(1.0);
                let mut fz = SpectralFreeze::new(sr, trial);
                fz.set_loop_len(rng.range(0.05, 4.0));
                fz.set_wander(rng.range(0.0, 1.2));
                fz.set_tone(rng.range(100.0, 25000.0));
                fz.set_decay(rng.range(0.0, 10.0));
                fz.set_mix(1.0);
                let mut sw = ReverseSwell::new(sr);
                sw.set_length(rng.range(0.01, 4.0));
                sw.set_sweep(rng.range(10.0, 20000.0), rng.range(10.0, 25000.0));
                sw.set_curve(rng.range(0.5, 7.0));
                sw.set_mix(1.0);
                let mut ab = AirBloom::new(sr, trial);
                ab.set_response(rng.range(0.0005, 3.0), rng.range(0.0005, 6.0));
                ab.set_amount(rng.range(0.0, 1.0));
                ab.set_tone(rng.range(100.0, 20000.0));
                ab.set_q(rng.range(0.1, 15.0));

                bank.strike(1.0);
                sw.trigger();
                let n = ((sr * 1.5) as usize).max(256);
                for i in 0..n {
                    let x = if i < n / 2 { rng.bipolar() } else { 0.0 };
                    if i == n / 2 {
                        fz.freeze();
                    }
                    for (j, y) in [
                        r.process(x),
                        c.process(x),
                        t.process(x),
                        bank.process(x),
                        g.process(x),
                        fz.process(x),
                        sw.process(x),
                        ab.process(x),
                    ]
                    .iter()
                    .enumerate()
                    {
                        assert!(
                            y.is_finite() && y.abs() <= 1.5001,
                            "sr={sr} trial={trial} block={j} sample={i}: {y}"
                        );
                    }
                }
            }
        }
    }

    /// `reset` has to leave nothing of the previous sound behind — no delay
    /// line contents, no filter state, no ringing modes.
    #[test]
    fn reset_leaves_no_ghost() {
        let sr = 44100.0;
        let sig = test_signal(sr, 1.0);
        macro_rules! probe {
            ($name:expr, $blk:expr, $proc:expr, $rst:expr) => {{
                let mut b = $blk;
                for &x in &sig {
                    let _ = $proc(&mut b, x);
                }
                $rst(&mut b);
                let mut worst = 0.0f32;
                for _ in 0..(sr as usize) {
                    worst = worst.max($proc(&mut b, 0.0f32).abs());
                }
                // Only the anti-denormal offset may survive.
                assert!(
                    worst <= ANTI_DENORMAL * 64.0,
                    "{}: {worst} left over after reset",
                    $name
                );
            }};
        }
        probe!(
            "ShimmerReverb",
            {
                let mut r = ShimmerReverb::new(sr, 1);
                r.set_mix(1.0);
                r.set_shimmer(1.0);
                r.set_decay(30.0);
                r
            },
            |b: &mut ShimmerReverb, x| b.process(x),
            |b: &mut ShimmerReverb| b.reset()
        );
        probe!(
            "ResonatorBank",
            {
                let mut r = ResonatorBank::new(sr, 12, 1);
                r.set_mix(1.0);
                r.set_decay(20.0);
                r
            },
            |b: &mut ResonatorBank, x| b.process(x),
            |b: &mut ResonatorBank| b.reset()
        );
        probe!(
            "TapeWowFlutter",
            TapeWowFlutter::new(sr, 1),
            |b: &mut TapeWowFlutter, x| b.process(x),
            |b: &mut TapeWowFlutter| b.reset()
        );
        probe!(
            "GranularStutter",
            {
                let mut g = GranularStutter::new(sr, 1);
                g.set_mix(1.0);
                g
            },
            |b: &mut GranularStutter, x| b.process(x),
            |b: &mut GranularStutter| b.reset()
        );
        probe!(
            "SpectralFreeze",
            {
                let mut f = SpectralFreeze::new(sr, 1);
                f.set_mix(1.0);
                f.freeze();
                f
            },
            |b: &mut SpectralFreeze, x| b.process(x),
            |b: &mut SpectralFreeze| b.reset()
        );
        probe!(
            "CombDrift",
            {
                let mut c = CombDrift::new(sr, 1);
                c.set_mix(1.0);
                c.set_feedback(1.0);
                c
            },
            |b: &mut CombDrift, x| b.process(x),
            |b: &mut CombDrift| b.reset()
        );
        probe!(
            "AirBloom",
            {
                let mut a = AirBloom::new(sr, 1);
                a.set_amount(1.0);
                a
            },
            |b: &mut AirBloom, x| b.process(x),
            |b: &mut AirBloom| b.reset()
        );
        probe!(
            "ReverseSwell",
            {
                let mut s = ReverseSwell::new(sr);
                s.set_mix(1.0);
                s.trigger();
                s
            },
            |b: &mut ReverseSwell, x| b.process(x),
            |b: &mut ReverseSwell| b.reset()
        );
    }

    /// The frozen layer's low-pass is supposed to wander. Stepping its drift
    /// inside the control-rate branch divided that drift's rate by the stride,
    /// which left the cutoff parked on whatever value it happened to start at.
    #[test]
    fn spectral_freeze_tone_actually_wanders() {
        let sr = 44100.0;
        let mut f = SpectralFreeze::new(sr, 41);
        f.set_loop_len(1.0);
        f.set_tone(4000.0);
        f.set_mix(1.0);
        f.set_wander(0.0); // isolate the tone drift from the playback-rate drift
                           // Capture broadband noise, so that where the cutoff sits actually shows
                           // up in the output. A source made of a few low partials sails under any
                           // cutoff the drift can reach and would hide the bug.
        let mut src = Rng::new(77);
        for _ in 0..(sr as usize * 2) {
            f.process(src.bipolar() * 0.5);
        }
        f.freeze();
        for _ in 0..(sr as usize / 2) {
            f.process(0.0);
        }
        // Track brightness (first-difference energy over total) second by second.
        let mut ratios = Vec::new();
        for _ in 0..30 {
            let (mut hi, mut all) = (0.0f32, 0.0f32);
            let mut prev = 0.0f32;
            for _ in 0..(sr as usize) {
                let y = f.process(0.0);
                let d = y - prev;
                prev = y;
                hi += d * d;
                all += y * y;
            }
            ratios.push((hi / all.max(1e-20)).sqrt());
        }
        let lo = ratios.iter().cloned().fold(f32::MAX, f32::min);
        let hi = ratios.iter().cloned().fold(0.0f32, f32::max);
        assert!(
            hi > lo * 1.15,
            "frozen tone never moved over 30 s: brightness stayed in {lo}..{hi}"
        );
    }
}
