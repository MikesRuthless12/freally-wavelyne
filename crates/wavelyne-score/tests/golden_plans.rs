//! Golden hand plans (roadmap TASK-037, PRD FR-017): ten fixed arrangements,
//! each planned and compared byte for byte with `golden_plans/<name>.json` —
//! on Windows and on Linux alike (`ci:linux`). A change to a plan is a change
//! to say out loud: rewrite the goldens with `UPDATE_GOLDENS=1 cargo test -p
//! wavelyne-score --test golden_plans`, and the diff shows every finger that
//! moved.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** the passages and classics the page's mock plays were
//! `src/lib/ipc-fixtures.json` and `ipc-classics.json` at Handscore's root. Handscore's page —
//! whose mock these goldens fed — comes into Wavelyne in Phase M2, so until then each golden
//! is held here, in `tests/page/`, taken from Handscore's `7949472` byte for byte: the core's
//! output still has its snapshot, and M2 moves it back beside the page's mock.

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::fs;
use std::path::Path;

use wavelyne_score::hands::plan;
use wavelyne_score::hands::plan::card_notes;
use wavelyne_score::model::{
    bar_ticks, Arrangement, InstrumentId, Origin, Part, PartKind, PlayedNote, Scale, Voicing, PPQ,
};
use wavelyne_score::{classics, fixtures};

const BEAT: u32 = PPQ;
const BAR: u32 = PPQ * 4;
const EIGHTH: u32 = PPQ / 2;

/// A part's notes: `(start, length, pitch)`.
type Notes = Vec<(u32, u32, u8)>;

fn arrangement(
    name: &str,
    time_sig: (u8, u8),
    bars: u16,
    parts: Vec<(PartKind, Notes)>,
) -> Arrangement {
    let mut id = 0;
    Arrangement {
        id: 42,
        origin: Origin::Classic {
            id: format!("golden-{name}"),
        },
        bpm: 100.0,
        time_sig,
        key_root: 0,
        scale: Scale::Major,
        bars,
        ppq: PPQ,
        voicing: Voicing::Playable,
        parts: parts
            .into_iter()
            .map(|(kind, mut notes)| {
                notes.sort_by_key(|n| (n.0, n.2));
                let notes = notes.into_iter().map(|(start, len, pitch)| {
                    id += 1;
                    PlayedNote::new(id, start, len, pitch, 80 + (id % 30) as u8)
                });
                Part::new(kind, notes.collect())
            })
            .collect(),
        loop_ticks: u32::from(bars) * bar_ticks(time_sig),
        lyrics: Vec::new(),
        drums: None,
    }
}

/// `pitches` one after another, each `len` long, from `from`.
fn line(from: u32, len: u32, pitches: &[u8]) -> Notes {
    pitches
        .iter()
        .enumerate()
        .map(|(i, &p)| (from + i as u32 * len, len, p))
        .collect()
}

/// Chords, one per `len`, every key of each held for it.
fn blocks(from: u32, len: u32, chords: &[&[u8]]) -> Notes {
    chords
        .iter()
        .enumerate()
        .flat_map(|(i, chord)| chord.iter().map(move |&p| (from + i as u32 * len, len, p)))
        .collect()
}

/// The ten arrangements, by name.
fn goldens() -> Vec<(String, Arrangement)> {
    let mut out: Vec<(String, Arrangement)> = fixtures::ALL
        .iter()
        .map(|f| (format!("fixture-{}", f.id), f.arrangement()))
        .collect();
    let melody = [
        76u8, 74, 72, 74, 76, 76, 76, 74, 74, 74, 76, 79, 79, 76, 74, 72,
    ];
    out.push((
        "melody-over-chords".into(),
        arrangement(
            "melody-over-chords",
            (4, 4),
            4,
            vec![
                (PartKind::Melody, line(0, BEAT, &melody)),
                (
                    PartKind::Chords,
                    blocks(
                        0,
                        BAR,
                        &[
                            &[48, 52, 55],
                            &[43, 47, 50, 53],
                            &[45, 48, 52],
                            &[41, 45, 48],
                        ],
                    ),
                ),
            ],
        ),
    ));
    // An Alberti bass: low, high, middle, high, in eighths.
    let alberti: Vec<u8> = [
        [48u8, 55, 52, 55],
        [47, 55, 50, 55],
        [48, 57, 53, 57],
        [48, 55, 52, 55],
    ]
    .iter()
    .flat_map(|four| four.iter().copied().cycle().take(8))
    .collect();
    out.push((
        "alberti".into(),
        arrangement(
            "alberti",
            (4, 4),
            4,
            vec![
                (
                    PartKind::Melody,
                    line(0, BEAT * 2, &[72, 74, 77, 76, 74, 72, 71, 72]),
                ),
                (PartKind::Bass, line(0, EIGHTH, &alberti)),
            ],
        ),
    ));
    out.push((
        "octave-bass".into(),
        arrangement(
            "octave-bass",
            (4, 4),
            2,
            vec![
                (
                    PartKind::Bass,
                    blocks(
                        0,
                        BEAT,
                        &[
                            &[36, 48],
                            &[38, 50],
                            &[40, 52],
                            &[41, 53],
                            &[43, 55],
                            &[41, 53],
                            &[40, 52],
                            &[36, 48],
                        ],
                    ),
                ),
                (
                    PartKind::Chords,
                    blocks(0, BAR, &[&[64, 67, 72], &[62, 65, 71]]),
                ),
            ],
        ),
    ));
    out.push((
        "four-parts".into(),
        arrangement(
            "four-parts",
            (4, 4),
            2,
            vec![
                // Voiced as Playable is: the right hand holds the chord, the
                // counter-melody and the tune within its reach.
                (PartKind::Chords, blocks(0, BAR, &[&[64, 67], &[62, 65]])),
                (
                    PartKind::Melody,
                    line(0, BEAT, &[76, 77, 79, 76, 74, 72, 74, 71]),
                ),
                (PartKind::Counter, line(0, BEAT * 2, &[69, 71, 69, 67])),
                (PartKind::Bass, line(0, BEAT * 2, &[36, 43, 38, 43])),
            ],
        ),
    ));
    let mut raw = arrangement(
        "raw-cluster",
        (4, 4),
        1,
        vec![
            (
                PartKind::Chords,
                blocks(0, BAR, &[&[40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95]]),
            ),
            (PartKind::Melody, line(0, BAR, &[100])),
        ],
    );
    raw.voicing = Voicing::Raw;
    out.push(("raw-cluster".into(), raw));
    // A waltz: the bass on one, the chord on two and three; the tune above.
    let mut oom = Vec::new();
    for (bar, (root, chord)) in [
        (36u8, [52u8, 55, 60]),
        (43, [50, 53, 59]),
        (43, [50, 53, 59]),
        (36, [52, 55, 60]),
    ]
    .iter()
    .enumerate()
    {
        let at = bar as u32 * BEAT * 3;
        oom.push((at, BEAT, *root));
        for beat in 1..3 {
            for &p in chord {
                oom.push((at + beat * BEAT, BEAT, p));
            }
        }
    }
    out.push((
        "waltz".into(),
        arrangement(
            "waltz",
            (3, 4),
            4,
            vec![
                (
                    PartKind::Melody,
                    line(0, BEAT, &[72, 76, 79, 77, 74, 71, 74, 77, 79, 76, 72, 72]),
                ),
                (PartKind::Chords, oom),
            ],
        ),
    ));
    out
}

#[test]
fn every_plan_matches_its_golden_byte_for_byte() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden_plans");
    let update = std::env::var_os("UPDATE_GOLDENS").is_some();
    let goldens = goldens();
    assert_eq!(goldens.len(), 10);
    let mut changed = Vec::new();
    for (name, arrangement) in &goldens {
        let plan = plan(arrangement, InstrumentId::default());
        if arrangement.voicing == Voicing::Playable {
            assert!(
                plan.unreachable.is_empty(),
                "{name}: a Playable note unplayed"
            );
        }
        let json = format!("{}\n", serde_json::to_string_pretty(&plan).unwrap());
        let path = dir.join(format!("{name}.json"));
        if update {
            fs::create_dir_all(&dir).unwrap();
            fs::write(&path, &json).unwrap();
            continue;
        }
        let golden = fs::read_to_string(&path).unwrap_or_default();
        if golden != json {
            changed.push(name.clone());
        }
    }
    assert!(
        changed.is_empty(),
        "these plans changed — say so, and rewrite with UPDATE_GOLDENS=1: {changed:?}"
    );
}

/// The page's mock plays the core's own passages and plans
/// (`src/lib/ipc-fixtures.json`), never a copy that drifts: rewritten with the
/// goldens, compared byte for byte here.
#[test]
fn the_mocks_passages_are_the_cores() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/page/ipc-fixtures.json");
    let passages: Vec<serde_json::Value> = fixtures::ALL
        .iter()
        .map(|f| {
            let arrangement = f.arrangement();
            serde_json::json!({
                "id": f.id,
                "name": f.name,
                "notes": card_notes(&arrangement),
                "handPlan": plan(&arrangement, InstrumentId::default()),
                "arrangement": arrangement,
            })
        })
        .collect();
    let json = format!(
        "{}
",
        serde_json::to_string_pretty(&passages).unwrap()
    );
    if std::env::var_os("UPDATE_GOLDENS").is_some() {
        fs::write(&path, &json).unwrap();
        return;
    }
    assert!(
        fs::read_to_string(&path).unwrap_or_default() == json,
        "tests/page/ipc-fixtures.json is not the core's passages: rewrite with UPDATE_GOLDENS=1"
    );
}

/// The classics the page's mock offers (`src/lib/ipc-classics.json`): six of
/// them, the core's own files and plans — enough for the shelf's flows, not
/// all sixty to carry in every test build. Written compact, one line.
#[test]
fn the_mocks_classics_are_the_cores() {
    const MOCKED: [&str; 6] = [
        "mary-had-a-little-lamb",
        "twinkle-twinkle-little-star",
        "three-blind-mice",
        "jingle-bells",
        "silent-night",
        "ode-to-joy",
    ];
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/page/ipc-classics.json");
    let mocked: Vec<serde_json::Value> = MOCKED
        .iter()
        .map(|id| {
            let classic = classics::by_id(id).expect("a mocked classic exists");
            let arrangement = classic.arrangement();
            serde_json::json!({
                "id": classic.id,
                "title": classic.title,
                "credit": classic.credit,
                "year": classic.year,
                "notes": card_notes(&arrangement),
                "handPlan": plan(&arrangement, InstrumentId::default()),
                "arrangement": arrangement,
            })
        })
        .collect();
    let json = format!("{}\n", serde_json::to_string(&mocked).unwrap());
    if std::env::var_os("UPDATE_GOLDENS").is_some() {
        fs::write(&path, &json).unwrap();
        return;
    }
    assert!(
        fs::read_to_string(&path).unwrap_or_default() == json,
        "tests/page/ipc-classics.json is not the core's classics: rewrite with UPDATE_GOLDENS=1"
    );
}

/// PRD § 7: generation, the arrangement and the hand plan within 800 ms. The
/// plan alone, for 32 bars of four busy parts, is a small part of that.
#[test]
fn thirty_two_bars_of_four_parts_are_planned_quickly() {
    let mut melody = Vec::new();
    let mut counter = Vec::new();
    let mut chords = Vec::new();
    let mut bass = Vec::new();
    let tune = [72u8, 74, 76, 77, 79, 77, 76, 74];
    for bar in 0..32u32 {
        let at = bar * BAR;
        melody.extend(line(at, EIGHTH, &tune));
        counter.extend(line(at, BEAT, &[67, 65, 64, 65]));
        // Voiced as Playable is: the chord within the left hand's reach of the bass.
        let shift = (bar % 4) as u8;
        chords.extend(blocks(at, BAR, &[&[48 + shift, 52 + shift, 55 + shift]]));
        bass.extend(line(at, BEAT * 2, &[43 + shift, 45 + shift]));
    }
    let a = arrangement(
        "long",
        (4, 4),
        32,
        vec![
            (PartKind::Chords, chords),
            (PartKind::Melody, melody),
            (PartKind::Counter, counter),
            (PartKind::Bass, bass),
        ],
    );
    let started = std::time::Instant::now();
    let p = plan(&a, InstrumentId::default());
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    assert!(p.unreachable.is_empty());
    assert!(ms < 400.0, "{ms:.1} ms");
}
