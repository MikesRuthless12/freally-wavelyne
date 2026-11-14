//! ⛔⛔ **`Wavelyne Shaper` — a stack of drawn curves, played in time** (TASK-649; PRD § F-43;
//! the reference class: the drawn-curve shaper suites, the one-knob ducks, the tape-style
//! slow-downs, the tremolo and auto-pan effects and the curve side of the time-and-volume
//! gaters — every feature matched under names of ours, never their names).
//!
//! ## What it is
//!
//! Eleven shapers in a chain, one of each kind, each a curve the producer draws and each switched
//! on and off, in an order the project keeps ([`state::ShaperState::order`]):
//!
//! | Kind | What its curve moves |
//! |---|---|
//! | Volume | gain — gates, pumps, tremolo, its rises and falls slowed; or one of sixteen one-knob duck shapes |
//! | Pan | the place, by four laws or both channels together, and by a short delay |
//! | Width | the side, from mono to twice as wide |
//! | Filter | a multimode filter's cutoff (A) and resonance (B), clean, warm or hard |
//! | Time | where in the recent past it plays from — half time (faded in and out), stutter, reverse, tape stop |
//! | Noise | a noise layer's level (A) and pitch (B) — sixty-one noises, one per band |
//! | Crush | bit depth (A) and sample rate (B) |
//! | Drive | drive into one of twelve transfer curves |
//! | Pitch | transposition, ±24 semitones |
//! | Comb | a hosted flanger's or phaser's centre (A) and feedback (B), its sides spread apart |
//! | Reverb | a hosted reverb's send (A) and return (B), over its own dry |
//!
//! Each shaper's cycle is synced from 1/128 to 32 bars (straight, dotted or triplet), free from
//! 0.01 Hz up to audio rate, or the played note's pitch; restarted by the song, by MIDI notes or
//! by audio transients (one detector shared by every shaper, or the side-chain's) — every trigger
//! or every second … twelfth, restarting the curve or stepping it on (a ping-pong at two steps);
//! looping, once with an end it holds, or while a note is held; moved along by a phase; smoothed;
//! its depth and mix its own; in one band or three (two splits at 6, 12 or 24 dB/oct, each band
//! its own curve, mix and solo); and an envelope follower added to or multiplied with its curve —
//! every follower read from a threshold in proportion or as a gate, held, offset, its amount
//! multiplied up to eight times, and pushing a free cycle's rate by octaves. The whole device
//! swings, stresses or drops the bar's first beat (accent) and bends every cycle through one
//! pulse width (moved by a note's velocity), and a master mix morphs the chain in and out.
//! **Listen** plays what the detector or the followers hear.
//!
//! A **curve bank** of eleven slots loads curves into shapers from MIDI notes (C♯ to B; C
//! restarts and puts every drawn curve back) or from automation, latched, held or for one cycle,
//! on the beat or on a grid, restarting its curve or not.
//!
//! ## ⛔ The model (§ F-43)
//!
//! A curve is a list of points with per-segment shapes and tensions ([`curve`]), **evaluated
//! sample by sample from a precomputed table, swapped whole when edited** (`load_state` builds
//! every table off the audio thread). The time shaper reads a ring at a varying rate **with a
//! click guard at every jump** ([`time`]).
//!
//! ⛔ **Never a second ducker**: `Wavelyne Ducker` stays the keyed compressor. This one's ducks
//! are drawn curves — restarted by a side-chain's hits if asked — and nothing computes a gain from
//! a level. ⛔ **Never a step sequencer**: `Wavelyne Stutter` keeps the steps.
//!
//! ## ⚠ What reaches it from outside
//!
//! - **The side-chain** (`takes_key`): the detector and the followers may listen to it.
//! - **MIDI notes** read from the block's notes. ⚠ An audio effect is handed no notes by today's
//!   graph: the routing that hands a track's MIDI to it is the coordinator's to wire (TASK-649's
//!   report); the DSP and its tests take notes in the block now.
//! - **A noise file** in its one sample slot (the noise kind's *Your File*).
//!
//! ## Latency
//!
//! None, except while the pitch shaper is on: half its grain and two frames.

pub mod controls;
pub mod curve;
pub mod shapes;
pub mod state;

mod bands;
mod common;
mod crush;
mod detect;
mod drive;
mod hosted;
mod level;
mod noise;
mod pitch;
mod time;
mod timing;
mod tone;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use common::{
    run_stereo, Ctx, Event, EventKind, FollowShape, KindCommon, KindSettings, MAX_EVENTS,
};
use controls::{kind, specific, KINDS};
use curve::Table;
use detect::{DetectSettings, Detector, Law};
use state::{CurveSet, ShaperState, BANDS, BANK_SLOTS};
use timing::Trigger;

use crate::device::{Block, Context, DeviceSpec, NoteMessage, StockDevice, CHANNELS, READINGS};
use crate::devices::note::StepClock;
use crate::devices::{Params, Smoothed};
use crate::filter::{Band, Svf};
use crate::sample::{SampleData, SampleSlot};

/// ⛔ The one place a file goes: the noise kind's own noise.
pub const SAMPLE_SLOTS: &[SampleSlot] = &[SampleSlot::new("noise_file", "Noise File")];

/// ⛔ The most frames handled at once; a longer block is run a piece at a time.
pub(crate) const PIECE: usize = 1_024;

/// The most bank changes waiting for their grid line.
const MAX_PENDING: usize = 16;

/// ⛔ Where each of the device's live readings sits — the face reads by these.
pub mod reading {
    /// The first shaper on in the chain: where in its cycle it is, 0 → 1.
    pub const POSITION: usize = 0;
    /// The volume's gain, linear.
    pub const VOLUME: usize = 1;
    /// The pan's place, −1 → 1.
    pub const PAN: usize = 2;
    /// The filter's cutoff, Hz.
    pub const CUTOFF: usize = 3;
    /// The width, 0 → 2.
    pub const WIDTH: usize = 4;
    /// The time shaper's lane A, 0 → 1.
    pub const TIME: usize = 5;
    /// 1 when a restart landed in the last block.
    pub const TRIGGER: usize = 6;
    /// The bank slot last loaded (−1: none).
    pub const BANK: usize = 7;
}

/// ⛔ **`Wavelyne Shaper`.**
pub(crate) struct Shaper {
    /// Its controls.
    params: Params,
    /// The rate it was prepared at.
    rate: f64,
    /// The curves and the order.
    state: Box<ShaperState>,
    /// Their tables.
    curves: CurveSet,
    /// The duck shapes' tables.
    ducks: &'static [Table],
    /// ⛔ The transport clock — the crate's one.
    clock: StepClock,
    /// Each kind's controls for the block.
    settings: [KindSettings; KINDS],
    /// Each kind's running state.
    kinds: Vec<KindCommon>,
    /// The beat at each frame of the piece.
    beats: Vec<f64>,
    /// The piece's events.
    events: [Event; MAX_EVENTS],
    /// How many.
    event_count: usize,
    /// Bank changes waiting for their grid line: the device frame they land on, and what.
    pending: [(u64, EventKind); MAX_PENDING],
    /// How many.
    pending_count: usize,
    /// The shared transient detector.
    detector: Detector,
    /// The pan's time-panning lines.
    pan_delay: level::PanDelay,
    /// The filter.
    tone: tone::Tone,
    /// The time shaper.
    time: time::TimeShaper,
    /// The noise, per band and channel — each band its own noise.
    noise: [[noise::NoiseVoice; CHANNELS]; BANDS],
    /// The noise's low and high cuts, per band and channel.
    noise_cuts: [[[Svf; 2]; CHANNELS]; BANDS],
    /// ⛔ The volume's rises and falls slowed, per band.
    volume_glide: [level::Glide; BANDS],
    /// What the detector heard at each frame of the piece — what Listen plays.
    heard: Vec<f64>,
    /// The crusher.
    crush: crush::Crush,
    /// The drive.
    drive: drive::Drive,
    /// The pitch shaper.
    pitch: pitch::PitchShaper,
    /// The hosted comb and reverb.
    hosted: hosted::HostedKinds,
    /// How much has played lately into the noise shaper and into the crusher, for the noise and
    /// the dither to ride on.
    activity: [f64; 2],
    /// The output, smoothed.
    output: Smoothed,
    /// The noise file.
    noise_file: Option<Arc<SampleData>>,
    /// The seed the streams were drawn from, last block.
    seed: Option<u64>,
    /// The pan's random place: for which cycle, and where.
    random_place: (u64, f64),
    /// The face's live readings.
    readings: [f32; READINGS],
    /// Whether a restart landed this block.
    restarted: bool,
    /// The bank slot last loaded.
    last_slot: Option<u8>,
    /// The bank slot control's position last applied (`None`: not yet, since a reset).
    automated_slot: Option<usize>,
}

/// The noise's stream domains, per band and channel.
const NOISE_DOMAINS: [[&str; CHANNELS]; BANDS] = [
    ["fx/shaper/noise/left", "fx/shaper/noise/right"],
    ["fx/shaper/noise/mid/left", "fx/shaper/noise/mid/right"],
    ["fx/shaper/noise/high/left", "fx/shaper/noise/high/right"],
];

/// ⛔ Every band's noise voices at `rate`.
fn noise_voices(rate: f64) -> [[noise::NoiseVoice; CHANNELS]; BANDS] {
    core::array::from_fn(|band| {
        core::array::from_fn(|channel| {
            noise::NoiseVoice::new(0, NOISE_DOMAINS[band][channel], rate, channel)
        })
    })
}

impl Shaper {
    /// ⛔ A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let params = Params::new(spec);
        let rate = 48_000.0;
        let settings = core::array::from_fn(|kind| KindSettings::read(&params, kind, rate));
        let state = Box::<ShaperState>::default();
        let curves = CurveSet::of(&state);
        let mut device = Self {
            detector: Detector::new(Self::detect_settings(&params, rate), rate),
            params,
            rate,
            curves,
            state,
            ducks: state::duck_tables(),
            clock: StepClock::new(),
            settings,
            kinds: Vec::new(),
            beats: Vec::new(),
            events: [Event {
                frame: 0,
                kind: EventKind::BankClear,
            }; MAX_EVENTS],
            event_count: 0,
            pending: [(0, EventKind::BankClear); MAX_PENDING],
            pending_count: 0,
            pan_delay: level::PanDelay::new(rate),
            tone: tone::Tone::new(rate),
            time: time::TimeShaper::new(8.0),
            noise: noise_voices(rate),
            noise_cuts: [[[Svf::default(); 2]; CHANNELS]; BANDS],
            volume_glide: [level::Glide::default(); BANDS],
            heard: Vec::new(),
            crush: crush::Crush::new(rate),
            drive: drive::Drive::new(rate),
            pitch: pitch::PitchShaper::new(rate),
            // ⚠ Built by `prepare` below, once — not here and again there.
            hosted: hosted::HostedKinds::empty(),
            activity: [0.0; 2],
            output: Smoothed::glide(1.0),
            noise_file: None,
            seed: None,
            random_place: (u64::MAX, 0.0),
            readings: [0.0; READINGS],
            restarted: false,
            last_slot: None,
            automated_slot: None,
        };
        device.prepare(rate, 512);
        device
    }

    /// The detector's settings from the controls.
    fn detect_settings(params: &Params, rate: f64) -> DetectSettings {
        let ms = |index: usize| -> u32 {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let frames = (params.get(index) / 1_000.0 * rate).round() as u32;
            frames
        };
        DetectSettings {
            law: Law::from_index(params.index_at(controls::DETECTOR)),
            threshold: 10f64.powf(params.get(controls::DETECTOR_THRESHOLD) / 20.0),
            low_cut: params.get(controls::DETECTOR_LOW_CUT),
            high_cut: params.get(controls::DETECTOR_HIGH_CUT),
            shift: ms(controls::DETECTOR_SHIFT),
            hold: ms(controls::DETECTOR_HOLD),
        }
    }

    /// The comb's settings from the controls.
    fn comb_settings(&self) -> hosted::CombSettings {
        let p = &self.params;
        hosted::CombSettings {
            mode: hosted::CombMode::from_index(p.index_at(specific::COMB_MODE)),
            range: p.get(specific::COMB_RANGE) / 100.0,
            feedback: p.get(specific::COMB_FEEDBACK) / 100.0,
            spread: p.get(specific::COMB_SPREAD),
        }
    }

    /// The reverb's settings from the controls.
    fn reverb_settings(&self) -> hosted::ReverbSettings {
        let p = &self.params;
        hosted::ReverbSettings {
            size: p.get(specific::REVERB_SIZE),
            decay: p.get(specific::REVERB_DECAY),
            pre_delay: p.get(specific::REVERB_PRE_DELAY),
            width: p.get(specific::REVERB_WIDTH),
            clear: p.on(specific::REVERB_CLEAR),
            dry: p.get(specific::REVERB_DRY) / 100.0,
        }
    }

    /// ⛔ How every follower reads its level, from the device's controls.
    fn follow_shape(params: &Params, rate: f64) -> FollowShape {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let hold = (params.get(specific::FOLLOW_HOLD) / 1_000.0 * rate).round() as u32;
        FollowShape {
            threshold_db: params.get(specific::FOLLOW_THRESHOLD),
            gate: params.index_at(specific::FOLLOW_RESPONSE) == 1,
            offset: params.get(specific::FOLLOW_OFFSET) / 100.0,
            range: [1.0, 2.0, 4.0, 8.0][params.index_at(specific::FOLLOW_RANGE).min(3)],
            rate_octaves: params.get(specific::FOLLOW_RATE),
            hold,
        }
    }

    /// The master mix, 0 → 1.
    fn master(&self) -> f64 {
        self.params.get(controls::MASTER_MIX) / 100.0
    }

    /// The output, linear.
    fn output_gain(&self) -> f64 {
        10f64.powf(self.params.get(controls::OUTPUT) / 20.0)
    }

    /// Every kind's controls, read.
    fn read_settings(&mut self) {
        for (kind, settings) in self.settings.iter_mut().enumerate() {
            *settings = KindSettings::read(&self.params, kind, self.rate);
        }
    }

    /// ⛔ The seed every stream draws from: the project's and the device's own.
    fn seed_of(&self, context_seed: u64) -> u64 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let own = self.params.get(controls::SEED).round().max(0.0) as u64;
        context_seed ^ own.wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }

    /// ⛔ Every stream back to its start from `seed` (when it has changed, or after a reset).
    fn reseed(&mut self, seed: u64) {
        if self.seed == Some(seed) {
            return;
        }
        self.seed = Some(seed);
        for (voices, domains) in self.noise.iter_mut().zip(NOISE_DOMAINS) {
            for (voice, domain) in voices.iter_mut().zip(domains) {
                voice.reseed(seed, domain);
            }
        }
        self.crush.reset(seed);
        self.random_place = (u64::MAX, 0.0);
    }

    /// ⛔ **The pan's random place in cycle `cycle`**, −1 → 1 — drawn from the cycle's own index,
    /// so the hundredth cycle has the hundredth place however it was reached.
    fn random_place(seed: u64, cycle: u64, cache: &mut (u64, f64)) -> f64 {
        if cache.0 != cycle {
            let mut draw = crate::rng::stream(seed.wrapping_add(cycle), "fx/shaper/pan");
            *cache = (cycle, draw.bipolar());
        }
        cache.1
    }

    /// ⛔ **The piece's events**: its notes (restarts, the bank), the detector's hits, and the bank
    /// changes whose grid line falls inside it — in frame order.
    #[allow(clippy::too_many_arguments)]
    fn gather_events(
        &mut self,
        notes: &[crate::device::TimedNote],
        at: usize,
        frames: usize,
        left: &[f64],
        right: &[f64],
        key: Option<[&[f64]; CHANNELS]>,
        base: u64,
    ) {
        self.event_count = 0;
        let bank_mode = self.params.index_at(controls::BANK);
        let grid_quarters = match self.params.index_at(controls::BANK_SYNC) {
            1 => 0.25,
            2 => 0.5,
            3 => 1.0,
            4 => 2.0,
            5 => 4.0,
            _ => 0.0,
        };
        let push = |events: &mut [Event; MAX_EVENTS], count: &mut usize, frame: usize, kind| {
            if *count < MAX_EVENTS {
                events[*count] = Event { frame, kind };
                *count += 1;
            }
        };
        // ⛔ The bank by automation: a slot chosen on the control is loaded at the block's first
        // frame, as a note would load it (off puts the drawn curves back).
        let automated = self.params.index_at(specific::BANK_SLOT);
        if at == 0 && self.automated_slot != Some(automated) {
            let change = match automated {
                0 => EventKind::BankClear,
                #[allow(clippy::cast_possible_truncation)]
                slot => EventKind::BankSet((slot - 1).min(BANK_SLOTS - 1) as u8),
            };
            // ⚠ Nothing to put back on a fresh device's first block.
            if self.automated_slot.is_some() || automated != 0 {
                push(&mut self.events, &mut self.event_count, 0, change);
            }
            self.automated_slot = Some(automated);
        }
        for note in notes {
            let frame = note.frame as usize;
            if !(at..at + frames).contains(&frame) {
                continue;
            }
            let frame = frame - at;
            match note.message {
                NoteMessage::On { note, velocity, .. } => {
                    push(
                        &mut self.events,
                        &mut self.event_count,
                        frame,
                        EventKind::Note {
                            pitch: note,
                            velocity: f64::from(velocity.clamp(0.0, 1.0)),
                        },
                    );
                    let class = note % 12;
                    if bank_mode == 0 || class == 0 {
                        push(
                            &mut self.events,
                            &mut self.event_count,
                            frame,
                            EventKind::Restart(Trigger::Midi),
                        );
                    }
                    if bank_mode != 0 {
                        let change = match (class, bank_mode) {
                            (0, _) => EventKind::BankClear,
                            // ⛔ One shot: the slot for the rest of its cycle, then the drawn curve.
                            (_, 3) => EventKind::BankOnce(class - 1),
                            _ => EventKind::BankSet(class - 1),
                        };
                        if grid_quarters > 0.0 {
                            // ⚠ On the next grid line, as a device frame — so where it lands does
                            // not depend on how the host splits the stream.
                            let beats = self.beats[frame];
                            let line = (beats / grid_quarters).ceil() * grid_quarters;
                            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                            let ahead = ((line - beats) * self.clock.per_beat()).round() as u64;
                            if self.pending_count < MAX_PENDING {
                                self.pending[self.pending_count] =
                                    (base + frame as u64 + ahead, change);
                                self.pending_count += 1;
                            }
                        } else {
                            push(&mut self.events, &mut self.event_count, frame, change);
                        }
                    }
                }
                NoteMessage::Off { note, .. } => {
                    push(
                        &mut self.events,
                        &mut self.event_count,
                        frame,
                        EventKind::NoteOff,
                    );
                    let class = note % 12;
                    if bank_mode == 2 && class != 0 {
                        push(
                            &mut self.events,
                            &mut self.event_count,
                            frame,
                            EventKind::BankRelease(class - 1),
                        );
                    }
                }
                // ⚠ Every note gone: the note gate closes.
                NoteMessage::AllOff => push(
                    &mut self.events,
                    &mut self.event_count,
                    frame,
                    EventKind::AllNotesOff,
                ),
                // ⚠ Expression moves nothing a curve plays; the pedal neither.
                NoteMessage::ChangePedal
                | NoteMessage::Pressure { .. }
                | NoteMessage::Timbre { .. }
                | NoteMessage::Bend { .. }
                | NoteMessage::Channel(_) => {}
            }
        }
        // The bank changes whose line has come.
        let mut kept = 0;
        for index in 0..self.pending_count {
            let (due, change) = self.pending[index];
            if due < base + frames as u64 {
                #[allow(clippy::cast_possible_truncation)]
                let frame = due.saturating_sub(base) as usize;
                push(&mut self.events, &mut self.event_count, frame, change);
            } else {
                self.pending[kept] = (due, change);
                kept += 1;
            }
        }
        self.pending_count = kept;
        // The detector, on the input or the side-chain, whether or not a shaper listens: it keeps
        // hearing, so a shaper switched to it later is not deaf for its first hit. ⚠ The louder
        // channel's own sample, its sign kept, from either — so its band filters a waveform and
        // Listen plays one.
        let from_key = self.params.index_at(controls::DETECTOR_SOURCE) == 1;
        let louder = |l: f64, r: f64| if l.abs() >= r.abs() { l } else { r };
        for i in 0..frames {
            let sample = match (from_key, key) {
                (true, Some([kl, kr])) => louder(
                    kl.get(i).copied().unwrap_or(0.0),
                    kr.get(i).copied().unwrap_or(0.0),
                ),
                (true, None) => 0.0,
                (false, _) => louder(left[i], right[i]),
            };
            let hit = self.detector.tick(sample);
            if let Some(heard) = self.heard.get_mut(i) {
                *heard = self.detector.heard();
            }
            if hit {
                push(
                    &mut self.events,
                    &mut self.event_count,
                    i,
                    EventKind::Restart(Trigger::Audio),
                );
            }
        }
        // ⚠ In frame order, and stable (an insertion sort: no allocation, and a handful of events).
        let events = &mut self.events[..self.event_count];
        for index in 1..events.len() {
            let mut at = index;
            while at > 0 && events[at - 1].frame > events[at].frame {
                events.swap(at - 1, at);
                at -= 1;
            }
        }
        for event in events.iter() {
            match event.kind {
                EventKind::Restart(_) => self.restarted = true,
                EventKind::BankSet(slot) | EventKind::BankOnce(slot) => {
                    self.last_slot = Some(slot);
                }
                _ => {}
            }
        }
    }

    /// ⛔⛔ **One block** — a piece at a time, every shaper in the chain's order over each piece.
    fn run(&mut self, block: &mut Block<'_>, key: Option<[&[f64]; CHANNELS]>) {
        let frames = block.frames();
        let context = block.context;
        self.clock.begin(&context);
        self.read_settings();
        let seed = self.seed_of(context.seed);
        self.reseed(seed);
        self.detector
            .set(Self::detect_settings(&self.params, self.rate));
        self.output.set(self.output_gain());
        self.restarted = false;
        let mut at = 0;
        while at < frames {
            let take = PIECE.min(frames - at);
            let [left, right] = &mut block.lanes;
            let key_piece = key.map(|[kl, kr]| {
                [
                    kl.get(at..(at + take).min(kl.len())).unwrap_or(&[]),
                    kr.get(at..(at + take).min(kr.len())).unwrap_or(&[]),
                ]
            });
            self.run_piece(
                &mut left[at..at + take],
                &mut right[at..at + take],
                block.notes,
                at,
                key_piece,
                context,
                seed,
            );
            at += take;
        }
        self.clock.end(frames);
        self.write_readings();
    }

    /// ⛔ **One piece**: the beats, the events, every shaper on in the chain's order, the output.
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn run_piece(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        notes: &[crate::device::TimedNote],
        at: usize,
        key: Option<[&[f64]; CHANNELS]>,
        context: Context<'_>,
        seed: u64,
    ) {
        let frames = left.len().min(right.len());
        let base = self.clock.now() + at as u64;
        let clock = &self.clock;
        for (frame, beat) in (base..).zip(self.beats.iter_mut().take(frames)) {
            *beat = clock.beats_at(frame);
        }
        self.gather_events(notes, at, frames, left, right, key, base);
        let listen = self.params.index_at(specific::LISTEN);
        if listen != 0 {
            self.play_heard(listen, left, right, key);
            self.apply_output(left, right);
            return;
        }
        let (beats_in_bar, unit) = context.time_sig;
        let beat_quarters = 4.0 / f64::from(unit.max(1));
        let bar_quarters = f64::from(beats_in_bar.max(1)) * beat_quarters;
        let p = &self.params;
        let duck = match p.index_at(specific::VOLUME_DUCK) {
            0 => None,
            shape => Some((shape - 1, p.get(specific::VOLUME_DUCK_LENGTH) / 100.0)),
        };
        let master = self.master();
        let rate = self.rate;
        let ctx = Ctx {
            rate,
            beats: &self.beats[..frames],
            events: &self.events[..self.event_count],
            curves: &self.curves,
            ducks: self.ducks,
            bank: &self.state.bank,
            duck,
            swing: p.get(controls::SWING) / 100.0 / 3.0,
            pulse_width: p.get(controls::PULSE_WIDTH) / 100.0,
            velocity_width: p.get(controls::VELOCITY_WIDTH) / 100.0,
            note_transpose: p.get(controls::NOTE_TRANSPOSE),
            bar_quarters,
            beat_quarters,
            accent: p.get(specific::ACCENT) / 100.0,
            key,
            follow_key: p.index_at(controls::FOLLOW_SOURCE) == 1,
            follow: Self::follow_shape(p, rate),
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            trigger_divide: p.get(specific::TRIGGER_DIVIDE).round().clamp(1.0, 12.0) as u32,
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            trigger_steps: p.get(specific::TRIGGER_STEPS).round().clamp(1.0, 16.0) as u32,
            bank_restart: p.on(specific::BANK_RESTART),
            rolling: context.rolling,
        };
        for &kind in &self.state.order {
            let settings = self.settings[kind];
            let Some(common) = self.kinds.get_mut(kind) else {
                continue;
            };
            common.begin(settings, &ctx, master, rate);
            if !settings.on {
                if kind == kind::VOLUME {
                    // ⚠ Turned on again, the volume starts where its curve is.
                    for glide in &mut self.volume_glide {
                        glide.reset();
                    }
                }
                continue;
            }
            let depth = settings.depth;
            match kind {
                kind::VOLUME => {
                    let trim = 10f64.powf(p.get(specific::VOLUME_TRIM) / 20.0);
                    let attack = p.get(specific::VOLUME_ATTACK) / 1_000.0 * rate;
                    let release = p.get(specific::VOLUME_RELEASE) / 1_000.0 * rate;
                    #[allow(clippy::cast_possible_truncation)]
                    let tension = (p.get(specific::VOLUME_TENSION) / 100.0) as f32;
                    let glides = &mut self.volume_glide;
                    let gliding = attack > 1.0 || release > 1.0;
                    run_stereo(common, &ctx, left, right, |f| {
                        let a = if gliding {
                            glides[f.band.min(BANDS - 1)].next(f.a, attack, release, tension)
                        } else {
                            f.a
                        };
                        let gain = level::volume_gain(a, depth, trim);
                        (f.left * gain, f.right * gain)
                    });
                }
                kind::PAN => {
                    let law = level::PanLaw::from_index(p.index_at(specific::PAN_LAW));
                    let delay_ms = p.get(specific::PAN_DELAY);
                    let delay_mix = p.get(specific::PAN_DELAY_MIX) / 100.0;
                    let offset = p.get(specific::PAN_OFFSET) / 100.0;
                    let random = p.get(specific::PAN_RANDOM) / 100.0;
                    let pan_delay = &mut self.pan_delay;
                    let cache = &mut self.random_place;
                    run_stereo(common, &ctx, left, right, |f| {
                        let wander = if random > 0.0 {
                            random * Self::random_place(seed, f.cycle, cache)
                        } else {
                            0.0
                        };
                        let place =
                            (2.0f64.mul_add(f.a, -1.0) * depth + offset + wander).clamp(-1.0, 1.0);
                        let (ll, lr) = level::pan_level(f.left, f.right, place, law);
                        let (tl, tr) = pan_delay.pan(f.band, f.left, f.right, place, delay_ms);
                        (
                            delay_mix.mul_add(tl - ll, ll),
                            delay_mix.mul_add(tr - lr, lr),
                        )
                    });
                }
                kind::WIDTH => {
                    let compensate = p.on(specific::WIDTH_COMPENSATION);
                    run_stereo(common, &ctx, left, right, |f| {
                        let width = depth.mul_add(2.0f64.mul_add(f.a, -1.0), 1.0);
                        level::widen(f.left, f.right, width, compensate)
                    });
                }
                kind::FILTER => {
                    let tone_settings = tone::ToneSettings {
                        kind: tone::FilterType::from_index(p.index_at(specific::FILTER_TYPE)),
                        slope: p.index_at(specific::FILTER_SLOPE).min(2),
                        warm: p.index_at(specific::FILTER_CHARACTER) >= 1,
                        hard: p.index_at(specific::FILTER_CHARACTER) == 2,
                        low: p.get(specific::FILTER_LOW),
                        high: p.get(specific::FILTER_HIGH),
                        resonance: p.get(specific::FILTER_RESONANCE) / 100.0,
                        spread: p.get(specific::FILTER_SPREAD),
                        drive: 10f64.powf(p.get(specific::FILTER_DRIVE) / 20.0),
                        self_oscillation: p.on(specific::FILTER_SELF_OSCILLATION),
                        key_track: p.get(specific::FILTER_KEY_TRACK) / 100.0,
                        peak_gain: p.get(specific::FILTER_PEAK_GAIN),
                    };
                    let tone = &mut self.tone;
                    let note = common.pitch;
                    run_stereo(common, &ctx, left, right, |f| {
                        let [l, r] = tone.process(
                            &tone_settings,
                            f.band,
                            [f.left, f.right],
                            f.a,
                            f.b,
                            depth,
                            note,
                        );
                        (l, r)
                    });
                }
                kind::TIME => {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let fade = (p.get(specific::TIME_FADE) / 1_000.0 * rate).round() as u32;
                    let time_settings = time::TimeSettings {
                        range: time::Range::from_index(p.index_at(specific::TIME_RANGE)),
                        fade,
                        high_quality: p.index_at(specific::TIME_QUALITY) == 1,
                        half_time: match p.index_at(specific::HALF_TIME) {
                            1 => Some(0.5),
                            2 => Some(2.0 / 3.0),
                            3 => Some(0.25),
                            _ => None,
                        },
                        // ⛔ The fade, in quarter notes: a quarter, a half, then bars.
                        half_time_fade: match p.index_at(specific::HALF_TIME_FADE) {
                            0 => 0.0,
                            1 => 1.0,
                            2 => 2.0,
                            n => f64::from(1_u32 << (n - 3).min(4)) * bar_quarters,
                        } * self.clock.per_beat(),
                    };
                    self.time
                        .run(common, &ctx, &self.clock, base, &time_settings, left, right);
                }
                kind::NOISE => {
                    let low = p.index_at(specific::NOISE_TYPE);
                    // ⛔ Each band its own noise: the mid's and the high's, or the low's ("Same").
                    let of_band = |index: usize| match p.index_at(index) {
                        0 => low,
                        other => other - 1,
                    };
                    let kinds_of = [
                        noise::NoiseKind::from_index(low),
                        noise::NoiseKind::from_index(of_band(specific::NOISE_MID_TYPE)),
                        noise::NoiseKind::from_index(of_band(specific::NOISE_HIGH_TYPE)),
                    ];
                    let trim = 10f64.powf(p.get(specific::NOISE_TRIM) / 20.0);
                    let pitch_range = p.get(specific::NOISE_PITCH);
                    let mono = p.on(specific::NOISE_MONO);
                    let only = p.on(specific::NOISE_ONLY);
                    let low_cut = p.get(specific::NOISE_LOW_CUT);
                    let high_cut = p.get(specific::NOISE_HIGH_CUT);
                    for cuts in self.noise_cuts.iter_mut().flatten() {
                        cuts[0].set(Band::high_pass(low_cut, 0.707), rate);
                        cuts[1].set(Band::low_pass(high_cut.min(rate * 0.45), 0.707), rate);
                    }
                    let all_voices = &mut self.noise;
                    let all_cuts = &mut self.noise_cuts;
                    let activity = &mut self.activity[0];
                    let file = self.noise_file.as_ref();
                    run_stereo(common, &ctx, left, right, |f| {
                        let band = f.band.min(BANDS - 1);
                        let (voices, cuts, kind_of) =
                            (&mut all_voices[band], &mut all_cuts[band], kinds_of[band]);
                        // ⛔ The noise rides on what has played lately: silence in, silence out.
                        let loudest = f.left.abs().max(f.right.abs());
                        if f.band == 0 {
                            *activity = if loudest > *activity {
                                loudest
                            } else {
                                (*activity - loudest).mul_add(0.9999, loudest)
                            };
                        }
                        let alive = (*activity * 1_000.0).min(1.0);
                        let level = trim * depth.mul_add(f.a - 1.0, 1.0) * alive;
                        if level <= 0.0 {
                            return if only { (0.0, 0.0) } else { (f.left, f.right) };
                        }
                        let ratio = ((2.0f64.mul_add(f.b, -1.0) * pitch_range) / 12.0).exp2();
                        let raw_l = voices[0].next(kind_of, ratio, file);
                        let raw_r = if mono {
                            raw_l
                        } else {
                            voices[1].next(kind_of, ratio, file)
                        };
                        let mut layer = [raw_l, raw_r];
                        for (sample, pair) in layer.iter_mut().zip(cuts.iter_mut()) {
                            let cut = pair[0].process(*sample);
                            *sample = pair[1].process(cut) * level;
                        }
                        let keep = if only { 0.0 } else { 1.0 };
                        (
                            f.left.mul_add(keep, layer[0]),
                            f.right.mul_add(keep, layer[1]),
                        )
                    });
                }
                kind::CRUSH => {
                    let crush_settings = crush::CrushSettings {
                        bits: p.get(specific::CRUSH_BITS),
                        rate_floor: p.get(specific::CRUSH_RATE),
                        bias: p.get(specific::CRUSH_BIAS) / 100.0,
                        dither: p.get(specific::CRUSH_DITHER) / 100.0,
                        jitter: p.get(specific::CRUSH_JITTER) / 100.0,
                        anti_alias: p.on(specific::CRUSH_ANTI_ALIAS),
                        darken: p.get(specific::CRUSH_DARKEN) / 100.0,
                    };
                    let crusher = &mut self.crush;
                    let activity = &mut self.activity[1];
                    run_stereo(common, &ctx, left, right, |f| {
                        let loudest = f.left.abs().max(f.right.abs());
                        if f.band == 0 {
                            *activity = if loudest > *activity {
                                loudest
                            } else {
                                (*activity - loudest).mul_add(0.9999, loudest)
                            };
                        }
                        let alive = (*activity * 1_000.0).min(1.0);
                        let [l, r] = crusher.process(
                            &crush_settings,
                            f.band,
                            [f.left, f.right],
                            f.a,
                            f.b,
                            depth,
                            alive,
                        );
                        (l, r)
                    });
                }
                kind::DRIVE => {
                    let drive_settings = drive::DriveSettings {
                        law: drive::law_of(p.index_at(specific::DRIVE_CURVE)),
                        gain_db: p.get(specific::DRIVE_GAIN),
                        output: 10f64.powf(p.get(specific::DRIVE_OUTPUT) / 20.0),
                        bias: p.get(specific::DRIVE_BIAS) / 100.0,
                        tone: p.get(specific::DRIVE_TONE) / 100.0,
                        accent: p.get(specific::DRIVE_ACCENT) / 100.0,
                        expand: p.get(specific::DRIVE_EXPAND) / 100.0,
                    };
                    let driver = &mut self.drive;
                    driver.prime(drive_settings.law, drive_settings.bias);
                    run_stereo(common, &ctx, left, right, |f| {
                        let [l, r] =
                            driver.process(&drive_settings, f.band, [f.left, f.right], f.a, depth);
                        (l, r)
                    });
                }
                kind::PITCH => {
                    let pitch_settings = pitch::PitchSettings {
                        range: p.get(specific::PITCH_RANGE),
                        grain: p.index_at(specific::PITCH_GRAIN),
                        snap: p.on(specific::PITCH_SNAP),
                    };
                    self.pitch.run(common, &ctx, &pitch_settings, left, right);
                }
                kind::COMB => {
                    let comb_settings = hosted::CombSettings {
                        mode: hosted::CombMode::from_index(p.index_at(specific::COMB_MODE)),
                        range: p.get(specific::COMB_RANGE) / 100.0,
                        feedback: p.get(specific::COMB_FEEDBACK) / 100.0,
                        spread: p.get(specific::COMB_SPREAD),
                    };
                    self.hosted
                        .run_comb(common, &ctx, &comb_settings, context, base, left, right);
                }
                kind::REVERB => {
                    let reverb_settings = hosted::ReverbSettings {
                        size: p.get(specific::REVERB_SIZE),
                        decay: p.get(specific::REVERB_DECAY),
                        pre_delay: p.get(specific::REVERB_PRE_DELAY),
                        width: p.get(specific::REVERB_WIDTH),
                        clear: p.on(specific::REVERB_CLEAR),
                        dry: p.get(specific::REVERB_DRY) / 100.0,
                    };
                    self.hosted.run_reverb(
                        common,
                        &ctx,
                        &reverb_settings,
                        context,
                        base,
                        left,
                        right,
                    );
                }
                _ => {}
            }
        }
        self.apply_output(left, right);
    }

    /// The output gain over a piece.
    fn apply_output(&mut self, left: &mut [f64], right: &mut [f64]) {
        if !self.output.rests_at(1.0) {
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let gain = self.output.advance();
                *l *= gain;
                *r *= gain;
            }
        }
    }

    /// ⛔ **Listen**: the piece replaced by what the detector heard in its band (1), or by what the
    /// followers hear (2: the side-chain when they listen to it, else the input as it came in).
    fn play_heard(
        &self,
        listen: usize,
        left: &mut [f64],
        right: &mut [f64],
        key: Option<[&[f64]; CHANNELS]>,
    ) {
        match (listen, key) {
            (1, _) => {
                for ((l, r), heard) in left.iter_mut().zip(right.iter_mut()).zip(&self.heard) {
                    (*l, *r) = (*heard, *heard);
                }
            }
            (_, Some([kl, kr])) if self.params.index_at(controls::FOLLOW_SOURCE) == 1 => {
                for (i, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
                    *l = kl.get(i).copied().unwrap_or(0.0);
                    *r = kr.get(i).copied().unwrap_or(0.0);
                }
            }
            _ => {}
        }
    }

    /// ⛔ The face's readings, from what the block last played.
    fn write_readings(&mut self) {
        let mut out = [0.0_f32; READINGS];
        let first_on = self
            .state
            .order
            .iter()
            .copied()
            .find(|kind| self.settings[*kind].on);
        let value = |kind: usize, lane: usize| self.kinds.get(kind).map_or(0.0, |k| k.last[lane]);
        let p = &self.params;
        let volume_depth = self.settings[kind::VOLUME].depth;
        let trim = 10f64.powf(p.get(specific::VOLUME_TRIM) / 20.0);
        let filter = &self.settings[kind::FILTER];
        let cutoff = tone::Tone::cutoff(
            &tone::ToneSettings {
                kind: tone::FilterType::LowPass,
                slope: 1,
                warm: false,
                hard: false,
                low: p.get(specific::FILTER_LOW),
                high: p.get(specific::FILTER_HIGH),
                resonance: 0.0,
                spread: 0.0,
                drive: 1.0,
                self_oscillation: false,
                key_track: p.get(specific::FILTER_KEY_TRACK) / 100.0,
                peak_gain: 0.0,
            },
            value(kind::FILTER, 0),
            filter.depth,
            self.kinds.get(kind::FILTER).map_or(60, |k| k.pitch),
        );
        #[allow(clippy::cast_possible_truncation)]
        {
            out[reading::POSITION] = first_on
                .and_then(|kind| self.kinds.get(kind))
                .map_or(0.0, |k| k.x as f32);
            out[reading::VOLUME] =
                level::volume_gain(value(kind::VOLUME, 0), volume_depth, trim) as f32;
            out[reading::PAN] =
                (2.0f64.mul_add(value(kind::PAN, 0), -1.0) * self.settings[kind::PAN].depth) as f32;
            out[reading::CUTOFF] = cutoff as f32;
            out[reading::WIDTH] = self.settings[kind::WIDTH]
                .depth
                .mul_add(2.0f64.mul_add(value(kind::WIDTH, 0), -1.0), 1.0)
                as f32;
            out[reading::TIME] = value(kind::TIME, 0) as f32;
        }
        out[reading::TRIGGER] = if self.restarted { 1.0 } else { 0.0 };
        out[reading::BANK] = self.last_slot.map_or(-1.0, f32::from);
        self.readings = out;
    }

    /// ⛔ The current controls as the pieces the hosted devices and the kinds settle to.
    fn settle_all(&mut self) {
        self.read_settings();
        let master = self.master();
        for (kind, common) in self.kinds.iter_mut().enumerate() {
            common.settle(self.settings[kind], master, self.rate);
        }
        self.output.jump(self.output_gain());
        let (comb, reverb) = (self.comb_settings(), self.reverb_settings());
        self.hosted.settle(&comb, &reverb);
        self.detector
            .set(Self::detect_settings(&self.params, self.rate));
    }
}

impl StockDevice for Shaper {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        let rate = crate::devices::usable_rate(sample_rate);
        self.rate = rate;
        let _ = max_block;
        self.read_settings();
        self.kinds = (0..KINDS)
            .map(|kind| KindCommon::new(kind, self.settings[kind], rate))
            .collect();
        self.beats = vec![0.0; PIECE];
        self.detector = Detector::new(Self::detect_settings(&self.params, rate), rate);
        self.pan_delay = level::PanDelay::new(rate);
        self.tone = tone::Tone::new(rate);
        self.time = time::TimeShaper::new(rate);
        self.noise = noise_voices(rate);
        self.heard = vec![0.0; PIECE];
        self.crush = crush::Crush::new(rate);
        self.drive = drive::Drive::new(rate);
        self.pitch = pitch::PitchShaper::new(rate);
        self.hosted = hosted::HostedKinds::new(rate, PIECE);
        self.output.prepare(rate);
        self.ducks = state::duck_tables();
        self.settle_all();
        self.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn settle(&mut self) {
        self.settle_all();
    }

    fn latency_samples(&self) -> u32 {
        if self
            .params
            .on(controls::at(kind::PITCH, controls::common::ON))
        {
            pitch::PitchShaper::latency_at(self.params.index_at(specific::PITCH_GRAIN), self.rate)
        } else {
            0
        }
    }

    fn reset(&mut self) {
        for common in &mut self.kinds {
            common.reset();
        }
        self.clock = StepClock::new();
        self.event_count = 0;
        self.pending_count = 0;
        self.detector.reset();
        self.pan_delay.reset();
        self.tone.reset();
        self.time.reset();
        self.drive.reset();
        self.pitch.reset();
        for cut in self.noise_cuts.iter_mut().flatten().flatten() {
            cut.reset();
        }
        for glide in &mut self.volume_glide {
            glide.reset();
        }
        // ⚠ The streams back to their start: re-drawn from the seed at the next block.
        self.seed = None;
        self.activity = [0.0; 2];
        self.restarted = false;
        self.last_slot = None;
        self.automated_slot = None;
        self.readings = [0.0; READINGS];
        let (comb, reverb) = (self.comb_settings(), self.reverb_settings());
        self.hosted.reset(&comb, &reverb);
        self.settle_all();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.run(block, None);
    }

    fn takes_key(&self) -> bool {
        true
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        self.run(block, Some(key));
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.readings;
        true
    }

    fn load_sample(&mut self, slot: usize, sample: Option<Arc<SampleData>>) {
        if slot == 0 {
            // ⚠ The old file leaves here, off the audio thread.
            let _old = core::mem::replace(&mut self.noise_file, sample);
        }
    }

    fn load_state(&mut self, state: &[u8]) -> bool {
        let Some(decoded) = state::decode(state) else {
            return false;
        };
        // ⛔ Every table built here, off the audio thread, and swapped in whole.
        self.curves = CurveSet::of(&decoded);
        self.state = decoded;
        // ⚠ A bank slot that went away must not be played from.
        for common in &mut self.kinds {
            for held in common.overrides.iter_mut().flatten() {
                if held.is_some_and(|slot| {
                    self.state.bank[usize::from(slot).min(BANK_SLOTS - 1)].is_none()
                }) {
                    *held = None;
                }
            }
        }
        true
    }

    fn recipe_leaves_out(&self) -> Option<&'static str> {
        self.state.is_drawn().then_some("drawnCurves")
    }
}
