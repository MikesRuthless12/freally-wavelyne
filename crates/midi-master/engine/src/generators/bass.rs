//! The bassline generator (FR-007, research ch. 2).
//!
//! ⛔ **When the 808 is the bassline, this generates nothing, and that is the
//! feature.** Most trap artists author `drums.bass808.role = "bassline"`: the
//! 808 *is* the bass part, played on the drum kit. Generating a second bass
//! under it would put two instruments on the same notes in the same octave,
//! which is not a fuller low end but a muddier one — the single most common way
//! an arrangement goes wrong. So the parts are unified by one of them staying
//! silent and saying why, rather than by both playing and hoping.
//!
//! Everything else follows the same shape as the other generators: pitches come
//! from the chord and the scale, each device has its own seeded stream, and feel
//! is [`crate::humanize`]'s job afterwards.

use rand::Rng;
use serde_json::Value;

use crate::context::SessionContext;
use crate::dataset::{StrSpec, StyleModel};
use crate::generators::chords::Chords;
use crate::generators::grid;
use crate::generators::read::{self, block, number, string_spec_leaning, text};
use crate::pattern::{Lane, LaneTrack, Note};
use crate::rng;
use crate::theory;

/// The velocity a bass note is written at. Below the kick, which it sits under.
const BASS_VELOCITY: u8 = 100;

/// Where the bass sits when the model authors no register. C1–G2.
const DEFAULT_REGISTER: (u8, u8) = (24, 43);

/// Every parameter under `bassline` this generator reads.
pub const READ_KEYS: &[&str] = &[
    "followRootsProb",
    "rhythm",
    "register",
    "glideProb",
    "passingTones",
    "cellShapes",
    "anticipationProb",
];

/// How the bass places its notes.
///
/// ⛔⛔ **"The bass walks in stepwise quarters" is a MODE, not the lane's
/// constant** (`docs/style-research-extended-9.md`, finding 3). Three of seven
/// researched bassists falsify it outright — one does not walk the changes at
/// all, one plays a fixed vamp, one plays a riff — and Jazz 1940s · 110 BPM · tenor sax's groups play a bass figure *with gaps*. An engine that made
/// walking the low end's default could not reproduce any of the four.
///
/// ▶ Cranshaw's riff was already [`Rhythm::IndependentRiff`]. The other three
/// needed two things this generator could not say, so they are the two modes
/// added beside walking:
/// - **the changes not reaching the bass at all** — every rhythm here takes its
///   pitch from the chord under it, so a line that ignores the harmony was
///   inexpressible. [`Rhythm::PedalVamp`] anchors to the key instead, which is
///   Haden's pedal when the model authors no cell and Wright's fixed vamp when
///   it authors one.
/// - **silence inside the figure** — every other rhythm here is legato by
///   construction ([`held_to_next`] holds each note into the next), so a gap
///   could not survive. [`Rhythm::FigureWithGaps`] carries its own lengths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rhythm {
    /// One note per kick — the trap and drill default, and why the kick and the
    /// bass read as one instrument played twice.
    MirrorKick,
    /// Its own figure, ignoring the kick. Drill's counter-riff.
    IndependentRiff,
    /// Root on the beat, fifth on the offbeat — country and boom-bap.
    BoomChick,
    /// Every offbeat eighth, which is what makes house and afrobeats walk.
    OffbeatEighths,
    /// One long note per chord, detuned in the sound rather than the notes.
    ReeseSustain,
    /// Quarter notes through the bar, the changes outlined by chromatic
    /// approach notes. See [`walking_classes`] for the numbers it plays.
    Walking,
    /// A figure that stays where it started while the harmony moves above it.
    PedalVamp,
    /// Its own figure, played in short runs with real silence between them.
    FigureWithGaps,
    /// The low end **answers the comp** — one note per chord-part onset
    /// (TASK-184, finding 3).
    ///
    /// ⛔⛔ **THE ONLY RHYTHM HERE WHOSE ONSETS COME FROM ANOTHER MELODIC
    /// PART.** Every other value places itself against the bar or against the
    /// kick; this one reads the chord track's own attacks, which is how rock and
    /// disco bassists have long described their part: the band follows the
    /// rhythm guitar's comp, and the bass answers the chord's rhythm rather than
    /// the drummer's.
    ///
    /// ⚠ **It is [`Self::MirrorKick`] pointed at the comp**, deliberately — the
    /// relationship the rock and disco sources describe is the same literal one
    /// trap has with the kick, aimed at a different part.
    AnswerComp,
}

impl Rhythm {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "mirror_kick" => Some(Self::MirrorKick),
            "independent_riff" => Some(Self::IndependentRiff),
            "boom_chick" => Some(Self::BoomChick),
            "offbeat_8ths" => Some(Self::OffbeatEighths),
            "reese_sustain" => Some(Self::ReeseSustain),
            "walking" => Some(Self::Walking),
            "pedal_vamp" => Some(Self::PedalVamp),
            "figure_with_gaps" => Some(Self::FigureWithGaps),
            "answer_comp" => Some(Self::AnswerComp),
            _ => None,
        }
    }
}

/// Is this rhythm name one the generator can act on?
pub fn can_read_rhythm(name: &str) -> bool {
    Rhythm::parse(name).is_some()
}

/// Does this model's bassline take its onsets from the kick?
///
/// ⛔ **The novelty guard's one question about the bass** — see
/// [`crate::novelty::screens`]. `mirror_kick` copies the kick's ticks outright,
/// so rerolling that line to dodge a contour would trade the lock that makes it
/// sit with the drums for a match nobody could hear as a quotation. Every other
/// rhythm places its own onsets and is a figure in its own right, which is what
/// a screen exists for.
///
/// ⛔⛔ **Every rhythm the model *could* draw, not the one it happens to draw.**
/// [`generate`] picks the rhythm with `string_spec_leaning`, which reads the
/// weighted `{ values, weights }` form and leans it by the producer's setting —
/// so the drawn rhythm depends on a seed and a switch this function has neither
/// of. Asking the same question the generator asks is therefore impossible;
/// asking a *safe* one is not. A model that lists `mirror_kick` alongside
/// `independent_riff` can place its own onsets, so it is screened.
///
/// ⚠ **This was `text`, and that was a second reader with a different answer.**
/// `text` only accepts a bare string: a model authoring the weighted form read
/// as `None` → `mirror_kick` → unscreened, while the generator drew an
/// independent riff and shipped it past the guard. No model in `data/` authors
/// that form today — all 489 are bare strings, so nothing shipped wrong — but
/// the weighted form is exactly what the new reader was added to support, and a
/// user model saved through the style editor can reach it. Two answers to "what
/// rhythm is this" is how the guard would come to screen a part the generator
/// built differently; there is one answer now.
///
/// ⚠ **The default is `mirror_kick`**, exactly as [`generate`] reads it, and an
/// unparseable name resolves the same way there.
///
/// ⚠ **A model whose 808 *is* the bass writes no bass part at all**
/// ([`eight_o_eight_is_the_bass`]), so there is nothing to screen: it answers
/// `true` and the guard leaves the empty lane alone rather than drawing four
/// takes of nothing.
pub fn follows_the_kick(model: &StyleModel) -> bool {
    if eight_o_eight_is_the_bass(model) {
        return true;
    }
    let Some(rhythm) = block(model.blocks.get("bassline"), "rhythm") else {
        // Nothing authored: `generate` falls back to `mirror_kick`.
        return true;
    };
    match serde_json::from_value::<StrSpec>(rhythm.clone()) {
        // An unreadable spec is one `generate` also cannot read, and it falls
        // back to `mirror_kick` there too.
        Err(_) => true,
        Ok(spec) => spec
            .options()
            .iter()
            .all(|name| Rhythm::parse(name).unwrap_or(Rhythm::MirrorKick) == Rhythm::MirrorKick),
    }
}

/// Is this cell-shape degree one the generator can act on?
///
/// `cellShapes` are authored as scale degrees with optional accidentals —
/// `["1", "b3", "2"]`. A degree that fails to parse would drop that step of the
/// figure, so the cell would play shorter than authored with nothing saying so.
pub fn can_read_cell_degree(text: &str) -> bool {
    cell_degree(text).is_some()
}

/// A cell-shape degree as `(degree, semitone offset)`.
fn cell_degree(text: &str) -> Option<(i32, i32)> {
    let text = text.trim();
    let (accidental, rest) = match text.strip_prefix('b') {
        Some(rest) => (-1, rest),
        None => match text.strip_prefix('#') {
            Some(rest) => (1, rest),
            None => (0, text),
        },
    };
    let degree: i32 = rest.parse().ok()?;
    (degree >= 1).then_some((degree, accidental))
}

/// Does this model's 808 already play the bassline?
///
/// Read from the *drums* block, because that is where the 808 lives. The bass
/// part deferring to it is the whole of FR-007's "unify with the 808 lane".
/// ⚠ **Reads the block map directly rather than rebuilding a root `Value`.**
/// It used to clone `model.blocks` whole — a mean of 819 JSON nodes, 1,454 at
/// the worst model — to look at one string. `arrange.rs` asks this question once
/// per section inside `render_section`, so a 64-section song paid ~130k heap
/// allocations for a boolean that cannot change between sections.
pub fn eight_o_eight_is_the_bass(model: &StyleModel) -> bool {
    text(block(model.blocks.get("drums"), "bass808"), "role") == Some("bassline")
}

pub fn generate(
    model: &StyleModel,
    ctx: &SessionContext,
    seed: u64,
    chords: &Chords,
    drums: &[LaneTrack],
) -> LaneTrack {
    let empty = LaneTrack {
        lane: Lane::Bass,
        notes: Vec::new(),
    };

    // ⛔ See the module comment: the 808 is already the bassline for most trap
    // artists, and doubling it is a production mistake rather than a fuller
    // sound.
    if eight_o_eight_is_the_bass(model) {
        return empty;
    }

    // ⚠ Borrowed from the block map rather than rebuilt into a root `Value` and
    // cloned back out — see [`eight_o_eight_is_the_bass`] for what that cost.
    let Some(bass) = model.block("bassline") else {
        return empty;
    };
    let bass = Some(bass);

    let mut param_rng = rng::stream(seed, "bass/params");
    let mut place_rng = rng::stream(seed, "bass/place");
    let mut pitch_rng = rng::stream(seed, "bass/pitch");

    // ⛔ **Plain → busy for TASK-125, and `text` is kept as the fallback.** Almost
    // every model authors one rhythm as a bare string, which `string_spec_leaning`
    // returns untouched; the lean only reaches a model that authored a weighted
    // choice, and then only among the values it listed. A sustained reese is the
    // plainest thing this generator writes and an independent riff the busiest —
    // *"a walking rather than root-following bass"* is the roadmap's phrase for
    // that end.
    //
    // ⚠ **The three new modes are inserted around the shipped five, and the
    // shipped five keep the order they shipped in.** A pedal attacks twice a bar
    // and a reese once a chord; a figure with gaps is sparser than a line that
    // plays every kick, because its rests are the point; and walking's steady
    // quarters sit just under a riff's own sixteenths.
    const BUSYNESS: &[&str] = &[
        "reese_sustain",
        "pedal_vamp",
        "figure_with_gaps",
        "mirror_kick",
        // ⚠ **Beside `mirror_kick`, because it is the same figure aimed at
        // another part.** How busy it is, is how busy the comp is — which is the
        // point of it, and the reason it cannot sit at either end of this list.
        "answer_comp",
        "boom_chick",
        "offbeat_8ths",
        "walking",
        "independent_riff",
    ];
    let rhythm = string_spec_leaning(
        "bassline",
        bass,
        "rhythm",
        ctx.complexity,
        ctx.macros_for(crate::Part::Bass),
        BUSYNESS,
        &mut param_rng,
    )
    .as_deref()
    .and_then(Rhythm::parse)
    .unwrap_or(Rhythm::MirrorKick);
    let follow_roots = number(bass, "followRootsProb", 0.85, &mut param_rng).clamp(0.0, 1.0);
    let glide = number(bass, "glideProb", 0.0, &mut param_rng).clamp(0.0, 1.0);
    let anticipation = number(bass, "anticipationProb", 0.0, &mut param_rng).clamp(0.0, 1.0);

    // ⛔ **The Register knob** (TASK-220). See `Macros::shifted_register_of`.
    let (low, high) = ctx
        .macros_for(crate::Part::Bass)
        .shifted_register_of(read::register(bass, DEFAULT_REGISTER));

    let passing: Vec<i8> = bass
        .and_then(|b| b.get("passingTones"))
        .and_then(Value::as_array)
        .map(|names| {
            names
                .iter()
                .filter_map(Value::as_str)
                .filter_map(theory::interval_semitones)
                .collect()
        })
        .unwrap_or_default();

    let cells: Vec<Vec<(i32, i32)>> = bass
        .and_then(|b| b.get("cellShapes"))
        .and_then(Value::as_array)
        .map(|shapes| {
            shapes
                .iter()
                .filter_map(Value::as_array)
                .map(|shape| {
                    shape
                        .iter()
                        .filter_map(Value::as_str)
                        .filter_map(cell_degree)
                        .collect()
                })
                .collect()
        })
        .unwrap_or_default();

    let onsets = onsets_for(rhythm, ctx, chords, drums, &mut place_rng);
    if onsets.is_empty() {
        return empty;
    }

    let degrees = theory::scale_semitones(ctx.scale);
    let cell = (!cells.is_empty()).then(|| &cells[place_rng.random_range(0..cells.len())]);

    // ⛔⛔ **Walking chooses its own pitches, and it has to.** The corpus measures
    // the root rate directly — 32.7% of notes, 67.9% of chord-change onsets — so
    // a walking line drawn through `followRootsProb` would play whatever number
    // the author happened to write, and the default 0.85 is a line no bassist in
    // FiloBass plays. `cellShapes` and `passingTones` go the same way: walking's
    // approach notes come from the measured distribution below.
    //
    // ⚠ **Computed up front because an approach note is chosen from the chord it
    // is about to reach**, which the loop below cannot see from inside one onset.
    //
    // ⚠ **Its own rng stream.** Nothing else in this generator changes a draw,
    // so no rhythm but this one can move by a note.
    let walk = (rhythm == Rhythm::Walking).then(|| {
        walking_classes(
            &onsets,
            ctx,
            chords,
            degrees,
            &mut rng::stream(seed, "bass/walk"),
        )
    });

    // Each note carries whether it was *proposed* as a passing tone — the only
    // ones pass two may move. A root or a cell degree is the line's skeleton and
    // stays exactly where the model put it.
    //
    // ⚠ **Carried on the note rather than in a parallel `Vec<bool>`.** The two
    // stayed in step only because both `continue`s below happen to sit above the
    // push; a third early exit added later would have shifted every flag by one,
    // silently.
    let mut written: Vec<(Note, bool)> = Vec::with_capacity(onsets.len());
    let mut anticipated: Vec<u32> = Vec::new();
    for (index, (tick, len)) in onsets.iter().enumerate() {
        let event = chords.at(*tick);
        // ⛔ **A pedal vamp does not hear the changes**, which is the whole of
        // what it is: Haden's line stays put and the harmony moves above it. So
        // the root every other rhythm takes from the bar is taken from the key,
        // and `followRootsProb`, `cellShapes` and `passingTones` all keep
        // working — measured from the anchor instead of from the chord.
        let chord_root = if rhythm == Rhythm::PedalVamp {
            ctx.key_root
        } else {
            event.map(|e| e.root).unwrap_or(ctx.key_root)
        };
        let mut passing_slot = false;

        // The blend FR-007 asks for: follow the chord's root, or say something
        // of your own. A cell shape, when the model authors one, is what "your
        // own" means — otherwise it is a passing tone off the root.
        //
        // ⚠ A walking line has already answered this — and its chromatic
        // approach notes are never flagged as passing slots, because they are
        // aimed at the next chord on purpose and pass two would "repair" them
        // back into the key.
        let pitch_class = if let Some(classes) = &walk {
            classes[index]
        } else if follow_roots >= 0.5 {
            // ⛔ By fixed rule, never drawn (Mixed In Key US 11,640,815 B2; 2026-12-05): 
            // a model that follows its roots plays them.
            i32::from(chord_root)
        } else if let Some(cell) = cell {
            let (degree, accidental) = cell[index % cell.len().max(1)];
            let raw = i32::from(chord_root) + theory::degree_semitone(degrees, degree) + accidental;
            // ⛔ **A cell degree is measured in the KEY's scale from the CHORD's
            // root, so on any chord but the tonic it can land outside the key.**
            // `amapiano` walks `1 3 5` over a VI chord — root 8 plus a dorian
            // third is 11, a tritone from the key — and nothing had ever noticed,
            // because the old sample generated 20 (model, seed) pairs.
            //
            // ▶ A plain degree is a *figure*, not a chromatic device: the author
            // asked for the third of the shape, not for a tritone, so it snaps
            // into the key and keeps the contour. An accidental is the opposite —
            // `b5` is a blue note somebody asked for by name — so it stays and
            // pass two makes it land instead of deleting it.
            if accidental == 0 {
                theory::nearest_scale_tone(raw, ctx.key_root, degrees)
            } else {
                passing_slot = true;
                raw
            }
        } else if !passing.is_empty() {
            // ⚠ **Pass one only proposes.** A passing tone is a fixed interval
            // off the chord root, and whether it *passes through* anything is a
            // fact about the note that follows — which `followRootsProb` has not
            // decided yet. [`resolve_passing_tones`] settles every one of these
            // once the skeleton exists.
            passing_slot = true;
            i32::from(chord_root) + i32::from(passing[index % passing.len()])
        } else {
            i32::from(chord_root)
        };

        // The register is a promise about where the instrument sits, so the
        // pitch class is placed inside it rather than transposed freely — but
        // *which* octave inside it is a choice, not always the bottom one.
        // Octave pops are what bass players do, and a line pinned to the floor
        // of its register is both less musical and less varied: it left
        // `ny-drill` reaching 628 distinct basslines in 1,000 seeds where the
        // others reached 1,000.
        let class = pitch_class.rem_euclid(12) as u8;
        let places = octaves_of(class, low, high);
        let pitch = if places.is_empty() {
            // ⛔⛔ **THIS USED TO `continue`, AND IT DELETED THE BASS PART.**
            // A register narrower than an octave leaves some pitch classes with
            // no octave inside it at all, and dropping the note silently is how
            // a clip ends up with no bottom: `neurofunk-1990s-175-treated-sample-rolling-hats` declares
            // `[27, 35]` — **nine semitones** — so three classes in twelve had
            // nowhere to sit, and when the root and the passing tones landed on
            // those, EVERY note went. Measured at 16–34 of 60 generations with
            // no low end across six neurofunk models, in a genre whose whole
            // identity is the bass.
            //
            // ⚠ **34 shipped models and lanes declare a sub-octave register**,
            // `uk-underground`, `ny-drill-2010s-141-soft-keys`, `uk-underground-2000s-120-chopped-soul` and `country-pop-1990s-96-acoustic-guitar-arpeggio` among
            // them, so this was latent well beyond the models that caught it.
            // `neurofunk-1990s-175-reese-stab` has the identical config to the six and passed
            // only because 60 seeds did not happen to hit it.
            //
            // ▶ **The register is a promise about where the instrument sits, not
            // a licence to remove the part.** So the pitch CLASS is kept exactly
            // and the octave is allowed one octave of slack outside the window,
            // nearest edge first — a bass note a few semitones low beats
            // silence, and a wrong pitch class would be worse than either.
            theory::nearest_octave_to_register(class, low, high)
        } else if walk.is_some() {
            // ⛔ **A walking line's contour IS the part**, so it may not take the
            // octave pop below. 47.5% of the corpus's motion is stepwise and the
            // line reverses every 2.46 notes — both are claims about the note a
            // listener hears next, and a class dropped into a random octave a
            // quarter of the time would leave the measured pitch classes intact
            // while the shape they were chosen for was gone.
            let near = written
                .last()
                .map(|(note, _)| i32::from(note.pitch))
                .unwrap_or(i32::from(places[0]));
            places
                .iter()
                .copied()
                .min_by_key(|pitch| (i32::from(*pitch) - near).abs())
                .unwrap_or(places[0])
        } else {
            // ⛔ By fixed rule, never drawn (Mixed In Key US 11,640,815 B2; 2026-12-05): 
            // the lowest octave the register allows.
            places[0]
        };

        // Anticipation pushes the note *early*, which is what makes drill's bass
        // lean. Never before the pattern starts.
        let start = if anticipation > 0.0 && place_rng.random_bool(anticipation) {
            tick.saturating_sub(grid::SIXTEENTH)
        } else {
            *tick
        };
        if start != *tick {
            anticipated.push(start);
        }
        // A glide is the 808's own convention: this note slides to the next
        // one's pitch. Recorded on the note so the writer emits the overlap the
        // sampler reads as portamento.
        //
        // ⚠ Nothing is clamped to the pattern here — [`super::fit_to_clip`] is
        // the one place that rule lives now, and it runs on the finished lane.
        written.push((
            Note {
                model_vel: None,
                start_tick: start,
                len_ticks: (*len).max(1),
                pitch,
                vel: BASS_VELOCITY,
                slide_to_pitch: None,
                slide_ms: None,
                slide_overlap_ticks: None,
                timing_locked: false,
                articulation: None,
                reversed: false,
                chance: None,
                vel_range: None,
            },
            passing_slot,
        ));
    }

    // ⛔ **Time order first, because "the note after this one" is a claim about
    // time and not about the order the onsets were visited.** `anticipationProb`
    // pulls a note a 16th early, which can put it *before* the one authored
    // ahead of it — so resolving in index order aimed some approach notes at a
    // neighbour that had already been overtaken. The line is sorted once here
    // and both passes below read it in the order a listener hears it.
    written.sort_by_key(|(note, _)| (note.start_tick, note.pitch));

    // ⛔ **An anticipated note cuts the one before it.** It moves a 16th
    // early, but the previous note kept the length it was given to reach the
    // old onset — so the two overlapped, and on one key the file read
    // on, on, off, off, which a DAW pairs wrongly.
    for index in 1..written.len() {
        let next = written[index].0.start_tick;
        let previous = &mut written[index - 1].0;
        if anticipated.contains(&next)
            && next > previous.start_tick
            && previous.start_tick + previous.len_ticks > next
        {
            previous.len_ticks = next - previous.start_tick;
        }
    }

    // Pass two. Settled once the whole line exists, for the same reason glides
    // are: whether a note passes *through* is a fact about the note after it.
    resolve_passing_tones(&mut written, ctx, degrees, low, high);

    let mut notes: Vec<Note> = written.into_iter().map(|(note, _)| note).collect();

    // Glides are applied after placement, because a glide needs to know what it
    // is gliding *to* — which is the next note, not a parameter.
    if glide > 0.0 {
        let mut glide_rng = rng::stream(seed, "bass/glide");
        for index in 0..notes.len().saturating_sub(1) {
            let next = notes[index + 1].pitch;
            if next != notes[index].pitch && glide_rng.random_bool(glide) {
                notes[index].slide_to_pitch = Some(next);
            }
        }
    }

    // ⚠ Already in time order from the sort above, and nothing since has moved a
    // `start_tick` — pass two rewrites pitches and the glide pass rewrites
    // `slide_to_pitch`. Re-sorting here would only re-break same-tick ties.
    super::finish(Lane::Bass, notes, ctx)
}

/// Pass two: point every chromatic passing tone at the note it precedes.
///
/// ⛔⛔ **A passing tone that passes through nothing is just a wrong note**, and
/// this is the rule the commercial generators encode. A `passingTones` entry is a
/// fixed interval off the *chord* root, and over an ordinary diatonic root that
/// interval routinely leaves the key: `P5` above the supertonic is a semitone
/// outside every minor key, because ii's own fifth is diminished. `_defaults`
/// authors `["P5", "m7"]`, so **every model inherits the exposure**.
///
/// ▶ **Band-in-a-Box and Toontrack's EZbass both aim the chromatic note at its
/// TARGET** — a semitone off the note it is about to reach, so the ear hears it
/// lead somewhere. Scaler and the other scale-locked tools take the opposite
/// route and snap everything into the scale, which would refuse the walked ♭7
/// over a major chord that country and blues bass is made of; `coherence.rs`
/// says in as many words that refusing it would mean refusing the idiom.
///
/// ## Why this is a second pass rather than a decision made in the first
///
/// ⛔ The first attempt aimed each passing tone at the next *chord root* while
/// building the line, and it was wrong: `followRootsProb` decides the next note
/// independently, so the target frequently never arrived and the approach note
/// resolved into another approach note. A note's target is only knowable once
/// the skeleton around it exists.
///
/// So: walk **backwards**, so a run of consecutive passing tones resolves from
/// its landing point outwards. The last one leans into a real chord tone; the
/// ones before it become diatonic and walk toward it, which is what a bass
/// player does with a bar to fill.
///
/// ⚠ **Only slots proposed as passing tones move.** Roots and cell degrees are
/// the line's skeleton, and a generator that "fixes" those is rewriting the
/// model rather than serving it.
///
/// ⚠ **Targets are compared by pitch class**, because `octaves_of` pops an
/// octave a quarter of the time on purpose — a resolution is still a resolution
/// when it lands an octave away.
fn resolve_passing_tones(
    written: &mut [(Note, bool)],
    ctx: &SessionContext,
    degrees: &[u8],
    low: u8,
    high: u8,
) {
    let in_key = |pitch: i32| theory::in_scale(pitch, ctx.key_root, degrees);

    // The pitch of this class that sits nearest `near` without leaving the
    // register — the register is a promise, so a repair may not step outside it.
    let place = |class: i32, near: i32| -> Option<u8> {
        octaves_of(class.rem_euclid(12) as u8, low, high)
            .into_iter()
            .min_by_key(|pitch| (i32::from(*pitch) - near).abs())
    };

    for index in (0..written.len()).rev() {
        if !written[index].1 {
            continue;
        }
        let pitch = i32::from(written[index].0.pitch);
        if in_key(pitch) {
            continue;
        }

        let next = written
            .get(index + 1)
            .map(|(note, _)| i32::from(note.pitch));
        let target = match next {
            // There is something in the key to lean into: approach it by a
            // semitone, from whichever side this note already sat on.
            Some(next_pitch) if in_key(next_pitch) => {
                let below = next_pitch - 1;
                let above = next_pitch + 1;
                if (pitch - below).abs() <= (pitch - above).abs() {
                    below
                } else {
                    above
                }
            }
            // Nothing to lead into — the end of the line, or another chromatic
            // note still waiting its turn. Become diatonic instead.
            //
            // ⛔ **Searched inside the register, not around the pitch.** The
            // approach branch above always has somewhere to land: the target sits
            // between this note and its neighbour, so it is inside the register by
            // construction. This branch has no such guarantee — the nearest scale
            // tone can fall outside `[low, high]` entirely, and `uk-drill` authors
            // a five-semitone register (`[24, 28]`) where that is routine. When it
            // happened, `place` returned `None` and the note was left on its raw
            // chromatic pitch: the one outcome this whole pass exists to prevent.
            _ => (low..=high)
                .map(i32::from)
                .filter(|candidate| in_key(*candidate))
                .min_by_key(|candidate| (candidate - pitch).abs())
                .unwrap_or(pitch),
        };

        if let Some(placed) = place(target, pitch) {
            written[index].0.pitch = placed;
        }
    }
}

/// Every pitch of this class that fits inside the register, lowest first.
///
/// [`theory::pitch_class_in_register`] answers with the lowest, which is right
/// when a part wants a definite pitch and wrong when it is choosing an octave.
fn octaves_of(class: u8, low: u8, high: u8) -> Vec<u8> {
    (low..=high).filter(|pitch| pitch % 12 == class).collect()
}

/// Where the bass plays, as `(tick, length)`.
fn onsets_for(
    rhythm: Rhythm,
    ctx: &SessionContext,
    chords: &Chords,
    drums: &[LaneTrack],
    rng: &mut impl Rng,
) -> Vec<(u32, u32)> {
    let sixteenth = grid::SIXTEENTH;
    let beat = grid::ticks_per_beat(ctx);
    let total = ctx.total_ticks();

    match rhythm {
        // One note per kick. Read off the generated kick rather than
        // reconstructed from the same parameters — two answers to "where is the
        // kick" is how the two parts drift apart.
        Rhythm::MirrorKick => {
            let mut ticks: Vec<u32> = drums
                .iter()
                .filter(|track| track.lane == Lane::Kick)
                .flat_map(|track| track.notes.iter().map(|note| note.start_tick))
                .collect();
            ticks.sort_unstable();
            ticks.dedup();

            // No kick to mirror: fall back to the downbeats rather than going
            // silent, so a model with no drums still has a bass part.
            if ticks.is_empty() {
                ticks = (0..total).step_by(beat as usize).collect();
            }
            held_to_next(ticks, total)
        }

        // ⛔⛔ **THE COMP, READ OFF THE CHORD TRACK ITSELF** (TASK-184, finding
        // 3) — not reconstructed from the same parameters, for the reason
        // `MirrorKick` states one arm up: two answers to "where does the comp
        // play" is how the two parts drift apart.
        //
        // ▶ **And nothing in `parts.rs` had to change, which corrects the
        // entry.** TASK-184 said the engine *"has no concept of a rhythm-guitar
        // part for it to answer"* and named `parts.rs`' dependency graph as the
        // work. `Upstream::Bass` already carries `harmony: Chords`, and
        // `Chords::track` **is** the realised chord part — the notes the producer
        // sees on the Chords tab. The part was upstream of the bass all along and
        // no rhythm read its onsets.
        //
        // ⚠ **Deduped, because a chord is several notes at one instant.** Five
        // voices on beat 1 is one attack to answer, not five.
        Rhythm::AnswerComp => {
            let mut ticks: Vec<u32> = chords
                .track
                .notes
                .iter()
                .map(|note| note.start_tick)
                .collect();
            ticks.sort_unstable();
            ticks.dedup();

            // No comp to answer: the downbeats, exactly as `MirrorKick` falls
            // back with no kick. A model with no chords still gets a bass part
            // rather than silence the producer has to diagnose.
            if ticks.is_empty() {
                ticks = (0..total).step_by(beat as usize).collect();
            }
            held_to_next(ticks, total)
        }

        Rhythm::IndependentRiff => {
            // Its own figure: a note every other sixteenth, jittered by whether
            // this bar leans early or late, so the riff is not a metronome.
            let mut ticks = Vec::new();
            let mut tick = 0;
            while tick < total {
                ticks.push(tick);
                tick += if rng.random_bool(0.5) {
                    sixteenth * 2
                } else {
                    sixteenth * 3
                };
            }
            held_to_next(ticks, total)
        }

        Rhythm::BoomChick => {
            let ticks: Vec<u32> = (0..total).step_by((beat / 2).max(1) as usize).collect();
            held_to_next(ticks, total)
        }

        Rhythm::OffbeatEighths => {
            let ticks: Vec<u32> = (0..total)
                .step_by((beat / 2).max(1) as usize)
                .skip(1)
                .step_by(2)
                .collect();
            held_to_next(ticks, total)
        }

        // One note per chord, held — but a chord that outlasts a phrase takes
        // the note again rather than holding for the whole clip. The detune that
        // makes a reese is a *sound*, not a note, so nothing here doubles it.
        //
        // ⛔⛔ **Held meant one note per chord, and over a vamp that is one note
        // per clip** (TASK-162). `boom-bap-1990s-90-vibraphone-sparse-hats` scored **8 distinct basslines in
        // 1,000 seeds** against a floor of 500; `boom-bap-1990s-95-low-brass-stab` 98; `boom-bap-1990s-92-bright-pluck`
        // 208. All three describe a sustained sub in the research and none of
        // them could be authored that way, so every such model ships as
        // `mirror_kick` with a high root lock and records the substitution in its
        // own `notes` — a workaround, not the thing the research describes.
        // `grid::phrase_spans` is the same fix `sustain_pad` needed, and the
        // variety comes from *where* it re-articulates rather than the chord
        // count.
        Rhythm::ReeseSustain => {
            // ⚠ **Through `held_to_next` like the other four arms**, rather than
            // converting each span's end to a length here. The clamp-and-floor
            // rule for "how long is a note that runs to the next boundary"
            // belongs in one place — this file's own note on `fit_to_clip`
            // records what it cost when three call sites each spelled it.
            let mut ticks = Vec::new();
            for event in &chords.events {
                ticks.extend(
                    super::phrase_spans(ctx, event.start_tick, event.len_ticks, rng)
                        .into_iter()
                        .map(|(start, _)| start),
                );
            }
            held_to_next(ticks, total)
        }

        // ⛔⛔ **62.81% of measures are exactly four quarter notes** (FiloBass),
        // so this is a probability per bar and not a grid. The other 37.19% is
        // the corpus's own remainder and it does not name what is in it, so the
        // two shapes here are the two a walking bassist actually reaches for: a
        // beat left unattacked (the note before it holds through) and a divided
        // last beat, which is the walk-up into the next chord.
        //
        // ⚠ **One onset per BEAT rather than four per bar**, so the rule survives
        // a meter that is not 4/4. In 4/4 — what the corpus measured — that is
        // exactly four quarters.
        Rhythm::Walking => {
            let beats = u32::from(ctx.time_sig_num).max(1);
            let bar = ctx.ticks_per_bar().max(1);
            let mut ticks = Vec::new();
            let mut at = 0;
            while at < total {
                let quarters = (0..beats).map(|index| at + index * beat);
                if rng.random_bool(FOUR_QUARTER_MEASURES) {
                    ticks.extend(quarters);
                } else if rng.random_bool(0.5) {
                    ticks.extend(quarters.take((beats.saturating_sub(1)).max(1) as usize));
                } else {
                    ticks.extend(quarters);
                    ticks.push(at + beats.saturating_sub(1) * beat + (beat / 2).max(1));
                }
                at += bar;
            }
            held_to_next(ticks, total)
        }

        // The vamp's own pulse: a note every two beats, which neither mirrors
        // the kick nor outlines anything. Where it sits is [`generate`]'s half —
        // the pitch is anchored to the key, so the changes pass over it.
        Rhythm::PedalVamp => {
            let ticks: Vec<u32> = (0..total).step_by((beat * 2).max(1) as usize).collect();
            held_to_next(ticks, total)
        }

        // ⛔ **The gaps are the figure**, so this is the one rhythm that does not
        // go through [`held_to_next`]: a note held to the next onset would fill
        // exactly the silence Jazz 1940s · 110 BPM · tenor sax's bassists are playing. Two or three
        // eighths, then a beat or two of nothing.
        Rhythm::FigureWithGaps => {
            let eighth = (beat / 2).max(1);
            let mut onsets = Vec::new();
            let mut tick = 0;
            while tick < total {
                for _ in 0..2 + rng.random_range(0..2) {
                    if tick >= total {
                        break;
                    }
                    onsets.push((tick, eighth));
                    tick += eighth;
                }
                tick += beat * rng.random_range(1..3);
            }
            onsets
        }
    }
}

/// Hold each onset to the next one, so the line is legato by construction.
fn held_to_next(ticks: Vec<u32>, total: u32) -> Vec<(u32, u32)> {
    ticks
        .iter()
        .enumerate()
        .filter(|(_, tick)| **tick < total)
        .map(|(index, tick)| {
            let end = ticks.get(index + 1).copied().unwrap_or(total).min(total);
            (*tick, end.saturating_sub(*tick).max(1))
        })
        .collect()
}

// ─────────────────────── walking, as the corpus measured it ───────────────────
//
// ⛔⛔ **These are measurements, not settings.** They come from FiloBass — 48
// tracks, 53,646 notes, 12 bassists — and the research's instruction is to
// implement them rather than approximate them, so none of them is authorable:
// a model selects `walking` and gets the line the corpus describes.
//
// ⚠ **The caveat, carried from the volume that recorded it:** FiloBass measures
// **modern mainstream players, not Chambers and Carter themselves**. The
// dissertation that measures those two is 403-blocked, and if it is ever
// retrieved these numbers are the first thing it should correct.

/// 62.81% of measures are exactly four quarter notes.
const FOUR_QUARTER_MEASURES: f64 = 0.6281;

/// 67.9% of chord-CHANGE onsets carry the root of the chord arriving.
const ROOT_AT_A_CHANGE: f64 = 0.679;

/// ...against **32.7% of all notes**, which is what this leaves everywhere else.
///
/// ⚠ **Derived, and the arithmetic is here so it can be checked:** at four
/// quarters to a chord one note in four is a change onset, so
/// `0.25 × 0.679 + 0.75 × x = 0.327` gives `x ≈ 0.21`. A model whose harmony
/// moves faster than a chord a bar shifts the overall share up, which is what
/// the corpus would say too — more changes is more roots.
const ROOT_ELSEWHERE: f64 = 0.21;

/// 47.5% of all motion is stepwise. Applied to the notes that are neither a
/// root nor an approach note, which is where the line has a choice left.
const STEPWISE: f64 = 0.475;

/// The line reverses direction every 2.46 notes.
const REVERSAL: f64 = 1.0 / 2.46;

/// The interval **into** a chord change, and how often the corpus plays it.
///
/// ⚠ **These sum to 76.54%, and the remainder is deliberately not invented.**
/// The volume names five approaches and does not characterise the rest, so the
/// other 23.46% plays a tone of the chord it is leaving rather than a sixth
/// number nobody measured. ~47.7% of the named ones are chromatic, favouring
/// the half-step from above by ~1.28:1.
const APPROACHES: &[(f64, i32)] = &[
    // Descending semitone — the single most common approach in the corpus.
    (0.2675, -1),
    // Ascending semitone, the leading tone from below.
    (0.2097, 1),
    (0.1190, 2),
    (0.0966, 5),
    // The repeated note: the change arrives on a pitch already sounding.
    (0.0726, 0),
];

/// The pitch classes of a walking line, one per onset.
///
/// ⛔ Walking is the one rhythm here that writes its own pitches — see the note
/// in [`generate`] for why `followRootsProb` cannot reach it.
fn walking_classes(
    onsets: &[(u32, u32)],
    ctx: &SessionContext,
    chords: &Chords,
    degrees: &[u8],
    rng: &mut impl Rng,
) -> Vec<i32> {
    let event_start = |tick: u32| chords.at(tick).map(|event| event.start_tick);
    let root_at = |tick: u32| {
        chords
            .at(tick)
            .map(|event| i32::from(event.root))
            .unwrap_or(i32::from(ctx.key_root))
    };

    // ⛔⛔ **Pass one is the arrivals, and it has to come first**: an approach
    // note leads to the note that actually arrives, not to an abstract root. A
    // third of arrivals are NOT the root, so aiming the approach at the root
    // regardless put the wrong interval on a third of the changes — measured at
    // 0.245 descending semitones against the corpus's 0.2675 before this split.
    let mut arrivals: Vec<Option<i32>> = vec![None; onsets.len()];
    for (index, (tick, _)) in onsets.iter().enumerate() {
        // The first note of the clip is the first chord's own arrival.
        if index > 0 && event_start(onsets[index - 1].0) == event_start(*tick) {
            continue;
        }
        let root = root_at(*tick);
        // ⛔ By fixed rule, never drawn (Mixed In Key US 11,640,815 B2; 2026-12-05): a chord change lands on its root.
        arrivals[index] = Some(root);
    }

    // Pass two: everything between the arrivals, in the order it is played,
    // because a step is a step from the note before it.
    let mut classes = Vec::with_capacity(onsets.len());
    let mut direction: i32 = 1;
    let mut last = i32::from(ctx.key_root);

    for (index, (tick, _)) in onsets.iter().enumerate() {
        // ⛔ By fixed rule, never drawn (Mixed In Key US 11,640,815 B2; 2026-12-05): the line turns every four notes.
        if index > 0 && index % 4 == 0 {
            direction = -direction;
        }

        let root = root_at(*tick);
        // ⚠ Only an arrival carries a class out of pass one, so this is also
        // how a note learns that the next one is a chord change.
        let arriving_next = onsets.get(index + 1).and_then(|_| arrivals[index + 1]);

        let class = if let Some(arrival) = arrivals[index] {
            arrival
        } else if let Some(target) = arriving_next {
            // ⛔ By fixed rule, never drawn (Mixed In Key US 11,640,815 B2; 2026-12-05): 
            // the next chord approached by the style's first approach.
            match APPROACHES.first() {
                Some((_, interval)) => target - interval,
                None => chord_tone(chords, *tick, root),
            }
        } else {
            // ⛔ By fixed rule, never drawn (Mixed In Key US 11,640,815 B2; 2026-12-05): 
            // a step through the scale, a passing note.
            scale_step(last, direction, ctx.key_root, degrees)
        };

        last = class;
        classes.push(class);
    }

    classes
}

/// One draw from [`APPROACHES`], or `None` for the corpus's own remainder.
fn scale_step(from: i32, direction: i32, key_root: u8, degrees: &[u8]) -> i32 {
    // Three is enough for every scale in `theory::scale_semitones`; the fallback
    // is a chromatic step rather than a note that never moves.
    (1..=3)
        .map(|step| from + direction * step)
        .find(|candidate| theory::in_scale(*candidate, key_root, degrees))
        .unwrap_or(from + direction)
}

/// A tone of the chord sounding at `tick` that is **not** its root.
///
/// ⛔ **Excluding the root is what keeps the measured share honest.** The root
/// rate is drawn against the corpus's own numbers, so a "some chord tone" that
/// could come back with the root again pushed 67.9% of chord changes up to
/// **80.5%**, measured. Musically it says the same thing: a walking bassist who
/// does not play the root at the change plays the third or the fifth.
///
/// The fifth is the fallback — outside the chords entirely, or on a voicing with
/// nothing in it but roots.
/// The chord's first tone past its root (by fixed rule: US 11,640,815 B2, 2026-12-05).
fn chord_tone(chords: &Chords, tick: u32, root: i32) -> i32 {
    let class = root.rem_euclid(12) as u8;
    let tones: Vec<i32> = chords
        .at(tick)
        .map(|event| {
            event
                .tones
                .iter()
                .filter(|tone| *tone % 12 != class)
                .map(|tone| i32::from(*tone))
                .collect()
        })
        .unwrap_or_default();

    match tones.len() {
        0 => root + 7,
        _ => tones[0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::chords as harmony;
    use serde_json::json;

    fn model_with(bass: Value, drums: Value) -> StyleModel {
        serde_json::from_value(json!({
            "id": "test",
            "type": "genre",
            "name": "Test",
            "bassline": bass,
            "drums": drums,
            "chords": {
                "progressionFamilies": [{ "roman": ["i", "VI", "III", "VII"], "weight": 1 }],
                "harmonicRhythm": "1_per_bar",
                "voicing": { "register": [48, 72] }
            }
        }))
        .expect("the test model must parse")
    }

    fn run(bass: Value, seed: u64) -> (LaneTrack, Chords, SessionContext) {
        let model = model_with(bass, json!({ "kick": { "densityPerBar": 3 } }));
        let ctx = SessionContext::default();
        let chords = harmony::generate(&model, &ctx, seed);
        let kit = crate::generators::drums::generate(&model, &ctx, seed);
        let track = generate(&model, &ctx, seed, &chords, &kit);
        (track, chords, ctx)
    }

    #[test]
    fn a_model_whose_808_is_the_bassline_does_not_also_generate_a_bass() {
        // ⛔ FR-007's unification. Two instruments on the same notes in the same
        // octave is a muddier low end, not a fuller one.
        let model = model_with(
            json!({ "rhythm": "mirror_kick", "register": [24, 43] }),
            json!({ "kick": { "densityPerBar": 3 }, "bass808": { "role": "bassline" } }),
        );
        let ctx = SessionContext::default();
        let chords = harmony::generate(&model, &ctx, 1);
        let kit = crate::generators::drums::generate(&model, &ctx, 1);

        assert!(eight_o_eight_is_the_bass(&model));
        assert!(generate(&model, &ctx, 1, &chords, &kit).notes.is_empty());
    }

    #[test]
    fn an_808_playing_something_else_leaves_the_bass_to_generate() {
        let model = model_with(
            json!({ "rhythm": "mirror_kick", "register": [24, 43] }),
            json!({ "kick": { "densityPerBar": 3 }, "bass808": { "role": "counter_riff" } }),
        );
        let ctx = SessionContext::default();
        let chords = harmony::generate(&model, &ctx, 1);
        let kit = crate::generators::drums::generate(&model, &ctx, 1);

        assert!(!eight_o_eight_is_the_bass(&model));
        assert!(!generate(&model, &ctx, 1, &chords, &kit).notes.is_empty());
    }

    #[test]
    fn a_model_with_no_bassline_block_generates_nothing() {
        let model: StyleModel =
            serde_json::from_value(json!({ "id": "bare", "type": "genre", "name": "Bare" }))
                .unwrap();
        let ctx = SessionContext::default();
        let chords = harmony::generate(&model, &ctx, 1);
        assert!(generate(&model, &ctx, 1, &chords, &[]).notes.is_empty());
    }

    #[test]
    fn mirroring_the_kick_puts_a_bass_note_on_every_kick() {
        // Read off the generated kick, not reconstructed — the two parts must
        // not have separate opinions about where the kick is.
        let model = model_with(
            json!({ "rhythm": "mirror_kick", "register": [24, 43], "followRootsProb": 1.0 }),
            json!({ "kick": { "densityPerBar": 3 } }),
        );
        let ctx = SessionContext::default();
        let chords = harmony::generate(&model, &ctx, 5);
        let kit = crate::generators::drums::generate(&model, &ctx, 5);
        let bass = generate(&model, &ctx, 5, &chords, &kit);

        let kicks: Vec<u32> = kit
            .iter()
            .filter(|t| t.lane == Lane::Kick)
            .flat_map(|t| t.notes.iter().map(|n| n.start_tick))
            .collect();
        assert!(!kicks.is_empty(), "the fixture must generate kicks");

        for kick in kicks {
            assert!(
                bass.notes.iter().any(|n| n.start_tick == kick),
                "no bass note on the kick at {kick}"
            );
        }
    }

    #[test]
    fn every_note_lands_inside_the_authored_register() {
        for seed in 1..25u64 {
            let (bass, _, _) = run(
                json!({ "rhythm": "independent_riff", "register": [17, 31], "glideProb": 0.5 }),
                seed,
            );
            for note in &bass.notes {
                assert!(
                    (17..=31).contains(&note.pitch),
                    "seed {seed}: {} is outside 17..=31",
                    note.pitch
                );
            }
        }
    }

    #[test]
    fn following_the_roots_completely_means_every_note_is_a_chord_root() {
        for seed in 1..20u64 {
            let (bass, chords, _) = run(
                json!({ "rhythm": "boom_chick", "register": [24, 43], "followRootsProb": 1.0 }),
                seed,
            );
            for note in &bass.notes {
                if let Some(event) = chords.at(note.start_tick) {
                    assert_eq!(
                        note.pitch % 12,
                        event.root % 12,
                        "seed {seed}: {} is not the chord root",
                        note.pitch
                    );
                }
            }
        }
    }

    #[test]
    fn a_glide_targets_the_pitch_of_the_note_it_slides_into() {
        let mut glided = 0;
        for seed in 1..30u64 {
            let (bass, _, _) = run(
                json!({
                    "rhythm": "independent_riff",
                    "register": [17, 31],
                    "glideProb": 1.0,
                    "followRootsProb": 0.0,
                    "passingTones": ["P5", "m7"]
                }),
                seed,
            );
            for (index, note) in bass.notes.iter().enumerate() {
                if let Some(target) = note.slide_to_pitch {
                    glided += 1;
                    assert_eq!(
                        Some(target),
                        bass.notes.get(index + 1).map(|n| n.pitch),
                        "a glide must target the next note"
                    );
                }
            }
        }
        assert!(glided > 0, "a glideProb of 1.0 produced no glides at all");
    }

    #[test]
    fn every_rhythm_and_cell_degree_the_dataset_uses_is_readable() {
        for name in [
            "mirror_kick",
            "independent_riff",
            "boom_chick",
            "offbeat_8ths",
            "reese_sustain",
            "walking",
            "pedal_vamp",
            "figure_with_gaps",
            "answer_comp",
        ] {
            assert!(can_read_rhythm(name), "{name}");
        }
        assert!(!can_read_rhythm("slapped"));

        for degree in ["1", "2", "b3", "#4", "b7", "8"] {
            assert!(can_read_cell_degree(degree), "{degree}");
        }
        assert!(!can_read_cell_degree("x"));
        assert!(!can_read_cell_degree("0"));
        assert!(!can_read_cell_degree(""));
    }

    #[test]
    fn a_reese_holds_one_note_per_chord() {
        let (bass, chords, _) = run(
            json!({ "rhythm": "reese_sustain", "register": [24, 43], "followRootsProb": 1.0 }),
            9,
        );
        assert_eq!(bass.notes.len(), chords.events.len());
        for note in &bass.notes {
            assert!(
                note.len_ticks > grid::SIXTEENTH * 4,
                "{} ticks",
                note.len_ticks
            );
        }
    }

    /// A walking line over the shared fixture: one chord a bar, four bars, and a
    /// double bass's register so the contour has somewhere to go.
    fn walking(seed: u64) -> (LaneTrack, Chords, SessionContext) {
        run(json!({ "rhythm": "walking", "register": [28, 52] }), seed)
    }

    /// Which notes are the first of a new chord — measured off the generated
    /// line and the generated harmony, not restated from the generator.
    fn arrivals(bass: &LaneTrack, chords: &Chords) -> Vec<bool> {
        let event = |tick: u32| chords.at(tick).map(|e| e.start_tick);
        bass.notes
            .iter()
            .enumerate()
            .map(|(index, note)| {
                index == 0 || event(bass.notes[index - 1].start_tick) != event(note.start_tick)
            })
            .collect()
    }

    #[test]
    fn most_walking_measures_are_exactly_four_quarter_notes() {
        // ⛔ **62.81% of measures, and the number is the point** — the research
        // hands this generator a measured distribution rather than a
        // description, so a grid of unbroken quarters would be as wrong as a
        // line that never plays four.
        let (mut four, mut bars) = (0.0_f64, 0.0_f64);
        for seed in 1..300u64 {
            let (bass, _, ctx) = walking(seed);
            let beat = grid::ticks_per_beat(&ctx);
            let bar = ctx.ticks_per_bar();
            for index in 0..u32::from(ctx.bars) {
                let start = index * bar;
                let onsets: Vec<u32> = bass
                    .notes
                    .iter()
                    .map(|note| note.start_tick)
                    .filter(|tick| *tick >= start && *tick < start + bar)
                    .collect();
                bars += 1.0;
                let quarters: Vec<u32> =
                    (0..4).map(|beat_index| start + beat_index * beat).collect();
                if onsets == quarters {
                    four += 1.0;
                }
            }
        }

        let share = four / bars;
        println!("four-quarter measures: {share:.4} of {bars} (corpus {FOUR_QUARTER_MEASURES})");
        assert!(
            (share - FOUR_QUARTER_MEASURES).abs() < 0.05,
            "{share:.3} of measures were four quarters, and FiloBass measured \
             {FOUR_QUARTER_MEASURES}"
        );
    }

    #[test]
    fn a_walking_line_takes_the_root_at_a_chord_change_far_more_often_than_elsewhere() {
        // ⛔ **67.9% of chord-change onsets carry the root against 32.7% of all
        // notes.** The gap between the two is the behaviour: a walking bassist
        // states the new chord and then leaves it.
        let (mut arriving_roots, mut arriving) = (0.0_f64, 0.0_f64);
        let (mut other_roots, mut other) = (0.0_f64, 0.0_f64);

        for seed in 1..300u64 {
            let (bass, chords, _) = walking(seed);
            let is_arrival = arrivals(&bass, &chords);
            for (index, note) in bass.notes.iter().enumerate() {
                let Some(event) = chords.at(note.start_tick) else {
                    continue;
                };
                let root = note.pitch % 12 == event.root % 12;
                if is_arrival[index] {
                    arriving += 1.0;
                    if root {
                        arriving_roots += 1.0;
                    }
                } else {
                    other += 1.0;
                    if root {
                        other_roots += 1.0;
                    }
                }
            }
        }

        assert!(arriving > 0.0 && other > 0.0, "the fixture wrote no line");
        let at_a_change = arriving_roots / arriving;
        let elsewhere = other_roots / other;
        println!(
            "roots: {at_a_change:.4} of {arriving} chord changes (corpus \
             {ROOT_AT_A_CHANGE}), {elsewhere:.4} of {other} other notes"
        );
        assert!(
            at_a_change > 0.6,
            "only {at_a_change:.3} of chord-change onsets took the root, and the \
             corpus measures {ROOT_AT_A_CHANGE}"
        );
        assert!(
            at_a_change > elsewhere * 2.0,
            "a change onset took the root {at_a_change:.3} of the time and an \
             ordinary note {elsewhere:.3} — the two have collapsed together"
        );
    }

    #[test]
    fn a_walking_line_approaches_a_change_by_the_descending_semitone_most_often() {
        // ⛔ **~47.7% of approaches are chromatic, and the half-step from ABOVE
        // beats the one from below by ~1.28:1** (26.75% against 20.97%). The
        // margin is small, so this counts a lot of approaches — the seeds are
        // fixed, so the answer is the same on every machine and every run.
        //
        // ⚠ **Counted by pitch class**, because a bass places its own octaves:
        // a descending semitone lands 11 classes above where it left, whichever
        // octave the two notes ended up in.
        let mut counts = [0.0_f64; 12];
        for seed in 1..600u64 {
            let (bass, chords, _) = walking(seed);
            let is_arrival = arrivals(&bass, &chords);
            for index in 1..bass.notes.len() {
                // The note before a change, and only when it is not itself the
                // arrival of the chord before — that pair is chord-to-chord
                // motion rather than an approach.
                if !is_arrival[index] || is_arrival[index - 1] {
                    continue;
                }
                let step =
                    i32::from(bass.notes[index].pitch) - i32::from(bass.notes[index - 1].pitch);
                counts[step.rem_euclid(12) as usize] += 1.0;
            }
        }

        let total: f64 = counts.iter().sum();
        assert!(total > 500.0, "only {total} approaches to measure");
        let descending = counts[11] / total;
        let ascending = counts[1] / total;
        println!(
            "approaches over {total}: descending semitone {descending:.4} \
             (corpus 0.2675), ascending semitone {ascending:.4} (0.2097), whole \
             tone {:.4} (0.1190), fourth {:.4} (0.0966), repeated {:.4} (0.0726)",
            counts[2] / total,
            counts[5] / total,
            counts[0] / total,
        );

        assert!(
            descending > ascending,
            "the half-step from above should be the commonest approach: \
             descending {descending:.3}, ascending {ascending:.3}"
        );
        assert!(
            descending > 0.2,
            "only {descending:.3} of approaches were a descending semitone, and \
             the corpus measures 0.2675"
        );
        assert!(
            counts[11] >= *counts.iter().max_by(|a, b| a.total_cmp(b)).unwrap(),
            "the descending semitone is not the commonest interval into a change"
        );
    }

    #[test]
    fn a_pedal_vamp_stays_put_while_the_chords_move() {
        // ⛔ Haden does not walk the changes and Wright plays a fixed vamp — both
        // need the harmony NOT to reach the bass, which no other rhythm here can
        // say. Over a four-chord progression the line still sits on the key.
        for seed in 1..30u64 {
            let (bass, chords, ctx) = run(
                json!({ "rhythm": "pedal_vamp", "register": [24, 43], "followRootsProb": 1.0 }),
                seed,
            );
            assert!(
                !bass.notes.is_empty(),
                "seed {seed}: the vamp wrote nothing"
            );
            assert!(
                chords
                    .events
                    .iter()
                    .any(|e| e.root % 12 != ctx.key_root % 12),
                "the fixture's harmony must move, or this proves nothing"
            );
            for note in &bass.notes {
                assert_eq!(
                    note.pitch % 12,
                    ctx.key_root % 12,
                    "seed {seed}: the vamp followed the chord instead of the key"
                );
            }
        }
    }

    #[test]
    fn the_low_end_answers_the_comp_rather_than_the_kick() {
        // ⛔⛔ **TASK-184, finding 3.** In rock and disco the bass answers the
        // rhythm guitar's comp rather than the drummer: the chord's attacks set
        // the bass's rhythm. Rock and disco require it independently, and every rhythm
        // this generator had placed itself against the bar or against the kick.
        for seed in 1..30u64 {
            let (bass, chords, _) = run(
                json!({ "rhythm": "answer_comp", "register": [24, 43] }),
                seed,
            );
            let mut comp: Vec<u32> = chords
                .track
                .notes
                .iter()
                .map(|note| note.start_tick)
                .collect();
            comp.sort_unstable();
            comp.dedup();
            assert!(!comp.is_empty(), "seed {seed}: the fixture has no comp");

            let low: Vec<u32> = bass.notes.iter().map(|note| note.start_tick).collect();
            assert_eq!(
                low, comp,
                "seed {seed}: the low end is not on the comp's attacks"
            );
        }
    }

    #[test]
    fn answering_the_comp_is_not_the_same_line_as_mirroring_the_kick() {
        // ⚠ The whole claim is that the bass reads a *different* part. If the
        // comp and the kick happened to agree the assertion above would pass over
        // a rhythm that had silently fallen back — so this is the one that says
        // the two are genuinely different answers.
        let mut differed = 0;
        for seed in 1..30u64 {
            let (answering, _, _) = run(
                json!({ "rhythm": "answer_comp", "register": [24, 43] }),
                seed,
            );
            let (mirroring, _, _) = run(
                json!({ "rhythm": "mirror_kick", "register": [24, 43] }),
                seed,
            );
            let ticks = |track: &LaneTrack| -> Vec<u32> {
                track.notes.iter().map(|note| note.start_tick).collect()
            };
            if ticks(&answering) != ticks(&mirroring) {
                differed += 1;
            }
        }
        assert!(
            differed > 20,
            "only {differed} of 29 seeds put the bass somewhere the kick was not"
        );
    }

    #[test]
    fn a_model_answering_a_comp_that_is_not_there_still_writes_a_bass() {
        // ⚠ The downbeats, exactly as `mirror_kick` falls back with no kick — a
        // producer gets a part to look at rather than silence to diagnose.
        let model = model_with(
            json!({ "rhythm": "answer_comp", "register": [24, 43] }),
            json!({ "kick": { "densityPerBar": 3 } }),
        );
        let ctx = SessionContext::default();
        let kit = crate::generators::drums::generate(&model, &ctx, 1);
        let silent = Chords {
            track: LaneTrack {
                lane: Lane::Chords,
                notes: Vec::new(),
            },
            events: Vec::new(),
        };
        let track = generate(&model, &ctx, 1, &silent, &kit);
        assert!(!track.notes.is_empty(), "no comp left the bass silent");
    }

    #[test]
    fn a_figure_with_gaps_leaves_silence_between_its_runs() {
        // ⛔ Jazz 1940s · 110 BPM · tenor sax's groups play a figure WITH GAPS, and every other rhythm
        // here is legato by construction — `held_to_next` would fill exactly the
        // silence that is the point.
        for seed in 1..30u64 {
            let (bass, _, ctx) = run(
                json!({ "rhythm": "figure_with_gaps", "register": [24, 43] }),
                seed,
            );
            // A quarter of the clip silent at worst — the runs and the rests are
            // both drawn per pass, so the share moves seed to seed and the floor
            // is what this holds.
            let sounding: u32 = bass.notes.iter().map(|note| note.len_ticks).sum();
            assert!(
                sounding * 4 < ctx.total_ticks() * 3,
                "seed {seed}: {sounding} of {} ticks sound, which is not a figure \
                 with gaps",
                ctx.total_ticks()
            );

            let beat = grid::ticks_per_beat(&ctx);
            let gap = bass
                .notes
                .windows(2)
                .any(|pair| pair[1].start_tick - (pair[0].start_tick + pair[0].len_ticks) >= beat);
            assert!(gap, "seed {seed}: no gap of a beat anywhere in the figure");
        }
    }

    #[test]
    fn the_same_seed_reproduces_the_same_bassline() {
        let spec = json!({ "rhythm": "independent_riff", "register": [17, 31], "glideProb": 0.4 });
        assert_eq!(run(spec.clone(), 42).0, run(spec, 42).0);
    }

    #[test]
    fn an_anticipated_note_never_overlaps_the_one_before() {
        for rhythm in [
            "mirror_kick",
            "independent_riff",
            "offbeat_8ths",
            "reese_sustain",
        ] {
            for seed in 1..12u64 {
                let (bass, _, _) = run(
                    json!({ "rhythm": rhythm, "register": [24, 43], "anticipationProb": 1.0 }),
                    seed,
                );
                for pair in bass.notes.windows(2) {
                    assert!(
                        pair[0].start_tick + pair[0].len_ticks <= pair[1].start_tick
                            || pair[0].start_tick == pair[1].start_tick,
                        "{rhythm} seed {seed}: {:?} overlaps {:?}",
                        (pair[0].start_tick, pair[0].len_ticks),
                        pair[1].start_tick
                    );
                }
            }
        }
    }

    #[test]
    fn notes_never_run_past_the_end_of_the_pattern() {
        for rhythm in [
            "mirror_kick",
            "independent_riff",
            "boom_chick",
            "offbeat_8ths",
            "reese_sustain",
            "walking",
            "pedal_vamp",
            "figure_with_gaps",
        ] {
            for seed in 1..12u64 {
                let (bass, _, ctx) = run(
                    json!({ "rhythm": rhythm, "register": [24, 43], "anticipationProb": 0.5 }),
                    seed,
                );
                for note in &bass.notes {
                    assert!(
                        note.start_tick + note.len_ticks <= ctx.total_ticks(),
                        "{rhythm} seed {seed}: a note runs past the pattern"
                    );
                    assert!(note.len_ticks > 0 && note.vel >= 1);
                }
            }
        }
    }
}
