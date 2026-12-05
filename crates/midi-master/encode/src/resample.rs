//! Band-limited sample-rate conversion (TASK-053).
//!
//! ⚠ **Moved here from MIDI Master's `plugin/src/audio/resample.rs`, unchanged
//! (Unloop TASK-059, `shared-v2`)**, because [`crate::encode`] is the door every
//! file goes through and it cannot resample without this. MIDI Master's
//! `crate::audio::resample` re-exports [`to_rate`], so its loader reads the same.
//! The notes below name MIDI Master's sampler; they are the reason the filter
//! was chosen and they stay true for any caller.
//!
//! ⛔⛔ **This never runs on the audio thread, and it structurally cannot.**
//! `rubato` is a *block* resampler: it allocates, it holds internal filter state
//! sized at construction, and it processes in chunks — every one of which is
//! forbidden inside `process`. It runs on the loader thread that already decodes
//! a producer's one-shot, and what reaches the audio thread is a finished
//! buffer, exactly as MIDI Master's `audio::import` already promises.
//!
//! ## What this fixes, and what it deliberately does not
//!
//! MIDI Master's `audio::sampler` reads a pad with **linear interpolation** at
//! `pad.sample_rate / device_rate`. The shipped kit is 44.1 kHz and a device
//! usually is not, so until now *every hit of every pad* played through a
//! permanent linear resample — audible on hats and on anything with air in it,
//! and paid on every note forever. Converting once, here, with a windowed-sinc
//! filter means that ratio becomes exactly 1.0 and the interpolator has nothing
//! left to do on an unpitched pad.
//!
//! ⚠ **The per-note pitch shift is still linear, on purpose.** Transposing a
//! melody one-shot to the note being played is a different ratio per voice per
//! note; a band-limited resampler cannot produce that on the callback. Linear is
//! the "linear fallback" the roadmap names, and it is now fed a correctly-rated
//! source rather than compounding two errors.

use rubato::{
    Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
};

/// Ratios beyond this are refused rather than filtered.
///
/// ⛔ A bound because the rate comes from a decoded file and from a device, and
/// neither is ours. 8× covers every real pairing — 8 kHz voice memo into a
/// 192 kHz interface is 24×, and that is not a sample anybody is playing a kit
/// with — while stopping an absurd header from asking for a filter the size of
/// the buffer.
const MAX_RATIO: f64 = 8.0;

/// The chunk the resampler is built around.
///
/// Any size works; this one keeps the filter state small while still giving the
/// sinc window enough to chew on. It has no relationship to the host's buffer
/// size, because none of this happens near the host's buffer.
const CHUNK: usize = 1024;

/// The filter's length in input frames. 256 taps is the quality end of what is
/// sensible offline; the cost is paid once per file rather than per note.
const SINC_LEN: usize = 256;

/// How finely the filter's table is sampled between two input frames — and,
/// through that, the one part of `SincFixedIn`'s timing that cannot be
/// cancelled exactly (see [`alignment`]).
const OVERSAMPLING: usize = 256;

/// How many frames `frames` input frames become at the new rate:
/// `frames × to / from`, **rounded to the nearest frame, a tie (exactly half a
/// frame, which needs an even `from`) rounding up**. Integer arithmetic, so the
/// answer never depends on how a float happens to round the ratio.
///
/// ⛔ **This is the length [`to_rate`] returns, exactly, for every pair** — the
/// number a caller can plan a timeline around. `from == 0` answers `frames`,
/// matching `to_rate`'s own "nothing to convert" rule.
pub fn output_len(frames: usize, from: u32, to: u32) -> usize {
    if from == 0 || to == 0 || from == to {
        return frames;
    }
    let (frames, from, to) = (frames as u128, u128::from(from), u128::from(to));
    ((frames * to + from / 2) / from) as usize
}

/// `samples` at `to` Hz, band-limited, exactly [`output_len`] frames long, with
/// input frame `t` landing at output frame `t × to / from`.
///
/// Returns the input untouched when the rates already match, when either is
/// zero, or when the input is empty; beyond `MAX_RATIO` (8×) — or if the filter
/// cannot be built — it **falls back to linear interpolation**, because a
/// sample that plays slightly rough is better than a pad that does not play.
///
/// ⛔⛔ **Two defects of the raw resampler are cancelled here, and both are
/// measured, not assumed** (Unloop TASK-059, found building Unloop's render):
///
/// - **The end was cut off.** A fixed-in resampler holds back the last
///   half-filter of what it has been fed until more arrives, so 48,000 frames at
///   48 kHz came back as 44,098 at 44.1 kHz. Zeros are fed past the end until
///   every frame [`output_len`] promises has come out —
///   `the_length_is_the_ratio_rounded_to_the_nearest_frame_for_every_print_pair`.
/// - **Everything sat up to three frames off.** `SincFixedIn` places output
///   frame `n` at input time `(n + 1)/ratio − 1 + 1/256`, not `n/ratio` — +1.17
///   frames late at 44.1→96 k, 0.5 early at 96→48 k — so two stems printed at
///   different rates disagreed. `alignment` cancels it to within `ratio/256`
///   of a frame — `a_tone_lands_where_the_ratio_says_to_within_a_twentieth_of_a_frame`.
///
/// ⚠ **This changes MIDI Master's exported audio at a non-native rate** (by at
/// most a few frames of placement and the last frames of length), which is the
/// fix rather than a move; `CHANGELOG.md` says so.
pub fn to_rate(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    // ⛔ A rate no audio has is left alone, as zero is (Gemini's review, S-22): past the
    // filter's range this fell back to a linear resample of any length.
    if !crate::AUDIO_RATES.contains(&from)
        || !crate::AUDIO_RATES.contains(&to)
        || from == to
        || samples.is_empty()
    {
        return samples.to_vec();
    }

    let len = output_len(samples.len(), from, to);
    let ratio = f64::from(to) / f64::from(from);
    if !(1.0 / MAX_RATIO..=MAX_RATIO).contains(&ratio) {
        return linear(samples, ratio, len);
    }

    let params = SincInterpolationParameters {
        sinc_len: SINC_LEN,
        f_cutoff: 0.95,
        interpolation: SincInterpolationType::Linear,
        oversampling_factor: OVERSAMPLING,
        window: WindowFunction::BlackmanHarris2,
    };

    let Ok(mut resampler) = SincFixedIn::<f32>::new(ratio, 1.0, params, CHUNK, 1) else {
        return linear(samples, ratio, len);
    };

    // The input the resampler sees: `lead` zeros, the samples, then zeros for
    // as long as it takes the last promised frame to come out.
    let (lead, skip) = alignment(from, to);
    let wanted = skip + len;
    let at = |position: usize| {
        position
            .checked_sub(lead)
            .and_then(|index| samples.get(index))
            .copied()
            .unwrap_or(0.0)
    };
    // ⚠ A bound on the flush, so a resampler that ever stopped producing
    // could not spin here: the data, plus the filter it holds back, plus a
    // chunk of slack either side.
    let limit = lead + samples.len() + 4 * SINC_LEN + 2 * CHUNK;

    let mut out: Vec<f32> = Vec::with_capacity(wanted + (CHUNK as f64 * ratio) as usize + 16);
    let mut input = vec![0.0_f32; CHUNK];
    let mut fed = 0_usize;
    while out.len() < wanted {
        if fed > limit {
            return linear(samples, ratio, len);
        }
        for (i, slot) in input.iter_mut().enumerate() {
            *slot = at(fed + i);
        }
        fed += CHUNK;
        let Ok(done) = resampler.process(&[&input], None) else {
            return linear(samples, ratio, len);
        };
        if let Some(channel) = done.first() {
            out.extend_from_slice(channel);
        }
    }

    out.drain(..skip);
    out.truncate(len);
    out
}

/// How many zeros to put in front of the input, and how many output frames to
/// drop, so that input frame `t` lands at output frame `t × to / from`.
///
/// ⛔ **The arithmetic, from `SincFixedIn`'s own indexing** (rubato 0.15: the
/// first output is taken one step past `−sinc_len/2`, and the filter table's
/// peak sits `1/oversampling` past its centre): output frame `n` is the input
/// at time `(n + 1)/ratio − 1 + 1/256`. So the output is late by
/// `ratio·(1 − 1/256) − 1` frames, and `lead` zeros make it `lead·ratio` later
/// still — `late(lead) = ratio·(lead + 1 − 1/256) − 1`. Dropping
/// `round(late)` frames cancels all of it but the fraction, and `lead` is
/// chosen to make that fraction smallest: over one period of the ratio's
/// denominator it gets within `ratio/256` of a frame, and usually far closer.
/// `a_tone_lands_where_the_ratio_says_to_within_a_twentieth_of_a_frame` is what
/// says this is still true after a rubato upgrade.
fn alignment(from: u32, to: u32) -> (usize, usize) {
    let ratio = f64::from(to) / f64::from(from);
    let step = 1.0 - 1.0 / OVERSAMPLING as f64;
    let period = (from / gcd(from, to)).min(4_096) as usize;
    let mut best = (0_usize, 0_usize, f64::INFINITY);
    for lead in 0..period.max(1) + 1 {
        let late = ratio * (lead as f64 + step) - 1.0;
        if late < -0.5 {
            continue;
        }
        let skip = late.round().max(0.0);
        let residual = (late - skip).abs();
        if residual < best.2 {
            best = (lead, skip as usize, residual);
        }
    }
    (best.0, best.1)
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.max(1)
}

/// The fallback: plain linear interpolation at `ratio`, `len` frames long.
///
/// ⚠ Not dead code and not a placeholder — it is what runs when a rate pairing
/// is beyond what the filter will take, and what runs if the filter refuses to
/// build. Silence would be the alternative, and this module exists to make a
/// producer's sample *sound*. It needs no alignment: frame `i` is read at
/// exactly `i / ratio`.
fn linear(samples: &[f32], ratio: f64, len: usize) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let at = i as f64 / ratio;
            let index = at as usize;
            let Some(here) = samples.get(index) else {
                return 0.0;
            };
            let next = samples.get(index + 1).copied().unwrap_or(*here);
            let frac = (at - index as f64) as f32;
            here + (next - here) * frac
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ Gemini's review (2026-12-01), S-22: past the filter's range `to_rate` fell back
    /// to a linear resample of any length, so 1 Hz to 48 kHz made 48,000 frames of each
    /// one. A rate no audio has is left alone, as a rate of zero is.
    #[test]
    fn a_rate_no_audio_has_is_not_resampled_into_gigabytes() {
        let samples = vec![0.0_f32; 1_000];
        assert_eq!(to_rate(&samples, 1, 48_000).len(), samples.len());
        assert_eq!(to_rate(&samples, 48_000, 1).len(), samples.len());
        assert!(to_rate(&samples, 44_100, 48_000).len() > samples.len());
    }

    /// A sine at `hz`, `seconds` long, at `rate`.
    fn sine(hz: f32, rate: u32, seconds: f32) -> Vec<f32> {
        let n = (rate as f32 * seconds) as usize;
        (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * hz * i as f32 / rate as f32).sin())
            .collect()
    }

    /// Peak absolute value in the steady middle, away from the filter's edges.
    fn body_peak(samples: &[f32]) -> f32 {
        let skip = samples.len() / 4;
        samples[skip..samples.len() - skip]
            .iter()
            .fold(0.0_f32, |acc, s| acc.max(s.abs()))
    }

    #[test]
    fn matching_rates_are_handed_back_untouched() {
        // ⚠ Not merely an optimisation: the common case is a shipped pad already
        // at the device rate, and running it through a filter would colour it
        // for nothing.
        let input = sine(440.0, 48_000, 0.1);
        assert_eq!(to_rate(&input, 48_000, 48_000), input);
    }

    #[test]
    fn the_length_follows_the_ratio() {
        let input = sine(440.0, 44_100, 0.5);
        let up = to_rate(&input, 44_100, 48_000);
        let expected = (input.len() as f64 * 48_000.0 / 44_100.0).round() as usize;
        assert_eq!(up.len(), expected);

        let down = to_rate(&input, 44_100, 22_050);
        assert_eq!(down.len(), input.len() / 2);
    }

    #[test]
    fn a_tone_survives_conversion_at_its_own_amplitude() {
        // ⛔ **The tail is the point.** A fixed-input resampler consumes whole
        // chunks, so the last partial chunk of every one-shot is dropped unless
        // it is padded — and the end of a sample is its release. A tone that
        // came back quiet, or short, would be that bug.
        let input = sine(1_000.0, 44_100, 0.25);
        let out = to_rate(&input, 44_100, 48_000);

        assert!(
            (body_peak(&out) - 1.0).abs() < 0.05,
            "a unit sine came back at {}",
            body_peak(&out)
        );
        assert!(
            out.iter().rev().take(64).any(|s| s.abs() > 0.1),
            "the tail was dropped rather than converted"
        );
    }

    #[test]
    fn the_sound_starts_where_it_started_rather_than_after_the_filter_warms_up() {
        // ⛔⛔ **Where the sound sits in the output, pinned — because a review
        // argued it was wrong and the measurement said otherwise.** The claim
        // was that a windowed-sinc filter primes with zeros, so its first
        // `output_delay()` frames are the ramp and must be dropped.
        // `SincFixedIn` *reports* 139 at 44.1→48; its output actually begins at
        // frame 3 and this 2,000-frame burst ends at 2,176, which is exactly
        // `2000 × ratio`. Dropping 139 would cut the front off every pad.
        //
        // ⚠ A **burst**, not a continuous tone: it sees a gross shift or a
        // clipped end, hundreds of frames either way. The sub-frame placement
        // that the reported 139 did hide — up to three frames, measured and now
        // cancelled in `alignment` — is
        // `a_tone_lands_where_the_ratio_says_to_within_a_twentieth_of_a_frame`'s
        // job, because a sine's phase resolves what an edge cannot.
        let rate = 44_100;
        let burst: Vec<f32> = (0..rate / 10)
            .map(|i| {
                if i < 2_000 {
                    (2.0 * std::f32::consts::PI * 1_000.0 * i as f32 / rate as f32).sin()
                } else {
                    0.0
                }
            })
            .collect();

        let out = to_rate(&burst, rate, 48_000);

        // The attack is at the front, not a few hundred frames in.
        let first_loud = out
            .iter()
            .position(|s| s.abs() > 0.3)
            .expect("it must sound");
        assert!(
            first_loud < 64,
            "the sound starts {first_loud} frames in — the filter's ramp was kept"
        );

        // And the burst still ends where it should, rather than being pushed
        // past the end and clipped.
        let last_loud = out
            .iter()
            .rposition(|s| s.abs() > 0.3)
            .expect("it must end");
        let expected_end = (2_000.0 * 48_000.0 / 44_100.0) as usize;
        assert!(
            last_loud.abs_diff(expected_end) < 128,
            "the burst ends at {last_loud}, expected about {expected_end}"
        );
    }

    /// Every rate a print is written at ([`crate::RATES`]) — so every pair the
    /// door converts between.
    const PRINT_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

    #[test]
    fn the_length_is_the_ratio_rounded_to_the_nearest_frame_for_every_print_pair() {
        // ⛔⛔ **The end of the audio was cut off.** A fixed-in resampler holds
        // back the last half-filter of whatever it has been fed until more
        // arrives, so 48,000 frames at 48 kHz came back as 44,098 at 44.1 kHz:
        // the last two frames of every render, gone. The length is now exact —
        // `frames × to / from`, to the nearest frame (ties up).
        let mut wrong = Vec::new();
        for from in PRINT_RATES {
            for to in PRINT_RATES {
                if from == to {
                    continue;
                }
                for frames in [1_usize, 2, 3, 1_023, 1_024, 1_025, 12_345, from as usize] {
                    let input: Vec<f32> =
                        (0..frames).map(|i| (i % 97) as f32 / 97.0 - 0.5).collect();
                    let expected =
                        (frames as u64 * u64::from(to) + u64::from(from) / 2) / u64::from(from);
                    let got = to_rate(&input, from, to).len() as u64;
                    if got != expected {
                        wrong.push(format!("{frames} @ {from} → {to}: {got}, not {expected}"));
                    }
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "{} lengths wrong: {wrong:#?}",
            wrong.len()
        );
    }

    /// How late a steady tone at `hz` sits in `out` (at `rate`), in frames,
    /// against a sine that starts at frame 0 — the phase of the least-squares
    /// fit over the middle half, where no edge of the filter reaches.
    fn lateness(out: &[f32], hz: f64, rate: u32) -> f64 {
        let w = std::f64::consts::TAU * hz / f64::from(rate);
        let (mut ss, mut sc, mut cc, mut ys, mut yc) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (n, y) in out
            .iter()
            .enumerate()
            .take(out.len() * 3 / 4)
            .skip(out.len() / 4)
        {
            let (s, c) = (w * n as f64).sin_cos();
            let y = f64::from(*y);
            ss += s * s;
            sc += s * c;
            cc += c * c;
            ys += y * s;
            yc += y * c;
        }
        // y ≈ a·sin(wn) + b·cos(wn) = A·sin(w(n − δ)), so a = A·cos(wδ) and
        // b = −A·sin(wδ).
        let det = ss * cc - sc * sc;
        let a = (ys * cc - yc * sc) / det;
        let b = (yc * ss - ys * sc) / det;
        (-b).atan2(a) / w
    }

    #[test]
    fn a_tone_lands_where_the_ratio_says_to_within_a_twentieth_of_a_frame() {
        // ⛔⛔ **A constant offset the ±128-frame burst test could never see.**
        // `SincFixedIn` places output frame `n` at input time
        // `(n + 1)/ratio − 1 + 1/256`, not `n/ratio`: +1.17 frames late at
        // 44.1→96 k, 0.5 early at 96→48 k. A stem printed at one rate and its
        // sibling at another then disagree by a frame — a comb filter when
        // they are summed.
        //
        // ⚠ **Measured on a sine, by its phase**, because a linear-phase
        // filter delays every frequency by the same time and a least-squares
        // phase over thousands of frames resolves far below a frame. 1 kHz is
        // inside every pair's passband.
        //
        // ⚠ **0.05 frames**, which is 0.26 µs at 192 kHz and 1.1 µs at 44.1:
        // the compensation lands on a whole number of output frames and what
        // cannot be cancelled is at most `ratio/256` frames (the table's own
        // half-step) — 0.017 at the widest print pair (4.35×) and 0.031 at the
        // 8× bound — so this is the bound with room for the measurement.
        let mut wrong = Vec::new();
        for from in PRINT_RATES {
            for to in PRINT_RATES {
                if from == to {
                    continue;
                }
                let input: Vec<f32> = (0..from / 4)
                    .map(|k| {
                        (std::f64::consts::TAU * 1_000.0 * f64::from(k) / f64::from(from)).sin()
                            as f32
                    })
                    .collect();
                let late = lateness(&to_rate(&input, from, to), 1_000.0, to);
                if late.abs() > 0.05 {
                    wrong.push(format!("{from} → {to}: {late:+.3} frames"));
                }
            }
        }
        assert!(wrong.is_empty(), "a tone lands off its time: {wrong:#?}");
    }

    #[test]
    fn an_absurd_pairing_falls_back_rather_than_building_a_filter_for_it() {
        // 8 kHz into 192 kHz is 24×. Refused by the filter, still answered —
        // a sample that plays slightly rough beats a pad that does not play.
        let input = sine(300.0, 8_000, 0.05);
        let out = to_rate(&input, 8_000, 192_000);
        assert_eq!(out.len(), input.len() * 24);
        assert!(body_peak(&out) > 0.5, "the fallback produced silence");
    }

    #[test]
    fn nothing_in_produces_nothing_out_rather_than_a_panic() {
        assert!(to_rate(&[], 44_100, 48_000).is_empty());
        assert_eq!(to_rate(&[0.5, 0.5], 0, 48_000), vec![0.5, 0.5]);
        assert_eq!(to_rate(&[0.5, 0.5], 44_100, 0), vec![0.5, 0.5]);
    }

    #[test]
    fn the_band_limited_path_is_cleaner_than_the_linear_one() {
        // ⛔ **The reason the dependency is here at all**, stated as a
        // measurement rather than a claim. Downsampling a tone above the new
        // Nyquist is where linear interpolation aliases: the energy folds back
        // as a spurious tone instead of being filtered out. 15 kHz into 16 kHz
        // (Nyquist 8 kHz) is well past it.
        let input = sine(15_000.0, 44_100, 0.2);
        let filtered = to_rate(&input, 44_100, 16_000);
        let aliased = linear(
            &input,
            16_000.0 / 44_100.0,
            output_len(input.len(), 44_100, 16_000),
        );

        assert!(
            body_peak(&filtered) < body_peak(&aliased) * 0.5,
            "band-limited {} vs linear {} — the filter is not removing the alias",
            body_peak(&filtered),
            body_peak(&aliased)
        );
    }
}
