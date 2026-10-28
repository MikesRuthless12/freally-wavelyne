//! An acoustic kit's strokes (FR-160): at each onset, what was struck — the kick, the snare,
//! the hi-hat (several at once: a kick with the hats), or anything else.
//!
//! - **What the attack added:** a stroke lands on whatever rang before it (a snare's tail, a
//!   kick's, the room's), and a hat's attack is over in milliseconds. So each band's level is
//!   kept sub-frame by sub-frame (a quarter of a hop, ≈ 1.3 ms) through a filter bank run as the
//!   input arrives; at a stroke, its attack is where 400 Hz–15 kHz rose most steeply near the
//!   onset, and what each band added is its mean over the attack's first 20 ms less its level
//!   just before. Under 2 kHz a band that rose less than the table's `rise` added nothing: a
//!   tail swells there on its own (a kick's two heads beating, the room answering).
//! - **Its features:** the share of that added energy in five bands — 40–150 Hz (a kick's
//!   body), 150–400 Hz (a snare's and a tom's shells), 400 Hz–2 kHz, 2–5 kHz (the snare's wires,
//!   the beater's click), 5–15 kHz (the hats' sizzle) — and how noise-like the attack is
//!   (spectral flatness over its first 21 ms, 400 Hz–15 kHz: a hat's sizzle is noise; a tail's
//!   tones mostly sit lower). Read over the stroke's first 85 ms, where the stroke itself is far
//!   louder than any tail: its body's centroid, its flatness, and how far each band has fallen
//!   60 ms on.
//! - **Fixed rules** (the table in `mod.rs`), each piece on its own, so one moment can hold
//!   several: see [`Features::pieces`].

use std::f64::consts::FRAC_1_SQRT_2;

use super::fft::{hann, Complex, RealFft};
use super::frames::{db, samples, sizes, Biquad, Frames};
use super::onsets::Onset;
use super::Detected;

/// The bands' edges (Hz).
const EDGES: [f32; 6] = [40.0, 150.0, 400.0, 2_000.0, 5_000.0, 15_000.0];
/// How long after the onset the decay is read (ms).
const DECAY_MS: f32 = 60.0;
/// How long an attack is read (ms): a closed hat's sizzle is all but over.
const ATTACK_MS: f32 = 20.0;
/// How long before the attack each band's level is read (ms): 20 under 400 Hz (a kick's body,
/// 50 Hz, ripples over less), 10 above (a tail closer to the attack, so less fallen by it).
const BEFORE_MS: [f32; 5] = [20.0, 20.0, 10.0, 10.0, 10.0];
/// How far before the onset and after it the attack is looked for (ms): an onset the spectrum
/// alone placed (a soft hat over a loud tail, no rise in the waveform) can be 15 ms late.
const SEEK_MS: [f32; 2] = [15.0, 3.0];
/// The attack: where the 4 sub-frames after (≈ 5 ms) rose the most over the 4 before, …
const STEEP: usize = 4;
/// … summed over the bands from this one (400 Hz: a tail's low bands swell and ripple).
const STEEP_FROM: usize = 2;
/// The bands under 2 kHz, where a tail swells on its own (`KitRules::rise`).
const SWELLING: usize = 3;

/// What a stroke added, as the rules read it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Features {
    /// Each band's share of the energy the attack added (they sum to 1; all 0 if it added none).
    pub share: [f32; 5],
    /// The attack's spectral flatness over 400 Hz–15 kHz, its first 21 ms (0 tonal … 1 white
    /// noise).
    pub attack_flatness: f32,
    /// The stroke's centroid within 40–400 Hz over its first 85 ms (a kick's body sits under a
    /// tom's).
    pub low: f32,
    /// The stroke's spectral flatness over 150 Hz–15 kHz, its first 85 ms.
    pub flatness: f32,
    /// How far (dB) each band has fallen 60 ms on (`None` when the next stroke came first).
    pub decay: Option<[f32; 5]>,
}

/// The kit's rules' thresholds (the table's [`KIT`](super::KIT)). Shares are of the energy a
/// stroke's attack added, in dB (0: all of it in that band).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KitRules {
    /// Under 2 kHz, a band whose level over the attack rose less than this (dB) over its level
    /// before added nothing: a tail swells there by itself (a kick's two heads beating, the room
    /// answering a kick or a tom), where a shell struck anew rises further.
    pub rise: f32,
    /// A kick: 40–150 Hz holds at least this share, its body's centroid (40–400 Hz) under
    /// `kick_hz` (a tom's, a floor tom's too, is higher).
    pub kick_low: f32,
    pub kick_hz: f32,
    /// A snare (or a rimshot, brushes on the head): 150–400 Hz (its shell) at least
    /// `snare_body`, and noise-like (flatness at least `noise`: a tom, a conga, a timbale are
    /// tones). Its wires aren't asked for: a ghost note's are lost under the hat ringing before.
    pub snare_body: f32,
    pub noise: f32,
    /// A cross-stick: 400 Hz–2 kHz (the rim's woody click) at least `click`, the shell between
    /// `click_body` (a timbale's holds more, a woodblock has none), the wires between
    /// `click_wires` (a timbale's are fewer).
    pub click: f32,
    pub click_body: [f32; 2],
    pub click_wires: [f32; 2],
    /// A brush sweep: noisier than `sweep_noise`, its 2–5 kHz swelling — `sweep_swell` dB
    /// louder 60 ms on — not dying.
    pub sweep_noise: f32,
    pub sweep_swell: f32,
    /// A hat, open or closed: the shell under `hat_body` (a splash or crash cymbal's, a
    /// tambourine's head, hold more), 5–15 kHz at least `hat_sizzle`, the attack flatter than
    /// `hat_noise` (a triangle, claves, a ride's bell are tones), and 400 Hz–2 kHz (its plates'
    /// lowest modes) at least `hat_mid` (a shaker's beads have next to nothing there) — or
    /// nothing heard there at all, under what rang before.
    pub hat_body: f32,
    pub hat_sizzle: f32,
    pub hat_mid: f32,
    pub hat_noise: f32,
    /// A hat's foot or a splashed hat: 40–150 Hz under `chick_low`, 400 Hz–2 kHz at least
    /// `chick_mid`, 2–5 kHz at least `chick_sizzle`, flatter than `chick_noise`, its shell band
    /// `chick_rise` dB louder 60 ms on (the room answering a short chick; a crash cymbal's holds
    /// steady) and its top not swelling past `chick_swell` (a brush sweep's does).
    pub chick_low: f32,
    pub chick_mid: f32,
    pub chick_sizzle: f32,
    pub chick_noise: f32,
    pub chick_rise: f32,
    pub chick_swell: f32,
    /// A hat with a kick: 5–15 kHz at least `under_kick` (a kick's beater adds a little there).
    pub under_kick: f32,
    /// A hat with a snare: 5–15 kHz at least `under_snare` (a snare's wires and its own noise
    /// add less), and that band not `under_snare_swell` dB louder 60 ms on (a hat's sizzle
    /// dies; a brush's noise, and the room, build there).
    pub under_snare: f32,
    pub under_snare_swell: f32,
}

impl Features {
    /// The pieces the rules hear: `(kick, snare, hat, other)` — several at once (a kick with
    /// the hats), `other` when none of the three (a tom, a cymbal, a cowbell).
    pub fn pieces(&self) -> (bool, bool, bool, bool) {
        let r = &super::KIT;
        let s = self.share.map(|v| 10.0 * v.max(1e-12).log10());
        // How far each band fell 60 ms on; unknown (the next stroke came first): no fall.
        let fell = self.decay.unwrap_or([0.0; 5]);
        let within = |[lo, hi]: [f32; 2], v: f32| (lo..=hi).contains(&v);
        let kick = s[0] >= r.kick_low && self.low < r.kick_hz;
        let snare = !kick
            && ((s[1] >= r.snare_body && self.flatness >= r.noise)
                || (s[2] >= r.click && within(r.click_body, s[1]) && within(r.click_wires, s[3]))
                || (self.flatness >= r.sweep_noise && -fell[3] >= r.sweep_swell));
        let hat = if kick {
            s[4] >= r.under_kick
        } else if snare {
            s[4] >= r.under_snare && -fell[4] < r.under_snare_swell
        } else {
            (s[1] <= r.hat_body
                && s[4] >= r.hat_sizzle
                && self.attack_flatness >= r.hat_noise
                && (s[2] >= r.hat_mid || self.share[2] <= 0.0))
                || (s[0] <= r.chick_low
                    && s[2] >= r.chick_mid
                    && s[3] >= r.chick_sizzle
                    && self.flatness >= r.chick_noise
                    && -fell[1] >= r.chick_rise
                    && -fell[4] < r.chick_swell)
        };
        (kick, snare, hat, !(kick || snare || hat))
    }
}

/// A Hann-windowed transform of the input from a sample: its FFT, window, samples and bins.
struct Spectrum {
    fft: RealFft,
    hann: Vec<f32>,
    buf: Vec<f32>,
    bins: Vec<Complex>,
}

impl Spectrum {
    /// One over `size` samples. Allocates.
    fn new(size: usize) -> Self {
        Self {
            fft: RealFft::new(size),
            hann: hann(size),
            buf: vec![0.0; size],
            bins: vec![Complex::ZERO; size / 2 + 1],
        }
    }

    /// The bins of the window from `start`, from 0 Hz.
    fn of(&mut self, frames: &Frames, start: u64) -> &[Complex] {
        frames.copy(start, &mut self.buf);
        for (x, w) in self.buf.iter_mut().zip(&self.hann) {
            *x *= w;
        }
        self.fft.forward(&self.buf, &mut self.bins);
        &self.bins
    }
}

/// The kit's strokes at one rate.
pub struct Kit {
    /// The stroke's spectrum (`size` samples) and each band's first and last bin.
    size: usize,
    spectrum: Spectrum,
    bands: [(usize, usize); 5],
    bin_hz: f32,
    /// Its power at the stroke and `decay` on.
    attack: Vec<f32>,
    later: Vec<f32>,
    /// The attack's own spectrum (half a frame), and its first and last bin over 400 Hz–15 kHz.
    short: Spectrum,
    short_band: (usize, usize),
    decay: u64,
    /// The filter bank: each band's two high-pass and two low-pass sections (fourth-order
    /// edges, as a crossover's).
    filters: [[Biquad; 4]; 5],
    /// A sub-frame (samples), the latest hop's samples, and each sub-frame's mean square in each
    /// band — sub-frame `j` (samples `j·sub` on) at `j & mask` — before the first, silence.
    sub: usize,
    hop_buf: Vec<f32>,
    levels: Vec<[f32; 5]>,
    mask: usize,
    /// In sub-frames: how far before and after the onset the attack is looked for, the attack,
    /// and each band's span before it.
    seek: [i64; 2],
    span: usize,
    before: [usize; 5],
    /// How many past samples it reads at most.
    reach: usize,
    /// The stroke heard, waiting for its decay.
    pending: Option<Onset>,
}

impl Kit {
    /// A kit at `rate`, its onsets handed on up to `lag` samples after they began. Allocates.
    pub fn new(rate: f32, lag: u64) -> Self {
        let (frame, hop) = sizes(rate);
        // Twice the hop's frame: 85 ms at 48 kHz (93 at 44.1), at every rate the same span.
        let size = 2 * frame;
        let bin_hz = rate / size as f32;
        let bin = |hz: f32| ((hz / bin_hz).round() as usize).clamp(1, size / 2);
        let bands = std::array::from_fn(|b| (bin(EDGES[b]), bin(EDGES[b + 1]) - 1));
        let short = frame / 2;
        let short_bin = |hz: f32| ((hz * short as f32 / rate).round() as usize).clamp(1, short / 2);
        let decay = samples(DECAY_MS, rate) as u64;
        // The bank's corners held under the Nyquist frequency (at the lowest rates the top
        // bands close up).
        let corner = |hz: f32| f64::from(hz.min(0.45 * rate));
        let filters = std::array::from_fn(|b| {
            let high = Biquad::high(rate, corner(EDGES[b]), FRAC_1_SQRT_2);
            let low = Biquad::low(rate, corner(EDGES[b + 1]), FRAC_1_SQRT_2);
            [high, high, low, low]
        });
        let sub = hop / 4;
        let subs = |ms: f32| ((ms * rate / 1_000.0 / sub as f32).round() as usize).max(1);
        let seek = SEEK_MS.map(|ms| subs(ms) as i64);
        let span = subs(ATTACK_MS);
        let before = BEFORE_MS.map(subs);
        // A stroke is told at the latest when its decay has been heard and every onset before
        // then handed on, a hop on.
        let reach = decay as usize + size + lag as usize;
        let back = seek[0] as usize + STEEP + 1 + before.iter().max().copied().unwrap_or(0);
        let kept = ((reach + hop) / sub + back + 1).next_power_of_two();
        Self {
            size,
            spectrum: Spectrum::new(size),
            bands,
            bin_hz,
            attack: vec![0.0; size / 2 + 1],
            later: vec![0.0; size / 2 + 1],
            short: Spectrum::new(short),
            short_band: (short_bin(400.0), short_bin(EDGES[5])),
            decay,
            filters,
            sub,
            hop_buf: vec![0.0; hop],
            levels: vec![[0.0; 5]; kept],
            mask: kept - 1,
            seek,
            span,
            before,
            reach,
            pending: None,
        }
    }

    /// How many past samples it reads at most.
    pub fn reach(&self) -> usize {
        self.reach
    }

    /// One hop heard (each hop, before its onsets): each band's level over its sub-frames.
    pub fn track(&mut self, frames: &Frames) {
        let (sub, mask) = (self.sub, self.mask);
        let end = frames.end();
        let hop = self.hop_buf.len();
        frames.copy(end - hop as u64, &mut self.hop_buf);
        let first = (end / sub as u64) as usize - hop / sub;
        for (i, chunk) in self.hop_buf.chunks_exact(sub).enumerate() {
            let level = &mut self.levels[(first + i) & mask];
            for (l, chain) in level.iter_mut().zip(&mut self.filters) {
                let mut sum = 0.0f64;
                for &x in chunk {
                    let y = chain.iter_mut().fold(f64::from(x), |y, s| s.step(y));
                    sum += y * y;
                }
                *l = (sum / sub as f64) as f32;
            }
        }
    }

    /// Band `b`'s mean square over the `n` sub-frames from `from`.
    fn mean(&self, b: usize, from: i64, n: usize) -> f32 {
        let sum: f32 = (from..from + n as i64)
            .map(|j| usize::try_from(j).map_or(0.0, |j| self.levels[j & self.mask][b]))
            .sum();
        sum / n as f32
    }

    /// An onset (in order): the stroke before it is told (its decay cut short if this came
    /// first), and this one waits for its own.
    pub fn onset(&mut self, frames: &Frames, onset: Onset, out: &mut impl FnMut(Detected)) {
        if let Some(p) = self.pending.take() {
            self.tell(frames, p, onset.at, out);
        }
        self.pending = Some(onset);
    }

    /// One hop, after its onsets: the stroke waiting is told once its decay has been heard and
    /// every onset before then handed on (`horizon`).
    pub fn hop(&mut self, frames: &Frames, horizon: u64, out: &mut impl FnMut(Detected)) {
        if let Some(p) = self.pending {
            if horizon >= p.at + self.decay + self.size as u64 {
                self.pending = None;
                self.tell(frames, p, u64::MAX, out);
            }
        }
    }

    fn tell(&mut self, frames: &Frames, p: Onset, next: u64, out: &mut impl FnMut(Detected)) {
        let f = self.features(frames, p.at, next);
        let (kick, snare, hat, other) = f.pieces();
        out(Detected::Stroke {
            at: p.at,
            kick,
            snare,
            hat,
            other,
            level_db: p.level_db,
        });
    }

    /// The share of the energy the attack near `at` added in each band.
    fn added(&self, at: u64) -> [f32; 5] {
        let level_db = |e: f32| 10.0 * e.max(1e-14).log10();
        let rose = |b: usize, k: i64, n: usize| {
            level_db(self.mean(b, k, n)) - level_db(self.mean(b, k - n as i64, n))
        };
        // The attack: where the bands from 400 Hz rose most steeply.
        let onset = (at / self.sub as u64) as i64;
        let (mut attack, mut steepest) = (onset, f32::MIN);
        for k in onset - self.seek[0]..=onset + self.seek[1] {
            let steep: f32 = (STEEP_FROM..5).map(|b| rose(b, k, STEEP).max(0.0)).sum();
            if steep > steepest {
                (attack, steepest) = (k, steep);
            }
        }
        // Each band's mean over the attack less its level before (a sub-frame's gap between).
        let added: [f32; 5] = std::array::from_fn(|b| {
            let before = self.mean(b, attack - 1 - self.before[b] as i64, self.before[b]);
            let during = self.mean(b, attack, self.span);
            let swell = b < SWELLING && level_db(during) - level_db(before) < super::KIT.rise;
            if swell {
                0.0
            } else {
                (during - before).max(0.0)
            }
        });
        let total = added.iter().sum::<f32>();
        if total > 0.0 {
            added.map(|e| e / total)
        } else {
            [0.0; 5]
        }
    }

    /// The stroke at `at`'s features, the next one at `next`.
    pub fn features(&mut self, frames: &Frames, at: u64, next: u64) -> Features {
        let share = self.added(at);
        let (lo, hi) = self.short_band;
        let short = &self.short.of(frames, at)[lo..=hi];
        let attack_flatness = flatness_of(short.iter().map(|b| b.norm_sqr()));
        power(self.spectrum.of(frames, at), &mut self.attack);
        let decayed = at + self.decay + self.size as u64 <= next;
        if decayed {
            power(self.spectrum.of(frames, at + self.decay), &mut self.later);
        }
        let (attack, later) = (&self.attack, &self.later);
        let band = |s: &[f32], (lo, hi): (usize, usize)| s[lo..=hi].iter().sum::<f32>();
        let (from, hi) = (self.bands[0].0, self.bands[1].1);
        let (mut moment, mut sum) = (0.0f32, 0.0f32);
        for (k, &p) in attack.iter().enumerate().take(hi + 1).skip(from) {
            moment += k as f32 * self.bin_hz * p;
            sum += p;
        }
        let low = moment / sum.max(1e-20);
        let flatness = flatness_of(attack[self.bands[1].0..=self.bands[4].1].iter().copied());
        let decay = decayed.then(|| {
            std::array::from_fn(|b| {
                let raw = band(attack, self.bands[b]);
                let now = band(later, self.bands[b]);
                db(f64::from(raw)) - db(f64::from(now))
            })
        });
        Features {
            share,
            attack_flatness,
            low,
            flatness,
            decay,
        }
    }

    /// Forgets everything heard.
    pub fn reset(&mut self) {
        self.pending = None;
        for chain in &mut self.filters {
            for s in chain {
                s.reset();
            }
        }
        self.levels.fill([0.0; 5]);
    }
}

/// `bins`' power into `out`.
fn power(bins: &[Complex], out: &mut [f32]) {
    for (o, b) in out.iter_mut().zip(bins) {
        *o = b.norm_sqr();
    }
}

/// The spectral flatness of `power` (the geometric mean over the arithmetic: 0 tonal … 1 white
/// noise).
fn flatness_of(power: impl Iterator<Item = f32>) -> f32 {
    let (mut logs, mut sum, mut n) = (0.0f64, 0.0f64, 0.0f64);
    for p in power {
        let p = f64::from(p) + 1e-20;
        logs += p.ln();
        sum += p;
        n += 1.0;
    }
    ((logs / n).exp() / (sum / n)) as f32
}
