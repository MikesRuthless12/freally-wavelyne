//! ⛔⛔⛔ **FIND SIMILAR, MEASURED ON ITS CORPUS** — TASK-484's Verify: the precision and the
//! recall, each at its target.
//!
//! ▶ The corpus (TASK-486) is written to Cargo's test cache, the whole of it is scanned into an
//! index by the real scan (its worker pool, its store), and **every base is searched for** — the
//! 400 sounds and the 300 loops — exactly as the explorer's panel searches.
//!
//! - **Recall**, per kind of variant: the share of a base's variants found at or above the
//!   threshold (`AUDIO_THRESHOLD`, `MIDI_THRESHOLD`).
//! - **Precision**, per kind of file: of everything shown at or above the threshold, the share
//!   that IS a version of the base searched for. Every other file — the 5,000 (2,000) unrelated
//!   ones and every other base's group — is a false positive if it is shown. ⚠ Doppel's
//!   NFR-004 also says *a false-positive rate ≤ 0.1 %*: the false finds over every search's
//!   unrelated files. Both are held; precision is the harder.
//!
//! ## ⛔ The floors ARE Doppel's targets (NFR-004–006, the plan this comes from)
//!
//! | What | Floor | Doppel's target |
//! |---|---|---|
//! | Exact (copy, 24-bit, float; a loop's copy, format 0, tempo) | 1.00 | NFR-004 0.99 — a hash either matches or it does not |
//! | Gain, polarity, trimmed, 48 kHz | 0.99 | NFR-004 (gain, polarity, trim, resample) |
//! | Leading silence, stereo | 0.99 | FR-021's near-exact list, held to NFR-004's 0.99 |
//! | Noise at 20 dB SNR; EQ (a shelf or a peak, ±3–6 dB) | 0.95 | NFR-004 |
//! | Pitched ±1–3 st, stretched ±5–12 %, varispeed ±1–2 st | 0.85 | NFR-005 (within ±3 st and ±12 %) |
//! | Loops transposed, rotated, at double or half time | 0.98 | NFR-006 |
//! | Loops (velocity, humanised, swung, written twice) | 0.95 | — (NFR-006 names none of these) |
//! | Sounds, at the default threshold | precision 0.99, false-positive rate ≤ 0.1 % | NFR-004 |
//! | Loops, at the default threshold | precision 0.97 | NFR-006 |
//!
//! ⛔ A floor is never lowered to pass. A target this build cannot meet keeps its floor and
//! moves to its own `#[ignore]`d test below with what it measured and why — said here, in the
//! roadmap's Done block (TASK-484), and to the owner.
//!
//! ⚠ **Calibrating**: with `FIND_SIMILAR_CALIBRATE=<file>` every candidate each sound search
//! examined is written to `<file>` (tab-separated, its evidence and whether it is a version of
//! the base) — what `similar::search`'s thresholds are set from.

mod corpus;

use std::collections::BTreeMap;
use std::io::Write as _;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, OnceLock};

use wavelyne_explorer::index::Indexing;
use wavelyne_explorer::similar::scan;
use wavelyne_explorer::similar::search::{self, Evidence, Reference};
use wavelyne_explorer::similar::store::Index;

// ⚠ Workspace dependencies this test binary does not use directly.
use serde as _;
use sha2 as _;
use ts_rs as _;

use corpus::{Item, Variant};

/// The recall each kind of variant must reach — Doppel's own targets.
fn recall_floor(variant: Variant) -> f64 {
    match variant {
        Variant::Copy
        | Variant::Retag24
        | Variant::Float
        | Variant::LoopCopy
        | Variant::Format0
        | Variant::Tempo => 1.0,
        // NFR-004, and FR-021's near-exact list held to it.
        Variant::Gain
        | Variant::Polarity
        | Variant::Trim
        | Variant::Rate48
        | Variant::Silence
        | Variant::Stereo => 0.99,
        // NFR-004.
        Variant::Noise | Variant::Eq => 0.95,
        // NFR-005.
        Variant::Pitch | Variant::Stretch | Variant::Varispeed => 0.85,
        // NFR-006.
        Variant::Transpose | Variant::Rotate | Variant::Double | Variant::Half => 0.98,
        _ => 0.95,
    }
}

/// NFR-004.
const SOUND_PRECISION: f64 = 0.99;
/// NFR-004: false finds over (searches × unrelated files).
const SOUND_FALSE_RATE: f64 = 0.001;
/// NFR-006.
const LOOP_PRECISION: f64 = 0.97;

/// ⛔ What the corpus measured, once per test binary.
struct Measured {
    /// Per variant: (found, of).
    found: BTreeMap<Variant, (usize, usize)>,
    audio_precision: f64,
    audio_false_rate: f64,
    midi_precision: f64,
}

fn measured() -> &'static Measured {
    static MEASURED: OnceLock<Measured> = OnceLock::new();
    MEASURED.get_or_init(measure)
}

// ⚠ The test's own body, measured once for every test fn here: a failure is the test's, said by
// `expect`.
#[allow(clippy::too_many_lines, clippy::expect_used)]
fn measure() -> Measured {
    let (dir, layout) = corpus::on_disk();
    // ⚠ The layout's paths are written with a forward slash; the walk's with the platform's.
    let path_of = |item: &Item| dir.join(item.rel.replace('/', std::path::MAIN_SEPARATOR_STR));
    let by_path: BTreeMap<String, &Item> = layout
        .iter()
        .map(|item| (path_of(item).to_string_lossy().into_owned(), item))
        .collect();

    // ── The scan: the real one, on its pool ──
    let started = std::time::Instant::now();
    let never = AtomicBool::new(false);
    let files = scan::walk(std::slice::from_ref(&dir), &never);
    assert_eq!(
        files.len(),
        layout.len(),
        "the walk did not find the whole corpus"
    );
    let index = Mutex::new(Index::new());
    let jobs = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1));
    let report = scan::scan(
        &index,
        &files,
        jobs,
        &never,
        &Mutex::new(Indexing::default()),
        true,
    );
    let mut index = index.into_inner().expect("the index");
    index.prepare();
    println!(
        "scanned {} files ({} unprinted) in {:.1} s on {jobs} workers",
        report.files,
        report.unprinted,
        started.elapsed().as_secs_f64()
    );
    assert_eq!(report.unprinted, 0, "a corpus file has no print");
    // ⛔ 488.2 (R7-3, R7-6): every print the scan makes is one the index's reader takes back —
    // a file holding one it refuses is refused whole, and the library is scanned cold again.
    let saved = Index::from_bytes(&index.to_bytes())
        .expect("⛔ the corpus's own index was refused on reading it back");
    assert!(
        saved.entries() == index.entries(),
        "the corpus's index came back other than it went"
    );

    // ── Every base searched for ──
    let bases: Vec<&Item> = layout
        .iter()
        .filter(|i| i.variant == Variant::Base)
        .collect();
    let calibrate = std::env::var_os("FIND_SIMILAR_CALIBRATE");
    let searched = std::time::Instant::now();
    type Row = (String, u8, String);
    type Searched = (Vec<Row>, Vec<(String, Evidence)>);
    let results: Vec<Searched> = std::thread::scope(|scope| {
        let chunk = bases.len().div_ceil(jobs);
        let handles: Vec<_> = bases
            .chunks(chunk)
            .map(|part| {
                let (index, path_of, calibrate) = (&index, &path_of, &calibrate);
                scope.spawn(move || {
                    part.iter()
                        .map(|base| {
                            let path = path_of(base);
                            let reference = Reference::of(&path).expect("a base has a print");
                            let rows = search::search(index, &reference)
                                .into_iter()
                                .map(|found| {
                                    let entry = &index.entries()[found.entry];
                                    (
                                        entry.key.path.clone(),
                                        found.score,
                                        format!("{:?} {:?}", found.tier, found.reasons),
                                    )
                                })
                                .collect();
                            let examined = if calibrate.is_some() && base.audio {
                                search::examined(index, &reference)
                                    .into_iter()
                                    .map(|(at, evidence)| {
                                        (index.entries()[at].key.path.clone(), evidence)
                                    })
                                    .collect()
                            } else {
                                Vec::new()
                            };
                            (rows, examined)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("a search panicked"))
            .collect()
    });
    println!(
        "searched {} bases in {:.1} s",
        bases.len(),
        searched.elapsed().as_secs_f64()
    );

    // ── Tallied ──
    let mut found: BTreeMap<Variant, (usize, usize)> = BTreeMap::new();
    for item in &layout {
        if item.group.is_some() && item.variant != Variant::Base {
            found.entry(item.variant).or_default().1 += 1;
        }
    }
    let (mut true_audio, mut false_audio, mut true_midi, mut false_midi) =
        (0_usize, 0_usize, 0_usize, 0_usize);
    let (mut false_unrelated_audio, mut wrong_audio, mut wrong_midi): (
        usize,
        Vec<String>,
        Vec<String>,
    ) = (0, Vec::new(), Vec::new());
    let mut hit: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let mut false_kinds: BTreeMap<String, usize> = BTreeMap::new();
    // ⚠ The scores, to calibrate from: every true find's by variant, every false one's by kind.
    let mut true_scores: BTreeMap<Variant, Vec<u8>> = BTreeMap::new();
    let (mut false_audio_scores, mut false_midi_scores): (Vec<u8>, Vec<u8>) =
        (Vec::new(), Vec::new());
    for (base, (rows, _)) in bases.iter().zip(&results) {
        for (path, score, why) in rows {
            let Some(item) = by_path.get(path) else {
                continue;
            };
            let ours = item.group == base.group
                && item.audio == base.audio
                && item.variant != Variant::Base;
            match (base.audio, ours) {
                (true, true) => true_audio += 1,
                (true, false) => false_audio += 1,
                (false, true) => true_midi += 1,
                (false, false) => false_midi += 1,
            }
            if ours {
                found.entry(item.variant).or_default().0 += 1;
                hit.insert(item.rel.as_str());
                true_scores.entry(item.variant).or_default().push(*score);
            } else {
                if base.audio {
                    false_audio_scores.push(*score);
                    if item.variant == Variant::Negative {
                        false_unrelated_audio += 1;
                    }
                } else {
                    false_midi_scores.push(*score);
                }
                let tier = why.split(' ').next().unwrap_or("");
                let family = item
                    .rel
                    .rsplit('/')
                    .next()
                    .unwrap_or("")
                    .split('-')
                    .next()
                    .unwrap_or("");
                *false_kinds.entry(format!("{tier} {family}")).or_default() += 1;
                let wrong = if base.audio {
                    &mut wrong_audio
                } else {
                    &mut wrong_midi
                };
                if wrong.len() < 40 {
                    wrong.push(format!("{} → {} ({score}, {why})", base.rel, item.rel));
                }
            }
        }
    }

    // ── The calibration file ──
    if let Some(file) = &calibrate {
        let mut out =
            std::io::BufWriter::new(std::fs::File::create(file).expect("the calibration file"));
        writeln!(
            out,
            "base\tcandidate\tlabel\tlandmarks\tlandmark_share\ttriplets\ttriplet_share\tlag\tenvelope_db\tnear_db\tnear_coverage\tnear_mean_db\tprofile_shift\tprofile_db\tstretch_envelope_db\tpitch\tstretch\tmoved_lag\tmoved_db\tmoved_coverage\tmoved_mean_db\twaveform_fit\tequalised_db\tequalised_curve_db"
        )
        .expect("written");
        let mut examined_true: std::collections::BTreeSet<(String, String)> =
            std::collections::BTreeSet::new();
        let write_row = |out: &mut std::io::BufWriter<std::fs::File>,
                         base: &Item,
                         item: &Item,
                         label: &str,
                         e: &Evidence| {
            writeln!(
                out,
                "{}\t{}\t{label}\t{}\t{:.4}\t{}\t{:.4}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}\t{:.3}\t{:.3}\t{:.4}\t{:.4}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{:.3}\t{:.3}",
                base.rel, item.rel, e.landmarks, e.landmark_share, e.triplets, e.triplet_share, e.lag, e.envelope_db,
                e.near_db, e.near_coverage, e.near_mean_db, e.profile_shift, e.profile_db, e.stretch_envelope_db,
                e.pitch, e.stretch, e.moved_lag, e.moved_db, e.moved_coverage, e.moved_mean_db, e.waveform_fit,
                e.equalised_db, e.equalised_curve_db
            )
            .expect("written");
        };
        for (base, (_, examined)) in bases.iter().zip(&results) {
            for (path, evidence) in examined {
                let Some(item) = by_path.get(path) else {
                    continue;
                };
                let ours = item.group == base.group
                    && item.audio == base.audio
                    && item.variant != Variant::Base;
                let label = if ours {
                    item.variant.word()
                } else {
                    "false".to_owned()
                };
                if ours {
                    examined_true.insert((base.rel.clone(), item.rel.clone()));
                }
                write_row(&mut out, base, item, &label, evidence);
            }
        }
        // ⚠ The true variants no list made a candidate, measured anyway: why they were missed.
        for item in layout
            .iter()
            .filter(|i| i.audio && i.group.is_some() && i.variant != Variant::Base)
        {
            let base = bases
                .iter()
                .find(|b| b.audio && b.group == item.group)
                .expect("its base");
            if examined_true.contains(&(base.rel.clone(), item.rel.clone())) {
                continue;
            }
            let Ok(reference) = Reference::of(&path_of(base)) else {
                continue;
            };
            if let Some(evidence) =
                search::evidence(&index, &reference, &path_of(item).to_string_lossy())
            {
                write_row(
                    &mut out,
                    base,
                    item,
                    &format!("unseen-{}", item.variant.word()),
                    &evidence,
                );
            }
        }
        println!(
            "calibration written to {}",
            std::path::Path::new(file).display()
        );
    }

    // ── The misses, by family ──
    let family = |rel: &str| -> String {
        rel.rsplit('/')
            .next()
            .unwrap_or("")
            .split('-')
            .next()
            .unwrap_or("")
            .to_owned()
    };
    let mut missed: BTreeMap<(Variant, String), usize> = BTreeMap::new();
    for item in &layout {
        if item.group.is_none() || item.variant == Variant::Base || hit.contains(item.rel.as_str())
        {
            continue;
        }
        *missed.entry((item.variant, family(&item.rel))).or_default() += 1;
    }
    for ((variant, family), count) in &missed {
        println!("  missed {:<10} {family:<8} {count}", variant.word());
    }
    let spread = |scores: &mut Vec<u8>| -> String {
        scores.sort_unstable();
        match (scores.first(), scores.get(scores.len() / 20), scores.last()) {
            (Some(low), Some(p5), Some(high)) => format!(
                "lowest {low}, 5th percentile {p5}, highest {high} (of {})",
                scores.len()
            ),
            _ => "none".to_owned(),
        }
    };
    for (variant, scores) in &mut true_scores {
        println!("  true {:<10} {}", variant.word(), spread(scores));
    }
    for (kind, count) in &false_kinds {
        println!("  false by kind {kind}: {count}");
    }
    println!("  false sounds {}", spread(&mut false_audio_scores));
    println!("  false loops  {}", spread(&mut false_midi_scores));

    // ── Said ──
    let precision = |t: usize, f: usize| {
        if t + f == 0 {
            1.0
        } else {
            t as f64 / (t + f) as f64
        }
    };
    let audio_bases = bases.iter().filter(|b| b.audio).count();
    let measured = Measured {
        audio_precision: precision(true_audio, false_audio),
        audio_false_rate: false_unrelated_audio as f64
            / (audio_bases * corpus::AUDIO_NEGATIVES).max(1) as f64,
        midi_precision: precision(true_midi, false_midi),
        found,
    };
    println!(
        "\n{:<12} {:>7} {:>7} {:>7}  floor",
        "variant", "found", "of", "recall"
    );
    for (variant, (hit, total)) in &measured.found {
        let recall = *hit as f64 / (*total).max(1) as f64;
        println!(
            "{:<12} {hit:>7} {total:>7} {recall:>7.4}  {:.2}",
            variant.word(),
            recall_floor(*variant)
        );
    }
    println!(
        "\nsounds: precision {:.4} ({true_audio} true, {false_audio} false; {false_unrelated_audio} of them unrelated files, a false-positive rate of {:.5} %); loops: precision {:.4} ({true_midi} true, {false_midi} false)",
        measured.audio_precision,
        100.0 * measured.audio_false_rate,
        measured.midi_precision
    );
    for line in wrong_audio.iter().chain(&wrong_midi) {
        println!("  false: {line}");
    }
    measured
}

/// The shortfalls among `variants` and, if asked, the precisions.
fn shortfalls(pick: impl Fn(Variant) -> bool) -> Vec<String> {
    let m = measured();
    m.found
        .iter()
        .filter(|(variant, _)| pick(**variant))
        .filter_map(|(variant, (hit, total))| {
            let recall = *hit as f64 / (*total).max(1) as f64;
            let floor = recall_floor(*variant);
            (recall < floor).then(|| format!("{} recall {recall:.4} < {floor:.2}", variant.word()))
        })
        .collect()
}

#[test]
fn find_similar_finds_the_corpus_variants_and_not_the_others() {
    let m = measured();
    let mut short = shortfalls(|_| true);
    if m.audio_precision < SOUND_PRECISION {
        short.push(format!(
            "sound precision {:.4} < {SOUND_PRECISION:.2} (NFR-004)",
            m.audio_precision
        ));
    }
    if m.audio_false_rate > SOUND_FALSE_RATE {
        short.push(format!(
            "sound false-positive rate {:.5} > {SOUND_FALSE_RATE} (NFR-004)",
            m.audio_false_rate
        ));
    }
    if m.midi_precision < LOOP_PRECISION {
        short.push(format!(
            "loop precision {:.4} < {LOOP_PRECISION:.2} (NFR-006)",
            m.midi_precision
        ));
    }
    assert!(
        short.is_empty(),
        "⛔ Find Similar fell short of Doppel's targets on its corpus: {short:#?}"
    );
}
