//! Pitch-preserving stretch (Wavelyne's TASK-413, PRD FR-121): a clip's material made longer or
//! shorter in time with its pitch, and its formants, left where they were. It is warp's *Stretch*
//! mode, the half of Part II's TASK-173 Phase M6 builds: the clip follows the tempo map the way
//! *Repitch* does, without the tape machine's change of pitch.
//!
//! **The algorithm: WSOLA** (waveform-similarity overlap-add; Verhelst & Roelands, *An overlap-add
//! technique based on waveform similarity (WSOLA) for high quality time-scale modification of
//! speech*, ICASSP 1993):
//!
//! 1. **Frames:** the output is built from frames [`FRAME_MS`] long under a periodic Hann window,
//!    laid half a frame apart (the synthesis hop). Hann windows at half overlap add to one, so the
//!    level never breathes.
//! 2. **Where each is read:** frame `k` is read from the input near `k · hop / factor`, so the
//!    input is walked `factor` times slower (a stretch) or faster (a squeeze) than the output.
//! 3. **The similarity search:** not exactly there, but within [`SEEK_MS`] either way, at the
//!    place whose first half looks most like what the previous frame's input went on to (its
//!    *natural continuation*), by normalised cross-correlation. Every overlap therefore adds two
//!    copies of the same stretch of waveform in phase: the cycles go on at their own period, and
//!    the pitch with them. A waveform is never resampled, so a formant is never moved either.
//! 4. **One search for every channel:** it runs on the channels' mono fold — first decimated by
//!    [`DECIMATE`] for a coarse pass, then refined at the full rate — and every channel takes its
//!    frame from the same place, so a stereo image stays where it was.
//!
//! **Settings:** `factor` is the output's length over the input's, held to
//! [`MIN_FACTOR`]…[`MAX_FACTOR`] (warp's own two octaves either way; not a number: 1).
//! **Bypass:** a factor of exactly 1 is the input, bit for bit. **Length:** the input's times the
//! factor, rounded to the frame. **Latency:** none; the first output frame is the input's first.
//!
//! ⚠ **Offline.** It runs on a worker thread when a clip's rendition is made, never on the audio
//! thread; it allocates. The same samples and factor give the same bits every time.

use std::f64::consts::TAU;

use crate::util::held;

/// The shortest a stretch makes its material: a quarter of its length.
pub const MIN_FACTOR: f64 = 0.25;
/// The longest: four times its length.
pub const MAX_FACTOR: f64 = 4.0;
/// A frame's length. ⚠ About two periods of the lowest voice (50 Hz) and short enough that a drum
/// hit is not smeared into a second one.
const FRAME_MS: f64 = 40.0;
/// How far either way of where it is due a frame may be read from.
const SEEK_MS: f64 = 12.0;
/// The coarse search's decimation.
const DECIMATE: usize = 4;
/// How many frames go by between two reports of progress.
const REPORT_EVERY: usize = 256;
/// The similarity is summed in this many lanes ([`similarity`]).
const LANES: usize = 8;

/// `factor` held to [`MIN_FACTOR`]…[`MAX_FACTOR`]; not a number is 1.
#[must_use]
pub fn factor_held(factor: f64) -> f64 {
    if factor.is_finite() {
        factor.clamp(MIN_FACTOR, MAX_FACTOR)
    } else {
        1.0
    }
}

/// How many frames `len` frames become once stretched by `factor` (held, [`factor_held`]).
#[must_use]
pub fn stretched_len(len: usize, factor: f64) -> usize {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let stretched = (len as f64 * factor_held(factor)).round() as usize;
    stretched
}

/// `channels` (one slice each; read to the shortest) at `sample_rate`, stretched in time by
/// `factor` with their pitch kept: [`stretched_len`] frames each. A factor of 1 is a copy.
#[must_use]
pub fn stretch(channels: &[&[f32]], sample_rate: f32, factor: f64) -> Vec<Vec<f32>> {
    stretch_reporting(channels, sample_rate, factor, &mut |_| {})
}

/// [`stretch`], telling `progress` how far through it is (0…1) every few hundred frames and at
/// the end.
#[must_use]
pub fn stretch_reporting(
    channels: &[&[f32]],
    sample_rate: f32,
    factor: f64,
    progress: &mut dyn FnMut(f64),
) -> Vec<Vec<f32>> {
    let factor = factor_held(factor);
    let len = channels.iter().map(|lane| lane.len()).min().unwrap_or(0);
    if factor.to_bits() == 1.0_f64.to_bits() || len == 0 {
        progress(1.0);
        return channels.iter().map(|lane| lane[..len].to_vec()).collect();
    }
    let rate = f64::from(held(sample_rate, 1_000.0, 768_000.0, 48_000.0));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (half, seek) = (
        ((rate * FRAME_MS / 2_000.0).round() as usize).max(DECIMATE * 4),
        ((rate * SEEK_MS / 1_000.0).round() as usize).max(DECIMATE),
    );
    let frame = half * 2;
    #[allow(clippy::cast_precision_loss)]
    let window: Vec<f32> = (0..frame)
        .map(|n| {
            #[allow(clippy::cast_possible_truncation)]
            let w = (0.5 - 0.5 * (TAU * n as f64 / frame as f64).cos()) as f32;
            w
        })
        .collect();
    let search = Search::new(&crate::pitch::mono_of(channels), half, seek);

    let out_len = stretched_len(len, factor);
    let mut out = vec![vec![0.0_f32; out_len]; channels.len()];
    #[allow(clippy::cast_precision_loss)]
    let hop_in = half as f64 / factor;
    let frames = out_len.div_ceil(half) + 1;
    let (half_i, len_i) = (signed(half), signed(len));
    // Frame `k` is laid at output `k · half − half`, so the first frame's second half is the
    // output's start and every output sample has two frames over it.
    let mut previous = -half_i;
    for k in 0..frames {
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let due = ((k as f64 * hop_in).round() as isize - half_i).clamp(-half_i, len_i);
        let from = if k == 0 {
            due
        } else {
            search.best(previous + half_i, due)
        };
        let to = signed(k) * half_i - half_i;
        for (lane, into) in channels.iter().zip(out.iter_mut()) {
            add_frame(&lane[..len], from, to, &window, into);
        }
        previous = from;
        if k.is_multiple_of(REPORT_EVERY) {
            #[allow(clippy::cast_precision_loss)]
            progress(k as f64 / frames as f64);
        }
    }
    progress(1.0);
    out
}

/// A count as a signed position. ⚠ No buffer this module is handed is near `isize::MAX` long.
fn signed(n: usize) -> isize {
    isize::try_from(n).unwrap_or(isize::MAX)
}

/// `x[from..from + window.len()]` under `window`, added into `out` from `to` (both may start
/// before zero or run past the end: what falls outside either is left out, the input read as
/// silence there).
fn add_frame(x: &[f32], from: isize, to: isize, window: &[f32], out: &mut [f32]) {
    let n = signed(window.len());
    let lo = 0.max(-from).max(-to);
    let hi = n.min(signed(x.len()) - from).min(signed(out.len()) - to);
    if lo >= hi {
        return;
    }
    #[allow(clippy::cast_sign_loss)]
    let (lo, hi, from, to) = (
        lo as usize,
        hi as usize,
        (from + lo) as usize,
        (to + lo) as usize,
    );
    let count = hi - lo;
    for ((y, &s), &w) in out[to..to + count]
        .iter_mut()
        .zip(&x[from..from + count])
        .zip(&window[lo..hi])
    {
        *y += w * s;
    }
}

/// The similarity search over one mono fold: the fold padded with silence either side, and its
/// decimated copy for the coarse pass.
struct Search {
    /// The fold, with [`Self::pad`] zeros before it and after it.
    full: Vec<f32>,
    /// `full` averaged in runs of [`DECIMATE`].
    coarse: Vec<f32>,
    /// How many zeros `full` starts with: a position `p` of the fold is `full[p + pad]`.
    pad: usize,
    /// How long a compared stretch is: half a frame.
    half: usize,
    /// How far either way the search looks.
    seek: usize,
}

impl Search {
    fn new(mono: &[f32], half: usize, seek: usize) -> Self {
        // ⚠ Room for a frame read from half a frame before the start, plus the search's reach and
        // the decimation's rounding, either side — and a multiple of the decimation.
        let pad = (half * 3 + seek + DECIMATE * 2).next_multiple_of(DECIMATE);
        let mut full = vec![0.0_f32; pad];
        full.extend_from_slice(mono);
        full.resize(mono.len() + pad * 2, 0.0);
        let coarse = full
            .chunks(DECIMATE)
            .map(|run| {
                #[allow(clippy::cast_precision_loss)]
                let mean = run.iter().sum::<f32>() / run.len() as f32;
                mean
            })
            .collect();
        Self {
            full,
            coarse,
            pad,
            half,
            seek,
        }
    }

    /// Where, within the search's reach of `due`, the half frame most like the one at `target`
    /// starts. Silence everywhere (nothing to match) is `due`.
    fn best(&self, target: isize, due: isize) -> isize {
        let reach = signed(self.seek);
        let step = signed(DECIMATE);
        // The coarse pass: every `DECIMATE`th place, nearest `due` first so a tie keeps the
        // smallest move.
        let length = self.half / DECIMATE;
        let wanted = self.coarse_at(target);
        let mut found = due;
        let mut top = 0.0_f64;
        let mut offset = 0;
        while offset <= reach {
            for place in [due + offset, due - offset] {
                let score = similarity(
                    &self.coarse[wanted..wanted + length],
                    self.coarse_from(place, length),
                );
                if score > top {
                    top = score;
                    found = place;
                }
                if offset == 0 {
                    break;
                }
            }
            offset += step;
        }
        // The fine pass, at the full rate, around what the coarse one found.
        let target = self.full_at(target);
        let wanted = &self.full[target..target + self.half];
        let (mut best, mut top) = (found, f64::NEG_INFINITY);
        for place in found - step..=found + step {
            if (place - due).abs() > reach {
                continue;
            }
            let at = self.full_at(place);
            let score = similarity(wanted, &self.full[at..at + self.half]);
            if score > top {
                top = score;
                best = place;
            }
        }
        if top > 0.0 {
            best
        } else {
            due
        }
    }

    /// `p` as an index into [`Self::full`]. ⚠ The callers hold `p` to the padding.
    fn full_at(&self, p: isize) -> usize {
        usize::try_from(p + signed(self.pad)).unwrap_or(0)
    }

    /// `p` as an index into [`Self::coarse`].
    fn coarse_at(&self, p: isize) -> usize {
        self.full_at(p) / DECIMATE
    }

    fn coarse_from(&self, p: isize, length: usize) -> &[f32] {
        let at = self.coarse_at(p);
        &self.coarse[at..at + length]
    }
}

/// How alike `wanted` and `candidate` are: their dot product over the candidate's energy's square
/// root (the target's is the same for every candidate). 0 for a silent candidate.
///
/// ⚠ Summed in [`LANES`] fixed lanes, as `yin::difference` is, so the compiler can vectorise it;
/// their order is fixed, so the bits are too.
fn similarity(wanted: &[f32], candidate: &[f32]) -> f64 {
    let (a_chunks, b_chunks) = (wanted.chunks_exact(LANES), candidate.chunks_exact(LANES));
    let (a_rest, b_rest) = (a_chunks.remainder(), b_chunks.remainder());
    let (mut dots, mut energies) = ([0.0_f32; LANES], [0.0_f32; LANES]);
    for (a, b) in a_chunks.zip(b_chunks) {
        for ((dot, energy), (&x, &y)) in dots
            .iter_mut()
            .zip(energies.iter_mut())
            .zip(a.iter().zip(b))
        {
            *dot += x * y;
            *energy += y * y;
        }
    }
    let (mut dot, mut energy) = (dots.iter().sum::<f32>(), energies.iter().sum::<f32>());
    for (&a, &b) in a_rest.iter().zip(b_rest) {
        dot += a * b;
        energy += b * b;
    }
    if energy > 0.0 {
        f64::from(dot) / f64::from(energy).sqrt()
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;
    use std::f64::consts::TAU;

    const RATE: f32 = 48_000.0;

    /// `samples` of a sine at `hz`, starting at `phase`.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn sine(hz: f64, samples: usize, phase: f64) -> Vec<f32> {
        (0..samples)
            .map(|i| (0.5 * (TAU * hz * i as f64 / f64::from(RATE) + phase).sin()) as f32)
            .collect()
    }

    /// The frequency of `x[from..to]` from its rising zero crossings, each placed between its two
    /// samples by a straight line: the crossings counted over the time between the first and the
    /// last. Far finer than a cent over a second of a steady tone.
    #[allow(clippy::cast_precision_loss)]
    fn frequency(x: &[f32], from: usize, to: usize) -> f64 {
        let mut crossings = Vec::new();
        for i in from..to - 1 {
            let (a, b) = (f64::from(x[i]), f64::from(x[i + 1]));
            if a < 0.0 && b >= 0.0 {
                crossings.push(i as f64 + a / (a - b));
            }
        }
        let (Some(first), Some(last)) = (crossings.first(), crossings.last()) else {
            panic!("no crossings in {from}..{to}");
        };
        (crossings.len() - 1) as f64 / ((last - first) / f64::from(RATE))
    }

    fn cents(found: f64, wanted: f64) -> f64 {
        1_200.0 * (found / wanted).log2()
    }

    fn rms(x: &[f32]) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let mean = x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len() as f64;
        mean.sqrt()
    }

    #[test]
    fn a_440_hz_tone_stretched_by_half_again_stays_at_440_hz_within_a_cent_and_is_half_again_as_long(
    ) {
        // ⛔ TASK-413's Verify, as written: ×1.5, 440 Hz within a cent, its length ×1.5.
        let tone = sine(440.0, 96_000, 0.3);
        let stretched = stretch(&[&tone], RATE, 1.5);
        assert_eq!(stretched.len(), 1);
        assert_eq!(stretched[0].len(), 144_000, "the length is not ×1.5");
        // Over the steady middle (clear of the first and last frames).
        let hz = frequency(&stretched[0], 12_000, 132_000);
        assert!(
            cents(hz, 440.0).abs() < 1.0,
            "{hz} Hz is {} cents from 440",
            cents(hz, 440.0)
        );
        // And the level with it: within half a decibel of the tone's.
        let (was, now) = (
            rms(&tone[4_800..91_200]),
            rms(&stretched[0][12_000..132_000]),
        );
        assert!(
            (20.0 * (now / was).log10()).abs() < 0.5,
            "{now} against {was}: the level breathes"
        );
    }

    #[test]
    fn a_tone_squeezed_or_stretched_further_keeps_its_pitch() {
        for (factor, hz) in [(0.5, 220.0), (0.75, 330.0), (2.0, 110.0), (1.25, 523.25)] {
            let tone = sine(hz, 96_000, 1.1);
            let out = stretch(&[&tone], RATE, factor);
            assert_eq!(out[0].len(), stretched_len(96_000, factor));
            let end = out[0].len() - 6_000;
            let found = frequency(&out[0], 6_000, end);
            assert!(
                cents(found, hz).abs() < 1.0,
                "×{factor}: {found} Hz for {hz} Hz"
            );
        }
    }

    #[test]
    fn the_control_resampling_moves_the_pitch_and_fails_the_same_check() {
        // ⛔ The check can fail: the same tone read 1.5 times slower by plain resampling (tape)
        // comes out a fifth lower — so a stretch that passes is not passing by accident.
        let tone = sine(440.0, 96_000, 0.3);
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let tape: Vec<f32> = (0..144_000)
            .map(|i| {
                let at = i as f64 / 1.5;
                let (j, t) = (at as usize, (at - at.floor()) as f32);
                if j + 1 < tone.len() {
                    tone[j] + (tone[j + 1] - tone[j]) * t
                } else {
                    0.0
                }
            })
            .collect();
        let hz = frequency(&tape, 12_000, 132_000);
        assert!(
            cents(hz, 440.0).abs() > 600.0,
            "{hz} Hz: the control kept the pitch"
        );
    }

    #[test]
    fn a_factor_of_one_is_the_input_bit_for_bit_and_nothing_is_nothing() {
        let mut rng = Rng::new(0x5eed);
        let noise: Vec<f32> = (0..10_000).map(|_| 0.3 * rng.next_bipolar()).collect();
        let out = stretch(&[&noise, &noise], RATE, 1.0);
        assert!(out.iter().all(|lane| lane
            .iter()
            .zip(&noise)
            .all(|(a, b)| a.to_bits() == b.to_bits())));
        assert!(stretch(&[], RATE, 1.5).is_empty());
        assert_eq!(stretch(&[&[]], RATE, 1.5), vec![Vec::<f32>::new()]);
        // Not a number is no stretch; past either end is held.
        assert_eq!(stretched_len(1_000, f64::NAN), 1_000);
        assert_eq!(stretched_len(1_000, 100.0), 4_000);
        assert_eq!(stretched_len(1_000, 0.0), 250);
    }

    #[test]
    fn every_channel_is_cut_at_the_same_places_so_the_image_stays() {
        // Left and right the same: the two come out the same, bit for bit, and as the mono one.
        let tone = sine(330.0, 48_000, 0.0);
        let mono = stretch(&[&tone], RATE, 1.3);
        let both = stretch(&[&tone, &tone], RATE, 1.3);
        assert_eq!(both[0], both[1]);
        assert_eq!(both[0], mono[0]);
        // A right channel at half the level comes out at half the left's, sample for sample.
        let quiet: Vec<f32> = tone.iter().map(|v| v * 0.5).collect();
        let pair = stretch(&[&tone, &quiet], RATE, 1.3);
        for (l, r) in pair[0].iter().zip(&pair[1]) {
            assert!((l * 0.5 - r).abs() < 1e-6, "{l} against {r}");
        }
    }

    #[test]
    fn the_same_input_gives_the_same_bits_and_silence_stays_silent() {
        let mut rng = Rng::new(7);
        let x: Vec<f32> = (0..30_000).map(|_| 0.2 * rng.next_bipolar()).collect();
        let a = stretch(&[&x], RATE, 1.7);
        let b = stretch(&[&x], RATE, 1.7);
        assert!(a[0]
            .iter()
            .zip(&b[0])
            .all(|(p, q)| p.to_bits() == q.to_bits()));
        let quiet = stretch(&[&[0.0; 20_000]], RATE, 0.6);
        assert_eq!(quiet[0].len(), 12_000);
        assert!(quiet[0].iter().all(|v| *v == 0.0));
        // The progress reaches the end.
        let mut last = 0.0;
        let _ = stretch_reporting(&[&x], RATE, 1.7, &mut |done| last = done);
        assert!((last - 1.0).abs() < f64::EPSILON);
    }
}
