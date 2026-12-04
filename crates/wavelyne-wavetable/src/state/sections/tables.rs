//! `TBLS` — the wavetable editor's recipe for each oscillator's table (TASK-663): how many frames
//! it had, which were keyframes and how they were morphed, and the formula or the drawing that
//! made it — what the editor needs to open the table again as it was made.
//!
//! ⚠ **Never a table's samples**: those arrive as a file through the oscillator's slot, and that
//! file is what plays. A recipe is the editor's, for the face; the sound never reads it.
//!
//! ## The payload
//!
//! ```text
//! count: u8                                       recipes that follow (≤ 3)
//! per recipe:
//!   oscillator: u8   frames: u16   morph: u8   has: u8 (1 = a formula, 2 = a drawing)
//!   keys: u16, then each keyframe: u16            strictly rising, under `frames`
//!   formula: domain: u8   length: u16   text      UTF-8, ≤ formula::MAX_TEXT bytes
//!   drawing: mirror: u8   nodes: u8, then each: x: f64  y: f64  curve: f64  segment: u8
//! ```
//!
//! ⛔ Untrusted: every count and length is bounded before it is trusted, every value checked
//! (a drawing as `Path::check` checks it), and the payload read exactly — or refused whole.

use super::SectionError;
use crate::table::edit::draw::{Mirror, Node, Path, Segment, MAX_NODES};
use crate::table::edit::formula::{Domain, MAX_TEXT};
use crate::table::edit::morph::Morph;
use crate::table::MAX_FRAMES;
use crate::OSCILLATORS;

/// ⛔ A formula as the producer wrote it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FormulaText {
    /// What its value is.
    pub domain: Domain,
    /// The text.
    pub text: String,
}

/// ⛔ A drawing as the producer drew it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    /// The points.
    pub path: Path,
    /// How it was mirrored.
    pub mirror: Mirror,
}

/// ⛔ **How one oscillator's table was made.**
#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    /// How many frames (1 ..= `MAX_FRAMES`).
    pub frames: u16,
    /// The keyframes, strictly rising, each under `frames`.
    pub keys: Vec<u16>,
    /// How the frames between them were filled.
    pub morph: Morph,
    /// The formula that filled it, if one did.
    pub formula: Option<FormulaText>,
    /// The drawing, if it was drawn.
    pub drawing: Option<Drawing>,
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            frames: 1,
            keys: Vec::new(),
            morph: Morph::default(),
            formula: None,
            drawing: None,
        }
    }
}

/// ⛔⛔ **The editor's data**: a recipe for each oscillator that has one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tables {
    /// Each oscillator's recipe, `None` for a table not made in the editor.
    pub recipes: [Option<Recipe>; OSCILLATORS],
}

/// Bytes read in order, every read bounded.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, count: usize) -> Result<&[u8], SectionError> {
        let end = self.at.checked_add(count).ok_or(SectionError)?;
        let out = self.bytes.get(self.at..end).ok_or(SectionError)?;
        self.at = end;
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, SectionError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, SectionError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn f64(&mut self) -> Result<f64, SectionError> {
        let b = self.take(8)?;
        Ok(f64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }
}

/// The index of `value` in `all`, or a refusal.
fn index_in<T: Copy + PartialEq>(all: &[T], index: u8) -> Result<T, SectionError> {
    all.get(usize::from(index)).copied().ok_or(SectionError)
}

/// The index `value` sits at in `all`.
fn position<T: PartialEq>(all: &[T], value: &T) -> u8 {
    all.iter()
        .position(|each| each == value)
        .and_then(|at| u8::try_from(at).ok())
        .unwrap_or(0)
}

impl Tables {
    /// ⛔ Reads its payload whole, or refuses it. Empty is no recipes.
    ///
    /// # Errors
    ///
    /// [`SectionError`] for anything not whole — see the module header.
    pub fn decode(bytes: &[u8]) -> Result<Self, SectionError> {
        let mut tables = Self::default();
        if bytes.is_empty() {
            return Ok(tables);
        }
        let mut read = Reader { bytes, at: 0 };
        let count = usize::from(read.u8()?);
        if count > OSCILLATORS {
            return Err(SectionError);
        }
        for _ in 0..count {
            let oscillator = usize::from(read.u8()?);
            let frames = read.u16()?;
            let morph = Morph::from_index(usize::from(read.u8()?)).ok_or(SectionError)?;
            let has = read.u8()?;
            if oscillator >= OSCILLATORS
                || tables.recipes[oscillator].is_some()
                || frames == 0
                || usize::from(frames) > MAX_FRAMES
                || has & !3 != 0
            {
                return Err(SectionError);
            }
            let key_count = read.u16()?;
            if key_count > frames {
                return Err(SectionError);
            }
            let mut keys = Vec::with_capacity(usize::from(key_count));
            for _ in 0..key_count {
                let key = read.u16()?;
                if key >= frames || keys.last().is_some_and(|last| key <= *last) {
                    return Err(SectionError);
                }
                keys.push(key);
            }
            let formula = if has & 1 != 0 {
                let domain = index_in(&Domain::ALL, read.u8()?)?;
                let length = usize::from(read.u16()?);
                if length > MAX_TEXT {
                    return Err(SectionError);
                }
                let text = core::str::from_utf8(read.take(length)?).map_err(|_| SectionError)?;
                Some(FormulaText {
                    domain,
                    text: text.to_owned(),
                })
            } else {
                None
            };
            let drawing = if has & 2 != 0 {
                let mirror = index_in(&Mirror::ALL, read.u8()?)?;
                let nodes = usize::from(read.u8()?);
                if nodes == 0 || nodes > MAX_NODES {
                    return Err(SectionError);
                }
                let mut path = Path {
                    nodes: Vec::with_capacity(nodes),
                };
                for _ in 0..nodes {
                    let (x, y, curve) = (read.f64()?, read.f64()?, read.f64()?);
                    let segment = index_in(&Segment::ALL, read.u8()?)?;
                    path.nodes.push(Node {
                        x,
                        y,
                        curve,
                        segment,
                    });
                }
                path.check().map_err(|_| SectionError)?;
                Some(Drawing { path, mirror })
            } else {
                None
            };
            tables.recipes[oscillator] = Some(Recipe {
                frames,
                keys,
                morph,
                formula,
                drawing,
            });
        }
        if read.at != bytes.len() {
            return Err(SectionError);
        }
        Ok(tables)
    }

    /// ⛔ Its payload: nothing when no oscillator has a recipe.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let present: Vec<(usize, &Recipe)> = self
            .recipes
            .iter()
            .enumerate()
            .filter_map(|(oscillator, recipe)| recipe.as_ref().map(|recipe| (oscillator, recipe)))
            .collect();
        if present.is_empty() {
            return Vec::new();
        }
        let mut out = vec![u8::try_from(present.len()).unwrap_or(0)];
        for (oscillator, recipe) in present {
            out.push(u8::try_from(oscillator).unwrap_or(0));
            out.extend_from_slice(&recipe.frames.to_le_bytes());
            out.push(u8::try_from(recipe.morph.index()).unwrap_or(0));
            let has =
                u8::from(recipe.formula.is_some()) | (u8::from(recipe.drawing.is_some()) << 1);
            out.push(has);
            out.extend_from_slice(&u16::try_from(recipe.keys.len()).unwrap_or(0).to_le_bytes());
            for key in &recipe.keys {
                out.extend_from_slice(&key.to_le_bytes());
            }
            if let Some(formula) = &recipe.formula {
                out.push(position(&Domain::ALL, &formula.domain));
                let text = formula.text.as_bytes();
                out.extend_from_slice(&u16::try_from(text.len()).unwrap_or(0).to_le_bytes());
                out.extend_from_slice(text);
            }
            if let Some(drawing) = &recipe.drawing {
                out.push(position(&Mirror::ALL, &drawing.mirror));
                out.push(u8::try_from(drawing.path.nodes.len()).unwrap_or(0));
                for node in &drawing.path.nodes {
                    out.extend_from_slice(&node.x.to_le_bytes());
                    out.extend_from_slice(&node.y.to_le_bytes());
                    out.extend_from_slice(&node.curve.to_le_bytes());
                    out.push(position(&Segment::ALL, &node.segment));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{PatchState, StateError, MAX_BYTES};

    fn full() -> Tables {
        let mut tables = Tables::default();
        tables.recipes[0] = Some(Recipe {
            frames: 64,
            keys: vec![0, 31, 63],
            morph: Morph::Aligned,
            formula: Some(FormulaText {
                domain: Domain::Harmonics,
                text: "exp(-(h - 1) * (1 - t)) / h \u{00D7} 0.5".to_owned(),
            }),
            drawing: None,
        });
        tables.recipes[2] = Some(Recipe {
            frames: 1,
            keys: vec![0],
            morph: Morph::Crossfade,
            formula: None,
            drawing: Some(Drawing {
                path: Path {
                    nodes: vec![
                        Node::at(0.0, -1.0),
                        Node {
                            x: 0.3,
                            y: 0.75,
                            curve: -0.4,
                            segment: Segment::Smooth,
                        },
                        Node {
                            x: 0.9,
                            y: 0.1,
                            curve: 0.0,
                            segment: Segment::Hold,
                        },
                    ],
                },
                mirror: Mirror::Inverted,
            }),
        });
        tables
    }

    #[test]
    fn the_editors_recipes_round_trip_through_the_patch() {
        let tables = full();
        assert_eq!(Tables::decode(&tables.encode()), Ok(tables.clone()));
        assert!(Tables::default().encode().is_empty());
        let state = PatchState {
            tables,
            ..PatchState::default()
        };
        let bytes = state.encode();
        assert_eq!(PatchState::decode(&bytes), Ok(state));
    }

    #[test]
    fn every_truncation_and_every_bad_value_is_refused() {
        let good = full().encode();
        for cut in 1..good.len() {
            assert_eq!(
                Tables::decode(&good[..cut]),
                Err(SectionError),
                "cut at {cut}"
            );
        }
        let mut long = good.clone();
        long.push(0);
        assert_eq!(Tables::decode(&long), Err(SectionError));
        // Byte by byte: (offset, a value it must not hold).
        for (at, value) in [
            (0, 4),   // more recipes than oscillators
            (1, 3),   // an oscillator that is not there
            (2, 0),   // no frames
            (3, 2),   // more frames than a table has (576)
            (4, 9),   // a morph that is not there
            (5, 4),   // a flag that means nothing
            (6, 200), // more keys than frames
            (10, 0),  // keys not rising (31 → 0)
            (14, 7),  // a domain that is not there
        ] {
            let mut bad = good.clone();
            bad[at] = value;
            assert_eq!(
                Tables::decode(&bad),
                Err(SectionError),
                "byte {at} = {value}"
            );
        }
        // The same oscillator twice.
        let mut twice = full();
        twice.recipes[1] = twice.recipes[0].clone();
        let mut bytes = twice.encode();
        let second = bytes
            .iter()
            .skip(1)
            .position(|b| *b == 1)
            .expect("osc 1's byte")
            + 1;
        bytes[second] = 0;
        assert!(Tables::decode(&bytes).is_err());
    }

    #[test]
    fn a_bad_drawing_or_formula_text_is_refused() {
        let mut tables = full();
        if let Some(recipe) = tables.recipes[2].as_mut() {
            if let Some(drawing) = recipe.drawing.as_mut() {
                drawing.path.nodes[1].x = 0.95; // out of order
            }
        }
        assert_eq!(Tables::decode(&tables.encode()), Err(SectionError));
        let mut tables = full();
        if let Some(recipe) = tables.recipes[0].as_mut() {
            recipe.formula = Some(FormulaText {
                domain: Domain::Samples,
                text: "x".repeat(MAX_TEXT + 1),
            });
        }
        assert_eq!(Tables::decode(&tables.encode()), Err(SectionError));
        // Text that is not UTF-8.
        let mut bytes = full().encode();
        let at = bytes
            .iter()
            .position(|b| *b == b'e')
            .expect("the formula's first letter");
        bytes[at] = 0xFF;
        assert_eq!(Tables::decode(&bytes), Err(SectionError));
    }

    #[test]
    fn three_full_recipes_fit_the_patch_with_room_to_spare() {
        let recipe = Recipe {
            frames: 256,
            keys: (0..256).collect(),
            morph: Morph::Harmonic,
            formula: Some(FormulaText {
                domain: Domain::Samples,
                text: "x".repeat(MAX_TEXT),
            }),
            drawing: Some(Drawing {
                path: Path {
                    nodes: vec![Node::at(0.5, 0.5); MAX_NODES],
                },
                mirror: Mirror::Mirrored,
            }),
        };
        let tables = Tables {
            recipes: [Some(recipe.clone()), Some(recipe.clone()), Some(recipe)],
        };
        let bytes = tables.encode();
        assert!(bytes.len() < MAX_BYTES / 4, "{} bytes", bytes.len());
        assert_eq!(Tables::decode(&bytes), Ok(tables));
        // And a patch carrying a TBLS this build reads is no longer refused.
        let state = PatchState::decode(
            &PatchState {
                tables: full(),
                ..PatchState::default()
            }
            .encode(),
        );
        assert!(!matches!(state, Err(StateError::BadSection(_))));
    }
}
