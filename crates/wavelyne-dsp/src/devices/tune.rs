//! ⛔⛔ **`Wavelyne Tune` — Freally Takelight's tuner, remade as a stock device** (TASK-1340.8).
//!
//! ▶ A voice pulled to the nearest note of the key the producer chose — every semitone until one
//! is chosen — at a retune speed, with humanize and flex, re-pitched by TD-PSOLA with its formants
//! kept. The DSP is `wavelyne_tune::Tuner` (Takelight's `takelight-tune`, name-scanned into
//! `crates/wavelyne-tune`); this device is a thin host over it and authors no DSP, so never two of
//! the same.
//!
//! ⛔ **No key heard from audio** (the owner's Sunhouse decision, 2026-12-05): its Auto Key is out,
//! so the key is a control, chosen by the producer. ⛔ **Nothing from a score or another track**:
//! the register's *Wavelyne Tune's correction* row (2026-12-06) says why that matters.
//!
//! ## ⛔ Its latency is its mode's
//!
//! *Mix* (21 ms, best quality) or *Tracking* (4 ms, for recording through the chain): the device
//! reports the mode's latency and the graph levels the track with it.
//!
//! ## ⚠ In `f32`, a piece at a time
//!
//! The tuner works in `f32`; the track's `f64` lanes are narrowed into the device's own pieces and
//! widened back. Nothing is allocated on the audio thread: the tuner is built in `prepare`, sized
//! for Mix, so a mode change never allocates.

use wavelyne_tune::correct::Settings;
use wavelyne_tune::scale::{Key, Scale};
use wavelyne_tune::{KeyMode, Mode, Tuner};

use crate::device::{Block, DeviceSpec, StockDevice};
use crate::devices::Params;

/// The frames the tuner is handed at once: the device's own arrays.
const PIECE: usize = 256;

/// `Wavelyne Tune`'s control indices, in panel order.
pub(crate) mod controls {
    /// Every semitone, or the tonic of the key the producer chose.
    pub(crate) const KEY: usize = 0;
    /// Major or minor (read when a key is chosen).
    pub(crate) const SCALE: usize = 1;
    /// How fast the voice is pulled to the note, in milliseconds (0: at once).
    pub(crate) const RETUNE: usize = 2;
    /// How much of a held note's own movement is left in, 0–100 %.
    pub(crate) const HUMANIZE: usize = 3;
    /// How far off a note the voice may sing before it is pulled, 0–100 %.
    pub(crate) const FLEX: usize = 4;
    /// Mix or Tracking.
    pub(crate) const MODE: usize = 5;
}

/// ⛔⛔ **WHERE EACH OF TUNE'S READINGS SITS** in the eight [`StockDevice::readings`] hands over —
/// the one place their order is written; its face's reader (`wavelyne_app::tuneview`) reads
/// through these names. Pitches are MIDI numbers (69 is A4); NaN where there is none.
pub mod reading {
    /// Whether a pitch is heard: 1.0 or 0.0.
    pub const VOICED: usize = 0;
    /// The pitch sung, as a MIDI number.
    pub const SUNG: usize = 1;
    /// The pitch out, as a MIDI number.
    pub const OUT: usize = 2;
    /// The note it is pulled to, as a MIDI number.
    pub const TARGET: usize = 3;
}

/// `Wavelyne Tune`.
pub(crate) struct WavelyneTune {
    /// Its controls.
    params: Params,
    /// ⛔ Takelight's tuner.
    tuner: Tuner,
    /// The left lane, narrowed, one piece at a time.
    left: [f32; PIECE],
    /// The right lane.
    right: [f32; PIECE],
}

impl WavelyneTune {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let mut device = Self {
            params: Params::new(spec),
            tuner: Tuner::new(48_000.0, Mode::Mix),
            left: [0.0; PIECE],
            right: [0.0; PIECE],
        };
        device.apply();
        device
    }

    /// The mode its control says.
    fn mode(&self) -> Mode {
        if self.params.get(controls::MODE) >= 0.5 {
            Mode::Tracking
        } else {
            Mode::Mix
        }
    }

    /// ⛔ **The controls, as the tuner takes them.** Arithmetic only: a knob turned on the audio
    /// thread allocates nothing.
    fn apply(&mut self) {
        #[allow(clippy::cast_possible_truncation)]
        let narrow = |value: f64| value as f32;
        self.tuner.set_settings(Settings {
            retune_ms: narrow(self.params.get(controls::RETUNE)),
            humanize: narrow(self.params.get(controls::HUMANIZE) / 100.0),
            flex: narrow(self.params.get(controls::FLEX) / 100.0),
        });
        // ⚠ Choice 0 is every semitone; 1–12 the tonics C to B.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let key = self.params.get(controls::KEY).round().clamp(0.0, 12.0) as u8;
        self.tuner.set_key(if key == 0 {
            KeyMode::Chromatic
        } else {
            KeyMode::Fixed(Key {
                tonic: key - 1,
                scale: Scale::of(self.params.get(controls::SCALE) >= 0.5),
            })
        });
        let mode = self.mode();
        if self.tuner.mode() != mode {
            self.tuner.set_mode(mode);
        }
    }
}

impl StockDevice for WavelyneTune {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        #[allow(clippy::cast_possible_truncation)]
        let rate = sample_rate as f32;
        self.tuner = Tuner::new(rate, self.mode());
        self.apply();
    }

    fn settle(&mut self) {
        self.tuner.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        self.apply();
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        u32::try_from(self.tuner.latency()).unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        self.tuner.reset();
    }

    fn readings(&self, out: &mut [f32; crate::device::READINGS]) -> bool {
        let said = self.tuner.readout();
        out[reading::VOICED] = if said.voiced { 1.0 } else { 0.0 };
        out[reading::SUNG] = said.sung;
        out[reading::OUT] = said.out;
        #[allow(clippy::cast_precision_loss)]
        let target = said.target.map_or(f32::NAN, |note| note as f32);
        out[reading::TARGET] = target;
        true
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        let mut at = 0;
        while at < frames {
            let take = PIECE.min(frames - at);
            for index in 0..take {
                #[allow(clippy::cast_possible_truncation)]
                {
                    self.left[index] = left[at + index] as f32;
                    self.right[index] = right[at + index] as f32;
                }
            }
            self.tuner
                .process(&mut [&mut self.left[..take], &mut self.right[..take]]);
            for index in 0..take {
                left[at + index] = f64::from(self.left[index]);
                right[at + index] = f64::from(self.right[index]);
            }
            at += take;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Context, StockDevice};
    use crate::registry;

    const RATE: f64 = 48_000.0;

    /// The device through the one door, its controls applied.
    fn tune(controls: &[(&str, f64)]) -> Box<dyn StockDevice> {
        let spec = registry::find("tune").expect("Tune is on the roster");
        let mut device = registry::build("tune", RATE, 512).expect("Tune is built");
        for (id, value) in controls {
            let index = spec
                .params
                .iter()
                .position(|param| param.id == *id)
                .unwrap_or_else(|| panic!("Tune has a {id} control"));
            device.set_param(index, *value);
        }
        device.prepare(RATE, 512);
        device
    }

    /// A sung note `cents` off A4, `seconds` long, both lanes.
    fn sung(cents: f64, seconds: f64) -> Vec<f64> {
        let hz = 440.0 * 2f64.powf(cents / 1200.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (seconds * RATE) as usize;
        (0..frames)
            .map(|i| 0.4 * (std::f64::consts::TAU * hz * i as f64 / RATE).sin())
            .collect()
    }

    /// `signal` through `device`, both lanes, in blocks of 512.
    fn run(device: &mut dyn StockDevice, signal: &[f64]) -> Vec<f64> {
        let (mut left, mut right) = (signal.to_vec(), signal.to_vec());
        let context = Context {
            sample_rate: RATE,
            rolling: true,
            ..Context::default()
        };
        for start in (0..signal.len()).step_by(512) {
            let end = (start + 512).min(signal.len());
            let mut block = Block {
                lanes: [&mut left[start..end], &mut right[start..end]],
                notes: &[],
                context,
            };
            device.process(&mut block);
        }
        left
    }

    /// The pitch of `signal`'s second half, by zero crossings, in Hz.
    fn pitch(signal: &[f64]) -> f64 {
        let half = &signal[signal.len() / 2..];
        let crossings = half
            .windows(2)
            .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
            .count();
        #[allow(clippy::cast_precision_loss)]
        let seconds = half.len() as f64 / RATE;
        #[allow(clippy::cast_precision_loss)]
        let hz = crossings as f64 / seconds;
        hz
    }

    #[test]
    fn the_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("tune").expect("Tune is on the roster");
        let ids: Vec<&str> = spec.params.iter().map(|param| param.id).collect();
        assert_eq!(ids, ["key", "scale", "retune", "humanize", "flex", "mode"]);
        assert_eq!(spec.params[controls::KEY].id, "key");
        assert_eq!(spec.params[controls::MODE].id, "mode");
    }

    #[test]
    fn a_flat_voice_is_pulled_to_the_nearest_note() {
        // ⚠ 40 cents flat of A4: the nearest semitone is A4 itself, 440 Hz.
        let mut device = tune(&[("retune", 0.0)]);
        let out = run(device.as_mut(), &sung(-40.0, 1.5));
        let heard = pitch(&out);
        assert!(
            (heard - 440.0).abs() < 4.0,
            "pulled to 440 Hz, heard {heard:.1} Hz (sung {:.1})",
            pitch(&sung(-40.0, 1.5))
        );
    }

    #[test]
    fn its_face_reads_what_it_hears_and_where_it_pulls() {
        // ⛔ The face's readings: a voice 40 cents flat of A4 is heard, and pulled to A4 (69).
        let mut device = tune(&[("retune", 0.0)]);
        let _ = run(device.as_mut(), &sung(-40.0, 1.0));
        let mut out = [0.0_f32; crate::device::READINGS];
        assert!(device.readings(&mut out), "Tune hands its face readings");
        assert_eq!(out[reading::VOICED], 1.0, "a sung note is heard");
        assert!(
            (out[reading::SUNG] - 68.6).abs() < 0.15,
            "sung {}",
            out[reading::SUNG]
        );
        assert_eq!(out[reading::TARGET], 69.0, "pulled to A4");
    }

    #[test]
    fn its_latency_is_its_modes() {
        let mix = tune(&[("mode", 0.0)]);
        let tracking = tune(&[("mode", 1.0)]);
        assert_eq!(mix.latency_samples(), 1008, "Mix: 21 ms at 48 kHz");
        assert_eq!(tracking.latency_samples(), 192, "Tracking: 4 ms at 48 kHz");
    }

    #[test]
    fn a_fresh_tune_hears_no_key() {
        // ⛔ No key named from audio: a fresh Tune is chromatic until the producer chooses one.
        let spec = registry::find("tune").expect("Tune is on the roster");
        assert_eq!(spec.params[controls::KEY].default, 0.0);
        assert_eq!(spec.params[controls::KEY].choices[0], "Chromatic");
    }
}
