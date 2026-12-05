//! A reference song's sounds, rebuilt as MIDI Master patches (TASK-243).
//!
//! Each line the reading found (the bass, the lead, a counter-line) is turned
//! into one estimate of its sound: the notes it plays most, cut from the song's
//! harmonic half and median-stacked, so whatever sits under them varies away.
//! The estimate is given a **role** by rule (sub, bass, lead, pluck, bell,
//! keys, pad) from how it starts, how it dies and where its energy sits. Then:
//! - a synth role is **fitted** as a wavetable patch by `freally_match`: its
//!   wave, filter, envelope and detune;
//! - a played role (keys, a bell) is matched to the **nearest factory
//!   instrument**, which is a better piano than any fit.
//!
//! ⛔⛔ **The rules this keeps** (Phase 6.7): rebuilt from knobs, never from
//! the recording (rule 1): the estimate is only compared against; the reading's
//! audio stays in memory (rule 2); a sung line is never matched (rule 8): the
//! reading reports it and gives no lead to match; and a sound is named for its
//! role and a number, never for the song (rule 5).

use serde::{Deserialize, Serialize};
use synth::patch::Patch;

use crate::audition::{NoteEvent, NoteRenderer, Toner};
use crate::presets::generator::wt;
use crate::presets::{Genre, Instrument, PresetId};

/// What a sound does in a song, decided by rule from how it behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SoundRole {
    Sub,
    Bass,
    Lead,
    Pluck,
    Bell,
    Keys,
    Pad,
}

impl SoundRole {
    /// The name a matched sound is given: the role and a number, never the song.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Sub => "Matched Sub",
            Self::Bass => "Matched Bass",
            Self::Lead => "Matched Lead",
            Self::Pluck => "Matched Pluck",
            Self::Bell => "Matched Bell",
            Self::Keys => "Matched Keys",
            Self::Pad => "Matched Pad",
        }
    }

    /// Whether a factory instrument is the better match than a fitted synth.
    fn played(self) -> bool {
        matches!(self, Self::Keys | Self::Bell)
    }
}

/// How a matched sound is made again.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum SoundRecipe {
    /// A fitted wavetable patch.
    Patch { patch: Box<Patch> },
    /// A factory instrument, by its address.
    Factory { preset: String },
}

/// One sound the song was found to use, rebuilt.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchedSound {
    pub role: SoundRole,
    /// The generator it suits: `bass`, `melody`, `counter` or `chords`.
    pub part: String,
    /// *Matched Lead 1* and the like.
    pub name: String,
    pub recipe: SoundRecipe,
    /// Its distance from the song's estimate (`freally_match::distance`).
    pub distance: f32,
}

/// One note of a line, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineNote {
    pub start: f32,
    pub length: f32,
    pub pitch: u8,
}

/// How a sound behaves, measured on its estimate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Behaviour {
    /// Seconds to its peak.
    pub attack: f32,
    /// Seconds from the peak to 20 dB under it, or the whole window.
    pub fall: f32,
    /// The level halfway through the note, over the peak.
    pub held: f32,
    /// The spectral centroid, in Hz.
    pub centroid: f32,
    pub pitch: u8,
}

/// The role a sound plays, by rule.
///
/// - under E2 (40) it is a **sub** when its energy sits low and it holds, else
///   a **bass**; up to E3 (52) it is a **bass**;
/// - a slow start (over 80 ms to its peak) is a **pad**;
/// - a quick start that falls 20 dB inside a quarter-second is a **pluck**;
/// - one that rings past 0.8 s with its energy high (over 2.5 kHz) is a
///   **bell**, and one that falls between is **keys**;
/// - anything that starts quick and holds is a **lead**.
#[must_use]
pub fn role_of(b: &Behaviour) -> SoundRole {
    if b.pitch < 40 {
        return if b.centroid < 250.0 && b.held > 0.4 {
            SoundRole::Sub
        } else {
            SoundRole::Bass
        };
    }
    if b.pitch < 52 {
        return SoundRole::Bass;
    }
    if b.attack > 0.08 {
        return SoundRole::Pad;
    }
    if b.fall < 0.25 {
        return SoundRole::Pluck;
    }
    if b.held < 0.35 {
        return if b.fall > 0.8 && b.centroid > 2_500.0 {
            SoundRole::Bell
        } else {
            SoundRole::Keys
        };
    }
    SoundRole::Lead
}

/// How long an estimate is: one note and its first tail, in seconds.
const ESTIMATE_SECONDS: f32 = 0.9;
/// The most notes stacked into one estimate.
const MAX_NOTES: usize = 24;

/// One line's estimate: of its most played pitch's notes, cut from `harmonic`
/// (at `rate`), the one nearest all the others (the medoid). `None` when the
/// line has fewer than three.
///
/// ⛔ **A medoid, not a sample-by-sample median.** A synth starts each note's
/// oscillator at its own phase, so a median of their waveforms cancels the
/// tone itself (a saw lead stacked that way came back 2.7 from its own patch).
/// The note nearest the rest is a real note, and one that something else
/// played over is the one farthest from the others, so it is never chosen.
#[must_use]
pub fn estimate(notes: &[LineNote], harmonic: &[f32], rate: f32) -> Option<(u8, f32, Vec<f32>)> {
    let mut counts = std::collections::BTreeMap::<u8, usize>::new();
    for n in notes {
        *counts.entry(n.pitch).or_insert(0) += 1;
    }
    let (&pitch, &count) = counts.iter().max_by_key(|(_, c)| **c)?;
    if count < 3 {
        return None;
    }
    let length = (ESTIMATE_SECONDS * rate) as usize;
    let chosen: Vec<&LineNote> = notes
        .iter()
        .filter(|n| n.pitch == pitch)
        .take(MAX_NOTES)
        .collect();
    let typical = {
        let mut l: Vec<f32> = chosen.iter().map(|n| n.length).collect();
        l.sort_by(f32::total_cmp);
        l[l.len() / 2]
    };
    let cuts: Vec<&[f32]> = chosen
        .iter()
        .filter_map(|n| {
            let from = (n.start * rate) as usize;
            harmonic.get(from..from + length)
        })
        .collect();
    if cuts.len() < 3 {
        return None;
    }
    // Each cut's summed distance to the others, once: the comparator asked for
    // both sides of every comparison, four times the work.
    let totals: Vec<f32> = cuts
        .iter()
        .enumerate()
        .map(|(i, cut)| {
            cuts.iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, other)| freally_match::distance(cut, other, rate))
                .sum()
        })
        .collect();
    let medoid = (0..cuts.len()).min_by(|&a, &b| totals[a].total_cmp(&totals[b]))?;
    Some((pitch, typical, cuts[medoid].to_vec()))
}

/// How the estimate behaves (see [`Behaviour`]).
#[must_use]
pub fn behaviour(estimate: &[f32], pitch: u8, held_at: f32, rate: f32) -> Behaviour {
    let frame = ((0.005 * rate) as usize).max(1);
    let env: Vec<f32> = estimate
        .chunks(frame)
        .map(|c| (c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32).sqrt())
        .collect();
    let (peak_at, peak) = env
        .iter()
        .copied()
        .enumerate()
        .fold((0, 0.0f32), |b, (i, v)| if v > b.1 { (i, v) } else { b });
    let fall = env[peak_at..]
        .iter()
        .position(|&v| v < 0.1 * peak)
        .unwrap_or(env.len() - peak_at);
    let held_frame = ((held_at * 0.5 / 0.005) as usize).min(env.len().saturating_sub(1));
    let n = estimate.len().next_power_of_two().max(256);
    let mut re: Vec<f32> = (0..n)
        .map(|i| estimate.get(i).copied().unwrap_or(0.0))
        .collect();
    let mut im = vec![0.0f32; n];
    synth::fft::fft_inplace(&mut re, &mut im, false);
    let (mut weighted, mut total) = (0.0f64, 0.0f64);
    for k in 1..n / 2 {
        let p = f64::from(re[k] * re[k] + im[k] * im[k]);
        weighted += p * k as f64 * f64::from(rate) / n as f64;
        total += p;
    }
    Behaviour {
        attack: peak_at as f32 * 0.005,
        fall: fall as f32 * 0.005,
        held: env.get(held_frame).copied().unwrap_or(0.0) / peak.max(1e-9),
        centroid: if total > 0.0 {
            (weighted / total) as f32
        } else {
            0.0
        },
        pitch,
    }
}

/// Whether a sound is a voice: its harmonics, read up to 3.5 kHz, rise to two
/// formant peaks (F1 and F2) at least 4 dB over the harmonics around them.
/// Measured on the synth's Vocal Lead at D4: F1 stands 22 dB out at the third
/// harmonic, F2 about 6 dB at the ninth.
///
/// ⚠ A synth wave falls off smoothly, and a resonant filter peaks once; two
/// separate peaks across the harmonics are what a vocal tract makes.
#[must_use]
pub fn sung(estimate: &[f32], pitch: u8, rate: f32) -> bool {
    let f0 = synth::note::note_to_hz(f32::from(pitch));
    let from = (0.05 * rate) as usize;
    let to = ((0.35 * rate) as usize).min(estimate.len());
    if to <= from || f0 <= 0.0 {
        return false;
    }
    let body = &estimate[from..to];
    let count = ((3_500.0 / f0) as usize).min(40);
    if count < 6 {
        return false;
    }
    let db: Vec<f32> = (1..=count)
        .map(|h| {
            let hz = f0 * h as f32;
            let w = std::f32::consts::TAU * hz / rate;
            let coeff = 2.0 * w.cos();
            let (mut s1, mut s2) = (0.0f32, 0.0f32);
            for &v in body {
                let s0 = v + coeff * s1 - s2;
                s2 = s1;
                s1 = s0;
            }
            10.0 * (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(1e-12).log10()
        })
        .collect();
    let peaks = (1..db.len() - 1)
        .filter(|&i| {
            let hz = f0 * (i + 1) as f32;
            if !(250.0..=3_500.0).contains(&hz) {
                return false;
            }
            let left = db[i.saturating_sub(2)..i]
                .iter()
                .copied()
                .fold(f32::MAX, f32::min);
            let right = db[i + 1..(i + 3).min(db.len())]
                .iter()
                .copied()
                .fold(f32::MAX, f32::min);
            db[i] >= db[i - 1] && db[i] >= db[i + 1] && db[i] - left.max(right) >= 4.0
        })
        .count();
    peaks >= 2
}

/// The waves a fitted patch may use.
const WAVES: [usize; 4] = [wt::SAW, wt::SQUARE, wt::TRIANGLE, wt::SINE];

/// The knobs a synth fit tunes: `[cutoff (log2 Hz), resonance, attack, decay,
/// sustain, release, detune (cents)]`.
const KNOBS: [(f32, f32); 7] = [
    (5.0, 14.0),
    (0.0, 0.8),
    (0.001, 0.6),
    (0.02, 2.0),
    (0.0, 1.0),
    (0.02, 1.5),
    (0.0, 40.0),
];

fn synth_patch(wave: usize, knobs: &[f32]) -> Patch {
    let mut p = Patch::init_sound();
    p.osc_a.enabled = true;
    p.osc_a.wavetable = wave;
    p.osc_a.wt_pos = 0.0;
    p.osc_a.octave = 0;
    p.osc_a.unison = if knobs[6] > 2.0 { 3 } else { 1 };
    p.osc_a.unison_detune = knobs[6];
    p.osc_b.enabled = false;
    p.filter.enabled = true;
    p.filter.cutoff = 2f32.powf(knobs[0]);
    p.filter.res = knobs[1];
    p.amp_env.attack = knobs[2];
    p.amp_env.decay = knobs[3];
    p.amp_env.sustain = knobs[4];
    p.amp_env.release = knobs[5];
    p.name = String::new();
    p
}

fn note_of(pitch: u8, hold: f32) -> NoteEvent {
    NoteEvent {
        at: 0.0,
        hold: f64::from(hold),
        pitch,
        velocity: 100,
    }
}

/// The seed a fitted patch's voices start from, in the fit and when it is
/// heard again: the two must agree or *A* is not the sound that was fitted.
const VOICE_SEED: u64 = 7;

struct SynthTarget {
    renderer: NoteRenderer,
    wave: usize,
    pitch: u8,
    hold: f32,
    length: usize,
}

impl freally_match::Target for SynthTarget {
    fn bounds(&self) -> Vec<(f32, f32)> {
        KNOBS.to_vec()
    }
    fn render(&mut self, knobs: &[f32]) -> Vec<f32> {
        let patch = synth_patch(self.wave, knobs);
        let seconds = self.length as f32 / self.renderer.sample_rate();
        let out = self.renderer.render_patch(
            &patch,
            VOICE_SEED,
            &[note_of(self.pitch, self.hold)],
            &[],
            seconds,
        );
        out.mono(self.length)
    }
}

/// The factory instruments a played role is matched against.
fn factory_candidates(role: SoundRole) -> &'static [Instrument] {
    match role {
        SoundRole::Keys => &[
            Instrument::GrandPiano,
            Instrument::ElectricPiano,
            Instrument::Wurlitzer,
            Instrument::UprightPiano,
        ],
        SoundRole::Bell => &[
            Instrument::Bell,
            Instrument::Glockenspiel,
            Instrument::Vibraphone,
            Instrument::Marimba,
        ],
        _ => &[],
    }
}

/// Match one line. `part` is the generator it suits, `index` its number among
/// the matched sounds of its role. `budget` is the renders a synth fit may
/// spend.
#[must_use]
pub fn match_line(
    part: &str,
    notes: &[LineNote],
    harmonic: &[f32],
    rate: f32,
    seed: u64,
    budget: usize,
    index: usize,
) -> Option<MatchedSound> {
    let (pitch, hold, reference) = estimate(notes, harmonic, rate)?;
    match_estimate(part, pitch, hold, &reference, rate, seed, budget, index)
}

/// [`match_line`] from an [`estimate`] already made, for a caller that keeps
/// the estimate (the panel's *B*) and must not pay for it twice.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn match_estimate(
    part: &str,
    pitch: u8,
    hold: f32,
    reference: &[f32],
    rate: f32,
    seed: u64,
    budget: usize,
    index: usize,
) -> Option<MatchedSound> {
    // ⛔ Rule 8: a voice is never matched, whatever the reading's own pitch-
    // based detector said (it judges real singing, and a synthesized voice
    // holds its pitch).
    if sung(reference, pitch, rate) {
        return None;
    }
    let measured = behaviour(reference, pitch, hold, rate);
    let role = role_of(&measured);
    let length = reference.len();
    let seconds = length as f32 / rate;
    let (recipe, distance) = if role.played() {
        let mut renderer = NoteRenderer::new(rate);
        factory_candidates(role)
            .iter()
            .map(|&instrument| {
                let preset = PresetId::new(instrument, Genre::Pop, 0);
                let out =
                    renderer.render(Toner::Preset(preset), &[note_of(pitch, hold)], &[], seconds);
                let d = freally_match::distance(&out.mono(length), reference, rate);
                (
                    SoundRecipe::Factory {
                        preset: crate::library::format_id(&preset),
                    },
                    d,
                )
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))?
    } else {
        // ⚠ Started from what the estimate measured, not the middle of every
        // bound: a fit from a 0.3 s attack never found a 10 ms one in budget.
        let start = [
            (measured.centroid * 1.5).clamp(40.0, 15_000.0).log2(),
            0.2,
            measured.attack.clamp(0.001, 0.6),
            measured.fall.clamp(0.02, 2.0),
            measured.held.clamp(0.0, 1.0),
            0.2,
            0.0,
        ];
        let target = |wave: usize| SynthTarget {
            renderer: NoteRenderer::new(rate),
            wave,
            pitch,
            hold,
            length,
        };
        // Each wave briefly, then the nearest with the rest.
        let trial = (budget / 8).max(16);
        let (wave, first) = WAVES
            .iter()
            .map(|&wave| {
                let found = freally_match::fit(
                    &mut target(wave),
                    reference,
                    rate,
                    seed,
                    trial,
                    Some(&start),
                );
                (wave, found)
            })
            .min_by(|a, b| a.1.distance.total_cmp(&b.1.distance))?;
        let rest = budget.saturating_sub(trial * WAVES.len()).max(trial);
        let found = freally_match::fit(
            &mut target(wave),
            reference,
            rate,
            seed,
            rest,
            Some(&first.knobs),
        );
        let found = if found.distance <= first.distance {
            found
        } else {
            first
        };
        (
            SoundRecipe::Patch {
                patch: Box::new(synth_patch(wave, &found.knobs)),
            },
            found.distance,
        )
    };
    Some(MatchedSound {
        role,
        part: part.to_owned(),
        name: format!("{} {}", role.label(), index + 1),
        recipe,
        distance,
    })
}

/// One note of a matched sound, `seconds` long: the panel's *A* beside the
/// song's own estimate, its *B* (TASK-250). ⚠ Played only in the panel, never
/// into a render.
#[must_use]
pub fn heard(sound: &MatchedSound, pitch: u8, hold: f32, seconds: f32, rate: f32) -> Vec<f32> {
    let length = (seconds * rate) as usize;
    let mut renderer = NoteRenderer::new(rate);
    let note = [note_of(pitch, hold)];
    let out = match &sound.recipe {
        SoundRecipe::Patch { patch } => {
            renderer.render_patch(patch, VOICE_SEED, &note, &[], seconds)
        }
        SoundRecipe::Factory { preset } => match crate::library::parse_id(preset) {
            Some(id) => renderer.render(Toner::Preset(id), &note, &[], seconds),
            None => return vec![0.0; length],
        },
    };
    out.mono(length)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 22_050.0;

    /// The song a line plays: `count` notes of `pitch`, `hold` seconds each,
    /// a second apart, rendered by `toner`.
    fn line_of(toner: Toner, pitch: u8, hold: f32, count: usize) -> (Vec<LineNote>, Vec<f32>) {
        let notes: Vec<LineNote> = (0..count)
            .map(|i| LineNote {
                start: i as f32,
                length: hold,
                pitch,
            })
            .collect();
        let events: Vec<NoteEvent> = notes
            .iter()
            .map(|n| NoteEvent {
                at: f64::from(n.start),
                hold: f64::from(n.length),
                pitch,
                velocity: 100,
            })
            .collect();
        let out = NoteRenderer::new(RATE).render(toner, &events, &[], 1.5);
        let audio = out.mono(out.left.len());
        (notes, audio)
    }

    /// ⛔ TASK-243's verify: a sound made here is fitted back within tolerance.
    #[test]
    fn a_synth_patch_made_here_is_matched_back() {
        let known = synth_patch(wt::SAW, &[10.5, 0.2, 0.01, 0.4, 0.6, 0.2, 0.0]);
        let notes: Vec<LineNote> = (0..6)
            .map(|i| LineNote {
                start: i as f32,
                length: 0.5,
                pitch: 69,
            })
            .collect();
        let events: Vec<NoteEvent> = notes
            .iter()
            .map(|n| NoteEvent {
                at: f64::from(n.start),
                hold: 0.5,
                pitch: 69,
                velocity: 100,
            })
            .collect();
        let out = NoteRenderer::new(RATE).render_patch(&known, VOICE_SEED, &events, &[], 1.5);
        let audio = out.mono(out.left.len());
        let matched =
            match_line("melody", &notes, &audio, RATE, 5, 240, 0).expect("a lead matches");
        println!(
            "matched back: {:?} at {:.3}",
            matched.role, matched.distance
        );
        assert_eq!(matched.role, SoundRole::Lead, "{matched:?}");
        assert!(
            matched.distance < 1.2,
            "fitted {:.3} from the estimate",
            matched.distance
        );
        assert_eq!(matched.name, "Matched Lead 1");
    }

    /// ⛔ TASK-243's verify, rule 8: the synth's own voice (`synth/src/vocal.rs`)
    /// yields no patch, and a lead through a resonant filter is not a voice.
    #[test]
    fn a_synthesized_voice_yields_no_patch() {
        let (notes, audio) = line_of(
            Toner::Preset(PresetId::new(Instrument::VocalLead, Genre::Pop, 0)),
            62,
            0.6,
            5,
        );
        assert!(
            match_line("melody", &notes, &audio, RATE, 1, 64, 0).is_none(),
            "a voice was matched"
        );
        let (notes, audio) = line_of(
            Toner::Preset(PresetId::new(Instrument::SawLead, Genre::Pop, 0)),
            62,
            0.6,
            5,
        );
        let (p, _, est) = estimate(&notes, &audio, RATE).expect("an estimate");
        assert!(!sung(&est, p, RATE), "a saw lead read as a voice");
    }

    /// The role rule's accuracy on renders of known roles, measured.
    #[test]
    fn the_role_rule_reads_known_sounds() {
        let cases: [(Instrument, u8, f32, SoundRole); 5] = [
            (Instrument::Pluck, 72, 0.15, SoundRole::Pluck),
            (Instrument::WarmPad, 64, 0.8, SoundRole::Pad),
            (Instrument::SawLead, 72, 0.7, SoundRole::Lead),
            (Instrument::Bell, 84, 0.3, SoundRole::Bell),
            (Instrument::PluckBass, 40, 0.4, SoundRole::Bass),
        ];
        let mut right = 0;
        let mut read = Vec::new();
        for (instrument, pitch, hold, want) in cases {
            let (notes, audio) = line_of(
                Toner::Preset(PresetId::new(instrument, Genre::Pop, 0)),
                pitch,
                hold,
                5,
            );
            let (p, h, est) = estimate(&notes, &audio, RATE).expect("an estimate");
            let got = role_of(&behaviour(&est, p, h, RATE));
            read.push(format!("{} -> {got:?}", instrument.name()));
            if got == want {
                right += 1;
            }
        }
        println!("role rule: {right} of {} right: {read:?}", cases.len());
        assert!(right >= 4, "{right} of {} right: {read:?}", cases.len());
    }
}
