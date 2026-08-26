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

/// The slowest and fastest tempo Ronin will accept.
///
/// ⛔ Bounded, and untrusted input is why. A project file carrying `bpm: 0.0`
/// makes `subticks_per_sample` zero and the transport never moves; `bpm: 1e300`
/// overflows the conversion. Both are a corrupt file rather than a hostile one,
/// and both must be an error rather than a hang.
pub const MIN_BPM: f64 = 5.0;
/// See [`MIN_BPM`].
pub const MAX_BPM: f64 = 999.0;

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
}

impl Default for BlockTimeline {
    fn default() -> Self {
        Self {
            spans: [Span::default(); MAX_SPANS],
            span_count: 0,
            clicks: [Click::default(); MAX_CLICKS],
            click_count: 0,
            wrapped: false,
            overflowed: false,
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

/// ⛔ **The longest count-in the transport will accept**, in subticks.
///
/// ⚠ Eight bars of four-four at 960 PPQ, which is the longest count-in any DAW
/// offers and comfortably past the four bars the interface can ask for. It is a
/// bound against a preferences file rather than a limit anybody reaches: the
/// count-in moves the playhead **backwards**, and an unbounded one moves it
/// somewhere the producer cannot see it went.
pub const MAX_COUNT_IN_SUBTICKS: u64 = 8 * 4 * 960 * SUBTICKS_PER_TICK;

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
    /// ⛔ **How far back recording counts in from, in subticks.**
    ///
    /// ⚠ **One number, not a bars-or-seconds pair.** The owner's requirement is
    /// a count-in of 3–5 seconds **or** 1–4 bars, and two fields would be two
    /// mechanisms that can disagree about which one is in force. Both reduce to
    /// a distance, and the seam — which has the project's tempo map and metre
    /// map — is what turns the producer's choice into one. See
    /// `ronin_project::timeline`.
    count_in_subticks: u64,
    /// Where recording will begin once the count-in finishes.
    record_from: u64,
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
            count_in_subticks: 0,
            record_from: 0,
        }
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

    /// Turns the metronome on or off.
    pub fn set_metronome(&mut self, on: bool) {
        self.metronome = on;
    }

    /// Is the metronome on?
    #[must_use]
    pub fn metronome(&self) -> bool {
        self.metronome
    }

    /// ⛔ **Sets the count-in, as a distance in subticks.** Zero is none.
    ///
    /// ⚠ Bounded, because it arrives from a preferences file: an eight-bar
    /// count-in at five BPM is under a minute, and anything past
    /// [`MAX_COUNT_IN_SUBTICKS`] would move the playhead somewhere the producer
    /// cannot see it went.
    pub fn set_count_in_subticks(&mut self, subticks: u64) {
        self.count_in_subticks = subticks.min(MAX_COUNT_IN_SUBTICKS);
    }

    /// How long the count-in is, in subticks.
    #[must_use]
    pub fn count_in_subticks(&self) -> u64 {
        self.count_in_subticks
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
    pub fn play(&mut self) {
        self.state = State::Playing;
        self.remainder = 0.0;
    }

    /// Stops, leaving the playhead where it is.
    ///
    /// ⚠ **Where it is, not where it started.** Return-on-stop is a preference
    /// in every DAW that has it, and the default everywhere is to leave the
    /// playhead — a producer who stopped to fix a bar wants to be at that bar.
    pub fn stop(&mut self) {
        self.state = State::Stopped;
        self.remainder = 0.0;
    }

    /// Starts recording, through the count-in if one is set.
    ///
    /// The playhead moves back by the count-in so the take begins exactly where
    /// it was. ⛔ Not forward: a count-in that pushed the start later would put
    /// the first note after the bar line the producer was counting into.
    pub fn record(&mut self) {
        self.record_from = self.position;
        // ⛔ **Zero is the default and it means "now".** Owner's requirement:
        // pressing Record starts recording on that press unless a count-in has
        // been switched on in Settings.
        if self.count_in_subticks == 0 {
            self.state = State::Recording;
            self.remainder = 0.0;
            return;
        }
        self.position = self.position.saturating_sub(self.count_in_subticks);
        self.state = State::CountingIn;
        self.remainder = 0.0;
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
            });
            return timeline;
        }

        let click_before = self.position;
        let mut cursor = 0_usize;

        while cursor < frames {
            let remaining = frames - cursor;
            let rate = self
                .tempo
                .subticks_per_sample(self.tick(), self.sample_rate);

            // How far this run would reach.
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let advance_exact = rate * remaining as f64 + self.remainder;

            // Where the run has to stop: the loop end, if we are inside the
            // region and would cross it.
            let boundary = self.loop_boundary();

            let (used, wrapped) = match boundary {
                Some(end) if self.position < end => {
                    let to_end = end - self.position;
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
                        (frames_to_end.clamp(1, remaining), true)
                    } else {
                        (remaining, false)
                    }
                }
                _ => (remaining, false),
            };

            timeline.push_span(Span {
                start_frame: cursor,
                frames: used,
                start_subtick: self.position,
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

            if wrapped {
                if let Some(region) = self.loop_region {
                    // ⚠ The overshoot is carried into the new position, so the
                    // loop is seamless rather than re-quantised to the loop
                    // start every time round.
                    // ⛔ **Both ends converted to subticks FIRST.** `position`
                    // is in subticks and `LoopRegion` is in ticks — 65 536 of
                    // one to the other — and this arithmetic used to mix them.
                    // `loop_boundary` converts when it decides *where* to cut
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
                }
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
                });
                break;
            }
        }

        if self.metronome || self.state == State::CountingIn {
            self.collect_clicks(click_before, frames, &mut timeline);
        }

        if self.state == State::CountingIn && self.position >= self.record_from {
            // ⚠ The count-in is over the instant the playhead reaches where
            // recording was asked for — checked after the block, so the take
            // starts on the right frame of the next one.
            self.state = State::Recording;
        }

        timeline
    }

    /// The loop end, if the playhead is inside an enabled region.
    fn loop_boundary(&self) -> Option<u64> {
        let region = self.loop_region?;
        if !region.enabled || self.state == State::CountingIn {
            // ⛔ A count-in never loops. Wrapping during the count would put the
            // take's first frame somewhere nobody asked for.
            return None;
        }
        let start = region.start.saturating_mul(SUBTICKS_PER_TICK);
        let end = region.end.saturating_mul(SUBTICKS_PER_TICK);
        if self.position >= start && self.position < end {
            Some(end)
        } else {
            None
        }
    }

    /// Finds every beat crossed in this block and where it landed.
    fn collect_clicks(&self, from: u64, frames: usize, timeline: &mut BlockTimeline) {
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

        // ⚠ Walked over the spans rather than over the block, so a click after
        // a loop wrap lands on the frame it really falls on.
        for span in &spans[..count] {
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
    /// ⚠ The conversion the SEAM does in the shipped product — see
    /// `Transport::set_count_in_subticks`. Written out here so the tests
    /// exercise the same one number the engine actually reads.
    fn bars(transport: &Transport, count: u64) -> u64 {
        transport.signatures().at(0).subticks_per_bar() * count
    }

    #[test]
    fn a_count_in_of_nothing_is_the_default_and_records_on_the_press() {
        // ⛔ Owner's requirement: Record means record, on the press. A count-in
        // happens only when one has been switched on in Settings.
        let transport = Transport::new(RATE);
        assert_eq!(transport.count_in_subticks(), 0);
    }

    #[test]
    fn a_count_in_from_a_preferences_file_is_bounded() {
        // ⛔ Untrusted input. The count-in moves the playhead BACKWARDS, and an
        // unbounded one moves it somewhere the producer cannot see it went.
        let mut transport = Transport::new(RATE);
        transport.set_count_in_subticks(u64::MAX);
        assert_eq!(transport.count_in_subticks(), MAX_COUNT_IN_SUBTICKS);
    }

    #[test]
    fn recording_with_a_count_in_moves_the_playhead_back_not_forward() {
        // ⛔ A count-in that pushed the start later would put the first note
        // after the bar line the producer was counting into.
        let mut transport = Transport::new(RATE);
        transport.set_count_in_subticks(bars(&transport, 2));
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
        transport.set_count_in_subticks(bars(&transport, 1));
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
        transport.set_count_in_subticks(bars(&transport, 1));
        transport.locate_tick(u64::from(PPQ) * 4);
        transport.record();

        let mut clicks = 0;
        for _ in 0..(RATE as usize / 128) {
            clicks += transport.advance(128).clicks().len();
        }
        assert!(clicks > 0, "the count-in was silent");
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
}
