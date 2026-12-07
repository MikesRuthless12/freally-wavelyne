//! The part generators.
//!
//! Each one takes a resolved [`crate::StyleModel`], a
//! [`crate::SessionContext`] and a seed, and returns notes on the grid. Feel is
//! applied afterwards by [`crate::humanize`] — keeping generation and feel
//! apart is what lets a test say "the snare is on beat 3" and mean the tick.

pub mod bass;
pub mod chord_keys;
pub mod chords;
pub mod counter;
pub mod drums;
pub mod grid;
pub mod melody;
pub mod rolls;

use rand::Rng;
use serde_json::Value;

use crate::context::SessionContext;
use crate::dataset::{NumSpec, StrSpec};
use crate::pattern::LaneTrack;

/// Hold every note inside the pattern it belongs to.
///
/// ⛔⛔ **One rule with four call sites, because it was four rules that happened
/// to agree.** A note may not start past the end of the pattern, and may not
/// *sustain* past it either — what every DAW enforces on a clip's contents, and
/// what any generator writing clips has to enforce itself.
///
/// `bass`, `melody` and `counter` each grew their own copy; `drums` never got
/// one at all, so a hit on the final 16th — a `4a` ghost nudged late by
/// `offGridMs`, a tambourine on the last subdivision — carried its length past
/// the end. That was found on 2026-08-10 only because `coherence.rs` widened its
/// sample; the defect had shipped for months.
///
/// ⚠ **And the copies had already drifted**: two spelled it `.max(1).min(room)`
/// and the newest `.min(room).max(1)`, which differ when `room` is zero. This is
/// the seam all four go through instead — the same argument
/// [`read`] makes above, one level up from the generators rather than copied
/// into each of them. The next generator arrives with the rule rather than
/// without it.
pub fn fit_to_clip(lanes: &mut [LaneTrack], ctx: &SessionContext) {
    let total = ctx.total_ticks();
    for track in lanes {
        track.notes.retain(|note| note.start_tick < total);
        for note in &mut track.notes {
            note.len_ticks = note.len_ticks.min(total - note.start_tick).max(1);
        }
    }
}

/// [`fit_to_clip`] for a generator that returns a single lane.
pub fn fit_track_to_clip(track: &mut LaneTrack, ctx: &SessionContext) {
    fit_to_clip(std::slice::from_mut(track), ctx);
}

/// A single-lane generator's notes as its track, fitted to the clip.
///
/// ⚠ **Does not sort** — the caller owns the order, because the bassline is
/// already in time order and re-sorting it would re-break same-tick ties.
pub fn finish(
    lane: crate::pattern::Lane,
    notes: Vec<crate::pattern::Note>,
    ctx: &SessionContext,
) -> LaneTrack {
    let mut track = LaneTrack { lane, notes };
    fit_track_to_clip(&mut track, ctx);
    track
}

/// Split a held span into phrase-length re-articulations (TASK-162, TASK-165).
///
/// ⛔⛔ **A part that holds one note per chord collapses over a vamp**, and it
/// did so twice for the same reason. `counter.rs::pad_notes` wrote one note per
/// chord event, so `dark-trap-2010s-145-detuned-bell` and `dark-trap-2010s-132-pitched-vocal-chop` — `maxChords: 2`, a `harmonicRhythm`
/// weighted to `vamp` — spent half their seeds on a single held note and reached
/// 959 and 963 distinct counters per 1,000 against a 0.98 floor, after four
/// authoring rounds that each fixed something that was not the cause.
/// `bass.rs`'s `reese_sustain` has the identical shape: `boom-bap-1990s-90-vibraphone-sparse-hats` scored **8
/// distinct basslines in 1,000 seeds**, and every model whose research describes
/// a sustained sub ships as `mirror_kick` instead, recording the substitution in
/// its own `notes`.
///
/// ▶ **The variety comes from *where* it takes the note again**, not from the
/// chord count — which is what the roadmap asks for in both entries.
///
/// ⚠ **Only a span longer than two bars is split, so nothing else moves.** A
/// model whose harmony turns over every bar or two gets exactly the one span it
/// had before this existed.
///
/// ⛔⛔ **Two bars, not four, and four was a silent no-op.** The models author
/// `chordDurationBeats` up to 28–32 beats, which reads as seven or eight bars —
/// but a chord is **clipped to the pattern**, and the pattern is four. So
/// "longer than four bars" was a condition a drone could never meet: it changed
/// no output at all, and the two models still failed the floor the moment their
/// `sustain_pad` weight was put back. Measure against the clip a producer
/// actually generates, not the duration the model asks for.
pub fn phrase_spans(
    ctx: &SessionContext,
    start: u32,
    len: u32,
    rng: &mut impl Rng,
) -> Vec<(u32, u32)> {
    let bar = ctx.ticks_per_bar();
    let end = start + len;
    if bar == 0 || len <= bar * 2 {
        return vec![(start, end)];
    }

    // One, two or four bars, drawn per span: the re-attack point is what differs
    // between seeds once the pitch and the length are exhausted.
    let phrase = bar * [1u32, 2, 4][rng.random_range(0..3)];
    let mut spans = Vec::new();
    let mut at = start;
    while at < end {
        let next = (at + phrase).min(end);
        spans.push((at, next));
        at = next;
    }
    spans
}

/// Reading the dataset's authoring forms.
///
/// Every numeric leaf in a model may be an exact value, an inclusive range or a
/// weighted choice (PRD § 3), and every generator has to cope with all three.
/// That is *dataset* knowledge rather than drum knowledge, so it lives here —
/// one level above the generators — instead of being copied into each of them.
/// The melodic generators arriving in Phase 2 use the same readers.
pub mod read {
    use super::*;
    use crate::context::Knob;

    /// A block's child, treating an explicit `null` as absent.
    ///
    /// `null` is how a model switches off something `_defaults` gave it — a
    /// country kit saying `"bass808": null`. Without this, a null block reads
    /// as "present with every field defaulted", which is the opposite of what
    /// it says.
    pub fn block<'a>(parent: Option<&'a Value>, key: &str) -> Option<&'a Value> {
        parent
            .and_then(|value| value.get(key))
            .filter(|value| !value.is_null())
    }

    /// A numeric parameter in any of the three authoring forms, or a default.
    pub fn number(block: Option<&Value>, key: &str, default: f64, rng: &mut impl Rng) -> f64 {
        optional_number(block, key, rng).unwrap_or(default)
    }

    /// A numeric parameter, or `None` when the model says nothing.
    ///
    /// Absent and authored-as-zero stay different things: `offbeat8thShare: 0`
    /// means *no* offbeat kicks, while leaving it out means "follow
    /// syncopation".
    pub fn optional_number(block: Option<&Value>, key: &str, rng: &mut impl Rng) -> Option<f64> {
        block
            .and_then(|b| b.get(key))
            .and_then(|v| serde_json::from_value::<NumSpec>(v.clone()).ok())
            .and_then(|spec| spec.sample(rng).ok())
    }

    /// A list of strings — grid positions, lane names, roll vocabularies.
    pub fn strings(block: Option<&Value>, key: &str) -> Vec<String> {
        block
            .and_then(|b| b.get(key))
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// One sample from a categorical parameter, in either authoring form.
    pub fn string_spec(block: Option<&Value>, key: &str, rng: &mut impl Rng) -> Option<String> {
        block
            .and_then(|b| b.get(key))
            .and_then(|v| serde_json::from_value::<StrSpec>(v.clone()).ok())
            .and_then(|spec| spec.sample(rng).ok())
    }
    /// Which way a parameter moves when the producer asks for a busier reading.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Lean {
        /// A bigger number is the busier one: more notes, more often.
        Busier,
        /// A **smaller** number is the busier one — two beats a chord is busier than
        /// eight. `Complexity::inverted` exists to prove this direction is
        /// parameter-specific rather than global.
        Shorter,
    }

    /// **Every authored parameter that leans with Simple/Complex, and which way.**
    ///
    /// ⛔⛔ **TASK-170: this is the one place to review what the switch reaches.** The
    /// lean was opt-in per call site in four different spellings — `read::*_leaning`
    /// twice, plus `ctx.complexity.draw(..)` inline in `melody.rs` and
    /// `ctx.complexity.inverted().draw(..)` inline in `chords.rs` — so a generator
    /// author picked between four shapes, and the plain `read::number` /
    /// `read::string_spec`, the ones that silently miss the feature, were the
    /// defaults. Which parameters opted in was spread over four files with nowhere
    /// to review it.
    ///
    /// ⚠ **Opt-in is still correct and this does not change that.** Blanket-leaning
    /// every numeric read would be wrong: leaning a register or a swing is a
    /// different feature, and the direction is parameter-specific. The point is that
    /// adding one is a **row here** rather than a remembered function name.
    ///
    /// ⚠ **A parameter absent from this table does not lean**, by construction —
    /// [`leaning`] answers `Authored` for anything it does not find, which is the
    /// engine's own "leave it alone" value. `engine/tests/complexity.rs` holds the
    /// table to what the generators actually do.
    pub const LEANING: &[(&str, &str, Lean, Knob)] = &[
        // A busier bassline rhythm places more of its own onsets.
        ("bassline", "rhythm", Lean::Busier, Knob::Complexity),
        // A busier harmonic rhythm changes chord more often.
        ("chords", "harmonicRhythm", Lean::Busier, Knob::Complexity),
        // ...and a shorter cell is what "more often" means in beats.
        (
            "chords",
            "chordDurationBeats",
            Lean::Shorter,
            Knob::Complexity,
        ),
        // A busier counter answers the lead more densely.
        ("countermelody", "densityRatio", Lean::Busier, Knob::Density),
        // A busier melody puts more notes in the bar.
        ("melody", "densityPerBar", Lean::Busier, Knob::Density),
        // ── FMM-M07's four other knobs ──────────────────────────────────
        //
        // ⛔ **Every row is a parameter a generator genuinely reads as a
        // `[min, max]` RANGE.** `number_leaning` only leans a range — an exact
        // number is the model being specific — so a row naming a scalar would be
        // a knob that silently does nothing, which is the dead-control failure
        // this project refuses everywhere. `engine/tests/complexity.rs` holds
        // this table to what the generators actually do.
        // ⚠ **The kick's own block**, which is what `drums::kick_ticks` passes.
        // Both keys are read there as `[min, max]` ranges — verified at the call
        // site rather than assumed, because a row naming a key no generator reads
        // is a knob that silently does nothing.
        // ⚠ **A DOTTED PATH, because the kick is not a top-level block.** The
        // dataset nests it — `drums.kick.densityPerBar` — and the gate in
        // `complexity.rs` walks the path rather than doing one lookup, which is
        // what caught the first cut naming a bare `kick` no model authors.
        ("drums.kick", "densityPerBar", Lean::Busier, Knob::Density),
        ("drums.kick", "syncopation", Lean::Busier, Knob::Syncopation),
    ];

    // ⛔⛔ **TWO ROWS WERE WRITTEN AND DELETED HERE, AND THE REASON IS WORTH
    // KEEPING.** `("hats", "density")` and `("bassline", "syncopation")` were
    // added from memory of what the generators *ought* to read. There is no
    // `hats.rs` — the hats are inside `drums.rs` — and `bass.rs` reads no
    // `syncopation` key at all. Both would have been knob travel that changed
    // nothing, which is the dead-control failure this project refuses
    // everywhere. **A row goes in this table only after its call site has been
    // read.**

    /// The complexity to draw `block.key` with, honouring [`LEANING`].
    ///
    /// ⚠ Anything not in the table comes back `Authored` — the model as written —
    /// so a call site cannot lean a parameter the table does not declare, and a row
    /// deleted by accident shows up as generation changing rather than as silence.
    pub fn leaning(
        complexity: crate::context::Complexity,
        block: &str,
        key: &str,
    ) -> crate::context::Complexity {
        match LEANING.iter().find(|(b, k, _, _)| *b == block && *k == key) {
            Some((_, _, Lean::Busier, _)) => complexity,
            Some((_, _, Lean::Shorter, _)) => complexity.inverted(),
            None => crate::context::Complexity::Authored,
        }
    }

    /// How far to lean `block.key`, given the producer's knobs (FMM-M07).
    ///
    /// ⛔ **Anything not in [`LEANING`] comes back `0.0` — the model as written**
    /// — so a call site cannot lean a parameter the table does not declare, and
    /// a row deleted by accident shows up as generation changing rather than as
    /// silence. That is `leaning`'s rule above, inherited.
    ///
    /// ⚠ **`Lean::Shorter` negates**, because on such a parameter *smaller* is
    /// busier: a two-beat chord is busier than an eight-beat one. Naming the
    /// inversion here keeps the arithmetic in one place, which is the reason
    /// `Complexity::inverted` exists rather than negating bounds at call sites.
    #[must_use]
    pub fn lean_amount(macros: crate::context::Macros, block: &str, key: &str) -> f32 {
        match LEANING.iter().find(|(b, k, _, _)| *b == block && *k == key) {
            Some((_, _, Lean::Busier, knob)) => macros.amount(*knob),
            Some((_, _, Lean::Shorter, knob)) => -macros.amount(*knob),
            None => 0.0,
        }
    }

    /// How far to lean `block.key`, given the switch AND the knobs (TASK-220).
    ///
    /// ⛔⛔ **ONE AMOUNT, BECAUSE A PARAMETER HAS ONE LEAN.** The switch and the
    /// knob were two separate mechanisms over the same [`LEANING`] table —
    /// `leaning()` for `Complexity`, `lean_amount()` for `Macros` — and only the
    /// second's caller, `number_macro`, was ever wired up. So a row could be live
    /// for the switch and dead for the knob, and five of the seven were: the
    /// Complexity, Humanize and Register knobs moved nothing at all, and Density
    /// and Syncopation moved only the kick. Folding them into one number is what
    /// makes a row's reach a property of the table rather than of which of two
    /// functions its call site happened to use.
    ///
    /// ⛔ **Byte-identical with the knobs centred**, which is the whole safety
    /// property — see [`crate::context::Complexity::amount`] for why ±0.5 is a
    /// proof rather than a choice. A session that has turned nothing draws exactly
    /// as it did before this existed.
    ///
    /// ⚠ **Clamped to the scale [`draws_for`] understands.** Switch and knob can
    /// both be at their busiest; three draws is the most the feature offers, and
    /// asking for more would be a knob that leaves the model behind.
    #[must_use]
    pub fn lean_for(
        complexity: crate::context::Complexity,
        macros: crate::context::Macros,
        block: &str,
        key: &str,
    ) -> f32 {
        (leaning(complexity, block, key).amount() + lean_amount(macros, block, key))
            .clamp(-1.0, 1.0)
    }

    /// A numeric parameter, leaning to the busy end of what the model authored.
    ///
    /// ⛔ **Only a `[min, max]` range leans** (TASK-125). An exact number is the
    /// model being specific and is returned untouched, and a weighted list is a
    /// set of named choices rather than a spread — leaning either would be
    /// overriding the model instead of scaling within it, which is the one thing
    /// this feature must not do.
    pub fn number_leaning(
        block_name: &str,
        block: Option<&Value>,
        key: &str,
        default: f64,
        complexity: crate::context::Complexity,
        macros: crate::context::Macros,
        rng: &mut impl Rng,
    ) -> f64 {
        use crate::dataset::schema::NumSpec;

        let spec: Option<NumSpec> = block
            .and_then(|b| b.get(key))
            .and_then(|v| serde_json::from_value(v.clone()).ok());

        match spec {
            // ⛔ **Through [`lean_for`], so the switch and the knob reach this
            // parameter by the same road** (TASK-220). `number_macro` used to be a
            // second function for the knob half, and it had two call sites against
            // this one's four — which is how three knobs came to move nothing.
            Some(NumSpec::Range([min, max])) if max > min && (max - min).is_finite() => {
                crate::context::draw_leaning(
                    lean_for(complexity, macros, block_name, key),
                    min,
                    max,
                    rng,
                )
            }
            Some(other) => other.sample(rng).unwrap_or(default),
            None => default,
        }
    }

    // ⛔⛔ **`number_macro` WAS HERE, AND ITS OWN DOC ARGUED FOR THE DEFECT**
    // (TASK-220). It read: *"A SEPARATE FUNCTION FROM `number_leaning`, NOT A
    // WIDENED ONE … widening it would have made TASK-125's switch and FMM-M07's
    // knobs share one draw — so moving a knob would change what the complexity
    // switch did, and every saved seed with a non-default complexity would have
    // moved. Call sites choose which they want."*
    //
    // ▶ **The fear was right about a naive widening and wrong about the
    // conclusion.** "Call sites choose" is exactly how three of the five knobs
    // came to move nothing at all: `number_macro` had two call sites, both on
    // `drums.kick`, while `number_leaning` had the rest — so which mechanism a
    // parameter answered was decided by whichever function its author reached
    // for, and the `LEANING` table's `Knob` column was fiction for five of its
    // seven rows.
    //
    // ▶ **And the draws can be shared without moving a saved seed.**
    // `Complexity::amount` is ±0.5, `draws_for(±0.5)` is 2, and `draw_leaning`
    // with two draws keeps the larger or the smaller off the same two
    // `random_range` calls — which is precisely what `Complexity::draw` does for
    // `lean() == ±1`. So one combined amount consumes the stream identically and
    // returns the identical value at every switch setting with the knobs centred.
    // The golden snapshots are what hold that.

    /// Sample a categorical parameter, leaning to one end of an authored order.
    ///
    /// ⛔⛔ **This is the whole of TASK-125's "within the model's own ranges"
    /// rule, in one function.** `order` runs plain → busy and is supplied by the
    /// caller, because busy-ness is a fact about the *parameter*: only
    /// `chords.rs` knows that `vamp` is the plainest harmonic rhythm and only
    /// `bass.rs` knows that `mirror_kick` is the plainest bass. What this does is
    /// scale the **authored** weights by position — so a value the model never
    /// listed stays unreachable at every setting, and a model that authors one
    /// value gets that value whatever the producer asked for. A rage vamp made
    /// busy is still a vamp.
    ///
    /// ⚠ **`Authored` returns `string_spec` exactly**, including its draw from
    /// the same rng position, so the switch's default cannot move a saved seed's
    /// beat by a single note.
    ///
    /// ⚠ A value missing from `order` keeps its authored weight rather than being
    /// dropped or pushed to an end — an unknown name is a model saying something
    /// this function was not told about, and guessing where it sits would be
    /// worse than leaving it alone.
    pub fn string_spec_leaning(
        block_name: &str,
        block: Option<&Value>,
        key: &str,
        complexity: crate::context::Complexity,
        macros: crate::context::Macros,
        order: &[&str],
        rng: &mut impl Rng,
    ) -> Option<String> {
        use crate::dataset::schema::StrSpec;

        let spec: StrSpec = block
            .and_then(|b| b.get(key))
            .and_then(|v| serde_json::from_value(v.clone()).ok())?;

        let StrSpec::Weighted { values, weights } = &spec else {
            return spec.sample(rng).ok();
        };
        // ⛔ **The COMBINED lean, so the knob reaches a categorical too**
        // (TASK-220). This tested `complexity == Authored`, which is why
        // `bassline.rhythm` and `chords.harmonicRhythm` — both `Knob::Complexity`
        // rows in [`LEANING`] — answered the switch and never the knob.
        // ⚠ Zero is the same early-out it always was, and with the knobs centred
        // `lean_for` is exactly `Authored`'s `0.0`, so no saved seed moves.
        let amount = lean_for(complexity, macros, block_name, key);
        if amount == 0.0 || values.len() < 2 {
            return spec.sample(rng).ok();
        }

        // Position each authored value on the plain → busy axis the caller gave,
        // then scale its weight by where it sits.
        let mut scaled: Vec<f64> = match weights {
            Some(w) if w.len() == values.len() => w.clone(),
            _ => vec![1.0; values.len()],
        };
        let mut ranked: Vec<(usize, usize)> = values
            .iter()
            .enumerate()
            .filter_map(|(index, value)| {
                order
                    .iter()
                    .position(|name| name == value)
                    .map(|rank| (index, rank))
            })
            .collect();
        if ranked.len() < 2 {
            return spec.sample(rng).ok();
        }
        ranked.sort_by_key(|(_, rank)| *rank);

        let mut lane: Vec<f64> = ranked.iter().map(|(index, _)| scaled[*index]).collect();
        crate::context::reweight_by(amount, &mut lane);
        for ((index, _), weight) in ranked.iter().zip(lane) {
            scaled[*index] = weight;
        }

        StrSpec::Weighted {
            values: values.clone(),
            weights: Some(scaled),
        }
        .sample(rng)
        .ok()
    }

    /// An authored `register`, clamped to MIDI and to being the right way
    /// round, or `default`.
    pub fn register(block: Option<&Value>, default: (u8, u8)) -> (u8, u8) {
        match pair(block, "register") {
            Some((low, high)) if low < high => {
                (low.clamp(0.0, 127.0) as u8, high.clamp(0.0, 127.0) as u8)
            }
            _ => default,
        }
    }

    /// A two-element numeric array — a register, a velocity range, a ramp.
    pub fn pair(block: Option<&Value>, key: &str) -> Option<(f64, f64)> {
        block
            .and_then(|b| b.get(key))
            .and_then(Value::as_array)
            .filter(|a| a.len() == 2)
            .and_then(|a| Some((a[0].as_f64()?, a[1].as_f64()?)))
            // ⛔ **A range too wide to draw from is not a range.** Both bounds
            // are finite, but `[-1e308, 1e308]` is `inf` wide and
            // `random_range` panics on it — an abort in a release build.
            .filter(|(lo, hi)| (hi - lo).is_finite())
    }

    /// A boolean flag, or a default.
    pub fn flag(block: Option<&Value>, key: &str, default: bool) -> bool {
        block
            .and_then(|b| b.get(key))
            .and_then(Value::as_bool)
            .unwrap_or(default)
    }

    /// A plain string field.
    pub fn text<'a>(block: Option<&'a Value>, key: &str) -> Option<&'a str> {
        block.and_then(|b| b.get(key)).and_then(Value::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::read;
    use crate::rng::root_stream;

    #[test]
    fn a_range_too_wide_to_draw_from_falls_back_rather_than_panicking() {
        // ⛔ Both bounds finite, the width `inf`: `random_range` panics on it,
        // and a release build aborts the host.
        let block = serde_json::json!({ "wide": [-1e308, 1e308] });
        assert_eq!(read::pair(Some(&block), "wide"), None);
        let mut rng = root_stream(1);
        let drawn = read::number_leaning(
            "drums",
            Some(&block),
            "wide",
            7.0,
            crate::context::Complexity::default(),
            crate::context::Macros::default(),
            &mut rng,
        );
        assert!((drawn - 7.0).abs() < f64::EPSILON, "{drawn}");
    }
    use serde_json::json;

    #[test]
    fn a_null_block_reads_as_absent() {
        // The rule a country kit depends on: `"bass808": null` means there is
        // no 808, not an 808 with every field defaulted.
        let drums = json!({ "bass808": null, "kick": { "densityPerBar": 3 } });
        assert!(read::block(Some(&drums), "bass808").is_none());
        assert!(read::block(Some(&drums), "kick").is_some());
        assert!(read::block(Some(&drums), "hihat").is_none());
    }

    #[test]
    fn numbers_read_in_all_three_authoring_forms() {
        let mut rng = root_stream(1);
        let block = json!({
            "exact": 0.5,
            "range": [2, 4],
            "weighted": { "values": [7, 9], "weights": [1, 0] }
        });
        let block = Some(&block);

        assert_eq!(read::number(block, "exact", 0.0, &mut rng), 0.5);
        let ranged = read::number(block, "range", 0.0, &mut rng);
        assert!((2.0..=4.0).contains(&ranged));
        assert_eq!(read::number(block, "weighted", 0.0, &mut rng), 7.0);
        assert_eq!(read::number(block, "missing", 1.25, &mut rng), 1.25);
    }

    #[test]
    fn absent_and_zero_stay_different() {
        let mut rng = root_stream(2);
        let block = json!({ "share": 0.0 });
        let block = Some(&block);
        assert_eq!(read::optional_number(block, "share", &mut rng), Some(0.0));
        assert_eq!(read::optional_number(block, "other", &mut rng), None);
    }

    #[test]
    fn lists_pairs_flags_and_text_read_or_fall_back() {
        let mut rng = root_stream(3);
        let block = json!({
            "pos": ["1", "2&"],
            "register": [17, 31],
            "muteUnderSnare": true,
            "role": "counter_riff",
            "base": { "values": ["8th"], "weights": [1] }
        });
        let block = Some(&block);

        assert_eq!(read::strings(block, "pos"), vec!["1", "2&"]);
        assert_eq!(read::strings(block, "missing"), Vec::<String>::new());
        assert_eq!(read::pair(block, "register"), Some((17.0, 31.0)));
        assert_eq!(read::pair(block, "pos"), None, "not a numeric pair");
        assert!(read::flag(block, "muteUnderSnare", false));
        assert!(!read::flag(block, "missing", false));
        assert_eq!(read::text(block, "role"), Some("counter_riff"));
        assert_eq!(
            read::string_spec(block, "base", &mut rng),
            Some("8th".to_owned())
        );
    }
}
