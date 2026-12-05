//! The synthetic test corpus (roadmap TASK-045, TASK-049): sung and rapped
//! phrases whose true pitch is known at every sample, for the detector, the
//! corrector and Auto Key to be held to.
//!
//! ⛔ **Synthesised here, from nothing recorded.** A glottal source — one band-
//! limited cycle of a falling-spectrum pulse, read at the sung pitch — through
//! three vowel formants, with breath noise, vibrato, scoops into notes, notes
//! sung sharp or flat, and consonant noise between words. The owner's own
//! recordings join it in `tests/corpus/tune/` (that folder's README says how);
//! nobody else's voice is ever used (the charter: test vocals are the owner's
//! own).
//!
//! Deterministic: the same phrase is the same samples on every machine.

use std::f32::consts::PI;

use crate::detect::{midi_to_hz, Detector};
use crate::modes::Mode;
use crate::scale::Scale;

/// A vowel's first three formants and their bandwidths, in Hz.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vowel {
    /// Each formant's centre and bandwidth, lowest first.
    pub formants: [(f32, f32); 3],
}

/// The open "ah" (textbook averages for an adult voice).
pub const AH: Vowel = Vowel {
    formants: [(730.0, 90.0), (1_090.0, 110.0), (2_440.0, 160.0)],
};
/// The close front "ee".
pub const EE: Vowel = Vowel {
    formants: [(270.0, 60.0), (2_290.0, 100.0), (3_010.0, 170.0)],
};
/// The close back "oo".
pub const OO: Vowel = Vowel {
    formants: [(300.0, 70.0), (870.0, 90.0), (2_240.0, 150.0)],
};
/// The open-mid front "eh".
pub const EH: Vowel = Vowel {
    formants: [(530.0, 80.0), (1_840.0, 110.0), (2_480.0, 160.0)],
};

/// One sung note.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Note {
    /// The note meant, as a MIDI number.
    pub midi: f32,
    /// How far off it is sung, in cents (+ sharp).
    pub off: f32,
    /// How long it is held, in seconds.
    pub seconds: f32,
    /// Unvoiced time after it (a consonant, a breath), in seconds.
    pub gap: f32,
}

/// A phrase and how it is sung.
#[derive(Debug, Clone, PartialEq)]
pub struct Phrase {
    /// The notes, in order.
    pub notes: Vec<Note>,
    /// The vowel every note is sung on.
    pub vowel: Vowel,
    /// Vibrato depth, in cents either side, from 150 ms into a note.
    pub vibrato: f32,
    /// How far under each note it starts, in cents, gliding up over 60 ms.
    pub scoop: f32,
    /// Peak level, linear.
    pub level: f32,
    /// Glide between notes rather than stepping (rap-like speech contours).
    pub slide: bool,
    /// The noise's seed, so a phrase renders the same every time.
    pub seed: u32,
}

/// A rendered phrase: the audio and the pitch sung at every sample (Hz; 0 in
/// the gaps).
#[derive(Debug, Clone)]
pub struct Sung {
    /// The rendered voice, mono.
    pub audio: Vec<f32>,
    /// The pitch sung at each sample (Hz; 0 in the gaps).
    pub hz: Vec<f32>,
    /// Each note's span in samples and its intended MIDI note.
    pub notes: Vec<(usize, usize, f32)>,
}

/// A small xorshift: deterministic noise with no dependency.
#[derive(Debug, Clone, Copy)]
pub struct Rng(u32);

impl Rng {
    /// A generator from `seed` (0 counts as 1).
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    /// Uniform in −1..1.
    pub fn uniform(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// `n` samples of a sine.
pub fn sine(hz: f32, sample_rate: f32, n: usize, amp: f32) -> Vec<f32> {
    (0..n)
        .map(|i| amp * (2.0 * PI * hz * i as f32 / sample_rate).sin())
        .collect()
}

/// `n` samples of white noise.
pub fn noise(n: usize, amp: f32, seed: u32) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    (0..n).map(|_| amp * rng.uniform()).collect()
}

/// One cycle of the glottal source: harmonics falling 12 dB an octave, in the
/// phase that makes a pulse, `len` samples long.
fn glottal_cycle(len: usize, harmonics: usize) -> Vec<f32> {
    let mut cycle: Vec<f32> = (0..len)
        .map(|i| {
            let t = i as f32 / len as f32;
            (1..=harmonics)
                .map(|h| (2.0 * PI * h as f32 * t).cos() / (h * h) as f32)
                .sum()
        })
        .collect();
    let peak = cycle.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    for v in &mut cycle {
        *v /= peak;
    }
    cycle
}

/// A two-pole resonator at `hz` with bandwidth `bw`, unity gain at its peak.
#[derive(Debug, Clone, Copy)]
struct Resonator {
    a1: f32,
    a2: f32,
    g: f32,
    y1: f32,
    y2: f32,
}

impl Resonator {
    fn new(hz: f32, bw: f32, sample_rate: f32) -> Self {
        let r = (-PI * bw / sample_rate).exp();
        let w = 2.0 * PI * hz / sample_rate;
        Self {
            a1: 2.0 * r * w.cos(),
            a2: -r * r,
            g: 1.0 - r,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn tick(&mut self, x: f32) -> f32 {
        let y = self.g * x + self.a1 * self.y1 + self.a2 * self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// Sing `phrase` at `sample_rate`.
pub fn sing(phrase: &Phrase, sample_rate: f32) -> Sung {
    const TABLE: usize = 4_096;
    let cycle = glottal_cycle(TABLE, 24);
    let mut rng = Rng::new(phrase.seed);
    let mut formants = phrase
        .vowel
        .formants
        .map(|(hz, bw)| Resonator::new(hz, bw, sample_rate));
    let mut fricative = Resonator::new(5_500.0, 2_500.0, sample_rate);
    let (mut audio, mut hz_out, mut spans) = (Vec::new(), Vec::new(), Vec::new());
    let mut phase = 0.0f32;
    let mut previous: Option<f32> = None;
    for (n, note) in phrase.notes.iter().enumerate() {
        let len = (note.seconds * sample_rate) as usize;
        let start = audio.len();
        let target = note.midi + note.off / 100.0;
        let from = if phrase.slide {
            previous.unwrap_or(target)
        } else {
            target - phrase.scoop / 100.0
        };
        let glide = if phrase.slide { 0.12 } else { 0.06 };
        for i in 0..len {
            let t = i as f32 / sample_rate;
            let mut midi = if t < glide {
                from + (target - from) * (t / glide)
            } else {
                target
            };
            if t > 0.15 {
                let depth = (phrase.vibrato / 100.0) * ((t - 0.15) / 0.2).min(1.0);
                midi += depth * (2.0 * PI * 5.5 * t + n as f32).sin();
            }
            let f0 = midi_to_hz(midi);
            phase = (phase + f0 / sample_rate).fract();
            let at = phase * TABLE as f32;
            let k = at as usize;
            let frac = at - k as f32;
            let source = cycle[k % TABLE] + (cycle[(k + 1) % TABLE] - cycle[k % TABLE]) * frac;
            let breath = 0.03 * rng.uniform();
            let x = source + breath;
            let voiced: f32 = formants.iter_mut().map(|r| r.tick(x)).sum();
            // a 20 ms rise and a 30 ms fall
            let env = (t / 0.02).min(1.0) * ((len - i) as f32 / sample_rate / 0.03).min(1.0);
            audio.push(env * voiced);
            hz_out.push(f0);
        }
        spans.push((start, audio.len(), note.midi));
        previous = Some(target);
        // the consonant or breath after it: filtered noise, unpitched
        let gap = (note.gap * sample_rate) as usize;
        for i in 0..gap {
            let t = i as f32 / gap.max(1) as f32;
            let env = (PI * t).sin();
            audio.push(0.05 * env * fricative.tick(rng.uniform()));
            hz_out.push(0.0);
        }
    }
    // the phrase's peak at its level
    let peak = audio.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    if peak > 0.0 {
        for v in &mut audio {
            *v *= phrase.level / peak;
        }
    }
    Sung {
        audio,
        hz: hz_out,
        notes: spans,
    }
}

/// Melodies as scale degrees (0 = tonic; 7 = the octave; −1 the leading tone
/// below), each with a length
/// in eighths — tonal lines of the kind a verse or a hook sings: they lean on
/// the tonic and the fifth and pass through every degree.
const TUNES: [&[(i32, u8)]; 6] = [
    &[
        (0, 2),
        (2, 1),
        (4, 1),
        (3, 2),
        (2, 1),
        (1, 1),
        (0, 2),
        (4, 2),
        (5, 1),
        (6, 1),
        (7, 4),
        (4, 2),
        (2, 2),
        (0, 4),
    ],
    &[
        (4, 2),
        (4, 1),
        (5, 1),
        (4, 2),
        (3, 2),
        (2, 2),
        (1, 1),
        (2, 1),
        (0, 4),
        (-1, 2),
        (0, 4),
        (2, 2),
        (4, 4),
    ],
    &[
        (0, 1),
        (1, 1),
        (2, 2),
        (0, 2),
        (4, 4),
        (3, 1),
        (2, 1),
        (1, 2),
        (6, 2),
        (5, 2),
        (4, 2),
        (2, 2),
        (0, 4),
    ],
    &[
        (7, 2),
        (6, 1),
        (5, 1),
        (4, 2),
        (2, 2),
        (3, 1),
        (4, 1),
        (2, 2),
        (1, 2),
        (0, 4),
        (4, 2),
        (3, 2),
        (1, 2),
        (0, 4),
    ],
    &[
        (2, 2),
        (2, 1),
        (3, 1),
        (4, 2),
        (4, 1),
        (3, 1),
        (2, 2),
        (1, 2),
        (0, 2),
        (1, 1),
        (2, 1),
        (6, 2),
        (0, 4),
        (4, 4),
    ],
    &[
        (0, 2),
        (4, 2),
        (2, 2),
        (4, 1),
        (5, 1),
        (6, 2),
        (5, 1),
        (4, 1),
        (3, 2),
        (1, 2),
        (2, 1),
        (1, 1),
        (0, 4),
    ],
];

/// A scale degree (0 = tonic; 7 the octave; negative below) in a key, as a
/// MIDI note from `tonic_midi`.
pub fn degree(tonic_midi: i32, minor: bool, degree: i32) -> i32 {
    let steps = Scale::of(minor).steps();
    let octave = degree.div_euclid(7);
    tonic_midi + 12 * octave + steps[degree.rem_euclid(7) as usize]
}

/// Tune `tune` (an index into the corpus's melodies) sung in a key: the tonic
/// as a pitch class (0 = C), major or minor, from `low` (the MIDI note the
/// singer's range starts at), at `tempo` eighths per second.
pub fn melody(tune: usize, tonic: i32, minor: bool, low: i32, eighth: f32, seed: u32) -> Vec<Note> {
    let tonic_midi = low + (tonic - low).rem_euclid(12);
    let mut rng = Rng::new(seed);
    TUNES[tune % TUNES.len()]
        .iter()
        .map(|&(d, eighths)| Note {
            midi: degree(tonic_midi, minor, d) as f32,
            off: 25.0 * rng.uniform(),
            seconds: eighth * f32::from(eighths) * 0.85,
            gap: eighth * f32::from(eighths) * 0.15,
        })
        .collect()
}

/// One note held: `midi` sung `off` cents from it for `seconds`, straight,
/// on `vowel` — the phrase most tests sing.
pub fn held(midi: f32, off: f32, seconds: f32, vowel: Vowel, seed: u32) -> Phrase {
    Phrase {
        notes: vec![Note {
            midi,
            off,
            seconds,
            gap: 0.0,
        }],
        vowel,
        vibrato: 0.0,
        scoop: 0.0,
        level: 0.3,
        slide: false,
        seed,
    }
}

/// Every voiced reading of `x` at `sample_rate`, as MIDI note numbers — how a
/// test reads back the pitch it hears.
pub fn pitches(x: &[f32], sample_rate: f32) -> Vec<f32> {
    let mut d = Detector::new(sample_rate, Mode::Mix.hop(sample_rate));
    x.iter()
        .filter_map(|&v| d.push(v))
        .filter_map(|f| f.voiced_midi(sample_rate))
        .collect()
}

/// The corpus's twenty phrases: men's and women's ranges, four vowels, sung
/// straight, with vibrato and scoops, sharp and flat, and two rapped (speech
/// contours sliding between pitches).
pub fn phrases() -> Vec<Phrase> {
    let vowels = [AH, EE, OO, EH];
    (0..20)
        .map(|i| {
            let rapped = i >= 18;
            let low = if i % 2 == 0 { 45 } else { 57 }; // A2 or A3
            let tonic = (i * 5) as i32 % 12;
            let minor = i % 3 == 0;
            let mut notes = melody(
                i,
                tonic,
                minor,
                low,
                0.22 + 0.02 * (i % 4) as f32,
                11 + i as u32,
            );
            if rapped {
                for (k, n) in notes.iter_mut().enumerate() {
                    n.midi = (low + 7) as f32 - (k % 5) as f32 * 0.8;
                    n.seconds *= 0.6;
                }
            }
            Phrase {
                notes,
                vowel: vowels[i % 4],
                vibrato: if rapped {
                    0.0
                } else {
                    [0.0, 20.0, 35.0, 50.0][i % 4]
                },
                scoop: if rapped {
                    0.0
                } else {
                    [0.0, 60.0, 120.0][i % 3]
                },
                level: [0.5, 0.25, 0.1, 0.35][i % 4],
                slide: rapped,
                seed: 101 + i as u32,
            }
        })
        .collect()
}

/// A phrase for Auto Key: a melody in `tonic`/`minor`, looped to at least
/// `seconds`, sung with a little vibrato.
pub fn in_key(tonic: i32, minor: bool, seconds: f32, seed: u32) -> Phrase {
    let mut notes = Vec::new();
    let mut total = 0.0;
    let mut tune = seed as usize;
    let low = if seed.is_multiple_of(2) { 48 } else { 57 };
    while total < seconds {
        for n in melody(tune, tonic, minor, low, 0.2, seed + tune as u32) {
            total += n.seconds + n.gap;
            notes.push(n);
        }
        tune += 1;
    }
    Phrase {
        notes,
        vowel: [AH, EE, OO, EH][seed as usize % 4],
        vibrato: 25.0,
        scoop: 40.0,
        level: 0.3,
        slide: false,
        seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phrase_is_the_same_every_time_and_its_pitch_is_known() {
        let p = &phrases()[3];
        let (a, b) = (sing(p, 48_000.0), sing(p, 48_000.0));
        assert_eq!(a.audio, b.audio);
        assert_eq!(a.audio.len(), a.hz.len());
        assert!(a.hz.contains(&0.0), "it has gaps");
        let peak = a.audio.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!((peak - p.level).abs() < 1e-6, "{peak}");
    }

    #[test]
    fn a_degree_is_its_note() {
        assert_eq!(degree(60, false, 0), 60);
        assert_eq!(degree(60, false, 4), 67);
        assert_eq!(degree(60, true, 2), 63);
        assert_eq!(degree(60, false, 7), 72);
        assert_eq!(degree(60, false, -1), 59);
    }
}
