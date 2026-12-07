//! ⛔⛔ **A `.wav` FILE'S OWN REGIONS AND CUE POINTS** — TASK-437S (FL Studio's *chop by file
//! regions*, by function: an editor that marked slices or regions into a file has said where it
//! is cut, and the arrangement's *Chop at the file's regions* cuts there).
//!
//! ⚠ The RIFF `cue ` chunk lists the points (a frame each); a `LIST`/`adtl` chunk's `ltxt`
//! sub-chunks give a point a length, which makes it a region. Both are read; nothing else in
//! the file is.
//!
//! ⛔ **Untrusted bytes, so every count and length is checked against the file's own size**
//! before it is used, exactly as [`crate::peaks`] reads the header — and the path goes through
//! the same local-file guard, so a hostile project naming a network share opens nothing.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use crate::peaks::{local_file, PeakError};

/// ⚠ The most cue points read from one file: past this it is not an editor's slices.
pub const MAX_CUES: usize = 4_096;

/// One cue point, or a region when it has a length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cue {
    /// Where it is, in the file's own frames.
    pub frame: u64,
    /// How long the region runs, in frames — zero for a point.
    pub length: u64,
}

/// ⛔ **Every cue point and region in a `.wav`**, in frame order.
///
/// # Errors
/// [`PeakError`]: the path is not a local file, it cannot be read, it is not a WAVE, or a chunk
/// claims more than the file holds.
pub fn cues(path: impl AsRef<Path>) -> Result<Vec<Cue>, PeakError> {
    let path = path.as_ref();
    // ⛔ Before anything touches the path: a share on another host is a request, not a read.
    local_file(path)?;
    let file = File::open(path)?;
    let length = file.metadata()?.len();
    let mut reader = BufReader::new(file);

    let mut riff = [0_u8; 12];
    reader
        .read_exact(&mut riff)
        .map_err(|_| PeakError::NotWave)?;
    if &riff[0..4] != b"RIFF" || &riff[8..12] != b"WAVE" {
        return Err(PeakError::NotWave);
    }

    let mut points: Vec<(u32, u64)> = Vec::new();
    let mut lengths: BTreeMap<u32, u64> = BTreeMap::new();
    let mut at = 12_u64;
    // ⚠ Bounded by the file's own size, so chunk headers that loop cannot spin here.
    while at + 8 <= length {
        reader.seek(SeekFrom::Start(at))?;
        let mut header = [0_u8; 8];
        if reader.read_exact(&mut header).is_err() {
            break;
        }
        let id = [header[0], header[1], header[2], header[3]];
        let size = u64::from(word(&header[4..8]));
        let body = at + 8;
        if body + size > length {
            // ⚠ An interrupted take's `data` runs past the end; what follows it cannot exist.
            if &id == b"data" {
                break;
            }
            return Err(PeakError::Truncated);
        }
        if &id == b"cue " {
            points = cue_points(&mut reader, size)?;
        } else if &id == b"LIST" && size >= 4 {
            read_regions(&mut reader, body, size, &mut lengths)?;
        }
        at = body + size + (size % 2);
    }

    let mut cues: Vec<Cue> = points
        .into_iter()
        .map(|(id, frame)| Cue {
            frame,
            length: lengths.get(&id).copied().unwrap_or(0),
        })
        .collect();
    cues.sort_by_key(|cue| (cue.frame, cue.length));
    cues.dedup();
    Ok(cues)
}

/// A little-endian `u32` from four bytes.
fn word(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// ⛔ The `cue ` chunk's points, `(id, frame)` — its count checked against its own size first.
fn cue_points(reader: &mut BufReader<File>, size: u64) -> Result<Vec<(u32, u64)>, PeakError> {
    let mut count = [0_u8; 4];
    reader.read_exact(&mut count)?;
    let count = u64::from(word(&count));
    if 4 + count.saturating_mul(24) > size {
        return Err(PeakError::Truncated);
    }
    let count = usize::try_from(count).unwrap_or(usize::MAX).min(MAX_CUES);
    let mut points = Vec::with_capacity(count);
    let mut point = [0_u8; 24];
    for _ in 0..count {
        reader.read_exact(&mut point)?;
        // ⚠ The id, and the sample offset into the data — the frame (`dwSampleOffset`).
        points.push((word(&point[0..4]), u64::from(word(&point[20..24]))));
    }
    Ok(points)
}

/// ⛔ A `LIST`/`adtl` chunk's `ltxt` lengths, by cue id. ⚠ Any other list is passed over.
fn read_regions(
    reader: &mut BufReader<File>,
    body: u64,
    size: u64,
    lengths: &mut BTreeMap<u32, u64>,
) -> Result<(), PeakError> {
    let mut kind = [0_u8; 4];
    reader.read_exact(&mut kind)?;
    if &kind != b"adtl" {
        return Ok(());
    }
    let end = body + size;
    let mut at = body + 4;
    while at + 8 <= end && lengths.len() < MAX_CUES {
        reader.seek(SeekFrom::Start(at))?;
        let mut header = [0_u8; 8];
        reader.read_exact(&mut header)?;
        let sub = u64::from(word(&header[4..8]));
        if at + 8 + sub > end {
            return Err(PeakError::Truncated);
        }
        if &header[0..4] == b"ltxt" && sub >= 8 {
            let mut fields = [0_u8; 8];
            reader.read_exact(&mut fields)?;
            lengths.insert(word(&fields[0..4]), u64::from(word(&fields[4..8])));
        }
        at += 8 + sub + (sub % 2);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny mono 16-bit `.wav` with `extra` chunks after its data.
    fn wave(extra: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend_from_slice(b"WAVE");
        body.extend_from_slice(b"fmt ");
        body.extend_from_slice(&16_u32.to_le_bytes());
        body.extend_from_slice(&1_u16.to_le_bytes());
        body.extend_from_slice(&1_u16.to_le_bytes());
        body.extend_from_slice(&48_000_u32.to_le_bytes());
        body.extend_from_slice(&96_000_u32.to_le_bytes());
        body.extend_from_slice(&2_u16.to_le_bytes());
        body.extend_from_slice(&16_u16.to_le_bytes());
        body.extend_from_slice(b"data");
        body.extend_from_slice(&8_u32.to_le_bytes());
        body.extend_from_slice(&[0; 8]);
        for (id, bytes) in extra {
            body.extend_from_slice(*id);
            body.extend_from_slice(&u32::try_from(bytes.len()).unwrap().to_le_bytes());
            body.extend_from_slice(bytes);
            if bytes.len() % 2 == 1 {
                body.push(0);
            }
        }
        let mut file = b"RIFF".to_vec();
        file.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
        file.extend_from_slice(&body);
        file
    }

    /// A `cue ` chunk naming `(id, frame)` points.
    fn cue_chunk(points: &[(u32, u32)]) -> Vec<u8> {
        let mut bytes = u32::try_from(points.len()).unwrap().to_le_bytes().to_vec();
        for &(id, frame) in points {
            bytes.extend_from_slice(&id.to_le_bytes());
            bytes.extend_from_slice(&frame.to_le_bytes());
            bytes.extend_from_slice(b"data");
            bytes.extend_from_slice(&0_u32.to_le_bytes());
            bytes.extend_from_slice(&0_u32.to_le_bytes());
            bytes.extend_from_slice(&frame.to_le_bytes());
        }
        bytes
    }

    /// A `LIST`/`adtl` chunk giving cue `id` a length of `frames`.
    fn region(id: u32, frames: u32) -> Vec<u8> {
        let mut ltxt = id.to_le_bytes().to_vec();
        ltxt.extend_from_slice(&frames.to_le_bytes());
        ltxt.extend_from_slice(b"rgn ");
        ltxt.extend_from_slice(&[0; 8]);
        let mut bytes = b"adtl".to_vec();
        bytes.extend_from_slice(b"ltxt");
        bytes.extend_from_slice(&u32::try_from(ltxt.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(&ltxt);
        bytes
    }

    fn written(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("wavelyne-regions-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn cue_points_are_read_in_frame_order() {
        let path = written(
            "points.wav",
            &wave(&[(b"cue ", cue_chunk(&[(2, 900), (1, 300)]))]),
        );
        assert_eq!(
            cues(&path).unwrap(),
            vec![
                Cue {
                    frame: 300,
                    length: 0
                },
                Cue {
                    frame: 900,
                    length: 0
                }
            ]
        );
    }

    #[test]
    fn a_region_carries_its_length() {
        let path = written(
            "region.wav",
            &wave(&[
                (b"cue ", cue_chunk(&[(7, 1_000)])),
                (b"LIST", region(7, 4_000)),
            ]),
        );
        assert_eq!(
            cues(&path).unwrap(),
            vec![Cue {
                frame: 1_000,
                length: 4_000
            }]
        );
    }

    #[test]
    fn a_file_with_no_cues_has_none() {
        let path = written("plain.wav", &wave(&[]));
        assert_eq!(cues(&path).unwrap(), Vec::new());
    }

    #[test]
    fn a_count_past_the_chunk_is_refused() {
        // ⛔ It claims a thousand points in a chunk that holds one.
        let mut lying = cue_chunk(&[(1, 10)]);
        lying[0..4].copy_from_slice(&1_000_u32.to_le_bytes());
        let path = written("lying.wav", &wave(&[(b"cue ", lying)]));
        assert!(matches!(cues(&path), Err(PeakError::Truncated)));
    }

    #[test]
    fn a_network_path_opens_nothing() {
        assert!(matches!(
            cues(r"\\attacker.example\share\a.wav"),
            Err(PeakError::NotLocal)
        ));
    }
}
