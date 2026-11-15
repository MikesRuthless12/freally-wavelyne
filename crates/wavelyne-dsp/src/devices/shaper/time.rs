//! ⛔⛔ **The time shaper** — the input kept in a ring and played back from a drawn distance into
//! its past (TASK-649): the top of the curve is now, lower is further back. A level line plays
//! at speed; a slope falls behind (slower and lower: a half-time, a tape stop) or catches up
//! (faster); a slope steeper than the guide plays backwards; a vertical step jumps (a stutter).
//!
//! How far back the bottom reaches: the cycle itself, one to eight bars, or 2.5, 10 or 20 ms for a
//! wow, a vibrato or a chorus. **Half Time** puts a tape-style slow-down in place of the curve:
//! half speed (an octave down), two thirds (a fifth down, a triplet feel) or a quarter, caught up
//! at every cycle — coming in and going over its **fade** (instant to 16 bars, a glide in speed
//! between it and the drawn curve — or, with nothing drawn, the music at speed — turned back from
//! wherever it is), and resting while the song is stopped.
//!
//! ## ⛔ The click guard, and why it is one read head
//!
//! A jump in where the ring is read is a jump in the waveform. So **a jump is seen coming**: the
//! curve is read `fade` frames ahead every frame, and the moment the read ahead jumps the output
//! fades to nothing, the read jumps in silence, and the output fades back. A restart from a note
//! or a hit (which no read ahead can see) waits out the same fade first. ⚠ **One read head,
//! faded — never two crossfaded**: the patents check's D8 keeps the amp suite's octave off a ring
//! read at half speed by two switched pointers, and this stays clear of that shape too.
//!
//! The read is the crate's fifth-order Lagrange head, or its 32-tap windowed sinc at High quality.

use super::bands::Splitter;
use super::common::{blend, read_past, Ctx, KindCommon};
use super::controls::kind;
use super::state::BANDS;
use super::timing::{self, Cycle};
use crate::delay::{DelayLine, SincKernel};
use crate::device::CHANNELS;
use crate::devices::note::StepClock;

/// A jump is anything faster than this, in samples of ring per frame.
const JUMP: f64 = 16.0;

/// ⛔ How far back the curve's bottom reaches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Range {
    /// One cycle.
    #[default]
    Cycle,
    /// So many bars.
    Bars(f64),
    /// So many milliseconds.
    Milliseconds(f64),
}

impl Range {
    /// The range a selector's position names.
    pub(crate) const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Bars(1.0),
            2 => Self::Bars(2.0),
            3 => Self::Bars(4.0),
            4 => Self::Bars(8.0),
            5 => Self::Milliseconds(2.5),
            6 => Self::Milliseconds(10.0),
            7 => Self::Milliseconds(20.0),
            _ => Self::Cycle,
        }
    }
}

/// ⛔ The time shaper's settings for a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TimeSettings {
    /// How far back the bottom reaches.
    pub(crate) range: Range,
    /// The fade at a jump, frames (0: instant).
    pub(crate) fade: u32,
    /// The sinc head.
    pub(crate) high_quality: bool,
    /// A slow-down's speed in place of the curve, or none.
    pub(crate) half_time: Option<f64>,
    /// ⛔ How long the slow-down takes to come in and to go, frames (0: at once).
    pub(crate) half_time_fade: f64,
}

/// One band's click guard.
#[derive(Clone, Copy, Debug, Default)]
struct Guard {
    /// Frames left until the jump the read ahead saw.
    closing: u32,
    /// Frames into the fade back up (0: open).
    opening: u32,
    /// The distance read ahead last frame, or NaN before the first.
    ahead: f64,
    /// Whether a deferred restart was waiting last frame.
    was_pending: bool,
}

impl Guard {
    /// A fresh guard.
    const fn new() -> Self {
        Self {
            closing: 0,
            opening: 0,
            ahead: f64::NAN,
            was_pending: false,
        }
    }

    /// ⛔ **This frame's gain**, given the distance read `fade` frames ahead and whether a restart
    /// is waiting out the fade (`pending`, frames left).
    fn gain(&mut self, ahead: f64, pending: Option<u32>, fade: u32) -> f64 {
        if fade == 0 {
            self.ahead = ahead;
            return 1.0;
        }
        let jumped = self.ahead.is_finite() && (ahead - self.ahead).abs() > JUMP;
        self.ahead = ahead;
        if jumped && self.closing == 0 {
            self.closing = fade + 1;
            self.opening = 0;
        }
        let fade_f = f64::from(fade);
        let mut gain = 1.0;
        if self.closing > 0 {
            self.closing -= 1;
            gain = f64::from(self.closing) / fade_f;
            if self.closing == 0 {
                self.opening = 1;
            }
        } else if self.opening > 0 {
            gain = f64::from(self.opening) / fade_f;
            self.opening += 1;
            if self.opening > fade {
                self.opening = 0;
            }
        }
        // ⚠ A restart from a note or a hit: the fade down while it waits, then up again.
        match pending {
            Some(left) => {
                gain = gain.min(f64::from(left) / fade_f);
                self.was_pending = true;
            }
            None if self.was_pending => {
                self.was_pending = false;
                self.opening = 1;
                self.closing = 0;
                gain = 0.0;
            }
            None => {}
        }
        gain.clamp(0.0, 1.0)
    }
}

/// ⛔ **The time shaper's state.**
#[derive(Clone, Debug)]
pub(crate) struct TimeShaper {
    /// The input's recent past, per channel.
    rings: [DelayLine; CHANNELS],
    /// The sinc head's kept weights, `[band][channel]`.
    kernels: [[SincKernel; CHANNELS]; BANDS],
    /// Each band taken back out of what was read, `[band][channel]`.
    extractors: [[Splitter; CHANNELS]; BANDS],
    /// Each band's guard.
    guards: [Guard; BANDS],
    /// ⚠ Whether anything has been written since the ring was last emptied — so a reset of a
    /// device whose time shaper never ran does not clear seventy megabytes of silence.
    written: bool,
    /// ⛔ How far in the slow-down is, 0 → 1: it moves towards 1 while one is chosen and the song
    /// plays, towards 0 otherwise, over the fade.
    slow_in: f64,
    /// The slow-down's speed last chosen — what a fade out still plays.
    slow_speed: f64,
    /// The rate.
    rate: f64,
}

/// ⛔ How long the ring is: eight bars at 44 BPM, ⚠ sized from the rate at construction.
const RING_SECONDS: f64 = 43.0;

impl TimeShaper {
    /// A time shaper at `rate`. Allocates the ring (about 44 s a channel).
    pub(crate) fn new(rate: f64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let length = (RING_SECONDS * rate) as usize;
        let extractor = || Splitter::new(200.0, 2_500.0, rate);
        Self {
            rings: [DelayLine::new(length), DelayLine::new(length)],
            kernels: core::array::from_fn(|_| [SincKernel::new(), SincKernel::new()]),
            extractors: core::array::from_fn(|_| [extractor(), extractor()]),
            guards: [Guard::new(); BANDS],
            written: false,
            slow_in: 0.0,
            slow_speed: 1.0,
            rate,
        }
    }

    /// Empty it.
    pub(crate) fn reset(&mut self) {
        if self.written {
            for ring in &mut self.rings {
                ring.reset();
            }
            self.written = false;
        }
        for extractor in self.extractors.iter_mut().flatten() {
            extractor.reset();
        }
        self.guards = [Guard::new(); BANDS];
        self.slow_in = 0.0;
        self.slow_speed = 1.0;
    }

    /// ⛔ **The slow-down this frame**, while it plays or fades: its speed and how far in it is —
    /// towards in while one is chosen and the song plays, towards out (the drawn curve) otherwise,
    /// a frame's share of the fade at a time, so a fade turned back half way comes back from where
    /// it is. ⚠ With the song stopped it rests, as a tape slowed by the song would.
    fn slow_down(&mut self, settings: &TimeSettings, rolling: bool) -> Option<(f64, f64)> {
        if let Some(speed) = settings.half_time {
            self.slow_speed = speed;
        }
        let target = if settings.half_time.is_some() && rolling {
            1.0
        } else {
            0.0
        };
        self.slow_in = if settings.half_time_fade <= 1.0 {
            target
        } else {
            let step = 1.0 / settings.half_time_fade;
            if self.slow_in < target {
                (self.slow_in + step).min(target)
            } else {
                (self.slow_in - step).max(target)
            }
        };
        (self.slow_in > 0.0).then_some((self.slow_speed, self.slow_in))
    }

    /// ⛔ The cycle's length in frames, at `per_beat` frames a quarter note.
    fn cycle_frames(&self, common: &KindCommon, per_beat: f64) -> f64 {
        match common.timing.cycle {
            Cycle::Quarters(quarters) => quarters * per_beat,
            Cycle::Hertz(rate) => self.rate / rate.max(0.01),
        }
    }

    /// ⛔ How far back the bottom of the drawn curve reaches, in frames.
    fn range_frames(&self, settings: &TimeSettings, cycle: f64, per_beat: f64, bar: f64) -> f64 {
        let frames = match settings.range {
            Range::Cycle => cycle,
            Range::Bars(bars) => bars * bar * per_beat,
            Range::Milliseconds(ms) => ms / 1_000.0 * self.rate,
        };
        self.within_ring(frames)
    }

    /// A distance the ring can reach.
    fn within_ring(&self, frames: f64) -> f64 {
        frames.clamp(0.0, self.rings[0].max_delay() - 64.0)
    }

    /// ⛔⛔ **The time shaper over a piece**: the ring written, each band's distance drawn (or the
    /// slow-down's), read through the guard, the bands put back and mixed.
    #[allow(clippy::too_many_lines, clippy::too_many_arguments)]
    pub(crate) fn run(
        &mut self,
        common: &mut KindCommon,
        ctx: &Ctx<'_>,
        clock: &StepClock,
        base: u64,
        settings: &TimeSettings,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let frames = left.len().min(right.len()).min(ctx.beats.len());
        let per_beat = clock.per_beat();
        let cycle = self.cycle_frames(common, per_beat);
        let range = self.range_frames(settings, cycle, per_beat, ctx.bar_quarters);
        // ⛔ A slow-down reaches back over the cycle, whatever the drawn curve's range.
        let slow_range = self.within_ring(cycle);
        let depth = common.settings.depth;
        let split = common.settings.split;
        let bands = if split { BANDS } else { 1 };
        let fade = settings.fade;
        common.restart_delay = fade;
        self.written |= frames > 0;
        for i in 0..frames {
            let x = common.step(ctx, i);
            let (l, r) = (left[i], right[i]);
            self.rings[0].write(l);
            self.rings[1].write(r);
            let mix = common.mix.advance();
            // ⚠ Where the curve will be `fade` frames on — what the guard watches for a jump.
            let ahead_frame = base + i as u64 + u64::from(fade);
            let beats_ahead = clock.beats_at(ahead_frame);
            let free_ahead = common.runner.free_ahead(
                &common.timing,
                f64::from(fade),
                self.rate / common.speed(ctx),
            );
            let (raw_ahead, _) =
                common
                    .runner
                    .position_with(&common.timing, beats_ahead, free_ahead);
            let x_ahead = timing::warp(raw_ahead, common.width(ctx), ctx.swing);
            let pending = common.pending_restart;
            let slow = self.slow_down(settings, ctx.rolling);
            let (split_l, split_r) = if split {
                (common.splitters[0].split(l), common.splitters[1].split(r))
            } else {
                ([l, 0.0, 0.0], [r, 0.0, 0.0])
            };
            let (mut dry_l, mut dry_r, mut wet_l, mut wet_r) = (0.0, 0.0, 0.0, 0.0);
            for band in 0..bands {
                let band_mix = if split {
                    common.band_mix[band].advance()
                } else {
                    1.0
                };
                let (bl, br) = (split_l[band], split_r[band]);
                let at_speed = common.overrides[0][band].is_none()
                    && !ctx.curves.is_drawn(kind::TIME, 0, band);
                let level = bl.abs().max(br.abs());
                let env = common.follow(ctx, i, band, level);
                // ⛔ The drawn curve's distance, and — while a slow-down plays or fades — the
                // slow-down's, the two blended by how far in it is: a fade is a glide in speed
                // from one to the other, never a jump.
                let (y, y_ahead) = (
                    common.value(ctx, 0, band, x, env),
                    common.read(ctx, 0, band, x_ahead),
                );
                let drawn = |y: f64| range * depth * (1.0 - y).max(0.0);
                let (distance, distance_ahead) = match slow {
                    Some((speed, amount)) => {
                        let slowed = |x: f64| slow_range * depth * (1.0 - speed) * x;
                        // ⛔⛔ **What the fade glides from: the drawn curve — or, with nothing
                        // drawn and no bank slot playing, the music at speed** (TASK-653's
                        // fault). ▶ The time shaper's own default is itself a half-speed
                        // slow-down (`shapes::default_a`), so with nothing drawn a fade glided from
                        // half speed: into Half it was no glide at all, and into two thirds or a
                        // quarter it began already slowed.
                        let from = |y: f64| {
                            if at_speed {
                                0.0
                            } else {
                                drawn(y)
                            }
                        };
                        if amount >= 1.0 {
                            (slowed(x), slowed(x_ahead))
                        } else {
                            (
                                amount.mul_add(slowed(x) - from(y), from(y)),
                                amount.mul_add(slowed(x_ahead) - from(y_ahead), from(y_ahead)),
                            )
                        }
                    }
                    None => (drawn(y), drawn(y_ahead)),
                };
                let gain = self.guards[band].gain(distance_ahead, pending, fade);
                let mut read = [0.0; CHANNELS];
                for (channel, out) in read.iter_mut().enumerate() {
                    let ring = &self.rings[channel];
                    // ⚠ The sinc head reaches sixteen frames either side, so it reads only from
                    // further back than that; nearer, the Lagrange head (nothing made late).
                    let raw = if settings.high_quality && distance >= 16.0 {
                        ring.read_sinc_kept(distance, &mut self.kernels[band][channel])
                    } else {
                        read_past(ring, distance)
                    };
                    *out = if split {
                        self.extractors[band][channel].split(raw)[band]
                    } else {
                        raw
                    } * gain;
                }
                if split && common.settings.solo.is_some_and(|solo| solo != band) {
                    continue;
                }
                dry_l += bl;
                dry_r += br;
                wet_l += band_mix.mul_add(read[0] - bl, bl);
                wet_r += band_mix.mul_add(read[1] - br, br);
            }
            (left[i], right[i]) = blend(mix, (dry_l, dry_r), (wet_l, wet_r));
        }
    }
}
