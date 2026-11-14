//! ⛔ **An image read as a table** (TASK-663): its rows become frames, top row first, each row's
//! brightness read as a waveform ([`ImageMode::Waveform`]) or as the frame's harmonics
//! ([`ImageMode::Spectrum`]).
//!
//! ▶ The picture arrives **decoded**: one brightness a pixel, row after row (the app decodes a
//! producer's own image; Spectral mode's reader does the same, TASK-666). ⛔ Untrusted all the
//! same: its size is bounded ([`MAX_SIDE`]) and checked against its pixels before one is read.

use super::import::fit;
use super::spectrum::{synthesise, Bins, PARTIALS};
use super::{Frames, MAX_FRAMES};
use crate::table::build::Fourier;

/// ⛔ The widest and tallest an image may be.
pub const MAX_SIDE: usize = 4_096;

/// ⛔ How a row's brightness is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageMode {
    /// As the frame's waveform: black is −1, white is +1, left to right through the cycle.
    #[default]
    Waveform,
    /// As the frame's harmonics: the leftmost pixel is the fundamental, brightness its level.
    Spectrum,
}

/// ⛔ Why an image was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageError {
    /// No pixels, or more than [`MAX_SIDE`] on a side.
    BadSize,
    /// Fewer or more pixels than its size says.
    WrongLength,
}

/// ⛔⛔ **An image as a table**: `luminance` is `width × height` brightnesses, row after row.
/// At most [`MAX_FRAMES`] rows are read, spread from the top to the bottom.
///
/// # Errors
///
/// [`ImageError`].
pub fn from_luminance(
    luminance: &[u8],
    width: usize,
    height: usize,
    mode: ImageMode,
    fourier: &mut dyn Fourier,
) -> Result<Frames, ImageError> {
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(ImageError::BadSize);
    }
    if luminance.len() != width * height {
        return Err(ImageError::WrongLength);
    }
    let count = height.min(MAX_FRAMES);
    let made: Vec<Vec<f64>> = (0..count)
        .map(|frame| {
            let row = if count == 1 {
                0
            } else {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let row =
                    (frame as f64 * (height - 1) as f64 / (count - 1) as f64).round() as usize;
                row
            };
            let pixels = &luminance[row * width..(row + 1) * width];
            match mode {
                ImageMode::Waveform => {
                    let cycle: Vec<f32> =
                        pixels.iter().map(|p| f32::from(*p) / 127.5 - 1.0).collect();
                    fit(&cycle, fourier)
                }
                ImageMode::Spectrum => {
                    let mut bins = Bins::default();
                    let partials = width.min(PARTIALS);
                    for h in 1..=partials {
                        let column = (h - 1) * width / partials;
                        let level = f64::from(pixels[column]) / 255.0;
                        // ⚠ Brightness as loudness: squared, so a dim pixel is quiet.
                        bins.magnitude[h - 1] = level * level / h as f64;
                    }
                    synthesise(&bins, fourier)
                }
            }
        })
        .collect();
    let mut frames = Frames::from_frames(&made).map_err(|_| ImageError::BadSize)?;
    // Brought to full scale together, as an imported table is.
    let peak = frames.peak();
    if peak > 1e-12 {
        let scaled: Vec<Vec<f64>> = (0..frames.count())
            .filter_map(|index| frames.frame_f64(index))
            .map(|values| values.iter().map(|v| v / peak).collect())
            .collect();
        frames = Frames::from_frames(&scaled).map_err(|_| ImageError::BadSize)?;
    }
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::edit::spectrum::analyse;
    use crate::table::FRAME;
    use crate::testing::TestFourier;

    #[test]
    fn a_rows_brightness_is_its_frames_waveform() {
        // Two rows: a ramp from black to white, and white then black.
        let width = 256;
        let mut pixels: Vec<u8> = (0..width)
            .map(|x| u8::try_from(x).expect("small"))
            .collect();
        pixels.extend((0..width).map(|x| if x < width / 2 { 255 } else { 0 }));
        let frames = from_luminance(&pixels, width, 2, ImageMode::Waveform, &mut TestFourier)
            .expect("an image");
        assert_eq!(frames.count(), 2);
        let ramp = frames.frame(0).expect("a frame");
        assert!(ramp[FRAME / 4] < ramp[3 * FRAME / 4]);
        let square = frames.frame(1).expect("a frame");
        assert!(square[FRAME / 4] > 0.5 && square[3 * FRAME / 4] < -0.5);
    }

    #[test]
    fn a_rows_brightness_can_be_its_frames_harmonics() {
        // One bright pixel at the third column of eight: harmonic 3 alone.
        let mut pixels = vec![0_u8; 8];
        pixels[2] = 255;
        let frames =
            from_luminance(&pixels, 8, 1, ImageMode::Spectrum, &mut TestFourier).expect("an image");
        let bins = analyse(frames.frame(0).expect("a frame"), &mut TestFourier);
        let strongest = bins
            .magnitude
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |(h, _)| h + 1);
        assert_eq!(strongest, 3);
        assert!(bins.magnitude[0] < 1e-6);
    }

    #[test]
    fn a_tall_image_is_spread_over_the_frames_and_a_bad_one_refused() {
        let pixels = vec![128_u8; 4 * 1_000];
        let frames = from_luminance(&pixels, 4, 1_000, ImageMode::Waveform, &mut TestFourier)
            .expect("an image");
        assert_eq!(frames.count(), MAX_FRAMES);
        assert_eq!(
            from_luminance(&pixels, 4, 999, ImageMode::Waveform, &mut TestFourier),
            Err(ImageError::WrongLength)
        );
        assert_eq!(
            from_luminance(&[], 0, 0, ImageMode::Waveform, &mut TestFourier),
            Err(ImageError::BadSize)
        );
        assert_eq!(
            from_luminance(
                &pixels,
                MAX_SIDE + 1,
                1,
                ImageMode::Waveform,
                &mut TestFourier
            ),
            Err(ImageError::BadSize)
        );
    }
}
