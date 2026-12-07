//! Hearing a stock instrument before deciding to use it.
//!
//! ⛔⛔ **THE BROWSER COULD AUDITION EVERY `.wav` ON THE DISK AND NOT ONE OF THE
//! 248 INSTRUMENTS.** Mike, 2026-08-29: *"i need a preview player for the
//! instruments and the folder's samples, not just the folder's samples, but the
//! instruments i need to be able to hear as a one shot so the user can decide if
//! they want to use them or not"*. Selecting a library row **loaded** the patch
//! onto a part, which is a commitment; the only way to hear one first was to put
//! it on a generator and press play.
//!
//! ## What was already built, and what was missing
//!
//! ▶ [`super::pack::render_slot`] has rendered a one-shot from a `PresetId`
//! since the PACK rack landed, and `Instrument::audition_note` has said which
//! note to render it at for just as long. What nothing did was hand the result
//! to [`crate::preview::Preview`] — the player the file browser already uses,
//! with its waveform, its playhead, its loop and its reverse. This module is
//! that one connection; most of the feature was already in the tree.
//!
//! ## ⚠ Why the engine is cached and why that is not a leak
//!
//! ⛔ **`SynthEngine::new` is ~0.54 s and megabytes of wavetables** — `lib.rs`
//! measured it and `pack.rs` keeps one for the same reason. Building one per
//! audition would make browsing the library unusable, so the first preview pays
//! for it and every later one is a patch swap and a render.
//!
//! ⚠ **Editor thread only.** Nothing here is reachable from `process`: the
//! render happens where the bridge call lands, and what crosses to the audio
//! thread is a finished buffer through the handoff `Preview::load` already owns.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};

use synth::SynthEngine;

use super::presets::PresetId;

// Freally Flipcopy's note renderer (`shared-v3`), a pure addition: see its module.
mod notes;
pub use notes::{
    lane_for_gm, preset_seed, ControlEvent, NoteEvent, NoteRenderer, RenderedNotes, Toner,
};

/// The engine every audition is rendered through.
///
/// ⚠ **A `Mutex<Option<..>>` behind a `OnceLock`**, which is the shape
/// `collab::link` already uses in this crate: built on first use, reused after,
/// and never touched by two threads at once.
fn engine() -> &'static Mutex<Option<SynthEngine>> {
    static ENGINE: OnceLock<Mutex<Option<SynthEngine>>> = OnceLock::new();
    ENGINE.get_or_init(|| Mutex::new(None))
}

/// How many rendered auditions are kept.
///
/// ⛔⛔ **Mike, 2026-08-31, comparing this to Freally Wavelyne:** *"can you ensure
/// my project does this for the actual pre-baked .wav file so that the rendered
/// clip is an actual .wav file that loads as fast as possible."* Wavelyne bakes its
/// clips at build time and reads them back at 0.19 ms.
///
/// ⛔ **This library cannot be baked, and the number is why.** 248 instruments ×
/// 69 genres × 24 variations is **410,688** addressable presets; at four seconds
/// of 22 kHz 16-bit mono that is **61 GB**, and at the 48 kHz float the player
/// actually reads, 266 GB. Wavelyne bakes a few hundred presets. So the clip is
/// rendered once and *then* behaves like a baked one: measured at 23.79 ms mean
/// and 42.5 ms worst to render, against ~0.1 ms to hand back a held copy.
///
/// ⚠ **Thirty-two, which is about 24 MB.** A four-second mono clip at 48 kHz is
/// 750 KB, and this is the *whole* budget the feature is allowed. Arrowing up and
/// down a list revisits the same handful of rows, so a small cache catches almost
/// every repeat; a large one would buy nothing and cost a plugin's memory.
const KEEP: usize = 32;

/// Auditions already rendered, oldest first for eviction.
struct Cache {
    /// The rate everything held was rendered at. A device change empties it —
    /// the alternative is a cache keyed by a float, and a clip at the wrong rate
    /// plays sharp or flat.
    rate: f32,
    held: HashMap<PresetId, Arc<Vec<f32>>>,
    order: VecDeque<PresetId>,
}

fn cache() -> &'static Mutex<Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(Cache {
            rate: 0.0,
            held: HashMap::new(),
            order: VecDeque::new(),
        })
    })
}

/// What a preview is levelled to.
///
/// ⛔⛔ **LOUDNESS, NOT PEAK, AND THE PADS ARE WHY.** Matching peaks looked
/// right and left `Trap Dark Pad 22` measuring an RMS of **0.028** against `Trap
/// Dark Pad 01`'s **0.265** — nineteen decibels quieter in the body with both
/// meters reading 0.700, because one transient sets a peak and a pad's sustain
/// does not. Mike heard those as the same defect as the rectified basses, and
/// from the listener's side they are: a sound you cannot hear.
///
/// ⚠ **The peak ceiling stays, as a limit rather than a target.** `Trap Growl
/// Bass 04` renders at 1.190 — past full scale — so levelling that up on RMS
/// alone would clip it. Loudness sets the gain and the ceiling takes it back.
///
/// ⚠ **The lift is bounded**, or a preset that is nearly silent for a *reason*
/// would come back as a wall of amplified noise. Twelve times is about 21 dB —
/// enough for a whisper, not enough to invent a sound.
const AUDITION_RMS: f32 = 0.16;
const AUDITION_CEILING: f32 = 0.9;
const MAX_AUDITION_LIFT: f32 = 12.0;

/// The amplitude the ceiling is measured against — the 99th percentile, not the
/// maximum.
///
/// ⛔⛔ **THE TRUE PEAK HELD EVERY PLUCKED STRING DOWN.** A muted guitar's
/// transient is twenty-five times its body, so `ceiling / peak` limited the gain
/// long before the body reached a useful level: 219 muted-guitar presets, plus
/// guitars, ukuleles, mandolins and banjos, previewed at an RMS of 0.035–0.040
/// against a 0.16 target. `Trap Dark Pad 22` was held down by exactly the same
/// arithmetic, which is why levelling on loudness alone did not fix what Mike
/// reported.
///
/// ▶ Measuring the ceiling against the 99th percentile lets the body come up and
/// leaves the top 1% — the attack — to be limited instead. That is what a
/// normaliser does, and the alternative is choosing between an inaudible pad and
/// a clipped one.
const AUDITION_PERCENTILE: f32 = 0.99;

/// The magnitude below which `fraction` of the samples sit.
///
/// ⚠ **A histogram rather than a sort.** This runs per preset, and the variety
/// gate mirrors it across 410,688 of them; sorting a 200,000-sample buffer each
/// time would put minutes on a sweep for a number two decimal places wide.
///
/// ⚠ **`pub` rather than `pub(crate)` since the library became its own crate**
/// (FMM-X01). `plugin/src/synth/bench.rs`'s variety sweep measures with exactly
/// this function, and a second percentile written beside it would be a sweep
/// grading instruments by a different ruler than the one that levels them.
pub fn magnitude_at(samples: &[f32], fraction: f32) -> f32 {
    const BUCKETS: usize = 512;
    let peak = synth::peak(samples);
    if peak <= 1e-9 {
        return 0.0;
    }
    let mut hist = [0usize; BUCKETS];
    for sample in samples {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let bucket = ((sample.abs() / peak) * (BUCKETS - 1) as f32) as usize;
        hist[bucket.min(BUCKETS - 1)] += 1;
    }
    #[allow(clippy::cast_precision_loss)]
    let wanted = (samples.len() as f32 * fraction) as usize;
    let mut seen = 0usize;
    for (at, count) in hist.iter().enumerate() {
        seen += count;
        if seen >= wanted {
            #[allow(clippy::cast_precision_loss)]
            return peak * (at as f32 + 1.0) / BUCKETS as f32;
        }
    }
    peak
}

/// How long the audition holds the key down, and how long it listens after.
///
/// ⛔⛔ **Mike, 2026-08-31:** *"how come the 'Trap Acoustic Piano', the 'Trap
/// Clavinet', along with almost every other instrument in their respective genres
/// plays almost the same exact type of audio clip … and just barely change from
/// one instrument to the next?"*
///
/// ▶ **They were different patches on different engines** — a probe confirmed
/// `AcousticPiano` reaches `Piano(GrandPiano)`, `Clavinet` reaches
/// `Piano(Clavinet)`, `ChurchOrgan` reaches `Reed`, `Violin` reaches `Bowed`. What
/// they shared was the **shape**: `pack`'s one-shot is a 0.6 s gate and a 1.4 s
/// tail, so every one of the 248 came back as a sub-second blip at the same pitch
/// and roughly the same peak. Half a second is long enough to hear a marimba and
/// nowhere near long enough to hear an organ, a violin or a pad — the three
/// families whose whole character *is* what happens after the attack.
///
/// ⚠ **A struck instrument pays nothing for the longer gate.** It decays on its
/// own and `trim_tail` cuts it at the silence floor, so a piano stays a piano
/// note and the organ finally sustains.
///
/// ⚠ **Deliberately not `pack`'s constants.** Those size a one-shot for a
/// sampler, where a producer wants the file tight; this is a preview a producer
/// is judging an instrument by, and the two wants are different.
///
/// How long the audition holds the note, and how long it lets the tail run.
///
/// ⛔ **`pub` so a gate can measure what a producer will actually hear.**
/// `pack.rs`'s quiet check predicts this function's output and used its own, much
/// shorter, render — 1.25 s against these 4.0 s — so it judged every pad whose attack
/// outlasted 0.35 s partway up its own swell and called it inaudible. A number that
/// two places must agree on belongs to the one that owns the behaviour.
pub const AUDITION_GATE_SECS: f32 = 1.5;
/// See [`AUDITION_GATE_SECS`].
pub const AUDITION_TAIL_SECS: f32 = 2.5;
/// The tail of a piano that rings a released note out
/// (`synth::piano::PianoParams::repedal`).
///
/// ⛔ Mike, 2026-10-12, of a recorded grand ringing for seconds: *"it should
/// play the entire waveform"*. VCSL's grands (CC0; `synth`'s
/// `tests/reference_piano.rs`) ring **13 s** at middle C before they are 60 dB
/// down, and are 29 dB down at 4 s. At [`AUDITION_TAIL_SECS`] the preview — and
/// the one-shot dragged out of it — stopped at four seconds with the note
/// still 24 dB up. `slot::trim_tail` ends it where it falls under the floor.
pub const RING_OUT_TAIL_SECS: f32 = 6.5;

/// One instrument, at the note it sounds most like itself on, as mono samples.
///
/// `None` when the patch renders near-silence, which is the pack's own
/// judgement and the same one a pack slot gets.
///
/// ⚠ **Mono, because that is what the plugin's `preview::Preview` plays.** It reads
/// one sample per frame and broadcasts across the device's channels; handing it
/// an interleaved stereo buffer would play the audition at half speed, an octave
/// down — the same class of bug its own resampling note describes.
pub fn render(id: PresetId, sample_rate: f32) -> Option<Vec<f32>> {
    // ⚠ **The cache is consulted and released before the engine is locked**, so
    // a hit never waits behind a render that is already running.
    {
        let mut cache = cache().lock().ok()?;
        if (cache.rate - sample_rate).abs() > f32::EPSILON {
            cache.rate = sample_rate;
            cache.held.clear();
            cache.order.clear();
        } else if let Some(clip) = cache.held.get(&id) {
            return Some(clip.as_ref().clone());
        }
    }

    let mut held = engine().lock().ok()?;
    let engine = match held.as_mut() {
        Some(engine) => {
            // ⚠ The device can change under a standalone; a cached engine at the
            // wrong rate would render every audition sharp or flat.
            if (engine.sample_rate() - sample_rate).abs() > f32::EPSILON {
                engine.set_sample_rate(sample_rate);
            }
            engine
        }
        None => held.insert(SynthEngine::new(sample_rate)),
    };

    // ⚠ The flag alone (Q14): a Pizzicato piano is a harp, and the build lifts
    // its pedal as it does every short articulation's (`PresetId::build_with`).
    let rings_out = id.build().model.piano.repedal;
    let tail = if rings_out {
        RING_OUT_TAIL_SECS
    } else {
        AUDITION_TAIL_SECS
    };
    let slot = crate::slot::render_slot_held(engine, id, AUDITION_GATE_SECS, tail)?;
    // ⚠ `render_slot` answers interleaved stereo, trimmed and faded; the
    // audition wants the same audio in the one channel the player reads.
    let mono: Vec<f32> = slot
        .samples
        .chunks_exact(2)
        .map(|pair| (pair[0] + pair[1]) * 0.5)
        .collect();
    // ⚠ **The engine lock is dropped before the cache is taken.** Two locks held
    // at once is how an ordering bug becomes a deadlock, and neither needs the
    // other.
    drop(held);

    // ⛔⛔ **The preview is levelled, and the pack file is not.** Mike, 2026-09-01:
    // *"they barely make any sound."* The five he named were DC and are fixed at
    // the source, but browsing 248 instruments also means meeting a shaker
    // straight after a saw lead — a genuine 30 dB apart — and reaching for the
    // gain slider between rows is not auditioning.
    //
    // ⚠ **Here and not in `slot::render_slot_held`**, deliberately. A rendered
    // pack file must keep the instrument's own level, and the variety gates
    // measure that same untouched render — levelling there would flatten the very
    // differences they exist to check.
    //
    // ⛔ **Both directions.** The first cut only lifted the quiet ones, and
    // `Trap Growl Bass 04` renders at a peak of **1.190** — 1.5 dB past full
    // scale, which clips in the player and reads as a crackle on the attack. A
    // preview that can only get louder is half a normaliser.
    let mut mono = mono;
    // ⛔ **A ring-out is levelled on the note while it is held.** Its quiet
    // six-second tail pulled the whole clip's loudness down, and the lift that
    // made up for it put ~1,600 samples of the grand's strike in the clamp,
    // 6 dB louder than before it rang out (2026-10-12).
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let held = if rings_out {
        &mono[..((AUDITION_GATE_SECS * sample_rate) as usize).min(mono.len())]
    } else {
        &mono[..]
    };
    let rms = synth::rms(held);
    let loud = magnitude_at(held, AUDITION_PERCENTILE);
    if rms > 1e-6 && loud > 1e-6 {
        // Loudness sets it, the 99th percentile limits it, the lift is capped.
        let wanted = (AUDITION_RMS / rms).min(MAX_AUDITION_LIFT);
        let scale = wanted.min(AUDITION_CEILING / loud);
        for sample in &mut mono {
            // ⚠ **Clamped, because the top 1% is now allowed past the ceiling.**
            // A brief transient held at full scale is what a limiter does; the
            // alternative is letting one attack decide the level of everything
            // behind it.
            *sample = (*sample * scale).clamp(-1.0, 1.0);
        }
    }

    let clip = Arc::new(mono);
    keep(id, sample_rate, &clip);
    Some(clip.as_ref().clone())
}

/// Hold a clip rendered at `rate`, evicting the oldest past [`KEEP`].
///
/// ⛔ **Only while the cache still holds that rate** (found by the RC mark,
/// 2026-11-12): the render runs outside the lock, and a caller at another rate
/// may have emptied the cache for its own meanwhile.
fn keep(id: PresetId, rate: f32, clip: &Arc<Vec<f32>>) {
    if let Ok(mut cache) = cache().lock() {
        if (cache.rate - rate).abs() > f32::EPSILON {
            return;
        }
        if cache.held.insert(id, Arc::clone(clip)).is_none() {
            cache.order.push_back(id);
            while cache.order.len() > KEEP {
                if let Some(oldest) = cache.order.pop_front() {
                    cache.held.remove(&oldest);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::presets::taxonomy::{Genre, Instrument};
    use super::*;

    /// ⚠ **A tuning probe: it prints, it asserts nothing.**
    ///
    /// ⛔ **`#[ignore]`, like every other `zz_*` in the tree.** It builds four
    /// `SynthEngine`s at ~0.54 s each, so left un-ignored it put roughly two
    /// seconds on every `cargo test` in the workspace to measure something no
    /// gate reads. Run it deliberately:
    /// `cargo test -p freally-midi-master-plugin --lib zz_probe_attack2 -- --ignored --nocapture`
    #[test]
    #[ignore = "a tuning probe: prints, asserts nothing"]
    fn zz_probe_attack2() {
        use super::super::presets::taxonomy::Instrument as I;
        fn hf_rms(w: &[f32], rate: f32) -> f32 {
            let k = 1.0 / (1.0 + std::f32::consts::TAU * 1500.0 / rate);
            let (mut px, mut py) = (0.0f32, 0.0f32);
            let mut acc = 0.0f32;
            for &x in w {
                py = k * (py + x - px);
                px = x;
                acc += py * py;
            }
            (acc / w.len().max(1) as f32).sqrt()
        }
        for inst in [
            I::GrandPiano,
            I::AcousticPiano,
            I::UprightPiano,
            I::ElectricPiano,
        ] {
            let id = PresetId::new(inst, Genre::Jazz, 0);
            let patch = id.build();
            let mut engine = synth::SynthEngine::new(48_000.0);
            let slot = crate::slot::render_slot_held(&mut engine, id, 1.5, 2.5).unwrap();
            let raw: Vec<f32> = slot
                .samples
                .chunks_exact(2)
                .map(|p| (p[0] + p[1]) * 0.5)
                .collect();
            let rms =
                |w: &[f32]| (w.iter().map(|s| s * s).sum::<f32>() / w.len().max(1) as f32).sqrt();
            let w = 960;
            let head = rms(&raw[..w.min(raw.len())]);
            let mid = rms(&raw[4800.min(raw.len())..(4800 + w).min(raw.len())]);
            let hhead = hf_rms(&raw[..w.min(raw.len())], 48_000.0);
            let hmid = hf_rms(
                &raw[4800.min(raw.len())..(4800 + w).min(raw.len())],
                48_000.0,
            );
            println!(
                "PROBE {inst:?}: prompt={:.2} hammer={:.2} | level 20ms/100ms={:.2}x | HF 20ms/100ms={:.2}x",
                patch.model.piano.prompt_decay, patch.model.piano.hammer_noise,
                head / mid.max(1e-9), hhead / hmid.max(1e-9)
            );
        }
    }

    /// ⛔⛔ **A sustaining instrument has to actually sustain** — Mike,
    /// 2026-08-31: *"almost every other instrument in their respective genres
    /// plays almost the same exact type of audio clip."* Under `pack`'s one-shot
    /// shape every audition was a sub-second blip, which is the one thing a
    /// church organ and a marimba genuinely have in common.
    #[test]
    fn an_organ_auditions_for_longer_than_a_struck_bar() {
        let organ = render(
            PresetId::new(Instrument::ChurchOrgan, Genre::Trap, 0),
            48_000.0,
        )
        .expect("an organ makes a sound");
        let marimba = render(PresetId::new(Instrument::Marimba, Genre::Trap, 0), 48_000.0)
            .expect("a marimba makes a sound");

        let secs = |v: &Vec<f32>| v.len() as f32 / 48_000.0;
        // ⚠ **Held, not merely longer than the old gate.** An organ under a
        // 0.6 s gate came back at 0.96 s; the point of the change is that it now
        // runs past anything a struck bar can do on its own.
        assert!(
            secs(&organ) > 1.5,
            "the organ auditioned for {} s",
            secs(&organ)
        );
        // ⚠ **Sustained against decayed, not longer against shorter.** This
        // asked that the organ's audition outlast the marimba's; since the
        // marimba was measured again on VCSL (2026-12-05, `synth::modal`'s
        // `for_kind`) it rings as a real one does, 20 dB down only after
        // 1.2 s, and its ring-out passes an organ released at the gate. What
        // the owner's complaint was about is the shape: at one second the
        // organ is still playing at its opening level and the bar is not.
        let level = |v: &Vec<f32>, from: f32, to: f32| {
            let (a, b) = ((from * 48_000.0) as usize, (to * 48_000.0) as usize);
            let w = &v[a.min(v.len())..b.min(v.len())];
            (w.iter().map(|x| x * x).sum::<f32>() / w.len().max(1) as f32).sqrt()
        };
        let held =
            |v: &Vec<f32>| 20.0 * (level(v, 0.9, 1.1) / level(v, 0.0, 0.1).max(1e-9)).log10();
        assert!(
            held(&organ) > -6.0,
            "the organ fell {:.1} dB by one second",
            held(&organ)
        );
        assert!(
            held(&marimba) < held(&organ) - 12.0,
            "the marimba ({:.1} dB at one second) sustained like the organ ({:.1} dB)",
            held(&marimba),
            held(&organ)
        );
    }

    /// ⛔⛔ **A second audition of the same preset must not render again** —
    /// Mike, 2026-08-31, holding this against Wavelyne's baked clips at 0.19 ms.
    /// This library is 410,688 presets and cannot be baked (61 GB at 22 kHz
    /// mono), so a clip is rendered once and then behaves like a baked one.
    ///
    /// ⛔ **Proved by a sentinel, not by a stopwatch.** The first cut of this
    /// asserted the repeat took under 5 ms; it passed alone and failed inside a
    /// full `cargo test --workspace`, where a debug binary under load can spend
    /// that long on a 750 KB clone. A timing assertion measures the machine.
    /// Putting audio in the cache that no engine could ever produce and getting
    /// it back measures the code.
    #[test]
    fn a_second_audition_of_one_preset_is_handed_back_rather_than_rendered() {
        // ⚠ A preset of its own, because the tests in this binary run in
        // parallel and share one cache.
        let id = PresetId::new(Instrument::Kalimba, Genre::Metal, 7);
        let sentinel: Vec<f32> = (0..64).map(|n| (n as f32 / 64.0) - 0.5).collect();

        {
            let mut cache = cache().lock().expect("the cache");
            cache.rate = 48_000.0;
            cache.held.insert(id, Arc::new(sentinel.clone()));
            cache.order.push_back(id);
        }

        assert_eq!(
            render(id, 48_000.0).expect("the cached clip"),
            sentinel,
            "the cache was not consulted, so every audition renders again"
        );
    }

    /// ⚠ **And a real render lands in it**, or the sentinel above would be
    /// proving a cache nothing ever fills.
    #[test]
    fn a_rendered_audition_is_kept() {
        let id = PresetId::new(Instrument::Ocarina, Genre::Jazz, 5);
        let first = render(id, 48_000.0).expect("an ocarina makes a sound");
        let held = cache()
            .lock()
            .expect("the cache")
            .held
            .get(&id)
            .map(|clip| clip.as_ref().clone());
        assert_eq!(held.as_ref(), Some(&first), "the render was not kept");
    }

    /// ⛔ **A clip is held only at the rate the cache holds** (found by the RC
    /// mark, 2026-11-12). The rate was checked before the render and not when
    /// the clip was put away, so a render another caller's new rate overtook
    /// was kept under that rate — and played sharp or flat from then on.
    #[test]
    fn a_clip_rendered_at_a_rate_the_cache_has_left_is_not_kept() {
        // ⚠ A preset of its own, and the rate every test here uses.
        let id = PresetId::new(Instrument::Harp, Genre::Metal, 11);
        cache().lock().expect("the cache").rate = 48_000.0;
        keep(id, 44_100.0, &Arc::new(vec![0.25; 64]));
        assert!(
            !cache().lock().expect("the cache").held.contains_key(&id),
            "a 44.1 kHz clip was kept in the 48 kHz cache"
        );
    }

    /// ⛔⛔ **THE WHOLE CHAIN, ONCE.** A patch is built, an engine renders it at
    /// the instrument's own note, and what comes back is mono audio the preview
    /// player can read. Every earlier piece of this had a test and the join had
    /// none, which is exactly how it sat unbuilt.
    ///
    /// ⚠ **One instrument, deliberately.** Building the engine is ~0.54 s; a
    /// sweep would put minutes on every `cargo test` for a fact one render
    /// establishes.
    #[test]
    fn an_instrument_renders_to_something_audible() {
        let id = PresetId::new(Instrument::GrandPiano, Genre::Jazz, 0);
        let samples = render(id, 48_000.0).expect("a grand piano makes a sound");

        assert!(!samples.is_empty(), "the audition is empty");
        assert!(
            samples.iter().all(|s| s.is_finite()),
            "the audition holds a NaN or an infinity"
        );
        let peak = samples.iter().fold(0.0f32, |worst, s| worst.max(s.abs()));
        assert!(peak > 0.01, "the audition is silent (peak {peak})");
        assert!(peak <= 1.0, "the audition clips (peak {peak})");
    }

    /// ⚠ **Mono**, which is what `Preview` reads. A stereo buffer here would
    /// play the audition an octave down at half speed.
    #[test]
    fn the_audition_is_as_long_as_the_note_it_rendered() {
        let id = PresetId::new(Instrument::Bell, Genre::Trap, 0);
        let samples = render(id, 48_000.0).expect("a bell makes a sound");
        let seconds = samples.len() as f32 / 48_000.0;
        // The audition's own gate and tail are 1.5 + 2.5, and the tail is
        // trimmed where it falls silent — so anything from a fraction of a
        // second to the full four is right, and twice that is stereo.
        assert!(
            (0.05..=4.1).contains(&seconds),
            "a bell auditioned for {seconds} seconds"
        );
    }
}
