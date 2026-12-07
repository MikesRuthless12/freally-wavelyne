//! The per-generation session: everything that is true of a generation but not
//! carried by the style model itself (PRD § 3, § 4 `SessionOverrides`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::pattern::{Lane, Part, Scale, ScaleCharacter, PPQ};

/// The grid swing is applied against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../../src/midi-master/ipc-types.ts")]
pub enum SwingGrid {
    Eighth,
    Sixteenth,
}

/// MPC-style swing. `0.50` is straight and `0.667` is fully triplet; the
/// research constants cluster at 0.54–0.66 (PRD § 3, research ch. 1).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../../src/midi-master/ipc-types.ts")]
pub struct Swing {
    pub grid: SwingGrid,
    pub amount: f32,
}

impl Default for Swing {
    fn default() -> Self {
        Self {
            grid: SwingGrid::Sixteenth,
            amount: 0.5,
        }
    }
}

/// How far generated notes are pulled off the grid, and how much velocities
/// vary. Jitter is per lane because a hat and a kick do not breathe alike.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../../src/midi-master/ipc-types.ts")]
pub struct Humanize {
    /// `1.0` snaps hard to the grid; `0.0` leaves the raw performance offset.
    pub quantize_strength: f32,
    /// Fractional velocity spread, e.g. `0.12` = ±12%.
    pub velocity_var: f32,
    /// Per-lane timing jitter in milliseconds.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub timing_jitter_ms: BTreeMap<Lane, f32>,
    /// Per-lane constant offset in milliseconds, where negative leads (TASK-078).
    ///
    /// ⛔ **A lean is not jitter and the two must not be folded together.** Jitter
    /// is a radius drawn per note; this is the same displacement on every note in
    /// the lane, which is what "the pedal hat is ahead of the hands" means. Folding
    /// it into the jitter would turn a consistent feel into noise of the same size.
    ///
    /// ⚠ **Empty for every model that authors no `session.humanize.groove`**, which
    /// is all of them today — so this field moves no existing beat by a tick.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub timing_lean_ms: BTreeMap<Lane, f32>,
}

/// Turns a measured spread into the radius `humanize` draws from.
///
/// ⛔⛔ **A UNIT CONVERSION, AND WITHOUT IT THE MEASURED FEEL ARRIVES HALF AS LOOSE
/// AS IT WAS MEASURED** (TASK-078). `groove.json` reports each lane's spread as a
/// **median absolute deviation** — the tool uses MAD rather than σ because a drum
/// take's triplets and flams put a fat tail on the distribution. But
/// `timing_jitter_ms` is a **radius**: `humanize` draws uniformly from
/// `-jitter..=jitter`. A uniform draw over ±r has a MAD of exactly **r / 2**, so
/// feeding a 15 ms MAD in as a radius would generate a 7.5 ms feel and call it the
/// measured one — a readout that lies, in the units.
///
/// ⚠ **Matching the MAD is a one-moment match and that is all it claims to be.** A
/// human's deviations are peaked with long tails, not uniform; what this makes true
/// is that half the generated notes fall within the same distance of the lane's lean
/// as half the measured ones did.
const MAD_TO_RADIUS: f32 = 2.0;

impl Default for Humanize {
    fn default() -> Self {
        Self {
            quantize_strength: 0.92,
            velocity_var: 0.12,
            timing_jitter_ms: BTreeMap::new(),
            timing_lean_ms: BTreeMap::new(),
        }
    }
}

/// How busy a reading of the style the producer asked for (TASK-125).
///
/// ⛔⛔ **It scales WITHIN what the model authored and never overrides it**, and
/// that is the whole design rather than a caveat. The roadmap states the rule:
/// *"Complex must not mean 'wrong for the style': a rage vamp made busy is no
/// longer rage, so the switch scales within each model's authored ranges rather
/// than overriding them."* So this only ever biases a **choice the model already
/// offered** — a draw inside an authored range, or a pick from an authored
/// weighted list. A model that authors one value gets that value at every
/// setting, which is the correct answer for a lane whose whole identity is a
/// one-chord vamp.
///
/// ⚠ **`Authored` is the default and means "exactly what the model says".** Every
/// project written before this existed deserialises to it, so a saved seed keeps
/// rebuilding the beat the producer heard — the same compatibility rule
/// `auto_sync` follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../../src/midi-master/ipc-types.ts")]
pub enum Complexity {
    /// The plainest reading the model allows.
    Simple,
    /// The model as written. The default, and byte-identical to no switch.
    #[default]
    Authored,
    /// The busiest reading the model allows.
    Complex,
}

impl Complexity {
    /// Which end of an authored choice to lean towards: -1, 0 or +1.
    fn lean(self) -> i8 {
        match self {
            Self::Simple => -1,
            Self::Authored => 0,
            Self::Complex => 1,
        }
    }

    /// This reading as a signed lean, on [`draw_leaning`]'s scale (TASK-220).
    ///
    /// ⛔⛔ **±0.5, AND THE NUMBER IS A PROOF RATHER THAN A CHOICE.**
    /// [`draws_for`] answers 2 for ±0.5, and [`draw_leaning`] with two draws
    /// keeps the larger when the amount is positive and the smaller when it is
    /// negative — which is exactly what [`Self::draw`] does for `lean() == ±1`,
    /// off the same two `random_range` calls in the same order. So folding the
    /// switch onto the knob's scale consumes the stream identically and returns
    /// the identical value: **every saved seed reproduces its own beat.** That is
    /// what makes one combined amount safe where two separate leans would not be.
    ///
    /// ⚠ `Authored` is `0.0` exactly, so a session with no knobs turned draws
    /// once, as it always has.
    #[must_use]
    pub fn amount(self) -> f32 {
        f32::from(self.lean()) * 0.5
    }

    /// Draw from an authored `min..=max`, leaning to one end.
    ///
    /// ⛔ **A lean, not a clamp.** Complex on `[2, 6]` must not always give 6:
    /// the range is the model's statement about its own spread, and collapsing it
    /// would turn a switch into a different model. Two draws and the higher (or
    /// lower) of them keeps every value reachable while moving the *average*,
    /// which is what "a busier reading" means — and it costs one extra number
    /// from the same stream rather than a distribution nobody can reason about.
    ///
    /// ⚠ **`Authored` draws exactly once**, so it consumes the stream identically
    /// to the code that existed before this type — which is what keeps every
    /// saved seed reproducing its own beat.
    ///
    /// ⛔⛔ **Generic over the number type, and that is load-bearing rather than
    /// tidy.** `chords.rs` drew `rng.random_range(min..=max)` over `u32`; routing
    /// whole numbers through an `f64` draw and rounding gives a different value
    /// from the same stream *and* a different distribution — half weight to each
    /// endpoint — so every golden snapshot would have moved at the default
    /// setting. One function with `T` keeps each type on its own
    /// `random_range` and so consumes the stream exactly as its own old code
    /// did. It was two byte-identical copies; a change to what "lean" means
    /// could have landed in one and not the other.
    ///
    /// ⚠ **Guarded on `partial_cmp` rather than on `min >= max`, so a NaN bound
    /// returns instead of panicking.** `random_range` asserts its range is
    /// non-empty, and for `RangeInclusive<f64>` that assert is `start <= end` —
    /// `false` for NaN, which fires. `min >= max` is also `false` for NaN, so the
    /// old guard let it straight through. Both call sites re-check their bounds
    /// today and `serde_json::Value` cannot hold a non-finite number, so nothing
    /// reaches it; this is a `pub fn` whose safety should not rest on every
    /// future caller remembering that. Anything not strictly ordered — equal,
    /// inverted, or incomparable — is the model being specific, and `min` is the
    /// answer for all three.
    pub fn draw<T>(self, min: T, max: T, rng: &mut impl rand::Rng) -> T
    where
        T: Copy + PartialOrd + rand::distr::uniform::SampleUniform,
    {
        if min.partial_cmp(&max) != Some(std::cmp::Ordering::Less) {
            return min;
        }
        let first = rng.random_range(min..=max);
        match self.lean() {
            0 => first,
            lean => {
                let second = rng.random_range(min..=max);
                if (lean > 0) == (second > first) {
                    second
                } else {
                    first
                }
            }
        }
    }

    /// Simple and Complex swapped, for a parameter where *smaller* is busier.
    ///
    /// A chord duration is the case: two beats is busier than eight. Naming the
    /// inversion here rather than negating bounds at the call site keeps the
    /// draw's arithmetic in one place — the negation trick was the first cut and
    /// it silently turned an integer draw into a float one.
    pub fn inverted(self) -> Self {
        match self {
            Self::Simple => Self::Complex,
            Self::Authored => Self::Authored,
            Self::Complex => Self::Simple,
        }
    }

    /// Reweight an authored list whose entries run plain → busy.
    ///
    /// The caller owns the ordering, because busy-ness is a fact about the
    /// parameter rather than about this type: `vamp` is the plainest harmonic
    /// rhythm and `mirror_kick` the plainest bass, and only `chords.rs` and
    /// `bass.rs` know that. Weights are scaled by position, so a value the model
    /// never listed stays unreachable at every setting.
    pub fn reweight(self, weights: &mut [f64]) {
        reweight_by(self.amount(), weights);
    }
}

/// [`Complexity::reweight`], for a lean that the knobs may have moved
/// (TASK-220).
///
/// ⛔⛔ **±0.5 REPRODUCES THE SWITCH EXACTLY**, which is what lets the switch
/// and the knob be one number here as they are for a numeric draw. `strength` is
/// `|amount| * 2`, so at ±0.5 the factor is `0.25 + 1.75 * toward` — the
/// expression this function replaced, character for character in effect — and at
/// `0.0` it is `1.0`, which is no change at all.
///
/// ⚠ **Scaled rather than replaced**, so an authored weight of 1 against
/// another model's 5 still reads as the rarer choice.
///
/// ⚠ **Floored above zero.** A knob past the switch's own reach would otherwise
/// drive the plain end negative, and *"a value the model never listed stays
/// unreachable at every setting"* has a mirror: one the model DID list must stay
/// reachable. A weight can become small; it cannot become impossible.
pub fn reweight_by(amount: f32, weights: &mut [f64]) {
    if amount == 0.0 || weights.len() < 2 {
        return;
    }
    let strength = f64::from(amount.abs()) * 2.0;
    let last = (weights.len() - 1) as f64;
    for (index, weight) in weights.iter_mut().enumerate() {
        // 0.0 at the plain end, 1.0 at the busy end.
        let position = index as f64 / last;
        let toward = if amount > 0.0 {
            position
        } else {
            1.0 - position
        };
        *weight *= (1.0 + strength * (1.75 * toward - 0.75)).max(0.05);
    }
}

/// The five knobs a producer turns over a generator (FMM-M07).
///
/// ⛔⛔ **CENTRE IS THE ARTIST'S OWN VALUE, AND THE ENTRY SAYS SO IN THOSE
/// WORDS:** *"each defaults to the artist's own value with the knob centred, so
/// 'centre = exactly what this artist does' and turning it is an explicit,
/// visible departure."* `0.0` therefore has to be **byte-identical** to no knob
/// at all — not approximately, exactly — and
/// `engine/tests/macros.rs::a_centred_knob_changes_nothing` is what holds that.
///
/// ⛔ **A lean over the model's own ranges, never a replacement for them.** This
/// is TASK-125's rule inherited whole: only a `[min, max]` range leans, because
/// an exact number is the model being specific and a weighted list is a set of
/// named choices. *"Scaling within the model rather than overriding it"* is the
/// one thing this feature must not get wrong — a knob that could reach a value
/// the artist never authored is a knob that turns them into somebody else.
///
/// ⚠ **Five macros, one table.** `LEANING` already routed one macro to the
/// parameters it may touch; each row now names *which* macro owns it. A
/// parameter absent from the table is untouched by every knob, by construction.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "../../../../src/midi-master/ipc-types.ts")]
pub struct Macros {
    /// How busy a reading of the style, −1 plain … +1 busy.
    pub complexity: f32,
    /// How many onsets a part places.
    pub density: f32,
    /// How far off the pulse it plays.
    pub syncopation: f32,
    /// Tight ↔ loose. ⚠ Scales `Humanize` rather than leaning a range — see
    /// [`Macros::humanized`].
    pub humanize: f32,
    /// Octave bias, applied to a part's authored register.
    pub register: f32,
}

impl Default for Macros {
    /// ⛔ **All five centred**, which is "exactly what this artist does".
    fn default() -> Self {
        Self {
            complexity: 0.0,
            density: 0.0,
            syncopation: 0.0,
            humanize: 0.0,
            register: 0.0,
        }
    }
}

/// Which knob owns a parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Knob {
    Complexity,
    Density,
    Syncopation,
    Register,
}

impl Macros {
    /// This knob's position, bounded and NaN-safe.
    ///
    /// ⚠ **A NaN falls back to CENTRE, not to zero-meaning-off.** Centre *is*
    /// zero here, so the two coincide — but the reason matters for the reader:
    /// every one of these arrives from a webview, where `NaN` is a
    /// `JSON.stringify` away, and the safe answer is always "what the artist
    /// does".
    #[must_use]
    pub fn amount(self, knob: Knob) -> f32 {
        let raw = match knob {
            Knob::Complexity => self.complexity,
            Knob::Density => self.density,
            Knob::Syncopation => self.syncopation,
            Knob::Register => self.register,
        };
        if raw.is_finite() {
            raw.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }

    /// The producer's humanisation over the model's own (FMM-M07).
    ///
    /// ⛔ **Scaled, not leaned, and that is the one macro that had to differ.**
    /// The other four move a draw *within* an authored `[min, max]`; humanisation
    /// is not a range in the dataset at all — it is `Humanize`, a resolved
    /// triple of numbers on the session. So this scales what the model resolved
    /// to, which is the same promise ("centre is the artist's own") expressed
    /// against a value rather than a spread.
    ///
    /// ⚠ **Quantise strength moves the OPPOSITE way**, and the field's own doc
    /// is why: *"1.0 snaps hard to the grid; 0.0 leaves the raw performance
    /// offset."* Looser means less snapping, so a knob turned up must pull that
    /// number down while pushing jitter and velocity spread up. A version that
    /// scaled all three together made "loose" quantise harder.
    #[must_use]
    pub fn humanized(self, held: &Humanize) -> Humanize {
        let amount = if self.humanize.is_finite() {
            self.humanize.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if amount == 0.0 {
            return held.clone();
        }
        // ⚠ **Doubling at +1 and halving at −1**, which is a wide enough range
        // to hear and narrow enough that the artist is still recognisable.
        let scale = if amount > 0.0 {
            1.0 + amount
        } else {
            1.0 / (1.0 - amount)
        };
        Humanize {
            quantize_strength: (held.quantize_strength / scale).clamp(0.0, 1.0),
            velocity_var: (held.velocity_var * scale).clamp(0.0, 1.0),
            timing_jitter_ms: held
                .timing_jitter_ms
                .iter()
                .map(|(lane, ms)| (*lane, ms * scale))
                .collect(),
            // ⛔ **CARRIED THROUGH UNSCALED, AND THAT IS A DECISION** (TASK-078).
            // This knob is how much a performance *wobbles*; a lean is where a lane
            // sits, which is the model's authored feel. Scaling it would let the knob
            // walk the pedal hat further and further ahead of the kit until the groove
            // was a different groove — the failure `Complexity`'s own note describes,
            // where widening works by leaving the style.
            timing_lean_ms: held.timing_lean_ms.clone(),
        }
    }

    /// A part's authored register, moved by the Register knob (TASK-220).
    ///
    /// ⛔⛔ **[`Self::register_shift`]'S ONE CALL SITE.** That function was
    /// written, documented, and covered by two tests — and called by nothing
    /// outside them, so the knob a producer turns marked Register moved no note
    /// in the product. Every melodic generator reads a `(low, high)` out of the
    /// model and then places pitches inside it; this is the single place that
    /// pair is allowed to move, so a fifth generator cannot arrive without it.
    ///
    /// ⛔ **All or nothing at the edges.** A shift that would push either end
    /// past MIDI's range is refused rather than clamped: clamping one end would
    /// narrow the register, and a narrower register is a different instruction
    /// from a transposed one. *"Whole octaves, never a free offset"* is
    /// [`Self::register_shift`]'s rule, and a squashed span breaks it just as a
    /// seven-semitone move would.
    ///
    /// ⚠ **Centred returns the pair untouched**, so a session that has turned
    /// nothing is byte-identical.
    #[must_use]
    pub fn shifted_register_of(self, (low, high): (u8, u8)) -> (u8, u8) {
        let shift = self.register_shift();
        if shift == 0 {
            return (low, high);
        }
        let (lo, hi) = (i32::from(low) + shift, i32::from(high) + shift);
        if lo < 0 || hi > 127 {
            return (low, high);
        }
        (lo as u8, hi as u8)
    }

    /// How many semitones to shift a part's authored register by.
    ///
    /// ⛔ **Whole octaves, never a free offset.** A register nudged by seven
    /// semitones changes the *key* of the part against everything else in the
    /// record; an octave is the one shift that leaves every pitch class where it
    /// was, which is what makes this safe to apply to one part and not the rest.
    #[must_use]
    pub fn register_shift(self) -> i32 {
        let amount = self.amount(Knob::Register);
        // −1 → an octave down, +1 → an octave up, and nothing in between until
        // the knob has genuinely committed.
        (amount.round() as i32) * 12
    }
}

/// How many draws a lean takes, and which end it keeps.
///
/// ⛔⛔ **ONE DRAW AT CENTRE, WHICH IS THE WHOLE SAFETY PROPERTY.**
/// `Complexity::draw`'s own doc states it: *"`Authored` draws exactly once, so
/// it consumes the stream identically to the code that existed before this type
/// — which is what keeps every saved seed reproducing its own beat."* A knob at
/// centre must consume the stream the same way, or every existing seed's beat
/// moves the day this ships.
///
/// ▶ **Best-of-N is the generalisation of the existing best-of-2**, and it
/// inherits its reasoning: *"the range is the model's statement about its own
/// spread, and collapsing it would turn a switch into a different model. Two
/// draws and the higher of them keeps every value reachable while moving the
/// average."* Three draws move it further and still reach every value.
#[must_use]
pub fn draws_for(amount: f32) -> u32 {
    // 0 → 1 draw, ±0.5 → 2, ±1 → 3. Monotonic, and centre is exact.
    1 + (amount.abs() * 2.0).round() as u32
}

/// Draw from an authored `min..=max`, leaning by `amount`.
///
/// ⚠ **Generic for `Complexity::draw`'s reason**, which is load-bearing rather
/// than tidy: routing whole numbers through an `f64` draw and rounding gives a
/// different value from the same stream *and* a different distribution.
pub fn draw_leaning<T>(amount: f32, min: T, max: T, rng: &mut impl rand::Rng) -> T
where
    T: Copy + PartialOrd + rand::distr::uniform::SampleUniform,
{
    // ⚠ Guarded on `partial_cmp` rather than on `min >= max`, so a NaN bound
    // returns instead of panicking — `Complexity::draw` records why at length.
    if min.partial_cmp(&max) != Some(std::cmp::Ordering::Less) {
        return min;
    }
    let mut best = rng.random_range(min..=max);
    for _ in 1..draws_for(amount) {
        let next = rng.random_range(min..=max);
        let better = if amount > 0.0 {
            next > best
        } else {
            next < best
        };
        if better {
            best = next;
        }
    }
    best
}

/// The most bars a chord track holds (FMM-N65): a ten-minute reference at a
/// slow tempo is about 250 bars, and the track arrives from a webview.
pub const MAX_CHORD_TRACK: usize = 512;

/// Everything a generator needs beyond the style model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../../src/midi-master/ipc-types.ts")]
pub struct SessionContext {
    pub bpm: f32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    /// Pitch class of the key root, 0 = C.
    pub key_root: u8,
    pub scale: Scale,
    pub swing: Swing,
    pub bars: u16,
    /// Halves the perceived tempo — the drums sit at half speed against the
    /// stated BPM, which is how most trap and drill models are notated.
    pub half_time: bool,
    pub humanize: Humanize,
    /// How busy a reading of the style to generate (TASK-125).
    ///
    /// ⚠ **`serde(default)` and it matters**: this arrives in a payload from the
    /// page and in a project file written before it existed, and absent has to
    /// mean [`Complexity::Authored`] rather than a parse error or a busier beat.
    #[serde(default)]
    pub complexity: Complexity,
    /// Drum lanes the producer switched **off** for this generation (TASK-140).
    ///
    /// Mike, 2026-08-06: *"those [percs, rims, 808s, shakers] to be
    /// artist/producer specific **or to be able to be added or removed** if you
    /// are doing your original artist/producer generations for training or if
    /// you are just doing random generations for just nobody"*.
    ///
    /// ⛔ **Removal is total and is applied last**, after every stage has
    /// written: a lane switched off produces no notes at all, rather than being
    /// hidden. Filtering at the end rather than inside each stage is what keeps
    /// the rest of the beat byte-identical — the 808 reads the kick's onsets and
    /// the fills read the snare's, and a lane removed *before* them would move
    /// notes in lanes the producer never touched.
    ///
    /// ⚠ Empty is every payload and every project written before this existed.
    #[serde(default)]
    pub lanes_off: Vec<Lane>,
    /// Drum lanes the producer switched **on** that the style does not author.
    ///
    /// ▶ **The "just nobody" half.** They join the percs pool, so they are
    /// placed by the grammar that already places every other sprinkled lane
    /// rather than by a second scheduler — which is the rule
    /// `generators::drums::PERC_LANES` states for itself.
    ///
    /// ⛔ **Only lanes `PERC_LANES` accepts can be added.** The kick, the snare
    /// and the hats have authored blocks and placement grammars of their own;
    /// switching one "on" would put two stages in charge of one voice. A lane
    /// outside that list is ignored rather than refused — the panel does not
    /// offer it, so an arrival here is a payload rather than a producer.
    #[serde(default)]
    pub lanes_on: Vec<Lane>,
    /// Chords the producer changed by hand, as `(start_tick, numeral)`
    /// (FMM-M06).
    ///
    /// ⛔⛔ **ON THE CONTEXT, AND THAT IS WHAT MAKES THE PARTS RE-CONFORM.**
    /// FMM-M06 asks that *"editing a cell re-conforms every dependent part on
    /// the next generation"*, and `melody`, `counter` and `bass` are written
    /// against the harmony `chords::generate` produced. Threading the edits down
    /// `render`/`render_against`/`render_take` would have meant a new argument
    /// on four call sites — the shape this repo has already shipped a miss on
    /// six times. `ctx` is *already* handed to every one of them, and an edited
    /// progression genuinely is a property of the session rather than of a part.
    ///
    /// ⛔ **A numeral, never pitch classes.** The tones are stacked *through the
    /// key* — see `ChordEvent::tones` — so an edit naming notes could ask for a
    /// chord the session's key cannot produce.
    ///
    /// ⚠ **Empty is every payload and every project written before the lane
    /// existed**, which is the same meaning `lanes_off` and `lanes_on` carry.
    ///
    /// ⚠ **Not part of the seed**, deliberately: a seed reproduces what the
    /// *model* would do, and this is the producer overriding it. The edits are
    /// saved with the project beside the seed, which is where a producer's own
    /// decisions already live.
    #[serde(default)]
    pub chord_edits: Vec<(u32, String)>,
    /// The chord track (FMM-N65): one numeral a bar, in the session's key,
    /// cycling over the bars, which every generator conforms to: the chords
    /// play it, and the melody, counter and bass are written against it.
    ///
    /// ⛔ **A constraint and nothing else** (FMM-N65's charter note): it is
    /// never read into a style parameter, never stored in the dataset, and a
    /// producer's own chord edit still wins on its bar. A reference song's
    /// chords arrive here (Phase 6.7, rule 3).
    ///
    /// ⚠ Absent is the model's own progression, which is every payload and
    /// project written before it existed. Bounded at [`crate::context::MAX_CHORD_TRACK`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub chord_track: Option<Vec<String>>,
    /// The reference song's check (TASK-245): every part this context
    /// generates is screened against it and drawn again on a match.
    ///
    /// ⛔ **Never saved**: `serde(skip)` keeps it out of every payload and
    /// project file, and `ts(skip)` out of the page's types (rule 4).
    #[serde(skip)]
    #[ts(skip)]
    pub reference: Option<std::sync::Arc<crate::novelty::ReferenceCheck>>,
    /// The five macro knobs, **per generator** (FMM-M07).
    ///
    /// ⛔⛔ **A MAP RATHER THAN ONE SET, BECAUSE THE PAGE HAS ALWAYS HELD IT
    /// THAT WAY.** `src/state/session.ts` declares
    /// `macros: Partial<Record<Part, MacrosValue>>` and says why in its own doc
    /// — *"a busy melody over a plain drum pattern is a real thing a producer
    /// wants and one set of knobs could not say it"*. A single set here was
    /// survivable only while the one door that sent knobs generated one part at
    /// a time; Song Mode builds all five from one context, so it would have had
    /// to pick a part's knobs and apply them to the other four.
    ///
    /// ⚠ **An absent part is every knob centred**, which is what a payload
    /// from an older page and a project written before this existed both mean.
    /// [`Self::macros_for`] is the only reader, so there is one place where
    /// absence is turned into centre.
    ///
    /// ⚠ **`serde(default)` and it matters**, for `complexity`'s reason one
    /// field up: this arrives in a payload from the page and in a project file
    /// written before it existed, and absent has to mean every knob centred.
    #[serde(default)]
    pub macros: BTreeMap<Part, Macros>,
}

impl Default for SessionContext {
    fn default() -> Self {
        Self {
            bpm: 140.0,
            time_sig_num: 4,
            time_sig_den: 4,
            key_root: 0,
            scale: Scale::NaturalMinor,
            swing: Swing::default(),
            bars: 4,
            half_time: false,
            humanize: Humanize::default(),
            complexity: Complexity::default(),
            lanes_off: Vec::new(),
            lanes_on: Vec::new(),
            chord_edits: Vec::new(),
            chord_track: None,
            reference: None,
            macros: BTreeMap::new(),
        }
    }
}

impl SessionContext {
    /// This generator's five knobs, or every one centred when it has none.
    ///
    /// ⛔ **The single reader of [`Self::macros`], so absence is turned into
    /// centre in exactly one place.** Centre has to be byte-identical to no knob
    /// at all — [`Macros`]'s own doc states it and
    /// `engine/tests/macros.rs::a_centred_knob_changes_nothing` holds it — and
    /// a second `unwrap_or_default()` at a call site is how that promise drifts.
    #[must_use]
    pub fn macros_for(&self, part: Part) -> Macros {
        self.macros.get(&part).copied().unwrap_or_default()
    }

    /// Ticks in one bar at this time signature.
    ///
    /// A tick is a fraction of a *quarter note*, so a bar of 6/8 is three
    /// quarter notes long, not six.
    pub fn ticks_per_bar(&self) -> u32 {
        // ⚠ **The reasoning that used to be written out here now lives in
        // `pattern::normalise_meter`, and only there.** A zero denominator is
        // malformed, and `.max(1)` is the wrong guard for it: 1 is a legal
        // denominator meaning whole notes, so it would turn the bar into four
        // 4/4 bars rather than rejecting the value. Falling back to 4 is what
        // `pattern_to_smf` already writes for an unrecognised denominator — and
        // the two must agree, or the file says one thing and the tick
        // arithmetic another. That agreement is now structural.
        crate::pattern::ticks_per_bar_of(self.time_sig_num, self.time_sig_den)
    }

    /// Total ticks for the whole generation.
    pub fn total_ticks(&self) -> u32 {
        self.ticks_per_bar() * u32::from(self.bars)
    }

    /// Milliseconds per tick at this tempo — the bridge between the lane jitter
    /// values, which are in milliseconds, and note positions, which are ticks.
    pub fn ms_per_tick(&self) -> f32 {
        60_000.0 / (self.bpm * PPQ as f32)
    }

    /// Convert a lane's jitter in milliseconds to ticks.
    pub fn ms_to_ticks(&self, ms: f32) -> f32 {
        ms / self.ms_per_tick()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A session context built from a model whose only content is one `humanize`
    /// block, which is the whole surface TASK-078 added.
    fn ctx_for(humanize: serde_json::Value) -> SessionContext {
        let model: crate::StyleModel = serde_json::from_value(serde_json::json!({
            "id": "groove-fixture",
            "name": "Groove Fixture",
            "type": "artist",
            "session": { "humanize": humanize },
        }))
        .expect("the fixture model parses");
        SessionContext::from_model(&model, &SessionOverrides::default(), 7)
    }

    /// ⛔⛔ **NAMING A GROOVE FILLS IN THE MEASURED FEEL** (TASK-078). Without this
    /// the whole table is a file nothing reads, which is the state five modules in
    /// this repository have shipped in.
    #[test]
    fn a_named_groove_brings_the_measured_lean_and_spread() {
        let ctx = ctx_for(serde_json::json!({ "groove": "rock" }));
        let lean = ctx
            .humanize
            .timing_lean_ms
            .get(&Lane::PedalHat)
            .copied()
            .expect("rock's pedal hat was measured");
        // ▶ The finding itself: the foot arrives before the hands.
        assert!(lean < -3.0, "the measured lean did not arrive: {lean}");
        // ⛔ **The spread arrives CONVERTED, not raw.** `groove.json` reports a
        // median absolute deviation and `timing_jitter_ms` is a radius; see
        // `MAD_TO_RADIUS`. Asserting only that the key exists would let the
        // conversion be deleted and the measured feel silently halve.
        let jitter = ctx
            .humanize
            .timing_jitter_ms
            .get(&Lane::PedalHat)
            .copied()
            .expect("the measured spread did not arrive as jitter");
        let measured = crate::groove::named("rock")
            .and_then(|groove| groove.lanes.get(&Lane::PedalHat).copied())
            .expect("rock's pedal hat was measured");
        assert!(
            (jitter - measured.spread_ms * MAD_TO_RADIUS).abs() < 1e-4,
            "{jitter} is not {} converted from a MAD",
            measured.spread_ms
        );
    }

    /// ⛔ **AN AUTHORED JITTER OUTRANKS THE TABLE FOR THAT LANE**, because the author
    /// is the author. `or_insert`, never `insert` — and this is the test that stops
    /// somebody simplifying it.
    #[test]
    fn an_authored_jitter_beats_the_measured_one() {
        let ctx = ctx_for(serde_json::json!({
            "groove": "rock",
            "timingJitterMs": { "pedalHat": 1.5 }
        }));
        assert_eq!(
            ctx.humanize.timing_jitter_ms.get(&Lane::PedalHat).copied(),
            Some(1.5),
            "the table overwrote what the model authored"
        );
        // ⚠ The lean still arrives: it has no authored form to be outranked by.
        assert!(ctx.humanize.timing_lean_ms.contains_key(&Lane::PedalHat));
    }

    /// ⚠ **A groove nothing was measured under costs the model its feel and nothing
    /// else.** Refusing would turn one typo into a style that cannot generate;
    /// `datasetc lint` reports it instead.
    #[test]
    fn an_unmeasured_groove_leaves_the_model_generating() {
        let ctx = ctx_for(serde_json::json!({ "groove": "no-such-groove", "velocityVar": 0.2 }));
        assert!(ctx.humanize.timing_lean_ms.is_empty());
        assert!(ctx.humanize.timing_jitter_ms.is_empty());
        // The rest of the block still applied, so nothing was refused.
        assert!((ctx.humanize.velocity_var - 0.2).abs() < 1e-6);
    }

    /// ⛔ **A model that authors no groove is byte-identical to one written before
    /// the key existed.** This is the claim that lets TASK-078 ship without changing
    /// anybody's music, and it is worth a test rather than an argument.
    #[test]
    fn a_model_with_no_groove_gains_nothing() {
        let ctx = ctx_for(serde_json::json!({ "quantizeStrength": 0.9 }));
        assert!(
            ctx.humanize.timing_lean_ms.is_empty(),
            "a lean arrived unasked"
        );
        assert!(
            ctx.humanize.timing_jitter_ms.is_empty(),
            "a jitter arrived unasked"
        );
    }

    #[test]
    fn four_four_is_four_quarter_notes() {
        let ctx = SessionContext::default();
        assert_eq!(ctx.ticks_per_bar(), PPQ * 4);
        assert_eq!(ctx.total_ticks(), PPQ * 4 * 4);
    }

    #[test]
    fn three_four_is_three_quarter_notes() {
        let ctx = SessionContext {
            time_sig_num: 3,
            ..Default::default()
        };
        assert_eq!(ctx.ticks_per_bar(), PPQ * 3);
    }

    #[test]
    fn six_eight_is_three_quarter_notes_not_six() {
        let ctx = SessionContext {
            time_sig_num: 6,
            time_sig_den: 8,
            ..Default::default()
        };
        assert_eq!(ctx.ticks_per_bar(), PPQ * 3);
    }

    #[test]
    fn a_zero_denominator_falls_back_to_four_four() {
        // Guards against a malformed override reaching the engine.
        //
        // Asserted against the 4/4 bar rather than a literal, because the
        // literal is what hid the bug: this test used to assert `PPQ * 4 * 4`,
        // which reads like "four beats of four" but is really four bars' worth
        // of ticks — the value a `.max(1)` guard produced by reinterpreting the
        // denominator as whole notes.
        let ctx = SessionContext {
            time_sig_den: 0,
            ..Default::default()
        };
        assert_eq!(
            ctx.ticks_per_bar(),
            SessionContext::default().ticks_per_bar()
        );
        assert_eq!(ctx.ticks_per_bar(), PPQ * 4, "one bar, not four");
    }

    #[test]
    fn a_denominator_of_one_is_still_honoured() {
        // 1 is a legal denominator (whole notes) and must not be confused with
        // the malformed 0 above — that conflation is exactly what `.max(1)` did.
        let ctx = SessionContext {
            time_sig_num: 1,
            time_sig_den: 1,
            ..Default::default()
        };
        assert_eq!(ctx.ticks_per_bar(), PPQ * 4);
    }

    #[test]
    fn tick_duration_tracks_tempo() {
        let slow = SessionContext {
            bpm: 60.0,
            ..Default::default()
        };
        // At 60 BPM a quarter note is exactly one second.
        assert!((slow.ms_per_tick() * PPQ as f32 - 1000.0).abs() < 0.001);

        let fast = SessionContext {
            bpm: 120.0,
            ..Default::default()
        };
        assert!(fast.ms_per_tick() < slow.ms_per_tick());
    }

    #[test]
    fn milliseconds_convert_to_ticks_against_the_tempo() {
        let ctx = SessionContext {
            bpm: 60.0,
            ..Default::default()
        };
        // 1000 ms == one quarter note == PPQ ticks at 60 BPM.
        assert!((ctx.ms_to_ticks(1000.0) - PPQ as f32).abs() < 0.001);
    }

    #[test]
    fn session_context_roundtrips_through_json() {
        let mut ctx = SessionContext::default();
        ctx.humanize.timing_jitter_ms.insert(Lane::ClosedHat, 3.0);
        ctx.humanize.timing_jitter_ms.insert(Lane::Kick, 1.0);
        let json = serde_json::to_string(&ctx).unwrap();
        assert!(json.contains("timeSigNum"), "got {json}");
        assert!(json.contains("closedHat"), "got {json}");
        let back: SessionContext = serde_json::from_str(&json).unwrap();
        assert_eq!(ctx, back);
    }

    #[test]
    fn an_empty_jitter_map_stays_out_of_the_payload() {
        let json = serde_json::to_string(&SessionContext::default()).unwrap();
        assert!(!json.contains("timingJitterMs"), "got {json}");
    }
}

/// ⛔ **A pinned number goes to the page as the producer typed it** (found by
/// the app leg, 2026-11-12). The session reaches the bridge through
/// `serde_json::to_value`, which widens an `f32` to the `f64` nearest it: a
/// swing pinned at 0.6 came back as 0.6000000238418579 and the Swing box showed
/// that. Written as the shortest decimal that reads back as the same `f32`.
mod shortest {
    use serde::Serializer;

    pub fn option<S: Serializer>(value: &Option<f32>, to: S) -> Result<S::Ok, S::Error> {
        match value {
            // `f32`'s `Display` is its shortest round-trip decimal (`0.6`).
            Some(v) => to.serialize_f64(v.to_string().parse().unwrap_or(f64::from(*v))),
            None => to.serialize_none(),
        }
    }
}

/// What a caller may pin instead of letting the model choose it.
///
/// Everything is optional: an override the user has not touched must stay
/// absent rather than arrive as a default, or the artist's own value is
/// silently replaced by whatever the UI happened to initialise (PRD § 4
/// `SessionOverrides`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../../src/midi-master/ipc-types.ts")]
pub struct SessionOverrides {
    #[serde(serialize_with = "shortest::option")]
    pub bpm: Option<f32>,
    /// Pitch class, 0 = C.
    pub key_root: Option<u8>,
    pub scale: Option<Scale>,
    #[serde(serialize_with = "shortest::option")]
    pub swing: Option<f32>,
    pub bars: Option<u16>,
    pub half_time: Option<bool>,
    /// The clip's own meter, when the producer set one (TASK-041E).
    ///
    /// ⛔ **Absent means "whatever the host is in", not 4/4.** Inside a DAW the
    /// meter comes from the project, and a default here would silently drag a
    /// 6/8 session back to common time on the next Generate. Set, it wins — a
    /// producer writing a 3/4 clip in a 4/4 project has been more specific than
    /// the project.
    pub time_sig_num: Option<u8>,
    pub time_sig_den: Option<u8>,
    /// How busy a reading of the style to generate (TASK-125).
    ///
    /// ⚠ Absent is [`Complexity::Authored`], which is what every payload and
    /// every project written before the switch existed sends.
    #[serde(default)]
    pub complexity: Option<Complexity>,
    /// Drum lanes switched off and on for this generation (TASK-140).
    ///
    /// ⚠ Carried through the pins for `complexity`'s reason: it is the
    /// producer's answer about this session rather than one of the model's own
    /// parameters being overridden. See [`SessionContext::lanes_off`].
    #[serde(default)]
    pub lanes_off: Vec<Lane>,
    #[serde(default)]
    pub lanes_on: Vec<Lane>,
    /// Chords the producer changed by hand (FMM-M06). See
    /// [`SessionContext::chord_edits`].
    #[serde(default)]
    pub chord_edits: Vec<(u32, String)>,
    /// The chord track (FMM-N65): one numeral a bar, in the session's key,
    /// cycling over the bars, which every generator conforms to: the chords
    /// play it, and the melody, counter and bass are written against it.
    ///
    /// ⛔ **A constraint and nothing else** (FMM-N65's charter note): it is
    /// never read into a style parameter, never stored in the dataset, and a
    /// producer's own chord edit still wins on its bar. A reference song's
    /// chords arrive here (Phase 6.7, rule 3).
    ///
    /// ⚠ Absent is the model's own progression, which is every payload and
    /// project written before it existed. Bounded at [`crate::context::MAX_CHORD_TRACK`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub chord_track: Option<Vec<String>>,
    /// The five macro knobs, per generator (FMM-M07). See
    /// [`SessionContext::macros`].
    #[serde(default)]
    pub macros: BTreeMap<Part, Macros>,
}

/// The tempo a pinned session may ask for, wider than any authored model.
///
/// `midi::pattern_to_smf` and the audio transport both already refuse a
/// non-positive tempo and substitute one, so an unclamped `0` does not crash —
/// it plays and exports at *their* fallback while every readout in the app says
/// `0`. And `ms_per_tick` divides by the tempo, so at `0` it is infinite and
/// every humanize jitter collapses to zero ticks: the feel disappears with
/// nothing reporting it. Clamping here keeps the tempo shown, the tempo heard
/// and the tempo written the same number. Authored tempos come from a linted
/// dataset; these arrive in an IPC payload, so this is the edge for the check.
/// Ableton Live's tempo range, which is also what the plugin trusts from a
/// host and what the BPM chip accepts. One range, three places, so a project
/// the DAW is running at is never a tempo this engine refuses.
const BPM_MIN: f32 = 20.0;
const BPM_MAX: f32 = 999.0;

/// The denominators a MIDI file can express.
///
/// ⛔ The meta event stores the denominator as a **power of two**, so these are
/// the only values that survive an export intact. A `3` used to divide the tick
/// arithmetic by three while `pattern_to_smf` fell back to writing `/4` — the
/// clip and the file disagreeing about how long a bar is.
const TIME_SIG_DENOMINATORS: [u8; 6] = [1, 2, 4, 8, 16, 32];

/// The longest bar a meter may ask for, in quarter notes.
///
/// ⛔ **A size limit, not a taste one, and it has to bound the *pair*.**
/// `ticks_per_bar` is `num × 4 / den`, and the generators write on a fixed
/// 240-tick grid — so the meter multiplies the note count exactly as `bars`
/// does. `MAX_BARS` exists to stop a value from a file, a preset or devtools
/// asking for a pattern that takes minutes to build on the thread the host
/// draws its window from; checking the numerator and denominator separately
/// does not close it, because `32/1` is a 128-quarter bar. Sixteen quarters is
/// four times a common-time bar, which is past anything anyone writes and
/// keeps the worst case inside the ceiling `MAX_BARS` was chosen for.
const MAX_QUARTERS_PER_BAR: u32 = 16;

/// A meter from untrusted input, or `4/4` if it is not one this can honour.
///
/// Refused as a pair rather than clamped field by field: a `255` nobody asked
/// for is corrupt input, and honouring half of it — the denominator, say —
/// would produce a bar the producer never chose and cannot see they have.
fn meter_or_common_time(num: Option<u8>, den: Option<u8>) -> (u8, u8) {
    let (Some(num), Some(den)) = (num.or(Some(4)), den.or(Some(4))) else {
        return (4, 4);
    };
    if num == 0 || !TIME_SIG_DENOMINATORS.contains(&den) {
        return (4, 4);
    }
    // ⛔ Measured in *ticks*, not in whole quarters. `4/32` is an eighth of a
    // quarter note — a real, if tiny, bar — and integer-dividing to quarters
    // rounded it to zero, so a legal meter was refused as degenerate.
    let ticks = PPQ * 4 / u32::from(den) * u32::from(num);
    if ticks == 0 || ticks > MAX_QUARTERS_PER_BAR * PPQ {
        return (4, 4);
    }
    (num, den)
}

/// Straight to fully triplet, with a little past each end for feel.
/// `humanize` reads the amount as a ratio of the swung subdivision; outside
/// this range the off-beat lands on — or past — the note after it.
const SWING_MIN: f32 = 0.5;
const SWING_MAX: f32 = 0.75;

/// Clamp a caller-supplied value, falling back for a `NaN` that `clamp` would
/// otherwise pass straight through.
fn sane(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(min, max)
    }
}

impl SessionContext {
    /// The session a style model asks for, with anything the user pinned
    /// taking precedence.
    ///
    /// Sampled from a seeded stream of its own, so the same seed always yields
    /// the same tempo and key — the seed chip's promise covers the session, not
    /// only the notes — and so that adding a session parameter later cannot
    /// shift the note streams.
    pub fn from_model(model: &crate::StyleModel, overrides: &SessionOverrides, seed: u64) -> Self {
        let mut rng = crate::rng::stream(seed, "session");
        let session = model.session.as_ref();
        let defaults = Self::default();

        let bpm = match overrides.bpm {
            Some(pinned) => sane(pinned, BPM_MIN, BPM_MAX, defaults.bpm),
            None => session
                .and_then(|s| s.bpm.as_ref())
                .map(|spec| spec.nominal() as f32)
                .unwrap_or(defaults.bpm),
        };

        let key_root = overrides.key_root.unwrap_or_else(|| {
            session
                .and_then(|s| s.keys.as_ref())
                .and_then(|spec| spec.sample(&mut rng).ok())
                .and_then(|name| crate::theory::key_pitch_class(&name))
                .unwrap_or(defaults.key_root)
        });

        let scale = overrides.scale.unwrap_or_else(|| {
            session
                .and_then(|s| s.scales.as_ref())
                .and_then(|spec| spec.sample(&mut rng).ok())
                .and_then(|name| serde_json::from_value(serde_json::Value::String(name)).ok())
                .unwrap_or(defaults.scale)
        });

        let authored_swing = session.and_then(|s| s.swing.as_ref());
        let swing = Swing {
            grid: match authored_swing.map(|s| s.grid.as_str()) {
                Some("8th") => SwingGrid::Eighth,
                _ => SwingGrid::Sixteenth,
            },
            amount: match overrides.swing {
                Some(pinned) => sane(pinned, SWING_MIN, SWING_MAX, 0.5),
                None => authored_swing.map(|s| s.amount as f32).unwrap_or(0.5),
            },
        };

        let humanize = session
            .and_then(|s| s.humanize.as_ref())
            .map(|spec| {
                // A lane name the engine does not know is dropped here, which
                // is why `engine/tests/humanize.rs` asserts every authored key
                // parses: a typo would silently cost that lane its feel.
                let mut timing_jitter_ms: BTreeMap<Lane, f32> = spec
                    .timing_jitter_ms
                    .iter()
                    .filter_map(|(lane, ms)| {
                        serde_json::from_value::<Lane>(serde_json::Value::String(lane.clone()))
                            .ok()
                            .map(|lane| (lane, *ms as f32))
                    })
                    .collect();
                // ⛔⛔ **THE MEASURED FEEL, AND ONLY WHERE THIS MODEL IS SILENT**
                // (TASK-078). `or_insert` rather than `insert` is the whole rule:
                // an authored jitter outranks the dataset for that lane, because
                // the author is the author. The lean has no authored form, so it
                // arrives whole.
                // ⚠ A `groove` naming nothing measured leaves both maps exactly as
                // the model wrote them — see `crate::groove::named`.
                let mut timing_lean_ms: BTreeMap<Lane, f32> = BTreeMap::new();
                if let Some(measured) = spec.groove.as_deref().and_then(crate::groove::named) {
                    for (lane, feel) in &measured.lanes {
                        timing_jitter_ms
                            .entry(*lane)
                            .or_insert(feel.spread_ms * MAD_TO_RADIUS);
                        timing_lean_ms.insert(*lane, feel.lean_ms);
                    }
                }
                Humanize {
                    quantize_strength: spec.quantize_strength.unwrap_or(0.92) as f32,
                    velocity_var: spec.velocity_var.unwrap_or(0.12) as f32,
                    timing_jitter_ms,
                    timing_lean_ms,
                }
            })
            .unwrap_or_default();

        let meter = meter_or_common_time(overrides.time_sig_num, overrides.time_sig_den);

        SessionContext {
            bpm,
            // ⛔ **Clamped, and this is a size limit rather than a taste one.**
            // `ticks_per_bar` is `num × 4 / den`, and the generators write a
            // note every fixed 240 ticks — so the meter multiplies the note
            // count as surely as `bars` does. `MAX_BARS` exists to stop a value
            // from a file, a preset or devtools asking for a pattern that takes
            // minutes to build on the thread the host draws its window from;
            // unclamped, `255/1` multiplies past that ceiling by 63×, and
            // `255/1 × 128 bars` measured at 526,000 notes and ~875 ms of
            // synchronous stall inside the DAW.
            //
            // ⛔ The denominator is restricted to the powers of two
            // `midi::pattern_to_smf` can actually write. A `3` used to divide
            // the tick arithmetic by three while the exported meta event fell
            // back to `/4` — the file and the clip disagreeing about the bar.
            time_sig_num: meter.0,
            time_sig_den: meter.1,
            key_root,
            scale,
            swing,
            // ⛔ **Bounded here, once, for every door** — a `bars` from a
            // preset, a restored project or devtools is a multi-minute freeze of
            // somebody's DAW rather than a big pattern, and in a song it is that
            // cost once per section. Each door used to clamp its own copy.
            bars: overrides
                .bars
                .map_or(4, |bars| bars.clamp(1, crate::compose::MAX_BARS)),
            half_time: overrides
                .half_time
                .or_else(|| session.and_then(|s| s.half_time))
                .unwrap_or(false),
            humanize,
            // ⛔ **The producer's, and the model has no say in it** — unlike every
            // other field here, which falls back to what the artist authored.
            // "How busy do you want this" is a question about the session, not
            // about the style: a model that offered its own would be answering it
            // for every producer who ever loads it.
            complexity: overrides.complexity.unwrap_or_default(),
            // The producer's too, for the same reason, and with no model
            // fallback: a style cannot author "the producer switched this off".
            lanes_off: overrides.lanes_off.clone(),
            lanes_on: overrides.lanes_on.clone(),
            // ⚠ The producer's too, and with no model fallback for the same
            // reason: a style cannot author "the producer changed this chord".
            chord_edits: overrides.chord_edits.clone(),
            chord_track: overrides
                .chord_track
                .as_ref()
                .map(|track| track.iter().take(MAX_CHORD_TRACK).cloned().collect()),
            // The door that builds a context hands it the check (`Host::session_for`).
            reference: None,
            macros: overrides.macros.clone(),
        }
    }
}

/// What a model asks for, before a seed picks among the options it offers.
///
/// The session chips need this the moment an artist is selected, which is
/// *before* there is a seed — and two of these fields are chosen by one.
/// `bpm`, `swing` and `half_time` are deterministic, so they arrive as values;
/// `keys` and `scales` are sampled, so they arrive as the authored lists. A
/// sampled key here would be a readout that silently changed under the user
/// the moment they pressed Generate (FR-002).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../../src/midi-master/ipc-types.ts")]
pub struct SessionDefaults {
    /// The tempo a generation will use: `BpmSpec::nominal`, not a sample.
    pub bpm: f32,
    /// The tempo range the model authored, or `bpm` twice when it authored none
    /// (TASK-158D).
    ///
    /// ⛔ **A range, because a single number is not what a producer is choosing
    /// between.** *"tempo range"* is Mike's own word in TASK-158D: an artist who
    /// works at 68–96 and one who works at 138–142 are different propositions at
    /// the same nominal 82, and the pane exists so that is visible before
    /// Generate rather than after.
    ///
    /// ⚠ **Not overwritten by the host's tempo the way `bpm` is.** That
    /// substitution is TASK-033's, and it is right for "what will this come out
    /// at" — but the range is a fact about the *model*, and replacing it with the
    /// DAW's one tempo would say the artist only ever works there.
    pub bpm_min: f32,
    pub bpm_max: f32,
    /// Which parts this model will actually write notes for (TASK-158D).
    ///
    /// See [`parts_of`] — this is the "and does **not** cover" half of what the
    /// detail pane owes a producer.
    pub parts: Vec<crate::pattern::Part>,
    /// Key names the model draws from, in authored order. Empty when it
    /// authors none, in which case the engine's own default key applies.
    pub keys: Vec<String>,
    /// Scales the model draws from, in authored order.
    pub scales: Vec<Scale>,
    pub swing: Swing,
    pub half_time: bool,
    /// The moods this model offers, in authored order (TASK-040V).
    ///
    /// Empty for a model with no `modes` block, which is most of them — the
    /// chip is hidden rather than shown offering only "Any". Names only: the
    /// overrides behind them are the engine's business, and the UI picks by
    /// name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moods: Vec<String>,
}

/// The model's scales narrowed to a mood's character (TASK-041C).
///
/// ⛔ **An intersection, and both terms hold at once.** A minor-key trap mood offers
/// *trap's* dark scales — never Locrian just because Locrian is dark, and never
/// Lydian just because trap is trap. Applying either constraint alone is what
/// makes "artist-accurate" untrue on one of the two axes.
///
/// ⛔ **An empty intersection falls back to the model's own list rather than
/// emptying the picker.** A bright mood on a genre that authors only minor
/// scales is an authoring mistake, and the right response to one is to generate
/// the genre's own music, not to generate nothing. The mistake is visible in the
/// dataset rather than as a producer staring at a picker with no options.
///
/// A model that authors no scales at all keeps its empty list: it has said
/// nothing, which is not the same as having said "only these", and the caller
/// falls back to the engine's full set.
fn narrow_by_character(scales: Vec<Scale>, character: Option<ScaleCharacter>) -> Vec<Scale> {
    let Some(wanted) = character else {
        return scales;
    };
    if scales.is_empty() {
        return scales;
    }
    let narrowed: Vec<Scale> = scales
        .iter()
        .copied()
        .filter(|scale| crate::theory::scale_character(*scale) == wanted)
        .collect();
    if narrowed.is_empty() {
        scales
    } else {
        narrowed
    }
}

/// Which parts a model will actually write notes for (TASK-158D).
///
/// ⛔⛔ **This is the readout-that-lies failure in the place it costs most.** A
/// generator whose block is absent returns an **empty** track — `bass.rs`,
/// `chords.rs`, `melody.rs` and `counter.rs` each open with a `let … else {
/// return empty }` on exactly that. So an artist who authored no `melody` block
/// answers Generate on the Melody tab with silence, and before this there was no
/// way to know that except by pressing it. Mike's TASK-158D asks for *"what the
/// model does and does **not** cover"*, and this is the exact answer rather than
/// an approximation of one.
///
/// ⛔ **Drums are always covered**, and that is not an oversight: `drums.rs`
/// reads its block as an `Option` and falls back to a real kit — backbeat snare,
/// a kick grammar, hats — so a model with no `drums` block still writes drums.
/// Listing it conditionally would be the same lie in the other direction.
///
/// ⛔ **An 808 that plays the bassline counts as bass.** `bass.rs` returns empty
/// for such a model *deliberately* — FR-007's "unify with the 808 lane", because
/// doubling it is a production mistake — but the producer does get a bassline;
/// it comes out of the drum kit's `bass808` lane. Reporting "no bass" for most of
/// trap would be worse than saying nothing.
///
/// ⚠ **Asked of a RESOLVED model.** `extends` is merged before this sees it, so
/// an artist inherits their genre's blocks — which is what they actually
/// generate from.
pub fn parts_of(model: &crate::StyleModel) -> Vec<crate::pattern::Part> {
    use crate::pattern::Part;
    let has = |name: &str| model.blocks.contains_key(name);
    crate::pattern::PART_ORDER
        .into_iter()
        .filter(|part| match part {
            Part::Drums => true,
            Part::Chords => has("chords"),
            Part::Melody => has("melody"),
            // A counter answers a melody, and `counter.rs` returns empty when
            // the melody did — so a countermelody block with no melody beside it
            // writes nothing.
            Part::Counter => has("countermelody") && has("melody"),
            Part::Bass => {
                has("bassline") || crate::generators::bass::eight_o_eight_is_the_bass(model)
            }
        })
        .collect()
}

impl SessionDefaults {
    /// Read a resolved model's session block. No seed, and no sampling.
    pub fn of(model: &crate::StyleModel) -> Self {
        let session = model.session.as_ref();
        let fallback = SessionContext::default();

        let authored_swing = session.and_then(|s| s.swing.as_ref());
        let bpm = session.and_then(|s| s.bpm.as_ref());

        Self {
            bpm: bpm
                .map(|spec| spec.nominal() as f32)
                .unwrap_or(fallback.bpm),
            // ⚠ The nominal twice when nothing was authored, rather than the
            // engine's whole legal range: a model that said nothing about tempo
            // has not said it works from 40 to 300, and drawing that would be an
            // invention rather than a summary.
            bpm_min: bpm.map(|spec| spec.min as f32).unwrap_or(fallback.bpm),
            bpm_max: bpm.map(|spec| spec.max as f32).unwrap_or(fallback.bpm),
            parts: parts_of(model),
            keys: session
                .and_then(|s| s.keys.as_ref())
                .map(|spec| spec.options())
                .unwrap_or_default(),
            // A scale name the engine does not know is dropped, exactly as
            // `from_model` drops it. `engine/tests/session_strings.rs` asserts
            // every authored name parses, so a typo costs a failing test
            // rather than a key the chip cannot offer.
            scales: narrow_by_character(
                session
                    .and_then(|s| s.scales.as_ref())
                    .map(|spec| {
                        spec.options()
                            .into_iter()
                            .filter_map(|name| {
                                serde_json::from_value(serde_json::Value::String(name)).ok()
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                session.and_then(|s| s.character),
            ),
            swing: Swing {
                grid: match authored_swing.map(|s| s.grid.as_str()) {
                    Some("8th") => SwingGrid::Eighth,
                    _ => SwingGrid::Sixteenth,
                },
                amount: authored_swing.map(|s| s.amount as f32).unwrap_or(0.5),
            },
            half_time: session.and_then(|s| s.half_time).unwrap_or(false),
            moods: crate::dataset::modes::modes_of(model)
                .into_iter()
                .map(|mode| mode.name)
                .collect(),
        }
    }

    /// What the chips read: in the pinned `mood`, or on "Any" when it is `None`
    /// or blank. Both surfaces' `session_defaults` answer through this.
    ///
    /// ⛔ **On "Any" the range holds the tempo of every mood** (found by the app
    /// leg, 2026-11-14). The seed picks a mood and a mood may retune the tempo,
    /// so a take could land outside the model's own range: Trap 2000s · 138 BPM · church organ's pane said
    /// 125–145 while his takes on trap's `bounce`, which he inherits, came out
    /// at 148. ⚠ Each mood's tempo, not its authored range: a take is written
    /// at the tempo, and Trap 2000s · 140 BPM · soft keys's moods, whose ranges reach 160, never leave his
    /// 130–150. `bpm` stays the model's own: there is no seed yet.
    ///
    /// ⚠ A mood the model does not offer reads as "Any" rather than failing:
    /// a stale pin must not stop the chips rendering, and `generate` is where
    /// it is refused.
    pub fn for_mood(model: &crate::StyleModel, mood: Option<&str>) -> Self {
        use crate::dataset::modes;
        let pinned = mood.map(str::trim).filter(|name| !name.is_empty());
        if let Some(applied) = pinned.and_then(|name| modes::apply(model, name).ok()) {
            return Self::of(&applied);
        }
        let mut defaults = Self::of(model);
        for mode in modes::modes_of(model) {
            if let Ok(applied) = modes::apply(model, &mode.name) {
                let bpm = Self::of(&applied).bpm;
                defaults.bpm_min = defaults.bpm_min.min(bpm);
                defaults.bpm_max = defaults.bpm_max.max(bpm);
            }
        }
        defaults
    }
}

#[cfg(test)]
mod mood_tempo_tests {
    use super::*;
    use crate::dataset::modes;

    /// An artist working at 125–145 who inherits a genre's moods, one of them
    /// faster than the artist's own range.
    fn artist() -> crate::StyleModel {
        serde_json::from_value(serde_json::json!({
            "id": "artist",
            "type": "artist",
            "name": "Artist",
            "session": { "bpm": { "min": 125.0, "max": 145.0, "mode": 138.0 } },
            "modes": [
                { "name": "minor-key", "weight": 4, "session": { "bpm": { "min": 128.0, "max": 145.0, "mode": 136.0 } } },
                { "name": "bounce", "weight": 3, "session": { "bpm": { "min": 140.0, "max": 160.0, "mode": 148.0 } } },
                { "name": "melodic", "weight": 3 }
            ]
        }))
        .expect("the test model must parse")
    }

    /// ⛔ Found by the app leg (2026-11-14): Trap 2000s · 138 BPM · church organ's pane said 125–145 BPM
    /// while his takes on trap's `bounce` came out at 148. With no mood pinned
    /// the seed picks one, and the range the chips read is every mood's.
    #[test]
    fn with_no_mood_pinned_the_range_holds_every_moods_tempo() {
        let model = artist();
        let any = SessionDefaults::for_mood(&model, None);
        for mode in modes::modes_of(&model) {
            let applied = modes::apply(&model, &mode.name).unwrap();
            let bpm = SessionContext::from_model(&applied, &SessionOverrides::default(), 7).bpm;
            assert!(
                (any.bpm_min..=any.bpm_max).contains(&bpm),
                "{} at {bpm} against {}–{}",
                mode.name,
                any.bpm_min,
                any.bpm_max
            );
        }
        // Widened to the mood's tempo, not to its authored range.
        assert_eq!((any.bpm_min, any.bpm_max), (125.0, 148.0));
        // The chip's own tempo on "Any" is still the model's: no seed yet.
        assert_eq!(any.bpm, 138.0);
        // A blank mood is "Any", as generation reads it.
        assert_eq!(SessionDefaults::for_mood(&model, Some(" ")), any);
    }

    #[test]
    fn a_pinned_mood_reads_that_moods_range_alone() {
        let bounce = SessionDefaults::for_mood(&artist(), Some("bounce"));
        assert_eq!(
            (bounce.bpm, bounce.bpm_min, bounce.bpm_max),
            (148.0, 140.0, 160.0)
        );
        let melodic = SessionDefaults::for_mood(&artist(), Some("melodic"));
        assert_eq!((melodic.bpm_min, melodic.bpm_max), (125.0, 145.0));
    }
}

#[cfg(test)]
mod pinned_number_tests {
    use super::*;

    /// ⛔ Found by the app leg (2026-11-12): a swing pinned at 0.6 came back to
    /// the page as 0.6000000238418579, because the session reaches the bridge
    /// through `serde_json::to_value`, which widens an `f32` to the `f64`
    /// nearest it. The page then showed that in the Swing box.
    #[test]
    fn a_pinned_tempo_and_swing_go_to_the_page_as_they_were_typed() {
        let pins = SessionOverrides {
            bpm: Some(92.7),
            swing: Some(0.6),
            ..SessionOverrides::default()
        };
        let sent = serde_json::to_value(&pins).unwrap();
        assert_eq!(sent["bpm"], serde_json::json!(92.7));
        assert_eq!(sent["swing"], serde_json::json!(0.6));
        // ...and read back, they are the same pins.
        let back: SessionOverrides = serde_json::from_value(sent).unwrap();
        assert_eq!(back, pins);
        // Unpinned is still absent-as-null.
        let none = serde_json::to_value(SessionOverrides::default()).unwrap();
        assert!(none["swing"].is_null() && none["bpm"].is_null());
    }
}

#[cfg(test)]
mod character_tests {
    use super::*;

    const TRAP: [Scale; 4] = [
        Scale::NaturalMinor,
        Scale::HarmonicMinor,
        Scale::Phrygian,
        Scale::MinorPentatonic,
    ];

    #[test]
    fn a_mode_with_no_character_leaves_the_list_alone() {
        // ⛔ Absent is not "neutral". Most modes say nothing about colour, and
        // collapsing the two would make every one of them offer only the
        // symmetric scales.
        assert_eq!(narrow_by_character(TRAP.to_vec(), None), TRAP.to_vec());
    }

    #[test]
    fn a_minor_key_mood_offers_the_models_own_dark_scales_and_no_others() {
        // Both constraints at once: trap's list narrowed to the dark ones.
        // Nothing dark that trap does not author may appear.
        let dark = narrow_by_character(TRAP.to_vec(), Some(ScaleCharacter::Dark));
        assert_eq!(dark, TRAP.to_vec(), "every scale trap authors is dark");
        assert!(
            !dark.contains(&Scale::Locrian),
            "Locrian is dark but not trap's"
        );
    }

    #[test]
    fn a_mood_narrows_a_mixed_list_rather_than_reordering_it() {
        let mixed = vec![
            Scale::Major,
            Scale::NaturalMinor,
            Scale::Lydian,
            Scale::Phrygian,
        ];
        assert_eq!(
            narrow_by_character(mixed.clone(), Some(ScaleCharacter::Bright)),
            vec![Scale::Major, Scale::Lydian]
        );
        assert_eq!(
            narrow_by_character(mixed, Some(ScaleCharacter::Dark)),
            vec![Scale::NaturalMinor, Scale::Phrygian]
        );
    }

    #[test]
    fn an_empty_intersection_falls_back_to_the_models_own_list() {
        // ⛔ A bright mood on a genre that authors only minor scales is an
        // authoring mistake. Generating the genre's own music is a better
        // answer than generating nothing, and a picker with no options is what
        // "nothing" looks like to a producer.
        let bright = narrow_by_character(TRAP.to_vec(), Some(ScaleCharacter::Bright));
        assert_eq!(bright, TRAP.to_vec());
    }

    #[test]
    fn a_model_that_authors_no_scales_still_authors_none() {
        // Saying nothing is not saying "only these" — the caller falls back to
        // the engine's full set, and narrowing an empty list must not change
        // that into "only the dark ones of nothing".
        assert!(narrow_by_character(vec![], Some(ScaleCharacter::Dark)).is_empty());
    }
}

#[cfg(test)]
mod override_tests {
    use super::*;

    #[test]
    fn a_pinned_tempo_outside_the_musical_range_is_clamped() {
        assert_eq!(sane(0.0, BPM_MIN, BPM_MAX, 140.0), BPM_MIN);
        assert_eq!(sane(10_000.0, BPM_MIN, BPM_MAX, 140.0), BPM_MAX);
        assert_eq!(sane(f32::INFINITY, BPM_MIN, BPM_MAX, 140.0), BPM_MAX);
        // NaN passes straight through `f32::clamp`, so it needs its own arm.
        assert_eq!(sane(f32::NAN, BPM_MIN, BPM_MAX, 140.0), 140.0);
        // ...and an ordinary value is untouched.
        assert_eq!(sane(88.0, BPM_MIN, BPM_MAX, 140.0), 88.0);
    }

    #[test]
    fn a_pinned_swing_stays_inside_the_subdivision() {
        // Past 0.75 the swung note lands on the one after it.
        assert_eq!(sane(0.9, SWING_MIN, SWING_MAX, 0.5), SWING_MAX);
        assert_eq!(sane(0.0, SWING_MIN, SWING_MAX, 0.5), SWING_MIN);
        assert_eq!(sane(0.62, SWING_MIN, SWING_MAX, 0.5), 0.62);
    }
}
