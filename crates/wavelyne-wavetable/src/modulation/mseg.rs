//! ⛔ **The multi-segment envelopes** — up to [`MAX_NODES`] segments each, ten kinds of segment,
//! once through, looped for ever, or looped while the key is held and then on through the rest.
//!
//! - **A node** ends a segment: how long the segment takes (seconds, or beats when its
//!   *Tempo* switch is on), the level it arrives at (`-1 ..= 1`), its kind, its curve and a
//!   kind's own setting. The first segment starts at the envelope's start level.
//! - **The kinds**: a curved line; a hold (the level stays, then steps); an S-curve; a bump
//!   past the line and back; sine, triangle and square waves that swing between the two levels
//!   and land on the second; stairs and smoothed stairs; and a seeded random bridge.
//! - **The loop** (`loop_start ..= loop_end`, segments by index): *Off* plays once and holds
//!   the last level; *Always* goes round the loop for ever once it reaches it; *While Held* goes
//!   round it while the key is held and, let go, goes on from where it is into the segment after
//!   the loop — a sustain on any shape.
//!
//! ⛔ **A pure function of time and of when the key came up** ([`Mseg::value`]), so it is the
//! same at every block size. The segments' end times are summed once, when the data arrives.

use super::shape::bend;
use crate::noise::Random;
use crate::warp::floor;

/// The most segments one envelope has.
pub const MAX_NODES: usize = 128;

/// The bytes one node takes in the state blob.
pub const NODE_BYTES: usize = 17;

/// The longest a segment may be, in seconds (or beats).
pub const LONGEST: f32 = 600.0;

/// What a segment does between its two levels. ⚠ Order is the state blob's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SegmentKind {
    /// A line, bent by its curve.
    #[default]
    Line,
    /// The first level, held, then a step.
    Hold,
    /// An S-curve; its curve sets how steep.
    SCurve,
    /// The line, with a bump above or below it (its setting: −1 to +1 of the range).
    Bump,
    /// A sine wave between the two levels (its setting: how many swings).
    Sine,
    /// A triangle wave between them.
    Triangle,
    /// A square wave between them.
    Square,
    /// Stairs from one to the other (its setting: how many).
    Stairs,
    /// Stairs with their edges smoothed.
    SmoothStairs,
    /// A seeded random wander from one to the other (its setting: how many steps; its curve:
    /// how far it strays).
    Random,
}

impl SegmentKind {
    /// Every kind, in the blob's order.
    pub const ALL: [Self; 10] = [
        Self::Line,
        Self::Hold,
        Self::SCurve,
        Self::Bump,
        Self::Sine,
        Self::Triangle,
        Self::Square,
        Self::Stairs,
        Self::SmoothStairs,
        Self::Random,
    ];
}

/// How the envelope loops. ⚠ Order is `params::modulation::MSEG_LOOPS`'.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoopMode {
    /// Once through; the last level stays.
    Off,
    /// Round the loop for ever.
    Always,
    /// ⛔ Round the loop while the key is held; then on into the segment after it.
    #[default]
    WhileHeld,
}

impl LoopMode {
    /// The mode at a selector's index; past the end is While Held.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Off,
            1 => Self::Always,
            _ => Self::WhileHeld,
        }
    }
}

/// ⛔ One node: the segment that arrives at it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Node {
    /// How long its segment takes, seconds (or beats), `0 ..= LONGEST`.
    pub duration: f32,
    /// The level it arrives at, `-1 ..= 1`.
    pub level: f32,
    /// What the segment does.
    pub kind: SegmentKind,
    /// Its curve, `-1 ..= 1`.
    pub curve: f32,
    /// Its kind's own setting, `0 ..= 1`.
    pub setting: f32,
}

/// Why an envelope was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsegError {
    /// More than [`MAX_NODES`].
    TooMany,
    /// No segments.
    Empty,
    /// A loop outside the segments, or ending before it starts.
    BadLoop,
    /// A number that is not a number in range, or a kind this build does not have.
    BadValue,
    /// The bytes end early.
    Truncated,
}

/// ⛔ **A multi-segment envelope.**
#[derive(Clone, Debug, PartialEq)]
pub struct Mseg {
    /// Where it starts.
    start: f32,
    /// Its segments, in order.
    nodes: Vec<Node>,
    /// The loop's first segment.
    loop_start: u8,
    /// The loop's last.
    loop_end: u8,
    /// Each segment's end time, summed (derived).
    ends: Vec<f64>,
}

impl Default for Mseg {
    /// ⛔ The envelope before anything is drawn: up in 20 ms, down to half in 300 ms, held there
    /// (the loop is the hold), and down to nothing in 300 ms once let go.
    fn default() -> Self {
        let node = |duration: f32, level: f32, kind: SegmentKind, curve: f32| Node {
            duration,
            level,
            kind,
            curve,
            setting: 0.0,
        };
        Self::new(
            0.0,
            vec![
                node(0.02, 1.0, SegmentKind::Line, 0.0),
                node(0.3, 0.5, SegmentKind::Line, 0.6),
                node(0.1, 0.5, SegmentKind::Hold, 0.0),
                node(0.3, 0.0, SegmentKind::Line, 0.6),
            ],
            2,
            2,
        )
        .unwrap_or_else(|_| Self {
            start: 0.0,
            nodes: Vec::new(),
            loop_start: 0,
            loop_end: 0,
            ends: Vec::new(),
        })
    }
}

/// Whether `value` is a number in `low ..= high`.
fn within(value: f32, low: f32, high: f32) -> bool {
    value.is_finite() && (low..=high).contains(&value)
}

/// A seeded value in `-1 ..= 1` for `index`.
fn noise(seed: u64, index: u64) -> f64 {
    Random::new(seed ^ index.wrapping_mul(0xD1B5_4A32_D192_ED03)).bipolar()
}

impl Mseg {
    /// ⛔ **An envelope**, refused whole if anything is not sound.
    ///
    /// # Errors
    ///
    /// The first thing that is not sound.
    pub fn new(
        start: f32,
        nodes: Vec<Node>,
        loop_start: u8,
        loop_end: u8,
    ) -> Result<Self, MsegError> {
        if nodes.len() > MAX_NODES {
            return Err(MsegError::TooMany);
        }
        if nodes.is_empty() {
            return Err(MsegError::Empty);
        }
        if !within(start, -1.0, 1.0) {
            return Err(MsegError::BadValue);
        }
        for node in &nodes {
            if !within(node.duration, 0.0, LONGEST)
                || !within(node.level, -1.0, 1.0)
                || !within(node.curve, -1.0, 1.0)
                || !within(node.setting, 0.0, 1.0)
            {
                return Err(MsegError::BadValue);
            }
        }
        if loop_start > loop_end || usize::from(loop_end) >= nodes.len() {
            return Err(MsegError::BadLoop);
        }
        let mut sum = 0.0;
        let ends = nodes
            .iter()
            .map(|node| {
                sum += f64::from(node.duration);
                sum
            })
            .collect();
        Ok(Self {
            start,
            nodes,
            loop_start,
            loop_end,
            ends,
        })
    }

    /// The start level.
    #[must_use]
    pub const fn start(&self) -> f32 {
        self.start
    }

    /// The segments.
    #[must_use]
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// The loop, first and last segment.
    #[must_use]
    pub const fn looped(&self) -> (u8, u8) {
        (self.loop_start, self.loop_end)
    }

    /// When segment `index` starts.
    fn begins(&self, index: usize) -> f64 {
        index.checked_sub(1).map_or(0.0, |before| self.ends[before])
    }

    /// The level at `position` (time along the segments), segment `from`'s start level taken as
    /// `from_level` if given.
    fn level_at(&self, position: f64, from: Option<(usize, f64)>, seed: u64) -> f64 {
        let Some(last) = self.nodes.last() else {
            return f64::from(self.start);
        };
        let index = self.ends.partition_point(|end| *end <= position);
        let Some(node) = self.nodes.get(index) else {
            return f64::from(last.level);
        };
        let a = match from {
            Some((segment, level)) if segment == index => level,
            _ => index
                .checked_sub(1)
                .map_or(f64::from(self.start), |before| {
                    f64::from(self.nodes[before].level)
                }),
        };
        let b = f64::from(node.level);
        let duration = f64::from(node.duration);
        let u = if duration > 0.0 {
            ((position - self.begins(index)) / duration).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let setting = f64::from(node.setting);
        let curve = f64::from(node.curve);
        // Odd half-swings, 1 to 15, so every wave lands on its second level.
        let swings = || 2.0 * (1.0 + (setting * 7.0).round()) - 1.0;
        let shaped = match node.kind {
            SegmentKind::Line => bend(u, curve),
            SegmentKind::Hold => {
                if u < 1.0 {
                    0.0
                } else {
                    1.0
                }
            }
            SegmentKind::SCurve => {
                let p = (1.0 + 2.0 * curve).exp2();
                let (rise, fall) = (u.powf(p), (1.0 - u).powf(p));
                if rise + fall > 0.0 {
                    rise / (rise + fall)
                } else {
                    u
                }
            }
            SegmentKind::Bump => {
                let line = a + (b - a) * u;
                let bump = (2.0 * setting - 1.0) * (core::f64::consts::PI * u).sin();
                return (line + bump).clamp(-1.0, 1.0);
            }
            SegmentKind::Sine => 0.5 - 0.5 * (core::f64::consts::PI * swings() * u).cos(),
            SegmentKind::Triangle => {
                let w = swings() * u;
                let whole = floor(w);
                let part = w - whole;
                #[allow(clippy::cast_possible_truncation)]
                let odd = (whole as i64) % 2 == 1;
                if odd {
                    1.0 - part
                } else {
                    part
                }
            }
            SegmentKind::Square => {
                // ⚠ One piece more than the swings, so the last piece is the second level.
                #[allow(clippy::cast_possible_truncation)]
                let whole = floor((swings() + 1.0) * u) as i64;
                if whole % 2 == 1 {
                    1.0
                } else {
                    0.0
                }
            }
            SegmentKind::Stairs => {
                let steps = 2.0 + (setting * 14.0).round();
                (floor(u * steps).min(steps - 1.0)) / (steps - 1.0)
            }
            SegmentKind::SmoothStairs => {
                let steps = 1.0 + (setting * 14.0).round();
                let w = u * steps;
                let whole = floor(w).min(steps - 1.0);
                let part = (w - whole).clamp(0.0, 1.0);
                let (rise, fall) = (part.powi(4), (1.0 - part).powi(4));
                (whole + rise / (rise + fall)) / steps
            }
            SegmentKind::Random => {
                let steps = 2.0 + (setting * 30.0).round();
                let w = u * steps;
                let whole = floor(w);
                let part = w - whole;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let at = whole as u64;
                let point = |n: u64| {
                    #[allow(clippy::cast_precision_loss)]
                    let edge = n == 0 || n as f64 >= steps;
                    if edge {
                        0.0
                    } else {
                        noise(seed ^ (index as u64).wrapping_mul(0x9E37), n)
                    }
                };
                let wander = point(at) + (point(at + 1) - point(at)) * part;
                let line = a + (b - a) * u;
                return (line + wander * (curve + 1.0) * 0.5).clamp(-1.0, 1.0);
            }
        };
        a + (b - a) * shaped
    }

    /// ⛔⛔ **Its level `t` in** (seconds or beats, its speed applied), let go `released` in if
    /// it has been. `seed` picks its random segments.
    #[must_use]
    pub fn value(&self, t: f64, released: Option<f64>, mode: LoopMode, seed: u64) -> f64 {
        if self.nodes.is_empty() || !t.is_finite() {
            return f64::from(self.start);
        }
        let t = t.max(0.0);
        let first = usize::from(self.loop_start);
        let last = usize::from(self.loop_end);
        let from = self.begins(first);
        let to = self.ends[last];
        let span = to - from;
        let around = |time: f64| {
            if time < to || span <= 1e-9 {
                time
            } else {
                let past = (time - to) / span;
                from + (past - floor(past)) * span
            }
        };
        match mode {
            LoopMode::Off => self.level_at(t, None, seed),
            LoopMode::Always => self.level_at(around(t), None, seed),
            LoopMode::WhileHeld => match released {
                Some(when) if when.is_finite() && t >= when => {
                    // ⛔ Let go: from where it was, into the segment after the loop.
                    let level = self.level_at(around(when.max(0.0)), None, seed);
                    if last + 1 >= self.nodes.len() {
                        return level;
                    }
                    self.level_at(to + (t - when), Some((last + 1, level)), seed)
                }
                _ => self.level_at(around(t), None, seed),
            },
        }
    }

    /// ⛔ The envelope as bytes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(7 + self.nodes.len() * NODE_BYTES);
        out.extend_from_slice(&self.start.to_le_bytes());
        out.push(self.loop_start);
        out.push(self.loop_end);
        out.push(u8::try_from(self.nodes.len()).unwrap_or(0));
        for node in &self.nodes {
            out.extend_from_slice(&node.duration.to_le_bytes());
            out.extend_from_slice(&node.level.to_le_bytes());
            out.push(
                SegmentKind::ALL
                    .iter()
                    .position(|kind| *kind == node.kind)
                    .and_then(|at| u8::try_from(at).ok())
                    .unwrap_or(0),
            );
            out.extend_from_slice(&node.curve.to_le_bytes());
            out.extend_from_slice(&node.setting.to_le_bytes());
        }
        out
    }

    /// ⛔ An envelope from the front of `bytes`, and how many it took; refused whole if not
    /// sound.
    ///
    /// # Errors
    ///
    /// [`MsegError::Truncated`] if the bytes end early, otherwise as [`Self::new`].
    pub fn decode(bytes: &[u8]) -> Result<(Self, usize), MsegError> {
        let head = bytes.get(..7).ok_or(MsegError::Truncated)?;
        let start = f32::from_le_bytes([head[0], head[1], head[2], head[3]]);
        let count = usize::from(head[6]);
        if count > MAX_NODES {
            return Err(MsegError::TooMany);
        }
        let length = 7 + count * NODE_BYTES;
        let body = bytes.get(7..length).ok_or(MsegError::Truncated)?;
        let mut nodes = Vec::with_capacity(count);
        for chunk in body.chunks_exact(NODE_BYTES) {
            let f = |at: usize| {
                f32::from_le_bytes([chunk[at], chunk[at + 1], chunk[at + 2], chunk[at + 3]])
            };
            let kind = *SegmentKind::ALL
                .get(usize::from(chunk[8]))
                .ok_or(MsegError::BadValue)?;
            nodes.push(Node {
                duration: f(0),
                level: f(4),
                kind,
                curve: f(9),
                setting: f(13),
            });
        }
        Ok((Self::new(start, nodes, head[4], head[5])?, length))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(duration: f32, level: f32, kind: SegmentKind) -> Node {
        Node {
            duration,
            level,
            kind,
            curve: 0.0,
            setting: 0.0,
        }
    }

    fn adsr() -> Mseg {
        Mseg::new(
            0.0,
            vec![
                node(1.0, 1.0, SegmentKind::Line),
                node(1.0, 0.5, SegmentKind::Line),
                node(1.0, 0.5, SegmentKind::Hold),
                node(2.0, 0.0, SegmentKind::Line),
            ],
            2,
            2,
        )
        .expect("sound")
    }

    #[test]
    fn it_lands_on_every_node_and_holds_its_last_level() {
        let envelope = adsr();
        for (t, level) in [
            (0.0, 0.0),
            (0.5, 0.5),
            (1.0, 1.0),
            (2.0, 0.5),
            (5.0, 0.0),
            (9.0, 0.0),
        ] {
            assert!(
                (envelope.value(t, None, LoopMode::Off, 0) - level).abs() < 1e-12,
                "{t}"
            );
        }
    }

    #[test]
    fn while_held_it_loops_and_let_go_it_releases_from_where_it_is() {
        let envelope = adsr();
        // Held for ever: the hold segment, round and round.
        assert!((envelope.value(100.0, None, LoopMode::WhileHeld, 0) - 0.5).abs() < 1e-12);
        // Let go at 10 s: 2 s of release from 0.5 — half way at 11 s.
        assert!((envelope.value(11.0, Some(10.0), LoopMode::WhileHeld, 0) - 0.25).abs() < 1e-12);
        assert_eq!(
            envelope.value(13.0, Some(10.0), LoopMode::WhileHeld, 0),
            0.0
        );
        // Let go during the attack (0.5 s, at 0.5): the release starts there.
        assert!((envelope.value(1.5, Some(0.5), LoopMode::WhileHeld, 0) - 0.25).abs() < 1e-12);
        // Always: round the loop whatever the key does.
        let saw = Mseg::new(
            0.0,
            vec![
                node(1.0, 1.0, SegmentKind::Line),
                node(1.0, -1.0, SegmentKind::Line),
            ],
            0,
            1,
        )
        .expect("sound");
        assert!((saw.value(4.5, Some(1.0), LoopMode::Always, 0) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn every_kind_starts_and_lands_where_it_should() {
        for kind in SegmentKind::ALL {
            for setting in [0.0, 0.4, 1.0] {
                let envelope = Mseg::new(
                    -0.5,
                    vec![Node {
                        duration: 1.0,
                        level: 0.75,
                        kind,
                        curve: 0.3,
                        setting,
                    }],
                    0,
                    0,
                )
                .expect("sound");
                let start = envelope.value(0.0, None, LoopMode::Off, 3);
                let end = envelope.value(1.0, None, LoopMode::Off, 3);
                let last = envelope.value(1.0 - 1e-9, None, LoopMode::Off, 3);
                assert!((start + 0.5).abs() < 1e-9, "{kind:?} starts at {start}");
                assert!((end - 0.75).abs() < 1e-9, "{kind:?} lands at {end}");
                // ⚠ Every kind but the hold arrives at its level without a step.
                if kind != SegmentKind::Hold {
                    assert!((last - 0.75).abs() < 1e-3, "{kind:?} at {setting}: {last}");
                }
                for step in 0..=100 {
                    let value = envelope.value(f64::from(step) / 100.0, None, LoopMode::Off, 3);
                    assert!((-1.0..=1.0).contains(&value), "{kind:?}");
                }
            }
        }
        // A sine segment of one swing is the half cosine between its levels.
        let sine = Mseg::new(0.0, vec![node(1.0, 1.0, SegmentKind::Sine)], 0, 0).expect("sound");
        assert!((sine.value(0.5, None, LoopMode::Off, 0) - 0.5).abs() < 1e-12);
        // Stairs step; a hold holds; random wanders the same way for a seed.
        let stairs =
            Mseg::new(0.0, vec![node(1.0, 1.0, SegmentKind::Stairs)], 0, 0).expect("sound");
        assert_eq!(stairs.value(0.49, None, LoopMode::Off, 0), 0.0);
        assert_eq!(stairs.value(0.51, None, LoopMode::Off, 0), 1.0);
        let random = Mseg::new(
            0.0,
            vec![Node {
                curve: 1.0,
                setting: 0.5,
                ..node(1.0, 0.0, SegmentKind::Random)
            }],
            0,
            0,
        )
        .expect("sound");
        assert_eq!(
            random.value(0.37, None, LoopMode::Off, 11),
            random.value(0.37, None, LoopMode::Off, 11)
        );
        assert_ne!(
            random.value(0.37, None, LoopMode::Off, 11),
            random.value(0.37, None, LoopMode::Off, 12)
        );
    }

    #[test]
    fn its_bytes_round_trip_and_a_hostile_envelope_is_refused() {
        let envelope = Mseg::default();
        let bytes = envelope.encode();
        assert_eq!(Mseg::decode(&bytes), Ok((envelope, bytes.len())));
        for cut in 0..bytes.len() {
            assert!(Mseg::decode(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        let mut kind = bytes.clone();
        kind[7 + 8] = 99;
        assert_eq!(Mseg::decode(&kind), Err(MsegError::BadValue));
        let mut looped = bytes;
        looped[5] = 9;
        assert_eq!(Mseg::decode(&looped), Err(MsegError::BadLoop));
        assert_eq!(Mseg::new(0.0, vec![], 0, 0), Err(MsegError::Empty));
        assert_eq!(
            Mseg::new(0.0, vec![node(f32::INFINITY, 0.0, SegmentKind::Line)], 0, 0),
            Err(MsegError::BadValue)
        );
        assert_eq!(
            Mseg::new(
                0.0,
                vec![node(1.0, 0.0, SegmentKind::Line); MAX_NODES + 1],
                0,
                0
            ),
            Err(MsegError::TooMany)
        );
    }
}
