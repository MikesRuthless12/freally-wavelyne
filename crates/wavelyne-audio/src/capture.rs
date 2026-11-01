//! ⛔⛔ **THE NOTES AN ARMED TRACK IS HEARING, ON THEIR WAY TO A CLIP.**
//!
//! TASK-089. ▶ **The last stage of a pipeline that had none.** A plugin emits
//! notes; `wavelyne-host` drains them; `proto` carries them back; `hosting.rs`
//! translates them; `mixer::Channel::notes_from` routes them to a track. And
//! until this file existed there was **no way to keep them** — a producer could
//! hear an arpeggiator through their own instrument and had nothing to edit
//! afterwards.
//!
//! ⚠ **Wavelyne has never recorded MIDI at all.** `record::SampleRing` is audio,
//! and `live::LiveNotes` runs the other way — a producer's keyboard *into* the
//! engine. This is the first path out of it.
//!
//! # The shape, and why it is this shape
//!
//! ⛔ **Single-producer, single-consumer, lock-free, allocation-free.** The
//! audio thread writes; the seam drains on Stop. Exactly
//! [`crate::live::LiveNotes`]'s arrangement read backwards, and it uses atomics
//! rather than `unsafe` for the reason `record::SampleRing` states.
//!
//! ⛔ **A note carries WHERE IT WAS, in subticks.** A ring of bare messages
//! would put every note of a take at the same instant: the block a note arrives
//! in is 128 to 8192 frames wide, and a bar is not. The position is computed
//! once, on the audio thread, from the span the block covers — which is the same
//! conversion `NodeKind::Instrument` already does in the other direction.
//!
//! ⚠ **Dropped notes are COUNTED, never hidden.** A take that quietly lost a
//! chord is a defect a producer finds a week later and cannot describe — the
//! rule `note_overflows` and `SampleRing::dropped` both already follow.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

use crate::midi::Message;

/// ⛔ **How many notes one take can hold.**
///
/// ⚠ **Sixteen thousand**, which is a dense four-minute performance and about
/// 200 kB. ⛔ Bounded rather than growable because the writer is the audio
/// thread: a `Vec` that reallocated mid-take would call the allocator inside the
/// callback, which is the one thing this crate may never do.
pub const MAX_CAPTURED: usize = 16_384;

/// ⛔ **One note, and where it happened.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CapturedNote {
    /// Where it fell on the timeline, in subticks.
    pub at_subtick: u64,
    /// What it was.
    pub message: Message,
}

/// ⛔⛔ **THE ENCODING IS `live`'s, NOT A SECOND COPY.**
///
/// ▶ **This file arrived with a character-for-character duplicate** of
/// `live::pack` and `live::unpack` — 21 lines, same tags, same shifts — which
/// would have been the **third** encoding of `Message` in one crate. `midi.rs`
/// already says why that is wrong: *"one encoding, so an instrument has one
/// input rather than two that can disagree."* ⚠ Found by `/simplify`.
use crate::live::{pack, unpack};

/// One slot: a position and a packed message.
#[derive(Debug)]
struct Slot {
    /// Where the note fell, in subticks.
    at: AtomicU64,
    /// The packed message. ⛔ **Written LAST and read FIRST**, so a reader that
    /// sees a message is guaranteed to see the position that goes with it.
    word: AtomicU32,
}

/// ⛔⛔ **WHAT THE ARMED TRACK HEARD, WAITING TO BECOME A CLIP.**
///
/// ⚠ **One ring, not one per channel**, because exactly one track is armed —
/// the same rule `record::Arm` already states, and the same reason
/// `ChannelStrip::armed`'s note gives. When many-armed-tracks arrives (TASK-059's
/// territory) this becomes a bank, exactly as `LiveNotes` is.
#[derive(Debug)]
pub struct NoteCapture {
    /// The waiting notes.
    slots: Box<[Slot]>,
    /// Where the next push goes. ⛔ The audio thread's.
    head: AtomicUsize,
    /// Where the next drain reads. ⛔ The seam's.
    tail: AtomicUsize,
    /// ⛔ How many have been lost for want of room, ever.
    dropped: AtomicU32,
}

impl Default for NoteCapture {
    fn default() -> Self {
        Self::new()
    }
}

impl NoteCapture {
    /// An empty capture. ⛔ Off the audio thread — this allocates.
    #[must_use]
    pub fn new() -> Self {
        Self {
            slots: (0..MAX_CAPTURED)
                .map(|_| Slot {
                    at: AtomicU64::new(0),
                    word: AtomicU32::new(0),
                })
                .collect(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            dropped: AtomicU32::new(0),
        }
    }

    /// ⛔ **Keep one note.** The audio thread's call. Answers `false` when there
    /// was no room.
    ///
    /// ⚠ **The answer is not decoration** — see [`Self::dropped`].
    pub fn push(&self, note: CapturedNote) -> bool {
        // ⛔ **The track's wheels are not a take's** (TASK-381): `live::pack`
        // carries them for the live queue, and a clip has no lane to put a
        // bend in, so they are refused here by name rather than recorded as
        // notes nothing can read back.
        if matches!(
            note.message,
            Message::PitchBend { .. }
                | Message::ChannelPressure { .. }
                | Message::Control {
                    controller: crate::live::MOD_WHEEL,
                    ..
                }
        ) {
            return false;
        }
        let word = pack(note.message);
        if word == 0 {
            // ⚠ Not a note. Refused rather than stored as a tag the drain would
            // have to skip.
            return false;
        }
        let head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);
        if head.wrapping_sub(tail) >= MAX_CAPTURED {
            self.dropped.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        let slot = &self.slots[head % MAX_CAPTURED];
        // ⛔ **Position first, message second.** The message is what the reader
        // tests, so writing it last is what makes a visible message imply a
        // written position.
        slot.at.store(note.at_subtick, Ordering::Relaxed);
        slot.word.store(word, Ordering::Release);
        self.head.store(head.wrapping_add(1), Ordering::Release);
        true
    }

    /// ⛔ **Take everything waiting.** The seam's call, on Stop.
    ///
    /// ⚠ Allocates its answer, which is correct here: this runs on the thread
    /// that is about to build a clip and commit an `Operation`.
    #[must_use]
    pub fn drain(&self) -> Vec<CapturedNote> {
        let head = self.head.load(Ordering::Acquire);
        let mut tail = self.tail.load(Ordering::Relaxed);
        let mut out = Vec::with_capacity(head.wrapping_sub(tail));
        while tail != head {
            let slot = &self.slots[tail % MAX_CAPTURED];
            let word = slot.word.load(Ordering::Acquire);
            if let Some(message) = unpack(word) {
                out.push(CapturedNote {
                    at_subtick: slot.at.load(Ordering::Relaxed),
                    message,
                });
            }
            tail = tail.wrapping_add(1);
        }
        self.tail.store(tail, Ordering::Release);
        out
    }

    /// ⛔ How many have been lost for want of room, ever.
    ///
    /// ⚠ **Never reset by [`Self::clear`].** A counter that resets each take can
    /// only ever report "none this take", which is the answer on every take
    /// including the ones that lost something.
    #[must_use]
    pub fn dropped(&self) -> u32 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// ⛔ **Forget everything waiting.**
    ///
    /// ⚠ Called when a take OPENS, not when it closes: a producer who rolled the
    /// transport before pressing Record has notes in here that belong to no
    /// take, and starting one must not sweep them into it.
    pub fn clear(&self) {
        let head = self.head.load(Ordering::Acquire);
        self.tail.store(head, Ordering::Release);
    }
}

/// ⛔⛔ **THE NOTES A PUNCH KEEPS** — CRPA10.
///
/// ▶ **The audio take keeps only the frames inside the punch; the MIDI take
/// kept every note of the pass.** The ones before the punch-in were then
/// measured from it with a saturating subtraction, so they all landed on the
/// take's first tick — a pile of notes on the downbeat that was never played
/// there, beside an audio take that is silent until the punch.
///
/// ⛔ **A note-on is kept only inside `[from, until)`**, the same half-open
/// rule `record::should_write` applies to frames. A note-off is kept from
/// `from` on and **moved back to `until`** when it came later, so a note held
/// across the punch-out ends where the take does. ⚠ A note-off whose note-on
/// was not kept is an orphan, and `notecapture::notes_from` drops orphans.
#[must_use]
pub fn punched(captured: Vec<CapturedNote>, from: u64, until: u64) -> Vec<CapturedNote> {
    captured
        .into_iter()
        .filter_map(|mut note| match note.message {
            Message::NoteOn { .. } => (from..until).contains(&note.at_subtick).then_some(note),
            _ if note.at_subtick < from => None,
            _ => {
                note.at_subtick = note.at_subtick.min(until);
                Some(note)
            }
        })
        .collect()
}

/// ⛔⛔ **THE NOTES A TAKE KEEPS** — CRPA10, and R1 (review item 11).
///
/// `from` is where the take begins — the record point, in subticks — and
/// `punch` the punch range, if one is in force.
///
/// ⛔ **A take without a punch is filtered too, from its start.** ▶ The engine
/// writes the whole span a count-in hands over in, so the capture keeps what
/// arrived at the top of that block — before the record point — and with no
/// punch nothing filtered it: `take_gesture` measured it from the record point
/// with a saturating subtraction, and a note from the count-in landed on the
/// take's first tick, where the audio take beside it is silent. ⚠ Everything
/// on and after the start is kept, and a note still held at Stop runs to Stop.
///
/// ⚠ **The hard cut, with no grace** — [`for_take_with_grace`] with a grace of
/// zero. ⛔ F1, final review of 2026-09-25: a take should go through
/// [`for_take_with_grace`], or the first note of a phrase played a few
/// milliseconds early is lost.
#[must_use]
pub fn for_take(
    captured: Vec<CapturedNote>,
    from: u64,
    punch: Option<(u64, u64)>,
) -> Vec<CapturedNote> {
    for_take_with_grace(captured, from, punch, 0)
}

/// ⛔ **The shortest grace [`grace`] allows, in milliseconds** — F1, final
/// review of 2026-09-25.
pub const GRACE_MS: u32 = 30;

/// ⛔⛔ **HOW EARLY A NOTE MAY BE AND STILL BELONG TO THE TAKE** — F1, final
/// review of 2026-09-25 (item 2), in subticks at `at_tick`.
///
/// ▶ One block or [`GRACE_MS`], whichever is longer. ⚠ A block, because a key
/// is heard at the top of the next block, so the timeline puts it up to a block
/// earlier than it was played; 30 ms, because a player anticipates the downbeat
/// by 10–20 ms as a matter of course. `0` when the rate is unknown.
#[must_use]
pub fn grace(
    tempo: &crate::transport::TempoMap,
    at_tick: u64,
    sample_rate: u32,
    block_frames: usize,
) -> u64 {
    if sample_rate == 0 {
        return 0;
    }
    let floor = (u64::from(sample_rate) * u64::from(GRACE_MS)).div_ceil(1_000);
    let frames = floor.max(block_frames as u64);
    let subticks = tempo.subticks_per_sample(at_tick, sample_rate) * frames as f64;
    // ⚠ Rounded up, so a note exactly one grace early is inside it.
    subticks.ceil() as u64
}

/// ⛔⛔ **THE NOTES A TAKE KEEPS, WITH A GRACE BEFORE ITS START** — F1, final
/// review of 2026-09-25 (item 2).
///
/// ▶ R1's cut at the record point (review item 11) dropped EVERY note-on
/// before it — and the first note of a phrase, played 10–20 ms ahead of the
/// downbeat as players do, vanished from the take. ⛔ With no punch, a note
/// struck up to `grace` subticks before `from` (see [`grace`]) is KEPT and
/// moved onto `from`, its note-off with it when that came early too; anything
/// earlier is still dropped. ⚠ How this sits with R1's count-in fix: that fix
/// stopped the count-in's notes piling onto the take's first tick. What is
/// kept now is only the grace just before the downbeat — the anticipation of
/// it — which lands ON the downbeat, where it was meant; a note from earlier in
/// the count-in is still not in the take.
///
/// ⚠ **A punch gets no grace.** A punch-in is a boundary the producer chose,
/// and what was played before it is exactly what they asked to keep out.
#[must_use]
pub fn for_take_with_grace(
    captured: Vec<CapturedNote>,
    from: u64,
    punch: Option<(u64, u64)>,
    grace: u64,
) -> Vec<CapturedNote> {
    match punch {
        Some((start, end)) => punched(captured, start.max(from), end),
        None => {
            let early = from.saturating_sub(grace);
            let moved = captured
                .into_iter()
                .map(|mut note| {
                    if (early..from).contains(&note.at_subtick) {
                        note.at_subtick = from;
                    }
                    note
                })
                .collect();
            punched(moved, from, u64::MAX)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔⛔ **R1 (review item 11) — A TAKE WITHOUT A PUNCH KEEPS NOTHING FROM
    /// THE COUNT-IN.**
    ///
    /// ▶ The engine writes the whole span a count-in hands over in, and with
    /// no punch the captured notes went into the take unfiltered — so anything
    /// played in the count-in's last block was measured from the record point
    /// with a saturating subtraction and landed on the take's first tick. The
    /// audio take beside it begins on the record point's own frame.
    #[test]
    fn a_take_without_a_punch_keeps_nothing_from_the_count_in() {
        let taken = for_take(
            vec![
                // In the count-in's last block, before the record point.
                CapturedNote {
                    at_subtick: 900,
                    message: on(60),
                },
                CapturedNote {
                    at_subtick: 950,
                    message: off(60),
                },
                // The take proper.
                CapturedNote {
                    at_subtick: 1_000,
                    message: on(64),
                },
                CapturedNote {
                    at_subtick: 1_500,
                    message: off(64),
                },
            ],
            1_000,
            None,
        );
        assert_eq!(
            taken.iter().map(|note| note.at_subtick).collect::<Vec<_>>(),
            vec![1_000, 1_500],
            "⛔ the count-in's notes went into the take: {taken:?}"
        );
    }

    fn off(note: u8) -> Message {
        Message::NoteOff { note, velocity: 0 }
    }

    /// ⛔⛔ **F1, final review of 2026-09-25 (item 2) — A NOTE PLAYED JUST AHEAD
    /// OF THE DOWNBEAT IS IN THE TAKE, ON THE DOWNBEAT; ONE FROM EARLIER IS
    /// NOT.**
    ///
    /// ▶ R1's hard cut at the record point dropped every note-on before it, so
    /// the first note of a phrase anticipated by 10–20 ms vanished from the
    /// take. ⚠ The negative half keeps R1's promise: a note from earlier in the
    /// count-in still never reaches the take.
    #[test]
    fn a_note_just_before_the_downbeat_lands_on_it_and_one_earlier_is_dropped() {
        let from = 1_000_000;
        let grace = 100_000;
        let at = |at_subtick: u64, message: Message| CapturedNote {
            at_subtick,
            message,
        };
        let taken = for_take_with_grace(
            vec![
                // From the count-in, before the grace: gone, on and off.
                at(850_000, on(60)),
                at(880_000, off(60)),
                // One subtick before the grace opens: gone.
                at(899_999, on(66)),
                // The grace's first subtick: kept.
                at(900_000, on(65)),
                // Anticipated and held into the take.
                at(950_000, on(62)),
                // Anticipated and released before the downbeat: both halves
                // land on it, and `notes_from` gives it its shortest length.
                at(960_000, on(63)),
                at(990_000, off(63)),
                // On the downbeat, and after it.
                at(1_000_000, on(64)),
                at(1_200_000, off(62)),
                at(1_300_000, off(64)),
            ],
            from,
            None,
            grace,
        );
        let ons: Vec<(u64, u8)> = taken
            .iter()
            .filter_map(|note| match note.message {
                Message::NoteOn { note: pitch, .. } => Some((note.at_subtick, pitch)),
                _ => None,
            })
            .collect();
        assert_eq!(
            ons,
            vec![
                (1_000_000, 65),
                (1_000_000, 62),
                (1_000_000, 63),
                (1_000_000, 64)
            ],
            "⛔ a note played just ahead of the downbeat was not put on it: {taken:?}"
        );
        assert!(
            taken.contains(&at(1_000_000, off(63))),
            "⛔ an anticipated note's early release was dropped, so it would run to Stop: {taken:?}"
        );
        assert!(
            taken.iter().all(|note| note.at_subtick >= from),
            "⛔ a note before the take survived: {taken:?}"
        );
        assert!(
            !taken
                .iter()
                .any(|note| matches!(note.message, Message::NoteOn { note: 60 | 66, .. })),
            "⛔ a note from before the grace reached the take: {taken:?}"
        );
    }

    /// ⛔ **A PUNCH GETS NO GRACE** — F1, final review of 2026-09-25 (item 2).
    /// A punch-in is a boundary the producer chose.
    #[test]
    fn a_punch_keeps_its_hard_edge_whatever_the_grace() {
        let taken = for_take_with_grace(
            vec![
                CapturedNote {
                    at_subtick: 990,
                    message: on(60),
                },
                CapturedNote {
                    at_subtick: 1_000,
                    message: on(62),
                },
            ],
            0,
            Some((1_000, 2_000)),
            500,
        );
        assert_eq!(
            taken.iter().map(|note| note.at_subtick).collect::<Vec<_>>(),
            vec![1_000],
            "⛔ a note before the punch-in was pulled into it: {taken:?}"
        );
    }

    /// ⛔ **THE GRACE IS A BLOCK OR 30 MS, WHICHEVER IS LONGER** — F1, final
    /// review of 2026-09-25 (item 2). ⚠ At 120 BPM and 48 kHz a frame is
    /// 2 621.44 subticks; 30 ms is 1 440 frames.
    #[test]
    fn the_grace_is_a_block_or_thirty_milliseconds_whichever_is_longer() {
        let tempo = crate::transport::TempoMap::new(120.0);
        // A 512-frame block is shorter than 30 ms: the 30 ms stands.
        assert_eq!(grace(&tempo, 0, 48_000, 512), 3_774_874);
        // A 4 096-frame block is longer: the block stands.
        assert_eq!(grace(&tempo, 0, 48_000, 4_096), 10_737_419);
        // ⚠ No rate, no grace — never a guess.
        assert_eq!(grace(&tempo, 0, 0, 512), 0);
    }

    /// ⛔⛔ **CRPA10: A PUNCH KEEPS ITS OWN NOTES, AS IT KEEPS ITS OWN AUDIO.**
    ///
    /// ▶ The audio take holds only the frames inside the punch, and the MIDI
    /// take recorded beside it held every note of the pass — and the ones
    /// before the punch-in were then measured from it with a saturating
    /// subtraction, so they all landed on the punch's first tick.
    #[test]
    fn a_punch_keeps_only_the_notes_inside_it() {
        let taken = punched(
            vec![
                // Played and released before the punch-in.
                CapturedNote {
                    at_subtick: 100,
                    message: on(60),
                },
                CapturedNote {
                    at_subtick: 200,
                    message: off(60),
                },
                // Held into the punch: its on is outside, so it is not part
                // of this take, and its off is an orphan.
                CapturedNote {
                    at_subtick: 900,
                    message: on(62),
                },
                // Inside.
                CapturedNote {
                    at_subtick: 1_000,
                    message: on(64),
                },
                CapturedNote {
                    at_subtick: 1_100,
                    message: off(62),
                },
                CapturedNote {
                    at_subtick: 1_200,
                    message: off(64),
                },
                // Struck inside, released after the punch-out: it closes AT
                // the punch-out, which is where the take stops.
                CapturedNote {
                    at_subtick: 1_500,
                    message: on(67),
                },
                CapturedNote {
                    at_subtick: 2_500,
                    message: off(67),
                },
                // Wholly after.
                CapturedNote {
                    at_subtick: 2_600,
                    message: on(69),
                },
            ],
            1_000,
            2_000,
        );
        let ons: Vec<(u64, u8)> = taken
            .iter()
            .filter_map(|note| match note.message {
                Message::NoteOn { note: pitch, .. } => Some((note.at_subtick, pitch)),
                _ => None,
            })
            .collect();
        assert_eq!(ons, vec![(1_000, 64), (1_500, 67)], "{taken:?}");
        assert!(
            taken
                .iter()
                .all(|note| (1_000..=2_000).contains(&note.at_subtick)),
            "a note outside the punch survived: {taken:?}"
        );
        assert!(
            taken.contains(&CapturedNote {
                at_subtick: 2_000,
                message: off(67)
            }),
            "a note held across the punch-out does not close at it: {taken:?}"
        );
    }

    fn on(note: u8) -> Message {
        Message::NoteOn {
            note,
            velocity: 100,
        }
    }

    #[test]
    fn a_note_comes_back_where_it_went_in() {
        let capture = NoteCapture::new();
        assert!(capture.push(CapturedNote {
            at_subtick: 4_800,
            message: on(60),
        }));

        let out = capture.drain();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].at_subtick, 4_800);
        assert_eq!(out[0].message, on(60));
    }

    /// ⛔ **THE POSITION IS THE POINT.**
    ///
    /// ⚠ A ring of bare messages would put every note of a take at the same
    /// instant — the block a note arrives in is up to 8192 frames wide and a bar
    /// is not.
    #[test]
    fn every_note_keeps_its_own_position() {
        let capture = NoteCapture::new();
        for (at, note) in [(0_u64, 60_u8), (960, 64), (1_920, 67)] {
            assert!(capture.push(CapturedNote {
                at_subtick: at,
                message: on(note),
            }));
        }
        let out = capture.drain();
        let positions: Vec<u64> = out.iter().map(|note| note.at_subtick).collect();
        assert_eq!(positions, vec![0, 960, 1_920]);
    }

    #[test]
    fn draining_twice_does_not_repeat_a_take() {
        let capture = NoteCapture::new();
        capture.push(CapturedNote {
            at_subtick: 0,
            message: on(60),
        });
        assert_eq!(capture.drain().len(), 1);
        assert!(capture.drain().is_empty());
    }

    /// ⛔ **A FULL RING REFUSES AND COUNTS**, and never overwrites a take's
    /// beginning with its end.
    #[test]
    fn a_full_capture_counts_what_it_refused() {
        let capture = NoteCapture::new();
        for _ in 0..MAX_CAPTURED {
            assert!(capture.push(CapturedNote {
                at_subtick: 0,
                message: on(60),
            }));
        }
        assert!(!capture.push(CapturedNote {
            at_subtick: 0,
            message: on(61),
        }));
        assert_eq!(capture.dropped(), 1);
        // ⛔ And the first note is still the first: a ring that overwrote would
        // silently keep the END of a take and throw away its beginning.
        assert_eq!(capture.drain().len(), MAX_CAPTURED);
    }

    /// ⚠ Control changes and pitch bend are not notes.
    #[test]
    fn something_that_is_not_a_note_is_refused_rather_than_stored() {
        let capture = NoteCapture::new();
        assert!(!capture.push(CapturedNote {
            at_subtick: 0,
            message: Message::PitchBend {
                semitones: 0.0,
                range: 2,
            },
        }));
        assert!(capture.drain().is_empty());
    }

    /// ⛔ **CLEARING IS FOR THE START OF A TAKE.**
    ///
    /// ⚠ A producer who rolled the transport before pressing Record has notes in
    /// here that belong to no take, and opening one must not sweep them in.
    #[test]
    fn clearing_drops_what_belonged_to_no_take() {
        let capture = NoteCapture::new();
        capture.push(CapturedNote {
            at_subtick: 0,
            message: on(60),
        });
        capture.clear();
        assert!(capture.drain().is_empty());
    }

    /// ⚠ The drop counter survives a clear, because a counter that resets each
    /// take can only ever report "none this take".
    #[test]
    fn the_drop_count_outlives_a_take() {
        let capture = NoteCapture::new();
        for _ in 0..=MAX_CAPTURED {
            capture.push(CapturedNote {
                at_subtick: 0,
                message: on(60),
            });
        }
        assert_eq!(capture.dropped(), 1);
        capture.clear();
        assert_eq!(capture.dropped(), 1);
    }
}
