//! ⛔ **The test phrases a factory preset is rendered through** — made here, in code, the same
//! bytes every time (THE FLAGSHIP STANDARD rule 5: no outside sample, even in a test).
//!
//! Each is four bars at 120 BPM (eight seconds), stereo, peaking at −6 dBFS so a preset has the
//! headroom a mix gives it — but the master phrase, which is a finished mix at −1 dBFS, because a
//! limiter is given one. ⚠ Not music to be judged, a fixture to be measured: every part is there
//! because some device in the category acts on it.

use std::f64::consts::{PI, TAU};

use super::Category;

/// The phrase's length, in seconds.
pub const SECONDS: f64 = 8.0;
/// One beat at 120 BPM, in seconds.
const BEAT: f64 = 0.5;
/// What the louder of the two channels peaks at.
const PEAK: f64 = 0.5;
/// What the master phrase's louder channel peaks at: −1 dBFS.
const MASTER_PEAK: f64 = 0.891;

/// ⛔ **The category's phrase at `rate`**, left and right.
#[must_use]
pub fn of(category: Category, rate: f64) -> (Vec<f64>, Vec<f64>) {
    match category {
        Category::LowEnd => low_end(rate),
        Category::Stereo => stereo(rate),
        Category::Mix => mix(rate),
        Category::Master => master(rate),
        Category::Vocal => vocal(rate),
        Category::Drums => drums(rate),
        Category::Bass => bass(rate),
        Category::Guitar => guitar(rate),
        Category::Keys => keys(rate),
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

// ── The voice, the kit and the mix (Phase M12's libraries, TASK-634) ─────────────────────────

/// A state-variable filter in the trapezoidal form, its coefficients worked out every sample so
/// a formant can glide. ⚠ Its state is flushed to zero under 1e-25, so a filter left ringing into
/// silence never hands a device a subnormal number the gate would blame on the preset.
#[derive(Clone, Copy, Default)]
struct Svf {
    ic1: f64,
    ic2: f64,
}

/// One sample through an [`Svf`]: its low-pass, its band-pass (unity at the centre) and its
/// high-pass.
struct Taps {
    low: f64,
    band: f64,
    high: f64,
}

impl Svf {
    fn run(&mut self, x: f64, hz: f64, q: f64, rate: f64) -> Taps {
        let g = (PI * hz.min(0.45 * rate) / rate).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / g.mul_add(g + k, 1.0);
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1.mul_add(self.ic1, a2 * v3);
        let v2 = a3.mul_add(v3, a2.mul_add(self.ic1, self.ic2));
        self.ic1 = 2.0f64.mul_add(v1, -self.ic1);
        self.ic2 = 2.0f64.mul_add(v2, -self.ic2);
        for state in [&mut self.ic1, &mut self.ic2] {
            if state.abs() < 1e-25 {
                *state = 0.0;
            }
        }
        Taps {
            low: v2,
            band: k * v1,
            high: k.mul_add(-v1, x) - v2,
        }
    }
}

/// A MIDI note's frequency.
fn midi_hz(note: f64) -> f64 {
    440.0 * 2f64.powf((note - 69.0) / 12.0)
}

/// A level in decibels, as a gain.
fn gain_of(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// A saw that does not alias much: the naive ramp with its step smoothed (the polynomial
/// band-limited step), at `phase` 0 … 1 moving `step` a frame.
fn saw(phase: f64, step: f64) -> f64 {
    let ramp = phase.mul_add(2.0, -1.0);
    let smooth = if phase < step {
        let x = phase / step;
        x + x - x * x - 1.0
    } else if phase > 1.0 - step {
        let x = (phase - 1.0) / step;
        x.mul_add(x, x + x) + 1.0
    } else {
        0.0
    };
    ramp - smooth
}

/// Left and right gains for a pan of −1 (left) … 1 (right), the centre at unity on both.
fn pan_gains(pan: f64) -> (f64, f64) {
    let angle = (pan + 1.0) * PI / 4.0;
    (angle.cos() * 2f64.sqrt(), angle.sin() * 2f64.sqrt())
}

/// A consonant at a syllable's edge.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Consonant {
    /// None.
    No,
    /// A hissed "s", its energy near 7 kHz.
    S,
    /// A hushed "sh", its energy near 3.8 kHz.
    Sh,
    /// A "t": a short closure, then a bright burst.
    T,
    /// A "k": a closure, then a darker burst.
    K,
}

impl Consonant {
    /// How long it takes, in seconds.
    const fn seconds(self) -> f64 {
        match self {
            Self::No => 0.0,
            Self::S => 0.11,
            Self::Sh => 0.13,
            Self::T => 0.035,
            Self::K => 0.045,
        }
    }
}

/// The vowels the line is sung on.
#[derive(Clone, Copy)]
enum Vowel {
    Ah,
    Eh,
    Ee,
    Oh,
    Oo,
}

impl Vowel {
    /// Its first four formants: hertz, bandwidth in hertz, and gain.
    const fn formants(self) -> [(f64, f64, f64); 4] {
        match self {
            Self::Ah => [
                (750.0, 90.0, 1.0),
                (1_200.0, 110.0, 0.55),
                (2_600.0, 160.0, 0.3),
                (3_400.0, 200.0, 0.18),
            ],
            Self::Eh => [
                (550.0, 80.0, 1.0),
                (1_800.0, 110.0, 0.6),
                (2_550.0, 160.0, 0.35),
                (3_500.0, 200.0, 0.2),
            ],
            Self::Ee => [
                (300.0, 70.0, 1.0),
                (2_300.0, 120.0, 0.55),
                (3_000.0, 170.0, 0.4),
                (3_700.0, 220.0, 0.22),
            ],
            Self::Oh => [
                (500.0, 80.0, 1.0),
                (900.0, 100.0, 0.6),
                (2_500.0, 150.0, 0.22),
                (3_300.0, 200.0, 0.12),
            ],
            Self::Oo => [
                (330.0, 70.0, 1.0),
                (850.0, 100.0, 0.45),
                (2_400.0, 150.0, 0.15),
                (3_300.0, 200.0, 0.08),
            ],
        }
    }
}

/// One sung syllable.
#[derive(Clone, Copy)]
struct Syllable {
    /// Where it starts, in beats.
    start: f64,
    /// How long it lasts, in beats.
    beats: f64,
    /// Its note (MIDI).
    note: f64,
    /// Its vowel.
    vowel: Vowel,
    /// How much louder or softer than the line it is sung, in dB.
    accent: f64,
    /// Its first consonant.
    onset: Consonant,
    /// Its last.
    coda: Consonant,
}

/// A [`Syllable`], written short.
const fn syllable(
    (start, beats, note): (f64, f64, f64),
    vowel: Vowel,
    accent: f64,
    onset: Consonant,
    coda: Consonant,
) -> Syllable {
    Syllable {
        start,
        beats,
        note,
        vowel,
        accent,
        onset,
        coda,
    }
}

/// ⛔ **The sung line**: two phrases of two bars, the second higher and louder (the belt a
/// vocal compressor and a resonance tamer are for), nine sibilants hard against their vowels
/// (what a de-esser is for), and a quiet, low ending.
const LINE: [Syllable; 14] = {
    use Consonant::{No, Sh, K, S, T};
    use Vowel::{Ah, Ee, Eh, Oh, Oo};
    [
        syllable((0.5, 1.0, 57.0), Ah, 0.0, S, No),
        syllable((1.5, 0.5, 59.0), Ee, -4.0, T, No),
        syllable((2.0, 1.0, 60.0), Oh, -2.0, No, No),
        syllable((3.0, 1.0, 64.0), Ah, 2.0, Sh, No),
        syllable((4.0, 1.5, 62.0), Eh, 0.0, K, S),
        syllable((5.5, 0.5, 60.0), Oo, -5.0, S, No),
        syllable((6.0, 1.5, 57.0), Ee, -1.0, No, S),
        syllable((8.0, 1.0, 64.0), Ah, 3.0, S, No),
        syllable((9.0, 1.0, 67.0), Ee, 5.0, T, No),
        syllable((10.0, 1.0, 69.0), Ah, 6.0, No, S),
        syllable((11.0, 0.5, 67.0), Oh, 1.0, Sh, No),
        syllable((11.5, 0.5, 64.0), Eh, -3.0, S, No),
        syllable((12.0, 2.0, 62.0), Oo, 0.0, K, No),
        syllable((14.0, 1.5, 57.0), Ah, -6.0, No, S),
    ]
};

/// The breaths, (start, length) in seconds: before each phrase.
const BREATHS: [(f64, f64); 2] = [(0.02, 0.2), (3.77, 0.2)];

/// The filters one voice keeps from frame to frame.
#[derive(Default)]
struct VoiceState {
    formants: [Svf; 4],
    ring: Svf,
    hiss: [Svf; 2],
    burst: Svf,
    breath: Svf,
}

/// ⛔ **The sung line**, mono: a glottal pulse (a band-limited saw) through four formant
/// resonators that glide from vowel to vowel, a narrow ring near 3.1 kHz that grows harsher as
/// the voice gets louder, vibrato that grows on held notes, breath, and the consonants — each
/// "s" and "sh" hard against a vowel on either side, as a sung one is.
fn voice(rate: f64, noise: &mut Noise) -> Vec<f64> {
    let n = frames(rate);
    let mut out = vec![0.0; n];
    let mut state = VoiceState::default();
    let mut phase = 0.0;
    let mut hz = midi_hz(LINE[0].note);
    let mut shape = LINE[0].vowel.formants();
    let glide = 1.0 - crate::filter::time_coefficient(0.025, rate);
    let morph = 1.0 - crate::filter::time_coefficient(0.03, rate);
    for (i, sample) in out.iter_mut().enumerate() {
        let t = at(i, rate);
        let mut voiced = 0.0;
        let mut vibrato = 0.0;
        let mut consonant = (Consonant::No, 0.0, 0.0);
        if let Some(s) = LINE
            .iter()
            .find(|s| t >= s.start * BEAT && t < (s.start + s.beats) * BEAT)
        {
            let begin = s.start * BEAT;
            let end = (s.start + s.beats) * BEAT;
            let vowel_from = begin + s.onset.seconds();
            let vowel_to = end - s.coda.seconds() - 0.015;
            hz += (midi_hz(s.note) - hz) * glide;
            for (now, target) in shape.iter_mut().zip(s.vowel.formants()) {
                now.0 += (target.0 - now.0) * morph;
                now.1 += (target.1 - now.1) * morph;
                now.2 += (target.2 - now.2) * morph;
            }
            if t >= vowel_from && t < vowel_to {
                let rise = ((t - vowel_from) / 0.025).min(1.0);
                let fall = ((vowel_to - t) / 0.04).min(1.0);
                voiced = gain_of(s.accent) * rise * fall;
                vibrato = 0.3 * ((t - vowel_from - 0.2) / 0.3).clamp(0.0, 1.0);
            }
            if t < vowel_from {
                consonant = (s.onset, t - begin, s.onset.seconds());
            } else if t >= end - s.coda.seconds() {
                consonant = (s.coda, t - (end - s.coda.seconds()), s.coda.seconds());
            }
        }
        let pitch = hz * 2f64.powf(vibrato * (TAU * 5.6 * t).sin() / 12.0);
        let step = pitch / rate;
        phase = (phase + step) % 1.0;
        let source = voiced * 0.03f64.mul_add(noise.next(), saw(phase, step));
        let mut sung = 0.0;
        for (filter, (centre, width, gain)) in state.formants.iter_mut().zip(shape) {
            sung += gain * filter.run(source, centre, centre / width, rate).band;
        }
        sung += 0.3 * voiced * state.ring.run(source, 3_150.0, 45.0, rate).band;
        *sample = sung
            + consonant_at(&mut state, consonant, noise.next(), rate)
            + breath_at(&mut state, t, noise.next(), rate);
    }
    out
}

/// A consonant's sample, `since` seconds into one `length` long.
fn consonant_at(
    state: &mut VoiceState,
    (kind, since, length): (Consonant, f64, f64),
    white: f64,
    rate: f64,
) -> f64 {
    let edges = |rise: f64, fall: f64| (since / rise).min(1.0) * ((length - since) / fall).min(1.0);
    match kind {
        Consonant::No => 0.0,
        Consonant::S | Consonant::Sh => {
            let (corner, centre, q, level) = if kind == Consonant::S {
                (4_500.0, 7_200.0, 2.0, 0.8)
            } else {
                (2_200.0, 3_800.0, 1.6, 0.6)
            };
            let high = state.hiss[0].run(white, corner, 0.7, rate).high;
            let band = state.hiss[1].run(high, centre, q, rate).band;
            level * edges(0.015, 0.025) * 0.65f64.mul_add(band, 0.35 * high)
        }
        Consonant::T | Consonant::K => {
            let (closure, centre, q, decay) = if kind == Consonant::T {
                (0.012, 3_500.0, 0.8, 0.006)
            } else {
                (0.015, 1_900.0, 1.2, 0.01)
            };
            let band = state.burst.run(white, centre, q, rate).band;
            if since < closure {
                0.0
            } else {
                0.7 * band * (-(since - closure) / decay).exp()
            }
        }
    }
}

/// The breath's sample at `t`, or nothing between breaths.
fn breath_at(state: &mut VoiceState, t: f64, white: f64, rate: f64) -> f64 {
    let band = state.breath.run(white, 1_600.0, 0.6, rate).band;
    BREATHS
        .iter()
        .find(|(start, length)| t >= *start && t < start + length)
        .map_or(0.0, |(start, length)| {
            0.06 * band * (PI * (t - start) / length).sin().powi(2)
        })
}

/// The voice in a small room: two early reflections a side, so the side carries a little of it,
/// and the room's own hiss under it, independent on each side.
fn in_a_room(dry: &[f64], rate: f64, noise: &mut Noise, floor: f64) -> (Vec<f64>, Vec<f64>) {
    let delay = |ms: f64| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (ms / 1_000.0 * rate).round() as usize;
        frames
    };
    let taps = [
        [(delay(11.0), 0.1), (delay(23.0), 0.06)],
        [(delay(15.0), 0.1), (delay(29.0), 0.06)],
    ];
    let side = |taps: &[(usize, f64); 2], noise: &mut Noise| -> Vec<f64> {
        (0..dry.len())
            .map(|i| {
                let echoes: f64 = taps
                    .iter()
                    .filter(|(d, _)| i >= *d)
                    .map(|(d, g)| g * dry[i - d])
                    .sum();
                dry[i] + echoes + floor * noise.next()
            })
            .collect()
    };
    let left = side(&taps[0], noise);
    let right = side(&taps[1], noise);
    (left, right)
}

/// ⛔ **The vocal phrase**: the sung line alone, in a small room with its hiss 70 dB down.
#[must_use]
pub fn vocal(rate: f64) -> (Vec<f64>, Vec<f64>) {
    let mut noise = Noise(0x2545_F491_4F6C_DD1D);
    let dry = voice(rate, &mut noise);
    let (left, right) = in_a_room(&dry, rate, &mut noise, 0.000_4);
    normalised(left, right)
}

/// What a drum hit is.
#[derive(Clone, Copy)]
enum Drum {
    Kick,
    Snare,
    ClosedHat,
    OpenHat,
    /// A tom at its settled pitch, hertz.
    Tom(f64),
    Crash,
}

impl Drum {
    /// How long it sounds, in seconds.
    const fn seconds(self) -> f64 {
        match self {
            Self::Kick => 0.6,
            Self::Snare => 0.9,
            Self::ClosedHat => 0.15,
            Self::OpenHat => 1.0,
            Self::Tom(_) => 1.6,
            Self::Crash => 2.5,
        }
    }
}

/// ⛔ **One drum hit added in**: `drum` at `beat`, `velocity` 0 … 1, panned `pan`.
fn hit(
    (left, right): (&mut [f64], &mut [f64]),
    rate: f64,
    beat: f64,
    drum: Drum,
    velocity: f64,
    pan: f64,
    noise: &mut Noise,
) {
    let start = beat * BEAT;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let first = (start * rate).round() as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = (drum.seconds() * rate).round() as usize;
    let (to_left, to_right) = pan_gains(pan);
    let mut filters = [Svf::default(); 2];
    for i in first..(first + count).min(left.len()) {
        let t = at(i, rate);
        let since = t - start;
        let white = noise.next();
        let x = match drum {
            Drum::Kick => kick(t, start, noise),
            Drum::Snare => {
                let body = 0.3f64.mul_add(
                    (TAU * 330.0 * since).sin(),
                    0.6 * (TAU * 185.0 * since).sin(),
                ) * (-since / 0.07).exp();
                let wires = filters[0].run(white, 2_800.0, 0.8, rate).band * (-since / 0.11).exp();
                let ring = 0.08 * (TAU * 226.0 * since).sin() * (-since / 0.35).exp();
                body + 0.9 * wires + ring
            }
            Drum::ClosedHat => {
                0.35 * filters[0].run(white, 7_000.0, 0.7, rate).high * (-since / 0.025).exp()
            }
            Drum::OpenHat => {
                0.3 * filters[0].run(white, 6_500.0, 0.7, rate).high * (-since / 0.28).exp()
            }
            Drum::Tom(hz) => {
                // ⚠ The pitch falls from 1.25× to its own: the phase is the frequency's integral.
                let tau = 0.06;
                let phase = hz.mul_add(since, 0.25 * hz * tau * (1.0 - (-since / tau).exp()));
                let body = (TAU * phase).sin() * (-since / 0.45).exp();
                let stick = 0.2 * white * (-since / 0.004).exp();
                0.8 * (body + stick)
            }
            Drum::Crash => {
                let high = filters[0].run(white, 3_500.0, 0.7, rate).high;
                let shimmer = filters[1].run(high, 5_500.0, 0.5, rate).band;
                0.35 * shimmer * (since / 0.002).min(1.0) * (-since / 0.6).exp()
            }
        };
        left[i] += velocity * to_left * x;
        right[i] += velocity * to_right * x;
    }
}

/// The room's own noise, a little darker than white, independent on each side.
fn room_tone(left: &mut [f64], right: &mut [f64], rate: f64, level: f64, noise: &mut Noise) {
    let pole = (-TAU * 2_500.0 / rate).exp();
    let mut dark = [0.0f64; 2];
    for (l, r) in left.iter_mut().zip(right.iter_mut()) {
        for (side, sample) in [l, r].into_iter().enumerate() {
            let white = noise.next();
            dark[side] = pole.mul_add(dark[side] - white, white);
            *sample += level * dark[side];
        }
    }
}

/// ⛔ **The drum phrase**: a kit in a room — kick and snare with the snare's ghost notes 18 dB
/// down, closed hats in eighths with an open hat at two bar ends, a crash at bars 1 and 3, a
/// tom fill over bar 4 with the toms' long tails, and the room's own noise about 50 dB under the
/// hits. Everything a gate opens for, closes on and leaves, and the attacks a transient shaper
/// moves.
#[must_use]
pub fn drums(rate: f64) -> (Vec<f64>, Vec<f64>) {
    let n = frames(rate);
    let mut noise = Noise(0xA076_1D64_78BD_642F);
    let (mut left, mut right) = (vec![0.0; n], vec![0.0; n]);
    let mut add = |beat: f64, drum: Drum, velocity: f64, pan: f64, noise: &mut Noise| {
        hit(
            (&mut left[..], &mut right[..]),
            rate,
            beat,
            drum,
            velocity,
            pan,
            noise,
        );
    };
    for bar in 0..4u8 {
        let base = f64::from(bar) * 4.0;
        let fill = bar == 3;
        for kick in [0.0, 2.5] {
            add(base + kick, Drum::Kick, 1.0, 0.0, &mut noise);
        }
        if bar == 1 {
            add(base + 1.75, Drum::Kick, 0.8, 0.0, &mut noise);
        }
        if fill {
            add(base + 1.5, Drum::Kick, 0.85, 0.0, &mut noise);
        }
        add(base + 1.0, Drum::Snare, 1.0, 0.05, &mut noise);
        if !fill {
            add(base + 3.0, Drum::Snare, 1.0, 0.05, &mut noise);
            add(base + 1.75, Drum::Snare, 0.12, 0.05, &mut noise);
            add(base + 3.25, Drum::Snare, 0.12, 0.05, &mut noise);
        }
        let hats = if fill { 4 } else { 8 };
        for eighth in 0..hats {
            let at = base + 0.5 * f64::from(eighth);
            if eighth == 7 && bar % 2 == 0 {
                add(at, Drum::OpenHat, 0.8, 0.35, &mut noise);
            } else {
                let accent = if eighth % 2 == 0 { 1.0 } else { 0.6 };
                add(at, Drum::ClosedHat, accent, 0.35, &mut noise);
            }
        }
        if bar % 2 == 0 {
            add(base, Drum::Crash, 0.9, -0.4, &mut noise);
        }
    }
    for (beat, hz, velocity, pan) in [
        (14.0, 200.0, 1.0, -0.3),
        (14.5, 200.0, 0.8, -0.3),
        (15.0, 140.0, 1.0, 0.0),
        (15.25, 140.0, 0.7, 0.0),
        (15.5, 95.0, 1.0, 0.3),
        (15.75, 95.0, 0.9, 0.3),
    ] {
        add(beat, Drum::Tom(hz), velocity, pan, &mut noise);
    }
    room_tone(&mut left, &mut right, rate, 0.002_5, &mut noise);
    normalised(left, right)
}

/// The chords, bar by bar (A minor, F, C, G), and the bass's root under each.
const CHORDS: [([f64; 3], f64); 4] = [
    ([220.0, 261.63, 329.63], 55.0),
    ([174.61, 220.0, 261.63], 43.65),
    ([196.0, 261.63, 329.63], 65.41),
    ([196.0, 246.94, 293.66], 49.0),
];

/// ⛔ **The mix, before it is scaled**: a pop beat (kick, snare, eighth hats, a crash), a
/// syncopated saw bass, a detuned pad on the chords, and the sung line on top, in its room.
fn mix_parts(rate: f64) -> (Vec<f64>, Vec<f64>) {
    let n = frames(rate);
    let mut noise = Noise(0x6A09_E667_F3BC_C909);
    let sung = voice(rate, &mut noise);
    let (sung_left, sung_right) = in_a_room(&sung, rate, &mut noise, 0.0);
    let (mut left, mut right) = (vec![0.0; n], vec![0.0; n]);
    for bar in 0..4u8 {
        let base = f64::from(bar) * 4.0;
        let mut add = |beat: f64, drum: Drum, velocity: f64, pan: f64| {
            hit(
                (&mut left[..], &mut right[..]),
                rate,
                base + beat,
                drum,
                velocity,
                pan,
                &mut noise,
            );
        };
        for kick in [0.0, 2.0, 2.5] {
            add(kick, Drum::Kick, 0.9, 0.0);
        }
        add(1.0, Drum::Snare, 0.7, 0.0);
        add(3.0, Drum::Snare, 0.7, 0.0);
        for eighth in 0..8u8 {
            let accent = if eighth % 2 == 0 { 0.5 } else { 0.3 };
            add(0.5 * f64::from(eighth), Drum::ClosedHat, accent, 0.3);
        }
        if bar == 0 || bar == 2 {
            add(0.0, Drum::Crash, 0.5, -0.4);
        }
    }
    // The bass and the pad, sample by sample.
    let mut bass_phase = 0.0;
    let mut bass_filter = Svf::default();
    let mut pad_phase = [[0.0f64; 2]; 3];
    let mut pad_low = [0.0f64; 2];
    let pad_pole = (-TAU * 2_000.0 / rate).exp();
    for i in 0..n {
        let t = at(i, rate);
        let beat = t / BEAT;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let bar = ((beat / 4.0).floor() as usize).min(3);
        let (chord, root) = CHORDS[bar];
        let in_bar = beat - 4.0 * (beat / 4.0).floor();
        let note = [0.0, 0.75, 1.5, 2.0, 2.75, 3.5]
            .into_iter()
            .rev()
            .find(|start| in_bar >= *start);
        let mut bass = 0.0;
        if let Some(start) = note {
            let since = (in_bar - start) * BEAT;
            let length = 0.45 * BEAT;
            let hz = if (start - 3.5).abs() < 1e-9 {
                2.0 * root
            } else {
                root
            };
            let step = hz / rate;
            bass_phase = (bass_phase + step) % 1.0;
            let envelope = (since / 0.005).min(1.0) * ((length - since) / 0.03).clamp(0.0, 1.0);
            let tone = 0.6f64.mul_add((TAU * bass_phase).sin(), saw(bass_phase, step));
            bass = 0.35 * envelope * bass_filter.run(tone, 700.0, 0.9, rate).low;
        }
        let mut pad = [0.0; 2];
        for (phases, hz) in pad_phase.iter_mut().zip(chord) {
            for ((phase, cents), sum) in phases.iter_mut().zip([-8.0, 8.0]).zip(&mut pad) {
                let step = hz * 2f64.powf(cents / 1_200.0) / rate;
                *phase = (*phase + step) % 1.0;
                *sum += 0.05 * saw(*phase, step);
            }
        }
        for side in 0..2 {
            pad_low[side] = pad_pole.mul_add(pad_low[side] - pad[side], pad[side]);
        }
        left[i] += bass + pad_low[0] + 0.55 * sung_left[i];
        right[i] += bass + pad_low[1] + 0.55 * sung_right[i];
    }
    (left, right)
}

/// ⛔ **The mix phrase**: [`mix_parts`] at −6 dBFS, the level a track or a bus is given.
#[must_use]
pub fn mix(rate: f64) -> (Vec<f64>, Vec<f64>) {
    let (left, right) = mix_parts(rate);
    normalised(left, right)
}

/// ⛔ **The master phrase**: the same mix finished hot, at −1 dBFS, the level a limiter is given.
#[must_use]
pub fn master(rate: f64) -> (Vec<f64>, Vec<f64>) {
    let (left, right) = mix_parts(rate);
    scaled(left, right, MASTER_PEAK)
}

// ── The bass, the guitar and the keys (Wavelyne Channel Strip's sources, TASK-634) ───────────

/// The longest period a [`Plucked`] string holds, in frames: 11.7 Hz at 48 kHz — the length of
/// its ring buffer. ⚠ Not called a loop: `scripts/one-clock.test.mjs` reads `% …loop…` as a
/// clock that goes round by itself, and this is a delay line, never a time.
const RING: usize = 4_096;

/// ⛔ **A plucked string** (a delay-loop string): a loop one period long, filled with the pick's burst
/// and run round, each trip averaged with its neighbour so the highs die before the lows, and
/// damped to the string's ring. ⚠ Plucking again replaces what the loop held, as a pick stops
/// what the string was doing; muting it shortens its ring from that frame. Its state is flushed
/// to zero under 1e-25, so a string left to die never hands a device a subnormal number.
struct Plucked {
    line: Vec<f64>,
    at: usize,
    /// The loop's length less the averager's half frame, frames.
    delay: f64,
    /// What a trip round keeps.
    loss: f64,
    /// The note's frequency, for a mute's loss.
    hz: f64,
}

impl Plucked {
    fn new() -> Self {
        Self {
            line: vec![0.0; RING],
            at: 0,
            delay: 100.0,
            loss: 0.0,
            hz: 100.0,
        }
    }

    /// A trip's loss for a ring of `t60` seconds at `hz`: 60 dB down over `hz·t60` trips.
    fn loss_for(hz: f64, t60: f64) -> f64 {
        10f64.powf(-3.0 / (hz * t60))
    }

    /// ⛔ **The string plucked**: at `hz`, as hard as `velocity`, ringing `t60` seconds, its
    /// burst darkened above `bright` hertz (a finger, a pick, a palm). The burst's mean is taken
    /// out, so the loop carries no offset.
    fn pluck(
        &mut self,
        hz: f64,
        velocity: f64,
        t60: f64,
        bright: f64,
        rate: f64,
        noise: &mut Noise,
    ) {
        let period = rate / hz;
        self.delay = period - 0.5;
        self.loss = Self::loss_for(hz, t60);
        self.hz = hz;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let length = (period.ceil() as usize + 2).min(RING - 2);
        let pole = (-TAU * bright / rate).exp();
        let mut low = 0.0;
        let mut burst = Vec::with_capacity(length);
        for _ in 0..length {
            let white = noise.next();
            low = pole.mul_add(low - white, white);
            burst.push(low);
        }
        #[allow(clippy::cast_precision_loss)]
        let mean = burst.iter().sum::<f64>() / length as f64;
        let loudest = burst
            .iter()
            .fold(0.0f64, |m, x| m.max((x - mean).abs()))
            .max(1e-9);
        for (k, x) in burst.iter().enumerate() {
            let slot = (self.at + RING - length + k) % RING;
            self.line[slot] = velocity * (x - mean) / loudest;
        }
    }

    /// Its ring cut to `t60` seconds from now (a palm, a lifted finger).
    fn mute(&mut self, t60: f64) {
        self.loss = self.loss.min(Self::loss_for(self.hz, t60));
    }

    /// The next frame.
    fn next(&mut self) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let read = self.at as f64 + RING as f64 - self.delay;
        let base = read.floor();
        let fraction = read - base;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let base = base as usize;
        let tap = |offset: usize| self.line[(base + RING - offset) % RING];
        let (older, old, now) = (tap(1), tap(0), self.line[(base + 1) % RING]);
        let ahead = fraction.mul_add(now - old, old);
        let behind = fraction.mul_add(old - older, older);
        let mut y = self.loss * 0.5 * (ahead + behind);
        if y.abs() < 1e-25 {
            y = 0.0;
        }
        self.line[self.at] = y;
        self.at = (self.at + 1) % RING;
        y
    }
}

/// The frame a time in beats falls on.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn frame_of(beats: f64, rate: f64) -> usize {
    (beats * BEAT * rate).round() as usize
}

/// ⛔ **The bass phrase**: a fingered bass guitar, direct — the chords' roots (A, F, C, G) with
/// their octaves and fifths, pickups and dead ghost notes between, played from 0.35 to 1.0 of
/// full (the evenness a bass's compressor is for), each note stopped by the next or a lifted
/// finger. Centred, as a bass is.
#[must_use]
pub fn bass(rate: f64) -> (Vec<f64>, Vec<f64>) {
    let n = frames(rate);
    let mut noise = Noise(0xBF58_476D_1CE4_E5B9);
    // Each bar: (beat, semitones over the root, velocity, length in beats); a length of 0 is a
    // dead note (a ghost).
    let pattern: [(f64, f64, f64, f64); 9] = [
        (0.0, 0.0, 1.0, 0.7),
        (0.75, 0.0, 0.55, 0.2),
        (1.0, 12.0, 0.7, 0.35),
        (1.25, 0.0, 0.35, 0.0),
        (1.5, 0.0, 0.85, 0.45),
        (2.0, 7.0, 0.75, 0.45),
        (2.5, 0.0, 0.9, 0.8),
        (3.25, 0.0, 0.35, 0.0),
        (3.5, 10.0, 0.6, 0.4),
    ];
    let roots = [33.0, 29.0, 36.0, 31.0];
    // (start frame, end frame, hz, velocity, dead)
    let mut notes = Vec::new();
    for (bar, root) in roots.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let base = 4.0 * bar as f64;
        for (beat, interval, velocity, length) in pattern {
            notes.push((
                frame_of(base + beat, rate),
                frame_of(base + beat + length.max(0.1), rate),
                midi_hz(root + interval),
                velocity,
                length == 0.0,
            ));
        }
    }
    let mut string = Plucked::new();
    let mut tone = Svf::default();
    let mut out = vec![0.0; n];
    let mut next = 0;
    for (i, sample) in out.iter_mut().enumerate() {
        while next < notes.len() && notes[next].0 == i {
            let (_, _, hz, velocity, dead) = notes[next];
            let (t60, bright) = if dead { (0.04, 900.0) } else { (2.8, 1_400.0) };
            string.pluck(hz, velocity, t60, bright, rate, &mut noise);
            next += 1;
        }
        if notes[..next].last().is_some_and(|note| note.1 == i) {
            string.mute(0.08);
        }
        // ⚠ A pickup's gentle resonance near 2 kHz over the string's own darkening.
        let x = string.next();
        *sample = x + 0.3 * tone.run(x, 2_000.0, 1.2, rate).band;
    }
    normalised(out.clone(), out)
}

/// The guitar's chords, bar by bar, as six strings fretted (MIDI notes, low E to high E;
/// `None` a string not played): A minor, F, C, G — the mix's progression.
const SHAPES: [[Option<f64>; 6]; 4] = [
    [
        None,
        Some(45.0),
        Some(52.0),
        Some(57.0),
        Some(60.0),
        Some(64.0),
    ],
    [
        Some(41.0),
        Some(48.0),
        Some(53.0),
        Some(57.0),
        Some(60.0),
        Some(65.0),
    ],
    [
        None,
        Some(48.0),
        Some(52.0),
        Some(55.0),
        Some(60.0),
        Some(64.0),
    ],
    [
        Some(43.0),
        Some(47.0),
        Some(50.0),
        Some(55.0),
        Some(62.0),
        Some(67.0),
    ],
];

/// What one guitar take does: (beat, down or up, velocity, palm-muted).
type Strum = (f64, bool, f64, bool);

/// ⛔ **One take of the strummed guitar**, mono: six [`Plucked`] strings, each strum crossing
/// them a few milliseconds apart (down low to high, up the top four high to low), the take's
/// own timing pushed by `push` seconds a strum; bar 4 palm-muted chugs on its two lowest
/// strings, then its chord let ring. A clean pickup's top: a resonant low-pass near 4.5 kHz.
fn guitar_take(rate: f64, noise: &mut Noise, push: &[f64; 6]) -> Vec<f64> {
    let n = frames(rate);
    let bars: [&[Strum]; 4] = [
        &[
            (0.0, true, 1.0, false),
            (1.0, true, 0.75, false),
            (1.5, false, 0.55, false),
            (2.5, false, 0.55, false),
            (3.0, true, 0.85, false),
            (3.5, false, 0.55, false),
        ],
        &[
            (0.0, true, 1.0, false),
            (1.0, true, 0.75, false),
            (1.5, false, 0.55, false),
            (2.5, false, 0.55, false),
            (3.0, true, 0.85, false),
            (3.5, false, 0.55, false),
        ],
        &[
            (0.0, true, 1.0, false),
            (1.0, true, 0.75, false),
            (1.5, false, 0.55, false),
            (2.5, false, 0.55, false),
            (3.0, true, 0.85, false),
            (3.5, false, 0.55, false),
        ],
        &[
            (0.0, true, 0.9, true),
            (0.5, true, 0.7, true),
            (1.0, true, 0.9, true),
            (1.5, true, 0.7, true),
            (2.0, true, 1.0, false),
        ],
    ];
    // (frame, string, hz, velocity, muted)
    let mut plucks: Vec<(usize, usize, f64, f64, bool)> = Vec::new();
    let mut count = 0usize;
    for (bar, strums) in bars.iter().enumerate() {
        let shape = SHAPES[bar];
        for &(beat, down, velocity, muted) in *strums {
            #[allow(clippy::cast_precision_loss)]
            let start = (4.0 * bar as f64 + beat) * BEAT + push[count % push.len()];
            count += 1;
            // ⚠ A chug is the chord's root and fifth: its lowest string and the one two over.
            let strings: Vec<usize> = if muted {
                [0, 2].into_iter().filter(|s| shape[*s].is_some()).collect()
            } else if down {
                (0..6).filter(|s| shape[*s].is_some()).collect()
            } else {
                (2..6).rev().filter(|s| shape[*s].is_some()).collect()
            };
            let gap = if down { 0.007 } else { 0.005 };
            for (k, string) in strings.into_iter().enumerate() {
                let Some(note) = shape[string] else { continue };
                #[allow(clippy::cast_precision_loss)]
                let when = (k as f64).mul_add(gap, start).max(0.0);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let frame = (when * rate).round() as usize;
                // ⚠ The strum loses a little as it crosses the strings.
                #[allow(clippy::cast_precision_loss)]
                let lost = 0.04 * k as f64;
                plucks.push((frame, string, midi_hz(note), velocity * (1.0 - lost), muted));
            }
        }
    }
    plucks.sort_by_key(|p| p.0);
    let mut strings: Vec<Plucked> = (0..6).map(|_| Plucked::new()).collect();
    let mut pickup = Svf::default();
    let mut out = vec![0.0; n];
    let mut next = 0;
    for (i, sample) in out.iter_mut().enumerate() {
        while next < plucks.len() && plucks[next].0 <= i {
            let (_, string, hz, velocity, muted) = plucks[next];
            let (t60, bright) = if muted {
                (0.12, 1_800.0)
            } else {
                (2.5, 5_000.0)
            };
            strings[string].pluck(hz, velocity, t60, bright, rate, noise);
            next += 1;
        }
        let x: f64 = strings.iter_mut().map(Plucked::next).sum();
        *sample = pickup.run(x, 4_500.0, 1.1, rate).low;
    }
    out
}

/// ⛔ **The guitar phrase**: a clean electric guitar strummed over the mix's chords, double-
/// tracked — two takes, each its own timing and its own strings, one panned left and one right
/// — the way a rhythm part is recorded, with palm-muted chugs in bar 4 and its last chord let
/// ring.
#[must_use]
pub fn guitar(rate: f64) -> (Vec<f64>, Vec<f64>) {
    let mut noise = Noise(0x94D0_49BB_1331_11EB);
    let first = guitar_take(
        rate,
        &mut noise,
        &[0.0, 0.004, -0.003, 0.006, -0.002, 0.003],
    );
    let second = guitar_take(
        rate,
        &mut noise,
        &[0.008, -0.004, 0.005, 0.0, 0.007, -0.005],
    );
    let (near, far) = pan_gains(0.7);
    let left: Vec<f64> = first
        .iter()
        .zip(&second)
        .map(|(a, b)| near.mul_add(*a, far * b))
        .collect();
    let right: Vec<f64> = first
        .iter()
        .zip(&second)
        .map(|(a, b)| far.mul_add(*a, near * b))
        .collect();
    normalised(left, right)
}

/// One struck piano note: (beat, MIDI note, velocity, length in beats).
type Struck = (f64, f64, f64, f64);

/// ⛔ **One piano note added in**: partials stretched as a stiff string's are
/// (`n·f·√(1 + B·n²)`), the hammer's strike near an eighth of the string (so the eighth partial
/// is weak), more partials the harder it is struck, each dying faster than the one under it and
/// the low notes ringing longest; a felt thump at the strike; the damper's fall when it is let
/// go. Panned by its pitch, as a piano is heard from its stool.
fn strike(left: &mut [f64], right: &mut [f64], rate: f64, note: Struck, noise: &mut Noise) {
    const STIFFNESS: f64 = 0.000_3;
    let (beat, midi, velocity, length) = note;
    let f0 = midi_hz(midi);
    let start = frame_of(beat, rate);
    let release = frame_of(beat + length, rate);
    let ring = (4.0 * (110.0 / f0).powf(0.6)).clamp(0.6, 6.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let end = (release + (0.5 * rate) as usize).min(left.len());
    let (to_left, to_right) = pan_gains(((midi - 60.0) / 30.0).clamp(-0.6, 0.6));
    let damper = crate::filter::time_coefficient(0.07, rate);
    for n in 1..=14u32 {
        let k = f64::from(n);
        let hz = k * f0 * STIFFNESS.mul_add(k * k, 1.0).sqrt();
        if hz > 0.4 * rate {
            break;
        }
        let strike_at = (k * PI / 8.0).sin().abs().mul_add(0.9, 0.1);
        let brightness = (-(k - 1.0) * 0.25f64.mul_add(-velocity, 0.38)).exp();
        let amplitude = velocity * strike_at * brightness / k;
        let decay = (-1.0 / (ring / 0.25f64.mul_add(k - 1.0, 1.0) * rate)).exp();
        // ⚠ A damped resonator run by recursion: y = 2r·cos(ω)·y₁ − r²·y₂, seeded on its phase.
        let w = TAU * hz / rate;
        let coefficient = 2.0 * decay * w.cos();
        let (mut y1, mut y2) = (0.0, -decay * w.sin());
        let mut envelope = 1.0;
        for i in start..end {
            let y = coefficient.mul_add(y1, -decay * decay * y2);
            y2 = y1;
            y1 = y;
            if i >= release {
                envelope *= damper;
            }
            let x = amplitude * envelope * y;
            left[i] += to_left * x;
            right[i] += to_right * x;
        }
    }
    let mut felt = Svf::default();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let thump = ((0.03 * rate) as usize).min(left.len() - start.min(left.len()));
    for i in start..start + thump {
        let since = at(i - start, rate);
        let x = 0.06
            * velocity
            * felt.run(noise.next(), 1_800.0, 0.7, rate).low
            * (-since / 0.008).exp();
        left[i] += to_left * x;
        right[i] += to_right * x;
    }
}

/// ⛔ **The keys phrase**: a piano over the mix's chords — the left hand's root and octave each
/// half bar, the right hand's chords pushed against the beat, and a melody over them, struck
/// from 0.4 to 0.95 of full, stretched across the stereo field by pitch, low notes ringing.
#[must_use]
pub fn keys(rate: f64) -> (Vec<f64>, Vec<f64>) {
    let n = frames(rate);
    let mut noise = Noise(0xD6E8_FEB8_6659_FD93);
    let (mut left, mut right) = (vec![0.0; n], vec![0.0; n]);
    let roots = [45.0, 41.0, 48.0, 43.0];
    let chords = [
        [57.0, 60.0, 64.0],
        [57.0, 60.0, 65.0],
        [55.0, 60.0, 64.0],
        [55.0, 59.0, 62.0],
    ];
    let melody: [&[(f64, f64, f64)]; 4] = [
        &[
            (0.0, 76.0, 0.8),
            (1.0, 74.0, 0.6),
            (1.5, 72.0, 0.7),
            (2.5, 71.0, 0.55),
            (3.0, 72.0, 0.75),
        ],
        &[
            (0.0, 77.0, 0.85),
            (0.5, 76.0, 0.6),
            (1.5, 74.0, 0.65),
            (2.0, 72.0, 0.7),
            (3.5, 69.0, 0.5),
        ],
        &[
            (0.0, 76.0, 0.9),
            (1.0, 79.0, 0.95),
            (2.0, 76.0, 0.7),
            (2.5, 74.0, 0.6),
            (3.0, 72.0, 0.7),
        ],
        &[
            (0.0, 74.0, 0.8),
            (1.0, 71.0, 0.6),
            (1.5, 74.0, 0.65),
            (2.0, 79.0, 0.9),
        ],
    ];
    let mut notes: Vec<Struck> = Vec::new();
    for bar in 0..4 {
        #[allow(clippy::cast_precision_loss)]
        let base = 4.0 * bar as f64;
        let root = roots[bar];
        for (beat, velocity) in [(0.0, 0.75), (2.0, 0.6)] {
            notes.push((base + beat, root, velocity, 1.9));
            notes.push((base + beat, root - 12.0, velocity * 0.8, 1.9));
        }
        for (beat, velocity, length) in [
            (0.0, 0.6, 0.9),
            (1.5, 0.45, 0.4),
            (2.0, 0.55, 0.9),
            (3.5, 0.4, 0.4),
        ] {
            for note in chords[bar] {
                notes.push((base + beat, note, velocity, length));
            }
        }
        for &(beat, note, velocity) in melody[bar] {
            let length = if bar == 3 && beat >= 2.0 { 1.9 } else { 0.45 };
            notes.push((base + beat, note, velocity, length));
        }
    }
    for note in notes {
        strike(&mut left, &mut right, rate, note, &mut noise);
    }
    room_tone(&mut left, &mut right, rate, 0.000_2, &mut noise);
    normalised(left, right)
}

/// Scaled so the louder channel peaks at [`PEAK`].
fn normalised(left: Vec<f64>, right: Vec<f64>) -> (Vec<f64>, Vec<f64>) {
    scaled(left, right, PEAK)
}

/// Scaled so the louder channel peaks at `peak`.
fn scaled(mut left: Vec<f64>, mut right: Vec<f64>, peak: f64) -> (Vec<f64>, Vec<f64>) {
    let loudest = left
        .iter()
        .chain(right.iter())
        .fold(0.0f64, |loudest, x| loudest.max(x.abs()));
    if loudest > 0.0 {
        let gain = peak / loudest;
        for x in left.iter_mut().chain(right.iter_mut()) {
            *x *= gain;
        }
    }
    (left, right)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    #[test]
    fn each_phrase_is_the_same_bytes_every_time_and_peaks_where_it_says() {
        for category in [
            Category::LowEnd,
            Category::Stereo,
            Category::Mix,
            Category::Master,
            Category::Vocal,
            Category::Drums,
            Category::Bass,
            Category::Guitar,
            Category::Keys,
        ] {
            let (a, b) = (of(category, RATE), of(category, RATE));
            assert_eq!(a, b, "{category:?} differs between two renders");
            assert_eq!(a.0.len(), 384_000);
            let peak =
                a.0.iter()
                    .chain(a.1.iter())
                    .fold(0.0f64, |p, x| p.max(x.abs()));
            let should = if category == Category::Master {
                MASTER_PEAK
            } else {
                PEAK
            };
            assert!(
                (peak - should).abs() < 1e-12,
                "{category:?} peaks at {peak}"
            );
            assert!(
                a.0.iter()
                    .chain(a.1.iter())
                    .all(|x| x.is_finite() && !x.is_subnormal()),
                "{category:?} hands a device a number the gate would blame on the preset"
            );
        }
    }

    /// Each 10 ms window's mean square, left and right together.
    fn windows(left: &[f64], right: &[f64]) -> Vec<f64> {
        left.chunks(480)
            .zip(right.chunks(480))
            .map(|(l, r)| {
                let sum: f64 = l.iter().chain(r).map(|x| x * x).sum();
                #[allow(clippy::cast_precision_loss)]
                let count = (l.len() + r.len()) as f64;
                sum / count
            })
            .collect()
    }

    /// ⛔ The vocal phrase hisses where a de-esser listens: runs of 10 ms windows that are loud
    /// and mostly high (a first difference carries most of their power), and most of them with a
    /// sung vowel within 150 ms on both sides — which is how the De-Esser's voice detection knows
    /// an "s" (design-around D4).
    #[test]
    fn the_vocal_phrase_hisses_against_its_vowels() {
        let (left, right) = vocal(RATE);
        let power = windows(&left, &right);
        let difference: Vec<f64> = left
            .iter()
            .zip(left.iter().skip(1))
            .map(|(a, b)| b - a)
            .collect();
        let bright = windows(&difference, &difference);
        let loudest = power.iter().fold(0.0f64, |m, x| m.max(*x));
        let hissing: Vec<bool> = power
            .iter()
            .zip(&bright)
            .map(|(p, d)| *p > loudest * 1e-3 && d / p > 0.5)
            .collect();
        // Each run of hissing windows, as (first, last).
        let mut events: Vec<(usize, usize)> = Vec::new();
        for (window, _) in hissing.iter().enumerate().filter(|(_, h)| **h) {
            match events.last_mut() {
                Some((_, last)) if *last + 1 == window => *last = window,
                _ => events.push((window, window)),
            }
        }
        let sung = |window: &usize| {
            power[*window] > loudest * 1e-2 && bright[*window] / power[*window] < 0.1
        };
        let framed = events
            .iter()
            .filter(|(first, last)| {
                (first.saturating_sub(15)..*first).any(|w| sung(&w))
                    && (last + 1..(last + 16).min(power.len())).any(|w| sung(&w))
            })
            .count();
        assert!(
            events.len() >= 6 && framed >= 4,
            "{} sibilants, {framed} of them between two vowels: {events:?}",
            events.len()
        );
    }

    /// ⛔ The drum phrase has a room between its hits for a gate to close on: its quietest 10 ms
    /// lies well under its loudest (a kit's tails and its room, 30–75 dB down), never silence.
    #[test]
    fn the_drum_phrase_leaves_a_room_between_its_hits() {
        let (left, right) = drums(RATE);
        let power = windows(&left, &right);
        let loudest = power.iter().fold(0.0f64, |m, x| m.max(*x));
        let quietest = power.iter().fold(f64::INFINITY, |m, x| m.min(*x));
        let under = 10.0 * (loudest / quietest).log10();
        assert!(
            (30.0..75.0).contains(&under),
            "the room sits {under:.1} dB under the hits"
        );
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
    /// widener's and a sub's presets would be measured on the wrong material; so with the
    /// double-tracked guitar (wide), the bass (a direct bass, centred) and the piano (between).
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
        let doubled = side_share(&guitar(48_000.0));
        assert!(
            doubled > 0.15,
            "the guitar phrase's side is {doubled:.3} of its power"
        );
        assert!(
            side_share(&bass(48_000.0)) < 1e-12,
            "the bass is not centred"
        );
        let piano = side_share(&keys(48_000.0));
        assert!(
            (0.01..0.3).contains(&piano),
            "the keys phrase's side is {piano:.3} of its power"
        );
    }

    /// ⛔ **The sources play as they are written**: the bass's notes come and go, the guitar's
    /// chugs and strums, the piano's struck notes die away — its loud 50 ms each well over its
    /// quiet ones (the unevenness a strip's compressor is for), none of the three a drone.
    #[test]
    fn the_bass_the_guitar_and_the_keys_move_in_time() {
        for (name, (left, right)) in [
            ("bass", bass(RATE)),
            ("guitar", guitar(RATE)),
            ("keys", keys(RATE)),
        ] {
            let mut power: Vec<f64> = left
                .chunks(2_400)
                .zip(right.chunks(2_400))
                .map(|(l, r)| l.iter().chain(r).map(|x| x * x).sum::<f64>())
                .collect();
            power.sort_by(f64::total_cmp);
            let spread = 10.0 * (power[power.len() * 95 / 100] / power[power.len() / 10]).log10();
            assert!(
                (6.0..60.0).contains(&spread),
                "{name}: its loud moments stand {spread:.1} dB over its quiet ones"
            );
        }
    }
}
