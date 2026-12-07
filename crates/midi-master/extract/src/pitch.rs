//! What note a sample is in (TASK-052).
//!
//! A producer drops a bass one-shot on the Bass lane and the sampler has to know
//! what pitch it already *is*, or transposing it by the interval the generator
//! moves puts it in the wrong key. `Kit::semitones_for` reads `pad.root_note`;
//! this is what can fill it in without asking.
//!
//! ⛔ **A guess with a confidence, never a silent assumption.** A wrong root is
//! worse than none: none plays the sample as it was sampled, which is at least
//! the sound the producer chose, while a wrong one transposes every note away
//! from the key. So this hands back the confidence with the note and the UI is
//! expected to show it — the roadmap's word is *"surfaced"* — and an editable
//! root beside it.
//!
//! ## Why NSDF rather than "autocorrelation + HPS"
//!
//! The roadmap says autocorrelation plus a harmonic product spectrum. HPS needs
//! an FFT, and an FFT here means a new dependency in a crate that is loaded into
//! somebody else's DAW and audited by `deny.toml`. **The normalised square
//! difference function** (McLeod) is the standard answer to the same problem
//! without one: it is autocorrelation divided by the energy in both windows, so
//! its peaks sit in `-1..=1` and their *height is the confidence* rather than a
//! number that scales with how loud the sample happens to be. It is also
//! markedly better than bare autocorrelation at the failure this has to avoid,
//! which is answering an octave down.
//!
//! ⚠ It is still a monophonic detector. A chord stab has no single root and this
//! will report the loudest partial with a low confidence, which is the honest
//! outcome — the caller shows the number and lets the producer decide.

use engine::pattern::Lane;

/// The lowest and highest fundamental worth looking for, in hertz.
///
/// ⛔ **Bounded to what a one-shot can be**, which is also what bounds the work:
/// the search is one lag per candidate period, so the range *is* the cost. 27.5
/// Hz is A0 — below the lowest 808 anybody tunes to — and 2 kHz is above the top
/// of a bell or a pluck. Outside that band a "fundamental" is a artefact.
const MIN_HZ: f32 = 27.5;
const MAX_HZ: f32 = 2_000.0;

/// How much of the sample to look at, in seconds.
///
/// ⚠ **Skipping the attack matters more than the length.** A kick's first 30 ms
/// is a click with no periodicity at all, and including it drags every
/// correlation down. Half a second of the body is plenty for a fundamental.
const SKIP_SECONDS: f32 = 0.03;
const WINDOW_SECONDS: f32 = 0.5;

/// A peak this low is noise wearing a period.
///
/// Chosen at 0.6 because that is where NSDF's own literature puts the knee for
/// "clearly periodic", and because a wrong root is worse than none: below this
/// the answer is `None` and the pad plays as sampled.
const MIN_CLARITY: f32 = 0.6;

/// What a sample is tuned to.
///
/// ⚠ `Serialize` because the KIT panel draws it: TASK-052 asks that the
/// confidence be *surfaced*, not merely used, so a producer can see when the
/// detector was unsure rather than wonder why a pad sits where it does.
///
/// ⚠ **`Deserialize` because `crate::scan` reads one back** (TASK-193B). The sample
/// scan caches what each file measured so a rescan of an unchanged folder decodes
/// nothing, and a cached row carries the root it found. Nothing *sends* a `Root` in
/// from the page — the only reader is that cache, written by this process.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Root {
    /// MIDI note number.
    pub note: u8,
    /// How far off that note it actually is, in cents. `-50..=50`.
    ///
    /// Surfaced rather than rounded away: a sample 40 cents flat is a sample a
    /// producer wants to know about, and "it is a C" would be a readout that
    /// hides the reason their bass sounds out of tune.
    pub cents: i8,
    /// NSDF peak height, `0..=1`. Higher is more clearly one pitch.
    pub clarity: f32,
}

/// Detect the fundamental of a mono buffer.
///
/// `None` when nothing periodic enough was found — silence, noise, a chord, or a
/// drum. That is a real answer and the common one for half a drum kit.
pub fn detect_root(samples: &[f32], sample_rate: u32) -> Option<Root> {
    if sample_rate == 0 {
        return None;
    }
    let rate = sample_rate as f32;

    let skip = (SKIP_SECONDS * rate) as usize;
    let take = (WINDOW_SECONDS * rate) as usize;
    let window: &[f32] = samples
        .get(skip..)?
        .get(..take)
        .unwrap_or(samples.get(skip..)?);

    detect_in(window, sample_rate, MIN_HZ, MAX_HZ)
}

/// The fundamental of an exact window, searched only between two frequencies.
///
/// ⛔⛔ **One detector, two callers — and the second caller is why this is split
/// out at all.** [`detect_root`] answers *"what note is this one-shot"*: it skips
/// the attack, takes half a second, and looks across the whole audible range,
/// because a pad may hold anything. `crate::extract::pitched` asks a different
/// question of the same machinery — *"what note is this 40 ms of the bassline"* —
/// and it already knows the band, because it filtered the audio into one.
///
/// ▶ **Writing a second NSDF for it was the alternative and would have been the
/// mistake this repo keeps recording.** `engine::smf_read`'s own header states
/// the rule for the MIDI side — *one measurement path, not two* — and a second
/// pitch detector would drift from this one exactly the way a second extension
/// list did before `engine::formats` took it away.
///
/// ⚠ **Narrowing the band is also what makes a pitch *track* affordable.** The
/// cost is `window · lags` and `lags` is `rate / min_hz`; asking for 27.5 Hz when
/// the signal was low-passed at 250 is paying for six octaves nobody filtered
/// into the buffer.
pub fn detect_in(window: &[f32], sample_rate: u32, min_hz: f32, max_hz: f32) -> Option<Root> {
    if sample_rate == 0 || !min_hz.is_finite() || min_hz <= 0.0 || max_hz <= min_hz {
        return None;
    }
    let rate = sample_rate as f32;

    let min_lag = (rate / max_hz).floor().max(2.0) as usize;
    let max_lag = (rate / min_hz).ceil() as usize;
    if window.len() < min_lag * 2 + 2 {
        return None;
    }
    let max_lag = max_lag.min(window.len() / 2);
    if max_lag <= min_lag {
        return None;
    }

    // ⚠ A tracker built for this one window: this runs once per imported file on
    // the loader thread, so its one table is allowed. A caller on an audio thread
    // keeps a [`Tracker`] and asks it for every window (`shared-v22`).
    let Period { lag, clarity } =
        Tracker::new(max_lag).period(window, min_lag, max_lag, MIN_CLARITY)?;
    let hz = rate / lag;
    if !(min_hz..=max_hz).contains(&hz) {
        return None;
    }

    let midi = 69.0 + 12.0 * (hz / 440.0).log2();
    let note = midi.round();
    if !(0.0..=127.0).contains(&note) {
        return None;
    }

    Some(Root {
        note: note as u8,
        cents: ((midi - note) * 100.0).round().clamp(-50.0, 50.0) as i8,
        clarity: clarity.clamp(0.0, 1.0),
    })
}

/// A period found in a window, by [`Tracker::period`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Period {
    /// The period in samples — the peak between two lags, not the lag it sat on.
    pub lag: f32,
    /// The NSDF's height at the chosen lag, at most 1. Higher is more clearly
    /// one pitch.
    pub clarity: f32,
}

/// The normalised square difference function of `window` at one lag: its
/// autocorrelation there over the energy of both halves, `-1..=1` (0 for
/// silence, or a lag the window cannot hold).
///
/// ⛔ **The one formula [`Tracker::period`] evaluates at every lag**, public so a
/// caller that found a period on a decimated signal can refine it at the full
/// rate by asking for a few lags around it — the same function, never a second
/// spelling of it.
pub fn nsdf_at(window: &[f32], lag: usize) -> f32 {
    let mut correlation = 0.0_f64;
    let mut energy = 0.0_f64;
    for i in 0..window.len().saturating_sub(lag) {
        let a = f64::from(window[i]);
        let b = f64::from(window[i + lag]);
        correlation += a * b;
        energy += a * a + b * b;
    }
    if energy > 0.0 {
        (2.0 * correlation / energy) as f32
    } else {
        0.0
    }
}

/// McLeod's pitch method with its table kept, so a caller can ask window after
/// window without allocating (`shared-v22`, Freally Takelight's Tune).
///
/// ⛔⛔ **[`detect_in`] is this, and so is every other caller.** Takelight tracks
/// a sung vocal on a plugin's audio thread, where nothing may allocate — and
/// [`detect_in`] built its table and its peak list on every call. So the table
/// moved here, built once by [`Tracker::new`], and the peaks are found in two
/// passes over it instead of collected; [`detect_in`] builds a tracker for its
/// one window and asks it, and answers what it always answered, bit for bit
/// (the old body is kept in the tests as the reference).
#[derive(Debug, Clone)]
pub struct Tracker {
    nsdf: Vec<f32>,
}

impl Tracker {
    /// A tracker for lags up to `max_lag` — the one allocation.
    pub fn new(max_lag: usize) -> Self {
        Self {
            nsdf: vec![0.0; max_lag + 1],
        }
    }

    /// The longest lag this tracker can look at.
    pub fn max_lag(&self) -> usize {
        self.nsdf.len() - 1
    }

    /// The period of `window`, searched between `min_lag` and `max_lag` samples
    /// (held to what the tracker and the window can hold) — `None` when no peak
    /// reaches `min_clarity`, or the window is too short to hold two periods.
    ///
    /// ⚠ The cost is `window · max_lag`: the whole function is evaluated up to
    /// `max_lag`, from lag 0, because the first zero crossing is part of the
    /// rule. Nothing allocates.
    pub fn period(
        &mut self,
        window: &[f32],
        min_lag: usize,
        max_lag: usize,
        min_clarity: f32,
    ) -> Option<Period> {
        if window.len() < min_lag * 2 + 2 {
            return None;
        }
        let max_lag = max_lag.min(window.len() / 2).min(self.max_lag());
        if max_lag <= min_lag {
            return None;
        }
        let nsdf = &mut self.nsdf[..=max_lag];

        // The normalised square difference function, evaluated per lag.
        //
        // ⚠ Written as the plain O(n·lags) double loop rather than through an
        // FFT, deliberately: an FFT would be faster and would cost a dependency.
        // A real-time caller pays for it by narrowing the band and decimating
        // first, which shortens both the window and the lags.
        for (lag, value) in nsdf.iter_mut().enumerate() {
            *value = nsdf_at(window, lag);
        }
        let nsdf = &self.nsdf[..=max_lag];

        // ⛔⛔ **Peaks are only looked for after the first negative lag, and this
        // is the whole detector.** NSDF starts at 1.0 at lag 0 and comes down; a
        // low note is still strongly self-similar a few samples along — a 55 Hz
        // sine correlates at 0.98 with itself at lag 24 — so any search that
        // starts at the shortest allowed lag finds a "peak" in that first descent
        // and reports a note five octaves up. McLeod's rule is to wait for the
        // function to cross zero, which is the point past which similarity means
        // periodicity.
        let after = nsdf.iter().position(|value| *value < 0.0)?;

        // Every local maximum from there on, then McLeod's choice: the **first**
        // peak within 90% of the tallest, rather than the tallest itself.
        //
        // ⛔ The peaks repeat at every multiple of the true period and a later
        // one is often marginally taller — taking the tallest is exactly how a
        // detector answers an octave down, which for a bass one-shot means every
        // note comes out an octave high.
        //
        // ⚠ Two passes over the table rather than a list of peaks, so nothing is
        // allocated; the peaks, their order and the fold are the list's.
        let peak = |lag: usize| nsdf[lag] > nsdf[lag - 1] && nsdf[lag] >= nsdf[lag + 1];
        let lags = (after.max(min_lag) + 1)..max_lag;
        let tallest = lags
            .clone()
            .filter(|&lag| peak(lag))
            .map(|lag| nsdf[lag])
            .fold(f32::NEG_INFINITY, f32::max);
        if !tallest.is_finite() || tallest < min_clarity {
            return None;
        }
        let lag = lags
            .clone()
            .find(|&lag| peak(lag) && nsdf[lag] >= tallest * 0.9)?;
        let clarity = nsdf[lag];

        // ⛔⛔ **The peak between two lags, not the lag it sat on.** McLeod's own
        // paper specifies this and the first cut of this detector skipped it,
        // which was invisible while the only caller fed it 48 kHz — there a bass
        // note is a lag of a thousand samples and one sample of error is a fifth
        // of a cent. ▶ `crate::extract::pitched` runs the same NSDF over a
        // *decimated* band, where the same note is a lag of thirty and one
        // sample of error is **half a semitone**: a bassline came back as
        // 37-40-38 where 36-41-39 was played. A parabola through the peak and
        // its two neighbours recovers the fraction.
        let (before, here, next) = (nsdf[lag - 1], nsdf[lag], nsdf[lag + 1]);
        let curve = before - 2.0 * here + next;
        // ⚠ Guarded: a flat top gives a zero denominator, and the vertex of a
        // straight line is not a number. The bare lag is the right answer there.
        let lag = if curve.abs() > f32::EPSILON {
            lag as f32 + 0.5 * (before - next) / curve
        } else {
            lag as f32
        };
        Some(Period { lag, clarity })
    }
}

/// Whether a detected root should be applied to this lane at all.
///
/// ⛔ **Only the pitched lanes.** `Kit::semitones_for` treats `root_note` as "the
/// note this sample already is", and setting one on a kick makes the drum grid's
/// hand-drawn hits transpose it. A snare has a pitch; it does not have a *root*,
/// and the difference is whether anything should ever move it.
pub fn applies_to(lane: Lane) -> bool {
    matches!(
        lane,
        Lane::Melody | Lane::Counter | Lane::Bass | Lane::Chords | Lane::Sub
    )
}

/// How many windows [`steadiness`] reads across the sample.
///
/// ⚠ **Four, and the number is a trade rather than a preference.** Two cannot tell
/// a glide from one badly-placed window; eight costs eight NSDFs on a UI thread for
/// a measurement whose answer is a yes or a no. Four spans the sample and survives
/// one window landing on a gap.
const WINDOWS: usize = 4;

/// ⛔ Two is the floor, and this is a compile error rather than a comment because
/// the offsets below divide by `WINDOWS - 1`. One window cannot disagree with
/// itself, so a build that set this to 1 would divide by zero *and* be measuring
/// nothing.
const _: () = assert!(WINDOWS >= 2);

/// How far the windows may disagree and still be one note, in semitones.
///
/// ⛔ **A quarter tone.** Vibrato, a bent guitar note and a plucked string's decay
/// all move the pitch by a few tens of cents, and calling those unsteady would flag
/// most of a real sample library. Half a semitone is where a *musical* interval
/// starts, so a sample that crosses it is going somewhere rather than wobbling.
const STEADY_SEMITONES: f32 = 0.5;

/// Whether a sample holds one pitch, or travels (TASK-193A).
///
/// ⚠ `Serialize` for the same reason [`Root`] is: the browser has to be able to
/// *show* a producer that a file is a slide rather than silently treating it as an
/// instrument.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Steadiness {
    /// How many of the [`WINDOWS`] windows resolved to a pitch at all.
    ///
    /// ⚠ Surfaced rather than folded into the verdict: two windows agreeing is a
    /// thinner measurement than four agreeing, and a caller drawing a badge should
    /// be able to say so.
    pub windows: u8,
    /// The semitone spread across those windows.
    ///
    /// ⛔⛔ **`None` MEANS "COULD NOT TELL", AND IT MUST NOT BE READ AS STEADY.**
    /// Fewer than two windows resolved — a short sample, a noisy one, a chord — so
    /// there is no disagreement to measure and no agreement either. Defaulting it
    /// to steady would be the readout-that-lies failure: a slide too short to
    /// measure would be labelled an instrument.
    pub drift_semitones: Option<f32>,
}

impl Steadiness {
    /// `Some(true)` for one held note, `Some(false)` for something moving, `None`
    /// when there was not enough to judge.
    #[must_use]
    pub fn steady(&self) -> Option<bool> {
        self.drift_semitones.map(|drift| drift <= STEADY_SEMITONES)
    }
}

/// Measure whether a one-shot holds its pitch (TASK-193A).
///
/// ⛔ **Reads the same buffer [`detect_root`] does, and answers a different
/// question of it.** `detect_root` says *what note is this*; this says *is it one
/// note*. Both are needed before a sample becomes a playable instrument, and only
/// the first existed.
///
/// ⚠ **The windows are spread across the sample after the attack**, so a percussive
/// front does not count as a pitch change. A sample shorter than two windows gets
/// as many as fit, which is what `windows` reports.
///
/// ⚠ **Semitones, not hertz.** A 10 Hz wobble at 55 Hz is a musical third; at
/// 880 Hz it is inaudible. The whole point is a musical threshold.
#[must_use]
pub fn steadiness(samples: &[f32], sample_rate: u32) -> Steadiness {
    let none = Steadiness {
        windows: 0,
        drift_semitones: None,
    };
    if sample_rate == 0 {
        return none;
    }
    let rate = sample_rate as f32;
    let skip = (SKIP_SECONDS * rate) as usize;
    let take = ((WINDOW_SECONDS * rate) as usize).max(1);
    let Some(body) = samples.get(skip..) else {
        return none;
    };
    // ⛔⛔ **TWO WHOLE WINDOWS, OR THERE IS NOTHING TO COMPARE, AND ONE WINDOW WAS
    // NOT THE RIGHT BOUND.** The first cut required a single window and spread four
    // reads across whatever was left. For a body *exactly* one window long that put
    // all four at offset zero — four identical readings agreeing perfectly, so a
    // half-second slide came back as a held note on a spread of zero. Deduplicating
    // the offsets fixed that one case and left the real one: a body one window plus
    // a millisecond long gives four *distinct* offsets whose windows overlap by
    // 99.8%, which agree just as trivially and are just as much of a lie.
    //
    // ▶ **So the bound is separation, not distinctness.** Two windows' worth of
    // audio is what it takes for the first and last reads to share nothing, and
    // below it the honest answer is that nothing was measured.
    if body.len() < take * 2 {
        return none;
    }

    // Spread across the body: the first window starts at the attack, the last ends
    // at the end. ⚠ The guard above makes `span >= take`, so consecutive offsets are
    // at least a third of a window apart and no two windows are the same read.
    let span = body.len() - take;
    let mut seen: Vec<f32> = Vec::with_capacity(WINDOWS);
    for index in 0..WINDOWS {
        let at = span * index / (WINDOWS - 1);
        let Some(window) = body.get(at..at + take) else {
            continue;
        };
        if let Some(root) = detect_in(window, sample_rate, MIN_HZ, MAX_HZ) {
            // The note and its cents as one number, so a root that sits 45 cents
            // sharp of C and one 45 cents flat of C# are 10 cents apart rather
            // than a semitone.
            seen.push(f32::from(root.note) + f32::from(root.cents) / 100.0);
        }
    }

    let windows = u8::try_from(seen.len()).unwrap_or(u8::MAX);
    if seen.len() < 2 {
        return Steadiness {
            windows,
            drift_semitones: None,
        };
    }
    let lowest = seen.iter().copied().fold(f32::INFINITY, f32::min);
    let highest = seen.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    Steadiness {
        windows,
        drift_semitones: Some(highest - lowest),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `seconds` of a sine at `hz`, plus a click at the front so the skip is
    /// doing something.
    fn sine(hz: f32, rate: u32, seconds: f32) -> Vec<f32> {
        let n = (rate as f32 * seconds) as usize;
        let mut out: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * hz * i as f32 / rate as f32).sin())
            .collect();
        for sample in out.iter_mut().take(rate as usize / 100) {
            *sample = 1.0;
        }
        out
    }

    /// `seconds` of a sine sweeping from `from` to `to`, with the same front click
    /// [`sine`] uses so the two are comparable.
    fn glide(from: f32, to: f32, rate: u32, seconds: f32) -> Vec<f32> {
        let n = (rate as f32 * seconds) as usize;
        let mut phase = 0.0f32;
        let mut out: Vec<f32> = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f32 / n as f32;
            // Linear in semitones rather than in hertz, because that is what a
            // pitch slide is and it keeps the sweep even across the span.
            let hz = from * (to / from).powf(t);
            phase += 2.0 * std::f32::consts::PI * hz / rate as f32;
            out.push(phase.sin());
        }
        for sample in out.iter_mut().take(rate as usize / 100) {
            *sample = 1.0;
        }
        out
    }

    /// ⛔⛔ **THE VERIFY LINE OF TASK-193A, BOTH HALVES IN ONE TEST BECAUSE THE
    /// CLAIM IS A COMPARISON.** A steady tone and a glide over the same span, at
    /// the same clarity, must come back different — that is the whole measurement.
    /// Asserting the steady half alone would pass on a function that always said
    /// "steady".
    #[test]
    fn a_held_note_is_steady_and_a_glide_over_the_same_span_is_not() {
        let rate = 48_000;
        let held = sine(220.0, rate, 2.5);
        let sliding = glide(220.0, 440.0, rate, 2.5);

        let held_root = detect_root(&held, rate).expect("a sine has a root");
        let sliding_root = detect_root(&sliding, rate).expect("a glide reads as pitched");
        // ▶ The premise of the task: a glide is *confidently* pitched, which is
        // exactly why clarity cannot be the test. If this ever fails, the test
        // below stops proving anything.
        assert!(
            sliding_root.clarity > 0.6,
            "the glide read as unclear ({}), so this test is not measuring what it claims",
            sliding_root.clarity
        );
        assert!(held_root.clarity > 0.6, "the held note read as unclear");

        let held = steadiness(&held, rate);
        let sliding = steadiness(&sliding, rate);
        assert_eq!(held.steady(), Some(true), "held: {held:?}");
        assert_eq!(sliding.steady(), Some(false), "sliding: {sliding:?}");
        // An octave over the span, so the spread should be most of one.
        let drift = sliding.drift_semitones.expect("the glide resolved");
        assert!(drift > 6.0, "the glide only drifted {drift} semitones");
    }

    #[test]
    fn a_sample_too_short_to_judge_says_so_rather_than_claiming_steady() {
        // ⛔ The failure this pins: `None` must never be read as steady. A 100 ms
        // pluck cannot hold two half-second windows, and labelling it an
        // instrument on no measurement is the readout that lies.
        let rate = 48_000;
        let brief = sine(220.0, rate, 0.1);
        let measured = steadiness(&brief, rate);
        assert_eq!(measured.drift_semitones, None, "{measured:?}");
        assert_eq!(measured.steady(), None);
    }

    /// ⛔⛔ **LESS THAN TWO WINDOWS OF AUDIO MUST NOT REPORT STEADY, AND GETTING
    /// THIS BOUND RIGHT TOOK TWO ATTEMPTS.** A held note is used deliberately: a
    /// glide this short is not periodic enough for *any* window to resolve, so it
    /// would answer `None` by the wrong route and pass with the guard deleted. A
    /// steady tone resolves, so the `None` can only come from refusing to compare
    /// reads that overlap.
    #[test]
    fn less_than_two_windows_cannot_disagree_with_itself() {
        let rate = 48_000;
        // Comfortably over one window and comfortably under two.
        let held = sine(220.0, rate, SKIP_SECONDS + WINDOW_SECONDS * 1.5);
        let measured = steadiness(&held, rate);
        assert_eq!(
            measured.drift_semitones, None,
            "overlapping reads were counted as agreement: {measured:?}"
        );
        assert_eq!(measured.steady(), None);

        // ▶ And the same tone with room for two separated windows *does* resolve,
        // which is what stops the assertion above passing on a function that always
        // answers `None`.
        let longer = sine(220.0, rate, SKIP_SECONDS + WINDOW_SECONDS * 2.5);
        let measured = steadiness(&longer, rate);
        assert_eq!(measured.steady(), Some(true), "{measured:?}");
    }

    #[test]
    fn silence_and_a_zero_rate_are_answered_rather_than_panicking() {
        assert_eq!(steadiness(&[], 48_000).windows, 0);
        assert_eq!(steadiness(&[0.0; 48_000], 0).windows, 0);
        // Noise is not periodic, so no window resolves and there is nothing to say.
        //
        // ⛔⛔ **LONG ENOUGH TO REACH THE MEASUREMENT, AND GENUINELY APERIODIC — THE
        // FIRST TWO VERSIONS OF THIS FIXTURE WERE NEITHER.** At one second it sat
        // under the two-window bound, so it answered `None` because nothing was
        // measured rather than because the hiss has no pitch: it would have passed
        // against a sine. And `(i * a + c) % m` is a *linear function of the index*,
        // which is a sawtooth with an exact period — NSDF found its pitch and called
        // the hiss a steady note. Noise has to be iterated from a state, not computed
        // from a position.
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let hiss: Vec<f32> = (0..48_000 * 3)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 40) as f32 / 8_192.0 - 1.0
            })
            .collect();
        assert_eq!(steadiness(&hiss, 48_000).steady(), None);
        // ▶ The guard on the guard: three seconds of a *held note* does resolve, so
        // the assertion above is about the hiss and not about the length.
        assert_eq!(
            steadiness(&sine(220.0, 48_000, 3.0), 48_000).steady(),
            Some(true)
        );
    }

    #[test]
    fn a_sine_is_detected_as_the_note_it_is() {
        // A440 is MIDI 69 by definition, which makes it the one case with no
        // arithmetic to argue about.
        let root = detect_root(&sine(440.0, 48_000, 1.0), 48_000).expect("a sine has a pitch");
        assert_eq!(root.note, 69);
        assert!(root.cents.abs() <= 5, "{} cents off", root.cents);
        assert!(root.clarity > 0.9, "clarity was {}", root.clarity);
    }

    #[test]
    fn the_octave_below_is_not_the_answer() {
        // ⛔⛔ **The failure mode this detector exists to avoid.** A correlation
        // repeats at every multiple of the true period, so taking the tallest
        // peak answers an octave — or two — down, and a bass one-shot detected
        // an octave low is transposed an octave high on every note.
        for (hz, midi) in [(55.0, 33), (110.0, 45), (220.0, 57), (880.0, 81)] {
            let root = detect_root(&sine(hz, 48_000, 1.0), 48_000)
                .unwrap_or_else(|| panic!("{hz} Hz must be detected"));
            assert_eq!(root.note, midi, "{hz} Hz came back as MIDI {}", root.note);
        }
    }

    #[test]
    fn a_note_between_two_is_reported_with_the_cents_rather_than_rounded_away() {
        // 40 cents sharp of A440. A producer whose bass sits here wants to be
        // told, not to read "it is an A".
        let sharp = 440.0 * 2f32.powf(0.40 / 12.0);
        let root = detect_root(&sine(sharp, 48_000, 1.0), 48_000).expect("still a pitch");
        assert_eq!(root.note, 69);
        assert!(root.cents >= 30, "{} cents", root.cents);
    }

    #[test]
    fn noise_and_silence_are_answered_with_nothing_rather_than_a_guess() {
        // ⛔ A wrong root is worse than none: none plays the sample as it was
        // sampled, which is at least the sound the producer chose.
        assert_eq!(detect_root(&[0.0; 48_000], 48_000), None);

        // Deterministic pseudo-noise — no clock, no rand, so the test cannot
        // flake on the machine that runs it.
        let mut state = 0x_D1CE_u32;
        let noise: Vec<f32> = (0..48_000)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 8) as f32 / f32::from(u16::MAX) % 2.0 - 1.0
            })
            .collect();
        let found = detect_root(&noise, 48_000);
        assert!(
            found.is_none_or(|root| root.clarity < 0.9),
            "noise came back as a confident pitch: {found:?}"
        );
    }

    #[test]
    fn a_buffer_too_short_to_hold_a_period_is_refused_rather_than_read_past() {
        assert_eq!(detect_root(&[0.1, 0.2, 0.3], 48_000), None);
        assert_eq!(detect_root(&sine(440.0, 48_000, 1.0), 0), None);
    }

    /// ⛔ [`detect_in`] as it was before [`Tracker`] (`shared-v21`), kept
    /// verbatim as the reference the tracker is held to.
    fn reference_detect_in(
        window: &[f32],
        sample_rate: u32,
        min_hz: f32,
        max_hz: f32,
    ) -> Option<Root> {
        if sample_rate == 0 || !min_hz.is_finite() || min_hz <= 0.0 || max_hz <= min_hz {
            return None;
        }
        let rate = sample_rate as f32;
        let min_lag = (rate / max_hz).floor().max(2.0) as usize;
        let max_lag = (rate / min_hz).ceil() as usize;
        if window.len() < min_lag * 2 + 2 {
            return None;
        }
        let max_lag = max_lag.min(window.len() / 2);
        if max_lag <= min_lag {
            return None;
        }
        let nsdf: Vec<f32> = (0..=max_lag)
            .map(|lag| {
                let mut correlation = 0.0_f64;
                let mut energy = 0.0_f64;
                for i in 0..window.len() - lag {
                    let a = f64::from(window[i]);
                    let b = f64::from(window[i + lag]);
                    correlation += a * b;
                    energy += a * a + b * b;
                }
                if energy > 0.0 {
                    (2.0 * correlation / energy) as f32
                } else {
                    0.0
                }
            })
            .collect();
        let after = nsdf.iter().position(|value| *value < 0.0)?;
        let mut peaks: Vec<(usize, f32)> = Vec::new();
        for lag in (after.max(min_lag) + 1)..max_lag {
            if nsdf[lag] > nsdf[lag - 1] && nsdf[lag] >= nsdf[lag + 1] {
                peaks.push((lag, nsdf[lag]));
            }
        }
        let tallest = peaks
            .iter()
            .map(|(_, value)| *value)
            .fold(f32::NEG_INFINITY, f32::max);
        if !tallest.is_finite() || tallest < MIN_CLARITY {
            return None;
        }
        let (lag, clarity) = peaks
            .into_iter()
            .find(|(_, value)| *value >= tallest * 0.9)?;
        let lag = {
            let (before, here, after) = (nsdf[lag - 1], nsdf[lag], nsdf[lag + 1]);
            let curve = before - 2.0 * here + after;
            if curve.abs() > f32::EPSILON {
                lag as f32 + 0.5 * (before - after) / curve
            } else {
                lag as f32
            }
        };
        let hz = rate / lag;
        if !(min_hz..=max_hz).contains(&hz) {
            return None;
        }
        let midi = 69.0 + 12.0 * (hz / 440.0).log2();
        let note = midi.round();
        if !(0.0..=127.0).contains(&note) {
            return None;
        }
        Some(Root {
            note: note as u8,
            cents: ((midi - note) * 100.0).round().clamp(-50.0, 50.0) as i8,
            clarity: clarity.clamp(0.0, 1.0),
        })
    }

    /// ⛔⛔ `shared-v22`: [`detect_in`] runs on [`Tracker`] now and answers what
    /// it always answered — sines, glides, a two-note chord, noise, silence and
    /// windows too short, across bands, compared field for field (the clarity's
    /// bits too). Watched failing with the tracker's 90 % rule at 85 %.
    #[test]
    fn detect_in_answers_what_it_did_before_the_tracker() {
        let rate = 48_000;
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let hiss: Vec<f32> = (0..24_000)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 40) as f32 / 8_192.0 - 1.0
            })
            .collect();
        let chord: Vec<f32> = sine(220.0, rate, 0.5)
            .iter()
            .zip(sine(277.18, rate, 0.5))
            .map(|(a, b)| a + b)
            .collect();
        let signals = [
            sine(55.0, rate, 0.5),
            sine(110.0, rate, 0.5),
            sine(233.3, rate, 0.5),
            sine(440.0 * 2f32.powf(0.4 / 12.0), rate, 0.5),
            sine(1_175.0, rate, 0.5),
            glide(150.0, 600.0, rate, 0.5),
            chord,
            hiss,
            vec![0.0; 24_000],
            vec![0.3; 7],
        ];
        let bands = [
            (27.5, 2_000.0),
            (60.0, 1_200.0),
            (40.0, 250.0),
            (300.0, 900.0),
        ];
        let mut compared = 0;
        for signal in &signals {
            for start in [0, 333, 4_100] {
                for len in [64, 900, 2_048, 6_000] {
                    let Some(window) = signal.get(start..(start + len).min(signal.len())) else {
                        continue;
                    };
                    for (low, high) in bands {
                        let new = detect_in(window, rate, low, high);
                        let old = reference_detect_in(window, rate, low, high);
                        assert_eq!(
                            new.map(|r| (r.note, r.cents, r.clarity.to_bits())),
                            old.map(|r| (r.note, r.cents, r.clarity.to_bits())),
                            "{start}+{len} in {low}-{high} Hz"
                        );
                        compared += usize::from(old.is_some());
                    }
                }
            }
        }
        assert!(compared > 40, "only {compared} windows found a pitch");
    }

    /// One tracker asked window after window — longer, shorter, different
    /// bands — answers exactly as a fresh one each time: nothing it kept from
    /// the last window leaks into the next.
    #[test]
    fn a_tracker_keeps_nothing_from_the_last_window() {
        let rate = 48_000.0;
        let mut kept = Tracker::new(800);
        let windows = [
            sine(110.0, 48_000, 0.1),
            sine(330.0, 48_000, 0.03),
            glide(200.0, 260.0, 48_000, 0.08),
            vec![0.0; 1_600],
            sine(95.0, 48_000, 0.05),
        ];
        for window in &windows {
            for (min_hz, max_hz) in [(60.0_f32, 1_200.0_f32), (80.0, 400.0)] {
                let (min_lag, max_lag) = ((rate / max_hz) as usize, (rate / min_hz) as usize);
                let again = kept.period(window, min_lag, max_lag, 0.5);
                let fresh = Tracker::new(800).period(window, min_lag, max_lag, 0.5);
                assert_eq!(again, fresh);
            }
        }
        // ⚠ A band wider than the tracker is held to the tracker: no read past
        // its table.
        assert!(Tracker::new(100)
            .period(&sine(55.0, 48_000, 0.2), 10, 5_000, 0.5)
            .is_none_or(|p| p.lag <= 100.0));
        // A sine's period, to a fraction of a sample.
        let period = kept
            .period(&tone(200.0, 2_400), 40, 800, 0.5)
            .expect("a sine has a period");
        assert!((period.lag - 240.0).abs() < 0.05, "{period:?}");
        assert!(period.clarity > 0.95, "{period:?}");
    }

    /// `n` samples of a sine at `hz` and 48 kHz, with no click in front.
    fn tone(hz: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * hz * i as f32 / 48_000.0).sin())
            .collect()
    }

    #[test]
    fn nsdf_at_is_one_at_lag_zero_and_tells_a_period_from_half_of_one() {
        let x = tone(200.0, 2_400);
        assert!((nsdf_at(&x, 0) - 1.0).abs() < 1e-6);
        assert!(nsdf_at(&x, 240) > 0.95, "one period along");
        assert!(nsdf_at(&x, 120) < -0.95, "half a period along");
        assert_eq!(nsdf_at(&[0.0; 64], 3), 0.0, "silence");
        assert_eq!(nsdf_at(&x[..10], 20), 0.0, "a lag the window cannot hold");
    }

    #[test]
    fn only_the_pitched_lanes_take_a_root() {
        // ⛔ Setting one on a kick makes the drum grid's hand-drawn hits
        // transpose it — a snare has a pitch, it does not have a root.
        assert!(applies_to(Lane::Bass));
        assert!(applies_to(Lane::Melody));
        assert!(applies_to(Lane::Sub));
        assert!(!applies_to(Lane::Kick));
        assert!(!applies_to(Lane::Snare));
        assert!(!applies_to(Lane::ClosedHat));
    }
}
