//! The default kits' files, as files.
//!
//! ⛔ **Every chunk word-aligned** (found by the RC mark, 2026-11-12): kitgen
//! wrote no pad byte after an odd-length `data` chunk (fixed in `357db093`),
//! and 187 of the committed kit WAVs carried it. RIFF wants every chunk to
//! start on an even offset; a strict reader (some DAWs, if a pad is dragged
//! out) refuses or misreads a file that ends a byte short.

use std::path::{Path, PathBuf};

fn wavs(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("a kits folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            wavs(&path, out);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
        {
            out.push(path);
        }
    }
}

#[test]
fn every_kit_wav_is_word_aligned_with_a_true_riff_size() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/kits");
    let mut files = Vec::new();
    wavs(&root, &mut files);
    assert!(files.len() > 100, "found {} kit WAVs", files.len());

    let mut wrong = Vec::new();
    for path in &files {
        let bytes = std::fs::read(path).expect("a kit WAV reads");
        let riff = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        if riff != bytes.len() - 8 {
            wrong.push(format!(
                "{}: RIFF size {riff}, file {}",
                path.display(),
                bytes.len() - 8
            ));
            continue;
        }
        let mut at = 12;
        while at + 8 <= bytes.len() {
            let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
            // The chunk, then its pad byte when its size is odd.
            at += 8 + size + (size & 1);
        }
        if at != bytes.len() {
            wrong.push(format!(
                "{}: chunks end at {at}, file is {}",
                path.display(),
                bytes.len()
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} kit WAVs:\n{}",
        wrong.len(),
        files.len(),
        wrong.join("\n")
    );
}
