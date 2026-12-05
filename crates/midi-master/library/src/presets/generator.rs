//! The procedural preset generator.
//!
//! `archetype(instrument)` builds the structural skeleton of a sound (which
//! oscillators, envelope shape, filter type). `apply_genre` then reshapes it with
//! the genre's production dials. A seeded RNG adds controlled variation so every
//! (instrument, genre, seed) triple yields a distinct but idiomatic patch.
//!
//! `randomize_for_pack` is the sample-pack variant: it perturbs oscillators and
//! LFOs more aggressively while staying inside the archetype's musical envelope,
//! so generated packs sound like deliberate variations rather than noise.

use super::PianoVoice;
use synth::engine_kind::EngineKind;
use synth::filter::FilterMode;
use synth::lfo::LfoShape;
use synth::modulation::{ModDest, ModRoute, ModSource};
use synth::noise::NoiseColor;
use synth::oscillator::WarpMode;
use synth::patch::{Patch, SubShape};
use synth::Rng;

use super::genre_profile::{profile, GenreProfile};
use super::taxonomy::{Family, Genre, Instrument};

/// Factory wavetable indices (see `synth::wavetable::WavetableSet::factory`).
pub(crate) mod wt {
    pub const SINE: usize = 0;
    pub const BASIC: usize = 1;
    pub const SAW: usize = 2;
    pub const SQUARE: usize = 3;
    pub const TRIANGLE: usize = 4;
    pub const PWM: usize = 5;
    pub const HARMONIC: usize = 6;
    pub const VOX: usize = 7;
    pub const DIGITAL: usize = 8;
    pub const REESE: usize = 9;
}

/// Build a finished patch for an (instrument, genre) pair, its hammered pianos
/// in `voice` — [`PianoVoice::Classic`] is every preset exactly as it was built
/// before the measured acoustic voice (`tests/classic_pianos.rs` holds it to
/// `shared-v14`'s fingerprints).
pub fn generate_with(instrument: Instrument, genre: Genre, seed: u64, voice: PianoVoice) -> Patch {
    let mut rng = Rng::new(seed);
    let prof = profile(genre);
    let mut p = archetype(instrument, &mut rng, voice);
    apply_genre(&mut p, instrument, &prof, &mut rng, voice);
    finalize(&mut p, instrument, genre);
    p
}

/// A more adventurous variation used when filling a sample pack: the structure
/// and character are preserved, but oscillator and LFO settings are re-rolled.
/// Its hammered pianos in `voice`, as [`generate_with`].
pub fn randomize_for_pack_with(
    instrument: Instrument,
    genre: Genre,
    seed: u64,
    variation: usize,
    voice: PianoVoice,
) -> Patch {
    let mut rng = Rng::new(seed);
    let prof = profile(genre);
    let mut p = archetype(instrument, &mut rng, voice);
    apply_genre(&mut p, instrument, &prof, &mut rng, voice);

    // ⛔⛔ **A MODELLED ENGINE IGNORES EVERY LINE BELOW** — Mike, 2026-08-31:
    // *"'House 808 Sub 1-24' are basically all the same sub, not a difference in
    // any of them"*, and the same for the upright bass. Measured: variations 0–5
    // of `Sub808` came back **byte-identical**, correlation 1.0000, while the
    // patch's `wavetable` dutifully changed from 1 to 5 to 6 to 9 and its cutoff
    // wandered 9,889–19,000 Hz. All of that is wavetable-synth state, and
    // `Sub808` routes to `EngineChoice::DrumMachine` — a physical model that
    // reads its own parameters and nothing here. Roughly half the library is
    // modelled, so half of the 24 variations per combo were one sound repeated.
    if p.engine.is_modelled() {
        // ⚠ The archetype's model before the tour, so the bass grid is built
        // from the instrument's own values and not from a toured one already
        // pushed against a limit (808 Sub 17 and 18 both sat at full decay).
        // ⚠ The acoustic voice only: the classic voice is `shared-v14`'s, byte
        // for byte, so a copy made in it reprints the same (`classic_pianos.rs`).
        let before = (instrument.family() == Family::Bass && voice == PianoVoice::Acoustic)
            .then(|| p.model.clone());
        randomize_modelled(&mut p, &mut rng, variation, voice, before.is_some());
        if let Some(before) = before {
            spread_modelled_bass(&mut p, &before, variation);
        }
        finalize(&mut p, instrument, genre);
        return p;
    }
    // ⚠ The archetype's own envelope and filter, before any re-roll: the bass
    // grid (`spread_bass`) is built from these, not from a dice roll's result.
    let base = BassBase::of(&p);

    // --- Oscillator re-roll ---
    let fam = instrument.family();
    // ⛔⛔ **A SUB IS A SINE, AND SWAPPING IT IS NOT A VARIATION** — Mike, same
    // day: *"the 'House Sub Bass 1-24' just sounds like a staticy clicking sound
    // instead of a sub bass sample."* `SubBass`' archetype is a sine an octave
    // down behind a 400 Hz filter, auditioned at C1 — about 32 Hz. Swapping that
    // for a saw, a square or a PWM, then warping it up to 0.7 and stacking nine
    // detuned unison voices, is not a different sub: at 32 Hz it is the edges,
    // the beating and the aliasing, which is exactly the static he heard.
    //
    // ⚠ The classic voice keeps `shared-v14`'s rule, byte for byte: any sine an
    // octave down, whatever its family.
    let low_sine = p.osc_a.wavetable == wt::SINE && p.osc_a.octave <= -1;
    let sub = if voice == PianoVoice::Classic {
        low_sine
    } else {
        is_sub(instrument, &p)
    };
    if sub {
        // What actually distinguishes two 808 subs: how long it rings, how hard
        // it is driven, and how much weight the sub oscillator carries.
        if voice == PianoVoice::Classic {
            // `shared-v14`'s jitter, kept exactly for the classic voice.
            p.amp_env.decay *= rng.range(0.6, 1.8);
            p.amp_env.release *= rng.range(0.7, 1.6);
            p.fx.drive = (p.fx.drive + rng.range(0.0, 0.35)).clamp(0.0, 0.8);
            if p.sub.enabled {
                p.sub.level = (p.sub.level * rng.range(0.75, 1.25)).clamp(0.0, 1.0);
            }
            p.filter.cutoff = (p.filter.cutoff * rng.range(0.7, 1.6)).clamp(60.0, 2000.0);
            finalize(&mut p, instrument, genre);
            return p;
        }
        if p.sub.enabled {
            p.sub.level = (p.sub.level * rng.range(0.75, 1.25)).clamp(0.0, 1.0);
        }
        // ⛔ TASK-235: on the grid, not jittered around one point.
        spread_bass(&mut p, &base, &mut rng, variation);
        p.filter.cutoff = p.filter.cutoff.clamp(60.0, 2000.0);
        finalize(&mut p, instrument, genre);
        return p;
    }
    if fam != Family::Percussion {
        // Swap in a related wavetable and move the morph position.
        let palette: &[usize] = match fam {
            Family::Bass => &[wt::SAW, wt::SQUARE, wt::REESE, wt::PWM, wt::HARMONIC],
            Family::Lead => &[wt::SAW, wt::SQUARE, wt::DIGITAL, wt::PWM, wt::HARMONIC],
            Family::Pad | Family::Vocal => &[wt::VOX, wt::HARMONIC, wt::BASIC, wt::SAW],
            Family::Mallet | Family::Plucked => &[wt::SINE, wt::TRIANGLE, wt::BASIC, wt::HARMONIC],
            Family::Fx => &[wt::REESE, wt::DIGITAL, wt::VOX, wt::HARMONIC],
            _ => &[wt::BASIC, wt::HARMONIC, wt::SAW, wt::TRIANGLE],
        };
        p.osc_a.wavetable = *rng.pick(palette);
        p.osc_a.wt_pos = rng.range(0.0, 1.0);
        // ⛔⛔ **MIRROR IS NOT OFFERED TO A VARIATION AT ALL** — Mike,
        // 2026-09-01. It rectifies, and the absolute value of a symmetric wave is
        // a **constant**: `Trap Donk Bass 16` measured zero crossings, a mean of
        // +0.375 and a peak of 0.667, which is loud on any meter and silent to an
        // ear.
        //
        // ⛔ **My first fix excluded it for the bass family only, and that was
        // wrong twice over.** He came back with `Trap Hard Lead 19, 20, 22` and
        // `Trap Supersaw Lead 5, 11, 12, 13` — leads, at octave 0 — and told me to
        // *"cross-check my entire library for the WarpMode::Mirror bug, not just
        // one category."* Rectification is not a bass phenomenon; it is what the
        // mode does to any wave symmetric about zero, which is most of them.
        //
        // ⚠ **Removed from the variation re-roll, not from the engine.** An
        // authored patch may still ask for it deliberately — a rectifier is a real
        // effect on the right source. What it may not be is one of twenty-four
        // dice rolls applied to a wave nobody chose, which is how it reached
        // twelve presets across two families with nothing to say it had.
        p.osc_a.warp = *rng.pick(&WarpMode::RANDOMIZABLE);
        p.osc_a.warp_amt = rng.range(0.0, 0.7);
        if p.osc_b.enabled {
            p.osc_b.wavetable = *rng.pick(palette);
            p.osc_b.wt_pos = rng.range(0.0, 1.0);
            p.osc_b.fine = rng.range(-14.0, 14.0);
        }
        // Detune / unison variation.
        p.osc_a.unison = (p.osc_a.unison as f32 * rng.range(0.7, 1.6))
            .round()
            .clamp(1.0, 9.0) as usize;
        p.osc_a.unison_detune *= rng.range(0.6, 1.5);
    }

    // --- LFO re-roll ---
    p.lfo1.shape = *rng.pick(&LfoShape::ALL);
    p.lfo1.rate_hz = rng.range(0.15, 9.0);
    p.lfo2.shape = *rng.pick(&LfoShape::ALL);
    p.lfo2.rate_hz = rng.range(0.05, 6.0);

    // --- Filter movement ---
    p.filter.cutoff *= rng.range(0.65, 1.5);
    p.filter.cutoff = p.filter.cutoff.clamp(60.0, 19000.0);
    p.filter.res = (p.filter.res + rng.range(-0.1, 0.25)).clamp(0.0, 0.85);

    // --- Envelope variation, scaled to the instrument's natural time-feel ---
    p.amp_env.decay *= rng.range(0.7, 1.45);
    p.amp_env.release *= rng.range(0.7, 1.5);
    if p.amp_env.sustain > 0.05 {
        p.amp_env.sustain = (p.amp_env.sustain * rng.range(0.8, 1.2)).clamp(0.0, 1.0);
    }
    // ⛔ TASK-235: a bass's length and tone come off the grid instead.
    if fam == Family::Bass && voice == PianoVoice::Acoustic {
        spread_bass(&mut p, &base, &mut rng, variation);
    }

    finalize(&mut p, instrument, genre);
    p
}

/// A sub: a bass or a drum whose main oscillator is a sine an octave or more
/// under the note. Its variations leave the sine alone, and the genre keeps it
/// dry.
///
/// ⚠ **Read off the family and the patch, not off a list of instrument
/// names**, so an instrument added later that is also one is covered without
/// anyone remembering to add it.
///
/// ⛔ **One rule** (Q14; Mike, 2026-11-14: *"unify"*). The variations read
/// the patch alone and the genre's reverb read two names, Kick and Sub Bass.
/// The names gave the families; the patch says which of them. The patch alone
/// also caught 16 deep pads, organs, pianos, bells and flutes, and a dry
/// Cavern Organ is not a sub.
fn is_sub(inst: Instrument, p: &Patch) -> bool {
    matches!(inst.family(), Family::Bass | Family::Percussion)
        && p.osc_a.wavetable == wt::SINE
        && p.osc_a.octave <= -1
}

/// ⛔⛔ **A BASS'S VARIATIONS, SPREAD ON PURPOSE** (TASK-235). Mike,
/// 2026-09-30: *"a better differentiation between my trap bass's and other
/// bass's for sub bass's etc., that have different lengths and different
/// sounds … instead of some of them sounding similar for 1-20"*.
///
/// The variations jittered around one point (`decay × 0.6..1.8`, a cutoff
/// × 0.7..1.6), so neighbouring numbers could land side by side. Now each
/// takes a cell of a grid: **six lengths** (short and plucky to long and held)
/// by **four sounds** (dark and clean, warm, bright and resonant, driven with a
/// pitch punch). Variation `v` is length `v % 6`, sound `v / 6`, so 01–05 are
/// the dark lengths, 06–11 the warm ones, and so on, and no two share a cell.
///
/// ⚠ Built from the archetype's own values ([`BassBase`]), so a Reese stays a
/// Reese and a sub a sub; only the job changes.
fn spread_bass(p: &mut Patch, base: &BassBase, rng: &mut Rng, variation: usize) {
    let (length, sound) = grid_cell(variation);
    // Length: decay and release on a geometric ladder, 0.4× to 2.6×, with the
    // short end plucky (less sustain) and the long end held.
    #[allow(clippy::cast_precision_loss)]
    let at = length as f32 / 5.0;
    let factor = 0.4 * (2.6f32 / 0.4).powf(at) * rng.range(0.97, 1.03);
    p.amp_env.decay = (base.decay * factor).max(0.02);
    p.amp_env.release = (base.release * factor).max(0.02);
    p.amp_env.sustain = (base.sustain * (0.45 + 0.55 * at)).clamp(0.0, 1.0);
    // Sound: four jobs, each well apart from the others.
    let (cutoff, res, drive) = match sound {
        0 => (0.55, -0.05, 0.0),
        1 => (1.0, 0.0, 0.15),
        2 => (1.9, 0.18, 0.05),
        _ => (1.3, 0.05, 0.45),
    };
    p.filter.cutoff = (base.cutoff * cutoff).clamp(60.0, 19_000.0);
    p.filter.res = (base.res + res).clamp(0.0, 0.85);
    p.fx.drive = (base.drive + drive).clamp(0.0, 0.8);
    if sound == 3 {
        // The punch: the pitch starts above the note and falls into it fast,
        // the way a driven 808 does.
        mod_env(p, 0.001, 0.07, 0.0, 0.05);
        p.mod_matrix
            .push(ModRoute::new(ModSource::ModEnv, ModDest::OscAPitch, 0.35));
    }
}

/// The modelled basses' own two axes (TASK-235): the 808's tail and how hard it
/// is driven, a bass string's release and where it is plucked.
fn spread_modelled_bass(p: &mut Patch, before: &synth::patch::ModelParams, variation: usize) {
    let (length, sound) = grid_cell(variation);
    #[allow(clippy::cast_precision_loss)]
    let (at, colour) = (length as f32 / 5.0, sound as f32 / 3.0);
    match p.engine {
        // ⛔ **The 808 Sub answers to four dials**: its decay, its slide into
        // the note, its drive and its click (`synth::drummachine`, `Sub808`).
        // Its tone and snappy reach only the click's filter, and those were
        // the two this grid turned: what told its variations apart was the
        // tour's tuning (below), so in tune eight in ten were one sound
        // (TASK-252, `tests/variety.rs`).
        EngineKind::DrumMachine => {
            let (base, m) = (&before.drum_machine, &mut p.model.drum_machine);
            // Six lengths: three tails, each without the slide and with all of
            // it. ⚠ A note-off gates the 808 Sub in 0.14 s, so a tail is heard
            // only where it is shorter than the note: a pluck (0.4 s), a short
            // ring (0.9 s) and the genre's own long one. ⚠ None or all of the
            // slide, never the genre's own (0.4 to 0.65): the long, clean cell
            // with the genre's slide was the signature sound over again.
            m.decay = [0.0, 0.3, base.decay.max(0.6)][length / 2];
            m.glide = if length % 2 == 0 { 0.0 } else { 1.0 };
            // Four sounds: clean and soft, warm, driven with a hard click,
            // and driven flat out.
            let (drive, attack) = [(0.0, 0.2), (0.45, 0.5), (0.7, 0.9), (0.95, 0.5)][sound];
            m.drive = drive;
            m.attack = attack;
            // ⛔ A bass is tuned to the note it is given (TASK-252): the tour
            // (`randomize_modelled`) moves a drum's tuning by up to a semitone
            // and a half, and the 808 Sub is played as a bass line, so its 08
            // sounded 105 cents under every note and its 14, 139.
            m.tune = base.tune;
        }
        EngineKind::String => {
            let (base, m) = (&before.string, &mut p.model.string);
            m.release = (base.release * (0.35 + 1.6 * at)).max(0.03);
            m.damping = (base.damping + 0.25 - 0.5 * at).clamp(0.0, 1.0);
            m.pluck_position = (base.pluck_position * (0.55 + 0.9 * colour)).clamp(0.02, 0.5);
            m.brightness = (base.brightness - 0.3 + 0.6 * colour).clamp(0.0, 1.0);
        }
        _ => {}
    }
}

/// `(length 0..6, sound 0..4)` for a variation. Variation 0 is the signature
/// and never reaches here.
fn grid_cell(variation: usize) -> (usize, usize) {
    (variation % 6, (variation / 6) % 4)
}

/// A bass archetype's envelope and filter before any variation touches them.
struct BassBase {
    decay: f32,
    release: f32,
    sustain: f32,
    cutoff: f32,
    res: f32,
    drive: f32,
}

impl BassBase {
    fn of(p: &Patch) -> Self {
        Self {
            decay: p.amp_env.decay,
            release: p.amp_env.release,
            sustain: p.amp_env.sustain,
            cutoff: p.filter.cutoff,
            res: p.filter.res,
            drive: p.fx.drive,
        }
    }
}

// ---------------------------------------------------------------------------
// Instrument archetypes
// ---------------------------------------------------------------------------

fn archetype(inst: Instrument, rng: &mut Rng, voice: PianoVoice) -> Patch {
    use Instrument::*;
    let mut p = Patch::default();
    p.osc_a.enabled = true;
    p.osc_b.enabled = false;
    p.filter.enabled = true;

    // Acoustic instruments route to a physically-modelled engine, which
    // synthesizes the tone itself. The wavetable archetype below is skipped for
    // those — a table lookup cannot be a violin or a church bell.
    // ⛔ **The Factory Expansion is data, and it is checked FIRST.**
    // Its 350 rows carry a complete character - oscillators, filter,
    // envelopes, drift and velocity response - so there is no Factory
    // archetype underneath one to fall through to. `apply_genre` still
    // runs on top, which is what keeps them distinct across 69 genres.
    if let Some(spec) = super::expansion::spec(inst) {
        super::expansion::apply(&mut p, spec);
        return p;
    }

    if let Some(choice) = super::engine_map::engine_for(inst) {
        choice.apply(&mut p);
        modelled_defaults(&mut p, inst, voice);
        return p;
    }

    // ⚠ **Only the instruments nothing above answers have an arm here.** The
    // RC mark (2026-11-12) removed fourteen arms whose every instrument a model
    // or an expansion row returns first: they looked tunable and could not
    // sound, the trap `modelled_defaults`' dead `2.2` records.
    match inst {
        // ---------------- Bass ----------------
        SubBass => {
            p.osc_a.wavetable = wt::SINE;
            p.osc_a.octave = -1;
            p.osc_a.unison = 1;
            p.sub.enabled = true;
            p.sub.shape = SubShape::Sine;
            p.sub.octave = -1;
            p.sub.level = 0.6;
            p.filter.cutoff = 400.0;
            env(&mut p, 0.006, 0.3, 0.9, 0.15);
        }
        ReeseBass => {
            p.osc_a.wavetable = wt::REESE;
            p.osc_a.octave = -1;
            p.osc_a.unison = 4;
            p.osc_a.unison_detune = 28.0;
            p.osc_b.enabled = true;
            p.osc_b.wavetable = wt::SAW;
            p.osc_b.octave = -1;
            p.osc_b.fine = 12.0;
            p.osc_b.level = 0.5;
            p.filter.cutoff = 1400.0;
            p.filter.res = 0.2;
            env(&mut p, 0.01, 0.5, 0.85, 0.25);
            p.mod_matrix
                .push(ModRoute::new(ModSource::Lfo1, ModDest::OscAFrame, 0.3));
            p.lfo1.rate_hz = 0.5;
        }
        GrowlBass | WobbleBass => {
            p.osc_a.wavetable = wt::REESE;
            p.osc_a.octave = -1;
            p.osc_a.unison = 3;
            p.osc_a.warp = WarpMode::Bend;
            p.osc_a.warp_amt = 0.4;
            p.filter.cutoff = 900.0;
            p.filter.res = 0.45;
            env(&mut p, 0.005, 0.4, 0.9, 0.2);
            p.lfo1.rate_hz = if inst == WobbleBass { 3.0 } else { 6.0 };
            p.lfo1.shape = LfoShape::Sine;
            p.mod_matrix
                .push(ModRoute::new(ModSource::Lfo1, ModDest::FilterCutoff, 0.35));
            p.mod_matrix
                .push(ModRoute::new(ModSource::Lfo1, ModDest::WarpA, 0.4));
        }
        AcidBass => {
            p.osc_a.wavetable = wt::SAW;
            p.osc_a.wt_pos = 1.0;
            p.osc_a.octave = -1;
            p.osc_a.unison = 1;
            p.filter.cutoff = 500.0;
            p.filter.res = 0.75;
            p.filter.env_amount = 2.5;
            p.filter.drive = 0.35;
            env(&mut p, 0.003, 0.2, 0.4, 0.12);
            mod_env(&mut p, 0.001, 0.25, 0.0, 0.1);
        }
        FmBass => {
            p.osc_a.wavetable = wt::SINE;
            p.osc_a.octave = -1;
            p.osc_b.enabled = true;
            p.osc_b.wavetable = wt::SINE;
            p.osc_b.semitones = 12;
            p.osc_b.level = 0.35;
            p.filter.cutoff = 2500.0;
            env(&mut p, 0.002, 0.25, 0.6, 0.15);
            p.mod_matrix
                .push(ModRoute::new(ModSource::ModEnv, ModDest::OscBLevel, -0.3));
            mod_env(&mut p, 0.001, 0.15, 0.0, 0.1);
        }
        HardBass | DonkBass => {
            p.osc_a.wavetable = wt::SQUARE;
            p.osc_a.octave = -1;
            p.osc_a.unison = 3;
            p.filter.cutoff = 2200.0;
            p.filter.drive = 0.5;
            p.filter.res = 0.3;
            env(&mut p, 0.002, 0.18, 0.5, 0.1);
        }

        // ---------------- Leads ----------------
        SawLead => {
            p.osc_a.wavetable = wt::SAW;
            p.osc_a.wt_pos = 1.0;
            p.osc_a.unison = 3;
            p.filter.cutoff = 6000.0;
            env(&mut p, 0.005, 0.3, 0.8, 0.25);
        }
        SuperSawLead => {
            p.osc_a.wavetable = wt::SAW;
            p.osc_a.wt_pos = 1.0;
            p.osc_a.unison = 7;
            p.osc_a.unison_detune = 30.0;
            p.osc_a.unison_spread = 0.9;
            p.osc_b.enabled = true;
            p.osc_b.wavetable = wt::SAW;
            p.osc_b.octave = -1;
            p.osc_b.level = 0.4;
            p.filter.cutoff = 9000.0;
            env(&mut p, 0.01, 0.4, 0.85, 0.4);
        }
        SquareLead => {
            p.osc_a.wavetable = wt::SQUARE;
            p.osc_a.wt_pos = 1.0;
            p.osc_a.unison = 2;
            p.filter.cutoff = 5000.0;
            env(&mut p, 0.005, 0.3, 0.8, 0.2);
        }
        HardLead => {
            p.osc_a.wavetable = wt::DIGITAL;
            p.osc_a.unison = 5;
            p.osc_a.warp = WarpMode::Sync;
            p.osc_a.warp_amt = 0.35;
            p.filter.cutoff = 8000.0;
            p.filter.drive = 0.4;
            env(&mut p, 0.003, 0.25, 0.85, 0.2);
        }
        PluckLead => {
            p.osc_a.wavetable = wt::SAW;
            p.osc_a.unison = 3;
            p.filter.cutoff = 4000.0;
            p.filter.env_amount = 2.0;
            env(&mut p, 0.002, 0.25, 0.0, 0.3);
            mod_env(&mut p, 0.001, 0.2, 0.0, 0.2);
        }
        ChipLead => {
            p.osc_a.wavetable = wt::PWM;
            p.osc_a.unison = 1;
            p.filter.enabled = false;
            env(&mut p, 0.001, 0.1, 0.9, 0.05);
            p.lfo1.rate_hz = 7.0;
            p.mod_matrix
                .push(ModRoute::new(ModSource::Lfo1, ModDest::OscAFrame, 0.35));
        }

        // ---------------- Pads ----------------
        WarmPad => {
            p.osc_a.wavetable = wt::HARMONIC;
            p.osc_a.unison = 5;
            p.osc_a.unison_detune = 18.0;
            p.osc_b.enabled = true;
            p.osc_b.wavetable = wt::HARMONIC;
            p.osc_b.octave = -1;
            p.osc_b.level = 0.5;
            p.filter.cutoff = 3200.0;
            env(&mut p, 0.8, 1.5, 0.85, 1.6);
            slow_motion(&mut p, rng);
        }
        GlassPad => {
            p.osc_a.wavetable = wt::DIGITAL;
            p.osc_a.unison = 4;
            p.osc_b.enabled = true;
            p.osc_b.wavetable = wt::SINE;
            p.osc_b.semitones = 12;
            p.osc_b.level = 0.35;
            p.filter.cutoff = 7000.0;
            env(&mut p, 0.5, 1.4, 0.8, 1.5);
            slow_motion(&mut p, rng);
        }
        EvolvingPad | DronePad | Drone | Atmosphere | Texture => {
            p.osc_a.wavetable = wt::HARMONIC;
            p.osc_a.unison = 6;
            p.osc_a.unison_detune = 22.0;
            p.osc_b.enabled = true;
            p.osc_b.wavetable = wt::VOX;
            p.osc_b.fine = 7.0;
            p.osc_b.level = 0.5;
            p.filter.cutoff = 2600.0;
            env(&mut p, 1.2, 2.0, 0.9, 2.5);
            p.lfo1.rate_hz = 0.12;
            p.lfo2.rate_hz = 0.07;
            p.mod_matrix
                .push(ModRoute::new(ModSource::Lfo1, ModDest::OscAFrame, 0.5));
            p.mod_matrix
                .push(ModRoute::new(ModSource::Lfo2, ModDest::FilterCutoff, 0.3));
            p.mod_matrix
                .push(ModRoute::new(ModSource::Lfo2, ModDest::OscBFrame, 0.4));
        }

        // ---------------- Plucked ----------------
        Pluck => {
            p.osc_a.wavetable = wt::TRIANGLE;
            p.osc_a.wt_pos = 0.5;
            p.filter.cutoff = 5000.0;
            p.filter.env_amount = 1.8;
            p.filter.key_track = 0.3;
            env(&mut p, 0.002, 0.7, 0.0, 0.5);
            mod_env(&mut p, 0.001, 0.3, 0.0, 0.2);
        }

        // ---------------- Orchestral & winds ----------------
        SynthBrass => {
            p.osc_a.wavetable = wt::SAW;
            p.osc_a.wt_pos = 0.8;
            p.osc_a.unison = 4;
            p.filter.cutoff = 3000.0;
            p.filter.env_amount = 1.6;
            env(&mut p, 0.06, 0.3, 0.85, 0.25);
            mod_env(&mut p, 0.05, 0.4, 0.3, 0.2);
        }

        // ---------------- Voice ----------------
        VoxChop => {
            p.osc_a.wavetable = wt::VOX;
            p.osc_a.unison = 2;
            p.filter.cutoff = 3800.0;
            env(&mut p, 0.01, 0.3, 0.7, 0.2);
            p.lfo1.rate_hz = 2.0;
            p.mod_matrix
                .push(ModRoute::new(ModSource::Lfo1, ModDest::OscAFrame, 0.5));
        }

        // ---------------- Percussion ----------------
        Kick => {
            p.osc_a.wavetable = wt::SINE;
            p.osc_a.octave = -2;
            p.osc_a.unison = 1;
            p.filter.cutoff = 370.0;
            p.filter.drive = 0.3;
            // ⛔⛔ **THE BEATER, WHICH THIS KICK DID NOT HAVE AT ALL.** Measured
            // against the reference it read `knock` **0.001** against **0.135**
            // — 0.001 is a pure sine, i.e. no beater, no click, nothing
            // broadband in the first 23 ms. A real kick is felt beater on
            // stretched head before it is pitch.
            //
            // ▶ Noise through the SAME 900 Hz filter, opened by the mod
            // envelope: at the strike the cutoff is about twenty times up and
            // the noise reads as a click, and as the envelope falls the filter
            // closes back down and the tail is the sine it always was. That is
            // one gesture doing what a beater does, rather than a second noise
            // layer bolted alongside the body.
            p.noise.enabled = true;
            p.noise.level = 0.38;
            env(&mut p, 0.001, 0.78, 0.0, 0.1);
            mod_env(&mut p, 0.0005, 0.05, 0.0, 0.05);
            // Pitch drop: the defining feature of a synthesized kick.
            p.mod_matrix
                .push(ModRoute::new(ModSource::ModEnv, ModDest::OscAPitch, 2.0));
            p.mod_matrix.push(ModRoute::new(
                ModSource::ModEnv,
                ModDest::FilterCutoff,
                0.45,
            ));
        }
        Snare | Rimshot => {
            p.osc_a.wavetable = wt::TRIANGLE;
            p.osc_a.octave = -1;
            p.osc_a.level = 0.5;
            p.noise.enabled = true;
            // ⚠ **Measured too noisy and too bright**: `knock` 0.798 against a
            // reference 0.402 and a centroid of 6,217 against 3,768. A snare is
            // wires over a TUNED shell, and this one was almost all wires — so
            // the body comes up, the noise comes down, and the band centre moves
            // to where a 14-inch shell actually sits.
            p.osc_a.level = 1.0;
            p.noise.level = 0.06;
            p.filter.cutoff = 2050.0;
            p.filter.mode = FilterMode::BandPass;
            p.filter.res = 0.70;
            env(&mut p, 0.001, 0.16, 0.0, 0.08);
            mod_env(&mut p, 0.0005, 0.04, 0.0, 0.04);
            p.mod_matrix
                .push(ModRoute::new(ModSource::ModEnv, ModDest::OscAPitch, 0.8));
        }
        Clap => {
            p.osc_a.enabled = false;
            p.noise.enabled = true;
            p.noise.level = 0.9;
            p.filter.mode = FilterMode::BandPass;
            p.filter.cutoff = 1800.0;
            p.filter.res = 0.4;
            env(&mut p, 0.002, 0.18, 0.0, 0.1);
        }
        HiHat | Shaker => {
            p.osc_a.enabled = false;
            p.noise.enabled = true;
            p.noise.level = 0.8;
            p.filter.mode = FilterMode::HighPass;
            // ⚠ **20 ms against a reference 60.** A closed hat is short, but
            // ours stopped so fast it read as a tick rather than a cymbal, and
            // the resonance at 8 kHz was tilting the noise into a whistle
            // instead of leaving it flat — `knock` 0.467 against 0.674.
            p.filter.cutoff = 4400.0;
            p.filter.res = 0.05;
            env(&mut p, 0.0005, 0.16, 0.0, 0.05);
        }
        Cymbal => {
            // ⛔ **Split out of `OpenHat` because a high-pass cannot do this.**
            // The centroid had to come down from 8,229 to about 5,300, and a
            // high-pass leaves everything above its corner in place — moving the
            // corner from 7 kHz to 4.2 kHz only moved the centroid to 7,821. A
            // cymbal is a BAND with a top to it, not an open shelf.
            //
            // ⚠ `OpenHat` keeps the arm it had: the reference table measures a
            // cymbal, not an open hat, and retuning one on the other's numbers
            // would be a guess wearing a measurement's clothes.
            p.osc_a.enabled = false;
            p.noise.enabled = true;
            p.noise.level = 0.8;
            p.filter.mode = FilterMode::BandPass;
            p.filter.cutoff = 2850.0;
            p.filter.res = 0.16;
            env(&mut p, 0.001, 3.0, 0.0, 0.8);
        }
        OpenHat => {
            p.osc_a.enabled = false;
            p.noise.enabled = true;
            p.noise.level = 0.8;
            p.filter.mode = FilterMode::HighPass;
            // ⚠ **A cymbal is not a hi-hat an octave up.** Measured, ours sat at
            // a centroid of 8,229 against a reference 5,066 and stopped at 620 ms
            // against 1,080 — bright and short where a ride is dark and long.
            // The high-pass corner comes down and the tail roughly doubles.
            p.filter.cutoff = 7000.0;
            env(&mut p, 0.001, 0.6, 0.0, 0.8);
        }
        Tom => {
            p.osc_a.wavetable = wt::SINE;
            p.osc_a.octave = -1;
            p.noise.enabled = true;
            // ⚠ **968 against 1,414, and 120 ms against 310.** A tom rings —
            // that is what separates it from a kick with the pitch put back —
            // and ours was doing neither the ring nor the stick.
            p.noise.level = 0.20;
            p.filter.cutoff = 2450.0;
            env(&mut p, 0.001, 0.9, 0.0, 0.3);
            mod_env(&mut p, 0.0005, 0.08, 0.0, 0.05);
            p.mod_matrix
                .push(ModRoute::new(ModSource::ModEnv, ModDest::OscAPitch, 1.0));
        }
        Cowbell | Percussion => {
            p.osc_a.wavetable = wt::SQUARE;
            p.osc_b.enabled = true;
            p.osc_b.wavetable = wt::SQUARE;
            p.osc_b.semitones = 7;
            p.osc_b.level = 0.5;
            p.filter.mode = FilterMode::BandPass;
            p.filter.cutoff = 2600.0;
            env(&mut p, 0.001, 0.22, 0.0, 0.12);
        }

        // ---------------- Rhythmic ----------------
        Arp | Stab | Chord => {
            p.osc_a.wavetable = wt::SAW;
            p.osc_a.unison = 3;
            p.osc_b.enabled = inst != Arp;
            p.osc_b.wavetable = wt::SQUARE;
            p.osc_b.level = 0.4;
            p.filter.cutoff = 4500.0;
            p.filter.env_amount = 1.5;
            let d = if inst == Arp { 0.2 } else { 0.35 };
            env(&mut p, 0.002, d, 0.0, 0.25);
            mod_env(&mut p, 0.001, 0.2, 0.0, 0.15);
        }

        // ---------------- FX ----------------
        Riser | Sweep => {
            p.osc_a.wavetable = wt::REESE;
            p.osc_a.unison = 6;
            p.osc_a.unison_detune = 35.0;
            p.noise.enabled = true;
            p.noise.level = 0.3;
            p.filter.cutoff = 500.0;
            p.filter.res = 0.35;
            env(&mut p, 2.5, 0.5, 1.0, 0.4);
            // Long upward filter + pitch sweep driven by the mod envelope.
            mod_env(&mut p, 2.8, 0.3, 1.0, 0.3);
            p.mod_matrix
                .push(ModRoute::new(ModSource::ModEnv, ModDest::FilterCutoff, 0.6));
            p.mod_matrix
                .push(ModRoute::new(ModSource::ModEnv, ModDest::OscAPitch, 1.0));
        }
        Downlifter => {
            p.osc_a.wavetable = wt::REESE;
            p.osc_a.unison = 5;
            p.noise.enabled = true;
            p.noise.level = 0.25;
            p.filter.cutoff = 6000.0;
            env(&mut p, 0.01, 2.5, 0.6, 0.5);
            mod_env(&mut p, 0.01, 2.5, 0.0, 0.4);
            p.mod_matrix
                .push(ModRoute::new(ModSource::ModEnv, ModDest::OscAPitch, -1.5));
            p.mod_matrix
                .push(ModRoute::new(ModSource::ModEnv, ModDest::FilterCutoff, 0.4));
        }
        Impact => {
            // The weight of an impact comes from a low sine with a fast downward
            // pitch sweep, not from noise. The previous version ran broadband
            // white noise at half level for the whole tail, which reads as static
            // sitting behind the hit rather than as an impact.
            p.osc_a.wavetable = wt::SINE;
            p.osc_a.octave = -2;
            p.osc_a.level = 0.95;

            // Keep a noise layer, but only as a brief transient crack: low level,
            // pink rather than white, and pulled down fast by the mod envelope so
            // it defines the moment of impact instead of hissing underneath it.
            p.noise.enabled = true;
            p.noise.level = 0.14;
            p.noise.color = NoiseColor::Pink;
            p.mod_matrix
                .push(ModRoute::new(ModSource::ModEnv, ModDest::NoiseLevel, -0.14));

            p.filter.cutoff = 900.0;
            p.filter.drive = 0.45;
            env(&mut p, 0.001, 1.3, 0.0, 1.1);
            mod_env(&mut p, 0.0005, 0.09, 0.0, 0.08);
            // The defining downward sub sweep.
            p.mod_matrix
                .push(ModRoute::new(ModSource::ModEnv, ModDest::OscAPitch, 1.6));
        }
        Noise => {
            p.osc_a.enabled = false;
            p.noise.enabled = true;
            p.noise.level = 0.8;
            p.noise.color = NoiseColor::Pink;
            p.filter.cutoff = 5000.0;
            env(&mut p, 0.05, 0.5, 0.7, 0.5);
        }

        // Instruments handled by a modelled engine returned earlier, so anything
        // reaching here is a new entry without a wavetable archetype yet. Give it
        // a usable, neutral sound derived from its family rather than silence.
        _ => {
            fallback_archetype(&mut p, inst);
        }
    }

    p
}

/// A neutral, musically usable archetype derived from the instrument's family.
/// Used for taxonomy entries that have no bespoke wavetable recipe — they still
/// need to make a sensible sound rather than nothing.
fn fallback_archetype(p: &mut Patch, inst: Instrument) {
    match inst.family() {
        Family::Bass => {
            p.osc_a.wavetable = wt::SAW;
            p.osc_a.octave = -1;
            p.osc_a.unison = 2;
            p.filter.cutoff = 1400.0;
            env(p, 0.005, 0.35, 0.8, 0.2);
        }
        Family::Lead => {
            p.osc_a.wavetable = wt::SAW;
            p.osc_a.unison = 3;
            p.filter.cutoff = 6000.0;
            env(p, 0.005, 0.3, 0.8, 0.25);
        }
        Family::Pad => {
            p.osc_a.wavetable = wt::HARMONIC;
            p.osc_a.unison = 5;
            p.osc_a.unison_detune = 18.0;
            p.filter.cutoff = 3200.0;
            env(p, 0.7, 1.4, 0.85, 1.5);
        }
        Family::Keys => {
            p.osc_a.wavetable = wt::HARMONIC;
            p.filter.cutoff = 5000.0;
            env(p, 0.003, 1.2, 0.3, 0.5);
        }
        Family::Plucked => {
            p.osc_a.wavetable = wt::TRIANGLE;
            p.filter.cutoff = 5000.0;
            p.filter.env_amount = 1.8;
            env(p, 0.002, 0.7, 0.0, 0.5);
            mod_env(p, 0.001, 0.3, 0.0, 0.2);
        }
        Family::Mallet => {
            p.osc_a.wavetable = wt::SINE;
            p.osc_b.enabled = true;
            p.osc_b.wavetable = wt::SINE;
            p.osc_b.semitones = 12;
            p.osc_b.level = 0.25;
            p.filter.cutoff = 7000.0;
            env(p, 0.001, 1.2, 0.0, 0.9);
        }
        Family::Orchestral => {
            p.osc_a.wavetable = wt::SAW;
            p.osc_a.unison = 4;
            p.osc_a.unison_detune = 12.0;
            p.filter.cutoff = 3600.0;
            env(p, 0.09, 0.4, 0.9, 0.4);
        }
        Family::Vocal => {
            p.osc_a.wavetable = wt::VOX;
            p.osc_a.unison = 4;
            p.filter.cutoff = 3400.0;
            env(p, 0.2, 0.6, 0.9, 0.7);
        }
        Family::Percussion => {
            p.osc_a.enabled = false;
            p.noise.enabled = true;
            p.noise.level = 0.75;
            p.filter.mode = FilterMode::BandPass;
            p.filter.cutoff = 2500.0;
            env(p, 0.001, 0.18, 0.0, 0.1);
        }
        Family::Rhythmic => {
            p.osc_a.wavetable = wt::SAW;
            p.osc_a.unison = 3;
            p.filter.cutoff = 4500.0;
            p.filter.env_amount = 1.5;
            env(p, 0.002, 0.3, 0.0, 0.25);
            mod_env(p, 0.001, 0.2, 0.0, 0.15);
        }
        Family::Fx => {
            p.osc_a.wavetable = wt::REESE;
            p.osc_a.unison = 5;
            p.noise.enabled = true;
            p.noise.level = 0.25;
            p.filter.cutoff = 4000.0;
            env(p, 0.5, 1.0, 0.7, 1.0);
        }
    }
}

/// Sensible patch-level defaults for a modelled engine.
///
/// The model synthesizes its own tone and decay, so the surrounding patch acts
/// as a light frame around it: the amp envelope must not clamp the model's
/// natural decay shut, and the filter starts open so the instrument's own body
/// resonances are what colour it.
fn modelled_defaults(p: &mut Patch, inst: Instrument, voice: PianoVoice) {
    // ⛔ The measured acoustic voice (2026-10-06), or the classic one a copy
    // made before it was played with — kept exactly (`PianoVoice`).
    let acoustic = voice == PianoVoice::Acoustic;
    // Pass-through amp envelope: let the model's own decay dominate.
    p.amp_env.attack = 0.001;
    p.amp_env.decay = 0.05;
    p.amp_env.sustain = 1.0;
    p.amp_env.release = match inst.family() {
        Family::Mallet | Family::Fx => 0.8,
        Family::Percussion => 0.15,
        _ => 0.35,
    };

    // Open filter — the modelled body resonances do the tone shaping.
    p.filter.enabled = true;
    p.filter.mode = FilterMode::LowPass;
    p.filter.cutoff = 18000.0;
    p.filter.res = 0.0;
    p.filter.drive = 0.0;
    p.filter.env_amount = 0.0;
    p.filter.key_track = 0.0;

    // The wavetable section is unused on this path.
    p.osc_a.enabled = false;
    p.osc_b.enabled = false;
    p.sub.enabled = false;
    p.noise.enabled = false;

    p.master_gain = 0.8;
    p.voices = match inst.family() {
        Family::Percussion => 6,
        Family::Bass => 4,
        Family::Pad | Family::Orchestral | Family::Vocal => 12,
        _ => 10,
    };

    // ⛔⛔ **A STRUCK PIANO NEEDS A KNEE AND A KNOCK** — Mike, 2026-09-01: *"they
    // start off with a guitar type of sound instead of the sound you get when you
    // press a key."* Measured in 5 ms slices, a grand's first 120 ms was **flat**,
    // and a flat onset with harmonic content is what a plucked string sounds like.
    //
    // ▶ Two figures fix it, and both are the *player's* side rather than the
    // instrument's physics, which is why they are set here and not in `piano.rs`'
    // spec. `prompt_decay` sharpens the unison knee toward the published measurements'
    // five-to-ten-fold ratio; `hammer_noise` puts the felt-on-wire knock in front
    // of the tone instead of a tenth of the way under it.
    if matches!(p.engine, EngineKind::Piano) {
        // ⛔⛔ **READ OFF RECORDED PIANOS, ONE NUMBER AT A TIME.** Energy above
        // 2 kHz, from the strike to 300 ms later, measured through the same
        // descriptor on real instruments and on ours. The classic voice, when
        // these figures were set:
        //
        // | | fall |
        // |---|---|
        // | **our grand** | **+10.8 dB** |
        // | **our upright** | **+16.9 dB** |
        // | **our Wurlitzer** | **+12.5 dB** |
        // | *our own guitar* | *+14.9 dB* |
        //
        // ⛔ **The references, measured again on VCSL (CC0, 2026-12-05;** the
        // legal register's *tuning constants* flag; they were first another
        // DAW's bundled recordings, which the owner's rules forbid in any
        // statistic): its two grands fall **+7.0 dB** soft and +7.1 hard, its
        // two uprights +3.3 and +3.6 (`synth`'s `tests/reference_piano.rs`).
        // A plucked string falls about 13 dB there.
        //
        // ▶ Every hammered piano we shipped was shedding its top end at the rate
        // of a **plucked** string, our upright by more than our own guitar did.
        // That is the whole of *"they start off with a guitar type of sound
        // instead of the sound you get when you press a key"* — a long, heavy,
        // soundboard-coupled string holds its upper partials, and a plucked one
        // dumps them inside a third of a second.
        //
        // ⛔ **Per kind, because two of these are not hammered.** A clavinet and
        // a harpsichord *pluck*, so a fast fall is what they are; leaving them at
        // 1.0 is the point rather than an omission.
        //
        // ⛔⛔ **CLOSE TO THE REFERENCE, DELIBERATELY NOT ON IT.** Mike,
        // 2026-09-01: *"similar but not exactly the same"*, and *"i don't want
        // every sound to sound exactly like a commercial library because i
        // don't want to steal their sounds just mimic."*
        //
        // ▶ **What is still live below, and what it stands on now.** The three
        // hammered kinds' figures are overridden by the acoustic voice (the note
        // after this match). The Rhodes, Wurlitzer, celeste and toy piano keep
        // theirs, and no clean recording of them exists in the references, so
        // they are held by the physics instead: a tine's or a reed's overtones
        // are made by the pickup from the fundamental's motion, and a struck
        // bar's die with it, so over the first 300 ms the top end should fall
        // about as far as the whole note does. Ours (`synth`'s
        // `tests/reference_piano.rs`, `zz_vcsl_mallet_figures`): the top end
        // falls 2.5 dB more than the whole note on the Rhodes, 0.3 on the
        // Wurlitzer, 0.2 on the celeste and 0.8 on the toy piano.
        let (damp, decay) = match p.model.piano.kind {
            // Ableton +5.6 dB, ours +5.2.
            //
            // ⛔⛔ **THE `2.2` IS DEAD AND ONLY THIS COMMENT SAYS SO.** Both
            // instruments that map to `PianoKind::GrandPiano` — `GrandPiano` and
            // `AcousticPiano` — overwrite `piano.decay` in their own `match inst`
            // arms below (1.45 and 0.95), so nothing this figure is set to can
            // ever be heard. Tuning it is a sweep that changes nothing, which is
            // a worse hour than the one spent reading this.
            //
            // ⚠ **`UprightPiano`'s `2.2` on the next line was the live one** — its
            // one instrument has no arm below.
            //
            // ⛔ **Since 2026-10-06 all three hammered kinds' figures here are
            // overridden** by the acoustic-voice block after this match, which
            // sets `damp` and `decay` back to its measured 1.0. They are kept
            // because they are what the classic voice was tuned to.
            synth::piano::PianoKind::GrandPiano => (0.55, 2.2),
            // Ableton +0.5 dB, ours +5.0 — see the note on the floor below.
            synth::piano::PianoKind::UprightPiano => (0.30, 2.2),
            synth::piano::PianoKind::HonkyTonk => (0.30, 2.0),
            // A tine or a reed rings far purer than a wound string.
            synth::piano::PianoKind::RhodesEP => (0.15, 2.4),
            synth::piano::PianoKind::WurlitzerEP => (0.10, 2.4),
            synth::piano::PianoKind::Celeste => (0.30, 1.8),
            synth::piano::PianoKind::ToyPiano => (0.18, 1.8),
            // ⚠ Plucked. Left alone deliberately — see above.
            synth::piano::PianoKind::Clavinet | synth::piano::PianoKind::Harpsichord => (1.0, 1.0),
        };
        p.model.piano.damp = damp;
        p.model.piano.decay = decay;
        // ⛔ **1.0, and the sweep is why.** A first attempt at the same complaint
        // set this to 0.35 to sharpen the unison knee toward the published measurements'
        // ratio between the in-phase and out-of-phase decays. Measured, that put
        // the first 25 ms at **1.42x** the level a tenth of a second later, where
        // VCSL's four pianos sit between **0.78 and 1.22** (each one's median
        // over every note; `zz_vcsl_piano_figures`) — the knee was real, and it
        // was in the wrong place by half again.
        p.model.piano.prompt_decay = 1.1;
        p.model.piano.hammer_noise = 1.0;

        // ⛔⛔ **THE HAMMERED PIANOS PLAY THE MEASURED ACOUSTIC VOICE** — Mike,
        // 2026-10-06: *"ensure that my PIANO SOUNDS REALISTIC instead of a
        // buzzing sound … for my 'Grand Piano' and 'Upright Piano'"*. See
        // `synth::piano::PianoParams::acoustic`. Its decay, its upper-partial
        // damping and its double decay are built in from the recorded grand and
        // upright, so the three figures above — which pulled the classic voice
        // toward those same recordings — go back to neutral for it.
        //
        // ⚠ **Only the three hammered kinds.** A Rhodes, a Wurlitzer, a celeste
        // and a toy piano keep the classic voice and every figure above.
        if acoustic
            && matches!(
                p.model.piano.kind,
                synth::piano::PianoKind::GrandPiano
                    | synth::piano::PianoKind::UprightPiano
                    | synth::piano::PianoKind::HonkyTonk
            )
        {
            let m = &mut p.model.piano;
            m.acoustic = true;
            m.damp = 1.0;
            m.decay = 1.0;
            m.prompt_decay = 1.0;
            // ⛔ A note rings out until the next one (2026-10-12) — see
            // `synth::piano::PianoParams::repedal`.
            m.repedal = true;
        }
    }

    // ⛔⛔ **Instruments that share a model kind are separated HERE, by how the
    // instrument is played.** `SlapBass` and `PluckBass` are both
    // `StringKind::Bass` — one electric bass — and Mike heard them as the same
    // sound because they were: they shared an arm in `archetype` before either
    // reached a model at all. A slap is a thumb at the bridge, hard and bright
    // and ringing; a fingered pluck is softer, further up the string and damped.
    match inst {
        // ---- StringKind::Bass: a thumb at the bridge against fingers up the neck
        Instrument::SlapBass => {
            let m = &mut p.model.string;
            m.pluck_position = 0.06;
            m.pick_hardness = 0.95;
            m.brightness = 0.88;
            m.damping = 0.12;
            m.body = 0.45;
        }
        Instrument::PluckBass => {
            let m = &mut p.model.string;
            m.pluck_position = 0.24;
            m.pick_hardness = 0.30;
            m.brightness = 0.40;
            m.damping = 0.55;
            m.body = 0.65;
        }
        // ---- PianoKind::GrandPiano: a nine-foot instrument against a room one.
        //
        // ⛔⛔ **THESE TWO ARMS MADE A PIANO SOUND LIKE A GUITAR, AND THEY WERE
        // MINE** — Mike, 2026-09-01: *"The Grand Piano does not sound like a
        // 'REAL' grand piano, it has more of a guitar type of sound."*
        //
        // Separating the two names on 2026-08-31 I invented numbers without
        // reading what they scale. `inharmonicity` and `detune` are **multipliers
        // whose default is 1.0 — "the real thing"** — and I set them to 0.30 and
        // 0.20, throwing away seventy per cent of the string stretch and eighty
        // per cent of the unison beating. `piano.rs`' header says exactly what is
        // left: *"Without this stretch you get generic struck tone, not piano."*
        // A struck tone with no stretch and no unison shimmer is a plucked string.
        //
        // ▶ **The physics is not the axis to separate two pianos on.** A grand
        // and a room piano differ in soundboard, sustain and hammer felt, which is
        // what these move now. Stretch and unison detune stay at the model's
        // researched value for both, because they are what make either a piano.
        Instrument::GrandPiano => {
            let m = &mut p.model.piano;
            // A big soundboard, a long sustain, felt that has been played in.
            // ⚠ `decay` 1.0, not the classic voice's 1.45: the acoustic voice's
            // 1.0 *is* the recorded concert grand's sustain.
            m.body = 0.95;
            m.decay = if acoustic { 1.0 } else { 1.45 };
            m.hardness = 0.42;
            m.hammer_noise = 0.85;
            m.release = 1.2;
        }
        Instrument::AcousticPiano => {
            let m = &mut p.model.piano;
            // A smaller box: drier, shorter, harder-hammered, more thump.
            // ⚠ `decay` 0.7 keeps the classic pair's ratio to the grand (0.95
            // against 1.45) now that the grand sits at the acoustic voice's 1.0.
            m.body = 0.70;
            m.decay = if acoustic { 0.7 } else { 0.95 };
            m.hardness = 0.58;
            m.hammer_noise = 1.15;
            m.release = 0.9;
        }
        // ---- ModalKind::ChurchBell: a tower bell rings for half a minute and a
        // hand bell does not.
        Instrument::ChurchBell => {
            let m = &mut p.model.modal;
            m.decay = 0.95;
            m.brightness = 0.35;
            m.inharmonicity = 0.75;
            m.damping = 0.10;
        }
        Instrument::Bell => {
            let m = &mut p.model.modal;
            m.decay = 0.45;
            m.brightness = 0.70;
            m.inharmonicity = 0.40;
            m.damping = 0.35;
        }
        // ---- ModalKind::TubularBell: orchestral tubes against a light chime.
        Instrument::TubularBells => {
            let m = &mut p.model.modal;
            m.decay = 0.85;
            m.brightness = 0.50;
            m.inharmonicity = 0.55;
            m.mallet_noise = 0.55;
        }
        Instrument::Chime => {
            let m = &mut p.model.modal;
            m.decay = 0.40;
            m.brightness = 0.82;
            m.inharmonicity = 0.25;
            m.mallet_noise = 0.25;
        }
        // ---- BowedKind::StringSection: the same players, lit three ways.
        Instrument::DarkStrings => {
            let m = &mut p.model.bowed;
            m.brightness = 0.22;
            m.bow_pressure = 0.70;
            m.bow_noise = 0.30;
            m.attack = 0.45;
            m.vibrato_depth = 0.30;
        }
        Instrument::StringPad => {
            let m = &mut p.model.bowed;
            m.brightness = 0.45;
            m.bow_pressure = 0.35;
            m.bow_noise = 0.12;
            // A pad is a section that never quite starts or stops.
            m.attack = 0.85;
            m.release = 0.90;
            m.vibrato_depth = 0.15;
        }
        Instrument::Strings => {
            let m = &mut p.model.bowed;
            m.brightness = 0.60;
            m.bow_pressure = 0.50;
            m.bow_noise = 0.22;
            m.attack = 0.30;
            m.vibrato_depth = 0.45;
        }
        // ---- WindKind::Flute: an orchestral flute against a breathy lead.
        //
        // ⛔⛔ **A FLUTE IS ITS BREATH AND ITS VIBRATO** — Mike, 2026-09-01:
        // *"the Flute's don't sound like they are humanly played like they
        // should"*, and *"the Flute's don't sound like a real flute."*
        //
        // `WindParams::default()` is already flute-shaped and expressive — depth
        // 0.6, a 0.35 s delay before the vibrato arrives, tremor 0.5. Separating
        // the two names on 2026-08-31 I cut the orchestral flute's depth to
        // **0.28** and set no delay and no tremor at all, which is a flute played
        // by a machine: full tone from the first millisecond, dead steady.
        //
        // ▶ **The delay is the human part.** A player sounds the note and *then*
        // brings vibrato in; vibrato from the attack is what a synthesiser does.
        // The two names are separated on breath and brightness instead, which is
        // what actually differs between an orchestral flute and a breathy lead.
        Instrument::FluteLead => {
            let m = &mut p.model.wind;
            m.breath = 0.68;
            m.brightness = 0.70;
            m.vibrato_depth = 0.70;
            m.vibrato_rate = 5.6;
            m.vibrato_delay = 0.22;
            m.tremor = 0.60;
            m.attack = 0.05;
        }
        Instrument::Flute => {
            let m = &mut p.model.wind;
            m.breath = 0.45;
            m.brightness = 0.52;
            m.vibrato_depth = 0.58;
            m.vibrato_rate = 4.9;
            // A player waits nearly half a second before leaning on it.
            m.vibrato_delay = 0.45;
            m.tremor = 0.55;
            // A real flute speaks in about sixty milliseconds, not instantly.
            m.attack = 0.06;
        }
        // ---- WindKind::Trumpet: one horn against a section.
        Instrument::Trumpet => {
            let m = &mut p.model.wind;
            m.breath = 0.45;
            m.brightness = 0.78;
            m.attack = 0.18;
            m.vibrato_depth = 0.25;
        }
        Instrument::Brass => {
            let m = &mut p.model.wind;
            m.breath = 0.60;
            m.brightness = 0.55;
            // A section starts together and never quite exactly together.
            m.attack = 0.42;
            m.vibrato_depth = 0.12;
            m.tremor = 0.35;
        }
        // ---- VocalKind::SoloSoprano: a classical soprano against a pop lead.
        Instrument::SoloSoprano => {
            let m = &mut p.model.vocal;
            m.breath = 0.25;
            m.vibrato_depth = 0.60;
            m.vibrato_rate = 5.8;
            m.vibrato_delay = 0.35;
        }
        Instrument::VocalLead => {
            let m = &mut p.model.vocal;
            m.breath = 0.55;
            m.vibrato_depth = 0.28;
            m.vibrato_rate = 4.6;
            m.vibrato_delay = 0.10;
        }
        _ => {}
    }

    // ⚠ **The per-preset variation lives in `randomize_modelled`**, which the
    // pack path calls. This function is also the *signature* preset's own
    // defaults (variation 0), and jittering here would mean an artist's shipped
    // sound moved every time the seed did — so it takes no `rng` at all.
}

/// Push a modelled engine's own tone toward the genre's character.
///
/// ⛔⛔ **A genre is a way of playing an instrument, and this is where it becomes
/// one.** `apply_genre`'s modelled branch could only reach the filter and the FX
/// chain — both of which sit *after* a physical model and neither of which
/// changes how it is struck, bowed or blown. So an instrument was the same
/// instrument in all 69 genres, which is what Mike heard.
///
/// ⚠ **Deterministic, and that is the difference from `randomize_modelled`.** A
/// genre is a statement about the sound; a variation is a roll. This maps
/// `brightness`, `drive` and `punch` onto whatever each engine calls the same
/// idea, and leaves everything else to the model's own physics.
///
/// ⚠ **Scaled around the kind's defaults, never replacing them.** A jazz piano is
/// still a piano: softer hammers and a darker body, not a different instrument.
fn colour_modelled(p: &mut Patch, prof: &GenreProfile) {
    // ⚠ **Signed pushes, −1..1, so a middling genre moves nothing** and an
    // extreme one moves a lot. Each is built from more than one dimension so that
    // two genres differing *anywhere* in their profile differ in the sound —
    // `Cinematic` and `Downtempo` share no row and were still landing on the same
    // pluck, because a single dimension at ±0.30 is below what a listener or a
    // fingerprint can tell apart.
    let bright = ((prof.brightness * 0.75 + prof.digital * 0.25) - 0.5) * 2.0;
    let hard = ((prof.drive * 0.6 + prof.punch * 0.4) - 0.5) * 2.0;
    let size = ((prof.space * 0.5 + prof.echo * 0.25 + prof.width * 0.25) - 0.5) * 2.0;
    let heavy = (prof.weight - 0.5) * 2.0;
    let moving = (prof.motion - 0.5) * 2.0;
    // ⚠ **`push` is for 0..1 knobs; `scale` is for MULTIPLIERS.** Which one a
    // parameter takes is a property of the parameter, not of which arm somebody
    // happened to measure, and writing that down is what this pair is for.
    let push = |v: f32, by: f32, amount: f32| (v + by * amount).clamp(0.0, 1.0);
    // ⛔⛔ **A MULTIPLIER'S NEUTRAL IS 1.0, SO ITS CEILING CANNOT BE 1.0.**
    // `push` clamps to 0..1, and for a parameter documented as "multiplier on
    // every partial's T60" that ceiling means **no patch in the library can ring
    // longer than the real instrument** — a spacious genre could only ever
    // shorten it. That is not a tuning miss, it is a whole direction of the
    // control amputated, and it was found by the marimba measuring 250 ms
    // against a reference 510 and refusing to move.
    //
    // ⚠ **Four parameters had it, not one.** `modal.decay` was fixed inline
    // when the marimba was measured; `percussion.decay`, `worldperc.decay` and
    // `impact.length` are the same documented multiplier with the same 1.0
    // default and were still going through `push`. Naming the operation is what
    // stops the fifth engine inheriting it.
    let scale =
        |v: f32, by: f32, amount: f32, lo: f32, hi: f32| (v * (1.0 + by * amount)).clamp(lo, hi);

    match p.engine {
        EngineKind::Modal => {
            let m = &mut p.model.modal;
            m.brightness = push(m.brightness, bright, 0.40);
            m.mallet_noise = push(m.mallet_noise, hard, 0.30);
            m.damping = push(m.damping, -bright, 0.25);
            // ⛔⛔ **THE CEILING WAS 1.0 AND 1.0 MEANS "THE REAL INSTRUMENT".**
            // `ModalParams::decay` multiplies every partial's T60, so clamping
            // it to 1.0 meant NO MALLET IN THE LIBRARY COULD RING LONGER THAN
            // THE REAL ONE and a spacious genre could only ever shorten it.
            // That is the same defect this file already records fixing on the
            // piano arm, and it is why the marimba measured **250 ms against a
            // reference 510** and would not move: `for_kind` asked for 4.5 and
            // arrived here as 1.0.
            m.decay = scale(m.decay, size, 0.35, 0.02, 6.0);
            m.tremolo_depth = push(m.tremolo_depth, moving, 0.25);
        }
        EngineKind::String => {
            let m = &mut p.model.string;
            m.brightness = push(m.brightness, bright, 0.40);
            // Harder genres pick nearer the bridge, which is where the bite is.
            m.pluck_position = (m.pluck_position - hard * 0.12).clamp(0.02, 0.5);
            m.pick_hardness = push(m.pick_hardness, hard, 0.40);
            m.damping = push(m.damping, -bright, 0.25);
            m.body = push(m.body, size, 0.25);
        }
        EngineKind::Bowed => {
            // ⚠ `push` moves a 0..1 quantity. **`vibrato_depth` is in cents and
            // `attack` is in seconds**, so both are scaled here rather than
            // pushed — a genre may play with more vibrato and a shorter bow
            // catch, but it cannot move either onto a 0..1 scale it never was on.
            let m = &mut p.model.bowed;
            m.brightness = push(m.brightness, bright, 0.40);
            m.bow_pressure = push(m.bow_pressure, hard, 0.32);
            m.bow_noise = (m.bow_noise * (1.0 + hard * 0.30)).clamp(0.05, 2.0);
            m.vibrato_depth = (m.vibrato_depth * (1.0 + moving * 0.35)).clamp(4.0, 55.0);
            m.attack = (m.attack * (1.0 - hard * 0.35)).clamp(0.012, 0.30);
        }
        EngineKind::Wind => {
            let m = &mut p.model.wind;
            m.brightness = push(m.brightness, bright, 0.40);
            m.breath = push(m.breath, hard, 0.32);
            m.vibrato_depth = push(m.vibrato_depth, moving, 0.28);
            m.tremor = push(m.tremor, moving, 0.22);
        }
        EngineKind::Piano => {
            // ⛔ **Hammer hardness IS the difference between a jazz piano and a
            // metal one**, and it is what the literature on voicing talks about: a
            // hard, lacquered hammer is bright and percussive, a needled one soft
            // and round. Jazz sits at `drive` 0.10 and metal at 0.70.
            //
            // ⛔⛔ **AND THIS ARM CLAMPED THE PHYSICS TOO.** `decay` was held to
            // ≤ 1.0 when its range is 0.1..8 and 1.0 is the *default*, so no piano
            // in the library could ring longer than neutral and most rang less;
            // `detune` and `hammer_noise` were clamped to 0..1 around defaults
            // that are themselves 1.0, so both could only be reduced. That is
            // every piano, in every genre.
            let m = &mut p.model.piano;
            m.hardness = push(m.hardness, bright * 0.55 + hard * 0.45, 0.45);
            m.body = (m.body + (size - bright * 0.4) * 0.30).clamp(0.35, 1.0);
            m.hammer_noise = (m.hammer_noise + hard * 0.32).clamp(0.4, 1.8);
            // A spacious genre lets the strings ring; a tight one damps them.
            m.decay = (m.decay * (1.0 + size * 0.30)).clamp(0.5, 3.0);
            // A genre may narrow the unison; it may not switch it off.
            m.detune = (m.detune + (-bright * 0.3 + heavy * 0.3) * 0.20).clamp(0.70, 1.0);
        }
        EngineKind::Reed => {
            // ⚠ **Drawbars are an organ's, and a harmonica has none** — the same
            // mistake `randomize_modelled` was making, which left a free reed with
            // no genre colour at all.
            let m = &mut p.model.reed;
            let organ = matches!(
                m.kind,
                synth::reed::ReedKind::DrawbarOrgan | synth::reed::ReedKind::RockOrgan
            );
            if organ {
                // Brighter genres pull the upper drawbars up and the lower ones
                // back, which is how a Hammond registration gets brighter.
                // ⚠ Drawbars run 0..8, not 0..1.
                for (at, bar) in m.drawbars.iter_mut().enumerate() {
                    let weight = at as f32 / 8.0 - 0.5;
                    *bar = (*bar + bright * weight * 4.0).clamp(0.0, 8.0);
                }
                m.key_click = push(m.key_click, hard, 0.35);
                m.percussion_level = push(m.percussion_level, hard * 0.5 + bright * 0.5, 0.30);
            } else {
                m.brightness = push(m.brightness, bright, 0.35);
                m.breath = push(m.breath, hard, 0.30);
                m.vibrato = push(m.vibrato, moving, 0.30);
                m.drive = push(m.drive, hard, 0.25);
            }
        }
        EngineKind::Vocal => {
            let m = &mut p.model.vocal;
            m.breath = push(m.breath, hard, 0.32);
            m.vibrato_depth = push(m.vibrato_depth, moving, 0.35);
            m.vibrato_rate = (m.vibrato_rate + moving * 1.5).clamp(0.5, 9.0);
        }
        EngineKind::DrumMachine => {
            // ⛔⛔ **THIS IS THE 808, AND THE TWO NUMBERS THAT DEFINE IT ARE
            // DECAY AND GLIDE.** A trap 808 rings — often a bar or more — and
            // slides into the note; a house or techno kick is tight and does not
            // slide at all. The profiles already carry the distinction as
            // `weight`: Trap is **0.88** and Drill 0.85 against House 0.60 and
            // Jazz 0.60, which is exactly the axis a producer means by "808" as
            // against "kick".
            //
            // ⚠ **Saturation follows the same music.** A trap 808 is driven hard
            // enough to be its own bassline; a deep-house kick is not.
            let m = &mut p.model.drum_machine;
            m.decay = push(m.decay, heavy * 0.7 + size * 0.3, 0.45);
            m.glide = push(m.glide, heavy, 0.40);
            m.drive = push(m.drive, hard * 0.6 + heavy * 0.4, 0.40);
            m.attack = push(m.attack, (prof.punch - 0.5) * 2.0, 0.35);
            m.tone = push(m.tone, bright, 0.40);
            m.snappy = push(m.snappy, hard, 0.25);
        }
        EngineKind::Percussion => {
            let m = &mut p.model.percussion;
            m.hardness = push(m.hardness, hard, 0.40);
            m.noise = push(m.noise, bright, 0.30);
            // ⚠ Ceiling 4.0 is `percussion.rs:757`'s own `clamp(0.05, 4.0)`;
            // anything past it is a number the engine throws away.
            m.decay = scale(m.decay, heavy * 0.5 + size * 0.5, 0.35, 0.05, 4.0);
            m.pitch_drop = push(m.pitch_drop, heavy, 0.25);
        }
        EngineKind::WorldPerc => {
            let m = &mut p.model.worldperc;
            m.brightness = push(m.brightness, bright, 0.40);
            // ⚠ `worldperc.decay` multiplies partial, band AND cloud times; the
            // engine re-clamps the resonator side at `worldperc.rs:1010`.
            m.decay = scale(m.decay, heavy * 0.5 + size * 0.5, 0.35, 0.05, 4.0);
            m.bloom = push(m.bloom, size, 0.35);
            m.articulation = push(m.articulation, hard, 0.25);
        }
        EngineKind::Impact => {
            let m = &mut p.model.impact;
            m.brightness = push(m.brightness, bright, 0.40);
            m.drive = push(m.drive, hard, 0.40);
            m.sub_level = push(m.sub_level, heavy, 0.35);
            // ⚠ `impact.length` has no engine-side clamp, so this matches
            // Percussion's ceiling rather than being left unbounded.
            m.length = scale(m.length, heavy * 0.5 + size * 0.5, 0.35, 0.05, 4.0);
            m.transient_level = push(m.transient_level, (prof.punch - 0.5) * 2.0, 0.30);
        }
        EngineKind::Signature => {
            let m = &mut p.model.signature;
            m.tone = push(m.tone, bright, 0.40);
            m.air = push(m.air, size, 0.40);
            m.motion = push(m.motion, moving, 0.40);
            m.grain = push(m.grain, hard, 0.32);
            m.decay = push(m.decay, size * 0.5 + heavy * 0.5, 0.35);
        }
        EngineKind::Wavetable => {}
    }
}

/// Move a modelled engine's own parameters, which is the only thing that varies
/// one of these presets from the next.
///
/// ⛔⛔ **`modelled_defaults` said "a touch of per-preset humanisation so
/// variations differ" over `let _ = rng;`** — a comment describing behaviour
/// nobody had written. Every variation of every modelled instrument was therefore
/// the same sound: `Sub808` variations 0–5 measured byte-identical at correlation
/// 1.0000. This is that function.
///
/// ⚠ **Jitter around the kind's own defaults, never a re-roll.** `spec(kind)` in
/// each model is what makes a Clavinet a Clavinet; the point of a variation is a
/// different *take* on that instrument, not a different instrument. So every line
/// here nudges and clamps rather than picking afresh.
///
/// `grid`: a bass's grid ([`spread_modelled_bass`]) follows and sets its own.
fn randomize_modelled(
    p: &mut Patch,
    rng: &mut Rng,
    variation: usize,
    voice: PianoVoice,
    grid: bool,
) {
    // ⛔⛔ **A TOUR, NOT TWENTY-FOUR DICE ROLLS.** Widening the jitter three times
    // took a sweep of all 69 genres from 56 failing to 13 — and the last 13 were
    // two draws out of twenty-four landing close by luck, which more jitter can
    // only make less likely, never impossible. Each variation instead takes its
    // own slice of the instrument's most salient range and jitters *inside* it,
    // so twenty-four variations cannot collide on that parameter at all.
    //
    // ⚠ **Salient means the one a player would call the difference**: how long a
    // struck bar rings, how hard a hammer is, where a string is plucked, how much
    // breath is in a pipe. Touring a parameter nobody listens for would satisfy
    // the gate and not the ear.
    #[allow(clippy::cast_precision_loss)]
    let slice = (variation as f32 + 0.5) / super::VARIATIONS_PER_COMBO as f32;

    /// The `slice`-th value of a band around `base`, **mapped into the headroom
    /// that actually exists**.
    ///
    /// ⛔ The first cut multiplied by 0.35..1.65 and clamped, which for a bar
    /// whose kind already rings at 0.9 sent every variation above the eleventh to
    /// exactly 1.0 — thirteen identical decays, and the sweep barely moved.
    /// Clamping a tour collapses it; fitting the tour to the room does not.
    fn toured(base: f32, spread: f32, slice: f32, lo: f32, hi: f32) -> f32 {
        let low = (base - spread).max(lo);
        let high = (base + spread).min(hi);
        if high <= low {
            return base;
        }
        low + slice * (high - low)
    }

    /// `v` moved by up to `span` either way, kept inside `lo..=hi`.
    fn near(rng: &mut Rng, v: f32, span: f32, lo: f32, hi: f32) -> f32 {
        (v + rng.range(-span, span)).clamp(lo, hi)
    }
    /// `v` scaled by a factor in `lo..=hi`.
    fn scaled(rng: &mut Rng, v: f32, lo: f32, hi: f32) -> f32 {
        v * rng.range(lo, hi)
    }

    match p.engine {
        EngineKind::Modal => {
            let m = &mut p.model.modal;
            // ⚠ Same ceiling, second pass: the variation stage re-clamped to
            // 1.0 and would have undone the fix above on its own.
            m.decay = toured(m.decay, 0.45, slice, 0.05, 6.0);
            m.decay = scaled(rng, m.decay, 0.94, 1.06);
            m.brightness = near(rng, m.brightness, 0.38, 0.0, 1.0);
            m.inharmonicity = near(rng, m.inharmonicity, 0.28, 0.0, 1.0);
            // ⛔ Jittered once (Q14), by the 0.30 the variety gate widened it
            // to (2026-08-31); it was jittered twice, by 0.12 here and 0.30
            // after the tremolo. ⚠ The classic voice keeps both, byte for byte.
            let classic = voice == PianoVoice::Classic;
            m.damping = near(rng, m.damping, if classic { 0.12 } else { 0.30 }, 0.0, 1.0);
            m.mallet_noise = near(rng, m.mallet_noise, 0.35, 0.0, 1.0);
            m.tremolo_depth = near(rng, m.tremolo_depth, 0.32, 0.0, 1.0);
            if classic {
                m.damping = near(rng, m.damping, 0.30, 0.0, 1.0);
            }
            // ⚠ A vibraphone's motor speed is the thing a player actually sets.
            m.tremolo_rate = near(rng, m.tremolo_rate, 3.0, 0.3, 12.0);
        }
        EngineKind::String => {
            let m = &mut p.model.string;
            // ⛔ On a bass's grid its pluck position, damping, brightness and
            // release are the grid's (`spread_modelled_bass`), so none is drawn
            // here only to be overwritten (Mike, 2026-11-15: *"yes, unify those
            // too"*, after the 808's in Q14). ⚠ The classic voice has no grid:
            // all drawn.
            if !grid {
                // Where the string is plucked is the single biggest colour change a
                // player makes without changing instrument.
                m.pluck_position = near(
                    rng,
                    toured(m.pluck_position, 0.20, slice, 0.02, 0.5),
                    0.03,
                    0.02,
                    0.5,
                );
                m.damping = near(rng, m.damping, 0.12, 0.0, 1.0);
                m.brightness = near(rng, m.brightness, 0.18, 0.0, 1.0);
            }
            m.pick_hardness = near(rng, m.pick_hardness, 0.18, 0.0, 1.0);
            m.body = near(rng, m.body, 0.12, 0.0, 1.0);
            if !grid {
                m.release = scaled(rng, m.release, 0.7, 1.4);
            }
        }
        EngineKind::Bowed => {
            // ⛔⛔ **THREE OF THESE WERE BOUNDED IN THE WRONG UNITS**, the same
            // way `hammer_noise` and `detune` were on the piano, and with the
            // same consequence: every variation in the library pinned against a
            // limit that has nothing to do with the parameter.
            //
            // | | its unit | was bounded | effect |
            // |---|---|---|---|
            // | `vibrato_depth` | **cents**, 20–40 on a violin | `0..1` | **≤1 cent — no vibrato at all** |
            // | `attack` | **seconds**, 0.06 base | `±0.25` | swells of up to 0.31 s |
            // | `bow_noise` | **0..2**, 1 = natural | `0..1` | never more rosin than neutral |
            //
            // ▶ Measured, our bowed strings modulated **2.2%** across a held note
            // where a recorded violin modulates **22%**, and reached full level
            // so slowly that the first 25 ms sat at **0.02** of the level a
            // tenth of a second later, against a recorded **0.39**. A string
            // section that never vibrates and takes a third of a second to speak
            // is the sound of a synthesiser pad, which is what it was.
            let m = &mut p.model.bowed;
            m.bow_pressure = near(rng, m.bow_pressure, 0.28, 0.05, 1.0);
            m.bow_position = near(
                rng,
                toured(m.bow_position, 0.40, slice, 0.02, 1.0),
                0.05,
                0.02,
                1.0,
            );
            m.bow_noise = near(rng, m.bow_noise, 0.22, 0.05, 2.0);
            m.brightness = near(rng, m.brightness, 0.32, 0.0, 1.0);
            m.vibrato_depth = near(rng, m.vibrato_depth, 9.0, 4.0, 55.0);
            m.vibrato_rate = near(rng, m.vibrato_rate, 1.1, 3.5, 8.0);
            m.vibrato_delay = near(rng, m.vibrato_delay, 0.12, 0.05, 0.6);
            m.attack = near(rng, m.attack, 0.04, 0.012, 0.30);
            m.release = scaled(rng, m.release, 0.6, 1.6);
            m.humanize = near(rng, m.humanize, 0.2, 0.25, 1.0);
        }
        EngineKind::Wind => {
            // ⚠ `breath`, `vibrato_depth` and `tremor` really are 0..1 here, so
            // those bounds are right. **`attack` is in seconds** and a base of
            // 0.045 randomised by ±0.25 is a flute that takes a third of a
            // second to speak.
            //
            // ⛔ **A player never starts a note with vibrato already running**,
            // and `vibrato_delay` was not varied at all — so every wind preset
            // in the library began its vibrato at exactly the same moment.
            let m = &mut p.model.wind;
            m.breath = near(rng, toured(m.breath, 0.40, slice, 0.0, 1.0), 0.05, 0.0, 1.0);
            m.brightness = near(rng, m.brightness, 0.44, 0.0, 1.0);
            m.vibrato_depth = near(rng, m.vibrato_depth, 0.25, 0.15, 1.0);
            m.vibrato_rate = near(rng, m.vibrato_rate, 1.1, 3.8, 7.5);
            m.vibrato_delay = near(rng, m.vibrato_delay, 0.14, 0.06, 0.7);
            m.tremor = near(rng, m.tremor, 0.25, 0.1, 1.0);
            m.attack = near(rng, m.attack, 0.035, 0.008, 0.28);
            m.release = scaled(rng, m.release, 0.6, 1.6);
        }
        EngineKind::Piano => {
            // ⛔⛔ **EVERY BOUND HERE IS THE PARAMETER'S OWN, NOT 0..1** — Mike,
            // 2026-09-01: *"like the Electric Piano, the Upright Piano, all of
            // them."* It was never only the two I hand-set. `detune` and
            // `inharmonicity` are multipliers whose neutral value **is 1.0**, and
            // clamping them to 0..1 meant a variation could only ever have *less*
            // unison shimmer and *less* string stretch than a real piano, never
            // more. Every piano preset in the library drifted toward generic
            // struck tone, which is what he heard across all of them.
            let m = &mut p.model.piano;
            // Hammer hardness and string detune are what separate two pianos of
            // the same make, which is exactly the scope of a variation.
            m.hardness = near(
                rng,
                toured(m.hardness, 0.40, slice, 0.0, 1.0),
                0.05,
                0.0,
                1.0,
            );
            m.decay = scaled(rng, m.decay, 0.75, 1.35);
            m.body = near(rng, m.body, 0.20, 0.35, 1.0);
            // ⚠ Unison detune is the piano's shimmer and its double decay. A
            // variation may vary how much; it may not switch it off.
            m.detune = near(rng, m.detune, 0.15, 0.70, 1.0);
            // ⚠ Hammer thump runs 0..2 and is neutral at 1.0.
            m.hammer_noise = near(rng, m.hammer_noise, 0.35, 0.4, 1.8);
            // ⚠ The string stretch: ±20% of the modelled B, never off.
            m.inharmonicity = near(rng, m.inharmonicity, 0.20, 0.80, 1.30);
            m.release = scaled(rng, m.release, 0.7, 1.4);
        }
        EngineKind::Reed => {
            // ⛔⛔ **A HARMONICA IS NOT AN ORGAN** — Mike, 2026-09-01: *"the
            // Melodica and the Harmonica for all genres all sound pretty much the
            // same."* Every line this arm used to touch — drawbars, key click,
            // the percussion tap — belongs to a **tonewheel organ**. A harmonica
            // and a melodica are free reeds and read none of them, so all
            // twenty-four of their variations were one sound in every genre, and
            // the two instruments differed only by their fixed spec.
            //
            // ⛔ **And the drawbars were clamped to 0..1 when their range is
            // 0..8**, so every organ registration was squashed nearly shut. Both
            // are the same mistake: moving a parameter without reading what it
            // scales.
            let m = &mut p.model.reed;
            let organ = matches!(
                m.kind,
                synth::reed::ReedKind::DrawbarOrgan | synth::reed::ReedKind::RockOrgan
            );
            if organ {
                // Registration is how one Hammond becomes twenty: each variation
                // tilts the harmonic ladder further, then jitters around it.
                for (at, bar) in m.drawbars.iter_mut().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    let rung = at as f32 / 8.0 - 0.5;
                    *bar = near(
                        rng,
                        toured(*bar, 3.5 * (0.5 + rung.abs()), slice, 0.0, 8.0),
                        0.6,
                        0.0,
                        8.0,
                    );
                }
                m.key_click = near(rng, m.key_click, 0.25, 0.0, 1.0);
                m.percussion_level = near(rng, m.percussion_level, 0.30, 0.0, 1.0);
                m.percussion_decay = scaled(rng, m.percussion_decay, 0.55, 1.7);
            } else {
                // What a player of a free reed actually changes: how hard they
                // blow, how bright the reed sits, how much the hand or the
                // bellows moves.
                m.breath = near(rng, toured(m.breath, 0.35, slice, 0.0, 1.0), 0.06, 0.0, 1.0);
                m.brightness = near(rng, m.brightness, 0.30, 0.0, 1.0);
                m.vibrato = near(rng, m.vibrato, 0.30, 0.0, 1.0);
                m.drive = near(rng, m.drive, 0.22, 0.0, 1.0);
                m.musette_detune = near(rng, m.musette_detune, 8.0, 0.0, 30.0);
                m.attack = scaled(rng, m.attack, 0.6, 1.7);
                m.release = scaled(rng, m.release, 0.6, 1.7);
            }
        }
        EngineKind::Vocal => {
            let m = &mut p.model.vocal;
            m.breath = near(rng, m.breath, 0.15, 0.0, 1.0);
            m.vibrato_depth = near(rng, m.vibrato_depth, 0.12, 0.0, 1.0);
            m.vibrato_rate = near(rng, m.vibrato_rate, 1.2, 0.5, 9.0);
            m.vowel_morph = near(
                rng,
                toured(m.vowel_morph, 0.45, slice, 0.0, 1.0),
                0.05,
                0.0,
                1.0,
            );
        }
        EngineKind::DrumMachine => {
            let m = &mut p.model.drum_machine;
            // ⛔ **This is the 808 sub Mike was listening to.** How long it
            // rings, how hard it is driven, how far it slides into the note and
            // how much click sits on the front — the four things a producer
            // actually changes between one 808 and the next.
            //
            // ⛔ On a bass's grid those four and its tune are the grid's
            // (`spread_modelled_bass`), so none is drawn here only to be
            // overwritten (Q14). ⚠ The classic voice has no grid: all drawn.
            if !grid {
                m.decay = near(rng, toured(m.decay, 0.40, slice, 0.0, 1.0), 0.05, 0.0, 1.0);
            }
            m.tone = near(rng, m.tone, 0.18, 0.0, 1.0);
            if !grid {
                m.drive = near(rng, m.drive, 0.18, 0.0, 1.0);
                m.attack = near(rng, m.attack, 0.15, 0.0, 1.0);
            }
            m.snappy = near(rng, m.snappy, 0.15, 0.0, 1.0);
            if !grid {
                m.glide = near(rng, m.glide, 0.15, 0.0, 1.0);
                m.tune = near(rng, m.tune, 1.5, -36.0, 36.0);
            }
            // ⚠ Small, and it can go negative: bitcrush is an offset on the
            // machine-authentic amount, so a wide swing here stops a 909 sounding
            // like a 909.
            m.bitcrush = near(rng, m.bitcrush, 0.10, -1.0, 1.0);
        }
        EngineKind::Percussion => {
            let m = &mut p.model.percussion;
            m.decay = near(rng, m.decay, 0.18, 0.0, 1.0);
            m.hardness = near(
                rng,
                toured(m.hardness, 0.40, slice, 0.0, 1.0),
                0.05,
                0.0,
                1.0,
            );
            m.articulation = near(rng, m.articulation, 0.32, 0.0, 1.0);
            m.pitch_drop = near(rng, m.pitch_drop, 0.28, 0.0, 1.0);
            m.noise = near(rng, m.noise, 0.30, 0.0, 1.0);
            m.tune = near(rng, m.tune, 4.0, -36.0, 36.0);
            m.humanize = near(rng, m.humanize, 0.25, 0.0, 1.0);
        }
        EngineKind::WorldPerc => {
            let m = &mut p.model.worldperc;
            m.decay = near(rng, m.decay, 0.18, 0.0, 1.0);
            m.brightness = near(
                rng,
                toured(m.brightness, 0.40, slice, 0.0, 1.0),
                0.05,
                0.0,
                1.0,
            );
            m.articulation = near(rng, m.articulation, 0.32, 0.0, 1.0);
            m.bloom = near(rng, m.bloom, 0.30, 0.0, 1.0);
            m.noise = near(rng, m.noise, 0.30, 0.0, 1.0);
            m.tune = near(rng, m.tune, 4.0, -36.0, 36.0);
            m.humanize = near(rng, m.humanize, 0.25, 0.0, 1.0);
        }
        EngineKind::Impact => {
            let m = &mut p.model.impact;
            m.sub_level = near(
                rng,
                toured(m.sub_level, 0.40, slice, 0.0, 1.0),
                0.05,
                0.0,
                1.0,
            );
            m.body_level = near(rng, m.body_level, 0.18, 0.0, 1.0);
            m.transient_level = near(rng, m.transient_level, 0.18, 0.0, 1.0);
            m.tail_level = near(rng, m.tail_level, 0.18, 0.0, 1.0);
            m.sub_sweep = near(rng, m.sub_sweep, 0.15, 0.0, 1.0);
            m.length = near(rng, m.length, 0.18, 0.0, 1.0);
            m.drive = near(rng, m.drive, 0.15, 0.0, 1.0);
            m.brightness = near(rng, m.brightness, 0.18, 0.0, 1.0);
        }
        EngineKind::Signature => {
            let m = &mut p.model.signature;
            m.resonance = near(rng, m.resonance, 0.42, 0.0, 1.0);
            m.shimmer = near(rng, m.shimmer, 0.42, 0.0, 1.0);
            m.drift = near(rng, m.drift, 0.30, 0.0, 1.0);
            m.grain = near(rng, m.grain, 0.30, 0.0, 1.0);
            m.tone = near(rng, toured(m.tone, 0.42, slice, 0.0, 1.0), 0.05, 0.0, 1.0);
            m.decay = near(rng, m.decay, 0.42, 0.0, 1.0);
            m.air = near(rng, m.air, 0.30, 0.0, 1.0);
            m.motion = near(rng, m.motion, 0.30, 0.0, 1.0);
            m.attack = near(rng, m.attack, 0.30, 0.0, 1.0);
            m.space = near(rng, m.space, 0.30, 0.0, 1.0);
        }
        // Not a modelled engine; the caller checked, and this is the arm that
        // makes the match exhaustive rather than a silent fall-through.
        EngineKind::Wavetable => {}
    }
}

// ---------------------------------------------------------------------------
// Genre application
// ---------------------------------------------------------------------------

fn apply_genre(
    p: &mut Patch,
    inst: Instrument,
    prof: &GenreProfile,
    rng: &mut Rng,
    voice: PianoVoice,
) {
    let fam = inst.family();

    // Modelled engines already sound like the instrument they are. The genre
    // should colour them — space, drive, a little filter movement — but must not
    // rewrite their envelopes or oscillator settings, which would undo the
    // physics. So they take a deliberately light-touch path.
    if p.engine.is_modelled() {
        p.filter.cutoff = (18000.0 * (0.35 + prof.brightness * 0.75)).clamp(700.0, 19500.0);
        p.filter.drive = (prof.drive * 0.35).clamp(0.0, 0.7);
        p.fx.drive = (prof.drive * 0.4).clamp(0.0, 0.7);
        // ⛔⛔ **NO SATURATION ON AN ACOUSTIC PIANO — THIS WAS THE BUZZ** (Mike,
        // 2026-10-06: *"a buzzing sound for the samples for my 'Grand Piano' and
        // 'Upright Piano'"*). The two lines above put every piano preset in all
        // 69 genres through two tanh stages: filter drive 0.018–0.298, then a
        // master drive of 0.020–0.340 after a 2–2.5x make-up gain. Measured on a
        // held five-note chord, what that added beyond a clean, level-matched
        // copy was **−12 dB (Orchestral) to −5 dB (Hardcore)** of the signal —
        // intermodulation between every pair of partials, which is a buzz by
        // any definition, and the audition render sat flat on the saturator's
        // ceiling. Nothing in a piano saturates. The genre still reaches it
        // through `colour_modelled`, the filter, the reverb and the delay.
        //
        // ⚠ A producer who *asks* for grit still gets it: `tone::apply`'s Warm
        // and Gritty colours add their drive after this, on purpose.
        if matches!(p.engine, EngineKind::Piano) && p.model.piano.acoustic {
            p.filter.drive = 0.0;
            p.fx.drive = 0.0;
        }
        // ⛔⛔ **THE GENRE HAS TO REACH THE MODEL, NOT JUST THE MIXER** — Mike,
        // 2026-08-31: *"ensure that all the 'instruments' are different between
        // genres and that not the same '808 Sub Bass 1-24' are in Trap and
        // House."* The four lines around this one set a filter a modelled voice
        // barely uses and an FX chain that sits after it, so the *instrument* was
        // the same in every genre: `Sub808` measured **0.9938** correlation
        // between Trap and House, and an acoustic piano ran 0.974–0.997 across
        // every genre in the roster.
        colour_modelled(p, prof);

        if prof.space > 0.25 && !matches!(fam, Family::Percussion) {
            p.fx.reverb.enabled = true;
            let base = match fam {
                Family::Pad | Family::Fx => 0.5,
                Family::Orchestral | Family::Vocal => 0.42,
                Family::Bass => 0.1,
                _ => 0.28,
            };
            p.fx.reverb.mix = (prof.space * base).clamp(0.0, 0.55);
            p.fx.reverb.size = 0.35 + prof.space * 0.6;
            p.fx.reverb.damp = 1.0 - prof.brightness * 0.7;
        }
        if prof.echo > 0.35
            && matches!(
                fam,
                Family::Mallet | Family::Plucked | Family::Keys | Family::Lead
            )
        {
            p.fx.delay.enabled = true;
            p.fx.delay.time_l = prof.beat_secs(0.75);
            p.fx.delay.time_r = prof.beat_secs(0.5);
            p.fx.delay.feedback = 0.2 + prof.echo * 0.3;
            p.fx.delay.mix = (prof.echo * 0.28).clamp(0.0, 0.35);
        }
        return;
    }

    // --- Brightness scales cutoff, with a floor so nothing disappears ---
    if p.filter.enabled {
        let b = 0.45 + prof.brightness * 1.5;
        p.filter.cutoff = (p.filter.cutoff * b).clamp(60.0, 19500.0);
        p.filter.drive = (p.filter.drive + prof.drive * 0.5).clamp(0.0, 1.0);
    }

    // --- Width: unison detune/spread for sustained, pitched material ---
    if matches!(
        fam,
        Family::Lead | Family::Pad | Family::Rhythmic | Family::Fx
    ) && p.osc_a.unison > 1
    {
        p.osc_a.unison_detune *= 0.6 + prof.width * 0.9;
        p.osc_a.unison_spread = (0.3 + prof.width * 0.7).clamp(0.0, 1.0);
    }

    // --- Punch shortens envelopes for rhythmic families ---
    if matches!(
        fam,
        Family::Bass | Family::Rhythmic | Family::Plucked | Family::Percussion
    ) {
        let s = 1.25 - prof.punch * 0.55; // 1.25x .. 0.7x
        p.amp_env.decay *= s;
        p.amp_env.release *= s;
    }

    // --- Digital vs warm: pick edgier tables and add warp ---
    if prof.digital > 0.6 && matches!(fam, Family::Lead | Family::Bass) {
        p.osc_a.warp = if p.osc_a.warp == WarpMode::Off {
            WarpMode::Sync
        } else {
            p.osc_a.warp
        };
        p.osc_a.warp_amt = (p.osc_a.warp_amt + (prof.digital - 0.6) * 0.6).clamp(0.0, 1.0);
    }

    // --- Motion: extra LFO movement ---
    if prof.motion > 0.5 && !matches!(fam, Family::Percussion) {
        let amt = (prof.motion - 0.5) * 0.5;
        p.lfo2.rate_hz = rng.range(0.1, 1.2);
        p.mod_matrix
            .push(ModRoute::new(ModSource::Lfo2, ModDest::OscAFrame, amt));
    }

    // --- Weight: sub reinforcement for low material ---
    if matches!(fam, Family::Bass) || inst == Instrument::Kick {
        if !p.sub.enabled && prof.weight > 0.7 {
            p.sub.enabled = true;
            p.sub.level = (prof.weight - 0.7) * 1.2;
            p.sub.octave = -1;
        }
    }

    // --- Space & echo ---
    // ⛔ A sub stays dry, by `is_sub`, the rule its variations read (Q14). This
    // read two names, Kick and Sub Bass, so every other sub took the reverb.
    // ⚠ The classic voice keeps the two names, byte for byte.
    let sub = if voice == PianoVoice::Classic {
        matches!(inst, Instrument::Kick | Instrument::SubBass)
    } else {
        is_sub(inst, p)
    };
    if prof.space > 0.25 && !sub {
        p.fx.reverb.enabled = true;
        let base = match fam {
            Family::Pad | Family::Fx => 0.55,
            Family::Bass => 0.12,
            _ => 0.32,
        };
        p.fx.reverb.mix = (prof.space * base).clamp(0.0, 0.6);
        p.fx.reverb.size = 0.35 + prof.space * 0.6;
        p.fx.reverb.damp = 1.0 - prof.brightness * 0.7;
    }
    if prof.echo > 0.3
        && matches!(
            fam,
            Family::Lead | Family::Pad | Family::Rhythmic | Family::Plucked | Family::Mallet
        )
    {
        p.fx.delay.enabled = true;
        p.fx.delay.time_l = prof.beat_secs(0.75); // dotted eighth
        p.fx.delay.time_r = prof.beat_secs(0.5);
        p.fx.delay.feedback = 0.2 + prof.echo * 0.35;
        p.fx.delay.mix = (prof.echo * 0.35).clamp(0.0, 0.4);
    }

    // --- Master drive ---
    p.fx.drive = (prof.drive * 0.6).clamp(0.0, 0.9);

    // --- Genre octave bias ---
    if prof.octave_bias != 0 {
        p.osc_a.octave += prof.octave_bias;
        if p.osc_b.enabled {
            p.osc_b.octave += prof.octave_bias;
        }
    }

    // --- Tempo-locked LFO for rhythmic movement ---
    if matches!(fam, Family::Bass) && prof.motion > 0.6 {
        p.lfo1.rate_hz = prof.bpm / 60.0; // one cycle per beat
    }

    // --- Polyphony sensible defaults ---
    p.voices = match fam {
        Family::Bass | Family::Percussion => 4,
        Family::Pad | Family::Rhythmic => 16,
        _ => 12,
    };
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn env(p: &mut Patch, a: f32, d: f32, s: f32, r: f32) {
    p.amp_env.attack = a;
    p.amp_env.decay = d;
    p.amp_env.sustain = s;
    p.amp_env.release = r;
}

fn mod_env(p: &mut Patch, a: f32, d: f32, s: f32, r: f32) {
    p.mod_env.attack = a;
    p.mod_env.decay = d;
    p.mod_env.sustain = s;
    p.mod_env.release = r;
}

fn slow_motion(p: &mut Patch, rng: &mut Rng) {
    p.lfo1.rate_hz = rng.range(0.08, 0.35);
    p.lfo1.shape = LfoShape::Sine;
    p.mod_matrix
        .push(ModRoute::new(ModSource::Lfo1, ModDest::OscAFrame, 0.3));
    p.mod_matrix
        .push(ModRoute::new(ModSource::Lfo1, ModDest::FilterCutoff, 0.15));
}

/// Final safety pass: clamp everything into legal ranges, tag metadata, and
/// apply a family-aware output level so presets are loudness-consistent.
fn finalize(p: &mut Patch, inst: Instrument, genre: Genre) {
    p.instrument = inst.name().to_string();
    p.genre = genre.name().to_string();
    p.author = "Mike Weaver".to_string();
    p.name = format!("{} {}", genre.name(), inst.name());

    p.filter.cutoff = p.filter.cutoff.clamp(30.0, 19500.0);
    p.filter.res = p.filter.res.clamp(0.0, 0.9);
    p.filter.drive = p.filter.drive.clamp(0.0, 1.0);
    p.osc_a.level = p.osc_a.level.clamp(0.0, 1.0);
    p.osc_b.level = p.osc_b.level.clamp(0.0, 1.0);
    p.osc_a.unison = p.osc_a.unison.clamp(1, 16);
    p.osc_b.unison = p.osc_b.unison.clamp(1, 16);
    p.osc_a.wt_pos = p.osc_a.wt_pos.clamp(0.0, 1.0);
    p.osc_b.wt_pos = p.osc_b.wt_pos.clamp(0.0, 1.0);
    p.amp_env.sustain = p.amp_env.sustain.clamp(0.0, 1.0);
    p.mod_env.sustain = p.mod_env.sustain.clamp(0.0, 1.0);
    p.fx.reverb.mix = p.fx.reverb.mix.clamp(0.0, 0.7);
    p.fx.delay.mix = p.fx.delay.mix.clamp(0.0, 0.6);
    p.fx.delay.feedback = p.fx.delay.feedback.clamp(0.0, 0.85);

    // Headroom: denser patches get pulled back so the pack is level-consistent.
    let sources = (p.osc_a.enabled as u32)
        + (p.osc_b.enabled as u32)
        + (p.sub.enabled as u32)
        + (p.noise.enabled as u32);
    let density = 1.0 + (sources.saturating_sub(1) as f32) * 0.35;
    p.master_gain = (0.72 / density).clamp(0.18, 0.85);

    p.version = synth::patch::PATCH_VERSION;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ **One rule for a sub** (Q14; Mike, 2026-11-14: *"unify"*). The
    /// variations leave a sub's sine alone by [`is_sub`]; the genre kept a sub
    /// dry by two names (Kick, Sub Bass), so 72 other sine basses and a tom
    /// took a spacious genre's reverb while their variations called them subs.
    #[test]
    fn the_genre_keeps_dry_exactly_what_the_variations_call_a_sub() {
        let prof = profile(Genre::Ambient);
        assert!(prof.space > 0.25, "a genre with space");
        let reverb = |p: &Patch| format!("{:?}", p.fx.reverb);
        let (mut subs, mut wrong) = (0, Vec::new());
        for &inst in Instrument::ALL {
            let mut rng = Rng::new(7);
            let mut p = archetype(inst, &mut rng, PianoVoice::Acoustic);
            if p.engine.is_modelled() {
                continue;
            }
            let dry = reverb(&p);
            apply_genre(&mut p, inst, &prof, &mut rng, PianoVoice::Acoustic);
            let sub = is_sub(inst, &p);
            subs += usize::from(sub);
            if (reverb(&p) == dry) != sub {
                wrong.push(format!("{} (a sub: {sub})", inst.name()));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join(", "));
        assert!(subs > 2, "{subs} subs: more than the two names");
    }

    /// ⛔ **A modal voice's damping is jittered once** (Q14), by up to 0.30, the
    /// span the variety gate widened it to (2026-08-31). It was jittered twice,
    /// by 0.12 and then by 0.30, so it wandered up to 0.42.
    #[test]
    fn a_modal_voices_damping_is_jittered_once() {
        let base = archetype(Instrument::Marimba, &mut Rng::new(1), PianoVoice::Acoustic);
        assert_eq!(base.engine, EngineKind::Modal);
        let mut widest = 0.0f32;
        for seed in 0..400 {
            let mut p = base.clone();
            p.model.modal.damping = 0.5;
            randomize_modelled(&mut p, &mut Rng::new(seed), 5, PianoVoice::Acoustic, false);
            widest = widest.max((p.model.modal.damping - 0.5).abs());
        }
        assert!(
            (0.25..=0.30 + 1e-6).contains(&widest),
            "moved by up to {widest:.3}"
        );
    }

    /// ⛔ **An 808 bass's grid owns its five dials** (Q14).
    /// `spread_modelled_bass` sets its decay, glide, drive, attack and tune;
    /// the tour drew all five first, only for the grid to overwrite them.
    #[test]
    fn the_tour_leaves_an_808_basss_grid_dials_to_the_grid() {
        let base = archetype(Instrument::Sub808, &mut Rng::new(1), PianoVoice::Acoustic);
        assert_eq!(base.engine, EngineKind::DrumMachine);
        let dials = |p: &Patch| {
            let m = &p.model.drum_machine;
            [m.decay, m.glide, m.drive, m.attack, m.tune]
        };
        let rest = |p: &Patch| {
            let m = &p.model.drum_machine;
            [m.tone, m.snappy, m.bitcrush]
        };
        let mut p = base.clone();
        randomize_modelled(&mut p, &mut Rng::new(9), 5, PianoVoice::Acoustic, true);
        assert_eq!(dials(&p), dials(&base), "the tour drew a grid's dial");
        assert_ne!(rest(&p), rest(&base), "and it still tours the rest");
    }

    /// ⛔ **A string bass's grid owns its four dials** (Mike, 2026-11-15:
    /// *"yes, unify those too"*). `spread_modelled_bass` sets its release,
    /// damping, pluck position and brightness; the tour drew all four first,
    /// only for the grid to overwrite them, the same as the 808's.
    #[test]
    fn the_tour_leaves_a_string_basss_grid_dials_to_the_grid() {
        let dials = |p: &Patch| {
            let m = &p.model.string;
            [m.release, m.damping, m.pluck_position, m.brightness]
        };
        let rest = |p: &Patch| {
            let m = &p.model.string;
            [m.pick_hardness, m.body]
        };
        for inst in [
            Instrument::UprightBass,
            Instrument::SlapBass,
            Instrument::PluckBass,
        ] {
            let base = archetype(inst, &mut Rng::new(1), PianoVoice::Acoustic);
            assert_eq!(base.engine, EngineKind::String, "{}", inst.name());
            let mut p = base.clone();
            randomize_modelled(&mut p, &mut Rng::new(9), 5, PianoVoice::Acoustic, true);
            assert_eq!(
                dials(&p),
                dials(&base),
                "the tour drew {}'s grid dial",
                inst.name()
            );
            assert_ne!(
                rest(&p),
                rest(&base),
                "and it still tours {}'s rest",
                inst.name()
            );
        }
    }
}
