//! ⛔ **The test phrases a factory preset is rendered through** — made here, in code, the same
//! bytes every time (THE FLAGSHIP STANDARD rule 5: no outside sample, even in a test).
//!
//! Each is four bars at 120 BPM (eight seconds), stereo, peaking at −6 dBFS so a preset has the
//! headroom a mix gives it. ⚠ Not music to be judged, a fixture to be measured: every part is
//! there because some device in the category acts on it.

use std::f64::consts::TAU;

use super::Category;

/// The phrase's length, in seconds.
pub const SECONDS: f64 = 8.0;
/// One beat at 120 BPM, in seconds.
const BEAT: f64 = 0.5;
/// What the louder of the two channels peaks at.
const PEAK: f64 = 0.5;

/// ⛔ **The category's phrase at `rate`**, left and right.
#[must_use]
pub fn of(category: Category, rate: f64) -> (Vec<f64>, Vec<f64>) {
    match category {
        Category::LowEnd => low_end(rate),
        Category::Stereo => stereo(rate),
        Category::Instrument | Category::Percussive => instrument_input(rate),
    }
}

/// ⛔ **The notes a category's devices are played** — [`INSTRUMENT`] for an instrument, none
/// for every audio category.
#[must_use]
pub fn notes_of(category: Category) -> &'static [PhraseNote] {
    match category {
        Category::Instrument | Category::Percussive => &INSTRUMENT,
        _ => &[],
    }
}

/// One note of a played phrase, in beats at 120 BPM.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhraseNote {
    /// Where it starts, in beats.
    pub start: f64,
    /// How long it is held, in beats.
    pub beats: f64,
    /// Which key (MIDI).
    pub note: u8,
    /// How hard, `0 ..= 1`.
    pub velocity: f32,
}

/// A [`PhraseNote`], written short: start and length in beats, key, velocity out of 127.
#[allow(clippy::cast_lossless)]
const fn played(start: f64, beats: f64, note: u8, velocity: u8) -> PhraseNote {
    PhraseNote {
        start,
        beats,
        note,
        velocity: velocity as f32 / 127.0,
    }
}

/// ⛔ How long an instrument's phrase runs, in seconds: four bars, and a bar's half for the
/// last notes' tails.
pub const INSTRUMENT_SECONDS: f64 = 9.0;

/// ⛔⛔ **THE INSTRUMENT PHRASE** (TASK-673) — four bars at 120 BPM over MIDI 28–96, every part
/// there because some sound in a synth's library is for it:
///
/// 1. **a bass line** (E1 to E2) in eighths and quarters, accents against ghost notes — what a
///    bass, a sub and an 808 are for;
/// 2. **held chords** (two five-note voicings, two beats each) — what a pad, keys and a chord
///    preset are for, and how a poly patch's voices stack;
/// 3. **a lead line** whose notes overlap, so a legato patch glides — what a lead is for;
/// 4. **a staccato run** of sixteenths from E4 up to C7 and back, loud against soft — what a
///    pluck, a mallet, a stab and an arpeggio are for, and velocity heard.
///
/// ⚠ Every note at a velocity of its own (40 … 120 of 127), so a patch that ignores velocity and
/// one that answers it are two different renders.
pub const INSTRUMENT: [PhraseNote; 33] = [
    // Bar 1: the bass line.
    played(0.0, 0.75, 28, 112),
    played(1.0, 0.4, 28, 64),
    played(1.5, 0.4, 31, 96),
    played(2.0, 0.9, 33, 120),
    played(3.0, 0.4, 36, 88),
    played(3.5, 0.4, 40, 70),
    // Bar 2: held chords — A minor nine, then F major seven.
    played(4.0, 1.9, 45, 92),
    played(4.0, 1.9, 52, 84),
    played(4.0, 1.9, 55, 80),
    played(4.0, 1.9, 59, 76),
    played(4.0, 1.9, 60, 82),
    played(6.0, 1.9, 41, 72),
    played(6.0, 1.9, 48, 66),
    played(6.0, 1.9, 52, 62),
    played(6.0, 1.9, 57, 60),
    played(6.0, 1.9, 64, 68),
    // Bar 3: the lead line, each note overlapping the next.
    played(8.0, 1.1, 69, 100),
    played(9.0, 0.6, 72, 84),
    played(9.5, 0.6, 74, 92),
    played(10.0, 1.1, 76, 118),
    played(11.0, 0.6, 79, 96),
    played(11.5, 0.45, 76, 80),
    // Bar 4: the staccato run, loud against soft, up to C7 and back.
    played(12.0, 0.12, 64, 120),
    played(12.25, 0.12, 69, 40),
    played(12.5, 0.12, 72, 110),
    played(12.75, 0.12, 76, 48),
    played(13.0, 0.12, 81, 116),
    played(13.25, 0.12, 84, 56),
    played(13.5, 0.12, 88, 108),
    played(13.75, 0.12, 93, 44),
    played(14.0, 0.12, 96, 120),
    played(14.5, 0.25, 88, 72),
    played(15.0, 0.5, 76, 90),
];

/// An instrument's input: silence, [`INSTRUMENT_SECONDS`] long — it makes its own sound.
fn instrument_input(rate: f64) -> (Vec<f64>, Vec<f64>) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (INSTRUMENT_SECONDS * rate).round() as usize;
    (vec![0.0; n], vec![0.0; n])
}

/// A small deterministic noise source: the phrase is the same bytes on every machine.
struct Noise(u64);

impl Noise {
    /// −1 … 1.
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        #[allow(clippy::cast_precision_loss)]
        let unit = (self.0 >> 11) as f64 / (1u64 << 53) as f64;
        unit.mul_add(2.0, -1.0)
    }
}

/// Seconds at frame `n`.
#[allow(clippy::cast_precision_loss)]
fn at(n: usize, rate: f64) -> f64 {
    n as f64 / rate
}

/// How many frames the phrase holds.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn frames(rate: f64) -> usize {
    (SECONDS * rate).round() as usize
}

/// A kick struck at `start` seconds, read at `t`: a pitch falling from 160 Hz to its 48 Hz body,
/// and a 2 ms click.
fn kick(t: f64, start: f64, noise: &mut Noise) -> f64 {
    let since = t - start;
    if !(0.0..0.6).contains(&since) {
        return 0.0;
    }
    // ⚠ The phase of a falling sweep is its frequency's integral: 48·t + 112·τ·(1 − e^(−t/τ)).
    let tau = 0.03;
    let phase = 48.0f64.mul_add(since, 112.0 * tau * (1.0 - (-since / tau).exp()));
    let body = (TAU * phase).sin() * (-since / 0.25).exp();
    let click = 0.3 * noise.next() * (-since / 0.002).exp();
    body + click
}

/// ⛔ **The low-end phrase**: a kick on every beat, an 808 line that glides (bar 2 down a tone,
/// bar 4 up a sixth), a thin bass an octave over it in eighths (bars 3–4) for a band sub to
/// shift, and hats left and right.
#[must_use]
pub fn low_end(rate: f64) -> (Vec<f64>, Vec<f64>) {
    let n = frames(rate);
    let mut noise = Noise(0x9E37_79B9_7F4A_7C15);
    let (mut left, mut right) = (vec![0.0; n], vec![0.0; n]);
    // The 808's notes: (start beat, length in beats, hertz, glide-to hertz).
    let notes: [(f64, f64, f64, f64); 4] = [
        (0.0, 4.0, 49.0, 49.0),
        (4.0, 4.0, 55.0, 49.0),
        (8.0, 4.0, 41.2, 41.2),
        (12.0, 4.0, 43.65, 65.4),
    ];
    let mut phase_808 = 0.0;
    let mut phase_bass = 0.0;
    for i in 0..n {
        let t = at(i, rate);
        let beat = t / BEAT;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let kick_at = f64::from(beat.floor() as u32) * BEAT;
        let k = kick(t, kick_at, &mut noise);

        let mut eight = 0.0;
        for (start, length, from, to) in notes {
            let since = t - start * BEAT;
            if (0.0..length * BEAT).contains(&since) {
                // ⚠ The glide takes the note's last beat.
                let glide = ((since - (length - 1.0) * BEAT) / BEAT).clamp(0.0, 1.0);
                let hz = from * (to / from).powf(glide);
                phase_808 += hz / rate;
                let envelope = (since / 0.002).min(1.0) * (-since / 1.2).exp();
                let tone = (TAU * phase_808).sin() + 0.1 * (2.0 * TAU * phase_808).sin();
                eight = (1.4 * tone).tanh() * envelope;
            }
        }

        // The thin bass: the 808's note an octave up, in eighths, bars 3 and 4 — a square
        // through a gentle curve, so it has harmonics a band can be taken from.
        let mut bass = 0.0;
        if beat >= 8.0 {
            let hz = if beat < 12.0 { 82.4 } else { 87.3 };
            phase_bass += hz / rate;
            let since = (t % (BEAT / 2.0)) / (BEAT / 2.0);
            let square = if (phase_bass % 1.0) < 0.5 { 1.0 } else { -1.0 };
            bass = 0.25 * square * (1.0 - since).powi(2);
        }

        // Hats in eighths, alternating sides, the first of each pair the louder.
        let eighth = t % (BEAT / 2.0);
        let hat = 0.12 * noise.next() * (-eighth / 0.03).exp();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let side = ((t / (BEAT / 2.0)).floor() as u32).is_multiple_of(2);

        let mono = 0.55f64.mul_add(k, 0.7f64.mul_add(eight, bass));
        left[i] = mono + if side { hat } else { hat * 0.4 };
        right[i] = mono + if side { hat * 0.4 } else { hat };
    }
    normalised(left, right)
}

/// ⛔ **The stereo phrase**: a wide detuned pad (each side its own detune), a plucked arpeggio
/// panned note by note, and drums (a centred kick and snare, hats either side).
#[must_use]
pub fn stereo(rate: f64) -> (Vec<f64>, Vec<f64>) {
    let n = frames(rate);
    let mut noise = Noise(0xD1B5_4A32_D192_ED03);
    let (mut left, mut right) = (vec![0.0; n], vec![0.0; n]);
    let chord = [130.81, 164.81, 196.0, 246.94];
    let arpeggio = [523.25, 659.26, 783.99, 987.77, 783.99, 659.26];
    // Each pad note's step per frame, each side its own detune (−7 and +7 cents).
    let pad_step =
        chord.map(|hz| [-7.0, 7.0].map(|cents: f64| hz * 2f64.powf(cents / 1_200.0) / rate));
    let mut pad_phase = [[0.0f64; 2]; 4];
    // A one-pole low-pass per side, so the saws are a pad rather than a buzz.
    let mut pad_low = [0.0f64; 2];
    let pad_pole = (-TAU * 1_800.0 / rate).exp();
    for i in 0..n {
        let t = at(i, rate);
        let beat = t / BEAT;

        let mut pad = [0.0; 2];
        for (phases, steps) in pad_phase.iter_mut().zip(&pad_step) {
            for ((phase, step), sum) in phases.iter_mut().zip(steps).zip(&mut pad) {
                *phase = (*phase + step) % 1.0;
                *sum += phase.mul_add(2.0, -1.0) * 0.06;
            }
        }
        for side in 0..2 {
            pad_low[side] = pad_pole.mul_add(pad_low[side] - pad[side], pad[side]);
        }

        // The pluck: eighth notes round the arpeggio, each panned its own way.
        let step_len = BEAT / 2.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let step = (t / step_len).floor() as usize;
        let since = t - f64::from(u32::try_from(step).unwrap_or(0)) * step_len;
        let hz = arpeggio[step % arpeggio.len()];
        let pluck = 0.18 * (TAU * hz * since).sin() * (-since / 0.18).exp();
        let pan = [-0.6, 0.6, -0.2, 0.2, 0.7, -0.7][step % 6];

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole_beat = beat.floor() as u32;
        let kick_at = f64::from(whole_beat) * BEAT;
        let k = if whole_beat.is_multiple_of(2) {
            kick(t, kick_at, &mut noise)
        } else {
            0.0
        };
        let snare_since = t - kick_at;
        let snare = if !whole_beat.is_multiple_of(2) && snare_since < 0.25 {
            (0.25f64.mul_add(noise.next(), 0.15 * (TAU * 180.0 * snare_since).sin()))
                * (-snare_since / 0.06).exp()
        } else {
            0.0
        };
        let hat = 0.08 * noise.next() * (-(t % step_len) / 0.025).exp();
        let hat_left = step.is_multiple_of(2);

        let centre = 0.5f64.mul_add(k, snare);
        left[i] = centre
            + pad_low[0]
            + pluck * (1.0 - pan) * 0.5
            + if hat_left { hat } else { hat * 0.3 };
        right[i] = centre
            + pad_low[1]
            + pluck * (1.0 + pan) * 0.5
            + if hat_left { hat * 0.3 } else { hat };
    }
    normalised(left, right)
}

/// Scaled so the louder channel peaks at [`PEAK`].
fn normalised(mut left: Vec<f64>, mut right: Vec<f64>) -> (Vec<f64>, Vec<f64>) {
    let peak = left
        .iter()
        .chain(right.iter())
        .fold(0.0f64, |peak, x| peak.max(x.abs()));
    if peak > 0.0 {
        let gain = PEAK / peak;
        for x in left.iter_mut().chain(right.iter_mut()) {
            *x *= gain;
        }
    }
    (left, right)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_phrase_is_the_same_bytes_every_time_and_peaks_where_it_says() {
        for category in [Category::LowEnd, Category::Stereo] {
            let (a, b) = (of(category, 48_000.0), of(category, 48_000.0));
            assert_eq!(a, b, "{category:?} differs between two renders");
            assert_eq!(a.0.len(), 384_000);
            let peak =
                a.0.iter()
                    .chain(a.1.iter())
                    .fold(0.0f64, |p, x| p.max(x.abs()));
            assert!((peak - PEAK).abs() < 1e-12, "{category:?} peaks at {peak}");
        }
    }

    /// ⛔ TASK-673: the instrument phrase keeps to MIDI 28–96 and its four bars, every part
    /// there, loud and soft both, and its input is silence of its own length.
    #[test]
    fn the_instrument_phrase_spans_its_range_its_bars_and_its_velocities() {
        let notes = notes_of(Category::Instrument);
        assert!(notes.iter().all(|n| (28..=96).contains(&n.note)));
        assert_eq!(notes.iter().map(|n| n.note).min(), Some(28));
        assert_eq!(notes.iter().map(|n| n.note).max(), Some(96));
        assert!(notes
            .iter()
            .all(|n| n.start >= 0.0 && n.beats > 0.0 && (n.start + n.beats) * BEAT < SECONDS));
        let soft = notes.iter().any(|n| n.velocity < 0.35);
        let loud = notes.iter().any(|n| n.velocity > 0.9);
        assert!(soft && loud, "both ends of velocity");
        // Held chords: five notes at once.
        assert_eq!(
            notes
                .iter()
                .filter(|n| (n.start - 4.0).abs() < 1e-9)
                .count(),
            5
        );
        let (left, right) = of(Category::Instrument, 48_000.0);
        assert_eq!(left.len(), 432_000);
        assert!(left.iter().chain(&right).all(|x| *x == 0.0));
        assert!(notes_of(Category::Stereo).is_empty());
        // ⛔ A one-shot is measured at the same notes as the instrument it sits among.
        assert_eq!(notes_of(Category::Percussive), notes);
    }

    /// ⛔ The stereo phrase has a side to work on and the low-end phrase is mostly mid, or a
    /// widener's and a sub's presets would be measured on the wrong material.
    #[test]
    fn the_stereo_phrase_is_wide_and_the_low_end_phrase_is_centred() {
        let side_share = |(l, r): &(Vec<f64>, Vec<f64>)| {
            let (mut mid, mut side) = (0.0, 0.0);
            for (a, b) in l.iter().zip(r) {
                mid += (0.5 * (a + b)).powi(2);
                side += (0.5 * (a - b)).powi(2);
            }
            side / (mid + side)
        };
        let wide = side_share(&stereo(48_000.0));
        let centred = side_share(&low_end(48_000.0));
        assert!(
            wide > 0.05,
            "the stereo phrase's side is {wide:.3} of its power"
        );
        assert!(
            centred < 0.02,
            "the low-end phrase's side is {centred:.3} of its power"
        );
    }
}
