//! ⛔⛔ **AN AUDIO EFFECT HEARS ITS TRACK'S NOTES** — the routing the M12–M14 effects were
//! proved without.
//!
//! # What was missing
//!
//! Eight stock audio effects built this run answer MIDI — `Wavelyne Compressor`'s note
//! trigger, the Filter's and the Phaser's MIDI source, `Wavelyne Voice Changer`'s Monotone and
//! its key-set interval, and four more on branches still to merge — and each builder proved its
//! device with notes placed in its block by hand. The graph handed notes to an INSTRUMENT only
//! (`DeviceRack::process_notes_out`): every effect ran every block with an empty
//! `Block::notes`, so in the app each of those controls was dead.
//!
//! # What is asserted
//!
//! ⛔ **On the audio**: the pitch the Voice Changer sings, the level the Compressor leaves, the
//! frames a hosted effect is handed. The notes are the ones that reach the track — its clips (a
//! `NoteBank` stream, which is what the worker makes of a MIDI clip), a keyboard, a part routed
//! from another track — after the note devices before the instrument. ⚠ And the other half: an
//! audio track's effect, and an effect that does not ask, hear none.

use std::sync::{Arc, Mutex};

use wavelyne_audio::graph::RenderPlan;
use wavelyne_audio::live::LiveNotes;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::midi::Message;
use wavelyne_audio::mixer::{
    ChainSlot, ChannelId, ChannelKind, HostedSlot, Mixer, NoVoices, StockSlot, Voices,
};
use wavelyne_audio::notes::{NoteBank, NoteEvent};
use wavelyne_audio::player::PlayerBank;
use wavelyne_audio::rack::ForeignDevice;
use wavelyne_audio::taps::Taps;
use wavelyne_dsp::device::{Context, Domain, NoteMessage, TimedNote};
use wavelyne_studio::yin::Yin;

// ⚠ An integration test binary links the whole crate's dependency list — see the note in
// `audio_thread.rs`.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
#[cfg(target_os = "windows")]
use windows as _;

/// The rate everything here runs at.
const RATE: f64 = 48_000.0;

/// One block of frames. ⚠ One subtick per frame, so a note's subtick IS its frame.
const BLOCK: usize = 1_024;

/// The pitch of MIDI note `note`, in Hz.
fn hz_of(note: u8) -> f32 {
    440.0 * 2.0_f32.powf((f32::from(note) - 69.0) / 12.0)
}

/// ⛔ **A sung "ah" at `hz`**, `frames` long: every harmonic under 5 kHz at 1/k, lifted by two
/// formant humps at 700 and 1200 Hz — the voice `Wavelyne Voice Changer`'s own tests sing.
fn vowel(hz: f64, frames: usize) -> Vec<f32> {
    let hump = |f: f64, at: f64, width: f64| (-((f - at) / width).powi(2)).exp();
    let mut phase = 0.0_f64;
    (0..frames)
        .map(|_| {
            phase = (phase + hz / RATE).fract();
            let mut x = 0.0;
            let mut k = 1.0;
            while k * hz < 5_000.0 {
                let f = k * hz;
                let amplitude =
                    (1.0 + 5.0 * hump(f, 700.0, 120.0) + 4.0 * hump(f, 1_200.0, 150.0)) / k;
                x += amplitude * (core::f64::consts::TAU * k * phase).sin();
                k += 1.0;
            }
            #[allow(clippy::cast_possible_truncation)]
            let sample = (0.08 * x) as f32;
            sample
        })
        .collect()
}

/// A steady 1 kHz sine at `level`, `frames` long — what a compressor is heard on.
fn tone(level: f64, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|n| {
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let sample =
                (level * (core::f64::consts::TAU * 1_000.0 * n as f64 / RATE).sin()) as f32;
            sample
        })
        .collect()
}

/// ⛔ **A stock device by its id, `controls` set by control id and the rest at their defaults.**
fn stock(type_id: &str, controls: &[(&str, f64)]) -> ChainSlot {
    let Some(spec) = wavelyne_dsp::registry::find(type_id) else {
        panic!("{type_id} is not on the roster");
    };
    let mut params = spec.defaults();
    for (id, value) in controls {
        let Some(at) = spec.index_of(id) else {
            panic!("{type_id} has no control {id}");
        };
        params[at] = *value;
    }
    StockSlot {
        type_id: type_id.to_owned(),
        params,
        state: Vec::new(),
        samples: Vec::new(),
        key: None,
    }
    .into()
}

/// ⛔ `Wavelyne Voice Changer` in **Monotone**, Pitch −12: with no key it sings middle C (the C
/// an octave above it, moved down an octave); with a key, the key.
fn monotone() -> ChainSlot {
    stock("voice_changer", &[("mode", 2.0), ("pitch", -12.0)])
}

/// ⛔ `Wavelyne Compressor` keyed by its **Notes** trigger: a held key is a full-scale
/// trigger, 20 dB over a −20 dB threshold at 8:1 — the dsp crate's own fixture.
fn note_trigger() -> ChainSlot {
    stock(
        "compressor",
        &[
            ("style", 2.0),
            ("trigger", 3.0),
            ("threshold", -20.0),
            ("ratio", 8.0),
        ],
    )
}

/// What the Voice Changer delays its voice by, as the graph builds it.
fn changer_latency() -> usize {
    let Some(spec) = wavelyne_dsp::registry::find("voice_changer") else {
        panic!("Wavelyne Voice Changer is not on the roster");
    };
    let saved: Vec<(usize, f64)> = [("mode", 2.0), ("pitch", -12.0)]
        .iter()
        .filter_map(|(id, value)| spec.index_of(id).map(|at| (at, *value)))
        .collect();
    match wavelyne_dsp::registry::build_with("voice_changer", &saved, RATE, BLOCK) {
        Some(device) => device.latency_samples() as usize,
        None => panic!("Wavelyne Voice Changer does not build"),
    }
}

/// A track named `name` on `mixer`, its strip handed to `set`.
fn track(
    mixer: &mut Mixer,
    name: &str,
    set: impl FnOnce(&mut wavelyne_audio::mixer::Channel),
) -> ChannelId {
    let id = mixer.add(ChannelKind::Track, name);
    let Some(strip) = mixer.get_mut(id) else {
        panic!("the channel that was just added is not there");
    };
    set(strip);
    id
}

/// ⛔ **One session, rendered block by block.**
struct Session<'a> {
    mixer: &'a Mixer,
    /// The arrangement's notes: `(stream slot, event)`, at their subticks — their frames.
    clips: &'a [(usize, NoteEvent)],
    /// Notes played by hand: `(block, live lane, message)`.
    keys: &'a [(usize, usize, Message)],
    /// What each player slot plays, by slot.
    players: &'a [Vec<f32>],
    /// What the interface's one input carries.
    input: &'a [f32],
    /// How many blocks.
    blocks: usize,
}

impl Session<'_> {
    /// The plan this session renders: offered as lanes (what the live stream and a bounce
    /// build), or every node in one pass.
    fn plan(&self, plugins: &mut dyn Voices, one_pass: bool) -> RenderPlan {
        let built = if one_pass {
            self.mixer.to_graph_in_one_pass(BLOCK, plugins)
        } else {
            self.mixer.to_graph(BLOCK, plugins)
        };
        match built {
            Ok(plan) => plan,
            Err(error) => panic!("the render plan does not build: {error:?}"),
        }
    }

    /// ⛔ **The left channel of the master, every block**, through `plan`.
    fn render_with(&self, mut plan: RenderPlan) -> Vec<f32> {
        let slots = self.players.len().max(1);
        let notes = Arc::new(NoteBank::new(slots));
        for (slot, event) in self.clips {
            if let Some(ring) = notes.ring(*slot) {
                assert_eq!(ring.push(&[*event]), 1, "the note ring is full");
            }
        }
        let players = Arc::new(PlayerBank::new(slots));
        let live = Arc::new(LiveNotes::new(self.mixer.channels().len()));
        plan.set_notes(Arc::clone(&notes));
        plan.set_players(Arc::clone(&players));
        plan.set_live(Arc::clone(&live));
        plan.set_rolling(true);
        let meters = Meters::new(self.mixer.channels().len());
        let mut output = vec![0.0_f32; BLOCK * 2];
        let mut silence = vec![0.0_f32; BLOCK];
        let mut left = Vec::with_capacity(self.blocks * BLOCK);
        let mut stereo = vec![0.0_f32; BLOCK * 2];
        for block in 0..self.blocks {
            let from = block * BLOCK;
            for (slot, audio) in self.players.iter().enumerate() {
                if let (Some(ring), Some(part)) =
                    (players.ring(slot), audio.get(from..from + BLOCK))
                {
                    for (frame, sample) in part.iter().enumerate() {
                        stereo[frame * 2] = *sample;
                        stereo[frame * 2 + 1] = *sample;
                    }
                    assert_eq!(ring.push(&stereo), BLOCK * 2, "the player ring is full");
                }
            }
            for (at, lane, message) in self.keys {
                if *at == block {
                    assert!(live.push(*lane, *message), "the keyboard's queue is full");
                }
            }
            let input = match self.input.get(from..from + BLOCK) {
                Some(part) => part,
                None => {
                    silence.fill(0.0);
                    &silence[..]
                }
            };
            plan.set_span(from as u64, (from + BLOCK) as u64);
            plan.process(input, 1, &mut output, 2, BLOCK, &meters, &Taps::none());
            left.extend(output.iter().step_by(2));
        }
        left
    }

    /// The session through the plan the live stream builds — its channels offered as lanes.
    fn render(&self, plugins: &mut dyn Voices) -> Vec<f32> {
        let plan = self.plan(plugins, false);
        self.render_with(plan)
    }
}

/// ⛔ **The pitch of the 8 192 frames from `at`**, read between `lo` and `hi` Hz.
fn pitch_of(x: &[f32], at: usize, lo: f32, hi: f32) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let found = Yin::with_range(RATE as f32, 8_192, lo, hi).detect(&x[at..at + 8_192]);
    match found {
        Some((hz, _)) => hz,
        None => panic!("no pitch at frame {at}"),
    }
}

/// How far `got` is from `want`, in cents.
fn cents(got: f32, want: f32) -> f32 {
    1_200.0 * (got / want).log2()
}

/// ⛔ **The voice at `at` sings MIDI note `note`**, within ten cents.
fn assert_sings(x: &[f32], at: usize, note: u8, what: &str) {
    let want = hz_of(note);
    let got = pitch_of(x, at, want * 0.7, want * 1.4);
    assert!(
        cents(got, want).abs() <= 10.0,
        "⛔ {what}: {got:.1} Hz at frame {at}, MIDI {note} ({want:.1} Hz) wanted — {:.0} cents \
         off. Middle C (261.6 Hz) is what the Voice Changer sings when no key reaches it.",
        cents(got, want)
    );
}

/// The RMS of `x[from..to]`, in dB.
fn rms_db(x: &[f32], from: usize, to: usize) -> f64 {
    let part = &x[from..to];
    #[allow(clippy::cast_precision_loss)]
    let mean = part.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / part.len() as f64;
    10.0 * mean.max(1e-30).log10()
}

/// A note-on of the arrangement's at subtick (frame) `at`.
fn on(at: u64, note: u8) -> NoteEvent {
    NoteEvent::on(at, note, 100)
}

/// A note-off of the arrangement's at subtick (frame) `at`.
fn off(at: u64, note: u8) -> NoteEvent {
    NoteEvent::off(at, note)
}

// ─────────────────────────────────────────────────────────────────────────────
// The clip's notes reach the effect
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn a_voice_changer_in_monotone_follows_the_clips_notes() {
    // ⛔ A voice at 220 Hz on a MIDI track whose clip holds E4 and then strikes G4 over it.
    // Monotone sings the newest held key; with no key it sings middle C.
    let blocks = 80;
    let voice = vowel(220.0, blocks * BLOCK);
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    track(&mut mixer, "Vox", |strip| {
        strip.player = Some(0);
        strip.notes = Some(0);
        strip.chain = vec![monotone()];
    });
    let clips = [(0, on(500, 64)), (0, on(40_500, 67))];
    let session = Session {
        mixer: &mixer,
        clips: &clips,
        keys: &[],
        players: &[voice],
        input: &[],
        blocks,
    };
    let laned = session.plan(&mut NoVoices, false);
    assert!(
        laned.lane_count() >= 1,
        "⚠ the track did not render as a lane, so the lane's path is not what this measures"
    );
    let heard = session.render_with(laned);
    let late = changer_latency();
    assert_sings(&heard, 16_000 + late, 64, "E4 held by the clip");
    assert_sings(&heard, 56_000 + late, 67, "G4 struck over it");

    // ⛔ And the same bits in one pass: the lane's path and the trunk's agree.
    let one_pass = session.render_with(session.plan(&mut NoVoices, true));
    assert!(
        heard
            .iter()
            .zip(&one_pass)
            .all(|(a, b)| a.to_bits() == b.to_bits()),
        "⛔ the track rendered as a lane and in one pass sang different notes"
    );
}

#[test]
fn the_compressors_note_trigger_fires_on_the_clips_notes() {
    // ⛔ A steady tone on a track that hears the interface (the trunk's path), its clip holding a
    // key: the Notes trigger is full scale while it is held — over 10 dB of reduction, measured
    // in the output against the same session with no note.
    let blocks = 48;
    let signal = tone(0.1, blocks * BLOCK);
    let level = |clips: &[(usize, NoteEvent)]| {
        let mut mixer = Mixer::new();
        mixer.set_sample_rate(RATE);
        track(&mut mixer, "Bass", |strip| {
            strip.input = Some(0);
            strip.monitor = true;
            strip.notes = Some(0);
            strip.chain = vec![note_trigger()];
        });
        let session = Session {
            mixer: &mixer,
            clips,
            keys: &[],
            players: &[Vec::new()],
            input: &signal,
            blocks,
        };
        let heard = session.render(&mut NoVoices);
        rms_db(&heard, 24_000, 48_000)
    };
    let open = level(&[]);
    let held = level(&[(0, on(500, 36))]);
    assert!(open > -30.0, "the tone never came through: {open:.1} dB");
    assert!(
        held < open - 10.0,
        "⛔ a held clip note did not trigger the Compressor: {held:.1} dB against {open:.1} dB \
         with no note"
    );
}

#[test]
fn a_note_device_earlier_in_the_chain_transposes_what_the_effect_hears() {
    // ⛔ The clip holds C♯4. `Wavelyne Scale` in C major, rounding up, makes it D4 before the
    // instrument's place — and the effect after it hears what the note device made, not the
    // clip.
    let blocks = 32;
    let voice = vowel(220.0, blocks * BLOCK);
    let sung = |note_chain: Vec<ChainSlot>| {
        let mut mixer = Mixer::new();
        mixer.set_sample_rate(RATE);
        track(&mut mixer, "Vox", |strip| {
            strip.player = Some(0);
            strip.notes = Some(0);
            strip.notes_chain = note_chain;
            strip.chain = vec![monotone()];
        });
        let clips = [(0, on(500, 61))];
        let session = Session {
            mixer: &mixer,
            clips: &clips,
            keys: &[],
            players: std::slice::from_ref(&voice),
            input: &[],
            blocks,
        };
        session.render(&mut NoVoices)
    };
    let late = changer_latency();
    let plain = sung(Vec::new());
    assert_sings(&plain, 16_000 + late, 61, "C♯4 from the clip");
    let scaled = sung(vec![stock("scale", &[("direction", 1.0)])]);
    assert_sings(
        &scaled,
        16_000 + late,
        62,
        "C♯4 moved up to D4 by Wavelyne Scale",
    );
}

#[test]
fn a_part_routed_from_another_track_reaches_the_effect() {
    // ⛔ Live's *MIDI From*: the Keys track's clip holds E4, the Vox track plays the voice and
    // takes its notes from Keys (`Channel::notes_from`). Its Voice Changer sings E4.
    let blocks = 32;
    let voice = vowel(220.0, blocks * BLOCK);
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let keys = track(&mut mixer, "Keys", |strip| {
        strip.notes = Some(0);
    });
    track(&mut mixer, "Vox", |strip| {
        strip.player = Some(1);
        strip.notes = Some(1);
        strip.notes_from = Some(keys);
        strip.chain = vec![monotone()];
    });
    let clips = [(0, on(500, 64))];
    let session = Session {
        mixer: &mixer,
        clips: &clips,
        keys: &[],
        players: &[Vec::new(), voice],
        input: &[],
        blocks,
    };
    let heard = session.render(&mut NoVoices);
    assert_sings(
        &heard,
        16_000 + changer_latency(),
        64,
        "E4 routed from Keys",
    );
}

#[test]
fn a_key_played_by_hand_reaches_the_effect() {
    // ⛔ The keyboard: a key pressed on the Vox track's lane, transport rolling, nothing in the
    // clip. Monotone sings it.
    let blocks = 32;
    let voice = vowel(220.0, blocks * BLOCK);
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let vox = track(&mut mixer, "Vox", |strip| {
        strip.player = Some(0);
        strip.notes = Some(0);
        strip.chain = vec![monotone()];
    });
    let Some(lane) = mixer.index_of(vox) else {
        panic!("the Vox track has no place in the mixer");
    };
    let keys = [(0, lane, Message::note_on(64, 100))];
    let session = Session {
        mixer: &mixer,
        clips: &[],
        keys: &keys,
        players: &[voice],
        input: &[],
        blocks,
    };
    let heard = session.render(&mut NoVoices);
    assert_sings(&heard, 16_000 + changer_latency(), 64, "E4 played by hand");
}

#[test]
fn a_keyed_compressor_still_hears_its_tracks_notes() {
    // ⛔ TASK-424 splits a keyed device and what follows it into a lane of their own, so the
    // channel waits for its key only from there. A device that is keyed AND hears notes must not
    // be split from the node that hands it its notes: the bass is keyed by a muted beat (the
    // ghost kick) and its Compressor triggered by its own clip's note.
    let blocks = 48;
    let beat = vowel(110.0, blocks * BLOCK);
    let signal = tone(0.1, blocks * BLOCK);
    let level = |clips: &[(usize, NoteEvent)]| {
        let mut mixer = Mixer::new();
        mixer.set_sample_rate(RATE);
        let kick = track(&mut mixer, "Beat", |strip| {
            strip.player = Some(0);
            strip.mute = true;
            strip.chain = vec![stock("utility", &[])];
        });
        track(&mut mixer, "Bass", |strip| {
            strip.player = Some(1);
            strip.notes = Some(1);
            strip.key_from = Some(kick);
            strip.chain = vec![note_trigger()];
        });
        let session = Session {
            mixer: &mixer,
            clips,
            keys: &[],
            players: &[beat.clone(), signal.clone()],
            input: &[],
            blocks,
        };
        let heard = session.render(&mut NoVoices);
        rms_db(&heard, 24_000, 48_000)
    };
    let open = level(&[]);
    let held = level(&[(1, on(500, 36))]);
    assert!(open > -30.0, "the bass never came through: {open:.1} dB");
    assert!(
        held < open - 10.0,
        "⛔ the keyed Compressor never heard its track's note: {held:.1} dB against {open:.1} dB"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// And nobody else's
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn an_audio_tracks_effect_sees_no_notes() {
    // ⛔ A MIDI track's clip holds E4 beside an audio track with the same Voice Changer. The
    // audio track has no notes of its own — none at all, or a stream with nothing in it — and
    // it sings middle C, never the other track's key.
    let blocks = 32;
    let voice = vowel(220.0, blocks * BLOCK);
    for stream in [None, Some(1)] {
        let mut mixer = Mixer::new();
        mixer.set_sample_rate(RATE);
        track(&mut mixer, "Keys", |strip| {
            strip.notes = Some(0);
            strip.chain = vec![monotone()];
        });
        track(&mut mixer, "Vox", |strip| {
            strip.player = Some(1);
            strip.notes = stream;
            strip.chain = vec![monotone()];
        });
        let clips = [(0, on(500, 64))];
        let session = Session {
            mixer: &mixer,
            clips: &clips,
            keys: &[],
            players: &[Vec::new(), voice.clone()],
            input: &[],
            blocks,
        };
        let heard = session.render(&mut NoVoices);
        assert_sings(
            &heard,
            16_000 + changer_latency(),
            60,
            &format!("the audio track (its stream {stream:?}) beside a MIDI track holding E4"),
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// A hosted effect with a note input
// ─────────────────────────────────────────────────────────────────────────────

/// What a hosted stand-in was handed: `(block, frame, note, on)`.
type Heard = Arc<Mutex<Vec<(usize, u32, u8, bool)>>>;

/// ⛔ **A hosted effect that records the notes it is handed** — with a note input when
/// `takes_notes`, without one when not.
struct Listening {
    heard: Heard,
    block: usize,
    takes_notes: bool,
}

impl ForeignDevice for Listening {
    fn process_foreign(
        &mut self,
        _samples: &mut [f64],
        notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        if let Ok(mut heard) = self.heard.lock() {
            for note in notes {
                match note.message {
                    NoteMessage::On { note: key, .. } => {
                        heard.push((self.block, note.frame, key, true))
                    }
                    NoteMessage::Off { note: key, .. } => {
                        heard.push((self.block, note.frame, key, false))
                    }
                    _ => {}
                }
            }
        }
        self.block += 1;
    }

    fn takes_notes(&self) -> bool {
        self.takes_notes
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn name(&self) -> &str {
        "Listening"
    }
}

/// The two stand-ins' keys.
const HEARS: [u8; 16] = [1; 16];
const DEAF: [u8; 16] = [2; 16];

/// The plugins a render takes.
struct Plugins {
    hears: Heard,
    deaf: Heard,
}

impl Voices for Plugins {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        let (heard, takes_notes) = match key {
            HEARS => (Arc::clone(&self.hears), true),
            DEAF => (Arc::clone(&self.deaf), false),
            _ => return None,
        };
        Some(Box::new(Listening {
            heard,
            block: 0,
            takes_notes,
        }))
    }
}

#[test]
fn a_hosted_effect_with_a_note_input_is_handed_the_notes_on_their_frames() {
    // ⛔ A VST 3 with an event input bus, a CLAP with a note port: it is handed the clip's notes
    // beside its block, each on its own frame — and a hosted effect without one is handed none.
    let hosted = |key: [u8; 16]| -> ChainSlot {
        HostedSlot {
            key,
            name: "Plugin".to_owned(),
            latency: 0,
        }
        .into()
    };
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    track(&mut mixer, "Vox", |strip| {
        strip.input = Some(0);
        strip.monitor = true;
        strip.notes = Some(0);
        strip.chain = vec![hosted(HEARS), hosted(DEAF)];
    });
    let clips = [(0, on(300, 64)), (0, off(700, 64)), (0, on(1_500, 67))];
    let session = Session {
        mixer: &mixer,
        clips: &clips,
        keys: &[],
        players: &[Vec::new()],
        input: &[],
        blocks: 3,
    };
    let mut plugins = Plugins {
        hears: Arc::new(Mutex::new(Vec::new())),
        deaf: Arc::new(Mutex::new(Vec::new())),
    };
    session.render(&mut plugins);
    let hears = plugins
        .hears
        .lock()
        .map(|heard| heard.clone())
        .unwrap_or_default();
    let deaf = plugins
        .deaf
        .lock()
        .map(|heard| heard.clone())
        .unwrap_or_default();
    assert_eq!(
        hears,
        vec![
            (0, 300, 64, true),
            (0, 700, 64, false),
            (1, 1_500 - BLOCK as u32, 67, true)
        ],
        "⛔ the hosted effect with a note input was not handed its track's notes on their frames"
    );
    assert!(
        deaf.is_empty(),
        "⛔ a hosted effect with no note input was handed notes: {deaf:?}"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// The roster
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn the_effects_that_take_notes_are_the_ones_that_answer_them() {
    // ⛔⛔ **The presence half.** A roster where nothing said it took notes would route nothing
    // and pass every guard above. Each of these reads `Block::notes` in its own process; each
    // is an audio effect (an instrument and a note device hear their notes whatever they say).
    //
    // ⚠ **At merge**: Wavelyne Shaper, Stutter, Tape Echo and Saturator each declare
    // `takes_notes` and join this list in roster order.
    let mut taking = Vec::new();
    for spec in wavelyne_dsp::registry::ALL {
        let Some(device) = wavelyne_dsp::registry::build(spec.type_id, RATE, 512) else {
            continue;
        };
        if device.takes_notes() {
            assert_eq!(
                spec.domain,
                Domain::Audio,
                "{} takes notes and is not an audio effect",
                spec.type_id
            );
            taking.push(spec.type_id);
        }
    }
    assert_eq!(taking, ["compressor", "phaser", "filter", "voice_changer"]);
}
