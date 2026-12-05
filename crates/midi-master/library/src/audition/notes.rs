//! Rendering a clip's notes through a toner — what a MIDI file sounds like as
//! audio (Freally Flipcopy's MIDI → audio, tag `shared-v3`).
//!
//! ⛔⛔ **A PURE ADDITION, AND THE ONLY NOTE RENDERER A FREALLY PRODUCT MAY
//! GROW.** Flipcopy's roadmap forbids it a voice allocator of its own: *"never
//! write a second voice allocator"*. So the voices are [`SynthEngine`]'s — the
//! same engine every preset in this library plays through — and the drums are
//! [`drumkit`]'s machine voices, one engine per lane, the way the browser tab's
//! renderer (`wasm/src/render.rs`) sounds a beat. MIDI Master's own
//! `clip_wave.rs` and `midi_audition.rs` may move onto this later; nothing of
//! theirs changed.
//!
//! ## What is honoured, and what is not
//!
//! - **Notes**: onset, length and velocity, sample-accurately — a block is cut
//!   at every event, so a note starts on its frame, not on a block boundary.
//! - **Pitch bend** ([`ControlEvent::PitchBend`], in semitones: the caller
//!   decides the bend range) on a pitched toner. A drum machine ignores it.
//! - **The sustain pedal** ([`ControlEvent::Sustain`]): a note released while
//!   the pedal is down keeps sounding until the pedal lifts.
//! - ⚠ **Nothing else.** Any other controller is the caller's to name on the
//!   page as not rendered (Flipcopy prints `CcIgnored`); a drum note on a GM
//!   number no lane answers is counted in [`RenderedNotes::unvoiced`], never
//!   guessed onto a lane (the rule `engine::smf_read` already keeps).

use std::collections::BTreeMap;

use engine::generators::drums::LANE_ORDER;
use engine::midi::gm_drum_note;
use engine::pattern::Lane;
use synth::{Patch, SynthEngine};

use crate::drumkit::{self, Machine};
use crate::presets::PresetId;

/// One note, in seconds from the start of the render.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteEvent {
    pub at: f64,
    pub hold: f64,
    pub pitch: u8,
    /// 1..=127.
    pub velocity: u8,
}

/// A controller the renderer honours, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ControlEvent {
    /// The pitch wheel, in semitones from centre.
    PitchBend { at: f64, semitones: f32 },
    /// The sustain pedal (MIDI CC 64: 64 and above is down).
    Sustain { at: f64, down: bool },
}

/// What sounds the notes: an instrument from the library, or a drum machine
/// that answers each GM drum note with its own voice for that lane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Toner {
    Preset(PresetId),
    DrumMachine(Machine),
}

/// What a render plays through: a toner, or a patch the caller edited.
#[derive(Clone, Copy)]
enum Sound<'a> {
    Toner(Toner),
    /// A patch and the seed its voices start from (`shared-v11`).
    Patch(&'a Patch, u64),
}

/// The seed a preset's voices start from when [`NoteRenderer::render`] plays
/// it — so a caller rendering that preset's patch, edited, through
/// [`NoteRenderer::render_patch`] starts its voices exactly where an unedited
/// render does (`shared-v11`, for Freally Flipcopy's sound-shaping knobs).
pub fn preset_seed(id: PresetId) -> u64 {
    crate::slot::seed_of(id)
}

/// A render, in stereo.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderedNotes {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    /// Drum notes no lane of the machine answers — counted, not sounded.
    pub unvoiced: usize,
}

impl RenderedNotes {
    /// The two channels averaged, `length` samples long (silence past the end).
    #[must_use]
    pub fn mono(&self, length: usize) -> Vec<f32> {
        (0..length)
            .map(|i| {
                0.5 * (self.left.get(i).copied().unwrap_or(0.0)
                    + self.right.get(i).copied().unwrap_or(0.0))
            })
            .collect()
    }
}

/// One engine per voice: the pitched instrument, or one drum lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Voice {
    Pitched,
    Drum(Lane),
}

/// What happens at one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Event {
    Off(Voice, u8),
    Pedal(bool),
    Bend(f32),
    On(Voice, u8, f32),
}

impl Event {
    /// At one frame: releases first, so a note re-struck on the frame it ends is
    /// struck fresh; then the controllers, so a note starts under them.
    fn order(&self) -> u8 {
        match self {
            Event::Off(..) => 0,
            Event::Pedal(_) => 1,
            Event::Bend(_) => 2,
            Event::On(..) => 3,
        }
    }
}

/// The most frames the engines render between looks at the event list.
const BLOCK: usize = 128;

/// The lane a GM drum note belongs to: the inverse of [`gm_drum_note`], over
/// the kit's own lane order — the first lane that answers the note wins.
pub fn lane_for_gm(pitch: u8) -> Option<Lane> {
    LANE_ORDER
        .iter()
        .copied()
        .find(|&lane| gm_drum_note(lane) == pitch)
}

/// Renders notes, keeping its engines warm between calls.
///
/// ⚠ **Keep one and reuse it.** `SynthEngine::new` costs about half a second in
/// release; a renderer builds each voice's engine once and resets it per call.
pub struct NoteRenderer {
    rate: f32,
    engines: BTreeMap<Voice, SynthEngine>,
}

impl NoteRenderer {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            rate: sample_rate,
            engines: BTreeMap::new(),
        }
    }

    pub fn sample_rate(&self) -> f32 {
        self.rate
    }

    /// Render at `rate` from now on. The warm engines are kept: each is
    /// re-rated when it is next used (`SynthEngine::set_sample_rate`), which is
    /// what makes keeping a renderer worth it when a host changes rate.
    pub fn set_sample_rate(&mut self, rate: f32) {
        self.rate = rate;
    }

    /// Render `notes` (and `controls`) through `toner`, with `tail_secs` after
    /// the last note ends so its release is heard. The render starts at 0 s.
    pub fn render(
        &mut self,
        toner: Toner,
        notes: &[NoteEvent],
        controls: &[ControlEvent],
        tail_secs: f32,
    ) -> RenderedNotes {
        self.render_sound(Sound::Toner(toner), notes, controls, tail_secs)
    }

    /// Render `notes` (and `controls`) through `patch` — a preset the caller
    /// has edited (its envelope, filter, effects) — with its voices seeded
    /// from `seed`: exactly as [`NoteRenderer::render`] plays a preset, the
    /// pitch wheel and the pedal included.
    ///
    /// ▶ **Why: Freally Flipcopy (TASK-083J/K), tag `shared-v11`.** A copy's
    /// part can be shaped — `part_fx::apply_sound`, `patch_bridge::set_field` —
    /// before it is rendered, and the renderer took only a preset's address.
    /// ⚠ A pure addition: `render(Toner::Preset(id))` is
    /// `render_patch(&id.build(), preset_seed(id))`, byte for byte (tested).
    pub fn render_patch(
        &mut self,
        patch: &Patch,
        seed: u64,
        notes: &[NoteEvent],
        controls: &[ControlEvent],
        tail_secs: f32,
    ) -> RenderedNotes {
        self.render_sound(Sound::Patch(patch, seed), notes, controls, tail_secs)
    }

    fn render_sound(
        &mut self,
        sound: Sound<'_>,
        notes: &[NoteEvent],
        controls: &[ControlEvent],
        tail_secs: f32,
    ) -> RenderedNotes {
        let rate = f64::from(self.rate);
        let frame = |seconds: f64| (seconds.max(0.0) * rate).round() as usize;
        let mut unvoiced = 0usize;
        let mut events: Vec<(usize, Event)> = Vec::with_capacity(notes.len() * 2 + controls.len());
        let mut end = 0.0f64;

        for note in notes {
            let voice = match sound {
                Sound::Toner(Toner::Preset(_)) | Sound::Patch(..) => Voice::Pitched,
                Sound::Toner(Toner::DrumMachine(machine)) => match lane_for_gm(note.pitch) {
                    Some(lane) if drumkit::voice_for(machine, lane).is_some() => Voice::Drum(lane),
                    _ => {
                        unvoiced += 1;
                        continue;
                    }
                },
            };
            let hold = note.hold.max(0.0);
            let velocity = f32::from(note.velocity.clamp(1, 127)) / 127.0;
            // ⛔ the release a frame after the strike at least: at one frame
            // releases come first, and a note released before it was struck
            // would ring through the whole tail
            let on = frame(note.at);
            events.push((on, Event::On(voice, note.pitch, velocity)));
            events.push((
                frame(note.at + hold).max(on + 1),
                Event::Off(voice, note.pitch),
            ));
            end = end.max(note.at + hold);
        }
        if let Sound::Toner(Toner::Preset(_)) | Sound::Patch(..) = sound {
            for control in controls {
                match *control {
                    ControlEvent::PitchBend { at, semitones } => {
                        events.push((frame(at), Event::Bend(semitones)));
                    }
                    ControlEvent::Sustain { at, down } => {
                        events.push((frame(at), Event::Pedal(down)))
                    }
                }
            }
        }
        // stable: at one frame, in `Event::order`, then as given
        events.sort_by_key(|(at, event)| (*at, event.order()));

        let frames = frame(end + f64::from(tail_secs.max(0.0)));
        let mut left = vec![0.0f32; frames];
        let mut right = vec![0.0f32; frames];

        // the engines this render needs, each reset and given its patch
        let mut wanted: Vec<Voice> = events
            .iter()
            .filter_map(|(_, event)| match event {
                Event::On(voice, ..) => Some(*voice),
                _ => None,
            })
            .collect();
        wanted.sort_unstable();
        wanted.dedup();
        // ⚠ Built in turn where missing (the RC mark, 2026-11-12). They were
        // built on threads side by side when each cost half a second; since
        // `synth::engine::factory_wavetables` shares one table set an engine is
        // its buffers, and a thread is a panic in the browser tab this crate
        // also reaches.
        for voice in &wanted {
            let rate = self.rate;
            let engine = self
                .engines
                .entry(*voice)
                .or_insert_with(|| SynthEngine::new(rate));
            if (engine.sample_rate() - rate).abs() > f32::EPSILON {
                engine.set_sample_rate(rate);
            }
            match (sound, voice) {
                (Sound::Toner(Toner::Preset(id)), Voice::Pitched) => {
                    engine.set_patch(id.build());
                    // seeded from the preset, as an audition is: the same notes
                    // render the same bytes, every time
                    engine.seed_voices(crate::slot::seed_of(id));
                }
                (Sound::Patch(patch, seed), Voice::Pitched) => {
                    engine.set_patch(patch.clone());
                    engine.seed_voices(seed);
                }
                (Sound::Toner(Toner::DrumMachine(machine)), Voice::Drum(lane)) => {
                    if let Some(patch) = drumkit::patch_for(machine, *lane) {
                        engine.set_patch(patch);
                    }
                    engine.seed_voices(u64::from(gm_drum_note(*lane)));
                }
                _ => {}
            }
            engine.all_notes_off();
            engine.reset();
            engine.set_pitch_bend(0.0);
        }

        // ⛔⛔ **Every engine on its own thread, the bytes unchanged**
        // (`shared-v21`, Freally Flipcopy's TASK-110). The engines took turns a
        // block at a time — a drum machine is one engine a lane, so an 8-bar
        // loop rendered six full synths one after another (measured: ~5 s of
        // CPU for 18 s of a kit). Each now renders on its own thread, through
        // **the same blocks** the turns cut (`schedule`: at every event of
        // every voice), with only its own events — and the engines are summed
        // in the same order they were added in, so every sample is the same,
        // bit for bit (`the_engines_in_parallel_render_what_they_did_in_turn`).
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let damp_at = frames.saturating_sub((0.25 * self.rate) as usize);
        let blocks = schedule(&events, frames, damp_at);
        let mut players: Vec<Player<'_>> = self
            .engines
            .iter_mut()
            .filter(|(voice, _)| wanted.contains(voice))
            .map(|(voice, engine)| Player {
                voice: *voice,
                engine,
                pedal: false,
                held: Vec::new(),
            })
            .collect();
        let mut outs: Vec<(Vec<f32>, Vec<f32>)> = vec![(Vec::new(), Vec::new()); players.len()];
        for chunk in chunks(&blocks) {
            let (from, len) = (chunk[0].at, chunk.iter().map(|b| b.n).sum::<usize>());
            for (l, r) in &mut outs {
                l.clear();
                l.resize(len, 0.0);
                r.clear();
                r.resize(len, 0.0);
            }
            if players.len() == 1 {
                let (l, r) = &mut outs[0];
                players[0].play(&events, chunk, l, r);
            } else {
                std::thread::scope(|scope| {
                    for (player, (l, r)) in players.iter_mut().zip(outs.iter_mut()) {
                        let events = &events;
                        scope.spawn(move || player.play(events, chunk, l, r));
                    }
                });
            }
            // summed in the voices' order, as the turns added them
            for (l, r) in &outs {
                for i in 0..len {
                    left[from + i] += l[i];
                    right[from + i] += r[i];
                }
            }
        }
        // the dampers fall on every engine kept, as they did when the turns
        // reached that frame — those this render did not play included
        if blocks.iter().any(|block| block.damp) {
            for (voice, engine) in &mut self.engines {
                if !wanted.contains(voice) {
                    engine.change_pedal();
                }
            }
        }
        RenderedNotes {
            left,
            right,
            unvoiced,
        }
    }
}

/// One run of frames every engine renders: from `at`, `n` long, after the
/// events at `events` (indices into the sorted list) and — with `damp` — after
/// the dampers fall at the render's end.
struct Block {
    at: usize,
    n: usize,
    events: std::ops::Range<usize>,
    damp: bool,
}

/// The blocks a render is cut into: at every event of every voice, at most
/// [`BLOCK`] long — exactly where the engines, taking turns, cut it.
fn schedule(events: &[(usize, Event)], frames: usize, damp_at: usize) -> Vec<Block> {
    let mut out = Vec::new();
    let (mut next, mut at, mut damped) = (0usize, 0usize, false);
    while at < frames {
        let damp = !damped && at >= damp_at;
        damped |= damp;
        let from = next;
        while next < events.len() && events[next].0 <= at {
            next += 1;
        }
        let until = events
            .get(next)
            .map_or(frames, |(frame, _)| (*frame).min(frames));
        let n = BLOCK.min(frames - at).min(until.saturating_sub(at).max(1));
        out.push(Block {
            at,
            n,
            events: from..next,
            damp,
        });
        at += n;
    }
    out
}

/// The most frames each engine renders before the engines are summed: about a
/// second and a half at 44.1 kHz, so the buffers a render holds stay small
/// however many lanes a kit has.
const CHUNK: usize = 1 << 16;

/// `blocks` in runs of whole blocks of about [`CHUNK`] frames.
fn chunks(blocks: &[Block]) -> impl Iterator<Item = &[Block]> {
    let mut rest = blocks;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let mut frames = 0;
        let take = rest
            .iter()
            .take_while(|block| {
                let fits = frames == 0 || frames + block.n <= CHUNK;
                frames += block.n;
                fits
            })
            .count();
        let (now, later) = rest.split_at(take);
        rest = later;
        Some(now)
    })
}

/// One engine's share of a render: its voice, its engine, and — for the
/// pitched one — the pedal and the notes it is holding.
struct Player<'a> {
    voice: Voice,
    engine: &'a mut SynthEngine,
    pedal: bool,
    held: Vec<u8>,
}

impl Player<'_> {
    /// Play `blocks` — this voice's events in them, the dampers where they
    /// fall — into `left`/`right` (the run's own frames, from its first block).
    fn play(
        &mut self,
        events: &[(usize, Event)],
        blocks: &[Block],
        left: &mut [f32],
        right: &mut [f32],
    ) {
        let start = blocks.first().map_or(0, |block| block.at);
        let pitched = self.voice == Voice::Pitched;
        for block in blocks {
            if block.damp {
                self.engine.change_pedal();
            }
            for (_, event) in &events[block.events.clone()] {
                match *event {
                    Event::On(voice, pitch, velocity) if voice == self.voice => {
                        // a re-strike under the pedal is struck, not held
                        if pitched {
                            self.held.retain(|&p| p != pitch);
                        }
                        self.engine.note_on(pitch, velocity);
                    }
                    Event::Off(voice, pitch) if voice == self.voice => {
                        if pitched && self.pedal {
                            self.held.push(pitch);
                        } else {
                            self.engine.note_off(pitch);
                        }
                    }
                    Event::Pedal(down) if pitched => {
                        self.pedal = down;
                        if !down {
                            for pitch in self.held.drain(..) {
                                self.engine.note_off(pitch);
                            }
                            // ⛔ A piano that rings a released note out
                            // (`PianoParams::repedal`) is damped by a pedal
                            // change, not by a note-off: lifting the pedal is
                            // one (review, 2026-10-12).
                            self.engine.change_pedal();
                        }
                    }
                    Event::Bend(semitones) if pitched => {
                        self.engine.set_pitch_bend(if semitones.is_finite() {
                            semitones
                        } else {
                            0.0
                        });
                    }
                    _ => {}
                }
            }
            let at = block.at - start;
            self.engine
                .process(&mut left[at..at + block.n], &mut right[at..at + block.n]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::taxonomy::{Genre, Instrument};

    const RATE: f32 = 48_000.0;

    fn piano() -> Toner {
        Toner::Preset(PresetId::new(Instrument::GrandPiano, Genre::Jazz, 0))
    }

    fn note(at: f64, hold: f64, pitch: u8) -> NoteEvent {
        NoteEvent {
            at,
            hold,
            pitch,
            velocity: 100,
        }
    }

    fn energy(samples: &[f32]) -> f32 {
        samples.iter().map(|s| s * s).sum::<f32>()
    }

    /// The fundamental, by autocorrelation over 80–1,000 Hz: the lag the
    /// signal best matches itself at. (Zero crossings count a piano's
    /// harmonics, not its pitch.)
    fn fundamental(samples: &[f32]) -> f32 {
        let (lo, hi) = ((RATE / 1_000.0) as usize, (RATE / 80.0) as usize);
        let n = samples.len() - hi;
        let score = |lag: usize| -> f32 { (0..n).map(|i| samples[i] * samples[i + lag]).sum() };
        let best = (lo..hi)
            .max_by(|&a, &b| score(a).total_cmp(&score(b)))
            .unwrap();
        RATE / best as f32
    }

    /// The renderer as it was until `shared-v21`: the engines taking turns,
    /// a block at a time — kept here, verbatim, as the reference the
    /// parallel one is held to.
    impl NoteRenderer {
        fn render_in_turns(
            &mut self,
            sound: Sound<'_>,
            notes: &[NoteEvent],
            controls: &[ControlEvent],
            tail_secs: f32,
        ) -> RenderedNotes {
            let rate = f64::from(self.rate);
            let frame = |seconds: f64| (seconds.max(0.0) * rate).round() as usize;
            let mut unvoiced = 0usize;
            let mut events: Vec<(usize, Event)> =
                Vec::with_capacity(notes.len() * 2 + controls.len());
            let mut end = 0.0f64;

            for note in notes {
                let voice = match sound {
                    Sound::Toner(Toner::Preset(_)) | Sound::Patch(..) => Voice::Pitched,
                    Sound::Toner(Toner::DrumMachine(machine)) => match lane_for_gm(note.pitch) {
                        Some(lane) if drumkit::voice_for(machine, lane).is_some() => {
                            Voice::Drum(lane)
                        }
                        _ => {
                            unvoiced += 1;
                            continue;
                        }
                    },
                };
                let hold = note.hold.max(0.0);
                let velocity = f32::from(note.velocity.clamp(1, 127)) / 127.0;
                // ⛔ the release a frame after the strike at least: at one frame
                // releases come first, and a note released before it was struck
                // would ring through the whole tail
                let on = frame(note.at);
                events.push((on, Event::On(voice, note.pitch, velocity)));
                events.push((
                    frame(note.at + hold).max(on + 1),
                    Event::Off(voice, note.pitch),
                ));
                end = end.max(note.at + hold);
            }
            if let Sound::Toner(Toner::Preset(_)) | Sound::Patch(..) = sound {
                for control in controls {
                    match *control {
                        ControlEvent::PitchBend { at, semitones } => {
                            events.push((frame(at), Event::Bend(semitones)));
                        }
                        ControlEvent::Sustain { at, down } => {
                            events.push((frame(at), Event::Pedal(down)))
                        }
                    }
                }
            }
            // stable: at one frame, in `Event::order`, then as given
            events.sort_by_key(|(at, event)| (*at, event.order()));

            let frames = frame(end + f64::from(tail_secs.max(0.0)));
            let mut left = vec![0.0f32; frames];
            let mut right = vec![0.0f32; frames];

            // the engines this render needs, each reset and given its patch
            let mut wanted: Vec<Voice> = events
                .iter()
                .filter_map(|(_, event)| match event {
                    Event::On(voice, ..) => Some(*voice),
                    _ => None,
                })
                .collect();
            wanted.sort_unstable();
            wanted.dedup();
            for voice in &wanted {
                let rate = self.rate;
                let engine = self
                    .engines
                    .entry(*voice)
                    .or_insert_with(|| SynthEngine::new(rate));
                if (engine.sample_rate() - rate).abs() > f32::EPSILON {
                    engine.set_sample_rate(rate);
                }
                match (sound, voice) {
                    (Sound::Toner(Toner::Preset(id)), Voice::Pitched) => {
                        engine.set_patch(id.build());
                        // seeded from the preset, as an audition is: the same notes
                        // render the same bytes, every time
                        engine.seed_voices(crate::slot::seed_of(id));
                    }
                    (Sound::Patch(patch, seed), Voice::Pitched) => {
                        engine.set_patch(patch.clone());
                        engine.seed_voices(seed);
                    }
                    (Sound::Toner(Toner::DrumMachine(machine)), Voice::Drum(lane)) => {
                        if let Some(patch) = drumkit::patch_for(machine, *lane) {
                            engine.set_patch(patch);
                        }
                        engine.seed_voices(u64::from(gm_drum_note(*lane)));
                    }
                    _ => {}
                }
                engine.all_notes_off();
                engine.reset();
                engine.set_pitch_bend(0.0);
            }

            let mut scratch_l = vec![0.0f32; BLOCK];
            let mut scratch_r = vec![0.0f32; BLOCK];
            let mut pedal = false;
            let mut held: Vec<u8> = Vec::new();
            let mut next = 0usize;
            let mut at = 0usize;
            // ⛔ **The end of the render changes the pedal** (review, 2026-10-12):
            // a piano that rings a released note out was still loud when the file
            // stopped, so it ended on a cut. A quarter-second out, its dampers
            // fall and it ends on silence. Nothing else hears it.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let damp_at = frames.saturating_sub((0.25 * self.rate) as usize);
            let mut damped = false;
            while at < frames {
                if !damped && at >= damp_at {
                    for engine in self.engines.values_mut() {
                        engine.change_pedal();
                    }
                    damped = true;
                }
                // everything due now, in order
                while next < events.len() && events[next].0 <= at {
                    match events[next].1 {
                        Event::On(voice, pitch, velocity) => {
                            if let Some(engine) = self.engines.get_mut(&voice) {
                                // a re-strike under the pedal is struck, not held
                                if voice == Voice::Pitched {
                                    held.retain(|&p| p != pitch);
                                }
                                engine.note_on(pitch, velocity);
                            }
                        }
                        Event::Off(voice, pitch) => {
                            if voice == Voice::Pitched && pedal {
                                held.push(pitch);
                            } else if let Some(engine) = self.engines.get_mut(&voice) {
                                engine.note_off(pitch);
                            }
                        }
                        Event::Pedal(down) => {
                            pedal = down;
                            if !down {
                                if let Some(engine) = self.engines.get_mut(&Voice::Pitched) {
                                    for pitch in held.drain(..) {
                                        engine.note_off(pitch);
                                    }
                                    // ⛔ A piano that rings a released note out
                                    // (`PianoParams::repedal`) is damped by a pedal
                                    // change, not by a note-off: lifting the pedal is
                                    // one (review, 2026-10-12).
                                    engine.change_pedal();
                                }
                            }
                        }
                        Event::Bend(semitones) => {
                            if let Some(engine) = self.engines.get_mut(&Voice::Pitched) {
                                engine.set_pitch_bend(if semitones.is_finite() {
                                    semitones
                                } else {
                                    0.0
                                });
                            }
                        }
                    }
                    next += 1;
                }
                // render to the next event, at most a block
                let until = events
                    .get(next)
                    .map_or(frames, |(frame, _)| (*frame).min(frames));
                let n = BLOCK.min(frames - at).min(until.saturating_sub(at).max(1));
                for voice in &wanted {
                    if let Some(engine) = self.engines.get_mut(voice) {
                        engine.process(&mut scratch_l[..n], &mut scratch_r[..n]);
                        for i in 0..n {
                            left[at + i] += scratch_l[i];
                            right[at + i] += scratch_r[i];
                        }
                    }
                }
                at += n;
            }
            RenderedNotes {
                left,
                right,
                unvoiced,
            }
        }
    }

    /// The sound a test renders: a toner, or a patch.
    fn both(
        r: &mut NoteRenderer,
        sound: Sound<'_>,
        notes: &[NoteEvent],
        controls: &[ControlEvent],
    ) -> (RenderedNotes, RenderedNotes) {
        let parallel = r.render_sound(sound, notes, controls, 1.0);
        let turns = r.render_in_turns(sound, notes, controls, 1.0);
        (parallel, turns)
    }

    /// ⛔⛔ `shared-v21` (Freally Flipcopy's TASK-110): the engines rendering in
    /// parallel render what they rendered taking turns, sample for sample — a
    /// kit's lanes, a pedalled and bent piano, an edited patch — over renders
    /// several chunks long.
    #[test]
    fn the_engines_in_parallel_render_what_they_did_in_turn() {
        let mut r = NoteRenderer::new(44_100.0);
        let mut kit = Vec::new();
        for beat in 0..32 {
            let at = f64::from(beat) * 0.25;
            kit.push(note(at, 0.1, 42));
            if beat % 4 == 0 {
                kit.push(note(at, 0.2, 36));
            }
            if beat % 8 == 4 {
                kit.push(note(at, 0.2, 38));
                kit.push(note(at, 0.2, 39));
            }
        }
        kit.push(note(7.5, 0.3, 46));
        kit.push(note(3.0, 0.3, 57)); // no lane answers it
        let (parallel, turns) = both(
            &mut r,
            Sound::Toner(Toner::DrumMachine(Machine::Tr808)),
            &kit,
            &[],
        );
        assert!(energy(&parallel.left) > 0.0);
        assert_eq!(parallel, turns, "the kit");

        let line: Vec<NoteEvent> = (0..16)
            .map(|i| note(f64::from(i) * 0.4, 0.3, 55 + (i % 7) as u8))
            .collect();
        let controls = [
            ControlEvent::Sustain {
                at: 1.0,
                down: true,
            },
            ControlEvent::PitchBend {
                at: 2.0,
                semitones: 1.5,
            },
            ControlEvent::PitchBend {
                at: 3.0,
                semitones: 0.0,
            },
            ControlEvent::Sustain {
                at: 4.5,
                down: false,
            },
        ];
        let (parallel, turns) = both(&mut r, Sound::Toner(piano()), &line, &controls);
        assert_eq!(parallel, turns, "the piano, pedalled and bent");

        let id = PresetId::new(Instrument::GrandPiano, Genre::Jazz, 0);
        let mut patch = id.build();
        patch.master_gain *= 0.8;
        let (parallel, turns) = both(&mut r, Sound::Patch(&patch, 7), &line, &controls);
        assert_eq!(parallel, turns, "an edited patch");
    }

    /// ⛔ A note too short for a frame is still released: its release lands a
    /// frame after its strike, never on it — at one frame releases come first,
    /// and a note released before it is struck rings through the whole tail.
    #[test]
    fn a_note_shorter_than_a_frame_is_released_all_the_same() {
        let mut r = NoteRenderer::new(RATE);
        let zero = r.render(piano(), &[note(0.0, 0.0, 60)], &[], 1.0);
        let one = r.render(piano(), &[note(0.0, 1.0 / f64::from(RATE), 60)], &[], 1.0);
        let n = zero.left.len().min(one.left.len());
        let apart = zero.left[..n]
            .iter()
            .zip(&one.left[..n])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(
            apart < 1e-6,
            "the zero-length note was never released: {apart}"
        );
    }

    #[test]
    fn a_new_rate_keeps_the_warm_engines_and_renders_at_it() {
        let mut r = NoteRenderer::new(RATE);
        r.render(piano(), &[note(0.0, 0.25, 60)], &[], 0.25);
        let warm = r.engines.len();
        r.set_sample_rate(44_100.0);
        let out = r.render(piano(), &[note(0.0, 0.25, 60)], &[], 0.25);
        assert_eq!(out.left.len(), 22_050, "half a second at the new rate");
        assert!(energy(&out.left) > 0.0);
        assert_eq!(r.engines.len(), warm, "no engine was rebuilt");
    }

    #[test]
    fn a_melody_sounds_where_its_notes_are_and_lasts_to_its_tail() {
        let mut r = NoteRenderer::new(RATE);
        let out = r.render(piano(), &[note(0.5, 0.5, 60), note(1.0, 0.5, 64)], &[], 2.5);
        assert_eq!(
            out.left.len(),
            ((1.5 + 2.5) * f64::from(RATE)).round() as usize,
            "the music and its tail"
        );
        let first = (0.5 * RATE) as usize;
        assert!(
            energy(&out.left[..first - 10]) == 0.0,
            "silence before the first note"
        );
        assert!(
            energy(&out.left[first..first + 4_800]) > 0.0,
            "the note sounds on its frame"
        );
        assert_eq!(out.unvoiced, 0);
    }

    /// ⛔ `shared-v11`: the edited-patch path is the preset path, byte for
    /// byte, when nothing was edited — so a caller can always take it.
    #[test]
    fn an_unedited_patch_renders_exactly_as_its_preset() {
        let id = PresetId::new(Instrument::GrandPiano, Genre::Jazz, 0);
        let notes = [note(0.0, 0.3, 60), note(0.3, 0.3, 67)];
        let bend = [ControlEvent::PitchBend {
            at: 0.1,
            semitones: 1.0,
        }];
        let preset = NoteRenderer::new(RATE).render(Toner::Preset(id), &notes, &bend, 0.5);
        let patch =
            NoteRenderer::new(RATE).render_patch(&id.build(), preset_seed(id), &notes, &bend, 0.5);
        assert_eq!(preset, patch);
        // and an edit is heard
        let mut edited = id.build();
        // ▶ the master gain, which every engine (modelled or wavetable) obeys
        edited.master_gain *= 0.5;
        let shaped =
            NoteRenderer::new(RATE).render_patch(&edited, preset_seed(id), &notes, &[], 0.5);
        assert_ne!(
            shaped,
            NoteRenderer::new(RATE).render(Toner::Preset(id), &notes, &[], 0.5)
        );
    }

    #[test]
    fn the_same_notes_render_the_same_bytes() {
        let notes = [note(0.0, 0.3, 60), note(0.3, 0.3, 67)];
        let a = NoteRenderer::new(RATE).render(piano(), &notes, &[], 1.0);
        let mut warm = NoteRenderer::new(RATE);
        warm.render(piano(), &[note(0.0, 2.0, 40)], &[], 1.0);
        let b = warm.render(piano(), &notes, &[], 1.0);
        assert_eq!(a, b, "a warm renderer starts from nothing, every time");
    }

    #[test]
    fn the_sustain_pedal_holds_a_released_note() {
        // ⚠ A piano whose release damps: the acoustic ones now ring a released
        // note out by themselves (`synth::piano::PianoParams::repedal`).
        let id = PresetId::new(Instrument::GrandPiano, Genre::Jazz, 0);
        let mut patch = id.build();
        patch.model.piano.repedal = false;
        let notes = [note(0.0, 0.2, 60)];
        let dry = NoteRenderer::new(RATE).render_patch(&patch, preset_seed(id), &notes, &[], 1.5);
        let pedalled = NoteRenderer::new(RATE).render_patch(
            &patch,
            preset_seed(id),
            &notes,
            &[
                ControlEvent::Sustain {
                    at: 0.0,
                    down: true,
                },
                ControlEvent::Sustain {
                    at: 1.2,
                    down: false,
                },
            ],
            1.5,
        );
        let late = |s: &[f32]| energy(&s[(0.8 * RATE) as usize..(1.1 * RATE) as usize]);
        assert!(
            late(&pedalled.left) > 2.0 * late(&dry.left),
            "held by the pedal, not released at 0.2 s"
        );
    }

    /// ⛔ On a piano that rings a released note out, lifting the pedal damps it
    /// (review, 2026-10-12) — a note-off alone no longer does.
    #[test]
    fn lifting_the_pedal_damps_a_ringing_piano() {
        let notes = [note(0.0, 0.2, 60)];
        let pedal = |up: f64| {
            [
                ControlEvent::Sustain {
                    at: 0.0,
                    down: true,
                },
                ControlEvent::Sustain {
                    at: up,
                    down: false,
                },
            ]
        };
        let lifted = NoteRenderer::new(RATE).render(piano(), &notes, &pedal(1.0), 1.5);
        let held = NoteRenderer::new(RATE).render(piano(), &notes, &pedal(2.4), 1.5);
        let late = |s: &[f32]| energy(&s[(1.3 * RATE) as usize..(1.6 * RATE) as usize]);
        assert!(
            late(&lifted.left) < 0.05 * late(&held.left),
            "the pedal came up and the piano rang on"
        );
    }

    /// ⛔ A render ends on silence, not on a cut through a ringing piano.
    #[test]
    fn a_render_ends_on_the_dampers_not_a_cut() {
        let out = NoteRenderer::new(RATE).render(piano(), &[note(0.0, 0.3, 60)], &[], 1.0);
        let n = out.left.len();
        let last = energy(&out.left[n - 240..]) / 240.0;
        let before =
            energy(&out.left[n - (0.6 * RATE) as usize..n - (0.5 * RATE) as usize]) / (0.1 * RATE);
        assert!(
            last < 0.001 * before,
            "the file ended mid-ring: {last} against {before}"
        );
    }

    #[test]
    fn a_pitch_bend_moves_the_pitch() {
        let notes = [note(0.0, 1.0, 57)];
        let straight = NoteRenderer::new(RATE).render(piano(), &notes, &[], 0.0);
        let bent = NoteRenderer::new(RATE).render(
            piano(),
            &notes,
            &[ControlEvent::PitchBend {
                at: 0.0,
                semitones: 2.0,
            }],
            0.0,
        );
        let window = |s: &[f32]| fundamental(&s[(0.2 * RATE) as usize..(0.5 * RATE) as usize]);
        let (a, b) = (window(&straight.left), window(&bent.left));
        // two semitones up is ×1.1225 (to within a lag of rounding)
        assert!((b / a - 1.1225).abs() < 0.02, "{a} Hz → {b} Hz");
    }

    #[test]
    fn drums_sound_through_the_machine_and_a_note_no_lane_answers_is_counted() {
        let mut r = NoteRenderer::new(RATE);
        let kick = gm_drum_note(Lane::Kick);
        let out = r.render(
            Toner::DrumMachine(Machine::Tr808),
            &[note(0.0, 0.1, kick), note(0.5, 0.1, 127)],
            &[ControlEvent::PitchBend {
                at: 0.0,
                semitones: 12.0,
            }],
            0.5,
        );
        assert!(
            energy(&out.left[..(0.4 * RATE) as usize]) > 0.0,
            "the kick sounds"
        );
        assert_eq!(
            out.unvoiced, 1,
            "GM 127 is no drum lane: counted, not guessed"
        );
        assert_eq!(lane_for_gm(kick), Some(Lane::Kick));
    }

    #[test]
    fn nothing_to_render_is_silence_as_long_as_the_tail() {
        let out = NoteRenderer::new(RATE).render(piano(), &[], &[], 0.5);
        assert_eq!(out.left.len(), (0.5 * RATE) as usize);
        assert!(energy(&out.left) == 0.0);
    }
}
