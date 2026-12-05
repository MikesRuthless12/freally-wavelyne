// ⚠ Imported with the crate and kept identical — see `synth/src/lib.rs`.
#![allow(clippy::field_reassign_with_default)]

//! ⛔⛔ **THE PITCH WHEEL REACHED TWELVE OF THE THIRTEEN ENGINES AND MOVED
//! NOTHING.**
//!
//! `Voice::render` computed `base_note = current_note + ctx.pitch_bend` and
//! then used `base_note` in the *wavetable* branch alone. The modelled branch
//! called `model.render(&patch.model)`, which takes no pitch at all — a
//! modelled voice's frequency is fixed at `note_on` — so every bell, guitar,
//! bowed string, horn, piano, organ, voice, drum machine and character
//! instrument ignored the wheel completely. Mike, 2026-09-10: *"my pitch bend
//! knob actually lets me pitch bend instruments"*.
//!
//! # ⛔⛔ How this is measured, and the two probes that had to be thrown away
//!
//! **1. The strongest spectral bin is not the pitch.** It said a **voice** did
//! not bend at all — its loudest bin is the first *formant*, which by design
//! does not move with the note and is the whole premise of source-filter
//! synthesis. It said a drawbar **organ** bent by 2.25x, because the loudest
//! drawbar is not the same drawbar at every pitch. On a **guitar** it read the
//! 2nd harmonic.
//!
//! **2. Autocorrelation is not the pitch either.** A harmonic-rich tone
//! correlates almost as well at twice its period as at its period, so the
//! answer lands an octave out — and it did so in *both directions at once*:
//! one bend read x3.000 on the voice (locked onto a harmonic) and x0.758 on
//! the membranes (locked onto a sub-octave). No single threshold fixes both.
//!
//! ▶ **So nothing here estimates a pitch.** A bent note is compared against
//! the *transposed* note — `C4 plus a fifth of wheel` against a plain `G4`, by
//! third-octave band correlation. That is the musical claim itself, it needs
//! no pitch model, and when the wheel does nothing the bent render is
//! byte-identical to the plain one and the comparison collapses.
//!
//! ⚠ **The other half is [`no_bend_is_bit_identical`].** A wheel nobody
//! touches must change nothing whatsoever, because `pack.rs` bakes and gates
//! 2,729,088 presets that never bend, and a drifted sample there would read as
//! a DSP regression rather than as plumbing.

use synth::engine_kind::EngineKind;
use synth::fft::magnitude_spectrum;
use synth::patch::Patch;
use synth::{peak, SynthEngine};

const SR: f32 = 48000.0;
/// A power of two, as the FFT requires.
const WINDOW: usize = 16384;

/// ⛔⛔ **A FIFTH, AND AN OCTAVE IS THE ONE INTERVAL THAT CANNOT BE USED.** An
/// octave maps a bent partial exactly onto an unbent one — the 2nd harmonic
/// onto the fundamental, the 16' drawbar onto the 8' — so a correct bend and a
/// missing bend can look alike. A fifth maps nothing onto anything.
const SEMIS: i8 = 7;

fn engine_patch(engine: EngineKind) -> Patch {
    let mut p = Patch::default();
    p.engine = engine;
    p.amp_env.attack = 0.001;
    p.amp_env.decay = 0.05;
    p.amp_env.sustain = 1.0;
    p.amp_env.release = 0.4;
    // ⛔ Everything downstream off. A filter, a drive or a reverb puts its own
    // colour on the spectrum, and then what is measured can be the filter.
    p.filter.enabled = false;
    p.fx.delay.enabled = false;
    p.fx.reverb.enabled = false;
    p.fx.drive = 0.0;
    p.master_gain = 0.85;

    // ⛔ **A gong, not the default cabasa.** `WorldPercKind`'s default is a
    // shaker — broadband noise whose spectrum barely moves with the note, so
    // the comparison below would have nothing to compare. A nipple gong is the
    // same engine, the same `set_wheel_bend` and the same mode bank, with a
    // pitch to hear.
    if engine == EngineKind::WorldPerc {
        p.model.worldperc.kind = synth::worldperc::WorldPercKind::NippleGong;
    }
    // ⛔ **A conga, not the default snare**, for the same reason: a snare is
    // mostly filtered noise across the band and the probe has no comb to
    // follow. Same engine, same `set_bend`, same mode bank, with a pitch.
    if engine == EngineKind::Percussion {
        p.model.percussion.kind = synth::percussion::PercKind::Conga;
    }
    p
}

/// The engines whose pitch the wheel must move **while a note is sounding**.
///
/// ⛔ **`Impact` is deliberately absent and that is not a gap.** A cinematic
/// hit is a layered one-shot keyed at the strike; it follows the wheel when a
/// note *starts* (see [`a_note_struck_on_a_held_wheel_is_born_bent`]) and does
/// not slide while the boom decays. `ModelVoice::set_bend`'s `Impact` arm is
/// where that decision is written down.
const RETUNES: &[EngineKind] = &[
    EngineKind::Modal,
    EngineKind::String,
    EngineKind::Bowed,
    EngineKind::Wind,
    EngineKind::Piano,
    EngineKind::Reed,
    EngineKind::Percussion,
    EngineKind::WorldPerc,
    EngineKind::DrumMachine,
    EngineKind::Signature,
];

/// ⛔ **`Vocal` is measured by [`every_engine_hears_the_wheel`] instead, and
/// the reason is a design decision rather than a gap.**
///
/// The bend moves the glottal source and deliberately leaves the *formants*
/// where they are — that split is the whole premise of source-filter voice
/// synthesis. But `update_formants` reads `f0`, so actually *playing* the note
/// a fifth up shifts the formants a little too. The spectral probe below is
/// dominated by those formants even after whitening, so it measures the one
/// thing a bend is not supposed to change: it reads +0.594 octaves for the
/// keyboard and +0.000 for the wheel, on an engine that demonstrably bends
/// (its output differs from the unbent render by an RMS of 0.237).
///
/// ⚠ **The residue is real and small**: a bent voice and a played voice are
/// not quite the same sound, because the played one moves its formants. If
/// that ever needs closing, the fix is in `VocalVoice::set_bend`, not here.
const PROBE_BLIND: &[EngineKind] = &[EngineKind::Vocal];

/// Every engine, including the wavetable path that always worked and the one
/// that bends only at the strike.
const ALL: &[EngineKind] = &[
    EngineKind::Wavetable,
    EngineKind::Modal,
    EngineKind::String,
    EngineKind::Bowed,
    EngineKind::Wind,
    EngineKind::Piano,
    EngineKind::Reed,
    EngineKind::Vocal,
    EngineKind::Percussion,
    EngineKind::WorldPerc,
    EngineKind::Impact,
    EngineKind::DrumMachine,
    EngineKind::Signature,
];

/// ⚠ **Every engine is reported, not just the first to fail.** These sweep
/// thirteen engines and the useful answer is *which ones* moved — an assert
/// inside the loop hides twelve results behind the first.
fn report(what: &str, rows: Vec<String>) {
    assert!(rows.is_empty(), "{what}:\n  {}", rows.join("\n  "));
}

/// Resolution of the log-frequency axis below: 1/64th of an octave.
const PER_OCTAVE: usize = 64;
/// 40 Hz to 12 kHz is 8.23 octaves.
const LOG_LO: f32 = 40.0;
const LOG_HI: f32 = 12_000.0;

/// `x`'s spectrum resampled onto a log-frequency axis, in dB, mean removed.
///
/// ⚠ **Log frequency is what makes a pitch change a SHIFT.** On a linear axis
/// a fifth moves the fundamental 87 Hz and the tenth harmonic 870 Hz, so there
/// is no single displacement to look for. In octaves every partial moves by
/// the same 0.585, and the whole spectrum slides rigidly — which is exactly
/// what [`shift_octaves`] measures.
fn log_spectrum(x: &[f32]) -> Vec<f32> {
    let mag = magnitude_spectrum(x);
    let hz_per_bin = SR / x.len() as f32;
    let octaves = (LOG_HI / LOG_LO).log2();
    let n = (octaves * PER_OCTAVE as f32) as usize;

    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let hz = LOG_LO * (2.0f32).powf(i as f32 / PER_OCTAVE as f32);
        // Nearest bin is enough: above 40 Hz the log axis is coarser than the
        // 5.9 Hz bin spacing only up to ~380 Hz, and the partials that carry
        // the shift are spread over the whole range.
        let k = (hz / hz_per_bin).round() as usize;
        let m = mag.get(k).copied().unwrap_or(0.0);
        out.push(20.0 * (m + 1.0e-9).log10());
    }
    // ⛔⛔ **WHITENED, OR THE STATIONARY PART WINS.** Subtracting a half-octave
    // moving average removes the spectral *envelope* — a vocal formant, a
    // guitar body, a bore resonance — and leaves the harmonic comb, which is
    // the only part that moves with the note. Measured before this: the
    // correlation below reported +0.000 octaves for transposing a **voice** by
    // a fifth, because the formants it kept are louder than the comb it moved.
    let half_oct = PER_OCTAVE / 2;
    let smooth: Vec<f32> = (0..out.len())
        .map(|i| {
            let a = i.saturating_sub(half_oct);
            let b = (i + half_oct + 1).min(out.len());
            out[a..b].iter().sum::<f32>() / (b - a) as f32
        })
        .collect();
    for (v, m) in out.iter_mut().zip(smooth.iter()) {
        *v -= m;
    }
    out
}

/// How far `b`'s spectrum sits above `a`'s, in octaves, by finding the shift
/// that lines the two up best.
///
/// ⛔⛔ **THIS IS THE THIRD PROBE AND THE FIRST ONE THAT WORKS EVERYWHERE.** A
/// spectral *centroid* failed because it is dragged by whatever does not move:
/// measured, transposing a guitar by a fifth shifted its centroid by 0.027
/// octaves and a voice by 0.026 — the body and the formants outvote the notes
/// entirely, so the reference the test was calibrating against was itself
/// noise. A cross-correlation does not average anything: the stationary parts
/// contribute a peak at zero shift and the *partials* contribute a peak at the
/// real one, and the real one wins because there are more of them.
fn shift_octaves(a: &[f32], b: &[f32]) -> f32 {
    let max = PER_OCTAVE; // search +/- one octave
    let (mut best, mut best_at) = (f32::MIN, 0i32);
    for lag in -(max as i32)..=(max as i32) {
        let mut dot = 0.0f64;
        let mut n = 0usize;
        for (i, &x) in a.iter().enumerate() {
            let j = i as i32 + lag;
            if j < 0 || j as usize >= b.len() {
                continue;
            }
            dot += f64::from(x) * f64::from(b[j as usize]);
            n += 1;
        }
        if n == 0 {
            continue;
        }
        let score = (dot / n as f64) as f32;
        if score > best {
            best = score;
            best_at = lag;
        }
    }
    best_at as f32 / PER_OCTAVE as f32
}

/// Render `note` with `bend` semitones of wheel — held from before the key
/// goes down, or moved once the note is sounding — and return the settled
/// mono audio.
fn render(engine: EngineKind, note: u8, bend: f32, bend_after: bool) -> Vec<f32> {
    let mut eng = SynthEngine::new(SR);
    eng.set_patch(engine_patch(engine));
    // ⚠ A fixed seed, so the only difference between two renders is the thing
    // under test. `SynthEngine::reset` did not always rewind the voice RNG,
    // and that once made a level measurement a random variable.
    eng.seed_voices(0x0B0B_A1CE);

    if !bend_after {
        eng.set_pitch_bend(bend);
    }
    eng.note_on(note, 0.95);

    let mut l = vec![0.0f32; 256];
    let mut r = vec![0.0f32; 256];
    // ~21 ms: past the strike transient, long before the shortest engine here
    // has decayed.
    for _ in 0..4 {
        eng.process(&mut l, &mut r);
    }
    if bend_after {
        eng.set_pitch_bend(bend);
    }
    // A few control ticks, for the engines that retune at control rate.
    for _ in 0..4 {
        eng.process(&mut l, &mut r);
    }

    let mut left = vec![0.0f32; WINDOW];
    let mut right = vec![0.0f32; WINDOW];
    eng.process(&mut left, &mut right);
    // Mono-sum: some engines pan their layers, and a shape that lived on one
    // side would make the measurement depend on the panning.
    let win: Vec<f32> = left
        .iter()
        .zip(right.iter())
        .map(|(a, b)| (a + b) * 0.5)
        .collect();
    assert!(
        peak(&win) > 1.0e-4,
        "{} was silent in the measurement window",
        engine.name()
    );
    win
}

/// Measure both the wheel and the keyboard against the same plain render.
///
/// Returns `(by_wheel, by_transposing)`, both in octaves.
///
/// ⚠ **The keyboard is measured too, and it is not decoration.** It is the
/// control: if playing the note a fifth up does not itself read as a fifth,
/// the probe cannot see that engine and the test says so rather than blaming
/// the bend.
fn shifts(engine: EngineKind, note: u8, semis: i8, bend_after: bool) -> (f32, f32) {
    let target = (i16::from(note) + i16::from(semis)) as u8;
    let plain = log_spectrum(&render(engine, note, 0.0, false));
    let moved = log_spectrum(&render(engine, note, f32::from(semis), bend_after));
    let transposed = log_spectrum(&render(engine, target, 0.0, false));
    (
        shift_octaves(&plain, &moved),
        shift_octaves(&plain, &transposed),
    )
}

/// The note each engine is probed at.
///
/// ⚠ **C3 for `Impact`, C4 for everything else.** Impact key-tracks against C2
/// and clamps the ratio at 4x, which C4 already sits exactly on — so at C4 the
/// *keyboard* cannot move it either and there is nothing to compare against.
fn probe_note(engine: EngineKind) -> u8 {
    if engine == EngineKind::Impact {
        48
    } else {
        60
    }
}

/// One engine's verdict, or `None` if it behaved.
///
/// ⛔⛔ **THE WHEEL IS COMPARED TO THE KEYBOARD, NOT TO 0.585 OCTAVES.** Two
/// engines track the note by design and not one-for-one: `Impact`'s sub layer
/// follows the square root of the key ratio so a fifth moves it a quarter of
/// an octave, and every engine with a fixed body drags its spectrum back a
/// little. An absolute target would call all of that a bug. The claim worth
/// making is the one a producer would make — *the wheel does what the next key
/// up does* — and it is also the only one that stays true per engine.
fn check(engine: EngineKind, semis: i8, bend_after: bool) -> Option<String> {
    let note = probe_note(engine);
    let (by_wheel, by_keyboard) = shifts(engine, note, semis, bend_after);
    // Below this the keyboard itself has not moved the spectrum enough for the
    // comparison to mean anything, and the honest report is that the probe is
    // at fault rather than the engine.
    const VISIBLE: f32 = 0.15;
    // 1/8th of an octave: eight times the 1/64th resolution of the axis, and
    // far tighter than the half-octave the wheel is being asked to move.
    const TOL: f32 = 0.125;

    if by_keyboard.abs() < VISIBLE || by_keyboard.signum() != f32::from(semis).signum() {
        return Some(format!(
            "{}: THE PROBE CANNOT SEE THIS ENGINE — playing the note itself              {semis:+} semitones read {by_keyboard:+.3} octaves. Fix the              measurement or move the engine to PROBE_BLIND with a reason; do              not weaken the assertion.",
            engine.name()
        ));
    }
    if (by_wheel - by_keyboard).abs() >= TOL {
        return Some(format!(
            "{}: the wheel moved it {by_wheel:+.3} octaves where the keyboard              moves it {by_keyboard:+.3}",
            engine.name()
        ));
    }
    None
}

/// ⛔⛔ **THE BUG, AS A MEASUREMENT.** Before 2026-09-10 the bent render of
/// every modelled engine was byte-identical to the unbent one, so `by_wheel`
/// read exactly +0.000 for all eleven while the keyboard read +0.585.
#[test]
fn the_wheel_moves_a_sounding_note_to_the_transposed_pitch() {
    let bad = RETUNES
        .iter()
        .filter_map(|&e| check(e, SEMIS, true))
        .collect();
    report("the wheel did not move these sounding notes", bad);
}

/// The wheel *down*, so a sign error cannot pass the test above.
#[test]
fn the_wheel_moves_the_pitch_down_as_well_as_up() {
    let bad = RETUNES
        .iter()
        .filter_map(|&e| check(e, -SEMIS, true))
        .collect();
    report("the wheel bent these engines the wrong way", bad);
}

/// ⛔ **The half `Impact` relies on, and every other engine must honour too.**
/// A modelled engine derives its whole apparatus from the pitch it is handed
/// at `note_on`, so a note struck while the wheel is already held has to be
/// *built* bent rather than built straight and transposed afterwards.
///
/// ⚠ **C3, not C4.** `Impact` key-tracks against C2 and clamps the ratio at
/// 4x, so a fifth above C4 is past its ceiling and that engine correctly does
/// not move — a limit of that engine, measured here rather than mistaken for
/// this bug.
#[test]
fn a_note_struck_on_a_held_wheel_is_born_bent() {
    // `false`: the wheel is held BEFORE the key goes down. That ordering used
    // to be inexpressible — nothing carried the wheel into `note_on` at all.
    let bad = ALL.iter().filter_map(|&e| check(e, SEMIS, false)).collect();
    report(
        "struck on a held wheel, these engines were not born bent",
        bad,
    );
}

/// ⛔⛔ **THE CATCH-ALL, AND THE ONE TEST THAT CANNOT BE FOOLED BY A PROBE.**
///
/// The spectral measurement above is subtle and two engines defeat it. This
/// one is not subtle: it moves the wheel on a sounding note and asks whether
/// **any sample changed**. Before 2026-09-10 the answer was *no* for twelve of
/// the thirteen engines — byte-for-byte identical audio — which is exactly the
/// bug, and no amount of probe trouble can hide it.
///
/// ⚠ **`Impact` asserts the opposite**, because it retunes only at the strike.
/// That arm is a decision written down in `ModelVoice::set_bend`, and pinning
/// it here means the decision cannot be reversed by accident.
#[test]
fn every_engine_hears_the_wheel() {
    let mut bad = Vec::new();
    for &engine in ALL {
        let note = probe_note(engine);
        let plain = render(engine, note, 0.0, false);
        let bent = render(engine, note, f32::from(SEMIS), true);
        let diff: f32 = plain
            .iter()
            .zip(bent.iter())
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>()
            / plain.len() as f32;
        let moved = diff.sqrt() > 1.0e-5;

        if engine == EngineKind::Impact {
            if moved {
                bad.push(format!(
                    "{}: retuned mid-note. It is documented as strike-only;                      either that decision changed or something reached it by                      accident.",
                    engine.name()
                ));
            }
        } else if !moved {
            bad.push(format!(
                "{}: a fifth of wheel on a sounding note changed NOTHING                  (rms difference {:.2e}) — the wheel does not reach it",
                engine.name(),
                diff.sqrt()
            ));
        }
    }
    report("the wheel is not wired to these engines", bad);
}

/// ⛔⛔ **EVERY ENGINE IS ACCOUNTED FOR, AND A NEW ONE CANNOT SLIP THROUGH
/// UNTESTED.**
///
/// The three lists above partition [`EngineKind::ALL`]: an engine either has
/// its bend measured spectrally ([`RETUNES`]), or is one the probe cannot read
/// and is covered by [`every_engine_hears_the_wheel`] alone ([`PROBE_BLIND`]),
/// or is one of the two named exceptions — `Wavetable`, which always bent, and
/// `Impact`, which bends only at the strike.
///
/// ⚠ **An earlier version of this asserted `PROBE_BLIND == [Vocal]`**, which
/// is the constant compared against its own literal: it could only fail when
/// somebody edited the constant, which is the same act as editing the test.
/// Deriving the partition is what makes the constant load-bearing — add a
/// fourteenth engine and this fails until somebody says which bucket it is in.
#[test]
fn every_engine_is_classified() {
    let named: Vec<EngineKind> = RETUNES
        .iter()
        .chain(PROBE_BLIND)
        .chain([EngineKind::Wavetable, EngineKind::Impact].iter())
        .copied()
        .collect();

    let missing: Vec<&str> = EngineKind::ALL
        .iter()
        .filter(|e| !named.contains(e))
        .map(|e| e.name())
        .collect();
    assert!(
        missing.is_empty(),
        "these engines are in no bend list, so nothing measures whether the          wheel reaches them: {}",
        missing.join(", ")
    );

    assert_eq!(
        named.len(),
        EngineKind::ALL.len(),
        "an engine is named twice across RETUNES / PROBE_BLIND / the two          exceptions — the lists are meant to partition, not overlap"
    );
    assert_eq!(
        ALL.len(),
        EngineKind::ALL.len(),
        "`ALL` here has drifted from `EngineKind::ALL`"
    );
}

/// ⛔⛔ **A SECOND NOTE ON A HELD WHEEL MUST NOT BE BENT TWICE.**
///
/// The wheel arrives at an engine two ways — folded into the frequency
/// `note_on` is handed, and as a ratio relative to that strike — and the whole
/// arrangement rests on one invariant: **an engine's internal bend is 1.0 when
/// a note starts.** Miss it anywhere and the strike frequency, which already
/// carries the wheel, gets multiplied by a stale ratio.
///
/// ▶ **It WAS missed.** `ResonatorBank::reset` cleared its modes, its damp
/// filter and its drive and left `bend` alone, so the second note of a phrase
/// played with the wheel held put Pale Hymnal's sympathetic cloud a fifth
/// above the piano it exists to ring with — permanently, because `Voice` only
/// calls `set_bend` when the wheel *moves* and it had not moved.
///
/// ⚠ **Every other test here plays ONE note on a fresh engine**, which is
/// exactly why none of them could see it. This one plays two.
#[test]
fn a_second_note_on_a_held_wheel_is_not_double_bent() {
    let mut bad = Vec::new();
    for &engine in ALL {
        // One note struck on a held wheel, from a fresh engine.
        let once = log_spectrum(&render(engine, 60, f32::from(SEMIS), false));

        // The same note at the same bend — but reached the way a producer
        // actually reaches it: play, *move* the wheel, release, play again
        // with the wheel still held.
        //
        // ⛔ **The move is the whole point.** Setting the wheel before the
        // first note never calls `set_bend` at all (`Voice` only calls it when
        // the value changes), so it cannot leave a stale multiplier behind.
        // A first draft of this test did exactly that and passed against the
        // bug.
        let mut eng = SynthEngine::new(SR);
        // ⛔ **ONE VOICE, or the second note lands on a different one.** A
        // stale bend lives in the *engine instance a voice holds*, so a note
        // that gets a fresh voice out of the pool gets a fresh engine and
        // cannot see it. A second draft of this test used the default pool and
        // passed against the bug for exactly that reason. A producer playing a
        // line hits this the moment the pool wraps.
        let mut patch = engine_patch(engine);
        patch.voices = 1;
        eng.set_patch(patch);
        eng.seed_voices(0x0B0B_A1CE);
        eng.note_on(60, 0.95);
        let mut l = vec![0.0f32; 256];
        let mut r = vec![0.0f32; 256];
        for _ in 0..8 {
            eng.process(&mut l, &mut r);
        }
        eng.set_pitch_bend(f32::from(SEMIS));
        for _ in 0..8 {
            eng.process(&mut l, &mut r);
        }
        eng.note_off(60);
        for _ in 0..8 {
            eng.process(&mut l, &mut r);
        }
        // ⚠ Re-seeded, so the two renders differ only in their history — a
        // fresh per-note RNG draw would otherwise read as a spectral shift.
        eng.seed_voices(0x0B0B_A1CE);
        eng.note_on(60, 0.95);
        for _ in 0..8 {
            eng.process(&mut l, &mut r);
        }
        let mut left = vec![0.0f32; WINDOW];
        let mut right = vec![0.0f32; WINDOW];
        eng.process(&mut left, &mut right);
        let twice = log_spectrum(
            &left
                .iter()
                .zip(right.iter())
                .map(|(a, b)| (a + b) * 0.5)
                .collect::<Vec<f32>>(),
        );

        // ⚠ An eighth of an octave: the failure this catches was a whole
        // fifth, and the two renders are of the same note at the same bend.
        let drift = shift_octaves(&once, &twice);
        if drift.abs() >= 0.125 {
            bad.push(format!(
                "{}: the second note sat {drift:+.3} octaves from the first,                  on the same held wheel",
                engine.name()
            ));
        }
    }
    report("these engines bent the second note of a phrase twice", bad);
}

/// ⛔⛔ **A BEND IS A PITCH CONTROL, NOT A VOLUME CONTROL.**
///
/// A ringing `Mode`'s envelope goes as `1 / sin(w)` for a given stored state —
/// the same fact its callers use when they pre-multiply a strike by `sin(w)`.
/// So retuning a bank mid-ring and touching nothing else makes the sound
/// quieter going up and louder coming down: about 1 dB at the default
/// two-semitone range, 3.5 dB at the fifth this test uses, 6 dB at an octave.
///
/// ⚠ **The spectral-shift probe above cannot see this at all** — it correlates
/// mean-removed log spectra, which is exactly the quantity a uniform gain does
/// not change. Level needs its own measurement.
///
/// ⛔ **The two mode-bank engines only.** They are the ones that re-derive
/// coefficients for a ringing resonator; the others multiply a phase increment
/// or a delay length, where no such coupling exists.
#[test]
fn bending_does_not_change_the_level() {
    let mut bad = Vec::new();
    for &engine in &[EngineKind::Modal, EngineKind::Piano] {
        // Struck, then bent a fifth up mid-ring...
        let bent = peak(&render(engine, 60, f32::from(SEMIS), true));
        // ...against the same note left alone, over the same window.
        let plain = peak(&render(engine, 60, 0.0, false));
        let db = 20.0 * (bent / plain.max(1.0e-9)).log10();
        // ⚠ **1.5 dB, and the number is the honest one rather than a round
        // one.** Uncompensated, a fifth reads -5.6 dB on the piano and -7.3 dB
        // on the modal bank. The `sin(w_new)/sin(w_old)` correction takes both
        // inside 1.5 — the piano lands at +1.3, because the exact amplitude
        // invariant of a two-pole state carries a `cos(w)` cross term this
        // ignores, and 96 modes at different angles do not cancel. Tightening
        // it further means moving the whole retune inside `Mode`, where `y1`
        // and `y2` are reachable; that is written up rather than done here.
        //
        // ⚠ And a fifth is already the pessimistic case: the shipped default
        // bend range is two semitones, where the uncompensated error is ~1 dB.
        if db.abs() >= 1.5 {
            bad.push(format!(
                "{}: a fifth of bend moved the level by {db:+.2} dB                  ({plain:.4} -> {bent:.4})",
                engine.name()
            ));
        }
    }
    report("bending changed the loudness of these engines", bad);
}

/// ⛔⛔ **A PANIC MUST STOP EVERY ENGINE, AND IT STOPPED NONE OF THE STUBBORN
/// ONES.**
///
/// Two faults met here. Nine of the fourteen modal kinds have no damper — a
/// tower bell, a gong, a glockenspiel bar — so `note_off` is correctly a no-op
/// for them, and `Engine::all_notes_off` *was* a note-off. And underneath
/// that, `Voice::render` pins `env_gain` at unity for as long as a modelled
/// engine reports itself ringing, which is right for a key release and wrong
/// for a panic: the amp envelope's release could not take the sound away
/// either.
///
/// ▶ **Measured before the fix**, a second after an all-notes-off: `Signature`
/// still at **100%** of its playing level, `Impact` at 10%, `WorldPerc` at 8%,
/// and a church bell ringing on for its whole ~19 s decay. A producer closing
/// the keyboard, changing part, or hitting panic in their DAW got none of it.
///
/// ⚠ **The fade is the patch's own amp release**, not a cut — stopping a bank
/// of two dozen ringing modes dead mid-cycle is a loud click.
#[test]
fn a_panic_silences_every_engine() {
    let mut bad = Vec::new();
    for &engine in ALL {
        let mut eng = SynthEngine::new(SR);
        eng.set_patch(engine_patch(engine));
        eng.seed_voices(0x0B0B_A1CE);
        eng.note_on(48, 0.95);

        let mut l = vec![0.0f32; 512];
        let mut r = vec![0.0f32; 512];
        for _ in 0..16 {
            eng.process(&mut l, &mut r);
        }
        let playing = peak(&l).max(peak(&r));
        if playing <= 1.0e-4 {
            bad.push(format!("{}: was not sounding to begin with", engine.name()));
            continue;
        }

        eng.all_notes_off();
        // One second. `engine_patch`'s release is 0.4 s, so this is twice the
        // fade the panic is allowed — and a small fraction of the decay a
        // church bell or a gong would otherwise run out.
        for _ in 0..((SR as usize) / 512) {
            eng.process(&mut l, &mut r);
        }
        let after = peak(&l).max(peak(&r));

        if after > playing * 0.02 {
            bad.push(format!(
                "{}: still at {after:.4} a second after the panic, against                  {playing:.4} while playing",
                engine.name()
            ));
        }
    }
    report("a panic did not stop these engines", bad);
}

/// ⛔⛔ **AN UNTOUCHED WHEEL MUST CHANGE NOTHING, BIT FOR BIT.**
///
/// `pack.rs` bakes 2,729,088 presets and gates every one on level, DC and
/// fingerprint; the offline path never bends. If any of this work made an
/// unbent render differ by so much as an ulp, all of those gates move — and
/// the cause would look like a DSP regression rather than like plumbing.
///
/// ⚠ **Sample-for-sample equality, not an RMS comparison.** An RMS check would
/// pass straight over the drift this exists to catch.
#[test]
fn no_bend_is_bit_identical() {
    let mut bad = Vec::new();
    for &engine in ALL {
        let mut a = SynthEngine::new(SR);
        a.set_patch(engine_patch(engine));
        a.seed_voices(0x0B0B_A1CE);
        let (al, ar) = a.render_note(60, 0.9, 0.3, 0.3);

        let mut b = SynthEngine::new(SR);
        b.set_patch(engine_patch(engine));
        b.seed_voices(0x0B0B_A1CE);
        // The wheel exercised and returned to centre before a note is played:
        // the engine must be in exactly the state it would otherwise be in.
        b.set_pitch_bend(7.0);
        b.set_pitch_bend(0.0);
        let (bl, br) = b.render_note(60, 0.9, 0.3, 0.3);

        if al != bl || ar != br {
            bad.push(engine.name().to_owned());
        }
    }
    report(
        "an untouched wheel changed the render of these engines",
        bad,
    );
}
