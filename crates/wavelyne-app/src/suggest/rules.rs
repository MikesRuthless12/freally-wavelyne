//! ⛔⛔ **EACH CARD'S RULE** — TASK-420 (FR-128): what a device of each kind is given, measured,
//! and the setting its rule reads off the measurement. **By rule and measurement, no model.**
//!
//! ▶ One rule per job, written here, and every device on the roster mapped to one
//! ([`job_of`]): an EQ levels the worst resonance, then rumble under the part's floor, then mud; a
//! compressor takes off the loud moments what the part's own crest asks; a de-esser sits on the measured
//! sibilance; a gate opens between the measured floor and body; a limiter holds −1 dBTP; a delay
//! and a room keep time with the song; a width keeps the part mono-safe; a saturator's output
//! matches what went in. A device whose controls are matters of taste (a granular wash, a
//! resonant filter) says so, and suggests nothing. The strip's own knobs ([`strip`]) are read by the same
//! rules where they carry the same job.
//!
//! ⛔⛔ **Never what the part is, only how it sounds** (2026-12-05): every setting is read from
//! the part's own measurement and the song's tempo. A table of roles read from the track's name
//! (a kick, a vocal, a pad, each with its stored reduction, floor, echo and room) is what Landr's
//! US 9,304,988 B2 claims (in force to 2034-08-30: production settings assigned from stored
//! records picked by what the audio is); it was taken out, and nothing here may bring it back.
//!
//! ⛔ **Where a threshold is wanted, the device itself is tried** — built from the roster at the
//! card's settings, run offline on the part's loudest [`SIM_SECONDS`] (or its most sibilant), its
//! threshold searched by halves until it takes the reduction asked. So a suggestion is right for
//! THIS device's detector, knee and ballistics, not a formula's idea of a compressor.

use std::ops::Range;

use wavelyne_dsp::device::{Block, Context, DeviceSpec, ParamSpec, StockDevice, Unit};
use wavelyne_project::track::{StripFx, StripFxField};
use wavelyne_studio::loudness::measure as loudness;
use wavelyne_studio::suggest::{
    beats_ms, feedback_percent, percentile_of, power_mean_over, sibilant_windows, window_levels,
    Measurement, StereoField,
};

use super::listen::{Heard, RATE, RATE_F32};
use super::{Why, WhyKind};

/// ⛔ **How much of the part a device is tried on**, seconds.
pub const SIM_SECONDS: f32 = 15.0;

/// The block a tried device runs in.
const BLOCK: usize = 512;

/// The halvings a threshold search takes: 60 dB to a sixteenth of a dB.
const HALVINGS: usize = 10;

/// ⛔ **The correlation a part must keep to be mono-safe**: above zero, with room.
pub const MONO_SAFE: f32 = 0.2;

/// What a device of each kind does — the rule it is read by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    /// `Wavelyne EQ`: four free bands.
    BandEq,
    /// `Wavelyne Channel Strip`: a high-pass, two mid bells sharing a Q, two shelves.
    ChannelEq,
    /// `Wavelyne Program EQ`: shelves on stepped frequencies, and an output.
    ProgramEq,
    /// A compressor with a continuous ratio.
    Compressor,
    /// A compressor whose ratio is a selector (`Wavelyne Bus Compressor`).
    SteppedCompressor,
    /// A de-esser.
    DeEsser,
    /// A gate or an expander.
    Gate,
    /// A true-peak limiter.
    Limiter,
    /// A clipper.
    Clipper,
    /// A transient shaper.
    Transient,
    /// Colour with an output: matched in level.
    Matched,
    /// An echo, its time by a number and a sync selector.
    Delay,
    /// An echo, its time a selector of note values.
    NoteDelay,
    /// A room.
    Reverb,
    /// A modulation effect that sweeps once a bar.
    Sweep,
    /// The width and the mono fold.
    Width,
    /// The doubler.
    Doubler,
    /// The ducker, keyed by another track.
    Ducker,
    /// Noise reduction.
    Denoise,
    /// A matter of taste.
    Taste,
}

/// ⛔⛔ **THE TABLE: EVERY AUDIO EFFECT ON THE ROSTER, BY NAME, AND THE RULE IT IS READ BY.**
///
/// ⛔ 425.2 (the M5 + M6 code review): a device was read by a `match` whose last arms were *"has
/// an `output`: matched, else taste"*, so an effect added to the roster later got a rule — or none
/// — without anybody deciding, and the gate (`every_audio_effect_on_the_roster_has_a_rule`) could
/// not fail for it. ▶ Now every built audio effect is NAMED here, the matters of taste too, and
/// `every_built_audio_effect_is_named_in_the_table` is red for one that is not.
const JOBS: &[(&str, Job)] = &[
    ("eq", Job::BandEq),
    ("channel_strip", Job::ChannelEq),
    ("program_eq", Job::ProgramEq),
    ("compressor", Job::Compressor),
    ("section_compressor", Job::Compressor),
    ("bus_compressor", Job::SteppedCompressor),
    ("de_esser", Job::DeEsser),
    ("gate", Job::Gate),
    ("smart_gate", Job::Gate),
    ("limiter", Job::Limiter),
    ("clipper", Job::Clipper),
    ("transient_shaper", Job::Transient),
    ("delay", Job::Delay),
    ("tape_echo", Job::Delay),
    ("pitch_delay", Job::Delay),
    ("ducking_delay", Job::NoteDelay),
    ("reverb", Job::Reverb),
    ("plate", Job::Reverb),
    ("spring", Job::Reverb),
    ("room", Job::Reverb),
    ("phaser", Job::Sweep),
    ("flanger", Job::Sweep),
    ("utility", Job::Width),
    ("doubler", Job::Doubler),
    ("ducker", Job::Ducker),
    ("noise_reduction", Job::Denoise),
    // Colour with an output of its own: matched in level, so switching it off compares like with
    // like. ⚠ The multiband compressor and the wavefolder among them, as the fallback has always
    // read them.
    ("multiband", Job::Matched),
    ("tube_saturator", Job::Matched),
    ("tape", Job::Matched),
    ("drive", Job::Matched),
    ("wavefolder", Job::Matched),
    ("amp_head", Job::Matched),
    ("cabinet", Job::Matched),
    ("guitar_amp", Job::Matched),
    ("saturator", Job::Matched),
    // ⛔ Device wave 2 (TASK-462): the dispersion delay has an output of its own, so it is matched
    // like the colour above. ⚠ Not the delay's rule: its `feedback` is the dispersion ladder's (the
    // echo's is `echo_feedback`), so that rule would turn the wrong knob.
    ("dispersion_delay", Job::Matched),
    // ⛔ The low-end pair (TASK-605–610): each has an output of its own, so each is matched in
    // level like the colour above — switching Sub off or Width off compares like with like.
    ("sub", Job::Matched),
    ("width", Job::Matched),
    // ⛔ Phase M12/M13: Wavelyne Resonance (TASK-631), Wavelyne Filter, which gained an output
    // of its own (TASK-645), Wavelyne Voice Changer (TASK-650) and Wavelyne Shaper (TASK-649) —
    // each matched in level like the colour above.
    ("resonance", Job::Matched),
    ("filter", Job::Matched),
    ("voice_changer", Job::Matched),
    ("shaper", Job::Matched),
    // ⛔ Wavelyne Lo-Fi and Wavelyne Stutter gained an output of their own (TASK-647, TASK-652):
    // matched in level, no longer left to taste.
    ("lo_fi", Job::Matched),
    ("stutter", Job::Matched),
    // Matters of taste, with no level of their own to match: nothing to measure.
    ("granular_wash", Job::Taste),
    ("chorus", Job::Taste),
    ("midi_modulator", Job::Taste),
    ("harmony", Job::Taste),
    ("resonator", Job::Taste),
    ("transient_split", Job::Taste),
    ("resynth", Job::Taste),
    ("radio", Job::Taste),
    // ⛔ Device wave 1 (TASK-442, TASK-443): the kick carve's depth is how much the bass gives way
    // to a kick (no threshold, so not the ducker's rule), and the bass unison's voices and width a
    // sound chosen — neither has an output of its own to match.
    ("kick_carve", Job::Taste),
    ("bass_unison", Job::Taste),
    // ⛔ Phase M13 (TASK-651): the echo reverb's network is a sound chosen — a mode, a Delay, a
    // Feedback to 100 % — with no Decay a rule could set and no output to match.
    ("echo_reverb", Job::Taste),
    // ⛔ TASK-1340.8: Wavelyne Tune's key is the producer's to choose — a rule would have to hear
    // a key from audio, which is out (the owner's Sunhouse decision, 2026-12-05).
    ("tune", Job::Taste),
];

/// The rule [`JOBS`] names for `type_id`, if it names one.
fn named(type_id: &str) -> Option<Job> {
    JOBS.iter()
        .find(|(id, _)| *id == type_id)
        .map(|&(_, job)| job)
}

/// ⛔ **The rule each device on the roster is read by** — [`JOBS`]; a device the table has never
/// heard of (a gate's red, never a shipped state) is matched when it has an `output`, else left to
/// taste.
#[must_use]
pub fn job_of(type_id: &str, spec: &DeviceSpec) -> Job {
    named(type_id).unwrap_or_else(|| {
        if spec.params.iter().any(|param| param.id == "output") {
            Job::Matched
        } else {
            Job::Taste
        }
    })
}

/// ⛔ **What a rule is given**: the part arriving at the card, measured, and the song around it.
pub struct Given<'a> {
    /// The part, held.
    pub heard: &'a Heard,
    /// The part, measured.
    pub measured: &'a Measurement,
    /// The song's tempo, BPM.
    pub bpm: f64,
    /// Beats in its bar.
    pub beats_per_bar: f64,
    /// The project's seed.
    pub seed: u64,
}

/// ⛔ **What a rule answers**: why, and the controls it moves (by index, to a value) — none when
/// there is nothing to change.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    /// The reasons, the first the one the card leads with.
    pub reasons: Vec<Why>,
    /// The controls, by index into the device's own list, and where each goes.
    pub to: Vec<(usize, f64)>,
}

impl Outcome {
    /// Nothing to change, for one reason.
    fn only(why: Why) -> Self {
        Self {
            reasons: vec![why],
            to: Vec::new(),
        }
    }

    /// Nothing to change, for a reason with no numbers.
    fn nothing(kind: WhyKind) -> Self {
        Self::only(Why::of(kind))
    }
}

/// ⛔ **A device's controls as a rule reads and writes them**: by id, each write clamped by the
/// control's own [`ParamSpec`] and dropped when it would not move the control.
struct Controls<'a> {
    spec: &'static DeviceSpec,
    values: &'a [f64],
    to: Vec<(usize, f64)>,
}

impl<'a> Controls<'a> {
    fn new(spec: &'static DeviceSpec, values: &'a [f64]) -> Self {
        Self {
            spec,
            values,
            to: Vec::new(),
        }
    }

    fn index(&self, id: &str) -> Option<usize> {
        self.spec.params.iter().position(|param| param.id == id)
    }

    fn param(&self, id: &str) -> Option<&'static ParamSpec> {
        self.spec.params.iter().find(|param| param.id == id)
    }

    /// The control's value now (a planned move counts), or its default.
    fn get(&self, id: &str) -> Option<f64> {
        let at = self.index(id)?;
        if let Some(&(_, value)) = self.to.iter().find(|(index, _)| *index == at) {
            return Some(value);
        }
        Some(
            self.values
                .get(at)
                .copied()
                .unwrap_or(self.spec.params[at].default),
        )
    }

    /// `id` to `value`, clamped; nothing when it would not move.
    fn set(&mut self, id: &str, value: f64) {
        let Some(at) = self.index(id) else {
            return;
        };
        let value = self.spec.params[at].clamp(value);
        let now = self
            .values
            .get(at)
            .copied()
            .unwrap_or(self.spec.params[at].default);
        self.to.retain(|(index, _)| *index != at);
        if (value - now).abs() > 1e-6 {
            self.to.push((at, value));
        }
    }

    /// A selector `id` to the choice labelled `label`; nothing when it has none.
    fn choose(&mut self, id: &str, label: &str) -> bool {
        let Some(choice) = self
            .param(id)
            .and_then(|param| param.choices.iter().position(|each| *each == label))
        else {
            return false;
        };
        #[allow(clippy::cast_precision_loss)]
        self.set(id, choice as f64);
        true
    }

    /// Every value, with the moves planned so far.
    fn planned(&self) -> Vec<f64> {
        let mut values: Vec<f64> = self
            .spec
            .params
            .iter()
            .enumerate()
            .map(|(at, param)| self.values.get(at).copied().unwrap_or(param.default))
            .collect();
        for &(at, value) in &self.to {
            values[at] = value;
        }
        values
    }

    fn done(mut self, reasons: Vec<Why>) -> Outcome {
        self.to.sort_by_key(|(at, _)| *at);
        Outcome {
            reasons,
            to: self.to,
        }
    }
}

/// Half a dB.
fn half_db(value: f64) -> f64 {
    (value * 2.0).round() / 2.0
}

/// To a tenth, as a sentence says it.
fn tenths(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// ⛔ **A compressor's ratio from the part's crest** (dB): 4:1 where its loud moments stand 18 dB
/// over its body, 3:1 from 12 dB, 2:1 under.
/// ⛔⛔ **How much a compressor should take off a part's loud moments**, dB — from the part's
/// own crest ([`Measurement::crest_db`]), never from what it is: two fifths of how far its loud
/// moments stand over its body, 2 to 6 dB, to the half dB.
#[must_use]
pub fn reduction_for(crest: f64) -> f64 {
    ((crest * 0.4).clamp(2.0, 6.0) * 2.0).round() / 2.0
}

fn ratio_for(crest: f64) -> f64 {
    if crest >= 18.0 {
        4.0
    } else if crest >= 12.0 {
        3.0
    } else {
        2.0
    }
}

/// ⛔ **The integrated loudness of `input` and of `output`**, LUFS (BS.1770-5) — `None` when either
/// is under −70 LUFS, too quiet to say what a device added or took.
fn loudnesses(input: (&[f32], &[f32]), output: (&[f32], &[f32])) -> Option<(f32, f32)> {
    let before = loudness(input.0, input.1, RATE_F32).integrated;
    let after = loudness(output.0, output.1, RATE_F32).integrated;
    (before > -70.0 && after > -70.0).then_some((before, after))
}

/// A level, in a power mean of `levels`' dB values.
fn power_mean_db(levels: impl Iterator<Item = f32>) -> f64 {
    let (mut sum, mut count) = (0.0f64, 0usize);
    for level in levels {
        sum += 10f64.powf(f64::from(level) / 10.0);
        count += 1;
    }
    if count == 0 || sum <= 0.0 {
        return -120.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let mean = sum / count as f64;
    10.0 * mean.log10()
}

/// ⛔ **A device of `type_id` built from the roster at `values`, run over `left` and `right`** —
/// its latency taken off the front, so its output lines up with what went in. `None`: the roster
/// cannot build it.
pub fn run(
    type_id: &str,
    values: &[f64],
    left: &[f32],
    right: &[f32],
    bpm: f64,
    seed: u64,
) -> Option<(Vec<f32>, Vec<f32>)> {
    let mut device = wavelyne_dsp::registry::build(type_id, f64::from(RATE), BLOCK)?;
    for (at, &value) in values.iter().enumerate() {
        device.set_param(at, value);
    }
    device.settle();
    Some(run_built(device.as_mut(), left, right, bpm, seed))
}

/// [`run`], on a device already built (the strip's own, for its knobs).
fn run_built(
    device: &mut dyn StockDevice,
    left: &[f32],
    right: &[f32],
    bpm: f64,
    seed: u64,
) -> (Vec<f32>, Vec<f32>) {
    let frames = left.len().min(right.len());
    let latency = device.latency_samples() as usize;
    let total = frames + latency;
    let (mut out_l, mut out_r) = (Vec::with_capacity(total), Vec::with_capacity(total));
    let (mut lane_l, mut lane_r) = (vec![0.0f64; BLOCK], vec![0.0f64; BLOCK]);
    let mut start = 0;
    while start < total {
        let n = BLOCK.min(total - start);
        for i in 0..n {
            let at = start + i;
            lane_l[i] = left.get(at).map_or(0.0, |&x| f64::from(x));
            lane_r[i] = right.get(at).map_or(0.0, |&x| f64::from(x));
        }
        let mut block = Block {
            lanes: [&mut lane_l[..n], &mut lane_r[..n]],
            notes: &[],
            context: Context {
                sample_rate: f64::from(RATE),
                tempo_bpm: bpm,
                ppq: 960,
                rolling: true,
                seed,
                ..Context::default()
            },
        };
        device.process(&mut block);
        #[allow(clippy::cast_possible_truncation)]
        {
            out_l.extend(lane_l[..n].iter().map(|&x| x as f32));
            out_r.extend(lane_r[..n].iter().map(|&x| x as f32));
        }
        start += n;
    }
    (out_l.split_off(latency), out_r.split_off(latency))
}

/// The windows' RMS of a stereo pair, dBFS.
fn window_db(left: &[f32], right: &[f32], window: usize) -> Vec<f32> {
    left.chunks(window)
        .zip(right.chunks(window))
        .map(|(l, r)| {
            let sum: f64 = l
                .iter()
                .chain(r)
                .map(|&x| f64::from(x) * f64::from(x))
                .sum();
            #[allow(clippy::cast_precision_loss)]
            let mean = sum / (2 * l.len().max(1)) as f64;
            if mean > 0.0 {
                #[allow(clippy::cast_possible_truncation)]
                let db = (10.0 * mean.log10()) as f32;
                db.max(-120.0)
            } else {
                -120.0
            }
        })
        .collect()
}

/// ⛔ **The reduction a device takes off the loud moments**, dB: over the windows of `input`
/// at or above its 90th percentile, the power mean in less the power mean out.
#[must_use]
pub fn reduction_db(input: (&[f32], &[f32]), output: (&[f32], &[f32]), window: usize) -> f64 {
    let before = window_db(input.0, input.1, window);
    let after = window_db(output.0, output.1, window);
    let playing: Vec<f32> = before.iter().copied().filter(|&db| db >= -60.0).collect();
    let loud = percentile_of(&playing, 0.9);
    let marked: Vec<bool> = before.iter().map(|&db| db >= loud && db >= -60.0).collect();
    let mean_in = power_mean_db(
        before
            .iter()
            .zip(&marked)
            .filter(|(_, &m)| m)
            .map(|(&db, _)| db),
    );
    let mean_out = power_mean_db(
        after
            .iter()
            .zip(&marked)
            .filter(|(_, &m)| m)
            .map(|(&db, _)| db),
    );
    mean_in - mean_out
}

/// The part's stretch a device is tried on: a view of what was heard, never a copy.
struct Trial<'a> {
    left: &'a [f32],
    right: &'a [f32],
}

impl<'a> Trial<'a> {
    fn of(heard: &'a Heard, range: Range<usize>) -> Self {
        let end = range.end.min(heard.left.len());
        let start = range.start.min(end);
        Self {
            left: &heard.left[start..end],
            right: &heard.right[start..end],
        }
    }

    fn loudest(given: &Given<'a>) -> Self {
        Self::of(given.heard, given.measured.loudest(SIM_SECONDS))
    }
}

/// ⛔ **The threshold, in `lo ..= hi`, at which `taken(threshold)` takes `target` dB** — halved
/// [`HALVINGS`] times (the reduction falls as the threshold rises), to half a dB.
pub fn threshold_search(lo: f64, hi: f64, target: f64, taken: impl Fn(f64) -> f64) -> f64 {
    if taken(hi) >= target {
        return hi;
    }
    if taken(lo) <= target {
        return lo;
    }
    let (mut lo, mut hi) = (lo, hi);
    for _ in 0..HALVINGS {
        let mid = 0.5 * (lo + hi);
        if taken(mid) > target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    half_db(0.5 * (lo + hi))
}

/// ⛔⛔ **THE RULE FOR ONE DEVICE** — `values` its controls (completed to its list), `given` what
/// arrives at it.
#[must_use]
pub fn suggest(
    type_id: &str,
    spec: &'static DeviceSpec,
    values: &[f64],
    given: &Given<'_>,
) -> Outcome {
    if !given.measured.heard() {
        return Outcome::nothing(WhyKind::Silent);
    }
    let controls = Controls::new(spec, values);
    match job_of(type_id, spec) {
        Job::BandEq => band_eq(controls, given),
        Job::ChannelEq => channel_eq(controls, given),
        Job::ProgramEq => program_eq(type_id, controls, given),
        Job::Compressor | Job::SteppedCompressor => compressor(type_id, controls, given),
        Job::DeEsser => de_esser(type_id, controls, given),
        Job::Gate => gate(controls, given),
        Job::Limiter => limiter(controls, given),
        Job::Clipper => clipper(controls, given),
        Job::Transient => transient(controls, given),
        Job::Matched => matched(type_id, controls, given),
        Job::Delay | Job::NoteDelay => delay(controls, given),
        Job::Reverb => reverb(controls, given),
        Job::Sweep => sweep(controls, given),
        Job::Width => width(controls, given),
        Job::Doubler => doubler(controls, given),
        Job::Ducker => ducker(controls, given),
        Job::Denoise => denoise(controls, given),
        Job::Taste => Outcome::nothing(WhyKind::Taste),
    }
}

/// What an EQ should do, in order: a resonance, rumble under the part's floor, mud.
#[derive(Clone, Copy)]
enum EqMove {
    Resonance {
        hz: f64,
        gain: f64,
        q: f64,
        excess: f64,
    },
    Rumble {
        hz: f64,
        share: f64,
    },
    Mud {
        hz: f64,
        gain: f64,
        excess: f64,
    },
}

fn eq_move(given: &Given<'_>) -> Option<EqMove> {
    let measured = given.measured;
    if let Some(found) = measured.resonance() {
        return Some(EqMove::Resonance {
            hz: f64::from(found.hz).round(),
            gain: f64::from(found.cut_db()),
            q: f64::from(found.q),
            excess: f64::from(found.excess_db),
        });
    }
    // ⛔ The part's own floor, measured: a hundredth of its energy under it is rumble worth a
    // high-pass.
    let floor = measured.floor_hz().round();
    let share = measured.share_below(floor);
    if share >= -20.0 {
        return Some(EqMove::Rumble {
            hz: f64::from(floor),
            share: f64::from(share),
        });
    }
    measured.mud().map(|mud| EqMove::Mud {
        hz: f64::from(mud.hz),
        gain: f64::from(mud.cut_db()),
        excess: f64::from(mud.excess_db),
    })
}

/// The reason an [`EqMove`] gives.
fn eq_why(found: &EqMove) -> Why {
    match *found {
        EqMove::Resonance { hz, excess, .. } => Why::of(WhyKind::Resonance).hz(hz).db(excess),
        EqMove::Rumble { hz, share } => Why::of(WhyKind::Rumble).hz(hz).db(share),
        EqMove::Mud { hz, excess, .. } => Why::of(WhyKind::Mud).hz(hz).db(excess),
    }
}

/// `Wavelyne EQ`: the move on a free band — a bell near the frequency already, else a bell at
/// 0 dB (band 3, 2, 4, 1 in that order), else band 3; the rumble's low cut on band 1.
fn band_eq(mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    const BELL: f64 = 2.0;
    const LOW_CUT: f64 = 0.0;
    let Some(found) = eq_move(given) else {
        return Outcome::nothing(WhyKind::Fine);
    };
    let band_of = |controls: &Controls<'_>, hz: f64| -> usize {
        let near = (1..=4).find(|n| {
            let shape = controls.get(&format!("shape{n}")).unwrap_or(-1.0);
            let at = controls.get(&format!("freq{n}")).unwrap_or(0.0);
            (shape - BELL).abs() < 0.5 && at > 0.0 && (at / hz).log2().abs() < 1.0 / 6.0
        });
        near.or_else(|| {
            [3, 2, 4, 1].into_iter().find(|n| {
                let shape = controls.get(&format!("shape{n}")).unwrap_or(-1.0);
                let gain = controls.get(&format!("gain{n}")).unwrap_or(1.0);
                (shape - BELL).abs() < 0.5 && gain.abs() < 0.05
            })
        })
        .unwrap_or(3)
    };
    let bell = |controls: &mut Controls<'_>, hz: f64, gain: f64, q: f64| {
        let n = band_of(controls, hz);
        controls.set(&format!("shape{n}"), BELL);
        controls.set(&format!("freq{n}"), hz);
        controls.set(&format!("gain{n}"), gain);
        controls.set(&format!("q{n}"), q);
    };
    match found {
        EqMove::Resonance { hz, gain, q, .. } => bell(&mut controls, hz, gain, q),
        EqMove::Mud { hz, gain, .. } => bell(&mut controls, hz, gain, 1.4),
        EqMove::Rumble { hz, .. } => {
            controls.set("shape1", LOW_CUT);
            controls.set("freq1", hz);
            controls.set("q1", 0.707);
        }
    }
    let why = eq_why(&found);
    controls.done(vec![why])
}

/// `Wavelyne Channel Strip`: a resonance or mud on the mid bell nearer it (they share a Q), rumble on the
/// high-pass.
fn channel_eq(mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    let Some(found) = eq_move(given) else {
        return Outcome::nothing(WhyKind::Fine);
    };
    let bell = |controls: &mut Controls<'_>, hz: f64, gain: f64, q: f64| {
        let (gain_id, freq_id) = if hz < 1_000.0 {
            ("low_mid_gain", "low_mid_freq")
        } else {
            ("high_mid_gain", "high_mid_freq")
        };
        controls.set(freq_id, hz);
        controls.set(gain_id, gain);
        controls.set("mid_q", q);
    };
    match found {
        EqMove::Resonance { hz, gain, q, .. } => bell(&mut controls, hz, gain, q),
        EqMove::Mud { hz, gain, .. } => bell(&mut controls, hz, gain, 1.4),
        EqMove::Rumble { hz, .. } => controls.set("high_pass", hz),
    }
    let why = eq_why(&found);
    controls.done(vec![why])
}

/// The labels of a stepped frequency selector, as Hz.
fn label_hz(label: &str) -> Option<f64> {
    let (number, unit) = label.split_once(' ')?;
    let value: f64 = number.parse().ok()?;
    Some(if unit.starts_with('k') {
        value * 1_000.0
    } else {
        value
    })
}

/// `Wavelyne Program EQ`: rumble on its low cut at the stepped frequency nearest the floor, else its
/// output matched.
fn program_eq(type_id: &str, mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    // ⛔ The part's own floor, measured (never a role's).
    let floor = given.measured.floor_hz();
    let share = given.measured.share_below(floor);
    if share >= -20.0 {
        if let Some(param) = controls.param("low_freq") {
            let nearest = param
                .choices
                .iter()
                .enumerate()
                .filter_map(|(at, label)| label_hz(label).map(|hz| (at, hz)))
                .min_by(|a, b| {
                    (a.1 / f64::from(floor))
                        .log2()
                        .abs()
                        .total_cmp(&(b.1 / f64::from(floor)).log2().abs())
                });
            if let Some((at, hz)) = nearest {
                #[allow(clippy::cast_precision_loss)]
                controls.set("low_freq", at as f64);
                controls.set("low_cut", 6.0);
                let why = Why::of(WhyKind::Rumble).hz(hz).db(f64::from(share));
                return controls.done(vec![why]);
            }
        }
    }
    matched(type_id, controls, given)
}

/// The controls as a trial runs them: the planned moves, `overrides` on top (each clamped).
fn tried(controls: &Controls<'_>, overrides: &[(&str, f64)]) -> Vec<f64> {
    let mut values = controls.planned();
    for &(id, value) in overrides {
        if let Some(at) = controls.index(id) {
            values[at] = controls.spec.params[at].clamp(value);
        }
    }
    values
}

/// ⛔ **A compressor**: its ratio from the part's crest, its threshold tried until the device's
/// wet path takes [`reduction_for`] its crest off the loud moments, its makeup what puts the part back
/// at the loudness it came in at. ⚠ Its mix is the producer's: a parallel compressor stays one.
fn compressor(type_id: &str, mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    let Some(threshold) = controls.param("threshold") else {
        return Outcome::nothing(WhyKind::Taste);
    };
    let trial = Trial::loudest(given);
    let window = given.measured.window;
    let taken = |values: &[f64]| -> f64 {
        run(
            type_id,
            values,
            trial.left,
            trial.right,
            given.bpm,
            given.seed,
        )
        .map_or(0.0, |out| {
            reduction_db((trial.left, trial.right), (&out.0, &out.1), window)
        })
    };
    // ⚠ The wet path, measured with no makeup: what it takes is what it reduces.
    let wet = [("makeup", 0.0), ("mix", 100.0)];
    let now = taken(&tried(&controls, &wet));
    let target = reduction_for(f64::from(given.measured.crest_db()));
    if (now - target).abs() <= 1.0 {
        return Outcome::nothing(WhyKind::Fine);
    }
    let ratio = ratio_for(f64::from(given.measured.crest_db()));
    if controls
        .param("ratio")
        .is_some_and(|param| param.unit == Unit::Choice)
    {
        controls.choose("ratio", if ratio >= 4.0 { "4:1" } else { "2:1" });
    } else {
        controls.set("ratio", ratio);
    }
    let found = threshold_search(threshold.min, threshold.max, target, |t| {
        taken(&tried(
            &controls,
            &[("makeup", 0.0), ("mix", 100.0), ("threshold", t)],
        ))
    });
    controls.set("threshold", found);
    // ⛔ The makeup that puts the part back where it came in, measured on the device itself.
    let values = tried(&controls, &[("makeup", 0.0)]);
    let out = run(
        type_id,
        &values,
        trial.left,
        trial.right,
        given.bpm,
        given.seed,
    );
    if let Some((before, after)) =
        out.and_then(|out| loudnesses((trial.left, trial.right), (&out.0, &out.1)))
    {
        controls.set("makeup", half_db(f64::from(before - after)));
    }
    let why = Why::of(WhyKind::Reduction).db(target).value(tenths(now));
    controls.done(vec![why])
}

/// ⛔ **A de-esser**: centred on the measured sibilance, its threshold tried until it takes 6 dB
/// off the sibilant windows' top.
fn de_esser(type_id: &str, mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    const TAKE_DB: f64 = 6.0;
    let Some(found) = given.measured.sibilance() else {
        return Outcome::nothing(WhyKind::NoSibilance);
    };
    controls.set("frequency", f64::from(found.hz).round());
    // ⚠ A range shallower than the cut asked could never take it.
    if controls
        .get("range")
        .is_some_and(|range| range < TAKE_DB + 2.0)
    {
        controls.set("range", TAKE_DB + 2.0);
    }
    let trial = Trial::of(given.heard, given.measured.most_sibilant(SIM_SECONDS));
    // ⚠ The stretch's own windows — which are sibilant, and their top as it arrives — and
    // nothing else of a measurement: a spectrum here would be thrown away.
    let (levels, tops) = window_levels(trial.left, trial.right, RATE_F32);
    let mask = sibilant_windows(&levels, &tops);
    let before = f64::from(power_mean_over(&tops, &mask));
    let taken_at = |controls: &Controls<'_>, threshold: f64| -> f64 {
        let values = tried(controls, &[("mix", 100.0), ("threshold", threshold)]);
        run(
            type_id,
            &values,
            trial.left,
            trial.right,
            given.bpm,
            given.seed,
        )
        .map_or(0.0, |out| {
            let (_, tops) = window_levels(&out.0, &out.1, RATE_F32);
            before - power_mean_db(tops.iter().zip(&mask).filter(|(_, &m)| m).map(|(&t, _)| t))
        })
    };
    let Some(threshold) = controls.param("threshold") else {
        return Outcome::nothing(WhyKind::Taste);
    };
    let found_threshold = threshold_search(threshold.min, threshold.max, TAKE_DB, |t| {
        taken_at(&controls, t)
    });
    controls.set("threshold", found_threshold);
    let why = Why::of(WhyKind::Sibilance)
        .hz(f64::from(found.hz).round())
        .db(TAKE_DB)
        .value((f64::from(found.share) * 100.0).round());
    controls.done(vec![why])
}

/// ⛔ **A gate**: between the measured floor and body — 6 dB over the floor, or three tenths of
/// the way up, whichever is higher; nothing where the part never falls to a floor.
fn gate(mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    let (floor, body) = given.measured.floor_and_body();
    let gap = f64::from(body - floor);
    if gap < 12.0 {
        return Outcome::only(Why::of(WhyKind::NoGap).db(tenths(gap)));
    }
    let threshold = half_db(f64::from(floor) + (0.3 * gap).max(6.0));
    controls.set("threshold", threshold);
    let why = Why::of(WhyKind::Gate).db(threshold).value(tenths(gap));
    controls.done(vec![why])
}

/// ⛔ **A limiter**: a −1 dBTP ceiling, and the gain that has it take about 2 dB off the peaks
/// (at most 12 dB of gain).
fn limiter(mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    let peak = f64::from(given.measured.true_peak);
    controls.set("ceiling", -1.0);
    controls.set("gain", half_db((-1.0 - peak + 2.0).clamp(0.0, 12.0)));
    if controls.to.is_empty() {
        return Outcome::nothing(WhyKind::Fine);
    }
    let why = Why::of(WhyKind::Limit).db(tenths(peak));
    controls.done(vec![why])
}

/// ⛔ **A clipper**: its ceiling where the loudest thousandth of the samples starts.
fn clipper(mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    let trial = Trial::loudest(given);
    let magnitudes: Vec<f32> = trial
        .left
        .iter()
        .chain(trial.right)
        .map(|x| x.abs())
        .collect();
    let top = percentile_of(&magnitudes, 0.999);
    if top <= 1e-6 {
        return Outcome::nothing(WhyKind::Silent);
    }
    let level = 20.0 * f64::from(top).log10();
    let drive = controls.get("drive").unwrap_or(0.0);
    controls.set("ceiling", half_db(level + drive));
    if controls.to.is_empty() {
        return Outcome::nothing(WhyKind::Fine);
    }
    let why = Why::of(WhyKind::Clip).db(tenths(level));
    controls.done(vec![why])
}

/// ⛔ **A transient shaper**: a part with little crest gets attack, one with a lot loses some.
fn transient(mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    let crest = f64::from(given.measured.crest_db());
    let rounded = tenths(crest);
    if crest <= 10.0 {
        controls.set("attack", 4.0);
        let why = Why::of(WhyKind::Punch).value(rounded);
        return controls.done(vec![why]);
    }
    if crest >= 20.0 {
        controls.set("attack", -3.0);
        let why = Why::of(WhyKind::Tame).value(rounded);
        return controls.done(vec![why]);
    }
    Outcome::only(Why::of(WhyKind::Fine).value(rounded))
}

/// ⛔ **Colour, matched**: the device tried at its settings with its output at 0 dB, and the
/// output set to what it added (or took away), so switching it off compares like with like.
fn matched(type_id: &str, mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    let Some(output) = controls.index("output") else {
        return Outcome::nothing(WhyKind::Taste);
    };
    let trial = Trial::loudest(given);
    let mut values = controls.planned();
    values[output] = 0.0;
    let Some(out) = run(
        type_id,
        &values,
        trial.left,
        trial.right,
        given.bpm,
        given.seed,
    ) else {
        return Outcome::nothing(WhyKind::Taste);
    };
    let Some((before, after)) = loudnesses((trial.left, trial.right), (&out.0, &out.1)) else {
        return Outcome::nothing(WhyKind::Silent);
    };
    let added = f64::from(after - before);
    controls.set("output", half_db(-added));
    if controls.to.is_empty() || added.abs() < 0.5 {
        return Outcome::nothing(WhyKind::Fine);
    }
    let why = Why::of(WhyKind::LevelMatch).db(tenths(added));
    controls.done(vec![why])
}

/// How many beats a note-value label lasts.
fn label_beats(label: &str, beats_per_bar: f64) -> Option<f64> {
    match label {
        "1/16" => Some(0.25),
        "1/8T" => Some(1.0 / 3.0),
        "1/8" => Some(0.5),
        "1/4T" => Some(2.0 / 3.0),
        "1/4" => Some(1.0),
        "1/2" => Some(2.0),
        "1/1" | "1 bar" => Some(beats_per_bar),
        _ => None,
    }
}

/// ⛔ **The note value an echo lands on**: the one nearest the part's own pulse (its mean gap
/// between onsets, in the song's beats), from a sixteenth to a half; a part that holds takes the
/// half.
fn echo_division(gap: Option<f32>, bpm: f64) -> &'static str {
    const VALUES: [(&str, f64); 4] = [("1/16", 0.25), ("1/8", 0.5), ("1/4", 1.0), ("1/2", 2.0)];
    let Some(beats) = gap.map(|seconds| f64::from(seconds) * bpm / 60.0) else {
        return "1/2";
    };
    let off = |value: f64| (value / beats).log2().abs();
    VALUES
        .iter()
        .min_by(|a, b| off(a.1).total_cmp(&off(b.1)))
        .map_or("1/4", |value| value.0)
}

/// ⛔ **How long a room lasts, in beats**: four of the part's own gaps between onsets, 1 to 8
/// beats; a part that holds rings the longest.
fn space_beats(gap: Option<f32>, bpm: f64) -> f64 {
    gap.map_or(8.0, |seconds| {
        (4.0 * f64::from(seconds) * bpm / 60.0).clamp(1.0, 8.0)
    })
}

/// The song's tempo, rounded for a sentence.
fn bpm_said(given: &Given<'_>) -> f64 {
    tenths(given.bpm)
}

/// ⛔ **An echo on the song's grid**: [`echo_division`]'s note value (synced where the device can sync,
/// its time in ms beside it), and the feedback that lets the echoes fall 60 dB in two bars.
fn delay(mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    let label = echo_division(given.measured.onset_gap(), given.bpm);
    let Some(beats) = label_beats(label, given.beats_per_bar) else {
        return Outcome::nothing(WhyKind::Taste);
    };
    let interval = beats_ms(given.bpm, beats);
    let time_is_a_selector = controls
        .param("time")
        .is_some_and(|param| param.unit == Unit::Choice);
    if time_is_a_selector {
        if !controls.choose("time", label) {
            return Outcome::nothing(WhyKind::Taste);
        }
    } else {
        controls.choose("sync", label);
        controls.set("time", tenths(interval));
    }
    let fall = beats_ms(given.bpm, 2.0 * given.beats_per_bar);
    controls.set("feedback", feedback_percent(interval, fall).round());
    if controls.to.is_empty() {
        return Outcome::nothing(WhyKind::Fine);
    }
    let why = Why::of(WhyKind::Echo).value(bpm_said(given));
    controls.done(vec![why])
}

/// ⛔ **A room in time**: its decay [`space_beats`], its pre-delay a 64th note (5–40 ms), its
/// low cut keeping the tail out of the low end.
fn reverb(mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    let decay = beats_ms(
        given.bpm,
        space_beats(given.measured.onset_gap(), given.bpm),
    ) / 1_000.0;
    controls.set("decay", (decay * 100.0).round() / 100.0);
    controls.set(
        "predelay",
        beats_ms(given.bpm, 1.0 / 16.0).clamp(5.0, 40.0).round(),
    );
    controls.set(
        "low_cut",
        if given.measured.lives_low() {
            100.0
        } else {
            200.0
        },
    );
    if controls.to.is_empty() {
        return Outcome::nothing(WhyKind::Fine);
    }
    let why = Why::of(WhyKind::Space).value(bpm_said(given));
    controls.done(vec![why])
}

/// ⛔ **A sweep once a bar**: synced to a bar where the device can sync, its rate one cycle a bar
/// otherwise.
fn sweep(mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    if !controls.choose("sync", "1 bar") {
        let bar_ms = beats_ms(given.bpm, given.beats_per_bar);
        controls.set("rate", (100_000.0 / bar_ms).round() / 100.0);
    }
    if controls.to.is_empty() {
        return Outcome::nothing(WhyKind::Fine);
    }
    let why = Why::of(WhyKind::Rate).value(bpm_said(given));
    controls.done(vec![why])
}

/// ⛔ **The width, mono-safe**: a part nearly all side has a channel turned over; a part whose
/// channels fight is narrowed to the widest width that keeps them above [`MONO_SAFE`]; a wide low
/// end is folded mono below 120 Hz.
fn width(mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    if controls
        .get("rotate")
        .is_some_and(|degrees| degrees.abs() > 0.5)
    {
        return Outcome::nothing(WhyKind::Taste);
    }
    let flipped = |id: &str, controls: &Controls<'_>| controls.get(id).is_some_and(|on| on >= 0.5);
    let mut field: StereoField = given.measured.stereo;
    if flipped("invert_l", &controls) != flipped("invert_r", &controls) {
        field = field.inverted();
    }
    let mut reasons = Vec::new();
    let correlation = |value: f32| (f64::from(value) * 100.0).round() / 100.0;
    if field.correlation() <= -0.5 && field.side > field.mid {
        let now = flipped("invert_r", &controls);
        controls.set("invert_r", if now { 0.0 } else { 1.0 });
        reasons.push(Why::of(WhyKind::Polarity).value(correlation(field.correlation())));
        field = field.inverted();
    }
    let current = controls.get("width").unwrap_or(100.0) / 100.0;
    if let Some(safe) = field.widest_safe(current, MONO_SAFE) {
        reasons.push(Why::of(WhyKind::Width).value(correlation(field.correlation_at(current))));
        controls.set("width", (safe * 100.0).round());
    }
    let folding = controls.get("mono_below").is_some_and(|hz| hz > 20.5);
    if field.low_correlation < 0.5 && !folding {
        controls.set("mono_below", 120.0);
        reasons.push(Why::of(WhyKind::LowEnd).value(correlation(field.low_correlation)));
    }
    if controls.to.is_empty() {
        return Outcome::only(Why::of(WhyKind::Fine).value(correlation(field.correlation())));
    }
    controls.done(reasons)
}

/// ⛔ **The doubler's spread from the part's own width**: a mono part spread wide, a wide part
/// spread less so the sum stays mono-safe.
fn doubler(mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    let correlation = given.measured.stereo.correlation();
    let said = (f64::from(correlation) * 100.0).round() / 100.0;
    let spread = controls.get("spread").unwrap_or(80.0);
    if correlation >= 0.9 && spread < 70.0 {
        controls.set("spread", 80.0);
        return controls.done(vec![Why::of(WhyKind::DoubleWide).value(said)]);
    }
    if correlation < 0.5 && spread > 50.0 {
        controls.set("spread", 40.0);
        return controls.done(vec![Why::of(WhyKind::DoubleNarrow).value(said)]);
    }
    Outcome::only(Why::of(WhyKind::Fine).value(said))
}

/// ⛔⛔ **The ducker: the producer's to set** (2026-12-05 night, the owner's *"One track at a time"*).
/// It once set its threshold under the key's loud moments and its depth from how much of the part
/// shares the key's loudest band: a rule reading another track, which is the shape Landr's
/// US 9,654,869 B2 claims (processing rules, at least one spanning several tracks; in force to
/// 2033-10-10; `docs/legal/decisions-2026-12-05.md` § 13). Now it reads nothing and moves
/// nothing: a matter of taste. ⛔ Never read the key track here again before the patent ends.
fn ducker(_controls: Controls<'_>, _given: &Given<'_>) -> Outcome {
    Outcome::nothing(WhyKind::Taste)
}

/// ⛔ **Noise reduction**: as much reduction as the gap between the part and its floor allows,
/// less 12 dB (6 … 24); nothing where the part is close to its floor.
fn denoise(mut controls: Controls<'_>, given: &Given<'_>) -> Outcome {
    let (floor, body) = given.measured.floor_and_body();
    let gap = f64::from(body - floor);
    let said = tenths(gap);
    if gap < 15.0 {
        return Outcome::only(Why::of(WhyKind::NoGap).db(said));
    }
    controls.set("reduction", (gap - 12.0).clamp(6.0, 24.0).round());
    if controls.to.is_empty() {
        return Outcome::nothing(WhyKind::Fine);
    }
    let why = Why::of(WhyKind::Noise).value(said);
    controls.done(vec![why])
}

/// ⛔ **The strip itself, tried**: the roster's own strip (`wavelyne_dsp::strip::StripFx`) at
/// `knobs`, run over `left` and `right` — so a compressor's threshold is found on what its
/// detector will really hear, after the EQ moves the same suggestion makes.
fn strip_run(
    knobs: wavelyne_dsp::strip::StripKnobs,
    left: &[f32],
    right: &[f32],
    bpm: f64,
    seed: u64,
) -> (Vec<f32>, Vec<f32>) {
    let mut strip = wavelyne_dsp::strip::StripFx::boxed(f64::from(RATE), BLOCK);
    for (at, value) in knobs.params().into_iter().enumerate() {
        strip.set_param(at, value);
    }
    strip.settle();
    run_built(strip.as_mut(), left, right, bpm, seed)
}

/// ⛔⛔ **THE STRIP'S KNOBS' RULE** — what arrives at the knobs (`given`: the whole chain, the knobs
/// at rest) read for the knobs at `fx`: the Low shelf for boom under 120 Hz on a part that does
/// not live there ([`Measurement::lives_low`]), the High shelf for a dull or a harsh top, the
/// compressor for [`reduction_for`] its crest. The knobs it moves (each to a value, unclamped) and
/// why.
pub(crate) fn strip(fx: &StripFx, given: &Given<'_>) -> (Vec<(StripFxField, f64)>, Vec<Why>) {
    let measured = given.measured;
    let mut to: Vec<(StripFxField, f64)> = Vec::new();
    let mut reasons = Vec::new();
    if !measured.heard() {
        reasons.push(Why::of(WhyKind::Silent));
        return (to, reasons);
    }
    let low = measured.share_below(120.0);
    // ⛔ The cut grows with the boom: 3 dB where a quarter of the part is under 120 Hz, a dB and a
    // half more for every dB past that, at most 9 (the shelf's own depth).
    let cut = -((3.0 + (f64::from(low) + 6.0).max(0.0) * 1.5).min(9.0) * 2.0).round() / 2.0;
    if !measured.lives_low() && low >= -6.0 && f64::from(fx.eq_low_db) > cut {
        to.push((StripFxField::EqLowDb, cut));
        reasons.push(Why::of(WhyKind::Boom).hz(120.0).db(f64::from(low).round()));
    }
    let top = measured.share_between(6_000.0, 20_000.0);
    let dull_ok = !measured.lives_low();
    if dull_ok && top <= -35.0 && fx.eq_high_db < 3.0 {
        to.push((StripFxField::EqHighDb, 3.0));
        reasons.push(
            Why::of(WhyKind::Dull)
                .hz(6_000.0)
                .db(f64::from(top).round()),
        );
    } else if top >= -8.0 && fx.eq_high_db > -2.0 {
        to.push((StripFxField::EqHighDb, -2.0));
        reasons.push(
            Why::of(WhyKind::Harsh)
                .hz(6_000.0)
                .db(f64::from(top).round()),
        );
    }
    let trial = Trial::loudest(given);
    let window = measured.window;
    // ⚠ The knobs as they will be: the producer's, with this suggestion's EQ moves.
    let mut knobs = crate::mixer::strip_knobs(fx);
    for &(field, value) in &to {
        match field {
            StripFxField::EqLowDb => knobs.eq_low_db = value,
            StripFxField::EqHighDb => knobs.eq_high_db = value,
            _ => {}
        }
    }
    // The strip with its compressor on at `threshold` and `ratio`, no makeup.
    let compressed = |threshold: f64, ratio: f64| {
        let mut on = knobs;
        on.compressor_on = 1.0;
        on.compressor_threshold_db = threshold;
        on.compressor_ratio = ratio;
        on.compressor_makeup_db = 0.0;
        strip_run(on, trial.left, trial.right, given.bpm, given.seed)
    };
    // ⛔ The reduction is the compressor's alone: the strip with it, against the strip without
    // it — so an EQ cut is never counted as compression.
    let without = {
        let mut off = knobs;
        off.compressor_on = 0.0;
        strip_run(off, trial.left, trial.right, given.bpm, given.seed)
    };
    let taken = |threshold: f64, ratio: f64| -> f64 {
        let out = compressed(threshold, ratio);
        reduction_db((&without.0, &without.1), (&out.0, &out.1), window)
    };
    let on = fx.compressor_on >= 0.5;
    let now = if on {
        taken(
            f64::from(fx.compressor_threshold_db),
            f64::from(fx.compressor_ratio),
        )
    } else {
        0.0
    };
    let target = reduction_for(f64::from(measured.crest_db()));
    if (now - target).abs() > 1.0 {
        let ratio = ratio_for(f64::from(measured.crest_db()));
        let (lo, hi) = StripFxField::CompressorThresholdDb.range();
        let threshold = threshold_search(f64::from(lo), f64::from(hi), target, |t| taken(t, ratio));
        // ⛔ The makeup that gives back what the compressor took, on the strip itself.
        let out = compressed(threshold, ratio);
        let makeup = loudnesses((&without.0, &without.1), (&out.0, &out.1))
            .map_or(0.0, |(before, after)| half_db(f64::from(before - after)));
        to.push((StripFxField::CompressorOn, 1.0));
        to.push((StripFxField::CompressorThresholdDb, threshold));
        to.push((StripFxField::CompressorRatio, ratio));
        to.push((StripFxField::CompressorMakeupDb, makeup));
        reasons.push(Why::of(WhyKind::Reduction).db(target).value(tenths(now)));
    }
    (to, reasons)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_audio_effect_on_the_roster_has_a_rule() {
        for spec in wavelyne_dsp::registry::ALL.iter().filter(|spec| {
            spec.domain == wavelyne_dsp::device::Domain::Audio
                && spec.status == wavelyne_dsp::device::Status::Built
        }) {
            let job = job_of(spec.type_id, spec);
            // ⛔ A device left to taste must have no level of its own to match.
            if job == Job::Taste {
                assert!(
                    !spec.params.iter().any(|param| param.id == "output"),
                    "{} has an output and no rule",
                    spec.type_id
                );
            }
            // Every control a rule names is one the device has.
            for (id, needed) in [
                (
                    "eq",
                    &["shape1", "freq1", "gain1", "q1", "shape3", "freq3"][..],
                ),
                (
                    "channel_strip",
                    &["high_pass", "low_mid_gain", "high_mid_freq", "mid_q"][..],
                ),
                ("compressor", &["threshold", "ratio", "makeup", "mix"][..]),
                (
                    "bus_compressor",
                    &["threshold", "ratio", "makeup", "mix"][..],
                ),
                ("de_esser", &["threshold", "frequency", "mix"][..]),
                ("gate", &["threshold"][..]),
                ("limiter", &["ceiling", "gain"][..]),
                (
                    "utility",
                    &["width", "invert_r", "mono_below", "rotate"][..],
                ),
                ("delay", &["time", "sync", "feedback"][..]),
                ("reverb", &["decay", "predelay", "low_cut"][..]),
                ("doubler", &["spread"][..]),
                ("ducker", &["threshold", "depth"][..]),
            ] {
                if spec.type_id == id {
                    for want in needed {
                        assert!(
                            spec.params.iter().any(|param| param.id == *want),
                            "{id} has no {want}"
                        );
                    }
                }
            }
        }
    }

    /// Every built audio effect on the roster.
    fn built_audio_effects() -> impl Iterator<Item = &'static DeviceSpec> {
        wavelyne_dsp::registry::ALL.iter().filter(|spec| {
            spec.domain == wavelyne_dsp::device::Domain::Audio
                && spec.status == wavelyne_dsp::device::Status::Built
        })
    }

    #[test]
    fn every_built_audio_effect_is_named_in_the_table() {
        // ⛔ 425.2: a device the table does not name got a rule, or none, by the fallback — and
        // nothing went red. Every one is named now, the matters of taste too.
        let unnamed: Vec<&str> = built_audio_effects()
            .filter(|spec| named(spec.type_id).is_none())
            .map(|spec| spec.type_id)
            .collect();
        assert!(
            unnamed.is_empty(),
            "⛔ on the roster with no rule decided for them — name each in `JOBS`: {unnamed:?}"
        );
        // And every name in the table is a built audio effect: a stale or misspelt name is a
        // device whose card suggests by the fallback.
        for (id, _) in JOBS {
            assert!(
                built_audio_effects().any(|spec| spec.type_id == *id),
                "`JOBS` names {id}, which is not a built audio effect"
            );
        }
    }

    /// ⛔⛔ The ducker's suggestion moves nothing and reads no other track (2026-12-05, the owner's
    /// *"One track at a time"*; Landr US 9,654,869 B2): a loud part asks it for nothing.
    #[test]
    fn the_ducker_suggests_nothing_and_reads_no_other_track() {
        let spec = wavelyne_dsp::registry::ALL
            .iter()
            .find(|spec| spec.type_id == "ducker")
            .expect("the ducker is on the roster");
        let values: Vec<f64> = spec.params.iter().map(|param| param.default).collect();
        #[allow(clippy::cast_precision_loss)]
        let tone: Vec<f32> = (0..(RATE as usize))
            .map(|i| 0.5 * (i as f32 * 0.05).sin())
            .collect();
        let heard = Heard {
            left: tone.clone(),
            right: tone,
        };
        let measured = wavelyne_studio::suggest::measure(&heard.left, &heard.right, RATE_F32);
        let given = Given {
            heard: &heard,
            measured: &measured,
            bpm: 120.0,
            beats_per_bar: 4.0,
            seed: 1,
        };
        let outcome = suggest("ducker", spec, &values, &given);
        assert!(outcome.to.is_empty(), "the ducker moved {:?}", outcome.to);
    }

    #[test]
    fn every_rule_writes_only_controls_its_devices_have() {
        // ⛔ 425.2: the controls each rule reads or writes, checked for EVERY device the table
        // gives that rule — a control a rule names and its device lacks is a move that silently
        // never happens.
        for spec in built_audio_effects() {
            let job = job_of(spec.type_id, spec);
            let needed: &[&str] = match job {
                Job::BandEq => &[
                    "shape1", "freq1", "gain1", "q1", "shape2", "freq2", "gain2", "q2", "shape3",
                    "freq3", "gain3", "q3", "shape4", "freq4", "gain4", "q4",
                ],
                Job::ChannelEq => &[
                    "high_pass",
                    "low_mid_gain",
                    "low_mid_freq",
                    "high_mid_gain",
                    "high_mid_freq",
                    "mid_q",
                ],
                Job::ProgramEq => &["low_freq", "low_cut", "output"],
                Job::Compressor | Job::SteppedCompressor => {
                    &["threshold", "ratio", "makeup", "mix"]
                }
                Job::DeEsser => &["threshold", "range", "frequency", "mix"],
                Job::Gate => &["threshold"],
                Job::Limiter => &["ceiling", "gain"],
                Job::Clipper => &["ceiling", "drive"],
                Job::Transient => &["attack"],
                Job::Matched => &["output"],
                Job::Delay => &["time", "sync", "feedback"],
                Job::NoteDelay => &["time", "feedback"],
                Job::Reverb => &["decay"],
                Job::Sweep => &["rate"],
                Job::Width => &["width", "invert_l", "invert_r", "mono_below", "rotate"],
                Job::Doubler => &["spread"],
                // ⛔ It reads and moves nothing since 2026-12-05 (`ducker` says why).
                Job::Ducker => &[],
                Job::Denoise => &["reduction"],
                Job::Taste => &[],
            };
            for want in needed {
                assert!(
                    spec.params.iter().any(|param| param.id == *want),
                    "{} is read by {job:?} and has no {want}",
                    spec.type_id
                );
            }
            if job == Job::Taste {
                assert!(
                    !spec.params.iter().any(|param| param.id == "output"),
                    "{} has an output and is left to taste",
                    spec.type_id
                );
            }
        }
    }

    #[test]
    fn a_threshold_search_lands_where_the_reduction_is_asked() {
        // A made-up compressor: everything over the threshold, at 4:1, three quarters taken.
        let level = -12.0;
        let taken = |threshold: f64| ((level - threshold) * 0.75).max(0.0);
        let found = threshold_search(-60.0, 0.0, 6.0, taken);
        assert!((taken(found) - 6.0).abs() <= 0.5, "{found}");
        // Out of reach either way: the end of the range.
        assert!((threshold_search(-60.0, 0.0, 60.0, taken) + 60.0).abs() < 1e-9);
        assert!(threshold_search(-60.0, -20.0, 0.0, |_| 10.0).abs() > 0.0);
    }
}
