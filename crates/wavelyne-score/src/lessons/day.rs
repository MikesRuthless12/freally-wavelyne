//! A Day file, as written (`core/data/lessons/FORMAT.md`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::drummap::{note_of, KitPiece};
use crate::sticking::kit::Implement;

/// The view a step is shown in: the stage's own.
pub use crate::model::View;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DayFile {
    pub day: u16,
    pub title: String,
    pub minutes: u8,
    #[serde(default)]
    pub review: bool,
    #[serde(default)]
    pub checkpoint: bool,
    /// The exercise whose check passes the Day (FR-099).
    pub gate: String,
    #[serde(rename = "step")]
    pub steps: Vec<Step>,
    #[serde(rename = "exercise", default)]
    pub exercises: Vec<Exercise>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Step {
    Read {
        text: String,
    },
    Watch {
        exercise: String,
        #[serde(default)]
        view: Option<View>,
        #[serde(default)]
        slow: bool,
        #[serde(default)]
        memory: bool,
        #[serde(default)]
        text: Option<String>,
    },
    Try {
        exercise: String,
        #[serde(default)]
        memory: bool,
        #[serde(default)]
        text: Option<String>,
    },
    Timed {
        exercise: String,
        #[serde(default = "three")]
        reps: u8,
        #[serde(default)]
        memory: bool,
        #[serde(default)]
        text: Option<String>,
    },
    Perform {
        exercise: String,
        #[serde(default)]
        memory: bool,
        #[serde(default)]
        text: Option<String>,
    },
    /// An ear drill asked question by question (PRD FR-125): the stage plays a question, the
    /// learner answers it on the keys (the sheet and the guides hidden but for a given note),
    /// then the next; passed when enough are answered right first time.
    Ask {
        exercise: String,
        #[serde(default)]
        text: Option<String>,
    },
    Review {
        /// `day-NNN/<exercise>`, or `due` for the spaced review's pick.
        item: String,
        #[serde(default)]
        text: Option<String>,
    },
    Break {
        text: String,
    },
    Free {
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        seconds: Option<u16>,
        /// A backing the stage loops while you play.
        #[serde(default)]
        exercise: Option<String>,
    },
    /// A making step (PRD FR-127): work done in a tool under the stage, checked by its targets
    /// when the learner asks; never gated on taste — every target may be marked intended.
    Make {
        /// Its name in the Day (a gate may name it).
        id: String,
        tool: Tool,
        text: String,
        /// The example it starts from, when the learner's work is empty or they ask for it.
        #[serde(default)]
        start: Option<Start>,
        /// A timer, in minutes (object writing's ten).
        #[serde(default)]
        minutes: Option<u8>,
        /// The craft checks run on the work (`make::Target`).
        #[serde(default)]
        targets: Vec<String>,
    },
    /// The Nashville chart of a generated song (PRD FR-126): shown, nothing checked.
    Chart {
        #[serde(default)]
        text: Option<String>,
        /// The style the song is generated in: a genre's or an artist's id.
        style: String,
        seed: u64,
    },
}

/// The tool a making step opens under the stage.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    /// The Song view: the learner's working song (FR-132).
    Song,
    /// The Song view with its lyric lane open (FR-128).
    Lyrics,
    /// The Song view with the flow grid open (FR-130).
    Flow,
    /// The Mixer, over a lesson loop (FR-134).
    Mixer,
    /// A page of free writing: title lists, object writing (kept with the learner's work).
    Notebook,
}

impl Tool {
    /// Whether the tool's work is the learner's working song (the Song view, its lyric lane or
    /// its flow grid).
    pub fn on_song(self) -> bool {
        matches!(self, Self::Song | Self::Lyrics | Self::Flow)
    }
}

/// What a making step starts from: a song or loop generated in a style, at a seed.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Start {
    pub style: String,
    pub seed: u64,
    /// The whole song in its style's form (the Song view); otherwise the style's loop.
    #[serde(default)]
    pub song: bool,
    /// Bars of the loop (the mixer's), 4, 8 or 16.
    #[serde(default)]
    pub bars: Option<u8>,
}

fn three() -> u8 {
    3
}

impl Step {
    /// The exercise this step plays or checks, if any.
    pub fn exercise(&self) -> Option<&str> {
        match self {
            Step::Watch { exercise, .. }
            | Step::Try { exercise, .. }
            | Step::Timed { exercise, .. }
            | Step::Perform { exercise, .. }
            | Step::Ask { exercise, .. } => Some(exercise),
            Step::Free { exercise, .. } => exercise.as_deref(),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Step::Read { text } | Step::Break { text } | Step::Make { text, .. } => Some(text),
            Step::Watch { text, .. }
            | Step::Try { text, .. }
            | Step::Timed { text, .. }
            | Step::Perform { text, .. }
            | Step::Review { text, .. }
            | Step::Free { text, .. }
            | Step::Ask { text, .. }
            | Step::Chart { text, .. } => text.as_deref(),
        }
    }

    /// Whether the learner's playing is checked here.
    pub fn checks(&self) -> bool {
        matches!(
            self,
            Step::Try { .. } | Step::Timed { .. } | Step::Perform { .. } | Step::Ask { .. }
        )
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ladder {
    pub from: u16,
    pub to: u16,
    pub step: u16,
}

/// Which hands play: an exercise as written, or the learner's while practising.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum Hands {
    Right,
    Left,
    Both,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Hand {
    Right,
    Left,
    Both,
    Any,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exercise {
    pub id: String,
    pub tempo: u16,
    #[serde(default = "four_four")]
    pub meter: (u8, u8),
    #[serde(default)]
    pub pickup: u32,
    #[serde(default)]
    pub ladder: Option<Ladder>,
    #[serde(default)]
    pub swing: bool,
    #[serde(default)]
    pub ottava: bool,
    #[serde(default)]
    pub rit: u8,
    #[serde(default)]
    pub breathe: Vec<u16>,
    #[serde(default)]
    pub round: u8,
    #[serde(default)]
    pub drop: bool,
    #[serde(default)]
    pub along: Option<Hands>,
    #[serde(default)]
    pub lead: bool,
    #[serde(default)]
    pub pattern: Option<Pattern>,
    #[serde(default)]
    pub shift: i8,
    /// While the sheet and the guides are hidden (`memory`), the notes still shown: the first
    /// of every bar (an ear drill's given note).
    #[serde(default)]
    pub given: Option<Given>,
    /// Where the click sounds while a take is played (the rhythm course's drop-out ladder).
    #[serde(default)]
    pub click: Option<Click>,
    /// The key its sheet is written in (`"F"`, `"Dm"`): its source's own when left out, and
    /// for written lines the key whose scale holds the most of their notes.
    #[serde(default)]
    pub key: Option<String>,
    // Exactly one source (checked by `check::course`).
    #[serde(default)]
    pub right: Option<String>,
    #[serde(default)]
    pub left: Option<String>,
    #[serde(default)]
    pub classic: Option<String>,
    #[serde(default)]
    pub bars: Option<(u16, u16)>,
    #[serde(default)]
    pub hands: Option<Hands>,
    #[serde(default)]
    pub five: Option<Five>,
    #[serde(default)]
    pub scale: Option<ScaleSource>,
    #[serde(default)]
    pub arpeggio: Option<ArpeggioSource>,
    #[serde(default)]
    pub chords: Option<ChordsSource>,
    #[serde(default)]
    pub drill: Option<Drill>,
    #[serde(default)]
    pub rhythm: Option<Rhythm>,
    #[serde(default)]
    pub read: Option<ReadSource>,
    /// Sight-reading from the stream, at the Day's level or the one named (FR-123).
    #[serde(default)]
    pub sight: Option<SightSource>,
    /// An ear drill, generated by rule (FR-125).
    #[serde(default)]
    pub ear: Option<super::ear::EarSource>,
    /// A drum pattern on the pads (FR-143).
    #[serde(default)]
    pub pads: Option<PadsSource>,
    /// A drum pattern on the drum kit, hands and feet (FR-155).
    #[serde(default)]
    pub kit: Option<KitSource>,
    /// A guitar's line or chords written as TAB (TASK-265): `"3:2 q 1, 3:4 q 3 H | …"`.
    #[serde(default)]
    pub tab: Option<String>,
    /// A chord shape strummed or fingerpicked through its bars (TASK-265).
    #[serde(default)]
    pub shape: Option<super::tab::ShapeSource>,
    /// A bass line written as the bass's TAB (TASK-266): `"4:0 q i, 3:2 q m | …"`, 1 the G …
    /// 4 the E.
    #[serde(default)]
    pub bass: Option<String>,
    /// How a guitar's picking hand plays it: `strum`, `pick`, `fingers` or `palmMute` — or a
    /// bass's: `fingerBass`, `slap` or `pizzicato` (the instrument's own way when not said).
    #[serde(default)]
    pub picking: Option<crate::arrange::guitar::Picking>,
    /// The fingers a pad exercise is played with (FR-139); all of them when not said.
    #[serde(default)]
    pub fingers: Option<crate::model::PadFingers>,
    #[serde(default)]
    pub check: Option<Check>,
}

/// A drum pattern on the pads (FR-143): a grid line per kit piece, a step a character — `x` a
/// hit, `X` an accent, `g` a ghost note, `.` a rest (`|` and spaces only for the eye) — `steps`
/// to a bar (16 sixteenths, the default; 8 eighths; 12 eighth-note triplets; 4 quarters), and
/// the hands' sticking, a token a hit in time order (`R` or `L`, a finger after it if the Day
/// names one, `-` for the planner's choice). Only the pieces both pad layouts carry.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadsSource {
    #[serde(default = "sixteen")]
    pub steps: u8,
    #[serde(default)]
    pub kick: Option<String>,
    #[serde(default)]
    pub sidestick: Option<String>,
    #[serde(default)]
    pub snare: Option<String>,
    #[serde(default)]
    pub clap: Option<String>,
    #[serde(default)]
    pub floor: Option<String>,
    #[serde(default)]
    pub hat: Option<String>,
    #[serde(default)]
    pub tom3: Option<String>,
    #[serde(default)]
    pub openhat: Option<String>,
    #[serde(default)]
    pub tom2: Option<String>,
    #[serde(default)]
    pub crash: Option<String>,
    #[serde(default)]
    pub tom1: Option<String>,
    #[serde(default)]
    pub ride: Option<String>,
    #[serde(default)]
    pub sticking: Option<String>,
}

fn sixteen() -> u8 {
    16
}

/// A drum pattern on the drum kit (FR-155): as [`PadsSource`]'s grid — a line per kit piece, a
/// step a character (`x` a hit, `X` an accent, `g` a ghost note, `.` a rest) — over every piece
/// of the kit; the hands' sticking for the hand hits only, a token each in time order (`R`, `L`,
/// or `-` for the planner's choice); and, for a double pedal, the feet's for the kick hits
/// (`R` the right foot, `L` the left on the second pedal).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitSource {
    #[serde(default = "sixteen")]
    pub steps: u8,
    #[serde(default)]
    pub kick: Option<String>,
    #[serde(default)]
    pub snare: Option<String>,
    #[serde(default)]
    pub crossstick: Option<String>,
    #[serde(default)]
    pub rimshot: Option<String>,
    #[serde(default)]
    pub hat: Option<String>,
    #[serde(default)]
    pub openhat: Option<String>,
    #[serde(default)]
    pub pedalhat: Option<String>,
    #[serde(default)]
    pub tom1: Option<String>,
    #[serde(default)]
    pub tom2: Option<String>,
    #[serde(default)]
    pub tom3: Option<String>,
    #[serde(default)]
    pub tom4: Option<String>,
    #[serde(default)]
    pub crash: Option<String>,
    #[serde(default)]
    pub crash2: Option<String>,
    #[serde(default)]
    pub ride: Option<String>,
    #[serde(default)]
    pub bell: Option<String>,
    #[serde(default)]
    pub splash: Option<String>,
    #[serde(default)]
    pub china: Option<String>,
    #[serde(default)]
    pub cowbell: Option<String>,
    #[serde(default)]
    pub sticking: Option<String>,
    #[serde(default)]
    pub feet: Option<String>,
    /// What the hands hold (FR-149): sticks unless the Day says.
    #[serde(default)]
    pub implement: Implement,
    /// The left hand on the hats (the hands uncrossed).
    #[serde(default)]
    pub open_handed: bool,
}

impl KitSource {
    /// Each line given, by its piece's General MIDI note ([`note_of`]), low to high.
    pub fn lines(&self) -> Vec<(u8, &str)> {
        [
            (KitPiece::Kick, &self.kick),
            (KitPiece::CrossStick, &self.crossstick),
            (KitPiece::Snare, &self.snare),
            (KitPiece::Rimshot, &self.rimshot),
            (KitPiece::Tom4, &self.tom4),
            (KitPiece::HatClosed, &self.hat),
            (KitPiece::HatPedal, &self.pedalhat),
            (KitPiece::Tom3, &self.tom3),
            (KitPiece::HatOpen, &self.openhat),
            (KitPiece::Tom2, &self.tom2),
            (KitPiece::CrashLeft, &self.crash),
            (KitPiece::Tom1, &self.tom1),
            (KitPiece::Ride, &self.ride),
            (KitPiece::China, &self.china),
            (KitPiece::RideBell, &self.bell),
            (KitPiece::Splash, &self.splash),
            (KitPiece::Cowbell, &self.cowbell),
            (KitPiece::CrashRight, &self.crash2),
        ]
        .into_iter()
        .filter_map(|(piece, line)| line.as_deref().map(|l| (note_of(piece), l)))
        .collect()
    }
}

impl PadsSource {
    /// Each line given, by its piece's General MIDI note: the kick 36, the side stick 37, the
    /// snare 38, the clap 39, the floor tom 41, the closed hat 42, the low tom 45, the open hat
    /// 46, the mid tom 47, the crash 49, the high tom 50 and the ride 51 — on a pad in both
    /// layouts (`padmap::Layout`).
    pub fn lines(&self) -> Vec<(u8, &str)> {
        [
            (36, &self.kick),
            (37, &self.sidestick),
            (38, &self.snare),
            (39, &self.clap),
            (41, &self.floor),
            (42, &self.hat),
            (45, &self.tom3),
            (46, &self.openhat),
            (47, &self.tom2),
            (49, &self.crash),
            (50, &self.tom1),
            (51, &self.ride),
        ]
        .into_iter()
        .filter_map(|(note, line)| line.as_deref().map(|l| (note, l)))
        .collect()
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Given {
    /// The first note of every bar.
    First,
}

/// The click's stages, from every beat to none (FR-124): the timing check is the same in all.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Click {
    /// Every beat.
    All,
    /// Beats two and four (of a four-beat bar; every beat but the first of any other).
    TwoFour,
    /// The first beat of every bar.
    One,
    /// The first beat of every other bar.
    BarTwo,
    /// The count-in bar only, then nothing.
    First,
    /// None at all (the count-in still counts in).
    None,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SightSource {
    /// The stream's level (1–12); the Day's own when left out (`reading::level_of_day`).
    #[serde(default)]
    pub level: Option<u8>,
    pub seed: u64,
}

fn four_four() -> (u8, u8) {
    (4, 4)
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    Major,
    Minor,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
    Chromatic,
    MajorPentatonic,
    MinorPentatonic,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum FivePattern {
    UpDown,
    Up,
    Down,
    Thirds,
    Each,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Five {
    pub key: String,
    pub mode: Mode,
    pub hand: Hands,
    pub pattern: FivePattern,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Len {
    #[serde(rename = "w")]
    Whole,
    #[serde(rename = "h")]
    Half,
    #[serde(rename = "q")]
    Quarter,
    #[serde(rename = "e")]
    Eighth,
    #[serde(rename = "s")]
    Sixteenth,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScaleSource {
    pub key: String,
    pub mode: Mode,
    pub octaves: u8,
    pub hand: Hands,
    #[serde(default)]
    pub contrary: bool,
    pub length: Len,
    /// Hands together a third (a tenth) or a sixth apart: `3` or `6`.
    #[serde(default)]
    pub apart: Option<u8>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Span {
    Fifth,
    Octave,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArpeggioSource {
    pub key: String,
    pub mode: Mode,
    pub octaves: u8,
    pub hand: Hands,
    pub span: Span,
    /// The chord broken: the key's triad, or a seventh built on the key's root.
    #[serde(default)]
    pub chord: ArpChord,
    /// The inversion it starts from (0 root position, 1 first, 2 second, 3 third).
    #[serde(default)]
    pub inversion: u8,
    /// Each note's length (eighths when left out).
    #[serde(default)]
    pub length: Option<Len>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ArpChord {
    #[default]
    Triad,
    #[serde(rename = "dominant-7")]
    Dominant7,
    #[serde(rename = "diminished-7")]
    Diminished7,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Pattern {
    Blocked,
    Broken,
    Waltz,
    Alberti,
    Fifths,
    Sixeight,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChordsSource {
    pub key: String,
    #[serde(default)]
    pub mode: Option<Mode>,
    /// One Roman numeral per bar; two in a bar joined by `-`.
    #[serde(default)]
    pub progression: String,
    /// Or the same in Nashville numbers (`"1 4 5 1"`, `"6- 4 1 5"`; two in a bar joined by
    /// `_`): one of the two.
    #[serde(default)]
    pub numbers: Option<String>,
    pub hand: Hands,
    pub pattern: Pattern,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drill {
    /// Letters (`"C"`, `"F#"`) check the pitch class; keys (`"E4"`) the key.
    pub find: Vec<String>,
    /// Where the keys may be found: the whole keyboard unless the Day says.
    #[serde(default = "whole_keyboard")]
    pub range: (String, String),
    pub hand: Hand,
    pub count: u8,
}

fn whole_keyboard() -> (String, String) {
    ("A0".into(), "C8".into())
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rhythm {
    pub key: String,
    pub pattern: String,
    /// A second rhythm for the left hand, on its own key (two hands, polyrhythm).
    #[serde(default)]
    pub left: Option<String>,
    #[serde(default = "left_key")]
    pub left_key: String,
}

fn left_key() -> String {
    "C3".into()
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadSource {
    pub hand: Hands,
    /// A five-finger position by its root: `C`, `G`, `Am`, `Gm` …
    pub position: String,
    pub bars: u8,
    pub lengths: Vec<String>,
    #[serde(default = "five_steps")]
    pub range: u8,
    pub seed: u64,
    #[serde(default)]
    pub high: Option<String>,
    #[serde(default)]
    pub low: Option<String>,
    #[serde(default)]
    pub start: Option<String>,
    #[serde(default)]
    pub marks: bool,
    #[serde(default)]
    pub syncopation: bool,
}

fn five_steps() -> u8 {
    5
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Touch {
    Legato,
    Staccato,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct HandTouch {
    #[serde(default)]
    pub right: Option<Touch>,
    #[serde(default)]
    pub left: Option<Touch>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum TouchRule {
    Both(Touch),
    Each(HandTouch),
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Soft,
    Loud,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PedalRule {
    DownUp,
    Legato,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Crescendo,
    Diminuendo,
    Swell,
    Echo,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Accents {
    One,
    /// Every written accent clearly louder than the plain notes, every ghost note clearly
    /// softer (FR-143).
    Written,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Check {
    #[serde(default)]
    pub notes: Option<f32>,
    #[serde(default)]
    pub window: Option<u16>,
    #[serde(default)]
    pub touch: Option<TouchRule>,
    #[serde(default)]
    pub soft_loud: Option<Level>,
    #[serde(default)]
    pub balance: Option<i8>,
    #[serde(default)]
    pub top: Option<u8>,
    #[serde(default)]
    pub held: Option<f32>,
    #[serde(default)]
    pub spread: Option<u16>,
    #[serde(default)]
    pub pedal: Option<PedalRule>,
    #[serde(default)]
    pub dynamics: Option<Shape>,
    #[serde(default)]
    pub accents: Option<Accents>,
    #[serde(default)]
    pub hand: Option<Hands>,
}
