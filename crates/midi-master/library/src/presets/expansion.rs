//! The **Factory Expansions** — four packs of 350 pitchable instruments,
//! 1400 in all, on the wavetable path.
//!
//! Requested by Mike on 2026-09-04, over several messages: *"grow our 'pitchable'
//! instrument library to another 200+ instruments, like weird pianos, dark
//! violins"*, then *"push it to 300+"*, *"do exactly 350 instruments"*, *"i want
//! something that a moog or synth or something of that nature, like a real
//! synthesizer that costs $100s of dollars would get me"*, and finally *"can you
//! do 3 more packs of 350, that sound nothing like these new one's"* — named
//! *"Factory Expansion 2", "Factory Expansion 3" and "Factory Expansion 4"*. They
//! are their own shelves in the browser rather than being mixed into the existing
//! folders: *"put them as 'Factory Expansion' instead of in the 'Instruments'"*.
//!
//! | Pack | Premise |
//! |---|---|
//! | Factory Expansion | Subtractive analog hardware |
//! | Factory Expansion 2 | FM, phase modulation and early digital |
//! | Factory Expansion 3 | Texture, tape, dust and cinematic dread |
//! | Factory Expansion 4 | Voice, world bodies and the extreme registers |
//!
//! ## ⛔⛔ HOW FOUR PACKS ACTUALLY SOUND DIFFERENT
//!
//! **Four different design premises, not four sets of numbers.** Each pack lives
//! in a different corner of what `pack.rs`'s fingerprint measures — length, RMS,
//! peak, slew, eight harmonic magnitudes, zero crossings and envelope shape:
//!
//! - **Analog** is mid-bright, resonant low-pass, moderate envelopes, mid register.
//! - **FM** is very bright and inharmonic, short, clean, high second oscillator.
//! - **Texture** is slow, dark, noisy, band-passed, long-tailed and drifting.
//! - **Voice** is formant-shaped, consonant, and owns `oct = -2` and `oct = +1..2`,
//!   which nothing else in the library uses.
//!
//! ⚠ A shared de-collision convention sits on top: each pack's cutoffs end in a
//! different digit (analog anything, FM 3 or 7, texture 1 or 9, voice 2 or 6).
//! **That is bookkeeping, not sound design** — a few hertz is inaudible, and it
//! makes an accidental duplicate `(cut, decay)` across 1400 rows nearly
//! impossible. The audible difference is the premise above; this only stops the
//! cheap pre-check from firing on a coincidence.
//!
//! ## ⛔ Why these are tables and not 1400 match arms in `generator.rs`
//!
//! [`super::generator`]'s `archetype` is a match with one arm per instrument, ~15
//! lines each. Written that way this roster would be **twenty thousand lines**,
//! and no reviewer could answer *"are these actually different?"* by reading it.
//! Here each pack is data: one row per instrument, every field visible, grouped
//! into the characters it was designed from.
//!
//! ## ⛔⛔ THE FOUR THINGS THAT MAKE THESE SOUND LIKE HARDWARE
//!
//! The first cut set wavetables, cutoffs and envelopes — and would have sounded
//! like a preset bank. What was missing was everything that makes a *machine*
//! sound like a machine. All four are on every row of every pack:
//!
//! 1. **`phase_free` on both oscillators.** A real oscillator is not phase-reset
//!    when a key goes down, so no two notes begin identically. It is the single
//!    most characteristic analog trait this synth can express, and it was one
//!    bool away the whole time.
//! 2. **`filter.key_track`.** Hardware opens its cutoff as you play up the
//!    keyboard. Without it, low notes are muffled and high notes shrill — the
//!    giveaway of a patch designed at one pitch and never played at another.
//! 3. **Velocity onto the CUTOFF, not only onto level.** A real instrument gets
//!    *brighter* when it is played harder. `docs/build-instruments-prompts.md`
//!    Gate 3.1 calls this *"the single most common way a synthesised instrument
//!    gives itself away"*, and the one most often skipped.
//! 4. **Slow pitch drift on LFO 2.** An analog oscillator wanders a cent or two.
//!    At this depth you do not hear vibrato; you hear the patch being alive.
//!
//! ⚠ Each takes a **per-row** value, so the package is a character rather than a
//! stamp — 1400 patches sharing one drift rate would be its own tell. The
//! drift is additionally scaled **per pack**: digital hardware is more stable than
//! analog, tape wobbles more than either, and a sung row already carries real
//! vibrato on LFO 1 that its drift must stay well under.
//!
//! ⚠ **LFO 2 CARRIES THE DRIFT AS AN ARCHETYPE VALUE, AND DOWNSTREAM MAY MOVE
//! IT — do not read the paragraph above as a guarantee.** Two things act on it
//! after `apply` returns, both deliberately:
//!
//! - `generator::apply_genre` sets `lfo2.rate_hz` and pushes a **second** Lfo2
//!   route onto `OscAFrame` when a genre's `motion` is above 0.5. So on a
//!   high-motion genre LFO 2 does two jobs, and the drift shares it.
//! - `generator::randomize_for_pack_with` re-rolls `lfo2.shape` and `lfo2.rate_hz`
//!   across 0.05–6.0 Hz for the 24 variations. At the top of that range the drift
//!   depth reads as a light shimmer rather than as instability.
//!
//! ▶ **That is the same treatment every other value in a row gets** — the cutoff,
//! the envelopes and the warp are all reshaped per genre and per variation, and
//! that reshaping is exactly what makes an instrument sound different in 69
//! genres. The row is a starting point, not a final patch. ⛔ **What would be a
//! bug is a row that needs its drift untouched to sound right**, so no row is
//! written that way.
//!
//! ## ⛔ What every row has to survive
//!
//! `library/src/slot.rs` renders every instrument × every variation in every
//! genre. Mike's instruction was that **no expansion instrument may sound like one
//! he has already authored, or like one in another pack** — and that is not a new
//! gate. It is exactly what `sweep(genre)` already asserts, over all 1648
//! instruments at once, and passing it for all 69 genres *is* the proof.
//!
//! ⚠ **That sweep is now the most expensive test in the repo.** 1648 × 24 × 69
//! is close to three million renders. Budget for it, and never reach for a sample
//! instead of a shard — a sampled gate is a gate that misses the one that broke.
//!
//! ⛔⛔ **NOTHING ANYWHERE USES `WarpMode::Mirror`, AT ANY OCTAVE.** Rectifying an
//! oscillator renders DC: `Trap Donk Bass 16` measured zero crossings and a mean
//! of +0.375 while passing every level check in the file.
//!
//! ⚠ **The pre-check here first read "at or below octave −1", and that leniency
//! cost a whole sweep.** `pack.rs`'s
//! `no_preset_in_the_library_is_built_with_a_rectifying_warp` is absolute — one
//! `Mirror` on either oscillator at any octave fails it. Three rows sat at octaves
//! 1 and 2, passed the lenient version, and rendered DC; because DC fingerprints
//! identically, **all 69 genre sweeps failed as well**. One wrong comparison,
//! seventy red tests. A cheap pre-check is only worth having when it states the
//! same rule as the expensive one.
//!
//! ⚠ **No trademarks.** `scripts/check-product-names.mjs` bans two words today, so
//! this is judgement rather than a gate: no row names a manufacturer, a model
//! number, or a product a producer could mistake for the real thing.

use synth::filter::FilterMode;
use synth::lfo::LfoShape;
use synth::modulation::{ModDest, ModRoute, ModSource};
use synth::oscillator::WarpMode;
use synth::patch::{Patch, SubShape};

use super::taxonomy::{Collection, Family, Instrument};

/// One expansion instrument, as data.
///
/// ⚠ **Every field is set on every row** — there is no `..Default` here on
/// purpose. A row that inherits half its character is a row whose character you
/// cannot read, and these tables exist to be read.
pub struct Spec {
    /// What the browser shows. The one place an expansion name is written, which
    /// is why `taxonomy::Instrument::name` delegates here rather than carrying a
    /// second copy of the roster's strings.
    pub name: &'static str,
    /// Which shelf it sits on. Delegated to by `Instrument::collection`.
    pub collection: Collection,
    /// Which family it files under. ⚠ `Instrument::family` answers from its own
    /// match, not from here; `every_row_agrees_with_the_taxonomy_on_its_family`
    /// holds the two together.
    pub family: Family,
    pub wave: usize,
    pub oct: i32,
    pub semi: i32,
    pub uni: usize,
    pub det: f32,
    pub spread: f32,
    pub warp: WarpMode,
    pub warp_amt: f32,
    pub fmode: FilterMode,
    pub cut: f32,
    pub res: f32,
    pub drive: f32,
    pub fenv: f32,
    /// How much note pitch opens the cutoff — analog trait 2.
    pub key_track: f32,
    pub adsr: (f32, f32, f32, f32),
    /// The filter envelope, where the character needs one.
    pub menv: Option<(f32, f32, f32, f32)>,
    pub sub: Option<(SubShape, f32, i32)>,
    pub noise: f32,
    /// The audible motion: shape, rate, destination, depth.
    pub lfo: Option<(LfoShape, f32, ModDest, f32)>,
    /// A second oscillator: wavetable, semitones, fine, level, octave.
    pub oscb: Option<(usize, i32, f32, f32, i32)>,
    /// Sub-audio pitch wander — analog trait 4. Rate in Hz, depth in semitones.
    pub drift: (f32, f32),
    /// Velocity onto the cutoff — analog trait 3, and Gate 3.1.
    pub vel_cut: f32,
    /// Portamento, on the mono-voiced characters only.
    pub glide: f32,
}

/// The row for an instrument, from whichever pack holds it.
///
/// ⚠ **Four lookups worst case, each a jump table.** `sweep` asks this question
/// close to three million times, so the order matters slightly and the shape
/// matters a lot: a linear walk of 1400 rows would not be free at that volume.
pub fn spec(inst: Instrument) -> Option<&'static Spec> {
    super::expansion_1_analog::spec(inst)
        .or_else(|| super::expansion_2_fm::spec(inst))
        .or_else(|| super::expansion_3_texture::spec(inst))
        .or_else(|| super::expansion_4_voice::spec(inst))
}

/// How many instruments the expansions ship, across all four packs.
///
/// ⚠ `cfg(test)`, for [`all`]'s reason: its own test is its only caller.
#[cfg(test)]
fn len() -> usize {
    super::expansion_1_analog::ROSTER.len()
        + super::expansion_2_fm::ROSTER.len()
        + super::expansion_3_texture::ROSTER.len()
        + super::expansion_4_voice::ROSTER.len()
}

/// Every row in every pack, for the gates below.
///
/// ⚠⚠ **`cfg(test)` because the tests are its only caller, and leaving it
/// off cost two gates.** `cargo clippy --all-targets` compiles the test target, where
/// this IS used, so it reported clean — while `cargo build --lib` for `wasm32` under
/// `-D warnings` failed on `function \`all\` is never used`. **`--all-targets` hides a
/// lib-only dead-code warning**, which is exactly the shape that reaches CI and not
/// the desk. ⛔ A `pub` would silence it by widening the API, which is the wrong
/// direction.
#[cfg(test)]
fn all() -> impl Iterator<Item = &'static Spec> {
    super::expansion_1_analog::ROSTER
        .iter()
        .chain(super::expansion_2_fm::ROSTER.iter())
        .chain(super::expansion_3_texture::ROSTER.iter())
        .chain(super::expansion_4_voice::ROSTER.iter())
}

/// Write a spec onto a patch.
///
/// ⚠ **Called INSTEAD of `archetype`'s match, not after it** — an expansion
/// instrument has no Factory character to layer over. `apply_genre` still runs on
/// top, which is what keeps the 69-genre distinctness gate satisfied without this
/// file knowing anything about genres.
pub fn apply(p: &mut Patch, s: &Spec) {
    p.osc_a.enabled = true;
    p.osc_a.wavetable = s.wave;
    p.osc_a.octave = s.oct;
    p.osc_a.semitones = s.semi;
    p.osc_a.unison = s.uni;
    p.osc_a.unison_detune = s.det;
    p.osc_a.unison_spread = s.spread;
    p.osc_a.warp = s.warp;
    p.osc_a.warp_amt = s.warp_amt;
    // ⛔ Analog trait 1: a hardware oscillator is not reset by a key press.
    p.osc_a.phase_free = true;

    if let Some((wave, semi, fine, level, oct)) = s.oscb {
        p.osc_b.enabled = true;
        p.osc_b.wavetable = wave;
        p.osc_b.semitones = semi;
        p.osc_b.fine = fine;
        p.osc_b.level = level;
        p.osc_b.octave = oct;
        p.osc_b.phase_free = true;
    } else {
        p.osc_b.enabled = false;
    }

    if let Some((shape, level, oct)) = s.sub {
        p.sub.enabled = true;
        p.sub.shape = shape;
        p.sub.level = level;
        p.sub.octave = oct;
    }

    if s.noise > 0.0 {
        p.noise.enabled = true;
        p.noise.level = s.noise;
    }

    p.filter.enabled = true;
    p.filter.mode = s.fmode;
    p.filter.cutoff = s.cut;
    p.filter.res = s.res;
    p.filter.drive = s.drive;
    p.filter.env_amount = s.fenv;
    // ⛔ Analog trait 2.
    p.filter.key_track = s.key_track;

    let (a, d, sus, r) = s.adsr;
    p.amp_env.attack = a;
    p.amp_env.decay = d;
    p.amp_env.sustain = sus;
    p.amp_env.release = r;

    if let Some((ma, md, ms, mr)) = s.menv {
        p.mod_env.attack = ma;
        p.mod_env.decay = md;
        p.mod_env.sustain = ms;
        p.mod_env.release = mr;
    }

    if let Some((shape, rate, dest, depth)) = s.lfo {
        p.lfo1.shape = shape;
        p.lfo1.rate_hz = rate;
        p.mod_matrix
            .push(ModRoute::new(ModSource::Lfo1, dest, depth));
    }

    // ⛔ Analog trait 4: the drift. LFO 1 above carries the audible motion.
    //
    // ⚠ **This is the archetype's value and downstream may change it.**
    // `apply_genre` adds a second Lfo2 route on a high-motion genre and
    // `randomize_for_pack` re-rolls the rate per variation — see the module doc.
    // Written here so the row has a defined starting point, not so it survives.
    let (drift_rate, drift_depth) = s.drift;
    p.lfo2.shape = LfoShape::Triangle;
    p.lfo2.rate_hz = drift_rate;
    p.mod_matrix.push(ModRoute::new(
        ModSource::Lfo2,
        ModDest::OscAPitch,
        drift_depth,
    ));

    // ⛔ Analog trait 3, and Gate 3.1: harder is BRIGHTER, not just louder.
    p.mod_matrix.push(ModRoute::new(
        ModSource::Velocity,
        ModDest::FilterCutoff,
        s.vel_cut,
    ));

    p.glide = s.glide;
}

/// The sustain level at or below which a Keys row is struck or plucked rather
/// than held — a piano, a hammer, a zither, a quill — and not an organ or a
/// bellows.
const STRUCK_SUSTAIN: f32 = 0.3;

/// The attack at or under which a Keys row is struck rather than swelled. ⚠
/// Measured: the 130 struck rows reach full level in 30 ms or less, and the 27
/// that swell — the tape and dust pianos — take 180 ms or more. Nothing lies
/// between.
const STRUCK_ATTACK: f32 = 0.05;

/// Where a dying key's tone settles: a firm C4 keeps what is under 600 Hz, the
/// frequency above which the acoustic pianos' upper partials die faster
/// (`synth::piano`, `t60_fref`).
const TAIL_HZ: f32 = 600.0;

/// The velocity a dying key is darkened from: a firm strike, not the firmest.
///
/// ⚠ **Not 1.0** (review, 2026-10-12). Measured from the firmest strike, the
/// tail settles at `600 · 2^(−8 · vel_cut · (1 − v))` Hz, which for a soft note
/// is under its own fundamental — Brass Hammer at velocity 64 ended near 180 Hz
/// on a 262 Hz C4, so a soft note choked rather than darkened. From 0.8 a firm
/// C4 still ends under 1 kHz and a soft one keeps its fundamental.
const FIRM: f32 = 0.8;

/// A struck note: it reaches full level fast and then dies. Read off the patch
/// that plays, after the articulation has had its say.
pub fn struck(p: &Patch) -> bool {
    p.amp_env.attack <= STRUCK_ATTACK && p.amp_env.sustain <= STRUCK_SUSTAIN
}

/// ⛔ TASK-235: Bright Reed was Reed Pipe's resonant peak set a little higher,
/// and the two measured alike (1.47 dB apart, envelopes the same). Bright means
/// open: a low-pass well above the reed, its resonance eased. Applied on the
/// sound that plays (the acoustic voice); the classic voice keeps `shared-v14`'s.
pub fn bright_reed_opens(p: &mut Patch, inst: Instrument) {
    if inst != Instrument::WvBrightReed {
        return;
    }
    p.filter.mode = FilterMode::LowPass;
    p.filter.cutoff = (p.filter.cutoff * 7_200.0 / 3_052.0).min(19_000.0);
    p.filter.res = (p.filter.res - 0.26).max(0.0);
}

/// How loud a sub oscillator is, against the main oscillator, for the voice to
/// be written around it. ⚠ Between two measured groups: the layer a heavy genre
/// adds under a bass is 0.22 at most (`generator::apply_genre`, its weight),
/// and the quietest sub a row is written around is 0.45 once a variation has
/// moved it (0.6 × 0.75).
const SUB_CARRIES: f32 = 0.3;

/// ⛔ **A synth bass plays the note that is written** (TASK-252; owner,
/// 2026-11-03: *"yes"*). The wavetable bass archetypes and the expansions' synth
/// basses put their main oscillator an octave under the note, so a line written
/// at E1 sounded at E0, about 20 Hz, and only the modelled basses played the
/// written pitch (found by the genre defaults' listening sheet, 2026-10-28).
///
/// The voice's fundamental is its sub oscillator where it is written around
/// one ([`SUB_CARRIES`]), else its main oscillator. Where that sits under the
/// note, every oscillator moves up by as much, together, so their intervals
/// stand: a Reese's two saws still beat, a sub written an octave under its saw
/// is the note with the saw an octave over it, and a voice whose sub already
/// plays the note over a contra oscillator is left as it is. ⚠ Read off the
/// family and the patch, never a list of names, so a bass added later is
/// covered. A modelled bass reads none of this and already plays the note.
///
/// ⛔ **Run last, on the patch that plays, in the acoustic voice only**
/// (`PresetId::build_with`), never in the archetype: a variation tells a sub by
/// its main oscillator sitting under the note (`randomize_for_pack_with`'s
/// `is_sub`), and a sub that stopped looking like one had its sine swapped for
/// a detuned saw, the *"staticy clicking"* of 2026-08-31. The classic voice is
/// a sound made before this, made again byte for byte.
pub fn a_bass_plays_the_written_note(p: &mut Patch, inst: Instrument) {
    if inst.family() != Family::Bass || p.engine.is_modelled() {
        return;
    }
    let carried = p.sub.enabled && p.sub.level >= SUB_CARRIES * p.osc_a.level;
    let fundamental = if carried {
        p.sub.octave
    } else {
        p.osc_a.octave
    };
    let under = -fundamental;
    if under <= 0 {
        return;
    }
    p.osc_a.octave += under;
    p.osc_b.octave += under;
    p.sub.octave += under;
}

/// ⛔⛔ **A STRUCK KEY'S TONE DARKENS AS ITS NOTE DIES** — Mike, 2026-10-12, of
/// the Ivory Hall expansions after the acoustic pianos were fixed: *"what about
/// Ivory Hall Instruments like the 'Trap Ancient Zither' and 'Trap Brass
/// Hammer', do those all carry those same fixes … it doesn't sound like they
/// do"*. They did not. Measured over a held C4, the share of a Trap
/// variation's sound above 1 kHz went 0.147 → 0.160 for Brass Hammer and
/// 0.020 → 0.020 for Ancient Zither while each fell 21–22 dB. Every row's tone
/// was fixed after its first 0.1–0.7 s, so the attack's buzz rode the whole
/// decay down.
///
/// ▶ **The amp envelope closes the filter** from a firm strike's cutoff down to
/// [`TAIL_HZ`], with the cutoff lowered by the same amount, so the strike
/// sounds where the patch put it and the tone darkens **as much as the note
/// dies**. ⚠ The distance counts the velocity's brightness: `vel_cut` keeps a
/// firm note 2–4 octaves brighter for its whole life, and a fixed four-octave
/// close left Brass Hammer and Ancient Zither near 1.5 kHz two seconds in. A
/// patch already darker than the tail is left alone.
///
/// ⛔ **Run last, on the patch that plays** (review, 2026-10-12):
/// `PresetId::build_with` calls this after the genre, the variation, the
/// articulation and the tone. Run inside the row's own build, a tone's cutoff
/// floor lifted the lowered cutoff back up and opened the strike wide, and a
/// Swell's slow envelope turned the route into a filter sweep.
///
/// ▶ **A struck Peak becomes a low-pass with the same resonance.** A Peak
/// passes every partial above its cutoff whatever the cutoff does (`LP − HP`),
/// so nothing could darken it. ⚠ A Notch — the Hollow tone's — is left alone:
/// the notch is the tone. ⚠ A *held* note — an organ, a bellows, an electric
/// piano held at half — is left alone: it does not die. ⚠ So is one that
/// *swells*: the envelope would open its filter on the way in as well.
pub fn keys_darken_as_they_die(p: &mut Patch, inst: Instrument) {
    let Some(s) = spec(inst) else {
        return;
    };
    if s.family != Family::Keys || !struck(p) {
        return;
    }
    if p.filter.mode == FilterMode::Peak {
        p.filter.mode = FilterMode::LowPass;
    }
    if p.filter.mode != FilterMode::LowPass {
        return;
    }
    let vel_cut: f32 = p
        .mod_matrix
        .iter()
        .filter(|r| r.enabled && r.source == ModSource::Velocity && r.dest == ModDest::FilterCutoff)
        .map(|r| r.amount)
        .sum();
    // octaves (÷ 8) from a firm strike's cutoff down to the tail
    let close = (p.filter.cutoff / TAIL_HZ).log2() / 8.0 + FIRM * vel_cut;
    if close <= 0.0 {
        return;
    }
    p.filter.cutoff *= (-8.0 * close).exp2();
    p.mod_matrix.push(ModRoute::new(
        ModSource::AmpEnv,
        ModDest::FilterCutoff,
        close,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_expansions_are_the_size_they_say_they_are() {
        assert_eq!(super::super::expansion_1_analog::ROSTER.len(), 350);
        assert_eq!(super::super::expansion_2_fm::ROSTER.len(), 350);
        assert_eq!(super::super::expansion_3_texture::ROSTER.len(), 350);
        assert_eq!(super::super::expansion_4_voice::ROSTER.len(), 350);
        assert_eq!(len(), 1400);
    }

    #[test]
    fn every_name_is_unique_across_all_four_packs() {
        let mut seen = std::collections::BTreeSet::new();
        for spec in all() {
            assert!(!spec.name.trim().is_empty(), "a row has no name");
            assert!(
                seen.insert(spec.name),
                "two rows are called {:?}",
                spec.name
            );
        }
    }

    /// ⛔ **The two strongest levers on `pack.rs`'s fingerprint.** Mike's
    /// instruction was that no expansion instrument may sound like one he already
    /// authored or one in another pack, and `sweep` is what proves that over the
    /// whole library. This is the cheap pre-check that catches a careless edit
    /// long before a three-million-render sweep does.
    #[test]
    fn no_two_rows_anywhere_share_a_cutoff_and_decay() {
        let mut seen = std::collections::BTreeMap::new();
        for spec in all() {
            let key = (spec.cut.to_bits(), spec.adsr.1.to_bits());
            if let Some(other) = seen.insert(key, spec.name) {
                panic!(
                    "{:?} and {:?} share cutoff {} and decay {}",
                    other, spec.name, spec.cut, spec.adsr.1
                );
            }
        }
    }

    /// ⛔⛔ **NOTHING RECTIFIES, AT ANY OCTAVE.** Rectifying an oscillator
    /// renders DC, which is loud and silent at once and passed every level check
    /// written before 2026-09-01.
    ///
    /// ⚠⚠ **This test first read `if spec.oct <= -1`, and that cost a full
    /// sweep.** `pack.rs`'s `no_preset_in_the_library_is_built_with_a_rectifying_warp`
    /// is absolute — it walks every genre x instrument x variation and fails on a
    /// single `Mirror` on either oscillator, whatever the octave. Three rows sat at
    /// `oct` 1 and 2 and passed the lenient version, then rendered DC; because DC
    /// fingerprints identically, **all 69 genre distinctness sweeps failed too**.
    /// One wrong comparison, seventy red tests. The rule here now matches the rule
    /// there, which is the only way a cheap pre-check is worth having.
    #[test]
    fn nothing_rectifies_anywhere() {
        for spec in all() {
            assert!(
                spec.warp != WarpMode::Mirror,
                "{:?} rectifies at octave {}",
                spec.name,
                spec.oct
            );
        }
    }

    /// The analog package is on every row, or it is a character rather than a
    /// property and the next row added will quietly not have it.
    #[test]
    fn every_row_carries_the_analog_package() {
        for spec in all() {
            assert!(spec.key_track > 0.0, "{:?} does not key-track", spec.name);
            assert!(spec.vel_cut > 0.0, "{:?} ignores velocity", spec.name);
            assert!(
                spec.drift.0 > 0.0 && spec.drift.1 > 0.0,
                "{:?} does not drift",
                spec.name
            );
            assert!(spec.noise > 0.0, "{:?} has no noise floor", spec.name);
        }
    }

    /// ⛔⛔ **A HIGH-PASS ABOVE THE FUNDAMENTAL IS A MUTE, NOT A FILTER.**
    ///
    /// This is the rule the third sweep bought. 37 presets sat below `pack.rs`'s
    /// preview-level floor and **every one of them was a `HighPass` between 5.1 and
    /// 9.4 kHz** — the audition note is around C4, so a high-pass up there removes
    /// the fundamental and every harmonic carrying the body of the sound. Raw RMS
    /// came out at 0.0021 against the 0.0033 a preset needs to survive the 12x
    /// preview lift.
    ///
    /// ⚠ **The texture pack proves the diagnosis rather than contradicting
    /// it.** Its high-pass rows are all at or below this ceiling, deliberately, and
    /// not one of them was ever flagged. Low high-pass: a filter. High high-pass: a
    /// mute.
    ///
    /// ⛔ **`Peak` is what a row reaching for brightness actually wants** — it
    /// keeps the whole signal and puts a resonance at the cutoff, so the character
    /// survives without the body being discarded. That is also why no row uses
    /// `BandPass`: a band-pass throws away everything outside its band, which cost
    /// the *second* sweep.
    #[test]
    fn no_high_pass_sits_above_the_note_it_will_be_played_at() {
        /// ⛔⛔ **250 Hz, AND THE FIRST VERSION OF THIS SAID 1,000 — WHICH LET
        /// TWELVE MORE ROWS THROUGH.** The audition note is near C4, about **262 Hz**,
        /// so the only high-pass that leaves a note's body intact is one BELOW its
        /// fundamental. A ceiling of 1 kHz permitted twelve rows at 311-979 Hz, every
        /// one of which removes its own fundamental; `Wax Choir` at 589 Hz was simply
        /// the one that fell under the preview floor, and the other eleven survived on
        /// noise and drive rather than on being right.
        /// ⚠ There are now **no high-pass rows at all** — all of them read better
        /// as `Peak`. The constant stays as the rule for anything added later.
        const CEILING: f32 = 250.0;
        for spec in all() {
            if spec.fmode == FilterMode::HighPass {
                assert!(
                    spec.cut <= CEILING,
                    "{:?} high-passes at {} Hz, which mutes it",
                    spec.name,
                    spec.cut
                );
            }
        }
    }

    /// ⛔ **No row band-passes.** A band-pass discards everything outside its
    /// band, which is most of the spectrum — 1,715 presets in one genre fell below
    /// the preview floor because of it. A formant is a resonance ON a full-spectrum
    /// source, so `Peak` is both louder and more accurate.
    #[test]
    fn nothing_band_passes() {
        for spec in all() {
            assert!(
                spec.fmode != FilterMode::BandPass,
                "{:?} band-passes, which throws away its body",
                spec.name
            );
        }
    }

    /// ⚠ Drift is instability, not vibrato. Above a few cents it stops being a
    /// character and becomes a broken tuning.
    #[test]
    fn the_drift_is_inaudible_as_vibrato() {
        for spec in all() {
            assert!(
                spec.drift.1 <= 0.05,
                "{:?} drifts {} semitones, which is vibrato",
                spec.name,
                spec.drift.1
            );
            assert!(
                spec.drift.0 <= 0.5,
                "{:?} drifts at audio-adjacent speed",
                spec.name
            );
        }
    }

    /// ⚠ **A row's family is written twice** — on the row and in
    /// `Instrument::family`'s match — and nothing held them together (the RC
    /// mark, 2026-11-12). The browser files by the match and
    /// `keys_darken_as_they_die` reads the row, so a disagreement would be one
    /// instrument filed as Keys and darkened as something else.
    #[test]
    fn every_row_agrees_with_the_taxonomy_on_its_family() {
        for instrument in Instrument::ALL {
            if let Some(row) = spec(*instrument) {
                assert_eq!(row.family, instrument.family(), "{:?}", row.name);
            }
        }
    }

    /// ⛔ Every row must belong to the pack whose file it is in. A copy-paste
    /// between rosters is otherwise invisible until the browser draws it on the
    /// wrong shelf.
    #[test]
    fn every_row_is_on_the_shelf_its_file_names() {
        for (roster, collection) in [
            (
                super::super::expansion_1_analog::ROSTER,
                Collection::Expansion,
            ),
            (super::super::expansion_2_fm::ROSTER, Collection::Expansion2),
            (
                super::super::expansion_3_texture::ROSTER,
                Collection::Expansion3,
            ),
            (
                super::super::expansion_4_voice::ROSTER,
                Collection::Expansion4,
            ),
        ] {
            for spec in roster {
                assert_eq!(
                    spec.collection, collection,
                    "{:?} is filed under the wrong collection",
                    spec.name
                );
            }
        }
    }
}
