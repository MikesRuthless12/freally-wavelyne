//! ⛔⛔ **ONE PATH FROM A GESTURE TO AN INSTRUMENT**, and there was none.
//!
//! ▶ **Wavelyne could not sound a note.** Not from a virtual keyboard, not from a
//! hardware one. [`crate::midi`] — `ports()`, `Input::open()`, [`EventQueue`],
//! `Filter`, `decode()` — is built, tested, and **referenced by no crate outside
//! `wavelyne-audio`**: nothing in the product ever opened a MIDI port.
//! [`crate::notes::NoteBank`] carries the arrangement's notes and is filled only
//! by the playback worker, from clips.
//!
//! ⚠ **Eighth instance of this project's signature defect** — a mechanism that
//! is correct with nothing calling it — and the fourth found in one session,
//! after `Arm::set_punch`, `Context::lookahead` and `Context::seed`.
//!
//! ## ⛔ Why this is ONE queue and not two
//!
//! A virtual keyboard and a MIDI port are the same event arriving by different
//! doors. Two paths would be two behaviours: two answers to what velocity means,
//! two all-notes-off rules, two decisions about what happens while the transport
//! rolls — and the one used less would be the one that was wrong. So both push
//! [`crate::midi::Message`] into the same queue and the graph drains it in one
//! place.
//!
//! ## ⛔ Live notes are NOT the arrangement's notes, and the difference is the
//! transport
//!
//! [`crate::notes::NoteBank`] is drained **only while rolling** — a stopped
//! transport that drained its clips would play a pattern the playhead is not
//! moving through. ⚠ **A live note is the opposite: it must sound whether or not
//! the transport is running**, because pressing a key is the gesture a producer
//! uses to *audition* a sound before they record anything. So this is a separate
//! queue drained unconditionally, merged with the scheduled notes.
//!
//! ## ⚠ A live note lands at the top of its block
//!
//! It has no scheduled position — it happened *now* — so it sounds at frame
//! zero of whichever block drains it. That is up to one block of latency, about
//! three milliseconds at 128 frames, which is below what a hand can feel and is
//! the same figure every DAW's soft-thru has.
//!
//! ⛔ **A hardware key is placed no better, and a take shows it** (H2 item 17,
//! a known limit rather than a fix). `midir` hands every message a timestamp —
//! microseconds since a point that is fixed per connection, at a millisecond's
//! resolution on Windows — and `midi::connect` discards it, because nothing
//! downstream could use it: a queued word here is a tag, a note and a velocity
//! with no room for a time, and the graph's live drain writes every live event
//! at `frame: 0` (`graph.rs`, the `TimedNote { frame: 0, .. }` after
//! `from_input`). Using the timestamp needs three things this module cannot do
//! alone — a wider word carrying a time, the audio callback's own clock mapped
//! onto `midir`'s per-connection one, and the graph placing the event at
//! `(time − block start) × rate` — and the last is `graph.rs`. ⚠ **So a take
//! records a hardware note at the top of the block that drained it**: between
//! zero and one block after the key arrived, plus the MIDI driver's own delay,
//! and — because the producer plays along to what they HEAR — late by the
//! output latency as well, which nothing compensates yet.
//!
//! ## ⛔⛔ Two doors, two PRODUCERS — so each door has its own lane
//!
//! ▶ **This queue was single-producer and a hardware port made it two.** The
//! virtual keyboard pushes from the UI thread; a MIDI port pushes from `midir`'s
//! own thread. Two producers on one single-producer ring both read the same
//! `head`, both write the same slot and both publish `head + 1` — one of the two
//! notes is gone and both pushes answered `true`. ⚠ A lost note-*off* is a
//! stuck note, the one failure this whole path exists to prevent. The doc on
//! [`Queue`] used to say *"the seam serialises them behind its own lock"*; there
//! was no such lock, only the accident that every caller ran on the UI thread.
//!
//! ⛔ **So every channel has one lane per [`Door`]**, and a push also takes a
//! producer-only guard, which the audio thread never touches. The two answers
//! still arrive together: [`LiveNotes::drain`] reads both lanes, in one place,
//! into one buffer of the one [`Message`] type, so there is still one path from
//! a gesture to an instrument. ⚠ The lanes are there so that clearing one door
//! (the on-screen keyboard closing) cannot throw away the other door's
//! note-*off* that was waiting in the same block.
//!
//! ## ⛔ A clear is APPLIED by the reader, never written into its index
//!
//! ▶ `clear` used to store the READER's `tail` from the producer's side, while
//! the audio thread might be halfway through a drain that would then store its
//! own, older `tail` over it and play the cleared notes after all. Now a clear
//! records *where to skip to* and the reader moves there itself — see
//! [`Queue::skip`].

use std::sync::atomic::{fence, AtomicBool, AtomicU32, AtomicUsize, Ordering};

use crate::midi::Message;
use crate::mixer::{ChannelId, Mixer};

/// ⚠ **A short wait for another thread's handful of stores** — a producer
/// holding a lane's guard, or [`Target::follow`] rewriting its table: spin
/// briefly, then yield. ⛔ Never on the audio thread, which touches neither.
fn wait(spins: &mut u32) {
    *spins = spins.saturating_add(1);
    if *spins < 64 {
        std::hint::spin_loop();
    } else {
        std::thread::yield_now();
    }
}

/// ⛔⛔ **Which door a live note came through.**
///
/// ⚠ Not a routing decision — both doors reach the same channel the same way.
/// It exists because the two doors are two *threads*, and a lane per door is
/// what keeps the queue single-producer. See the module header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    /// The virtual keyboard and the piano roll's audition, on the UI thread.
    Screen,
    /// A hardware MIDI input, on `midir`'s thread.
    Port,
}

impl Door {
    /// How many doors there are — the lanes per channel.
    const COUNT: usize = 2;

    /// Every door, in the order a drain reads them.
    const ALL: [Self; Self::COUNT] = [Self::Screen, Self::Port];

    /// This door's lane within a channel.
    const fn lane(self) -> usize {
        match self {
            Self::Screen => 0,
            Self::Port => 1,
        }
    }
}

/// ⛔⛔ **WHERE A NOTE PLAYED BY HAND GOES** — the armed track's channel, and
/// which lane of [`LiveNotes`] that channel's instrument drains.
///
/// ▶ **It held a channel's ID, and the engine reads a channel's POSITION.**
/// The graph's instrument node drains [`LiveNotes`] by the channel's place in
/// the mixer (`Mixer::to_graph`'s `channel_index`), while `sync_arm` and the
/// piano roll's audition wrote `ChannelId.0`. An id is minted once and never
/// reused, and [`Mixer::remove`] shifts every later channel down one — so after
/// any track was removed, and after every project open (`Projection::apply`
/// replaces every channel), the two disagreed. The on-screen keyboard, a
/// hardware keyboard and the piano roll's audition then played the WRONG
/// track, or a lane nothing drains — where up to [`MAX_PENDING`] notes waited
/// to sound all at once — and a take recorded nothing. Once ids passed
/// [`crate::meter::MAX_METER_CHANNELS`], every push was refused. H2 item 1.
///
/// ⛔ **So it holds an ID, which a rebuild cannot move, and answers the lane at
/// the moment of each push** ([`Self::lane_of`]) from a table
/// [`Self::follow`] re-reads from the mixer whenever the plan is rebuilt. A
/// note is RELEASED by id as well, so a track removed while a key is held does
/// not send the release to whichever track slid into its place.
///
/// ⛔ **Only a channel whose instrument node drains live notes has a lane** —
/// one with a note stream (`Channel::notes`), which every audio and MIDI track
/// has and a group or the master does not. A note for a channel with no lane is
/// refused at the door rather than queued where nothing reads it (H2 item 6):
/// queued, it sat in the lane until an instrument appeared and then played the
/// whole backlog at frame zero.
///
/// ⚠ **Atomics, because a MIDI port reads it on `midir`'s thread** for every
/// key, and that thread must never wait on a lock the UI thread holds. The
/// virtual keyboard reads the SAME one, so the two doors cannot disagree about
/// which track a producer is playing. The table is a sequence lock over
/// atomics: a reader that raced a rewrite simply reads it again, and never
/// sees a channel at two lanes or at none.
///
/// ⚠ **The one gap left.** The plan and this table are swapped by different
/// threads: a note pushed between the audio thread taking a rebuilt plan and
/// `follow` re-reading the mixer (`sync_arm` runs straight after the publish)
/// resolves against the old layout. It exists only when a track is removed or
/// a project replaced, for the length of one call. Closing it needs the graph
/// to drain by id, which is `graph.rs`.
#[derive(Debug)]
pub struct Target {
    /// ⛔ The armed channel's id, or [`NOWHERE`].
    armed: AtomicU32,
    /// ⛔ **Which channel each lane is drained for**: the id plus one, or zero
    /// for a lane no instrument drains. Indexed by position, as the graph is.
    lanes: Box<[AtomicU32]>,
    /// How many of [`Self::lanes`] the last `follow` used, so a lookup scans the
    /// rack rather than the whole capacity.
    used: AtomicUsize,
    /// ⛔ **The sequence lock.** Odd while [`Self::follow`] is rewriting the
    /// table; a reader that saw it odd, or saw it change, reads again.
    turn: AtomicU32,
}

/// The value [`Target::armed`] holds when nothing is armed. ⚠ Ids start at the
/// master's zero and count up by one per channel ever added, so this is never
/// a real one.
const NOWHERE: u32 = u32::MAX;

impl Target {
    /// Nothing armed, and no lane drained until [`Self::follow`] is told the
    /// mixer. Room for `lanes` channel positions.
    #[must_use]
    pub fn new(lanes: usize) -> Self {
        Self {
            armed: AtomicU32::new(NOWHERE),
            lanes: (0..lanes).map(|_| AtomicU32::new(0)).collect(),
            used: AtomicUsize::new(0),
            turn: AtomicU32::new(0),
        }
    }

    /// ⛔ **Sized to the queue it routes into** — one lane per channel
    /// [`LiveNotes`] has, so no lane it answers can be one the queue refuses.
    #[must_use]
    pub fn for_notes(live: &LiveNotes) -> Self {
        Self::new(live.len())
    }

    /// The armed channel, or `None` when nothing is armed.
    #[must_use]
    pub fn armed(&self) -> Option<ChannelId> {
        let channel = self.armed.load(Ordering::Acquire);
        (channel != NOWHERE).then_some(ChannelId(channel))
    }

    /// Arms a channel, by its id, or nothing.
    pub fn arm(&self, channel: Option<ChannelId>) {
        self.armed.store(
            channel.map_or(NOWHERE, |channel| channel.0),
            Ordering::Release,
        );
    }

    /// ⛔⛔ **RE-READS WHICH LANE EACH CHANNEL'S INSTRUMENT DRAINS**, from the
    /// mixer the plan is built from. Off the audio thread; call it every time
    /// the plan is rebuilt — `sync_arm` does, at the end of every reproject.
    ///
    /// ⚠ One writer at a time: a second `follow` waits for the first.
    pub fn follow(&self, mixer: &Mixer) {
        let mut spins = 0_u32;
        let before = loop {
            let now = self.turn.load(Ordering::Relaxed);
            if now & 1 == 0
                && self
                    .turn
                    .compare_exchange_weak(
                        now,
                        now.wrapping_add(1),
                        Ordering::Acquire,
                        Ordering::Relaxed,
                    )
                    .is_ok()
            {
                break now;
            }
            wait(&mut spins);
        };
        // ⚠ The odd turn is ordered before every store below, so a reader
        // that sees any of them also sees the turn it must re-check against.
        fence(Ordering::Release);
        let channels = mixer.channels();
        let mut used = 0;
        for (position, lane) in self.lanes.iter().enumerate() {
            // ⛔ The same condition `Mixer::to_graph` builds an instrument
            // node on, which is the node that drains a live lane.
            let drained_for = channels
                .get(position)
                .filter(|channel| channel.notes.is_some())
                .and_then(|channel| channel.id.0.checked_add(1))
                .unwrap_or(0);
            lane.store(drained_for, Ordering::Relaxed);
            if drained_for != 0 {
                used = position + 1;
            }
        }
        self.used.store(used, Ordering::Relaxed);
        self.turn.store(before.wrapping_add(2), Ordering::Release);
    }

    /// ⛔ **The lane `channel`'s instrument drains**, or `None` when no
    /// instrument drains one for it — gone, a group, the master, or past the
    /// queue's capacity. Allocates nothing and takes no lock.
    ///
    /// ⚠ The FIRST position wins, which is the one `Mixer::index_of` finds,
    /// so even a corrupt file repeating an id cannot make the two disagree.
    #[must_use]
    pub fn lane_of(&self, channel: ChannelId) -> Option<usize> {
        let wanted = channel.0.checked_add(1)?;
        let mut spins = 0_u32;
        loop {
            let before = self.turn.load(Ordering::Acquire);
            if before & 1 == 0 {
                let used = self.used.load(Ordering::Relaxed);
                let found = self
                    .lanes
                    .iter()
                    .take(used)
                    .position(|lane| lane.load(Ordering::Relaxed) == wanted);
                fence(Ordering::Acquire);
                if self.turn.load(Ordering::Relaxed) == before {
                    return found;
                }
            }
            wait(&mut spins);
        }
    }
}

/// ⛔ **How many live events one channel may have waiting.**
///
/// ⚠ A bound, and the overflow is **counted rather than hidden**: a producer
/// glissing across a keyboard can outrun one block, and a queue that silently
/// dropped the notes would leave a chord half-sounding with no way to tell.
pub const MAX_PENDING: usize = 256;

/// The sustain pedal's controller.
const SUSTAIN: u8 = 64;

/// ⛔ The mod wheel's controller — TASK-381.
pub const MOD_WHEEL: u8 = 1;

/// ⛔ **A live note event, packed into one word.**
///
/// ▶ **`u32` so the queue can be atomics rather than a lock.** A `Mutex` here
/// would be taken by the audio thread on every block — the one thing Build
/// Philosophy § 3 forbids outright — and a `Message` is three small integers
/// with a tag, which fits in sixteen bits with room to spare.
///
/// ⚠ **Zero is "nothing", not "note 0 off"**, so an untouched slot cannot be
/// mistaken for an event. The tag starts at one.
///
/// ⛔⛔ **AND THE TRACK'S WHEELS** — TASK-381, and until it a known gap. The
/// pitch wheel (as `midi::bend_bits`: its fourteen bits and its range), the
/// mod wheel and channel pressure are carried, because a keyboard plays with
/// them as much as with its keys and they must reach the instrument on the
/// SAME path, in the same order, as the notes they bend.
pub(crate) fn pack(message: Message) -> u32 {
    match message {
        Message::NoteOn { note, velocity } => 1 | ((note as u32) << 8) | ((velocity as u32) << 16),
        Message::NoteOff { note, velocity } => 2 | ((note as u32) << 8) | ((velocity as u32) << 16),
        // ⛔ **The sustain pedal's lift is the one controller carried**: the
        // door passes it on, after the releases it made, for a piano that
        // rings a released note out (`NoteMessage::ChangePedal`). ⚠ The pedal
        // going down is held at the door and refused here, like the rest.
        Message::Control {
            controller: SUSTAIN,
            value: value @ 0..=63,
        } => 3 | ((value as u32) << 16),
        Message::PitchBend { semitones, range } => {
            4 | (crate::midi::bend_bits(semitones, range) << 8)
        }
        Message::Control {
            controller: MOD_WHEEL,
            value,
        } => 5 | ((value as u32 & 0x7F) << 16),
        Message::ChannelPressure { value } => 6 | ((value as u32 & 0x7F) << 16),
        // ⚠ Everything else — other control changes, program changes — is
        // not played and does not belong in this queue. It is refused at
        // `push` rather than packed to a tag nothing reads.
        _ => 0,
    }
}

/// The inverse of [`pack`], or `None` for an empty slot.
pub(crate) fn unpack(word: u32) -> Option<Message> {
    let note = ((word >> 8) & 0x7F) as u8;
    let velocity = ((word >> 16) & 0x7F) as u8;
    match word & 0xFF {
        1 => Some(Message::NoteOn { note, velocity }),
        2 => Some(Message::NoteOff { note, velocity }),
        3 => Some(Message::Control {
            controller: SUSTAIN,
            value: velocity,
        }),
        4 => Some(crate::midi::bend_from_bits(word >> 8)),
        5 => Some(Message::Control {
            controller: MOD_WHEEL,
            value: velocity,
        }),
        6 => Some(Message::ChannelPressure { value: velocity }),
        _ => None,
    }
}

/// ⛔ **One door's waiting notes, for one channel.**
///
/// ⚠ **Single-consumer, and single-producer by construction**: one lane per
/// [`Door`], so the UI thread and `midir`'s thread never share a ring — and a
/// push still takes [`Self::producing`], so a door whose thread changes (a port
/// closed and its release sent from the closing thread) cannot tear it either.
/// The audio thread is the only reader, and it never takes the guard.
#[derive(Debug)]
struct Queue {
    /// Packed events. ⚠ `AtomicU32` rather than `unsafe`, exactly as
    /// [`crate::record::SampleRing`] is, and for the same stated reason.
    slots: Box<[AtomicU32]>,
    /// Where the next push goes.
    head: AtomicUsize,
    /// Where the next drain reads. ⛔ **Written by the reader and nobody else.**
    tail: AtomicUsize,
    /// ⛔ **Where a clear asked the reader to skip to** — a `head` a producer
    /// saw. The reader moves `tail` there itself at its next drain, so a clear
    /// can never race the reader's own store of `tail`. See the module header.
    skip: AtomicUsize,
    /// ⛔ **Held for the length of one push**, by producers only.
    producing: AtomicBool,
    /// ⛔ How many have been lost for want of room, ever.
    dropped: AtomicU32,
}

/// ⛔ **The producer guard** — taken for one push and let go on drop.
///
/// ⚠ **Producers only.** The audio thread never takes it, so it cannot make the
/// callback wait. A producer that finds it held spins briefly and then yields:
/// the holder is another producer in the middle of a handful of stores.
struct Producing<'a>(&'a AtomicBool);

impl<'a> Producing<'a> {
    /// Waits for the guard and takes it.
    fn take(flag: &'a AtomicBool) -> Self {
        let mut spins = 0_u32;
        while flag
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            wait(&mut spins);
        }
        Self(flag)
    }
}

impl Drop for Producing<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl Queue {
    /// An empty queue.
    fn new() -> Self {
        Self {
            slots: (0..MAX_PENDING).map(|_| AtomicU32::new(0)).collect(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            skip: AtomicUsize::new(0),
            producing: AtomicBool::new(false),
            dropped: AtomicU32::new(0),
        }
    }

    /// Puts one packed word in. Off the audio thread.
    fn push(&self, word: u32) -> bool {
        let _held = Producing::take(&self.producing);
        let head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);
        if head.wrapping_sub(tail) >= MAX_PENDING {
            self.dropped.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        self.slots[head % MAX_PENDING].store(word, Ordering::Relaxed);
        self.head.store(head.wrapping_add(1), Ordering::Release);
        true
    }

    /// Takes what is waiting into `out`. ⛔ The audio thread; allocates nothing.
    fn drain(&self, out: &mut [Message]) -> usize {
        let (written, tail) = self.read(out);
        self.tail.store(tail, Ordering::Release);
        written
    }

    /// ⚠ **The first half of a drain**: what is waiting, copied into `out`,
    /// and where the reader got to — without storing it. Split from
    /// [`Self::drain`] so a test can put a clear exactly between the read and
    /// the store, which is the interleaving the old clear lost.
    fn read(&self, out: &mut [Message]) -> (usize, usize) {
        let head = self.head.load(Ordering::Acquire);
        let mut tail = self.tail.load(Ordering::Relaxed);
        // ⛔ **A clear is honoured here, by the reader.** Only when it lies
        // ahead of `tail` and not past `head`: a `skip` the reader has already
        // passed wraps to an enormous distance and is ignored.
        let skip = self.skip.load(Ordering::Acquire);
        let ahead = skip.wrapping_sub(tail);
        if ahead != 0 && ahead <= head.wrapping_sub(tail) {
            tail = skip;
        }
        let mut written = 0;
        while tail != head && written < out.len() {
            let word = self.slots[tail % MAX_PENDING].load(Ordering::Relaxed);
            if let Some(message) = unpack(word) {
                out[written] = message;
                written += 1;
            }
            tail = tail.wrapping_add(1);
        }
        (written, tail)
    }

    /// Asks the reader to forget everything pushed so far.
    fn clear(&self) {
        self.skip
            .store(self.head.load(Ordering::Acquire), Ordering::Release);
    }
}

/// ⛔ **Every channel's live notes.**
#[derive(Debug)]
pub struct LiveNotes {
    /// [`Door::COUNT`] lanes per mixer channel, channel-major.
    lanes: Box<[Queue]>,
    /// How many channels.
    channels: usize,
}

impl LiveNotes {
    /// Room for `channels` strips.
    #[must_use]
    pub fn new(channels: usize) -> Self {
        let channels = channels.max(1);
        Self {
            lanes: (0..channels * Door::COUNT).map(|_| Queue::new()).collect(),
            channels,
        }
    }

    /// How many channels it covers.
    #[must_use]
    pub fn len(&self) -> usize {
        self.channels
    }

    /// Whether it covers none. ⚠ Never true — there is always at least one.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.channels == 0
    }

    /// One door's lane of one channel, or `None` for a channel it does not
    /// have. ⚠ Checked before multiplying, so no index can overflow.
    fn lane(&self, channel: usize, door: Door) -> Option<&Queue> {
        if channel >= self.channels {
            return None;
        }
        self.lanes.get(channel * Door::COUNT + door.lane())
    }

    /// ⛔ **Put a note in, through the screen's door.** Answers `false` when
    /// there was no room.
    ///
    /// ⚠ **The answer is not decoration.** A producer glissing can outrun a
    /// block; a caller that ignored this would lose notes with nothing to show
    /// for it. Called off the audio thread.
    pub fn push(&self, channel: usize, message: Message) -> bool {
        self.push_from(Door::Screen, channel, message)
    }

    /// ⛔ **Put a note in through a given door.** See [`Self::push`].
    ///
    /// ⛔ **`channel` is a LANE — the channel's POSITION in the mixer**, which
    /// is what the graph drains by. It is never a `ChannelId`: ask
    /// [`Target::lane_of`] for the lane, which is what both keyboards and the
    /// piano roll's audition do. H2 item 1.
    pub fn push_from(&self, door: Door, channel: usize, message: Message) -> bool {
        let word = pack(message);
        if word == 0 {
            // ⚠ Not a note. Refused rather than queued as something the reader
            // would have to skip.
            return false;
        }
        self.lane(channel, door)
            .is_some_and(|queue| queue.push(word))
    }

    /// ⛔ **Take everything waiting for one channel, from every door.** The
    /// audio thread's call.
    ///
    /// ⚠ Writes into a caller's buffer and allocates nothing. Answers how many
    /// were written; anything past `out`'s length waits for the next block
    /// rather than being lost.
    pub fn drain(&self, channel: usize, out: &mut [Message]) -> usize {
        let mut written = 0;
        for door in Door::ALL {
            let Some(queue) = self.lane(channel, door) else {
                return 0;
            };
            let room = out.get_mut(written..).unwrap_or_default();
            written += queue.drain(room);
        }
        written
    }

    /// ⛔ How many notes have been lost for want of room, ever, by every door.
    #[must_use]
    pub fn dropped(&self, channel: usize) -> u32 {
        Door::ALL
            .iter()
            .filter_map(|&door| self.lane(channel, door))
            .map(|queue| queue.dropped.load(Ordering::Relaxed))
            .fold(0, u32::saturating_add)
    }

    /// ⛔ **Forget everything waiting**, on every channel, from every door.
    ///
    /// ⚠ For a transport stop or a panic: notes already queued are gestures the
    /// producer has since abandoned, and sounding them after the stop is the
    /// stuck note this whole path has to avoid.
    pub fn clear(&self) {
        for queue in &self.lanes {
            queue.clear();
        }
    }

    /// ⛔ **Forget everything one door has waiting**, and nothing the other has.
    ///
    /// ⚠ The on-screen keyboard closing must not throw away a hardware
    /// keyboard's note-*off* queued in the same block — that is a stuck note
    /// caused by closing an unrelated panel.
    pub fn clear_door(&self, door: Door) {
        for channel in 0..self.channels {
            if let Some(queue) = self.lane(channel, door) {
                queue.clear();
            }
        }
    }
}

impl Default for LiveNotes {
    fn default() -> Self {
        Self::new(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_goes_in_and_comes_out_intact() {
        let live = LiveNotes::new(2);
        assert!(live.push(
            0,
            Message::NoteOn {
                note: 60,
                velocity: 100
            }
        ));
        assert!(live.push(
            0,
            Message::NoteOff {
                note: 60,
                velocity: 0
            }
        ));

        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 8];
        assert_eq!(live.drain(0, &mut out), 2);
        assert_eq!(
            out[0],
            Message::NoteOn {
                note: 60,
                velocity: 100
            }
        );
        assert_eq!(
            out[1],
            Message::NoteOff {
                note: 60,
                velocity: 0
            }
        );
    }

    #[test]
    fn a_channel_only_hears_its_own() {
        // ⚠ The failure this catches is a queue shared across strips, which
        // sounds every armed instrument at once.
        let live = LiveNotes::new(3);
        live.push(
            2,
            Message::NoteOn {
                note: 64,
                velocity: 90,
            },
        );

        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 8];
        assert_eq!(live.drain(0, &mut out), 0);
        assert_eq!(live.drain(1, &mut out), 0);
        assert_eq!(live.drain(2, &mut out), 1);
        assert_eq!(
            out[0],
            Message::NoteOn {
                note: 64,
                velocity: 90
            }
        );
    }

    #[test]
    fn draining_twice_does_not_sound_a_note_twice() {
        let live = LiveNotes::new(1);
        live.push(
            0,
            Message::NoteOn {
                note: 60,
                velocity: 100,
            },
        );
        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 8];
        assert_eq!(live.drain(0, &mut out), 1);
        assert_eq!(live.drain(0, &mut out), 0, "the note sounded twice");
    }

    #[test]
    fn what_does_not_fit_this_block_waits_for_the_next() {
        // ⚠ Not dropped: a chord larger than the scratch is ordinary, and the
        // rest of it belongs three milliseconds later rather than nowhere.
        let live = LiveNotes::new(1);
        for note in 60..68_u8 {
            live.push(0, Message::NoteOn { note, velocity: 80 });
        }
        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 3];
        assert_eq!(live.drain(0, &mut out), 3);
        assert_eq!(live.drain(0, &mut out), 3);
        assert_eq!(live.drain(0, &mut out), 2);
        assert_eq!(live.drain(0, &mut out), 0);
        assert_eq!(live.dropped(0), 0, "nothing should have been dropped");
    }

    #[test]
    fn a_full_queue_counts_what_it_loses_rather_than_hiding_it() {
        // ⛔ A producer glissing can outrun a block. Losing notes silently is
        // the one failure they cannot diagnose.
        let live = LiveNotes::new(1);
        for index in 0..MAX_PENDING {
            #[allow(clippy::cast_possible_truncation)]
            let note = (index % 128) as u8;
            assert!(live.push(0, Message::NoteOn { note, velocity: 80 }));
        }
        assert!(!live.push(
            0,
            Message::NoteOn {
                note: 60,
                velocity: 80
            }
        ));
        assert_eq!(live.dropped(0), 1);
    }

    #[test]
    fn a_message_that_is_not_a_note_is_refused_rather_than_queued() {
        // ⚠ A control change is not a note. Packing it to a tag nothing reads
        // would put an event in the queue that the drain has to skip, which is
        // a reader that can be wrong. ⚠ The mod wheel and the pedal's lift are
        // the controllers that ARE carried; 74 is not.
        let live = LiveNotes::new(1);
        assert!(!live.push(
            0,
            Message::Control {
                controller: 74,
                value: 64
            }
        ));
        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 4];
        assert_eq!(live.drain(0, &mut out), 0);
    }

    #[test]
    fn the_sustain_pedal_is_queued_and_read_back_as_it_was() {
        // ⛔ The one controller a note queue carries: the door passes the
        // pedal's lift on, after the releases it made, so a piano that rings a
        // released note out is damped (`NoteMessage::ChangePedal`).
        let live = LiveNotes::new(1);
        let lifted = Message::Control {
            controller: 64,
            value: 0,
        };
        let released = Message::NoteOff {
            note: 60,
            velocity: 0,
        };
        assert!(live.push(0, released));
        assert!(live.push(0, lifted));
        let mut out = [Message::AllNotesOff; 4];
        let taken = live.drain(0, &mut out);
        assert_eq!(out[..taken], [released, lifted]);
    }

    /// ⛔⛔ **THE TRACK'S WHEELS ARE QUEUED AND READ BACK AS THEY WERE, IN
    /// ORDER WITH THE NOTES** — TASK-381. Before it, a bend, the mod wheel and
    /// channel pressure were refused here, so nothing a keyboard's wheels did
    /// could reach an instrument.
    #[test]
    fn the_wheels_are_queued_and_read_back_as_they_were() {
        let live = LiveNotes::new(1);
        let played = [
            Message::PitchBend {
                semitones: 1.5,
                range: 2,
            },
            Message::NoteOn {
                note: 60,
                velocity: 100,
            },
            Message::Control {
                controller: MOD_WHEEL,
                value: 127,
            },
            Message::ChannelPressure { value: 90 },
            Message::PitchBend {
                semitones: -12.0,
                range: 12,
            },
        ];
        for message in played {
            assert!(
                live.push_from(Door::Port, 0, message),
                "{message:?} refused"
            );
        }
        let mut out = [Message::AllNotesOff; 8];
        let taken = live.drain(0, &mut out);
        assert_eq!(out[..taken], played);
    }

    #[test]
    fn clearing_forgets_what_was_waiting() {
        // ⚠ A transport stop: queued notes are gestures the producer has since
        // abandoned, and sounding them afterwards is a stuck note.
        let live = LiveNotes::new(2);
        live.push(
            0,
            Message::NoteOn {
                note: 60,
                velocity: 100,
            },
        );
        live.push(
            1,
            Message::NoteOn {
                note: 62,
                velocity: 100,
            },
        );
        live.clear();
        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 8];
        assert_eq!(live.drain(0, &mut out), 0);
        assert_eq!(live.drain(1, &mut out), 0);
    }

    /// ⛔⛔ **TWO THREADS PUSHING AT ONCE LOSE NOTHING.**
    ///
    /// ▶ A hardware port pushes from `midir`'s thread while the virtual keyboard
    /// pushes from the UI thread. On a single-producer ring both read the same
    /// `head`, write the same slot and publish the same `head + 1`: two pushes
    /// answer `true` and one note is gone. ⚠ A lost note-*off* is a stuck note.
    /// Both producers here use plain `push`, so this is the old queue's own
    /// contract being tested, not the new door API.
    ///
    /// ⛔ **With a deadline** (H2, weak test): a guard that never let go, or a
    /// push that never succeeded, used to HANG this test rather than fail it —
    /// and a hung gate reads as a slow machine, not a defect.
    #[test]
    fn two_threads_pushing_at_once_lose_nothing() {
        use std::sync::Arc;
        use std::time::{Duration, Instant};

        const EACH: usize = 50_000;
        let deadline = Instant::now() + Duration::from_secs(30);
        let live = Arc::new(LiveNotes::new(1));
        let done = Arc::new(AtomicUsize::new(0));
        // ⚠ Set on a timeout, so a producer retrying a full queue gives up
        // rather than outliving the test.
        let abandon = Arc::new(AtomicBool::new(false));
        let producers: Vec<_> = (0..2_u8)
            .map(|index| {
                let live = Arc::clone(&live);
                let done = Arc::clone(&done);
                let abandon = Arc::clone(&abandon);
                std::thread::spawn(move || {
                    for count in 0..EACH {
                        #[allow(clippy::cast_possible_truncation)]
                        let note = (count % 128) as u8;
                        let message = Message::NoteOn {
                            note,
                            velocity: 1 + index,
                        };
                        // ⚠ Retried when full, so every note is eventually
                        // accepted and the only way to come up short is a tear.
                        while !live.push(0, message) {
                            if abandon.load(Ordering::Relaxed) {
                                return;
                            }
                            std::thread::yield_now();
                        }
                    }
                    done.fetch_add(1, Ordering::Release);
                })
            })
            .collect();

        let mut received = 0;
        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 64];
        loop {
            // ⚠ Read BEFORE draining: a drain that finds nothing after both
            // producers said they were done has seen every push they made.
            let finished = done.load(Ordering::Acquire) == 2;
            let taken = live.drain(0, &mut out);
            received += taken;
            if finished && taken == 0 {
                break;
            }
            if Instant::now() > deadline {
                abandon.store(true, Ordering::Relaxed);
                // ⚠ Not joined: a producer wedged in the guard would hang the
                // join exactly as the loop used to.
                panic!(
                    "⛔ two producers did not finish within 30 s ({received} of {} \
                     received) — a push or the producer guard is stuck",
                    2 * EACH
                );
            }
        }
        for producer in producers {
            assert!(producer.join().is_ok(), "a producer panicked");
        }
        assert_eq!(
            received,
            2 * EACH,
            "⛔ notes were lost when two doors pushed into one channel at once"
        );
    }

    /// ⛔ **Both doors arrive in one drain**, on the channel they were sent to.
    #[test]
    fn both_doors_arrive_in_one_drain() {
        let live = LiveNotes::new(2);
        assert!(live.push_from(
            Door::Screen,
            1,
            Message::NoteOn {
                note: 60,
                velocity: 90
            }
        ));
        assert!(live.push_from(
            Door::Port,
            1,
            Message::NoteOn {
                note: 64,
                velocity: 91
            }
        ));
        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 8];
        assert_eq!(live.drain(0, &mut out), 0, "the other channel heard them");
        assert_eq!(live.drain(1, &mut out), 2);
        assert_eq!(
            out[..2],
            [
                Message::NoteOn {
                    note: 60,
                    velocity: 90
                },
                Message::NoteOn {
                    note: 64,
                    velocity: 91
                }
            ]
        );
    }

    /// ⛔⛔ **CLEARING ONE DOOR KEEPS THE OTHER DOOR'S NOTES.**
    ///
    /// ▶ The on-screen keyboard's all-off clears what it had queued. If that
    /// threw away a hardware keyboard's note-*off* waiting in the same block,
    /// closing an unrelated panel would hang a note on the controller.
    #[test]
    fn clearing_one_door_keeps_the_other_doors_notes() {
        let live = LiveNotes::new(1);
        live.push_from(
            Door::Screen,
            0,
            Message::NoteOn {
                note: 60,
                velocity: 100,
            },
        );
        live.push_from(
            Door::Port,
            0,
            Message::NoteOff {
                note: 48,
                velocity: 0,
            },
        );
        live.clear_door(Door::Screen);
        let mut out = [Message::NoteOn {
            note: 0,
            velocity: 1,
        }; 8];
        assert_eq!(
            live.drain(0, &mut out),
            1,
            "⛔ the port's note-off was cleared too"
        );
        assert_eq!(
            out[0],
            Message::NoteOff {
                note: 48,
                velocity: 0
            }
        );
    }

    /// ⛔ **A clear forgets what was pushed before it, and nothing after.**
    ///
    /// ⚠ The clear is applied by the reader at its next drain, so a note
    /// pushed between the clear and that drain must still sound — it is the
    /// release the all-off sends straight after clearing.
    #[test]
    fn a_clear_forgets_only_what_came_before_it() {
        let live = LiveNotes::new(1);
        for note in 60..64_u8 {
            live.push(0, Message::NoteOn { note, velocity: 80 });
        }
        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 1];
        // ⚠ Part-way through: the reader's `tail` is not where the clear saw
        // `head`.
        assert_eq!(live.drain(0, &mut out), 1);
        live.clear();
        live.push(
            0,
            Message::NoteOff {
                note: 61,
                velocity: 0,
            },
        );
        let mut rest = [Message::NoteOn {
            note: 0,
            velocity: 1,
        }; 8];
        assert_eq!(live.drain(0, &mut rest), 1);
        assert_eq!(
            rest[0],
            Message::NoteOff {
                note: 61,
                velocity: 0
            }
        );
        // ⚠ And a clear the reader has already passed is not honoured again.
        live.push(
            0,
            Message::NoteOn {
                note: 70,
                velocity: 70,
            },
        );
        assert_eq!(live.drain(0, &mut rest), 1);
    }

    /// ⚠ **The clear this module used to have**, written out: the PRODUCER
    /// stores the reader's own index. Kept only so the test below can show it
    /// reproduces that clear's defect — a test that passes against both would
    /// prove nothing, which is what the one above did.
    fn the_old_clear(queue: &Queue) {
        queue
            .tail
            .store(queue.head.load(Ordering::Acquire), Ordering::Release);
    }

    /// ⛔⛔ **A CLEAR THAT LANDS IN THE MIDDLE OF A DRAIN IS NOT UNDONE BY IT.**
    ///
    /// ▶ H2 weak test: `a_clear_forgets_only_what_came_before_it` passes
    /// against the old clear too, because it never puts the clear where the
    /// old one broke — between the reader loading `tail` and storing it back.
    /// There the reader's store wrote its older `tail` over the clear, and the
    /// cleared notes played after all: a panic that sounded what it was meant
    /// to silence. ⚠ `Queue::read` is the first half of a drain, so the
    /// interleaving is exact rather than hoped for.
    #[test]
    fn a_clear_in_the_middle_of_a_drain_is_not_undone_by_it() {
        fn sounding_after(clear: fn(&Queue)) -> usize {
            let queue = Queue::new();
            for note in 60..64_u8 {
                assert!(queue.push(pack(Message::NoteOn { note, velocity: 80 })));
            }
            let mut one = [Message::AllNotesOff; 1];
            let (taken, reached) = queue.read(&mut one);
            assert_eq!(taken, 1);
            // ⛔ The clear, between the reader's load and its store.
            clear(&queue);
            queue.tail.store(reached, Ordering::Release);
            let mut rest = [Message::AllNotesOff; 8];
            queue.drain(&mut rest)
        }
        assert_eq!(
            sounding_after(the_old_clear),
            3,
            "the interleaving does not reproduce the old clear's defect, so it proves nothing"
        );
        assert_eq!(
            sounding_after(Queue::clear),
            0,
            "⛔ a clear landing mid-drain was undone by the drain's own store, and the cleared notes sounded"
        );
    }

    /// A mixer: the master, then `tracks` tracks that each carry a note stream
    /// — so each gets an instrument node, which is what drains a live lane.
    fn rack(tracks: usize) -> (Mixer, Vec<ChannelId>) {
        let mut mixer = Mixer::new();
        let ids = (0..tracks)
            .map(|index| {
                let id = mixer.add(crate::mixer::ChannelKind::Track, format!("T{index}"));
                if let Some(strip) = mixer.get_mut(id) {
                    strip.notes = u32::try_from(index).ok();
                }
                id
            })
            .collect();
        (mixer, ids)
    }

    /// ⛔ **Nothing armed until something is, and channel zero is a channel.**
    #[test]
    fn a_target_arms_a_channel_by_id_and_nowhere_is_none() {
        let target = Target::new(4);
        assert_eq!(target.armed(), None, "a fresh target points at a channel");
        target.arm(Some(ChannelId(7)));
        assert_eq!(target.armed(), Some(ChannelId(7)));
        target.arm(Some(ChannelId(0)));
        assert_eq!(
            target.armed(),
            Some(ChannelId(0)),
            "channel zero is a channel"
        );
        target.arm(None);
        assert_eq!(target.armed(), None);
    }

    /// ⛔⛔ **A NOTE GOES TO THE LANE THE ENGINE DRAINS, NOT TO THE CHANNEL'S ID.**
    ///
    /// ▶ H2 item 1. `sync_arm` wrote `ChannelId.0`; the graph drains by
    /// position. They agree only until a channel is removed — then every later
    /// channel's position drops by one and its id does not.
    #[test]
    fn a_channel_is_found_at_its_position_after_an_earlier_one_is_removed() {
        let (mut mixer, ids) = rack(3);
        let (first, last) = (ids[0], ids[2]);
        assert!(mixer.remove(first));
        let target = Target::new(8);
        target.follow(&mixer);
        assert_eq!(
            target.lane_of(last),
            mixer.index_of(last),
            "⛔ the lane is not the position the graph drains"
        );
        assert_eq!(target.lane_of(last), Some(2));
        assert_ne!(
            target.lane_of(last),
            usize::try_from(last.0).ok(),
            "the id and the position still agree, so this proves nothing"
        );
        assert_eq!(target.lane_of(first), None, "a removed channel has a lane");
    }

    /// ⛔ **Ids past the queue's capacity are still routed** — only POSITIONS
    /// are bounded. ▶ Once ids passed `MAX_METER_CHANNELS`, every push was
    /// refused for a session that had merely added and removed enough tracks.
    #[test]
    fn a_channel_whose_id_is_past_the_capacity_is_still_routed() {
        let (mut mixer, ids) = rack(12);
        for &id in &ids[..11] {
            assert!(mixer.remove(id));
        }
        let kept = ids[11];
        let target = Target::new(4);
        target.follow(&mixer);
        assert!(
            kept.0 >= 4,
            "the id is inside the capacity, so this proves nothing"
        );
        assert_eq!(target.lane_of(kept), Some(1));
    }

    /// ⛔⛔ **A CHANNEL NO INSTRUMENT DRAINS HAS NO LANE** — H2 item 6.
    ///
    /// ▶ Notes sent to one piled up (up to [`MAX_PENDING`]) and played all at
    /// once, at frame zero, whenever something started draining that lane.
    #[test]
    fn a_channel_no_instrument_drains_has_no_lane() {
        let (mut mixer, ids) = rack(1);
        let group = mixer.add(crate::mixer::ChannelKind::Group, "Bus");
        let target = Target::new(8);
        target.follow(&mixer);
        assert_eq!(
            target.lane_of(mixer.master()),
            None,
            "the master has a lane"
        );
        assert_eq!(target.lane_of(group), None, "a group has a lane");
        assert_eq!(target.lane_of(ids[0]), Some(1));
        assert_eq!(target.lane_of(ChannelId(u32::MAX)), None);
        // ⚠ And a table smaller than the rack answers nothing past its end
        // rather than a lane the queue would refuse.
        let small = Target::new(1);
        small.follow(&mixer);
        assert_eq!(small.lane_of(ids[0]), None);
    }

    /// ⛔⛔ **A READER NEVER SEES A CHANNEL AT NO LANE WHILE THE TABLE IS
    /// REWRITTEN.**
    ///
    /// ▶ `follow` stores the lanes one by one. Between the store that moves a
    /// channel off its old lane and the one that puts it on its new lane, an
    /// unguarded reader finds it NOWHERE — and a note-off refused there is a
    /// stuck note. The sequence lock makes such a reader read again.
    #[test]
    fn a_reader_never_sees_a_half_rewritten_table() {
        use std::time::{Duration, Instant};

        /// How many reads must overlap the rewriting before the writer stops.
        ///
        /// ⚠ **The writer used to stop after a fixed 20,000 rewrites**, and on
        /// GitHub's loaded Linux runner (2026-09-30) it finished all of them
        /// before the reader's loop ran once: "the reader never read". It now
        /// rewrites until the reader has read this many times, so the race this
        /// guards is run on every machine, however the threads are scheduled.
        const OVERLAPPING_READS: u32 = 20_000;

        let (before, ids) = rack(3);
        let watched = ids[2];
        let mut after = before.clone();
        assert!(after.remove(ids[0]));
        let target = Target::new(8);
        target.follow(&before);
        let stop = AtomicBool::new(false);
        let reads = AtomicU32::new(0);
        let deadline = Instant::now() + Duration::from_secs(30);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let mut removed = true;
                while reads.load(Ordering::Acquire) < OVERLAPPING_READS
                    && !stop.load(Ordering::Acquire)
                    && Instant::now() < deadline
                {
                    target.follow(if removed { &after } else { &before });
                    removed = !removed;
                }
                stop.store(true, Ordering::Release);
            });
            while !stop.load(Ordering::Acquire) {
                match target.lane_of(watched) {
                    Some(3 | 2) => {}
                    other => {
                        stop.store(true, Ordering::Release);
                        panic!("⛔ a reader found the channel at {other:?} mid-rewrite");
                    }
                }
                reads.fetch_add(1, Ordering::Release);
                assert!(Instant::now() < deadline, "the rewrite never finished");
            }
        });
        let reads = reads.into_inner();
        assert!(
            reads >= OVERLAPPING_READS,
            "only {reads} reads overlapped the rewriting"
        );
    }

    #[test]
    fn a_channel_it_does_not_have_is_ignored_rather_than_panicking() {
        // ⚠ It arrives from the seam, which reads a channel index from a
        // projection that may have changed since. A panic here is on the audio
        // thread's side of the seam.
        let live = LiveNotes::new(1);
        assert!(!live.push(
            9,
            Message::NoteOn {
                note: 60,
                velocity: 100
            }
        ));
        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 4];
        assert_eq!(live.drain(9, &mut out), 0);
        assert_eq!(live.dropped(9), 0);
        // ⚠ And a channel so large that `channel × lanes` would overflow.
        assert!(!live.push_from(
            Door::Port,
            usize::MAX,
            Message::NoteOn {
                note: 60,
                velocity: 100
            }
        ));
        assert_eq!(live.drain(usize::MAX, &mut out), 0);
    }
}
