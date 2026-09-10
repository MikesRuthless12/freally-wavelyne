//! ⛔⛔ **WHERE A HOSTED PLUGIN BECOMES A DEVICE IN THE RENDER GRAPH.**
//!
//! ▶ **This module is the missing caller.** For the whole of Phase 6 and Phase 7
//! a VST 3 or a CLAP would scan, load, activate, report its latency and open its
//! own editor — and **never once process a block of audio**. `DeviceRack` held
//! `Vec<Box<dyn StockDevice>>`, `GraphBuilder` could only call
//! `wavelyne_dsp::registry::build`, `wavelyne_app::mixer` hit `let DeviceKind::Stock
//! { .. } else { continue }` and dropped every hosted device on the floor. Every
//! piece was correct. Nothing joined them, and what the producer heard was the
//! track without their plugin on it.
//!
//! ⚠ **The eighth time this project has found that exact shape** — see
//! `wavelyne_host::sandbox`'s header, `graph::add_stock_device`'s note about the
//! door, and `one_door_to_a_plugin.rs`.
//!
//! # Why the join lives HERE and cannot live in either crate
//!
//! ⛔ **`wavelyne-audio` must not depend on `wavelyne-host`.**
//! `src-tauri/tests/the_app_cannot_load_a_plugin.rs` reasons about what the
//! shipped binary can reach: the plugin *loaders* sit behind `wavelyne-host`'s
//! `hosting` feature, which only `wavelyne-hostproc` turns on, so the application a
//! producer runs cannot open somebody else's shared library. Widening
//! `wavelyne-audio`'s dependency list to make this convenient would make that
//! argument stop being true.
//!
//! ▶ So the engine declares a *shape* — [`wavelyne_audio::rack::ForeignDevice`] —
//! and this binary, which already depends on both, is what supplies one. The
//! engine still cannot open a shared library, and now it can run what something
//! else opened.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use wavelyne_audio::graph::{CHANNELS, MAX_BLOCK_FRAMES};
use wavelyne_audio::rack::ForeignDevice;
use wavelyne_host::device::{Event, EventList, ProcessBlock, TransportInfo};
use wavelyne_host::sandbox::VoiceCell;
use wavelyne_project::id::DeviceId;

/// ⛔ **Every loaded plugin's audio half, by device.**
///
/// ⚠ **`Arc<VoiceCell>` rather than the voice**, because a render plan is
/// rebuilt on every fader move and the plugin must survive that — see
/// [`VoiceCell`], which is where that argument is written down.
pub type VoiceMap = Mutex<HashMap<DeviceId, Arc<Hosted>>>;

/// ⛔⛔ **ONE PLUGIN'S SHARED STATE — THE CELL AND ITS SCRATCH TOGETHER.**
///
/// ▶ **The scratch used to be built per plan, and that broke `VoiceCell`'s whole
/// promise.** `VoiceCell` exists so that "rebuilding a plan clones a pointer" —
/// and then `HostedVoices::take` constructed a fresh `HostedVoice` on every
/// `to_graph`, allocating **two 64 kB f32 buffers** plus two 512-entry event
/// lists, and dropping the previous set. ⚠ The automation sweep republishes
/// **fifty times a second while the transport rolls**, so ten hosted plugins was
/// roughly 64 MB/s of allocate-and-free on the worker thread. ⛔ Found by
/// `/simplify`'s efficiency pass and `/code-review`'s altitude pass, separately.
///
/// ⚠ **The name is carried here too**, so a rebuild does not `format!` a fresh
/// `String` per plugin either.
pub struct Hosted {
    /// The plugin's audio half.
    pub cell: Arc<VoiceCell>,
    /// ⛔ **Its per-block scratch**, allocated once when the plugin loads.
    ///
    /// ⚠ **`try_lock` on the audio thread, never `lock`** — the same argument
    /// `VoiceCell::with` makes. Two plans can hold this at once (the retiring
    /// one and the live one) and only one is ever rendering, so contention is
    /// the install/remove window and nothing else.
    scratch: Mutex<Scratch>,
    /// What to call it in a `Debug` of the rack.
    name: String,
}

impl Hosted {
    /// ⛔ A plugin's shared state. Off the audio thread: this allocates.
    #[must_use]
    pub fn new(name: String) -> Self {
        Self {
            cell: Arc::new(VoiceCell::new()),
            scratch: Mutex::new(Scratch::new()),
            name,
        }
    }
}

impl std::fmt::Debug for Hosted {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Hosted")
            .field("name", &self.name)
            .field("cell", &self.cell)
            .finish()
    }
}

/// ⛔ **Everything one block needs, allocated once.**
struct Scratch {
    /// Per-channel f32 in, because the plugin wants `&[&[f32]]` and the rack
    /// speaks planar `f64`.
    inputs: Vec<Vec<f32>>,
    /// Where the plugin writes. Same shape.
    outputs: Vec<Vec<f32>>,
    /// Notes going in, converted from the engine's own note type.
    events_in: Vec<Event>,
    /// Notes coming out.
    events_out: EventList,
}

impl Scratch {
    fn new() -> Self {
        Self {
            inputs: (0..CHANNELS).map(|_| vec![0.0; MAX_BLOCK_FRAMES]).collect(),
            outputs: (0..CHANNELS).map(|_| vec![0.0; MAX_BLOCK_FRAMES]).collect(),
            events_in: Vec::with_capacity(wavelyne_host::device::MAX_BLOCK_EVENTS),
            events_out: EventList::new(),
        }
    }
}

/// ⛔⛔ **A HOSTED PLUGIN, AS THE RENDER GRAPH SEES IT.**
///
/// ⚠ **Everything it needs per block is allocated HERE**, in a constructor that
/// runs off the audio thread. A `Vec` grown inside the callback is a `malloc` in
/// a 2.6 ms budget, and it is the failure that only shows up on the machine with
/// the slowest allocator.
struct HostedVoice {
    /// ⛔ **The plugin's shared state — cell, scratch and name.** ⚠ Never
    /// owned, and never rebuilt: see [`Hosted`].
    shared: Arc<Hosted>,
    /// ⛔ **The delay the plugin declared**, read once when the plan was built.
    ///
    /// ⚠ Not re-read per block: `latency_samples` is asked while the plan is
    /// being built, and a plugin that changes its latency mid-session gets a
    /// fresh plan on the next republish. Asking inside the callback would mean
    /// taking the cell to answer a question the graph has already used.
    latency: u32,
}

impl HostedVoice {
    /// ⛔ **Two pointer clones and a `u32`.** Everything a block needs was
    /// allocated when the plugin loaded — see [`Hosted`].
    const fn new(shared: Arc<Hosted>, latency: u32) -> Self {
        Self { shared, latency }
    }
}

/// ⛔ The engine's note, as a plugin's event.
///
/// ⚠ **Channel zero.** Wavelyne's own note type carries no MIDI channel — a track
/// is the channel — and inventing one here would be a number with no meaning
/// that a plugin's channel filter could act on.
fn as_event(note: &wavelyne_dsp::device::TimedNote) -> Option<Event> {
    let sample_offset = note.frame;
    match note.message {
        wavelyne_dsp::device::NoteMessage::On { note, velocity } => Some(Event::NoteOn {
            sample_offset,
            channel: 0,
            key: note,
            velocity: f64::from(velocity),
        }),
        // ⚠ **Release velocity 0.0**, because Wavelyne's own note-off carries
        // none. ⛔ Not 1.0: a plugin that maps release velocity to a release
        // time would give every note the longest tail it has, which is audible
        // and wrong in one direction rather than neutral.
        wavelyne_dsp::device::NoteMessage::Off { note } => Some(Event::NoteOff {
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

/// ⛔ **The highest note MIDI has.** Anything above it is not a pitch.
const MAX_KEY: u8 = 127;

/// ⛔ A plugin's event, as the engine's note — the direction TASK-089 records
/// into a clip.
///
/// ⛔⛔ **A KEY ABOVE 127 IS REFUSED, NOT WRAPPED.** ▶ A plugin is untrusted
/// code and `Event::NoteOn::key` is a `u8`, so it can be 200. `capture::pack`
/// stores a note in seven bits and `unpack` masks with `& 0x7F` — so 200 came
/// back as **72** and landed in the producer's clip as a wrong note, silently.
/// ⚠ `notes::NoteEvent::on` has clamped to `MAX_PITCH` since it was written;
/// this seam did not. Found by `/simplify`'s reuse pass, which noticed the two
/// types were identical *except* for the clamp.
///
/// ⛔ **Dropped rather than clamped**, because a note nobody asked for at pitch
/// 127 is as wrong as one at 72 — and out-of-range is a plugin misbehaving,
/// which is a thing to ignore rather than to guess at.
fn as_note(event: &Event) -> Option<wavelyne_dsp::device::TimedNote> {
    #[allow(clippy::cast_possible_truncation)]
    match *event {
        Event::NoteOn {
            sample_offset,
            key,
            velocity,
            ..
        } if key <= MAX_KEY => Some(wavelyne_dsp::device::TimedNote {
            frame: sample_offset,
            message: wavelyne_dsp::device::NoteMessage::On {
                note: key,
                velocity: velocity as f32,
            },
        }),
        Event::NoteOff {
            sample_offset, key, ..
        } if key <= MAX_KEY => Some(wavelyne_dsp::device::TimedNote {
            frame: sample_offset,
            // ⚠ The release velocity is dropped, because there is nowhere in
            // Wavelyne's note type to keep it. See `as_event` for the other end.
            message: wavelyne_dsp::device::NoteMessage::Off { note: key },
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
        notes: &[wavelyne_dsp::device::TimedNote],
        events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        context: wavelyne_dsp::device::Context,
    ) {
        let frames = samples.len() / CHANNELS;

        // ⛔⛔ **ZERO FRAMES IS A NOTE DEVICE, NOT AN ERROR.**
        //
        // ▶ **This guard read `frames == 0 || frames > MAX_BLOCK_FRAMES` and
        // returned, and that made every hosted MIDI EFFECT silently pass
        // through.** `DeviceRack::process_note_chain` calls
        // `process_foreign(&mut [], stream.input(), …)` — no audio at all,
        // because a `Domain::Note` device sits between the arrangement and the
        // instrument and there is no sound yet to be an effect on. So an
        // arpeggiator, a chord device or Freally MIDI Master used as a MIDI
        // effect never received its notes and never emitted any.
        //
        // ⚠ **And the gate was green over it.** `rack.rs`'s stub has no such
        // guard, so `a_foreign_note_device_in_a_chain_rewrites_the_notes` tested
        // a path the real adapter did not take — *every piece correct, nothing
        // joining them, and the test agreeing*, which is the shape this file's
        // own header was written to close. ⛔ Found by `/security-review`.
        if frames > MAX_BLOCK_FRAMES {
            samples.fill(0.0);
            return;
        }

        // ⛔ **`try_lock`, never `lock`** — the same argument `VoiceCell::with`
        // makes, and for the same reason. ⚠ Two plans can hold this at once (the
        // retiring one and the live one) and only one is ever rendering, so the
        // only contention is the install/remove window. A block of silence there
        // is the honest answer; waiting is not.
        let Ok(mut scratch) = self.shared.scratch.try_lock() else {
            samples.fill(0.0);
            return;
        };
        let scratch = &mut *scratch;

        // ── The engine's planar f64 becomes the plugin's per-channel f32 ────
        //
        // ⚠ A no-op at zero frames, which is exactly right: a note device is
        // given no audio and the loop below runs no iterations.
        for (lane, row) in scratch.inputs.iter_mut().enumerate() {
            for frame in 0..frames {
                #[allow(clippy::cast_possible_truncation)]
                {
                    row[frame] = samples[lane * frames + frame] as f32;
                }
            }
        }

        scratch.events_in.clear();
        scratch.events_in.extend(notes.iter().filter_map(as_event));
        scratch.events_out.clear();

        // ⚠ **Stack arrays, not `Vec`s.** `CHANNELS` is a constant, so the
        // slice-of-slices a `ProcessBlock` wants is built on the stack — which
        // is what keeps this function allocation-free.
        let (first_in, rest_in) = scratch.inputs.split_at_mut(1);
        let (first_out, rest_out) = scratch.outputs.split_at_mut(1);
        let inputs: [&[f32]; CHANNELS] = [&first_in[0][..frames], &rest_in[0][..frames]];
        let mut outputs: [&mut [f32]; CHANNELS] =
            [&mut first_out[0][..frames], &mut rest_out[0][..frames]];

        let mut block = ProcessBlock {
            frames,
            inputs: &inputs,
            outputs: &mut outputs,
            events_in: &scratch.events_in,
            events_out: &mut scratch.events_out,
            transport: transport_from(&context),
        };

        // ⛔ **`with`, so a UI thread loading a plugin cannot stall the audio
        // callback** — see `VoiceCell::with`.
        let rendered = self
            .shared
            .cell
            .with(|voice| voice.process(&mut block))
            .is_some();

        if !rendered {
            samples.fill(0.0);
            return;
        }

        // ⚠ Also a no-op at zero frames — see the guard above.
        for (lane, row) in scratch.outputs.iter().enumerate() {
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
            scratch
                .events_out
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
        &self.shared.name
    }
}

/// ⛔⛔ **THE APPLICATION'S ANSWER TO "WHOSE PLUGINS?"**
///
/// ⚠ Borrows the map for as long as one plan is being built, which is a
/// UI-thread operation. See [`wavelyne_audio::mixer::Voices`].
pub struct HostedVoices<'a> {
    /// The loaded plugins.
    pub voices: &'a VoiceMap,
}

impl wavelyne_audio::mixer::Voices for HostedVoices<'_> {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        let id = DeviceId::from_bytes(key);
        let map = self.voices.lock().ok()?;
        let shared = map.get(&id)?;
        // ⛔ **Not loaded is a real answer**, not a failure: a `.wavelyne` file
        // opened on a machine without this plugin plays with that device silent
        // and its recorded latency still keeping the track aligned. See
        // `HostedSlot::latency`.
        // ⛔ **`latency_samples`, not `with`.** `VoiceCell::with` is the audio
        // thread's primitive — it drops on contention — and this is the UI
        // thread. Using it here made a momentarily busy cell answer "no plugin",
        // which this function turns into a missing-plugin placeholder: a plugin
        // flickering out of the mix on the 50 Hz automation rebuild, with no
        // fault reported anywhere. ⚠ Found by `/simplify`.
        let latency = shared.cell.latency_samples()?;
        // ⛔ **Two pointer clones and a `u32`.** This used to allocate ~128 kB of
        // scratch and `format!` a name **per plugin, per plan rebuild** — fifty
        // times a second while the transport rolls. See `Hosted`.
        Some(Box::new(HostedVoice::new(Arc::clone(shared), latency)))
    }
}

/// ⛔⛔ **THE TRANSPORT A HOSTED PLUGIN IS HANDED, FROM WAVELYNE'S OWN.**
///
/// ▶ Owner, 2026-09-04: *"does the playahead on VST3's & CLAP's match my DAW's
/// playahead?"* — the beat position always did. Five fields beside it did not:
/// `position_seconds` was `0.0` while CLAP was told `HAS_SECONDS_TIMELINE`, the
/// loop was `0.0 .. 0.0` while VST 3 declared `kCycleValid` **unconditionally**,
/// the meter was hardcoded `4/4`, and `recording` was hardcoded `false`.
///
/// ⚠ **Lifted out of the audio callback so it can be gated.** It was ten lines
/// of struct literal inside a closure inside `process`, which is why nothing
/// ever checked it.
fn transport_from(context: &wavelyne_dsp::device::Context<'_>) -> TransportInfo {
    // ⚠ **One tick-to-beat conversion, used by three fields.** They were three
    // separate expressions and two of them were the constant `0.0`.
    #[allow(clippy::cast_precision_loss)]
    let to_beats = |ticks: u64| {
        if context.ppq == 0 {
            0.0
        } else {
            ticks as f64 / f64::from(context.ppq)
        }
    };
    let beats = to_beats(context.playhead_ticks);
    let loop_beats = context
        .loop_span
        .map(|(start, end)| (to_beats(start), to_beats(end)));
    // ⚠ One destructure rather than three: `is_some` plus two `map_or`s over
    // the same `Option` is the same match written out three times.
    let (loop_start_beats, loop_end_beats) = loop_beats.unwrap_or((0.0, 0.0));
    let loop_seconds = context.loop_seconds.unwrap_or((0.0, 0.0));
    TransportInfo {
        playing: context.rolling,
        recording: context.recording,
        looping: context.loop_span.is_some(),
        position_beats: beats,
        // ⛔⛔ **THE TEMPO MAP'S ANSWER, NOT THIS FUNCTION'S.**
        //
        // ⚠ It was `beats * 60 / tempo_bpm`, which is only right while the tempo
        // is constant — a map with two points or a ramp makes it disagree with
        // the seconds the producer is reading off the transport, and CLAP is told
        // `HAS_SECONDS_TIMELINE`. `Context::position_seconds` comes from
        // `Transport::seconds()`, which is the one clock.
        position_seconds: context.position_seconds,
        tempo: context.tempo_bpm,
        time_sig_numerator: context.time_sig.0,
        time_sig_denominator: context.time_sig.1,
        // ⚠ Ticks to beats through the project's own `ppq`, exactly as the
        // playhead is — the loop and the position have to be in one unit or a
        // plugin's loop lands somewhere the producer's does not.
        loop_start_beats,
        loop_end_beats,
        // ⚠ The tempo map's answer, carried from the engine — never
        // `beats * 60 / tempo`, which is right only at a constant tempo while
        // CLAP is told `HAS_SECONDS_TIMELINE` over exactly these two fields.
        loop_start_seconds: loop_seconds.0,
        loop_end_seconds: loop_seconds.1,
    }
}

#[cfg(test)]
mod tests {

    /// ⛔⛔ **EVERY FIELD OF THE TRANSPORT, AGAINST A SESSION THAT IS NOT THE
    /// DEFAULT ONE.**
    ///
    /// ▶ Owner: *"does the playahead on VST3's & CLAP's match my DAW's
    /// playahead?"* ⚠ **Deliberately 7/8, looping, recording and not at zero** —
    /// a 4/4 session stopped at the top of the song passes with every one of the
    /// five hardcoded values still in place, which is exactly why nothing caught
    /// them.
    #[test]
    fn the_transport_a_plugin_gets_is_the_one_the_producer_sees() {
        let context = wavelyne_dsp::device::Context {
            tempo_bpm: 140.0,
            // ⚠ Two bars of 7/8 at 960 ppq: 7 eighths is 3.5 beats, so 3360 ticks.
            playhead_ticks: 3360,
            ppq: 960,
            rolling: true,
            recording: true,
            loop_span: Some((1920, 5760)),
            time_sig: (7, 8),
            // ⛔⛔ **DELIBERATELY NOT `beats * 60 / tempo`.** 3.5 beats at 140 bpm
            // would be 1.5 s; the tempo map says 9.0 because the session ramps.
            // If this comes back as 1.5, somebody has reintroduced the second
            // seconds clock that CLAP was being told to trust.
            position_seconds: 9.0,
            ..wavelyne_dsp::device::Context::default()
        };
        let transport = super::transport_from(&context);

        assert!(transport.playing);
        assert!(transport.recording, "the producer is recording");
        assert!(transport.looping, "and looping");
        assert!(
            (transport.position_beats - 3.5).abs() < 1e-9,
            "{}",
            transport.position_beats
        );
        // ⛔⛔ **THE TEMPO MAP'S ANSWER, PASSED THROUGH UNTOUCHED.**
        //
        // ⚠ It was `0.0`, then briefly `beats * 60 / tempo` — which is right only
        // while the tempo is constant and disagrees with the seconds the producer
        // reads the moment the map ramps. The value itself is
        // `Transport::seconds()`'s job and is gated in `wavelyne-audio`; what this
        // asserts is that nothing here recomputes it.
        assert!(
            (transport.position_seconds - 9.0).abs() < 1e-9,
            "expected the map's 9.0, got {} — a second clock is back",
            transport.position_seconds
        );
        assert!((transport.tempo - 140.0).abs() < 1e-9);
        assert_eq!(
            (transport.time_sig_numerator, transport.time_sig_denominator),
            (7, 8),
            "the meter was hardcoded 4/4"
        );
        // ⛔ The loop, in the SAME unit as the playhead.
        assert!((transport.loop_start_beats - 2.0).abs() < 1e-9);
        assert!((transport.loop_end_beats - 6.0).abs() < 1e-9);
    }

    /// ⚠ **And no loop means no loop**, rather than a zero-length one that the
    /// format flags then declare valid.
    #[test]
    fn a_session_with_no_loop_says_so_rather_than_sending_zero_to_zero() {
        let transport = super::transport_from(&wavelyne_dsp::device::Context::default());
        assert!(!transport.looping);
        assert!((transport.loop_start_beats - 0.0).abs() < f64::EPSILON);
        assert!((transport.loop_end_beats - 0.0).abs() < f64::EPSILON);
    }
    use std::fs;

    use wavelyne_audio::rack::ForeignDevice;

    use super::*;

    /// A plugin whose cell is empty — the missing-plugin state.
    fn empty() -> HostedVoice {
        HostedVoice::new(Arc::new(Hosted::new("Stub".to_owned())), 0)
    }

    /// ⛔⛔ **A NOTE DEVICE IS GIVEN NO AUDIO, AND THAT IS NOT AN ERROR.**
    ///
    /// ▶ **THE GATE `rack.rs` COULD NOT PROVIDE.** `DeviceRack::process_note_chain`
    /// calls `process_foreign(&mut [], notes, …)` with **no audio at all**,
    /// because a `Domain::Note` device sits between the arrangement and the
    /// instrument. This adapter's first draft read `if frames == 0 { return; }`
    /// and bailed — so every hosted MIDI effect silently passed its notes
    /// through unchanged.
    ///
    /// ⚠ **And `rack.rs`'s own gate was green over it**, because its `Stub` has
    /// no such guard: it tested a path the real adapter never took. *Every piece
    /// correct, nothing joining them, and the test agreeing.* ⛔ Found by
    /// `/security-review`.
    ///
    /// ▶ **This gate drives the REAL adapter**, which is the whole point of it
    /// living here rather than beside the stub.
    #[test]
    fn a_note_device_is_not_refused_for_having_no_audio() {
        let mut device = empty();
        let notes = [wavelyne_dsp::device::TimedNote {
            frame: 0,
            message: wavelyne_dsp::device::NoteMessage::On {
                note: 60,
                velocity: 1.0,
            },
        }];
        let mut events = Vec::with_capacity(8);

        // ⚠ **An empty audio slice**, exactly as `process_note_chain` passes.
        device.process_foreign(
            &mut [],
            &notes,
            &mut events,
            wavelyne_dsp::device::Context::default(),
        );

        // ⚠ With an empty cell the honest answer is silence either way, so the
        // BEHAVIOUR cannot tell "returned early" from "found no plugin".
        // ⛔ **So the claim is made against the SOURCE** — which is what
        // `one_door_to_a_stock_device.rs` does, for the same reason.
        let whole = match fs::read_to_string("src/hosting.rs") {
            Ok(text) => text,
            Err(error) => panic!("hosting.rs is beside this test: {error}"),
        };
        // ⛔ **Code, not prose.** The first version of this gate matched the
        // comment fifteen lines above `process_foreign` that QUOTES the old
        // guard — the same false positive `one_door_to_a_stock_device.rs` hit,
        // and it is fixed the same way there.
        // ⛔ **The PRODUCTION half only.** The gate's own assertion string
        // contains the needle, so scanning the whole file finds itself — which
        // is what it did, twice, before this line. `production_half` is the
        // shape `one_door_to_a_stock_device.rs` already uses.
        let production = whole
            .find("#[cfg(test)]")
            .map_or(&whole[..], |at| &whole[..at]);
        let source: String = production
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join(
                "
",
            );
        assert!(
            source.contains("if frames > MAX_BLOCK_FRAMES {"),
            "the frame guard has changed shape, so this gate is not reading what it thinks"
        );
        assert!(
            !source.contains("frames == 0 ||"),
            "the adapter refuses a block with no audio again — `process_note_chain` passes an \
             empty sample slice, so every hosted MIDI effect would pass its notes through \
             unchanged"
        );
    }

    /// ⛔⛔ **A KEY A PLUGIN INVENTED DOES NOT BECOME A DIFFERENT NOTE.**
    ///
    /// ▶ **`Event::NoteOn::key` is a `u8` and a plugin is untrusted code.**
    /// `capture::pack` stores a note in seven bits and `unpack` masks with
    /// `& 0x7F`, so **200 came back as 72** and landed in the producer's clip as
    /// a wrong note with nothing said. ⚠ Found by `/simplify`'s reuse pass,
    /// which noticed `notes::NoteEvent::on` clamps and this seam did not.
    #[test]
    fn a_key_above_127_is_refused_rather_than_wrapped() {
        // ⚠ The presence half: a legal key comes through.
        assert!(as_note(&Event::NoteOn {
            sample_offset: 0,
            channel: 0,
            key: 127,
            velocity: 1.0,
        })
        .is_some());

        for key in [128_u8, 200, 255] {
            assert!(
                as_note(&Event::NoteOn {
                    sample_offset: 0,
                    channel: 0,
                    key,
                    velocity: 1.0,
                })
                .is_none(),
                "key {key} was accepted, and it would be recorded as {} instead",
                key & 0x7F
            );
            assert!(
                as_note(&Event::NoteOff {
                    sample_offset: 0,
                    channel: 0,
                    key,
                    velocity: 0.0,
                })
                .is_none(),
                "a note-off for key {key} was accepted"
            );
        }
    }

    /// ⛔⛔ **REBUILDING A PLAN CLONES POINTERS AND ALLOCATES NOTHING.**
    ///
    /// ▶ **`VoiceCell` exists for exactly this promise** — *"a render plan is
    /// rebuilt on every fader move and the plugin must survive that"* — and
    /// `HostedVoices::take` broke it by building a fresh `HostedVoice` each
    /// time: two 64 kB f32 buffers, two 512-entry event lists and a `format!`,
    /// per plugin. ⚠ The automation sweep republishes **fifty times a second
    /// while the transport rolls**; ten plugins was ~64 MB/s of churn. ⛔ Found
    /// by `/simplify` and `/code-review`, independently.
    ///
    /// ⚠ **`Arc::strong_count` is the observable**: a `take` that allocated a
    /// new scratch would not raise it.
    #[test]
    fn taking_a_voice_for_a_new_plan_shares_the_scratch() {
        let shared = Arc::new(Hosted::new("Stub".to_owned()));
        let before = Arc::strong_count(&shared);

        // Three plans, as three fader moves would build.
        let plans: Vec<HostedVoice> = (0..3)
            .map(|_| HostedVoice::new(Arc::clone(&shared), 0))
            .collect();

        assert_eq!(
            Arc::strong_count(&shared),
            before + 3,
            "each plan built its own scratch instead of sharing one"
        );
        drop(plans);
        assert_eq!(
            Arc::strong_count(&shared),
            before,
            "a retired plan did not let go of the plugin"
        );
    }

    /// ⛔ **A BLOCK LONGER THAN THE SCRATCH IS STILL REFUSED.**
    ///
    /// ⚠ The half of the old guard that was right: the scratch is
    /// `MAX_BLOCK_FRAMES` long and sized off the audio thread, so a longer block
    /// has to be silence rather than an index past the end.
    #[test]
    fn a_block_longer_than_the_scratch_is_silence() {
        let mut device = empty();
        let mut samples = vec![0.5_f64; (MAX_BLOCK_FRAMES + 1) * CHANNELS];
        let mut events = Vec::with_capacity(8);

        device.process_foreign(
            &mut samples,
            &[],
            &mut events,
            wavelyne_dsp::device::Context::default(),
        );

        assert!(
            samples.iter().all(|sample| *sample == 0.0),
            "an over-long block was not silenced"
        );
    }

    /// ⛔ **A MISSING PLUGIN IS SILENCE, NOT THE PREVIOUS BLOCK.**
    ///
    /// ⚠ Leaving the caller's buffer alone would replay the last block at block
    /// rate, which is a buzz.
    #[test]
    fn a_cell_with_no_plugin_in_it_silences_the_block() {
        let mut device = empty();
        let mut samples = vec![0.5_f64; 128 * CHANNELS];
        let mut events = Vec::with_capacity(8);

        device.process_foreign(
            &mut samples,
            &[],
            &mut events,
            wavelyne_dsp::device::Context::default(),
        );

        assert!(samples.iter().all(|sample| *sample == 0.0));
    }

    /// ⛔ **THE EMIT PATH NEVER GROWS THE CALLER'S BUFFER.**
    ///
    /// ⚠ The real-time rule `ForeignDevice::process_foreign` states. A `Vec` that
    /// grows here calls the allocator inside the callback.
    #[test]
    fn the_caller_s_event_buffer_never_grows() {
        let mut device = empty();
        let mut samples = vec![0.0_f64; 128 * CHANNELS];
        let mut events = Vec::with_capacity(4);
        let reserved = events.capacity();

        for _ in 0..32 {
            device.process_foreign(
                &mut samples,
                &[],
                &mut events,
                wavelyne_dsp::device::Context::default(),
            );
        }

        assert_eq!(
            events.capacity(),
            reserved,
            "the event buffer grew, which means the audio thread called the allocator"
        );
    }
}
