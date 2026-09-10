/**
 * The Wavelyne, cut out of the splash artwork — **once**, for both the application
 * icon and the splash screen.
 *
 * ⚠ **The artwork already carries its own matte.**
 * `FreallyWavelyneSplashScreenLogo.png` is RGBA and two thirds of it is already
 * alpha 0. The near-black rectangle everybody sees is not a background — it is
 * every image viewer in the world compositing transparency onto black.
 *
 * ⛔ **So there is no chroma key here, and there must not be one.** An earlier
 * version of the icon script region-grew a background mask inward from the
 * border and produced a floating head, two hands and a sword: the robes are the
 * same value as the ground it was keying out, so they went with it. An hour of
 * threshold-tuning would have gone into badly reconstructing a matte the artist
 * had already drawn perfectly. **Measure the file before writing the
 * algorithm.**
 *
 * What is left to do is small and real: the figure tops out at **alpha 254,
 * never 255**, and the background bottoms out at 1–2 rather than 0 — a
 * whole-image veil that is invisible on a black page and obvious the moment the
 * figure is drawn on a light surface.
 */

/** At or below this, the artwork's residual haze becomes true transparency. */
export const FLOOR = 2;

/** At or above this, the artwork's 249–254 body becomes true opacity. */
export const CEILING = 248;

/**
 * Normalises the matte, bleeds the figure's colour under the soft rim, and
 * crops to what is left.
 *
 * @param {{width: number, height: number, data: Buffer}} source
 * @returns {{width: number, height: number, data: Buffer, transparentShare: number}}
 */
export function extractFigure(source) {
  const { width, height, data } = source;
  const count = width * height;

  // ── Refuse to run on artwork with no matte ────────────────────────────────
  //
  // ⛔ Not a formality. If a future export is flattened, every step below still
  // "works" and produces a plausible-looking result that is completely wrong —
  // the whole frame, black rectangle included. A gate that cannot fail is not a
  // gate.
  let transparent = 0;
  for (let i = 3; i < data.length; i += 4) if (data[i] <= FLOOR) transparent += 1;
  const transparentShare = transparent / count;
  if (transparentShare < 0.2) {
    throw new Error(
      `the artwork is only ${(transparentShare * 100).toFixed(1)} % transparent — it has no matte.\n` +
        'Nothing here cuts anything out; it normalises and crops a matte the artwork already has.\n' +
        'A flattened export needs the alpha restored in the art tool, not keyed out here.',
    );
  }

  // ── Normalise to true 0 and true 255 ──────────────────────────────────────
  const alpha = new Uint8Array(count);
  for (let index = 0; index < count; index += 1) {
    const value = data[index * 4 + 3];
    if (value <= FLOOR) alpha[index] = 0;
    else if (value >= CEILING) alpha[index] = 255;
    // The soft edge keeps its ramp, stretched across the full range, so the
    // anti-aliased rim stays anti-aliased rather than becoming a step.
    else alpha[index] = Math.round(((value - FLOOR) / (CEILING - FLOOR)) * 255);
  }

  // ── Bleed the figure's colour out under the soft rim ──────────────────────
  //
  // ⛔ A partly transparent pixel's RGB is whatever the artist's compositor left
  // there, and on a cut-out that is usually the dark ground. Downscaling
  // multiplies it into a dark outline around the figure — the classic halo.
  const rgba = Buffer.alloc(count * 4);
  for (let index = 0; index < count; index += 1) {
    const o = index * 4;
    rgba[o + 3] = alpha[index];
    if (alpha[index] === 0) continue;
    if (alpha[index] === 255) {
      rgba[o] = data[o];
      rgba[o + 1] = data[o + 1];
      rgba[o + 2] = data[o + 2];
      continue;
    }

    const x = index % width;
    const y = (index - x) / width;
    let r = 0;
    let g = 0;
    let b = 0;
    let found = 0;
    for (let dy = -2; dy <= 2; dy += 1) {
      for (let dx = -2; dx <= 2; dx += 1) {
        const nx = x + dx;
        const ny = y + dy;
        if (nx < 0 || ny < 0 || nx >= width || ny >= height) continue;
        const neighbour = ny * width + nx;
        if (alpha[neighbour] !== 255) continue;
        const n = neighbour * 4;
        r += data[n];
        g += data[n + 1];
        b += data[n + 2];
        found += 1;
      }
    }
    const fallback = found === 0;
    rgba[o] = fallback ? data[o] : Math.round(r / found);
    rgba[o + 1] = fallback ? data[o + 1] : Math.round(g / found);
    rgba[o + 2] = fallback ? data[o + 2] : Math.round(b / found);
  }

  // ── Crop to the figure ────────────────────────────────────────────────────
  let minX = width;
  let minY = height;
  let maxX = -1;
  let maxY = -1;
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      if (alpha[y * width + x] === 0) continue;
      if (x < minX) minX = x;
      if (x > maxX) maxX = x;
      if (y < minY) minY = y;
      if (y > maxY) maxY = y;
    }
  }
  if (maxX < 0) throw new Error('the matte is empty — every pixel is transparent');

  const cropWidth = maxX - minX + 1;
  const cropHeight = maxY - minY + 1;
  const cropped = Buffer.alloc(cropWidth * cropHeight * 4);
  for (let y = 0; y < cropHeight; y += 1) {
    const from = ((minY + y) * width + minX) * 4;
    rgba.copy(cropped, y * cropWidth * 4, from, from + cropWidth * 4);
  }

  return { width: cropWidth, height: cropHeight, data: cropped, transparentShare };
}
