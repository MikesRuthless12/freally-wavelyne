//! ⛔⛔ **THE PRESET GATE OVER EVERY FACTORY LIBRARY THIS BUILD SHIPS** — TASK-604 (PRD FR-194;
//! `build-prompts-guide.md` § F-48). Every preset renders its category's phrase clean, sits in
//! its loudness window, is no near-copy of another, is described, says where it came from and
//! shares its name with no other in its library. The rules and their planted failures are
//! `wavelyne_dsp::factory::gate`; this walks the real libraries. (Whose names they are is the
//! clean-room gate's: `the_clean_room.rs` holds every preset name to the list.)

use wavelyne_dsp::factory::{self, gate};

// ⚠ Named rather than the lint weakened — a gate binary has no use for these.
use freally_library as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_wavetable as _;
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;

/// The rate every library is measured at.
const RATE: f64 = 48_000.0;

#[test]
fn every_factory_preset_passes_the_gate() {
    let libraries =
        factory::load().unwrap_or_else(|error| panic!("a library will not parse: {error}"));
    assert_eq!(libraries.len(), factory::FILES.len());
    let mut failures = Vec::new();
    for library in &libraries {
        for (preset, finding) in gate::check(library, RATE) {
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

/// One preset measured: its loudness, its peak, what the gate would say of its render alone, and
/// its features for the comparison after.
type Measured = (f64, f64, Vec<String>, Option<gate::Features>);

/// ⛔ **One draft library measured as the gate renders it** — every preset's loudness against the
/// dry phrase's, its peak, its findings, the first before it the gate would call it a copy of,
/// and its nearest neighbour anywhere in the library with how far apart they are.
fn measure(library: &factory::Library) -> serde_json::Value {
    let dry = gate::dry_phrase(library, RATE);
    let dry_lufs = gate::lufs(&dry, RATE);
    let indices: Vec<usize> = (0..library.presets.len()).collect();
    let mut measured: Vec<(usize, Measured)> =
        wavelyne_dsp::testing::in_parallel(&indices, |at| {
            let preset = &library.presets[*at];
            let mut findings: Vec<String> = gate::described(preset, &library.chain)
                .into_iter()
                .chain(gate::provenance(&preset.provenance))
                .map(|f| format!("{f:?}"))
                .collect();
            let rendered = match gate::render(&dry, preset, RATE) {
                Ok(rendered) => rendered,
                Err(error) => {
                    findings.push(format!("Broken: {error}"));
                    return Some((*at, (f64::NAN, f64::NAN, findings, None)));
                }
            };
            findings.extend(gate::clean(&rendered).iter().map(|f| format!("{f:?}")));
            let peak = rendered
                .left
                .iter()
                .chain(&rendered.right)
                .filter(|x| x.is_finite())
                .fold(0.0f64, |p, x| p.max(x.abs()));
            let features = gate::features(&rendered, RATE);
            Some((
                *at,
                (
                    gate::lufs(&rendered, RATE),
                    20.0 * peak.max(1e-12).log10(),
                    findings,
                    Some(features),
                ),
            ))
        });
    measured.sort_by_key(|(at, _)| *at);
    let presets: Vec<serde_json::Value> = measured
        .iter()
        .map(|(at, (lufs, peak_db, findings, mine))| {
            let name = &library.presets[*at].name;
            let others = || {
                measured
                    .iter()
                    .filter(move |(other, _)| other != at)
                    .filter_map(|(other, (_, _, _, theirs))| Some((*other, theirs.as_ref()?)))
            };
            let (alike_with, nearest) = mine.as_ref().map_or((Vec::new(), None), |mine| {
                let alike_with: Vec<String> = others()
                    .filter(|(other, _)| other < at)
                    .filter(|(_, theirs)| gate::alike(mine, theirs))
                    .map(|(other, _)| library.presets[other].name.clone())
                    .collect();
                let nearest = others()
                    .map(|(other, theirs)| (other, gate::distance(mine, theirs), theirs))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(other, apart, theirs)| {
                        let (spectrum, correlation) = gate::spectral_distance(mine, theirs);
                        (
                            library.presets[other].name.clone(),
                            apart,
                            spectrum.max(correlation),
                            gate::dynamic_distance(mine, theirs),
                        )
                    });
                (alike_with, nearest)
            });
            serde_json::json!({
                "name": name,
                "lufs": lufs,
                "offset": lufs - dry_lufs,
                "peak_db": peak_db,
                "findings": findings,
                "copy_of": alike_with.first(),
                "alike_with": alike_with,
                "nearest": nearest.as_ref().map(|(n, ..)| n),
                "apart": nearest.as_ref().map(|(_, a, ..)| a),
                "apart_in_spectrum": nearest.as_ref().map(|(_, _, s, _)| s),
                "apart_in_time": nearest.as_ref().map(|(.., d)| d),
            })
        })
        .collect();
    // The dry phrase's 10 ms levels, dBFS, so a preset's threshold can be set where it acts.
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
    serde_json::json!({
        "dry_lufs": dry_lufs,
        "dry_levels_db": { "p10": at(0.1), "p50": at(0.5), "p90": at(0.9), "max": at(1.0) },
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
