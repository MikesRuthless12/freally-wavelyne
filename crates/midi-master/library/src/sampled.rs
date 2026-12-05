//! **The producer's own samples, as voices** — a drum kit of their one-shots
//! and a simple sampler that plays one sample across the keyboard — rendered
//! offline, deterministically, into the same [`RenderedNotes`] the library's
//! instruments render into (tag `shared-v11`).
//!
//! ▶ **Why: Freally Flipcopy (its TASK-083N and TASK-083O).** A producer plays
//! a copy's parts through their own samples — *"drum kits + simple sampler"*,
//! the owner's answer — and a copy must sound exactly as its preview did
//! (Flipcopy's *Preview = copy*). Nothing here plays arbitrary PCM before this:
//! MIDI Master's sampler lives in its plugin, on the audio thread. The maths is
//! **that sampler's**, ported so the two products agree on what a one-shot
//! sounds like: linear interpolation; a step of
//! `source rate / output rate · 2^((semitones + cents / 100) / 12)`; a linear
//! attack and decay to the sustain in dB, then a linear release, a release of
//! zero meaning a 5 ms de-click; constant-power pan (`cos`/`sin`, −3 dB at the
//! centre); drums that ring out and a closed hat that chokes an open one.
//!
//! ⚠ **A pure addition**: nothing that already renders calls this, and no
//! existing output changes. ⛔ **No filesystem**, like the rest of the crate:
//! the caller decodes the file (through its own decode door) and hands over
//! the samples.
//!
//! **Deterministic:** no RNG, no clock, no hash-map iteration; voices are
//! started in note order and summed in that order, so the same inputs give the
//! same bytes on every machine.

use std::collections::BTreeMap;
use std::sync::Arc;

use engine::pattern::Lane;
use serde::{Deserialize, Serialize};
use synth::filter::{FilterMode, Svf};

use crate::audition::{lane_for_gm, ControlEvent, NoteEvent, RenderedNotes};
use crate::pad_tweaks::{db_to_linear, finite_or, Adsr, PadTweaks, MAX_GAIN_DB, MIN_GAIN_DB};

/// The longest sample a voice takes: ten minutes at 48 kHz. A producer's
/// one-shot is seconds; the bound is for a file that is not one.
pub const MAX_PCM_FRAMES: usize = 10 * 60 * 48_000;

/// The sampler's voices at once; a new note past them steals the oldest
/// (MIDI Master's sampler steals the oldest too).
pub const SAMPLER_VOICES: usize = 32;

/// MIDI Master's de-click: a release of zero is this many milliseconds.
pub const DECLICK_MS: f32 = 5.0;

/// A decoded sample, mono, at its own rate. ⛔ Every sample finite and the
/// length bounded, checked once here, so no voice can read past it or sum a
/// NaN into a render.
#[derive(Debug, Clone, PartialEq)]
pub struct Pcm {
    samples: Arc<[f32]>,
    rate: u32,
}

impl Pcm {
    pub fn new(samples: Vec<f32>, rate: u32) -> Result<Pcm, String> {
        if samples.is_empty() {
            return Err("the sample is empty".to_owned());
        }
        if samples.len() > MAX_PCM_FRAMES {
            return Err(format!("the sample is longer than {MAX_PCM_FRAMES} frames"));
        }
        if !(8_000..=384_000).contains(&rate) {
            return Err(format!("{rate} Hz is not a sample rate"));
        }
        if samples.iter().any(|s| !s.is_finite()) {
            return Err("the sample holds a value that is not a number".to_owned());
        }
        Ok(Pcm {
            samples: samples.into(),
            rate,
        })
    }

    /// A decoded file (`freally_encode`'s mono decode).
    pub fn from_decoded(decoded: freally_encode::wav_probe::DecodedAudio) -> Result<Pcm, String> {
        Pcm::new(decoded.samples, decoded.sample_rate)
    }

    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }
}

/// One pad of a producer's kit: their one-shot, as they shaped it.
#[derive(Debug, Clone, PartialEq)]
pub struct KitPad {
    pub pcm: Pcm,
    pub tweaks: PadTweaks,
}

/// A producer's drum kit: a one-shot per lane (kick, snare, clap, hats, toms,
/// percussion …). A drum note on a lane the kit has no pad for is counted in
/// [`RenderedNotes::unvoiced`], never guessed onto another pad — exactly as a
/// drum machine's missing voice is.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SampleKit {
    pub pads: BTreeMap<Lane, KitPad>,
}

/// The sampler's filter: off, or one state-variable filter per voice.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SamplerFilter {
    pub enabled: bool,
    pub mode: FilterMode,
    /// 20..=20,000 Hz.
    pub cutoff_hz: f32,
    /// 0..=1.
    pub res: f32,
}

impl Default for SamplerFilter {
    fn default() -> Self {
        SamplerFilter {
            enabled: false,
            mode: FilterMode::LowPass,
            cutoff_hz: 20_000.0,
            res: 0.0,
        }
    }
}

/// The simple sampler's controls (Flipcopy TASK-083K): tune, start, the
/// envelope, the filter and the level.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SamplerSettings {
    /// ±24.
    pub semis: i32,
    /// ±100.
    pub cents: i32,
    /// Where each note starts in the sample, 0..1 of its length.
    pub start: f32,
    pub adsr: Adsr,
    pub filter: SamplerFilter,
    /// [`MIN_GAIN_DB`]..=[`MAX_GAIN_DB`].
    pub gain_db: f32,
}

impl Default for SamplerSettings {
    fn default() -> Self {
        SamplerSettings {
            semis: 0,
            cents: 0,
            start: 0.0,
            adsr: Adsr::default(),
            filter: SamplerFilter::default(),
            gain_db: 0.0,
        }
    }
}

impl SamplerSettings {
    /// Held to their bounds: a NaN is the default, never a voice that sums one.
    pub fn clamped(&self) -> SamplerSettings {
        SamplerSettings {
            semis: self.semis.clamp(-24, 24),
            cents: self.cents.clamp(-100, 100),
            start: finite_or(self.start, 0.0).clamp(0.0, 0.99),
            adsr: self.adsr.clamped(),
            filter: SamplerFilter {
                enabled: self.filter.enabled,
                mode: self.filter.mode,
                cutoff_hz: finite_or(self.filter.cutoff_hz, 20_000.0).clamp(20.0, 20_000.0),
                res: finite_or(self.filter.res, 0.0).clamp(0.0, 1.0),
            },
            gain_db: finite_or(self.gain_db, 0.0).clamp(MIN_GAIN_DB, MAX_GAIN_DB),
        }
    }

    pub fn is_identity(&self) -> bool {
        *self == SamplerSettings::default()
    }
}

/// One sample across the keyboard: played at `root` it is itself.
#[derive(Debug, Clone, PartialEq)]
pub struct SamplerSound {
    pub pcm: Pcm,
    /// The note the sample sounds at, read from its pitch or set by the producer.
    pub root: u8,
    /// How far above `root` the sample really is, −50..50 cents.
    pub root_cents: f32,
    pub settings: SamplerSettings,
}

/// The envelope, in output frames.
#[derive(Debug, Clone, Copy)]
struct Envelope {
    attack: u32,
    decay: u32,
    sustain: f32,
    release: u32,
    shaped: bool,
}

impl Envelope {
    fn of(adsr: &Adsr, rate: f32) -> Envelope {
        let adsr = adsr.clamped();
        let frames = |ms: f32| ((f64::from(ms) / 1000.0) * f64::from(rate)) as u32;
        Envelope {
            attack: frames(adsr.attack_ms),
            decay: frames(adsr.decay_ms),
            sustain: db_to_linear(adsr.sustain_db),
            release: if adsr.release_ms > 0.0 {
                frames(adsr.release_ms).max(1)
            } else {
                frames(DECLICK_MS).max(1)
            },
            shaped: !adsr.is_identity(),
        }
    }

    /// The level `at` frames into a note still held.
    fn held(&self, at: u32) -> f32 {
        if at < self.attack {
            return at as f32 / self.attack as f32;
        }
        let after = at - self.attack;
        if after < self.decay {
            let k = after as f32 / self.decay as f32;
            return 1.0 + (self.sustain - 1.0) * k;
        }
        // an untouched envelope holds full level: its sustain is 0 dB, exactly
        // 1.0, so the hold is the sustain whatever was shaped
        self.sustain
    }
}

/// One voice to render: where it reads, how fast, how loud, how long.
struct Play<'a> {
    samples: &'a [f32],
    /// Read window, in source frames.
    from: usize,
    to: usize,
    /// Source frames a output frame.
    step: f64,
    /// Output frame it starts on.
    start: usize,
    /// Output frames it is held for; `None` rings out.
    gate: Option<usize>,
    /// Output frame a later note cuts it at (a choke, a steal).
    cut: Option<usize>,
    gain_l: f32,
    gain_r: f32,
    envelope: Envelope,
    /// Fades in source frames from each end of the window.
    fade_in: f32,
    fade_out: f32,
    filter: Option<SamplerFilter>,
}

impl Play<'_> {
    /// Sum the voice into `left`/`right`, growing them as needed.
    fn render(&self, rate: f32, left: &mut Vec<f32>, right: &mut Vec<f32>) {
        let mut pos = self.from as f64;
        let mut svf = Svf::default();
        let mut out = self.start;
        let mut released_at: Option<(usize, f32)> = None;
        let mut level = 0.0f32;
        let mut n = 0u32;
        loop {
            let index = pos as usize;
            if index + 1 >= self.to && released_at.is_none() {
                // the end of the window: a shaped voice ramps off, an
                // untouched one is done (MIDI Master's rule)
                if !self.envelope.shaped {
                    break;
                }
                released_at = Some((out, level));
            }
            let gate_open =
                self.gate.is_none_or(|g| out < self.start + g) && self.cut.is_none_or(|c| out < c);
            if released_at.is_none() && !gate_open {
                released_at = Some((out, level));
            }
            level = match released_at {
                None => self.envelope.held(n),
                Some((at, from)) => {
                    let k = (out - at) as f32 / self.envelope.release as f32;
                    if k >= 1.0 {
                        break;
                    }
                    from * (1.0 - k)
                }
            };
            let (a, b) = if index + 1 >= self.to {
                (self.to - 1, self.to - 1)
            } else {
                (index, index + 1)
            };
            let frac = (pos - index as f64) as f32;
            let mut value = (self.samples[a] + (self.samples[b] - self.samples[a]) * frac) * level;
            // the fades are positions in the sample, from each end of the window
            if self.fade_in > 0.0 {
                let played = (pos - self.from as f64) as f32;
                if played < self.fade_in {
                    value *= played / self.fade_in;
                }
            }
            if self.fade_out > 0.0 {
                let left_over = (self.to as f64 - pos) as f32;
                if left_over < self.fade_out {
                    value *= (left_over / self.fade_out).max(0.0);
                }
            }
            if let Some(filter) = self.filter {
                value = svf.process(value, filter.cutoff_hz, filter.res, 0.0, rate, filter.mode);
            }
            if left.len() <= out {
                left.resize(out + 1, 0.0);
                right.resize(out + 1, 0.0);
            }
            left[out] += value * self.gain_l;
            right[out] += value * self.gain_r;
            out += 1;
            n += 1;
            if released_at.is_none() {
                pos += self.step;
            }
        }
    }
}

/// Constant power, −3 dB at the centre: MIDI Master's sampler's pan.
fn pan_gains(pan: f32, gain: f32) -> (f32, f32) {
    let angle = (finite_or(pan, 0.0).clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (gain * angle.cos(), gain * angle.sin())
}

fn seconds_to_frames(seconds: f64, rate: f32) -> usize {
    // ⛔ A time that is not a number is no frame count (Gemini's review, S-24): an
    // infinite one became `usize::MAX` frames, and the buffer was grown to it.
    let frames = (seconds.max(0.0) * f64::from(rate)).round();
    if frames.is_finite() {
        frames as usize
    } else {
        0
    }
}

/// The slowest a voice reads its sample: past thirteen octaves down.
const MIN_STEP: f64 = 1e-4;

/// The step a voice reads its sample at, or `None` when it is no step at all.
///
/// ⛔ Gemini's review (2026-12-01), S-24: a `NaN` in the root's cents or the bend, or
/// a pitch far enough down, made the step `NaN` or zero, so the voice never moved
/// through its sample: `NaN` samples, and a note held for ever that never ended.
fn voice_step(src: f32, rate: f32, semis: f64) -> Option<f64> {
    let step = f64::from(src) / f64::from(rate) * 2f64.powf(semis / 12.0);
    (step.is_finite() && step > 0.0).then_some(step.max(MIN_STEP))
}

/// Renders the producer's own samples.
#[derive(Debug, Clone, Copy)]
pub struct SampleRenderer {
    rate: f32,
}

impl SampleRenderer {
    pub fn new(rate: f32) -> Self {
        SampleRenderer { rate }
    }

    pub fn sample_rate(&self) -> f32 {
        self.rate
    }

    pub fn set_sample_rate(&mut self, rate: f32) {
        self.rate = rate;
    }

    /// **A drum part through the producer's kit**: each note to its lane's pad
    /// (`lane_for_gm`), ringing out; a closed or pedal hat chokes an open one;
    /// `tail_secs` after the last note's start at least.
    pub fn render_kit(
        &self,
        kit: &SampleKit,
        notes: &[NoteEvent],
        tail_secs: f32,
    ) -> RenderedNotes {
        let mut order: Vec<&NoteEvent> = notes.iter().collect();
        order.sort_by(|a, b| a.at.total_cmp(&b.at).then(a.pitch.cmp(&b.pitch)));
        let mut unvoiced = 0;
        let mut plays: Vec<(Lane, Play<'_>)> = Vec::new();
        for note in order {
            let Some((lane, pad)) =
                lane_for_gm(note.pitch).and_then(|l| kit.pads.get(&l).map(|p| (l, p)))
            else {
                unvoiced += 1;
                continue;
            };
            let start = seconds_to_frames(note.at, self.rate);
            // a closed hat chokes the open one under it: one hat, one state
            if matches!(lane, Lane::ClosedHat | Lane::PedalHat) {
                for (held, play) in &mut plays {
                    if *held == Lane::OpenHat && play.cut.is_none_or(|c| c > start) {
                        play.cut = Some(start);
                    }
                }
            }
            let tweaks = pad.tweaks.clamped();
            let len = pad.pcm.samples.len();
            let from = ((tweaks.trim_start * len as f32) as usize).min(len - 1);
            let to = ((tweaks.trim_end * len as f32) as usize).clamp(from + 1, len);
            let semis = f64::from(tweaks.semis) + f64::from(tweaks.cents) / 100.0;
            // ⛔ The pad's Normalize, over its trimmed window, as MIDI Master's
            // sampler measures it (found by the RC mark, 2026-11-12): the port
            // read every tweak but this one. Off, it is exactly 1.0.
            let normalize =
                tweaks.normalize_gain(&pad.pcm.samples, &tweaks.shape_for(len, pad.pcm.rate));
            let gain =
                db_to_linear(tweaks.gain_db) * normalize * f32::from(note.velocity.clamp(1, 127))
                    / 127.0;
            let (gain_l, gain_r) = pan_gains(tweaks.pan, gain);
            let src = pad.pcm.rate as f32;
            let Some(step) = voice_step(src, self.rate, semis) else {
                continue;
            };
            plays.push((
                lane,
                Play {
                    samples: &pad.pcm.samples,
                    from,
                    to,
                    step,
                    start,
                    // ⛔ drums ring out, whatever the note's length
                    gate: None,
                    cut: None,
                    gain_l,
                    gain_r,
                    envelope: Envelope::of(&tweaks.adsr, self.rate),
                    fade_in: tweaks.fade_in_s * src,
                    fade_out: tweaks.fade_out_s * src,
                    filter: None,
                },
            ));
        }
        let mut left = Vec::new();
        let mut right = Vec::new();
        for (_, play) in &plays {
            play.render(self.rate, &mut left, &mut right);
        }
        finish(left, right, notes, self.rate, tail_secs, unvoiced)
    }

    /// **A pitched part through one sample across the keyboard** (the simple
    /// sampler): each note repitched from the sample's root by resampling,
    /// shaped by the envelope and the filter, held while the note is (and the
    /// pedal), and bent by the wheel as it stands at the note's start.
    /// ⚠ No multi-sampling, no velocity layers, no loop: a note longer than the
    /// sample ends with the sample.
    pub fn render_sampler(
        &self,
        sound: &SamplerSound,
        notes: &[NoteEvent],
        controls: &[ControlEvent],
        tail_secs: f32,
    ) -> RenderedNotes {
        let settings = sound.settings.clamped();
        let mut order: Vec<&NoteEvent> = notes.iter().collect();
        order.sort_by(|a, b| a.at.total_cmp(&b.at).then(a.pitch.cmp(&b.pitch)));
        let mut controls: Vec<ControlEvent> = controls.to_vec();
        controls.sort_by(|a, b| at_of(a).total_cmp(&at_of(b)));
        let bend_at = |t: f64| {
            controls
                .iter()
                .rev()
                .find_map(|c| match *c {
                    ControlEvent::PitchBend { at, semitones }
                        if at <= t && semitones.is_finite() =>
                    {
                        Some(semitones)
                    }
                    _ => None,
                })
                .unwrap_or(0.0)
        };
        // a note released under the pedal is held until the pedal lifts
        let release_at = |end: f64| {
            let mut down = false;
            for c in &controls {
                if let ControlEvent::Sustain { at, down: d } = *c {
                    if at > end {
                        if down && !d {
                            return at;
                        }
                    } else {
                        down = d;
                    }
                }
            }
            if down {
                f64::INFINITY
            } else {
                end
            }
        };
        let len = sound.pcm.samples.len();
        let from = ((settings.start * len as f32) as usize).min(len - 1);
        let src = sound.pcm.rate as f32;
        let gain = db_to_linear(settings.gain_db);
        let mut plays: Vec<Play<'_>> = Vec::new();
        for note in order {
            let start = seconds_to_frames(note.at, self.rate);
            // past the voices: the oldest still sounding is stolen, de-clicked
            let sounding: Vec<usize> = plays
                .iter()
                .enumerate()
                .filter(|(_, p)| p.cut.is_none_or(|c| c > start))
                .map(|(i, _)| i)
                .collect();
            if sounding.len() >= SAMPLER_VOICES {
                plays[sounding[0]].cut = Some(start);
            }
            let semis = f64::from(note.pitch) - f64::from(sound.root)
                + f64::from(settings.semis)
                + (f64::from(settings.cents) - f64::from(sound.root_cents)) / 100.0
                + f64::from(bend_at(note.at));
            let held = release_at(note.at + note.hold.max(0.0));
            let gate = if held.is_finite() {
                Some(seconds_to_frames(held - note.at, self.rate).max(1))
            } else {
                None
            };
            let velocity = f32::from(note.velocity.clamp(1, 127)) / 127.0;
            let Some(step) = voice_step(src, self.rate, semis) else {
                continue;
            };
            plays.push(Play {
                samples: &sound.pcm.samples,
                from,
                to: len,
                step,
                start,
                gate: Some(gate.unwrap_or(usize::MAX / 4)),
                cut: None,
                gain_l: gain * velocity,
                gain_r: gain * velocity,
                envelope: Envelope {
                    // a gated note always closes with a release
                    shaped: true,
                    ..Envelope::of(&settings.adsr, self.rate)
                },
                fade_in: 0.0,
                fade_out: 0.0,
                filter: settings.filter.enabled.then_some(settings.filter),
            });
        }
        let mut left = Vec::new();
        let mut right = Vec::new();
        for play in &plays {
            play.render(self.rate, &mut left, &mut right);
        }
        finish(left, right, notes, self.rate, tail_secs, 0)
    }
}

fn at_of(control: &ControlEvent) -> f64 {
    match *control {
        ControlEvent::PitchBend { at, .. } | ControlEvent::Sustain { at, .. } => at,
    }
}

/// The render at least as long as the music and its tail.
fn finish(
    mut left: Vec<f32>,
    mut right: Vec<f32>,
    notes: &[NoteEvent],
    rate: f32,
    tail_secs: f32,
    unvoiced: usize,
) -> RenderedNotes {
    let end = notes
        .iter()
        .map(|n| n.at + n.hold.max(0.0))
        .fold(0.0f64, f64::max);
    let frames = seconds_to_frames(end + f64::from(tail_secs.max(0.0)), rate);
    if left.len() < frames {
        left.resize(frames, 0.0);
        right.resize(frames, 0.0);
    }
    RenderedNotes {
        left,
        right,
        unvoiced,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn note(at: f64, hold: f64, pitch: u8) -> NoteEvent {
        NoteEvent {
            at,
            hold,
            pitch,
            velocity: 127,
        }
    }

    /// A decaying 440 Hz tone, half a second.
    fn tone(rate: u32) -> Pcm {
        let n = rate as usize / 2;
        Pcm::new(
            (0..n)
                .map(|i| {
                    let t = i as f32 / rate as f32;
                    (t * 440.0 * std::f32::consts::TAU).sin() * (1.0 - i as f32 / n as f32)
                })
                .collect(),
            rate,
        )
        .unwrap()
    }

    fn kit() -> SampleKit {
        let mut pads = BTreeMap::new();
        for lane in [Lane::Kick, Lane::Snare, Lane::ClosedHat, Lane::OpenHat] {
            pads.insert(
                lane,
                KitPad {
                    pcm: tone(48_000),
                    tweaks: PadTweaks::default(),
                },
            );
        }
        SampleKit { pads }
    }

    #[test]
    fn a_sample_is_finite_bounded_and_at_a_real_rate() {
        assert!(Pcm::new(vec![], 48_000).is_err());
        assert!(Pcm::new(vec![f32::NAN], 48_000).is_err());
        assert!(Pcm::new(vec![0.0], 7).is_err());
        assert!(Pcm::new(vec![0.0; 4], 44_100).is_ok());
    }

    /// ⛔ An untouched pad, at the output's own rate, is the sample — scaled by
    /// the centre's −3 dB pan — sample for sample.
    #[test]
    fn an_untouched_pad_plays_its_sample_exactly() {
        let out = SampleRenderer::new(RATE).render_kit(&kit(), &[note(0.0, 0.1, 36)], 0.0);
        let pcm = tone(48_000);
        let centre = std::f32::consts::FRAC_1_SQRT_2;
        assert_eq!(out.unvoiced, 0);
        for i in [0usize, 1, 1000, 12_345] {
            assert!(
                (out.left[i] - pcm.samples()[i] * centre).abs() < 1e-6,
                "{i}"
            );
            assert!((out.right[i] - out.left[i]).abs() < 1e-6);
        }
        // and drums ring out past the note's length
        assert!(out.left.len() >= pcm.samples().len() - 1);
    }

    /// ⚠ An untouched envelope is full level from the first frame to the last:
    /// what `Envelope::held` rests on since it stopped special-casing it.
    #[test]
    fn an_untouched_envelope_holds_full_level() {
        let envelope = Envelope::of(&Adsr::default(), RATE);
        assert!(!envelope.shaped);
        for at in [0u32, 1, 1_000, u32::MAX] {
            assert_eq!(envelope.held(at), 1.0, "frame {at}");
        }
    }

    /// ⛔ **A pad's Normalize is heard** (found by the RC mark, 2026-11-12).
    /// The port read every tweak but this one, so the toggle did nothing here
    /// while MIDI Master's sampler brought the same pad up to full scale.
    #[test]
    fn a_normalized_pad_reaches_full_scale() {
        let quiet = Pcm::new(
            tone(48_000).samples().iter().map(|s| s * 0.25).collect(),
            48_000,
        )
        .expect("a quiet sample");
        let peak = synth::peak(quiet.samples());
        let kit_of = |normalize: bool| SampleKit {
            pads: BTreeMap::from([(
                Lane::Kick,
                KitPad {
                    pcm: quiet.clone(),
                    tweaks: PadTweaks {
                        normalize,
                        ..PadTweaks::default()
                    },
                },
            )]),
        };
        let render = |normalize: bool| {
            let out = SampleRenderer::new(RATE).render_kit(
                &kit_of(normalize),
                &[note(0.0, 0.1, 36)],
                0.0,
            );
            synth::peak(&out.left)
        };
        let (plain, normalized) = (render(false), render(true));
        assert!(
            (normalized / plain - 1.0 / peak).abs() < 1e-3,
            "Normalize lifted the pad by {} where its peak asks for {}",
            normalized / plain,
            1.0 / peak
        );
    }

    #[test]
    fn a_note_on_a_lane_the_kit_has_no_pad_for_is_counted_never_guessed() {
        let out = SampleRenderer::new(RATE).render_kit(&kit(), &[note(0.0, 0.1, 49)], 0.0);
        assert_eq!(out.unvoiced, 1);
        assert!(out.left.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn a_closed_hat_chokes_the_open_one() {
        let open = SampleRenderer::new(RATE).render_kit(&kit(), &[note(0.0, 0.1, 46)], 0.0);
        let choked = SampleRenderer::new(RATE).render_kit(
            &kit(),
            &[note(0.0, 0.1, 46), note(0.1, 0.05, 42)],
            0.0,
        );
        // the open hat alone, past the choke and its de-click, is silent then
        let after = (0.1 * RATE) as usize + 400;
        let open_alone = open.left[after];
        assert!(open_alone.abs() > 0.0);
        let closed_alone =
            SampleRenderer::new(RATE).render_kit(&kit(), &[note(0.1, 0.05, 42)], 0.0);
        assert!((choked.left[after] - closed_alone.left[after]).abs() < 1e-6);
    }

    /// ⛔ Played at its root, at the output's rate, with nothing set, the
    /// sampler plays the sample — until the note ends and its 5 ms de-click.
    /// ⛔ Gemini's review (2026-12-01), S-24: a `NaN` in the root's cents (or a pitch
    /// far enough down) made the voice's step `NaN` or zero: its samples came out `NaN`,
    /// and a note held for ever never ended. Such a voice is not played; a time that is
    /// not a number is no frame count.
    #[test]
    fn a_voice_whose_step_is_not_a_number_is_not_played() {
        let sound = SamplerSound {
            pcm: tone(48_000),
            root: 69,
            root_cents: f32::NAN,
            settings: SamplerSettings::default(),
        };
        let renderer = SampleRenderer::new(RATE);
        let out = renderer.render_sampler(&sound, &[note(0.0, 0.25, 69)], &[], 0.1);
        assert!(
            out.left.iter().all(|s| s.is_finite()),
            "NaN reached the samples"
        );
        let held_for_ever =
            renderer.render_sampler(&sound, &[note(0.0, f64::INFINITY, 69)], &[], 0.1);
        assert!(held_for_ever.left.iter().all(|s| s.is_finite()));
        assert_eq!(seconds_to_frames(f64::INFINITY, RATE), 0);
        assert_eq!(seconds_to_frames(f64::NAN, RATE), 0);
    }

    #[test]
    fn the_sampler_at_its_root_plays_the_sample() {
        let sound = SamplerSound {
            pcm: tone(48_000),
            root: 69,
            root_cents: 0.0,
            settings: SamplerSettings::default(),
        };
        let out =
            SampleRenderer::new(RATE).render_sampler(&sound, &[note(0.0, 0.25, 69)], &[], 0.1);
        for i in [0usize, 1, 5_000, 11_000] {
            assert!((out.left[i] - sound.pcm.samples()[i]).abs() < 1e-6, "{i}");
        }
        let release = (0.25 * RATE) as usize + (DECLICK_MS / 1000.0 * RATE) as usize + 2;
        assert!(out.left[release..].iter().all(|s| *s == 0.0), "released");
    }

    #[test]
    fn an_octave_up_reads_the_sample_twice_as_fast() {
        let sound = SamplerSound {
            pcm: tone(48_000),
            root: 60,
            root_cents: 0.0,
            settings: SamplerSettings::default(),
        };
        let out = SampleRenderer::new(RATE).render_sampler(&sound, &[note(0.0, 0.1, 72)], &[], 0.0);
        // frame i reads source frame 2i
        for i in [10usize, 100, 1000] {
            assert!(
                (out.left[i] - sound.pcm.samples()[2 * i]).abs() < 1e-5,
                "{i}"
            );
        }
    }

    #[test]
    fn the_same_inputs_render_the_same_bytes() {
        let sound = SamplerSound {
            pcm: tone(44_100),
            root: 60,
            root_cents: 12.0,
            settings: SamplerSettings {
                semis: 3,
                adsr: Adsr {
                    attack_ms: 10.0,
                    decay_ms: 50.0,
                    sustain_db: -6.0,
                    release_ms: 80.0,
                },
                filter: SamplerFilter {
                    enabled: true,
                    mode: FilterMode::LowPass,
                    cutoff_hz: 2_000.0,
                    res: 0.3,
                },
                ..SamplerSettings::default()
            },
        };
        let notes = [note(0.0, 0.2, 60), note(0.1, 0.3, 64), note(0.15, 0.1, 67)];
        let r = SampleRenderer::new(RATE);
        assert_eq!(
            r.render_sampler(&sound, &notes, &[], 0.5),
            r.render_sampler(&sound, &notes, &[], 0.5)
        );
        assert_eq!(
            r.render_kit(&kit(), &notes, 0.5),
            r.render_kit(&kit(), &notes, 0.5)
        );
    }

    #[test]
    fn the_pedal_holds_a_released_note_until_it_lifts() {
        let sound = SamplerSound {
            pcm: tone(48_000),
            root: 69,
            root_cents: 0.0,
            settings: SamplerSettings::default(),
        };
        let pedal = [
            ControlEvent::Sustain {
                at: 0.0,
                down: true,
            },
            ControlEvent::Sustain {
                at: 0.3,
                down: false,
            },
        ];
        let dry = SampleRenderer::new(RATE).render_sampler(&sound, &[note(0.0, 0.1, 69)], &[], 0.3);
        let held =
            SampleRenderer::new(RATE).render_sampler(&sound, &[note(0.0, 0.1, 69)], &pedal, 0.3);
        let at = (0.2 * RATE) as usize;
        assert_eq!(dry.left[at], 0.0);
        assert!(held.left[at].abs() > 0.0);
    }

    #[test]
    fn settings_out_of_bounds_are_held_to_them() {
        let wild = SamplerSettings {
            semis: 99,
            cents: -999,
            start: f32::NAN,
            gain_db: 80.0,
            ..SamplerSettings::default()
        }
        .clamped();
        assert_eq!(
            (wild.semis, wild.cents, wild.start, wild.gain_db),
            (24, -100, 0.0, MAX_GAIN_DB)
        );
        assert!(SamplerSettings::default().is_identity());
    }
}
