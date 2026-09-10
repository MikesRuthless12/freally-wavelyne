//! The engine: the real stream, and the callback that is the audio thread.
//!
//! ⛔ **Everything below `process` in this file runs on somebody else's thread,
//! at a deadline, with no allocator.** `crates/wavelyne-audio/tests/audio_thread.rs`
//! is what proves it, and the shape here is arranged so that it can: the
//! callback owns a [`crate::schedule::AudioSide`], a [`Transport`] and an
//! `Arc<Meters>`, and it never reaches for anything else.
//!
//! ## How the two sides talk
//!
//! ⛔ **No mutex, in either direction.** A `Mutex<Transport>` is the obvious
//! design and it is the one that produces a dropout the first time the UI thread
//! holds the lock while the callback wants it — a priority inversion that
//! presents as a click nobody can reproduce.
//!
//! Instead:
//! - **UI → audio**: [`Controls`], a handful of atomics. A request is *posted*
//!   and the callback picks it up at the top of the next block.
//! - **audio → UI**: the same atomics, written by the callback. The playhead,
//!   the state and the xrun count are all published rather than asked for.
//! - **The graph** crosses by [`crate::schedule`], which hands ownership over so
//!   the callback never frees.
//! - **The meters** cross by [`Meters`], which the callback writes and the UI
//!   drains.
//!
//! ⚠ **A posted request is not an applied one.** `Controls::position` is what
//! actually happened; a UI that drew the position it asked for rather than the
//! one it got back would be a playhead that predicts, which is § 5's *"never
//! interpolate a playhead ahead of the audio"*.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::device::OpenError;
use crate::graph::RenderPlan;
use crate::graph::MAX_BLOCK_FRAMES;
use crate::meter::Meters;
use crate::record::{should_write, Arm, SampleRing};
use crate::schedule::AudioSide;
use crate::transport::{CountIn, State, Timing, Transport};

/// Nothing has been asked for.
const REQUEST_NONE: u8 = 0;
/// Start playing.
const REQUEST_PLAY: u8 = 1;
/// Stop.
const REQUEST_STOP: u8 = 2;
/// Start recording, through any count-in.
const REQUEST_RECORD: u8 = 3;

/// `u64::MAX` means "no locate has been asked for".
const NO_LOCATE: u64 = u64::MAX;

/// The atomics the two threads talk through.
///
/// ⛔ Every field is a single machine word, so every read and write is one
/// instruction and none of them can tear. That is the whole reason this is a
/// pile of atomics rather than a struct behind a lock.
#[derive(Debug, Default)]
pub struct Controls {
    /// ⛔ **The browser's preview voice**, mixed after the graph.
    ///
    /// ▶ It lives here because this is the one thing both threads already
    /// hold: the app thread reaches it through [`Engine::controls`] to load a
    /// buffer and press play, and the callback reaches it to mix. ⚠ Public
    /// because it is its own little API — see [`crate::preview::Preview`].
    pub preview: crate::preview::Preview,
    /// What the UI has asked for. Cleared by the callback when it takes it.
    request: AtomicU8,
    /// Where the UI has asked to go, in subticks. [`NO_LOCATE`] for nothing.
    locate: AtomicU64,
    /// ⛔ Where the playhead **actually is**, published by the callback.
    position: AtomicU64,
    /// What the transport is actually doing, as a [`State`] discriminant.
    state: AtomicU8,
    /// ⛔ **Where the take being written began**, in subticks, published by
    /// the callback.
    ///
    /// ⚠ The seam needs it *after* the transport has stopped: a take is closed
    /// on a worker thread, and the clip it becomes starts where Record was
    /// pressed rather than where the playhead ended up. See
    /// [`Transport::record_from`].
    record_from: AtomicU64,
    /// ⛔ How many times the device reported a gap. Never smoothed, never reset
    /// by anything but the user (Build Philosophy §5).
    xruns: AtomicU32,
    /// Has the stream stopped on its own? ⚠ A device unplugged mid-session.
    stopped: AtomicBool,
    /// ⛔ **The device asking the transport to stop — its OWN word, not the
    /// request slot.**
    ///
    /// Found at Phase Gate 2. cpal's error callback runs on a **different
    /// thread** from the one the UI posts play/record on, and it used to
    /// `store` `REQUEST_STOP` into the same `request` slot. A device failure
    /// racing a user's play silently discarded one of the two, with no counter
    /// and no way to tell which had won.
    ///
    /// ⚠ Separate words means the two producers cannot clobber each other at
    /// all — no queue, no sequence number, no ordering puzzle. And the
    /// precedence is decided rather than raced: **a device stop always wins**,
    /// because if the hardware has gone, stopping is right whatever was asked
    /// for.
    device_stop: AtomicBool,
    /// ⛔ **What count-in the producer chose**, as [`CountIn::to_bits`].
    ///
    /// ⚠ Read by the callback at the moment a record request is taken, rather
    /// than being pushed into the transport from the UI thread — the transport
    /// belongs to the audio thread and nothing else may write to it.
    ///
    /// ⛔ **The choice, not a distance.** A resolved distance had to be
    /// computed somewhere that knew the tempo, and the only place that did was
    /// the Settings panel's own command — which ran against whatever project was
    /// open at the time and wherever the playhead happened to be. One word so
    /// the mode and the amount cannot tear apart; see [`CountIn`].
    count_in: AtomicU64,
    /// ⛔ **Whether the metronome clicks**, written by the UI thread.
    ///
    /// ⛔ **`Transport::set_metronome` had no callers anywhere.** The
    /// transport has collected sample-accurate clicks since Phase 2 and nothing
    /// ever asked for them, so the project's `settings.metronome` reached the
    /// engine through no path at all. ⚠ Read by the callback each block and
    /// pushed into the transport there, because the transport belongs to the
    /// audio thread and nothing else may write to it.
    metronome: AtomicBool,
    /// ⛔ **Seconds left of the count-in**, as `f64` bits, published by the
    /// callback.
    ///
    /// ⚠ An `f64` in an `AtomicU64` rather than a float atomic, which Rust
    /// does not have. The alternative is a lock on the audio thread.
    count_in_left: AtomicU64,
    /// ⛔ **Where the playhead is in SECONDS**, as `f64` bits, published by the
    /// callback.
    ///
    /// ⛔ **Computed HERE, over the transport's own tempo map.** It was worked
    /// out on the protocol thread from `Audio::last_timing` — a second copy of
    /// the same map behind a `Mutex` — which is the *"a second copy is a second
    /// answer that can disagree"* this whole struct's note argues against. And
    /// it answered **0.0** whenever the `try_lock` lost, so the readout snapped
    /// to the start of the session for a frame: a readout that lies, which is
    /// the one thing this path exists to prevent.
    seconds: AtomicU64,
}

impl Controls {
    /// Asks the transport to play.
    pub fn play(&self) {
        self.request.store(REQUEST_PLAY, Ordering::Release);
    }

    /// Asks the transport to stop.
    pub fn stop(&self) {
        self.request.store(REQUEST_STOP, Ordering::Release);
    }

    /// Asks the transport to record.
    pub fn record(&self) {
        self.request.store(REQUEST_RECORD, Ordering::Release);
    }

    /// ⛔ **Sets the count-in.** [`CountIn::Off`] — the default — is none.
    ///
    /// ⚠ Written by the UI thread and read by the callback when it takes a
    /// record request, so a producer who changes the setting mid-session gets
    /// the new value on their next take rather than on their next launch.
    pub fn set_count_in(&self, count_in: CountIn) {
        self.count_in.store(count_in.to_bits(), Ordering::Release);
    }

    /// ⛔ **Turns the metronome on or off**, for the next block.
    pub fn set_metronome(&self, on: bool) {
        self.metronome.store(on, Ordering::Release);
    }

    /// Whether the metronome is on.
    #[must_use]
    pub fn metronome(&self) -> bool {
        self.metronome.load(Ordering::Acquire)
    }

    /// ⛔ **Where the playhead is, in seconds**, over the project's tempo map.
    #[must_use]
    pub fn seconds(&self) -> f64 {
        f64::from_bits(self.seconds.load(Ordering::Acquire))
    }

    /// ⛔ **How many seconds until recording starts**, or zero.
    ///
    /// ⚠ Published by the callback, like the position — see
    /// `Transport::count_in_seconds_left`.
    #[must_use]
    pub fn count_in_left(&self) -> f64 {
        f64::from_bits(self.count_in_left.load(Ordering::Acquire))
    }

    /// What count-in was chosen.
    #[must_use]
    pub fn count_in(&self) -> CountIn {
        CountIn::from_bits(self.count_in.load(Ordering::Acquire))
    }

    /// Asks the playhead to move, in subticks.
    pub fn locate(&self, subticks: u64) {
        // ⚠ Clamped away from the sentinel rather than rejected. Locating to the
        // very last subtick of a 292-million-year timeline is not a thing anyone
        // does, and an error return here would be an error nobody handles.
        self.locate
            .store(subticks.min(NO_LOCATE - 1), Ordering::Release);
    }

    /// Where the take being written began, in subticks.
    ///
    /// ⚠ Zero until something has been recorded, which is also a legitimate
    /// answer: a take begun at bar 1 begins at subtick zero.
    #[must_use]
    pub fn record_from(&self) -> u64 {
        self.record_from.load(Ordering::Acquire)
    }

    /// Where the playhead actually is, in subticks.
    #[must_use]
    pub fn position(&self) -> u64 {
        self.position.load(Ordering::Acquire)
    }

    /// What the transport is actually doing.
    #[must_use]
    pub fn state(&self) -> State {
        match self.state.load(Ordering::Acquire) {
            1 => State::Playing,
            2 => State::Recording,
            3 => State::CountingIn,
            _ => State::Stopped,
        }
    }

    /// How many device gaps have been reported.
    #[must_use]
    pub fn xruns(&self) -> u32 {
        self.xruns.load(Ordering::Relaxed)
    }

    /// Has the stream stopped on its own?
    #[must_use]
    pub fn stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    /// The device asking the transport to stop.
    ///
    /// ⚠ Public so a test can post it without a real device failing. ⛔ The UI
    /// must **not** call this — it is the device's word, and `Controls::stop` is
    /// the user's.
    pub fn post_device_stop(&self) {
        self.device_stop.store(true, Ordering::Release);
    }

    /// ⚠ The user clearing the xrun counter, which is the only thing that does.
    pub fn clear_xruns(&self) {
        self.xruns.store(0, Ordering::Relaxed);
    }

    /// Clears the "the stream stopped on its own" flag.
    ///
    /// ⚠ Called by the device thread when it has successfully reopened — see
    /// TASK-035. ⛔ Not by the UI: a flag the user could clear without the device
    /// actually coming back would put the banner away while the session was
    /// still silent.
    pub fn clear_stopped(&self) {
        self.stopped.store(false, Ordering::Release);
    }

    /// Applies anything that was posted. ⛔ The audio thread. Allocates nothing.
    ///
    /// ⚠ **Between two blocks the last user request wins**, which is what a
    /// user means: a stop followed by a play is a play. Ordering against
    /// `locate` DOES matter, and it is handled below: a locate posted alongside
    /// a record must land before the record, or the count-in is eaten.
    fn apply(&self, transport: &mut Transport) {
        // ⚠ `swap`, so a request is taken exactly once. A load-then-store would
        // let a request posted between the two be applied twice — which for
        // `record` means two takes.
        // ⛔ **The locate lands FIRST.** These do not commute, whatever the
        // comment above used to claim: `record` captures `record_from` from the
        // position it finds and steps the playhead back by the count-in, so a
        // locate applied afterwards moved the playhead past `record_from` and
        // the count-in was consumed within the same block.
        //
        // ⚠ That is one ordinary button — "record from the selection start"
        // posts both inside one block gap — and the producer got no count-in
        // and a take that began writing immediately.
        let target = self.locate.swap(NO_LOCATE, Ordering::AcqRel);
        if target != NO_LOCATE {
            transport.locate(target);
        }
        match self.request.swap(REQUEST_NONE, Ordering::AcqRel) {
            REQUEST_PLAY => transport.play(),
            // ⛔ A *press*, so a second one goes home — see `Transport::press_stop`.
            REQUEST_STOP => transport.press_stop(),
            REQUEST_RECORD => {
                // ⛔ Read here, on the audio thread, at the moment the request
                // is taken — so the take counts in by what Settings says now,
                // and `record` resolves it against the tempo and the position
                // it finds, which is the only moment both are known.
                transport.set_count_in(self.count_in());
                transport.record();
            }
            _ => {}
        }
        // ⛔ **Applied LAST, and from its own word.** A device that has failed
        // stops the transport whatever the user asked for in the same gap —
        // which is both the correct precedence and the reason this cannot race
        // the request slot. See `device_stop`.
        if self.device_stop.swap(false, Ordering::AcqRel) {
            transport.stop();
        }
    }

    /// Publishes what actually happened. ⛔ The audio thread.
    fn publish(&self, transport: &Transport) {
        self.position.store(transport.position(), Ordering::Release);
        self.record_from
            .store(transport.record_from(), Ordering::Release);
        let state = match transport.state() {
            State::Stopped => 0,
            State::Playing => 1,
            State::Recording => 2,
            State::CountingIn => 3,
        };
        self.state.store(state, Ordering::Release);
        // ⚠ Zero unless the transport is counting in — see
        // `Transport::count_in_seconds_left`.
        self.count_in_left.store(
            transport.count_in_seconds_left().to_bits(),
            Ordering::Release,
        );
        // ⚠ And the playhead in seconds, from the SAME map on the SAME thread,
        // so the two numbers beside each other cannot disagree.
        let seconds = transport
            .tempo()
            .seconds_at(transport.position() / crate::transport::SUBTICKS_PER_TICK);
        self.seconds.store(seconds.to_bits(), Ordering::Release);
    }
}

/// One block’s worth of device buffers.
///
/// ⚠ **A struct rather than four parameters**, and not for tidiness: with the
/// record tap added, `render_block` crossed `clippy.toml`’s eight-argument
/// threshold. Grouping the two buffers with their channel counts is also the
/// grouping that cannot be got wrong — a stray argument order that swapped
/// `input_channels` and `output_channels` compiled perfectly well before.
pub struct Block<'a> {
    /// The device’s interleaved input, empty when there is no input stream.
    pub input: &'a [f32],
    /// How many channels that input carries.
    pub input_channels: u16,
    /// The device’s interleaved output, to be filled.
    pub output: &'a mut [f32],
    /// How many channels it expects.
    pub output_channels: u16,
}

/// Where a recording goes, when one is running.
///
/// ⛔ **The audio thread pushes and does nothing else.** Opening, writing,
/// seeking and flushing are syscalls, and a syscall in the callback is a
/// dropout on the first slow disk. See [`crate::record`].
pub struct RecordTap<'a> {
    /// Whether this track is armed, and where it punches.
    pub arm: &'a Arm,
    /// The ring the writer thread drains.
    pub ring: &'a SampleRing,
}

/// What one block of the callback does, with no cpal in it.
///
/// ⛔ **Extracted so it can be tested and so the allocator gate can arm around
/// it.** A callback body that only exists inside a `move |data, _|` closure
/// handed to cpal is a body no test can call: it needs a real device to run at
/// all, and CI has none.
// ⛔ **Nine arguments, and every one is load-bearing.** `one_door_to_the_audio_thread.rs`
// asserts this shape on purpose: the callback body is the one place a missing
// piece is invisible, so each collaborator is named rather than bundled into a
// context struct that could quietly carry a `None`. ⚠ The ninth is TASK-123's
// tap bank — see `RenderPlan::process` for why it is required rather than
// optional. Bundling them would make forgetting one free again, which is the
// Phase Gate 2 defect this shape exists to prevent.
#[allow(clippy::too_many_arguments)]
pub fn render_block(
    audio: &mut AudioSide<RenderPlan>,
    timing: &mut AudioSide<Timing>,
    transport: &mut Transport,
    controls: &Controls,
    meters: &Meters,
    // ⛔ **The radar's tap bank** — TASK-123. Required rather than optional for
    // the reason `RenderPlan::process` states: a render path that forgot it would
    // silently stop feeding the radar, and this project's most recorded defect is
    // a mechanism nobody calls. `Taps::none()` is the honest "nothing to watch".
    taps: &crate::taps::Taps,
    block: Block<'_>,
    record: Option<RecordTap<'_>>,
    // ⛔ `click` is the metronome's voice, OWNED BY THE STREAM. Passed in
    // rather than held here because a click has to keep ringing across block
    // boundaries — a voice rebuilt per block is a click cut at 512 frames. See
    // `click::Metronome::mix`.
    click: &mut crate::click::Metronome,
) {
    let Block {
        input,
        input_channels,
        output,
        output_channels,
    } = block;

    controls.apply(transport);
    audio.take_pending();

    // ⛔ **The project's tempo and metre, taken the same way the plan is.**
    // Nothing pushed these into the engine before Phase 5, so the transport ran
    // at its default 120 BPM in 4/4 whatever the project said: the playhead
    // moved at the wrong speed, the bar-and-beat readout was wrong, the
    // metronome clicked in a metre nobody had chosen, and a count-in of *one
    // bar* was a 4/4 bar in a 7/8 section.
    //
    // ⚠ **Only when a new one has actually arrived.** Swapping every block
    // would hand the maps back and forth for ever, so the transport would be
    // running against last block's copy half the time.
    if timing.take_pending() {
        if let Some(arrived) = timing.current() {
            // ⛔ A swap, not an assignment: what comes out goes back in the box
            // the new maps arrived in, and `schedule` retires that box to the
            // scheduler. Assigning would drop two `Vec`s inside the callback.
            transport.swap_timing(arrived);
        }
    }

    let frames = if output_channels == 0 {
        0
    } else {
        output.len() / output_channels as usize
    };

    // ⛔ **Silence first, every block.** cpal hands back whatever was in the
    // buffer, which on some drivers is the previous block and on others is
    // uninitialised memory. A render that writes only some channels — a mono
    // graph into a stereo device — would leave the rest playing the past.
    output.fill(0.0);

    // ⛔ **The players are told whether the transport is rolling**, every
    // block, from the transport this callback is holding. Anything else would be
    // a second opinion about whether a session is playing.
    if let Some(plan) = audio.current() {
        plan.set_rolling(transport.state().is_rolling());
        // ⛔⛔ **AND WHETHER IT IS WRITING** — TASK-089, and it is a separate
        // question from rolling. A producer auditions with the transport rolling
        // far more often than they record; capturing then would fill the note
        // ring with notes belonging to no take. ⚠ Set beside `set_rolling`, from
        // the same `transport.state()`, so the two cannot drift.
        plan.set_writing(transport.state().is_writing());
        // ⛔⛔ **AND THE LOOP AND THE METER**, because a hosted plugin is handed
        // both every block and was being handed constants. ⚠ Set here, beside
        // the other two, from the same `transport` — there is exactly one place
        // that may have an opinion about what the transport is doing.
        // ⚠ **`active_loop`, not `loop_region().filter(enabled)`** — the transport
        // already owns the whole question, count-in included, and `loop_boundary`
        // asks it the same way. Spelling the predicate again here is how a plugin
        // came to be told `IS_LOOP_ACTIVE` during a count-in that never loops.
        let live_loop = transport.active_loop();
        plan.set_loop_span(
            live_loop.map(|region| (region.start, region.end)),
            // ⚠ **The map's answer for both ends**, not `beats × 60 / bpm`.
            live_loop.map(|region| {
                (
                    transport.tempo().seconds_at(region.start),
                    transport.tempo().seconds_at(region.end),
                )
            }),
        );
        // ⚠ **The meter is per BLOCK and that is fine** — it is a property of
        // where the bar is, and no plugin reads it sample-accurately. ⛔ The
        // playhead in SECONDS is not: it is set per span, beside `set_span`,
        // because the two have to describe the same moment. See below.
        let signature = transport.signatures().at(transport.tick());
        plan.set_time_sig(
            u16::from(signature.numerator),
            u16::from(signature.denominator),
        );
    }

    // ⛔ **The metronome switch reaches the transport here and nowhere else.**
    // The transport belongs to the audio thread; the UI writes an atomic and the
    // callback is what pushes it in. See `Controls::metronome`.
    transport.set_metronome(controls.metronome());

    let timeline = transport.advance(frames);
    // ⛔ **Where each span sits on the timeline, in subticks** — TASK-058.
    //
    // ⛔ **Per SPAN, not per block.** A loop wrapping mid-block produces two
    // spans that are not adjacent in time, and a curve read as though they were
    // would sweep backwards through the loop point. The end of each span is the
    // start of the next, and the end of the last is where the playhead now is.
    let ends: [u64; crate::transport::MAX_SPANS] = {
        let mut ends = [transport.position(); crate::transport::MAX_SPANS];
        let spans = timeline.spans();
        for at in 0..spans.len().saturating_sub(1) {
            ends[at] = spans[at + 1].start_subtick;
        }
        ends
    };
    // ⚠ The spans are walked even though Phase 2's graph does not yet read the
    // playhead: the loop is what makes a mid-block loop point audible when clip
    // playback arrives, and building it now means the shape is already right.
    for (at, span) in timeline.spans().iter().enumerate() {
        // ⚠ Pushed in before the render, exactly as `set_rolling` is: the
        // transport belongs to this thread and the plan does not.
        if let Some(plan) = audio.current() {
            plan.set_span(
                span.start_subtick,
                ends.get(at).copied().unwrap_or(span.start_subtick),
            );
            // ⛔⛔ **TICKS. `bpm_at` AND `seconds_at` BOTH TAKE TICKS.**
            //
            // ⛔ `set_tempo` was handed `span.start_subtick` raw — **65 536× too
            // large** — so `index_at` binary-searched past every tempo point and
            // returned the **last** one in the map from the first block onward.
            // Every synced device and every hosted plugin was told the end of
            // the tempo map from the downbeat. ⚠ Invisible in the single-point
            // map every test uses, and `subticks_per_sample` three hundred lines
            // away has divided correctly all along.
            let tick = span.start_subtick / crate::transport::SUBTICKS_PER_TICK;
            plan.set_tempo(transport.tempo().bpm_at(tick));
            // ⛔⛔ **AND THE SECONDS, HERE, NOT ONCE PER BLOCK.**
            //
            // ⛔ It was set from `transport.seconds()` before `advance`, while
            // `playhead_ticks` comes from `span_from` — so on a block that WRAPS
            // a loop, span 1 got the loop start in ticks and the block start in
            // seconds. A plugin was handed `projectTimeMusic` at bar 5 beside a
            // `projectTimeSamples` at bar 9, **once per loop repetition**: the
            // exact "sample clock disagrees with the music clock by the distance
            // jumped" defect this whole thread exists to remove, reintroduced by
            // setting it at the wrong granularity.
            plan.set_seconds(transport.tempo().seconds_at(tick));
        }
        let start = span.start_frame * output_channels as usize;
        let end = start + span.frames * output_channels as usize;
        if end > output.len() {
            break;
        }
        // ⛔ **The INPUT is advanced with the output.** Only the output slice
        // used to move, so every span after the first re-read the input block
        // from sample zero: with a loop wrapping mid-block and monitoring on,
        // the first frames of the block were emitted once per span and the rest
        // of the block never reached the output at all — a stutter on every
        // repeat, and a meter counting the same frames several times.
        //
        // ⚠ A short slice is correct, not a bug: `NodeKind::Capture` bounds-
        // checks every read and renders silence past the end, which is what an
        // input ring that underran should sound like.
        let span_input = input
            .get(span.start_frame * input_channels as usize..)
            .unwrap_or(&[]);
        let _ = audio.render(
            span_input,
            input_channels,
            &mut output[start..end],
            output_channels,
            span.frames,
            meters,
            taps,
        );
    }

    // ⛔ **The take is written from the INPUT, not from the output.** Recording
    // the mix would capture the monitoring path — the thing a producer is
    // hearing, including everything else in the session — rather than the
    // performance. It is the difference between tracking a vocal and bouncing.
    if let Some(tap) = record {
        let position = transport.position();
        if should_write(tap.arm, transport.state().is_writing(), position) {
            let lane = tap.arm.input();
            let channels = input_channels as usize;
            if channels > 0 && lane < channels {
                // ⚠ Pushed frame by frame rather than as a slice, because the
                // device buffer is interleaved and the take is one channel. A
                // de-interleaving temporary would be an allocation, on the audio
                // thread, once per block.
                for frame in 0..frames {
                    let at = frame * channels + lane;
                    if at < input.len() {
                        // ⛔ One sample at a time is the price of not
                        // allocating. `push` counts anything that does not fit,
                        // so a stalled writer thread is a reported dropout
                        // rather than a silently shorter take.
                        tap.ring.push(&input[at..=at]);
                    }
                }
            }
        }
    }

    // ⛔ **The meters are written by the PLAN, not from here.** This used to
    // walk the device output buffer per lane — which has two lanes, so only the
    // master could ever be given a slot and every mixer strip rendered a meter
    // that could not move. `Mixer::to_graph` now taps each channel's fader, so a
    // strip and its meter share the channel's own index. Found at Phase Gate 2.

    // ⛔ **The clicks, made audible, AFTER the graph.** They were computed
    // every block since Phase 2 and read by nothing — see `click.rs`. A
    // metronome belongs outside the mixer: through it, muting the master to
    // listen to a headphone cue would take the count away with it.
    click.mix(
        output,
        output_channels as usize,
        frames,
        timeline.clicks(),
        transport.sample_rate(),
    );

    // ⛔⛔ **THE BROWSER'S PREVIEW, AFTER THE GRAPH AND AFTER THE CLICK.**
    //
    // ▶ Same argument as the metronome, for the same reason: a producer
    // auditioning a device is doing it *instead of* listening to the session,
    // and routing the preview through the mixer would mean muting the master
    // to hear a headphone cue also silenced the thing being auditioned.
    //
    // ⚠ **Outside the transport's control entirely.** A preview sounds with
    // the transport stopped — that is the whole point of it — so there is no
    // `if rolling` here and there must never be one.
    controls.preview.mix(output, output_channels as usize);

    controls.publish(transport);
}

/// ⛔ **One block of output, however it is being played.**
///
/// ⚠ Named because both backends take it and `clippy::type_complexity` is right
/// that `Box<dyn FnMut(&mut [f32]) + Send>` written twice reads as noise.
type RenderBody = Box<dyn FnMut(&mut [f32]) + Send>;

/// ⛔⛔ **WHICH BACKEND IS PLAYING** — TASK-097C.
///
/// ▶ **`cpal` cannot open the low-latency shared rung**, so there is a second
/// output path. ⚠ Dropping either stops the device, so `Engine` holds one field
/// and the lifetimes read the same way whichever it is.
enum Output {
    /// The ordinary path, and the one every machine gets.
    ///
    /// ⚠ **Held and never read**, exactly as `_output` was before it became an
    /// enum: dropping it is what closes the device, and that is the whole job.
    Shared(#[allow(dead_code)] cpal::Stream),
    /// ⛔ `IAudioClient3`, when the ladder granted it and the driver took it.
    ///
    /// ⚠ Likewise — its `Drop` stops the stream and joins the render thread.
    LowLatency(#[allow(dead_code)] crate::wasapi::LowLatencyStream),
}

/// A running audio engine.
///
/// ⚠ Holding this alive is what keeps the stream open — dropping it stops the
/// device. That is cpal's contract and it is worth saying out loud, because a
/// `let _ = engine.start()` compiles and produces silence.
pub struct Engine {
    /// ⚠ Kept but never read: dropping it closes the device.
    _output: Output,
    /// ⚠ The input stream, where the machine has one.
    ///
    /// ⛔ **A second stream, not a duplex one, because cpal has no duplex.**
    /// The two callbacks run on different threads at different block sizes and
    /// are not in step — which is why the input goes through a ring rather than
    /// being handed straight across. ⚠ `None` is a real state: a laptop with no
    /// microphone permission, or a machine with output only. Monitoring and
    /// recording are silent; everything else works.
    _input: Option<cpal::Stream>,
    controls: Arc<Controls>,
    meters: Arc<Meters>,
    /// How many channels the input carries, `0` when there is none.
    input_channels: u16,
    /// ⚠ Kept so the callback's borrow stays alive for the stream's lifetime.
    _arm: Arc<Arm>,
    /// ⚠ Likewise.
    _take_ring: Arc<SampleRing>,
    /// ⛔ **The period a low-latency stream was granted**, in frames, or `None`
    /// when the ordinary path is playing — TASK-097C.
    ///
    /// ⚠ **A measurement, not a request.** It is what
    /// `InitializeSharedAudioStream` actually took, so a settings panel can say
    /// what the producer got rather than what the ladder decided.
    low_latency_period: Option<u32>,
    /// ⛔⛔ **THE RUNG THIS ENGINE IS ACTUALLY ON — THE SINGLE SOURCE OF TRUTH.**
    ///
    /// ▶ **`device::negotiate` predicts; this records.** They can disagree in
    /// both directions, and on the development machine they do: both endpoints
    /// advertise a 480-frame minimum against a 128-frame threshold, so the
    /// ladder predicts `Shared / LowLatencyTooSlow` — and
    /// `InitializeSharedAudioStream` opens anyway.
    ///
    /// ⛔ **A settings panel that CORRECTED the prediction could only ever
    /// subtract from it**, so it reported *"Shared — the driver's smallest
    /// period is no better than shared"* over a running low-latency stream. The
    /// fix is not a better correction: it is to stop predicting about a device
    /// that is open and ask it instead.
    granted: crate::device::Granted,
    /// What the output device is called.
    ///
    /// ⛔ **Kept so a banner can name it.** TASK-035: an interface that is
    /// unplugged has to be named in the message, because "the audio device
    /// stopped" tells a producer with three interfaces nothing at all.
    device_name: String,
    /// What rate it actually opened at.
    ///
    /// ⚠ A device that comes back at a different rate is a different device as
    /// far as the engine is concerned — every buffer, every plan and the
    /// transport’s subticks-per-sample all derive from it.
    sample_rate: u32,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // ⚠ `cpal::Stream` is not `Debug`, and deriving would fail. Written out
        // so that anything holding an `Engine` can still derive `Debug`.
        formatter
            .debug_struct("Engine")
            .field("xruns", &self.controls.xruns())
            .field("channels", &self.meters.channels())
            .field("input_channels", &self.input_channels)
            .finish_non_exhaustive()
    }
}

impl Engine {
    /// The controls the UI posts to and reads from.
    #[must_use]
    pub fn controls(&self) -> &Arc<Controls> {
        &self.controls
    }

    /// The meter bank the UI drains.
    #[must_use]
    pub fn meters(&self) -> &Arc<Meters> {
        &self.meters
    }

    /// How many input channels are open. ⚠ `0` when the machine has no input.
    #[must_use]
    pub fn input_channels(&self) -> u16 {
        self.input_channels
    }

    /// ⛔ **The period a low-latency stream was granted**, in frames, or `None`
    /// when the ordinary `cpal` path is playing — TASK-097C.
    ///
    /// ⚠ **What the driver TOOK, not what was asked for.** A settings panel that
    /// reported the request would be the lie `ModeReason::LowLatencyNotBuilt`
    /// exists to prevent, one layer up.
    #[must_use]
    pub const fn low_latency_period(&self) -> Option<u32> {
        self.low_latency_period
    }

    /// ⛔⛔ **THE RUNG THIS ENGINE IS ON.** ⚠ What happened, not what was
    /// predicted — see the field. A caller with an open device should read this
    /// and never re-run the ladder over it.
    #[must_use]
    pub const fn granted(&self) -> crate::device::Granted {
        self.granted
    }

    /// What the output device is called. ⚠ For the banner, so it can name it.
    #[must_use]
    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    /// The rate the device actually opened at.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Opens the default output device and starts rendering.
    ///
    /// # Errors
    /// [`OpenError::NoSuchDevice`] when the machine has no default output, and
    /// [`OpenError::Refused`] with whatever the host said otherwise.
    ///
    /// ⚠ **This is the one function in the crate that cannot be tested on CI**,
    /// because a runner has no sound card. Everything it composes — the
    /// transport, the graph, the scheduler, the meters and [`render_block`] —
    /// is tested without one.
    ///
    /// ⚠ **`controls` is passed in rather than created here**, because the
    /// caller needs it *before* the stream exists: `cpal::Stream` is not `Send`,
    /// so the engine has to be built on a thread of its own, and the handle the
    /// UI posts to must have been handed out before that thread starts.
    ///
    /// ⛔ **`arm` and `take_ring` are passed in for the same reason, and the
    /// engine ALWAYS taps them.** Phase Gate 2 found this callback passing
    /// `None`: every piece of the recording path was built and tested and
    /// nothing in the shipped application ever called it. Arming is a runtime
    /// decision, so the tap cannot be decided when the stream opens — it is
    /// always present and `Arm::armed` is what gates it, which costs one relaxed
    /// atomic load per block when nothing is armed.
    // ⚠ **Nine, and each one is a thing the callback owns.** Collapsing them
    // into a struct would move the same nine values behind one name and make the
    // call site say less, not more — `one_door_to_the_audio_thread.rs` asserts
    // this shape precisely because every argument is load-bearing.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        mut audio: AudioSide<RenderPlan>,
        mut timing: AudioSide<Timing>,
        mut transport: Transport,
        meters: Arc<Meters>,
        // ⛔ **The radar's tap bank, TASK-123** — owned by the caller and cloned
        // into the callback exactly as `meters` is. ⚠ It must ALSO be cloned into
        // the device thread below: that thread rebuilds the plan on every reopen,
        // and a bank left behind there means the radar goes dead after an
        // interface is unplugged while every test stays green.
        taps: Arc<crate::taps::Taps>,
        controls: Arc<Controls>,
        arm: Arc<Arm>,
        take_ring: Arc<SampleRing>,
        wanted: Option<&str>,
        // ⛔ **Which rung the ladder granted** — TASK-097C. ⚠ Anything but
        // `LowLatencyShared` takes the `cpal` path, and so does a
        // `LowLatencyShared` the driver refuses.
        mode: crate::device::ShareMode,
    ) -> Result<Self, OpenError> {
        let host = cpal::default_host();
        // ⛔⛔ **THE DEVICE THE PRODUCER CHOSE, OR THE ONE THE SYSTEM WOULD** —
        // TASK-097B.
        //
        // ▶ **Until this parameter existed, `device::enumerate` had no caller at
        // all.** Sixty lines that walk every host and every device, describe
        // their rates and their buffer ranges, and answer a `DeviceList` — and
        // the engine opened `default_output_device()` regardless. A producer
        // with an interface and onboard sound got whichever one Windows
        // preferred, with a Settings section that did not exist to tell them.
        //
        // ⚠ **A name that is not there falls back to the default rather than
        // refusing.** A producer who unplugged the interface they had chosen
        // wants their session to open and make a sound; a refusal at launch,
        // over a device, is a product that will not start.
        let device = wanted
            .and_then(|wanted| {
                host.output_devices().ok().and_then(|mut devices| {
                    devices.find(|device| device.name().is_ok_and(|name| name == wanted))
                })
            })
            .or_else(|| host.default_output_device())
            .ok_or_else(|| OpenError::NoSuchDevice("default output".to_owned()))?;
        let config = device
            .default_output_config()
            .map_err(|error| OpenError::Refused(error.to_string()))?;

        let channels = config.channels();
        let sample_rate = config.sample_rate().0;
        // ⛔ **The transport counts against the rate the device opened at.** It
        // is built before the stream exists — `cpal::Stream` is not `Send`, so
        // the caller has to hand one in — and it was left at its constructor's
        // 48 kHz for ever. See `Transport::set_sample_rate`.
        transport.set_sample_rate(sample_rate);
        // ⚠ A device whose name cannot be read still opens — it just cannot be
        // named in a banner. Refusing to open it would be worse.
        let device_name = device
            .name()
            .unwrap_or_else(|_| "Unknown device".to_owned());
        let mut click = crate::click::Metronome::new();
        let for_callback = Arc::clone(&controls);
        let meters_for_callback = Arc::clone(&meters);
        let taps_for_callback = Arc::clone(&taps);
        let for_errors = Arc::clone(&controls);

        // ── The input stream ──────────────────────────────────────────────
        //
        // ⛔ **Opened before the output stream and allowed to fail.** A machine
        // with no microphone, or one where permission was refused, still gets a
        // working application — it simply cannot monitor or record. Making the
        // whole engine conditional on an input device would mean a laptop with
        // its microphone switched off could not play back a project.
        let (input_stream, input_channels, input_ring) = Self::open_input(&host);

        // ⚠ Allocated **now**, before the stream opens, and reused for the life
        // of the callback. Draining into it is allocation-free; allocating it in
        // the callback would be the one thing this whole module forbids.
        let mut input_scratch =
            vec![0.0_f32; MAX_BLOCK_FRAMES * usize::from(input_channels.max(1))];
        let ring_for_callback = Arc::clone(&input_ring);
        let arm_for_callback = Arc::clone(&arm);
        let take_for_callback = Arc::clone(&take_ring);

        // ⛔⛔ **THE LOW-LATENCY DEVICE IS ACQUIRED BEFORE THE BODY EXISTS.**
        //
        // ▶ **Order matters here and it is not stylistic.** The render body owns
        // the plan, the transport, the meters and the metronome, and can be
        // built only once — so a single `open(name, channels, body)` that failed
        // would **consume the body and leave nothing for `cpal`**. Everything
        // that can fail happens now; `Acquired::start` cannot.
        //
        // ⚠ **`None` is the ordinary case**, and every reason is a fallback
        // rather than a failure: a driver too slow, a Windows older than 10
        // 1607, a mix format that is not float, or simply a rung the ladder did
        // not grant.
        // ⛔⛔ **THE ERROR IS KEPT.** `LowLatencyError`'s own doc says every
        // variant names something somebody can act on; `.ok()` collapsed a
        // driver that will not run that fast and a Windows too old for
        // `IAudioClient3` into one blank answer, and the panel then labelled
        // both *"not built"*. `ModeReason::from` narrows it in one reviewable
        // place instead.
        // ⛔⛔ **TWO RUNGS OPEN THROUGH THIS MODULE, NOT ONE** — TASK-097B and
        // TASK-097C. ⚠ Shared is `cpal`'s and always was; the other two are
        // Wavelyne's own, and they differ by one `Initialize` call.
        let acquired = match mode {
            crate::device::ShareMode::LowLatencyShared => {
                Some(crate::wasapi::acquire(&device_name, channels))
            }
            // ⛔ **The device goes to Wavelyne alone**, which is the whole of what
            // the producer asked for — and why the ladder puts this *below* the
            // polite rung rather than above it.
            crate::device::ShareMode::Exclusive => {
                Some(crate::wasapi::acquire_exclusive(&device_name, channels))
            }
            crate::device::ShareMode::Shared => None,
        };

        // ⛔⛔ **ONE RENDER BODY, TWO POSSIBLE BACKENDS — TASK-097C.**
        //
        // ▶ **`cpal` cannot open the low-latency shared rung**, so Wavelyne has a
        // second output path (`crate::wasapi`) for it. ⚠ **The body is built
        // once and moved into whichever opens**, because it owns the plan, the
        // transport, the meters and the metronome — two copies would be two
        // transports, and the one that was not playing would still be counting.
        //
        // ⛔ **Allocated before either stream opens**, like everything else the
        // callback touches. A `Metronome` is four scalars, so this is a move
        // rather than an allocation — the rule is that the audio thread does not
        // make one, and this is where the voice is made.
        let mut body: RenderBody = Box::new(move |output: &mut [f32]| {
            // ⛔ **This is the audio thread.** Everything it touches was
            // allocated before the stream opened.
            //
            // ⚠ The input is drained to match *this* block’s length. The
            // two streams are not in step, so taking whatever happens to
            // be in the ring would hand the graph a different number of
            // input frames than output frames — and the capture nodes
            // index by frame.
            let wanted = if channels == 0 {
                0
            } else {
                (output.len() / usize::from(channels)) * usize::from(input_channels)
            };
            let wanted = wanted.min(input_scratch.len());
            let taken = ring_for_callback.drain(&mut input_scratch[..wanted]);
            // ⚠ A short read is silence for the rest of the block rather
            // than stale samples from the last one — which would be an
            // audible repeat at every underrun.
            for slot in &mut input_scratch[taken..wanted] {
                *slot = 0.0;
            }

            render_block(
                &mut audio,
                &mut timing,
                &mut transport,
                &for_callback,
                &meters_for_callback,
                &taps_for_callback,
                Block {
                    input: &input_scratch[..wanted],
                    input_channels,
                    output,
                    output_channels: channels,
                },
                // ⛔ **Always Some.** See `start`'s doc comment: arming
                // happens at runtime, so the tap is permanent and
                // `Arm::armed` gates it.
                Some(RecordTap {
                    arm: &arm_for_callback,
                    ring: &take_for_callback,
                }),
                &mut click,
            );
        });

        // ⛔⛔ **THE LOW-LATENCY RUNG, WHEN THE DRIVER TOOK IT.**
        //
        // ▶ **The ladder decides what to ATTEMPT; this records what HAPPENED.**
        // The two are allowed to disagree — see `Engine::granted` — and this is
        // the half that is a fact.
        //
        // ⛔ **Every failure falls through to `cpal`**, carrying the reason the
        // driver actually gave rather than a blank one.
        let refused = match &acquired {
            Some(Err(why)) => Some(crate::device::ModeReason::from(why)),
            // ⚠ Nothing refused a rung the producer never asked for.
            Some(Ok(_)) | None => None,
        };
        if let Some(Ok(acquired)) = acquired {
            let period = acquired.period_frames();
            // ⛔⛔ **THE SAME THING `cpal`'S ERROR CALLBACK DOES.** Without this a
            // render thread that lost its device just returned: the application
            // went silent, no banner named the interface, no *Resume* was
            // offered (TASK-035), and `Engine::granted` went on reporting a
            // low-latency stream that had stopped. ⚠ Found by `/code-review`.
            let for_lost = Arc::clone(&controls);
            let low = acquired.start(
                Box::new(move |out, _frames| body(out)),
                Box::new(move || {
                    for_lost.xruns.fetch_add(1, Ordering::Relaxed);
                    for_lost.stopped.store(true, Ordering::Release);
                    // ⚠ Posted, not applied — the transport belongs to the render
                    // callback, and that thread is the one that just died.
                    for_lost.device_stop.store(true, Ordering::Release);
                }),
            );
            return Ok(Self {
                _output: Output::LowLatency(low),
                _input: input_stream,
                controls,
                meters,
                input_channels,
                device_name,
                sample_rate,
                _arm: arm,
                _take_ring: take_ring,
                low_latency_period: Some(period),
                // ⛔⛔ **A FACT, AND ONLY THE FACT.**
                //
                // ⚠ **This said `LowLatencyOffered`, whose words are *"the driver
                // offers a small enough period"* — a comparison against
                // `low_latency_threshold` that the engine never performs.** On
                // the development machine the driver advertises 480 against a
                // 128-frame threshold and the stream opens anyway, so the rung
                // was real and the explanation beside it was invented. ▶ Found by
                // `/code-review`. `LowLatencyOpened` says what happened and
                // claims nothing else.
                // ⛔⛔ **WHICH RUNG ACTUALLY OPENED, AND NOTHING ELSE.**
                //
                // ⚠ **It was hardcoded to the low-latency rung**, which was true
                // while that was the only one this path could open. Exclusive
                // comes through the same `Acquired`, and reporting *"low
                // latency, shared"* over a stream that had taken the device from
                // every other application would be this project's signature
                // defect shown to the producer as a feature — the third time on
                // this one screen.
                granted: crate::device::Granted {
                    mode,
                    reason: crate::device::opened_reason(mode),
                    shares_the_device: mode.shares_the_device(),
                },
            });
        }

        let stream = device
            .build_output_stream(
                &config.config(),
                move |output: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    body(output);
                },
                move |error| {
                    // ⛔ **Counted, not logged.** `eprintln!` here would be I/O
                    // on the audio thread — and this callback runs on it. The
                    // count is published and the UI is what says anything.
                    let _ = error;
                    for_errors.xruns.fetch_add(1, Ordering::Relaxed);
                    for_errors.stopped.store(true, Ordering::Release);
                    // ⛔ **TASK-035: the transport stops — through `device_stop`,
                    // NOT the request slot.** This callback runs on a different
                    // thread from the one the UI posts on, and sharing the slot
                    // discarded one of the two whenever they landed in the same
                    // gap. Posted rather than applied, because the transport is
                    // owned by the render callback. If the device is truly gone
                    // no further block runs and the playhead stays where it was
                    // — which is what "leaves the project untouched" means, and
                    // what makes *Resume* possible.
                    for_errors.device_stop.store(true, Ordering::Release);
                },
                None,
            )
            .map_err(|error| OpenError::Refused(error.to_string()))?;

        stream
            .play()
            .map_err(|error| OpenError::Refused(error.to_string()))?;

        Ok(Self {
            _output: Output::Shared(stream),
            // ⚠ `None`: the ordinary path is playing.
            low_latency_period: None,
            // ⛔ **Shared — and when the rung was asked for and refused, the
            // reason is the DRIVER'S**, not a blanket "not built". When it was
            // never asked for there is nothing to explain.
            // ⛔⛔ **AND THE REASON NAMES WHAT THE PRODUCER ASKED FOR.**
            //
            // ⚠ **This said `refused.unwrap_or(Shared)` and swallowed EXCLUSIVE
            // whole.** A producer on `Exclusive` takes the `cpal` path, so
            // nothing refused anything and the reason read as plain *"shared"* —
            // re-opening the defect `ModeReason::ExclusiveNotBuilt` was added by
            // an earlier `/code-review` to close, one layer up. ▶ Found by
            // `/code-review` again, which is fair.
            granted: crate::device::Granted {
                mode: crate::device::ShareMode::Shared,
                reason: match (mode, refused) {
                    // ⛔ The driver was asked and said no; its reason wins.
                    (_, Some(why)) => why,
                    // ⚠ Asked for, and this build has no backend for it.
                    (crate::device::ShareMode::Exclusive, None) => {
                        crate::device::ModeReason::ExclusiveNotBuilt
                    }
                    (crate::device::ShareMode::LowLatencyShared, None) => {
                        crate::device::ModeReason::LowLatencyNotBuilt
                    }
                    // ▶ Nothing was asked for, so there is nothing to explain.
                    (crate::device::ShareMode::Shared, None) => crate::device::ModeReason::Shared,
                },
                shares_the_device: true,
            },
            _input: input_stream,
            controls,
            meters,
            input_channels,
            device_name,
            sample_rate,
            _arm: arm,
            _take_ring: take_ring,
        })
    }

    /// Opens the default input device, if there is one.
    ///
    /// ⛔ **Every failure here is silent and non-fatal**, and that is the
    /// decision rather than an oversight: no default input, a refused
    /// permission, an unsupported format. Each of them means "this machine
    /// cannot record", which is a banner (TASK-035) and not a reason to refuse
    /// to open the output.
    fn open_input(host: &cpal::Host) -> (Option<cpal::Stream>, u16, Arc<SampleRing>) {
        // ⚠ Half a second of eight channels at 48 kHz. Large enough that the
        // two unsynchronised callbacks never starve each other, small enough
        // that the latency it can hide is bounded.
        let ring = Arc::new(SampleRing::new(1 << 18));

        let Some(device) = host.default_input_device() else {
            return (None, 0, ring);
        };
        let Ok(config) = device.default_input_config() else {
            return (None, 0, ring);
        };
        let channels = config.channels();
        let for_callback = Arc::clone(&ring);

        let stream = device.build_input_stream(
            &config.config(),
            move |input: &[f32], _: &cpal::InputCallbackInfo| {
                // ⛔ **This is the input thread — also an audio thread.** One
                // push, no allocation. An overrun here is counted by the ring
                // and surfaces as a gap in the take rather than as a stall.
                for_callback.push(input);
            },
            |_error| {
                // ⚠ Counted by the ring's own `dropped`, not logged: this
                // callback runs on the audio thread and `eprintln!` is I/O.
            },
            None,
        );

        match stream {
            Ok(stream) => {
                if stream.play().is_ok() {
                    (Some(stream), channels, ring)
                } else {
                    (None, 0, ring)
                }
            }
            Err(_) => (None, 0, ring),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{GraphBuilder, NodeKind, PanLaw};
    use crate::schedule;
    use crate::transport::{LoopRegion, SUBTICKS_PER_QUARTER};

    /// A plan that emits a constant on both channels.
    fn tone(level: f32) -> Box<crate::graph::RenderPlan> {
        let mut builder = GraphBuilder::new();
        let source = builder.add(NodeKind::Capture { channel: 0 }, &[]);
        let gain = builder.add(
            NodeKind::Gain {
                gain: level,
                pan: 0.0,
                pan_law: PanLaw::Balance,
                automation: None,
            },
            &[source],
        );
        builder.add(NodeKind::Emit { channel: 0 }, &[gain]);
        builder.add(NodeKind::Emit { channel: 1 }, &[gain]);
        match builder.build(512) {
            Ok(plan) => Box::new(plan),
            Err(error) => panic!("the tone graph does not build: {error:?}"),
        }
    }

    struct Harness {
        audio: AudioSide<RenderPlan>,
        /// ⚠ The project's timing, handed over exactly as the plan is.
        timing: AudioSide<Timing>,
        transport: Transport,
        controls: Arc<Controls>,
        meters: Arc<Meters>,
        /// ⚠ **Never read, and it must not be dropped.** `Scheduler`'s `Drop`
        /// frees whatever is still in the handover slots, so letting it fall out
        /// of scope at the end of `harness()` would free the plan the `AudioSide`
        /// is about to render. Clippy is right that nothing reads it; the
        /// underscore is the answer, not deleting it.
        _scheduler: schedule::Scheduler<RenderPlan>,
        /// ⚠ Held for the same reason, for the timing channel.
        _timing: schedule::Scheduler<Timing>,
        /// ⚠ **The metronome's voice, kept across blocks** — a click is 30 ms
        /// and a block is 64 frames here, so a voice rebuilt per call would only
        /// ever render its first sample.
        click: crate::click::Metronome,
    }

    fn harness() -> Harness {
        let (scheduler, audio) = schedule::channel();
        scheduler.publish(tone(0.5));
        let (timing_scheduler, timing) = schedule::channel();
        Harness {
            audio,
            timing,
            transport: Transport::new(48_000),
            controls: Arc::new(Controls::default()),
            meters: Arc::new(Meters::new(2)),
            _scheduler: scheduler,
            _timing: timing_scheduler,
            click: crate::click::Metronome::new(),
        }
    }

    fn block(harness: &mut Harness, frames: usize) -> Vec<f32> {
        let input = vec![1.0_f32; frames];
        let mut output = vec![0.0_f32; frames * 2];
        render_block(
            &mut harness.audio,
            &mut harness.timing,
            &mut harness.transport,
            &harness.controls,
            &harness.meters,
            &crate::taps::Taps::none(),
            Block {
                input: &input,
                input_channels: 1,
                output: &mut output,
                output_channels: 2,
            },
            None,
            &mut harness.click,
        );
        output
    }

    /// ⛔ **The metronome is AUDIBLE.**
    ///
    /// The transport has collected sample-accurate clicks since Phase 2 and
    /// **nothing outside `transport.rs` had ever read a `BlockTimeline`** — so
    /// `set_metronome` had no callers, the count-in was silent, and a producer
    /// who asked for four bars in got four bars of nothing to count against.
    /// Trap 8: every piece built, every piece tested, the feature absent.
    #[test]
    fn the_metronome_is_audible_and_the_switch_reaches_it() {
        // A silent graph, so anything in the output came from the click.
        let (scheduler, audio) = schedule::channel();
        let mut builder = GraphBuilder::new();
        builder.add(NodeKind::Emit { channel: 0 }, &[]);
        builder.add(NodeKind::Emit { channel: 1 }, &[]);
        let plan = builder.build(512).expect("builds");
        scheduler.publish(Box::new(plan));
        let (timing_scheduler, timing) = schedule::channel();
        let mut harness = Harness {
            audio,
            timing,
            transport: Transport::new(48_000),
            controls: Arc::new(Controls::default()),
            meters: Arc::new(Meters::new(2)),
            _scheduler: scheduler,
            _timing: timing_scheduler,
            click: crate::click::Metronome::new(),
        };

        // ⚠ Metronome OFF: a rolling transport must stay silent, or the
        // assertion below would pass on a click nobody asked for.
        harness.controls.play();
        //  Long enough to cross a beat: 120 BPM is 500 ms, and 64 blocks of
        // 512 frames at 48 kHz is 683 ms. A shorter run proves nothing either
        // way, which is how a metronome test passes on a silent metronome.
        let quiet = loudest(&mut harness, 64);
        assert!(
            quiet < 1e-6,
            "the metronome clicked with the switch off: {quiet}"
        );

        // ⛔ And now the switch, which is the half that had no caller at all.
        harness.controls.set_metronome(true);
        let loud = loudest(&mut harness, 64);
        assert!(
            loud > 0.01,
            "the metronome was on and the output was silent: {loud}"
        );
    }

    /// The loudest sample across `blocks` blocks of 512 frames.
    fn loudest(harness: &mut Harness, blocks: usize) -> f32 {
        let mut peak = 0.0_f32;
        for _ in 0..blocks {
            for sample in block(harness, 512) {
                peak = peak.max(sample.abs());
            }
        }
        peak
    }

    /// ⛔ **A count-in says how long is left, in seconds.**
    ///
    /// Owner's requirement, 2026-08-26: *"it should have the seconds before you
    /// start the vocal somewhere so you know exactly when you have to start
    /// rapping/singing"*.
    #[test]
    fn a_count_in_publishes_the_seconds_left() {
        let mut harness = harness();
        // Four bars of 4/4 at 120 BPM is eight seconds.
        harness.controls.set_count_in(CountIn::Bars(4));
        harness.controls.record();
        let _ = block(&mut harness, 512);

        assert_eq!(
            harness.controls.state(),
            State::CountingIn,
            "the transport is not counting in, so there is nothing to count"
        );
        let left = harness.controls.count_in_left();
        assert!(
            (7.0..=8.1).contains(&left),
            "four bars at 120 BPM should be about eight seconds, and it said {left}"
        );

        // ⚠ And it counts DOWN. A readout that does not is a readout that
        // says the same number until the take starts.
        for _ in 0..64 {
            let _ = block(&mut harness, 512);
        }
        let later = harness.controls.count_in_left();
        assert!(
            later < left,
            "the count-in did not move: {left} then {later}"
        );
    }

    #[test]
    fn a_block_renders_and_reaches_the_output() {
        let mut harness = harness();
        let output = block(&mut harness, 64);
        assert!((output[0] - 0.5).abs() < 1e-6, "got {}", output[0]);
    }

    #[test]
    fn the_output_buffer_is_cleared_before_every_render() {
        // ⛔ cpal hands back whatever was in the buffer — on some drivers the
        // previous block, on others uninitialised memory. A graph that writes
        // only channel 0 into a stereo device would leave channel 1 playing the
        // past, which is an intermittent, driver-dependent, unlistenable bug.
        let (scheduler, audio) = schedule::channel();
        let mut builder = GraphBuilder::new();
        let source = builder.add(NodeKind::Capture { channel: 0 }, &[]);
        // Only channel 0 is emitted. Channel 1 must come back silent.
        builder.add(NodeKind::Emit { channel: 0 }, &[source]);
        let plan = builder.build(64).expect("builds");
        scheduler.publish(Box::new(plan));

        let (timing_scheduler, timing) = schedule::channel();
        let mut harness = Harness {
            audio,
            timing,
            transport: Transport::new(48_000),
            controls: Arc::new(Controls::default()),
            meters: Arc::new(Meters::new(2)),
            _scheduler: scheduler,
            _timing: timing_scheduler,
            click: crate::click::Metronome::new(),
        };
        // Dirty the buffer the way a driver would.
        let input = vec![1.0_f32; 8];
        let mut output = vec![7.0_f32; 16];
        render_block(
            &mut harness.audio,
            &mut harness.timing,
            &mut harness.transport,
            &harness.controls,
            &harness.meters,
            &crate::taps::Taps::none(),
            Block {
                input: &input,
                input_channels: 1,
                output: &mut output,
                output_channels: 2,
            },
            None,
            &mut crate::click::Metronome::new(),
        );
        // Channel 1 is every odd index.
        for index in (1..16).step_by(2) {
            assert!(
                output[index].abs() < 1e-9,
                "channel 1 kept stale data at {index}: {}",
                output[index]
            );
        }
    }

    /// ⛔⛔ **THE TEMPO A DEVICE IS TOLD IS THE TEMPO AT THE PLAYHEAD.**
    ///
    /// ⛔ `set_tempo` was handed `span.start_subtick` while `TempoMap::bpm_at`
    /// takes **ticks** — 65 536× too large, so `index_at` searched past every
    /// point and returned the **last** tempo in the map from the very first
    /// block. Every synced device and every hosted plugin was told the end of the
    /// map from the downbeat.
    ///
    /// ⚠ **A two-point map is what makes this visible.** With one tempo point
    /// the wrong index and the right index return the same number, which is why
    /// every existing test passed through it.
    #[test]
    fn the_tempo_at_the_playhead_is_the_one_the_devices_are_told() {
        let mut harness = harness();
        let mut tempo = crate::transport::TempoMap::new(90.0);
        // ⚠ Bar 5 at 960 ppq: far enough that no block in this test reaches it.
        tempo.set(crate::transport::TempoPoint {
            tick: u64::from(crate::transport::PPQ) * 16,
            bpm: 140.0,
            curve: crate::transport::TempoCurve::Instant,
        });
        harness.transport.set_tempo(tempo);

        // ⛔⛔ **THE PLAYHEAD MUST NOT BE AT ZERO, OR THIS GATE PROVES NOTHING.**
        //
        // ⚠ At subtick 0 the wrong unit and the right one are the same number,
        // so the first draft of this test passed the mutation it was written to
        // catch. Two beats in, `bpm_at(1920)` is 90 and `bpm_at(1920 × 65536)`
        // searches past the whole map and answers 140 — which is the defect.
        harness.controls.locate(SUBTICKS_PER_QUARTER * 2);
        harness.controls.play();
        block(&mut harness, 64);

        let plan = harness.audio.current().expect("a plan");
        assert!(
            (plan.tempo_bpm() - 90.0).abs() < 1e-9,
            "the playhead is at the top of the song, where the tempo is 90 — got {}",
            plan.tempo_bpm()
        );
        // ⛔ **And the seconds agree with it.** A few blocks in, the playhead is
        // still a fraction of a second from the start; the end of the map would
        // put it somewhere else entirely.
        assert!(
            plan.seconds() < 2.0,
            "two beats at 90 bpm is 1.33 s, not the end of the map — got {}",
            plan.seconds()
        );
    }

    #[test]
    fn a_posted_play_is_taken_exactly_once() {
        // ⛔ `swap`, not load-then-store. Applying `record` twice is two takes.
        let mut harness = harness();
        harness.controls.play();
        block(&mut harness, 64);
        assert_eq!(harness.controls.state(), State::Playing);

        let moved = harness.controls.position();
        block(&mut harness, 64);
        assert!(
            harness.controls.position() > moved,
            "the transport did not keep rolling"
        );
    }

    #[test]
    fn the_position_published_is_the_one_that_happened() {
        // ⛔ §5: never interpolate a playhead ahead of the audio. The UI reads
        // this, not the value it asked for.
        let mut harness = harness();
        harness.controls.locate(SUBTICKS_PER_QUARTER * 4);
        block(&mut harness, 64);
        assert_eq!(harness.controls.position(), SUBTICKS_PER_QUARTER * 4);
    }

    #[test]
    fn a_stopped_transport_still_renders_so_monitoring_works() {
        // ⚠ A stopped DAW still passes input through. A callback that rendered
        // nothing while stopped would silence the thing a producer is listening
        // to while they set a level.
        let mut harness = harness();
        assert_eq!(harness.controls.state(), State::Stopped);
        let output = block(&mut harness, 64);
        assert!((output[0] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn a_loop_that_wraps_mid_block_still_fills_the_whole_buffer() {
        // ⛔ The spans are walked, so every frame of the block is written. A
        // renderer that took only the first span would leave the rest of the
        // buffer at the silence it was cleared to — a gap on every repeat.
        let mut harness = harness();
        harness.transport.play();
        harness.transport.set_loop(Some(LoopRegion {
            start: 0,
            end: 4,
            enabled: true,
        }));
        let output = block(&mut harness, 256);
        let quiet = output.iter().filter(|s| s.abs() < 1e-9).count();
        assert!(
            quiet < output.len() / 4,
            "{quiet} of {} samples were silent — the spans were not all rendered",
            output.len()
        );
    }

    #[test]
    fn nothing_is_recorded_unless_the_transport_is_recording() {
        let mut harness = harness();
        let arm = Arm::default();
        arm.set_armed(true);
        let ring = SampleRing::new(1_024);

        harness.controls.play();
        let input = vec![0.5_f32; 64];
        let mut output = vec![0.0_f32; 128];
        render_block(
            &mut harness.audio,
            &mut harness.timing,
            &mut harness.transport,
            &harness.controls,
            &harness.meters,
            &crate::taps::Taps::none(),
            Block {
                input: &input,
                input_channels: 1,
                output: &mut output,
                output_channels: 2,
            },
            Some(RecordTap {
                arm: &arm,
                ring: &ring,
            }),
            &mut crate::click::Metronome::new(),
        );
        // ⚠ Armed and rolling, but only playing. A track that recorded here
        // would overwrite the take the producer is listening back to.
        assert!(ring.is_empty(), "it recorded while playing");
    }

    #[test]
    fn the_take_is_written_from_the_input_not_from_the_mix() {
        // ⛔ Recording the output would capture the monitoring path — everything
        // else in the session along with the performance. It is the difference
        // between tracking a vocal and bouncing one.
        let mut harness = harness();
        let arm = Arm::default();
        arm.set_armed(true);
        let ring = SampleRing::new(1_024);

        harness.controls.record();
        // The graph applies 0.5 gain, so the OUTPUT is 0.25 where the input is
        // 0.5. What lands in the ring has to be the input.
        let input = vec![0.5_f32; 64];
        let mut output = vec![0.0_f32; 128];
        render_block(
            &mut harness.audio,
            &mut harness.timing,
            &mut harness.transport,
            &harness.controls,
            &harness.meters,
            &crate::taps::Taps::none(),
            Block {
                input: &input,
                input_channels: 1,
                output: &mut output,
                output_channels: 2,
            },
            Some(RecordTap {
                arm: &arm,
                ring: &ring,
            }),
            &mut crate::click::Metronome::new(),
        );

        assert_eq!(ring.len(), 64, "the take is the wrong length");
        let mut captured = vec![0.0_f32; 64];
        ring.drain(&mut captured);
        for sample in captured {
            assert!(
                (sample - 0.5).abs() < 1e-6,
                "the mix was recorded instead of the input: {sample}"
            );
        }
    }

    #[test]
    fn the_armed_input_channel_is_the_one_that_is_captured() {
        let mut harness = harness();
        let arm = Arm::default();
        arm.set_armed(true);
        arm.set_input(1);
        let ring = SampleRing::new(1_024);
        harness.controls.record();

        // Interleaved stereo: channel 0 quiet, channel 1 loud.
        let input: Vec<f32> = (0..32).flat_map(|_| [0.1_f32, 0.9_f32]).collect();
        let mut output = vec![0.0_f32; 64];
        render_block(
            &mut harness.audio,
            &mut harness.timing,
            &mut harness.transport,
            &harness.controls,
            &harness.meters,
            &crate::taps::Taps::none(),
            Block {
                input: &input,
                input_channels: 2,
                output: &mut output,
                output_channels: 2,
            },
            Some(RecordTap {
                arm: &arm,
                ring: &ring,
            }),
            &mut crate::click::Metronome::new(),
        );

        let mut captured = vec![0.0_f32; 32];
        assert_eq!(ring.drain(&mut captured), 32);
        for sample in captured {
            assert!((sample - 0.9).abs() < 1e-6, "the wrong lane: {sample}");
        }
    }

    #[test]
    fn a_device_failure_and_a_user_press_do_not_clobber_each_other() {
        // ⛔ **The Phase Gate 2 race.** cpal’s error callback runs on a
        // different thread from the one the UI posts on, and it used to `store`
        // `REQUEST_STOP` into the same slot as `play`/`record`. Whichever landed
        // second discarded the first — silently, with no counter, and only when
        // the two happened to fall in the same ~5 ms gap between blocks.
        //
        // ⚠ Watched failing: with `device_stop` folded back into `request`, the
        // play wins and the transport is left rolling on a dead device.
        let mut harness = harness();

        // The user presses play and the device dies, in the same gap.
        harness.controls.play();
        harness.controls.post_device_stop();
        block(&mut harness, 64);

        assert_eq!(
            harness.controls.state(),
            State::Stopped,
            "a failed device left the transport rolling"
        );
    }

    #[test]
    fn a_device_stop_wins_whichever_order_the_two_arrive_in() {
        // ⚠ The precedence is decided rather than raced: if the hardware has
        // gone, stopping is right whatever was asked for.
        let mut harness = harness();
        harness.controls.post_device_stop();
        harness.controls.play();
        block(&mut harness, 64);
        assert_eq!(harness.controls.state(), State::Stopped);
    }

    #[test]
    fn a_device_stop_is_taken_exactly_once() {
        // ⚠ `swap`, so the next block does not stop a transport the user has
        // since restarted — which would make *Resume* impossible to press.
        let mut harness = harness();
        harness.controls.post_device_stop();
        block(&mut harness, 64);
        assert_eq!(harness.controls.state(), State::Stopped);

        harness.controls.play();
        block(&mut harness, 64);
        assert_eq!(
            harness.controls.state(),
            State::Playing,
            "a stale device stop kept re-stopping the transport"
        );
    }

    #[test]
    fn the_xrun_counter_is_reported_and_only_the_user_clears_it() {
        let controls = Controls::default();
        assert_eq!(controls.xruns(), 0);
        controls.xruns.fetch_add(1, Ordering::Relaxed);
        controls.xruns.fetch_add(1, Ordering::Relaxed);
        assert_eq!(controls.xruns(), 2);
        controls.clear_xruns();
        assert_eq!(controls.xruns(), 0);
    }

    #[test]
    fn the_meters_are_written_by_the_plan_and_not_from_the_device_buffer() {
        // ⛔ **This test's predecessor asserted the opposite, and it was wrong.**
        // It read "meters read the buffer that goes to the device, not the
        // graph's scratch" — metering each device output lane after the render.
        // The reasoning was §5, the number drawn is the number produced, and the
        // reasoning was fine. The consequence was not: a device has two output
        // lanes, so only the master could ever be given a meter slot, and every
        // mixer strip in TASK-032 rendered a meter that could not move.
        //
        // ⚠ Metering the plan's scratch is not a step away from §5 — it is
        // where a **per-channel** level exists at all. Each tap reads the buffer
        // that channel's fader just produced, which is exactly what its strip
        // claims to be showing.
        // ⛔ **TWO tracks, and the assertion is on the SECOND.** With one
        // track this test passed against the old behaviour as well: master is
        // index 0 and the track index 1, the harness renders two output lanes,
        // and metering device lane 1 handed slot 1 the master through
        // `pan_gains(0.0) ≈ 0.707` — comfortably over the threshold. It proved
        // nothing. Index 2 is past every lane a stereo device has, so only a
        // meter fed from the plan's own scratch can move it.
        let (scheduler, audio) = schedule::channel();
        let mut mixer = crate::mixer::Mixer::new();
        let first = mixer.add(crate::mixer::ChannelKind::Track, "Vocal");
        mixer.get_mut(first).expect("exists").input = Some(0);
        mixer.get_mut(first).expect("exists").monitor = true;
        let track = mixer.add(crate::mixer::ChannelKind::Track, "Guitar");
        mixer.get_mut(track).expect("exists").input = Some(0);
        mixer.get_mut(track).expect("exists").monitor = true;
        scheduler.publish(Box::new(
            mixer
                .to_graph(64, &mut crate::mixer::NoVoices)
                .expect("builds"),
        ));

        let meters = Arc::new(Meters::new(8));
        let (timing_scheduler, timing) = schedule::channel();
        let mut harness = Harness {
            audio,
            timing,
            transport: Transport::new(48_000),
            controls: Arc::new(Controls::default()),
            meters: Arc::clone(&meters),
            _scheduler: scheduler,
            _timing: timing_scheduler,
            click: crate::click::Metronome::new(),
        };
        let _ = block(&mut harness, 64);

        // ⛔ The TRACK has a meter, not just the master. That is the whole point.
        let index = mixer.index_of(track).expect("is there");
        assert!(
            index >= 2,
            "the second track must sit past every device lane, not at {index}"
        );
        let reading = meters.drain(index);
        assert!(
            reading.is_present() && reading.peak > 0.1,
            "the second track's own meter never moved: {reading:?}"
        );
    }

    #[test]
    fn each_span_reads_its_own_slice_of_the_input() {
        // ⛔ Only the OUTPUT slice used to advance per span, so every span after
        // the first re-read the input block from sample zero: the head of the
        // block was emitted once per span and the tail never reached the output
        // at all. With monitoring on and a loop enabled, that is a stutter on
        // every repeat.
        //
        // ⚠ A constant input cannot see this — which is exactly why the existing
        // mid-block-wrap test did not. The input here is a ramp, so every frame
        // is distinguishable from every other.
        let (scheduler, audio) = schedule::channel();
        let mut builder = GraphBuilder::new();
        let source = builder.add(NodeKind::Capture { channel: 0 }, &[]);
        builder.add(NodeKind::Emit { channel: 0 }, &[source]);
        let plan = match builder.build(512) {
            Ok(plan) => Box::new(plan),
            Err(error) => panic!("the passthrough graph does not build: {error:?}"),
        };
        scheduler.publish(plan);

        let mut audio = audio;
        let mut transport = Transport::new(48_000);
        transport.play();
        transport.set_loop(Some(LoopRegion {
            start: 0,
            end: 4,
            enabled: true,
        }));
        let controls = Controls::default();
        let meters = Meters::new(2);

        #[allow(clippy::cast_precision_loss)]
        let input: Vec<f32> = (0..512).map(|frame| frame as f32).collect();
        let mut output = vec![0.0_f32; 512];
        // ⚠ A timing channel with nothing in it: this test is about the
        // input path, and a transport left at its own default is the point.
        let (_timing_scheduler, mut timing) = schedule::channel();
        render_block(
            &mut audio,
            &mut timing,
            &mut transport,
            &controls,
            &meters,
            &crate::taps::Taps::none(),
            Block {
                input: &input,
                input_channels: 1,
                output: &mut output,
                output_channels: 1,
            },
            None,
            &mut crate::click::Metronome::new(),
        );

        let wrong = output
            .iter()
            .zip(input.iter())
            .filter(|(got, want)| (*got - *want).abs() > 1e-6)
            .count();
        assert_eq!(
            wrong, 0,
            "{wrong} of 512 frames did not carry their own input — the spans \
             are re-reading the head of the block"
        );
    }

    #[test]
    fn a_locate_posted_with_a_record_still_gets_its_count_in() {
        // ⛔ `record` captures `record_from` from the position it finds and steps
        // the playhead back by the count-in, so a locate applied AFTER it moved
        // the playhead past `record_from` and the count-in was consumed inside
        // the same block. One ordinary button — "record from the selection
        // start" — posts both inside one block gap.
        let mut harness = harness();
        // ⚠ Through `Controls`, which is where the count-in now lives: the
        // transport belongs to the audio thread, and the callback reads the
        // setting at the moment it takes the record request.
        // ⚠ **One bar, as a CHOICE rather than a distance.** What a bar is
        // worth depends on the metre where recording begins, and `record` is
        // where that is known — see `CountIn`.
        harness.controls.set_count_in(CountIn::bars(1));

        harness.controls.locate(8 * SUBTICKS_PER_QUARTER);
        harness.controls.record();

        let _ = block(&mut harness, 64);
        assert_eq!(
            harness.transport.state(),
            State::CountingIn,
            "the count-in was eaten by the locate that arrived with the record"
        );
    }

    #[test]
    fn the_browsers_preview_reaches_the_output_with_the_transport_stopped() {
        // ⛔⛔ **THE HALF THAT IS EASY TO GET WRONG: NOTHING CALLING IT.**
        //
        // ▶ A preview voice with correct playback, correct looping and correct
        // reverse is worth nothing if `render_block` never mixes it. That is
        // this project's signature defect and it has shipped seven times, so
        // this drives the **real** `render_block` rather than `Preview::mix`
        // directly.
        //
        // ⚠ **Stopped, deliberately.** Auditioning happens with the transport
        // parked; a preview that only sounded while rolling would be useless
        // and would still pass a test that pressed play first.
        let mut harness = harness();
        assert_eq!(harness.transport.state(), State::Stopped);

        let quiet = block(&mut harness, 64);
        let before = quiet.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));

        let tone: std::sync::Arc<[f32]> =
            vec![0.5_f32; 4_096 * crate::preview::PREVIEW_CHANNELS].into();
        harness.controls.preview.load(tone, 48_000.0);

        let heard = block(&mut harness, 64);
        let after = heard.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
        assert!(
            after > before + 0.4,
            "the preview did not reach the output: {before:.4} before,              {after:.4} after"
        );

        // ⚠ And it must stop reaching it when stopped, or a preview would be
        // stuck under the session for the rest of the day.
        harness.controls.preview.stop();
        let silent = block(&mut harness, 64);
        let stopped = silent.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
        assert!(
            (stopped - before).abs() < 1e-6,
            "the preview kept sounding after stop: {stopped:.4}"
        );
    }
}
