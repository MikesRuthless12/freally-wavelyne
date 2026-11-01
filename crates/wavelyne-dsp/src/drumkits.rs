//! ⛔⛔ **THE DRUM MACHINE'S OWN KITS, RENDERED ONCE** — TASK-380 (Freally
//! Handscore's FR-145, and its drum section's decision 4).
//!
//! **Sub**, **Floor**, **Neon** and **Wire**: Handscore's four electronic kits,
//! each synthesized from its written recipe by `wavelyne-drumsynth`
//! (`tools/drumsynth/kits/*.toml`) — oscillators, noise, modal resonators,
//! envelopes, filters and waveshaping, the same bytes on every machine. ⛔ No
//! sample pack, no recording and no AI model; `ATTRIBUTION.md` says so.
//!
//! - **Rendered, not shipped**: a kit is rendered the first time a machine
//!   needs it, off the audio thread, and kept for the whole process — every
//!   machine in every project shares one. ⚠ Measured in TASK-380 Part A: about
//!   0.8 s on one thread, and about 30 MB of `f32` a kit.
//! - ⛔ **Never freed while the process runs**: a voice on the audio thread
//!   holds an `Arc` of the sample it plays, and the cache holding another means
//!   a voice letting go of one never frees memory there.
//! - **Every sound** has three velocity layers — louder AND brighter (the Floor
//!   snare's centroid 2.4 kHz soft, 4.9 kHz hard) — and two takes of each,
//!   played in turn (their difference is −0.1 dB against the hit, so a roll is
//!   never one sound repeated).
//!
//! ▶ The acoustic **Studio** kit is the drummer's (TASK-376), heard from three
//! microphones; the machine plays the electronic four, as Handscore's did. And
//! Freally MIDI Master's eleven drum packs stay what they were — files, one
//! take each, in the browser and the one-shots panel — because they are a
//! genre library and these are a kit (measured side by side in Part A).
//!
//! ## ⛔ At the session's rate — R2-1 (TASK-387)
//!
//! A kit is rendered at 48 kHz, so in a 44.1 kHz session every hit of it was
//! read at 1.088 through the read head's kernel: a busy groove took 3,521 µs
//! of a 2,902 µs block where at 48 kHz it took 84. [`kit_at`] answers a kit
//! whose every take is ALSO kept at the session's rate ([`Sound::native`]),
//! resampled once, off the audio thread, and cached by rate beside the
//! render — so an untransposed hit is read natively at any rate, and a
//! transposed one still reads the render once, at its one combined ratio.

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use crate::sample::{self, SampleData};

/// The kits, in the order a machine's state names them.
pub const KITS: [&str; 4] = ["sub", "floor", "neon", "wire"];
/// The velocity layers a sound has.
pub const LAYERS: usize = wavelyne_drumsynth::LAYERS;
/// The takes each layer has.
pub const ROBINS: usize = wavelyne_drumsynth::ROBINS;

/// One sound of a kit.
#[derive(Debug)]
pub struct Sound {
    /// Its id in its kit (`kick`, `hat_open`, …).
    pub id: &'static str,
    /// ⛔ **Its choke group**, 0 for none — the hats are 1, as a real pair is.
    pub choke: u8,
    /// Its renders, `[layer][take]`, soft to hard, at the kit's own 48 kHz —
    /// what a TRANSPOSED hit reads, at its one combined ratio.
    pub takes: [[Arc<SampleData>; ROBINS]; LAYERS],
    /// ⛔ **The same renders at the session's rate** ([`kit_at`]) — what an
    /// untransposed hit reads, on the read head's native road. ⚠ At 48 kHz
    /// these ARE [`Self::takes`], the same `Arc`s.
    pub native: [[Arc<SampleData>; ROBINS]; LAYERS],
}

/// One kit: its sounds, and which plays each General MIDI note.
#[derive(Debug)]
pub struct Kit {
    /// Its id.
    pub id: &'static str,
    /// Its sounds, in its recipe's order.
    pub sounds: Vec<Sound>,
    /// The sound each note plays, by index into `sounds`.
    pub by_note: [Option<u8>; 128],
}

impl Kit {
    /// The sound `note` plays, if the kit has one.
    #[must_use]
    pub fn sound_for(&self, note: u8) -> Option<&Sound> {
        let index = self.by_note.get(usize::from(note)).copied().flatten()?;
        self.sounds.get(usize::from(index))
    }

    /// A sound by its id, with its index.
    #[must_use]
    pub fn sound(&self, id: &str) -> Option<(u8, &Sound)> {
        let index = self.sounds.iter().position(|sound| sound.id == id)?;
        Some((u8::try_from(index).ok()?, &self.sounds[index]))
    }
}

/// ⛔ **A hit's velocity (0–1) as MIDI's 1–127** — what a layer's velocity
/// range and [`layer_of`] are written in. ⚠ Never 0: a hit is a hit.
///
/// ⛔ **A velocity that is not a number is the softest hit** — R2-8
/// (TASK-387). A NaN came through both clamps as NaN and cast to 0, and
/// [`layer_of`] took one from it: an overflow, a panic on the audio thread.
#[must_use]
pub fn midi_velocity(velocity: f32) -> u8 {
    if !velocity.is_finite() {
        return 1;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let midi = (velocity.clamp(0.0, 1.0) * 127.0).round().clamp(1.0, 127.0) as u8;
    midi
}

/// ⛔ **The velocity layer a hit at `velocity` (0–1) plays** — Handscore's
/// split of 1–127 into thirds.
#[must_use]
pub fn layer_of(velocity: f32) -> usize {
    (usize::from(midi_velocity(velocity)) - 1) * LAYERS / 127
}

/// The index of the kit called `id`.
#[must_use]
pub fn index_of(id: &str) -> Option<usize> {
    KITS.iter().position(|kit| *kit == id)
}

/// ⛔ **Whether kit `kit` (one of [`KITS`]) has a sound called `sound`** —
/// from its recipe, without rendering a sound.
#[must_use]
pub fn has_sound(kit: &str, sound: &str) -> bool {
    index_of(kit).is_some()
        && wavelyne_drumsynth::kit(kit).is_some_and(|info| info.sound(sound).is_some())
}

/// ⛔ **What kit `id` has, from its recipe, without rendering a sound**: each
/// sound's id, the General MIDI notes it plays and its choke group (0 for
/// none). Empty for a kit that is not one of [`KITS`] — the acoustic Studio kit
/// is the drummer's.
#[must_use]
pub fn sounds_of(id: &str) -> Vec<(&'static str, &'static [u8], u8)> {
    if index_of(id).is_none() {
        return Vec::new();
    }
    wavelyne_drumsynth::kit(id).map_or_else(Vec::new, |info| {
        info.sounds
            .iter()
            .map(|sound| {
                (
                    sound.id.as_str(),
                    sound.notes.as_slice(),
                    sound.choke.unwrap_or(0),
                )
            })
            .collect()
    })
}

/// ⛔ **Kit `index` (of [`KITS`]), rendered the first time it is asked for.**
///
/// ⚠ **Never the audio thread**: the first call renders for most of a second.
/// Two callers asking at once wait for one render rather than making two.
#[must_use]
pub fn kit(index: usize) -> Option<Arc<Kit>> {
    static CACHE: [OnceLock<Option<Arc<Kit>>>; KITS.len()] =
        [const { OnceLock::new() }; KITS.len()];
    let id = *KITS.get(index)?;
    CACHE
        .get(index)?
        .get_or_init(|| render(id).map(Arc::new))
        .clone()
}

/// ⛔⛔ **Kit `index` for a session at `rate`** — R2-1 (TASK-387): its renders
/// as [`kit`] holds them, and each take also at `rate` ([`Sound::native`]).
///
/// ⚠ **Never the audio thread**: the first call at a rate resamples the whole
/// kit (on every core the machine has: 0.16–0.27 s a kit at 44.1 kHz,
/// measured, against 0.6–1.0 s to render one), and it renders it too if
/// nothing has. ⛔ Cached by rate and **never freed while the process runs**,
/// for the same reason as the render: a voice on the audio thread holds an
/// `Arc` of what it plays, and the cache holding another means letting go of
/// one never frees there. A session runs at one rate, so that is one copy a
/// kit — two after a change of device. ⚠ Two callers at once wait for one
/// resample. At 48 kHz, or at a rate that is not one, it is [`kit`] itself.
#[must_use]
pub fn kit_at(index: usize, rate: f64) -> Option<Arc<Kit>> {
    /// The kits resampled so far: which, at what rate (its bits), and it.
    static AT_RATE: Mutex<Vec<(usize, u64, Arc<Kit>)>> = Mutex::new(Vec::new());
    let own = kit(index)?;
    #[allow(clippy::float_cmp)]
    if !(rate.is_finite() && rate > 0.0) || rate == f64::from(wavelyne_drumsynth::RATE) {
        return Some(own);
    }
    let mut cache = AT_RATE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, _, found)) = cache
        .iter()
        .find(|(at, bits, _)| *at == index && *bits == rate.to_bits())
    {
        return Some(Arc::clone(found));
    }
    let resampled = Arc::new(at(&own, rate));
    cache.push((index, rate.to_bits(), Arc::clone(&resampled)));
    Some(resampled)
}

/// `kit` with every take also at `rate`, the takes resampled in parallel.
fn at(kit: &Kit, rate: f64) -> Kit {
    let work: Vec<&Arc<SampleData>> = kit
        .sounds
        .iter()
        .flat_map(|sound| sound.takes.iter().flatten())
        .collect();
    let jobs = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    // ⚠ `each` wants at least one item: a kit with no sounds has none to do.
    let mut resampled = if work.is_empty() {
        Vec::new()
    } else {
        wavelyne_drumsynth::each(&work, jobs, |take| sample::at_rate(take, rate))
    }
    .into_iter();
    let mut next = || {
        resampled
            .next()
            .unwrap_or_else(|| Arc::new(SampleData::silent(0, rate)))
    };
    let sounds = kit
        .sounds
        .iter()
        .map(|sound| Sound {
            id: sound.id,
            choke: sound.choke,
            takes: sound.takes.clone(),
            // ⚠ In the order `work` walked them: layer by layer, take by take.
            native: std::array::from_fn(|_| std::array::from_fn(|_| next())),
        })
        .collect();
    Kit {
        id: kit.id,
        sounds,
        by_note: kit.by_note,
    }
}

/// Every sound of kit `id`, every layer and take.
fn render(id: &'static str) -> Option<Kit> {
    let info = wavelyne_drumsynth::kit(id)?;
    let rate = f64::from(wavelyne_drumsynth::RATE);
    let mut sounds = Vec::with_capacity(info.sounds.len());
    let mut by_note = [None; 128];
    for (index, sound) in info.sounds.iter().enumerate() {
        let take = |layer: usize, robin: usize| -> Option<Arc<SampleData>> {
            let render = wavelyne_drumsynth::render(
                id,
                &sound.id,
                layer,
                robin,
                wavelyne_drumsynth::Perspective::Close,
            )?;
            let mut channels = render.channels.into_iter();
            let left = channels.next()?;
            // ⚠ A mono sound in both lanes, as every arena here is.
            let right = channels.next().unwrap_or_else(|| left.clone());
            Some(Arc::new(SampleData::from_lanes(left, right, rate)))
        };
        let takes = [
            [take(0, 0)?, take(0, 1)?],
            [take(1, 0)?, take(1, 1)?],
            [take(2, 0)?, take(2, 1)?],
        ];
        let at = u8::try_from(index).ok()?;
        for &note in &sound.notes {
            if let Some(slot) = by_note.get_mut(usize::from(note)) {
                // ⚠ The first sound a recipe names for a note is the note's.
                slot.get_or_insert(at);
            }
        }
        sounds.push(Sound {
            id: sound.id.as_str(),
            choke: sound.choke.unwrap_or(0),
            // ⚠ At the kit's own rate the native road IS the render.
            native: takes.clone(),
            takes,
        });
    }
    Some(Kit {
        id,
        sounds,
        by_note,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_velocity_picks_its_layer_as_handscore_did() {
        // ⚠ 1–42 soft, 43–85 medium, 86–127 hard: `(v − 1) · 3 / 127`.
        assert_eq!(layer_of(1.0 / 127.0), 0);
        assert_eq!(layer_of(42.0 / 127.0), 0);
        assert_eq!(layer_of(64.0 / 127.0), 1);
        assert_eq!(layer_of(1.0), LAYERS - 1);
        assert_eq!(layer_of(0.0), 0, "a zero velocity is the softest hit");
    }

    #[test]
    fn a_velocity_that_is_not_a_number_is_the_softest_hit() {
        // ⛔ R2-8 (TASK-387): `NaN` survived the clamps as 0, and `layer_of`
        // took one from it — an overflow, a panic on the thread.
        assert_eq!(midi_velocity(f32::NAN), 1);
        assert_eq!(layer_of(f32::NAN), 0);
        assert_eq!(layer_of(f32::INFINITY), 0);
        assert_eq!(layer_of(f32::NEG_INFINITY), 0);
    }

    #[test]
    fn a_kit_at_another_rate_is_resampled_once_and_shared() {
        // ⛔ R2-1 (TASK-387): the takes at the session's rate, made once a
        // rate and shared; the renders themselves are the 48 kHz kit's own,
        // and at 48 kHz the kit is the kit.
        let own = kit(2).expect("Neon");
        assert!(Arc::ptr_eq(&kit_at(2, 48_000.0).expect("Neon"), &own));
        let first = kit_at(2, 44_100.0).expect("Neon at 44.1");
        let again = kit_at(2, 44_100.0).expect("Neon at 44.1 again");
        assert!(Arc::ptr_eq(&first, &again), "resampled twice");
        assert_eq!(first.by_note, own.by_note);
        for (sound, mine) in first.sounds.iter().zip(&own.sounds) {
            assert_eq!((sound.id, sound.choke), (mine.id, mine.choke));
            for (layer, takes) in sound.native.iter().enumerate() {
                for (robin, native) in takes.iter().enumerate() {
                    assert!(Arc::ptr_eq(
                        &sound.takes[layer][robin],
                        &mine.takes[layer][robin]
                    ));
                    assert!(
                        (native.source_rate() - 44_100.0).abs() < f64::EPSILON,
                        "{} {layer} {robin}",
                        sound.id
                    );
                    assert!(native.frames() > 0);
                }
            }
        }
    }

    #[test]
    fn a_kit_is_rendered_once_and_shared() {
        let first = kit(0).expect("Sub");
        let again = kit(0).expect("Sub again");
        assert!(Arc::ptr_eq(&first, &again), "rendered twice");
        assert_eq!(first.id, "sub");
        let kick = first.sound_for(36).expect("a kick on C1");
        assert_eq!(kick.id, "kick");
        // ⚠ The hats choke each other, as a real pair does.
        for note in [42, 44, 46] {
            assert_eq!(first.sound_for(note).expect("a hat").choke, 1, "{note}");
        }
        assert_eq!(kick.choke, 0);
        assert!(kit(KITS.len()).is_none());
    }
}
