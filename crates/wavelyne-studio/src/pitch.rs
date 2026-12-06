//! Pitch moves on a vocal (TASK-403, FR-178): a span of a mono vocal moved up or down by
//! semitones and cents with its formants kept — the voice moved, not turned into a chipmunk —
//! and its length unchanged to the sample. Also the pitch line the vocal's card draws
//! ([`pitch_line`]).
//!
//! **The algorithm: TD-PSOLA** (time-domain pitch-synchronous overlap-add; a 1990 Speech
//! Communication paper):
//!
//! 1. **The pitch track:** [`yin::track`] every 5 ms. A run of frames with a pitch is a voiced
//!    segment; the rest (silence, breath, consonants) is unvoiced.
//! 2. **Pitch marks**, one per period through each voiced segment: the first on the waveform's
//!    peak within the segment's first period, each next on the peak within a sixth of a period
//!    of where the last mark and the local period put it — so the marks follow the waveform,
//!    continuous from frame to frame.
//! 3. **Grains:** around each mark, two of its local periods of the voice under a Hann window:
//!    one glottal pulse and the vocal tract's ringing after it.
//! 4. **Synthesis:** marks laid from the segment's first, each the local period divided by the
//!    ratio after the last; each takes the grain of the analysis mark nearest it and adds it
//!    there, scaled by `1 / √ratio` (pulses `ratio` times as often carry about `ratio` times the
//!    power, so the moved voice keeps the voice's loudness). The pulses come faster or slower;
//!    each pulse's shape, and with it the formants, stays the voice's own.
//! 5. **Unvoiced audio is never touched**, sample for sample. Each voiced segment's moved voice
//!    fades in and out over 5 ms inside the segment.
//!
//! **A move's span** ([`apply_moves`]) is analysed with 50 ms of the vocal either side (more
//! than half a pitch frame and a grain, so its edges are read as its middle is), and fades in and
//! out over its first and last 10 ms — inside the span, so outside every span the output is the
//! input bit for bit. Moves are laid in order, each over what the earlier ones left: where two
//! overlap, **the later wins**.
//!
//! **The crossfades** (the 5 ms voicing fades and a move's 10 ms edges) keep the level whatever
//! the two sides are: the gains are normalised by the two signals' correlation over the fade —
//! equal power where the moved voice is unrelated to the voice (a move of semitones), equal gain
//! where they are alike (a move of a few cents), so the fade neither dips nor swells. Where the
//! two sides are the same number, the input's is kept bit for bit.
//!
//! **Settings:** `semitones` −12…12, `cents` −50…50, each held to its range (not a number: 0).
//! **Bypass:** 0 and 0 is the input, bit for bit. **Latency:** none — nothing moves in time.
//!
//! ⚠ **Offline.** It runs on a worker thread when a move is made, never on the audio thread; it
//! allocates. The same samples and moves give the same bits every time.
//!
//! ⛔ **Its live path is [`live`]** (Wavelyne's TASK-650, `Wavelyne Voice Changer`): the same
//! track, marks, grains and synthesis run on the audio thread as a voice arrives — one engine,
//! never a second.

use std::f32::consts::PI;
use std::ops::Range;

use crate::util::held;
use crate::yin;

/// ⛔ The live path of this engine: TD-PSOLA on the audio thread (Wavelyne's TASK-650).
pub mod live;

/// The furthest a move goes, in semitones either way.
pub const MAX_SEMITONES: f32 = 12.0;
/// The furthest its fine tuning goes, in cents either way.
pub const MAX_CENTS: f32 = 50.0;
/// The pitch track's hop.
const HOP_MS: f32 = 5.0;
/// A voiced segment's moved voice fades in and out over this.
const VOICING_FADE_MS: f32 = 5.0;
/// A move fades in and out over this at its span's edges.
const EDGE_FADE_MS: f32 = 10.0;
/// The vocal read either side of a move's span for its analysis.
const CONTEXT_MS: f32 = 50.0;
/// How far from where the last mark and the period put it the next mark looks for its peak, as
/// a fraction of the period.
const MARK_REACH: f64 = 1.0 / 6.0;

/// One move on a vocal: its samples `start..end` (half-open, at the vocal's rate) moved by
/// `semitones` (−12…12) and `cents` (−50…50).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchMove {
    /// The span's first sample.
    pub start: usize,
    /// One past the span's last sample.
    pub end: usize,
    /// Up or down by semitones, −12…12.
    pub semitones: f32,
    /// Then by cents, −50…50.
    pub cents: f32,
}

/// A move's frequency ratio, `2^((semitones + cents / 100) / 12)`, each held to its range (not a
/// number: 0); exactly 1 for no move.
pub fn ratio(semitones: f32, cents: f32) -> f32 {
    let total = held(semitones, -MAX_SEMITONES, MAX_SEMITONES, 0.0)
        + held(cents, -MAX_CENTS, MAX_CENTS, 0.0) / 100.0;
    if total == 0.0 {
        1.0
    } else {
        (total / 12.0).exp2()
    }
}

/// The pitch line a vocal's card draws: the pitch every `hop` samples, in Hz, or `None` where
/// nothing is sung ([`yin::track`]).
pub fn pitch_line(samples: &[f32], sample_rate: f32, hop: usize) -> Vec<Option<f32>> {
    yin::track(samples, sample_rate, hop)
}

/// The whole of `samples` (a mono vocal at `sample_rate`) moved by `semitones` and `cents`, its
/// formants kept; the same length. No move is an exact copy.
pub fn shift(samples: &[f32], sample_rate: f32, semitones: f32, cents: f32) -> Vec<f32> {
    let ratio = ratio(semitones, cents);
    let mut out = samples.to_vec();
    if ratio != 1.0 {
        let moved = Moved::new(&[samples], yin::rate(sample_rate), ratio, &mut |_| {});
        crossfade(&mut out, &moved.voices[0], &moved.amount);
    }
    out
}

/// `samples` (a mono vocal at `sample_rate`) with every move laid in order, each over what the
/// earlier ones left (where two overlap, the later wins); the same length. A span is held to the
/// vocal; an empty one is nothing. Outside every span the output is the input bit for bit.
pub fn apply_moves(samples: &[f32], sample_rate: f32, moves: &[PitchMove]) -> Vec<f32> {
    apply_moves_channels(&[samples], sample_rate, moves, &mut |_| {})
        .pop()
        .unwrap_or_default()
}

/// [`apply_moves`] over a clip of any number of channels (each a slice, read to the shortest), as
/// Wavelyne's audio clips need it (its TASK-412): **one analysis for every channel.** The pitch
/// track and the pitch marks are read from the channels' mono fold (one channel is itself; two
/// equal channels fold to either, bit for bit) and every channel's grains are cut at the same
/// marks — so a stereo vocal keeps its image instead of each side being moved on marks of its own.
/// `progress` is told how far through the whole job it is (0…1) as each move's pitch track is
/// read (the bulk of the time) and after each move, and 1 at the end.
pub fn apply_moves_channels(
    channels: &[&[f32]],
    sample_rate: f32,
    moves: &[PitchMove],
    progress: &mut dyn FnMut(f64),
) -> Vec<Vec<f32>> {
    let rate = yin::rate(sample_rate);
    let (context, edge) = (samples_in(CONTEXT_MS, rate), samples_in(EDGE_FADE_MS, rate));
    let len = channels.iter().map(|lane| lane.len()).min().unwrap_or(0);
    let mut out: Vec<Vec<f32>> = channels.iter().map(|lane| lane[..len].to_vec()).collect();
    // Each move's read, held to the clip, and how much of the work it is.
    let reads: Vec<Option<(Range<usize>, Range<usize>)>> = moves
        .iter()
        .map(|step| {
            let end = step.end.min(len);
            let start = step.start.min(end);
            (start < end).then(|| {
                (
                    start..end,
                    start.saturating_sub(context)..(end + context).min(len),
                )
            })
        })
        .collect();
    #[allow(clippy::cast_precision_loss)]
    let total = reads
        .iter()
        .flatten()
        .map(|(_, read)| read.len())
        .sum::<usize>()
        .max(1) as f64;
    let mut before = 0.0;
    for (step, found) in moves.iter().zip(&reads) {
        let Some((span, read)) = found else {
            continue;
        };
        #[allow(clippy::cast_precision_loss)]
        let share = read.len() as f64;
        let chunks: Vec<&[f32]> = channels.iter().map(|lane| &lane[read.clone()]).collect();
        let ratio = ratio(step.semitones, step.cents);
        let mut moved = if ratio == 1.0 {
            // No move: the input itself, laid over whatever an earlier move left here.
            Moved::unmoved(&chunks)
        } else {
            Moved::new(&chunks, rate, ratio, &mut |part| {
                progress((before + part * share) / total);
            })
        };
        let inside = span.start - read.start..span.end - read.start;
        fade_edges(&mut moved.amount[inside.clone()], edge);
        for (lane, voice) in out.iter_mut().zip(&moved.voices) {
            crossfade(
                &mut lane[span.clone()],
                &voice[inside.clone()],
                &moved.amount[inside.clone()],
            );
        }
        before += share;
        progress(before / total);
    }
    progress(1.0);
    out
}

/// The channels' mono fold over the shortest's length, for the analysis: one channel is itself
/// (borrowed), two their mean (so two equal channels fold to either, bit for bit), more their mean.
///
/// ⚠ **One fold for both of the clip's offline processors** — a pitch move's track and marks
/// here, a stretch's similarity search in [`crate::stretch`], which had a copy of its own.
pub(crate) fn mono_of<'a>(lanes: &[&'a [f32]]) -> std::borrow::Cow<'a, [f32]> {
    match lanes {
        [] => std::borrow::Cow::Borrowed(&[]),
        [one] => std::borrow::Cow::Borrowed(one),
        [left, right] => left
            .iter()
            .zip(right.iter())
            .map(|(l, r)| (l + r) * 0.5)
            .collect(),
        many => {
            let len = many.iter().map(|lane| lane.len()).min().unwrap_or(0);
            #[allow(clippy::cast_precision_loss)]
            let share = 1.0 / many.len() as f32;
            (0..len)
                .map(|i| many.iter().map(|lane| lane[i]).sum::<f32>() * share)
                .collect()
        }
    }
}

/// Milliseconds as whole samples at `rate`.
fn samples_in(ms: f32, rate: f32) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let samples = (ms * 0.001 * rate).round() as usize;
    samples
}

/// A stretch's moved voice, one per channel, and how much of it is heard at each sample: 0 is the
/// input untouched (unvoiced), 1 the moved voice, between them a crossfade.
struct Moved {
    voices: Vec<Vec<f32>>,
    amount: Vec<f32>,
}

impl Moved {
    /// `lanes` (each the same length) moved by `ratio`: steps 1–5 of the module's algorithm, the
    /// pitch track and the marks read from their mono fold and every lane's grains cut at them.
    /// `progress` follows the pitch track (0…1), which is nearly all of the time.
    fn new(lanes: &[&[f32]], rate: f32, ratio: f32, progress: &mut dyn FnMut(f64)) -> Self {
        let mono = mono_of(lanes);
        let x: &[f32] = &mono;
        let hop = samples_in(HOP_MS, rate).max(1);
        let periods: Vec<f64> = yin::track_reporting(x, rate, hop, progress)
            .iter()
            .map(|hz| hz.map_or(0.0, |hz| f64::from(rate / hz)))
            .collect();
        let fade = samples_in(VOICING_FADE_MS, rate);
        let mut voices = vec![vec![0.0; x.len()]; lanes.len()];
        let mut amount = vec![0.0; x.len()];
        for segment in Segment::all(&periods, hop, x.len()) {
            let marks = segment.marks(x);
            for (lane, voice) in lanes.iter().zip(voices.iter_mut()) {
                segment.overlap_add(&lane[..x.len()], &marks, ratio, voice);
            }
            let heard = &mut amount[segment.samples.clone()];
            heard.fill(1.0);
            fade_edges(heard, fade);
        }
        Self { voices, amount }
    }

    /// `lanes` as they are, all of them heard.
    fn unmoved(lanes: &[&[f32]]) -> Self {
        let len = lanes.iter().map(|lane| lane.len()).min().unwrap_or(0);
        Self {
            voices: lanes.iter().map(|lane| lane[..len].to_vec()).collect(),
            amount: vec![1.0; len],
        }
    }
}

/// A run of voiced frames of the pitch track: its frames `first..=last`, its samples.
struct Segment<'a> {
    /// The whole track's periods in samples (0: unvoiced).
    periods: &'a [f64],
    hop: usize,
    first: usize,
    last: usize,
    /// Its samples: frame `i` stands for the `hop` samples centred on `i · hop`.
    samples: Range<usize>,
}

impl<'a> Segment<'a> {
    /// Every voiced run of `periods` (frames `hop` apart) through `len` samples.
    fn all(periods: &'a [f64], hop: usize, len: usize) -> Vec<Self> {
        let mut segments = Vec::new();
        let mut first = 0;
        for run in periods.chunk_by(|a, b| (*a > 0.0) == (*b > 0.0)) {
            let last = first + run.len() - 1;
            let samples =
                (first * hop).saturating_sub(hop / 2)..(last * hop + hop - hop / 2).min(len);
            if run[0] > 0.0 && !samples.is_empty() {
                segments.push(Self {
                    periods,
                    hop,
                    first,
                    last,
                    samples,
                });
            }
            first += run.len();
        }
        segments
    }

    /// The period, in samples, at sample `at`: the frames' readings joined by straight lines,
    /// the segment's first and last held past its ends.
    #[allow(clippy::cast_precision_loss)]
    fn period(&self, at: f64) -> f64 {
        let frame = (at / self.hop as f64).clamp(self.first as f64, self.last as f64);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i = frame as usize;
        let j = (i + 1).min(self.last);
        let t = frame - i as f64;
        self.periods[i] + (self.periods[j] - self.periods[i]) * t
    }

    /// Step 2: one mark per period through the segment, each on the waveform's peak near where
    /// the last mark and the period put it.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn marks(&self, x: &[f32]) -> Vec<usize> {
        let (start, end) = (self.samples.start, self.samples.end);
        let first_period = self.period(start as f64).round() as usize;
        let mut at = peak(x, start, (start + first_period).min(end));
        let mut marks = vec![at];
        loop {
            let period = self.period(at as f64);
            let next = at as f64 + period;
            if next >= end as f64 {
                return marks;
            }
            let reach = (period * MARK_REACH).max(1.0);
            let lo = ((next - reach).round() as usize).max(at + 1);
            let hi = ((next + reach).round() as usize + 1).min(end);
            at = peak(x, lo, hi);
            marks.push(at);
        }
    }

    /// Steps 3 and 4: the grain of the nearest analysis mark added at every synthesis mark,
    /// `period / ratio` apart, into `voice` — within the segment's own samples, so no grain
    /// spills into a neighbouring segment's.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn overlap_add(&self, x: &[f32], marks: &[usize], ratio: f32, voice: &mut [f32]) {
        let gain = ratio.sqrt().recip();
        let ratio = f64::from(ratio);
        let own = &mut voice[self.samples.clone()];
        let mut nearest = 0;
        let mut at = marks[0] as f64;
        while at < self.samples.end as f64 {
            while nearest + 1 < marks.len()
                && (marks[nearest + 1] as f64 - at).abs() <= (at - marks[nearest] as f64).abs()
            {
                nearest += 1;
            }
            // Never before the segment's start: the first synthesis mark is its first mark.
            let to = at.round() as usize - self.samples.start;
            if to >= own.len() {
                break;
            }
            let half = (self.period(marks[nearest] as f64).round() as usize).max(1);
            grain(x, marks[nearest], to, half, gain, own);
            at += self.period(at) / ratio;
        }
    }
}

/// The index of the largest sample of `x[lo..hi]` (the first, on a tie; `lo` when empty).
fn peak(x: &[f32], lo: usize, hi: usize) -> usize {
    x[lo..hi]
        .iter()
        .enumerate()
        .fold((lo, f32::NEG_INFINITY), |best, (i, &v)| {
            if v > best.1 {
                (lo + i, v)
            } else {
                best
            }
        })
        .0
}

/// One grain: `x` around `from` under a Hann window `2 · half` samples long, scaled by `gain`
/// and added to `voice` around `to` (what falls past either end of either is left out).
fn grain(x: &[f32], from: usize, to: usize, half: usize, gain: f32, voice: &mut [f32]) {
    let back = half.min(from).min(to);
    let ahead = half.min(x.len() - 1 - from).min(voice.len() - 1 - to);
    #[allow(clippy::cast_precision_loss)]
    let (step, back_f) = (PI / half as f32, back as f32);
    let source = &x[from - back..=from + ahead];
    let target = &mut voice[to - back..=to + ahead];
    for (offset, (y, &s)) in target.iter_mut().zip(source).enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let m = offset as f32 - back_f;
        *y += gain * 0.5 * (1.0 + (step * m).cos()) * s;
    }
}

/// `amount` faded in over its first `fade` samples and out over its last (each at most half of
/// it), in straight lines.
fn fade_edges(amount: &mut [f32], fade: usize) {
    let len = amount.len();
    let fade = fade.min(len / 2);
    for (i, a) in amount.iter_mut().enumerate() {
        let from_edge = i.min(len - 1 - i);
        if from_edge < fade {
            #[allow(clippy::cast_precision_loss)]
            let ramp = (from_edge as f32 + 0.5) / fade as f32;
            *a *= ramp;
        }
    }
}

/// `wet` laid over `dry` by `amount` (per sample: 0 leaves `dry` bit for bit, 1 is `wet`). Each
/// run of amounts between 0 and 1 is one fade, its gains normalised by the two sides'
/// correlation over it ([`blend`]).
fn crossfade(dry: &mut [f32], wet: &[f32], amount: &[f32]) {
    let mut at = 0;
    while at < dry.len() {
        let fading = amount[at..]
            .iter()
            .take_while(|&&a| a > 0.0 && a < 1.0)
            .count();
        if fading == 0 {
            if amount[at] >= 1.0 {
                dry[at] = wet[at];
            }
            at += 1;
            continue;
        }
        let run = at..at + fading;
        let alike = correlation(&dry[run.clone()], &wet[run.clone()]);
        for ((d, &w), &a) in dry[run.clone()]
            .iter_mut()
            .zip(&wet[run.clone()])
            .zip(&amount[run])
        {
            *d = blend(*d, w, a, alike);
        }
        at += fading;
    }
}

/// `dry` and `wet` mixed `amount` of the way, the gains normalised for two signals `alike` (their
/// correlation, 0…1) so the mix keeps their level: equal gain when 1, equal power when 0. The
/// same number on both sides is itself, bit for bit.
fn blend(dry: f32, wet: f32, amount: f32, alike: f32) -> f32 {
    if dry.to_bits() == wet.to_bits() {
        return dry;
    }
    let (u, v) = (1.0 - amount, amount);
    (u * dry + v * wet) / (u * u + v * v + 2.0 * u * v * alike).sqrt()
}

/// The correlation of `a` and `b`, held to 0…1 (an opposed pair is mixed as unrelated ones are;
/// 0 when either is silent).
fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let (mut ab, mut aa, mut bb) = (0.0f64, 0.0f64, 0.0f64);
    for (&x, &y) in a.iter().zip(b) {
        let (x, y) = (f64::from(x), f64::from(y));
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    if aa > 0.0 && bb > 0.0 {
        #[allow(clippy::cast_possible_truncation)]
        let r = (ab / (aa * bb).sqrt()).clamp(0.0, 1.0) as f32;
        r
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::biquad::{Design, Shape, State};
    use crate::util::Rng;
    use crate::yin::Yin;
    use std::f64::consts::TAU;

    const RATE: f32 = 48_000.0;

    /// `samples` of a sung "ah" at `hz`: a band-limited sawtooth (every harmonic under 5 kHz at
    /// 1/k, a glottal pulse train's tilt) through two formant resonances, +18 dB bells of Q 4 at
    /// 700 and 1200 Hz.
    /// ⚠ `pub(super)`: the live path's tests (TASK-650) sing the same vowel.
    pub(super) fn vowel(hz: f32, samples: usize) -> Vec<f32> {
        vowel_with(hz, [700.0, 1_200.0], samples)
    }

    /// [`vowel`] with its two formant resonances at `formants` (Hz): the same voice from a throat
    /// of another size — what the live path's Formant (TASK-650) is checked against.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    pub(super) fn vowel_with(hz: f32, formants: [f32; 2], samples: usize) -> Vec<f32> {
        let count = (5_000.0 / hz) as usize;
        let f1 = Design::new(Shape::Peak, formants[0], 4.0, 18.0, RATE);
        let f2 = Design::new(Shape::Peak, formants[1], 4.0, 18.0, RATE);
        let (mut s1, mut s2) = (State::default(), State::default());
        (0..samples)
            .map(|i| {
                let t = i as f64 / f64::from(RATE);
                let saw: f64 = (1..=count)
                    .map(|k| (TAU * k as f64 * f64::from(hz) * t).sin() / k as f64)
                    .sum();
                s2.run(&f2, s1.run(&f1, (0.1 * saw) as f32))
            })
            .collect()
    }

    fn same_bits(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
    }

    /// The pitch YIN reads in the 2048 samples from `at`.
    fn pitch_at(x: &[f32], at: usize) -> f32 {
        Yin::new(RATE, 2048)
            .detect(&x[at..at + 2048])
            .unwrap_or_else(|| panic!("no pitch at {at}"))
            .0
    }

    fn assert_pitch(x: &[f32], at: usize, want: f32) {
        let hz = pitch_at(x, at);
        assert!(
            (hz - want).abs() <= want * 0.01,
            "{hz} Hz at {at}, {want} Hz wanted"
        );
    }

    /// The analysis length of the formant check and its cepstral cut, in quefrency samples
    /// (4.2 ms: under half the moved voice's 7.6 ms period, so no harmonic is resolved).
    const N: usize = 8192;
    const LIFTER: usize = 200;

    /// An in-place radix-2 FFT of `re + i·im` (a power of two long); `inverse` unscaled.
    #[allow(clippy::cast_precision_loss)]
    fn fft(re: &mut [f64], im: &mut [f64], inverse: bool) {
        let n = re.len();
        let mut j = 0;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j ^= bit;
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let sign = if inverse { 1.0 } else { -1.0 };
        let mut len = 2;
        while len <= n {
            let half = len / 2;
            for k in 0..half {
                let (s, c) = (sign * TAU * k as f64 / len as f64).sin_cos();
                for a in (k..n).step_by(len) {
                    let b = a + half;
                    let (br, bi) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                    re[b] = re[a] - br;
                    im[b] = im[a] - bi;
                    re[a] += br;
                    im[a] += bi;
                }
            }
            len <<= 1;
        }
    }

    /// A log spectrum (real and even) low-passed in the cepstral domain: quefrencies from
    /// [`LIFTER`] up taken out.
    #[allow(clippy::cast_precision_loss)]
    fn smooth(log: &[f64]) -> Vec<f64> {
        let (mut re, mut im) = (log.to_vec(), vec![0.0; N]);
        fft(&mut re, &mut im, false);
        re[LIFTER..=N - LIFTER].fill(0.0);
        im[LIFTER..=N - LIFTER].fill(0.0);
        fft(&mut re, &mut im, true);
        re.iter().map(|v| v / N as f64).collect()
    }

    /// The envelope's highest point between `lo` and `hi` Hz, refined by a parabola.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn peak_hz(envelope: &[f64], lo: f64, hi: f64) -> f32 {
        let bin = f64::from(RATE) / N as f64;
        let (first, last) = ((lo / bin).ceil() as usize, (hi / bin).floor() as usize);
        let best = (first..=last).fold(first, |best, k| {
            if envelope[k] > envelope[best] {
                k
            } else {
                best
            }
        });
        let (a, b, c) = (envelope[best - 1], envelope[best], envelope[best + 1]);
        let curve = a - 2.0 * b + c;
        let shift = if curve < 0.0 {
            (0.5 * (a - c) / curve).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        ((best as f64 + shift) * bin) as f32
    }

    /// The two formants (Hz) of `x`'s spectral envelope over the [`N`] samples from `at`: a Hann
    /// window, the log power spectrum floored 60 dB under its top, and its *true envelope*
    /// (Röbel & Rodet, 2005): cepstral smoothing iterated, each time the spectrum lifted to the
    /// smoothed curve where it lies under it, so the curve rides the harmonics' peaks instead of
    /// sagging into the gaps between them. The first formant is its highest point in 400–950 Hz,
    /// the second in 950–1600 Hz. ⚠ `pub(super)`: the live path's tests (TASK-650) read the same
    /// formants.
    pub(super) fn formants(x: &[f32], at: usize) -> [f32; 2] {
        formants_in(x, at, [(400.0, 950.0), (950.0, 1_600.0)])
    }

    /// [`formants`] looked for in `bands` (Hz) — where a formant moved by the live path's Formant
    /// (TASK-650) has gone.
    #[allow(clippy::cast_precision_loss)]
    pub(super) fn formants_in(x: &[f32], at: usize, bands: [(f64, f64); 2]) -> [f32; 2] {
        let mut re: Vec<f64> = (0..N)
            .map(|i| f64::from(x[at + i]) * (0.5 - 0.5 * (TAU * i as f64 / N as f64).cos()))
            .collect();
        let mut im = vec![0.0; N];
        fft(&mut re, &mut im, false);
        let mut log: Vec<f64> = re
            .iter()
            .zip(&im)
            .map(|(r, i)| 10.0 * (r * r + i * i + 1e-30).log10())
            .collect();
        let top = log.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        for v in &mut log {
            *v = v.max(top - 60.0);
        }
        let mut envelope = smooth(&log);
        for _ in 0..20 {
            for (v, e) in log.iter_mut().zip(&envelope) {
                *v = v.max(*e);
            }
            envelope = smooth(&log);
        }
        bands.map(|(lo, hi)| peak_hz(&envelope, lo, hi))
    }

    #[test]
    fn a_vowel_moved_up_three_semitones_sings_there_and_keeps_its_length() {
        let voice = vowel(220.0, 48_000);
        let moved = shift(&voice, RATE, 3.0, 0.0);
        assert_eq!(moved.len(), voice.len());
        // 220 Hz · 2^(3/12) = 261.63 Hz, all through the steady middle.
        let want = 220.0 * ratio(3.0, 0.0);
        for at in (12_000..=34_000).step_by(2_000) {
            assert_pitch(&moved, at, want);
        }
        // The same move as a span over all of it, and its card's line before and after.
        let step = PitchMove {
            start: 0,
            end: voice.len(),
            semitones: 3.0,
            cents: 0.0,
        };
        assert_pitch(&apply_moves(&voice, RATE, &[step]), 20_000, want);
        let line = pitch_line(&voice, RATE, 480);
        assert_eq!(line.len(), 100);
        assert!(line[20..80]
            .iter()
            .all(|hz| hz.is_some_and(|hz| (hz - 220.0).abs() < 2.2)));
    }

    #[test]
    fn a_moved_voice_keeps_its_formants() {
        // A low "ah" (110 Hz): its harmonics, 110 Hz apart and 131 Hz once moved, trace the
        // formants finely enough to place them to a few percent. (At 220 Hz they sit 262 Hz
        // apart once moved, half the 500 Hz between the formants: too sparse for any envelope
        // to place a peak to 5 %.)
        let voice = vowel(110.0, 48_000);
        let moved = shift(&voice, RATE, 3.0, 0.0);
        let r = ratio(3.0, 0.0);
        assert_pitch(&moved, 20_000, 110.0 * r);
        let source = formants(&voice, 20_000);
        let kept = formants(&moved, 20_000);
        for (s, k) in source.iter().zip(&kept) {
            assert!(
                (k - s).abs() <= s * 0.05,
                "{kept:?} Hz against {source:?} Hz"
            );
        }
        // The check can fail: the same vowel read 2^(3/12) times as fast (a chipmunk) moves its
        // formants with its pitch, by 19 %.
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let chipmunk: Vec<f32> = (0..voice.len())
            .map(|i| {
                let at = i as f64 * f64::from(r);
                let (j, t) = (at as usize, (at - at.floor()) as f32);
                if j + 1 < voice.len() {
                    voice[j] + (voice[j + 1] - voice[j]) * t
                } else {
                    0.0
                }
            })
            .collect();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let squeaked = formants(&chipmunk, (20_000.0 / r).round() as usize);
        assert!(
            source
                .iter()
                .zip(&squeaked)
                .any(|(s, c)| (c - s).abs() > s * 0.10),
            "{squeaked:?} Hz against {source:?} Hz"
        );
    }

    #[test]
    fn no_move_is_the_input_bit_for_bit() {
        let voice = vowel(220.0, 9_600);
        assert!(same_bits(&shift(&voice, RATE, 0.0, 0.0), &voice));
        // Not a number is no move.
        assert!(same_bits(
            &shift(&voice, RATE, f32::NAN, f32::INFINITY),
            &voice
        ));
        let none = PitchMove {
            start: 1_000,
            end: 8_000,
            semitones: 0.0,
            cents: 0.0,
        };
        assert!(same_bits(&apply_moves(&voice, RATE, &[none]), &voice));
        assert!(same_bits(&apply_moves(&voice, RATE, &[]), &voice));
        // Empty, reversed and out-of-range spans are nothing.
        let up = |start, end| PitchMove {
            start,
            end,
            semitones: 4.0,
            cents: 0.0,
        };
        let nothing = [up(500, 500), up(800, 300), up(20_000, 30_000)];
        assert!(same_bits(&apply_moves(&voice, RATE, &nothing), &voice));
        assert!(shift(&[], RATE, 5.0, 0.0).is_empty());
        // The ratio: exact at no move, held to an octave and to half a semitone.
        assert_eq!(ratio(0.0, 0.0), 1.0);
        assert_eq!(ratio(0.5, -50.0), 1.0);
        assert!((ratio(12.0, 0.0) - 2.0).abs() < 1e-6);
        assert!((ratio(-40.0, 0.0) - 0.5).abs() < 1e-6);
        assert!((ratio(0.0, 80.0) - 2f32.powf(0.5 / 12.0)).abs() < 1e-6);
    }

    #[test]
    fn unvoiced_audio_inside_a_move_and_everything_outside_it_are_untouched() {
        // A vowel, silence, white noise, silence, a vowel (0.3, 0.15, 0.3, 0.15, 0.3 s). The
        // silences keep every pitch frame and grain of the vowels clear of the noise.
        let mut rng = Rng::new(0x5eed);
        let mut x = vowel(220.0, 14_400);
        x.resize(21_600, 0.0);
        x.extend((0..14_400).map(|_| 0.2 * rng.next_bipolar()));
        x.resize(43_200, 0.0);
        x.extend(vowel(220.0, 14_400));
        let noise = 21_600..36_000;
        // Moved +5 st from inside the first vowel to inside the second.
        let span = 7_200..50_400;
        let step = PitchMove {
            start: span.start,
            end: span.end,
            semitones: 5.0,
            cents: 0.0,
        };
        let y = apply_moves(&x, RATE, &[step]);
        assert_eq!(y.len(), x.len());
        assert!(same_bits(&y[noise.clone()], &x[noise]), "the noise moved");
        assert!(same_bits(&y[..span.start], &x[..span.start]));
        assert!(same_bits(&y[span.end..], &x[span.end..]));
        // The vowels inside the span did move: 220 Hz · 2^(5/12) = 293.66 Hz.
        let want = 220.0 * ratio(5.0, 0.0);
        assert_pitch(&y, 7_680, want);
        assert_pitch(&y, 44_000, want);
    }

    #[test]
    fn a_stereo_clip_is_moved_on_one_set_of_marks_so_its_image_stays() {
        // ⛔ Wavelyne's TASK-412: an audio clip has two channels, and each moved on marks of its
        // own would put the two sides' pulses at different places — the image smeared.
        let voice = vowel(220.0, 24_000);
        let step = PitchMove {
            start: 4_800,
            end: 19_200,
            semitones: 4.0,
            cents: 25.0,
        };
        let mono = apply_moves(&voice, RATE, &[step]);
        // Left and right the same: both come out as the mono move, bit for bit.
        let both = apply_moves_channels(&[&voice, &voice], RATE, &[step], &mut |_| {});
        assert_eq!(both.len(), 2);
        assert!(same_bits(&both[0], &mono) && same_bits(&both[1], &mono));
        // A right channel at half the level is the left's at half, sample for sample: one set of
        // marks, one crossfade.
        let half: Vec<f32> = voice.iter().map(|v| v * 0.5).collect();
        let pair = apply_moves_channels(&[&voice, &half], RATE, &[step], &mut |_| {});
        for (l, r) in pair[0].iter().zip(&pair[1]) {
            assert!((l * 0.5 - r).abs() < 1e-5, "{l} against {r}");
        }
        assert_pitch(&pair[0], 9_000, 220.0 * ratio(4.0, 25.0));
        assert_pitch(&pair[1], 9_000, 220.0 * ratio(4.0, 25.0));
        // The progress only goes forward, passes the first move half way and ends at one.
        let mut told = Vec::new();
        let _ = apply_moves_channels(&[&voice], RATE, &[step, step], &mut |done| told.push(done));
        assert!(told.windows(2).all(|pair| pair[0] <= pair[1]), "{told:?}");
        assert!(
            told.iter().any(|done| (*done - 0.5).abs() < 1e-9),
            "{told:?}"
        );
        assert!(told.last().is_some_and(|done| (*done - 1.0).abs() < 1e-12));
    }

    #[test]
    fn where_moves_overlap_the_later_wins_and_the_edges_never_click() {
        let voice = vowel(220.0, 48_000);
        let a = PitchMove {
            start: 9_600,
            end: 38_400,
            semitones: 3.0,
            cents: 0.0,
        };
        let b = PitchMove {
            start: 19_200,
            end: 28_800,
            semitones: -2.0,
            cents: 0.0,
        };
        let both = apply_moves(&voice, RATE, &[a, b]);
        let only_a = apply_moves(&voice, RATE, &[a]);
        let only_b = apply_moves(&voice, RATE, &[b]);
        // Inside the later move (clear of its 10 ms edges) it alone is heard; the earlier is
        // heard where it alone lies; outside both, the input.
        assert!(same_bits(&both[19_680..28_320], &only_b[19_680..28_320]));
        assert!(same_bits(&both[9_600..19_200], &only_a[9_600..19_200]));
        assert!(same_bits(&both[28_800..38_400], &only_a[28_800..38_400]));
        assert!(same_bits(&both[..9_600], &voice[..9_600]));
        assert!(same_bits(&both[38_400..], &voice[38_400..]));
        assert_pitch(&both, 23_000, 220.0 * ratio(-2.0, 0.0));
        assert_pitch(&both, 12_000, 220.0 * ratio(3.0, 0.0));
        // No click where a move begins or ends: no step from one sample to the next across an
        // edge is much bigger than the voice's own or the moved voice's.
        let steepest = |x: &[f32], at: Range<usize>| {
            x[at.start - 1..at.end]
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0f32, f32::max)
        };
        let own = steepest(&voice, 1_000..47_000).max(steepest(&only_a, 12_000..36_000));
        for edge in [9_600, 38_400] {
            let across = steepest(&only_a, edge - 960..edge + 960);
            assert!(
                across <= own * 1.25,
                "{across} across {edge}, {own} its own"
            );
        }
    }
}
