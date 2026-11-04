//! Reading a `.wav` in pieces, so a clip can be played without loading it.
//!
//! ⛔ **This is a FILE concern, and that is why it is in this crate.** The audio
//! thread may never open a file, seek in one, or wait on a disk — Build
//! Philosophy § 3, and the one rule `wavelyne-audio` has. So `wavelyne-audio` owns a
//! lock-free ring and knows nothing about RIFF; this owns the decoding and knows
//! nothing about the audio thread; and the seam runs a worker that carries
//! samples from one to the other.
//!
//! ⛔ **It shares the peak scanner's header reader and its security guard, and
//! that is deliberate.** [`crate::peaks::local_file`] refuses a path that is not
//! a plain local file — a `.wavelyne` is untrusted, hand-editable JSON, and a
//! hostile one naming `\\attacker.example.com\share\a.wav` would have Windows
//! authenticate to it the moment a clip was drawn. A second reader with its own
//! idea of what a safe path is would be a second place to get that wrong, so
//! there is one, and both callers go through it.
//!
//! ⚠ **Nothing here allocates per read.** The byte scratch is sized once when
//! the source is opened; the worker calls [`Source::read_at`] in a loop for the
//! life of a session, and a `Vec` per call would be a heap allocation per audio
//! block's worth of look-ahead.

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use crate::peaks::{decode, open_wave, PeakError, Spec};
use crate::resample::Resampler;

/// How many frames a single [`Source::read_at`] will decode at most.
///
/// ⚠ A bound on the scratch, not on what a caller may ask for: a longer request
/// is served in several passes. Sized so the byte scratch stays small even for a
/// 32-bit file with many channels.
const MAX_READ_FRAMES: usize = 8_192;

/// A `.wav` open for reading, positioned wherever it was last asked to be.
#[derive(Debug)]
pub struct Source {
    reader: BufReader<File>,
    spec: Spec,
    /// How many whole frames the data chunk holds.
    frames: u64,
    bytes_per_frame: u64,
    /// ⚠ Allocated once. See the module note.
    scratch: Vec<u8>,
    /// ⛔ **The rate change to the session's, if the file is not at it** —
    /// carried from TASK-053A.
    ///
    /// ⛔ **`None` is the common case and costs nothing.** A file already at the
    /// session's rate is read and handed back; only a mismatch pays for a
    /// filter. See [`crate::resample`].
    resampler: Option<Resampler>,
    /// ⚠ Source frames, decoded, waiting to be resampled. Allocated once.
    span: Vec<f32>,
}

impl Source {
    /// Opens a file for streaming.
    ///
    /// # Errors
    /// Every failure [`PeakError`] describes: a path that is not local, a file
    /// that is not a WAVE, a format this build does not decode, or a chunk that
    /// claims more than the file holds.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, PeakError> {
        // ⚠ `0` is "at the file's own rate" — no conversion. Used by anything
        // that wants the samples as they are on disk.
        Self::open_at(path, 0)
    }

    /// ⛔ **Opens a file to be read at the SESSION's rate** — carried from
    /// TASK-053A.
    ///
    /// ⛔ **Everything past this point is in session frames.** A 44.1 kHz file
    /// in a 48 kHz session played about 1.5 semitones sharp and 8.8 % short
    /// before this existed, and nothing said so. Putting the conversion behind
    /// `read_at` means the worker's frame arithmetic — clip lengths, fades,
    /// envelopes, comp seams — is in ONE unit rather than two that have to be
    /// converted between at every use.
    ///
    /// ⚠ `session_rate` of `0` means *the file's own rate*, which is what
    /// [`Self::open`] asks for.
    ///
    /// # Errors
    /// Every failure [`PeakError`] describes — see [`Self::open`].
    pub fn open_at(path: impl AsRef<Path>, session_rate: u32) -> Result<Self, PeakError> {
        // ⛔ The same guard the scanner uses, for the same reason — `open_wave`
        // runs `local_file` before anything is opened. See the module note.
        let (reader, spec) = open_wave(path.as_ref())?;

        // ⛔ **`max(1)`, because both halves come out of the file's own `fmt `
        // chunk.** A channel count of zero would make this a division by zero on
        // the next line — from a header, which is untrusted input.
        let bytes_per_frame =
            (spec.format.bytes_per_sample() * u64::from(spec.channels.max(1))).max(1);
        let frames = spec.data_bytes / bytes_per_frame;

        // ⚠ Bounded by `MAX_FRAME_BYTES` as well as by the header's own frame
        // size, so a hostile channel count cannot ask for a gigabyte of scratch.
        let frame_bytes = (bytes_per_frame as usize).min(crate::peaks::MAX_FRAME_BYTES);
        let resampler = Resampler::new(spec.sample_rate, session_rate);
        // ⚠ Only a converting source needs the decoded span, and it is sized
        // once here rather than per read — see the module note.
        let span = if resampler.is_some() {
            // ⚠ **Bounded, like the byte scratch above it.** `read_header`
            // refuses a count above `MAX_CHANNELS`, and this takes the same
            // ceiling rather than trusting the header twice — the line above
            // says a hostile count must not ask for a gigabyte of scratch, and
            // this line asked for exactly that until the Phase Gate 5 review.
            let channels = usize::from(spec.channels.clamp(1, crate::peaks::MAX_CHANNELS));
            vec![0.0; MAX_READ_FRAMES * channels]
        } else {
            Vec::new()
        };
        Ok(Self {
            reader,
            spec,
            frames,
            bytes_per_frame,
            scratch: vec![0; frame_bytes * MAX_READ_FRAMES],
            resampler,
            span,
        })
    }

    /// How many channels it carries.
    #[must_use]
    pub fn channels(&self) -> u16 {
        self.spec.channels.max(1)
    }

    /// The rate it was recorded at, which need not be the session's.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.spec.sample_rate
    }

    /// ⛔ **The bits each sample is stored in** — 16, 24 or 32 — and whether
    /// they are floats: what a delivery check reads as the file's depth (Phase
    /// M6, TASK-419's Spec Gate). ⚠ The container's word, so a 24-bit
    /// recording stored in 32-bit words reads 32.
    #[must_use]
    pub fn bits(&self) -> (u16, bool) {
        match self.spec.format {
            crate::peaks::Format::Pcm16 => (16, false),
            crate::peaks::Format::Pcm24 => (24, false),
            crate::peaks::Format::Pcm32 => (32, false),
            crate::peaks::Format::Float32 => (32, true),
        }
    }

    /// How many frames long it is.
    #[must_use]
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// ⛔ **How long it is, at the rate it will be READ at.**
    ///
    /// ⚠ The same number as [`Self::frames`] for a file already at the
    /// session's rate. A caller that used `frames()` to decide where a source
    /// ends would stop a 44.1 kHz file 8 % early in a 48 kHz session.
    #[must_use]
    pub fn frames_out(&self) -> u64 {
        match &self.resampler {
            None => self.frames,
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            Some(resampler) => (self.frames as f64 / resampler.ratio()) as u64,
        }
    }

    /// Reads frames starting at `from`, interleaved, as `f32`.
    ///
    /// ⛔ **`from` and the frames written are at the rate the source was OPENED
    /// for** — the session's, for a source opened with [`Self::open_at`]. See
    /// that function for why the conversion lives behind this door.
    ///
    /// Returns how many **frames** were written into `out`. ⚠ Fewer than asked
    /// for means the file ended there, which is not an error — a clip longer
    /// than its source plays silence past the end rather than refusing.
    ///
    /// # Errors
    /// [`PeakError::Io`] if the seek or the read fails.
    pub fn read_at(&mut self, from: u64, out: &mut [f32]) -> Result<usize, PeakError> {
        let channels = self.channels() as usize;
        let wanted = out.len() / channels;
        if wanted == 0 || from >= self.frames_out() {
            return Ok(0);
        }
        if self.resampler.is_some() {
            return self.read_converted(from, out, wanted, channels);
        }

        // ⛔ **Filled to the end, or to the end of the file.** A caller in the
        // middle of a clip must never be told "fewer" for any reason except the
        // file running out — `MAX_READ_FRAMES` is a bound on one decode pass,
        // and a short answer for that reason would be a dropout the caller
        // would draw as silence.
        let mut written = 0;
        while written < wanted {
            let taken = self.decode_at(
                from.saturating_add(written as u64),
                &mut out[written * channels..],
            )?;
            if taken == 0 {
                break;
            }
            written += taken;
        }
        Ok(written)
    }

    /// ⛔ **One pass of the raw decoder.** ⚠ In the FILE's frames, always.
    fn decode_at(&mut self, from: u64, out: &mut [f32]) -> Result<usize, PeakError> {
        let channels = self.channels() as usize;
        let wanted = out.len() / channels;
        if wanted == 0 || from >= self.frames {
            return Ok(0);
        }

        // ⚠ Clamped to what is actually there, so a clip that outlives its
        // source stops at the end rather than reading past the data chunk into
        // whatever chunk follows it.
        let available = (self.frames - from) as usize;
        let frames = wanted.min(available).min(MAX_READ_FRAMES);

        let at = self
            .spec
            .data_at
            .saturating_add(from.saturating_mul(self.bytes_per_frame));
        self.reader.seek(SeekFrom::Start(at))?;

        let bytes = frames * self.bytes_per_frame as usize;
        let capacity = self.scratch.len();
        let buffer = &mut self.scratch[..bytes.min(capacity)];
        // ⚠ `read` rather than `read_exact`: a file that ends early gives back
        // what it has, and a partial frame at the end is dropped below rather
        // than decoded from bytes that are not there.
        let mut filled = 0;
        while filled < buffer.len() {
            match self.reader.read(&mut buffer[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(error) => return Err(PeakError::Io(error)),
            }
        }

        let sample_bytes = self.bytes_per_frame as usize / channels;
        let whole = filled / self.bytes_per_frame as usize;
        for frame in 0..whole {
            for channel in 0..channels {
                let at = frame * self.bytes_per_frame as usize + channel * sample_bytes;
                out[frame * channels + channel] = decode(self.spec.format, &buffer[at..]);
            }
        }
        Ok(whole)
    }

    /// ⛔ **Reads at the session's rate, through the filter.**
    ///
    /// ⚠ **Stateless**, so a seek costs nothing and two reads of the same span
    /// agree — which a comp crossfade depends on. See [`crate::resample`].
    fn read_converted(
        &mut self,
        from: u64,
        out: &mut [f32],
        wanted: usize,
        channels: usize,
    ) -> Result<usize, PeakError> {
        // ⚠ **Taken out and put back**, not cloned. `Resampler` owns a table
        // of `PHASES * TAPS` floats — sixteen kilobytes — and cloning it per
        // read is a heap allocation and a copy on every 85 ms of audio, in a
        // module whose header says it allocates nothing per read. The span
        // beside it already uses this pattern.
        // ⚠ **How long the file is at the OUTPUT's rate, read before the take
        // below.** `frames_out` answers from `self.resampler`, and taking it
        // first makes that answer the file's own frame count — which stopped a
        // 44.1 kHz source 8 % short of its end.
        let available =
            usize::try_from(self.frames_out().saturating_sub(from)).unwrap_or(usize::MAX);
        let Some(resampler) = self.resampler.take() else {
            return Ok(0);
        };
        // ⚠ **Taken out and put back**, so the decoder can borrow `self`
        // while writing into it. It is the same allocation either way — a local
        // buffer here would be a heap allocation per read, which is the one
        // thing this module's header says it does not do.
        let mut span = std::mem::take(&mut self.span);
        let done = self.fill_converted(
            &resampler,
            &mut span,
            from,
            out,
            wanted.min(available),
            channels,
        );
        self.span = span;
        self.resampler = Some(resampler);
        done
    }

    /// ⛔ **The body of [`Self::read_converted`]**, with the span lent to it.
    #[allow(clippy::too_many_arguments)]
    fn fill_converted(
        &mut self,
        resampler: &Resampler,
        span: &mut [f32],
        from: u64,
        out: &mut [f32],
        wanted: usize,
        channels: usize,
    ) -> Result<usize, PeakError> {
        // ⚠ The caller has already clamped to what the file holds at the
        // output's rate — see `read_converted`.
        let room = span.len() / channels;

        let mut written = 0;
        while written < wanted {
            let at = from.saturating_add(written as u64);
            let step = resampler.out_frames_within(room).min(wanted - written);
            let first = resampler.first_source_frame(at);
            let needed = resampler.source_span(at, step).min(room);

            // ⛔ **The kernel reaches before the file begins and past where it
            // ends, and both are SILENCE.** Zeroing first is what makes that
            // true — the span is reused between passes, so anything not
            // overwritten would be the previous pass's samples.
            for slot in &mut span[..needed * channels] {
                *slot = 0.0;
            }
            // ⚠ Where in the span the file's own frames start: `first` can be
            // negative at the very beginning of a source.
            let skip = usize::try_from(-first.min(0)).unwrap_or(0).min(needed);
            let read_from = u64::try_from(first.max(0)).unwrap_or(0);
            if skip < needed {
                let into = &mut span[skip * channels..needed * channels];
                // ⚠ A local buffer would be an allocation per read; the span is
                // the buffer, and `decode_at` is looped over it directly.
                let mut filled = 0;
                let span_frames = needed - skip;
                while filled < span_frames {
                    let taken = self.decode_at(
                        read_from.saturating_add(filled as u64),
                        &mut into[filled * channels..],
                    )?;
                    if taken == 0 {
                        break;
                    }
                    filled += taken;
                }
            }

            resampler.run(
                &span[..needed * channels],
                first,
                channels,
                at,
                &mut out[written * channels..(written + step) * channels],
            );
            written += step;
        }
        Ok(written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Writes a float32 `.wav` whose Nth frame is N/1000, so a read can say
    /// exactly where in the file it landed.
    fn ramp(path: &Path, frames: u32, channels: u16) {
        ramp_at(path, frames, channels, 48_000);
    }

    /// The same, at a rate the caller chooses.
    fn ramp_at(path: &Path, frames: u32, channels: u16, rate: u32) {
        write_wav(path, frames, channels, rate, |frame| {
            #[allow(clippy::cast_precision_loss)]
            {
                frame as f32 / 1000.0
            }
        });
    }

    /// A sine at `hz`, so a read can say what PITCH came back.
    fn tone(path: &Path, frames: u32, rate: u32, hz: f64) {
        write_wav(path, frames, 1, rate, |frame| {
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            {
                (std::f64::consts::TAU * hz * f64::from(frame) / f64::from(rate)).sin() as f32
            }
        });
    }

    fn write_wav(path: &Path, frames: u32, channels: u16, rate: u32, sample: impl Fn(u32) -> f32) {
        let bytes_per_frame = 4 * u32::from(channels);
        let data = frames * bytes_per_frame;
        let mut file = File::create(path).expect("creates");
        file.write_all(b"RIFF").unwrap();
        file.write_all(&(36 + data).to_le_bytes()).unwrap();
        file.write_all(b"WAVEfmt ").unwrap();
        file.write_all(&16_u32.to_le_bytes()).unwrap();
        file.write_all(&3_u16.to_le_bytes()).unwrap(); // IEEE float
        file.write_all(&channels.to_le_bytes()).unwrap();
        file.write_all(&rate.to_le_bytes()).unwrap();
        file.write_all(&(rate * bytes_per_frame).to_le_bytes())
            .unwrap();
        file.write_all(&(bytes_per_frame as u16).to_le_bytes())
            .unwrap();
        file.write_all(&32_u16.to_le_bytes()).unwrap();
        file.write_all(b"data").unwrap();
        file.write_all(&data.to_le_bytes()).unwrap();
        for frame in 0..frames {
            for _ in 0..channels {
                file.write_all(&sample(frame).to_le_bytes()).unwrap();
            }
        }
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("wavelyne-stream-{name}.wav"));
        let _ = std::fs::remove_file(&path);
        path
    }

    #[test]
    fn it_reads_from_where_it_was_asked_to() {
        // ⛔ The whole reason this exists: a clip starts part-way into its
        // source, and reading from the beginning every time is what makes a
        // trimmed clip replay its material from the top.
        let path = temp("seek");
        ramp(&path, 1_000, 1);
        let mut source = Source::open(&path).expect("opens");

        let mut out = [0.0_f32; 4];
        let read = source.read_at(500, &mut out).expect("reads");
        assert_eq!(read, 4);
        assert!((out[0] - 0.5).abs() < 1e-6, "landed at {}", out[0]);
        assert!((out[3] - 0.503).abs() < 1e-6);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn it_reads_the_channels_interleaved() {
        let path = temp("stereo");
        ramp(&path, 100, 2);
        let mut source = Source::open(&path).expect("opens");
        assert_eq!(source.channels(), 2);

        let mut out = [0.0_f32; 6];
        assert_eq!(source.read_at(10, &mut out).expect("reads"), 3);
        assert!((out[0] - 0.010).abs() < 1e-6);
        assert!(
            (out[1] - 0.010).abs() < 1e-6,
            "channels are not interleaved"
        );
        assert!((out[2] - 0.011).abs() < 1e-6);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn reading_past_the_end_is_short_rather_than_an_error() {
        // ⛔ A clip longer than its source plays silence past the end. Refusing
        // would make one shortened file stop a whole session.
        let path = temp("short");
        ramp(&path, 10, 1);
        let mut source = Source::open(&path).expect("opens");

        let mut out = [1.0_f32; 32];
        assert_eq!(source.read_at(8, &mut out).expect("reads"), 2);
        assert_eq!(source.read_at(10, &mut out).expect("reads"), 0);
        assert_eq!(source.read_at(9_999, &mut out).expect("reads"), 0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_request_longer_than_the_scratch_is_served_in_pieces_and_still_filled() {
        // ⛔ **A SHORT READ MEANS THE FILE ENDED, AND NOTHING ELSE.** The
        // scratch is bounded — a long request is decoded in several passes
        // rather than in one allocation — but the ANSWER is not bounded by it.
        // This used to stop at `MAX_READ_FRAMES`, and a caller in the middle of a
        // clip draws a short read as silence: a dropout, at a bound nobody
        // outside this file knows about.
        let path = temp("long");
        ramp(&path, MAX_READ_FRAMES as u32 * 2, 1);
        let mut source = Source::open(&path).expect("opens");

        let mut out = vec![0.0_f32; MAX_READ_FRAMES * 2];
        let read = source.read_at(0, &mut out).expect("reads");
        assert_eq!(read, MAX_READ_FRAMES * 2);
        // ⚠ And it is the file's own samples all the way through, not one
        // pass repeated: the ramp says exactly which frame each one is.
        #[allow(clippy::cast_precision_loss)]
        let last = (MAX_READ_FRAMES as f32 * 2.0 - 1.0) / 1000.0;
        assert!(
            (out[MAX_READ_FRAMES * 2 - 1] - last).abs() < 1e-3,
            "the second pass landed at {}",
            out[MAX_READ_FRAMES * 2 - 1]
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_path_that_is_not_a_local_file_is_refused_before_it_is_opened() {
        // ⛔ The same guard the scanner uses. A `.wavelyne` is untrusted and a
        // hostile one naming a share would have Windows authenticate to it.
        let refused = Source::open(Path::new(r"\\attacker.example.com\share\a.wav"));
        assert!(matches!(refused, Err(PeakError::NotLocal)));
        assert!(matches!(
            Source::open(Path::new("relative.wav")),
            Err(PeakError::NotLocal)
        ));
    }

    // ── ⛔ A file that is not at the session's rate — carried from TASK-053A ──

    #[test]
    fn a_file_at_the_sessions_rate_is_not_filtered_at_all() {
        // ⛔ The overwhelmingly common case must cost nothing: no kernel, no
        // span, and the samples that are on the disk.
        let path = temp("same-rate");
        ramp_at(&path, 1_000, 1, 48_000);
        let mut source = Source::open_at(&path, 48_000).expect("opens");
        assert_eq!(source.frames_out(), source.frames());

        let mut out = [0.0_f32; 4];
        assert_eq!(source.read_at(500, &mut out).expect("reads"), 4);
        assert!((out[0] - 0.5).abs() < 1e-6, "landed at {}", out[0]);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_44_1_file_is_longer_in_a_48_session() {
        // ⛔ **One second is one second.** 44 100 frames of file are 48 000
        // frames of session, and a caller that used the file's own count would
        // stop the clip 8 % early.
        let path = temp("length-44");
        ramp_at(&path, 44_100, 1, 44_100);
        let source = Source::open_at(&path, 48_000).expect("opens");
        assert_eq!(source.frames(), 44_100);
        assert!(
            source.frames_out().abs_diff(48_000) < 2,
            "one second became {} frames",
            source.frames_out()
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_tone_keeps_its_pitch_through_the_read() {
        // ⛔ **The bug, as a producer hears it.** A 44.1 kHz sample in a
        // 48 kHz session came out about 1.5 semitones sharp, and nothing said so.
        let path = temp("pitch-44");
        tone(&path, 44_100, 44_100, 1_000.0);
        let mut source = Source::open_at(&path, 48_000).expect("opens");

        let mut out = vec![0.0_f32; 24_000];
        let read = source.read_at(12_000, &mut out).expect("reads");
        assert_eq!(read, 24_000);

        let mut crossings = 0_usize;
        let (mut first, mut last) = (None, 0);
        for at in 1..out.len() {
            if out[at - 1] <= 0.0 && out[at] > 0.0 {
                first.get_or_insert(at);
                last = at;
                crossings += 1;
            }
        }
        let first = first.expect("the tone has zero crossings");
        #[allow(clippy::cast_precision_loss)]
        let hz = (crossings - 1) as f64 * 48_000.0 / (last - first) as f64;
        assert!((hz - 1_000.0).abs() < 5.0, "1 kHz came back as {hz} Hz");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_converting_read_is_filled_to_the_end_not_to_one_pass() {
        // ⛔ **A short answer mid-clip is a DROPOUT**, because the caller
        // draws the rest as silence. `MAX_READ_FRAMES` bounds one decode pass;
        // it must never bound an answer.
        let path = temp("long-read");
        tone(&path, 44_100, 44_100, 200.0);
        let mut source = Source::open_at(&path, 48_000).expect("opens");
        let mut out = vec![0.0_f32; 20_000];
        assert_eq!(source.read_at(0, &mut out).expect("reads"), 20_000);
        assert!(
            out[19_999].abs() > 1e-6 || out[19_998].abs() > 1e-6,
            "the tail of the read is silence"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_read_past_the_end_of_a_converted_file_stops_there() {
        // ⚠ A clip longer than its source plays silence past the end rather
        // than refusing — and "the end" is at the SESSION's rate.
        let path = temp("past-end");
        ramp_at(&path, 4_410, 1, 44_100);
        let mut source = Source::open_at(&path, 48_000).expect("opens");
        let mut out = vec![0.0_f32; 8_000];
        let read = source.read_at(0, &mut out).expect("reads");
        assert!(read.abs_diff(4_800) < 2, "read {read} frames");
        assert_eq!(
            source
                .read_at(source.frames_out(), &mut out)
                .expect("reads"),
            0
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn reading_the_same_span_twice_gives_the_same_samples() {
        // ⛔ **Statelessness**, which a seek and a comp crossfade both need:
        // a crossfade reads two places in one file in one pass.
        let path = temp("stateless");
        tone(&path, 44_100, 44_100, 440.0);
        let mut source = Source::open_at(&path, 48_000).expect("opens");
        let mut first = vec![0.0_f32; 1_024];
        let mut again = vec![0.0_f32; 1_024];
        source.read_at(9_000, &mut first).expect("reads");
        source
            .read_at(20_000, &mut vec![0.0_f32; 512])
            .expect("reads");
        source.read_at(9_000, &mut again).expect("reads");
        assert_eq!(first, again, "a seek changed what a span reads");
        let _ = std::fs::remove_file(&path);
    }
}
