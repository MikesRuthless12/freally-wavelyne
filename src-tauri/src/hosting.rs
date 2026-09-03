//! ⛔⛔ **WHERE A HOSTED PLUGIN BECOMES A DEVICE IN THE RENDER GRAPH.**
//!
//! ▶ **This module is the missing caller.** For the whole of Phase 6 and Phase 7
//! a VST 3 or a CLAP would scan, load, activate, report its latency and open its
//! own editor — and **never once process a block of audio**. `DeviceRack` held
//! `Vec<Box<dyn StockDevice>>`, `GraphBuilder` could only call
//! `ronin_dsp::registry::build`, `ronin_app::mixer` hit `let DeviceKind::Stock
//! { .. } else { continue }` and dropped every hosted device on the floor. Every
//! piece was correct. Nothing joined them, and what the producer heard was the
//! track without their plugin on it.
//!
//! ⚠ **The eighth time this project has found that exact shape** — see
//! `ronin_host::sandbox`'s header, `graph::add_stock_device`'s note about the
//! door, and `one_door_to_a_plugin.rs`.
//!
//! # Why the join lives HERE and cannot live in either crate
//!
//! ⛔ **`ronin-audio` must not depend on `ronin-host`.**
//! `src-tauri/tests/the_app_cannot_load_a_plugin.rs` reasons about what the
//! shipped binary can reach: the plugin *loaders* sit behind `ronin-host`'s
//! `hosting` feature, which only `ronin-hostproc` turns on, so the application a
//! producer runs cannot open somebody else's shared library. Widening
//! `ronin-audio`'s dependency list to make this convenient would make that
//! argument stop being true.
//!
//! ▶ So the engine declares a *shape* — [`ronin_audio::rack::ForeignDevice`] —
//! and this binary, which already depends on both, is what supplies one. The
//! engine still cannot open a shared library, and now it can run what something
//! else opened.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ronin_audio::graph::{CHANNELS, MAX_BLOCK_FRAMES};
use ronin_audio::rack::ForeignDevice;
use ronin_host::device::{Event, EventList, ProcessBlock, TransportInfo};
use ronin_host::sandbox::VoiceCell;
use ronin_project::id::DeviceId;

/// ⛔ **Every loaded plugin's audio half, by device.**
///
/// ⚠ **`Arc<VoiceCell>` rather than the voice**, because a render plan is
/// rebuilt on every fader move and the plugin must survive that — see
/// [`VoiceCell`], which is where that argument is written down.
pub type VoiceMap = Mutex<HashMap<DeviceId, Arc<VoiceCell>>>;

/// ⛔⛔ **A HOSTED PLUGIN, AS THE RENDER GRAPH SEES IT.**
///
/// ⚠ **Everything it needs per block is allocated HERE**, in a constructor that
/// runs off the audio thread. A `Vec` grown inside the callback is a `malloc` in
/// a 2.6 ms budget, and it is the failure that only shows up on the machine with
/// the slowest allocator.
struct HostedVoice {
    /// The shared cell. ⚠ Never owned — see [`VoiceCell`].
    cell: Arc<VoiceCell>,
    /// What to call it in a `Debug` of the rack.
    name: String,
    /// ⛔ **The delay the plugin declared**, read once when the plan was built.
    ///
    /// ⚠ Not re-read per block: `latency_samples` is asked while the plan is
    /// being built, and a plugin that changes its latency mid-session gets a
    /// fresh plan on the next republish. Asking inside the callback would mean
    /// taking the cell to answer a question the graph has already used.
    latency: u32,
    /// ⛔ **Per-channel f32 scratch**, because the plugin wants `&[&[f32]]` and
    /// the rack speaks planar `f64`.
    ///
    /// ⚠ `CHANNELS` rows, each `MAX_BLOCK_FRAMES` long. Allocated once and
    /// never grown.
    inputs: Vec<Vec<f32>>,
    /// Where the plugin writes. Same shape.
    outputs: Vec<Vec<f32>>,
    /// ⛔ Notes going in, converted from the engine's own note type.
    events_in: Vec<Event>,
    /// ⛔ Notes coming out — an arpeggiator, a chord device, Freally MIDI
    /// Master. `EventList::new` allocates its whole capacity up front.
    events_out: EventList,
}

impl HostedVoice {
    /// ⛔ Off the audio thread: this allocates everything the callback needs.
    fn new(cell: Arc<VoiceCell>, name: String, latency: u32) -> Self {
        Self {
            cell,
            name,
            latency,
            inputs: (0..CHANNELS).map(|_| vec![0.0; MAX_BLOCK_FRAMES]).collect(),
            outputs: (0..CHANNELS).map(|_| vec![0.0; MAX_BLOCK_FRAMES]).collect(),
            events_in: Vec::with_capacity(ronin_host::device::MAX_BLOCK_EVENTS),
            events_out: EventList::new(),
        }
    }
}

/// ⛔ The engine's note, as a plugin's event.
///
/// ⚠ **Channel zero.** Ronin's own note type carries no MIDI channel — a track
/// is the channel — and inventing one here would be a number with no meaning
/// that a plugin's channel filter could act on.
fn as_event(note: &ronin_dsp::device::TimedNote) -> Option<Event> {
    let sample_offset = note.frame;
    match note.message {
        ronin_dsp::device::NoteMessage::On { note, velocity } => Some(Event::NoteOn {
            sample_offset,
            channel: 0,
            key: note,
            velocity: f64::from(velocity),
        }),
        // ⚠ **Release velocity 0.0**, because Ronin's own note-off carries
        // none. ⛔ Not 1.0: a plugin that maps release velocity to a release
        // time would give every note the longest tail it has, which is audible
        // and wrong in one direction rather than neutral.
        ronin_dsp::device::NoteMessage::Off { note } => Some(Event::NoteOff {
            sample_offset,
            channel: 0,
            key: note,
            velocity: 0.0,
        }),
        // ⚠ Everything else — pressure, timbre, all-off — has no lossless event
        // yet. ⛔ Dropped rather than approximated: a channel-pressure message
        // turned into a note-on is a wrong note, which is worse than a missing
        // expression.
        _ => None,
    }
}

/// ⛔ A plugin's event, as the engine's note — the direction TASK-089 records
/// into a clip.
fn as_note(event: &Event) -> Option<ronin_dsp::device::TimedNote> {
    #[allow(clippy::cast_possible_truncation)]
    match *event {
        Event::NoteOn {
            sample_offset,
            key,
            velocity,
            ..
        } => Some(ronin_dsp::device::TimedNote {
            frame: sample_offset,
            message: ronin_dsp::device::NoteMessage::On {
                note: key,
                velocity: velocity as f32,
            },
        }),
        Event::NoteOff {
            sample_offset, key, ..
        } => Some(ronin_dsp::device::TimedNote {
            frame: sample_offset,
            // ⚠ The release velocity is dropped, because there is nowhere in
            // Ronin's note type to keep it. See `as_event` for the other end.
            message: ronin_dsp::device::NoteMessage::Off { note: key },
        }),
        _ => None,
    }
}

impl ForeignDevice for HostedVoice {
    /// ⛔⛔ **ONE BLOCK, THROUGH A PLUGIN IN ANOTHER PROCESS.**
    ///
    /// ⚠ **Silence rather than the previous block** on every path that cannot
    /// render: no plugin in the cell, the cell contended, a frame count past the
    /// scratch. ⛔ Leaving the caller's buffer alone would replay the last block
    /// at block rate, which is a buzz — `ProcessBlock::silence_outputs` says the
    /// same thing from the other side.
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        notes: &[ronin_dsp::device::TimedNote],
        events_out: &mut Vec<ronin_dsp::device::TimedNote>,
        context: ronin_dsp::device::Context,
    ) {
        let frames = samples.len() / CHANNELS;
        if frames == 0 || frames > MAX_BLOCK_FRAMES {
            samples.fill(0.0);
            return;
        }

        // ── The engine's planar f64 becomes the plugin's per-channel f32 ────
        for (lane, row) in self.inputs.iter_mut().enumerate() {
            for frame in 0..frames {
                #[allow(clippy::cast_possible_truncation)]
                {
                    row[frame] = samples[lane * frames + frame] as f32;
                }
            }
        }

        self.events_in.clear();
        self.events_in.extend(notes.iter().filter_map(as_event));
        self.events_out.clear();

        // ⚠ **Stack arrays, not `Vec`s.** `CHANNELS` is a constant, so the
        // slice-of-slices a `ProcessBlock` wants is built on the stack — which
        // is what keeps this function allocation-free.
        let (first_in, rest_in) = self.inputs.split_at_mut(1);
        let (first_out, rest_out) = self.outputs.split_at_mut(1);
        let inputs: [&[f32]; CHANNELS] = [&first_in[0][..frames], &rest_in[0][..frames]];
        let mut outputs: [&mut [f32]; CHANNELS] =
            [&mut first_out[0][..frames], &mut rest_out[0][..frames]];

        let mut block = ProcessBlock {
            frames,
            inputs: &inputs,
            outputs: &mut outputs,
            events_in: &self.events_in,
            events_out: &mut self.events_out,
            transport: TransportInfo {
                playing: context.rolling,
                recording: false,
                looping: false,
                // ⚠ Ticks to beats through the project's own `ppq`, never a
                // constant: a session at 960 ppq and one at 480 must put a
                // tempo-synced delay in the same place.
                position_beats: if context.ppq == 0 {
                    0.0
                } else {
                    #[allow(clippy::cast_precision_loss)]
                    {
                        context.playhead_ticks as f64 / f64::from(context.ppq)
                    }
                },
                position_seconds: 0.0,
                tempo: context.tempo_bpm,
                time_sig_numerator: 4,
                time_sig_denominator: 4,
                loop_start_beats: 0.0,
                loop_end_beats: 0.0,
            },
        };

        // ⛔ **`with`, so a UI thread loading a plugin cannot stall the audio
        // callback** — see `VoiceCell::with`.
        let rendered = self.cell.with(|voice| voice.process(&mut block)).is_some();

        if !rendered {
            samples.fill(0.0);
            return;
        }

        for (lane, row) in self.outputs.iter().enumerate() {
            for frame in 0..frames {
                samples[lane * frames + frame] = f64::from(row[frame]);
            }
        }

        // ⛔ **And what the plugin EMITTED.** This is the four-stage pipeline's
        // missing consumer: `events_out` was drained from the plugin, carried
        // across the pipe, and dropped because nothing in the engine had
        // anywhere to put it.
        //
        // ⛔⛔ **BOUNDED BY THE CALLER'S CAPACITY, AND THAT IS A REAL-TIME
        // RULE.** ▶ This line was an unbounded `extend`, and the two buffers it
        // writes into are reserved to 64 (`graph.rs`) and 256 (`rack.rs`) while
        // `EventList` is bounded at **512** — so a hosted arpeggiator emitting a
        // dense bar reallocated a `Vec` inside the audio callback. ⚠ Found by
        // `/simplify`; see `ForeignDevice::process_foreign`, which now says so.
        //
        // ⚠ **The remainder is DROPPED, not grown into.** A dropped note is a
        // thing a producer can be told about; a `malloc` at 2.6 ms is a click
        // nobody can explain.
        let room = events_out.capacity().saturating_sub(events_out.len());
        events_out.extend(
            self.events_out
                .as_slice()
                .iter()
                .filter_map(as_note)
                .take(room),
        );
    }

    fn latency_samples(&self) -> u32 {
        self.latency
    }

    fn name(&self) -> &str {
        &self.name
    }
}

/// ⛔⛔ **THE APPLICATION'S ANSWER TO "WHOSE PLUGINS?"**
///
/// ⚠ Borrows the map for as long as one plan is being built, which is a
/// UI-thread operation. See [`ronin_audio::mixer::Voices`].
pub struct HostedVoices<'a> {
    /// The loaded plugins.
    pub voices: &'a VoiceMap,
}

impl ronin_audio::mixer::Voices for HostedVoices<'_> {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        let id = DeviceId::from_bytes(key);
        let map = self.voices.lock().ok()?;
        let cell = map.get(&id)?;
        // ⛔ **Not loaded is a real answer**, not a failure: a `.ronin` file
        // opened on a machine without this plugin plays with that device silent
        // and its recorded latency still keeping the track aligned. See
        // `HostedSlot::latency`.
        // ⛔ **`latency_samples`, not `with`.** `VoiceCell::with` is the audio
        // thread's primitive — it drops on contention — and this is the UI
        // thread. Using it here made a momentarily busy cell answer "no plugin",
        // which this function turns into a missing-plugin placeholder: a plugin
        // flickering out of the mix on the 50 Hz automation rebuild, with no
        // fault reported anywhere. ⚠ Found by `/simplify`.
        let latency = cell.latency_samples()?;
        Some(Box::new(HostedVoice::new(
            Arc::clone(cell),
            // ⚠ The plan does not carry the plugin's name, and asking the
            // project for it here would mean holding two locks at once. The
            // device id is enough to find it in a crash report.
            format!("hosted {id}"),
            latency,
        )))
    }
}
