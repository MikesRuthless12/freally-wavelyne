//! The one place a Generate press becomes notes.
//!
//! ⛔⛔ **THERE IS NEVER A SECOND GENERATOR** — `docs/build-webapp-prompts.md`
//! § 0, and it is the rule the whole web app rests on. The plugin, the
//! standalone and the browser tab all reach the two functions below; a beat
//! generated in a tab and a beat generated in a DAW cannot drift, because there
//! is nothing for them to drift *between*.
//!
//! This module was the front half of `plugin/src/bridge.rs` until FMM-X01, and
//! the move is the point: a second copy of the seed → model → mode → override
//! sequence inside a wasm wrapper would be the same defect as a second copy in
//! TypeScript, and this file's own comments record six separate times that "a
//! rule installed at one door" shipped a bug at the others.
//!
//! ⚠ **Three things did NOT come with it, because each belongs to a shell
//! rather than to generation:**
//!
//! - [`Host`] is what the DAW last reported. A browser tab has no DAW, so
//!   [`Host::default`] — no tempo, common time — is its honest answer, and it is
//!   exactly what `SessionContext::from_model` would have produced alone. This
//!   is the "no Follow DAW in the tab" limit, expressed as a type rather than as
//!   a paragraph.
//! - **The fresh seed.** It is the one value that must not be reproducible, and
//!   this crate forbids system entropy (see the crate docs). The caller draws
//!   it: the plugin from the clock, the tab from `crypto.getRandomValues`.
//! - [`Models`], because the two shells resolve an id differently and both are
//!   right — see the trait.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use crate::context::{SessionContext, SessionOverrides};
use crate::dataset::modes;
use crate::generators::bass;
use crate::pattern::{Generated, Part, Pattern, Song, PPQ};
use crate::{parts, skeleton, StyleModel};

/// How an id becomes a resolved model.
///
/// ⛔ **A trait rather than a borrowed dataset, because the two shells resolve
/// differently and both are correct.** The plugin looks in the dataset compiled
/// into its binary and then in the producer's own saved styles (TASK-040U); a
/// browser tab looks in whatever it has fetched, which on a first paint is the
/// starter set and nothing else. What both owe this module is one sentence:
/// *this id, optionally read over that genre*.
pub trait Models {
    /// One resolved model, over `base` instead of over what it `extends`
    /// (TASK-158C).
    ///
    /// `None` is the artist as authored, which is what every project written
    /// before that task sends.
    fn model_over(&self, id: &str, base: Option<&str>) -> Result<StyleModel, String>;
}

/// The longest pattern that will be generated.
///
/// Well above the 8 the UI offers, so it never binds in normal use; it exists
/// so a value from a file, a preset or devtools cannot ask for a pattern that
/// takes minutes to build on the thread the host draws its window from.
pub const MAX_BARS: u16 = 128;

/// The model with the session's own overrides applied (FMM-M11).
///
/// ⛔⛔ **CALLED AFTER THE MODE AND BEFORE ANYTHING READS THE MODEL.** See
/// [`crate::dataset::explain::with_overrides`] for why both halves of that
/// sentence matter. The three generation doors — [`pattern`], [`song`] and the
/// plugin's `reroll_section` — each call this at the same point in their own
/// sequence, because a rule installed at one door rather than at all of them is
/// the failure this codebase has now written down six times.
///
/// ⚠ **Empty is the identity**, and it returns without serialising anything —
/// so every session that has overridden nothing, which is every session that
/// existed before this shipped, pays exactly nothing.
///
/// ⚠ **A round trip through JSON**, because the overrides are dotted paths into
/// the dataset's own shape and a `StyleModel` is what the generators read. The
/// re-lint is what makes it safe: an override is a producer editing the model,
/// and an edited model has to be as valid as the model was.
pub fn with_overrides(
    model: StyleModel,
    overrides: &BTreeMap<String, Value>,
) -> Result<StyleModel, String> {
    if overrides.is_empty() {
        return Ok(model);
    }
    let body = serde_json::to_value(&model).map_err(|error| error.to_string())?;
    crate::dataset::Registry::lint_and_parse(crate::dataset::explain::with_overrides(
        body, overrides,
    ))
    .map_err(|error| format!("that override does not make a valid model: {error}"))
}

/// What the shell knows about the session it is generating inside.
///
/// ⛔ **A browser has none of this, and [`Host::default`] is what says so.** No
/// tempo means the model's own; 4/4 is what `SessionContext::from_model` uses
/// when nothing is pinned, so a default `Host` changes nothing about the
/// context it builds. That is the "no Follow DAW in the tab" limit as a value:
/// there is no host to follow, rather than a feature that was left out.
#[derive(Debug, Clone, PartialEq)]
pub struct Host {
    /// `None` until a host has reported a tempo that can be believed.
    pub tempo: Option<f64>,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    /// The reference song's check, while one is loaded (TASK-245): every door
    /// hands it to the context it builds.
    pub reference: Option<std::sync::Arc<crate::novelty::ReferenceCheck>>,
}

impl Default for Host {
    fn default() -> Self {
        Self {
            tempo: None,
            time_sig_num: 4,
            time_sig_den: 4,
            reference: None,
        }
    }
}

impl Host {
    /// Build the session a generation runs against.
    ///
    /// The host's tempo and meter win over the model's, because the plugin is
    /// a guest in someone else's project: generating trap at its authored 140
    /// inside a 92 BPM session would produce a clip that does not fit the song
    /// it was asked for. Everything the host does *not* dictate — the key, the
    /// scale, swing, the bar count — is still the model's or the user's, in
    /// that order, exactly as `SessionOverrides` already defines.
    ///
    /// A host that has not reported a tempo yet leaves `bpm` absent, so the
    /// model's own tempo applies and nothing is invented.
    ///
    /// ⛔ **`auto_sync` is what makes the model's own tempo reachable at all**
    /// (TASK-P15). Precedence is **user pin > (host, if `auto_sync`) > model**,
    /// and without the middle clause being switchable there is no way to hear
    /// what an artist is authored at inside a running project: the only exit from
    /// the host's tempo was pinning a number, and pinning 140 *because trap wants
    /// 140* is a different statement from "let trap decide".
    ///
    /// Three states, and the chip has to say which one it is in:
    ///
    /// | pin | `auto_sync` | tempo |
    /// |-----|-------------|-------|
    /// | set | either      | the pin — an instruction is an instruction |
    /// | —   | `true`      | the host's, the default and the reason for the pivot |
    /// | —   | `false`     | the model's own |
    pub fn session_for(
        &self,
        model: &StyleModel,
        user: &SessionOverrides,
        seed: u64,
        auto_sync: bool,
    ) -> SessionContext {
        let mut overrides = user.clone();
        // ⛔⛔ **A tempo pin is held to the artist's range in `session.ts`, and a
        // clamp here was tried on 2026-08-30 and reverted.** Two tests killed it
        // and both were right:
        //
        // ⛔ `a_rerolled_section_comes_back_in_the_songs_own_key_and_tempo` —
        // `reroll_section` passes **the record's** tempo through this same
        // function, so clamping here pulled a song at 155 down to 145 one section
        // at a time. A record has one tempo across sections whose artists differ;
        // that is the whole point of it being a record.
        //
        // ⛔ `a_pinned_tempo_survives_the_bridge` — a generation resolves a
        // **mode**, and `data/genres/trap.json`'s first mode is 128–145 where the
        // genre is 130–170, while `session_defaults` answers the genre. So a
        // clamp here would silently disagree with the range the panel is showing,
        // which is the readout-that-lies failure wearing a guarantee's clothes.
        //
        // ▶ The chip is the single authority: it bounds what a producer can ask
        // for, against the range they can actually read. See `session.ts::setPin`.
        if user.bpm.is_none() && auto_sync {
            if let Some(tempo) = self.tempo {
                overrides.bpm = Some(tempo as f32);
            }
        }

        // ⛔ **The host's meter is the default, not the verdict** (TASK-041E).
        // A producer who set the clip to 6/8 has been more specific than the
        // project it is sitting in, and overwriting it here would make the
        // meter control in the roll do nothing while appearing to work — the
        // same rule `bpm` above already follows for auto-sync.
        //
        // ⛔ **Filled in BEFORE `from_model`, so it is validated like any
        // other meter.** It used to be written onto the finished context,
        // skipping `meter_or_common_time`: a host reporting 5/3 produced a
        // take `check_patterns` then refused to play or export.
        overrides.time_sig_num = user.time_sig_num.or(Some(self.time_sig_num));
        overrides.time_sig_den = user.time_sig_den.or(Some(self.time_sig_den));
        let mut ctx = SessionContext::from_model(model, &overrides, seed);
        // ⛔ The reference song's check, if one is loaded (TASK-245): every
        // part this context generates is screened against it.
        ctx.reference.clone_from(&self.reference);
        ctx
    }
}

/// What the UI asks for when the user presses Generate.
///
/// The same shape as the desktop app's `GenerateRequest`, because it is the
/// same frontend sending it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub style_id: String,
    /// The style parameters the producer pinned for this session (FMM-M11).
    ///
    /// ⛔ **Dotted paths into the dataset's own shape**, e.g. `swing.amount`.
    /// Absent is the model as authored, which is what every project written
    /// before the inspector existed sends.
    #[serde(default)]
    pub style_overrides: BTreeMap<String, Value>,
    #[serde(default)]
    pub part: Option<Part>,
    #[serde(default)]
    pub session: Option<SessionOverrides>,
    #[serde(default)]
    pub bars: Option<u16>,
    #[serde(default)]
    pub seed: Option<String>,
    /// The **record's** seed, carried between parts (TASK-141).
    ///
    /// ⚠ Absent means "this generation is its own record", which is the
    /// pre-TASK-141 behaviour and is what a preset or an old project sends.
    #[serde(default)]
    pub song_seed: Option<String>,
    /// The seed the **drum pattern already on screen** was generated at.
    ///
    /// ⛔ Read only by `Part::Bass`, and it is what stops a `mirror_kick`
    /// bassline landing on kicks nobody is playing — see `parts::Seeds::drums`.
    /// Absent means "no drums have been generated", which is what a fresh
    /// session, a preset and an old project all mean.
    #[serde(default)]
    pub drums_seed: Option<String>,
    /// The seed the **progression already on screen** was generated at.
    ///
    /// ⛔ Read by every part written against the harmony, so a melody, a
    /// counter or a bass made after the Chords tab was rerolled sits on the
    /// chords the producer can hear — see `parts::Seeds::chords`. Absent is the
    /// record's own progression, which is what a fresh session, a preset and an
    /// old project all mean.
    #[serde(default)]
    pub chords_seed: Option<String>,
    /// The mood the drum take on screen was made in: its pattern's own `mood`.
    ///
    /// ⛔ A take is rebuilt from its seed under **this** request's mood, so the
    /// seed names the take on screen only where the two moods agree. On "Any" the
    /// page cannot know the mood the record picks; the engine can, and keeps the
    /// seed only then (found by the app leg, 2026-11-15: on "Any" the page
    /// compared the take's picked mood with its own empty one and sent no seed,
    /// so every part followed the record's own takes). Absent: the seed is
    /// trusted, as every request before it was.
    #[serde(default)]
    pub drums_mood: Option<String>,
    /// The mood the progression on screen was made in; see `drums_mood`.
    #[serde(default)]
    pub chords_mood: Option<String>,
    /// The mood to generate in. Absent is "Any" — see [`pattern`].
    #[serde(default)]
    pub mood: Option<String>,
    /// The genre to generate this artist **in** (TASK-158C).
    ///
    /// ⛔ **Absent means "the artist's own", and that is not the same as a
    /// default.** The roster lists an artist under every genre in their
    /// `relatedGenres` — 529 of 534 name one they do not `extend` — so this is
    /// what makes "G-Funk 1990s · 92 BPM · portamento worm lead, 8th-note hats, but boom-bap" produce boom-bap instead of the g-funk
    /// it always answered. An absent field is the pre-TASK-158C behaviour
    /// exactly, which is what an old project, a preset and a hand-written
    /// payload all send.
    #[serde(default)]
    pub base: Option<String>,
    /// The five fields every generation door carries into the session —
    /// see [`DoorFields`].
    #[serde(flatten)]
    pub door: DoorFields,
    /// Which of the model's authored song forms to build (TASK-070).
    ///
    /// Absent is "the artist chooses", sampled from the weights — the same
    /// meaning absence carries everywhere else here. Read only by
    /// `generate_song`; a single pattern has no form.
    #[serde(default)]
    pub structure: Option<usize>,
    /// A reference song's sections, in bars (TASK-244): Song Mode lays the
    /// song out in these, named *Section 1*, *Section 2*… Absent or empty is
    /// the model's own form. Read only by `generate_song`.
    #[serde(default)]
    pub section_lengths: Vec<u16>,
    /// The skeletons this style's history already holds for this part, so a
    /// press never hands back a beat the producer has already had (TASK-131H).
    ///
    /// Mike, 2026-08-05: *"i only want it to produce unique variations, not any
    /// of the exact same one's"*.
    ///
    /// ⛔ **Sent by the page because the page owns the history.**
    /// `state/variations.ts` is the log of every generation of the session and
    /// `takes.json` is its copy on disk; the plugin has neither the grouping nor
    /// the restore. Empty is what an old project, a preset and the first press of
    /// a session all send, and it means "draw once" — see [`pattern`].
    ///
    /// ⚠ Decimal strings, for [`crate::pattern::Generated::skeleton`]'s reason.
    #[serde(default)]
    pub seen: Vec<String>,
}

/// The five values every generation door carries into the session.
///
/// ⛔⛔ **ONE STRUCT, FLATTENED INTO BOTH REQUESTS, BECAUSE A FIELD ADDED TO ONE
/// DOOR IS A FIELD THE NEXT DOOR ARRIVES WITHOUT.** Each of these was declared on
/// [`Request`] and again on [`RerollRequest`], and copied into
/// [`SessionOverrides`] at all three doors; `HANDOFF.md` records this repository
/// shipping that miss six times. `#[serde(flatten)]` keeps the wire shape
/// exactly as it was — the page sends these at the top level of the request —
/// and [`DoorFields::apply`] is the one place they reach the session.
///
/// ⚠ **Beside `session` rather than inside it**: `session` is the model's own
/// parameters being overridden, and these override none of them.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DoorFields {
    /// How busy a reading of the style to generate (TASK-125).
    ///
    /// ⛔ **A session value carried like `mood`, not a pin.** It is the
    /// producer's answer to "how busy do you want this", so it rides beside the
    /// mood rather than inside `session` — which is the model's own parameters
    /// being overridden, and this overrides none of them.
    ///
    /// ⚠ Absent is `Authored`: exactly what the model says, which is what every
    /// project written before the switch existed means.
    #[serde(default)]
    pub complexity: Option<crate::context::Complexity>,
    /// Drum lanes the producer switched off, and on (TASK-140).
    ///
    /// ⛔ **Carried beside `complexity` rather than inside `session`**, for the
    /// same reason: `session` is the model's own parameters being overridden and
    /// these override none of them — they are the producer saying which
    /// instruments this beat has. See [`crate::SessionContext::lanes_off`].
    ///
    /// ⚠ Empty is every project, preset and payload written before this existed,
    /// and means "the style decides", which is what they all meant.
    #[serde(default)]
    pub lanes_off: Vec<crate::Lane>,
    #[serde(default)]
    pub lanes_on: Vec<crate::Lane>,
    /// Chords the producer changed by hand, as `(start_tick, numeral)` (FMM-M06).
    ///
    /// ⛔⛔ **A NUMERAL, NEVER PITCH CLASSES.** The engine stacks a chord
    /// *through the key* — `theory::harmonic_degrees`, which `ChordEvent::tones`'
    /// own doc explains at length — so an edit naming notes directly could ask
    /// for a chord the session's key cannot produce, and the part writing
    /// against it would leave the key to state a harmony nothing else shares.
    /// Naming the degree leaves the stacking where it already is.
    ///
    /// ⚠ **Absent is "the model's own progression"**, which is what every
    /// project written before the lane existed means, and what a producer who
    /// has not touched a chord means today.
    ///
    /// ⛔ **Bounded, because it arrives from a webview.** A progression is a
    /// dozen chords; a payload with ten thousand would be ten thousand string
    /// parses on the thread a DAW draws its window from.
    #[serde(default)]
    pub chord_edits: Vec<(u32, String)>,
    /// The chord track (FMM-N65): see `SessionContext::chord_track`.
    #[serde(default)]
    pub chord_track: Option<Vec<String>>,
    /// The five macro knobs, **keyed by generator** (FMM-M07).
    ///
    /// ⛔⛔ **A MAP, BECAUSE THIS REQUEST IS TWO DOORS.** [`pattern`] builds one
    /// part and [`song`] builds all five from one context — so a single set of
    /// knobs here could only reach Song Mode by picking one part's and applying
    /// it to the other four. The page has held these per generator since they
    /// shipped; this is the same shape arriving intact.
    ///
    /// ⚠ **An absent part is every knob centred**, which is what every project
    /// written before they existed means — and centred is byte-identical to no
    /// knob at all, so an older payload reproduces its own beat exactly. See
    /// [`crate::context::SessionContext::macros_for`], which is the one place
    /// that reads it.
    #[serde(default)]
    pub macros: std::collections::BTreeMap<Part, crate::context::Macros>,
}

impl DoorFields {
    /// Carry these into the session a door is about to build.
    ///
    /// ⚠ **Assigned rather than merged**: `overrides` comes from the page's
    /// `SessionPins`, which carries none of these fields, so there is nothing
    /// there to preserve.
    pub fn apply(&self, overrides: &mut SessionOverrides) {
        overrides.complexity = self.complexity;
        overrides.lanes_off.clone_from(&self.lanes_off);
        overrides.lanes_on.clone_from(&self.lanes_on);
        // ⛔ **The producer's chord edits (FMM-M06)**, which is what makes every
        // dependent part re-conform: `ctx` reaches `chords::generate` on all
        // four render paths — see `SessionContext::chord_edits`.
        overrides.chord_edits.clone_from(&self.chord_edits);
        overrides.chord_track.clone_from(&self.chord_track);
        overrides.macros.clone_from(&self.macros);
    }
}

/// A seed the producer typed, or `fresh` when they typed none.
///
/// The one place system entropy is allowed: the *choice* of seed is not part of
/// generation, and everything downstream of it is reproducible from the value.
fn parse_seed(text: Option<&str>, fresh: u64, what: &str) -> Result<u64, String> {
    match text {
        Some(text) if !text.is_empty() => text
            .parse::<u64>()
            .map_err(|_| format!("`{text}` is not a {what}")),
        _ => Ok(fresh),
    }
}

/// The model a door generates from: resolved over `base`, in its mode, with the
/// session's own overrides — in that order — and the mode it came out as.
///
/// ⛔ **One copy of the sequence for all three doors.** The order is the design:
///
/// - **Over the genre the producer asked for** (TASK-158C). `base` absent is the
///   artist as authored, which is what every project written before it sends.
/// - **The mode before anything reads the model** — a mode is a partial override
///   of its own model, including the `session` block it may retune the tempo or
///   swing in. Applied after the context is built, the generators would get a
///   mode the session never heard about. An absent `mood` means "Any", which is a
///   *pick* rather than "no mode" (TASK-040V), on `pick_seed`'s own stream so it
///   cannot move the notes of a part that was not re-rolled. ⚠ **Every shipped
///   model authors modes**; the no-mode arm stays because a **user** model may
///   author none (TASK-040U), and one with none generates exactly as before.
/// - **The session's own overrides, after the mode** (FMM-M11). A mode is itself
///   a partial override, so applying these first would let it silently outrank a
///   value the producer had just pinned — see [`with_overrides`].
fn resolve_model(
    models: &dyn Models,
    id: &str,
    base: Option<&str>,
    mood: Option<&str>,
    pick_seed: u64,
    overrides: &BTreeMap<String, Value>,
) -> Result<(StyleModel, Option<String>), String> {
    let model = models.model_over(id, base)?;
    let (model, mood) = match mood.map(str::trim) {
        Some(name) if !name.is_empty() => (modes::apply(&model, name)?, Some(name.to_owned())),
        _ => match modes::pick(&model, pick_seed) {
            Some(name) => (modes::apply(&model, &name)?, Some(name)),
            None => (model, None),
        },
    };
    Ok((with_overrides(model, overrides)?, mood))
}

/// Generate one part for the UI's request.
///
/// The same three calls in the same order as the desktop app's `render` and
/// `engine/tests/golden.rs`: generate on the grid, humanize, then hand back.
/// A change here that is not a change there is a change nobody meant.
pub fn pattern(
    models: &dyn Models,
    args: &Request,
    host: &Host,
    auto_sync: bool,
    fresh: u64,
) -> Result<Generated, String> {
    let part = args.part.unwrap_or(Part::Drums);

    let seed = parse_seed(args.seed.as_deref(), fresh, "seed")?;

    // ⛔ **Resolved HERE, before anything else reads a seed.** The record
    // decides the key, the scale and which authored mode is picked — all of
    // which are properties of the song rather than of this take. It used to be
    // resolved ten lines below the session context, so both were built from the
    // take and the song seed reached only `parts::render`.
    //
    // An absent `songSeed` means "this generation is its own record", which is
    // exactly the pre-TASK-141 behaviour — so an old project, a preset, or a
    // hand-written payload all keep generating what they always did.
    let song_seed = parse_seed(args.song_seed.as_deref(), seed, "song seed")?;

    // ⚠ The mode is picked on the **record's** seed: a mode is a partial
    // override of the model, including the `session` block it may retune the key
    // or tempo in. A take that picked its own mode would put two parts of one
    // record in two different kinds of record.
    let (model, mood) = resolve_model(
        models,
        &args.style_id,
        args.base.as_deref(),
        args.mood.as_deref(),
        song_seed,
        &args.style_overrides,
    )?;

    // ⚠ `bars` is bounded by `SessionContext::from_model`, which every door
    // builds through — see `MAX_BARS`.
    let mut overrides = args.session.clone().unwrap_or_default();
    if let Some(bars) = args.bars {
        overrides.bars = Some(bars);
    }
    args.door.apply(&mut overrides);

    // ⛔⛔ **The session is built from the RECORD, not the take, and getting
    // this wrong meant TASK-141 delivered nothing.** `session_for` samples
    // `key_root` and `scale` off its seed — so with the take here, pressing
    // Generate on the melody moved the key while the page dutifully carried the
    // song seed, and the melody was written against a progression in a
    // different key from the chords on screen. Eight of eight fresh takes moved
    // key or scale. `parts.rs` says the song seed owns "key, tempo and the
    // harmonic plan"; it owned none of them.
    let ctx = host.session_for(&model, &overrides, song_seed, auto_sync);

    // The dependency order between the five parts lives in `engine::parts` —
    // Song Mode builds every section through the same function, so there is one
    // copy of it rather than two that can drift.
    // ⛔ **Bound once and reused, never spelled twice.** The pattern below used
    // to write `song_seed: seed` — the *take* into the *record* field — while
    // rendering from the right pair. Press 1 worked by coincidence, press 2
    // rendered correctly and reported the wrong record, and every press after
    // that joined a different one. That is precisely the defect TASK-141
    // exists to fix, reintroduced by two spellings of one pair.
    // ⚠ **Unparseable is absent, not an error, and that is the one place this
    // differs from `seed` and `songSeed`.** Those two are the producer's own
    // input and a bad one has to be reported. This is the page telling the
    // engine what it happens to have on screen — refusing the whole generation
    // over it would turn a stale slot into a Generate button that does nothing,
    // when the right answer is the record's own kit.
    let drums_seed = args
        .drums_seed
        .as_deref()
        .filter(|text| !text.is_empty())
        .and_then(|text| text.parse::<u64>().ok());
    // ⚠ The same reading, for the same reason: what the page has on screen.
    let chords_seed = args
        .chords_seed
        .as_deref()
        .filter(|text| !text.is_empty())
        .and_then(|text| text.parse::<u64>().ok());
    // ⛔ **A take is the one on screen only in the mood it was made in**: its
    // seed rebuilds it under the mood just resolved, which on "Any" is the
    // record's pick, unknown to the page. A take whose own mood is another is
    // the record's own instead, as no take at all; an absent one is trusted
    // (see `Request::drums_mood`).
    let made_in_this_mood = |taken: &Option<String>| {
        taken
            .as_deref()
            .is_none_or(|name| Some(name) == mood.as_deref())
    };
    let drums_seed = drums_seed.filter(|_| made_in_this_mood(&args.drums_mood));
    let chords_seed = chords_seed.filter(|_| made_in_this_mood(&args.chords_mood));

    // ⛔⛔ **NEVER THE SAME TAKE TWICE, AND AN HONEST STOP** (TASK-131H). Mike,
    // 2026-08-05: *"i only want it to produce unique variations, not any of the
    // exact same one's and i want it to stop when it literally cannot do another
    // unique variation for that artist/producer/genre"*.
    //
    // ⛔ **Only when the seed is unpinned.** A pinned seed is the producer
    // asking for *that* take — US-004 — and rolling it to dodge their own history
    // would stop a saved project reproducing the beat it was saved with. Pinned
    // presses take the branch below unchanged.
    //
    // ⚠ **The draw renders with `parts::render_take`, and `render_against` is
    // called once afterwards with the seed that survived.** The dependents are
    // built at the *record's* seed, which does not move between tries, so
    // rendering them inside the loop would generate the same four parts up to
    // 200 times over. One extra render of the take is the whole cost, and only
    // on a press that actually has a history to dodge.
    //
    // ⛔⛔ **THIS COMMENT WAS FALSE WHEN IT WAS WRITTEN, AND A REVIEW CAUGHT IT**
    // (2026-08-29). It said `parts::render` — which was literally
    // `render_against(..).0`, so every try *did* build the dependent chain and
    // throw it away. On a Counter press that is three extra whole-part
    // generations per try, up to 200 tries, synchronously on the thread a DAW
    // draws its window from. `render_take` is the function that makes the
    // sentence true.
    let seed = if args.seed.is_some() || args.seen.is_empty() {
        seed
    } else {
        let seen: std::collections::BTreeSet<u64> = args
            .seen
            .iter()
            .filter_map(|hash| hash.parse().ok())
            .collect();
        let seeds = parts::Seeds {
            song: song_seed,
            part: seed,
            drums: drums_seed,
            chords: chords_seed,
        };
        // ⚠ **What the takes are written against is built once for the whole
        // draw**: it reads the record and the drums' and chords' seeds, never
        // the take.
        let against = parts::upstream(&model, &ctx, seeds, part);
        // ⛔ **The chords draw like every other part now** (Mike, 2026-11-15).
        // They had one try, because the progression was the record's and a
        // retry could not change it; a Chords take is its own now.
        let drawn = skeleton::draw(&seen, part, seed, skeleton::BUDGET, |take| {
            parts::render_take_against(
                &model,
                &ctx,
                &against,
                parts::Seeds {
                    part: take,
                    ..seeds
                },
                part,
            )
        });
        if !drawn.fresh {
            // ⛔⛔ **The message claims only what the code knows.** Not "Trap 2010s · 138 BPM · bright bell
            // has 1,384 melodies" — a total is stale the moment the dataset or
            // the engine changes, it is a ceiling nothing can prove, and it
            // reframes the product from inspiration that does not run out into a
            // finite catalogue you can exhaust. What is true is the number of
            // tries that just happened.
            return Err(format!(
                "no further unique {} found for {} after {} tries — the takes \
                 you already have are in the history",
                part_word(part),
                model.name,
                drawn.tries
            ));
        }
        drawn.seed
    };

    let seeds = parts::Seeds {
        song: song_seed,
        part: seed,
        drums: drums_seed,
        chords: chords_seed,
    };
    let (lanes, against) = parts::render_against(&model, &ctx, seeds, part);
    // The progression this take is, or was written against.
    let progression = if part == Part::Chords {
        seeds.part
    } else {
        seeds.chord_seed()
    };

    if parts::is_silent(&lanes) {
        // A style whose 808 *is* the bassline authors no separate bass lane on
        // purpose — doubling it is a production mistake rather than a fuller
        // sound (FR-007). "Has no Bass part authored" would read as a gap in
        // the style, and now that Bass is reachable it is a message producers
        // will actually meet.
        if part == Part::Bass && bass::eight_o_eight_is_the_bass(&model) {
            return Err(format!(
                "{}'s 808 is the bassline — it plays in the drums, so there is \
                 no separate bass part to generate",
                model.name
            ));
        }
        return Err(format!(
            "{} has no {part:?} part authored — nothing to generate",
            model.name
        ));
    }

    // ⛔ One `Pattern` per upstream part, built from the SAME lanes the take was
    // written against (TASK-166). The page used to re-request these, and a
    // novelty redraw meant what it got back was not byte-identical to what the
    // counter actually answered.
    let take = Pattern {
        loop_region: None,
        clip_region: None,
        id: format!("{}-{seed}", model.id),
        part,
        artist_id: model.id.clone(),
        // Both from the pair that was actually rendered from, so a pattern
        // cannot claim seeds it was not built with.
        seed: seeds.part,
        song_seed: seeds.song,
        bars: ctx.bars,
        bpm: ctx.bpm,
        time_sig_num: ctx.time_sig_num,
        time_sig_den: ctx.time_sig_den,
        key_root: ctx.key_root,
        scale: ctx.scale,
        lanes,
        ppq: PPQ,
        mood,
    };

    // ⛔ **The scalars are copied, not the take.** `..take.clone()` looked
    // tidy and deep-cloned every lane and every note of the take once per
    // upstream part, only to throw the cloned `lanes` away — struct-update
    // syntax evaluates its base expression in full. On an 8-bar Counter press
    // that is the whole note vector twice, on the synchronous webview thread
    // this task exists to unblock. Caught by review.
    let upstream = against
        .into_iter()
        .map(|(part, lanes)| Pattern {
            id: format!("{}-{}-{part:?}", model.id, seeds.song),
            part,
            lanes,
            // ⚠ The upstream parts belong to the RECORD, so they carry the song
            // seed in both fields — that is what `songSeed` means, and it is how
            // a filled tab reports the take it actually is. ⛔ A chords fill
            // reports the progression it is (`parts::render_against`).
            seed: if part == Part::Chords {
                seeds.chord_seed()
            } else {
                seeds.song
            },
            song_seed: seeds.song,
            artist_id: take.artist_id.clone(),
            loop_region: None,
            clip_region: None,
            bars: take.bars,
            bpm: take.bpm,
            time_sig_num: take.time_sig_num,
            time_sig_den: take.time_sig_den,
            key_root: take.key_root,
            scale: take.scale,
            ppq: take.ppq,
            mood: take.mood.clone(),
        })
        .collect();

    Ok(Generated {
        // ⚠ Taken from the take's own lanes rather than from the draw above, so
        // a pinned press — which never enters the draw — still reports one.
        skeleton: skeleton::hash(part, &take.lanes),
        // ⛔ **The plan the parts were actually written against** (FMM-M06): a
        // Chords take's own, or the progression on screen — `parts::chord_plan`
        // says why no other seed answers correctly. One extra chord generation
        // on the reply path; `render_take`'s note records what three of them
        // per press cost, and this is the cheap end of that lesson.
        chords: parts::chord_plan(&model, &ctx, progression),
        // ⛔⛔ **THIS COVERS THE PER-PART DOORS AND *NOT* SONG MODE — SAY SO
        // RATHER THAN IMPLY OTHERWISE.** An earlier draft of this comment
        // claimed every take came through here. It does not: [`song`] below and
        // `reroll_section` both go straight to `arrange::generate_with`, so a
        // song build and a section reroll are **unchecked**. Generate and
        // Generate All do land here — `plugin/src/bridge.rs` and
        // `wasm/src/bridge.rs` are the only callers — which is two of the four
        // doors, not four.
        //
        // ▶ **The honest fix is `arrange::pattern_for`**, the single seam a
        // Song's clips are built at, with the findings carried on the `Song`
        // reply the way [`Generated`] carries one here. That is a wire change
        // and is deliberately not made while nothing installs a corpus — see
        // below.
        //
        // ⚠ **`None` when no corpus is installed, which is EVERY SHIPPING BUILD
        // TODAY.** Nothing in `plugin/`, `wasm/` or `library/` calls
        // `fingerprint::install`; the only caller is
        // `engine/tests/collision_install.rs`. So this field is `None`
        // everywhere until a host loads a corpus, and a page must read that as
        // "not checked" rather than "clean".
        collision: collision_in(&take),
        pattern: take,
        upstream,
    })
}

/// The longest run of this take that matches the installed corpus.
///
/// ⛔ **Drums are not checked and cannot be.** A General MIDI drum note names a
/// *lane*, so an interval between two of them is the distance from a kick to a
/// hat — a number with no melodic meaning. `fingerprintc` refuses them on the
/// way into a corpus for the same reason, and the two refusals have to agree or
/// the check asks a question the corpus cannot answer.
///
/// ⚠ **Per lane, and the longest wins.** A part's lanes are separate voices; a
/// run spliced across two of them would be a phrase nobody played, which is the
/// same seam `fingerprint::MAX_LEAP` refuses inside one lane.
fn collision_in(take: &Pattern) -> Option<crate::fingerprint::Collision> {
    if take.part == Part::Drums {
        return None;
    }
    take.lanes
        .iter()
        .filter_map(|track| crate::fingerprint::reportable(&track.notes))
        .max_by_key(|found| found.notes)
}

/// The part, in the words the refusal above is written in.
///
/// ⚠ **Not `{part:?}`.** The other errors in this function use the debug form
/// because they are naming a *field* of a style — "has no Bass part authored" —
/// and this sentence is naming what the producer just pressed. "no further
/// unique Melody found" reads as a type name in a message that is otherwise
/// English.
fn part_word(part: Part) -> &'static str {
    match part {
        Part::Drums => "beat",
        Part::Melody => "melody",
        Part::Counter => "countermelody",
        Part::Bass => "bassline",
        Part::Chords => "progression",
    }
}

/// Build a whole arranged song for the UI's request.
///
/// Shares [`pattern`]'s front half — seed, model, mode, session overrides — so
/// a song is placed in the host's tempo and meter and honours the pinned mood
/// exactly as a single pattern does. What it does *not* share is `bars`: in a
/// song that is the **clip** length, and the structure decides how long the
/// song runs.
pub fn song(
    models: &dyn Models,
    args: &Request,
    host: &Host,
    auto_sync: bool,
    fresh: u64,
) -> Result<Song, String> {
    let seed = parse_seed(args.seed.as_deref(), fresh, "seed")?;
    // The mood is applied and not reported back, unlike a pattern's: a `Song`
    // has no `mood` field to carry it.
    let (model, _) = resolve_model(
        models,
        &args.style_id,
        args.base.as_deref(),
        args.mood.as_deref(),
        seed,
        &args.style_overrides,
    )?;

    let mut overrides = args.session.clone().unwrap_or_default();
    if let Some(bars) = args.bars {
        overrides.bars = Some(bars);
    }
    // ⛔ **Here too, and a rule installed at one door is a rule the next door
    // arrives without** — `song.ts` once never sent `complexity`, so Song Mode
    // arranged at the model's own reading while every four-bar loop beside it
    // answered the switch. A door nobody knocks on is the same defect as a door
    // that was never built.
    args.door.apply(&mut overrides);

    let ctx = host.session_for(&model, &overrides, seed, auto_sync);
    // ⛔ **A forced form does not move a single note (TASK-070).** The structure
    // is sampled on its own stream, so overriding it leaves every other stream
    // untouched — the same seed with a different form keeps the same beats,
    // which is what makes the picker a way to hear one arrangement's ideas in
    // another's shape rather than a second reroll button.
    crate::arrange::generate_shaped(&model, &ctx, seed, args.structure, &args.section_lengths)
        .map_err(|error| error.to_string())
}

// ── Guards ─────────────────────────────────────────────────────────────────
//
// ⛔ **Every one of these bounds an untrusted payload, and they moved here for
// FMM-X01 because a browser tab is a *worse* trust boundary than a webview, not
// a better one.** In the plugin a `Song` arrives from a page the plugin itself
// served; in a tab it can also arrive from a file the producer was sent, or
// from a devtools console. The rule these encode — refuse rather than clamp, so
// nobody is handed a `.mid` that is not their song — has to hold on whichever
// surface the bytes came in through, which means one copy and not two.

/// The longest song that will be exported, in bars.
///
/// Generous — an eight-minute record at 140 BPM is under 300 bars — so it never
/// binds on anything a producer arranged. It exists so a *file* cannot describe
/// a song whose length only makes sense as an attack.
const MAX_SONG_BARS: u32 = 4_096;

/// Refuse a song that names a clip it does not carry.
///
/// ⛔ **Every path that turns a `Song` into a file asks this**, and it was
/// written out at each of them until a third export arrived without it. A
/// dangling reference draws as an empty row and writes as *silence* — so the
/// producer gets a file that opens, imports, and is quietly missing a part,
/// with nothing anywhere saying why. `arrange` cannot produce one; a restored
/// project file or a hand-edited one can.
pub fn check_refs(song: &Song) -> Result<(), String> {
    let dangling = song.dangling_refs();
    if dangling.is_empty() {
        return Ok(());
    }
    Err(format!(
        "this song names {} pattern(s) it does not carry ({}) — exporting it \
         would write silence where they play",
        dangling.len(),
        dangling.join(", ")
    ))
}

/// Both refusals a song has to survive before its notes are written anywhere.
///
/// ⛔ **The pair, not one of them.** `export_stems` shipped making only the
/// second check, and the gap was not theoretical: a dangling reference draws as
/// an empty row and *writes as silence*, so the folder came back looking
/// complete with one part quietly empty. Anything that turns a `Song` into
/// bytes — the exports, and now the drag-out — goes through here so a third
/// caller cannot repeat that omission by forgetting a line.
pub fn check_song_for_export(song: &Song) -> Result<(), String> {
    check_refs(song)?;
    check_song(song)
}

/// The session document an export was asked to carry, as the bytes that go
/// inside the file (FMM-W01).
///
/// ⛔ **In `compose` beside the other guards, and for the same stated reason:**
/// a browser tab and a plugin both write exports, so a rule installed at one
/// door and missed at the next is this file's most-repeated failure. One
/// function, both surfaces.
///
/// ⚠ **What the engine can check, and what it cannot.** It can refuse anything
/// that is not a JSON object, anything empty, and anything over
/// [`crate::midi::MAX_SESSION_BLOB`]. It cannot check the *fields*, because what
/// a session contains belongs to `plugin/src/state.rs` and to the page — and the
/// document is written verbatim rather than through a struct precisely so a
/// field one surface has and the other does not survives the round trip.
pub fn session_blob_for_export(doc: Option<&serde_json::Value>) -> Option<Vec<u8>> {
    session_blob_merging(doc, None)
}

/// The same, with fields only the host side knows folded in (TASK-205).
///
/// ⛔⛔ **THE PAGE CANNOT AUTHOR THE SOUND CHOICES.** `sessionDocument` is built
/// from `SAVED_FIELDS`, and neither `partSounds` nor `oneShots` is in it — both
/// are owned by the plugin, deliberately, because the page has no message that
/// means *"there are no one-shots"*. So a blob built from the page's document
/// alone restored the artist, the seeds, the pins, the locks and the mutes, and
/// put the **default instrument** on every generator.
///
/// ⚠ **Merged here rather than at each door**, because there are three of them —
/// `song_smf`, `export_song` and `export_stems` — and this repo has recorded six
/// times what happens when a rule is installed at one and missed at the next.
///
/// ⚠ **`extra` wins on a key collision**, which cannot happen today and is the
/// right way round if it ever does: the side that owns a field should decide it.
pub fn session_blob_merging(
    doc: Option<&serde_json::Value>,
    extra: Option<&serde_json::Value>,
) -> Option<Vec<u8>> {
    let doc = doc?;
    let map = doc.as_object()?;
    if map.is_empty() {
        return None;
    }
    let merged = match extra.and_then(|extra| extra.as_object()) {
        None => doc.clone(),
        Some(extra) => {
            let mut merged = map.clone();
            for (key, value) in extra {
                merged.insert(key.clone(), value.clone());
            }
            serde_json::Value::Object(merged)
        }
    };
    let bytes = serde_json::to_vec(&merged).ok()?;
    (bytes.len() <= crate::midi::MAX_SESSION_BLOB).then_some(bytes)
}

/// The session document a `.mid` carries, or `None` for every way that can fail
/// (FMM-W01).
///
/// ⛔⛔ **A FILE SOMEBODY WAS SENT IS UNTRUSTED INPUT, AND THE REFUSAL IS WHOLE.**
/// `smf_read::session_blob` has already refused a wrong tag, an unknown version
/// and a declared length that disagrees with what arrived. This is the second
/// refusal: the document itself must be a JSON object, and **if it carries an
/// arrangement, that arrangement passes [`check_song_for_export`] — the same
/// bound a `Song` from the webview passes**. A blob whose song claims ten
/// thousand sections is refused here rather than handed to a timeline.
///
/// ▶ **Whole, never partial.** Half a session applied is a producer looking at
/// their own artist name over somebody else's pins with nothing on screen saying
/// which fields survived. One `None` is a file with no session in it, which is
/// what every other `.mid` in the world is and what the importer already draws.
///
/// ⚠ **The FIELDS are checked on the page**, in `put` — the applier, and the
/// applier on both surfaces, because a browser tab reads its own files in
/// TypeScript. What is here is what only this side can bound.
///
/// ⚠ **The document travels verbatim** rather than through a struct, so a field
/// the page has and a native session does not survives the round trip.
/// (`lockedParams` was one until 2026-11-11, when the plugin's session learned
/// it; the next one a page adds before the plugin does is carried the same way.)
pub fn session_in_file(bytes: &[u8]) -> Option<serde_json::Value> {
    session_document(&crate::smf_read::session_blob(bytes)?)
}

/// The same second refusal, over a blob that came out of **any** container.
///
/// ⛔⛔ **SPLIT OUT BECAUSE THE WAV ROAD WAS SKIPPING IT.** FMM-W02 put the same
/// document in a RIFF chunk, and `plugin/src/explorer.rs` read it back with an
/// `is_object()` check and nothing else — so a `.mid` carrying a song with ten
/// thousand sections was refused and a `.wav` carrying the identical document was
/// handed to the timeline. **Two containers, one document, one guard.** Found by
/// review, 2026-09-16.
///
/// ⛔ **Both note-bearing fields are bounded, not just `song`.** `patterns` is
/// the map of edited clips, and `put` in `src/state/session.ts` stores it and
/// marks every part in it edited — so a hostile `{"patterns":{"drums":42}}` used
/// to reach the piano roll and throw on the first render. [`check_patterns`] is
/// the bound that already exists for exactly these, at every other door.
///
/// ⚠ **A wrong *shape* is a refusal too**, not only a number out of range:
/// `Song::deserialize` and `Pattern::deserialize` failing is what catches a
/// field whose type is wrong, and the refusal is whole either way.
pub fn session_document(blob: &[u8]) -> Option<serde_json::Value> {
    let document: serde_json::Value = serde_json::from_slice(blob).ok()?;
    // ⚠ `?` carries the not-an-object case, so the shape is asked once.
    if document.as_object()?.is_empty() {
        return None;
    }
    match document.get("song") {
        None | Some(serde_json::Value::Null) => {}
        Some(song) => {
            let song = Song::deserialize(song).ok()?;
            check_song_for_export(&song).ok()?;
        }
    }
    match document.get("patterns") {
        None | Some(serde_json::Value::Null) => {}
        Some(patterns) => {
            let map = patterns.as_object()?;
            // ⚠ **An empty map is legitimate** — a session that has been edited
            // and then had every clip cleared — and `check_patterns` refuses an
            // empty slice with *"there is nothing generated to write"*, which is
            // the right answer at an export door and the wrong one here.
            if !map.is_empty() {
                let clips: Vec<Pattern> = map
                    .values()
                    .map(|clip| Pattern::deserialize(clip).ok())
                    .collect::<Option<_>>()?;
                check_patterns(&clips).ok()?;
            }
        }
    }
    Some(document)
}

/// Refuse a set of on-screen patterns whose numbers cannot describe real music.
///
/// ⛔ **Bounded before anything is rendered, for the reason [`check_song`]
/// exists**: a `Pattern` arrives as JSON from the webview, so its bar count and
/// its meter are whatever that JSON said, and rendering audio allocates a
/// buffer sized from both.
///
/// ⛔ **A cap on the COUNT as well as on each one.** `check_song` records that
/// "an axis-at-a-time bound cannot see what happens when the legal maxima are
/// combined", and the first cut of this reproduced only the bars half — the
/// caller then holds every rendered stem in memory at once, so the product is
/// what matters.
///
/// ⚠ **Shared by the export and the drag-out (TASK-063C), which is why it moved
/// out of `editor.rs`.** Both reach `stem_files` with patterns off the same
/// untrusted channel; a second copy of this check is how one of them quietly
/// stops making it.
pub fn check_patterns(patterns: &[Pattern]) -> Result<(), String> {
    if patterns.is_empty() {
        return Err("there is nothing generated to write".to_owned());
    }
    if patterns.len() > crate::pattern::PART_ORDER.len() {
        return Err(format!(
            "{} parts is more than a pattern has",
            patterns.len()
        ));
    }
    for pattern in patterns {
        // A meter of 0/0 divides the tick arithmetic by nothing and a huge
        // numerator multiplies the render length; both are the same class
        // `check_song` bounds for a song.
        if pattern.time_sig_num == 0 || pattern.time_sig_num > 32 {
            return Err("that meter is outside what can be written".to_owned());
        }
        if pattern.time_sig_den == 0 || !pattern.time_sig_den.is_power_of_two() {
            return Err("that meter is outside what can be written".to_owned());
        }
        if pattern.bars == 0 || pattern.bars > MAX_BARS {
            return Err(format!(
                "a pattern of {} bars is outside what can be written",
                pattern.bars
            ));
        }
    }
    Ok(())
}

/// Refuse a song whose numbers cannot describe real music.
///
/// ⛔ **Refusing rather than clamping, and that is the deliberate half.** A
/// clamp would silently export something other than what the file said, which
/// on this path means handing the producer a `.mid` that is not their song and
/// saying nothing. Every bound below is far outside anything the UI can produce,
/// so a song that trips one did not come from arranging.
pub fn check_song(song: &Song) -> Result<(), String> {
    if song.sections.len() > MAX_SECTIONS {
        return Err(format!(
            "this song has {} sections; the most that can be exported is \
             {MAX_SECTIONS}",
            song.sections.len()
        ));
    }
    // A denominator a MIDI file cannot express, or a numerator past the meters
    // the engine will generate, makes the tick arithmetic and the file's own
    // time-signature event disagree about how long a bar is.
    if !matches!(song.time_sig_den, 1 | 2 | 4 | 8 | 16 | 32) || song.time_sig_num == 0 {
        return Err(format!(
            "{}/{} is not a meter this can be written in",
            song.time_sig_num, song.time_sig_den
        ));
    }
    if u32::from(song.time_sig_num) > MAX_BEATS_PER_BAR {
        return Err(format!(
            "{} beats to the bar is past the {MAX_BEATS_PER_BAR} this can write",
            song.time_sig_num
        ));
    }

    for (index, section) in song.sections.iter().enumerate() {
        if section.bars == 0 || u32::from(section.bars) > MAX_SONG_BARS {
            return Err(format!(
                "section {index} is {} bars; sections run from 1 to \
                 {MAX_SONG_BARS}",
                section.bars
            ));
        }
        if section.start_bar > MAX_SONG_BARS {
            return Err(format!(
                "section {index} starts at bar {}, past the {MAX_SONG_BARS}-bar \
                 limit",
                section.start_bar
            ));
        }
    }

    for (id, pattern) in &song.patterns {
        if pattern.bars == 0 || u32::from(pattern.bars) > u32::from(MAX_BARS) {
            return Err(format!(
                "clip `{id}` is {} bars; a clip runs from 1 to {MAX_BARS}",
                pattern.bars
            ));
        }
    }

    // ⛔ **The two bounds that are on the *product*, and the reason the ones
    // above are not enough.** Every check so far reads one axis at a time, and
    // an axis-at-a-time bound cannot see what happens when the legal maxima are
    // combined:
    //
    // - **Notes.** A 1-bar clip holding 200,000 notes and one 4,096-bar section
    //   playing it passes every per-axis test — and then tiles to roughly 1.6
    //   billion events in a single `Vec`, which pins the thread the host draws
    //   its editor from until the process is killed. The counted loop stopped
    //   the *infinite* spin; it does not bound the work.
    // - **Ticks.** 32 beats to the bar over a `/1` denominator puts a bar at
    //   122,880 ticks, so a section starting at bar 4,096 lands at 503 million —
    //   past the 28 bits an SMF delta can hold. `midly` *masks* rather than
    //   refusing, so the export would succeed and place every marker and note in
    //   that section at a completely different bar than the arrangement showed.
    let ticks_per_bar = song.ticks_per_bar();
    let mut events: u64 = 0;
    for (index, section) in song.sections.iter().enumerate() {
        let end = u64::from(section.start_bar.saturating_add(u32::from(section.bars)))
            * u64::from(ticks_per_bar);
        if end > u64::from(MAX_TICK) {
            return Err(format!(
                "section {index} ends at tick {end}, past the {MAX_TICK} a MIDI \
                 file can address — the meter and the bar count are each legal \
                 but their product is not"
            ));
        }
        let repeats = u64::from(section.bars);
        for reference in section.patterns.values() {
            let notes = song
                .patterns
                .get(&reference.pattern_id)
                .map_or(0, |p| p.note_count());
            events = events.saturating_add(repeats.saturating_mul(notes as u64));
        }
    }
    if events > MAX_SONG_EVENTS {
        return Err(format!(
            "this song would write about {events} notes; the most that can be \
             exported is {MAX_SONG_EVENTS}"
        ));
    }

    Ok(())
}

/// The widest meter the export will write.
const MAX_BEATS_PER_BAR: u32 = 32;

/// Mirrors `engine::arrange`'s own cap, which is what generation can produce.
const MAX_SECTIONS: usize = 64;

/// The largest tick an SMF delta can address: `u28::MAX`.
///
/// ⛔ **`midly` masks a larger value rather than refusing it**, so this is the
/// only place that can catch it. Past this the file still parses and every event
/// in the offending section sits at the wrong bar.
const MAX_TICK: u32 = (1 << 28) - 1;

/// The most note events a song may write.
///
/// Roughly two orders of magnitude above anything the generators produce — a
/// dense 64-section song is a few tens of thousands — so it never binds on a
/// real arrangement. It exists because the *product* of legal per-axis maxima is
/// not itself legal.
const MAX_SONG_EVENTS: u64 = 2_000_000;

/// Which drum lanes a style actually writes, busiest first (TASK-140).
///
/// ⛔ **Busiest first, and the ORDER is the whole answer.** The page has eight
/// slots and a style may write fourteen lanes, so this has to say which eight
/// matter — and note count is the honest proxy for "what this beat is made of".
/// Kick, snare and hat sort to the top on their own; a shaker that appears twice
/// a bar does not displace them.
///
/// ⚠ **Twelve seeds**: enough that a probabilistic lane is not missed, few
/// enough that this stays a cheap call on the thread that asks — and both shells
/// ask on every style change.
///
/// ⚠ **Moved out of `plugin/src/bridge.rs` for FMM-X01.** The pads in a browser
/// tab have to describe the same beat as the pads in a DAW, and a second census
/// would rank them differently the first time a generator changed.
pub fn lane_census(model: &StyleModel) -> Vec<(String, usize)> {
    const SEEDS: u64 = 12;

    let mut ctx = SessionContext::from_model(model, &SessionOverrides::default(), 1);
    ctx.bars = 4;

    let mut counts: BTreeMap<crate::Lane, usize> = BTreeMap::new();
    for seed in 0..SEEDS {
        for track in crate::generators::drums::generate(model, &ctx, seed) {
            if !track.notes.is_empty() {
                *counts.entry(track.lane).or_default() += track.notes.len();
            }
        }
    }

    // ⚠ Named once per lane rather than once per track per seed.
    let mut ranked: Vec<(String, usize)> = counts
        .into_iter()
        .filter_map(|(lane, count)| {
            let name = serde_json::to_value(lane).ok()?;
            Some((name.as_str()?.to_owned(), count))
        })
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked
}

/// What the UI asks for when the producer re-rolls one section (TASK-067).
///
/// ⛔ **The third generation door, and it moved here with the other two**
/// (FMM-X01). See the module header.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RerollRequest {
    pub song: Song,
    pub index: usize,
    /// The style parameters the producer pinned for this session (FMM-M11).
    ///
    /// ⛔ **Dotted paths into the dataset's own shape**, e.g. `swing.amount`.
    /// Absent is the model as authored, which is what every project written
    /// before the inspector existed sends.
    #[serde(default)]
    pub style_overrides: BTreeMap<String, Value>,
    /// Absent means "pick one" — the same rule the seed box follows.
    #[serde(default)]
    pub seed: Option<String>,
    /// The parts the producer has locked. Empty re-rolls the section whole.
    #[serde(default)]
    pub locked: Vec<Part>,
    #[serde(default)]
    pub mood: Option<String>,
    /// The genre the record was generated over, or absent for the artist's own
    /// (TASK-158C).
    ///
    /// ⛔ **Sent by the page rather than read from the store**, exactly as the
    /// mood beside it is: a re-roll has to come from the *same resolved model*
    /// as the rest of the record, and the store is what is pinned **now**. The
    /// two are usually equal and the one time they are not is the one that
    /// matters — a producer who changes the chip and then re-rolls a verse would
    /// otherwise get one section over a different foundation from every other,
    /// reproducibly, so it would read as deliberate.
    #[serde(default)]
    pub base: Option<String>,
    /// The pins the producer set. Only `swing` and `half_time` are read —
    /// every other session value is carried by the `Song` itself.
    #[serde(default)]
    pub session: Option<SessionOverrides>,
    /// ⛔ **The same five door fields as [`Request::door`], and the same
    /// struct**: this is the fourth door, and a re-rolled section that ignored
    /// the producer's complexity, lanes, chords or knobs would come back
    /// different from every other section of the record.
    #[serde(flatten)]
    pub door: DoorFields,
}

/// Re-roll one section, in the song's own key, tempo and meter.
///
/// ⛔ **The context is built from the `Song`, not from the host or the session
/// chips.** Every other section was written in the key and tempo stored on the
/// song; deriving this one from the current session instead would put a single
/// verse in a different key from the record around it — in tune with nothing,
/// and reproducible, so it would look deliberate.
pub fn reroll_section(
    models: &dyn Models,
    args: RerollRequest,
    host: &Host,
    fresh: u64,
) -> Result<Song, String> {
    // The same trust boundary `song_smf` documents: a `Song` arrives here as
    // JSON from the webview, and re-rolling clones it and generates against its
    // numbers. Deserializing proves the shape and nothing about the values.
    check_song(&args.song)?;

    let seed = parse_seed(args.seed.as_deref(), fresh, "seed")?;

    // ⛔ **On "Any" the mode is re-picked from the *song's* seed, not skipped.**
    // `generate_song` resolves an absent mood with `modes::pick(model, seed)`,
    // so an "Any" song is built entirely under whichever mode that landed on —
    // and a mode deep-merges melody register, density, contour, harmonic rhythm
    // and the session tempo. Applying nothing here meant a re-rolled section
    // came back from the *un-retuned* model: one verse in a different register
    // and density from every other verse, reproducibly, so it read as
    // deliberate. Picking from the **song's** seed rather than the re-roll's is
    // what keeps it the same mode as the record.
    let (model, _) = resolve_model(
        models,
        &args.song.artist_id,
        args.base.as_deref(),
        args.mood.as_deref(),
        args.song.seed,
        &args.style_overrides,
    )?;

    // The clip length this section already plays at. A re-roll varies the notes;
    // it does not resize the clip, and taking `bars` from the session chips
    // would make a re-rolled 4-bar loop come back 8 bars long.
    let bars = args
        .song
        .sections
        .get(args.index)
        .and_then(|section| section.patterns.values().next())
        .and_then(|reference| args.song.pattern(reference))
        .map(|pattern| pattern.bars);

    let mut overrides = SessionOverrides {
        bpm: Some(args.song.bpm),
        key_root: Some(args.song.key_root),
        scale: Some(args.song.scale),
        time_sig_num: Some(args.song.time_sig_num),
        time_sig_den: Some(args.song.time_sig_den),
        bars,
        // ⛔ **From the producer's pins, not from nothing.** These two are the
        // only session values a `Song` does not carry, and assuming they were
        // never pinned was wrong: `generate_song` takes `overrides` straight
        // from the page's `pins`, which includes `swing` — so a song generated
        // at a pinned 0.62 came back re-rolled at the model's authored 0.54, and
        // the re-rolled section's hats sat ~17 ms ahead of every other
        // section's, reproducibly, so it read as deliberate. That is the same
        // failure this function's own doc comment exists to prevent for the key
        // and the tempo, one field over.
        //
        // Absent still means "the artist chooses", which is what `SessionPins`
        // uses absence for everywhere else.
        swing: args.session.as_ref().and_then(|s| s.swing),
        half_time: args.session.as_ref().and_then(|s| s.half_time),
        // ⛔ **Carried for exactly the reason `swing` above it is** (TASK-125): a
        // re-rolled section must come back at the reading the producer asked
        // for, or one section of the arrangement is plainer than the rest and
        // nothing on screen says why.
        // ⛔ **The door fields, for exactly the reason `swing` above is**: a
        // re-rolled section must come back at the reading, the instruments, the
        // chords and the knobs the rest of the record has, or one section is
        // different and nothing on screen says why. Filled by `apply` below.
        ..SessionOverrides::default()
    };
    args.door.apply(&mut overrides);

    // ⛔ `auto_sync` is **false**, and it is not a shortcut. Every field the
    // host could contribute is pinned above from the song itself, so the flag
    // cannot change the answer — passing the session's value would imply the
    // host still has a say in what key this section comes back in, and it does
    // not.
    let ctx = host.session_for(&model, &overrides, seed, false);

    crate::arrange::reroll_section(&model, &ctx, args.song, args.index, seed, &args.locked)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod host_meter {
    use super::*;

    fn bare() -> StyleModel {
        StyleModel {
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
        }
    }

    fn meter(host: Host, user: SessionOverrides) -> (u8, u8) {
        let ctx = host.session_for(&bare(), &user, 1, true);
        (ctx.time_sig_num, ctx.time_sig_den)
    }

    struct One(StyleModel);
    impl Models for One {
        fn model_over(&self, _: &str, _: Option<&str>) -> Result<StyleModel, String> {
            Ok(self.0.clone())
        }
    }

    /// ⛔ **A second Generate on the Chords tab is another progression** (Mike,
    /// 2026-11-15: *"give Chords its own seed, like the drums"*). The chords
    /// took the record's seed, so a press with the first in its history was
    /// refused after one try: *"no further unique progression"*.
    #[test]
    fn a_second_chords_press_draws_another_progression_and_the_parts_follow_it() {
        let mut model = bare();
        model.blocks.insert(
            "chords".into(),
            serde_json::json!({
                "progressionFamilies": [
                    { "roman": ["i", "VI", "III", "VII"], "weight": 1 },
                    { "roman": ["i", "iv", "v", "i"], "weight": 1 },
                    { "roman": ["i", "VII", "VI", "VII"], "weight": 1 }
                ],
                "harmonicRhythm": "1_per_bar"
            }),
        );
        model.blocks.insert(
            "melody".into(),
            serde_json::json!({ "register": [60, 84], "densityPerBar": [2, 8] }),
        );
        let models = One(model);
        let ask = Request {
            style_id: "x".into(),
            part: Some(Part::Chords),
            song_seed: Some("5".into()),
            ..Request::default()
        };
        let first = pattern(&models, &ask, &Host::default(), false, 1).expect("builds");
        let again = Request {
            seen: vec![first.skeleton.to_string()],
            ..ask.clone()
        };
        let second = pattern(&models, &again, &Host::default(), false, 2)
            .expect("a second press is another progression, not a refusal");
        assert_ne!(second.skeleton, first.skeleton);
        assert_ne!(second.pattern.lanes, first.pattern.lanes);
        assert_eq!(
            second.pattern.song_seed, first.pattern.song_seed,
            "the same record"
        );

        // ⛔ And a melody made after it is written against the chords on screen:
        // its reply names the second progression's plan, not the record's.
        let melody = Request {
            part: Some(Part::Melody),
            chords_seed: Some(second.pattern.seed.to_string()),
            ..ask.clone()
        };
        let written = pattern(&models, &melody, &Host::default(), false, 3).expect("builds");
        assert_eq!(written.chords, second.chords);
        // ⚠ With no chords take on screen it is the record's own, as before: the
        // progression a Chords press at the record's own seed gives.
        let unaware = Request {
            part: Some(Part::Melody),
            ..ask.clone()
        };
        let record = pattern(&models, &unaware, &Host::default(), false, 3).expect("builds");
        let own = Request {
            seed: Some("5".into()),
            ..ask
        };
        let own = pattern(&models, &own, &Host::default(), false, 4).expect("builds");
        assert_eq!(record.chords, own.chords);
        // ⛔ Since the fixed rules — the owner's "Fixed rules, musical moods", 2026-12-06 (Mixed In Key US 11,640,815 B2): a style now writes nearly the same notes for every seed; he was told this cost before he chose — a reroll may give the same progression for this style,
        // so the two are no longer asserted to differ; the follow rules above still hold.
    }

    /// ⛔ **On "Any", the take on screen is followed in the mood it was made in**
    /// (found by the app leg, 2026-11-15). The record picks the mood there, so a
    /// take made on "Any" carries the record's pick, and the page, which cannot
    /// know that pick, compared it with its own empty mood and sent no seed: a
    /// melody made after a Chords reroll followed the record's own progression.
    /// The page now sends the take's mood beside its seed; the engine keeps the
    /// seed where that mood is the one this request resolves to, and only there.
    #[test]
    fn a_take_on_screen_is_followed_on_any_in_the_mood_it_was_made_in() {
        let mut model = bare();
        model.blocks.insert(
            "modes".into(),
            serde_json::json!([
                { "name": "bright", "weight": 1 },
                { "name": "minor-key", "weight": 1 }
            ]),
        );
        model.blocks.insert(
            "chords".into(),
            serde_json::json!({
                "progressionFamilies": [
                    { "roman": ["i", "VI", "III", "VII"], "weight": 1 },
                    { "roman": ["i", "iv", "v", "i"], "weight": 1 },
                    { "roman": ["i", "VII", "VI", "VII"], "weight": 1 }
                ],
                "harmonicRhythm": "1_per_bar"
            }),
        );
        model.blocks.insert(
            "melody".into(),
            serde_json::json!({ "register": [60, 84], "densityPerBar": [2, 8] }),
        );
        let models = One(model);
        // On "Any": no mood asked, so the record picks one.
        let ask = Request {
            style_id: "x".into(),
            part: Some(Part::Chords),
            song_seed: Some("5".into()),
            ..Request::default()
        };
        let first = pattern(&models, &ask, &Host::default(), false, 1).expect("builds");
        let again = Request {
            seen: vec![first.skeleton.to_string()],
            ..ask.clone()
        };
        let second = pattern(&models, &again, &Host::default(), false, 2).expect("builds");
        let picked = second
            .pattern
            .mood
            .clone()
            .expect("the record picked a mood");
        let other = if picked == "bright" {
            "minor-key"
        } else {
            "bright"
        };
        let melody = |mood: &str| Request {
            part: Some(Part::Melody),
            chords_seed: Some(second.pattern.seed.to_string()),
            chords_mood: Some(mood.to_owned()),
            ..ask.clone()
        };
        let own = pattern(
            &models,
            &Request {
                part: Some(Part::Melody),
                ..ask.clone()
            },
            &Host::default(),
            false,
            3,
        )
        .expect("builds");

        // In the mood the record picked: the take on screen.
        let written =
            pattern(&models, &melody(&picked), &Host::default(), false, 3).expect("builds");
        assert_eq!(written.chords, second.chords);
        // In another: that seed would rebuild chords nobody hears, so the
        // record's own, as with no seed at all.
        let elsewhere =
            pattern(&models, &melody(other), &Host::default(), false, 3).expect("builds");
        assert_eq!(elsewhere.chords, own.chords);
        // ⛔ Since the fixed rules — the owner's "Fixed rules, musical moods", 2026-12-06 (Mixed In Key US 11,640,815 B2): a style now writes nearly the same notes for every seed; he was told this cost before he chose — a reroll may give the same progression for this style,
        // so the two are no longer asserted to differ; the follow rules above still hold.
    }

    #[test]
    fn a_host_meter_the_writer_cannot_express_falls_back_to_common_time() {
        // ⛔ It used to be written onto the context after validation, so 5/3
        // produced a take `check_patterns` refused to play or export.
        let host = Host {
            tempo: None,
            time_sig_num: 5,
            time_sig_den: 3,
            ..Host::default()
        };
        assert_eq!(meter(host, SessionOverrides::default()), (4, 4));
        let huge = Host {
            tempo: None,
            time_sig_num: 32,
            time_sig_den: 1,
            ..Host::default()
        };
        assert_eq!(meter(huge, SessionOverrides::default()), (4, 4));
    }

    #[test]
    fn a_legal_host_meter_is_kept_and_the_producers_own_wins_over_it() {
        let host = Host {
            tempo: None,
            time_sig_num: 7,
            time_sig_den: 8,
            ..Host::default()
        };
        assert_eq!(meter(host.clone(), SessionOverrides::default()), (7, 8));
        let user = SessionOverrides {
            time_sig_num: Some(6),
            time_sig_den: Some(8),
            ..SessionOverrides::default()
        };
        assert_eq!(meter(host, user), (6, 8));
    }
}
