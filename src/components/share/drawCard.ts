/**
 * ⛔⛔ **THE SESSION CARD, DRAWN** — TASK-121, FR-061, § F-31.
 *
 * A 1200×630 PNG — the size chat clients preview well — carrying the tempo, the
 * key, the track count, the arrangement's shape and the Ronin mark.
 *
 * # ⛔ What this function CANNOT draw, by construction
 *
 * [`Card`] is a different type from `ProjectSummary`, and it has **no field for
 * a project name, a path or a sample name**. § F-31 lists exactly what belongs
 * on the card and a name is not on that list — so there is nowhere to put one
 * and no sanitiser to get wrong. ⚠ The only free text is `roomCode`, which is
 * `string | null` and is set at one construction site, behind a toggle that is
 * off by default and carries the password warning.
 *
 * # ⚠ Pure, and that is what makes it testable
 *
 * No DOM, no fetch, no state — a context and a card in, pixels out. The gates
 * render it to an `OffscreenCanvas` and read the pixels back, which is the only
 * honest way to assert *"the room code is absent unless enabled"*: asserting
 * over the source would pass whether or not the branch ran.
 */

import type { ScaleKind } from '../../bindings/ScaleKind';

/** The palette a card is drawn in, so it follows the app's theme. */
export interface Palette {
  readonly background: string;
  readonly ink: string;
  readonly dim: string;
  readonly accent: string;
}

/**
 * ⛔ **Everything drawable.** Deliberately NOT `SessionCardFacts` plus extras —
 * a separate type so that handing this function a `ProjectSummary` (which
 * carries `path`) is a compile error rather than a leak.
 */
export interface Card {
  readonly bpm: number;
  readonly scaleRoot: number;
  readonly scaleKind: ScaleKind;
  readonly tracks: number;
  readonly clips: number;
  readonly seconds: number;
  readonly shape: readonly number[];
  /** ⛔ `null` unless the producer turned the toggle on. Never undefined. */
  readonly roomCode: string | null;
}

/** The card's fixed size. § F-31: "1200×630 (the size chat clients preview well)". */
export const CARD_WIDTH = 1200;
export const CARD_HEIGHT = 630;

const NOTES = ['C', 'C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B'] as const;

/**
 * ⛔ **An exhaustive switch with a `never` default.** A fourteenth scale added to
 * the Rust enum will not compile here until somebody decides what to call it —
 * which beats a lookup that silently draws an empty key.
 */
function scaleName(kind: ScaleKind): string {
  switch (kind) {
    case 'major':
      return 'major';
    case 'minor':
      return 'minor';
    case 'harmonicMinor':
      return 'harmonic minor';
    case 'melodicMinor':
      return 'melodic minor';
    case 'dorian':
      return 'dorian';
    case 'phrygian':
      return 'phrygian';
    case 'lydian':
      return 'lydian';
    case 'mixolydian':
      return 'mixolydian';
    case 'locrian':
      return 'locrian';
    case 'pentatonicMajor':
      return 'pentatonic major';
    case 'pentatonicMinor':
      return 'pentatonic minor';
    case 'blues':
      return 'blues';
    case 'chromatic':
      return 'chromatic';
    default: {
      const unreachable: never = kind;
      return unreachable;
    }
  }
}

/** `3:42`, from whole seconds. */
function clock(seconds: number): string {
  const whole = Math.max(0, Math.floor(seconds));
  const minutes = Math.floor(whole / 60);
  const rest = whole % 60;
  return `${minutes}:${rest.toString().padStart(2, '0')}`;
}

/** ⛔ **Draws the whole card.** Pure: a context and a card in, pixels out. */
export function drawSessionCard(
  ctx: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D,
  card: Card,
  palette: Palette,
): void {
  ctx.fillStyle = palette.background;
  ctx.fillRect(0, 0, CARD_WIDTH, CARD_HEIGHT);

  // ── The shape, low and wide, behind everything ──────────────────────────
  // ⚠ Drawn first so the type sits over it rather than fighting it.
  const columns = card.shape.length;
  if (columns > 0) {
    const usable = CARD_WIDTH - 160;
    const width = usable / columns;
    const base = CARD_HEIGHT - 130;
    const tallest = 190;
    ctx.fillStyle = palette.accent;
    ctx.globalAlpha = 0.55;
    for (let index = 0; index < columns; index += 1) {
      const value = Math.max(0, Math.min(1, card.shape[index] ?? 0));
      const height = Math.max(2, value * tallest);
      ctx.fillRect(80 + index * width, base - height, Math.max(1, width - 2), height);
    }
    ctx.globalAlpha = 1;
  }

  // ── The headline figures ────────────────────────────────────────────────
  ctx.fillStyle = palette.ink;
  ctx.font = '700 108px system-ui, sans-serif';
  ctx.textBaseline = 'alphabetic';
  ctx.fillText(`${Math.round(card.bpm)}`, 80, 190);

  ctx.font = '400 40px system-ui, sans-serif';
  ctx.fillStyle = palette.dim;
  const bpmWidth = ctx.measureText('  ').width;
  ctx.fillText(
    'BPM',
    80 + measure(ctx, `${Math.round(card.bpm)}`, '700 108px system-ui, sans-serif') + bpmWidth,
    190,
  );

  ctx.fillStyle = palette.ink;
  ctx.font = '600 56px system-ui, sans-serif';
  const key = `${NOTES[card.scaleRoot % 12] ?? 'C'} ${scaleName(card.scaleKind)}`;
  ctx.fillText(key, 80, 275);

  ctx.font = '400 36px system-ui, sans-serif';
  ctx.fillStyle = palette.dim;
  ctx.fillText(`${card.tracks} tracks · ${card.clips} clips · ${clock(card.seconds)}`, 80, 335);

  // ── The mark ────────────────────────────────────────────────────────────
  // ⚠ The word rather than the SVG: one mark, drawn once, and a canvas that
  // had to rasterise an SVG would need a network-free image path this feature
  // does not have.
  ctx.fillStyle = palette.accent;
  ctx.font = '700 44px system-ui, sans-serif';
  ctx.fillText('RONIN', 80, CARD_HEIGHT - 60);

  // ── The room code, only if asked ─────────────────────────────────────────
  // ⛔ § F-31: off by default. There is no branch here that can draw it
  // otherwise, because `roomCode` is null unless the toggle set it.
  if (card.roomCode !== null && card.roomCode !== '') {
    ctx.fillStyle = palette.dim;
    ctx.font = '400 28px system-ui, sans-serif';
    ctx.textAlign = 'right';
    ctx.fillText(card.roomCode, CARD_WIDTH - 80, CARD_HEIGHT - 60);
    ctx.textAlign = 'left';
  }
}

/** Measures a string in a given font without disturbing the caller's. */
function measure(
  ctx: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D,
  text: string,
  font: string,
): number {
  const previous = ctx.font;
  ctx.font = font;
  const width = ctx.measureText(text).width;
  ctx.font = previous;
  return width;
}
