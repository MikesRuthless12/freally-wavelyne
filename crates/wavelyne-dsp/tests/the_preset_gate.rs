//! ⛔⛔ **THE PRESET GATE OVER EVERY FACTORY LIBRARY THIS BUILD SHIPS** — TASK-604 (PRD FR-194;
//! `build-prompts-guide.md` § F-48). Every preset renders its phrase clean (its own, or its
//! library's), sits in its loudness window, is no near-copy of another, is described, says where
//! it came from and shares its name with no other in its library. The rules and their planted
//! failures are `wavelyne_dsp::factory::gate`; this walks the real libraries. (Whose names they
//! are is the clean-room gate's: `the_clean_room.rs` holds every preset name to the list.)

use wavelyne_dsp::factory::{self, gate};

// ⚠ Named rather than the lint weakened — a gate binary has no use for these.
use freally_library as _;
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_tune as _;
use wavelyne_wavetable as _;

/// The rate every library is measured at.
const RATE: f64 = 48_000.0;

#[test]
fn every_factory_preset_passes_the_gate() {
    let libraries =
        factory::load().unwrap_or_else(|error| panic!("a library will not parse: {error}"));
    assert_eq!(libraries.len(), factory::FILES.len());
    // ⛔ On GitHub, each Rust-test shard checks its share of the libraries, balanced by their
    // preset counts, and the shards together check every one (`testing::share_of`'s own tests);
    // with no shard set, which is every local run, it checks them all.
    let libraries: Vec<factory::Library> = match wavelyne_dsp::testing::shard() {
        None => libraries,
        Some((index, count)) => {
            let weights: Vec<usize> = libraries.iter().map(|l| l.presets.len()).collect();
            let mine = wavelyne_dsp::testing::share_of(&weights, index, count);
            let picked: Vec<factory::Library> = libraries
                .into_iter()
                .enumerate()
                .filter(|(at, _)| mine.contains(at))
                .map(|(_, library)| library)
                .collect();
            println!(
                "shard {index}/{count}: {} of {} libraries — {}",
                picked.len(),
                factory::FILES.len(),
                picked
                    .iter()
                    .map(|l| l.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            picked
        }
    };
    let mut failures = Vec::new();
    // ⚠ Every library at once, in one pool (`gate::check_all`): one at a time, the pool waited
    // on each library's slowest render (676's check, 2026-11-22: 1,182 s).
    for (library, found) in libraries.iter().zip(gate::check_all(&libraries, RATE)) {
        for (preset, finding) in found {
            failures.push(format!("{} · {preset}: {finding:?}", library.id));
        }
    }
    assert!(
        failures.is_empty(),
        "{} finding(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// A phrase's 10 ms levels, dBFS — their 10th, 50th and 90th percentile and their loudest — so a
/// preset's threshold can be set where it acts.
fn levels_of(dry: &gate::Rendered) -> serde_json::Value {
    let mut levels: Vec<f64> = dry
        .left
        .chunks(480)
        .zip(dry.right.chunks(480))
        .map(|(l, r)| {
            let power: f64 = l.iter().chain(r).map(|x| x * x).sum();
            #[allow(clippy::cast_precision_loss)]
            let mean = power / (l.len() + r.len()) as f64;
            10.0 * mean.max(1e-30).log10()
        })
        .collect();
    levels.sort_by(f64::total_cmp);
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let at = |fraction: f64| levels[((levels.len() - 1) as f64 * fraction).round() as usize];
    serde_json::json!({ "p10": at(0.1), "p50": at(0.5), "p90": at(0.9), "max": at(1.0) })
}

/// A render's whole power over its third-octave bands, mid and side, dB.
fn band_power_db(features: &gate::Features) -> f64 {
    let power: f64 = features
        .mid_db
        .iter()
        .chain(&features.side_db)
        .map(|db| 10f64.powf(db / 10.0))
        .sum();
    10.0 * power.max(1e-30).log10()
}

/// ⚠ **Not the gate's distance: a generator's stricter look** (TASK-653, `m13d-libraries.mjs`).
/// The gate compares bands as they stand, so two renders a decibel apart in level are a
/// decibel apart in every band — a level match's leftover, not a second sound. This is
/// [`gate::distance`] with `b`'s bands moved by the two renders' whole-band power difference,
/// so a generator can see two presets that differ only by their level, and recompose one.
fn distance_level_matched(a: &gate::Features, b: &gate::Features) -> f64 {
    let shift = band_power_db(a) - band_power_db(b);
    let mut moved = b.clone();
    for db in moved.mid_db.iter_mut().chain(moved.side_db.iter_mut()) {
        *db += shift;
    }
    gate::distance(a, &moved)
}

/// ⛔ **One draft library measured as the gate renders it** — every preset through its own phrase
/// (`gate::alone`): its loudness against its target (its phrase's dry loudness, moved by a level
/// it declares), its peak, its findings, the first before it the gate would call it a copy of
/// (`gate::heard_alike`), and its nearest neighbour anywhere in the library with how far apart
/// they are.
fn measure(library: &factory::Library) -> serde_json::Value {
    let phrases = gate::Phrases::of(library, RATE);
    let indices: Vec<usize> = (0..library.presets.len()).collect();
    let mut measured: Vec<(usize, gate::Alone)> =
        wavelyne_dsp::testing::in_parallel(&indices, |at| {
            Some((*at, gate::alone(library, &phrases, *at, RATE)))
        });
    measured.sort_by_key(|(at, _)| *at);
    let presets: Vec<serde_json::Value> = measured
        .iter()
        .map(|(at, alone)| {
            let preset = &library.presets[*at];
            let phrase = gate::phrase_of(library, preset);
            let target = phrases.lufs(phrase) + preset.level.unwrap_or(0.0);
            let findings: Vec<String> = gate::described(preset, &library.chain)
                .into_iter()
                .chain(gate::provenance(&preset.provenance))
                .chain(alone.findings.iter().cloned())
                .map(|f| format!("{f:?}"))
                .collect();
            let others = || {
                measured
                    .iter()
                    .filter(move |(other, _)| other != at)
                    .filter_map(|(other, theirs)| Some((*other, theirs.heard.as_ref()?)))
            };
            let (alike_with, nearest) = alone.heard.as_ref().map_or((Vec::new(), None), |mine| {
                let alike_with: Vec<String> = others()
                    .filter(|(other, _)| other < at)
                    .filter(|(_, theirs)| gate::heard_alike(mine, theirs))
                    .map(|(other, _)| library.presets[other].name.clone())
                    .collect();
                let nearest = others()
                    .map(|(other, theirs)| (other, gate::heard_distance(mine, theirs), theirs))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(other, apart, theirs)| {
                        // The comparison that came nearest, read apart (the library's phrase's,
                        // which every pair has, when no other is nearer).
                        let (x, y) = gate::comparisons(mine, theirs)
                            .into_iter()
                            .min_by(|p, q| {
                                gate::distance(p.0, p.1).total_cmp(&gate::distance(q.0, q.1))
                            })
                            .unwrap_or((&mine.library, &theirs.library));
                        let (spectrum, correlation) = gate::spectral_distance(x, y);
                        (
                            library.presets[other].name.clone(),
                            apart,
                            spectrum.max(correlation),
                            gate::dynamic_distance(x, y),
                        )
                    });
                (alike_with, nearest)
            });
            // The nearest with the level taken out of every comparison (not the gate's rule).
            let matched = alone.heard.as_ref().and_then(|mine| {
                others()
                    .map(|(other, theirs)| {
                        let apart = gate::comparisons(mine, theirs)
                            .into_iter()
                            .map(|(x, y)| distance_level_matched(x, y))
                            .fold(f64::INFINITY, f64::min);
                        (library.presets[other].name.clone(), apart)
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
            });
            serde_json::json!({
                "name": preset.name,
                "phrase": format!("{phrase:?}"),
                "lufs": alone.lufs,
                "offset": alone.lufs - target,
                "peak_db": 20.0 * alone.peak.max(1e-12).log10(),
                "findings": findings,
                "copy_of": alike_with.first(),
                "alike_with": alike_with,
                "nearest": nearest.as_ref().map(|(n, ..)| n),
                "apart": nearest.as_ref().map(|(_, a, ..)| a),
                "apart_in_spectrum": nearest.as_ref().map(|(_, _, s, _)| s),
                "apart_in_time": nearest.as_ref().map(|(.., d)| d),
                "nearest_level_matched": matched.as_ref().map(|(n, _)| n),
                "apart_level_matched": matched.as_ref().map(|(_, a)| a),
            })
        })
        .collect();
    let mut by_phrase = serde_json::Map::new();
    for preset in &library.presets {
        let phrase = gate::phrase_of(library, preset);
        by_phrase.entry(format!("{phrase:?}")).or_insert_with(|| {
            serde_json::json!({
                "dry_lufs": phrases.lufs(phrase),
                "dry_levels_db": levels_of(phrases.dry(phrase)),
            })
        });
    }
    serde_json::json!({
        "dry_lufs": phrases.lufs(library.category),
        "dry_levels_db": levels_of(phrases.dry(library.category)),
        "phrases": by_phrase,
        "presets": presets,
    })
}

/// ⚠ **Not a gate: the factory generators' measuring half** (`scripts/presets/`). Every draft
/// library in the folder `WAVELYNE_PRESET_DRAFTS` (`<id>.toml`, read at run time, so a draft
/// needs no rebuild) rendered exactly as the gate renders it, and [`measure`]'s report written
/// as JSON to `WAVELYNE_PRESET_MEASURE` — so a generator can level-match what it composed, and
/// see which two of its presets sound alike, before the gate holds it.
#[test]
#[ignore = "a tool the factory generators run (scripts/presets/), not a gate"]
fn measure_draft_libraries() {
    let (Ok(folder), Ok(out)) = (
        std::env::var("WAVELYNE_PRESET_DRAFTS"),
        std::env::var("WAVELYNE_PRESET_MEASURE"),
    ) else {
        panic!("set WAVELYNE_PRESET_DRAFTS (a folder of drafts) and WAVELYNE_PRESET_MEASURE");
    };
    let only = std::env::var("WAVELYNE_PRESET_ONLY").ok();
    let mut report = serde_json::Map::new();
    let mut paths: Vec<_> = std::fs::read_dir(&folder)
        .expect("the drafts folder")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "toml"))
        .collect();
    paths.sort();
    for path in paths {
        let id = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("a file name")
            .to_owned();
        if only
            .as_deref()
            .is_some_and(|only| !only.split(',').any(|o| o == id))
        {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a draft");
        let library = factory::parse(&id, &text).unwrap_or_else(|error| panic!("{error}"));
        report.insert(id, measure(&library));
    }
    std::fs::write(
        out,
        serde_json::to_string_pretty(&report).expect("the report"),
    )
    .expect("the report written");
}
