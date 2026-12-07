//! The envelopes (PRD FR-090; owner instruction 90): each generator's amp envelope and four
//! modulation envelopes — filter cutoff, pitch, pan and the Granular amount — every one
//! bypassed until it is switched on (the instrument as MIDI Master's).
//!
//! A shape is DAHDSR's corners plus up to [`FREE_POINTS`] free breakpoints, each segment with
//! its own curve (tension, an S-curve or a step); a loop while the key is held (forward or
//! ping-pong); times in milliseconds or tempo-locked beats; velocity and key tracking;
//! retrigger, legato or a reset each bar; a time scale; and an A/B morph between two shapes.
//! The plugin runs them per voice (`plugin/src/envelope.rs`); this is what is kept.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The free breakpoints a shape may add to DAHDSR's corners.
pub const FREE_POINTS: usize = 16;
/// DAHDSR's corners: the delay's end, the attack's peak, the hold's end, the decay's level
/// (the sustain) and the release's end.
pub const CORNERS: usize = 5;
/// The longest a segment may be: a minute, or 64 beats tempo-locked.
pub const MAX_MS: f32 = 60_000.0;
pub const MAX_BEATS: f32 = 64.0;

/// How a segment bends on its way to its point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Bend {
    /// Bowed by the point's tension: −1 fast then slow, 0 straight, 1 slow then fast.
    #[default]
    Tension,
    /// Eased at both ends, steeper as the tension grows.
    SCurve,
    /// Held at where it was, then a jump at the segment's end.
    Step,
}

/// One breakpoint: the segment's length to it, its level, and how the segment bends.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EnvPoint {
    /// Milliseconds, or beats when the envelope is tempo-locked.
    pub time: f32,
    /// 0 to 1.
    pub level: f32,
    /// −1 to 1.
    pub tension: f32,
    pub bend: Bend,
}

/// How a held key loops its envelope.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LoopMode {
    #[default]
    Off,
    Forward,
    PingPong,
}

/// A shape: from `start`, each point in turn; held at `sustain` while the key is down (or a
/// one-shot without one); looping from `loop_start` back to the sustain while held.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EnvShape {
    pub start: f32,
    pub points: Vec<EnvPoint>,
    /// The index of the point held while the key is down.
    pub sustain: Option<u8>,
    /// The index the held loop goes back to (before the sustain).
    pub loop_start: Option<u8>,
    #[serde(default)]
    pub loop_mode: LoopMode,
}

/// When a voice's envelope starts again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Trigger {
    /// Every note from the top.
    #[default]
    Retrigger,
    /// A note struck while another is held goes on from where the held one is.
    Legato,
    /// From the top at each bar line, whatever the notes do.
    Bar,
}

/// One envelope: bypassed (`on` false) or its shapes, depth and how they are played.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Envelope {
    pub on: bool,
    /// −1 to 1: how far it moves its target, and which way (the amp's is its level, 0 to 1).
    pub depth: f32,
    pub a: EnvShape,
    pub b: EnvShape,
    /// 0 (A) to 1 (B).
    pub morph: f32,
    /// Times in beats, at the song's tempo.
    pub sync: bool,
    /// 0 to 1: how much a softer note is a lower envelope.
    pub velocity: f32,
    /// −1 to 1: how much a higher note is a faster envelope (C4 the centre).
    pub key: f32,
    pub trigger: Trigger,
    /// 0.25 to 4: every time stretched or squeezed.
    pub scale: f32,
}

/// DAHDSR as a shape: delay, attack, hold, decay to `sustain`, release — in milliseconds.
pub fn dahdsr(
    delay: f32,
    attack: f32,
    hold: f32,
    decay: f32,
    sustain: f32,
    release: f32,
) -> EnvShape {
    let point = |time, level| EnvPoint {
        time,
        level,
        tension: 0.0,
        bend: Bend::Tension,
    };
    EnvShape {
        start: 0.0,
        points: vec![
            point(delay, 0.0),
            point(attack, 1.0),
            point(hold, 1.0),
            point(decay, sustain),
            point(release, 0.0),
        ],
        sustain: Some(3),
        loop_start: None,
        loop_mode: LoopMode::Off,
    }
}

impl Default for EnvShape {
    fn default() -> Self {
        dahdsr(0.0, 5.0, 0.0, 200.0, 0.7, 300.0)
    }
}

impl Default for Envelope {
    fn default() -> Self {
        Self {
            on: false,
            depth: 1.0,
            a: EnvShape::default(),
            b: EnvShape::default(),
            morph: 0.0,
            sync: false,
            velocity: 0.0,
            key: 0.0,
            trigger: Trigger::Retrigger,
            scale: 1.0,
        }
    }
}

/// A generator's five envelopes (PRD FR-090).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct PartEnvelopes {
    pub amp: Envelope,
    pub filter: Envelope,
    pub pitch: Envelope,
    pub pan: Envelope,
    pub granular: Envelope,
}

impl PartEnvelopes {
    /// Whether any envelope is switched on.
    pub fn any_on(&self) -> bool {
        self.all().iter().any(|e| e.on)
    }

    /// The five, in the editor's order.
    pub fn all(&self) -> [&Envelope; 5] {
        [
            &self.amp,
            &self.filter,
            &self.pitch,
            &self.pan,
            &self.granular,
        ]
    }

    /// Whether every number keeps its bounds (a project file is not to be trusted).
    pub fn is_sound(&self) -> bool {
        self.all().iter().all(|e| e.is_sound())
    }
}

impl EnvShape {
    fn is_sound(&self, sync: bool) -> bool {
        let longest = if sync { MAX_BEATS } else { MAX_MS };
        let unit = |v: f32| v.is_finite() && (0.0..=1.0).contains(&v);
        let n = self.points.len();
        unit(self.start)
            && (1..=CORNERS + FREE_POINTS).contains(&n)
            && self.points.iter().all(|p| {
                p.time.is_finite()
                    && (0.0..=longest).contains(&p.time)
                    && unit(p.level)
                    && p.tension.is_finite()
                    && (-1.0..=1.0).contains(&p.tension)
            })
            && self.sustain.is_none_or(|s| usize::from(s) < n)
            && self
                .loop_start
                .is_none_or(|l| self.sustain.is_some_and(|s| l <= s) && usize::from(l) < n)
    }
}

impl Envelope {
    /// Whether every number keeps its bounds.
    pub fn is_sound(&self) -> bool {
        let within = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
        within(self.depth, -1.0, 1.0)
            && within(self.morph, 0.0, 1.0)
            && within(self.velocity, 0.0, 1.0)
            && within(self.key, -1.0, 1.0)
            && within(self.scale, 0.25, 4.0)
            && self.a.is_sound(self.sync)
            && self.b.is_sound(self.sync)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_envelope_starts_bypassed_and_sound() {
        let e = PartEnvelopes::default();
        assert!(!e.any_on());
        assert!(e.is_sound());
        assert_eq!(e.amp.a.points.len(), CORNERS);
    }

    #[test]
    fn a_shape_out_of_bounds_is_refused() {
        let mut e = PartEnvelopes::default();
        e.pitch.a.points[1].level = 1.5;
        assert!(!e.is_sound());
        let mut e = PartEnvelopes::default();
        e.amp.a.points = vec![e.amp.a.points[0]; CORNERS + FREE_POINTS + 1];
        assert!(!e.is_sound());
        let mut e = PartEnvelopes::default();
        e.filter.a.loop_start = Some(4);
        assert!(!e.is_sound(), "a loop must start at or before the sustain");
        let mut e = PartEnvelopes::default();
        e.pan.sync = true;
        e.pan.a.points[4].time = 300.0;
        assert!(
            !e.is_sound(),
            "300 beats is past a tempo-locked segment's bound"
        );
    }

    #[test]
    fn a_missing_field_is_its_default() {
        let e: Envelope = serde_json::from_str(r#"{"on":true}"#).unwrap();
        assert!(e.on);
        assert_eq!(e.scale, 1.0);
        assert_eq!(e.a, EnvShape::default());
    }
}
