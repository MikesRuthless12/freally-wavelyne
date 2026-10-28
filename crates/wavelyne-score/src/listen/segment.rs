//! Notes from onsets and pitch (FR-158): one note at a time, each with its true start.
//!
//! - **A note starts** at an onset, or where a held change of pitch began — at least
//!   [`Style::change_cents`] from the sounding note, held [`Style::hold_ms`] (a voice or a bass
//!   sliding, a legato the onsets didn't hear) and back-dated to its first frame — or where a
//!   clear pitch appeared out of silence and held as long.
//! - **It is told** ([`Detected::Note`]) once its pitch has held steady [`Style::stable_ms`],
//!   placed at its start, its MIDI note and cents from the steady frames' median.
//! - **It ends** ([`Detected::NoteOff`]) at the next onset, where its pitch was lost for
//!   [`LOST_MS`], or where its level fell [`DROP_DB`] under its peak or under the noise floor.
//! - **A chord's onset** ([`Segmenter::chord`]: the keys' chroma heard several struck there)
//!   begins a note that is never told, nor its end: the pitch followed there is one of the
//!   chord's, or none of them (a triad's missing fundamental) — the chord is its own detection.
//!   It sounds till the next onset or its sound ends, its pitch changes no new notes.
//! - **One key struck over others ringing** ([`Segmenter::struck`]: the keys' chroma heard
//!   one note struck there): where the pitch followed disagrees with it, the pitch heard is the
//!   ringing keys' and the new one's together — the note is told no clearer than
//!   [`DOUBT_CLARITY`], by the struck note's name if the names differ, and its pitch changing
//!   (a key lifting off it) starts no new note till the next onset. Where no pitch held at all
//!   before it had to be told (the next onset came, it died away), the struck note is told, at
//!   that clarity.
//!
//! Onsets are decided a little after they happen and placed back in time, so the pitch frames
//! wait in a short queue and are taken in order of time with the onsets between them — the
//! notes come out in order, the same whatever the block size.

use super::frames::samples;
use super::onsets::Onset;
use super::pitch::{cents, nearest, Pitch};
use super::{
    Detected, ListenKind, APPEAR_CLARITY, DOUBT_CLARITY, DROP_DB, FLOOR_MARGIN_DB,
    FLOOR_RISE_DB_PER_S, INSTRUMENT, LOST_MS, MERGE_MS, PENDING_MS, SILENCE_DB, VOICE,
};

/// One hop's pitch frame, placed at the middle of its window, with the level there (dBFS).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heard {
    pub at: u64,
    pub pitch: Option<Pitch>,
    pub db: f32,
}

/// How a kind follows pitch: how far a steady pitch may wander (cents), how far a change goes
/// and how long it holds, and how long a new note's pitch must hold steady (ms).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub tolerance_cents: f32,
    pub change_cents: f32,
    pub hold_ms: f32,
    pub stable_ms: f32,
}

impl Style {
    /// A voice's (a vibrato: wider and longer) or an instrument's (the table in `mod.rs`).
    pub fn of(kind: ListenKind) -> Self {
        if kind == ListenKind::Sung {
            VOICE
        } else {
            INSTRUMENT
        }
    }
}

const QUEUE: usize = 64;
const ONSET_QUEUE: usize = 16;
/// Frames a run keeps (more than any hold needs at any rate).
const RUN: usize = 48;

/// The latest consecutive voiced frames that agree: every one within the tolerance of every
/// other. A frame that doesn't lets the oldest go until it does — so a pitch drifting into
/// place (a piano's first reflections, the key before it dying under its damper) slides the run
/// on rather than holding it back.
#[derive(Clone, Copy, Debug)]
struct Run {
    start: u64,
    last: u64,
    at: [u64; RUN],
    cents: [f32; RUN],
    clarity: [u8; RUN],
    db: [f32; RUN],
    loudest: f32,
    len: usize,
}

impl Run {
    const EMPTY: Self = Self {
        start: 0,
        last: 0,
        at: [0; RUN],
        cents: [0.0; RUN],
        clarity: [0; RUN],
        db: [0.0; RUN],
        loudest: f32::MIN,
        len: 0,
    };

    fn clear(&mut self) {
        self.len = 0;
        self.loudest = f32::MIN;
    }

    /// Adds a frame; the oldest frames go until every one kept lies within `tolerance` cents of
    /// every other (and the run holds at most [`RUN`]).
    fn push(&mut self, h: &Heard, cents: f32, clarity: u8, tolerance: f32) {
        let (mut lo, mut hi) = (cents, cents);
        let mut keep = 0;
        for k in (0..self.len).rev() {
            lo = lo.min(self.cents[k]);
            hi = hi.max(self.cents[k]);
            if hi - lo > tolerance || keep == RUN - 1 {
                break;
            }
            keep += 1;
        }
        let from = self.len - keep;
        if from > 0 {
            self.at.copy_within(from..self.len, 0);
            self.cents.copy_within(from..self.len, 0);
            self.clarity.copy_within(from..self.len, 0);
            self.db.copy_within(from..self.len, 0);
            self.len = keep;
        }
        self.at[self.len] = h.at;
        self.cents[self.len] = cents;
        self.clarity[self.len] = clarity;
        self.db[self.len] = h.db;
        self.len += 1;
        self.start = self.at[0];
        self.last = h.at;
        self.loudest = self.db[..self.len].iter().fold(f32::MIN, |m, &d| m.max(d));
    }

    /// How long it has held (samples), a frame counting a hop.
    fn span(&self, hop: u64) -> u64 {
        if self.len == 0 {
            0
        } else {
            self.last - self.start + hop
        }
    }

    fn median(&self) -> f32 {
        let mut sorted = self.cents;
        let sorted = &mut sorted[..self.len];
        sorted.sort_unstable_by(f32::total_cmp);
        sorted[self.len / 2]
    }

    fn clarity(&self) -> u8 {
        let sum: u32 = self.clarity[..self.len].iter().map(|&c| u32::from(c)).sum();
        (sum / self.len.max(1) as u32) as u8
    }
}

/// The note sounding (or waiting for its pitch).
#[derive(Clone, Copy, Debug)]
struct Note {
    start: u64,
    /// Its MIDI note once told.
    midi: Option<u8>,
    /// Its pitch (cents from MIDI 0) — the steady frames' mean, followed while it sounds.
    cents: f32,
    count: f32,
    level_db: f32,
    peak_db: f32,
    last_voiced: u64,
    /// A chord's: never told.
    chord: bool,
    /// The one note its onset struck (cents from MIDI 0), and whether the pitch told was in
    /// doubt against it.
    struck: Option<f32>,
    doubt: bool,
}

/// The noise floor (dBFS): down at once to a quieter hop, up slowly.
#[derive(Clone, Copy, Debug)]
struct Floor {
    db: f32,
    rise: f32,
}

impl Floor {
    fn update(&mut self, db: f32) {
        self.db = if db < self.db {
            db.max(-120.0)
        } else {
            (self.db + self.rise).min(db)
        };
    }

    /// The level a note must keep above.
    fn gate(&self) -> f32 {
        (self.db + FLOOR_MARGIN_DB).max(SILENCE_DB)
    }
}

/// The segmenter.
pub struct Segmenter {
    hop: u64,
    a4: f32,
    style: Style,
    stable: u64,
    hold: u64,
    lost: u64,
    merge: u64,
    pending: u64,
    /// A new note's frames count once three quarters of the pitch window are past its onset.
    settle: u64,
    queue: [Heard; QUEUE],
    q_head: usize,
    q_len: usize,
    onsets: [Onset; ONSET_QUEUE],
    o_head: usize,
    o_len: usize,
    note: Option<Note>,
    /// A new note's frames settling, or (with no note) a pitch appearing.
    run: Run,
    /// A held change while a note sounds.
    change: Run,
    /// A chord's onset, and a one-note onset with its note (cents), whose note has not begun yet.
    chord_at: Option<u64>,
    struck_at: Option<(u64, f32)>,
    /// Whether a pitch appearing now comes out of silence: not until a frame without pitch has
    /// passed since a note died away (its own tail, or an older note still ringing under it,
    /// is no new note).
    armed: bool,
    floor: Floor,
}

impl Segmenter {
    /// A segmenter at `rate` for frames every `hop`, from a pitch window of `span` samples.
    pub fn new(rate: f32, hop: usize, span: usize, kind: ListenKind) -> Self {
        let mut s = Self {
            hop: hop as u64,
            a4: 440.0,
            style: Style::of(kind),
            stable: 0,
            hold: 0,
            lost: 0,
            merge: 0,
            pending: 0,
            settle: span as u64 / 4,
            queue: [Heard::default(); QUEUE],
            q_head: 0,
            q_len: 0,
            onsets: [Onset { at: 0, level_db: 0 }; ONSET_QUEUE],
            o_head: 0,
            o_len: 0,
            note: None,
            run: Run::EMPTY,
            change: Run::EMPTY,
            chord_at: None,
            struck_at: None,
            armed: true,
            floor: Floor {
                db: -120.0,
                rise: FLOOR_RISE_DB_PER_S * hop as f32 / rate,
            },
        };
        let ms = |m: f32| samples(m, rate) as u64;
        s.stable = ms(s.style.stable_ms);
        s.hold = ms(s.style.hold_ms);
        s.lost = ms(LOST_MS);
        s.merge = ms(MERGE_MS);
        s.pending = ms(PENDING_MS);
        s
    }

    /// A4's frequency (Hz) the notes are named against.
    pub fn set_a4(&mut self, a4: f32) {
        self.a4 = a4;
    }

    /// An onset, handed on by the onset detector (in order).
    pub fn onset(&mut self, onset: Onset) {
        if self.o_len == ONSET_QUEUE {
            // Never at these rates; the oldest goes.
            self.o_head = (self.o_head + 1) % ONSET_QUEUE;
            self.o_len -= 1;
        }
        self.onsets[(self.o_head + self.o_len) % ONSET_QUEUE] = onset;
        self.o_len += 1;
    }

    /// The onset at `at` was handed on as a chord (by the keys' chroma, in the hop it was
    /// decided — before its note could be told): the note it begins is the chord's.
    pub fn chord(&mut self, at: u64) {
        match &mut self.note {
            Some(n) if n.start.abs_diff(at) < self.merge => n.chord = true,
            _ => self.chord_at = Some(at),
        }
    }

    /// The onset at `at` was heard to strike one note only, at `hz` (by the keys' chroma, in
    /// the hop it was decided — before its note could be told): the pitch followed there is
    /// checked against it.
    pub fn struck(&mut self, at: u64, hz: f32) {
        let cents = cents(hz, self.a4);
        match &mut self.note {
            Some(n) if n.start.abs_diff(at) < self.merge => n.struck = Some(cents),
            _ => self.struck_at = Some((at, cents)),
        }
    }

    /// A pitch frame (in order).
    pub fn heard(&mut self, heard: Heard, out: &mut impl FnMut(Detected)) {
        if self.q_len == QUEUE {
            // Never at these rates: the oldest is taken now.
            let first = self.queue[self.q_head];
            self.q_head = (self.q_head + 1) % QUEUE;
            self.q_len -= 1;
            self.take(first, out);
        }
        self.queue[(self.q_head + self.q_len) % QUEUE] = heard;
        self.q_len += 1;
    }

    /// Takes every frame up to `horizon` — no onset still to come begins before it.
    pub fn advance(&mut self, horizon: u64, out: &mut impl FnMut(Detected)) {
        while self.q_len > 0 && self.queue[self.q_head].at <= horizon {
            let heard = self.queue[self.q_head];
            self.q_head = (self.q_head + 1) % QUEUE;
            self.q_len -= 1;
            self.take(heard, out);
        }
    }

    /// One frame, after the onsets before it.
    fn take(&mut self, h: Heard, out: &mut impl FnMut(Detected)) {
        while self.o_len > 0 && self.onsets[self.o_head].at <= h.at {
            let onset = self.onsets[self.o_head];
            self.o_head = (self.o_head + 1) % ONSET_QUEUE;
            self.o_len -= 1;
            self.begin_at_onset(onset, out);
        }
        self.frame(h, out);
    }

    fn begin_at_onset(&mut self, onset: Onset, out: &mut impl FnMut(Detected)) {
        if let Some(note) = self.note {
            if onset.at < note.start + self.merge {
                // The note just begun (a pitch change heard first, a second flux peak).
                return;
            }
            let midi = note.midi.or_else(|| self.tell_held(note, out));
            if let Some(midi) = midi.filter(|_| !note.chord) {
                out(Detected::NoteOff { at: onset.at, midi });
            }
        }
        let chord = self.chord_at.take_if(|&mut c| c <= onset.at) == Some(onset.at);
        let struck = self
            .struck_at
            .take_if(|&mut (at, _)| at <= onset.at)
            .filter(|&(at, _)| at == onset.at)
            .map(|(_, cents)| cents);
        self.note = Some(Note {
            start: onset.at,
            midi: None,
            cents: 0.0,
            count: 0.0,
            level_db: f32::from(onset.level_db),
            peak_db: f32::MIN,
            last_voiced: onset.at,
            chord,
            struck,
            doubt: false,
        });
        self.run.clear();
        self.change.clear();
    }

    fn frame(&mut self, h: Heard, out: &mut impl FnMut(Detected)) {
        self.floor.update(h.db);
        let loud = h.db >= self.floor.gate();
        if let Some(note) = &mut self.note {
            if h.at >= note.start {
                note.peak_db = note.peak_db.max(h.db);
            }
            if let Some(midi) = note.midi {
                if h.at > note.start && (!loud || h.db < note.peak_db - DROP_DB) {
                    if !note.chord {
                        out(Detected::NoteOff { at: h.at, midi });
                    }
                    self.end();
                    self.armed = false;
                    return;
                }
            } else if h.at >= note.start + self.pending {
                // An onset whose pitch never held steady: told if it held at all, else it was
                // a click, a knock — no note.
                let note = *note;
                if self.tell_held(note, out).is_none() {
                    self.end();
                }
            }
        }
        let pitch = h.pitch.filter(|_| loud);
        let Some(p) = pitch else {
            self.change.clear();
            match self.note {
                None => {
                    self.run.clear();
                    self.armed = true;
                }
                Some(note) => {
                    if let Some(midi) = note.midi {
                        if h.at >= note.last_voiced + self.lost {
                            if !note.chord {
                                out(Detected::NoteOff {
                                    at: note.last_voiced + self.hop,
                                    midi,
                                });
                            }
                            self.end();
                            self.armed = true;
                        }
                    } else if self.run.len > 0 && h.at >= self.run.last + self.lost {
                        // A short note gone before it held steady: told if it held at all.
                        let last = self.run.last;
                        if let Some(midi) = self.tell_held(note, out) {
                            if !note.chord {
                                out(Detected::NoteOff {
                                    at: last + self.hop,
                                    midi,
                                });
                            }
                            self.end();
                            self.armed = true;
                        }
                    }
                }
            }
            return;
        };
        let cents = cents(p.hz, self.a4);
        let style = self.style;
        match self.note {
            None => self.appear(&h, cents, p.clarity, out),
            Some(note) if note.midi.is_none() => {
                if h.at < note.start + self.settle {
                    return;
                }
                self.run.push(&h, cents, p.clarity, style.tolerance_cents);
                if self.run.span(self.hop) >= self.stable {
                    self.tell(note.start, note.level_db, note.peak_db, out);
                }
            }
            Some(mut note) => {
                note.last_voiced = h.at;
                if !note.chord && !note.doubt && (cents - note.cents).abs() >= style.change_cents {
                    self.change
                        .push(&h, cents, p.clarity, style.tolerance_cents);
                    if self.change.span(self.hop) >= self.hold
                        && self.change.clarity() >= APPEAR_CLARITY
                    {
                        let start = self.change.start;
                        if let Some(midi) = note.midi {
                            out(Detected::NoteOff { at: start, midi });
                        }
                        self.run = self.change;
                        self.change.clear();
                        self.begin_held(out);
                        return;
                    }
                } else {
                    self.change.clear();
                    // Follow the note's centre (a voice's vibrato averages out).
                    note.count += 1.0;
                    note.cents += (cents - note.cents) / note.count.min(64.0);
                }
                self.note = Some(note);
            }
        }
    }

    /// A pitch out of silence: a note once it has held — clear, with no onset to vouch for it.
    fn appear(&mut self, h: &Heard, cents: f32, clarity: u8, out: &mut impl FnMut(Detected)) {
        if !self.armed {
            return;
        }
        if clarity < APPEAR_CLARITY {
            self.run.clear();
            return;
        }
        self.run.push(h, cents, clarity, self.style.tolerance_cents);
        if self.run.span(self.hop) >= self.hold {
            self.begin_held(out);
        }
    }

    /// A pitch held [`Style::hold_ms`] (a change, or out of silence) begins a note where the
    /// run began; it is told once the run has held [`Style::stable_ms`] — at once for an
    /// instrument, after a whole vibrato cycle for a voice (whose pitch is then its centre).
    fn begin_held(&mut self, out: &mut impl FnMut(Detected)) {
        let (start, level) = (self.run.start, self.run.loudest);
        if self.run.span(self.hop) >= self.stable {
            self.tell(start, level, level, out);
            return;
        }
        self.note = Some(Note {
            start,
            midi: None,
            cents: 0.0,
            count: 0.0,
            level_db: level,
            peak_db: level,
            last_voiced: self.run.last,
            chord: false,
            struck: None,
            doubt: false,
        });
        self.change.clear();
    }

    /// A note not yet told whose pitch has held [`Style::hold_ms`] — though not
    /// [`Style::stable_ms`] — told now, from what it held (the next onset came, its sound
    /// stopped or its time to settle ran out); its MIDI note, or `None` if it never held.
    fn tell_held(&mut self, note: Note, out: &mut impl FnMut(Detected)) -> Option<u8> {
        if self.run.span(self.hop) < self.hold {
            return self.tell_struck(note, out);
        }
        self.tell(note.start, note.level_db, note.peak_db, out);
        self.note.and_then(|n| n.midi)
    }

    /// A note whose pitch never held, its onset heard to strike one note: that note, told in
    /// doubt; `None` if its onset's note is not known (or is a chord's).
    fn tell_struck(&mut self, note: Note, out: &mut impl FnMut(Detected)) -> Option<u8> {
        let struck = note.struck.filter(|_| !note.chord)?;
        let (midi, cents) = self.name(struck);
        out(told(note.start, midi, cents, note.level_db, DOUBT_CLARITY));
        self.note = Some(Note {
            midi: Some(midi),
            cents: struck,
            doubt: true,
            ..note
        });
        self.run.clear();
        self.change.clear();
        Some(midi)
    }

    /// The settled run becomes the note sounding from `start`, and is told: `level_db` its
    /// level, `peak_db` the loudest it has been.
    fn tell(&mut self, start: u64, level_db: f32, peak_db: f32, out: &mut impl FnMut(Detected)) {
        let median = self.run.median();
        // The note told is the one sounding from `start` (a held change's is a new one).
        let own = self.note.filter(|n| n.start == start);
        let chord = own.is_some_and(|n| n.chord);
        let struck = own.and_then(|n| n.struck);
        // Against the one note struck there: the same, or in doubt — then by its name when the
        // names differ (an octave apart, the pitch heard keeps its own).
        let doubt = struck.is_some_and(|s| (median - s).abs() > 50.0);
        let heard = match struck {
            Some(s) if doubt => {
                let octaves = ((median - s) / 1_200.0).round();
                if (median - s - octaves * 1_200.0).abs() <= 50.0 {
                    median
                } else {
                    s
                }
            }
            _ => median,
        };
        let (midi, cents) = self.name(heard);
        let clarity = if doubt {
            self.run.clarity().min(DOUBT_CLARITY)
        } else {
            self.run.clarity()
        };
        if !chord {
            out(told(start, midi, cents, level_db, clarity));
        }
        self.note = Some(Note {
            start,
            midi: Some(midi),
            cents: median,
            count: self.run.len as f32,
            level_db,
            peak_db: peak_db.max(self.run.loudest),
            last_voiced: self.run.last,
            chord,
            struck,
            doubt,
        });
        self.run.clear();
        self.change.clear();
    }

    /// The MIDI note a pitch `c` cents above MIDI note 0 is named, and how far from it — by way
    /// of its frequency, as [`nearest`] names one.
    fn name(&self, c: f32) -> (u8, f32) {
        nearest(self.a4 * 2f32.powf((c - 6_900.0) / 1_200.0), self.a4)
    }

    fn end(&mut self) {
        self.note = None;
        self.run.clear();
        self.change.clear();
    }

    /// Forgets everything heard.
    pub fn reset(&mut self) {
        self.q_len = 0;
        self.o_len = 0;
        self.chord_at = None;
        self.struck_at = None;
        self.end();
        self.armed = true;
        self.floor.db = -120.0;
    }
}

/// A note told: `midi` at `at`, `cents` from it, `level_db` loud — each rounded and held to its
/// byte's range.
fn told(at: u64, midi: u8, cents: f32, level_db: f32, clarity: u8) -> Detected {
    Detected::Note {
        at,
        midi,
        cents: cents.round().clamp(-50.0, 50.0) as i8,
        level_db: level_db.round().clamp(-128.0, 127.0) as i8,
        clarity,
    }
}
