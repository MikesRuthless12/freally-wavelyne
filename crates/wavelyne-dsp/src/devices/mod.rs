//! ⛔ **The stock devices themselves**, and the one place a `Box<dyn
//! StockDevice>` is made.
//!
//! ## ⛔ Why the indices are constants and there is a test for each
//!
//! A device reads its controls by index on the audio thread, because a string
//! lookup per block per control is a real cost and a `String` is forbidden
//! there anyway. So each device declares `const P_THRESHOLD: usize = 0;` and so
//! on — and each one has a test asserting the constant names the control the
//! registry has at that position. *"When two pieces of code can answer the same
//! question, add a test that they agree."* Reordering a panel without moving
//! the constants would otherwise silently point the threshold knob at the
//! ratio, which is a device that works and is wrong.
//!
//! ## ⚠ What every device in here does the same way
//!
//! - **`prepare` allocates; `process` does not.** Every buffer, every delay
//!   line, every oversampler is sized there and refuses to grow.
//! - **Latency is declared and measured.** [`crate::device::StockDevice::latency_samples`]
//!   is asserted against an impulse for every device by Gate 2 of
//!   `tests/the_gate_suite.rs` — `every_device_declares_the_delay_it_actually_has`.
//! - **A `Mix` control is dry/wet against a DELAY-MATCHED dry**, so a device
//!   with latency at 50 % mix does not comb-filter itself. ⛔ The single most
//!   common bug in a parallel path, and the reason [`DryPath`] exists.

use crate::device::{DeviceSpec, StockDevice};

mod amp;

/// ⛔⛔ **Why control `index` of a `type_id` set to `params` does nothing**, for the devices that
/// say (`StockDevice::idle`), without building one — `registry::idle`'s answer for a rack card.
/// ⚠ Each arm is the very function its device's own `idle` calls, and
/// `tests/every_control_is_heard_or_idle.rs` holds the two to one answer.
pub(crate) fn idle(type_id: &str, params: &Params, index: usize) -> Option<crate::device::Idle> {
    match type_id {
        "guitar_amp" => amp::guitar_amp_idle(params, index),
        "cabinet" => amp::cabinet_idle(params, index),
        "doubler" => doubler::idle_at(params, index),
        _ => None,
    }
}
/// ⛔ `Wavelyne Bass Unison` — a mono-safe reese (TASK-443).
mod bass_unison;
mod character;
/// ⛔ `Wavelyne Lo-Fi`'s face side — the module order and the locks (TASK-654's seams).
pub use character::lo_fi_face;
/// ⛔ Where each of `Wavelyne Lo-Fi`'s live readings sits — its face reads by these (TASK-654).
pub use character::lo_fi_reading;
/// ⛔ `Wavelyne Saturator`'s controls and its one file slot (TASK-641), for the registry.
pub(crate) use character::{SATURATOR_PARAMS, SATURATOR_SAMPLES};
/// ⛔ `Wavelyne Chord Trigger` — one-finger chords (TASK-448). ⚠ Public for its shapes and
/// presets, which a face or a browser reads.
pub mod chord_trigger;
/// ⛔ The console drive — `Wavelyne Channel Strip`'s console stage, the one in the product
/// (M12's TASK-629); any device with an analogue switch runs it, never a second.
mod console;
/// ⛔ `Wavelyne Dispersion Delay` — up to 512 all-pass stages into a tape delay (TASK-462). ⚠
/// Public for its curve, which the face draws from the same design the audio runs.
pub mod dispersion_delay;
/// ⛔ `Wavelyne Doubler` — Freally Handscore's doubler (TASK-415).
mod doubler;
mod drive;
// ⛔ TASK-644/645: the seven drive characters `Wavelyne Phaser` and `Wavelyne
// Filter` share.
pub(crate) mod drive_character;
pub mod drums;
/// ⛔ `Wavelyne Ducker` — Freally Handscore's ducker, keyed by another track (TASK-416).
mod ducker;
mod dynamics;
/// ⛔ TASK-1340.8: Freally Takelight's tuner, as `Wavelyne Tune`.
mod tune;
/// ⛔ Where each of Wavelyne Bus Compressor's live readings sits (TASK-623).
pub use dynamics::bus_compressor_reading;
/// ⛔ Wavelyne Compressor's face side: its readings and its transfer curve (TASK-622).
pub use dynamics::compressor_face;
/// ⛔ `Wavelyne Echo Reverb` — a network of long lines in twenty-two wirings (TASK-651).
mod echo_reverb;
/// ⛔ The one gain computer — the strip's own compressor (TASK-423) is built on
/// it too, so there is never a second knee.
pub(crate) use dynamics::gain_reduction_db;
/// ⛔ Where each of Wavelyne Limiter's live readings sits (TASK-635's face).
pub use dynamics::limiter_reading;
/// ⛔ What Wavelyne Echo Reverb's face reads: its readings' places and its network's wiring
/// (TASK-654) — `wavelyne_app::echoreverbview` reads by these.
pub use echo_reverb::face as echo_reverb_face;
mod echo;
/// ⛔ The echoes' kit: what `Wavelyne Tape Echo` and `Wavelyne Delay` share (TASK-642).
mod echo_kit;
/// ⛔ The modulation matrix a flagship effect carries (TASK-642): `Wavelyne Delay`'s, laid
/// anywhere in a device's controls.
pub(crate) mod mod_matrix;
/// ⛔ **The mixer strip's characters** (TASK-864): how the strip's Heat drives each device whose
/// engine it runs. Each is written in its own device, beside the controls it names.
pub(crate) mod strip_voicing {
    pub(crate) use super::amp::tape_strip_voicing as tape;
    pub(crate) use super::drive::{clipper_strip_voicing as clip, tube_strip_voicing as tube};
    /// ⛔ TASK-867: the strip compressor's sources, each one of `Wavelyne Compressor`'s
    /// styles; and how the strip's Tame drives `Wavelyne Resonance`.
    pub(crate) use super::dynamics::compressor_strip_source as compressor;
    pub(crate) use super::dynamics::CompressorStripSource as CompressorVoicing;
    pub(crate) use super::resonance::strip_voicing as tame;
}
/// ⛔ `Wavelyne Delay`'s choice lists, which the registry spells its controls from (TASK-642).
pub(crate) mod delay_controls {
    pub(crate) use super::time::{
        CHOP_SHAPES, FILTER_ROUTINGS, FILTER_SLOPES, FILTER_STYLES, FILTER_TYPES, TAP_FEEDBACK,
    };
}
/// ⛔ `Wavelyne Pitch Delay`'s face side — the morph's corners and the shapes' targets (TASK-654's
/// seams).
pub use echo::pitch_delay_face;
/// ⛔ Where each of `Wavelyne Pitch Delay`'s live readings sits — its face reads by these
/// (TASK-654).
pub use echo::pitch_delay_reading;
mod eq;
/// ⛔ A listening correction (a headphone's curve) as `Wavelyne EQ`'s own controls, and the
/// equaliser built for one with its latency (TASK-868).
pub use eq::{
    correction_controls as eq_correction_controls, correction_device as eq_correction_device,
    CorrectionBand, CorrectionShape, CORRECTION_BANDS,
};
/// ⛔ `Wavelyne EQ`'s curve from stored controls (the instance list's) and its packed readings
/// (TASK-621).
pub use eq::{curve_from_params as eq_curve, unpack_movement as eq_movement};
/// ⛔ `Wavelyne Glide` — the 808 slide (TASK-449). ⚠ Public for its lane, curves and presets.
pub mod glide;
/// ⛔ `Wavelyne Grain Layers` — samples stacked as rock, read by a drill (TASK-464–466). ⚠ Public
/// for its column, presets and budget, which the app and the face read.
pub mod grain_layers;
/// ⛔ `Wavelyne Groove` and its kit — the named feels (TASK-445–447).
pub mod groove;
pub mod instrument;
/// ⛔ `Wavelyne Kick Carve` — the bass ducked by the kick's own spectrum (TASK-442).
mod kick_carve;
/// ⛔ What the faces of Wavelyne Reverb, Plate, Room and Voice Changer draw from the DSP — their
/// decay and tone curves, the scale, the readings' places (TASK-654).
mod m13b_curves;
pub use m13b_curves::{readings as m13b_readings, space_curves, voice_changer_scale, SpaceCurves};
/// ⛔ What the look samples' time devices draw: each one's own answer to a hit — a reverb's
/// tail and walls, a delay's echoes (TASK-679C).
mod picture;
pub use picture::{
    delay_readings, time_picture, Bands, EarlyTap, Echo, Kind as PictureKind, Picture, COARSE_BINS,
    FINE_S, FLOOR_DB, SHORT_S, SPLITS_HZ, STEP_S,
};
/// ⛔ What an instrument draws: the note it plays, as it sounds now (TASK-679C, the owner's
/// note on the look's samples: instruments need a picture too).
mod notepicture;
pub use notepicture::{note_picture, NotePicture, NOTE_BINS, PLAIN_NOTE};
/// ⛔ What a note device draws: what it does to a played phrase (TASK-679L, the owner,
/// 2026-11-16: every stock device's card and face, all of them).
mod phrasepicture;
pub use phrasepicture::{
    phrase_picture, PhraseNote, PhrasePicture, PHRASE, PHRASE_BEATS, PHRASE_SPAN_BEATS,
};
// ⛔ TASK-644/645: the modulation source `Wavelyne Phaser` and `Wavelyne
// Filter` share.
pub(crate) mod motion;
mod multiband;
mod note;
mod percussion;
/// ⛔ `Wavelyne Resonance` — resonances cut while they ring, and a model of hearing that
/// unmasks (TASK-631, TASK-632). ⚠ Public for its curve, its model and its readings, which the
/// face reads.
pub mod resonance;
mod resonant;
// ⛔ One round-robin cycle per device (Fable Sounds US 8,404,958 B2): `docs/legal/decisions-2026-12-07.md` § 1.
pub(crate) mod robin;
// ⛔ TASK-645: `Wavelyne Filter`'s choice lists, which the roster shows.
pub(crate) use resonant::lists as resonant_lists;
mod reverb;
pub mod sampler;
/// ⛔ `Wavelyne Shaper` — eleven drawn curves played in time (TASK-649). ⚠ Public for its curve
/// model, state block, shapes and controls, which the face and the preset library read.
pub mod shaper;
/// ⛔ `Wavelyne Siren` — four sirens on a rotor, an alarm pattern and a matrix (TASK-461, TASK-463).
/// ⚠ Public for its block and its presets, which the app and the face read.
pub mod siren;
mod space;
mod spectral;
mod stereo;
/// ⛔ `Wavelyne Storm` — rain, thunder and wind on a storm map (TASK-467–469). ⚠ Public for its
/// map, presets and layers, which the app and the face read.
pub mod storm;
/// ⛔ `Wavelyne Stutter`'s face side — its bank as a grid and the editor's moves (TASK-654).
pub use character::stutter_face;
/// ⛔ `Wavelyne Sub` — a tracking sub, a band sub, Tone and Steady (TASK-605–607).
mod sub;
/// ⛔ Where each of Wavelyne Sub's live readings sits — `wavelyne_app::subview` reads by these.
pub use sub::reading as sub_reading;
/// ⛔ TASK-1340.8: where Wavelyne Tune's readings sit, for its face's reader.
pub use tune::reading as tune_reading;
mod time;
mod timeline;
/// ⛔ `Wavelyne Voice Changer` — pitch and formant apart, a scale snap and a MIDI monotone, on
/// M6's pitch engine's live path (TASK-650).
mod voice_changer;
mod wash;
/// ⛔ `Wavelyne Wavetable` — the flagship synth, hosting `wavelyne_wavetable` (TASK-661). ⚠
/// Public for its controls, slots and tables, which the face and later builders read.
pub mod wavetable;
/// ⛔ `Wavelyne Width` — three bands widened, the mono sum untouched (TASK-608–610).
mod width;

/// ⛔ **The factory.** See [`crate::registry::build`], which is the only caller.
pub(crate) fn construct(spec: &'static DeviceSpec) -> Option<Box<dyn StockDevice>> {
    Some(match spec.type_id {
        "eq" => Box::new(eq::EqDevice::new(spec)) as Box<dyn StockDevice>,
        "channel_strip" => Box::new(eq::ChannelStrip::new(spec)),
        "program_eq" => Box::new(eq::ProgramEq::new(spec)),
        "compressor" => Box::new(dynamics::Compressor::new(spec)),
        "bus_compressor" => Box::new(dynamics::BusCompressor::new(spec)),
        "multiband" => Box::new(multiband::Multiband::new(spec)),
        "gate" => Box::new(dynamics::Gate::new(spec)),
        "ducker" => Box::new(ducker::WavelyneDucker::new(spec)),
        "tune" => Box::new(tune::WavelyneTune::new(spec)),
        "siren" => Box::new(siren::Siren::new(spec)),
        "dispersion_delay" => Box::new(dispersion_delay::DispersionDelay::new(spec)),
        "kick_carve" => Box::new(kick_carve::KickCarve::new(spec)),
        "bass_unison" => Box::new(bass_unison::BassUnison::new(spec)),
        "sub" => Box::new(sub::Sub::new(spec)),
        "width" => Box::new(width::Width::new(spec)),
        "groove" => Box::new(groove::Groove::new(spec)),
        "groove_kit" => Box::new(groove::GrooveKit::new(spec)),
        "chord_trigger" => Box::new(chord_trigger::ChordTrigger::new(spec)),
        "glide" => Box::new(glide::Glide::new(spec)),
        "grain_layers" => Box::new(grain_layers::GrainLayers::new(spec)),
        "limiter" => Box::new(dynamics::Limiter::new(spec)),
        "transient_shaper" => Box::new(dynamics::TransientShaper::new(spec)),
        "de_esser" => Box::new(dynamics::DeEsser::new(spec)),
        "clipper" => Box::new(drive::Clipper::new(spec)),
        "tube_saturator" => Box::new(drive::TubeSaturator::new(spec)),
        "drive" => Box::new(drive::Drive::new(spec)),
        "wavefolder" => Box::new(drive::Wavefolder::new(spec)),
        "delay" => Box::new(time::Delay::new(spec)),
        "phaser" => Box::new(time::Phaser::new(spec)),
        "filter" => Box::new(resonant::Filter::new(spec)),
        "utility" => Box::new(stereo::Utility::new(spec)),
        "reverb" => Box::new(reverb::Reverb::new(spec)),
        "plate" => Box::new(reverb::Plate::new(spec)),
        "spring" => Box::new(reverb::SpringDevice::new(spec)),
        "tape_echo" => Box::new(echo::TapeEcho::new(spec)),
        "pitch_delay" => Box::new(echo::PitchDelay::new(spec)),
        "granular_wash" => Box::new(wash::GranularWash::new(spec)),
        "flanger" => Box::new(echo::Flanger::new(spec)),
        "chorus" => Box::new(echo::Chorus::new(spec)),
        "doubler" => Box::new(doubler::WavelyneDoubler::new(spec)),
        "tape" => Box::new(amp::Tape::new(spec)),
        "amp_head" => Box::new(amp::AmpHead::new(spec)),
        "cabinet" => Box::new(amp::Cabinet::new(spec)),
        "guitar_amp" => Box::new(amp::GuitarAmp::new(spec)),
        "arpeggiator" => Box::new(note::Arpeggiator::new(spec)),
        "velocity" => Box::new(note::Velocity::new(spec)),
        "note_length" => Box::new(note::NoteLength::new(spec)),
        "randomizer" => Box::new(note::Randomizer::new(spec)),
        "note_echo" => Box::new(note::NoteEcho::new(spec)),
        "scale" => Box::new(note::Scale::new(spec)),
        "chord_builder" => Box::new(note::ChordBuilder::new(spec)),
        "humanizer" => Box::new(note::Humanizer::new(spec)),
        "strummer" => Box::new(note::Strummer::new(spec)),
        "phrase_mutate" => Box::new(note::PhraseMutate::new(spec)),
        "fill_builder" => Box::new(note::FillBuilder::new(spec)),
        "voice_leading" => Box::new(note::VoiceLeading::new(spec)),
        "groove_extract" => Box::new(note::GrooveExtract::new(spec)),
        "auto_comp" => Box::new(note::AutoComp::new(spec)),
        "drums" => Box::new(percussion::Drums::new(spec)),
        "cymbals" => Box::new(percussion::Cymbals::new(spec)),
        "fm_percussion" => Box::new(percussion::FmPercussion::new(spec)),
        "section_compressor" => Box::new(timeline::SectionCompressor::new(spec)),
        "smart_gate" => Box::new(timeline::SmartGate::new(spec)),
        "ducking_delay" => Box::new(timeline::DuckingDelay::new(spec)),
        "saturator" => Box::new(character::Saturator::new(spec)),
        "lo_fi" => Box::new(character::LoFi::new(spec)),
        "stutter" => Box::new(character::Stutter::new(spec)),
        "radio" => Box::new(character::Radio::new(spec)),
        "resonator" => Box::new(space::Resonator::new(spec)),
        "room" => Box::new(space::Room::new(spec)),
        "transient_split" => Box::new(spectral::TransientSplit::new(spec)),
        "resynth" => Box::new(spectral::Resynth::new(spec)),
        "modelled_synth" => Box::new(instrument::ModelledSynth::new(spec)),
        "sampler" => Box::new(instrument::Sampler::new(spec)),
        "drum_sampler" => Box::new(instrument::DrumSampler::new(spec)),
        "drum_machine" => Box::new(drums::DrumMachine::new(spec)),
        "granular_player" => Box::new(instrument::GranularPlayer::new(spec)),
        "multisampler" => Box::new(instrument::Multisampler::new(spec)),
        "noise_reduction" => Box::new(spectral::NoiseReduction::new(spec)),
        "range_avoid" => Box::new(note::RangeAvoid::new(spec)),
        "mpe_shaper" => Box::new(note::MpeShaper::new(spec)),
        "harmony" => Box::new(spectral::Harmony::new(spec)),
        "midi_modulator" => Box::new(timeline::MidiModulator::new(spec)),
        "section_player" => Box::new(instrument::SectionPlayer::new(spec)),
        "instrument_rack" => Box::new(instrument::InstrumentRack::new(spec)),
        "storm" => Box::new(storm::Storm::new(spec)),
        "wavetable" => Box::new(wavetable::Wavetable::new(spec)),
        "resonance" => Box::new(resonance::Resonance::new(spec)),
        "voice_changer" => Box::new(voice_changer::VoiceChanger::new(spec)),
        "echo_reverb" => Box::new(echo_reverb::EchoReverb::new(spec)),
        "shaper" => Box::new(shaper::Shaper::new(spec)),
        _ => return None,
    })
}

/// ⛔ **The tempo-sync divisions every delay offers**, in quarter notes, in
/// their Sync selectors' order.
///
/// ⚠ Index 0 is Free, which reads the device's Time control instead. ⛔ **One
/// table, read by `Wavelyne Delay`, `Wavelyne Tape Echo`, `Wavelyne Pitch Delay` and `Wavelyne Flanger`**, because a producer
/// switching between two delays expects a dotted eighth to be a dotted eighth.
/// It used to be written out twice — once in `time.rs`, once in `echo.rs` —
/// each with a comment saying the other was the same table.
pub(crate) const DIVISIONS: [f64; 8] = [0.0, 0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 1.0, 2.0, 4.0];

/// ⛔⛔ **What a feedback loop writes back, bounded — CRD14.**
///
/// ▶ `Wavelyne Delay`'s feedback reaches 110 % and `Wavelyne Chorus`'s fed-back sum used to grow
/// with its voice count, and nothing in either loop stopped it: every pass a
/// little louder than the last until the line held infinities and then NaN —
/// and a NaN in a feedback loop never leaves. Below full scale this is the
/// identity, so a clean loop stays clean; above it, a tanh knee with a
/// continuous slope that can never pass 1.5 — so a loop past unity
/// self-oscillates at a level rather than running away. ⚠ And a non-finite
/// sample is written back as silence: one bad sample from upstream is one bad
/// sample, not a line that answers NaN until it is rebuilt.
pub(crate) fn bound_feedback(sample: f64) -> f64 {
    /// Where the knee starts.
    const KNEE: f64 = 1.0;
    /// How far above it the loop can ever get.
    const ROOM: f64 = 0.5;
    if !sample.is_finite() {
        return 0.0;
    }
    let magnitude = sample.abs();
    if magnitude <= KNEE {
        sample
    } else {
        ROOM.mul_add(((magnitude - KNEE) / ROOM).tanh(), KNEE)
            .copysign(sample)
    }
}

/// ⚠ **The rate a device prepares at**: the host's, or 48 kHz when the host's is no rate at all
/// (zero, negative or not finite) — so nothing downstream divides by it.
#[must_use]
pub(crate) fn usable_rate(sample_rate: f64) -> f64 {
    if sample_rate.is_finite() && sample_rate > 0.0 {
        sample_rate
    } else {
        48_000.0
    }
}

/// How many frames of each lane [`Narrowed`] hands its core at once.
const NARROWED_PIECE: usize = 256;

/// ⛔⛔ **Freally Handscore's `f32` DSP on the graph's `f64` lanes — the one
/// carrier.** `Wavelyne Granular Wash` (TASK-378), `Wavelyne EQ` and `Wavelyne Channel Strip`
/// and `Wavelyne Utility` (TASK-411), `Wavelyne Doubler` (TASK-415) and the
/// strip's Granular (TASK-423) each run an `f32` core, and each carried its
/// lanes across with its own copy of this loop (425.1's `/simplify`).
///
/// ▶ A host block of any length passes through two arrays that never grow, a
/// piece at a time: each `f64` narrowed to `f32`, the piece run, and widened
/// back — exact both ways for anything that arrived as `f32`, which is every
/// sample the render graph hands a chain's first device. ⚠ The pieces are the
/// 256 frames every copy used, so each core is handed exactly the calls it
/// always was.
pub(crate) struct Narrowed {
    /// The left lane's piece.
    left: [f32; NARROWED_PIECE],
    /// The right lane's.
    right: [f32; NARROWED_PIECE],
}

impl Narrowed {
    /// Two empty pieces.
    pub(crate) const fn new() -> Self {
        Self {
            left: [0.0; NARROWED_PIECE],
            right: [0.0; NARROWED_PIECE],
        }
    }

    /// ⛔ **The pair through `core`, every sample widened back.** The audio
    /// thread: nothing allocated.
    pub(crate) fn run(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        core: impl FnMut(&mut [f32], &mut [f32]),
    ) {
        self.carry(left, right, core, false);
    }

    /// ⛔ **The pair through `core`, only what it changed written back** — so
    /// a sample the core left alone passes bit for bit, a `-0.0` or an `f64`
    /// no `f32` can hold included (the doubler at a Mix of zero).
    pub(crate) fn run_keeping_untouched(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        core: impl FnMut(&mut [f32], &mut [f32]),
    ) {
        self.carry(left, right, core, true);
    }

    /// Both doors: a piece at a time, narrowed, run and widened.
    fn carry(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        mut core: impl FnMut(&mut [f32], &mut [f32]),
        only_changed: bool,
    ) {
        let frames = left.len().min(right.len());
        let mut at = 0;
        while at < frames {
            let take = NARROWED_PIECE.min(frames - at);
            let (lane_left, lane_right) = (&mut left[at..at + take], &mut right[at..at + take]);
            narrow(&mut self.left[..take], lane_left);
            narrow(&mut self.right[..take], lane_right);
            core(&mut self.left[..take], &mut self.right[..take]);
            widen(lane_left, &self.left[..take], only_changed);
            widen(lane_right, &self.right[..take], only_changed);
            at += take;
        }
    }
}

/// `lane`, narrowed into `piece`.
fn narrow(piece: &mut [f32], lane: &[f64]) {
    for (slot, sample) in piece.iter_mut().zip(lane) {
        #[allow(clippy::cast_possible_truncation)]
        let narrowed = *sample as f32;
        *slot = narrowed;
    }
}

/// `piece` widened back into `lane`: every sample, or with `only_changed`
/// only those no longer the lane's own narrowed.
fn widen(lane: &mut [f64], piece: &[f32], only_changed: bool) {
    for (sample, new) in lane.iter_mut().zip(piece) {
        #[allow(clippy::cast_possible_truncation)]
        let was = *sample as f32;
        if !only_changed || new.to_bits() != was.to_bits() {
            *sample = f64::from(*new);
        }
    }
}

/// ⛔ **The furthest a wheel may bend**, in semitones either way — eight
/// octaves, past any bend range a controller offers. ⚠ A bound, so a bend from
/// a corrupt source cannot ask a read head for a rate of `2^1000`.
const MAX_BEND_SEMITONES: f32 = 96.0;

/// ⛔⛔ **HOW NEAR CENTRE A BEND IS THE WHEEL AT REST — R2-1 (TASK-387).**
///
/// ▶ **One step of a fourteen-bit wheel took every sampler voice off the
/// native road.** A wheel resting a step off centre — 2/8,192 of a semitone at
/// the default ±2 — is a rate of 1.000 014, and any rate that is not exactly
/// one stretches the read head's kernel (`crate::sample`): measured, a busy
/// kit went from 84 µs a 128-frame block to 3,087, 703 blocks of 1,125 over
/// the budget, for a bend nobody can hear.
///
/// ⚠ **A sixty-fourth of a semitone, 1.6 cents**: a third of the smallest
/// pitch step an ear tells apart, so snapping under it to exactly nothing is
/// silent, and stepping out of it is a 1.6-cent move nobody hears either. It
/// covers a step of the wheel at every range up to [`MAX_BEND_SEMITONES`]
/// (96/8,192 is 0.012), and at the default ±2 it is 64 steps of 8,192 — less
/// than one percent of the wheel's travel either way.
const BEND_DEAD_ZONE: f32 = 1.0 / 64.0;

/// ⛔⛔ **WHERE THE TRACK'S WHEELS ARE, AS ONE INSTRUMENT HOLDS THEM** —
/// TASK-381.
///
/// ▶ Channel-wide expression ([`crate::device::Expression`]) arrives once per
/// move and holds until the next, so an instrument keeps the last of each —
/// which is what makes a note struck while the wheel is held start bent.
///
/// ⚠ **Kept across [`crate::device::StockDevice::reset`]**: a reset empties
/// buffers, and the wheel under the producer's thumb has not moved. ⚠ A value
/// that is not finite is refused, not stored: one bad number would bend every
/// later note to NaN.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Wheels {
    /// The pitch wheel, in semitones.
    pub(crate) bend: f32,
    /// The mod wheel, `0.0 ..= 1.0`.
    pub(crate) modulation: f32,
    /// Channel pressure, `0.0 ..= 1.0`.
    pub(crate) pressure: f32,
}

impl Wheels {
    /// ⛔ **One expression, taken in.** Answers whether the BEND moved, which
    /// is the one a pitched device has to re-tune for.
    ///
    /// ⛔ A bend inside [`BEND_DEAD_ZONE`] is the wheel at rest, exactly: a
    /// `+0.0`, whose ratio is exactly one.
    pub(crate) fn hear(&mut self, expression: crate::device::Expression) -> bool {
        use crate::device::Expression;
        match expression {
            Expression::Bend { semitones, .. } if semitones.is_finite() => {
                let bend = if semitones.abs() < BEND_DEAD_ZONE {
                    0.0
                } else {
                    semitones.clamp(-MAX_BEND_SEMITONES, MAX_BEND_SEMITONES)
                };
                let moved = (bend - self.bend).abs() > f32::EPSILON;
                self.bend = bend;
                return moved;
            }
            Expression::Modulation { amount } if amount.is_finite() => {
                self.modulation = amount.clamp(0.0, 1.0);
            }
            Expression::Pressure { amount } if amount.is_finite() => {
                self.pressure = amount.clamp(0.0, 1.0);
            }
            // ⚠ A controller (TASK-449's handshake) moves no wheel an instrument holds.
            Expression::Bend { .. }
            | Expression::Modulation { .. }
            | Expression::Pressure { .. }
            | Expression::Controller { .. } => {}
        }
        false
    }

    /// ⛔ **Every channel-wide message of a block, taken in** — for a device
    /// whose engines each walked the block's moves themselves, so the next
    /// block starts where this one left the wheels.
    pub(crate) fn hear_all(&mut self, notes: &[crate::device::TimedNote]) {
        for note in notes {
            if let crate::device::NoteMessage::Channel(expression) = note.message {
                self.hear(expression);
            }
        }
    }

    /// ⛔ **The bend as a ratio of rates** — what a read head or an oscillator
    /// multiplies its own by. `1.0` at rest.
    pub(crate) fn ratio(self) -> f64 {
        (f64::from(self.bend) / 12.0).exp2()
    }
}

/// ⛔ **Every control's current value, by index.**
///
/// ⚠ Clamped on the way in, once, by [`crate::device::ParamSpec::clamp`] — so
/// nothing downstream has to re-check and the readout and the DSP cannot
/// disagree about what a knob at its end is set to.
#[derive(Clone, Debug)]
pub(crate) struct Params {
    /// What the controls are.
    spec: &'static DeviceSpec,
    /// Where they are.
    values: Vec<f64>,
}

impl Params {
    /// Every control at its default.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            spec,
            values: spec.defaults(),
        }
    }

    /// What it describes.
    pub(crate) const fn spec(&self) -> &'static DeviceSpec {
        self.spec
    }

    /// Move one. ⚠ An index this device does not have is ignored: it arrives
    /// from a `.wavelyne` file written by another version.
    pub(crate) fn set(&mut self, index: usize, value: f64) {
        let Some(param) = self.spec.params.get(index) else {
            return;
        };
        if let Some(slot) = self.values.get_mut(index) {
            *slot = param.clamp(value);
        }
    }

    /// Read one. ⚠ An index that is not there answers zero rather than
    /// panicking, for the same reason.
    pub(crate) fn get(&self, index: usize) -> f64 {
        self.values.get(index).copied().unwrap_or(0.0)
    }

    /// Read one as a whole number — a selector, a count, a factor.
    pub(crate) fn index_at(&self, index: usize) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let rounded = self.get(index).round().max(0.0) as usize;
        rounded
    }

    /// Read one as a switch. ⚠ Every two-state control in this crate is
    /// `["Off", "On"]`, so index 1 is on. Asserted per device.
    pub(crate) fn on(&self, index: usize) -> bool {
        self.index_at(index) >= 1
    }
}

/// ⛔ **A dry path delayed to match a wet one.**
///
/// ▶ **Why a device with latency cannot just keep its input around.** A `Mix`
/// control blends the processed signal against the unprocessed one. If the
/// processing is late by even a handful of samples — an oversampler, a
/// look-ahead, a linear-phase filter — then a 50 % blend is a comb filter with
/// its first notch at half the latency, and the device sounds thin in a way its
/// panel gives no clue about. ⚠ It is the single most common bug in a parallel
/// path and it is invisible at 100 % wet, which is where everybody tests.
#[derive(Clone, Debug, Default)]
pub(crate) struct DryPath {
    /// The line.
    buffer: Vec<f64>,
    /// Write cursor.
    cursor: usize,
    /// How far back to read.
    delay: usize,
}

impl DryPath {
    /// ⛔ **A path delayed by exactly `delay` samples**, ready to tick — for a
    /// device whose latency is fixed at construction, like an STFT's frame.
    pub(crate) fn delayed(delay: usize) -> Self {
        let mut path = Self::default();
        path.prepare(delay + 1);
        path.set_delay(delay);
        path
    }

    /// A path able to hold `max_delay` samples.
    pub(crate) fn prepare(&mut self, max_delay: usize) {
        self.buffer = vec![0.0; max_delay.max(1).next_power_of_two()];
        self.cursor = 0;
        self.delay = 0;
    }

    /// Match the wet path's latency. ⚠ Clamped to what was reserved rather than
    /// growing, which would allocate on the audio thread.
    pub(crate) fn set_delay(&mut self, delay: usize) {
        self.delay = delay.min(self.buffer.len().saturating_sub(1));
    }

    /// Empty it.
    pub(crate) fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.cursor = 0;
    }

    /// Put one sample in and take the delayed one out.
    pub(crate) fn tick(&mut self, sample: f64) -> f64 {
        if self.buffer.is_empty() {
            return sample;
        }
        let mask = self.buffer.len() - 1;
        self.buffer[self.cursor] = sample;
        let read = (self.cursor + self.buffer.len() - self.delay) & mask;
        self.cursor = (self.cursor + 1) & mask;
        self.buffer[read]
    }
}

/// ⛔ **A multi-rate wow and flutter generator**, shared by `Wavelyne Tape Echo`, `Wavelyne Tape`
/// and `Wavelyne Lo-Fi` — ⚠ one per device, advanced once a frame for both channels,
/// because both channels ride the same transport.
///
/// ⚠ **One generator, because a machine is a machine.** A tape echo and a tape
/// saturator are the same transport with different things hanging off it; two
/// generators would be two answers to what 20 % wow sounds like, found by
/// putting both on a track.
///
/// ▶ **One rate is not tape.** A capstan's own rotation, the pinch roller, the
/// reel and the scrape of the tape over the head are four different periods, and
/// what a listener hears as "wow and flutter" is their sum. A single sine gives
/// a vibrato, which is the sound of an emulation rather than of a machine.
///
/// ⚠ § 2 asks `Wavelyne Tape Echo` for a flutter spectrum peaking at **6 Hz ±0.5** — that is
/// the second rate below, and it is the one the Flutter control scales.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Wobble {
    /// Where each component has got to, in cycles.
    phase: [f64; 4],
}

/// The four rates, in hertz. ⚠ Mutually irrational-ish, so the sum never
/// repeats on a period anybody can hear.
const WOBBLE_RATES: [f64; 4] = [0.61, 6.0, 17.3, 41.7];

/// How much of the total each rate contributes.
///
/// ⛔ **The first is wow; the other three are flutter and scrape.** The Wow
/// control scales the slow one and the Flutter control the three fast ones.
///
/// ⛔⛔ **It used to be "in pairs" — and the pair put the 6 Hz under WOW.** The
/// note on [`Wobble`] says § 2's 6 Hz flutter peak is the one the Flutter
/// control scales; the code scaled it by Wow, so turning Flutter off kept the
/// 6 Hz warble and turning Wow off lost it.
/// `the_six_hertz_flutter_answers_to_the_flutter_control`.
const WOBBLE_WEIGHTS: [f64; 4] = [1.0, 0.55, 0.22, 0.09];

/// How many of [`WOBBLE_RATES`] are wow; the rest are flutter.
const WOW_RATES: usize = 1;

impl Wobble {
    /// Advance one sample and answer the displacement, `-1.0 ..= 1.0`.
    pub(crate) fn advance(&mut self, wow: f64, flutter: f64, sample_rate: f64) -> f64 {
        self.advance_scaled(wow, flutter, sample_rate, 1.0)
    }

    /// ⛔ **The same transport running `rate_scale` times as fast** — for a
    /// medium whose mechanism turns at a different speed (`Wavelyne Lo-Fi`'s record
    /// against its tape). At a scale of one this is [`Self::advance`] exactly.
    pub(crate) fn advance_scaled(
        &mut self,
        wow: f64,
        flutter: f64,
        sample_rate: f64,
        rate_scale: f64,
    ) -> f64 {
        let mut total = 0.0;
        for (index, rate) in WOBBLE_RATES.iter().enumerate() {
            self.phase[index] = (self.phase[index] + rate * rate_scale / sample_rate).fract();
            let depth = if index < WOW_RATES { wow } else { flutter };
            total +=
                WOBBLE_WEIGHTS[index] * depth * (core::f64::consts::TAU * self.phase[index]).sin();
        }
        let sum: f64 = WOBBLE_WEIGHTS.iter().sum();
        total / sum
    }

    /// Put every component back at the start.
    pub(crate) fn reset(&mut self) {
        self.phase = [0.0; 4];
    }

    /// ⛔ **The same transport, each component started its own way round** — `turn` of a turn
    /// times a different multiple each, so the sum is a different wave of the same spectrum: the
    /// decorrelated right side of `Wavelyne Lo-Fi`'s Drift (TASK-647). ⚠ A turn of zero is
    /// [`Self::default`].
    pub(crate) fn turned(turn: f64) -> Self {
        let mut phase = [0.0; 4];
        for (index, slot) in phase.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let multiple = (index as f64).mul_add(0.618, 1.0);
            *slot = (turn * multiple).rem_euclid(1.0);
        }
        Self { phase }
    }
}

/// ⛔ **How long a smoothed control takes to get most of the way there**, in
/// seconds — the time constant every effect's glide uses unless it says
/// otherwise.
///
/// ⚠ **Five milliseconds, and the number is a floor as much as a feel.** It is
/// long enough that a step — a host's automation arrives once a period — is a
/// slope rather than a click, and it is FASTER than any glide it replaced: the
/// block-counted one was four periods, 5 ms at a 64-frame period and 43 ms at
/// 512, so no control a producer moves arrives later than it used to at any
/// period the product runs.
pub(crate) const GLIDE_S: f64 = 0.005;

/// A parameter that must not step, because a producer is dragging it.
///
/// ⛔⛔ **CRD16 — PER SAMPLE, IN SECONDS.**
///
/// ▶ **It used to be per BLOCK only**: a time constant counted in blocks and
/// stepped once per block. So the same control glided in 10 ms at a 128-frame
/// period and 43 ms at 512, the output of every device changed with how the
/// host split the stream, and the value moved in a staircase of block-length
/// steps. [`Self::seconds`] states the time in SECONDS, is re-solved for the
/// running rate by [`Self::prepare`], and is advanced once per SAMPLE — one
/// multiply-add a control, for a glide that is the same on every machine.
///
/// ⚠ The per-block kind is gone: the instruments moved over too (SD13), and
/// a constructor nothing calls is one somebody reaches for by mistake.
///
/// ⛔ And a glide from the DEFAULT after every build was the other half of
/// CRD16: see [`crate::device::StockDevice::settle`] and
/// [`crate::registry::build_with`].
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Smoothed {
    /// Where it is.
    current: f64,
    /// Where it is going.
    target: f64,
    /// The coefficient per sample.
    coefficient: f64,
    /// ⛔ The time constant in seconds, re-solved for the rate by
    /// [`Self::prepare`]. ⚠ Zero — a `Default` — is a value that jumps.
    seconds: f64,
}

impl Smoothed {
    /// ⛔ **Reaches 63 % of a move in `seconds`**,
    /// whatever the block size. Solved for 48 kHz until [`Self::prepare`]
    /// says otherwise.
    pub(crate) fn seconds(value: f64, seconds: f64) -> Self {
        let mut smoothed = Self {
            current: value,
            target: value,
            coefficient: 0.0,
            seconds: seconds.max(f64::MIN_POSITIVE),
        };
        smoothed.prepare(48_000.0);
        smoothed
    }

    /// ⛔ The per-sample kind at [`GLIDE_S`] — what every effect's Mix, Output
    /// and Makeup use.
    pub(crate) fn glide(value: f64) -> Self {
        Self::seconds(value, GLIDE_S)
    }

    /// Re-solve the per-sample coefficient for `sample_rate`.
    pub(crate) fn prepare(&mut self, sample_rate: f64) {
        if self.seconds > 0.0 {
            self.coefficient = (-1.0 / (self.seconds * sample_rate.max(1.0))).exp();
        }
    }

    /// Aim somewhere.
    pub(crate) const fn set(&mut self, target: f64) {
        self.target = target;
    }

    /// Go there now. For a preset recall, where a slide would be wrong.
    pub(crate) const fn jump(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    /// ⛔ **Standing at `value` and going nowhere** — so a caller can leave a
    /// multiply by it out and hand its samples back bit for bit (425.2:
    /// `Wavelyne EQ`'s gain past its core's ±24 dB, at unity).
    pub(crate) fn rests_at(&self, value: f64) -> bool {
        self.current == value && self.target == value
    }

    /// Where it is now, without moving it.
    pub(crate) const fn now(&self) -> f64 {
        self.current
    }

    /// Advance one SAMPLE and answer where it is.
    ///
    /// ⛔ **And LAND.** A one-pole approaches and never arrives: a glide to
    /// 1.0 stalls about 120 ulps short, where one more step rounds back to
    /// where it was, and a glide to zero sinks into the subnormals and stops at
    /// the smallest one for ever. Within a part in 10¹² of the target — far
    /// under anything audible — it is the target, exactly, so a device that
    /// asks "is this control at 1.0?" gets a yes.
    ///
    /// ⚠ A multiply and an add, not `mul_add` (TASK-655): every device advances one of these a
    /// sample, and on baseline x86-64 a `mul_add` is a call into the C runtime
    /// (`crate::filter::Svf::process`'s note). It lands where it always did.
    #[inline]
    pub(crate) fn advance(&mut self) -> f64 {
        let next = self.coefficient * (self.current - self.target) + self.target;
        self.current = if (next - self.target).abs() <= 1e-12 * self.target.abs().max(1.0) {
            self.target
        } else {
            next
        };
        self.current
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;

    #[test]
    fn a_dry_path_lines_up_with_the_latency_it_was_told() {
        let mut dry = DryPath::default();
        dry.prepare(64);
        dry.set_delay(10);
        let mut out = Vec::new();
        for n in 0..32 {
            out.push(dry.tick(f64::from(n)));
        }
        // The first ten are the empty line; then the input, ten late.
        assert!(out[..10].iter().all(|value| *value == 0.0));
        assert!((out[10] - 0.0).abs() < 1e-12);
        assert!((out[20] - 10.0).abs() < 1e-12);
    }

    #[test]
    fn a_dry_path_asked_for_more_than_it_reserved_clamps_rather_than_growing() {
        let mut dry = DryPath::default();
        dry.prepare(16);
        dry.set_delay(10_000);
        for n in 0..64 {
            assert!(dry.tick(f64::from(n)).is_finite());
        }
    }

    #[test]
    fn params_clamp_once_on_the_way_in() {
        let spec = registry::find("compressor").expect("in the roster");
        let mut params = Params::new(spec);
        params.set(0, 1_000.0);
        assert!((params.get(0) - spec.params[0].max).abs() < 1e-9);
        params.set(0, f64::NAN);
        assert!((params.get(0) - spec.params[0].default).abs() < 1e-9);
    }

    #[test]
    fn an_index_a_device_does_not_have_is_ignored_rather_than_a_panic() {
        // ⚠ It arrives from a `.wavelyne` file written by another version.
        let spec = registry::find("channel_strip").expect("in the roster");
        let mut params = Params::new(spec);
        params.set(9_999, 1.0);
        assert_eq!(params.get(9_999), 0.0);
    }

    #[test]
    fn a_wheel_a_step_off_centre_is_at_rest() {
        // ⛔⛔ **R2-1 (TASK-387): one step of a fourteen-bit wheel took every
        // sampler voice off its native road.** A wheel resting a step off
        // centre — 2/8,192 of a semitone at the default ±2 — is a rate of
        // 1.000 014, and a rate that is not exactly one stretches the read
        // head's kernel: a busy kit went from 84 µs a 128-frame block to
        // 3,087 µs, 703 blocks of 1,125 over. ⚠ So a bend under the dead zone
        // is the wheel at rest, to the bit, at every range up to the 96-st
        // bound; and a bend just past it still bends.
        use crate::device::Expression;
        for range in [2.0_f32, 12.0, 48.0, 96.0] {
            for step in [-1.0_f32, 1.0] {
                let mut wheels = Wheels::default();
                let semitones = step * range / 8_192.0;
                wheels.hear(Expression::Bend {
                    semitones,
                    position: 0.0,
                });
                assert_eq!(
                    wheels.ratio().to_bits(),
                    1.0_f64.to_bits(),
                    "{semitones} st (one step at ±{range}) bent the rate to {}",
                    wheels.ratio()
                );
            }
        }
        // ⚠ Two cents is a bend, and a bend is heard.
        let mut wheels = Wheels::default();
        assert!(wheels.hear(Expression::Bend {
            semitones: 0.02,
            position: 0.0,
        }));
        assert!(wheels.ratio() > 1.0, "a two-cent bend was swallowed");
        // ⚠ And coming back inside it is the wheel coming home: moved.
        assert!(wheels.hear(Expression::Bend {
            semitones: 0.001,
            position: 0.0,
        }));
        assert_eq!(wheels.ratio().to_bits(), 1.0_f64.to_bits());
    }

    #[test]
    fn a_smoothed_value_arrives_and_a_jump_is_immediate() {
        let mut smoothed = Smoothed::glide(0.0);
        smoothed.prepare(48_000.0);
        smoothed.set(1.0);
        let mut arrived = 0.0;
        // ⚠ Twenty time constants of `GLIDE_S` at 48 kHz.
        for _ in 0..4_800 {
            arrived = smoothed.advance();
        }
        assert!((arrived - 1.0).abs() < 1e-6, "{arrived}");
        smoothed.jump(-3.0);
        assert!((smoothed.advance() - -3.0).abs() < 1e-12);
    }

    #[test]
    fn a_glide_lands_exactly_on_its_target_rather_than_a_few_ulps_short() {
        // ⛔ **A one-pole approaches; it never arrives.** A glide to 1.0 stalls
        // about 120 ulps short, where one more step rounds back to where it
        // was, and a glide to zero sinks into the subnormals and stops at the
        // smallest one for ever. `Wavelyne Utility`'s bit-exact bypass asks whether its
        // Width IS 1.0 — so after a producer moved it and moved it back, the
        // device never went transparent again.
        let mut up = Smoothed::glide(0.0);
        up.prepare(48_000.0);
        up.set(1.0);
        for _ in 0..48_000 {
            up.advance();
        }
        let landed = up.advance();
        assert!(
            landed == 1.0,
            "a glide to 1.0 stopped at 1 - {:e}",
            1.0 - landed
        );

        let mut down = Smoothed::glide(1.0);
        down.prepare(48_000.0);
        down.set(0.0);
        for _ in 0..480_000 {
            down.advance();
        }
        let landed = down.advance();
        assert!(landed == 0.0, "a glide to zero stopped at {landed:e}");
    }

    /// How much of `rate_hz` there is in a wobble run with these depths.
    fn wobble_content_at(wow: f64, flutter: f64, rate_hz: f64) -> f64 {
        let rate = 48_000.0;
        let mut wobble = Wobble::default();
        let frames = 480_000;
        let mut real = 0.0;
        let mut imag = 0.0;
        let mut window_sum = 0.0;
        for n in 0..frames {
            let value = wobble.advance(wow, flutter, rate);
            #[allow(clippy::cast_precision_loss)]
            let (phase, travel) = (
                core::f64::consts::TAU * rate_hz * n as f64 / rate,
                n as f64 / frames as f64,
            );
            // ⚠ Hann-weighted: ten seconds is not a whole number of cycles of
            // 0.61 Hz, and a rectangular window would leak it onto 6 Hz.
            let window = 0.5 * (1.0 - (core::f64::consts::TAU * travel).cos());
            window_sum += window;
            real += value * window * phase.cos();
            imag += value * window * phase.sin();
        }
        2.0 * real.hypot(imag) / window_sum
    }

    #[test]
    fn the_six_hertz_flutter_answers_to_the_flutter_control() {
        // ⛔ **§ 2 asks `Wavelyne Tape Echo` for a flutter spectrum peaking at 6 Hz, and the
        // doc on `WOBBLE_RATES` says the Flutter control scales it — the code
        // scaled it by Wow.** A producer turning Flutter to zero kept the 6 Hz
        // warble; one turning Wow to zero lost it.
        let wow_only = wobble_content_at(1.0, 0.0, 6.0);
        let flutter_only = wobble_content_at(0.0, 1.0, 6.0);
        assert!(
            wow_only < 1e-6,
            "Wow alone put {wow_only:.4} of the displacement at 6 Hz"
        );
        assert!(
            flutter_only > 0.1,
            "Flutter alone put only {flutter_only:.4} at 6 Hz"
        );
        // ⚠ And the slow wow is still Wow's.
        assert!(wobble_content_at(1.0, 0.0, 0.61) > 0.1);
        assert!(wobble_content_at(0.0, 1.0, 0.61) < 1e-6);
    }

    #[test]
    fn every_switch_in_the_crate_reads_off_then_on() {
        // ⚠ `Params::on` assumes it. A device whose switch read ["On", "Off"]
        // would be inverted, would still work, and would be found by a
        // producer rather than by a test.
        //
        // ⚠ **Not every two-choice control is a switch.** `Wavelyne Compressor`'s topology is
        // ["Feed forward", "Feed back"], which is a genuine either/or and not
        // an on/off — so the rule is about the WORD "Off", not about the
        // count. A control that offers "Off" must offer "On" opposite it.
        for spec in registry::ALL {
            for param in spec.params {
                // ⛔ **The invariant `Params::on` actually needs is that
                // "Off" is at index 0**, because it answers `index >= 1`.
                // ⚠ It is NOT that the alternative is called "On":
                // `Wavelyne Gate`'s Listen offers ["Off", "Sidechain"] and `Wavelyne De-Esser`'s
                // offers three, and both are correct. Asserting the label
                // would have been asserting a naming habit rather than the
                // thing that can break.
                if let Some(position) = param.choices.iter().position(|label| *label == "Off") {
                    assert_eq!(
                        position, 0,
                        "{}.{} offers Off at index {position}",
                        spec.type_id, param.id
                    );
                }
            }
        }
    }
}
