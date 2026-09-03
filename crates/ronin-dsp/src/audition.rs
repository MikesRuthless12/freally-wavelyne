//! ⛔⛔ **MAKING A DEVICE SOUND FOR SOMEBODY WHO HAS NOT ADDED IT TO ANYTHING.**
//!
//! ▶ **The browser lists seventy-five devices by name and a line of English.**
//! Deciding between `Crucible` and `Muster` from that means adding one to a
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
    /// buried.** Measured at 48 kHz on the default settings, `Skin` renders its
    /// own demonstration at **52.85** — 34 dB *over* full scale — and `Bronze`
    /// at 12.04, while `Sideband` arrives at 0.05 and the three synth-engine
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
                    message: NoteMessage::On {
                        note: note.note,
                        velocity: f32::from(note.velocity) / 127.0,
                    },
                });
            }
            let off = note.frame.saturating_add(note.frames.max(1));
            if off >= at && off < at + take {
                input.push(TimedNote {
                    #[allow(clippy::cast_possible_truncation)]
                    frame: (off - at) as u32,
                    message: NoteMessage::Off { note: note.note },
                });
            }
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
    // one, and `Quiver` and `Muster` do pass notes through to their engines.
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
                message: NoteMessage::On {
                    note: audition.note,
                    // ⚠ The registry stores MIDI velocity because that is what
                    // a spec is written in; the device wants `0.0 ..= 1.0`.
                    velocity: f32::from(audition.velocity) / 127.0,
                },
            });
        }
        if release >= at && release < at + take {
            #[allow(clippy::cast_possible_truncation)]
            input.push(TimedNote {
                frame: (release - at) as u32,
                message: NoteMessage::Off {
                    note: audition.note,
                },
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
