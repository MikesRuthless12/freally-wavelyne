//! ⛔⛔ **WHAT THE FACES OF WAVELYNE REVERB, PLATE, ROOM AND VOICE CHANGER DRAW FROM THE DSP** —
//! TASK-654 (Phase M13's faces).
//!
//! - **The space devices' two curves**: how long each frequency rings (the tank's own filters and
//!   gains, `Fdn::rt60_at`) and what their tone stages do to each frequency (the post EQ, the
//!   shelves, the cuts — each filter's own response). The device is built with its stored
//!   controls and one silent block is run through it, so every stage stands where the device's
//!   own `process` puts it; then it is asked. ⛔ Never redrawn from the controls: a curve worked
//!   out here a second way would part company with the sound the first time a Q was read
//!   differently.
//! - **Wavelyne Voice Changer's scale**: the pitch classes Snap to Scale takes a voice to, from
//!   the device's own table.
//!
//! ⚠ Off the audio thread (it allocates a device), on a gesture rather than per block.

use crate::device::{Block, Context, StockDevice, CHANNELS};
use crate::devices::reverb::{Plate, Reverb};
use crate::devices::space::Room;
use crate::devices::voice_changer;
use crate::registry;

/// The block a device is set up by: short, and silent.
const SETUP_FRAMES: usize = 64;

/// ⛔ **Where each device's live readings sit** (`StockDevice::readings`), named for its face —
/// the order each device's `process` writes them in, held by
/// `every_reading_sits_where_its_face_reads_it`. ⚠ A level is a peak, linear; a time, seconds.
pub mod readings {
    /// `Wavelyne Reverb`'s.
    pub mod reverb {
        /// The tank's RT60.
        pub const RT60: usize = 0;
        /// The early reflections' level, linear.
        pub const EARLY: usize = 1;
        /// The most the tail's dynamics took off, dB.
        pub const DYNAMICS_DB: usize = 2;
        /// The auto gate's gain, `0 ..= 1`.
        pub const GATE: usize = 3;
        /// The input's peak this block.
        pub const IN_PEAK: usize = 4;
        /// The output's.
        pub const OUT_PEAK: usize = 5;
        /// The mode it runs.
        pub const MODE: usize = 6;
        /// The colour era.
        pub const ERA: usize = 7;
    }
    /// `Wavelyne Plate`'s.
    pub mod plate {
        /// The plate's RT60.
        pub const RT60: usize = 0;
        /// The input stage's peak.
        pub const IN_PEAK: usize = 1;
        /// The output's.
        pub const OUT_PEAK: usize = 2;
        /// How far the auto-decay has pulled the decay to its target, `0 ..= 1`.
        pub const PULL: usize = 3;
        /// The infinite hold's level.
        pub const HOLD: usize = 4;
    }
    /// `Wavelyne Room`'s.
    pub mod room {
        /// The input's peak.
        pub const IN_PEAK: usize = 0;
        /// The output's.
        pub const OUT_PEAK: usize = 1;
        /// 1 while the input clipped.
        pub const IN_CLIP: usize = 2;
        /// 1 while the output clipped.
        pub const OUT_CLIP: usize = 3;
        /// The room's RT60.
        pub const RT60: usize = 4;
    }
    /// `Wavelyne Voice Changer`'s — the device's own table.
    pub mod voice_changer {
        pub use crate::devices::voice_changer::reading::*;
    }
}

/// ⛔ **A space device's two curves**, one value per frequency asked.
#[derive(Clone, Debug, PartialEq)]
pub struct SpaceCurves {
    /// How long each frequency rings, in seconds (`f64::INFINITY` where nothing decays).
    pub decay_s: Vec<f64>,
    /// What the device's tone stages do to each frequency, in decibels.
    pub tone_db: Vec<f64>,
}

/// One silent block through `device`, so it stands as its controls set it.
fn set_up(device: &mut dyn StockDevice, sample_rate: f64) {
    let mut samples = [0.0_f64; SETUP_FRAMES * CHANNELS];
    let context = Context {
        sample_rate,
        ..Context::default()
    };
    let mut block = Block::split(&mut samples, context);
    device.process(&mut block);
}

/// `device` with `values` (its controls, in panel order) settled, one block run, then asked.
fn curves_of<T: StockDevice>(
    mut device: T,
    values: &[f64],
    freqs: &[f64],
    sample_rate: f64,
    drawn_at: impl Fn(&T, f64) -> (f64, f64),
) -> SpaceCurves {
    device.prepare(sample_rate, SETUP_FRAMES);
    for (index, value) in values.iter().enumerate() {
        device.set_param(index, *value);
    }
    device.settle();
    set_up(&mut device, sample_rate);
    let (decay_s, tone_db) = freqs.iter().map(|hz| drawn_at(&device, *hz)).unzip();
    SpaceCurves { decay_s, tone_db }
}

/// ⛔⛔ **`type_id`'s two curves at `freqs`**, with `values` its stored controls — for
/// `reverb`, `plate` and `room`; `None` for any other device.
#[must_use]
pub fn space_curves(
    type_id: &str,
    values: &[f64],
    freqs: &[f64],
    sample_rate: f64,
) -> Option<SpaceCurves> {
    let spec = registry::find(type_id)?;
    let rate = if sample_rate.is_finite() && sample_rate > 0.0 {
        sample_rate
    } else {
        48_000.0
    };
    match type_id {
        "reverb" => Some(curves_of(
            Reverb::new(spec),
            values,
            freqs,
            rate,
            Reverb::drawn_at,
        )),
        "plate" => Some(curves_of(
            Plate::new(spec),
            values,
            freqs,
            rate,
            Plate::drawn_at,
        )),
        "room" => Some(curves_of(
            Room::new(spec),
            values,
            freqs,
            rate,
            Room::drawn_at,
        )),
        _ => None,
    }
}

/// ⛔ **The pitch classes Wavelyne Voice Changer's Snap to Scale keeps**, C first, for its
/// Root and Scale choices — the device's own table (`voice_changer::classes`).
#[must_use]
pub fn voice_changer_scale(root: usize, scale: usize) -> [bool; 12] {
    let bits = voice_changer::classes(root % 12, scale);
    core::array::from_fn(|class| bits & (1 << class) != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::render;

    const RATE: f64 = 48_000.0;

    fn index(type_id: &str, id: &str) -> usize {
        registry::find(type_id)
            .and_then(|spec| spec.index_of(id))
            .unwrap_or_else(|| panic!("{type_id} has no {id}"))
    }

    fn defaults(type_id: &str) -> Vec<f64> {
        registry::find(type_id)
            .expect("on the roster")
            .params
            .iter()
            .map(|param| param.default)
            .collect()
    }

    /// The energy of `device`'s answer to an impulse, from `from` seconds on, through a band
    /// at `hz` — a level a face's curve can be held to.
    fn ringing(device: &mut dyn StockDevice, hz: f64) -> f64 {
        let frames = 72_000;
        let mut input = vec![0.0_f64; frames];
        input[0] = 1.0;
        let output = render(device, &input, 256);
        let mut band = crate::filter::Svf::new(crate::filter::Band::band_pass(hz, 4.0), RATE);
        output
            .iter()
            .enumerate()
            .map(|(at, sample)| {
                let filtered = band.process(*sample);
                if at >= 24_000 {
                    filtered * filtered
                } else {
                    0.0
                }
            })
            .sum()
    }

    /// ⛔ The reverb's decay curve is its decay: at its defaults the middle rings its Decay, and
    /// a decay band moved to ×2 at 1 kHz is drawn there, and heard there longer than beside it.
    #[test]
    fn the_reverbs_decay_curve_is_the_decay_it_rings() {
        let mut values = defaults("reverb");
        let at_rest = space_curves("reverb", &values, &[1_000.0], RATE).expect("a reverb");
        assert!(
            (at_rest.decay_s[0] - 1.8).abs() / 1.8 < 0.15,
            "1 kHz at the defaults is drawn {:.3} s against a 1.8 s Decay",
            at_rest.decay_s[0]
        );
        values[index("reverb", "decay_eq1_shape")] = 1.0;
        values[index("reverb", "decay_eq1_frequency")] = 1_000.0;
        values[index("reverb", "decay_eq1_time")] = 2.0;
        let banded = space_curves("reverb", &values, &[1_000.0, 100.0], RATE).expect("a reverb");
        assert!(
            banded.decay_s[0] > at_rest.decay_s[0] * 1.6,
            "a ×2 band at 1 kHz is drawn {:.3} s there",
            banded.decay_s[0]
        );
        // ⚠ And the sound agrees: 1 kHz rings on louder than with the band at rest.
        values[index("reverb", "mix")] = 100.0;
        let mut heard = registry::build_with(
            "reverb",
            &values.iter().copied().enumerate().collect::<Vec<_>>(),
            RATE,
            256,
        )
        .expect("built");
        let mut plain_values = values.clone();
        plain_values[index("reverb", "decay_eq1_shape")] = 0.0;
        let mut plain = registry::build_with(
            "reverb",
            &plain_values.iter().copied().enumerate().collect::<Vec<_>>(),
            RATE,
            256,
        )
        .expect("built");
        assert!(ringing(heard.as_mut(), 1_000.0) > ringing(plain.as_mut(), 1_000.0) * 2.0);
    }

    /// ⛔ The tone curve is the post EQ: flat at rest; a bell drawn where and as tall as it was
    /// set; Auto Gain's return drawn with it.
    #[test]
    fn the_reverbs_tone_curve_is_its_post_eq() {
        let mut values = defaults("reverb");
        let flat =
            space_curves("reverb", &values, &[100.0, 1_000.0, 10_000.0], RATE).expect("a reverb");
        assert!(flat.tone_db.iter().all(|db| db.abs() < 1e-9), "{flat:?}");
        values[index("reverb", "band3_shape")] = 1.0;
        values[index("reverb", "band3_frequency")] = 1_000.0;
        values[index("reverb", "band3_gain")] = 9.0;
        let bell = space_curves("reverb", &values, &[1_000.0, 50.0], RATE).expect("a reverb");
        assert!((bell.tone_db[0] - 9.0).abs() < 0.2, "{bell:?}");
        assert!(bell.tone_db[1].abs() < 0.5, "{bell:?}");
        values[index("reverb", "auto_gain")] = 1.0;
        let given_back = space_curves("reverb", &values, &[1_000.0], RATE).expect("a reverb");
        assert!(
            given_back.tone_db[0] < bell.tone_db[0] - 0.1,
            "Auto Gain gives back the lift: {given_back:?}"
        );
    }

    /// ⛔ The plate's curves: its treble shelf and its bass cut drawn where they act, and its
    /// infinite hold drawn as a decay far past the Decay control's.
    #[test]
    fn the_plates_curves_are_its_stages() {
        let mut values = defaults("plate");
        values[index("plate", "treble")] = -12.0;
        values[index("plate", "bass_cut")] = 2.0;
        let curves =
            space_curves("plate", &values, &[40.0, 500.0, 16_000.0], RATE).expect("a plate");
        assert!(curves.tone_db[0] < -6.0, "the bass cut: {curves:?}");
        assert!(curves.tone_db[1].abs() < 3.0, "the middle: {curves:?}");
        assert!(curves.tone_db[2] < -8.0, "the treble shelf: {curves:?}");
        // ⚠ A plate's decay is held at 500 Hz, and its highs die fastest.
        let decay = values[index("plate", "decay")];
        assert!(
            (curves.decay_s[1] - decay).abs() / decay < 0.1,
            "{curves:?}"
        );
        assert!(curves.decay_s[2] < curves.decay_s[1], "{curves:?}");
        values[index("plate", "infinite")] = 1.0;
        let held = space_curves("plate", &values, &[200.0], RATE).expect("a plate");
        assert!(held.decay_s[0] > decay * 10.0, "{held:?}");
    }

    /// ⛔ The room's curves: its EQ only while it is on, and a chamber's speaker with it.
    #[test]
    fn the_rooms_tone_is_its_eq_while_on_and_its_chambers_speaker() {
        let mut values = defaults("room");
        values[index("room", "low_cut")] = 400.0;
        let off = space_curves("room", &values, &[60.0], RATE).expect("a room");
        assert!(off.tone_db[0].abs() < 1e-9, "the EQ is off: {off:?}");
        values[index("room", "room_eq")] = 1.0;
        let on = space_curves("room", &values, &[60.0, 5_000.0], RATE).expect("a room");
        assert!(on.tone_db[0] < -20.0, "{on:?}");
        assert!(on.tone_db[1].abs() < 1.0, "{on:?}");
        assert!(
            on.decay_s.iter().all(|s| *s > 0.1 && s.is_finite()),
            "{on:?}"
        );
        values[index("room", "room_eq")] = 0.0;
        values[index("room", "chamber")] = 1.0;
        let chamber = space_curves("room", &values, &[60.0], RATE).expect("a room");
        assert!(
            chamber.tone_db[0] < -3.0,
            "the old monitor's thin bottom: {chamber:?}"
        );
        assert!(space_curves("compressor", &[], &[1_000.0], RATE).is_none());
    }

    /// `device`'s readings after `input` (a stereo pair, one block) has gone through it.
    fn read_after(device: &mut dyn StockDevice, peak: f64) -> [f32; crate::device::READINGS] {
        let mut input = vec![0.0_f64; 512];
        input[10] = peak;
        let _ = render(device, &input, 512);
        let mut out = [0.0_f32; crate::device::READINGS];
        assert!(device.readings(&mut out), "it reads");
        out
    }

    fn built(type_id: &str, settings: &[(&str, f64)]) -> Box<dyn StockDevice> {
        let saved: Vec<(usize, f64)> = settings
            .iter()
            .map(|(id, value)| (index(type_id, id), *value))
            .collect();
        registry::build_with(type_id, &saved, RATE, 512).expect("built")
    }

    /// ⛔ **Every reading sits where its face reads it** — the slots in [`readings`] against
    /// what each device's `process` writes: its decay, its peaks, its mode.
    #[test]
    fn every_reading_sits_where_its_face_reads_it() {
        let mut reverb = built("reverb", &[("decay", 3.0), ("mode", 5.0), ("era", 2.0)]);
        let read = read_after(reverb.as_mut(), 0.5);
        assert!(
            (read[readings::reverb::RT60] - 3.0).abs() < 1e-3,
            "{read:?}"
        );
        assert!(
            (read[readings::reverb::IN_PEAK] - 0.5).abs() < 1e-6,
            "{read:?}"
        );
        assert!(
            (read[readings::reverb::MODE] - 5.0).abs() < 1e-6,
            "{read:?}"
        );
        assert!((read[readings::reverb::ERA] - 2.0).abs() < 1e-6, "{read:?}");
        assert!(
            read[readings::reverb::DYNAMICS_DB].abs() < 1e-6,
            "nothing is taken: {read:?}"
        );

        let mut plate = built("plate", &[("decay", 4.0)]);
        let read = read_after(plate.as_mut(), 0.25);
        assert!((read[readings::plate::RT60] - 4.0).abs() < 1e-3, "{read:?}");
        assert!(read[readings::plate::IN_PEAK] > 0.2, "{read:?}");
        assert!(read[readings::plate::PULL].abs() < 1e-6, "{read:?}");

        let mut room = built("room", &[("decay", 1.5)]);
        let read = read_after(room.as_mut(), 1.5);
        assert!(
            (read[readings::room::IN_PEAK] - 1.5).abs() < 1e-6,
            "{read:?}"
        );
        assert!(
            (read[readings::room::IN_CLIP] - 1.0).abs() < 1e-6,
            "{read:?}"
        );
        assert!((read[readings::room::RT60] - 1.5).abs() < 1e-3, "{read:?}");

        let mut voice = built("voice_changer", &[]);
        let read = read_after(voice.as_mut(), 0.1);
        assert!(read[readings::voice_changer::LATENCY_MS] > 1.0, "{read:?}");
        assert!(
            (read[readings::voice_changer::KEY] + 1.0).abs() < 1e-6,
            "no key: {read:?}"
        );
    }

    #[test]
    fn the_voice_changers_scale_is_its_own() {
        // C major, then A natural minor: the same seven classes.
        let major = voice_changer_scale(0, 0);
        assert_eq!(
            major,
            [true, false, true, false, true, true, false, true, false, true, false, true]
        );
        assert_eq!(voice_changer_scale(9, 1), major);
        assert!(
            voice_changer_scale(4, 7).iter().all(|class| *class),
            "chromatic"
        );
    }
}
