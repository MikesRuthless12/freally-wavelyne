//! ⛔⛔ **`Wavelyne Glide` — the 808 slide, by rule** (TASK-449, FR-139; Freally Playmaker's
//! plan, its FR-010–FR-020, read in that plan's own folder).
//!
//! ▶ A bass line played or drawn straight glides between its notes where a rule says: every
//! note, every offbeat, every Nth, after a short note, on a leap, where the lane is marked, or
//! never. The glide is the track's pitch wheel: a note struck bent to where the last one was,
//! and bent home over the **Slide Time** (5 ms – 2 s, or synced) along one of six **curves**.
//!
//! ## ⛔ The line, and what passes
//!
//! Notes under **Split** are the line; a note at or above it passes untouched — so Wavelyne
//! Chord Trigger's chord keeps its voices while its bass note glides (the plan's
//! `chain_slides_bass_only`).
//!
//! ## ⛔ The bend, and the range handshake
//!
//! Each bend is MIDI's fourteen bits: its place on the wheel (`Expression::Bend::position`,
//! what a hosted plugin reads, bending by its own range) and the same bend in semitones
//! (`semitones`, what Wavelyne's own instruments read — they need no range). So the two
//! agree, Glide tells a hosted instrument its range the way MIDI does — **RPN 0,0**:
//! controllers 101 and 100 at 0, 6 at the range, 38 at 0 — when it starts, whenever **Bend
//! Range** moves, and never in the middle of a slide (**Handshake**: RPN, or Manual for an
//! instrument that ignores it). A leap past the range is **Clamped** (it jumps to the range's
//! edge and slides the rest) or **Split** (struck plainly, no slide).
//!
//! ## ⛔ Legato, and the lane
//!
//! **Legato** strikes the next note before the last lets go, so a mono 808 does not restart its
//! envelope. **The lane** (its state, [`StockDevice::load_state`]) is 1–4 bars of steps at 1/16,
//! 1/8 or 1/4, each Slide, Hold or Skip, each with its own time scale (25–400 %) — what *Marked
//! In The Lane* reads, and what a Hold step holds legato without a slide.
//!
//! ## ⛔ Its presets, which are recipe lines
//!
//! Twelve drill presets, named in [`PRESETS`].

use crate::device::{DeviceSpec, Expression, NoteMessage, NoteStream, StockDevice, TimedNote};
use crate::devices::Params;

/// `Wavelyne Glide`'s control indices.
pub(crate) mod controls {
    /// The placement rule.
    pub(crate) const RULE: usize = 0;
    /// Every Nth note's N.
    pub(crate) const EVERY: usize = 1;
    /// Notes Shorter Than's length, in milliseconds.
    pub(crate) const SHORTER: usize = 2;
    /// Leaps Of's interval, in semitones.
    pub(crate) const LEAP: usize = 3;
    /// The slide's time, in milliseconds.
    pub(crate) const TIME: usize = 4;
    /// Free, or a note value.
    pub(crate) const SYNC: usize = 5;
    /// The curve.
    pub(crate) const CURVE: usize = 6;
    /// The bend range, in semitones.
    pub(crate) const BEND_RANGE: usize = 7;
    /// RPN or Manual.
    pub(crate) const HANDSHAKE: usize = 8;
    /// Whether the next note is struck before the last lets go.
    pub(crate) const LEGATO: usize = 9;
    /// Clamp or Split past the range.
    pub(crate) const PAST: usize = 10;
    /// The lane's bars.
    pub(crate) const LANE_BARS: usize = 11;
    /// The lane's step.
    pub(crate) const LANE_GRID: usize = 12;
    /// Where the line ends.
    pub(crate) const SPLIT: usize = 13;
    /// How many controls it has.
    #[cfg(test)]
    pub(crate) const COUNT: usize = SPLIT + 1;
}

/// Sync's note values, in quarter notes (index 0 is Free).
const SYNC_QUARTERS: [f64; 8] = [0.0, 0.0625, 0.125, 0.25, 0.5, 1.0, 2.0, 4.0];
/// The lane's grid, in quarter notes.
const GRID_QUARTERS: [f64; 3] = [0.25, 0.5, 1.0];
/// The most lane steps: four bars of sixteenths.
pub const MAX_LANE: usize = 64;
/// A bend is sent at most once every this many samples during a slide (about a millisecond).
const BEND_EVERY: u64 = 48;
/// The wheel's centre, and its reach either way: fourteen bits.
const WHEEL: f64 = 8_192.0;
/// What MIDI's RPN numbers its controllers.
const RPN: [u8; 4] = [101, 100, 6, 38];

/// ⛔ **A lane step.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    /// Slide into a note that starts here.
    #[default]
    Slide,
    /// Hold legato into it, no slide.
    Hold,
    /// Strike it plainly.
    Skip,
}

impl Step {
    /// What the state calls it.
    const fn word(self) -> &'static str {
        match self {
            Self::Slide => "slide",
            Self::Hold => "hold",
            Self::Skip => "skip",
        }
    }

    /// The step the state's word names, or `None`.
    fn from_word(word: &str) -> Option<Self> {
        [Self::Slide, Self::Hold, Self::Skip]
            .into_iter()
            .find(|step| step.word() == word)
    }
}

/// ⛔ **The device's own data**: the lane, and the Bézier curve's two handles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlideState {
    /// Each step, and its time scale (25–400 %).
    pub lane: [(Step, f64); MAX_LANE],
    /// The Bézier curve's handles, `x1, y1, x2, y2`, each `0.0 ..= 1.0`.
    pub bezier: [f64; 4],
}

impl Default for GlideState {
    fn default() -> Self {
        Self {
            lane: [(Step::Slide, 100.0); MAX_LANE],
            bezier: [0.3, 0.0, 0.2, 1.0],
        }
    }
}

impl GlideState {
    /// ⛔ **The state, read** — `{"version":1,"lane":["slide","hold",…],"scale":[100,…],
    /// "bezier":[x1,y1,x2,y2]}` — whole or refused.
    #[must_use]
    pub fn read(state: &[u8]) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_slice(state).ok()?;
        if value.get("version")?.as_u64()? != 1 {
            return None;
        }
        let mut read = Self::default();
        let lane = value.get("lane")?.as_array()?;
        if lane.len() > MAX_LANE {
            return None;
        }
        for (at, step) in lane.iter().enumerate() {
            read.lane[at].0 = Step::from_word(step.as_str()?)?;
        }
        if let Some(scales) = value.get("scale").and_then(serde_json::Value::as_array) {
            if scales.len() > MAX_LANE {
                return None;
            }
            for (at, scale) in scales.iter().enumerate() {
                let scale = scale.as_f64()?;
                if !(25.0..=400.0).contains(&scale) {
                    return None;
                }
                read.lane[at].1 = scale;
            }
        }
        if let Some(handles) = value.get("bezier").and_then(serde_json::Value::as_array) {
            if handles.len() != 4 {
                return None;
            }
            for (at, handle) in handles.iter().enumerate() {
                let handle = handle.as_f64()?;
                if !(0.0..=1.0).contains(&handle) {
                    return None;
                }
                read.bezier[at] = handle;
            }
        }
        Some(read)
    }

    /// ⛔ **The state, written** — what [`Self::read`] reads back whole (TASK-449's lane editor).
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let lane: Vec<&str> = self.lane.iter().map(|(step, _)| step.word()).collect();
        let scale: Vec<f64> = self.lane.iter().map(|(_, scale)| *scale).collect();
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "lane": lane,
            "scale": scale,
            "bezier": self.bezier,
        }))
        .unwrap_or_default()
    }
}

/// ⛔ **A curve at `t`** (`0.0 ..= 1.0` of the slide), `0.0` the start and `1.0` home.
#[must_use]
pub fn curve(kind: usize, t: f64, bezier: [f64; 4]) -> f64 {
    let t = t.clamp(0.0, 1.0);
    match kind {
        0 => t,
        1 => t * t,
        2 => 1.0 - (1.0 - t) * (1.0 - t),
        3 => t * t * (3.0 - 2.0 * t),
        4 => (1.0 - (-5.0 * t).exp()) / (1.0 - (-5.0f64).exp()),
        _ => bezier_at(t, bezier),
    }
}

/// A cubic Bézier from (0,0) to (1,1) through two handles, read at `x` by bisection.
fn bezier_at(x: f64, [x1, y1, x2, y2]: [f64; 4]) -> f64 {
    let point = |u: f64, a: f64, b: f64| {
        let v = 1.0 - u;
        3.0 * v * v * u * a + 3.0 * v * u * u * b + u * u * u
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..32 {
        let middle = 0.5 * (low + high);
        if point(middle, x1, x2) < x {
            low = middle;
        } else {
            high = middle;
        }
    }
    point(0.5 * (low + high), y1, y2)
}

/// ⛔ **A bend of `semitones` on a wheel of `range`** — quantised to fourteen bits, so the
/// semitones an instrument of Wavelyne's hears and the position a plugin hears are one bend.
#[must_use]
pub fn wheel(semitones: f64, range: f64) -> (f32, f32) {
    let range = range.max(1.0);
    let steps = (semitones / range * WHEEL)
        .round()
        .clamp(-WHEEL, WHEEL - 1.0);
    let position = steps / WHEEL;
    #[allow(clippy::cast_possible_truncation)]
    {
        ((position * range) as f32, position as f32)
    }
}

/// A slide under way.
#[derive(Clone, Copy, Debug)]
struct Slide {
    /// The device's frame it started at.
    start: u64,
    /// How long it runs, in frames.
    length: u64,
    /// Where it bends from, in semitones (to 0).
    from: f64,
    /// The curve.
    kind: usize,
    /// The last bend sent's frame.
    last_sent: u64,
}

/// `Wavelyne Glide`.
pub(crate) struct Glide {
    /// Its controls.
    params: Params,
    /// Samples per second.
    rate: f64,
    /// The lane and the handles.
    state: GlideState,
    /// The device's own frame at the start of this block.
    clock: u64,
    /// The line's note sounding now, its pitch and when it began (the device's frame).
    sounding: Option<(u8, u64)>,
    /// The last line note's length, in frames, once it ended.
    last_length: Option<u64>,
    /// How many line notes have been struck since the last stop, for Every Nth.
    struck: u64,
    /// The bend now, in semitones.
    bend: f64,
    /// The slide under way.
    slide: Option<Slide>,
    /// The range a hosted instrument was told, or `None` before the first handshake.
    told: Option<u8>,
}

impl Glide {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            rate: 48_000.0,
            state: GlideState::default(),
            clock: 0,
            sounding: None,
            last_length: None,
            struck: 0,
            bend: 0.0,
            slide: None,
            told: None,
        }
    }

    /// The range now, in semitones.
    fn range(&self) -> f64 {
        self.params
            .get(controls::BEND_RANGE)
            .round()
            .clamp(1.0, 48.0)
    }

    /// ⛔ A bend on its frame — the wheel's place and its semitones, one bend.
    fn send_bend(&mut self, frame: u32, semitones: f64, stream: &mut NoteStream<'_>) {
        let (semitones, position) = wheel(semitones, self.range());
        self.bend = f64::from(semitones);
        let _ = stream.emit(TimedNote {
            frame,
            message: NoteMessage::Channel(Expression::Bend {
                semitones,
                position,
            }),
        });
    }

    /// ⛔⛔ **The range handshake** — RPN 0,0 at a block's start, never mid-slide.
    fn handshake(&mut self, stream: &mut NoteStream<'_>) {
        if self.params.index_at(controls::HANDSHAKE) != 0 || self.slide.is_some() {
            return;
        }
        let range = u8::try_from(self.params.index_at(controls::BEND_RANGE)).unwrap_or(12);
        if self.told == Some(range) {
            return;
        }
        for (controller, value) in RPN.into_iter().zip([0, 0, range, 0]) {
            let _ = stream.emit(TimedNote {
                frame: 0,
                message: NoteMessage::Channel(Expression::Controller { controller, value }),
            });
        }
        self.told = Some(range);
    }

    /// The slide's length for a note at `quarters`, in frames.
    fn slide_frames(&self, context: &crate::device::Context<'_>, quarters: f64) -> u64 {
        let sync = self
            .params
            .index_at(controls::SYNC)
            .min(SYNC_QUARTERS.len() - 1);
        let ms = if sync == 0 {
            self.params.get(controls::TIME)
        } else {
            SYNC_QUARTERS[sync] * 60_000.0 / context.tempo_bpm.max(1.0)
        };
        let scale = self.lane_step(quarters).1 / 100.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (ms * scale * 0.001 * self.rate).round().max(1.0) as u64;
        frames
    }

    /// The lane's step at `quarters`.
    fn lane_step(&self, quarters: f64) -> (Step, f64) {
        let grid = GRID_QUARTERS[self.params.index_at(controls::LANE_GRID).min(2)];
        let bars = self.params.index_at(controls::LANE_BARS).clamp(1, 4);
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let steps = ((bars as f64 * 4.0 / grid) as usize).clamp(1, MAX_LANE);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at = ((quarters / grid).round().max(0.0) as usize) % steps;
        self.state.lane[at]
    }

    /// ⛔⛔ **Whether the rule slides into this note.**
    fn slides(&self, quarters: f64, leap: u8) -> bool {
        match self.params.index_at(controls::RULE) {
            0 => true,
            1 => {
                let into = quarters.rem_euclid(1.0);
                into > 1.0 / 32.0 && into < 1.0 - 1.0 / 32.0
            }
            2 => {
                let every =
                    u64::try_from(self.params.index_at(controls::EVERY).max(2)).unwrap_or(2);
                (self.struck + 1).is_multiple_of(every)
            }
            3 => self.last_length.is_some_and(|length| {
                #[allow(clippy::cast_precision_loss)]
                let ms = length as f64 / self.rate * 1_000.0;
                ms < self.params.get(controls::SHORTER)
            }),
            4 => f64::from(leap) >= self.params.get(controls::LEAP),
            5 => self.lane_step(quarters).0 == Step::Slide,
            _ => false,
        }
    }

    /// ⛔⛔ **A line note struck** — sliding, holding or plain, at its own `place`.
    fn strike(
        &mut self,
        note: TimedNote,
        pitch: u8,
        velocity: f32,
        place: crate::device::Place,
        stream: &mut NoteStream<'_>,
    ) {
        let context = stream.context;
        let at = self.clock + u64::from(note.frame);
        let ticks_per_frame =
            f64::from(context.ppq) * context.tempo_bpm.max(1.0) / 60.0 / self.rate;
        #[allow(clippy::cast_precision_loss)]
        let quarters = (context.playhead_ticks as f64 + f64::from(note.frame) * ticks_per_frame)
            / f64::from(context.ppq.max(1));
        let legato = self.params.on(controls::LEGATO);
        let range = self.range();
        let previous = self.sounding;
        let mut plan: Option<f64> = None;
        if let Some((from, _)) = previous {
            let here = f64::from(from) + self.bend;
            let distance = here - f64::from(pitch);
            let leap = pitch.abs_diff(from);
            if distance != 0.0 && self.slides(quarters, leap) {
                plan = if distance.abs() <= range {
                    Some(distance)
                } else if self.params.index_at(controls::PAST) == 0 {
                    // ⛔ Clamp: it jumps to the range's edge and slides the rest of the way.
                    Some(range.copysign(distance))
                } else {
                    // ⛔ Split: struck plainly.
                    None
                };
            }
        }
        let hold_step =
            self.params.index_at(controls::RULE) == 5 && self.lane_step(quarters).0 == Step::Hold;
        // ⚠ Not legato: the last lets go first, so the instrument strikes afresh.
        if let (Some((from, _)), false) = (previous, legato || hold_step) {
            let _ = stream.emit(TimedNote {
                frame: note.frame,
                message: NoteMessage::off(from),
            });
        }
        let start = plan.unwrap_or(0.0);
        if (start - self.bend).abs() > 1e-9 || plan.is_some() {
            self.send_bend(note.frame, start, stream);
        }
        // ⛔ R4-11: its own pan and fine pitch, as it came. ▶ Every line note was struck at the
        // centre and in tune, whatever the note it came from said.
        let _ = stream.emit(TimedNote {
            frame: note.frame,
            message: NoteMessage::On {
                note: pitch,
                velocity,
                place,
            },
        });
        if let (Some((from, _)), true) = (previous, legato || hold_step) {
            if from != pitch {
                let _ = stream.emit(TimedNote {
                    frame: note.frame,
                    message: NoteMessage::off(from),
                });
            }
        }
        self.slide = plan.map(|from| Slide {
            start: at,
            length: self.slide_frames(&context, quarters),
            from,
            kind: self.params.index_at(controls::CURVE),
            last_sent: at,
        });
        self.sounding = Some((pitch, at));
        self.struck += 1;
    }

    /// ⛔ **The slide's bends due before the device's frame `stop`**, one a millisecond, the last
    /// exactly home — up to a strike, or to the block's end.
    fn bend_until(&mut self, stream: &mut NoteStream<'_>, stop: u64) {
        let Some(slide) = self.slide else {
            return;
        };
        let mut at = slide.last_sent + BEND_EVERY;
        let mut last = slide.last_sent;
        while at < stop {
            let into = at.saturating_sub(slide.start);
            #[allow(clippy::cast_precision_loss)]
            let t = (into as f64 / slide.length as f64).min(1.0);
            let local = u32::try_from(at - self.clock).unwrap_or(0);
            if t >= 1.0 {
                self.send_bend(local, 0.0, stream);
                self.slide = None;
                return;
            }
            let semitones = slide.from * (1.0 - curve(slide.kind, t, self.state.bezier));
            self.send_bend(local, semitones, stream);
            last = at;
            at += BEND_EVERY;
        }
        self.slide = Some(Slide {
            last_sent: last,
            ..slide
        });
    }
}

impl StockDevice for Glide {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.rate = crate::devices::usable_rate(sample_rate);
        self.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.clock = 0;
        self.sounding = None;
        self.last_length = None;
        self.struck = 0;
        self.bend = 0.0;
        self.slide = None;
        // ⚠ After a stop the range is told again: a plugin reloaded meanwhile forgot it.
        self.told = None;
    }

    fn load_state(&mut self, state: &[u8]) -> bool {
        match GlideState::read(state) {
            Some(read) => {
                self.state = read;
                true
            }
            None => false,
        }
    }

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        self.handshake(stream);
        let split = u8::try_from(self.params.index_at(controls::SPLIT)).unwrap_or(60);
        let input = stream.input();
        for note in input {
            match note.message {
                NoteMessage::On {
                    note: pitch,
                    velocity,
                    place,
                } if pitch < split => {
                    // ⚠ The slide in this block up to the strike first, then the strike.
                    self.bend_until(stream, self.clock + u64::from(note.frame));
                    self.strike(*note, pitch, velocity, place, stream);
                }
                NoteMessage::Off { note: pitch, .. } if pitch < split => {
                    if let Some((sounding, began)) = self.sounding {
                        if sounding == pitch {
                            let at = self.clock + u64::from(note.frame);
                            self.last_length = Some(at.saturating_sub(began));
                            self.sounding = None;
                            let _ = stream.emit(*note);
                        }
                        // ⚠ An Off for a note a legato strike already let go is no news.
                    } else {
                        let _ = stream.emit(*note);
                    }
                }
                NoteMessage::AllOff => {
                    self.sounding = None;
                    self.slide = None;
                    self.struck = 0;
                    let _ = stream.emit(*note);
                    if self.bend != 0.0 {
                        self.send_bend(note.frame, 0.0, stream);
                    }
                }
                // ⚠ Above the split, and everything not a note: as it came.
                NoteMessage::On { .. }
                | NoteMessage::Off { .. }
                | NoteMessage::ChangePedal
                | NoteMessage::Pressure { .. }
                | NoteMessage::Timbre { .. }
                | NoteMessage::Bend { .. }
                | NoteMessage::Channel(_) => {
                    let _ = stream.emit(*note);
                }
            }
        }
        self.bend_until(stream, self.clock + stream.frames as u64);
        stream.sort();
        self.clock += stream.frames as u64;
    }
}

/// ⛔ **The twelve drill presets** — names and recipe lines.
pub const PRESETS: [(&str, &str); 12] = [
    (
        "Drill Offbeats",
        "wavelyne:1:glide:MSwyLDI1MCwzLDEyMCwwLDMsMTIsMCwxLDAsMSwwLDYw",
    ),
    (
        "Every Note Glide",
        "wavelyne:1:glide:MCwyLDI1MCwzLDkwLDAsMCwxMiwwLDEsMCwxLDAsNjA",
    ),
    (
        "UK Drill Long",
        "wavelyne:1:glide:MSwyLDI1MCwzLDIyMCwwLDMsMTIsMCwxLDAsMSwwLDYw",
    ),
    (
        "NY Drill Snap",
        "wavelyne:1:glide:MSwyLDI1MCwzLDYwLDAsMiwxMiwwLDEsMCwxLDAsNjA",
    ),
    (
        "Leap Slides",
        "wavelyne:1:glide:NCwyLDI1MCw1LDE1MCwwLDMsMjQsMCwxLDAsMSwwLDYw",
    ),
    (
        "Short Note Slides",
        "wavelyne:1:glide:MywyLDE4MCwzLDgwLDAsMSwxMiwwLDEsMCwxLDAsNjA",
    ),
    (
        "Every Second",
        "wavelyne:1:glide:MiwyLDI1MCwzLDEyMCwwLDMsMTIsMCwxLDAsMSwwLDYw",
    ),
    (
        "Every Third",
        "wavelyne:1:glide:MiwzLDI1MCwzLDEyMCwwLDMsMTIsMCwxLDAsMSwwLDYw",
    ),
    (
        "Synced Eighth",
        "wavelyne:1:glide:MSwyLDI1MCwzLDEyMCw0LDMsMTIsMCwxLDAsMSwwLDYw",
    ),
    (
        "Lane Drawn",
        "wavelyne:1:glide:NSwyLDI1MCwzLDEyMCwwLDMsMTIsMCwxLDAsMiwwLDYw",
    ),
    (
        "Bezier Swoop",
        "wavelyne:1:glide:MCwyLDI1MCwzLDMwMCwwLDUsMTIsMCwxLDAsMSwwLDYw",
    ),
    (
        "Octave Dive",
        "wavelyne:1:glide:NCwyLDI1MCwxMiw0MDAsMCw0LDI0LDAsMSwwLDEsMCw2MA",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Context, MAX_BLOCK_NOTES};
    use crate::registry;

    fn glide(controls: &[(&str, f64)]) -> Glide {
        let spec = registry::find("glide").expect("on the roster");
        let mut device = Glide::new(spec);
        for (id, value) in controls {
            device.set_param(spec.index_of(id).expect("a control"), *value);
        }
        device.prepare(48_000.0, 512);
        device
    }

    /// Runs `notes` (absolute frames) through in blocks of 256 at 120 BPM; what came out, at
    /// absolute frames.
    fn play(
        device: &mut Glide,
        notes: &[(u64, NoteMessage)],
        total: u64,
    ) -> Vec<(u64, NoteMessage)> {
        let mut heard = Vec::new();
        let mut at = 0;
        while at < total {
            let end = at + 256;
            let this: Vec<TimedNote> = notes
                .iter()
                .filter(|(frame, _)| (at..end).contains(frame))
                .map(|(frame, message)| TimedNote {
                    frame: u32::try_from(frame - at).expect("fits"),
                    message: *message,
                })
                .collect();
            let mut out = vec![
                TimedNote {
                    frame: 0,
                    message: NoteMessage::AllOff,
                };
                MAX_BLOCK_NOTES
            ];
            let context = Context {
                tempo_bpm: 120.0,
                rolling: true,
                playhead_ticks: (at as f64 * 960.0 * 2.0 / 48_000.0) as u64,
                ..Context::default()
            };
            let mut stream = NoteStream::new(&this, &mut out, 256, context);
            device.process_notes(&mut stream);
            heard.extend(
                stream
                    .written()
                    .iter()
                    .map(|n| (at + u64::from(n.frame), n.message)),
            );
            at = end;
        }
        heard
    }

    fn bends(heard: &[(u64, NoteMessage)]) -> Vec<(u64, f32, f32)> {
        heard
            .iter()
            .filter_map(|(at, m)| match m {
                NoteMessage::Channel(Expression::Bend {
                    semitones,
                    position,
                }) => Some((*at, *semitones, *position)),
                _ => None,
            })
            .collect()
    }

    /// ⛔ R4-11: a line note keeps its own pan and fine pitch (`Place`, the arrangement's per-note
    /// pan and cents) — plain, sliding or held legato. ▶ Every line note Glide struck was struck
    /// at the centre and in tune, whatever the note it came from said.
    #[test]
    fn a_line_note_keeps_its_own_pan_and_fine_pitch() {
        let place = crate::device::Place {
            pan: -0.5,
            fine: 0.25,
        };
        let struck = |note: u8| NoteMessage::On {
            note,
            velocity: 0.8,
            place,
        };
        for legato in [0.0, 1.0] {
            let mut device = glide(&[("rule", 0.0), ("legato", legato)]);
            let notes = [(0, struck(36)), (4_800, struck(41)), (9_600, struck(36))];
            let heard = play(&mut device, &notes, 12_000);
            let places: Vec<crate::device::Place> = heard
                .iter()
                .filter_map(|(_, message)| match message {
                    NoteMessage::On { place, .. } => Some(*place),
                    _ => None,
                })
                .collect();
            assert_eq!(places, vec![place; 3], "legato {legato}");
        }
    }

    /// ⛔⛔ **TASK-449's Verify: a slide's bend lands on the target within a cent.** C1 to G1
    /// on an offbeat: G is struck bent to C (−7) and bent home; the last bend is exactly 0, and
    /// every bend in between is what the wheel and the semitones both say.
    #[test]
    fn a_slides_bend_lands_on_its_target_within_a_cent() {
        let mut device = glide(&[("time", 100.0), ("curve", 0.0)]);
        // ⚠ 120 BPM: a beat is 24,000 frames; the offbeat eighth is at 12,000.
        let notes = [
            (0, NoteMessage::on(24, 0.9)),
            (12_000, NoteMessage::on(31, 0.9)),
            (12_100, NoteMessage::off(24)),
            (30_000, NoteMessage::off(31)),
        ];
        let heard = play(&mut device, &notes, 36_000);
        let bent = bends(&heard);
        let first = bent.first().expect("the slide bent");
        assert_eq!(first.0, 12_000);
        assert!(
            (f64::from(first.1) + 7.0).abs() < 0.01,
            "struck bent {}",
            first.1
        );
        let last = bent.last().expect("a last bend");
        assert_eq!(last.1, 0.0, "the slide ended {} semitones off", last.1);
        assert!(last.0 >= 12_000 + 4_800 && last.0 <= 12_000 + 4_800 + BEND_EVERY);
        for (_, semitones, position) in &bent {
            let cents = (f64::from(*position) * 12.0 - f64::from(*semitones)).abs() * 100.0;
            assert!(
                cents < 1.0,
                "the wheel and the semitones disagree by {cents} ¢"
            );
        }
        // ⚠ The handshake first: RPN 0,0 at 12.
        let rpn: Vec<(u8, u8)> = heard
            .iter()
            .filter_map(|(_, m)| match m {
                NoteMessage::Channel(Expression::Controller { controller, value }) => {
                    Some((*controller, *value))
                }
                _ => None,
            })
            .collect();
        assert_eq!(rpn, vec![(101, 0), (100, 0), (6, 12), (38, 0)]);
        // ⚠ Legato: the target struck before the source let go, on one frame.
        let at_strike: Vec<&NoteMessage> = heard
            .iter()
            .filter(|(at, _)| *at == 12_000)
            .map(|(_, m)| m)
            .collect();
        let on_index = at_strike
            .iter()
            .position(|m| matches!(m, NoteMessage::On { note: 31, .. }))
            .expect("the strike");
        let off_index = at_strike
            .iter()
            .position(|m| matches!(m, NoteMessage::Off { note: 24, .. }))
            .expect("the release");
        assert!(on_index < off_index, "legato let go before it struck");
    }

    /// ⛔ The rules: on the beat, Every Offbeat Note does not slide; Never never does.
    #[test]
    fn the_rules_decide_which_notes_slide() {
        let notes = [
            (0, NoteMessage::on(24, 0.9)),
            (24_000, NoteMessage::on(27, 0.9)),
            (24_010, NoteMessage::off(24)),
        ];
        assert!(
            bends(&play(&mut glide(&[]), &notes, 30_000)).is_empty(),
            "an on-beat note slid"
        );
        assert!(!bends(&play(&mut glide(&[("rule", 0.0)]), &notes, 30_000)).is_empty());
        assert!(bends(&play(&mut glide(&[("rule", 6.0)]), &notes, 30_000)).is_empty());
        assert!(!bends(&play(
            &mut glide(&[("rule", 4.0), ("leap", 3.0)]),
            &notes,
            30_000
        ))
        .is_empty());
        assert!(bends(&play(
            &mut glide(&[("rule", 4.0), ("leap", 5.0)]),
            &notes,
            30_000
        ))
        .is_empty());
    }

    /// ⛔ Past the range: Clamp slides the range's edge in; Split strikes it plainly.
    #[test]
    fn a_leap_past_the_range_is_clamped_or_split() {
        let notes = [
            (0, NoteMessage::on(24, 0.9)),
            (12_000, NoteMessage::on(48, 0.9)),
        ];
        let clamped = bends(&play(&mut glide(&[("bend_range", 12.0)]), &notes, 20_000));
        assert!(
            (f64::from(clamped[0].1) + 12.0).abs() < 0.01,
            "{:?}",
            clamped[0]
        );
        let split = bends(&play(
            &mut glide(&[("bend_range", 12.0), ("past", 1.0)]),
            &notes,
            20_000,
        ));
        assert!(split.is_empty(), "a split leap slid");
    }

    /// ⛔ Above the split, a chord's voices pass untouched while its bass glides.
    #[test]
    fn a_chord_keeps_its_voices_while_its_bass_glides() {
        let notes = [
            (0, NoteMessage::on(36, 0.9)),
            (0, NoteMessage::on(64, 0.8)),
            (12_000, NoteMessage::on(41, 0.9)),
            (12_000, NoteMessage::on(69, 0.8)),
        ];
        let heard = play(&mut glide(&[]), &notes, 20_000);
        let upper: Vec<u8> = heard
            .iter()
            .filter_map(|(_, m)| match m {
                NoteMessage::On { note, .. } if *note >= 60 => Some(*note),
                _ => None,
            })
            .collect();
        assert_eq!(upper, vec![64, 69]);
        assert!(!bends(&heard).is_empty(), "the bass did not glide");
    }

    #[test]
    fn every_curve_starts_at_zero_and_ends_home() {
        let bezier = GlideState::default().bezier;
        for kind in 0..6 {
            assert!(curve(kind, 0.0, bezier).abs() < 1e-6, "curve {kind}");
            assert!(
                (curve(kind, 1.0, bezier) - 1.0).abs() < 1e-6,
                "curve {kind}"
            );
            let mut last = 0.0;
            for step in 1..=100 {
                let now = curve(kind, f64::from(step) / 100.0, bezier);
                assert!(now >= last - 1e-9, "curve {kind} turned back");
                last = now;
            }
        }
        assert!(curve(1, 0.5, bezier) < 0.5 && curve(2, 0.5, bezier) > 0.5);
    }

    #[test]
    fn a_lane_is_read_whole_or_refused() {
        let state = br#"{"version":1,"lane":["slide","hold","skip"],"scale":[100,50,400],"bezier":[0.1,0.2,0.3,0.9]}"#;
        let read = GlideState::read(state).expect("reads");
        assert_eq!(read.lane[1], (Step::Hold, 50.0));
        assert!(GlideState::read(br#"{"version":1,"lane":["bounce"]}"#).is_none());
        assert!(GlideState::read(br#"{"version":1,"lane":[],"scale":[1000]}"#).is_none());
    }

    /// ⛔ TASK-449's lane editor writes the state the device reads: every step, its time scale
    /// and the Bézier handles, read back whole.
    #[test]
    fn a_lane_written_reads_back_whole() {
        let mut state = GlideState::default();
        state.lane[3] = (Step::Hold, 50.0);
        state.lane[17] = (Step::Skip, 400.0);
        state.lane[63] = (Step::Hold, 25.0);
        state.bezier = [0.1, 0.25, 0.5, 0.9];
        let written = state.encode();
        assert_eq!(
            GlideState::read(&written),
            Some(state),
            "{}",
            String::from_utf8_lossy(&written)
        );
        let mut device = glide(&[]);
        assert!(device.load_state(&written));
        assert_eq!(device.state, state);
    }

    #[test]
    fn the_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("glide").expect("on the roster");
        assert_eq!(spec.params.len(), controls::COUNT);
        for (id, index) in [
            ("rule", controls::RULE),
            ("every", controls::EVERY),
            ("shorter", controls::SHORTER),
            ("leap", controls::LEAP),
            ("time", controls::TIME),
            ("sync", controls::SYNC),
            ("curve", controls::CURVE),
            ("bend_range", controls::BEND_RANGE),
            ("handshake", controls::HANDSHAKE),
            ("legato", controls::LEGATO),
            ("past", controls::PAST),
            ("lane_bars", controls::LANE_BARS),
            ("lane_grid", controls::LANE_GRID),
            ("split", controls::SPLIT),
        ] {
            assert_eq!(spec.index_of(id), Some(index), "{id}");
        }
    }

    #[test]
    fn its_presets_parse_and_are_what_they_say() {
        for (name, line) in PRESETS {
            crate::testing::assert_preset_round_trips("glide", name, line);
        }
    }
}
