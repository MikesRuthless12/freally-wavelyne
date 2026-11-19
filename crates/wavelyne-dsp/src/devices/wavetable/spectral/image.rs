//! ⛔⛔ **A producer's own PNG, read as a spectrum** (TASK-666) — through the app, off the audio
//! thread: the file's bytes in, the patch's `SPEC` image out.
//!
//! ▶ **What the picture means.** Left to right is time; bottom to top is the note's harmonics,
//! the bottom row the fundamental and the top harmonic [`IMAGE_ROWS`]; brightness is level
//! (black is silence, white full, 60 dB between). The way an image synthesiser has always read a
//! picture (the photo-optical tone wheels of the 1950s, the drawn-sound programs since) — a
//! technique decades older than any product, and none of their code or names.
//!
//! ⛔ **Untrusted, and bounded before anything is believed**: the file's size, the signature,
//! the header's width and height (each at most [`MAX_SIDE`]) are checked before the pixels are
//! decoded, the decoder itself runs under a byte limit, and a file that is not whole — cut short,
//! a chunk that lies about its length, a checksum that does not match — is refused with
//! [`ImageError`], never a panic. The picture is then reduced to at most
//! [`MAX_IMAGE_COLUMNS`] × [`IMAGE_ROWS`] brightnesses: the blob never holds the file.

use std::io::Cursor;

use wavelyne_wavetable::state::{PatchState, SpectralImage, IMAGE_ROWS, MAX_IMAGE_COLUMNS};

/// ⛔ The largest file read, in bytes.
pub const MAX_FILE_BYTES: usize = 32 << 20;

/// ⛔ The widest and tallest picture read, in pixels.
pub const MAX_SIDE: u32 = 8_192;

/// The most the decoder may allocate while it reads, in bytes.
const DECODE_LIMIT: usize = 96 << 20;

/// The eight bytes every PNG starts with.
const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Why a picture was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageError {
    /// Past [`MAX_FILE_BYTES`], or wider or taller than [`MAX_SIDE`].
    TooLarge,
    /// Not a PNG, or one that is not whole.
    Malformed,
    /// A picture with no pixels.
    Empty,
    /// The patch it was to go into was not one.
    Patch,
}

impl std::fmt::Display for ImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            // ⚠ All three limits (TASK-676.2): a picture inside the first two is still refused past
            // the third, and was told only of those two.
            Self::TooLarge => {
                "the picture is too large (at most 8192 pixels a side, 32 MB, and 96 MB of pixels)"
            }
            Self::Malformed => "the file is not a whole PNG",
            Self::Empty => "the picture has no pixels",
            Self::Patch => "the patch's data could not be read",
        })
    }
}

impl std::error::Error for ImageError {}

/// ⛔ A whole PNG, decoded: its pixels and how to read each one's brightness.
struct Decoded {
    /// The pixels, row after row, `line_size` bytes a row.
    pixels: Vec<u8>,
    /// Bytes a row.
    line_size: usize,
    /// Samples a pixel.
    channels: usize,
    /// Pixels across.
    width: usize,
    /// Pixels down.
    height: usize,
}

impl Decoded {
    /// ⛔ **A PNG decoded**, or refused: size, signature and header checked before the pixels,
    /// the decoder under a byte limit, the file read to its end.
    fn of(bytes: &[u8]) -> Result<Self, ImageError> {
        if bytes.len() > MAX_FILE_BYTES {
            return Err(ImageError::TooLarge);
        }
        if bytes.get(..SIGNATURE.len()) != Some(&SIGNATURE[..]) {
            return Err(ImageError::Malformed);
        }
        let mut decoder = png::Decoder::new_with_limits(
            Cursor::new(bytes),
            png::Limits {
                bytes: DECODE_LIMIT,
            },
        );
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let (width, height) = decoder
            .read_header_info()
            .map_err(|_| ImageError::Malformed)?
            .size();
        if width == 0 || height == 0 {
            return Err(ImageError::Empty);
        }
        if width > MAX_SIDE || height > MAX_SIDE {
            return Err(ImageError::TooLarge);
        }
        let mut reader = decoder.read_info().map_err(|_| ImageError::Malformed)?;
        let size = reader
            .output_buffer_size()
            .filter(|size| *size <= DECODE_LIMIT)
            .ok_or(ImageError::TooLarge)?;
        let mut pixels = vec![0_u8; size];
        let info = reader
            .next_frame(&mut pixels)
            .map_err(|_| ImageError::Malformed)?;
        // ⚠ To its end: a file cut short after its pixels, or with a bad chunk after them, is
        // not whole either.
        reader.finish().map_err(|_| ImageError::Malformed)?;
        if info.bit_depth != png::BitDepth::Eight {
            return Err(ImageError::Malformed);
        }
        let channels = info.color_type.samples();
        let (width, height) = (info.width as usize, info.height as usize);
        if width == 0 || height == 0 || info.line_size < width * channels {
            return Err(ImageError::Empty);
        }
        Ok(Self {
            pixels,
            line_size: info.line_size,
            channels,
            width,
            height,
        })
    }

    /// Pixel (`x`, `y` from the top)'s brightness, 0 to 1: luminance (Rec. 709), times its
    /// alpha.
    fn brightness(&self, x: usize, y: usize) -> f64 {
        let at = y * self.line_size + x * self.channels;
        let Some(pixel) = self.pixels.get(at..at + self.channels) else {
            return 0.0;
        };
        let value = |index: usize| f64::from(pixel[index]) / 255.0;
        match self.channels {
            1 => value(0),
            2 => value(0) * value(1),
            3 => 0.2126 * value(0) + 0.7152 * value(1) + 0.0722 * value(2),
            _ => (0.2126 * value(0) + 0.7152 * value(1) + 0.0722 * value(2)) * value(3),
        }
    }

    /// The mean brightness of the cell of a `columns × rows` grid at (`column`, `row`) — rows
    /// counted from the bottom of the picture when `from_bottom`, else from the top — 0 to 255.
    fn cell(
        &self,
        column: usize,
        columns: usize,
        row: usize,
        rows: usize,
        from_bottom: bool,
    ) -> u8 {
        let (x0, x1) = span(column, columns, self.width);
        let (y0, y1) = span(row, rows, self.height);
        let mut sum = 0.0;
        let mut count = 0.0;
        for y in y0..y1 {
            let y = if from_bottom { self.height - 1 - y } else { y };
            for x in x0..x1 {
                sum += self.brightness(x, y);
                count += 1.0;
            }
        }
        let mean = if count > 0.0 { sum / count } else { 0.0 };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let level = (mean.clamp(0.0, 1.0) * 255.0).round() as u8;
        level
    }
}

/// ⛔⛔ **Read a PNG as a spectrum**, or refuse it. Off the audio thread.
///
/// # Errors
///
/// [`ImageError`]: too large, not a whole PNG, or no pixels.
pub fn read_png(bytes: &[u8]) -> Result<SpectralImage, ImageError> {
    let decoded = Decoded::of(bytes)?;
    let columns = decoded.width.min(MAX_IMAGE_COLUMNS);
    let mut data = vec![0_u8; columns * IMAGE_ROWS];
    for column in 0..columns {
        for row in 0..IMAGE_ROWS {
            // ⚠ Row 0 is the bottom of the picture: the fundamental.
            data[column * IMAGE_ROWS + row] = decoded.cell(column, columns, row, IMAGE_ROWS, true);
        }
    }
    SpectralImage::new(columns, data).ok_or(ImageError::Empty)
}

/// ⛔ **A PNG's brightness on a grid of at most `columns × rows`** (TASK-674: the wavetable
/// editor's image import), row after row from the top, `0 ..= 255` — and the grid's own width and
/// height (never wider or taller than the picture). The same checks as [`read_png`].
///
/// # Errors
///
/// [`ImageError`]: too large, not a whole PNG, or no pixels.
pub fn luminance(
    bytes: &[u8],
    columns: usize,
    rows: usize,
) -> Result<(Vec<u8>, usize, usize), ImageError> {
    let decoded = Decoded::of(bytes)?;
    let width = decoded.width.min(columns.max(1));
    let height = decoded.height.min(rows.max(1));
    let mut grid = Vec::with_capacity(width * height);
    for row in 0..height {
        for column in 0..width {
            grid.push(decoded.cell(column, width, row, height, false));
        }
    }
    Ok((grid, width, height))
}

/// The pixels `[from, to)` along a side of `pixels` that cell `cell` of `cells` covers — at
/// least one, so a picture smaller than the grid repeats its pixels rather than leaving gaps.
fn span(cell: usize, cells: usize, pixels: usize) -> (usize, usize) {
    let from = cell * pixels / cells;
    let to = ((cell + 1) * pixels / cells).max(from + 1).min(pixels);
    (from.min(pixels - 1), to)
}

/// ⛔ **A patch's data with `png` as its image** — what the app writes back to the device after a
/// producer picks a picture: the old blob read whole (or refused), the picture read (or
/// refused), the new blob.
///
/// # Errors
///
/// [`ImageError::Patch`] for a blob that is not one; the picture's own refusals.
pub fn with_image(state: &[u8], png: &[u8]) -> Result<Vec<u8>, ImageError> {
    let mut patch = PatchState::decode(state).map_err(|_| ImageError::Patch)?;
    patch.spectral.image = Some(read_png(png)?);
    Ok(patch.encode())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG of `width × height`, grey `value(x, y)` (y from the top).
    fn png_of(width: u32, height: u32, value: impl Fn(u32, u32) -> u8) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, width, height);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().expect("a header");
            let pixels: Vec<u8> = (0..height)
                .flat_map(|y| (0..width).map(move |x| (x, y)))
                .map(|(x, y)| value(x, y))
                .collect();
            writer.write_image_data(&pixels).expect("the pixels");
        }
        out
    }

    /// A PNG chunk's checksum (CRC-32, IEEE), bit by bit.
    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = !0_u32;
        for byte in bytes {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 == 0 {
                    crc >> 1
                } else {
                    (crc >> 1) ^ 0xEDB8_8320
                };
            }
        }
        !crc
    }

    #[test]
    fn a_picture_reads_as_harmonics_over_time() {
        // A white line across the bottom row: the fundamental, all the way along; a white dot at
        // the top right: the top harmonic, at the end.
        let bytes = png_of(256, 128, |x, y| {
            if y == 127 || (x >= 252 && y == 0) {
                255
            } else {
                0
            }
        });
        let image = read_png(&bytes).expect("a picture");
        assert_eq!(image.columns(), MAX_IMAGE_COLUMNS);
        for column in 0..image.columns() {
            assert_eq!(image.column(column)[0], 255, "column {column}");
            assert_eq!(image.column(column)[1], 0);
        }
        assert_eq!(image.column(MAX_IMAGE_COLUMNS - 1)[IMAGE_ROWS - 1], 255);
        assert_eq!(image.column(0)[IMAGE_ROWS - 1], 0);
        // A tiny picture repeats its pixels rather than leaving gaps.
        let tiny = read_png(&png_of(2, 2, |_, _| 200)).expect("a tiny picture");
        assert_eq!(tiny.columns(), 2);
        assert!(tiny.column(1).iter().all(|level| *level == 200));
    }

    #[test]
    fn a_hostile_picture_is_refused() {
        // ⛔ TASK-666's Verify: a hostile image refused — never a panic, never a huge allocation.
        let good = png_of(16, 16, |x, y| u8::try_from((x * y) % 256).expect("small"));
        assert!(read_png(&good).is_ok());
        // Every truncation.
        for cut in 0..good.len() {
            assert!(read_png(&good[..cut]).is_err(), "cut at {cut}");
        }
        // Not a PNG at all.
        assert_eq!(read_png(b"GIF89a, not a png"), Err(ImageError::Malformed));
        assert_eq!(read_png(&[]), Err(ImageError::Malformed));
        // A corrupted pixel stream: its checksum no longer matches.
        let mut flipped = good.clone();
        let middle = flipped.len() - 20;
        flipped[middle] ^= 0xFF;
        assert!(read_png(&flipped).is_err());
        // A header claiming a picture of a hundred thousand pixels a side, its checksum made
        // good so the claim itself is what is refused — before a pixel is allocated.
        let mut huge = good.clone();
        // IHDR's width and height sit at bytes 16..24 of the file, its checksum at 29..33.
        huge[16..20].copy_from_slice(&100_000_u32.to_be_bytes());
        huge[20..24].copy_from_slice(&100_000_u32.to_be_bytes());
        let checksum = crc32(&huge[12..29]);
        huge[29..33].copy_from_slice(&checksum.to_be_bytes());
        assert_eq!(read_png(&huge), Err(ImageError::TooLarge));
        // And the same lie with a bad checksum is simply not whole.
        let mut lying = huge.clone();
        lying[29] ^= 0xFF;
        assert!(read_png(&lying).is_err());
        // Past the size bound, whatever is in it.
        let mut big = SIGNATURE.to_vec();
        big.resize(MAX_FILE_BYTES + 1, 0);
        assert_eq!(read_png(&big), Err(ImageError::TooLarge));
        // A patch that is not one is refused before the picture is read.
        assert_eq!(with_image(b"not a patch", &good), Err(ImageError::Patch));
        let blob = with_image(&[], &good).expect("the default patch takes a picture");
        let back = PatchState::decode(&blob).expect("the blob reads");
        assert!(back.spectral.image.is_some());
    }
}
