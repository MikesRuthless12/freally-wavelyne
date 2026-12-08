//! The spectral kind on its own: TASK-666's Verify, D10's pin, every source, warp and filter.

use std::sync::Arc;

use wavelyne_wavetable::osc::{OscFrame, OscKind, Ramp, Start, WarpSlot};
use wavelyne_wavetable::params::kinds::spectral as fields;
use wavelyne_wavetable::params::PARAMS;
use wavelyne_wavetable::state::{SpectralImage, IMAGE_ROWS, MASK_POINTS};
use wavelyne_wavetable::table::{build, Harmonics, Normalise, Wavetable};
use wavelyne_wavetable::unison::{Layout, Settings as UnisonSettings, Spread, Stack};
use wavelyne_wavetable::warp::Warp as WaveformWarp;
use wavelyne_wavetable::{MAX_UNISON, TICK};

use super::analysis::{Analysis, BINS, HOP, RATE};
use super::*;
use crate::devices::wavetable::tables::Fft;

/// The kind's own controls at their defaults, then `changes` (field, value).
fn controls(changes: &[(usize, f64)]) -> [Ramp; fields::FIELDS] {
    let mut out = [Ramp::default(); fields::FIELDS];
    for (field, slot) in out.iter_mut().enumerate() {
        *slot = Ramp::hold(PARAMS[fields::index(0, field)].default);
    }
    for (field, value) in changes {
        out[*field] = Ramp::hold(*value);
    }
    out
}

/// What a render is told.
struct Play<'a> {
    hz: f64,
    position: f64,
    layout: Layout,
    table: Option<&'a Wavetable>,
    sources: [&'a [f64]; 2],
    warps: [WarpSlot; 2],
    tempo: f64,
    seed: u64,
    random_phase: f64,
}

impl Default for Play<'_> {
    fn default() -> Self {
        Self {
            hz: 220.0,
            position: 0.0,
            layout: Layout::default(),
            table: None,
            sources: [&[], &[]],
            warps: [WarpSlot::default(); 2],
            tempo: 120.0,
            seed: 7,
            random_phase: 0.0,
        }
    }
}

/// Render `frames` of one voice, cut into segments of `segment` (≤ TICK) within its ticks.
fn render_cut(
    kind: &mut SpectralKind,
    controls: &[Ramp; fields::FIELDS],
    play: &Play<'_>,
    frames: usize,
    segment: usize,
) -> (Vec<f64>, Vec<f64>) {
    kind.start(
        0,
        &Start {
            restart: true,
            phase: 0.0,
            random_phase: play.random_phase,
            seed: play.seed,
            note: 60,
            velocity: 1.0,
        },
    );
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    let mut at = 0;
    while at < frames {
        let tick_end = (at + TICK).min(frames);
        let mut offset = 0;
        while at < tick_end {
            let take = segment.max(1).min(tick_end - at);
            let sources = play.sources.map(|source| {
                if source.is_empty() {
                    source
                } else {
                    &source[at.min(source.len())..(at + take).min(source.len())]
                }
            });
            let frame = OscFrame {
                rate: RATE,
                offset,
                increment: Ramp::hold(play.hz / RATE),
                position: Ramp::hold(play.position),
                warps: play.warps,
                sources,
                curves: [None, None],
                unison: &play.layout,
                factor: 1,
                table: play.table,
                controls,
                held: true,
                tempo_bpm: play.tempo,
            };
            kind.render(
                0,
                &frame,
                &mut left[at..at + take],
                &mut right[at..at + take],
            );
            at += take;
            offset += take;
        }
    }
    (left, right)
}

/// Render `frames` in whole ticks.
fn render(
    kind: &mut SpectralKind,
    controls: &[Ramp; fields::FIELDS],
    play: &Play<'_>,
    frames: usize,
) -> Vec<f64> {
    render_cut(kind, controls, play, frames, TICK).0
}

/// A kind for one voice at 48 kHz, holding `analysis` if there is one.
fn kind_with(analysis: Option<Analysis>) -> SpectralKind {
    let mut kind = SpectralKind::new();
    kind.prepare(RATE, 1);
    kind.set_sample(analysis.map(Arc::new));
    kind
}

/// `signal`'s amplitude at `hz`, through a Hann window (a sinusoid on the frequency reads its
/// amplitude; its neighbours a harmonic away read nothing).
fn level_at(signal: &[f64], hz: f64) -> f64 {
    let n = signal.len();
    let (mut re, mut im, mut sum) = (0.0, 0.0, 0.0);
    for (k, x) in signal.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let t = k as f64;
        #[allow(clippy::cast_precision_loss)]
        let w = 0.5 - 0.5 * (core::f64::consts::TAU * t / n as f64).cos();
        let angle = core::f64::consts::TAU * hz * t / RATE;
        re += x * w * angle.cos();
        im -= x * w * angle.sin();
        sum += w;
    }
    2.0 * re.hypot(im) / sum
}

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-30).log10()
}

/// A sustained tone of `harmonics` (amplitude each) on `f0`, `seconds` long, at 48 kHz.
fn tone(f0: f64, harmonics: &[f64], seconds: f64) -> Vec<f64> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (seconds * RATE) as usize;
    (0..frames)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let t = n as f64 / RATE;
            harmonics
                .iter()
                .enumerate()
                .map(|(h, a)| {
                    #[allow(clippy::cast_precision_loss)]
                    let h = (h + 1) as f64;
                    a * (core::f64::consts::TAU * f0 * h * t + 0.7 * h * h).sin()
                })
                .sum()
        })
        .collect()
}

/// `signal` faded in and out over 100 ms each, so it starts and ends without an onset.
fn faded(mut signal: Vec<f64>) -> Vec<f64> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fade = (0.1 * RATE) as usize;
    let length = signal.len();
    for n in 0..fade.min(length) {
        #[allow(clippy::cast_precision_loss)]
        let gain = 0.5 - 0.5 * (core::f64::consts::PI * n as f64 / fade as f64).cos();
        signal[n] *= gain;
        signal[length - 1 - n] *= gain;
    }
    signal
}

/// The source tone the Verify plays: twelve harmonics, none of them in a tidy ratio.
const LEVELS: [f64; 12] = [
    0.30, 0.22, 0.17, 0.05, 0.11, 0.08, 0.02, 0.06, 0.04, 0.035, 0.01, 0.025,
];

/// ⛔ The source's fundamental: harmonics land on whole bins of a 32,768-point read at 48 kHz.
const F0: f64 = 150.0 * RATE / 32_768.0;

#[test]
fn a_resynthesised_sustained_tone_is_within_half_a_decibel_of_its_source_per_harmonic() {
    // ⛔⛔ TASK-666's Verify. A sustained tone of twelve harmonics, analysed, resynthesised at its
    // own pitch with its scan running: each harmonic's level against the source's, within
    // 0.5 dB — and nothing grown between them.
    let source = tone(F0, &LEVELS, 3.0);
    let analysis = Analysis::of_samples(&source).expect("a tone");
    assert!(
        (analysis.root_hz() - F0).abs() < 1.0,
        "the tone's own pitch: {}",
        analysis.root_hz()
    );
    let root = analysis.root_hz();
    let mut kind = kind_with(Some(analysis));
    let play = Play {
        hz: root,
        ..Play::default()
    };
    let out = render(&mut kind, &controls(&[]), &play, 72_000);
    let window = &out[24_000..24_000 + 32_768];
    let errors: Vec<f64> = LEVELS
        .iter()
        .enumerate()
        .map(|(h, want)| {
            #[allow(clippy::cast_precision_loss)]
            let hz = F0 * (h + 1) as f64;
            db(level_at(window, hz)) - db(*want)
        })
        .collect();
    eprintln!("each harmonic against its source, dB: {errors:.3?}");
    let worst = errors.iter().fold(0.0_f64, |a, b| a.max(b.abs()));
    for (h, error) in errors.iter().enumerate() {
        assert!(
            error.abs() < 0.5,
            "harmonic {}: {:.2} dB against its source",
            h + 1,
            error
        );
    }
    // Between the harmonics: nothing the source did not have, 60 dB down.
    for between in [1.5, 2.5, 4.5, 7.5] {
        let got = level_at(window, F0 * between);
        assert!(
            db(got) < db(LEVELS[0]) - 60.0,
            "{between}: {:.1} dB",
            db(got)
        );
    }
    eprintln!("worst harmonic error: {worst:.3} dB");
}

#[test]
fn a_note_moves_the_pitch_and_the_harmonics_keep_their_levels() {
    // A fifth and an octave up, and a fourth down: every harmonic where the note puts it, its
    // level against the fundamental as the source had it, within a decibel.
    let source = tone(F0, &LEVELS, 3.0);
    let analysis = Analysis::of_samples(&source).expect("a tone");
    let root = analysis.root_hz();
    let mut kind = kind_with(Some(analysis));
    for ratio in [1.5, 2.0, 0.75] {
        let play = Play {
            hz: root * ratio,
            ..Play::default()
        };
        let out = render(&mut kind, &controls(&[]), &play, 72_000);
        let window = &out[24_000..24_000 + 32_768];
        let fundamental = level_at(window, F0 * ratio);
        for (h, want) in LEVELS.iter().enumerate().take(8) {
            #[allow(clippy::cast_precision_loss)]
            let hz = F0 * ratio * (h + 1) as f64;
            let relative = db(level_at(window, hz)) - db(fundamental);
            let wanted = db(*want) - db(LEVELS[0]);
            assert!(
                (relative - wanted).abs() < 1.0,
                "×{ratio} harmonic {}: {relative:.2} dB against {wanted:.2}",
                h + 1
            );
        }
        assert!((db(fundamental) - db(LEVELS[0])).abs() < 1.0, "×{ratio}");
    }
}

#[test]
fn time_and_pitch_are_apart() {
    // Half a second of one pitch and then another: at 100 % the change comes at half a second
    // whatever the note; frozen, it never comes; tempo-locked, it comes where the beat puts it.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let half = (0.5 * RATE) as usize;
    let mut source = tone(F0, &[0.5], 0.5);
    source.extend(tone(F0 * 1.5, &[0.5], 0.5));
    assert_eq!(source.len(), 2 * half);
    let analysis = Analysis::of_samples(&source).expect("two tones");
    let mut kind = kind_with(Some(analysis));
    // When the second tone has taken over, in the output, at a note `ratio` up.
    let change = |kind: &mut SpectralKind, ratio: f64, changes: &[(usize, f64)], tempo: f64| {
        let play = Play {
            hz: F0 * ratio,
            tempo,
            ..Play::default()
        };
        let out = render(kind, &controls(changes), &play, 2 * half);
        (0..2 * half - 2_048)
            .step_by(256)
            .find(|at| {
                let window = &out[*at..at + 2_048];
                level_at(window, F0 * 1.5 * ratio) > level_at(window, F0 * ratio)
            })
            .unwrap_or(usize::MAX)
    };
    let looping = [(fields::LOOP, 0.0)];
    for ratio in [1.0, 2.0, 0.5] {
        let at = change(&mut kind, ratio, &looping, 120.0);
        #[allow(clippy::cast_possible_wrap)]
        let off = at as i64 - half as i64 + 1_024;
        assert!(off.abs() < 2_400, "×{ratio}: changed at {at}");
    }
    // Frozen: never.
    assert_eq!(
        change(
            &mut kind,
            1.0,
            &[(fields::SCAN, 0.0), (fields::LOOP, 0.0)],
            120.0
        ),
        usize::MAX
    );
    // Half speed: at a second, past this render.
    assert_eq!(
        change(
            &mut kind,
            1.0,
            &[(fields::SCAN, 50.0), (fields::LOOP, 0.0)],
            120.0
        ),
        usize::MAX
    );
    // Tempo-locked to one beat at 240 bpm: the whole second in a quarter of one.
    let quick = change(
        &mut kind,
        1.0,
        &[(fields::SYNC, 1.0), (fields::LOOP, 0.0)],
        240.0,
    );
    assert!(quick < half / 2 + 2_400, "locked: {quick}");
}

#[test]
fn transients_are_whole_frames_found_by_one_broadband_onset() {
    // ⛔⛔ D10, pinned. A held tone with a hit in it: the analysis says, frame by frame, where the
    // hit is — one number a frame, no peak sorted — and nowhere else. And at the hit a voice's
    // phases restart from the analysis: the click comes back sharp, where it was; with
    // Transients at 0 nothing restarts and it smears.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let hit = (0.6 * RATE) as usize;
    let mut source = faded(tone(F0, &[0.2, 0.1], 1.2));
    for (n, sample) in source.iter_mut().enumerate().skip(hit).take(48) {
        // A short, loud, decaying burst: every bin at once.
        #[allow(clippy::cast_precision_loss)]
        let decay = (-((n - hit) as f64) / 8.0).exp();
        let sign = if (n - hit).is_multiple_of(2) {
            0.9
        } else {
            -0.9
        };
        *sample += sign * decay;
    }
    let analysis = Analysis::of_samples(&source).expect("a tone with a hit");
    let hit_frame = hit / HOP + 1;
    // ⚠ The tone fades in and out: its start and end are no onsets, the hit is the only one.
    let flagged: Vec<usize> = (0..analysis.frames())
        .filter(|frame| analysis.transient(*frame) > 0.0)
        .collect();
    assert!(!flagged.is_empty(), "the hit was not found");
    for frame in &flagged {
        assert!(
            frame.abs_diff(hit_frame) <= 3,
            "a transient flagged at frame {frame}, the hit is at {hit_frame}: {flagged:?}"
        );
    }
    // The onset is one broadband number a frame: high at the hit, low through the held tone.
    let held = analysis.onset(hit_frame - 20);
    let peak = (hit_frame - 2..=hit_frame + 3)
        .map(|frame| analysis.onset(frame))
        .fold(0.0_f32, f32::max);
    assert!(peak > 4.0 * held.max(0.01), "{peak} against {held}");
    // A held tone alone has none at all.
    let plain = Analysis::of_samples(&faded(tone(F0, &[0.2, 0.1], 1.2))).expect("a tone");
    assert!((0..plain.frames()).all(|frame| plain.transient(frame) == 0.0));

    // Played back at its own pitch: the hit's peak, with the phases reset and without.
    let root = analysis.root_hz();
    let mut kind = kind_with(Some(analysis));
    let play = Play {
        hz: root,
        ..Play::default()
    };
    let crest = |kind: &mut SpectralKind, transients: f64| -> (usize, f64) {
        let out = render(
            kind,
            &controls(&[(fields::TRANSIENTS, transients), (fields::LOOP, 0.0)]),
            &play,
            hit + 9_600,
        );
        out.iter()
            .enumerate()
            .skip(hit - 4_800)
            .map(|(at, x)| (at, x.abs()))
            .fold(
                (0, 0.0),
                |best, now| if now.1 > best.1 { now } else { best },
            )
    };
    let (at, sharp) = crest(&mut kind, 100.0);
    assert!(
        at.abs_diff(hit) < 200,
        "the hit came back at {at}, not {hit}"
    );
    // ⛔ The retired *Transients* (2026-12-05, no live patent) moves nothing: at either end the
    // phases still reset at the hit and no gain is put on it.
    for transients in [0.0, 200.0] {
        let (moved_at, moved) = crest(&mut kind, transients);
        assert_eq!(
            (moved_at, moved.to_bits()),
            (at, sharp.to_bits()),
            "Transients at {transients} changed the hit"
        );
    }
}

#[test]
fn the_harmonic_series_is_clean_and_morphs_with_the_position() {
    // With nothing in its slot, the kind plays the series: a saw at the start, every harmonic at
    // 2/(πh), and nothing between them; at the end a sine.
    let mut kind = kind_with(None);
    let play = Play {
        hz: F0,
        ..Play::default()
    };
    let out = render(&mut kind, &controls(&[]), &play, 48_000);
    let window = &out[8_000..8_000 + 32_768];
    for h in 1..=24 {
        let want = 2.0 / (core::f64::consts::PI * f64::from(h));
        let got = level_at(window, F0 * f64::from(h));
        assert!(
            (db(got) - db(want)).abs() < 0.1,
            "saw harmonic {h}: {got} against {want}"
        );
    }
    for between in [1.5, 3.5, 10.5] {
        assert!(db(level_at(window, F0 * between)) < -90.0, "{between}");
    }
    let sine = Play {
        position: 1.0,
        ..play
    };
    let out = render(&mut kind, &controls(&[]), &sine, 48_000);
    let window = &out[8_000..8_000 + 32_768];
    assert!((level_at(window, F0) - 1.0).abs() < 0.01);
    assert!(db(level_at(window, F0 * 2.0)) < -90.0);
}

#[test]
fn the_table_source_resynthesises_the_table() {
    let mut fft = Fft::default();
    let levels = [1.0, 0.0, 0.33, 0.0, 0.2, 0.1, 0.14];
    let table = build(
        &[Harmonics::sines(|h| {
            levels.get(h - 1).copied().unwrap_or(0.0)
        })],
        Normalise::None,
        &mut fft,
    );
    let mut kind = kind_with(None);
    let play = Play {
        hz: F0,
        table: Some(&table),
        ..Play::default()
    };
    let out = render(
        &mut kind,
        &controls(&[(fields::SOURCE, fields::SOURCE_TABLE as f64)]),
        &play,
        48_000,
    );
    let window = &out[8_000..8_000 + 32_768];
    let scale = level_at(window, F0);
    for (h, want) in levels.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let got = level_at(window, F0 * (h + 1) as f64) / scale;
        if *want > 0.0 {
            assert!(
                (db(got) - db(*want)).abs() < 0.5,
                "table harmonic {}",
                h + 1
            );
        } else {
            assert!(db(got) < -60.0, "table harmonic {} should be silent", h + 1);
        }
    }
}

#[test]
fn an_image_plays_its_rows_as_harmonics_over_time() {
    // Two columns: the fundamental, then harmonic 4.
    let mut data = vec![0_u8; 2 * IMAGE_ROWS];
    data[0] = 255;
    data[IMAGE_ROWS + 3] = 255;
    let image = SpectralImage::new(2, data).expect("an image");
    let mut kind = kind_with(None);
    kind.set_image(Some(Arc::new(ImageSource::new(&image))));
    let play = Play {
        hz: F0,
        ..Play::default()
    };
    // At 100 % the picture takes four seconds: frozen at each end instead.
    let image_source = (fields::SOURCE, fields::SOURCE_IMAGE as f64);
    let frozen = [image_source, (fields::SCAN, 0.0), (fields::LOOP, 0.0)];
    let early = render(&mut kind, &controls(&frozen), &play, 24_000);
    let late = render(
        &mut kind,
        &controls(&frozen),
        &Play {
            position: 1.0,
            ..Play::default()
        },
        24_000,
    );
    let (early, late) = (&early[8_000..24_000], &late[8_000..24_000]);
    assert!(level_at(early, F0) > 100.0 * level_at(early, F0 * 4.0));
    let late_hz = Play::default().hz;
    assert!(level_at(late, late_hz * 4.0) > 100.0 * level_at(late, late_hz));
    // An image source with no image plays the series.
    let mut empty = kind_with(None);
    let out = render(&mut empty, &controls(&[image_source]), &play, 12_000);
    assert!(level_at(&out[4_000..12_000], F0 * 2.0) > 0.1);
}

/// Every spectral warp, filter and source, at its extremes and between, with the waveform warps
/// on top: finite, bounded, and the warps at zero changing nothing.
#[test]
fn every_warp_filter_and_source_runs_clean() {
    let source = tone(F0, &LEVELS, 1.0);
    let analysis = Analysis::of_samples(&source).expect("a tone");
    let mut fft = Fft::default();
    let table = build(
        &[Harmonics::sines(|h| 1.0 / h as f64)],
        Normalise::None,
        &mut fft,
    );
    let listened = tone(F0 * 2.0, &[0.5, 0.25], 1.0);
    let mut kind = kind_with(Some(analysis));
    kind.set_mask(Some([128; MASK_POINTS]));
    let image = SpectralImage::new(1, vec![200; IMAGE_ROWS]).expect("an image");
    kind.set_image(Some(Arc::new(ImageSource::new(&image))));
    let layout_settings = UnisonSettings {
        copies: 4,
        detune: 0.4,
        width: 1.0,
        position_spread: 0.3,
        warp_spread: 0.3,
        spread: Spread::Dense,
        stack: Stack::Octaves,
        ..UnisonSettings::default()
    };
    let layout = Layout::new(&layout_settings, &[0.1; MAX_UNISON]);
    let base = Play {
        hz: F0,
        table: Some(&table),
        sources: [&listened, &listened],
        layout,
        ..Play::default()
    };
    for source in 0..fields::SOURCES.len() {
        for warp in 0..fields::WARPS.len() {
            for amount in [-100.0, -40.0, 60.0, 100.0] {
                #[allow(clippy::cast_precision_loss)]
                let changes = [
                    (fields::SOURCE, source as f64),
                    (fields::WARP1, warp as f64),
                    (fields::WARP1_AMOUNT, amount),
                    (fields::WARP2, ((warp + 7) % fields::WARPS.len()) as f64),
                    (fields::WARP2_AMOUNT, -amount / 2.0),
                    (fields::LOW_CUT, 60.0),
                    (fields::HIGH_CUT, 12_000.0),
                    (fields::PHASE_LOCK, if amount > 0.0 { 1.0 } else { 0.0 }),
                ];
                let (left, right) = render_cut(&mut kind, &controls(&changes), &base, 6_000, 32);
                for x in left.iter().chain(&right) {
                    assert!(
                        x.is_finite() && x.abs() < 64.0,
                        "source {source} warp {warp} {amount}: {x}"
                    );
                }
            }
        }
        for filter in 0..fields::FILTERS.len() {
            #[allow(clippy::cast_precision_loss)]
            let changes = [
                (fields::SOURCE, source as f64),
                (fields::FILTER, filter as f64),
                (fields::WIDTH, 30.0),
                (fields::CUTOFF, 900.0),
                (fields::MIX, 70.0),
            ];
            let mut play = Play { ..base };
            play.warps = [
                WarpSlot {
                    warp: WaveformWarp::SoftClip,
                    amount: Ramp::hold(0.5),
                },
                WarpSlot {
                    warp: WaveformWarp::LowPass,
                    amount: Ramp::hold(0.3),
                },
            ];
            let (left, right) = render_cut(&mut kind, &controls(&changes), &play, 6_000, 32);
            for x in left.iter().chain(&right) {
                assert!(
                    x.is_finite() && x.abs() < 64.0,
                    "source {source} filter {filter}: {x}"
                );
            }
        }
    }
    // A warp at zero and the filter off change nothing. ⚠ But Formant Hold: at zero it holds the
    // formants where the source had them, which is a change whenever the note is not the
    // source's own pitch.
    let plain = Play {
        hz: F0,
        ..Play::default()
    };
    let reference = render(&mut kind, &controls(&[]), &plain, 9_600);
    for warp in 1..fields::WARPS.len() {
        if Warp::ALL[warp] == Warp::FormantHold {
            continue;
        }
        #[allow(clippy::cast_precision_loss)]
        let zero = render(
            &mut kind,
            &controls(&[(fields::WARP1, warp as f64)]),
            &plain,
            9_600,
        );
        assert_eq!(zero, reference, "warp {} at zero", fields::WARPS[warp]);
    }
}

#[test]
fn the_warps_do_what_their_names_say() {
    let mut kind = kind_with(None);
    let play = Play {
        hz: F0,
        ..Play::default()
    };
    let measure = |kind: &mut SpectralKind, changes: &[(usize, f64)], hz: f64| -> f64 {
        let out = render(kind, &controls(changes), &play, 48_000);
        level_at(&out[8_000..8_000 + 32_768], hz)
    };
    let warp = |slot: Warp, amount: f64| {
        [
            (
                fields::WARP1,
                Warp::ALL.iter().position(|w| *w == slot).unwrap_or(0) as f64,
            ),
            (fields::WARP1_AMOUNT, amount),
        ]
    };
    // Odd/Even at 100 %: the second harmonic gone, the third kept.
    let changes = warp(Warp::OddEven, 100.0);
    assert!(db(measure(&mut kind, &changes, F0 * 2.0)) < -60.0);
    assert!(measure(&mut kind, &changes, F0 * 3.0) > 0.15);
    // Partials at 100 %: the fundamental alone.
    let changes = warp(Warp::Partials, 100.0);
    assert!(db(measure(&mut kind, &changes, F0 * 2.0)) < -60.0);
    assert!(measure(&mut kind, &changes, F0) > 0.5);
    // Shift by +50 %: every partial up a fixed 500 Hz.
    let changes = warp(Warp::Shift, 50.0);
    assert!(measure(&mut kind, &changes, F0 + 500.0) > 0.5);
    assert!(db(measure(&mut kind, &changes, F0)) < -60.0);
    // Tilt down: the tenth harmonic quieter than a saw's.
    let changes = warp(Warp::Tilt, -50.0);
    let tilted = measure(&mut kind, &changes, F0 * 10.0);
    assert!(db(tilted) < db(2.0 / (core::f64::consts::PI * 10.0)) - 15.0);
    // The band: nothing under the low cut or over the high one.
    let band = [(fields::LOW_CUT, 1_000.0), (fields::HIGH_CUT, 3_000.0)];
    assert!(db(measure(&mut kind, &band, F0)) < -60.0);
    assert!(measure(&mut kind, &band, F0 * 9.0) > 0.05);
    assert!(db(measure(&mut kind, &band, F0 * 20.0)) < -60.0);
    // The low pass: the top gone, the bottom kept.
    let low_pass = [
        (fields::FILTER, 1.0),
        (fields::CUTOFF, 1_000.0),
        (fields::WIDTH, 0.0),
    ];
    assert!(measure(&mut kind, &low_pass, F0) > 0.5);
    assert!(db(measure(&mut kind, &low_pass, F0 * 12.0)) < -60.0);
    // Vocode from a source with one loud band: this oscillator's partials there, little else.
    let modulator = tone(F0 * 9.0, &[0.6], 1.2);
    let vocoding = Play {
        hz: F0,
        sources: [&modulator, &[]],
        ..Play::default()
    };
    let out = render(
        &mut kind,
        &controls(&warp(Warp::Vocode, 100.0)),
        &vocoding,
        48_000,
    );
    let window = &out[8_000..8_000 + 32_768];
    assert!(level_at(window, F0 * 9.0) > 10.0 * level_at(window, F0));
}

/// ⛔⛔ **Formant Hold and Formant Move are held until 2032-06-28** — the owner's choice of
/// 2026-12-07 (`docs/legal/decisions-2026-12-07-m12.md` § 2, Native Instruments' US 8,750,530 B2):
/// both moved a partial by its own spectral envelope's level against the envelope elsewhere. A
/// patch saved on either loads and plays as if the slot were off, at any amount. ⚠ Red before
/// the hold: on a note off the source's pitch, Formant Hold changed the sound even at zero.
#[test]
fn formant_hold_and_move_are_held_and_play_as_off() {
    let mut kind = kind_with(None);
    let play = Play {
        hz: F0,
        ..Play::default()
    };
    let off = render(&mut kind, &controls(&[]), &play, 9_600);
    for warp in [Warp::FormantHold, Warp::FormantMove] {
        let at = Warp::ALL.iter().position(|w| *w == warp).unwrap_or(0) as f64;
        for amount in [-100.0, 0.0, 50.0, 100.0] {
            let held = render(
                &mut kind,
                &controls(&[(fields::WARP1, at), (fields::WARP1_AMOUNT, amount)]),
                &play,
                9_600,
            );
            assert_eq!(held, off, "{warp:?} at {amount} % changed the sound");
        }
    }
}

/// A modulator with two formants on [`F0`]: 40 harmonics, loud around 660 Hz and 2.2 kHz, a
/// floor of 0.02 between them.
fn two_formants() -> Vec<f64> {
    let peak = |hz: f64, at: f64, level: f64| {
        let octaves = (hz / at).log2();
        level * (-(octaves * octaves) / (2.0 * 0.15 * 0.15)).exp()
    };
    let levels: Vec<f64> = (1..=40)
        .map(|h| {
            let hz = F0 * f64::from(h);
            0.02 + peak(hz, 660.0, 0.3) + peak(hz, 2_200.0, 0.15)
        })
        .collect();
    tone(F0, &levels, 1.2)
}

/// ⛔⛔ **Vocode is a classic channel vocoder** — the owner's choice of 2026-12-07
/// (`docs/legal/decisions-2026-12-07-m12.md` § 1, US 8,750,530 B2): each band of this oscillator
/// is multiplied by the other oscillator's level in that band, and is never divided by this
/// oscillator's own envelope. So one modulator gives a saw and a triangle the same gain at every
/// harmonic they share. ⚠ Red before the change: dividing by the carrier's own envelope gave the
/// triangle's harmonics up to about 17 dB more gain than the saw's.
#[test]
fn vocode_multiplies_by_the_other_s_bands_and_never_reads_its_own_envelope() {
    let mut kind = kind_with(None);
    let modulator = two_formants();
    let vocode = controls(&[
        (
            fields::WARP1,
            Warp::ALL
                .iter()
                .position(|w| *w == Warp::Vocode)
                .unwrap_or(0) as f64,
        ),
        (fields::WARP1_AMOUNT, 100.0),
    ]);
    let mut gain = |position: f64, h: f64| {
        let dry = Play {
            hz: F0,
            position,
            ..Play::default()
        };
        let wet = Play {
            sources: [&modulator, &[]],
            ..dry
        };
        let plain = render(&mut kind, &controls(&[]), &dry, 48_000);
        let out = render(&mut kind, &vocode, &wet, 48_000);
        level_at(&out[8_000..8_000 + 32_768], F0 * h)
            / level_at(&plain[8_000..8_000 + 32_768], F0 * h)
    };
    for h in [1.0, 3.0, 5.0, 7.0, 9.0, 11.0] {
        let (saw, triangle) = (gain(0.0, h), gain(2.0 / 3.0, h));
        assert!(
            (db(saw) - db(triangle)).abs() < 0.5,
            "⛔ harmonic {h}: the saw got {:.1} dB, the triangle {:.1} dB — the gain read the \
             oscillator's own envelope",
            db(saw),
            db(triangle)
        );
    }
    // ⛔ And it vocodes: the formants come through (the modulator's own contrast is 24 dB).
    let (formant, valley) = (gain(0.0, 3.0), gain(0.0, 6.0));
    assert!(
        db(formant) - db(valley) > 12.0,
        "the 660 Hz formant {:.1} dB over the 1.3 kHz valley",
        db(formant) - db(valley)
    );
}

#[test]
fn unison_spreads_the_copies_and_holds_the_level() {
    let source = tone(F0, &LEVELS, 2.0);
    let analysis = Analysis::of_samples(&source).expect("a tone");
    let root = analysis.root_hz();
    let mut kind = kind_with(Some(analysis));
    let settings = UnisonSettings {
        copies: MAX_UNISON,
        detune: 0.3,
        width: 1.0,
        ..UnisonSettings::default()
    };
    let layout = Layout::new(&settings, &[0.0; MAX_UNISON]);
    let wide = Play {
        hz: root,
        layout,
        random_phase: 1.0,
        ..Play::default()
    };
    let (left, right) = render_cut(&mut kind, &controls(&[]), &wide, 48_000, TICK);
    let one = render(
        &mut kind,
        &controls(&[]),
        &Play {
            hz: root,
            ..Play::default()
        },
        48_000,
    );
    let power = |x: &[f64]| x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64;
    let ratio = db(power(&left[12_000..]).sqrt()) - db(power(&one[12_000..]).sqrt());
    assert!(
        ratio.abs() < 4.0,
        "sixteen copies against one: {ratio:.1} dB"
    );
    // The two sides differ: the copies are spread.
    let difference: f64 = left.iter().zip(&right).map(|(l, r)| (l - r).abs()).sum();
    assert!(difference > 1.0);
}

#[test]
fn a_voice_sounds_the_same_however_its_segments_are_cut() {
    // ⛔ The frames fall at the voice's own hops: rendered a sample at a time, or seven, or a
    // whole tick, the same bits.
    let source = tone(F0, &LEVELS, 1.0);
    let analysis = Analysis::of_samples(&source).expect("a tone");
    let mut kind = kind_with(Some(analysis));
    let listened = tone(F0 * 3.0, &[0.4], 1.0);
    let play = Play {
        hz: 300.0,
        sources: [&listened, &[]],
        ..Play::default()
    };
    let changes = [
        (fields::WARP1, 16.0),
        (fields::WARP1_AMOUNT, 70.0),
        (fields::WARP2, 6.0),
        (fields::WARP2_AMOUNT, 40.0),
        (fields::SCAN, 73.0),
    ];
    let whole = render_cut(&mut kind, &controls(&changes), &play, 9_000, TICK);
    for segment in [1, 7] {
        let cut = render_cut(&mut kind, &controls(&changes), &play, 9_000, segment);
        assert_eq!(cut, whole, "segments of {segment}");
    }
}

#[test]
#[ignore = "a measurement, not a gate: run it alone with --ignored --nocapture"]
fn the_spectral_kinds_cost_measured() {
    // Eight voices of three Spectral oscillators (a sample each), at one copy and at sixteen,
    // in 128-frame blocks for two seconds at 48 kHz: the mean and the slowest block against the
    // block's period, each block its least over three fresh passes.
    use crate::device::{Block, Context, NoteMessage, TimedNote, CHANNELS};
    const FRAMES: usize = 128;
    const BLOCKS: usize = 750;
    let spec = crate::registry::find("wavetable").expect("on the roster");
    let id = |name: &str| spec.index_of(name).expect("a control");
    let source = tone(F0, &LEVELS, 3.0);
    let lane: Vec<f32> = source.iter().map(|x| *x as f32).collect();
    let sample = Arc::new(crate::sample::SampleData::from_lanes(
        lane.clone(),
        lane,
        RATE,
    ));
    for (copies, warps) in [(1.0, false), (16.0, false), (16.0, true)] {
        let mut values = vec![(id("voices"), 8.0), (id("env1_release"), 2_000.0)];
        for n in 1..=3 {
            values.extend([
                (id(&format!("osc{n}_on")), 1.0),
                (id(&format!("osc{n}_kind")), 4.0),
                (id(&format!("osc{n}_unison")), copies),
                (id(&format!("osc{n}_detune")), 40.0),
            ]);
            if warps {
                values.extend([
                    (id(&format!("osc{n}_spectral_warp1")), 2.0),
                    (id(&format!("osc{n}_spectral_warp1_amount")), 30.0),
                    (id(&format!("osc{n}_spectral_warp2")), 4.0),
                    (id(&format!("osc{n}_spectral_warp2_amount")), 20.0),
                    (id(&format!("osc{n}_spectral_filter")), 1.0),
                ]);
            }
        }
        let mut least = vec![f64::MAX; BLOCKS];
        for _ in 0..3 {
            let mut synth =
                crate::registry::build_with("wavetable", &values, RATE, FRAMES).expect("built");
            for n in 0..3 {
                let slot = super::super::SAMPLE_SLOTS
                    .iter()
                    .position(|slot| slot.id == format!("osc{}_spectral", n + 1))
                    .expect("a slot");
                synth.load_sample(slot, Some(Arc::clone(&sample)));
            }
            let chord: Vec<TimedNote> = (0..8_u8)
                .map(|n| TimedNote {
                    frame: u32::from(n) * 5,
                    message: NoteMessage::on(40 + n * 5, 0.9),
                })
                .collect();
            let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
            for (block, slot) in least.iter_mut().enumerate() {
                let notes: &[TimedNote] = if block == 0 { &chord } else { &[] };
                let (head, rest) = lanes.split_at_mut(FRAMES);
                let mut frame = Block {
                    lanes: [head, rest],
                    notes,
                    context: Context {
                        sample_rate: RATE,
                        rolling: true,
                        ..Context::default()
                    },
                };
                let started = std::time::Instant::now();
                synth.process(&mut frame);
                *slot = slot.min(started.elapsed().as_secs_f64());
            }
        }
        let period = FRAMES as f64 / RATE;
        let mean = least.iter().sum::<f64>() / BLOCKS as f64;
        let slowest = least.iter().copied().fold(0.0, f64::max);
        eprintln!(
            "8 voices × 3 spectral oscillators × {copies} copies{}: mean {:.1} % of the block, slowest {:.1} %",
            if warps { " (stretch, formant, low pass)" } else { "" },
            100.0 * mean / period,
            100.0 * slowest / period
        );
    }
}

#[test]
fn a_sample_is_analysed_on_its_own_grid_and_bounded() {
    // Any rate in: the analysis is on 48 kHz bins, its pitch found, its length capped.
    let at_44 = crate::sample::SampleData::from_lanes(
        tone(F0, &[0.5], 1.0).iter().map(|x| *x as f32).collect(),
        tone(F0, &[0.5], 1.0).iter().map(|x| *x as f32).collect(),
        44_100.0,
    );
    let analysis = Analysis::of(&Arc::new(at_44)).expect("a sample");
    // Recorded at 48 kHz but said to be 44.1: it plays 48/44.1 lower, and its root says so.
    let expected = F0 * 44_100.0 / 48_000.0;
    assert!(
        (analysis.root_hz() - expected).abs() < 1.5,
        "{}",
        analysis.root_hz()
    );
    assert_eq!(analysis.frame(0).len(), BINS);
    assert!(analysis.frame(analysis.frames()).is_empty());
    let empty = crate::sample::SampleData::from_lanes(Vec::new(), Vec::new(), 48_000.0);
    assert!(Analysis::of(&Arc::new(empty)).is_none());
    let long = vec![0.0; (analysis::MAX_SECONDS * RATE) as usize + 9_600];
    let capped = Analysis::of_samples(&long).expect("silence is a sample");
    assert!((capped.seconds() - analysis::MAX_SECONDS).abs() < 1e-9);
    assert!(Analysis::of_samples(&[]).is_none());
}

#[test]
fn a_region_on_whole_bins_keeps_both_edges_whichever_way_a_rounding_falls() {
    // ⛔ Found by the Verify: a harmonic exactly on a bin (the eighth, at bin 75) came back 1.6 dB
    // low when the note's ratio to the sample's pitch rounded a part in 10¹⁴ one way — the
    // region's last bin, half its lobe, fell outside the range written. Both ways now.
    let source = tone(F0, &LEVELS, 3.0);
    let analysis = Analysis::of_samples(&source).expect("a tone");
    let root = analysis.root_hz();
    let mut kind = kind_with(Some(analysis));
    for nudge in [1.0 - 4.0 * f64::EPSILON, 1.0, 1.0 + 4.0 * f64::EPSILON] {
        let play = Play {
            hz: root * nudge,
            ..Play::default()
        };
        let out = render(&mut kind, &controls(&[]), &play, 56_000);
        let window = &out[16_000..16_000 + 32_768];
        let error = db(level_at(window, F0 * 8.0)) - db(LEVELS[7]);
        assert!(error.abs() < 0.1, "×{nudge}: {error:.2} dB");
    }
}
