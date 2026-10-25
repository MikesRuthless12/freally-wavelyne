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
//! - ⛔ **Dropped, and said so rather than faked:** pitch bend, the mod wheel
//!   (CC 1) and every other controller, channel pressure, polyphonic
//!   aftertouch and program change. The instruments DO take per-note bend and
//!   pressure (`NoteMessage::Bend`, `::Pressure`), but the graph's live drain
//!   maps anything that is not a note to nothing (`graph.rs`, `note_message`),
//!   so carrying them here would reach no instrument. Clock, sysex and active
//!   sensing are refused in the driver (`midi::connect`).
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
//! exists, and there is no second writer to race the preferences merge.

use std::io;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use wavelyne_audio::live::{Door, LiveNotes, Target};
use wavelyne_audio::midi::{self, Filter, Message, PortInfo};
use wavelyne_audio::mixer::{ChannelId, Mixer};
use wavelyne_project::Project;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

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
#[derive(Debug)]
pub struct Keys {
    /// Which lane of the queue this door writes.
    door: Door,
    /// Where notes go.
    live: Arc<LiveNotes>,
    /// ⛔ Which channel is armed — the SAME one for both doors.
    target: Arc<Target>,
    /// ⛔ The channel each note is SOUNDING on — its ID, stored plus one.
    sounding: [AtomicU32; NOTES],
    /// ⛔ The channel each note was last sent to since the last all-off — its
    /// ID, stored plus one — what an all-off releases. ⚠ Wider than [`Self::sounding`] on
    /// purpose: a release that was queued and then lost is still covered.
    touched: [AtomicU32; NOTES],
    /// Whether each key is physically down.
    down: [AtomicBool; NOTES],
    /// Whether the sustain pedal is down.
    pedal: AtomicBool,
}

impl Keys {
    /// A door with nothing held.
    #[must_use]
    pub fn new(door: Door, live: Arc<LiveNotes>, target: Arc<Target>) -> Self {
        Self {
            door,
            live,
            target,
            sounding: [const { AtomicU32::new(0) }; NOTES],
            touched: [const { AtomicU32::new(0) }; NOTES],
            down: [const { AtomicBool::new(false) }; NOTES],
            pedal: AtomicBool::new(false),
        }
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
    /// instrument drains the armed track, or the queue had no room — ⚠ and the
    /// on-screen keyboard draws itself as having nowhere to play on that answer.
    ///
    /// ⛔ **Refused, not queued, for a track no instrument drains** — a group,
    /// say (H2 item 6). Queued, the notes waited in a lane nothing read, up to
    /// 256 of them, and played all at once the day something drained it.
    ///
    /// ⚠ **Velocity is 1–127.** A note-on at velocity zero is a note-*off* in
    /// MIDI; letting one in here would make a key that could hang a note by
    /// being pressed very gently.
    pub fn press(&self, note: u8, velocity: u8) -> bool {
        let note = note.min(127);
        let index = usize::from(note);
        self.down[index].store(true, Ordering::Relaxed);
        let Some(channel) = self.target.armed().map(|channel| stored(channel.0)) else {
            return false;
        };
        // ⚠ **Struck again while it still sounds** — held by the pedal, or on a
        // track since disarmed. Released first, where it is sounding, so the
        // new strike is a new note rather than a second voice nobody lets go.
        let before = self.sounding[index].load(Ordering::Relaxed);
        if before != 0 && self.send(before, Message::NoteOff { note, velocity: 0 }) != Sent::Full {
            self.sounding[index].store(0, Ordering::Relaxed);
        }
        let sent = self.send(
            channel,
            Message::NoteOn {
                note,
                velocity: velocity.clamp(1, 127),
            },
        ) == Sent::Queued;
        if sent {
            self.sounding[index].store(channel, Ordering::Relaxed);
            self.touched[index].store(channel, Ordering::Relaxed);
        }
        sent
    }

    /// ⛔ **A key comes up.** It is released on the track it was played on —
    /// see the module header — or held, while the pedal is down.
    pub fn release(&self, note: u8) -> bool {
        let note = note.min(127);
        let index = usize::from(note);
        self.down[index].store(false, Ordering::Relaxed);
        if self.pedal.load(Ordering::Relaxed) {
            // ⚠ Held by the pedal: it sounds until the pedal lifts.
            return true;
        }
        let sounding = self.sounding[index].load(Ordering::Relaxed);
        if sounding == 0 {
            return false;
        }
        // ⚠ A release the queue had no room for stays SOUNDING, so the next
        // all-off still reaches it. ⛔ One whose track has gone is forgotten:
        // its instrument went with it, so nothing of the note can be sounding.
        //
        // ⚠ KNOWN LIMIT — final review of 2026-09-25 (item 7), unverified: that
        // "went with it" is assumed, not checked. A key held while the SAME
        // project is reopened may find its channel gone (`Sent::Gone`) while
        // an instrument carried across the rebuild still holds the voice — the
        // release is forgotten here and the note may stick until the transport
        // stops or the track is rebuilt. The fix, if it is seen: send every
        // instrument an all-off when a project is replaced.
        let released = self.send(sounding, Message::NoteOff { note, velocity: 0 }) != Sent::Full;
        if released {
            self.sounding[index].store(0, Ordering::Relaxed);
        }
        released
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
        if down {
            return;
        }
        for (index, sounding) in self.sounding.iter().enumerate() {
            let channel = sounding.load(Ordering::Relaxed);
            if channel == 0 || self.down[index].load(Ordering::Relaxed) {
                continue;
            }
            let Ok(note) = u8::try_from(index) else {
                continue;
            };
            if self.send(channel, Message::NoteOff { note, velocity: 0 }) != Sent::Full {
                sounding.store(0, Ordering::Relaxed);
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
    pub fn all_off(&self) {
        self.pedal.store(false, Ordering::Relaxed);
        for (index, touched) in self.touched.iter().enumerate() {
            self.down[index].store(false, Ordering::Relaxed);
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
            }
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
}

impl Hearing {
    /// A port's door onto `live`, playing whatever `target` says is armed.
    #[must_use]
    pub fn new(live: Arc<LiveNotes>, target: Arc<Target>) -> Self {
        Self {
            keys: Keys::new(Door::Port, live, target),
            filter: Filter::default(),
            notes: AtomicU32::new(0),
        }
    }

    /// ⛔ **One raw message from the port.** See the module header for what is
    /// carried and what is dropped.
    pub fn hear(&self, data: &[u8]) {
        let Ok(message) = midi::decode(data, &self.filter) else {
            // ⚠ Clock, sysex, aftertouch, a truncated message: ordinary
            // traffic, not a fault — `midi::Rejected` says so.
            return;
        };
        match message {
            Message::NoteOn { note, velocity } => {
                self.notes.fetch_add(1, Ordering::Relaxed);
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
            // ⛔ Dropped — nothing on the live path carries them yet. See the
            // module header.
            Message::Control { .. } | Message::PitchBend { .. } => {}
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
}

impl MidiSettings {
    /// ⚠ A blank name is no port — it is what a "None" option carries.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        Self {
            input: chosen(self.input.clone()),
        }
    }
}

/// A name, or `None` when it is blank.
fn chosen(name: Option<String>) -> Option<String> {
    name.filter(|name| !name.trim().is_empty())
}

/// ⛔ **What is on disk**, or nothing chosen.
///
/// ⚠ A corrupt document is discarded, not repaired: a producer whose settings
/// file broke must still get an application that opens.
#[must_use]
pub fn read() -> MidiSettings {
    store::read_document(SETTINGS_FILE)
        .and_then(|text| serde_json::from_str::<MidiSettings>(&text).ok())
        .unwrap_or_default()
        .sanitised()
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

/// How a choice is remembered. ⚠ Injected so a test does not write this
/// machine's settings; the product's is [`write`].
pub type Remember = Box<dyn Fn(Option<&str>) -> io::Result<()> + Send + Sync>;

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
        Self {
            ports,
            hearing: Arc::new(Hearing::new(live, target)),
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
            Box::new(|input: Option<&str>| {
                write(&MidiSettings {
                    input: input.map(str::to_owned),
                })
            }),
        )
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
        let unsaved = (self.remember)(chosen.as_deref()).is_err();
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
                    let unsaved = (self.remember)(Some(&port.id)).is_err();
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
            Box::new(move |input: Option<&str>| {
                writes
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(input.map(str::to_owned));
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
        Message::NoteOn { note, velocity }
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

    /// ⛔ **What the live path cannot carry is dropped, not misread.** Pitch
    /// bend, the mod wheel, channel pressure, aftertouch, program change and
    /// clock put nothing in the queue and do not light the dot.
    #[test]
    fn what_the_live_path_cannot_carry_is_dropped_rather_than_misread() {
        let rig = rig();
        rig.bench.plug("Keys");
        rig.midi.select(Some("Keys".to_owned()));
        for message in [
            &[0xE0_u8, 0x00, 0x60][..],
            &[0xB0, 1, 127],
            &[0xD0, 90],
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
            Box::new(|_: Option<&str>| Ok(())),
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
            Box::new(|_: Option<&str>| Ok(())),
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
            Box::new(|_: Option<&str>| Err(io::Error::other("read-only"))),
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
                        type_id: "skin".to_owned(),
                        params: Vec::new(),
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
            Box::new(|_: Option<&str>| Ok(())),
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
            Box::new(|_: Option<&str>| Ok(())),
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
                    type_id: "crucible".to_owned(),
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
            Box::new(|_: Option<&str>| Ok(())),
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
}
