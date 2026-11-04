//! Live listening (PRD § 6 *Live Listening*, FR-157–166; roadmap Phase 4G): a voice or an
//! instrument heard through a microphone or a cable, followed as it plays — the notes and their
//! pitch, a chord's notes, an acoustic kit's strokes, a voice's syllables, a click come back —
//! so the lessons judge real playing as they judge MIDI.
//!
//! - **Our own deterministic signal processing** (the charter: no AI or ML): a YIN-family pitch
//!   detector, spectral-flux onsets, chroma templates, band energies.
//! - **Streaming and allocation-free:** a [`Listener`] allocates only in [`Listener::new`];
//!   [`Listener::feed`] runs on the audio thread, any block size, and hands each detection to a
//!   callback the moment it is sure of it.
//! - **Placed by sample:** every detection carries the input sample it began on (`at`, counted
//!   from the listener's start or its last [`Listener::reset`]); the plugin turns that into the
//!   song's tick, less the input's calibrated latency (FR-162).
//! - ⛔ **Nothing is kept:** this module reads samples and returns numbers; it writes no file
//!   and holds no more audio than its analysis window (FR-165).

pub mod chords;
pub mod chroma;
pub mod drums;
pub mod fft;
pub mod frames;
pub mod hearing;
pub mod latency;
pub mod onsets;
pub mod pitch;
pub mod segment;
pub mod syllables;
pub mod tuner;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use chords::{Chords, Struck};
use chroma::Strike;
use drums::{Kit, KitRules};
use frames::Frames;
use latency::ClickFinder;
use onsets::Onsets;
use pitch::Yin;
use segment::{Heard, Segmenter, Style};
use syllables::Syllables;
use tuner::{Strings, Tuner, Tuning};

// ─── The thresholds, in one table (plan § 6, risk 4) ────────────────────────────────────────
// Tuned on synthesized sounds; the owner checks real instruments (Live-To-Do § 12).

/// YIN's absolute threshold on `d′`: the first dip under it is the period.
pub(crate) const YIN_THRESHOLD: f32 = 0.12;
/// With no dip under the threshold, the deepest one is a pitch only under this.
pub(crate) const YIN_VOICED: f32 = 0.25;
/// YIN's octave check: a dip at twice the first one's lag, under this share of its depth, is
/// the period (the first was a harmonic's: a woman's A4 on "ah", its second harmonic on her
/// first formant, dips to 0.06–0.11 where the period's dips to 0.02 or less) …
pub(crate) const YIN_OCTAVE: f32 = 0.4;
/// … looked for only when the first dip is no deeper than this (a clean tone's dips are all
/// near zero, and so is a fresh note's over a quieter one ringing an octave below).
pub(crate) const YIN_OCTAVE_FLOOR: f32 = 0.04;
/// The pitch's refinement low-passes at this many times the pitch found (`pitch.rs`): a stiff
/// string's sharp upper partials out, its second kept — at 1.5 times, a lower note still
/// ringing outweighs a new one's fundamental and wobbles it 13 cents.
pub(crate) const REFINE_CUTOFF: f32 = 2.5;
/// Spectral flux: the log compression's gain, `ln(1 + γ·|X|)` (a −40 dBFS partial reads ln 2).
pub(crate) const FLUX_GAMMA: f32 = 100.0;
/// The onset threshold: this many recent frames' median flux (≈ 85 ms at 48 kHz) …
pub(crate) const FLUX_MEDIAN_FRAMES: usize = 16;
/// … times this …
pub(crate) const FLUX_FACTOR: f32 = 1.5;
/// … plus this.
pub(crate) const FLUX_OFFSET: f32 = 0.0015;
/// … and over what the last onset's flux leaves, falling with this time constant (ms): a room's
/// return 55–65 ms after a short stroke (a woodblock, a hat's foot), its flux 15 % of the
/// stroke's, is no stroke of its own.
pub(crate) const FLUX_MEMORY_MS: f32 = 50.0;
/// … a kit's strokes' factor instead: a floor tom struck under a ringing snare rises right at
/// 1.5 times the snare's recent flux.
pub(crate) const KIT_FLUX_FACTOR: f32 = 1.3;
/// A swell (a kit's brush swept across the snare, `onsets.rs`): the band over this (Hz, the
/// brush's noise) …
pub(crate) const SWELL_HZ: f32 = 1_000.0;
/// … climbing from this far over its floor (dB) …
pub(crate) const SWELL_FROM_DB: f32 = 6.0;
/// … to this far (a sweep rises 30 dB and more) …
pub(crate) const SWELL_DB: f32 = 18.0;
/// … over at least this long (ms: a stroke's attack takes a hop) …
pub(crate) const SWELL_MS: f32 = 15.0;
/// … never this far (dB) under its loudest yet (a stroke's tail falls) …
pub(crate) const SWELL_DIP_DB: f32 = 6.0;
/// … out of at least this long (ms) at its floor (a short stroke's room answers it within
/// 60 ms, rising out of the stroke's own tail).
pub(crate) const SWELL_QUIET_MS: f32 = 50.0;
/// An attack: the 10 ms after it hold at least this many times the energy of the 30 ms before
/// (6 dB).
pub(crate) const ATTACK_RATIO: f32 = 4.0;
/// The least time between two onsets (ms).
pub(crate) const ONSET_GAP_MS: f32 = 30.0;
/// An attack quieter than this (dBFS) is no onset.
pub(crate) const ONSET_MIN_DB: f32 = -60.0;
/// How an instrument's pitch is followed into notes: a steady pitch wanders at most 20 cents,
/// a change of 60 held 40 ms is a new note, a new note's pitch holds steady 100 ms before it is
/// told (sooner if the next note comes first). A piano through a microphone wobbles ±20 cents
/// for its first 100 ms as the room's first reflections arrive, and the key before it, still
/// sounding under its damper, pulls it as far: the steady stretch after is the note's pitch.
pub(crate) const INSTRUMENT: Style = Style {
    tolerance_cents: 20.0,
    change_cents: 60.0,
    hold_ms: 40.0,
    stable_ms: 100.0,
};
/// A voice's: wider and longer, for its vibrato — and told only once its pitch has held a whole
/// vibrato cycle (a singer's is 4.5 to 7 Hz, the fixtures' 5.2 and 5.5 Hz), so the median is
/// the note's centre, not wherever the vibrato was in its first 50 ms (up to 30 cents off).
pub(crate) const VOICE: Style = Style {
    tolerance_cents: 80.0,
    change_cents: 60.0,
    hold_ms: 60.0,
    stable_ms: 190.0,
};
/// A note ends this far (dB) under its peak …
pub(crate) const DROP_DB: f32 = 30.0;
/// … or with its pitch lost this long (ms).
pub(crate) const LOST_MS: f32 = 60.0;
/// A note whose pitch the onset's struck chroma disputes — keys still ringing under it, the
/// pitch heard is theirs and its own together (a C5 struck over a D4 reads F3) — is told no
/// clearer than this (its name what was struck, its octave in doubt), and its pitch changing
/// starts no new note until the next onset (a key lifting off it is no new key).
pub(crate) const DOUBT_CLARITY: u8 = 128;
/// An onset this soon (ms) after a note began is that note's.
pub(crate) const MERGE_MS: f32 = 50.0;
/// An onset whose pitch hasn't held this long (ms) is no note.
pub(crate) const PENDING_MS: f32 = 300.0;
/// A pitch with no onset (out of silence) starts a note only this clear (`d′` ≤ 0.1).
pub(crate) const APPEAR_CLARITY: u8 = 230;
/// The noise floor rises at most this fast (dB/s); a note keeps this far (dB) above it …
pub(crate) const FLOOR_RISE_DB_PER_S: f32 = 2.0;
pub(crate) const FLOOR_MARGIN_DB: f32 = 10.0;
/// … and above this (dBFS) — quieter is silence.
pub(crate) const SILENCE_DB: f32 = -65.0;
/// A calibration click stands this many times over the matched filter's noise floor …
pub(crate) const CLICK_SNR: f32 = 6.0;
/// … looks this much like the click (normalised correlation) …
pub(crate) const CLICK_CORRELATION: f32 = 0.5;
/// … and is at least this loud (dBFS).
pub(crate) const CLICK_MIN_DB: f32 = -50.0;
/// A strum's onset chroma (`chroma.rs`, Chords): a 250 ms window, its six strings 8–15 ms apart
/// all in and a guitar's low chord tones told apart; struck-or-ringing read on 43 ms frames, the
/// band at least 1.4 times louder after the onset (a strum, even an up-strum, raises it 1.5
/// times or more; a held chord's beating partials, making an onset where nothing was struck,
/// 1.2); a string counts as struck by its fundamental (held up: [`STRUCK_RATIO`]) or by a
/// partial that rose as much (an up-strum re-plucks a string about as loud as it was ringing).
pub(crate) const STRUMS: Strike = Strike {
    window_ms: 250.0,
    low_hz: 55.0,
    frames: 1,
    jump: 1.4,
    struck: STRUCK_RATIO,
    partials: true,
};
/// Keys struck together (Notes): an 80 ms window, read down to the notes' lowest pitch (a
/// bass's low E's own fundamental claims the harmonics that would read as a chord of E, B and
/// D); struck-or-ringing read on 85 ms frames (a key a tone away resolved), the band at least
/// 1.15 times louder (a held chord's false onset leaves it under 1); a key counts as struck by
/// its fundamental only (the key before it, dying under its damper, shares partials with the
/// new one), risen at least 1.4 times — a hammer's blow: a key struck again over its own ring
/// rises 1.6 times; one ringing on, even struck 100 ms before, reads 0.9 to 1.1 (a key a tone
/// away, struck, leaks into its bins).
pub(crate) const KEYS: Strike = Strike {
    window_ms: 80.0,
    low_hz: 38.0,
    frames: 2,
    jump: 1.15,
    struck: 1.4,
    partials: false,
};
/// Onsets closer than this (ms) are one strum's strings (or one chord's keys): one chord.
pub(crate) const STRUM_MS: f32 = 100.0;
/// The chroma's peaks: down to this far (dB) under the strongest …
pub(crate) const CHROMA_RANGE_DB: f32 = 40.0;
/// … each struck at the onset, not ringing on: a strum's string at least this share as loud
/// just after it as just before (keys: [`KEYS`]). A note dying across the onset (a damper's
/// tail, the room) falls by half; a string struck again — an up-strum's often no louder than
/// its ring — doesn't fall …
pub(crate) const STRUCK_RATIO: f32 = 0.9;
/// … and the loudest note struck is at least this share of the loudest sounding, else nothing
/// tonal was struck (a knock, a key struck again softer than it was ringing: no chord) …
pub(crate) const STRUCK_SHARE: f32 = 0.2;
/// … a peak within this share of a whole harmonic of a note's is that note's (3 %: half a
/// semitone; a stiff string's 8th partial runs 2 % sharp) …
pub(crate) const HARMONIC_TOLERANCE: f32 = 0.03;
/// … a peak under this share of the loudest partial it would claim is not their fundamental
/// (noise, a body's resonance) …
pub(crate) const HARMONIC_SUPPORT: f32 = 0.1;
/// … and the notes are the harmonic series down to this share of the strongest's sum …
pub(crate) const NOTE_SHARE: f32 = 0.05;
/// … and each note's strength log compressed by this gain, `ln(1 + γ·s/s_max) / ln(1 + γ)`.
pub(crate) const CHROMA_GAMMA: f32 = 30.0;
/// The bass: the lowest note at least this share of the strongest.
pub(crate) const BASS_SHARE: f32 = 0.2;
/// A chord template's weights: each tone, its 2nd, 3rd (its fifth) and 4th harmonics.
pub(crate) const CHORD_HARMONICS: [f32; 4] = [1.0, 0.5, 0.33, 0.25];
/// A chord is named only this far (cosine) ahead of the best of other names; else unsure.
pub(crate) const CHORD_MARGIN: f32 = 0.05;
/// A note's onset holds a chord (Notes) with two pitch classes or more this strong (of the
/// strongest).
pub(crate) const CHORD_STRONG: f32 = 0.5;
/// A chord holds at most this many names that strong; more is noise (a room's, or an input
/// opened on it).
pub(crate) const CHORD_NAMES: usize = 6;
/// An acoustic kit's rules (`drums.rs`), read off the Studio kit's every sound, layer and round
/// robin through `kit-strokes`' microphone (its overheads and room), its grooves, and its hats
/// struck 100 to 500 ms after a snare, a kick, a kick with the hats and a tom, plain or
/// accented: each piece on its own, so one stroke can hold several. Each threshold sits inside
/// the span (in brackets, dB unless said) over which every one of those is heard right; past
/// its edges, what is heard wrong first.
pub(crate) const KIT: KitRules = KitRules {
    // [5, 7]: under, a kick's tail swelling 100 ms on is heard as struck; over, a snare struck
    // over the ring before it loses its shell.
    rise: 6.0,
    // [−40, −4.5] (a kick with the hats holds −4.2 and up); the centroid [68, 129] Hz (the
    // kicks' up to 67.9, a floor tom's 129.8 and up).
    kick_low: -6.0,
    kick_hz: 95.0,
    // [−11, −7] (a brushed snare's −6.7 and up, a china cymbal's −11.3 and under); the flatness
    // [0.0015, 0.0095] (a ghost snare after the hats 0.0095 and up, a tom's or a timbale's under
    // 0.0015).
    snare_body: -9.0,
    noise: 0.005,
    // The click [−40, −1] (a cross-stick's −0.6 and up); the shell between [−13, −11] and
    // [−9.5, −7.5] (a cross-stick's −10.8 to −9.6, a cowbell's −13.4 and under, a timbale's −7.5
    // and up); the wires between [−40, −23.5] and [−20, 40] (a cross-stick's −23.3 to −20.5).
    click: -2.0,
    click_body: [-12.0, -8.5],
    click_wires: [-25.0, -17.0],
    // [0.06, 0.085] (a brush sweep over 0.085, a hat's foot under 0.06); [4.5, 8.5] dB (a brush
    // sweep's 8.5 and up, a hat over a kick's or a tom's ring under 4.5).
    sweep_noise: 0.07,
    sweep_swell: 6.0,
    // The shell [−31.5, −25] (an open hat's −31.7 and under, a splash cymbal's −24.6 and up);
    // the sizzle [−40, −6] (a hat's −6.8 and up after any stroke); the mid [−15, −13] (a hat's
    // −12.7 and up where heard, a shaker's −15.1 and under); the attack's flatness
    // [0.005, 0.085] (a hat's 0.087 and up after any stroke, a triangle's or claves' 0.001 and
    // under).
    hat_body: -28.0,
    hat_sizzle: -10.0,
    hat_mid: -14.0,
    hat_noise: 0.04,
    // [−20, 40] (a hat's foot −20.1 and under); [−7.5, −4] (a hat's foot −3.6 and up, a splash
    // cymbal under −7.5); [−40, −11.5] (a splashed hat's −11.1 and up); [0, 0.042] (a hat's foot
    // 0.043 and up); [5.5, 7] dB (a hat's foot 7.2 and up, a crash cymbal's 5.3); [4.5, 20] dB (a
    // hat's foot's top swelling up to 4.3).
    chick_low: -15.0,
    chick_mid: -6.0,
    chick_sizzle: -15.0,
    chick_noise: 0.02,
    chick_rise: 6.0,
    chick_swell: 6.0,
    // [−20.5, −12.5] (a kick alone −20.9 and under, with the hats −12.3 and up).
    under_kick: -16.0,
    // [−11, −10] (an accented snare alone −11.3 and under, with a hat −9.9 and up); the swell
    // [0, 4.5] dB (a snare with a hat −0.3 and under, a brushed snare as bright there 4.5 and up).
    under_snare: -10.5,
    under_snare_swell: 2.0,
};
/// A syllable's nucleus stands this far (dB) over the valley before it …
pub(crate) const SYLLABLE_PROMINENCE_DB: f32 = 6.0;
/// … is at least this loud in the speech band (dBFS) …
pub(crate) const SYLLABLE_MIN_DB: f32 = -50.0;
/// … and this far (ms) from the last; its vowel's onset is looked for this far (ms) before it.
pub(crate) const SYLLABLE_GAP_MS: f32 = 70.0;
pub(crate) const SYLLABLE_RISE_MS: f32 = 80.0;
/// A syllable's onset: where the speech band's energy reaches this share of its nucleus's — its
/// vowel's attack under way (a half lands 4–7 ms late and a quarter 3 ms, the formants still
/// ringing up and the glottal pulses 8 ms apart).
pub(crate) const SYLLABLE_ONSET_SHARE: f32 = 0.15;

/// What a listener listens for — only that kind's detectors run (PRD § 7's budget).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ListenKind {
    /// One note at a time from an instrument, and its chords (the piano, reading, theory).
    #[default]
    Notes,
    /// One note at a time from a voice (ear training's sung answers): a wider vibrato, an octave
    /// a lesson may fold.
    Sung,
    /// A strummed or struck chord's notes (FR-159).
    Chords,
    /// An acoustic kit's strokes: the kick, the snare, the hi-hat, anything else (FR-160).
    Kit,
    /// A voice's syllables, at their vowels (FR-161).
    Syllables,
    /// Any onset (a clap, a tap, a one-key rhythm).
    Onsets,
    /// The tuner: the pitch, steadied, and no notes (FR-163).
    Tuner,
    /// The latency calibration: the clicks come back (FR-162).
    Latency,
}

/// One thing heard, at the input sample it began on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Detected {
    /// A note began: its nearest MIDI note, how far from it (cents), how loud (dBFS, rounded)
    /// and how clear its pitch was (0 none … 255 a pure tone).
    Note {
        at: u64,
        midi: u8,
        cents: i8,
        level_db: i8,
        clarity: u8,
    },
    /// The note `midi` ended.
    NoteOff { at: u64, midi: u8 },
    /// A chord's onset chroma: the twelve pitch classes' strengths from C (0 … 255, the
    /// strongest 255), and its bass's pitch class (0 = C) — what names a D sus4 apart from the
    /// G sus2 of the same names ([`chords::name_over`]).
    Chord {
        at: u64,
        chroma: [u8; 12],
        bass: Option<u8>,
        level_db: i8,
    },
    /// An acoustic kit's stroke: which of the kick, the snare and the hi-hat it holds (several
    /// at once), or something else.
    Stroke {
        at: u64,
        kick: bool,
        snare: bool,
        hat: bool,
        other: bool,
        level_db: i8,
    },
    /// An onset: a syllable's vowel, a clap, a tap.
    Onset { at: u64, level_db: i8 },
    /// A calibration click come back.
    Click { at: u64 },
}

impl Detected {
    /// The input sample it began on.
    pub fn at(&self) -> u64 {
        match *self {
            Self::Note { at, .. }
            | Self::NoteOff { at, .. }
            | Self::Chord { at, .. }
            | Self::Stroke { at, .. }
            | Self::Onset { at, .. }
            | Self::Click { at } => at,
        }
    }
}

/// A listener: one kind's detectors over a mono input at `rate` Hz.
///
/// Every detector any kind needs is built in [`Listener::new`], so [`Listener::set_kind`]
/// allocates nothing either; each hop runs only the kind's own (PRD § 7's budget):
///
/// | Kind | Runs | Hands on |
/// |---|---|---|
/// | Notes | the spectrum, the onsets, YIN (from 38 Hz), the segmenter, the onsets' chroma (80 ms) | `Note`, `NoteOff`, and `Chord` where an onset holds several notes |
/// | Sung | the spectrum, the onsets, YIN (from 70 Hz), the segmenter | `Note`, `NoteOff` |
/// | Chords | the spectrum, the onsets, the onsets' chroma (250 ms) | `Chord` per strum |
/// | Kit | the spectrum, the onsets (and the swells), the strokes' bands | `Stroke` |
/// | Syllables | the speech band's envelope, YIN at each nucleus | `Onset` per syllable |
/// | Onsets | the spectrum, the onsets | `Onset` |
/// | Tuner | YIN | nothing: [`Listener::tuning`] |
/// | Latency | the click finder | `Click` |
pub struct Listener {
    rate: f32,
    kind: ListenKind,
    /// Input samples taken since the start or the last reset.
    seen: u64,
    frames: Frames,
    onsets: Onsets,
    /// YIN over an instrument's range (Notes, Tuner) and a voice's (Sung).
    yin_low: Yin,
    yin_voice: Yin,
    segment: Segmenter,
    tuner: Tuner,
    clicks: ClickFinder,
    /// A strum's chords (Chords) and the chords among the notes (Notes).
    strums: Chords,
    keys: Chords,
    kit: Kit,
    syllables: Syllables,
}

impl Listener {
    /// A listener for `kind` at `rate` Hz (8 kHz to 192 kHz). Allocates every buffer it will
    /// ever need — call it off the audio thread.
    // ⚠ `pitch::range` has a range for every pitched kind, and only those are asked for.
    #[allow(clippy::expect_used)]
    pub fn new(rate: f32, kind: ListenKind) -> Self {
        let rate = rate.clamp(8_000.0, 192_000.0);
        let (frame, hop) = frames::sizes(rate);
        let onsets = Onsets::new(rate, frame, hop);
        let yin = |kind| {
            let (lo, hi) = pitch::range(kind).expect("a pitched kind");
            Yin::new(rate, lo, hi)
        };
        let yin_low = yin(ListenKind::Notes);
        let yin_voice = yin(ListenKind::Sung);
        let clicks = ClickFinder::new(rate, hop);
        let strums = Chords::new(rate, STRUMS, STRUM_MS, true);
        let keys = Chords::new(rate, KEYS, MERGE_MS, false);
        let lag = onsets.lag();
        let kit = Kit::new(rate, lag);
        let syllables = Syllables::new(rate, hop);
        let history = onsets
            .history()
            .max(yin_low.reach())
            .max(yin_voice.reach())
            .max(clicks.history())
            .max(strums.reach(lag))
            .max(keys.reach(lag))
            .max(kit.reach())
            .max(syllables.reach())
            + hop;
        let mut listener = Self {
            rate,
            kind,
            seen: 0,
            frames: Frames::new(rate, history),
            onsets,
            segment: Segmenter::new(rate, hop, yin_low.span(), kind),
            yin_low,
            yin_voice,
            tuner: Tuner::new(rate, hop),
            clicks,
            strums,
            keys,
            kit,
            syllables,
        };
        listener.set_kind(kind);
        listener
    }

    /// Its sample rate.
    pub fn rate(&self) -> f32 {
        self.rate
    }

    /// What it listens for.
    pub fn kind(&self) -> ListenKind {
        self.kind
    }

    /// Input samples taken since the start or the last reset.
    pub fn seen(&self) -> u64 {
        self.seen
    }

    /// **Audio thread.** `mono` heard: each detection it is sure of, in order, to `out`. Never
    /// allocates; any block size gives the same detections.
    pub fn feed(&mut self, mono: &[f32], out: &mut impl FnMut(Detected)) {
        for &x in mono {
            self.seen += 1;
            // A non-finite sample would poison the filters for good.
            let x = if x.is_finite() { x } else { 0.0 };
            if self.frames.push(x) {
                self.hop(out);
            }
        }
    }

    /// One hop's analysis: only the kind's own detectors.
    fn hop(&mut self, out: &mut impl FnMut(Detected)) {
        match self.kind {
            ListenKind::Notes | ListenKind::Sung => {
                self.frames.analyse();
                let notes = self.kind == ListenKind::Notes;
                let (segment, keys, frames) = (&mut self.segment, &mut self.keys, &self.frames);
                self.onsets.frame(frames, &mut |o| {
                    segment.onset(o);
                    if notes {
                        keys.onset(frames, o, out);
                        keys_struck(segment, keys);
                    }
                });
                let sung = self.kind == ListenKind::Sung;
                let span = if sung {
                    self.yin_voice.span()
                } else {
                    self.yin_low.span()
                };
                let at = self.frames.end().saturating_sub(span as u64 / 2);
                let db = self.level(at);
                // ⚠ **No pitch looked for in a silent hop**, as the tuner does: the segmenter
                // never takes a pitch under its gate, which is never under `SILENCE_DB`
                // (`segment::Floor::gate`), so YIN — the hop's heaviest work — is skipped there
                // and the notes come out the same (425.1's `/simplify`, for the budget).
                let pitch = if db >= SILENCE_DB {
                    let yin = if sung {
                        &mut self.yin_voice
                    } else {
                        &mut self.yin_low
                    };
                    yin.estimate(&self.frames)
                } else {
                    None
                };
                self.segment.heard(Heard { at, pitch, db }, out);
                let horizon = self.horizon();
                self.segment.advance(horizon, out);
                if notes {
                    self.keys.hop(&self.frames, horizon, out);
                    keys_struck(&mut self.segment, &mut self.keys);
                }
            }
            ListenKind::Chords => {
                self.frames.analyse();
                let (strums, frames) = (&mut self.strums, &self.frames);
                self.onsets
                    .frame(frames, &mut |o| strums.onset(frames, o, out));
                self.strums.hop(&self.frames, self.horizon(), out);
            }
            ListenKind::Kit => {
                self.frames.analyse();
                self.kit.track(&self.frames);
                let (kit, frames) = (&mut self.kit, &self.frames);
                self.onsets
                    .frame(frames, &mut |o| kit.onset(frames, o, out));
                self.kit.hop(&self.frames, self.horizon(), out);
            }
            ListenKind::Syllables => self.syllables.hop(&self.frames, out),
            ListenKind::Onsets => {
                self.frames.analyse();
                self.onsets.frame(&self.frames, &mut |o| {
                    out(Detected::Onset {
                        at: o.at,
                        level_db: o.level_db,
                    });
                });
            }
            ListenKind::Tuner => {
                let at = self
                    .frames
                    .end()
                    .saturating_sub(self.yin_low.span() as u64 / 2);
                let pitch = if self.level(at) >= SILENCE_DB {
                    self.yin_low.estimate(&self.frames)
                } else {
                    None
                };
                self.tuner.reading(pitch);
            }
            ListenKind::Latency => {
                self.clicks
                    .hop(&self.frames, &mut |at| out(Detected::Click { at }));
            }
        }
    }

    /// Every onset still to come begins after this sample.
    fn horizon(&self) -> u64 {
        self.frames.end().saturating_sub(self.onsets.lag())
    }

    /// The level (dBFS) of the hop centred on sample `at`.
    fn level(&self, at: u64) -> f32 {
        let hop = self.frames.hop() as u64;
        let start = at.saturating_sub(hop / 2);
        let sum: f64 = (start..start + hop)
            .map(|i| f64::from(self.frames.sample(i)).powi(2))
            .sum();
        frames::db(sum / hop as f64)
    }

    /// Listens for `kind` from now on (what it was following is let go). Allocates nothing.
    pub fn set_kind(&mut self, kind: ListenKind) {
        self.onsets.set_factor(if kind == ListenKind::Kit {
            KIT_FLUX_FACTOR
        } else {
            FLUX_FACTOR
        });
        self.onsets.set_swells(kind == ListenKind::Kit);
        self.kind = kind;
        let span = if kind == ListenKind::Sung {
            self.yin_voice.span()
        } else {
            self.yin_low.span()
        };
        self.segment = Segmenter::new(self.rate, self.frames.hop(), span, kind);
        self.segment.set_a4(self.tuner.a4());
        self.reset();
    }

    /// A4's frequency (Hz, held within [`tuner::A4_RANGE`]) the notes and the tuner are named
    /// against.
    pub fn set_a4(&mut self, a4: f32) {
        self.tuner.set_a4(a4);
        let a4 = self.tuner.a4();
        self.segment.set_a4(a4);
        self.strums.set_a4(a4);
        self.keys.set_a4(a4);
    }

    /// Whose open strings the tuner names (`None`: only the note).
    pub fn set_strings(&mut self, strings: Option<Strings>) {
        self.tuner.set_strings(strings);
    }

    /// The tuner's reading now ([`ListenKind::Tuner`]; `None` while nothing has a pitch).
    pub fn tuning(&self) -> Option<Tuning> {
        self.tuner.tuning()
    }

    /// Forgets what it heard; `at` counts from 0 again.
    pub fn reset(&mut self) {
        self.seen = 0;
        self.frames.reset();
        self.onsets.reset();
        self.segment.reset();
        self.tuner.reset();
        self.clicks.reset();
        self.strums.reset();
        self.keys.reset();
        self.kit.reset();
        self.syllables.reset();
    }
}

/// What the keys' last onset struck, followed by the notes (Notes): a chord handed on — the note
/// its onset begins is the chord's (never told) — or one note, the pitch heard there checked
/// against it.
fn keys_struck(segment: &mut Segmenter, keys: &mut Chords) {
    match keys.take_struck() {
        Some(Struck::Chord(at)) => segment.chord(at),
        Some(Struck::One { at, hz }) => segment.struck(at, hz),
        None => {}
    }
}

/// Everything `samples` (mono, at `rate` Hz) holds for `kind`, as a listener fed them in one
/// block hears it — the tests', and Phase 7's audio import.
pub fn analyse(samples: &[f32], rate: f32, kind: ListenKind) -> Vec<Detected> {
    let mut listener = Listener::new(rate, kind);
    let mut out = Vec::new();
    listener.feed(samples, &mut |d| out.push(d));
    out
}
