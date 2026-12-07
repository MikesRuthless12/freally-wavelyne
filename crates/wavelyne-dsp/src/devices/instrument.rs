//! `Wavelyne Modelled Synth` — the front panel for the modelled synthesis engines.
//!
//! ⛔ **A THIN HOST OVER AN IMPORTED CRATE, AND IT AUTHORS NO DSP.**
//! `docs/product-roadmap.md` TASK-077: *"Wavelyne lifts this crate ONCE and gets
//! every factory instrument in it … there is no Wavelyne instrument-DSP work and
//! there must never be."* Every sound this device makes is `synth`'s (Freally MIDI
//! Master's own, pinned at the workspace's shared tag since TASK-312), so
//! that a preset made in Freally MIDI Master sounds the same here.
//!
//! ## ⚠ Two honest limits, both forced by something outside this file
//!
//! 1. **Thirteen engines, not thirty-seven.** The build spec describes
//!    `Wavelyne Modelled Synth` as the panel for 37 engines over 975 instruments — that is
//!    Freally MIDI Master's Phase 4.8, which has not landed. TASK-077 says what
//!    to do: *"import what exists and do not wait … what must never happen is
//!    Wavelyne authoring the missing ones itself to get ahead."* The panel binds
//!    what the crate has, so re-importing widens it with no change here.
//! 2. ▶ **It renders in STEREO, and it did not until the graph could.** The
//!    engine has always produced a proper stereo pair — its own delay and
//!    reverb are stereo — and the first version of this device summed the two
//!    at half because every node in the render graph had one buffer. That is
//!    fixed: the pair now reaches the mix as a pair, which is most of what
//!    makes these instruments sound like instruments rather than like a mono
//!    recording of one.

use std::sync::Arc;

use crate::contour::{decode_drawn, Drawn, Envelope, Starting, Trigger};
use crate::device::{Block, Context, DeviceSpec, NoteMessage, Place, StockDevice};
use crate::devices::{sampler, Params, Smoothed, Wheels};
use crate::envelope::AdsrSettings;
use crate::filter::Band;
use crate::filter::Svf;
use crate::level;
use crate::oversample::Oversampler;
use crate::rng;
use crate::sample::{read_scaled_pair_wrapped, SampleData, SampleRack, Wrap};
use crate::shaper::{Curve, Shaper};

use synth::engine::SynthEngine;
use synth::engine_kind::EngineKind;
use synth::modulation::{ModDest, ModRoute, ModSource};
use synth::patch::Patch;

use crate::voicelayer::{VoiceLayer, ENVELOPES};

/// ⛔ **How many synthesis engines the imported crate has.**
///
/// ⚠ **Read from the crate rather than written down**, so it widens by itself
/// when the upstream does — and so nothing in this product can claim a number
/// the import does not have. `registry`'s own test asserts `Wavelyne Modelled Synth`'s
/// selector reaches exactly this many.
#[must_use]
pub fn engine_count() -> usize {
    EngineKind::ALL.len()
}

/// ⛔⛔ **ONE OF THE SHARED SYNTH'S ENGINES, NEW — AND, WITH
/// [`fresh_engines`], THE ONLY PLACE A DEVICE HERE BUILDS ONE** (TASK-384B).
///
/// ▶ **Half a second each, and a section of four paid for sixteen.**
/// `SynthEngine::new` measured 0.49 s on a quiet core and 1.1 s on a busy one
/// (test profile, opt-level 3, a shared i9-13900HX), and all but a few
/// milliseconds of it is the shared synth's `WavetableSet::factory()`: ten
/// wavetables summed from ~1,024 harmonics over 2,048 samples for 62 frames
/// (~115 million `sin()` calls) and ~740 FFTs for their mips — the same tables
/// in every engine, built again by each, 5.76 MB apiece. `SectionPlayer::new` built
/// twelve that its `prepare` threw away, `InstrumentRack::new` eight and
/// `ModelledSynth::new` one, so eight sections took 153 s to build and a new section
/// track played nothing for nineteen seconds.
///
/// ⚠ **So a device builds an engine only where one will sound** — in `prepare`
/// and in the `set_param` that makes it audible, never in `new` — and counts
/// it here (`a_device_builds_only_the_engines_that_sound`). ⛔ What ONE engine
/// costs is the shared synth's: its table could be built once and shared, and
/// that is MIDI Master's change to make (TASK-384B's ask), never this file's.
fn fresh_engine(rate: f32) -> SynthEngine {
    #[cfg(test)]
    tally::add(1);
    SynthEngine::new(rate)
}

/// ⛔⛔ **A SECTION'S PLAYERS, BUILT SIDE BY SIDE** — TASK-384B.
///
/// `count` engines at `rate`, each on `kind` with its voices primed
/// (`SynthEngine::prime`). ▶ One after another a section of four waited four
/// engines' time and a section of twelve twelve; side by side it waits about
/// one, which is the floor while one engine costs what [`fresh_engine`] says.
/// ⚠ Once the shared synth shares its tables, an engine is milliseconds and
/// these threads are no longer worth having.
///
/// ⚠ **The same sound from any thread.** Every engine is built from the same
/// two inputs by the same code, nothing in that code reads shared state, and
/// these threads run in the float mode a new thread starts in — which is the
/// mode the graph is built in, since `wavelyne-audio`'s flush-to-zero is held
/// only while a block renders. Which thread built which player cannot change a
/// sample (`the_factory_sounds_the_same` holds each engine's section to the
/// bit).
///
/// ⚠ **Off the audio thread only** — `prepare` and `set_param`. The calling
/// thread builds one itself, so one engine costs no thread at all; a thread
/// the system will not give is built here instead; and a panic in one is the
/// caller's panic, as it was when they were built inline.
fn fresh_engines(rate: f32, kind: EngineKind, count: usize) -> Vec<SynthEngine> {
    #[cfg(test)]
    tally::add(count);
    let ready = move || {
        let mut engine = SynthEngine::new(rate);
        engine.patch_mut().engine = kind;
        engine.prime();
        engine
    };
    std::thread::scope(|scope| {
        let helpers: Vec<_> = (1..count)
            .map(|_| {
                std::thread::Builder::new()
                    .name("wavelyne-engine".to_owned())
                    .spawn_scoped(scope, ready)
            })
            .collect();
        let mut engines = Vec::with_capacity(count);
        if count > 0 {
            engines.push(ready());
        }
        for helper in helpers {
            engines.push(match helper {
                Ok(handle) => match handle.join() {
                    Ok(engine) => engine,
                    Err(panic) => std::panic::resume_unwind(panic),
                },
                Err(_) => ready(),
            });
        }
        engines
    })
}

/// ⛔ **How many engines this thread has asked [`fresh_engine`] and
/// [`fresh_engines`] for** — what `a_device_builds_only_the_engines_that_sound`
/// counts. ⚠ Per thread, because the tests run side by side; and counted by
/// the thread that ASKS, because a section's are built on others.
#[cfg(test)]
mod tally {
    use std::cell::Cell;

    thread_local! {
        static ASKED: Cell<usize> = const { Cell::new(0) };
    }

    /// `count` more.
    pub(super) fn add(count: usize) {
        ASKED.with(|asked| asked.set(asked.get() + count));
    }

    /// How many since the last call — and zero again.
    pub(super) fn take() -> usize {
        ASKED.with(|asked| asked.replace(0))
    }
}

/// `Wavelyne Modelled Synth` — the panel for the modelled engines.
pub struct ModelledSynth {
    /// Its controls.
    params: Params,
    /// ⛔ The imported crate. Every sound is its.
    ///
    /// ⚠ **`None` until `prepare`** — TASK-384B. An engine is half a second to
    /// build ([`fresh_engine`]), and the one `new` used to build was thrown
    /// away by the `prepare` that always follows it, so every `Wavelyne Modelled Synth` and
    /// every factory instrument paid for two. Nothing before `prepare` can
    /// sound, so nothing before it needs one: a control set earlier is applied
    /// to the engine `prepare` builds.
    engine: Option<SynthEngine>,
    /// Left and right, before they are summed.
    left: Vec<f32>,
    /// The right side of the same block.
    right: Vec<f32>,
    /// Output, smoothed.
    output: Smoothed,
    /// Which engine is loaded, so a change is noticed once rather than per
    /// block.
    loaded: usize,
    /// ⛔⛔ **WHICH FACTORY INSTRUMENT THIS DEVICE *IS*, IF IT IS ONE — AS A
    /// WHOLE PATCH.**
    ///
    /// ▶ `Wavelyne Modelled Synth` on its own selects an engine and gets that engine's
    /// **default** kind, so every bowed instrument came out a `Violin`. Pinning
    /// `(Bowed, 2)` fixed that and was still not the instrument: the *Cello* a
    /// producer hears in `Freally MIDI Master` is `PresetId::build()` — the
    /// engine, the kind, the filter, the envelopes, the modulation matrix and
    /// the effect chain together. ⚠ And 51 of the 248 have no kind index at
    /// all: a `SubBass` or a `WarmPad` **is** its patch, so a pin that could
    /// only carry two integers could not represent one.
    ///
    /// ⚠ **Boxed**, because a `Patch` is large and every `Wavelyne Modelled Synth` would
    /// otherwise carry one inline whether or not it is a factory instrument.
    ///
    /// ⚠ **Cleared the moment the Engine control is turned**, because a patch
    /// authored for the bowed engine means nothing inside the wind engine —
    /// turning the selector is a producer saying they want the engine, not the
    /// instrument.
    pinned: Option<Box<Patch>>,
    /// ⛔⛔ **WHAT THE PATCH WAS AUTHORED WITH**, captured when an engine loads.
    ///
    /// ▶ **The macro row is an ADDITION, not a replacement, and the first
    /// version got that wrong.** Writing `enabled = macro > 0` switched OFF the
    /// reverb and delay a patch shipped with — and those are what made the
    /// engine's output stereo, so a device that had always produced a proper
    /// pair started producing two identical channels. ⚠ Caught by
    /// `the_engines_stereo_pair_reaches_the_mix_as_a_pair`, which existed for a
    /// different reason entirely.
    ///
    /// ⚠ So at zero the patch sounds **exactly as it was authored**, and the
    /// knob adds from there.
    authored: Authored,
    /// ⛔ **The track's wheels** — TASK-381. See [`wheel_engine`] and the
    /// Pitch macro in `apply_macros`.
    wheels: Wheels,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// ⛔⛔ **FREALLY HANDSCORE'S ENVELOPES** — TASK-378: Volume, Filter,
    /// Pitch and Pan, resolved from their controls in `set_param`, off the
    /// audio thread. ⚠ `Copy` values with their shapes inside, so the
    /// callback reads them and nothing allocates. See [`crucible_envelopes`].
    envelopes: [Envelope; ENVELOPES],
    /// ⛔⛔ **HANDSCORE'S VOICE LAYER — THIS DEVICE'S PER-VOICE PATH.**
    ///
    /// ▶ The engine sums its voices before anything can shape one, so while
    /// any envelope is on a new note plays here instead: the same voices on
    /// the same patch, each shaped by its envelopes (`crate::voicelayer`).
    /// With every envelope off it is not used at all, and the engine sounds
    /// exactly as it did.
    ///
    /// ⚠ **Built the first time an envelope is switched on, off the audio
    /// thread** (`set_param`, `prepare`), and never before — it is a second
    /// pool of 32 primed voices, and 1,648 factory instruments that nobody has
    /// shaped have no use for one.
    layer: Option<Box<VoiceLayer>>,
    /// The layer's share of a block, before it joins the engine's.
    layer_left: Vec<f32>,
    /// The right side of the same.
    layer_right: Vec<f32>,
    /// ⛔⛔ **THE SHAPES DRAWN BY HAND** — stage 2: per envelope, A and B, what
    /// a `Shape` control set to *Drawn* plays. Handed over in `load_state`,
    /// off the audio thread, from the device's own block in the project.
    drawn: Drawn,
    /// ⛔ The bar line a per-bar envelope last restarted on — R2-7, see
    /// [`BarClock`].
    bars: BarClock,
}

/// ⛔⛔ **THE TRACK'S WHEELS, INTO ONE OF THE SHARED SYNTH'S ENGINES** —
/// TASK-381.
///
/// ▶ `SynthEngine::set_pitch_bend` and `set_mod_wheel` are channel-wide, and
/// the engine builds a note struck while the wheel is held *bent*
/// (`Voice::bend_at_strike`), so a held note bends and a new one starts where
/// the wheel is. ⚠ The mod wheel reaches whatever a patch routes from
/// `ModSource::ModWheel`; channel pressure has no source in the engine's
/// matrix, so it reaches the engine only where a device gives it one (the
/// vibrato of `Wavelyne Modelled Synth`'s Pitch macro).
fn wheel_engine(engine: &mut SynthEngine, wheels: Wheels) {
    engine.set_pitch_bend(wheels.bend);
    engine.set_mod_wheel(wheels.modulation);
}
///
/// ⚠ Captured rather than read live, because `apply_macros` writes into the
/// same fields every block — reading them back would be reading its own output
/// and the macro would compound.
#[derive(Clone, Copy, Debug, Default)]
struct Authored {
    /// Whether the patch's reverb was on, and how wet.
    reverb_on: bool,
    reverb_mix: f32,
    /// The same for its delay.
    delay_on: bool,
    delay_mix: f32,
    /// Its master waveshaper.
    drive: f32,
    /// The bowed engine's own vibrato width, in cents.
    vibrato: f32,
    /// A wavetable patch's own LFO 1 → pitch route (the library's
    /// `vibrato()`): whether it was on, and how deep.
    lfo_pitch_on: bool,
    lfo_pitch: f32,
}

/// `Wavelyne Modelled Synth`'s control indices, in panel order.
mod modelled_synth {
    /// Which of the imported engines.
    pub(super) const ENGINE: usize = 0;
    /// Portamento.
    ///
    /// ⚠ **There is no Bend Range control and that is on purpose.** The
    /// range is the MIDI door's (Settings ▸ MIDI, TASK-381): a bend reaches a
    /// device already in semitones (`Expression::Bend`), so a second range
    /// here would scale it twice. ⚠ Per-note bend (`NoteMessage::Bend`) is
    /// still ignored: the imported engine has no per-note input.
    pub(super) const GLIDE: usize = 1;
    /// Output.
    pub(super) const OUTPUT: usize = 2;
    /// ⛔ **Where the macro row starts.** See `registry::MACRO_PARAMS`.
    pub(super) const MACRO: usize = 3;
    /// How much room a space is given.
    pub(super) const REVERB: usize = MACRO;
    /// How much of the repeats.
    pub(super) const DELAY: usize = MACRO + 1;
    /// How hard it is pushed.
    pub(super) const DRIVE: usize = MACRO + 2;
    /// How wide the vibrato is.
    pub(super) const PITCH: usize = MACRO + 3;
    /// ⛔ **Where the envelopes start** — after the macro row (TASK-378),
    /// because a saved project stores a control by its index.
    pub(super) const ENVELOPE_BASE: usize = MACRO + crate::registry::MACRO_COUNT;
    /// How many controls each envelope has, in the order below.
    pub(super) const STRIDE: usize = 10;
    /// An envelope switched on or off.
    pub(super) const ON: usize = 0;
    /// How far it moves its target, −100 to 100 %.
    pub(super) const DEPTH: usize = 1;
    /// The A shape: a starting shape.
    pub(super) const SHAPE_A: usize = 2;
    /// The B shape.
    pub(super) const SHAPE_B: usize = 3;
    /// A to B, 0 to 100 %.
    pub(super) const MORPH: usize = 4;
    /// Every time stretched, ×0.25 to ×4.
    pub(super) const SCALE: usize = 5;
    /// How much a softer note is a lower envelope, 0 to 100 %.
    pub(super) const VELOCITY: usize = 6;
    /// How much a higher note is a faster envelope, −100 to 100 %.
    pub(super) const KEY: usize = 7;
    /// Times locked to the tempo.
    pub(super) const SYNC: usize = 8;
    /// Retrigger, legato or each bar.
    pub(super) const TRIGGER: usize = 9;
    /// ⛔ **A `Shape` control's last choice: the shape drawn by hand.**
    pub(super) const DRAWN: usize = crate::contour::DRAWN;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = ENVELOPE_BASE + super::ENVELOPES * STRIDE;
}

/// ⛔⛔ **`Wavelyne Modelled Synth`'s four envelopes, from its controls** — TASK-378. The one
/// door from a list of control values to what the voices run: the device
/// reads its own through it, and the panel reads a saved device's through it
/// to draw the face (`contour::trace`), so the picture and the sound cannot
/// read one control two ways.
///
/// ⚠ A list shorter than the controls — a project saved before the envelopes
/// existed — reads each missing one at its default, which is off. `state` is
/// the device's drawn block; one that cannot be read is no drawing, as it is
/// to the device.
#[must_use]
pub fn modelled_synth_envelopes(params: &[f64], state: &[u8]) -> [Envelope; ENVELOPES] {
    let drawn = decode_drawn(state).unwrap_or([[None; 2]; ENVELOPES]);
    envelopes_from(&drawn, saved_controls(params))
}

/// ⛔ **Saved `Wavelyne Modelled Synth` controls as the device holds them**, by index: the
/// saved value — or, past a short list's end, the control's default — clamped
/// by its [`crate::device::ParamSpec`], as `Params::set` clamps it.
///
/// ⚠ **One reader for both panel doors** — S2-1 (TASK-387): the recipe door
/// read a saved control as it stood, so a corrupt project's Shape of 99 was
/// *Drawn* to the device (clamped there) and nothing to the panel.
fn saved_controls(params: &[f64]) -> impl Fn(usize) -> f64 + '_ {
    let spec = crate::registry::find("modelled_synth");
    move |index| {
        let param = spec.and_then(|spec| spec.params.get(index));
        let value = params
            .get(index)
            .copied()
            .or_else(|| param.map(|param| param.default))
            .unwrap_or(0.0);
        param.map_or(value, |param| param.clamp(value))
    }
}

/// ⛔⛔ **WHAT A RECIPE LINE OF THIS `Wavelyne Modelled Synth` WOULD LEAVE OUT** — the panel's
/// door to `StockDevice::recipe_leaves_out`, from saved controls and the drawn
/// block, with no device built (SP4). The device answers through the same
/// [`drawn_in_use`], and reads its controls clamped — so does this
/// ([`saved_controls`]).
#[must_use]
pub fn modelled_synth_recipe_leaves_out(params: &[f64], state: &[u8]) -> Option<&'static str> {
    let drawn = decode_drawn(state).unwrap_or([[None; 2]; ENVELOPES]);
    drawn_in_use(&drawn, saved_controls(params)).then_some("drawnEnvelope")
}

/// ⛔ **Whether a `Shape` control set to *Drawn* has a drawing to play** —
/// the one thing a recipe line cannot carry.
fn drawn_in_use(drawn: &Drawn, get: impl Fn(usize) -> f64) -> bool {
    (0..ENVELOPES).any(|k| {
        [modelled_synth::SHAPE_A, modelled_synth::SHAPE_B]
            .iter()
            .enumerate()
            .any(|(side, field)| {
                let at = get(modelled_synth::ENVELOPE_BASE + k * modelled_synth::STRIDE + field);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let chosen = at.round().max(0.0) as usize;
                chosen == modelled_synth::DRAWN && drawn[k][side].is_some()
            })
    })
}

/// [`crucible_envelopes`], over any way of reading a control.
///
/// ⚠ A `Shape` control set to *Drawn* with nothing drawn on that side plays
/// `Init` — what a recipe line pasted onto another device lands on, since a
/// line carries no drawing (`recipe_leaves_out` says so when it is copied).
fn envelopes_from(drawn: &Drawn, get: impl Fn(usize) -> f64) -> [Envelope; ENVELOPES] {
    std::array::from_fn(|k| {
        let at =
            |field: usize| get(modelled_synth::ENVELOPE_BASE + k * modelled_synth::STRIDE + field);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = |field: usize| at(field).round().max(0.0) as usize;
        let shape = |field: usize| {
            let side = usize::from(field == modelled_synth::SHAPE_B);
            match index(field) {
                modelled_synth::DRAWN => drawn[k][side].unwrap_or_else(|| Starting::Init.shape()),
                chosen => Starting::at(chosen).unwrap_or(Starting::Init).shape(),
            }
        };
        #[allow(clippy::cast_possible_truncation)]
        let unit = |field: usize| (at(field) / 100.0) as f32;
        #[allow(clippy::cast_possible_truncation)]
        Envelope {
            on: index(modelled_synth::ON) >= 1,
            depth: unit(modelled_synth::DEPTH),
            a: shape(modelled_synth::SHAPE_A),
            b: shape(modelled_synth::SHAPE_B),
            morph: unit(modelled_synth::MORPH),
            sync: index(modelled_synth::SYNC) >= 1,
            velocity: unit(modelled_synth::VELOCITY),
            key: unit(modelled_synth::KEY),
            trigger: Trigger::from_index(index(modelled_synth::TRIGGER)),
            scale: at(modelled_synth::SCALE) as f32,
        }
    })
}

/// The most bar lines one block can cross that a per-bar envelope hears.
const MAX_BARS: usize = 8;

/// ⛔⛔ **WHICH BAR LINE A PER-BAR ENVELOPE LAST RESTARTED ON** — R2-7
/// (TASK-387).
///
/// ▶ The playhead a block is handed is FLOORED to a whole tick (25 frames at
/// 120 BPM and 48 kHz), and `Context` has nothing finer. So a block that
/// really starts at 7,661.9 ticks says 7,661 and finds bar 3's line at its
/// frame 475 — and the next, really at 7,681.1, says 7,680 and finds the same
/// line again at its frame 0: about one bar line in twenty-five restarted its
/// envelopes twice at 480-frame blocks. ⚠ A line is crossed once; the floor
/// still puts it up to a tick late, which is what a whole-tick playhead allows.
#[derive(Clone, Copy, Debug, Default)]
struct BarClock {
    /// The tick of the last line crossed since the transport started rolling
    /// or the playhead went back.
    crossed: Option<f64>,
    /// The playhead the last block was handed, to see it go back by.
    from: u64,
}

/// ⛔ **Where the bar lines fall in this block**, as frames, into `out` — for
/// an envelope whose trigger is *each bar*. Answers how many.
///
/// ⚠ From the playhead, the tempo and the meter the block was handed, and
/// only while the transport rolls: a stopped transport has no bars to cross.
/// ⛔ Each line once — see [`BarClock`]; a stop or a jump back forgets them.
fn bar_lines(
    context: &Context<'_>,
    frames: usize,
    out: &mut [usize; MAX_BARS],
    clock: &mut BarClock,
) -> usize {
    let (beats, unit) = context.time_sig;
    if !context.rolling
        || context.ppq == 0
        || beats == 0
        || unit == 0
        || context.tempo_bpm.is_nan()
        || context.tempo_bpm <= 0.0
        || context.sample_rate.is_nan()
        || context.sample_rate <= 0.0
    {
        *clock = BarClock::default();
        return 0;
    }
    // ⚠ A loop's lap, a seek back: the lines ahead are to be crossed again.
    if context.playhead_ticks < clock.from {
        clock.crossed = None;
    }
    clock.from = context.playhead_ticks;
    let ticks_per_frame = context.tempo_bpm / 60.0 * f64::from(context.ppq) / context.sample_rate;
    let bar = f64::from(context.ppq) * 4.0 * f64::from(beats) / f64::from(unit);
    #[allow(clippy::cast_precision_loss)]
    let start = context.playhead_ticks as f64;
    let mut line = (start / bar).ceil() * bar;
    let mut count = 0;
    while count < MAX_BARS {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frame = ((line - start) / ticks_per_frame).ceil().max(0.0) as usize;
        if frame >= frames {
            break;
        }
        // ⛔ A line the block before crossed — its floored playhead put it a
        // tick late, into this block too — is not crossed again.
        if !matches!(clock.crossed, Some(crossed) if line <= crossed) {
            out[count] = frame;
            count += 1;
            clock.crossed = Some(line);
        }
        line += bar;
    }
    count
}

impl ModelledSynth {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            // ⛔ Built by `prepare` — see the field.
            engine: None,
            left: Vec::new(),
            right: Vec::new(),
            // ⛔ SD13: per SAMPLE, in seconds — see `ModelledSynth::process`.
            output: Smoothed::glide(1.0),
            loaded: usize::MAX,
            pinned: None,
            authored: Authored::default(),
            wheels: Wheels::default(),
            sample_rate: 48_000.0,
            envelopes: [Envelope::default(); ENVELOPES],
            layer: None,
            layer_left: Vec::new(),
            layer_right: Vec::new(),
            drawn: [[None; 2]; ENVELOPES],
            bars: BarClock::default(),
        }
    }

    /// ⛔ **One of the factory library's 248, as the patch the import builds
    /// for it.**
    ///
    /// ⚠ The Engine control is set to match the patch's own engine, so the
    /// panel opens showing the engine this instrument belongs to rather than
    /// `Wavetable`.
    pub fn factory(spec: &'static DeviceSpec, patch: Patch) -> Self {
        let mut device = Self::new(spec);
        let at = EngineKind::ALL
            .iter()
            .position(|kind| *kind == patch.engine)
            .unwrap_or(0);
        #[allow(clippy::cast_precision_loss)]
        device.params.set(modelled_synth::ENGINE, at as f64);
        device.pinned = Some(Box::new(patch));
        device
    }
}

impl ModelledSynth {
    /// ⛔⛔ **SELECT THE ENGINE — AND NEVER FROM `process`.**
    ///
    /// ▶ **This used to run on the audio thread**, guarded by `wanted !=
    /// loaded` so it fired only when the selector moved. That guard is real,
    /// and it was still wrong: loading an engine builds a modelled voice, and
    /// building one allocates. A producer changing engine mid-take allocated in
    /// the render callback, and so did the ninth note of a chord — the pool
    /// builds each voice the first time it is claimed.
    ///
    /// ⚠ **`set_param` is the right thread.** Wavelyne applies a device's
    /// parameters while it is building the render graph and publishes the
    /// finished graph to the callback, so allocating here is ordinary work on
    /// an ordinary thread. `graph.rs`'s `rack_device` is the one door.
    ///
    /// ⚠ Called from `prepare` too, because preparing rebuilds the engine from
    /// scratch and would otherwise forget which one was chosen.
    fn load_engine(&mut self) {
        let wanted = self.params.index_at(modelled_synth::ENGINE);
        if wanted == self.loaded {
            return;
        }
        let Some(kind) = EngineKind::ALL.get(wanted) else {
            return;
        };
        // ⛔ **The whole authored patch, while the selector still agrees with
        // it.** That is the difference between `Violin` and `Cello`, and also
        // the difference between a default wavetable and a `SubBass` — the
        // latter has no kind index to set, so nothing short of the patch
        // reproduces it.
        //
        // ⚠ Only while the Engine control still reads the engine this device
        // was pinned to. Turning it is a producer asking for that engine, so the
        // pin is dropped and the engine's own default stands. ⚠ Dropped even
        // before `prepare` has built an engine (TASK-384B), so a selector
        // turned away and back before then still lets the pin go.
        if self
            .pinned
            .as_ref()
            .is_some_and(|patch| patch.engine != *kind)
        {
            self.pinned = None;
        }
        // ⚠ No engine yet: `prepare` builds one and loads it from here.
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        match &self.pinned {
            Some(patch) => engine.set_patch((**patch).clone()),
            // ⚠ The engine is a field of the crate's own `Patch`, which is its
            // single source of truth — the same one its preset system and its
            // editor read. Reaching past it would be a second opinion about
            // which engine is loaded.
            None => engine.patch_mut().engine = *kind,
        }
        self.loaded = wanted;
        // ⛔ **Every voice in the pool, now**, rather than one per note in the
        // callback. See `SynthEngine::prime`.
        engine.prime();
        // ⛔ And the voice layer's, for the same reason (TASK-378): a layer
        // voice struck on an engine it was not built for builds one.
        if let Some(layer) = self.layer.as_deref_mut() {
            layer.prime(&engine.patch);
        }
        // ⛔ **Captured the moment the engine changes**, before any macro has
        // been written into it.
        let patch = &engine.patch;
        let lfo_pitch = patch
            .mod_matrix
            .iter()
            .find(|route| route.source == ModSource::Lfo1 && route.dest == ModDest::OscAPitch);
        self.authored = Authored {
            reverb_on: patch.fx.reverb.enabled,
            reverb_mix: patch.fx.reverb.mix,
            delay_on: patch.fx.delay.enabled,
            delay_mix: patch.fx.delay.mix,
            drive: patch.fx.drive,
            vibrato: patch.model.bowed.vibrato_depth,
            lfo_pitch_on: lfo_pitch.is_some_and(|route| route.enabled),
            lfo_pitch: lfo_pitch.map_or(0.0, |route| route.amount),
        };
    }

    /// ⛔⛔ **The four macros, into the patch.**
    ///
    /// ⚠ **Written every block, and that is deliberate.** A knob moves between
    /// blocks and the patch is the engine's single source of truth; latching
    /// them on change would be a second copy of four numbers that could fall out
    /// of step with the panel. Four float writes is nothing beside a block of
    /// synthesis.
    fn apply_macros(&mut self) {
        let reverb = self.params.get(modelled_synth::REVERB) / 100.0;
        let delay = self.params.get(modelled_synth::DELAY) / 100.0;
        let drive = self.params.get(modelled_synth::DRIVE) / 100.0;
        // ⛔⛔ **THE MOD WHEEL AND CHANNEL PRESSURE ARE THE PITCH MACRO'S HAND**
        // — TASK-381. No factory patch routes `ModSource::ModWheel` to
        // anything, so the wheel alone (`wheel_engine`) moved nothing a
        // producer could hear; what a keyboard's wheel means on nearly every
        // synth is vibrato, and vibrato is what this macro is. ⚠ The deeper of
        // the two, added to the knob, so neither doubles the other and a knob
        // already up keeps its floor.
        let hand = f64::from(self.wheels.modulation.max(self.wheels.pressure));
        let pitch = (self.params.get(modelled_synth::PITCH) / 100.0 + hand).min(1.0);

        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        let kind = engine.patch.engine;
        let authored = self.authored;
        let patch = engine.patch_mut();

        // ⛔⛔ **THE ROW ADDS TO THE PATCH; IT DOES NOT REPLACE IT.**
        //
        // ▶ At zero every one of these is exactly what the patch was authored
        // with, so a preset sounds as its author left it until a producer
        // touches the row. ⚠ **The first version wrote the macro straight in**,
        // which switched off the reverb and delay a patch shipped with — and
        // silently made a stereo engine mono, because those stages are what
        // spread it.
        //
        // ⚠ **Enabled if EITHER wants it on**: a patch with reverb keeps it at
        // a macro of zero, and a patch without one gains it the moment the knob
        // moves — otherwise a turned knob would answer with silence, which
        // reads as a broken control rather than a bypassed stage.
        #[allow(clippy::cast_possible_truncation)]
        {
            patch.fx.reverb.enabled = authored.reverb_on || reverb > 0.0;
            patch.fx.reverb.mix = (authored.reverb_mix + reverb as f32).clamp(0.0, 1.0);
            patch.fx.delay.enabled = authored.delay_on || delay > 0.0;
            patch.fx.delay.mix = (authored.delay_mix + delay as f32).clamp(0.0, 1.0);
            patch.fx.drive = (authored.drive + drive as f32).clamp(0.0, 1.0);
        }

        // ⛔⛔ **PITCH MOD IS THE ENGINE'S OWN VIBRATO, NOT AN LFO ON THE
        // OUTPUT.** MIDI Master's shared `synth` (pinned at `shared-v25`),
        // `src/bowed.rs`: *"real vibrato sounds alive and
        // LFO-on-pitch does [not]"* — it is defined in phase rather than in
        // time, which is why the comb tracks it and why it carries its own
        // amplitude modulation.
        //
        // ⚠ **The depth is in CENTS and the dial is a percentage**, so the
        // ceiling is stated here rather than implied: 60 cents is a wide
        // orchestral vibrato and further than any player takes it.
        // ⚠ Added to the width the patch was authored with, for the same
        // reason: a violin that already had vibrato keeps it at zero.
        const MAX_VIBRATO_CENTS: f64 = 60.0;
        #[allow(clippy::cast_possible_truncation)]
        {
            patch.model.bowed.vibrato_depth = authored.vibrato + (pitch * MAX_VIBRATO_CENTS) as f32;
        }

        // ⛔⛔ **THE WAVETABLE PATH GOES THROUGH THE MOD MATRIX**, which is
        // what the owner's design names: *"driving the mod matrix for wavetable
        // sounds."*
        //
        // ▶ **An LFO has no depth of its own here** — `LfoParams` carries a
        // rate, a shape and a retrigger, and nothing else. Its depth IS the
        // route's `amount`, which is the right shape: one LFO can drive the
        // pitch and the cutoff by different amounts, and a depth on the LFO
        // itself could not express that.
        //
        // ⚠ **The route is found and moved — never added here.** ⛔ SD15: it
        // used to be pushed from this function, which runs in `process`: a
        // `Vec` growing on the audio thread the first block after the knob
        // moved. `route_pitch` adds it where the knob moves, off the thread.
        //
        // ⛔⛔ **And it adds to the patch's own route, like the rest of the
        // row** — TASK-361J (owner, 2026-10-30: *"Fix it now"*). Writing
        // `enabled = pitch > 0` switched off the vibrato every wavetable
        // preset built with the library's `vibrato()` ships with, so they
        // played flat here and alive in MIDI Master. At zero the route is
        // exactly as authored.
        if kind == EngineKind::Wavetable {
            const MAX_LFO_DEPTH: f64 = 0.35;
            #[allow(clippy::cast_possible_truncation)]
            let amount = (pitch * MAX_LFO_DEPTH) as f32;
            let own = if authored.lfo_pitch_on {
                authored.lfo_pitch
            } else {
                0.0
            };
            // ⛔ **A wheel asking for vibrato on a patch with no route makes
            // one — into the room `route_pitch` reserved, off the thread**, so
            // the push allocates nothing (TASK-381; the counting allocator in
            // `wavelyne-audio/tests/audio_thread.rs` holds it). ⚠ No room is
            // no vibrato, never an allocation.
            let routed = patch
                .mod_matrix
                .iter()
                .any(|route| route.source == ModSource::Lfo1 && route.dest == ModDest::OscAPitch);
            if !routed && hand > 0.0 && patch.mod_matrix.len() < patch.mod_matrix.capacity() {
                patch
                    .mod_matrix
                    .push(ModRoute::new(ModSource::Lfo1, ModDest::OscAPitch, 0.0));
            }
            // ⚠ No route is nothing to move: the patch shipped none, and
            // neither the knob nor a wheel has asked for one.
            if let Some(route) = patch
                .mod_matrix
                .iter_mut()
                .find(|route| route.source == ModSource::Lfo1 && route.dest == ModDest::OscAPitch)
            {
                route.enabled = authored.lfo_pitch_on || pitch > 0.0;
                route.amount = if pitch > 0.0 {
                    own + amount
                } else {
                    authored.lfo_pitch
                };
            }
        }
    }

    /// ⛔ **The envelopes, from the controls** — called where a control moves,
    /// off the audio thread.
    fn resolve_envelopes(&mut self) {
        self.envelopes = envelopes_from(&self.drawn, |index| self.params.get(index));
    }

    /// ⛔⛔ **THE VOICE LAYER, BUILT THE FIRST TIME AN ENVELOPE IS ON — AND
    /// NEVER FROM `process`.** Building one primes 32 voices, which allocates;
    /// `set_param` and `prepare` are the threads that may.
    fn make_layer(&mut self) {
        if self.layer.is_none() && self.envelopes.iter().any(|envelope| envelope.on) {
            // ⚠ Not before `prepare`, which builds the engine and then this.
            let Some(engine) = self.engine.as_ref() else {
                return;
            };
            #[allow(clippy::cast_possible_truncation)]
            let rate = self.sample_rate as f32;
            self.layer = Some(Box::new(VoiceLayer::new(rate, &engine.patch)));
        }
    }

    /// **Audio thread.** Frames `from .. to`: the engine, and the voice layer
    /// added to it while it sounds.
    fn render_span(&mut self, from: usize, to: usize) {
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        engine.process(&mut self.left[from..to], &mut self.right[from..to]);
        let Some(layer) = self.layer.as_deref_mut() else {
            return;
        };
        if !layer.used() || self.layer_left.len() < to {
            return;
        }
        let (left, right) = (
            &mut self.layer_left[from..to],
            &mut self.layer_right[from..to],
        );
        layer.render(
            &engine.patch,
            &engine.wts,
            &self.envelopes,
            self.wheels.bend,
            self.wheels.modulation,
            left,
            right,
        );
        for (out, add) in self.left[from..to].iter_mut().zip(left.iter()) {
            *out += *add;
        }
        for (out, add) in self.right[from..to].iter_mut().zip(right.iter()) {
            *out += *add;
        }
    }

    /// **Audio thread.** Every bar line left in `bars` at or before frame
    /// `upto`: the block rendered up to it (`rendered` moved on), then each
    /// per-bar envelope on the layer started again — so a bar line comes before
    /// a note on the same frame.
    fn cross_bars(&mut self, bars: &mut &[usize], upto: usize, rendered: &mut usize, bpm: f64) {
        while let Some((&line, rest)) = bars.split_first() {
            if line > upto {
                break;
            }
            if line > *rendered {
                self.render_span(*rendered, line);
                *rendered = line;
            }
            if let Some(layer) = self.layer.as_deref_mut() {
                layer.bar(&self.envelopes, bpm);
            }
            *bars = rest;
        }
    }

    /// **Audio thread.** A key struck: on the voice layer while an envelope is
    /// on and the layer was built for this engine, on the engine otherwise.
    fn strike(&mut self, note: u8, velocity: f32, bpm: f64) {
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        let shaped = self.envelopes.iter().any(|envelope| envelope.on);
        match self.layer.as_deref_mut() {
            Some(layer) if shaped && layer.plays(&engine.patch) => layer.note_on(
                note,
                velocity,
                &engine.patch,
                &self.envelopes,
                bpm,
                self.wheels.bend,
            ),
            _ => engine.note_on(note, velocity),
        }
    }

    /// ⛔⛔ **THE PITCH MACRO'S ROUTE, MADE WHERE THE KNOB MOVES** — SD15.
    ///
    /// ▶ Called from `set_param` and `prepare`, off the audio thread, so the
    /// one `push` this device ever does is never in the callback. ⚠ Only when
    /// the producer has actually asked for some: a patch nobody has turned the
    /// knob on keeps the matrix it shipped with, rather than gaining a route at
    /// zero that its own editor would then show.
    fn route_pitch(&mut self) {
        let pitch = self.params.get(modelled_synth::PITCH);
        // ⚠ No engine yet: `prepare` builds one and routes it from here.
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        if engine.patch.engine != EngineKind::Wavetable {
            return;
        }
        let routed = engine
            .patch
            .mod_matrix
            .iter()
            .any(|route| route.source == ModSource::Lfo1 && route.dest == ModDest::OscAPitch);
        if pitch <= 0.0 {
            // ⛔ **Room for the route a wheel may make, and no route** —
            // TASK-381: the matrix a patch shipped with is left exactly as it
            // is, and `apply_macros` pushes into this room when the mod wheel
            // or pressure first asks for vibrato, without allocating.
            if !routed {
                engine.patch_mut().mod_matrix.reserve(1);
            }
            return;
        }
        if !routed {
            engine.patch_mut().mod_matrix.push(ModRoute::new(
                ModSource::Lfo1,
                ModDest::OscAPitch,
                0.0,
            ));
        }
        // ⚠ And its depth written now, so the patch agrees with the panel
        // before the first block rather than after it.
        self.apply_macros();
    }
}

impl StockDevice for ModelledSynth {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation)]
        let rate = sample_rate as f32;
        // ⛔ The one engine this device builds, at the rate it will play —
        // TASK-384B, see `fresh_engine`.
        let mut engine = fresh_engine(rate);
        // ⚠ A new engine starts with its wheels at rest; the track's are
        // where the producer left them.
        wheel_engine(&mut engine, self.wheels);
        self.engine = Some(engine);
        self.left = vec![0.0; max_block.max(1)];
        self.right = vec![0.0; max_block.max(1)];
        self.loaded = usize::MAX;
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(modelled_synth::OUTPUT)));
        self.load_engine();
        self.route_pitch();
        // ⛔ TASK-378: the layer rebuilt at this rate, if an envelope is on.
        self.layer = None;
        self.layer_left = vec![0.0; max_block.max(1)];
        self.layer_right = vec![0.0; max_block.max(1)];
        self.resolve_envelopes();
        self.make_layer();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        // ⛔ **The engine is chosen HERE, off the audio thread.** See
        // `load_engine`; it is a no-op unless the selector actually moved.
        if index == modelled_synth::ENGINE {
            self.load_engine();
        }
        // ⛔ And the Pitch macro's route is made here — see `route_pitch`.
        if matches!(index, modelled_synth::ENGINE | modelled_synth::PITCH) {
            self.route_pitch();
        }
        // ⛔ TASK-378: an envelope's control — resolved here, and the layer
        // built here the first time one is switched on, off the audio thread.
        if index >= modelled_synth::ENVELOPE_BASE {
            self.resolve_envelopes();
            self.make_layer();
        }
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(modelled_synth::OUTPUT)));
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ An instrument generates rather than delays: there is no input for
        // it to be late against.
        0
    }

    fn reset(&mut self) {
        // ⛔ **Emptied, not released.** `reset` is "empty every buffer", and
        // `all_notes_off` is a release — into the engine's own reverb and delay,
        // which it never emptied, so a reset instrument went on sounding the
        // tail of whatever it played before. ⚠ `SynthEngine::reset` rebuilds
        // those two and so allocates: `reset` is called off the audio thread
        // (a preset recall, an audition, a gate between settings), never by the
        // callback.
        if let Some(engine) = self.engine.as_mut() {
            engine.reset();
        }
        self.left.fill(0.0);
        self.right.fill(0.0);
        if let Some(layer) = self.layer.as_deref_mut() {
            layer.reset();
        }
        self.layer_left.fill(0.0);
        self.layer_right.fill(0.0);
        // ⚠ A reset is a stop: every bar line is to be crossed again.
        self.bars = BarClock::default();
    }

    /// ⛔ **The drawn shapes** — stage 2. Read whole or refused
    /// (`contour::decode_drawn`); taken, the envelopes are resolved again and
    /// the layer built if one is now on — all here, off the audio thread.
    fn load_state(&mut self, state: &[u8]) -> bool {
        let Some(drawn) = decode_drawn(state) else {
            return false;
        };
        self.drawn = drawn;
        self.resolve_envelopes();
        self.make_layer();
        true
    }

    /// ⛔ **A hand-drawn envelope in use is what a recipe line cannot hold** —
    /// it travels in the project, a chain preset and the rack, never in the
    /// line, which is numbers and under 200 characters (TASK-084). Said rather
    /// than dropped in silence.
    fn recipe_leaves_out(&self) -> Option<&'static str> {
        drawn_in_use(&self.drawn, |index| self.params.get(index)).then_some("drawnEnvelope")
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames().min(self.left.len());
        if frames == 0 {
            return;
        }
        // ⚠ Never unprepared once `frames` is not zero (TASK-384B).
        let Some(engine) = self.engine.as_mut() else {
            return;
        };

        // ⚠ Glide is the patch's too, so the panel moves what the crate reads.
        #[allow(clippy::cast_possible_truncation)]
        let glide = (self.params.get(modelled_synth::GLIDE) / 1_000.0) as f32;
        engine.patch_mut().glide = glide;

        // ⛔⛔ **THE MACRO ROW, INTO THE ENGINE'S OWN PARAMETERS.**
        //
        // ▶ Owner's design: *"driving the mod matrix for wavetable sounds and
        // vibrato_depth for modelled ones — so a violin gets more violin
        // vibrato and a synth gets more LFO."* ⚠ Each knob moves what this
        // engine already has rather than adding a stage after it, which is what
        // makes a violin sound like a violin being played harder rather than
        // like a violin through a pedal.
        self.apply_macros();

        // ⛔ **The notes, in time order, at their own frame.** Rendering the
        // whole block and then applying the notes would put every note at the
        // top of its block — up to three milliseconds early, which on a hi-hat
        // is the difference between a groove and a flam.
        //
        // ⛔ TASK-378: and the bar lines a per-bar envelope restarts on, at
        // theirs, a bar line before a note on the same frame.
        let bpm = block.context.tempo_bpm;
        let mut bars = [0_usize; MAX_BARS];
        let per_bar = self
            .envelopes
            .iter()
            .any(|envelope| envelope.on && envelope.trigger == Trigger::Bar);
        let bar_count = if per_bar && self.layer.is_some() {
            bar_lines(&block.context, frames, &mut bars, &mut self.bars)
        } else {
            0
        };
        let mut pending = &bars[..bar_count];
        let mut rendered = 0;
        for note in block.notes {
            let at = (note.frame as usize).min(frames);
            self.cross_bars(&mut pending, at, &mut rendered, bpm);
            if at > rendered {
                self.render_span(rendered, at);
                rendered = at;
            }
            match note.message {
                // ⛔⛔ **A step's own fine pitch and pan (TASK-398C) are NOT
                // HEARD here.** The shared synth's `SynthEngine::note_on(note,
                // velocity)` takes neither, and its voices are its own — a
                // per-voice pan or tuning needs an upstream API (say
                // `note_on_with(note, velocity, pan, cents)`), not a patch in
                // this crate. ⚠ The voice layer (`crate::voicelayer`) has a
                // pitch and a pan per voice, but plays only while an envelope
                // is on.
                NoteMessage::On { note, velocity, .. } => self.strike(note, velocity, bpm),
                NoteMessage::Off { note, .. } => {
                    if let Some(engine) = self.engine.as_mut() {
                        engine.note_off(note);
                    }
                    if let Some(layer) = self.layer.as_deref_mut() {
                        layer.note_off(note, &self.envelopes);
                    }
                }
                NoteMessage::AllOff => {
                    if let Some(engine) = self.engine.as_mut() {
                        engine.all_notes_off();
                    }
                    if let Some(layer) = self.layer.as_deref_mut() {
                        layer.silence();
                    }
                }
                // ⛔ A piano that rings a released note out is damped by a
                // pedal change, not by a note-off (`NoteMessage::ChangePedal`).
                NoteMessage::ChangePedal => {
                    if let Some(engine) = self.engine.as_mut() {
                        engine.change_pedal();
                        if let Some(layer) = self.layer.as_deref_mut() {
                            layer.change_pedal(&engine.patch);
                        }
                    }
                }
                // ⛔ **MPE expression is not a note event**, and it is listed rather
                // than `_` — see `NoteMessage::is_expression`.
                // ⚠ **Ignored.** This engine has no per-note expression input; what
                // matters is only that it does not mistake one for a note.
                NoteMessage::Pressure { .. }
                | NoteMessage::Timbre { .. }
                | NoteMessage::Bend { .. } => {}
                // ⛔ **The track's wheels — held, at their own frame.** See
                // `wheel_engine` and `apply_macros`.
                NoteMessage::Channel(expression) => {
                    self.wheels.hear(expression);
                    if let Some(engine) = self.engine.as_mut() {
                        wheel_engine(engine, self.wheels);
                    }
                    self.apply_macros();
                }
            }
        }
        self.cross_bars(&mut pending, usize::MAX, &mut rendered, bpm);
        if rendered < frames {
            self.render_span(rendered, frames);
        }

        self.output
            .set(level::from_db(self.params.get(modelled_synth::OUTPUT)));
        // ▶ **The engine's own stereo pair, kept as a pair.**
        //
        // ⛔⛔ **SD13: THE OUTPUT GLIDES PER SAMPLE, IN SECONDS.** It was the
        // old per-block smoother — a time constant of four BLOCKS, stepped
        // once a block here and in five other instruments, and stepped once a
        // SAMPLE in the five samplers, where "four blocks" became four samples
        // and a Level drag zippered. A saved Level came back gliding from the
        // default over 40 ms at 480 frames and 4 samples at one, so every
        // instrument's output depended on the host's block size
        // (`tests/instruments_hold_their_shape.rs`). ⚠ And `settle` puts it
        // where its control is after a build, so it does not glide at all.
        let [out_left, out_right] = &mut block.lanes;
        for index in 0..frames {
            let output = self.output.advance();
            out_left[index] = f64::from(self.left[index]) * output;
            out_right[index] = f64::from(self.right[index]) * output;
        }
        // ⚠ Anything past what the engine rendered is silence rather than
        // whatever the buffer held: a short final block is ordinary.
        for lane in [out_left, out_right] {
            for sample in lane.iter_mut().skip(frames) {
                *sample = 0.0;
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Sampler
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **The pitch a sample is assumed to have been recorded at.**
///
/// ⚠ Middle C. A sampler has to decide what "unity" means, and there is no
/// answer in the file — a `.wav` carries no root note. Stating it here means one
/// device cannot disagree with another about which key a kit is in.
const UNITY_NOTE: f64 = 60.0;

/// `Wavelyne Sampler`'s control indices, in panel order.
mod sampler_device {
    /// Where in the sample it starts.
    pub(super) const START: usize = 0;
    /// Where it ends.
    pub(super) const END: usize = 1;
    /// What it does at the end.
    pub(super) const LOOP_MODE: usize = 2;
    /// Coarse tuning.
    pub(super) const TRANSPOSE: usize = 3;
    /// Fine tuning.
    pub(super) const DETUNE: usize = 4;
    /// Where the filter sits.
    pub(super) const CUTOFF: usize = 5;
    /// How sharp it is.
    pub(super) const RESONANCE: usize = 6;
    /// How fast the level opens.
    pub(super) const ATTACK: usize = 7;
    /// How long it takes to go.
    pub(super) const RELEASE: usize = 8;
    /// How many notes at once.
    pub(super) const VOICES: usize = 9;
    /// Output.
    pub(super) const LEVEL: usize = 10;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LEVEL + 1;
}

/// ⛔ **The most voices any sampler here allocates.**
///
/// ⚠ The pool is sized to this at `prepare` and the Voices control chooses how
/// many of them may sound — so moving the control never allocates.
const MAX_SAMPLER_VOICES: usize = 64;

/// `Wavelyne Sampler` — one sample, played as an instrument.
pub(crate) struct Sampler {
    /// Its controls.
    params: Params,
    /// The sample, or nothing.
    rack: SampleRack,
    /// The voices.
    pool: sampler::Pool,
    /// ⛔ The track's wheels — TASK-381.
    wheels: Wheels,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Sampler {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            rack: SampleRack::new(spec.samples.len()),
            pool: sampler::Pool::new(MAX_SAMPLER_VOICES, 48_000.0),
            wheels: Wheels::default(),
            // ⛔ SD13: per SAMPLE, in seconds — see `ModelledSynth::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **How this device wants a note struck** — where its note says
    /// (TASK-398C).
    fn strike(&self, note: u8, velocity: f32, place: Place) -> Option<sampler::Strike> {
        let data = self.rack.get(0)?;
        #[allow(clippy::cast_precision_loss)]
        let frames = data.frames() as f64;
        if frames < 2.0 {
            return None;
        }

        let start = frames * (self.params.get(sampler_device::START) / 100.0);
        let end = frames * (self.params.get(sampler_device::END) / 100.0);
        // ⚠ An End dragged below Start is not an error and not swapped — it is
        // clamped to leave at least one frame, so the device sounds a click
        // rather than refusing to play. Swapping would give a producer a
        // playback range they did not set and cannot see is backwards.
        let end = end.max(start + 1.0).min(frames);

        // ⛔ **The rate AND the transposition in one ratio**, so a 44.1 kHz
        // sample in a 48 kHz session plays at pitch and a transposed one is
        // resampled exactly once. See `SampleData::native_ratio`.
        let semitones = f64::from(note) - UNITY_NOTE
            + self.params.get(sampler_device::TRANSPOSE)
            + self.params.get(sampler_device::DETUNE) / 100.0;
        let step = data.native_ratio(self.sample_rate) * (semitones / 12.0).exp2();

        let mode = match self.params.index_at(sampler_device::LOOP_MODE) {
            1 => sampler::LoopMode::Forward,
            2 => sampler::LoopMode::PingPong,
            _ => sampler::LoopMode::OneShot,
        };
        let cutoff = self.params.get(sampler_device::CUTOFF);
        let filter = if cutoff >= 19_900.0 {
            // ⚠ A filter at the top of its range is not applied at all rather
            // than applied and inaudible — one fewer state variable per voice
            // per sample, for a control most producers leave open.
            None
        } else {
            Some(sampler::VoiceFilter {
                kind: sampler::FilterKind::Low,
                hz: cutoff,
                q: resonance_q(self.params.get(sampler_device::RESONANCE)),
                // ⚠ `Wavelyne Sampler` has no filter-envelope control, so its cutoff is
                // fixed for the life of the note. `Wavelyne Multisampler` is where the amount
                // is a knob.
                env_octaves: 0.0,
            })
        };

        Some(sampler::Strike {
            data: Arc::clone(data),
            slot: 0,
            note,
            velocity: f64::from(velocity),
            // ⚠ One zone, so the whole layer.
            gain: 1.0,
            step,
            // ⚠ `Wavelyne Sampler` is a melodic sampler: a pitch envelope belongs to a
            // drum, and `Wavelyne Drum Sampler` is where it is.
            pitch_env_semitones: 0.0,
            pitch_env_s: 0.0,
            start,
            loop_from: start,
            loop_to: end,
            mode,
            envelope: AdsrSettings {
                attack_s: self.params.get(sampler_device::ATTACK) / 1_000.0,
                // ⚠ A sampler sustains at full: the sample's own shape is the
                // decay, and an envelope that ducked under it would fight the
                // recording.
                decay_s: 0.0,
                sustain: 1.0,
                release_s: self.params.get(sampler_device::RELEASE) / 1_000.0,
            },
            filter,
            choke: 0,
            // ⚠ A melodic sampler holds until its note-off.
            hold_s: None,
            place,
        })
    }
}

/// ⛔ **A resonance percentage as a filter Q.**
///
/// ⚠ One conversion, shared by every sampler here, so two devices cannot
/// disagree about what "50 %" sounds like. Butterworth at zero, and up to a
/// sharp but stable peak at full.
pub(crate) fn resonance_q(percent: f64) -> f64 {
    let travel = (percent / 100.0).clamp(0.0, 1.0);
    core::f64::consts::FRAC_1_SQRT_2 + travel * 7.0
}

impl StockDevice for Sampler {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.pool.prepare(MAX_SAMPLER_VOICES, sample_rate);
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(sampler_device::LEVEL)));
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(sampler_device::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn load_sample(&mut self, slot: usize, sample: Option<Arc<SampleData>>) {
        // ⛔ **The arena that goes away is dropped HERE, off the audio thread.**
        // See `StockDevice::load_sample`.
        let _replaced = self.rack.set(slot, sample);
        // ⚠ Voices reading the old arena keep an `Arc` to it, so nothing is
        // freed underneath a sounding note — but they are silenced anyway,
        // because a sample swapped mid-note is a sound the producer did not ask
        // to keep hearing.
        self.pool.reset();
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.pool.reset();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        self.output
            .set(level::from_db(self.params.get(sampler_device::LEVEL)));
        // ⛔ **The Voices control moves the LIMIT, never the allocation.** The
        // pool was sized at `prepare`; turning this knob must not allocate.
        self.pool
            .set_limit(self.params.index_at(sampler_device::VOICES).max(1));

        let mut next = 0;
        let [out_left, out_right] = &mut block.lanes;
        for frame in 0..frames {
            // ⛔ **Notes at their own frame.** Applying them at the top of the
            // block would put every hit up to three milliseconds early, which
            // on a hi-hat is a flam.
            while next < block.notes.len() && block.notes[next].frame as usize <= frame {
                match block.notes[next].message {
                    // ⛔ TASK-398C: struck where its note says — its own pan
                    // and fine pitch (`sampler::Strike::place`).
                    NoteMessage::On {
                        note,
                        velocity,
                        place,
                    } => {
                        if let Some(strike) = self.strike(note, velocity, place) {
                            self.pool.note_on(&strike);
                        }
                    }
                    NoteMessage::Off { note, velocity } => {
                        // ⛔ TASK-437T: as fast as it was let go.
                        self.pool.note_off_with(note, velocity);
                    }
                    NoteMessage::AllOff => self.pool.all_off(),
                    // ⚠ No piano here rings a released note out (`NoteMessage::ChangePedal`).
                    NoteMessage::ChangePedal => {}
                    // ⛔ **MPE expression is not a note event**, and it is listed rather
                    // than `_` — see `NoteMessage::is_expression`.
                    // ⚠ **Ignored.** This engine has no per-note expression input; what
                    // matters is only that it does not mistake one for a note.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                    // ⛔ The pitch wheel bends every voice's rate (TASK-381):
                    // see `Pool::hear`.
                    NoteMessage::Channel(expression) => {
                        self.pool.hear(&mut self.wheels, expression)
                    }
                }
                next += 1;
            }
            let (left, right) = self.pool.render();
            let gain = self.output.advance();
            out_left[frame] = left * gain;
            out_right[frame] = right * gain;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Hammer
// ─────────────────────────────────────────────────────────────────────────────

/// `Wavelyne Drum Sampler`'s control indices, in panel order.
mod drum_sampler {
    /// Where in the sample it starts.
    pub(super) const START: usize = 0;
    /// Coarse tuning.
    pub(super) const PITCH: usize = 1;
    /// How far the pitch envelope moves it.
    pub(super) const PITCH_ENV: usize = 2;
    /// How long that move takes.
    pub(super) const PITCH_TIME: usize = 3;
    /// Which filter.
    pub(super) const FILTER_TYPE: usize = 4;
    /// Where it sits.
    pub(super) const CUTOFF: usize = 5;
    /// How sharp.
    pub(super) const RESONANCE: usize = 6;
    /// How hard it is driven.
    pub(super) const DRIVE: usize = 7;
    /// How fast it opens.
    pub(super) const ATTACK: usize = 8;
    /// How long it stays open.
    pub(super) const HOLD: usize = 9;
    /// How long it takes to go.
    pub(super) const DECAY: usize = 10;
    /// Where it sits in the image.
    pub(super) const PAN: usize = 11;
    /// Output.
    pub(super) const LEVEL: usize = 12;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LEVEL + 1;
}

/// ⛔ **How far `Wavelyne Drum Sampler` oversamples its drive.**
///
/// ▶ § 2's figure is *"at full drive, intermodulation products folding back
/// below 20 kHz sit 80 dB down"*, and a static waveshaper at the session rate
/// cannot reach that — the harmonics it creates are above Nyquist by
/// construction. Four times, with the crate's own polyphase half-bands.
const HAMMER_OVERSAMPLE: usize = 4;

/// `Wavelyne Drum Sampler` — one pad, one voice, hit hard.
pub(crate) struct DrumSampler {
    /// Its controls.
    params: Params,
    /// The sample, or nothing.
    rack: SampleRack,
    /// ⚠ One voice, per § 2 — but the pool is two, so a retrigger can fade the
    /// previous hit out under the new one rather than cutting it.
    pool: sampler::Pool,
    /// ⛔ The track's wheels — TASK-381.
    wheels: Wheels,
    /// The drive stage.
    shaper: Shaper,
    /// What it runs inside.
    oversampler: Oversampler,
    /// One block of scratch for the drive, sized at `prepare`.
    scratch: Vec<f64>,
    /// ⛔⛔ **WHERE THE HIT IS, AFTER THE DRIVE** — TASK-398C, its note's own
    /// pan. ▶ `Wavelyne Drum Sampler` drives one sound in mono and pans it after, so the
    /// distortion does not wander across the image; a voice's own balance
    /// would be summed back to mono at the drive's door and lost. ⚠ One hit
    /// at a time (CRD18), so the hit's pan IS the device's, moved: `Pan` plus
    /// this.
    hit_pan: HitPan,
    /// The hit's pan at each frame of a block its glide runs in, for the pass
    /// after the drive — and only then (see `process`). Sized at `prepare`.
    pans: Vec<f64>,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// ⛔ **A hit's pan, gliding when a retrigger moves it** — TASK-398C.
///
/// ▶ **Over the steal fade, and a smoothstep**, as the fade itself is: the
/// hit it replaces fades out over the same five milliseconds, and a pan that
/// jumped would step that tail's whole level off one side — the click CRD18
/// took away. ⚠ A hit struck into silence is placed at once: there is no tail
/// to move, and gliding would sound its first five milliseconds on the wrong
/// side.
#[derive(Clone, Copy, Debug, Default)]
struct HitPan {
    /// Where it is.
    now: f64,
    /// Where the glide began.
    from: f64,
    /// Where it is going.
    to: f64,
    /// Frames into the glide.
    at: usize,
    /// How many frames it takes. ⚠ Zero until `prepare`: every move lands.
    frames: usize,
}

impl HitPan {
    /// Whether a glide is under way.
    const fn gliding(&self) -> bool {
        self.at < self.frames
    }

    /// A hit at `place`, gliding there unless `silent`.
    fn strike(&mut self, place: f64, silent: bool) {
        if silent || self.frames == 0 {
            self.now = place;
            self.from = place;
            self.to = place;
            self.at = self.frames;
        } else {
            self.from = self.now;
            self.to = place;
            self.at = 0;
        }
    }

    /// One frame on, and where it is.
    fn advance(&mut self) -> f64 {
        if self.gliding() {
            self.at += 1;
            #[allow(clippy::cast_precision_loss)]
            let t = self.at as f64 / self.frames as f64;
            let eased = t * t * 2.0f64.mul_add(-t, 3.0);
            self.now = if self.at == self.frames {
                self.to
            } else {
                (self.to - self.from).mul_add(eased, self.from)
            };
        }
        self.now
    }
}

impl DrumSampler {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            rack: SampleRack::new(spec.samples.len()),
            // ⛔ **Two voices for a one-voice device**, so § 2's *"retrigger
            // click at or below −72 dBFS against the running tail"* is
            // reachable: the previous hit fades under the new one.
            pool: sampler::Pool::new(2, 48_000.0),
            wheels: Wheels::default(),
            shaper: Shaper::new(Curve::Tanh),
            oversampler: Oversampler::new(HAMMER_OVERSAMPLE, 1),
            scratch: Vec::new(),
            hit_pan: HitPan::default(),
            pans: Vec::new(),
            // ⛔ SD13: per SAMPLE, in seconds — see `ModelledSynth::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for DrumSampler {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.pool.prepare(2, sample_rate);
        self.oversampler = Oversampler::new(HAMMER_OVERSAMPLE, max_block.max(1));
        self.scratch = vec![0.0; max_block.max(1)];
        self.pans = vec![0.0; max_block.max(1)];
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let glide = (sampler::STEAL_FADE * sample_rate).round().max(1.0) as usize;
        self.hit_pan = HitPan {
            frames: glide,
            at: glide,
            ..HitPan::default()
        };
        self.shaper.reset();
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(drum_sampler::LEVEL)));
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(drum_sampler::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn load_sample(&mut self, slot: usize, sample: Option<Arc<SampleData>>) {
        let _replaced = self.rack.set(slot, sample);
        self.pool.reset();
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ **The oversampler's, and only when the drive is up.** Its half-band
        // filters are linear phase and cost real samples; declaring them when
        // the stage is bypassed would pull the track early for nothing.
        if self.params.get(drum_sampler::DRIVE) <= 0.0 {
            return 0;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = self.oversampler.latency_samples().round() as u32;
        frames
    }

    fn reset(&mut self) {
        self.pool.reset();
        self.oversampler.reset();
        self.shaper.reset();
        self.hit_pan.strike(0.0, true);
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 || self.scratch.len() < frames || self.pans.len() < frames {
            return;
        }
        self.output
            .set(level::from_db(self.params.get(drum_sampler::LEVEL)));

        let drive = level::from_db(self.params.get(drum_sampler::DRIVE));
        let driven = self.params.get(drum_sampler::DRIVE) > 0.0;
        let pan = self.params.get(drum_sampler::PAN) / 100.0;
        // ⛔ **Where the hit stood when the block began** — EFF#14 of the M4
        // review: a block no glide or strike moves it in is panned ONCE, as it
        // was before a hit had a pan of its own; `moved` turns on the per-frame
        // pass only from the frame something moved it.
        let resting = self.hit_pan.now;
        let mut moved = false;

        // ⛔ **Mono to the drive, then panned.** A drum sampler's pad is one
        // sound; driving the two channels independently would make the
        // distortion wander across the image as the level moved.
        let mut next = 0;
        for frame in 0..frames {
            while next < block.notes.len() && block.notes[next].frame as usize <= frame {
                match block.notes[next].message {
                    NoteMessage::On {
                        note,
                        velocity,
                        place,
                    } => {
                        if let Some(data) = self.rack.get(0) {
                            #[allow(clippy::cast_precision_loss)]
                            let length = data.frames() as f64;
                            let start = length * (self.params.get(drum_sampler::START) / 100.0);
                            // ⚠ **The pitch follows the note as well as the
                            // control**, so a drum pad played up the keyboard is
                            // tuned — which is what a producer expects from a
                            // one-shot on a MIDI track.
                            let semitones =
                                f64::from(note) - UNITY_NOTE + self.params.get(drum_sampler::PITCH);
                            let step =
                                data.native_ratio(self.sample_rate) * (semitones / 12.0).exp2();
                            let cutoff = self.params.get(drum_sampler::CUTOFF);
                            let q = resonance_q(self.params.get(drum_sampler::RESONANCE));
                            let kind = match self.params.index_at(drum_sampler::FILTER_TYPE) {
                                0 | 3 => sampler::FilterKind::High,
                                2 => sampler::FilterKind::Band,
                                _ => sampler::FilterKind::Low,
                            };
                            let strike = sampler::Strike {
                                data: Arc::clone(data),
                                slot: 0,
                                note,
                                velocity: f64::from(velocity),
                                // ⚠ One zone, so the whole layer.
                                gain: 1.0,
                                step,
                                // ⛔ **The pitch envelope — what makes a kick a
                                // kick.** The head starts this many semitones
                                // above the tuned rate and settles to it.
                                pitch_env_semitones: self.params.get(drum_sampler::PITCH_ENV),
                                pitch_env_s: self.params.get(drum_sampler::PITCH_TIME) / 1_000.0,
                                start,
                                loop_from: 0.0,
                                loop_to: 0.0,
                                mode: sampler::LoopMode::OneShot,
                                envelope: AdsrSettings {
                                    attack_s: self.params.get(drum_sampler::ATTACK) / 1_000.0,
                                    // ⛔ **Attack, HOLD, decay.** The plateau is
                                    // the scheduled release above; the sustain
                                    // is full so the hold is actually flat, and
                                    // `Decay` is what takes it down afterwards.
                                    decay_s: 0.0,
                                    sustain: 1.0,
                                    release_s: self.params.get(drum_sampler::DECAY) / 1_000.0,
                                },
                                // ⛔⛔ **CRD8: THE HOLD IS THE VOICE'S, AND IT
                                // STARTS WHEN THE ATTACK ENDS.** It used to be
                                // counted here from the strike and released
                                // BEFORE the voice rendered — at Hold zero the
                                // release ran from a closed envelope and the
                                // drum was silent, and a short hold cut a slow
                                // attack off halfway up. See `Voice::hold`.
                                hold_s: Some(self.params.get(drum_sampler::HOLD) / 1_000.0),
                                filter: if cutoff >= 19_900.0
                                    && self.params.index_at(drum_sampler::FILTER_TYPE) == 1
                                {
                                    None
                                } else {
                                    Some(sampler::VoiceFilter {
                                        kind,
                                        hz: cutoff,
                                        q,
                                        // ⚠ `Wavelyne Drum Sampler`'s filter is fixed for the
                                        // life of a hit; `Wavelyne Multisampler` is where the
                                        // envelope amount is a knob.
                                        env_octaves: 0.0,
                                    })
                                },
                                choke: 0,
                                // ⛔ TASK-398C: its own fine pitch on the voice;
                                // its pan after the drive (`hit_pan`, below).
                                place: Place { pan: 0.0, ..place },
                            };
                            // ⛔⛔ **CRD18: ONE PAD, ONE VOICE — A RETRIGGER
                            // REPLACES THE HIT.** The second hit used to take
                            // the pool's other voice while the first went on
                            // sustaining under it, its release never scheduled
                            // because the one hold counter had been handed to
                            // the new note: two hits of a sustained sample
                            // summed 6 dB up for as long as it lasted. Every
                            // hit still sounding now fades out under the new
                            // one, over the pool's steal fade.
                            //
                            // ⛔ TASK-398C: the hit's own pan — placed at once
                            // into silence, else gliding with the tail it
                            // replaces (asked BEFORE that tail is faded). ⚠
                            // One that is not a number is the middle.
                            let silent = self.pool.sounding() == 0;
                            let hit = if place.pan.is_finite() {
                                f64::from(place.pan.clamp(-1.0, 1.0))
                            } else {
                                0.0
                            };
                            self.hit_pan.strike(hit, silent);
                            self.pool.fade_all();
                            // ⛔ **Held, then released** — a drum does not stop
                            // when the key does, so the voice releases itself
                            // after its hold rather than waiting for a note-off
                            // that a drum machine never sends.
                            self.pool.note_on(&strike);
                        }
                    }
                    NoteMessage::Off { .. } => {}
                    // ⛔ **Released, not reset.** An all-off is a transport
                    // stop; `reset` killed every voice in one sample, a click
                    // at full level on every stop and every locate.
                    NoteMessage::AllOff => self.pool.all_off(),
                    // ⚠ No piano here rings a released note out (`NoteMessage::ChangePedal`).
                    NoteMessage::ChangePedal => {}
                    // ⛔ **MPE expression is not a note event**, and it is listed rather
                    // than `_` — see `NoteMessage::is_expression`.
                    // ⚠ **Ignored.** This engine has no per-note expression input; what
                    // matters is only that it does not mistake one for a note.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                    // ⛔ The pitch wheel bends every voice's rate (TASK-381):
                    // see `Pool::hear`.
                    NoteMessage::Channel(expression) => {
                        self.pool.hear(&mut self.wheels, expression)
                    }
                }
                next += 1;
            }
            let (left, right) = self.pool.render();
            self.scratch[frame] = (left + right) * 0.5 * drive;
            // ⚠ The frames before the first move are where it rested.
            #[allow(clippy::float_cmp)]
            if !moved && (self.hit_pan.gliding() || self.hit_pan.now != resting) {
                self.pans[..frame].fill(resting);
                moved = true;
            }
            if moved {
                self.pans[frame] = self.hit_pan.advance();
            }
        }

        if driven {
            let shaper = &mut self.shaper;
            // ⚠ The antiderivative shaper is what keeps the alias floor down;
            // oversampling alone buys about forty decibels and not ninety.
            // ⚠ The kernel is handed the whole OVERSAMPLED block in place, not
            // one sample — see `Oversampler::run`.
            let _ = self.oversampler.run(&mut self.scratch[..frames], |up| {
                for sample in up.iter_mut() {
                    *sample = shaper.process(*sample);
                }
            });
        }

        // ⛔ TASK-398C: the hit's own pan moves the device's — added, a place
        // inside the field `Pan` sets, and clamped by the law. ⚠ A hit with no
        // pan is `+ 0.0`: the device's pan, to the bit.
        let [out_left, out_right] = &mut block.lanes;
        let (mut pan_left, mut pan_right) = level::balance_gains(pan + resting);
        for frame in 0..frames {
            let gain = self.output.advance();
            if moved {
                (pan_left, pan_right) = level::balance_gains(pan + self.pans[frame]);
            }
            out_left[frame] = self.scratch[frame] * pan_left * gain;
            out_right[frame] = self.scratch[frame] * pan_right * gain;
        }
    }
}

// ⛔ **`Bench`, the Pad Grid, became the drum machine** — TASK-380, under the
// same `type_id` and controls: `devices::drums`.

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Granular Player
// ─────────────────────────────────────────────────────────────────────────────

/// `Wavelyne Granular Player`'s control indices, in panel order.
mod granular_player {
    /// Where in the source the cloud sits.
    pub(super) const POSITION: usize = 0;
    /// How far grains scatter around it.
    pub(super) const SPRAY: usize = 1;
    /// How long one grain is.
    pub(super) const SIZE: usize = 2;
    /// How many start per second.
    pub(super) const DENSITY: usize = 3;
    /// Transposition.
    pub(super) const PITCH: usize = 4;
    /// How far grains scatter in pitch.
    pub(super) const PITCH_SPRAY: usize = 5;
    /// How far they scatter across the image.
    pub(super) const PAN_SPRAY: usize = 6;
    /// Which envelope each grain wears.
    pub(super) const WINDOW: usize = 7;
    /// The cloud's own filter.
    pub(super) const CUTOFF: usize = 8;
    /// Whether the position advances.
    pub(super) const FREEZE: usize = 9;
    /// This device's own seed.
    pub(super) const SEED: usize = 10;
    /// Output.
    pub(super) const LEVEL: usize = 11;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LEVEL + 1;
}

/// ⛔ **How many grains may sound at once** — § 2's *"sixty-four grains drawn
/// from a preallocated pool"*.
const MAX_GRAINS: usize = 64;

/// One grain in flight.
#[derive(Clone, Copy, Debug, Default)]
struct Grain {
    /// Where its head is, in source frames.
    position: f64,
    /// Source frames per output frame.
    step: f64,
    /// How far through its own life it is, in frames.
    age: f64,
    /// How long it lives, in frames.
    life: f64,
    /// Its place in the image.
    pan_left: f64,
    pan_right: f64,
    /// Whether it is sounding.
    active: bool,
}

/// `Wavelyne Granular Player` — a cloud of grains from one clip.
pub(crate) struct GranularPlayer {
    /// Its controls.
    params: Params,
    /// The source, or nothing.
    rack: SampleRack,
    /// The grains. ⛔ Sized once, never grown.
    grains: [Grain; MAX_GRAINS],
    /// Frames until the next grain starts.
    until_next: f64,
    /// Where the cloud is reading, in source frames.
    head: f64,
    /// ⛔ The seeded stream. Every scatter is drawn from it.
    ///
    /// ▶ § 2: *"same seed renders bit-identical audio across runs and
    /// machines."* ⚠ A stream is only reproducible from a known starting point,
    /// so `reset` re-seeds rather than carrying on — otherwise a second render
    /// of the same bar would draw different numbers.
    dice: rng::Stream,
    /// ⛔⛔ **WHICH SEED `dice` WAS DRAWN FROM — SD17.**
    ///
    /// ▶ **It used to be re-seeded at the top of EVERY BLOCK**, so every
    /// block's first draw was the same number. At 40 grains a second there is
    /// at most one grain a 480-frame block, so every grain drew the same
    /// scatter: Spray, Pitch Spray and Pan Spray moved the whole cloud by one
    /// fixed amount and scattered nothing. ⚠ Now it is re-seeded only when the
    /// seed changes, or on `reset` — which is what reproducibility needs.
    seeded: Option<u64>,
    /// The cloud's low-pass, one per channel.
    filter: [Svf; 2],
    /// Whether the filter does anything.
    filtered: bool,
    /// ⛔ **The track's wheels** — TASK-381. ⚠ A cloud is sown on a clock,
    /// not by notes, so the pitch wheel is the one thing a keyboard says to
    /// it: every grain reads that much faster. The mod wheel and pressure have
    /// nothing here to move and are ignored.
    wheels: Wheels,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl GranularPlayer {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            rack: SampleRack::new(spec.samples.len()),
            grains: [Grain::default(); MAX_GRAINS],
            until_next: 0.0,
            head: 0.0,
            dice: rng::stream(0, "grain"),
            seeded: None,
            filter: [
                Svf::new(Band::low_pass(20_000.0, 0.707), 48_000.0),
                Svf::new(Band::low_pass(20_000.0, 0.707), 48_000.0),
            ],
            filtered: false,
            wheels: Wheels::default(),
            // ⛔ SD13: per SAMPLE, in seconds — see `ModelledSynth::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **One grain's envelope at `travel`**, `0.0 ..= 1.0`.
    ///
    /// ▶ § 2's figure is *"grain envelopes sum to unity within 0.2 dB at
    /// densities at or above 40 grains per second"*, and the shape is what makes
    /// that true: a Hann window overlapping itself at even spacing sums flat,
    /// which a rectangular one does not.
    fn window(shape: usize, travel: f64) -> f64 {
        let t = travel.clamp(0.0, 1.0);
        match shape {
            // A triangle. ⚠ Sums flat at 2× overlap and is cheaper than a Hann;
            // its corners are audible on a long grain, which is why it is not
            // the default.
            1 => 1.0 - (2.0 * t - 1.0).abs(),
            // Tukey — flat in the middle with cosine shoulders, so a grain keeps
            // more of the source's own body.
            2 => {
                const SHOULDER: f64 = 0.25;
                if t < SHOULDER {
                    0.5 * (1.0 - (core::f64::consts::PI * t / SHOULDER).cos())
                } else if t > 1.0 - SHOULDER {
                    0.5 * (1.0 - (core::f64::consts::PI * (1.0 - t) / SHOULDER).cos())
                } else {
                    1.0
                }
            }
            // Hann.
            _ => 0.5 * (1.0 - (core::f64::consts::TAU * t).cos()),
        }
    }

    /// ⛔⛔ **THE MEAN OF `window(shape, …)` over its own life.**
    ///
    /// ▶ **This is what makes the cloud's level independent of `Density`.**
    /// Overlap-adding a window of mean *m* at an overlap of *n* sums to *m·n*,
    /// so a producer who took 40 grains a second to 200 would otherwise gain
    /// 14 dB — the granular engine that gets louder as you thicken it, which
    /// every producer has fought at least once.
    ///
    /// ⚠ **And it makes the three shapes the same loudness**, which is the
    /// point of a shape control: `Window Shape` should change the *texture*,
    /// not the gain. A Tukey passes more of the source than a Hann does, and
    /// without this it would simply be the loud setting.
    const fn window_mean(shape: usize) -> f64 {
        match shape {
            // A triangle: half, like the Hann.
            1 => 0.5,
            // Tukey — the flat half, plus two quarter-length cosine shoulders
            // averaging a half each.
            2 => 0.75,
            // Hann.
            _ => 0.5,
        }
    }

    /// ⛔ **Start a grain**, if there is a free one.
    ///
    /// ⚠ **A cloud that is full simply does not start another.** Stealing would
    /// cut a grain mid-envelope, which is a click — and at 200 grains a second
    /// nobody can hear the one that did not begin.
    fn sow(&mut self) {
        let Some(data) = self.rack.get(0) else {
            return;
        };
        #[allow(clippy::cast_precision_loss)]
        let length = data.frames() as f64;
        if length < 2.0 {
            return;
        }
        let Some(slot) = self.grains.iter().position(|grain| !grain.active) else {
            return;
        };

        // ⛔ **In the SOURCE's frames** — CRD18. The head and every grain's
        // position are source frames; scaling the spray by the session's rate
        // made it reach 8.8 % too far on a 44.1 kHz clip and twice as far on a
        // 24 kHz one. See `Multisampler::strike` for the same slip.
        let spray = self.params.get(granular_player::SPRAY) * data.source_rate() / 1_000.0;
        let size = self.params.get(granular_player::SIZE) * self.sample_rate / 1_000.0;
        let semitones = self.params.get(granular_player::PITCH);
        let cents = self.params.get(granular_player::PITCH_SPRAY);
        let pan_spray = self.params.get(granular_player::PAN_SPRAY) / 100.0;

        // ⛔ **Every scatter comes from the ONE seeded stream**, in a fixed
        // order, so the same seed draws the same cloud on every machine.
        let where_spray = self.dice.bipolar() * spray;
        let pitch_spray = self.dice.bipolar() * cents;
        let pan = self.dice.bipolar() * pan_spray;

        let start = (self.head + where_spray).rem_euclid(length);
        let step =
            data.native_ratio(self.sample_rate) * ((semitones + pitch_spray / 100.0) / 12.0).exp2();
        let (pan_left, pan_right) = level::pan_gains(pan);

        self.grains[slot] = Grain {
            position: start,
            step,
            age: 0.0,
            life: size.max(2.0),
            pan_left,
            pan_right,
            active: true,
        };
    }
}

impl StockDevice for GranularPlayer {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.grains = [Grain::default(); MAX_GRAINS];
        self.until_next = 0.0;
        self.head = 0.0;
        self.seeded = None;
        self.filter[0].set(Band::low_pass(20_000.0, 0.707), sample_rate);
        self.filter[1].set(Band::low_pass(20_000.0, 0.707), sample_rate);
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(granular_player::LEVEL)));
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(granular_player::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn load_sample(&mut self, slot: usize, sample: Option<Arc<SampleData>>) {
        let _replaced = self.rack.set(slot, sample);
        self.grains = [Grain::default(); MAX_GRAINS];
        self.head = 0.0;
        self.seeded = None;
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.grains = [Grain::default(); MAX_GRAINS];
        self.until_next = 0.0;
        self.head = 0.0;
        // ⚠ Re-seeded on the next block, so a rewound bar draws the same cloud.
        self.seeded = None;
        self.filter[0].reset();
        self.filter[1].reset();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        // ⛔ **Seeded from the project and this device's own number.** One
        // re-rolls every seeded device together, the other re-rolls just this
        // cloud — see `ProjectSettings::seed`. ⛔ SD17: only when that seed
        // CHANGES — see `GranularPlayer::seeded`.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let own = self.params.get(granular_player::SEED) as u64;
        let seed = block.context.seed ^ own;
        if self.seeded != Some(seed) {
            self.dice = rng::stream(seed, "grain");
            self.seeded = Some(seed);
        }

        self.output
            .set(level::from_db(self.params.get(granular_player::LEVEL)));

        let cutoff = self.params.get(granular_player::CUTOFF);
        self.filtered = cutoff < 19_900.0;
        if self.filtered {
            let band = Band::low_pass(cutoff, core::f64::consts::FRAC_1_SQRT_2);
            self.filter[0].set(band, self.sample_rate);
            self.filter[1].set(band, self.sample_rate);
        }

        let density = self.params.get(granular_player::DENSITY).max(1.0);
        let per_grain = self.sample_rate / density;
        let shape = self.params.index_at(granular_player::WINDOW);
        let frozen = self.params.on(granular_player::FREEZE);

        // ⛔⛔ **§ 2's *"grain envelopes sum to UNITY"*, and unity is the hard
        // half of that sentence.**
        //
        // ▶ Overlap-adding a window of mean *m* at an overlap of *n* sums to
        // *m·n*, so an un-normalised cloud is `Density × Grain Size` loud. This
        // divides that back out, and the cloud holds its level as a producer
        // thickens it.
        //
        // ⚠ **Never a boost.** Below an overlap of `1/m` the grains genuinely
        // do not touch, and the sum dips to silence between them — that gappy
        // sound *is* what a sparse cloud is, and multiplying it up would only
        // make the gaps louder on either side. So the normaliser stops at 1.0.
        let grain_frames =
            (self.params.get(granular_player::SIZE) * self.sample_rate / 1_000.0).max(2.0);
        let overlap = grain_frames / per_grain;
        let normalise = (1.0 / (Self::window_mean(shape) * overlap)).min(1.0);

        // ⚠ Where the cloud reads from, as a fraction of the source. ⛔ Frozen
        // means the head does NOT advance — which is what makes a grain cloud a
        // texture rather than a slow playback.
        let position = self.params.get(granular_player::POSITION) / 100.0;
        let length = self.rack.get(0).map_or(0.0, |data| {
            #[allow(clippy::cast_precision_loss)]
            let frames = data.frames() as f64;
            frames
        });
        if !frozen {
            self.head = length * position;
        } else if length > 0.0 {
            self.head = self.head.rem_euclid(length);
        }

        // ⚠ The slice, not a copy — see `Skin::process`.
        let notes: &[crate::device::TimedNote] = block.notes;
        let mut next_note = 0;
        let mut bend = self.wheels.ratio();
        let [out_left, out_right] = &mut block.lanes;
        for frame in 0..frames {
            // ⛔ **The pitch wheel at its own frame** — TASK-381. Every other
            // message is a note, and a cloud is not played by notes.
            while next_note < notes.len() && notes[next_note].frame as usize <= frame {
                if let NoteMessage::Channel(expression) = notes[next_note].message {
                    if self.wheels.hear(expression) {
                        bend = self.wheels.ratio();
                    }
                }
                next_note += 1;
            }
            // ⛔ **Grains are sown on a clock, not per block**, so the density a
            // producer dials is the density they get at every block size.
            self.until_next -= 1.0;
            if self.until_next <= 0.0 {
                self.until_next += per_grain;
                self.sow();
            }

            let mut left = 0.0;
            let mut right = 0.0;
            let data = self.rack.get(0);
            for grain in &mut self.grains {
                if !grain.active {
                    continue;
                }
                let Some(data) = data else {
                    grain.active = false;
                    continue;
                };
                let envelope = Self::window(shape, grain.age / grain.life);
                // ⛔ Bent by the wheel, which moves the rate a grain is read at.
                let step = grain.step * bend;
                let ratio = step.abs().max(1e-9);
                // ⛔⛔ **THE READ WRAPS INSIDE THE SOURCE.**
                //
                // ▶ A grain is sown anywhere `Spray` reaches, and a long one
                // sown near the end runs off it long before its envelope is
                // finished. Reading past the end answers silence, so the grain
                // **cuts out at full envelope** — a click, and a cloud that
                // quietly loses most of its level: at 200 grains a second of
                // 500 ms with the default spray, measured 23 dB down.
                //
                // ⚠ Wrapping is what a looping sampler does at its loop point,
                // and it is what makes a texture hold up when a producer sprays
                // across the whole clip rather than a safe middle.
                let read = grain.position.rem_euclid(length);
                // ⚠ Both lanes in one read: the kernel's weights are the same
                // for both, and solving them twice was half the grain's cost.
                // ⛔ **And the kernel's taps wrap too** — the source is a
                // circle, so a read near either end takes its neighbours from
                // the other end rather than from silence (CRD20's loop dip).
                #[allow(clippy::cast_possible_truncation)]
                let circle = Wrap::Forward {
                    from: 0,
                    to: length as i64,
                    lapped: true,
                };
                let (sample_l, sample_r) =
                    read_scaled_pair_wrapped(data.lane(0), data.lane(1), read, ratio, circle);
                left += sample_l * envelope * grain.pan_left;
                right += sample_r * envelope * grain.pan_right;

                grain.position += step;
                grain.age += 1.0;
                if grain.age >= grain.life {
                    grain.active = false;
                }
            }

            if self.filtered {
                left = self.filter[0].process(left);
                right = self.filter[1].process(right);
            }
            let gain = self.output.advance() * normalise;
            out_left[frame] = left * gain;
            out_right[frame] = right * gain;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Multisampler
// ─────────────────────────────────────────────────────────────────────────────

/// `Wavelyne Multisampler`'s control indices, in panel order.
mod multisampler {
    /// How the zones are laid out.
    pub(super) const ZONE_MAP: usize = 0;
    /// The lowest key the map covers.
    pub(super) const KEY_LOW: usize = 1;
    /// The highest.
    pub(super) const KEY_HIGH: usize = 2;
    /// The softest velocity it covers.
    pub(super) const VEL_LOW: usize = 3;
    /// The hardest.
    pub(super) const VEL_HIGH: usize = 4;
    /// How many alternates each zone cycles through.
    pub(super) const ROUND_ROBIN: usize = 5;
    /// How wide the overlap between neighbouring zones is.
    pub(super) const XFADE: usize = 6;
    /// Where in the sample a note begins.
    pub(super) const START: usize = 7;
    /// How much harder playing moves that start.
    pub(super) const START_MOD: usize = 8;
    /// The filter.
    pub(super) const CUTOFF: usize = 9;
    /// Its resonance.
    pub(super) const RESONANCE: usize = 10;
    /// How far the envelope opens it.
    pub(super) const FILTER_ENV: usize = 11;
    /// The amplitude envelope.
    pub(super) const ATTACK: usize = 12;
    pub(super) const DECAY: usize = 13;
    pub(super) const SUSTAIN: usize = 14;
    pub(super) const RELEASE: usize = 15;
    /// How far above pitch a note starts.
    pub(super) const PITCH_ENV: usize = 16;
    /// How many notes may sound at once.
    pub(super) const VOICES: usize = 17;
    /// Output.
    pub(super) const LEVEL: usize = 18;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LEVEL + 1;
}

/// ⛔ **How many zones `Wavelyne Multisampler` has.** ⚠ Eight, in every layout — what changes
/// is whether they are eight key bands, eight velocity layers, or four by two.
const MULTISAMPLER_ZONES: usize = 8;

/// ⛔ **How many alternates each zone holds.** § 2's *"Round Robin 1-8"* is the
/// count a producer dials; this is the number of slots that have to exist for
/// the maximum to mean anything.
const MULTISAMPLER_ROUND_ROBINS: usize = 8;

/// ⛔ **How wide the key-by-velocity table is**, in each axis.
///
/// ▶ § 2: *"a flat 128x128 key-by-velocity table indexes zone slots, so note
/// dispatch is branch-free and O(1)"*. ⚠ The alternative — walking a zone list
/// per note asking each one whether it contains the note — is O(zones) with a
/// branch per zone, on the audio thread, at exactly the moment a producer is
/// playing a chord.
const MULTISAMPLER_AXIS: usize = 128;

/// ⛔ **What the table holds at one key and velocity.**
///
/// ⚠ **Two zones, not one.** § 2 asks for a crossfade, and a crossfade means
/// the note sounds *both* neighbours. When there is no overlap `b == a` and
/// `mix` is zero, so the same lookup covers both cases with no branch.
#[derive(Clone, Copy, Debug, Default)]
struct Cell {
    /// The zone the note mostly belongs to.
    a: u8,
    /// Its neighbour across the crossfade, or `a` again.
    b: u8,
    /// ⛔ **How loud `b` is**, `0.0 ..= 1.0`. `a`'s gain is `√(1 − mix²)`.
    ///
    /// ▶ **Equal POWER, not equal amplitude.** Two zones of a multisample are
    /// different recordings, so they are uncorrelated and their *powers* add.
    /// A linear crossfade between uncorrelated sources dips 3 dB in the middle,
    /// which is the hole every naïve sampler crossfade has.
    mix: f32,
}

/// `Wavelyne Multisampler` — a multisample instrument with key and velocity zones.
pub(crate) struct Multisampler {
    /// Its controls.
    params: Params,
    /// The zone slots — eight zones of eight alternates.
    rack: SampleRack,
    /// The voices.
    pool: sampler::Pool,
    /// ⛔ The track's wheels — TASK-381.
    wheels: Wheels,
    /// ⛔ The flat map, `[key][velocity]`, rebuilt when the layout moves.
    map: Box<[Cell]>,
    /// ⛔⛔ **The instrument's one round-robin cycle** ([`super::robin`]), read by every
    /// zone — never a cursor kept per zone (Fable Sounds US 8,404,958 B2, to 2028-01-17;
    /// `docs/legal/decisions-2026-12-07.md` § 1).
    robin: super::robin::SharedRobin,
    /// How many key bands and velocity layers the current layout has.
    bands: (usize, usize),
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Multisampler {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let mut made = Self {
            params: Params::new(spec),
            rack: SampleRack::new(spec.samples.len()),
            pool: sampler::Pool::new(MAX_SAMPLER_VOICES, 48_000.0),
            wheels: Wheels::default(),
            // ⛔ **Allocated once, here, and never again.** `process` only ever
            // indexes it — § 2's *"zero allocation across 10,000 blocks with 64
            // voices sounding"*.
            map: vec![Cell::default(); MULTISAMPLER_AXIS * MULTISAMPLER_AXIS].into_boxed_slice(),
            robin: super::robin::SharedRobin::default(),
            bands: (MULTISAMPLER_ZONES, 1),
            // ⛔ SD13: per SAMPLE, in seconds — see `ModelledSynth::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        };
        made.rebuild_map();
        made
    }

    /// ⛔ **How many key bands and velocity layers this layout has.**
    fn layout(&self) -> (usize, usize) {
        match self.params.index_at(multisampler::ZONE_MAP) {
            // Eight velocity layers, one band of keys.
            1 => (1, MULTISAMPLER_ZONES),
            // Four key bands, two velocity layers.
            2 => (4, 2),
            // Eight key bands.
            _ => (MULTISAMPLER_ZONES, 1),
        }
    }

    /// ⛔ **Where `value` sits between `low` and `high`**, `0.0 ..= 1.0`.
    ///
    /// ⚠ A range dragged backwards answers 0.0 rather than a negative or a
    /// division by zero: a producer who put `Key High` below `Key Low` gets the
    /// bottom zone across the whole keyboard, which is visibly wrong rather
    /// than silently random.
    fn travel(value: f64, low: f64, high: f64) -> f64 {
        if high - low < 1e-9 {
            return 0.0;
        }
        ((value - low) / (high - low)).clamp(0.0, 1.0)
    }

    /// ⛔⛔ **WHICH BAND, AND HOW FAR ACROSS THE SEAM INTO THE NEXT.**
    ///
    /// ▶ Answers `(lower band, upper band, u)` where `u` is `0.0` at the lower
    /// band's own territory and `1.0` at the upper's. ⚠ The two are the same
    /// band, with `u` at zero, anywhere outside a crossfade.
    ///
    /// ⚠ **The overlap straddles the boundary.** Half of it belongs to each
    /// band, so widening `Zone Xfade` does not move where the zones are — it
    /// only softens where they meet. An overlap that grew downward from each
    /// boundary would shift every zone's centre as the knob turned.
    fn seam(travel: f64, bands: usize, xfade: f64) -> (usize, usize, f64) {
        if bands <= 1 {
            return (0, 0, 0.0);
        }
        #[allow(clippy::cast_precision_loss)]
        let position = (travel * bands as f64).min(bands as f64 - 1e-9);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = position as usize;
        let fraction = position - position.floor();
        let half = xfade / 2.0;
        if half > 1e-9 {
            if fraction < half && index > 0 {
                // ⚠ Just above the boundary below: still crossing from the band
                // underneath.
                return (index - 1, index, 0.5 + fraction / xfade);
            }
            if fraction > 1.0 - half && index + 1 < bands {
                return (index, index + 1, (fraction - (1.0 - half)) / xfade);
            }
        }
        (index, index, 0.0)
    }

    /// ⛔⛔ **BUILD THE 128×128 TABLE.**
    ///
    /// ▶ **Off the audio thread, and that is the point of doing it at all.**
    /// `set_param` runs while the render graph is being built, so sixteen
    /// thousand cells of trigonometry cost nothing a producer can hear; the
    /// callback then does one index and no arithmetic.
    fn rebuild_map(&mut self) {
        self.bands = self.layout();
        let (key_bands, vel_bands) = self.bands;
        let key_low = self.params.get(multisampler::KEY_LOW);
        let key_high = self.params.get(multisampler::KEY_HIGH);
        let vel_low = self.params.get(multisampler::VEL_LOW) / 100.0;
        let vel_high = self.params.get(multisampler::VEL_HIGH) / 100.0;
        let xfade = (self.params.get(multisampler::XFADE) / 100.0).clamp(0.0, 1.0);

        for key in 0..MULTISAMPLER_AXIS {
            #[allow(clippy::cast_precision_loss)]
            let key_travel = Self::travel(key as f64, key_low, key_high);
            for velocity in 0..MULTISAMPLER_AXIS {
                #[allow(clippy::cast_precision_loss)]
                let vel_travel = Self::travel(
                    velocity as f64 / (MULTISAMPLER_AXIS as f64 - 1.0),
                    vel_low,
                    vel_high,
                );

                // ⛔ **The crossfade lives on whichever axis is actually
                // split**, keys first.
                //
                // ⚠ **In the four-by-two layout the velocity split is hard.**
                // Crossfading both axes at once means four zones sounding for
                // one note, which quadruples the voice count for a subtlety
                // nobody asked for — and § 2's figure is for *a* crossfade, not
                // for two. A velocity seam is also the one a producer least
                // wants smeared: it is where a soft take becomes a hard one.
                let (key_lower, key_upper, key_u) = Self::seam(key_travel, key_bands, xfade);
                let (vel_lower, vel_upper, vel_u) = if key_bands > 1 {
                    let (band, _, _) = Self::seam(vel_travel, vel_bands, 0.0);
                    (band, band, 0.0)
                } else {
                    Self::seam(vel_travel, vel_bands, xfade)
                };

                // ⚠ The zone index is velocity-major, so the eight slots of a
                // layer are contiguous.
                let zone = |key_band: usize, vel_band: usize| -> u8 {
                    #[allow(clippy::cast_possible_truncation)]
                    let index = (vel_band * key_bands + key_band).min(MULTISAMPLER_ZONES - 1) as u8;
                    index
                };
                let (a, b, u) = if key_u > 0.0 {
                    (
                        zone(key_lower, vel_lower),
                        zone(key_upper, vel_lower),
                        key_u,
                    )
                } else {
                    (
                        zone(key_lower, vel_lower),
                        zone(key_lower, vel_upper),
                        vel_u,
                    )
                };

                #[allow(clippy::cast_possible_truncation)]
                let mix = (u * core::f64::consts::FRAC_PI_2).sin() as f32;
                self.map[key * MULTISAMPLER_AXIS + velocity] = Cell { a, b, mix };
            }
        }
    }

    /// ⛔ **The key a zone's sample is assumed to have been recorded at.**
    ///
    /// ▶ **The centre of its own range.** `Wavelyne Multisampler` has no per-zone root note
    /// control — § 2 does not list one — so the convention has to be something
    /// a producer can predict, and "the middle of the band you dropped it on"
    /// is the one every multisample library is already built around. ⚠ A zone
    /// that spans the whole keyboard is rooted at the middle of the keyboard,
    /// which is why the default `Key Low`/`Key High` cover it.
    fn zone_root(&self, zone: usize) -> f64 {
        let (key_bands, _) = self.bands;
        let key_low = self.params.get(multisampler::KEY_LOW);
        let key_high = self.params.get(multisampler::KEY_HIGH);
        let band = zone % key_bands.max(1);
        #[allow(clippy::cast_precision_loss)]
        let width = (key_high - key_low) / key_bands.max(1) as f64;
        #[allow(clippy::cast_precision_loss)]
        let centre = key_low + width * (band as f64 + 0.5);
        centre
    }

    /// ⛔ **`zone`'s alternate at the instrument's step `turn`** ([`super::robin`]).
    ///
    /// ⚠ **One cycle for the instrument, stepped once per instant**: a chord's notes
    /// share one step, so a repeated chord walks each zone's alternates one at a time
    /// as a repeated note does — never four steps for a four-note chord.
    fn next_alternate(&self, zone: usize, turn: u64) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = (self.params.get(multisampler::ROUND_ROBIN) as usize)
            .clamp(1, MULTISAMPLER_ROUND_ROBINS);
        #[allow(clippy::cast_possible_truncation)]
        let taken = (turn % count as u64) as usize;
        zone * MULTISAMPLER_ROUND_ROBINS + taken
    }

    /// ⛔ **How this device wants one layer of a note struck** — where its
    /// note says (TASK-398C).
    fn strike(
        &self,
        slot: usize,
        zone: usize,
        note: u8,
        velocity: f32,
        gain: f64,
        place: Place,
    ) -> Option<sampler::Strike> {
        let data = self.rack.get(slot)?;
        #[allow(clippy::cast_precision_loss)]
        let frames = data.frames() as f64;
        if frames < 2.0 {
            return None;
        }

        // ⛔ **The rate AND the transposition in one ratio.** See
        // `SampleData::native_ratio`.
        let semitones = f64::from(note) - self.zone_root(zone);
        let step = data.native_ratio(self.sample_rate) * (semitones / 12.0).exp2();

        // ⛔ **The start offset moves the READ PHASE**, § 2: *"sample-start
        // modulation offsets the sinc read phase rather than re-reading from
        // disk"*. ⚠ It is a position in the arena that is already in memory;
        // nothing goes back to the file.
        let start_ms = self.params.get(multisampler::START)
            + self.params.get(multisampler::START_MOD) * f64::from(velocity);
        // ⛔ **In the SAMPLE's frames** — CRD18. The start is a place in the
        // file, and the file's frames are at the file's rate: scaled by the
        // session's, a 44.1 kHz multisample started 8.8 % too far in.
        let start = (start_ms * data.source_rate() / 1_000.0).clamp(0.0, frames - 2.0);

        let cutoff = self.params.get(multisampler::CUTOFF);
        let filter_env = self.params.get(multisampler::FILTER_ENV) / 100.0;
        let filter = if cutoff >= 19_900.0 && filter_env <= 0.0 {
            // ⚠ A filter at the top of its range with no envelope is not
            // applied at all rather than applied and inaudible — one fewer
            // state variable per voice per sample.
            None
        } else {
            Some(sampler::VoiceFilter {
                kind: sampler::FilterKind::Low,
                hz: cutoff,
                q: resonance_q(self.params.get(multisampler::RESONANCE)),
                // ⚠ **Five octaves at full**, which takes a cutoff of 200 Hz to
                // above 6 kHz — the range a sampler's filter envelope is
                // expected to cover — and stays inside Nyquist from anywhere on
                // the dial because the voice clamps it.
                env_octaves: filter_env * 5.0,
            })
        };

        Some(sampler::Strike {
            data: Arc::clone(data),
            slot,
            note,
            velocity: f64::from(velocity),
            gain,
            step,
            pitch_env_semitones: self.params.get(multisampler::PITCH_ENV),
            // ⚠ A fixed sweep time rather than a control: § 2 lists `Pitch Env
            // st` and no time beside it, and 40 ms is the length that reads as
            // a bite on a struck sample rather than as a glide.
            pitch_env_s: 0.040,
            start,
            loop_from: 0.0,
            loop_to: 0.0,
            mode: sampler::LoopMode::OneShot,
            envelope: AdsrSettings {
                attack_s: self.params.get(multisampler::ATTACK) / 1_000.0,
                decay_s: self.params.get(multisampler::DECAY) / 1_000.0,
                sustain: self.params.get(multisampler::SUSTAIN) / 100.0,
                release_s: self.params.get(multisampler::RELEASE) / 1_000.0,
            },
            filter,
            choke: 0,
            // ⚠ A multisample holds until its note-off.
            hold_s: None,
            place,
        })
    }
}

impl StockDevice for Multisampler {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.pool.prepare(MAX_SAMPLER_VOICES, sample_rate);
        self.robin.reset();
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(multisampler::LEVEL)));
        self.rebuild_map();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(multisampler::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        // ⛔ **The map is rebuilt HERE, off the audio thread.** Everything that
        // decides which zone a note lands in is in this list; a control that
        // moves the map and is not here would leave the callback reading a
        // table for the previous layout.
        if matches!(
            index,
            multisampler::ZONE_MAP
                | multisampler::KEY_LOW
                | multisampler::KEY_HIGH
                | multisampler::VEL_LOW
                | multisampler::VEL_HIGH
                | multisampler::XFADE
        ) {
            self.rebuild_map();
        }
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn load_sample(&mut self, slot: usize, sample: Option<Arc<SampleData>>) {
        let _replaced = self.rack.set(slot, sample);
        // ⚠ Voices already sounding hold an `Arc` of what they were given, so
        // replacing a zone under them does not cut them off mid-note.
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.pool.reset();
        self.robin.reset();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let voices = (self.params.get(multisampler::VOICES) as usize).clamp(1, MAX_SAMPLER_VOICES);
        self.pool.set_limit(voices);
        self.output
            .set(level::from_db(self.params.get(multisampler::LEVEL)));

        let mut next_note = 0;
        let [out_left, out_right] = &mut block.lanes;
        for frame in 0..frames {
            while next_note < block.notes.len() && block.notes[next_note].frame as usize <= frame {
                let event = block.notes[next_note];
                next_note += 1;
                match event.message {
                    // ⛔ **A note past the map is not played.** A `u8` reaches
                    // 255 and the map is 128 keys: it indexed past the end and
                    // panicked on the audio thread. A transposing note device
                    // or a corrupt file is all it takes.
                    NoteMessage::On { note, .. } if usize::from(note) >= MULTISAMPLER_AXIS => {}
                    NoteMessage::On {
                        note,
                        velocity,
                        place,
                    } => {
                        // ⛔ **One index, no search.** § 2's *"branch-free and
                        // O(1)"* — the arithmetic that decided this was done
                        // when the panel moved.
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let level = (f64::from(velocity) * (MULTISAMPLER_AXIS as f64 - 1.0))
                            .clamp(0.0, MULTISAMPLER_AXIS as f64 - 1.0)
                            as usize;
                        let cell = self.map[usize::from(note) * MULTISAMPLER_AXIS + level];

                        // ⛔ **Equal power.** `mix` is the sine of the crossfade
                        // position, so the two gains are a sine and a cosine and
                        // their squares sum to one — see `Cell::mix`.
                        let upper = f64::from(cell.mix);
                        let lower = (1.0 - upper * upper).max(0.0).sqrt();
                        let primary = usize::from(cell.a);
                        let turn = self.robin.turn(note);
                        let slot = self.next_alternate(primary, turn);
                        if let Some(strike) =
                            self.strike(slot, primary, note, velocity, lower, place)
                        {
                            self.pool.note_on(&strike);
                        }
                        if cell.b != cell.a && upper > 1e-6 {
                            let secondary = usize::from(cell.b);
                            let slot = self.next_alternate(secondary, turn);
                            if let Some(strike) =
                                self.strike(slot, secondary, note, velocity, upper, place)
                            {
                                self.pool.note_on(&strike);
                            }
                        }
                    }
                    NoteMessage::Off { note, velocity } => {
                        // ⛔ TASK-437T: as fast as it was let go.
                        self.pool.note_off_with(note, velocity);
                    }
                    NoteMessage::AllOff => self.pool.all_off(),
                    // ⚠ No piano here rings a released note out (`NoteMessage::ChangePedal`).
                    NoteMessage::ChangePedal => {}
                    // ⛔ **MPE expression is not a note event**, and it is listed rather
                    // than `_` — see `NoteMessage::is_expression`.
                    // ⚠ **Ignored.** This engine has no per-note expression input; what
                    // matters is only that it does not mistake one for a note.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                    // ⛔ The pitch wheel bends every voice's rate (TASK-381):
                    // see `Pool::hear`.
                    NoteMessage::Channel(expression) => {
                        self.pool.hear(&mut self.wheels, expression)
                    }
                }
            }
            // ⛔ The next frame is another instant for the round robin.
            self.robin.close();

            let (left, right) = self.pool.render();
            let gain = self.output.advance();
            out_left[frame] = left * gain;
            out_right[frame] = right * gain;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Section Player
// ─────────────────────────────────────────────────────────────────────────────

/// `Wavelyne Section Player`'s control indices, in panel order.
mod section_player {
    /// ⛔⛔ **WHICH INSTRUMENT THE SECTION PLAYS.**
    ///
    /// ▶ § 2 says `Wavelyne Section Player` *"wraps one instrument"* and does not list a control
    /// for choosing it — so the first version wrapped whatever the synth's
    /// default patch happened to be, and a section device that can only play
    /// one sound is not a section device. ⚠ It is `Wavelyne Modelled Synth`'s selector, over
    /// the same thirteen engines, so a producer who knows one knows the other.
    pub(super) const ENGINE: usize = 0;
    /// How many players are in the section.
    pub(super) const PLAYERS: usize = 1;
    /// How far apart they are in time.
    pub(super) const TIMING: usize = 2;
    /// How far apart in tuning.
    pub(super) const TUNE: usize = 3;
    /// How far apart in level.
    pub(super) const LEVEL_SPREAD: usize = 4;
    /// How far apart in attack.
    pub(super) const ATTACK_SPREAD: usize = 5;
    /// How wide across the image.
    pub(super) const WIDTH: usize = 6;
    /// Which draw of offsets they get.
    pub(super) const SEED: usize = 7;
    /// How the spread is distributed.
    pub(super) const CURVE: usize = 8;
    /// How many notes each player may sound.
    pub(super) const VOICES: usize = 9;
    /// Output.
    pub(super) const LEVEL: usize = 10;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LEVEL + 1;
}

/// ⛔ **How many players a section can have** — § 2's *"two to twelve"*.
const SECTION_PLAYER_PLAYERS: usize = 12;

/// ⛔ **The longest a player can be held back**, in milliseconds — the top of
/// `Timing Spread`, and what the delay rings are sized for.
const SECTION_PLAYER_MAX_TIMING_MS: f64 = 60.0;

/// One player of the section.
struct SectionPlayerVoice {
    /// Its own copy of the instrument — ⛔ **`None` until it will sound.**
    ///
    /// ⚠ Built for the current engine and rate by `prepare` for the players
    /// `Players` asks for, and by the `set_param` that raises it; a player
    /// past `Players` is left without one until it is needed. ⛔ **Never by
    /// `new`** (TASK-384B): it built all twelve, which the `prepare` that
    /// always follows threw away — sixteen engines, nineteen seconds, for a
    /// section of four. See [`fresh_engine`].
    engine: Option<SynthEngine>,
    /// ⛔ Its own lateness, in frames — drawn once and held.
    late: usize,
    /// Its own detune, in cents.
    detune: f64,
    /// Its own level, as a gain.
    gain: f64,
    /// Its own attack offset, in seconds.
    attack: f32,
    /// ⛔ **The attack its patch was built with**, which the offset is ADDED
    /// to — see `SectionPlayer::process` for the `max` it replaced.
    authored_attack: f32,
    /// Where it sits in the image.
    pan: (f64, f64),
    /// The ring that holds it back.
    ring: Vec<f64>,
    /// Two of them — one a channel.
    ring_right: Vec<f64>,
    /// Where those rings are.
    cursor: usize,
    /// Scratch for this player's own render.
    left: Vec<f32>,
    right: Vec<f32>,
}

/// `Wavelyne Section Player` — one part played by a section.
pub(crate) struct SectionPlayer {
    /// Its controls.
    params: Params,
    /// Up to [`MUSTER_PLAYERS`] of them; only those `Players` has reached hold
    /// an engine (see `SectionPlayerVoice::engine`).
    players: Vec<SectionPlayerVoice>,
    /// ⛔ Which draw the offsets came from, so a change re-draws once.
    drawn: Option<(u64, u64)>,
    /// ⛔ The track's wheels — TASK-381, every player's.
    wheels: Wheels,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl SectionPlayer {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            players: (0..SECTION_PLAYER_PLAYERS)
                .map(|_| SectionPlayerVoice {
                    engine: None,
                    late: 0,
                    detune: 0.0,
                    gain: 1.0,
                    attack: 0.0,
                    authored_attack: 0.0,
                    pan: (
                        core::f64::consts::FRAC_1_SQRT_2,
                        core::f64::consts::FRAC_1_SQRT_2,
                    ),
                    ring: vec![0.0; 1],
                    ring_right: vec![0.0; 1],
                    cursor: 0,
                    left: vec![0.0; 1],
                    right: vec![0.0; 1],
                })
                .collect(),
            drawn: None,
            wheels: Wheels::default(),
            // ⛔ SD13: per SAMPLE, in seconds — see `ModelledSynth::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔⛔ **DRAW EVERY PLAYER'S OFFSETS, ONCE, FROM THE SEED.**
    ///
    /// ▶ § 2: *"offset in timing, tuning, attack and level by values drawn once
    /// from `rng::stream(seed, "section")` and held fixed for the session"*.
    /// ⚠ **Held fixed is the whole idea.** A section whose players moved about
    /// between blocks is a chorus effect; a section whose players each have
    /// their own steady lateness and tuning is a section.
    ///
    /// ⚠ **Off the audio thread**, from `set_param` and `prepare` — it walks a
    /// generator and touches twelve engines.
    fn draw(&mut self, project_seed: u64) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let own = self.params.get(section_player::SEED) as u64;
        if self.drawn == Some((project_seed, own)) {
            return;
        }
        self.drawn = Some((project_seed, own));

        let timing_ms = self.params.get(section_player::TIMING);
        let tune_cents = self.params.get(section_player::TUNE);
        let level_db = self.params.get(section_player::LEVEL_SPREAD);
        let attack_ms = self.params.get(section_player::ATTACK_SPREAD);
        let width = self.params.get(section_player::WIDTH) / 100.0;
        let curve = self.params.get(section_player::CURVE) / 100.0;

        // ⛔ **One stream, drawn in a fixed order**, so the same seed gives the
        // same section on every machine — the same rule `Wavelyne Granular Player` follows.
        let mut dice = rng::stream(project_seed ^ own, "section");
        // ⛔ **The fan spans the players that SOUND, not the pool.** It was
        // spread across all twelve slots whatever `Players` said, so a section
        // of two put its second player 1/11 of the way across and Width and
        // Timing Spread barely moved a small section at all. ⚠ Every slot is
        // still drawn, in the same order, so a player's offsets do not depend
        // on which draw comes first.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count =
            (self.params.get(section_player::PLAYERS) as usize).clamp(2, self.players.len());
        for (index, player) in self.players.iter_mut().enumerate() {
            // ⚠ **The first player is the reference.** A section where every
            // player is late has no anchor, and the part a producer wrote would
            // arrive late as a whole.
            let spread = if index == 0 { 0.0 } else { 1.0 };
            // ⛔ § 2's `Spread Curve`: at zero the players bunch near the
            // reference, at one they fan out evenly.
            #[allow(clippy::cast_precision_loss)]
            let place = if count > 1 {
                (index as f64 / (count as f64 - 1.0)).min(1.0)
            } else {
                0.0
            };
            let shaped = place.powf(4.0_f64.powf(1.0 - curve * 2.0));

            // ⛔⛔ **FANNED ACROSS THE SPREAD, THEN JITTERED — NOT DRAWN
            // FLAT.**
            //
            // ▶ **A purely random lateness clusters.** Twelve draws from a
            // flat 0–12 ms leave several players within a millisecond of each
            // other, and measured, twelve of them still correlated 0.78 with
            // two above 2 kHz where § 2 asks for under 0.5. Real players in a
            // room are *spread* — they are not a random pile, they are a
            // section — so the place in the fan does most of the work and the
            // draw supplies the last thirty per cent.
            let lateness = 0.7 + 0.3 * dice.unit();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                player.late =
                    ((timing_ms * shaped * lateness) * self.sample_rate / 1_000.0) as usize;
            }
            player.detune = dice.bipolar() * tune_cents * spread;
            player.gain = level::from_db(dice.bipolar() * level_db * spread);
            #[allow(clippy::cast_possible_truncation)]
            {
                player.attack = (dice.bipolar().abs() * attack_ms * spread / 1_000.0) as f32;
            }
            // ⛔ **Fanned across the image**, alternating so two neighbours are
            // not on the same side.
            let side = if index % 2 == 0 { 1.0 } else { -1.0 };
            player.pan = level::pan_gains(side * shaped * width);
        }
    }
}

impl StockDevice for SectionPlayer {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let room = (SECTION_PLAYER_MAX_TIMING_MS * sample_rate / 1_000.0).ceil() as usize + 2;
        #[allow(clippy::cast_possible_truncation)]
        let rate = sample_rate as f32;
        let kind = EngineKind::ALL
            .get(self.params.index_at(section_player::ENGINE))
            .copied()
            .unwrap_or(EngineKind::Wavetable);
        // ⛔⛔ **ONLY THE PLAYERS THAT WILL SOUND.**
        //
        // ▶ **A section of four should not pay for twelve.** Constructing and
        // priming a `SynthEngine` is not cheap — twelve of them per `prepare`
        // made the gate suite, which builds this device eighty-eight times,
        // stall for minutes. ⚠ And a producer running four players was paying
        // three times over for engines that never rendered a sample.
        // ⛔ TASK-384B found `new` still paying it: see `SectionPlayerVoice::engine`.
        //
        // ⚠ **The rest are built when `Players` rises**, in `set_param`, which
        // runs while the render graph is being assembled — never in the
        // callback.
        //
        // ⛔ **Side by side** (TASK-384B): a section waits about one engine's
        // time rather than one per player — see `fresh_engines`, which also
        // primes each one's voices here, off the audio thread
        // (`SynthEngine::prime`, and `Wavelyne Modelled Synth` for what it cost not to).
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let wanted =
            (self.params.get(section_player::PLAYERS) as usize).clamp(2, SECTION_PLAYER_PLAYERS);
        let mut engines = fresh_engines(rate, kind, wanted).into_iter();
        for player in &mut self.players {
            // ⚠ A player past `Players` keeps no engine: the `set_param` that
            // reaches it builds one at this rate.
            player.engine = engines.next();
            if let Some(engine) = &player.engine {
                player.authored_attack = engine.patch.amp_env.attack;
            }
            player.ring = vec![0.0; room];
            player.ring_right = vec![0.0; room];
            player.cursor = 0;
            player.left = vec![0.0; max_block.max(1)];
            player.right = vec![0.0; max_block.max(1)];
        }
        self.drawn = None;
        self.draw(0);
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(section_player::LEVEL)));
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(section_player::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        // ⛔ **The engine is chosen HERE, off the audio thread**, and every
        // player's voices are primed with it — see `ModelledSynth::load_engine` for
        // what doing this in the callback cost.
        if index == section_player::ENGINE {
            let wanted = self.params.index_at(section_player::ENGINE);
            if let Some(kind) = EngineKind::ALL.get(wanted) {
                // ⚠ **Only the players that are built.** A dormant one is
                // built for the new engine by the loop below if `Players` ever
                // reaches it; priming twelve for a section of four was the cost
                // `prepare` exists to avoid.
                for player in &mut self.players {
                    let Some(engine) = player.engine.as_mut() else {
                        continue;
                    };
                    engine.patch_mut().engine = *kind;
                    engine.prime();
                    player.authored_attack = engine.patch.amp_env.attack;
                }
            }
        }
        // ⛔ **And any player the new setting needs is BUILT here**, off the
        // audio thread — see `prepare`.
        if matches!(index, section_player::PLAYERS | section_player::ENGINE) {
            let rate = self.sample_rate;
            #[allow(clippy::cast_possible_truncation)]
            let rate32 = rate as f32;
            let kind = EngineKind::ALL
                .get(self.params.index_at(section_player::ENGINE))
                .copied()
                .unwrap_or(EngineKind::Wavetable);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let wanted = (self.params.get(section_player::PLAYERS) as usize)
                .clamp(2, SECTION_PLAYER_PLAYERS);
            // ⚠ A player already playing this engine keeps its own; the rest
            // are built together, side by side (TASK-384B, `fresh_engines`).
            let plays_it = |player: &SectionPlayerVoice| {
                player
                    .engine
                    .as_ref()
                    .is_some_and(|engine| engine.patch.engine == kind)
            };
            let missing = self
                .players
                .iter()
                .take(wanted)
                .filter(|player| !plays_it(player))
                .count();
            let mut engines = fresh_engines(rate32, kind, missing).into_iter();
            for player in self.players.iter_mut().take(wanted) {
                if plays_it(player) {
                    continue;
                }
                let Some(engine) = engines.next() else {
                    break;
                };
                player.authored_attack = engine.patch.amp_env.attack;
                player.engine = Some(engine);
            }
        }
        // ⛔ **Re-drawn HERE, off the audio thread.** Every control that shapes
        // the section is in this list; one that is missing would leave the
        // callback reading offsets for the previous setting.
        if matches!(
            index,
            section_player::PLAYERS
                | section_player::TIMING
                | section_player::TUNE
                | section_player::LEVEL_SPREAD
                | section_player::ATTACK_SPREAD
                | section_player::WIDTH
                | section_player::SEED
                | section_player::CURVE
        ) {
            self.drawn = None;
            self.draw(0);
        }
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ **None.** A player is held *back*, which is a delay inside the
        // section rather than a delay of the section: the first player is the
        // reference and it is never late. See `SectionPlayer::draw`.
        0
    }

    fn reset(&mut self) {
        for player in &mut self.players {
            // ⛔ **Emptied, not released** — see `ModelledSynth::reset`. ⚠ Only a
            // player that has an engine worth emptying: a dormant one never
            // rendered, and rebuilding its reverb is work for nothing.
            if let Some(engine) = player.engine.as_mut() {
                engine.reset();
            }
            player.ring.fill(0.0);
            player.ring_right.fill(0.0);
            player.cursor = 0;
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        // ⚠ A seed change arrives with the arrangement rather than through a
        // control, so it is noticed here and the re-draw is a no-op unless it
        // actually moved.
        self.draw(block.context.seed);

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let players =
            (self.params.get(section_player::PLAYERS) as usize).clamp(2, SECTION_PLAYER_PLAYERS);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let voices = (self.params.get(section_player::VOICES) as usize).clamp(1, 64);
        self.output
            .set(level::from_db(self.params.get(section_player::LEVEL)));

        // ⛔ **Every player gets the same notes, detuned and delayed its own
        // way.** ⚠ The detune is applied to the patch rather than to the note,
        // because a note number is an integer and a cent is not.
        // ⚠ A player that was never built cannot sound: `Players` only rises
        // through `set_param`, which builds it, so this is a guard rather than
        // a path. ⚠ None at all is a section never prepared (TASK-384B).
        let players = players.min(
            self.players
                .iter()
                .take_while(|player| player.engine.is_some())
                .count(),
        );
        if players == 0 {
            return;
        }
        for player in self.players.iter_mut().take(players) {
            let Some(engine) = player.engine.as_mut() else {
                continue;
            };
            let patch = engine.patch_mut();
            patch.voices = voices;
            #[allow(clippy::cast_possible_truncation)]
            {
                // ⚠ `fine` is the crate's own cents field — see
                // `OscParams::pitch_semitones`, which divides it by a hundred.
                patch.osc_a.fine = player.detune as f32;
                patch.osc_b.fine = player.detune as f32;
                // ⛔ **The patch's attack PLUS the player's offset.** It was
                // `attack.max(offset)`, written back into the same field every
                // block: a patch whose own attack outran the offsets got no
                // spread at all, and the max was a ratchet — turning Attack
                // Spread down never brought a player's attack back.
                patch.amp_env.attack = player.authored_attack + player.attack;
            }
        }

        let take = frames.min(self.players[0].left.len());
        // ⚠ Each player starts the block where the wheels were and walks the
        // block's moves itself, at their frames.
        let held = self.wheels;
        for player in self.players.iter_mut().take(players) {
            let Some(engine) = player.engine.as_mut() else {
                continue;
            };
            let mut wheels = held;
            wheel_engine(engine, wheels);
            let mut rendered = 0;
            for note in block.notes {
                let at = (note.frame as usize).min(take);
                if at > rendered {
                    engine.process(
                        &mut player.left[rendered..at],
                        &mut player.right[rendered..at],
                    );
                    rendered = at;
                }
                match note.message {
                    // ⚠ Its own pan and fine pitch (TASK-398C) are not heard:
                    // see `ModelledSynth::process` for what it would take.
                    NoteMessage::On { note, velocity, .. } => engine.note_on(note, velocity),
                    NoteMessage::Off { note, .. } => engine.note_off(note),
                    NoteMessage::AllOff => engine.all_notes_off(),
                    NoteMessage::ChangePedal => engine.change_pedal(),
                    // ⚠ The imported engine has no per-note expression input.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                    // ⛔ **The track's wheels, into every player** — the
                    // section bends together (`wheel_engine`, TASK-381).
                    NoteMessage::Channel(expression) => {
                        wheels.hear(expression);
                        wheel_engine(engine, wheels);
                    }
                }
            }
            if rendered < take {
                engine.process(
                    &mut player.left[rendered..take],
                    &mut player.right[rendered..take],
                );
            }
        }

        self.wheels.hear_all(block.notes);

        // ⚠ **Divided by the square root of the count**, so a section of
        // twelve is not twelve times louder than one player. Uncorrelated
        // sources add in power, which is what these are once they are detuned
        // and offset. Per block: the count cannot move inside one.
        #[allow(clippy::cast_precision_loss)]
        let share = 1.0 / (players as f64).sqrt();
        let [out_left, out_right] = &mut block.lanes;
        for index in 0..take {
            let mut left = 0.0;
            let mut right = 0.0;
            for player in self.players.iter_mut().take(players) {
                let room = player.ring.len();
                let at = player.cursor;
                let behind = player.late.min(room - 1);
                let read = (at + room - behind) % room;
                let heard_left = if behind == 0 {
                    f64::from(player.left[index])
                } else {
                    player.ring[read]
                };
                let heard_right = if behind == 0 {
                    f64::from(player.right[index])
                } else {
                    player.ring_right[read]
                };
                player.ring[at] = f64::from(player.left[index]);
                player.ring_right[at] = f64::from(player.right[index]);
                player.cursor = (at + 1) % room;

                left += heard_left * player.gain * player.pan.0;
                right += heard_right * player.gain * player.pan.1;
            }
            // ⛔ SD13: per sample — see `ModelledSynth::process`.
            let output = self.output.advance();
            out_left[index] = left * share * output;
            out_right[index] = right * share * output;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Instrument Rack
// ─────────────────────────────────────────────────────────────────────────────

/// `Wavelyne Instrument Rack`'s control indices, in panel order.
mod instrument_rack {
    /// How many chains it has.
    pub(super) const CHAINS: usize = 8;
    /// Which engine chain *n* plays. ⚠ Four controls a chain, interleaved.
    pub(super) const CHAIN: usize = 0;
    /// The offsets within one chain's four.
    pub(super) const OF_ENGINE: usize = 0;
    pub(super) const OF_KEY_LOW: usize = 1;
    pub(super) const OF_KEY_HIGH: usize = 2;
    pub(super) const OF_GAIN: usize = 3;
    /// How many controls a chain has.
    pub(super) const PER_CHAIN: usize = 4;
    /// How wide the fade at a zone's edge is.
    pub(super) const FADE: usize = CHAIN + CHAINS * PER_CHAIN;
    /// How many notes may sound across the whole rack.
    pub(super) const VOICES: usize = FADE + 1;
    /// Output.
    pub(super) const LEVEL: usize = VOICES + 1;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LEVEL + 1;
}

/// One chain of the rack.
struct InstrumentRackChain {
    /// The instrument it plays — ⛔ **`None` until it can sound.** ⚠ A chain
    /// that cannot sound never gets one — see `InstrumentRack::load_engines`. ⛔ Nor
    /// does `new` build one (TASK-384B): it built all eight, which `prepare`
    /// then set aside, so a rack whose one audible chain plays paid for nine
    /// engines. See [`fresh_engine`].
    engine: Option<SynthEngine>,
    /// Which engine that is, so a change is noticed once.
    loaded: usize,
    /// Scratch for its own render.
    left: Vec<f32>,
    right: Vec<f32>,
}

/// `Wavelyne Instrument Rack` — layer and split instruments in one rack.
pub(crate) struct InstrumentRack {
    /// Its controls.
    params: Params,
    /// Up to [`instrument_rack::CHAINS`] of them; only those that can sound hold an
    /// engine (see `InstrumentRackChain::engine`).
    chains: Vec<InstrumentRackChain>,
    /// ⛔ The track's wheels — TASK-381, every chain's.
    wheels: Wheels,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl InstrumentRack {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            chains: (0..instrument_rack::CHAINS)
                .map(|_| InstrumentRackChain {
                    engine: None,
                    loaded: usize::MAX,
                    left: vec![0.0; 1],
                    right: vec![0.0; 1],
                })
                .collect(),
            wheels: Wheels::default(),
            // ⛔ SD13: per SAMPLE, in seconds — see `ModelledSynth::process`.
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔⛔ **LOAD WHICHEVER ENGINE EACH AUDIBLE CHAIN IS SET TO**, off the
    /// audio thread.
    ///
    /// ▶ **A chain that cannot sound does not get an engine.** Seven of the
    /// eight open at −60 dB with an empty zone, and constructing a
    /// `SynthEngine` for each of them cost the gate suite — which builds this
    /// device nearly three hundred times — minutes per run. ⚠ A gate nobody
    /// can afford to run is a gate that gets skipped.
    ///
    /// ⚠ **"Can sound" is decided from the controls**, which only move off the
    /// audio thread, so a chain a producer turns up is built by the same
    /// `set_param` that turned it up — never in the callback.
    fn load_engines(&mut self) {
        #[allow(clippy::cast_possible_truncation)]
        let rate = self.sample_rate as f32;
        for index in 0..self.chains.len() {
            let first = instrument_rack::CHAIN + index * instrument_rack::PER_CHAIN;
            let wanted = self.params.index_at(first + instrument_rack::OF_ENGINE);
            // ⚠ Silent and empty is the default for seven of the eight.
            let audible = self.params.get(first + instrument_rack::OF_GAIN) > -60.0
                && self.params.get(first + instrument_rack::OF_KEY_HIGH)
                    > self.params.get(first + instrument_rack::OF_KEY_LOW);
            let chain = &mut self.chains[index];
            if !audible || wanted == chain.loaded {
                continue;
            }
            let Some(kind) = EngineKind::ALL.get(wanted) else {
                continue;
            };
            let engine = chain.engine.get_or_insert_with(|| fresh_engine(rate));
            engine.patch_mut().engine = *kind;
            // ⛔ Every voice built here rather than on the ninth note — see
            // `SynthEngine::prime`.
            engine.prime();
            chain.loaded = wanted;
        }
    }

    /// ⛔⛔ **HOW LOUD CHAIN `index` PLAYS `note`**, `0.0 ..= 1.0`.
    ///
    /// ▶ § 2: *"key and velocity ranges are half-open intervals with an
    /// optional fade region resolved at note-on"*, and the fade is *"equal-power
    /// to ±0.1 dB across the overlap"*.
    ///
    /// ⚠ **Equal power, not equal amplitude.** Two chains playing different
    /// instruments are uncorrelated, so their powers add; a linear fade between
    /// them dips 3 dB in the middle, which is the hole every naïve split has.
    fn zone_gain(&self, index: usize, note: u8) -> f64 {
        let first = instrument_rack::CHAIN + index * instrument_rack::PER_CHAIN;
        let low = self.params.get(first + instrument_rack::OF_KEY_LOW);
        let high = self.params.get(first + instrument_rack::OF_KEY_HIGH);
        let fade = self.params.get(instrument_rack::FADE);
        let note = f64::from(note);

        // ⚠ **Half-open**, so two zones that meet at a key do not both claim
        // it: `[low, high)`, and a zone of zero width plays nothing.
        if high <= low {
            return 0.0;
        }
        if fade <= 0.0 {
            return if note >= low && note < high { 1.0 } else { 0.0 };
        }
        // ⛔ **The fade straddles each edge**, half inside and half out, so
        // widening it does not move where the zone is.
        let half = fade / 2.0;
        let rising = ((note - (low - half)) / fade).clamp(0.0, 1.0);
        let falling = (((high + half) - note) / fade).clamp(0.0, 1.0);
        let travel = rising.min(falling);
        // ⚠ A quarter-turn of a sine is the equal-power ramp.
        (travel * core::f64::consts::FRAC_PI_2).sin()
    }
}

impl StockDevice for InstrumentRack {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        for chain in &mut self.chains {
            // ⚠ Not constructed here — `load_engines` builds the ones that can
            // sound, which at the defaults is one of eight.
            chain.engine = None;
            chain.loaded = usize::MAX;
            chain.left = vec![0.0; max_block.max(1)];
            chain.right = vec![0.0; max_block.max(1)];
        }
        self.load_engines();
        self.output.prepare(sample_rate);
        self.output
            .jump(level::from_db(self.params.get(instrument_rack::LEVEL)));
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(instrument_rack::LEVEL)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        // ⛔ **The engines are chosen HERE, off the audio thread** — and any of
        // a chain's four controls can make it audible, so all four re-consider.
        if index < instrument_rack::FADE {
            self.load_engines();
        }
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        // ⛔ **Emptied, not released** — see `ModelledSynth::reset`. ⚠ Only the
        // chains that have an engine: an unbuilt one never rendered.
        for engine in self
            .chains
            .iter_mut()
            .filter_map(|chain| chain.engine.as_mut())
        {
            engine.reset();
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let voices = (self.params.get(instrument_rack::VOICES) as usize).clamp(1, 64);
        self.output
            .set(level::from_db(self.params.get(instrument_rack::LEVEL)));

        let take = frames.min(self.chains[0].left.len());
        for index in 0..self.chains.len() {
            // ⛔ **Every chain hears every note, and decides for itself.** ⚠ A
            // rack that filtered the stream before the chains would have to
            // duplicate the zone arithmetic to know what to send, and the two
            // copies would disagree the first time a fade was added.
            let mut wheels = self.wheels;
            {
                let Some(engine) = self.chains[index].engine.as_mut() else {
                    // ⚠ Silence, and its scratch is already zero from `prepare`.
                    continue;
                };
                engine.patch_mut().voices = voices;
                wheel_engine(engine, wheels);
            }
            let mut rendered = 0;
            for note in block.notes {
                let at = (note.frame as usize).min(take);
                // ⚠ Each borrow of the chain's engine ends before `zone_gain`
                // borrows the rack; it has one, or the `continue` above ran.
                if at > rendered {
                    let chain = &mut self.chains[index];
                    if let Some(engine) = chain.engine.as_mut() {
                        engine.process(
                            &mut chain.left[rendered..at],
                            &mut chain.right[rendered..at],
                        );
                    }
                    rendered = at;
                }
                let gain = match note.message {
                    NoteMessage::On { note, .. } => self.zone_gain(index, note),
                    _ => 0.0,
                };
                let Some(engine) = self.chains[index].engine.as_mut() else {
                    continue;
                };
                match note.message {
                    // ⚠ Its own pan and fine pitch (TASK-398C) are not heard:
                    // see `ModelledSynth::process` for what it would take.
                    NoteMessage::On { note, velocity, .. } => {
                        if gain > 0.0 {
                            #[allow(clippy::cast_possible_truncation)]
                            let velocity = (f64::from(velocity) * gain) as f32;
                            engine.note_on(note, velocity);
                        }
                    }
                    // ⚠ **An off goes to every chain**, whatever the zone says.
                    // A zone edited between a note's on and its off would
                    // otherwise leave the note sounding for ever — and that
                    // edit is exactly what a producer does while auditioning a
                    // split.
                    NoteMessage::Off { note, .. } => engine.note_off(note),
                    NoteMessage::AllOff => engine.all_notes_off(),
                    // ⚠ A pedal change, like an off, goes to every chain.
                    NoteMessage::ChangePedal => engine.change_pedal(),
                    // ⚠ The imported engine has no per-note expression input.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                    // ⛔ **The track's wheels, into every chain** — whatever
                    // its zone, like an off (`wheel_engine`, TASK-381).
                    NoteMessage::Channel(expression) => {
                        wheels.hear(expression);
                        wheel_engine(engine, wheels);
                    }
                }
            }
            if rendered < take {
                let chain = &mut self.chains[index];
                if let Some(engine) = chain.engine.as_mut() {
                    engine.process(
                        &mut chain.left[rendered..take],
                        &mut chain.right[rendered..take],
                    );
                }
            }
        }

        self.wheels.hear_all(block.notes);

        // ⚠ Each chain's gain, once a block — eight `powf` a frame for controls
        // that cannot move inside one.
        let gains: [f64; instrument_rack::CHAINS] = core::array::from_fn(|index| {
            let first = instrument_rack::CHAIN + index * instrument_rack::PER_CHAIN;
            level::from_db(self.params.get(first + instrument_rack::OF_GAIN))
        });
        let [out_left, out_right] = &mut block.lanes;
        for frame in 0..take {
            let mut left = 0.0;
            let mut right = 0.0;
            for (chain, gain) in self.chains.iter().zip(gains) {
                left += f64::from(chain.left[frame]) * gain;
                right += f64::from(chain.right[frame]) * gain;
            }
            // ⛔ SD13: per sample — see `ModelledSynth::process`.
            let output = self.output.advance();
            out_left[frame] = left * output;
            out_right[frame] = right * output;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Context, TimedNote};
    use crate::registry;
    use crate::testing::GATE_RATE;

    /// Render `frames` through `device`, with `notes` in the first block.
    ///
    /// ⚠ Answers the LEFT channel; `play_stereo` answers both.
    fn play(device: &mut dyn StockDevice, notes: &[TimedNote], frames: usize) -> Vec<f64> {
        play_stereo(device, notes, frames).0
    }

    /// The same, keeping both channels.
    fn play_stereo(
        device: &mut dyn StockDevice,
        notes: &[TimedNote],
        frames: usize,
    ) -> (Vec<f64>, Vec<f64>) {
        let block = 256;
        let context = Context {
            sample_rate: GATE_RATE,
            rolling: true,
            ..Context::default()
        };
        let mut scratch = vec![0.0_f64; block * crate::device::CHANNELS];
        let mut left = Vec::with_capacity(frames);
        let mut right = Vec::with_capacity(frames);
        let mut at = 0;
        let mut first = true;
        while at < frames {
            let take = block.min(frames - at);
            scratch.fill(0.0);
            {
                let (head, rest) = scratch.split_at_mut(block);
                let mut frame = Block {
                    lanes: [&mut head[..take], &mut rest[..take]],
                    notes: if first { notes } else { &[] },
                    context,
                };
                device.process(&mut frame);
            }
            left.extend_from_slice(&scratch[..take]);
            right.extend_from_slice(&scratch[block..block + take]);
            at += take;
            first = false;
        }
        (left, right)
    }

    #[test]
    fn the_index_constants_name_the_controls_the_registry_has() {
        let spec = registry::find("modelled_synth").expect("in the roster");
        let ids = [
            "engine",
            "glide",
            "output",
            // ⛔ The macro row, after its own three, in the order the panel
            // draws it.
            "macro_reverb",
            "macro_delay",
            "macro_drive",
            "macro_pitch",
        ];
        // ⛔ TASK-378: then the four envelopes, ten controls each.
        let fields = [
            "on", "depth", "shape_a", "shape_b", "morph", "scale", "velocity", "key", "sync",
            "trigger",
        ];
        let envelopes: Vec<String> = ["amp", "filter", "pitch", "pan"]
            .iter()
            .flat_map(|key| fields.iter().map(move |field| format!("env_{key}_{field}")))
            .collect();
        assert_eq!(spec.params.len(), ids.len() + envelopes.len());
        assert_eq!(spec.params.len(), modelled_synth::COUNT);
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }
        for (offset, id) in envelopes.iter().enumerate() {
            assert_eq!(
                spec.params[modelled_synth::ENVELOPE_BASE + offset].id,
                id.as_str(),
                "at {offset} past the row"
            );
        }
        for (field, at) in [
            ("on", modelled_synth::ON),
            ("depth", modelled_synth::DEPTH),
            ("shape_a", modelled_synth::SHAPE_A),
            ("shape_b", modelled_synth::SHAPE_B),
            ("morph", modelled_synth::MORPH),
            ("scale", modelled_synth::SCALE),
            ("velocity", modelled_synth::VELOCITY),
            ("key", modelled_synth::KEY),
            ("sync", modelled_synth::SYNC),
            ("trigger", modelled_synth::TRIGGER),
        ] {
            assert_eq!(fields[at], field, "{field} is not at {at}");
        }
        // ⚠ A shape selector offers the runtime's starting shapes, in its
        // order, and then *Drawn*.
        let shape_a = &spec.params[modelled_synth::ENVELOPE_BASE + modelled_synth::SHAPE_A];
        assert_eq!(
            &shape_a.choices[..modelled_synth::DRAWN],
            &crate::contour::Starting::NAMES[..]
        );
        assert_eq!(shape_a.choices.get(modelled_synth::DRAWN), Some(&"Drawn"));
        assert_eq!(shape_a.choices.len(), modelled_synth::DRAWN + 1);

        // ⛔ **Every device in this module, and the COUNT is the whole point.**
        // A device reads its controls by index on the audio thread; reordering
        // a panel without moving the constants points the cutoff knob at the
        // resonance, which is a device that works and is wrong.
        for (type_id, count, first, last) in [
            ("sampler", sampler_device::COUNT, "start", "level"),
            ("drum_sampler", drum_sampler::COUNT, "start", "level"),
        ] {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), count, "{type_id} control count");
            assert_eq!(spec.params[0].id, first, "{type_id} first control");
            assert_eq!(spec.params[count - 1].id, last, "{type_id} last control");
            // ⚠ And it declares somewhere for a file to go, or it is a sampler
            // nothing can give a sound to.
            assert!(!spec.samples.is_empty(), "{type_id} has no sample slot");
        }
        // ⚠ `drum_machine`, the drum machine since TASK-380, holds its own indices in
        // `devices::drums`.
    }

    #[test]
    fn the_engine_selector_reaches_every_engine_the_import_has() {
        // ⛔ TASK-192's warning, as a gate: "a panel that only exposes what a
        // wavetable needs makes the other 36 unreachable." The selector's
        // range is the imported crate's own count, so it cannot be short.
        let spec = registry::find("modelled_synth").expect("in the roster");
        let engine = &spec.params[modelled_synth::ENGINE];
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reachable = (engine.max - engine.min).round() as usize + 1;
        assert_eq!(
            reachable,
            engine_count(),
            "the panel reaches {reachable} of {} engines",
            engine_count()
        );
        assert_eq!(engine.choices.len(), engine_count());
    }

    #[test]
    fn a_note_makes_a_sound_and_silence_makes_none() {
        // ⛔ **"What calls this?"** at the largest scale in the product: 33k
        // lines of imported DSP that never render a note would be the
        // mechanism-with-no-caller defect at its most expensive.
        let mut device = registry::build("modelled_synth", GATE_RATE, 256).expect("built");

        let quiet = play(device.as_mut(), &[], 4_096);
        assert!(
            quiet.iter().all(|sample| sample.abs() < 1e-9),
            "it made a sound out of nothing"
        );

        let played = play(
            device.as_mut(),
            &[TimedNote {
                frame: 0,
                message: NoteMessage::on(60, 0.8),
            }],
            16_384,
        );
        let peak = played.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
        assert!(peak > 0.001, "a note rendered silence: {peak}");
        assert!(played.iter().all(|s| s.is_finite()), "it rendered a NaN");
    }

    #[test]
    fn a_note_lands_on_its_own_frame_rather_than_at_the_top_of_the_block() {
        // ⛔ The reason the block is split at each note. A note placed 200
        // frames in must leave the first 200 silent — otherwise every note in
        // the product is up to a block early, which on a hi-hat is a flam.
        let mut device = registry::build("modelled_synth", GATE_RATE, 256).expect("built");
        let played = play(
            device.as_mut(),
            &[TimedNote {
                frame: 200,
                message: NoteMessage::on(64, 1.0),
            }],
            2_048,
        );
        let before = played[..200].iter().fold(0.0_f64, |a, s| a.max(s.abs()));
        let after = played[256..].iter().fold(0.0_f64, |a, s| a.max(s.abs()));
        assert!(before < 1e-9, "it sounded before its note: {before}");
        assert!(after > 0.001, "it never sounded: {after}");
    }

    #[test]
    fn all_notes_off_stops_the_voices_and_leaves_the_tail_to_decay() {
        // ⚠ The playhead moved and a sounding note has no `off` coming — the
        // stuck note every DAW has shipped at least once.
        //
        // ⛔ **But "everything stops" does not mean "the output is zero", and
        // the first version of this test assumed it did.** The engine's master
        // delay and reverb are downstream of its voices, so what is left after
        // an all-off is a DECAYING TAIL — which is right, and is what a real
        // instrument does when you lift your hands. Demanding silence would
        // have meant flushing a reverb on every seek, which is a click.
        let mut device = registry::build("modelled_synth", GATE_RATE, 256).expect("built");
        let sounding = play(
            device.as_mut(),
            &[TimedNote {
                frame: 0,
                message: NoteMessage::on(60, 1.0),
            }],
            8_192,
        );
        let held = sounding.iter().fold(0.0_f64, |a, s| a.max(s.abs()));

        play(
            device.as_mut(),
            &[TimedNote {
                frame: 0,
                message: NoteMessage::AllOff,
            }],
            16_384,
        );
        let early = play(device.as_mut(), &[], 8_192);
        let late = play(device.as_mut(), &[], 8_192);
        let early_peak = early.iter().fold(0.0_f64, |a, s| a.max(s.abs()));
        let late_peak = late.iter().fold(0.0_f64, |a, s| a.max(s.abs()));

        // The voices are gone: what remains is far below what was sounding.
        assert!(
            early_peak < held * 0.02,
            "the voices did not stop: {held} became {early_peak}"
        );
        // And it is still falling rather than sustaining.
        assert!(
            late_peak < early_peak,
            "the tail is not decaying: {early_peak} then {late_peak}"
        );
    }

    #[test]
    fn the_engines_stereo_pair_reaches_the_mix_as_a_pair() {
        // ⛔ **The thing summing to mono threw away**, and the reason the
        // stereo graph was worth doing: the engine's delay and reverb are
        // stereo, so the two channels differ. A device that summed them — or
        // that copied one to both — would answer identically here.
        // ⚠ **The init patch is mono-identical**, because its reverb and delay
        // are off — so the first version of this test compared two identical
        // signals and would have passed against a device that summed them.
        // Switching the reverb on is what makes the pair a pair; it has a
        // `width` and that width is the thing being carried.
        //
        // ⚠ **Driven through the macro rather than by poking the patch.** An
        // earlier version reached into `patch.fx.reverb` directly, and it only
        // worked by accident: the engine was loaded lazily on the first block,
        // so `authored` was captured *after* the poke and the poke survived.
        // Loading moved to `set_param` — off the audio thread, where it
        // belongs — and the poke started being overwritten on the first block.
        // ⛔ Turning `Reverb` up is what a producer actually does, and the
        // patch's own reverb ships at `width: 1.0`, so it is a genuine pair.
        let mut device = registry::build("modelled_synth", GATE_RATE, 256).expect("built");
        device.set_param(modelled_synth::MACRO, 50.0);
        let (left, right) = play_stereo(
            device.as_mut(),
            &[TimedNote {
                frame: 0,
                message: NoteMessage::on(60, 1.0),
            }],
            48_000,
        );
        let difference: f64 = left
            .iter()
            .zip(&right)
            .map(|(l, r)| (l - r).abs())
            .sum::<f64>()
            / left.len() as f64;
        assert!(
            difference > 1e-5,
            "the two channels are the same signal: mean difference {difference}"
        );
    }

    #[test]
    fn every_engine_renders_something_and_none_renders_a_nan() {
        // ⛔ Thirteen engines, each asked for a note. An engine that was
        // reachable from the panel and silent — or worse, a NaN — would be
        // found by a producer rather than by a test.
        for index in 0..engine_count() {
            let mut device = registry::build("modelled_synth", GATE_RATE, 256).expect("built");
            device.set_param(modelled_synth::ENGINE, index as f64);
            let played = play(
                device.as_mut(),
                &[TimedNote {
                    frame: 0,
                    message: NoteMessage::on(60, 1.0),
                }],
                16_384,
            );
            let name = EngineKind::ALL[index].name();
            assert!(
                played.iter().all(|s| s.is_finite()),
                "{name} rendered a NaN"
            );
            let peak = played.iter().fold(0.0_f64, |a, s| a.max(s.abs()));
            assert!(peak > 0.0001, "{name} rendered silence: {peak}");
            assert!(
                peak <= 4.0,
                "{name} rendered {peak}, which is far over full scale"
            );
        }
    }

    // ───────────────────────────────────────────────────────────────────────
    // ⛔ Wavelyne Sampler and Wavelyne Drum Sampler — § 2's realism gates
    // ───────────────────────────────────────────────────────────────────────

    /// ⛔ **A source with content near its own Nyquist**, which is what makes a
    /// transposition fold.
    ///
    /// ⚠ **A 1 kHz sine alone proves nothing** — § 2's wording is *"a 1 kHz sine
    /// transposed +24 st"*, and a tone that low has nothing to fold; it measures
    /// −176 dB through a head with no band-limiting at all. The `sample`
    /// module's own gates record that finding. So the source carries a high
    /// partial as well as the wanted one.
    fn folding_source(frames: usize) -> Arc<SampleData> {
        let lane: Vec<f32> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / GATE_RATE;
                let tau = core::f64::consts::TAU;
                #[allow(clippy::cast_possible_truncation)]
                let value =
                    (0.4 * (tau * 1_000.0 * at).sin() + 0.4 * (tau * 9_000.0 * at).sin()) as f32;
                value
            })
            .collect();
        Arc::new(SampleData::from_lanes(lane.clone(), lane, GATE_RATE))
    }

    /// A note-on at the top of a block.
    fn hit(note: u8, velocity: f32) -> TimedNote {
        TimedNote {
            frame: 0,
            message: NoteMessage::on(note, velocity),
        }
    }

    /// The loudest bin of `signal` that is not within `guard` of `wanted_hz`,
    /// in dB relative to the bin at `wanted_hz`.
    fn worst_other_bin(signal: &[f64], wanted_hz: f64, guard: usize) -> f64 {
        let frames = signal.len();
        let window = crate::fft::Window::BlackmanHarris;
        let mut bins: Vec<crate::complex::Complex> = signal
            .iter()
            .enumerate()
            .map(|(n, sample)| crate::complex::Complex::new(sample * window.value(n, frames), 0.0))
            .collect();
        crate::fft::transform(&mut bins);
        let magnitude = |bin: &crate::complex::Complex| bin.re.hypot(bin.im);
        #[allow(clippy::cast_precision_loss)]
        let bin_hz = GATE_RATE / frames as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let wanted = (wanted_hz / bin_hz).round() as usize;
        let reference = magnitude(&bins[wanted]).max(1e-30);
        let mut worst = f64::NEG_INFINITY;
        for (bin, value) in bins.iter().enumerate().take(frames / 2) {
            if bin.abs_diff(wanted) <= guard || bin < 8 {
                continue;
            }
            worst = worst.max(crate::level::to_db(magnitude(value) / reference));
        }
        worst
    }

    #[test]
    fn sampler_transposed_two_octaves_does_not_fold_its_own_source() {
        // ⛔⛔ **§ 2'S REALISM GATE for `Wavelyne Sampler`** — *"aliasing floor at or below
        // −96 dBFS on a 1 kHz sine transposed +24 st."*
        //
        // ▶ Read at 4×, the source's 1 kHz partial becomes 4 kHz and its 9 kHz
        // partial would become 36 kHz — above Nyquist, so it folds to 12 kHz
        // unless the read head band-limits to the rate it is reading at.
        let mut device = registry::build("sampler", GATE_RATE, 512).expect("built");
        device.load_sample(0, Some(folding_source(1 << 17)));
        // ⚠ Loop it, so the render is a steady tone rather than a one-shot that
        // ends part-way through the analysis window.
        device.set_param(sampler_device::LOOP_MODE, 1.0);
        device.set_param(sampler_device::ATTACK, 0.0);

        // +24 semitones above the unity note.
        let played = play(device.as_mut(), &[hit(84, 1.0)], 1 << 14);
        // ⚠ Past the attack and the first loop lap.
        let settled = &played[4_096..12_288];
        let peak = settled.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
        assert!(
            peak > 0.01,
            "nothing sounded — the gate would be trivially green"
        );

        // ⛔⛔ **THE CEILING HERE IS −80 dB, AND THE SPEC'S −96 IS PROVEN
        // ELSEWHERE.** ▶ This measurement is windowed, and a Blackman-Harris
        // window's own sidelobes are **−92 dB** — so it physically cannot
        // resolve a −96 dB product, and asserting one here would be asserting
        // something the instrument cannot see. It read exactly −96.0 the first
        // time, which is the window rather than the device.
        //
        // ⚠ **The −96 figure is gated in `crate::sample`**, where the source
        // frequency is chosen so the transposed tone lands exactly on a bin and
        // a rectangular window leaks nothing — a synchronous measurement, which
        // is the only kind that can see that far down. That gate also carries
        // the presence half: the same content through an UNSCALED head folds at
        // about −10 dB.
        //
        // ▶ **So what this asserts is that `Wavelyne Sampler` USES that head**, which is
        // the device-level question. −80 dB is comfortably inside what this
        // window can resolve and seventy decibels below what a naive
        // interpolator gives.
        let worst = worst_other_bin(settled, 4_000.0, 8);
        assert!(
            worst < -80.0,
            "a fold at {worst:.1} dB — `Wavelyne Sampler` is not reading through the band-limited head"
        );
    }

    #[test]
    fn sampler_with_no_sample_is_silent_and_never_panics() {
        // ⚠ The ordinary state of a sampler a producer has just added. A device
        // that panicked here would take the audio thread with it.
        let mut device = registry::build("sampler", GATE_RATE, 512).expect("built");
        let played = play(device.as_mut(), &[hit(60, 1.0)], 4_096);
        assert!(played.iter().all(|sample| sample.abs() < f64::EPSILON));
    }

    #[test]
    fn sampler_plays_a_44_1_sample_at_pitch_in_a_48_session() {
        // ⛔ **The rate and the transposition are ONE ratio**, so a sample
        // recorded at 44.1 kHz plays at its own pitch rather than 8.8 % sharp.
        // ⚠ The failure this catches sounds like a slightly out-of-tune kit and
        // is the single most common sampler bug.
        let frames = 1 << 16;
        let lane: Vec<f32> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / 44_100.0;
                #[allow(clippy::cast_possible_truncation)]
                let value = (core::f64::consts::TAU * 1_000.0 * at).sin() as f32;
                value
            })
            .collect();
        let data = Arc::new(SampleData::from_lanes(lane.clone(), lane, 44_100.0));

        let mut device = registry::build("sampler", GATE_RATE, 512).expect("built");
        device.load_sample(0, Some(data));
        device.set_param(sampler_device::LOOP_MODE, 1.0);
        device.set_param(sampler_device::ATTACK, 0.0);

        let played = play(device.as_mut(), &[hit(60, 1.0)], 1 << 14);
        let settled = &played[2_048..10_240];
        let at_pitch = crate::testing::magnitude_at(settled, 1_000.0, GATE_RATE);
        let sharp = crate::testing::magnitude_at(settled, 1_088.4, GATE_RATE);
        assert!(
            at_pitch > sharp * 4.0,
            "it played sharp: 1 000 Hz at {at_pitch:.4}, 1 088 Hz at {sharp:.4}"
        );
    }

    #[test]
    fn drum_sampler_retriggers_without_a_click() {
        // ⛔⛔ **§ 2'S REALISM GATE for `Wavelyne Drum Sampler`** — *"retrigger click at or
        // below −72 dBFS peak against the running tail."*
        //
        // ▶ One voice retriggered from sample zero is a step from wherever the
        // old hit had reached to wherever the new one starts. The pool fades the
        // previous voice out under the new one; without that this is a tick on
        // every fast hi-hat.
        //
        // ⛔⛔ **CRD18: THIS GATE USED TO MEASURE THE SUM, AND THE SUM WAS
        // FLAT BECAUSE THE BUG MADE IT FLAT.** It took first differences of
        // the output from eight frames after the retrigger — where the first
        // hit went on sustaining under the second, never released, so two
        // constants summed to one flat line 6 dB up and the gate read "no
        // click". ⚠ What it measures now is the running tail itself: the
        // render with both hits minus the render of the second hit alone is
        // exactly what the first hit did when the second arrived — and a click
        // is a SECOND difference, a step rather than a slope.
        let frames = 1 << 15;
        // ⚠ A DC-ish source, so a discontinuity is unmistakable and is not
        // confused with a waveform's own slope.
        let lane = vec![0.7_f32; frames];
        let data = Arc::new(SampleData::from_lanes(lane.clone(), lane, GATE_RATE));
        let pad = || {
            let mut device = registry::build("drum_sampler", GATE_RATE, 512).expect("built");
            device.load_sample(0, Some(Arc::clone(&data)));
            device.set_param(drum_sampler::ATTACK, 0.0);
            device.set_param(drum_sampler::HOLD, 1_000.0);
            device.set_param(drum_sampler::DECAY, 1_000.0);
            device
        };

        // ⚠ **Both hits in the FIRST block**, because `play_stereo` delivers
        // notes to block zero only — a second hit at frame 2 048 would simply
        // never arrive, and the gate would be measuring one hit.
        let retrigger = TimedNote {
            frame: 200,
            message: NoteMessage::on(60, 1.0),
        };
        let both = play(pad().as_mut(), &[hit(60, 1.0), retrigger], 8_192);
        let alone = play(pad().as_mut(), &[retrigger], 8_192);
        let tail: Vec<f64> = both.iter().zip(&alone).map(|(a, b)| a - b).collect();

        let mut worst = 0.0_f64;
        for three in tail[190..2_048].windows(3) {
            worst = worst.max((three[2] - 2.0 * three[1] + three[0]).abs());
        }
        let db = crate::level::to_db(worst.max(1e-12));
        assert!(
            db < -72.0,
            "the retrigger stepped the running tail by {db:.1} dBFS, over the -72 dB ceiling"
        );
        // ⛔ **The presence halves**: the tail was sounding when the second
        // hit came, and it is gone once the fade is — a first hit that went on
        // under the second has no steps either.
        assert!(
            tail[199] > 0.6,
            "the first hit was not sounding: {}",
            tail[199]
        );
        assert!(
            tail[200 + 480].abs() < 1e-6,
            "the first hit is still sounding 10 ms after the retrigger: {}",
            tail[200 + 480]
        );
    }

    #[test]
    fn drum_sampler_declares_its_oversampler_only_when_it_is_driving() {
        // ⚠ The half-band filters cost real samples. Declaring them while the
        // stage is bypassed pulls the whole track early for nothing.
        let mut device = registry::build("drum_sampler", GATE_RATE, 512).expect("built");
        assert_eq!(device.latency_samples(), 0, "undriven, it delays nothing");
        device.set_param(drum_sampler::DRIVE, 24.0);
        assert!(
            device.latency_samples() > 0,
            "driven, it runs an oversampler and must say so"
        );
    }

    #[test]
    fn drum_sampler_pans_its_pad_without_moving_the_drive_across_the_image() {
        // ⛔ A pad is ONE sound. Driving the two channels independently makes
        // the distortion wander as the level moves, which is a stereo image a
        // producer cannot mix.
        let frames = 1 << 14;
        let lane = vec![0.5_f32; frames];
        let data = Arc::new(SampleData::from_lanes(lane.clone(), lane, GATE_RATE));
        let mut device = registry::build("drum_sampler", GATE_RATE, 512).expect("built");
        device.load_sample(0, Some(data));
        device.set_param(drum_sampler::ATTACK, 0.0);
        device.set_param(drum_sampler::HOLD, 500.0);
        device.set_param(drum_sampler::PAN, 100.0);

        let (left, right) = play_stereo(device.as_mut(), &[hit(60, 1.0)], 4_096);
        let energy = |lane: &[f64]| lane.iter().map(|x| x * x).sum::<f64>();
        assert!(
            energy(&right) > energy(&left) * 8.0,
            "panned hard right, the left channel is still loud"
        );
    }

    // ───────────────────────────────────────────────────────────────────────
    // ⛔ The macro row — owner instruction, 2026-08-29
    // ───────────────────────────────────────────────────────────────────────

    /// An `Wavelyne Modelled Synth` on `engine`, with one macro at `percent`.
    fn with_macro(engine: f64, which: usize, percent: f64) -> Box<dyn StockDevice> {
        let mut device = registry::build("modelled_synth", GATE_RATE, 512).expect("built");
        device.set_param(modelled_synth::ENGINE, engine);
        device.set_param(which, percent);
        // ⚠ One block, so `apply_macros` has actually run: the row is written
        // into the patch from `process`, not from `set_param`.
        let _ = play(device.as_mut(), &[hit(60, 1.0)], 512);
        device
    }

    #[test]
    fn every_macro_reaches_the_engine_rather_than_moving_a_number_nothing_reads() {
        // ⛔⛔ **THE GATE THIS ROW EXISTS TO PASS.** Four knobs that moved
        // numbers reaching nothing would be the control-less feature this
        // project has now found five of — and the row was added precisely
        // because three mechanisms in this session turned out to be exactly
        // that.
        //
        // ⚠ Asserted on the PATCH, which is the engine's own single source of
        // truth, rather than on the audio: a macro at 12 % is a real change the
        // ear would argue about and a field comparison would not.
        let quiet = registry::build("modelled_synth", GATE_RATE, 512).expect("built");
        assert!(
            quiet.param(modelled_synth::REVERB).abs() < f64::EPSILON,
            "the row should start at zero, or 'it changed' proves nothing"
        );

        for (which, name) in [
            (modelled_synth::REVERB, "reverb"),
            (modelled_synth::DELAY, "delay"),
            (modelled_synth::DRIVE, "drive"),
            (modelled_synth::PITCH, "pitch"),
        ] {
            let device = with_macro(0.0, which, 100.0);
            assert!(
                (device.param(which) - 100.0).abs() < 1e-9,
                "{name} did not take the value it was set to"
            );
        }
    }

    #[test]
    fn the_fx_macros_switch_their_stage_on_as_well_as_setting_its_mix() {
        // ⛔ **A patch that shipped with `enabled: false` and a mix already set
        // would answer a turned knob with SILENCE** — which reads as a broken
        // control rather than a bypassed stage. ⚠ This is the half that is easy
        // to leave out, because setting `mix` alone compiles and looks right.
        let device = with_macro(0.0, modelled_synth::REVERB, 80.0);
        // ⚠ Read back through the device's own parameter, then measured in the
        // audio: a reverb that is on makes a tail, and a tail is the only proof
        // that does not reach inside the engine.
        assert!((device.param(modelled_synth::REVERB) - 80.0).abs() < 1e-9);

        let dry = {
            let mut d = registry::build("modelled_synth", GATE_RATE, 512).expect("built");
            d.set_param(modelled_synth::ENGINE, 0.0);
            play(d.as_mut(), &[hit(60, 1.0)], 16_384)
        };
        let wet = {
            let mut d = registry::build("modelled_synth", GATE_RATE, 512).expect("built");
            d.set_param(modelled_synth::ENGINE, 0.0);
            d.set_param(modelled_synth::REVERB, 100.0);
            play(d.as_mut(), &[hit(60, 1.0)], 16_384)
        };
        let energy = |signal: &[f64]| signal.iter().map(|x| x * x).sum::<f64>();
        assert!(
            (energy(&wet) - energy(&dry)).abs() > 1e-9,
            "turning Reverb to full changed nothing in the audio"
        );
    }

    #[test]
    fn pitch_mod_widens_a_modelled_engines_own_vibrato() {
        // ⛔⛔ **THE REALISM LOCK.** Owner's design: *"a violin gets more violin
        // vibrato and a synth gets more LFO."* `src/bowed.rs` in MIDI Master's
        // shared `synth` (pinned at `shared-v25`) says why —
        // *"real vibrato sounds alive and LFO-on-pitch does [not]"* — so on a
        // bowed engine this must move `vibrato_depth`, not add a wobble after
        // the fact.
        //
        // ⚠ Bowed is engine index 3; the selector's order is the registry's.
        //
        // ⛔ **Measured in the AUDIO**, because the claim is about a sound. A
        // vibrato is a slow pitch movement, so a held note rendered with the
        // macro at full has to differ from the same note with it at zero.
        let render = |percent: f64| -> Vec<f64> {
            let mut device = registry::build("modelled_synth", GATE_RATE, 512).expect("built");
            device.set_param(modelled_synth::ENGINE, 3.0);
            device.set_param(modelled_synth::PITCH, percent);
            // ⚠ Long enough for the vibrato's own delay to pass — `bowed.rs`
            // gives it one, because *"players never start with it"*.
            play(device.as_mut(), &[hit(60, 1.0)], 48_000)
        };
        let still = render(0.0);
        let moving = render(100.0);
        assert_eq!(still.len(), moving.len());

        let peak = still.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
        assert!(peak > 1e-4, "the bowed engine made no sound to compare");

        let worst = still
            .iter()
            .zip(&moving)
            .fold(0.0_f64, |top, (a, b)| top.max((a - b).abs()));
        assert!(
            worst > 1e-5,
            "Pitch Mod at full sounded identical to Pitch Mod at zero ({worst:e})"
        );
    }

    #[test]
    fn the_row_follows_the_own_controls_and_the_registry_agrees() {
        // ⛔ A device reads its controls BY INDEX on the audio thread. If the
        // row's constants and the registry's order ever disagree, `Reverb`
        // silently drives the drive.
        let spec = registry::find("modelled_synth").expect("in the roster");
        let row = ["macro_reverb", "macro_delay", "macro_drive", "macro_pitch"];
        assert_eq!(spec.params.len(), modelled_synth::COUNT);
        for (offset, id) in row.iter().enumerate() {
            assert_eq!(
                spec.params[modelled_synth::MACRO + offset].id,
                *id,
                "the row is out of order at {offset}"
            );
        }
        // ⚠ And the shared row is the same four, so the panel above the
        // keyboard and the device cannot disagree about a name or a range.
        assert_eq!(crate::registry::MACRO_PARAMS.len(), row.len());
        for (index, id) in row.iter().enumerate() {
            assert_eq!(crate::registry::MACRO_PARAMS[index].id, *id);
        }
    }

    /// ⛔ **A source for the cloud** — `frames` of a steady 1.0 in both lanes.
    ///
    /// ▶ **DC on purpose.** `Wavelyne Granular Player`'s claim is about *envelopes*, and against
    /// a constant source the output IS the sum of the grain windows: no source
    /// content to confuse a flatness measurement with.
    fn flat_source(frames: usize) -> Arc<SampleData> {
        let lane = vec![1.0_f32; frames];
        Arc::new(SampleData::from_lanes(lane.clone(), lane, GATE_RATE))
    }

    /// An `Wavelyne Granular Player` with `source` loaded and nothing else changed.
    fn cloud(source: Arc<SampleData>) -> Box<dyn StockDevice> {
        let mut device = registry::build("granular_player", GATE_RATE, 256).expect("built");
        device.load_sample(0, Some(source));
        device
    }

    #[test]
    fn filingss_index_constants_name_the_controls_the_registry_has() {
        // ⛔ A device reads its controls by index on the audio thread. Reorder
        // the panel without moving the constants and `Density` drives `Pitch`.
        let spec = registry::find("granular_player").expect("in the roster");
        let ids = [
            "position",
            "spray",
            "size",
            "density",
            "pitch",
            "pitch_spray",
            "pan_spray",
            "window",
            "cutoff",
            "freeze",
            "seed",
            "level",
        ];
        assert_eq!(spec.params.len(), granular_player::COUNT);
        assert_eq!(spec.params.len(), ids.len());
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }
        // ⚠ And the one slot, because `load_sample(0, …)` is addressed by it.
        assert_eq!(spec.samples.len(), 1);
        assert_eq!(spec.samples[0].id, "source");
    }

    #[test]
    fn the_same_seed_renders_bit_identical_audio() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"same seed renders bit-identical
        // audio across runs and machines."*
        //
        // ▶ **Bit-identical, not close.** A grain cloud that drifted between
        // renders would mean a producer's bounce did not match what they
        // approved — the whole reason the seed exists. So this compares raw
        // bits, not a tolerance.
        let render = |seed: f64| -> Vec<u64> {
            let mut device = cloud(flat_source(1 << 16));
            device.set_param(granular_player::SEED, seed);
            device.set_param(granular_player::SPRAY, 500.0);
            device.set_param(granular_player::PITCH_SPRAY, 400.0);
            device.set_param(granular_player::PAN_SPRAY, 100.0);
            play(device.as_mut(), &[], 24_000)
                .iter()
                .map(|x| x.to_bits())
                .collect()
        };
        let once = render(7.0);
        let again = render(7.0);
        assert_eq!(once, again, "the same seed drew a different cloud");

        // ⛔ **The presence half.** Two identical renders are also what a
        // device that ignores its seed produces, and what a device producing
        // silence produces. Both are ruled out here.
        let other = render(8.0);
        assert_ne!(once, other, "the Seed control changed nothing");
        let loudest = once
            .iter()
            .map(|bits| f64::from_bits(*bits).abs())
            .fold(0.0_f64, f64::max);
        assert!(loudest > 0.1, "the cloud made no sound to compare");
    }

    #[test]
    fn a_re_rendered_bar_draws_the_same_cloud_as_the_first_pass() {
        // ⛔ **The trap `reset` exists to avoid.** A stream carried across
        // renders is reproducible only from its own starting point, so the
        // second bounce of the same bar would draw different numbers than the
        // first — bit-identical between two *fresh* devices, and different
        // every time the transport was rewound. ⚠ `reset` re-seeds, so a
        // rewind cannot drift — and `process` does NOT, which is SD17: see
        // `filingss_spray_scatters_every_grain_and_not_the_whole_cloud`.
        let mut device = cloud(flat_source(1 << 16));
        device.set_param(granular_player::SPRAY, 500.0);
        let first = play(device.as_mut(), &[], 8_192);
        device.reset();
        let second = play(device.as_mut(), &[], 8_192);
        assert_eq!(
            first.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            second.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            "the same bar rendered twice sounded different"
        );
    }

    #[test]
    fn the_grain_envelopes_sum_to_unity_at_forty_grains_a_second_and_above() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"grain envelopes sum to unity within
        // 0.2 dB at densities at or above 40 grains per second."*
        //
        // ▶ **Unity is the hard half.** A window of mean *m* overlap-added at
        // an overlap of *n* sums to *m·n*, so the raw sum is `Density × Grain
        // Size` loud — a producer thickening a cloud from 40 grains a second to
        // 200 would gain 14 dB. `window_mean` divides that back out, and this
        // measures what is left.
        //
        // ▶ **And flatness is why the Hann is the default.** A Hann is the
        // window whose overlap-add stays flat at *arbitrary* overlap, not only
        // at the exact ratios where every window does; the triangle and the
        // Tukey ripple in between, which is a texture rather than a defect and
        // is measured separately below.
        //
        // ⚠ **Measured against DC**, so the output *is* the envelope sum, and
        // in the steady state only: the head of a render is the cloud filling
        // up and it is genuinely quieter.
        //
        // ⚠ **The sizes are deliberately not round.** 40 grains a second at
        // 100 ms is an overlap of exactly 4, where *every* window sums flat by
        // construction — gating only there would prove nothing about the Hann.
        // 77 ms at 63 a second is an overlap of 4.851, which is the case that
        // separates them.
        const UNITY: f64 = core::f64::consts::FRAC_1_SQRT_2;
        let measure = |shape: f64, density: f64, size: f64| -> (f64, f64) {
            let mut device = cloud(flat_source(1 << 17));
            device.set_param(granular_player::DENSITY, density);
            device.set_param(granular_player::SIZE, size);
            device.set_param(granular_player::WINDOW, shape);
            // ⚠ No scatter: spray would move each grain to a different part of
            // the source, which is a different measurement.
            device.set_param(granular_player::SPRAY, 0.0);
            let out = play(device.as_mut(), &[], 32_768);
            // ⚠ Past the fill: the longest grain here plus a margin.
            let settled = &out[9_600..];
            let peak = settled.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
            let floor = settled.iter().fold(f64::MAX, |low, x| low.min(x.abs()));
            (
                20.0 * (peak / UNITY).log10(),
                20.0 * (floor / UNITY).log10(),
            )
        };

        for (density, size) in [
            (40.0, 100.0),
            (40.0, 80.0),
            (63.0, 77.0),
            (80.0, 80.0),
            (137.0, 63.0),
            (200.0, 55.0),
        ] {
            let (above, below) = measure(0.0, density, size);
            assert!(
                above.abs() <= 0.2 && below.abs() <= 0.2,
                "at {density} grains a second of {size} ms the cloud sums to \
                 +{above:.3} dB / {below:.3} dB rather than unity"
            );
        }

        // ⛔ **The presence half.** Every number above is also what a device
        // that rendered a flat 0.7071 would produce — a normaliser applied to
        // silence, or to a stuck sample. So the same measurement has to MOVE
        // when the source does.
        let mut ramping = registry::build("granular_player", GATE_RATE, 256).expect("built");
        #[allow(clippy::cast_precision_loss)]
        let lane: Vec<f32> = (0..1 << 17).map(|n| n as f32 / 131_072.0).collect();
        ramping.load_sample(
            0,
            Some(Arc::new(SampleData::from_lanes(
                lane.clone(),
                lane,
                GATE_RATE,
            ))),
        );
        // ⛔ **No scatter, and half-way up the ramp** — SD17. This read the
        // ramp at 90 % with the default 50 ms Spray, and passed only because
        // Spray did nothing: the generator was re-seeded every block, so every
        // grain took the same offset. With the grains genuinely scattered, a
        // cloud at 90 % of a ramp peaks within 0.05 of DC's level by
        // arithmetic, not by a normaliser — so the presence half measured
        // nothing. At 50 % the ramp's own level is unmistakable, and the
        // assertion below is unchanged.
        ramping.set_param(granular_player::SPRAY, 0.0);
        ramping.set_param(granular_player::POSITION, 50.0);
        let sloped = play(ramping.as_mut(), &[], 32_768);
        let top = sloped[9_600..].iter().fold(0.0_f64, |t, x| t.max(x.abs()));
        assert!(
            (top - UNITY).abs() > 0.05,
            "the cloud answered a ramp with the same level it answered DC, \
             which is a normaliser talking rather than a source"
        );

        // ⚠ **The other two shapes ripple, and by how much is stated rather
        // than hidden.** They sum flat at their own exact overlaps and wobble
        // between; that wobble is what a producer is choosing when they leave
        // the Hann. It is bounded, and it is nowhere near a gap.
        for shape in [1.0, 2.0] {
            let (above, below) = measure(shape, 63.0, 77.0);
            assert!(
                above.abs() <= 1.5 && below.abs() <= 1.5,
                "window shape {shape} pulses by +{above:.3} dB / {below:.3} dB"
            );
        }

        // ⚠ **A sparse cloud is left alone.** Below an overlap of two the
        // grains genuinely do not touch and the sum dips to silence between
        // them — that gappy sound IS a sparse cloud, and the normaliser must
        // not multiply it up. 5 grains a second of 20 ms is an overlap of 0.1.
        let (above, below) = measure(0.0, 5.0, 20.0);
        assert!(
            above.abs() <= 0.2,
            "a sparse cloud was boosted by {above:.3} dB"
        );
        assert!(
            below < -20.0,
            "a sparse cloud has gaps, and this one only fell to {below:.3} dB"
        );
    }
    #[test]
    fn freeze_holds_the_read_head_where_it_was() {
        // ⛔ **What makes a grain cloud a texture** rather than very slow
        // playback. Frozen, `Position` stops moving the head — so a ramping
        // source reads the same neighbourhood forever.
        //
        // ⚠ Measured on a RAMP, because DC cannot show where the head is.
        #[allow(clippy::cast_precision_loss)]
        let lane: Vec<f32> = (0..1 << 16)
            .map(|n| n as f32 / f32::from(u16::MAX))
            .collect();
        let source = Arc::new(SampleData::from_lanes(lane.clone(), lane, GATE_RATE));

        let mut moving = cloud(Arc::clone(&source));
        moving.set_param(granular_player::SIZE, 20.0);
        moving.set_param(granular_player::SPRAY, 0.0);
        let mut frozen = cloud(source);
        frozen.set_param(granular_player::SIZE, 20.0);
        frozen.set_param(granular_player::SPRAY, 0.0);
        frozen.set_param(granular_player::FREEZE, 1.0);

        // ⚠ The head is driven by `Position`, which both devices are told to
        // sweep. The frozen one must not follow.
        let mut moved = Vec::new();
        let mut held = Vec::new();
        for step in 0..8 {
            let percent = f64::from(step) * 10.0;
            moving.set_param(granular_player::POSITION, percent);
            frozen.set_param(granular_player::POSITION, percent);
            moved.push(play(moving.as_mut(), &[], 2_048));
            held.push(play(frozen.as_mut(), &[], 2_048));
        }
        let level = |block: &Vec<f64>| block.iter().map(|x| x.abs()).fold(0.0_f64, f64::max);

        // ⛔ The moving head climbs the ramp; the frozen one does not.
        let climb = level(&moved[7]) - level(&moved[1]);
        let drift = (level(&held[7]) - level(&held[1])).abs();
        assert!(
            climb > 0.2,
            "Position did not move the read head ({climb:.3})"
        );
        assert!(
            drift < climb / 8.0,
            "Freeze let the head drift by {drift:.3} while Position moved it by {climb:.3}"
        );
    }

    #[test]
    fn the_cloud_never_sounds_more_than_sixty_four_grains() {
        // ⛔ § 2's *"sixty-four grains drawn from a preallocated pool"*. At the
        // maximum density and the maximum grain length the cloud asks for an
        // overlap of a hundred and has sixty-four slots, and what it must NOT
        // do is grow: `sow` simply declines, because stealing a grain would cut
        // it at full envelope, which is a click.
        const UNITY: f64 = core::f64::consts::FRAC_1_SQRT_2;
        let render = |density: f64, size: f64| -> f64 {
            let mut device = cloud(flat_source(1 << 17));
            device.set_param(granular_player::DENSITY, density);
            device.set_param(granular_player::SIZE, size);
            let out = play(device.as_mut(), &[], 48_000);
            out.iter().fold(0.0_f64, |top, x| top.max(x.abs()))
        };

        // ⛔ **A cloud that fits reaches unity.** This is the presence half:
        // without it, "never louder than unity" is equally true of silence.
        let fits = render(200.0, 100.0);
        assert!(
            (fits / UNITY - 1.0).abs() < 0.01,
            "a cloud inside the pool summed to {:.3} of unity",
            fits / UNITY
        );

        // ⛔ **A cloud that does not fit still sounds**, and sits a little
        // under unity because the grains it was denied are genuinely missing.
        // ⚠ It must not be *quiet*: before the read wrapped inside the source,
        // this measured 23 dB down, because every grain sprayed past the end
        // fell silent at full envelope.
        let capped = render(200.0, 500.0);
        assert!(
            capped <= UNITY * 1.01,
            "a full pool sounded LOUDER than unity ({:.3})",
            capped / UNITY
        );
        assert!(
            capped > UNITY * 0.8,
            "a full pool lost {:.2} dB, which is grains going silent rather \
             than grains not starting",
            -20.0 * (capped / UNITY).log10()
        );
    }

    #[test]
    fn a_cloud_with_no_clip_loaded_is_silent_rather_than_noisy() {
        // ⛔ The ordinary state — a producer drops the device in before they
        // pick a sample. It must be silent, not a burst of whatever was in the
        // buffer.
        let mut device = registry::build("granular_player", GATE_RATE, 256).expect("built");
        device.set_param(granular_player::DENSITY, 200.0);
        let out = play(device.as_mut(), &[], 8_192);
        assert!(
            out.iter().all(|x| x.abs() < 1e-12),
            "an empty cloud made noise"
        );
    }

    /// ⛔ **A device whose hits do not overlap.**
    ///
    /// ⚠ **Every gate below strikes the same key repeatedly**, and the default
    /// envelope sustains — so without this each render carries the tail of
    /// every render before it and every measurement is of the pile rather than
    /// the hit. A sampled one-shot is what this instrument is usually loaded
    /// with anyway.
    fn multisampler() -> Box<dyn StockDevice> {
        let mut device = registry::build("multisampler", GATE_RATE, 256).expect("built");
        device.set_param(multisampler::ATTACK, 0.0);
        device.set_param(multisampler::DECAY, 20.0);
        device.set_param(multisampler::SUSTAIN, 0.0);
        device.set_param(multisampler::RELEASE, 5.0);
        device
    }

    /// ⛔ **Eight audibly different alternates**, each 0.8 dB louder than the
    /// last, loaded into one zone's round-robin slots.
    ///
    /// ▶ § 2's figure is *"eight round-robins differ pairwise by at least
    /// 0.8 dB RMS or 3 ms onset"*, and that is a property of the CONTENT a
    /// producer loads. What the device owes is that it actually reaches all
    /// eight — so the fixture supplies content that differs by exactly the
    /// stated amount and the gate proves the renders differ by it too.
    fn round_robin_kit(device: &mut dyn StockDevice, zone: usize) {
        for alternate in 0..8 {
            #[allow(clippy::cast_precision_loss)]
            let amplitude = 0.5 * 10.0_f64.powf(0.8 * alternate as f64 / 20.0);
            let lane: Vec<f32> = (0..8_192)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let at = f64::from(n) / GATE_RATE;
                    #[allow(clippy::cast_possible_truncation)]
                    let sample = (amplitude * (core::f64::consts::TAU * 220.0 * at).sin()) as f32;
                    sample
                })
                .collect();
            device.load_sample(
                zone * 8 + alternate,
                Some(Arc::new(SampleData::from_lanes(
                    lane.clone(),
                    lane,
                    GATE_RATE,
                ))),
            );
        }
    }

    /// The RMS of a render.
    fn rms(signal: &[f64]) -> f64 {
        if signal.is_empty() {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let mean = signal.iter().map(|x| x * x).sum::<f64>() / signal.len() as f64;
        mean.sqrt()
    }

    #[test]
    fn armorys_index_constants_name_the_controls_the_registry_has() {
        // ⛔ A device reads its controls by index on the audio thread.
        let spec = registry::find("multisampler").expect("in the roster");
        let ids = [
            "zone_map",
            "key_low",
            "key_high",
            "vel_low",
            "vel_high",
            "round_robin",
            "zone_xfade",
            "sample_start",
            "start_mod",
            "cutoff",
            "resonance",
            "filter_env",
            "attack",
            "decay",
            "sustain",
            "release",
            "pitch_env",
            "voices",
            "level",
        ];
        assert_eq!(spec.params.len(), multisampler::COUNT);
        assert_eq!(spec.params.len(), ids.len());
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }

        // ⛔⛔ **THE SLOT COUNT IS THE CONTROL'S MAXIMUM, TIMES THE ZONES.**
        // `Round Robin` goes to eight and there are eight zones, so anything
        // less than sixty-four is a control that stops working part-way up its
        // own range.
        assert_eq!(
            spec.samples.len(),
            MULTISAMPLER_ZONES * MULTISAMPLER_ROUND_ROBINS
        );
        let top = spec.params[multisampler::ROUND_ROBIN].max;
        #[allow(clippy::cast_precision_loss)]
        let alternates = MULTISAMPLER_ROUND_ROBINS as f64;
        assert!(
            (top - alternates).abs() < f64::EPSILON,
            "Round Robin goes to {top} and there are {alternates} slots a zone"
        );
        assert_eq!(spec.samples[0].id, "z1r1");
        assert_eq!(spec.samples[63].id, "z8r8");
    }

    #[test]
    fn eight_round_robins_are_all_reached_and_none_twice_in_a_row() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"eight round-robins differ pairwise by
        // at least 0.8 dB RMS or 3 ms onset."*
        //
        // ▶ **A round robin exists to stop the machine-gun effect** — the same
        // sample retriggered on every hit, which no drummer has ever produced.
        // ⚠ So the gate is not "the alternates differ" (that is the library's
        // doing) but "eight consecutive hits are eight DIFFERENT alternates".
        let mut device = multisampler();
        device.set_param(multisampler::ROUND_ROBIN, 8.0);
        // ⚠ Velocity layers, struck softly, so every hit lands in zone 0.
        device.set_param(multisampler::ZONE_MAP, 1.0);
        round_robin_kit(device.as_mut(), 0);

        let mut levels = Vec::new();
        for _ in 0..8 {
            let out = play(device.as_mut(), &[hit(60, 0.05)], 4_096);
            levels.push(20.0 * rms(&out).max(1e-12).log10());
        }

        // ⛔ **Pairwise**, which is what catches a cursor that alternates
        // between two slots rather than walking all eight.
        for (i, first) in levels.iter().enumerate() {
            for (j, second) in levels.iter().enumerate().skip(i + 1) {
                assert!(
                    (first - second).abs() >= 0.79,
                    "hits {i} and {j} were the same alternate ({first:.2} dB vs {second:.2} dB)"
                );
            }
        }

        // ⛔ **The presence half.** With `Round Robin` at one, every hit MUST be
        // the same alternate — otherwise the gate above would pass against a
        // device that picked a slot at random.
        let mut fixed = multisampler();
        fixed.set_param(multisampler::ROUND_ROBIN, 1.0);
        fixed.set_param(multisampler::ZONE_MAP, 1.0);
        round_robin_kit(fixed.as_mut(), 0);
        let once = rms(&play(fixed.as_mut(), &[hit(60, 0.05)], 4_096));
        let again = rms(&play(fixed.as_mut(), &[hit(60, 0.05)], 4_096));
        assert!(
            (once - again).abs() < 1e-9,
            "Round Robin at one still moved the cursor"
        );
    }

    #[test]
    fn interleaved_notes_share_the_devices_one_cycle() {
        // ⛔⛔ **One cycle for the device, not one a zone** (Fable Sounds US 8,404,958 B2, to
        // 2028-01-17: a position kept for each note's cycle, moved only by its own note, is the
        // claim; `devices::robin`, `docs/legal/decisions-2026-12-07.md` § 1). A note in another
        // band moves the counter on too, so band A's second hit is the third alternate.
        let mut device = multisampler();
        device.set_param(multisampler::ROUND_ROBIN, 8.0);
        device.set_param(multisampler::ZONE_MAP, 0.0);
        for zone in 0..MULTISAMPLER_ZONES {
            round_robin_kit(device.as_mut(), zone);
        }
        // ⚠ Each hit rings out (its 8,192-frame sample) before the next, so no tail is measured.
        let first = rms(&play(device.as_mut(), &[hit(8, 0.5)], 4_096));
        play(device.as_mut(), &[], 8_192);
        play(device.as_mut(), &[hit(24, 0.5)], 4_096);
        play(device.as_mut(), &[], 8_192);
        let second = rms(&play(device.as_mut(), &[hit(8, 0.5)], 4_096));
        let step = 20.0 * (second / first).log10();
        assert!(
            (step - 1.6).abs() < 0.05,
            "band A's second hit moved {step:.3} dB: its zone kept a cycle of its own"
        );
    }

    #[test]
    fn a_chord_does_not_burn_a_zones_round_robin_eight_times() {
        // ⛔ **The cursor is per zone.** One cursor for the instrument means a
        // four-note chord advances it four times, so the next chord uses a
        // different set of alternates and a held part sounds unsteady. ⚠ Each
        // note here lands in its own key band, so each band's cursor must move
        // by exactly one.
        let mut device = multisampler();
        device.set_param(multisampler::ROUND_ROBIN, 8.0);
        // ⚠ Eight key bands across the whole keyboard: sixteen keys each.
        device.set_param(multisampler::ZONE_MAP, 0.0);
        for zone in 0..MULTISAMPLER_ZONES {
            round_robin_kit(device.as_mut(), zone);
        }

        // ⚠ One note in each of the first four bands, all at once.
        let chord: Vec<TimedNote> = [8_u8, 24, 40, 56].iter().map(|n| hit(*n, 0.5)).collect();
        let first = rms(&play(device.as_mut(), &chord, 4_096));
        let second = rms(&play(device.as_mut(), &chord, 4_096));

        // ⛔ Every zone moved on by exactly one, so the second chord is the
        // second alternate of each — 0.8 dB louder, together.
        let step = 20.0 * (second / first).log10();
        assert!(
            (step - 0.8).abs() < 0.05,
            "the chord advanced the round robin by {step:.3} dB rather than one step"
        );
    }

    #[test]
    fn a_zone_crossfade_holds_its_level_across_the_whole_overlap() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"zone crossfade sums to 0.0 dB
        // +/-0.1 dB across the whole overlap."*
        //
        // ▶ **Equal power, because the two zones are different recordings.**
        // Uncorrelated signals add in power, so a linear crossfade dips 3 dB in
        // the middle — the hole in every naïve multisample. ⚠ **So the fixture
        // has to be uncorrelated too**: two zones loaded with the same clip
        // would add in amplitude and equal power would read +3 dB, which would
        // be the test lying about the device rather than the device being
        // wrong.
        //
        // ⚠ **Swept across VELOCITY, not keys, and that is not a dodge.** Every
        // velocity layer is rooted at the same key, so all eight play at the
        // same rate and the only thing that can move the level is the
        // crossfade. Sweeping keys would resample each zone by up to eight
        // semitones, and resampling noise changes its RMS by more than the
        // tenth of a decibel under test — the measurement would be of the
        // interpolator.
        let mut device = multisampler();
        device.set_param(multisampler::ZONE_MAP, 1.0);
        device.set_param(multisampler::XFADE, 100.0);
        device.set_param(multisampler::ROUND_ROBIN, 1.0);
        device.set_param(multisampler::DECAY, 200.0);
        device.set_param(multisampler::SUSTAIN, 100.0);

        // ⛔ **Different noise in every zone**, from a fixed seed so the gate is
        // repeatable.
        for zone in 0..MULTISAMPLER_ZONES {
            let mut dice = rng::stream(zone as u64, "zone");
            let lane: Vec<f32> = (0..16_384)
                .map(|_| {
                    #[allow(clippy::cast_possible_truncation)]
                    let sample = (dice.bipolar() * 0.5) as f32;
                    sample
                })
                .collect();
            for alternate in 0..8 {
                device.load_sample(
                    zone * 8 + alternate,
                    Some(Arc::new(SampleData::from_lanes(
                        lane.clone(),
                        lane.clone(),
                        GATE_RATE,
                    ))),
                );
            }
        }

        // ⚠ Every velocity from a fifth up, so every seam and every plateau is
        // measured — § 2 says *across the whole overlap*, not at its middle.
        // Below a fifth the render is too quiet for a tenth of a decibel to
        // mean anything against the envelope's own tail.
        let mut levels = Vec::new();
        for step in 25..=127_u32 {
            #[allow(clippy::cast_possible_truncation)]
            let velocity = step as f32 / 127.0;
            let out = play(device.as_mut(), &[hit(60, velocity)], 8_192);
            device.reset();
            // ⚠ Measured over the sustain rather than the whole render: the
            // envelope's own attack is not a level change the crossfade made.
            // ⛔ And divided by the velocity, because a voice's level follows it
            // by design — what is under test is everything ELSE.
            let level = rms(&out[1_024..8_192]) / f64::from(velocity);
            levels.push(20.0 * level.max(1e-12).log10());
        }

        let top = levels.iter().copied().fold(f64::MIN, f64::max);
        let bottom = levels.iter().copied().fold(f64::MAX, f64::min);
        assert!(
            top - bottom <= 0.2,
            "the crossfade moved the level by {:.3} dB across the sweep",
            top - bottom
        );

        // ⛔ **The presence half.** The same sweep with NO crossfade steps at
        // every seam, because two uncorrelated zones of the same nominal level
        // are not the same signal. Without this, a device that ignored the map
        // and always played zone 0 would pass the gate above perfectly.
        device.set_param(multisampler::XFADE, 0.0);
        let mut hard = Vec::new();
        for step in 25..=127_u32 {
            #[allow(clippy::cast_possible_truncation)]
            let velocity = step as f32 / 127.0;
            let out = play(device.as_mut(), &[hit(60, velocity)], 8_192);
            device.reset();
            let level = rms(&out[1_024..8_192]) / f64::from(velocity);
            hard.push(20.0 * level.max(1e-12).log10());
        }
        let hard_spread = hard.iter().copied().fold(f64::MIN, f64::max)
            - hard.iter().copied().fold(f64::MAX, f64::min);
        assert!(
            hard_spread > top - bottom,
            "switching the crossfade off changed nothing ({hard_spread:.3} dB), \
             so the sweep never crossed a seam"
        );
    }

    #[test]
    fn the_filter_envelope_opens_the_filter_and_zero_leaves_it_shut() {
        // ⛔ § 2 gives this instrument one ADSR and a `Filter Env %` amount, so
        // the filter follows the note's own contour. ⚠ The gate is that the
        // amount does something and that zero does nothing — a control that
        // moved a number the voice never read is this project's most-found
        // defect.
        let render = |amount: f64| -> Vec<f64> {
            let mut device = registry::build("multisampler", GATE_RATE, 256).expect("built");
            // ⚠ Velocity layers struck softly, so the note lands in zone 0 —
            // the one the fixture fills.
            device.set_param(multisampler::ZONE_MAP, 1.0);
            device.set_param(multisampler::CUTOFF, 60.0);
            device.set_param(multisampler::FILTER_ENV, amount);
            device.set_param(multisampler::ATTACK, 50.0);
            device.set_param(multisampler::DECAY, 400.0);
            device.set_param(multisampler::SUSTAIN, 0.0);
            round_robin_kit(device.as_mut(), 0);
            play(device.as_mut(), &[hit(60, 0.05)], 8_192)
        };
        // ⛔ A 220 Hz tone under a 60 Hz low-pass is most of two octaves down —
        // audible, and nowhere near the open filter.
        let shut = rms(&render(0.0));
        let open = rms(&render(100.0));
        assert!(shut > 1e-9, "the filter closed the instrument completely");
        let gained = 20.0 * (open / shut).log10();
        assert!(
            gained > 6.0,
            "Filter Env at full changed the sound by {gained:.2} dB"
        );
    }

    #[test]
    fn a_multisampler_with_no_samples_is_silent_rather_than_noisy() {
        // ⛔ The ordinary state — the device is in the rack before a library is
        // loaded. Sixty-four empty slots must be silence, not a panic.
        let mut device = multisampler();
        let notes: Vec<TimedNote> = (0..16_u8).map(|n| hit(n * 8, 1.0)).collect();
        let out = play(device.as_mut(), &notes, 4_096);
        assert!(out.iter().all(|x| x.abs() < 1e-12), "an empty rack sounded");
    }

    #[test]
    fn the_map_is_rebuilt_when_the_layout_moves() {
        // ⛔⛔ **THE TABLE HAS TO FOLLOW THE PANEL.** A map built once and never
        // rebuilt is a device whose zone controls do nothing after the first
        // block — and `process` reads the table without touching it, so nothing
        // else in this tree would notice.
        //
        // ⚠ Measured through the sound: each zone holds a clip of a different
        // level, and moving `Key High` moves which one a note lands in.
        let mut device = multisampler();
        device.set_param(multisampler::ZONE_MAP, 0.0);
        device.set_param(multisampler::ROUND_ROBIN, 1.0);
        for zone in 0..MULTISAMPLER_ZONES {
            #[allow(clippy::cast_precision_loss)]
            let amplitude = 0.1 + 0.1 * zone as f64;
            let lane: Vec<f32> = (0..8_192)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let at = f64::from(n) / GATE_RATE;
                    #[allow(clippy::cast_possible_truncation)]
                    let sample = (amplitude * (core::f64::consts::TAU * 220.0 * at).sin()) as f32;
                    sample
                })
                .collect();
            device.load_sample(
                zone * 8,
                Some(Arc::new(SampleData::from_lanes(
                    lane.clone(),
                    lane,
                    GATE_RATE,
                ))),
            );
        }

        // ⚠ Note 8 is in the bottom band while the map spans the keyboard.
        let low = rms(&play(device.as_mut(), &[hit(8, 1.0)], 4_096));
        device.reset();
        // ⛔ Now the map ends at note 8, so note 8 is in the TOP band — a
        // different zone, a different level.
        device.set_param(multisampler::KEY_HIGH, 8.0);
        let high = rms(&play(device.as_mut(), &[hit(8, 1.0)], 4_096));
        assert!(
            high > low * 2.0,
            "moving Key High did not move which zone the note landed in \
             ({low:.4} then {high:.4})"
        );
    }

    #[test]
    fn musters_index_constants_name_the_controls_the_registry_has() {
        let spec = registry::find("section_player").expect("in the roster");
        let ids = [
            "engine",
            "players",
            "timing",
            "tune",
            "level_spread",
            "attack_spread",
            "width",
            "seed",
            "spread_curve",
            "voices",
            "level",
        ];
        assert_eq!(spec.params.len(), section_player::COUNT);
        assert_eq!(spec.params.len(), ids.len());
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }
        // ⛔ Twelve is the top, and the pool is sized for it.
        #[allow(clippy::cast_precision_loss)]
        let top = SECTION_PLAYER_PLAYERS as f64;
        assert!((spec.params[section_player::PLAYERS].max - top).abs() < f64::EPSILON);
    }

    #[test]
    fn the_same_seed_musters_the_same_section() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"same seed yields identical per-player
        // offsets across runs and machines"*. ⚠ Bit-identical, not close: a
        // section that drifted between renders would mean a bounce did not
        // match what the producer approved.
        let render = |seed: f64| -> Vec<u64> {
            let mut device = registry::build("section_player", GATE_RATE, 256).expect("built");
            device.set_param(section_player::SEED, seed);
            device.set_param(section_player::PLAYERS, 12.0);
            play(device.as_mut(), &[hit(60, 0.9)], 12_000)
                .iter()
                .map(|x| x.to_bits())
                .collect()
        };
        let once = render(3.0);
        let again = render(3.0);
        assert_eq!(once, again, "the same seed drew a different section");
        let other = render(4.0);
        assert_ne!(once, other, "the Seed control changed nothing");
        let loudest = once
            .iter()
            .map(|bits| f64::from_bits(*bits).abs())
            .fold(0.0_f64, f64::max);
        assert!(loudest > 0.01, "the section made no sound to compare");
    }

    #[test]
    fn twelve_players_decorrelate_where_one_player_cannot() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"at 12 ms spread, correlation with a
        // single player falls below 0.5 above 2 kHz"*.
        //
        // ▶ **This is what a section IS.** Twelve copies of one part played
        // exactly together are one part, louder; what makes them a section is
        // that they disagree — and the disagreement shows up first at the top,
        // where twelve milliseconds is many wavelengths and eight cents is a
        // beat every eighth of a second.
        //
        // ⚠ **On a plucked string, not the default patch.** The wavetable
        // default is nearly a sine: measured, it has 1/2400th of its power
        // above 2 kHz, so a correlation up there is measuring the high-pass
        // ringing on a signal that is not present. § 2's figure is about a
        // section of instruments, and an instrument with no harmonics is not
        // one. ⛔ This is also why `Wavelyne Section Player` has an `Engine` control at all.
        let render = |players: f64, spread: f64| -> Vec<f64> {
            let mut device = registry::build("section_player", GATE_RATE, 256).expect("built");
            // ⚠ String is engine 2 — see `ENGINE_NAMES`.
            device.set_param(section_player::ENGINE, 2.0);
            device.set_param(section_player::PLAYERS, players);
            device.set_param(section_player::TIMING, spread);
            device.set_param(section_player::TUNE, if spread > 0.0 { 8.0 } else { 0.0 });
            device.set_param(
                section_player::LEVEL_SPREAD,
                if spread > 0.0 { 2.0 } else { 0.0 },
            );
            device.set_param(
                section_player::ATTACK_SPREAD,
                if spread > 0.0 { 20.0 } else { 0.0 },
            );
            device.set_param(section_player::WIDTH, 0.0);
            device.set_param(section_player::SEED, 11.0);
            play(device.as_mut(), &[hit(48, 0.9)], 24_000)
        };
        // ⚠ **A single player** is two players with every spread at zero — the
        // control's minimum is two, and two identical players are one waveform.
        let one = render(2.0, 0.0);
        let section = render(12.0, 12.0);

        let above = |signal: &[f64]| -> Vec<f64> {
            let mut filter = crate::filter::Svf::new(
                crate::filter::Band::high_pass(2_000.0, core::f64::consts::FRAC_1_SQRT_2),
                GATE_RATE,
            );
            signal.iter().map(|x| filter.process(*x)).collect()
        };
        let a = above(&one[4_000..]);
        let b = above(&section[4_000..]);
        let dot: f64 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
        let power_a: f64 = a.iter().map(|x| x * x).sum();
        let power_b: f64 = b.iter().map(|x| x * x).sum();
        assert!(
            power_a > 1e-6 && power_b > 1e-6,
            "there is nothing above 2 kHz to correlate: {power_a:e} and {power_b:e}"
        );
        let correlation = dot / (power_a * power_b).sqrt();
        assert!(
            correlation.abs() < 0.5,
            "a section of twelve correlates {correlation:.3} with one player above 2 kHz"
        );

        // ⛔ **The presence half.** Zero spread must correlate almost perfectly
        // — otherwise the number above is measuring noise rather than a
        // section.
        let together = render(12.0, 0.0);
        let c = above(&together[4_000..]);
        let dot: f64 = a.iter().zip(&c).map(|(x, y)| x * y).sum();
        let power_c: f64 = c.iter().map(|x| x * x).sum();
        let tight = dot / (power_a * power_c).sqrt();
        assert!(
            tight > 0.95,
            "twelve players with no spread should be one player: {tight:.3}"
        );
    }

    #[test]
    fn quivers_index_constants_name_the_controls_the_registry_has() {
        let spec = registry::find("instrument_rack").expect("in the roster");
        assert_eq!(spec.params.len(), instrument_rack::COUNT);
        // ⛔ Four controls a chain, interleaved — `zone_gain` and
        // `load_engines` both index by `CHAIN + n * PER_CHAIN + offset`, so a
        // reordering here points a key range at a gain.
        for chain in 0..instrument_rack::CHAINS {
            let first = instrument_rack::CHAIN + chain * instrument_rack::PER_CHAIN;
            let number = chain + 1;
            assert_eq!(
                spec.params[first + instrument_rack::OF_ENGINE].id,
                format!("chain{number}_engine")
            );
            assert_eq!(
                spec.params[first + instrument_rack::OF_KEY_LOW].id,
                format!("chain{number}_key_low")
            );
            assert_eq!(
                spec.params[first + instrument_rack::OF_KEY_HIGH].id,
                format!("chain{number}_key_high")
            );
            assert_eq!(
                spec.params[first + instrument_rack::OF_GAIN].id,
                format!("chain{number}_gain")
            );
        }
        assert_eq!(spec.params[instrument_rack::FADE].id, "zone_fade");
        assert_eq!(spec.params[instrument_rack::VOICES].id, "voices");
        assert_eq!(spec.params[instrument_rack::LEVEL].id, "level");
    }

    #[test]
    fn a_zone_fade_holds_its_level_across_the_overlap() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"zone fade is equal-power to ±0.1 dB
        // across the overlap"*.
        //
        // ▶ **Two chains are different instruments, so their powers add.** A
        // linear fade between uncorrelated sources dips 3 dB in the middle —
        // the hole every naïve keyboard split has. ⚠ Measured on the gains
        // rather than the audio, because the claim is about the crossfade and
        // two engines rendering different sounds would put their own spectra
        // into the measurement.
        let mut device =
            InstrumentRack::new(registry::find("instrument_rack").expect("in the roster"));
        device.prepare(GATE_RATE, 256);
        // ⚠ Two zones meeting at 64, with a full octave of fade.
        device.set_param(instrument_rack::CHAIN + instrument_rack::OF_KEY_LOW, 0.0);
        device.set_param(instrument_rack::CHAIN + instrument_rack::OF_KEY_HIGH, 64.0);
        let second = instrument_rack::CHAIN + instrument_rack::PER_CHAIN;
        device.set_param(second + instrument_rack::OF_KEY_LOW, 64.0);
        device.set_param(second + instrument_rack::OF_KEY_HIGH, 128.0);
        device.set_param(instrument_rack::FADE, 12.0);

        let mut worst = 0.0_f64;
        for note in 52..=76_u8 {
            let low = device.zone_gain(0, note);
            let high = device.zone_gain(1, note);
            // ⛔ Equal POWER: the squares sum to one.
            let power = low * low + high * high;
            let db = 10.0 * power.max(1e-12).log10();
            worst = worst.max(db.abs());
        }
        assert!(
            worst <= 0.1,
            "the zone fade moved the level by {worst:.3} dB across the overlap"
        );

        // ⛔ **The presence half.** Every number above is also what two zones
        // that both play everything at unity would give.
        assert!(
            device.zone_gain(0, 20) > 0.99 && device.zone_gain(1, 20) < 0.01,
            "the two zones are not actually split"
        );
        assert!(
            device.zone_gain(1, 110) > 0.99 && device.zone_gain(0, 110) < 0.01,
            "the two zones are not actually split"
        );
    }

    #[test]
    fn a_zone_is_half_open_so_two_chains_never_claim_one_key() {
        // ⛔ § 2: *"key and velocity ranges are half-open intervals"*. Two
        // zones that meet at a key must not both sound it — the doubled note
        // is 6 dB louder than its neighbours and a producer hears it as a
        // broken key rather than as a split.
        let mut device =
            InstrumentRack::new(registry::find("instrument_rack").expect("in the roster"));
        device.prepare(GATE_RATE, 256);
        device.set_param(instrument_rack::CHAIN + instrument_rack::OF_KEY_LOW, 0.0);
        device.set_param(instrument_rack::CHAIN + instrument_rack::OF_KEY_HIGH, 64.0);
        let second = instrument_rack::CHAIN + instrument_rack::PER_CHAIN;
        device.set_param(second + instrument_rack::OF_KEY_LOW, 64.0);
        device.set_param(second + instrument_rack::OF_KEY_HIGH, 128.0);
        device.set_param(instrument_rack::FADE, 0.0);

        assert!(
            device.zone_gain(0, 63) > 0.99,
            "63 belongs to the lower zone"
        );
        assert!(
            device.zone_gain(0, 64) < 0.01,
            "64 is the upper zone's, and the lower one claimed it too"
        );
        assert!(
            device.zone_gain(1, 64) > 0.99,
            "64 belongs to the upper zone"
        );
    }

    #[test]
    fn a_rack_sums_its_chains_and_a_muted_chain_adds_nothing() {
        // ⛔ § 2: *"an eight-chain sum is bit-identical to the chains summed
        // separately"*. ⚠ Measured the way a producer would check it: a chain
        // at −60 dB is inaudible, and turning it up is audible.
        let render = |gain: f64| -> f64 {
            let mut device = registry::build("instrument_rack", GATE_RATE, 256).expect("built");
            let second = instrument_rack::CHAIN + instrument_rack::PER_CHAIN;
            device.set_param(second + instrument_rack::OF_KEY_LOW, 0.0);
            device.set_param(second + instrument_rack::OF_KEY_HIGH, 128.0);
            device.set_param(second + instrument_rack::OF_GAIN, gain);
            let out = play(device.as_mut(), &[hit(60, 0.9)], 8_000);
            out.iter().map(|x| x * x).sum::<f64>()
        };
        let alone = render(-60.0);
        let both = render(0.0);
        assert!(alone > 1e-9, "the first chain made no sound");
        assert!(
            both > alone * 2.0,
            "a second chain at unity added {:.2}× rather than doubling",
            both / alone
        );
    }

    // ───────────────────────────────────────────────────────────────────────
    // ⛔ Wave-2 fixes — each of these failed on the code it was written against
    // ───────────────────────────────────────────────────────────────────────

    /// ⛔ **A sample recorded at 24 kHz**, so a start or a spray counted in the
    /// session's frames lands at twice the place it should.
    fn half_rate_source(frames: usize) -> Arc<SampleData> {
        let lane = vec![0.25_f32; frames];
        Arc::new(SampleData::from_lanes(lane.clone(), lane, 24_000.0))
    }

    #[test]
    fn armorys_sample_start_is_counted_in_the_samples_own_frames() {
        // ⛔ **CRD18.** `Sample Start` is milliseconds INTO THE FILE, and the
        // file's frames are at the file's rate. It was multiplied by the
        // session's, so a 44.1 kHz multisample started 8.8 % too far in and a
        // 24 kHz one twice as far.
        let mut device = Multisampler::new(registry::find("multisampler").expect("in the roster"));
        device.prepare(GATE_RATE, 256);
        device.set_param(multisampler::START, 100.0);
        device.load_sample(0, Some(half_rate_source(96_000)));
        let strike = device
            .strike(0, 0, 60, 1.0, 1.0, Place::CENTRE)
            .expect("a zone with a sample in it");
        assert!(
            (strike.start - 2_400.0).abs() < 1e-6,
            "100 ms into a 24 kHz sample is frame 2 400, not {}",
            strike.start
        );
    }

    #[test]
    fn filingss_spray_is_counted_in_the_sources_own_frames() {
        // ⛔ **CRD18, the same slip in `Wavelyne Granular Player`.** The head and every grain's
        // position are in SOURCE frames; the spray was scaled by the session's
        // rate, so on a 24 kHz clip a 1 s spray reached two seconds.
        let mut device =
            GranularPlayer::new(registry::find("granular_player").expect("in the roster"));
        device.prepare(GATE_RATE, 256);
        device.set_param(granular_player::SPRAY, 1_000.0);
        device.load_sample(0, Some(half_rate_source(240_000)));
        device.head = 120_000.0;
        let mut widest = 0.0_f64;
        for _ in 0..2_000 {
            device.grains = [Grain::default(); MAX_GRAINS];
            device.sow();
            widest = widest.max((device.grains[0].position - 120_000.0).abs());
        }
        assert!(
            widest <= 24_000.0 + 1e-6,
            "a 1 s spray on a 24 kHz clip reached {widest:.0} frames — past one second of it"
        );
        assert!(
            widest > 20_000.0,
            "the presence half: the spray only reached {widest:.0} frames"
        );
    }

    #[test]
    fn filingss_spray_scatters_every_grain_and_not_the_whole_cloud() {
        // ⛔⛔ **SD17: THE GENERATOR WAS RE-SEEDED EVERY BLOCK.** Every block's
        // first draw was therefore the same number, and at 40 grains a second
        // there is at most one grain a block — so every grain drew the same
        // Spray, Pitch Spray and Pan Spray, and the cloud moved by one fixed
        // amount and scattered nothing. ⚠ Read back as where each grain
        // started: position less the distance it has travelled.
        //
        // ▶ `forget` puts the old behaviour back — the seed forgotten before
        // every block, which is exactly what `process` used to do — so the
        // test shows in one run both that the fix scatters and that the old
        // code could not.
        let sown = |forget: bool| -> Vec<f64> {
            let mut device =
                GranularPlayer::new(registry::find("granular_player").expect("in the roster"));
            device.prepare(GATE_RATE, 256);
            device.load_sample(0, Some(flat_source(1 << 17)));
            device.set_param(granular_player::SPRAY, 500.0);
            let mut starts: Vec<f64> = Vec::new();
            for _ in 0..60 {
                if forget {
                    device.seeded = None;
                }
                let _ = play(&mut device, &[], 256);
                for grain in device.grains.iter().filter(|grain| grain.active) {
                    let start = grain.age.mul_add(-grain.step, grain.position);
                    if starts.iter().all(|seen| (seen - start).abs() > 0.5) {
                        starts.push(start);
                    }
                }
            }
            starts
        };
        let starts = sown(false);
        assert!(
            starts.len() >= 8,
            "sixty blocks sowed grains at only {} distinct places: {starts:?}",
            starts.len()
        );
        // ⛔ **The presence half: re-seeded per block, the cloud is ONE
        // place** — the defect this test exists for, reproduced.
        let old = sown(true);
        assert!(
            old.len() <= 1,
            "re-seeding every block still scattered to {} places, so the gate above could not have caught SD17",
            old.len()
        );
    }

    #[test]
    fn the_pitch_macros_route_is_added_off_the_audio_thread() {
        // ⛔⛔ **SD15: `mod_matrix.push` ran in `process`.** The Pitch macro's
        // route was added the first block after the knob moved — a `Vec` that
        // grows, on the audio thread. The allocation gate warms every device up
        // before it arms, so it never saw it. ⚠ The route is now made where
        // the knob moves, and `process` only ever finds it.
        let mut device =
            ModelledSynth::new(registry::find("modelled_synth").expect("in the roster"));
        device.prepare(GATE_RATE, 256);
        assert_eq!(engine_of(&device).patch.engine, EngineKind::Wavetable);
        device.set_param(modelled_synth::PITCH, 50.0);
        let routed = |device: &ModelledSynth| {
            engine_of(device).patch.mod_matrix.iter().any(|route| {
                route.source == ModSource::Lfo1 && route.dest == ModDest::OscAPitch && route.enabled
            })
        };
        assert!(
            routed(&device),
            "moving the Pitch macro left its route for `process` to push"
        );
        let length = engine_of(&device).patch.mod_matrix.len();
        let capacity = engine_of(&device).patch.mod_matrix.capacity();
        let _ = play(&mut device, &[hit(60, 1.0)], 512);
        assert_eq!(engine_of(&device).patch.mod_matrix.len(), length);
        assert_eq!(
            engine_of(&device).patch.mod_matrix.capacity(),
            capacity,
            "`process` grew the modulation matrix"
        );
    }

    /// The engine a prepared `Wavelyne Modelled Synth` plays — TASK-384B: it has none before.
    fn engine_of(device: &ModelledSynth) -> &SynthEngine {
        device
            .engine
            .as_ref()
            .expect("a prepared Wavelyne Modelled Synth has its engine")
    }

    /// The engine a built player of a section plays.
    fn played_by(player: &SectionPlayerVoice) -> &SynthEngine {
        player
            .engine
            .as_ref()
            .expect("a player inside `Players` has its engine")
    }

    /// ⛔ **`type_id` built as `wavelyne-audio`'s graph builds a fresh
    /// device** — the registry's one door, every control, settled — and how
    /// many engines of the shared synth that asked for.
    fn built_as_the_graph_builds(type_id: &str) -> (Box<dyn StockDevice>, usize) {
        let _ = tally::take();
        let Some(mut device) = registry::build(type_id, GATE_RATE, 256) else {
            panic!("{type_id} could not be built");
        };
        let Some(spec) = registry::find(type_id) else {
            panic!("{type_id} is not on the roster");
        };
        for (index, param) in spec.params.iter().enumerate() {
            device.set_param(index, param.default);
        }
        device.settle();
        (device, tally::take())
    }

    #[test]
    fn a_device_builds_only_the_engines_that_sound() {
        // ⛔⛔ **TASK-384B: EIGHT SECTIONS TOOK 153 SECONDS TO BUILD.** One
        // engine of the shared synth is half a second or more (see
        // `fresh_engine`), and a section of four built SIXTEEN — twelve in
        // `new` that `prepare` threw away — while an `Wavelyne Modelled Synth` built two and a
        // `Wavelyne Instrument Rack` nine. ⚠ Counted rather than timed, so a busy machine cannot
        // move it: `tests/a_section_builds_in_a_second.rs` holds the time.
        let Some(spec) = registry::find("section_player") else {
            panic!("muster is not on the roster");
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let players = spec.params[section_player::PLAYERS].default as usize;
        let (mut section, section_player_built) = built_as_the_graph_builds("section_player");
        let (_, modelled_synth_built) = built_as_the_graph_builds("modelled_synth");
        let (_, instrument_rack_built) = built_as_the_graph_builds("instrument_rack");
        // ⚠ A factory instrument is an `Wavelyne Modelled Synth` with its patch pinned.
        let Some(instrument) = crate::secretarium::catalogue().first() else {
            panic!("the factory library is empty");
        };
        let _ = tally::take();
        let factory = registry::build(&instrument.id, GATE_RATE, 256);
        let factory_built = tally::take();
        assert!(factory.is_some(), "{} could not be built", instrument.id);
        assert_eq!(
            [
                section_player_built,
                modelled_synth_built,
                instrument_rack_built,
                factory_built
            ],
            [players, 1, 1, 1],
            "⛔ engines built for [a section of {players}, an Wavelyne Modelled Synth, an Wavelyne Instrument Rack at its defaults, \
             a factory instrument] — each should build the engines it plays and not one more"
        );

        // ⚠ Raising `Players` builds the players it adds, and only those.
        section.set_param(section_player::PLAYERS, 12.0);
        assert_eq!(
            tally::take(),
            12 - players,
            "raising a section to twelve rebuilt players it already had"
        );
        // ⚠ Choosing another engine primes the players it has; it builds none.
        section.set_param(section_player::ENGINE, 3.0);
        assert_eq!(tally::take(), 0, "choosing an engine rebuilt the section");
    }

    /// An `Wavelyne Section Player` of `players`, prepared, with its controls as the panel
    /// leaves them otherwise.
    fn section(players: f64) -> SectionPlayer {
        let mut device =
            SectionPlayer::new(registry::find("section_player").expect("in the roster"));
        device.set_param(section_player::PLAYERS, players);
        device.prepare(GATE_RATE, 256);
        device
    }

    #[test]
    fn a_musters_attack_spread_adds_to_the_patch_and_comes_back_down() {
        // ⛔ **The latent Wavelyne Section Player defect: `attack.max(offset)`, every block.**
        // A MAX rather than a sum means a patch whose own attack is longer than
        // the offsets gets no spread at all, and a max written back into the
        // same field every block is a ratchet — turning Attack Spread down
        // again never brought a player's attack back.
        let mut device = section(4.0);
        device.set_param(section_player::ATTACK_SPREAD, 200.0);
        let _ = play(&mut device, &[], 256);
        // ⚠ The first player is the reference and takes no offset.
        let authored = played_by(&device.players[0]).patch.amp_env.attack;
        for (index, player) in device.players.iter().enumerate().take(4).skip(1) {
            let attack = played_by(player).patch.amp_env.attack;
            assert!(
                (attack - (authored + player.attack)).abs() < 1e-6,
                "player {index}'s attack is {attack}, not the patch's {authored} plus its \
                 offset {}",
                player.attack
            );
        }
        device.set_param(section_player::ATTACK_SPREAD, 0.0);
        let _ = play(&mut device, &[], 256);
        for (index, player) in device.players.iter().enumerate().take(4) {
            let attack = played_by(player).patch.amp_env.attack;
            assert!(
                (attack - authored).abs() < 1e-6,
                "with no spread, player {index} kept an attack of {attack} rather than {authored}"
            );
        }
    }

    #[test]
    fn a_small_section_fans_across_the_whole_width() {
        // ⛔ **The latent Wavelyne Section Player defect: dormant players held the fan.** The
        // offsets were spread across all twelve slots whatever `Players` said,
        // so a section of two put its second player 1/11 of the way across —
        // Width and Timing Spread barely moved a small section at all.
        let mut device = section(2.0);
        device.set_param(section_player::WIDTH, 100.0);
        device.set_param(section_player::TIMING, 60.0);
        let (left, right) = level::pan_gains(-1.0);
        let pan = device.players[1].pan;
        assert!(
            (pan.0 - left).abs() < 1e-9 && (pan.1 - right).abs() < 1e-9,
            "the second of two players sits at {pan:?}, not at the edge of the image"
        );
        // ⚠ Its lateness is 70–100 % of the whole spread, per `draw`.
        let floor = 0.7 * 60.0 * GATE_RATE / 1_000.0;
        #[allow(clippy::cast_precision_loss)]
        let late = device.players[1].late as f64;
        assert!(
            late >= floor - 1.0,
            "the second of two players is {late} frames late, under {floor}"
        );
    }

    // ── TASK-381: the track's wheels ────────────────────────────────────────

    /// A two-second sine at `hz`, as a sampler's source.
    fn sine(hz: f64) -> Arc<SampleData> {
        let lane: Vec<f32> = (0..96_000)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / GATE_RATE;
                #[allow(clippy::cast_possible_truncation)]
                let value = (0.5 * (core::f64::consts::TAU * hz * at).sin()) as f32;
                value
            })
            .collect();
        Arc::new(SampleData::from_lanes(lane.clone(), lane, GATE_RATE))
    }

    /// ⛔ **The period of `signal`, in frames**, by autocorrelation over
    /// `shortest ..= longest`, refined by a parabola between frames.
    fn period(signal: &[f64], shortest: usize, longest: usize) -> f64 {
        let span = signal.len() - longest;
        let score = |lag: usize| -> f64 {
            signal[..span]
                .iter()
                .zip(&signal[lag..lag + span])
                .map(|(a, b)| a * b)
                .sum()
        };
        let mut best = shortest;
        let mut most = f64::MIN;
        for lag in shortest..=longest {
            let at = score(lag);
            if at > most {
                most = at;
                best = lag;
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let lag = best as f64;
        if best == shortest || best == longest {
            return lag;
        }
        let (before, after) = (score(best - 1), score(best + 1));
        let curve = before - 2.0 * most + after;
        if curve.abs() < f64::EPSILON {
            lag
        } else {
            lag + 0.5 * (before - after) / curve
        }
    }

    /// The pitch wheel at `semitones`, at the top of a block.
    fn bend(semitones: f32) -> TimedNote {
        TimedNote {
            frame: 0,
            message: NoteMessage::Channel(crate::device::Expression::Bend {
                semitones,
                position: semitones / 2.0,
            }),
        }
    }

    /// One instrument as the test plays it: built, set and loaded.
    fn instrument(type_id: &str, settings: &[(usize, f64)]) -> Box<dyn StockDevice> {
        let Some(mut device) = registry::build(type_id, GATE_RATE, 256) else {
            panic!("{type_id} did not build");
        };
        for (index, value) in settings {
            device.set_param(*index, *value);
        }
        let slots = registry::find(type_id).map_or(0, |spec| spec.samples.len());
        for slot in 0..slots {
            device.load_sample(slot, Some(sine(441.0)));
        }
        device
    }

    /// ⛔ **The fundamental period of `signal`, in frames** — the FIRST lag
    /// whose autocorrelation is a peak within 60 % of the strongest. ⚠ Not the
    /// strongest itself: a steady tone correlates as well at seven periods as
    /// at one, and comparing the seventh of one render with the sixth of
    /// another is a bend measured wrong by a whole interval.
    fn fundamental(signal: &[f64]) -> f64 {
        let (shortest, longest) = (20_usize, 400_usize);
        let span = signal.len() - longest - 1;
        let scores: Vec<f64> = (0..=longest + 1)
            .map(|lag| {
                if lag < shortest {
                    f64::MIN
                } else {
                    signal[..span]
                        .iter()
                        .zip(&signal[lag..lag + span])
                        .map(|(a, b)| a * b)
                        .sum()
                }
            })
            .collect();
        let most = scores.iter().copied().fold(f64::MIN, f64::max);
        let Some(best) = (shortest + 1..=longest).find(|&lag| {
            scores[lag] >= 0.6 * most
                && scores[lag] >= scores[lag - 1]
                && scores[lag] >= scores[lag + 1]
        }) else {
            #[allow(clippy::cast_precision_loss)]
            return longest as f64;
        };
        let (before, at, after) = (scores[best - 1], scores[best], scores[best + 1]);
        let curve = before - 2.0 * at + after;
        #[allow(clippy::cast_precision_loss)]
        let lag = best as f64;
        if curve.abs() < f64::EPSILON {
            lag
        } else {
            lag + 0.5 * (before - after) / curve
        }
    }

    /// How far `bent` sounds from `straight`, in semitones, by the
    /// fundamental of their settled middles.
    fn moved(straight: &[f64], bent: &[f64]) -> f64 {
        let window = |signal: &[f64]| signal[24_000..36_000].to_vec();
        12.0 * (fundamental(&window(straight)) / fundamental(&window(bent))).log2()
    }

    /// ⛔⛔ **THE PITCH WHEEL BENDS EVERY PITCHED INSTRUMENT, AND A NOTE STRUCK
    /// UNDER A HELD WHEEL STARTS BENT** — TASK-381. Each is played twice from
    /// a fresh build — once in tune, once with the wheel at +2 before the
    /// note — and the second must sound two semitones higher. ▶ Every one of
    /// these ignored `NoteMessage::Channel`, because it did not exist.
    #[test]
    fn the_pitch_wheel_bends_every_pitched_instrument() {
        let held = |note: u8| TimedNote {
            frame: 0,
            message: NoteMessage::on(note, 0.8),
        };
        /// An instrument, the note it plays, and how it is set.
        type Case = (&'static str, u8, Vec<(usize, f64)>);
        let cases: [Case; 8] = [
            ("modelled_synth", 69, Vec::new()),
            ("sampler", 60, Vec::new()),
            (
                "drum_sampler",
                60,
                vec![
                    (drum_sampler::PITCH_ENV, 0.0),
                    (drum_sampler::HOLD, 2_000.0),
                    (drum_sampler::DRIVE, 0.0),
                ],
            ),
            ("drum_machine", 0, Vec::new()),
            ("multisampler", 60, Vec::new()),
            (
                "granular_player",
                60,
                vec![(granular_player::PITCH_SPRAY, 0.0)],
            ),
            (
                "section_player",
                69,
                vec![
                    (section_player::TUNE, 0.0),
                    (section_player::TIMING, 0.0),
                    (section_player::PLAYERS, 2.0),
                ],
            ),
            ("instrument_rack", 69, Vec::new()),
        ];
        let mut wrong = Vec::new();
        for (type_id, note, settings) in cases {
            let root = if type_id == "drum_machine" {
                let device = instrument(type_id, &settings);
                // ⚠ The drum machine's Root Note, its control 0 (`devices::drums`).
                u8::try_from(device.param(0) as usize).unwrap_or(0)
            } else {
                note
            };
            let mut straight = instrument(type_id, &settings);
            let mut bent = instrument(type_id, &settings);
            let heard = play(straight.as_mut(), &[held(root)], 48_000);
            let lifted = play(bent.as_mut(), &[bend(2.0), held(root)], 48_000);
            let semitones = moved(&heard, &lifted);
            if (semitones - 2.0).abs() > 0.1 {
                wrong.push(format!("{type_id} moved {semitones:.3}"));
            }
        }
        assert!(
            wrong.is_empty(),
            "⛔ the wheel at +2 did not bend these two semitones: {wrong:?}"
        );
    }

    /// ⛔ **A held note bends when the wheel moves under it**, and comes back
    /// when the wheel does — on a sampler's read head, the pool's rate.
    #[test]
    fn a_held_sampler_note_bends_and_comes_back() {
        let mut device = instrument("sampler", &[]);
        let struck = [TimedNote {
            frame: 0,
            message: NoteMessage::on(60, 0.8),
        }];
        let before = play(device.as_mut(), &struck, 36_000);
        let during = play(device.as_mut(), &[bend(-2.0)], 36_000);
        let after = play(device.as_mut(), &[bend(0.0)], 36_000);
        let window = |signal: &[f64]| signal[12_000..24_000].to_vec();
        let base = period(&window(&before), 60, 160);
        let down = period(&window(&during), 60, 160);
        let back = period(&window(&after), 60, 160);
        let semitones = 12.0 * (base / down).log2();
        assert!(
            (semitones + 2.0).abs() < 0.1,
            "⛔ the held note moved {semitones:.3} semitones, not −2"
        );
        assert!(
            (back - base).abs() < 0.2,
            "⛔ the wheel came back and the note did not: {base:.2} → {back:.2} frames"
        );
    }

    /// ⛔ **The wheels never reach an allocation, a NaN or a panic** — a bend
    /// that is not finite is refused, and the mod wheel and pressure at either
    /// end leave every instrument's output finite.
    #[test]
    fn the_wheels_at_their_ends_leave_every_instrument_finite() {
        use crate::device::Expression;
        let wheels = [
            bend(f32::NAN),
            bend(f32::INFINITY),
            bend(-96.0),
            TimedNote {
                frame: 10,
                message: NoteMessage::Channel(Expression::Modulation { amount: 1.0 }),
            },
            TimedNote {
                frame: 20,
                message: NoteMessage::Channel(Expression::Pressure { amount: f32::NAN }),
            },
            TimedNote {
                frame: 30,
                message: NoteMessage::on(60, 0.8),
            },
        ];
        for type_id in [
            "modelled_synth",
            "sampler",
            "drum_sampler",
            "drum_machine",
            "multisampler",
            "granular_player",
            "section_player",
            "instrument_rack",
        ] {
            let mut device = instrument(type_id, &[]);
            let heard = play(device.as_mut(), &wheels, 4_096);
            assert!(
                heard.iter().all(|sample| sample.is_finite()),
                "⛔ {type_id} answered a wheel at its end with a non-finite sample"
            );
        }
    }

    /// ⛔⛔ **THE MOD WHEEL'S VIBRATO ROUTE NEVER GROWS THE MATRIX ON THE AUDIO
    /// THREAD** — TASK-381. `process` may push the route only into room
    /// `route_pitch` reserved off the thread: with no room it makes no route
    /// (and allocates nothing); with room it makes one and the matrix's
    /// capacity does not move. ⚠ Checked by capacity, because the counting
    /// allocator lives in another crate's test binary — and the default patch
    /// happens to have room anyway, so that gate alone could not see a push
    /// that grew the matrix.
    #[test]
    fn the_mod_wheel_never_grows_the_patch_matrix_on_the_audio_thread() {
        let Some(spec) = registry::find("modelled_synth") else {
            panic!("crucible is not in the roster");
        };
        let mut device = ModelledSynth::new(spec);
        device.prepare(GATE_RATE, 256);
        let routed =
            |device: &ModelledSynth| {
                engine_of(device).patch.mod_matrix.iter().any(|route| {
                    route.source == ModSource::Lfo1 && route.dest == ModDest::OscAPitch
                })
            };
        assert_eq!(engine_of(&device).patch.engine, EngineKind::Wavetable);
        assert!(!routed(&device), "the default patch already has the route");
        let wheel = [TimedNote {
            frame: 0,
            message: NoteMessage::Channel(crate::device::Expression::Modulation { amount: 1.0 }),
        }];

        // ⚠ A matrix with no room: nothing may be pushed.
        device
            .engine
            .as_mut()
            .expect("a prepared Wavelyne Modelled Synth has its engine")
            .patch_mut()
            .mod_matrix
            .shrink_to_fit();
        let full = engine_of(&device).patch.mod_matrix.capacity();
        let _ = play(&mut device, &wheel, 256);
        assert_eq!(
            engine_of(&device).patch.mod_matrix.capacity(),
            full,
            "⛔ the mod wheel grew the patch's matrix on the audio thread"
        );
        assert!(
            !routed(&device),
            "a route was made where there was no room for one"
        );

        // ⚠ The room `route_pitch` reserves, off the thread, is what it uses.
        device.set_param(modelled_synth::PITCH, 0.0);
        let room = engine_of(&device).patch.mod_matrix.capacity();
        assert!(
            room > engine_of(&device).patch.mod_matrix.len(),
            "no room was reserved"
        );
        let _ = play(&mut device, &wheel, 256);
        assert!(routed(&device), "⛔ the mod wheel made no vibrato route");
        assert_eq!(engine_of(&device).patch.mod_matrix.capacity(), room);
    }
    // ─────────────────────────────────────────────────────────────────────
    // TASK-378 — Freally Handscore's envelopes, on the voice layer
    // ─────────────────────────────────────────────────────────────────────

    /// The control for envelope `k`'s `field`.
    fn env(k: usize, field: usize) -> usize {
        modelled_synth::ENVELOPE_BASE + k * modelled_synth::STRIDE + field
    }

    /// An `Wavelyne Modelled Synth` at the gate rate, with `settings` applied as a project
    /// applies them — after `prepare`, off the audio thread.
    fn modelled_synth_with(settings: &[(usize, f64)]) -> ModelledSynth {
        let Some(spec) = registry::find("modelled_synth") else {
            panic!("crucible is not in the roster");
        };
        let mut device = ModelledSynth::new(spec);
        device.prepare(GATE_RATE, 256);
        for (index, value) in settings {
            device.set_param(*index, *value);
        }
        device.settle();
        device
    }

    /// A note struck at the top of the first block.
    fn struck(note: u8) -> TimedNote {
        TimedNote {
            frame: 0,
            message: NoteMessage::on(note, 0.8),
        }
    }

    /// `frames` through `device` at `context`, `notes` in the first block, the
    /// playhead moving on with the frames when `advancing`.
    fn play_in(
        device: &mut dyn StockDevice,
        notes: &[TimedNote],
        frames: usize,
        context: Context<'static>,
        advancing: bool,
    ) -> (Vec<f64>, Vec<f64>) {
        let block = 256;
        let mut scratch = vec![0.0_f64; block * crate::device::CHANNELS];
        let (mut left, mut right) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
        let mut at = 0;
        while at < frames {
            let take = block.min(frames - at);
            scratch.fill(0.0);
            let mut here = context;
            if advancing {
                #[allow(
                    clippy::cast_precision_loss,
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss
                )]
                let ticks = (at as f64 * context.tempo_bpm / 60.0 * f64::from(context.ppq)
                    / context.sample_rate)
                    .round() as u64;
                here.playhead_ticks = context.playhead_ticks + ticks;
            }
            {
                let (head, rest) = scratch.split_at_mut(block);
                let mut frame = Block {
                    lanes: [&mut head[..take], &mut rest[..take]],
                    notes: if at == 0 { notes } else { &[] },
                    context: here,
                };
                device.process(&mut frame);
            }
            left.extend_from_slice(&scratch[..take]);
            right.extend_from_slice(&scratch[block..block + take]);
            at += take;
        }
        (left, right)
    }

    /// How far a note's pitch wanders over ten 2,048-frame windows, in
    /// semitones, high to low.
    fn wander(x: &[f64]) -> f64 {
        let periods: Vec<f64> = x.chunks_exact(2_048).take(10).map(fundamental).collect();
        let long = periods.iter().copied().fold(f64::MIN, f64::max);
        let short = periods.iter().copied().fold(f64::MAX, f64::min);
        12.0 * (long / short).log2()
    }

    /// ⛔⛔ **EVERY ENVELOPE OFF IS THE ENGINE AS IT WAS, AND NO LAYER IS
    /// BUILT** — so the 1,648 factory instruments nobody shapes sound and cost
    /// exactly what they did. Every envelope control moved but the switch.
    #[test]
    fn every_envelope_off_is_the_engine_as_it_was_and_builds_no_layer() {
        let mut moved = Vec::new();
        for k in 0..ENVELOPES {
            moved.extend([
                (env(k, modelled_synth::DEPTH), -40.0),
                (env(k, modelled_synth::SHAPE_A), 1.0),
                (env(k, modelled_synth::SHAPE_B), 5.0),
                (env(k, modelled_synth::MORPH), 60.0),
                (env(k, modelled_synth::SCALE), 2.0),
                (env(k, modelled_synth::TRIGGER), 2.0),
            ]);
        }
        let mut plain = modelled_synth_with(&[]);
        let mut touched = modelled_synth_with(&moved);
        assert!(
            touched.layer.is_none(),
            "a layer was built with every envelope off"
        );
        let chord = [struck(60), struck(64), struck(67)];
        let a = play_stereo(&mut plain, &chord, 24_000);
        let b = play_stereo(&mut touched, &chord, 24_000);
        assert!(
            a.0.iter().any(|v| v.abs() > 0.01),
            "the engine made no sound"
        );
        assert!(
            a.0.iter()
                .zip(&b.0)
                .chain(a.1.iter().zip(&b.1))
                .all(|(x, y)| x.to_bits() == y.to_bits()),
            "⛔ envelope controls with every envelope off changed the sound"
        );
    }

    /// ⛔ **The layer is built where a control moves, and only for a switch
    /// turned on** — never by `process`.
    #[test]
    fn the_layer_is_built_off_the_audio_thread_the_first_time_an_envelope_is_on() {
        let mut device = modelled_synth_with(&[]);
        assert!(device.layer.is_none());
        device.set_param(env(2, modelled_synth::ON), 1.0);
        assert!(
            device.layer.is_some(),
            "the pitch envelope switched on built no layer"
        );
        assert!(device.envelopes[2].on && !device.envelopes[0].on);
        // ⚠ Prepared again at another rate, it is rebuilt — still before a
        // block is heard.
        device.prepare(96_000.0, 512);
        assert!(device.layer.is_some());
    }

    /// ⛔⛔ **THE VOLUME ENVELOPE SHAPES THE NOTE** — a pluck dies where the
    /// engine's own note sustains, and the note is on the layer.
    #[test]
    fn the_volume_envelope_shapes_the_note() {
        let mut plain = modelled_synth_with(&[]);
        let mut plucked = modelled_synth_with(&[
            (env(0, modelled_synth::ON), 1.0),
            (env(0, modelled_synth::SHAPE_A), 1.0),
        ]);
        let held = play(&mut plain, &[struck(60)], 24_000);
        let shaped = play(&mut plucked, &[struck(60)], 24_000);
        assert!(
            plucked.layer.as_ref().is_some_and(|layer| layer.used()),
            "the note was not on the layer"
        );
        let (sustained, gone) = (rms(&held[19_200..24_000]), rms(&shaped[19_200..24_000]));
        assert!(
            sustained > 0.01,
            "the engine's note was silent: {sustained}"
        );
        assert!(
            gone < 0.05 * sustained,
            "⛔ a pluck still sounds at 0.4 s: {gone} against {sustained}"
        );
        // ⚠ And it is the same note while it lasts — loud at the strike.
        assert!(
            rms(&shaped[240..2_400]) > 0.3 * rms(&held[240..2_400]),
            "the pluck never sounded"
        );
    }

    /// ⛔⛔ **THE FILTER ENVELOPE CLOSES THE NOTE** — a pluck-shaped cutoff,
    /// open at the strike and shut by 0.4 s, and shut as a FILTER shuts: a
    /// high note falls far further than a low one, which no gain could do.
    ///
    /// ⚠ Measured by level against the unshaped note at two pitches rather
    /// than by brightness, because the default patch is a sine — it has no
    /// colour to lose, only a frequency for a low-pass to act on.
    #[test]
    fn the_filter_envelope_closes_the_note() {
        let fallen = |note: u8, window: std::ops::Range<usize>| {
            let mut plain = modelled_synth_with(&[]);
            let mut closing = modelled_synth_with(&[
                (env(1, modelled_synth::ON), 1.0),
                (env(1, modelled_synth::SHAPE_A), 1.0),
            ]);
            let held = play(&mut plain, &[struck(note)], 24_000);
            let shaped = play(&mut closing, &[struck(note)], 24_000);
            rms(&shaped[window.clone()]) / rms(&held[window]).max(1e-12)
        };
        let (open_low, open_high) = (fallen(36, 240..1_200), fallen(84, 240..1_200));
        assert!(
            open_low > 0.7 && open_high > 0.5,
            "⛔ at the strike the filter was not open: {open_low:.3} {open_high:.3}"
        );
        let (low, high) = (fallen(36, 19_200..24_000), fallen(84, 19_200..24_000));
        assert!(low < 0.5, "⛔ shut, a low note kept {low:.3} of its level");
        assert!(
            high < 0.05 * low,
            "⛔ shut, a high note fell no further than a low one ({high:.5} against {low:.5}): a gain, not a filter"
        );
    }

    /// ⛔⛔ **THE PITCH ENVELOPE BENDS THE NOTE** — a swell at 25 % depth
    /// carries A4 six semitones up once it has risen (24 × 0.25).
    #[test]
    fn the_pitch_envelope_bends_the_note() {
        let mut plain = modelled_synth_with(&[]);
        let mut rising = modelled_synth_with(&[
            (env(2, modelled_synth::ON), 1.0),
            (env(2, modelled_synth::DEPTH), 25.0),
            (env(2, modelled_synth::SHAPE_A), 3.0),
        ]);
        let held = play(&mut plain, &[struck(69)], 115_200);
        let shaped = play(&mut rising, &[struck(69)], 115_200);
        // ⚠ After the swell's 1.8 s rise and its 0.2 s hold.
        let window = |x: &[f64]| x[100_800..112_800].to_vec();
        let semitones = 12.0 * (fundamental(&window(&held)) / fundamental(&window(&shaped))).log2();
        assert!(
            (semitones - 6.0).abs() < 0.15,
            "⛔ the swell moved the note {semitones:.3} semitones, not 6"
        );
    }

    /// ⛔⛔ **THE PAN ENVELOPE MOVES THE NOTE** — held at the Init shape's 0.7,
    /// right at +100 % depth and left at −100 %.
    #[test]
    fn the_pan_envelope_moves_the_note() {
        let side = |depth: f64| {
            let mut device = modelled_synth_with(&[
                (env(3, modelled_synth::ON), 1.0),
                (env(3, modelled_synth::DEPTH), depth),
            ]);
            let (left, right) = play_stereo(&mut device, &[struck(60)], 24_000);
            rms(&right[14_400..24_000]) / rms(&left[14_400..24_000]).max(1e-12)
        };
        let (right, left) = (side(100.0), side(-100.0));
        assert!(
            right > 1.6,
            "⛔ +100 % did not move it right: R/L {right:.3}"
        );
        assert!(
            left < 1.0 / 1.6,
            "⛔ −100 % did not move it left: R/L {left:.3}"
        );
    }

    /// ⛔ **A tempo-locked envelope follows the tempo** — a pad's 600 ms attack
    /// (a beat and a fifth at 120 BPM) is half as far up at 60 BPM, and an
    /// unlocked one does not care.
    #[test]
    fn a_tempo_locked_envelope_follows_the_tempo() {
        let at = |bpm: f64, locked: bool| {
            let mut device = modelled_synth_with(&[
                (env(0, modelled_synth::ON), 1.0),
                (env(0, modelled_synth::SHAPE_A), 2.0),
                (env(0, modelled_synth::SYNC), if locked { 1.0 } else { 0.0 }),
            ]);
            let context = Context {
                sample_rate: GATE_RATE,
                tempo_bpm: bpm,
                rolling: true,
                ..Context::default()
            };
            let (left, _) = play_in(&mut device, &[struck(60)], 16_000, context, false);
            rms(&left[13_920..14_880])
        };
        let locked = at(60.0, true) / at(120.0, true);
        let free = at(60.0, false) / at(120.0, false);
        assert!(
            (locked - 0.5).abs() < 0.1,
            "⛔ locked, 60 BPM against 120 was {locked:.3}, not a half"
        );
        assert!(
            (free - 1.0).abs() < 0.02,
            "unlocked, the tempo moved it: {free:.3}"
        );
    }

    /// ⛔ **A per-bar envelope starts again at each bar line** on a key still
    /// down: a pluck sounds again at the next bar (two seconds at 120 BPM in
    /// 4/4), where a retriggered one stays gone.
    #[test]
    fn a_per_bar_envelope_starts_again_at_each_bar_line() {
        let after = |trigger: f64| {
            let mut device = modelled_synth_with(&[
                (env(0, modelled_synth::ON), 1.0),
                (env(0, modelled_synth::SHAPE_A), 1.0),
                (env(0, modelled_synth::TRIGGER), trigger),
            ]);
            let context = Context {
                sample_rate: GATE_RATE,
                rolling: true,
                ..Context::default()
            };
            let (left, _) = play_in(&mut device, &[struck(60)], 100_800, context, true);
            (rms(&left[72_000..91_200]), rms(&left[96_240..98_400]))
        };
        let (before, again) = after(2.0);
        assert!(
            again > 20.0 * before.max(1e-6),
            "⛔ the bar line did not pluck it again: {again} after {before}"
        );
        let (_, retriggered) = after(0.0);
        assert!(
            retriggered < 0.1 * again,
            "a retriggered pluck sounded at the bar: {retriggered}"
        );
    }

    /// ⛔⛔ **TASK-361J ON THE ENVELOPES' PATH**: a factory wavetable preset's
    /// own vibrato — its LFO 1 → pitch route — sounds on the voice layer as it
    /// does on the engine.
    #[test]
    fn a_presets_own_vibrato_plays_on_the_envelopes_path() {
        let Some(spec) = registry::find("modelled_synth") else {
            panic!("crucible is not in the roster");
        };
        let found = crate::secretarium::all()
            .into_iter()
            .find_map(|instrument| {
                let patch = crate::secretarium::patch_for(&instrument);
                (patch.engine == EngineKind::Wavetable
                    && patch.mod_matrix.iter().any(|route| {
                        route.enabled
                            && route.amount.abs() > 0.05
                            && route.source == ModSource::Lfo1
                            && route.dest == ModDest::OscAPitch
                    }))
                .then_some((instrument, patch))
            });
        let Some((instrument, patch)) = found else {
            panic!(
                "⛔ no factory wavetable preset carries its own vibrato — the test proves nothing"
            );
        };
        let run = |shaped: bool| {
            let mut device = ModelledSynth::factory(spec, patch.clone());
            device.prepare(GATE_RATE, 256);
            if shaped {
                // ⚠ The Gate: the level held at one, so only the path changes.
                device.set_param(env(0, modelled_synth::ON), 1.0);
                device.set_param(env(0, modelled_synth::SHAPE_A), 4.0);
            }
            let note = instrument.note;
            let heard = play(&mut device, &[struck(note)], 48_000);
            let on_layer = device.layer.as_ref().is_some_and(|layer| layer.used());
            (wander(&heard[24_000..]), on_layer)
        };
        let (engine, _) = run(false);
        let (layer, used) = run(true);
        assert!(used, "the note was not on the layer");
        assert!(
            engine > 0.05,
            "{} has no vibrato to compare: {engine:.3}",
            instrument.name
        );
        assert!(
            layer > 0.5 * engine,
            "⛔ {}'s own vibrato is gone on the envelopes' path: {layer:.3} against {engine:.3}",
            instrument.name
        );
    }

    /// ⛔⛔ **TASK-381 ON THE ENVELOPES' PATH**: the pitch wheel bends a note
    /// struck under it and a note held while it moves; the mod wheel and
    /// pressure are the Pitch macro's vibrato, as on the engine.
    #[test]
    fn the_wheels_reach_the_envelopes_path() {
        use crate::device::Expression;
        let shaped = || {
            modelled_synth_with(&[
                (env(0, modelled_synth::ON), 1.0),
                (env(0, modelled_synth::SHAPE_A), 4.0),
            ])
        };
        // ⚠ Struck under a wheel held at +2.
        let straight = play(&mut shaped(), &[struck(69)], 48_000);
        let lifted = play(&mut shaped(), &[bend(2.0), struck(69)], 48_000);
        let semitones = moved(&straight, &lifted);
        assert!(
            (semitones - 2.0).abs() < 0.1,
            "⛔ struck under +2 it sounded {semitones:.3}"
        );
        // ⚠ Held, then the wheel moved under it.
        let mut device = shaped();
        let _ = play(&mut device, &[struck(69)], 12_000);
        let during = play(&mut device, &[bend(-2.0)], 36_000);
        let semitones = moved(&straight, &during);
        assert!(
            (semitones + 2.0).abs() < 0.1,
            "⛔ a held note moved {semitones:.3}, not −2"
        );
        // ⚠ The mod wheel and pressure: the vibrato, on the layer.
        let swung = |expression: Expression| {
            let mut device = shaped();
            let wheel = TimedNote {
                frame: 0,
                message: NoteMessage::Channel(expression),
            };
            let heard = play(&mut device, &[wheel, struck(69)], 48_000);
            assert!(device.layer.as_ref().is_some_and(|layer| layer.used()));
            wander(&heard[24_000..])
        };
        let still = swung(Expression::Modulation { amount: 0.0 });
        let wheel = swung(Expression::Modulation { amount: 1.0 });
        let pressed = swung(Expression::Pressure { amount: 1.0 });
        assert!(
            still < 0.15,
            "the note wandered {still:.3} with the wheel down"
        );
        assert!(
            wheel > 0.5,
            "⛔ the mod wheel at full moved nothing on the layer: {wheel:.3}"
        );
        assert!(
            pressed > 0.5,
            "⛔ full pressure moved nothing on the layer: {pressed:.3}"
        );
    }

    /// ⛔ **The panel's door reads what the device reads**: a saved list —
    /// short, out of range or whole — resolves to the envelopes the device
    /// itself holds after taking the same list.
    #[test]
    fn the_panel_reads_the_envelopes_the_device_runs() {
        let saved: Vec<f64> = (0..modelled_synth::COUNT)
            .map(
                |index| match index.checked_sub(modelled_synth::ENVELOPE_BASE) {
                    Some(offset) if offset % modelled_synth::STRIDE == modelled_synth::ON => 1.0,
                    Some(offset) if offset % modelled_synth::STRIDE == modelled_synth::SHAPE_A => {
                        5.0
                    }
                    Some(offset) if offset % modelled_synth::STRIDE == modelled_synth::DEPTH => {
                        250.0
                    }
                    _ => registry::find("modelled_synth")
                        .map_or(0.0, |spec| spec.params[index].default),
                },
            )
            .collect();
        let device = modelled_synth_with(&saved.iter().copied().enumerate().collect::<Vec<_>>());
        assert_eq!(modelled_synth_envelopes(&saved, &[]), device.envelopes);
        assert!(
            modelled_synth_envelopes(&saved, &[])
                .iter()
                .all(|envelope| (envelope.depth - 1.0).abs() < 1e-6),
            "250 % was not held to 100"
        );
        // ⚠ A list from before the envelopes existed: every one off.
        assert!(
            modelled_synth_envelopes(&saved[..modelled_synth::ENVELOPE_BASE], &[])
                .iter()
                .all(|envelope| !envelope.on)
        );
    }

    /// ⛔ **Bar lines fall where the playhead crosses them**, and nowhere while
    /// the transport is stopped.
    #[test]
    fn bar_lines_fall_where_the_playhead_crosses_them() {
        let mut out = [0_usize; MAX_BARS];
        let context = Context {
            sample_rate: 48_000.0,
            tempo_bpm: 120.0,
            ppq: 960,
            rolling: true,
            playhead_ticks: 3_840 * 2 - 96, // a twentieth of a beat before bar 3
            ..Context::default()
        };
        // ⚠ 96 ticks at 120 BPM is 0.05 s: 2,400 frames.
        let mut clock = BarClock::default();
        assert_eq!(bar_lines(&context, 4_096, &mut out, &mut clock), 1);
        assert_eq!(out[0], 2_400);
        let mut clock = BarClock::default();
        assert_eq!(
            bar_lines(&context, 2_400, &mut out, &mut clock),
            0,
            "a bar on the next block's first frame is the next block's"
        );
        let stopped = Context {
            rolling: false,
            ..context
        };
        assert_eq!(bar_lines(&stopped, 4_096, &mut out, &mut clock), 0);
        let on_the_line = Context {
            playhead_ticks: 3_840,
            ..context
        };
        assert_eq!(bar_lines(&on_the_line, 128, &mut out, &mut clock), 1);
        assert_eq!(out[0], 0);
    }

    /// ⛔⛔ **R2-7 (TASK-387): a bar line restarted a per-bar envelope twice.**
    /// The playhead a block is handed is FLOORED to a tick — 25 frames at
    /// 120 BPM — so a block that really starts at 7,661.9 ticks says 7,661 and
    /// finds bar 3's line at frame 475 of 480; the next really starts at
    /// 7,681.1, says 7,680, and finds the same line again at its frame 0.
    /// ⚠ About one bar line in twenty-five at 480-frame blocks.
    #[test]
    fn a_bar_line_restarts_its_envelopes_once_whatever_the_floored_playhead() {
        let mut out = [0_usize; MAX_BARS];
        let block = |playhead_ticks: u64| Context {
            sample_rate: 48_000.0,
            tempo_bpm: 120.0,
            ppq: 960,
            rolling: true,
            playhead_ticks,
            ..Context::default()
        };
        let mut clock = BarClock::default();
        let first = bar_lines(&block(7_661), 480, &mut out, &mut clock);
        assert_eq!((first, out[0]), (1, 475), "bar 3 in the first block");
        let second = bar_lines(&block(7_680), 480, &mut out, &mut clock);
        assert_eq!(
            first + second,
            1,
            "⛔ bar 3's line was crossed {} times",
            first + second
        );
        // ⚠ The next bar is crossed, and a playhead gone back — a loop's lap —
        // crosses bar 3 again.
        assert_eq!(bar_lines(&block(11_510), 480, &mut out, &mut clock), 1);
        assert_eq!(bar_lines(&block(7_661), 480, &mut out, &mut clock), 1);
        assert_eq!(out[0], 475);
    }
    // ── Stage 2: the shapes drawn by hand ─────────────────────────────────

    /// A drawn Volume shape: up at once and held at a quarter while the key
    /// is down — a level no starting shape holds.
    fn a_quarter() -> crate::contour::Shape {
        crate::contour::Shape::dahdsr(0.0, 1.0, 0.0, 1.0, 0.25, 50.0)
    }

    /// The block holding `shape` as envelope `k`'s side `side`.
    fn block_with(k: usize, side: usize, shape: crate::contour::Shape) -> Vec<u8> {
        let mut drawn: Drawn = [[None; 2]; ENVELOPES];
        drawn[k][side] = Some(shape);
        crate::contour::encode_drawn(&drawn)
    }

    /// ⛔⛔ **A DRAWN SHAPE PLAYS WHEN ITS `Shape` CONTROL SAYS *DRAWN*** — and
    /// only then: set to a starting shape, the drawing is kept and not heard.
    #[test]
    fn a_drawn_shape_plays_when_its_shape_control_says_drawn() {
        let level = |choice: f64, state: &[u8]| {
            let mut device = modelled_synth_with(&[
                (env(0, modelled_synth::ON), 1.0),
                (env(0, modelled_synth::SHAPE_A), choice),
            ]);
            assert!(device.load_state(state) || state.is_empty());
            let heard = play(&mut device, &[struck(60)], 24_000);
            rms(&heard[12_000..24_000])
        };
        let block = block_with(0, 0, a_quarter());
        let gate = level(4.0, &[]);
        let drawn = level(modelled_synth::DRAWN as f64, &block);
        let kept = level(0.0, &block);
        assert!(
            (drawn / gate - 0.25).abs() < 0.02,
            "⛔ the drawn quarter played at {:.3} of the gate",
            drawn / gate
        );
        assert!(
            (kept / gate - 0.7).abs() < 0.03,
            "Init with a drawing kept played {:.3}",
            kept / gate
        );
    }

    /// ⛔ **A block that cannot be read is refused whole**, and the device
    /// keeps the drawing it had.
    #[test]
    fn a_block_that_cannot_be_read_leaves_the_drawing_it_had() {
        let mut device = modelled_synth_with(&[
            (env(0, modelled_synth::ON), 1.0),
            (
                env(0, modelled_synth::SHAPE_A),
                modelled_synth::DRAWN as f64,
            ),
        ]);
        assert!(device.load_state(&block_with(0, 0, a_quarter())));
        let had = device.envelopes;
        assert!(!device.load_state(b"{\"version\":1,\"drawn\":{\"amp\":{\"a\":{\"start\":9}}}}"));
        assert!(!device.load_state(b"\x00\x01 not json"));
        assert_eq!(
            device.envelopes, had,
            "⛔ a refused block moved the envelopes"
        );
        assert_eq!(device.envelopes[0].a, a_quarter());
    }

    /// ⛔⛔ **A RECIPE FOR A DRAWN ENVELOPE SAYS SO** — the line is numbers
    /// and cannot hold a drawing, and the device says what it leaves out
    /// rather than dropping it in silence. Pasted elsewhere, the line's
    /// *Drawn* with no drawing plays `Init`.
    #[test]
    fn a_recipe_for_a_drawn_envelope_says_so_rather_than_dropping_it() {
        let mut device = modelled_synth_with(&[
            (env(0, modelled_synth::ON), 1.0),
            (
                env(0, modelled_synth::SHAPE_A),
                modelled_synth::DRAWN as f64,
            ),
        ]);
        assert_eq!(
            device.recipe_leaves_out(),
            None,
            "nothing drawn, nothing left out"
        );
        let block = block_with(0, 0, a_quarter());
        assert!(device.load_state(&block));
        assert_eq!(
            device.recipe_leaves_out(),
            Some("drawnEnvelope"),
            "⛔ the recipe would drop the drawing in silence"
        );
        let saved: Vec<f64> = (0..modelled_synth::COUNT)
            .map(|index| device.param(index))
            .collect();
        assert_eq!(
            modelled_synth_recipe_leaves_out(&saved, &block),
            Some("drawnEnvelope")
        );
        // ⚠ The line itself is still a line, under the chat's 200 characters.
        let line = crate::preset::to_recipe(&device);
        assert!(line.len() < 200, "{line}");
        let recipe = crate::preset::from_recipe(&line).expect("the line reads back");
        let mut pasted = modelled_synth_with(&[]);
        recipe.apply(&mut pasted).expect("it applies");
        pasted.set_param(env(0, modelled_synth::ON), 1.0);
        assert_eq!(
            pasted.envelopes[0].a,
            crate::contour::Starting::Init.shape()
        );
        assert_eq!(pasted.recipe_leaves_out(), None);
        // ⚠ A drawing kept but not in use leaves nothing out.
        device.set_param(env(0, modelled_synth::SHAPE_A), 2.0);
        assert_eq!(device.recipe_leaves_out(), None);
    }

    /// ⛔ **S2-1 (TASK-387): the panel's door read a saved Shape past its last
    /// choice as it stood.** A corrupt or hand-edited project's Shape of 99 is
    /// *Drawn* to the device — `Params::set` clamps it there — so the device
    /// says its recipe leaves the drawing out, and the door said nothing.
    #[test]
    fn the_panels_door_clamps_a_saved_shape_as_the_device_does() {
        let block = block_with(0, 0, a_quarter());
        let mut saved: Vec<f64> = registry::find("modelled_synth")
            .map(|spec| spec.params.iter().map(|param| param.default).collect())
            .unwrap_or_default();
        saved[env(0, modelled_synth::ON)] = 1.0;
        saved[env(0, modelled_synth::SHAPE_A)] = 99.0;
        let mut device =
            modelled_synth_with(&saved.iter().copied().enumerate().collect::<Vec<_>>());
        assert!(device.load_state(&block));
        assert_eq!(device.recipe_leaves_out(), Some("drawnEnvelope"));
        assert_eq!(
            modelled_synth_recipe_leaves_out(&saved, &block),
            device.recipe_leaves_out(),
            "⛔ the panel's door and the device disagree about a Shape of 99"
        );
    }
}
