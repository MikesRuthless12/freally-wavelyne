//! ⛔⛔ **A RENDER KEPT ON DISK, NOT IN MEMORY** — Phase M6, TASK-422 (FR-129).
//!
//! ▶ Some exports must see the whole song before they can write its first
//! sample: a normalised file needs the song's peak, a master for a destination
//! needs its integrated loudness. They used to hold the whole render in memory
//! to find out, which is why no export could be longer than ten minutes. ⛔
//! **A spool is that render written to a temporary file as it comes** — raw
//! interleaved `f32`, little-endian, beside the export — and read back a block
//! at a time, as often as the export needs to pass over it. What it holds in
//! memory is one block, whatever the song's length.
//!
//! ⚠ **Its cost is disk, said out loud**: eight bytes a stereo frame, 460 MB
//! for twenty minutes at 48 kHz, for the length of the export. ⛔ **Removed on
//! drop**, whatever happened — a failed or cancelled export leaves no spool.

use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

/// The frames a spool hands back at a time.
pub const READ_FRAMES: usize = 4_096;

/// ⛔ **A spool's path in the temporary folder**, for a render with no export
/// folder of its own (*Mix it for me*, TASK-420): `stem`, this process, this
/// render's own number and 64 bits nobody else can guess (`name_for`),
/// `.part` — the first such name nothing stands at (`free`). ⚠ Review 425.2:
/// it was named by the process alone, so two renders at once shared one file.
/// [`Spool::create`] still never writes through whatever it finds at the name.
#[must_use]
pub fn temporary(stem: &str) -> PathBuf {
    static RENDERS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    free(|| {
        let render = RENDERS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        name_for(stem, std::process::id(), render)
    })
}

/// A spool's name in the temporary folder: `stem`, the process, the render's
/// number — ⛔ and 64 bits nobody else can guess ([`unguessable`]): 425.2's
/// last batch (CR3'). ▶ The process's number and a count from 0 were a name
/// any user of a Linux machine — whose temporary folder they all share — could
/// work out and take first, and *Mix it for me* then refused to run.
fn name_for(stem: &str, process: u32, render: u64) -> PathBuf {
    std::env::temp_dir().join(format!(
        "{stem}-{process}-{render}-{:016x}.part",
        unguessable()
    ))
}

/// ⛔ **64 bits drawn from the operating system's random source**, through
/// `std` alone: a [`std::collections::hash_map::RandomState`]'s keys come from
/// it (once a thread, then stepped), and a hash under keys nobody else holds is
/// a number nobody else can work out — the clock mixed in, so two of one
/// thread differ by more than a step of their keys.
fn unguessable() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos()),
    );
    hasher.finish()
}

/// How many names [`free`] tries before it takes the last one regardless.
const NAMES_TRIED: usize = 16;

/// ⛔ **The first of the names `names` offers that nothing stands at** —
/// 425.2's last batch (CR3'). ▶ [`Spool::create`] removes whatever it finds at
/// its name, and another user's file in a shared temporary folder is not this
/// user's to remove: the render was refused. ⚠ A name taken is stepped over,
/// up to [`NAMES_TRIED`]; the last one tried is answered all the same, and
/// [`Spool::create`]'s refusal says why.
fn free(mut names: impl FnMut() -> PathBuf) -> PathBuf {
    let mut name = names();
    for _ in 1..NAMES_TRIED {
        match std::fs::symlink_metadata(&name) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            _ => name = names(),
        }
    }
    name
}

/// ⛔ **A render written to disk as it comes**, read back as often as needed.
#[derive(Debug)]
pub struct Spool {
    path: PathBuf,
    writer: Option<BufWriter<File>>,
    channels: usize,
    samples: u64,
    peak: f32,
    /// The bytes of the block being written, reused.
    bytes: Vec<u8>,
}

impl Spool {
    /// A spool at `path` (a temporary the export owns) of `channels`-channel
    /// frames.
    ///
    /// # Errors
    /// The disk refused the file.
    pub fn create(path: &Path, channels: usize) -> io::Result<Self> {
        // ⛔⛔ **A FILE OF ITS OWN, NEVER WHAT WAS AT `path`** — review 425.2
        // (security). ▶ `File::create` opened whatever it found there and
        // truncated it, so a link planted at a spool's predictable name (*Mix
        // it for me*'s is in the shared temporary folder) had a whole render
        // written into the file it pointed at. ⚠ Whatever is there — a spool a
        // killed export left, or a link — is removed, never written through;
        // the spool is made new (`create_new`: refused, not followed, should
        // something take the name back in between), and on Unix it is this
        // user's alone — a mix nobody has released.
        std::fs::remove_file(path).or_else(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(error)
            }
        })?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let file = options.open(path)?;
        Ok(Self {
            path: path.to_path_buf(),
            writer: Some(BufWriter::new(file)),
            channels: channels.max(1),
            samples: 0,
            peak: 0.0,
            bytes: Vec::new(),
        })
    }

    /// The next interleaved samples, written.
    ///
    /// # Errors
    /// The disk refused them, or the spool was already read.
    pub fn push(&mut self, samples: &[f32]) -> io::Result<()> {
        let Some(writer) = self.writer.as_mut() else {
            return Err(io::Error::other("the spool was already read back"));
        };
        self.bytes.clear();
        for &sample in samples {
            self.peak = self.peak.max(sample.abs());
            self.bytes.extend_from_slice(&sample.to_le_bytes());
        }
        writer.write_all(&self.bytes)?;
        self.samples += samples.len() as u64;
        Ok(())
    }

    /// Frames written.
    #[must_use]
    pub fn frames(&self) -> u64 {
        self.samples / self.channels as u64
    }

    /// The loudest sample written (its magnitude).
    #[must_use]
    pub fn peak(&self) -> f32 {
        self.peak
    }

    /// ⛔ **What the spool holds in memory, in bytes** — the block being
    /// written and the file's buffer. Never the song.
    #[must_use]
    pub fn held_bytes(&self) -> usize {
        self.bytes.capacity() + self.writer.as_ref().map_or(0, BufWriter::capacity)
    }

    /// ⛔ **Done writing**: the file flushed and closed to writes, so that any
    /// number of passes, on any number of threads, may read it at once
    /// ([`Spool::read_shared`]). [`Spool::push`] refuses after it.
    ///
    /// # Errors
    /// The disk refused the last of the writes.
    pub fn seal(&mut self) -> io::Result<()> {
        if let Some(mut writer) = self.writer.take() {
            writer.flush()?;
        }
        Ok(())
    }

    /// Every sample written, from the first, handed to `each` [`READ_FRAMES`]
    /// at a time. May be called again: each pass reads the file from the top.
    ///
    /// # Errors
    /// The disk refused, or `each` did (its error carried through).
    pub fn read(&mut self, each: &mut dyn FnMut(&[f32]) -> io::Result<()>) -> io::Result<()> {
        self.seal()?;
        self.read_shared(each)
    }

    /// [`Spool::read`] from a [sealed](Spool::seal) spool, by shared reference:
    /// each call opens the file afresh, so passes on several threads never share
    /// a cursor (TASK-424: the masters of one rate, side by side).
    ///
    /// # Errors
    /// The spool is not sealed yet, the disk refused, or `each` did.
    pub fn read_shared(&self, each: &mut dyn FnMut(&[f32]) -> io::Result<()>) -> io::Result<()> {
        if self.writer.is_some() {
            return Err(io::Error::other(
                "the spool is still being written: seal it before reading it shared",
            ));
        }
        let mut file = BufReader::new(File::open(&self.path)?);
        let width = READ_FRAMES * self.channels;
        let mut bytes = vec![0_u8; width * 4];
        let mut samples = Vec::with_capacity(width);
        let mut left = self.samples;
        while left > 0 {
            let take = usize::try_from(left).unwrap_or(usize::MAX).min(width);
            file.read_exact(&mut bytes[..take * 4])?;
            samples.clear();
            samples.extend(
                bytes[..take * 4]
                    .chunks_exact(4)
                    .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
            );
            each(&samples)?;
            left -= take as u64;
        }
        Ok(())
    }
}

impl Drop for Spool {
    fn drop(&mut self) {
        drop(self.writer.take());
        let _ = std::fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spool_gives_back_what_it_took_as_often_as_asked_and_leaves_nothing() {
        let path = std::env::temp_dir().join("wavelyne-spool-test.f32");
        let mut spool = Spool::create(&path, 2).expect("creates");
        #[allow(clippy::cast_precision_loss)]
        let song: Vec<f32> = (0..20_001 * 2).map(|n| (n as f32 * 0.001).sin()).collect();
        for piece in song.chunks(2 * 777) {
            spool.push(piece).expect("writes");
        }
        assert_eq!(spool.frames(), 20_001);
        let held = spool.held_bytes();
        assert!(held < 64 * 1024, "the spool held {held} bytes");
        for _ in 0..2 {
            let mut back = Vec::new();
            spool
                .read(&mut |block| {
                    assert!(block.len() <= READ_FRAMES * 2);
                    back.extend_from_slice(block);
                    Ok(())
                })
                .expect("reads");
            assert_eq!(back, song);
        }
        assert!((spool.peak() - song.iter().fold(0.0_f32, |m, s| m.max(s.abs()))).abs() < 1e-9);
        // ⛔ Sealed, it reads on several threads at once, each from the top.
        spool.seal().expect("sealed");
        let shared = &spool;
        std::thread::scope(|scope| {
            let readers: Vec<_> = (0..3)
                .map(|_| {
                    scope.spawn(|| {
                        let mut back = Vec::new();
                        shared
                            .read_shared(&mut |block| {
                                back.extend_from_slice(block);
                                Ok(())
                            })
                            .expect("reads shared");
                        back
                    })
                })
                .collect();
            for reader in readers {
                assert_eq!(reader.join().expect("a reader"), song);
            }
        });
        drop(spool);
        assert!(!path.exists(), "⛔ the spool outlived the export");
    }

    /// ⛔⛔ **A SPOOL NEVER WRITES THROUGH WHATEVER WAS ALREADY AT ITS PATH** —
    /// review 425.2 (security). ▶ `File::create` opened what it found there and
    /// truncated it: a link planted at a spool's predictable name (*Mix it for
    /// me*'s is in the shared temporary folder) had the render written into the
    /// file it pointed at. ⚠ A hard link stands in for the planted symbolic one:
    /// it needs no privilege on any platform, and `create` truncated through it
    /// the same way.
    #[test]
    fn a_spool_never_writes_through_a_file_already_at_its_path() {
        let dir =
            std::env::temp_dir().join(format!("wavelyne-spool-planted-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        let precious = dir.join("precious.txt");
        std::fs::write(&precious, b"keep me").expect("written");
        let path = dir.join("planted.part");
        std::fs::hard_link(&precious, &path).expect("a link at the spool's path");

        let mut spool = Spool::create(&path, 2).expect("creates");
        spool.push(&[0.5, -0.5, 0.25, -0.25]).expect("writes");
        let mut back = Vec::new();
        spool
            .read(&mut |block| {
                back.extend_from_slice(block);
                Ok(())
            })
            .expect("reads");
        assert_eq!(back, [0.5, -0.5, 0.25, -0.25]);
        drop(spool);

        assert_eq!(
            std::fs::read(&precious).expect("still there"),
            b"keep me",
            "⛔ the spool wrote through a file planted at its path"
        );
        assert!(!path.exists(), "⛔ the spool outlived the export");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ⛔ **Two renders in one process never share a temporary spool** —
    /// review 425.2 (security, with slice G). ▶ *Mix it for me*'s spool was
    /// named by the process alone, so a second run beside the first took the
    /// same file — and the name was one anybody on the machine could predict.
    #[test]
    fn two_temporary_spools_in_one_process_are_two_files() {
        let (one, two) = (
            temporary("wavelyne-spool-twice"),
            temporary("wavelyne-spool-twice"),
        );
        assert_ne!(one, two, "⛔ two renders were handed one spool");
        let mut first = Spool::create(&one, 2).expect("the first");
        let mut second = Spool::create(&two, 2).expect("the second, beside it");
        first.push(&[0.25, 0.25]).expect("writes");
        second.push(&[-0.5, -0.5]).expect("writes");
        for (spool, wanted) in [(&mut first, [0.25, 0.25]), (&mut second, [-0.5, -0.5])] {
            let mut back = Vec::new();
            spool
                .read(&mut |block| {
                    back.extend_from_slice(block);
                    Ok(())
                })
                .expect("reads");
            assert_eq!(back, wanted, "⛔ one render read the other's spool");
        }
    }

    /// ⛔⛔ **Two processes never name a spool alike** — 425.2's last batch
    /// (CR3'). ▶ A temporary spool was named by the process's number and a
    /// count from 0, in the temporary folder every user of a Linux machine
    /// shares: anybody could plant a file at the next name, and *Mix it for me*
    /// refused to run. ⚠ "Two processes" is one number and both counts at 0 —
    /// a process number used again, each counting from the start.
    #[test]
    fn two_processes_never_name_a_spool_alike() {
        let one = name_for("wavelyne-spool-two", 4_242, 0);
        let two = name_for("wavelyne-spool-two", 4_242, 0);
        assert_ne!(
            one, two,
            "⛔ two processes' first spools took one name — anybody could take it first"
        );
    }

    /// ⛔⛔ **A name somebody else took is stepped over, never refused** — 425.2's
    /// last batch (CR3'). ▶ [`Spool::create`] removes whatever stands at its
    /// name first, and another user's file in a shared temporary folder is not
    /// this user's to remove: the render refused. ⚠ A folder stands in for it —
    /// no platform removes one as a file.
    #[test]
    fn a_name_already_taken_is_stepped_over() {
        let at = std::env::temp_dir();
        let taken = at.join(format!("wavelyne-spool-taken-{}.part", std::process::id()));
        let fresh = at.join(format!("wavelyne-spool-fresh-{}.part", std::process::id()));
        let _ = std::fs::remove_dir_all(&taken);
        let _ = std::fs::remove_file(&fresh);
        std::fs::create_dir_all(&taken).expect("somebody else's, at the first name");
        let mut offered = vec![fresh.clone(), taken.clone()];
        let chosen = free(|| offered.pop().unwrap_or_else(|| fresh.clone()));
        assert_eq!(
            chosen, fresh,
            "⛔ the spool took a name somebody else holds"
        );
        let spool = Spool::create(&chosen, 2);
        assert!(spool.is_ok(), "⛔ the spool was refused: {:?}", spool.err());
        drop(spool);
        assert!(taken.is_dir(), "somebody else's is left where it was");
        let _ = std::fs::remove_dir_all(&taken);
    }

    /// ⛔ **On Unix a spool is this user's alone** (review 425.2): it is a whole
    /// mix nobody has released, and the temporary folder is shared.
    #[cfg(unix)]
    #[test]
    fn a_spool_is_readable_by_this_user_alone() {
        use std::os::unix::fs::PermissionsExt;
        let path =
            std::env::temp_dir().join(format!("wavelyne-spool-mode-{}.f32", std::process::id()));
        let spool = Spool::create(&path, 2).expect("creates");
        let mode = std::fs::metadata(&path)
            .expect("there")
            .permissions()
            .mode();
        drop(spool);
        assert_eq!(mode & 0o077, 0, "⛔ a spool others can read: {mode:o}");
    }

    #[test]
    fn a_spool_still_being_written_is_not_read_shared() {
        let path = std::env::temp_dir().join("wavelyne-spool-unsealed.f32");
        let mut spool = Spool::create(&path, 2).expect("creates");
        spool.push(&[0.25, -0.25]).expect("writes");
        assert!(spool.read_shared(&mut |_| Ok(())).is_err());
        spool.seal().expect("sealed");
        assert!(
            spool.push(&[0.5, 0.5]).is_err(),
            "⛔ written after it was sealed"
        );
        let mut back = Vec::new();
        spool
            .read_shared(&mut |block| {
                back.extend_from_slice(block);
                Ok(())
            })
            .expect("reads");
        assert_eq!(back, [0.25, -0.25]);
    }
}
