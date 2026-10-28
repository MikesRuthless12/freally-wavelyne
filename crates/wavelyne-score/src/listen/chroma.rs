//! Chroma (FR-159): which of the twelve pitch classes an onset struck, whatever their octave —
//! a chord read as note names (decision 6: chords are judged as sets of names).
//!
//! How it hears an onset is a [`Strike`] — a strum's ([`STRUMS`](super::STRUMS)) or keys'
//! struck together ([`KEYS`](super::KEYS)):
//!
//! - **The window after the onset** (250 ms for a strum, its strings 8–15 ms apart all in; 80 ms
//!   for keys; cut short at the next onset) in **a transform of its own**: a Hann window over
//!   all of it, our FFT at the next power of two. The hop's 43 ms frame has bins wider than a
//!   semitone under 400 Hz, where a guitar's chord tones are; a 250 ms window resolves them.
//!   Its peaks over a floor [`CHROMA_RANGE_DB`](super::CHROMA_RANGE_DB) under the strongest,
//!   each placed between bins (a parabola through the log magnitudes).
//! - **Struck now, not ringing on** (the onset chroma), read on short frames just before and
//!   just after the onset: something was struck only if the band rose ([`Strike::jump`]: a
//!   held chord's beating partials can make an onset where nothing was); a note counts only if
//!   its fundamental held up across the onset — at least [`Strike::struck`] of what it was —
//!   or, for a strum, one of its first partials rose as the band did (an
//!   up-strum re-plucks a string about as loud as it rang). A note still sounding from before
//!   (a damper's tail, the room) falls across the onset. (Taking the spectrum before away bin
//!   by bin would leave a twice-heard partial's flanks as false peaks.)
//! - **Notes, not partials:** the strongest harmonic series first — a peak's own magnitude and
//!   those of the free peaks at its 2nd to 4th harmonics (within
//!   [`HARMONIC_TOLERANCE`](super::HARMONIC_TOLERANCE); up to the 20th are claimed, a low
//!   string's upper partials its own) — is a note, and claims those peaks; then the next, down
//!   to [`NOTE_SHARE`](super::NOTE_SHARE) of the first. A note has a partial at its 2nd or 3rd
//!   harmonic (a room's lone ringing mode has none), and a peak too weak beside the partials it
//!   would claim ([`HARMONIC_SUPPORT`](super::HARMONIC_SUPPORT)) is no fundamental of theirs.
//!   So a C's third harmonic, a G an octave and a fifth up, is the C's — never a G a lesson
//!   would hear as played. Notes that rang on claim their partials but don't count; and if the
//!   loudest struck is under [`STRUCK_SHARE`](super::STRUCK_SHARE) of the loudest sounding,
//!   nothing tonal was struck (a knock, a key struck again softer than it rang). A note's
//!   strength, once it is found, also counts the 2nd to 4th harmonics a lower note took for
//!   upper partials where they sit nearer its own harmonic (an A3's 7th, 1.9 % off, is a G4's
//!   4th, 0.7 % off): a room's comb can leave a chord's top string 20 dB under the rest, and
//!   its partials are most of what it has.
//! - **The chroma:** each pitch class's struck notes' strength, log compressed —
//!   `ln(1 + γ·s/s_max) / ln(1 + γ)` ([`CHROMA_GAMMA`](super::CHROMA_GAMMA)) — so a softer
//!   chord tone still reads as present. **The bass:** the lowest note at least
//!   [`BASS_SHARE`](super::BASS_SHARE) as strong as the strongest — what tells a D sus4 from
//!   the G sus2 of the same three names.

use super::fft::{hann, Complex, RealFft};
use super::frames::{samples, sizes, Frames};
use super::{
    BASS_SHARE, CHROMA_GAMMA, CHROMA_RANGE_DB, HARMONIC_SUPPORT, HARMONIC_TOLERANCE, NOTE_SHARE,
    STRUCK_SHARE,
};

/// The highest frequency (Hz) the chroma reads (the lowest is the strike's).
const HIGH_HZ: f32 = 5_000.0;
/// The most peaks a window's spectrum keeps (the strongest, if more).
const PEAKS: usize = 96;
/// The highest harmonic a note claims.
const HARMONICS: usize = 20;
/// The most notes an onset holds.
const NOTES: usize = 12;
/// The short frames after the onset whose loudest is its jump: each half a frame on.
const AFTER_FRAMES: u64 = 3;
/// An onset's analysis, a stage a hop ([`Chroma::prepare`]): its window's spectrum, its jump,
/// its peaks, its notes.
const STAGES: u8 = 4;

/// An onset's chroma: the twelve pitch classes' strengths from C (the strongest 1), the bass's
/// pitch class, the strongest struck note's frequency (Hz), and where the onset was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnsetChroma {
    pub at: u64,
    pub chroma: [f32; 12],
    pub bass: Option<u8>,
    pub top: f32,
}

impl OnsetChroma {
    /// The chroma as a detection carries it: 0 … 255, the strongest 255.
    pub fn bytes(&self) -> [u8; 12] {
        self.chroma
            .map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    /// How many pitch classes are at least `share` of the strongest.
    pub fn strong(&self, share: f32) -> usize {
        self.chroma.iter().filter(|&&c| c >= share).count()
    }
}

/// How an onset chroma tells what was struck from what rang on — a strum's or keys'
/// ([`STRUMS`](super::STRUMS), [`KEYS`](super::KEYS)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    /// The window after the onset (ms).
    pub window_ms: f32,
    /// The lowest frequency it reads (Hz): its notes' lowest fundamental (a note under it is
    /// read as its harmonics, a chord of them).
    pub low_hz: f32,
    /// The frames the jump is read on, in the hop's frames (1: 43 ms at 48 kHz; 2: 85 ms).
    pub frames: usize,
    /// The band from `low_hz` to 5 kHz at least this many times louder after the onset than
    /// before: something was struck.
    pub jump: f32,
    /// A note's fundamental at least this many times as loud after the onset as before: it was
    /// struck, not ringing on.
    pub struck: f32,
    /// A note counts as struck by a partial (2nd to 4th) that rose as much, not only by its
    /// fundamental.
    pub partials: bool,
}

/// A spectral peak: where (Hz) and how strong (its magnitude).
#[derive(Clone, Copy, Debug, Default)]
struct Peak {
    hz: f32,
    mag: f32,
    /// How much louder it was just after the onset than just before.
    jump: f32,
}

/// What a peak is to the notes found so far.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Claim {
    /// No note's yet.
    Free,
    /// A note's upper partial (5th to 20th), this far (a share) from its harmonic: no note's
    /// fundamental, but still the 2nd to 4th harmonic it sits nearer of a higher note's — up to
    /// its 8th (past it, a stiff string's partials run 2 % sharp and more: their place no
    /// measure of whose they are; a piano's E4's 9th, 1.7 % sharp, is not a speck's 4th).
    Upper(f32),
    /// A note's fundamental, or its 2nd to 4th harmonic.
    Taken,
}

/// The chroma of onsets, over one window length.
pub struct Chroma {
    /// The window (samples) and its transform.
    window: usize,
    fft: RealFft,
    hann: Vec<f32>,
    bins: Vec<Complex>,
    lo: usize,
    hi: usize,
    bin_hz: f32,
    spectrum: Vec<f32>,
    /// The short frame (twice the hop's) and its transform: the jump at the onset.
    short: usize,
    short_fft: RealFft,
    short_hann: Vec<f32>,
    short_bins: Vec<Complex>,
    short_hz: f32,
    before: Vec<f32>,
    after: Vec<f32>,
    frame: Vec<f32>,
    buf: Vec<f32>,
    peaks: [Peak; PEAKS],
    /// Each peak's higher peaks within tolerance of its 2nd to 20th harmonics, as (harmonic,
    /// peak), low to high — peak `c`'s from `starts[c]` to `starts[c + 1]` — and whether one
    /// is at its 2nd or 3rd harmonic (or it is past the range): found once an onset, read by
    /// every series tried.
    harmonics: Vec<(u8, u8)>,
    starts: [usize; PEAKS + 1],
    partials: [bool; PEAKS],
    a4: f32,
    strike: Strike,
    /// The onset whose window is open, how many stages of its analysis are done, the peaks its
    /// third found and the chroma its last.
    open: Option<u64>,
    stage: u8,
    found: usize,
    ready: Option<OnsetChroma>,
}

impl Chroma {
    /// A chroma at `rate`, hearing onsets as `strike` says. Allocates.
    pub fn new(rate: f32, strike: Strike) -> Self {
        let window = samples(strike.window_ms, rate).max(64);
        let size = window.next_power_of_two();
        let bin_hz = rate / size as f32;
        // A bin under the lowest, so a note at the very bottom still stands as a peak.
        let lo = ((strike.low_hz / bin_hz).floor() as usize)
            .saturating_sub(1)
            .max(1);
        let hi = ((HIGH_HZ / bin_hz).ceil() as usize).min(size / 2 - 1);
        let short = strike.frames.max(1) * sizes(rate).0;
        Self {
            window,
            fft: RealFft::new(size),
            hann: hann(window),
            bins: vec![Complex::ZERO; size / 2 + 1],
            lo,
            hi,
            bin_hz,
            spectrum: vec![0.0; hi - lo + 1],
            short,
            short_fft: RealFft::new(short),
            short_hann: hann(short),
            short_bins: vec![Complex::ZERO; short / 2 + 1],
            short_hz: rate / short as f32,
            before: vec![0.0; short / 2 + 1],
            after: vec![0.0; short / 2 + 1],
            frame: vec![0.0; short / 2 + 1],
            buf: vec![0.0; window.max(short)],
            peaks: [Peak::default(); PEAKS],
            harmonics: Vec::with_capacity(PEAKS * (PEAKS - 1) / 2),
            starts: [0; PEAKS + 1],
            partials: [false; PEAKS],
            a4: 440.0,
            strike,
            open: None,
            stage: 0,
            found: 0,
            ready: None,
        }
    }

    /// Its window (samples).
    pub fn window(&self) -> u64 {
        self.window as u64
    }

    /// How many past samples it reads at most, its onsets heard up to `lag` samples late.
    pub fn reach(&self, lag: u64) -> usize {
        self.window + self.short + lag as usize
    }

    /// The short frame from `start`'s magnitudes into `out`.
    fn short_spectrum(&mut self, frames: &Frames, start: u64, out: &mut [f32]) {
        let buf = &mut self.buf[..self.short];
        frames.copy(start, buf);
        for (x, w) in buf.iter_mut().zip(&self.short_hann) {
            *x *= w;
        }
        self.short_fft.forward(buf, &mut self.short_bins);
        for (o, b) in out.iter_mut().zip(&self.short_bins) {
            *o = b.norm();
        }
    }

    /// An onset at `at` (`frames` holding the frame before it): its window opens. One still
    /// open is let go — [`Chroma::close`] it first to keep it.
    pub fn open(&mut self, frames: &Frames, at: u64) {
        let mut before = std::mem::take(&mut self.before);
        self.short_spectrum(frames, at.wrapping_sub(self.short as u64), &mut before);
        self.before = before;
        self.open = Some(at);
        self.stage = 0;
    }

    /// One hop: once the open window's samples are all in, the next stage of its analysis —
    /// so a whole window's chroma is ready by the time [`Chroma::close`] may hand it on, and no
    /// hop carries all of it (the audio thread's worst block). A window cut short is analysed
    /// again when it closes.
    pub fn prepare(&mut self, frames: &Frames) {
        let Some(at) = self.open else {
            return;
        };
        if self.stage < STAGES && frames.end() >= at + self.window.max(self.short) as u64 {
            self.stage(frames, at, self.window);
        }
    }

    /// The onset whose window is open.
    pub fn opened(&self) -> Option<u64> {
        self.open
    }

    /// The open onset's chroma over its window — whole, or cut short where the next onset
    /// came (`until`) — from `frames`, which must hold it; the window closes. `None` with
    /// nothing open or nothing struck.
    pub fn close(&mut self, frames: &Frames, until: u64) -> Option<OnsetChroma> {
        let at = self.open.take()?;
        let len = (until.saturating_sub(at) as usize).min(self.window);
        if len < 64 {
            return None;
        }
        if len < self.window {
            self.stage = 0;
        }
        while self.stage < STAGES {
            self.stage(frames, at, len);
        }
        self.ready.take()
    }

    /// The next stage of the analysis of the `len` samples from `at`.
    fn stage(&mut self, frames: &Frames, at: u64, len: usize) {
        match self.stage {
            0 => {
                // The window's spectrum: the Hann window stretched over a shorter one.
                frames.copy(at, &mut self.buf[..len]);
                for (i, x) in self.buf[..len].iter_mut().enumerate() {
                    *x *= self.hann[i * self.window / len];
                }
                self.fft.forward(&self.buf[..len], &mut self.bins);
                for (o, b) in self.spectrum.iter_mut().zip(&self.bins[self.lo..=self.hi]) {
                    *o = b.norm();
                }
            }
            1 => {
                // The jump: the loudest of the short frames after the onset (the first always).
                let mut after = std::mem::take(&mut self.after);
                let mut frame = std::mem::take(&mut self.frame);
                let step = self.short as u64 / 2;
                self.short_spectrum(frames, at, &mut after);
                for k in 1..AFTER_FRAMES {
                    let start = at + k * step;
                    if start + self.short as u64 > at + len as u64 {
                        break;
                    }
                    self.short_spectrum(frames, start, &mut frame);
                    for (a, &f) in after.iter_mut().zip(&frame) {
                        *a = a.max(f);
                    }
                }
                self.after = after;
                self.frame = frame;
            }
            2 => {
                self.found = self.struck_peaks();
                self.find_harmonics(self.found);
            }
            _ => self.ready = self.notes(at, self.found),
        }
        self.stage += 1;
    }

    /// Each of the first `n` peaks' harmonics among the peaks above it (each pair of peaks
    /// once, so the list never outgrows its capacity).
    fn find_harmonics(&mut self, n: usize) {
        self.harmonics.clear();
        for c in 0..n {
            self.starts[c] = self.harmonics.len();
            let f0 = self.peaks[c].hz;
            self.partials[c] = 2.0 * f0 > HIGH_HZ;
            for j in c + 1..n {
                let ratio = self.peaks[j].hz / f0;
                let h = ratio.round();
                if h > HARMONICS as f32 {
                    break;
                }
                if h < 2.0 || (ratio / h - 1.0).abs() > HARMONIC_TOLERANCE {
                    continue;
                }
                self.partials[c] |= h <= 3.0;
                self.harmonics.push((h as u8, j as u8));
            }
        }
        self.starts[n] = self.harmonics.len();
    }

    /// The window's peaks (each with its jump) into `self.peaks`, low to high; how many — none
    /// if the band didn't rise (nothing struck).
    fn struck_peaks(&mut self) -> usize {
        let s = &self.spectrum;
        let most = s.iter().fold(0.0f32, |m, &v| m.max(v));
        if most <= 0.0 {
            return 0;
        }
        let floor = most * 10f32.powf(-CHROMA_RANGE_DB / 20.0);
        let mut n = 0;
        // Whether the onset struck anything: the band rose across it (a held chord whose partials
        // beat may make an onset where nothing was struck, and one beat's dip proves nothing).
        let band = |v: &[f32]| {
            let (lo, hi) = (
                (self.strike.low_hz / self.short_hz) as usize,
                (HIGH_HZ / self.short_hz) as usize,
            );
            v[lo.max(1)..=hi.min(v.len() - 1)].iter().sum::<f32>()
        };
        let jumped = band(&self.after) >= self.strike.jump * band(&self.before);
        if !jumped {
            return 0;
        }
        for k in 1..s.len() - 1 {
            let (l, c, r) = (s[k - 1], s[k], s[k + 1]);
            if !(c > floor && c > l && c >= r) {
                continue;
            }
            let (ll, lc, lr) = (l.max(1e-12).ln(), c.ln(), r.max(1e-12).ln());
            let curve = ll - 2.0 * lc + lr;
            let delta = if curve < 0.0 {
                (0.5 * (ll - lr) / curve).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            let hz = ((self.lo + k) as f32 + delta) * self.bin_hz;
            // Its jump, in the short frames' bins about it.
            let bin = (hz / self.short_hz).round() as usize;
            let near = |v: &[f32]| {
                let (a, b) = (bin.saturating_sub(1), (bin + 1).min(v.len() - 1));
                v[a..=b].iter().fold(0.0f32, |m, &x| m.max(x))
            };
            let (after, before) = (near(&self.after), near(&self.before));
            let peak = Peak {
                hz,
                mag: c,
                jump: after / before.max(1e-12),
            };
            if n < PEAKS {
                self.peaks[n] = peak;
                n += 1;
            } else if let Some(weakest) =
                self.peaks.iter_mut().min_by(|a, b| a.mag.total_cmp(&b.mag))
            {
                // More peaks than kept: the weakest gives way (sorted again below).
                if peak.mag > weakest.mag {
                    *weakest = peak;
                }
            }
        }
        self.peaks[..n].sort_unstable_by(|a, b| a.hz.total_cmp(&b.hz));
        n
    }

    /// `c` as a note: the free peaks at its harmonics (the strongest within tolerance of each,
    /// 2nd to 20th; with `shared`, its 2nd to 4th may be peaks another note took for upper
    /// partials, where they sit nearer its harmonic than that note's) into `of`; its strength
    /// (its own and its 2nd to 4th harmonics' — the templates' — summed), the loudest partial
    /// it claims, and whether a peak (claimed or not) is at its 2nd or 3rd harmonic — a note
    /// has partials; a room's lone ringing mode has none.
    fn series(
        &self,
        c: usize,
        claims: &[Claim],
        shared: bool,
        of: &mut [usize; HARMONICS + 1],
    ) -> (f32, f32, bool) {
        let peaks = &self.peaks;
        let f0 = peaks[c].hz;
        *of = [usize::MAX; HARMONICS + 1];
        for &(h, j) in &self.harmonics[self.starts[c]..self.starts[c + 1]] {
            let (h, j) = (usize::from(h), usize::from(j));
            let usable = match claims[j] {
                Claim::Free => true,
                Claim::Upper(theirs) => {
                    shared && h <= 4 && (peaks[j].hz / (h as f32 * f0) - 1.0).abs() < theirs
                }
                Claim::Taken => false,
            };
            if usable && (of[h] == usize::MAX || peaks[j].mag > peaks[of[h]].mag) {
                of[h] = j;
            }
        }
        let mut strength = peaks[c].mag;
        let mut loudest = 0.0f32;
        for (h, &j) in of.iter().enumerate().skip(2) {
            if j != usize::MAX {
                if h <= 4 {
                    strength += peaks[j].mag;
                }
                loudest = loudest.max(peaks[j].mag);
            }
        }
        (strength, loudest, self.partials[c])
    }

    /// The notes among the first `n` peaks, as a chroma for the onset at `at`.
    fn notes(&self, at: u64, n: usize) -> Option<OnsetChroma> {
        let mut claims = [Claim::Free; PEAKS];
        let mut notes = [(0.0f32, 0.0f32); NOTES];
        let mut count = 0;
        // The strongest series' strength, struck or ringing: the others are measured against it
        // (noise beside a note struck again softer than it rang is no note either).
        let mut first = None;
        let mut of = [usize::MAX; HARMONICS + 1];
        for _ in 0..PEAKS {
            // The strongest series left whose fundamental is no mere speck beside it.
            let mut best: Option<(usize, f32)> = None;
            let mut best_of = [usize::MAX; HARMONICS + 1];
            for c in 0..n {
                if claims[c] != Claim::Free {
                    continue;
                }
                let (sum, loudest, partials) = self.series(c, &claims, false, &mut of);
                if !partials || self.peaks[c].mag < HARMONIC_SUPPORT * loudest {
                    continue;
                }
                if best.is_none_or(|(_, s)| sum > s) {
                    best = Some((c, sum));
                    best_of = of;
                }
            }
            let Some((c, sum)) = best else {
                break;
            };
            if first.is_some_and(|f| sum < NOTE_SHARE * f) {
                break;
            }
            first.get_or_insert(sum);
            // How strong it sounds: its 2nd to 4th harmonics counted where a lower note took
            // them for upper partials but they sit nearer its own (an A3's 7th, 1.9 % off, is a
            // G4's 4th, 0.7 % off: a room's comb can leave that G4 21 dB under the A3, and
            // without its partials a sus4 reads as a power chord). Notes are found only on what
            // no other note explains, so no partial of another makes a note of a speck.
            let (strength, _, _) = self.series(c, &claims, true, &mut of);
            claims[c] = Claim::Taken;
            // Struck if its fundamental held up across the onset, or one of its first partials
            // rose as much as a strike raises the band (a key struck again
            // softer than it rang gains only its upper partials); else it rang on from before,
            // and only its partials are taken out of the way.
            let mut struck = self.peaks[c].jump >= self.strike.struck;
            let f0 = self.peaks[c].hz;
            for (h, &j) in best_of.iter().enumerate().skip(2) {
                if j != usize::MAX {
                    claims[j] = match h {
                        ..=4 => Claim::Taken,
                        5..=8 => Claim::Upper((self.peaks[j].hz / (h as f32 * f0) - 1.0).abs()),
                        _ => Claim::Upper(0.0),
                    };
                    struck |=
                        self.strike.partials && h <= 4 && self.peaks[j].jump >= self.strike.jump;
                }
            }
            if struck && count < NOTES {
                notes[count] = (self.peaks[c].hz, strength);
                count += 1;
            }
        }
        // Nothing tonal struck: no note, or only specks beside what rang on (a knock, a key
        // struck again softer than it rang).
        let loudest_struck = notes[..count].iter().fold(0.0f32, |m, n| m.max(n.1));
        if count == 0 || loudest_struck < STRUCK_SHARE * first.unwrap_or(0.0) {
            return None;
        }
        let notes = &mut notes[..count];
        let mut sums = [0.0f32; 12];
        for &(hz, s) in notes.iter() {
            sums[pitch_class(hz, self.a4) as usize] += s;
        }
        let most = sums.iter().fold(0.0f32, |m, &s| m.max(s));
        let strongest = notes.iter().fold(0.0f32, |m, n| m.max(n.1));
        let bass = notes
            .iter()
            .filter(|n| n.1 >= BASS_SHARE * strongest)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|n| pitch_class(n.0, self.a4));
        let norm = CHROMA_GAMMA.ln_1p();
        let top = notes
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0.0, |n| n.0);
        Some(OnsetChroma {
            at,
            chroma: sums.map(|s| (CHROMA_GAMMA * s / most).ln_1p() / norm),
            bass,
            top,
        })
    }

    /// A4's frequency (Hz) the pitch classes are named against.
    pub fn set_a4(&mut self, a4: f32) {
        self.a4 = a4;
    }

    /// Forgets everything heard.
    pub fn reset(&mut self) {
        self.open = None;
        self.stage = 0;
        self.ready = None;
    }
}

/// The pitch class (0 = C) nearest `hz`, A4 at `a4` Hz.
fn pitch_class(hz: f32, a4: f32) -> u8 {
    let note = 69.0 + 12.0 * (hz / a4).log2();
    (note.round() as i32).rem_euclid(12) as u8
}
