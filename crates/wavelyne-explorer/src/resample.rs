//! ⛔ **A 44.1 kHz file in a 48 kHz session** — carried from TASK-053A.
//!
//! ⛔ **Until this existed, a file whose rate was not the session's played at
//! the wrong speed and the wrong pitch**, silently. A 44.1 kHz sample in a
//! 48 kHz session came out about 1.5 semitones sharp and 8.8 % short — which
//! sounds like a producer's own mistake rather than like a bug, and is the
//! worst kind of defect a DAW can have.
//!
//! # Why this is written here rather than taken from a crate
//!
//! ⚠ The roadmap names `rubato`, and it is a good crate. It is not the right
//! shape for this caller: every resampler in it is **stateful and streaming**,
//! and [`crate::stream::Source::read_at`] is **random access** — a producer
//! dragging the playhead seeks, and a comp seam reads two places in the same
//! file in one pass. A streaming resampler behind a random-access read means
//! resetting the filter on every seek, which is both a dropout and a class of
//! bug that only appears when somebody scrubs.
//!
//! ⛔ **So this is stateless: the value at an output frame depends only on the
//! source frames around it.** Any read of any span gives the same samples as
//! any other read covering it, which is what makes seeking free and a
//! crossfade's two reads agree.
//!
//! # What it is
//!
//! A **polyphase windowed-sinc interpolator**. The ideal reconstruction filter
//! is a sinc; a finite one has to be windowed, and Blackman is the usual choice
//! for its stopband. ⛔ **The cutoff moves with the ratio**: resampling *down*
//! must filter to the NEW Nyquist before it decimates, or everything above it
//! folds back into the audible band as inharmonic tones that no amount of later
//! processing can take out.
//!
//! ⚠ **Allocation-free per read.** The table is built once when a source is
//! opened; running it is a multiply-accumulate per tap.

/// How many taps the kernel has.
///
/// ⚠ 32 is the usual quality/cost trade for a windowed sinc: the transition
/// band is narrow enough that the guard below is inaudible, and it is 32
/// multiply-accumulates per output sample per channel — which happens on the
/// worker, never on the audio thread.
pub const TAPS: usize = 32;

/// How many sub-sample positions the table holds.
///
/// ⚠ The output rarely lands on a source frame, so the kernel is needed at
/// arbitrary fractions. 128 quantised phases plus linear interpolation between
/// them is far below the noise floor of any converter; a table fine enough to
/// skip the interpolation would be 128 times larger for nothing.
pub const PHASES: usize = 128;

/// ⛔ **How far the cutoff sits below the new Nyquist when resampling down.**
///
/// ⚠ A brick wall exactly at Nyquist needs an infinite filter. Backing off a
/// little is what lets 32 taps have a real stopband — the cost is the top
/// ~1 kHz of a 48 → 44.1 conversion rolling off slightly, which is inaudible;
/// the alternative is aliasing, which is not.
const GUARD: f64 = 0.92;

/// ⛔ **The largest rate change this will do.**
///
/// ⚠ A bound because the rate comes out of a file header, which is untrusted:
/// a `.wav` claiming 1 Hz against a 48 kHz session would otherwise ask for
/// forty-eight thousand source frames per output frame.
pub const MAX_RATIO: f64 = 32.0;

/// ⛔ **A rate change, as a filter.**
#[derive(Debug, Clone)]
pub struct Resampler {
    /// Source frames per output frame. ⚠ Above 1 when the file is the faster.
    ratio: f64,
    /// `PHASES * TAPS`, phase-major.
    table: Vec<f32>,
}

impl Resampler {
    /// ⛔ **Builds the filter for one rate change**, or `None` when there is
    /// none to make.
    ///
    /// ⚠ `None` for equal rates is the whole point: the overwhelmingly common
    /// case must cost nothing at all, not a kernel whose taps happen to be a
    /// delta function.
    #[must_use]
    pub fn new(source_rate: u32, target_rate: u32) -> Option<Self> {
        if source_rate == 0 || target_rate == 0 || source_rate == target_rate {
            return None;
        }
        let ratio = f64::from(source_rate) / f64::from(target_rate);
        if !(1.0 / MAX_RATIO..=MAX_RATIO).contains(&ratio) {
            return None;
        }

        // ⛔ **Filter to the LOWER of the two Nyquists.** Going up, the source's
        // own band is already inside the target's and the sinc reconstructs it;
        // going down, everything above the new Nyquist must be removed BEFORE
        // it is decimated or it folds back as inharmonic tones.
        let cutoff = if ratio > 1.0 { GUARD / ratio } else { 1.0 };
        let half = (TAPS / 2) as isize;

        let mut table = vec![0.0_f32; PHASES * TAPS];
        for phase in 0..PHASES {
            #[allow(clippy::cast_precision_loss)]
            let frac = phase as f64 / PHASES as f64;
            for tap in 0..TAPS {
                // ⚠ The tap's distance from the output position, in source
                // frames. `tap - half + 1` is its index relative to the frame
                // the output landed just after.
                let at = (tap as isize - half + 1) as f64 - frac;
                let value = sinc(cutoff * at) * cutoff * blackman(at, f64::from(half as i32));
                #[allow(clippy::cast_possible_truncation)]
                {
                    table[phase * TAPS + tap] = value as f32;
                }
            }
        }
        Some(Self { ratio, table })
    }

    /// Source frames per output frame.
    #[must_use]
    pub fn ratio(&self) -> f64 {
        self.ratio
    }

    /// ⛔ **Which source frame an output frame reads around**, and how far past
    /// it.
    ///
    /// ⚠ Exposed because the caller has to decide which source frames to read
    /// before it can hand them here — and computing that twice, in two places,
    /// is two chances to be one frame out.
    #[must_use]
    pub fn source_at(&self, out_frame: u64) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        {
            out_frame as f64 * self.ratio
        }
    }

    /// ⛔ **The first source frame needed for an output span.**
    ///
    /// ⚠ Signed: the very start of a file needs frames *before* it, which are
    /// silence. A caller that clamped this to zero would shift the first thirty
    /// output frames of every source by up to half a kernel.
    #[must_use]
    pub fn first_source_frame(&self, out_frame: u64) -> i64 {
        #[allow(clippy::cast_possible_truncation)]
        let at = self.source_at(out_frame).floor() as i64;
        at - (TAPS as i64 / 2) + 1
    }

    /// How many source frames an output span of `out_frames` needs.
    #[must_use]
    pub fn source_span(&self, out_frame: u64, out_frames: usize) -> usize {
        if out_frames == 0 {
            return 0;
        }
        let first = self.first_source_frame(out_frame);
        #[allow(clippy::cast_possible_truncation)]
        let last = self
            .source_at(out_frame.saturating_add(out_frames as u64 - 1))
            .floor() as i64
            + TAPS as i64 / 2;
        usize::try_from(last - first + 1).unwrap_or(0)
    }

    /// ⛔ **The largest output span whose source frames fit in `room`.**
    ///
    /// ⚠ At least one, so a caller in a loop always makes progress — a
    /// zero-length pass would be a worker spinning without filling anything.
    #[must_use]
    pub fn out_frames_within(&self, room: usize) -> usize {
        let usable = room.saturating_sub(TAPS + 1);
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let fits = (usable as f64 / self.ratio) as usize;
        fits.max(1)
    }

    /// ⛔ **Resamples one span.**
    ///
    /// `input` is interleaved source frames starting at `first_source_frame`
    /// (which the caller got from [`Self::first_source_frame`], having written
    /// silence for any part of it that is before the file begins). `out` is
    /// interleaved output frames starting at `out_frame`.
    ///
    /// ⚠ Nothing here allocates.
    pub fn run(
        &self,
        input: &[f32],
        first_source: i64,
        channels: usize,
        out_frame: u64,
        out: &mut [f32],
    ) {
        if channels == 0 {
            return;
        }
        let have = input.len() / channels;
        for (index, chunk) in out.chunks_exact_mut(channels).enumerate() {
            #[allow(clippy::cast_possible_truncation)]
            let position = self.source_at(out_frame.saturating_add(index as u64));
            let whole = position.floor();
            #[allow(clippy::cast_possible_truncation)]
            let base = whole as i64;
            let frac = position - whole;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let phase = ((frac * PHASES as f64) as usize).min(PHASES - 1);
            // ⚠ **Interpolated between two phases**, so the quantisation of the
            // table is not itself a source of noise. The last phase leans on
            // the first of the next source frame, which is the same kernel one
            // tap along — so it wraps onto itself rather than off the end.
            let blend = (frac * PHASES as f64) - phase as f64;
            let next = (phase + 1) % PHASES;
            let shift = usize::from(phase + 1 == PHASES);

            let start = base - (TAPS as i64 / 2) + 1 - first_source;
            for (channel, slot) in chunk.iter_mut().enumerate() {
                let mut sum = 0.0_f32;
                for tap in 0..TAPS {
                    let at = start + tap as i64;
                    // ⚠ Outside the span is silence: before the file begins,
                    // and past where it ends.
                    let Ok(at) = usize::try_from(at) else {
                        continue;
                    };
                    if at >= have {
                        continue;
                    }
                    let sample = input[at * channels + channel];
                    let here = self.table[phase * TAPS + tap];
                    // ⚠ The next phase's tap for the same source frame is one
                    // tap earlier in the table when the phase wraps.
                    let there = if shift == 1 {
                        if tap == 0 {
                            0.0
                        } else {
                            self.table[next * TAPS + tap - 1]
                        }
                    } else {
                        self.table[next * TAPS + tap]
                    };
                    #[allow(clippy::cast_possible_truncation)]
                    let weight = here + (there - here) * blend as f32;
                    sum += sample * weight;
                }
                *slot = sum;
            }
        }
    }
}

/// The normalised sinc, `sin(pi x) / (pi x)`, and 1 at the origin.
fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-9 {
        return 1.0;
    }
    let pi_x = std::f64::consts::PI * x;
    pi_x.sin() / pi_x
}

/// The Blackman window over `[-half, half]`, and zero outside it.
fn blackman(x: f64, half: f64) -> f64 {
    if x.abs() > half {
        return 0.0;
    }
    let t = (x + half) / (2.0 * half);
    let tau = std::f64::consts::TAU;
    0.42 - 0.5 * (tau * t).cos() + 0.08 * (2.0 * tau * t).cos()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sine at `hz`, `frames` long, at `rate`, mono.
    fn sine(hz: f64, rate: u32, frames: usize) -> Vec<f32> {
        (0..frames)
            .map(|index| {
                #[allow(clippy::cast_precision_loss)]
                let t = index as f64 / f64::from(rate);
                #[allow(clippy::cast_possible_truncation)]
                {
                    (std::f64::consts::TAU * hz * t).sin() as f32
                }
            })
            .collect()
    }

    /// The dominant frequency of a signal, by counting rising zero crossings.
    ///
    /// ⚠ Over the middle of the buffer only: the ends of a resampled span are
    /// where the kernel runs off the edge into silence.
    fn frequency_of(signal: &[f32], rate: u32) -> f64 {
        let from = signal.len() / 4;
        let to = signal.len() * 3 / 4;
        let window = &signal[from..to];
        let mut crossings = 0;
        let mut first = None;
        let mut last = 0;
        for at in 1..window.len() {
            if window[at - 1] <= 0.0 && window[at] > 0.0 {
                if first.is_none() {
                    first = Some(at);
                }
                last = at;
                crossings += 1;
            }
        }
        let Some(first) = first else { return 0.0 };
        if crossings < 2 {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        {
            (crossings - 1) as f64 * f64::from(rate) / (last - first) as f64
        }
    }

    /// Resamples a whole mono buffer in one pass.
    fn convert(input: &[f32], from: u32, to: u32) -> Vec<f32> {
        let resampler = Resampler::new(from, to).expect("a real rate change");
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let out_frames = (input.len() as f64 / resampler.ratio()) as usize;
        let first = resampler.first_source_frame(0);
        // ⚠ The kernel reaches before the first frame; that part is silence.
        let mut span = vec![0.0_f32; resampler.source_span(0, out_frames)];
        for (at, slot) in span.iter_mut().enumerate() {
            #[allow(clippy::cast_possible_wrap)]
            let source = first + at as i64;
            if let Ok(source) = usize::try_from(source) {
                if source < input.len() {
                    *slot = input[source];
                }
            }
        }
        let mut out = vec![0.0_f32; out_frames];
        resampler.run(&span, first, 1, 0, &mut out);
        out
    }

    #[test]
    fn equal_rates_need_no_filter_at_all() {
        // ⛔ The overwhelmingly common case must cost nothing. A kernel whose
        // taps happen to be a delta function is still 32 multiplies a sample.
        assert!(Resampler::new(48_000, 48_000).is_none());
        assert!(Resampler::new(0, 48_000).is_none());
        assert!(Resampler::new(48_000, 0).is_none());
    }

    #[test]
    fn a_rate_a_hostile_header_could_claim_is_refused() {
        // ⚠ The rate comes out of a file header, which is untrusted. A `.wav`
        // claiming 1 Hz against a 48 kHz session would ask for forty-eight
        // thousand source frames per output frame.
        assert!(Resampler::new(1, 48_000).is_none());
        assert!(Resampler::new(48_000_000, 48_000).is_none());
    }

    #[test]
    fn a_tone_keeps_its_pitch_going_up() {
        // ⛔ **The whole feature, as a producer hears it.** A 44.1 kHz file in a
        // 48 kHz session played about 1.5 semitones sharp before this existed.
        let input = sine(1_000.0, 44_100, 44_100);
        let out = convert(&input, 44_100, 48_000);
        let heard = frequency_of(&out, 48_000);
        assert!(
            (heard - 1_000.0).abs() < 5.0,
            "1 kHz came out at {heard} Hz"
        );
    }

    #[test]
    fn a_tone_keeps_its_pitch_going_down() {
        let input = sine(1_000.0, 48_000, 48_000);
        let out = convert(&input, 48_000, 44_100);
        let heard = frequency_of(&out, 44_100);
        assert!(
            (heard - 1_000.0).abs() < 5.0,
            "1 kHz came out at {heard} Hz"
        );
    }

    #[test]
    fn a_tone_keeps_its_level() {
        // ⚠ A resampler that halved everything would keep the pitch and be
        // just as wrong. The middle of the span, away from the edges where the
        // kernel runs into silence.
        let input = sine(1_000.0, 44_100, 44_100);
        let out = convert(&input, 44_100, 48_000);
        let middle = &out[out.len() / 4..out.len() * 3 / 4];
        let peak = middle.iter().fold(0.0_f32, |top, x| top.max(x.abs()));
        assert!((peak - 1.0).abs() < 0.02, "the level moved to {peak}");
    }

    #[test]
    fn the_length_is_the_length_the_rates_ask_for() {
        // ⚠ One second is one second. A conversion that got this wrong would
        // put every clip after it in the wrong place.
        let input = sine(440.0, 44_100, 44_100);
        let out = convert(&input, 44_100, 48_000);
        assert!(
            (out.len() as i64 - 48_000).abs() < 2,
            "one second became {} frames",
            out.len()
        );
    }

    #[test]
    fn nothing_above_the_new_nyquist_survives_a_downward_conversion() {
        // ⛔ **The one that is inaudible until it is not.** A tone above the
        // target's Nyquist must be FILTERED OUT, never folded back — aliasing
        // is inharmonic and nothing downstream can remove it. 20 kHz into a
        // 32 kHz session would otherwise appear at 12 kHz, in the middle of
        // everything a producer can hear.
        let input = sine(20_000.0, 48_000, 48_000);
        let out = convert(&input, 48_000, 32_000);
        let middle = &out[out.len() / 4..out.len() * 3 / 4];
        let peak = middle.iter().fold(0.0_f32, |top, x| top.max(x.abs()));
        assert!(peak < 0.05, "an alias came through at {peak}");
    }

    #[test]
    fn a_tone_well_inside_the_band_is_not_filtered_away() {
        // ⚠ The other half: a guard that removed everything would pass the
        // test above and be useless.
        let input = sine(1_000.0, 48_000, 48_000);
        let out = convert(&input, 48_000, 32_000);
        let middle = &out[out.len() / 4..out.len() * 3 / 4];
        let peak = middle.iter().fold(0.0_f32, |top, x| top.max(x.abs()));
        assert!(peak > 0.9, "a 1 kHz tone came out at {peak}");
        //  **And not LOUDER.** The kernel carries the cutoff as its own gain;
        // without that, every downward conversion is boosted by the ratio — which
        // keeps the pitch, passes every other test here, and clips.
        assert!(peak < 1.05, "a 1 kHz tone came out at {peak}");
    }

    #[test]
    fn silence_in_is_silence_out() {
        let out = convert(&vec![0.0; 4_800], 44_100, 48_000);
        assert!(out.iter().all(|x| x.abs() < 1e-6));
    }

    #[test]
    fn reading_a_span_twice_gives_the_same_samples() {
        // ⛔ **Statelessness, which is why this is not a streaming resampler.**
        // A producer dragging the playhead seeks, and a comp seam reads two
        // places in one file in one pass. Both depend on this.
        let input = sine(700.0, 44_100, 44_100);
        let resampler = Resampler::new(44_100, 48_000).expect("a real rate change");
        let mut first = vec![0.0_f32; 512];
        let mut again = vec![0.0_f32; 512];
        for out in [&mut first, &mut again] {
            let from = resampler.first_source_frame(10_000);
            let mut span = vec![0.0_f32; resampler.source_span(10_000, 512)];
            for (at, slot) in span.iter_mut().enumerate() {
                #[allow(clippy::cast_possible_wrap)]
                let source = from + at as i64;
                if let Ok(source) = usize::try_from(source) {
                    if source < input.len() {
                        *slot = input[source];
                    }
                }
            }
            resampler.run(&span, from, 1, 10_000, out);
        }
        assert_eq!(first, again);
    }

    #[test]
    fn the_channels_do_not_bleed_into_each_other() {
        // ⚠ An interleaved buffer resampled as if it were mono would mix the
        // two channels together AND halve the pitch — and would still look
        // like audio.
        let resampler = Resampler::new(44_100, 48_000).expect("a real rate change");
        let from = resampler.first_source_frame(0);
        let span_frames = resampler.source_span(0, 256);
        let mut span = vec![0.0_f32; span_frames * 2];
        for frame in 0..span_frames {
            span[frame * 2] = 1.0;
            span[frame * 2 + 1] = -1.0;
        }
        let mut out = vec![0.0_f32; 256 * 2];
        resampler.run(&span, from, 2, 0, &mut out);
        // ⚠ The middle, away from the edges where the span runs into silence.
        for frame in 64..192 {
            assert!(out[frame * 2] > 0.9, "the left channel changed sign");
            assert!(out[frame * 2 + 1] < -0.9, "the right channel changed sign");
        }
    }

    #[test]
    fn a_span_is_never_asked_for_more_room_than_there_is() {
        // ⚠ The caller reads into a fixed scratch, so the resampler has to say
        // how much output that scratch can carry — and never zero, or a worker
        // in a loop makes no progress.
        let up = Resampler::new(96_000, 48_000).expect("a real rate change");
        assert!(up.source_span(0, up.out_frames_within(8_192)) <= 8_192);
        let down = Resampler::new(44_100, 48_000).expect("a real rate change");
        assert!(down.source_span(0, down.out_frames_within(8_192)) <= 8_192);
        assert!(down.out_frames_within(0) >= 1);
    }
}
