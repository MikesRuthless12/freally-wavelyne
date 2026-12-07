//! The monitor's *hear it as* lens (Wavelyne's Phase M6, TASK-418, PRD FR-126): the session heard
//! as a phone, a car, a laptop, a small Bluetooth speaker or a pair of earbuds would play it —
//! Freally Finalcheck's Speaker Lens profiles beside Handscore's phone and car — **level-matched**
//! and switched **click-free**, so an A/B between the flat monitor and a lens is a comparison of
//! tone, never of level.
//!
//! ⛔ **Monitoring only, never printed.** The lens is built in exactly one place, the live
//! stream's render body (`wavelyne-audio`'s `Engine::start`), after the graph; an offline render
//! never has one, so a bounce, an export or a master cannot carry it
//! (`crates/wavelyne-audio/tests/the_lens_is_never_printed.rs` holds that shape).
//!
//! ⚠ **Approximations of a device class, never a measurement of any product** (Finalcheck's
//! FR-030): each profile is a few [`crate::biquad`] sections generalised from what the class is
//! known to do — small drivers lose the bass below a few hundred hertz, a cabin lifts it, an
//! in-ear seal lifts it too. The page says so beside the keys.
//!
//! - **Flat**: the monitor as it is, bit for bit.
//! - **Phone**: Handscore's phone speaker (`checks::PhoneSpeaker`'s sections): the mono sum, a
//!   4th-order high-pass at 350 Hz, +4 dB at 1.75 kHz, a low-pass at 7 kHz.
//! - **Car**: Handscore's cabin (`checks::CarCabin`'s sections): +6 dB shelf at 70 Hz, +2 dB at
//!   120 Hz, −2 dB shelf above 8 kHz; stereo.
//! - **Laptop**: a 4th-order high-pass at 180 Hz, +3 dB at 2.5 kHz, a low-pass at 14 kHz; the
//!   stereo kept.
//! - **Small speaker** (a small Bluetooth speaker): mono, a 4th-order high-pass at 90 Hz, its
//!   passive radiator's +5 dB at 140 Hz, +2 dB at 3 kHz, a low-pass at 12 kHz.
//! - **Earbuds**: a 2nd-order high-pass at 25 Hz, the seal's +4 dB shelf under 100 Hz, +3 dB at
//!   6 kHz; stereo.
//!
//! **Level-matched:** each profile is made up so pink noise keeps its level through it (equal
//! power over 20 Hz–20 kHz, computed from the very sections it runs — `checks`' own makeup), so
//! switching between Flat and a lens moves the tone, not the loudness. ⚠ A fixed makeup rather
//! than Finalcheck's slow-tracking one: deterministic, and it cannot pump.
//!
//! **Click-free:** a change of profile crossfades the old voicing into the new over
//! [`CROSSFADE_MS`] (equal power), the new one's filters started from silence.
//!
//! ⛔ [`Lens::process`] and [`Lens::process_interleaved`] are safe on the audio thread: the lens
//! allocates only in `new`.

use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2};

use crate::biquad::{Design, Shape, State};
use crate::checks::{cabin_sections, phone_sections, pink_makeup};
use crate::Processor;

/// How long a change of profile crossfades, ms (Finalcheck's A/B).
pub const CROSSFADE_MS: f32 = 10.0;
/// The most sections a profile runs.
const MAX_SECTIONS: usize = 5;
/// The 4th-order Butterworth's two sections' Qs.
const BUTTERWORTH_4_Q: [f32; 2] = [1.306_563, 0.541_196_1];

/// What the monitor is heard as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub enum Profile {
    /// The monitor as it is.
    #[default]
    Flat,
    /// A phone's small speaker.
    Phone,
    /// A car's cabin.
    Car,
    /// A laptop's speakers.
    Laptop,
    /// A small Bluetooth speaker.
    SmallSpeaker,
    /// A pair of earbuds.
    Earbuds,
}

impl Profile {
    /// Every profile, in the order the page shows them.
    pub const ALL: [Self; 6] = [
        Self::Flat,
        Self::Phone,
        Self::Car,
        Self::Laptop,
        Self::SmallSpeaker,
        Self::Earbuds,
    ];

    /// Its index in [`Self::ALL`]: what crosses to the audio thread in one atomic byte.
    pub fn index(self) -> u8 {
        match self {
            Self::Flat => 0,
            Self::Phone => 1,
            Self::Car => 2,
            Self::Laptop => 3,
            Self::SmallSpeaker => 4,
            Self::Earbuds => 5,
        }
    }

    /// The profile at `index`, or [`Self::Flat`] for one this build does not know.
    pub fn from_index(index: u8) -> Self {
        Self::ALL
            .get(usize::from(index))
            .copied()
            .unwrap_or(Self::Flat)
    }

    /// Whether the speaker is one box: its two channels summed to mono.
    pub fn mono(self) -> bool {
        matches!(self, Self::Phone | Self::SmallSpeaker)
    }

    /// Its sections at `sample_rate` (none for [`Self::Flat`]).
    fn sections(self, sample_rate: f32) -> Vec<Design> {
        let [q1, q2] = BUTTERWORTH_4_Q;
        let design = |shape, hz, q, db| Design::new(shape, hz, q, db, sample_rate);
        match self {
            Self::Flat => Vec::new(),
            Self::Phone => phone_sections(sample_rate).to_vec(),
            Self::Car => cabin_sections(sample_rate).to_vec(),
            Self::Laptop => vec![
                design(Shape::HighPass, 180.0, q1, 0.0),
                design(Shape::HighPass, 180.0, q2, 0.0),
                design(Shape::Peak, 2_500.0, 1.2, 3.0),
                design(Shape::LowPass, 14_000.0, FRAC_1_SQRT_2, 0.0),
            ],
            Self::SmallSpeaker => vec![
                design(Shape::HighPass, 90.0, q1, 0.0),
                design(Shape::HighPass, 90.0, q2, 0.0),
                design(Shape::Peak, 140.0, 1.4, 5.0),
                design(Shape::Peak, 3_000.0, 1.0, 2.0),
                design(Shape::LowPass, 12_000.0, FRAC_1_SQRT_2, 0.0),
            ],
            Self::Earbuds => vec![
                design(Shape::HighPass, 25.0, FRAC_1_SQRT_2, 0.0),
                design(Shape::LowShelf, 100.0, FRAC_1_SQRT_2, 4.0),
                design(Shape::Peak, 6_000.0, 2.0, 3.0),
            ],
        }
    }
}

/// One profile, built: its sections, each channel's state through them, and its makeup.
#[derive(Clone, Debug)]
struct Voicing {
    profile: Profile,
    sections: [Design; MAX_SECTIONS],
    used: usize,
    left: [State; MAX_SECTIONS],
    right: [State; MAX_SECTIONS],
    makeup: f32,
}

impl Voicing {
    fn new(profile: Profile, sample_rate: f32) -> Self {
        let built = profile.sections(sample_rate);
        let mut sections =
            [Design::new(Shape::AllPass, 1_000.0, 0.7, 0.0, sample_rate); MAX_SECTIONS];
        let used = built.len().min(MAX_SECTIONS);
        sections[..used].copy_from_slice(&built[..used]);
        Self {
            profile,
            sections,
            used,
            left: [State::default(); MAX_SECTIONS],
            right: [State::default(); MAX_SECTIONS],
            makeup: if used == 0 {
                1.0
            } else {
                pink_makeup(&sections[..used], sample_rate)
            },
        }
    }

    fn reset(&mut self) {
        for state in self.left.iter_mut().chain(self.right.iter_mut()) {
            state.reset();
        }
    }

    /// `left` and `right` in place through it. Flat touches nothing.
    fn run(&mut self, left: &mut [f32], right: &mut [f32]) {
        if self.used == 0 {
            return;
        }
        let sections = &self.sections[..self.used];
        let mono = self.profile.mono();
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if mono {
                let mut x = 0.5 * (*l + *r);
                for (state, design) in self.left.iter_mut().zip(sections) {
                    x = state.run(design, x);
                }
                x *= self.makeup;
                *l = x;
                *r = x;
            } else {
                let (mut a, mut b) = (*l, *r);
                for ((sl, sr), design) in self
                    .left
                    .iter_mut()
                    .zip(self.right.iter_mut())
                    .zip(sections)
                {
                    a = sl.run(design, a);
                    b = sr.run(design, b);
                }
                *l = a * self.makeup;
                *r = b * self.makeup;
            }
        }
    }
}

/// The monitor's lens: every profile built, the one heard, and a crossfade between two.
#[derive(Clone, Debug)]
pub struct Lens {
    voicings: Vec<Voicing>,
    current: Profile,
    /// The profile being faded out, while a change crossfades.
    leaving: Option<Profile>,
    /// Samples of the crossfade done, and its length.
    faded: usize,
    fade: usize,
    /// The block's channels, and the leaving voicing's copy of them. Sized at `new`.
    left: Vec<f32>,
    right: Vec<f32>,
    old_left: Vec<f32>,
    old_right: Vec<f32>,
}

impl Lens {
    /// Every profile built at `sample_rate`, heard Flat; blocks up to `max_block` samples go in
    /// one pass, longer ones in pieces. ⚠ Allocates: never on the audio thread.
    pub fn new(sample_rate: f32, max_block: usize) -> Self {
        let max_block = max_block.max(1);
        Self {
            voicings: Profile::ALL
                .iter()
                .map(|&profile| Voicing::new(profile, sample_rate))
                .collect(),
            current: Profile::Flat,
            leaving: None,
            faded: 0,
            fade: fade_samples(sample_rate),
            left: vec![0.0; max_block],
            right: vec![0.0; max_block],
            old_left: vec![0.0; max_block],
            old_right: vec![0.0; max_block],
        }
    }

    /// What the monitor is heard as.
    pub fn profile(&self) -> Profile {
        self.current
    }

    /// The gain `profile` is made up by, so pink noise keeps its level through it.
    pub fn makeup(&self, profile: Profile) -> f32 {
        self.voicing(profile).makeup
    }

    fn voicing(&self, profile: Profile) -> &Voicing {
        &self.voicings[usize::from(profile.index())]
    }

    /// **Audio thread.** Hear the monitor as `profile` from the next sample: crossfaded from what
    /// it was, the new voicing's filters started from silence. The same profile again is nothing.
    pub fn set_profile(&mut self, profile: Profile) {
        if profile == self.current {
            return;
        }
        self.voicings[usize::from(profile.index())].reset();
        self.leaving = Some(self.current);
        self.current = profile;
        self.faded = 0;
    }

    /// **Audio thread.** The first two channels of an interleaved block of `channels` in place
    /// (a one-channel block is heard as both sides, and keeps the left); the rest untouched.
    pub fn process_interleaved(&mut self, block: &mut [f32], channels: usize) {
        if channels == 0 || (self.current == Profile::Flat && self.leaving.is_none()) {
            return;
        }
        let room = self.left.len();
        for piece in block.chunks_mut(room * channels) {
            let frames = piece.len() / channels;
            for (i, frame) in piece.chunks_exact(channels).enumerate() {
                self.left[i] = frame[0];
                self.right[i] = if channels > 1 { frame[1] } else { frame[0] };
            }
            let (mut left, mut right) = (
                std::mem::take(&mut self.left),
                std::mem::take(&mut self.right),
            );
            self.run(&mut left[..frames], &mut right[..frames]);
            for (i, frame) in piece.chunks_exact_mut(channels).enumerate() {
                frame[0] = left[i];
                if channels > 1 {
                    frame[1] = right[i];
                }
            }
            self.left = left;
            self.right = right;
        }
    }

    /// One stretch no longer than the scratch, through the current voicing — and through the
    /// leaving one too while the crossfade lasts.
    fn run(&mut self, left: &mut [f32], right: &mut [f32]) {
        let Some(leaving) = self.leaving else {
            let at = usize::from(self.current.index());
            self.voicings[at].run(left, right);
            return;
        };
        let n = left.len();
        self.old_left[..n].copy_from_slice(left);
        self.old_right[..n].copy_from_slice(right);
        let (old_left, old_right) = (&mut self.old_left[..n], &mut self.old_right[..n]);
        self.voicings[usize::from(leaving.index())].run(old_left, old_right);
        self.voicings[usize::from(self.current.index())].run(left, right);
        #[allow(clippy::cast_precision_loss)]
        let fade = self.fade as f32;
        let pairs = left
            .iter_mut()
            .zip(right.iter_mut())
            .zip(old_left.iter().zip(old_right.iter()));
        for ((l, r), (old_l, old_r)) in pairs {
            if self.faded >= self.fade {
                break;
            }
            #[allow(clippy::cast_precision_loss)]
            let t = (self.faded as f32 + 1.0) / fade;
            let (into, out) = ((t * FRAC_PI_2).sin(), (t * FRAC_PI_2).cos());
            *l = *l * into + old_l * out;
            *r = *r * into + old_r * out;
            self.faded += 1;
        }
        if self.faded >= self.fade {
            self.leaving = None;
        }
    }
}

/// The crossfade's length in samples at `sample_rate` (at least one).
fn fade_samples(sample_rate: f32) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let samples = (CROSSFADE_MS * 0.001 * sample_rate).round() as usize;
    samples.max(1)
}

impl Processor for Lens {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        self.voicings = Profile::ALL
            .iter()
            .map(|&profile| Voicing::new(profile, sample_rate))
            .collect();
        self.fade = fade_samples(sample_rate);
        self.leaving = None;
    }

    fn reset(&mut self) {
        for voicing in &mut self.voicings {
            voicing.reset();
        }
        self.leaving = None;
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let room = self.left.len();
        let len = left.len().min(right.len());
        let mut at = 0;
        while at < len {
            let end = (at + room).min(len);
            self.run(&mut left[at..end], &mut right[at..end]);
            at = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis;
    use crate::util::Rng;

    const RATE: f32 = 48_000.0;

    fn noise(seed: u64, len: usize) -> Vec<f32> {
        let mut rng = Rng::new(seed);
        (0..len).map(|_| 0.25 * rng.next_bipolar()).collect()
    }

    /// Pink-ish noise (Paul Kellet's filter over seeded white noise), what the makeup matches.
    fn pink(seed: u64, len: usize) -> Vec<f32> {
        let mut rng = Rng::new(seed);
        let mut b = [0.0f32; 7];
        (0..len)
            .map(|_| {
                let w = rng.next_bipolar();
                b[0] = 0.99886 * b[0] + w * 0.055_517_9;
                b[1] = 0.99332 * b[1] + w * 0.075_075_9;
                b[2] = 0.969 * b[2] + w * 0.153_852;
                b[3] = 0.8665 * b[3] + w * 0.310_485_6;
                b[4] = 0.55 * b[4] + w * 0.532_952_2;
                b[5] = -0.7616 * b[5] - w * 0.016_898;
                let pink = b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + w * 0.5362;
                b[6] = w * 0.115_926;
                0.1 * pink
            })
            .collect()
    }

    #[test]
    fn flat_is_the_monitor_bit_for_bit() {
        let mut lens = Lens::new(RATE, 256);
        let x = noise(1, 10_000);
        let mut block: Vec<f32> = x.iter().flat_map(|&s| [s, -s]).collect();
        let before = block.clone();
        lens.process_interleaved(&mut block, 2);
        assert_eq!(block, before);
    }

    #[test]
    fn every_lens_keeps_pink_noise_at_its_level() {
        let x = pink(3, 4 * 48_000);
        for profile in Profile::ALL {
            let mut lens = Lens::new(RATE, 512);
            lens.set_profile(profile);
            let (mut l, mut r) = (x.clone(), x.clone());
            lens.process(&mut l, &mut r);
            let change = analysis::rms_db(&l[48_000..]) - analysis::rms_db(&x[48_000..]);
            assert!(
                change.abs() < 3.0,
                "{profile:?} moved pink noise by {change} dB — the A/B would be a level change"
            );
            assert!(l.iter().chain(&r).all(|y| y.is_finite()));
        }
    }

    #[test]
    fn the_phone_and_the_small_speaker_are_one_box() {
        for profile in Profile::ALL {
            let mut lens = Lens::new(RATE, 512);
            lens.set_profile(profile);
            let (mut l, mut r) = (noise(4, 20_000), noise(5, 20_000));
            lens.process(&mut l, &mut r);
            assert_eq!(l[1_000..] == r[1_000..], profile.mono(), "{profile:?}");
        }
        // A phase-inverted pair cancels in a one-box speaker: what the mono fold is for.
        let mut lens = Lens::new(RATE, 512);
        lens.set_profile(Profile::Phone);
        let x = noise(6, 20_000);
        let (mut l, mut r) = (x.clone(), x.iter().map(|s| -s).collect::<Vec<_>>());
        lens.process(&mut l, &mut r);
        assert!(l[1_000..].iter().all(|y| y.abs() < 1e-6));
    }

    #[test]
    fn a_change_of_profile_never_clicks() {
        // A steady 1 kHz tone; the lens switched mid-block from flat to the phone and back. No
        // sample may jump more than a steady tone's own largest step allows, twice over.
        let tone: Vec<f32> = (0..48_000)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let t = i as f32 / RATE;
                0.5 * (std::f32::consts::TAU * 1_000.0 * t).sin()
            })
            .collect();
        let steady = tone
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f32, f32::max);
        let mut lens = Lens::new(RATE, 64);
        let mut block: Vec<f32> = tone.iter().flat_map(|&s| [s, s]).collect();
        for (n, piece) in block.chunks_mut(2 * 1_000).enumerate() {
            lens.set_profile(if n % 2 == 1 {
                Profile::Phone
            } else {
                Profile::Flat
            });
            lens.process_interleaved(piece, 2);
        }
        let left: Vec<f32> = block.chunks_exact(2).map(|f| f[0]).collect();
        let worst = left
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f32, f32::max);
        assert!(
            worst < 2.0 * steady,
            "a step of {worst} against a steady {steady}"
        );
    }

    #[test]
    fn a_profile_crosses_the_audio_thread_as_one_byte() {
        for profile in Profile::ALL {
            assert_eq!(Profile::from_index(profile.index()), profile);
        }
        assert_eq!(Profile::from_index(200), Profile::Flat);
    }

    #[test]
    fn a_mono_device_and_a_long_block_are_heard_too() {
        let mut lens = Lens::new(RATE, 16);
        lens.set_profile(Profile::Laptop);
        let mut mono = noise(8, 1_000);
        lens.process_interleaved(&mut mono, 1);
        assert!(mono.iter().all(|y| y.is_finite()));
        let mut six: Vec<f32> = noise(9, 6 * 500);
        let untouched: Vec<f32> = six.chunks_exact(6).map(|f| f[4]).collect();
        lens.process_interleaved(&mut six, 6);
        let after: Vec<f32> = six.chunks_exact(6).map(|f| f[4]).collect();
        assert_eq!(
            untouched, after,
            "only the first two channels are the monitor's"
        );
    }
}
