//! ⛔⛔ **KICK AND BASS MATCH — what the explorer's panel ranks by** (Wavelyne's TASK-444,
//! FR-135; Freally Lowend's *Sub Matchmaker*, its FR-042–FR-051, read in that plan's own folder).
//!
//! Pick a kick, and every bass is scored against it out of 100:
//!
//! | Part | Weight | What it asks |
//! |---|---|---|
//! | **Interval** | 35 | how far the kick's settled pitch sits from the bass's root, fifth or octave, in cents |
//! | **Roughness** | 25 | how hard the two beat — Sethares' fit of Plomp and Levelt's curve over each one's first partials, a sub under 60 Hz counted half again |
//! | **Overlap** | 25 | how much of the 25–150 Hz they both fill — the share of the two profiles that coincides |
//! | **Decay fit** | 15 | whether the kick's tail is gone before the bass has settled into its note |
//!
//! and the **retune** that would put the kick on the nearest of those notes, in cents.
//!
//! ⛔ **Never a made-up number.** A kick with no tonal body (a click) has no pitch: it says so,
//! it is scored on what it has, and no retune is offered. A sound too quiet or too short to
//! read is refused by name ([`Unreadable`]). Plain arithmetic and written tables — no model, no
//! learning (the charter).
//!
//! ⚠ **Offline and allocating**, and single-threaded: the explorer's worker pool runs one file
//! per thread (`wavelyne_app::kickbass`). The same samples give the same scores every time.

use core::cmp::Ordering;

use crate::lowend::{self, LowEnd, BANDS};

/// The weights, in the table's order: interval, roughness, overlap, decay fit.
pub const WEIGHTS: [f64; 4] = [35.0, 25.0, 25.0, 15.0];
/// ⛔ The top of the overlap's range, in hertz: above it two sounds share a room, not a sub.
const OVERLAP_TOP_HZ: f64 = 150.0;
/// The longest stretch of a sample read, in seconds: an 808 says what it is in four.
const LONGEST_S: f64 = 4.0;
/// A sound quieter than this at its peak (−60 dBFS) is not read.
const QUIETEST: f64 = 0.001;

/// ⛔ Why a sound could not be read — said, never guessed past.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unreadable {
    /// Nothing over −60 dBFS.
    Silent,
    /// Shorter than 30 ms.
    TooShort,
    /// A bass with no pitch anywhere in it.
    NoPitch,
}

/// ⛔ **What a kick is, measured.**
#[derive(Clone, Debug, PartialEq)]
pub struct KickAnalysis {
    /// Its body's pitch — the median over 30–120 ms after its peak — or `None`: no tonal body.
    pub settled_hz: Option<f64>,
    /// Its pitch in the first 15 ms, where an 808's sweep starts.
    pub start_hz: Option<f64>,
    /// ⛔ Its loudest band's T20, in milliseconds.
    pub t20_ms: f64,
    /// How much of its 25–320 Hz energy is under 80 Hz, `0.0 ..= 1.0`.
    pub sub_share: f64,
    /// Its low-frequency profile: each band's share of the 25–320 Hz energy, summing to one.
    pub profile: [f64; BANDS],
    /// How long it is, in milliseconds.
    pub length_ms: f64,
}

/// ⛔ **What a bass is, measured.**
#[derive(Clone, Debug, PartialEq)]
pub struct BassAnalysis {
    /// Its root — the median of every pitch heard while it sounds.
    pub root_hz: f64,
    /// The lowest pitch it reaches (the tenth percentile), for a glide.
    pub low_hz: f64,
    /// The highest (the ninetieth).
    pub high_hz: f64,
    /// How long its note holds before it falls twenty decibels, in milliseconds.
    pub note_ms: f64,
    /// Its low-frequency profile, as the kick's.
    pub profile: [f64; BANDS],
}

/// ⛔ **One pair, scored.** Every part is out of 100; [`Self::total`] is their weighted sum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PairScore {
    /// Out of 100.
    pub total: f64,
    /// The interval's part.
    pub interval: f64,
    /// The roughness's.
    pub roughness: f64,
    /// The overlap's.
    pub overlap: f64,
    /// The decay fit's.
    pub decay_fit: f64,
    /// ⛔ The retune that puts the kick on the nearest target, in cents — `None` for a kick
    /// with no tonal body.
    pub retune_cents: Option<f64>,
    /// Which note of the bass that target is: 0 the root, 7 the fifth, 12 the octave (in
    /// semitones above the root, folded into the kick's octave).
    pub target: Option<u8>,
}

/// ⛔ **A sound, decimated as the live tracker decimates** (`lowend::decimation`, near 6 kHz)
/// and cut to [`LONGEST_S`]: the rate it is now at, and the samples. ⚠ The tracker's own
/// low-pass first (`lowend::decimation_filters`), so what folds down is far under the low end
/// being read.
fn decimate(samples: &[f32], rate: f64) -> (f64, Vec<f64>) {
    let rate = lowend::held_rate(rate);
    let (factor, decimated) = lowend::decimation(rate);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let longest = (LONGEST_S * rate) as usize;
    let [mut first, mut second] = lowend::decimation_filters(decimated, rate);
    let mut out = Vec::with_capacity(samples.len().min(longest) / factor + 1);
    for (n, sample) in samples.iter().take(longest).enumerate() {
        let x = if sample.is_finite() {
            f64::from(*sample)
        } else {
            0.0
        };
        let low = second.tick(first.tick(x).low).low;
        if n % factor == 0 {
            out.push(low);
        }
    }
    (decimated, out)
}

/// Everything the core says about one sound, a sample at a time.
struct Read {
    /// The rate it was read at.
    rate: f64,
    /// Where it peaked, in samples.
    peak_at: usize,
    /// The pitch at each hop: where, in samples, and what.
    pitches: Vec<(usize, f64)>,
    /// Each band's energy over the whole sound.
    energy: [f64; BANDS],
    /// The loudest band's T20, in milliseconds, if one was measured.
    t20_ms: Option<f64>,
    /// How long the sound is, in samples.
    length: usize,
    /// How long one pitch frame is, in milliseconds.
    frame_ms: f64,
}

impl Read {
    /// `samples` at the rate it was read at, in milliseconds.
    fn ms(&self, samples: usize) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let at = samples as f64;
        at / self.rate * 1_000.0
    }
}

/// ⛔ **The core over one sound** — its peak, its pitch every hop, its bands' energy and T20.
fn read(samples: &[f32], rate: f64) -> Result<Read, Unreadable> {
    let (rate, signal) = decimate(samples, rate);
    #[allow(clippy::cast_precision_loss)]
    if (signal.len() as f64) < rate * 0.03 {
        return Err(Unreadable::TooShort);
    }
    let (peak_at, peak) =
        signal
            .iter()
            .enumerate()
            .map(|(n, x)| (n, x.abs()))
            .fold(
                (0, 0.0),
                |best, now| if now.1 > best.1 { now } else { best },
            );
    if peak < QUIETEST {
        return Err(Unreadable::Silent);
    }
    let mut core = LowEnd::new(rate);
    // ⚠ The sound starts the clock whatever its level: a soft kick still has a decay.
    core.decay.onset();
    let mut energy = [0.0; BANDS];
    for x in &signal {
        let _ = core.tick(*x);
        for (sum, level) in energy.iter_mut().zip(core.bank.envelopes()) {
            *sum += level * level;
        }
    }
    let (pitches, frame) = pitch_line(&signal, rate);
    let loudest = (0..BANDS)
        .max_by(|a, b| energy[*a].total_cmp(&energy[*b]))
        .unwrap_or(0);
    let mut heard = Read {
        rate,
        peak_at,
        pitches,
        energy,
        t20_ms: core.decay.t20_ms(loudest),
        length: signal.len(),
        frame_ms: 0.0,
    };
    heard.frame_ms = heard.ms(frame);
    Ok(heard)
}

/// ⛔ **The pitch every ~5 ms, offline** — `crate::yin` on frames CENTRED on each point (zeros
/// past either end, as `yin::track` reads), so a reading at 40 ms is of 0–85 ms and not of a
/// frame still filling. ⚠ The live tracker's frame ends at the sample it answers for, which is
/// right for a duck and wrong for a kick's body 30 ms after its peak.
fn pitch_line(signal: &[f64], rate: f64) -> (Vec<(usize, f64)>, usize) {
    let window = lowend::pitch_window(rate);
    let mut yin = lowend::low_yin(rate, window);
    let mut padded = vec![0.0f32; signal.len() + window];
    for (slot, x) in padded[window / 2..].iter_mut().zip(signal) {
        #[allow(clippy::cast_possible_truncation)]
        let narrowed = *x as f32;
        *slot = narrowed;
    }
    let hop = (window / 16).max(1);
    let line = (0..signal.len())
        .step_by(hop)
        .filter_map(|n| {
            yin.detect(&padded[n..n + window])
                .map(|(hz, _)| (n, f64::from(hz)))
        })
        .collect();
    (line, window)
}

/// Each band's share of the energy, summing to one (all zero for silence).
fn profile_of(energy: &[f64; BANDS]) -> [f64; BANDS] {
    let total: f64 = energy.iter().sum();
    if total <= 0.0 {
        return [0.0; BANDS];
    }
    core::array::from_fn(|band| energy[band] / total)
}

/// The value `share` of the way up `sorted` (low to high), or `None` for none.
fn percentile(sorted: &[f64], share: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let at = ((sorted.len() - 1) as f64 * share).round() as usize;
    sorted.get(at).copied()
}

/// ⛔⛔ **A KICK, MEASURED.**
///
/// # Errors
///
/// [`Unreadable`] for a sound too quiet or too short to read.
pub fn analyse_kick(samples: &[f32], rate: f64) -> Result<KickAnalysis, Unreadable> {
    let heard = read(samples, rate)?;
    let after_peak = |n: usize| heard.ms(n) - heard.ms(heard.peak_at);
    // ⛔ The body: what the pitch settles to, 60–150 ms after the peak — read from frames that
    // START there, so a frame half over the sweep does not pull the body sharp (half a frame,
    // `heard.frame_ms / 2`, later than the window). ⚠ The plan's 30–120 ms read a 15 ms sweep
    // from 160 Hz 9 cents sharp: an 808's body is still settling at 30 ms. A kick too short
    // for it is read at 30–120 ms. Fewer than three readings is no tonal body, said as `None`,
    // never the one reading stretched.
    let late = heard.frame_ms / 2.0;
    let readings = |from: f64, to: f64| -> Vec<f64> {
        heard
            .pitches
            .iter()
            .filter(|(n, _)| (from + late..=to + late).contains(&after_peak(*n)))
            .map(|(_, hz)| *hz)
            .collect()
    };
    let mut body = readings(60.0, 150.0);
    if body.len() < 3 {
        body = readings(30.0, 120.0);
    }
    body.sort_by(f64::total_cmp);
    let settled_hz = if body.len() >= 3 {
        percentile(&body, 0.5)
    } else {
        None
    };
    // ⚠ The first reading — of a frame reaching no further than 15 ms past the peak.
    let start_hz = heard
        .pitches
        .iter()
        .find(|(n, _)| after_peak(*n) <= 15.0 + late)
        .map(|(_, hz)| *hz);
    let profile = profile_of(&heard.energy);
    let sub_share = (0..BANDS)
        .filter(|band| lowend::centre_hz(*band) < 80.0)
        .map(|band| profile[band])
        .sum();
    let length_ms = heard.ms(heard.length);
    Ok(KickAnalysis {
        settled_hz,
        start_hz,
        t20_ms: heard.t20_ms.unwrap_or(length_ms),
        sub_share,
        profile,
        length_ms,
    })
}

/// ⛔⛔ **A BASS, MEASURED.**
///
/// # Errors
///
/// [`Unreadable`] for a sound too quiet, too short, or with no pitch anywhere in it.
pub fn analyse_bass(samples: &[f32], rate: f64) -> Result<BassAnalysis, Unreadable> {
    let heard = read(samples, rate)?;
    let mut heard_pitches: Vec<f64> = heard.pitches.iter().map(|(_, hz)| *hz).collect();
    heard_pitches.sort_by(f64::total_cmp);
    let root_hz = percentile(&heard_pitches, 0.5).ok_or(Unreadable::NoPitch)?;
    let low_hz = percentile(&heard_pitches, 0.1).unwrap_or(root_hz);
    let high_hz = percentile(&heard_pitches, 0.9).unwrap_or(root_hz);
    let whole = heard.ms(heard.length);
    Ok(BassAnalysis {
        root_hz,
        low_hz,
        high_hz,
        note_ms: heard.t20_ms.unwrap_or(whole).min(whole),
        profile: profile_of(&heard.energy),
    })
}

/// ⛔ **Sethares' fit of the Plomp–Levelt curve** — the roughness two partials make, `0.0 ..=
/// ~0.18` times the product of their amplitudes: `e^(−3.5·s·Δf) − e^(−5.75·s·Δf)`, `s =
/// 0.24 / (0.0207·f_min + 18.96)`.
#[must_use]
pub fn roughness_of(f1: f64, a1: f64, f2: f64, a2: f64) -> f64 {
    let (low, high) = if f1 <= f2 { (f1, f2) } else { (f2, f1) };
    let s = 0.24 / 0.0207f64.mul_add(low, 18.96);
    let gap = high - low;
    a1 * a2 * ((-3.5 * s * gap).exp() - (-5.75 * s * gap).exp())
}

/// The curve's highest value, where `s·Δf = ln(5.75/3.5)/2.25`.
fn roughest() -> f64 {
    let at = (5.75f64 / 3.5).ln() / 2.25;
    (-3.5 * at).exp() - (-5.75 * at).exp()
}

/// The first partials each sound is taken to have, and how loud: a kick's body and its second
/// harmonic; a bass's first three.
const KICK_PARTIALS: [(f64, f64); 2] = [(1.0, 1.0), (2.0, 0.35)];
/// See [`KICK_PARTIALS`].
const BASS_PARTIALS: [(f64, f64); 3] = [(1.0, 1.0), (2.0, 0.5), (3.0, 0.33)];

/// ⛔ **How rough the two are**, `0.0 ..= 1.0` of the worst two partials can be.
fn roughness(kick_hz: f64, bass_hz: f64) -> f64 {
    let mut sum = 0.0;
    let mut most = 0.0;
    for (k, ka) in KICK_PARTIALS {
        for (b, ba) in BASS_PARTIALS {
            let (kf, bf) = (kick_hz * k, bass_hz * b);
            // ⚠ A sub under 60 Hz counted half again: beating that slow is heard as pumping.
            let weight = if kf.min(bf) < 60.0 { 1.5 } else { 1.0 };
            sum += weight * roughness_of(kf, ka, bf, ba);
            most += weight * ka * ba;
        }
    }
    let most = most * roughest();
    if most > 0.0 {
        (sum / most).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// ⛔ **Signed cents from `hz` to `target`**: `1200·log2(target / hz)`.
#[must_use]
pub fn cents(hz: f64, target: f64) -> f64 {
    1_200.0 * (target / hz).log2()
}

/// ⛔⛔ **WHERE THE KICK SHOULD SIT, AND HOW FAR IT IS** — the nearest of the bass's root, fifth
/// and octave, folded into any octave: the semitones above the root, and the signed cents the
/// kick must move. ⚠ The smaller move wins; on a tie, the root.
#[must_use]
pub fn nearest_target(kick_hz: f64, root_hz: f64) -> (u8, f64) {
    let mut best = (0_u8, f64::INFINITY);
    for semitones in [0_u8, 7, 12] {
        let note = root_hz * 2f64.powf(f64::from(semitones) / 12.0);
        // ⚠ Folded to the octave nearest the kick.
        let octaves = (cents(note, kick_hz) / 1_200.0).round();
        let folded = note * 2f64.powf(octaves);
        let move_by = cents(kick_hz, folded);
        if move_by.abs() + 1e-9 < best.1.abs() {
            best = (semitones % 12, move_by);
        }
    }
    best
}

/// ⛔⛔ **ONE PAIR, SCORED.**
#[must_use]
pub fn score(kick: &KickAnalysis, bass: &BassAnalysis) -> PairScore {
    let (interval, roughness_part, retune_cents, target) = match kick.settled_hz {
        Some(kick_hz) => {
            let (target, move_by) = nearest_target(kick_hz, bass.root_hz);
            let off = move_by.abs().min(100.0);
            // ⚠ 0 ¢ is 100, a quarter-tone 50, a semitone 0: a raised cosine, so a few cents
            // cost almost nothing and a semitone costs everything.
            let interval = 100.0 * (core::f64::consts::PI * off / 200.0).cos().powi(2);
            let rough = roughness(kick_hz, bass.root_hz);
            (
                interval,
                100.0 * (1.0 - rough),
                Some(move_by.clamp(-600.0, 600.0)),
                Some(target),
            )
        }
        // ⛔ No tonal body: neither part can be asked, so each is the middle of its range and
        // the panel says why. Never a guessed pitch.
        None => (50.0, 50.0, None, None),
    };
    let (shared, low) = (0..BANDS)
        .filter(|band| lowend::centre_hz(*band) <= OVERLAP_TOP_HZ)
        .map(|band| (kick.profile[band], bass.profile[band]))
        .fold((0.0, 0.0), |(shared, low), (k, b)| {
            (shared + k.min(b), low + k.max(b))
        });
    let overlap = if low > 0.0 {
        100.0 * (1.0 - shared / low)
    } else {
        100.0
    };
    // ⛔ The kick's tail should be gone within a quarter of the bass's note; past it the fit
    // falls away over the next half.
    let budget = (bass.note_ms * 0.25).max(40.0);
    let late = (kick.t20_ms - budget).max(0.0);
    let decay_fit = 100.0 * (1.0 - late / (bass.note_ms * 0.5).max(40.0)).clamp(0.0, 1.0);
    let parts = [interval, roughness_part, overlap, decay_fit];
    let total = parts
        .iter()
        .zip(WEIGHTS)
        .map(|(part, weight)| part * weight)
        .sum::<f64>()
        / WEIGHTS.iter().sum::<f64>();
    PairScore {
        total,
        interval,
        roughness: roughness_part,
        overlap,
        decay_fit,
        retune_cents,
        target,
    }
}

/// ⛔ **Which of two scores ranks first**: the higher total, and on equal totals the better
/// decay fit. ⚠ The one order — [`rank`] and the explorer's panel (`wavelyne_app::kickbass`)
/// both sort by it, each breaking a last tie by the order the sounds came in.
#[must_use]
pub fn ranking(a: &PairScore, b: &PairScore) -> Ordering {
    b.total
        .total_cmp(&a.total)
        .then(b.decay_fit.total_cmp(&a.decay_fit))
}

/// ⛔⛔ **THE BASSES RANKED FOR ONE KICK** — indices into `basses`, best first.
///
/// ⚠ **Stable**: equal totals keep the better decay fit first, then the order they came in, so
/// the same folder ranks the same way every time.
#[must_use]
pub fn rank(kick: &KickAnalysis, basses: &[BassAnalysis]) -> Vec<(usize, PairScore)> {
    let mut ranked: Vec<(usize, PairScore)> = basses
        .iter()
        .enumerate()
        .map(|(index, bass)| (index, score(kick, bass)))
        .collect();
    ranked.sort_by(|a, b| ranking(&a.1, &b.1).then(a.0.cmp(&b.0)));
    ranked
}

/// ⛔ **A kick, retuned by `cents`** — read again at the new rate with a four-point Hermite, so
/// its length moves with its pitch (as a sampler's would). For the panel's audition.
#[must_use]
pub fn retuned(samples: &[f32], cents: f64) -> Vec<f32> {
    let ratio = if cents.is_finite() {
        2f64.powf(cents.clamp(-1_200.0, 1_200.0) / 1_200.0)
    } else {
        1.0
    };
    if samples.is_empty() {
        return Vec::new();
    }
    #[allow(clippy::cast_precision_loss)]
    let length = samples.len() as f64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let out_length = (length / ratio).floor() as usize;
    let at = |index: isize| -> f64 {
        usize::try_from(index)
            .ok()
            .and_then(|i| samples.get(i))
            .map_or(0.0, |x| f64::from(*x))
    };
    (0..out_length)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let position = n as f64 * ratio;
            #[allow(clippy::cast_possible_truncation)]
            let whole = position.floor() as isize;
            let t = position - position.floor();
            let (y0, y1, y2, y3) = (at(whole - 1), at(whole), at(whole + 1), at(whole + 2));
            let c1 = 0.5 * (y2 - y0);
            let c2 = 2.5f64.mul_add(-y1, y0) + 2.0f64.mul_add(y2, -0.5 * y3);
            let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
            #[allow(clippy::cast_possible_truncation)]
            let value = (((c3 * t + c2) * t + c1) * t + y1) as f32;
            value
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const RATE: f64 = 48_000.0;

    /// A kick: a sweep from `start` down to `body` hertz, ringing `t20_ms`.
    pub(crate) fn kick_sound(body: f64, start: f64, t20_ms: f64, rate: f64) -> Vec<f32> {
        let alpha = std::f64::consts::LN_10 / (t20_ms / 1_000.0);
        let frames = (rate * (t20_ms / 1_000.0 * 2.5 + 0.05)) as usize;
        let mut phase = 0.0;
        (0..frames)
            .map(|n| {
                let t = n as f64 / rate;
                let hz = body + (start - body) * (-t / 0.015).exp();
                phase += hz / rate;
                (0.7 * (TAU * phase).sin() * (-alpha * t).exp()) as f32
            })
            .collect()
    }

    /// A bass: a held note at `hz` with its first harmonics, `seconds` long.
    pub(crate) fn bass_sound(hz: f64, seconds: f64, rate: f64) -> Vec<f32> {
        (0..(rate * seconds) as usize)
            .map(|n| {
                let t = n as f64 / rate;
                let fade = (t / 0.005).min(1.0) * ((seconds - t) / 0.02).clamp(0.0, 1.0);
                let tone = (TAU * hz * t).sin()
                    + 0.4 * (TAU * 2.0 * hz * t).sin()
                    + 0.2 * (TAU * 3.0 * hz * t).sin();
                (0.4 * fade * tone) as f32
            })
            .collect()
    }

    fn note(midi: f64) -> f64 {
        440.0 * 2f64.powf((midi - 69.0) / 12.0)
    }

    #[test]
    fn a_kick_is_read_for_its_body_its_sweep_and_its_tail() {
        let measured = analyse_kick(&kick_sound(52.0, 160.0, 220.0, RATE), RATE).expect("a kick");
        let body = measured.settled_hz.expect("a tonal body");
        assert!(cents(52.0, body).abs() < 5.0, "the body read {body} Hz");
        // ⚠ A sweep this fast is no one pitch in the first frame: a start is read only where
        // YIN finds one, and then it is above the body.
        if let Some(start) = measured.start_hz {
            assert!(
                start > body,
                "the sweep started at {start} Hz under a {body} Hz body"
            );
        }
        assert!(
            (measured.t20_ms - 220.0).abs() < 22.0,
            "T20 {}",
            measured.t20_ms
        );
        assert!(measured.sub_share > 0.6);
        assert!((measured.profile.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    }

    /// ⛔ A click has no pitch, and it is not given one.
    #[test]
    fn a_click_has_no_tonal_body_and_no_retune() {
        let mut noise = crate::util::Rng::new(12_345);
        let click: Vec<f32> = (0..4_800)
            .map(|n| noise.next_bipolar() * (-(n as f32) / 120.0).exp())
            .collect();
        let measured = analyse_kick(&click, RATE).expect("readable");
        assert_eq!(measured.settled_hz, None);
        let bass = analyse_bass(&bass_sound(note(29.0), 1.0, RATE), RATE).expect("a bass");
        let scored = score(&measured, &bass);
        assert_eq!(scored.retune_cents, None);
    }

    #[test]
    fn silence_and_a_blip_are_refused_by_name() {
        assert_eq!(
            analyse_kick(&vec![0.0; 48_000], RATE),
            Err(Unreadable::Silent)
        );
        assert_eq!(analyse_kick(&[0.5; 400], RATE), Err(Unreadable::TooShort));
        let hiss: Vec<f32> = (0..48_000)
            .map(|n| if n % 2 == 0 { 0.2 } else { -0.2 })
            .collect();
        assert!(matches!(
            analyse_bass(&hiss, RATE),
            Err(Unreadable::NoPitch | Unreadable::Silent)
        ));
    }

    /// ⛔ R4-2: a file whose header claims a rate of 1 or 2 Hz is read or refused — never a
    /// panic on the explorer's pool.
    #[test]
    fn a_hostile_rate_is_read_or_refused_never_a_panic() {
        let kick = kick_sound(52.0, 160.0, 220.0, RATE);
        let bass = bass_sound(note(29.0), 1.0, RATE);
        for rate in [1.0, 2.0] {
            let _ = analyse_kick(&kick[..4_000], rate);
            let _ = analyse_bass(&bass[..4_000], rate);
        }
    }

    #[test]
    fn the_retune_is_the_nearest_root_fifth_or_octave_in_cents() {
        // ⛔ The plan's own case: a 58.27 Hz kick against an A♯ root is on it.
        let (target, move_by) = nearest_target(58.27, note(34.0));
        assert_eq!(target, 0);
        assert!(move_by.abs() < 1.0, "{move_by}");
        // A kick 23 cents flat of the root.
        let flat = note(29.0) * 2f64.powf(-23.0 / 1_200.0);
        let (target, move_by) = nearest_target(flat, note(29.0));
        assert_eq!(target, 0);
        assert!((move_by - 23.0).abs() < 0.01, "{move_by}");
        // On the fifth.
        let (target, move_by) = nearest_target(note(36.0), note(29.0));
        assert_eq!(target, 7);
        assert!(move_by.abs() < 0.01);
        assert!((cents(100.0, 200.0) - 1_200.0).abs() < 1e-9);
    }

    /// ⛔⛔ **TASK-444's Verify: the ranking on synthesized pairs.** A kick tuned to the bass's
    /// root beats the same kick a quarter-tone off, which beats one a semitone off; a short kick
    /// beats a long one under a short bass; and the order never changes between two runs.
    #[test]
    fn the_basses_are_ranked_the_way_a_producer_would_rank_them() {
        let kick = analyse_kick(&kick_sound(note(29.0), 150.0, 180.0, RATE), RATE).expect("a kick");
        // ⚠ The fourth is a bass whose FIFTH the kick is: A♯ under an F kick.
        let basses: Vec<BassAnalysis> = [29.5, 30.0, 29.0, 34.0]
            .iter()
            .map(|midi| analyse_bass(&bass_sound(note(*midi), 1.2, RATE), RATE).expect("a bass"))
            .collect();
        let ranked = rank(&kick, &basses);
        let order: Vec<usize> = ranked.iter().map(|(index, _)| *index).collect();
        // On the root, then on the fifth, then a quarter-tone, then a semitone off.
        assert_eq!(
            order[..2]
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>(),
            [2, 3].into()
        );
        assert_eq!(&order[2..], &[0, 1], "ranked {ranked:?}");
        let on = &ranked[0].1;
        assert!(on.interval > 95.0 && on.total > ranked[3].1.total + 10.0);
        assert!(ranked[2].1.retune_cents.expect("tonal").abs() > 35.0);
        assert_eq!(
            rank(&kick, &basses),
            ranked,
            "the same input ranked another way"
        );

        // ⛔ The decay fit: under a short bass a long kick tail is marked down.
        let short_bass = analyse_bass(&bass_sound(note(29.0), 0.35, RATE), RATE).expect("a bass");
        let tight = analyse_kick(&kick_sound(note(29.0), 150.0, 90.0, RATE), RATE).expect("a kick");
        let boomy =
            analyse_kick(&kick_sound(note(29.0), 150.0, 600.0, RATE), RATE).expect("a kick");
        assert!(score(&tight, &short_bass).decay_fit > score(&boomy, &short_bass).decay_fit + 30.0);
    }

    /// ⛔ The roughness curve: nothing at unison, the most near a quarter of a critical band,
    /// little an octave apart.
    #[test]
    fn roughness_is_plomp_and_levelts_curve() {
        assert!(roughness_of(100.0, 1.0, 100.0, 1.0).abs() < 1e-12);
        let near = roughness_of(100.0, 1.0, 106.0, 1.0);
        let far = roughness_of(100.0, 1.0, 200.0, 1.0);
        assert!(near > far * 4.0, "{near} vs {far}");
        assert!(near <= roughest() + 1e-12);
    }

    #[test]
    fn a_retuned_kick_moves_its_pitch_and_its_length() {
        let original = kick_sound(50.0, 50.0, 200.0, RATE);
        let up = retuned(&original, 100.0);
        let ratio = original.len() as f64 / up.len() as f64;
        assert!((ratio - 2f64.powf(1.0 / 12.0)).abs() < 0.001, "{ratio}");
        let read = analyse_kick(&up, RATE).expect("a kick");
        let heard = read.settled_hz.expect("tonal");
        assert!((cents(50.0, heard) - 100.0).abs() < 5.0, "{heard}");
        assert_eq!(retuned(&original, f64::NAN).len(), original.len());
    }
}
