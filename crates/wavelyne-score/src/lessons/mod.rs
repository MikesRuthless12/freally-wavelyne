//! The lesson courses (PRD FR-094, FR-122; owner instructions 106 and 107): each course's Days,
//! each its own file under `core/data/lessons/<course>/<section>/day-NNN.toml`, compiled in like
//! the classics, read once, and checked whole by `check::course` (every Day loads, every
//! checked step has an exercise, every review points back at an earlier Day's item of its own
//! course).
//!
//! The format is `core/data/lessons/FORMAT.md`. Nothing here names where the courses' ideas
//! come from (owner instruction 31).

use std::path::Path;
use std::sync::OnceLock;

use include_dir::{include_dir, Dir};

use crate::listen::ListenKind;
use crate::model::{
    BrassModel, HandDrumModel, InstrumentId, MalletModel, PianoModel, ReedModel, StrungModel,
    WindModel,
};

pub mod check;
pub mod day;
pub mod ear;
pub mod make;
pub mod mastery;
pub mod notes;
pub mod progress;
pub mod reading;
pub mod realize;
pub mod song;
// ⛔ A making step's start, baked once and shipped as MIDI (TASK-401A, TASK-402).
pub mod starts;
pub mod tab;
pub mod theory;
pub mod work;

pub use day::{DayFile, Exercise, Step};

/// A section of a course: its Days and the level it reaches, in plain words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    pub id: &'static str,
    pub first: u16,
    pub last: u16,
    /// The timing window by default, ms either side (research § 6.2).
    pub window: u16,
}

const fn section(id: &'static str, first: u16, last: u16, window: u16) -> Section {
    Section {
        id,
        first,
        last,
        window,
    }
}

/// A course: its id (its folder), its sections, and the course a learner meets first, if it
/// follows one (Rap & Flow comes after Lyric Writing's Day 14).
pub struct Course {
    pub id: &'static str,
    pub sections: &'static [Section],
    pub after: Option<(&'static str, u16)>,
    /// What it listens for with Listen on ([`Course::listens`]).
    listens: Option<ListenKind>,
    /// The instruments it is played on, the first its own (TASK-265: the guitars'); none — the
    /// instrument the course has always had (a keyboard, or the drums' own).
    pub instruments: &'static [InstrumentId],
    dir: &'static Dir<'static>,
    /// Its Days, read once on first use.
    days: OnceLock<Vec<DayFile>>,
}

/// The instrument a lesson is played on (TASK-265, TASK-266), the course played on `course`
/// (none: a keyboard's course), `on_stage` on stage, its exercise played as `picking`: a guitar
/// course on its guitar — the one on stage when it is one of the course's, the muted guitar for
/// a palm-muted exercise and never for an open one; the bass course on its bass — the Slap Bass
/// for a slapped exercise and never for another, the upright when it is on stage — and a
/// keyboard's course on the keyboard on stage, a guitar giving way to the Grand.
pub fn instrument_for(
    course: &[InstrumentId],
    on_stage: InstrumentId,
    picking: Option<crate::arrange::guitar::Picking>,
) -> InstrumentId {
    let Some(&own) = course.first() else {
        return if on_stage.is_fretted() {
            InstrumentId::default()
        } else {
            on_stage
        };
    };
    let muted = picking == Some(crate::arrange::guitar::Picking::PalmMute);
    let slapped = picking == Some(crate::arrange::guitar::Picking::Slap);
    if muted && course.contains(&InstrumentId::MutedGuitar) {
        InstrumentId::MutedGuitar
    } else if slapped && course.contains(&InstrumentId::SlapBass) {
        InstrumentId::SlapBass
    } else if course.contains(&on_stage)
        && !(on_stage == InstrumentId::MutedGuitar && !muted)
        && !(on_stage == InstrumentId::SlapBass && !slapped)
    {
        on_stage
    } else {
        own
    }
}

impl std::fmt::Debug for Course {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Course").field("id", &self.id).finish()
    }
}

static PIANO: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/piano");
static READING: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/reading");
static RHYTHM: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/rhythm");
static EAR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/ear");
static THEORY: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/theory");
static SONGWRITING: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/songwriting");
static LYRICS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/lyrics");
static RAP: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/rap");
static ARRANGEMENT: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/arrangement");
static MIXING: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/mixing");
static FINGERDRUMMING: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/fingerdrumming");
static DRUMKIT: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/drumkit");
static GUITAR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/guitar");
static CLASSICAL_GUITAR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/classicalguitar");
static BASS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/bass");
static KEYS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/keys");
static REEDS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/reeds");
static FOLK_STRINGS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/folkstrings");
static HARP: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/harp");
static MALLETS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/mallets");
static BOWED: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/bowed");
static WOODWINDS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/woodwinds");
static BRASS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/brass");
static HAND_PERCUSSION: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/data/lessons/handpercussion");

/// The Beginner and Elementary sections most courses have: their last Days, with the windows
/// the piano's own sections use.
const fn two(beginner: u16, elementary: u16) -> [Section; 2] {
    [
        section("beginner", 1, beginner, 120),
        section("elementary", beginner + 1, elementary, 80),
    ]
}

const READING_SECTIONS: [Section; 2] = two(30, 150);
const RHYTHM_SECTIONS: [Section; 2] = two(30, 120);
const EAR_SECTIONS: [Section; 2] = two(30, 150);
const THEORY_SECTIONS: [Section; 2] = two(20, 80);
const SONGWRITING_SECTIONS: [Section; 2] = two(60, 240);
const LYRICS_SECTIONS: [Section; 2] = two(40, 200);
const RAP_SECTIONS: [Section; 2] = two(60, 200);
const ARRANGEMENT_SECTIONS: [Section; 2] = two(40, 160);
const MIXING_SECTIONS: [Section; 2] = two(30, 90);
const FINGERDRUMMING_SECTIONS: [Section; 2] = two(30, 150);
const DRUMKIT_SECTIONS: [Section; 2] = two(30, 150);
const GUITAR_SECTIONS: [Section; 2] = two(30, 150);
/// ⛔ Phase M14.2's courses (TASK-961): 150 Days each, Beginner to Day 30.
const FAMILY_SECTIONS: [Section; 2] = two(30, 150);
/// The bass course (owner instruction 124): fingerstyle through Beginner and Elementary, then
/// Intermediate's slap.
const BASS_SECTIONS: [Section; 3] = [
    section("beginner", 1, 30, 120),
    section("elementary", 31, 150, 80),
    section("intermediate", 151, 180, 50),
];

const fn of(
    id: &'static str,
    sections: &'static [Section],
    after: Option<(&'static str, u16)>,
    listens: Option<ListenKind>,
    dir: &'static Dir<'static>,
) -> Course {
    Course {
        id,
        sections,
        after,
        listens,
        instruments: &[],
        dir,
        days: OnceLock::new(),
    }
}

/// A course played on the guitars `instruments` (TASK-265), heard by its notes.
const fn on_guitar(
    id: &'static str,
    sections: &'static [Section],
    instruments: &'static [InstrumentId],
    dir: &'static Dir<'static>,
) -> Course {
    Course {
        id,
        sections,
        after: None,
        listens: Some(ListenKind::Notes),
        instruments,
        dir,
        days: OnceLock::new(),
    }
}

/// The courses, in the order the course picker lists them, each with what it listens for
/// ([`Course::listens`]).
pub static COURSES: [Course; 24] = [
    of(
        "piano",
        &[
            section("beginner", 1, 90, 120),
            section("elementary", 91, 400, 80),
            section("intermediate", 401, 1300, 50),
        ],
        None,
        Some(ListenKind::Notes),
        &PIANO,
    ),
    of(
        "reading",
        &READING_SECTIONS,
        None,
        Some(ListenKind::Notes),
        &READING,
    ),
    of(
        "rhythm",
        &RHYTHM_SECTIONS,
        None,
        Some(ListenKind::Onsets),
        &RHYTHM,
    ),
    of("ear", &EAR_SECTIONS, None, Some(ListenKind::Sung), &EAR),
    of(
        "theory",
        &THEORY_SECTIONS,
        None,
        Some(ListenKind::Notes),
        &THEORY,
    ),
    of(
        "songwriting",
        &SONGWRITING_SECTIONS,
        None,
        None,
        &SONGWRITING,
    ),
    of("lyrics", &LYRICS_SECTIONS, None, None, &LYRICS),
    // Rap & Flow branches off Lyric Writing after its Day 14 (its Days are R1, R2 …).
    of(
        "rap",
        &RAP_SECTIONS,
        Some(("lyrics", 14)),
        Some(ListenKind::Syllables),
        &RAP,
    ),
    of(
        "arrangement",
        &ARRANGEMENT_SECTIONS,
        None,
        None,
        &ARRANGEMENT,
    ),
    of("mixing", &MIXING_SECTIONS, None, None, &MIXING),
    // Finger drumming on the pads (PRD FR-143).
    of(
        "fingerdrumming",
        &FINGERDRUMMING_SECTIONS,
        None,
        None,
        &FINGERDRUMMING,
    ),
    // The drum kit, hands and feet (PRD FR-155).
    of(
        "drumkit",
        &DRUMKIT_SECTIONS,
        None,
        Some(ListenKind::Kit),
        &DRUMKIT,
    ),
    // The guitars (TASK-265): the contemporary course on the steel-string, the electric and the
    // muted guitar — shapes and TAB before notation — and the classical course on the nylon.
    on_guitar(
        "guitar",
        &GUITAR_SECTIONS,
        &[
            InstrumentId::Guitar,
            InstrumentId::ElectricGuitar,
            InstrumentId::MutedGuitar,
        ],
        &GUITAR,
    ),
    on_guitar(
        "classicalguitar",
        &GUITAR_SECTIONS,
        &[InstrumentId::NylonGuitar],
        &CLASSICAL_GUITAR,
    ),
    // The bass (TASK-266): fingerstyle on the Pluck Bass, the slap Days on the Slap Bass, the
    // upright's pizzicato when it is on stage.
    on_guitar(
        "bass",
        &BASS_SECTIONS,
        &[
            InstrumentId::PluckBass,
            InstrumentId::SlapBass,
            InstrumentId::UprightBass,
        ],
        &BASS,
    ),
    // ⛔ Phase M14.2 (TASK-961): Keys & Organ, on its family's instruments.
    on_family(
        "keys",
        &FAMILY_SECTIONS,
        &[
            InstrumentId::Piano(PianoModel::ElectricPiano),
            InstrumentId::Piano(PianoModel::Wurlitzer),
            InstrumentId::Piano(PianoModel::Organ),
            InstrumentId::Piano(PianoModel::ChurchOrgan),
            InstrumentId::Piano(PianoModel::Harmonium),
            InstrumentId::Piano(PianoModel::Harpsichord),
            InstrumentId::Piano(PianoModel::Clavinet),
            InstrumentId::Piano(PianoModel::Celesta),
            InstrumentId::Piano(PianoModel::ToyPiano),
        ],
        &KEYS,
    ),
    // ⛔ Phase M14.2 (TASK-961): Accordion & Harmonica, on its family's instruments.
    on_family(
        "reeds",
        &FAMILY_SECTIONS,
        &[
            InstrumentId::Reeds(ReedModel::Accordion),
            InstrumentId::Reeds(ReedModel::Bandoneon),
            InstrumentId::Reeds(ReedModel::Melodica),
            InstrumentId::Reeds(ReedModel::Harmonica),
        ],
        &REEDS,
    ),
    // ⛔ Phase M14.2 (TASK-961): Folk Strings, on its family's instruments.
    on_family(
        "folkstrings",
        &FAMILY_SECTIONS,
        &[
            InstrumentId::Strung(StrungModel::Ukulele),
            InstrumentId::Strung(StrungModel::Mandolin),
            InstrumentId::Strung(StrungModel::Banjo),
            InstrumentId::Strung(StrungModel::Dulcimer),
            InstrumentId::Strung(StrungModel::Sitar),
            InstrumentId::Strung(StrungModel::Koto),
        ],
        &FOLK_STRINGS,
    ),
    // ⛔ Phase M14.2 (TASK-961): Harp, on its family's instruments.
    on_family(
        "harp",
        &FAMILY_SECTIONS,
        &[InstrumentId::Strung(StrungModel::Harp)],
        &HARP,
    ),
    // ⛔ Phase M14.2 (TASK-961): Mallets & Tuned Percussion, on its family's instruments.
    on_family(
        "mallets",
        &FAMILY_SECTIONS,
        &[
            InstrumentId::Mallets(MalletModel::Marimba),
            InstrumentId::Mallets(MalletModel::Xylophone),
            InstrumentId::Mallets(MalletModel::Vibraphone),
            InstrumentId::Mallets(MalletModel::Glockenspiel),
            InstrumentId::Mallets(MalletModel::TubularBells),
            InstrumentId::Mallets(MalletModel::Timpani),
            InstrumentId::Mallets(MalletModel::Steelpan),
            InstrumentId::Mallets(MalletModel::Kalimba),
        ],
        &MALLETS,
    ),
    // ⛔ Phase M14.2 (TASK-961): Bowed Strings, on its family's instruments.
    on_family(
        "bowed",
        &FAMILY_SECTIONS,
        &[
            InstrumentId::Strung(StrungModel::Violin),
            InstrumentId::Strung(StrungModel::Viola),
            InstrumentId::Strung(StrungModel::Cello),
            InstrumentId::Strung(StrungModel::DoubleBass),
            InstrumentId::Strung(StrungModel::Erhu),
        ],
        &BOWED,
    ),
    // ⛔ Phase M14.2 (TASK-961): Woodwinds, on its family's instruments.
    on_family(
        "woodwinds",
        &FAMILY_SECTIONS,
        &[
            InstrumentId::Winds(WindModel::Flute),
            InstrumentId::Winds(WindModel::Piccolo),
            InstrumentId::Winds(WindModel::Clarinet),
            InstrumentId::Winds(WindModel::Oboe),
            InstrumentId::Winds(WindModel::EnglishHorn),
            InstrumentId::Winds(WindModel::Bassoon),
            InstrumentId::Winds(WindModel::Saxophone),
            InstrumentId::Winds(WindModel::Recorder),
            InstrumentId::Winds(WindModel::PanFlute),
            InstrumentId::Winds(WindModel::Ocarina),
            InstrumentId::Winds(WindModel::Shakuhachi),
            InstrumentId::Winds(WindModel::Whistle),
        ],
        &WOODWINDS,
    ),
    // ⛔ Phase M14.2 (TASK-961): Brass, on its family's instruments.
    on_family(
        "brass",
        &FAMILY_SECTIONS,
        &[
            InstrumentId::Brass(BrassModel::Trumpet),
            InstrumentId::Brass(BrassModel::Trombone),
            InstrumentId::Brass(BrassModel::FrenchHorn),
            InstrumentId::Brass(BrassModel::Tuba),
        ],
        &BRASS,
    ),
    // ⛔ Phase M14.2 (TASK-961): Hand Percussion, on its family's instruments — heard by nothing:
    // a microphone cannot tell a drum's zones apart (two keys an onset cannot tell apart), so it is
    // played on MIDI pads or keys, as finger drumming is.
    on_drums(
        "handpercussion",
        &FAMILY_SECTIONS,
        &[
            InstrumentId::HandDrum(HandDrumModel::Congas),
            InstrumentId::HandDrum(HandDrumModel::Bongos),
            InstrumentId::HandDrum(HandDrumModel::Djembe),
            InstrumentId::HandDrum(HandDrumModel::Tabla),
            InstrumentId::HandDrum(HandDrumModel::Cajon),
            InstrumentId::HandDrum(HandDrumModel::Darbuka),
            InstrumentId::HandDrum(HandDrumModel::FrameDrum),
            InstrumentId::HandDrum(HandDrumModel::Handpan),
        ],
        &HAND_PERCUSSION,
    ),
];

/// A course played on a family's instruments (Phase M14.2, TASK-961), heard by its notes.
const fn on_family(
    id: &'static str,
    sections: &'static [Section],
    instruments: &'static [InstrumentId],
    dir: &'static Dir<'static>,
) -> Course {
    on_guitar(id, sections, instruments, dir)
}

/// A family's course played on MIDI, heard by nothing (Phase M14.2, TASK-961: hand percussion).
const fn on_drums(
    id: &'static str,
    sections: &'static [Section],
    instruments: &'static [InstrumentId],
    dir: &'static Dir<'static>,
) -> Course {
    Course {
        id,
        sections,
        after: None,
        listens: None,
        instruments,
        dir,
        days: OnceLock::new(),
    }
}

/// The course a Day file belongs to when its reference names none.
pub const PIANO_ID: &str = "piano";

/// The course `id`, if this build teaches it.
pub fn course(id: &str) -> Option<&'static Course> {
    COURSES.iter().find(|c| c.id == id)
}

/// The piano course (the first, and the one a bare item names).
pub fn piano() -> &'static Course {
    &COURSES[0]
}

impl Course {
    /// How many Days the course holds, counted without reading them (the course picker's).
    pub fn day_count(&self) -> usize {
        self.dir
            .dirs()
            .flat_map(|section| section.files())
            .filter(|f| f.path().extension().is_some_and(|e| e == "toml"))
            .count()
    }

    /// Every Day of the course, in order: read once, on first use.
    ///
    /// # Panics
    /// If a compiled-in Day does not read — which `core/tests/lessons.rs` keeps from ever
    /// shipping.
    // ⚠ The Days are compiled in, and `tests/lessons.rs` reads every one: a Day that is not
    // UTF-8 is a red test, never a failure a user meets.
    #[allow(clippy::expect_used)]
    pub fn days(&'static self) -> &'static [DayFile] {
        self.days.get_or_init(|| {
            let mut days: Vec<DayFile> = self
                .dir
                .dirs()
                .flat_map(|section| section.files())
                .filter(|f| f.path().extension().is_some_and(|e| e == "toml"))
                .map(|f| {
                    let text = f.contents_utf8().expect("a Day file is UTF-8");
                    toml::from_str(text)
                        .unwrap_or_else(|e| panic!("{}/{}: {e}", self.id, f.path().display()))
                })
                .collect();
            days.sort_by_key(|d| d.day);
            days
        })
    }

    /// Day `n`, if the course has it.
    pub fn day(&'static self, n: u16) -> Option<&'static DayFile> {
        day_in(self.days(), n)
    }

    /// The section Day `day` belongs to.
    pub fn section_of(&self, day: u16) -> Option<&'static Section> {
        self.sections
            .iter()
            .find(|s| (s.first..=s.last).contains(&day))
    }

    /// The last Day a section of this course has.
    pub fn last_day(&self) -> u16 {
        self.sections.last().map_or(0, |s| s.last)
    }

    /// An item of this course, `day-NNN/<exercise>` (a review step's reference).
    pub fn item(&'static self, reference: &str) -> Option<(&'static DayFile, &'static Exercise)> {
        item_in(self.days(), reference)
    }

    /// An item's name outside its course: bare for the piano (whose progress predates the
    /// other courses), `<course>/day-NNN/<id>` for the rest.
    pub fn item_of(&self, day: u16, id: &str) -> String {
        if self.id == PIANO_ID {
            format!("day-{day:03}/{id}")
        } else {
            format!("{}/day-{day:03}/{id}", self.id)
        }
    }

    /// What the course listens for with Listen on (PRD FR-164; Live Listening decision 11):
    /// the piano, reading and theory their notes; ear training a voice; rhythm any onset; Rap &
    /// Flow syllables; the drum kit its strokes. `None`: it does not listen — finger drumming
    /// (its pads are MIDI) and the making courses.
    pub fn listens(&self) -> Option<ListenKind> {
        self.listens
    }

    /// What exercise `e` of the course (as `score` realizes it) listens for, if it can be heard:
    /// an ear drill's rhythm by any onset; a rhythm on one key by any onset (in Rap & Flow, by
    /// syllables) — ⛔ never one on two keys, which an onset cannot tell apart; a voice in ear
    /// training; ⛔ the drum kit only on one piece, by its onsets (its pieces are never told apart
    /// by their sound: US 10,283,101 B2; a groove on several, from an electronic kit or the pads);
    /// and the notes elsewhere — their chords
    /// heard as the sets of their names where the learner plays chords.
    pub fn listens_to(&self, e: &Exercise, score: &realize::Score) -> Option<ListenKind> {
        let kind = self.listens()?;
        let rhythm = e
            .ear
            .as_ref()
            .is_some_and(|ear| ear.kind == ear::EarKind::Rhythm);
        if rhythm {
            return Some(ListenKind::Onsets);
        }
        match kind {
            ListenKind::Kit => (e.kit.is_some() && one_key(score)).then_some(kind),
            ListenKind::Onsets | ListenKind::Syllables => one_key(score).then_some(kind),
            ListenKind::Sung if e.rhythm.is_some() => one_key(score).then_some(ListenKind::Onsets),
            ListenKind::Notes if e.pads.is_some() || e.kit.is_some() => None,
            ListenKind::Notes if chords(score) => Some(ListenKind::Chords),
            _ => Some(kind),
        }
    }
}

/// Every note of `score` on one key (a rhythm tapped, clapped or rapped).
fn one_key(score: &realize::Score) -> bool {
    let mut pitches = score
        .right
        .iter()
        .chain(&score.left)
        .flat_map(|n| n.pitches.iter().copied());
    pitches
        .next()
        .is_some_and(|first| pitches.all(|p| p == first))
}

/// Whether the learner plays a chord anywhere in `score`: two notes or more struck together.
fn chords(score: &realize::Score) -> bool {
    let mut onsets: Vec<(u32, usize)> = Vec::new();
    for n in score.right.iter().chain(&score.left) {
        match onsets.iter_mut().find(|(at, _)| *at == n.start) {
            Some((_, count)) => *count += n.pitches.len(),
            None => onsets.push((n.start, n.pitches.len())),
        }
    }
    onsets.iter().any(|(_, count)| *count > 1)
}

/// Day `n` among `days` (sorted, numbered from 1 with no gap — `core/tests/lessons.rs`).
pub fn day_in(days: &[DayFile], n: u16) -> Option<&DayFile> {
    days.get(usize::from(n).checked_sub(1)?)
        .filter(|d| d.day == n)
        .or_else(|| days.iter().find(|d| d.day == n))
}

/// `day-NNN/<id>` among `days`.
pub fn item_in<'a>(days: &'a [DayFile], reference: &str) -> Option<(&'a DayFile, &'a Exercise)> {
    let (day_part, id) = reference.split_once('/')?;
    let n: u16 = day_part.strip_prefix("day-")?.parse().ok()?;
    let d = day_in(days, n)?;
    Some((d, d.exercise(id)?))
}

/// An item anywhere: `day-NNN/<id>` is the piano's, `<course>/day-NNN/<id>` another course's.
pub fn item(reference: &str) -> Option<(&'static Course, &'static DayFile, &'static Exercise)> {
    let (c, rest) = match reference.split_once('/') {
        Some((head, rest)) if !head.starts_with("day-") => (course(head)?, rest),
        _ => (piano(), reference),
    };
    let (d, e) = c.item(rest)?;
    Some((c, d, e))
}

impl DayFile {
    pub fn exercise(&self, id: &str) -> Option<&Exercise> {
        self.exercises.iter().find(|e| e.id == id)
    }
}

/// A course's Day files read from a folder on disk (its section folders inside), for the
/// authors' check (`cargo run -p wavelyne-score --example lessons_check`): the same reading the
/// compiled-in course gets, every file's error said by its path.
pub fn read_folder(dir: &Path) -> Result<Vec<DayFile>, Vec<String>> {
    let mut days = Vec::new();
    let mut errors = Vec::new();
    let mut sections: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| vec![format!("{}: {e}", dir.display())])?
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .collect();
    sections.sort_by_key(std::fs::DirEntry::path);
    for section in sections {
        let Ok(files) = std::fs::read_dir(section.path()) else {
            continue;
        };
        for file in files.filter_map(Result::ok) {
            let path = file.path();
            if path.extension().is_none_or(|e| e != "toml") {
                continue;
            }
            match std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|text| toml::from_str::<DayFile>(&text).map_err(|e| e.to_string()))
            {
                Ok(d) => days.push(d),
                Err(e) => errors.push(format!("{}: {e}", path.display())),
            }
        }
    }
    days.sort_by_key(|d| d.day);
    if errors.is_empty() {
        Ok(days)
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod family_courses {
    use super::*;

    /// ⛔ Phase M14.2 (TASK-961): every exercise of a family's course plays on its first instrument,
    /// every note within its range — the course is written for the family member it starts on.
    #[test]
    fn every_family_course_s_exercises_lie_on_its_first_instrument() {
        use crate::touch::range_of;
        for id in [
            "keys",
            "reeds",
            "folkstrings",
            "harp",
            "mallets",
            "bowed",
            "woodwinds",
            "brass",
            "handpercussion",
        ] {
            let course = course(id).expect(id);
            let instrument = course.instruments[0];
            let (low, high) = range_of(instrument);
            assert_eq!(course.days().len(), 150, "{id}");
            for day in course.days() {
                for ex in &day.exercises {
                    let score = realize::realize(ex, day.day)
                        .unwrap_or_else(|e| panic!("{id} Day {} {}: {e:?}", day.day, ex.id));
                    for w in score.right.iter().chain(&score.left) {
                        for &p in &w.pitches {
                            assert!(
                                (low..=high).contains(&p),
                                "{id} Day {} {}: {p} off {instrument:?} ({low}–{high})",
                                day.day,
                                ex.id
                            );
                        }
                    }
                }
            }
        }
    }
}
