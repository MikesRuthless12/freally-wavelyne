//! Master effects: stereo delay and a Freeverb-style reverb, plus a master
//! waveshaper. All operate on the summed voice output.

use crate::patch::{DelayParams, ReverbParams};

/// A parameter that sets a feedback loop's gain, held to the range the loop is
/// stable over. `clamp` alone passes a `NaN` through, so that is taken as 0.
#[inline]
fn loop_gain(x: f32, lo: f32, hi: f32) -> f32 {
    if x.is_nan() {
        0.0
    } else {
        x.clamp(lo, hi)
    }
}

/// Simple ring-buffer delay line.
struct DelayLine {
    buf: Vec<f32>,
    write: usize,
}

impl DelayLine {
    fn new(max_samples: usize) -> Self {
        DelayLine {
            buf: vec![0.0; max_samples.max(1)],
            write: 0,
        }
    }
    /// ⛔ **At least one sample back** (found by the RC mark, 2026-11-12). The
    /// cell at `write` is the OLDEST in the ring, the one about to be
    /// overwritten, so a delay of 0 — a zero, negative or `NaN` time, which
    /// `as usize` turns into 0 — read four seconds back instead of none.
    /// `max(1)` before `min(len - 1)`, so a one-cell line cannot invert it.
    #[inline]
    fn read(&self, delay_samples: usize) -> f32 {
        let len = self.buf.len();
        let idx = (self.write + len - delay_samples.max(1).min(len - 1)) % len;
        self.buf[idx]
    }
    #[inline]
    fn write(&mut self, v: f32) {
        self.buf[self.write] = v;
        self.write = (self.write + 1) % self.buf.len();
    }
}

pub struct StereoDelay {
    l: DelayLine,
    r: DelayLine,
    sample_rate: f32,
}

impl StereoDelay {
    pub fn new(sample_rate: f32) -> Self {
        let max = (sample_rate * 4.0) as usize; // up to 4 s
        StereoDelay {
            l: DelayLine::new(max),
            r: DelayLine::new(max),
            sample_rate,
        }
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        let max = (sr * 4.0) as usize;
        self.l = DelayLine::new(max);
        self.r = DelayLine::new(max);
        self.sample_rate = sr;
    }
    #[inline]
    pub fn process(&mut self, inl: f32, inr: f32, p: &DelayParams) -> (f32, f32) {
        if !p.enabled {
            return (inl, inr);
        }
        let dl = (p.time_l * self.sample_rate) as usize;
        let dr = (p.time_r * self.sample_rate) as usize;
        let yl = self.l.read(dl);
        let yr = self.r.read(dr);
        // ⛔ **Held below unity** (found by the RC mark, 2026-11-12): a patch
        // arrives whole from a session file or a saved sound, and a feedback of
        // 1 or more grows every echo until the host's bus is `inf`. The library
        // authors 0..=0.85, so no factory sound moves.
        let feedback = loop_gain(p.feedback, -0.95, 0.95);
        // Ping-pong style cross feedback.
        self.l.write(inl + yr * feedback);
        self.r.write(inr + yl * feedback);
        (inl + yl * p.mix, inr + yr * p.mix)
    }
}

// ---- Freeverb ----

struct Comb {
    buf: Vec<f32>,
    idx: usize,
    filter_store: f32,
}
impl Comb {
    fn new(size: usize) -> Self {
        Comb {
            buf: vec![0.0; size.max(1)],
            idx: 0,
            filter_store: 0.0,
        }
    }
    #[inline]
    fn process(&mut self, input: f32, feedback: f32, damp: f32) -> f32 {
        let out = self.buf[self.idx];
        self.filter_store = out * (1.0 - damp) + self.filter_store * damp;
        self.buf[self.idx] = input + self.filter_store * feedback;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}

struct Allpass {
    buf: Vec<f32>,
    idx: usize,
}
impl Allpass {
    fn new(size: usize) -> Self {
        Allpass {
            buf: vec![0.0; size.max(1)],
            idx: 0,
        }
    }
    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let buffered = self.buf[self.idx];
        let out = -input + buffered;
        self.buf[self.idx] = input + buffered * 0.5;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}

const COMB_TUNING: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASS_TUNING: [usize; 4] = [556, 441, 341, 225];
const STEREO_SPREAD: usize = 23;

pub struct Reverb {
    combs_l: Vec<Comb>,
    combs_r: Vec<Comb>,
    allpass_l: Vec<Allpass>,
    allpass_r: Vec<Allpass>,
}

impl Reverb {
    pub fn new(sample_rate: f32) -> Self {
        let scale = sample_rate / 44100.0;
        let s = |n: usize| ((n as f32 * scale) as usize).max(1);
        Reverb {
            combs_l: COMB_TUNING.iter().map(|&t| Comb::new(s(t))).collect(),
            combs_r: COMB_TUNING
                .iter()
                .map(|&t| Comb::new(s(t + STEREO_SPREAD)))
                .collect(),
            allpass_l: ALLPASS_TUNING.iter().map(|&t| Allpass::new(s(t))).collect(),
            allpass_r: ALLPASS_TUNING
                .iter()
                .map(|&t| Allpass::new(s(t + STEREO_SPREAD)))
                .collect(),
        }
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        *self = Reverb::new(sr);
    }
    #[inline]
    pub fn process(&mut self, inl: f32, inr: f32, p: &ReverbParams) -> (f32, f32) {
        if !p.enabled {
            return (inl, inr);
        }
        // ⛔ **Size and damp held to 0..=1** (found by the RC mark, 2026-11-12),
        // the range the comb loop is stable over: a size past ~1.03 puts the
        // comb's gain at or above 1, and a damp outside 0..=2.5 lifts the damping
        // filter's gain at Nyquist above 1. Either grows the tail to `inf`. The
        // library authors size ≤ 0.95 and damp in 0.15..=1, so no factory sound
        // moves.
        // ⚠ The patch's `size` sets only how long it rings (the feedback); no line
        // ever moves (no live patent, 2026-12-05).
        let feedback = 0.28 + loop_gain(p.size, 0.0, 1.0) * 0.7;
        let damp = loop_gain(p.damp, 0.0, 1.0) * 0.4;
        let input = (inl + inr) * 0.5 * 0.015;

        let mut out_l = 0.0;
        let mut out_r = 0.0;
        for c in self.combs_l.iter_mut() {
            out_l += c.process(input, feedback, damp);
        }
        for c in self.combs_r.iter_mut() {
            out_r += c.process(input, feedback, damp);
        }
        for a in self.allpass_l.iter_mut() {
            out_l = a.process(out_l);
        }
        for a in self.allpass_r.iter_mut() {
            out_r = a.process(out_r);
        }

        let wet1 = p.mix * (p.width / 2.0 + 0.5);
        let wet2 = p.mix * ((1.0 - p.width) / 2.0);
        let l = inl + out_l * wet1 + out_r * wet2;
        let r = inr + out_r * wet1 + out_l * wet2;
        (l, r)
    }
}

/// Master waveshaper (soft clip). `amount` 0..1.
#[inline]
pub fn waveshape(x: f32, amount: f32) -> f32 {
    if amount <= 1e-4 {
        return x;
    }
    let k = 1.0 + amount * 9.0;
    (x * k).tanh() / (1.0 + amount)
}
