//! The exercise's own checks (`FORMAT.md`, "Checks") on a matched take: touch, loudness,
//! balance, the top voice, held length, chord spread, the pedal, the loudness shape, and the
//! pulse's accents. Each answers pass or the bar where it went wrong.

use super::timeline::{Expected, Hand};
use super::{Matched, Pedal, Played};
use crate::lessons::day::{Accents, Check, Hands, Level, PedalRule, Shape, Touch, TouchRule};

/// The soft and loud bands of MIDI velocity.
pub const SOFT_MAX: f32 = 64.0;
pub const LOUD_MIN: f32 = 90.0;
/// A legato overlap may be at most this many ms; a gap at most this.
pub const LEGATO_OVERLAP: f64 = 50.0;
pub const LEGATO_GAP: f64 = 30.0;

/// One failed check: what, and the first bar it shows in.
#[derive(Clone, Debug, PartialEq)]
pub enum Miss {
    Notes {
        share: f32,
        need: f32,
    },
    Stops(u16),
    Touch {
        hand: Hand,
        want: Touch,
        bar: u16,
    },
    Level {
        want: Level,
        mean: f32,
    },
    Balance {
        want: i8,
        got: f32,
    },
    Top {
        bar: u16,
    },
    Held {
        bar: u16,
    },
    Spread {
        bar: u16,
        ms: f64,
    },
    Pedal {
        want: PedalRule,
        bar: u16,
    },
    Shape {
        want: Shape,
    },
    Accents {
        bar: u16,
    },
    /// A written accent not played out, or a ghost note not kept soft (FR-143).
    Weight {
        bar: u16,
        ghost: bool,
    },
}

/// Whether `e` is a note the check listens to (its `hand`, or both).
fn wanted(check: &Check, e: &Expected) -> bool {
    match check.hand {
        Some(Hands::Right) => e.hand == Hand::Right,
        Some(Hands::Left) => e.hand == Hand::Left,
        _ => true,
    }
}

/// The share of the checked hand's notes played (both hands' when the check names none).
pub fn notes_share(check: &Check, expected: &[Expected], m: &Matched) -> f32 {
    let (mut all, mut right) = (0, 0);
    for (e, o) in expected.iter().zip(&m.outcomes) {
        if wanted(check, e) {
            all += 1;
            if o.played().is_some() {
                right += 1;
            }
        }
    }
    if all == 0 {
        1.0
    } else {
        right as f32 / all as f32
    }
}

/// Every miss of a take; none means the take is correct.
// ⚠ `chords` groups the notes struck together, so no chord is empty.
#[allow(clippy::expect_used)]
pub fn run(
    check: &Check,
    expected: &[Expected],
    played: &[Played],
    pedal: &[Pedal],
    m: &Matched,
    beat_ms: f64,
) -> Vec<Miss> {
    let mut out = Vec::new();
    let wanted = |e: &Expected| wanted(check, e);
    let need = check.notes.unwrap_or(0.9);
    let share = notes_share(check, expected, m);
    if share < need {
        out.push(Miss::Notes { share, need });
    }
    if m.stops > 0 {
        out.push(Miss::Stops(m.stops));
    }
    let pairs: Vec<(&Expected, &Played)> = expected
        .iter()
        .zip(&m.outcomes)
        .filter_map(|(e, o)| o.played().map(|i| (e, &played[i])))
        .filter(|(e, _)| wanted(e))
        .collect();

    if let Some(rule) = check.touch {
        for hand in [Hand::Right, Hand::Left] {
            let want = match rule {
                TouchRule::Both(t) => Some(t),
                TouchRule::Each(each) => {
                    if hand == Hand::Right {
                        each.right
                    } else {
                        each.left
                    }
                }
            };
            if let Some(want) = want {
                if let Some(bar) = touch(&pairs, hand, want, beat_ms) {
                    out.push(Miss::Touch { hand, want, bar });
                }
            }
        }
    }
    let mean = |h: Option<Hand>| -> Option<f32> {
        let v: Vec<f32> = pairs
            .iter()
            .filter(|(e, _)| h.is_none_or(|h| e.hand == h))
            .map(|(_, p)| f32::from(p.velocity))
            .collect();
        (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32)
    };
    if let (Some(level), Some(avg)) = (check.soft_loud, mean(None)) {
        let ok = match level {
            Level::Soft => avg <= SOFT_MAX,
            Level::Loud => avg >= LOUD_MIN,
        };
        if !ok {
            out.push(Miss::Level {
                want: level,
                mean: avg,
            });
        }
    }
    if let (Some(want), Some(r), Some(l)) = (
        check.balance,
        mean(Some(Hand::Right)),
        mean(Some(Hand::Left)),
    ) {
        let got = r - l;
        let ok = if want >= 0 {
            got >= f32::from(want)
        } else {
            -got >= f32::from(-want)
        };
        if !ok {
            out.push(Miss::Balance { want, got });
        }
    }
    if let Some(margin) = check.top {
        // Inside each right-hand chord, the highest note this much louder than the rest.
        for chord in chords(&pairs, Hand::Right) {
            let top = chord
                .iter()
                .max_by_key(|(e, _)| e.pitch)
                .expect("a chord has notes");
            if chord
                .iter()
                .filter(|c| c.0.pitch != top.0.pitch)
                .any(|(_, p)| i32::from(top.1.velocity) - i32::from(p.velocity) < i32::from(margin))
            {
                out.push(Miss::Top { bar: top.0.bar });
                break;
            }
        }
    }
    if let Some(share) = check.held {
        if let Some((e, _)) = pairs.iter().find(|(e, p)| {
            p.off
                .is_some_and(|off| off - p.on < e.len * f64::from(share))
        }) {
            out.push(Miss::Held { bar: e.bar });
        }
    }
    if let Some(limit) = check.spread {
        for hand in [Hand::Right, Hand::Left] {
            for chord in chords(&pairs, hand) {
                let ons: Vec<f64> = chord.iter().map(|(_, p)| p.on).collect();
                let spread = ons.iter().copied().fold(f64::MIN, f64::max)
                    - ons.iter().copied().fold(f64::MAX, f64::min);
                if spread > f64::from(limit) {
                    out.push(Miss::Spread {
                        bar: chord[0].0.bar,
                        ms: spread,
                    });
                    break;
                }
            }
        }
    }
    if let Some(rule) = check.pedal {
        if let Some(bar) = pedalling(rule, expected, pedal) {
            out.push(Miss::Pedal { want: rule, bar });
        }
    }
    // ⛔ A take whose hits all carry one velocity says nothing of loudness: not judged on it.
    if let Some(shape) = check.dynamics.filter(|_| !one_velocity(&pairs)) {
        let v: Vec<f32> = pairs
            .iter()
            .filter(|(e, _)| e.hand == Hand::Right)
            .map(|(_, p)| f32::from(p.velocity))
            .collect();
        if !shaped(shape, &v) {
            out.push(Miss::Shape { want: shape });
        }
    }
    if check.accents == Some(Accents::One) {
        if let Some(bar) = accents_on_one(&pairs) {
            out.push(Miss::Accents { bar });
        }
    }
    if check.accents == Some(Accents::Written) {
        if let Some((bar, ghost)) = weights(&pairs) {
            out.push(Miss::Weight { bar, ghost });
        }
    }
    out
}

/// Whether every played note carries one velocity (or none was played): the mouse, the
/// computer's keys, a controller without velocity.
fn one_velocity(pairs: &[(&Expected, &Played)]) -> bool {
    pairs.windows(2).all(|w| w[0].1.velocity == w[1].1.velocity)
}

/// How much louder an accent, and how much softer a ghost note, than the plain notes' mean.
const ACCENT_OVER: f32 = 12.0;
const GHOST_UNDER: f32 = 20.0;

/// The first written accent not clearly louder than the plain notes, or ghost note not clearly
/// softer: its bar, and whether it was a ghost (FR-143). ⛔ A take whose hits all carry one
/// velocity — the mouse, the computer's keys, a controller without velocity — says nothing of
/// loudness: its weights are not judged.
fn weights(pairs: &[(&Expected, &Played)]) -> Option<(u16, bool)> {
    if one_velocity(pairs) {
        return None;
    }
    let plain: Vec<f32> = pairs
        .iter()
        .filter(|(e, _)| !e.accent && !e.ghost)
        .map(|(_, p)| f32::from(p.velocity))
        .collect();
    if plain.is_empty() {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let mean = plain.iter().sum::<f32>() / plain.len() as f32;
    pairs.iter().find_map(|(e, p)| {
        let v = f32::from(p.velocity);
        if e.accent && v < mean + ACCENT_OVER {
            Some((e.bar, false))
        } else if e.ghost && v > mean - GHOST_UNDER {
            Some((e.bar, true))
        } else {
            None
        }
    })
}

/// The notes of each chord (same written note) of one hand.
fn chords<'a>(
    pairs: &[(&'a Expected, &'a Played)],
    hand: Hand,
) -> Vec<Vec<(&'a Expected, &'a Played)>> {
    let mut out: Vec<Vec<(&Expected, &Played)>> = Vec::new();
    for &(e, p) in pairs.iter().filter(|(e, _)| e.hand == hand) {
        match out.last_mut() {
            Some(c) if c[0].0.written == e.written && (c[0].0.on - e.on).abs() < 1.0 => {
                c.push((e, p))
            }
            _ => out.push(vec![(e, p)]),
        }
    }
    out.retain(|c| c.len() > 1);
    out
}

/// The first bar whose touch is not the one asked for.
fn touch(pairs: &[(&Expected, &Played)], hand: Hand, want: Touch, beat_ms: f64) -> Option<u16> {
    let line: Vec<&(&Expected, &Played)> = pairs.iter().filter(|(e, _)| e.hand == hand).collect();
    match want {
        Touch::Staccato => line
            .iter()
            .find(|(_, p)| p.off.is_some_and(|off| off - p.on > beat_ms * 0.5))
            .map(|(e, _)| e.bar),
        Touch::Legato => line.windows(2).find_map(|w| {
            let (a, b) = (w[0], w[1]);
            // Only notes written one after the other (not repeats of a chord's members).
            if (b.0.on - (a.0.on + a.0.len)).abs() > 1.0 {
                return None;
            }
            let off = a.1.off?;
            let gap = b.1.on - off;
            (gap > LEGATO_GAP || -gap > LEGATO_OVERLAP).then_some(b.0.bar)
        }),
    }
}

/// Whether the pedal follows the rule at each chord change: `DownUp` — down with the chord
/// and up before the next; `Legato` — up and down again just after each new chord.
fn pedalling(rule: PedalRule, expected: &[Expected], pedal: &[Pedal]) -> Option<u16> {
    // The changes: the onsets of the left hand's chords (or every onset without a left hand).
    let mut changes: Vec<(f64, u16)> = expected
        .iter()
        .filter(|e| e.hand == Hand::Left)
        .map(|e| (e.on, e.bar))
        .collect();
    if changes.is_empty() {
        changes = expected.iter().map(|e| (e.on, e.bar)).collect();
    }
    changes.dedup_by(|a, b| (a.0 - b.0).abs() < 1.0);
    for w in changes.windows(2) {
        let (start, end) = (w[0].0, w[1].0);
        let ups = pedal
            .iter()
            .filter(|p| !p.down && p.at > start && p.at < end + 250.0)
            .count();
        let downs = pedal
            .iter()
            .filter(|p| p.down && p.at >= start - 150.0 && p.at < end + 400.0)
            .count();
        let ok = match rule {
            PedalRule::DownUp => downs >= 1 && ups >= 1,
            // The change lands just after the new chord: an up then a down within 400 ms of it.
            PedalRule::Legato => pedal.windows(2).any(|p| {
                !p[0].down && p[1].down && p[0].at >= end - 20.0 && p[1].at <= end + 400.0
            }),
        };
        if !ok {
            return Some(w[1].1);
        }
    }
    None
}

/// A loudness shape over a line's velocities.
fn shaped(shape: Shape, v: &[f32]) -> bool {
    if v.len() < 4 {
        return true;
    }
    let third = v.len() / 3;
    let avg = |s: &[f32]| s.iter().sum::<f32>() / s.len().max(1) as f32;
    let (a, b, c) = (
        avg(&v[..third]),
        avg(&v[third..v.len() - third]),
        avg(&v[v.len() - third..]),
    );
    let half = v.len() / 2;
    match shape {
        Shape::Crescendo => c - a >= 8.0,
        Shape::Diminuendo => a - c >= 8.0,
        Shape::Swell => b - a >= 5.0 && b - c >= 5.0,
        Shape::Echo => avg(&v[..half]) - avg(&v[half..]) >= 12.0,
    }
}

/// The first bar whose beat one is not the strongest.
fn accents_on_one(pairs: &[(&Expected, &Played)]) -> Option<u16> {
    let mut bars: std::collections::BTreeMap<u16, (Vec<u8>, Vec<u8>)> =
        std::collections::BTreeMap::new();
    for (e, p) in pairs {
        let entry = bars.entry(e.bar).or_default();
        if (e.beat - 1.0).abs() < 0.01 {
            entry.0.push(p.velocity);
        } else {
            entry.1.push(p.velocity);
        }
    }
    bars.into_iter().find_map(|(bar, (one, rest))| {
        let (Some(&o), Some(&r)) = (one.iter().max(), rest.iter().max()) else {
            return None;
        };
        (o < r.saturating_add(6)).then_some(bar)
    })
}
