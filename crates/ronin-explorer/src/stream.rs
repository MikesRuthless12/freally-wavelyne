//! Reading a `.wav` in pieces, so a clip can be played without loading it.
//!
//! ⛔ **This is a FILE concern, and that is why it is in this crate.** The audio
//! thread may never open a file, seek in one, or wait on a disk — Build
//! Philosophy § 3, and the one rule `ronin-audio` has. So `ronin-audio` owns a
//! lock-free ring and knows nothing about RIFF; this owns the decoding and knows
//! nothing about the audio thread; and the seam runs a worker that carries
//! samples from one to the other.
//!
//! ⛔ **It shares the peak scanner's header reader and its security guard, and
//! that is deliberate.** [`crate::peaks::local_file`] refuses a path that is not
//! a plain local file — a `.ronin` is untrusted, hand-editable JSON, and a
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

use crate::peaks::{decode, local_file, read_header, Format, PeakError, Spec};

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
}

impl Source {
    /// Opens a file for streaming.
    ///
    /// # Errors
    /// Every failure [`PeakError`] describes: a path that is not local, a file
    /// that is not a WAVE, a format this build does not decode, or a chunk that
    /// claims more than the file holds.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, PeakError> {
        let path = path.as_ref();
        // ⛔ The same guard the scanner uses, for the same reason. See the module note.
        local_file(path)?;
        let file = File::open(path)?;
        let length = file.metadata()?.len();
        let mut reader = BufReader::new(file);
        let spec = read_header(&mut reader, length)?;

        let bytes_per_sample = match spec.format {
            Format::Pcm16 => 2_u64,
            Format::Pcm24 => 3,
            Format::Float32 => 4,
        };
        // ⛔ **`max(1)`, because both halves come out of the file's own `fmt `
        // chunk.** A channel count of zero would make this a division by zero on
        // the next line — from a header, which is untrusted input.
        let bytes_per_frame = (bytes_per_sample * u64::from(spec.channels.max(1))).max(1);
        let frames = spec.data_bytes / bytes_per_frame;

        // ⚠ Bounded by `MAX_FRAME_BYTES` as well as by the header's own frame
        // size, so a hostile channel count cannot ask for a gigabyte of scratch.
        let frame_bytes = (bytes_per_frame as usize).min(crate::peaks::MAX_FRAME_BYTES);
        Ok(Self {
            reader,
            spec,
            frames,
            bytes_per_frame,
            scratch: vec![0; frame_bytes * MAX_READ_FRAMES],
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

    /// How many frames long it is.
    #[must_use]
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// Reads frames starting at `from`, interleaved, as `f32`.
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Writes a float32 `.wav` whose Nth frame is N/1000, so a read can say
    /// exactly where in the file it landed.
    fn ramp(path: &Path, frames: u32, channels: u16) {
        let bytes_per_frame = 4 * u32::from(channels);
        let data = frames * bytes_per_frame;
        let mut file = File::create(path).expect("creates");
        file.write_all(b"RIFF").unwrap();
        file.write_all(&(36 + data).to_le_bytes()).unwrap();
        file.write_all(b"WAVEfmt ").unwrap();
        file.write_all(&16_u32.to_le_bytes()).unwrap();
        file.write_all(&3_u16.to_le_bytes()).unwrap(); // IEEE float
        file.write_all(&channels.to_le_bytes()).unwrap();
        file.write_all(&48_000_u32.to_le_bytes()).unwrap();
        file.write_all(&(48_000 * bytes_per_frame).to_le_bytes())
            .unwrap();
        file.write_all(&(bytes_per_frame as u16).to_le_bytes())
            .unwrap();
        file.write_all(&32_u16.to_le_bytes()).unwrap();
        file.write_all(b"data").unwrap();
        file.write_all(&data.to_le_bytes()).unwrap();
        for frame in 0..frames {
            for _ in 0..channels {
                #[allow(clippy::cast_precision_loss)]
                file.write_all(&(frame as f32 / 1000.0).to_le_bytes())
                    .unwrap();
            }
        }
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("ronin-stream-{name}.wav"));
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
    fn a_request_longer_than_the_scratch_is_served_in_pieces() {
        // ⚠ The scratch is bounded, so a caller asking for more than it holds
        // gets a short read rather than an allocation — and asks again.
        let path = temp("long");
        ramp(&path, MAX_READ_FRAMES as u32 * 2, 1);
        let mut source = Source::open(&path).expect("opens");

        let mut out = vec![0.0_f32; MAX_READ_FRAMES * 2];
        let read = source.read_at(0, &mut out).expect("reads");
        assert_eq!(read, MAX_READ_FRAMES);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_path_that_is_not_a_local_file_is_refused_before_it_is_opened() {
        // ⛔ The same guard the scanner uses. A `.ronin` is untrusted and a
        // hostile one naming a share would have Windows authenticate to it.
        let refused = Source::open(Path::new(r"\\attacker.example.com\share\a.wav"));
        assert!(matches!(refused, Err(PeakError::NotLocal)));
        assert!(matches!(
            Source::open(Path::new("relative.wav")),
            Err(PeakError::NotLocal)
        ));
    }
}
