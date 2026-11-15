//! ⛔⛔ **The sample player both Sample and Multisample modes play through** (TASK-664): a
//! read head per unison copy per voice, over a region, a loop, slices and a speed, read at the
//! synth's quality ([`Quality`]): Wavelyne Grain Layers' grain reader on the sample's mip levels
//! (Draft, High), or the crate's band-limited head with its stretched kernel
//! ([`crate::sample::read_scaled_pair_wrapped`], Ultra) — every one with its taps wrapped the
//! way the loop is.
//!
//! ## What a note does
//!
//! At its first sample a voice **latches** where it starts: its slice (the *Slice* control, or
//! its key in By Key mode), its region, and its start inside it (the oscillator's *Position*,
//! pushed later by *Random Start*, each unison copy offset by the position spread). From then on
//! the region and the loop are read again every segment, so a modulated loop point moves under
//! a sounding note.
//!
//! ## The loop modes
//!
//! | mode | what the head does once inside the loop |
//! |---|---|
//! | Off | plays through; past the region it is silent |
//! | Forward | wraps from the loop's end to its start |
//! | Back and Forth | turns at both ends |
//! | Reverse | turns at the loop's end, then runs it backwards, wrapping from its start to its end |
//! | Until Release | Forward while the key is held; from the release on it plays out to the region's end |
//! | Back and Forth Tail | plays through; from the release, or from the region's end if that comes first, it turns back and forth over the loop's length behind where it was — a tail that never runs out while the note decays |
//!
//! ⛔ **The crossfade** (TASK-664's Verify): inside the last `fade` frames before a forward
//! loop's end the head reads `x[p]·(1 − t) + x[p − L]·t`, `t` rising from 0 to 1 — so at the wrap
//! it is already reading what follows the loop's start, and a source continuous across the
//! loop (one period of it `L` long) comes out unchanged, sample for sample. A reverse loop does
//! the same at its start with `x[p + L]`. The fade reaches at most half the loop and never
//! before the sample's first frame (or past its last).
//!
//! ## The speed
//!
//! Source frames a sample: the note's own frequency over the root's (`increment · source rate ÷
//! root frequency`), or — tempo-locked — the region over the beats it is told to last; times
//! *Speed* (a share of its range's multiple, negative backwards), each unison copy's ratio, and
//! the rate warps (FM). ⚠ A speed of nought stands the head still: a tape stop is an envelope
//! on *Speed*.
//!
//! ## The warps
//!
//! A sample has no cycle to bend, so the phase and second-read warps do nothing here. The rate
//! warps (FM) move the speed, the amplitude warps (the shapers, AM and ring) shape each lane —
//! their cycle is the note's own — and the filter warps filter it.
//!
//! ⛔ The audio thread: nothing allocated (every voice sized in [`Player::prepare`]), nothing
//! that can panic, every value at `ramp.at(offset + i)` so a tick cut anywhere sounds the same.

use wavelyne_wavetable::noise::Random;
use wavelyne_wavetable::osc::{OscFrame, Start};
use wavelyne_wavetable::params::sample as fields;
use wavelyne_wavetable::warp::{self, Stage};
use wavelyne_wavetable::{MAX_UNISON, TICK};

use crate::devices::grain_layers::grain::{self, LayerData, Sinc, MIPS, SINC_BEFORE};
use crate::sample::{read_scaled_pair_wrapped, Wrap};

/// The loop's mode. ⚠ `params::sample::LOOP_MODES`' order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoopMode {
    /// Plays through.
    #[default]
    Off,
    /// Wraps from end to start.
    Forward,
    /// Turns at both ends.
    BackAndForth,
    /// Runs the loop backwards.
    Reverse,
    /// Forward until the key is let go.
    UntilRelease,
    /// Back and forth behind the head, from the release or the region's end.
    Tail,
}

impl LoopMode {
    /// The mode a selector's index names.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Forward,
            2 => Self::BackAndForth,
            3 => Self::Reverse,
            4 => Self::UntilRelease,
            5 => Self::Tail,
            _ => Self::Off,
        }
    }

    /// Whether the head wraps (rather than turns) once inside.
    const fn wraps(self) -> bool {
        matches!(self, Self::Forward | Self::Reverse | Self::UntilRelease)
    }
}

/// How slices are played. ⚠ `params::sample::SLICE_MODES`' order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SliceMode {
    /// The region, as set.
    #[default]
    Off,
    /// From the chosen slice to the region's end.
    PlayToEnd,
    /// The chosen slice alone.
    OneSlice,
    /// The slice the key names (middle C the first), alone.
    ByKey,
}

impl SliceMode {
    /// The mode a selector's index names.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::PlayToEnd,
            2 => Self::OneSlice,
            3 => Self::ByKey,
            _ => Self::Off,
        }
    }
}

/// The key that plays the first slice in By Key mode.
const SLICE_KEY: i32 = super::source::SLICE_KEY as i32;

/// Frames of a fade-out at a one-shot region's edge, so a cut end does not click.
const EDGE: f64 = 32.0;

/// The shortest tail window, in frames.
const SHORTEST_TAIL: f64 = 64.0;

/// ⛔ **What a voice plays**: a sample (with its mip levels), the note it sounds at its own
/// speed, and its slices.
#[derive(Clone, Copy)]
pub struct Sound<'a> {
    /// The sample and its levels.
    pub levels: &'a LayerData,
    /// Its root, as a MIDI note.
    pub root: f64,
    /// Its slices, shares of it, rising.
    pub slices: &'a [f64],
}

/// A selector's index, from its control.
fn choice(value: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = value.round().max(0.0) as usize;
    index
}

/// ⛔ **Where a voice reads, this segment.**
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Geometry {
    /// The region's first frame.
    lo: f64,
    /// One past its last.
    hi: f64,
    /// The loop's mode.
    mode: LoopMode,
    /// The loop's first frame (whole).
    ls: f64,
    /// One past its last (whole).
    le: f64,
    /// The crossfade, in whole frames.
    fade: f64,
}

impl Geometry {
    /// The loop's length.
    fn length(&self) -> f64 {
        self.le - self.ls
    }
}

/// ⛔ One unison copy's read head.
#[derive(Clone, Copy, Debug, Default)]
struct Head {
    /// Where it reads, in source frames.
    position: f64,
    /// `+1` or `−1`: the loop's own turning (back and forth, reverse) and the Reverse switch.
    direction: f64,
    /// Whether it has entered the loop.
    inside: bool,
    /// Whether it has wrapped or turned at least once.
    lapped: bool,
    /// Whether it still sounds.
    live: bool,
    /// The note's own cycle, for the amplitude warps.
    cycle: f64,
    /// Its last output (the "Self" warp source).
    last: f64,
    /// Each warp slot's filter, per lane.
    filters: [[f64; 2]; 2],
    /// ⛔ The tail's window, once it has one (Back and Forth Tail).
    tail: Option<(f64, f64)>,
}

/// ⛔ One voice of the player.
#[derive(Clone, Debug)]
struct Voice {
    /// Each copy's head.
    heads: [Head; MAX_UNISON],
    /// ⛔ A note started and not yet latched (its first render latches it).
    pending: bool,
    /// The note.
    note: u8,
    /// Its seed.
    seed: u64,
    /// The latched slice, if slices play.
    slice: Option<usize>,
    /// The latched start, in frames.
    start: f64,
    /// Whether the key was down at the last segment.
    held: bool,
    /// ⛔ Until Release, let go: the loop no longer holds the head.
    leave: bool,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            heads: [Head::default(); MAX_UNISON],
            pending: false,
            note: 60,
            seed: 0,
            slice: None,
            start: 0.0,
            held: true,
            leave: false,
        }
    }
}

/// ⛔⛔ **The player**: one per kind, every voice of its oscillator.
#[derive(Debug, Default)]
pub struct Player {
    /// One per voice.
    voices: Vec<Voice>,
}

/// A share of a control, `0 ..= 1`, from its percentage.
fn share(percent: f64) -> f64 {
    (percent / 100.0).clamp(0.0, 1.0)
}

impl Player {
    /// ⛔ Room for `voices` voices. Off the audio thread.
    pub fn prepare(&mut self, voices: usize) {
        self.voices = vec![Voice::default(); voices];
        // ⚠ The grain reader's sinc table, built here — never first on the audio thread.
        let _ = Sinc::get();
    }

    /// Every voice silent.
    pub fn reset(&mut self) {
        for voice in &mut self.voices {
            *voice = Voice::default();
        }
    }

    /// ⛔ A voice starts — or, legato (`restart` false on a sounding voice), runs on.
    pub fn start(&mut self, voice: usize, start: &Start) {
        let Some(state) = self.voices.get_mut(voice) else {
            return;
        };
        let sounding = state.heads.iter().any(|head| head.live);
        if !start.restart && sounding {
            return;
        }
        *state = Voice {
            pending: true,
            note: start.note,
            seed: start.seed,
            ..Voice::default()
        };
    }

    /// Whether a voice still sounds (or is about to).
    #[must_use]
    pub fn sounding(&self, voice: usize) -> bool {
        self.voices
            .get(voice)
            .is_some_and(|state| state.pending || state.heads.iter().any(|head| head.live))
    }

    /// The region (and the latched slice's) for `sound`, from the controls now.
    fn region(frame: &OscFrame<'_>, sound: &Sound<'_>, slice: Option<usize>) -> (f64, f64) {
        #[allow(clippy::cast_precision_loss)]
        let frames = sound.levels.frames() as f64;
        let start = share(frame.control_now(fields::START, 0.0));
        let end = share(frame.control_now(fields::END, 100.0));
        let (mut lo, mut hi) = (start.min(end) * frames, start.max(end) * frames);
        let mode = SliceMode::from_index(choice(frame.control_now(fields::SLICE_MODE, 0.0)));
        if let Some(k) = slice {
            let first = sound.slices.get(k).copied().unwrap_or(0.0) * frames;
            let next = sound.slices.get(k + 1).copied().unwrap_or(1.0) * frames;
            lo = first;
            if mode != SliceMode::PlayToEnd {
                hi = next;
            }
        }
        (lo.round(), hi.round().max(lo.round()))
    }

    /// ⛔ The loop for a region, from the controls now. `start` is the note's latched start
    /// (the loop's reference with *Loop From Start* on).
    fn geometry(
        frame: &OscFrame<'_>,
        sound: &Sound<'_>,
        lo: f64,
        hi: f64,
        start: f64,
        reversed: bool,
    ) -> Geometry {
        let mode = LoopMode::from_index(choice(frame.control_now(fields::LOOP_MODE, 0.0)));
        let relative = frame.control_now(fields::LOOP_RELATIVE, 0.0) >= 0.5;
        let link = frame.control_now(fields::LOOP_LINK, 0.0) >= 0.5;
        let (from, to) = match (relative, reversed) {
            (true, false) => (start.clamp(lo, hi), hi),
            (true, true) => (lo, (start + 1.0).clamp(lo, hi)),
            _ => (lo, hi),
        };
        let span = to - from;
        let loop_start = share(frame.control_now(fields::LOOP_START, 0.0));
        let loop_end = share(frame.control_now(fields::LOOP_END, 100.0));
        let ls = (loop_start * span + from).round().clamp(lo, hi);
        let le = if link {
            loop_end * span + ls
        } else {
            loop_end * span + from
        }
        .round()
        .clamp(lo, hi);
        let mut geometry = Geometry {
            lo,
            hi,
            mode,
            ls: ls.min(le),
            le: ls.max(le),
            fade: 0.0,
        };
        if geometry.length() < 2.0 && mode != LoopMode::Tail {
            geometry.mode = LoopMode::Off;
        }
        #[allow(clippy::cast_precision_loss)]
        let frames = sound.levels.frames() as f64;
        let most = match geometry.mode {
            LoopMode::Forward | LoopMode::UntilRelease => {
                (0.5 * geometry.length()).min(geometry.ls)
            }
            LoopMode::Reverse => (0.5 * geometry.length()).min(frames - geometry.le),
            _ => 0.0,
        };
        let amount = share(frame.control_now(fields::CROSSFADE, 0.0));
        geometry.fade = warp::floor((amount * most).max(0.0));
        geometry
    }

    /// ⛔ The note's start, latched: its slice, then its place in the region, then each
    /// copy's head.
    fn latch(state: &mut Voice, frame: &OscFrame<'_>, sound: &Sound<'_>) {
        state.pending = false;
        let count = sound.slices.len();
        let mode = SliceMode::from_index(choice(frame.control_now(fields::SLICE_MODE, 0.0)));
        state.slice = None;
        if mode != SliceMode::Off && count > 0 {
            if mode == SliceMode::ByKey {
                let k = i32::from(state.note) - SLICE_KEY;
                match usize::try_from(k) {
                    Ok(k) if k < count => state.slice = Some(k),
                    // ⚠ A key with no slice of its own plays nothing.
                    _ => return,
                }
            } else {
                #[allow(clippy::cast_precision_loss)]
                let picked = share(frame.control_now(fields::SLICE, 0.0)) * count as f64;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let k = (picked as usize).min(count - 1);
                state.slice = Some(k);
            }
        }
        let (lo, hi) = Self::region(frame, sound, state.slice);
        let span = hi - lo;
        if span < 2.0 {
            return;
        }
        let reversed = frame.control_now(fields::REVERSE, 0.0) >= 0.5;
        let position = frame.position.at(frame.offset).clamp(0.0, 1.0);
        let random = share(frame.control_now(fields::RANDOM_START, 0.0));
        let mut draw = Random::new(state.seed ^ 0x5A3D_1E77_C0FF_EE01);
        let into = (1.0 - position) * random * draw.unit() + position;
        state.start = if reversed {
            hi - 1.0 - into * (span - 1.0)
        } else {
            into * (span - 1.0) + lo
        };
        let direction = if reversed { -1.0 } else { 1.0 };
        let layout = frame.unison;
        for (copy, head) in state.heads.iter_mut().enumerate() {
            if copy >= layout.copies {
                *head = Head::default();
                continue;
            }
            let shifted = (layout.position[copy] * span + state.start).clamp(lo, hi - 1.0);
            *head = Head {
                position: shifted,
                direction,
                live: true,
                ..Head::default()
            };
        }
    }

    /// ⛔⛔ **ADD one voice's segment** of `sound` into `left` and `right`. The audio thread.
    #[allow(clippy::too_many_lines)]
    pub fn render(
        &mut self,
        voice: usize,
        frame: &OscFrame<'_>,
        sound: &Sound<'_>,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let Some(state) = self.voices.get_mut(voice) else {
            return;
        };
        let frames = left.len().min(right.len());
        if frames == 0 || sound.levels.frames() == 0 {
            return;
        }
        if state.pending {
            Self::latch(state, frame, sound);
        }
        // ⛔ The release, at the segment it happens in.
        let released = state.held && !frame.held;
        state.held = frame.held;
        let (lo, hi) = Self::region(frame, sound, state.slice);
        let reversed = frame.control_now(fields::REVERSE, 0.0) >= 0.5;
        let mut geometry = Self::geometry(frame, sound, lo, hi, state.start, reversed);
        if released && geometry.mode == LoopMode::UntilRelease {
            state.leave = true;
        }
        if state.leave && geometry.mode == LoopMode::UntilRelease {
            geometry.mode = LoopMode::Off;
            geometry.fade = 0.0;
        }

        let source_rate = sound.levels.source().source_rate();
        let root_hz = 440.0 * ((sound.root - 69.0) / 12.0).exp2();
        let tempo_lock = frame.control_now(fields::TEMPO_LOCK, 0.0) >= 0.5;
        let locked_step = {
            let beats = frame.control_now(fields::BEATS, 4.0).max(1.0);
            let bpm = if frame.tempo_bpm.is_finite() && frame.tempo_bpm > 0.0 {
                frame.tempo_bpm
            } else {
                120.0
            };
            (hi - lo) / (beats * 60.0 / bpm * frame.rate)
        };
        let range = wavelyne_wavetable::params::sample::SPEED_FACTORS
            .get(choice(frame.control_now(fields::SPEED_RANGE, 0.0)))
            .copied()
            .unwrap_or(1.0);
        let quality = Quality::from_factor(frame.factor);
        let sinc = Sinc::get();
        // ⛔ The level each copy reads, chosen from the TICK's ends — never the segment's, so the
        // host's block size cannot move it.
        let base_at = |index: usize| {
            if tempo_lock {
                locked_step
            } else {
                frame.increment.at(index) * source_rate / root_hz
            }
        };
        let speed_at =
            |index: usize| (frame.control(fields::SPEED, index, 100.0) / 100.0 * range).abs();
        let tick_ratio = (base_at(0) * speed_at(0)).max(base_at(TICK - 1) * speed_at(TICK - 1));
        let [w1, w2] = frame.warps;
        let warps = [w1, w2];
        let filter_rate = frame.rate;
        let layout = frame.unison;
        let offset = frame.offset;

        for copy in 0..layout.copies.min(MAX_UNISON) {
            let head = &mut state.heads[copy];
            if !head.live {
                continue;
            }
            if released && geometry.mode == LoopMode::Tail && head.tail.is_none() {
                let forwards = head.direction > 0.0;
                head.tail = Some(tail_window(head.position, &geometry, forwards));
            }
            let ratio = layout.ratio[copy];
            let level = level_for(tick_ratio * ratio);
            #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
            let scale = (-(level as i32) as f64).exp2();
            let (gl, gr) = (layout.left[copy], layout.right[copy]);
            let spread = layout.warp[copy];
            let coefficients = warps.map(|slot| {
                if slot.warp.stage() == Stage::Filter {
                    let amount = (slot.amount.at(offset) + spread).clamp(0.0, 1.0);
                    warp::filter_coefficient(slot.warp, amount, filter_rate)
                } else {
                    0.0
                }
            });
            for i in 0..frames {
                if !head.live {
                    break;
                }
                let at = offset + i;
                let speed = frame.control(fields::SPEED, at, 100.0) / 100.0 * range;
                let base = if tempo_lock {
                    locked_step
                } else {
                    frame.increment.at(at) * source_rate / root_hz
                };
                let mut step = base * speed * ratio * head.direction;
                let amounts = [
                    (w1.amount.at(at) + spread).clamp(0.0, 1.0),
                    (w2.amount.at(at) + spread).clamp(0.0, 1.0),
                ];
                let sources = [0, 1].map(|slot| {
                    if !warps[slot].warp.takes_source() {
                        0.0
                    } else if frame.sources[slot].is_empty() {
                        head.last
                    } else {
                        frame.sources[slot].get(i).copied().unwrap_or(0.0)
                    }
                });
                for slot in 0..2 {
                    if warps[slot].warp.stage() == Stage::Rate {
                        let sign = if step < 0.0 { -1.0 } else { 1.0 };
                        step = sign
                            * warp::increment(
                                warps[slot].warp,
                                step.abs(),
                                amounts[slot],
                                sources[slot],
                            );
                    }
                }

                // ── The read ─────────────────────────────────────────────────────────
                let reader = Reader {
                    levels: sound.levels,
                    sinc,
                    quality,
                    level,
                    scale,
                    ratio: step.abs(),
                };
                let (mut y_left, mut y_right) = read(&reader, head, &geometry);
                if geometry.mode == LoopMode::Off && head.tail.is_none() {
                    let edge = edge_gain(head.position, step, &geometry);
                    y_left *= edge;
                    y_right *= edge;
                }

                // ── The warps on the read ────────────────────────────────────────────
                let theta = head.cycle;
                for slot in 0..2 {
                    let kind = warps[slot].warp;
                    match kind.stage() {
                        Stage::Amplitude => {
                            let curve = frame.curves[slot];
                            y_left = warp::amplitude_drawn(
                                kind,
                                y_left,
                                theta,
                                amounts[slot],
                                sources[slot],
                                curve,
                            );
                            y_right = warp::amplitude_drawn(
                                kind,
                                y_right,
                                theta,
                                amounts[slot],
                                sources[slot],
                                curve,
                            );
                        }
                        Stage::Filter => {
                            let [state_left, state_right] = &mut head.filters[slot];
                            y_left = warp::filter(kind, y_left, coefficients[slot], state_left);
                            y_right = warp::filter(kind, y_right, coefficients[slot], state_right);
                        }
                        _ => {}
                    }
                }
                if !y_left.is_finite() {
                    y_left = 0.0;
                }
                if !y_right.is_finite() {
                    y_right = 0.0;
                }
                left[i] += y_left * gl;
                right[i] += y_right * gr;
                head.last = 0.5 * (y_left + y_right);
                head.cycle = warp::fraction(frame.increment.at(at) * ratio + head.cycle);

                // ── On ───────────────────────────────────────────────────────────────
                advance(head, step, &geometry, state.leave);
            }
        }
    }
}

/// ⛔ The tail's window: the loop's length (at least [`SHORTEST_TAIL`]) behind `position` — the
/// way the head came, `forwards` or not — inside the region.
fn tail_window(position: f64, geometry: &Geometry, forwards: bool) -> (f64, f64) {
    let length = geometry.length().max(SHORTEST_TAIL);
    if forwards {
        let to = position.round().clamp(geometry.lo + 2.0, geometry.hi);
        ((to - length).max(geometry.lo), to)
    } else {
        let from = position.round().clamp(geometry.lo, geometry.hi - 2.0);
        (from, (from + length).min(geometry.hi))
    }
}

/// A one-shot's fade at the edge it is heading for, so a cut end does not click.
fn edge_gain(position: f64, step: f64, geometry: &Geometry) -> f64 {
    let left = if step >= 0.0 {
        geometry.hi - position
    } else {
        position - geometry.lo
    };
    (left / EDGE).clamp(0.0, 1.0)
}

/// ⛔ **How a head reads**, by the synth's own quality control (`OscFrame::factor`, the
/// oversampling the patch asks for).
///
/// | quality | the read |
/// |---|---|
/// | Draft (1×, the default) | Grain Layers' four-point Hermite on the mip level at or under the ratio |
/// | High (2×) | Grain Layers' 16-tap polyphase sinc on that level |
/// | Ultra (4×) | `crate::sample`'s band-limited head, its kernel stretched by the ratio (−96 dB of folding at +24 st) |
///
/// ▶ Measured (TASK-664, `what_the_heaviest_settings_cost`, on the shared E-cores): sixteen
/// unison copies of eight voices a fifth up took 73 ms of a 128-frame block (27 blocks' time)
/// through the stretched kernel, and 1.3 ms (49 %) through Draft — so the kernel is the top
/// quality's, and the two below read through the crate's grain levels (never a second reader). ⚠ The level is the one at or
/// under the ratio, so a sample transposed up keeps its whole band (a 48 kHz file in a 44.1 kHz
/// session is not dulled); what is given up, said: a read between one octave and the next can
/// fold the top of the band above the output's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    /// Hermite on the level.
    Draft,
    /// The 16-tap sinc on the level.
    High,
    /// The stretched kernel on the sample itself.
    Ultra,
}

impl Quality {
    /// The quality an oversampling factor asks for.
    #[must_use]
    pub const fn from_factor(factor: usize) -> Self {
        match factor {
            0 | 1 => Self::Draft,
            2 | 3 => Self::High,
            _ => Self::Ultra,
        }
    }
}

/// ⛔ The mip level a read at `ratio` takes: the one at or under it — 0 below an octave up.
#[must_use]
pub fn level_for(ratio: f64) -> usize {
    if ratio.is_nan() || ratio < 2.0 {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let level = warp::floor(ratio.log2()).max(0.0) as usize;
    level.min(MIPS)
}

/// ⛔ One read's means: the sample's levels, the quality, the level, and the ratio.
struct Reader<'a> {
    /// The sample and its levels.
    levels: &'a LayerData,
    /// The sinc's table.
    sinc: &'a Sinc,
    /// How it reads.
    quality: Quality,
    /// The level it reads.
    level: usize,
    /// `2^−level`.
    scale: f64,
    /// Source frames a sample (Ultra's kernel's stretch).
    ratio: f64,
}

/// `wrap` on a level `scale` of the sample's own frames.
fn scaled(wrap: Wrap, scale: f64) -> Wrap {
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let at = |frame: i64| (frame as f64 * scale) as i64;
    match wrap {
        Wrap::None => Wrap::None,
        Wrap::Forward { from, to, lapped } => Wrap::Forward {
            from: at(from),
            to: at(to),
            lapped,
        },
        Wrap::Mirror { from, to, lapped } => Wrap::Mirror {
            from: at(from),
            to: at(to),
            lapped,
        },
    }
}

/// Whether every tap from `first` to `last` reads the lane as it is — no wrap in reach.
fn plain(wrap: Wrap, first: i64, last: i64) -> bool {
    first >= 0
        && match wrap {
            Wrap::None => true,
            Wrap::Forward { from, to, lapped } => last < to && (first >= from || !lapped),
            Wrap::Mirror { from, to, lapped } => last < to - 1 && (first >= from || !lapped),
        }
}

/// A lane's frame at `index`, wrapped; past either end, silence.
fn tap(lane: &[f32], wrap: Wrap, index: i64) -> f32 {
    usize::try_from(wrap.tap(index))
        .ok()
        .and_then(|at| lane.get(at))
        .copied()
        .unwrap_or(0.0)
}

impl Reader<'_> {
    /// ⛔ **A stereo read at `position`** (the sample's own frames), its taps wrapped by `wrap`.
    fn at(&self, position: f64, wrap: Wrap) -> (f64, f64) {
        if !position.is_finite() {
            return (0.0, 0.0);
        }
        if self.quality == Quality::Ultra {
            let source = self.levels.source();
            return read_scaled_pair_wrapped(
                source.lane(0),
                source.lane(1),
                position,
                self.ratio,
                wrap,
            );
        }
        let (left, right) = self.levels.lanes(self.level);
        let p = position * self.scale;
        let wrap = scaled(wrap, self.scale);
        let whole = warp::floor(p);
        #[allow(clippy::cast_possible_truncation)]
        let (i, f) = (whole as i64, (p - whole) as f32);
        let (l, r) = if self.quality == Quality::Draft {
            if plain(wrap, i - 1, i + 2) {
                grain::read_hermite(left, right, p)
            } else {
                let at = |lane: &[f32], k: i64| tap(lane, wrap, i + k);
                (
                    grain::hermite(at(left, -1), at(left, 0), at(left, 1), at(left, 2), f),
                    grain::hermite(at(right, -1), at(right, 0), at(right, 1), at(right, 2), f),
                )
            }
        } else {
            #[allow(clippy::cast_possible_wrap)]
            let before = SINC_BEFORE as i64;
            if plain(wrap, i - before, i + 8) {
                grain::read_sinc(self.sinc, left, right, p)
            } else {
                let weights = self.sinc.weights(f);
                let (mut l, mut r) = (0.0_f32, 0.0_f32);
                for (k, weight) in weights.iter().enumerate() {
                    #[allow(clippy::cast_possible_wrap)]
                    let index = i + k as i64 - before;
                    l += tap(left, wrap, index) * weight;
                    r += tap(right, wrap, index) * weight;
                }
                (l, r)
            }
        };
        (f64::from(l), f64::from(r))
    }
}

/// ⛔ **One stereo read at the head**, the loop's seam crossfaded or its taps wrapped.
fn read(reader: &Reader<'_>, head: &Head, geometry: &Geometry) -> (f64, f64) {
    let p = head.position;
    if let Some((from, to)) = head.tail {
        let wrap = Wrap::Mirror {
            from: whole(from),
            to: whole(to),
            lapped: head.lapped,
        };
        return reader.at(p, wrap);
    }
    let length = geometry.length();
    match geometry.mode {
        LoopMode::Forward | LoopMode::UntilRelease if head.inside && geometry.fade >= 1.0 => {
            let zone = geometry.le - geometry.fade;
            if p >= zone && p < geometry.le {
                let t = (p - zone) / geometry.fade;
                let (a_left, a_right) = reader.at(p, Wrap::None);
                let (b_left, b_right) = reader.at(p - length, Wrap::None);
                return (
                    (b_left - a_left) * t + a_left,
                    (b_right - a_right) * t + a_right,
                );
            }
            reader.at(p, Wrap::None)
        }
        LoopMode::Reverse if !head.lapped && head.inside => {
            // ⚠ Before its first turn the head meets the loop's end as a mirror.
            let wrap = Wrap::Mirror {
                from: whole(geometry.ls),
                to: whole(geometry.le),
                lapped: false,
            };
            reader.at(p, wrap)
        }
        LoopMode::Reverse if head.lapped && geometry.fade >= 1.0 => {
            let zone = geometry.ls + geometry.fade;
            if p >= geometry.ls && p < zone {
                let t = (zone - p) / geometry.fade;
                let (a_left, a_right) = reader.at(p, Wrap::None);
                let (b_left, b_right) = reader.at(p + length, Wrap::None);
                return (
                    (b_left - a_left) * t + a_left,
                    (b_right - a_right) * t + a_right,
                );
            }
            reader.at(p, Wrap::None)
        }
        mode if mode.wraps() && head.inside => {
            let wrap = Wrap::Forward {
                from: whole(geometry.ls),
                to: whole(geometry.le),
                lapped: head.lapped,
            };
            reader.at(p, wrap)
        }
        LoopMode::BackAndForth if head.inside => {
            let wrap = Wrap::Mirror {
                from: whole(geometry.ls),
                to: whole(geometry.le),
                lapped: head.lapped,
            };
            reader.at(p, wrap)
        }
        _ => reader.at(p, Wrap::None),
    }
}

/// A whole frame as the read head's index.
fn whole(frames: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    let index = frames as i64;
    index
}

/// ⛔ **Fold `position` into `from .. to` as a wrap**, however far past it went.
fn fold_wrap(position: f64, from: f64, to: f64) -> f64 {
    let length = to - from;
    if length <= 0.0 {
        return from;
    }
    warp::fraction((position - from) / length) * length + from
}

/// ⛔ **Fold `position` into `from ..= last` as turns**, flipping `direction` once per turn.
fn fold_turn(position: f64, from: f64, last: f64, direction: &mut f64) -> f64 {
    let span = last - from;
    if span <= 0.0 {
        return from;
    }
    let u = (position - from) / span;
    let k = warp::floor(u);
    let f = u - k;
    #[allow(clippy::cast_possible_truncation)]
    let odd = (k as i64).rem_euclid(2) == 1;
    if odd {
        *direction = -*direction;
        (1.0 - f) * span + from
    } else {
        f * span + from
    }
}

/// ⛔⛔ **The head moved on one sample**, through the loop or off the region's end.
fn advance(head: &mut Head, step: f64, geometry: &Geometry, leave: bool) {
    head.position += step;
    let p = head.position;
    // ⛔ The tail: back and forth over its window, for ever.
    if let Some((from, to)) = head.tail {
        let last = to - 1.0;
        if p > last || p < from {
            head.position = fold_turn(p, from, last, &mut head.direction);
            head.lapped = true;
        }
        return;
    }
    let (ls, le) = (geometry.ls, geometry.le);
    let mode = if leave && geometry.mode == LoopMode::UntilRelease {
        LoopMode::Off
    } else {
        geometry.mode
    };
    if mode != LoopMode::Off && mode != LoopMode::Tail && !head.inside && p >= ls && p < le {
        head.inside = true;
    }
    match mode {
        LoopMode::Forward | LoopMode::UntilRelease if head.inside => {
            if p >= le || p < ls {
                head.position = fold_wrap(p, ls, le);
                head.lapped = true;
            }
        }
        LoopMode::Reverse => {
            if head.direction > 0.0 && step > 0.0 {
                // ⚠ Travelling forwards, the head turns where it crosses the loop's end, and
                // runs the loop backwards from there.
                if p >= le && (head.inside || p - step < le) {
                    head.inside = true;
                    head.direction = -head.direction;
                    head.position = (2.0 * (le - 1.0) - p).clamp(ls, le - 1.0);
                    head.lapped = true;
                } else if p < geometry.lo || p >= geometry.hi {
                    head.live = false;
                }
            } else if head.inside {
                if p < ls || p >= le {
                    head.position = fold_wrap(p, ls, le);
                    head.lapped = true;
                }
            } else if p < geometry.lo || p >= geometry.hi {
                head.live = false;
            }
        }
        LoopMode::BackAndForth if head.inside => {
            let last = le - 1.0;
            if p > last || p < ls {
                head.position = fold_turn(p, ls, last, &mut head.direction);
                head.lapped = true;
            }
        }
        LoopMode::Tail => {
            // ⚠ Reaching the region's end, the tail begins there rather than the sound ending.
            let off_end = if step >= 0.0 {
                p >= geometry.hi - 1.0
            } else {
                p < geometry.lo
            };
            if off_end {
                let window = tail_window(
                    p.clamp(geometry.lo, geometry.hi - 1.0),
                    geometry,
                    step >= 0.0,
                );
                head.tail = Some(window);
                head.position = fold_turn(p, window.0, window.1 - 1.0, &mut head.direction);
                head.lapped = true;
            }
        }
        _ => {
            if p < geometry.lo || p >= geometry.hi {
                head.live = false;
            }
        }
    }
    if !head.position.is_finite() {
        head.live = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrap_folds_any_overshoot_back_into_the_loop() {
        assert!((fold_wrap(1_010.5, 100.0, 1_000.0) - 110.5).abs() < 1e-9);
        assert!((fold_wrap(99.0, 100.0, 1_000.0) - 999.0).abs() < 1e-9);
        // Many laps in one step.
        assert!((fold_wrap(100.0 + 9.0 * 900.0 + 3.0, 100.0, 1_000.0) - 103.0).abs() < 1e-6);
    }

    #[test]
    fn a_turn_reflects_off_both_ends_and_says_which_way() {
        let mut direction = 1.0;
        let folded = fold_turn(1_002.0, 0.0, 1_000.0, &mut direction);
        assert!((folded - 998.0).abs() < 1e-9);
        assert_eq!(direction, -1.0);
        let mut direction = -1.0;
        let folded = fold_turn(-3.0, 0.0, 1_000.0, &mut direction);
        assert!((folded - 3.0).abs() < 1e-9);
        assert_eq!(direction, 1.0);
        // Two turns in one step: back the same way.
        let mut direction = 1.0;
        let folded = fold_turn(2_005.0, 0.0, 1_000.0, &mut direction);
        assert!((folded - 5.0).abs() < 1e-9);
        assert_eq!(direction, 1.0);
    }

    #[test]
    fn the_modes_are_the_selectors_order() {
        for (index, name) in fields::LOOP_MODES.iter().enumerate() {
            let mode = LoopMode::from_index(index);
            let expected = match *name {
                "Off" => LoopMode::Off,
                "Forward" => LoopMode::Forward,
                "Back and Forth" => LoopMode::BackAndForth,
                "Reverse" => LoopMode::Reverse,
                "Until Release" => LoopMode::UntilRelease,
                _ => LoopMode::Tail,
            };
            assert_eq!(mode, expected, "{name}");
        }
        assert_eq!(fields::SLICE_MODES.len(), 4);
        assert_eq!(SliceMode::from_index(3), SliceMode::ByKey);
    }
}
