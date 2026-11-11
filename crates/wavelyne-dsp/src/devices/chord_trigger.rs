//! ⛔⛔ **`Wavelyne Chord Trigger` — one key, a whole chord with its bass** (TASK-448, FR-138;
//! Freally Playmaker's plan, its FR-001–FR-007, read in that plan's own folder).
//!
//! ▶ For a player with one hand, or one finger: a key in the **chord zone** plays a full
//! chord, **voice-led** from the last (each new chord placed where it moves the fewest
//! semitones), with its **bass note** under it, **latched** if asked, **strummed** if asked.
//!
//! ## ⛔ The three zones
//!
//! - Under **Bass Split**: the bass zone — a key there is played as it is, so the other hand
//!   (or the same one) can walk its own line.
//! - From Bass Split to **Control Split**: the chord zone. In **Major Key** or **Minor Key** a
//!   key of the scale plays its own diatonic chord, built from the **Shape**'s stack (a triad,
//!   a seventh, a ninth, spread, drop-2, drop-3); a key off the scale, and every key in
//!   **Chromatic**, plays the Shape itself on that key.
//! - From Control Split up: the control zone, nothing sounded — its first five keys choose the
//!   inversion (Voice-Led, Root Position, 1st, 2nd, 3rd), the sixth turns the latch over, the
//!   seventh lets go of everything. ⚠ What a control key chooses lasts until the panel's
//!   control moves or the transport stops; it is the player's, not the project's.
//!
//! ## ⛔ The library
//!
//! Twenty-seven shapes are the device's ([`SHAPES`]); eight more are the producer's own — its
//! state ([`StockDevice::load_state`], a JSON list of names and semitones), chosen as *User 1*
//! to *User 8*.
//!
//! ## ⛔ Its presets, which are recipe lines
//!
//! Twelve, named in [`PRESETS`] and held by `its_presets_parse_and_are_what_they_say`.
//!
//! ⚠ **The access rules** (the plan's FR-040–FR-046) are a face's, not the DSP's. What is here
//! makes them possible: nothing is timing-critical — Latch turns a held chord into a pressed
//! one — and every choice is a control (a large target on the panel, reached by Tab and the
//! arrows like every control) or a key of the control zone. ▶ **The on-screen pads** (the face,
//! `src/components/devices/chordtrigger/`) are [`pads`]: each a chord-zone key, played by a
//! click, a key or a switch's scan through the on-screen keyboard's own door to the armed track
//! (`wavelyne_app::midiin::Keys`) — so a pad is that key, never a second way in.

use crate::device::{DeviceSpec, NoteMessage, NoteStream, Place, StockDevice, TimedNote};
use crate::devices::Params;

/// `Wavelyne Chord Trigger`'s control indices.
pub(crate) mod controls {
    /// Chromatic, Major Key or Minor Key.
    pub(crate) const MAP: usize = 0;
    /// The key's tonic.
    pub(crate) const ROOT: usize = 1;
    /// The shape, or one of the user's.
    pub(crate) const SHAPE: usize = 2;
    /// Voice-Led, Root Position, 1st, 2nd or 3rd.
    pub(crate) const INVERSION: usize = 3;
    /// Where the chords sit, a MIDI note.
    pub(crate) const REGISTER: usize = 4;
    /// Whether the bass note sounds.
    pub(crate) const BASS: usize = 5;
    /// The bass note's octave.
    pub(crate) const BASS_OCTAVE: usize = 6;
    /// Whether a chord holds after its key is let go.
    pub(crate) const LATCH: usize = 7;
    /// How long the strum takes, in milliseconds.
    pub(crate) const STRUM: usize = 8;
    /// Up, Down or Alternate.
    pub(crate) const DIRECTION: usize = 9;
    /// Where the chord zone starts.
    pub(crate) const BASS_SPLIT: usize = 10;
    /// Where the control zone starts.
    pub(crate) const CONTROL_SPLIT: usize = 11;
    /// How many controls it has.
    #[cfg(test)]
    pub(crate) const COUNT: usize = CONTROL_SPLIT + 1;
}

/// The most notes one chord can sound, its bass included.
const MAX_CHORD: usize = 7;
/// The shapes of the user's own library.
const USER_SHAPES: usize = 8;
/// How many strummed notes can wait to be heard.
const MAX_PENDING: usize = 64;

/// ⛔⛔ **THE TWENTY-SEVEN SHAPES** — semitones from the chord's root, in the Shape selector's
/// order. ⚠ Every one written here and each asserted by its interval set
/// (`every_shape_is_the_chord_it_names`); a drop voicing carries its dropped voice below the
/// root, as a guitarist plays it.
pub const SHAPES: [(&str, &[i8]); 27] = [
    ("Major", &[0, 4, 7]),
    ("Minor", &[0, 3, 7]),
    ("Diminished", &[0, 3, 6]),
    ("Augmented", &[0, 4, 8]),
    ("Sus2", &[0, 2, 7]),
    ("Sus4", &[0, 5, 7]),
    ("Power", &[0, 7, 12]),
    ("Major 6", &[0, 4, 7, 9]),
    ("Minor 6", &[0, 3, 7, 9]),
    ("Major 7", &[0, 4, 7, 11]),
    ("Minor 7", &[0, 3, 7, 10]),
    ("Dominant 7", &[0, 4, 7, 10]),
    ("Half-Diminished", &[0, 3, 6, 10]),
    ("Diminished 7", &[0, 3, 6, 9]),
    ("Minor-Major 7", &[0, 3, 7, 11]),
    ("Add 9", &[0, 4, 7, 14]),
    ("Major 9", &[0, 4, 7, 11, 14]),
    ("Minor 9", &[0, 3, 7, 10, 14]),
    ("Dominant 9", &[0, 4, 7, 10, 14]),
    ("Spread Major", &[0, 7, 16]),
    ("Spread Minor", &[0, 7, 15]),
    ("Major 7 Drop 2", &[-5, 0, 4, 11]),
    ("Minor 7 Drop 2", &[-5, 0, 3, 10]),
    ("Dominant 7 Drop 2", &[-5, 0, 4, 10]),
    ("Major 7 Drop 3", &[-8, 0, 7, 11]),
    ("Minor 7 Drop 3", &[-9, 0, 7, 10]),
    ("Dominant 7 Drop 3", &[-8, 0, 7, 10]),
];

/// The major scale, semitones from the tonic.
const MAJOR: [i8; 7] = [0, 2, 4, 5, 7, 9, 11];
/// The natural minor.
const MINOR: [i8; 7] = [0, 2, 3, 5, 7, 8, 10];

/// ⛔ **Where an interval sits in a stack of thirds**: the scale steps above the root and the
/// octave — so a shape's stack can be built from any degree of a key.
const fn steps_of(interval: i8) -> (i8, i8) {
    let octave = interval.div_euclid(12);
    let steps = match interval.rem_euclid(12) {
        0 => 0,
        1 | 2 => 1,
        3 | 4 => 2,
        5 => 3,
        6..=8 => 4,
        9 => 5,
        _ => 6,
    };
    (steps, octave)
}

/// ⛔ **A shape built on scale degree `degree` of `scale`**, in semitones from that degree.
fn diatonic(shape: &[i8], scale: &[i8; 7], degree: usize, out: &mut [i8; MAX_CHORD]) -> usize {
    let mut count = 0;
    for interval in shape.iter().take(MAX_CHORD) {
        let (steps, octave) = steps_of(*interval);
        #[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation)]
        let at = degree as i8 + steps;
        let pitch = scale[usize::try_from(at.rem_euclid(7)).unwrap_or(0)] + 12 * at.div_euclid(7)
            - scale[degree]
            + 12 * octave;
        out[count] = pitch;
        count += 1;
    }
    count
}

/// ⛔ **The user's library**: up to eight shapes, read whole or refused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UserShapes {
    /// Each one's semitones from the root, and how many.
    pub shapes: [([i8; MAX_CHORD - 1], usize); USER_SHAPES],
}

impl UserShapes {
    /// ⛔ **The state, read** — `{"version":1,"shapes":[{"name":"…","intervals":[0,4,7]}]}`.
    /// A shape of no notes, more than six, or one past three octaves either way refuses the
    /// whole state. ⚠ A slot left empty is `null` (TASK-448's editor), so the slots after it
    /// keep their places: *User 3* is the third entry whatever the first two hold.
    #[must_use]
    pub fn read(state: &[u8]) -> Option<Self> {
        Self::from_value(&serde_json::from_slice(state).ok()?)
    }

    /// ⛔ [`Self::read`] over a block already parsed — for a reader that keeps more of it (the
    /// face's library, `wavelyne_app::chordglide`, keeps the names), so it is parsed once.
    #[must_use]
    pub fn from_value(value: &serde_json::Value) -> Option<Self> {
        if value.get("version")?.as_u64()? != 1 {
            return None;
        }
        let shapes = value.get("shapes")?.as_array()?;
        if shapes.len() > USER_SHAPES {
            return None;
        }
        let mut library = Self::default();
        for (slot, shape) in shapes.iter().enumerate() {
            if shape.is_null() {
                continue;
            }
            let intervals = shape.get("intervals")?.as_array()?;
            if intervals.is_empty() || intervals.len() > MAX_CHORD - 1 {
                return None;
            }
            for (at, interval) in intervals.iter().enumerate() {
                let semitones = interval.as_i64()?;
                if !(-36..=36).contains(&semitones) {
                    return None;
                }
                library.shapes[slot].0[at] = i8::try_from(semitones).ok()?;
            }
            library.shapes[slot].1 = intervals.len();
        }
        Some(library)
    }
}

/// A strummed note waiting.
#[derive(Clone, Copy, Debug)]
struct Pending {
    /// How many frames into the future it is due, from this block's start.
    due: u64,
    /// What.
    message: NoteMessage,
}

/// `Wavelyne Chord Trigger`.
pub(crate) struct ChordTrigger {
    /// Its controls.
    params: Params,
    /// Samples per second.
    rate: f64,
    /// The user's library.
    user: UserShapes,
    /// The last chord voiced, low to high, for the voice leading.
    last: [u8; MAX_CHORD],
    /// How many of `last` are real.
    last_count: usize,
    /// ⛔ Per chord key held, the pitches it sounded — so its Off lets go of exactly them.
    sounded: [[u8; MAX_CHORD]; 128],
    /// How many of each.
    sounded_count: [u8; 128],
    /// ⛔ Per output pitch, how many keys are holding it.
    holders: [u8; 128],
    /// The key whose chord is latched now, if any.
    latched: Option<u8>,
    /// ⛔ The key of the chord pressed last — the only one whose release takes the latch.
    newest: Option<u8>,
    /// The inversion a control key chose, until the panel's moves.
    inversion_override: Option<usize>,
    /// The latch a control key turned over, until the panel's moves.
    latch_override: Option<bool>,
    /// Which way the last strum went, for Alternate.
    upward: bool,
    /// Strummed notes waiting.
    pending: [Pending; MAX_PENDING],
    /// How many.
    held: usize,
}

/// One chord, voiced: its pitches low to high.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Voicing {
    /// The pitches.
    pub(crate) notes: [u8; MAX_CHORD],
    /// How many.
    pub(crate) count: usize,
}

impl Voicing {
    /// The pitches.
    pub(crate) fn pitches(&self) -> &[u8] {
        &self.notes[..self.count]
    }
}

/// ⛔ **The fewest semitones from `previous` to `next`** — each new note to its nearest old one,
/// and each old one to its nearest new one, so a chord of three meeting a chord of four is
/// measured both ways.
#[must_use]
pub(crate) fn movement(previous: &[u8], next: &[u8]) -> u32 {
    if previous.is_empty() || next.is_empty() {
        return 0;
    }
    let nearest = |from: u8, among: &[u8]| {
        among
            .iter()
            .map(|to| u32::from(from.abs_diff(*to)))
            .min()
            .unwrap_or(0)
    };
    if previous.len() == next.len() {
        // ⚠ Equal sizes: the sorted pairing, which is the least total for sorted lists.
        return previous
            .iter()
            .zip(next)
            .map(|(a, b)| u32::from(a.abs_diff(*b)))
            .sum();
    }
    let forward: u32 = next.iter().map(|note| nearest(*note, previous)).sum();
    let back: u32 = previous.iter().map(|note| nearest(*note, next)).sum();
    forward.max(back)
}

/// ⛔⛔ **EVERY PLACING OF A CHORD** — each inversion of `intervals` on `root`, at every octave
/// that keeps it on the keyboard — into `out`; answers how many.
pub(crate) fn placings(root: i32, intervals: &[i8], out: &mut [Voicing; 64]) -> usize {
    let mut count = 0;
    let size = intervals.len().min(MAX_CHORD);
    for inversion in 0..size {
        for octave in -3..=3 {
            if count >= out.len() {
                return count;
            }
            let mut voicing = Voicing::default();
            let mut fits = true;
            for (at, interval) in intervals.iter().take(size).enumerate() {
                // ⚠ An inversion lifts the lowest `inversion` tones an octave.
                let lifted = if at < inversion { 12 } else { 0 };
                let pitch = root + i32::from(*interval) + lifted + 12 * octave;
                if !(0..=127).contains(&pitch) {
                    fits = false;
                    break;
                }
                voicing.notes[at] = u8::try_from(pitch).unwrap_or(0);
            }
            if !fits {
                continue;
            }
            voicing.count = size;
            voicing.notes[..size].sort_unstable();
            out[count] = voicing;
            count += 1;
        }
    }
    count
}

impl ChordTrigger {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            rate: 48_000.0,
            user: UserShapes::default(),
            last: [0; MAX_CHORD],
            last_count: 0,
            sounded: [[0; MAX_CHORD]; 128],
            sounded_count: [0; 128],
            holders: [0; 128],
            latched: None,
            newest: None,
            inversion_override: None,
            latch_override: None,
            upward: true,
            pending: [Pending {
                due: 0,
                message: NoteMessage::AllOff,
            }; MAX_PENDING],
            held: 0,
        }
    }

    /// The shape chosen, as semitones, into `out`; answers how many.
    fn shape(&self, out: &mut [i8; MAX_CHORD]) -> usize {
        let index = self.params.index_at(controls::SHAPE);
        if let Some((_, intervals)) = SHAPES.get(index) {
            out[..intervals.len()].copy_from_slice(intervals);
            return intervals.len();
        }
        let (intervals, count) = self.user.shapes[(index - SHAPES.len()).min(USER_SHAPES - 1)];
        if count == 0 {
            // ⚠ An empty user slot is a major triad, so a key always sounds.
            out[..3].copy_from_slice(&[0, 4, 7]);
            return 3;
        }
        out[..count].copy_from_slice(&intervals[..count]);
        count
    }

    /// ⛔⛔ **The chord a chord-zone key plays** — rooted on the key itself: its intervals into
    /// `out`; answers how many.
    fn chord_for(&self, key: u8, out: &mut [i8; MAX_CHORD]) -> usize {
        let mut shape = [0; MAX_CHORD];
        let size = self.shape(&mut shape);
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
        let tonic = self.params.index_at(controls::ROOT) as i8;
        let class = (i8::try_from(key % 12).unwrap_or(0) - tonic).rem_euclid(12);
        let scale = match self.params.index_at(controls::MAP) {
            1 => Some(&MAJOR),
            2 => Some(&MINOR),
            _ => None,
        };
        let degree = scale.and_then(|scale| {
            let degree = scale.iter().position(|step| *step == class)?;
            Some((scale, degree))
        });
        if let Some((scale, degree)) = degree {
            return diatonic(&shape[..size], scale, degree, out);
        }
        out[..size].copy_from_slice(&shape[..size]);
        size
    }

    /// ⛔⛔ **The voicing**: the inversion asked, or — Voice-Led — the placing that moves the
    /// fewest semitones from the last chord, near the Register. ⚠ The first chord has nothing
    /// to lead from and sits nearest the Register.
    pub(crate) fn voice(&self, root: i32, intervals: &[i8]) -> Voicing {
        let mut all = [Voicing::default(); 64];
        let count = placings(root, intervals, &mut all);
        let register = i64::try_from(self.params.index_at(controls::REGISTER)).unwrap_or(60);
        let centre = |voicing: &Voicing| {
            let sum: i64 = voicing.pitches().iter().map(|p| i64::from(*p)).sum();
            #[allow(clippy::cast_possible_wrap)]
            let size = voicing.count.max(1) as i64;
            (sum / size - register).abs()
        };
        let inversion = self
            .inversion_override
            .unwrap_or_else(|| self.params.index_at(controls::INVERSION));
        let candidates = &all[..count];
        if inversion >= 1 {
            // ⚠ Root position is 1, the first inversion 2, …: the placing whose lowest note is
            // that tone of the chord, nearest the Register.
            let wanted = (inversion - 1).min(intervals.len().saturating_sub(1));
            let tone =
                (root + i32::from(intervals.get(wanted).copied().unwrap_or(0))).rem_euclid(12);
            return candidates
                .iter()
                .filter(|v| i32::from(v.notes[0]) % 12 == tone)
                .min_by_key(|v| centre(v))
                .copied()
                .unwrap_or_default();
        }
        let previous = &self.last[..self.last_count];
        candidates
            .iter()
            .filter(|v| centre(v) <= 12 || previous.is_empty())
            .min_by_key(|v| {
                if previous.is_empty() {
                    (0, centre(v))
                } else {
                    (movement(previous, v.pitches()), centre(v))
                }
            })
            .or_else(|| candidates.iter().min_by_key(|v| centre(v)))
            .copied()
            .unwrap_or_default()
    }

    /// Whether the latch is on now.
    fn latch(&self) -> bool {
        self.latch_override
            .unwrap_or_else(|| self.params.on(controls::LATCH))
    }

    /// ⛔ **A strum's On, struck `due` frames from this block's start** — it waits until then,
    /// even when that is in this block ([`Self::strike_until`] puts it out in time), so a key
    /// let go before it can still take it back ([`Self::let_go`]).
    ///
    /// ⛔ VB-3 (488.2): ▶ one due in this block was written into it at once, and an Off of its
    /// pitch — or an all-off — at an earlier frame of the block sorted before it: the note rang
    /// on, held by nobody.
    fn later(&mut self, due: u64, message: NoteMessage, stream: &mut NoteStream<'_>) {
        if self.held < MAX_PENDING {
            self.pending[self.held] = Pending { due, message };
            self.held += 1;
        } else {
            // ⚠ No room to wait: put out now, on its frame if it is in this block.
            let last = (stream.frames as u64).saturating_sub(1);
            let _ = stream.emit(TimedNote {
                frame: u32::try_from(due.min(last)).unwrap_or(0),
                message,
            });
        }
    }

    /// ⛔ **What waits and is due before `until`** put out, in the order it was struck; the
    /// rest still waits.
    fn strike_until(&mut self, until: u64, stream: &mut NoteStream<'_>) {
        let mut kept = 0;
        for index in 0..self.held {
            let waiting = self.pending[index];
            if waiting.due < until {
                let _ = stream.emit(TimedNote {
                    frame: u32::try_from(waiting.due).unwrap_or(0),
                    message: waiting.message,
                });
            } else {
                self.pending[kept] = waiting;
                kept += 1;
            }
        }
        self.held = kept;
    }

    /// `pitch` let go on `frame`.
    fn off_now(pitch: u8, frame: u64, stream: &mut NoteStream<'_>) {
        let _ = stream.emit(TimedNote {
            frame: u32::try_from(frame).unwrap_or(0),
            message: NoteMessage::off(pitch),
        });
    }

    /// ⛔ **Let go of what `key` sounded** — each pitch only when nothing else holds it.
    ///
    /// ⛔⛔ VB-3 / VB-4 (488.2): **a pitch nobody holds any more is let go NOW, and what of it
    /// still waits in a strum is never struck.** ▶ Its Off waited in the queue behind the
    /// strum's waiting On of it: the control zone's *let go of everything*, finding no key
    /// holding the pitch, emptied the queue, Off and all, and the pitch rang on; and a chord
    /// struck again mid-strum on Alternate (R4-3's re-strike), striking those pitches first the
    /// other way, was cut by that Off while its key still held them. ⚠ Nothing of the pitch is
    /// in the block after `frame`: what waits is put out only once its frame has passed.
    fn let_go(&mut self, key: u8, frame: u64, stream: &mut NoteStream<'_>) {
        let at = usize::from(key & 0x7f);
        let count = usize::from(self.sounded_count[at]);
        for index in 0..count {
            let pitch = self.sounded[at][index];
            let holders = &mut self.holders[usize::from(pitch & 0x7f)];
            if *holders > 1 {
                *holders -= 1;
            } else {
                *holders = 0;
                self.never_strike(pitch);
                Self::off_now(pitch, frame, stream);
            }
        }
        self.sounded_count[at] = 0;
    }

    /// Every On of `pitch` still waiting in a strum, taken back.
    fn never_strike(&mut self, pitch: u8) {
        let mut kept = 0;
        for index in 0..self.held {
            let waiting = self.pending[index];
            if !matches!(waiting.message, NoteMessage::On { note, .. } if note == pitch) {
                self.pending[kept] = waiting;
                kept += 1;
            }
        }
        self.held = kept;
    }

    /// ⛔⛔ **A chord key pressed**: its chord voiced, its bass under it, strummed.
    fn press(
        &mut self,
        key: u8,
        velocity: f32,
        place: Place,
        frame: u64,
        stream: &mut NoteStream<'_>,
    ) {
        // ⚠ A latched chord gives way to the next.
        if let Some(previous) = self.latched.take() {
            self.let_go(previous, frame, stream);
        }
        let at = usize::from(key & 0x7f);
        // ⛔ R4-3: a key struck again before it was let go — two notes of one pitch overlapping
        // in a clip, a pad and its key, two controllers — lets go of what it sounded first, so
        // its Off lets go of one chord. ▶ The second strike counted every pitch held twice and
        // wrote over what the key sounded: its Offs let go of nothing, and the chord rang on.
        if self.sounded_count[at] > 0 {
            self.let_go(key, frame, stream);
        }
        let mut intervals = [0; MAX_CHORD];
        let root = i32::from(key);
        let size = self.chord_for(key, &mut intervals);
        let voicing = self.voice(root, &intervals[..size]);
        self.last = voicing.notes;
        self.last_count = voicing.count;
        let mut notes = [0_u8; MAX_CHORD];
        let mut count = 0;
        if self.params.on(controls::BASS) {
            let octave = i32::try_from(self.params.index_at(controls::BASS_OCTAVE)).unwrap_or(2);
            let bass = 12 * (octave + 1) + root.rem_euclid(12);
            if let Ok(bass) = u8::try_from(bass) {
                notes[0] = bass;
                count = 1;
            }
        }
        for pitch in voicing.pitches() {
            if count < MAX_CHORD && !notes[..count].contains(pitch) {
                notes[count] = *pitch;
                count += 1;
            }
        }
        notes[..count].sort_unstable();
        let direction = self.params.index_at(controls::DIRECTION);
        let upward = match direction {
            0 => true,
            1 => false,
            _ => {
                // ⚠ Alternate: this stroke the way the last one was not, starting upward.
                let now = self.upward;
                self.upward = !self.upward;
                now
            }
        };
        let spread = self.params.get(controls::STRUM) * 0.001 * self.rate;
        for order in 0..count {
            let index = if upward { order } else { count - 1 - order };
            let pitch = notes[index];
            #[allow(clippy::cast_precision_loss)]
            let across = if count > 1 {
                order as f64 / (count - 1) as f64
            } else {
                0.0
            };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let due = frame + (across * spread).round() as u64;
            self.holders[usize::from(pitch & 0x7f)] =
                self.holders[usize::from(pitch & 0x7f)].saturating_add(1);
            self.later(
                due,
                NoteMessage::On {
                    note: pitch,
                    velocity,
                    place,
                },
                stream,
            );
        }
        self.sounded[at] = notes;
        self.sounded_count[at] = u8::try_from(count).unwrap_or(0);
        self.newest = Some(key);
    }

    /// ⛔ **Nothing held, waiting or chosen by a control key** — after an all-off or a reset;
    /// the voice leading's last chord and the strum's direction kept.
    fn forget(&mut self) {
        self.held = 0;
        self.sounded_count = [0; 128];
        self.holders = [0; 128];
        self.latched = None;
        self.newest = None;
        self.inversion_override = None;
        self.latch_override = None;
    }

    /// ⛔ **Let go of everything**: every chord, the latch, and what waits.
    ///
    /// ⛔ R4-12: every pitch still held is let go NOW, and what waits is dropped. ▶ It let go of
    /// each key's chord in turn, which put a pitch's Off behind a strummed On of it still
    /// waiting — then emptied the wait, Off and all: a pitch one chord had sounded and the next
    /// was still strumming rang on with nothing holding it. ⚠ Only a strum's Ons ever wait
    /// (VB-3: a pitch let go is let go at once), and nothing of a pitch is in the block after
    /// `frame` — so every pitch sounding is one a key holds.
    fn panic(&mut self, frame: u64, stream: &mut NoteStream<'_>) {
        self.held = 0;
        for pitch in 0..128_u8 {
            if self.holders[usize::from(pitch)] > 0 {
                Self::off_now(pitch, frame, stream);
            }
        }
        self.sounded_count = [0; 128];
        self.holders = [0; 128];
        self.latched = None;
        self.newest = None;
    }
}

impl StockDevice for ChordTrigger {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.rate = crate::devices::usable_rate(sample_rate);
        self.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        // ⚠ The panel speaks louder than a control key.
        if index == controls::INVERSION {
            self.inversion_override = None;
        }
        if index == controls::LATCH {
            self.latch_override = None;
        }
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.forget();
        self.last_count = 0;
        self.upward = true;
    }

    fn load_state(&mut self, state: &[u8]) -> bool {
        match UserShapes::read(state) {
            Some(library) => {
                self.user = library;
                true
            }
            None => false,
        }
    }

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        let frames = stream.frames as u64;
        let bass_split = u8::try_from(self.params.index_at(controls::BASS_SPLIT)).unwrap_or(48);
        let control_split =
            u8::try_from(self.params.index_at(controls::CONTROL_SPLIT)).unwrap_or(96);
        let input = stream.input();
        for note in input {
            let frame = u64::from(note.frame);
            // ⛔ VB-3 (488.2): a strum's notes due before this one are struck first, in time;
            // the rest still wait, so a key let go here takes them back.
            self.strike_until(frame, stream);
            match note.message {
                NoteMessage::On {
                    note: key,
                    velocity,
                    place,
                } => {
                    if key < bass_split {
                        let _ = stream.emit(*note);
                    } else if key >= control_split {
                        match key - control_split {
                            choice @ 0..=4 => self.inversion_override = Some(usize::from(choice)),
                            5 => self.latch_override = Some(!self.latch()),
                            6 => self.panic(frame, stream),
                            _ => {}
                        }
                    } else {
                        self.press(key, velocity, place, frame, stream);
                    }
                }
                NoteMessage::Off { note: key, .. } => {
                    if key < bass_split {
                        let _ = stream.emit(*note);
                    } else if key < control_split {
                        // ⛔ R4-4: only the chord pressed last takes the latch; one a newer
                        // chord was played over before its key was let go (legato) is let go.
                        // ▶ Every release latched, the second over the first, so the first
                        // chord was nobody's to let go and rang on under every chord after it.
                        if self.latch() && self.newest == Some(key) {
                            self.latched = Some(key);
                        } else {
                            self.let_go(key, frame, stream);
                        }
                    }
                }
                NoteMessage::AllOff => {
                    self.forget();
                    let _ = stream.emit(*note);
                }
                // ⚠ The pedal, expression and the wheels pass as they came.
                NoteMessage::ChangePedal
                | NoteMessage::Pressure { .. }
                | NoteMessage::Timbre { .. }
                | NoteMessage::Bend { .. }
                | NoteMessage::Channel(_) => {
                    let _ = stream.emit(*note);
                }
            }
        }
        // ⚠ The rest of what a strum has due in this block; what still waits is now this many
        // frames nearer.
        self.strike_until(frames, stream);
        for waiting in &mut self.pending[..self.held] {
            waiting.due = waiting.due.saturating_sub(frames);
        }
        stream.sort();
    }
}

/// ⛔ **One on-screen target of the chord zone** (TASK-448's face): the chord a key plays, and
/// that key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pad {
    /// The chord's root, a pitch class (`0` is C).
    pub root: u8,
    /// The lowest key of the chord zone that plays it — `None` when the zone holds none.
    pub key: Option<u8>,
    /// The chord, in semitones from its root, as the device builds it.
    pub intervals: Vec<i8>,
}

/// ⛔⛔ **THE PADS THESE CONTROLS PLAY** — TASK-448's face asks, never the audio thread (it
/// builds a device to ask it, and allocates).
///
/// ▶ In **Major Key** or **Minor Key**, one pad per degree of the key, from its tonic; in
/// **Chromatic**, twelve, from the Root. Each pad's chord is the one the device itself builds for
/// a key of that pitch class (`chord_for`), and its key is the lowest of the chord zone that has
/// it — so a pad pressed is that key pressed, through the same door as every other key.
#[must_use]
pub fn pads(values: &[f64], user: &UserShapes) -> Vec<Pad> {
    let Some(spec) = crate::registry::find("chord_trigger") else {
        return Vec::new();
    };
    let mut device = ChordTrigger::new(spec);
    for (index, value) in values.iter().enumerate().take(spec.params.len()) {
        device.params.set(index, *value);
    }
    device.user = *user;
    let tonic = device.params.index_at(controls::ROOT) % 12;
    let steps: &[i8] = match device.params.index_at(controls::MAP) {
        1 => &MAJOR,
        2 => &MINOR,
        _ => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    };
    let low = device.params.index_at(controls::BASS_SPLIT).min(128);
    let high = device.params.index_at(controls::CONTROL_SPLIT).min(128);
    steps
        .iter()
        .map(|step| {
            let class = (tonic + usize::try_from(*step).unwrap_or(0)) % 12;
            let key = (low..high)
                .find(|key| key % 12 == class)
                .and_then(|key| u8::try_from(key).ok());
            let mut out = [0; MAX_CHORD];
            // ⚠ Only the key's pitch class decides its chord, so a pad with no key in the zone
            // is still told its chord, from the class itself.
            let asked = key.unwrap_or_else(|| u8::try_from(class).unwrap_or(0));
            let count = device.chord_for(asked, &mut out);
            Pad {
                root: u8::try_from(class).unwrap_or(0),
                key,
                intervals: out[..count].to_vec(),
            }
        })
        .collect()
}

/// ⛔ **The twelve presets** — names and recipe lines.
pub const PRESETS: [(&str, &str); 12] = [
    (
        "Pop Major",
        "wavelyne:1:chord_trigger:MSwwLDAsMCw2MCwxLDIsMCwwLDAsNDgsOTY",
    ),
    (
        "Minor Ballad",
        "wavelyne:1:chord_trigger:Miw5LDEwLDAsNTcsMSwyLDAsMTIsMCw0OCw5Ng",
    ),
    (
        "Neo Soul Sevenths",
        "wavelyne:1:chord_trigger:MSw1LDksMCw2MiwxLDIsMCw4LDAsNDgsOTY",
    ),
    (
        "Jazz Drop 2",
        "wavelyne:1:chord_trigger:MSwwLDIxLDAsNjAsMSwyLDAsMCwwLDQ4LDk2",
    ),
    (
        "Open Pads",
        "wavelyne:1:chord_trigger:MSwyLDE5LDAsNjQsMSwxLDEsMCwwLDQ4LDk2",
    ),
    (
        "Power Rock",
        "wavelyne:1:chord_trigger:MCw0LDYsMSw1MiwxLDEsMCwwLDAsNDAsOTY",
    ),
    (
        "One Hand Latch",
        "wavelyne:1:chord_trigger:MSwwLDksMCw2MCwxLDIsMSwwLDAsNDgsOTY",
    ),
    (
        "Gospel Ninths",
        "wavelyne:1:chord_trigger:MSw4LDE2LDAsNjIsMSwyLDAsNiwwLDQ4LDk2",
    ),
    (
        "Strummed Guitar",
        "wavelyne:1:chord_trigger:MSw3LDAsMCw1NSwwLDIsMCw0MCwyLDQ4LDk2",
    ),
    (
        "Lo-Fi Minor 9",
        "wavelyne:1:chord_trigger:MiwxLDE3LDAsNjAsMSwyLDAsMTUsMSw0OCw5Ng",
    ),
    (
        "Spread House",
        "wavelyne:1:chord_trigger:MiwxMCwyMCwwLDYyLDEsMiwwLDAsMCw0OCw5Ng",
    ),
    (
        "Drop 3 Voicings",
        "wavelyne:1:chord_trigger:MSwzLDI0LDAsNTgsMSwyLDAsNCwwLDQ4LDk2",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Context, MAX_BLOCK_NOTES};
    use crate::registry;

    fn trigger(controls: &[(&str, f64)]) -> ChordTrigger {
        let spec = registry::find("chord_trigger").expect("on the roster");
        let mut device = ChordTrigger::new(spec);
        for (id, value) in controls {
            device.set_param(spec.index_of(id).expect("a control"), *value);
        }
        device.prepare(48_000.0, 512);
        device
    }

    fn run(device: &mut ChordTrigger, notes: &[TimedNote], frames: usize) -> Vec<TimedNote> {
        let mut out = vec![
            TimedNote {
                frame: 0,
                message: NoteMessage::AllOff,
            };
            MAX_BLOCK_NOTES
        ];
        let context = Context::default();
        let mut stream = NoteStream::new(notes, &mut out, frames, context);
        device.process_notes(&mut stream);
        stream.written().to_vec()
    }

    fn on(frame: u32, note: u8) -> TimedNote {
        TimedNote {
            frame,
            message: NoteMessage::on(note, 0.8),
        }
    }

    fn off(frame: u32, note: u8) -> TimedNote {
        TimedNote {
            frame,
            message: NoteMessage::off(note),
        }
    }

    fn ons(out: &[TimedNote]) -> Vec<u8> {
        let mut pitches: Vec<u8> = out
            .iter()
            .filter_map(|n| match n.message {
                NoteMessage::On { note, .. } => Some(note),
                _ => None,
            })
            .collect();
        pitches.sort_unstable();
        pitches
    }

    #[test]
    fn every_shape_is_the_chord_it_names() {
        let spec = registry::find("chord_trigger").expect("on the roster");
        let choices = spec.params[controls::SHAPE].choices;
        assert_eq!(choices.len(), SHAPES.len() + USER_SHAPES);
        assert!(SHAPES.len() >= 24, "the plan asks for 24 shapes or more");
        for (index, (name, intervals)) in SHAPES.iter().enumerate() {
            assert_eq!(choices[index], *name);
            let classes: std::collections::BTreeSet<i8> =
                intervals.iter().map(|i| i.rem_euclid(12)).collect();
            let want: &[i8] = match *name {
                "Major" | "Spread Major" => &[0, 4, 7],
                "Minor" | "Spread Minor" => &[0, 3, 7],
                "Diminished" => &[0, 3, 6],
                "Augmented" => &[0, 4, 8],
                "Sus2" => &[0, 2, 7],
                "Sus4" => &[0, 5, 7],
                "Power" => &[0, 7],
                "Major 6" => &[0, 4, 7, 9],
                "Minor 6" => &[0, 3, 7, 9],
                "Major 7" | "Major 7 Drop 2" | "Major 7 Drop 3" => &[0, 4, 7, 11],
                "Minor 7" | "Minor 7 Drop 2" | "Minor 7 Drop 3" => &[0, 3, 7, 10],
                "Dominant 7" | "Dominant 7 Drop 2" | "Dominant 7 Drop 3" => &[0, 4, 7, 10],
                "Half-Diminished" => &[0, 3, 6, 10],
                "Diminished 7" => &[0, 3, 6, 9],
                "Minor-Major 7" => &[0, 3, 7, 11],
                "Add 9" => &[0, 2, 4, 7],
                "Major 9" => &[0, 2, 4, 7, 11],
                "Minor 9" => &[0, 2, 3, 7, 10],
                "Dominant 9" => &[0, 2, 4, 7, 10],
                other => panic!("{other} is not asserted"),
            };
            assert_eq!(classes, want.iter().copied().collect(), "{name}");
        }
    }

    /// ⛔⛔ **TASK-448's Verify: voice leading moves the fewest semitones.** C, F, G in C major:
    /// each chord placed where it moves least — at most seven semitones (the plan's golden case),
    /// and never more than any other placing of the same chord.
    #[test]
    fn voice_leading_moves_the_fewest_semitones() {
        let mut device = trigger(&[("bass", 0.0)]);
        let mut previous: Vec<u8> = Vec::new();
        for key in [60, 65, 67, 60, 69, 62] {
            let out = run(&mut device, &[on(0, key)], 64);
            let chord = ons(&out);
            let _ = run(&mut device, &[off(0, key)], 64);
            if !previous.is_empty() {
                let moved = movement(&previous, &chord);
                let mut intervals = [0; MAX_CHORD];
                let root = i32::from(key);
                let size = device.chord_for(key, &mut intervals);
                let mut all = [Voicing::default(); 64];
                let count = placings(root, &intervals[..size], &mut all);
                let least = all[..count]
                    .iter()
                    .filter(|v| {
                        let mean =
                            v.pitches().iter().map(|p| i64::from(*p)).sum::<i64>() / v.count as i64;
                        (mean - 60).abs() <= 12
                    })
                    .map(|v| movement(&previous, v.pitches()))
                    .min()
                    .expect("a placing");
                assert_eq!(
                    moved, least,
                    "{previous:?} → {chord:?} moved {moved}, the least is {least}"
                );
                if [65, 67].contains(&key) {
                    assert!(moved <= 7, "{previous:?} → {chord:?} moved {moved}");
                }
            }
            previous = chord;
        }
    }

    /// ⛔ In a key, each degree its own diatonic chord; off the scale, the shape itself.
    #[test]
    fn a_key_of_the_scale_plays_its_own_chord() {
        let mut device = trigger(&[("bass", 0.0), ("inversion", 1.0)]);
        let classes = |out: &[TimedNote]| {
            ons(out)
                .iter()
                .map(|p| p % 12)
                .collect::<std::collections::BTreeSet<u8>>()
        };
        // D in C major: D minor.
        let out = run(&mut device, &[on(0, 62)], 64);
        assert_eq!(classes(&out), [2, 5, 9].into());
        let _ = run(&mut device, &[off(0, 62)], 64);
        // B: B diminished.
        let out = run(&mut device, &[on(0, 71)], 64);
        assert_eq!(classes(&out), [11, 2, 5].into());
        let _ = run(&mut device, &[off(0, 71)], 64);
        // C♯, off the scale: C♯ major (the Shape).
        let out = run(&mut device, &[on(0, 61)], 64);
        assert_eq!(classes(&out), [1, 5, 8].into());
    }

    /// ⛔ Every chord's Off lets go of exactly what it sounded — and latch holds it to the next.
    #[test]
    fn a_chord_lets_go_of_what_it_sounded_and_latch_holds_it() {
        let mut device = trigger(&[]);
        let pressed = ons(&run(&mut device, &[on(0, 60)], 64));
        assert!(pressed.len() >= 4, "a chord and its bass: {pressed:?}");
        let released = run(&mut device, &[off(0, 60)], 64);
        let mut offs: Vec<u8> = released
            .iter()
            .filter_map(|n| match n.message {
                NoteMessage::Off { note, .. } => Some(note),
                _ => None,
            })
            .collect();
        offs.sort_unstable();
        assert_eq!(offs, pressed);

        let mut latched = trigger(&[("latch", 1.0)]);
        let first = ons(&run(&mut latched, &[on(0, 60)], 64));
        assert!(
            run(&mut latched, &[off(0, 60)], 64).is_empty(),
            "the latch let go"
        );
        let next = run(&mut latched, &[on(0, 65)], 64);
        let let_go: Vec<u8> = next
            .iter()
            .filter_map(|n| match n.message {
                NoteMessage::Off { note, .. } => Some(note),
                _ => None,
            })
            .collect();
        assert!(
            first
                .iter()
                .all(|p| let_go.contains(p) || ons(&next).contains(p)),
            "the latched chord stuck"
        );
    }

    /// What an instrument under the device is left sounding after `blocks`, one block of 64
    /// frames each: a pitch on at its On, off at its Off, everything off at an all-off.
    fn left_sounding(device: &mut ChordTrigger, blocks: &[&[TimedNote]]) -> Vec<u8> {
        left_sounding_in(device, blocks, 64)
    }

    /// [`left_sounding`], in blocks of `frames`.
    fn left_sounding_in(
        device: &mut ChordTrigger,
        blocks: &[&[TimedNote]],
        frames: usize,
    ) -> Vec<u8> {
        let mut sounding = std::collections::BTreeSet::new();
        for notes in blocks {
            let mut out = run(device, notes, frames);
            out.sort_by_key(|n| n.frame);
            for note in out {
                match note.message {
                    NoteMessage::On { note, .. } => {
                        sounding.insert(note);
                    }
                    NoteMessage::Off { note, .. } => {
                        sounding.remove(&note);
                    }
                    NoteMessage::AllOff => sounding.clear(),
                    _ => {}
                }
            }
        }
        sounding.into_iter().collect()
    }

    /// ⛔ R4-3: a chord key struck again before it is let go — two notes of one pitch
    /// overlapping in a clip, a pad and its key, two controllers — lets go of everything it
    /// sounded. ▶ The second strike counted every pitch held twice and overwrote what the key
    /// sounded, so its two Offs let go of nothing: the chord rang until the transport stopped.
    #[test]
    fn a_key_struck_twice_lets_go_of_everything_it_sounded() {
        let mut device = trigger(&[]);
        let left = left_sounding(
            &mut device,
            &[&[on(0, 60)], &[on(0, 60)], &[off(0, 60)], &[off(0, 60)]],
        );
        assert!(left.is_empty(), "left sounding: {left:?}");
    }

    /// ⛔ R4-4: with Latch on, a chord played over the last before its key is let go (legato)
    /// takes the latch; the one it was played over is let go. ▶ Both keys' releases latched,
    /// the second over the first, so the first chord was nobody's to let go and rang on under
    /// every chord after it.
    #[test]
    fn a_latched_chord_played_over_lets_go_of_the_one_under_it() {
        let mut device = trigger(&[("latch", 1.0)]);
        let left = left_sounding(
            &mut device,
            &[
                &[on(0, 60)],
                &[on(0, 65)],
                &[off(0, 60)],
                &[off(0, 65)],
                &[on(0, 67)],
                &[off(0, 67)],
            ],
        );
        let last = ons(&run(&mut trigger(&[("latch", 1.0)]), &[on(0, 67)], 64));
        assert_eq!(
            left.iter()
                .map(|p| p % 12)
                .collect::<std::collections::BTreeSet<_>>(),
            last.iter().map(|p| p % 12).collect(),
            "left sounding {left:?}: only G major's should be"
        );
    }

    /// ⛔ R4-12: the control zone's *let go of everything* lets go of a pitch two chords share
    /// while the second is still strumming. ▶ The first chord's C was heard and the second's C
    /// still waited in its strum, so the second's let-go put C's Off behind that wait — and the
    /// wait was then emptied, Off and all: C rang on with nothing holding it.
    #[test]
    fn letting_go_of_everything_lets_go_of_a_pitch_two_strums_share() {
        let mut device = trigger(&[("strum", 20.0)]);
        let empty: &[TimedNote] = &[];
        // ⚠ C major (its C4 heard once its 20 ms strum is through), then F major voice-led
        // from it — C4 again, a third of the way through its strum — and in the same block
        // the control zone's seventh key.
        let first = [on(0, 60)];
        let second = [on(0, 65), on(10, 96 + 6)];
        let mut blocks: Vec<&[TimedNote]> = vec![&first];
        blocks.extend(std::iter::repeat_n(empty, 20));
        blocks.push(&second);
        blocks.extend(std::iter::repeat_n(empty, 20));
        let left = left_sounding(&mut device, &blocks);
        assert!(left.is_empty(), "left sounding after letting go: {left:?}");
    }

    /// ⛔⛔ **VB-3 (488.2): LETTING GO OF EVERYTHING LETS GO OF A PITCH WHOSE OFF WAITED.** ▶ A
    /// pitch two chords shared, its first chord's key let go while the second still strummed
    /// it, had its only Off queued behind that strum's waiting On — and the panic, finding no
    /// key holding it, emptied the queue, Off and all: C4, heard since the first chord, rang on.
    #[test]
    fn letting_go_of_everything_lets_go_of_a_pitch_whose_off_waited() {
        let mut device = trigger(&[("strum", 20.0)]);
        let empty: &[TimedNote] = &[];
        // ⚠ C major heard whole; then in one block F major voice-led from it (its C4 a third of
        // the way through its strum), both keys let go, and the control zone's seventh key.
        let first = [on(0, 60)];
        let second = [on(0, 65), off(1, 65), off(2, 60), on(3, 96 + 6)];
        let mut blocks: Vec<&[TimedNote]> = vec![&first];
        blocks.extend(std::iter::repeat_n(empty, 20));
        blocks.push(&second);
        blocks.extend(std::iter::repeat_n(empty, 20));
        let left = left_sounding(&mut device, &blocks);
        assert!(
            left.is_empty(),
            "⛔ left sounding after letting go: {left:?}"
        );
    }

    /// ⛔⛔ **VB-3 (488.2): A CHORD LET GO BEFORE ITS STRUM IS THROUGH LEAVES NOTHING SOUNDING** —
    /// nor does an all-off then. ▶ A strum's Ons due in a block were written into it when the
    /// block began (or when the key was pressed), and an Off — or the all-off — at an earlier
    /// frame of that block sorted before them: each of those notes rang on, held by nobody.
    #[test]
    fn a_chord_let_go_before_its_strum_is_through_leaves_nothing_sounding() {
        let empty: &[TimedNote] = &[];
        // ⚠ 20 ms (960 frames) across C major, in 512-frame blocks: two of its notes are due in
        // the second block, after the release at its frame 50.
        let pressed = [on(0, 60)];
        let let_go = [off(50, 60)];
        let all_off = [TimedNote {
            frame: 50,
            message: NoteMessage::AllOff,
        }];
        for (what, second) in [("its key let go", &let_go), ("an all-off", &all_off)] {
            let mut device = trigger(&[("strum", 20.0)]);
            let left = left_sounding_in(&mut device, &[&pressed, second, empty, empty], 512);
            assert!(
                left.is_empty(),
                "⛔ {what} mid-strum left sounding: {left:?}"
            );
        }
    }

    /// ⛔⛔ **VB-4 (488.2): A CHORD STRUCK AGAIN MID-STRUM, ON ALTERNATE, KEEPS EVERY NOTE IT
    /// STRIKES.** ▶ R4-3's re-strike let go of the first strike's pitches still waiting as an Off
    /// one frame after each waiting On; the second strike, running the other way, struck those
    /// pitches first — so each was struck, then cut by the first strike's Off while its key still
    /// held it.
    #[test]
    fn a_chord_struck_again_mid_strum_keeps_every_note_it_strikes() {
        let empty: &[TimedNote] = &[];
        let struck = [on(0, 60)];
        let released = [off(0, 60)];
        let chord = ons(&run(&mut trigger(&[]), &[on(0, 60)], 64));
        let mut blocks: Vec<&[TimedNote]> = vec![&struck, &struck];
        blocks.extend(std::iter::repeat_n(empty, 20));
        let mut device = trigger(&[("strum", 20.0), ("direction", 2.0)]);
        let left = left_sounding(&mut device, &blocks);
        assert_eq!(left, chord, "⛔ struck twice, the chord sounds {left:?}");
        blocks.push(&released);
        blocks.extend(std::iter::repeat_n(empty, 20));
        let mut device = trigger(&[("strum", 20.0), ("direction", 2.0)]);
        let left = left_sounding(&mut device, &blocks);
        assert!(left.is_empty(), "⛔ let go, it left sounding {left:?}");
    }

    /// ⛔ The zones: the bass zone passes, the control zone sounds nothing and chooses.
    #[test]
    fn the_zones_do_what_they_say() {
        let mut device = trigger(&[]);
        let out = run(&mut device, &[on(0, 40)], 64);
        assert_eq!(ons(&out), vec![40]);
        let out = run(&mut device, &[on(0, 96 + 2)], 64);
        assert!(out.is_empty(), "a control key sounded");
        assert_eq!(device.inversion_override, Some(2));
    }

    /// ⛔ The strum: 20 ms across the chord, each note on its frame, up then down alternately.
    #[test]
    fn a_strum_spreads_the_chord_across_its_time() {
        let mut device = trigger(&[("strum", 20.0), ("direction", 2.0)]);
        let first = run(&mut device, &[on(0, 60)], 2_048);
        let mut frames: Vec<u32> = first.iter().map(|n| n.frame).collect();
        frames.sort_unstable();
        assert_eq!(
            *frames.last().expect("notes"),
            960,
            "the strum spread over {frames:?}"
        );
        let low_first = first.iter().min_by_key(|n| n.frame).expect("a note");
        assert!(
            matches!(low_first.message, NoteMessage::On { note, .. } if note < 48),
            "upward starts with the bass"
        );
        // ⚠ Strummed over a block's edge: the rest comes in the next block.
        let mut device = trigger(&[("strum", 60.0)]);
        let first = run(&mut device, &[on(0, 60)], 512);
        let second = run(&mut device, &[], 4_096);
        assert_eq!(ons(&first).len() + ons(&second).len(), 4);
    }

    #[test]
    fn a_user_library_is_read_whole_or_refused() {
        let mut device = trigger(&[
            ("shape", 27.0),
            ("map", 0.0),
            ("bass", 0.0),
            ("inversion", 1.0),
        ]);
        assert!(device
            .load_state(br#"{"version":1,"shapes":[{"name":"Quartal","intervals":[0,5,10,15]}]}"#));
        let out = run(&mut device, &[on(0, 60)], 64);
        assert_eq!(ons(&out).len(), 4);
        assert!(!device.load_state(br#"{"version":1,"shapes":[{"name":"x","intervals":[]}]}"#));
        assert!(!device.load_state(b"not json"));
    }

    /// ⛔ TASK-448's editor: a slot left empty is `null`, and the slots after it keep their
    /// places — User 3 is the third entry whatever the first two hold.
    #[test]
    fn a_library_may_leave_a_slot_empty() {
        let state =
            br#"{"version":1,"shapes":[null,null,{"name":"Quartal","intervals":[0,5,10]}]}"#;
        let library = UserShapes::read(state).expect("an empty slot is no damage");
        assert_eq!(library.shapes[0].1, 0);
        assert_eq!(library.shapes[1].1, 0);
        assert_eq!(&library.shapes[2].0[..library.shapes[2].1], &[0, 5, 10]);
        let mut device = trigger(&[
            ("shape", 29.0),
            ("map", 0.0),
            ("bass", 0.0),
            ("inversion", 1.0),
        ]);
        assert!(device.load_state(state));
        let classes: std::collections::BTreeSet<u8> = ons(&run(&mut device, &[on(0, 60)], 64))
            .iter()
            .map(|p| p % 12)
            .collect();
        assert_eq!(
            classes,
            [0, 5, 10].into(),
            "User 3 did not play its own shape"
        );
    }

    /// ⛔⛔ **TASK-448's on-screen targets play what their keys play.** Each pad's key, pressed,
    /// sounds exactly the chord the pad says — in a key (its seven degrees, from the root),
    /// chromatically (twelve, from the root), and with a zone too narrow for some of them.
    #[test]
    fn the_pads_are_the_chords_their_keys_play() {
        let spec = registry::find("chord_trigger").expect("on the roster");
        let values = |controls: &[(&str, f64)]| {
            let mut values = spec.defaults();
            for (id, value) in controls {
                values[spec.index_of(id).expect("a control")] = *value;
            }
            values
        };
        let user = UserShapes::default();
        let major = pads(&values(&[]), &user);
        assert_eq!(
            major.iter().map(|pad| pad.root).collect::<Vec<_>>(),
            vec![0, 2, 4, 5, 7, 9, 11]
        );
        assert_eq!(
            major.iter().map(|pad| pad.key).collect::<Vec<_>>(),
            [48, 50, 52, 53, 55, 57, 59].map(Some).to_vec()
        );
        for pad in &major {
            let mut device = trigger(&[("bass", 0.0), ("inversion", 1.0)]);
            let key = pad.key.expect("in the zone");
            let heard: std::collections::BTreeSet<u8> = ons(&run(&mut device, &[on(0, key)], 64))
                .iter()
                .map(|p| p % 12)
                .collect();
            let said: std::collections::BTreeSet<u8> = pad
                .intervals
                .iter()
                .map(|i| {
                    u8::try_from((i32::from(pad.root) + i32::from(*i)).rem_euclid(12))
                        .expect("a class")
                })
                .collect();
            assert_eq!(
                heard, said,
                "the pad on {key} said {said:?} and played {heard:?}"
            );
        }
        assert_eq!(major[1].intervals, vec![0, 3, 7], "D in C major is D minor");
        let chromatic = pads(&values(&[("map", 0.0), ("root", 2.0)]), &user);
        assert_eq!(chromatic.len(), 12);
        assert_eq!(chromatic[0].root, 2, "the pads start on the root");
        assert_eq!(chromatic[0].key, Some(50));
        assert!(chromatic.iter().all(|pad| pad.intervals == vec![0, 4, 7]));
        let narrow = pads(
            &values(&[("bass_split", 60.0), ("control_split", 63.0)]),
            &user,
        );
        assert_eq!(narrow[0].key, Some(60));
        assert_eq!(narrow[1].key, Some(62));
        assert_eq!(
            narrow[2].key, None,
            "a pad with no key in the zone has nowhere to play"
        );
        assert_eq!(
            narrow[2].intervals,
            vec![0, 3, 7],
            "and still says its chord"
        );
    }

    #[test]
    fn the_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("chord_trigger").expect("on the roster");
        assert_eq!(spec.params.len(), controls::COUNT);
        for (id, index) in [
            ("map", controls::MAP),
            ("root", controls::ROOT),
            ("shape", controls::SHAPE),
            ("inversion", controls::INVERSION),
            ("register", controls::REGISTER),
            ("bass", controls::BASS),
            ("bass_octave", controls::BASS_OCTAVE),
            ("latch", controls::LATCH),
            ("strum", controls::STRUM),
            ("direction", controls::DIRECTION),
            ("bass_split", controls::BASS_SPLIT),
            ("control_split", controls::CONTROL_SPLIT),
        ] {
            assert_eq!(spec.index_of(id), Some(index), "{id}");
        }
    }

    #[test]
    fn its_presets_parse_and_are_what_they_say() {
        for (name, line) in PRESETS {
            crate::testing::assert_preset_round_trips("chord_trigger", name, line);
        }
    }
}
