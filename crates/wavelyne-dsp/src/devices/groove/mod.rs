//! ⛔⛔ **`Wavelyne Groove` — drums moved into a named feel** (TASK-445–447, FR-136–137; Freally
//! Feel's plan, read in that plan's own folder) — and its kit, `Wavelyne Groove Kit`.
//!
//! ▶ A drum part drawn on the grid, played through Groove, sits in a pocket: *Laid-Back
//! Backbeat* puts the snare behind the beat, *Pushed Backbeat* ahead of it. Two feels blend
//! (**Blend**), the whole is scaled (**Depth**), and each of the twelve lanes has its own depth
//! and offset. The maths is [`feel`]'s; the forty feels are [`FACTORY`]'s, each a `.feel.toml`
//! in `feels/`, drafted from Freally Feel's own table for the owner's ear, and a producer's own
//! feel is the device's **Custom** (its state, [`StockDevice::load_state`]).
//!
//! ## ⛔⛔ A clip's note moved EARLY, and no latency
//!
//! A plugin cannot move a note before it is played, so a groove plugin delays everything by a
//! lookahead and reports it. Wavelyne reads its own arrangement ahead: first in a track's note
//! chain, Groove asks the graph for the clips' notes [`READ_AHEAD_MS`] past each block
//! ([`StockDevice::reads_ahead_frames`], `crate::device::ReadAhead`), holds each until it is due,
//! and lets it go up to that much early. **It reports no latency.** ⚠ What arrives NOW — a
//! keyboard, a routed part — cannot be moved early without being delayed: it is held by the
//! card's **Lookahead** (0–80 ms, 20 ms by default) and moved inside that, which is the plan's
//! honest limit, said on the card. ⚠ Anywhere but first in the chain every note is treated as
//! arriving now.
//!
//! ## ⛔ What it never does
//!
//! - A note off every lane (a bass in the same clip) passes **untouched**, on its own frame.
//! - A note's Off is moved with its On, so it never ends before it begins nor sticks.
//! - A playhead that jumps (a locate, a loop's wrap) drops what was read ahead and lets go of
//!   what was sounding — the arrangement's own release follows.
//! - Deterministic: no clock and no randomness, so a bounce is what was heard.

pub mod feel;
mod kit;

use std::sync::OnceLock;

pub(crate) use kit::GrooveKit;

use crate::device::{DeviceSpec, NoteMessage, NoteStream, StockDevice, TimedNote};
use crate::devices::Params;
use feel::{Feel, Settings, LANE_COUNT};

/// ⛔⛔ **THE FORTY FEELS**, by id and file, in the order of Feel A's and Feel B's selector
/// (`registry::FEEL_CHOICES`, its last entry `Custom`).
pub const FACTORY: [(&str, &str); 40] = [
    ("grid-tight", include_str!("feels/01-grid-tight.feel.toml")),
    (
        "laid-back-backbeat",
        include_str!("feels/02-laid-back-backbeat.feel.toml"),
    ),
    (
        "pushed-backbeat",
        include_str!("feels/03-pushed-backbeat.feel.toml"),
    ),
    (
        "pocket-eighths",
        include_str!("feels/04-pocket-eighths.feel.toml"),
    ),
    (
        "driving-eighths",
        include_str!("feels/05-driving-eighths.feel.toml"),
    ),
    (
        "half-time-heavy",
        include_str!("feels/06-half-time-heavy.feel.toml"),
    ),
    (
        "sixteenth-funk-pocket",
        include_str!("feels/07-sixteenth-funk-pocket.feel.toml"),
    ),
    (
        "behind-the-beat-soul",
        include_str!("feels/08-behind-the-beat-soul.feel.toml"),
    ),
    (
        "ahead-funk-push",
        include_str!("feels/09-ahead-funk-push.feel.toml"),
    ),
    (
        "dragged-clap-soul",
        include_str!("feels/10-dragged-clap-soul.feel.toml"),
    ),
    (
        "gospel-sway",
        include_str!("feels/11-gospel-sway.feel.toml"),
    ),
    ("wobble-neo", include_str!("feels/12-wobble-neo.feel.toml")),
    (
        "boom-bap-lazy",
        include_str!("feels/13-boom-bap-lazy.feel.toml"),
    ),
    (
        "lofi-stagger",
        include_str!("feels/14-lofi-stagger.feel.toml"),
    ),
    (
        "trap-roll-rush",
        include_str!("feels/15-trap-roll-rush.feel.toml"),
    ),
    (
        "late-clap-trap",
        include_str!("feels/16-late-clap-trap.feel.toml"),
    ),
    (
        "dusty-16th-swing",
        include_str!("feels/17-dusty-16th-swing.feel.toml"),
    ),
    (
        "half-swing-boom",
        include_str!("feels/18-half-swing-boom.feel.toml"),
    ),
    (
        "four-floor-steady",
        include_str!("feels/19-four-floor-steady.feel.toml"),
    ),
    (
        "rolling-drift",
        include_str!("feels/20-rolling-drift.feel.toml"),
    ),
    (
        "deep-house-swing",
        include_str!("feels/21-deep-house-swing.feel.toml"),
    ),
    (
        "breakbeat-rush",
        include_str!("feels/22-breakbeat-rush.feel.toml"),
    ),
    (
        "two-step-skip",
        include_str!("feels/23-two-step-skip.feel.toml"),
    ),
    (
        "machine-wobble",
        include_str!("feels/24-machine-wobble.feel.toml"),
    ),
    (
        "medium-swing",
        include_str!("feels/25-medium-swing.feel.toml"),
    ),
    (
        "loose-triplet-swing",
        include_str!("feels/26-loose-triplet-swing.feel.toml"),
    ),
    ("fast-swing", include_str!("feels/27-fast-swing.feel.toml")),
    (
        "blues-shuffle",
        include_str!("feels/28-blues-shuffle.feel.toml"),
    ),
    (
        "half-time-shuffle",
        include_str!("feels/29-half-time-shuffle.feel.toml"),
    ),
    (
        "brush-ballad-drift",
        include_str!("feels/30-brush-ballad-drift.feel.toml"),
    ),
    (
        "tresillo-lean",
        include_str!("feels/31-tresillo-lean.feel.toml"),
    ),
    (
        "one-drop-late",
        include_str!("feels/32-one-drop-late.feel.toml"),
    ),
    ("skank-lean", include_str!("feels/33-skank-lean.feel.toml")),
    (
        "triplet-roll-12-8",
        include_str!("feels/34-triplet-roll-12-8.feel.toml"),
    ),
    ("punk-rush", include_str!("feels/35-punk-rush.feel.toml")),
    (
        "gallop-double-kick",
        include_str!("feels/36-gallop-double-kick.feel.toml"),
    ),
    ("doom-drag", include_str!("feels/37-doom-drag.feel.toml")),
    (
        "slow-ballad-sway",
        include_str!("feels/38-slow-ballad-sway.feel.toml"),
    ),
    (
        "dub-heavy-drag",
        include_str!("feels/39-dub-heavy-drag.feel.toml"),
    ),
    (
        "loose-drummer",
        include_str!("feels/40-loose-drummer.feel.toml"),
    ),
];

/// ⛔ Where Custom sits in Feel A's and Feel B's selector.
pub const CUSTOM: usize = FACTORY.len();

/// ⛔ **How far ahead of each block Groove reads a clip's notes**, in milliseconds — the
/// earliest a clip's note can be moved, at no latency.
pub const READ_AHEAD_MS: f64 = 80.0;

/// The live lookahead's choices, in milliseconds, in the selector's order.
pub const LOOKAHEAD_MS: [f64; 6] = [0.0, 5.0, 10.0, 20.0, 40.0, 80.0];

/// How many notes Groove can hold waiting to be due.
const MAX_PENDING: usize = 512;

/// ⛔⛔ **THE FORTY, READ ONCE** — off the audio thread, the first time a device is built.
///
/// # Panics
///
/// Never in a build that passed its tests: `every_factory_feel_reads_and_is_authored_here`
/// reads each one. ⚠ A factory feel that did not read would be the grid, said nowhere — so
/// the test is the guard, not a fallback here.
#[must_use]
pub fn factory() -> &'static [Feel] {
    static FEELS: OnceLock<Vec<Feel>> = OnceLock::new();
    FEELS.get_or_init(|| {
        FACTORY
            .iter()
            .map(|(_, text)| Feel::parse(text).unwrap_or_else(|_| Feel::grid()))
            .collect()
    })
}

/// `Wavelyne Groove`'s control indices.
pub(crate) mod controls {
    /// Feel A.
    pub(crate) const FEEL_A: usize = 0;
    /// Feel B.
    pub(crate) const FEEL_B: usize = 1;
    /// A to B, in percent.
    pub(crate) const BLEND: usize = 2;
    /// The whole, in percent.
    pub(crate) const DEPTH: usize = 3;
    /// Snap or Interpolate.
    pub(crate) const BETWEEN: usize = 4;
    /// The live lookahead's choice.
    pub(crate) const LOOKAHEAD: usize = 5;
    /// The first lane's offset; the twelve run on from here.
    pub(crate) const LANE_OFFSET: usize = 6;
    /// The first lane's depth; the twelve run on from here.
    pub(crate) const LANE_DEPTH: usize = LANE_OFFSET + super::LANE_COUNT;
    /// How many controls it has.
    #[cfg(test)]
    pub(crate) const COUNT: usize = LANE_DEPTH + super::LANE_COUNT;
}

/// ⛔ **Feel `index` of the selector**: a factory feel, or the device's own.
fn chosen(index: usize, custom: &Feel) -> &Feel {
    factory().get(index).unwrap_or(custom)
}

/// ⛔ **A lane's note at `quarters` moved** — milliseconds and the velocity ratio — through Feel
/// A and Feel B of the selector (`custom` the device's own feel) and `settings`. ⚠ The one
/// shaping: Groove, the Groove Kit, a print and a bake all move a note here.
#[must_use]
pub fn shape_in(
    custom: &Feel,
    feel_a: usize,
    feel_b: usize,
    settings: &Settings,
    lane: usize,
    quarters: f64,
    tempo_bpm: f64,
) -> (f64, f64) {
    let (a, b) = (chosen(feel_a, custom), chosen(feel_b, custom));
    feel::shape(a, b, settings, lane, quarters, tempo_bpm)
}

/// A control's value read as a whole number — a selector — as `Params::index_at` reads one.
fn whole(value: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let rounded = value.round().max(0.0) as usize;
    rounded
}

/// ⛔ **Groove's controls, as the maths takes them**, read by `get`; `earliest_ms` is the note's
/// own limit. ⚠ The one reading: the device's own (its `Params`) and a saved Groove's
/// ([`settings_of`]) both come here.
fn settings_from(get: impl Fn(usize) -> f64, earliest_ms: f64) -> Settings {
    Settings {
        blend: get(controls::BLEND) / 100.0,
        depth: get(controls::DEPTH) / 100.0,
        interpolate: whole(get(controls::BETWEEN)) == 1,
        earliest_ms,
        lane_depth: core::array::from_fn(|lane| get(controls::LANE_DEPTH + lane) / 100.0),
        lane_offset_ms: core::array::from_fn(|lane| get(controls::LANE_OFFSET + lane)),
    }
}

/// ⛔ **The custom feel a device's state holds** — its `.feel.toml`, UTF-8. ⚠ Refused whole, as
/// every device refuses state it cannot read.
#[must_use]
pub fn custom_from_state(state: &[u8]) -> Option<Feel> {
    std::str::from_utf8(state)
        .ok()
        .and_then(|text| Feel::parse(text).ok())
}

/// ⛔⛔ **A SAVED GROOVE'S CONTROLS, AS THE MATHS TAKES THEM** — Feel A, Feel B and the
/// settings — for whatever re-times a part outside the audio thread (TASK-447's print to a MIDI
/// clip). ⚠ A control past the list is its default, as the device itself reads a short list.
#[must_use]
pub fn settings_of(params: &[f64]) -> (usize, usize, Settings) {
    let spec = crate::registry::find("groove");
    let get = |index: usize| {
        params.get(index).copied().map_or_else(
            || {
                spec.and_then(|spec| spec.params.get(index))
                    .map_or(0.0, |p| p.default)
            },
            |value| {
                spec.and_then(|spec| spec.params.get(index))
                    .map_or(value, |p| p.clamp(value))
            },
        )
    };
    // ⚠ A part printed is read whole, as a clip read ahead is.
    let settings = settings_from(get, READ_AHEAD_MS);
    (
        whole(get(controls::FEEL_A)),
        whole(get(controls::FEEL_B)),
        settings,
    )
}

/// ⛔ **A note of `lane` at `quarters` moved, by the saved Groove** — milliseconds and the
/// velocity ratio; `custom` is the device's own feel (its state), or the grid. ⚠ For one note;
/// a caller moving many reads [`settings_of`] once and moves each with [`shape_in`].
#[must_use]
pub fn shape_saved(
    params: &[f64],
    custom: &Feel,
    lane: usize,
    quarters: f64,
    tempo_bpm: f64,
) -> (f64, f64) {
    let (feel_a, feel_b, settings) = settings_of(params);
    shape_in(custom, feel_a, feel_b, &settings, lane, quarters, tempo_bpm)
}

/// ⛔⛔ **WHAT A SAVED GROOVE PLAYS, BAKED INTO A FEEL OF ITS OWN** — TASK-447's *save as a
/// feel*: Feel A's grid, steps and lanes' tempo exponents, each step of each lane what the
/// controls make of it at Feel A's reference tempo — the blend, the depth, the lanes' depth
/// and offset — so a feel dialled in on the knobs is kept as a file and loaded anywhere.
///
/// ⚠ Authored by the producer: `author` is theirs, and `external_sources` empty — nothing was
/// imported. The file is checked when it is saved (`wavelyne_app::groove::save`).
#[must_use]
pub fn bake(params: &[f64], custom: &Feel, id: &str, name: &str, author: &str, on: &str) -> Feel {
    let (feel_a, feel_b, settings) = settings_of(params);
    let base = chosen(feel_a, custom);
    let mut baked = base.clone();
    baked.id = id.to_owned();
    baked.name = name.to_owned();
    baked.description = format!("Made in Wavelyne Groove from {}.", base.name);
    baked.provenance = feel::Provenance {
        author: author.to_owned(),
        method: "dialled in on Wavelyne Groove's controls and saved".to_owned(),
        authored_on: on.to_owned(),
        external_sources: Vec::new(),
        derived_from: vec![base.id.clone()],
        reviewed: true,
    };
    let step = base.step_quarters();
    for (lane, written) in baked.lanes.iter_mut().enumerate() {
        written.written = true;
        for at in 0..base.length() {
            #[allow(clippy::cast_precision_loss)]
            let quarters = at as f64 * step;
            let (offset, ratio) = shape_in(
                custom,
                feel_a,
                feel_b,
                &settings,
                lane,
                quarters,
                base.reference_bpm,
            );
            written.offset_ms[at] = (offset * 10.0).round() / 10.0;
            written.vel_ratio[at] =
                ((ratio * 1_000.0).round() / 1_000.0).clamp(feel::LEAST_RATIO, 4.0);
        }
    }
    baked
}

/// A note waiting to be due.
#[derive(Clone, Copy, Debug)]
struct Pending {
    /// The device's own frame it is due at.
    due: u64,
    /// What it is.
    message: NoteMessage,
}

/// `Wavelyne Groove`.
pub(crate) struct Groove {
    /// Its controls.
    params: Params,
    /// Samples per second.
    rate: f64,
    /// The device's own feel — Custom (the grid until a state is loaded).
    custom: Feel,
    /// What is waiting to be due, in the order it was held.
    pending: [Pending; MAX_PENDING],
    /// How many are waiting.
    held: usize,
    /// The device's own frame at the start of this block.
    clock: u64,
    /// Where the playhead should be next block, while rolling.
    expected: Option<f64>,
    /// ⛔ Per input pitch, how far its last On was moved and when it is due, so its Off follows.
    sounding: [Option<(i64, u64)>; 128],
    /// Per lane, the latest frame a note of it is due at — the plan's order invariant.
    last_due: [Option<u64>; LANE_COUNT],
    /// How many notes it has moved.
    moved: u32,
}

impl Groove {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let _ = factory();
        Self {
            params: Params::new(spec),
            rate: 48_000.0,
            custom: Feel::grid(),
            pending: [Pending {
                due: 0,
                message: NoteMessage::AllOff,
            }; MAX_PENDING],
            held: 0,
            clock: 0,
            expected: None,
            sounding: [None; 128],
            last_due: [None; LANE_COUNT],
            moved: 0,
        }
    }

    /// The controls, as the maths takes them; `earliest_ms` is the note's own limit.
    fn settings(&self, earliest_ms: f64) -> Settings {
        settings_from(|index| self.params.get(index), earliest_ms)
    }

    /// ⛔ **Nothing held, nothing sounding** — after a jump, an all-off, a reset.
    fn forget(&mut self) {
        self.held = 0;
        self.sounding = [None; 128];
        self.last_due = [None; LANE_COUNT];
    }

    /// How many ticks one frame is at `context`'s tempo.
    fn ticks_per_frame(&self, context: &crate::device::Context<'_>) -> f64 {
        f64::from(context.ppq) * context.tempo_bpm.max(1.0) / 60.0 / self.rate
    }

    /// The live lookahead, in milliseconds.
    fn lookahead_ms(&self) -> f64 {
        LOOKAHEAD_MS[self
            .params
            .index_at(controls::LOOKAHEAD)
            .min(LOOKAHEAD_MS.len() - 1)]
    }

    /// Milliseconds as frames, rounded.
    fn frames_of(&self, ms: f64) -> i64 {
        #[allow(clippy::cast_possible_truncation)]
        let frames = (ms * 0.001 * self.rate).round() as i64;
        frames
    }

    /// ⛔ **Hold `message` until `due`** — or, with nowhere to hold it, let it go now (an Off
    /// is never dropped: that is a stuck note).
    fn hold(&mut self, due: u64, message: NoteMessage, stream: &mut NoteStream<'_>) {
        if self.held < MAX_PENDING {
            self.pending[self.held] = Pending { due, message };
            self.held += 1;
        } else {
            // ⚠ Full: it goes now, early rather than lost — and an Off lost is a stuck note.
            // A stream with no room either says it overflowed.
            let _ = stream.emit(TimedNote { frame: 0, message });
        }
    }

    /// ⛔ **The playhead jumped**: what was read ahead is for a bar it has left. Every On still
    /// waiting is dropped; every Off waiting for an On already heard goes now.
    fn flush(&mut self, stream: &mut NoteStream<'_>) {
        for index in 0..self.held {
            let waiting = self.pending[index];
            if let NoteMessage::Off { note, .. } = waiting.message {
                let heard = self.sounding[usize::from(note & 0x7f)]
                    .is_some_and(|(_, on_due)| on_due < self.clock);
                if heard {
                    let _ = stream.emit(TimedNote {
                        frame: 0,
                        message: waiting.message,
                    });
                }
            }
        }
        self.forget();
    }

    /// ⛔⛔ **One note in.**
    fn take(&mut self, note: TimedNote, scheduled: bool, stream: &mut NoteStream<'_>) {
        let context = stream.context;
        let at = self.clock + u64::from(note.frame);
        let lookahead = self.lookahead_ms();
        // ⛔ A clip's note read ahead is moved from where it is; one arriving now is held by
        // the lookahead first, so it can be moved earlier than it came.
        let base = if scheduled {
            at
        } else {
            at + u64::try_from(self.frames_of(lookahead)).unwrap_or(0)
        };
        let earliest = if scheduled { READ_AHEAD_MS } else { lookahead };
        #[allow(clippy::cast_precision_loss)]
        let quarters = ((context.playhead_ticks as f64)
            + f64::from(note.frame) * self.ticks_per_frame(&context))
            / f64::from(context.ppq.max(1));
        match note.message {
            NoteMessage::On {
                note: pitch,
                velocity,
                place,
            } => {
                let Some(lane) = feel::lane_of(pitch) else {
                    self.hold(at, note.message, stream);
                    return;
                };
                let settings = self.settings(earliest);
                let (offset, ratio) = shape_in(
                    &self.custom,
                    self.params.index_at(controls::FEEL_A),
                    self.params.index_at(controls::FEEL_B),
                    &settings,
                    lane,
                    quarters,
                    context.tempo_bpm,
                );
                let shift = self.frames_of(offset);
                #[allow(clippy::cast_possible_wrap)]
                let wanted = (base as i64 + shift).max(self.clock as i64);
                #[allow(clippy::cast_sign_loss)]
                let mut due = wanted as u64;
                // ⛔ The plan's order invariant: a lane's notes leave in the order they came.
                if let Some(last) = self.last_due[lane] {
                    if due <= last {
                        due = last + 1;
                    }
                }
                self.last_due[lane] = Some(due);
                #[allow(clippy::cast_possible_truncation)]
                let velocity = (f64::from(velocity) * ratio).clamp(1.0 / 127.0, 1.0) as f32;
                #[allow(clippy::cast_possible_wrap)]
                let moved_by = due as i64 - at as i64;
                self.sounding[usize::from(pitch & 0x7f)] = Some((moved_by, due));
                if moved_by != 0 {
                    self.moved = self.moved.saturating_add(1);
                }
                self.hold(
                    due,
                    NoteMessage::On {
                        note: pitch,
                        velocity,
                        place,
                    },
                    stream,
                );
            }
            NoteMessage::Off { note: pitch, .. } => {
                // ⛔ Moved as its On was, and never before it.
                let due = match self.sounding[usize::from(pitch & 0x7f)] {
                    Some((moved_by, on_due)) => {
                        #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
                        let moved = ((at as i64) + moved_by).max(self.clock as i64) as u64;
                        moved.max(on_due + 1)
                    }
                    None => at,
                };
                self.hold(due, note.message, stream);
            }
            NoteMessage::AllOff => {
                // ⛔ Everything stops: nothing waiting is heard, and the all-off goes on its frame.
                self.forget();
                let _ = stream.emit(TimedNote {
                    frame: note
                        .frame
                        .min(u32::try_from(stream.frames.saturating_sub(1)).unwrap_or(0)),
                    message: NoteMessage::AllOff,
                });
            }
            // ⚠ The pedal, expression and the track's wheels pass on their own frame.
            NoteMessage::ChangePedal
            | NoteMessage::Pressure { .. }
            | NoteMessage::Timbre { .. }
            | NoteMessage::Bend { .. }
            | NoteMessage::Channel(_) => self.hold(at, note.message, stream),
        }
    }

    /// ⛔ **Everything due in this block, out**, in the order it is due.
    fn release(&mut self, stream: &mut NoteStream<'_>) {
        let frames = stream.frames as u64;
        let end = self.clock + frames;
        // ⚠ A stable insertion sort by due: the held list is short and mostly in order.
        for index in 1..self.held {
            let mut at = index;
            while at > 0 && self.pending[at - 1].due > self.pending[at].due {
                self.pending.swap(at - 1, at);
                at -= 1;
            }
        }
        let mut kept = 0;
        for index in 0..self.held {
            let waiting = self.pending[index];
            if waiting.due < end {
                let frame = u32::try_from(waiting.due.saturating_sub(self.clock)).unwrap_or(0);
                if !stream.emit(TimedNote {
                    frame,
                    message: waiting.message,
                }) {
                    // ⚠ No room this block: it waits for the next, rather than being lost.
                    self.pending[kept] = Pending {
                        due: end,
                        ..waiting
                    };
                    kept += 1;
                }
            } else {
                self.pending[kept] = waiting;
                kept += 1;
            }
        }
        self.held = kept;
    }
}

impl StockDevice for Groove {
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
        // ⛔ None: a clip's notes are read ahead, and a live note's lookahead is the card's
        // own monitoring delay, said on it — never a delay the graph compensates.
        0
    }

    fn reads_ahead_frames(&self) -> u32 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (READ_AHEAD_MS * 0.001 * self.rate).round() as u32;
        frames
    }

    fn reset(&mut self) {
        self.forget();
        self.clock = 0;
        self.expected = None;
    }

    fn load_state(&mut self, state: &[u8]) -> bool {
        match custom_from_state(state) {
            Some(feel) => {
                self.custom = feel;
                true
            }
            None => false,
        }
    }

    fn recipe_leaves_out(&self) -> Option<&'static str> {
        let custom = self.params.index_at(controls::FEEL_A) == CUSTOM
            || self.params.index_at(controls::FEEL_B) == CUSTOM;
        custom.then_some("customFeel")
    }

    fn moved_notes(&self) -> Option<u32> {
        Some(self.moved)
    }

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        let context = stream.context;
        // ⛔ A jump — a locate, a loop's wrap — drops what was read ahead for the old place.
        #[allow(clippy::cast_precision_loss)]
        let playhead = context.playhead_ticks as f64;
        if context.rolling {
            #[allow(clippy::cast_precision_loss)]
            let block_ticks = stream.frames as f64 * self.ticks_per_frame(&context);
            if let Some(expected) = self.expected {
                if (playhead - expected).abs() > 2.0 + block_ticks * 0.05 {
                    self.flush(stream);
                }
            }
            self.expected = Some(playhead + block_ticks);
        } else {
            self.expected = None;
        }
        let ahead = stream.ahead;
        let input = stream.input();
        for (index, note) in input.iter().enumerate() {
            let scheduled = ahead.frames > 0 && index < ahead.scheduled;
            self.take(*note, scheduled, stream);
        }
        self.release(stream);
        self.clock += stream.frames as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Context, ReadAhead, MAX_BLOCK_NOTES};
    use crate::registry;

    const RATE: f64 = 48_000.0;

    /// ⛔⛔ **The provenance gate (TASK-445)**: every factory feel reads, round-trips byte for
    /// byte, names no outside source, is authored and dated, and sits in the selector under
    /// its own name.
    #[test]
    fn every_factory_feel_reads_and_is_authored_here() {
        let choices =
            registry::find("groove").expect("on the roster").params[controls::FEEL_A].choices;
        assert_eq!(choices.len(), FACTORY.len() + 1);
        assert_eq!(choices[CUSTOM], "Custom");
        let mut ids = std::collections::BTreeSet::new();
        for (index, (id, text)) in FACTORY.iter().enumerate() {
            let feel = Feel::parse(text).unwrap_or_else(|error| panic!("{id}: {error}"));
            assert_eq!(feel.id, *id);
            assert_eq!(
                feel.name, choices[index],
                "{id} is not the selector's {index}"
            );
            assert_eq!(
                feel.to_toml(),
                *text,
                "{id} does not round-trip byte for byte"
            );
            assert!(
                feel.provenance.external_sources.is_empty(),
                "{id} names a source"
            );
            assert!(!feel.provenance.author.is_empty() && !feel.provenance.method.is_empty());
            assert_eq!(feel.provenance.authored_on.len(), 10, "{id} is undated");
            assert!(ids.insert(feel.id.clone()), "{id} twice");
            assert!(
                !feel.description.is_empty(),
                "{id} says nothing of what it encodes"
            );
        }
        // ⛔ And nothing in the folder is not one of the forty: no stray template beside them.
        let folder =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/devices/groove/feels");
        let files = std::fs::read_dir(folder).expect("the feels folder").count();
        assert_eq!(
            files,
            FACTORY.len(),
            "a file in feels/ is not one of the forty"
        );
    }

    /// ⛔ The forty are forty different feels — no two the same table — and only the grid sits
    /// on it.
    #[test]
    fn the_forty_are_forty_feels() {
        let feels = factory();
        for (index, feel) in feels.iter().enumerate() {
            let moves = feel.lanes.iter().any(|lane| {
                lane.offset_ms.iter().any(|o| *o != 0.0) || lane.vel_ratio.iter().any(|v| *v != 1.0)
            });
            assert_eq!(moves, index != 0, "{} moves {moves}", feel.id);
            for other in &feels[..index] {
                assert_ne!(feel.lanes, other.lanes, "{} is {}", feel.id, other.id);
            }
        }
    }

    /// The device, its controls set.
    fn groove(controls: &[(&str, f64)]) -> Box<dyn StockDevice> {
        let spec = registry::find("groove").expect("on the roster");
        let saved: Vec<(usize, f64)> = controls
            .iter()
            .map(|(id, value)| (spec.index_of(id).expect("a control"), *value))
            .collect();
        registry::build_with("groove", &saved, RATE, 512).expect("it builds")
    }

    /// One block of `notes` through `device`, read ahead `ahead` frames, at the playhead.
    fn block(
        device: &mut dyn StockDevice,
        notes: &[TimedNote],
        frames: usize,
        ahead: ReadAhead,
        playhead_ticks: u64,
    ) -> Vec<TimedNote> {
        let mut out = vec![
            TimedNote {
                frame: 0,
                message: NoteMessage::AllOff,
            };
            MAX_BLOCK_NOTES
        ];
        let context = Context {
            sample_rate: RATE,
            tempo_bpm: 90.0,
            ppq: 960,
            rolling: true,
            playhead_ticks,
            ..Context::default()
        };
        let mut stream = NoteStream::new(notes, &mut out, frames, context);
        stream.ahead = ahead;
        device.process_notes(&mut stream);
        stream.written().to_vec()
    }

    /// The ticks a block of `frames` covers at 90 BPM.
    fn ticks(frames: usize) -> u64 {
        (frames as f64 * 960.0 * 90.0 / 60.0 / RATE).round() as u64
    }

    /// Runs `notes` (at absolute frames) through `device` in blocks of `size`, the graph's way:
    /// each block handed the clip's notes up to the read-ahead past it.
    fn play(
        device: &mut dyn StockDevice,
        notes: &[(u64, NoteMessage)],
        size: usize,
        total: usize,
        ahead: bool,
    ) -> Vec<(u64, NoteMessage)> {
        let reach = if ahead {
            device.reads_ahead_frames() as u64
        } else {
            0
        };
        let mut heard = Vec::new();
        let mut handed = 0;
        let mut at = 0_u64;
        while (at as usize) < total {
            let end = at + size as u64;
            let mut this = Vec::new();
            while handed < notes.len() && notes[handed].0 < end + reach {
                this.push(TimedNote {
                    frame: u32::try_from(notes[handed].0.saturating_sub(at)).expect("fits"),
                    message: notes[handed].1,
                });
                handed += 1;
            }
            let read = ReadAhead {
                scheduled: if ahead { this.len() } else { 0 },
                frames: reach as u32,
            };
            let playhead = (at as f64 * 960.0 * 90.0 / 60.0 / RATE).round() as u64;
            for note in block(device, &this, size, read, playhead) {
                heard.push((at + u64::from(note.frame), note.message));
            }
            at = end;
        }
        heard
    }

    /// ⛔⛔ **TASK-446's Verify: a clip's early note lands early, with no reported latency.**
    /// Pushed Backbeat moves the snare on two 12 ms ahead at its reference tempo: read ahead,
    /// it is heard 12 ms early; the kick on one, on time; the device declares nothing.
    #[test]
    fn a_clips_early_note_lands_early_with_no_latency() {
        let spec = registry::find("groove").expect("on the roster");
        let pushed = spec.params[controls::FEEL_A]
            .choices
            .iter()
            .position(|c| *c == "Pushed Backbeat")
            .expect("a feel") as f64;
        let mut device = groove(&[("feel_a", pushed), ("between", 0.0)]);
        assert_eq!(device.latency_samples(), 0, "Groove declared a latency");
        assert!(device.reads_ahead_frames() > 0);
        // ⚠ 90 BPM: a beat is 32,000 frames; the snare on two is at 32,000.
        let beat = 32_000_u64;
        let notes = [
            (0, NoteMessage::on(36, 0.8)),
            (600, NoteMessage::off(36)),
            (beat, NoteMessage::on(38, 0.8)),
            (beat + 600, NoteMessage::off(38)),
        ];
        let heard = play(device.as_mut(), &notes, 256, 40_000, true);
        let snare = heard
            .iter()
            .find(|(_, m)| matches!(m, NoteMessage::On { note: 38, .. }))
            .expect("the snare");
        // ⚠ Pushed Backbeat at 120 BPM: −12 ms at its own tempo, scaled to 90 by k 0.4.
        let want_ms = -12.0 * (120.0_f64 / 90.0).powf(0.4);
        let early = snare.0 as f64 - beat as f64;
        assert!(
            (early - want_ms * 48.0).abs() <= 1.0,
            "the snare landed {early} frames from its beat, not {}",
            want_ms * 48.0
        );
        let kick = heard
            .iter()
            .find(|(_, m)| matches!(m, NoteMessage::On { note: 36, .. }))
            .expect("the kick");
        assert_eq!(kick.0, 0, "the kick on one moved");
        let off = heard
            .iter()
            .find(|(_, m)| matches!(m, NoteMessage::Off { note: 38, .. }))
            .expect("its off");
        assert_eq!(off.0 - snare.0, 600, "the snare's length changed");

        // ⛔ The same clip with nothing read ahead is held by the lookahead — 20 ms late
        // before the feel moves it — which is why Groove asks to read ahead.
        let mut plugin_way = groove(&[("feel_a", pushed), ("between", 0.0)]);
        let heard = play(plugin_way.as_mut(), &notes, 256, 40_000, false);
        let kick = heard
            .iter()
            .find(|(_, m)| matches!(m, NoteMessage::On { note: 36, .. }))
            .expect("the kick");
        // ⚠ 20 ms of lookahead (960 frames), less the feel's 2 ms push on the kick.
        let push = (2.0 * (120.0_f64 / 90.0).powf(0.4) * 48.0).round() as u64;
        assert_eq!(
            kick.0,
            960 - push,
            "with no read-ahead the kick should wait out the 20 ms lookahead"
        );
    }

    /// ⛔ A note off every lane passes untouched, and nothing is left sounding after an all-off.
    #[test]
    fn a_bass_in_the_clip_passes_and_an_all_off_stops_everything() {
        let mut device = groove(&[]);
        let notes = [
            (100, NoteMessage::on(28, 0.9)),
            (8_100, NoteMessage::off(28)),
        ];
        let heard = play(device.as_mut(), &notes, 512, 12_000, true);
        assert_eq!(
            heard.iter().map(|(at, _)| *at).collect::<Vec<_>>(),
            vec![100, 8_100]
        );
        let mut device = groove(&[]);
        let first = block(
            device.as_mut(),
            &[TimedNote {
                frame: 10,
                message: NoteMessage::on(38, 0.8),
            }],
            128,
            ReadAhead::default(),
            0,
        );
        assert!(
            first.is_empty(),
            "a live note was not held by the lookahead"
        );
        let after = block(
            device.as_mut(),
            &[TimedNote {
                frame: 0,
                message: NoteMessage::AllOff,
            }],
            128,
            ReadAhead::default(),
            ticks(128),
        );
        assert_eq!(after.len(), 1);
        assert!(matches!(after[0].message, NoteMessage::AllOff));
        let later = block(
            device.as_mut(),
            &[],
            4_096,
            ReadAhead::default(),
            ticks(256),
        );
        assert!(
            later.is_empty(),
            "a note held across an all-off came out after it"
        );
    }

    /// ⛔ A locate drops what was read ahead: the note for the old place is never heard.
    #[test]
    fn a_jump_drops_what_was_read_ahead() {
        let mut device = groove(&[]);
        let reach = device.reads_ahead_frames();
        let ahead = ReadAhead {
            scheduled: 1,
            frames: reach,
        };
        let first = block(
            device.as_mut(),
            &[TimedNote {
                frame: 300,
                message: NoteMessage::on(38, 0.8),
            }],
            256,
            ahead,
            0,
        );
        assert!(first.is_empty());
        // ⚠ The playhead is four bars on.
        let after = block(device.as_mut(), &[], 1_024, ReadAhead::default(), 960 * 16);
        assert!(
            after
                .iter()
                .all(|n| !matches!(n.message, NoteMessage::On { .. })),
            "{after:?}"
        );
    }

    /// ⛔ Custom: a feel handed as state is the device's own, and a broken one is refused whole.
    #[test]
    fn a_custom_feel_is_kept_and_a_broken_one_refused() {
        let spec = registry::find("groove").expect("on the roster");
        let mut device = Groove::new(spec);
        let text = FACTORY[2]
            .1
            .replace("id = \"pushed-backbeat\"", "id = \"mine\"");
        assert!(device.load_state(text.as_bytes()));
        assert_eq!(device.custom.id, "mine");
        assert!(!device.load_state(b"not a feel"));
        assert_eq!(
            device.custom.id, "mine",
            "a broken state replaced the custom feel"
        );
        let leaves_out = {
            let mut custom = Groove::new(spec);
            custom.set_param(controls::FEEL_A, CUSTOM as f64);
            custom.recipe_leaves_out()
        };
        assert_eq!(leaves_out, Some("customFeel"));
    }

    #[test]
    fn the_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("groove").expect("on the roster");
        assert_eq!(spec.params.len(), controls::COUNT);
        assert_eq!(spec.index_of("feel_a"), Some(controls::FEEL_A));
        assert_eq!(spec.index_of("feel_b"), Some(controls::FEEL_B));
        assert_eq!(spec.index_of("blend"), Some(controls::BLEND));
        assert_eq!(spec.index_of("depth"), Some(controls::DEPTH));
        assert_eq!(spec.index_of("between"), Some(controls::BETWEEN));
        assert_eq!(spec.index_of("lookahead"), Some(controls::LOOKAHEAD));
        for (lane, name) in feel::LANES.iter().enumerate() {
            let words = match *name {
                "hat_closed" => "closed_hat",
                "hat_open" => "open_hat",
                "tom_lo" => "low_tom",
                "tom_mid" => "mid_tom",
                "tom_hi" => "high_tom",
                "perc" => "percussion",
                other => other,
            };
            assert_eq!(
                spec.index_of(&format!("{words}_offset")),
                Some(controls::LANE_OFFSET + lane)
            );
            assert_eq!(
                spec.index_of(&format!("{words}_depth")),
                Some(controls::LANE_DEPTH + lane)
            );
        }
        assert_eq!(
            spec.params[controls::LOOKAHEAD].choices.len(),
            LOOKAHEAD_MS.len()
        );
    }
}
