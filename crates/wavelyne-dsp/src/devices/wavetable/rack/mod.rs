//! ⛔⛔ **Wavelyne Wavetable's effects racks** (TASK-671): the engine's three
//! [`EffectChain`]s — the master, bus 1 and bus 2 — filled with Wavelyne's own devices.
//!
//! ▶ **Never a second set.** A module that is a device on the roster is built through
//! [`crate::registry::build_with`], given its controls and its own data exactly as a track's
//! rack gives them (`wavelyne_audio::graph`'s order: built, controls, data, settled), and handed
//! each block the same [`Context`] the synth itself was handed — the track's. So a hosted device
//! is **bit-identical to the same device on a track** fed the same signal
//! (`a_hosted_device_is_bit_identical_to_the_same_device_on_a_track`, generic over every device
//! the rack can host). The rack's own units ([`units`]) are only what the roster has no device
//! for: the splitters, the convolver, the frequency shifter and the synth's filter as an effect.
//!
//! ## Off the audio thread, all of it
//!
//! A rack is data (`wavelyne_wavetable::state::rack`, the patch's `FXRK` section). The device
//! builds the three [`RackChain`]s from it in `load_state` (and again when a file a convolver
//! plays arrives, or the rate changes), and installs each with `Engine::set_chain`; the chain it
//! replaces is dropped there. `process` allocates nothing: [`Moment`] is copied into
//! buffers reserved at build, and every unit's buffers are sized then.
//!
//! ## Modulation
//!
//! Any continuous control of any module may be moved by a macro, the mod wheel or channel
//! pressure (`Route`), by a fraction of its own travel, once a block — the same `set_param` an
//! automation lane would call. ⛔ A route whose control would change the module's latency (a
//! look-ahead, an oversampling factor) is dropped when the rack is built: a latency that moved
//! while the synth plays would be a delay compensation that is wrong.
//!
//! ## Latency
//!
//! A rack's is the sum of its modules' (a splitter's is its slowest band's, every band lined up
//! to it, and its linear-phase crossover's); the engine lines the buses up against the dry path
//! (`wavelyne_wavetable::mixer::Alignment`) and declares the master's plus the buses'.

pub(crate) mod convolver;
pub(crate) mod filter;
pub(crate) mod shifter;
pub(crate) mod split;
pub mod units;

use std::sync::Arc;

use wavelyne_wavetable::event::Transport;
use wavelyne_wavetable::mixer::EffectChain;
use wavelyne_wavetable::state::rack::{Chain, Module, SOURCES};

use crate::device::{
    Block, Context, Lookahead, ParamSpec, PitchSet, StockDevice, Taper, TrackPulse,
};
use crate::registry;
use crate::sample::SampleData;

pub use units::IMPULSE_SLOTS;

/// The most tracks whose sounding notes a hosted device is shown.
pub const MAX_TRACKS: usize = 512;

/// The most note-ons a block hands the rack (a shifter's retrigger).
pub const MAX_NOTE_ONS: usize = 64;

/// ⛔ **The producer's own impulse files**, by slot — shared by `Arc`, never copied.
#[derive(Clone, Debug, Default)]
pub struct Files {
    /// Each `fx_impulse` slot's file.
    pub impulses: [Option<Arc<SampleData>>; IMPULSE_SLOTS],
}

/// ⛔⛔ **What the rack's modules see of the host this block** — a copy of the synth's own
/// [`Context`], so a hosted device is told what it would be told on the synth's track.
///
/// ⚠ The slices a context borrows (what every track sounds, how busy it is) are copied into
/// buffers reserved at build, up to [`MAX_TRACKS`]: the context cannot outlive the block it came
/// in, and the chains run inside the engine's render, a call away.
#[derive(Clone, Debug)]
pub struct Moment {
    /// The context's numbers.
    sample_rate: f64,
    /// The tempo.
    tempo_bpm: f64,
    /// Where the block starts, in ticks.
    playhead_ticks: u64,
    /// Ticks per quarter note.
    ppq: u32,
    /// Whether it rolls.
    rolling: bool,
    /// The project's seed.
    seed: u64,
    /// What is coming.
    lookahead: Lookahead,
    /// The loop, in ticks.
    loop_span: Option<(u64, u64)>,
    /// The meter.
    time_sig: (u16, u16),
    /// Whether it records.
    recording: bool,
    /// Where the block starts, in seconds.
    position_seconds: f64,
    /// The loop, in seconds.
    loop_seconds: Option<(f64, f64)>,
    /// The block's start, in beats, as the engine counts it.
    beat: f64,
    /// What each track sounds now.
    sounding: Vec<PitchSet>,
    /// Within the next beat.
    soon: Vec<PitchSet>,
    /// Within the next two.
    ahead: Vec<PitchSet>,
    /// How busy each track is.
    pulse: Vec<TrackPulse>,
    /// ⛔ The modulation sources' values, `0 ..= 1`, in `SOURCES`' order.
    pub(crate) sources: [f64; SOURCES.len()],
    /// The frames notes started at this block.
    note_ons: [u32; MAX_NOTE_ONS],
    /// How many.
    note_count: usize,
}

impl Default for Moment {
    fn default() -> Self {
        Self::new()
    }
}

impl Moment {
    /// ⛔ A moment with its buffers reserved. Off the audio thread.
    #[must_use]
    pub fn new() -> Self {
        let context = Context::default();
        Self {
            sample_rate: context.sample_rate,
            tempo_bpm: context.tempo_bpm,
            playhead_ticks: 0,
            ppq: context.ppq,
            rolling: false,
            seed: 0,
            lookahead: Lookahead::default(),
            loop_span: None,
            time_sig: context.time_sig,
            recording: false,
            position_seconds: 0.0,
            loop_seconds: None,
            beat: 0.0,
            sounding: Vec::with_capacity(MAX_TRACKS),
            soon: Vec::with_capacity(MAX_TRACKS),
            ahead: Vec::with_capacity(MAX_TRACKS),
            pulse: Vec::with_capacity(MAX_TRACKS),
            sources: [0.0; SOURCES.len()],
            note_ons: [0; MAX_NOTE_ONS],
            note_count: 0,
        }
    }

    /// ⛔ **This block's context, sources and note-ons, copied in.** The audio thread: every
    /// buffer was reserved, and a slice longer than it is cut.
    pub fn take(
        &mut self,
        context: &Context<'_>,
        sources: &[f64; SOURCES.len()],
        note_ons: &[u32],
    ) {
        self.sample_rate = context.sample_rate;
        self.tempo_bpm = context.tempo_bpm;
        self.playhead_ticks = context.playhead_ticks;
        self.ppq = context.ppq;
        self.rolling = context.rolling;
        self.seed = context.seed;
        self.lookahead = context.lookahead;
        self.loop_span = context.loop_span;
        self.time_sig = context.time_sig;
        self.recording = context.recording;
        self.position_seconds = context.position_seconds;
        self.loop_seconds = context.loop_seconds;
        #[allow(clippy::cast_precision_loss)]
        let beat = context.playhead_ticks as f64 / f64::from(context.ppq.max(1));
        self.beat = beat;
        for (into, from) in [
            (&mut self.sounding, context.sounding),
            (&mut self.soon, context.sounding_soon),
            (&mut self.ahead, context.sounding_ahead),
        ] {
            into.clear();
            into.extend_from_slice(&from[..from.len().min(MAX_TRACKS)]);
        }
        self.pulse.clear();
        self.pulse
            .extend_from_slice(&context.pulse[..context.pulse.len().min(MAX_TRACKS)]);
        self.sources = *sources;
        self.note_count = note_ons.len().min(MAX_NOTE_ONS);
        self.note_ons[..self.note_count].copy_from_slice(&note_ons[..self.note_count]);
    }

    /// ⛔ **The context a hosted device is handed**, for the piece the engine is rendering.
    /// ⚠ The engine renders a host block in one piece unless it is longer than the synth's
    /// `max_block`; a later piece's playhead is moved on by the beats between.
    #[must_use]
    pub fn context(&self, transport: &Transport) -> Context<'_> {
        let moved = transport.beat - self.beat;
        let (playhead_ticks, position_seconds) = if moved.abs() < 1e-12 {
            (self.playhead_ticks, self.position_seconds)
        } else {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let ticks = (transport.beat * f64::from(self.ppq.max(1)))
                .round()
                .max(0.0) as u64;
            (
                ticks,
                self.position_seconds + moved * 60.0 / self.tempo_bpm.max(1.0),
            )
        };
        Context {
            sample_rate: self.sample_rate,
            tempo_bpm: self.tempo_bpm,
            playhead_ticks,
            ppq: self.ppq,
            rolling: self.rolling,
            seed: self.seed,
            lookahead: self.lookahead,
            sounding: &self.sounding,
            sounding_soon: &self.soon,
            sounding_ahead: &self.ahead,
            pulse: &self.pulse,
            loop_span: self.loop_span,
            time_sig: self.time_sig,
            recording: self.recording,
            position_seconds,
            loop_seconds: self.loop_seconds,
        }
    }

    /// The frames notes started at this block.
    #[must_use]
    pub fn note_ons(&self) -> &[u32] {
        &self.note_ons[..self.note_count]
    }
}

/// ⛔ **One of the rack's own units** — what no device on the roster is.
pub(crate) trait RackUnit: Send {
    /// How late it makes the sound, in samples.
    fn latency(&self) -> u32;
    /// Empty every buffer.
    fn reset(&mut self);
    /// ⛔ Whether control `index` may move while it plays (a modulation route's target).
    fn is_live(&self, index: usize) -> bool;
    /// Move a live control. The audio thread: nothing allocated.
    fn set_control(&mut self, index: usize, value: f64);
    /// ⛔ One block, in place. The audio thread: nothing allocated.
    fn process(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        moment: &Moment,
        context: &Context<'_>,
    );
}

/// What one slot runs.
enum Unit {
    /// One of Wavelyne's own devices.
    Device(Box<dyn StockDevice>),
    /// One of the rack's own.
    Own(Box<dyn RackUnit>),
    /// A kind this build does not have: kept, and the sound passes.
    Placeholder,
}

/// ⛔ One control a route moves, resolved at build.
#[derive(Clone, Debug)]
struct Target {
    /// The control's position.
    control: usize,
    /// Its description, for its travel.
    spec: ParamSpec,
    /// Where the producer left it, as travel.
    base: f64,
    /// Where the producer left it — set back exactly when every source is at rest.
    value: f64,
    /// Every route to it: source and amount.
    terms: Vec<(usize, f64)>,
    /// The value last set.
    last: f64,
}

/// ⛔ **One module, built**.
pub(crate) struct Slot {
    /// What it runs.
    unit: Unit,
    /// Its controls moved by routes.
    targets: Vec<Target>,
}

impl Slot {
    /// Its latency.
    fn latency(&self) -> u32 {
        match &self.unit {
            Unit::Device(device) => device.latency_samples(),
            Unit::Own(unit) => unit.latency(),
            Unit::Placeholder => 0,
        }
    }

    /// Empty it.
    fn reset(&mut self) {
        match &mut self.unit {
            Unit::Device(device) => device.reset(),
            Unit::Own(unit) => unit.reset(),
            Unit::Placeholder => {}
        }
    }

    /// ⛔ The routes applied: each target set where its sources put it, only when it moved.
    fn modulate(&mut self, sources: &[f64; SOURCES.len()]) {
        for target in &mut self.targets {
            let mut travel = target.base;
            for (source, amount) in &target.terms {
                travel += amount * sources[*source];
            }
            // ⚠ At rest the control is where the producer left it, to the bit: a travel round
            // trip through a logarithmic taper is not.
            #[allow(clippy::float_cmp)]
            let value = if travel == target.base {
                target.value
            } else {
                target.spec.from_travel(travel)
            };
            if value.to_bits() != target.last.to_bits() {
                target.last = value;
                match &mut self.unit {
                    Unit::Device(device) => device.set_param(target.control, value),
                    Unit::Own(unit) => unit.set_control(target.control, value),
                    Unit::Placeholder => {}
                }
            }
        }
    }
}

/// ⛔ **Every slot of a rack, in order, over one block.** The audio thread.
pub(crate) fn run(
    slots: &mut [Slot],
    left: &mut [f64],
    right: &mut [f64],
    moment: &Moment,
    context: &Context<'_>,
) {
    for slot in slots {
        slot.modulate(&moment.sources);
        match &mut slot.unit {
            Unit::Device(device) => {
                let mut block = Block {
                    lanes: [&mut *left, &mut *right],
                    notes: &[],
                    context: *context,
                };
                device.process(&mut block);
            }
            Unit::Own(unit) => unit.process(left, right, moment, context),
            Unit::Placeholder => {}
        }
    }
}

/// The latency of a run of slots.
pub(crate) fn latency_of(slots: &[Slot]) -> u32 {
    slots
        .iter()
        .fold(0_u32, |sum, slot| sum.saturating_add(slot.latency()))
}

/// Empty a run of slots.
pub(crate) fn reset_all(slots: &mut [Slot]) {
    for slot in slots {
        slot.reset();
    }
}

/// What a build needs besides the data.
#[derive(Clone, Debug)]
pub(crate) struct Build<'a> {
    /// The rate.
    pub(crate) rate: f64,
    /// The longest block.
    pub(crate) max_block: usize,
    /// The producer's own impulses.
    pub(crate) files: &'a Files,
}

/// ⛔ **A run of modules built.** Off the audio thread. A module switched off is not built.
pub(crate) fn build_slots(modules: &[Module], build: &Build<'_>) -> Vec<Slot> {
    modules
        .iter()
        .filter(|module| module.on)
        .map(|module| build_slot(module, build))
        .collect()
}

/// ⛔ One module built: a unit, a hosted device, or a placeholder.
fn build_slot(module: &Module, build: &Build<'_>) -> Slot {
    let kind = registry::canonical_type_id(&module.kind);
    let own: Option<Box<dyn RackUnit>> = match kind {
        units::SPLIT => Some(Box::new(split::Splitter::new(module, build))),
        units::CONVOLVER => Some(Box::new(convolver::ConvolverUnit::new(module, build))),
        units::SHIFTER => Some(Box::new(shifter::ShifterUnit::new(module, build))),
        units::FILTER => Some(Box::new(filter::FilterUnit::new(module, build))),
        _ => None,
    };
    if let Some(unit) = own {
        let params = units::controls_of(kind).unwrap_or(&[]);
        let targets = resolve_routes(module, params, |index| unit.is_live(index));
        return Slot {
            unit: Unit::Own(unit),
            targets,
        };
    }
    let Some(spec) = registry::find(kind).filter(|spec| units::hostable(spec)) else {
        return Slot {
            unit: Unit::Placeholder,
            targets: Vec::new(),
        };
    };
    let values = spec.completed(&module.controls);
    let pairs: Vec<(usize, f64)> = values.iter().copied().enumerate().collect();
    let Some(mut device) = registry::build_with(spec.type_id, &pairs, build.rate, build.max_block)
    else {
        return Slot {
            unit: Unit::Placeholder,
            targets: Vec::new(),
        };
    };
    // ⛔ The graph's order: controls, then the device's own data, then settled.
    if !module.data.is_empty() {
        let _ = device.load_state(&module.data);
        device.settle();
    }
    // ⛔ A route to a control that moves the latency is dropped (see the module's notes).
    let latency = device.latency_samples();
    let mut steady = |index: usize| -> bool {
        let Some(param) = spec.params.get(index) else {
            return false;
        };
        // ⚠ A selector is never a target (`resolve_routes`), so it is never moved here either.
        if matches!(param.taper, Taper::Stepped) {
            return false;
        }
        let mut holds = true;
        for value in [param.min, param.max] {
            device.set_param(index, value);
            holds &= device.latency_samples() == latency;
        }
        device.set_param(index, values[index]);
        holds
    };
    let mut live = vec![false; spec.params.len()];
    for route in &module.routes {
        let index = usize::from(route.control);
        if index < live.len() && !live[index] {
            live[index] = steady(index);
        }
    }
    device.settle();
    let targets = resolve_routes(module, spec.params, |index| {
        live.get(index).copied().unwrap_or(false)
    });
    Slot {
        unit: Unit::Device(device),
        targets,
    }
}

/// ⛔ A module's routes, resolved: each to a continuous control `live` allows, grouped by control.
fn resolve_routes(
    module: &Module,
    params: &[ParamSpec],
    live: impl Fn(usize) -> bool,
) -> Vec<Target> {
    let mut targets: Vec<Target> = Vec::new();
    for route in &module.routes {
        let index = usize::from(route.control);
        let Some(spec) = params.get(index) else {
            continue;
        };
        if matches!(spec.taper, Taper::Stepped) || !live(index) {
            continue;
        }
        let source = usize::from(route.source);
        if source >= SOURCES.len() || !route.amount.is_finite() {
            continue;
        }
        if let Some(target) = targets.iter_mut().find(|target| target.control == index) {
            target.terms.push((source, route.amount));
            continue;
        }
        let value = spec.clamp(module.controls.get(index).copied().unwrap_or(spec.default));
        targets.push(Target {
            control: index,
            spec: *spec,
            base: spec.to_travel(value),
            value,
            terms: vec![(source, route.amount)],
            last: value,
        });
    }
    targets
}

/// ⛔ A module's control, clamped by its spec, or its default.
pub(crate) fn control(module: &Module, params: &[ParamSpec], index: usize) -> f64 {
    params.get(index).map_or(0.0, |spec| {
        spec.clamp(module.controls.get(index).copied().unwrap_or(spec.default))
    })
}

/// ⛔⛔ **One rack, built** — an [`EffectChain`] the engine runs on its bus.
pub struct RackChain {
    /// What it was built from, to build again at another rate.
    chain: Chain,
    /// The files its convolvers play.
    files: Files,
    /// Its modules, built.
    slots: Vec<Slot>,
    /// What the modules see of the host.
    moment: Moment,
    /// The rate and block it was built for.
    built_for: (f64, usize),
    /// Its latency.
    latency: u32,
}

impl RackChain {
    /// ⛔ **A rack built from `chain`.** Off the audio thread.
    #[must_use]
    pub fn new(chain: &Chain, files: &Files, rate: f64, max_block: usize) -> Self {
        let mut rack = Self {
            chain: chain.clone(),
            files: files.clone(),
            slots: Vec::new(),
            moment: Moment::new(),
            built_for: (0.0, 0),
            latency: 0,
        };
        rack.rebuild(rate, max_block);
        rack
    }

    /// Every slot built again for `rate` and `max_block`.
    fn rebuild(&mut self, rate: f64, max_block: usize) {
        let rate = crate::devices::usable_rate(rate);
        let max_block = max_block.max(1);
        let build = Build {
            rate,
            max_block,
            files: &self.files,
        };
        self.slots = build_slots(&self.chain.modules, &build);
        self.latency = latency_of(&self.slots);
        self.built_for = (rate, max_block);
    }

    /// ⛔ **This block's context, sources and note-ons**, from the device, before the engine
    /// renders. The audio thread.
    pub fn take(
        &mut self,
        context: &Context<'_>,
        sources: &[f64; SOURCES.len()],
        note_ons: &[u32],
    ) {
        if !self.slots.is_empty() {
            self.moment.take(context, sources, note_ons);
        }
    }

    /// The data it was built from.
    #[must_use]
    pub const fn chain(&self) -> &Chain {
        &self.chain
    }
}

impl EffectChain for RackChain {
    fn prepare(&mut self, rate: f64, max_block: usize) {
        let rate = crate::devices::usable_rate(rate);
        #[allow(clippy::float_cmp)]
        if self.built_for != (rate, max_block.max(1)) {
            self.rebuild(rate, max_block);
        }
    }

    fn reset(&mut self) {
        reset_all(&mut self.slots);
    }

    fn process(&mut self, left: &mut [f64], right: &mut [f64], transport: &Transport) {
        let context = self.moment.context(transport);
        run(&mut self.slots, left, right, &self.moment, &context);
    }

    fn latency(&self) -> u32 {
        self.latency
    }

    fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests;
