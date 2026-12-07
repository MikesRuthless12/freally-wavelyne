//! ⛔⛔ **`Wavelyne Ducker` — Freally Handscore's sidechain ducker, as a device
//! keyed by another track** (TASK-416, FR-124; Handscore's FR-176).
//!
//! ▶ A track turned down while another plays — the bass making room for the
//! kick, the music for the voice-over. The other track is the **key**: chosen
//! by name on the card's *Sidechain from* (the track's `InputRouting::key_from`,
//! stored as the track's id, so a rename keeps it), taken after its devices and
//! before its fader, and handed to this device by the render graph **levelled
//! with the signal it ducks** — whatever latency sits on either path.
//!
//! ## ⛔ The first stock device with a side-chain input
//!
//! [`StockDevice::takes_key`] answers `true` and [`StockDevice::process_keyed`]
//! is where the key arrives. ⚠ With no key — none chosen, or the one chosen is a
//! track that is gone — the graph calls [`StockDevice::process`], which hears a
//! silent key: a duck it was holding releases, and from then on the track
//! passes **bit for bit**. The card says the key is gone; the device simply
//! stops ducking.
//!
//! ## ⛔ Handscore's law, applied in `f64`
//!
//! The DSP is `wavelyne_studio::ducker` — its key high-pass, its detector, its
//! written law and its straight-line attack, hold and release. ⚠ It is run on
//! **the gain alone**: the studio's ducker is handed a block of ones and the key,
//! and what comes back is the gain it would apply, sample by sample — exactly 1
//! where nothing is ducked. The track's own `f64` lanes are multiplied by it,
//! so an unducked sample is never narrowed or touched at all, and a ducked one
//! is the studio's own product to the last bit of an `f32`.
//!
//! ## ⛔ Its presets, which are recipe lines
//!
//! - **Kick Pump** — 18 dB deep, 1 ms in, 120 ms back, a 40 Hz key high-pass:
//!   the bass out of the kick's way. `wavelyne:1:ducker:MTgsLTMwLDEsMTIwLDIwLDQw`
//! - **Gentle Duck** — 6 dB, 5 ms, 300 ms: room made without a pump.
//!   `wavelyne:1:ducker:NiwtMzUsNSwzMDAsNTAsNjA`
//! - **Voice Over** — 12 dB under a voice, 10 ms in, 200 ms held, 600 ms back,
//!   the key's rumble cut at 150 Hz. `wavelyne:1:ducker:MTIsLTQwLDEwLDYwMCwyMDAsMTUw`
//!
//! ## ⛔ Its face
//!
//! `GainReduction`: how far it is ducking now, the gain the DSP applied.

use wavelyne_studio::ducker::{Ducker, DuckerSettings};
use wavelyne_studio::Processor;

use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::Params;

/// The lanes are carried across in pieces this long, so a host block of any
/// size passes through scratch that never grows.
const PIECE: usize = 256;

/// `Wavelyne Ducker`'s control indices.
mod controls {
    /// How far it ducks, in decibels.
    pub(super) const DEPTH: usize = 0;
    /// The key's level where it starts, in dBFS.
    pub(super) const THRESHOLD: usize = 1;
    /// The time down, in milliseconds.
    pub(super) const ATTACK: usize = 2;
    /// The time back, in milliseconds.
    pub(super) const RELEASE: usize = 3;
    /// How long it holds once the key falls away, in milliseconds.
    pub(super) const HOLD: usize = 4;
    /// The key's high-pass, in hertz.
    pub(super) const KEY_HPF: usize = 5;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = KEY_HPF + 1;
}

/// ⛔ **The key's sample at `index`, narrowed** — silence past the key's end,
/// and silence for one that is not a number (425.2). ▶ The key's high-pass is
/// recursive: one NaN, an infinity or an `f64` past what an `f32` holds left
/// it NaN for the rest of the session, and the ducker never ducked again
/// until a transport stop — a broken sample in the key is one silent sample,
/// as a NaN is in Granular's ring (its R2-6). A finite key is untouched.
fn key_sample(lane: &[f64], index: usize) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let narrowed = lane.get(index).copied().unwrap_or(0.0) as f32;
    if narrowed.is_finite() {
        narrowed
    } else {
        0.0
    }
}

/// `Wavelyne Ducker`.
pub(crate) struct WavelyneDucker {
    /// Its controls.
    params: Params,
    /// ⛔ Handscore's ducker.
    core: Ducker,
    /// The gain, one piece at a time: the studio's ducker run on ones.
    gain_left: [f32; PIECE],
    /// The same for the right (the two are one gain; the studio runs a pair).
    gain_right: [f32; PIECE],
    /// The key, narrowed, one piece at a time.
    key_left: [f32; PIECE],
    /// The right side of it.
    key_right: [f32; PIECE],
}

impl WavelyneDucker {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            core: Ducker::new(48_000.0, 512),
            gain_left: [1.0; PIECE],
            gain_right: [1.0; PIECE],
            key_left: [0.0; PIECE],
            key_right: [0.0; PIECE],
        }
    }

    /// ⛔ **The controls, as the studio's ducker takes them.**
    fn settings(&self) -> DuckerSettings {
        #[allow(clippy::cast_possible_truncation)]
        let narrow = |index: usize| self.params.get(index) as f32;
        DuckerSettings {
            depth_db: narrow(controls::DEPTH),
            threshold_db: narrow(controls::THRESHOLD),
            attack_ms: narrow(controls::ATTACK),
            hold_ms: narrow(controls::HOLD),
            release_ms: narrow(controls::RELEASE),
            key_hp_hz: narrow(controls::KEY_HPF),
        }
    }

    /// ⛔ **One block, ducked by `key`** — or by a silent key when there is
    /// none. The audio thread: the pieces are the device's own arrays.
    fn duck(&mut self, block: &mut Block<'_>, key: Option<[&[f64]; CHANNELS]>) {
        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        let mut at = 0;
        while at < frames {
            let take = PIECE.min(frames - at);
            self.gain_left[..take].fill(1.0);
            self.gain_right[..take].fill(1.0);
            match key {
                Some([key_left, key_right]) => {
                    for index in 0..take {
                        // ⚠ A key shorter than the block is silence past its end.
                        self.key_left[index] = key_sample(key_left, at + index);
                        self.key_right[index] = key_sample(key_right, at + index);
                    }
                    self.core.process_keyed(
                        &mut self.gain_left[..take],
                        &mut self.gain_right[..take],
                        &self.key_left[..take],
                        &self.key_right[..take],
                    );
                }
                None => self
                    .core
                    .process(&mut self.gain_left[..take], &mut self.gain_right[..take]),
            }
            for index in 0..take {
                let gain = self.gain_left[index];
                // ⛔ Exactly 1 unducked, and then the sample is not touched.
                if gain != 1.0 {
                    let gain = f64::from(gain);
                    left[at + index] *= gain;
                    right[at + index] *= gain;
                }
            }
            at += take;
        }
    }
}

impl StockDevice for WavelyneDucker {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        #[allow(clippy::cast_possible_truncation)]
        let rate = sample_rate as f32;
        self.core = Ducker::new(rate, max_block);
        self.core.set(&self.settings());
        self.core.reset();
    }

    fn settle(&mut self) {
        // ⚠ The depth's glide lands where its control is; nothing is held yet.
        self.core.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        // ⚠ Arithmetic only (a filter's coefficients, three step sizes): a knob
        // turned on the audio thread allocates nothing.
        self.core.set(&self.settings());
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ No look-ahead: the key and the signal are levelled by the graph.
        0
    }

    fn reduction_db(&self) -> Option<f64> {
        // ⚠ The gain applied, in decibels — 0 or less, as every dynamics
        // device on the roster reports it.
        Some(0.0 - f64::from(self.core.reduction_db()))
    }

    fn reset(&mut self) {
        self.core.reset();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.duck(block, None);
    }

    fn takes_key(&self) -> bool {
        true
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        self.duck(block, Some(key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Context, StockDevice};
    use crate::{preset, registry};

    const RATE: f64 = 48_000.0;

    /// The device through the one door, its controls applied and settled.
    fn ducker(controls: &[(&str, f64)]) -> Box<dyn StockDevice> {
        let spec = registry::find("ducker").expect("the ducker is on the roster");
        let saved: Vec<(usize, f64)> = controls
            .iter()
            .map(|(id, value)| (spec.index_of(id).expect("a control it has"), *value))
            .collect();
        registry::build_with("ducker", &saved, RATE, 512).expect("it builds")
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn samples(ms: f64) -> usize {
        (ms * 0.001 * RATE).round() as usize
    }

    /// A bass: a 60 Hz sine at −6 dBFS, every sample an `f32`.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn bass(frames: usize) -> Vec<f64> {
        (0..frames)
            .map(|n| {
                let t = n as f64 / RATE;
                f64::from((0.5 * (core::f64::consts::TAU * 60.0 * t).sin()) as f32)
            })
            .collect()
    }

    /// Kicks: 50 Hz bursts from −6 dBFS, decaying over 20 ms, 80 ms long, every 0.5 s.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn kicks(frames: usize) -> Vec<f64> {
        let (every, long) = (samples(500.0), samples(80.0));
        (0..frames)
            .map(|n| {
                let at = n % every;
                if at < long {
                    let t = at as f64 / RATE;
                    f64::from(
                        (0.5 * (core::f64::consts::TAU * 50.0 * t).cos() * (-t / 0.02).exp())
                            as f32,
                    )
                } else {
                    0.0
                }
            })
            .collect()
    }

    /// The bass through `device`, keyed by `key` when there is one, in uneven blocks.
    fn run(device: &mut dyn StockDevice, signal: &[f64], key: Option<&[f64]>) -> Vec<f64> {
        let (mut left, mut right) = (signal.to_vec(), signal.to_vec());
        let context = Context {
            sample_rate: RATE,
            rolling: true,
            ..Context::default()
        };
        let mut at = 0;
        while at < signal.len() {
            let end = (at + 300).min(signal.len());
            let mut frame = Block {
                lanes: [&mut left[at..end], &mut right[at..end]],
                notes: &[],
                context,
            };
            match key {
                Some(key) => device.process_keyed(&mut frame, [&key[at..end], &key[at..end]]),
                None => device.process(&mut frame),
            }
            at = end;
        }
        assert_eq!(left, right, "the two sides took different gains");
        left
    }

    fn bits(signal: &[f64]) -> Vec<u64> {
        signal.iter().map(|sample| sample.to_bits()).collect()
    }

    #[test]
    fn the_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("ducker").expect("on the roster");
        assert_eq!(spec.params.len(), controls::COUNT);
        assert_eq!(spec.index_of("depth"), Some(controls::DEPTH));
        assert_eq!(spec.index_of("threshold"), Some(controls::THRESHOLD));
        assert_eq!(spec.index_of("attack"), Some(controls::ATTACK));
        assert_eq!(spec.index_of("release"), Some(controls::RELEASE));
        assert_eq!(spec.index_of("hold"), Some(controls::HOLD));
        assert_eq!(spec.index_of("key_hpf"), Some(controls::KEY_HPF));
    }

    /// ⛔ **The panel's ranges are the DSP's**: each control's ends and its
    /// default are what `DuckerSettings::clamped` keeps.
    #[test]
    fn the_controls_are_the_studios_ranges_and_defaults() {
        let spec = registry::find("ducker").expect("on the roster");
        let mut device = WavelyneDucker::new(spec);
        assert_eq!(device.settings(), DuckerSettings::default());
        for end in [0, 1] {
            for (index, param) in spec.params.iter().enumerate() {
                device.set_param(index, if end == 0 { param.min } else { param.max });
            }
            let settings = device.settings();
            assert_eq!(
                settings,
                settings.clamped(),
                "the controls' ends leave the DSP's"
            );
        }
    }

    /// ⛔⛔ **Keyed by kicks, the bass is ducked its depth under each one and
    /// comes back** — and the reading is the gain applied.
    #[test]
    fn a_kick_ducks_the_bass_its_depth_and_lets_it_back() {
        let mut device = ducker(&[("release", 50.0)]);
        let frames = samples(2_000.0);
        let signal = bass(frames);
        let out = run(device.as_mut(), &signal, Some(&kicks(frames)));
        let gain_db = |n: usize| 20.0 * (out[n] / signal[n]).abs().log10();
        for kick in 0..4 {
            let onset = kick * samples(500.0);
            // Within the attack (+1 ms) the full depth (−1 dB) down, while it sounds.
            let ducked = (onset + samples(3.0)..onset + samples(15.0))
                .filter(|n| signal[*n].abs() > 0.05)
                .collect::<Vec<_>>();
            assert!(!ducked.is_empty());
            for n in ducked {
                assert!(gain_db(n) <= -11.0, "kick {kick} at {n}: {} dB", gain_db(n));
            }
            // Back within 1 dB once the kick, the hold and five releases are past.
            for n in (onset + samples(80.0 + 30.0 + 250.0)..onset + samples(500.0))
                .filter(|n| signal[*n].abs() > 0.05)
            {
                assert!(gain_db(n) >= -1.0, "kick {kick} at {n}: {} dB", gain_db(n));
            }
        }

        // ⚠ The reading, mid-kick: the gain applied, negative, near the depth.
        let mut reading = ducker(&[]);
        let held = samples(20.0);
        let _ = run(reading.as_mut(), &signal[..held], Some(&kicks(held)));
        let reduction = reading.reduction_db().expect("it reads one");
        assert!(
            (-12.5..=-11.0).contains(&reduction),
            "under a kick it read {reduction} dB"
        );
    }

    /// ⛔⛔ **No key, a silent key, or a key below the threshold: the track
    /// passes bit for bit** — `f64`s no `f32` can hold, and a negative zero.
    #[test]
    fn with_no_key_or_a_quiet_one_the_track_passes_bit_for_bit() {
        let mut signal: Vec<f64> = bass(samples(400.0))
            .iter()
            .enumerate()
            .map(|(n, sample)| {
                #[allow(clippy::cast_precision_loss)]
                let off = n as f64 * 1e-12;
                sample + off
            })
            .collect();
        signal[7] = -0.0;
        let quiet: Vec<f64> = kicks(signal.len()).iter().map(|k| k * 0.001).collect();
        for key in [None, Some(vec![0.0; signal.len()]), Some(quiet)] {
            let mut device = ducker(&[]);
            let out = run(device.as_mut(), &signal, key.as_deref());
            assert_eq!(bits(&out), bits(&signal));
            assert_eq!(device.reduction_db(), Some(0.0));
        }
    }

    /// ⛔ **A key that goes away lets go**: ducked by a kick, then run with no
    /// key at all (the key track deleted), the duck releases and the track
    /// passes untouched.
    #[test]
    fn a_key_that_goes_away_releases_and_then_passes_untouched() {
        let mut device = ducker(&[]);
        let held = samples(20.0);
        let signal = bass(samples(800.0));
        let _ = run(device.as_mut(), &signal[..held], Some(&kicks(held)));
        assert!(device.reduction_db().is_some_and(|db| db < -1.0));
        let _ = run(device.as_mut(), &signal, None);
        assert_eq!(device.reduction_db(), Some(0.0));
        let again = run(device.as_mut(), &signal, None);
        assert_eq!(bits(&again), bits(&signal));
    }

    /// ⛔⛔ 425.2: **a key that is not a number for a moment does not stop the
    /// ducking for good.** ▶ The key's high-pass is a recursive filter: one
    /// NaN (or an infinity, or an `f64` past what an `f32` holds) left it NaN
    /// for the rest of the session, the detector after it, and the duck itself
    /// drifting below zero — every kick after it heard and none of them ducking
    /// the bass until a transport stop. A broken sample in the key is silence
    /// in it, as a NaN is in Granular's ring (its R2-6).
    #[test]
    fn a_key_that_is_not_a_number_for_a_moment_still_ducks_after_it() {
        let frames = samples(2_000.0);
        let signal = bass(frames);
        for poison in [f64::NAN, f64::INFINITY, 1e300] {
            let mut key = kicks(frames);
            // Between the first kick and the second, where the key is silent.
            key[samples(300.0)] = poison;
            let mut device = ducker(&[("release", 50.0)]);
            let out = run(device.as_mut(), &signal, Some(&key));
            let gain_db = |n: usize| 20.0 * (out[n] / signal[n]).abs().log10();
            // The third kick, a second after the broken sample, ducks its depth.
            let onset = 2 * samples(500.0);
            let ducked: Vec<usize> = (onset + samples(3.0)..onset + samples(15.0))
                .filter(|n| signal[*n].abs() > 0.05)
                .collect();
            assert!(!ducked.is_empty());
            for n in ducked {
                assert!(
                    gain_db(n) <= -11.0,
                    "after a key of {poison}, the third kick at {n} ducked {} dB",
                    gain_db(n)
                );
            }
            assert!(out.iter().all(|sample| sample.is_finite()));
        }
    }

    /// ⛔ **Handscore's ducker, to the last bit of an `f32`**: the same bass and
    /// kicks through the studio's code and through the device agree once
    /// narrowed.
    #[test]
    fn it_ducks_as_handscores_ducker_does() {
        let frames = samples(1_200.0);
        let signal = bass(frames);
        let key = kicks(frames);
        let mut device = ducker(&[("depth", 20.0), ("hold", 0.0)]);
        let out = run(device.as_mut(), &signal, Some(&key));

        let mut studio = Ducker::new(48_000.0, 512);
        studio.set(&DuckerSettings {
            depth_db: 20.0,
            hold_ms: 0.0,
            ..DuckerSettings::default()
        });
        studio.reset();
        #[allow(clippy::cast_possible_truncation)]
        let narrow = |side: &[f64]| side.iter().map(|s| *s as f32).collect::<Vec<f32>>();
        let (mut l, mut r) = (narrow(&signal), narrow(&signal));
        studio.process_keyed(&mut l, &mut r, &narrow(&key), &narrow(&key));
        #[allow(clippy::cast_possible_truncation)]
        let narrowed: Vec<u32> = out.iter().map(|s| (*s as f32).to_bits()).collect();
        assert_eq!(narrowed, l.iter().map(|s| s.to_bits()).collect::<Vec<_>>());
    }

    #[test]
    fn it_has_a_side_chain_input_and_no_latency() {
        let device = ducker(&[]);
        assert!(device.takes_key());
        assert_eq!(device.latency_samples(), 0);
        assert!(registry::takes_key("ducker"));
    }

    /// ⛔ The three named in the module note, each parsed, applied and written
    /// back as itself.
    #[test]
    fn its_presets_parse_and_are_what_they_say() {
        for (name, line, values) in [
            (
                "Kick Pump",
                "wavelyne:1:ducker:MTgsLTMwLDEsMTIwLDIwLDQw",
                [18.0, -30.0, 1.0, 120.0, 20.0, 40.0],
            ),
            (
                "Gentle Duck",
                "wavelyne:1:ducker:NiwtMzUsNSwzMDAsNTAsNjA",
                [6.0, -35.0, 5.0, 300.0, 50.0, 60.0],
            ),
            (
                "Voice Over",
                "wavelyne:1:ducker:MTIsLTQwLDEwLDYwMCwyMDAsMTUw",
                [12.0, -40.0, 10.0, 600.0, 200.0, 150.0],
            ),
        ] {
            let recipe =
                preset::from_recipe(line).unwrap_or_else(|error| panic!("{name}: {error}"));
            let mut device = ducker(&[]);
            recipe
                .apply(device.as_mut())
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            for (index, value) in values.iter().enumerate() {
                assert!(
                    (device.param(index) - value).abs() < 1e-12,
                    "{name}'s control {index} is {}",
                    device.param(index)
                );
            }
            assert_eq!(preset::to_recipe(device.as_ref()), line, "{name}");
        }
    }
}
