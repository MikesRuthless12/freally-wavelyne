//! ⛔⛔ **The comb and reverb shapers — Wavelyne's own devices, hosted** (TASK-649): never a second
//! flanger, phaser or reverb.
//!
//! - **Comb**: `Wavelyne Flanger` (its feedback either way) or `Wavelyne Phaser` (2, 4, 6 or 8
//!   notches), its sweep stopped and its centre (lane A) and feedback (lane B) drawn instead. With
//!   a **spread**, the left and the right centres are apart (±60 semitones): each side then runs
//!   through its own instance of the same engine.
//! - **Reverb**: `Wavelyne Reverb` at full wet, its send (lane A) and return (lane B) drawn; size,
//!   decay, pre-delay and width are its own, set from this device's controls. With **Clear** on,
//!   the tail is cleared where the return falls to silence (a gated, rhythmic space).
//!
//! ⚠ **A hosted device is driven at control rate**: its centre and feedback move every
//! [`STEP`] frames, on a grid of the device's own frames — so where they move does not depend on
//! how the host splits the stream. The send and the return are applied every frame.
//!
//! ⚠ Three bands send each band's share (its band mix) through the one hosted device; the curve is
//! band one's. ⛔ Built by `registry::build`, the one door to a stock device, when this device is
//! prepared — never on the audio thread.

use super::common::{Ctx, KindCommon};
use super::state::BANDS;
use crate::device::{Block, Context, StockDevice, CHANNELS};
use crate::registry;

/// ⛔ How often a hosted device's centre and feedback move, frames.
pub(crate) const STEP: u64 = 32;

/// ⛔ A hosted device and the indices of the controls it is driven by.
struct Hosted {
    /// The device.
    device: Box<dyn StockDevice>,
    /// Its controls, by the ids this shaper sets.
    indices: [Option<usize>; 6],
}

impl Hosted {
    /// `type_id`, built at `rate`, its controls `ids` found.
    fn build(type_id: &str, ids: [&str; 6], rate: f64, max_block: usize) -> Option<Self> {
        let device = registry::build(type_id, rate, max_block)?;
        let spec = device.spec();
        let indices = ids.map(|id| spec.index_of(id));
        Some(Self { device, indices })
    }

    /// Set the control in slot `slot` to `value` (a control it does not have is let be).
    fn set(&mut self, slot: usize, value: f64) {
        if let Some(Some(index)) = self.indices.get(slot) {
            self.device.set_param(*index, value);
        }
    }

    /// Run `frames` of the two lanes through it.
    fn run(&mut self, left: &mut [f64], right: &mut [f64], context: Context<'_>) {
        let mut block = Block {
            lanes: [left, right],
            notes: &[],
            context,
        };
        self.device.process(&mut block);
    }
}

/// The comb's modes, in the selector's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CombMode {
    /// A flanger, its feedback positive.
    #[default]
    Flanger,
    /// A flanger, its feedback negative.
    FlangerInverted,
    /// A phaser of 2, 4, 6 or 8 notches.
    Phaser(u8),
}

impl CombMode {
    /// The mode a selector's position names.
    pub(crate) const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::FlangerInverted,
            2 => Self::Phaser(2),
            3 => Self::Phaser(4),
            4 => Self::Phaser(6),
            5 => Self::Phaser(8),
            _ => Self::Flanger,
        }
    }
}

/// ⛔ The comb's settings for a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CombSettings {
    /// Which engine and how.
    pub(crate) mode: CombMode,
    /// How far the curve sweeps the centre, 0 → 1.
    pub(crate) range: f64,
    /// The feedback lane B's top reaches, 0 → 0.95.
    pub(crate) feedback: f64,
    /// The left and right centres apart, semitones (the right the higher).
    pub(crate) spread: f64,
}

/// ⛔ The reverb's settings for a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ReverbSettings {
    /// Its size.
    pub(crate) size: f64,
    /// Its decay, seconds.
    pub(crate) decay: f64,
    /// Its pre-delay, ms.
    pub(crate) pre_delay: f64,
    /// Its width, %.
    pub(crate) width: f64,
    /// The tail cleared where the return falls to silence.
    pub(crate) clear: bool,
    /// The dry's level, 0 → 1 — the return is added to it.
    pub(crate) dry: f64,
}

/// Slots in the flanger's indices.
mod flanger {
    pub(super) const DELAY: usize = 0;
    pub(super) const FEEDBACK: usize = 1;
    pub(super) const DEPTH: usize = 2;
    pub(super) const MANUAL: usize = 3;
    pub(super) const THROUGH_ZERO: usize = 4;
    pub(super) const ENVELOPE: usize = 5;
}
/// Slots in the phaser's indices.
mod phaser {
    pub(super) const CENTRE: usize = 0;
    pub(super) const FEEDBACK: usize = 1;
    pub(super) const DEPTH: usize = 2;
    pub(super) const STAGES: usize = 3;
    pub(super) const ENVELOPE: usize = 4;
}
/// Slots in the reverb's indices.
mod reverb {
    pub(super) const SIZE: usize = 0;
    pub(super) const DECAY: usize = 1;
    pub(super) const PRE_DELAY: usize = 2;
    pub(super) const WIDTH: usize = 3;
    pub(super) const MIX: usize = 4;
    pub(super) const FREEZE: usize = 5;
}

/// The flanger's shortest and longest delay the curve reaches, ms.
const FLANGE_MS: (f64, f64) = (0.2, 12.0);
/// The phaser's lowest and highest centre the curve reaches, Hz.
const PHASE_HZ: (f64, f64) = (120.0, 7_500.0);

/// ⛔ **The send and its scratch**, shared by the two hosted kinds' runs.
#[derive(Clone, Debug)]
struct Scratch {
    /// The send, per channel.
    send: [Vec<f64>; CHANNELS],
    /// What the hosted device makes of it, per channel.
    wet: [Vec<f64>; CHANNELS],
    /// Lane A per frame.
    a: Vec<f64>,
    /// Lane B per frame.
    b: Vec<f64>,
    /// The lane a spread side's instance runs beside its own and throws away.
    spare: Vec<f64>,
}

impl Scratch {
    /// Scratch for `frames` frames.
    fn new(frames: usize) -> Self {
        Self {
            send: [vec![0.0; frames], vec![0.0; frames]],
            wet: [vec![0.0; frames], vec![0.0; frames]],
            a: vec![0.0; frames],
            b: vec![0.0; frames],
            spare: vec![0.0; frames],
        }
    }
}

/// ⛔ **The send of a piece**: per frame, the input's bands each at their band mix (or the whole
/// input), and lanes A and B of band one with the follower — written into `scratch`; the caller
/// advances the mix as it puts the result back.
fn gather(
    common: &mut KindCommon,
    ctx: &Ctx<'_>,
    scratch: &mut Scratch,
    left: &[f64],
    right: &[f64],
    frames: usize,
) {
    for i in 0..frames {
        let x = common.step(ctx, i);
        let (l, r) = (left[i], right[i]);
        let env = common.follow(ctx, i, 0, l.abs().max(r.abs()));
        scratch.a[i] = common.value(ctx, 0, 0, x, env);
        scratch.b[i] = common.value(ctx, 1, 0, x, env);
        if common.settings.split {
            let split_l = common.splitters[0].split(l);
            let split_r = common.splitters[1].split(r);
            let (mut send_l, mut send_r) = (0.0, 0.0);
            for band in 0..BANDS {
                let share = common.band_mix[band].advance();
                if common.settings.solo.is_some_and(|solo| solo != band) {
                    continue;
                }
                send_l += share * split_l[band];
                send_r += share * split_r[band];
            }
            scratch.send[0][i] = send_l;
            scratch.send[1][i] = send_r;
        } else {
            scratch.send[0][i] = l;
            scratch.send[1][i] = r;
        }
    }
}

/// ⛔ **The comb and reverb shapers' hosted devices.**
pub(crate) struct HostedKinds {
    /// The flanger: the one both sides run through, and the right side's own when spread.
    flanger: [Option<Hosted>; CHANNELS],
    /// The phaser, the same.
    phaser: [Option<Hosted>; CHANNELS],
    /// The reverb.
    reverb: Option<Hosted>,
    /// The scratch.
    scratch: Scratch,
    /// The reverb's settings last pushed.
    pushed: Option<ReverbSettings>,
    /// The return was open at the last step (Clear).
    returning: bool,
    /// Whether a hosted device has run since they were last emptied.
    ran: bool,
}

impl HostedKinds {
    /// Nothing hosted yet — what a device holds until it is prepared.
    pub(crate) fn empty() -> Self {
        Self {
            flanger: [None, None],
            phaser: [None, None],
            reverb: None,
            scratch: Scratch::new(0),
            pushed: None,
            returning: false,
            ran: false,
        }
    }

    /// ⛔ The three devices, built at `rate` for pieces of `piece` frames. Allocates.
    pub(crate) fn new(rate: f64, piece: usize) -> Self {
        let flanger = || {
            Hosted::build(
                "flanger",
                [
                    "delay",
                    "feedback",
                    "depth",
                    "manual",
                    "through_zero",
                    "envelope",
                ],
                rate,
                piece,
            )
        };
        let phaser = || {
            Hosted::build(
                "phaser",
                [
                    "centre", "feedback", "depth", "stages", "envelope", "envelope",
                ],
                rate,
                piece,
            )
        };
        let mut kinds = Self {
            flanger: [flanger(), flanger()],
            phaser: [phaser(), phaser()],
            reverb: Hosted::build(
                "reverb",
                ["size", "decay", "predelay", "width", "mix", "freeze"],
                rate,
                piece,
            ),
            scratch: Scratch::new(piece),
            pushed: None,
            returning: false,
            ran: false,
        };
        kinds.fix();
        kinds
    }

    /// ⛔ The controls this shaper holds still: no sweep of their own, no envelope, the reverb
    /// fully wet and never frozen.
    fn fix(&mut self) {
        for flanger in self.flanger.iter_mut().flatten() {
            flanger.set(flanger::DEPTH, 0.0);
            flanger.set(flanger::MANUAL, 1.0);
            flanger.set(flanger::THROUGH_ZERO, 0.0);
            flanger.set(flanger::ENVELOPE, 0.0);
        }
        for phaser in self.phaser.iter_mut().flatten() {
            phaser.set(phaser::DEPTH, 0.0);
            phaser.set(phaser::ENVELOPE, 0.0);
        }
        if let Some(reverb) = &mut self.reverb {
            reverb.set(reverb::MIX, 100.0);
            reverb.set(reverb::FREEZE, 0.0);
        }
    }

    /// ⛔ Every hosted device emptied, held where this shaper holds it, and settled. ⚠ A device
    /// that has not run since it was last emptied is already empty, and is let be: a reverb's lines
    /// are megabytes, and a shaper is reset far more often than its reverb is on.
    pub(crate) fn reset(&mut self, comb: &CombSettings, reverb: &ReverbSettings) {
        if self.ran {
            for hosted in self.all_mut() {
                hosted.device.reset();
            }
            self.ran = false;
        }
        self.pushed = None;
        self.returning = false;
        self.settle(comb, reverb);
    }

    /// ⛔ Their controls where this shaper's are, settled — at the curves' resting values.
    pub(crate) fn settle(&mut self, comb: &CombSettings, reverb: &ReverbSettings) {
        self.fix();
        self.push_comb(comb, 1.0, 1.0);
        self.push_reverb(reverb);
        for hosted in self.all_mut() {
            hosted.device.settle();
        }
    }

    /// Every hosted device.
    fn all_mut(&mut self) -> impl Iterator<Item = &mut Hosted> {
        self.flanger
            .iter_mut()
            .chain(&mut self.phaser)
            .chain(core::iter::once(&mut self.reverb))
            .flatten()
    }

    /// The reverb's own controls, when they have moved.
    pub(crate) fn push_reverb(&mut self, settings: &ReverbSettings) {
        if self.pushed == Some(*settings) {
            return;
        }
        self.pushed = Some(*settings);
        if let Some(reverb) = &mut self.reverb {
            reverb.set(reverb::SIZE, settings.size);
            reverb.set(reverb::DECAY, settings.decay);
            reverb.set(reverb::PRE_DELAY, settings.pre_delay);
            reverb.set(reverb::WIDTH, settings.width);
        }
    }

    /// ⛔ The comb's centre (`a`) and feedback (`b`) pushed to its engine — with a spread, the
    /// left side's instance half the spread down and the right's half up.
    fn push_comb(&mut self, settings: &CombSettings, a: f64, b: f64) {
        let centre = (1.0 - settings.range * (1.0 - a)).clamp(0.0, 1.0);
        let feedback = settings.feedback * b.clamp(0.0, 1.0) * 100.0;
        let half = settings.spread * 0.5;
        for (side, shift) in [-half, half].into_iter().enumerate() {
            // ⛔ A shift of so many semitones moves every notch by that ratio.
            let ratio = (shift / 12.0).exp2();
            match settings.mode {
                CombMode::Flanger | CombMode::FlangerInverted => {
                    if let Some(flanger) = &mut self.flanger[side] {
                        // ⚠ The curve's top is the shortest delay — the highest comb.
                        let ms = FLANGE_MS.1 * (FLANGE_MS.0 / FLANGE_MS.1).powf(centre) / ratio;
                        flanger.set(flanger::DELAY, ms);
                        let sign = if settings.mode == CombMode::FlangerInverted {
                            -1.0
                        } else {
                            1.0
                        };
                        flanger.set(flanger::FEEDBACK, sign * feedback);
                    }
                }
                CombMode::Phaser(notches) => {
                    if let Some(phaser) = &mut self.phaser[side] {
                        let hz = PHASE_HZ.0 * (PHASE_HZ.1 / PHASE_HZ.0).powf(centre) * ratio;
                        phaser.set(phaser::CENTRE, hz);
                        phaser.set(phaser::FEEDBACK, feedback);
                        phaser.set(phaser::STAGES, f64::from(notches) * 2.0);
                    }
                }
            }
        }
    }

    /// ⛔⛔ **The comb over a piece**: the send gathered, the engine run a step at a time with its
    /// centre and feedback moved at each, and what it made of the send put in the send's place.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run_comb(
        &mut self,
        common: &mut KindCommon,
        ctx: &Ctx<'_>,
        settings: &CombSettings,
        context: Context<'_>,
        base: u64,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let frames = left
            .len()
            .min(right.len())
            .min(ctx.beats.len())
            .min(self.scratch.a.len());
        gather(common, ctx, &mut self.scratch, left, right, frames);
        self.ran |= frames > 0;
        for channel in 0..CHANNELS {
            let (send, wet) = (&self.scratch.send[channel], &mut self.scratch.wet[channel]);
            wet[..frames].copy_from_slice(&send[..frames]);
        }
        let mut start = 0;
        while start < frames {
            let (end, on_step) = step_span(base, start, frames);
            if on_step {
                let (a, b) = (self.scratch.a[start], self.scratch.b[start]);
                self.push_comb(settings, a, b);
            }
            let [left_side, right_side] = match settings.mode {
                CombMode::Phaser(_) => &mut self.phaser,
                _ => &mut self.flanger,
            };
            let [wet_l, wet_r] = &mut self.scratch.wet;
            let spare = &mut self.scratch.spare[start..end];
            if settings.spread == 0.0 {
                if let Some(hosted) = left_side {
                    hosted.run(&mut wet_l[start..end], &mut wet_r[start..end], context);
                }
            } else {
                // ⛔ Each side through its own instance, the lane beside it a copy thrown away.
                if let Some(hosted) = left_side {
                    spare.copy_from_slice(&wet_l[start..end]);
                    hosted.run(&mut wet_l[start..end], spare, context);
                }
                if let Some(hosted) = right_side {
                    spare.copy_from_slice(&wet_r[start..end]);
                    hosted.run(spare, &mut wet_r[start..end], context);
                }
            }
            start = end;
        }
        for i in 0..frames {
            let mix = common.mix.advance();
            left[i] = mix.mul_add(self.scratch.wet[0][i] - self.scratch.send[0][i], left[i]);
            right[i] = mix.mul_add(self.scratch.wet[1][i] - self.scratch.send[1][i], right[i]);
        }
    }

    /// ⛔⛔ **The reverb over a piece**: the send gathered and drawn (lane A), the reverb run fully
    /// wet, its return drawn (lane B) and added — the dry kept whole, the mix the return's level.
    /// With Clear, the tail is emptied at the step where the return has fallen to silence.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run_reverb(
        &mut self,
        common: &mut KindCommon,
        ctx: &Ctx<'_>,
        settings: &ReverbSettings,
        context: Context<'_>,
        base: u64,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        self.push_reverb(settings);
        let frames = left
            .len()
            .min(right.len())
            .min(ctx.beats.len())
            .min(self.scratch.a.len());
        gather(common, ctx, &mut self.scratch, left, right, frames);
        self.ran |= frames > 0;
        let depth = common.settings.depth;
        for channel in 0..CHANNELS {
            for i in 0..frames {
                let send = depth.mul_add(self.scratch.a[i] - 1.0, 1.0);
                self.scratch.wet[channel][i] = self.scratch.send[channel][i] * send;
            }
        }
        let mut start = 0;
        while start < frames {
            let (end, on_step) = step_span(base, start, frames);
            if on_step && settings.clear {
                let open = self.scratch.b[start] > 0.0;
                if self.returning && !open {
                    if let Some(reverb) = &mut self.reverb {
                        reverb.device.reset();
                    }
                }
                self.returning = open;
            }
            if let Some(reverb) = &mut self.reverb {
                let [wet_l, wet_r] = &mut self.scratch.wet;
                reverb.run(&mut wet_l[start..end], &mut wet_r[start..end], context);
            }
            start = end;
        }
        // ⛔ The shaper's own output is the dry at its level and the return added; its mix blends
        // that with the input — so at no mix the input passes whole, whatever the dry's level.
        let dry = settings.dry - 1.0;
        for i in 0..frames {
            let mix = common.mix.advance();
            let back = self.scratch.b[i];
            let (l, r) = (left[i], right[i]);
            left[i] = mix.mul_add(back.mul_add(self.scratch.wet[0][i], dry * l), l);
            right[i] = mix.mul_add(back.mul_add(self.scratch.wet[1][i], dry * r), r);
        }
    }
}

/// ⛔ **The run of frames from `start` to the next step of the device's own frame grid** (or the
/// piece's end), and whether `start` is on a step — so a hosted device's controls move at the
/// same frames however the host splits the stream.
fn step_span(base: u64, start: usize, frames: usize) -> (usize, bool) {
    #[allow(clippy::cast_possible_truncation)]
    let into = ((base + start as u64) % STEP) as usize;
    #[allow(clippy::cast_possible_truncation)]
    let end = (start + STEP as usize - into).min(frames);
    (end, into == 0)
}
