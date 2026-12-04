//! ⛔⛔ **THE PRESET GATE** (TASK-604; `build-prompts-guide.md` § F-48) — what every factory
//! preset passes before it ships, so a count as large as a famous plugin's is never padded.
//!
//! 1. **It renders clean**: its category's phrase ([`super::phrase`]) through every device of
//!    its chain, with no NaN or infinity, no subnormal number (the sign of a state decaying into
//!    a denormal stall), no sample past [`CLIP`], and not silent ([`SILENT_PEAK`]). An
//!    instrument's chain is played its category's notes ([`phrase::notes_of`]).
//! 2. **It sits in its loudness window**: the integrated loudness within [`WINDOW_LU`] of the dry
//!    phrase's own — an instrument's, of [`INSTRUMENT_LUFS`] — so browsing a library is
//!    level-matched. A one-shot (`category = "percussive"`) is matched by its sample peak instead
//!    ([`PERCUSSIVE_PEAK_DB`], under a true-peak ceiling), and only once the gate has proved it
//!    dies away with its key held ([`one_shot_fall_db`]).
//! 3. **It is not a near-copy** of another in its library ([`alike`]): two renders whose every
//!    third-octave band, mid and side, lies within [`BAND_DB_APART`], whose correlations lie
//!    within [`CORRELATION_APART`], **and whose dynamics match** — each band group's short-term
//!    level spread and fill within [`SPREAD_DB_APART`] and its peaks over its mean within
//!    [`CREST_DB_APART`] ([`dynamic_distance`]) — are one preset counted twice: MIDI Master's
//!    *no two alike*, extended in Phase M12 (TASK-634) so a compressor's or a limiter's presets,
//!    which change the sound in time and leave its long-term spectrum nearly where it was, are
//!    told apart by what they do.
//! 4. **It is described**: a type, a genre and a character tag, and one to eight macros, each on
//!    a control its device has.
//! 5. **Its name is ours** — checked against the clean-room list by `tests/the_clean_room.rs`,
//!    which reads the list from `data/` (it is not compiled into the product); here, only that
//!    no name is used twice in one library ([`Finding::DuplicateName`]).
//! 6. **It says where it came from** ([`provenance`]).
//!
//! ## ⛔ A preset's own phrase, and a level that is its job (TASK-634, M12's second libraries)
//!
//! Two keys a preset may carry, each only ever adding to what the rules ask:
//!
//! - **`phrase`: the material its job is for** ([`phrase_of`]). A channel strip's library holds
//!   vocal, drum, bass, guitar, keys and bus presets; level-matched on the mix, a vocal preset's
//!   trim would be set by the kick and the bass its high-pass takes away, and be wrong on a voice.
//!   So rules 1 and 2 hold its render through its own phrase. ⛔ **Rule 3 still hears every
//!   preset through the library's phrase**, as it always has, and two presets of one phrase
//!   through that phrase too ([`heard_alike`]): one setting filed under two sources is caught on
//!   the library's phrase, and two presets that differ only on a phrase neither is for are not
//!   let through by it. A preset's own phrase adds a render; it never takes a comparison away.
//! - **`level`: a level change that is its job** (a utility's −6 dB trim, its mid/side encode's
//!   −3 dB). Level-matching a trim would make it the dry signal again — a preset that does
//!   nothing — so rule 2 holds it to the level it declares instead, and **narrower** than the
//!   window: within [`LEVEL_LU`] of the dry phrase's loudness moved by its level, where any other
//!   preset has [`WINDOW_LU`]. A preset that says −6 dB and lands at −4 is caught; one that
//!   declares nothing is held to the window as before. Rules 1 and 3 are unchanged for it: it may
//!   not clip, and two trims that render alike are still one preset.
//!
//! ⚠ Off the audio thread, and slow on purpose: a render is eight seconds of audio per device.

use wavelyne_studio::loudness;

use super::{phrase, Category, FactoryError, FactoryPreset, Library};
use crate::analysis::masking::BandEnergies;
use crate::analysis::BANDS;
use crate::complex::Complex;
use crate::fft;
use crate::registry;
use crate::testing;

/// No sample may reach this (−0.01 dBFS).
pub const CLIP: f64 = 0.999;
/// ⛔ **A render whose loudest sample stays under this (−60 dBFS) is silent** — a preset that
/// makes no sound is broken, whatever else it passes (TASK-673).
pub const SILENT_PEAK: f64 = 0.001;
/// ⛔⛔ **Where an instrument's presets sit: −18 LUFS integrated, ± [`WINDOW_LU`]** (TASK-673).
///
/// ▶ An instrument is played notes into silence, so there is no dry phrase to be level-matched
/// to; holding every instrument preset in one window keeps a library level-matched to itself,
/// which is what the window is for: browsing from a sub to a pad to a pluck changes the sound,
/// never the volume.
///
/// ⚠ **−18, not −16** (the owner's coordinator, 2026-11-14). At −16 the plucks, stabs, acid lines,
/// arps and short kicks and toms could reach the window only by being pushed 8–25 dB into a
/// limiter — squashed, which commercial-grade sound never is. Their own level, with a limiter
/// taking at most 6 dB off their loudest moment, puts them 19–21 LUFS down on this phrase, a
/// short sound's natural place on it; −18 ± 3 holds them and still holds a pad or a lead at its
/// usual −16 to −18, so the library stays matched to itself without squashing anything.
pub const INSTRUMENT_LUFS: f64 = -18.0;
/// ⛔⛔ **Where a one-shot's sample peak sits: −3 dBFS, ± [`PEAK_WINDOW_DB`]** (TASK-673).
///
/// ▶ A 20–150 ms hit (a rim, a clave, a shaker) measures 25 LUFS or more under a pad at the same
/// peak on this phrase, however loud it sounds — its energy is a few milliseconds in a 400 ms
/// block — so integrated loudness cannot match it, and lifting it into a loudness window is
/// squashing it. One-shots are matched the way sample libraries match them, by peak: a hit at
/// −3 dBFS sits under a mix's headroom with room left for its transient.
pub const PERCUSSIVE_PEAK_DB: f64 = -3.0;
/// How far a one-shot's sample peak may land from [`PERCUSSIVE_PEAK_DB`], dB either way.
pub const PEAK_WINDOW_DB: f64 = 3.0;
/// ⛔ **No one-shot's true peak may pass this (dBTP)**: a hit matched by its sample peak can
/// still swing higher between samples, and a converter clips there (BS.1770's true peak, the
/// studio's own meter).
pub const TRUE_PEAK_CEILING_DB: f64 = -0.5;
/// ⛔⛔ **A one-shot falls this far (dB) under its peak …**
///
/// ▶ The tag `percussive` is proved, never trusted, so it cannot become a way round the loudness
/// window: a note is struck and **held**, and a one-shot has died away regardless. With the key
/// still down a sustaining sound (a pad, an organ, a held synth) stays within a few dB of its
/// peak; a struck hit — a kick in about 300 ms, a snare or a clap in 250, hats in 150, toms and
/// hand drums in 400 — has fallen 40 dB, under where a mix leaves a hit's tail, within half a
/// second. A long-ringing hit (a crash, a gong, a rainstick) does not, and is measured by its
/// loudness like any instrument.
pub const ONE_SHOT_FALL_DB: f64 = 40.0;
/// … within this long after it (seconds), the key held throughout.
pub const ONE_SHOT_WITHIN: f64 = 0.5;
/// How far from the dry phrase's integrated loudness a preset may land, in LU either way.
pub const WINDOW_LU: f64 = 3.0;
/// ⛔ **How far from its declared level a preset whose job is a level change may land**, in LU
/// either way (`FactoryPreset::level`). ⚠ A sixth of [`WINDOW_LU`], and under the decibel a
/// listener can hear: a gain moves the integrated loudness by exactly its decibels (BS.1770's
/// gates move with it), so all this allows for is a device that does a little more than its gain
/// (a mid/side matrix, a fold's crossover) — never a trim that misses its number.
pub const LEVEL_LU: f64 = 0.5;
/// Two renders this close in every band (dB) …
pub const BAND_DB_APART: f64 = 1.0;
/// … and this close in correlation, are one preset counted twice.
pub const CORRELATION_APART: f64 = 0.05;
/// Bands quieter than this (dB under the render's loudest) are not compared: noise floors.
const BAND_FLOOR_DB: f64 = 60.0;
/// ⛔ **Two renders whose short-term level spread differs by this much in some band group (dB)
/// do different things in time.** The spread is the distance between a band group's loud
/// moments and its quiet ones (the 95th and the 10th percentile of its 50 ms levels), so a
/// change of 1 dB means the loud moments moved 1 dB against the quiet ones — about the smallest
/// level change a listener hears (the just-noticeable difference for a steady sound is near
/// 1 dB) — which is what a compressor's depth, its release or a gate's floor change. ⚠ The same
/// threshold holds the fill (the 95th percentile over the median): how full the moments between
/// the loud ones are, which a tail's length, a reverb's decay or an echo's feedback moves.
pub const SPREAD_DB_APART: f64 = 1.0;
/// ⛔ **… or whose peaks stand over their mean by this much more or less (dB)**: the 99th
/// percentile of a band group's 5 ms levels over its mean level, which is what an attack time, a
/// lookahead or a limiter's algorithm change. ⚠ Wider than [`SPREAD_DB_APART`] on purpose: a
/// level change in a burst of a few milliseconds is heard less finely than a steady one (the
/// ear integrates over about 200 ms, and the just-noticeable difference grows as a sound gets
/// shorter), so 1.5 dB is where a moved transient is heard, not merely measured.
pub const CREST_DB_APART: f64 = 1.5;
/// A band group this far (dB) under the louder render's loudest group is not compared for its
/// dynamics: nothing there to hear move.
const GROUP_FLOOR_DB: f64 = 40.0;
/// The band groups dynamics are read in, split at these frequencies (Hz): lows, low mids, high
/// mids, highs — the kick and the bass, the body, the presence, the cymbals and the air.
const GROUP_EDGES: [f64; 3] = [200.0, 1_000.0, 5_000.0];
/// How many band groups.
pub const GROUPS: usize = GROUP_EDGES.len() + 1;
/// A short-term level's length, seconds: long enough to hold a note's level, short enough to
/// follow a compressor's release.
const SHORT_SECONDS: f64 = 0.05;
/// A peak level's length, seconds: as short as a drum's attack.
const BRIEF_SECONDS: f64 = 0.005;
/// The block size the gate renders in.
const BLOCK: usize = 512;

/// One thing wrong with one preset.
#[derive(Clone, Debug, PartialEq)]
pub enum Finding {
    /// A sample that is not a finite number.
    NotFinite,
    /// A subnormal sample — a state decaying into the denormals.
    Subnormal,
    /// A sample past [`CLIP`].
    Clips {
        /// The highest sample.
        peak: f64,
    },
    /// ⛔ No sample reaches [`SILENT_PEAK`]: it makes no sound.
    Silent,
    /// Outside the loudness window.
    Loudness {
        /// Its integrated loudness, LUFS.
        lufs: f64,
        /// The window.
        window: (f64, f64),
    },
    /// ⛔ A one-shot whose sample peak is outside its window ([`PERCUSSIVE_PEAK_DB`]).
    PeakLevel {
        /// Its sample peak, dBFS.
        peak_db: f64,
        /// The window.
        window: (f64, f64),
    },
    /// ⛔ A one-shot whose true peak passes [`TRUE_PEAK_CEILING_DB`].
    TruePeak {
        /// Its true peak, dBTP.
        db: f64,
    },
    /// ⛔ A preset tagged a one-shot that does not die away ([`ONE_SHOT_FALL_DB`] within
    /// [`ONE_SHOT_WITHIN`], the key held).
    NotOneShot {
        /// How far it fell, dB.
        fall_db: f64,
    },
    /// The same render as another preset.
    NearCopy {
        /// The other.
        of: String,
    },
    /// A tag kind left empty.
    Undescribed {
        /// Which: `type`, `genre` or `character`.
        what: &'static str,
    },
    /// No macro, or more than eight.
    Macros {
        /// How many.
        count: usize,
    },
    /// A macro on a control its device has not got.
    BadMacro {
        /// The control.
        param: String,
    },
    /// A provenance that is not the library's or code's.
    Provenance {
        /// What it said.
        value: String,
    },
    /// A name used twice in one library.
    DuplicateName,
    /// It would not build or apply.
    Broken {
        /// Why.
        detail: String,
    },
}

/// One preset's render, left and right.
#[derive(Clone, Debug, Default)]
pub struct Rendered {
    /// Left.
    pub left: Vec<f64>,
    /// Right.
    pub right: Vec<f64>,
}

/// ⛔ **The phrase a library's presets are rendered through** ([`phrase::of`]) — made once per
/// library and handed to [`render`] and [`window`], not made again for every preset.
#[must_use]
pub fn dry_phrase(library: &Library, rate: f64) -> Rendered {
    let (left, right) = phrase::of(library.category, rate);
    Rendered { left, right }
}

/// ⛔ **`preset` rendered through its library's phrase** (`dry`, from [`dry_phrase`]), every
/// device of its chain in turn, each built through the one door and handed its part's values.
///
/// # Errors
/// The part's [`FactoryError`] when a value is refused or a device is not on the roster.
pub fn render(dry: &Rendered, preset: &FactoryPreset, rate: f64) -> Result<Rendered, FactoryError> {
    render_playing(dry, &[], preset, rate)
}

/// ⛔ **[`render`], the chain's first device also played `notes`** ([`phrase::notes_of`]) —
/// how an instrument's preset is heard (TASK-673). Each part is built with its values and its
/// own data ([`super::Part::build`]).
///
/// # Errors
/// The part's [`FactoryError`] when a value or its data is refused, or a device is not on the
/// roster.
pub fn render_playing(
    dry: &Rendered,
    notes: &[phrase::PhraseNote],
    preset: &FactoryPreset,
    rate: f64,
) -> Result<Rendered, FactoryError> {
    let mut wet: Option<Rendered> = None;
    for part in &preset.parts {
        let mut device = part.build(&preset.name, rate, BLOCK)?;
        let input = wet.as_ref().unwrap_or(dry);
        let played = if wet.is_none() { notes } else { &[] };
        let (left, right) = played_through(device.as_mut(), input, played, rate);
        wet = Some(Rendered { left, right });
    }
    Ok(wet.unwrap_or_else(|| dry.clone()))
}

/// `input` through `device` in [`BLOCK`]s, the transport rolling at 120 BPM from the top, each
/// of `notes` struck and let go on its frame. With no notes, exactly
/// [`testing::render_stereo`].
fn played_through(
    device: &mut dyn crate::device::StockDevice,
    input: &Rendered,
    notes: &[phrase::PhraseNote],
    rate: f64,
) -> (Vec<f64>, Vec<f64>) {
    use crate::device::{Block, Context, NoteMessage, Place, TimedNote, CHANNELS};
    if notes.is_empty() {
        return testing::render_stereo(device, &input.left, &input.right, BLOCK);
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frame = |beats: f64| (beats * 0.5 * rate).round() as usize;
    // Every strike and every release, in time order (a release before a strike on one frame).
    let mut events: Vec<(usize, NoteMessage)> = notes
        .iter()
        .flat_map(|n| {
            [
                (
                    frame(n.start),
                    NoteMessage::On {
                        note: n.note,
                        velocity: n.velocity,
                        place: Place::CENTRE,
                    },
                ),
                (
                    frame(n.start + n.beats),
                    NoteMessage::Off {
                        note: n.note,
                        velocity: NoteMessage::DEFAULT_RELEASE,
                    },
                ),
            ]
        })
        .collect();
    events.sort_by_key(|(at, message)| (*at, matches!(message, NoteMessage::On { .. })));
    let frames = input.left.len().min(input.right.len());
    let mut scratch = vec![0.0_f64; BLOCK * CHANNELS];
    let (mut left, mut right) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
    let mut here: Vec<TimedNote> = Vec::with_capacity(events.len());
    let mut at = 0;
    while at < frames {
        let take = BLOCK.min(frames - at);
        scratch[..take].copy_from_slice(&input.left[at..at + take]);
        scratch[BLOCK..BLOCK + take].copy_from_slice(&input.right[at..at + take]);
        here.clear();
        here.extend(
            events
                .iter()
                .filter(|(frame, _)| (at..at + take).contains(frame))
                .map(|(frame, message)| TimedNote {
                    frame: u32::try_from(frame - at).unwrap_or(0),
                    message: *message,
                }),
        );
        // ⚠ 960 a beat at 120 BPM: two beats a second.
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let playhead_ticks = (at as f64 / rate * 2.0 * 960.0) as u64;
        let context = Context {
            sample_rate: rate,
            rolling: true,
            playhead_ticks,
            ..Context::default()
        };
        {
            let (head, rest) = scratch.split_at_mut(BLOCK);
            let mut block = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &here,
                context,
            };
            device.process(&mut block);
        }
        left.extend_from_slice(&scratch[..take]);
        right.extend_from_slice(&scratch[BLOCK..BLOCK + take]);
        at += take;
    }
    (left, right)
}

/// ⛔ **Rule 1: a clean render** — every sample finite, none subnormal, none past [`CLIP`].
#[must_use]
pub fn clean(render: &Rendered) -> Vec<Finding> {
    let mut findings = Vec::new();
    let samples = || render.left.iter().chain(render.right.iter());
    if samples().any(|x| !x.is_finite()) {
        findings.push(Finding::NotFinite);
    }
    if samples().any(|x| x.is_subnormal()) {
        findings.push(Finding::Subnormal);
    }
    let peak = samples()
        .filter(|x| x.is_finite())
        .fold(0.0f64, |p, x| p.max(x.abs()));
    if peak > CLIP {
        findings.push(Finding::Clips { peak });
    }
    if peak < SILENT_PEAK {
        findings.push(Finding::Silent);
    }
    findings
}

/// Integrated loudness, LUFS (the studio's meter, BS.1770).
#[must_use]
pub fn lufs(render: &Rendered, rate: f64) -> f64 {
    #[allow(clippy::cast_possible_truncation)]
    let narrow = |x: &Vec<f64>| x.iter().map(|v| *v as f32).collect::<Vec<f32>>();
    #[allow(clippy::cast_possible_truncation)]
    let report = loudness::measure(&narrow(&render.left), &narrow(&render.right), rate as f32);
    f64::from(report.integrated)
}

/// ⛔ **Rule 2's window**: the dry phrase's loudness ± [`WINDOW_LU`].
#[must_use]
pub fn window(dry: &Rendered, rate: f64) -> (f64, f64) {
    let dry = lufs(dry, rate);
    (dry - WINDOW_LU, dry + WINDOW_LU)
}

/// ⛔ **Rule 2's window for `library`**: [`window`] of its dry phrase, or for an instrument —
/// played into silence, with no dry level to match — [`INSTRUMENT_LUFS`] ± [`WINDOW_LU`].
#[must_use]
pub fn window_of(library: &Library, dry: &Rendered, rate: f64) -> (f64, f64) {
    if library.category.plays_notes() {
        (INSTRUMENT_LUFS - WINDOW_LU, INSTRUMENT_LUFS + WINDOW_LU)
    } else {
        window(dry, rate)
    }
}

/// Rule 2 for one render.
#[must_use]
pub fn in_window(render: &Rendered, rate: f64, window: (f64, f64)) -> Option<Finding> {
    let lufs = lufs(render, rate);
    (!(lufs >= window.0 && lufs <= window.1)).then_some(Finding::Loudness { lufs, window })
}

/// ⛔ **The phrase `preset` is heard through**: its own when it names one, else its library's.
#[must_use]
pub fn phrase_of(library: &Library, preset: &FactoryPreset) -> Category {
    preset.phrase.unwrap_or(library.category)
}

/// One category's dry phrase and its integrated loudness, shared by every library heard
/// through it ([`Phrases::of_shared`]).
type Made = std::sync::Arc<(Category, Rendered, f64)>;

/// ⛔ **Every phrase a library's presets are heard through, each made once** — the library's
/// own and each preset's own ([`phrase_of`]) — with its integrated loudness.
pub struct Phrases {
    made: Vec<Made>,
}

impl Phrases {
    /// The phrases `library` needs, at `rate`.
    #[must_use]
    pub fn of(library: &Library, rate: f64) -> Self {
        Self::of_shared(library, rate, &mut Vec::new())
    }

    /// The phrases `library` needs, each taken from `made` when another library asked for it
    /// first. ⚠ A phrase is its category's and the rate's alone (`phrase::of`), so every library
    /// heard through it hears the same one, made once ([`check_all`]).
    fn of_shared(library: &Library, rate: f64, made: &mut Vec<Made>) -> Self {
        let mut wanted = vec![library.category];
        for preset in &library.presets {
            let category = phrase_of(library, preset);
            if !wanted.contains(&category) {
                wanted.push(category);
            }
        }
        let mine = wanted
            .into_iter()
            .map(|category| {
                if let Some(found) = made.iter().find(|one| one.0 == category) {
                    return std::sync::Arc::clone(found);
                }
                let (left, right) = phrase::of(category, rate);
                let dry = Rendered { left, right };
                let loudness = lufs(&dry, rate);
                let one = std::sync::Arc::new((category, dry, loudness));
                made.push(std::sync::Arc::clone(&one));
                one
            })
            .collect();
        Self { made: mine }
    }

    /// `category`'s phrase and its loudness (the library's when it was not asked for).
    fn find(&self, category: Category) -> &(Category, Rendered, f64) {
        self.made
            .iter()
            .find(|made| made.0 == category)
            .unwrap_or(&self.made[0])
    }

    /// `category`'s dry phrase.
    #[must_use]
    pub fn dry(&self, category: Category) -> &Rendered {
        &self.find(category).1
    }

    /// `category`'s dry phrase's integrated loudness, LUFS.
    #[must_use]
    pub fn lufs(&self, category: Category) -> f64 {
        self.find(category).2
    }
}

/// ⛔ **Rule 2's window for one preset**: its phrase's loudness ± [`WINDOW_LU`], or — for a
/// preset whose job is a level change — that loudness moved by its level, ± [`LEVEL_LU`]. A
/// phrase that plays notes is silence, so its loudness is [`INSTRUMENT_LUFS`] ([`window_of`]).
/// (A one-shot is held by its peak instead: [`in_peak_window`].)
#[must_use]
pub fn window_for(phrases: &Phrases, library: &Library, preset: &FactoryPreset) -> (f64, f64) {
    let own = phrase_of(library, preset);
    let dry = if own.plays_notes() {
        INSTRUMENT_LUFS
    } else {
        phrases.lufs(own)
    };
    match preset.level {
        Some(level) => (dry + level - LEVEL_LU, dry + level + LEVEL_LU),
        None => (dry - WINDOW_LU, dry + WINDOW_LU),
    }
}

/// ⛔ **Rule 2 for a one-shot** (TASK-673): its sample peak within [`PEAK_WINDOW_DB`] of
/// [`PERCUSSIVE_PEAK_DB`], and its true peak under [`TRUE_PEAK_CEILING_DB`] — the studio's own
/// BS.1770 meter for both.
#[must_use]
pub fn in_peak_window(render: &Rendered, rate: f64) -> Vec<Finding> {
    #[allow(clippy::cast_possible_truncation)]
    let narrow = |x: &Vec<f64>| x.iter().map(|v| *v as f32).collect::<Vec<f32>>();
    #[allow(clippy::cast_possible_truncation)]
    let report = loudness::measure(&narrow(&render.left), &narrow(&render.right), rate as f32);
    let window = (
        PERCUSSIVE_PEAK_DB - PEAK_WINDOW_DB,
        PERCUSSIVE_PEAK_DB + PEAK_WINDOW_DB,
    );
    let peak_db = f64::from(report.sample_peak_db);
    let mut findings = Vec::new();
    if !(peak_db >= window.0 && peak_db <= window.1) {
        findings.push(Finding::PeakLevel { peak_db, window });
    }
    let true_peak = f64::from(report.true_peak_db);
    if true_peak.is_nan() || true_peak > TRUE_PEAK_CEILING_DB {
        findings.push(Finding::TruePeak { db: true_peak });
    }
    findings
}

/// ⛔⛔ **How far a preset falls under its peak within [`ONE_SHOT_WITHIN`], its key held** —
/// what proves a one-shot ([`ONE_SHOT_FALL_DB`]). Middle C struck at velocity 100 and held for a
/// second; the level is each 10 ms stretch's power, and the fall is from the loudest stretch to
/// the loudest of those [`ONE_SHOT_WITHIN`] or more after it. A sound still swelling past the
/// end of the second has fallen nothing.
///
/// # Errors
/// The part's [`FactoryError`] when a value or its data is refused.
pub fn one_shot_fall_db(preset: &FactoryPreset, rate: f64) -> Result<f64, FactoryError> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = rate.round() as usize;
    let silence = Rendered {
        left: vec![0.0; frames],
        right: vec![0.0; frames],
    };
    let held = [phrase::PhraseNote {
        start: 0.0,
        beats: 2.0,
        note: 60,
        velocity: 100.0 / 127.0,
    }];
    let render = render_playing(&silence, &held, preset, rate)?;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let stretch = ((0.01 * rate).round() as usize).max(1);
    let levels: Vec<f64> = render
        .left
        .chunks(stretch)
        .zip(render.right.chunks(stretch))
        .map(|(l, r)| {
            let power: f64 = l.iter().zip(r).map(|(a, b)| a * a + b * b).sum();
            10.0 * (power / (2 * l.len()) as f64).max(1e-30).log10()
        })
        .collect();
    let (loudest_at, loudest) =
        levels
            .iter()
            .copied()
            .enumerate()
            .fold((0, f64::NEG_INFINITY), |best, (at, db)| {
                if db > best.1 {
                    (at, db)
                } else {
                    best
                }
            });
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let later = loudest_at + (ONE_SHOT_WITHIN / 0.01).round() as usize;
    Ok(levels
        .get(later..)
        .filter(|rest| !rest.is_empty())
        .map_or(0.0, |rest| {
            loudest - rest.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        }))
}

/// What two renders are compared by: each third-octave band's level, mid and side, the
/// correlation of the two channels, and each band group's dynamics.
#[derive(Clone, Debug)]
pub struct Features {
    /// The mid's bands, dB.
    pub mid_db: [f64; BANDS],
    /// The side's bands, dB.
    pub side_db: [f64; BANDS],
    /// −1 … 1.
    pub correlation: f64,
    /// Each band group's dynamics, lows first ([`GROUP_EDGES`]).
    pub dynamics: [Dynamics; GROUPS],
}

/// ⛔ **How one band group moves in time** — both channels' power together.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dynamics {
    /// Its mean level over the whole render, dB.
    pub level_db: f64,
    /// Its 50 ms levels' 95th percentile over their 10th, dB: loud moments against quiet ones.
    pub spread_db: f64,
    /// Its 50 ms levels' 95th percentile over their median, dB: how full the moments between
    /// the loud ones are — what a tail, a reverb's decay or an echo's repeats fill in.
    pub fill_db: f64,
    /// Its 5 ms levels' 99th percentile over its mean level, dB: how far its peaks stand out.
    pub crest_db: f64,
}

/// ⛔ **A render's features** — one transform over the whole of it, mid and side together.
#[must_use]
pub fn features(render: &Rendered, rate: f64) -> Features {
    let (mut lr, mut ll, mut rr) = (0.0, 0.0, 0.0);
    for (l, r) in render.left.iter().zip(&render.right) {
        lr += l * r;
        ll += l * l;
        rr += r * r;
    }
    let correlation = if ll + rr > 0.0 {
        lr / (ll * rr).sqrt().max(f64::MIN_POSITIVE)
    } else {
        1.0
    };
    let (mid_db, side_db) = bands_db(render, rate);
    Features {
        mid_db,
        side_db,
        correlation: correlation.clamp(-1.0, 1.0),
        dynamics: dynamics(render, rate),
    }
}

/// A two-pole Butterworth low- or high-pass (the cookbook biquad), run over a whole signal.
fn butterworth(signal: &[f64], hz: f64, rate: f64, high: bool) -> Vec<f64> {
    let w = std::f64::consts::TAU * hz / rate;
    let (sin, cos) = w.sin_cos();
    let alpha = sin / std::f64::consts::SQRT_2;
    let a0 = 1.0 + alpha;
    let (b0, b1) = if high {
        ((1.0 + cos) / 2.0, -(1.0 + cos))
    } else {
        ((1.0 - cos) / 2.0, 1.0 - cos)
    };
    let (b0, b1, b2, a1, a2) = (
        b0 / a0,
        b1 / a0,
        b0 / a0,
        -2.0 * cos / a0,
        (1.0 - alpha) / a0,
    );
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    signal
        .iter()
        .map(|&x| {
            let y = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            (x2, x1, y2, y1) = (x1, x, y1, y);
            y
        })
        .collect()
}

/// The `fraction` percentile of `values` (0 … 1), by the nearest rank.
fn percentile(values: &mut [f64], fraction: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let at = ((values.len() - 1) as f64 * fraction).round() as usize;
    values[at.min(values.len() - 1)]
}

/// Power in decibels, a silence held at −300 dB rather than minus infinity.
fn power_db(power: f64) -> f64 {
    10.0 * power.max(1e-30).log10()
}

/// ⛔ **Each band group's dynamics** ([`Dynamics`]): the render split by two-pole filters at
/// [`GROUP_EDGES`], each group's power (left and right together) read in 50 ms and in 5 ms
/// frames.
fn dynamics(render: &Rendered, rate: f64) -> [Dynamics; GROUPS] {
    let mut groups = [Dynamics::default(); GROUPS];
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (short, brief) = (
        ((SHORT_SECONDS * rate).round() as usize).max(1),
        ((BRIEF_SECONDS * rate).round() as usize).max(1),
    );
    for (group, slot) in groups.iter_mut().enumerate() {
        let band = |signal: &[f64]| {
            let mut out = signal.to_vec();
            if group > 0 {
                out = butterworth(&out, GROUP_EDGES[group - 1], rate, true);
            }
            if group < GROUP_EDGES.len() {
                out = butterworth(&out, GROUP_EDGES[group], rate, false);
            }
            out
        };
        let (left, right) = (band(&render.left), band(&render.right));
        let power: Vec<f64> = left
            .iter()
            .zip(&right)
            .map(|(l, r)| l * l + r * r)
            .collect();
        let framed = |length: usize| -> Vec<f64> {
            power
                .chunks(length)
                .map(|frame| {
                    #[allow(clippy::cast_precision_loss)]
                    let mean = frame.iter().sum::<f64>() / frame.len() as f64;
                    power_db(mean)
                })
                .collect()
        };
        #[allow(clippy::cast_precision_loss)]
        let level_db = power_db(power.iter().sum::<f64>() / power.len().max(1) as f64);
        let mut shorts = framed(short);
        let mut briefs = framed(brief);
        let loud = percentile(&mut shorts, 0.95);
        *slot = Dynamics {
            level_db,
            fill_db: loud - percentile(&mut shorts, 0.50),
            spread_db: loud - percentile(&mut shorts, 0.10),
            crest_db: percentile(&mut briefs, 0.99) - level_db,
        };
    }
    groups
}

/// The render's mid and side in the analysers' third-octave bands ([`crate::analysis`]), in dB.
///
/// ⚠ **One transform for the two.** Both are real, so the mid goes in as the real part and the
/// side as the imaginary, `z = mid + i·side`, and a real signal's spectrum mirrors itself: with
/// `Z̄` the conjugate, `MID[k] = (Z[k] + Z̄[N−k]) / 2` and `SIDE[k] = (Z[k] − Z̄[N−k]) / 2i`
/// (bin 0 its own mirror).
fn bands_db(render: &Rendered, rate: f64) -> ([f64; BANDS], [f64; BANDS]) {
    let mut data: Vec<Complex> = render
        .left
        .iter()
        .zip(&render.right)
        .map(|(l, r)| Complex::new(0.5 * (l + r), 0.5 * (l - r)))
        .collect();
    let size = data.len().next_power_of_two().max(2);
    data.resize(size, Complex::ZERO);
    fft::transform(&mut data);
    // |Z[k] ± Z̄[N−k]|² is four times each one's power: the quarter is the calibration below.
    let (mid, side): (Vec<f64>, Vec<f64>) = (0..size / 2)
        .map(|bin| {
            let (z, mirror) = (data[bin], data[(size - bin) % size]);
            (
                Complex::new(z.re + mirror.re, z.im - mirror.im).norm_sqr(),
                Complex::new(z.re - mirror.re, z.im + mirror.im).norm_sqr(),
            )
        })
        .unzip();
    let bands = |power: &[f64]| {
        let mut bands = BandEnergies::default();
        bands.fill(power, 0.25, |bin| bin_hz(bin, size, rate));
        bands.db
    };
    (bands(&mid), bands(&side))
}

/// A transform bin's centre, in hertz.
#[allow(clippy::cast_precision_loss)]
fn bin_hz(bin: usize, size: usize, rate: f64) -> f64 {
    bin as f64 * rate / size as f64
}

/// ⛔ **Rule 3: whether two renders are one preset counted twice** — [`distance`] under 1.
#[must_use]
pub fn alike(a: &Features, b: &Features) -> bool {
    distance(a, b) < 1.0
}

/// ⛔ **How far apart two renders are, in the gate's own units**: the largest of each measure's
/// difference over its threshold — the widest band over [`BAND_DB_APART`], the correlation over
/// [`CORRELATION_APART`], and each band group's spread and fill over [`SPREAD_DB_APART`] and
/// crest over [`CREST_DB_APART`]. Under 1 on every measure is one preset counted twice ([`alike`]); a
/// generator reads how near it came. ⚠ Only bands within [`BAND_FLOOR_DB`] of either render's
/// loudest, and band groups within [`GROUP_FLOOR_DB`] of the louder render's loudest group, are
/// compared: two noise floors that differ say nothing about two presets.
#[must_use]
pub fn distance(a: &Features, b: &Features) -> f64 {
    let (spectrum, correlation) = spectral_distance(a, b);
    spectrum.max(correlation).max(dynamic_distance(a, b))
}

/// The spectrum's and the correlation's part of [`distance`], each in its threshold's units —
/// rule 3 as it stood before Phase M12 added the dynamics.
#[must_use]
pub fn spectral_distance(a: &Features, b: &Features) -> (f64, f64) {
    let loudest = a
        .mid_db
        .iter()
        .chain(&a.side_db)
        .chain(&b.mid_db)
        .chain(&b.side_db)
        .fold(f64::NEG_INFINITY, |m, x| m.max(*x));
    let floor = loudest - BAND_FLOOR_DB;
    let widest = |x: &[f64; BANDS], y: &[f64; BANDS]| {
        x.iter()
            .zip(y)
            .filter(|(p, q)| **p > floor || **q > floor)
            .fold(0.0f64, |m, (p, q)| m.max((p - q).abs()))
    };
    (
        widest(&a.mid_db, &b.mid_db).max(widest(&a.side_db, &b.side_db)) / BAND_DB_APART,
        (a.correlation - b.correlation).abs() / CORRELATION_APART,
    )
}

/// The dynamics' part of [`distance`], in the thresholds' units.
#[must_use]
pub fn dynamic_distance(a: &Features, b: &Features) -> f64 {
    let loudest = a
        .dynamics
        .iter()
        .chain(&b.dynamics)
        .fold(f64::NEG_INFINITY, |m, g| m.max(g.level_db));
    a.dynamics
        .iter()
        .zip(&b.dynamics)
        .filter(|(p, q)| p.level_db.max(q.level_db) > loudest - GROUP_FLOOR_DB)
        .fold(0.0f64, |m, (p, q)| {
            m.max((p.spread_db - q.spread_db).abs() / SPREAD_DB_APART)
                .max((p.fill_db - q.fill_db).abs() / SPREAD_DB_APART)
                .max((p.crest_db - q.crest_db).abs() / CREST_DB_APART)
        })
}

/// ⛔ **Rule 4: described** — every tag kind filled, one to eight macros, each on a control of
/// the device it names (the chain's first when it names none).
#[must_use]
pub fn described(preset: &FactoryPreset, chain: &[String]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (what, tags) in [
        ("type", &preset.tags.kind),
        ("genre", &preset.tags.genre),
        ("character", &preset.tags.character),
    ] {
        if tags.iter().all(|tag| tag.trim().is_empty()) {
            findings.push(Finding::Undescribed { what });
        }
    }
    if preset.macros.is_empty() || preset.macros.len() > 8 {
        findings.push(Finding::Macros {
            count: preset.macros.len(),
        });
    }
    for m in &preset.macros {
        let device = m
            .device
            .as_deref()
            .or_else(|| chain.first().map(String::as_str));
        let known = device
            .filter(|device| chain.iter().any(|c| c == device))
            .and_then(registry::find)
            .and_then(|spec| spec.index_of(&m.param))
            .is_some();
        if !known || m.label.trim().is_empty() {
            findings.push(Finding::BadMacro {
                param: m.param.clone(),
            });
        }
    }
    findings
}

/// ⛔ **Rule 6: where it came from** — `midi-master-library@<tag>` or `code:<generator>`, and
/// nothing else.
#[must_use]
pub fn provenance(value: &str) -> Option<Finding> {
    let ok = |rest: &str, allowed: fn(char) -> bool| !rest.is_empty() && rest.chars().all(allowed);
    let fine = value
        .strip_prefix("midi-master-library@")
        .is_some_and(|tag| ok(tag, |c| c.is_ascii_alphanumeric() || "._-".contains(c)))
        || value.strip_prefix("code:").is_some_and(|generator| {
            ok(generator, |c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'
            })
        });
    (!fine).then(|| Finding::Provenance {
        value: value.to_owned(),
    })
}

/// ⛔ **What rule 3 hears one preset by**: its render through its library's phrase, and through
/// its own when that is another ([`phrase_of`]).
#[derive(Clone, Debug)]
pub struct Heard {
    /// The phrase it is for.
    pub phrase: Category,
    /// Its render through the library's phrase.
    pub library: Features,
    /// Its render through its own phrase, when that is not the library's.
    pub own: Option<Features>,
}

/// ⛔ **The comparisons rule 3 makes between two presets**: through the library's phrase always,
/// and through their own phrase too when they share one that is not the library's — each a pair
/// of features, the library's first.
#[must_use]
pub fn comparisons<'a>(a: &'a Heard, b: &'a Heard) -> Vec<(&'a Features, &'a Features)> {
    let mut pairs = vec![(&a.library, &b.library)];
    if a.phrase == b.phrase {
        if let (Some(x), Some(y)) = (&a.own, &b.own) {
            pairs.push((x, y));
        }
    }
    pairs
}

/// ⛔ **How far apart two heard presets are**: the nearer of rule 3's comparisons
/// ([`comparisons`]), in the gate's units — alike on either is one preset counted twice.
#[must_use]
pub fn heard_distance(a: &Heard, b: &Heard) -> f64 {
    comparisons(a, b)
        .into_iter()
        .map(|(x, y)| distance(x, y))
        .fold(f64::INFINITY, f64::min)
}

/// ⛔ **Rule 3 for two heard presets** — [`heard_distance`] under 1.
#[must_use]
pub fn heard_alike(a: &Heard, b: &Heard) -> bool {
    heard_distance(a, b) < 1.0
}

/// ⛔ **One preset rendered and measured alone** — what can run beside the others.
#[derive(Clone, Debug)]
pub struct Alone {
    /// Rules 1 and 2 on its own phrase's render, and a broken number in its library-phrase one.
    pub findings: Vec<Finding>,
    /// Its own phrase's render's integrated loudness, LUFS.
    pub lufs: f64,
    /// That render's loudest sample.
    pub peak: f64,
    /// What rule 3 compares it by, when it rendered finite.
    pub heard: Option<Heard>,
}

/// ⛔ **`library`'s preset `at`, rendered through its own phrase and (when that is another)
/// through the library's** ([`Phrases`]), and held to rules 1 and 2.
#[must_use]
pub fn alone(library: &Library, phrases: &Phrases, at: usize, rate: f64) -> Alone {
    let preset = &library.presets[at];
    let broken = |error: FactoryError| Alone {
        findings: vec![Finding::Broken {
            detail: error.to_string(),
        }],
        lufs: f64::NAN,
        peak: f64::NAN,
        heard: None,
    };
    let own = phrase_of(library, preset);
    // ⚠ An instrument's phrase is notes into silence (TASK-673): each render plays its phrase's.
    let rendered = match render_playing(phrases.dry(own), phrase::notes_of(own), preset, rate) {
        Ok(rendered) => rendered,
        Err(error) => return broken(error),
    };
    let mut findings = clean(&rendered);
    let peak = rendered
        .left
        .iter()
        .chain(&rendered.right)
        .filter(|x| x.is_finite())
        .fold(0.0f64, |p, x| p.max(x.abs()));
    if findings.contains(&Finding::NotFinite) {
        return Alone {
            findings,
            lufs: f64::NAN,
            peak,
            heard: None,
        };
    }
    let loudness = lufs(&rendered, rate);
    if preset.category_in(library) == Category::Percussive {
        // ⛔ Matched by its peak — once the gate has proved it a one-shot (TASK-673).
        findings.extend(in_peak_window(&rendered, rate));
        match one_shot_fall_db(preset, rate) {
            Ok(fall_db) if fall_db >= ONE_SHOT_FALL_DB => {}
            Ok(fall_db) => findings.push(Finding::NotOneShot { fall_db }),
            Err(error) => findings.push(Finding::Broken {
                detail: error.to_string(),
            }),
        }
    } else if let Some(finding) = in_window(&rendered, rate, window_for(phrases, library, preset)) {
        findings.push(finding);
    }
    let mine = features(&rendered, rate);
    let heard = if own == library.category {
        Some(Heard {
            phrase: own,
            library: mine,
            own: None,
        })
    } else {
        // ⚠ The library's phrase is not this preset's material, so its level and its peaks there
        // say nothing; a number that is not finite, or a subnormal one, is a fault anywhere.
        let there = match render_playing(
            phrases.dry(library.category),
            phrase::notes_of(library.category),
            preset,
            rate,
        ) {
            Ok(there) => there,
            Err(error) => return broken(error),
        };
        let faults: Vec<Finding> = clean(&there)
            .into_iter()
            .filter(|f| matches!(f, Finding::NotFinite | Finding::Subnormal))
            .filter(|f| !findings.contains(f))
            .collect();
        let finite = !faults.contains(&Finding::NotFinite);
        findings.extend(faults);
        finite.then(|| Heard {
            phrase: own,
            library: features(&there, rate),
            own: Some(mine),
        })
    };
    Alone {
        findings,
        lufs: loudness,
        peak,
        heard,
    }
}

/// ⛔⛔ **THE WHOLE GATE OVER ONE LIBRARY** — every preset's findings, by name. (Whose names
/// they are is the clean-room gate's: `tests/the_clean_room.rs`.) ⚠ Each phrase is made once
/// ([`Phrases`]); the renders run side by side (`crate::testing::in_parallel`); the near-copy
/// comparison runs after, in the library's order, so the first of two alike is the one kept — ▶
/// one render after another took a minute and a half over the pair's 112.
#[must_use]
pub fn check(library: &Library, rate: f64) -> Vec<(String, Finding)> {
    check_all(std::slice::from_ref(library), rate)
        .pop()
        .unwrap_or_default()
}

/// ⛔⛔ **THE WHOLE GATE OVER EVERY LIBRARY AT ONCE** — each library's findings, in the
/// libraries' order, exactly as [`check`] gives one library alone. ⚠ Every preset of every
/// library renders in ONE pool (`crate::testing::in_parallel`), the largest libraries first so
/// the pool's tail is the small ones', and each phrase is made once for every library heard
/// through it ([`Phrases::of_shared`]). ▶ One library at a time, the pool waited on each
/// library's slowest render before the next began: 676's check (2026-11-22) timed the gate at
/// 1,182 s, the whole of `cargo test`'s run beside it. ⚠ The findings pass is each library's own,
/// in its order, after every render: the first of two alike is still the one kept.
#[must_use]
pub fn check_all(libraries: &[Library], rate: f64) -> Vec<Vec<(String, Finding)>> {
    let mut made = Vec::new();
    let phrases: Vec<Phrases> = libraries
        .iter()
        .map(|library| Phrases::of_shared(library, rate, &mut made))
        .collect();
    let mut items: Vec<(usize, usize)> = libraries
        .iter()
        .enumerate()
        .flat_map(|(which, library)| (0..library.presets.len()).map(move |at| (which, at)))
        .collect();
    items.sort_by_key(|(which, at)| {
        (
            std::cmp::Reverse(libraries[*which].presets.len()),
            *which,
            *at,
        )
    });
    let rendered = crate::testing::in_parallel(&items, |(which, at)| {
        Some((
            *which,
            *at,
            alone(&libraries[*which], &phrases[*which], *at, rate),
        ))
    });
    let mut by_library: Vec<Vec<(usize, Alone)>> = libraries.iter().map(|_| Vec::new()).collect();
    for (which, at, one) in rendered {
        by_library[which].push((at, one));
    }
    libraries
        .iter()
        .zip(by_library)
        .map(|(library, renders)| findings_of(library, renders))
        .collect()
}

/// One library's findings from its presets' renders (`at`, its render), in the library's order.
fn findings_of(library: &Library, mut renders: Vec<(usize, Alone)>) -> Vec<(String, Finding)> {
    renders.sort_by_key(|(at, _)| *at);
    let mut findings = Vec::new();
    let mut seen: Vec<(String, Heard)> = Vec::new();
    let mut names = std::collections::BTreeSet::new();
    for ((_, rendered), preset) in renders.into_iter().zip(&library.presets) {
        let mut found = |finding: Finding| findings.push((preset.name.clone(), finding));
        if !names.insert(preset.name.clone()) {
            found(Finding::DuplicateName);
        }
        if let Some(finding) = provenance(&preset.provenance) {
            found(finding);
        }
        for finding in described(preset, &library.chain) {
            found(finding);
        }
        for finding in rendered.findings {
            found(finding);
        }
        if let Some(mine) = rendered.heard {
            if let Some((other, _)) = seen.iter().find(|(_, theirs)| heard_alike(&mine, theirs)) {
                found(Finding::NearCopy { of: other.clone() });
            }
            seen.push((preset.name.clone(), mine));
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::factory::{parse, Category};

    const RATE: f64 = 48_000.0;

    /// A library of Wavelyne Utility presets — Wavelyne Utility, a device every build has — with `presets`
    /// as its `[[preset]]` tables.
    fn utility_library(presets: &str) -> Library {
        let text = format!("[library]\ndevice = \"utility\"\ncategory = \"stereo\"\n{presets}");
        parse("planted", &text).expect("the planted library parses")
    }

    fn preset(name: &str, provenance: &str, set: &str) -> String {
        format!(
            "[[preset]]\nname = \"{name}\"\ntags = {{ type = [\"bus\"], genre = [\"any\"], character = [\"clean\"] }}\n\
             macros = [{{ label = \"Level\", param = \"gain\" }}]\nprovenance = \"{provenance}\"\n[preset.set]\n{set}\n"
        )
    }

    /// ⛔⛔ **Every library at once is every library one at a time** (676's check, 2026-11-22: the
    /// gate in one pool, [`check_all`]): each library's findings, in the libraries' order, the
    /// same as [`check`] gives it alone — near-copies still within a library, never across two.
    #[test]
    fn every_library_at_once_finds_what_each_finds_alone() {
        let first = utility_library(
            &[
                preset("Good Width", "code:planted", "width = 150.0"),
                preset("Hot", "code:planted", "gain = 24.0"),
                preset("Twin A", "code:planted", "gain = -1.0\nwidth = 80.0"),
                preset("Twin B", "code:planted", "gain = -1.1\nwidth = 80.0"),
            ]
            .concat(),
        );
        // ⚠ The same twin in a second library: alike across libraries is no finding.
        let second = utility_library(
            &[
                preset("Twin A", "code:planted", "gain = -1.0\nwidth = 80.0"),
                preset(
                    "Borrowed",
                    "sample:a-sample-site/12345",
                    "gain = 2.0\nwidth = 120.0",
                ),
            ]
            .concat(),
        );
        let together = check_all(&[first.clone(), second.clone()], RATE);
        assert_eq!(together, vec![check(&first, RATE), check(&second, RATE)]);
        assert!(!together[0].is_empty() && !together[1].is_empty());
    }

    /// ⛔⛔ **TASK-604's Verify: four planted failures, each caught by its own rule** — a silent
    /// preset, a clipping one, two near-identical, and an outside sample's provenance — while a
    /// good preset beside them passes.
    #[test]
    fn the_gate_catches_every_planted_failure_and_passes_a_good_preset() {
        // ⚠ Silent as Wavelyne Utility can be: its gain and its mid trim both at −24 dB and the side gone,
        // 48 dB under the phrase — nothing a producer browsing would hear.
        let presets = [
            preset("Good Width", "code:planted", "width = 150.0"),
            preset(
                "Silent",
                "code:planted",
                "gain = -24.0\nmid_trim = -24.0\nwidth = 0.0",
            ),
            preset("Hot", "code:planted", "gain = 24.0"),
            preset("Twin A", "code:planted", "gain = -1.0\nwidth = 80.0"),
            preset("Twin B", "code:planted", "gain = -1.1\nwidth = 80.0"),
            preset(
                "Borrowed",
                "sample:a-sample-site/12345",
                "gain = 2.0\nwidth = 120.0",
            ),
        ]
        .concat();
        let library = utility_library(&presets);
        let findings = check(&library, RATE);
        let of = |name: &str| -> Vec<&Finding> {
            findings
                .iter()
                .filter(|(n, _)| n == name)
                .map(|(_, f)| f)
                .collect()
        };
        assert!(
            of("Good Width").is_empty(),
            "the good preset: {:?}",
            of("Good Width")
        );
        assert!(
            of("Silent")
                .iter()
                .any(|f| matches!(f, Finding::Loudness { .. })),
            "the silent preset: {:?}",
            of("Silent")
        );
        assert!(
            of("Hot").iter().any(|f| matches!(f, Finding::Clips { .. })),
            "the clipping preset: {:?}",
            of("Hot")
        );
        assert_eq!(
            of("Twin B"),
            vec![&Finding::NearCopy {
                of: "Twin A".to_owned()
            }]
        );
        assert!(
            of("Twin A").is_empty(),
            "the first of two twins is not the copy"
        );
        assert_eq!(
            of("Borrowed"),
            vec![&Finding::Provenance {
                value: "sample:a-sample-site/12345".to_owned()
            }]
        );
    }

    /// A utility preset of `set`, heard through `phrase` (none: the library's) and declaring
    /// `level`.
    fn heard_preset(name: &str, phrase: Option<&str>, level: Option<f64>, set: &str) -> String {
        let phrase = phrase.map_or_else(String::new, |p| format!("phrase = \"{p}\"\n"));
        let level = level.map_or_else(String::new, |db| format!("level = {db:?}\n"));
        format!(
            "[[preset]]\nname = \"{name}\"\n{phrase}{level}tags = {{ type = [\"bus\"], genre = [\"any\"], character = [\"clean\"] }}\n\
             macros = [{{ label = \"Level\", param = \"gain\" }}]\nprovenance = \"code:planted\"\n[preset.set]\n{set}\n"
        )
    }

    /// The findings `check` has for `name`.
    fn findings_of<'a>(findings: &'a [(String, Finding)], name: &str) -> Vec<&'a Finding> {
        findings
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, f)| f)
            .collect()
    }

    /// ⛔⛔ **A preset's own phrase holds its rules 1 and 2** (TASK-634): turned down 5 dB, a
    /// preset is in no phrase's window, and the window it is caught against is the one of the
    /// phrase it names — the drums', not the library's.
    #[test]
    fn a_preset_is_held_to_the_window_of_the_phrase_it_names() {
        let library = utility_library(
            &[
                heard_preset("On The Drums", Some("drums"), None, "width = 120.0"),
                heard_preset(
                    "Too Quiet There",
                    Some("drums"),
                    None,
                    "gain = -5.0\nwidth = 80.0",
                ),
            ]
            .concat(),
        );
        let findings = check(&library, RATE);
        assert!(
            findings_of(&findings, "On The Drums").is_empty(),
            "{findings:?}"
        );
        let (left, right) = phrase::drums(RATE);
        let drums = lufs(&Rendered { left, right }, RATE);
        match findings_of(&findings, "Too Quiet There").as_slice() {
            [Finding::Loudness { window, .. }] => {
                assert!((window.0 - (drums - WINDOW_LU)).abs() < 1e-9, "{window:?}");
                assert!((window.1 - (drums + WINDOW_LU)).abs() < 1e-9, "{window:?}");
            }
            other => panic!("{other:?}"),
        }
    }

    /// ⛔⛔ **One setting filed under two phrases is still one preset**: rule 3 hears both
    /// through the library's phrase, whatever each names — and two of one phrase through it too.
    #[test]
    fn one_setting_under_two_phrases_is_still_one_preset() {
        let library = utility_library(
            &[
                heard_preset("For Keys", Some("keys"), None, "width = 150.0"),
                heard_preset("For Guitar", Some("guitar"), None, "width = 151.0"),
                heard_preset("Vocal A", Some("vocal"), None, "width = 60.0"),
                heard_preset("Vocal B", Some("vocal"), None, "width = 60.5"),
            ]
            .concat(),
        );
        let findings = check(&library, RATE);
        assert_eq!(
            findings_of(&findings, "For Guitar"),
            vec![&Finding::NearCopy {
                of: "For Keys".to_owned()
            }]
        );
        assert_eq!(
            findings_of(&findings, "Vocal B"),
            vec![&Finding::NearCopy {
                of: "Vocal A".to_owned()
            }]
        );
        assert!(
            findings_of(&findings, "For Keys").is_empty(),
            "{findings:?}"
        );
        assert!(findings_of(&findings, "Vocal A").is_empty(), "{findings:?}");
    }

    /// ⛔⛔ **A level that is a preset's job is held to that level, narrowly**: a −6 dB trim that
    /// says so passes; a trim that says −3 and lands near −7, a trim 0.8 dB off its word (one
    /// side's polarity flipped, which keeps each channel's power: no copy, and no louder), and a
    /// trim that says nothing (held to the ±3 LU window as ever) are each caught, for their level
    /// alone.
    #[test]
    fn a_declared_level_is_held_to_its_level_narrowly() {
        let library = utility_library(
            &[
                heard_preset("Trim Six", None, Some(-6.0), "gain = -6.0"),
                heard_preset("Says Three", None, Some(-3.0), "gain = -6.0\nwidth = 0.0"),
                heard_preset(
                    "Nearly Six",
                    None,
                    Some(-6.0),
                    "gain = -5.2\ninvert_l = 1.0",
                ),
                heard_preset("Says Nothing", None, None, "gain = -6.0\nwidth = 160.0"),
            ]
            .concat(),
        );
        let findings = check(&library, RATE);
        assert!(
            findings_of(&findings, "Trim Six").is_empty(),
            "{findings:?}"
        );
        for caught in ["Says Three", "Nearly Six", "Says Nothing"] {
            assert!(
                matches!(
                    findings_of(&findings, caught).as_slice(),
                    [Finding::Loudness { .. }]
                ),
                "{caught}: {findings:?}"
            );
        }
    }

    /// ⛔⛔ TASK-673: **an instrument's preset is played its phrase**, measured against the
    /// instrument window, and one that makes no sound is caught as silent.
    #[test]
    fn an_instrument_preset_is_played_its_notes_and_a_silent_one_is_caught() {
        let text = "[library]\ndevice = \"wavetable\"\ncategory = \"instrument\"\n\
                    [[preset]]\nname = \"Plays\"\nprovenance = \"code:planted\"\n\
                    tags = { type = [\"lead\"], genre = [\"any\"], character = [\"plain\"] }\n\
                    macros = [{ label = \"Level\", param = \"level\" }]\n[preset.set]\n\
                    [[preset]]\nname = \"Mute\"\nprovenance = \"code:planted\"\n\
                    tags = { type = [\"lead\"], genre = [\"any\"], character = [\"plain\"] }\n\
                    macros = [{ label = \"Level\", param = \"level\" }]\n[preset.set]\n\
                    osc1_on = 0.0\n";
        let library = parse("wavetable", text).expect("it parses");
        let dry = dry_phrase(&library, RATE);
        assert_eq!(
            window_of(&library, &dry, RATE),
            (INSTRUMENT_LUFS - WINDOW_LU, INSTRUMENT_LUFS + WINDOW_LU)
        );
        let notes = phrase::notes_of(library.category);
        let plays = render_playing(&dry, notes, &library.presets[0], RATE).expect("it renders");
        assert!(
            !clean(&plays).contains(&Finding::Silent),
            "the default patch plays"
        );
        assert!(lufs(&plays, RATE) > -40.0, "{} LUFS", lufs(&plays, RATE));
        let findings = check(&library, RATE);
        assert!(
            findings
                .iter()
                .any(|(name, f)| name == "Mute" && *f == Finding::Silent),
            "{findings:?}"
        );
        assert!(
            !findings
                .iter()
                .any(|(name, f)| name == "Plays" && *f == Finding::Silent),
            "{findings:?}"
        );
    }

    /// A wavetable library of `presets`, each `(name, extra lines, controls)`.
    fn wavetable_library(presets: &[(&str, &str, &str)]) -> Library {
        let mut text =
            String::from("[library]\ndevice = \"wavetable\"\ncategory = \"instrument\"\n");
        for (name, extra, set) in presets {
            text.push_str(&format!(
                "[[preset]]\nname = \"{name}\"\nprovenance = \"code:planted\"\n\
                 tags = {{ type = [\"drums\"], genre = [\"any\"], character = [\"plain\"] }}\n\
                 macros = [{{ label = \"Level\", param = \"level\" }}]\n{extra}\n[preset.set]\n{set}\n"
            ));
        }
        parse("wavetable", &text).expect("the planted library parses")
    }

    /// ⛔⛔ TASK-673: **the tag `percussive` is proved, never trusted** — a pad tagged a one-shot
    /// is caught; a struck hit is matched by its sample peak, not its loudness, and caught when
    /// its peak is out of the window.
    #[test]
    fn a_pad_tagged_percussive_is_caught_and_a_struck_hit_is_matched_by_its_peak() {
        let struck =
            "env1_attack = 0.0\nenv1_decay = 60.0\nenv1_sustain = 0.0\nenv1_release = 60.0";
        // The hit's sample peak at its default level, to set it where the window wants it.
        let probe = wavetable_library(&[("Probe", "category = \"percussive\"", struck)]);
        let notes = phrase::notes_of(Category::Percussive);
        let dry = dry_phrase(&probe, RATE);
        let render = render_playing(&dry, notes, &probe.presets[0], RATE).expect("it renders");
        let peak = render
            .left
            .iter()
            .chain(&render.right)
            .fold(0.0_f64, |p, x| p.max(x.abs()));
        let level = (PERCUSSIVE_PEAK_DB - 1.0 - 20.0 * peak.log10()).clamp(-48.0, 12.0);
        let matched = format!("{struck}\nlevel = {level:.2}");
        let quiet = format!("{struck}\nlevel = {:.2}", level - 20.0);
        let library = wavetable_library(&[
            (
                "Tagged Pad",
                "category = \"percussive\"",
                "env1_attack = 200.0\nenv1_sustain = 100.0",
            ),
            ("Matched Hit", "category = \"percussive\"", &matched),
            ("Quiet Hit", "category = \"percussive\"", &quiet),
        ]);
        let findings = check(&library, RATE);
        let of = |name: &str| -> Vec<&Finding> {
            findings
                .iter()
                .filter(|(n, _)| n == name)
                .map(|(_, f)| f)
                .collect()
        };
        assert!(
            of("Tagged Pad")
                .iter()
                .any(|f| matches!(f, Finding::NotOneShot { .. })),
            "a pad tagged percussive: {:?}",
            of("Tagged Pad")
        );
        assert!(
            of("Matched Hit").is_empty(),
            "the matched hit: {:?}",
            of("Matched Hit")
        );
        assert!(
            of("Quiet Hit")
                .iter()
                .any(|f| matches!(f, Finding::PeakLevel { .. })),
            "the quiet hit: {:?}",
            of("Quiet Hit")
        );
        assert!(
            !findings
                .iter()
                .any(|(_, f)| matches!(f, Finding::Loudness { .. })),
            "a one-shot is not held to the loudness window: {findings:?}"
        );
    }

    /// ⛔ A preset's own category plays notes, in a library that plays notes — or the phrase it
    /// would be measured by is not its library's.
    #[test]
    fn a_preset_s_own_category_plays_its_library_s_notes() {
        let text =
            "[library]\ndevice = \"utility\"\ncategory = \"stereo\"\n[[preset]]\nname = \"x\"\n\
                    category = \"percussive\"\nprovenance = \"code:planted\"\n[preset.set]\n";
        assert!(matches!(
            parse("t", text),
            Err(FactoryError::Malformed { .. })
        ));
    }

    #[test]
    fn an_undescribed_preset_and_a_macro_on_nothing_are_caught() {
        let text = "[[preset]]\nname = \"Bare\"\nprovenance = \"code:planted\"\n\
                    macros = [{ label = \"Ghost\", param = \"no_such_control\" }]\n[preset.set]\n";
        let library = utility_library(text);
        let findings = described(&library.presets[0], &library.chain);
        assert!(findings.contains(&Finding::Undescribed { what: "type" }));
        assert!(findings.contains(&Finding::Undescribed { what: "genre" }));
        assert!(findings.contains(&Finding::Undescribed { what: "character" }));
        assert!(findings.contains(&Finding::BadMacro {
            param: "no_such_control".to_owned()
        }));
    }

    #[test]
    fn provenance_is_the_library_or_code_and_nothing_else() {
        assert_eq!(provenance("code:wavelyne-authored"), None);
        assert_eq!(provenance("midi-master-library@shared-v27"), None);
        for bad in [
            "",
            "code:",
            "code:Has Caps",
            "midi-master-library@",
            "sample:x",
            "ir:hall.wav",
            "preset:famous",
        ] {
            assert!(provenance(bad).is_some(), "{bad:?} passed");
        }
    }

    #[test]
    fn a_name_used_twice_is_caught() {
        let presets = [
            preset("Same", "code:planted", "width = 60.0"),
            preset("Same", "code:planted", "width = 190.0"),
        ]
        .concat();
        let library = utility_library(&presets);
        let findings = check(&library, RATE);
        assert!(findings.iter().any(|(_, f)| f == &Finding::DuplicateName));
    }

    /// ⛔ The one transform over mid and side reads what a transform of each alone reads.
    #[test]
    fn mid_and_side_through_one_transform_read_as_each_through_its_own() {
        let (left, right) = phrase::stereo(RATE);
        let render = Rendered {
            left: left[..48_000].to_vec(),
            right: right[..48_000].to_vec(),
        };
        let own_transform = |signal: &dyn Fn(f64, f64) -> f64| -> [f64; BANDS] {
            let size = render.left.len().next_power_of_two();
            let mut data = vec![Complex::ZERO; size];
            for ((slot, l), r) in data.iter_mut().zip(&render.left).zip(&render.right) {
                *slot = Complex::new(signal(*l, *r), 0.0);
            }
            fft::transform(&mut data);
            let power: Vec<f64> = data[..size / 2].iter().map(|z| z.norm_sqr()).collect();
            let mut bands = BandEnergies::default();
            bands.fill(&power, 1.0, |bin| bin_hz(bin, size, RATE));
            bands.db
        };
        let (mid, side) = bands_db(&render, RATE);
        for (one, own) in [
            (mid, own_transform(&|l, r| 0.5 * (l + r))),
            (side, own_transform(&|l, r| 0.5 * (l - r))),
        ] {
            for (a, b) in one.iter().zip(&own) {
                assert!((a - b).abs() < 1e-6, "{one:?}\n{own:?}");
            }
        }
    }

    /// A Wavelyne Compressor preset with `set` as its controls.
    fn compressor(set: &str) -> FactoryPreset {
        let text = format!(
            "[library]\ndevice = \"compressor\"\ncategory = \"mix\"\n[[preset]]\nname = \"C\"\n\
             provenance = \"code:planted\"\n[preset.set]\n{set}\n"
        );
        parse("planted", &text)
            .expect("the planted library parses")
            .presets
            .remove(0)
    }

    /// ⛔ **A signal that moves in time and holds still in frequency**: white noise in two bursts
    /// a second, each 12 dB over the bed and 250 ms long — so any two renders of it through a
    /// broadband compressor, level-matched, keep one long-term spectrum and differ only in how
    /// they move.
    fn bursts() -> Rendered {
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        let mut white = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            #[allow(clippy::cast_precision_loss)]
            let unit = (state >> 11) as f64 / (1u64 << 53) as f64;
            unit.mul_add(2.0, -1.0)
        };
        let (left, right): (Vec<f64>, Vec<f64>) = (0..384_000)
            .map(|n| {
                let in_burst = n % 24_000 < 12_000;
                let gain = if in_burst { 0.25 } else { 0.063 };
                (gain * white(), gain * white())
            })
            .unzip();
        Rendered { left, right }
    }

    /// Two presets' renders of [`bursts`], the second scaled to the first's loudness, as features.
    fn matched_pair(a: &str, b: &str) -> (Features, Features) {
        let dry = bursts();
        let first = render(&dry, &compressor(a), RATE).expect("renders");
        let mut second = render(&dry, &compressor(b), RATE).expect("renders");
        let gain = 10f64.powf((lufs(&first, RATE) - lufs(&second, RATE)) / 20.0);
        for x in second.left.iter_mut().chain(second.right.iter_mut()) {
            *x *= gain;
        }
        (features(&first, RATE), features(&second, RATE))
    }

    const BASE: &str = "threshold = -24.0\nratio = 4.0\nattack = 10.0\nrelease = 150.0";

    /// ⛔ The same render twice is one preset, and turning one down changes nothing about how it
    /// moves: the spread and the crest are levels against levels.
    #[test]
    fn identical_renders_are_alike_and_a_level_change_leaves_the_dynamics_alone() {
        let (left, right) = phrase::mix(RATE);
        let render = Rendered { left, right };
        let quieter = Rendered {
            left: render.left.iter().map(|x| x * 0.9).collect(),
            right: render.right.iter().map(|x| x * 0.9).collect(),
        };
        let mine = features(&render, RATE);
        assert!(distance(&mine, &mine) < 1e-12);
        assert!(alike(&mine, &features(&render, RATE)));
        assert!(dynamic_distance(&mine, &features(&quieter, RATE)) < 0.01);
    }

    /// ⛔ **A trivial change is still one preset counted twice**: attack 10 → 10.5 ms and release
    /// 150 → 153 ms (2 %) on the real mix phrase and on the bursts — the dynamics measure must not
    /// let a near-copy through by nudging a time.
    #[test]
    fn a_trivial_change_of_attack_or_release_is_still_one_preset() {
        let nudged = "threshold = -24.0\nratio = 4.0\nattack = 10.5\nrelease = 153.0";
        let (a, b) = matched_pair(BASE, nudged);
        assert!(alike(&a, &b), "on the bursts: {}", distance(&a, &b));
        let (left, right) = phrase::mix(RATE);
        let dry = Rendered { left, right };
        let on_mix = |set: &str| {
            features(
                &render(&dry, &compressor(set), RATE).expect("renders"),
                RATE,
            )
        };
        let (a, b) = (on_mix(BASE), on_mix(nudged));
        assert!(alike(&a, &b), "on the mix: {}", distance(&a, &b));
    }

    /// ⛔⛔ **An audible change of release or attack is now two presets** (TASK-634's extension
    /// of rule 3): level-matched renders of one compressor whose spectra the rule as it stood
    /// called one preset (each measure under 1 — asserted, so the test cannot pass by a spectral
    /// difference), told apart by how they move.
    #[test]
    fn an_audible_change_of_release_or_attack_is_two_presets() {
        for (other, what) in [
            (
                "threshold = -24.0\nratio = 4.0\nattack = 10.0\nrelease = 900.0",
                "release 150 → 900 ms",
            ),
            (
                "threshold = -24.0\nratio = 4.0\nattack = 10.0\nrelease = 20.0",
                "release 150 → 20 ms",
            ),
            (
                "threshold = -24.0\nratio = 4.0\nattack = 0.1\nrelease = 150.0",
                "attack 10 → 0.1 ms",
            ),
        ] {
            let (a, b) = matched_pair(BASE, other);
            let (spectrum, correlation) = spectral_distance(&a, &b);
            assert!(
                spectrum < 1.0 && correlation < 1.0,
                "{what}: the spectra differ ({spectrum:.2}, {correlation:.2}), so this pair proves nothing"
            );
            assert!(
                !alike(&a, &b),
                "{what}: still one preset ({:.2})",
                distance(&a, &b)
            );
        }
    }

    /// ⛔ Each of Phase M12's phrases sits where its window is documented (`factory::Category`):
    /// a phrase that drifted would move every one of its library's windows unseen.
    #[test]
    fn each_phrase_sits_where_its_window_says() {
        for (category, documented) in [
            (crate::factory::Category::Mix, -18.5),
            (crate::factory::Category::Master, -13.5),
            (crate::factory::Category::Vocal, -17.6),
            (crate::factory::Category::Drums, -21.8),
            (crate::factory::Category::Bass, -17.9),
            (crate::factory::Category::Guitar, -21.2),
            (crate::factory::Category::Keys, -18.9),
        ] {
            let (left, right) = phrase::of(category, RATE);
            let measured = lufs(&Rendered { left, right }, RATE);
            assert!(
                (measured - documented).abs() < 0.1,
                "{category:?} sits at {measured:.2} LUFS, documented {documented}"
            );
        }
    }

    #[test]
    fn a_subnormal_or_a_nan_sample_is_caught() {
        let mut render = Rendered {
            left: vec![0.1; 16],
            right: vec![0.1; 16],
        };
        render.left[3] = f64::MIN_POSITIVE / 4.0;
        assert_eq!(clean(&render), vec![Finding::Subnormal]);
        render.right[5] = f64::NAN;
        assert!(clean(&render).contains(&Finding::NotFinite));
    }
}
