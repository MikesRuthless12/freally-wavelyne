//! The transport: play, stop, record, locate, loop, tempo, metre, metronome.
//!
//! ⛔ **Ticks are the unit of truth and seconds are derived from the tempo map.**
//! That is a structural invariant, not a convention — Build Philosophy's
//! *"make the invariant structural, not checked"*. A clip stored in seconds
//! silently moves when a tempo point is edited, and then a test has to exist to
//! notice; a clip stored in ticks cannot move, because there is nothing to
//! drift from.
//!
//! ⛔ **The position is fixed-point, not `f64`.** A float position accumulates
//! rounding every block, and the error depends on how the blocks happened to be
//! divided — so two machines rendering the same project drift apart, which
//! breaks the operation log, the collaboration sync and any bounce that is
//! supposed to be reproducible. Position advances in **subticks** and every
//! conversion is integer arithmetic with an explicit remainder, so the same
//! project at the same rate produces the same sample every time.
//!
//! ## Looping is sample-accurate, including mid-buffer
//!
//! A four-bar loop at 128 BPM is 7.5 seconds; a block is 2.7 milliseconds. The
//! loop point therefore lands *inside* a block roughly one block in 2 700, and
//! the naive transport — advance the whole block, then check whether we passed
//! the end — is late by up to a full buffer, every single time round. At 512
//! frames that is 10.7 ms of the wrong bar, audibly, on every repeat.
//!
//! [`Transport::advance`] instead returns the block cut into [`Span`]s at every
//! loop point it crosses, and the renderer walks them. ⚠ It allocates nothing:
//! the spans live in a fixed array, and a loop short enough to overflow it is
//! **reported** rather than silently truncated.

use crate::graph::MAX_BLOCK_FRAMES;

/// Ticks per quarter note. ⛔ `prd.md` § 5 fixes this at 960 and it is the one
/// place the number exists.
pub const PPQ: u32 = 960;

/// Sub-divisions of a tick that the position is counted in.
///
/// ⛔ **This is what makes the loop point sample-accurate.** At 960 PPQ and
/// 120 BPM one tick is 25 samples at 48 kHz, so a transport counting whole ticks
/// can only land on every 25th sample — the loop would be up to half a
/// millisecond out and would jitter, because the error changes with tempo. A
/// tick divided by 65 536 is finer than a sample at any rate the hardware
/// offers, so rounding to the nearest frame is exact.
pub const SUBTICKS_PER_TICK: u64 = 1 << 16;

/// Subticks in one quarter note.
pub const SUBTICKS_PER_QUARTER: u64 = SUBTICKS_PER_TICK * PPQ as u64;

/// The most loop wraps one block may contain.
///
/// ⚠ A block is at most [`MAX_BLOCK_FRAMES`]; wrapping eight times inside one
/// means a loop shorter than a few milliseconds, which is a sound-design trick
/// rather than a musical loop. ⛔ Reaching it sets [`BlockTimeline::overflowed`]
/// rather than quietly rendering the wrong thing.
pub const MAX_SPANS: usize = 8;

/// The most metronome clicks one block may contain.
pub const MAX_CLICKS: usize = 16;

/// What the transport is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Not moving.
    #[default]
    Stopped,
    /// Moving, not writing.
    Playing,
    /// Moving and writing. ⚠ Distinct from `Playing` so a UI cannot show a
    /// record light for a transport that is only playing.
    Recording,
    /// Moving through the count-in, before `Recording` proper.
    ///
    /// ⛔ Its own state rather than a flag on `Recording`. During a count-in the
    /// metronome must click and the recorder must **not** be writing, and a
    /// boolean beside `Recording` is how one of those two gets it wrong.
    CountingIn,
}

impl State {
    /// Is the playhead moving?
    #[must_use]
    pub fn is_rolling(self) -> bool {
        !matches!(self, Self::Stopped)
    }

    /// Should the recorder be writing?
    #[must_use]
    pub fn is_writing(self) -> bool {
        matches!(self, Self::Recording)
    }

    /// ⛔ **The number this state travels as**, in the meter snapshot.
    ///
    /// ⚠ **Written out rather than `self as u32`.** An implicit discriminant is
    /// the declaration order, so adding a variant in the middle would silently
    /// change what the front end decodes — and the failure would be a record
    /// light on a transport that is only playing. The mapping is mirrored in
    /// `src/lib/meterBridge.ts` and both sides assert the same literal buffer.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::Stopped => 0,
            Self::Playing => 1,
            Self::Recording => 2,
            Self::CountingIn => 3,
        }
    }

    /// ⛔ **The inverse of [`Self::code`]**, beside it so the two are written
    /// once and together.
    ///
    /// ⚠ A number `code` never produces reads as `Stopped` — the safe
    /// direction, for the same reason a plan that was never told renders its
    /// players as silence.
    #[must_use]
    pub const fn from_code(code: u32) -> Self {
        match code {
            1 => Self::Playing,
            2 => Self::Recording,
            3 => Self::CountingIn,
            _ => Self::Stopped,
        }
    }
}

/// How the tempo gets from one point to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TempoCurve {
    /// Steps at the point. The ordinary case.
    #[default]
    Instant,
    /// Ramps linearly to the next point — a rit. or an accel.
    Linear,
}

/// One entry in the tempo map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoPoint {
    /// Where it takes effect, in whole ticks.
    pub tick: u64,
    /// Beats per minute from here.
    pub bpm: f64,
    /// How it gets there from the previous point.
    pub curve: TempoCurve,
}

/// The tempo across the whole project.
///
/// ⚠ Always non-empty: [`TempoMap::new`] guarantees a point at tick 0, so
/// `bpm_at` has no "before the first point" case to get wrong.
#[derive(Clone, Debug, PartialEq)]
pub struct TempoMap {
    points: Vec<TempoPoint>,
}

/// The slowest and fastest tempo Wavelyne will accept.
///
/// ⛔ Bounded, and untrusted input is why. A project file carrying `bpm: 0.0`
/// makes `subticks_per_sample` zero and the transport never moves; `bpm: 1e300`
/// overflows the conversion. Both are a corrupt file rather than a hostile one,
/// and both must be an error rather than a hang.
pub const MIN_BPM: f64 = 5.0;
/// See [`MIN_BPM`].
pub const MAX_BPM: f64 = 999.0;

/// ⛔ The furthest [`TempoMap::tick_at_seconds`] will search.
///
/// ⚠ Two hours at 999 BPM is about 1.2 x 10^8 ticks, so this is more than a
/// thousand times past anything the product allows — and small enough that
/// multiplying it by [`SUBTICKS_PER_TICK`] still fits in a `u64` with room to
/// spare, which is what stops a bisection answer overflowing on its way back
/// into a position.
pub const MAX_SEARCH_TICK: u64 = 1 << 40;

impl Default for TempoMap {
    fn default() -> Self {
        Self::new(120.0)
    }
}

impl TempoMap {
    /// A map with one point at tick 0.
    #[must_use]
    pub fn new(bpm: f64) -> Self {
        Self {
            points: vec![TempoPoint {
                tick: 0,
                bpm: bpm.clamp(MIN_BPM, MAX_BPM),
                curve: TempoCurve::Instant,
            }],
        }
    }

    /// Adds or replaces a point.
    ///
    /// ⚠ Kept sorted here rather than by a caller remembering to. Everything
    /// below binary-searches, and an unsorted map would give wrong answers
    /// rather than an error.
    pub fn set(&mut self, point: TempoPoint) {
        let point = TempoPoint {
            bpm: point.bpm.clamp(MIN_BPM, MAX_BPM),
            ..point
        };
        match self.points.binary_search_by_key(&point.tick, |p| p.tick) {
            Ok(index) => self.points[index] = point,
            Err(index) => self.points.insert(index, point),
        }
    }

    /// Every point, in order.
    #[must_use]
    pub fn points(&self) -> &[TempoPoint] {
        &self.points
    }

    /// The index of the point in effect at `tick`.
    fn index_at(&self, tick: u64) -> usize {
        match self.points.binary_search_by_key(&tick, |p| p.tick) {
            Ok(index) => index,
            // ⚠ `saturating_sub`, though it cannot underflow: there is always a
            // point at tick 0, so `Err(0)` is impossible. Saying so with the
            // saturating form is cheaper than a comment nobody re-reads.
            Err(index) => index.saturating_sub(1),
        }
    }

    /// The tempo in effect at a tick, following any ramp.
    #[must_use]
    pub fn bpm_at(&self, tick: u64) -> f64 {
        let index = self.index_at(tick);
        let point = self.points[index];
        let Some(next) = self.points.get(index + 1) else {
            return point.bpm;
        };
        if point.curve != TempoCurve::Linear || next.tick <= point.tick {
            return point.bpm;
        }
        // ⚠ The ramp belongs to the point it starts from. A curve stored on the
        // *destination* reads more naturally in a UI and is much harder to get
        // right here, because the value at a tick would then depend on a point
        // that has not been reached.
        #[allow(clippy::cast_precision_loss)]
        let progress = (tick - point.tick) as f64 / (next.tick - point.tick) as f64;
        point.bpm + (next.bpm - point.bpm) * progress
    }

    /// How far the playhead moves per sample, in subticks, at this tick.
    ///
    /// ⛔ **Recomputed from the tick each block, never accumulated.** An
    /// incrementing rate is how a transport drifts: the error compounds and
    /// depends on how the blocks fell, so the same project renders differently
    /// on two machines.
    #[must_use]
    pub fn subticks_per_sample(&self, tick: u64, sample_rate: u32) -> f64 {
        if sample_rate == 0 {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let quarters_per_second = self.bpm_at(tick) / 60.0;
        #[allow(clippy::cast_precision_loss)]
        let per_sample = quarters_per_second * SUBTICKS_PER_QUARTER as f64 / f64::from(sample_rate);
        per_sample
    }

    /// Seconds from the project start to a tick.
    ///
    /// ⚠ Integrated over the map rather than `tick / (bpm * PPQ)`. With one
    /// tempo those agree; with two they do not, and the naive form puts every
    /// marker after the first tempo change in the wrong place.
    #[must_use]
    pub fn seconds_at(&self, tick: u64) -> f64 {
        let mut seconds = 0.0_f64;
        for (index, point) in self.points.iter().enumerate() {
            if point.tick >= tick {
                break;
            }
            let end = self
                .points
                .get(index + 1)
                .map_or(tick, |next| next.tick.min(tick));
            if end <= point.tick {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let quarters = (end - point.tick) as f64 / f64::from(PPQ);
            // ⚠ A linear ramp's mean rate is not the mean of its endpoints —
            // time is the integral of 1/bpm, not of bpm. The harmonic mean is
            // the exact answer for a linear ramp and it is one line.
            let bpm = if point.curve == TempoCurve::Linear {
                let end_bpm = self.bpm_at(end);
                if (end_bpm - point.bpm).abs() < f64::EPSILON {
                    point.bpm
                } else {
                    (end_bpm - point.bpm) / (end_bpm / point.bpm).ln()
                }
            } else {
                point.bpm
            };
            seconds += quarters * 60.0 / bpm;
        }
        seconds
    }

    /// The tick that a number of seconds from the project start lands on.
    ///
    /// ⛔ **The inverse of [`TempoMap::seconds_at`], and it is bisected over
    /// that function rather than derived from it.** An independently-derived
    /// inverse can disagree with the forward one — a linear ramp's mean rate is
    /// a *logarithmic* mean, and the closed form is easy to get subtly wrong in
    /// a way that only shows up in a project with a ramp in it. Asking the
    /// forward function cannot disagree with the forward function.
    ///
    /// ⚠ **Allocation-free and bounded**, because the count-in resolves on
    /// the audio thread: at most [`MAX_SEARCH_TICK`]'s width in halvings, over a
    /// map that is already in cache.
    ///
    /// ⚠ **A negative or `NaN` request lands at tick 0**, and `is_nan` is
    /// named rather than implied. `NaN` fails *every* comparison, so a bare
    /// `seconds <= 0.0` falls straight through with it and bisects against a
    /// value nothing can be less than — 40 halvings that all go the same way.
    #[must_use]
    pub fn tick_at_seconds(&self, seconds: f64) -> u64 {
        if seconds.is_nan() || seconds <= 0.0 {
            return 0;
        }
        let mut low = 0_u64;
        let mut high = MAX_SEARCH_TICK;
        if self.seconds_at(high) <= seconds {
            return high;
        }
        while high - low > 1 {
            let middle = low + (high - low) / 2;
            if self.seconds_at(middle) <= seconds {
                low = middle;
            } else {
                high = middle;
            }
        }
        low
    }
}

/// A time signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSignature {
    /// Beats in a bar.
    pub numerator: u8,
    /// What kind of note gets the beat. ⚠ A power of two; anything else is
    /// clamped by [`TimeSignature::new`].
    pub denominator: u8,
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

impl TimeSignature {
    /// A signature, with both halves bounded.
    ///
    /// ⛔ A denominator that is not a power of two is not a time signature, and
    /// a numerator of zero is a bar of no beats — an infinite loop in every
    /// bar-counting routine downstream. Both come out of untrusted project
    /// files.
    #[must_use]
    pub fn new(numerator: u8, denominator: u8) -> Self {
        let denominator = match denominator {
            1 | 2 | 4 | 8 | 16 | 32 | 64 => denominator,
            _ => 4,
        };
        Self {
            numerator: numerator.clamp(1, 64),
            denominator,
        }
    }

    /// Subticks in one beat of this signature.
    #[must_use]
    pub fn subticks_per_beat(self) -> u64 {
        SUBTICKS_PER_QUARTER * 4 / u64::from(self.denominator)
    }

    /// Subticks in one bar of this signature.
    #[must_use]
    pub fn subticks_per_bar(self) -> u64 {
        self.subticks_per_beat() * u64::from(self.numerator)
    }
}

/// The metre across the project.
#[derive(Clone, Debug, PartialEq)]
pub struct TimeSignatureMap {
    points: Vec<(u64, TimeSignature)>,
}

impl Default for TimeSignatureMap {
    fn default() -> Self {
        Self {
            points: vec![(0, TimeSignature::default())],
        }
    }
}

impl TimeSignatureMap {
    /// A map with one signature from tick 0.
    #[must_use]
    pub fn new(signature: TimeSignature) -> Self {
        Self {
            points: vec![(0, signature)],
        }
    }

    /// Adds or replaces a change. ⚠ Kept sorted, like the tempo map.
    pub fn set(&mut self, tick: u64, signature: TimeSignature) {
        match self.points.binary_search_by_key(&tick, |(at, _)| *at) {
            Ok(index) => self.points[index].1 = signature,
            Err(index) => self.points.insert(index, (tick, signature)),
        }
    }

    /// The signature in effect at a tick.
    #[must_use]
    pub fn at(&self, tick: u64) -> TimeSignature {
        let index = match self.points.binary_search_by_key(&tick, |(at, _)| *at) {
            Ok(index) => index,
            Err(index) => index.saturating_sub(1),
        };
        self.points[index].1
    }

    /// Bar and beat at a subtick position, both counting from one.
    ///
    /// ⚠ **From one, because that is what a musician says.** Bar 0 beat 0 is an
    /// off-by-one waiting to be shipped into a ruler, a locator field and a
    /// bounce range, and it is the kind that nobody notices until a client
    /// asks why the chorus starts a bar early.
    #[must_use]
    pub fn bar_beat(&self, subticks: u64) -> (u64, u64) {
        let mut bar = 1_u64;
        let mut cursor = 0_u64;

        for (index, &(at, signature)) in self.points.iter().enumerate() {
            let start = at.saturating_mul(SUBTICKS_PER_TICK);
            if start > subticks {
                break;
            }
            let end = self
                .points
                .get(index + 1)
                .map_or(u64::MAX, |(next, _)| next.saturating_mul(SUBTICKS_PER_TICK));
            let segment_end = end.min(subticks);
            if segment_end <= start {
                continue;
            }
            let bar_size = signature.subticks_per_bar().max(1);
            let elapsed = segment_end - start;
            bar += elapsed / bar_size;
            cursor = start + (elapsed / bar_size) * bar_size;
        }

        let signature = self.at(subticks / SUBTICKS_PER_TICK);
        let beat_size = signature.subticks_per_beat().max(1);
        let beat = (subticks.saturating_sub(cursor)) / beat_size + 1;
        (bar, beat.min(u64::from(signature.numerator)))
    }
}

/// A contiguous run of frames within one block, at one position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    /// Where in the block it starts.
    pub start_frame: usize,
    /// How many frames it covers.
    pub frames: usize,
    /// The playhead at `start_frame`, in subticks.
    pub start_subtick: u64,
    /// ⛔⛔ **Which pass of the loop this span is in** — [`Transport::laps`] at
    /// its start. R1 (review item 1).
    ///
    /// ⚠ The span after a wrap carries one more than the span before it, which
    /// is how the note ring tells the loop's start, pushed ahead of the wrap,
    /// from the end of the pass still playing. See `notes::NoteRing::drain_lap`.
    pub lap: u64,
}

/// One metronome click.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Click {
    /// Which frame of the block it lands on. ⛔ Sample-accurate, like the loop.
    pub frame: usize,
    /// Is this the downbeat? ⚠ The accent is a different sound, not a louder one.
    pub accent: bool,
}

/// What one block of audio looks like to the transport.
///
/// ⛔ **Fixed arrays, no `Vec`.** This is produced on the audio thread and
/// `tests/audio_thread.rs` is watching.
#[derive(Clone, Copy, Debug)]
pub struct BlockTimeline {
    spans: [Span; MAX_SPANS],
    span_count: usize,
    clicks: [Click; MAX_CLICKS],
    click_count: usize,
    /// Did the playhead wrap at least once in this block?
    pub wrapped: bool,
    /// ⛔ Were there more wraps or clicks than would fit?
    ///
    /// Build Philosophy §5: reported, never silently truncated. A loop of two
    /// milliseconds is a legitimate thing to build and the engine has to say it
    /// cannot represent it rather than render three of the eight repeats.
    pub overflowed: bool,
    /// ⛔⛔ **Did a Skip marker move the playhead in this block?** — TASK-437S.
    ///
    /// ▶ Not a wrap: the playback worker reads across a loop it is told of, and
    /// a skip is one it is not. So the engine publishes it as a JUMP, and the
    /// worker re-reads its rings from the playhead, as after a rolling locate.
    pub jumped: bool,
    /// ⛔ **The frame a Pause marker stopped the transport on** — TASK-437S.
    /// Every span from it on stands still at the marker, and the engine renders
    /// it stopped.
    pub paused_at: Option<usize>,
    /// Where each span a marker jump cut stopped, in subticks — [`NO_CUT`] for
    /// every other span. See [`Self::span_end`].
    cuts: [u64; MAX_SPANS],
}

/// ⚠ A span no marker jump cut. See [`BlockTimeline::span_end`].
const NO_CUT: u64 = u64::MAX;

impl Default for BlockTimeline {
    fn default() -> Self {
        Self {
            spans: [Span::default(); MAX_SPANS],
            span_count: 0,
            clicks: [Click::default(); MAX_CLICKS],
            click_count: 0,
            wrapped: false,
            overflowed: false,
            jumped: false,
            paused_at: None,
            cuts: [NO_CUT; MAX_SPANS],
        }
    }
}

impl BlockTimeline {
    /// The spans, in order.
    #[must_use]
    pub fn spans(&self) -> &[Span] {
        &self.spans[..self.span_count]
    }

    /// The clicks, in order.
    #[must_use]
    pub fn clicks(&self) -> &[Click] {
        &self.clicks[..self.click_count]
    }

    /// ⛔⛔ **Where span `index` ends on the timeline**, in subticks, with
    /// `position` the playhead after the block — TASK-437S.
    ///
    /// ▶ The next span's start, which after a loop wrap is BEHIND this one's —
    /// how the plan tells a wrap (`RenderPlan::set_span`). ⛔ But a span a Skip
    /// marker cut ends where it was cut: handed the landing, the plan would
    /// drain every note and read every curve across the bars that were skipped.
    #[must_use]
    pub fn span_end(&self, index: usize, position: u64) -> u64 {
        match self.cuts.get(index) {
            Some(&cut) if cut != NO_CUT => cut,
            _ => self
                .spans()
                .get(index + 1)
                .map_or(position, |next| next.start_subtick),
        }
    }

    fn push_span(&mut self, span: Span) {
        if span.frames == 0 {
            return;
        }
        if self.span_count < MAX_SPANS {
            self.spans[self.span_count] = span;
            self.span_count += 1;
        } else {
            self.overflowed = true;
        }
    }

    fn push_click(&mut self, click: Click) {
        if self.click_count < MAX_CLICKS {
            self.clicks[self.click_count] = click;
            self.click_count += 1;
        } else {
            self.overflowed = true;
        }
    }
}

/// The loop region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoopRegion {
    /// First tick, inclusive.
    pub start: u64,
    /// Last tick, exclusive.
    pub end: u64,
    /// Is looping on?
    pub enabled: bool,
}

/// ⛔⛔ **WHAT A TIME MARKER DOES TO THE PLAYHEAD** — TASK-437S, the project's
/// `MarkerAction` as the transport reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkAction {
    /// A label. ⚠ The default.
    #[default]
    None,
    /// Play from the song's start begins here.
    Start,
    /// Reaching the next marker — the song's end after the last — goes back here.
    Loop,
    /// Reaching this marker goes on to the next one.
    Skip,
    /// Reaching this marker stops the transport on it.
    Pause,
}

/// ⛔ **What the moving playhead does at a [`Cue`].** Ticks, like
/// [`LoopRegion`]; the transport converts when it cuts a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CueKind {
    /// Back to `start`, a Loop marker, exactly as the brace wraps: the
    /// overshoot carried, a new pass.
    Wrap {
        /// The Loop marker.
        start: u64,
    },
    /// On to `to`, the marker after a Skip marker.
    Jump {
        /// The next marker.
        to: u64,
    },
    /// Stop, on the marker.
    Pause,
}

impl CueKind {
    /// ⛔ Which wins when two fall on one tick: going back first (a Pause on a
    /// loop's end *"pauses unless the preceding marker is the Loop type"*),
    /// then going on, then stopping.
    const fn rank(self) -> u8 {
        match self {
            Self::Wrap { .. } => 0,
            Self::Jump { .. } => 1,
            Self::Pause => 2,
        }
    }
}

/// One place where the moving playhead does something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cue {
    /// Where, in ticks.
    pub at: u64,
    /// What.
    pub kind: CueKind,
}

/// ⛔⛔ **THE PROJECT'S TIME MARKERS, COMPILED FOR THE TRANSPORT** — TASK-437S.
///
/// ▶ Built off the audio thread (`wavelyne_app::timing::timing_of`) and
/// carried in [`Timing`], so the callback only binary-searches it. ⚠ One cue a
/// tick, sorted, the winner already chosen — see [`CueKind::rank`].
///
/// ⛔ **The rules the transport keeps** (see [`Transport::advance`]):
/// - a cue acts when the MOVING playhead reaches it — never where Play was
///   pressed, nor where a jump or a wrap lands, so Play on a Pause marker plays
///   on from it;
/// - nothing acts during a count-in or a take, which run straight on — the
///   rule [`Transport::active_loop`] already keeps;
/// - the loop brace, with the playhead inside it, wins: a cue at or past its
///   end is never reached, and one inside it acts only if it keeps the
///   playhead inside.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarkerMap {
    cues: Vec<Cue>,
    start: Option<u64>,
}

impl MarkerMap {
    /// ⛔ **Compiles `(tick, action)` marks**, in any order. `song_end` is
    /// where a Loop marker with no marker after it goes back from, in ticks.
    ///
    /// ⛔ Off the audio thread: it sorts and allocates.
    #[must_use]
    pub fn new(marks: &[(u64, MarkAction)], song_end: u64) -> Self {
        let mut marks = marks.to_vec();
        marks.sort_by_key(|&(tick, _)| tick);
        let start = marks
            .iter()
            .find(|&&(_, action)| action == MarkAction::Start)
            .map(|&(tick, _)| tick);

        // ⚠ Walked a TICK at a time: "the next marker" is the next tick that
        // carries one, so two markers on one tick are one place.
        let mut cues = Vec::new();
        let mut from = 0;
        while let Some(&(tick, _)) = marks.get(from) {
            let to = from + marks[from..].partition_point(|&(at, _)| at == tick);
            let here = |wanted| marks[from..to].iter().any(|&(_, action)| action == wanted);
            let next = marks.get(to).map(|&(at, _)| at);
            if here(MarkAction::Loop) {
                let end = next.unwrap_or(song_end);
                if end > tick {
                    cues.push(Cue {
                        at: end,
                        kind: CueKind::Wrap { start: tick },
                    });
                }
            }
            if let (true, Some(next)) = (here(MarkAction::Skip), next) {
                cues.push(Cue {
                    at: tick,
                    kind: CueKind::Jump { to: next },
                });
            }
            if here(MarkAction::Pause) {
                cues.push(Cue {
                    at: tick,
                    kind: CueKind::Pause,
                });
            }
            from = to;
        }
        // ⛔ One cue a tick, the winner first — see `CueKind::rank`.
        cues.sort_by_key(|cue| (cue.at, cue.kind.rank()));
        cues.dedup_by_key(|cue| cue.at);
        Self { cues, start }
    }

    /// Every cue, in order.
    #[must_use]
    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }

    /// Where Play from the song's start begins, in ticks — the earliest Start
    /// marker.
    #[must_use]
    pub const fn start(&self) -> Option<u64> {
        self.start
    }

    /// The cues the playhead has still to reach from `position`, in subticks.
    /// ⛔ The audio thread: one binary search.
    fn after(&self, position: u64) -> &[Cue] {
        let from = self
            .cues
            .partition_point(|cue| cue.at.saturating_mul(SUBTICKS_PER_TICK) <= position);
        &self.cues[from..]
    }
}

/// Where a run of [`Transport::advance`] has to stop, in subticks, and what
/// then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stop {
    at: u64,
    then: Then,
}

/// What the playhead does when a run reaches its [`Stop`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Then {
    /// Back round this region — the brace, or a Loop marker's.
    Wrap(LoopRegion),
    /// On to here, in subticks — a Skip marker.
    Jump { to: u64 },
    /// Stop on the cue — a Pause marker.
    Pause,
}

/// ⛔ **The longest count-in the transport will accept**, in subticks.
///
/// ⚠ Eight bars of four-four at 960 PPQ, which is the longest count-in any DAW
/// offers and comfortably past the four bars the interface can ask for. It is a
/// bound against a preferences file rather than a limit anybody reaches: part of
/// a count-in moves the playhead **backwards**, and an unbounded one moves it
/// somewhere the producer cannot see it went.
pub const MAX_COUNT_IN_SUBTICKS: u64 = 8 * 4 * 960 * SUBTICKS_PER_TICK;

/// The most bars a count-in may be asked for. ⚠ The picker offers four.
pub const MAX_COUNT_IN_BARS: u32 = 8;

/// The most seconds a count-in may be asked for. ⚠ The picker offers five.
pub const MAX_COUNT_IN_SECONDS: u32 = 60;

/// What the producer asked for in Settings, **before** it is a distance.
///
/// ⛔ **The mode and the amount, not a number of subticks — and that is the
/// fix.** `transport_set_count_in` used to turn *3 seconds* or *4 bars* into one
/// `u64` at the moment the Settings panel was touched, against whatever project
/// happened to be open and wherever the playhead happened to be. Launch, open a
/// 60 BPM project, choose *3 seconds*: the distance had been computed at the
/// template's 120 BPM and the count-in was a second and a half. Locate into a
/// 7/8 section and a *1 bar* count-in was still a 4/4 bar. Nothing re-pushed it
/// when a project was opened, because there was nothing sensible to re-push.
///
/// ⚠ The engine holds the choice and [`Transport::record`] resolves it, which
/// is the only moment both the tempo and the position are known.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CountIn {
    /// None. ⛔ The default, and the owner's requirement: Record means record,
    /// on the press, unless a count-in has been switched on in Settings.
    #[default]
    Off,
    /// This many seconds of lead-in, in the tempo where recording begins.
    Seconds(u32),
    /// This many bars, in the metre where recording begins.
    Bars(u32),
}

impl CountIn {
    /// A count-in of seconds, bounded. ⚠ Zero is [`CountIn::Off`].
    #[must_use]
    pub fn seconds(amount: u32) -> Self {
        match amount {
            0 => Self::Off,
            other => Self::Seconds(other.min(MAX_COUNT_IN_SECONDS)),
        }
    }

    /// A count-in of bars, bounded. ⚠ Zero is [`CountIn::Off`].
    #[must_use]
    pub fn bars(amount: u32) -> Self {
        match amount {
            0 => Self::Off,
            other => Self::Bars(other.min(MAX_COUNT_IN_BARS)),
        }
    }

    /// ⛔ **The choice as one `u64`, so it can cross to the audio thread in a
    /// single atomic.**
    ///
    /// ⚠ Two atomics — a mode and an amount — would be two writes, and a
    /// block that fell between them would count in *four seconds* when the
    /// producer had asked for *four bars*. One word cannot tear.
    #[must_use]
    pub fn to_bits(self) -> u64 {
        match self {
            Self::Off => 0,
            Self::Seconds(amount) => (1 << 32) | u64::from(amount),
            Self::Bars(amount) => (2 << 32) | u64::from(amount),
        }
    }

    /// The choice a word names. ⚠ Anything unrecognised is off, which is the
    /// safe direction: a producer gets no count-in rather than an arbitrary one.
    #[must_use]
    pub fn from_bits(bits: u64) -> Self {
        #[allow(clippy::cast_possible_truncation)]
        let amount = bits as u32;
        match bits >> 32 {
            1 => Self::seconds(amount),
            2 => Self::bars(amount),
            _ => Self::Off,
        }
    }
}

/// The project's tempo map and metre map, together.
///
/// ⛔ **They travel to the audio thread as one thing, through
/// [`crate::schedule`].** Both are `Vec`-backed, so swapping either on the audio
/// thread would allocate and free there — the one rule this crate has. The
/// handover channel transfers ownership instead, and
/// [`Transport::swap_timing`] takes the new maps by swapping the old ones back
/// into the box they arrived in, for the scheduler to free.
///
/// ⛔ **Nothing pushed these into the engine until now, and that was a
/// defect.** The transport ran at its default 120 BPM in 4/4 whatever the
/// project said: the playhead moved at the wrong speed, the bar-and-beat
/// readout was wrong, and the metronome clicked in a metre nobody had chosen.
/// It was invisible because every test built a transport and set its maps
/// directly, which is precisely trap 8 — the pieces were covered and the seam
/// between them was not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timing {
    /// The tempo across the project.
    pub tempo: TempoMap,
    /// The metre across the project.
    pub signatures: TimeSignatureMap,
    /// ⛔⛔ **THE PROJECT'S LOOP BRACE — WHICH NOTHING EVER HANDED OVER.**
    ///
    /// ▶ [`Transport::set_loop`] was called by tests and by nothing else, so
    /// the ruler's loop region drew, saved, undid and synced — and the
    /// transport played straight through it. ⚠ It travels with the maps because
    /// it changes on the same path (a committed edit) and must reach the audio
    /// thread by the same allocation-free handover; `LoopRegion` is `Copy`, so
    /// taking it costs one assignment.
    ///
    /// ⚠ `enabled: false` is carried rather than dropped, so switching the loop
    /// off is a change the handover sees — see [`Transport::active_loop`].
    pub loop_region: Option<LoopRegion>,
    /// ⛔ **The time markers' actions** — TASK-437S. `Vec`-backed, so they
    /// cross the way the maps do: swapped, never dropped on the audio thread.
    pub markers: MarkerMap,
}

/// The transport.
#[derive(Clone, Debug)]
pub struct Transport {
    state: State,
    sample_rate: u32,
    /// ⛔ The playhead, in subticks. The unit of truth.
    position: u64,
    /// Fractional samples carried between blocks, so rounding cannot accumulate.
    remainder: f64,
    loop_region: Option<LoopRegion>,
    tempo: TempoMap,
    signatures: TimeSignatureMap,
    metronome: bool,
    /// ⛔ **What the producer asked for, resolved when Record is pressed.**
    /// See [`CountIn`] for the defect this shape exists to close.
    count_in: CountIn,
    /// Where recording will begin once the count-in finishes.
    record_from: u64,
    /// ⛔ **How much of the count-in happens BEFORE the timeline starts**, in
    /// subticks, still to run.
    ///
    /// ⚠ **This is the whole of item 5.** The count-in used to be implemented
    /// by moving the playhead backwards, and at position 0 there is nowhere to
    /// move back to: `saturating_sub` gave 0, `record_from` was also 0, and the
    /// handover check `position >= record_from` was `0 >= 0` — true on the very
    /// next block. So with four bars chosen in Settings, pressing Record at the
    /// start of a session gave **no count-in at all**, silently, which is the
    /// most common case there is.
    ///
    /// ⚠ A real DAW's shape: playhead at 1.1.1, four bars of clicks, take
    /// begins at 1.1.1. The playhead does not roll backwards into negative bars.
    /// So: move back as far as there is room, and count the rest off here, with
    /// the playhead parked, before the timeline starts. `record` only ever
    /// leaves a pre-roll when the room ran out — which means the playhead is
    /// parked at **zero** whenever this is non-zero.
    pre_roll: u64,
    /// ⛔⛔ **HOW MANY TIMES THE PLAYHEAD HAS WRAPPED A LOOP** — R1 (review
    /// item 1). Never reset; see [`Transport::laps`].
    laps: u64,
    /// ⛔ The time markers' actions — TASK-437S. See [`MarkerMap`].
    markers: MarkerMap,
}

impl Transport {
    /// A stopped transport at bar 1, 120 BPM, 4/4.
    #[must_use]
    pub fn new(sample_rate: u32) -> Self {
        Self {
            state: State::Stopped,
            sample_rate,
            position: 0,
            remainder: 0.0,
            loop_region: None,
            tempo: TempoMap::default(),
            signatures: TimeSignatureMap::default(),
            metronome: false,
            // ⛔ **No count-in unless the producer asks for one in Settings.**
            // Owner's requirement: Record means record, on the press.
            count_in: CountIn::Off,
            record_from: 0,
            pre_roll: 0,
            laps: 0,
            markers: MarkerMap::default(),
        }
    }

    /// ⛔⛔ **How many times the playhead has wrapped a loop** — R1 (review
    /// item 1).
    ///
    /// ▶ The count names each PASS of a loop, and the notes the worker pushes
    /// ahead of a wrap are stamped with the pass they belong to — see
    /// [`Span::lap`]. ⚠ It only ever counts up, so a pass is never mistaken for
    /// one before it; a new transport (a device reopen) starts again at zero,
    /// which the engine publishes as a jump.
    #[must_use]
    pub fn laps(&self) -> u64 {
        self.laps
    }

    /// What it is doing.
    #[must_use]
    pub fn state(&self) -> State {
        self.state
    }

    /// The playhead, in subticks.
    #[must_use]
    pub fn position(&self) -> u64 {
        self.position
    }

    /// The playhead, in whole ticks.
    #[must_use]
    pub fn tick(&self) -> u64 {
        self.position / SUBTICKS_PER_TICK
    }

    /// The playhead, in seconds. ⚠ Derived from the tempo map, never stored.
    #[must_use]
    pub fn seconds(&self) -> f64 {
        self.tempo.seconds_at(self.tick())
    }

    /// Bar and beat, both from one.
    #[must_use]
    pub fn bar_beat(&self) -> (u64, u64) {
        self.signatures.bar_beat(self.position)
    }

    /// The tempo map. ⚠ Read-only from here; edits go through [`Transport::set_tempo`].
    #[must_use]
    pub fn tempo(&self) -> &TempoMap {
        &self.tempo
    }

    /// The rate the transport counts against.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// ⛔ **Puts the transport on the rate the device actually opened at.**
    ///
    /// ⛔ **It was constructed at a hard-coded 48 kHz and nothing ever changed
    /// it.** `Engine::start` reads `config.sample_rate()` for its own field and
    /// the transport kept counting against 48 000 — so on 44.1 kHz hardware the
    /// playhead ran about 8.8 % fast, every bar line was in the wrong place, and
    /// a take recorded against it lined up with nothing. Found by the Phase Gate
    /// review, which caught the take writer's copy of the same constant.
    ///
    /// ⚠ Called once, when the stream opens, before the callback owns it.
    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        self.sample_rate = sample_rate.max(1);
    }

    /// Replaces the tempo map. ⛔ Off the audio thread.
    pub fn set_tempo(&mut self, tempo: TempoMap) {
        self.tempo = tempo;
    }

    /// The metre map.
    #[must_use]
    pub fn signatures(&self) -> &TimeSignatureMap {
        &self.signatures
    }

    /// Replaces the metre map. ⛔ Off the audio thread.
    pub fn set_signatures(&mut self, signatures: TimeSignatureMap) {
        self.signatures = signatures;
    }

    /// ⛔ **Takes the project's timing, and hands the old maps back.**
    ///
    /// ⛔ **The audio thread. Allocates nothing and frees nothing.** The maps
    /// that come out go back inside the box the new ones arrived in, and
    /// [`crate::schedule`] retires that box to the scheduler, which frees it.
    /// Assigning instead would drop two `Vec`s inside the callback.
    pub fn swap_timing(&mut self, timing: &mut Timing) {
        std::mem::swap(&mut self.tempo, &mut timing.tempo);
        std::mem::swap(&mut self.signatures, &mut timing.signatures);
        // ⛔⛔ **AND THE LOOP BRACE, WHICH HAD NO CROSSING AT ALL.** See
        // `Timing::loop_region`. ⚠ `Copy`, so this is an assignment and frees
        // nothing; a region whose end is not past its start is refused the way
        // `set_loop` refuses it, and reads as no loop rather than the last one.
        let arrived = timing
            .loop_region
            .filter(|region| region.end > region.start);
        timing.loop_region = self.loop_region;
        self.loop_region = arrived;
        // ⛔ TASK-437S: and the markers, swapped like the maps.
        std::mem::swap(&mut self.markers, &mut timing.markers);
    }

    /// ⛔ **How many seconds are left before recording starts.**
    ///
    /// Owner's requirement, 2026-08-26: *"it should have the seconds before you
    /// start the vocal somewhere so you know exactly when you have to start
    /// rapping/singing"*. A count-in a producer can hear but not see is one
    /// they guess at on the last beat.
    ///
    /// ⚠ **Two parts, and they are counted differently.** The parked
    /// pre-roll is before the timeline exists, so it is measured at the opening
    /// tempo; the rest is real timeline and goes through the tempo map, which is
    /// the only thing that gets a count-in over a tempo change right.
    ///
    /// ⚠ Zero unless the transport is actually counting in.
    #[must_use]
    pub fn count_in_seconds_left(&self) -> f64 {
        if self.state != State::CountingIn {
            return 0.0;
        }
        let rate = self.tempo.subticks_per_sample(0, self.sample_rate);
        let pre = if rate > 0.0 {
            #[allow(clippy::cast_precision_loss)]
            let frames = self.pre_roll as f64 / rate;
            frames / f64::from(self.sample_rate.max(1))
        } else {
            0.0
        };
        let from = self.tempo.seconds_at(self.position / SUBTICKS_PER_TICK);
        let to = self.tempo.seconds_at(self.record_from / SUBTICKS_PER_TICK);
        pre + (to - from).max(0.0)
    }

    /// Turns the metronome on or off.
    pub fn set_metronome(&mut self, on: bool) {
        self.metronome = on;
    }

    /// Is the metronome on?
    #[must_use]
    pub fn metronome(&self) -> bool {
        self.metronome
    }

    /// ⛔ **Sets the count-in, as the choice a producer made.**
    ///
    /// ⚠ The *choice*, not a distance: what three seconds or four bars is
    /// worth depends on the tempo map, the metre map and where the playhead is,
    /// and only [`Transport::record`] knows all three at once. See [`CountIn`].
    pub fn set_count_in(&mut self, count_in: CountIn) {
        self.count_in = count_in;
    }

    /// What the count-in is set to.
    #[must_use]
    pub fn count_in(&self) -> CountIn {
        self.count_in
    }

    /// Where the take being written began, in subticks.
    ///
    /// ⛔ **Not where the playhead is, and not where it stops.** A count-in
    /// rolls the playhead back, so for the whole count the two differ; and Stop
    /// leaves it wherever the performance ended. The clip a take becomes has to
    /// start where Record was pressed, which is this and nothing else.
    ///
    /// ⚠ It survives the stop deliberately: the file is closed on a worker
    /// thread after the transport has already stopped, and that worker is what
    /// needs the number.
    #[must_use]
    pub fn record_from(&self) -> u64 {
        self.record_from
    }

    /// How much of the count-in is still to run before the timeline starts.
    ///
    /// ⚠ Non-zero only while counting in from a position with no room behind
    /// it. Exposed so a test can say *the playhead did not move* and mean it.
    #[must_use]
    pub fn pre_roll(&self) -> u64 {
        self.pre_roll
    }

    /// ⛔ **How long the count-in would be right now**, in subticks.
    ///
    /// ⚠ Resolved against this transport's own tempo map, metre map and
    /// playhead — the three things the seam could not know at the moment the
    /// Settings panel was touched.
    #[must_use]
    pub fn count_in_distance(&self) -> u64 {
        self.distance_before(self.position)
    }

    /// The count-in's distance, ending at `from`.
    fn distance_before(&self, from: u64) -> u64 {
        match self.count_in {
            CountIn::Off => 0,
            CountIn::Bars(bars) => self.bars_before(from, bars),
            CountIn::Seconds(seconds) => self.seconds_before(from, seconds),
        }
        .min(MAX_COUNT_IN_SUBTICKS)
    }

    /// How many subticks the `bars` bars immediately before `from` occupy.
    ///
    /// ⚠ **Walked bar by bar, not multiplied.** A count-in into a 7/8 section
    /// is seven eighths, and a count-in that straddles a metre change is one bar
    /// of each. Multiplying one bar length by four is the version that is right
    /// for exactly the projects that never change metre.
    fn bars_before(&self, from: u64, bars: u32) -> u64 {
        let mut cursor = from;
        let mut total = 0_u64;
        for _ in 0..bars {
            // ⚠ The metre of the bar being stepped INTO — one subtick before
            // the cursor — because at a metre change the bar before it belongs
            // to the old signature. At zero there is nothing before, so the
            // project's opening metre is what the pre-roll counts off in.
            let signature = self
                .signatures
                .at(cursor.saturating_sub(1) / SUBTICKS_PER_TICK);
            let bar = signature.subticks_per_bar().max(1);
            total = total.saturating_add(bar);
            cursor = cursor.saturating_sub(bar);
        }
        total
    }

    /// How many subticks the `seconds` seconds immediately before `from` occupy.
    fn seconds_before(&self, from: u64, seconds: u32) -> u64 {
        let want = self.tempo.seconds_at(from / SUBTICKS_PER_TICK) - f64::from(seconds);
        if want > 0.0 {
            let start = self.tempo.tick_at_seconds(want);
            return from.saturating_sub(start.saturating_mul(SUBTICKS_PER_TICK));
        }
        // ⛔ **The count-in runs off the front of the timeline.** There is no
        // map before tick 0 to say what the tempo is there, so the pre-roll
        // counts off at the tempo the project opens with — which is also the
        // tempo the producer is about to hear.
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let before_zero =
            (-want * self.tempo.bpm_at(0).max(MIN_BPM) / 60.0 * SUBTICKS_PER_QUARTER as f64) as u64;
        from.saturating_add(before_zero)
    }

    /// Sets or clears the loop region.
    ///
    /// ⚠ A region whose end is at or before its start is refused rather than
    /// normalised. Swapping the handles silently is how a user who dragged the
    /// wrong one ends up with a loop they did not ask for and cannot see is
    /// backwards.
    pub fn set_loop(&mut self, region: Option<LoopRegion>) -> bool {
        match region {
            Some(region) if region.end <= region.start => false,
            other => {
                self.loop_region = other;
                true
            }
        }
    }

    /// The loop region.
    #[must_use]
    pub fn loop_region(&self) -> Option<LoopRegion> {
        self.loop_region
    }

    /// Starts playing.
    ///
    /// ⚠ Abandons a count-in that was in flight. Pressing Play during one is
    /// a producer saying *never mind the take*, and a pre-roll left running
    /// would park the playhead for four bars of silent Play.
    ///
    /// ⛔ TASK-437S: **Play from the song's start begins at its Start marker** —
    /// decided here, where the playhead is, so every door that presses Play
    /// gets it and the engine hears the move as the jump it is. ⚠ Only from a
    /// standing transport at subtick 0: a placed playhead plays where it is.
    pub fn play(&mut self) {
        if !self.state.is_rolling() && self.position == 0 {
            if let Some(start) = self.markers.start() {
                self.position = start.saturating_mul(SUBTICKS_PER_TICK);
            }
        }
        self.state = State::Playing;
        self.remainder = 0.0;
        self.pre_roll = 0;
    }

    /// Stops, leaving the playhead where it is.
    ///
    /// ⚠ **Where it is, not where it started.** Return-on-stop is a preference
    /// in every DAW that has it, and the default everywhere is to leave the
    /// playhead — a producer who stopped to fix a bar wants to be at that bar.
    pub fn stop(&mut self) {
        self.state = State::Stopped;
        self.remainder = 0.0;
        self.pre_roll = 0;
    }

    /// ⛔ **Stop, as a producer presses it: once stops, twice goes home.**
    ///
    /// Owner's requirement, 2026-08-27. The first press leaves the playhead
    /// where it stopped, which is what makes *"listen to that again"* work. A
    /// second press — while already stopped — returns it to the beginning of
    /// the arrangement.
    ///
    /// ⛔ **Separate from [`Transport::stop`], and that is the whole point.**
    /// A device that fails mid-session stops the transport too, and it must
    /// never move the playhead: a producer whose interface dropped out would
    /// come back to find their position thrown away. Only a press toggles.
    pub fn press_stop(&mut self) {
        if self.state == State::Stopped {
            self.locate(0);
            return;
        }
        self.stop();
    }

    /// Starts recording, through the count-in if one is set.
    ///
    /// ⛔ **The distance is resolved here**, from this transport's tempo map,
    /// metre map and playhead — the only moment all three are known. See
    /// [`CountIn`].
    ///
    /// ⛔ **Back as far as there is room, and count the rest off before the
    /// timeline starts.** The playhead moves back so the take begins exactly
    /// where it was asked for — not forward, which would put the first note
    /// after the bar line the producer was counting into — and when there is no
    /// room behind it, the remainder becomes a parked [`Transport::pre_roll`]
    /// rather than being silently dropped. See that field for what dropping it
    /// cost.
    pub fn record(&mut self) {
        self.record_from = self.position;
        self.remainder = 0.0;
        self.pre_roll = 0;

        let distance = self.count_in_distance();
        if distance == 0 {
            // ⛔ **Off means "now".** Owner's requirement: pressing Record
            // starts recording on that press unless a count-in has been
            // switched on in Settings.
            self.state = State::Recording;
            return;
        }

        let room = distance.min(self.position);
        self.position -= room;
        self.pre_roll = distance - room;
        self.state = State::CountingIn;
    }

    /// Moves the playhead. ⚠ Legal while rolling; that is what a locator is for.
    pub fn locate(&mut self, subticks: u64) {
        self.position = subticks;
        self.remainder = 0.0;
        // ⚠ A locate out of the loop while looping does not disable the loop —
        // it is how a producer auditions the bar before it. The wrap only
        // applies once the playhead is inside the region.
    }

    /// Moves the playhead to a whole tick.
    pub fn locate_tick(&mut self, tick: u64) {
        self.locate(tick.saturating_mul(SUBTICKS_PER_TICK));
    }

    /// Advances by one block and reports how it was divided.
    ///
    /// ⛔ **The audio thread. Allocates nothing.**
    ///
    /// A stopped transport returns one span of `frames` at the current position
    /// and does not move — the graph still has to render, because a stopped DAW
    /// still passes input through for monitoring.
    #[must_use]
    pub fn advance(&mut self, frames: usize) -> BlockTimeline {
        let mut timeline = BlockTimeline::default();
        let frames = frames.min(MAX_BLOCK_FRAMES);

        if !self.state.is_rolling() || frames == 0 || self.sample_rate == 0 {
            timeline.push_span(Span {
                start_frame: 0,
                frames,
                start_subtick: self.position,
                lap: self.laps,
            });
            return timeline;
        }

        let click_before = self.position;
        // ⛔ **The parked pre-roll leads the block**, and returns how many of
        // its frames it took. Zero whenever there is none, which is every block
        // that is not the front of a count-in with no room behind it.
        let parked = self.advance_pre_roll(frames, &mut timeline);
        let mut cursor = parked;

        while cursor < frames {
            let remaining = frames - cursor;
            let rate = self
                .tempo
                .subticks_per_sample(self.tick(), self.sample_rate);

            // How far this run would reach.
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let advance_exact = rate * remaining as f64 + self.remainder;

            // Where the run has to stop: the loop end, if we are inside the
            // region and would cross it — or, TASK-437S, a marker's cue.
            let (used, hit) = match self.next_stop() {
                Some(stop) if self.position < stop.at => {
                    let to_end = stop.at - self.position;
                    #[allow(clippy::cast_precision_loss)]
                    let to_end_exact = to_end as f64;
                    if to_end_exact <= advance_exact && rate > 0.0 {
                        // ⛔ **Rounded UP to the frame that first reaches the
                        // loop end.** Rounding down renders one frame of the
                        // bar after the loop end before wrapping, which is a
                        // click on every repeat — and it is exactly the kind of
                        // artefact that gets blamed on the interface.
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let frames_to_end =
                            ((to_end_exact - self.remainder) / rate).ceil() as usize;
                        (frames_to_end.clamp(1, remaining), Some(stop))
                    } else {
                        (remaining, None)
                    }
                }
                _ => (remaining, None),
            };

            let index = timeline.span_count;
            timeline.push_span(Span {
                start_frame: cursor,
                frames: used,
                start_subtick: self.position,
                lap: self.laps,
            });

            #[allow(clippy::cast_precision_loss)]
            let moved_exact = rate * used as f64 + self.remainder;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let moved = moved_exact as u64;
            // ⛔ **The fraction is carried, not dropped.** Discarding it loses up
            // to one subtick per block — 350 blocks a second, so a session
            // drifts by a tick every three seconds and by a beat over an hour.
            self.remainder = moved_exact - moved as f64;
            self.position = self.position.saturating_add(moved);

            match hit {
                Some(Stop {
                    then: Then::Wrap(region),
                    ..
                }) => {
                    // ⚠ The overshoot is carried into the new position, so the
                    // loop is seamless rather than re-quantised to the loop
                    // start every time round.
                    // ⛔ **Both ends converted to subticks FIRST.** `position`
                    // is in subticks and `LoopRegion` is in ticks — 65 536 of
                    // one to the other — and this arithmetic used to mix them.
                    // `next_stop` converts when it decides *where* to cut
                    // the block; this converts when it decides where to land.
                    //
                    // ⚠ **Every loop that did not start at tick 0 jumped to the
                    // project start.** A four-bar loop at bars 5–9 played to the
                    // end of the region, landed near tick 0, played forward from
                    // bar 1 for several seconds, re-entered the region and
                    // dropped to zero again. Every test missed it because they
                    // all looped from tick 0, where `end·65535 % end == 0`
                    // happens to be the right answer for the wrong reason.
                    let start = region.start.saturating_mul(SUBTICKS_PER_TICK);
                    let end = region.end.saturating_mul(SUBTICKS_PER_TICK);
                    let overshoot = self.position.saturating_sub(end);
                    let length = end.saturating_sub(start).max(1);
                    self.position = start.saturating_add(overshoot % length);
                    timeline.wrapped = true;
                    // ⛔ R1: the next span is the next pass.
                    self.laps = self.laps.wrapping_add(1);
                }
                Some(Stop {
                    at,
                    then: Then::Jump { to },
                }) => {
                    // ⛔⛔ TASK-437S: **a Skip marker, cut and carried as the
                    // wrap is** — the overshoot lands past the next marker by
                    // what it ran past this one, and the span ends where it
                    // was cut (`BlockTimeline::span_end`).
                    let overshoot = self.position.saturating_sub(at);
                    if timeline.span_count > index {
                        timeline.cuts[index] = at;
                    }
                    self.position = to.saturating_add(overshoot);
                    timeline.jumped = true;
                    // ⛔⛔ **TWO passes on, not one.** ▶ The note ring steps
                    // over every event of an earlier pass (`drain_lap`), and
                    // what the worker pushed ahead is this pass's look-ahead —
                    // the skipped bars — and, a beat before a brace's end, the
                    // brace's NEXT pass, stamped one more. Drained here, either
                    // would play at once on the landing frame. Two on, both are
                    // over; the worker hears the jump and pushes from the
                    // landing, as after a rolling locate.
                    self.laps = self.laps.wrapping_add(2);
                }
                Some(Stop {
                    at,
                    then: Then::Pause,
                }) => {
                    // ⛔⛔ TASK-437S: **a Pause marker stops the transport ON
                    // it**, and the rest of the block stands still there — a
                    // stationary span, as a stopped transport renders, which
                    // the engine renders stopped (`BlockTimeline::paused_at`).
                    self.position = at;
                    self.stop();
                    cursor += used;
                    timeline.paused_at = Some(cursor);
                    timeline.push_span(Span {
                        start_frame: cursor,
                        frames: frames - cursor,
                        start_subtick: at,
                        lap: self.laps,
                    });
                    break;
                }
                None => {}
            }

            cursor += used;

            // ⛔ **The last span slot is reserved for the tail.** A loop short
            // enough to wrap more times than the timeline can carry has to
            // degrade into "render the rest straight through", and that tail
            // needs somewhere to go — the first version pushed it after the
            // array was already full, `push_span` refused it, and the block came
            // back covering 200 of its 2 048 frames. A renderer walking that
            // leaves 1 848 frames of whatever was in the buffer before.
            if cursor < frames && timeline.span_count >= MAX_SPANS - 1 {
                timeline.overflowed = true;
                timeline.push_span(Span {
                    start_frame: cursor,
                    frames: frames - cursor,
                    start_subtick: self.position,
                    lap: self.laps,
                });
                break;
            }
        }

        if self.metronome || self.state == State::CountingIn {
            // ⛔ **The parked span is skipped**, because it did not move. Left
            // in, `collect_clicks` computes how far it *would* have travelled
            // and scatters the timeline's own beats across a block where the
            // playhead never left tick zero — on top of the pre-roll's clicks,
            // which are the ones that belong there.
            self.collect_clicks(click_before, frames, parked.min(1), &mut timeline);
        }

        if self.state == State::CountingIn
            && self.pre_roll == 0
            && self.position >= self.record_from
        {
            // ⚠ The count-in is over the instant the playhead reaches where
            // recording was asked for — checked after the block, so the take
            // starts on the right frame of the next one.
            //
            // ⛔ **And not while a pre-roll is still running.** At position 0
            // `record_from` is 0 too, so `position >= record_from` is true on
            // the very first block: without this guard the parked count would
            // hand over immediately and the count-in would be silent again.
            self.state = State::Recording;
        }

        timeline
    }

    /// Burns the parked pre-roll, and reports how many frames of the block it took.
    ///
    /// ⛔ **The audio thread. Allocates nothing.**
    ///
    /// ⚠ The block is split rather than swallowed whole: when the pre-roll
    /// runs out part-way through, the timeline starts on the frame it really
    /// starts on. Rounding that up to the block would move where the take begins
    /// by up to a block against the clicks the producer just counted to, which
    /// at 2 048 frames is forty milliseconds — audible, and on the downbeat.
    fn advance_pre_roll(&mut self, frames: usize, timeline: &mut BlockTimeline) -> usize {
        if self.state != State::CountingIn || self.pre_roll == 0 {
            return 0;
        }
        let rate = self
            .tempo
            .subticks_per_sample(self.tick(), self.sample_rate);
        if rate <= 0.0 {
            return 0;
        }

        let before = self.pre_roll;
        #[allow(clippy::cast_precision_loss)]
        let reach = rate * frames as f64 + self.remainder;
        #[allow(clippy::cast_precision_loss)]
        let before_exact = before as f64;

        let used = if reach < before_exact {
            frames
        } else {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let needed = ((before_exact - self.remainder) / rate).ceil() as usize;
            needed.clamp(1, frames)
        };

        timeline.push_span(Span {
            start_frame: 0,
            frames: used,
            // ⚠ The playhead, unmoved. The graph still renders these frames —
            // a producer counting in is listening to their own input.
            start_subtick: self.position,
            lap: self.laps,
        });

        #[allow(clippy::cast_precision_loss)]
        let moved_exact = rate * used as f64 + self.remainder;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let moved = moved_exact as u64;
        self.remainder = moved_exact - moved as f64;
        let after = before.saturating_sub(moved);
        self.pre_roll = after;
        self.collect_pre_roll_clicks(before, after, used, rate, timeline);
        if after == 0 {
            // ⚠ The fraction does not carry across the boundary: the timeline
            // starts on a frame, not part-way through one.
            self.remainder = 0.0;
        }
        used
    }

    /// The clicks of a parked pre-roll, counted **down** to the timeline's start.
    ///
    /// ⛔ **Measured backwards from the project's opening metre**, which is
    /// exactly right because [`Transport::record`] only ever leaves a pre-roll
    /// when the room behind the playhead ran out — so the playhead is parked at
    /// tick zero, and the virtual position of a click is minus what is left.
    ///
    /// ⚠ **The last click is a beat before the timeline, not on it.** The
    /// downbeat itself is the timeline's own click, and emitting both is two
    /// clicks on one frame — which is what an aligned count-in sounds like when
    /// this is off by one.
    fn collect_pre_roll_clicks(
        &self,
        before: u64,
        after: u64,
        frames: usize,
        rate: f64,
        timeline: &mut BlockTimeline,
    ) {
        if rate <= 0.0 || frames == 0 {
            return;
        }
        let signature = self.signatures.at(0);
        let beat = signature.subticks_per_beat().max(1);
        let bar = signature.subticks_per_bar().max(1);

        let mut at = before / beat * beat;
        while at > after {
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            let offset = ((before - at) as f64 / rate) as usize;
            timeline.push_click(Click {
                frame: offset.min(frames.saturating_sub(1)),
                // ⚠ A bar line is where nothing is left over: the virtual
                // position is `-at`, and tick zero is a bar line by definition.
                accent: at.is_multiple_of(bar),
            });
            // ⛔ Checked, like the forward loop's increment. See `collect_clicks`.
            let Some(next) = at.checked_sub(beat) else {
                break;
            };
            at = next;
        }
    }

    /// ⛔⛔ **THE LOOP THAT IS LIVE RIGHT NOW**, or `None`.
    ///
    /// ⚠ **`enabled` is not the whole question.** A count-in never loops, and
    /// anything that answers *"are we looping"* has to say so — a hosted plugin
    /// told `IS_LOOP_ACTIVE` during a count-in is told something the transport
    /// itself does not believe.
    ///
    /// ⛔⛔ **AND A TAKE NEVER LOOPS** — R1 (review item 3), the owner's
    /// decision of 2026-09-25: loop off while recording. ▶ A take that wrapped
    /// wrote every pass back to back into the audio file while the MIDI take
    /// stamped each note with the wrapped position, so the two takes of one
    /// performance disagreed. Recording now runs straight on past the loop's
    /// end, audio and MIDI alike; the loop still applies to playback.
    ///
    /// ⛔⛔ **AND A LOOP MARKER THE PLAYHEAD WILL GO BACK FROM IS A LOOP** —
    /// TASK-437S. ▶ Reported here, so the engine hands it to the worker (which
    /// then reads across it seamlessly, as across the brace), to the plan
    /// (which ends the span before the wrap at its end) and to every hosted
    /// plugin's cycle — one answer for all of them.
    #[must_use]
    pub fn active_loop(&self) -> Option<LoopRegion> {
        if !self.markers_live() {
            return None;
        }
        match self.next_stop() {
            Some(Stop {
                then: Then::Wrap(region),
                ..
            }) => Some(region),
            _ => self.loop_region.filter(|region| region.enabled),
        }
    }

    /// ⚠ Neither the brace nor a marker acts during a count-in or a take.
    fn markers_live(&self) -> bool {
        !matches!(self.state, State::CountingIn | State::Recording)
    }

    /// ⛔ **Where the moving playhead has to stop its run next, and what then**
    /// — the brace's end while it is inside it, or the first marker cue that
    /// acts. ⛔ The audio thread: a binary search and a few steps.
    fn next_stop(&self) -> Option<Stop> {
        if !self.markers_live() {
            return None;
        }
        let brace = self.loop_region.filter(|region| region.enabled);
        let span = brace.map(|region| {
            (
                region.start.saturating_mul(SUBTICKS_PER_TICK),
                region.end.saturating_mul(SUBTICKS_PER_TICK),
            )
        });
        if let Some(stop) = self.next_cue(span) {
            return Some(stop);
        }
        let (region, (start, end)) = brace.zip(span)?;
        (self.position >= start && self.position < end).then_some(Stop {
            at: end,
            then: Then::Wrap(region),
        })
    }

    /// ⛔⛔ **The first marker cue that acts**, given the brace in subticks.
    ///
    /// ⛔ **The brace wins.** With the playhead short of its end, a cue at or
    /// past the end is never reached — the playhead goes round first — and a
    /// cue reached inside it acts only if it keeps the playhead inside: the
    /// producer braced those bars to hear them. ⚠ At most two cues are passed
    /// over that way (the one segment that straddles each end), so this stays
    /// a few steps on the audio thread however many markers there are.
    fn next_cue(&self, brace: Option<(u64, u64)>) -> Option<Stop> {
        for cue in self.markers.after(self.position) {
            let at = cue.at.saturating_mul(SUBTICKS_PER_TICK);
            let (then, lands) = match cue.kind {
                CueKind::Wrap { start } => (
                    Then::Wrap(LoopRegion {
                        start,
                        end: cue.at,
                        enabled: true,
                    }),
                    Some(start.saturating_mul(SUBTICKS_PER_TICK)),
                ),
                CueKind::Jump { to } => {
                    let to = to.saturating_mul(SUBTICKS_PER_TICK);
                    (Then::Jump { to }, Some(to))
                }
                CueKind::Pause => (Then::Pause, None),
            };
            if let Some((start, end)) = brace.filter(|&(_, end)| self.position < end) {
                if at >= end {
                    return None;
                }
                if at > start && lands.is_some_and(|to| !(start..end).contains(&to)) {
                    continue;
                }
            }
            return Some(Stop { at, then });
        }
        None
    }

    /// Finds every beat crossed in this block and where it landed.
    ///
    /// ⚠ `skip` is how many leading spans were **parked** — a pre-roll block
    /// pushes one span that does not move, and this arithmetic is about spans
    /// that do.
    fn collect_clicks(&self, from: u64, frames: usize, skip: usize, timeline: &mut BlockTimeline) {
        if frames == 0 {
            return;
        }
        let signature = self.signatures.at(from / SUBTICKS_PER_TICK);
        let beat = signature.subticks_per_beat().max(1);
        let bar = signature.subticks_per_bar().max(1);

        // ⚠ **The spans are copied out before the loop**, not borrowed through
        // it. `push_click` needs `&mut timeline` and `spans()` hands out a `&`,
        // and the borrow checker is right to refuse — pushing can set
        // `overflowed`, which is a field the iteration is reading past. A fixed
        // array copy, not a `Vec`: this is the audio thread.
        let mut spans = [Span::default(); MAX_SPANS];
        let count = timeline.span_count.min(MAX_SPANS);
        spans[..count].copy_from_slice(&timeline.spans[..count]);
        // ⛔ TASK-437S: **nor the still tail after a Pause marker**, for the
        // same reason as the parked span — it did not move.
        let count = timeline.paused_at.map_or(count, |frame| {
            spans[..count].partition_point(|span| span.start_frame < frame)
        });

        // ⚠ Walked over the spans rather than over the block, so a click after
        // a loop wrap lands on the frame it really falls on.
        for span in &spans[skip.min(count)..count] {
            let rate = self
                .tempo
                .subticks_per_sample(span.start_subtick / SUBTICKS_PER_TICK, self.sample_rate);
            if rate <= 0.0 {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            // ⚠ Saturating, like everything else in this file. `transport_locate`
            // takes an arbitrary `u64` from the frontend and `Controls::locate`
            // clamps only against the sentinel, so a position near `u64::MAX`
            // reaches here — where a debug build panicked *inside the audio
            // callback*, unwinding across an FFI boundary, and a release build
            // wrapped and scattered clicks at unrelated frames.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let moved = (rate * span.frames as f64) as u64;
            let span_end = span.start_subtick.saturating_add(moved);
            let first = span.start_subtick.div_ceil(beat).saturating_mul(beat);
            let mut at = first;
            while at < span_end {
                #[allow(
                    clippy::cast_precision_loss,
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss
                )]
                let offset = ((at - span.start_subtick) as f64 / rate) as usize;
                timeline.push_click(Click {
                    frame: span.start_frame + offset.min(span.frames.saturating_sub(1)),
                    accent: at.is_multiple_of(bar),
                });
                // ⛔ **The step is checked too.** Making `span_end` and `first`
                // saturating was not enough — the loop's own increment was
                // still a plain add, and `first` can legitimately land one
                // `beat` short of `u64::MAX`. In a debug build that panics
                // inside the audio callback; in release it WRAPS, `at` becomes
                // small, the condition is true again, and the callback spins
                // through 10^11 iterations. **An infinite loop on the audio
                // thread is worse than the panic it replaced.**
                let Some(next) = at.checked_add(beat) else {
                    break;
                };
                at = next;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn rolling() -> Transport {
        let mut transport = Transport::new(RATE);
        transport.play();
        transport
    }

    #[test]
    fn a_stopped_transport_still_renders_a_block_and_does_not_move() {
        // ⚠ A stopped DAW still passes input through for monitoring, so the
        // graph still has to be given a span.
        let mut transport = Transport::new(RATE);
        let timeline = transport.advance(256);
        assert_eq!(timeline.spans().len(), 1);
        assert_eq!(timeline.spans()[0].frames, 256);
        assert_eq!(transport.position(), 0);
    }

    #[test]
    fn one_second_at_120_bpm_is_two_beats() {
        // ⚠ **250 frames, not 256.** The first version ran `RATE / 256` blocks,
        // which is 187 whole ones — 47 872 frames, not a second — and read
        // 1 914 ticks where it wanted 1 920. The transport was right and the
        // test's arithmetic was wrong, which is the more dangerous of the two
        // ways round: the obvious "fix" is to widen the tolerance until it
        // passes, and then the gate no longer measures anything.
        let mut transport = rolling();
        const BLOCK: usize = 250;
        assert_eq!(RATE as usize % BLOCK, 0, "the block must divide the rate");
        for _ in 0..(RATE as usize / BLOCK) {
            let _ = transport.advance(BLOCK);
        }
        // Two quarter notes at 120 BPM.
        let expected = 2 * u64::from(PPQ);
        let ticks = transport.tick();
        assert!(
            ticks.abs_diff(expected) <= 1,
            "after one second: {ticks} ticks, expected {expected}"
        );
    }

    #[test]
    fn the_fraction_carried_between_blocks_stops_the_playhead_drifting() {
        // ⛔ THE drift test. 100 frames at 48 kHz and 120 BPM is 3 200 subticks
        // and a fraction; dropping it loses up to a subtick per block, which is
        // a tick every three seconds and a beat over an hour. Watched failing
        // with `self.remainder = 0.0` in place of the carry.
        let mut transport = rolling();
        let blocks = 4_800; // ten seconds in 100-frame blocks
        for _ in 0..blocks {
            let _ = transport.advance(100);
        }
        let expected = 20 * u64::from(PPQ); // ten seconds = twenty beats
        let ticks = transport.tick();
        assert!(
            ticks.abs_diff(expected) <= 1,
            "drifted to {ticks} ticks over ten seconds, expected {expected}"
        );
    }

    #[test]
    fn seconds_are_derived_from_the_tempo_map_not_stored() {
        let mut transport = Transport::new(RATE);
        transport.locate_tick(u64::from(PPQ) * 4); // four beats
        assert!((transport.seconds() - 2.0).abs() < 1e-9, "at 120 BPM");

        // ⛔ Change the tempo and the *same tick* is a different second. That is
        // the whole reason ticks are the unit of truth.
        transport.set_tempo(TempoMap::new(60.0));
        assert!((transport.seconds() - 4.0).abs() < 1e-9, "at 60 BPM");
    }

    #[test]
    fn a_tempo_change_partway_through_moves_only_what_follows_it() {
        let mut tempo = TempoMap::new(120.0);
        tempo.set(TempoPoint {
            tick: u64::from(PPQ) * 4,
            bpm: 60.0,
            curve: TempoCurve::Instant,
        });
        // Four beats at 120 (2 s) then four at 60 (4 s).
        assert!((tempo.seconds_at(u64::from(PPQ) * 4) - 2.0).abs() < 1e-9);
        assert!((tempo.seconds_at(u64::from(PPQ) * 8) - 6.0).abs() < 1e-9);
    }

    #[test]
    fn a_linear_ramp_is_integrated_rather_than_averaged() {
        // ⛔ Time is the integral of 1/bpm, not of bpm. Averaging the endpoints
        // — the obvious implementation — is wrong by about 4% over a 2:1 ramp,
        // which is a quarter of a second in a six-second accelerando and is
        // audible against a click.
        let mut tempo = TempoMap::new(60.0);
        tempo.points[0].curve = TempoCurve::Linear;
        tempo.set(TempoPoint {
            tick: u64::from(PPQ) * 4,
            bpm: 120.0,
            curve: TempoCurve::Instant,
        });

        let exact = tempo.seconds_at(u64::from(PPQ) * 4);
        let naive_average = 4.0 * 60.0 / 90.0; // the wrong answer: mean of 60 and 120
        assert!(
            (exact - naive_average).abs() > 0.05,
            "the ramp was averaged, not integrated: {exact} vs {naive_average}"
        );
        // The harmonic answer: 4 quarters * 60 / (60/ln 2) = 4 * ln 2 ≈ 2.7726
        assert!(
            (exact - 4.0 * std::f64::consts::LN_2).abs() < 1e-9,
            "{exact}"
        );
    }

    #[test]
    fn a_loop_wraps_inside_the_block_rather_than_at_the_end_of_it() {
        // ⛔ THE test this module exists for. A loop end that falls mid-block
        // must cut the block; the naive transport advances the whole block and
        // then notices, which is up to 10.7 ms of the wrong bar at 512 frames,
        // on every single repeat.
        let mut transport = rolling();
        assert!(transport.set_loop(Some(LoopRegion {
            start: 0,
            end: 4, // four ticks — deliberately tiny, so it lands mid-block
            enabled: true,
        })));

        let timeline = transport.advance(512);
        assert!(timeline.wrapped, "it never wrapped");
        assert!(
            timeline.spans().len() > 1,
            "the block was not cut at the loop point: {:?}",
            timeline.spans()
        );
        // Every span starts inside the region.
        for span in timeline.spans() {
            assert!(
                span.start_subtick < 4 * SUBTICKS_PER_TICK,
                "a span started outside the loop: {span:?}"
            );
        }
    }

    #[test]
    fn the_spans_of_a_block_cover_it_exactly_once() {
        // ⚠ The renderer walks these. A gap is a block of silence; an overlap is
        // a block rendered twice, which is a burst of noise.
        let mut transport = rolling();
        transport.set_loop(Some(LoopRegion {
            start: 0,
            end: 6,
            enabled: true,
        }));
        let timeline = transport.advance(512);

        let mut expected = 0_usize;
        for span in timeline.spans() {
            assert_eq!(
                span.start_frame, expected,
                "spans do not join: {timeline:?}"
            );
            expected += span.frames;
        }
        assert_eq!(expected, 512, "the spans do not cover the block");
    }

    #[test]
    fn a_loop_too_short_for_the_block_says_so_rather_than_truncating() {
        // ⛔ Build Philosophy §5. Eight wraps is the ceiling; a loop of one tick
        // at 512 frames wraps far more, and the engine has to say it cannot
        // represent that rather than render three of the repeats.
        let mut transport = rolling();
        transport.set_loop(Some(LoopRegion {
            start: 0,
            end: 1,
            enabled: true,
        }));
        let timeline = transport.advance(2048);
        assert!(timeline.overflowed, "it truncated in silence");
        // ⚠ And it still covers the block. An overflow is a fidelity limit, not
        // a dropout.
        let covered: usize = timeline.spans().iter().map(|span| span.frames).sum();
        assert_eq!(covered, 2048);
    }

    /// ⛔⛔ **A COUNT-IN NEVER LOOPS, AND ANYTHING THAT ASKS MUST BE TOLD SO.**
    ///
    /// ▶ `loop_boundary` has always known this. What did not was the code that
    /// hands a hosted plugin its transport: it asked
    /// `loop_region().filter(|r| r.enabled)` — the same question minus this arm
    /// — so during a count-in a VST 3 got `kCycleActive` and a CLAP got
    /// `IS_LOOP_ACTIVE` while the transport was deliberately not looping.
    ///
    /// ⚠ `active_loop` is now the one answer, and `next_stop` keeps the same
    /// rule (`markers_live`).
    #[test]
    fn a_count_in_is_not_looping_however_enabled_the_loop_is() {
        let mut transport = Transport::new(RATE);
        transport.set_loop(Some(LoopRegion {
            start: 0,
            end: 16,
            enabled: true,
        }));
        transport.play();
        assert!(
            transport.active_loop().is_some(),
            "rolling with an enabled loop IS looping"
        );

        transport.stop();
        transport.set_count_in(CountIn::bars(1));
        transport.record();
        assert_eq!(transport.state(), State::CountingIn, "the count-in started");
        assert!(
            transport.active_loop().is_none(),
            "a count-in never loops, so nothing may be told that it does"
        );
    }

    /// ⛔⛔ **R1 (review item 3) — RECORDING IGNORES THE LOOP.** Owner's
    /// decision, 2026-09-25: loop off while recording.
    ///
    /// ▶ With the loop on, a take wrapped with the transport: the audio take
    /// wrote every pass back to back while the MIDI take's positions folded
    /// onto one pass, so the two takes of one performance disagreed. A take
    /// now runs straight on past the loop's end, audio and MIDI alike; the loop
    /// still applies to playback.
    #[test]
    fn recording_plays_straight_through_an_enabled_loop() {
        let mut transport = Transport::new(RATE);
        transport.set_loop(Some(LoopRegion {
            start: 0,
            end: 16,
            enabled: true,
        }));
        transport.record();
        assert_eq!(transport.state(), State::Recording);
        assert!(
            transport.active_loop().is_none(),
            "a take is looping — nothing may be told that it does"
        );
        let mut wrapped = false;
        for _ in 0..64 {
            wrapped |= transport.advance(512).wrapped;
        }
        assert!(!wrapped, "⛔ the take wrapped at the loop's end");
        assert!(
            transport.position() > 16 * SUBTICKS_PER_TICK,
            "⛔ the take is back inside the loop at {}",
            transport.position()
        );

        // ⚠ And stopping the take gives the loop back to playback.
        transport.stop();
        transport.locate(0);
        transport.play();
        assert!(transport.active_loop().is_some(), "playback lost its loop");
    }

    #[test]
    fn a_disabled_loop_does_not_wrap() {
        let mut transport = rolling();
        transport.set_loop(Some(LoopRegion {
            start: 0,
            end: 4,
            enabled: false,
        }));
        let timeline = transport.advance(512);
        assert!(!timeline.wrapped);
        assert_eq!(timeline.spans().len(), 1);
    }

    #[test]
    fn a_backwards_loop_is_refused_rather_than_silently_swapped() {
        // ⚠ Swapping the handles is how a user who dragged the wrong one gets a
        // loop they did not ask for and cannot see is backwards.
        let mut transport = rolling();
        assert!(!transport.set_loop(Some(LoopRegion {
            start: 100,
            end: 100,
            enabled: true,
        })));
        assert!(transport.loop_region().is_none());
    }

    #[test]
    fn a_locate_outside_the_loop_does_not_get_dragged_back_in() {
        // ⚠ Auditioning the bar before the loop is a thing producers do
        // constantly. The wrap only applies once the playhead is inside.
        let mut transport = rolling();
        transport.set_loop(Some(LoopRegion {
            start: 100,
            end: 200,
            enabled: true,
        }));
        transport.locate_tick(10);
        let timeline = transport.advance(256);
        assert!(!timeline.wrapped);
        assert!(transport.tick() < 100);
    }

    /// How many subticks a number of bars is, at the metre this transport is in.
    ///
    /// ⚠ Written out here rather than asked of the transport, so a test that
    /// says *two bars* is measuring against arithmetic it can see rather than
    /// against the function it is testing.
    fn bars(transport: &Transport, count: u64) -> u64 {
        transport.signatures().at(0).subticks_per_bar() * count
    }

    #[test]
    fn a_count_in_of_nothing_is_the_default_and_records_on_the_press() {
        // ⛔ Owner's requirement: Record means record, on the press. A count-in
        // happens only when one has been switched on in Settings.
        let transport = Transport::new(RATE);
        assert_eq!(transport.count_in(), CountIn::Off);
        assert_eq!(transport.count_in_distance(), 0);
    }

    #[test]
    fn a_count_in_from_a_preferences_file_is_bounded() {
        // ⛔ Untrusted input. Part of a count-in moves the playhead BACKWARDS,
        // and an unbounded one moves it somewhere the producer cannot see it
        // went — and the rest of it parks the playhead for that long.
        let mut transport = Transport::new(RATE);
        transport.set_count_in(CountIn::bars(u32::MAX));
        assert_eq!(transport.count_in(), CountIn::Bars(MAX_COUNT_IN_BARS));
        assert_eq!(transport.count_in_distance(), MAX_COUNT_IN_SUBTICKS);

        transport.set_count_in(CountIn::seconds(u32::MAX));
        assert_eq!(transport.count_in(), CountIn::Seconds(MAX_COUNT_IN_SECONDS));
        assert_eq!(transport.count_in_distance(), MAX_COUNT_IN_SUBTICKS);

        // ⚠ Zero is off, not a count-in of nothing: the picker's first entry
        // and an amount of zero must mean the same thing.
        assert_eq!(CountIn::bars(0), CountIn::Off);
        assert_eq!(CountIn::seconds(0), CountIn::Off);
    }

    #[test]
    fn recording_with_a_count_in_moves_the_playhead_back_not_forward() {
        // ⛔ A count-in that pushed the start later would put the first note
        // after the bar line the producer was counting into.
        let mut transport = Transport::new(RATE);
        transport.set_count_in(CountIn::bars(2));
        transport.locate_tick(u64::from(PPQ) * 8); // bar 3 in 4/4
        transport.record();

        assert_eq!(transport.state(), State::CountingIn);
        assert!(
            transport.tick() < u64::from(PPQ) * 8,
            "the count-in moved forward"
        );
        assert!(!transport.state().is_writing(), "it wrote during the count");
    }

    #[test]
    fn the_count_in_hands_over_to_recording_at_the_right_place() {
        let mut transport = Transport::new(RATE);
        transport.set_count_in(CountIn::bars(1));
        transport.locate_tick(u64::from(PPQ) * 4);
        transport.record();
        assert_eq!(transport.state(), State::CountingIn);

        // One bar at 120 BPM in 4/4 is two seconds.
        for _ in 0..(RATE as usize * 2 / 128 + 2) {
            let _ = transport.advance(128);
        }
        assert_eq!(transport.state(), State::Recording);
        assert!(transport.state().is_writing());
    }

    #[test]
    fn stop_leaves_the_playhead_and_stopping_again_goes_home() {
        // ⛔ Owner's requirement, 2026-08-27. The first press leaves the
        // playhead where it stopped — that is what makes *"listen to that
        // again"* work. The second, while already stopped, returns to the start.
        let mut transport = rolling();
        transport.locate_tick(u64::from(PPQ) * 12);
        transport.press_stop();

        assert_eq!(transport.state(), State::Stopped);
        assert_eq!(
            transport.tick(),
            u64::from(PPQ) * 12,
            "the first Stop threw the position away"
        );

        transport.press_stop();
        assert_eq!(transport.tick(), 0, "the second Stop did not go home");
    }

    #[test]
    fn stop_pressed_during_a_count_in_stops_it_where_it_is() {
        // ⚠ A count-in is rolling, so the first press is an ordinary stop —
        // it must not also jump home, or abandoning a take would lose the
        // position the producer was about to record at.
        let mut transport = Transport::new(RATE);
        transport.locate_tick(u64::from(PPQ) * 8);
        transport.set_count_in(CountIn::bars(1));
        transport.record();
        assert_eq!(transport.state(), State::CountingIn);

        transport.press_stop();
        assert_eq!(transport.state(), State::Stopped);
        assert_ne!(
            transport.tick(),
            0,
            "abandoning a take threw the position away"
        );
    }

    #[test]
    fn a_device_failure_stops_without_ever_moving_the_playhead() {
        // ⛔ **The reason `stop` and `press_stop` are two functions.** An
        // interface that drops out stops the transport, and a producer coming
        // back to find their position thrown away would have lost their place
        // through no action of their own. Only a *press* toggles.
        let mut transport = rolling();
        transport.locate_tick(u64::from(PPQ) * 20);
        transport.stop();
        transport.stop();
        assert_eq!(transport.tick(), u64::from(PPQ) * 20);
    }

    #[test]
    fn recording_with_no_count_in_starts_immediately() {
        let mut transport = Transport::new(RATE);
        transport.record();
        assert_eq!(transport.state(), State::Recording);
        assert_eq!(transport.position(), 0);
    }

    #[test]
    fn the_metronome_clicks_on_every_beat_and_accents_the_downbeat() {
        let mut transport = rolling();
        transport.set_metronome(true);

        // Two seconds at 120 BPM in 4/4: four beats, two of them downbeats.
        let mut clicks = 0;
        let mut accents = 0;
        for _ in 0..(RATE as usize * 2 / 128) {
            let timeline = transport.advance(128);
            clicks += timeline.clicks().len();
            accents += timeline.clicks().iter().filter(|c| c.accent).count();
        }
        assert_eq!(clicks, 4, "expected four beats in two seconds at 120 BPM");
        // ⚠ Bar 1 beat 1 is at tick 0, which the first block crosses.
        assert_eq!(accents, 1, "expected one downbeat in two seconds of 4/4");
    }

    #[test]
    fn a_click_lands_on_the_frame_it_falls_on() {
        // ⛔ Sample-accurate, like the loop. A metronome quantised to the block
        // is up to 2.7 ms out at 128 frames — audible as a flam against a
        // recorded take.
        let mut transport = rolling();
        transport.set_metronome(true);
        // Start just before beat two so the click lands inside the block.
        transport.locate(SUBTICKS_PER_QUARTER - 100);
        let timeline = transport.advance(512);
        assert_eq!(timeline.clicks().len(), 1, "{:?}", timeline.clicks());
        let click = timeline.clicks()[0];
        assert!(click.frame < 8, "the click was late: frame {}", click.frame);
    }

    #[test]
    fn the_metronome_is_silent_when_it_is_off() {
        let mut transport = rolling();
        let timeline = transport.advance(RATE as usize / 2);
        assert!(timeline.clicks().is_empty());
    }

    #[test]
    fn the_count_in_clicks_even_with_the_metronome_off() {
        // ⛔ A count-in with no click is a count-in of nothing. It is the one
        // case where the metronome plays whatever the setting says.
        let mut transport = Transport::new(RATE);
        transport.set_metronome(false);
        transport.set_count_in(CountIn::bars(1));
        transport.locate_tick(u64::from(PPQ) * 4);
        transport.record();

        let mut clicks = 0;
        for _ in 0..(RATE as usize / 128) {
            clicks += transport.advance(128).clicks().len();
        }
        assert!(clicks > 0, "the count-in was silent");
    }

    // ── The count-in at the start of a session ─────────────────────────────
    //
    // ⛔ **The defect these exist for was silent, and it defeated a ticked
    // task.** The count-in was implemented by moving the playhead *backwards* so
    // the take still began where the producer asked. At position 0 there is
    // nowhere to move back to: `saturating_sub` gave 0, `record_from` was also
    // 0, and the handover check `position >= record_from` was `0 >= 0` — true on
    // the very next block. So with four bars chosen in Settings, pressing Record
    // at the start of a session gave **no count-in at all**. That is the most
    // common case there is, and the whole suite was green over it.

    #[test]
    fn a_count_in_at_the_start_of_a_session_counts_the_whole_thing_off() {
        let mut transport = Transport::new(RATE);
        transport.set_count_in(CountIn::bars(4));
        transport.record();

        assert_eq!(transport.state(), State::CountingIn);
        assert_eq!(
            transport.pre_roll(),
            bars(&transport, 4),
            "the count-in was dropped instead of parked"
        );

        // ⛔ **It does not hand over on the next block.** That was the bug.
        let _ = transport.advance(128);
        assert_eq!(
            transport.state(),
            State::CountingIn,
            "recording began on the block after the press"
        );
        assert!(!transport.state().is_writing());
        assert_eq!(transport.position(), 0, "the playhead left tick zero");
    }

    #[test]
    fn the_parked_count_in_runs_for_as_long_as_it_was_asked_for() {
        // Four bars of 4/4 at 120 BPM is eight seconds.
        let mut transport = Transport::new(RATE);
        transport.set_count_in(CountIn::bars(4));
        transport.record();

        const BLOCK: usize = 128;
        let mut blocks = 0_usize;
        while transport.state() == State::CountingIn && blocks < RATE as usize * 20 / BLOCK {
            let _ = transport.advance(BLOCK);
            blocks += 1;
        }

        assert_eq!(transport.state(), State::Recording, "it never handed over");
        #[allow(clippy::cast_precision_loss)]
        let seconds = (blocks * BLOCK) as f64 / f64::from(RATE);
        assert!(
            (seconds - 8.0).abs() < 0.05,
            "four bars at 120 BPM is eight seconds, not {seconds:.3}"
        );
        // ⛔ **And the take begins where it was asked for**, which is the whole
        // reason the count-in does not simply push the start later.
        assert_eq!(transport.tick(), 0, "the take did not begin at bar 1");
    }

    #[test]
    fn a_count_in_takes_the_room_it_has_and_parks_the_rest() {
        // ⚠ Recording from bar 2 with a four-bar count used to get ONE bar:
        // the roll-back saturated at zero and the other three were lost.
        let mut transport = Transport::new(RATE);
        transport.set_count_in(CountIn::bars(4));
        transport.locate_tick(u64::from(PPQ) * 4); // bar 2
        transport.record();

        assert_eq!(
            transport.position(),
            0,
            "it did not roll back as far as it could"
        );
        assert_eq!(
            transport.pre_roll(),
            bars(&transport, 3),
            "the three bars with no room behind them were dropped"
        );
    }

    #[test]
    fn a_count_in_with_room_behind_it_never_parks() {
        // ⚠ The move-back is still right when there is somewhere to move: the
        // producer hears the lead into their own song rather than four bars of
        // clicks over silence.
        let mut transport = Transport::new(RATE);
        transport.set_count_in(CountIn::bars(2));
        transport.locate_tick(u64::from(PPQ) * 32); // bar 9
        transport.record();

        assert_eq!(transport.pre_roll(), 0, "it parked when it had room");
        assert_eq!(transport.tick(), u64::from(PPQ) * 24, "bar 7");
    }

    #[test]
    fn the_parked_count_in_clicks_every_beat_and_accents_every_bar() {
        // ⛔ A count-in with no click is a count-in of nothing — and a parked
        // one draws its clicks from nowhere else, because the playhead is not
        // moving for `collect_clicks` to find beats under.
        let mut transport = Transport::new(RATE);
        transport.set_metronome(false);
        transport.set_count_in(CountIn::bars(2));
        transport.record();

        let mut clicks = 0_usize;
        let mut accents = 0_usize;
        const BLOCK: usize = 128;
        while transport.state() == State::CountingIn && clicks < 64 {
            let timeline = transport.advance(BLOCK);
            clicks += timeline.clicks().len();
            accents += timeline
                .clicks()
                .iter()
                .filter(|click| click.accent)
                .count();
        }

        // ⚠ Eight beats in two bars of 4/4. The eighth is the downbeat the
        // take starts on, and it belongs to the timeline rather than to the
        // count — so the parked phase contributes seven and the first rolling
        // block contributes the eighth.
        assert_eq!(clicks, 8, "expected a click on every beat of two bars");
        assert_eq!(accents, 2, "expected a downbeat at the top of each bar");
    }

    #[test]
    fn a_bar_count_in_is_measured_in_the_metre_where_recording_begins() {
        // ⛔ Owner's requirement, and item 6 of the gate: a producer counting
        // into a 7/8 section wants seven eighths. Resolved at Record, because
        // that is the only moment the position is known.
        let mut transport = Transport::new(RATE);
        let mut signatures = TimeSignatureMap::default();
        signatures.set(u64::from(PPQ) * 8, TimeSignature::new(7, 8));
        transport.set_signatures(signatures);
        transport.set_count_in(CountIn::bars(1));

        transport.locate_tick(0);
        assert_eq!(
            transport.count_in_distance(),
            TimeSignature::new(4, 4).subticks_per_bar(),
            "at bar 1 it is a 4/4 bar"
        );

        // A bar of 7/8 later in the same project.
        transport.locate_tick(u64::from(PPQ) * 8 + u64::from(PPQ) * 7 / 2);
        assert_eq!(
            transport.count_in_distance(),
            TimeSignature::new(7, 8).subticks_per_bar(),
            "in the 7/8 section it is a 7/8 bar"
        );
    }

    #[test]
    fn a_seconds_count_in_is_measured_in_the_tempo_where_recording_begins() {
        // ⛔ Item 6 of the gate, exactly. The distance used to be computed once,
        // when the Settings panel was touched, against whatever project was open
        // — so choosing *3 seconds* at the template's 120 BPM and then opening a
        // 60 BPM project gave a count-in of a second and a half.
        let mut transport = Transport::new(RATE);
        transport.set_count_in(CountIn::seconds(3));
        transport.locate_tick(u64::from(PPQ) * 64);

        transport.set_tempo(TempoMap::new(120.0));
        assert_eq!(
            transport.count_in_distance(),
            SUBTICKS_PER_QUARTER * 6,
            "three seconds at 120 BPM is six quarters"
        );

        transport.set_tempo(TempoMap::new(60.0));
        assert_eq!(
            transport.count_in_distance(),
            SUBTICKS_PER_QUARTER * 3,
            "three seconds at 60 BPM is three quarters, and it is still three seconds"
        );
    }

    #[test]
    fn a_seconds_count_in_that_runs_off_the_front_is_still_that_many_seconds() {
        // ⚠ Three seconds at 120 BPM is six quarters, and there is only one
        // quarter of timeline behind the playhead. The other five are parked.
        let mut transport = Transport::new(RATE);
        transport.set_count_in(CountIn::seconds(3));
        transport.locate(SUBTICKS_PER_QUARTER);
        transport.record();

        assert_eq!(transport.position(), 0);
        assert_eq!(transport.pre_roll(), SUBTICKS_PER_QUARTER * 5);
    }

    #[test]
    fn play_and_stop_abandon_a_parked_count_in() {
        // ⚠ Pressing Play during a count-in is a producer saying *never mind
        // the take*. A pre-roll left running would park the playhead for four
        // bars of silent Play.
        let mut transport = Transport::new(RATE);
        transport.set_count_in(CountIn::bars(4));

        transport.record();
        transport.play();
        assert_eq!(transport.pre_roll(), 0);

        transport.record();
        transport.stop();
        assert_eq!(transport.pre_roll(), 0);
    }

    #[test]
    fn the_count_in_choice_survives_the_word_it_crosses_on() {
        // ⛔ Mode and amount travel to the audio thread in ONE atomic. Two
        // would be two writes, and a block that fell between them would count in
        // *four seconds* when the producer had asked for *four bars*.
        for choice in [
            CountIn::Off,
            CountIn::Seconds(3),
            CountIn::Seconds(MAX_COUNT_IN_SECONDS),
            CountIn::Bars(1),
            CountIn::Bars(MAX_COUNT_IN_BARS),
        ] {
            assert_eq!(CountIn::from_bits(choice.to_bits()), choice);
        }
        // ⚠ A word this build does not recognise is off, which is the safe
        // direction: no count-in rather than an arbitrary one.
        assert_eq!(CountIn::from_bits(u64::MAX), CountIn::Off);
    }

    #[test]
    fn the_seconds_inverse_agrees_with_the_seconds_it_inverts() {
        // ⛔ `tick_at_seconds` is bisected over `seconds_at` precisely so the
        // two cannot disagree — including across a tempo change, where a naive
        // `seconds * bpm * PPQ / 60` is wrong by the whole difference.
        let mut tempo = TempoMap::new(120.0);
        tempo.set(TempoPoint {
            tick: u64::from(PPQ) * 8,
            bpm: 60.0,
            curve: TempoCurve::Instant,
        });

        for tick in [
            0_u64,
            100,
            u64::from(PPQ) * 4,
            u64::from(PPQ) * 8,
            u64::from(PPQ) * 40,
        ] {
            let seconds = tempo.seconds_at(tick);
            let back = tempo.tick_at_seconds(seconds);
            assert!(
                back.abs_diff(tick) <= 1,
                "{tick} ticks is {seconds} s, which came back as {back}"
            );
        }

        // ⚠ Nothing before the start, and `NaN` lands there too.
        assert_eq!(tempo.tick_at_seconds(-1.0), 0);
        assert_eq!(tempo.tick_at_seconds(f64::NAN), 0);
    }

    #[test]
    fn the_project_timing_replaces_the_engine_default_without_freeing_anything() {
        // ⛔ Nothing pushed the project's tempo map or metre map into the
        // engine before this: the transport ran at its default 120 BPM in 4/4
        // whatever the project said. ⚠ The swap is what keeps the old maps
        // alive to be freed off the audio thread — see `schedule`.
        let mut transport = Transport::new(RATE);
        let mut arrived = Timing {
            tempo: TempoMap::new(60.0),
            signatures: TimeSignatureMap::new(TimeSignature::new(7, 8)),
            loop_region: None,
            markers: MarkerMap::default(),
        };

        transport.swap_timing(&mut arrived);

        assert!((transport.tempo().bpm_at(0) - 60.0).abs() < f64::EPSILON);
        assert_eq!(transport.signatures().at(0), TimeSignature::new(7, 8));
        // ⚠ The old maps came back out, rather than being dropped in place.
        assert!((arrived.tempo.bpm_at(0) - 120.0).abs() < f64::EPSILON);
        assert_eq!(arrived.signatures.at(0), TimeSignature::new(4, 4));
    }

    /// ⛔⛔ **THE LOOP CROSSES WITH THE TIMING, AND THEN THE TRANSPORT WRAPS.**
    ///
    /// ▶ `set_loop` had no production caller: the ruler's loop brace was a
    /// picture. This is the handover the product now uses.
    #[test]
    fn the_projects_loop_arrives_with_its_timing_and_the_playhead_wraps() {
        let mut transport = Transport::new(RATE);
        let region = LoopRegion {
            start: 0,
            end: u64::from(PPQ),
            enabled: true,
        };
        let mut arrived = Timing {
            tempo: TempoMap::new(120.0),
            signatures: TimeSignatureMap::default(),
            loop_region: Some(region),
            ..Timing::default()
        };
        transport.swap_timing(&mut arrived);
        assert_eq!(transport.loop_region(), Some(region));

        // One beat at 120 BPM is 24 000 frames; play a beat and a half.
        transport.play();
        let mut wrapped = false;
        for _ in 0..(36_000 / 500) {
            wrapped |= transport.advance(500).wrapped;
        }
        assert!(wrapped, "the transport played straight through its loop");
        assert!(
            transport.position() < u64::from(PPQ) * SUBTICKS_PER_TICK,
            "the playhead is past the loop end"
        );

        // ⚠ And switching it off is a change that arrives too.
        let mut off = Timing {
            loop_region: Some(LoopRegion {
                enabled: false,
                ..region
            }),
            ..Timing::default()
        };
        transport.swap_timing(&mut off);
        assert!(
            transport.active_loop().is_none(),
            "the loop could not be switched off"
        );
    }

    /// ⛔ **A backwards loop from a hostile file is refused, not trusted** —
    /// the rule `set_loop` already states, kept on the new door.
    #[test]
    fn a_backwards_loop_in_the_timing_is_no_loop() {
        let mut transport = Transport::new(RATE);
        let mut arrived = Timing {
            loop_region: Some(LoopRegion {
                start: 960,
                end: 960,
                enabled: true,
            }),
            ..Timing::default()
        };
        transport.swap_timing(&mut arrived);
        assert!(transport.active_loop().is_none());
    }

    #[test]
    fn bars_and_beats_count_from_one() {
        // ⚠ Bar 0 beat 0 is an off-by-one waiting to reach a ruler, a locator
        // and a bounce range.
        let map = TimeSignatureMap::default();
        assert_eq!(map.bar_beat(0), (1, 1));
        assert_eq!(map.bar_beat(SUBTICKS_PER_QUARTER), (1, 2));
        assert_eq!(map.bar_beat(SUBTICKS_PER_QUARTER * 4), (2, 1));
    }

    #[test]
    fn a_metre_change_restarts_the_bar_count_from_where_it_happens() {
        let mut map = TimeSignatureMap::default();
        // Two bars of 4/4, then 3/4.
        map.set(u64::from(PPQ) * 8, TimeSignature::new(3, 4));
        assert_eq!(map.bar_beat(SUBTICKS_PER_QUARTER * 8), (3, 1));
        assert_eq!(map.bar_beat(SUBTICKS_PER_QUARTER * 11), (4, 1));
    }

    #[test]
    fn an_impossible_time_signature_is_repaired_rather_than_trusted() {
        // ⛔ Untrusted project file. A denominator of 5 is not a time signature
        // and a numerator of 0 is an infinite loop in every bar-counting
        // routine downstream.
        assert_eq!(TimeSignature::new(4, 5).denominator, 4);
        assert_eq!(TimeSignature::new(0, 4).numerator, 1);
    }

    #[test]
    fn an_impossible_tempo_is_clamped_rather_than_trusted() {
        // ⛔ `bpm: 0.0` makes the transport never move; a huge one overflows the
        // conversion. Both come out of a corrupt file.
        let map = TempoMap::new(0.0);
        assert!(map.bpm_at(0) >= MIN_BPM);
        let map = TempoMap::new(1e9);
        assert!(map.bpm_at(0) <= MAX_BPM);
    }

    #[test]
    fn stopping_leaves_the_playhead_where_it_is() {
        let mut transport = rolling();
        let _ = transport.advance(4096);
        let where_it_was = transport.position();
        transport.stop();
        assert_eq!(transport.position(), where_it_was);
        assert!(!transport.state().is_rolling());
    }

    #[test]
    fn a_loop_that_does_not_start_at_tick_zero_wraps_back_into_itself() {
        // ⛔ **The regression test for the worst bug Phase Gate 2 found.** The
        // wrap subtracted a tick value from a subtick position — 65 536 of one
        // to the other — so a loop at bars 5–9 landed near tick 0, played
        // forward from the top of the project for several seconds, re-entered
        // the region and dropped to zero again.
        //
        // ⚠ **Every loop test in this file used `start: 0`**, where the broken
        // arithmetic gives `end·65535 % end == 0` — the right answer for the
        // wrong reason. That is why the defect survived the phase it was written
        // in. A loop starting anywhere else is the case that shows it.
        let mut transport = rolling();
        transport.set_loop(Some(LoopRegion {
            start: 100,
            end: 200,
            enabled: true,
        }));
        transport.locate_tick(100);

        let mut wrapped_at_least_once = false;
        for block in 0..64 {
            let timeline = transport.advance(512);
            if timeline.wrapped {
                wrapped_at_least_once = true;
            }
            let tick = transport.tick();
            assert!(
                (100..200).contains(&tick),
                "block {block}: the playhead left the loop at tick {tick} — \
                 it must stay inside 100..200"
            );
        }
        assert!(
            wrapped_at_least_once,
            "the loop never wrapped, so this proved nothing"
        );
    }

    #[test]
    fn the_overshoot_is_carried_across_a_wrap_rather_than_re_quantised() {
        // ⚠ The other half of the same fix: landing back *inside* the region is
        // necessary but not sufficient — landing exactly on `start` every time
        // would be a loop that stutters to the grid instead of running on.
        let mut transport = rolling();
        transport.set_loop(Some(LoopRegion {
            start: 100,
            end: 104,
            enabled: true,
        }));
        transport.locate_tick(100);

        let mut landings = Vec::new();
        for _ in 0..32 {
            let timeline = transport.advance(512);
            if timeline.wrapped {
                landings.push(transport.position());
            }
        }
        assert!(landings.len() > 1, "not enough wraps to judge");
        assert!(
            landings.iter().any(|at| *at != landings[0]),
            "every wrap landed on the same subtick — the overshoot is being \
             discarded: {landings:?}"
        );
    }

    #[test]
    fn a_locate_near_the_end_of_the_range_does_not_overflow_the_metronome() {
        // ⛔ `transport_locate` takes an arbitrary `u64` from the frontend, and
        // this panicked *inside the audio callback* in a debug build — unwinding
        // across an FFI boundary — and in release wrapped, scattering clicks at
        // unrelated frames.
        let mut transport = rolling();
        transport.set_metronome(true);
        // ⛔ **The largest exact multiple of a 4/4 beat**, not `u64::MAX - 2047`.
        // At the latter, `first` saturates to `u64::MAX`, `span_end` is also
        // `u64::MAX`, and `at < span_end` is false on entry — so the loop body
        // never ran and the test could not see the increment overflow at all.
        // ⚠ This value enters the loop, runs the body once, and then overflows
        // the step. It fails against the previous fix and passes against this one.
        transport.locate(18_446_744_073_692_774_400);
        let timeline = transport.advance(512);
        // ⚠ The assertion is that it returned at all. What it clicks this far
        // out is meaningless; not taking the process down is the requirement.
        let covered: usize = timeline.spans().iter().map(|span| span.frames).sum();
        assert_eq!(covered, 512);
    }

    // ─────────────────────────────────────────────────────────────────────
    // ⛔⛔ TASK-437S — the time markers' actions.
    // ─────────────────────────────────────────────────────────────────────

    const PER: u64 = SUBTICKS_PER_TICK;

    /// A stopped transport at zero that has taken these markers through the
    /// timing handover, as the product hands them over.
    fn marked(marks: &[(u64, MarkAction)], song_end: u64) -> Transport {
        let mut transport = Transport::new(RATE);
        let mut arrived = Timing {
            markers: MarkerMap::new(marks, song_end),
            ..Timing::default()
        };
        transport.swap_timing(&mut arrived);
        transport
    }

    /// Subticks one frame moves at 120 BPM and 48 kHz, rounded up.
    fn one_frame() -> u64 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frame = TempoMap::default().subticks_per_sample(0, RATE).ceil() as u64;
        frame
    }

    fn covers_the_block(timeline: &BlockTimeline, frames: usize) {
        let mut expected = 0;
        for span in timeline.spans() {
            assert_eq!(
                span.start_frame, expected,
                "spans do not join: {timeline:?}"
            );
            expected += span.frames;
        }
        assert_eq!(expected, frames, "the spans do not cover the block");
    }

    #[test]
    fn the_markers_compile_into_what_the_moving_playhead_does() {
        use MarkAction::{Loop, Pause, Skip, Start};
        // ⚠ Out of order on purpose: the page sends them as they were placed.
        let map = MarkerMap::new(
            &[
                (5_760, Skip),
                (1_920, Loop),
                (9_600, MarkAction::None),
                (3_840, MarkAction::None),
                (7_680, Pause),
            ],
            12_000,
        );
        assert_eq!(
            map.cues(),
            &[
                Cue {
                    at: 3_840,
                    kind: CueKind::Wrap { start: 1_920 }
                },
                Cue {
                    at: 5_760,
                    kind: CueKind::Jump { to: 7_680 }
                },
                Cue {
                    at: 7_680,
                    kind: CueKind::Pause
                },
            ]
        );
        assert_eq!(map.start(), None);

        // ⛔ The last Loop marker goes back from the song's end — and one at
        // or past it has nothing to loop.
        let last = MarkerMap::new(&[(0, MarkAction::None), (3_840, Loop)], 7_680);
        assert_eq!(
            last.cues(),
            &[Cue {
                at: 7_680,
                kind: CueKind::Wrap { start: 3_840 }
            }]
        );
        assert!(MarkerMap::new(&[(7_680, Loop)], 7_680).cues().is_empty());

        // ⛔ A loop going back from a tick wins over a Pause or a Skip on it.
        let pause = MarkerMap::new(&[(0, Loop), (960, Pause)], 4_000);
        assert_eq!(
            pause.cues(),
            &[Cue {
                at: 960,
                kind: CueKind::Wrap { start: 0 }
            }]
        );
        let skip = MarkerMap::new(&[(0, Loop), (960, Skip), (1_920, MarkAction::None)], 4_000);
        assert_eq!(skip.cues()[0].kind, CueKind::Wrap { start: 0 });
        assert_eq!(skip.cues().len(), 1);

        // ⚠ A Skip with nothing after it has nowhere to go.
        assert!(MarkerMap::new(&[(960, Skip)], 4_000).cues().is_empty());

        // ⛔ The EARLIEST Start marker wins.
        let start = MarkerMap::new(&[(3_840, Start), (1_920, Start)], 4_000);
        assert_eq!(start.start(), Some(1_920));
        assert!(
            start.cues().is_empty(),
            "a Start marker does nothing in passing"
        );
    }

    /// ⛔⛔ **A SKIP MARKER JUMPS TO THE NEXT MARKER, ON THE FRAME IT IS
    /// REACHED** — the block cut there, the overshoot carried, and the cut span
    /// ending where it was cut.
    #[test]
    fn a_skip_marker_jumps_to_the_next_marker_inside_the_block() {
        let mut transport = marked(&[(960, MarkAction::Skip), (2_880, MarkAction::None)], 0);
        transport.play();
        let laps = transport.laps();
        let mut found = None;
        for _ in 0..64 {
            let timeline = transport.advance(512);
            covers_the_block(&timeline, 512);
            for span in timeline.spans() {
                let tick = span.start_subtick / PER;
                assert!(
                    !(961..2_880).contains(&tick),
                    "⛔ a span played the skipped bars at tick {tick}"
                );
            }
            if timeline.jumped {
                found = Some(timeline);
                break;
            }
        }
        let Some(timeline) = found else {
            panic!("⛔ the playhead went straight past the Skip marker");
        };
        let spans = timeline.spans();
        let cut = spans
            .iter()
            .position(|span| span.start_subtick >= 2_880 * PER)
            .expect("a span lands on the next marker");
        assert!(cut > 0, "the jump did not cut the block: {spans:?}");
        assert_eq!(
            timeline.span_end(cut - 1, transport.position()),
            960 * PER,
            "⛔ the cut span does not end on the Skip marker"
        );
        let landed = spans[cut].start_subtick;
        assert!(
            landed < 2_880 * PER + one_frame(),
            "the overshoot was not carried but invented: {landed}"
        );
        assert!(!timeline.wrapped, "a skip is not a loop wrap");
        assert_eq!(
            transport.laps(),
            laps + 2,
            "⛔ a skip begins a new pass past anything pushed ahead of it"
        );
        assert_eq!(spans[cut].lap, laps + 2);
    }

    /// ⛔⛔ **A LOOP MARKER GOES BACK FROM THE NEXT MARKER AS THE BRACE DOES**
    /// — and it is the loop the transport reports, so the worker reads across
    /// it rather than re-reading after it.
    #[test]
    fn a_loop_marker_goes_back_from_the_next_marker_as_the_brace_does() {
        let mut transport = marked(&[(960, MarkAction::Loop), (1_920, MarkAction::None)], 0);
        // ⚠ 130 BPM, not 120: at 120 BPM and 48 kHz a tick is exactly 25 frames,
        // so every wrap lands exactly on the marker and a discarded overshoot
        // would look the same as a carried one.
        transport.set_tempo(TempoMap::new(130.0));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frame = transport.tempo().subticks_per_sample(0, RATE).ceil() as u64;
        transport.play();
        let mut wraps = 0;
        let mut landings = Vec::new();
        for block in 0..400 {
            let timeline = transport.advance(512);
            covers_the_block(&timeline, 512);
            assert!(!timeline.jumped, "a loop marker is a wrap, not a jump");
            if timeline.wrapped {
                wraps += 1;
                // ⚠ Where the wrap LANDED: the span that starts behind the one
                // before it — or, a wrap on the block's last frame, the playhead.
                let spans = timeline.spans();
                let landed = (1..spans.len())
                    .find(|&at| spans[at].start_subtick < spans[at - 1].start_subtick)
                    .map_or(transport.position(), |at| spans[at].start_subtick);
                landings.push(landed);
            }
            if transport.position() >= 960 * PER {
                assert_eq!(
                    transport.active_loop(),
                    Some(LoopRegion {
                        start: 960,
                        end: 1_920,
                        enabled: true,
                    }),
                    "⛔ block {block}: the marker loop is not the live loop"
                );
            }
            assert!(
                transport.tick() < 1_920,
                "⛔ block {block}: the playhead left the marker loop at {}",
                transport.tick()
            );
        }
        assert!(wraps > 1, "the loop marker never went back: {wraps}");
        assert_eq!(transport.laps(), wraps, "every pass is counted once");
        assert!(
            landings
                .iter()
                .all(|at| *at >= 960 * PER && *at < 960 * PER + frame),
            "a wrap landed somewhere other than the Loop marker: {landings:?}"
        );
        assert!(
            landings.iter().any(|at| *at != landings[0]),
            "the overshoot is being discarded: {landings:?}"
        );
    }

    #[test]
    fn the_last_loop_marker_goes_back_from_the_songs_end() {
        let mut transport = marked(&[(0, MarkAction::None), (960, MarkAction::Loop)], 1_920);
        transport.locate_tick(1_000);
        transport.play();
        let mut wrapped = false;
        for _ in 0..400 {
            wrapped |= transport.advance(512).wrapped;
            assert!(
                (960..1_920).contains(&transport.tick()),
                "{}",
                transport.tick()
            );
        }
        assert!(
            wrapped,
            "⛔ the song's end never went back to the last Loop marker"
        );
    }

    /// ⛔⛔ **A PAUSE MARKER STOPS THE TRANSPORT ON ITSELF**, the rest of the
    /// block standing still — and Play goes on from it rather than stopping
    /// again where it already is.
    #[test]
    fn a_pause_marker_stops_the_transport_on_it_and_play_goes_on() {
        let mut transport = marked(&[(960, MarkAction::Pause)], 0);
        transport.play();
        let mut found = None;
        for _ in 0..64 {
            let timeline = transport.advance(512);
            covers_the_block(&timeline, 512);
            if timeline.paused_at.is_some() {
                found = Some(timeline);
                break;
            }
        }
        let Some(timeline) = found else {
            panic!("⛔ the playhead went straight past the Pause marker");
        };
        assert_eq!(transport.state(), State::Stopped);
        assert_eq!(
            transport.position(),
            960 * PER,
            "⛔ the playhead was not left ON the marker"
        );
        let frame = timeline.paused_at.unwrap_or(0);
        for span in timeline
            .spans()
            .iter()
            .filter(|span| span.start_frame >= frame)
        {
            assert_eq!(span.start_subtick, 960 * PER, "the tail moved: {span:?}");
        }
        assert!(
            frame > 0 && frame < 512,
            "the block was not cut: {timeline:?}"
        );

        transport.play();
        let _ = transport.advance(512);
        assert_eq!(
            transport.state(),
            State::Playing,
            "⛔ it paused again on Play"
        );
        assert!(transport.position() > 960 * PER, "Play did not go on");
    }

    /// ⛔ **The stationary tail of a paused block clicks nothing.** Counted as a
    /// moving span, it would scatter the beat at tick 960 into a block whose
    /// playhead stopped at 950.
    #[test]
    fn the_still_tail_of_a_paused_block_clicks_nothing() {
        let mut transport = marked(&[(950, MarkAction::Pause)], 0);
        transport.set_metronome(true);
        transport.locate_tick(949);
        transport.play();
        let timeline = transport.advance(512);
        assert!(timeline.paused_at.is_some(), "the fixture never paused");
        assert!(
            timeline.clicks().is_empty(),
            "⛔ a stopped playhead clicked: {:?}",
            timeline.clicks()
        );
    }

    #[test]
    fn a_loop_going_back_from_a_pause_marker_wins() {
        let mut transport = marked(&[(0, MarkAction::Loop), (960, MarkAction::Pause)], 4_000);
        transport.play();
        let mut wrapped = false;
        for _ in 0..200 {
            wrapped |= transport.advance(512).wrapped;
        }
        assert!(wrapped, "the loop never went back");
        assert_eq!(
            transport.state(),
            State::Playing,
            "⛔ it paused on the loop's end"
        );
    }

    /// ⛔⛔ **PLAY FROM THE SONG'S START BEGINS AT THE START MARKER** — and only
    /// from the start: anywhere else, Play plays from where the playhead is.
    #[test]
    fn play_from_the_songs_start_begins_at_the_start_marker() {
        let mut transport = marked(&[(3_840, MarkAction::Start), (1_920, MarkAction::Start)], 0);
        transport.play();
        assert_eq!(transport.position(), 1_920 * PER, "⛔ Play began at zero");

        transport.stop();
        transport.locate_tick(100);
        transport.play();
        assert_eq!(
            transport.position(),
            100 * PER,
            "Play moved a placed playhead"
        );

        // ⚠ Stop twice goes home, and home is the song's start.
        transport.press_stop();
        transport.press_stop();
        assert_eq!(transport.position(), 0);
        transport.play();
        assert_eq!(transport.position(), 1_920 * PER);
    }

    /// ⛔⛔ **A TAKE RUNS STRAIGHT ON THROUGH EVERY MARKER** — the rule the loop
    /// brace already keeps (R1, review item 3): no jump, no stop, no Start, and
    /// no marker loop reported.
    #[test]
    fn a_take_runs_straight_through_every_marker() {
        let mut transport = marked(
            &[
                (0, MarkAction::Start),
                (100, MarkAction::Loop),
                (300, MarkAction::Skip),
                (900, MarkAction::Pause),
                (2_000, MarkAction::Start),
            ],
            4_000,
        );
        transport.record();
        assert_eq!(
            transport.position(),
            0,
            "⛔ Record went to the Start marker"
        );
        for _ in 0..64 {
            let timeline = transport.advance(512);
            assert!(!timeline.wrapped && !timeline.jumped && timeline.paused_at.is_none());
            assert!(
                transport.active_loop().is_none(),
                "⛔ a take was told it loops"
            );
        }
        assert_eq!(transport.state(), State::Recording);
        assert!(
            transport.tick() > 900,
            "the take stopped at {}",
            transport.tick()
        );
    }

    /// ⛔⛔ **THE LOOP BRACE WINS** while the playhead is inside it: a cue at or
    /// past its end is never reached, one inside it acts only if it keeps the
    /// playhead inside.
    #[test]
    fn the_loop_brace_wins_at_and_past_its_end() {
        let brace = |end| {
            Some(LoopRegion {
                start: 0,
                end,
                enabled: true,
            })
        };

        // A Pause ON the brace's end, and a Skip past it: the brace goes round.
        let mut transport = marked(
            &[
                (960, MarkAction::Pause),
                (1_500, MarkAction::Skip),
                (2_000, MarkAction::None),
            ],
            0,
        );
        transport.set_loop(brace(960));
        transport.play();
        let mut wrapped = false;
        for _ in 0..200 {
            let timeline = transport.advance(512);
            wrapped |= timeline.wrapped;
            assert!(timeline.paused_at.is_none() && !timeline.jumped);
        }
        assert!(wrapped, "the brace never went round");
        assert_eq!(transport.state(), State::Playing);
        assert_eq!(
            transport.active_loop(),
            brace(960),
            "the brace is the live loop"
        );

        // A Skip inside the brace that would land outside it is not taken.
        let mut transport = marked(&[(960, MarkAction::Skip), (3_000, MarkAction::None)], 0);
        transport.set_loop(brace(1_920));
        transport.play();
        for _ in 0..400 {
            assert!(!transport.advance(512).jumped, "⛔ a skip left the brace");
            assert!(transport.tick() < 1_920);
        }

        // ⚠ And a Pause inside it acts.
        let mut transport = marked(&[(960, MarkAction::Pause)], 0);
        transport.set_loop(brace(1_920));
        transport.play();
        for _ in 0..200 {
            let _ = transport.advance(512);
        }
        assert_eq!(
            transport.state(),
            State::Stopped,
            "the Pause inside the brace"
        );
        assert_eq!(transport.position(), 960 * PER);
    }

    /// ⛔ **The markers cross with the timing and the old ones come back out**
    /// in the box, for the scheduler to free — the rule the maps keep.
    #[test]
    fn the_markers_arrive_with_the_timing_without_freeing_anything() {
        let mut transport = Transport::new(RATE);
        let map = MarkerMap::new(&[(960, MarkAction::Pause)], 0);
        let mut arrived = Timing {
            markers: map.clone(),
            ..Timing::default()
        };
        transport.swap_timing(&mut arrived);
        assert_eq!(
            arrived.markers,
            MarkerMap::default(),
            "the old map came back out"
        );
        transport.play();
        for _ in 0..64 {
            let _ = transport.advance(512);
        }
        assert_eq!(transport.position(), 960 * PER, "the arrived markers act");
    }
}
