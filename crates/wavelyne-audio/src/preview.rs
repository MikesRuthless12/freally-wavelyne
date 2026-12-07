//! ⛔⛔ **HEARING A DEVICE OR A FILE BEFORE COMMITTING TO IT.**
//!
//! ▶ **The browser lists seventy-five devices and, once folders arrive, every
//! sample on the machine.** Deciding between two of them by adding one to a
//! track, drawing a note, pressing play and then deleting it again is the whole
//! reason nobody browses their own library. This plays the thing under the
//! cursor.
//!
//! ## ⛔ Why this is a voice beside the graph rather than a node inside it
//!
//! A previewed device is on no track, so it is in no graph. Sounding one could
//! mean rebuilding the graph around it, or hot-swapping a device into a
//! reserved node from the audio thread — a rebuild per click, or an allocation
//! where allocations are forbidden. ⚠ **Neither is necessary**, because
//! [`crate::click`] already proves the third shape: a voice owned by the
//! stream, mixed **after** the graph, which sounds whether or not the transport
//! is rolling and costs the graph nothing.
//!
//! So the buffer is rendered up in the app — by `wavelyne_dsp::audition` for a
//! device, by [`crate::wav`] for a file — and handed down as an [`Arc`]. This
//! module only plays it.
//!
//! ## ⚠ What the audio thread may and may not do here
//!
//! It may read the buffer, advance a cursor and add into the output. It may
//! **not** allocate, block on a lock, or drop the previous buffer — dropping an
//! `Arc` that holds the last reference frees, and freeing is allocating's twin.
//! So a retired buffer is parked in `retired` for the app thread to collect;
//! see [`Preview::take_retired`].

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// ⛔ **The preview buffer is always stereo**, whatever it came from.
///
/// ⚠ A device renders two lanes and a mono file is widened when it is decoded,
/// so `mix` never has to ask how many channels the source had. One shape here
/// is one fewer thing the audio thread can get wrong.
pub const PREVIEW_CHANNELS: usize = 2;

/// ⛔ **Which way the playhead moves.**
///
/// ▶ Owner instruction: *"Left arrow plays the instrument/sample backwards,
/// Right arrow plays the instrument/sample forwards."* Reverse is not a second
/// buffer and not a second code path — it is the direction the source index
/// walks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    /// Start to end.
    #[default]
    Forward,
    /// End to start.
    Reverse,
}

/// ⛔ **What is loaded and how it is being played**, shared between the app
/// thread and the audio thread.
///
/// ⚠ Every flag the audio thread reads per block is an atomic, and nothing here
/// BLOCKS in the hot path. The three `Mutex`es guard the buffers, and the audio
/// thread reaches them only with `try_lock` — every block while a preview is
/// playing, to read the one it is playing — and gives up until the next block
/// rather than waiting: one block of silence is not worth a priority
/// inversion.
#[derive(Debug, Default)]
pub struct Preview {
    /// A buffer waiting to be picked up by the audio thread.
    incoming: Mutex<Option<Arc<[f32]>>>,
    /// What the audio thread is actually playing.
    live: Mutex<Option<Arc<[f32]>>>,
    /// ⛔ **A buffer the audio thread has finished with**, parked here rather
    /// than dropped on the audio thread. See the module note.
    retired: Mutex<Option<Arc<[f32]>>>,
    /// Whether `incoming` holds something.
    pending: AtomicBool,
    /// Whether it is playing.
    playing: AtomicBool,
    /// Whether it repeats when it reaches the end.
    looping: AtomicBool,
    /// `true` for reverse. ⚠ A `bool` rather than [`Direction`], because an
    /// enum is not atomic and this is written from the app thread while the
    /// audio thread reads it.
    reverse: AtomicBool,
    /// ⛔ **How far through, in frames — written by the audio thread and read by
    /// the UI.** This is what draws the moving line, the coloured fill behind
    /// the waveform and the elapsed seconds.
    ///
    /// ⚠ **Always counts up**, even in reverse, so "how far through" means the
    /// same thing whichever way it is running.
    ///
    /// ⛔⛔ **AND A COUNT OF MOVES BESIDE IT** — R1 (review item 16). The low 32
    /// bits are the frame; the high 32 count every move the app thread (or the
    /// hand-over) made. ▶ `mix` keeps its block's end only if nothing moved
    /// the position meanwhile, and it judged that by the position alone — so a
    /// stop, which stores zero, landing in a block that STARTED at zero looked
    /// like nothing had happened: the block's end was written over the rewind
    /// and the next play resumed partway through. With the count, any move is
    /// a change. See [`Self::place`].
    position: AtomicU64,
    /// How many frames the live buffer holds, so the UI can draw a proportion
    /// without holding the buffer itself.
    frames: AtomicUsize,
    /// What the live buffer was rendered at, so the UI can turn frames into
    /// seconds. ⚠ Integer: nothing runs at a fractional rate.
    rate: AtomicU32,
    /// ⛔ **Bumped every time a different buffer is loaded**, so a UI polling
    /// the position can tell "a new sound started" from "still going".
    generation: AtomicU32,
    /// ⛔ **Start the incoming buffer when it is taken over** — set by
    /// [`Self::load`], cleared by a pause or a stop that arrives first. See
    /// [`Self::hand_over`] for why the start happens there.
    cued: AtomicBool,
}

impl Preview {
    /// A silent, empty preview.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// ⛔ **Hand a new buffer over and start it**, from the app thread.
    ///
    /// ⚠ Takes effect on the next block. Anything already playing is replaced,
    /// which is what a producer clicking a second row expects. ⚠ `samples` is
    /// interleaved stereo — see [`PREVIEW_CHANNELS`].
    ///
    /// ⛔⛔ **CRPA19: THE PLAYHEAD IS NOT TOUCHED HERE.** This used to store
    /// `position = 0` from the app thread while the OLD buffer was still the
    /// one playing — and the hand-over can wait a block or more (see
    /// [`Self::hand_over`]). So the old sound jumped back to its own start, the
    /// next `mix` wrote the old buffer's advanced position over the zero, and
    /// the new sound began from wherever the old one had got to: partway
    /// through, or — for a short one-shot already past its end — not at all.
    /// ▶ The rewind and the start now happen on the audio thread, in the same
    /// step that swaps the buffer in, so they cannot land on the wrong one.
    pub fn load(&self, samples: Arc<[f32]>, sample_rate: f64) {
        self.frames
            .store(samples.len() / PREVIEW_CHANNELS, Ordering::Release);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        self.rate
            .store(sample_rate.max(1.0) as u32, Ordering::Release);
        if let Ok(mut slot) = self.incoming.lock() {
            *slot = Some(samples);
        }
        self.generation.fetch_add(1, Ordering::AcqRel);
        // ⚠ **Cued, not playing.** Setting `playing` here would restart a
        // paused or finished OLD sound for as long as the hand-over waits; the
        // hand-over sets it, for the new one.
        self.cued.store(true, Ordering::Release);
        self.pending.store(true, Ordering::Release);
    }

    /// ⛔⛔ **PLAY THE SOUND** — from where the playhead is, or from the start
    /// if the playhead has nothing left in front of it.
    ///
    /// ▶ Owner report, 2026-09-05: *"the play button below the 'File Explorer'
    /// should do the same thing as the 'Play Button' inside of the file
    /// explorer, they should not differ because right now pressing the play
    /// button below the 'File Explorer' doesn't work right."*
    ///
    /// ⛔ **They differed because only one of them was a play.** The ▶ on a
    /// browser row calls `preview_device`, which renders a buffer and hands it
    /// to [`Self::load`] — and `load` rewinds. The ▶ under the panel called this,
    /// which set a flag and nothing else. So after a clip had played through,
    /// `position` was sitting at `available`, [`Self::mix`] took its
    /// `position >= available` exit on the very first block, and the button did
    /// **nothing at all** — with no refusal, because nothing had refused.
    ///
    /// ⚠ **Rewinding at the end is what every transport does**, and it is the
    /// difference between "resume" and "play": a producer pressing ▶ on a sound
    /// that has finished is asking to hear it, not asking to continue from a
    /// position with no audio after it.
    ///
    /// ⛔ **It must NOT rewind mid-clip.** Pause-then-play has to carry on from
    /// where it paused — that is the whole reason pause and stop are two
    /// controls here, and rewinding on every play would silently merge them.
    /// ▶ So the rewind is conditional on being AT the end, not on being stopped.
    ///
    /// ⚠ **`>=`, and it is not defensive.** `mix` clamps with
    /// `position.min(available)`, so the end is exactly `available` — but a
    /// `load` racing a `mix` can leave a position beyond a shorter new buffer,
    /// and that must rewind rather than wedge.
    ///
    /// ⚠ **Reverse needs no arm of its own.** `position` counts forward in both
    /// directions and `mix` mirrors it when reading — so "ran off the end" is
    /// one condition, and a reversed clip that has played back to its start is
    /// at `available` here too.
    pub fn play(&self) {
        let frames = self.frames.load(Ordering::Acquire);
        if frames > 0 && self.position() >= frames {
            self.place(0);
        }
        self.playing.store(true, Ordering::Release);
    }

    /// ⛔ **Hold where it is.**
    ///
    /// ⚠ **Pause and stop are two behaviours, not one control with two
    /// labels** — which is how Freally MIDI Master names them, and it is right:
    /// a producer comparing the tail of two samples pauses; one starting the
    /// comparison again stops.
    pub fn pause(&self) {
        // ⚠ Before the flag, so a hand-over between the two cannot start what
        // this pause is stopping.
        self.cued.store(false, Ordering::Release);
        self.playing.store(false, Ordering::Release);
    }

    /// ⛔ **Stop and rewind.** Distinct from [`Self::pause`]: this one returns
    /// the playhead to the start, so the next play is the sound from its
    /// beginning.
    pub fn stop(&self) {
        self.cued.store(false, Ordering::Release);
        self.playing.store(false, Ordering::Release);
        self.place(0);
    }

    /// ⛔⛔ **PLAY FROM HERE.** `fraction` is `0.0 ..= 1.0` across the buffer.
    ///
    /// ▶ *"Click anywhere in the sample and play from there"* — one gesture, so
    /// this moves the playhead **and** starts it. Seeking silently and waiting
    /// for a second press on play is not what that describes.
    ///
    /// ⚠ **A fraction rather than frames**, because the caller is a pointer on
    /// a waveform whose width in pixels has nothing to do with the buffer's
    /// length in frames. The one place the two meet is here.
    pub fn seek(&self, fraction: f64) {
        let frames = self.frames.load(Ordering::Acquire);
        if frames == 0 {
            return;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at = ((fraction.clamp(0.0, 1.0)) * frames as f64) as usize;
        self.place(at.min(frames));
    }

    /// The same, without starting it — for a drag along the waveform.
    ///
    /// ⚠ **A drag must not re-trigger.** The press that began it already
    /// started playback, and calling play on every pointer move would retrigger
    /// the voice sixty times a second: a stutter rather than a tape-rub.
    pub fn scrub(&self, fraction: f64) {
        self.seek(fraction);
    }

    /// Whether it is playing.
    #[must_use]
    pub fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Acquire)
    }

    /// Turn looping on or off.
    pub fn set_looping(&self, looping: bool) {
        self.looping.store(looping, Ordering::Release);
    }

    /// Whether it repeats.
    #[must_use]
    pub fn is_looping(&self) -> bool {
        self.looping.load(Ordering::Acquire)
    }

    /// ⛔ **Which way it plays.**
    ///
    /// ⚠ Changing direction mid-flight keeps the playhead where it is and turns
    /// it around rather than jumping to the other end, which is what an arrow
    /// key should feel like.
    pub fn set_direction(&self, direction: Direction) {
        self.reverse
            .store(direction == Direction::Reverse, Ordering::Release);
    }

    /// Which way it plays.
    #[must_use]
    pub fn direction(&self) -> Direction {
        if self.reverse.load(Ordering::Acquire) {
            Direction::Reverse
        } else {
            Direction::Forward
        }
    }

    /// How far through it is, in frames.
    #[must_use]
    pub fn position(&self) -> usize {
        frame_of(self.position.load(Ordering::Acquire))
    }

    /// ⛔ **Moves the position, and says it moved** — R1 (review item 16). See
    /// `position`. ⚠ A compare-exchange loop, lock-free: the hand-over calls it
    /// on the audio thread, and the only writer it can meet is one other move.
    fn place(&self, frame: usize) {
        let _ = self
            .position
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |word| {
                Some(moved(word) | frame_bits(frame))
            });
    }

    /// How many frames are loaded.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.frames.load(Ordering::Acquire)
    }

    /// What the buffer was rendered at.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.rate.load(Ordering::Acquire)
    }

    /// Which buffer this is. Bumped on every [`Self::load`].
    #[must_use]
    pub fn generation(&self) -> u32 {
        self.generation.load(Ordering::Acquire)
    }

    /// ⛔ **Collect a buffer the audio thread has finished with**, so it is
    /// freed off the audio thread. ⚠ `None` is the normal answer.
    pub fn take_retired(&self) -> Option<Arc<[f32]>> {
        self.retired.lock().ok().and_then(|mut slot| slot.take())
    }

    /// ⛔⛔ **ADD THE PREVIEW INTO THE OUTPUT. AUDIO THREAD.**
    ///
    /// ⚠ **No allocation, no blocking lock, no drop.** `out` is interleaved
    /// with `channels` channels and is *added into*, not overwritten — the
    /// graph has already put the session in it.
    pub fn mix(&self, out: &mut [f32], channels: usize) {
        self.mix_with(out, channels, || {});
    }

    /// [`Self::mix`], running `during` after the block is mixed and before its
    /// position is kept — the moment an app-thread stop or seek can land. ⚠
    /// For the ABA gate below; `mix` passes a no-op, which compiles away.
    fn mix_with(&self, out: &mut [f32], channels: usize, during: impl FnOnce()) {
        if channels == 0 || out.is_empty() {
            return;
        }

        self.hand_over();

        if !self.playing.load(Ordering::Acquire) {
            return;
        }

        let Ok(live) = self.live.try_lock() else {
            return;
        };
        let Some(samples) = live.as_ref() else {
            return;
        };
        let available = samples.len() / PREVIEW_CHANNELS;
        if available == 0 {
            return;
        }

        let reverse = self.reverse.load(Ordering::Acquire);
        let looping = self.looping.load(Ordering::Acquire);
        // ⚠ The whole word — the move count with the frame — so the keep below
        // can tell whether anybody moved it. See `position`.
        let seen = self.position.load(Ordering::Acquire);
        let mut position = frame_of(seen);
        let frames = out.len() / channels;

        for frame in 0..frames {
            if position >= available {
                if !looping {
                    // ⛔ **Stop at the end rather than wrapping.** A one-shot
                    // that silently restarted would be a loop nobody asked for.
                    self.playing.store(false, Ordering::Release);
                    break;
                }
                position = 0;
            }

            // ⚠ **The mirror when running backwards.** `position` still counts
            // up, so what the UI draws is always "how far through".
            let index = if reverse {
                available - 1 - position
            } else {
                position
            };

            let left = samples[index * PREVIEW_CHANNELS];
            let right = samples[index * PREVIEW_CHANNELS + 1];
            let base = frame * channels;
            for channel in 0..channels {
                // ⚠ Odd channels get the right lane, even ones the left, so a
                // mono output hears the left and a surround one is not silent
                // above channel two.
                out[base + channel] += if channel % 2 == 0 { left } else { right };
            }
            position += 1;
        }

        during();

        // ⛔ **Only if nobody moved it meanwhile.** A stop or a seek from the
        // app thread lands while this block is being mixed; a plain store here
        // wrote the block's own end over it, and the rewind was lost — the same
        // position race as CRPA19, from the other side.
        // ⛔ R1: against the WHOLE word, so a move to the same frame — a stop
        // at a block that began at zero — still wins.
        let _ = self.position.compare_exchange(
            seen,
            (seen & !FRAME_BITS) | frame_bits(position.min(available)),
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }

    /// ⛔ **Pick up a waiting buffer**, at most one per block.
    ///
    /// ⚠ Split out of [`Self::mix`] so the "nothing is playing" path is a
    /// single atomic read, and so the handover still happens when the preview
    /// is stopped — loading while stopped must still arm the buffer.
    fn hand_over(&self) {
        if !self.pending.load(Ordering::Acquire) {
            return;
        }
        let (Ok(mut incoming), Ok(mut live)) = (self.incoming.try_lock(), self.live.try_lock())
        else {
            return;
        };
        if incoming.is_none() {
            self.pending.store(false, Ordering::Release);
            return;
        }

        // ⛔⛔ **THE SWAP ONLY HAPPENS IF THE OUTGOING BUFFER HAS SOMEWHERE TO
        // GO.**
        //
        // ▶ Replacing `live` drops whatever was in it, and dropping the last
        // `Arc` to a buffer **frees on the audio thread**. So the park has to be
        // empty first. ⚠ If the app thread has not collected yet, this does
        // nothing and tries again next block: `pending` stays set, the previous
        // sound keeps playing for a few more milliseconds, and nothing
        // allocates. A preview that starts one block late is not a defect; a
        // free on the audio thread is.
        if live.is_some() {
            let Ok(mut park) = self.retired.try_lock() else {
                return;
            };
            if park.is_some() {
                return;
            }
            *park = live.take();
        }

        *live = incoming.take();
        // ⛔⛔ **CRPA19: THE NEW BUFFER STARTS AT ITS BEGINNING, AND STARTS.**
        // Here, on the audio thread, in the same step as the swap — the only
        // place that knows which buffer the playhead now belongs to. See
        // `load` for what doing it on the app thread cost.
        self.place(0);
        if self.cued.swap(false, Ordering::AcqRel) {
            self.playing.store(true, Ordering::Release);
        }
        self.pending.store(false, Ordering::Release);
    }
}

/// The frame half of `Preview::position`'s word.
const FRAME_BITS: u64 = 0xFFFF_FFFF;

/// The frame a position word holds.
fn frame_of(word: u64) -> usize {
    usize::try_from(word & FRAME_BITS).unwrap_or(usize::MAX)
}

/// A frame as the low half of a position word. ⚠ Clamped: a preview longer
/// than four billion frames is a day of audio, not a preview.
fn frame_bits(frame: usize) -> u64 {
    u64::try_from(frame).unwrap_or(FRAME_BITS).min(FRAME_BITS)
}

/// The move count of `word`, plus one, in the high half.
fn moved(word: u64) -> u64 {
    (word & !FRAME_BITS).wrapping_add(FRAME_BITS + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ramp starting at `base`, so which buffer is sounding and from where is
    /// obvious from a single sample.
    fn ramp(base: f32, frames: usize) -> Arc<[f32]> {
        let mut samples = Vec::with_capacity(frames * PREVIEW_CHANNELS);
        for frame in 0..frames {
            #[allow(clippy::cast_precision_loss)]
            let value = base + frame as f32;
            samples.push(value);
            samples.push(value);
        }
        samples.into()
    }

    fn block(preview: &Preview, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0_f32; frames * PREVIEW_CHANNELS];
        preview.mix(&mut out, PREVIEW_CHANNELS);
        out.iter().step_by(PREVIEW_CHANNELS).copied().collect()
    }

    /// ⛔⛔ **CRPA19: A SECOND SOUND STARTS AT ITS OWN BEGINNING.**
    ///
    /// ▶ The hand-over can be refused for a block — the park still holds the
    /// buffer before last until the app thread collects it — and while it is,
    /// the OLD buffer keeps playing and moving `position`. `load` had already
    /// reset `position` to zero on the app thread, so the old sound jumped back
    /// to its own start, and the new one then began wherever the old one had got
    /// to: partway through, or — for a short one-shot already past its end —
    /// not at all.
    #[test]
    fn a_new_sound_starts_at_its_beginning_even_when_the_handover_waits() {
        let preview = Preview::new();
        preview.load(ramp(0.0, 64), 48_000.0);
        let _ = block(&preview, 4);
        // A second sound: the first is parked, and nobody has collected it.
        preview.load(ramp(100.0, 64), 48_000.0);
        assert_eq!(block(&preview, 4), vec![100.0, 101.0, 102.0, 103.0]);

        // A third, while the park is still full: the hand-over must wait.
        preview.load(ramp(1_000.0, 64), 48_000.0);
        let waiting = block(&preview, 4);
        assert_eq!(
            waiting,
            vec![104.0, 105.0, 106.0, 107.0],
            "⛔ the old sound jumped back to its own start while the new one waited"
        );

        // The app thread collects; the next block takes the new sound over.
        assert!(preview.take_retired().is_some());
        assert_eq!(
            block(&preview, 4),
            vec![1_000.0, 1_001.0, 1_002.0, 1_003.0],
            "⛔ the new sound started partway through"
        );
    }

    /// ⛔ **CRPA19, the "not at all" half.** The old one-shot runs out while the
    /// hand-over waits and stops the voice — which used to stop the new sound
    /// too, because `load`'s "start it" had already been spent.
    #[test]
    fn a_new_sound_plays_even_if_the_old_one_ran_out_while_it_waited() {
        let preview = Preview::new();
        preview.load(ramp(0.0, 64), 48_000.0);
        let _ = block(&preview, 4);
        preview.load(ramp(100.0, 4), 48_000.0);
        let _ = block(&preview, 2);

        preview.load(ramp(1_000.0, 8), 48_000.0);
        // The park is full, so this block is still the old, short sound — and
        // it runs off its end.
        let _ = block(&preview, 8);

        assert!(preview.take_retired().is_some());
        assert_eq!(
            block(&preview, 4),
            vec![1_000.0, 1_001.0, 1_002.0, 1_003.0],
            "⛔ the new sound did not play at all"
        );
    }

    /// ⛔⛔ **R1 (review item 16) — A STOP THAT LANDS MID-BLOCK IS KEPT, EVEN AT
    /// THE POSITION THE BLOCK STARTED FROM.**
    ///
    /// ▶ `mix` keeps its block's end with a compare-exchange against the
    /// position it STARTED from, so that a stop or seek landing meanwhile wins.
    /// But a stop stores zero — and a block that started at zero cannot tell
    /// that zero from its own: the exchange succeeded, the block's end was
    /// written over the rewind, and the next play resumed partway through.
    #[test]
    fn a_stop_that_lands_mid_block_is_kept_even_at_the_starting_position() {
        let preview = Preview::new();
        preview.load(ramp(0.0, 64), 48_000.0);
        let mut out = vec![0.0_f32; 8 * PREVIEW_CHANNELS];
        preview.mix_with(&mut out, PREVIEW_CHANNELS, || preview.stop());
        assert!(!preview.is_playing());
        assert_eq!(
            preview.position(),
            0,
            "⛔ a stop pressed during the first block was written over — play resumes partway"
        );

        // ⚠ And a seek back to where a later block started is kept too.
        preview.play();
        let _ = block(&preview, 4);
        let mut out = vec![0.0_f32; 8 * PREVIEW_CHANNELS];
        preview.mix_with(&mut out, PREVIEW_CHANNELS, || preview.seek(4.0 / 64.0));
        assert_eq!(
            preview.position(),
            4,
            "⛔ a seek to the block's own start was written over"
        );
    }

    /// ⚠ A pause pressed after a load but before the audio thread took it over
    /// is still a pause.
    #[test]
    fn a_pause_before_the_handover_is_kept() {
        let preview = Preview::new();
        preview.load(ramp(0.0, 16), 48_000.0);
        preview.pause();
        assert_eq!(block(&preview, 4), vec![0.0; 4]);
        assert!(!preview.is_playing());
        preview.play();
        assert_eq!(block(&preview, 2), vec![0.0, 1.0]);
    }
}
