//! ⛔⛔ **FREALLY HANDSCORE'S ENVELOPES, MERGED** — TASK-378 (Handscore's PRD
//! FR-090, its TASK-352). What `Wavelyne Modelled Synth`'s four envelopes run on.
//!
//! A shape is DAHDSR's corners plus up to [`FREE_POINTS`] free breakpoints —
//! [`MAX_POINTS`] in all — each segment with its own curve (a bow by tension,
//! an S-curve or a step); a hold point, and a loop back from it while the key
//! is down (forward or ping-pong); times in milliseconds or locked to the
//! tempo; velocity and key tracking; retrigger, legato or a restart each bar; a
//! time scale; and an A/B morph between two shapes.
//!
//! ▶ **The runtime is Handscore's, ported line for line** —
//! `plugin/src/envelope.rs` at `7949472`, its model `core/src/envelope.rs`
//! (already in Wavelyne as `wavelyne_score::envelope`). Its tests came with
//! it, and they are Handscore's own answers.
//!
//! ## ⚠ What changed on the way in, and why
//!
//! - ⛔ **A shape holds its points in a fixed array, never a `Vec`.** Handscore
//!   built a strip's envelopes off the audio thread and handed them over boxed;
//!   an `Wavelyne Modelled Synth` resolves its shapes from its own controls, and a shape that
//!   is `Copy` can be written while the callback holds the old one without an
//!   allocator anywhere near it.
//! - ⛔ **Times are milliseconds, always; the tempo lock reads them at 120
//!   BPM.** Handscore stored a locked envelope's times in beats and converted
//!   the shape when the lock was switched — a gesture in its editor. Here the
//!   lock is a CONTROL, so it can be automated, and an automated switch cannot
//!   rewrite a shape. So a locked envelope reads each millisecond as a 500th of
//!   a beat ([`LOCK_MS_PER_BEAT`]): at 120 BPM locked and unlocked are the same
//!   sound, and at any other tempo the locked one follows it. ⚠ The editor
//!   shows a locked shape's times in beats, which are those milliseconds over
//!   500.
//! - The Granular envelope stays behind: Wavelyne's Granular is a device
//!   after the instrument (`Wavelyne Granular Wash`), and a device cannot hear a voice.
//!
//! ⛔ **Allocation free and deterministic**: an [`EnvRun`] holds numbers and
//! borrows its shape, and nothing here draws a random number.

/// The free breakpoints a shape may add to DAHDSR's corners.
pub const FREE_POINTS: usize = 16;
/// DAHDSR's corners: the delay's end, the attack's peak, the hold's end, the
/// decay's level (the sustain) and the release's end.
pub const CORNERS: usize = 5;
/// The most points a shape has.
pub const MAX_POINTS: usize = CORNERS + FREE_POINTS;
/// The longest a segment may be: a minute (120 beats tempo-locked).
pub const MAX_MS: f32 = 60_000.0;
/// ⛔ **How many milliseconds a tempo-locked envelope reads as one beat** —
/// a beat at 120 BPM. See the module note.
pub const LOCK_MS_PER_BEAT: f32 = 500.0;

/// How a segment bends on its way to its point. ⚠ Spelled across the seam as
/// Handscore's `Bend` is (camelCase) — see [`encode_drawn`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Bend {
    /// Bowed by the point's tension: −1 fast then slow, 0 straight, 1 slow
    /// then fast.
    #[default]
    Tension,
    /// Eased at both ends, steeper as the tension grows.
    SCurve,
    /// Held at where it was, then a jump at the segment's end.
    Step,
}

/// One breakpoint: the segment's length to it, its level, and how the segment
/// bends. ⚠ Spelled across the seam as Handscore's `EnvPoint` is.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    /// Milliseconds.
    pub time: f32,
    /// 0 to 1.
    pub level: f32,
    /// −1 to 1.
    pub tension: f32,
    /// How the segment to it bends.
    pub bend: Bend,
}

impl Point {
    /// A straight segment of `time` ms to `level`.
    #[must_use]
    pub const fn new(time: f32, level: f32) -> Self {
        Self {
            time,
            level,
            tension: 0.0,
            bend: Bend::Tension,
        }
    }
}

/// How a held key loops its envelope. ⚠ Spelled across the seam as
/// Handscore's `LoopMode` is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LoopMode {
    /// Held at the hold point.
    #[default]
    Off,
    /// Back to the loop's start and on again.
    Forward,
    /// Back and forth between the loop's start and the hold point.
    PingPong,
}

/// When a voice's envelope starts again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trigger {
    /// Every note from the top.
    #[default]
    Retrigger,
    /// A note struck while another is held goes on from where the held one is.
    Legato,
    /// From the top at each bar line, on every key still down.
    Bar,
}

impl Trigger {
    /// The trigger a selector's index names.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Legato,
            2 => Self::Bar,
            _ => Self::Retrigger,
        }
    }
}

/// ⛔ **A shape**: from `start`, each point in turn; held at `sustain` while
/// the key is down (or a one-shot without one); looping from `loop_start` back
/// to the sustain while held.
///
/// ⚠ `Copy`, with its points in a fixed array — see the module note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// Where it starts, 0 to 1.
    pub start: f32,
    points: [Point; MAX_POINTS],
    count: u8,
    /// The index of the point held while the key is down.
    pub sustain: Option<u8>,
    /// The index the held loop goes back to (at or before the sustain).
    pub loop_start: Option<u8>,
    /// How it loops.
    pub loop_mode: LoopMode,
}

impl Default for Shape {
    fn default() -> Self {
        Starting::Init.shape()
    }
}

impl Shape {
    /// ⛔ **DAHDSR as a shape**: delay, attack, hold, decay to `sustain`,
    /// release — in milliseconds.
    #[must_use]
    pub fn dahdsr(
        delay: f32,
        attack: f32,
        hold: f32,
        decay: f32,
        sustain: f32,
        release: f32,
    ) -> Self {
        let mut points = [Point::new(0.0, 0.0); MAX_POINTS];
        points[..CORNERS].copy_from_slice(&[
            Point::new(delay, 0.0),
            Point::new(attack, 1.0),
            Point::new(hold, 1.0),
            Point::new(decay, sustain),
            Point::new(release, 0.0),
        ]);
        Self {
            start: 0.0,
            points,
            count: 5,
            sustain: Some(3),
            loop_start: None,
            loop_mode: LoopMode::Off,
        }
    }

    /// ⛔ **A shape from a list of points, or `None` if it is not sound** —
    /// the door a drawn shape comes through (an untrusted project file, a room
    /// peer), checked by [`Self::is_sound`] before it is ever run.
    #[must_use]
    pub fn from_points(
        start: f32,
        list: &[Point],
        sustain: Option<u8>,
        loop_start: Option<u8>,
        loop_mode: LoopMode,
    ) -> Option<Self> {
        if list.is_empty() || list.len() > MAX_POINTS {
            return None;
        }
        let mut points = [Point::new(0.0, 0.0); MAX_POINTS];
        points[..list.len()].copy_from_slice(list);
        #[allow(clippy::cast_possible_truncation)]
        let shape = Self {
            start,
            points,
            count: list.len() as u8,
            sustain,
            loop_start,
            loop_mode,
        };
        shape.is_sound().then_some(shape)
    }

    /// Its points, in order.
    #[must_use]
    pub fn points(&self) -> &[Point] {
        &self.points[..usize::from(self.count)]
    }

    /// The same shape with every point's bend `bend` (the Gate's steps).
    #[must_use]
    fn bent_all(mut self, bend: Bend) -> Self {
        for point in &mut self.points[..usize::from(self.count)] {
            point.bend = bend;
        }
        self
    }

    /// ⛔ **Whether every number keeps its bounds** — Handscore's
    /// `EnvShape::is_sound`, the one rule a shape from outside must pass.
    #[must_use]
    pub fn is_sound(&self) -> bool {
        let unit = |v: f32| v.is_finite() && (0.0..=1.0).contains(&v);
        let n = self.points().len();
        unit(self.start)
            && (1..=MAX_POINTS).contains(&n)
            && self.points().iter().all(|p| {
                p.time.is_finite()
                    && (0.0..=MAX_MS).contains(&p.time)
                    && unit(p.level)
                    && p.tension.is_finite()
                    && (-1.0..=1.0).contains(&p.tension)
            })
            && self.sustain.is_none_or(|s| usize::from(s) < n)
            && self
                .loop_start
                .is_none_or(|l| self.sustain.is_some_and(|s| l <= s) && usize::from(l) < n)
    }

    /// Its whole length, in milliseconds, run straight through.
    #[must_use]
    pub fn length(&self) -> f32 {
        self.points().iter().map(|p| p.time).sum()
    }
}

/// ⛔⛔ **THE STARTING SHAPES — the presets a `Shape` selector offers.**
///
/// ▶ Handscore's editor's own (`src/lib/envelope.ts`'s `STARTING`), with
/// `Init`, the shape every envelope starts from, first. ⚠ The order is the
/// selector's and a saved project stores the index: append, never reorder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Starting {
    /// DAHDSR at 5 / 200 / 0.7 / 300 ms — Handscore's bypassed envelope.
    Init,
    /// A pluck: straight up, down to nothing in 180 ms.
    Pluck,
    /// A pad: 600 ms up, 0.8 held, 1.5 s release.
    Pad,
    /// A swell: 1.8 s up and held there.
    Swell,
    /// A gate: every corner a step.
    Gate,
    /// A bounce: a ping-pong loop from the peak to the sustain while held.
    Bounce,
}

impl Starting {
    /// Every starting shape, in the selector's order.
    pub const ALL: [Self; 6] = [
        Self::Init,
        Self::Pluck,
        Self::Pad,
        Self::Swell,
        Self::Gate,
        Self::Bounce,
    ];

    /// The selector's labels, in [`Self::ALL`]'s order.
    pub const NAMES: [&'static str; 6] = ["Init", "Pluck", "Pad", "Swell", "Gate", "Bounce"];

    /// The one at a selector's `index`, or `None` past the end.
    #[must_use]
    pub fn at(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    /// ⛔ Its shape — Handscore's numbers.
    #[must_use]
    pub fn shape(self) -> Shape {
        match self {
            Self::Init => Shape::dahdsr(0.0, 5.0, 0.0, 200.0, 0.7, 300.0),
            Self::Pluck => Shape::dahdsr(0.0, 2.0, 0.0, 180.0, 0.0, 120.0),
            Self::Pad => Shape::dahdsr(0.0, 600.0, 0.0, 900.0, 0.8, 1500.0),
            Self::Swell => Shape::dahdsr(0.0, 1800.0, 200.0, 400.0, 1.0, 600.0),
            Self::Gate => Shape::dahdsr(0.0, 0.0, 0.0, 0.0, 1.0, 0.0).bent_all(Bend::Step),
            Self::Bounce => {
                let mut shape = Shape::dahdsr(0.0, 10.0, 0.0, 160.0, 0.3, 200.0);
                shape.loop_start = Some(1);
                shape.loop_mode = LoopMode::PingPong;
                shape
            }
        }
    }
}

/// ⛔ **One envelope**: bypassed (`on` false) or its shapes, depth and how
/// they are played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Envelope {
    /// Whether it shapes anything.
    pub on: bool,
    /// −1 to 1: how far it moves its target, and which way (the amp's is its
    /// level, and its sign is ignored).
    pub depth: f32,
    /// The A shape.
    pub a: Shape,
    /// The B shape.
    pub b: Shape,
    /// 0 (A) to 1 (B).
    pub morph: f32,
    /// Times follow the tempo — see [`LOCK_MS_PER_BEAT`].
    pub sync: bool,
    /// 0 to 1: how much a softer note is a lower envelope.
    pub velocity: f32,
    /// −1 to 1: how much a higher note is a faster envelope (C4 the centre).
    pub key: f32,
    /// When it starts again.
    pub trigger: Trigger,
    /// 0.25 to 4: every time stretched or squeezed.
    pub scale: f32,
}

impl Default for Envelope {
    fn default() -> Self {
        Self {
            on: false,
            depth: 1.0,
            a: Shape::default(),
            b: Shape::default(),
            morph: 0.0,
            sync: false,
            velocity: 0.0,
            key: 0.0,
            trigger: Trigger::Retrigger,
            scale: 1.0,
        }
    }
}

/// What a voice's note gives its envelopes.
#[derive(Clone, Copy, Debug)]
pub struct Strike {
    /// The note.
    pub note: u8,
    /// 0 to 1.
    pub velocity: f32,
    /// Samples a second.
    pub sample_rate: f32,
    /// The tempo at the strike (tempo-locked times).
    pub bpm: f64,
}

/// The curve a tension (−1 to 1) bends a segment along: [`bent`]'s `curve`.
#[must_use]
pub fn tension_curve(tension: f32) -> f32 {
    16f32.powf(tension.clamp(-1.0, 1.0))
}

/// How far along a segment `x` (0 to 1) is, bent as `point` says — `curve` its
/// tension's [`tension_curve`], worked out once a segment, not every sample.
#[must_use]
pub fn bent(point: &Point, curve: f32, x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    match point.bend {
        Bend::Step => {
            if x >= 1.0 {
                1.0
            } else {
                0.0
            }
        }
        Bend::Tension => {
            // A rational curve: straight at 0, slow-then-fast toward 1,
            // fast-then-slow toward −1 — no `powf` per sample.
            x / (x + curve * (1.0 - x))
        }
        Bend::SCurve => {
            let s = x * x * (3.0 - 2.0 * x);
            let a = (point.tension.clamp(-1.0, 1.0) + 1.0) * 0.5;
            x + (s - x) * a
        }
    }
}

/// One shape as a voice runs it.
#[derive(Clone, Copy, Debug, Default)]
struct ShapeRun {
    /// The segment being run: the index of the point it goes to (the end past
    /// the last).
    seg: usize,
    /// Samples into it, and its length. ⚠ Counted whole: an `f32` stops
    /// counting at 2^24 samples, and a minute's segment at 96 kHz scaled by 4
    /// is longer than that.
    t: u64,
    len: f32,
    /// The level it started from, and where it is now.
    from: f32,
    value: f32,
    /// Going back through the loop (ping-pong).
    back: bool,
    /// The segment's [`tension_curve`], and the tension it is for: worked out
    /// as a segment of another tension starts, and again only if its point is
    /// moved while it runs.
    curve: f32,
    curve_for: Option<f32>,
}

/// Each segment's length in samples, for this strike.
struct Pace {
    /// Samples a millisecond (tempo-locked, a 500th of a beat), times the
    /// scale and key tracking.
    per_unit: f32,
}

impl ShapeRun {
    fn start(shape: &Shape, pace: &Pace) -> Self {
        let mut run = Self {
            seg: 0,
            t: 0,
            len: 0.0,
            from: shape.start,
            value: shape.start,
            back: false,
            curve: 1.0,
            curve_for: None,
        };
        run.enter(shape, pace, 0);
        run
    }

    /// Into segment `seg`, from where it is.
    fn enter(&mut self, shape: &Shape, pace: &Pace, seg: usize) {
        self.seg = seg;
        self.t = 0;
        self.from = self.value;
        self.len = shape
            .points()
            .get(seg)
            .map_or(0.0, |p| (p.time * pace.per_unit).max(0.0));
    }

    /// The level a segment goes to: its point's, or, run back, the point
    /// before it.
    fn target(&self, shape: &Shape) -> f32 {
        let point = |i: usize| shape.points().get(i).map_or(0.0, |p| p.level);
        if self.back {
            if self.seg == 0 {
                shape.start
            } else {
                point(self.seg - 1)
            }
        } else {
            point(self.seg)
        }
    }

    fn step(&mut self, shape: &Shape, pace: &Pace, held: bool) -> f32 {
        let n = shape.points().len();
        if self.seg >= n {
            return self.value;
        }
        let point = shape.points()[self.seg];
        // Exact below 2^24 samples, as an `f32` count was; past it, within a
        // sample.
        #[allow(clippy::cast_precision_loss)]
        let (t, at_end) = (self.t as f32, self.t as f64 >= f64::from(self.len));
        if self.len <= 0.0 || at_end {
            self.value = self.target(shape);
            self.finish(shape, pace, held);
        } else {
            let x = t / self.len;
            if self.curve_for != Some(point.tension) {
                self.curve = tension_curve(point.tension);
                self.curve_for = Some(point.tension);
            }
            self.value = self.from + (self.target(shape) - self.from) * bent(&point, self.curve, x);
            self.t += 1;
        }
        self.value
    }

    /// A segment done: on to the next, held at the sustain, or round the loop.
    fn finish(&mut self, shape: &Shape, pace: &Pace, held: bool) {
        let at = self.seg;
        let sustain = shape.sustain.map(usize::from);
        if held && sustain == Some(at) && !self.back {
            match (shape.loop_start.map(usize::from), shape.loop_mode) {
                (Some(start), LoopMode::Forward) if start < at => {
                    self.enter(shape, pace, start + 1);
                }
                (Some(start), LoopMode::PingPong) if start < at => {
                    self.back = true;
                    self.enter(shape, pace, at);
                }
                // Held: it stays at the sustain's level until the key is let
                // go.
                _ => self.len = 0.0,
            }
            if self.len == 0.0 && sustain == Some(self.seg) {
                // Still at the sustain, held there: `t` past `len` keeps it.
                self.t = 1;
            }
            return;
        }
        if self.back {
            let start = shape.loop_start.map_or(0, usize::from);
            if at <= start + 1 {
                // Back at the loop's start: forward again.
                self.back = false;
                self.enter(shape, pace, start + 1);
            } else {
                self.enter(shape, pace, at - 1);
            }
            return;
        }
        self.enter(shape, pace, at + 1);
    }

    /// The key let go: on from where it is into the segment after the sustain.
    fn release(&mut self, shape: &Shape, pace: &Pace) {
        if let Some(sustain) = shape.sustain.map(usize::from) {
            if self.seg <= sustain || self.back {
                self.back = false;
                self.enter(shape, pace, sustain + 1);
            }
        }
    }

    fn done(&self, shape: &Shape) -> bool {
        self.seg >= shape.points().len()
    }
}

/// ⛔ **One envelope as one voice runs it.**
#[derive(Clone, Copy, Debug)]
pub struct EnvRun {
    a: ShapeRun,
    b: ShapeRun,
    pace: f32,
    level: f32,
    held: bool,
}

impl EnvRun {
    /// From the top, for `strike`.
    #[must_use]
    pub fn start(env: &Envelope, strike: &Strike) -> Self {
        let pace = Self::pace(env, strike);
        let p = Pace { per_unit: pace };
        Self {
            a: ShapeRun::start(&env.a, &p),
            b: ShapeRun::start(&env.b, &p),
            pace,
            level: 1.0 - env.velocity.clamp(0.0, 1.0) * (1.0 - strike.velocity.clamp(0.0, 1.0)),
            held: true,
        }
    }

    /// Going on from `other` (legato): its place in the shapes, this note's
    /// pace and level.
    #[must_use]
    pub fn legato(env: &Envelope, strike: &Strike, other: &Self) -> Self {
        let mut run = Self::start(env, strike);
        run.a = other.a;
        run.b = other.b;
        run
    }

    /// Samples a millisecond (a 500th of a beat tempo-locked) for this strike.
    fn pace(env: &Envelope, strike: &Strike) -> f32 {
        let unit = if env.sync {
            #[allow(clippy::cast_possible_truncation)]
            let beat = (60.0 / strike.bpm.clamp(1.0, 999.0)) as f32;
            beat * strike.sample_rate / LOCK_MS_PER_BEAT
        } else {
            strike.sample_rate / 1000.0
        };
        let key = 2f32.powf(-env.key.clamp(-1.0, 1.0) * (f32::from(strike.note) - 60.0) / 12.0);
        unit * env.scale.clamp(0.25, 4.0) * key
    }

    /// **Audio thread.** The next sample's value, 0 to 1 (before the depth).
    pub fn step(&mut self, env: &Envelope) -> f32 {
        let p = Pace {
            per_unit: self.pace,
        };
        let a = self.a.step(&env.a, &p, self.held);
        let morph = env.morph.clamp(0.0, 1.0);
        let value = if morph > 0.0 {
            let b = self.b.step(&env.b, &p, self.held);
            a + (b - a) * morph
        } else {
            a
        };
        value * self.level
    }

    /// The key let go.
    pub fn release(&mut self, env: &Envelope) {
        self.release_by(env, 1.0);
    }

    /// ⛔ **The key let go, its release `stretch` times as long** — TASK-437T, a note-off's
    /// velocity (`crate::device::release_stretch`). ⚠ Every segment from here on is paced
    /// by it; at exactly 1.0 the pace is not touched, so it is [`Self::release`] to the bit.
    pub fn release_by(&mut self, env: &Envelope, stretch: f32) {
        if !self.held {
            return;
        }
        if stretch.is_finite() && stretch > 0.0 && stretch != 1.0 {
            self.pace *= stretch;
        }
        self.held = false;
        let p = Pace {
            per_unit: self.pace,
        };
        self.a.release(&env.a, &p);
        self.b.release(&env.b, &p);
    }

    /// Run its course: every segment done.
    #[must_use]
    pub fn done(&self, env: &Envelope) -> bool {
        self.a.done(&env.a) && (env.morph <= 0.0 || self.b.done(&env.b))
    }
}

/// ⛔⛔ **WHAT A FACE DRAWS — THE ENVELOPE RUN, NOT DRAWN.**
///
/// ▶ A note at full velocity on middle C, at 120 BPM, held until its shapes
/// have reached their hold points and a little past, then let go, run through
/// [`EnvRun`] itself at a thousand steps a second and read at `points` even
/// moments. ⚠ So what the panel shows is what a voice does, loops and morph
/// included — the rule `curve_db_at` keeps for an EQ.
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    /// How long the trace runs, in seconds.
    pub seconds: f64,
    /// When the key was let go, in seconds.
    pub released: f64,
    /// The levels, 0 to 1, at `points` even moments from 0 to `seconds`.
    pub levels: Vec<f64>,
}

/// The longest a trace runs, in seconds, however long the shapes are.
const TRACE_MAX_SECONDS: f32 = 12.0;

/// ⛔ **The trace of `env`** — off the audio thread (it allocates its levels).
#[must_use]
pub fn trace(env: &Envelope, points: usize) -> Trace {
    const RATE: f32 = 1_000.0;
    let strike = Strike {
        note: 60,
        velocity: 1.0,
        sample_rate: RATE,
        bpm: 120.0,
    };
    let scale = env.scale.clamp(0.25, 4.0);
    // ⚠ Held to the later hold point of the two shapes, and a quarter-second
    // past it so a loop shows itself; then the longer release.
    let times = |shape: &Shape| -> (f32, f32) {
        let points = shape.points();
        let (held, after) =
            points.split_at(shape.sustain.map_or(points.len(), |s| usize::from(s) + 1));
        (
            held.iter().map(|p| p.time).sum(),
            after.iter().map(|p| p.time).sum(),
        )
    };
    let ((hold_a, after_a), (hold_b, after_b)) = (times(&env.a), times(&env.b));
    let held_ms = (hold_a.max(hold_b) + 250.0) * scale;
    let tail_ms = after_a.max(after_b) * scale + 50.0;
    let seconds = ((held_ms + tail_ms) / 1_000.0).min(TRACE_MAX_SECONDS);
    let released = (held_ms / 1_000.0).min(seconds);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = ((seconds * RATE) as usize).max(1);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let release_at = (released * RATE) as usize;
    let mut run = EnvRun::start(env, &strike);
    let mut values = Vec::with_capacity(steps);
    for step in 0..steps {
        if step == release_at {
            run.release(env);
        }
        values.push(run.step(env));
    }
    let points = points.max(2);
    #[allow(clippy::cast_precision_loss)]
    let levels = (0..points)
        .map(|i| {
            let at = i * (steps - 1) / (points - 1);
            f64::from(values[at])
        })
        .collect();
    Trace {
        seconds: f64::from(seconds),
        released: f64::from(released),
        levels,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Drawn shapes — what an `Wavelyne Modelled Synth` keeps beside its controls (TASK-378, stage 2)
// ─────────────────────────────────────────────────────────────────────────────

/// How many envelopes an instrument carries: Volume, Filter, Pitch and Pan.
pub const ENVELOPES: usize = 4;

/// ⛔ **A `Shape` control's last choice: the shape drawn by hand** — after the
/// starting shapes, so their indices never move.
pub const DRAWN: usize = Starting::ALL.len();

/// ⛔ **Their names across the seam**, in that order — the keys the drawn block
/// is written under and `score:envelope.kind` translates.
pub const KINDS: [&str; ENVELOPES] = ["amp", "filter", "pitch", "pan"];

/// ⛔ **The longest drawn block a device will read** — 64 KiB. Four envelopes,
/// two shapes each, of 21 points in plain JSON fit in under 20 KiB; a length
/// past this is refused before it is parsed, because the block arrives from a
/// `.wavelyne` file or a room peer.
pub const MAX_STATE_BYTES: usize = 64 * 1024;

/// ⛔ **The drawn shapes**: per envelope, the A shape and the B shape, either
/// of which may be none (that side plays a starting shape).
pub type Drawn = [[Option<Shape>; 2]; ENVELOPES];

/// The block's version. ⚠ A newer one is refused rather than half-read.
const STATE_VERSION: u32 = 1;

/// ⛔ **One shape as the block writes it** — exactly Handscore's `EnvShape`
/// (and `wavelyne_score::envelope::EnvShape`), so the editor that came with
/// it reads and writes it unchanged. ⚠ Times in milliseconds always — see the
/// module note on the tempo lock. Its points and loop are the runtime's own
/// [`Point`] and [`LoopMode`], which are spelled as Handscore's.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ShapeJson {
    start: f32,
    points: Vec<Point>,
    sustain: Option<u8>,
    loop_start: Option<u8>,
    #[serde(default)]
    loop_mode: LoopMode,
}

/// One envelope's two sides.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct SidesJson {
    a: Option<ShapeJson>,
    b: Option<ShapeJson>,
}

/// The four envelopes, by name.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct DrawnJson {
    amp: SidesJson,
    filter: SidesJson,
    pitch: SidesJson,
    pan: SidesJson,
}

/// ⛔ **The whole block.**
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct StateJson {
    version: u32,
    drawn: DrawnJson,
}

impl ShapeJson {
    fn of(shape: &Shape) -> Self {
        Self {
            start: shape.start,
            points: shape.points().to_vec(),
            sustain: shape.sustain,
            loop_start: shape.loop_start,
            loop_mode: shape.loop_mode,
        }
    }

    /// ⛔ The shape, or `None` when it is not sound — [`Shape::from_points`],
    /// which refuses too many points as well.
    fn shape(&self) -> Option<Shape> {
        Shape::from_points(
            self.start,
            &self.points,
            self.sustain,
            self.loop_start,
            self.loop_mode,
        )
    }
}

/// ⛔⛔ **READ A DRAWN BLOCK — WHOLE, OR NOT AT ALL.**
///
/// ▶ An empty block is no drawn shapes. Anything else must be this version's
/// JSON, under [`MAX_STATE_BYTES`], with every shape in it sound
/// ([`Shape::is_sound`]); otherwise `None`, and the caller keeps what it had.
/// ⛔ One bad shape refuses the block, rather than playing the rest: a
/// half-applied file is a sound nobody saved.
#[must_use]
pub fn decode_drawn(bytes: &[u8]) -> Option<Drawn> {
    if bytes.is_empty() {
        return Some([[None; 2]; ENVELOPES]);
    }
    if bytes.len() > MAX_STATE_BYTES {
        return None;
    }
    let state: StateJson = serde_json::from_slice(bytes).ok()?;
    if state.version != STATE_VERSION {
        return None;
    }
    let mut drawn: Drawn = [[None; 2]; ENVELOPES];
    let sides = [
        &state.drawn.amp,
        &state.drawn.filter,
        &state.drawn.pitch,
        &state.drawn.pan,
    ];
    for (slot, sides) in drawn.iter_mut().zip(sides) {
        for (side, held) in slot.iter_mut().zip([&sides.a, &sides.b]) {
            if let Some(json) = held {
                *side = Some(json.shape()?);
            }
        }
    }
    Some(drawn)
}

/// ⛔ **Write a drawn block** — what [`decode_drawn`] reads back, exactly.
/// ⚠ No drawn shape at all is the empty block, which is what a device that was
/// never drawn on holds.
#[must_use]
pub fn encode_drawn(drawn: &Drawn) -> Vec<u8> {
    if drawn.iter().flatten().all(Option::is_none) {
        return Vec::new();
    }
    let sides = |k: usize| SidesJson {
        a: drawn[k][0].as_ref().map(ShapeJson::of),
        b: drawn[k][1].as_ref().map(ShapeJson::of),
    };
    let state = StateJson {
        version: STATE_VERSION,
        drawn: DrawnJson {
            amp: sides(0),
            filter: sides(1),
            pitch: sides(2),
            pan: sides(3),
        },
    };
    serde_json::to_vec(&state).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 1000.0; // a sample a millisecond: lengths read as samples

    fn strike(note: u8, velocity: f32) -> Strike {
        Strike {
            note,
            velocity,
            sample_rate: RATE,
            bpm: 120.0,
        }
    }

    fn on(shape: Shape) -> Envelope {
        Envelope {
            on: true,
            a: shape,
            b: shape,
            ..Envelope::default()
        }
    }

    /// `n` samples, the key let go after `held`.
    fn run(env: &Envelope, s: &Strike, held: usize, n: usize) -> Vec<f32> {
        let mut r = EnvRun::start(env, s);
        (0..n)
            .map(|i| {
                if i == held {
                    r.release(env);
                }
                r.step(env)
            })
            .collect()
    }

    #[test]
    fn dahdsr_runs_its_corners_and_holds_the_sustain() {
        let env = on(Shape::dahdsr(10.0, 20.0, 10.0, 40.0, 0.5, 30.0));
        let v = run(&env, &strike(60, 1.0), 200, 260);
        assert_eq!(v[5], 0.0, "the delay");
        assert!(
            (v[20] - 0.5).abs() < 0.06,
            "halfway up the attack: {}",
            v[20]
        );
        assert!((v[35] - 1.0).abs() < 1e-6, "the hold");
        assert!((v[150] - 0.5).abs() < 1e-6, "the sustain held");
        assert!(v[215] < 0.5 && v[215] > 0.0, "releasing");
        assert_eq!(v[259], 0.0, "released");
    }

    #[test]
    fn each_bend_shapes_its_segment() {
        let x = 0.25;
        let point = |bend, tension| Point {
            time: 1.0,
            level: 1.0,
            tension,
            bend,
        };
        let bent = |p: &Point, x: f32| bent(p, tension_curve(p.tension), x);
        assert!(
            (bent(&point(Bend::Tension, 0.0), x) - x).abs() < 1e-6,
            "straight"
        );
        assert!(bent(&point(Bend::Tension, 1.0), x) < x, "slow then fast");
        assert!(bent(&point(Bend::Tension, -1.0), x) > x, "fast then slow");
        assert!(
            bent(&point(Bend::SCurve, 1.0), x) < x && bent(&point(Bend::SCurve, 1.0), 0.75) > 0.75
        );
        assert_eq!(bent(&point(Bend::Step, 0.0), 0.99), 0.0);
        assert_eq!(bent(&point(Bend::Step, 0.0), 1.0), 1.0);
    }

    #[test]
    fn a_held_loop_goes_round_forward_and_back_and_forth() {
        let mut shape = Shape::dahdsr(0.0, 10.0, 0.0, 10.0, 0.2, 10.0);
        shape.loop_start = Some(1); // from the peak to the sustain, round and round
        shape.loop_mode = LoopMode::Forward;
        let forward = run(&on(shape), &strike(60, 1.0), 1000, 120);
        let peaks = forward
            .windows(2)
            .filter(|w| w[0] < 0.25 && w[1] > 0.25)
            .count();
        assert!(peaks >= 3, "it rises again each time round: {peaks}");
        shape.loop_mode = LoopMode::PingPong;
        let pong = run(&on(shape), &strike(60, 1.0), 1000, 120);
        assert!(pong[60..].iter().any(|v| *v > 0.9) && pong[60..].iter().any(|v| *v < 0.3));
        assert!(
            pong.windows(2).all(|w| (w[1] - w[0]).abs() < 0.2),
            "back and forth, no jump"
        );
    }

    #[test]
    fn tempo_locked_times_follow_the_tempo_from_their_beat_at_120() {
        // ⚠ Wavelyne's lock (see the module note): 500 ms is a beat.
        let mut env = on(Shape::dahdsr(0.0, 500.0, 0.0, 0.0, 1.0, 0.0)); // a beat's attack
        env.sync = true;
        let mut s = strike(60, 1.0);
        s.bpm = 60.0; // a beat a second: 1000 samples here
        let v = run(&env, &s, 5000, 1100);
        assert!((v[500] - 0.5).abs() < 0.01, "{}", v[500]);
        s.bpm = 120.0;
        let v = run(&env, &s, 5000, 1100);
        assert!((v[250] - 0.5).abs() < 0.01, "{}", v[250]);
        // And at 120 BPM, locked is unlocked.
        env.sync = false;
        let free = run(&env, &s, 5000, 1100);
        assert_eq!(v, free);
    }

    #[test]
    fn velocity_lowers_and_key_quickens() {
        let mut env = on(Shape::dahdsr(0.0, 100.0, 0.0, 0.0, 1.0, 0.0));
        env.velocity = 1.0;
        let soft = run(&env, &strike(60, 0.5), 5000, 300);
        assert!(
            (soft[200] - 0.5).abs() < 1e-6,
            "half the velocity, half the level"
        );
        env.velocity = 0.0;
        env.key = 1.0;
        let high = run(&env, &strike(72, 1.0), 5000, 300);
        assert!(
            (high[60] - 1.0).abs() < 1e-6,
            "an octave up, twice as fast: {}",
            high[60]
        );
        let low = run(&env, &strike(48, 1.0), 5000, 300);
        assert!(
            (low[100] - 0.5).abs() < 0.01,
            "an octave down, half as fast: {}",
            low[100]
        );
    }

    #[test]
    fn the_scale_stretches_and_the_morph_blends() {
        let mut env = on(Shape::dahdsr(0.0, 100.0, 0.0, 0.0, 1.0, 0.0));
        env.scale = 2.0;
        let slow = run(&env, &strike(60, 1.0), 5000, 300);
        assert!((slow[100] - 0.5).abs() < 0.01, "{}", slow[100]);
        env.scale = 1.0;
        let mut silent = Shape::dahdsr(0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        silent.points[1].level = 0.0; // B stays at nothing
        env.b = silent;
        env.morph = 0.5;
        let half = run(&env, &strike(60, 1.0), 5000, 300);
        assert!(
            (half[200] - 0.5).abs() < 1e-6,
            "halfway between A (1) and B (0)"
        );
    }

    #[test]
    fn legato_goes_on_from_the_held_note() {
        let mut env = on(Shape::dahdsr(0.0, 100.0, 0.0, 0.0, 1.0, 0.0));
        env.trigger = Trigger::Legato;
        let s = strike(60, 1.0);
        let mut first = EnvRun::start(&env, &s);
        for _ in 0..50 {
            first.step(&env);
        }
        let mut second = EnvRun::legato(&env, &s, &first);
        let fresh = EnvRun::start(&env, &s).step(&env);
        let goes_on = second.step(&env);
        assert!(goes_on > 0.45 && fresh < 0.05, "{goes_on} {fresh}");
    }

    /// ⛔ Handscore's D10: a segment longer than 2^24 samples — a minute's
    /// attack at 96 kHz, every time scaled by 4 — runs its course.
    #[test]
    fn a_segment_past_two_to_the_24_samples_still_ends() {
        let mut env = on(Shape::dahdsr(0.0, 60_000.0, 0.0, 0.0, 0.25, 0.0));
        env.scale = 4.0;
        let s = Strike {
            sample_rate: 96_000.0,
            ..strike(60, 1.0)
        };
        let attack = 60_000 * 96 * 4;
        assert!(attack > 1 << 24);
        let mut r = EnvRun::start(&env, &s);
        let mut last = 0.0;
        for _ in 0..attack + 16 {
            last = r.step(&env);
        }
        assert_eq!(last, 0.25, "past the attack, on to the sustain");
    }

    #[test]
    fn released_mid_attack_it_falls_from_where_it_is() {
        let env = on(Shape::dahdsr(0.0, 100.0, 0.0, 10.0, 0.8, 100.0));
        let v = run(&env, &strike(60, 1.0), 50, 200);
        assert!(
            v[51] <= v[49] && v[51] > 0.4,
            "no jump to the sustain first: {} {}",
            v[49],
            v[51]
        );
        assert_eq!(v[199], 0.0);
    }

    /// ⛔ Wavelyne's own: every starting shape is sound, and each is what its
    /// name says.
    #[test]
    fn the_starting_shapes_are_sound_and_are_what_they_are_called() {
        assert_eq!(Starting::ALL.len(), Starting::NAMES.len());
        for (index, start) in Starting::ALL.iter().enumerate() {
            assert!(start.shape().is_sound(), "{}", Starting::NAMES[index]);
            assert_eq!(Starting::at(index), Some(*start));
        }
        let held = |s: Starting| run(&on(s.shape()), &strike(60, 1.0), 3000, 3200);
        assert_eq!(
            held(Starting::Pluck)[1000],
            0.0,
            "a pluck has died by a second"
        );
        assert!(
            (held(Starting::Pad)[2000] - 0.8).abs() < 1e-6,
            "a pad holds 0.8"
        );
        assert!(held(Starting::Swell)[900] < 0.6, "a swell is still rising");
        let gate = held(Starting::Gate);
        assert!(
            gate[1..3000].iter().all(|v| *v == 1.0) && gate[3001] == 0.0,
            "a gate opens and shuts"
        );
        let bounce = held(Starting::Bounce);
        let rises = bounce
            .windows(2)
            .filter(|w| w[0] < 0.6 && w[1] >= 0.6)
            .count();
        assert!(rises > 5, "a bounce goes round while held: {rises}");
    }

    /// ⛔ A shape from outside is refused unless every number keeps its bounds.
    #[test]
    fn a_shape_out_of_bounds_is_refused() {
        let good = [Point::new(10.0, 1.0), Point::new(100.0, 0.0)];
        assert!(Shape::from_points(0.0, &good, Some(0), None, LoopMode::Off).is_some());
        let mut loud = good;
        loud[0].level = 1.5;
        assert!(Shape::from_points(0.0, &loud, Some(0), None, LoopMode::Off).is_none());
        let mut long = good;
        long[1].time = MAX_MS * 2.0;
        assert!(Shape::from_points(0.0, &long, None, None, LoopMode::Off).is_none());
        let mut nan = good;
        nan[0].tension = f32::NAN;
        assert!(Shape::from_points(0.0, &nan, None, None, LoopMode::Off).is_none());
        assert!(
            Shape::from_points(0.0, &good, Some(2), None, LoopMode::Off).is_none(),
            "a hold past the end"
        );
        assert!(
            Shape::from_points(0.0, &good, Some(0), Some(1), LoopMode::Forward).is_none(),
            "a loop that starts after its hold"
        );
        assert!(Shape::from_points(0.0, &[], None, None, LoopMode::Off).is_none());
        assert!(
            Shape::from_points(0.0, &[good[0]; MAX_POINTS + 1], None, None, LoopMode::Off)
                .is_none()
        );
    }

    /// ⛔ The face's trace is the run: it rises, holds and is let go.
    #[test]
    fn a_trace_is_the_envelope_as_a_voice_runs_it() {
        let env = on(Starting::Pad.shape());
        let trace = trace(&env, 200);
        assert_eq!(trace.levels.len(), 200);
        assert!(trace.released > 1.5 && trace.seconds > trace.released);
        let peak = trace.levels.iter().copied().fold(0.0, f64::max);
        // ⚠ Read at 200 moments, it may fall a step either side of the peak.
        assert!((peak - 1.0).abs() < 1e-2, "it reaches the top: {peak}");
        assert!(trace.levels[0] < 0.01 && *trace.levels.last().unwrap_or(&1.0) < 0.05);
    }
    /// ⛔ **A drawn block round-trips, refuses what is not sound, and an empty
    /// one is no drawing** (stage 2).
    #[test]
    fn a_drawn_block_reads_back_whole_or_not_at_all() {
        let mut drawn: Drawn = [[None; 2]; ENVELOPES];
        let mut swung = Starting::Bounce.shape();
        swung.points[2].bend = Bend::SCurve;
        swung.points[2].tension = 0.4;
        drawn[1][0] = Some(swung);
        drawn[3][1] = Some(Starting::Gate.shape());
        let bytes = encode_drawn(&drawn);
        assert_eq!(decode_drawn(&bytes), Some(drawn), "the round trip");
        assert_eq!(decode_drawn(&[]), Some([[None; 2]; ENVELOPES]));
        assert!(encode_drawn(&[[None; 2]; ENVELOPES]).is_empty());
        // ⛔ Refused whole: a level out of bounds anywhere, a newer version,
        // not JSON, too long.
        let text = String::from_utf8(bytes).expect("utf-8");
        let loud = text.replacen("\"level\":1.0", "\"level\":3.0", 1);
        assert_ne!(loud, text, "the test changed nothing");
        assert_eq!(decode_drawn(loud.as_bytes()), None);
        assert_eq!(
            decode_drawn(text.replace("\"version\":1", "\"version\":2").as_bytes()),
            None
        );
        assert_eq!(decode_drawn(b"not a block"), None);
        assert_eq!(decode_drawn(&vec![b' '; MAX_STATE_BYTES + 1]), None);
    }
}
