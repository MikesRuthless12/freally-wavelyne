//! An exercise made into notes on the bar grid: written lines read, classics cut to their
//! bars, and the generated sources (five-finger patterns, scales, arpeggios, chord patterns,
//! drills, rhythms and sight-reading) built by rule.

use super::day::{
    ArpChord, ArpeggioSource, ChordsSource, Drill, Exercise, FivePattern, Hand, Hands, KitSource,
    Len, Mode, PadsSource, Pattern, ReadSource, ScaleSource, Span,
};
use super::notes::{self, LineError, Slur, Written};
use super::{ear, reading, theory};
use crate::drummap::{note_of, KitPiece};
use crate::hands::costs::is_black;
use crate::model::{bar_ticks, beat_ticks, PadFingers, PartKind, PIANO_HIGH, PIANO_LOW, PPQ};
use crate::sticking::kit::{is_foot_note, KitOptions};

/// An exercise ready to play, show and check.
#[derive(Clone, Debug, Default)]
pub struct Score {
    pub tempo: u16,
    pub meter: (u8, u8),
    /// The upbeat, in ticks (0 without one).
    pub pickup: u32,
    pub right: Vec<Written>,
    pub left: Vec<Written>,
    /// Chord symbols printed above the staff: (tick, symbol).
    pub symbols: Vec<(u32, String)>,
    /// Only the right line and the symbols are printed (a lead sheet).
    pub lead: bool,
    /// A drill's targets in order: a pitch class (`exact == false`) or a key.
    pub targets: Vec<Target>,
    /// Dynamics printed for reading (`marks = true`): (tick, "p" | "mf" | "f").
    pub dynamics: Vec<(u32, &'static str)>,
    /// What the stage plays when it differs from what the learner answers (an ear drill's
    /// question): its notes, in the right hand's place.
    pub heard: Option<Vec<Written>>,
    /// An ear drill's questions, each its span of ticks `[from, to)`: asked one at a time.
    pub questions: Vec<(u32, u32)>,
    /// The key its sheet is written in: the root's pitch class, and whether it is minor.
    pub key: (u8, bool),
    /// The total length in ticks.
    pub length: u32,
    /// A drum pattern (FR-143, FR-155): `right` holds its hits, the Drums part's notes, and
    /// this says who plays them.
    pub drummer: Option<Drummer>,
    /// A guitar's exercise (TAB or a shape, TASK-265): beside each of `right`'s notes, where
    /// it is played and how.
    pub tab: Option<super::tab::TabScore>,
}

/// Who plays a drum pattern, and how.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drummer {
    /// The pads, with these fingers (FR-139, FR-143).
    Pads(PadFingers),
    /// The drum kit's hands and feet (FR-149, FR-155): what the hands hold and whether they
    /// are uncrossed, as the Day says (the learner's left-handedness is the project's).
    Kit(KitOptions),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub pitch: u8,
    pub exact: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RealizeError {
    Line {
        hand: &'static str,
        error: LineError,
    },
    Key(String),
    Numeral(String),
    Classic(String),
    Bars {
        classic: String,
        from: u16,
        to: u16,
        has: u16,
    },
    Pitch(String),
    Length(String),
    Level(u8),
    /// A drum pattern's line: a step that is not `x X g .`, lines of different lengths, or not
    /// whole bars; or a sticking that does not name each hit.
    Pads(String),
    /// A guitar's TAB or shape.
    Tab(super::tab::TabError),
    Source,
}

fn len_ticks(len: Len) -> u32 {
    match len {
        Len::Whole => PPQ * 4,
        Len::Half => PPQ * 2,
        Len::Quarter => PPQ,
        Len::Eighth => PPQ / 2,
        Len::Sixteenth => PPQ / 4,
    }
}

/// Every note moved by `semitones`, kept on the piano.
fn transpose(score: &mut Score, semitones: i16) {
    for n in score.right.iter_mut().chain(score.left.iter_mut()) {
        for p in &mut n.pitches {
            *p = (i16::from(*p) + semitones).clamp(i16::from(PIANO_LOW), i16::from(PIANO_HIGH))
                as u8;
        }
    }
}

/// Make the notes. `day` and the exercise id seed the generated sources that have no seed of
/// their own (a drill), so a Day is the same each time it is opened.
pub fn realize(ex: &Exercise, day: u16) -> Result<Score, RealizeError> {
    let meter = ex.meter;
    let beat = beat_ticks(meter);
    let mut score = Score {
        tempo: ex.tempo,
        meter,
        pickup: ex.pickup * beat,
        lead: ex.lead,
        ..Score::default()
    };
    // A sight line's reading position, its level's (the key it is written in).
    let mut position = None;
    if let Some(classic) = &ex.classic {
        classic_bars(
            &mut score,
            classic,
            ex.bars.unwrap_or((1, 1)),
            ex.hands.unwrap_or(Hands::Both),
            ex.shift,
        )?;
    } else if let Some(five) = &ex.five {
        let root =
            theory::pitch_class(&five.key).ok_or_else(|| RealizeError::Key(five.key.clone()))?;
        let line = five_line(root, five.mode, five.hand, five.pattern, meter);
        put(&mut score, five.hand, line);
    } else if let Some(scale) = &ex.scale {
        scale_lines(&mut score, scale, meter)?;
    } else if let Some(arp) = &ex.arpeggio {
        arpeggio_lines(&mut score, arp, meter)?;
    } else if let Some(drill) = &ex.drill {
        score.targets = drill_targets(drill, seed(day, &ex.id))?;
        drill_lines(&mut score, drill, meter)?;
    } else if let Some(rhythm) = &ex.rhythm {
        score.right = rhythm_line(&rhythm.key, &rhythm.pattern, meter)?;
        if let Some(left) = &rhythm.left {
            score.left = rhythm_line(&rhythm.left_key, left, meter)?;
        }
    } else if let Some(read) = &ex.read {
        read_lines(&mut score, read, meter)?;
    } else if let Some(sight) = &ex.sight {
        let n = sight.level.unwrap_or_else(|| reading::level_of_day(day));
        let level = reading::level_of(n).ok_or(RealizeError::Level(n))?;
        score.meter = level.meter;
        read_lines(&mut score, &level.source(sight.seed), level.meter)?;
        transpose(&mut score, 12 * i16::from(level.octave));
        position = Some(level.position);
    } else if let Some(drill) = &ex.ear {
        ear::realize(&mut score, drill, meter)?;
    } else if let Some(pads) = &ex.pads {
        let (hits, length) = pads_line(pads, meter)?;
        score.right = hits;
        score.length = length;
        score.drummer = Some(Drummer::Pads(ex.fingers.unwrap_or_default()));
    } else if let Some(kit) = &ex.kit {
        let (hits, length) = kit_line(kit, meter)?;
        score.right = hits;
        score.length = length;
        score.drummer = Some(Drummer::Kit(KitOptions {
            implement: Some(kit.implement),
            open_handed: kit.open_handed,
            ..KitOptions::default()
        }));
    } else if let Some((line, bass)) = ex
        .tab
        .as_ref()
        .map(|l| (l, false))
        .or(ex.bass.as_ref().map(|l| (l, true)))
    {
        // A guitar's TAB, or a bass line on the bass's four strings (TASK-266).
        let tuning: &[u8] = if bass {
            &super::tab::BASS
        } else {
            &crate::arrange::shapes::STANDARD
        };
        let (written, notes) =
            super::tab::read_on(line, meter, ex.pickup, tuning).map_err(RealizeError::Tab)?;
        let part = if bass {
            PartKind::Bass
        } else if written.iter().any(|w| w.pitches.len() > 1) {
            PartKind::Chords
        } else {
            PartKind::Melody
        };
        score.length = written.iter().map(|w| w.start + w.len).max().unwrap_or(0);
        score.right = written;
        score.tab = Some(super::tab::TabScore {
            notes,
            picking: ex.picking,
            part,
        });
    } else if let Some(source) = &ex.shape {
        let (written, mut tab) = super::tab::shape(source, meter).map_err(RealizeError::Tab)?;
        score.length = u32::from(source.bars.max(1)) * crate::model::bar_ticks(meter);
        score.symbols = (0..source.bars.max(1))
            .map(|b| {
                (
                    u32::from(b) * crate::model::bar_ticks(meter),
                    source.chord.clone(),
                )
            })
            .collect();
        score.right = written;
        tab.picking = ex.picking.or(tab.picking);
        score.tab = Some(tab);
    } else if ex.right.is_none() && ex.left.is_none() && ex.chords.is_none() {
        return Err(RealizeError::Source);
    }
    if let Some(right) = &ex.right {
        score.right = notes::read(right, meter, ex.pickup).map_err(|error| RealizeError::Line {
            hand: "right",
            error,
        })?;
    }
    if let Some(left) = &ex.left {
        score.left = notes::read(left, meter, ex.pickup).map_err(|error| RealizeError::Line {
            hand: "left",
            error,
        })?;
    }
    if let Some(chords) = &ex.chords {
        let chords = &theory::with_numerals(chords).map_err(RealizeError::Numeral)?;
        let bars = if score.right.is_empty() {
            chords.progression.split_whitespace().count() as u32
        } else {
            u32::from(score.right.last().map_or(1, |n| n.bar))
        };
        chord_lines(&mut score, chords, meter, bars)?;
    }
    if ex.classic.is_none() {
        transpose(&mut score, i16::from(ex.shift));
    }
    // A drum pattern is its grid's whole bars, rests at its end and all.
    score.length = score
        .right
        .iter()
        .chain(score.left.iter())
        .map(|n| n.start + n.len)
        .max()
        .unwrap_or(0)
        .max(score.length);
    score.key = key_of(ex, &score, position)?;
    Ok(score)
}

/// A drum grid's hits — each `(start, note, mark)` — the step's length and the grid's length,
/// in ticks.
type Grid = (Vec<(u32, u8, char)>, u32, u32);

/// A drum grid's hits (FR-143, FR-155) in time order and, at one moment, from the lowest
/// note — each `(start, note, mark)` — the step's length and the grid's length in ticks.
fn grid_hits(lines: Vec<(u8, &str)>, steps: u8, meter: (u8, u8)) -> Result<Grid, RealizeError> {
    let bar = bar_ticks(meter);
    let steps = u32::from(steps);
    if steps == 0 || !bar.is_multiple_of(steps) {
        return Err(RealizeError::Pads(format!(
            "{steps} steps do not divide a bar"
        )));
    }
    let step = bar / steps;
    if lines.is_empty() {
        return Err(RealizeError::Source);
    }
    let mut hits: Vec<(u32, u8, char)> = Vec::new();
    let mut length = None;
    for (note, line) in lines {
        let cells: Vec<char> = line
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '|')
            .collect();
        if cells.is_empty() || !cells.len().is_multiple_of(steps as usize) {
            return Err(RealizeError::Pads(format!("`{line}` is not whole bars")));
        }
        if *length.get_or_insert(cells.len()) != cells.len() {
            return Err(RealizeError::Pads(format!(
                "`{line}` is not as long as the others"
            )));
        }
        for (i, c) in cells.into_iter().enumerate() {
            match c {
                '.' => {}
                'x' | 'X' | 'g' => hits.push((u32::try_from(i).unwrap_or(0) * step, note, c)),
                other => return Err(RealizeError::Pads(format!("`{other}` in `{line}`"))),
            }
        }
    }
    hits.sort_unstable_by_key(|&(at, note, _)| (at, note));
    let cells = u32::try_from(length.unwrap_or(0)).unwrap_or(0);
    Ok((hits, step, cells * step))
}

/// A sticking's tokens (`RLRR LRLL` is eight).
fn tokens(sticking: Option<&str>) -> Vec<&str> {
    sticking
        .map(|s| s.split_whitespace().flat_map(split_sticking).collect())
        .unwrap_or_default()
}

/// A hit as written: a step long, its accent or ghost, its hand and finger.
fn hit_written(
    (start, note, c): (u32, u8, char),
    step: u32,
    meter: (u8, u8),
    (hand, finger): (Option<crate::model::Hand>, Option<u8>),
) -> Written {
    Written {
        start,
        len: step,
        pitches: vec![note],
        fingers: finger.map(|f| vec![f]),
        tied: false,
        accent: c == 'X',
        ghost: c == 'g',
        slur: Slur::None,
        bar: u16::try_from(start / bar_ticks(meter) + 1).unwrap_or(u16::MAX),
        hand,
    }
}

/// A drum pattern's hits (FR-143), in time order and, at one moment, from the lowest note:
/// each a step long, its accent or ghost, and its sticking's hand and finger — and the grid's
/// length in ticks.
fn pads_line(p: &PadsSource, meter: (u8, u8)) -> Result<(Vec<Written>, u32), RealizeError> {
    let (hits, step, length) = grid_hits(p.lines(), p.steps, meter)?;
    let sticking = tokens(p.sticking.as_deref());
    if !sticking.is_empty() && sticking.len() != hits.len() {
        return Err(RealizeError::Pads(format!(
            "{} sticking for {} hits",
            sticking.len(),
            hits.len()
        )));
    }
    let hits =
        hits.iter()
            .enumerate()
            .map(|(i, &hit)| {
                let limb = match sticking.get(i) {
                    Some(token) => stick(token)
                        .ok_or_else(|| RealizeError::Pads(format!("sticking `{token}`")))?,
                    None => (None, None),
                };
                Ok(hit_written(hit, step, meter, limb))
            })
            .collect::<Result<Vec<_>, _>>()?;
    Ok((hits, length))
}

/// A drum pattern on the kit (FR-155): as [`pads_line`], the sticking's tokens given to the
/// hand hits in turn and the feet's to the kick hits (the left foot on a double pedal). A
/// token's finger is not a kit's: refused.
fn kit_line(k: &KitSource, meter: (u8, u8)) -> Result<(Vec<Written>, u32), RealizeError> {
    let (hits, step, length) = grid_hits(k.lines(), k.steps, meter)?;
    let hands = tokens(k.sticking.as_deref());
    let feet = tokens(k.feet.as_deref());
    let kick = note_of(KitPiece::Kick);
    let kicks = hits.iter().filter(|h| h.1 == kick).count();
    let hand_hits = hits.iter().filter(|h| !is_foot_note(h.1)).count();
    if !hands.is_empty() && hands.len() != hand_hits {
        return Err(RealizeError::Pads(format!(
            "{} sticking for {hand_hits} hand hits",
            hands.len()
        )));
    }
    if !feet.is_empty() && feet.len() != kicks {
        return Err(RealizeError::Pads(format!(
            "{} feet for {kicks} kicks",
            feet.len()
        )));
    }
    let (mut hand_at, mut foot_at) = (0, 0);
    let limb = |token: Option<&&str>| -> Result<_, RealizeError> {
        match token {
            Some(token) => match stick(token) {
                Some((hand, None)) => Ok((hand, None)),
                _ => Err(RealizeError::Pads(format!("sticking `{token}`"))),
            },
            None => Ok((None, None)),
        }
    };
    let hits = hits
        .iter()
        .map(|&hit| {
            let given = if hit.1 == kick {
                foot_at += 1;
                limb(feet.get(foot_at - 1))?
            } else if is_foot_note(hit.1) {
                (None, None)
            } else {
                hand_at += 1;
                limb(hands.get(hand_at - 1))?
            };
            Ok(hit_written(hit, step, meter, given))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((hits, length))
}

/// A sticking word split into its tokens: `RLRR` is four, `R2L2` two.
fn split_sticking(word: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, c) in word.char_indices().skip(1) {
        if !c.is_ascii_digit() {
            out.push(&word[start..i]);
            start = i;
        }
    }
    out.push(&word[start..]);
    out
}

/// A sticking token: `R`, `L`, a finger after it (`R2`), or `-` for the planner's choice.
fn stick(token: &str) -> Option<(Option<crate::model::Hand>, Option<u8>)> {
    let mut chars = token.chars();
    let hand = match chars.next()? {
        'R' => crate::model::Hand::Right,
        'L' => crate::model::Hand::Left,
        '-' if token.len() == 1 => return Some((None, None)),
        _ => return None,
    };
    let rest = chars.as_str();
    let finger = if rest.is_empty() {
        None
    } else {
        Some(rest.parse::<u8>().ok().filter(|f| (1..=5).contains(f))?)
    };
    Some((Some(hand), finger))
}

/// A key written `"F"`, `"F#"`, `"Bb"`, `"Dm"`: its root and whether it is minor.
pub(super) fn key_named(name: &str) -> Option<(u8, bool)> {
    let minor = name.ends_with('m');
    Some((theory::pitch_class(name.trim_end_matches('m'))?, minor))
}

fn minor_mode(mode: Mode) -> bool {
    !matches!(mode, Mode::Major | Mode::MajorPentatonic | Mode::Chromatic)
}

/// The key the exercise's sheet is written in (its key signature): the `key` it names, else
/// its source's — a scale's, a position's (a sight line's is its level's, `position`), a chord
/// pattern's, a classic's, a drill's — else, for written lines, the major key with the fewest
/// sharps or flats whose scale holds the most of their notes.
fn key_of(
    ex: &Exercise,
    score: &Score,
    position: Option<&str>,
) -> Result<(u8, bool), RealizeError> {
    if let Some(k) = &ex.key {
        return key_named(k).ok_or_else(|| RealizeError::Key(k.clone()));
    }
    let named = |key: &str, mode: Mode| theory::pitch_class(key).map(|r| (r, minor_mode(mode)));
    let source = if let Some(c) = &ex.classic {
        crate::classics::by_id(c).map(|c| (c.key_root, c.minor()))
    } else if let Some(f) = &ex.five {
        named(&f.key, f.mode)
    } else if let Some(s) = &ex.scale {
        named(&s.key, s.mode)
    } else if let Some(a) = &ex.arpeggio {
        named(&a.key, a.mode)
    } else if let Some(c) = &ex.chords {
        named(&c.key, c.mode.unwrap_or(Mode::Major))
    } else if let Some(r) = &ex.read {
        key_named(&r.position)
    } else if ex.sight.is_some() {
        position.and_then(key_named)
    } else if let Some(e) = &ex.ear {
        key_named(&e.key)
    } else {
        None
    };
    // A source's key moves with its notes (`shift`).
    if let Some((root, minor)) = source {
        return Ok((
            (i16::from(root) + i16::from(ex.shift)).rem_euclid(12) as u8,
            minor,
        ));
    }
    // Written lines: the fewest accidentals that hold the most notes (C before a tie).
    let pcs: Vec<u8> = score
        .right
        .iter()
        .chain(&score.left)
        .flat_map(|n| n.pitches.iter().map(|p| p % 12))
        .collect();
    const BY_ACCIDENTALS: [u8; 9] = [0, 7, 5, 2, 10, 9, 3, 4, 8];
    let major = theory::steps(Mode::Major);
    let fit = |root: u8| {
        pcs.iter()
            .filter(|&&pc| major[..7].contains(&((pc + 12 - root) % 12)))
            .count()
    };
    let best = BY_ACCIDENTALS
        .iter()
        .copied()
        .max_by_key(|&r| {
            (
                fit(r),
                std::cmp::Reverse(BY_ACCIDENTALS.iter().position(|&x| x == r)),
            )
        })
        .unwrap_or(0);
    Ok((best, false))
}

fn put(score: &mut Score, hand: Hands, line: Vec<Written>) {
    match hand {
        Hands::Left => score.left = line,
        _ => score.right = line,
    }
}

fn note(start: u32, len: u32, pitch: u8, finger: u8, bar: u16) -> Written {
    Written {
        start,
        len,
        pitches: vec![pitch],
        fingers: Some(vec![finger]),
        tied: false,
        accent: false,
        slur: Slur::None,
        ghost: false,
        bar,
        hand: None,
    }
}

/// Lay pitches out in `each` ticks, the last stretched to finish its bar.
fn lay(pitches: &[(u8, u8)], each: u32, meter: (u8, u8)) -> Vec<Written> {
    let bar = bar_ticks(meter);
    let mut out = Vec::with_capacity(pitches.len());
    for (i, &(p, f)) in pitches.iter().enumerate() {
        let start = i as u32 * each;
        out.push(note(start, each, p, f, (start / bar + 1) as u16));
    }
    if let Some(last) = out.last_mut() {
        let end = last.start + last.len;
        let full = end.div_ceil(bar) * bar;
        // At least a quarter more, so the last note is felt as an ending.
        last.len = if full - last.start >= PPQ {
            full - last.start
        } else {
            full + bar - last.start
        };
    }
    out
}

fn five_line(
    root: u8,
    mode: Mode,
    hand: Hands,
    pattern: FivePattern,
    meter: (u8, u8),
) -> Vec<Written> {
    let home = theory::home(root, hand);
    let steps = theory::five(mode);
    let finger = |i: usize| {
        if hand == Hands::Left {
            5 - i as u8
        } else {
            i as u8 + 1
        }
    };
    let order: Vec<usize> = match pattern {
        FivePattern::UpDown => vec![0, 1, 2, 3, 4, 3, 2, 1, 0],
        FivePattern::Up => vec![0, 1, 2, 3, 4],
        FivePattern::Down => vec![4, 3, 2, 1, 0],
        FivePattern::Thirds => vec![0, 2, 1, 3, 2, 4, 3, 1, 0],
        FivePattern::Each => (0..5).flat_map(|i| [i; 4]).collect(),
    };
    // The left hand's little finger is on the root, its thumb on the fifth (`finger`).
    let pitches: Vec<(u8, u8)> = order
        .into_iter()
        .map(|i| (home + steps[i], finger(i)))
        .collect();
    lay(&pitches, PPQ, meter)
}

fn scale_pitches(root_pitch: u8, mode: Mode, octaves: u8, fingers: &[u8]) -> Vec<(u8, u8)> {
    let up_steps = theory::steps(mode);
    let per = up_steps.len() - 1;
    let mut up = Vec::new();
    for o in 0..octaves {
        for s in &up_steps[..per] {
            up.push(root_pitch + 12 * o + s);
        }
    }
    up.push(root_pitch + 12 * octaves);
    let mut down = Vec::new();
    let desc = theory::descending(mode);
    for o in (0..octaves).rev() {
        for s in &desc[1..] {
            down.push(root_pitch + 12 * o + s);
        }
    }
    let n = up.len();
    let mut out: Vec<(u8, u8)> = up.iter().zip(fingers).map(|(&p, &f)| (p, f)).collect();
    // Coming down: the same fingers in reverse, by position in the scale.
    for (i, p) in down.iter().enumerate() {
        out.push((*p, fingers[n - 2 - i]));
    }
    out
}

fn scale_lines(score: &mut Score, s: &ScaleSource, meter: (u8, u8)) -> Result<(), RealizeError> {
    let root = theory::pitch_class(&s.key).ok_or_else(|| RealizeError::Key(s.key.clone()))?;
    let each = len_ticks(s.length);
    let start = |hand| {
        if s.octaves > 1 {
            theory::home_two_octaves(root, hand)
        } else {
            theory::home(root, hand).max(if hand == Hands::Left { 45 } else { 0 })
        }
    };
    let line = |hand: Hands, from: u8| {
        let fingers = theory::scale_fingers(root, s.mode, hand, s.octaves);
        lay(
            &scale_pitches(from, s.mode, s.octaves, &fingers),
            each,
            meter,
        )
    };
    if let (Hands::Both, Some(apart)) = (s.hand, s.apart) {
        return apart_lines(score, s, root, apart, each, meter);
    }
    match (s.hand, s.contrary) {
        (Hands::Both, true) => {
            // Both hands from the same root (the right hand's), moving apart and back.
            let from = theory::home(root, Hands::Right);
            score.right = line(Hands::Right, from);
            let fingers = theory::scale_fingers(root, s.mode, Hands::Right, s.octaves);
            let mirror: Vec<(u8, u8)> = scale_pitches(from, s.mode, s.octaves, &fingers)
                .into_iter()
                .map(|(p, f)| (2 * from - p, f))
                .collect();
            score.left = lay(&mirror, each, meter);
        }
        (Hands::Both, false) => {
            score.right = line(Hands::Right, start(Hands::Right));
            score.left = line(Hands::Left, start(Hands::Right) - 12);
        }
        (hand, _) => put(score, hand, line(hand, start(hand))),
    }
    Ok(())
}

/// Hands together a third (a tenth) or a sixth apart: each hand plays the key's scale from its
/// own degree — a tenth: the left from the root, the right from the third an octave and a third
/// above; a sixth: the left from the third, the right from the root above it — each finger the
/// one that hand gives that note in the key's own fingering.
fn apart_lines(
    score: &mut Score,
    s: &ScaleSource,
    root: u8,
    apart: u8,
    each: u32,
    meter: (u8, u8),
) -> Result<(), RealizeError> {
    let steps = theory::steps(s.mode);
    if steps.len() != 8 || !matches!(apart, 3 | 6) {
        return Err(RealizeError::Source);
    }
    let left_root = theory::home_two_octaves(root, Hands::Left);
    let (left_from, right_from) = if apart == 3 { (0, 2 + 7) } else { (2, 7) };
    let per = 7 * i32::from(s.octaves.max(1));
    let line = |hand: Hands, from: i32| -> Vec<(u8, u8)> {
        // Each degree fingered as the scale's own standard fingering fingers it over the
        // octaves the line spans: a root crossed on the way takes the thumb (the right hand's
        // 1, the left hand's 1), the top one the scale's last finger.
        let octaves = u8::try_from((from + per) / 7 + 1).unwrap_or(u8::MAX);
        let fingers = theory::scale_fingers(root, s.mode, hand, octaves);
        let pitch = |d: i32| -> u8 {
            (i32::from(left_root)
                + 12 * d.div_euclid(7)
                + i32::from(steps[d.rem_euclid(7) as usize])) as u8
        };
        let mut up: Vec<i32> = (from..=from + per).collect();
        let down: Vec<i32> = up.iter().rev().skip(1).copied().collect();
        up.extend(down);
        up.into_iter()
            .map(|d| (pitch(d), fingers.get(d as usize).copied().unwrap_or(1)))
            .collect()
    };
    score.left = lay(&line(Hands::Left, left_from), each, meter);
    score.right = lay(&line(Hands::Right, right_from), each, meter);
    Ok(())
}

fn arpeggio_lines(
    score: &mut Score,
    a: &ArpeggioSource,
    meter: (u8, u8),
) -> Result<(), RealizeError> {
    let root = theory::pitch_class(&a.key).ok_or_else(|| RealizeError::Key(a.key.clone()))?;
    if a.chord != ArpChord::Triad || a.inversion > 0 {
        return seventh_or_inverted(score, a, root, meter);
    }
    let third = if a.mode == Mode::Major { 4 } else { 3 };
    let build = |hand: Hands, from: u8| -> Vec<(u8, u8)> {
        match a.span {
            Span::Fifth => {
                let f = if hand == Hands::Left {
                    [5, 3, 1, 3, 5]
                } else {
                    [1, 3, 5, 3, 1]
                };
                [0, third, 7, third, 0]
                    .iter()
                    .zip(f)
                    .map(|(s, f)| (from + s, f))
                    .collect()
            }
            Span::Octave => {
                let mut up = Vec::new();
                for o in 0..a.octaves {
                    for s in [0, third, 7] {
                        up.push(from + 12 * o + s);
                    }
                }
                up.push(from + 12 * a.octaves);
                let fingers: Vec<u8> = match (hand, a.octaves) {
                    (Hands::Left, 1) => vec![5, 4, 2, 1],
                    (Hands::Left, _) => vec![5, 4, 2, 1, 4, 2, 1],
                    (_, 1) => vec![1, 2, 3, 5],
                    _ => vec![1, 2, 3, 1, 2, 3, 5],
                };
                let mut out: Vec<(u8, u8)> =
                    up.iter().copied().zip(fingers.iter().copied()).collect();
                for i in (0..up.len() - 1).rev() {
                    out.push((up[i], fingers[i]));
                }
                out
            }
        }
    };
    let right_from = if a.octaves > 1 {
        theory::home_two_octaves(root, Hands::Right)
    } else {
        theory::home(root, Hands::Right)
    };
    let each = a.length.map_or(PPQ / 2, len_ticks);
    // A black-key root: the hands' own planner fingers what the white-key tables do not.
    let given = |hand: Hands, line: Vec<(u8, u8)>| -> Vec<Written> {
        let mut out = lay(&line, each, meter);
        if is_black(root) {
            for n in &mut out {
                n.fingers = None;
            }
        } else if hand == Hands::Left && is_black((root + third) % 12) {
            // The left hand's 4 becomes 3 when the third is a black key.
            for n in &mut out {
                if let Some(f) = n.fingers.as_mut() {
                    for x in f.iter_mut().filter(|x| **x == 4) {
                        *x = 3;
                    }
                }
            }
        }
        out
    };
    match a.hand {
        Hands::Both => {
            score.right = given(Hands::Right, build(Hands::Right, right_from));
            score.left = given(Hands::Left, build(Hands::Left, right_from - 12));
        }
        Hands::Left => score.left = given(Hands::Left, build(Hands::Left, right_from - 12)),
        Hands::Right => score.right = given(Hands::Right, build(Hands::Right, right_from)),
    }
    Ok(())
}

/// A seventh broken over its octaves (a dominant or a diminished seventh on the key's root),
/// or a triad from an inversion: four notes an octave for a seventh — the right hand 1 2 3 4,
/// the left 5 4 3 2, crossing on the root — the inversions fingered by the hands' own planner.
fn seventh_or_inverted(
    score: &mut Score,
    a: &ArpeggioSource,
    root: u8,
    meter: (u8, u8),
) -> Result<(), RealizeError> {
    let mut tones: Vec<u8> = match a.chord {
        ArpChord::Dominant7 => vec![0, 4, 7, 10],
        ArpChord::Diminished7 => vec![0, 3, 6, 9],
        ArpChord::Triad => vec![0, if a.mode == Mode::Major { 4 } else { 3 }, 7],
    };
    if usize::from(a.inversion) >= tones.len() {
        return Err(RealizeError::Source);
    }
    tones.rotate_left(usize::from(a.inversion));
    let base = tones[0];
    let tones: Vec<u8> = tones.iter().map(|t| (t + 12 - base) % 12).collect();
    let octaves = a.octaves.max(1);
    let right_from = if octaves > 1 {
        theory::home_two_octaves(root, Hands::Right)
    } else {
        theory::home(root, Hands::Right)
    } + base;
    let each = a.length.map_or(PPQ / 2, len_ticks);
    let fingered = a.inversion == 0 && !is_black(root);
    let build = |hand: Hands, from: u8| -> Vec<(u8, u8)> {
        let mut up: Vec<u8> = Vec::new();
        for o in 0..octaves {
            up.extend(tones.iter().map(|t| from + 12 * o + t));
        }
        up.push(from + 12 * octaves);
        let n = up.len();
        let finger = |i: usize| -> u8 {
            match hand {
                Hands::Left => {
                    if i == 0 {
                        5
                    } else if i + 1 == n || i.is_multiple_of(4) {
                        1
                    } else {
                        5 - (i % 4) as u8
                    }
                }
                _ => {
                    if i + 1 == n {
                        5
                    } else {
                        (i % 4) as u8 + 1
                    }
                }
            }
        };
        let mut out: Vec<(u8, u8)> = up
            .iter()
            .enumerate()
            .map(|(i, &p)| (p, finger(i)))
            .collect();
        for i in (0..n - 1).rev() {
            out.push((up[i], finger(i)));
        }
        out
    };
    let line = |hand: Hands, from: u8| {
        let mut out = lay(&build(hand, from), each, meter);
        if !fingered {
            for n in &mut out {
                n.fingers = None;
            }
        }
        out
    };
    match a.hand {
        Hands::Both => {
            score.right = line(Hands::Right, right_from);
            score.left = line(Hands::Left, right_from - 12);
        }
        Hands::Left => score.left = line(Hands::Left, right_from - 12),
        Hands::Right => score.right = line(Hands::Right, right_from),
    }
    Ok(())
}

fn chord_lines(
    score: &mut Score,
    c: &ChordsSource,
    meter: (u8, u8),
    bars: u32,
) -> Result<(), RealizeError> {
    let root = theory::pitch_class(&c.key).ok_or_else(|| RealizeError::Key(c.key.clone()))?;
    let minor = c.mode == Some(Mode::Minor);
    let home = theory::home(root, Hands::Left);
    let home_triad = [home, home + if minor { 3 } else { 4 }, home + 7];
    let bar = bar_ticks(meter);
    let beat = beat_ticks(meter);
    let mut line = Vec::new();
    let progression: Vec<&str> = c.progression.split_whitespace().collect();
    for (b, cell) in progression
        .iter()
        .enumerate()
        .take(bars.max(progression.len() as u32) as usize)
    {
        let numerals: Vec<&str> = cell.split('-').collect();
        let share = bar / numerals.len() as u32;
        for (k, numeral) in numerals.iter().enumerate() {
            let (croot, tones, symbol) = theory::numeral(root, minor, numeral)
                .ok_or_else(|| RealizeError::Numeral((*numeral).to_string()))?;
            let at = score.pickup + b as u32 * bar + k as u32 * share;
            score.symbols.push((at, symbol));
            let chord = if c.pattern == Pattern::Fifths {
                let r = (home..home + 12).find(|p| p % 12 == croot).unwrap_or(home);
                vec![r, r + 7]
            } else {
                theory::voice(home_triad, croot, &tones)
            };
            let fingers = theory::chord_fingers(&chord);
            let barno = (b + 1) as u16;
            let mut push = |start: u32, len: u32, idx: &[usize]| {
                line.push(Written {
                    start,
                    len,
                    pitches: idx.iter().map(|&i| chord[i]).collect(),
                    fingers: Some(idx.iter().map(|&i| fingers[i]).collect()),
                    tied: false,
                    accent: false,
                    slur: Slur::None,
                    ghost: false,
                    bar: barno,
                    hand: None,
                });
            };
            let all: Vec<usize> = (0..chord.len()).collect();
            let top = chord.len() - 1;
            match c.pattern {
                Pattern::Blocked | Pattern::Fifths => push(at, share, &all),
                Pattern::Broken | Pattern::Alberti => {
                    let order = if c.pattern == Pattern::Broken {
                        [0, 1, top, 1]
                    } else {
                        [0, top, 1, top]
                    };
                    let e = PPQ / 2;
                    for (i, t) in (0..share / e).map(|i| i * e).enumerate() {
                        push(at + t, e, &[order[i % 4]]);
                    }
                }
                Pattern::Waltz => {
                    push(at, beat, &[0]);
                    let mut t = beat;
                    while t + beat <= share {
                        push(at + t, beat, &all[1..]);
                        t += beat;
                    }
                }
                Pattern::Sixeight => {
                    let half = share / 2;
                    push(at, half, &[0]);
                    push(at + half, half, &all[1..]);
                }
            }
        }
    }
    score.left = line;
    Ok(())
}

/// Why a rhythm pattern's bars do not add up, if they do not: each bar marked off by `|` must
/// fill the meter exactly, and a pattern without bar lines must fill whole bars.
pub fn rhythm_bars(pattern: &str, meter: (u8, u8)) -> Option<String> {
    let bar = bar_ticks(meter);
    let ticks = |text: &str| -> Result<u32, String> {
        rhythm_tokens(text)
            .map(|t| match t {
                Ok((_, ticks)) => Ok(ticks),
                Err(RealizeError::Length(t)) => Err(format!("{t:?} is not a length")),
                Err(e) => Err(format!("{e:?}")),
            })
            .sum()
    };
    if pattern.contains('|') {
        for (i, b) in pattern.split('|').enumerate() {
            match ticks(b) {
                Ok(t) if t == bar => {}
                Ok(t) => return Some(format!("bar {} has {t} ticks of {bar}", i + 1)),
                Err(e) => return Some(e),
            }
        }
        None
    } else {
        match ticks(pattern) {
            Ok(t) if t % bar == 0 && t > 0 => None,
            Ok(t) => Some(format!(
                "{t} ticks is not a whole number of {bar}-tick bars"
            )),
            Err(e) => Some(e),
        }
    }
}

/// A rhythm pattern's notes and rests (`q`, `e.`, `rq` …; a `|` between bars skipped): each
/// whether it is a rest, and its length.
pub(super) fn rhythm_tokens(
    pattern: &str,
) -> impl Iterator<Item = Result<(bool, u32), RealizeError>> + '_ {
    pattern
        .split_whitespace()
        .filter(|t| *t != "|")
        .map(|token| {
            let (rest, len) = token
                .strip_prefix('r')
                .map_or((false, token), |l| (true, l));
            notes::length(len)
                .map(|ticks| (rest, ticks))
                .ok_or_else(|| RealizeError::Length(token.to_string()))
        })
}

// ⚠ The note was pushed on the line above.
#[allow(clippy::expect_used)]
fn rhythm_line(key: &str, pattern: &str, meter: (u8, u8)) -> Result<Vec<Written>, RealizeError> {
    let key = notes::pitch(key).ok_or_else(|| RealizeError::Pitch(key.to_string()))?;
    let mut out = Vec::new();
    let mut at = 0;
    let bar = bar_ticks(meter);
    for token in rhythm_tokens(pattern) {
        let (rest, ticks) = token?;
        if !rest {
            out.push(note(at, ticks, key, 1, (at / bar + 1) as u16));
            out.last_mut().expect("just pushed").fingers = None;
        }
        at += ticks;
    }
    Ok(out)
}

/// A drill's targets: `count` keys drawn (seeded) from what it asks to find, in its range.
fn drill_targets(d: &Drill, seed: u64) -> Result<Vec<Target>, RealizeError> {
    // The range is read so a Day with a bad one fails to load; the check holds the keys to it.
    for end in [&d.range.0, &d.range.1] {
        notes::pitch(end).ok_or_else(|| RealizeError::Pitch(end.clone()))?;
    }
    let mut pool = Vec::new();
    for f in &d.find {
        if let Some(p) = notes::pitch(f) {
            pool.push(Target {
                pitch: p,
                exact: true,
            });
        } else {
            let pc = theory::pitch_class(f).ok_or_else(|| RealizeError::Key(f.clone()))?;
            pool.push(Target {
                pitch: pc,
                exact: false,
            });
        }
    }
    let mut rng = Rng(seed);
    let mut out = Vec::new();
    for i in 0..usize::from(d.count) {
        // Every target once before any repeats, then drawn at random.
        let pick = if i < pool.len() {
            pool[i]
        } else {
            pool[rng.below(pool.len() as u32) as usize]
        };
        out.push(pick);
    }
    Ok(out)
}

/// The keys a drill's target accepts: its own key, or for a letter every key of that name in the
/// drill's range.
fn drill_keys(d: &Drill, target: Target) -> Vec<u8> {
    let lo = notes::pitch(&d.range.0).unwrap_or(PIANO_LOW);
    let hi = notes::pitch(&d.range.1).unwrap_or(PIANO_HIGH);
    if target.exact {
        vec![target.pitch]
    } else {
        (lo..=hi).filter(|p| p % 12 == target.pitch).collect()
    }
}

/// The keys that answer a drill's note at `pitch`: every key of its name in the range when the
/// drill asks for the name, else that very key — `pitch` first, the one the stage shows.
pub fn drill_answers(d: &Drill, pitch: u8) -> Vec<u8> {
    let by_name = d
        .find
        .iter()
        .any(|f| notes::pitch(f).is_none() && theory::pitch_class(f) == Some(pitch % 12));
    let mut keys = drill_keys(
        d,
        Target {
            pitch: if by_name { pitch % 12 } else { pitch },
            exact: !by_name,
        },
    );
    keys.sort_by_key(|&k| k != pitch);
    keys
}

/// A drill as notes, one target a beat: a key as written, a letter at its key nearest middle C
/// in the range (the stage shows that one; any of its name is right). The hand plays it as the
/// drill says, or by the key's side of middle C.
fn drill_lines(score: &mut Score, d: &Drill, meter: (u8, u8)) -> Result<(), RealizeError> {
    let beat = beat_ticks(meter);
    let bar = bar_ticks(meter);
    for (i, &target) in score.targets.clone().iter().enumerate() {
        let keys = drill_keys(d, target);
        let pitch = *keys
            .iter()
            .min_by_key(|&&p| (i16::from(p) - 60).abs())
            .ok_or_else(|| RealizeError::Pitch(d.range.0.clone()))?;
        #[allow(clippy::cast_possible_truncation)]
        let start = i as u32 * beat;
        #[allow(clippy::cast_possible_truncation)]
        let mut n = note(start, beat, pitch, 1, (start / bar + 1) as u16);
        n.fingers = None;
        let left = match d.hand {
            Hand::Left => true,
            Hand::Right => false,
            Hand::Both | Hand::Any => pitch < 60,
        };
        if left {
            score.left.push(n);
        } else {
            score.right.push(n);
        }
    }
    Ok(())
}

fn read_lines(score: &mut Score, r: &ReadSource, meter: (u8, u8)) -> Result<(), RealizeError> {
    let minor = r.position.ends_with('m');
    let key = r.position.trim_end_matches('m');
    let root = theory::pitch_class(key).ok_or_else(|| RealizeError::Key(r.position.clone()))?;
    let mode = if minor {
        Mode::NaturalMinor
    } else {
        Mode::Major
    };
    let lengths: Vec<u32> = r
        .lengths
        .iter()
        .map(|l| notes::length(l).ok_or_else(|| RealizeError::Length(l.clone())))
        .collect::<Result<_, _>>()?;
    let mut rng = Rng(r.seed ^ 0x9E37_79B9_7F4A_7C15);
    let bar = bar_ticks(meter);
    let steps = theory::steps(mode);
    // Scale degrees from the position's root, spanning `range` steps.
    let degree_pitch = |home: u8, d: i32| -> u8 {
        let octave = d.div_euclid(7);
        let idx = d.rem_euclid(7) as usize;
        (i32::from(home) + 12 * octave + i32::from(steps[idx])) as u8
    };
    let hands: Vec<Hands> = match r.hand {
        Hands::Both => vec![Hands::Right, Hands::Left],
        h => vec![h],
    };
    for hand in hands {
        let home = theory::home(root, hand);
        let range = i32::from(r.range.max(5));
        let mut line = Vec::new();
        let mut d: i32 = if hand == Hands::Left {
            0
        } else {
            [0, 2, 4][rng.below(3) as usize]
        };
        for b in 0..u32::from(r.bars) {
            let mut t = 0;
            let last_bar = b + 1 == u32::from(r.bars);
            while t < bar {
                let left = bar - t;
                let mut options: Vec<u32> =
                    lengths.iter().copied().filter(|l| *l <= left).collect();
                if hand == Hands::Left && r.hand == Hands::Both {
                    // The left hand moves slowly under the right: its longest lengths.
                    options.retain(|l| *l >= PPQ);
                }
                let len = if last_bar || options.is_empty() {
                    left
                } else {
                    options[rng.below(options.len() as u32) as usize]
                };
                let finger = if hand == Hands::Left {
                    (5 - d.rem_euclid(5)) as u8
                } else {
                    (d.rem_euclid(5) + 1) as u8
                };
                line.push(note(
                    b * bar + t,
                    len,
                    degree_pitch(home, d),
                    finger,
                    (b + 1) as u16,
                ));
                t += len;
                // Mostly steps, sometimes a skip, inside the range; home on the last note.
                let step = [-1, 1, -1, 1, -2, 2, 0][rng.below(7) as usize];
                d = (d + step).clamp(0, range - 1);
                if last_bar {
                    d = 0;
                }
            }
        }
        if let Some(last) = line.last_mut() {
            last.pitches = vec![degree_pitch(home, 0)];
        }
        put(score, hand, line);
    }
    if r.marks {
        score.dynamics = vec![(0, ["p", "mf", "f"][rng.below(3) as usize])];
    }
    Ok(())
}

fn classic_bars(
    score: &mut Score,
    id: &str,
    (from, to): (u16, u16),
    hands: Hands,
    shift: i8,
) -> Result<(), RealizeError> {
    let classic =
        crate::classics::by_id(id).ok_or_else(|| RealizeError::Classic(id.to_string()))?;
    if from == 0 || from > to || to > classic.bars {
        return Err(RealizeError::Bars {
            classic: id.to_string(),
            from,
            to,
            has: classic.bars,
        });
    }
    let meter = classic.time_sig;
    score.meter = meter;
    let bar = bar_ticks(meter);
    let (begin, end) = (u32::from(from - 1) * bar, u32::from(to) * bar);
    let melody = classic.notes(crate::model::PartKind::Melody);
    let chords = classic.notes(crate::model::PartKind::Chords);
    // Silence before the first note played becomes the upbeat (FORMAT.md).
    let played: Vec<&[[u32; 4]]> = match hands {
        Hands::Right => vec![melody],
        Hands::Left => vec![chords],
        Hands::Both => vec![melody, chords],
    };
    let first = played
        .iter()
        .flat_map(|part| part.iter().map(|n| n[0]))
        .filter(|&s| s >= begin && s < end)
        .min()
        .unwrap_or(begin);
    // Whole bars of silence first are left out; what is left of a bar is the upbeat.
    let lead_in = (first - begin) % bar;
    score.pickup = if lead_in > 0 { bar - lead_in } else { 0 };
    let cut = |notes: &[[u32; 4]]| -> Vec<Written> {
        notes
            .iter()
            .filter(|n| n[0] >= first && n[0] < end)
            .map(|&[start, len, pitch, _]| {
                let at = start - first;
                let p = (i32::from(pitch as u8) + i32::from(shift))
                    .clamp(i32::from(PIANO_LOW), i32::from(PIANO_HIGH))
                    as u8;
                let bar_no = if score.pickup > 0 {
                    ((at + bar - score.pickup) / bar) as u16
                } else {
                    (at / bar + 1) as u16
                };
                Written {
                    start: at,
                    len: len.min(end - start),
                    pitches: vec![p],
                    fingers: None,
                    tied: false,
                    accent: false,
                    slur: Slur::None,
                    ghost: false,
                    bar: bar_no,
                    hand: None,
                }
            })
            .collect()
    };
    let group = |mut v: Vec<Written>| -> Vec<Written> {
        // Notes struck together become one chord.
        v.sort_by_key(|n| (n.start, n.pitches[0]));
        let mut out: Vec<Written> = Vec::new();
        for n in v {
            match out.last_mut() {
                Some(last) if last.start == n.start && last.len == n.len => {
                    last.pitches.push(n.pitches[0])
                }
                _ => out.push(n),
            }
        }
        out
    };
    if hands != Hands::Left {
        score.right = group(cut(melody));
    }
    if hands != Hands::Right {
        score.left = group(cut(chords));
    }
    if score.lead {
        // A lead sheet's symbols come from the chords part.
        for chord in group(cut(chords)) {
            score.symbols.push((
                chord.start,
                theory::name_chord(&chord.pitches, classic.key_root, classic.minor()),
            ));
        }
    }
    Ok(())
}

/// A small, stable generator: the same seed, the same Day.
pub struct Rng(pub u64);

impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.0.max(1);
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, n: u32) -> u32 {
        (self.next_u64() >> 33) as u32 % n.max(1)
    }
}

fn seed(day: u16, id: &str) -> u64 {
    id.bytes()
        .fold(u64::from(day).wrapping_mul(1_000_003), |h, b| {
            h.wrapping_mul(131).wrapping_add(u64::from(b))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exercise(toml: &str) -> Exercise {
        toml::from_str(toml).expect("an exercise reads")
    }

    /// Each note's (first) pitch and finger.
    fn played(notes: &[Written]) -> Vec<(u8, u8)> {
        notes
            .iter()
            .map(|n| (n.pitches[0], n.fingers.as_ref().map_or(0, |f| f[0])))
            .collect()
    }

    #[test]
    fn five_finger_patterns_finger_each_hand_as_a_teacher_does() {
        let right = realize(
            &exercise(
                r#"id = "r"
tempo = 60
five = { key = "C", mode = "major", hand = "right", pattern = "up-down" }"#,
            ),
            1,
        )
        .unwrap();
        assert_eq!(
            played(&right.right),
            vec![
                (60, 1),
                (62, 2),
                (64, 3),
                (65, 4),
                (67, 5),
                (65, 4),
                (64, 3),
                (62, 2),
                (60, 1)
            ]
        );
        // The left hand: the little finger on the root, the thumb on the fifth.
        let left = realize(
            &exercise(
                r#"id = "l"
tempo = 60
five = { key = "C", mode = "major", hand = "left", pattern = "up-down" }"#,
            ),
            1,
        )
        .unwrap();
        assert_eq!(
            played(&left.left),
            vec![
                (48, 5),
                (50, 4),
                (52, 3),
                (53, 2),
                (55, 1),
                (53, 2),
                (52, 3),
                (50, 4),
                (48, 5)
            ]
        );
        assert!(left.right.is_empty());
    }

    #[test]
    fn a_scale_goes_up_and_comes_down_on_its_standard_fingering() {
        let s = realize(
            &exercise(
                r#"id = "s"
tempo = 60
scale = { key = "C", mode = "major", octaves = 1, hand = "right", length = "q" }"#,
            ),
            1,
        )
        .unwrap();
        let fingers: Vec<u8> = played(&s.right).into_iter().map(|(_, f)| f).collect();
        assert_eq!(fingers, vec![1, 2, 3, 1, 2, 3, 4, 5, 4, 3, 2, 1, 3, 2, 1]);
        // The last note held to the end of its bar, and the line ends on the root.
        let last = s.right.last().unwrap();
        assert_eq!(last.pitches, vec![60]);
        assert_eq!((last.start + last.len) % (PPQ * 4), 0);
    }

    #[test]
    fn primary_chords_are_voiced_close_and_named() {
        let c = realize(
            &exercise(
                r#"id = "c"
tempo = 60
chords = { key = "C", progression = "I IV V7 I", hand = "left", pattern = "blocked" }"#,
            ),
            1,
        )
        .unwrap();
        let chords: Vec<Vec<u8>> = c.left.iter().map(|n| n.pitches.clone()).collect();
        assert_eq!(
            chords,
            vec![
                vec![48, 52, 55],
                vec![48, 53, 57],
                vec![47, 53, 55],
                vec![48, 52, 55]
            ]
        );
        let symbols: Vec<&str> = c.symbols.iter().map(|(_, s)| s.as_str()).collect();
        assert_eq!(symbols, vec!["C", "F", "G7", "C"]);
        assert_eq!(c.left[2].fingers, Some(vec![5, 2, 1]));
    }
}
