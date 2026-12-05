//! TD-PSOLA (PRD FR-041, FR-044; roadmap TASK-047): a voice re-pitched with
//! its formants kept.
//!
//! Each pitch period of the input is a grain: two periods of the wave around
//! its pitch mark ([`crate::marks`]), Hann-windowed. Laying those grains down
//! closer together raises the pitch and further apart lowers it, while each
//! grain keeps the wave's shape inside it — the vocal tract's resonances, the
//! formants — so the voice is the same voice at another pitch. Reading each
//! grain faster or slower as it is laid down moves the formants instead
//! (the Shifter's Formant).
//!
//! ⛔ **The grains are rendered a sample at a time, as they are heard**, never
//! laid out ahead: so a grain may be cut around any mark the input has reached
//! by the moment it is *heard*, and the latency is set by the quality wanted
//! rather than by two grain lengths. Each grain is cut a period before it is
//! heard — no earlier, so the marks are as new as they can be: in Mix
//! ([`crate::modes`]) the mark nearest each grain's place has always been
//! heard; in Tracking, 4 ms behind the voice, the nearest heard is a period
//! or two back. ⛔ Either way a grain is two whole periods long, so grains
//! laid a period apart always meet (code review, v0.4.0: Tracking's were held
//! to ±3.5 ms, and a low voice dipped between them, or fell back to the dry
//! voice and clicked).
//!
//! Unvoiced input — a consonant, a breath, silence — passes through untouched
//! (the same latency), and the voiced and unvoiced paths crossfade over 3 ms,
//! so a word's edges never click.

use crate::marks::Marks;
use crate::ring::Ring;

/// The most grains alive at once: a voice shifted two octaves up with its
/// formants an octave down overlaps sixteen.
pub const MAX_GRAINS: usize = 24;
/// The Hann window's table.
const HANN: usize = 1_024;
/// The voiced and unvoiced paths' crossfade, in seconds.
const FADE: f32 = 0.003;
/// The widest half-grain, in seconds: a whole pitch period either side of its
/// mark down to 83 Hz (a grain two periods long keeps the formants; under
/// 83 Hz it is held to ±12 ms).
const GRAIN: f32 = 0.012;
/// How far ahead of its place a grain is cut, in periods: a little more than
/// its half, for a voice falling as it is cut.
const CUT_AHEAD: f32 = 1.25;
/// How far back a new run of marks is carried, in seconds.
const BACKFILL: f32 = 0.03;
/// The ring's length, in seconds: Mix's latency, a formant-lowered grain's
/// reach either side and the marks' search, with room to spare.
const RING: f32 = 0.125;

/// One grain being heard.
#[derive(Debug, Clone, Copy, Default)]
struct Grain {
    /// Its centre in the output, and the mark it was cut around in the input.
    syn: f64,
    ana: f64,
    /// Its half-length in the output, in frames, and its reciprocal.
    half: f32,
    inv_half: f32,
    /// Input frames read per output frame (the formant ratio).
    step: f32,
}

/// What the output should be at the moment being rendered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Synth {
    /// Whether the moment is voiced (else the input passes as it is).
    pub voiced: bool,
    /// Output pitch over input pitch (2 is an octave up).
    pub ratio: f32,
    /// Formant shift as a frequency ratio (1 keeps them).
    pub formant: f32,
    /// How much of the shifted voice is heard against the voice as it was,
    /// 0–1 (Tune: all of it; the Shifter: its Mix).
    pub mix: f32,
}

/// The shifter.
#[derive(Debug, Clone)]
pub struct Psola {
    ring: Ring<[f32; 2]>,
    latency: usize,
    /// The widest half-grain, in input frames.
    grain: f32,
    backfill: f64,
    marks: Marks,
    grains: [Grain; MAX_GRAINS],
    live: usize,
    /// The next grain's place in the output, during a voiced run.
    next: Option<f64>,
    /// 0 = unvoiced path, 1 = shifted.
    fade: f32,
    fade_step: f32,
    hann: Vec<f32>,
}

impl Psola {
    /// A shifter for `sample_rate` (allocates: off the audio thread),
    /// `latency` frames behind its input — at most Mix's
    /// ([`crate::modes::Mode`]).
    pub fn new(sample_rate: f32, latency: usize) -> Self {
        Self {
            ring: Ring::new(((RING * sample_rate) as usize).max(4 * latency + 64)),
            latency,
            grain: GRAIN * sample_rate,
            backfill: f64::from(BACKFILL * sample_rate),
            marks: Marks::default(),
            grains: [Grain::default(); MAX_GRAINS],
            live: 0,
            next: None,
            fade: 0.0,
            fade_step: 1.0 / (FADE * sample_rate).max(1.0),
            hann: (0..=HANN)
                .map(|i| 0.5 + 0.5 * (std::f32::consts::PI * i as f32 / HANN as f32).cos())
                .collect(),
        }
    }

    /// Another latency — never more than the ring was built for (Mix's).
    /// ⚠ The caller resets it (`Repitch::set_mode`).
    pub fn set_mode(&mut self, latency: usize) {
        self.latency = latency.min(self.ring.len() / 4);
    }

    /// The frames of latency it adds now.
    pub fn latency(&self) -> usize {
        self.latency
    }

    /// Forget everything heard. ⚠ The ring is not cleared (64 KiB at 48 kHz,
    /// on the audio thread), only restarted: nothing reads a frame written
    /// before.
    pub fn reset(&mut self) {
        self.ring.restart();
        self.marks.clear();
        self.live = 0;
        self.next = None;
        self.fade = 0.0;
    }

    /// The window at `x` (0 = centre, 1 = edge).
    fn window(&self, x: f32) -> f32 {
        let at = x.abs().min(1.0) * HANN as f32;
        let i = at as usize;
        let frac = at - i as f32;
        let a = self.hann[i];
        let b = self.hann[(i + 1).min(HANN)];
        a + (b - a) * frac
    }

    /// Input frame `i` (zero outside what has been written).
    fn at(&self, i: i64) -> [f32; 2] {
        if i < 0 || i as u64 >= self.ring.written() {
            [0.0; 2]
        } else {
            self.ring.at(i as u64)
        }
    }

    /// The input's first `lanes` channels at fractional position `pos`
    /// (cubic interpolation; the rest are 0).
    fn read(&self, pos: f64, lanes: usize) -> [f32; 2] {
        let i = pos.floor();
        let t = (pos - i) as f32;
        let i = i as i64;
        // all four neighbours written (nearly always): read them straight
        let (a, b, c, d) = if i >= 1 && ((i + 2) as u64) < self.ring.written() {
            let i = i as u64;
            (
                self.ring.at(i - 1),
                self.ring.at(i),
                self.ring.at(i + 1),
                self.ring.at(i + 2),
            )
        } else {
            (self.at(i - 1), self.at(i), self.at(i + 1), self.at(i + 2))
        };
        let mut out = [0.0; 2];
        for (ch, v) in out.iter_mut().enumerate().take(lanes) {
            let (y0, y1, y2, y3) = (a[ch], b[ch], c[ch], d[ch]);
            let c1 = 0.5 * (y2 - y0);
            let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
            let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
            *v = ((c3 * t + c2) * t + c1) * t + y1;
        }
        out
    }

    /// Lay down the grain centred at `syn` in the output, cut `reach` frames
    /// ahead of it; returns where the next goes.
    fn cut(&mut self, syn: f64, synth: &Synth, step: f32, reach: f64) -> f64 {
        let Some(mark) = self.marks.nearest(syn) else {
            return syn + f64::from(self.grain);
        };
        let period = f64::from(mark.period);
        let next = syn + period / f64::from(synth.ratio);
        // the nearest mark heard: within two periods of its place, and as far
        // again as the grain is cut ahead of it (Tracking's are behind it)
        if (mark.at - syn).abs() > 2.0 * period + reach {
            return next;
        }
        let half = mark.period.min(self.grain) / step;
        if self.live < MAX_GRAINS {
            self.grains[self.live] = Grain {
                syn,
                ana: mark.at,
                half,
                inv_half: 1.0 / half,
                step,
            };
            self.live += 1;
        }
        next
    }

    /// Take one input frame (`input`, both channels the voice; `lanes` of
    /// them rendered — one for a mono vocal), whose pitch period is `period`
    /// frames (0: unvoiced), and give the output frame `latency` behind it,
    /// shaped by `synth`.
    pub fn tick(&mut self, input: [f32; 2], lanes: usize, period: f32, synth: &Synth) -> [f32; 2] {
        self.ring.push(input);
        let newest = self.ring.written() - 1;
        let ring = &self.ring;
        self.marks.follow(newest, period, self.backfill, |i| {
            let f = ring.at(i);
            f[0] + f[1]
        });

        let u = newest as f64 - self.latency as f64;
        let dry = self.at(u as i64);
        if !synth.voiced {
            self.next = None;
        } else if self.next.is_none() {
            // ⛔ a run begins on a mark within a period of now, so an in-tune
            // voice comes back as it went in — and waits for one: grains laid
            // on a grid of their own would come back shifted by up to half a
            // period
            self.next = self
                .marks
                .nearest(u)
                .filter(|m| (m.at - u).abs() <= f64::from(m.period))
                .map(|m| m.at);
        }

        // ⛔ a shift that is not a number shifts nothing: `clamp` lets NaN
        // through, and the loop below would wait for a place that never comes
        // (code review, v0.4.0)
        let held = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { 1.0 };
        let ratio = Synth {
            ratio: held(synth.ratio, 0.25, 4.0),
            ..*synth
        };
        let step = held(synth.formant, 0.5, 2.0);
        let ahead = if period > 1.0 {
            CUT_AHEAD * period
        } else {
            self.grain
        };
        let reach = f64::from(ahead.min(self.grain) / step);
        while let Some(syn) = self.next {
            if syn - reach > u {
                break;
            }
            self.next = Some(self.cut(syn, &ratio, step, reach));
        }

        let (mut acc, mut sum) = ([0.0f32; 2], 0.0f32);
        let mut i = 0;
        while i < self.live {
            let g = self.grains[i];
            let offset = u - g.syn;
            if offset > f64::from(g.half) {
                self.live -= 1;
                self.grains[i] = self.grains[self.live];
                continue;
            }
            if offset > -f64::from(g.half) {
                let w = self.window(offset as f32 * g.inv_half);
                let x = self.read(g.ana + offset * f64::from(g.step), lanes);
                acc[0] += w * x[0];
                acc[1] += w * x[1];
                sum += w;
            }
            i += 1;
        }
        let wet = if self.live == 0 {
            dry
        } else {
            let norm = sum.max(1.0);
            [acc[0] / norm, acc[1] / norm]
        };
        let target = if synth.voiced && self.live > 0 {
            1.0
        } else {
            0.0
        };
        self.fade = if target > self.fade {
            (self.fade + self.fade_step).min(1.0)
        } else {
            (self.fade - self.fade_step).max(0.0)
        };
        let heard = self.fade * synth.mix;
        [
            dry[0] + (wet[0] - dry[0]) * heard,
            dry[1] + (wet[1] - dry[1]) * heard,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus;
    use crate::detect::hz_to_midi;

    const RATE: f32 = 48_000.0;

    /// `x` (mono) through a shifter at `ratio`, its period known (`hz`),
    /// voiced from 20 ms in — as the detector would hear it.
    fn shifted(x: &[f32], hz: f32, ratio: f32, formant: f32, latency: usize) -> Vec<f32> {
        let mut p = Psola::new(RATE, latency);
        x.iter()
            .enumerate()
            .map(|(i, &v)| {
                let voiced = i >= 960;
                let synth = Synth {
                    voiced,
                    ratio,
                    formant,
                    mix: 1.0,
                };
                p.tick([v, v], 1, if voiced { RATE / hz } else { 0.0 }, &synth)[0]
            })
            .collect()
    }

    /// The pitch the detector reads in the second half of `x`, as MIDI.
    fn pitch_of(x: &[f32]) -> f32 {
        let read = corpus::pitches(x, RATE);
        let late = &read[read.len() / 2..];
        late.iter().sum::<f32>() / late.len() as f32
    }

    /// Up a fifth, down a minor third, up an octave: the pitch moves by the
    /// ratio, to a cent or two.
    #[test]
    fn the_pitch_moves_by_the_ratio() {
        let hz = 196.0;
        let voice = corpus::sing(&corpus::held(hz_to_midi(hz), 0.0, 1.0, corpus::AH, 3), RATE);
        for semis in [7.0f32, -3.0, 12.0, 0.4] {
            let out = shifted(&voice.audio, hz, (semis / 12.0).exp2(), 1.0, 1_008);
            let moved = pitch_of(&out) - hz_to_midi(hz);
            assert!((moved - semis).abs() < 0.03, "{semis}: moved {moved}");
        }
    }

    /// At ratio 1 an in-tune voice comes back as it went in, `latency` late.
    #[test]
    fn at_ratio_one_the_voice_comes_back_as_it_went_in() {
        let x = corpus::sine(220.0, RATE, 24_000, 0.4);
        let out = shifted(&x, 220.0, 1.0, 1.0, 1_008);
        let err = (6_000..24_000)
            .map(|i| (out[i] - x[i - 1_008]).abs())
            .fold(0.0f32, f32::max);
        assert!(err < 0.01, "{err}");
    }

    /// Unvoiced input passes through untouched, exactly `latency` late.
    #[test]
    fn unvoiced_passes_through() {
        let x = corpus::noise(4_800, 0.5, 9);
        let mut p = Psola::new(RATE, 192);
        let synth = Synth {
            voiced: false,
            ratio: 2.0,
            formant: 1.0,
            mix: 1.0,
        };
        let out: Vec<f32> = x
            .iter()
            .map(|&v| p.tick([v, v], 1, 0.0, &synth)[0])
            .collect();
        for i in 192..4_800 {
            assert_eq!(out[i], x[i - 192]);
        }
    }

    /// The formant ratio moves the spectral envelope and not the pitch.
    #[test]
    fn the_formant_moves_the_envelope_not_the_pitch() {
        let hz = 150.0;
        let voice = corpus::sing(&corpus::held(hz_to_midi(hz), 0.0, 1.0, corpus::AH, 4), RATE);
        let up = shifted(&voice.audio, hz, 1.0, 1.5, 1_008);
        let moved = pitch_of(&up) - hz_to_midi(hz);
        assert!(moved.abs() < 0.05, "the pitch moved {moved}");
        // the spectral centroid rises with the formants
        let centroid = |x: &[f32]| {
            let (mut num, mut den) = (0.0f64, 0.0f64);
            for k in 1..60 {
                let f = hz * k as f32;
                let e = goertzel(&x[24_000..], f);
                num += f64::from(f) * e;
                den += e;
            }
            num / den
        };
        assert!(centroid(&up) > centroid(&voice.audio) * 1.25);
    }

    /// ⛔ Tracking keeps a low voice whole, as Mix does (code review, v0.4.0):
    /// its half-grains were held to 3.5 ms while laid a period apart, so under
    /// 286 Hz the windows no longer met — the voice dipped once a period — and
    /// under 143 Hz it fell back to the dry, unshifted input between grains:
    /// a click every period.
    #[test]
    fn tracking_keeps_a_low_voice_whole() {
        use crate::modes::Mode;
        for mode in [Mode::Mix, Mode::Tracking] {
            for hz in [82.0f32, 110.0, 150.0, 220.0] {
                for semis in [0.0f32, 2.0, -3.0] {
                    let ratio = (semis / 12.0).exp2();
                    let x = corpus::sine(hz, RATE, 48_000, 0.4);
                    let mut p = Psola::new(RATE, mode.latency(RATE));
                    let synth = Synth {
                        voiced: true,
                        ratio,
                        formant: 1.0,
                        mix: 1.0,
                    };
                    let out: Vec<f32> = x
                        .iter()
                        .map(|&v| p.tick([v, v], 1, RATE / hz, &synth)[0])
                        .collect();
                    let late = &out[24_000..];
                    let rms =
                        |s: &[f32]| (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
                    let level = 20.0 * (rms(late) / rms(&x[24_000..])).log10();
                    // lowering spreads the grains: PSOLA's own dip, in Mix too
                    let floor = if semis < 0.0 { -3.0 } else { -1.0 };
                    assert!(
                        level > floor && level < 1.0,
                        "{mode:?}, {hz} Hz, {semis} st: {level:.2} dB"
                    );
                    let jump = late
                        .windows(2)
                        .map(|w| (w[1] - w[0]).abs())
                        .fold(0.0f32, f32::max);
                    let slope = 0.4 * std::f32::consts::TAU * hz * ratio / RATE;
                    assert!(
                        jump < 3.0 * slope,
                        "{mode:?}, {hz} Hz, {semis} st: a jump of {jump} (the wave's {slope})"
                    );
                }
            }
        }
    }

    /// ⛔ The voiced and unvoiced paths meet without a click (roadmap
    /// TASK-047's transient test): a voice shifted three semitones, voiced
    /// and unvoiced in turn every 50 ms, never jumps — its worst second
    /// difference stays near a sine's, where a hard switch between the two
    /// paths would be seventy times over.
    #[test]
    fn voiced_and_unvoiced_meet_without_a_click() {
        use crate::modes::Mode;
        let hz = 220.0;
        let ratio = (3.0f32 / 12.0).exp2();
        let x = corpus::sine(hz, RATE, 48_000, 0.4);
        for mode in [Mode::Mix, Mode::Tracking] {
            let mut p = Psola::new(RATE, mode.latency(RATE));
            let out: Vec<f32> = x
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    let voiced = (i / 2_400) % 2 == 1;
                    let synth = Synth {
                        voiced,
                        ratio,
                        formant: 1.0,
                        mix: 1.0,
                    };
                    p.tick([v, v], 1, if voiced { RATE / hz } else { 0.0 }, &synth)[0]
                })
                .collect();
            let worst = out[4_800..]
                .windows(3)
                .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs())
                .fold(0.0f32, f32::max);
            let sine = 0.4 * (std::f32::consts::TAU * hz * ratio / RATE).powi(2);
            assert!(
                worst < 25.0 * sine,
                "{mode:?}: {worst} against a sine's {sine}"
            );
        }
    }

    /// ⛔ A ratio or a formant that is not a number never hangs the audio
    /// thread (code review, v0.4.0): `clamp` lets NaN through, and the grains'
    /// loop waited for a place that never came. It shifts nothing instead.
    #[test]
    fn a_shift_that_is_not_a_number_shifts_nothing() {
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let x = corpus::sine(220.0, RATE, 4_800, 0.4);
            let mut p = Psola::new(RATE, 192);
            let out: Vec<f32> = x
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    let synth = Synth {
                        voiced: i >= 960,
                        ratio: f32::NAN,
                        formant: f32::NAN,
                        mix: 1.0,
                    };
                    p.tick([v, v], 1, RATE / 220.0, &synth)[0]
                })
                .collect();
            let _ = done.send(out);
        });
        let out = finished
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("every tick returns");
        assert!(out.iter().all(|v| v.is_finite()));
    }

    /// The power at `hz` in `x`.
    fn goertzel(x: &[f32], hz: f32) -> f64 {
        let w = 2.0 * std::f64::consts::PI * f64::from(hz) / f64::from(RATE);
        let coeff = 2.0 * w.cos();
        let (mut s1, mut s2) = (0.0f64, 0.0f64);
        for &v in x {
            let s = f64::from(v) + coeff * s1 - s2;
            s2 = s1;
            s1 = s;
        }
        s1 * s1 + s2 * s2 - coeff * s1 * s2
    }
}
