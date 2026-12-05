//! ⛔ TASK-240's verify: the reference reading, measured on a song rendered
//! here, where the truth is known. No third-party audio enters the repository
//! (Phase 6.7's rule): the song is MIDI Master's own drum machine and synths.
//!
//! The song: 140 BPM, 4/4, F minor, sixteen bars in two sections of eight. The
//! chords cycle i–VI–III–VII (F minor, D♭, A♭, E♭), one a bar. Section A is
//! a pad over a sparse beat; section B adds a bass, a busier beat and open hats.

use engine::midi::gm_drum_note;
use engine::pattern::Lane;
use freally_encode::wav_probe::DecodedAudio;
use freally_extract::reference::{self, ReferenceReading};
use freally_library::audition::{NoteEvent, NoteRenderer, Toner};
use freally_library::drumkit::Machine;
use freally_library::presets::{Genre, Instrument, PresetId};

const SR: f32 = 44_100.0;
const BPM: f32 = 140.0;
const BARS: u32 = 16;
const BEAT: f64 = 60.0 / BPM as f64;
const BAR: f64 = 4.0 * BEAT;
/// Before beat one, so the grid has a lead-in to find (ask 9's beat one).
const LEAD_IN: f64 = 0.5;

/// (root midi in octave 3, major) per bar of the cycle: Fm, Db, Ab, Eb.
const CYCLE: [(u8, bool); 4] = [(53, false), (49, true), (56, true), (51, true)];

fn chord_notes(root: u8, major: bool) -> [u8; 3] {
    [root, root + if major { 4 } else { 3 }, root + 7]
}

/// The 808 kick one-shot the song is built from, at `rate`.
fn one_shot_kick(rate: f32) -> Vec<f32> {
    let out = NoteRenderer::new(rate).render(
        Toner::DrumMachine(Machine::Tr808),
        &[NoteEvent {
            at: 0.0,
            hold: 0.1,
            pitch: gm_drum_note(Lane::Kick),
            velocity: 112,
        }],
        &[],
        1.0,
    );
    out.left
        .iter()
        .zip(&out.right)
        .map(|(l, r)| 0.5 * (l + r))
        .collect()
}

struct Truth {
    hits: Vec<(Lane, f64)>,
}

fn render_song() -> (Vec<f32>, Truth) {
    render_song_of(BARS)
}

/// The song at `bars` bars: sections of eight, alternating sparse and busy.
fn render_song_of(bars: u32) -> (Vec<f32>, Truth) {
    let mut renderer = NoteRenderer::new(SR);
    let len = ((LEAD_IN + f64::from(bars) * BAR + 2.0) * f64::from(SR)) as usize;
    let mut mix = vec![0.0f32; len];
    let mut add = |left: &[f32], right: &[f32], gain: f32| {
        for (i, (l, r)) in left.iter().zip(right).enumerate() {
            if let Some(m) = mix.get_mut(i) {
                *m += gain * 0.5 * (l + r);
            }
        }
    };

    // Drums.
    let mut hits: Vec<(Lane, f64)> = Vec::new();
    for bar in 0..bars {
        let start = LEAD_IN + f64::from(bar) * BAR;
        let busy = (bar / 8) % 2 == 1;
        let kicks: &[f64] = if busy {
            &[0.0, 1.0, 2.0, 2.5, 3.0]
        } else {
            &[0.0, 2.5]
        };
        for k in kicks {
            hits.push((Lane::Kick, start + k * BEAT));
        }
        for s in [1.0, 3.0] {
            hits.push((Lane::Snare, start + s * BEAT));
        }
        let step = if busy { 0.25 } else { 0.5 };
        let mut at = 0.0f64;
        while at < 4.0 {
            let open = busy && (at - at.floor() - 0.5).abs() < 1e-6;
            hits.push((
                if open { Lane::OpenHat } else { Lane::ClosedHat },
                start + at * BEAT,
            ));
            at += step;
        }
    }
    // ⚠ Mixed the way a record is: the snare up front (rendered alone and sat
    // at a record's level), the hats under it. A first cut at one level buried
    // the 808 snare under its own hats and the pad, which no mix does.
    let events = |snare: bool| -> Vec<NoteEvent> {
        hits.iter()
            .filter(|(lane, _)| (*lane == Lane::Snare) == snare)
            .map(|&(lane, at)| NoteEvent {
                at,
                hold: 0.1,
                pitch: gm_drum_note(lane),
                velocity: if lane == Lane::ClosedHat { 70 } else { 112 },
            })
            .collect()
    };
    // ⚠ The kick as a record plays one: the same one-shot on every hit, as a
    // sampler does, so TASK-241's stack can be held to that very one-shot.
    let others: Vec<NoteEvent> = events(false)
        .into_iter()
        .filter(|e| e.pitch != gm_drum_note(Lane::Kick))
        .collect();
    let drums = renderer.render(Toner::DrumMachine(Machine::Tr808), &others, &[], 1.0);
    add(&drums.left, &drums.right, 0.9);
    let kick = one_shot_kick(SR);
    let mut kicks = vec![0.0f32; len];
    for &(lane, at) in &hits {
        if lane == Lane::Kick {
            let start = (at * f64::from(SR)) as usize;
            for (i, s) in kick.iter().enumerate() {
                if let Some(k) = kicks.get_mut(start + i) {
                    *k += s;
                }
            }
        }
    }
    add(&kicks, &kicks, 0.9);
    let snares = renderer.render(Toner::DrumMachine(Machine::Tr808), &events(true), &[], 1.0);
    add(&snares.left, &snares.right, 2.0);

    // Chords: a pad, one a bar.
    let mut chords = Vec::new();
    let mut bass = Vec::new();
    for bar in 0..bars {
        let (root, major) = CYCLE[(bar % 4) as usize];
        let at = LEAD_IN + f64::from(bar) * BAR;
        for pitch in chord_notes(root, major) {
            chords.push(NoteEvent {
                at,
                hold: BAR * 0.95,
                pitch,
                velocity: 90,
            });
        }
        if (bar / 8) % 2 == 1 {
            for beat in 0..4 {
                bass.push(NoteEvent {
                    at: at + f64::from(beat) * BEAT,
                    hold: BEAT * 0.8,
                    pitch: root - 24,
                    velocity: 100,
                });
            }
        }
    }
    let pad = renderer.render(
        Toner::Preset(PresetId::new(Instrument::StringPad, Genre::Trap, 0)),
        &chords,
        &[],
        1.0,
    );
    add(&pad.left, &pad.right, 0.6);
    let low = renderer.render(
        Toner::Preset(PresetId::new(Instrument::PluckBass, Genre::Trap, 0)),
        &bass,
        &[],
        1.0,
    );
    add(&low.left, &low.right, 0.8);

    let peak = mix.iter().fold(0.0f32, |p, s| p.max(s.abs())).max(1e-6);
    for s in &mut mix {
        *s *= 0.9 / peak;
    }
    (mix, Truth { hits })
}

/// F-measure of the read hits of `lanes` against the truth's, ±40 ms.
fn f_measure(reading: &ReferenceReading, truth: &Truth, lanes: &[Lane]) -> f32 {
    let read: Vec<f64> = reading
        .hits
        .iter()
        .filter(|h| lanes.contains(&h.lane))
        .map(|h| f64::from(h.seconds))
        .collect();
    let want: Vec<f64> = truth
        .hits
        .iter()
        .filter(|h| lanes.contains(&h.0))
        .map(|h| h.1)
        .collect();
    if read.is_empty() || want.is_empty() {
        return 0.0;
    }
    let found = want
        .iter()
        .filter(|w| read.iter().any(|r| (r - *w).abs() < 0.04))
        .count();
    let right = read
        .iter()
        .filter(|r| want.iter().any(|w| (*r - w).abs() < 0.04))
        .count();
    let recall = found as f32 / want.len() as f32;
    let precision = right as f32 / read.len() as f32;
    if recall + precision == 0.0 {
        0.0
    } else {
        2.0 * recall * precision / (recall + precision)
    }
}

#[test]
fn a_song_rendered_here_is_read_back_as_it_was_made() {
    let (mix, truth) = render_song();
    let audio = DecodedAudio {
        samples: mix,
        sample_rate: SR as u32,
    };
    let started = std::time::Instant::now();
    let reading = reference::read(&audio, 120.0).expect("the song reads");
    let took = started.elapsed();
    let chords_right = reading
        .chords
        .iter()
        .filter(|c| {
            // The bar the reading calls `c.bar` starts at its own beat one;
            // compare against the chord sounding at that bar's middle.
            let mid = f64::from(reading.bar_start(c.bar)) + BAR / 2.0;
            let bar = ((mid - LEAD_IN) / BAR).floor();
            if bar < 0.0 {
                return false;
            }
            let (root, major) = CYCLE[(bar as usize) % 4];
            c.root == root % 12 && c.major == major
        })
        .count();
    let chord_share = chords_right as f32 / reading.chords.len().max(1) as f32;
    let kick = f_measure(&reading, &truth, &[Lane::Kick]);
    let snare = f_measure(&reading, &truth, &[Lane::Snare, Lane::Clap]);
    let hats = f_measure(&reading, &truth, &[Lane::ClosedHat, Lane::OpenHat]);
    let mut cuts = Vec::new();
    let mut at = 0u32;
    for length in &reading.sections {
        at += length;
        cuts.push(at);
    }
    println!(
        "reading: {:.2} BPM (measured {}), beat one {:.3} s, key {:?}, {} bars, sections {:?}, \
         chords right {:.0} %, F kick {:.2} snare {:.2} hats {:.2}, read in {:.2} s",
        reading.bpm,
        reading.bpm_measured,
        reading.beat_one,
        reading.key,
        reading.bars,
        reading.sections,
        chord_share * 100.0,
        kick,
        snare,
        hats,
        took.as_secs_f32()
    );

    assert!((reading.bpm - BPM).abs() < 0.5, "tempo {}", reading.bpm);
    assert!(
        (f64::from(reading.beat_one) - LEAD_IN).abs() < 0.02,
        "beat one {}",
        reading.beat_one
    );
    assert_eq!(reading.bars, BARS, "bars");
    assert_eq!(reading.key, Some((5, true)), "the key is F minor");
    assert!(
        chord_share >= 0.9,
        "chords right on {:.0} % of bars",
        chord_share * 100.0
    ); // measured 100 %
    assert!(
        cuts.iter().any(|c| c.abs_diff(8) <= 1),
        "the section change at bar 8 was not found: {:?}",
        reading.sections
    );
    assert!(kick >= 0.8, "kick F {kick}"); // measured 0.86
    assert!(snare >= 0.9, "snare F {snare}"); // measured 1.00
    assert!(hats >= 0.85, "hats F {hats}"); // measured 0.91
}

#[test]
fn a_reference_longer_than_ten_minutes_is_refused() {
    let audio = DecodedAudio {
        samples: vec![0.01; (reference::RATE as usize) * 605],
        sample_rate: reference::RATE,
    };
    match reference::read(&audio, 120.0) {
        Ok(_) => panic!("a song past ten minutes was read"),
        Err(refused) => assert!(refused.contains("10 minutes"), "{refused}"),
    }
}

/// The shape of a hit: its log-band spectrum (24 bands, 30–200 Hz, as
/// shares in dB) and its 10 ms envelope, normalised to its peak.
fn shape(hit: &[f32], rate: f32) -> (Vec<f32>, Vec<f32>) {
    const N: usize = 4096;
    let mut re: Vec<f32> = (0..N).map(|i| hit.get(i).copied().unwrap_or(0.0)).collect();
    let mut im = vec![0.0f32; N];
    freally_extract::reference::fft(&mut re, &mut im, false);
    let mut bands = [0.0f64; 24];
    for k in 1..N / 2 {
        let hz = k as f32 * rate / N as f32;
        if !(30.0..200.0).contains(&hz) {
            continue;
        }
        let b = ((hz / 30.0).ln() / (200.0f32 / 30.0).ln() * 24.0) as usize;
        bands[b.min(23)] += f64::from(re[k] * re[k] + im[k] * im[k]);
    }
    let total: f64 = bands.iter().sum::<f64>().max(1e-30);
    let spectrum = bands
        .iter()
        .map(|p| (10.0 * (p / total).max(1e-9).log10()) as f32)
        .collect();
    let frame = (0.01 * rate) as usize;
    let env: Vec<f32> = hit
        .chunks(frame)
        .take(40)
        .map(|c| (c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32).sqrt())
        .collect();
    let peak = env.iter().copied().fold(0.0f32, f32::max).max(1e-9);
    (spectrum, env.iter().map(|e| e / peak).collect())
}

/// ⛔ TASK-241's verify: the kick stacked out of the song is the kick that was
/// played, within a written tolerance of the one-shot rendered alone.
#[test]
fn the_stacked_kick_is_the_kick_that_was_played() {
    let (mix, _) = render_song();
    let audio = DecodedAudio {
        samples: mix,
        sample_rate: SR as u32,
    };
    let reading = reference::read(&audio, 120.0).expect("the song reads");
    let whole: Vec<f32> = reading
        .percussive
        .iter()
        .zip(&reading.harmonic)
        .map(|(p, h)| p + h)
        .collect();
    let stacked = reference::stack(&reading, &whole);
    let kick = stacked
        .iter()
        .find(|s| s.lane == Lane::Kick)
        .expect("a stacked kick");

    let rate = reference::RATE as f32;
    let mono = one_shot_kick(rate);
    // ⚠ In the band the kick was stacked from (`reference::stack`).
    let truth =
        freally_extract::bands::band(&mono, reference::RATE, None, Some(reference::KICK_BAND));

    let (spec_a, env_a) = shape(&kick.samples, rate);
    let (spec_b, env_b) = shape(&truth, rate);
    // ⚠ Judged where the kick sounds: the bands within 20 dB of its loudest,
    // and never a band too narrow at this resolution to hold an FFT bin.
    let top = spec_b.iter().copied().fold(f32::MIN, f32::max);
    let judged: Vec<(f32, f32)> = spec_a
        .iter()
        .zip(&spec_b)
        .filter(|(a, b)| **b > top - 20.0 && **a > -80.0 && **b > -80.0)
        .map(|(a, b)| (*a, *b))
        .collect();
    let spectrum_db = (judged.iter().map(|(a, b)| (a - b).powi(2)).sum::<f32>()
        / judged.len().max(1) as f32)
        .sqrt();
    let n = env_a.len().min(env_b.len());
    let envelope = env_a[..n]
        .iter()
        .zip(&env_b[..n])
        .map(|(a, b)| (a - b).abs())
        .sum::<f32>()
        / n as f32;
    println!(
        "stacked kick from {} hits: spectrum {spectrum_db:.2} dB, envelope {envelope:.3}",
        kick.hits
    );
    assert!(kick.hits >= 4, "too few clean kicks: {}", kick.hits);
    // Measured 2026-11-02: about 4 dB and 0.14, from 32 hits.
    assert!(
        spectrum_db < 6.0,
        "the stacked kick's spectrum is {spectrum_db:.2} dB off"
    );
    assert!(
        envelope < 0.2,
        "the stacked kick's envelope is {envelope:.3} off"
    );
}

/// ⛔ TASK-242's verify, from a song: the kick stacked out of the rendered
/// song, fitted on the drum machine, sounds like the kick that was played.
#[test]
fn the_kick_fitted_from_the_song_sounds_like_the_one_played() {
    let (mix, _) = render_song();
    let audio = DecodedAudio {
        samples: mix,
        sample_rate: SR as u32,
    };
    let reading = reference::read(&audio, 120.0).expect("the song reads");
    let whole: Vec<f32> = reading
        .percussive
        .iter()
        .zip(&reading.harmonic)
        .map(|(p, h)| p + h)
        .collect();
    let stacked = reference::stack(&reading, &whole);
    let kick = stacked
        .iter()
        .find(|s| s.lane == Lane::Kick)
        .expect("a stacked kick");
    let rate = reference::RATE as f32;
    let band = (0.0, reference::KICK_BAND);
    let (recipe, sound) =
        freally_library::reference_kit::fit_lane(Lane::Kick, &kick.samples, band, rate, 3, 320)
            .expect("the kick fits");

    // ⚠ At one loudness: the song was normalised, so the stack is quieter than
    // the one-shot it was built from, and the question is its shape.
    let level = |x: Vec<f32>| -> Vec<f32> {
        let rms = (x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32)
            .sqrt()
            .max(1e-9);
        x.iter().map(|s| s / rms * 0.1).collect()
    };
    let played = level(freally_extract::bands::band(
        &one_shot_kick(rate),
        reference::RATE,
        None,
        Some(band.1),
    ));
    let fitted = level(freally_extract::bands::band(
        &sound,
        reference::RATE,
        None,
        Some(band.1),
    ));
    let d = freally_match::distance(&fitted[..played.len().min(fitted.len())], &played, rate);
    println!(
        "kick fitted from the song: {:?} {:?}, {d:.3} from the one played",
        recipe.machine, recipe.knobs
    );
    // Measured 2026-11-02: 0.75 (an 808 at tune +1.1, decay 0.79).
    assert!(d < 0.9, "the fitted kick is {d:.3} from the one played");
}

/// The time for a three-minute song: read, stacked, every lane fitted and every
/// line's sound matched (the Reference card's whole wait, TASK-250).
///
/// ⛔ **The budget, measured on the owner's machine 2026-11-02, release build:**
/// 105 bars read in 5.8 s, four lanes stacked and fitted by 16.0 s, two lines'
/// sounds matched, **35.8 s in all**. The bound below is three times that, so a
/// slower machine passes and a regression that doubles the work does not
/// hide; the card's own timeout is ten minutes.
/// Heavy (it renders three minutes first), so run by hand; the number goes in
/// the Done block and the panel's budget (TASK-250).
///
/// ```text
/// cargo test -p freally-library --release --test reference_reading three_minute -- --ignored --nocapture
/// ```
#[test]
#[ignore = "renders three minutes of song; run by hand for the budget"]
fn a_three_minute_song_is_read_and_its_kit_fitted_within_the_budget() {
    let bars = (180.0 / BAR).ceil() as u32;
    let (mix, _) = render_song_of(bars);
    let audio = DecodedAudio {
        samples: mix,
        sample_rate: SR as u32,
    };
    let started = std::time::Instant::now();
    let reading = reference::read(&audio, 120.0).expect("the song reads");
    let read = started.elapsed();
    let whole: Vec<f32> = reading
        .percussive
        .iter()
        .zip(&reading.harmonic)
        .map(|(p, h)| p + h)
        .collect();
    let stacked = reference::stack(&reading, &whole);
    let rate = reference::RATE as f32;
    let mut fitted = 0;
    for lane in &stacked {
        let band = if lane.lane == Lane::Kick {
            (0.0, reference::KICK_BAND)
        } else {
            (1_500.0, rate / 2.0)
        };
        if freally_library::reference_kit::fit_lane(lane.lane, &lane.samples, band, rate, 1, 320)
            .is_some()
        {
            fitted += 1;
        }
    }
    let kit = started.elapsed();

    // ⛔ And the sounds, as the panel's job matches them: each line's notes in
    // seconds, its estimate, and a match at the plugin's budget (240 renders).
    let per_bar = engine::pattern::ticks_per_bar_of(reading.time_sig_num, reading.time_sig_den);
    let mut matched = 0;
    for track in [&reading.bass, &reading.melody, &reading.counter]
        .into_iter()
        .flatten()
    {
        let at =
            |tick: u32| reading.beat_one + tick as f32 / per_bar as f32 * reading.bar_seconds();
        let notes: Vec<freally_library::reference_sounds::LineNote> = track
            .notes
            .iter()
            .map(|n| freally_library::reference_sounds::LineNote {
                start: at(n.start_tick),
                length: at(n.len_ticks) - reading.beat_one,
                pitch: n.pitch,
            })
            .collect();
        if freally_library::reference_sounds::match_line(
            "bass",
            &notes,
            &reading.harmonic,
            rate,
            1,
            240,
            0,
        )
        .is_some()
        {
            matched += 1;
        }
    }
    let total = started.elapsed();
    println!(
        "three minutes ({bars} bars): read in {:.2} s, {} lanes stacked and {fitted} fitted by {:.2} s, {matched} sounds matched, all in {:.2} s",
        read.as_secs_f32(),
        stacked.len(),
        kit.as_secs_f32(),
        total.as_secs_f32()
    );
    assert!(total.as_secs_f32() < 110.0, "{:.1} s", total.as_secs_f32());
}

/// Every dataset file's bytes, hashed, so a reading can be shown to touch none.
fn dataset_hash() -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data");
    let mut stack = vec![root];
    let mut files = Vec::new();
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("data/").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "json") {
                files.push(path);
            }
        }
    }
    files.sort();
    for file in files {
        std::fs::read(&file).expect("a data file").hash(&mut hasher);
    }
    hasher.finish()
}

/// ⛔ TASK-244's verify: the song rendered here at 140 BPM in F minor sets
/// those dials and its chord track; a generator conforms to it; and the
/// dataset's files hash the same before and after (rule 3).
#[test]
fn the_pocket_sets_the_dials_and_the_chords_and_touches_no_dataset() {
    let before = dataset_hash();
    let (mix, _) = render_song();
    let audio = DecodedAudio {
        samples: mix,
        sample_rate: SR as u32,
    };
    let pocket = reference::read(&audio, 120.0)
        .expect("the song reads")
        .pocket();
    println!("pocket: {pocket:?}");
    assert!((pocket.bpm - BPM).abs() < 0.5);
    assert_eq!((pocket.time_sig_num, pocket.time_sig_den), (4, 4));
    assert_eq!(
        (pocket.key_root, pocket.scale),
        (5, engine::pattern::Scale::NaturalMinor)
    );
    assert_eq!(&pocket.chord_track[..4], ["i", "VI", "III", "VII"]);
    assert_eq!(pocket.sections, vec![8, 8]);

    // A model whose own progression is something else plays the song's.
    let mut model: engine::StyleModel = serde_json::from_value(serde_json::json!({
        "id": "pocket-test", "type": "genre", "name": "Pocket Test",
        "chords": {
            "progressionFamilies": [{ "roman": ["iv", "V"], "weight": 1 }],
            "harmonicRhythm": "2_bars_per_chord"
        }
    }))
    .expect("a model");
    model
        .blocks
        .entry("chords".into())
        .or_insert(serde_json::json!({}));
    let ctx = engine::SessionContext {
        bpm: pocket.bpm,
        key_root: pocket.key_root,
        scale: pocket.scale,
        bars: 8,
        chord_track: Some(pocket.chord_track.clone()),
        ..engine::SessionContext::default()
    };
    let played = engine::generators::chords::generate(&model, &ctx, 3);
    let roots: Vec<u8> = played.events.iter().map(|e| e.root).collect();
    assert_eq!(
        roots,
        vec![5, 1, 8, 3, 5, 1, 8, 3],
        "the chords did not conform"
    );

    assert_eq!(dataset_hash(), before, "a reading changed the dataset");
}
