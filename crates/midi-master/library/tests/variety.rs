//! ⛔⛔ **NO TWO ALIKE IN A SET** (TASK-235). Mike, 2026-09-30: *"ensure they
//! don't sound alike or have the same type of waveform for any sample in my
//! library across a set, so that way they are all unique from one another in
//! trap bass's, piano keys, etc., etc."*
//!
//! A **set** is what the library puts side by side:
//! - each family on each factory shelf (the trap basses, the leads, the pads…),
//!   at the signature variation;
//! - the variations of one bass instrument in one genre (the numbered presets a
//!   producer scrolls: *Trap Reese Bass 01–24*);
//! - each drum lane across the default kits.
//!
//! Every member is rendered on one fixed phrase (three notes across its range,
//! two velocities) and every pair is compared three ways:
//! - **spectrum:** the log-band spectrum's shape, in dB, averaged over the notes;
//! - **envelope:** attack time and the time to fall 20 dB, as log ratios;
//! - **waveform:** the first eight harmonics' magnitude profile on the middle note.
//!
//! A pair under the spectrum floor **and** the envelope floor sounds alike; a
//! pair whose harmonic profiles coincide shares a waveform. Either fails,
//! naming both.
//!
//! ⚠ The floors were measured first (`measure_the_sets`, below, run by hand) and
//! set at the owner's word of 2026-11-02 (*"a"*: measure, set the floors,
//! re-voice what is too close, and put the closest remaining pairs on his
//! Desktop to hear).

use std::collections::BTreeMap;

use freally_library::audition::{NoteEvent, NoteRenderer, Toner};
use freally_library::presets::{
    Collection, Family, Genre, Instrument, PresetId, VARIATIONS_PER_COMBO,
};

const RATE: f32 = 22_050.0;
/// Each note's slot: held 0.3 s, then 0.3 s of its tail.
const SLOT: f64 = 0.6;
const HOLD: f64 = 0.3;
const VELOCITIES: [u8; 2] = [64, 112];
const BANDS: usize = 36;

/// What one sound is, for comparing it with its neighbours.
#[derive(Clone)]
struct Print {
    /// Per note, the band spectrum's shape in dB (normalised to its own total).
    spectra: Vec<[f32; BANDS]>,
    /// Per note, (attack seconds, seconds from the peak to 20 dB under it).
    envelopes: Vec<(f32, f32)>,
    /// The middle note's first eight harmonics, normalised to sum to one;
    /// `None` for an unpitched hit, which has no harmonics to compare.
    harmonics: Option<[f32; 8]>,
}

fn band_edges() -> [f32; BANDS + 1] {
    let (lo, hi) = (40.0f32, 10_000.0f32);
    let mut edges = [0.0; BANDS + 1];
    for (i, edge) in edges.iter_mut().enumerate() {
        *edge = lo * (hi / lo).powf(i as f32 / BANDS as f32);
    }
    edges
}

fn spectrum_of(segment: &[f32]) -> [f32; BANDS] {
    const N: usize = 4096;
    let edges = band_edges();
    let mut power = [0.0f64; BANDS];
    for start in [0usize, N / 2] {
        let mut window = vec![0.0f32; N];
        for (i, w) in window.iter_mut().enumerate() {
            let s = segment.get(start + i).copied().unwrap_or(0.0);
            let hann = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos();
            *w = s * hann;
        }
        let mag = synth::fft::magnitude_spectrum(&window);
        for (k, m) in mag.iter().enumerate().skip(1) {
            let hz = k as f32 * RATE / N as f32;
            if let Some(b) = (0..BANDS).find(|&b| hz >= edges[b] && hz < edges[b + 1]) {
                power[b] += f64::from(m * m);
            }
        }
    }
    let total: f64 = power.iter().sum::<f64>().max(1e-30);
    let mut out = [0.0f32; BANDS];
    for (o, p) in out.iter_mut().zip(power) {
        *o = (10.0 * (p / total).max(1e-9).log10()) as f32;
    }
    out
}

fn envelope_of(segment: &[f32]) -> (f32, f32) {
    let frame = (0.005 * RATE) as usize;
    let rms: Vec<f32> = segment
        .chunks(frame)
        .map(|c| (c.iter().map(|s| s * s).sum::<f32>() / c.len().max(1) as f32).sqrt())
        .collect();
    let (peak_at, peak) =
        rms.iter().copied().enumerate().fold(
            (0, 0.0f32),
            |best, (i, v)| if v > best.1 { (i, v) } else { best },
        );
    if peak <= 1e-6 {
        return (0.0, 0.0);
    }
    let attack = rms.iter().position(|&v| v >= 0.9 * peak).unwrap_or(peak_at);
    let fall = rms[peak_at..]
        .iter()
        .position(|&v| v < peak * 0.1)
        .unwrap_or(rms.len() - peak_at);
    (
        attack as f32 * frame as f32 / RATE,
        fall as f32 * frame as f32 / RATE,
    )
}

fn harmonics_of(segment: &[f32], note: u8) -> [f32; 8] {
    let f0 = 440.0 * 2f32.powf((f32::from(note) - 69.0) / 12.0);
    let body = &segment[(0.03 * RATE) as usize..(0.28 * RATE) as usize];
    let mut out = [0.0f32; 8];
    for (h, o) in out.iter_mut().enumerate() {
        let hz = f0 * (h + 1) as f32;
        if hz >= RATE / 2.0 {
            continue;
        }
        let w = std::f32::consts::TAU * hz / RATE;
        let coeff = 2.0 * w.cos();
        let (mut s1, mut s2) = (0.0f32, 0.0f32);
        for &v in body {
            let s0 = v + coeff * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        *o = (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0).sqrt();
    }
    let total: f32 = out.iter().sum::<f32>().max(1e-9);
    out.map(|m| m / total)
}

/// The three notes a member plays: an octave under its audition note, the
/// note, an octave over.
fn phrase(instrument: Instrument) -> [u8; 3] {
    let at = instrument.audition_note().clamp(33, 96);
    [at - 12, at, at + 12]
}

fn print(renderer: &mut NoteRenderer, preset: PresetId) -> Print {
    let notes = phrase(preset.instrument);
    let mut events = Vec::new();
    for (v, &velocity) in VELOCITIES.iter().enumerate() {
        for (n, &pitch) in notes.iter().enumerate() {
            events.push(NoteEvent {
                at: (v * notes.len() + n) as f64 * SLOT,
                hold: HOLD,
                pitch,
                velocity,
            });
        }
    }
    let out = renderer.render(Toner::Preset(preset), &events, &[], (SLOT - HOLD) as f32);
    let mono: Vec<f32> = out
        .left
        .iter()
        .zip(&out.right)
        .map(|(l, r)| 0.5 * (l + r))
        .collect();
    let slot = (SLOT * f64::from(RATE)) as usize;
    let segment = |i: usize| -> Vec<f32> {
        let start = i * slot;
        (start..start + slot)
            .map(|k| mono.get(k).copied().unwrap_or(0.0))
            .collect()
    };
    let mut spectra = Vec::new();
    let mut envelopes = Vec::new();
    for i in 0..events.len() {
        let s = segment(i);
        spectra.push(spectrum_of(&s));
        envelopes.push(envelope_of(&s));
    }
    // The middle note, loud.
    let harmonics = Some(harmonics_of(&segment(notes.len() + 1), notes[1]));
    Print {
        spectra,
        envelopes,
        harmonics,
    }
}

/// (spectrum dB, envelope log-ratio, harmonic L1) between two sounds.
fn distance(a: &Print, b: &Print) -> (f32, f32, f32) {
    let spectrum = a
        .spectra
        .iter()
        .zip(&b.spectra)
        .map(|(x, y)| {
            (x.iter().zip(y).map(|(p, q)| (p - q).powi(2)).sum::<f32>() / BANDS as f32).sqrt()
        })
        .sum::<f32>()
        / a.spectra.len() as f32;
    let ratio = |p: f32, q: f32, eps: f32| ((p + eps) / (q + eps)).ln().abs();
    let envelope = a
        .envelopes
        .iter()
        .zip(&b.envelopes)
        .map(|(x, y)| 0.5 * (ratio(x.0, y.0, 0.005) + ratio(x.1, y.1, 0.02)))
        .sum::<f32>()
        / a.envelopes.len() as f32;
    // ⚠ Two unpitched hits have no waveform to share: their distance is
    // infinite on this axis, so only spectrum and envelope judge them.
    let harmonic = match (a.harmonics, b.harmonics) {
        (Some(x), Some(y)) => x.iter().zip(&y).map(|(p, q)| (p - q).abs()).sum(),
        _ => f32::INFINITY,
    };
    (spectrum, envelope, harmonic)
}

/// A pair that sounds alike: close in spectrum **and** in envelope.
const SPECTRUM_FLOOR: f32 = 1.5;
const ENVELOPE_FLOOR: f32 = 0.05;
/// A pair that shares a waveform: harmonic profiles within this L1, **and**
/// spectra within 1.5 × the spectrum floor. ⚠ The profile is read on one note,
/// so on its own it can match two sounds that differ everywhere else: Contra
/// Bow and Low Fiddle play two octaves under the written note, their profiles
/// there are mostly noise and matched (0.008), while their six notes' spectra
/// sit 2.9 dB apart, which is a difference anyone hears.
const HARMONIC_FLOOR: f32 = 0.01;

fn alike((spectrum, envelope, harmonic): (f32, f32, f32)) -> Option<&'static str> {
    if spectrum < SPECTRUM_FLOOR && envelope < ENVELOPE_FLOOR {
        Some("sound alike")
    } else if harmonic < HARMONIC_FLOOR && spectrum < 1.5 * SPECTRUM_FLOOR {
        Some("share a waveform")
    } else {
        None
    }
}

/// Every pair of a set, closest first.
fn pairs(members: &[(String, Print)]) -> Vec<(f32, f32, f32, &str, &str)> {
    let mut out = Vec::new();
    for i in 0..members.len() {
        for j in i + 1..members.len() {
            let (s, e, h) = distance(&members[i].1, &members[j].1);
            out.push((s, e, h, members[i].0.as_str(), members[j].0.as_str()));
        }
    }
    out.sort_by(|a, b| (a.0 + 10.0 * a.1).total_cmp(&(b.0 + 10.0 * b.1)));
    out
}

/// Each family on each factory shelf, at the signature variation, in one genre.
fn shelf_sets(genre: Genre) -> BTreeMap<String, Vec<(String, Print)>> {
    let mut renderer = NoteRenderer::new(RATE);
    let mut sets: BTreeMap<String, Vec<(String, Print)>> = BTreeMap::new();
    for &instrument in Instrument::ALL {
        let family = instrument.family();
        if family == Family::Percussion || family == Family::Fx {
            continue; // unpitched: the drum lanes are their own set
        }
        let preset = PresetId::new(instrument, genre, 0);
        let key = format!("{:?} / {}", instrument.collection(), family.name());
        sets.entry(key)
            .or_default()
            .push((preset.name(), print(&mut renderer, preset)));
    }
    sets
}

/// The variations of each bass instrument, in one genre.
fn bass_sets(genre: Genre) -> BTreeMap<String, Vec<(String, Print)>> {
    let mut renderer = NoteRenderer::new(RATE);
    let mut sets = BTreeMap::new();
    for &instrument in Instrument::ALL {
        if instrument.family() != Family::Bass {
            continue;
        }
        let members = (0..VARIATIONS_PER_COMBO)
            .map(|v| {
                let preset = PresetId::new(instrument, genre, v);
                (preset.name(), print(&mut renderer, preset))
            })
            .collect();
        sets.insert(format!("{} {}", genre.name(), instrument.name()), members);
    }
    sets
}

/// The prints of a one-shot: its spectrum and envelope as one "note".
fn one_shot(samples: &[f32]) -> Print {
    let segment: Vec<f32> = (0..(SLOT * f64::from(RATE)) as usize)
        .map(|i| samples.get(i).copied().unwrap_or(0.0))
        .collect();
    Print {
        spectra: vec![spectrum_of(&segment)],
        envelopes: vec![envelope_of(&segment)],
        harmonics: None,
    }
}

/// Each drum lane across the default kits.
fn lane_sets() -> BTreeMap<String, Vec<(String, Print)>> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/kits");
    let mut sets: BTreeMap<String, Vec<(String, Print)>> = BTreeMap::new();
    let mut kits: Vec<_> = std::fs::read_dir(&dir)
        .expect("data/kits")
        .map(|e| e.expect("entry").path())
        .collect();
    kits.sort();
    for kit in kits {
        let manifest: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(kit.join("kit.json")).expect("kit.json"))
                .expect("kit.json parses");
        let name = manifest["name"].as_str().unwrap_or("?").to_owned();
        for pad in manifest["pads"].as_array().expect("pads") {
            let lane = pad["lane"].as_str().unwrap_or_default();
            if matches!(lane, "melody" | "counter" | "chords" | "bass") {
                continue; // pitched: those are the genre defaults, checked above
            }
            // ⚠ `subLow` is the 808's clean sine layer, by design a plain sine:
            // two sines differ only in pitch and length, and each kit's 808
            // character is its `sub` lane, which is judged.
            if lane == "subLow" {
                continue;
            }
            let bytes = std::fs::read(kit.join(pad["file"].as_str().unwrap_or_default()))
                .expect("a pad's file");
            let audio = freally_library::wav_probe::decode_wav(&bytes).expect("a kit WAV decodes");
            // Down to the comparison rate, by picking every n-th sample: the
            // shape of a hit is what is compared, not its fine detail.
            let step = (audio.sample_rate as f32 / RATE).round().max(1.0) as usize;
            let mono: Vec<f32> = audio.samples.iter().step_by(step).copied().collect();
            sets.entry(lane.to_owned())
                .or_default()
                .push((format!("{name} {lane}"), one_shot(&mono)));
        }
    }
    sets
}

fn verdict(kind: &str, sets: &BTreeMap<String, Vec<(String, Print)>>) -> Vec<String> {
    let mut wrong = Vec::new();
    for (set, members) in sets {
        for (s, e, h, a, b) in pairs(members) {
            if let Some(why) = alike((s, e, h)) {
                wrong.push(format!(
                    "{kind} {set}: {a} and {b} {why} (spectrum {s:.2} dB, envelope {e:.3}, harmonics {h:.3})"
                ));
            }
        }
    }
    wrong
}

/// The measurement the floors were set from (run by hand, prints).
///
/// ```text
/// cargo test -p freally-library --test variety measure_the_sets -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a measurement that prints; run by hand"]
fn measure_the_sets() {
    let report = |kind: &str, sets: &BTreeMap<String, Vec<(String, Print)>>| {
        let mut all: Vec<(f32, f32, f32, String, String, String)> = Vec::new();
        for (set, members) in sets {
            for (s, e, h, a, b) in pairs(members) {
                all.push((s, e, h, set.clone(), a.to_owned(), b.to_owned()));
            }
        }
        all.sort_by(|x, y| (x.0 + 10.0 * x.1).total_cmp(&(y.0 + 10.0 * y.1)));
        println!(
            "\n== {kind}: {} sets, {} pairs; the 25 closest",
            sets.len(),
            all.len()
        );
        for (s, e, h, set, a, b) in all.iter().take(25) {
            println!("  {s:6.2} dB {e:6.3} env {h:6.3} harm  [{set}] {a} | {b}");
        }
        let mut by_harm: Vec<_> = all.iter().map(|x| x.2).collect();
        by_harm.sort_by(f32::total_cmp);
        println!(
            "  harmonic L1, lowest five: {:?}",
            &by_harm[..by_harm.len().min(5)]
        );
    };
    report("lanes", &lane_sets());
    report("bass variations (Trap)", &bass_sets(Genre::Trap));
    report("shelves (House)", &shelf_sets(Genre::House));
}

#[test]
fn no_two_drum_hits_in_a_lane_sound_alike_across_the_kits() {
    let wrong = verdict("lane", &lane_sets());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn no_two_variations_of_a_bass_sound_alike() {
    let wrong = verdict("bass", &bass_sets(Genre::Trap));
    assert!(
        wrong.is_empty(),
        "{} pair(s):\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn no_two_instruments_of_a_family_on_a_shelf_sound_alike() {
    let wrong = verdict("shelf", &shelf_sets(Genre::House));
    assert!(
        wrong.is_empty(),
        "{} pair(s):\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn the_comparison_tells_two_sounds_apart_and_one_from_itself() {
    // ⚠ The gate's own proof: a sound is at distance zero from itself, so any
    // two identical members fail; two different instruments are far apart.
    let mut renderer = NoteRenderer::new(RATE);
    let reese = print(
        &mut renderer,
        PresetId::new(Instrument::ReeseBass, Genre::Trap, 3),
    );
    let again = print(
        &mut renderer,
        PresetId::new(Instrument::ReeseBass, Genre::Trap, 3),
    );
    let upright = print(
        &mut renderer,
        PresetId::new(Instrument::UprightBass, Genre::Trap, 3),
    );
    assert!(
        alike(distance(&reese, &again)).is_some(),
        "a sound is not alike itself"
    );
    assert!(
        alike(distance(&reese, &upright)).is_none(),
        "a Reese and an upright called alike"
    );
    let _ = Collection::Factory;
}

/// ⛔⛔ **THE SWEEP THAT WENT WITH THE SYNTH TAB, BACK** (TASK-235: *"the existing
/// checks … keep running"*). `synth::pack::variety` was deleted with the SYNTH
/// tab on 2026-09-21 (`f63660c8`), and `variety.yml` kept running a filter that
/// matched nothing, green on zero tests. Every preset of every genre: none
/// silent, none carrying DC, and no two variations of one instrument in one
/// genre the same render. ~2½ hours on one machine, so `variety.yml` runs it
/// whole (`--include-ignored`), never sharded.
#[test]
#[ignore = "every preset of every genre: variety.yml runs it whole"]
fn every_preset_sounds_once_carries_no_dc_and_no_two_are_one_render() {
    use std::collections::HashSet;
    const MAX_DC: f32 = 0.02;
    let mut engine = synth::engine::SynthEngine::new(RATE);
    let mut wrong = Vec::new();
    for &genre in Genre::ALL {
        for &instrument in Instrument::ALL {
            let mut seen: HashSet<Vec<i32>> = HashSet::new();
            for variation in 0..VARIATIONS_PER_COMBO {
                let preset = PresetId::new(instrument, genre, variation);
                let Some(slot) =
                    freally_library::slot::render_slot_held(&mut engine, preset, 0.35, 0.9)
                else {
                    wrong.push(format!("{} does not render", preset.name()));
                    continue;
                };
                let mono: Vec<f32> = slot
                    .samples
                    .chunks_exact(2)
                    .map(|p| 0.5 * (p[0] + p[1]))
                    .collect();
                let n = mono.len().max(1) as f32;
                let peak = mono.iter().fold(0.0f32, |w, s| w.max(s.abs()));
                let mean = mono.iter().sum::<f32>() / n;
                if peak < 1e-3 {
                    wrong.push(format!("{} is silent", preset.name()));
                }
                if mean.abs() > MAX_DC {
                    wrong.push(format!("{} carries DC {mean:.3}", preset.name()));
                }
                // The same render, to four significant figures of its first
                // thousand samples' shape: a duplicate, not a near neighbour
                // (the perceptual sets above judge those).
                let key: Vec<i32> = mono
                    .iter()
                    .take(1000)
                    .map(|s| (s * 10_000.0) as i32)
                    .collect();
                if !seen.insert(key) {
                    wrong.push(format!(
                        "{} is the same render as another variation",
                        preset.name()
                    ));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} preset(s):\n{}",
        wrong.len(),
        wrong
            .iter()
            .take(60)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// ⛔ **No preset is built with a rectifying warp** (Mike, 2026-09-01: *"cross-check
/// my entire library for the `WarpMode::Mirror` bug"*). Reads the patch, so it
/// walks every preset of every genre without rendering.
#[test]
#[ignore = "every preset of every genre: variety.yml runs it whole"]
fn no_preset_in_the_library_is_built_with_a_rectifying_warp() {
    use synth::oscillator::WarpMode;
    let mut offenders = Vec::new();
    for &genre in Genre::ALL {
        for &instrument in Instrument::ALL {
            for variation in 0..VARIATIONS_PER_COMBO {
                let preset = PresetId::new(instrument, genre, variation);
                let patch = preset.build();
                if patch.osc_a.warp == WarpMode::Mirror || patch.osc_b.warp == WarpMode::Mirror {
                    offenders.push(preset.name());
                }
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "{} rectify: {:?}",
        offenders.len(),
        &offenders[..offenders.len().min(20)]
    );
}

/// The closest pairs that remain, as WAVs for the owner to hear (his *"a"* of
/// 2026-11-02). Writes into `$FMM_PAIRS_DIR`.
///
/// ```text
/// FMM_PAIRS_DIR=<folder> cargo test -p freally-library --test variety the_closest_pairs_to_hear -- --ignored
/// ```
#[test]
#[ignore = "writes WAVs for a person; run by hand"]
fn the_closest_pairs_to_hear() {
    let Some(dir) = std::env::var_os("FMM_PAIRS_DIR").map(std::path::PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let mut renderer = NoteRenderer::new(44_100.0);
    let mut write = |name: &str, preset: PresetId| {
        let notes = phrase(preset.instrument);
        let events: Vec<NoteEvent> = notes
            .iter()
            .enumerate()
            .map(|(n, &pitch)| NoteEvent {
                at: n as f64 * 0.9,
                hold: 0.6,
                pitch,
                velocity: 100,
            })
            .collect();
        let out = renderer.render(Toner::Preset(preset), &events, &[], 1.0);
        let stereo: Vec<f32> = out
            .left
            .iter()
            .zip(&out.right)
            .flat_map(|(l, r)| [*l, *r])
            .collect();
        let peak = stereo.iter().fold(0.0f32, |p, s| p.max(s.abs())).max(1e-6);
        let level: Vec<f32> = stereo.iter().map(|s| s * 0.8 / peak).collect();
        let format = freally_encode::AudioFormat {
            container: freally_encode::Container::Wav,
            depth: freally_encode::Depth::Pcm24,
            rate: 44_100,
        };
        std::fs::write(
            dir.join(format!("{name}.wav")),
            freally_encode::wav(&level, format, &[]),
        )
        .unwrap();
    };
    let named = |name: &str| -> PresetId {
        let (stem, number) = name.rsplit_once(' ').expect("a numbered preset");
        let variation: usize = number.parse::<usize>().expect("its number") - 1;
        for &genre in [Genre::Trap, Genre::House].iter() {
            for &instrument in Instrument::ALL {
                let p = PresetId::new(instrument, genre, variation);
                if p.name().rsplit_once(' ').map(|(s, _)| s) == Some(stem) {
                    return p;
                }
            }
        }
        panic!("no preset named {name}");
    };
    let mut lines = Vec::new();
    for (kind, sets) in [
        ("bass", bass_sets(Genre::Trap)),
        ("shelf", shelf_sets(Genre::House)),
    ] {
        let mut all = Vec::new();
        for (set, members) in &sets {
            for (s, e, h, a, b) in pairs(members) {
                all.push((s, e, h, set.clone(), a.to_owned(), b.to_owned()));
            }
        }
        all.sort_by(|x, y| (x.0 + 10.0 * x.1).total_cmp(&(y.0 + 10.0 * y.1)));
        for (rank, (s, e, _, set, a, b)) in all.into_iter().take(6).enumerate() {
            write(&format!("{kind} {} A - {a}", rank + 1), named(&a));
            write(&format!("{kind} {} B - {b}", rank + 1), named(&b));
            lines.push(format!(
                "{kind} {}: {a} and {b} ({set}): spectrum {s:.2} dB, envelope {e:.3}",
                rank + 1
            ));
        }
    }
    std::fs::write(
        dir.join("README.txt"),
        format!(
            "The closest pairs left in the library after TASK-235, closest first. Each \
         plays three notes. The gate passes them (spectrum floor {SPECTRUM_FLOOR} dB, \
         envelope floor {ENVELOPE_FLOOR}); if any pair sounds like one sound to you, \
         say which and the floor moves.\n\n{}\n",
            lines.join("\n")
        ),
    )
    .unwrap();
}
