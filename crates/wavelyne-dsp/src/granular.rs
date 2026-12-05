//! ⛔⛔ **FREALLY HANDSCORE'S GRANULAR, MERGED** — TASK-378 (Handscore's PRD
//! FR-089, its TASK-351). The core behind `Wavelyne Granular Wash` (`devices::wash`).
//!
//! One macro, 0 to 1: a cloud of grains read from the last seconds of the
//! sound itself, some an octave up or down (the shimmer), spread across the
//! stereo field, fed through a feedback echo and four all-pass stages into a
//! wash, and mixed in until, at the top, only the wash is heard.
//!
//! ▶ **Ported, not rewritten — and that is the whole claim.** This is
//! `plugin/src/granular.rs` at Handscore `7949472`, line for line, in `f32` as
//! Handscore ran it. The one change is the knob's glide, which Handscore read
//! from its mixer (`glide_step`, the family's 30 ms) and which is written out
//! here as [`GLIDE_SECONDS`]. ⚠ `tests/the_granulars_measured.rs` holds the
//! device to fingerprints taken from Handscore's own code at three positions, so
//! a "tidy" here that moves one sample is caught by name.
//!
//! ## ⛔ Measured against what Wavelyne already had (TASK-378, 2026-10-31)
//!
//! Kept beside `Wavelyne Pitch Delay` and the strip's `Pitch Mod`, because the three do
//! different jobs. At 100 % this keeps the fundamental (−15 dB) and lays BOTH
//! octaves round it (880 Hz at −3.6 dB, 220 Hz at −11.6 dB against it) while
//! a quarter-second note is still sounding five seconds on. `Wavelyne Pitch Delay` can
//! only transpose its whole cloud one way, losing the fundamental (−74 dB at
//! ±12 st), and costs three times as much; `Pitch Mod` has no octave down
//! (−73 dB) and is gone in 1.6 s. The numbers, and the assertions that make
//! the decision again by name if one of them stops being true, are in
//! `tests/the_granulars_measured.rs`.
//!
//! - ⛔ **At 0 it is not there**: the samples pass untouched, bit for bit.
//! - ⛔ **The same twice**: the scatter is a seeded stream, so an offline print
//!   of one project is the same bytes every time.
//! - ⛔ **The audio thread allocates nothing**: the capture ring (4 s a
//!   channel), the echo's line, the all-passes' lines and the window's table
//!   are allocated in [`Granular::new`], at the host's rate; [`Granular::reset`]
//!   empties them without giving them back, and [`Granular::forget`] (425.2,
//!   DR4') leaves the ring to be emptied only as the grains could read it.
//! - ⛔ **Wavelyne's two changes to Handscore's code** (TASK-387's review),
//!   neither of which moves a fingerprint: the wet side is emptied as the knob
//!   reaches 0, so turned up again it does not replay a stale echo (R2-5); and
//!   a sample that is not a number is silence in the ring and the echo, so one
//!   NaN is one bad sample rather than a wash that answers NaN until a reset
//!   (R2-6).
//! - ⛔ **And a door for a host that keeps it out of its path at 0**
//!   ([`Granular::listen`], 425.2): the off branch on the graph's own `f64`
//!   lanes, writing nothing back — so the strip's Granular at 0 still listens,
//!   as this core always has at 0, and turned up reads the recent past.
//!
//! The macro's curves (how dense, how long, how far back, how much shimmer and
//! echo) are Handscore's first setting by ear, and the owner's ear tunes them
//! (`Live-To-Do.md`).

/// The most grains sounding at once.
pub const MAX_GRAINS: usize = 64;
/// How far back a grain may read, in seconds (the capture ring's length).
const RING_SECONDS: f32 = 4.0;
/// The echo's longest delay, in seconds.
const ECHO_SECONDS: f32 = 1.25;
/// The window's table, read with linear steps.
const WINDOW: usize = 1024;
/// The four all-pass stages' delays, in seconds: prime-ish, so their echoes do
/// not line up.
const DIFFUSER: [f32; 4] = [0.0051, 0.0077, 0.0101, 0.0143];
/// ⛔ **The knob's glide, in seconds** — the family's 30 ms, which Handscore
/// read from its mixer's `GLIDE_SECONDS`. ⚠ Written out rather than shared,
/// because a change to Wavelyne's own glides must not move this sound.
const GLIDE_SECONDS: f32 = 0.030;

/// ⛔ The stream a device draws its core's seed from — its own, so re-rolling
/// it moves nothing else.
const DOMAIN: &str = "fx/granular";

/// ⛔ **The core's seed for a project seeded `project_seed`** — what
/// `Wavelyne Granular Wash` reseeds with whenever `Context::seed` changes.
///
/// ⚠ Handscore seeded each strip from the project's seed and the strip; a
/// device does not know which track it is on, so it is the project's seed
/// through [`DOMAIN`]. Public so a test can build the core a device holds.
#[must_use]
pub fn seed_for(project_seed: u64) -> u64 {
    crate::rng::stream(project_seed, DOMAIN).next_u64()
}

/// One grain: where it reads in the ring, how fast (1, 2 or ½ — the octave),
/// how long, how far it has gone, and where it sits in the stereo field.
#[derive(Clone, Copy, Debug, Default)]
struct Grain {
    live: bool,
    at: f64,
    step: f64,
    len: u32,
    age: u32,
    gain_l: f32,
    gain_r: f32,
}

/// A diffusion all-pass on its own line.
#[derive(Debug)]
struct Allpass {
    line: Vec<f32>,
    at: usize,
}

impl Allpass {
    fn new(len: usize) -> Self {
        Self {
            line: vec![0.0; len.max(1)],
            at: 0,
        }
    }

    fn process(&mut self, x: f32, g: f32) -> f32 {
        let delayed = self.line[self.at];
        let y = delayed - g * x;
        self.line[self.at] = x + g * y;
        self.at = (self.at + 1) % self.line.len();
        y
    }

    /// Empty, keeping the line.
    fn reset(&mut self) {
        self.line.fill(0.0);
        self.at = 0;
    }
}

/// One Granular: its capture ring, its grains, its echo and diffuser, and the
/// knob gliding.
#[derive(Debug)]
pub struct Granular {
    rate: f32,
    ring: [Vec<f32>; 2],
    write: usize,
    grains: [Grain; MAX_GRAINS],
    window: Vec<f32>,
    echo: [Vec<f32>; 2],
    echo_at: usize,
    diffuser: [[Allpass; 4]; 2],
    rng: u64,
    until_next: f32,
    amount: f32,
    glide: f32,
    started: bool,
    /// ⛔ **Whether the wet side holds anything** — the echo line, the
    /// all-passes, a grain — since it was last emptied. R2-5 (TASK-387): see
    /// [`Self::process`]'s off branch.
    wet: bool,
    /// ⛔ **The ring past [`Self::heard`] still holds what was heard before a
    /// [`Self::forget`]** — silence as far as anything reads it, emptied the
    /// moment the grains could (425.2's fix review, DR4').
    stale: bool,
    /// How much of the ring has been written since [`Self::forget`] — from its
    /// start, held at its length. Read only while `stale`.
    heard: usize,
    /// ⚠ How many times its ring has been emptied — for the strip's test that a
    /// reset after listening alone empties nothing big (425.2, DR4').
    #[cfg(test)]
    ring_clears: u32,
}

impl Granular {
    /// ⛔ **Not the audio thread**: everything it will use is allocated here, at
    /// `sample_rate`.
    #[must_use]
    pub fn new(sample_rate: f32, seed: u64) -> Self {
        let rate = sample_rate.max(1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = |seconds: f32| (seconds * rate).ceil() as usize + 2;
        let window = (0..WINDOW)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let phase = i as f32 / (WINDOW - 1) as f32;
                0.5 - 0.5 * (std::f32::consts::TAU * phase).cos()
            })
            .collect();
        let mut granular = Self {
            rate,
            ring: [
                vec![0.0; samples(RING_SECONDS)],
                vec![0.0; samples(RING_SECONDS)],
            ],
            write: 0,
            grains: [Grain::default(); MAX_GRAINS],
            window,
            echo: [
                vec![0.0; samples(ECHO_SECONDS)],
                vec![0.0; samples(ECHO_SECONDS)],
            ],
            echo_at: 0,
            diffuser: std::array::from_fn(|channel| {
                std::array::from_fn(|stage| {
                    // The right channel's lines a little longer: a wider wash.
                    #[allow(clippy::cast_precision_loss)]
                    let spread = 1.0 + 0.11 * channel as f32;
                    Allpass::new(samples(DIFFUSER[stage] * spread))
                })
            }),
            rng: 0,
            until_next: 0.0,
            amount: 0.0,
            // ⚠ Handscore's `glide_step(rate, 1.0)`, written out.
            // ⚠ In `f32`, as this engine is: not `crate::filter::time_coefficient` (an `f64` one).
            glide: 1.0 - (-1.0 / (GLIDE_SECONDS * rate)).exp(),
            started: false,
            wet: false,
            stale: false,
            heard: 0,
            #[cfg(test)]
            ring_clears: 0,
        };
        granular.reseed(seed);
        granular
    }

    /// ⚠ Tests only: how many times its ring has been emptied.
    #[cfg(test)]
    pub(crate) fn ring_clears(&self) -> u32 {
        self.ring_clears
    }

    /// The scatter's stream from `seed`.
    pub fn reseed(&mut self, seed: u64) {
        // SplitMix64 of the seed, never zero (xorshift's one dead state).
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        self.rng = (z ^ (z >> 31)) | 1;
    }

    /// ⛔ **Back to the state [`Self::new`] left it in, under `seed`** — every
    /// line emptied, every grain dead, the knob at rest — **without
    /// allocating**: the lines are filled, never rebuilt. ⚠ Wavelyne's own
    /// addition (Handscore never reset a strip's Granular); a device is reset
    /// for a transport stop or a preset recall, and a render after it must be
    /// the render a fresh one gives.
    pub fn reset(&mut self, seed: u64) {
        for line in &mut self.ring {
            line.fill(0.0);
        }
        #[cfg(test)]
        {
            self.ring_clears += 1;
        }
        self.stale = false;
        self.empty_wet();
        self.restart(seed);
    }

    /// ⛔⛔ **[`Self::reset`], its ring left as it is until something could read
    /// it** — Wavelyne's (425.2's fix review, DR4'), for a host that resets on
    /// the audio thread a core that has only listened. ▶ The ring is 4 s a
    /// channel (about 1.5 MiB at 48 kHz, 6 MiB at 192 kHz): emptied at once, a
    /// reset of a strip whose Granular was never turned cost that memset in the
    /// callback. ⚠ Nothing hears the difference: only the grains read the ring,
    /// and the moment they could ([`Self::process`] off 0) the part not written
    /// since is emptied — none of it once a whole ring has been heard again —
    /// so every sample out is the one a reset core gives. The wet side is
    /// emptied here only if it holds something, as [`Self::listen`] empties it.
    /// No allocation.
    pub fn forget(&mut self, seed: u64) {
        if self.wet {
            self.empty_wet();
        }
        self.stale = true;
        self.heard = 0;
        self.restart(seed);
    }

    /// Everything but the lines where [`Self::new`] left it, under `seed`.
    fn restart(&mut self, seed: u64) {
        self.write = 0;
        self.echo_at = 0;
        self.until_next = 0.0;
        self.amount = 0.0;
        self.started = false;
        self.reseed(seed);
    }

    /// ⛔ **What [`Self::forget`] left in the ring, emptied** — the part not
    /// written since, once, as the grains are about to read (DR4').
    fn empty_stale(&mut self) {
        self.stale = false;
        let heard = self.heard;
        if heard >= self.ring[0].len() {
            return;
        }
        for line in &mut self.ring {
            line[heard..].fill(0.0);
        }
        #[cfg(test)]
        {
            self.ring_clears += 1;
        }
    }

    /// ⚠ While `stale`, `frames` more of the ring written from its start.
    fn heard_more(&mut self, frames: usize) {
        if self.stale {
            self.heard = self.heard.saturating_add(frames).min(self.ring[0].len());
        }
    }

    /// ⛔ **Whether the knob has glided all the way to 0** — from then on the
    /// core at 0 hands the pair back untouched. Wavelyne's (425.2): the
    /// strip's Granular stays in the path until it has, so turning it to 0
    /// fades the wash out over the glide rather than cutting it.
    #[must_use]
    pub fn is_resting(&self) -> bool {
        self.amount == 0.0
    }

    /// ⛔ **Started, with the knob at 0** — so the next knob turned up glides
    /// in from 0, as a core that has been running at 0 does, rather than
    /// starting where it is turned (which is right for a core that begins a
    /// render with its knob already up). Wavelyne's (425.2), for a strip
    /// placed a moment ago, whose core has not yet listened ([`Self::listen`]
    /// starts it this way too). ⚠ The wet side is emptied too if it holds
    /// anything, as the knob reaching 0 empties it (R2-5). No allocation.
    pub fn start_at_rest(&mut self) {
        if self.wet {
            self.empty_wet();
        }
        self.amount = 0.0;
        self.started = true;
    }

    /// ⛔⛔ **Off, and listening — from the graph's own `f64` lanes, writing
    /// nothing back.** Wavelyne's (425.2, DR4): the off branch of
    /// [`Self::process`] for a host that keeps the core out of its path at 0
    /// rather than running it there — the strip, whose Granular at 0 must hand
    /// its block back bit for bit, an `f64` no `f32` can hold included.
    ///
    /// ▶ It does what the off branch does: the wet side emptied once as it
    /// goes quiet (R2-5), the knob at rest and started — so the next turn up
    /// glides in from 0 — and the ring written, each sample narrowed as a
    /// lane is narrowed for [`Self::process`] and one that is not a number
    /// kept as silence (R2-6). So turned up, its grains read the recent past
    /// at once, as `Wavelyne Granular Wash`'s and Handscore's strip's do, rather than
    /// seconds of an empty ring. ⚠ The audio thread: nothing allocated, and
    /// the ring written in runs to its end, so no sample pays a division.
    pub fn listen(&mut self, left: &[f64], right: &[f64]) {
        if self.wet {
            self.empty_wet();
        }
        self.amount = 0.0;
        self.started = true;
        let len = self.ring[0].len();
        let frames = left.len().min(right.len());
        let mut at = 0;
        while at < frames {
            let start = self.write;
            let take = (len - start).min(frames - at);
            for (ring, lane) in self.ring.iter_mut().zip([left, right]) {
                for (slot, sample) in ring[start..start + take]
                    .iter_mut()
                    .zip(&lane[at..at + take])
                {
                    #[allow(clippy::cast_possible_truncation)]
                    let narrowed = *sample as f32;
                    *slot = finite(narrowed);
                }
            }
            self.write = (start + take) % len;
            at += take;
        }
        self.heard_more(frames);
    }

    /// ⛔ **The wet side emptied** — the echo line, the all-passes, every
    /// grain — keeping every line it has. ⚠ No allocation: the audio thread
    /// calls it, at the moment the knob reaches 0.
    fn empty_wet(&mut self) {
        for line in &mut self.echo {
            line.fill(0.0);
        }
        for stage in self.diffuser.iter_mut().flatten() {
            stage.reset();
        }
        self.grains = [Grain::default(); MAX_GRAINS];
        self.wet = false;
    }

    /// The next number of the stream, in [0, 1).
    fn random(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        #[allow(clippy::cast_precision_loss)]
        let unit = (self.rng >> 40) as f32 / (1u64 << 24) as f32;
        unit
    }

    /// **Audio thread.** The pair in place, the knob gliding to `target` (0 to
    /// 1). ⚠ A target that is not a number is 0, and one past the ends is held
    /// to them.
    pub fn process(&mut self, target: f32, left: &mut [f32], right: &mut [f32]) {
        let unit = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let n = left.len().min(right.len());
        let target = unit(target);
        if target == 0.0 && (self.amount == 0.0 || !self.started) {
            // Off: untouched — the ring still listens, so turning it up has a
            // past to read.
            // ⛔⛔ **R2-5 (TASK-387): and the wet side is emptied, once, as it
            // goes quiet.** At 0 the echo line, the all-passes and the grains
            // stood still, so a wash turned down through ten seconds of silence
            // and back up replayed the old note's echo, seconds stale. ⚠ At 0
            // the wet side is not heard, so emptying it here moves nothing that
            // is — and turned up again it starts from what the ring heard since.
            if self.wet {
                self.empty_wet();
            }
            self.amount = 0.0;
            self.started = true;
            self.capture(&left[..n], &right[..n]);
            return;
        }
        // ⛔ DR4': the grains read the ring from here — what a `forget` left in
        // it, not heard since, emptied first.
        if self.stale {
            self.empty_stale();
        }
        if !self.started {
            self.amount = target;
            self.started = true;
        }
        self.wet = true;
        for i in 0..n {
            self.amount += (target - self.amount) * self.glide;
            if (target - self.amount).abs() < 1e-6 {
                self.amount = target;
            }
            let a = self.amount;
            let (dry_l, dry_r) = (left[i], right[i]);
            let len = self.ring[0].len();
            // ⛔ R2-6: a sample that is not a number goes into the ring as
            // silence — heard as it came, on the dry side, and nowhere after.
            self.ring[0][self.write] = finite(dry_l);
            self.ring[1][self.write] = finite(dry_r);
            self.write = (self.write + 1) % len;

            self.until_next -= 1.0;
            if self.until_next <= 0.0 {
                self.spawn(a);
            }
            let (grains_l, grains_r) = self.grains_sample();

            // The echo: the grains and their repeats, fed back.
            let echo_len = self.echo[0].len();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let delay = (((0.25 + 0.95 * a) * self.rate) as usize).clamp(1, echo_len - 1);
            let read = (self.echo_at + echo_len - delay) % echo_len;
            let feedback = 0.75 * a;
            let (back_l, back_r) = (self.echo[0][read], self.echo[1][read]);
            self.echo[0][self.echo_at] = flush(grains_l + back_l * feedback);
            self.echo[1][self.echo_at] = flush(grains_r + back_r * feedback);
            self.echo_at = (self.echo_at + 1) % echo_len;

            // Four all-passes into a wash.
            let g = 0.3 + 0.4 * a;
            let mut wet = [grains_l + back_l, grains_r + back_r];
            for (channel, stages) in self.diffuser.iter_mut().enumerate() {
                for stage in stages {
                    wet[channel] = stage.process(wet[channel], g);
                }
            }
            left[i] = dry_l * (1.0 - a) + wet[0] * a;
            right[i] = dry_r * (1.0 - a) + wet[1] * a;
        }
    }

    /// The ring listening while the knob is off.
    fn capture(&mut self, left: &[f32], right: &[f32]) {
        let len = self.ring[0].len();
        for (l, r) in left.iter().zip(right) {
            // ⛔ R2-6, as above: a NaN heard while off is read later.
            self.ring[0][self.write] = finite(*l);
            self.ring[1][self.write] = finite(*r);
            self.write = (self.write + 1) % len;
        }
        self.heard_more(left.len().min(right.len()));
    }

    /// A new grain, if one is free, and when the next is due: denser, longer,
    /// further back and more shimmering as the knob turns up.
    fn spawn(&mut self, a: f32) {
        let density = 6.0 + 34.0 * a;
        self.until_next = self.rate / density * (0.5 + self.random());
        let Some(slot) = self.grains.iter().position(|g| !g.live) else {
            return;
        };
        let seconds = (0.020 + 0.380 * a.powf(0.7)) * (0.7 + 0.6 * self.random());
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let len = ((seconds * self.rate) as u32).max(16);
        let pick = self.random();
        let step = if pick < 0.35 * a {
            2.0
        } else if pick < 0.55 * a {
            0.5
        } else {
            1.0
        };
        // Far enough back that a grain read fast never passes the write head.
        let reach = f64::from(len) * step + 2.0;
        let scatter = f64::from((0.1 + 2.9 * a * self.random()) * self.rate);
        let back = scatter.max(reach);
        #[allow(clippy::cast_precision_loss)]
        let ring = self.ring[0].len() as f64;
        #[allow(clippy::cast_precision_loss)]
        let at = (self.write as f64 - back).rem_euclid(ring);
        let pan = (self.random() * 2.0 - 1.0) * a;
        let angle = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        // Each grain's level for the cloud's expected overlap, so a denser
        // cloud is not louder.
        let overlap = (density * seconds).max(1.0);
        let gain = std::f32::consts::SQRT_2 / overlap.sqrt();
        self.grains[slot] = Grain {
            live: true,
            at,
            step,
            len,
            age: 0,
            gain_l: gain * angle.cos(),
            gain_r: gain * angle.sin(),
        };
    }

    /// Every sounding grain's sample now, each windowed, then moved on.
    fn grains_sample(&mut self) -> (f32, f32) {
        #[allow(clippy::cast_precision_loss)]
        let ring = self.ring[0].len() as f64;
        let len = self.ring[0].len();
        let (mut sum_l, mut sum_r) = (0.0f32, 0.0f32);
        for grain in self.grains.iter_mut().filter(|g| g.live) {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let index = grain.at as usize % len;
            #[allow(clippy::cast_possible_truncation)]
            let frac = (grain.at - grain.at.floor()) as f32;
            let next = (index + 1) % len;
            let read = |line: &[f32]| line[index] + (line[next] - line[index]) * frac;
            #[allow(clippy::cast_precision_loss)]
            let phase = grain.age as f32 / grain.len as f32 * (WINDOW - 1) as f32;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let w = self.window[(phase as usize).min(WINDOW - 1)];
            sum_l += read(&self.ring[0]) * w * grain.gain_l;
            sum_r += read(&self.ring[1]) * w * grain.gain_r;
            grain.at = (grain.at + grain.step).rem_euclid(ring);
            grain.age += 1;
            if grain.age >= grain.len {
                grain.live = false;
            }
        }
        (sum_l, sum_r)
    }
}

/// A value too small to matter is zero (no denormals in the echo's feedback).
///
/// ⛔ **R2-6 (TASK-387): and so is one that is not a number.** It read
/// `x.abs() < 1e-20`, which a NaN is not — so a NaN went into the echo, the
/// feedback brought it back every lap and the wash was NaN until a reset.
/// ⚠ Every finite value is answered exactly as before.
fn flush(x: f32) -> f32 {
    if x.is_finite() && x.abs() >= 1e-20 {
        x
    } else {
        0.0
    }
}

/// A sample as the ring keeps it: itself, or silence if it is not a number.
fn finite(x: f32) -> f32 {
    if x.is_finite() {
        x
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn sine(hz: f32, seconds: f32, amplitude: f32) -> Vec<f32> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = (seconds * RATE) as usize;
        (0..n)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let t = i as f32 / RATE;
                amplitude * (std::f32::consts::TAU * hz * t).sin()
            })
            .collect()
    }

    /// `input` through a fresh Granular at `amount`, in blocks of 256.
    fn through(input: &[f32], amount: f32, seed: u64) -> (Vec<f32>, Vec<f32>) {
        let mut g = Granular::new(RATE, seed);
        let (mut l, mut r) = (input.to_vec(), input.to_vec());
        for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
            g.process(amount, a, b);
        }
        (l, r)
    }

    fn rms(x: &[f32]) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let n = x.len().max(1) as f32;
        (x.iter().map(|v| v * v).sum::<f32>() / n).sqrt()
    }

    /// The energy at `hz` in `x` (Goertzel).
    fn at(x: &[f32], hz: f32) -> f32 {
        let k = std::f32::consts::TAU * hz / RATE;
        let (mut s1, mut s2) = (0.0f32, 0.0f32);
        for v in x {
            let s = v + 2.0 * k.cos() * s1 - s2;
            s2 = s1;
            s1 = s;
        }
        (s1 * s1 + s2 * s2 - 2.0 * k.cos() * s1 * s2).sqrt()
    }

    #[test]
    fn at_nought_it_is_not_there_bit_for_bit() {
        let input = sine(440.0, 1.0, 0.5);
        let (l, r) = through(&input, 0.0, 7);
        assert!(l
            .iter()
            .zip(&input)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert!(r
            .iter()
            .zip(&input)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
    }

    #[test]
    fn at_the_top_a_note_is_spread_over_seconds() {
        // A note of a quarter of a second, then silence: two seconds after it
        // ends, the wash still sounds; dry, it would be silence.
        let mut input = sine(440.0, 0.25, 0.5);
        input.resize(4 * 48_000, 0.0);
        let (l, r) = through(&input, 1.0, 3);
        let tail = 108_000..132_000;
        let level = rms(&l[tail.clone()]).max(rms(&r[tail]));
        assert!(level > 1e-3, "the echo's tail two seconds on: {level}");
    }

    #[test]
    fn at_the_top_the_shimmer_adds_the_octaves() {
        let input = sine(440.0, 3.0, 0.5);
        let (dry, _) = through(&input, 0.0, 5);
        let (wet, _) = through(&input, 1.0, 5);
        let late = 72_000..;
        for hz in [880.0, 220.0] {
            let gained = at(&wet[late.clone()], hz) / at(&dry[late.clone()], hz).max(1e-6);
            assert!(gained > 10.0, "the octave at {hz} Hz: ×{gained}");
        }
    }

    #[test]
    fn the_same_seed_is_the_same_twice_and_another_is_not() {
        let mut input = sine(330.0, 0.5, 0.4);
        input.resize(2 * 48_000, 0.0);
        let once = through(&input, 0.7, 11);
        let twice = through(&input, 0.7, 11);
        assert!(once
            .0
            .iter()
            .zip(&twice.0)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        let other = through(&input, 0.7, 12);
        assert!(once
            .0
            .iter()
            .zip(&other.0)
            .any(|(a, b)| a.to_bits() != b.to_bits()));
    }

    #[test]
    fn every_position_stays_finite_and_turned_down_it_is_dry_again() {
        let input = sine(440.0, 2.0, 0.9);
        for amount in [0.01, 0.25, 0.5, 0.75, 1.0, f32::NAN, 7.0] {
            let (l, r) = through(&input, amount, 1);
            assert!(l.iter().chain(&r).all(|v| v.is_finite()), "{amount}");
        }
        // Up, then off: once the glide is down, the samples pass untouched
        // again.
        let mut g = Granular::new(RATE, 2);
        let (mut l, mut r) = (input.clone(), input.clone());
        g.process(1.0, &mut l[..48_000], &mut r[..48_000]);
        g.process(0.0, &mut l[48_000..74_000], &mut r[48_000..74_000]);
        let (mut l2, mut r2) = (input[74_000..].to_vec(), input[74_000..].to_vec());
        g.process(0.0, &mut l2, &mut r2);
        assert!(l2
            .iter()
            .zip(&input[74_000..])
            .all(|(a, b)| a.to_bits() == b.to_bits()));
    }

    /// ⛔ **R2-5 (TASK-387): turned off, the wash froze; turned up again, it
    /// played what it held.** At 0 the echo line, the all-passes and the grains
    /// stood still — so a wash turned down through ten seconds of silence and
    /// back up on silence replayed the old note's echo, seconds stale.
    #[test]
    fn turned_back_up_on_silence_it_is_silent() {
        let mut g = Granular::new(RATE, 4);
        let mut note = sine(440.0, 1.0, 0.5);
        let mut other = note.clone();
        g.process(1.0, &mut note, &mut other);
        // ⚠ Down, and ten seconds of silence: the ring (four seconds) holds
        // nothing but silence by the end of it.
        let (mut l, mut r) = (vec![0.0_f32; 480_000], vec![0.0_f32; 480_000]);
        for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
            g.process(0.0, a, b);
        }
        let (mut l, mut r) = (vec![0.0_f32; 96_000], vec![0.0_f32; 96_000]);
        for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
            g.process(1.0, a, b);
        }
        let loudest = l.iter().chain(&r).fold(0.0_f32, |top, v| top.max(v.abs()));
        assert!(
            loudest == 0.0,
            "turned up on silence, the wash played {loudest} from before it was turned down"
        );
    }

    /// ⛔ **R2-6 (TASK-387): one NaN was the end of the wash.** `flush` let a
    /// NaN through (`NaN < 1e-20` is false), the echo fed it back for ever and
    /// the all-passes held it: every sample after it NaN, until a reset.
    /// ⚠ A sample that is not a number goes into the ring as silence — heard
    /// as it came, on the dry side, and nowhere after.
    #[test]
    fn one_bad_sample_is_one_bad_sample_and_not_a_poisoned_wash() {
        for poisoned_while_off in [false, true] {
            let mut g = Granular::new(RATE, 6);
            let (mut l, mut r) = (sine(330.0, 0.5, 0.4), sine(330.0, 0.5, 0.4));
            l[100] = f32::NAN;
            r[200] = f32::INFINITY;
            let first = if poisoned_while_off { 0.0 } else { 0.8 };
            for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
                g.process(first, a, b);
            }
            let (mut l, mut r) = (sine(330.0, 2.0, 0.4), sine(330.0, 2.0, 0.4));
            for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
                g.process(0.8, a, b);
            }
            let bad = l.iter().chain(&r).filter(|v| !v.is_finite()).count();
            assert_eq!(
                bad, 0,
                "{bad} samples were not numbers two seconds on (poisoned while off: {poisoned_while_off})"
            );
            assert!(rms(&l) > 1e-3, "and the wash still sounds");
        }
    }

    /// ⛔ 425.2: **listening from `f64` lanes is the off branch, bit for
    /// bit** — a core that heard a note through [`Granular::listen`] and one
    /// that heard it at 0 through [`Granular::process`] (after the same wash,
    /// turned down) play the same samples when turned up again — across the
    /// ring's end, and past a sample that is not a number.
    #[test]
    fn listening_is_the_off_branch_bit_for_bit() {
        let note = sine(330.0, 0.5, 0.4);
        let mut heard = sine(440.0, 5.0, 0.3);
        heard[1_000] = f32::NAN;
        let (mut by_process, mut by_listen) = (Granular::new(RATE, 8), Granular::new(RATE, 8));
        for g in [&mut by_process, &mut by_listen] {
            let (mut l, mut r) = (note.clone(), note.clone());
            for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
                g.process(0.9, a, b);
            }
            // Down, until the glide has landed.
            let (mut l, mut r) = (vec![0.0_f32; 24_000], vec![0.0_f32; 24_000]);
            for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
                g.process(0.0, a, b);
            }
        }
        let wide: Vec<f64> = heard.iter().map(|x| f64::from(*x)).collect();
        for (a, b) in heard.chunks(256).zip(wide.chunks(256)) {
            let (mut l, mut r) = (a.to_vec(), a.to_vec());
            by_process.process(0.0, &mut l, &mut r);
            by_listen.listen(b, b);
        }
        let turned = |g: &mut Granular| {
            let (mut l, mut r) = (heard.clone(), heard.clone());
            l[1_000] = 0.0;
            r[1_000] = 0.0;
            for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
                g.process(0.8, a, b);
            }
            (l, r)
        };
        let (process_l, process_r) = turned(&mut by_process);
        let (listen_l, listen_r) = turned(&mut by_listen);
        assert!(process_l
            .iter()
            .zip(&listen_l)
            .chain(process_r.iter().zip(&listen_r))
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert!(rms(&listen_l) > 1e-3, "and the wash sounds");
    }

    /// ⛔ Wavelyne's own: a reset Granular is a fresh one, and resetting
    /// allocates nothing a test can see (the lines keep their length).
    #[test]
    fn a_reset_is_a_fresh_one() {
        let mut input = sine(330.0, 0.5, 0.4);
        input.resize(48_000, 0.0);
        let fresh = through(&input, 0.6, 9);
        let mut g = Granular::new(RATE, 1);
        let (mut l, mut r) = (input.clone(), input.clone());
        g.process(1.0, &mut l, &mut r);
        let ring = g.ring[0].len();
        g.reset(9);
        assert_eq!(g.ring[0].len(), ring, "the ring kept, not rebuilt");
        let (mut l, mut r) = (input.clone(), input.clone());
        for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
            g.process(0.6, a, b);
        }
        assert!(l
            .iter()
            .zip(&fresh.0)
            .chain(r.iter().zip(&fresh.1))
            .all(|(a, b)| a.to_bits() == b.to_bits()));
    }

    /// ⛔ 425.2's fix review (DR4'): **a forgotten core plays what a reset one
    /// plays, bit for bit** — whether it only listened or its wash ran, turned
    /// up before or after a whole ring has been heard again — and empties its
    /// ring only when it is turned up with part of it not heard since.
    #[test]
    fn a_forgotten_core_is_a_reset_one() {
        // More than the ring holds, loud: any of it read after would be heard.
        let before = sine(330.0, 4.5, 0.9);
        let later = sine(523.0, 5.1, 0.3);
        for (ran, heard) in [(0.0, 12_288), (1.0, 12_288), (0.0, 194_048)] {
            // A second of it turned up.
            let after = &later[..heard + 48_000];
            let mut forgotten = Granular::new(RATE, 1);
            let mut reset = Granular::new(RATE, 1);
            for core in [&mut forgotten, &mut reset] {
                let (mut l, mut r) = (before.clone(), before.clone());
                for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
                    core.process(ran, a, b);
                }
            }
            forgotten.forget(9);
            reset.reset(9);
            let clears = forgotten.ring_clears();
            let mut outs = Vec::new();
            for core in [&mut forgotten, &mut reset] {
                let (mut l, mut r) = (after.to_vec(), after.to_vec());
                for (index, (a, b)) in l.chunks_mut(256).zip(r.chunks_mut(256)).enumerate() {
                    let amount = if index * 256 < heard { 0.0 } else { 1.0 };
                    core.process(amount, a, b);
                }
                outs.push((l, r));
            }
            assert!(
                outs[0]
                    .0
                    .iter()
                    .zip(&outs[1].0)
                    .chain(outs[0].1.iter().zip(&outs[1].1))
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "ran at {ran}, turned up after {heard}: the forgotten core is not the reset one"
            );
            let emptied = forgotten.ring_clears() - clears;
            let expected = u32::from(heard < forgotten.ring[0].len());
            assert_eq!(emptied, expected, "ran at {ran}, turned up after {heard}");
        }
    }
}
