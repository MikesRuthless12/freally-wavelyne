//! Keys, scales, standard fingerings and chord voicings — the music theory the course's
//! generated exercises are built from. Every table is the conventional one a teacher writes.

use super::day::{Hands, Mode};

/// A key's root as a pitch class (C = 0), from `"C"`, `"F#"`, `"Bb"`.
pub fn pitch_class(name: &str) -> Option<u8> {
    let mut chars = name.chars();
    let base: i8 = match chars.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let shift: i8 = match chars.as_str() {
        "" => 0,
        "#" => 1,
        "b" => -1,
        _ => return None,
    };
    Some(((base + shift).rem_euclid(12)) as u8)
}

/// The semitone steps above the root, the octave included, going up.
pub fn steps(mode: Mode) -> &'static [u8] {
    match mode {
        Mode::Major => &[0, 2, 4, 5, 7, 9, 11, 12],
        Mode::Minor | Mode::NaturalMinor => &[0, 2, 3, 5, 7, 8, 10, 12],
        Mode::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11, 12],
        // Going up; coming down the melodic minor is the natural minor (`descending`).
        Mode::MelodicMinor => &[0, 2, 3, 5, 7, 9, 11, 12],
        Mode::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
        Mode::MajorPentatonic => &[0, 2, 4, 7, 9, 12],
        Mode::MinorPentatonic => &[0, 3, 5, 7, 10, 12],
    }
}

/// The steps coming down, top first (only the melodic minor differs from `steps` reversed).
pub fn descending(mode: Mode) -> Vec<u8> {
    let up = if mode == Mode::MelodicMinor {
        steps(Mode::NaturalMinor)
    } else {
        steps(mode)
    };
    up.iter().rev().copied().collect()
}

/// The five-finger position's steps (root to fifth).
pub fn five(mode: Mode) -> [u8; 5] {
    match mode {
        Mode::Major => [0, 2, 4, 5, 7],
        _ => [0, 2, 3, 5, 7],
    }
}

/// Where a hand's position sits: the right hand's root in octave 4; the left hand's in octave 3
/// for C to F and octave 2 for G to B (`FORMAT.md`).
pub fn home(root: u8, hand: Hands) -> u8 {
    let octave4 = 60 + root;
    match hand {
        Hands::Left => {
            if root <= 5 {
                octave4 - 12
            } else {
                octave4 - 24
            }
        }
        _ => octave4,
    }
}

/// Where a two-octave scale starts: the right hand from octave 4 for C to F and octave 3 for
/// G to B; the left hand an octave below.
pub fn home_two_octaves(root: u8, hand: Hands) -> u8 {
    let right = if root <= 5 { 60 + root } else { 48 + root };
    match hand {
        Hands::Left => right - 12,
        _ => right,
    }
}

/// The standard one-octave fingering of a major or minor scale going up, eight fingers from the
/// root to the root, as teachers write it for every key: the white-key keys on the C pattern
/// (the right hand's F on 1 2 3 4, the left hand's B on 4 3 2 1), the black-key keys each its
/// own. The minors are the harmonic minor's; the natural and melodic minors use them too.
pub fn octave_fingering(root: u8, minor: bool, hand: Hands) -> [u8; 8] {
    const C_RIGHT: [u8; 8] = [1, 2, 3, 1, 2, 3, 4, 5];
    const C_LEFT: [u8; 8] = [5, 4, 3, 2, 1, 3, 2, 1];
    let left = hand == Hands::Left;
    match (minor, root % 12, left) {
        // F major and F minor: the right hand's 4 on the B flat.
        (_, 5, false) => [1, 2, 3, 4, 1, 2, 3, 4],
        // B major and B minor: the left hand starts on 4.
        (_, 11, true) => [4, 3, 2, 1, 4, 3, 2, 1],
        // The majors on black keys.
        (false, 10, false) => [4, 1, 2, 3, 1, 2, 3, 4],
        (false, 3, false) => [3, 1, 2, 3, 4, 1, 2, 3],
        (false, 8, false) => [3, 4, 1, 2, 3, 1, 2, 3],
        (false, 1, false) => [2, 3, 1, 2, 3, 4, 1, 2],
        (false, 6, false) => [2, 3, 4, 1, 2, 3, 1, 2],
        (false, 10 | 3 | 8 | 1, true) => [3, 2, 1, 4, 3, 2, 1, 3],
        (false, 6, true) => [4, 3, 2, 1, 3, 2, 1, 4],
        // The minors on black keys.
        (true, 6 | 1 | 8, false) => [3, 4, 1, 2, 3, 1, 2, 3],
        (true, 3, false) => [3, 1, 2, 3, 4, 1, 2, 3],
        (true, 10, false) => [2, 1, 2, 3, 1, 2, 3, 4],
        (true, 6, true) => [4, 3, 2, 1, 3, 2, 1, 4],
        (true, 1, true) => [3, 2, 1, 4, 3, 2, 1, 3],
        (true, 8, true) => [3, 2, 1, 3, 2, 1, 4, 3],
        (true, 3, true) => [2, 1, 4, 3, 2, 1, 3, 2],
        (true, 10, true) => [2, 1, 3, 2, 1, 4, 3, 2],
        (_, _, true) => C_LEFT,
        (_, _, false) => C_RIGHT,
    }
}

/// A chords source written in Nashville numbers, as Roman numerals (`"1 4 5- 6-_5"` →
/// `"I IV v vi-V"`): a number 1–7, `-` minor, `7` a seventh; two in a bar joined by `_`. The
/// numbers count from the key's own home note, major or minor.
pub fn with_numerals(c: &super::day::ChordsSource) -> Result<super::day::ChordsSource, String> {
    let Some(numbers) = &c.numbers else {
        return Ok(c.clone());
    };
    const ROMAN: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];
    let bar = |cell: &str| -> Result<String, String> {
        cell.split('_')
            .map(|n| {
                let mut chars = n.chars();
                let d = chars
                    .next()
                    .and_then(|c| c.to_digit(10))
                    .filter(|d| (1..=7).contains(d))
                    .ok_or_else(|| n.to_string())?;
                let rest = chars.as_str();
                let (minor, seventh) = match rest {
                    "" => (false, false),
                    "-" => (true, false),
                    "7" => (false, true),
                    "-7" => (true, true),
                    _ => return Err(n.to_string()),
                };
                let r = ROMAN[d as usize - 1];
                let r = if minor {
                    r.to_lowercase()
                } else {
                    r.to_string()
                };
                Ok(format!("{r}{}", if seventh { "7" } else { "" }))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(|v| v.join("-"))
    };
    let progression = numbers
        .split_whitespace()
        .map(bar)
        .collect::<Result<Vec<_>, _>>()?
        .join(" ");
    Ok(super::day::ChordsSource {
        progression,
        numbers: None,
        ..c.clone()
    })
}

/// The standard scale fingering, going up, for `octaves` octaves (one finger per note,
/// `steps(mode).len() - 1` per octave plus the top note).
pub fn scale_fingers(root: u8, mode: Mode, hand: Hands, octaves: u8) -> Vec<u8> {
    if mode == Mode::Chromatic {
        // By the key: 3 on every black key; the thumb on the white ones, except where two
        // white keys sit together — the right hand's F and C, the left hand's E and B — which
        // take 2 (`FORMAT.md`, the chromatic scale).
        let n = 12 * usize::from(octaves) + 1;
        return (0..n)
            .map(|i| {
                let pc = (usize::from(root) + i) % 12;
                if i == 0 {
                    1
                } else {
                    chromatic_finger(pc as u8, hand)
                }
            })
            .collect();
    }
    if matches!(mode, Mode::MajorPentatonic | Mode::MinorPentatonic) {
        let per = [1u8, 2, 3, 1, 2];
        let left = [3u8, 2, 1, 3, 2];
        let mut out: Vec<u8> = Vec::new();
        for _ in 0..octaves {
            out.extend(if hand == Hands::Left { left } else { per });
        }
        out.push(if hand == Hands::Left { 1 } else { 3 });
        return out;
    }
    let minor = !matches!(mode, Mode::Major);
    let f = octave_fingering(root, minor, hand);
    // Over more octaves the pattern repeats; the root it crosses on takes the right hand's
    // first finger and the left hand's last (the thumb, or the finger the key ends on).
    let joint = if hand == Hands::Left { f[7] } else { f[0] };
    let mut v = vec![f[0]];
    for o in 0..octaves.max(1) {
        if o > 0 {
            v.push(joint);
        }
        v.extend(&f[1..7]);
    }
    v.push(f[7]);
    v
}

fn chromatic_finger(pc: u8, hand: Hands) -> u8 {
    let black = matches!(pc, 1 | 3 | 6 | 8 | 10);
    if black {
        3
    } else if hand == Hands::Left {
        if matches!(pc, 4 | 11) {
            2
        } else {
            1
        }
    } else if matches!(pc, 0 | 5) {
        2
    } else {
        1
    }
}

/// A Roman numeral's chord in a key: (root pitch class, chord tones as semitones above it,
/// the printed symbol). `V7` is the dominant seventh; lower case is minor.
pub fn numeral(key_root: u8, minor_key: bool, numeral: &str) -> Option<(u8, Vec<u8>, String)> {
    let seventh = numeral.ends_with('7');
    let numeral = numeral.trim_end_matches('7');
    let diminished = numeral.ends_with('°') || numeral.ends_with('o');
    let augmented = numeral.ends_with('+');
    let body = numeral.trim_end_matches(['°', 'o', '+']);
    let degree = match body.to_ascii_uppercase().as_str() {
        "I" => 0,
        "II" => 1,
        "III" => 2,
        "IV" => 3,
        "V" => 4,
        "VI" => 5,
        "VII" => 6,
        _ => return None,
    };
    // A minor key's roots are its natural minor's (VII is the flat seventh, G in A minor); its
    // leading-tone chord, vii°, stands on the raised seventh.
    let scale = if minor_key {
        steps(Mode::NaturalMinor)
    } else {
        steps(Mode::Major)
    };
    let at = if minor_key && degree == 6 && diminished {
        11
    } else {
        scale[degree]
    };
    let root = (key_root + at) % 12;
    let minor = body.chars().all(|c| c.is_ascii_lowercase());
    let third = if minor || diminished { 3 } else { 4 };
    let fifth = if diminished {
        6
    } else if augmented {
        8
    } else {
        7
    };
    let mut tones = vec![0, third, fifth];
    if seventh {
        // A diminished seventh in a minor key (vii°7); a half-diminished one in a major key.
        tones.push(if diminished && minor_key { 9 } else { 10 });
    }
    let name = NAMES[usize::from(root)];
    let name = spell(name, key_root, minor_key);
    let symbol = format!(
        "{name}{}{}{}",
        if minor && !diminished { "m" } else { "" },
        if diminished {
            "°"
        } else if augmented {
            "+"
        } else {
            ""
        },
        if seventh { "7" } else { "" }
    );
    Some((root, tones, symbol))
}

const NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "G#", "A", "Bb", "B",
];

/// Flat keys spell their black keys as flats; sharp keys as sharps; C major and A minor keep
/// the usual names (C♯, E♭, F♯, G♯, B♭).
fn spell(name: &'static str, key_root: u8, minor_key: bool) -> String {
    let flat_key = matches!(
        (key_root, minor_key),
        (5 | 10 | 3 | 8 | 1, false) | (2 | 7 | 0 | 5 | 10, true)
    );
    let sharp_key = matches!(
        (key_root, minor_key),
        (7 | 2 | 9 | 4 | 11 | 6, false) | (4 | 11 | 6 | 1 | 8, true)
    );
    let out = match name {
        "C#" if flat_key => "Db",
        "F#" if flat_key => "Gb",
        "G#" if flat_key => "Ab",
        "Eb" if sharp_key => "D#",
        "Bb" if sharp_key => "A#",
        n => n,
    };
    out.replace('b', "♭").replace('#', "♯")
}

/// The chord shapes a lead sheet names, as semitones above the root, with their suffixes.
/// A seventh chord may leave out its fifth, as the classics' left hand does.
const SHAPES: [(&[u8], &str); 13] = [
    (&[0, 4, 7], ""),
    (&[0, 3, 7], "m"),
    (&[0, 3, 6], "dim"),
    (&[0, 4, 8], "aug"),
    (&[0, 4, 7, 10], "7"),
    (&[0, 4, 10], "7"),
    (&[0, 4, 7, 11], "maj7"),
    (&[0, 4, 11], "maj7"),
    (&[0, 3, 7, 10], "m7"),
    (&[0, 3, 10], "m7"),
    (&[0, 5, 7], "sus4"),
    (&[0, 2, 7], "sus2"),
    (&[0, 7], "5"),
];

/// The chord pitch classes make (the lowest first): its root and suffix (`""`, `m`, `dim`,
/// `aug`, `7`, `maj7`, `m7`, `sus4`, `sus2`, `5`), whatever the inversion — each tone tried as
/// the root from the lowest up, the first that makes a chord in the table winning. Tones that
/// make none are named by their lowest.
pub fn chord_of(tones: &[u8]) -> (u8, &'static str) {
    let named = tones.iter().find_map(|&root| {
        let mut shape: Vec<u8> = tones.iter().map(|c| (c + 12 - root % 12) % 12).collect();
        shape.sort_unstable();
        shape.dedup();
        SHAPES
            .iter()
            .find(|(s, _)| *s == shape.as_slice())
            .map(|(_, suffix)| (root % 12, *suffix))
    });
    named.unwrap_or((tones.first().map_or(0, |t| t % 12), ""))
}

/// The symbol a lead sheet prints for pitch classes struck together (the lowest first): the
/// root and its suffix, whatever the inversion (a beginner's lead sheet writes G, not G/D).
/// Spelled for the key.
pub fn chord_name(tones: &[u8], key_root: u8, minor_key: bool) -> String {
    let (root, suffix) = chord_of(tones);
    format!(
        "{}{suffix}",
        spell(NAMES[usize::from(root)], key_root, minor_key)
    )
}

/// [`chord_name`] of the notes struck together.
pub fn name_chord(pitches: &[u8], key_root: u8, minor_key: bool) -> String {
    let mut sorted = pitches.to_vec();
    sorted.sort_unstable();
    let mut tones: Vec<u8> = Vec::new();
    for p in sorted {
        if !tones.contains(&(p % 12)) {
            tones.push(p % 12);
        }
    }
    chord_name(&tones, key_root, minor_key)
}

/// The left hand's close voicing of a chord near its position: the inversion (three notes;
/// a seventh chord drops its fifth) that moves least from the home triad, as a teacher
/// voices I–IV–V7 so the little finger hardly moves. Lowest first.
// ⚠ The chord starts as its bottom note, so it is never empty.
#[allow(clippy::expect_used)]
pub fn voice(home_triad: [u8; 3], root: u8, tones: &[u8]) -> Vec<u8> {
    let classes: Vec<u8> = if tones.len() == 4 {
        // Root, third and seventh: the five-finger V7 (B–F–G in C).
        vec![root, (root + tones[1]) % 12, (root + tones[3]) % 12]
    } else {
        tones.iter().map(|t| (root + t) % 12).collect()
    };
    let low = home_triad[0].saturating_sub(5);
    let high = home_triad[2] + 5;
    let mut best: Option<(u32, Vec<u8>)> = None;
    for bottom in low..=high {
        if !classes.contains(&(bottom % 12)) {
            continue;
        }
        // Stack the other classes above the bottom note, each in the next octave slot.
        let mut chord = vec![bottom];
        let mut ok = true;
        for _ in 1..classes.len() {
            let last = *chord.last().expect("a chord has a bottom");
            let next = (last + 1..last + 13)
                .find(|p| classes.contains(&(p % 12)) && !chord.iter().any(|c| c % 12 == p % 12));
            match next {
                Some(p) => chord.push(p),
                None => ok = false,
            }
        }
        if !ok || chord.last().is_some_and(|top| top - bottom > 9) {
            continue;
        }
        let cost: u32 = chord
            .iter()
            .zip(home_triad.iter())
            .map(|(a, b)| u32::from(a.abs_diff(*b)))
            .sum();
        if best.as_ref().is_none_or(|(c, _)| cost < *c) {
            best = Some((cost, chord));
        }
    }
    best.map(|(_, c)| c).unwrap_or_default()
}

/// The left hand's fingers for a three-note voicing: 5 on the bottom, 1 on the top, and 3 in
/// the middle over a third — 2 over a fourth or wider.
pub fn chord_fingers(chord: &[u8]) -> Vec<u8> {
    match chord {
        [a, b, _] => vec![5, if b - a <= 4 { 3 } else { 2 }, 1],
        [_, _] => vec![5, 1],
        _ => vec![1; chord.len()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_primary_chords_are_voiced_as_teachers_voice_them() {
        let home = [48, 52, 55]; // C3 E3 G3
        let (r, t, s) = numeral(0, false, "IV").unwrap();
        assert_eq!((voice(home, r, &t), s.as_str()), (vec![48, 53, 57], "F"));
        let (r, t, s) = numeral(0, false, "V7").unwrap();
        assert_eq!((voice(home, r, &t), s.as_str()), (vec![47, 53, 55], "G7"));
        let (r, t, s) = numeral(9, true, "V7").unwrap();
        assert_eq!(s, "E7");
        assert_eq!(voice([45, 48, 52], r, &t), vec![44, 50, 52]); // G#2 D3 E3
        let (r, t, s) = numeral(9, true, "iv").unwrap();
        assert_eq!(
            (voice([45, 48, 52], r, &t), s.as_str()),
            (vec![45, 50, 53], "Dm")
        );
        assert_eq!(chord_fingers(&[48, 53, 57]), vec![5, 2, 1]);
        assert_eq!(chord_fingers(&[48, 52, 55]), vec![5, 3, 1]);
    }

    #[test]
    fn scale_fingerings_are_the_standard_ones() {
        assert_eq!(
            scale_fingers(0, Mode::Major, Hands::Right, 1),
            vec![1, 2, 3, 1, 2, 3, 4, 5]
        );
        assert_eq!(
            scale_fingers(5, Mode::Major, Hands::Right, 1),
            vec![1, 2, 3, 4, 1, 2, 3, 4]
        );
        assert_eq!(
            scale_fingers(7, Mode::Major, Hands::Left, 2),
            vec![5, 4, 3, 2, 1, 3, 2, 1, 4, 3, 2, 1, 3, 2, 1]
        );
        assert_eq!(
            scale_fingers(7, Mode::Major, Hands::Right, 2),
            vec![1, 2, 3, 1, 2, 3, 4, 1, 2, 3, 1, 2, 3, 4, 5]
        );
        assert_eq!(
            scale_fingers(5, Mode::Major, Hands::Right, 2),
            vec![1, 2, 3, 4, 1, 2, 3, 1, 2, 3, 4, 1, 2, 3, 4]
        );
        // C chromatic, right hand: 1-3-1-3-1-2-3-1-3-1-3-1-2.
        assert_eq!(
            scale_fingers(0, Mode::Chromatic, Hands::Right, 1),
            vec![1, 3, 1, 3, 1, 2, 3, 1, 3, 1, 3, 1, 2]
        );
        assert_eq!(
            scale_fingers(0, Mode::Chromatic, Hands::Left, 1),
            vec![1, 3, 1, 3, 2, 1, 3, 1, 3, 1, 3, 2, 1]
        );
    }

    #[test]
    fn positions_sit_where_the_format_says() {
        assert_eq!(home(0, Hands::Right), 60);
        assert_eq!(home(0, Hands::Left), 48);
        assert_eq!(home(7, Hands::Left), 43); // G2
        assert_eq!(home_two_octaves(7, Hands::Right), 55); // G3
        assert_eq!(pitch_class("Bb"), Some(10));
        assert_eq!(descending(Mode::MelodicMinor)[1], 10);
    }

    #[test]
    fn lead_sheets_name_the_classics_chords() {
        // The left hand's voicings in the classics, in G major.
        assert_eq!(name_chord(&[50, 55, 59], 7, false), "G"); // D G B
        assert_eq!(name_chord(&[47, 50, 55], 7, false), "G"); // B D G
        assert_eq!(name_chord(&[50, 54, 57], 7, false), "D"); // D F# A
        assert_eq!(name_chord(&[48, 52, 57], 7, false), "Am"); // C E A
        assert_eq!(name_chord(&[52, 57, 60], 7, false), "Am"); // E A C
        assert_eq!(name_chord(&[47, 53, 55], 0, false), "G7"); // B F G
        assert_eq!(name_chord(&[54, 60, 62], 7, false), "D7"); // F# C D
        assert_eq!(name_chord(&[48, 50, 54], 7, false), "D7"); // C D F#
        assert_eq!(name_chord(&[54, 57, 60], 0, false), "F♯dim"); // F# A C
                                                                  // Spelled for the key.
        assert_eq!(name_chord(&[46, 50, 53], 5, false), "B♭"); // in F major
        assert_eq!(name_chord(&[46, 50, 53], 0, false), "B♭"); // in C major
        assert_eq!(name_chord(&[49, 53, 56], 5, false), "D♭"); // in F major
        assert_eq!(name_chord(&[49, 53, 56], 9, false), "C♯"); // in A major
        assert_eq!(name_chord(&[51, 55, 58], 4, false), "D♯"); // in E major
    }
}
