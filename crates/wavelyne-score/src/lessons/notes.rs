//! A written hand line (`"C4 q 1, D4 q 2 | E4 h 3 ~ | E4 q 3, r q"`), read into notes on
//! the bar grid. The grammar is `core/data/lessons/FORMAT.md`'s "Written notes".

use crate::model::{self, PPQ};

/// One written note or chord, placed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    /// Ticks from the exercise's start (the upbeat's first beat is tick 0).
    pub start: u32,
    pub len: u32,
    /// MIDI pitches, lowest first; one for a note, more for a chord.
    pub pitches: Vec<u8>,
    /// A finger (1–5) per pitch, when written.
    pub fingers: Option<Vec<u8>>,
    /// Tied into the next note of the same pitch: played once, held through both.
    pub tied: bool,
    pub accent: bool,
    /// A ghost note (a drum pattern's `g`, FR-143): played clearly softer than the hits round it.
    pub ghost: bool,
    /// Inside a slur, and whether it ends one.
    pub slur: Slur,
    /// The bar it starts in, from 1 (the upbeat is bar 0).
    pub bar: u16,
    /// The hand a drum pattern's sticking gives it (`R`, `L`); `None` for the planner's.
    pub hand: Option<crate::model::Hand>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Slur {
    #[default]
    None,
    Start,
    Inside,
    End,
}

/// What can be wrong with a line, said so a course author can find it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineError {
    Pitch {
        bar: u16,
        token: String,
    },
    Length {
        bar: u16,
        token: String,
    },
    Fingers {
        bar: u16,
        token: String,
    },
    Shape {
        bar: u16,
        token: String,
    },
    BarLength {
        bar: u16,
        beats_x4: u32,
        want_x4: u32,
    },
    Tie {
        bar: u16,
        from: String,
    },
    Slur {
        bar: u16,
    },
}

/// A note's length in ticks: `w h q e s`, a `.` after one dots it.
pub fn length(token: &str) -> Option<u32> {
    let (base, dotted) = match token.strip_suffix('.') {
        Some(b) => (b, true),
        None => (token, false),
    };
    let ticks = match base {
        "w" => PPQ * 4,
        "h" => PPQ * 2,
        "q" => PPQ,
        "e" => PPQ / 2,
        "s" => PPQ / 4,
        // An eighth-note triplet: three to a quarter (the sheets bracket them).
        "t" => PPQ / 3,
        _ => return None,
    };
    Some(if dotted { ticks * 3 / 2 } else { ticks })
}

/// A note's letter, `C` … `B`, as semitones above C.
pub(super) fn letter(c: char) -> Option<i16> {
    Some(match c {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    })
}

/// `C4`, `F#3`, `Bb5` → MIDI (C4 = 60).
pub fn pitch(token: &str) -> Option<u8> {
    let mut chars = token.chars();
    let base = letter(chars.next()?)?;
    let rest: String = chars.collect();
    let (shift, octave) = if let Some(o) = rest.strip_prefix('#') {
        (1, o)
    } else if let Some(o) = rest.strip_prefix('b') {
        (-1, o)
    } else {
        (0, rest.as_str())
    };
    let octave: i16 = octave.parse().ok().filter(|o: &i16| (0..=8).contains(o))?;
    u8::try_from((octave + 1) * 12 + base + shift)
        .ok()
        .filter(|p| *p <= 127)
}

/// Read a hand's line. `meter` is (beats, unit); `pickup` the upbeat in beats. The first bar is
/// the upbeat when there is one, and the last bar then completes it.
pub fn read(line: &str, meter: (u8, u8), pickup: u32) -> Result<Vec<Written>, LineError> {
    let bar_ticks = model::bar_ticks(meter);
    let beat_ticks = model::beat_ticks(meter);
    let bars: Vec<&str> = line.split('|').map(str::trim).collect();
    let mut out = Vec::new();
    let mut at = 0;
    let mut in_slur = false;
    for (i, text) in bars.iter().enumerate() {
        let number = if pickup > 0 { i as u16 } else { i as u16 + 1 };
        let bar_start = at;
        for raw in text.split(',').map(str::trim).filter(|t| !t.is_empty()) {
            let mut token = raw;
            let opens = token.starts_with('(');
            if opens {
                token = token[1..].trim_start();
                if in_slur {
                    return Err(LineError::Slur { bar: number });
                }
                in_slur = true;
            }
            let closes = token.ends_with(')');
            if closes {
                token = token[..token.len() - 1].trim_end();
                if !in_slur {
                    return Err(LineError::Slur { bar: number });
                }
            }
            let mut parts: Vec<&str> = token.split_whitespace().collect();
            let (mut tied, mut accent) = (false, false);
            while let Some(last) = parts.last() {
                match *last {
                    "~" => tied = true,
                    ">" => accent = true,
                    _ => break,
                }
                parts.pop();
            }
            let shape = || LineError::Shape {
                bar: number,
                token: raw.to_string(),
            };
            let len_token = parts.get(1).ok_or_else(shape)?;
            let len = length(len_token).ok_or(LineError::Length {
                bar: number,
                token: raw.to_string(),
            })?;
            if parts[0] == "r" {
                if parts.len() != 2 || tied || accent || opens || closes {
                    return Err(shape());
                }
                at += len;
                continue;
            }
            if parts.len() > 3 {
                return Err(shape());
            }
            let pitches: Vec<u8> = parts[0]
                .split('+')
                .map(|p| {
                    pitch(p).ok_or(LineError::Pitch {
                        bar: number,
                        token: p.to_string(),
                    })
                })
                .collect::<Result<_, _>>()?;
            let fingers = match parts.get(2) {
                None => None,
                Some(f) => {
                    let fingers: Option<Vec<u8>> = f
                        .split('+')
                        .map(|d| d.parse::<u8>().ok().filter(|d| (1..=5).contains(d)))
                        .collect();
                    match fingers {
                        Some(fs) if fs.len() == pitches.len() => Some(fs),
                        _ => {
                            return Err(LineError::Fingers {
                                bar: number,
                                token: raw.to_string(),
                            })
                        }
                    }
                }
            };
            let slur = match (opens, closes, in_slur) {
                (true, true, _) => Slur::None,
                (true, false, _) => Slur::Start,
                (false, true, _) => Slur::End,
                (false, false, true) => Slur::Inside,
                _ => Slur::None,
            };
            if closes {
                in_slur = false;
            }
            let mut pitches = pitches;
            let mut fingers = fingers;
            // Lowest first, the fingers following their pitches.
            if pitches.windows(2).any(|w| w[0] > w[1]) {
                let mut paired: Vec<(u8, u8)> = pitches
                    .iter()
                    .copied()
                    .zip(fingers.clone().unwrap_or_else(|| vec![0; pitches.len()]))
                    .collect();
                paired.sort_unstable();
                pitches = paired.iter().map(|p| p.0).collect();
                if fingers.is_some() {
                    fingers = Some(paired.iter().map(|p| p.1).collect());
                }
            }
            out.push(Written {
                start: at,
                len,
                pitches,
                fingers,
                tied,
                accent,
                slur,
                ghost: false,
                bar: number,
                hand: None,
            });
            at += len;
        }
        let got = at - bar_start;
        let want = match (pickup > 0, i) {
            (true, 0) => pickup * beat_ticks,
            // After an upbeat the last bar completes it — or is whole, in an excerpt.
            (true, last) if last + 1 == bars.len() && got == bar_ticks => bar_ticks,
            (true, last) if last + 1 == bars.len() => bar_ticks - pickup * beat_ticks,
            _ => bar_ticks,
        };
        if got != want {
            return Err(LineError::BarLength {
                bar: number,
                beats_x4: got * 4 / beat_ticks,
                want_x4: want * 4 / beat_ticks,
            });
        }
    }
    if in_slur {
        return Err(LineError::Slur {
            bar: bars.len() as u16,
        });
    }
    // A tie must reach the same pitches.
    for pair in out.windows(2) {
        if pair[0].tied && pair[0].pitches != pair[1].pitches {
            return Err(LineError::Tie {
                bar: pair[0].bar,
                from: format!("{:?}", pair[0].pitches),
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitches_read_by_letter_accidental_and_octave() {
        assert_eq!(pitch("C4"), Some(60));
        assert_eq!(pitch("F#3"), Some(54));
        assert_eq!(pitch("Bb5"), Some(82));
        assert_eq!(pitch("A0"), Some(21));
        assert_eq!(pitch("C8"), Some(108));
        assert_eq!(pitch("H4"), None);
        assert_eq!(pitch("C9"), None);
    }

    #[test]
    fn a_line_lands_on_the_bar_grid() {
        let notes = read("C4 q 1, D4 q 2, E4 h 3 | C3+E3+G3 w 5+3+1", (4, 4), 0).unwrap();
        assert_eq!(notes.len(), 4);
        assert_eq!(notes[2].start, PPQ * 2);
        assert_eq!(notes[3].start, PPQ * 4);
        assert_eq!(notes[3].pitches, vec![48, 52, 55]);
        assert_eq!(notes[3].fingers, Some(vec![5, 3, 1]));
        assert_eq!(notes[3].bar, 2);
    }

    #[test]
    fn an_upbeat_is_bar_zero_and_the_last_bar_completes_it() {
        let notes = read("G4 q 5 | C5 h. 1 | C5 h 1", (3, 4), 1).unwrap();
        assert_eq!(notes[0].bar, 0);
        assert_eq!(notes[1].start, PPQ);
        // An excerpt may end on a whole bar; any other length is wrong.
        assert!(read("G4 q 5 | C5 h. 1 | C5 h. 1", (3, 4), 1).is_ok());
        assert!(read("G4 q 5 | C5 h. 1 | C5 q 1", (3, 4), 1).is_err());
    }

    #[test]
    fn a_short_bar_says_where() {
        let err = read("C4 q 1, D4 q 2 | E4 w 3", (4, 4), 0).unwrap_err();
        assert_eq!(
            err,
            LineError::BarLength {
                bar: 1,
                beats_x4: 8,
                want_x4: 16
            }
        );
    }

    #[test]
    fn ties_slurs_and_accents() {
        let notes = read("(E4 q 3, D4 q 2), G4 h 5 ~ | G4 q 5 >, r h.", (4, 4), 0).unwrap();
        assert_eq!(notes[0].slur, Slur::Start);
        assert_eq!(notes[1].slur, Slur::End);
        assert!(notes[2].tied);
        assert!(notes[3].accent);
        assert!(read("G4 h 5 ~, A4 h 4", (4, 4), 0).is_err());
    }

    #[test]
    fn fingers_must_match_the_chord() {
        assert!(matches!(
            read("C4+E4 h 1, r h", (4, 4), 0),
            Err(LineError::Fingers { .. })
        ));
        assert!(matches!(
            read("C4 h 6, r h", (4, 4), 0),
            Err(LineError::Fingers { .. })
        ));
    }
}
