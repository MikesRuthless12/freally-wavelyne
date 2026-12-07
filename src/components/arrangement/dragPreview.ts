/**
 * ⛔ **The picture that rides on the cursor when a track leaves the window** —
 * TASK-367.
 *
 * ⚠ **NOT `event.dataTransfer.setDragImage`.** That draws inside the webview
 * and disappears the instant the cursor crosses into another window — which is
 * the only place the producer needs to see it. The pixels go down to
 * `freally-drag`, which hands them to the operating system's own drag helper,
 * so the image follows the cursor across the desktop. The shape is Freally
 * MIDI Master's (`src/components/Kit/dragPreview.ts` there): a card, a name,
 * and a mark per file — MIDI solid, audio hollow with a centre line, the fill
 * telling the two apart where there is no room for a word.
 */

import type { DragFormat, PreviewPayload } from '../../state/dragout';

import { readPalette } from './draw';

/** The card's size, in pixels. ⚠ Well inside `freally-drag`'s 512-pixel bound. */
export const PREVIEW_WIDTH = 220;
export const PREVIEW_HEIGHT = 64;

/** ⚠ At most this many marks; a forty-track arrangement draws eight and stops. */
const MAX_MARKS = 8;

/**
 * Base64 without blowing the stack.
 *
 * ⛔ `String.fromCharCode(...bytes)` over fifty thousand pixels throws
 * `RangeError` — the argument list is the limit, not the string. Chunked.
 */
export function toBase64(bytes: Uint8Array): string {
  const CHUNK = 0x8000;
  let binary = '';
  for (let at = 0; at < bytes.length; at += CHUNK) {
    binary += String.fromCharCode(...bytes.subarray(at, at + CHUNK));
  }
  return btoa(binary);
}

/**
 * Draw what is about to be dragged — `label`, and a mark for each of `files`
 * files — and encode it for `drag_start`.
 *
 * ⚠ **`null` where there is nothing to draw on, and a missing picture never
 * stops the drag**: a producer would rather move a file under a plain cursor
 * than not move it at all, and Rust treats the picture as optional too.
 */
export function drawDragPreview(
  label: string,
  files: number,
  format: DragFormat,
): PreviewPayload | null {
  const canvas = document.createElement('canvas');
  canvas.width = PREVIEW_WIDTH;
  canvas.height = PREVIEW_HEIGHT;
  let ctx: CanvasRenderingContext2D | null = null;
  try {
    ctx = canvas.getContext('2d');
  } catch {
    ctx = null;
  }
  if (ctx === null) return null;

  // ⚠ The arrangement's own palette, read the arrangement's way: the theme in
  // use, and nothing baked in that would be wrong in the other one.
  const palette = readPalette(document.documentElement);
  const ink = palette.primary;
  ctx.fillStyle = palette.surface2;
  ctx.fillRect(0, 0, PREVIEW_WIDTH, PREVIEW_HEIGHT);
  ctx.strokeStyle = ink;
  ctx.lineWidth = 1;
  ctx.strokeRect(0.5, 0.5, PREVIEW_WIDTH - 1, PREVIEW_HEIGHT - 1);

  ctx.fillStyle = palette.text;
  ctx.font = '12px sans-serif';
  ctx.textBaseline = 'top';
  ctx.fillText(label, 8, 6, PREVIEW_WIDTH - 16);

  const marks = Math.max(1, Math.min(files, MAX_MARKS));
  const top = 24;
  const row = (PREVIEW_HEIGHT - top - 6) / marks;
  const height = Math.max(2, row - 2);
  ctx.fillStyle = ink;
  ctx.strokeStyle = ink;
  for (let mark = 0; mark < marks; mark += 1) {
    const y = top + mark * row;
    if (format === 'audio') {
      ctx.strokeRect(8.5, y + 0.5, PREVIEW_WIDTH - 17, height - 1);
      ctx.fillRect(8, y + height / 2 - 0.5, PREVIEW_WIDTH - 16, 1);
    } else {
      ctx.fillRect(8, y, PREVIEW_WIDTH - 16, height);
    }
  }

  const pixels = ctx.getImageData(0, 0, PREVIEW_WIDTH, PREVIEW_HEIGHT);
  return {
    width: PREVIEW_WIDTH,
    height: PREVIEW_HEIGHT,
    rgba: toBase64(new Uint8Array(pixels.data.buffer)),
  };
}
