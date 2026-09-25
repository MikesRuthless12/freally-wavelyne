//! ⛔⛔ **WHERE A NOTE STARTS** — TASK-099A, by spectral flux.
//!
//! ▶ **Owner, 2026-09-03:** *"i just need to do audio to midi and midi to audio
//! that contains an instrument within the arrangement view when the audio/midi
//! clip is right clicked."*
//!
//! ⛔ **No model, no inference, no training** — this crate's own header, and
//! `scripts/check-denylist.mjs` fails the build if an ML runtime ever appears
//! beneath it. What is here is arithmetic somebody can read.
//!
//! # ⛔ Why spectral flux and not an envelope follower
//!
//! ⚠ An envelope follower finds where the sound gets **louder**, which is not
//! where a note starts. A note played *softer* than the one before it is an
//! onset and a rise in amplitude is not — a legato line into a quieter note
//! moves no envelope at all, and a swell moves it for a second with no note in
//! it. ▶ **Flux measures how much the SHAPE of the sound changed**, which is
//! what a new note actually is.
//!
//! ⚠ **Half-wave rectified**, so only *increases* in a bin count. Energy leaving
//! a bin is a note ending, and counting it would put an onset at every release.
//!
//! # ⚠ What this is NOT
//!
//! ⛔ **FR-054: it will be imperfect and it must SAY so** rather than fabricate.
//! A polyphonic chord, a reverb tail and a rolled strum all defeat this, and the
//! honest answer is a conversion a producer edits rather than one that pretends.

/// ⛔ **The analysis window, in samples.**
///
/// ⚠ **1024 at 48 kHz is 21 ms**, which is the compromise every onset detector
/// makes: shorter resolves two fast hits and hears noise as change; longer is
/// steadier and smears a drum roll into one note. ▶ It is a constant rather than
/// a parameter because a producer cannot be asked to tune an FFT size.
pub const WINDOW: usize = 1024;

/// How far the window moves each frame. ⚠ A quarter of the window, so a
/// transient lands inside four frames and cannot fall between two.
pub const HOP: usize = 256;

/// ⛔ **The shortest gap between two onsets**, in seconds.
///
/// ⚠ **50 ms, and it is not a guess**: a drummer's fastest double stroke is
/// about 25 ms apart and a single hit's own attack spreads flux over 20–30 ms.
/// Below this the second "onset" is the first one's own body. ▶ Without it a
/// snare produces three notes and a producer deletes two of them by hand.
pub const MIN_GAP_SECONDS: f64 = 0.05;

/// ⛔ **How far above the local median a frame must rise to be an onset.**
///
/// ⚠ **A median rather than a mean**, because a mean is dragged up by the very
/// peaks it is meant to be measured against — one loud hit raises the threshold
/// for the next four. The median of a moving window is what the sound is *doing*
/// with the transients taken out.
pub const THRESHOLD: f64 = 1.6;

/// ⛔⛔ **HOW MUCH OF A FRAME MUST BE NEW BEFORE IT IS AN ONSET.**
///
/// ▶ **The median test alone is not enough, and this module's own gates proved
/// it twice.** A sustained tone's flux is not flat: a window holding a
/// non-integer number of periods leaks differently as the phase moves, so the
/// flux jitters by a hair — and against a *median* that is also a hair, the
/// jitter clears `THRESHOLD` easily. One held note came back as **nine**.
///
/// ⛔ **A share of the clip's loudest flux does not fix it either**, which was
/// the second draft: that measure is scale-free, so a clip whose flux is *all*
/// wobble has a wobble for a ceiling and the wobble passes.
///
/// ▶ **So the flux is divided by the frame's own magnitude** — it is *how much
/// of what is sounding right now is new*. A real attack replaces most of the
/// spectrum and lands near 1; steady-state leakage is a fraction of a percent.
/// ⚠ That makes this number mean something a person can check: **eight percent
/// of the frame is new energy.**
pub const MIN_FLUX: f64 = 0.08;

/// Where a note starts, and how hard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Onset {
    /// ⛔ **Frames from the start of the audio** — the start of the window the
    /// change was seen in.
    ///
    /// ⚠ **Conservatively EARLY, by up to one window.** A window starting at
    /// `S` covers `S..S+WINDOW`, so a change anywhere inside it is reported
    /// at `S`. ▶ That is the direction to be wrong in: a note that starts
    /// a little early keeps its attack and can be trimmed, and one that
    /// starts late has already lost it.
    pub frame: usize,
    /// ⛔ **How strong the change was, 0…1** — what becomes a velocity.
    ///
    /// ⚠ **Relative to the loudest onset in this clip**, not absolute: a quietly
    /// recorded take is still played with dynamics, and normalising to the
    /// clip's own peak keeps them.
    pub strength: f64,
}

/// ⛔ **The window and the transform's rotations, computed once per [`detect`].**
///
/// ▶ **The same numbers [`Analysis::spectrum`] used to compute inline** — a
/// Hann value per sample and a `cos`/`sin` pair per sample per bin, for every
/// frame. On a ten-second clip that was about a billion trigonometric calls
/// for half a million distinct answers.
///
/// ⛔ **Bit-identical, not approximately so.** Each entry is the same expression
/// over the same integers, evaluated once instead of once per frame — and the
/// rotations are indexed by the whole product `bin · index`, never reduced
/// modulo the window: reducing it would hand `cos` a different argument and
/// change the last bits of every spectrum.
struct Analysis {
    /// The Hann window, one value per sample of it.
    hann: Vec<f64>,
    /// `(cos, sin)` of `TAU · step / WINDOW`, for every `step = bin · index`
    /// the half-spectrum reaches. ⚠ About eight megabytes at the default
    /// window, allocated once per clip, off the audio thread.
    rotations: Vec<(f64, f64)>,
    /// One frame of samples, already windowed — the same product for every
    /// bin, so it is taken once per frame rather than once per bin.
    windowed: Vec<f64>,
}

impl Analysis {
    /// The tables for a spectrum of `bins` bins.
    fn new(bins: usize) -> Self {
        // ⚠ **Hann**, so a note that does not start on a window boundary does
        // not smear its energy across every bin — which is what makes flux
        // usable at all.
        #[allow(clippy::cast_precision_loss)]
        let hann = (0..WINDOW)
            .map(|index| 0.5 - 0.5 * (std::f64::consts::TAU * index as f64 / WINDOW as f64).cos())
            .collect();
        let steps = bins.saturating_sub(1) * (WINDOW - 1) + 1;
        #[allow(clippy::cast_precision_loss)]
        let rotations = (0..steps)
            .map(|step| {
                let angle = std::f64::consts::TAU * step as f64 / WINDOW as f64;
                (angle.cos(), angle.sin())
            })
            .collect();
        Self {
            hann,
            rotations,
            windowed: vec![0.0; WINDOW],
        }
    }

    /// One frame's worth of magnitude spectrum, from a real signal.
    ///
    /// ⚠ **A naive DFT of a Hann-windowed frame**, not an FFT. It runs off the
    /// audio thread, once per conversion, over a clip a producer chose — and
    /// they are watching a *Hearing* progress state while it does, so it is
    /// time somebody waits on; the tables above are what keep it affordable.
    /// ⚠ `wavelyne_dsp::fft` is a worker's transform too — nothing in it runs
    /// on the audio thread either — and swapping to it would change the
    /// numbers every conversion produces, so that is a decision of its own
    /// rather than a tidy-up.
    fn spectrum(&mut self, samples: &[f32], at: usize, into: &mut [f64]) {
        for (index, slot) in self.windowed.iter_mut().enumerate() {
            let sample = samples.get(at + index).copied().unwrap_or(0.0);
            *slot = f64::from(sample) * self.hann[index];
        }
        for (bin, slot) in into.iter_mut().enumerate() {
            let mut real = 0.0_f64;
            let mut imaginary = 0.0_f64;
            for (index, value) in self.windowed.iter().enumerate() {
                let (cos, sin) = self.rotations[bin * index];
                real += value * cos;
                imaginary -= value * sin;
            }
            *slot = real.hypot(imaginary);
        }
    }
}

/// ⛔⛔ **EVERY NOTE START IN A PIECE OF AUDIO.**
///
/// `sample_rate` is what the samples were recorded at; `samples` is one channel.
///
/// ⚠ **Mono in.** A stereo clip is folded by the caller, because how to fold it
/// is a question about the material rather than about onsets.
#[must_use]
pub fn detect(samples: &[f32], sample_rate: f64) -> Vec<Onset> {
    if samples.len() < WINDOW || sample_rate <= 0.0 {
        return Vec::new();
    }

    // ⚠ Bins to half the window: the spectrum of a real signal is symmetric, and
    // the top half is the bottom half backwards.
    let bins = WINDOW / 2;
    let mut current = vec![0.0_f64; bins];
    let mut previous = vec![0.0_f64; bins];
    let mut flux: Vec<f64> = Vec::new();
    let mut analysis = Analysis::new(bins);

    // ⛔⛔ **THE FIRST FRAME HAS NOTHING TO BE COMPARED WITH, AND ITS "FLUX" IS
    // A LIE** — found by this module's own gate. Against an all-zero `previous`
    // that never existed, frame zero reads as the loudest change in the clip;
    // `MIN_SHARE` is then measured against that phantom, and **every real onset
    // in the take falls below a tenth of it**. A clip that opens with a note
    // came back with no notes at all.
    //
    // ▶ So the first spectrum is the *baseline*, and the flux starts at the
    // second window.
    analysis.spectrum(samples, 0, &mut previous);
    let mut at = HOP;
    while at + WINDOW <= samples.len() {
        analysis.spectrum(samples, at, &mut current);
        // ⛔ **Half-wave rectified.** Energy LEAVING a bin is a note ending.
        let change: f64 = current
            .iter()
            .zip(&previous)
            .map(|(now, before)| (now - before).max(0.0))
            .sum();
        // ⛔⛔ **AS A SHARE OF WHAT IS SOUNDING**, not as a raw sum — see
        // [`MIN_FLUX`]. A raw sum is in units of *this take's* level, so no
        // threshold over it can mean the same thing twice.
        let total: f64 = current.iter().sum();
        flux.push(if total <= f64::EPSILON {
            0.0
        } else {
            change / total
        });
        std::mem::swap(&mut current, &mut previous);
        at += HOP;
    }

    let mut found = peaks(&flux, sample_rate);
    opening(samples, &mut found);
    found
}

/// ⛔ **The frames that stand above their own neighbourhood.**
fn peaks(flux: &[f64], sample_rate: f64) -> Vec<Onset> {
    // ⚠ Nine frames is about 48 ms of context at the default hop — long enough
    // to have a shape, short enough to follow a crescendo.
    const CONTEXT: usize = 9;

    let mut found: Vec<Onset> = Vec::new();
    // ⛔ **The flux index of the last onset kept**, for the gap test below.
    let mut last_index: Option<usize> = None;
    let mut strongest = 0.0_f64;
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let min_gap_frames = ((MIN_GAP_SECONDS * sample_rate) / HOP as f64).ceil() as usize;

    for (index, value) in flux.iter().enumerate() {
        // ⛔ **A local maximum first.** Without this the whole rising edge of one
        // hit is above the threshold and every frame of it is an onset.
        let rising = index > 0 && *value > flux[index - 1];
        let falling = index + 1 >= flux.len() || *value >= flux[index + 1];
        if !(rising && falling) {
            continue;
        }

        let from = index.saturating_sub(CONTEXT);
        let to = (index + CONTEXT + 1).min(flux.len());
        let mut window: Vec<f64> = flux[from..to].to_vec();
        // ⚠ `sort_by` with `total_cmp`: a NaN from a corrupt file must not make
        // the comparator inconsistent, which is a panic in the sort itself.
        window.sort_by(|a, b| a.total_cmp(b));
        let median = window[window.len() / 2];
        // ⛔ **Both tests, and neither alone.** The median one finds a change
        // against what the sound was just doing; [`MIN_FLUX`] stops a steady
        // tone's own leakage from being nine notes.
        if *value <= median * THRESHOLD || *value < MIN_FLUX {
            continue;
        }

        // ⛔ **Too close to the last one is the same hit's own body.**
        //
        // ⛔⛔ **CRPA22: MEASURED IN FLUX INDICES ON BOTH SIDES.** This compared
        // `index` with `last.frame / HOP` — and `frame` is stored a hop late,
        // `(index + 1) · HOP` (see below) — so every gap came out one hop short
        // and the minimum was really `MIN_GAP_SECONDS` plus a hop: two hits
        // 53 ms apart, outside the 50 ms rule, became one note.
        if let Some(last) = last_index {
            if index - last < min_gap_frames {
                continue;
            }
        }
        last_index = Some(index);

        strongest = strongest.max(*value);
        found.push(Onset {
            // ⛔⛔ **PLUS ONE HOP, BECAUSE THE FLUX STARTS AT THE SECOND
            // WINDOW.** `flux[0]` compares the window at `HOP` against the one
            // at zero — see `detect`, where the first spectrum became the
            // baseline rather than a phantom change. ⚠ Without this every onset
            // is reported a hop early, which its own gate caught.
            frame: (index + 1) * HOP,
            strength: *value,
        });
    }

    // ⚠ **Normalised to the clip's own loudest onset**, so a quiet take keeps its
    // dynamics instead of arriving as 127 everywhere.
    if strongest > 0.0 {
        for onset in &mut found {
            onset.strength = (onset.strength / strongest).clamp(0.0, 1.0);
        }
    }
    found
}

/// ⛔⛔ **A CLIP THAT BEGINS WITH SOUND BEGINS WITH A NOTE.**
///
/// ▶ **Flux cannot see it, and that is not a bug in flux.** A note whose attack
/// is at sample zero has nothing before it to differ *from* — the change
/// happened before the recording did. ⚠ Without this a bass line trimmed to its
/// own first note transcribes to every note but the first, which is the shape a
/// producer notices immediately and cannot explain.
///
/// ⛔ **This is not fabrication.** The claim is only that the clip *starts* where
/// it starts; the pitch of that note is still measured, and an opening that is
/// silence adds nothing.
fn opening(samples: &[f32], found: &mut Vec<Onset>) {
    // ⚠ Loud enough to be a note rather than a noise floor, measured against the
    // clip's own peak — an absolute threshold would be wrong for a quiet take.
    let peak = samples
        .iter()
        .fold(0.0_f32, |highest, sample| highest.max(sample.abs()));
    if peak <= f32::EPSILON {
        return;
    }
    let opening_peak = samples
        .iter()
        .take(WINDOW)
        .fold(0.0_f32, |highest, sample| highest.max(sample.abs()));
    if opening_peak < peak * 0.1 {
        return;
    }
    // ⚠ And only when nothing was already found there: a note that starts a
    // hair after zero is the same note, and two would be one too many.
    if found.first().is_some_and(|first| first.frame < WINDOW * 2) {
        return;
    }
    // ⛔ **Strength 1.0**, because `peaks` has already normalised everything
    // else into 0…1 by the time this runs — an opening note is as present as
    // anything in the clip, and a raw flux value here would be in the wrong
    // units entirely.
    found.insert(
        0,
        Onset {
            frame: 0,
            strength: 1.0,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A click at each of the given frames, in an otherwise silent buffer.
    fn clicks(frames: &[usize], length: usize) -> Vec<f32> {
        let mut samples = vec![0.0_f32; length];
        for start in frames {
            // ⚠ A short decaying burst of noise-like content, so the SPECTRUM
            // changes rather than only the amplitude — which is what flux reads.
            for offset in 0..200 {
                let index = start + offset;
                if index >= samples.len() {
                    break;
                }
                #[allow(clippy::cast_precision_loss)]
                let decay = 1.0 - offset as f32 / 200.0;
                #[allow(clippy::cast_precision_loss)]
                let wobble = ((offset as f32) * 1.7).sin();
                samples[index] = wobble * decay * 0.8;
            }
        }
        samples
    }

    /// ⛔⛔ **A NOTE THAT STARTS AT SAMPLE ZERO IS STILL A NOTE.**
    ///
    /// ▶ Found by `transcribe`'s gate: a clip trimmed to its own first note
    /// transcribed to **nothing**, because flux has nothing before frame zero to
    /// differ from and the phantom first frame swamped `MIN_SHARE`.
    #[test]
    fn a_clip_that_opens_with_a_note_gets_one() {
        let sample_rate = 48_000.0;
        let samples: Vec<f32> = (0..24_000)
            .map(|index| {
                #[allow(clippy::cast_precision_loss)]
                let time = index as f64 / sample_rate;
                #[allow(clippy::cast_possible_truncation)]
                {
                    ((std::f64::consts::TAU * 220.0 * time).sin() * 0.8) as f32
                }
            })
            .collect();
        let found = detect(&samples, sample_rate);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].frame, 0);
    }

    #[test]
    fn silence_has_no_onsets() {
        assert!(detect(&vec![0.0; 48_000], 48_000.0).is_empty());
    }

    #[test]
    fn a_buffer_shorter_than_one_window_is_answered_rather_than_indexed_past() {
        assert!(detect(&[0.1; 16], 48_000.0).is_empty());
        assert!(detect(&[], 48_000.0).is_empty());
    }

    #[test]
    fn a_rate_of_zero_is_answered_rather_than_divided_by() {
        assert!(detect(&clicks(&[4_000], 48_000), 0.0).is_empty());
    }

    /// ⛔⛔ **THREE HITS ARE THREE NOTES, NOT NINE.**
    ///
    /// ⚠ The failure this guards is the one every onset detector ships with:
    /// the rising edge of a single hit is above threshold for four frames, and
    /// without a local-maximum test each of them is an "onset".
    #[test]
    fn three_hits_are_found_once_each() {
        let samples = clicks(&[8_000, 20_000, 32_000], 48_000);
        let found = detect(&samples, 48_000.0);
        assert_eq!(found.len(), 3, "found {found:?}");

        for (onset, expected) in found.iter().zip([8_000, 20_000, 32_000]) {
            let distance = onset.frame.abs_diff(expected);
            assert!(
                distance <= WINDOW,
                "an onset at {} is more than a window from {expected}",
                onset.frame
            );
        }
    }

    /// ⛔ **TWO HITS INSIDE THE MINIMUM GAP ARE ONE NOTE.**
    #[test]
    fn a_second_hit_inside_the_gap_is_the_first_ones_body() {
        // 20 ms apart at 48 kHz — inside `MIN_GAP_SECONDS`.
        let samples = clicks(&[8_000, 8_960], 48_000);
        assert_eq!(detect(&samples, 48_000.0).len(), 1);
    }

    /// ⛔⛔ **CRPA22: TWO HITS JUST OUTSIDE THE MINIMUM GAP ARE TWO NOTES.**
    ///
    /// ▶ The gap was measured from `last.frame / HOP`, and `frame` is stored one
    /// hop late (`(index + 1) * HOP`) — so every gap came out one hop short and
    /// the minimum was really `MIN_GAP_SECONDS` plus a hop. Two hits ten hops
    /// (53 ms) apart are outside the 50 ms rule and were merged into one.
    #[test]
    fn two_hits_just_outside_the_minimum_gap_are_two_notes() {
        // ⚠ Both on the hop grid, the same way, so their peaks land exactly
        // ten hops apart whatever the window does to them.
        let first = 32 * HOP;
        let second = first + 10 * HOP;
        #[allow(clippy::cast_precision_loss)]
        let gap_seconds = (10 * HOP) as f64 / 48_000.0;
        assert!(
            gap_seconds > MIN_GAP_SECONDS,
            "the fixture is inside the gap"
        );

        let found = detect(&clicks(&[first, second], 48_000), 48_000.0);
        assert_eq!(
            found.len(),
            2,
            "two hits {:.1} ms apart came back as {found:?}",
            gap_seconds * 1_000.0
        );
    }

    /// ⛔⛔ **A HELD NOTE IS ONE NOTE, NOT NINE.**
    ///
    /// ▶ **This test found a real defect.** With only the median threshold, a
    /// sustained sine came back as nine onsets: a Hann window holding a
    /// non-integer number of periods leaks differently as the phase moves, the
    /// flux jitters, and against a median that is also a hair the jitter clears
    /// the threshold. ⚠ The absolute floor is what a steady tone cannot pass.
    #[test]
    fn a_sustained_tone_is_not_a_stream_of_onsets() {
        let sample_rate = 48_000.0;
        let samples: Vec<f32> = (0..48_000)
            .map(|index| {
                #[allow(clippy::cast_precision_loss)]
                let time = index as f64 / sample_rate;
                #[allow(clippy::cast_possible_truncation)]
                {
                    ((std::f64::consts::TAU * 220.0 * time).sin() * 0.8) as f32
                }
            })
            .collect();
        let found = detect(&samples, sample_rate);
        assert!(
            found.len() <= 1,
            "a held note came back as {} onsets: {found:?}",
            found.len()
        );
    }

    #[test]
    fn strength_is_relative_to_the_loudest_onset_in_the_clip() {
        let samples = clicks(&[8_000, 20_000], 48_000);
        let found = detect(&samples, 48_000.0);
        assert!(!found.is_empty());
        let loudest = found
            .iter()
            .map(|onset| onset.strength)
            .fold(0.0_f64, f64::max);
        assert!(
            (loudest - 1.0).abs() < 1e-9,
            "the loudest onset should be 1.0, was {loudest}"
        );
        assert!(found.iter().all(|onset| onset.strength > 0.0));
    }
}
