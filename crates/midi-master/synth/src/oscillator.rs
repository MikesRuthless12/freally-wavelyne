//! Wavetable oscillator with unison, stereo spread, and phase-shaping "warp"
//! modes. One instance renders one oscillator slot of one voice.

use crate::rng::Rng;
use crate::wavetable::Wavetable;
use core::f32::consts::PI;

pub const MAX_UNISON: usize = 16;

/// Phase-shaping applied before the table lookup. A small, honest set of the
/// modes a wavetable synth offers; each is a real remap, not a stub.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WarpMode {
    Off,
    /// Skew the phase forward/back — Serum-style "Bend".
    Bend,
    /// Hard-sync: run an inner phasor faster and reset it each cycle.
    Sync,
    /// Pulse-width-style mirror around a movable point.
    Pwm,
    /// Asymmetric "mirror" fold that adds even harmonics.
    Mirror,
}

impl Default for WarpMode {
    fn default() -> Self {
        WarpMode::Off
    }
}

impl WarpMode {
    pub const ALL: [WarpMode; 5] = [
        WarpMode::Off,
        WarpMode::Bend,
        WarpMode::Sync,
        WarpMode::Pwm,
        WarpMode::Mirror,
    ];

    /// The warps a *random* patch may draw — [`ALL`](Self::ALL) without `Mirror`.
    ///
    /// ⛔ **Mirror is removed from the DICE, not from the engine.** An authored
    /// patch may still ask for it: a rectifier fold is a real effect on the right
    /// source. What it may not be is one of twenty-four rolls applied to a wave
    /// nobody chose, which is how it reached twelve presets across two families
    /// with nothing to say it had.
    ///
    /// ⚠ **A const beside `ALL` rather than a filter at the draw site.** The
    /// exclusion is a library-wide rule, so it belongs where the next person
    /// drawing a warp will see it — and the caller ran `WarpMode::ALL.iter()
    /// .filter(...).collect::<Vec<_>>()` on every randomised preset, which is a
    /// heap allocation on the path `pack.rs`'s gate walks 410,688 times.
    pub const RANDOMIZABLE: [WarpMode; 4] =
        [WarpMode::Off, WarpMode::Bend, WarpMode::Sync, WarpMode::Pwm];

    pub fn name(&self) -> &'static str {
        match self {
            WarpMode::Off => "Off",
            WarpMode::Bend => "Bend",
            WarpMode::Sync => "Sync",
            WarpMode::Pwm => "PWM",
            WarpMode::Mirror => "Mirror",
        }
    }
}

/// Per-render settings for the oscillator (recomputed cheaply each sample from
/// the voice's modulated values).
#[derive(Copy, Clone)]
pub struct OscRender {
    pub freq: f32,
    pub sample_rate: f32,
    pub frame_pos: f32, // 0..num_frames-1
    pub unison: usize,
    pub detune_cents: f32,
    pub stereo_spread: f32, // 0..1
    pub warp: WarpMode,
    pub warp_amt: f32, // 0..1
    pub level: f32,
    pub pan: f32, // -1..1
}

pub struct WtOsc {
    phases: [f32; MAX_UNISON],
    detune_mults: [f32; MAX_UNISON],
    pan_l: [f32; MAX_UNISON],
    pan_r: [f32; MAX_UNISON],
    n_unison: usize,
    configured_detune: f32,
    configured_spread: f32,
    configured_pan: f32,
}

impl Default for WtOsc {
    fn default() -> Self {
        WtOsc {
            phases: [0.0; MAX_UNISON],
            detune_mults: [1.0; MAX_UNISON],
            pan_l: [1.0; MAX_UNISON],
            pan_r: [1.0; MAX_UNISON],
            n_unison: 1,
            configured_detune: -1.0,
            configured_spread: -1.0,
            configured_pan: -2.0,
        }
    }
}

impl WtOsc {
    /// Randomize the starting phases of each unison voice (called on note-on so
    /// stacked voices don't phase-cancel identically every time).
    pub fn reset_phases(&mut self, rng: &mut Rng, free_phase: bool) {
        for p in self.phases.iter_mut() {
            *p = if free_phase { rng.next_f32() } else { 0.0 };
        }
        self.configured_detune = -1.0;
        self.configured_spread = -1.0;
        self.configured_pan = -2.0;
    }

    fn configure(&mut self, r: &OscRender) {
        let n = r.unison.clamp(1, MAX_UNISON);
        // ⛔ **The count is part of the key** (found by the RC mark, 2026-11-12).
        // The tables are laid out across `n` voices, and a patch swapped under a
        // held note with a new unison but the same detune, spread and pan (the
        // defaults most patches keep) skipped the rebuild: the added voices played
        // undetuned, dead centre and ~3 dB hot until the next note.
        let same_count = n == self.n_unison;
        self.n_unison = n;
        if same_count
            && (self.configured_detune - r.detune_cents).abs() < 1e-4
            && (self.configured_spread - r.stereo_spread).abs() < 1e-4
            && (self.configured_pan - r.pan).abs() < 1e-4
        {
            return;
        }
        self.configured_detune = r.detune_cents;
        self.configured_spread = r.stereo_spread;
        self.configured_pan = r.pan;

        for i in 0..n {
            // Spread detune symmetrically across the stack in [-1, 1].
            let spread = if n == 1 {
                0.0
            } else {
                (i as f32 / (n - 1) as f32) * 2.0 - 1.0
            };
            let cents = spread * r.detune_cents;
            self.detune_mults[i] = (2.0f32).powf(cents / 1200.0);

            // Constant-power stereo placement, wider as unison grows.
            let stereo = spread * r.stereo_spread;
            let pan = (r.pan + stereo).clamp(-1.0, 1.0);
            let angle = (pan * 0.5 + 0.5) * (PI * 0.5);
            self.pan_l[i] = angle.cos();
            self.pan_r[i] = angle.sin();
        }
    }

    /// Render one stereo sample. Returns (left, right).
    #[inline]
    pub fn render(&mut self, wt: &Wavetable, r: &OscRender) -> (f32, f32) {
        self.configure(r);
        let n = self.n_unison;
        let base_inc = r.freq / r.sample_rate;

        let mut l = 0.0f32;
        let mut rr = 0.0f32;
        for i in 0..n {
            let inc = base_inc * self.detune_mults[i];
            let mut ph = self.phases[i];

            let shaped = apply_warp(ph, r.warp, r.warp_amt);
            let s = wt.sample(shaped, r.frame_pos, inc);
            l += s * self.pan_l[i];
            rr += s * self.pan_r[i];

            ph += inc;
            ph -= ph.floor();
            self.phases[i] = ph;
        }
        // Equal-power-ish normalization so unison count doesn't blow up level.
        let norm = r.level / (n as f32).sqrt();
        (l * norm, rr * norm)
    }
}

/// Remap phase in [0,1) according to the warp mode. Returns a new phase in [0,1).
#[inline]
fn apply_warp(phase: f32, mode: WarpMode, amt: f32) -> f32 {
    let a = amt.clamp(0.0, 1.0);
    match mode {
        WarpMode::Off => phase,
        WarpMode::Bend => {
            // Piecewise-linear skew of the read position around a pivot.
            let pivot = 0.5 + 0.49 * (a * 2.0 - 1.0);
            if phase < pivot {
                0.5 * phase / pivot
            } else {
                0.5 + 0.5 * (phase - pivot) / (1.0 - pivot)
            }
        }
        WarpMode::Sync => {
            // Inner phasor runs 1..~4x faster, wrapping each host cycle.
            let mult = 1.0 + a * 3.0;
            (phase * mult).fract()
        }
        WarpMode::Pwm => {
            // Fold the second half back for pulse-like content.
            let w = 0.5 + 0.48 * (a * 2.0 - 1.0);
            if phase < w {
                phase / w * 0.5
            } else {
                0.5 + (phase - w) / (1.0 - w) * 0.5
            }
        }
        WarpMode::Mirror => {
            // Fold: creates a symmetric shape, adds even harmonics.
            let f = phase * (1.0 + a);
            let f = f.fract();
            if f < 0.5 {
                f
            } else {
                1.0 - f
            }
        }
    }
}
