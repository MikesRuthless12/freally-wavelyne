//! A reference song's kit, rebuilt on MIDI Master's own drum machine (TASK-242).
//!
//! Each lane's stacked hit (`freally_extract::reference::stack`) is matched by
//! the drum machine's knobs: the machine whose voice fits best is picked
//! (808, 909, 707 or 606), its pitch, decay, tone, snap, click, drive and level
//! are fitted by `freally_match`, and a smooth EQ of at most 24 bands closes the
//! last of the tone. What comes back is a [`DrumRecipe`] (knobs, EQ, seed and
//! the synth's version) and the one-shot it renders, bit for bit, every time.
//!
//! ⛔⛔ **Rebuilt from knobs, never from the recording** (Phase 6.7, rule 1). The
//! stacked hit is only ever compared against; the one-shot is the drum
//! machine's own render through an EQ, and nothing of the song reaches it.

use engine::midi::gm_drum_note;
use engine::pattern::Lane;
use serde::{Deserialize, Serialize};
use synth::drummachine::DrumMachineKind;
use synth::patch::Patch;

use crate::audition::{NoteEvent, NoteRenderer};
use crate::drumkit::{patch_for, Machine};

/// How the recipe's sound is made, written down so it renders again exactly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DrumRecipe {
    pub lane: Lane,
    pub machine: Machine,
    pub kind: DrumMachineKind,
    /// `[tune, decay, tone, snappy, attack, drive, level]`, the drum machine's
    /// own units (`synth::drummachine::DrumMachineParams`).
    pub knobs: Vec<f32>,
    /// The match EQ: a gain in dB per band ([`EQ_BANDS`] log bands, 30 Hz to
    /// 10 kHz), at most ±[`EQ_LIMIT_DB`].
    pub eq: Vec<f32>,
    /// The seed the fit ran on.
    pub seed: u64,
    /// The synth this was fitted on (`CARGO_PKG_VERSION`): a recipe re-renders
    /// bit for bit on the same version.
    pub synth: String,
    /// The rate the one-shot is rendered at.
    pub rate: f32,
}

/// The match EQ's bands.
pub const EQ_BANDS: usize = 24;
/// The most the EQ moves any band.
pub const EQ_LIMIT_DB: f32 = 12.0;
/// The knobs fitted, in the order a recipe stores them.
const KNOBS: [(f32, f32); 7] = [
    (-12.0, 12.0), // tune, semitones
    (0.0, 1.0),    // decay
    (0.0, 1.0),    // tone
    (0.0, 1.0),    // snappy
    (0.0, 1.0),    // attack
    (0.0, 0.8),    // drive
    (0.05, 1.0),   // level
];

fn patch(machine: Machine, lane: Lane, knobs: &[f32]) -> Option<Patch> {
    let mut patch = patch_for(machine, lane)?;
    let m = &mut patch.model.drum_machine;
    m.tune = knobs[0];
    m.decay = knobs[1];
    m.tone = knobs[2];
    m.snappy = knobs[3];
    m.attack = knobs[4];
    m.drive = knobs[5];
    m.level = knobs[6];
    Some(patch)
}

/// One hit of `machine`'s `lane` at `knobs`, mono, `length` samples at `rate`.
fn hit(
    renderer: &mut NoteRenderer,
    machine: Machine,
    lane: Lane,
    knobs: &[f32],
    length: usize,
) -> Vec<f32> {
    let Some(patch) = patch(machine, lane, knobs) else {
        return vec![0.0; length];
    };
    let note = NoteEvent {
        at: 0.0,
        hold: 0.1,
        pitch: gm_drum_note(lane),
        velocity: 112,
    };
    let seconds = length as f32 / renderer.sample_rate();
    renderer
        .render_patch(&patch, 0x0DEC_0DE5, &[note], &[], seconds)
        .mono(length)
}

struct DrumTarget {
    renderer: NoteRenderer,
    machine: Machine,
    lane: Lane,
    length: usize,
    /// The band the reference was stacked in: the render is heard in it too.
    band: (f32, f32),
}

impl freally_match::Target for DrumTarget {
    fn bounds(&self) -> Vec<(f32, f32)> {
        KNOBS.to_vec()
    }
    fn render(&mut self, knobs: &[f32]) -> Vec<f32> {
        let rate = self.renderer.sample_rate();
        limit(
            &hit(
                &mut self.renderer,
                self.machine,
                self.lane,
                knobs,
                self.length,
            ),
            self.band,
            rate,
        )
    }
}

/// `x` with everything outside `band` (Hz) taken out, by one FFT.
fn limit(x: &[f32], (low, high): (f32, f32), rate: f32) -> Vec<f32> {
    if low <= 0.0 && high >= rate / 2.0 {
        return x.to_vec();
    }
    let n = (x.len() * 2).next_power_of_two().max(256);
    let mut re: Vec<f32> = (0..n).map(|i| x.get(i).copied().unwrap_or(0.0)).collect();
    let mut im = vec![0.0f32; n];
    synth::fft::fft_inplace(&mut re, &mut im, false);
    for k in 0..n {
        let bin = if k <= n / 2 { k } else { n - k };
        let hz = bin as f32 * rate / n as f32;
        if hz < low || hz > high {
            re[k] = 0.0;
            im[k] = 0.0;
        }
    }
    synth::fft::fft_inplace(&mut re, &mut im, true);
    re.truncate(x.len());
    re
}

/// The factory knobs, as a first guess.
fn stock() -> Vec<f32> {
    vec![0.0, 0.5, 0.5, 0.5, 0.5, 0.0, 1.0]
}

/// Fit one lane's stacked hit (`reference`, mono at `rate`, stacked in `band`
/// Hz) on the drum machine. `budget` is the renders the whole fit may spend.
/// The one-shot that comes back is full-band: the band only says where the
/// reference can be trusted.
///
/// The machine is chosen by rule-of-measure: each of the four machines that
/// has this lane gets an eighth of the budget, and the nearest takes the rest.
#[must_use]
pub fn fit_lane(
    lane: Lane,
    reference: &[f32],
    band: (f32, f32),
    rate: f32,
    seed: u64,
    budget: usize,
) -> Option<(DrumRecipe, Vec<f32>)> {
    let length = reference.len();
    let machines: Vec<Machine> = Machine::ALL
        .iter()
        .copied()
        .filter(|m| patch_for(*m, lane).is_some())
        .collect();
    if machines.is_empty() || length == 0 {
        return None;
    }
    let trial = (budget / 8).max(16);
    let mut best: Option<(Machine, freally_match::Fit)> = None;
    for machine in machines {
        let mut target = DrumTarget {
            renderer: NoteRenderer::new(rate),
            machine,
            lane,
            length,
            band,
        };
        let found = freally_match::fit(&mut target, reference, rate, seed, trial, Some(&stock()));
        if best
            .as_ref()
            .is_none_or(|(_, b)| found.distance < b.distance)
        {
            best = Some((machine, found));
        }
    }
    let (machine, first) = best?;
    let mut target = DrumTarget {
        renderer: NoteRenderer::new(rate),
        machine,
        lane,
        length,
        band,
    };
    let spent = trial * 4;
    let found = freally_match::fit(
        &mut target,
        reference,
        rate,
        seed,
        budget.saturating_sub(spent).max(trial),
        Some(&first.knobs),
    );
    let found = if found.distance <= first.distance {
        found
    } else {
        first
    };
    let raw = hit(&mut target.renderer, machine, lane, &found.knobs, length);
    // ⚠ The EQ is kept only where it brings the sound nearer, judged in the
    // band the reference was stacked in; outside it, it stays flat.
    let heard = limit(&raw, band, rate);
    let mut eq = match_eq(&heard, reference, rate);
    let edges = band_edges();
    for (b, gain) in eq.iter_mut().enumerate() {
        if edges[b + 1] < band.0 || edges[b] > band.1 {
            *gain = 0.0;
        }
    }
    let with_eq = freally_match::distance(
        &limit(&apply_eq(&raw, &eq, rate), band, rate),
        reference,
        rate,
    );
    if with_eq >= found.distance {
        eq = vec![0.0; EQ_BANDS];
    }
    let recipe = DrumRecipe {
        lane,
        machine,
        kind: crate::drumkit::voice_for(machine, lane)?,
        knobs: found.knobs,
        eq,
        seed,
        synth: synth_version().to_owned(),
        rate,
    };
    let sound = apply_eq(&raw, &recipe.eq, rate);
    Some((recipe, sound))
}

/// A recipe's one-shot, rendered again: the same bytes on the same synth.
#[must_use]
pub fn render(recipe: &DrumRecipe, length: usize) -> Vec<f32> {
    let mut renderer = NoteRenderer::new(recipe.rate);
    let raw = hit(
        &mut renderer,
        recipe.machine,
        recipe.lane,
        &recipe.knobs,
        length,
    );
    apply_eq(&raw, &recipe.eq, recipe.rate)
}

/// The synth's version, which a recipe is held to.
#[must_use]
pub fn synth_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn band_edges() -> [f32; EQ_BANDS + 1] {
    let (lo, hi) = (30.0f32, 10_000.0f32);
    let mut edges = [0.0; EQ_BANDS + 1];
    for (i, e) in edges.iter_mut().enumerate() {
        *e = lo * (hi / lo).powf(i as f32 / EQ_BANDS as f32);
    }
    edges
}

fn band_power(x: &[f32], rate: f32) -> [f64; EQ_BANDS] {
    let n = x.len().next_power_of_two().max(256);
    let mut re: Vec<f32> = (0..n).map(|i| x.get(i).copied().unwrap_or(0.0)).collect();
    let mut im = vec![0.0f32; n];
    synth::fft::fft_inplace(&mut re, &mut im, false);
    let edges = band_edges();
    let mut out = [0.0f64; EQ_BANDS];
    for k in 1..n / 2 {
        let hz = k as f32 * rate / n as f32;
        if let Some(b) = (0..EQ_BANDS).find(|&b| hz >= edges[b] && hz < edges[b + 1]) {
            out[b] += f64::from(re[k] * re[k] + im[k] * im[k]);
        }
    }
    out
}

/// The smooth EQ that takes `sound` towards `reference`: per band, the dB the
/// reference has over the sound, averaged with its neighbours, within
/// ±[`EQ_LIMIT_DB`]; a band either side leaves empty is left alone.
fn match_eq(sound: &[f32], reference: &[f32], rate: f32) -> Vec<f32> {
    let (a, b) = (band_power(sound, rate), band_power(reference, rate));
    let raw: Vec<f32> = (0..EQ_BANDS)
        .map(|i| {
            if a[i] <= 1e-12 || b[i] <= 1e-12 {
                0.0
            } else {
                (10.0 * (b[i] / a[i]).log10()) as f32
            }
        })
        .collect();
    (0..EQ_BANDS)
        .map(|i| {
            let from = i.saturating_sub(1);
            let to = (i + 2).min(EQ_BANDS);
            let mean = raw[from..to].iter().sum::<f32>() / (to - from) as f32;
            mean.clamp(-EQ_LIMIT_DB, EQ_LIMIT_DB)
        })
        .collect()
}

/// `x` through the EQ, by one FFT over the whole one-shot.
fn apply_eq(x: &[f32], eq: &[f32], rate: f32) -> Vec<f32> {
    if eq.iter().all(|g| g.abs() < 1e-6) {
        return x.to_vec();
    }
    let n = (x.len() * 2).next_power_of_two().max(256);
    let mut re: Vec<f32> = (0..n).map(|i| x.get(i).copied().unwrap_or(0.0)).collect();
    let mut im = vec![0.0f32; n];
    synth::fft::fft_inplace(&mut re, &mut im, false);
    let edges = band_edges();
    let gain_at = |hz: f32| -> f32 {
        // Linear in log frequency between band centres, flat beyond the ends.
        let centre = |b: usize| (edges[b] * edges[b + 1]).sqrt();
        if hz <= centre(0) {
            return eq[0];
        }
        if hz >= centre(EQ_BANDS - 1) {
            return eq[EQ_BANDS - 1];
        }
        let b = (0..EQ_BANDS - 1)
            .find(|&b| hz < centre(b + 1))
            .unwrap_or(EQ_BANDS - 2);
        let t = (hz / centre(b)).ln() / (centre(b + 1) / centre(b)).ln();
        eq[b] + t * (eq[b + 1] - eq[b])
    };
    for k in 0..n {
        let bin = if k <= n / 2 { k } else { n - k };
        let hz = bin as f32 * rate / n as f32;
        let g = crate::pad_tweaks::db_to_linear(gain_at(hz.max(1.0)));
        re[k] *= g;
        im[k] *= g;
    }
    synth::fft::fft_inplace(&mut re, &mut im, true);
    re.truncate(x.len());
    re
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 22_050.0;

    /// ⛔ TASK-242's round trip: a kit rendered from known knobs is fitted back
    /// within tolerance, and the same input and seed give identical bytes.
    ///
    /// ⚠ Held to how it **sounds**, not to which box made it: an 808 at the
    /// right knobs lands nearer a 909 kick (0.09) than the 909 does from its
    /// stock knobs in a short trial (0.23), and either is a kick that sounds
    /// like the reference.
    #[test]
    fn a_kick_from_known_knobs_is_fitted_back_and_renders_the_same_twice() {
        let length = (0.5 * RATE) as usize;
        let known = [-3.0, 0.62, 0.35, 0.5, 0.7, 0.2, 0.8];
        let mut renderer = NoteRenderer::new(RATE);
        let reference = hit(&mut renderer, Machine::Tr909, Lane::Kick, &known, length);
        let stock_909 = hit(&mut renderer, Machine::Tr909, Lane::Kick, &stock(), length);
        let full = (0.0, RATE / 2.0);

        let (recipe, sound) =
            fit_lane(Lane::Kick, &reference, full, RATE, 11, 320).expect("a kick fits");
        let fitted = freally_match::distance(&sound, &reference, RATE);
        let start = freally_match::distance(&stock_909, &reference, RATE);
        assert!(
            fitted < 0.15,
            "fitted {fitted:.3} from the reference: {recipe:?}"
        );
        assert!(
            fitted < start / 2.0,
            "no better than the stock kick: {fitted:.3} against {start:.3}"
        );

        let again = fit_lane(Lane::Kick, &reference, full, RATE, 11, 320).expect("a kick fits");
        assert_eq!(again.0, recipe, "the same seed fitted different knobs");
        assert_eq!(
            render(&recipe, length),
            sound,
            "a recipe did not render bit for bit"
        );
    }

    #[test]
    fn the_eq_is_flat_for_a_sound_that_already_matches() {
        let length = (0.3 * RATE) as usize;
        let mut renderer = NoteRenderer::new(RATE);
        let a = hit(&mut renderer, Machine::Tr808, Lane::Snare, &stock(), length);
        let eq = match_eq(&a, &a, RATE);
        assert!(eq.iter().all(|g| g.abs() < 1e-3), "{eq:?}");
        assert_eq!(apply_eq(&a, &eq, RATE), a);
    }
}
