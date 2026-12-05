//! Tune, whole (PRD FR-040–FR-043): the voice read, its key found, its
//! correction worked out and the voice re-pitched — one sample in, one out,
//! the mode's latency behind.
//!
//! Each reading of the detector ([`crate::detect`]) is a step: when it was
//! (the middle of its window), whether it was voiced, and the shift the
//! corrector ([`crate::correct`]) wants there, in the key Auto Key
//! ([`crate::key`]) has settled on — or the key set, or chromatic. The
//! shifter ([`crate::psola`]) renders the moment `latency` frames back, and
//! takes its voicing and its shift from the steps either side of that moment;
//! in Mix those steps have been read from audio on both sides of it.

use crate::correct::{Corrector, Settings};
use crate::detect::{Detector, Frame};
use crate::key::AutoKey;
use crate::modes::Mode;
use crate::psola::{Psola, Synth};
use crate::ring::Recent;
use crate::scale::{Key, CHROMATIC};

/// How many steps are kept: Mix's latency is under four readings.
const STEPS: usize = 16;

/// Which notes Tune pulls the voice to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyMode {
    /// The key Auto Key hears (chromatic until it settles).
    #[default]
    Auto,
    /// A key the producer chose.
    Fixed(Key),
    /// Every semitone: the nearest note.
    Chromatic,
}

/// One reading, with the correction for it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Step {
    at: f64,
    voiced: bool,
    /// The shift, as the ratio of output pitch to input (worked out once a
    /// reading, never a sample).
    ratio: f32,
}

/// What Tune is doing now, for the editor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Readout {
    /// Whether a pitch is heard at all.
    pub voiced: bool,
    /// The pitch sung and the pitch out, as MIDI numbers (NaN: none).
    pub sung: f32,
    /// The pitch out, as a MIDI number (NaN: none).
    pub out: f32,
    /// The note it is pulled to.
    pub target: Option<i32>,
    /// Auto Key's key, once settled.
    pub heard_key: Option<Key>,
    /// Seconds sung while Auto Key has no key (`AutoKey::unsettled`).
    pub unsettled: f32,
}

impl Default for Readout {
    fn default() -> Self {
        Self {
            voiced: false,
            sung: f32::NAN,
            out: f32::NAN,
            target: None,
            heard_key: None,
            unsettled: 0.0,
        }
    }
}

/// The road every re-pitched voice takes: read, stepped, re-pitched. Tune
/// asks it for the corrector's shift at each reading; the Shifter for a fixed
/// one.
#[derive(Debug, Clone)]
pub struct Repitch {
    sample_rate: f32,
    mode: Mode,
    detector: Detector,
    psola: Psola,
    steps: Recent<Step, STEPS>,
    /// The newest reading's period (0: unvoiced): where the pitch marks are
    /// being laid.
    period: f32,
    /// Input frames taken.
    taken: u64,
    /// The formant ratio every grain is read at (1 keeps the formants).
    formant: f32,
}

impl Repitch {
    /// At `sample_rate` in `mode` (allocates: off the audio thread; sized for
    /// Mix, so a mode change never allocates).
    pub fn new(sample_rate: f32, mode: Mode) -> Self {
        let mix = Mode::Mix;
        let mut r = Self {
            sample_rate,
            mode,
            detector: Detector::new(sample_rate, mode.hop(sample_rate)),
            psola: Psola::new(sample_rate, mix.latency(sample_rate)),
            steps: Recent::default(),
            period: 0.0,
            taken: 0,
            formant: 1.0,
        };
        r.set_mode(mode);
        r
    }

    /// The sample rate it was built for.
    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// Mix or Tracking; clears what it holds (never allocates).
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.detector.set_hop(mode.hop(self.sample_rate));
        self.psola.set_mode(mode.latency(self.sample_rate));
        self.reset();
    }

    /// Mix or Tracking.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The frames of latency it adds.
    pub fn latency(&self) -> usize {
        self.psola.latency()
    }

    /// The formant ratio (1 keeps them; 2 an octave up).
    pub fn set_formant(&mut self, ratio: f32) {
        self.formant = ratio;
    }

    /// Forget everything heard.
    pub fn reset(&mut self) {
        self.detector.reset();
        self.psola.reset();
        self.steps.clear();
        self.period = 0.0;
        self.taken = 0;
    }

    /// The voicing and pitch ratio at `t` (input frames): between the steps
    /// either side of it, or the nearest one.
    fn at(&self, t: f64) -> (bool, f32) {
        let Some(newest) = self.steps.get(0) else {
            return (false, 1.0);
        };
        if t >= newest.at {
            return (newest.voiced, newest.ratio);
        }
        let mut newer = newest;
        for older in self.steps.iter().skip(1) {
            if t >= older.at {
                let span = (newer.at - older.at).max(1.0);
                let k = ((t - older.at) / span) as f32;
                let voiced = if k < 0.5 { older.voiced } else { newer.voiced };
                // a shift glides only within a voiced run
                let ratio = if older.voiced && newer.voiced {
                    older.ratio + (newer.ratio - older.ratio) * k
                } else if voiced {
                    if k < 0.5 {
                        older.ratio
                    } else {
                        newer.ratio
                    }
                } else {
                    1.0
                };
                return (voiced, ratio);
            }
            newer = older;
        }
        (newer.voiced, newer.ratio)
    }

    /// Process `channels` (one or two) in place: `shift(reading, seconds)` is
    /// asked, at each reading, the semitones wanted there, and `mix()`, at
    /// each frame, how much of the re-pitched voice is heard against the voice
    /// as it was (0–1).
    pub fn process(
        &mut self,
        channels: &mut [&mut [f32]],
        mut shift: impl FnMut(&Frame, f32) -> f32,
        mut mix: impl FnMut() -> f32,
    ) {
        let n = channels.len().min(2);
        if n == 0 {
            return;
        }
        let frames = channels.iter().map(|c| c.len()).min().unwrap_or(0);
        let latency = self.psola.latency() as f64;
        let dt = self.detector.hop() as f32 / self.sample_rate;
        for i in 0..frames {
            let input = [channels[0][i], channels[n - 1][i]];
            let mono = if n == 2 {
                0.5 * (input[0] + input[1])
            } else {
                input[0]
            };
            if let Some(f) = self.detector.push(mono) {
                self.period = if f.voiced { f.period } else { 0.0 };
                self.steps.push(Step {
                    at: f.at,
                    voiced: f.voiced,
                    ratio: (shift(&f, dt) / 12.0).exp2(),
                });
            }
            let u = self.taken as f64 - latency;
            self.taken += 1;
            let (voiced, ratio) = self.at(u);
            let synth = Synth {
                voiced,
                ratio,
                formant: self.formant,
                mix: mix(),
            };
            let out = self.psola.tick(input, n, self.period, &synth);
            for (c, ch) in channels.iter_mut().enumerate().take(n) {
                ch[i] = out[c];
            }
        }
    }
}

/// What the newest reading said, for the [`Readout`] (Auto Key's part is read
/// from Auto Key itself).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Said {
    voiced: bool,
    sung: f32,
    out: f32,
    target: Option<i32>,
}

impl Default for Said {
    fn default() -> Self {
        Self {
            voiced: false,
            sung: f32::NAN,
            out: f32::NAN,
            target: None,
        }
    }
}

/// Tune.
#[derive(Debug, Clone)]
pub struct Tuner {
    repitch: Repitch,
    corrector: Corrector,
    auto: AutoKey,
    key: KeyMode,
    settings: Settings,
    said: Said,
}

impl Tuner {
    /// Tune at `sample_rate` in `mode` (allocates: off the audio thread; sized
    /// for Mix, so a mode change never allocates).
    pub fn new(sample_rate: f32, mode: Mode) -> Self {
        Self {
            repitch: Repitch::new(sample_rate, mode),
            corrector: Corrector::default(),
            auto: AutoKey::default(),
            key: KeyMode::Auto,
            settings: Settings::default(),
            said: Said::default(),
        }
    }

    /// Mix or Tracking; clears what it holds (never allocates).
    pub fn set_mode(&mut self, mode: Mode) {
        self.repitch.set_mode(mode);
        self.corrector.reset();
        self.said = Said::default();
    }

    /// Mix or Tracking.
    pub fn mode(&self) -> Mode {
        self.repitch.mode()
    }

    /// The frames of latency Tune adds.
    pub fn latency(&self) -> usize {
        self.repitch.latency()
    }

    /// Takes the editor's settings (from the next reading).
    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }

    /// Which notes it pulls to (from the next reading).
    pub fn set_key(&mut self, key: KeyMode) {
        self.key = key;
    }

    /// The key setting it pulls to.
    pub fn key_mode(&self) -> KeyMode {
        self.key
    }

    /// What it is doing now, for the editor.
    pub fn readout(&self) -> Readout {
        let Said {
            voiced,
            sung,
            out,
            target,
        } = self.said;
        Readout {
            voiced,
            sung,
            out,
            target,
            heard_key: self.auto.key(),
            unsettled: self.auto.unsettled(),
        }
    }

    /// Forget everything heard but the key Auto Key settled on, which is the
    /// song's and not the take's.
    pub fn reset(&mut self) {
        self.repitch.reset();
        self.corrector.reset();
        self.said = Said::default();
    }

    /// What Auto Key has heard, to carry into the Tune that replaces this one.
    pub fn heard(&self) -> AutoKey {
        self.auto
    }

    /// Carry on from what another Tune's Auto Key heard.
    pub fn hear(&mut self, auto: AutoKey) {
        self.auto = auto;
    }

    /// Process `channels` (one or two, of equal length) in place.
    pub fn process(&mut self, channels: &mut [&mut [f32]]) {
        let Self {
            repitch,
            corrector,
            auto,
            key,
            settings,
            said,
        } = self;
        let rate = repitch.sample_rate();
        repitch.process(
            channels,
            |f, dt| {
                let midi = f.voiced_midi(rate);
                auto.add(midi, f.clarity, dt);
                let key = match *key {
                    KeyMode::Fixed(k) => k,
                    KeyMode::Chromatic => CHROMATIC,
                    KeyMode::Auto => auto.key().unwrap_or(CHROMATIC),
                };
                let shift = corrector.next(midi, &key, settings, dt);
                *said = Said {
                    voiced: f.voiced,
                    sung: midi.unwrap_or(f32::NAN),
                    out: midi.map_or(f32::NAN, |m| m + shift),
                    target: corrector.target(),
                };
                shift
            },
            || 1.0,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus;
    use crate::scale::Scale;

    const RATE: f32 = 48_000.0;

    fn tuned(x: &[f32], mode: Mode, key: KeyMode, retune_ms: f32) -> Vec<f32> {
        let mut t = Tuner::new(RATE, mode);
        t.set_key(key);
        t.set_settings(Settings {
            retune_ms,
            ..Settings::default()
        });
        let mut out = x.to_vec();
        for chunk in out.chunks_mut(256) {
            t.process(&mut [chunk]);
        }
        out
    }

    #[test]
    fn mix_and_tracking_report_their_latency() {
        assert_eq!(Tuner::new(RATE, Mode::Mix).latency(), 1_008);
        let mut t = Tuner::new(RATE, Mode::Mix);
        t.set_mode(Mode::Tracking);
        assert_eq!(t.latency(), 192);
    }

    /// An impulse in silence comes out exactly `latency` late in both modes.
    #[test]
    fn the_dry_path_is_delayed_by_the_latency() {
        for mode in [Mode::Mix, Mode::Tracking] {
            let mut x = vec![0.0f32; 4_800];
            x[100] = 1.0;
            let out = tuned(&x, mode, KeyMode::Chromatic, 0.0);
            let at = out.iter().position(|&v| v == 1.0);
            assert_eq!(at, Some(100 + mode.latency(RATE)), "{mode:?}");
        }
    }

    /// A voice sung 35 cents flat of A, held, lands on A at retune 0 — within
    /// ±5 cents (FR-041).
    #[test]
    fn a_flat_note_lands_on_its_note() {
        let voice = corpus::sing(&corpus::held(57.0, -35.0, 1.5, corpus::AH, 5), RATE);
        let key = KeyMode::Fixed(Key {
            tonic: 9,
            scale: Scale::Minor,
        });
        let out = tuned(&voice.audio, Mode::Mix, key, 0.0);
        let read = corpus::pitches(&out[24_000..], RATE);
        assert!(read.len() > 50);
        for m in &read[10..] {
            let cents = 100.0 * (m - 57.0);
            assert!(cents.abs() < 5.0, "{cents:.2} cents");
        }
    }
}
