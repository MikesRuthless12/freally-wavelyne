//! ⛔⛔ **A HARDWARE MIDI KEYBOARD, PLAYED — TASK-034.**
//!
//! ▶ **Nothing in the product ever opened a MIDI port.** `wavelyne_audio::midi`
//! had `ports()`, `OpenPort`, `EventQueue`, `Filter` and `decode()`, built and
//! tested, and `live.rs` promised *"one queue for the virtual keyboard AND a MIDI
//! port"* — while Settings ▸ MIDI said it had no subsystem, and the README, the
//! roadmap and the first-run story all said *"play the MIDI keyboard → sound"*.
//!
//! # ⛔ One path, two doors
//!
//! A key on screen and a key on a controller are the same gesture. So both go
//! through [`Keys`] — the same velocity rule, the same *"to the armed track"*,
//! the same release routing, the same all-off — into the same
//! [`LiveNotes`], which the graph drains in one place, where the capture that
//! makes a take also reads it. ⚠ The only difference is the [`Door`], and that
//! is a *thread*, not a behaviour: see `live.rs`.
//!
//! # ⛔ A note is released on the track it was PLAYED on
//!
//! ▶ The virtual keyboard used to derive the armed channel again at release. A
//! producer who armed another track while holding a key sent the release to
//! the new track, and the note on the old one **sounded until the process was
//! restarted** — B5-7's defect in the piano roll, in the keyboard. [`Keys`]
//! remembers the channel each sounding note went to.
//!
//! # ⛔ What a port carries, and what it does not
//!
//! - **Carried:** note-on with its velocity, note-off (and a note-on at
//!   velocity zero, which *is* a note-off), the sustain pedal (CC 64), and the
//!   panic controllers 120 and 123.
//! - ⚠ **The sustain pedal is held HERE, at the door**, by deferring note-offs
//!   until the pedal lifts. No instrument in the crate holds a note for a
//!   pedal, so this is the only way a pedal can hold one, and it works the same
//!   for every instrument. ⚠ A take therefore records the notes **as long as
//!   they were heard**, not as long as the keys were held.
//! - ⛔ **The lift itself is passed on too**, after the releases it made
//!   ([`Keys::pedal`]): a piano that rings a released note out is damped by a
//!   pedal change (`NoteMessage::ChangePedal`), not by a note-off.
//! - ⛔⛔ **The track's wheels — TASK-381, and a known gap until it:** pitch
//!   bend, the mod wheel (CC 1) and channel pressure. They were dropped here
//!   because the graph's live drain mapped anything that was not a note to
//!   nothing; now they ride the same queue as the notes they bend and reach
//!   every instrument as `NoteMessage::Channel` (see
//!   `wavelyne_dsp::device::Expression` for why channel-wide rather than per
//!   note) and every hosted plugin as MIDI. ⚠ They go to the ARMED track, like
//!   a key: a track armed while the wheel is held is brought to where the
//!   wheel is before its first note, and the track left behind is put back at
//!   rest, so no instrument is left bent by a wheel that has moved on
//!   ([`Keys::express`]).
//! - ⛔ **Dropped, and said so rather than faked:** every other controller,
//!   polyphonic aftertouch and program change. Clock, sysex and active
//!   sensing are refused in the driver (`midi::connect`).
//!
//! # ⛔⛔ The door's own settings — TASK-381
//!
//! Settings ▸ MIDI's **transpose**, **bend range** and **velocity curve**
//! ([`MidiPlaying`]) shape what the HARDWARE keyboard plays, here, before a
//! note reaches the track: a key transposed off the keyboard is dropped, not
//! clamped (`midi::Filter::notes_for`'s rule), the 14-bit wheel is turned into
//! semitones by the range once (`midi::decode`), and the curve bends velocity.
//! ⚠ The on-screen keyboard is not transposed or curved: it draws the notes it
//! plays, and a key that sounded another pitch than the one drawn would be a
//! lie. **Chords** — each key a chord in the project's scale ([`chord_of`],
//! Freally Handscore's toggle) — is both doors', because it is what a key
//! DOES, whichever keyboard it is on.
//!
//! # ⛔ Unplugged mid-note
//!
//! A port that disappears has no note-off coming. Closing one — on a new
//! choice, on a disconnect, or on the device's own panic button — clears what
//! it had queued and releases every note it played, on the track it played it
//! on ([`Hearing::silence`]).
//!
//! # ⚠ Hot-plug is a question asked once a second
//!
//! `midir` reports no arrivals or departures on any backend, so [`MidiIn::watch`]
//! lists the ports once a second while a port is chosen, and nothing at all while
//! none is. A chosen port that has gone is **disconnected**, and it is opened
//! again when a port of the same name comes back (`midi::same_port`).
//!
//! # ⚠ Why the choice is its own document, beside `audio.json`
//!
//! The audio device choice is `audio.json`, written by Rust alone; the MIDI
//! input is the same kind of per-machine fact, so it is `midi.json`, written by
//! Rust alone. Rust reads it at startup and opens the port before the page
//! exists, and there is no second writer to race the preferences merge. ⚠ The
//! door's settings ([`MidiPlaying`]) live in the same document, for the same
//! reason: they are how THIS machine's keyboard plays.

use std::io;
use std::sync::atomic::{AtomicBool, AtomicI8, AtomicU32, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use wavelyne_audio::live::{Door, LiveNotes, Target, MOD_WHEEL};
use wavelyne_audio::midi::{self, Filter, Message, PortInfo};
use wavelyne_audio::mixer::{ChannelId, Mixer};
use wavelyne_project::project::{Scale, ScaleKind};
use wavelyne_project::Project;
use wavelyne_score::model::PadFingers;
use wavelyne_score::padmap::{device_pad, Layout, PADS};

use crate::mixer::Projection;
use crate::store;

/// Where the choice is kept.
pub const SETTINGS_FILE: &str = "midi.json";

/// ⚠ How often a chosen port's presence is checked. See the module header.
pub const WATCH_EVERY: Duration = Duration::from_secs(1);

/// The sustain pedal's controller.
const SUSTAIN: u8 = 64;

/// How many notes MIDI has.
const NOTES: usize = 128;

/// A remembered channel, as stored: the channel plus one, so zero is "none".
const fn stored(channel: u32) -> u32 {
    channel.saturating_add(1)
}

/// ⛔ **The most notes one key plays with Chords on** — a ninth: the pressed
/// note and four thirds stacked on it.
pub const CHORD: usize = 5;

/// The furthest the door transposes, either way — four octaves.
pub const MAX_TRANSPOSE: i8 = 48;

/// The widest bend range the door offers — the MPE standard's 48.
pub const MAX_BEND_RANGE: u8 = 48;

// ─────────────────────────────────────────────────────────────────────────────
// How the keyboard plays — TASK-381
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **How hard a key strikes, reshaped** — Settings ▸ MIDI's velocity curve.
///
/// ⚠ A few named curves rather than a free gamma: a producer matches a curve
/// to their hands by feel, and three is a choice they can hear the difference
/// between.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum VelocityCurve {
    /// As played.
    #[default]
    Linear,
    /// ⚠ **For a light touch**: a soft key plays louder than it was struck.
    Soft,
    /// ⚠ **For a heavy hand**: it takes a hard strike to play loud.
    Hard,
}

impl VelocityCurve {
    /// ⛔ **A velocity, through the curve** — 1–127 in, 1–127 out. A power on
    /// the unit range, so 127 stays 127 and the softest note is never zero
    /// (which is a note-OFF to MIDI). ⚠ Allocates nothing: `midir`'s thread.
    #[must_use]
    pub fn shape(self, velocity: u8) -> u8 {
        let gamma: f32 = match self {
            Self::Linear => return velocity.clamp(1, 127),
            Self::Soft => 0.6,
            Self::Hard => 1.7,
        };
        let unit = f32::from(velocity.clamp(1, 127)) / 127.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let shaped = (unit.powf(gamma) * 127.0).round().clamp(1.0, 127.0) as u8;
        shaped
    }

    /// Its place, for an atomic.
    const fn index(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::Soft => 1,
            Self::Hard => 2,
        }
    }

    /// The inverse of [`Self::index`].
    const fn at(index: u8) -> Self {
        match index {
            1 => Self::Soft,
            2 => Self::Hard,
            _ => Self::Linear,
        }
    }
}

/// ⛔⛔ **HOW THE HARDWARE KEYBOARD PLAYS** — Settings ▸ MIDI, TASK-381. Kept
/// in `midi.json` beside the chosen port; see the module header for what each
/// does and which door it reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct MidiPlaying {
    /// Semitones every key is moved, `-48 ..= 48`. ⚠ The hardware door's.
    pub transpose: i8,
    /// ⛔ How far the pitch wheel bends, in whole semitones, `0 ..= 48`. Two
    /// is what every synth ships with.
    pub bend_range: u8,
    /// How velocity is reshaped. ⚠ The hardware door's.
    pub velocity_curve: VelocityCurve,
    /// ⛔ **Chords** — each key plays a chord in the project's scale.
    pub chords: bool,
    /// How many notes a chord is, `3 ..= 5`: a triad, a seventh, a ninth.
    pub chord_size: u8,
}

impl Default for MidiPlaying {
    fn default() -> Self {
        Self {
            transpose: 0,
            bend_range: 2,
            velocity_curve: VelocityCurve::Linear,
            chords: false,
            chord_size: 3,
        }
    }
}

impl MidiPlaying {
    /// ⚠ **Every number inside its range** — a hand-edited `midi.json` or a
    /// page from another build must not transpose by 120 or build a chord of
    /// none.
    #[must_use]
    pub fn sanitised(self) -> Self {
        Self {
            transpose: self.transpose.clamp(-MAX_TRANSPOSE, MAX_TRANSPOSE),
            bend_range: self.bend_range.min(MAX_BEND_RANGE),
            velocity_curve: self.velocity_curve,
            chords: self.chords,
            chord_size: self.chord_size.clamp(3, 5),
        }
    }
}

/// ⛔⛔ **THE PAD CONTROLLER** — TASK-380C (Freally Handscore's FR-138 and
/// the finger planner's inputs), in `midi.json` beside the port.
///
/// ⛔ **While the armed track's instrument is a drum machine** (`drum_machine`), a
/// controller's note is its PAD — by the map **Learned** in Settings ▸ MIDI,
/// else the common default, 36 the bottom-left pad up to 51
/// (`padmap::device_pad`) — and it plays the note the **layout** gives that
/// pad. The **fingers** are what the stage plans a pad part with (TASK-376
/// reads them, with the layout, through [`MidiIn::pads`]).
///
/// ⚠ `serde(default)` throughout, so a `midi.json` written before it reads
/// as the defaults; and a learned map that is not sixteen distinct notes is
/// dropped on the way in, never half-used ([`Self::sanitised`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct MidiPads {
    /// ⛔ The note each of the controller's pads sends, from the bottom-left
    /// — Learned. `None`: the common default.
    #[serde(deserialize_with = "learned_or_none")]
    #[ts(type = "Array<number> | null")]
    pub learned: Option<[u8; PADS]>,
    /// Which General MIDI note each pad plays.
    #[ts(type = "\"default\" | \"performance\"")]
    pub layout: Layout,
    /// The fingers a pad part is planned with.
    #[ts(type = "\"one-index\" | \"index\" | \"thumbs\" | \"index-middle\" | \"full\"")]
    pub fingers: PadFingers,
}

impl MidiPads {
    /// ⚠ **A learned map is sixteen DISTINCT notes, each a MIDI note**, or it
    /// is the default: two pads on one note would be one pad.
    #[must_use]
    pub fn sanitised(self) -> Self {
        let learned = self.learned.filter(|map| {
            map.iter().all(|note| *note <= 127)
                && map
                    .iter()
                    .enumerate()
                    .all(|(at, note)| !map[..at].contains(note))
        });
        Self { learned, ..self }
    }
}

/// ⛔ **A learned map read whole, or none** — a list that is not sixteen notes
/// is the default, never a refusal of the whole `midi.json` (which would lose
/// the chosen port with it).
fn learned_or_none<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<[u8; PADS]>, D::Error> {
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(value.and_then(|value| serde_json::from_value::<[u8; PADS]>(value).ok()))
}

/// ⛔ **What a controller last struck** — TASK-380C, Learn's counter: how many
/// notes it has struck, ever (wrapping), and the last of them. ⚠ Every strike
/// counts once however short, and whatever track is armed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct MidiStruck {
    /// How many, ever.
    pub count: u32,
    /// The last.
    pub note: u8,
}

/// A learned slot not yet given.
const UNSET: u8 = u8::MAX;

/// ⛔ **The counter, one strike on**: the count in the high 24 bits, the
/// note in the low 8 (Handscore's `PadsShared::struck`).
fn stamp(last: u32, note: u8) -> u32 {
    ((last >> 8).wrapping_add(1) << 8) | u32::from(note)
}

/// ⛔⛔ **WHETHER THE ARMED TRACK PLAYS A DRUM MACHINE** — TASK-380C: the pad
/// controller's map applies then, and only then. ⚠ The instrument the track
/// sounds through (`clipconvert::instrument_of`), so a machine switched off
/// is not one.
#[must_use]
pub fn plays_pads(project: &Project) -> bool {
    crate::mixer::armed_track(project)
        .and_then(|track| project.track(track))
        .and_then(crate::clipconvert::instrument_of)
        .is_some_and(|device| crate::drumpads::pads_of(device).is_some())
}

/// ⛔ **Every scale a project can be in**, in the order an atomic stores them.
/// ⚠ Read through [`kind_index`], whose `match` stops compiling the day
/// `ScaleKind` gains a variant this list does not have.
const KINDS: [ScaleKind; 13] = [
    ScaleKind::Major,
    ScaleKind::Minor,
    ScaleKind::HarmonicMinor,
    ScaleKind::MelodicMinor,
    ScaleKind::Dorian,
    ScaleKind::Phrygian,
    ScaleKind::Lydian,
    ScaleKind::Mixolydian,
    ScaleKind::Locrian,
    ScaleKind::PentatonicMajor,
    ScaleKind::PentatonicMinor,
    ScaleKind::Blues,
    ScaleKind::Chromatic,
];

/// A scale's place in [`KINDS`].
const fn kind_index(kind: ScaleKind) -> u8 {
    match kind {
        ScaleKind::Major => 0,
        ScaleKind::Minor => 1,
        ScaleKind::HarmonicMinor => 2,
        ScaleKind::MelodicMinor => 3,
        ScaleKind::Dorian => 4,
        ScaleKind::Phrygian => 5,
        ScaleKind::Lydian => 6,
        ScaleKind::Mixolydian => 7,
        ScaleKind::Locrian => 8,
        ScaleKind::PentatonicMajor => 9,
        ScaleKind::PentatonicMinor => 10,
        ScaleKind::Blues => 11,
        ScaleKind::Chromatic => 12,
    }
}

/// ⛔⛔ **THE DOOR'S SETTINGS, AS BOTH DOORS READ THEM** — atomics, because
/// the port's door reads them on `midir`'s real-time thread for every key, and
/// that thread must never wait on a lock Settings ▸ MIDI holds. ⚠ One writer at
/// a time (a choice, a restore, a scale followed), so `Relaxed` is enough.
#[derive(Debug)]
pub struct Playing {
    /// Semitones.
    transpose: AtomicI8,
    /// Whole semitones.
    bend_range: AtomicU8,
    /// [`VelocityCurve::index`].
    curve: AtomicU8,
    /// Whether each key is a chord.
    chords: AtomicBool,
    /// 3–5.
    chord_size: AtomicU8,
    /// ⛔ **The project's scale** — its root, as a pitch class.
    root: AtomicU8,
    /// And its kind, as [`kind_index`].
    kind: AtomicU8,
    /// ⛔ TASK-380C: the armed track plays a drum machine, so the pads apply.
    pads_on: AtomicBool,
    /// ⛔ The note each pad plays, by the layout.
    pad_notes: [AtomicU8; PADS],
    /// ⛔ The note each controller pad sends — [`UNSET`] for the default.
    learned: [AtomicU8; PADS],
    /// The layout, `0` default, `1` performance.
    layout: AtomicU8,
    /// The fingers, by [`FINGERS`]' order.
    fingers: AtomicU8,
}

/// The finger sets, in the order an atomic stores them.
const FINGERS: [PadFingers; 5] = [
    PadFingers::OneIndex,
    PadFingers::Index,
    PadFingers::Thumbs,
    PadFingers::IndexMiddle,
    PadFingers::Full,
];

/// A finger set's place in [`FINGERS`] — a `match`, so a set added to the
/// score crate stops this compiling until it is placed.
const fn fingers_index(fingers: PadFingers) -> u8 {
    match fingers {
        PadFingers::OneIndex => 0,
        PadFingers::Index => 1,
        PadFingers::Thumbs => 2,
        PadFingers::IndexMiddle => 3,
        PadFingers::Full => 4,
    }
}

impl Default for Playing {
    fn default() -> Self {
        let playing = Self {
            transpose: AtomicI8::new(0),
            bend_range: AtomicU8::new(0),
            curve: AtomicU8::new(0),
            chords: AtomicBool::new(false),
            chord_size: AtomicU8::new(3),
            root: AtomicU8::new(0),
            kind: AtomicU8::new(kind_index(ScaleKind::Major)),
            pads_on: AtomicBool::new(false),
            pad_notes: [const { AtomicU8::new(0) }; PADS],
            learned: [const { AtomicU8::new(UNSET) }; PADS],
            layout: AtomicU8::new(0),
            fingers: AtomicU8::new(fingers_index(PadFingers::Full)),
        };
        playing.set(MidiPlaying::default());
        playing.set_pads(MidiPads::default());
        playing
    }
}

impl Playing {
    /// ⛔ **New settings**, inside their ranges.
    pub fn set(&self, settings: MidiPlaying) {
        let settings = settings.sanitised();
        self.transpose.store(settings.transpose, Ordering::Relaxed);
        self.bend_range
            .store(settings.bend_range, Ordering::Relaxed);
        self.curve
            .store(settings.velocity_curve.index(), Ordering::Relaxed);
        self.chord_size
            .store(settings.chord_size, Ordering::Relaxed);
        self.chords.store(settings.chords, Ordering::Relaxed);
    }

    /// What they are.
    #[must_use]
    pub fn get(&self) -> MidiPlaying {
        MidiPlaying {
            transpose: self.transpose.load(Ordering::Relaxed),
            bend_range: self.bend_range.load(Ordering::Relaxed),
            velocity_curve: VelocityCurve::at(self.curve.load(Ordering::Relaxed)),
            chords: self.chords.load(Ordering::Relaxed),
            chord_size: self.chord_size.load(Ordering::Relaxed),
        }
    }

    /// ⛔ **The scale a chord is built in** — the project's, followed after
    /// every rebuild ([`MidiIn::follow_scale`]).
    pub fn follow(&self, scale: Scale) {
        self.root.store(scale.root % 12, Ordering::Relaxed);
        self.kind.store(kind_index(scale.kind), Ordering::Relaxed);
    }

    /// ⛔ **The pad controller's settings** — TASK-380C, inside their ranges.
    pub fn set_pads(&self, pads: MidiPads) {
        let pads = pads.sanitised();
        for (slot, note) in self.pad_notes.iter().zip(pads.layout.notes()) {
            slot.store(note, Ordering::Relaxed);
        }
        for (slot, note) in self
            .learned
            .iter()
            .zip(pads.learned.unwrap_or([UNSET; PADS]))
        {
            slot.store(note, Ordering::Relaxed);
        }
        let layout = u8::from(pads.layout == Layout::Performance);
        self.layout.store(layout, Ordering::Relaxed);
        self.fingers
            .store(fingers_index(pads.fingers), Ordering::Relaxed);
    }

    /// ⛔ **The learned map, or `None` until all sixteen are given.** ⚠ Atomics
    /// read into an array on the stack: the port's door asks it on `midir`'s
    /// thread ([`Self::pad_note`]), where nothing is allocated.
    fn learned_map(&self) -> Option<[u8; PADS]> {
        let map: [u8; PADS] = std::array::from_fn(|pad| self.learned[pad].load(Ordering::Relaxed));
        (!map.contains(&UNSET)).then_some(map)
    }

    /// What they are.
    #[must_use]
    pub fn pads(&self) -> MidiPads {
        MidiPads {
            learned: self.learned_map(),
            layout: if self.layout.load(Ordering::Relaxed) == 1 {
                Layout::Performance
            } else {
                Layout::Default
            },
            fingers: FINGERS
                .get(usize::from(self.fingers.load(Ordering::Relaxed)))
                .copied()
                .unwrap_or_default(),
        }
    }

    /// ⛔ Whether the armed track plays a drum machine — followed after every
    /// rebuild ([`MidiIn::follow_pads`]).
    pub fn follow_pads(&self, on: bool) {
        self.pads_on.store(on, Ordering::Relaxed);
    }

    /// ⛔⛔ **A CONTROLLER'S NOTE AS A PAD'S** — TASK-380C, on `midir`'s
    /// thread: atomics read, nothing allocated. `None` while the pads do not
    /// apply, or for a note that is no pad (it plays as it is).
    fn pad_note(&self, key: u8) -> Option<u8> {
        if !self.pads_on.load(Ordering::Relaxed) {
            return None;
        }
        let pad = device_pad(self.learned_map().as_ref(), key)?;
        Some(self.pad_notes[pad].load(Ordering::Relaxed))
    }

    /// The scale chords are built in.
    fn scale(&self) -> (u8, ScaleKind) {
        let kind = KINDS
            .get(usize::from(self.kind.load(Ordering::Relaxed)))
            .copied()
            .unwrap_or(ScaleKind::Major);
        (self.root.load(Ordering::Relaxed), kind)
    }
}

/// ⛔ **A scale degree's semitones above the root**, counting from 1 — degree
/// 8 of a seven-note scale is degree 1 an octave up, which is what makes
/// stacking thirds a matter of adding 2. (`engine::theory::degree_semitone`.)
fn degree_semitone(degrees: &[u8], degree: i32) -> i32 {
    let Ok(count) = i32::try_from(degrees.len()) else {
        return 0;
    };
    if count == 0 {
        return 0;
    }
    let index = usize::try_from((degree - 1).rem_euclid(count)).unwrap_or(0);
    let octave = (degree - 1).div_euclid(count);
    degrees
        .get(index)
        .map_or(0, |semitone| i32::from(*semitone))
        + octave * 12
}

/// ⛔⛔ **THE CHORD ONE KEY MAKES** — the Chords toggle, Freally Handscore's
/// (its `live::ChordKeys`), on MIDI Master's rule: **the pressed note, then
/// scale thirds stacked on its degree**, so adjacent keys are adjacent
/// degrees, each with its own quality (in D minor the second is diminished).
/// `size` is 3 (a triad), 4 (a seventh) or 5 (a ninth). Writes into `out` and
/// answers how many; allocates nothing.
///
/// ⚠ **A port, not a call.** MIDI Master's `chord_from_key_into` lives in
/// `engine::generators`, which this workspace links nothing from (the root
/// `Cargo.toml`: *"never as a generator"*), and it reads the engine's own
/// `Scale` where a project has Wavelyne's [`ScaleKind`]. So the rule is
/// written again over the project's own table and held to MIDI Master's
/// answers by `the_chords_are_midi_masters` — the same way Handscore's page
/// held its mock to the engine's goldens.
///
/// - ⚠ **The pressed note anchors the chord** and stays its bottom; a key
///   between two degrees takes the chord of the degree below it, built on the
///   key itself — never moving the note under the finger.
/// - ⛔ **A note pushed off the keyboard is dropped, not folded**: folding a
///   ninth down an octave would put it under the third.
/// - ⚠ **A chromatic project plays single notes**: it has no thirds to
///   stack, and stacking every other semitone is a cluster, not a chord.
#[must_use]
pub fn chord_of(note: u8, root: u8, kind: ScaleKind, size: u8, out: &mut [u8; CHORD]) -> usize {
    let degrees = kind.intervals();
    out[0] = note;
    if kind == ScaleKind::Chromatic || degrees.is_empty() {
        return 1;
    }
    let pitch_class = (i32::from(note) - i32::from(root)).rem_euclid(12);
    let found = degrees
        .iter()
        .rposition(|semitone| i32::from(*semitone) <= pitch_class)
        .unwrap_or(0);
    let degree = i32::try_from(found).unwrap_or(0) + 1;
    let from = degree_semitone(degrees, degree);
    let mut count = 0;
    for step in 0..i32::from(size.clamp(3, 5)) {
        let pitch = i32::from(note) + degree_semitone(degrees, degree + step * 2) - from;
        if let Ok(pitch) = u8::try_from(pitch) {
            if pitch <= 127 && count < CHORD {
                out[count] = pitch;
                count += 1;
            }
        }
    }
    if count == 0 {
        out[0] = note;
        count = 1;
    }
    count
}

/// ⛔⛔ **POINTS BOTH KEYBOARDS AT THE ARMED TRACK** — `sync_arm`'s routing
/// half, here so a test can drive exactly what the application does.
///
/// ⚠ Call it after every plan rebuild, with the mixer that plan was built
/// from: `Target::follow` re-reads which lane each channel's instrument drains,
/// and a track removed or a project opened moves them. The armed channel is
/// named by ID — [`Projection::channel_of`] — which no rebuild can move.
pub fn aim(target: &Target, project: &Project, projection: &Projection, mixer: &Mixer) {
    target.follow(mixer);
    target.arm(crate::mixer::armed_track(project).and_then(|track| projection.channel_of(track)));
}

/// ⛔⛔ **A NOTE FOR ONE CHANNEL'S OWN INSTRUMENT** — the piano roll's
/// audition, which plays the CLIP's track rather than the armed one (B5-7).
///
/// ▶ **It pushed `ChannelId.0` as the lane** (H2 item 1), and the engine
/// drains by POSITION — so after a track removal or a project open the roll
/// auditioned another track, or a lane nothing drains. ⛔ Resolved here through
/// the lane table both keyboards use, at the moment of the push: `main.rs`
/// remembers the channel by ID for the release, and a removal in between moves
/// the lane, never the id.
///
/// Answers whether it was queued: `false` for a channel no instrument drains.
pub fn audition(live: &LiveNotes, target: &Target, channel: ChannelId, message: Message) -> bool {
    target
        .lane_of(channel)
        .is_some_and(|lane| live.push_from(Door::Screen, lane, message))
}

// ─────────────────────────────────────────────────────────────────────────────
// One door's keys
// ─────────────────────────────────────────────────────────────────────────────

/// What became of one message sent to a remembered channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sent {
    /// Queued, on the lane that channel's instrument drains.
    Queued,
    /// ⚠ The lane had no room. A note it was releasing is still sounding.
    Full,
    /// ⛔ No instrument drains that channel — it was removed, an opened project
    /// replaced it, or it never had one. Nothing of a note on it can sound.
    Gone,
}

/// ⛔⛔ **WHAT ONE DOOR IS HOLDING, AND WHERE EACH NOTE WENT.**
///
/// ⚠ **Atomics, not a lock**, because the port's copy is written on `midir`'s
/// real-time thread and read again by whichever thread closes the port. Each
/// door has one writer at a time, so `Relaxed` is enough for the state; the
/// queue's own ordering is what carries a note to the audio thread.
///
/// ⛔⛔ **Where a note went is remembered by channel ID, and turned into a lane
/// only when a message is sent** — H2 item 1. It was remembered as the lane,
/// and the lane is the channel's POSITION: remove a track while a key is held
/// and the release went to whichever track slid into that place, while the
/// instrument, carried across the rebuild, held the note for ever.
///
/// ⛔⛔ **A KEY AND A NOTE ARE TWO THINGS** — TASK-381. Transposed, or a chord,
/// a key sounds other pitches than its own, so what each KEY struck is kept
/// ([`Self::struck`]), and its release lets go exactly those — never what the
/// settings would make of it now (the CRD4 lesson the chord builder `Wavelyne Chord Builder`
/// learned first). Per NOTE, how many keys are holding it ([`Self::holders`]):
/// two chords that share a tone let it go only with the last.
#[derive(Debug)]
pub struct Keys {
    /// Which lane of the queue this door writes.
    door: Door,
    /// Where notes go.
    live: Arc<LiveNotes>,
    /// ⛔ Which channel is armed — the SAME one for both doors.
    target: Arc<Target>,
    /// ⛔ How the keyboard plays — the SAME settings for both doors.
    playing: Arc<Playing>,
    /// ⛔ The channel each NOTE is sounding on — its ID, stored plus one.
    sounding: [AtomicU32; NOTES],
    /// ⛔ How many keys hold each NOTE on the channel it sounds on.
    holders: [AtomicU8; NOTES],
    /// ⛔ The channel each NOTE was last sent to since the last all-off — its
    /// ID, stored plus one — what an all-off releases. ⚠ Wider than [`Self::sounding`] on
    /// purpose: a release that was queued and then lost is still covered.
    touched: [AtomicU32; NOTES],
    /// Whether each KEY is physically down.
    down: [AtomicBool; NOTES],
    /// ⛔ **The notes each KEY struck**, the first [`Self::width`] of them.
    struck: [[AtomicU8; CHORD]; NOTES],
    /// How many of each key's [`Self::struck`] are real.
    width: [AtomicU8; NOTES],
    /// ⛔ The channel each KEY struck them on, stored plus one.
    struck_on: [AtomicU32; NOTES],
    /// Whether the sustain pedal is down.
    pedal: AtomicBool,
    /// ⛔ **Where the pitch wheel is**, in semitones, as `f32` bits.
    bend: AtomicU32,
    /// The range it was scaled by.
    bend_range: AtomicU8,
    /// ⛔ Where the mod wheel is, 0–127.
    modulation: AtomicU8,
    /// ⛔ How hard the keyboard is pressed, 0–127.
    pressure: AtomicU8,
    /// ⛔⛔ **The one channel that has heard the wheels**, stored plus one, or
    /// zero for none — every other is at rest. See [`Self::express`].
    expressed: AtomicU32,
    /// ⛔ **A channel put back at rest whose rest may not have arrived** — R3-3:
    /// queued when the wheels left it with nothing armed, and a panic's clear
    /// of the queue can still drop it. The next all-off rests it again
    /// ([`Self::wheels_rest`]).
    parked: AtomicU32,
}

impl Keys {
    /// A door with nothing held, playing as `playing` says.
    #[must_use]
    pub fn new(
        door: Door,
        live: Arc<LiveNotes>,
        target: Arc<Target>,
        playing: Arc<Playing>,
    ) -> Self {
        Self {
            door,
            live,
            target,
            playing,
            sounding: [const { AtomicU32::new(0) }; NOTES],
            holders: [const { AtomicU8::new(0) }; NOTES],
            touched: [const { AtomicU32::new(0) }; NOTES],
            down: [const { AtomicBool::new(false) }; NOTES],
            struck: [const { [const { AtomicU8::new(0) }; CHORD] }; NOTES],
            width: [const { AtomicU8::new(0) }; NOTES],
            struck_on: [const { AtomicU32::new(0) }; NOTES],
            pedal: AtomicBool::new(false),
            bend: AtomicU32::new(0),
            bend_range: AtomicU8::new(2),
            modulation: AtomicU8::new(0),
            pressure: AtomicU8::new(0),
            expressed: AtomicU32::new(0),
            parked: AtomicU32::new(0),
        }
    }

    /// The armed channel, as a remembered one is stored (plus one), or `None`.
    fn armed(&self) -> Option<u32> {
        self.target.armed().map(|channel| stored(channel.0))
    }

    /// ⛔ **Sends one message to a remembered channel**, on the lane that
    /// channel's instrument drains NOW — see the note on [`Keys`].
    fn send(&self, channel: u32, message: Message) -> Sent {
        let Some(lane) = channel
            .checked_sub(1)
            .and_then(|id| self.target.lane_of(ChannelId(id)))
        else {
            return Sent::Gone;
        };
        if self.live.push_from(self.door, lane, message) {
            Sent::Queued
        } else {
            Sent::Full
        }
    }

    /// ⛔ **A key goes down.** Answers `false` when nothing is armed, when no
    /// instrument drains the armed track, the queue had no room, or the key was
    /// transposed off the keyboard — ⚠ and the on-screen keyboard draws itself
    /// as having nowhere to play on that answer.
    ///
    /// ⛔ **Refused, not queued, for a track no instrument drains** — a group,
    /// say (H2 item 6). Queued, the notes waited in a lane nothing read, up to
    /// 256 of them, and played all at once the day something drained it.
    ///
    /// ⚠ **Velocity is 1–127.** A note-on at velocity zero is a note-*off* in
    /// MIDI; letting one in here would make a key that could hang a note by
    /// being pressed very gently.
    ///
    /// ⛔ TASK-381: the hardware door's transpose and velocity curve, then
    /// Chords, both doors' ([`chord_of`]); and the wheels brought to this
    /// track before the note, so a note struck while the wheel is held starts
    /// bent wherever it is played.
    pub fn press(&self, key: u8, velocity: u8) -> bool {
        let key = key.min(127);
        let index = usize::from(key);
        self.down[index].store(true, Ordering::Relaxed);
        // ⛔ A lesson hears the key as it was played (TASK-401), either door.
        crate::score::lessons::keys::heard(key, velocity, true);
        let Some(channel) = self.armed() else {
            return false;
        };
        // ⚠ **Struck again while it still sounds** — held by the pedal, or on a
        // track since disarmed. Released first, where it is sounding, so the
        // new strike is a new note rather than a second voice nobody lets go.
        if self.width[index].load(Ordering::Relaxed) > 0 {
            self.let_go(index);
        }
        let Some((note, velocity)) = self.shape(key, velocity) else {
            return false;
        };
        self.wheels_follow(channel);
        let mut notes = [note; CHORD];
        // ⛔ R4-8, M3's closeout (decided 2026-10-31): **no Chords while the
        // pads apply** — with a drum machine armed, one pad hit stacked thirds
        // into three to five kit pieces, and a chord of kit pieces is never
        // what a pad means. Either door: the screen's keys there are kit
        // pieces too.
        let chords = self.playing.chords.load(Ordering::Relaxed)
            && !self.playing.pads_on.load(Ordering::Relaxed);
        let count = if chords {
            let (root, kind) = self.playing.scale();
            let size = self.playing.chord_size.load(Ordering::Relaxed);
            chord_of(note, root, kind, size, &mut notes)
        } else {
            1
        };
        let mut width = 0;
        for &out in &notes[..count] {
            let at = usize::from(out & 0x7F);
            // ⚠ **A note already sounding is struck anew**, released first
            // where it sounds — another key's chord tone, or a pedalled note.
            // ⚠ On another track, its holders there have lost it.
            let before = self.sounding[at].load(Ordering::Relaxed);
            if before != 0 {
                let _ = self.send(
                    before,
                    Message::NoteOff {
                        note: out,
                        velocity: 0,
                    },
                );
                if before != channel {
                    self.holders[at].store(0, Ordering::Relaxed);
                }
            }
            let message = Message::note_on(out, velocity.clamp(1, 127));
            if self.send(channel, message) != Sent::Queued {
                continue;
            }
            self.sounding[at].store(channel, Ordering::Relaxed);
            let holding = if before == channel {
                self.holders[at].load(Ordering::Relaxed).saturating_add(1)
            } else {
                1
            };
            self.holders[at].store(holding, Ordering::Relaxed);
            self.touched[at].store(channel, Ordering::Relaxed);
            self.struck[index][width].store(out, Ordering::Relaxed);
            width += 1;
        }
        self.struck_on[index].store(channel, Ordering::Relaxed);
        self.width[index].store(u8::try_from(width).unwrap_or(0), Ordering::Relaxed);
        width > 0
    }

    /// ⛔ **What a key plays**, after the hardware door's transpose and
    /// velocity curve, or `None` for a key transposed off the keyboard —
    /// dropped, not clamped, so a high chord never piles onto note 127.
    fn shape(&self, key: u8, velocity: u8) -> Option<(u8, u8)> {
        let velocity = velocity.clamp(1, 127);
        if self.door != Door::Port {
            return Some((key, velocity));
        }
        let curve = VelocityCurve::at(self.playing.curve.load(Ordering::Relaxed));
        // ⛔ TASK-380C: a pad of the controller plays its pad's note — a place,
        // not a pitch, so the transpose does not move it.
        if let Some(note) = self.playing.pad_note(key) {
            return Some((note, curve.shape(velocity)));
        }
        let transpose = self.playing.transpose.load(Ordering::Relaxed);
        let note = u8::try_from(i16::from(key) + i16::from(transpose))
            .ok()
            .filter(|note| *note <= 127)?;
        Some((note, curve.shape(velocity)))
    }

    /// ⛔ **A key comes up.** It is released on the track it was played on —
    /// see the module header — or held, while the pedal is down.
    pub fn release(&self, key: u8) -> bool {
        let key = key.min(127);
        let index = usize::from(key);
        self.down[index].store(false, Ordering::Relaxed);
        crate::score::lessons::keys::heard(key, 0, false);
        if self.pedal.load(Ordering::Relaxed) {
            // ⚠ Held by the pedal: it sounds until the pedal lifts.
            return true;
        }
        self.let_go(index)
    }

    /// ⛔⛔ **EVERY NOTE ONE KEY STRUCK, LET GO** — on the track it struck
    /// them on, and each only when no other key still holds it. Answers
    /// whether all of them went out.
    ///
    /// ⚠ A release the queue had no room for stays SOUNDING, and the key keeps
    /// it, so the next all-off still reaches it. ⛔ One whose track has gone is
    /// forgotten: its instrument went with it, so nothing of the note can be
    /// sounding.
    ///
    /// ⚠ KNOWN LIMIT — final review of 2026-09-25 (item 7), unverified: that
    /// "went with it" is assumed, not checked. A key held while the SAME
    /// project is reopened may find its channel gone (`Sent::Gone`) while an
    /// instrument carried across the rebuild still holds the voice — the
    /// release is forgotten here and the note may stick until the transport
    /// stops or the track is rebuilt. The fix, if it is seen: send every
    /// instrument an all-off when a project is replaced.
    fn let_go(&self, index: usize) -> bool {
        let width = usize::from(self.width[index].load(Ordering::Relaxed)).min(CHORD);
        if width == 0 {
            return false;
        }
        let channel = self.struck_on[index].load(Ordering::Relaxed);
        let mut kept = 0;
        for which in 0..width {
            let out = self.struck[index][which].load(Ordering::Relaxed);
            let at = usize::from(out & 0x7F);
            // ⚠ Struck anew on another track since: let go there already.
            if self.sounding[at].load(Ordering::Relaxed) != channel {
                continue;
            }
            let holders = self.holders[at].load(Ordering::Relaxed);
            if holders > 1 {
                // ⛔ Another key still holds it.
                self.holders[at].store(holders - 1, Ordering::Relaxed);
                continue;
            }
            if self.send(
                channel,
                Message::NoteOff {
                    note: out,
                    velocity: 0,
                },
            ) == Sent::Full
            {
                self.struck[index][kept].store(out, Ordering::Relaxed);
                kept += 1;
            } else {
                self.sounding[at].store(0, Ordering::Relaxed);
                self.holders[at].store(0, Ordering::Relaxed);
            }
        }
        self.width[index].store(u8::try_from(kept).unwrap_or(0), Ordering::Relaxed);
        kept == 0
    }

    /// ⛔ **The sustain pedal.** Lifting it releases every note it was holding
    /// whose key is no longer down.
    ///
    /// ⛔ **And then the lift itself is passed on**, after those releases, to
    /// every track this door played since the last all-off: a piano that rings
    /// a released note out (`NoteMessage::ChangePedal`) is damped by the pedal
    /// changing, not by a note-off, so without it a lifted pedal left the
    /// whole chord ringing (Freally MIDI Master's review of 2026-10-12).
    pub fn pedal(&self, down: bool) {
        self.pedal.store(down, Ordering::Relaxed);
        crate::score::lessons::keys::heard(crate::score::lessons::keys::PEDAL, 0, down);
        if down {
            return;
        }
        for index in 0..NOTES {
            if !self.down[index].load(Ordering::Relaxed)
                && self.width[index].load(Ordering::Relaxed) > 0
            {
                self.let_go(index);
            }
        }
        let lifted = Message::Control {
            controller: SUSTAIN,
            value: 0,
        };
        for (index, touched) in self.touched.iter().enumerate() {
            let channel = touched.load(Ordering::Relaxed);
            // ⚠ Once per track: the first note that went to it carries it.
            let first = !self.touched[..index]
                .iter()
                .any(|earlier| earlier.load(Ordering::Relaxed) == channel);
            if channel != 0 && first {
                let _ = self.send(channel, lifted);
            }
        }
    }

    /// ⛔⛔ **EVERYTHING THIS DOOR PLAYED, RELEASED — on the track each note
    /// went to.**
    ///
    /// ▶ **It used to be 128 note-offs to whatever was armed NOW**, after
    /// throwing the whole queue away. A note played on the track that was armed
    /// before stayed on; and throwing the queue away dropped the OTHER door's
    /// releases too — a hardware keyboard's note-off lost because an on-screen
    /// panel closed. ⚠ The releases are queued BEHIND anything still waiting,
    /// so a note-on still in the queue is let go straight after it sounds rather
    /// than after the all-off, which is what made the old clear necessary.
    ///
    /// ⛔ TASK-381: **and the wheels are put back at rest** on the track that
    /// heard them — a keyboard unplugged with its wheel held must not leave
    /// the instrument bent for ever.
    pub fn all_off(&self) {
        self.pedal.store(false, Ordering::Relaxed);
        for index in 0..NOTES {
            self.down[index].store(false, Ordering::Relaxed);
            self.width[index].store(0, Ordering::Relaxed);
        }
        for (index, touched) in self.touched.iter().enumerate() {
            let channel = touched.swap(0, Ordering::Relaxed);
            if channel == 0 {
                continue;
            }
            let Ok(note) = u8::try_from(index) else {
                continue;
            };
            if self.send(channel, Message::NoteOff { note, velocity: 0 }) == Sent::Full {
                // ⚠ No room: kept, so the next all-off tries again.
                touched.store(channel, Ordering::Relaxed);
            } else {
                self.sounding[index].store(0, Ordering::Relaxed);
                self.holders[index].store(0, Ordering::Relaxed);
            }
        }
        self.wheels_rest();
    }

    // ── The wheels — TASK-381 ───────────────────────────────────────────────

    /// ⛔⛔ **THE PITCH WHEEL, THE MOD WHEEL OR CHANNEL PRESSURE MOVED** — sent
    /// to the armed track, on the queue the notes go on, so a bend and the
    /// note it bends arrive in the order they were played.
    ///
    /// ⛔ **Kept here, too**, because an instrument holds the wheels per track
    /// and a producer can arm another track with the wheel still held: the
    /// first message to a new track brings it every wheel where it is
    /// ([`Self::wheels_to`]) and puts the one left behind back at rest. So no
    /// track is left bent by a wheel that has moved on, and a note struck on
    /// the new track starts bent.
    ///
    /// ⛔ **With nothing armed it is remembered, and the track that had the
    /// wheels is put back at rest** (R3-3, M3's closeout). ▶ It used to be
    /// remembered alone: a wheel returned to rest after the track was disarmed
    /// told nobody, every later panic, unplug and all-off found the wheels "at
    /// rest" and sent nothing, and the instrument kept the bend for ever — and
    /// re-armed, the track was taken to hold the wheels already, so a note
    /// struck there started where the wheel had been, not where it was.
    pub fn express(&self, message: Message) {
        match message {
            Message::PitchBend { semitones, range } => {
                let semitones = if semitones.is_finite() {
                    semitones
                } else {
                    0.0
                };
                self.bend.store(semitones.to_bits(), Ordering::Relaxed);
                self.bend_range.store(range, Ordering::Relaxed);
            }
            Message::Control {
                controller: MOD_WHEEL,
                value,
            } => self.modulation.store(value, Ordering::Relaxed),
            Message::ChannelPressure { value } => self.pressure.store(value, Ordering::Relaxed),
            Message::NoteOn { .. }
            | Message::NoteOff { .. }
            | Message::Control { .. }
            | Message::NoteTimbre { .. }
            | Message::NotePressure { .. }
            | Message::AllNotesOff => return,
        }
        let Some(channel) = self.armed() else {
            self.wheels_leave();
            return;
        };
        if self.expressed.load(Ordering::Relaxed) == channel {
            let _ = self.send(channel, message);
        } else {
            self.wheels_to(channel);
        }
    }

    /// ⛔ **Nothing is armed: the track that had the wheels is put back at
    /// rest**, and holds them no longer — so the next track armed, that one
    /// again included, is brought to where the wheels are before its first
    /// note ([`Self::wheels_follow`]). ⚠ Remembered as [`Self::parked`] too,
    /// for a panic that clears the queue before its rest is drained.
    fn wheels_leave(&self) {
        let before = self.expressed.swap(0, Ordering::Relaxed);
        if before == 0 {
            return;
        }
        self.parked.store(before, Ordering::Relaxed);
        let _ = self.rest_on(before);
    }

    /// The three wheels at rest, sent to `channel`. Answers whether every one
    /// found room.
    fn rest_on(&self, channel: u32) -> bool {
        // ⚠ Every one is sent, whatever the one before found: no short circuit.
        let mut room = true;
        for message in self.rest() {
            room &= self.send(channel, message) != Sent::Full;
        }
        room
    }

    /// The three wheels where they are, as messages.
    fn wheels(&self) -> [Message; 3] {
        [
            Message::PitchBend {
                semitones: f32::from_bits(self.bend.load(Ordering::Relaxed)),
                range: self.bend_range.load(Ordering::Relaxed),
            },
            Message::Control {
                controller: MOD_WHEEL,
                value: self.modulation.load(Ordering::Relaxed),
            },
            Message::ChannelPressure {
                value: self.pressure.load(Ordering::Relaxed),
            },
        ]
    }

    /// The three wheels at rest, as messages.
    fn rest(&self) -> [Message; 3] {
        [
            Message::PitchBend {
                semitones: 0.0,
                range: self.bend_range.load(Ordering::Relaxed),
            },
            Message::Control {
                controller: MOD_WHEEL,
                value: 0,
            },
            Message::ChannelPressure { value: 0 },
        ]
    }

    /// Whether every wheel is at rest.
    fn at_rest(&self) -> bool {
        f32::from_bits(self.bend.load(Ordering::Relaxed)) == 0.0
            && self.modulation.load(Ordering::Relaxed) == 0
            && self.pressure.load(Ordering::Relaxed) == 0
    }

    /// ⛔ **The wheels move to `channel`**: the track that had them is put
    /// back at rest, and `channel` hears every wheel that is not. ⚠ Only those:
    /// every track but the one that had them is already at rest.
    fn wheels_to(&self, channel: u32) {
        let before = self.expressed.swap(channel, Ordering::Relaxed);
        if before != 0 && before != channel {
            for message in self.rest() {
                let _ = self.send(before, message);
            }
        }
        for message in self.wheels() {
            let resting = match message {
                Message::PitchBend { semitones, .. } => semitones == 0.0,
                Message::Control { value, .. } | Message::ChannelPressure { value } => value == 0,
                Message::NoteOn { .. }
                | Message::NoteOff { .. }
                | Message::NoteTimbre { .. }
                | Message::NotePressure { .. }
                | Message::AllNotesOff => true,
            };
            if !resting {
                let _ = self.send(channel, message);
            }
        }
    }

    /// ⛔ **Before a note on `channel`**: the wheels follow it there, unless
    /// they are at rest — and then every track already is.
    fn wheels_follow(&self, channel: u32) {
        if self.expressed.load(Ordering::Relaxed) != channel && !self.at_rest() {
            self.wheels_to(channel);
        }
    }

    /// ⛔ **The wheels back at rest**, and the track that heard them told.
    ///
    /// ⛔ **Told whatever the stored wheels say** (R3-3, M3's closeout). They
    /// say where the WHEEL is, not what the track last heard: a rest lost to a
    /// full queue, or queued and then cleared by a panic, leaves the track bent
    /// with the wheel at rest — and this trusted the wheel and sent nothing.
    /// So the track that had them, and one put back at rest whose rest may not
    /// have arrived ([`Self::parked`]), are each sent the rest; one with no
    /// room is kept, so the next all-off tries again, as a note-off is.
    fn wheels_rest(&self) {
        let before = self.expressed.swap(0, Ordering::Relaxed);
        let parked = self.parked.swap(0, Ordering::Relaxed);
        self.bend.store(0.0_f32.to_bits(), Ordering::Relaxed);
        self.modulation.store(0, Ordering::Relaxed);
        self.pressure.store(0, Ordering::Relaxed);
        if before != 0 && !self.rest_on(before) {
            self.parked.store(before, Ordering::Relaxed);
        }
        if parked != 0 && parked != before && !self.rest_on(parked) {
            self.parked.store(parked, Ordering::Relaxed);
        }
    }

    /// ⛔⛔ **WHAT THIS DOOR'S KEYS HOLD DOWN ON THE ARMED TRACK** — for the
    /// stage, which lays them on its keys (TASK-381's stage half): every note
    /// each key that is down struck there, sorted, each once.
    ///
    /// - ⛔ **The notes as they SOUND** ([`Self::struck`]): transposed, a
    ///   Chords key's whole chord — what the instrument on stage is playing.
    /// - ⚠ **A key let go is up, whatever the pedal holds of its sound** — a
    ///   piano's key rises under the pedal too, and the stage draws keys.
    /// - ⚠ **Only the armed track's**: a key held from before a re-arm sounds
    ///   on the track it struck ([`Self::struck_on`]), and a note struck anew
    ///   on another track since is not this key's any more.
    ///
    /// ⚠ Allocates: the command's thread asks it, never the port's callback.
    #[must_use]
    pub fn held(&self) -> Vec<u8> {
        let Some(channel) = self.armed() else {
            return Vec::new();
        };
        let mut notes = Vec::new();
        for index in 0..NOTES {
            if !self.down[index].load(Ordering::Relaxed)
                || self.struck_on[index].load(Ordering::Relaxed) != channel
            {
                continue;
            }
            let width = usize::from(self.width[index].load(Ordering::Relaxed)).min(CHORD);
            for which in 0..width {
                let note = self.struck[index][which].load(Ordering::Relaxed);
                if self.sounding[usize::from(note & 0x7F)].load(Ordering::Relaxed) == channel {
                    notes.push(note);
                }
            }
        }
        notes.sort_unstable();
        notes.dedup();
        notes
    }

    /// ⛔ **Where this door's wheels are** — for the stage, which draws them
    /// (TASK-381's other half). See [`MidiWheels`].
    #[must_use]
    pub fn wheels_now(&self) -> MidiWheels {
        MidiWheels {
            bend: f32::from_bits(self.bend.load(Ordering::Relaxed)),
            modulation: f32::from(self.modulation.load(Ordering::Relaxed)) / 127.0,
            pressure: f32::from(self.pressure.load(Ordering::Relaxed)) / 127.0,
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// What the port's callback does
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **WHAT A PORT'S MESSAGES BECOME** — the body of `midir`'s callback.
///
/// ⛔ [`Self::hear`] **runs on `midir`'s real-time thread**: no lock, no
/// allocation, no logging.
///
/// ⚠ **No test gates that** — this said `the_port_callback_allocates_nothing`
/// was the gate, and no such test exists (H2). A counting allocator in this
/// crate would be a new `unsafe` site, so the rule is kept by construction
/// instead: `midi::decode` reads a slice, [`Keys`] is atomics,
/// `Target::lane_of` scans atomics, and `LiveNotes::push_from` stores into a
/// ring allocated up front.
#[derive(Debug)]
pub struct Hearing {
    /// The port's door.
    keys: Keys,
    /// ⚠ Every channel, no clock, no sysex — `Filter::default()`.
    filter: Filter,
    /// ⛔ **How many notes have arrived, ever** — the activity dot watches it
    /// change. Wraps rather than saturating, because only a change is read.
    notes: AtomicU32,
    /// ⛔ **The last note struck, and how many** — TASK-380C, Learn's counter
    /// ([`stamp`]).
    struck: AtomicU32,
    /// ⛔⛔ **WHAT HEARS EVERY RAW MESSAGE FIRST** — TASK-481: Wavelyne Retro
    /// Record keeping the port's MIDI, and its foot-switch. ⚠ Set once, before
    /// a port opens (`MidiIn::listen_raw`), and read without a lock; what it
    /// runs is atomics only, so the port's thread still never waits.
    raw: RawSlot,
}

/// ⛔ **A listener to every raw message a port sends**, on the port's thread.
pub type RawListener = Box<dyn Fn(&[u8]) + Send + Sync>;

/// The raw listener's slot — which says, when printed, only whether it is set.
#[derive(Default)]
struct RawSlot(std::sync::OnceLock<RawListener>);

impl std::fmt::Debug for RawSlot {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(if self.0.get().is_some() {
            "RawSlot(set)"
        } else {
            "RawSlot(empty)"
        })
    }
}

impl Hearing {
    /// A port's door onto `live`, playing whatever `target` says is armed, as
    /// `playing` says.
    #[must_use]
    pub fn new(live: Arc<LiveNotes>, target: Arc<Target>, playing: Arc<Playing>) -> Self {
        Self {
            keys: Keys::new(Door::Port, live, target, playing),
            filter: Filter::default(),
            notes: AtomicU32::new(0),
            struck: AtomicU32::new(0),
            raw: RawSlot::default(),
        }
    }

    /// ⛔ **One raw message from the port.** See the module header for what is
    /// carried and what is dropped.
    pub fn hear(&self, data: &[u8]) {
        // ⛔ TASK-481: Retro Record hears it first — kept, never taken away.
        if let Some(raw) = self.raw.0.get() {
            raw(data);
        }
        // ⛔ The pitch wheel's 14 bits become semitones HERE, once, by the
        // door's own bend range (TASK-381). ⚠ `Filter` is `Copy`: no lock, no
        // allocation on `midir`'s thread.
        let filter = Filter {
            bend_range: self.keys.playing.bend_range.load(Ordering::Relaxed),
            ..self.filter
        };
        let Ok(message) = midi::decode(data, &filter) else {
            // ⚠ Clock, sysex, polyphonic aftertouch, a truncated message: ordinary
            // traffic, not a fault — `midi::Rejected` says so.
            return;
        };
        match message {
            Message::NoteOn { note, velocity, .. } => {
                self.notes.fetch_add(1, Ordering::Relaxed);
                // ⛔ TASK-380C: counted as struck, before anything shapes it.
                self.struck.store(
                    stamp(self.struck.load(Ordering::Relaxed), note),
                    Ordering::Relaxed,
                );
                self.keys.press(note, velocity);
            }
            Message::NoteOff { note, .. } => {
                self.notes.fetch_add(1, Ordering::Relaxed);
                self.keys.release(note);
            }
            Message::Control {
                controller: SUSTAIN,
                value,
            } => self.keys.pedal(value >= 64),
            // ⛔ The keyboard's own panic button.
            Message::AllNotesOff => self.silence(),
            // ⛔⛔ **The track's wheels** — TASK-381. See `Keys::express`.
            Message::PitchBend { .. }
            | Message::ChannelPressure { .. }
            | Message::Control {
                controller: MOD_WHEEL,
                ..
            } => self.keys.express(message),
            // ⛔ Dropped — every other controller. See the module header.
            Message::Control { .. } => {}
            // ⚠ A note's own timbre and pressure are the arrangement's (TASK-437T): `decode`
            // makes neither.
            Message::NoteTimbre { .. } | Message::NotePressure { .. } => {}
        }
    }

    /// ⛔⛔ **THIS PORT GOES QUIET**: what it had queued is dropped and every
    /// note it played is released, where it was played.
    ///
    /// ⚠ For a port being closed or gone, and for its own panic button. The
    /// clear is this door's only — the on-screen keyboard's queue is not this
    /// port's to throw away.
    pub fn silence(&self) {
        self.keys.live.clear_door(Door::Port);
        self.keys.all_off();
    }

    /// How many notes have arrived, ever.
    #[must_use]
    pub fn notes(&self) -> u32 {
        self.notes.load(Ordering::Relaxed)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The MIDI stack, behind a seam
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **What an open port calls with every message**, on the MIDI stack's own
/// thread. See [`Ports::open`].
pub type OnMessage = Box<dyn FnMut(&[u8]) + Send>;

/// ⛔ **The MIDI stack, as this module needs it** — listed and opened.
///
/// ⚠ **A trait so it can be tested without a keyboard.** Everything in this
/// file past the two calls below is logic — which port is chosen, what a
/// disappearance does, what is remembered — and CI has no MIDI hardware.
pub trait Ports: Send + Sync {
    /// Every input port there is now.
    fn list(&self) -> Vec<PortInfo>;

    /// Opens `id` and hands every message to `on_message`, on the stack's own
    /// thread. ⛔ **Dropping what it answers closes the port**, and once the
    /// drop returns `on_message` is not called again.
    ///
    /// # Errors
    /// The port is gone or busy, in the stack's own words.
    fn open(&self, id: &str, on_message: OnMessage) -> Result<Box<dyn Send>, String>;
}

/// ⛔ **The real one**, through `midir`.
#[derive(Debug, Default)]
pub struct Midir {
    /// ⚠ One client, kept — see `midi::Lister`.
    lister: Mutex<midi::Lister>,
    /// ⛔ **Keeps the client a failed open handed back** — see
    /// `midi::Connector`. A port another application holds is retried every
    /// second, and each try made a new `midir` client (H2 item 18).
    connector: Mutex<midi::Connector>,
}

impl Ports for Midir {
    fn list(&self) -> Vec<PortInfo> {
        self.lister
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .ports()
    }

    fn open(&self, id: &str, on_message: OnMessage) -> Result<Box<dyn Send>, String> {
        self.connector
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .connect(id, on_message)
            .map(|connection| Box::new(connection) as Box<dyn Send>)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// What the page is told
// ─────────────────────────────────────────────────────────────────────────────

/// One MIDI input, as Settings ▸ MIDI lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct MidiPort {
    /// ⚠ The name is the identity — `midir` has no other. See `midi::PortInfo`.
    pub name: String,
}

/// ⛔ **What happened to the chosen port.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum MidiLink {
    /// No port is chosen.
    #[default]
    Off,
    /// Chosen, open, and heard.
    Connected,
    /// ⛔ Chosen and not plugged in. It is opened again when it comes back.
    Disconnected,
    /// Plugged in and would not open — another application holding it, usually.
    Failed,
}

/// ⛔⛔ **SETTINGS ▸ MIDI's WHOLE ANSWER.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct MidiStatus {
    /// The port the producer chose, by name, or `None` for no MIDI input.
    pub chosen: Option<String>,
    /// What became of it.
    pub link: MidiLink,
    /// ⚠ Why it would not open, in the MIDI stack's words — only when
    /// [`MidiLink::Failed`].
    pub reason: Option<String>,
    /// ⛔ **How many notes have arrived, ever.** The activity dot lights when
    /// this changes.
    pub notes: u32,
    /// ⛔ Whether anything is armed. A keyboard with nothing armed is heard and
    /// plays nothing, and the section says so rather than looking broken.
    pub armed: bool,
    /// ⛔ The choice could not be written to disk, so it lasts until Wavelyne
    /// closes. ⚠ Said, not swallowed — see `store::write_document`.
    pub unsaved: bool,
    /// ⛔ **How the keyboard plays** — TASK-381, what the panel's controls
    /// show. ⚠ What the backend holds, never what was asked for.
    pub playing: MidiPlaying,
    /// ⛔ **The pad controller** — TASK-380C, as the backend holds it.
    pub pads: MidiPads,
}

/// ⛔⛔ **WHERE THE HARDWARE KEYBOARD'S WHEELS ARE** — TASK-381, for the stage,
/// which draws them (its half of the task). ⚠ What the door last heard, which
/// is what the armed track's instrument is playing with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct MidiWheels {
    /// The pitch wheel, in semitones — already scaled by the bend range.
    pub bend: f32,
    /// The mod wheel, `0.0 ..= 1.0`.
    pub modulation: f32,
    /// Channel pressure, `0.0 ..= 1.0`.
    pub pressure: f32,
}

// ─────────────────────────────────────────────────────────────────────────────
// The choice, on disk
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **What the producer chose in Settings ▸ MIDI.**
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MidiSettings {
    /// The input port by NAME, or `None` for none.
    pub input: Option<String>,
    /// ⛔ How the keyboard plays — TASK-381. ⚠ `serde(default)`, so a
    /// `midi.json` written before it reads as the defaults.
    pub playing: MidiPlaying,
    /// ⛔ The pad controller — TASK-380C. ⚠ The same `serde(default)`.
    pub pads: MidiPads,
}

impl MidiSettings {
    /// ⚠ A blank name is no port — it is what a "None" option carries — and
    /// every setting inside its range.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        Self {
            input: chosen(self.input.clone()),
            playing: self.playing.sanitised(),
            pads: self.pads.sanitised(),
        }
    }
}

/// A name, or `None` when it is blank.
fn chosen(name: Option<String>) -> Option<String> {
    name.filter(|name| !name.trim().is_empty())
}

/// ⛔ **What is on disk**, or nothing chosen.
///
/// ⚠ A document that is not JSON at all is discarded, not repaired: a producer
/// whose settings file broke must still get an application that opens.
#[must_use]
pub fn read() -> MidiSettings {
    store::read_document(SETTINGS_FILE)
        .map(|text| parse(&text))
        .unwrap_or_default()
}

/// ⛔⛔ **`midi.json`'s text, read FIELD BY FIELD** — R4-7, M3's closeout
/// (2026-10-31).
///
/// ▶ One value this build does not know — a velocity curve a newer Wavelyne
/// added, a hand edit's typo — failed the whole document, and the chosen
/// keyboard went with it. Each field is now kept if this build reads it and is
/// its default if not, so one bad value costs that value alone; then every
/// number is put inside its range ([`MidiSettings::sanitised`]), as before.
#[must_use]
pub fn parse(text: &str) -> MidiSettings {
    let Ok(given) = serde_json::from_str::<serde_json::Value>(text) else {
        return MidiSettings::default();
    };
    store::lenient::<MidiSettings>(&given).sanitised()
}

/// ⛔ **Write the choice back.**
///
/// # Errors
/// Whatever the store reports.
pub fn write(settings: &MidiSettings) -> io::Result<()> {
    let text = serde_json::to_string_pretty(&settings.sanitised())
        .map_err(|error| io::Error::other(error.to_string()))?;
    store::write_document(SETTINGS_FILE, &text)
}

// ─────────────────────────────────────────────────────────────────────────────
// The chosen port, kept open
// ─────────────────────────────────────────────────────────────────────────────

/// How a choice is remembered — the port and how the keyboard plays, whole.
/// ⚠ Injected so a test does not write this machine's settings; the product's
/// is [`write`].
pub type Remember = Box<dyn Fn(&MidiSettings) -> io::Result<()> + Send + Sync>;

/// ⛔ **The chosen port and what became of it.**
#[derive(Default)]
struct Link {
    /// What the producer chose.
    chosen: Option<String>,
    /// ⛔ The open port. Dropping it closes it.
    open: Option<Box<dyn Send>>,
    /// What became of it.
    state: MidiLink,
    /// Why it would not open.
    reason: Option<String>,
    /// Whether the choice failed to reach the disk.
    unsaved: bool,
}

/// ⛔⛔ **THE MIDI INPUT — one chosen port, opened, watched and remembered.**
pub struct MidiIn {
    /// The MIDI stack.
    ports: Box<dyn Ports>,
    /// ⛔ What every open port's callback does.
    hearing: Arc<Hearing>,
    /// ⛔ **Held for the whole of a choice or a hot-plug pass** — listing,
    /// opening, closing — so two of them never interleave and a port is always
    /// closed before another is opened.
    turn: Mutex<()>,
    /// ⛔ How the keyboard plays — both doors read it.
    playing: Arc<Playing>,
    /// The choice, and what became of it. ⚠ Never taken by the port's
    /// callback, so closing a port cannot deadlock with a message arriving.
    ///
    /// ⛔⛔ **Held only to read or write these fields — never while the MIDI
    /// stack is listing, opening or closing** (H2 item 18). The hot-plug
    /// watcher used to hold it across `list` and `open`, and Settings ▸ MIDI
    /// reads the status through it five times a second: a slow driver froze
    /// every one of those reads behind it.
    link: Mutex<Link>,
    /// Writes the choice down.
    remember: Remember,
}

impl std::fmt::Debug for MidiIn {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MidiIn")
            .field("status", &self.status())
            .finish_non_exhaustive()
    }
}

impl MidiIn {
    /// ⛔ A MIDI input over `ports`, playing into `live` wherever `target`
    /// points. Nothing is chosen yet.
    #[must_use]
    pub fn new(
        ports: Box<dyn Ports>,
        live: Arc<LiveNotes>,
        target: Arc<Target>,
        remember: Remember,
    ) -> Self {
        let playing = Arc::new(Playing::default());
        Self {
            ports,
            hearing: Arc::new(Hearing::new(live, target, Arc::clone(&playing))),
            playing,
            turn: Mutex::new(()),
            link: Mutex::new(Link::default()),
            remember,
        }
    }

    /// ⛔ **The product's**: `midir`, and `midi.json`.
    #[must_use]
    pub fn on_this_machine(live: Arc<LiveNotes>, target: Arc<Target>) -> Self {
        Self::new(
            Box::new(Midir::default()),
            live,
            target,
            Box::new(|settings: &MidiSettings| write(settings)),
        )
    }

    /// ⛔ **The whole document as it should be on disk** — the port, and how
    /// the keyboard plays.
    fn settings_with(&self, input: Option<String>) -> MidiSettings {
        MidiSettings {
            input,
            playing: self.playing.get(),
            pads: self.playing.pads(),
        }
    }

    /// ⛔ **Every raw message every port sends, heard first by `listener`** —
    /// Wavelyne Retro Record's MIDI and its foot-switch (TASK-481). Once;
    /// `false` when a listener was already set. ⚠ It runs on the port's own
    /// thread: atomics only, never a lock or an allocation.
    pub fn listen_raw(&self, listener: impl Fn(&[u8]) + Send + Sync + 'static) -> bool {
        self.hearing.raw.0.set(Box::new(listener)).is_ok()
    }

    /// ⛔ **The on-screen keyboard's door**, onto the SAME queue and the SAME
    /// armed channel as this input's port — so the two doors cannot disagree
    /// about which track a producer is playing. What `main.rs` plays
    /// `note_play`, `note_release` and `note_all_off` through.
    #[must_use]
    pub fn screen(&self) -> Keys {
        Keys::new(
            Door::Screen,
            Arc::clone(&self.hearing.keys.live),
            Arc::clone(&self.hearing.keys.target),
            Arc::clone(&self.playing),
        )
    }

    /// The choice, whatever a panicking holder left behind. ⚠ A poisoned lock
    /// here would otherwise mean a keyboard that can never be chosen again.
    fn link(&self) -> MutexGuard<'_, Link> {
        self.link.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// ⛔ **Every MIDI input there is now.** Off the UI thread: it asks the
    /// MIDI stack.
    #[must_use]
    pub fn inputs(&self) -> Vec<MidiPort> {
        self.ports
            .list()
            .into_iter()
            .map(|port| MidiPort { name: port.name })
            .collect()
    }

    /// ⛔ **Whose turn it is to change the port** — held for the whole of a
    /// choice or a hot-plug pass. ⚠ The status never takes it.
    fn turn(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// ⛔⛔ **THE PRODUCER CHOSE A PORT, OR NONE.**
    ///
    /// ⛔ **The old one is closed FIRST**, and quietened: two open ports
    /// playing one track is a doubled note on every key of a keyboard that
    /// shows up twice, and a port closed with a key down is a stuck note.
    /// Choosing the same port again reopens it, which is what a producer whose
    /// keyboard went quiet will try.
    pub fn select(&self, choice: Option<String>) -> MidiStatus {
        let _turn = self.turn();
        self.close();
        let chosen = chosen(choice);
        // ⚠ Written to disk with the choice's lock NOT held — see `link`.
        let unsaved = (self.remember)(&self.settings_with(chosen.clone())).is_err();
        {
            let mut link = self.link();
            link.chosen = chosen;
            link.unsaved = unsaved;
        }
        self.reach();
        self.status()
    }

    /// ⛔ **The choice read from disk at startup.** Not opened here — the
    /// watcher's first pass opens it, off the thread that is building the
    /// window — and not written back, because it came from there.
    pub fn restore(&self, choice: Option<String>) {
        let _turn = self.turn();
        let mut link = self.link();
        link.chosen = chosen(choice);
        link.state = if link.chosen.is_some() {
            MidiLink::Disconnected
        } else {
            MidiLink::Off
        };
    }

    /// ⛔⛔ **HOW THE KEYBOARD PLAYS, CHANGED** — Settings ▸ MIDI's transpose,
    /// bend range, velocity curve and Chords (TASK-381). Applied at once, for
    /// the next key, and remembered with the port.
    ///
    /// ⚠ Under [`Self::turn`], so a choice of port being written at the same
    /// moment cannot write the old settings back over these.
    pub fn play_as(&self, playing: MidiPlaying) -> MidiStatus {
        let _turn = self.turn();
        self.playing.set(playing);
        self.remembered()
    }

    /// ⛔ **The whole document written down as it now is**, for a change of
    /// how the keyboard plays — the chosen port kept — and the status that
    /// says whether it reached the disk. ⚠ The caller holds [`Self::turn`].
    fn remembered(&self) -> MidiStatus {
        let input = self.link().chosen.clone();
        let unsaved = (self.remember)(&self.settings_with(input)).is_err();
        self.link().unsaved = unsaved;
        self.status()
    }

    /// ⛔ **How the keyboard played last time**, read from disk at startup —
    /// applied, not written back.
    pub fn restore_playing(&self, playing: MidiPlaying) {
        self.playing.set(playing);
    }

    /// ⛔⛔ **THE PAD CONTROLLER, CHANGED** — TASK-380C: the learned map, the
    /// layout and the fingers. Applied at once and remembered with the port,
    /// as [`Self::play_as`] is.
    pub fn set_pads(&self, pads: MidiPads) -> MidiStatus {
        let _turn = self.turn();
        self.playing.set_pads(pads);
        self.remembered()
    }

    /// ⛔ **The pad controller as it was last time**, read from disk at
    /// startup — applied, not written back.
    pub fn restore_pads(&self, pads: MidiPads) {
        self.playing.set_pads(pads);
    }

    /// ⛔⛔ **THE PAD CONTROLLER'S SETTINGS, FOR THE STAGE** — TASK-380C: the
    /// learned map, the layout and the fingers the stage's pads (TASK-376)
    /// draw and plan by. ⚠ Atomics read: never waits on a port being opened.
    #[must_use]
    pub fn pads(&self) -> MidiPads {
        self.playing.pads()
    }

    /// ⛔ **Whether the armed track plays a drum machine** ([`plays_pads`]) —
    /// followed after every rebuild, beside [`aim`].
    pub fn follow_pads(&self, on: bool) {
        self.playing.follow_pads(on);
    }

    /// ⛔ **What a controller last struck** — Learn's counter, TASK-380C.
    #[must_use]
    pub fn last_struck(&self) -> MidiStruck {
        let last = self.hearing.struck.load(Ordering::Relaxed);
        MidiStruck {
            count: last >> 8,
            note: u8::try_from(last & 0xFF).unwrap_or(0),
        }
    }

    /// ⛔ **The project's scale, for Chords** — followed after every rebuild,
    /// beside [`aim`], so a key changed in the project is the key a chord is
    /// built in on the next strike.
    pub fn follow_scale(&self, scale: Scale) {
        self.playing.follow(scale);
    }

    /// ⛔ **Where the hardware keyboard's wheels are** — for the stage.
    #[must_use]
    pub fn wheels(&self) -> MidiWheels {
        self.hearing.keys.wheels_now()
    }

    /// ⛔ **What the hardware keyboard holds down on the armed track** — for
    /// the stage. See [`Keys::held`].
    #[must_use]
    pub fn held(&self) -> Vec<u8> {
        self.hearing.keys.held()
    }

    /// ⛔ **One hot-plug pass**: is the chosen port still there, or back?
    pub fn tick(&self) {
        let _turn = self.turn();
        let chosen = self.link().chosen.is_some();
        if chosen {
            self.reach();
        }
    }

    /// What Settings ▸ MIDI shows. ⚠ Never waits on the MIDI stack — see
    /// `link`.
    #[must_use]
    pub fn status(&self) -> MidiStatus {
        self.status_of(&self.link())
    }

    fn status_of(&self, link: &Link) -> MidiStatus {
        MidiStatus {
            chosen: link.chosen.clone(),
            link: link.state,
            reason: link.reason.clone(),
            notes: self.hearing.notes(),
            armed: self.hearing.keys.target.armed().is_some(),
            unsaved: link.unsaved,
            playing: self.playing.get(),
            pads: self.playing.pads(),
        }
    }

    /// Says what became of the port, and why.
    fn settle(&self, state: MidiLink, reason: Option<String>) {
        let mut link = self.link();
        link.state = state;
        link.reason = reason;
    }

    /// ⛔ **Closes the open port, then releases everything it played.** In
    /// that order: once the port is closed its callback cannot run, so the
    /// release is the last thing that door ever sends. ⚠ The port is taken
    /// out under the lock and closed OUTSIDE it: closing is a driver call.
    fn close(&self) {
        let open = self.link().open.take();
        if let Some(open) = open {
            drop(open);
            self.hearing.silence();
        }
    }

    /// ⛔ **Makes the port match the choice**: opened if it is there and not
    /// open, closed if it has gone. ⚠ The caller holds [`Self::turn`]; the
    /// choice's own lock is taken only to read and write it, never across a
    /// call into the MIDI stack (H2 item 18).
    fn reach(&self) {
        let (wanted, open) = {
            let link = self.link();
            (link.chosen.clone(), link.open.is_some())
        };
        let Some(wanted) = wanted else {
            self.close();
            self.settle(MidiLink::Off, None);
            return;
        };
        let listed = self.ports.list();
        // ⚠ The exact name first, then the same device at a new address.
        let found = listed.iter().find(|port| port.id == wanted).or_else(|| {
            listed
                .iter()
                .find(|port| midi::same_port(&wanted, &port.id))
        });
        let Some(port) = found else {
            // ⛔ **Gone.** Closed and quietened, and opened again when it is
            // back.
            self.close();
            self.settle(MidiLink::Disconnected, None);
            return;
        };
        if open {
            return;
        }
        let hearing = Arc::clone(&self.hearing);
        let opened = self
            .ports
            .open(&port.id, Box::new(move |data: &[u8]| hearing.hear(data)));
        match opened {
            Ok(open) => {
                {
                    let mut link = self.link();
                    link.open = Some(open);
                    link.state = MidiLink::Connected;
                    link.reason = None;
                }
                // ⚠ **Back at a new address** (Linux): the new name is the one
                // to remember, or the next launch looks for the old one.
                if port.id != wanted {
                    let unsaved =
                        (self.remember)(&self.settings_with(Some(port.id.clone()))).is_err();
                    let mut link = self.link();
                    link.chosen = Some(port.id.clone());
                    link.unsaved = unsaved;
                }
            }
            Err(reason) => self.settle(MidiLink::Failed, Some(reason)),
        }
    }

    /// ⛔⛔ **WATCHES FOR THE CHOSEN PORT, ONCE A SECOND, OFF THE UI THREAD.**
    ///
    /// ⚠ The first pass runs straight away, so a port restored from disk is
    /// open before the splash has finished. ⚠ It holds only a weak reference:
    /// when the input is dropped, the thread ends.
    ///
    /// # Errors
    /// The thread could not be started.
    pub fn watch(this: &Arc<Self>) -> io::Result<()> {
        let weak = Arc::downgrade(this);
        std::thread::Builder::new()
            .name("wavelyne-midi-watch".to_owned())
            .spawn(move || {
                while let Some(input) = weak.upgrade() {
                    input.tick();
                    drop(input);
                    std::thread::sleep(WATCH_EVERY);
                }
            })
            .map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use wavelyne_audio::capture::NoteCapture;
    use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
    use wavelyne_audio::meter::Meters;
    use wavelyne_audio::mixer::{ChannelKind, Mixer, NoVoices, StockSlot};

    // ── A MIDI stack with no hardware ───────────────────────────────────────

    /// The callback an open fake port calls.
    type Wire = OnMessage;

    /// ⛔ **A pretend MIDI stack.** Ports can be plugged and unplugged, and an
    /// open port's messages are delivered through the very callback `midir`
    /// would call.
    #[derive(Default)]
    struct Bench {
        /// What is plugged in.
        listed: Mutex<Vec<String>>,
        /// ⚠ The open port's callback, by the name it was opened with.
        wire: Mutex<Option<(String, Wire)>>,
        /// Every open and close, in order.
        log: Mutex<Vec<String>>,
        /// Why an open should fail, if it should.
        refuse: Mutex<Option<String>>,
    }

    impl Bench {
        fn plug(&self, name: &str) {
            self.listed
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(name.to_owned());
        }

        fn unplug(&self, name: &str) {
            self.listed
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .retain(|listed| listed != name);
        }

        /// ⛔ A message on the wire, delivered as `midir` would deliver it.
        fn play(&self, data: &[u8]) {
            if let Some((_, wire)) = self
                .wire
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_mut()
            {
                wire(data);
            }
        }

        fn log(&self) -> Vec<String> {
            self.log
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        }
    }

    /// The pretend stack as [`Ports`].
    struct Fake(Arc<Bench>);

    /// An open fake port. ⛔ Dropping it closes it, as `midir`'s does.
    struct Plug(Arc<Bench>, String);

    impl Drop for Plug {
        fn drop(&mut self) {
            *self.0.wire.lock().unwrap_or_else(PoisonError::into_inner) = None;
            self.0
                .log
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(format!("close {}", self.1));
        }
    }

    impl Ports for Fake {
        fn list(&self) -> Vec<PortInfo> {
            self.0
                .listed
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .map(|name| PortInfo {
                    id: name.clone(),
                    name: name.clone(),
                })
                .collect()
        }

        fn open(&self, id: &str, on_message: Wire) -> Result<Box<dyn Send>, String> {
            if let Some(reason) = self
                .0
                .refuse
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
            {
                return Err(reason);
            }
            if !self
                .0
                .listed
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .any(|name| name == id)
            {
                return Err(format!("no MIDI input named {id}"));
            }
            *self.0.wire.lock().unwrap_or_else(PoisonError::into_inner) =
                Some((id.to_owned(), on_message));
            self.0
                .log
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(format!("open {id}"));
            Ok(Box::new(Plug(Arc::clone(&self.0), id.to_owned())))
        }
    }

    /// A MIDI input on a pretend stack, with four lanes and lane 2 armed.
    struct Rig {
        bench: Arc<Bench>,
        live: Arc<LiveNotes>,
        target: Arc<Target>,
        midi: MidiIn,
        remembered: Arc<Mutex<Vec<Option<String>>>>,
        /// The channel at each lane.
        at: Vec<ChannelId>,
    }

    impl Rig {
        /// The channel whose instrument drains `lane`.
        fn at(&self, lane: usize) -> ChannelId {
            self.at[lane]
        }
    }

    /// ⛔ **A rack whose ids and positions DISAGREE**, and the target
    /// following it as `sync_arm` makes it: the master, then five tracks with
    /// a note stream each, the first two removed. So lanes 1–3 hold channels
    /// 3–5, and a test that names a lane by the channel's id — which is what
    /// the product did (H2 item 1) — finds nothing there.
    fn layout(live: &LiveNotes) -> (Arc<Target>, Vec<ChannelId>) {
        let mut mixer = Mixer::new();
        let ids: Vec<ChannelId> = (0..5_u32)
            .map(|index| {
                let id = mixer.add(ChannelKind::Track, format!("T{index}"));
                if let Some(strip) = mixer.get_mut(id) {
                    strip.notes = Some(index);
                }
                id
            })
            .collect();
        assert!(mixer.remove(ids[0]) && mixer.remove(ids[1]));
        let target = Arc::new(Target::for_notes(live));
        target.follow(&mixer);
        let at: Vec<ChannelId> = mixer.channels().iter().map(|channel| channel.id).collect();
        for (lane, id) in at.iter().enumerate().skip(1) {
            assert_ne!(
                usize::try_from(id.0).ok(),
                Some(lane),
                "an id and its position agree, so the rig proves nothing"
            );
        }
        (target, at)
    }

    fn rig() -> Rig {
        let bench = Arc::new(Bench::default());
        let live = Arc::new(LiveNotes::new(4));
        let (target, at) = layout(&live);
        target.arm(Some(at[2]));
        let remembered = Arc::new(Mutex::new(Vec::new()));
        let writes = Arc::clone(&remembered);
        let midi = MidiIn::new(
            Box::new(Fake(Arc::clone(&bench))),
            Arc::clone(&live),
            Arc::clone(&target),
            Box::new(move |settings: &MidiSettings| {
                writes
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(settings.input.clone());
                Ok(())
            }),
        );
        Rig {
            bench,
            live,
            target,
            midi,
            remembered,
            at,
        }
    }

    /// Everything waiting on one channel.
    fn drained(live: &LiveNotes, channel: usize) -> Vec<Message> {
        let mut out = [Message::AllNotesOff; 64];
        let taken = live.drain(channel, &mut out);
        out[..taken].to_vec()
    }

    const fn on(note: u8, velocity: u8) -> Message {
        Message::note_on(note, velocity)
    }

    const fn off(note: u8) -> Message {
        Message::NoteOff { note, velocity: 0 }
    }

    /// The pedal lifted, as the door passes it on.
    const fn lift() -> Message {
        Message::Control {
            controller: 64,
            value: 0,
        }
    }

    // ── Routing ─────────────────────────────────────────────────────────────

    /// ⛔⛔ **A KEY ON THE HARDWARE KEYBOARD REACHES THE ARMED TRACK.**
    #[test]
    fn a_key_on_the_hardware_keyboard_reaches_the_armed_track() {
        let rig = rig();
        rig.bench.plug("Keys");
        let status = rig.midi.select(Some("Keys".to_owned()));
        assert_eq!(status.link, MidiLink::Connected, "{status:?}");

        rig.bench.play(&[0x90, 60, 100]);
        rig.bench.play(&[0x80, 60, 0]);
        assert_eq!(
            drained(&rig.live, 2),
            vec![on(60, 100), off(60)],
            "⛔ the keyboard's notes did not reach the armed track"
        );
        for other in [0, 1, 3] {
            assert!(
                drained(&rig.live, other).is_empty(),
                "channel {other} heard it"
            );
        }
    }

    /// ⛔⛔ **ONE PATH: the hardware keyboard and the on-screen one put the SAME
    /// notes on the SAME track.**
    #[test]
    fn the_hardware_keyboard_and_the_screen_keyboard_are_one_path() {
        let rig = rig();
        rig.bench.plug("Keys");
        rig.midi.select(Some("Keys".to_owned()));
        let screen = rig.midi.screen();

        assert!(screen.press(64, 90));
        assert!(screen.release(64));
        let from_screen = drained(&rig.live, 2);

        rig.bench.play(&[0x90, 64, 90]);
        rig.bench.play(&[0x80, 64, 0]);
        let from_port = drained(&rig.live, 2);

        assert_eq!(from_port, from_screen, "two doors, two behaviours");
        assert_eq!(from_port, vec![on(64, 90), off(64)]);
    }

    /// ⛔ **A note-on at velocity zero is a release** — how most keyboards ever
    /// made let a key go.
    #[test]
    fn a_note_on_at_velocity_zero_lets_the_key_go() {
        let rig = rig();
        rig.bench.plug("Keys");
        rig.midi.select(Some("Keys".to_owned()));
        rig.bench.play(&[0x90, 60, 100]);
        rig.bench.play(&[0x90, 60, 0]);
        assert_eq!(drained(&rig.live, 2), vec![on(60, 100), off(60)]);
    }

    /// ⛔⛔ **A NOTE IS RELEASED ON THE TRACK IT WAS PLAYED ON**, even when
    /// another track was armed while it was held — for both doors.
    #[test]
    fn a_note_held_across_a_rearm_is_released_where_it_was_played() {
        let rig = rig();
        rig.bench.plug("Keys");
        rig.midi.select(Some("Keys".to_owned()));
        let screen = rig.midi.screen();

        rig.bench.play(&[0x90, 60, 100]);
        screen.press(62, 100);
        rig.target.arm(Some(rig.at(3)));
        rig.bench.play(&[0x80, 60, 0]);
        screen.release(62);

        assert_eq!(
            drained(&rig.live, 2),
            vec![on(62, 100), off(62), on(60, 100), off(60)],
            "⛔ a release went to the newly armed track and left the old note sounding"
        );
        assert!(drained(&rig.live, 3).is_empty());
    }

    /// ⛔ **Nothing armed: heard, counted, and played nowhere.**
    #[test]
    fn with_nothing_armed_a_key_is_heard_and_goes_nowhere() {
        let rig = rig();
        rig.target.arm(None);
        rig.bench.plug("Keys");
        rig.midi.select(Some("Keys".to_owned()));
        rig.bench.play(&[0x90, 60, 100]);
        for channel in 0..4 {
            assert!(drained(&rig.live, channel).is_empty());
        }
        let status = rig.midi.status();
        assert!(!status.armed, "the section would not say nothing is armed");
        assert_eq!(status.notes, 1, "the activity dot would stay dark");
    }

    /// ⛔ **The activity dot counts notes.**
    #[test]
    fn every_note_that_arrives_is_counted_for_the_activity_dot() {
        let rig = rig();
        rig.bench.plug("Keys");
        rig.midi.select(Some("Keys".to_owned()));
        assert_eq!(rig.midi.status().notes, 0);
        rig.bench.play(&[0x90, 60, 100]);
        rig.bench.play(&[0x80, 60, 0]);
        rig.bench.play(&[0x9F, 72, 1]);
        assert_eq!(rig.midi.status().notes, 3);
    }

    /// ⛔ **What the live path cannot carry is dropped, not misread.** Any
    /// controller but the pedal and the mod wheel, polyphonic aftertouch,
    /// program change and clock put nothing in the queue and do not light the
    /// dot. ⚠ The pitch wheel, the mod wheel and channel pressure ARE carried
    /// now — TASK-381, `the_wheels_reach_the_armed_track_in_order`.
    #[test]
    fn what_the_live_path_cannot_carry_is_dropped_rather_than_misread() {
        let rig = rig();
        rig.bench.plug("Keys");
        rig.midi.select(Some("Keys".to_owned()));
        for message in [
            &[0xB0_u8, 74, 127][..],
            &[0xA0, 60, 90],
            &[0xC0, 5],
            &[0xF8],
            &[0xF0, 0x7E, 0xF7],
            &[0x90, 60],
        ] {
            rig.bench.play(message);
        }
        assert!(drained(&rig.live, 2).is_empty());
        assert_eq!(rig.midi.status().notes, 0);
    }

    // ── The wheels and the door's settings — TASK-381 ──────────────────────

    const fn bent(semitones: f32, range: u8) -> Message {
        Message::PitchBend { semitones, range }
    }

    const fn wheel(value: u8) -> Message {
        Message::Control {
            controller: MOD_WHEEL,
            value,
        }
    }

    const fn pressed(value: u8) -> Message {
        Message::ChannelPressure { value }
    }

    /// The three wheels at rest, as the door puts a track back.
    const fn at_rest(range: u8) -> [Message; 3] {
        [bent(0.0, range), wheel(0), pressed(0)]
    }

    /// A rig whose keyboard is chosen and plugged in.
    fn playing() -> Rig {
        let rig = rig();
        rig.bench.plug("Keys");
        rig.midi.select(Some("Keys".to_owned()));
        rig
    }

    /// The hardware door set to play as `settings`.
    fn played_as(rig: &Rig, settings: MidiPlaying) {
        let status = rig.midi.play_as(settings);
        assert_eq!(status.playing, settings.sanitised());
    }

    /// ⛔⛔ **THE PITCH WHEEL, THE MOD WHEEL AND CHANNEL PRESSURE REACH THE
    /// ARMED TRACK, IN ORDER WITH THE NOTES** — the door's half of TASK-381.
    /// ⚠ And they do not light the activity dot, which counts notes.
    #[test]
    fn the_wheels_reach_the_armed_track_in_order() {
        let rig = playing();
        rig.bench.play(&[0xE0, 0x7F, 0x7F]);
        rig.bench.play(&[0x90, 60, 100]);
        rig.bench.play(&[0xB0, 1, 127]);
        rig.bench.play(&[0xD0, 64]);
        rig.bench.play(&[0xE0, 0x00, 0x40]);
        let full_up = 8_191.0 / 8_192.0 * 2.0;
        assert_eq!(
            drained(&rig.live, 2),
            vec![
                bent(full_up, 2),
                on(60, 100),
                wheel(127),
                pressed(64),
                bent(0.0, 2)
            ],
            "⛔ the wheels did not reach the armed track as they were played"
        );
        assert_eq!(rig.midi.status().notes, 1, "a wheel lit the activity dot");
        assert_eq!(
            rig.midi.wheels(),
            MidiWheels {
                bend: 0.0,
                modulation: 1.0,
                pressure: 64.0 / 127.0,
            },
            "the stage would draw the wheels somewhere they are not"
        );
    }

    /// ⛔⛔ **THE BEND RANGE IS THE DOOR'S, APPLIED ONCE** — full up at ±12 is
    /// twelve semitones on the queue, and the range travels with it for a
    /// plugin.
    #[test]
    fn the_bend_range_scales_the_wheel_once_at_the_door() {
        let rig = playing();
        played_as(
            &rig,
            MidiPlaying {
                bend_range: 12,
                ..MidiPlaying::default()
            },
        );
        rig.bench.play(&[0xE0, 0x00, 0x00]);
        assert_eq!(drained(&rig.live, 2), vec![bent(-12.0, 12)]);
    }

    /// ⛔⛔ **A TRACK ARMED WITH THE WHEEL HELD IS BROUGHT TO IT, AND THE ONE
    /// LEFT BEHIND IS PUT BACK AT REST.** ▶ Otherwise the first track stays
    /// bent for ever — its instrument holds the wheel per track — and a note
    /// struck on the new one starts in tune under a held wheel.
    #[test]
    fn rearming_with_the_wheel_held_moves_the_wheels_and_rests_the_old_track() {
        let rig = playing();
        rig.bench.play(&[0xE0, 0x00, 0x00]);
        rig.bench.play(&[0xB0, 1, 90]);
        drained(&rig.live, 2);
        rig.target.arm(Some(rig.at(3)));
        rig.bench.play(&[0x90, 62, 100]);
        assert_eq!(
            drained(&rig.live, 2),
            at_rest(2).to_vec(),
            "⛔ the track left behind was left bent"
        );
        assert_eq!(
            drained(&rig.live, 3),
            vec![bent(-2.0, 2), wheel(90), on(62, 100)],
            "⛔ a note struck on the newly armed track did not start where the wheel is"
        );
    }

    /// The notes put on `channel`'s queue as note-ons, sorted — what it sounds.
    fn struck(live: &LiveNotes, channel: usize) -> Vec<u8> {
        let mut notes: Vec<u8> = drained(live, channel)
            .into_iter()
            .filter_map(|message| match message {
                Message::NoteOn { note, .. } => Some(note),
                _ => None,
            })
            .collect();
        notes.sort_unstable();
        notes
    }

    /// ⛔⛔ **THE STAGE IS TOLD WHAT THE KEYS HOLD DOWN ON THE ARMED TRACK** —
    /// TASK-381's stage half (TASK-373). ⚠ The notes as they SOUND — moved by
    /// the transpose — for the instrument on stage is playing those; a key is
    /// up when it is let go, whatever the pedal holds of its sound (a piano's
    /// key rises under the pedal too); and a key held from before a re-arm
    /// sounds on the track it struck, which is not the armed one.
    #[test]
    fn the_stage_is_told_the_notes_the_keys_hold_on_the_armed_track() {
        let rig = playing();
        played_as(
            &rig,
            MidiPlaying {
                transpose: 12,
                ..MidiPlaying::default()
            },
        );
        assert_eq!(rig.midi.held(), Vec::<u8>::new(), "nothing is down");
        rig.bench.play(&[0x90, 60, 100]);
        rig.bench.play(&[0x90, 64, 100]);
        assert_eq!(rig.midi.held(), vec![72, 76], "⛔ not the notes it sounds");
        rig.bench.play(&[0xB0, 64, 127]);
        rig.bench.play(&[0x80, 60, 0]);
        assert_eq!(rig.midi.held(), vec![76], "⛔ a key let go under the pedal");
        rig.target.arm(Some(rig.at(3)));
        assert_eq!(
            rig.midi.held(),
            Vec::<u8>::new(),
            "⛔ a key held from before the re-arm sounds on another track"
        );
        rig.bench.play(&[0x90, 67, 100]);
        assert_eq!(rig.midi.held(), vec![79]);
        rig.target.arm(None);
        assert_eq!(rig.midi.held(), Vec::<u8>::new(), "nothing is armed");
    }

    /// ⛔ **A Chords key holds its whole chord, and each door its own keys** —
    /// the screen's door (the mouse on the stage's keys, the roll's board and
    /// its typing bed) is asked as the port's is.
    #[test]
    fn a_chords_key_holds_its_whole_chord_and_each_door_its_own_keys() {
        let rig = playing();
        played_as(
            &rig,
            MidiPlaying {
                chords: true,
                chord_size: 4,
                ..MidiPlaying::default()
            },
        );
        let screen = rig.midi.screen();
        assert!(screen.press(60, 100));
        let chord = struck(&rig.live, 2);
        assert_eq!(chord.len(), 4, "a seventh: {chord:?}");
        assert_eq!(screen.held(), chord, "⛔ not the chord the key plays");
        assert_eq!(
            rig.midi.held(),
            Vec::<u8>::new(),
            "the port's door holds nothing"
        );
        assert!(screen.release(60));
        assert_eq!(screen.held(), Vec::<u8>::new());
    }

    /// ⛔⛔ **UNPLUGGED WITH THE WHEEL HELD: THE TRACK IS PUT BACK AT REST.** A
    /// keyboard that is gone sends no centred wheel.
    #[test]
    fn a_keyboard_unplugged_with_its_wheel_held_does_not_leave_the_track_bent() {
        let rig = playing();
        rig.bench.play(&[0xE0, 0x7F, 0x7F]);
        rig.bench.play(&[0xD0, 100]);
        drained(&rig.live, 2);
        rig.bench.unplug("Keys");
        rig.midi.tick();
        assert_eq!(drained(&rig.live, 2), at_rest(2).to_vec());
        assert_eq!(rig.midi.wheels(), MidiWheels::default());
    }

    /// ⛔⛔ **R3-3 — A WHEEL RETURNED WITH NOTHING ARMED STILL RESTS THE TRACK
    /// THAT HEARD IT.** ▶ `express` kept the rest and told nobody, so every
    /// later panic, unplug and all-off found the wheels "at rest" and sent
    /// nothing: the instrument kept the modulation for ever.
    #[test]
    fn a_wheel_returned_with_nothing_armed_still_rests_the_track_that_heard_it() {
        let rig = playing();
        rig.bench.play(&[0xB0, 1, 90]);
        assert_eq!(drained(&rig.live, 2), vec![wheel(90)]);
        rig.target.arm(None);
        rig.bench.play(&[0xB0, 1, 0]);
        rig.midi.hearing.silence();
        assert_eq!(
            drained(&rig.live, 2),
            at_rest(2).to_vec(),
            "⛔ the track that heard the wheel was left modulated"
        );
    }

    /// ⛔ **R3-3 — RE-ARMED AFTER THE WHEEL MOVED, A TRACK STARTS WHERE THE
    /// WHEEL IS NOW**, not where it was when the track was disarmed.
    #[test]
    fn a_track_rearmed_after_the_wheel_moved_starts_where_it_is_now() {
        let rig = playing();
        rig.bench.play(&[0xB0, 1, 90]);
        drained(&rig.live, 2);
        let armed = rig.at(2);
        rig.target.arm(None);
        rig.bench.play(&[0xB0, 1, 40]);
        drained(&rig.live, 2);
        rig.target.arm(Some(armed));
        rig.bench.play(&[0x90, 60, 100]);
        assert_eq!(
            drained(&rig.live, 2),
            vec![wheel(40), on(60, 100)],
            "⛔ a note on the re-armed track did not start where the wheel is"
        );
    }

    /// ⛔ **R3-3 — A REST LOST TO A FULL QUEUE IS SENT AGAIN BY THE NEXT
    /// ALL-OFF.** ▶ The stored wheels read "at rest", so the all-off trusted
    /// them and the instrument kept the wheel the queue had no room to undo.
    #[test]
    fn a_rest_lost_to_a_full_queue_is_sent_again_by_the_next_all_off() {
        let rig = playing();
        rig.bench.play(&[0xB0, 1, 90]);
        drained(&rig.live, 2);
        while rig.live.push_from(Door::Port, 2, on(60, 100)) {}
        rig.bench.play(&[0xB0, 1, 0]);
        // ⚠ The audio thread catches up, as it does every block: the rest the
        // full queue refused is not in what it drains.
        while !drained(&rig.live, 2).is_empty() {}
        rig.midi.hearing.silence();
        assert_eq!(
            drained(&rig.live, 2),
            at_rest(2).to_vec(),
            "⛔ the rest the full queue dropped was never sent again"
        );
    }

    /// ⛔⛔ **R4-8 — CHORDS DOES NOT APPLY WHILE THE PADS DO** (decided
    /// 2026-10-31). ▶ With a drum machine armed, one pad hit stacked thirds in
    /// the scale — three to five kit pieces for one pad; a chord of kit pieces
    /// is never what a pad means. ⚠ Either door: the screen's keys on a drum
    /// machine are kit pieces too.
    #[test]
    fn chords_do_not_stack_on_a_drum_machines_pads() {
        let rig = playing();
        played_as(
            &rig,
            MidiPlaying {
                chords: true,
                chord_size: 4,
                ..MidiPlaying::default()
            },
        );
        rig.bench.play(&[0x90, 60, 100]);
        assert_eq!(
            struck(&rig.live, 2).len(),
            4,
            "Chords plays a chord on a keyboard"
        );
        rig.bench.play(&[0x80, 60, 0]);
        drained(&rig.live, 2);
        rig.midi.follow_pads(true);
        rig.bench.play(&[0x90, 36, 100]);
        assert_eq!(
            struck(&rig.live, 2),
            vec![36],
            "⛔ one pad hit played a chord of kit pieces"
        );
        assert!(rig.midi.screen().press(38, 100));
        assert_eq!(
            struck(&rig.live, 2),
            vec![38],
            "⛔ a key on screen played a chord of kit pieces"
        );
    }

    /// ⛔⛔ **R4-7 — ONE BAD FIELD IN `midi.json` COSTS THAT FIELD, NOT THE
    /// DOCUMENT.** ▶ A velocity curve this build does not know threw the whole
    /// document away, the chosen keyboard with it.
    #[test]
    fn one_bad_field_in_midi_json_keeps_the_rest() {
        let read = parse(
            r#"{
                "input": "Keys",
                "playing": { "transpose": 5, "velocityCurve": "Featherlight", "chords": true },
                "pads": { "layout": "performance", "fingers": "a dozen" }
            }"#,
        );
        assert_eq!(
            read.input.as_deref(),
            Some("Keys"),
            "⛔ one bad field lost the chosen keyboard"
        );
        assert_eq!(
            read.playing.transpose, 5,
            "⛔ a good field beside a bad one"
        );
        assert!(read.playing.chords);
        assert_eq!(read.playing.velocity_curve, VelocityCurve::Linear);
        assert_eq!(read.pads.layout, Layout::Performance);
        assert_eq!(read.pads.fingers, PadFingers::default());
        assert_eq!(parse("{ not json"), MidiSettings::default());
        assert_eq!(
            parse(r#"{ "playing": { "transpose": 120 } }"#)
                .playing
                .transpose,
            MAX_TRANSPOSE,
            "a number past its range is clamped, as before"
        );
    }

    /// ⛔⛔ **TRANSPOSE AND THE VELOCITY CURVE SHAPE THE HARDWARE KEYBOARD,
    /// AND NOT THE ONE ON SCREEN** — which draws the notes it plays.
    #[test]
    fn transpose_and_the_velocity_curve_shape_the_hardware_door_only() {
        let rig = playing();
        played_as(
            &rig,
            MidiPlaying {
                transpose: -12,
                velocity_curve: VelocityCurve::Hard,
                ..MidiPlaying::default()
            },
        );
        rig.bench.play(&[0x90, 60, 64]);
        rig.bench.play(&[0x80, 60, 0]);
        let hard = VelocityCurve::Hard.shape(64);
        assert!(
            hard < 64,
            "a hard curve played a middling key louder: {hard}"
        );
        assert_eq!(
            drained(&rig.live, 2),
            vec![on(48, hard), off(48)],
            "⛔ the keyboard was not transposed, or not curved, or its release went \
             to the note it would make now"
        );
        let screen = rig.midi.screen();
        assert!(screen.press(60, 64));
        assert!(screen.release(60));
        assert_eq!(drained(&rig.live, 2), vec![on(60, 64), off(60)]);
    }

    /// ⛔ **A key transposed off the keyboard is dropped, not clamped** —
    /// `Filter::notes_for`'s rule — and its release lets nothing up.
    #[test]
    fn a_key_transposed_off_the_keyboard_is_dropped() {
        let rig = playing();
        played_as(
            &rig,
            MidiPlaying {
                transpose: 48,
                ..MidiPlaying::default()
            },
        );
        rig.bench.play(&[0x90, 100, 100]);
        rig.bench.play(&[0x80, 100, 0]);
        assert!(drained(&rig.live, 2).is_empty());
    }

    /// ⛔ **A transpose moved while a key is down: its release lets go the
    /// note it STRUCK**, never the one the setting makes now (CRD4).
    #[test]
    fn a_transpose_moved_while_a_key_is_down_releases_what_it_struck() {
        let rig = playing();
        played_as(
            &rig,
            MidiPlaying {
                transpose: 2,
                ..MidiPlaying::default()
            },
        );
        rig.bench.play(&[0x90, 60, 100]);
        played_as(
            &rig,
            MidiPlaying {
                transpose: 5,
                ..MidiPlaying::default()
            },
        );
        rig.bench.play(&[0x80, 60, 0]);
        assert_eq!(drained(&rig.live, 2), vec![on(62, 100), off(62)]);
    }

    /// ⛔ **The curves**: linear is as played, soft lifts a soft key, hard
    /// lowers it, every curve keeps 127 and never reaches zero.
    #[test]
    fn the_velocity_curves_keep_their_ends_and_bend_the_middle() {
        assert_eq!(VelocityCurve::Linear.shape(64), 64);
        assert!(VelocityCurve::Soft.shape(64) > 64);
        assert!(VelocityCurve::Hard.shape(64) < 64);
        for curve in [
            VelocityCurve::Linear,
            VelocityCurve::Soft,
            VelocityCurve::Hard,
        ] {
            assert_eq!(curve.shape(127), 127, "{curve:?} lost the top");
            assert!(curve.shape(1) >= 1, "{curve:?} made a note-off");
            assert!(curve.shape(0) >= 1, "{curve:?} made a note-off");
        }
    }

    /// ⛔⛔ **CHORDS: EACH KEY A CHORD IN THE PROJECT'S SCALE, AND ITS RELEASE
    /// LETS GO EXACTLY WHAT IT STRUCK** — on both doors.
    #[test]
    fn with_chords_on_each_key_plays_its_chord_and_lets_it_go() {
        let rig = playing();
        played_as(
            &rig,
            MidiPlaying {
                chords: true,
                ..MidiPlaying::default()
            },
        );
        rig.bench.play(&[0x90, 60, 100]);
        rig.bench.play(&[0x80, 60, 0]);
        assert_eq!(
            drained(&rig.live, 2),
            vec![
                on(60, 100),
                on(64, 100),
                on(67, 100),
                off(60),
                off(64),
                off(67)
            ],
            "⛔ C in C major is not C–E–G"
        );
        let screen = rig.midi.screen();
        assert!(screen.press(62, 90));
        assert!(screen.release(62));
        assert_eq!(
            drained(&rig.live, 2),
            vec![
                on(62, 90),
                on(65, 90),
                on(69, 90),
                off(62),
                off(65),
                off(69)
            ],
            "⛔ the on-screen keyboard's D is not D–F–A"
        );
    }

    /// ⛔⛔ **TWO CHORDS THAT SHARE A TONE LET IT GO WITH THE LAST.** C–E–G and
    /// E–G–B share E and G: letting C up must leave them sounding for the E.
    #[test]
    fn two_chords_sharing_a_tone_let_it_go_only_with_the_last() {
        let rig = playing();
        played_as(
            &rig,
            MidiPlaying {
                chords: true,
                ..MidiPlaying::default()
            },
        );
        rig.bench.play(&[0x90, 60, 100]);
        rig.bench.play(&[0x90, 64, 100]);
        drained(&rig.live, 2);
        rig.bench.play(&[0x80, 60, 0]);
        assert_eq!(
            drained(&rig.live, 2),
            vec![off(60)],
            "⛔ letting C up cut the E chord's own tones"
        );
        rig.bench.play(&[0x80, 64, 0]);
        let mut rest = drained(&rig.live, 2);
        rest.sort_by_key(|message| match message {
            Message::NoteOff { note, .. } => *note,
            _ => 0,
        });
        assert_eq!(rest, vec![off(64), off(67), off(71)]);
    }

    /// ⛔ **The chord follows the project's scale**, followed after a rebuild
    /// — D minor's second degree is E–G–B♭ (diminished), and the size is a
    /// seventh when asked.
    #[test]
    fn a_chord_is_built_in_the_project_scale_at_its_size() {
        let rig = playing();
        rig.midi.follow_scale(Scale {
            root: 2,
            kind: ScaleKind::Minor,
        });
        played_as(
            &rig,
            MidiPlaying {
                chords: true,
                chord_size: 4,
                ..MidiPlaying::default()
            },
        );
        rig.bench.play(&[0x90, 64, 100]);
        assert_eq!(
            drained(&rig.live, 2),
            vec![on(64, 100), on(67, 100), on(70, 100), on(74, 100)],
            "⛔ E in D minor is not E–G–B♭–D"
        );
    }

    /// ⛔⛔ **MIDI MASTER'S ANSWERS** — `chord_of` is a port of its
    /// `chord_from_key_into`, so it is held to what that function gives (its
    /// own documented cases, and Handscore's golden chords).
    #[test]
    fn the_chords_are_midi_masters() {
        let chord = |note, root, kind, size| {
            let mut out = [0_u8; CHORD];
            let count = chord_of(note, root, kind, size, &mut out);
            out[..count].to_vec()
        };
        // D minor, the second degree: E G B♭ — ii°, never E G♯ B.
        assert_eq!(chord(64, 2, ScaleKind::Minor, 3), vec![64, 67, 70]);
        // D major, the second degree: Em — E G B.
        assert_eq!(chord(64, 2, ScaleKind::Major, 3), vec![64, 67, 71]);
        // C major, a ninth on C.
        assert_eq!(chord(60, 0, ScaleKind::Major, 5), vec![60, 64, 67, 71, 74]);
        // ⚠ A black key takes the degree below it, built on the key itself:
        // C♯ in C major is a C-shaped chord a semitone up.
        assert_eq!(chord(61, 0, ScaleKind::Major, 3), vec![61, 65, 68]);
        // A pentatonic scale stacks its own "thirds": C, E, A in C major
        // pentatonic.
        assert_eq!(
            chord(60, 0, ScaleKind::PentatonicMajor, 3),
            vec![60, 64, 69]
        );
        // ⛔ Off the top is dropped, never folded under the third.
        assert_eq!(chord(124, 0, ScaleKind::Major, 5), vec![124, 127]);
        // ⚠ A chromatic project plays the note alone.
        assert_eq!(chord(60, 0, ScaleKind::Chromatic, 5), vec![60]);
    }

    /// ⛔⛔ **THE DOOR'S SETTINGS ARE REMEMBERED WITH THE PORT, WHOLE** — a
    /// choice of port must never write them back to the defaults, and a
    /// setting out of range is brought inside it.
    #[test]
    fn the_doors_settings_are_remembered_with_the_port_and_kept_in_range() {
        let bench = Arc::new(Bench::default());
        bench.plug("Keys");
        let live = Arc::new(LiveNotes::new(4));
        let target = Arc::new(Target::for_notes(&live));
        let written: Arc<Mutex<Vec<MidiSettings>>> = Arc::default();
        let writes = Arc::clone(&written);
        let midi = MidiIn::new(
            Box::new(Fake(Arc::clone(&bench))),
            live,
            target,
            Box::new(move |settings: &MidiSettings| {
                writes
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(settings.clone());
                Ok(())
            }),
        );
        let wild = MidiPlaying {
            transpose: 100,
            bend_range: 200,
            velocity_curve: VelocityCurve::Soft,
            chords: true,
            chord_size: 9,
        };
        let status = midi.play_as(wild);
        let kept = MidiPlaying {
            transpose: MAX_TRANSPOSE,
            bend_range: MAX_BEND_RANGE,
            velocity_curve: VelocityCurve::Soft,
            chords: true,
            chord_size: 5,
        };
        assert_eq!(status.playing, kept);
        midi.select(Some("Keys".to_owned()));
        let last = written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .last()
            .cloned();
        assert_eq!(
            last,
            Some(MidiSettings {
                input: Some("Keys".to_owned()),
                playing: kept,
                pads: MidiPads::default(),
            }),
            "⛔ choosing a port wrote the keyboard's settings back to the defaults"
        );
        let old: MidiSettings = serde_json::from_str(r#"{"input":"Keys"}"#).unwrap_or_default();
        assert_eq!(
            old.playing,
            MidiPlaying::default(),
            "a midi.json from before TASK-381 did not read as the defaults"
        );
    }

    /// ⛔ **The door's settings, restored at startup, play without being
    /// written back.**
    #[test]
    fn restored_settings_play_and_are_not_written_back() {
        let rig = rig();
        rig.midi.restore_playing(MidiPlaying {
            transpose: 7,
            ..MidiPlaying::default()
        });
        rig.bench.plug("Keys");
        rig.midi.restore(Some("Keys".to_owned()));
        rig.midi.tick();
        rig.bench.play(&[0x90, 60, 100]);
        assert_eq!(drained(&rig.live, 2), vec![on(67, 100)]);
        assert!(rig
            .remembered
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty());
    }

    // ── The pedal ───────────────────────────────────────────────────────────

    /// ⛔⛔ **THE SUSTAIN PEDAL HOLDS A NOTE UNTIL IT LIFTS.**
    #[test]
    fn the_sustain_pedal_holds_a_released_note_until_it_lifts() {
        let rig = rig();
        rig.bench.plug("Keys");
        rig.midi.select(Some("Keys".to_owned()));

        rig.bench.play(&[0x90, 60, 100]);
        rig.bench.play(&[0xB0, 64, 127]);
        rig.bench.play(&[0x80, 60, 0]);
        assert_eq!(
            drained(&rig.live, 2),
            vec![on(60, 100)],
            "⛔ the pedal was down and the note was let go anyway"
        );

        rig.bench.play(&[0xB0, 64, 0]);
        assert_eq!(
            drained(&rig.live, 2),
            vec![off(60), lift()],
            "⛔ the pedal lifted and the note held on — or the piano that rings a \
             released note out was never told the pedal changed"
        );
    }

    /// ⛔ **A key still held when the pedal lifts keeps sounding**, and a note
    /// struck again under the pedal is a new strike.
    #[test]
    fn lifting_the_pedal_leaves_a_held_key_sounding_and_a_restrike_retriggers() {
        let rig = rig();
        rig.bench.plug("Keys");
        rig.midi.select(Some("Keys".to_owned()));

        rig.bench.play(&[0xB0, 64, 127]);
        rig.bench.play(&[0x90, 60, 100]);
        rig.bench.play(&[0x80, 60, 0]);
        // ⚠ Struck again while the pedal holds it.
        rig.bench.play(&[0x90, 60, 80]);
        rig.bench.play(&[0x90, 64, 70]);
        rig.bench.play(&[0xB0, 64, 0]);
        assert_eq!(
            drained(&rig.live, 2),
            vec![on(60, 100), off(60), on(60, 80), on(64, 70), lift()],
            "both keys are still down, so lifting the pedal releases neither — and \
             the pedal change is passed on, which damps neither"
        );
        rig.bench.play(&[0x80, 60, 0]);
        rig.bench.play(&[0x80, 64, 0]);
        assert_eq!(drained(&rig.live, 2), vec![off(60), off(64)]);
    }

    // ── Stuck notes ─────────────────────────────────────────────────────────

    /// ⛔⛔ **UNPLUGGED MID-NOTE: THE NOTE STOPS.** A keyboard that is gone has
    /// no note-off coming, so the port's going releases what it played — the
    /// pedalled note too.
    #[test]
    fn a_keyboard_unplugged_mid_note_does_not_leave_it_sounding() {
        let rig = rig();
        rig.bench.plug("Keys");
        rig.midi.select(Some("Keys".to_owned()));
        rig.bench.play(&[0x90, 60, 100]);
        rig.bench.play(&[0xB0, 64, 127]);
        rig.bench.play(&[0x90, 67, 100]);
        rig.bench.play(&[0x80, 67, 0]);
        assert_eq!(drained(&rig.live, 2), vec![on(60, 100), on(67, 100)]);

        rig.bench.unplug("Keys");
        rig.midi.tick();

        let status = rig.midi.status();
        assert_eq!(status.link, MidiLink::Disconnected, "{status:?}");
        assert_eq!(
            status.chosen.as_deref(),
            Some("Keys"),
            "the choice was forgotten"
        );
        let mut released = drained(&rig.live, 2);
        released.sort_by_key(|message| match message {
            Message::NoteOff { note, .. } => *note,
            _ => 0,
        });
        assert_eq!(
            released,
            vec![off(60), off(67)],
            "⛔ a note hung after the unplug"
        );
        assert!(rig.bench.log().contains(&"close Keys".to_owned()));
    }

    /// ⛔ **The keyboard's panic button releases everything it played.**
    #[test]
    fn the_keyboards_own_panic_button_releases_everything() {
        let rig = rig();
        rig.bench.plug("Keys");
        rig.midi.select(Some("Keys".to_owned()));
        rig.bench.play(&[0x90, 60, 100]);
        rig.bench.play(&[0x90, 64, 100]);
        drained(&rig.live, 2);
        rig.bench.play(&[0xB0, 123, 0]);
        let mut released = drained(&rig.live, 2);
        released.sort_by_key(|message| match message {
            Message::NoteOff { note, .. } => *note,
            _ => 0,
        });
        assert_eq!(released, vec![off(60), off(64)]);
    }

    /// ⛔⛔ **THE SCREEN'S ALL-OFF DOES NOT THROW AWAY THE PORT'S RELEASE.**
    ///
    /// ▶ `note_all_off` used to clear the whole queue. A hardware note-off
    /// waiting in the same block was lost with it, and the note on the
    /// controller hung because an on-screen panel closed.
    #[test]
    fn the_screen_keyboards_all_off_keeps_the_ports_release() {
        let rig = rig();
        rig.bench.plug("Keys");
        rig.midi.select(Some("Keys".to_owned()));
        let screen = rig.midi.screen();
        rig.bench.play(&[0x90, 48, 100]);
        drained(&rig.live, 2);
        screen.press(72, 100);
        rig.bench.play(&[0x80, 48, 0]);
        screen.all_off();
        let heard = drained(&rig.live, 2);
        assert!(
            heard.contains(&off(48)),
            "⛔ the keyboard's release was thrown away: {heard:?}"
        );
        assert!(
            heard.contains(&off(72)),
            "the screen's own note was not released: {heard:?}"
        );
    }

    // ── Choosing, hot-plug and memory ───────────────────────────────────────

    /// ⛔ **Choosing another port closes the first one before opening the
    /// second**, and quietens it.
    #[test]
    fn choosing_another_port_closes_the_first_one_first() {
        let rig = rig();
        rig.bench.plug("A");
        rig.bench.plug("B");
        rig.midi.select(Some("A".to_owned()));
        rig.bench.play(&[0x90, 60, 100]);
        drained(&rig.live, 2);

        let status = rig.midi.select(Some("B".to_owned()));
        assert_eq!(status.link, MidiLink::Connected);
        assert_eq!(status.chosen.as_deref(), Some("B"));
        assert_eq!(rig.bench.log(), vec!["open A", "close A", "open B"]);
        assert_eq!(drained(&rig.live, 2), vec![off(60)], "A's held note hung");

        let none = rig.midi.select(None);
        assert_eq!(none.link, MidiLink::Off);
        assert_eq!(none.chosen, None);
        assert_eq!(rig.bench.log().last().map(String::as_str), Some("close B"));
    }

    /// ⛔⛔ **A KEYBOARD THAT COMES BACK IS OPENED AGAIN, BY NAME.**
    #[test]
    fn a_keyboard_that_comes_back_is_opened_again_by_name() {
        let rig = rig();
        rig.bench.plug("Keys");
        rig.midi.select(Some("Keys".to_owned()));
        rig.bench.unplug("Keys");
        rig.midi.tick();
        assert_eq!(rig.midi.status().link, MidiLink::Disconnected);

        rig.bench.plug("Keys");
        rig.midi.tick();
        assert_eq!(
            rig.midi.status().link,
            MidiLink::Connected,
            "⛔ the keyboard came back and was not reopened"
        );
        rig.bench.play(&[0x90, 60, 100]);
        assert_eq!(drained(&rig.live, 2), vec![on(60, 100)]);
    }

    /// ⛔ **On Linux the same keyboard comes back at a new ALSA address**, and
    /// the new name is the one remembered.
    #[test]
    fn a_keyboard_back_at_a_new_address_is_reopened_and_remembered_so() {
        let rig = rig();
        rig.bench.plug("Keys:Keys MIDI 1 20:0");
        rig.midi.select(Some("Keys:Keys MIDI 1 20:0".to_owned()));
        rig.bench.unplug("Keys:Keys MIDI 1 20:0");
        rig.midi.tick();
        rig.bench.plug("Keys:Keys MIDI 1 24:0");
        rig.midi.tick();
        let status = rig.midi.status();
        assert_eq!(status.link, MidiLink::Connected, "{status:?}");
        assert_eq!(status.chosen.as_deref(), Some("Keys:Keys MIDI 1 24:0"));
        assert_eq!(
            rig.remembered
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .last()
                .cloned()
                .flatten()
                .as_deref(),
            Some("Keys:Keys MIDI 1 24:0")
        );
    }

    /// ⛔ **The choice is remembered, and "None" is remembered as none.**
    #[test]
    fn the_choice_is_remembered_and_none_is_remembered_as_none() {
        let rig = rig();
        rig.bench.plug("Keys");
        rig.midi.select(Some("Keys".to_owned()));
        rig.midi.select(Some("   ".to_owned()));
        assert_eq!(
            *rig.remembered
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
            vec![Some("Keys".to_owned()), None]
        );
    }

    /// ⛔⛔ **THE WATCHER OPENS A RESTORED PORT BY ITSELF, AND DOES NOT KEEP THE
    /// INPUT ALIVE.**
    ///
    /// ▶ H2 weak test: `watch` — the thread `main.rs` starts — had no test. Its
    /// first pass must open the port restored from disk without anybody
    /// calling `tick`, and it holds only a weak reference, so dropping the
    /// input ends the thread and closes the port.
    #[test]
    fn the_watcher_opens_a_restored_port_and_lets_the_input_go() {
        use std::time::{Duration, Instant};

        let bench = Arc::new(Bench::default());
        bench.plug("Keys");
        let live = Arc::new(LiveNotes::new(4));
        let target = Arc::new(Target::for_notes(&live));
        let midi = Arc::new(MidiIn::new(
            Box::new(Fake(Arc::clone(&bench))),
            live,
            target,
            Box::new(|_: &MidiSettings| Ok(())),
        ));
        midi.restore(Some("Keys".to_owned()));
        assert!(MidiIn::watch(&midi).is_ok(), "the watcher did not start");
        let deadline = Instant::now() + Duration::from_secs(10);
        while midi.status().link != MidiLink::Connected {
            assert!(
                Instant::now() < deadline,
                "⛔ the watcher never opened the restored port"
            );
            std::thread::yield_now();
        }

        drop(midi);
        let deadline = Instant::now() + WATCH_EVERY * 5;
        while !bench.log().contains(&"close Keys".to_owned()) {
            assert!(
                Instant::now() < deadline,
                "⛔ the watcher kept a dropped input alive, and its port open"
            );
            std::thread::yield_now();
        }
    }

    /// ⛔⛔ **A PORT MISSING AT STARTUP IS NOT AN ERROR.** The application opens,
    /// and the section says the keyboard is disconnected — then opens it when
    /// it is plugged in.
    #[test]
    fn a_port_missing_at_startup_is_disconnected_and_opens_when_plugged_in() {
        let rig = rig();
        rig.midi.restore(Some("Keys".to_owned()));
        rig.midi.tick();
        let status = rig.midi.status();
        assert_eq!(status.link, MidiLink::Disconnected, "{status:?}");
        assert_eq!(status.chosen.as_deref(), Some("Keys"));
        assert!(
            rig.remembered
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_empty(),
            "restoring the choice wrote it back"
        );

        rig.bench.plug("Keys");
        rig.midi.tick();
        assert_eq!(rig.midi.status().link, MidiLink::Connected);
    }

    /// ⛔ **A port that will not open says why**, and is tried again.
    #[test]
    fn a_port_that_will_not_open_says_why_and_is_tried_again() {
        let rig = rig();
        rig.bench.plug("Keys");
        *rig.bench
            .refuse
            .lock()
            .unwrap_or_else(PoisonError::into_inner) =
            Some("in use by another application".to_owned());
        let status = rig.midi.select(Some("Keys".to_owned()));
        assert_eq!(status.link, MidiLink::Failed);
        assert_eq!(
            status.reason.as_deref(),
            Some("in use by another application")
        );

        *rig.bench
            .refuse
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
        rig.midi.tick();
        let status = rig.midi.status();
        assert_eq!(status.link, MidiLink::Connected);
        assert_eq!(status.reason, None);
    }

    /// A MIDI stack whose listing waits until it is let go — a slow driver.
    struct Slow {
        fake: Fake,
        /// Whether a listing is inside, and whether it may finish.
        gate: Arc<(Mutex<(bool, bool)>, std::sync::Condvar)>,
    }

    impl Ports for Slow {
        fn list(&self) -> Vec<PortInfo> {
            let (lock, turn) = &*self.gate;
            let mut state = lock.lock().unwrap_or_else(PoisonError::into_inner);
            state.0 = true;
            turn.notify_all();
            while !state.1 {
                state = turn.wait(state).unwrap_or_else(PoisonError::into_inner);
            }
            drop(state);
            self.fake.list()
        }

        fn open(&self, id: &str, on_message: Wire) -> Result<Box<dyn Send>, String> {
            self.fake.open(id, on_message)
        }
    }

    /// ⛔⛔ **A SLOW DRIVER DOES NOT HOLD UP SETTINGS ▸ MIDI.**
    ///
    /// ▶ H2 item 18: the hot-plug watcher held the choice's lock while it asked
    /// the MIDI stack for its ports and while it opened one, and the page's
    /// status poll — five a second — waits on that lock. A driver slow to list
    /// froze the section's every read behind it.
    #[test]
    fn a_slow_port_listing_does_not_hold_up_the_status() {
        use std::time::{Duration, Instant};

        let bench = Arc::new(Bench::default());
        bench.plug("Keys");
        let gate = Arc::new((Mutex::new((false, false)), std::sync::Condvar::new()));
        let live = Arc::new(LiveNotes::new(4));
        let target = Arc::new(Target::for_notes(&live));
        let midi = Arc::new(MidiIn::new(
            Box::new(Slow {
                fake: Fake(Arc::clone(&bench)),
                gate: Arc::clone(&gate),
            }),
            live,
            target,
            Box::new(|_: &MidiSettings| Ok(())),
        ));
        midi.restore(Some("Keys".to_owned()));
        let ticking = std::thread::spawn({
            let midi = Arc::clone(&midi);
            move || midi.tick()
        });
        // ⚠ Wait until the watcher is INSIDE the listing.
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let inside = gate.0.lock().unwrap_or_else(PoisonError::into_inner).0;
            if inside {
                break;
            }
            assert!(Instant::now() < deadline, "the watcher never listed");
            std::thread::yield_now();
        }
        let (answer, answered) = std::sync::mpsc::channel();
        let asking = std::thread::spawn({
            let midi = Arc::clone(&midi);
            move || {
                let _ = answer.send(midi.status());
            }
        });
        let status = answered.recv_timeout(Duration::from_secs(2));
        // ⚠ Let the listing finish either way, so every thread ends.
        {
            let (lock, turn) = &*gate;
            lock.lock().unwrap_or_else(PoisonError::into_inner).1 = true;
            turn.notify_all();
        }
        assert!(ticking.join().is_ok() && asking.join().is_ok());
        assert!(
            status.is_ok(),
            "⛔ the status waited for the MIDI stack to finish listing its ports"
        );
        assert_eq!(midi.status().link, MidiLink::Connected);
    }

    /// ⚠ **A choice that could not be written says so**, and the port opens
    /// anyway.
    #[test]
    fn a_choice_that_could_not_be_saved_says_so_and_still_plays() {
        let bench = Arc::new(Bench::default());
        bench.plug("Keys");
        let live = Arc::new(LiveNotes::new(4));
        let (target, at) = layout(&live);
        target.arm(Some(at[1]));
        let midi = MidiIn::new(
            Box::new(Fake(Arc::clone(&bench))),
            Arc::clone(&live),
            target,
            Box::new(|_: &MidiSettings| Err(io::Error::other("read-only"))),
        );
        let status = midi.select(Some("Keys".to_owned()));
        assert!(status.unsaved);
        assert_eq!(status.link, MidiLink::Connected);
        bench.play(&[0x90, 60, 100]);
        assert_eq!(drained(&live, 1), vec![on(60, 100)]);
    }

    #[test]
    fn a_blank_or_corrupt_choice_on_disk_is_no_choice() {
        let blank = MidiSettings {
            input: Some("  ".to_owned()),
            ..MidiSettings::default()
        };
        assert_eq!(blank.sanitised().input, None);
        let kept: MidiSettings =
            serde_json::from_str(r#"{"input":"MPK mini 3"}"#).unwrap_or_default();
        assert_eq!(kept.sanitised().input.as_deref(), Some("MPK mini 3"));
        let later: MidiSettings =
            serde_json::from_str(r#"{"input":"Keys","channel":3}"#).unwrap_or_default();
        assert_eq!(
            later.input.as_deref(),
            Some("Keys"),
            "a key from a later version broke it"
        );
    }

    // ── Recording ───────────────────────────────────────────────────────────

    /// Renders eight recording blocks of an armed instrument track that hears
    /// `live` — with `target` pointed at it, as `sync_arm` points it — running
    /// `between` before each block, and answers the take.
    ///
    /// ⛔ **Aimed by id through `Target::follow`, after a removal** — it used
    /// to arm the track's POSITION, which is the one thing the product never
    /// did, and so hid H2 item 1.
    fn record(
        live: &Arc<LiveNotes>,
        target: &Target,
        mut between: impl FnMut(usize),
    ) -> Vec<wavelyne_project::source::Note> {
        let mut mixer = Mixer::new();
        mixer.set_sample_rate(48_000.0);
        let gone = mixer.add(ChannelKind::Track, "Gone");
        let track = mixer.add(ChannelKind::Track, "Keys");
        assert!(mixer.remove(gone));
        match mixer.get_mut(track) {
            Some(strip) => {
                strip.armed = true;
                strip.notes = Some(0);
                strip.instrument = Some(
                    StockSlot {
                        type_id: "drums".to_owned(),
                        params: Vec::new(),
                        state: Vec::new(),
                        samples: Vec::new(),
                        key: None,
                    }
                    .into(),
                );
            }
            None => panic!("the track that was just added is not there"),
        }
        assert_ne!(
            mixer.index_of(track),
            usize::try_from(track.0).ok(),
            "the id and the position agree, so this proves nothing"
        );
        target.follow(&mixer);
        target.arm(Some(track));
        let keep = Arc::new(NoteCapture::new());
        let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) {
            Ok(plan) => plan,
            Err(error) => panic!("the plan did not build: {error:?}"),
        };
        plan.set_live(Arc::clone(live));
        plan.set_capture(Arc::clone(&keep));
        plan.set_rolling(true);
        plan.set_writing(true);
        let meters = Meters::new(8);
        let input = vec![0.0_f32; 256];
        // ⚠ Ten ticks a block — about what 256 frames are at 120 BPM.
        let span = 10 * wavelyne_audio::transport::SUBTICKS_PER_TICK;
        for block in 0..8_usize {
            between(block);
            let from = block as u64 * span;
            plan.set_span(from, from + span);
            let mut output = vec![0.0_f32; 512];
            plan.process(
                &input,
                1,
                &mut output,
                2,
                256,
                &meters,
                &wavelyne_audio::taps::Taps::none(),
            );
        }
        crate::notecapture::notes_from(
            &keep.drain(),
            0,
            8 * span,
            wavelyne_project::AuthorId::new(),
        )
    }

    /// ⛔⛔ **WHILE RECORDING, THE HARDWARE KEYBOARD'S NOTES LAND IN THE TAKE —
    /// EXACTLY AS THE ON-SCREEN KEYBOARD'S DO.**
    ///
    /// ▶ Same pitch, same velocity, same place, same length. The port's
    /// callback is driven with the bytes `midir` would hand it; the screen's
    /// with the calls `note_play` and `note_release` make.
    #[test]
    fn a_hardware_take_is_recorded_exactly_as_a_screen_take() {
        let port_live = Arc::new(LiveNotes::new(4));
        let port_target = Arc::new(Target::for_notes(&port_live));
        let bench = Arc::new(Bench::default());
        bench.plug("Keys");
        let midi = MidiIn::new(
            Box::new(Fake(Arc::clone(&bench))),
            Arc::clone(&port_live),
            Arc::clone(&port_target),
            Box::new(|_: &MidiSettings| Ok(())),
        );
        midi.select(Some("Keys".to_owned()));
        let from_port = record(&port_live, &port_target, |block| match block {
            1 => bench.play(&[0x90, 60, 100]),
            4 => bench.play(&[0x80, 60, 0]),
            _ => {}
        });

        let screen_live = Arc::new(LiveNotes::new(4));
        let screen_target = Arc::new(Target::for_notes(&screen_live));
        let screen_midi = MidiIn::new(
            Box::new(Fake(Arc::new(Bench::default()))),
            Arc::clone(&screen_live),
            Arc::clone(&screen_target),
            Box::new(|_: &MidiSettings| Ok(())),
        );
        let screen = screen_midi.screen();
        let from_screen = record(&screen_live, &screen_target, |block| match block {
            1 => {
                screen.press(60, 100);
            }
            4 => {
                screen.release(60);
            }
            _ => {}
        });

        assert_eq!(
            from_port.len(),
            1,
            "⛔ the hardware keyboard's note is not in the take: {from_port:?}"
        );
        assert_eq!(
            from_screen.len(),
            1,
            "the screen keyboard's note is not in the take"
        );
        let (port, screen) = (&from_port[0], &from_screen[0]);
        assert_eq!(port.pitch, 60);
        assert_eq!(
            (
                port.pitch,
                port.velocity,
                port.start_tick,
                port.length_ticks
            ),
            (
                screen.pitch,
                screen.velocity,
                screen.start_tick,
                screen.length_ticks
            ),
            "⛔ the two keyboards recorded different takes"
        );
        assert_eq!(
            (port.start_tick, port.length_ticks),
            (10, 30),
            "the note is not where and as long as it was played: {port:?}"
        );
    }

    // ── End to end: the application's own mapping ───────────────────────────
    //
    // ⛔⛔ H2 item 1. Every test above names a channel by its POSITION, which is
    // what the engine drains by — and `sync_arm` named it by its ID. The two
    // agree only until a track is removed or a project opened, and no test here
    // ever did either. These build a real project, reproject and republish it
    // as `main.rs`'s `reproject` does (carrying the running devices), aim with
    // `aim` exactly as `sync_arm` does, and listen to the rendered audio and the
    // take.

    /// Frames per block.
    const BLOCK: usize = 256;
    /// ⚠ Ten ticks a block — about what 256 frames are at 120 BPM.
    const SPAN: u64 = 10 * wavelyne_audio::transport::SUBTICKS_PER_TICK;

    /// ⛔ **A project wired the way the application wires it.**
    struct Studio {
        project: wavelyne_project::Project,
        mixer: Mixer,
        projection: Projection,
        playback: crate::playback::Playback,
        scheduler: wavelyne_audio::schedule::Scheduler<wavelyne_audio::graph::RenderPlan>,
        audio: wavelyne_audio::schedule::AudioSide<wavelyne_audio::graph::RenderPlan>,
        live: Arc<LiveNotes>,
        target: Arc<Target>,
        keep: Arc<NoteCapture>,
        meters: Meters,
        /// Blocks rendered so far — where the playhead is.
        block: u64,
        /// A commit stamp that only goes up.
        stamp: i64,
    }

    /// A MIDI track, with an instrument on it when `voiced`.
    fn midi_track(name: &str, voiced: bool) -> wavelyne_project::track::Track {
        use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
        let mut track = Track::new(TrackKind::Midi, name);
        if voiced {
            track.chain.devices.push(Device {
                id: wavelyne_project::id::DeviceId::new(),
                kind: DeviceKind::Stock {
                    type_id: "modelled_synth".to_owned(),
                },
                domain: Domain::Instrument,
                enabled: true,
                state: Vec::new(),
                params: Vec::new(),
                samples: Vec::new(),
                group: None,
                preset_name: None,
                latency_samples: 0,
            });
        }
        track
    }

    /// A project holding `tracks`, and their ids in order.
    fn project_of(
        tracks: Vec<wavelyne_project::track::Track>,
    ) -> (wavelyne_project::Project, Vec<wavelyne_project::TrackId>) {
        let mut project =
            wavelyne_project::Project::new(wavelyne_project::AuthorId::nil(), "Keys", 0);
        let ids = tracks.iter().map(|track| track.id).collect();
        for (stamp, track) in (1_i64..).zip(tracks) {
            if let Err(error) = project.commit(wavelyne_project::ops::add_track(track), stamp) {
                panic!("the project refused a track: {error}");
            }
        }
        (project, ids)
    }

    impl Studio {
        fn new(project: wavelyne_project::Project) -> Self {
            let (scheduler, audio) = wavelyne_audio::schedule::channel();
            let live = Arc::new(LiveNotes::new(8));
            let target = Arc::new(Target::for_notes(&live));
            let mut mixer = Mixer::new();
            mixer.set_sample_rate(48_000.0);
            let mut studio = Self {
                project,
                mixer,
                projection: Projection::new(),
                playback: crate::playback::Playback::new(48_000),
                scheduler,
                audio,
                live,
                target,
                keep: Arc::new(NoteCapture::new()),
                meters: Meters::new(8),
                block: 0,
                stamp: 1_000,
            };
            studio.reproject();
            studio
        }

        /// Commits a gesture and reprojects, as `commit_and_reproject` does.
        fn commit(&mut self, gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>)) {
            self.stamp += 1;
            if let Err(error) = self.project.commit(gesture, self.stamp) {
                panic!("the project refused the gesture: {error}");
            }
            self.reproject();
        }

        /// ⛔ **`main.rs`'s `reproject`, then `sync_arm`**: the projection
        /// applied, the streams wired, a plan built CARRYING the running
        /// devices and published, and the keyboards aimed.
        fn reproject(&mut self) {
            self.projection.apply(&self.project, &mut self.mixer);
            self.playback.reproject(&self.project);
            self.projection
                .wire_streams(&self.project, &mut self.mixer, &self.playback);
            self.scheduler.collect();
            let mut plan = match self.mixer.to_graph_carrying(
                MAX_BLOCK_FRAMES,
                &mut NoVoices,
                self.scheduler.carry(),
            ) {
                Ok(plan) => plan,
                Err(error) => panic!("the plan did not build: {error:?}"),
            };
            plan.set_live(Arc::clone(&self.live));
            plan.set_capture(Arc::clone(&self.keep));
            self.scheduler.publish(Box::new(plan));
            aim(&self.target, &self.project, &self.projection, &self.mixer);
        }

        /// A project opened over this one, as `project_open` replaces it.
        fn open(&mut self, project: wavelyne_project::Project) {
            self.project = project;
            self.reproject();
        }

        fn remove(&mut self, track: wavelyne_project::TrackId) {
            let gesture = wavelyne_project::ops::remove_track(&self.project, track);
            self.commit(gesture);
        }

        fn arm(&mut self, track: wavelyne_project::TrackId) {
            let gesture = crate::mixer::arm_gesture(&self.project, track, true);
            self.commit(gesture);
        }

        /// ⛔ Where the id and the position of `track`'s channel are, so a
        /// test can refuse to run on a layout where they still agree.
        fn id_and_position(&self, track: wavelyne_project::TrackId) -> (usize, Option<usize>) {
            let Some(channel) = self.projection.channel_of(track) else {
                panic!("the track has no channel");
            };
            (channel.0 as usize, self.mixer.index_of(channel))
        }

        /// Renders `blocks` blocks, rolling, running `between` before each,
        /// and answers the left channel.
        fn render(
            &mut self,
            blocks: usize,
            writing: bool,
            mut between: impl FnMut(usize),
        ) -> Vec<f32> {
            let input = vec![0.0_f32; BLOCK];
            let mut heard = Vec::with_capacity(blocks * BLOCK);
            for index in 0..blocks {
                between(index);
                self.audio.take_pending();
                let from = self.block * SPAN;
                if let Some(plan) = self.audio.current() {
                    plan.set_rolling(true);
                    plan.set_writing(writing);
                    plan.set_span(from, from + SPAN);
                }
                let mut output = vec![0.0_f32; BLOCK * 2];
                let rendered = self.audio.render(
                    &input,
                    1,
                    &mut output,
                    2,
                    BLOCK,
                    &self.meters,
                    &wavelyne_audio::taps::Taps::none(),
                );
                heard.extend((0..rendered).map(|frame| output[frame * 2]));
                self.block += 1;
            }
            heard
        }

        /// The take so far.
        fn take(&self) -> Vec<wavelyne_project::source::Note> {
            crate::notecapture::notes_from(
                &self.keep.drain(),
                0,
                self.block * SPAN,
                wavelyne_project::AuthorId::new(),
            )
        }
    }

    fn peak(signal: &[f32]) -> f32 {
        signal
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
    }

    /// A MIDI input on a pretend stack, playing into `studio`'s queue.
    fn hardware(studio: &Studio) -> (Arc<Bench>, MidiIn) {
        let bench = Arc::new(Bench::default());
        bench.plug("Keys");
        let midi = MidiIn::new(
            Box::new(Fake(Arc::clone(&bench))),
            Arc::clone(&studio.live),
            Arc::clone(&studio.target),
            Box::new(|_: &MidiSettings| Ok(())),
        );
        assert_eq!(
            midi.select(Some("Keys".to_owned())).link,
            MidiLink::Connected
        );
        (bench, midi)
    }

    /// ⛔⛔ **AFTER A TRACK IS REMOVED, BOTH KEYBOARDS STILL PLAY THE ARMED
    /// TRACK — AND THE TAKE HAS THEIR NOTES.**
    ///
    /// ▶ H2 item 1. `sync_arm` pointed the keyboards at `ChannelId.0`, the
    /// engine drains by position, and removing the first track moved every
    /// later one down: the keys went to a lane nothing drained, the instrument
    /// was silent, and the take was empty.
    #[test]
    fn after_a_track_is_removed_both_keyboards_play_and_record_the_armed_track() {
        let (project, ids) = project_of(vec![
            midi_track("Pad", false),
            midi_track("Bass", false),
            midi_track("Lead", true),
        ]);
        let (pad, lead) = (ids[0], ids[2]);
        let mut studio = Studio::new(project);
        studio.remove(pad);
        studio.arm(lead);
        let (id, position) = studio.id_and_position(lead);
        assert_ne!(
            Some(id),
            position,
            "the id and the position agree, so this proves nothing"
        );

        let (bench, midi) = hardware(&studio);
        let screen = midi.screen();
        let heard = studio.render(8, true, |block| match block {
            1 => {
                bench.play(&[0x90, 60, 100]);
                screen.press(64, 90);
            }
            4 => {
                bench.play(&[0x80, 60, 0]);
                screen.release(64);
            }
            _ => {}
        });
        let level = peak(&heard);
        assert!(
            level > 0.001,
            "⛔ neither keyboard reached the armed track's instrument: {level}"
        );
        let mut pitches: Vec<u8> = studio.take().iter().map(|note| note.pitch).collect();
        pitches.sort_unstable();
        assert_eq!(
            pitches,
            vec![60, 64],
            "⛔ the take did not record both keyboards"
        );
    }

    /// ⛔⛔ **AFTER A PROJECT IS OPENED OVER ANOTHER, THE KEYBOARD PLAYS AND
    /// RECORDS ITS ARMED TRACK.** `Projection::apply` replaces every channel,
    /// so every id moves past its position.
    #[test]
    fn after_a_project_is_opened_the_keyboard_plays_and_records_its_armed_track() {
        let (first, _) = project_of(vec![midi_track("Old A", false), midi_track("Old B", true)]);
        let mut studio = Studio::new(first);
        let (mut second, ids) = project_of(vec![midi_track("Keys", true)]);
        let keys = ids[0];
        if let Err(error) = second.commit(crate::mixer::arm_gesture(&second, keys, true), 50) {
            panic!("the arm was refused: {error}");
        }
        studio.open(second);
        let (id, position) = studio.id_and_position(keys);
        assert_ne!(
            Some(id),
            position,
            "the id and the position agree, so this proves nothing"
        );

        let (bench, _midi) = hardware(&studio);
        let heard = studio.render(8, true, |block| match block {
            1 => bench.play(&[0x90, 67, 110]),
            4 => bench.play(&[0x80, 67, 0]),
            _ => {}
        });
        assert!(
            peak(&heard) > 0.001,
            "⛔ the opened project's armed track was silent"
        );
        let take = studio.take();
        assert_eq!(take.len(), 1, "⛔ the take is empty: {take:?}");
        assert_eq!((take[0].pitch, take[0].velocity), (67, 110));
    }

    /// ⛔⛔ **THE PIANO ROLL'S AUDITION PLAYS THE CLIP'S OWN TRACK AFTER A
    /// TRACK IS REMOVED** — through `audition`, which is what `editor_note_on`
    /// and `editor_note_off` push through.
    #[test]
    fn after_a_track_is_removed_an_audition_plays_its_own_track() {
        let (project, ids) = project_of(vec![midi_track("Pad", false), midi_track("Lead", true)]);
        let (pad, lead) = (ids[0], ids[1]);
        let mut studio = Studio::new(project);
        studio.remove(pad);
        let Some(channel) = studio.projection.channel_of(lead) else {
            panic!("the track has no channel");
        };
        assert!(
            audition(&studio.live, &studio.target, channel, on(72, 100)),
            "⛔ the audition was refused"
        );
        let heard = studio.render(8, false, |_| {});
        assert!(
            peak(&heard) > 0.001,
            "⛔ the audition did not reach the clip's own track"
        );
    }

    /// ⛔⛔ **A KEY HELD WHILE A TRACK IS REMOVED IS RELEASED ON ITS OWN
    /// TRACK.** ▶ The release used to go to the POSITION the note was played
    /// at, which after the removal belonged to another track, or nothing — and
    /// the instrument, carried across the rebuild, held the note for ever.
    #[test]
    fn a_key_held_while_a_track_is_removed_is_released_on_its_own_track() {
        let (project, ids) = project_of(vec![
            midi_track("Pad", false),
            midi_track("Bass", false),
            midi_track("Lead", true),
        ]);
        let (pad, lead) = (ids[0], ids[2]);
        let mut studio = Studio::new(project);
        studio.arm(lead);
        let (bench, _midi) = hardware(&studio);
        bench.play(&[0x90, 60, 100]);
        let _ = studio.render(4, false, |_| {});

        studio.remove(pad);
        let still = studio.render(2, false, |_| {});
        assert!(
            peak(&still) > 0.001,
            "the held note did not survive the rebuild, so this proves nothing"
        );
        bench.play(&[0x80, 60, 0]);
        let after = studio.render(200, false, |_| {});
        let tail = peak(&after[after.len() / 2..]);
        assert!(
            tail < 0.01,
            "⛔ the note was still sounding after its release: {tail}"
        );
    }

    /// ⛔⛔ **`note_all_off` RELEASES WHAT THE SCREEN PLAYED, ON THE TRACK IT
    /// WAS PLAYED ON** — after a re-arm AND a removal. H2 weak test: the
    /// all-off test above never renders anything and never moves a channel.
    /// ⚠ `MidiIn::screen` is the constructor `main.rs` builds its screen door
    /// with, and `note_all_off` is `Keys::all_off` on it.
    #[test]
    fn note_all_off_releases_the_screens_notes_where_they_were_played() {
        let (project, ids) = project_of(vec![
            midi_track("Pad", false),
            midi_track("Bass", true),
            midi_track("Lead", true),
        ]);
        let (pad, bass, lead) = (ids[0], ids[1], ids[2]);
        let mut studio = Studio::new(project);
        studio.arm(lead);
        let (_bench, midi) = hardware(&studio);
        let screen = midi.screen();
        assert!(screen.press(60, 100));
        let _ = studio.render(4, false, |_| {});
        studio.arm(bass);
        studio.remove(pad);
        let still = studio.render(2, false, |_| {});
        assert!(
            peak(&still) > 0.001,
            "the held note did not survive the rebuild, so this proves nothing"
        );
        screen.all_off();
        let after = studio.render(200, false, |_| {});
        let tail = peak(&after[after.len() / 2..]);
        assert!(
            tail < 0.01,
            "⛔ note_all_off left the note sounding: {tail}"
        );
    }

    /// ⛔⛔ **A KEY FOR AN ARMED TRACK NO INSTRUMENT DRAINS IS REFUSED, NOT
    /// KEPT TO PLAY LATER** — H2 item 6.
    ///
    /// ▶ Queued for a group — which has no instrument node — the notes waited
    /// in a lane nothing read, and played all at once, at frame zero, the day
    /// something started draining it.
    #[test]
    fn a_key_for_an_armed_track_with_no_instrument_is_refused_and_never_plays_later() {
        use wavelyne_project::track::{Track, TrackKind};
        let bus = Track::new(TrackKind::Group, "Bus");
        let bus_id = bus.id;
        let (project, _) = project_of(vec![midi_track("Lead", true), bus]);
        let mut studio = Studio::new(project);
        studio.arm(bus_id);
        let (bench, midi) = hardware(&studio);
        let screen = midi.screen();
        assert!(
            !screen.press(60, 100),
            "⛔ the screen keyboard took a note for a track that cannot play it"
        );
        bench.play(&[0x90, 62, 100]);
        bench.play(&[0x90, 64, 100]);

        // ⚠ Something now drains the lane the group had: the group goes, and
        // a new instrument track lands where it was.
        studio.remove(bus_id);
        let late = midi_track("Late", true);
        let late_id = late.id;
        studio.commit(wavelyne_project::ops::add_track(late));
        studio.arm(late_id);
        let heard = studio.render(20, false, |_| {});
        assert!(
            peak(&heard) < 1e-6,
            "⛔ notes refused for a group played later: {}",
            peak(&heard)
        );
    }

    // ── The track's wheels — TASK-381 ───────────────────────────────────────
    //
    // ⛔⛔ Rendered through the application's own wiring (`Studio`), on a stock
    // `Wavelyne Modelled Synth`, from the bytes a keyboard sends: the pitch wheel, the mod
    // wheel and channel pressure were dropped at this door until TASK-381, and
    // every one of these was red against that.

    /// ⛔ **The period of `signal`, in frames**, by autocorrelation over lags
    /// `shortest ..= longest`, refined between frames by a parabola. ⚠ The
    /// range is kept inside one octave of the note so a harmonic or a
    /// sub-harmonic can never win.
    fn period(signal: &[f32], shortest: usize, longest: usize) -> f64 {
        let span = signal.len() - longest;
        let score = |lag: usize| -> f64 {
            signal[..span]
                .iter()
                .zip(&signal[lag..lag + span])
                .map(|(a, b)| f64::from(*a) * f64::from(*b))
                .sum()
        };
        let mut best = shortest;
        let mut most = f64::MIN;
        for lag in shortest..=longest {
            let at = score(lag);
            if at > most {
                most = at;
                best = lag;
            }
        }
        if best == shortest || best == longest {
            #[allow(clippy::cast_precision_loss)]
            return best as f64;
        }
        let (before, after) = (score(best - 1), score(best + 1));
        let bend = before - 2.0 * most + after;
        let shift = if bend.abs() < f64::EPSILON {
            0.0
        } else {
            0.5 * (before - after) / bend
        };
        #[allow(clippy::cast_precision_loss)]
        let lag = best as f64;
        lag + shift
    }

    /// ⛔ **The pitch of A4's neighbourhood**, in Hz — a period between 70 and
    /// 140 frames at 48 kHz, which is E4 to D5.
    fn pitch_of(signal: &[f32]) -> f64 {
        48_000.0 / period(signal, 70, 140)
    }

    /// One `Wavelyne Modelled Synth` track, armed, and a keyboard plugged into it.
    fn modelled_synth_studio() -> (Studio, Arc<Bench>, MidiIn) {
        let (project, ids) = project_of(vec![midi_track("Lead", true)]);
        let mut studio = Studio::new(project);
        studio.arm(ids[0]);
        let (bench, midi) = hardware(&studio);
        (studio, bench, midi)
    }

    /// The span of `heard` from block `from` to block `to`.
    fn blocks(heard: &[f32], from: usize, to: usize) -> &[f32] {
        &heard[from * BLOCK..to * BLOCK]
    }

    /// How far apart two pitches are, in semitones.
    fn semitones(from: f64, to: f64) -> f64 {
        12.0 * (to / from).log2()
    }

    /// ⛔⛔ **THE PITCH WHEEL BENDS A HELD NOTE ON A STOCK INSTRUMENT** — from
    /// the bytes a keyboard sends, at the door's default range of ±2.
    #[test]
    fn the_pitch_wheel_from_a_keyboard_bends_a_held_note() {
        let (mut studio, bench, _midi) = modelled_synth_studio();
        let heard = studio.render(44, false, |block| match block {
            0 => bench.play(&[0x90, 69, 100]),
            // ⚠ Full up: +2 semitones, less one step of the wheel.
            22 => bench.play(&[0xE0, 0x7F, 0x7F]),
            _ => {}
        });
        let straight = pitch_of(blocks(&heard, 10, 20));
        let bent = pitch_of(blocks(&heard, 32, 42));
        let moved = semitones(straight, bent);
        assert!(
            (moved - 2.0).abs() < 0.1,
            "⛔ the wheel moved the held note {moved:.3} semitones, not 2 \
             ({straight:.1} Hz → {bent:.1} Hz)"
        );
    }

    /// ⛔⛔ **A NOTE STRUCK WHILE THE WHEEL IS HELD STARTS BENT.**
    #[test]
    fn a_note_struck_while_the_wheel_is_held_starts_bent() {
        let (mut reference, bench, _midi) = modelled_synth_studio();
        let straight = reference.render(22, false, |block| {
            if block == 0 {
                bench.play(&[0x90, 69, 100]);
            }
        });
        let (mut studio, bench, _midi) = modelled_synth_studio();
        let heard = studio.render(22, false, |block| match block {
            // ⚠ Full down — −2 — BEFORE the key.
            0 => bench.play(&[0xE0, 0x00, 0x00]),
            1 => bench.play(&[0x90, 69, 100]),
            _ => {}
        });
        let moved = semitones(
            pitch_of(blocks(&straight, 10, 20)),
            pitch_of(blocks(&heard, 11, 21)),
        );
        assert!(
            (moved + 2.0).abs() < 0.1,
            "⛔ a note struck under a held wheel sounded {moved:.3} semitones from \
             unbent, not −2"
        );
    }

    /// How far a held note's pitch wanders across `heard`'s eight windows, in
    /// semitones, high to low.
    fn wander(heard: &[f32]) -> f64 {
        let pitches: Vec<f64> = heard.chunks_exact(1_024).take(8).map(pitch_of).collect();
        let high = pitches.iter().copied().fold(f64::MIN, f64::max);
        let low = pitches.iter().copied().fold(f64::MAX, f64::min);
        semitones(low, high)
    }

    /// Renders A4 held on `Wavelyne Modelled Synth`, after `before` is sent, and answers the
    /// stretch where it has settled.
    fn held_after(before: &[u8]) -> Vec<f32> {
        let (mut studio, bench, _midi) = modelled_synth_studio();
        let heard = studio.render(48, false, |block| match block {
            0 => bench.play(before),
            1 => bench.play(&[0x90, 69, 100]),
            _ => {}
        });
        blocks(&heard, 12, 44).to_vec()
    }

    /// ⛔⛔ **THE MOD WHEEL REACHES A STOCK INSTRUMENT** — as `Wavelyne Modelled Synth`'s
    /// vibrato (its Pitch macro's meaning), so a held note's pitch moves.
    #[test]
    fn the_mod_wheel_from_a_keyboard_reaches_a_stock_instrument() {
        let still = wander(&held_after(&[0xB0, 1, 0]));
        let swung = wander(&held_after(&[0xB0, 1, 127]));
        // ⚠ The estimator's own noise on a held note is under a tenth of a
        // semitone; the vibrato at full is several.
        assert!(
            still < 0.15,
            "the note wandered {still:.3} with the wheel down"
        );
        assert!(
            swung > 0.5,
            "⛔ the mod wheel at full moved nothing: the note wandered {swung:.3} \
             semitones"
        );
    }

    /// ⛔⛔ **CHANNEL PRESSURE REACHES A STOCK INSTRUMENT** — the same vibrato,
    /// the deeper of the two.
    #[test]
    fn channel_pressure_from_a_keyboard_reaches_a_stock_instrument() {
        let swung = wander(&held_after(&[0xD0, 127]));
        assert!(
            swung > 0.5,
            "⛔ full channel pressure moved nothing: the note wandered {swung:.3} \
             semitones"
        );
    }

    // ── The pad controller — TASK-380C ──────────────────────────────────────

    /// The common default's sixteen notes moved up to 60–75, as a learned map.
    fn learned_from(first: u8) -> [u8; PADS] {
        std::array::from_fn(|pad| first + u8::try_from(pad).unwrap_or(0))
    }

    /// ⛔⛔ **A CONTROLLER'S PAD PLAYS ITS PAD — WHILE, AND ONLY WHILE, THE
    /// ARMED TRACK PLAYS A DRUM MACHINE.** By the common default (37 is the
    /// bottom row's second pad, the performance layout's kick), then by the
    /// learned map; a pad is a place, so the transpose does not move it.
    #[test]
    fn a_controllers_pad_plays_its_pad_while_the_armed_track_plays_a_drum_machine() {
        let rig = playing();
        played_as(
            &rig,
            MidiPlaying {
                transpose: 12,
                ..MidiPlaying::default()
            },
        );
        rig.midi.set_pads(MidiPads {
            layout: Layout::Performance,
            ..MidiPads::default()
        });
        rig.bench.play(&[0x90, 37, 100]);
        rig.bench.play(&[0x80, 37, 0]);
        assert_eq!(
            drained(&rig.live, 2),
            vec![on(49, 100), off(49)],
            "with no drum machine armed a pad is a key, transposed"
        );

        rig.midi.follow_pads(true);
        rig.bench.play(&[0x90, 37, 100]);
        rig.bench.play(&[0x80, 37, 0]);
        assert_eq!(
            drained(&rig.live, 2),
            vec![on(36, 100), off(36)],
            "⛔ the controller's second pad did not play the performance layout's kick"
        );

        rig.midi.set_pads(MidiPads {
            learned: Some(learned_from(60)),
            layout: Layout::Default,
            ..MidiPads::default()
        });
        rig.bench.play(&[0x90, 61, 90]);
        rig.bench.play(&[0x80, 61, 0]);
        assert_eq!(
            drained(&rig.live, 2),
            vec![on(37, 90), off(37)],
            "⛔ the learned map was not read"
        );
        // ⚠ A note no learned pad sends plays as a key does.
        rig.bench.play(&[0x90, 37, 90]);
        assert_eq!(drained(&rig.live, 2), vec![on(49, 90)]);
    }

    /// ⛔⛔ **LEARN'S COUNTER: EVERY STRIKE ONCE, AND THE LAST NOTE** — however
    /// short, and a release is not a strike.
    #[test]
    fn the_last_struck_counter_counts_every_strike_once() {
        let rig = playing();
        assert_eq!(rig.midi.last_struck(), MidiStruck::default());
        for note in [40_u8, 41, 40] {
            rig.bench.play(&[0x90, note, 100]);
            rig.bench.play(&[0x80, note, 0]);
        }
        assert_eq!(
            rig.midi.last_struck(),
            MidiStruck { count: 3, note: 40 },
            "⛔ the counter missed a strike, or counted a release"
        );
    }

    /// ⛔⛔ **THE MAP, THE LAYOUT AND THE FINGERS LIVE IN `midi.json`** — kept
    /// with the port, an old file read as the defaults, and a map that is not
    /// sixteen distinct notes dropped without losing the port.
    #[test]
    fn the_pads_are_kept_in_midi_json_and_an_old_one_reads_as_the_defaults() {
        let rig = playing();
        let pads = MidiPads {
            learned: Some(learned_from(60)),
            layout: Layout::Performance,
            fingers: PadFingers::Thumbs,
        };
        assert_eq!(rig.midi.set_pads(pads).pads, pads);
        assert_eq!(
            rig.midi.pads(),
            pads,
            "the stage's seam read something else"
        );
        assert_eq!(
            rig.midi.settings_with(None).pads,
            pads,
            "not written with the port"
        );

        let old: MidiSettings =
            serde_json::from_str(r#"{"input":"Keys","playing":{"transpose":2}}"#)
                .unwrap_or_default();
        assert_eq!(
            old.pads,
            MidiPads::default(),
            "a midi.json from before did not read"
        );
        let short: MidiSettings = serde_json::from_str(
            r#"{"input":"Keys","pads":{"learned":[36,37],"fingers":"thumbs"}}"#,
        )
        .unwrap_or_default();
        assert_eq!(
            short.input.as_deref(),
            Some("Keys"),
            "a short map lost the port"
        );
        assert_eq!(short.pads.learned, None);
        assert_eq!(short.pads.fingers, PadFingers::Thumbs);
        let mut twice = learned_from(60);
        twice[5] = 60;
        let doubled = MidiPads {
            learned: Some(twice),
            ..MidiPads::default()
        };
        assert_eq!(
            doubled.sanitised().learned,
            None,
            "two pads on one note were kept"
        );
    }

    /// ⛔ **The pads apply when the ARMED track's instrument is a drum
    /// machine** — and not for another instrument, or nothing armed.
    #[test]
    fn the_pads_apply_only_to_an_armed_drum_machine() {
        use wavelyne_project::track::{DeviceChain, Track, TrackKind};
        let mut project = Project::new(wavelyne_project::AuthorId::nil(), "Pads", 0);
        let mut track = Track::new(TrackKind::Midi, "Drums");
        track.chain = DeviceChain {
            devices: vec![crate::plugins::device_from(
                crate::plugins::stock_descriptor(crate::drumpads::TYPE_ID)
                    .unwrap_or_else(|| panic!("the drum machine")),
            )],
        };
        let id = track.id;
        assert!(project
            .commit(wavelyne_project::ops::add_track(track), 1)
            .is_ok());
        assert!(!plays_pads(&project), "nothing is armed");
        let arm = wavelyne_project::ops::set_track_flag(
            id,
            wavelyne_project::op::TrackField::Armed,
            true,
        );
        assert!(project.commit(arm, 2).is_ok());
        assert!(
            plays_pads(&project),
            "⛔ an armed drum machine did not take the pads"
        );
        let keys = Track::new(TrackKind::Midi, "Keys");
        let mut other = Project::new(wavelyne_project::AuthorId::nil(), "Keys", 0);
        let keys_id = keys.id;
        assert!(other
            .commit(wavelyne_project::ops::add_track(keys), 1)
            .is_ok());
        let arm = wavelyne_project::ops::set_track_flag(
            keys_id,
            wavelyne_project::op::TrackField::Armed,
            true,
        );
        assert!(other.commit(arm, 2).is_ok());
        assert!(
            !plays_pads(&other),
            "a track with no drum machine took the pads"
        );
    }
}
