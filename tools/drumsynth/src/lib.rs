//! Handscore's own drum sounds (PRD FR-086, FR-145, FR-151; owner
//! instruction 77): every sound of every kit synthesized from its written
//! recipe, **the same bytes on every run and every machine**. No sample pack,
//! no recording, no AI model generating audio — oscillators, noise, modal
//! resonators, envelopes, filters and waveshaping, by rule.
//!
//! **The kits** (recipes in `kits/<kit>.toml`, compiled in):
//!
//! - **Sub**, **Floor**, **Neon** and **Wire** — the electronic kits, each
//!   Handscore's own design in the character of one of the style machines
//!   the generator names: Sub deep and long, its snare soft and round; Floor
//!   punchy, its kick clicking and its hats metallic; Neon tight and bright;
//!   Wire thin and snappy. Analogue-style synthesis; the Close perspective
//!   only, mono but for the claps, crashes, rides and effects (riser,
//!   impact, reverse).
//! - **Studio** — the acoustic kit: each head and cymbal a modal synthesis
//!   (the membrane's or plate's modes, where the stick lands and how long it
//!   touches, the snare wires' buzz, the toms' pitch glide, the cymbals'
//!   wash), heard from the **Close**, **Overheads** and **Room** microphones
//!   ([`Perspective`]).
//!
//! **Every sound** has [`LAYERS`] velocity layers — louder *and* brighter —
//! and [`ROBINS`] round robins, at [`RATE`], each render ending where its
//! tail has died, and passes [`checks`].
//!
//! **How the plugin uses it** (the drum section's decision 4): the sounds are
//! rendered, not shipped as files. [`kits`] lists what there is;
//! [`render`] (or [`render_hit`], every perspective at once) makes a sound
//! the first time a kit needs it, off the audio thread. [`dsp`] is the
//! sampler's own filter and envelopes, which the synthesizer renders with.
//!
//! ⛔ **Determinism.** The render path uses `libm` for every transcendental
//! function (std's call the platform's maths library, which differs between
//! Windows and Linux), a seeded generator for all chance, and nothing whose
//! order can change. `kits/manifest.json` holds every file's SHA-256, and
//! `tests/drumsynth.rs` renders every sound again and compares.
//!
//! ▶ **Imported from Freally Handscore** `v0.15.0` (`7949472`) in Phase M1
//! (TASK-318), where it was `handscore-drumsynth`. The PRD numbers and owner
//! instructions cited in this crate are Handscore's. Its `drums:check` script
//! gate did not come with it, so the manifest's promise is a test here.

#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

// ⚠ The `drumsynth` binary's (the manifest's SHA-256), not the library's:
// cargo has no binary-only dependency, and the workspace denies
// `unused_crate_dependencies`.
use sha2 as _;

pub mod checks;
pub mod dsp;
mod recipe;
#[doc(hidden)]
pub mod rng;
mod space;
mod synth;
pub mod wav;

// The listening fixtures' synthesizer (`wavelyne-listensynth`) mixes,
// filters and reverberates with these too.
#[doc(hidden)]
pub use space::{hadamard, tap};
#[doc(hidden)]
pub use synth::flush;

/// The sample rate of every render, Hz.
pub const RATE: u32 = 48_000;
/// Velocity layers: 0 soft, 1 medium, 2 hard.
pub const LAYERS: usize = 3;
/// Round robins: two takes of each layer.
pub const ROBINS: usize = 2;

/// Each layer's loudest sample against the sound's own peak, dB: the soft
/// layer 10 dB under the hard one, the medium 5 dB.
pub const LAYER_DB: [f64; LAYERS] = [-10.0, -5.0, 0.0];
/// The second round robin's peak a hair under the first's, as two real
/// strokes are.
pub const ROBIN_DB: [f64; ROBINS] = [0.0, -0.3];

/// Where a render is tailed off: after the last sample louder than this
/// (dBFS), 10 ms more, faded.
const END_DB: f64 = -70.0;

/// Which microphone a render is heard from. The electronic kits have
/// [`Perspective::Close`] only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Perspective {
    /// At the piece: mono (two channels for a stereo electronic sound).
    Close,
    /// The spaced pair over the kit: stereo, each piece where it stands.
    Overheads,
    /// The pair out in the room: stereo, later and darker.
    Room,
}

impl Perspective {
    /// All three, in the faders' order.
    pub const ALL: [Perspective; 3] = [Self::Close, Self::Overheads, Self::Room];

    /// The suffix of its WAV files: `""`, `"_oh"` or `"_room"`.
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Close => "",
            Self::Overheads => "_oh",
            Self::Room => "_room",
        }
    }
}

/// A kit: its id, whether it is the acoustic kit, and its sounds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KitInfo {
    /// `sub`, `floor`, `neon`, `wire` or `studio`.
    pub id: String,
    /// The acoustic kit (three perspectives) rather than an electronic one.
    pub acoustic: bool,
    /// Its sounds, in its recipe's order.
    pub sounds: Vec<SoundInfo>,
}

impl KitInfo {
    /// The perspectives its sounds are rendered from.
    pub fn perspectives(&self) -> &'static [Perspective] {
        if self.acoustic {
            &Perspective::ALL
        } else {
            &Perspective::ALL[..1]
        }
    }

    /// One of its sounds, by id.
    pub fn sound(&self, id: &str) -> Option<&SoundInfo> {
        self.sounds.iter().find(|s| s.id == id)
    }
}

/// A sound of a kit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundInfo {
    /// Its id within the kit (`kick`, `snare`, `hat_open`, …).
    pub id: String,
    /// The General MIDI drum notes it sounds (none for a technique only the
    /// Drum Map reaches, like the brushes).
    pub notes: Vec<u8>,
    /// Its choke group (1 to 8): a hit silences the others in it.
    pub choke: Option<u8>,
    /// Two channels at the Close perspective. (Overheads and Room are always
    /// two.)
    pub stereo: bool,
}

/// One render at [`RATE`]: one channel (mono) or two (left, right), of equal
/// length, as `f32` from −1 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Render {
    /// One channel (mono) or two (left, right), each [`RATE`] samples a second.
    pub channels: Vec<Vec<f32>>,
}

impl Render {
    /// Its length in samples (per channel).
    pub fn frames(&self) -> usize {
        self.channels.first().map_or(0, Vec::len)
    }
}

/// The kits' recipes, in order, compiled in.
const FILES: [(&str, &str); 5] = [
    ("sub", include_str!("../kits/sub.toml")),
    ("floor", include_str!("../kits/floor.toml")),
    ("neon", include_str!("../kits/neon.toml")),
    ("wire", include_str!("../kits/wire.toml")),
    ("studio", include_str!("../kits/studio.toml")),
];

struct Library {
    infos: Vec<KitInfo>,
    recipes: Vec<recipe::KitFile>,
}

/// The recipes, read once.
///
/// ⛔ A recipe that does not parse or breaks a rule (`recipe::problems`)
/// panics here, naming the file and every problem — it is compiled in, so
/// the crate's own tests catch it long before a plugin could.
fn library() -> &'static Library {
    static LIBRARY: OnceLock<Library> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        let mut infos = Vec::new();
        let mut recipes = Vec::new();
        for (name, text) in FILES {
            let kit: recipe::KitFile = toml::from_str(text)
                .unwrap_or_else(|e| panic!("tools/drumsynth/kits/{name}.toml does not parse: {e}"));
            let mut problems = recipe::problems(&kit);
            if kit.id != name {
                problems.push(format!("its id is {:?}, not {name:?}", kit.id));
            }
            assert!(
                problems.is_empty(),
                "tools/drumsynth/kits/{name}.toml:\n  {}",
                problems.join("\n  ")
            );
            infos.push(KitInfo {
                id: kit.id.clone(),
                acoustic: kit.acoustic,
                sounds: kit
                    .sounds
                    .iter()
                    .map(|s| SoundInfo {
                        id: s.id.clone(),
                        notes: s.notes.clone(),
                        choke: s.choke,
                        stereo: s.stereo,
                    })
                    .collect(),
            });
            recipes.push(kit);
        }
        Library { infos, recipes }
    })
}

/// Every kit: Sub, Floor, Neon, Wire, then Studio.
pub fn kits() -> &'static [KitInfo] {
    &library().infos
}

/// A kit by id.
pub fn kit(id: &str) -> Option<&'static KitInfo> {
    kits().iter().find(|k| k.id == id)
}

/// The sound a kit plays for a General MIDI drum note, if it has one.
pub fn sound_for_note(kit_id: &str, note: u8) -> Option<&'static SoundInfo> {
    kit(kit_id)?.sounds.iter().find(|s| s.notes.contains(&note))
}

fn recipe(kit: &str, sound: &str) -> Option<(&'static recipe::KitFile, &'static recipe::Sound)> {
    let k = library().recipes.iter().find(|k| k.id == kit)?;
    Some((k, k.sounds.iter().find(|s| s.id == sound)?))
}

/// One render of a sound at [`RATE`]: velocity `layer` (0 soft to 2 hard),
/// round robin `robin`, heard from `perspective`. `None` for an unknown kit
/// or sound, a layer or robin out of range, or a perspective the kit lacks
/// (an electronic kit has [`Perspective::Close`] only).
///
/// It costs a few milliseconds for most sounds and up to a tenth of a
/// second for a long cymbal; call it off the audio thread.
pub fn render(
    kit: &str,
    sound: &str,
    layer: usize,
    robin: usize,
    perspective: Perspective,
) -> Option<Render> {
    let (k, s) = recipe(kit, sound)?;
    if layer >= LAYERS || robin >= ROBINS || !(k.acoustic || perspective == Perspective::Close) {
        return None;
    }
    let dry = synth::dry(&synth::Hit::new(&k.id, s, layer, robin));
    let late = (perspective != Perspective::Close).then(|| space::reverb(&dry[0]));
    Some(place(s, &dry, late.as_ref(), layer, robin, perspective))
}

/// Every perspective of one hit at once — the dry sound synthesized once (and
/// the room's reverberation of it once) and heard from each of the kit's
/// microphones: exactly what [`render`] gives for each, for a little over
/// half the work on the acoustic kit (every Studio sound, all three
/// perspectives: about 5 s on one thread). `None` as for [`render`].
pub fn render_hit(
    kit: &str,
    sound: &str,
    layer: usize,
    robin: usize,
) -> Option<Vec<(Perspective, Render)>> {
    let (k, s) = recipe(kit, sound)?;
    if layer >= LAYERS || robin >= ROBINS {
        return None;
    }
    let dry = synth::dry(&synth::Hit::new(&k.id, s, layer, robin));
    let late = k.acoustic.then(|| space::reverb(&dry[0]));
    let wanted = if k.acoustic {
        &Perspective::ALL[..]
    } else {
        &Perspective::ALL[..1]
    };
    Some(
        wanted
            .iter()
            .map(|&p| (p, place(s, &dry, late.as_ref(), layer, robin, p)))
            .collect(),
    )
}

/// One sound rendered whole and checked ([`render_sound`]).
pub struct Rendered {
    /// Each of its kit's perspectives, with its renders `[layer][robin]`.
    pub heard: Vec<(Perspective, [[Render; ROBINS]; LAYERS])>,
    /// Every problem [`checks::check`] finds in them (empty when it passes).
    pub problems: Vec<String>,
}

/// Every render of one sound — each layer and robin by [`render_hit`] — and
/// its checks, each perspective labelled `<kit>/<sound><suffix>`. `None` for
/// an unknown kit or sound.
// ⚠ The one `expect` is an invariant, not a failure path: `render_hit` gives
// one render per perspective of the kit, and `perspectives()` is that list.
#[allow(clippy::expect_used)]
pub fn render_sound(kit: &str, sound: &str) -> Option<Rendered> {
    let mut hits = Vec::with_capacity(LAYERS * ROBINS);
    for layer in 0..LAYERS {
        for robin in 0..ROBINS {
            hits.push(render_hit(kit, sound, layer, robin)?.into_iter());
        }
    }
    let heard: Vec<_> = self::kit(kit)?
        .perspectives()
        .iter()
        .map(|&p| {
            let set: [[Render; ROBINS]; LAYERS] = std::array::from_fn(|l| {
                std::array::from_fn(|r| hits[l * ROBINS + r].next().expect("each perspective").1)
            });
            (p, set)
        })
        .collect();
    let problems = heard
        .iter()
        .flat_map(|(p, set)| checks::check(&format!("{kit}/{sound}{}", p.suffix()), set))
        .collect();
    Some(Rendered { heard, problems })
}

/// `f` over every sound of every kit, `(kit id, sound id)`, on `jobs` threads
/// (at least one): the results in the kits' order, whichever finishes first.
pub fn each_sound<T: Send>(jobs: usize, f: impl Fn(&str, &str) -> T + Sync) -> Vec<T> {
    let work: Vec<(&str, &str)> = kits()
        .iter()
        .flat_map(|k| k.sounds.iter().map(|s| (k.id.as_str(), s.id.as_str())))
        .collect();
    each(&work, jobs, |&(kit, sound)| f(kit, sound))
}

/// `f` over every item of `work` on `jobs` threads (at least one, at most
/// one an item): the results in `work`'s order, whichever finishes first.
/// The listening fixtures' synthesizer renders on it too.
// ⚠ The `expect`s are invariants, not failure paths: a worker that panics is
// re-raised by `thread::scope` itself, and a scope that returns ran every item.
#[allow(clippy::expect_used)]
pub fn each<W: Sync, T: Send>(work: &[W], jobs: usize, f: impl Fn(&W) -> T + Sync) -> Vec<T> {
    // ⛔ Gemini's review, B-27: no work is no results, never `clamp(1, 0)` (a panic).
    if work.is_empty() {
        return Vec::new();
    }
    let next = AtomicUsize::new(0);
    let results = Mutex::new((0..work.len()).map(|_| None).collect::<Vec<_>>());
    std::thread::scope(|scope| {
        for _ in 0..jobs.clamp(1, work.len()) {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(w) = work.get(i) else {
                    break;
                };
                let r = f(w);
                results.lock().expect("a worker panicked")[i] = Some(r);
            });
        }
    });
    results
        .into_inner()
        .expect("a worker panicked")
        .into_iter()
        .map(|r| r.expect("every item ran"))
        .collect()
}

/// The threads a renderer's `--jobs N` among `args` asks for (`N` above 0) —
/// without one, 4, or fewer on a smaller machine; `None` for a `--jobs`
/// without a count.
pub fn jobs(args: &[String]) -> Option<usize> {
    match args.iter().position(|a| a == "--jobs") {
        Some(i) => args
            .get(i + 1)
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|&n| n > 0),
        None => Some(std::thread::available_parallelism().map_or(1, |n| n.get().min(4))),
    }
}

/// The dry hit heard from `perspective` (`late`, its reverberation, for the
/// Overheads and the Room), levelled and tailed.
fn place(
    s: &recipe::Sound,
    dry: &[Vec<f64>],
    late: Option<&[Vec<f64>; 2]>,
    layer: usize,
    robin: usize,
    perspective: Perspective,
) -> Render {
    let at = s.position.unwrap_or([0.0, 0.4, 0.7]);
    let heard = match (perspective, late) {
        (Perspective::Overheads, Some(late)) => space::overheads(&dry[0], at, late),
        (Perspective::Room, Some(late)) => space::room(&dry[0], at, late),
        _ => dry.to_vec(),
    };
    finish(heard, s.peak + LAYER_DB[layer] + ROBIN_DB[robin])
}

/// Level the render so its peak is `peak_db`, end it 10 ms after its last
/// sample above [`END_DB`] (those 10 ms faded to silence), and make it `f32`.
fn finish(mut chans: Vec<Vec<f64>>, peak_db: f64) -> Render {
    let peak = synth::peak_of(&chans);
    let gain = if peak > 0.0 {
        libm::pow(10.0, peak_db / 20.0) / peak
    } else {
        0.0
    };
    let floor = libm::pow(10.0, END_DB / 20.0);
    let last = chans
        .iter()
        .filter_map(|c| c.iter().rposition(|x| libm::fabs(*x * gain) > floor))
        .max()
        .unwrap_or(0);
    let fade = checks::TAIL_SAMPLES;
    let len = chans[0].len();
    let end = (last + 1 + fade).min(len);
    for ch in &mut chans {
        ch.truncate(end);
        let from = end.saturating_sub(fade);
        let n = end - from;
        for (k, x) in ch[from..].iter_mut().enumerate() {
            let u = (k + 1) as f64 / n as f64;
            *x *= 0.5 + 0.5 * libm::cos(core::f64::consts::PI * u);
        }
    }
    Render {
        channels: chans
            .into_iter()
            .map(|c| c.into_iter().map(|x| (x * gain) as f32).collect())
            .collect(),
    }
}
