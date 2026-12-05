//! What a fingering costs (PRD FR-016): the twelve rules of a 1997 piano-fingering study
//! (*Music Perception* 14(4)), extended to chords after a 2007 fingering model, on the
//! keyboard's real geometry.
//!
//! ⛔ **Checked against the paper (2026-10-14).** Table 1 is the PRD's table,
//! value for value. The rules' points are the paper's: thumb on black is 1, plus
//! 2 for each white neighbour, and five on black is 2 for each white neighbour
//! (the PRD's summary had halved them).
//!
//! **Where Handscore departs from the paper, and why:**
//! - **Two measures of distance.** The paper's rules are calibrated in
//!   semitones, and kept so: that is what makes the thumb pass at E–F and B–C
//!   in C major, as every method teaches. Where the hand's geometry is the
//!   question — the shape of a chord under the fingers, how far the hand
//!   travels — the keys' physical positions are used (the paper's own footnote
//!   8): a key's centre along the keyboard in average semitones (an octave =
//!   12), so E–F is as wide as C–D and a black key sits where it really is.
//! - **Only MaxPrac is a wall, and only between notes held together.** Between
//!   consecutive notes a leap past MaxPrac is a jump of the hand, and the little
//!   finger passing the thumb beyond the paper's semitone a near-veto (both
//!   [`BEYOND_PRAC`] and 4 a semitone). The paper's other MinPracs are not
//!   enforced: they forbid passing the thumb a fourth under the third finger —
//!   on purpose, since arpeggios are seldom played finger-legato — but the
//!   hands must still play them.
//! - **The same finger may play two notes in a row**: free on the same key (a
//!   repeated note, where nothing paid for landing on it — a weak finger, the
//!   thumb's anchor, the thumb on black — is paid twice), nearly forbidden on
//!   another ([`SAME_FINGER`]).
//! - **Scales, as the methods teach them.** With the paper's weights a
//!   two-octave scale comes out with an extra pass under the 3rd finger, or the
//!   thumb on B♭, rather than the books' groups of three and four. Three changes
//!   give the books' fingering of every scale in the fixtures, each one in the
//!   middle of the range of weights that does (`core/tests/fingering_fixtures.rs`):
//!   a thumb pass is not also a stretch (the small-span and passing rules price
//!   it — with the stretch, the whole-tone pass under the 4th finger cost more
//!   than two passes under the 3rd); every pass costs [`PASSING`] more (fewer
//!   changes of position, the paper's own economy principle); and the thumb
//!   landing on the key's tonic, or a fourth beyond it in the hand's direction
//!   (the scale's two tetrachords: the right hand's subdominant, the left
//!   hand's dominant), earns [`ANCHOR`] — on a white key, once a landing.
//! - **Chords** (a published piano-fingering model's vertical cost): every pair of notes held
//!   together pays the first three rules, and each finger pays half a point per
//!   white key it sits away from its natural place in the hand (consecutive
//!   fingers on consecutive white keys — the paper's own "relaxed" idea), which is
//!   why a root-position triad is 1-3-5 and not 1-2-4.
//! - **Moving between chords** costs the distance the hand travels.
//!
//! Everything here is for the right hand. The left hand is its mirror: its
//! notes are reflected (`x → −x`) before they are costed, which is the paper's
//! own way of adapting the table.

use crate::model::PIANO_LOW;

/// The finger pairs' spans in semitones, right hand, rising (a published piano-fingering study
/// 1997, Table 1): `[MinPrac, MinComf, MinRel, MaxRel, MaxComf, MaxPrac]` for
/// 1-2, 1-3, 1-4, 1-5, 2-3, 2-4, 2-5, 3-4, 3-5, 4-5.
pub const TABLE: [[f64; 6]; 10] = [
    [-5.0, -3.0, 1.0, 5.0, 8.0, 10.0],
    [-4.0, -2.0, 3.0, 7.0, 10.0, 12.0],
    [-3.0, -1.0, 5.0, 9.0, 12.0, 14.0],
    [-1.0, 1.0, 7.0, 10.0, 13.0, 15.0],
    [1.0, 1.0, 1.0, 2.0, 3.0, 5.0],
    [1.0, 1.0, 3.0, 4.0, 5.0, 7.0],
    [2.0, 2.0, 5.0, 6.0, 8.0, 10.0],
    [1.0, 1.0, 1.0, 2.0, 2.0, 4.0],
    [1.0, 1.0, 3.0, 4.0, 5.0, 7.0],
    [1.0, 1.0, 1.0, 2.0, 3.0, 5.0],
];

/// One finger pair's spans (see [`TABLE`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub min_prac: f64,
    pub min_comf: f64,
    pub min_rel: f64,
    pub max_rel: f64,
    pub max_comf: f64,
    pub max_prac: f64,
}

/// The spans of fingers `lo < hi` (1 thumb … 5 little finger).
pub fn span(lo: u8, hi: u8) -> Span {
    assert!(
        (1..hi).contains(&lo) && hi <= 5,
        "a finger pair is two fingers, lower first: {lo}-{hi}"
    );
    // Rows 1-2…1-5, then 2-3…2-5, then 3-4, 3-5, then 4-5.
    let row = match lo {
        1 => hi - 2,
        2 => hi + 1,
        3 => hi + 3,
        _ => 9,
    };
    let [min_prac, min_comf, min_rel, max_rel, max_comf, max_prac] = TABLE[usize::from(row)];
    Span {
        min_prac,
        min_comf,
        min_rel,
        max_rel,
        max_comf,
        max_prac,
    }
}

/// The width of the average semitone, in white keys: an octave is 7 white keys.
const SEMITONE_IN_WHITES: f64 = 7.0 / 12.0;

/// Each pitch class's centre from its octave's C, in white keys (PRD § 9: black
/// keys on equal slots — `src/scene/pianos/keys.ts`, number for number).
const CENTRE: [f64; 12] = [
    0.5,
    0.9,
    1.5,
    2.1,
    2.5,
    3.5,
    3.0 + 0.857,
    4.5,
    3.0 + 2.0,
    5.5,
    3.0 + 3.143,
    6.5,
];

/// Whether `pitch` is a black key.
pub fn is_black(pitch: u8) -> bool {
    matches!(pitch % 12, 1 | 3 | 6 | 8 | 10)
}

/// Where key `pitch` is along the keyboard, in average semitones (C4 to C5 is
/// exactly 12; C4 to E4 is about 3.43, E4 to F4 about 1.71).
pub fn x(pitch: u8) -> f64 {
    let whites = f64::from(pitch / 12) * 7.0 + CENTRE[usize::from(pitch % 12)];
    whites / SEMITONE_IN_WHITES
}

/// One white key, in average semitones.
pub const WHITE: f64 = 1.0 / SEMITONE_IN_WHITES;

/// The first three rules (stretch, small span, large span) for finger `f`
/// on one note and finger `g` on the other, the second `interval` semitones
/// above the first (negative below) — the paper's appendix, which reflects
/// the table for `f > g`.
pub fn span_cost(f: u8, g: u8, interval: f64) -> f64 {
    let (stretch, span) = span_rules(f, g, interval);
    stretch + span
}

/// [`span_cost`] in its two parts: the stretch rule, and the small- and
/// large-span rules.
fn span_rules(f: u8, g: u8, interval: f64) -> (f64, f64) {
    debug_assert_ne!(f, g);
    // In the table's order: from the lower finger's note to the higher's.
    let (lo, hi, i) = if f < g {
        (f, g, interval)
    } else {
        (g, f, -interval)
    };
    let s = span(lo, hi);
    // 1. Stretch: 2 points a semitone beyond the comfortable span.
    let stretch = if i > s.max_comf {
        2.0 * (i - s.max_comf)
    } else if i < s.min_comf {
        2.0 * (s.min_comf - i)
    } else {
        0.0
    };
    // 2–3. Small and large span: 1 a semitone outside the relaxed span with the
    // thumb, 2 without it.
    let rate = if lo == 1 { 1.0 } else { 2.0 };
    let span = if i < s.min_rel {
        rate * (s.min_rel - i)
    } else if i > s.max_rel {
        rate * (i - s.max_rel)
    } else {
        0.0
    };
    (stretch, span)
}

/// Whether fingers `lo < hi` can hold notes `interval` apart together: the
/// higher finger's note at or above the lower's, and no wider than MaxPrac.
pub fn can_hold(lo: u8, hi: u8, interval: f64) -> bool {
    interval > 0.0 && interval <= span(lo, hi).max_prac + 1e-9
}

/// One note as a fingering sees it: where it is in semitones and along the
/// keyboard (both mirrored for the left hand), and whether it is black.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub pitch: u8,
    /// The pitch, negated for the left hand: what the paper's rules measure.
    pub s: f64,
    /// [`x`], negated for the left hand: where the key physically is.
    pub x: f64,
    pub black: bool,
}

impl Key {
    /// Key `pitch` as the right hand sees it, or the left hand (mirrored).
    pub fn new(pitch: u8, mirrored: bool) -> Self {
        let (s, x) = (f64::from(pitch), x(pitch));
        let sign = if mirrored { -1.0 } else { 1.0 };
        Self {
            pitch,
            s: sign * s,
            x: sign * x,
            black: is_black(pitch),
        }
    }
}

/// One finger playing two different keys in a row, before the distance.
pub const SAME_FINGER: f64 = 10.0;
/// Consecutive notes past the paper's practical span, before the distance.
pub const BEYOND_PRAC: f64 = 10.0;
/// What every thumb pass costs on top of the paper's thumb-passing rule.
pub const PASSING: f64 = 3.0;
/// The thumb landing on one of the key's two anchors (see the notes): taken
/// off the cost.
pub const ANCHOR: f64 = 4.0;

/// Whether `pitch` is an anchor of the key whose tonic is pitch class `tonic`
/// for this hand: the tonic, or a fourth beyond it in the hand's direction
/// (the right hand's subdominant, the left hand's dominant), on a white key.
pub fn anchor(pitch: u8, tonic: u8, mirrored: bool) -> bool {
    let fourth = (if mirrored { tonic + 7 } else { tonic + 5 }) % 12;
    let class = pitch % 12;
    !is_black(pitch) && (class == tonic % 12 || class == fourth)
}

/// Moving one finger from a note to the next (both single notes): rules 1–3,
/// 8 (three-to-four), 9 (four-on-black), the neighbour parts of 10 and 11
/// (thumb and five on black next to a white key) and 12 (thumb passing). The
/// same finger twice is free on the same key and a jump of the hand on another.
pub fn step_cost(f: u8, a: Key, g: u8, b: Key) -> f64 {
    let interval = b.s - a.s;
    if f == g {
        return if a.pitch == b.pitch {
            0.0
        } else {
            // Not in the paper, which forbids it in legato: as if the table had
            // a row for the same finger, every span 0 (the paper's own words),
            // the stretch and span rules on the whole interval (4 a
            // semitone) — and a near-veto, so it is the hand's last resort
            // between neighbouring keys and only a leap's first choice.
            SAME_FINGER + 4.0 * interval.abs()
        };
    }
    // 12. Thumb passing: the thumb under a finger going up, or a finger over
    // the thumb coming down — which is not also a stretch (see the notes).
    let passing = (g == 1 && f > 1 && interval > 0.0) || (f == 1 && g > 1 && interval < 0.0);
    let mut cost = if passing {
        span_rules(f, g, interval).1
    } else {
        span_cost(f, g, interval)
    };
    // The paper's practical spans, which it never crosses between consecutive
    // notes: a near-veto here, so a leap or an arpeggio's pass still gets the
    // least-bad fingering.
    let (lo, hi, i) = if f < g {
        (f, g, interval)
    } else {
        (g, f, -interval)
    };
    let s = span(lo, hi);
    if i < s.min_prac && hi == 5 {
        cost += BEYOND_PRAC + 4.0 * (s.min_prac - i);
    } else if i > s.max_prac {
        cost += BEYOND_PRAC + 4.0 * (i - s.max_prac);
    }
    // 8. Three-to-four.
    if f == 3 && g == 4 {
        cost += 1.0;
    }
    // 9. Four-on-black: 3 and 4 in either order, 3 on white and 4 on black.
    if (f == 3 && g == 4 && !a.black && b.black) || (f == 4 && g == 3 && a.black && !b.black) {
        cost += 1.0;
    }
    // 10. Thumb on black: 2 more for each white neighbour.
    if g == 1 && b.black && !a.black {
        cost += 2.0;
    }
    if f == 1 && a.black && !b.black {
        cost += 2.0;
    }
    // 11. Five on black: 2 for each white neighbour.
    if g == 5 && b.black && !a.black {
        cost += 2.0;
    }
    if f == 5 && a.black && !b.black {
        cost += 2.0;
    }
    if !passing {
        // Within one position the fingers keep their natural places, as in a
        // chord (Handscore's shape rule).
        let natural = f64::from(i32::from(g) - i32::from(f)) * WHITE;
        cost += SHAPE * ((b.x - a.x) - natural).abs() / WHITE;
    }
    if passing {
        let (lower, upper, lower_finger) = if interval > 0.0 { (a, b, f) } else { (b, a, g) };
        cost += PASSING;
        if lower.black == upper.black {
            cost += 1.0;
        } else if !lower.black && lower_finger != 1 && upper.black {
            cost += 3.0;
        }
    }
    cost
}

/// Three single notes in a row, fingers `f`, `g`, `h`: rules 4 and 5 (the
/// count and size of a change of hand position) and 7 (three-four-five).
pub fn triple_cost(f: u8, a: Key, g: u8, b: Key, h: u8, c: Key) -> f64 {
    let mut cost = 0.0;
    // 7. Three-four-five, in any order.
    let mut three = [f, g, h];
    three.sort_unstable();
    if three == [3, 4, 5] {
        cost += 1.0;
    }
    // 4–5. A change of hand position: the first and third notes beyond the
    // comfortable span of their fingers — every span 0 for the same finger.
    let interval = c.s - a.s;
    let (s, i) = if f == h {
        let zero = Span {
            min_prac: 0.0,
            min_comf: 0.0,
            min_rel: 0.0,
            max_rel: 0.0,
            max_comf: 0.0,
            max_prac: 0.0,
        };
        (zero, interval)
    } else if f < h {
        (span(f, h), interval)
    } else {
        (span(h, f), -interval)
    };
    let beyond = if i > s.max_comf {
        i - s.max_comf
    } else if i < s.min_comf {
        s.min_comf - i
    } else if a.pitch == c.pitch && b.pitch != a.pitch {
        // The paper's special case: changing fingers on a note repeated
        // around one other note is a half change of size 0.
        cost += 1.0;
        return cost;
    } else {
        return cost;
    };
    let between = (b.s - a.s) * (c.s - b.s) > 0.0;
    let full = g == 1 && between && (i > s.max_prac || i < s.min_prac);
    cost += if full { 2.0 } else { 1.0 };
    cost + beyond
}

/// Half a point for every white key a finger sits from its natural place in
/// the hand: Handscore's chord-shape rule (see the module notes).
pub const SHAPE: f64 = 0.5;

/// Holding `keys` (low to high, as the hand sees them) with `fingers`
/// (ascending): every pair's first three rules, and the shape of the hand.
/// `None` if a pair is past what the hand can hold.
pub fn chord_cost(keys: &[Key], fingers: &[u8]) -> Option<f64> {
    debug_assert_eq!(keys.len(), fingers.len());
    let mut cost = 0.0;
    for i in 0..keys.len() {
        for j in i + 1..keys.len() {
            let interval = keys[j].s - keys[i].s;
            if !can_hold(fingers[i], fingers[j], interval) {
                return None;
            }
            cost += span_cost(fingers[i], fingers[j], interval);
        }
    }
    if keys.len() > 1 {
        let (base, f0) = (keys[0].x, fingers[0]);
        for (key, &f) in keys.iter().zip(fingers).skip(1) {
            let natural = f64::from(f - f0) * WHITE;
            cost += SHAPE * ((key.x - base) - natural).abs() / WHITE;
        }
    }
    Some(cost)
}

/// Where the thumb sits, in the hand's mirrored frame, with these fingers on
/// these keys: on its key when it plays; else every finger's natural place
/// traced back to it, and the average taken.
pub fn thumb_x(keys: &[Key], fingers: &[u8]) -> f64 {
    if let Some(i) = fingers.iter().position(|&f| f == 1) {
        return keys[i].x;
    }
    let sum: f64 = keys
        .iter()
        .zip(fingers)
        .map(|(key, &f)| key.x - f64::from(f - 1) * WHITE)
        .sum();
    sum / keys.len() as f64
}

/// Moving the hand from one chord (or note) to the next: a point for every
/// semitone the thumb's place moves.
pub const SHIFT: f64 = 1.0;

/// The white key nearest to `x` (the right hand's frame), clamped to the piano.
pub fn white_near(x_at: f64) -> u8 {
    let mut best = PIANO_LOW;
    let mut distance = f64::INFINITY;
    for pitch in crate::model::PIANO_LOW..=crate::model::PIANO_HIGH {
        if is_black(pitch) {
            continue;
        }
        let d = (x(pitch) - x_at).abs();
        if d < distance {
            distance = d;
            best = pitch;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The paper's worked examples (pp. 349–356), number for number.
    #[test]
    fn the_papers_worked_examples_cost_what_it_says() {
        // D4–C5 played 2-5: 2 × 2 by the stretch rule (and 2 × 4 large span).
        assert_eq!(span_cost(2, 5, 10.0), 4.0 + 8.0);
        // E4–G4 played 3-1, passing the thumb: 6 by the small-span rule, and
        // 2 × 1 by the stretch rule (−3 is one under MinComf −2 reflected).
        assert_eq!(span_cost(3, 1, 3.0), 6.0 + 2.0);
        // C4–D4 played 2-5: 3 × 2 small span.
        assert_eq!(span_cost(2, 5, 2.0), 6.0);
        // C4–B4 played 1-3: 4 large span and 2 stretch.
        assert_eq!(span_cost(1, 3, 11.0), 6.0);
        // C4–G4 played 2-4: 6 large span and 4 stretch.
        assert_eq!(span_cost(2, 4, 7.0), 10.0);
        // A falling fifth (−5) played 1-2: 4 stretch and 6 small span (Table 2's 10).
        assert_eq!(span_cost(1, 2, -5.0), 10.0);
    }

    #[test]
    fn the_table_reads_back_by_pair() {
        assert_eq!(span(1, 5).max_prac, 15.0);
        assert_eq!(span(3, 4).max_comf, 2.0);
        assert_eq!(span(2, 5).min_rel, 5.0);
        assert_eq!(span(4, 5).max_prac, 5.0);
    }

    #[test]
    fn keys_sit_where_the_stage_draws_them() {
        assert!((x(72) - x(60) - 12.0).abs() < 1e-9, "an octave is 12");
        assert!(
            (x(64) - x(60) - 2.0 * WHITE).abs() < 1e-9,
            "C–E is two whites"
        );
        assert!((x(65) - x(64) - WHITE).abs() < 1e-9, "E–F is one white");
        assert!(is_black(61) && !is_black(60) && is_black(70));
        assert_eq!(white_near(x(61) - 0.01), 60);
    }

    #[test]
    fn thumb_on_black_and_passing_follow_the_paper() {
        let k = |p| Key::new(p, false);
        // C♯4–E4 played 1-2: 2 for the thumb on black before a white (the
        // base point is the chord's, not the step's), and E sitting 0.6 of a
        // white key past finger 2's natural place.
        let shape = SHAPE * ((x(64) - x(61)) - WHITE).abs() / WHITE;
        let want = span_cost(1, 2, 3.0) + 2.0 + shape;
        assert!((step_cost(1, k(61), 2, k(64)) - want).abs() < 1e-9);
        // A3 (white, finger 2) up to C♯4 (black, thumb), the hardest pass: its
        // small span (5, no stretch in a pass), the pass (PASSING + 3) and the
        // thumb on black after a white (2).
        assert_eq!(step_cost(2, k(57), 1, k(61)), 5.0 + PASSING + 3.0 + 2.0);
        // E4–F4, the thumb under the 3rd, white to white: 4 + PASSING + 1.
        assert_eq!(step_cost(3, k(64), 1, k(65)), 4.0 + PASSING + 1.0);
        // B♭3 (black, 4th finger) to C4 (white, thumb), the easiest pass: no
        // stretch even across the whole tone.
        assert_eq!(step_cost(4, k(58), 1, k(60)), 7.0 + PASSING);
    }

    #[test]
    fn a_key_is_anchored_on_its_tonic_and_its_tetrachord() {
        // C major: the right hand's anchors are C and F, the left hand's C and G.
        assert!(anchor(60, 0, false) && anchor(65, 0, false) && !anchor(67, 0, false));
        assert!(anchor(48, 0, true) && anchor(43, 0, true) && !anchor(41, 0, true));
        // F major's right-hand fourth is B♭, a black key: never an anchor.
        assert!(!anchor(70, 5, false));
    }

    #[test]
    fn a_change_of_position_is_counted_and_sized() {
        let k = |p| Key::new(p, false);
        // C4–E4–G4 played 2-1-2: a full change (2) of 7 semitones.
        assert_eq!(triple_cost(2, k(60), 1, k(64), 2, k(67)), 2.0 + 7.0);
        // C4–F4–C4 played 2-5-1: the half change of size 0.
        assert_eq!(triple_cost(2, k(60), 5, k(65), 1, k(60)), 1.0);
        // 3-4-5 in any order.
        assert_eq!(triple_cost(5, k(67), 3, k(64), 4, k(65)), 1.0);
    }
}
