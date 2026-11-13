//! ⛔⛔ **THE MAKING STEPS' STARTS, BAKED ONCE** (TASK-401A; the owner, 2026-11-04:
//! *baked once, shipped as MIDI*).
//!
//! Freally Handscore's lessons open a making step on a song or a loop generated on the
//! spot by Freally MIDI Master's engine: `start = { style, seed, song = true }` for the
//! Song view's tools, `{ style, seed, bars = 8 }` for the Mixer's loop. Wavelyne builds
//! in no generator, so every start the Day files ask for is generated here, once, at the
//! workspace's shared tag, and written as the file MIDI Master's own Song Mode drag
//! writes: a type-1 SMF from [`engine::midi::song_to_smf_with_carriers`], a conductor
//! track (tempo, metre, key, a marker per section) and one track per part, each part's
//! track carrying its sound in MIDI Master's preset carrier. Wavelyne's existing drop
//! path (`wavelyne-app`'s `drop` and `smf_import`) lands such a file whole, its parts on
//! their sounds.
//!
//! # ⛔ How a start is realized: Handscore's rules, at `shared-v28`
//!
//! - **What a step asks for is decided by its tool, as Handscore's `lessons_make_start`
//!   decided it** (`plugin/src/bridge/lesson_mode.rs`, `7949472`): the Song view's tools
//!   (`song`, `lyrics`, `flow`) always open the style's **whole song** at the seed, whatever
//!   the start's `song` or `bars` say; the `mixer` opens the style's **loop**, `bars` long
//!   (8 when unsaid). ⚠ Four Rap & Flow Days (176–179) give a `flow` step `bars = 8`: they
//!   open a whole song, as they did in Handscore. A `chart` step's Nashville chart is of the
//!   same whole song (`lessons_chart` called the same `example_song`), so its song is baked
//!   too, in the same namespace.
//! - **A song** is `engine::compose::song` exactly as Handscore's `song::generate` called
//!   it: the style as authored (no base, no mood, no complexity, no form), the seed pinned,
//!   no host tempo, common time, auto-sync off. It is MIDI Master's own Song Mode door, so
//!   the file is the song MIDI Master would build at that seed.
//! - **A loop** is Handscore's `generate::four` at the engine level: the Counter at
//!   `derive_seed(seed, "handscore/counter")`, whose upstream carries the Chords and the
//!   Melody at the song seed; the Bass at `derive_seed(seed, "handscore/bass")` — or, where
//!   the style's 808 is its bassline (asked of the model in the mode the record plays in),
//!   the Drums at that take, the 808 in them; otherwise the Drums at the song seed. A part
//!   the style authors nothing for takes Handscore's fallbacks: the part as one of the
//!   style's related genres writes it against the same harmony and shape, else (the Bass
//!   only) one note per chord on its root in octave 2. Each part is the pattern
//!   `compose::pattern` wrote — MIDI Master's per-part door — laid out as a song of one
//!   section (a Verse) as long as the loop.
//! - **The sounds** are MIDI Master's for the style (`style_sound::sounds_for`, what its
//!   *style sounds* load beside the style), each carried as `{"library", "preset"}` with the
//!   library tag, and only where the address is a factory preset this library builds — the
//!   rule of MIDI Master's `reference::carriers_in`. The Drums carry none (MIDI Master
//!   carries a drum sound only for a cloned kit), and no session blob is written (that is
//!   MIDI Master's own reopen state, which Wavelyne's drop never reads).
//!
//! # ⚠ Where this differs from what Handscore played
//!
//! - **The engine and its dataset are the workspace's tag's**, not `shared-v19`'s
//!   (Handscore's pin): the same seed can write other notes where the engine or a style
//!   moved between. ⚠ The files on disk were baked at `shared-v27`. A bake at `shared-v28`
//!   (2026-11-12) wrote other chords, melody, counter and bass notes in 97 of the 271 starts
//!   (the engine's changes between the tags, by every sign `c8616357`, a progression read
//!   in its own kind of key: no drum part and no conductor moved), so it was held for the
//!   owner rather than kept with the tag move.
//! - **A loop is the engine's patterns, not Handscore's stage.** Handscore folded every note
//!   onto the piano's 88 keys, cut notes at the loop's end, filled a part's silent bars by
//!   repeating its own phrase, voiced the loop for two hands, and redrew a part its melody
//!   check (`matching::check`) locked. Those shaped a loop for a piano stage and a learner's
//!   two hands; a mixing lesson in a DAW plays the parts on their instruments, so the files
//!   hold what MIDI Master's generators wrote.
//! - **The sounds are the style's**, not the learner's stage instruments: Handscore played
//!   every part on its own stage assignment (a piano, a guitar, the bass) at the style's
//!   genre.
//!
//! ⛔ **Deterministic**: every seed is pinned, the dataset is read in path order, nothing
//! reads a clock, and the files and `index.json` are assembled in name order whatever order
//! the threads finish in. `--check` bakes everything again and compares byte for byte.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use engine::compose::{self, Host, Models};
use engine::context::SessionOverrides;
use engine::dataset::{files, modes, LoadedDataset};
use engine::generators::bass::eight_o_eight_is_the_bass;
use engine::generators::chords::ChordEvent;
use engine::pattern::{Generated, Lane, LaneTrack, Note, Part, Pattern, PatternRef, Section};
use engine::pattern::{SectionKind, Song, PPQ};
use engine::rng::derive_seed;
use engine::StyleModel;
use serde::Serialize;
use sha2::{Digest, Sha256};

/// ⛔ **The shared tag this bake runs at**: the one this crate's manifest pins `engine` and
/// `freally-library` to, which must be the workspace's ([`workspace_tag`] checks).
pub const TAG: &str = "shared-v28";

/// The repository cargo checks the shared crates out of.
const SHARED_GIT: &str = "git+https://github.com/MikesRuthless12/freally-midi-master";

/// What `index.json` says made it.
pub const MADE_BY: &str = "tools/bake-starts";

/// The format of `index.json`, raised when a reader would misread the next one.
pub const INDEX_FORMAT: u32 = 1;

/// The loop length a mixer step opens when its start says none (Handscore's `unwrap_or(8)`).
const DEFAULT_LOOP_BARS: u8 = 8;

/// The loop lengths a Day may ask for (Handscore's `Start::bars`: 4, 8 or 16).
const LOOP_BARS: [u8; 3] = [4, 8, 16];

/// The engine's own refusal for a part a style authors nothing for (`compose::pattern`).
const NOTHING_TO_GENERATE: &str = "nothing to generate";

// ─────────────────────────────────────────────────────────────────────────────
// What the Days ask for

/// A start, as realized: the style's whole song, or its loop of so many bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Shape {
    /// The style's whole song at the seed (`compose::song`).
    Song,
    /// The style's loop at the seed, this many bars long (`compose::pattern`, part by part).
    Loop(u8),
}

/// One file to bake: a style, a seed and what it opens.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Start {
    pub style: String,
    pub seed: u64,
    pub shape: Shape,
}

impl Start {
    /// `<style>-<seed>-<song|bars4|bars8|bars16>`, the file's name without `.mid`.
    #[must_use]
    pub fn stem(&self) -> String {
        match self.shape {
            Shape::Song => format!("{}-{}-song", self.style, self.seed),
            Shape::Loop(bars) => format!("{}-{}-bars{bars}", self.style, self.seed),
        }
    }

    /// The file's name.
    #[must_use]
    pub fn file_name(&self) -> String {
        format!("{}.mid", self.stem())
    }
}

/// ⛔ **What a step's start opens, decided by its tool** (Handscore's `lessons_make_start`):
/// the Song view's three tools open the whole song, whatever `song` and `bars` say; the
/// mixer opens the loop, `bars` long (8 when unsaid).
///
/// # Errors
/// A tool that opens no start, a style id that cannot be a file name, a seed that is not a
/// whole number, or a loop length Handscore never offered.
pub fn realized(tool: &str, start: &toml::Table) -> Result<Start, String> {
    let style = start
        .get("style")
        .and_then(toml::Value::as_str)
        .ok_or("a start with no style")?;
    if style.is_empty()
        || !style
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(format!("the style id {style:?} cannot name a file"));
    }
    let seed = start
        .get("seed")
        .and_then(toml::Value::as_integer)
        .and_then(|seed| u64::try_from(seed).ok())
        .ok_or_else(|| format!("{style}: a start's seed is a whole number"))?;
    let shape = match tool {
        "song" | "lyrics" | "flow" => Shape::Song,
        "mixer" => {
            let bars = match start.get("bars") {
                None => DEFAULT_LOOP_BARS,
                Some(value) => value
                    .as_integer()
                    .and_then(|bars| u8::try_from(bars).ok())
                    .filter(|bars| LOOP_BARS.contains(bars))
                    .ok_or_else(|| format!("{style}: a loop is 4, 8 or 16 bars, not {value}"))?,
            };
            Shape::Loop(bars)
        }
        other => return Err(format!("a `{other}` step opens no start")),
    };
    Ok(Start {
        style: style.to_owned(),
        seed,
        shape,
    })
}

/// A chart step's song (Handscore's `lessons_chart`: the same `example_song`).
///
/// # Errors
/// As [`realized`].
pub fn chart(step: &toml::Table) -> Result<Start, String> {
    realized("song", step)
}

/// ⛔ **Every start the Day files under `days` ask for**, each with the steps that ask for
/// it (`<course>/<section>/day-NNN.toml#<step>`), read in path order.
///
/// # Errors
/// A Day that does not read, or a start [`realized`] refuses.
pub fn starts_in(days: &Path) -> Result<BTreeMap<Start, Vec<String>>, String> {
    let mut found: BTreeMap<Start, Vec<String>> = BTreeMap::new();
    for path in day_files(days)? {
        let name = path
            .strip_prefix(days)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{name}: {e}"))?;
        let day: toml::Table = toml::from_str(&text).map_err(|e| format!("{name}: {e}"))?;
        let steps = day.get("step").and_then(toml::Value::as_array);
        for (at, step) in steps.into_iter().flatten().enumerate() {
            let Some(step) = step.as_table() else {
                continue;
            };
            let kind = step.get("kind").and_then(toml::Value::as_str);
            let start = match kind {
                Some("make") => match step.get("start").and_then(toml::Value::as_table) {
                    Some(start) => {
                        let tool = step
                            .get("tool")
                            .and_then(toml::Value::as_str)
                            .ok_or_else(|| format!("{name}: a making step with no tool"))?;
                        realized(tool, start).map_err(|e| format!("{name}: {e}"))?
                    }
                    None => continue,
                },
                Some("chart") => chart(step).map_err(|e| format!("{name}: {e}"))?,
                _ => continue,
            };
            let id = step
                .get("id")
                .and_then(toml::Value::as_str)
                .map_or_else(|| format!("step {}", at + 1), str::to_owned);
            found.entry(start).or_default().push(format!("{name}#{id}"));
        }
    }
    if found.is_empty() {
        return Err(format!("no Day under {} asks for a start", days.display()));
    }
    Ok(found)
}

/// Every `day-*.toml` under `root`, in path order.
fn day_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("day-") && n.ends_with(".toml"))
            {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

// ─────────────────────────────────────────────────────────────────────────────
// The engine and its dataset, at the tag

/// Where cargo checked the shared crates out, and at which commit.
#[derive(Clone, Debug)]
pub struct Checkout {
    /// The repository's root at the tag: `engine/`, `library/` and `data/` beneath it.
    pub root: PathBuf,
    /// The commit the tag names.
    pub commit: String,
}

/// ⛔ **The checkout this binary's `engine` was compiled from**, found through
/// `cargo metadata` over this crate's own manifest and lock: its `data/` is the style
/// dataset at the very commit whose generators run here.
///
/// # Errors
/// When cargo cannot answer, or `engine` is not at [`TAG`].
pub fn checkout() -> Result<Checkout, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let out = std::process::Command::new(cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--locked",
            "--manifest-path",
        ])
        .arg(&manifest)
        .output()
        .map_err(|e| format!("cargo metadata did not run: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let metadata: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata: {e}"))?;
    let want = format!("{SHARED_GIT}?tag={TAG}#");
    let engine = metadata["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"] == "engine")
        .ok_or("cargo metadata lists no `engine`")?;
    let source = engine["source"].as_str().unwrap_or_default();
    let commit = source
        .strip_prefix(&want)
        .ok_or_else(|| format!("`engine` comes from {source}, not {TAG}"))?;
    let root = engine["manifest_path"]
        .as_str()
        .map(Path::new)
        .and_then(Path::parent)
        .and_then(Path::parent)
        .ok_or("`engine`'s manifest has no checkout above it")?;
    Ok(Checkout {
        root: root.to_path_buf(),
        commit: commit.to_owned(),
    })
}

/// ⛔ **The workspace's shared tag**, read off the root manifest's `engine` line: a bake at
/// another tag than the app's would carry presets the app's library may not build.
///
/// # Errors
/// When the manifest does not read or names no tag for `engine`.
pub fn workspace_tag(root_manifest: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(root_manifest)
        .map_err(|e| format!("{}: {e}", root_manifest.display()))?;
    text.lines()
        .find(|line| line.starts_with("engine = {"))
        .and_then(|line| line.split("tag = \"").nth(1))
        .and_then(|rest| rest.split('"').next())
        .map(str::to_owned)
        .ok_or_else(|| format!("{} names no tag for `engine`", root_manifest.display()))
}

/// MIDI Master's style dataset, loaded by the engine's own loader, as the generators read
/// it.
pub struct Dataset {
    loaded: LoadedDataset,
}

impl Dataset {
    /// The dataset in `data` (a checkout's `data/`), through `engine::dataset::files`: the
    /// loader MIDI Master's `datasetc` and its app use, the same file rule and the same
    /// path order.
    ///
    /// # Errors
    /// When the folder cannot be read or holds no model.
    pub fn load(data: &Path) -> Result<Self, String> {
        let loaded = files::load_dir(TAG, data).map_err(|e| e.to_string())?;
        if loaded.models.is_empty() {
            return Err(format!("{} holds no style model", data.display()));
        }
        Ok(Self { loaded })
    }

    /// A resolved model by id, as authored.
    ///
    /// # Errors
    /// When the dataset has no such model.
    pub fn model(&self, id: &str) -> Result<StyleModel, String> {
        self.model_over(id, None)
    }
}

/// Handscore's `Roster` and MIDI Master's `dataset::model_over`, line for line.
impl Models for Dataset {
    fn model_over(&self, id: &str, base: Option<&str>) -> Result<StyleModel, String> {
        let Some(base) = base else {
            return self
                .loaded
                .models
                .get(id)
                .cloned()
                .ok_or_else(|| format!("no style model with id `{id}`"));
        };
        if self.loaded.registry.raw(id).is_none() {
            return Err(format!("no style model with id `{id}`"));
        }
        if self.loaded.registry.raw(base).is_none() {
            return Err(format!("no genre with id `{base}`"));
        }
        self.loaded
            .registry
            .resolve_over(id, Some(base))
            .map_err(|error| format!("`{id}` does not resolve over `{base}`: {error}"))
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Baking

/// One start, baked.
pub struct Baked {
    /// The `.mid`, as MIDI Master's Song Mode drag writes it.
    pub bytes: Vec<u8>,
    /// The song it was written from.
    pub song: Song,
    /// Each part's carried preset address.
    pub sounds: BTreeMap<Part, String>,
    /// The fallbacks a loop's parts took, said in words (empty for most).
    pub fallbacks: Vec<String>,
}

/// ⛔ **Bake one start** at [`TAG`]: generate it, check it as MIDI Master's export checks a
/// song, and write it with each part's sound.
///
/// # Errors
/// When the style is not in the dataset, the engine refuses, or the song fails the export
/// checks.
pub fn bake(models: &Dataset, start: &Start) -> Result<Baked, String> {
    let model = models.model(&start.style)?;
    let (song, fallbacks) = match start.shape {
        Shape::Song => (whole_song(models, start)?, Vec::new()),
        Shape::Loop(bars) => Record::new(models, start, u16::from(bars)).four()?,
    };
    compose::check_song(&song)?;
    compose::check_refs(&song)?;
    compose::check_song_for_export(&song)?;
    let sounds = sounds_of(&model);
    let carriers: BTreeMap<Part, String> = sounds
        .iter()
        .map(|(part, address)| (*part, carrier_json(address)))
        .collect();
    let bytes = engine::midi::song_to_smf_with_carriers(&song, None, &carriers);
    Ok(Baked {
        bytes,
        song,
        sounds,
        fallbacks,
    })
}

/// A style's whole song at the seed: Handscore's `song::generate` with nothing pinned but
/// the seed, which is `compose::song` — MIDI Master's Song Mode door.
fn whole_song(models: &Dataset, start: &Start) -> Result<Song, String> {
    compose::song(
        models,
        &compose::Request {
            style_id: start.style.clone(),
            session: Some(SessionOverrides::default()),
            seed: Some(start.seed.to_string()),
            ..compose::Request::default()
        },
        &Host::default(),
        false,
        start.seed,
    )
}

/// ⛔ **The style's sounds, as MIDI Master loads them beside the style**
/// (`style_sound::sounds_for`), each part's address kept only when this library builds it
/// (`reference::carriers_in`'s rule for a factory address).
fn sounds_of(model: &StyleModel) -> BTreeMap<Part, String> {
    freally_library::presets::style_sound::sounds_for(model)
        .into_iter()
        .filter(|(_, address)| freally_library::library::parse_id(address).is_some())
        .filter_map(|(name, address)| part_named(name).map(|part| (part, address)))
        .collect()
}

/// The part a sound's name means (MIDI Master's `shared::part_of`).
fn part_named(name: &str) -> Option<Part> {
    match name {
        "melody" => Some(Part::Melody),
        "counter" => Some(Part::Counter),
        "bass" => Some(Part::Bass),
        "chords" => Some(Part::Chords),
        _ => None,
    }
}

/// A part's carrier JSON, `{"library": "<tag>", "preset": "<address>"}`: the keys in the
/// order MIDI Master's `serde_json::json!` writes them (sorted; its build has no
/// `preserve_order`), whatever this build's features.
fn carrier_json(address: &str) -> String {
    let carrier = BTreeMap::from([("library", TAG), ("preset", address)]);
    serde_json::to_string(&carrier).unwrap_or_default()
}

/// The lane a melodic part's notes are on.
fn lane_of(part: Part) -> Option<Lane> {
    match part {
        Part::Chords => Some(Lane::Chords),
        Part::Melody => Some(Lane::Melody),
        Part::Counter => Some(Lane::Counter),
        Part::Bass => Some(Lane::Bass),
        Part::Drums => None,
    }
}

/// The part as a word, for ids and messages.
fn word(part: Part) -> &'static str {
    match part {
        Part::Drums => "drums",
        Part::Chords => "chords",
        Part::Melody => "melody",
        Part::Counter => "counter",
        Part::Bass => "bass",
    }
}

/// The record's shape (Handscore's `generate::Shape`): what two takes must share to be one
/// record.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shaped {
    bpm: f32,
    time_sig: (u8, u8),
    key_root: u8,
    scale: engine::pattern::Scale,
    bars: u16,
}

impl Shaped {
    fn of(p: &Pattern) -> Self {
        Self {
            bpm: p.bpm,
            time_sig: (p.time_sig_num, p.time_sig_den),
            key_root: p.key_root % 12,
            scale: p.scale,
            bars: p.bars,
        }
    }

    fn loop_ticks(&self) -> u32 {
        engine::pattern::ticks_per_bar_of(self.time_sig.0, self.time_sig.1)
            .saturating_mul(u32::from(self.bars))
    }
}

/// Whether `pattern` sounds inside the loop: on its part's lane, or (the drums) anywhere.
fn sounds(pattern: &Pattern, loop_ticks: u32) -> bool {
    let lane = lane_of(pattern.part);
    pattern
        .lanes
        .iter()
        .filter(|track| lane.is_none_or(|lane| track.lane == lane))
        .flat_map(|track| &track.notes)
        .any(|n| n.start_tick < loop_ticks && n.len_ticks > 0)
}

/// One part of the loop, as Handscore's `generate::make` found it.
struct Made {
    /// The part's pattern, or `None` when it is silent (or, the Bass, plays in the 808).
    pattern: Option<Pattern>,
    /// What gives the record its shape: the part itself, or the chords at the song seed.
    shape: Pattern,
    /// The other parts this call wrote at the song seed (a Counter's chords and melody).
    upstream: Vec<Pattern>,
    /// The drums a bassline on the 808 came from: the loop's Drums part too.
    drums: Option<Pattern>,
    /// A fallback taken, in words.
    fallback: Option<String>,
}

/// A loop being made: the style, the record's seed and its length.
struct Record<'a> {
    models: &'a Dataset,
    start: &'a Start,
    bars: u16,
}

impl<'a> Record<'a> {
    fn new(models: &'a Dataset, start: &'a Start, bars: u16) -> Self {
        Self {
            models,
            start,
            bars,
        }
    }

    /// `compose::pattern` for `part` at `take`, in the record `start.seed`, over `base`:
    /// Handscore's `generate::run`, every seed pinned.
    fn run(&self, base: Option<&str>, part: Part, take: u64) -> Result<Generated, String> {
        compose::pattern(
            self.models,
            &compose::Request {
                style_id: self.start.style.clone(),
                base: base.map(str::to_owned),
                part: Some(part),
                session: Some(SessionOverrides::default()),
                bars: Some(self.bars),
                seed: Some(take.to_string()),
                song_seed: Some(self.start.seed.to_string()),
                ..compose::Request::default()
            },
            &Host::default(),
            false,
            take,
        )
    }

    /// Whether the record's 808 is its bassline, asked of the model in the mode the record
    /// plays in (Handscore's `is_808_bass`).
    fn is_808_bass(&self) -> Result<bool, String> {
        let model = self.models.model(&self.start.style)?;
        let model = match modes::pick(&model, self.start.seed) {
            Some(name) => modes::apply(&model, &name)?,
            None => model,
        };
        Ok(eight_o_eight_is_the_bass(&model))
    }

    /// One part at `take` (Handscore's `generate::make`).
    fn make(&self, part: Part, take: u64) -> Result<Made, String> {
        if part == Part::Bass && self.is_808_bass()? {
            // ⛔ The record's 808 is its bassline: the drums at the bass's take, the 808 in
            // them — where MIDI Master's own song plays it.
            let generated = self.run(None, Part::Drums, take)?;
            return Ok(Made {
                pattern: None,
                shape: generated.pattern.clone(),
                upstream: Vec::new(),
                drums: Some(generated.pattern),
                fallback: None,
            });
        }
        match self.run(None, part, take) {
            Ok(generated) => {
                let shape = Shaped::of(&generated.pattern);
                let pattern = sounds(&generated.pattern, shape.loop_ticks())
                    .then(|| generated.pattern.clone());
                Ok(Made {
                    pattern,
                    shape: generated.pattern,
                    upstream: generated.upstream,
                    drums: None,
                    fallback: None,
                })
            }
            Err(error) if error.contains(NOTHING_TO_GENERATE) => self.silent(part, take),
            Err(error) => Err(error),
        }
    }

    /// A part the style authors nothing for (Handscore's `generate::silent`): the part as one
    /// of the style's related genres writes it against this record's own harmony and shape,
    /// else — the Bass only — one note per chord on its root, else none.
    fn silent(&self, part: Part, take: u64) -> Result<Made, String> {
        let record = self.run(None, Part::Chords, self.start.seed)?;
        let shape = Shaped::of(&record.pattern);
        let model = self.models.model(&self.start.style)?;
        for genre in &model.related_genres {
            let Ok(generated) = self.run(Some(genre), part, take) else {
                continue;
            };
            if generated.chords != record.chords || Shaped::of(&generated.pattern) != shape {
                continue;
            }
            if sounds(&generated.pattern, shape.loop_ticks()) {
                return Ok(Made {
                    pattern: Some(generated.pattern),
                    shape: record.pattern,
                    upstream: Vec::new(),
                    drums: None,
                    fallback: Some(format!(
                        "the {} as the related genre {genre} writes it",
                        word(part)
                    )),
                });
            }
        }
        let (pattern, fallback) = if part == Part::Bass {
            let bass = root_bass(&record.pattern, &record.chords, take, shape.loop_ticks());
            (Some(bass), Some("the bass on the chords' roots".to_owned()))
        } else {
            (None, None)
        };
        Ok(Made {
            pattern,
            shape: record.pattern,
            upstream: Vec::new(),
            drums: None,
            fallback,
        })
    }

    /// ⛔ **The whole loop** (Handscore's `generate::four`), as a song of one section.
    fn four(&self) -> Result<(Song, Vec<String>), String> {
        let seed = self.start.seed;
        let counter = self.make(Part::Counter, derive_seed(seed, "handscore/counter"))?;
        let bass = self.make(Part::Bass, derive_seed(seed, "handscore/bass"))?;

        let mut parts: BTreeMap<Part, Option<Pattern>> = BTreeMap::new();
        for upstream in &counter.upstream {
            if matches!(upstream.part, Part::Chords | Part::Melody) {
                parts.insert(upstream.part, Some(upstream.clone()));
            }
        }
        let mut fallbacks: Vec<String> = Vec::new();
        for part in [Part::Chords, Part::Melody] {
            if let std::collections::btree_map::Entry::Vacant(slot) = parts.entry(part) {
                let made = self.make(part, seed)?;
                fallbacks.extend(made.fallback);
                slot.insert(made.pattern);
            }
        }
        fallbacks.extend(counter.fallback);
        fallbacks.extend(bass.fallback);
        parts.insert(Part::Counter, counter.pattern);
        parts.insert(Part::Bass, bass.pattern);

        let shape = Shaped::of(&counter.shape);
        let loop_ticks = shape.loop_ticks();
        let drums = match bass.drums {
            Some(drums) => Some(drums),
            None => match self.run(None, Part::Drums, seed) {
                Ok(generated) => Some(generated.pattern),
                Err(error) if error.contains(NOTHING_TO_GENERATE) => None,
                Err(error) => return Err(error),
            },
        };
        parts.insert(Part::Drums, drums);

        let stem = self.start.stem();
        let mut patterns = BTreeMap::new();
        let mut refs = BTreeMap::new();
        for (part, pattern) in parts {
            let Some(mut pattern) = pattern.filter(|p| sounds(p, loop_ticks)) else {
                continue;
            };
            let id = format!("{stem}-{}", word(part));
            pattern.id.clone_from(&id);
            refs.insert(
                part,
                PatternRef {
                    pattern_id: id.clone(),
                    bars: None,
                    fade: None,
                },
            );
            patterns.insert(id, pattern);
        }
        if refs.is_empty() {
            return Err(format!("{stem}: the style wrote no part at all"));
        }
        let song = Song {
            id: stem,
            artist_id: self.start.style.clone(),
            seed,
            bpm: counter.shape.bpm,
            key_root: counter.shape.key_root,
            scale: counter.shape.scale,
            sections: vec![Section {
                kind: SectionKind::Verse,
                start_bar: 0,
                bars: self.bars,
                patterns: refs,
                drop_out_beats: 0,
                decay: false,
                markers: Vec::new(),
            }],
            time_sig_num: shape.time_sig.0,
            time_sig_den: shape.time_sig.1,
            patterns,
            ppq: PPQ,
        };
        Ok((song, fallbacks))
    }
}

/// One note per chord, on its root in octave 2 (Handscore's `generate::root_bass`): C2 is
/// MIDI 36, velocity 90, each note as long as its chord inside the loop.
fn root_bass(record: &Pattern, chords: &[ChordEvent], take: u64, loop_ticks: u32) -> Pattern {
    let notes = chords
        .iter()
        .filter(|c| c.start_tick < loop_ticks && c.len_ticks > 0)
        .map(|c| Note {
            start_tick: c.start_tick,
            len_ticks: c.len_ticks.min(loop_ticks - c.start_tick),
            pitch: 36 + c.root % 12,
            vel: 90,
            model_vel: None,
            slide_to_pitch: None,
            slide_ms: None,
            slide_overlap_ticks: None,
            timing_locked: false,
            articulation: None,
            reversed: false,
            chance: None,
            vel_range: None,
        })
        .collect();
    Pattern {
        id: String::new(),
        part: Part::Bass,
        seed: take,
        lanes: vec![LaneTrack {
            lane: Lane::Bass,
            notes,
        }],
        ..record.clone()
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// `index.json`

/// What `index.json` holds: every baked file and what it is.
#[derive(Debug, Serialize)]
pub struct Index {
    /// [`INDEX_FORMAT`].
    pub format: u32,
    /// The shared tag the engine, the dataset and the presets are from.
    pub tag: String,
    /// The commit the tag named when the bake ran.
    pub commit: String,
    /// What made the files.
    pub made_by: String,
    /// Every file, by name.
    pub starts: Vec<Entry>,
}

/// One baked file.
#[derive(Debug, Serialize)]
pub struct Entry {
    /// `<style>-<seed>-<song|bars4|bars8|bars16>.mid`.
    pub file: String,
    pub style: String,
    pub seed: u64,
    /// `song` (the whole song) or `loop`.
    pub kind: String,
    /// The file's length, in bars.
    pub bars: u32,
    pub bpm: f32,
    pub time_sig: [u8; 2],
    /// The key's root, 0 = C.
    pub key_root: u8,
    /// The engine's scale, as it serializes it.
    pub scale: String,
    /// Each section, in order: its marker on the conductor track, where it starts and how
    /// long it is.
    pub sections: Vec<SectionEntry>,
    /// Each part's track, in file order.
    pub parts: Vec<PartEntry>,
    /// The fallbacks a loop's parts took (Handscore's), in words.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fallbacks: Vec<String>,
    /// The file's size.
    pub bytes: usize,
    /// The file's SHA-256, lower-case hex.
    pub sha256: String,
}

/// A section of a baked file.
#[derive(Debug, Serialize)]
pub struct SectionEntry {
    /// Its marker (`INTRO`, `VERSE` …).
    pub marker: String,
    pub start_bar: u32,
    pub bars: u16,
}

/// A part of a baked file.
#[derive(Debug, Serialize)]
pub struct PartEntry {
    /// `drums`, `chords`, `melody`, `counter` or `bass`.
    pub part: String,
    /// Its track's name (`FMM Drums` …).
    pub track: String,
    /// How many notes it plays.
    pub notes: usize,
    /// The preset its track carries, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
}

/// ⛔ **`baked` read back as a reader would**: its tracks, notes and carriers from the
/// bytes themselves, never from what was meant to be written.
///
/// # Errors
/// When the file does not read back as the song it was written from.
pub fn entry(start: &Start, baked: &Baked) -> Result<Entry, String> {
    let file = start.file_name();
    let smf = midly::Smf::parse(&baked.bytes).map_err(|e| format!("{file}: {e}"))?;
    if smf.header.format != midly::Format::Parallel {
        return Err(format!("{file}: not a type-1 file"));
    }
    let carried: BTreeMap<String, String> = engine::midi::read_part_carriers(&baked.bytes)
        .into_iter()
        .collect();
    let mut parts = Vec::new();
    for track in smf.tracks.iter().skip(1) {
        let mut name = String::new();
        let mut notes = 0usize;
        for event in track {
            match event.kind {
                midly::TrackEventKind::Meta(midly::MetaMessage::TrackName(text)) => {
                    name = String::from_utf8_lossy(text).into_owned();
                }
                midly::TrackEventKind::Midi {
                    message: midly::MidiMessage::NoteOn { vel, .. },
                    ..
                } if vel.as_int() > 0 => notes += 1,
                _ => {}
            }
        }
        let part = engine::pattern::PART_ORDER
            .into_iter()
            .find(|p| engine::midi::part_track_name(*p) == name)
            .ok_or_else(|| format!("{file}: a track named {name:?} is no part"))?;
        let preset = carried.get(&name).map(|json| preset_in(json)).transpose()?;
        if preset.as_ref() != baked.sounds.get(&part) {
            return Err(format!("{file}: {name} carries {preset:?}, not its sound"));
        }
        parts.push(PartEntry {
            part: word(part).to_owned(),
            track: name,
            notes,
            preset,
        });
    }
    if parts.len() < 2 {
        // ⛔ Wavelyne's drop reads a type-1 file with one part as a clip, not a song.
        return Err(format!(
            "{file}: {} part(s); a start lands as a song of two or more",
            parts.len()
        ));
    }
    let song = &baked.song;
    let sections = song
        .sections
        .iter()
        .map(|s| SectionEntry {
            marker: format!("{:?}", s.kind).to_uppercase(),
            start_bar: s.start_bar,
            bars: s.bars,
        })
        .collect();
    let scale = serde_json::to_value(song.scale)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    Ok(Entry {
        file,
        style: start.style.clone(),
        seed: start.seed,
        kind: match start.shape {
            Shape::Song => "song",
            Shape::Loop(_) => "loop",
        }
        .to_owned(),
        bars: song.total_bars(),
        bpm: song.bpm,
        time_sig: [song.time_sig_num, song.time_sig_den],
        key_root: song.key_root,
        scale,
        sections,
        parts,
        fallbacks: baked.fallbacks.clone(),
        bytes: baked.bytes.len(),
        sha256: sha256(&baked.bytes),
    })
}

/// The preset address in a carrier's JSON.
fn preset_in(json: &str) -> Result<String, String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if value["library"] != TAG {
        return Err(format!("a carrier names {}, not {TAG}", value["library"]));
    }
    value["preset"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "a carrier with no preset".to_owned())
}

/// Lower-case hex SHA-256.
#[must_use]
pub fn sha256(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// `index.json`'s text: pretty, LF, one trailing newline.
///
/// # Errors
/// Never in practice; serialization of these types cannot fail.
pub fn index_text(index: &Index) -> Result<String, String> {
    let mut text = serde_json::to_string_pretty(index).map_err(|e| e.to_string())?;
    text.push('\n');
    Ok(text)
}

/// ⛔ **Bake every start, `threads` at a time**, the results in `starts`' order whatever
/// order the threads finish in.
///
/// # Errors
/// The first start (in order) that failed, with its name.
pub fn bake_all(models: &Dataset, starts: &[Start], threads: usize) -> Result<Vec<Baked>, String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, Result<Baked, String>)>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            scope.spawn(|| loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                let Some(start) = starts.get(at) else {
                    return;
                };
                let baked = bake(models, start).map_err(|e| format!("{}: {e}", start.stem()));
                if let Ok(mut done) = done.lock() {
                    done.push((at, baked));
                }
            });
        }
    });
    let mut done = done
        .into_inner()
        .map_err(|_| "a bake thread panicked".to_owned())?;
    if done.len() != starts.len() {
        return Err(format!(
            "{} of {} starts were baked",
            done.len(),
            starts.len()
        ));
    }
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, baked)| baked).collect()
}

/// The distinct styles the starts name, for the summary.
#[must_use]
pub fn styles(starts: &[Start]) -> BTreeSet<&str> {
    starts.iter().map(|s| s.style.as_str()).collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn table(text: &str) -> toml::Table {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn a_start_opens_what_handscore_opened_for_its_tool() {
        let song = |tool, text| realized(tool, &table(text)).unwrap().shape;
        assert_eq!(
            song("song", "style = \"rock\"\nseed = 1\nsong = true"),
            Shape::Song
        );
        assert_eq!(
            song("lyrics", "style = \"rock\"\nseed = 1\nsong = true"),
            Shape::Song
        );
        // ⛔ Rap & Flow's Days 176–179: a flow step with `bars` opened the whole song.
        assert_eq!(
            song("flow", "style = \"trap\"\nseed = 177\nbars = 8"),
            Shape::Song
        );
        assert_eq!(
            song("mixer", "style = \"rock\"\nseed = 1\nbars = 8"),
            Shape::Loop(8)
        );
        assert_eq!(song("mixer", "style = \"rock\"\nseed = 1"), Shape::Loop(8));
        assert_eq!(
            song("mixer", "style = \"rock\"\nseed = 1\nbars = 16"),
            Shape::Loop(16)
        );
        assert!(realized("mixer", &table("style = \"rock\"\nseed = 1\nbars = 5")).is_err());
        assert!(realized("notebook", &table("style = \"rock\"\nseed = 1")).is_err());
        assert!(realized("song", &table("style = \"../x\"\nseed = 1")).is_err());
        assert!(realized("song", &table("style = \"rock\"\nseed = -1")).is_err());
    }

    #[test]
    fn a_start_names_its_file() {
        let start = |shape| Start {
            style: "boom-bap".to_owned(),
            seed: 86,
            shape,
        };
        assert_eq!(start(Shape::Song).file_name(), "boom-bap-86-song.mid");
        assert_eq!(start(Shape::Loop(8)).file_name(), "boom-bap-86-bars8.mid");
        assert_eq!(start(Shape::Loop(16)).file_name(), "boom-bap-86-bars16.mid");
    }

    #[test]
    fn a_carrier_is_the_json_midi_master_writes() {
        assert_eq!(
            carrier_json("grandpiano.rnb.0.0.0"),
            format!("{{\"library\":\"{TAG}\",\"preset\":\"grandpiano.rnb.0.0.0\"}}")
        );
    }

    /// ⛔⛔ **THE BAKE IS BYTE FOR BYTE THE SAME TWICE**, from two separately loaded
    /// datasets: a whole song, a loop on a style whose 808 is its bassline, and a loop with
    /// a bass of its own.
    #[test]
    fn the_bake_is_byte_identical_twice() {
        let checkout = checkout().unwrap();
        let data = checkout.root.join("data");
        let first = Dataset::load(&data).unwrap();
        let second = Dataset::load(&data).unwrap();
        let starts = [
            Start {
                style: "boom-bap".to_owned(),
                seed: 1,
                shape: Shape::Song,
            },
            Start {
                style: "trap".to_owned(),
                seed: 3,
                shape: Shape::Loop(8),
            },
            Start {
                style: "rock".to_owned(),
                seed: 134,
                shape: Shape::Loop(8),
            },
        ];
        for start in &starts {
            let a = bake(&first, start).unwrap();
            let b = bake(&second, start).unwrap();
            assert!(a.bytes == b.bytes, "{}: two bakes differ", start.stem());
            // And it reads back as a song of its parts, each on its sound.
            let read = entry(start, &a).unwrap();
            assert!(read.parts.len() >= 2, "{}: {:?}", start.stem(), read.parts);
        }
        // ⚠ And the threads change nothing: the same three, four at a time.
        let together = bake_all(&first, &starts, 4).unwrap();
        for (start, baked) in starts.iter().zip(&together) {
            assert!(
                baked.bytes == bake(&second, start).unwrap().bytes,
                "{}: baked on a thread, it differs",
                start.stem()
            );
        }
    }

    #[test]
    fn the_tool_is_at_the_workspace_s_tag() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
        assert_eq!(workspace_tag(&root).unwrap(), TAG);
    }
}
