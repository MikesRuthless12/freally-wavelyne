//! One key plays the chord, in the scale that is set (TASK-173).
//!
//! Mike, 2026-08-23: *"for the chords generator, a single key makes a 3-5 key
//! chord up and down the keyboard in the specific scale that is set, the same
//! goes with the keyboard `A,S,D,F,G,H,J,K,L,;`"*, and *"should be able to be
//! played as MIDI input as well"*.
//!
//! ⛔⛔ **This module exists so that there is exactly one chord builder.** The
//! on-screen keyboard, the typing row and live MIDI are three input paths and
//! the roadmap is explicit that they *"must reach the same function or they will
//! disagree the first time the scale changes"*. They each supply a root and a
//! velocity; everything about what a chord *is* lives here. It sits beside
//! [`super::chords`] because that generator already knows scales and qualities,
//! and because a producer playing along on a controller while watching the
//! on-screen keys is exactly the case a second implementation would break.
//!
//! ## The rule, and why it is not a shape slid up the keyboard
//!
//! **Adjacent keys are adjacent scale *degrees*, each with its own correct
//! quality.** In D minor the first degree is minor, the second is **diminished**
//! and the third is major. A parallel-shape implementation — take the tonic
//! triad and transpose it — gives Dm/Em/F♯m and is wrong twice over.
//!
//! The construction that gets this right for free is **stacking scale thirds**:
//! the chord on degree *d* is degrees *d*, *d+2*, *d+4*, *d+6*, *d+8*. Quality
//! falls out of the scale rather than being looked up, which is why this works
//! unchanged for every scale a session can be in — including the ones where
//! "the third" is not three or four semitones.
//!
//! [`crate::theory::degree_semitone`] was written for this: *"Degree 8 is degree
//! 1 an octave up, which is what makes stacking thirds a matter of adding 2 to
//! the degree — the caller never has to know how many degrees the scale has."*
//! So the five-note scales need no special case here.
//!
//! ## ⚠ ONE LINE OF THE ROADMAP'S VERIFY IS WRONG, AND IT IS RECORDED HERE
//!
//! `docs/product-roadmap.md` (TASK-173) says: *"set D minor, press the key
//! mapped to the second degree, hear E–G–B♭ (ii°) and not E–G♯–B. Change to D
//! major and the same finger gives E–G♯–B."*
//!
//! ▶ **The D minor half is right and is pinned by a test below.** ⛔ **The D
//! major half is not.** The second degree of D major is **E–G–B (Em, ii)**.
//! E–G♯–B is E *major* — the II of D major, a secondary dominant, and not a
//! diatonic chord of the scale at all. It is also, precisely, a parallel shape:
//! the major triad the tonic has, moved up a step — the very thing the same
//! entry forbids two sentences earlier. The entry's own stated principle
//! ("each with its own correct quality") and its own D-minor example both give
//! Em, so that is what this builds. ▶ Flagged for Mike rather than silently
//! resolved, because the verify step is what he will run.

use crate::pattern::Scale;
use crate::theory::{degree_semitone, scale_semitones};

/// The fewest notes one key makes — a triad.
pub const MIN_CHORD_NOTES: u8 = 3;
/// The most one key makes — a ninth. 3 = triad, 4 = seventh, 5 = ninth.
pub const MAX_CHORD_NOTES: u8 = 5;

/// The typing row Mike named, in order: `A S D F G H J K L ;`.
///
/// ⚠ **Ten keys against seven degrees.** The roadmap resolves it: *"map degree
/// 1–7 then 8–10 as the octave above, so the row reads as a continuous scale
/// rather than wrapping mid-hand."* Position 7 is therefore degree 8, which
/// [`degree_semitone`] already renders as degree 1 an octave up.
///
/// ⚠ `Quote` (`'`) continues the run to degree 11 rather than being left to play
/// a raw semitone. It sits at the end of the same physical row, and a row that
/// is a scale for ten keys and a chromatic bed for the eleventh is the kind of
/// seam a producer finds by accident.
pub const TYPING_ROW: [&str; 11] = [
    "KeyA",
    "KeyS",
    "KeyD",
    "KeyF",
    "KeyG",
    "KeyH",
    "KeyJ",
    "KeyK",
    "KeyL",
    "Semicolon",
    "Quote",
];

/// The scale degree a key of the typing row plays, counting from 1.
pub fn typing_row_degree(position: usize) -> i32 {
    position as i32 + 1
}

/// Which scale degree a played note names, counting from 1.
///
/// ⚠ **A note outside the scale snaps to the nearest degree below it.** The
/// on-screen keyboard draws all twelve semitones and a producer can press any of
/// them, so "there is no chord here" is not an available answer — the black key
/// between two degrees has to do something, and giving it the chord it is
/// closest to is the behaviour that reads as an instrument rather than as a bug.
pub fn degree_of(key_root: u8, scale: Scale, note: u8) -> i32 {
    let degrees = scale_semitones(scale);
    if degrees.is_empty() {
        return 1;
    }
    let pitch_class = (i32::from(note) - i32::from(key_root)).rem_euclid(12);
    // The last degree at or below the pressed pitch class. Walking down rather
    // than taking the nearest in either direction keeps the mapping monotonic:
    // sweeping up the keyboard must never step a chord backwards.
    let mut found = 0usize;
    for (index, &semitone) in degrees.iter().enumerate() {
        if i32::from(semitone) <= pitch_class {
            found = index;
        }
    }
    found as i32 + 1
}

/// The chord one key makes: the pressed note, then scale thirds stacked on it.
///
/// `notes` is clamped to [`MIN_CHORD_NOTES`]..=[`MAX_CHORD_NOTES`] — the single
/// control the roadmap asks for, where 3 is a triad, 4 a seventh and 5 a ninth.
///
/// The pressed note keeps its own octave and stays the bottom of the chord, so
/// the shape follows the hand up and down the keyboard.
pub fn chord_from_key(key_root: u8, scale: Scale, note: u8, notes: u8) -> Vec<u8> {
    let mut buffer = [0u8; MAX_CHORD_NOTES as usize];
    let count = chord_from_key_into(key_root, scale, note, notes, &mut buffer);
    buffer[..count].to_vec()
}

/// [`chord_from_key`] without the allocation, for the audio thread.
///
/// ⛔⛔ **THE PLUGIN CALLS THIS ONE, AND THAT IS NOT A MICRO-OPTIMISATION.** Both
/// input paths build their chord inside the process callback, and a `Vec` there
/// is an allocation on the audio thread — the thing this codebase refuses
/// everywhere else, to the point of rendering silence for a block rather than
/// growing a buffer. Writes into `out` and returns how many notes it wrote.
pub fn chord_from_key_into(
    key_root: u8,
    scale: Scale,
    note: u8,
    notes: u8,
    out: &mut [u8; MAX_CHORD_NOTES as usize],
) -> usize {
    let degrees = scale_semitones(scale);
    if degrees.is_empty() {
        out[0] = note;
        return 1;
    }
    let size = notes.clamp(MIN_CHORD_NOTES, MAX_CHORD_NOTES);
    let degree = degree_of(key_root, scale, note);
    let root_semitone = degree_semitone(degrees, degree);

    // ⚠ The pressed note, not the degree's own pitch, anchors the chord. A key
    // that snapped to its degree would move the note under the producer's
    // finger, which on a keyboard is the one thing that must never happen.
    let mut count = 0usize;
    for step in 0..i32::from(size) {
        let offset = degree_semitone(degrees, degree + step * 2) - root_semitone;
        let pitch = i32::from(note) + offset;
        // ⛔ Dropped rather than folded. Folding an upper extension back down an
        // octave to keep it in range would put the ninth below the third and
        // silently change the voicing; a chord that is a note short at the very
        // top of the keyboard is the honest outcome.
        if (0..=127).contains(&pitch) {
            out[count] = pitch as u8;
            count += 1;
        }
    }
    if count == 0 {
        out[0] = note;
        count = 1;
    }
    count
}

/// The MIDI note a typing-row key plays, before the chord is built on it.
///
/// `octave_base` is the note the row starts from — the same anchor the existing
/// single-note typing bed uses, so chord mode and note mode start in the same
/// place and switching between them does not move the hand.
pub fn typing_row_note(key_root: u8, scale: Scale, position: usize, octave_base: u8) -> u8 {
    let degrees = scale_semitones(scale);
    if degrees.is_empty() {
        return octave_base;
    }
    let offset = degree_semitone(degrees, typing_row_degree(position));
    // The row starts on the key's own tonic at or above `octave_base`, so the
    // scale the producer set is the scale under their fingers.
    let tonic_offset = (i32::from(key_root) - i32::from(octave_base)).rem_euclid(12);
    let pitch = i32::from(octave_base) + tonic_offset + offset;
    pitch.clamp(0, 127) as u8
}

// ─────────────────────── the two labels (TASK-174) ───────────────────────

/// What a chord is called, in the key the producer set.
///
/// ⛔⛔ **TWO LABELS, NOT ONE, AND THE ROADMAP SAYS WHICH DOES WHAT.** The
/// **symbol** (`Dm7`, `B♭maj7`) says what the chord *is*; the **numeral**
/// (`i`, `ii°`, `♭VII`) says what it is *doing* in the key. *"The numeral is the
/// half that teaches, and it is the half every competitor omits."*
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordLabel {
    /// `Dm7`. Always available — a chord can be named without a key.
    pub symbol: String,
    /// `ii°`. **Empty when no key is set**, which is deliberate: the roadmap
    /// requires *"draw the symbol and leave the numeral blank rather than
    /// picking"*, because the same three notes are `i` in one key and `vi` in
    /// another and a label that flickers is worse than none.
    pub numeral: String,
}

/// Pitch-class names, spelled with flats.
///
/// ⚠ **One spelling rather than a key-aware one.** Proper spelling needs the
/// key's signature (`D♭` in A♭ major, `C♯` in D major) and this dataset is
/// heavily minor — 1,654 models author `natural_minor` against 1,010 `major` —
/// where the flat spelling is right far more often than not. ▶ A key-aware
/// speller is a real improvement and a separate piece of work; it is not worth
/// blocking the labels on, and getting `C♯m` where `D♭m` was wanted is legible
/// either way.
const FLAT_NAMES: [&str; 12] = [
    "C", "D♭", "D", "E♭", "E", "F", "G♭", "G", "A♭", "A", "B♭", "B",
];

/// The roman numeral for each semitone above the key root.
///
/// ⛔ **Measured against the MAJOR scale, which is the convention and is why F
/// minor reads `i – ♭VI – ♭VII – i`.** Those three chords are perfectly diatonic
/// to F natural minor; they still carry flats, because a roman numeral names the
/// distance from the tonic in major-scale terms. Numbering against the session's
/// own scale would print `i – VI – VII` and disagree with every chart a producer
/// has ever read — and with the dataset, which authors `bVII` and `bII` already.
const NUMERALS: [&str; 12] = [
    "I", "♭II", "II", "♭III", "III", "IV", "♯IV", "V", "♭VI", "VI", "♭VII", "VII",
];

/// Name a chord from its pitch classes, in the key the producer set.
///
/// `tones` is the chord's pitch classes with the **root first** — the order
/// [`chord_from_key`] and the generator's own `ChordEvent` both produce. A
/// `key_root` of `None` yields a symbol and an empty numeral.
pub fn label(key_root: Option<u8>, tones: &[u8]) -> ChordLabel {
    let Some(&root) = tones.first() else {
        return ChordLabel {
            symbol: String::new(),
            numeral: String::new(),
        };
    };
    let root = root % 12;

    // Intervals above the root, deduplicated and sorted — the chord's shape
    // regardless of voicing, octave or how many times a note is doubled.
    let mut steps: Vec<u8> = tones
        .iter()
        .map(|&t| (t + 12 - root) % 12)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    steps.retain(|&s| s != 0);

    let has = |interval: u8| steps.contains(&interval);
    let third = if has(3) {
        Third::Minor
    } else if has(4) {
        Third::Major
    } else {
        Third::None
    };
    let fifth = if has(6) {
        Fifth::Diminished
    } else if has(8) && third == Third::Major {
        Fifth::Augmented
    } else {
        Fifth::Perfect
    };

    // ⚠ **Quality first, extension second**, because the extension's name
    // depends on it: a major seventh over a minor third is `mMaj7`, not `maj7`.
    let quality = match (third, fifth) {
        (Third::Minor, Fifth::Diminished) => "dim",
        (Third::Minor, _) => "m",
        (Third::Major, Fifth::Augmented) => "aug",
        (Third::Major, _) => "",
        // No third at all: a fifth is `5`, anything else is a suspension.
        (Third::None, _) if has(5) => "sus4",
        (Third::None, _) if has(2) => "sus2",
        (Third::None, _) => "5",
    };

    let seventh = if has(11) {
        "maj7"
    } else if has(10) {
        "7"
    } else {
        ""
    };
    let ninth = has(2) && third != Third::None;

    let mut symbol = String::from(FLAT_NAMES[usize::from(root)]);
    match quality {
        "dim" => symbol.push('°'),
        "aug" => symbol.push('+'),
        other => symbol.push_str(other),
    }
    // A diminished triad with a diminished seventh is `°7`; with a minor
    // seventh it is the half-diminished `m7♭5`, which is a different chord.
    if quality == "dim" && has(9) && !has(10) {
        symbol.push('7');
    } else if quality == "dim" && has(10) {
        symbol = format!("{}m7♭5", FLAT_NAMES[usize::from(root)]);
    } else if !seventh.is_empty() {
        symbol.push_str(seventh);
    }
    if ninth && !seventh.is_empty() {
        // `Dm9` reads better than `Dm7(9)` and is what a producer writes.
        symbol = symbol.replace('7', "9");
    }

    let numeral = match key_root {
        None => String::new(),
        Some(key) => {
            let step = (root + 12 - key % 12) % 12;
            let base = NUMERALS[usize::from(step)];
            // ⛔ **Case carries the quality**, which is the whole grammar of a
            // roman numeral: `VI` is a major chord on the sixth, `vi` a minor
            // one. Lowercasing the accidental too would give `♭vi` a stray
            // lowercase flat, so only the letters move.
            let letters: String = match third {
                Third::Minor => base.to_lowercase(),
                _ => base.to_owned(),
            };
            match (third, fifth) {
                (_, Fifth::Diminished) => format!("{letters}°"),
                (Third::Major, Fifth::Augmented) => format!("{letters}+"),
                _ => letters,
            }
        }
    };

    ChordLabel { symbol, numeral }
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Third {
    Major,
    Minor,
    None,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Fifth {
    Perfect,
    Diminished,
    Augmented,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D, as a MIDI pitch class.
    const D: u8 = 2;
    /// D4 — the D the on-screen keyboard opens around.
    const D4: u8 = 62;
    /// E4, a step above it.
    const E4: u8 = 64;

    #[test]
    fn the_second_degree_of_d_minor_is_a_diminished_triad() {
        // ▶ Mike's verify, exactly: "set D minor, press the key mapped to the
        // second degree, hear E–G–B♭ (ii°) and not E–G♯–B."
        let chord = chord_from_key(D, Scale::NaturalMinor, E4, 3);
        assert_eq!(chord, vec![64, 67, 70], "E–G–B♭, a diminished triad");

        // And the thing it must not be: E–G♯–B is 64, 68, 71.
        assert_ne!(chord, vec![64, 68, 71], "that is E major, a parallel shape");
    }

    #[test]
    fn the_same_finger_changes_quality_when_the_scale_changes() {
        // The point of the feature. ⚠ D major's second degree is E–G–B (Em, ii)
        // — see the module header: the roadmap's verify line says E–G♯–B, which
        // is E major and is not in the scale.
        let minor = chord_from_key(D, Scale::NaturalMinor, E4, 3);
        let major = chord_from_key(D, Scale::Major, E4, 3);
        assert_eq!(minor, vec![64, 67, 70], "ii° in D minor");
        assert_eq!(major, vec![64, 67, 71], "ii in D major — E–G–B");
        assert_ne!(minor, major, "the same finger, a different chord");
    }

    #[test]
    fn a_scale_supplies_its_own_qualities_rather_than_one_shape_moved() {
        // D natural minor: i, ii°, III, iv, v, VI, VII. The intervals above each
        // root are what say so — 3+4 is minor, 3+3 diminished, 4+3 major.
        let shape = |note: u8| {
            let c = chord_from_key(D, Scale::NaturalMinor, note, 3);
            (c[1] - c[0], c[2] - c[1])
        };
        assert_eq!(shape(62), (3, 4), "i — D minor");
        assert_eq!(shape(64), (3, 3), "ii° — E diminished");
        assert_eq!(shape(65), (4, 3), "III — F major");
        assert_eq!(shape(67), (3, 4), "iv — G minor");
        assert_eq!(shape(69), (3, 4), "v — A minor");
        assert_eq!(shape(70), (4, 3), "VI — B♭ major");
        assert_eq!(shape(72), (4, 3), "VII — C major");
    }

    #[test]
    fn one_control_gives_three_four_or_five_notes() {
        let sizes: Vec<usize> = (3..=5)
            .map(|n| chord_from_key(D, Scale::NaturalMinor, D4, n).len())
            .collect();
        assert_eq!(sizes, vec![3, 4, 5], "3 = triad, 4 = seventh, 5 = ninth");

        // Dm9 — D F A C E.
        assert_eq!(
            chord_from_key(D, Scale::NaturalMinor, D4, 5),
            vec![62, 65, 69, 72, 76]
        );
    }

    #[test]
    fn a_size_outside_the_range_is_clamped_rather_than_refused() {
        // The size arrives from a UI control and from a plugin parameter; a
        // value neither of them should be able to produce still has to play.
        assert_eq!(chord_from_key(D, Scale::NaturalMinor, D4, 0).len(), 3);
        assert_eq!(chord_from_key(D, Scale::NaturalMinor, D4, 99).len(), 5);
    }

    #[test]
    fn the_pressed_note_is_always_the_bottom_of_the_chord() {
        // ⛔ The note under the finger must not move. Checked across the whole
        // board and every scale, because snapping the root to its degree is the
        // obvious implementation and it is wrong.
        for scale in [
            Scale::Major,
            Scale::NaturalMinor,
            Scale::Dorian,
            Scale::Phrygian,
            Scale::HarmonicMinor,
            Scale::MinorPentatonic,
            Scale::Blues,
        ] {
            for note in 24..=96u8 {
                let chord = chord_from_key(D, scale, note, 5);
                assert_eq!(chord[0], note, "{scale:?} moved the pressed note");
                assert!(
                    chord.windows(2).all(|w| w[0] < w[1]),
                    "{scale:?} at {note} is not ascending: {chord:?}"
                );
            }
        }
    }

    #[test]
    fn a_five_note_scale_still_stacks_thirds() {
        // The five-note scales are why `degree_semitone` wraps rather than the
        // caller counting degrees. Minor pentatonic is [0, 3, 5, 7, 10]: the
        // chord on degree 1 is degrees 1, 3, 5 — 0, 5, 10.
        let chord = chord_from_key(0, Scale::MinorPentatonic, 60, 3);
        assert_eq!(chord, vec![60, 65, 70]);
        // And degree 4 wraps into the octave above rather than running out.
        let wrapped = chord_from_key(0, Scale::MinorPentatonic, 67, 5);
        assert_eq!(wrapped.len(), 5, "a ninth exists in a five-note scale too");
        assert!(wrapped.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn a_note_outside_the_scale_takes_the_chord_below_it() {
        // Sweeping up the keyboard must never step the chord backwards, which
        // is why the snap goes down rather than to the nearest in either
        // direction. E♭ is not in D minor; it takes E♭'s neighbour below, D.
        let degrees: Vec<i32> = (62..=74)
            .map(|n| degree_of(D, Scale::NaturalMinor, n))
            .collect();
        assert_eq!(
            degrees,
            vec![1, 1, 2, 3, 3, 4, 4, 5, 6, 6, 7, 7, 1],
            "monotonic, and the accidentals lean on the degree below"
        );
    }

    #[test]
    fn the_typing_row_reads_as_a_continuous_scale() {
        // ⚠ "map degree 1–7 then 8–10 as the octave above, so the row reads as a
        // continuous scale rather than wrapping mid-hand."
        let row: Vec<u8> = (0..TYPING_ROW.len())
            .map(|i| typing_row_note(D, Scale::NaturalMinor, i, 60))
            .collect();
        assert_eq!(row, vec![62, 64, 65, 67, 69, 70, 72, 74, 76, 77, 79]);
        assert!(
            row.windows(2).all(|w| w[0] < w[1]),
            "the hand runs up the scale without wrapping"
        );
        // The eighth key is the tonic an octave above the first — that is what
        // makes 8–10 read as a continuation rather than a restart.
        assert_eq!(row[7], row[0] + 12);
    }

    #[test]
    fn the_typing_row_starts_on_the_key_the_producer_set() {
        for (root, expected) in [(0u8, 60u8), (2, 62), (7, 67), (11, 71)] {
            let first = typing_row_note(root, Scale::Major, 0, 60);
            assert_eq!(first, expected, "the row opens on its own tonic");
        }
    }

    #[test]
    fn a_chord_at_the_top_of_the_board_is_short_rather_than_refolded() {
        // ⛔ Folding would put the ninth under the third and change the voicing
        // without saying so. A short chord at the very top is the honest answer.
        let chord = chord_from_key(D, Scale::NaturalMinor, 125, 5);
        assert!(chord.iter().all(|&n| n <= 127));
        assert!(!chord.is_empty(), "the pressed note always sounds");
        assert_eq!(chord[0], 125);
    }

    #[test]
    fn f_minor_reads_i_flat_six_flat_seven_i() {
        // ▶ **The roadmap's verify, exactly**: *"generate a chord progression in
        // F minor, and read i – ♭VI – ♭VII – i off the roll without counting
        // semitones."*
        const F: u8 = 5;
        const F3: u8 = 53;
        // ⚠ **Built from the scale's own degrees rather than from pitch classes
        // typed by hand.** F natural minor is F G A♭ B♭ C D♭ E♭, so the sixth is
        // D♭ and the seventh E♭ — writing `D` here instead of `D♭` is how this
        // test first asserted `VI`, which is a real chord in F minor and not the
        // one the progression uses.
        let degrees = [1, 6, 7, 1];
        let numerals: Vec<String> = degrees
            .iter()
            .map(|&degree| {
                let offset = degree_semitone(scale_semitones(Scale::NaturalMinor), degree);
                let chord = chord_from_key(F, Scale::NaturalMinor, F3 + offset as u8, 3);
                let tones: Vec<u8> = chord.iter().map(|n| n % 12).collect();
                label(Some(F), &tones).numeral
            })
            .collect();
        assert_eq!(numerals, vec!["i", "♭VI", "♭VII", "i"]);

        // And the symbols beside them, which is the other half of the readout.
        let symbols: Vec<String> = degrees
            .iter()
            .map(|&degree| {
                let offset = degree_semitone(scale_semitones(Scale::NaturalMinor), degree);
                let chord = chord_from_key(F, Scale::NaturalMinor, F3 + offset as u8, 3);
                let tones: Vec<u8> = chord.iter().map(|n| n % 12).collect();
                label(Some(F), &tones).symbol
            })
            .collect();
        assert_eq!(symbols, vec!["Fm", "D♭", "E♭", "Fm"]);
    }

    #[test]
    fn the_numeral_carries_the_quality_in_its_case() {
        // The grammar of a roman numeral: `VI` is major on the sixth, `vi`
        // minor, `vii°` diminished. Case is not decoration.
        const C: u8 = 0;
        let numeral = |tones: &[u8]| label(Some(C), tones).numeral;
        assert_eq!(numeral(&[0, 4, 7]), "I", "C major");
        assert_eq!(numeral(&[0, 3, 7]), "i", "C minor");
        assert_eq!(numeral(&[2, 5, 9]), "ii", "D minor");
        assert_eq!(numeral(&[2, 5, 8]), "ii°", "D diminished");
        assert_eq!(numeral(&[9, 1, 4]), "VI", "A major");
        assert_eq!(numeral(&[9, 0, 4]), "vi", "A minor");
        assert_eq!(numeral(&[10, 2, 5]), "♭VII", "B♭ major");
    }

    #[test]
    fn the_symbol_names_the_chord_a_producer_would_write() {
        let symbol = |tones: &[u8]| label(None, tones).symbol;
        assert_eq!(symbol(&[2, 5, 9]), "Dm");
        assert_eq!(symbol(&[2, 6, 9]), "D");
        assert_eq!(symbol(&[2, 5, 9, 0]), "Dm7");
        assert_eq!(symbol(&[10, 2, 5, 9]), "B♭maj7");
        assert_eq!(symbol(&[7, 11, 2, 5]), "G7");
        assert_eq!(symbol(&[4, 7, 10]), "E°");
        assert_eq!(symbol(&[0, 4, 8]), "C+");
    }

    #[test]
    fn a_half_diminished_is_not_a_diminished_seventh() {
        // ⛔ Two different chords that share a triad. B–D–F–A is `m7♭5`; B–D–F–A♭
        // is `°7`. Printing one for the other is a wrong label, not a rough one.
        assert_eq!(label(None, &[11, 2, 5, 9]).symbol, "Bm7♭5");
        assert_eq!(label(None, &[11, 2, 5, 8]).symbol, "B°7");
    }

    #[test]
    fn the_numeral_is_blank_when_no_key_is_set() {
        // ⛔ The roadmap: *"where no key is set, draw the symbol and leave the
        // numeral blank rather than picking."* C–E♭–G is `i` in C minor and `vi`
        // in E♭ major, and a label that flickers between them is worse than none.
        let named = label(None, &[0, 3, 7]);
        assert_eq!(named.symbol, "Cm");
        assert_eq!(named.numeral, "", "no key means no numeral");
    }

    #[test]
    fn the_same_chord_is_named_differently_in_two_keys() {
        // The reason the numeral is drawn from the key rather than the notes.
        assert_eq!(label(Some(0), &[0, 3, 7]).numeral, "i", "C minor");
        assert_eq!(label(Some(3), &[0, 3, 7]).numeral, "vi", "E♭ major");
    }

    #[test]
    fn a_voicing_does_not_change_the_name() {
        // Octaves, inversions and doublings are voicing, not identity — the
        // roll passes whatever is sounding and must get one answer.
        let plain = label(Some(2), &[2, 5, 9]);
        for voiced in [
            vec![2, 5, 9, 2],
            vec![2, 17 % 12, 21 % 12],
            vec![2, 5, 9, 5, 9],
        ] {
            assert_eq!(
                label(Some(2), &voiced),
                plain,
                "{voiced:?} renamed the chord"
            );
        }
    }

    #[test]
    fn every_chord_the_builder_makes_can_be_named() {
        // The property that matters: the labels are drawn over the builder's own
        // output, so anything it can produce has to have a name.
        for scale in Scale::ALL {
            for root in 0..12u8 {
                for note in 48..72u8 {
                    for size in MIN_CHORD_NOTES..=MAX_CHORD_NOTES {
                        let chord = chord_from_key(root, scale, note, size);
                        let tones: Vec<u8> = chord.iter().map(|n| n % 12).collect();
                        let named = label(Some(root), &tones);
                        assert!(!named.symbol.is_empty(), "{scale:?} {note} went unnamed");
                        assert!(!named.numeral.is_empty(), "{scale:?} {note} has no numeral");
                    }
                }
            }
        }
    }

    #[test]
    fn every_scale_produces_a_playable_chord_on_every_key() {
        // The property that matters when the scale list grows: no panic, no
        // empty chord, nothing out of MIDI range, anywhere on the board.
        for scale in Scale::ALL {
            for root in 0..12u8 {
                for note in 0..=127u8 {
                    let chord = chord_from_key(root, scale, note, 5);
                    assert!(!chord.is_empty(), "{scale:?} gave nothing at {note}");
                    assert!(chord.iter().all(|&n| n <= 127));
                }
            }
        }
    }
}
