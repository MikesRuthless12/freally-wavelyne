//! ⛔⛔ **MAKING A DEVICE SOUND FOR SOMEBODY WHO HAS NOT ADDED IT TO ANYTHING.**
//!
//! ▶ **The browser lists seventy-five devices by name and a line of English.**
//! Deciding between `Wavelyne Modelled Synth` and `Wavelyne Section Player` from that means adding one to a
//! track, drawing a note, pressing play, listening, deleting it, and doing the
//! same for the other. This renders the device's own
//! [`Audition`](crate::device::Audition) into a buffer instead.
//!
//! ## ⛔ Why this is rendered rather than played through the graph
//!
//! A preview device is on no track, so it is in no graph. The three ways to
//! sound one are to rebuild the graph around it, to hot-swap a device into a
//! reserved node on the audio thread, or to render it to a buffer up here where
//! allocation is allowed and hand the buffer down. ⚠ **Only the third avoids
//! both a rebuild and an allocation on the audio thread**, and it is the shape
//! `click.rs` already uses for the metronome: a voice owned by the stream,
//! mixed after the graph, sounding whether or not the transport rolls.
//!
//! ⚠ It also means the waveform the producer sees is **the samples they are
//! about to hear**, rather than a drawing of something rendered separately.

use crate::device::{
    Audition, Block, Context, NoteMessage, NoteStream, StockDevice, TimedNote, CHANNELS,
};
use crate::registry;

/// ⛔ **How big a slice to render at a time.**
///
/// ⚠ Nothing depends on this and a device must not be able to tell — that is
/// what `every_device_survives_every_block_size_at_every_extreme` is for. It is
/// here because rendering four seconds in one call would ask every device for a
/// 192 000-frame block, which is larger than any `prepare` was told to expect.
const SLICE: usize = 512;

/// ⛔ **A rendered demonstration**, ready to hand to the audio thread.
#[derive(Clone, Debug, PartialEq)]
pub struct Rendered {
    /// Interleaved stereo. ⚠ Interleaved rather than planar because this is
    /// going to a player and to a waveform, not to a device.
    pub samples: Vec<f32>,
    /// What it was rendered at.
    pub sample_rate: f64,
    /// ⛔ **The loudest sample BEFORE level-matching**, so the device's real
    /// output level is still measurable after [`Self::match_level`] has hidden
    /// it. ⚠ This is how `the_percussion_voices_are_not_level_calibrated`
    /// reports what it reports.
    pub raw_peak: f32,
}

impl Rendered {
    /// How many frames it holds.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.samples.len() / CHANNELS
    }

    /// How long it is, in seconds.
    #[must_use]
    pub fn seconds(&self) -> f64 {
        if self.sample_rate <= 0.0 {
            return 0.0;
        }
        self.frames() as f64 / self.sample_rate
    }

    /// ⛔ **Whether anything is actually audible in it.**
    ///
    /// ⚠ A device that rendered silence is the failure this whole feature
    /// exists to prevent — a producer pressing play and hearing nothing learns
    /// less than one who was told the device needs a sample first.
    #[must_use]
    pub fn is_audible(&self) -> bool {
        self.peak() > 1e-4
    }

    /// ⛔⛔ **BRING IT TO A COMMON LEVEL, so devices can be COMPARED.**
    ///
    /// ▶ **A browser audition is a comparison, not a measurement.** A producer
    /// clicking down a list is deciding which one they want; a device that
    /// happens to be 20 dB louder than the next would win that comparison on
    /// loudness alone, which is the oldest mixing mistake there is. Every
    /// sample library's preview is level-matched for the same reason.
    ///
    /// ⛔ **It also hides a real defect, so the defect is recorded rather than
    /// buried.** Measured at 48 kHz on the default settings, `Wavelyne Drums` renders its
    /// own demonstration at **52.85** — 34 dB *over* full scale — and `Wavelyne Cymbals`
    /// at 12.04, while `Wavelyne FM Percussion` arrives at 0.05 and the three synth-engine
    /// instruments sit around 0.31. The trims are applied and working; the
    /// modelled voices underneath them are simply not calibrated against each
    /// other or against full scale. ⚠ [`Self::raw_peak`] keeps the true number
    /// after this has run, and the CHANGELOG carries the measurements.
    ///
    /// ⚠ Silence is left alone rather than amplified to the target: a device
    /// that rendered nothing must keep rendering nothing, so
    /// [`Self::is_audible`] can still tell.
    pub fn match_level(&mut self, target: f32) {
        let peak = self.peak();
        if peak <= 1e-6 || target <= 0.0 {
            return;
        }
        let gain = target / peak;
        for sample in &mut self.samples {
            *sample *= gain;
        }
    }

    /// The loudest sample in it, absolute.
    #[must_use]
    pub fn peak(&self) -> f32 {
        self.samples
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
    }
}

/// ⛔⛔ **RENDER `type_id`'S OWN DEMONSTRATION.**
///
/// `None` when the device is not in the roster, is not built, or declares no
/// audition — a sampler with nothing loaded, or an effect, which has no note to
/// play. ⚠ **Those are answers rather than failures** and the caller is
/// expected to say which one it is.
///
/// ⚠ **Off the audio thread.** This builds a device, allocates a buffer several
/// seconds long, and runs the device over all of it.
///
/// ⛔ **Level-matched**, and that is deliberate: see [`Rendered::match_level`].
#[must_use]
pub fn render(type_id: &str, sample_rate: f64) -> Option<Rendered> {
    let spec = registry::find(type_id)?;
    let audition = spec.audition?;
    let mut device = registry::build(type_id, sample_rate, SLICE)?;
    let mut rendered = render_device(device.as_mut(), audition, sample_rate);
    rendered.match_level(AUDITION_PEAK);
    Some(rendered)
}

/// ⛔⛔ **ONE NOTE ON A TIMELINE, FOR RENDERING A WHOLE `.mid`.**
///
/// ▶ `build-explorer-prompts.md` § 4A: a `.mid` in the browser *"plays with a
/// 'default' sound like in Ableton"*. That means a sequence, not a
/// demonstration — [`Audition`] describes one note held for a while, which is
/// the wrong shape for a file with two hundred of them.
///
/// ⚠ **Frames, not seconds.** The caller converts once, against the rate it is
/// rendering at, so this type cannot be handed a time in the wrong unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SequencedNote {
    /// When it sounds, in frames from the start.
    pub frame: usize,
    /// How long it sounds for, in frames. ⚠ At least one.
    pub frames: usize,
    /// MIDI key.
    pub note: u8,
    /// MIDI velocity, 1–127.
    pub velocity: u8,
    /// ⛔ **Its own pan**, −100 (hard left) to 100, zero the middle — TASK-398C,
    /// a note's `pan` (the Pattern Rack's graph). ⚠ Zero for a `.mid`, which
    /// has nowhere to keep one per note.
    pub pan: i8,
    /// ⛔ **Its own fine pitch, in cents**, −100 to 100, zero in tune —
    /// TASK-398C, a note's `fine`.
    pub fine: i8,
}

/// ⛔⛔ **RENDER A SEQUENCE OF NOTES THROUGH A DEVICE.**
///
/// ▶ [`render_device`]'s sibling. That one plays a device's own single-note
/// demonstration; this one plays a piece of music through it, and it is what a
/// `.mid` preview is.
///
/// ⛔⛔ **`tail_frames` IS NOT DECORATION, IT IS THE BUG FMM SHIPPED TWICE.**
/// ▶ TASK-093: *"the playhead marker must sit over the note being heard, all
/// the way to the end"*, got wrong once by drawing to the bar line and once by
/// **rendering a longer buffer than the clip**. A release tail is real sound
/// and has to be rendered — but the caller has to know the buffer is longer
/// than the music, or the playhead divides by the wrong total and lags behind
/// every note it is supposed to be sitting on. So the tail is asked for
/// explicitly and [`Rendered::frames`] is honestly the whole buffer; the clip's
/// own length stays the caller's number.
///
/// ⚠ **Off the audio thread**, like everything else in this module.
#[must_use]
pub fn render_sequence(
    device: &mut dyn StockDevice,
    notes: &[SequencedNote],
    music_frames: usize,
    tail_frames: usize,
    sample_rate: f64,
) -> Rendered {
    device.reset();

    let frames = music_frames.saturating_add(tail_frames);
    let mut samples = vec![0.0_f32; frames * CHANNELS];
    if frames == 0 {
        return Rendered {
            samples,
            sample_rate,
            raw_peak: 0.0,
        };
    }
    let mut scratch = vec![0.0_f64; SLICE * CHANNELS];
    let mut notes_out = vec![
        TimedNote {
            frame: 0,
            message: NoteMessage::AllOff,
        };
        crate::device::MAX_BLOCK_NOTES
    ];

    // ⛔ **The end of the render changes the pedal** (Freally MIDI Master's
    // review, 2026-10-12): a piano that rings a released note out
    // (`NoteMessage::ChangePedal`) was still loud when the file stopped, so it
    // ended on a cut. A quarter-second out its dampers fall and it ends on
    // silence. Nothing else hears it.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let damp_at = frames.saturating_sub((0.25 * sample_rate) as usize);

    let mut at = 0;
    while at < frames {
        let take = SLICE.min(frames - at);

        // ⛔ **Both edges are placed by frame WITHIN the slice.** A note-on
        // rounded to the top of its 512-frame block is up to 11 ms early at
        // 48 kHz, which is audible as a sloppy groove — and it would make every
        // note in the preview land on a 512-frame grid the file never had.
        let mut input: Vec<TimedNote> = Vec::new();
        for note in notes {
            if note.frame >= at && note.frame < at + take {
                input.push(TimedNote {
                    #[allow(clippy::cast_possible_truncation)]
                    frame: (note.frame - at) as u32,
                    // ⛔ TASK-398C: struck with its own pan and fine pitch,
                    // as the arrangement strikes it.
                    message: NoteMessage::on_with(
                        note.note,
                        f32::from(note.velocity) / 127.0,
                        note.pan,
                        note.fine,
                    ),
                });
            }
            let off = note.frame.saturating_add(note.frames.max(1));
            if off >= at && off < at + take {
                input.push(TimedNote {
                    #[allow(clippy::cast_possible_truncation)]
                    frame: (off - at) as u32,
                    message: NoteMessage::off(note.note),
                });
            }
        }
        // ⚠ After the notes, so the sort below keeps it behind an Off at its
        // frame: the note let go there is damped too.
        if damp_at >= at && damp_at < at + take {
            input.push(TimedNote {
                #[allow(clippy::cast_possible_truncation)]
                frame: (damp_at - at) as u32,
                message: NoteMessage::ChangePedal,
            });
        }
        // ⚠ **Sorted within the slice.** Two notes on the same key, one ending
        // exactly where the next begins, must arrive off-then-on — the other
        // order retriggers and is immediately silenced.
        input.sort_by_key(|timed| {
            (
                timed.frame,
                match timed.message {
                    NoteMessage::Off { .. } => 0_u8,
                    _ => 1,
                },
            )
        });

        let context = Context {
            sample_rate,
            rolling: false,
            ..Context::default()
        };

        {
            let mut stream = NoteStream::new(&input, &mut notes_out, take, context);
            device.process_notes(&mut stream);
        }

        scratch.fill(0.0);
        {
            let mut block =
                Block::split_with_notes(&mut scratch[..take * CHANNELS], &input, context);
            device.process(&mut block);
        }

        for frame in 0..take {
            let left = scratch[frame];
            let right = scratch[take + frame];
            #[allow(clippy::cast_possible_truncation)]
            {
                samples[(at + frame) * CHANNELS] = left as f32;
                samples[(at + frame) * CHANNELS + 1] = right as f32;
            }
        }

        at += take;
    }

    let raw_peak = samples
        .iter()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    Rendered {
        samples,
        sample_rate,
        raw_peak,
    }
}

/// ⛔⛔ **RUN A BUFFER OF AUDIO THROUGH ONE DEVICE, OFFLINE AND IN PLACE.**
///
/// ▶ **This is what makes a rendered clip sound like the track it came from.**
/// TASK-099A: *"the audio effects after it in the chain are part of the sound —
/// a render that took the instrument's raw output and dropped the reverb the
/// producer put on it would not be a render of what they hear."*
///
/// ⛔ **It is not a second renderer.** `DeviceRack::process` is the audio
/// thread's door and may not be opened from here — it takes a `Context` from a
/// live plan and a planar scratch the graph owns. This is the same block loop
/// [`render_sequence`] already runs, with notes taken out, and it lives beside
/// it so there is one offline loop rather than one per caller.
///
/// # ⛔⛔ THE DEVICE'S OWN LATENCY IS TAKEN OFF THE FRONT
///
/// ⚠ **A linear-phase EQ delays what it is given by two thousand samples**, and
/// a live graph pays that back through `pdc`. There is no graph here and
/// nothing to align against, so an uncompensated render would put a clip's
/// first transient 40 ms after the bar line it is drawn on — silently, and
/// worse for every device the producer adds.
///
/// ▶ So the buffer is shifted left by [`StockDevice::latency_samples`] and
/// zero-filled at the end. ⛔ **The caller must hand over a buffer with a tail
/// on it** — see `wavelyne_app::clipconvert::TAIL_SECONDS` — or the shift eats the
/// end of the music instead of the silence after it.
///
/// ⛔ **Where in the project a render is happening**, so a synced device is
/// told the truth.
///
/// ⚠ **Three fields and no more.** Everything else a `Context` carries either
/// does not apply offline (`rolling`, the meters) or has a defensible default.
/// ▶ A struct rather than three arguments because the order of three numbers is
/// the kind of thing that gets swapped in a refactor and compiles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// The session tempo where the clip sits.
    pub tempo_bpm: f64,
    /// Ticks per quarter note.
    pub ppq: u32,
    /// Where the clip starts, in the project's ticks.
    pub playhead_ticks: u64,
}

/// # ⛔⛔ THE SESSION'S TEMPO, NOT A DEFAULT
///
/// ▶ **Found by `/code-review`.** The first draft built its `Context` as
/// `Context { sample_rate, rolling: false, ..Context::default() }`, which
/// supplies **120 BPM, 4/4, ppq 960 and a playhead at zero** — so a producer at
/// 174 BPM rendering a clip through a tempo-synced delay got the delay running
/// at 120. The rendered audio did not match what they heard on playback, which
/// is the one claim this whole path makes.
///
/// ⚠ **So the caller passes what the project says**, and the type makes it
/// impossible to forget: `tempo_bpm`, `ppq` and `playhead_ticks` are arguments
/// rather than defaults.
///
/// ⚠ `samples` is interleaved stereo, `CHANNELS` per frame, and is both the
/// input and the output.
pub fn through(device: &mut dyn StockDevice, samples: &mut [f32], sample_rate: f64, at: Placed) {
    let frames = samples.len() / CHANNELS;
    if frames == 0 {
        return;
    }
    device.reset();

    let mut scratch = vec![0.0_f64; SLICE * CHANNELS];
    let context = Context {
        sample_rate,
        tempo_bpm: at.tempo_bpm,
        ppq: at.ppq,
        playhead_ticks: at.playhead_ticks,
        // ⚠ **Not rolling**, and that is honest: this is an offline render, the
        // transport is not running, and a device gated on it should behave as it
        // does when the producer is not playing.
        rolling: false,
        ..Context::default()
    };

    let mut cursor = 0;
    while cursor < frames {
        let take = SLICE.min(frames - cursor);

        // ⚠ **Interleaved in, planar out** — `Block::split` takes the left
        // channel then the right, which is the shape every device reads.
        for frame in 0..take {
            scratch[frame] = f64::from(samples[(cursor + frame) * CHANNELS]);
            scratch[take + frame] = f64::from(samples[(cursor + frame) * CHANNELS + 1]);
        }
        // ⚠ The unused end of the scratch is left alone: `split` is given only
        // `take * CHANNELS` of it, so a shorter final slice cannot read stale
        // samples from the slice before it.
        {
            let mut block = Block::split(&mut scratch[..take * CHANNELS], context);
            device.process(&mut block);
        }
        for frame in 0..take {
            #[allow(clippy::cast_possible_truncation)]
            {
                samples[(cursor + frame) * CHANNELS] = scratch[frame] as f32;
                samples[(cursor + frame) * CHANNELS + 1] = scratch[take + frame] as f32;
            }
        }

        cursor += take;
    }

    // ⛔ **The compensation.** See the note above.
    let latency = device.latency_samples() as usize;
    if latency > 0 && latency < frames {
        samples.copy_within(latency * CHANNELS.., 0);
        let kept = (frames - latency) * CHANNELS;
        samples[kept..].fill(0.0);
    }
}

/// ⛔ **What every demonstration is brought to**, as a linear peak.
///
/// ⚠ −6 dBFS: loud enough to hear on a laptop speaker, with headroom left so
/// a producer auditioning device after device is never startled.
pub const AUDITION_PEAK: f32 = 0.5;

/// ⛔ **The same, for a device somebody already built and set up.**
///
/// ▶ Kept separate so a sampler with a file loaded, or a rack a producer has
/// edited, can be demonstrated by the thing it actually is rather than by a
/// fresh copy at its defaults.
#[must_use]
pub fn render_device(
    device: &mut dyn StockDevice,
    audition: Audition,
    sample_rate: f64,
) -> Rendered {
    device.reset();

    let frames = audition.frames(sample_rate);
    // ⚠ Where the key comes back up, in frames from the start.
    let release = ((f64::from(audition.hold_ms) / 1_000.0) * sample_rate).round() as usize;

    let mut samples = vec![0.0_f32; frames * CHANNELS];
    // ⚠ Planar, because that is the shape `Block::split` takes; interleaved on
    // the way out, because that is the shape a player and a waveform take.
    let mut scratch = vec![0.0_f64; SLICE * CHANNELS];
    // ⚠ A note device's output buffer. An instrument writes nothing here —
    // it reads the notes off the block instead — but `process_notes` takes
    // one, and `Wavelyne Instrument Rack` and `Wavelyne Section Player` do pass notes through to their engines.
    let mut notes_out = vec![
        TimedNote {
            frame: 0,
            message: NoteMessage::AllOff,
        };
        crate::device::MAX_BLOCK_NOTES
    ];

    let mut at = 0;
    while at < frames {
        let take = SLICE.min(frames - at);

        // ⛔ **The note-on at the very first frame, the note-off at the hold.**
        // Both are placed by frame within their slice rather than at the top of
        // it, so a short hold is the length it says it is.
        let mut input: Vec<TimedNote> = Vec::new();
        if at == 0 {
            input.push(TimedNote {
                frame: 0,
                // ⚠ The registry stores MIDI velocity because that is what a
                // spec is written in; the device wants `0.0 ..= 1.0`.
                message: NoteMessage::on(audition.note, f32::from(audition.velocity) / 127.0),
            });
        }
        if release >= at && release < at + take {
            #[allow(clippy::cast_possible_truncation)]
            input.push(TimedNote {
                frame: (release - at) as u32,
                message: NoteMessage::off(audition.note),
            });
        }

        let context = Context {
            sample_rate,
            // ⚠ **Not rolling.** A demonstration is exactly the case of a
            // producer auditioning with the transport stopped, and a device
            // that behaves differently while rolling should demonstrate the
            // stopped behaviour, which is the one they are in.
            rolling: false,
            ..Context::default()
        };

        {
            let mut stream = NoteStream::new(&input, &mut notes_out, take, context);
            device.process_notes(&mut stream);
        }

        // ⚠ **Cleared every slice.** An instrument writes over its lanes, but
        // one that only adds into them would otherwise accumulate the previous
        // slice's tail on top of this one.
        scratch.fill(0.0);
        {
            // ⚠ `take * CHANNELS`, so a short final slice is a short block
            // rather than one padded with silence the device would render into.
            let mut block =
                Block::split_with_notes(&mut scratch[..take * CHANNELS], &input, context);
            device.process(&mut block);
        }

        for frame in 0..take {
            let left = scratch[frame];
            let right = scratch[take + frame];
            #[allow(clippy::cast_possible_truncation)]
            {
                samples[(at + frame) * CHANNELS] = left as f32;
                samples[(at + frame) * CHANNELS + 1] = right as f32;
            }
        }

        at += take;
    }

    let raw_peak = samples
        .iter()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    Rendered {
        samples,
        sample_rate,
        raw_peak,
    }
}

#[cfg(test)]
mod through_tests {
    use super::*;

    /// ⛔ **A device with a known answer**, so the loop is what is under test
    /// rather than somebody's compressor.
    ///
    /// ⚠ It **doubles** what it is given and **delays by `latency`**, which is
    /// what a real latent device does — declaring a delay it does not apply
    /// would make the compensation look right while eating real audio.
    struct Twice {
        latency: u32,
        /// The samples held back from the previous block, per channel.
        held: [Vec<f64>; CHANNELS],
    }

    impl Twice {
        fn new(latency: u32) -> Self {
            Self {
                latency,
                held: [vec![0.0; latency as usize], vec![0.0; latency as usize]],
            }
        }
    }

    impl StockDevice for Twice {
        fn spec(&self) -> &'static crate::device::DeviceSpec {
            &registry::ALL[0]
        }
        fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {}
        fn set_param(&mut self, _index: usize, _value: f64) {}
        fn param(&self, _index: usize) -> f64 {
            0.0
        }
        fn latency_samples(&self) -> u32 {
            self.latency
        }
        fn reset(&mut self) {
            for channel in &mut self.held {
                channel.fill(0.0);
            }
        }
        fn process(&mut self, block: &mut Block<'_>) {
            let frames = block.frames();
            for channel in 0..CHANNELS {
                let samples = &mut block.lanes[channel];
                for frame in 0..frames {
                    let input = samples[frame] * 2.0;
                    let held = &mut self.held[channel];
                    if held.is_empty() {
                        samples[frame] = input;
                    } else {
                        samples[frame] = held.remove(0);
                        held.push(input);
                    }
                }
            }
        }
    }

    /// A placement for the tests that are not about placement.
    fn anywhere() -> Placed {
        Placed {
            tempo_bpm: 120.0,
            ppq: 960,
            playhead_ticks: 0,
        }
    }

    /// ⛔⛔ **THE PROJECT'S TEMPO REACHES THE DEVICE.**
    ///
    /// ▶ **Found by `/code-review`.** The context was built from
    /// `Context::default()`, which says **120 BPM** — so a producer at 174
    /// rendering through a tempo-synced delay got the delay running at 120, and
    /// the rendered audio did not match what they heard on playback.
    ///
    /// ⚠ **Asserted from inside `process`**, because that is the only place the
    /// question is answerable: whatever the caller passed is what the device is
    /// handed, or it is not.
    #[test]
    fn the_context_carries_the_placement_it_was_given() {
        struct Watcher {
            seen: std::sync::Arc<std::sync::Mutex<Vec<(f64, u32, u64)>>>,
        }

        impl StockDevice for Watcher {
            fn spec(&self) -> &'static crate::device::DeviceSpec {
                &registry::ALL[0]
            }
            fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {}
            fn set_param(&mut self, _index: usize, _value: f64) {}
            fn param(&self, _index: usize) -> f64 {
                0.0
            }
            fn latency_samples(&self) -> u32 {
                0
            }
            fn reset(&mut self) {}
            fn process(&mut self, block: &mut Block<'_>) {
                if let Ok(mut seen) = self.seen.lock() {
                    seen.push((
                        block.context.tempo_bpm,
                        block.context.ppq,
                        block.context.playhead_ticks,
                    ));
                }
            }
        }

        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut device = Watcher {
            seen: std::sync::Arc::clone(&seen),
        };
        let mut samples = vec![0.0_f32; 1_024 * CHANNELS];
        let placed = Placed {
            tempo_bpm: 174.0,
            ppq: 480,
            playhead_ticks: 7_680,
        };

        through(&mut device, &mut samples, 48_000.0, placed);

        let seen = match seen.lock() {
            Ok(seen) => seen.clone(),
            Err(_) => panic!("the watcher was poisoned"),
        };
        assert!(!seen.is_empty(), "the device was never handed a block");
        for (tempo, ppq, playhead) in seen {
            assert!(
                (tempo - 174.0).abs() < f64::EPSILON,
                "the device was told {tempo} BPM"
            );
            assert_eq!(ppq, 480);
            assert_eq!(playhead, 7_680);
        }
    }

    /// A buffer whose left channel counts up from 1, so a shift is visible.
    fn ramp(frames: usize) -> Vec<f32> {
        let mut samples = vec![0.0_f32; frames * CHANNELS];
        for frame in 0..frames {
            #[allow(clippy::cast_precision_loss)]
            {
                samples[frame * CHANNELS] = (frame + 1) as f32;
                samples[frame * CHANNELS + 1] = -((frame + 1) as f32);
            }
        }
        samples
    }

    #[test]
    fn a_buffer_comes_back_changed_by_the_device() {
        let mut samples = ramp(1_000);
        through(&mut Twice::new(0), &mut samples, 48_000.0, anywhere());
        assert!((samples[0] - 2.0).abs() < 1e-5, "left was {}", samples[0]);
        assert!((samples[1] + 2.0).abs() < 1e-5, "right was {}", samples[1]);
        // ⚠ Both channels, and the last frame too: a loop that processed only
        // the first slice would pass on frame zero alone.
        let last = 999 * CHANNELS;
        assert!((samples[last] - 2_000.0).abs() < 1e-2, "{}", samples[last]);
    }

    /// ⛔⛔ **THE COMPENSATION, WATCHED.** Remove the shift at the end of
    /// [`through`] and this reports the first sample as zero.
    #[test]
    fn a_latent_device_does_not_move_the_music_later() {
        let mut samples = ramp(1_000);
        through(&mut Twice::new(64), &mut samples, 48_000.0, anywhere());
        assert!(
            (samples[0] - 2.0).abs() < 1e-5,
            "frame zero came back as {} — the device's own latency is still in it",
            samples[0]
        );
        // ⚠ **And the shift is exactly the declared figure**, not approximately
        // it: frame one must be the second sample doubled.
        assert!(
            (samples[CHANNELS] - 4.0).abs() < 1e-5,
            "{}",
            samples[CHANNELS]
        );
    }

    /// ⚠ The end is silence rather than whatever was there before the shift.
    #[test]
    fn the_shift_leaves_silence_behind_it_rather_than_stale_samples() {
        let mut samples = ramp(1_000);
        through(&mut Twice::new(64), &mut samples, 48_000.0, anywhere());
        for sample in &samples[(1_000 - 64) * CHANNELS..] {
            assert!(sample.abs() < 1e-6, "the tail holds {sample}");
        }
    }

    #[test]
    fn an_empty_buffer_is_answered_rather_than_indexed_past() {
        let mut samples: Vec<f32> = Vec::new();
        through(&mut Twice::new(0), &mut samples, 48_000.0, anywhere());
        assert!(samples.is_empty());
    }

    /// ⚠ A device claiming more latency than the buffer holds must not shift at
    /// all — the alternative is a buffer of silence and no way to tell why.
    #[test]
    fn a_latency_longer_than_the_buffer_leaves_it_alone() {
        let mut samples = ramp(32);
        through(&mut Twice::new(4_096), &mut samples, 48_000.0, anywhere());
        assert_eq!(samples.len(), 32 * CHANNELS);
    }
}
