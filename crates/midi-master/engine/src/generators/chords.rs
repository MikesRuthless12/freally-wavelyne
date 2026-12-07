//! The chords generator (FR-004, research ch. 2).
//!
//! Four steps, in this order: sample a progression family, lay it out against
//! the harmonic rhythm, realize each roman numeral in the session's key, then
//! voice it. Each has its own seeded stream, so re-rolling the voicing cannot
//! change which chords were chosen.
//!
//! Chords are **stacked in thirds through the scale**, not built from fixed
//! interval formulas. That is what makes FR-004's acceptance criterion —
//! everything in scale except a modeled borrowing — structural rather than
//! something to check afterwards: the notes come *from* the key, so the only
//! way out of it is a device that says it is leaving. The roman numeral's case
//! is then a correction on top (`V` in a minor key raises the third), which is
//! exactly what a borrowed chord is.
//!
//! Like the drums, everything here writes on the grid. Feel is
//! [`crate::humanize`]'s job and the caller applies it afterwards.

use rand::Rng;
use serde_json::Value;

use crate::context::SessionContext;
use crate::dataset::StyleModel;
use crate::generators::grid;
use crate::generators::read::{self, block, flag, number, pair, string_spec_leaning, text};
use crate::pattern::{Lane, LaneTrack, Note, Scale};
use crate::rng;
use crate::theory;

/// The velocity every chord note is written at.
///
/// One number rather than a tier table: a pad's dynamics come from the
/// performance, and [`crate::humanize`] applies `velocityVar` over this. A
/// per-voice ramp here would be a second opinion about the same thing.
const CHORD_VELOCITY: u8 = 88;

/// Where a chord sits when the model authors no register.
///
/// C3–C5, the range every authored `voicing.register` in the dataset uses.
const DEFAULT_REGISTER: (u8, u8) = (48, 72);

/// Every parameter under `chords` this generator reads, as dotted paths.
///
/// A prefix covers everything under it: `"borrowed"` covers `borrowed.V`,
/// because the generator walks that map rather than naming its entries.
///
/// This is not documentation — `engine/tests/chords.rs` walks what the models
/// actually author and fails on anything that is neither in this list nor
/// explicitly excused. A parameter nobody reads is decorative and nobody can
/// tell by looking; the dataset has shipped three of those already.
pub const READ_KEYS: &[&str] = &[
    "progressionFamilies",
    "avoid",
    "maxChords",
    "extensions",
    "voicing.style",
    "voicing.register",
    "voicing.topVoiceStepwise",
    "voicing.adjacentSecondProb",
    "harmonicRhythm",
    "chordDurationBeats",
    "susSubstitutionProb",
    "susOrDimProb",
    "borrowed",
];

/// Is this roman numeral one the generator can act on?
///
/// Exposed for the dataset gate: a numeral that fails to parse is dropped, so
/// the chord it named never sounds, and only a test over the shipped data can
/// see that.
pub fn can_read_numeral(text: &str) -> bool {
    Numeral::parse(text).is_some()
}

/// What a chord is beyond its notes — the metadata the melody and the bass
/// read (FR-004: "emits chord symbols as metadata for melody/bass").
/// ⛔⛔ **`Serialize` and `TS` because the PAGE reads this now (FMM-M06).** It
/// was internal metadata between generators — melody and bass asking `Chords::at`
/// what is sounding — and the roll drew chord names it had **guessed back out of
/// the pitch classes**. The model authors a numeral; re-deriving one from the
/// notes is a second answer to a question that already had one, and the two
/// disagree exactly where a chord is ambiguous.
///
/// ⚠ **No `Deserialize`.** Nothing sends a `ChordEvent` *in* — the producer's
/// edits travel as `ChordEdit`, which names what changed rather than restating
/// the whole event, so an edit cannot invent tones the theory never stacked.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
// ⚠ **Into `ipc-types.ts` with everything else.** A bare `#[ts(export)]` writes
// its own file under `engine/bindings/` and `Generated` then *imports* from a
// path nothing else in this app uses — so the type is in the bindings and not
// exported from the module the page reads.
#[ts(export, export_to = "../../../../src/midi-master/ipc-types.ts")]
pub struct ChordEvent {
    /// The roman numeral as the model authored it, for display and debugging.
    pub roman: String,
    /// Pitch class of the chord's root, 0 = C.
    pub root: u8,
    /// Pitch classes in the chord, root first, in the order they were stacked.
    pub tones: Vec<u8>,
    pub start_tick: u32,
    pub len_ticks: u32,
}

impl ChordEvent {
    /// Is this pitch one of the chord's own tones?
    pub fn has_tone(&self, pitch: u8) -> bool {
        self.tones.contains(&(pitch % 12))
    }

    /// The chord's tones, root first, less any the session's scale cannot play.
    ///
    /// ⛔ **A chord is stacked through [`theory::harmonic_degrees`] — the
    /// seven-note key its numeral is read in — and a five- or six-note scale
    /// sounds *over* that key rather than beside it.** Major pentatonic has no
    /// fourth, so the root of a `IV` is a pitch the session's own scale does not
    /// contain: a part that states the harmony by playing a raw chord tone
    /// leaves the key there, which is what
    /// `coherence::every_arrangement_stays_in_one_key` fails on and what
    /// `dance-pop-2010s-112-marimba-pluck` — major-pentatonic, `halfStepDissonance: 0` — proved.
    ///
    /// ⚠ **Only the notes the reduced scale *removed*.** A chord's own
    /// alterations — drill's middle drop, a borrowed `V`'s major third, a `bII`'s
    /// root — sit outside the scale too, and those are the chord saying
    /// something rather than the scale being short of notes. Dropping them would
    /// silence a modelled device, so a tone the seven-note key does not have
    /// either is kept. That also makes this a no-op for every seven-note scale,
    /// where the two tables are the same row.
    pub fn tones_in_scale(&self, ctx: &SessionContext) -> Vec<u8> {
        let scale = theory::scale_semitones(ctx.scale);
        let key = theory::harmonic_degrees(ctx.scale);
        self.tones
            .iter()
            .copied()
            .filter(|class| {
                let relative = (i32::from(*class) - i32::from(ctx.key_root)).rem_euclid(12) as u8;
                scale.contains(&relative) || !key.contains(&relative)
            })
            .collect()
    }
}

/// What the generator produced: the notes, and what they mean.
#[derive(Debug, Clone, PartialEq)]
pub struct Chords {
    pub track: LaneTrack,
    /// In time order, covering the whole pattern with no gaps.
    pub events: Vec<ChordEvent>,
}

impl Chords {
    /// An empty result, for a model that authors no chords at all.
    fn empty() -> Self {
        Self {
            track: LaneTrack {
                lane: Lane::Chords,
                notes: Vec::new(),
            },
            events: Vec::new(),
        }
    }

    /// The chord sounding at a tick, for the melody and bass to write against.
    pub fn at(&self, tick: u32) -> Option<&ChordEvent> {
        self.events
            .iter()
            .find(|event| tick >= event.start_tick && tick < event.start_tick + event.len_ticks)
    }
}

/// How long each chord is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HarmonicRhythm {
    /// One chord for the whole pattern — rage, techno, afrobeats.
    Vamp,
    /// A chord a bar — pop and country.
    OnePerBar,
    /// Two bars a chord — drill and ballads.
    TwoBarsPerChord,
    /// Cells of 3–5 beats, which is what makes trap and plugg *bounce*: the
    /// changes stop lining up with the bar (research ch. 2).
    SyncopatedCell,
}

impl HarmonicRhythm {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "vamp" => Some(Self::Vamp),
            "1_per_bar" => Some(Self::OnePerBar),
            "2_bars_per_chord" => Some(Self::TwoBarsPerChord),
            "syncopated_cell" => Some(Self::SyncopatedCell),
            _ => None,
        }
    }
}

/// A roman numeral, parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Numeral {
    /// 1–7 within the scale.
    degree: i32,
    /// A `b` or `#` prefix, in semitones.
    accidental: i32,
    /// Uppercase — the third is major whatever the scale says.
    major: bool,
    /// A `°`/`dim` suffix.
    diminished: bool,
}

impl Numeral {
    /// Parse `"i"`, `"VI"`, `"bII"`, `"vii°"`.
    ///
    /// `None` for anything else. A numeral the table cannot read is an
    /// authoring mistake, and guessing at it would put a chord on a root the
    /// model never asked for — `engine/tests/chords.rs` fails on any authored
    /// numeral that lands here.
    fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (accidental, rest) = match text.strip_prefix('b') {
            Some(rest) => (-1, rest),
            None => match text.strip_prefix('#') {
                Some(rest) => (1, rest),
                None => (0, text),
            },
        };

        let letters: String = rest
            .chars()
            .take_while(|c| matches!(c, 'i' | 'I' | 'v' | 'V'))
            .collect();
        if letters.is_empty() {
            return None;
        }
        let suffix = &rest[letters.len()..];

        let degree = match letters.to_ascii_lowercase().as_str() {
            "i" => 1,
            "ii" => 2,
            "iii" => 3,
            "iv" => 4,
            "v" => 5,
            "vi" => 6,
            "vii" => 7,
            _ => return None,
        };

        // Mixed case is ambiguous — `Iv` says major and minor at once — so it
        // is rejected rather than resolved by whichever character came first.
        let major = letters.chars().all(|c| c.is_ascii_uppercase());
        if !major && !letters.chars().all(|c| c.is_ascii_lowercase()) {
            return None;
        }

        // Three spellings, all in use: `°` in the textbooks, `dim` in most
        // writing, and `_dim` in the dataset's `avoid` list — JSON keys and
        // ids elsewhere in `data/` are snake_case and that list followed suit.
        let diminished = match suffix {
            "" => false,
            "°" | "o" | "dim" | "_dim" => true,
            _ => return None,
        };

        Some(Self {
            degree,
            accidental,
            major,
            diminished,
        })
    }
}

impl Numeral {
    /// This numeral `steps` scale degrees up: the same chord, counted from
    /// another tonic.
    fn moved(&self, steps: i32) -> Self {
        Self {
            degree: (self.degree - 1 + steps).rem_euclid(7) + 1,
            ..self.clone()
        }
    }

    /// As a model writes it, and as [`Numeral::parse`] reads it back: `vi`,
    /// `bVII`, `ii°`.
    fn spelled(&self) -> String {
        const NAMES: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];
        let name = NAMES[(self.degree - 1).rem_euclid(7) as usize];
        format!(
            "{}{}{}",
            match self.accidental {
                a if a < 0 => "b",
                a if a > 0 => "#",
                _ => "",
            },
            if self.major {
                name.to_owned()
            } else {
                name.to_lowercase()
            },
            if self.diminished { "°" } else { "" },
        )
    }
}

/// The two kinds of key a progression is written in: by its tonic chord's third.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Major,
    Minor,
}

impl Kind {
    /// The plain key of this kind — the one a numeral's degree is counted in
    /// when a model writes `VI` or `IV` and says nothing else.
    fn plain(self) -> Scale {
        match self {
            Kind::Major => Scale::Major,
            Kind::Minor => Scale::NaturalMinor,
        }
    }

    /// The kind of key a scale makes: the third its tonic chord stacks to.
    fn of_scale(scale: Scale) -> Option<Self> {
        match theory::harmonic_degrees(scale).get(2) {
            Some(4) => Some(Kind::Major),
            Some(3) => Some(Kind::Minor),
            _ => None,
        }
    }

    /// The kind of key a family was written in: the one more of its numerals
    /// agree with. A chord's case says its third, and in a major key the seven
    /// read `I ii iii IV V vi vii`, in a minor one `i ii III iv v VI VII`.
    ///
    /// ⚠ **By count, never by the tonic alone**: a minor key raises its
    /// dominant (`i iv V`), and one uppercase numeral does not make that a
    /// major progression. `None` when the numerals do not say — a vamp on
    /// `ii` fits both — and such a family is left exactly as written.
    fn of_family(family: &[String]) -> Option<Self> {
        const MAJOR: [bool; 7] = [true, false, false, true, true, false, false];
        const MINOR: [bool; 7] = [false, false, true, false, false, true, true];
        let (mut major, mut minor) = (0, 0);
        for numeral in family.iter().filter_map(|text| Numeral::parse(text)) {
            // A flat or a sharp names a chord from outside the key, either key.
            if numeral.accidental != 0 {
                continue;
            }
            let at = (numeral.degree - 1).rem_euclid(7) as usize;
            major += i32::from(MAJOR[at] == numeral.major);
            minor += i32::from(MINOR[at] == numeral.major);
        }
        match major.cmp(&minor) {
            std::cmp::Ordering::Greater => Some(Kind::Major),
            std::cmp::Ordering::Less => Some(Kind::Minor),
            std::cmp::Ordering::Equal => None,
        }
    }
}

/// Where a family is at home in a session: the key its numerals count in.
///
/// ⛔⛔ **A NUMERAL MEANS A CHORD IN ITS OWN KIND OF KEY, NOT IN WHATEVER SCALE
/// THE SESSION LANDED ON** (found in the release window, 2026-11-11: a session
/// in B major showing `Bm · A♭sus2 · E♭ · B♭` for `i VI III VII`).
///
/// A family is sampled with no regard to the session's scale, and more than
/// half the roster's styles can land in a scale their progressions were not
/// written in. Counted in the session's scale, with the case then "correcting"
/// each third, such a progression is no longer itself:
///
/// - **the other kind of key** — `i VI III VII` in C major came out C minor,
///   A major, E major, B major: no chord in the key, the tonic included;
/// - **a mode of the same kind** — a minor key's `VII` in harmonic minor landed
///   on the raised seventh (G♯ "major" in A minor), its `VI` in Dorian on the
///   natural sixth (B "major" in D), a `bII` in Phrygian a semitone under the
///   second the scale already flattened.
///
/// So a family is read in the plain key of its own kind (natural minor, or
/// major), and that key sits where it belongs in the session:
///
/// - **on the session's tonic** when the session's scale is of the family's
///   kind. Each chord whose root the session's scale also has there is stacked
///   through the session's scale as before (a mode keeps its colour in the
///   sevenths); a chord whose root the mode moved is taken from the plain key
///   — the borrowed chord the numeral was naming all along;
/// - **on the session's relative** when it is of the other kind: the degree
///   whose plain key shares the most notes with the session's scale. A minor
///   and C major hold the same seven notes and the same four chords, so the
///   progression is played as it is, and named as the session reads it
///   (`vi IV I V`).
///
/// ⚠ **Family numerals only.** A producer's edit and a song's chord track are
/// written in the session's key already, and are read there.
struct Home {
    /// The home key's tonic, as a pitch class.
    root: u8,
    /// The home key's kind: its plain scale is what the numerals count in.
    kind: Kind,
    /// How many of the session scale's degrees up the home tonic sits.
    steps: i32,
}

impl Home {
    fn of(written_in: Option<Kind>, ctx: &SessionContext) -> Option<Self> {
        // ⚠ A family that does not say its kind (a vamp on `ii`, a lone `bII`)
        // is taken to be of the session's: it stays on the tonic, and only a
        // chord the session's mode moved is read from the plain key.
        let own = Kind::of_scale(ctx.scale);
        let kind = written_in.or(own)?;
        let session = theory::harmonic_degrees(ctx.scale);
        let steps = match own {
            Some(other) if other != kind => relative(session, kind),
            _ => 0,
        };
        let root = (i32::from(ctx.key_root) + theory::degree_semitone(session, 1 + steps))
            .rem_euclid(12) as u8;
        Some(Self { root, kind, steps })
    }

    /// The pitch class `numeral` is rooted on in the home key.
    fn root_of(&self, numeral: &Numeral) -> i32 {
        let plain = theory::harmonic_degrees(self.kind.plain());
        (i32::from(self.root) + theory::degree_semitone(plain, numeral.degree) + numeral.accidental)
            .rem_euclid(12)
    }
}

/// How many degrees up a session scale its relative of `kind` sits: the degree
/// whose plain key shares the most notes with the scale.
///
/// For the seven modes of the major scale that is all seven notes (a major
/// key's relative minor on its sixth, a Dorian key's relative major on its
/// seventh). For a scale that is no mode of it, the nearest: Phrygian dominant
/// is the fifth of a harmonic minor, and its minor progressions are at home on
/// its fourth. ⚠ A tie goes to the textbook relative, then to the lowest degree.
fn relative(session: &[u8], kind: Kind) -> i32 {
    let plain = theory::harmonic_degrees(kind.plain());
    let shared = |steps: usize| {
        let tonic = i32::from(session[steps % session.len()]);
        plain
            .iter()
            .filter(|step| {
                let note = (tonic + i32::from(**step)).rem_euclid(12);
                session
                    .iter()
                    .any(|own| i32::from(*own).rem_euclid(12) == note)
            })
            .count()
    };
    let textbook = match kind {
        Kind::Minor => 5,
        Kind::Major => 2,
    };
    let mut best = textbook;
    for steps in 0..session.len() {
        if shared(steps) > shared(best) {
            best = steps;
        }
    }
    best as i32
}

/// An extension a producer's chord edit names: the picker's `7`, `9`, `11`,
/// `13`, `sus2`, `sus4` and `6` (`src/components/ChordLane/lane.ts`).
///
/// ⚠ **Edits only.** An authored numeral with a suffix is still an authoring
/// mistake [`Numeral::parse`] refuses — the model's extensions are weights in
/// its `extensions` block, not spellings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Extension {
    Sixth,
    Seventh,
    Ninth,
    Eleventh,
    Thirteenth,
    Sus2,
    Sus4,
}

/// Parse a producer's edit: a numeral, then optionally one extension.
///
/// ⛔ **The picker sends `V7`, and [`Numeral::parse`] refuses it.** Every
/// extended edit was dropped by the filter and the model's own chord played
/// under a padlock that said `V7`.
fn parse_edit(text: &str) -> Option<(Numeral, Option<Extension>)> {
    const SUFFIXES: [(&str, Extension); 7] = [
        ("sus2", Extension::Sus2),
        ("sus4", Extension::Sus4),
        ("13", Extension::Thirteenth),
        ("11", Extension::Eleventh),
        ("9", Extension::Ninth),
        ("7", Extension::Seventh),
        ("6", Extension::Sixth),
    ];
    let text = text.trim();
    if let Some(numeral) = Numeral::parse(text) {
        return Some((numeral, None));
    }
    SUFFIXES.iter().find_map(|(suffix, extension)| {
        let numeral = Numeral::parse(text.strip_suffix(suffix)?)?;
        (!numeral.diminished).then_some((numeral, Some(*extension)))
    })
}

/// The colour laid over a realized chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Colour {
    None,
    /// The third replaced by the step below the fifth.
    Sus4,
    /// The middle voice dropped a semitone — drill's device (PRD FR-004).
    MiddleDrop,
}

/// Generate the chord part.
///
/// Returns [`Chords::empty`] for a model with no `chords` block: a genre that
/// does not author harmony has none, and inventing a progression for it would
/// put a key under a beat the model never claimed had one.
pub fn generate(model: &StyleModel, ctx: &SessionContext, seed: u64) -> Chords {
    let Some(chords) = model.block("chords") else {
        return Chords::empty();
    };
    let chords = Some(chords);

    let (family, written_in) = sample_family(chords, &mut rng::stream(seed, "chords/family"));
    if family.is_empty() {
        return Chords::empty();
    }

    // ⛔⛔ **A CHORD TRACK SETS ONE CHORD A BAR** (FMM-N65). The model's own
    // harmonic rhythm gives way to the track's: a slot per bar, each playing the
    // track's numeral for that bar. The rhythm stream is still its own stream,
    // so nothing else the seed draws moves.
    let track: &[String] = ctx.chord_track.as_deref().unwrap_or(&[]);
    let slots = if track.is_empty() {
        layout(
            chords,
            ctx,
            family.len(),
            &mut rng::stream(seed, "chords/rhythm"),
        )
    } else {
        let bar = ctx.ticks_per_bar();
        (0..u32::from(ctx.bars)).map(|b| (b * bar, bar)).collect()
    };
    if slots.is_empty() {
        return Chords::empty();
    }

    let mut colour_rng = rng::stream(seed, "chords/colour");
    let mut voicing_rng = rng::stream(seed, "chords/voicing");

    // ⛔ **The Register knob** (TASK-220). See `Macros::shifted_register_of`.
    let (low, high) = ctx
        .macros_for(crate::Part::Chords)
        .shifted_register_of(register(chords));
    let open = text(block(chords, "voicing"), "style") == Some("open");
    let stepwise = flag(block(chords, "voicing"), "topVoiceStepwise", false);
    let adjacent_second = number(
        block(chords, "voicing"),
        "adjacentSecondProb",
        0.0,
        &mut colour_rng,
    );

    // Where the family is at home in this session — see [`Home`] — and that
    // key as a session of its own, for the chords the session's scale does not
    // hold on the same root.
    let home = Home::of(written_in, ctx);
    let home_key = home.as_ref().map(|home| SessionContext {
        key_root: home.root,
        scale: home.kind.plain(),
        ..ctx.clone()
    });

    let mut notes = Vec::new();
    let mut events = Vec::new();
    let mut previous_top: Option<u8> = None;

    for (index, (start, len)) in slots.iter().enumerate() {
        // A vamp holds one chord, so the family is walked by slot rather than
        // by bar — otherwise a three-chord family over four bars would repeat
        // its first chord instead of coming back round.
        // ⛔⛔ **THE PRODUCER'S OWN CHOICE BEATS THE MODEL'S** (FMM-M06). An
        // edit names a start tick and a numeral; when one matches this slot it
        // stands in for what the family would have given. Everything downstream
        // — the voicing, the register, the melody and the bass writing against
        // `Chords::at` — then works from the edited harmony, which is what
        // *"re-conforms every dependent part on the next generation"* means.
        //
        // ⚠ **An unparseable numeral falls back to the model's**, never to
        // silence. The picker only offers numerals `Numeral::parse` accepts, so
        // an arrival here is a payload rather than a producer — and dropping the
        // chord would leave a hole in a progression that is meant to cover the
        // pattern with no gaps.
        let edited = ctx
            .chord_edits
            .iter()
            .find(|(at, _)| *at == *start)
            .map(|(_, roman)| roman.as_str())
            .and_then(|roman| parse_edit(roman).map(|parsed| (roman, parsed)));
        // The key this slot's chord is realized in: the session's, unless it is
        // a family chord whose home key holds it on another root.
        let mut key = ctx;
        let (numeral, authored, extension) = match edited {
            Some((roman, (numeral, extension))) => {
                // ⚠ The borrow is still DRAWN, so every later slot's colour is
                // what it was — but an edit is the producer's chord, and a
                // borrowing is the model's, so the edit is kept.
                let _ = borrow(&numeral, roman, chords, &mut colour_rng);
                (numeral, std::borrow::Cow::Borrowed(roman), extension)
            }
            None => {
                // ⚠ The track's numeral for this bar, when there is a track and
                // it reads; a numeral it cannot read falls back to the model's,
                // as an edit's does, never to silence.
                let tracked = (!track.is_empty())
                    .then(|| track[index % track.len()].as_str())
                    .filter(|roman| Numeral::parse(roman).is_some());
                let authored = tracked.unwrap_or_else(|| family[index % family.len()].as_str());
                let Some(numeral) = Numeral::parse(authored) else {
                    continue;
                };
                let (borrowed, chosen) = borrow(&numeral, authored, chords, &mut colour_rng);
                match (tracked, &home, &home_key) {
                    // The track's chord is the song's, so no borrowing colours it.
                    (Some(roman), ..) => (numeral, std::borrow::Cow::Borrowed(roman), None),
                    // ⛔ The family's chord, where its own kind of key has it
                    // ([`Home`]). Counted from the home tonic in the session's
                    // scale, it is the same root there or it is not.
                    (None, Some(home), Some(home_key)) => {
                        let moved = borrowed.moved(home.steps);
                        let session = theory::harmonic_degrees(ctx.scale);
                        let here = (i32::from(ctx.key_root)
                            + theory::degree_semitone(session, moved.degree)
                            + moved.accidental)
                            .rem_euclid(12);
                        let there = home.root_of(&borrowed);
                        if here == there && borrowed.accidental == 0 {
                            // The session's scale has this chord on this root:
                            // stacked through it, as written or as moved.
                            if home.steps == 0 {
                                (borrowed, chosen, None)
                            } else {
                                let name = moved.spelled();
                                (moved, std::borrow::Cow::Owned(name), None)
                            }
                        } else {
                            // It does not: the chord as its own key has it, named
                            // as the session reads that root.
                            key = home_key;
                            let name = theory::numeral_for(
                                ctx.key_root,
                                ctx.scale,
                                there as u8,
                                borrowed.major,
                            ) + if borrowed.diminished { "°" } else { "" };
                            (borrowed, std::borrow::Cow::Owned(name), None)
                        }
                    }
                    (None, ..) => (borrowed, chosen, None),
                }
            }
        };

        let mut tones = realize(
            &numeral,
            chords,
            key,
            &mut colour_rng,
            adjacent_second > 0.0,
            index,
        );
        if let Some(extension) = extension {
            extend(&mut tones, &numeral, ctx, extension);
        }
        if tones.is_empty() {
            continue;
        }

        let voiced = voice(
            &tones,
            low,
            high,
            open,
            stepwise.then_some(previous_top).flatten(),
            &mut voicing_rng,
        );
        // ⛔⛔ **THIS USED TO `continue`, AND IT PUNCHED A HOLE IN THE HARMONY**
        // (2026-08-24). Skipping the slot means no `ChordEvent` is pushed for it,
        // so the events stop tiling the pattern and everything written against the
        // harmony — melody and bass both — has a stretch with nothing under it.
        // `the_harmony_covers_the_whole_pattern_with_no_gaps` caught it as
        // *"house-1990s-126-organ-stab seed 1: gap or overlap"*, an event starting at 11520
        // while the running total was still 7680 because two slots had vanished.
        //
        // ⚠ **The cause is the voicing register, and it is the fifth instance of
        // one bug class found this session.** `voice()` returns empty when the
        // chord's tones do not fit between `low` and `high` — `house-1990s-126-organ-stab`
        // authors `[52, 74]`, `house-1990s-120-organ-stab` `[52, 72]` — exactly as
        // `octaves_of` did for the bassline and `pitch_class_in_register` for the
        // 808. Every one of them read "empty" as "generate nothing".
        //
        // ▶ **A chord slot always gets a chord.** The root, placed in the register
        // by [`theory::nearest_octave_to_register`], is the least invention that
        // keeps the harmony continuous — and a root is never the wrong note for the
        // chord it belongs to.
        let voiced = if voiced.is_empty() {
            // ⚠ **THE HIGHEST octave in the register, not the nearest.** Placing it
            // at the floor put a chord where the BASS lives: `the_bass_stays_under
            // _the_harmony` caught it as *"detroit-bounce-2010s-97-piano seed 1: the bass reached 47 and
            // the chords start at 45"*, because a bare root at the bottom of a
            // [36, 60] voicing register sits below a bassline that legitimately
            // reaches into its own upper octave. A voicing normally stacks upward
            // from `low`, so the bottom is only ever the ROOT of a full chord — a
            // lone note there reads as bass, not harmony.
            let class = tones[0].rem_euclid(12) as u8;
            let top = (low..=high).rfind(|p| p % 12 == class);
            vec![top.unwrap_or_else(|| theory::nearest_octave_to_register(class, low, high))]
        } else {
            voiced
        };
        previous_top = voiced.last().copied();

        // The colour note goes on top of the voicing rather than into the
        // chord's tones: it is a *voicing* decision, and calling it a chord
        // tone would let the melody land on it as if it were consonant.
        let mut voiced = voiced;
        // ⛔ By fixed rule, never drawn (Mixed In Key US 11,640,815 B2; the owner's "Fixed-rule pitches", 2026-12-05):
        // the added second when the style asks for it at least half the time.
        if adjacent_second >= 0.5 {
            if let Some(colour) = adjacent_colour(&voiced, ctx, high) {
                voiced.push(colour);
            }
        }

        for pitch in &voiced {
            notes.push(Note {
                model_vel: None,
                start_tick: *start,
                len_ticks: *len,
                pitch: *pitch,
                vel: CHORD_VELOCITY,
                slide_to_pitch: None,
                slide_ms: None,
                slide_overlap_ticks: None,
                timing_locked: false,
                articulation: None,
                reversed: false,
                chance: None,
                vel_range: None,
            });
        }

        events.push(ChordEvent {
            roman: authored.into_owned(),
            // ⚠ `rem_euclid`, not `%`: a `bI` in C is -1, and `-1 % 12` cast to
            // `u8` is 255 — read downstream as D♯ rather than B.
            root: tones[0].rem_euclid(12) as u8,
            tones: tones.iter().map(|t| t.rem_euclid(12) as u8).collect(),
            start_tick: *start,
            len_ticks: *len,
        });
    }

    Chords {
        track: LaneTrack {
            lane: Lane::Chords,
            notes,
        },
        events,
    }
}

/// The register a chord is voiced into.
fn register(chords: Option<&Value>) -> (u8, u8) {
    match pair(block(chords, "voicing"), "register") {
        Some((low, high)) if low >= 0.0 && high > low && high <= 127.0 => (low as u8, high as u8),
        _ => DEFAULT_REGISTER,
    }
}

/// Pick a progression by weight, honouring `maxChords`.
///
/// Answers the progression and the kind of key it was written in, read off the
/// family **as authored**: `maxChords` and `avoid` cut it short afterwards, and
/// a minor key's `V i` kept to its first chord is still a minor progression,
/// never a major one because `V` alone looks like it.
fn sample_family(chords: Option<&Value>, _rng: &mut impl Rng) -> (Vec<String>, Option<Kind>) {
    let families = chords
        .and_then(|c| c.get("progressionFamilies"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if families.is_empty() {
        return (Vec::new(), None);
    }

    let weights: Vec<f64> = families
        .iter()
        .map(|f| {
            f.get("weight")
                .and_then(Value::as_f64)
                .unwrap_or(1.0)
                .max(0.0)
        })
        .collect();
    let total: f64 = weights.iter().sum();

    // Every weight zero is an authoring mistake rather than "never play
    // chords"; falling back to the first family keeps the part audible and
    // `datasetc`'s weight-sanity lint is what reports it. ⛔ So is a total too
    // big to sum (found by the RC mark, 2026-11-12): an infinite one panics
    // `random_range`.
    let chosen = if total <= 0.0 || !total.is_finite() {
        0
    } else {
        // ⛔ By fixed rule, never drawn (Mixed In Key US 11,640,815 B2; the owner's "Fixed-rule pitches", 2026-12-05):
        // the style's heaviest family (the first on a tie).
        weights
            .iter()
            .enumerate()
            .fold(
                (0, f64::MIN),
                |best, (at, w)| if *w > best.1 { (at, *w) } else { best },
            )
            .0
    };

    let mut roman: Vec<String> = families[chosen]
        .get("roman")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let written_in = Kind::of_family(&roman);

    // `avoid` is a veto, applied after the family is picked rather than by
    // skipping families that contain a vetoed chord: a model that avoids `ii°`
    // and authors one family containing it still wants that family's other
    // chords, and dropping the whole progression would leave it silent.
    let avoided = avoid(chords);
    if !avoided.is_empty() {
        roman.retain(|text| Numeral::parse(text).is_none_or(|numeral| !avoided.contains(&numeral)));
    }

    if let Some(max) = chords
        .and_then(|c| c.get("maxChords"))
        .and_then(Value::as_u64)
    {
        roman.truncate(max.max(1) as usize);
    }
    (roman, written_in)
}

/// Numerals the model refuses to use.
///
/// `_defaults` avoids `ii_dim` for the reason the corpus gives — a diminished
/// ii is the one common-practice chord that pop and hip-hop essentially never
/// use — and every model inherits it.
fn avoid(chords: Option<&Value>) -> Vec<Numeral> {
    chords
        .and_then(|c| c.get("avoid"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .filter_map(Numeral::parse)
                .collect()
        })
        .unwrap_or_default()
}

/// Where each chord starts and how long it lasts, filling the whole pattern.
fn layout(
    chords: Option<&Value>,
    ctx: &SessionContext,
    family_len: usize,
    rng: &mut impl Rng,
) -> Vec<(u32, u32)> {
    let total = ctx.total_ticks();
    if total == 0 || family_len == 0 {
        return Vec::new();
    }

    // ⛔ **Plain → busy, and this list is the ordering TASK-125 leans along.** A
    // vamp is one chord for the whole clip; a syncopated cell changes two to four
    // times a bar and stops lining up with it. Only values the model authored are
    // reachable — see `read::string_spec_leaning`.
    const BUSYNESS: &[&str] = &["vamp", "2_bars_per_chord", "1_per_bar", "syncopated_cell"];
    let rhythm = string_spec_leaning(
        "chords",
        chords,
        "harmonicRhythm",
        ctx.complexity,
        ctx.macros_for(crate::Part::Chords),
        BUSYNESS,
        rng,
    )
    .as_deref()
    .and_then(HarmonicRhythm::parse)
    .unwrap_or(HarmonicRhythm::OnePerBar);

    let bar = ctx.ticks_per_bar();
    let beat = grid::ticks_per_beat(ctx);

    let mut slots = Vec::new();
    match rhythm {
        HarmonicRhythm::Vamp => slots.push((0, total)),
        HarmonicRhythm::OnePerBar => fill(&mut slots, total, |_| bar),
        HarmonicRhythm::TwoBarsPerChord => fill(&mut slots, total, |_| bar * 2),
        HarmonicRhythm::SyncopatedCell => {
            // `chordDurationBeats` is a range, and each cell is drawn from it
            // independently — a fixed cell length would land back on the bar
            // and stop being syncopated.
            let (min, max) = pair(chords, "chordDurationBeats").unwrap_or((3.0, 5.0));
            let (min, max) = (min.max(1.0) as u32, max.max(1.0) as u32);
            // ⚠ **Inverted, because a SHORTER cell is the busier one**: two beats
            // a chord is busier than eight. Drawn over `u32` — `draw` is generic
            // precisely so this stays a whole-number draw off the same stream the
            // line it replaced used; see its doc for why that matters more than
            // it looks.
            // ⚠ The inversion is declared in `read::LEANING`, not asserted here
            // (TASK-170) — that table is the one place the switch's reach is
            // reviewable.
            // ⛔ **The switch AND the knob** (TASK-220). `read::lean_for` is the
            // one router, so this row's `Knob::Complexity` entry in `LEANING`
            // means something now instead of being a column nothing read.
            let busy = read::lean_for(
                ctx.complexity,
                ctx.macros_for(crate::Part::Chords),
                "chords",
                "chordDurationBeats",
            );
            fill(&mut slots, total, |_| {
                beat * crate::context::draw_leaning(busy, min, max, rng)
            });
        }
    }
    slots
}

/// Lay slots end to end until the pattern is full, trimming the last one.
///
/// The trim is what keeps the part inside the pattern: a 5-beat cell starting
/// in the last bar would otherwise write a chord that runs past the loop and
/// gets exported as a note with no end.
fn fill(slots: &mut Vec<(u32, u32)>, total: u32, mut length: impl FnMut(usize) -> u32) {
    let mut at = 0;
    while at < total {
        let len = length(slots.len()).max(1).min(total - at);
        slots.push((at, len));
        at += len;
    }
}

/// Turn a numeral into pitch classes, in stacking order.
fn realize(
    numeral: &Numeral,
    chords: Option<&Value>,
    ctx: &SessionContext,
    rng: &mut impl Rng,
    _colour_ready: bool,
    position: usize,
) -> Vec<i32> {
    let degrees = theory::harmonic_degrees(ctx.scale);
    let key = i32::from(ctx.key_root);

    let root = key + theory::degree_semitone(degrees, numeral.degree) + numeral.accidental;

    // Stack thirds *through the scale*: degrees d, d+2, d+4 (+6, +8). The
    // chord is therefore in the key by construction.
    let stacked = |step: i32| {
        key + theory::degree_semitone(degrees, numeral.degree + step) + numeral.accidental
    };
    let mut tones = vec![root, stacked(2), stacked(4)];

    // The numeral's case is a correction on the scale's own answer. When they
    // agree it changes nothing; when they disagree, that disagreement *is* the
    // borrowed chord (a `V` in a minor key).
    let third = tones[1] - tones[0];
    if numeral.major && third == 3 {
        tones[1] += 1;
    } else if !numeral.major && third == 4 && !numeral.diminished {
        tones[1] -= 1;
    }
    if numeral.diminished {
        if tones[1] - tones[0] == 4 {
            tones[1] -= 1;
        }
        if tones[2] - tones[0] == 7 {
            tones[2] -= 1;
        }
    } else if numeral.accidental != 0 {
        // ⛔ **A flat or a sharp names a chord from outside the key: a plain
        // triad on that root.** Stacked through the scale and slid a semitone it
        // took the shape of the scale's own chord beside it, and where that one
        // is diminished — the second of a minor key — a `bII` came out with its
        // fifth: B♭–D–E in A minor, a tritone inside the one chord a drill
        // progression leans on. The case says the third; the fifth is perfect.
        tones[2] = tones[0] + 7;
    }

    // Extensions, as authored weights over triad/seventh/ninth.
    let extensions = block(chords, "extensions");
    let triad = number(extensions, "triad", 1.0, rng).max(0.0);
    let seventh = number(extensions, "seventh", 0.0, rng).max(0.0);
    let ninth = number(extensions, "ninth", 0.0, rng).max(0.0);
    let total = triad + seventh + ninth;
    // ⚠ Finite too: three authored shares near `f64::MAX` sum to infinity.
    if total > 0.0 && total.is_finite() {
        // ⛔⛔ **By a fixed schedule, never drawn** (Mixed In Key US 11,640,815 B2; the owner's
        // "Fixed rules, musical moods", 2026-12-06): the model's shares laid out in order across
        // the progression. Chord `position` is extended when the running share of extended chords
        // crosses a whole number — as a straight line is drawn pixel by pixel — and an extended
        // chord is a ninth on the same rule among the extended ones. So a genre keeps its share of
        // sevenths and ninths over a song (lo-fi richer than boom bap) with nothing drawn.
        #[allow(clippy::cast_precision_loss)]
        // ⚠ Centred (rounded, not floored): a floored schedule never extends a progression's
        // first chord, which left a 4-chord loop at 85 % with only 3 of 4.
        let crossed = |at: usize, share: f64| {
            ((at + 1) as f64 * share + 0.5).floor() > (at as f64 * share + 0.5).floor()
        };
        let extended = (seventh + ninth) / total;
        if crossed(position, extended) {
            tones.push(stacked(6));
            // The extended chords before this one, and the ninths' share among them.
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            let before = (position as f64 * extended + 0.5).floor() as usize;
            if crossed(before, ninth / (seventh + ninth)) {
                tones.push(stacked(8));
            }
        }
    }

    match colour(chords, rng) {
        Colour::None => {}
        // Sus chords replace the third with a scale step, which is what makes
        // them 0-2-7 and 0-5-7 rather than an arbitrary cluster.
        Colour::Sus4 => tones[1] = stacked(3),
        // Drill's "middle note drop": the third alone falls a semitone, which
        // is a colour rather than a change of chord — the root and fifth are
        // untouched, so the progression still reads as the numeral authored.
        Colour::MiddleDrop => tones[1] -= 1,
    }

    tones
}

/// Replace the model's drawn extension and colour with the one an edit names.
///
/// Applied after [`realize`] so its draws are all still made: the edit changes
/// this chord, never the colour of the chords after it.
fn extend(tones: &mut Vec<i32>, numeral: &Numeral, ctx: &SessionContext, extension: Extension) {
    let degrees = theory::harmonic_degrees(ctx.scale);
    let key = i32::from(ctx.key_root);
    let stacked = |step: i32| {
        key + theory::degree_semitone(degrees, numeral.degree + step) + numeral.accidental
    };
    // The triad as the numeral spells it, before any colour touched the third.
    let mut third = stacked(2);
    if numeral.major && third - tones[0] == 3 {
        third += 1;
    } else if !numeral.major && third - tones[0] == 4 {
        third -= 1;
    }
    tones.truncate(3);
    tones[1] = third;
    tones[2] = stacked(4);
    match extension {
        Extension::Sixth => tones.push(stacked(5)),
        Extension::Seventh => tones.push(stacked(6)),
        Extension::Ninth => tones.extend([stacked(6), stacked(8)]),
        Extension::Eleventh => tones.extend([stacked(6), stacked(8), stacked(10)]),
        Extension::Thirteenth => {
            tones.extend([stacked(6), stacked(8), stacked(10), stacked(12)]);
        }
        Extension::Sus2 => tones[1] = stacked(1),
        Extension::Sus4 => tones[1] = stacked(3),
    }
}

/// Swap in a borrowed chord on the degree it borrows from.
///
/// `"borrowed": { "V": 0.1 }` is trap's authoring for the most common
/// borrowing in a minor key (research: "V is the most common borrowed chord in
/// minor"). It applies to whatever the family put on that degree — a family
/// with a `v` in it becomes a family with a `V` in it one time in ten — which
/// is why it is a separate knob from writing `V` into the family itself.
///
/// The accidental has to match as well as the degree: a `bII` and a `II` are
/// different chords, and borrowing one for the other would move the root.
fn borrow<'a>(
    numeral: &Numeral,
    authored: &'a str,
    chords: Option<&Value>,
    _rng: &mut impl Rng,
) -> (Numeral, std::borrow::Cow<'a, str>) {
    let Some(borrowed) = chords
        .and_then(|c| c.get("borrowed"))
        .and_then(Value::as_object)
    else {
        return (numeral.clone(), std::borrow::Cow::Borrowed(authored));
    };

    for (symbol, probability) in borrowed {
        let Some(candidate) = Numeral::parse(symbol) else {
            continue;
        };
        if candidate.degree != numeral.degree || candidate.accidental != numeral.accidental {
            continue;
        }
        if candidate == *numeral {
            continue;
        }
        let probability = probability.as_f64().unwrap_or(0.0).clamp(0.0, 1.0);
        // ⛔ By fixed rule, never drawn (Mixed In Key US 11,640,815 B2; the owner's "Fixed-rule pitches", 2026-12-05):
        // borrowed when the style says so at least half the time.
        if probability >= 0.5 {
            return (candidate, std::borrow::Cow::Owned(symbol.clone()));
        }
    }

    (numeral.clone(), std::borrow::Cow::Borrowed(authored))
}

/// Which colour, if any, this chord takes.
fn colour(chords: Option<&Value>, _rng: &mut impl Rng) -> Colour {
    // Two spellings in the dataset for two different devices: trap authors
    // `susSubstitutionProb` (sus only), drill authors `susOrDimProb` (sus or
    // the middle-note drop). Both are read; a model authoring neither takes no
    // colour.
    let sus_only = chords
        .and_then(|c| c.get("susSubstitutionProb"))
        .and_then(Value::as_f64);
    let sus_or_dim = chords
        .and_then(|c| c.get("susOrDimProb"))
        .and_then(Value::as_f64);

    let (probability, with_dim) = match (sus_only, sus_or_dim) {
        (Some(p), _) => (p, false),
        (None, Some(p)) => (p, true),
        (None, None) => return Colour::None,
    };

    // ⛔ By fixed rule, never drawn (Mixed In Key US 11,640,815 B2; the owner's "Fixed-rule pitches", 2026-12-05):
    // a colour when the style asks for one at least half the time: a dropped middle where it
    // may, else a sus4.
    if probability < 0.5 {
        return Colour::None;
    }
    if with_dim {
        Colour::MiddleDrop
    } else {
        Colour::Sus4
    }
}

/// Place the chord's pitch classes in the register.
///
/// `previous_top` asks for the inversion whose top voice moves least from the
/// last chord — `topVoiceStepwise`, which is what stops a progression sounding
/// like four unrelated block chords.
/// How far above the best voice-leading cost a voicing may sit and still be
/// worth reaching for, in semitones.
///
/// ⛔ **This is what stops the harmony saturating (TASK-126).** Taking the strict
/// minimum made a voicing a pure function of the chord, so a model's whole
/// reachable harmony was *families × extension rolls* and nothing else: measured
/// 2026-08-04, `rage` reached **8 distinct progressions in 1,000 seeds** while
/// its melody reached 823. Every other part varies its note content per seed and
/// this one did not.
///
/// **Two semitones rather than "any voicing", because voice leading is the
/// point of the scoring in the first place.** With a previous chord the cost is
/// how far the top voice moves, so a tolerance of 2 keeps the top voice stepwise
/// — which is what `topVoiceStepwise` asks for — while letting the inversion and
/// the octave underneath it move. With no previous chord the cost is the
/// inversion index, so every inversion is in range and the first chord of a
/// progression is free, which is correct: there is nothing yet to lead from.
const VOICING_TOLERANCE: i32 = 2;

fn voice(
    tones: &[i32],
    low: u8,
    high: u8,
    open: bool,
    previous_top: Option<u8>,
    rng: &mut impl Rng,
) -> Vec<u8> {
    // Every voicing that fits, with its cost — rather than the running best, so
    // the choice among the good ones can be made once at the end.
    let mut candidates: Vec<(i32, Vec<u8>)> = Vec::new();

    // An open voicing needs somewhere to drop *to*. Stacking from the
    // register's floor leaves none — the dropped voice would land under it and
    // the chord comes out closed, which is how "open" silently stopped meaning
    // anything. So the open attempt starts an octave up and falls back to the
    // floor when the register is too narrow to hold it there.
    let bases: &[i32] = if open { &[12, 0] } else { &[0] };

    for offset_octave in bases {
        let floor = i32::from(low) + offset_octave;

        for inversion in 0..tones.len() {
            let mut pitches = Vec::with_capacity(tones.len());
            // Stack upwards from the floor, so the chord is never spelled
            // downwards out of range.
            let mut previous = floor - 1;
            let mut fits = true;

            for offset in 0..tones.len() {
                let class = tones[(inversion + offset) % tones.len()].rem_euclid(12);
                let mut pitch = floor + (class - floor.rem_euclid(12)).rem_euclid(12);
                while pitch <= previous {
                    pitch += 12;
                }
                if pitch > i32::from(high) {
                    fits = false;
                    break;
                }
                previous = pitch;
                pitches.push(pitch as u8);
            }

            if !fits || pitches.is_empty() {
                continue;
            }

            if open && pitches.len() >= 3 {
                // Drop-2: the second voice from the top falls an octave, which
                // is what "open" means in every voicing text.
                let index = pitches.len() - 2;
                let dropped = i32::from(pitches[index]) - 12;
                if dropped < i32::from(low) {
                    continue;
                }
                pitches[index] = dropped as u8;
                pitches.sort_unstable();
            }

            let cost = match (previous_top, pitches.last()) {
                (Some(previous), Some(top)) => (i32::from(*top) - i32::from(previous)).abs(),
                // With nothing to move from, root position is the answer, so
                // every later inversion costs more.
                _ => inversion as i32,
            };

            candidates.push((cost, pitches));
        }

        // The higher base worked, so do not also try the floor — that fallback
        // exists for a register too narrow to open, not as a second candidate.
        if !candidates.is_empty() {
            break;
        }
    }

    let Some(best_cost) = candidates.iter().map(|(cost, _)| *cost).min() else {
        return Vec::new();
    };

    // ⚠ **Retain rather than sort.** The candidates are built in inversion
    // order, so keeping them in that order means the chosen index depends only
    // on this chord's own options — a sort would make the pick depend on how
    // ties happened to compare, which is the kind of thing that moves every
    // golden snapshot for no musical reason.
    candidates.retain(|(cost, _)| *cost <= best_cost + VOICING_TOLERANCE);

    let pick = rng.random_range(0..candidates.len());
    candidates.swap_remove(pick).1
}

/// The scale step above the voicing's top note — pluggnb's adjacent-2nd colour
/// (FR-004).
///
/// A *step*, not a semitone: the note has to be in the key or it stops being a
/// colour and becomes a wrong note.
///
/// ⛔ **The key is [`theory::harmonic_degrees`], not [`theory::scale_semitones`],
/// because that is the table [`realize`] stacked the chord out of.** The two are
/// the same row for every seven-note scale and disagree on the reduced ones: the
/// blues scale's flat fifth is not a degree of the natural minor the harmony is
/// built in, so stepping through the *scale* put a colour note on it that was
/// neither a chord tone nor in the key —
/// `chords::every_generated_pitch_is_in_the_key_or_is_a_modeled_alteration`
/// caught it on `trap-soul-2010s-86-church-organ`. Seven degrees also means the step above is
/// always a second; through a five-note scale it was a third or a fourth.
fn adjacent_colour(voiced: &[u8], ctx: &SessionContext, high: u8) -> Option<u8> {
    let top = *voiced.last()?;
    let degrees = theory::harmonic_degrees(ctx.scale);
    let relative = (i32::from(top) - i32::from(ctx.key_root)).rem_euclid(12);
    let index = degrees.iter().position(|d| i32::from(*d) == relative)?;
    let step = theory::degree_semitone(degrees, index as i32 + 2) - i32::from(degrees[index]);
    let colour = i32::from(top) + step;
    (colour <= i32::from(high) && colour <= 127).then_some(colour as u8)
}

/// Every scale a session can be in, for the tests below.
#[cfg(test)]
const ALL_SCALES: [Scale; 12] = [
    Scale::NaturalMinor,
    Scale::HarmonicMinor,
    Scale::Phrygian,
    Scale::PhrygianDominant,
    Scale::Dorian,
    Scale::Major,
    Scale::Mixolydian,
    Scale::Lydian,
    Scale::Aeolian,
    Scale::MinorPentatonic,
    Scale::MajorPentatonic,
    Scale::Blues,
];

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_numerals_the_dataset_authors_all_parse() {
        for (text, degree, major) in [
            ("i", 1, false),
            ("iv", 4, false),
            ("v", 5, false),
            ("V", 5, true),
            ("VI", 6, true),
            ("III", 3, true),
            ("VII", 7, true),
        ] {
            let parsed = Numeral::parse(text).unwrap_or_else(|| panic!("{text} did not parse"));
            assert_eq!(parsed.degree, degree, "{text}");
            assert_eq!(parsed.major, major, "{text}");
            assert_eq!(parsed.accidental, 0, "{text}");
        }

        let flat_two = Numeral::parse("bII").unwrap();
        assert_eq!(
            (flat_two.degree, flat_two.accidental, flat_two.major),
            (2, -1, true)
        );

        let dim = Numeral::parse("vii°").unwrap();
        assert!(dim.diminished);
    }

    #[test]
    fn a_numeral_the_table_cannot_read_is_refused() {
        // Guessing would put a chord on a root the model never asked for.
        assert!(Numeral::parse("").is_none());
        assert!(Numeral::parse("viii").is_none());
        assert!(Numeral::parse("Iv").is_none(), "mixed case says two things");
        assert!(Numeral::parse("I7").is_none());
        assert!(Numeral::parse("8").is_none());
    }

    #[test]
    fn a_minor_key_realizes_its_diatonic_chords() {
        // C natural minor: i = C-Eb-G, VI = Ab-C-Eb, III = Eb-G-Bb.
        let ctx = SessionContext {
            key_root: 0,
            scale: Scale::NaturalMinor,
            ..Default::default()
        };
        let mut rng = rng::root_stream(1);
        let mut triad = |text: &str| {
            let tones = realize(
                &Numeral::parse(text).unwrap(),
                None,
                &ctx,
                &mut rng,
                false,
                0,
            );
            tones
                .iter()
                .take(3)
                .map(|t| t.rem_euclid(12))
                .collect::<Vec<_>>()
        };

        assert_eq!(triad("i"), vec![0, 3, 7]);
        assert_eq!(triad("VI"), vec![8, 0, 3]);
        assert_eq!(triad("III"), vec![3, 7, 10]);
        assert_eq!(triad("iv"), vec![5, 8, 0]);
        assert_eq!(triad("VII"), vec![10, 2, 5]);
    }

    #[test]
    fn an_uppercase_numeral_borrows_the_major_third_the_scale_does_not_have() {
        // The borrowed dominant: `v` in C minor is G-Bb-D, `V` is G-B-D. The
        // case is the whole difference, and it is the one note that leaves the
        // key — which is what a borrowed chord *is*.
        let ctx = SessionContext {
            key_root: 0,
            scale: Scale::NaturalMinor,
            ..Default::default()
        };
        let mut rng = rng::root_stream(2);

        let minor = realize(
            &Numeral::parse("v").unwrap(),
            None,
            &ctx,
            &mut rng,
            false,
            0,
        );
        let major = realize(
            &Numeral::parse("V").unwrap(),
            None,
            &ctx,
            &mut rng,
            false,
            0,
        );
        assert_eq!(minor[1] - minor[0], 3);
        assert_eq!(major[1] - major[0], 4);
        assert_eq!(major[0], minor[0], "same root, different third");
    }

    #[test]
    fn a_diatonic_chord_is_in_the_scale_in_every_scale() {
        // FR-004's acceptance criterion, structurally: stacking thirds through
        // the scale cannot leave it, so this holds without a filter anywhere.
        for scale in ALL_SCALES {
            let ctx = SessionContext {
                key_root: 7,
                scale,
                ..Default::default()
            };
            let degrees = theory::harmonic_degrees(scale);
            let mut rng = rng::root_stream(3);

            for numeral in ["i", "iv", "VI", "VII", "III"] {
                let tones = realize(
                    &Numeral::parse(numeral).unwrap(),
                    None,
                    &ctx,
                    &mut rng,
                    false,
                    0,
                );
                for tone in &tones {
                    let relative = (tone - i32::from(ctx.key_root)).rem_euclid(12);
                    // The case correction may raise a third out of the scale —
                    // that is the modeled borrowing, and only the third.
                    let in_scale = degrees.iter().any(|d| i32::from(*d) == relative);
                    let borrowed_third = tones.get(1) == Some(tone);
                    assert!(
                        in_scale || borrowed_third,
                        "{scale:?} {numeral}: {tone} is neither in scale nor the third"
                    );
                }
            }
        }
    }

    #[test]
    fn a_voicing_stays_inside_its_register_and_ascends() {
        // Every candidate, not one draw: the register and the ascent are
        // invariants of *all* the voicings sampling can now reach, so a single
        // call would leave the other two thirds of them unchecked.
        let mut rng = rng::stream(5, "test/voicing");
        for tones in [vec![0, 3, 7], vec![0, 4, 7, 10], vec![2, 5, 9, 0, 4]] {
            for _ in 0..50 {
                let voiced = voice(&tones, 48, 72, false, None, &mut rng);
                assert!(!voiced.is_empty(), "{tones:?} could not be voiced");
                assert!(
                    voiced.iter().all(|p| (48..=72).contains(p)),
                    "{tones:?} -> {voiced:?}"
                );
                assert!(
                    voiced.windows(2).all(|w| w[0] < w[1]),
                    "{tones:?} -> {voiced:?} is not ascending"
                );
            }
        }
    }

    #[test]
    fn a_register_too_narrow_for_the_chord_writes_nothing() {
        // Better than a chord folded on top of itself: the caller drops the
        // slot, and `datasetc`'s register lint is what reports the authoring.
        let mut rng = rng::stream(1, "test/voicing");
        assert!(voice(&[0, 4, 7], 60, 62, false, None, &mut rng).is_empty());
    }

    #[test]
    fn the_top_voice_leads_more_closely_than_an_unled_one() {
        // `topVoiceStepwise`: from a chord topping out at 67, the next chord's
        // top note stays near it rather than snapping to root position.
        //
        // ⚠ **Stated over a run rather than a single draw** (TASK-126). The
        // voicing now samples among the candidates within `VOICING_TOLERANCE`
        // of the best, so any one draw may legitimately be a semitone or two
        // off the nearest — the claim `topVoiceStepwise` actually makes is
        // about where the top voice *tends* to sit, and a single pair of calls
        // was only ever testing the tie-break order.
        let mean_move = |previous: Option<u8>| {
            let mut rng = rng::stream(7, "test/voicing");
            let runs = 200;
            let total: i32 = (0..runs)
                .map(|_| {
                    let voiced = voice(&[5, 9, 0], 48, 72, false, previous, &mut rng);
                    (i32::from(*voiced.last().unwrap()) - 67).abs()
                })
                .sum();
            f64::from(total) / f64::from(runs)
        };

        let led = mean_move(Some(67));
        let free = mean_move(None);
        assert!(
            led < free,
            "a led top voice ({led:.2} semitones) should move less than an unled one ({free:.2})"
        );
    }

    #[test]
    fn an_open_voicing_is_wider_than_a_close_one() {
        // Drop-2 lowers the second voice from the top by an octave, so an open
        // voicing is wider on every draw rather than on average.
        let mut rng = rng::stream(3, "test/voicing");
        let span = |v: &Vec<u8>| i32::from(*v.last().unwrap()) - i32::from(v[0]);
        for _ in 0..50 {
            let close = voice(&[0, 3, 7], 48, 72, false, None, &mut rng);
            let open = voice(&[0, 3, 7], 48, 72, true, None, &mut rng);
            assert!(span(&open) > span(&close), "{open:?} vs {close:?}");
        }
    }

    #[test]
    fn a_vamp_holds_one_chord_and_a_bar_rhythm_changes_every_bar() {
        let ctx = SessionContext::default();
        let mut rng = rng::root_stream(4);

        let vamp = json!({ "harmonicRhythm": "vamp" });
        assert_eq!(
            layout(Some(&vamp), &ctx, 4, &mut rng),
            vec![(0, ctx.total_ticks())]
        );

        let per_bar = json!({ "harmonicRhythm": "1_per_bar" });
        let slots = layout(Some(&per_bar), &ctx, 4, &mut rng);
        assert_eq!(slots.len(), 4);
        assert!(slots.iter().all(|(_, len)| *len == ctx.ticks_per_bar()));
    }

    #[test]
    fn a_syncopated_cell_stops_lining_up_with_the_bar() {
        // The bounce: 3–5 beat cells against a 4-beat bar. If every change
        // landed on a bar line the device would be doing nothing.
        let ctx = SessionContext::default();
        let mut rng = rng::root_stream(5);
        let block = json!({
            "harmonicRhythm": "syncopated_cell",
            "chordDurationBeats": [3, 5]
        });

        let slots = layout(Some(&block), &ctx, 4, &mut rng);
        let bar = ctx.ticks_per_bar();
        assert!(slots.len() > 1);
        assert!(
            slots.iter().any(|(start, _)| !start.is_multiple_of(bar)),
            "no change fell off the bar: {slots:?}"
        );
    }

    #[test]
    fn every_layout_covers_the_pattern_exactly_once() {
        // A gap is a bar with no harmony under it; an overlap is two chords at
        // once. Both are silent failures in a MIDI file.
        let ctx = SessionContext::default();
        for rhythm in ["vamp", "1_per_bar", "2_bars_per_chord", "syncopated_cell"] {
            let block = json!({ "harmonicRhythm": rhythm });
            for seed in 0..8u64 {
                let slots = layout(Some(&block), &ctx, 3, &mut rng::root_stream(seed));
                let mut at = 0;
                for (start, len) in &slots {
                    assert_eq!(*start, at, "{rhythm} seed {seed}: {slots:?}");
                    at += len;
                }
                assert_eq!(at, ctx.total_ticks(), "{rhythm} seed {seed}: {slots:?}");
            }
        }
    }

    #[test]
    fn sus_replaces_the_third_with_the_fourth_by_rule() {
        // ⛔ Fixed rules (2026-12-06, Mixed In Key US 11,640,815 B2): a sus chord is the sus4 form,
        // 0-5-7, every time — never one of two forms drawn by the seed. Read off the C minor tonic so
        // the numbers are the textbook ones.
        let ctx = SessionContext {
            key_root: 0,
            scale: Scale::NaturalMinor,
            ..Default::default()
        };
        let numeral = Numeral::parse("i").unwrap();
        let chords = json!({ "susSubstitutionProb": 1.0, "extensions": { "triad": 1.0 } });
        for seed in 0..40u64 {
            let mut rng = rng::root_stream(seed);
            let tones = realize(&numeral, Some(&chords), &ctx, &mut rng, false, 0);
            assert_eq!(tones[1] - tones[0], 5, "seed {seed}: got {tones:?}");
        }
    }

    /// A model that authors one four-chord family, for the edit tests below.
    #[cfg(test)]
    fn edited_model() -> StyleModel {
        let mut model = StyleModel {
            id: "x".into(),
            model_type: crate::dataset::ModelType::Genre,
            name: "X".into(),
            aliases: Vec::new(),
            tier: None,
            extends: Vec::new(),
            era: None,
            genres: Vec::new(),
            related_genres: Vec::new(),
            confidence: None,
            sources: Vec::new(),
            session: None,
            notes: None,
            blocks: Default::default(),
        };
        model.blocks.insert(
            "chords".into(),
            json!({
                "progressionFamilies": [{ "roman": ["i", "VI", "III", "VII"], "weight": 1 }],
                "harmonicRhythm": "1_per_bar"
            }),
        );
        model
    }

    /// ⛔ Found by the RC mark, 2026-11-12: a family's `weight` and the
    /// `extensions` shares are linted for nothing, so two finite values near
    /// `f64::MAX` sum to infinity and `random_range(0.0..inf)` panics — with
    /// `panic = "abort"`, the host's process. A user model can author either.
    #[test]
    fn weights_too_big_to_sum_still_give_chords_rather_than_panicking() {
        for block in [
            json!({
                "progressionFamilies": [
                    { "roman": ["i", "VI"], "weight": 1e308 },
                    { "roman": ["i", "iv"], "weight": 1e308 }
                ],
                "harmonicRhythm": "1_per_bar"
            }),
            json!({
                "progressionFamilies": [{ "roman": ["i", "VI"], "weight": 1 }],
                "harmonicRhythm": "1_per_bar",
                "extensions": { "triad": 1e308, "seventh": 1e308 }
            }),
        ] {
            let mut model = edited_model();
            model.blocks.insert("chords".into(), block);
            let built = generate(&model, &SessionContext::default(), 3);
            assert!(!built.events.is_empty(), "no chords were written");
        }
    }

    /// ⛔⛔ **FMM-N65: THE CHORD TRACK SETS ONE CHORD A BAR, AND THE KEY READS IT.**
    /// A model whose own progression is two bars a chord plays the track's four
    /// chords one a bar: in F natural minor, `i VI III VII` is F, D♭, A♭, E♭.
    #[test]
    fn a_chord_track_plays_one_chord_a_bar_in_the_key() {
        let mut model = edited_model();
        model.blocks.insert(
            "chords".into(),
            json!({
                "progressionFamilies": [{ "roman": ["iv", "V"], "weight": 1 }],
                "harmonicRhythm": "2_bars_per_chord"
            }),
        );
        let ctx = SessionContext {
            key_root: 5,
            scale: crate::pattern::Scale::NaturalMinor,
            bars: 4,
            chord_track: Some(vec!["i".into(), "VI".into(), "III".into(), "VII".into()]),
            ..SessionContext::default()
        };
        let played = generate(&model, &ctx, 7);
        let roots: Vec<u8> = played.events.iter().map(|e| e.root).collect();
        assert_eq!(roots, vec![5, 1, 8, 3], "{:?}", played.events);
        let bar = ctx.ticks_per_bar();
        assert!(
            played.events.iter().all(|e| e.len_ticks == bar),
            "one chord a bar"
        );
    }

    /// ⚠ A producer's own edit still wins on its bar, and a numeral the track
    /// cannot read falls back to the model's, never to silence.
    #[test]
    fn an_edit_beats_the_track_and_an_unreadable_one_falls_back() {
        let model = edited_model();
        let ctx = SessionContext {
            bars: 2,
            chord_track: Some(vec!["VI".into(), "not-a-numeral".into()]),
            chord_edits: vec![(0, "iv".into())],
            ..SessionContext::default()
        };
        let played = generate(&model, &ctx, 7);
        let romans: Vec<&str> = played.events.iter().map(|e| e.roman.as_str()).collect();
        assert_eq!(romans.len(), 2, "{romans:?}");
        assert_eq!(romans[0], "iv", "the edit lost to the track");
        assert_ne!(romans[1], "not-a-numeral");
    }

    #[test]
    fn a_producers_edit_replaces_the_models_chord() {
        // ⛔⛔ **FMM-M06's whole point.** The producer changes a cell and the
        // harmony changes with it — which is what makes the melody, the counter
        // and the bass re-conform, because all three are written against
        // `Chords::at`.
        let model = edited_model();
        let plain = generate(&model, &SessionContext::default(), 7);
        let first = plain.events.first().expect("a progression");
        assert_eq!(first.roman, "i");

        let ctx = SessionContext {
            chord_edits: vec![(first.start_tick, "iv".into())],
            ..SessionContext::default()
        };
        let edited = generate(&model, &ctx, 7);
        assert_eq!(edited.events[0].roman, "iv");
        // ⚠ **The tones moved too**, which is the half that matters: a numeral
        // the lane prints and notes that ignore it would be the readout-that-lies
        // failure with a chord symbol on it.
        assert_ne!(edited.events[0].tones, plain.events[0].tones);
    }

    #[test]
    fn an_edit_leaves_every_other_chord_alone() {
        // ⛔ A producer changing bar 1 has not asked for a new progression.
        let model = edited_model();
        let plain = generate(&model, &SessionContext::default(), 7);
        let ctx = SessionContext {
            chord_edits: vec![(plain.events[0].start_tick, "iv".into())],
            ..SessionContext::default()
        };
        let edited = generate(&model, &ctx, 7);
        let after_plain: Vec<&str> = plain.events[1..].iter().map(|e| e.roman.as_str()).collect();
        let after_edited: Vec<&str> = edited.events[1..]
            .iter()
            .map(|e| e.roman.as_str())
            .collect();
        assert_eq!(after_plain, after_edited);
    }

    #[test]
    fn an_edit_naming_a_tick_no_chord_starts_on_changes_nothing() {
        // ⚠ A plan regenerated at different bars can move its boundaries; an
        // edit left pointing between two chords must be ignored rather than
        // snapped to whichever is nearer, which would move a producer's choice
        // onto a chord they did not pick.
        let model = edited_model();
        let plain = generate(&model, &SessionContext::default(), 7);
        let ctx = SessionContext {
            chord_edits: vec![(1, "iv".into())],
            ..SessionContext::default()
        };
        let edited = generate(&model, &ctx, 7);
        let before: Vec<&str> = plain.events.iter().map(|e| e.roman.as_str()).collect();
        let after: Vec<&str> = edited.events.iter().map(|e| e.roman.as_str()).collect();
        assert_eq!(before, after);
    }

    #[test]
    fn an_extended_edit_is_played_rather_than_dropped() {
        // ⛔ The picker sends `V7`; `Numeral::parse` refuses a suffix, so the
        // filter dropped every extended edit and the model's chord played.
        let model = edited_model();
        let plain = generate(&model, &SessionContext::default(), 7);
        let at = plain.events[0].start_tick;
        let ctx = SessionContext {
            chord_edits: vec![(at, "V7".into())],
            ..SessionContext::default()
        };
        let edited = generate(&model, &ctx, 7);
        assert_eq!(edited.events[0].roman, "V7");
        let root = edited.events[0].root;
        let mut classes: Vec<u8> = edited.events[0]
            .tones
            .iter()
            .map(|t| (t + 12 - root) % 12)
            .collect();
        classes.sort_unstable();
        assert_eq!(classes, vec![0, 4, 7, 10], "a dominant seventh");
        // And nothing after it moved.
        assert_eq!(edited.events[1..], plain.events[1..]);
    }

    #[test]
    fn a_chord_below_the_key_root_names_its_real_pitch_class() {
        // ⛔ `bI` in C sits at -1: `-1 % 12` cast to `u8` was 255.
        let model = edited_model();
        let plain = generate(&model, &SessionContext::default(), 7);
        let ctx = SessionContext {
            chord_edits: vec![(plain.events[0].start_tick, "bI".into())],
            ..SessionContext::default()
        };
        let edited = generate(&model, &ctx, 7);
        assert_eq!(edited.events[0].root, 11);
        assert!(edited.events[0].tones.iter().all(|t| *t < 12));
    }

    #[test]
    fn an_unparseable_numeral_falls_back_to_the_model_rather_than_a_gap() {
        // ⛔ The progression covers the pattern with no gaps — `layout`'s own
        // gate — so a dropped chord would be a bar with no harmony under it.
        // The picker only offers numerals `Numeral::parse` accepts, so an
        // arrival here is a payload rather than a producer.
        let model = edited_model();
        let plain = generate(&model, &SessionContext::default(), 7);
        let ctx = SessionContext {
            chord_edits: vec![(plain.events[0].start_tick, "not-a-numeral".into())],
            ..SessionContext::default()
        };
        let edited = generate(&model, &ctx, 7);
        assert_eq!(edited.events.len(), plain.events.len());
        assert_eq!(edited.events[0].roman, plain.events[0].roman);
    }

    #[test]
    fn the_same_edits_give_the_same_progression_twice() {
        // ⚠ An edit is a producer's decision rather than a seed, and it must not
        // make generation any less reproducible than it was.
        let model = edited_model();
        let ctx = SessionContext {
            chord_edits: vec![(0, "iv".into())],
            ..SessionContext::default()
        };
        let once = generate(&model, &ctx, 7);
        let twice = generate(&model, &ctx, 7);
        assert_eq!(once.events, twice.events);
        assert_eq!(once.track.notes, twice.track.notes);
    }

    #[test]
    fn a_model_with_no_chords_block_writes_nothing() {
        // A genre that does not author harmony has none. Inventing a
        // progression would put a key under a beat that never claimed one.
        let mut model = StyleModel {
            id: "x".into(),
            model_type: crate::dataset::ModelType::Genre,
            name: "X".into(),
            aliases: Vec::new(),
            tier: None,
            extends: Vec::new(),
            era: None,
            genres: Vec::new(),
            related_genres: Vec::new(),
            confidence: None,
            sources: Vec::new(),
            session: None,
            notes: None,
            blocks: Default::default(),
        };
        let chords = generate(&model, &SessionContext::default(), 1);
        assert!(chords.track.notes.is_empty());
        assert!(chords.events.is_empty());

        // ...and an empty family is the same answer, not a panic.
        model
            .blocks
            .insert("chords".into(), json!({ "progressionFamilies": [] }));
        assert!(generate(&model, &SessionContext::default(), 1)
            .events
            .is_empty());
    }

    /// A model whose one progression is `roman`, a chord a bar.
    fn a_family(roman: &[&str]) -> StyleModel {
        let mut model = StyleModel {
            id: "x".into(),
            model_type: crate::dataset::ModelType::Genre,
            name: "X".into(),
            aliases: Vec::new(),
            tier: None,
            extends: Vec::new(),
            era: None,
            genres: Vec::new(),
            related_genres: Vec::new(),
            confidence: None,
            sources: Vec::new(),
            session: None,
            notes: None,
            blocks: Default::default(),
        };
        model.blocks.insert(
            "chords".into(),
            json!({
                "progressionFamilies": [{ "roman": roman, "weight": 1 }],
                "harmonicRhythm": "1_per_bar"
            }),
        );
        model
    }

    /// Four bars of `roman` in a key: each chord's root, what it is called, and
    /// whether every one of its tones is in the key.
    fn played(roman: &[&str], ctx: &SessionContext) -> (Vec<u8>, Vec<String>, bool) {
        let chords = generate(&a_family(roman), ctx, 3);
        let degrees = theory::harmonic_degrees(ctx.scale);
        let in_key = chords.events.iter().all(|event| {
            event.tones.iter().all(|tone| {
                let relative = (i32::from(*tone) - i32::from(ctx.key_root)).rem_euclid(12);
                degrees.iter().any(|d| i32::from(*d) == relative)
            })
        });
        (
            chords.events.iter().map(|e| e.root).collect(),
            chords.events.iter().map(|e| e.roman.clone()).collect(),
            in_key,
        )
    }

    fn key(key_root: u8, scale: Scale) -> SessionContext {
        SessionContext {
            key_root,
            scale,
            bars: 4,
            ..SessionContext::default()
        }
    }

    /// ⛔⛔ **A PROGRESSION WRITTEN FOR A MINOR KEY, IN A MAJOR ONE, IS ITS
    /// RELATIVE — NOT FOUR BORROWED CHORDS IN A ROW** (found in the release
    /// window, 2026-11-11: a session in B major showing `Bm · A♭sus2 · E♭ · B♭`
    /// for `i VI III VII`).
    ///
    /// A numeral's degree is counted in the session's scale and its case
    /// corrects the third: one borrowed note, where a model asks for one. But a
    /// family is sampled with no regard to the scale the session landed in, and
    /// half the roster's styles can land in a scale of the other kind than their
    /// progressions were written for. There **every** case contradicts the
    /// scale: `i VI III VII` in C major came out C minor, A major, E major,
    /// B major — no chord in the key, the tonic chord included.
    ///
    /// A minor and C major hold the same seven notes, and the same four chords:
    /// A minor, F, C, G. That is what the progression is, in either name.
    #[test]
    fn a_minor_progression_in_a_major_key_is_played_from_its_relative() {
        let family = ["i", "VI", "III", "VII"];

        // In its own kind of key, as written: A minor, F, C, G.
        let (roots, names, in_key) = played(&family, &key(9, Scale::NaturalMinor));
        assert_eq!(roots, [9, 5, 0, 7]);
        assert_eq!(names, ["i", "VI", "III", "VII"]);
        assert!(in_key);

        // In C major: the same four chords, named in C, every tone in the key.
        let (roots, names, in_key) = played(&family, &key(0, Scale::Major));
        assert_eq!(roots, [9, 5, 0, 7], "the roots, in C major");
        assert_eq!(names, ["vi", "IV", "I", "V"]);
        assert!(in_key, "a chord left C major");
    }

    #[test]
    fn a_major_progression_in_a_minor_key_is_played_from_its_relative() {
        let family = ["I", "V", "vi", "IV"];

        // In its own kind of key, as written: C, G, A minor, F.
        let (roots, names, in_key) = played(&family, &key(0, Scale::Major));
        assert_eq!(roots, [0, 7, 9, 5]);
        assert_eq!(names, ["I", "V", "vi", "IV"]);
        assert!(in_key);

        // In A minor: the same four chords, named in A minor.
        let (roots, names, in_key) = played(&family, &key(9, Scale::NaturalMinor));
        assert_eq!(roots, [0, 7, 9, 5], "the roots, in A minor");
        assert_eq!(names, ["III", "VII", "i", "VI"]);
        assert!(in_key, "a chord left A minor");
    }

    #[test]
    fn a_minor_keys_raised_dominant_does_not_make_its_progression_major() {
        // `i iv V`: two numerals say minor and the dominant is raised, as a
        // minor key raises it. In A minor it is left as written (and its V
        // borrows the one note it is allowed to).
        let (roots, names, _) = played(&["i", "iv", "V"], &key(9, Scale::NaturalMinor));
        assert_eq!(roots, [9, 2, 4, 9]);
        assert_eq!(names, ["i", "iv", "V", "i"]);

        // In C major it is still that progression: A minor, D minor, E.
        let (roots, names, _) = played(&["i", "iv", "V"], &key(0, Scale::Major));
        assert_eq!(roots, [9, 2, 4, 9]);
        assert_eq!(names, ["vi", "ii", "III", "vi"]);
    }

    /// A chord's pitch classes from its root up, for a family of one numeral.
    fn chord(roman: &str, ctx: &SessionContext) -> Vec<u8> {
        let event = &generate(&a_family(&[roman]), ctx, 3).events[0];
        let mut tones: Vec<u8> = event
            .tones
            .iter()
            .map(|tone| (tone + 12 - event.root) % 12)
            .collect();
        tones.sort_unstable();
        tones.dedup();
        std::iter::once(event.root).chain(tones).collect()
    }

    /// ⛔ **A mode of the family's own kind moves a degree, and the numeral does
    /// not move with it.** `VII` in a minor progression is the major chord a
    /// whole step under the tonic. Counted in harmonic minor it landed on the
    /// raised seventh — G♯ "major" in A minor — and in Dorian a `VI` landed on
    /// the natural sixth. The chord is the plain key's, borrowed, and the lane
    /// names it as the session reads that root.
    #[test]
    fn a_mode_of_the_same_kind_keeps_the_chord_the_numeral_names() {
        // A harmonic minor: `VII` is G major, never G♯.
        let harmonic = key(9, Scale::HarmonicMinor);
        assert_eq!(chord("VII", &harmonic), [7, 0, 4, 7], "G–B–D");
        let (_, names, _) = played(&["i", "VII"], &harmonic);
        assert_eq!(names, ["i", "bVII", "i", "bVII"]);

        // D Dorian: `VI` is B♭ major, never a chord on B.
        let dorian = key(2, Scale::Dorian);
        assert_eq!(chord("VI", &dorian), [10, 0, 4, 7], "B♭–D–F");
        let (_, names, _) = played(&["i", "VI"], &dorian);
        assert_eq!(names, ["i", "bVI", "i", "bVI"]);

        // ...and what the mode shares with the plain key is stacked through the
        // mode, as it always was: D Dorian's own tonic and its `III`.
        assert_eq!(chord("i", &dorian), [2, 0, 3, 7]);
        assert_eq!(chord("III", &dorian), [5, 0, 4, 7]);
        let (_, names, in_key) = played(&["i", "III", "VII"], &dorian);
        assert_eq!(names, ["i", "III", "VII", "i"]);
        assert!(in_key);
    }

    /// ⛔ **A flat numeral is a plain triad on its root, in every scale.** A
    /// `bII` in A minor came out B♭–D–E: the diminished second's shape, slid a
    /// semitone, its tritone still inside. And in Phrygian, whose second is
    /// already flat, it came out a semitone lower again, on the tonic.
    #[test]
    fn a_flat_two_is_the_major_chord_a_semitone_over_the_tonic() {
        // A natural minor: B♭–D–F.
        assert_eq!(chord("bII", &key(9, Scale::NaturalMinor)), [10, 0, 4, 7]);
        // A Phrygian: the same chord, which that scale calls its own `II`.
        let phrygian = key(9, Scale::Phrygian);
        assert_eq!(chord("bII", &phrygian), [10, 0, 4, 7]);
        let (_, names, in_key) = played(&["i", "bII"], &phrygian);
        assert_eq!(names, ["i", "II", "i", "II"]);
        assert!(in_key, "Phrygian holds its own flat second's chord");
        // A major: `bVII` is G major, not G with a flat fifth.
        assert_eq!(chord("bVII", &key(9, Scale::Major)), [7, 0, 4, 7]);
    }

    /// The relative of a scale that is no mode of the major scale is the nearest
    /// one: Phrygian dominant is the fifth of a harmonic minor, so a minor
    /// progression is at home on its fourth.
    #[test]
    fn a_scale_that_is_no_mode_of_the_major_scale_takes_its_nearest_relative() {
        // C Phrygian dominant, a minor progression: at home in F minor.
        let (roots, names, _) = played(&["i", "iv", "V"], &key(0, Scale::PhrygianDominant));
        assert_eq!(roots, [5, 10, 0, 5], "F minor, B♭ minor, C");
        assert_eq!(names, ["iv", "vii", "I", "iv"]);
    }

    /// ⛔ **A progression's kind is read before it is cut short.** `V i` is a
    /// minor key's cadence; kept to one chord by `maxChords`, `V` alone looks
    /// like a major key's dominant, and in a minor session it would be moved to
    /// the relative's — a major chord on the seventh, where the style wrote its
    /// dominant.
    #[test]
    fn a_progression_cut_to_one_chord_keeps_the_kind_it_was_written_in() {
        let mut model = a_family(&["V", "i", "iv", "i"]);
        if let Some(chords) = model.blocks.get_mut("chords") {
            chords["maxChords"] = json!(1);
        }
        // A natural minor: the dominant, E, on every bar.
        let chords = generate(&model, &key(9, Scale::NaturalMinor), 3);
        let roots: Vec<u8> = chords.events.iter().map(|e| e.root).collect();
        assert_eq!(roots, [4, 4, 4, 4]);
        assert!(chords.events.iter().all(|e| e.roman == "V"));
    }

    #[test]
    fn a_progression_that_fits_either_kind_of_key_is_left_as_written() {
        // `ii` is lowercase in a major key and in a minor one: nothing to tell
        // by, so nothing is moved.
        for scale in [Scale::Major, Scale::NaturalMinor] {
            let (_, names, _) = played(&["ii"], &key(0, scale));
            assert_eq!(names, ["ii", "ii", "ii", "ii"], "{scale:?}");
        }
    }

    #[test]
    fn a_producers_own_chord_and_a_songs_chord_track_are_never_moved() {
        // ⛔ An edit is a numeral the producer chose in the session's key, and a
        // chord track is the song's: both already mean what they say there.
        let family = ["i", "VI", "III", "VII"];
        let edited = SessionContext {
            chord_edits: vec![(0, "IV".into())],
            ..key(0, Scale::Major)
        };
        let (roots, names, _) = played(&family, &edited);
        assert_eq!(roots[0], 5, "the producer's IV in C major is F");
        assert_eq!(names[0], "IV");
        // ...and the family's own chords around it are still its relative's.
        assert_eq!(&roots[1..], [5, 0, 7]);

        let tracked = SessionContext {
            chord_track: Some(vec!["I".into(), "IV".into(), "V".into(), "I".into()]),
            ..key(0, Scale::Major)
        };
        let (roots, names, _) = played(&family, &tracked);
        assert_eq!(roots, [0, 5, 7, 0]);
        assert_eq!(names, ["I", "IV", "V", "I"]);
    }

    #[test]
    fn the_chord_at_a_tick_is_the_one_sounding_there() {
        let chords = Chords {
            track: LaneTrack {
                lane: Lane::Chords,
                notes: Vec::new(),
            },
            events: vec![
                ChordEvent {
                    roman: "i".into(),
                    root: 0,
                    tones: vec![0, 3, 7],
                    start_tick: 0,
                    len_ticks: 100,
                },
                ChordEvent {
                    roman: "VI".into(),
                    root: 8,
                    tones: vec![8, 0, 3],
                    start_tick: 100,
                    len_ticks: 100,
                },
            ],
        };

        assert_eq!(chords.at(0).unwrap().roman, "i");
        assert_eq!(chords.at(99).unwrap().roman, "i");
        // The boundary belongs to the chord that starts on it, not the one
        // that ended there.
        assert_eq!(chords.at(100).unwrap().roman, "VI");
        assert!(chords.at(200).is_none());
        assert!(
            chords.at(0).unwrap().has_tone(60),
            "C is in C minor's tonic"
        );
        assert!(!chords.at(0).unwrap().has_tone(61));
    }
}
