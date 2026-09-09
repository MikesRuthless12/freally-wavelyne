//! Writing a take to disk, in a way that survives being killed.
//!
//! ⛔ **The header is written before the first sample, and it is written
//! wrong.** A RIFF header carries two sizes that cannot be known until the
//! recording stops, so the honest choices are to buffer the whole take in memory
//! (a forty-minute stereo take at 48 kHz is 440 MB) or to write a placeholder
//! and patch it at the end. Every DAW does the latter.
//!
//! ⚠ **Which means a take that was killed mid-recording has a header claiming
//! the wrong length.** That is not a corrupt file and it must not be treated as
//! one: every sample is there, on disk, and [`repair`] recovers it by believing
//! the file size instead of the header. `TASK-042`'s journal cannot help here —
//! audio is not operations — so this is where "a crash mid-take leaves the take
//! playable and findable" is actually delivered.
//!
//! ⛔ **Disk-full keeps the take.** The roadmap is explicit: *"disk-full stops
//! cleanly and keeps the take up to that point with a name, rather than
//! discarding it"*. So a failed write patches the header for what did fit and
//! reports — it never deletes, and it never leaves a file nothing can open.
//!
//! ⚠ **No `hound`, and that is a deliberate non-dependency.** The format is
//! forty-four bytes of header and then samples; what this module actually needs
//! is precise control over *when* the header is written and the ability to
//! rewrite it after a crash, which is exactly the part a convenience wrapper
//! takes away. It also keeps a crate out of the licence graph, the audit surface
//! and the credits page for sixty lines of code.

use std::fs::{File, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Bytes in a canonical PCM RIFF header.
pub const HEADER_BYTES: u64 = 44;

/// What a take is being written as.
///
/// ⚠ 32-bit float only, for now and on purpose: it is what the engine renders,
/// so writing it is a copy rather than a conversion, and a conversion is a place
/// for a rounding decision nobody has made yet. Bit-depth choice belongs to
/// export (TASK-097), where the user is present to make it.
pub const BITS_PER_SAMPLE: u16 = 32;

/// The WAVE format tag for IEEE float.
const FORMAT_IEEE_FLOAT: u16 = 3;

/// A take being written.
#[derive(Debug)]
pub struct TakeWriter {
    file: File,
    path: PathBuf,
    channels: u16,
    sample_rate: u32,
    /// Frames written so far. ⚠ Frames, not samples — the header wants bytes and
    /// a caller wants a duration, and confusing the two is a file that plays at
    /// half speed.
    frames: u64,
    /// ⛔ Set once a write has failed. See [`TakeWriter::finish`].
    failed: Option<String>,
}

/// Builds the 44-byte header for a given payload size.
///
/// ⛔ **Pure, and separate from the file, so the bytes can be asserted.** A
/// header is the one part of this that a test can be exactly right about, and
/// the failure mode of getting it wrong — a file that opens in one editor and
/// not another — is discovered by somebody else, later.
#[must_use]
pub fn header(channels: u16, sample_rate: u32, data_bytes: u32) -> [u8; 44] {
    let mut out = [0_u8; 44];
    let block_align = channels * (BITS_PER_SAMPLE / 8);
    let byte_rate = sample_rate * u32::from(block_align);

    out[0..4].copy_from_slice(b"RIFF");
    // ⚠ `RIFF` size is everything after this field: 44 − 8 + the payload.
    out[4..8].copy_from_slice(&(data_bytes.saturating_add(36)).to_le_bytes());
    out[8..12].copy_from_slice(b"WAVE");

    out[12..16].copy_from_slice(b"fmt ");
    out[16..20].copy_from_slice(&16_u32.to_le_bytes());
    out[20..22].copy_from_slice(&FORMAT_IEEE_FLOAT.to_le_bytes());
    out[22..24].copy_from_slice(&channels.to_le_bytes());
    out[24..28].copy_from_slice(&sample_rate.to_le_bytes());
    out[28..32].copy_from_slice(&byte_rate.to_le_bytes());
    out[32..34].copy_from_slice(&block_align.to_le_bytes());
    out[34..36].copy_from_slice(&BITS_PER_SAMPLE.to_le_bytes());

    out[36..40].copy_from_slice(b"data");
    out[40..44].copy_from_slice(&data_bytes.to_le_bytes());
    out
}

impl TakeWriter {
    /// Creates the file and writes a placeholder header.
    ///
    /// ⛔ **The header goes down first, before any audio.** A file that is
    /// created and then filled with raw samples is a file nothing can open until
    /// the moment it is closed — so a crash at any point before that leaves
    /// something unrecoverable. This way the worst case is a header with the
    /// wrong number in it, which [`repair`] fixes.
    ///
    /// # Errors
    /// Anything the filesystem raises.
    pub fn create(path: impl AsRef<Path>, channels: u16, sample_rate: u32) -> io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        // ⛔ **`create_new`, never `create`.** `File::create` TRUNCATES an
        // existing file, and a take is the one thing in this application that
        // cannot be regenerated — a performance happened once. Refusing to open
        // an existing path turns a silent data loss into an error the caller can
        // handle by choosing another name.
        //
        // ⚠ It is also atomic, which a `path.exists()` check is not: the file
        // being finished is written by another thread, so anything that tests
        // and then opens has a window between the two.
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        file.write_all(&header(channels.max(1), sample_rate, 0))?;
        Ok(Self {
            file,
            path,
            channels: channels.max(1),
            sample_rate,
            frames: 0,
            failed: None,
        })
    }

    /// Where the take is being written.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Frames written so far.
    #[must_use]
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// Has a write failed? ⚠ The message, so the UI can name the disk.
    #[must_use]
    pub fn failure(&self) -> Option<&str> {
        self.failed.as_deref()
    }

    /// Appends interleaved samples.
    ///
    /// ⛔ **A failure is remembered rather than propagated to the caller as a
    /// reason to stop caring about the file.** The take up to this point is
    /// real and the producer wants it. The caller stops recording; [`Self::finish`]
    /// still patches the header so what did fit is playable.
    ///
    /// # Errors
    /// The first failure. ⚠ Later calls are no-ops that return the same error,
    /// so a caller that does not check immediately cannot make it worse.
    pub fn write(&mut self, samples: &[f32]) -> io::Result<()> {
        if let Some(why) = &self.failed {
            return Err(io::Error::other(why.clone()));
        }
        // ⚠ One buffer, filled from the slice, rather than a write per sample.
        // A `write_all` per `f32` is four bytes through the whole I/O stack at
        // 48 000 times a second per channel.
        let mut bytes = Vec::with_capacity(samples.len() * 4);
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        match self.file.write_all(&bytes) {
            Ok(()) => {
                self.frames += samples.len() as u64 / u64::from(self.channels);
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                self.failed = Some(message.clone());
                Err(error)
            }
        }
    }

    /// Patches the header with what was actually written and closes the file.
    ///
    /// ⛔ **It runs even after a failed write**, which is the whole point: the
    /// take that fitted on the disk before it filled is still a take.
    ///
    /// # Errors
    /// A seek or write failure while patching. ⚠ If even this fails, the file is
    /// still on disk with every sample in it and [`repair`] can recover it.
    pub fn finish(mut self) -> io::Result<Take> {
        let data_bytes = self.frames * u64::from(self.channels) * 4;
        let patched = header(
            self.channels,
            self.sample_rate,
            u32::try_from(data_bytes).unwrap_or(u32::MAX),
        );
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&patched)?;
        // ⚠ Flushed explicitly. Dropping a `File` ignores the error from its
        // final write, and this is the write that makes the file playable.
        self.file.flush()?;

        Ok(Take {
            path: self.path,
            frames: self.frames,
            channels: self.channels,
            sample_rate: self.sample_rate,
            truncated_by: self.failed,
        })
    }
}

/// A finished take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Take {
    /// Where it is.
    pub path: PathBuf,
    /// How long it is.
    pub frames: u64,
    /// How many channels.
    pub channels: u16,
    /// At what rate.
    pub sample_rate: u32,
    /// ⛔ Why it is shorter than the performance was, if it is.
    ///
    /// ⚠ `Some` means the disk filled or the write failed. The take is still
    /// valid and still playable — this is what the UI says *about* it, rather
    /// than a reason to hide it.
    pub truncated_by: Option<String>,
}

/// Why a take could not be repaired.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RepairError {
    /// The file is smaller than a header.
    TooShort,
    /// It is not a RIFF/WAVE file at all.
    NotAWave,
    /// ⛔ It is a WAVE, but not one Ronin wrote.
    ///
    /// **Repairing it would damage it.** `repair` rewrites the header from the
    /// file's size, which is only correct for a file whose `data` chunk is the
    /// last thing in it — which is true of Ronin's takes and is *not* true of a
    /// sample library, where `LIST`, `cue ` and `smpl` chunks follow the audio.
    /// Believing the size there declares that metadata to be audio.
    NotOurs,
    /// The filesystem refused.
    Io(String),
}

/// Repairs a take whose header was never patched, and reports what it found.
///
/// ⛔ **This is what makes a killed recording recoverable.** The header claims
/// zero bytes of audio because nothing got to patch it; every sample is on disk
/// behind it. Believing the **file size** over the header is the recovery, and
/// it is the same thing every DAW does on relaunch.
///
/// Returns the number of frames the repaired file contains.
///
/// # Errors
/// See [`RepairError`]. ⚠ A file that is already correct is repaired to the same
/// value rather than being an error — recovery runs over every take in a
/// project's folder and most of them will be fine.
pub fn repair(path: impl AsRef<Path>) -> Result<u64, RepairError> {
    let path = path.as_ref();
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(|error| RepairError::Io(error.to_string()))?;

    let length = file
        .metadata()
        .map_err(|error| RepairError::Io(error.to_string()))?
        .len();
    if length < HEADER_BYTES {
        return Err(RepairError::TooShort);
    }

    // ⛔ **The whole header is read and checked against the one we write.**
    // Reading only the magic was the first version of this, and it was a
    // data-loss bug: `repair` opens for *writing*, and recovery is meant to run
    // over a project folder — which contains the producer's samples. A library
    // WAV carries `LIST`, `cue ` and `smpl` chunks after `data`, so believing
    // the file's size there rewrites the header to declare that metadata to be
    // audio: a burst of noise at the end, and the markers gone, on a file Ronin
    // never created.
    let mut head = [0_u8; 44];
    use std::io::Read;
    file.read_exact(&mut head)
        .map_err(|error| RepairError::Io(error.to_string()))?;
    if &head[0..4] != b"RIFF" || &head[8..12] != b"WAVE" {
        return Err(RepairError::NotAWave);
    }

    let channels = u16::from_le_bytes([head[22], head[23]]).max(1);
    let sample_rate = u32::from_le_bytes([head[24], head[25], head[26], head[27]]);
    let declared = u32::from_le_bytes([head[40], head[41], head[42], head[43]]);

    // ⛔ **Only a file with exactly our layout is touched.** A canonical 16-byte
    // `fmt ` at offset 12, IEEE float, and `data` at offset 36 with nothing
    // before it. Anything else — an extended `fmt `, a `JUNK` chunk, PCM integer
    // — is somebody else's file and is left alone.
    let ours = &head[12..16] == b"fmt "
        && u32::from_le_bytes([head[16], head[17], head[18], head[19]]) == 16
        && u16::from_le_bytes([head[20], head[21]]) == FORMAT_IEEE_FLOAT
        && u16::from_le_bytes([head[34], head[35]]) == BITS_PER_SAMPLE
        && &head[36..40] == b"data";
    if !ours {
        return Err(RepairError::NotOurs);
    }

    let data_bytes = length - HEADER_BYTES;
    let block = (u64::from(channels) * 4).max(1);

    // ⛔ **A non-zero declared size means the file is FINISHED, and it is not
    // touched.** This is the precise signal, and the first two attempts at this
    // guard were both wrong:
    //
    //   · Checking only the RIFF magic rewrote anybody's WAV.
    //   · Checking the chunk layout and "only grow" still rewrote a *float*
    //     WAV with `LIST`/`cue `/`smpl` chunks after the audio — which declares
    //     less than the file holds for a perfectly good reason. That version's
    //     own test caught it.
    //
    // `TakeWriter` writes the header once at `create` with **zero**, and once at
    // `finish` with the real size. So `declared == 0` is exactly "this take was
    // never finished", and nothing else in the world says that about a file that
    // has audio in it. A finished file has nothing to recover, so this reports
    // what it already says and writes nothing at all.
    if declared != 0 {
        return Ok(u64::from(declared) / block);
    }
    if data_bytes == 0 {
        // An empty take, correctly finished. Nothing to do and nothing to write.
        return Ok(0);
    }
    // ⚠ Rounded **down** to a whole frame. A kill can land mid-frame, and a
    // payload that is not a multiple of the block alignment makes some players
    // refuse the file and others play a burst of noise at the end.
    let whole = (data_bytes / block) * block;

    let patched = header(
        channels,
        sample_rate,
        u32::try_from(whole).unwrap_or(u32::MAX),
    );
    file.seek(SeekFrom::Start(0))
        .map_err(|error| RepairError::Io(error.to_string()))?;
    file.write_all(&patched)
        .map_err(|error| RepairError::Io(error.to_string()))?;
    file.flush()
        .map_err(|error| RepairError::Io(error.to_string()))?;

    Ok(whole / block)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    /// A unique scratch path. ⚠ Named by test rather than random, so a failure
    /// leaves a file somebody can go and look at.
    fn scratch(name: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        path.push(format!("ronin-take-{name}.wav"));
        let _ = std::fs::remove_file(&path);
        path
    }

    #[test]
    fn the_header_is_exactly_these_bytes() {
        // ⛔ Asserted byte for byte. A header that is subtly wrong opens in one
        // editor and not another, and it is discovered by somebody else later.
        let bytes = header(2, 48_000, 8);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[4..8], &44_u32.to_le_bytes(), "36 + 8 payload");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(&bytes[12..16], b"fmt ");
        assert_eq!(&bytes[16..20], &16_u32.to_le_bytes());
        assert_eq!(&bytes[20..22], &3_u16.to_le_bytes(), "IEEE float");
        assert_eq!(&bytes[22..24], &2_u16.to_le_bytes(), "channels");
        assert_eq!(&bytes[24..28], &48_000_u32.to_le_bytes());
        // Byte rate = rate × channels × 4.
        assert_eq!(&bytes[28..32], &384_000_u32.to_le_bytes());
        assert_eq!(&bytes[32..34], &8_u16.to_le_bytes(), "block align");
        assert_eq!(&bytes[34..36], &32_u16.to_le_bytes(), "bit depth");
        assert_eq!(&bytes[36..40], b"data");
        assert_eq!(&bytes[40..44], &8_u32.to_le_bytes());
    }

    #[test]
    fn a_take_is_openable_before_a_single_sample_is_written() {
        // ⛔ THE crash-safety property. A file that only becomes valid when it
        // is closed is a file that a kill destroys completely.
        let path = scratch("header-first");
        let writer = TakeWriter::create(&path, 2, 48_000).expect("creates");
        let on_disk = std::fs::metadata(writer.path()).expect("exists").len();
        assert_eq!(on_disk, HEADER_BYTES);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn finishing_patches_the_length() {
        let path = scratch("patched");
        let mut writer = TakeWriter::create(&path, 1, 48_000).expect("creates");
        writer.write(&[0.5, -0.5, 0.25, -0.25]).expect("writes");
        let take = writer.finish().expect("finishes");
        assert_eq!(take.frames, 4);

        let mut bytes = Vec::new();
        File::open(&path)
            .expect("opens")
            .read_to_end(&mut bytes)
            .expect("reads");
        assert_eq!(&bytes[40..44], &16_u32.to_le_bytes(), "4 frames × 4 bytes");
        assert_eq!(bytes.len() as u64, HEADER_BYTES + 16);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_samples_round_trip() {
        let path = scratch("roundtrip");
        let mut writer = TakeWriter::create(&path, 1, 48_000).expect("creates");
        writer.write(&[0.25, -0.75]).expect("writes");
        writer.finish().expect("finishes");

        let mut bytes = Vec::new();
        File::open(&path)
            .expect("opens")
            .read_to_end(&mut bytes)
            .expect("reads");
        let first = f32::from_le_bytes([bytes[44], bytes[45], bytes[46], bytes[47]]);
        let second = f32::from_le_bytes([bytes[48], bytes[49], bytes[50], bytes[51]]);
        assert!((first - 0.25).abs() < f32::EPSILON);
        assert!((second + 0.75).abs() < f32::EPSILON);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_killed_take_is_repaired_from_its_size() {
        // ⛔ **The recovery path, and the reason the header goes down first.**
        // Simulates a hard kill: samples on disk, header never patched.
        let path = scratch("killed");
        let mut writer = TakeWriter::create(&path, 2, 48_000).expect("creates");
        writer.write(&[0.1; 200]).expect("writes");
        // ⚠ Dropped without `finish`, exactly as a `SIGKILL` would leave it.
        drop(writer);

        let mut bytes = Vec::new();
        File::open(&path)
            .expect("opens")
            .read_to_end(&mut bytes)
            .expect("reads");
        assert_eq!(
            &bytes[40..44],
            &0_u32.to_le_bytes(),
            "the header still says 0"
        );

        let frames = repair(&path).expect("repairs");
        assert_eq!(frames, 100, "200 samples of stereo is 100 frames");

        let mut after = Vec::new();
        File::open(&path)
            .expect("opens")
            .read_to_end(&mut after)
            .expect("reads");
        assert_eq!(&after[40..44], &800_u32.to_le_bytes());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_repair_rounds_down_to_a_whole_frame() {
        // ⚠ A kill can land mid-frame. A payload that is not a multiple of the
        // block alignment makes some players refuse the file and others play a
        // burst of noise at the end.
        let path = scratch("midframe");
        let mut writer = TakeWriter::create(&path, 2, 48_000).expect("creates");
        writer.write(&[0.1; 8]).expect("writes");
        drop(writer);
        // Append three stray bytes, as an interrupted write would.
        {
            let mut file = std::fs::OpenOptions::new()
                .append(true)
                .open(&path)
                .expect("opens");
            file.write_all(&[1, 2, 3]).expect("appends");
        }

        let frames = repair(&path).expect("repairs");
        assert_eq!(frames, 4, "the partial frame was dropped, not rounded up");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn repairing_a_take_that_is_already_correct_is_not_an_error() {
        // ⚠ Recovery walks every take in a project folder and most are fine.
        let path = scratch("already-fine");
        let mut writer = TakeWriter::create(&path, 1, 48_000).expect("creates");
        writer.write(&[0.1; 16]).expect("writes");
        writer.finish().expect("finishes");
        assert_eq!(repair(&path), Ok(16));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn repairing_refuses_a_wave_that_ronin_did_not_write() {
        // ⛔ **SECURITY / DATA LOSS.** `repair` opens for WRITING and rewrites
        // the first 44 bytes of anything beginning `RIFF....WAVE`. Recovery is
        // meant to run over a project folder — and a project folder contains a
        // producer’s samples.
        //
        // A real sample library WAV carries chunks after `data`: `LIST` for the
        // author and title, `cue ` for markers, `smpl` for loop points. Believing
        // the file size over the header then declares that metadata to be audio,
        // so the header is rewritten to swallow it — the file gains a burst of
        // noise at the end and loses its markers, permanently, on a file Ronin
        // did not create.
        let path = scratch("someone-elses-sample");

        // 8 frames of mono float, then a LIST chunk, as a real library file has.
        let audio: Vec<u8> = (0..8_u32).flat_map(|_| 0.5_f32.to_le_bytes()).collect();
        let list = b"LIST
   INFOIART  ";
        let mut file = Vec::new();
        file.extend_from_slice(&header(1, 48_000, 32));
        file.extend_from_slice(&audio);
        file.extend_from_slice(list);
        std::fs::write(&path, &file).expect("writes");

        let before = std::fs::read(&path).expect("reads");
        let outcome = repair(&path);
        let after = std::fs::read(&path).expect("reads");

        // ⛔ **The assertion that matters is that the bytes did not move.**
        // Reporting the frame count the header already declares is honest — it
        // wrote nothing — and this test asserted `Err` at first, which was the
        // test being wrong rather than the code. What must never happen is the
        // rewrite.
        assert_eq!(before, after, "somebody else’s sample was rewritten");
        assert_eq!(
            outcome,
            Ok(8),
            "it should report what the header already says"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn repairing_refuses_a_wave_that_is_not_our_format_at_all() {
        // ⛔ The other half of the guard. A 16-bit PCM sample — which is most of
        // what is in any sample library — declaring zero data would otherwise be
        // "repaired" from its file size, and its `fmt ` chunk says it is not
        // float, so its byte count means something different.
        let path = scratch("pcm-integer");
        let mut head = header(1, 44_100, 0);
        // Format tag 1 (PCM), 16 bits per sample.
        head[20..22].copy_from_slice(&1_u16.to_le_bytes());
        head[34..36].copy_from_slice(&16_u16.to_le_bytes());
        let mut file = head.to_vec();
        file.extend_from_slice(&[0_u8; 64]);
        std::fs::write(&path, &file).expect("writes");

        let before = std::fs::read(&path).expect("reads");
        assert_eq!(repair(&path), Err(RepairError::NotOurs));
        assert_eq!(
            before,
            std::fs::read(&path).expect("reads"),
            "it rewrote it"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn repairing_something_that_is_not_a_wave_is_refused() {
        // ⛔ Untrusted input: recovery runs over whatever is in the folder.
        let path = scratch("not-a-wave");
        std::fs::write(&path, vec![0_u8; 128]).expect("writes");
        assert_eq!(repair(&path), Err(RepairError::NotAWave));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn repairing_a_stub_shorter_than_a_header_is_refused() {
        let path = scratch("stub");
        std::fs::write(&path, [1, 2, 3]).expect("writes");
        assert_eq!(repair(&path), Err(RepairError::TooShort));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_take_with_no_audio_at_all_is_still_a_valid_file() {
        // ⚠ Arming and stopping without playing anything. It must open, not be
        // a zero-byte file somebody has to delete by hand.
        let path = scratch("empty");
        let writer = TakeWriter::create(&path, 2, 48_000).expect("creates");
        let take = writer.finish().expect("finishes");
        assert_eq!(take.frames, 0);
        assert_eq!(repair(&path), Ok(0));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_failed_write_is_remembered_and_the_take_is_still_finished() {
        // ⛔ The roadmap's own words: *"disk-full stops cleanly and KEEPS the
        // take up to that point with a name, rather than discarding it"*.
        // ⚠ Simulated by closing the file underneath the writer, because
        // filling a real disk in a test is not a thing anyone should do.
        let path = scratch("disk-full");
        let mut writer = TakeWriter::create(&path, 1, 48_000).expect("creates");
        writer.write(&[0.5; 8]).expect("the first write is fine");
        writer.failed = Some("No space left on device".to_owned());

        assert!(writer.write(&[0.5; 8]).is_err(), "it kept writing");
        let take = writer.finish().expect("finishes anyway");

        assert_eq!(take.frames, 8, "the take kept what fitted");
        assert_eq!(
            take.truncated_by.as_deref(),
            Some("No space left on device")
        );
        // ⛔ And the file is playable.
        assert_eq!(repair(&path), Ok(8));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn creating_a_take_over_an_existing_file_fails_rather_than_truncating() {
        // ⛔ **A performance happened once.** `File::create` truncates, so a
        // name collision destroyed the take being written instead of failing —
        // and `record_stop` now closes the file on a writer thread, so the file
        // being overwritten can be one that is still open.
        //
        // ⚠ Found at Phase Gate 2 by the security review, which noticed
        // `record_start`'s comment claimed a monotonic counter while the code
        // used a millisecond wall clock.
        let path = scratch("no-truncate");
        let _ = std::fs::remove_file(&path);

        let first = TakeWriter::create(&path, 1, 48_000);
        assert!(first.is_ok(), "the first take should open");
        drop(first);
        let before = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
        assert!(before > 0, "the header should have been written");

        let second = TakeWriter::create(&path, 1, 48_000);
        let Err(error) = second else {
            panic!("a second take opened over the first — it has been truncated");
        };
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);

        let after = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
        assert_eq!(after, before, "the existing take was modified");
        let _ = std::fs::remove_file(&path);
    }
}
