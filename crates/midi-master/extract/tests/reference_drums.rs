//! ⛔⛔ **THE DRUM REFERENCE, MEASURED AGAIN ON E-GMD** (the legal register's
//! flag *MIDI Master's tuning constants*, re-measured 2026-12-05).
//!
//! `drums.rs`'s thresholds sit between the medians of labelled hits: how much of
//! a kick is under 120 Hz, how long a tom rings against a snare, how short a
//! kit's hits typically are. They were first measured in September 2026 on
//! one-shots from purchased sample packs, which the owner's rules forbid in any
//! statistic. The owner chose the replacement (2026-12-04): **E-GMD**, Google
//! Magenta's Expanded Groove MIDI Dataset, **CC BY 4.0** (credited in
//! `docs/legal-review.md` and the credits), human performances on a set of
//! acoustic and electronic kits with every hit's MIDI beside its audio. Its
//! `808 Simple` and `909 Simple` kits are the drum-machine reference.
//!
//! ⛔ **Nothing from E-GMD is in this repository.** The recordings are read at
//! development time from `FREALLY_REFERENCES` (a folder outside every
//! repository: `<FREALLY_REFERENCES>/E-GMD/e-gmd-v1.0.0/…` with its CSV); the
//! test is `#[ignore]`d and returns silently when the folder is absent, so CI
//! and every other machine are unaffected. What crosses into the code is the
//! handful of medians this prints. `scripts/reference-audio.test.mjs` holds
//! that no reference recording is ever tracked.
//!
//! ▶ **A hit is measured only where the performance leaves it alone**: no other
//! note within [`BEFORE`] before it or [`AFTER`] after it, so the one-shot the
//! classifier reads is that drum and nothing else, cut from the performance by
//! the MIDI that played it.
//!
//! Run: `FREALLY_REFERENCES=<folder> cargo test -p freally-extract --test
//! reference_drums -- --ignored --nocapture`

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use freally_extract::decode::decode_file;
use freally_extract::drums;
use freally_extract::onsets::{analyse, detect, Onset};

/// Nothing else struck this long before a hit, in seconds. ⚠ Half a second,
/// not less: an 808 kick still rings a quarter-second on, and a hat cut from
/// under its tail reads as a kick (the first run, at 80 ms, filed 67 % of the
/// 808 kit's hats that way).
const BEFORE: f32 = 0.5;
/// ...or this long after it.
const AFTER: f32 = 0.35;

fn references() -> Option<PathBuf> {
    let root = std::env::var("FREALLY_REFERENCES").ok()?;
    let dir = Path::new(&root).join("E-GMD").join("e-gmd-v1.0.0");
    dir.is_dir().then_some(dir)
}

/// What E-GMD's MIDI note names, as the labels `drums.rs`'s comments use.
fn label(pitch: u8) -> Option<&'static str> {
    Some(match pitch {
        36 => "Kick",
        38 | 40 => "Snare",
        39 => "Clap",
        42 | 22 | 44 => "ClosedHat",
        46 | 26 => "OpenHat",
        43 | 58 | 45 | 47 | 48 | 50 => "Tom",
        49 | 55 | 57 | 52 => "Crash",
        51 | 59 | 53 => "Ride",
        _ => return None,
    })
}

/// The group a kit is measured in.
fn group(kit: &str) -> &'static str {
    match kit {
        "808 Simple" => "machine-808",
        "909 Simple" => "machine-909",
        "Ele-Drum" => "electronic",
        _ => "acoustic",
    }
}

/// Every note-on (velocity > 0) in a standard MIDI file, in seconds.
fn notes(bytes: &[u8]) -> Vec<(f32, u8)> {
    let Ok(smf) = midly::Smf::parse(bytes) else {
        return Vec::new();
    };
    let midly::Timing::Metrical(ppq) = smf.header.timing else {
        return Vec::new();
    };
    let ppq = f64::from(ppq.as_int());
    // Merge every track's events on absolute ticks, tempo changes included.
    let mut events: Vec<(u64, Option<u32>, Option<u8>)> = Vec::new();
    for track in &smf.tracks {
        let mut tick = 0u64;
        for event in track {
            tick += u64::from(event.delta.as_int());
            match event.kind {
                midly::TrackEventKind::Meta(midly::MetaMessage::Tempo(t)) => {
                    events.push((tick, Some(t.as_int()), None));
                }
                midly::TrackEventKind::Midi {
                    message: midly::MidiMessage::NoteOn { key, vel },
                    ..
                } if vel.as_int() > 0 => events.push((tick, None, Some(key.as_int()))),
                _ => {}
            }
        }
    }
    events.sort_by_key(|e| (e.0, e.1.is_none()));
    let (mut tempo, mut last_tick, mut seconds) = (500_000.0f64, 0u64, 0.0f64);
    let mut out = Vec::new();
    for (tick, set_tempo, key) in events {
        #[allow(clippy::cast_precision_loss)]
        let delta = (tick - last_tick) as f64;
        seconds += delta / ppq * tempo / 1_000_000.0;
        last_tick = tick;
        if let Some(t) = set_tempo {
            tempo = f64::from(t);
        }
        if let Some(k) = key {
            #[allow(clippy::cast_possible_truncation)]
            out.push((seconds as f32, k));
        }
    }
    out
}

/// One measured hit: low, body, presence and air shares, decay, the share of
/// the bottom (under 400 Hz) that is under 120 Hz, the share above 2 kHz.
type Row = [f32; 7];

fn row(hit: &Onset) -> Row {
    let total = (hit.low + hit.body + hit.presence + hit.air).max(f32::MIN_POSITIVE);
    let bottom = (hit.low + hit.body).max(f32::MIN_POSITIVE);
    [
        hit.low_share(),
        hit.body_share(),
        hit.presence / total,
        hit.air / total,
        hit.decay,
        hit.low / bottom,
        hit.high_share(),
    ]
}

/// The old bench's t20, in ms: 10 ms frames, from the loudest, the first under
/// a tenth of it (−20 dB). `drummachine.rs`'s hats were matched on it.
fn t20_ms(x: &[f32], rate: f32) -> f32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let hop = ((rate * 0.010) as usize).max(1);
    let frames: Vec<f32> = x
        .chunks(hop)
        .map(|c| {
            #[allow(clippy::cast_precision_loss)]
            let n = c.len() as f32;
            (c.iter().map(|v| v * v).sum::<f32>() / n).sqrt()
        })
        .collect();
    let top = frames.iter().copied().fold(0.0f32, f32::max).max(1e-9);
    let apex = frames
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(i, _)| i);
    #[allow(clippy::cast_precision_loss)]
    frames
        .iter()
        .skip(apex)
        .position(|&f| f < top * 0.1)
        .map_or(frames.len() as f32 * 10.0, |i| (i + apex) as f32 * 10.0)
}

/// Two one-pole high-passes at `cutoff`: above 6 kHz only hats and cymbals
/// sound, so a kick or a tom after an open hat cannot hold its t20 up.
fn highpass2(x: &[f32], rate: f32, cutoff: f32) -> Vec<f32> {
    let rc = 1.0 / (std::f32::consts::TAU * cutoff);
    let a = rc / (rc + 1.0 / rate);
    let mut out = x.to_vec();
    for _ in 0..2 {
        let (mut px, mut py) = (0.0f32, 0.0f32);
        for v in &mut out {
            let y = a * (py + *v - px);
            px = *v;
            py = y;
            *v = y;
        }
    }
    out
}

fn quantile(rows: &[Row], at: usize, q: f32) -> f32 {
    let mut v: Vec<f32> = rows.iter().map(|r| r[at]).collect();
    v.sort_by(f32::total_cmp);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let i = ((v.len() - 1) as f32 * q).round() as usize;
    v[i]
}

#[test]
#[ignore = "measures E-GMD on this machine (FREALLY_REFERENCES)"]
fn zz_egmd_drum_medians() {
    let Some(dir) = references() else {
        println!("set FREALLY_REFERENCES to the folder holding E-GMD/e-gmd-v1.0.0");
        return;
    };
    let csv = std::fs::read_to_string(dir.join("e-gmd-v1.0.0.csv")).expect("E-GMD's CSV");
    let mut header: Vec<&str> = Vec::new();
    let mut hits: BTreeMap<(String, String), Vec<Row>> = BTreeMap::new();
    let mut proposals: BTreeMap<(String, String), BTreeMap<String, usize>> = BTreeMap::new();
    let mut kit_decays: BTreeMap<String, Vec<f32>> = BTreeMap::new();
    let mut kick_with_hat: BTreeMap<String, Vec<f32>> = BTreeMap::new();
    let mut hat_t20: BTreeMap<(String, String), Vec<f32>> = BTreeMap::new();
    let mut files = 0usize;

    for line in csv.lines() {
        // ⚠ Kit names hold commas only inside quotes, and none of the columns
        // read here come after one.
        let cells: Vec<&str> = line.split(',').collect();
        if header.is_empty() {
            header = cells;
            continue;
        }
        let col = |name: &str| {
            header
                .iter()
                .position(|h| *h == name)
                .and_then(|i| cells.get(i).copied())
                .unwrap_or_default()
        };
        let audio = dir.join(col("audio_filename"));
        let midi = dir.join(col("midi_filename"));
        if !audio.is_file() || !midi.is_file() {
            continue;
        }
        let kit = col("kit_name").trim_matches('"');
        let group = group(kit).to_owned();
        let Ok(decoded) = decode_file(&audio) else {
            continue;
        };
        let Ok(bytes) = std::fs::read(&midi) else {
            continue;
        };
        files += 1;
        let rate = decoded.sample_rate;
        #[allow(clippy::cast_precision_loss)]
        let rate_f = rate as f32;
        let x = &decoded.samples;
        let played = notes(&bytes);

        // The whole performance, as `percussive` reads a loop.
        let all = detect(&analyse(x, rate));
        if all.len() >= 4 {
            let mut d: Vec<f32> = all.iter().map(|o| o.decay).collect();
            d.sort_by(f32::total_cmp);
            kit_decays
                .entry(group.clone())
                .or_default()
                .push(d[d.len() / 2]);
        }

        for (i, &(at, pitch)) in played.iter().enumerate() {
            let Some(name) = label(pitch) else { continue };
            let near = |lo: f32, hi: f32| {
                played
                    .iter()
                    .enumerate()
                    .any(|(j, &(t, _))| j != i && t > at - lo && t < at + hi)
            };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let cut = |from: f32, to: f32| {
                let a = ((at - from).max(0.0) * rate_f) as usize;
                let b = (((at + to) * rate_f) as usize).min(x.len());
                (a < b).then(|| &x[a..b])
            };

            // A kick and a closed hat struck together (within 5 ms), and
            // nothing else near: `KICK_WITH_HAT`'s case.
            if pitch == 36 {
                let with_hat = played.iter().enumerate().any(|(j, &(t, p))| {
                    j != i && matches!(p, 42 | 22 | 44) && (t - at).abs() < 0.005
                });
                let others = played.iter().enumerate().any(|(j, &(t, p))| {
                    j != i && !matches!(p, 42 | 22 | 44) && t > at - BEFORE && t < at + AFTER
                });
                if with_hat && !others {
                    if let Some(seg) = cut(0.03, AFTER) {
                        let found = detect(&analyse(seg, rate));
                        if let Some(hit) =
                            found.iter().max_by(|a, b| a.level().total_cmp(&b.level()))
                        {
                            kick_with_hat
                                .entry(group.clone())
                                .or_default()
                                .push(hit.high_share());
                        }
                    }
                }
            }

            // ▶ The open hat, relaxed (no isolated one exists in E-GMD's
            // machine kits): no snare, hat or cymbal from 0.3 s before to 0.6 s
            // after, nothing at all within 0.05 s before or 0.15 s after, and
            // read above 6 kHz where a later kick or tom is silent.
            if matches!(pitch, 46 | 26) {
                const BRIGHT: [u8; 16] = [
                    38, 40, 37, 39, 42, 22, 44, 46, 26, 49, 55, 57, 52, 51, 59, 53,
                ];
                let bright = played.iter().enumerate().any(|(j, &(t, p))| {
                    j != i && BRIGHT.contains(&p) && t > at - 0.3 && t < at + 0.6
                });
                if !bright && !near(0.05, 0.15) {
                    if let Some(seg) = cut(0.0, 0.6) {
                        let top = highpass2(seg, rate_f, 6_000.0);
                        hat_t20
                            .entry((group.clone(), "OpenHat>6k".to_owned()))
                            .or_default()
                            .push(t20_ms(&top, rate_f));
                    }
                }
            }
            if matches!(pitch, 42 | 22) && !near(BEFORE, 0.6) {
                if let Some(seg) = cut(0.0, 0.6) {
                    let top = highpass2(seg, rate_f, 6_000.0);
                    hat_t20
                        .entry((group.clone(), "ClosedHat>6k".to_owned()))
                        .or_default()
                        .push(t20_ms(&top, rate_f));
                }
            }
            if matches!(name, "ClosedHat" | "OpenHat") && !near(BEFORE, 0.6) {
                if let Some(seg) = cut(0.0, 0.6) {
                    hat_t20
                        .entry((group.clone(), name.to_owned()))
                        .or_default()
                        .push(t20_ms(seg, rate_f));
                }
            }
            if near(BEFORE, AFTER) {
                continue;
            }
            let Some(seg) = cut(0.03, AFTER) else {
                continue;
            };
            let found = detect(&analyse(seg, rate));
            let Some(hit) = found.iter().max_by(|a, b| a.level().total_cmp(&b.level())) else {
                continue;
            };
            let key = (group.clone(), name.to_owned());
            hits.entry(key.clone()).or_default().push(row(hit));
            *proposals
                .entry(key)
                .or_default()
                .entry(drums::proposal_name(hit).to_owned())
                .or_default() += 1;
        }
    }

    println!("\n{files} E-GMD performances read\n");
    println!("group        label      n     low   body  pres  air   decay  bottom(p50/p90) high");
    for ((group, name), rows) in &hits {
        println!(
            "{group:12} {name:10} {:4}  {:.3} {:.3} {:.3} {:.3}  {:.3}  {:.3}/{:.3}   {:.3}",
            rows.len(),
            quantile(rows, 0, 0.5),
            quantile(rows, 1, 0.5),
            quantile(rows, 2, 0.5),
            quantile(rows, 3, 0.5),
            quantile(rows, 4, 0.5),
            quantile(rows, 5, 0.5),
            quantile(rows, 5, 0.9),
            quantile(rows, 6, 0.5),
        );
    }
    println!("\ndecay quartiles (p25 / p50 / p75 / p90) and low share p10:");
    for ((group, name), rows) in &hits {
        println!(
            "{group:12} {name:10} {:.3} / {:.3} / {:.3} / {:.3}   low p10 {:.3}",
            quantile(rows, 4, 0.25),
            quantile(rows, 4, 0.5),
            quantile(rows, 4, 0.75),
            quantile(rows, 4, 0.9),
            quantile(rows, 0, 0.1),
        );
    }
    println!("\npass 1's proposals:");
    for ((group, name), row) in &proposals {
        let total: usize = row.values().sum();
        let mut cells: Vec<String> = row
            .iter()
            .map(|(p, c)| {
                #[allow(clippy::cast_precision_loss)]
                let share = *c as f32 / total.max(1) as f32 * 100.0;
                format!("{p} {share:.0}%")
            })
            .collect();
        cells.sort();
        println!("{group:12} {name:10} n={total:4}  {}", cells.join("  "));
    }
    println!("\na performance's median decay (p50 / p90 / max over performances):");
    for (group, d) in &mut kit_decays {
        d.sort_by(f32::total_cmp);
        println!(
            "{group:12} n={:3}  {:.3} / {:.3} / {:.3}",
            d.len(),
            d[d.len() / 2],
            d[(d.len() - 1) * 9 / 10],
            d[d.len() - 1]
        );
    }
    println!("\na hat's t20 (ms, p25 / p50 / p75), nothing else within 0.6 s after:");
    for ((group, name), v) in &mut hat_t20 {
        v.sort_by(f32::total_cmp);
        println!(
            "{group:12} {name:10} n={:3}  {:.0} / {:.0} / {:.0}",
            v.len(),
            v[(v.len() - 1) / 4],
            v[v.len() / 2],
            v[(v.len() - 1) * 3 / 4]
        );
    }
    println!("\na kick struck with a closed hat: share above 2 kHz (p10 / p50 / p90):");
    for (group, v) in &mut kick_with_hat {
        v.sort_by(f32::total_cmp);
        println!(
            "{group:12} n={:3}  {:.3} / {:.3} / {:.3}",
            v.len(),
            v[(v.len() - 1) / 10],
            v[v.len() / 2],
            v[(v.len() - 1) * 9 / 10]
        );
    }
}
