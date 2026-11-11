/**
 * ⛔⛔ **THE SIXTEEN NOTE COLOURS** — TASK-437R (FL Studio's colour groups, by function: a
 * note's colour is its MIDI channel, `Note::channel`, so sixteen of them).
 *
 * Colour 1 is the theme's own note colour (the palette's `primary`); the other fifteen walk
 * the hue wheel at one lightness per theme, so none is lost on the roll's ground in either.
 * ⚠ One table for the roll's canvas and the toolbar's colour icon, so the two cannot
 * disagree. ⚠ Not hexes (Build Philosophy §8's lint), and both themes — the light one darker.
 * ▶ Their home is `tokens.css` once whoever owns it takes them in; until then they are here,
 * once.
 */

/** The hue of each colour after the first, in degrees. */
const HUES = [0, 24, 48, 72, 96, 168, 192, 216, 240, 264, 288, 312, 336] as const;

/**
 * The CSS colour of note colour `index` (0–15) in a theme — `null` for the first, which is
 * the palette's note colour.
 */
export function noteColour(index: number, theme: 'light' | 'dark'): string | null {
  if (index <= 0 || index > 15) return null;
  const light = theme === 'light';
  // ⚠ The last two are the quiet ones: a sage and a slate, for a part that should recede.
  if (index === 14) return light ? 'oklch(46% 0.1 120)' : 'oklch(82% 0.08 120)';
  if (index === 15) return light ? 'oklch(42% 0.03 260)' : 'oklch(78% 0.03 260)';
  const hue = HUES[index - 1] ?? 0;
  return light ? `oklch(52% 0.17 ${String(hue)})` : `oklch(72% 0.15 ${String(hue)})`;
}
