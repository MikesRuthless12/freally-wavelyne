/**
 * ⛔ **THE ICON'S OWN MEASUREMENTS** (the hands at the piano, `images/icon-main.png`), in its
 * source pixels. They came from the intro's scene (`src/intro-kit/scene-wavelyne/scene.js`),
 * which was removed on 2026-11-30 with the intro's beat (the owner: the intro is the icon alone
 * until it is remade from Wavelyne's own sounds). These numbers are Wavelyne's own reading of
 * its icon, nothing taken from any sample, so they stay, here, for the status bar's mark
 * (`status-logo.mjs`).
 */

/** The picture's side, px: Freally Handscore's `images/freally-icon.png`. */
export const FACE = 1254;

/** The waveform bars beside the F: [centre x, centre y, half width, how far out (0 inner, 1 outer)]. */
export const BARS = Object.freeze([
  [162, 416, 7, 1],
  [191, 417, 8, 0.8],
  [223, 423, 9, 0.6],
  [257, 429, 9, 0.4],
  [293, 434, 10, 0.2],
  [852, 388, 7, 0],
  [884, 405, 10, 0.14],
  [921, 359, 10, 0.29],
  [960, 426, 10, 0.43],
  [997, 422, 10, 0.57],
  [1032, 418, 9, 0.71],
  [1065, 412, 8, 0.86],
  [1092, 409, 7, 1],
]);
