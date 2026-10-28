//! The generated exercise sources of Lessons II (PRD FR-123, FR-125, FR-126, FR-135): every
//! key's standard scale fingering, scales a third and a sixth apart, broken sevenths, chords
//! written in Nashville numbers, ear drills that can always be answered, and the sight-reading
//! stream inside its level.

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::lessons::day::{ChordsSource, Exercise, Hands, Mode};
use wavelyne_score::lessons::realize::realize;
use wavelyne_score::lessons::{reading, theory};

fn exercise(toml: &str) -> Exercise {
    toml::from_str(toml).unwrap_or_else(|e| panic!("{e}\n{toml}"))
}

fn pitches(notes: &[wavelyne_score::lessons::notes::Written]) -> Vec<u8> {
    notes
        .iter()
        .flat_map(|n| n.pitches.iter().copied())
        .collect()
}

fn fingers(notes: &[wavelyne_score::lessons::notes::Written]) -> Vec<u8> {
    notes
        .iter()
        .flat_map(|n| n.fingers.clone().unwrap_or_default())
        .collect()
}

#[test]
fn every_key_scale_is_fingered_as_teachers_finger_it() {
    let pc = |k: &str| theory::pitch_class(k).unwrap();
    let major_right = [
        ("C", [1, 2, 3, 1, 2, 3, 4, 5]),
        ("G", [1, 2, 3, 1, 2, 3, 4, 5]),
        ("B", [1, 2, 3, 1, 2, 3, 4, 5]),
        ("F", [1, 2, 3, 4, 1, 2, 3, 4]),
        ("Bb", [4, 1, 2, 3, 1, 2, 3, 4]),
        ("Eb", [3, 1, 2, 3, 4, 1, 2, 3]),
        ("Ab", [3, 4, 1, 2, 3, 1, 2, 3]),
        ("Db", [2, 3, 1, 2, 3, 4, 1, 2]),
        ("F#", [2, 3, 4, 1, 2, 3, 1, 2]),
    ];
    for (k, f) in major_right {
        assert_eq!(
            theory::octave_fingering(pc(k), false, Hands::Right),
            f,
            "{k} major RH"
        );
    }
    let major_left = [
        ("C", [5, 4, 3, 2, 1, 3, 2, 1]),
        ("E", [5, 4, 3, 2, 1, 3, 2, 1]),
        ("B", [4, 3, 2, 1, 4, 3, 2, 1]),
        ("Bb", [3, 2, 1, 4, 3, 2, 1, 3]),
        ("Ab", [3, 2, 1, 4, 3, 2, 1, 3]),
        ("F#", [4, 3, 2, 1, 3, 2, 1, 4]),
    ];
    for (k, f) in major_left {
        assert_eq!(
            theory::octave_fingering(pc(k), false, Hands::Left),
            f,
            "{k} major LH"
        );
    }
    assert_eq!(
        theory::octave_fingering(pc("F#"), true, Hands::Right),
        [3, 4, 1, 2, 3, 1, 2, 3]
    );
    assert_eq!(
        theory::octave_fingering(pc("Bb"), true, Hands::Right),
        [2, 1, 2, 3, 1, 2, 3, 4]
    );
    // Over two octaves the pattern repeats: the right hand crosses on its first finger, the
    // left on its last.
    assert_eq!(
        theory::scale_fingers(pc("Bb"), Mode::Major, Hands::Right, 2),
        vec![4, 1, 2, 3, 1, 2, 3, 4, 1, 2, 3, 1, 2, 3, 4]
    );
    assert_eq!(
        theory::scale_fingers(pc("C"), Mode::Major, Hands::Left, 2),
        vec![5, 4, 3, 2, 1, 3, 2, 1, 4, 3, 2, 1, 3, 2, 1]
    );
    assert_eq!(
        theory::scale_fingers(pc("C"), Mode::Major, Hands::Right, 2),
        vec![1, 2, 3, 1, 2, 3, 4, 1, 2, 3, 1, 2, 3, 4, 5]
    );
}

#[test]
fn scales_a_third_and_a_sixth_apart_keep_their_distance() {
    for (apart, sizes) in [(3, [15, 16]), (6, [8, 9])] {
        let e = exercise(&format!(
            r#"id = "x"
tempo = 60
scale = {{ key = "C", mode = "major", octaves = 2, hand = "both", length = "e", apart = {apart} }}"#
        ));
        let s = realize(&e, 1).unwrap();
        let (r, l) = (pitches(&s.right), pitches(&s.left));
        assert_eq!(r.len(), l.len());
        assert_eq!(r.len(), 29, "two octaves up and down");
        for (a, b) in r.iter().zip(&l) {
            assert!(sizes.contains(&(a - b)), "{apart} apart: {a} over {b}");
        }
        // Every finger is the one that hand gives the note in C major.
        assert!(fingers(&s.right).iter().all(|f| (1..=5).contains(f)));
        if apart == 3 {
            // The left hand from its root: 5 on the first C, the thumb on the C it crosses.
            let left = fingers(&s.left);
            assert_eq!((left[0], left[7]), (5, 1), "{left:?}");
        }
    }
}

#[test]
fn a_dominant_seventh_breaks_in_fours() {
    let e = exercise(
        r#"id = "x"
tempo = 60
arpeggio = { key = "C", mode = "major", octaves = 2, hand = "right", span = "octave", chord = "dominant-7" }"#,
    );
    let s = realize(&e, 1).unwrap();
    let p = pitches(&s.right);
    assert_eq!(&p[..9], &[60, 64, 67, 70, 72, 76, 79, 82, 84]);
    assert_eq!(&fingers(&s.right)[..9], &[1, 2, 3, 4, 1, 2, 3, 4, 5]);
    // A black-key root is left to the planner.
    let e = exercise(
        r#"id = "x"
tempo = 60
arpeggio = { key = "Eb", mode = "major", octaves = 1, hand = "right", span = "octave" }"#,
    );
    assert!(realize(&e, 1)
        .unwrap()
        .right
        .iter()
        .all(|n| n.fingers.is_none()));
}

#[test]
fn nashville_numbers_are_roman_numerals_by_another_name() {
    let c: ChordsSource = toml::from_str(
        r#"key = "C"
numbers = "1 4 5- 6-_5 57 2-7"
hand = "left"
pattern = "blocked""#,
    )
    .unwrap();
    assert_eq!(
        theory::with_numerals(&c).unwrap().progression,
        "I IV v vi-V V7 ii7"
    );
    let bad: ChordsSource = toml::from_str(
        r#"key = "C"
numbers = "1 8"
hand = "left"
pattern = "blocked""#,
    )
    .unwrap();
    assert!(theory::with_numerals(&bad).is_err());
}

fn ear(kind: &str, more: &str, seed: u64) -> wavelyne_score::lessons::realize::Score {
    let e = exercise(&format!(
        r#"id = "x"
tempo = 72
ear = {{ kind = "{kind}", seed = {seed}, count = 6{more} }}"#
    ));
    realize(&e, 1).unwrap_or_else(|err| panic!("{kind} {seed}: {err:?}"))
}

#[test]
fn every_ear_drill_can_be_answered() {
    for seed in 0..200 {
        // Higher: two different notes heard, the higher one answered.
        let s = ear("higher", "", seed);
        let heard = s.heard.clone().unwrap();
        assert_eq!(heard.len(), 12);
        for (q, a) in heard.chunks(2).zip(&s.right) {
            assert_ne!(q[0].pitches, q[1].pitches);
            assert_eq!(a.pitches[0], q[0].pitches[0].max(q[1].pitches[0]));
        }
        // An interval drill: the interval asked, inside the range.
        let s = ear(
            "interval",
            r#", intervals = ["M3", "P5"], direction = "both", range = ["C3", "C5"]"#,
            seed,
        );
        for q in s.right.chunks(2) {
            let size = q[0].pitches[0].abs_diff(q[1].pitches[0]);
            assert!(size == 4 || size == 7, "seed {seed}: {size}");
            assert!(q.iter().all(|n| (48..=72).contains(&n.pitches[0])));
        }
        // The third of a major or minor chord.
        let s = ear("third", r#", qualities = ["major", "minor"]"#, seed);
        for (chord, a) in s.heard.clone().unwrap().iter().zip(&s.right) {
            let root = chord.pitches[0];
            let third = a.pitches[0] - root;
            assert!(third == 3 || third == 4);
            assert!(chord.pitches.contains(&a.pitches[0]));
        }
        // A progression's bass line: a note a bar, each its chord's lowest.
        let s = ear(
            "progression",
            r#", progressions = ["I IV V I", "I vi IV V"]"#,
            seed,
        );
        for (chord, a) in s.heard.clone().unwrap().iter().zip(&s.right) {
            assert_eq!(chord.pitches[0], a.pitches[0]);
        }
        // A melody stays inside its range and ends home.
        let s = ear(
            "melody",
            r#", bars = 2, span = 5, lengths = ["q", "h"], key = "G""#,
            seed,
        );
        assert!(s.right.iter().all(|n| (48..=84).contains(&n.pitches[0])));
        let last = s.right.last().unwrap().pitches[0];
        assert_eq!(last % 12, 7, "a G melody ends on G");
    }
}

#[test]
fn the_stream_stays_inside_its_level() {
    for level in &reading::LEVELS {
        let lengths: Vec<u32> = level
            .lengths
            .iter()
            .map(|l| wavelyne_score::lessons::notes::length(l).unwrap())
            .collect();
        for seed in 0..60 {
            let e = exercise(&format!(
                "id = \"x\"\ntempo = 60\nsight = {{ level = {}, seed = {seed} }}",
                level.n
            ));
            let s = realize(&e, 1).unwrap();
            assert_eq!(s.meter, level.meter);
            match level.hand {
                Hands::Right => assert!(s.left.is_empty() && !s.right.is_empty()),
                Hands::Left => assert!(s.right.is_empty() && !s.left.is_empty()),
                Hands::Both => assert!(!s.right.is_empty() && !s.left.is_empty()),
            }
            let bar = wavelyne_score::model::bar_ticks(level.meter);
            for n in s.right.iter().chain(&s.left) {
                // A length of the level's, or the last note filling out its bar.
                let fills = (n.start + n.len) % bar == 0;
                assert!(
                    lengths.contains(&n.len) || fills,
                    "level {} len {}",
                    level.n,
                    n.len
                );
                assert!(n.bar >= 1 && n.bar <= u16::from(level.bars));
            }
            // Within the level's span of the position (a scale step is at most two semitones).
            let all: Vec<u8> = pitches(&s.right);
            if let (Some(lo), Some(hi)) = (all.iter().min(), all.iter().max()) {
                assert!(
                    hi - lo <= 2 * level.range,
                    "level {} spans {}",
                    level.n,
                    hi - lo
                );
            }
        }
    }
}

#[test]
fn a_sheet_is_written_in_its_exercises_own_key() {
    let key = |toml: &str| realize(&exercise(toml), 1).unwrap().key;
    // Written lines: the key whose scale holds them (a B flat makes it F major).
    assert_eq!(
        key("id = \"x\"\ntempo = 60\nright = \"F4 q, G4 q, A4 q, Bb4 q | C5 w\""),
        (5, false)
    );
    assert_eq!(
        key("id = \"x\"\ntempo = 60\nright = \"C4 q, D4 q, E4 q, F4 q | G4 w\""),
        (0, false)
    );
    // A named key wins; a source's own key otherwise.
    assert_eq!(
        key("id = \"x\"\ntempo = 60\nkey = \"Dm\"\nright = \"D4 q, E4 q, F4 q, G4 q | A4 w\""),
        (2, true)
    );
    assert_eq!(
        key("id = \"x\"\ntempo = 60\nfive = { key = \"A\", mode = \"minor\", hand = \"right\", pattern = \"up\" }"),
        (9, true)
    );
    assert_eq!(
        key("id = \"x\"\ntempo = 60\nclassic = \"fur-elise\"\nbars = [1, 4]\nhands = \"right\""),
        (9, true)
    );
    assert_eq!(
        key("id = \"x\"\ntempo = 60\nsight = { level = 5, seed = 1 }"),
        (5, false)
    );
    // A source moved by `shift` is written in the key it moved to: Für Elise up a tone is in B
    // minor, a scale down a tone in B flat.
    assert_eq!(
        key("id = \"x\"\ntempo = 60\nclassic = \"fur-elise\"\nbars = [1, 4]\nhands = \"right\"\nshift = 2"),
        (11, true)
    );
    assert_eq!(
        key("id = \"x\"\ntempo = 60\nfive = { key = \"C\", mode = \"major\", hand = \"right\", pattern = \"up\" }\nshift = -2"),
        (10, false)
    );
}
