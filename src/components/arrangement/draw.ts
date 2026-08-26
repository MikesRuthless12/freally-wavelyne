/**
 * Painting the arrangement.
 *
 * ⛔ **A canvas, not DOM nodes.** FR-013 is 200 tracks × 2 000 clips. Two
 * thousand `<div>`s is a layout pass the browser cannot do in a frame, let
 * alone four hundred thousand — and the arrangement has to hold 60 fps while
 * the playhead moves. So the clips are painted, and the only DOM in the
 * timeline is the track headers, which are virtualised to what is on screen.
 *
 * ⛔ **Every colour comes from a token, read off the element.** A canvas cannot
 * use `var(--x)`, so the palette is resolved once per frame with
 * `getComputedStyle` and passed in. ⚠ That is why [[Palette]] exists rather
 * than the drawing reaching for colours itself: resolving a custom property is
 * a style recalculation, and doing it per clip is doing it two thousand times a
 * frame.
 *
 * ⚠ **Nothing here reads a store.** The whole frame is passed in, so the
 * drawing can be driven from a test with plain objects — and so a redraw cannot
 * accidentally depend on state that changed between two clips.
 */

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { PatternOutline } from '../../bindings/PatternOutline';
import type { Peaks } from '../../bindings/Peaks';
import type { BarLine } from '../../lib/bars';

import { hexOf, tickToX, type Row } from './layout';

/** The tokens the canvas needs, resolved from the stylesheet once per frame. */
export interface Palette {
  readonly bg: string;
  readonly surface: string;
  readonly border: string;
  readonly gridBar: string;
  readonly gridBeat: string;
  readonly text: string;
  readonly textMuted: string;
  readonly primary: string;
  readonly signal: string;
  readonly trackAudio: string;
  readonly trackMidi: string;
  readonly trackGroup: string;
}

/** Everything one frame draws. */
export interface Frame {
  readonly rows: readonly Row[];
  readonly clips: readonly ArrangementClip[];
  readonly bars: readonly BarLine[];
  readonly beats: readonly number[];
  readonly outlines: Readonly<Record<string, PatternOutline>>;
  readonly peaks: Readonly<Record<string, Peaks>>;
  readonly selection: ReadonlySet<string>;
  readonly scrollTicks: number;
  readonly scrollY: number;
  readonly pixelsPerTick: number;
  readonly width: number;
  readonly height: number;
  readonly palette: Palette;
  /** ⛔ Where the playhead ACTUALLY reached. Never interpolated. */
  readonly playheadTick: number | null;
  /** The end of the timeline, past which the ground is drawn as spent. */
  readonly endTick: number;
  /** A marquee being dragged, in canvas pixels. */
  readonly marquee: { x0: number; y0: number; x1: number; y1: number } | null;
  /** Where a drop would land, for the file-drop preview. */
  readonly dropAt: { x: number; row: Row } | null;
}

/** How tall a clip's name bar is. */
const CLIP_HEADER = 14;

/**
 * What a token resolves to when it does not resolve at all.
 *
 * ⛔ **Not a hex, and that is the whole point.** A dark-theme fallback baked in
 * here would be *wrong in the light theme* — which is exactly what Build
 * Philosophy §8 and the ESLint rule behind it are about. A token that fails to
 * resolve is a bug in the stylesheet, and the honest way for the canvas to say
 * so is to draw nothing: "the grid disappeared" gets fixed, "the grid is
 * subtly wrong on white" ships.
 */
const UNRESOLVED = 'transparent';

/**
 * Reads the palette off an element. ⚠ Once per frame — see the module note.
 *
 * ⛔ **Every token is named as `var(--x)` even though only the `--x` is used.**
 * `tokens.defined.test.ts` scans the source for `var(--…)` and fails on one that
 * `tokens.css` does not declare — and it can only see the ones written that way.
 * A canvas cannot use `var()`, so passing the bare name would have put twelve
 * token references somewhere no gate could check, and a rename would have
 * silently emptied the arrangement.
 */
export function readPalette(element: Element): Palette {
  const style = getComputedStyle(element);
  const read = (token: string): string => {
    const value = style.getPropertyValue(token.slice(4, -1)).trim();
    return value === '' ? UNRESOLVED : value;
  };
  return {
    bg: read('var(--color-bg)'),
    surface: read('var(--color-surface)'),
    border: read('var(--color-border)'),
    gridBar: read('var(--grid-bar)'),
    gridBeat: read('var(--grid-beat)'),
    text: read('var(--color-text)'),
    textMuted: read('var(--color-text-3)'),
    primary: read('var(--color-primary)'),
    signal: read('var(--color-signal)'),
    trackAudio: read('var(--track-audio)'),
    trackMidi: read('var(--track-midi)'),
    trackGroup: read('var(--track-group)'),
  };
}

/** ⛔ **One frame.** Called from `requestAnimationFrame` and nowhere else. */
export function paint(ctx: CanvasRenderingContext2D, frame: Frame): void {
  const { palette, width, height } = frame;

  ctx.save();
  ctx.clearRect(0, 0, width, height);
  ctx.fillStyle = palette.bg;
  ctx.fillRect(0, 0, width, height);

  paintRowBands(ctx, frame);
  paintGrid(ctx, frame);
  paintClips(ctx, frame);
  paintPastEnd(ctx, frame);
  paintDropTarget(ctx, frame);
  paintMarquee(ctx, frame);
  paintPlayhead(ctx, frame);
  ctx.restore();
}

/** The alternating track bands, so a long clip's row is followable. */
function paintRowBands(ctx: CanvasRenderingContext2D, frame: Frame): void {
  const { rows, scrollY, palette, width } = frame;
  rows.forEach((row, index) => {
    const y = row.top - scrollY;
    if (y + row.height < 0 || y > frame.height) return;
    // ⚠ Every other row, and quietly: the bands are for following a row across
    // two hours of timeline, not for decoration.
    if (index % 2 === 1) {
      ctx.fillStyle = palette.surface;
      ctx.globalAlpha = 0.4;
      ctx.fillRect(0, y, width, row.height);
      ctx.globalAlpha = 1;
    }
    ctx.fillStyle = palette.border;
    ctx.fillRect(0, y + row.height - 1, width, 1);
  });
}

/** Bars and beats. ⚠ `--grid-bar` and `--grid-beat`, as the roadmap names. */
function paintGrid(ctx: CanvasRenderingContext2D, frame: Frame): void {
  const { bars, beats, scrollTicks, pixelsPerTick, palette, height } = frame;

  ctx.fillStyle = palette.gridBeat;
  for (const tick of beats) {
    const x = Math.round(tickToX(tick, scrollTicks, pixelsPerTick));
    if (x < 0 || x > frame.width) continue;
    ctx.fillRect(x, 0, 1, height);
  }
  ctx.fillStyle = palette.gridBar;
  for (const line of bars) {
    const x = Math.round(tickToX(line.tick, scrollTicks, pixelsPerTick));
    if (x < 0 || x > frame.width) continue;
    ctx.fillRect(x, 0, 1, height);
  }
}

/** The ground past the end of the timeline, so the end marker means something. */
function paintPastEnd(ctx: CanvasRenderingContext2D, frame: Frame): void {
  const { endTick, scrollTicks, pixelsPerTick, palette, width, height } = frame;
  const x = tickToX(endTick, scrollTicks, pixelsPerTick);
  if (x >= width) return;
  ctx.save();
  ctx.fillStyle = palette.bg;
  ctx.globalAlpha = 0.55;
  ctx.fillRect(Math.max(0, x), 0, width - Math.max(0, x), height);
  ctx.globalAlpha = 1;
  ctx.fillStyle = palette.border;
  ctx.fillRect(Math.round(x), 0, 1, height);
  ctx.restore();
}

/** Every visible clip, drawn from its own content. */
function paintClips(ctx: CanvasRenderingContext2D, frame: Frame): void {
  const { clips, rows, scrollTicks, scrollY, pixelsPerTick, palette, selection } = frame;
  const byTrack = new Map(rows.map((row) => [row.track.id, row]));

  for (const clip of clips) {
    const row = byTrack.get(clip.trackId);
    if (row === undefined) continue;
    const y = row.top - scrollY;
    if (y + row.height < 0 || y > frame.height) continue;

    const x0 = tickToX(clip.startTick, scrollTicks, pixelsPerTick);
    const x1 = tickToX(clip.startTick + clip.lengthTicks, scrollTicks, pixelsPerTick);
    if (x1 < 0 || x0 > frame.width) continue;

    // ⚠ Clamped to the canvas rather than drawn off it. A two-hour clip at full
    // zoom is a rectangle a hundred thousand pixels wide, and asking the
    // rasteriser for one is how a frame budget disappears.
    const left = Math.max(-1, x0);
    const right = Math.min(frame.width + 1, x1);
    const width = Math.max(1, right - left);
    const top = y + 1;
    const bodyHeight = Math.max(2, row.height - 3);

    const colour = hexOf(clip.color ?? row.track.color);
    const selected = selection.has(clip.id);

    ctx.save();
    ctx.beginPath();
    ctx.rect(left, top, width, bodyHeight);
    ctx.clip();

    // The body. ⚠ Muted clips are drawn at a fraction rather than hidden: a
    // clip you cannot see is a clip you cannot un-mute.
    ctx.globalAlpha = clip.muted ? 0.35 : 1;
    ctx.fillStyle = colour;
    ctx.globalAlpha *= 0.28;
    ctx.fillRect(left, top, width, bodyHeight);
    ctx.globalAlpha = clip.muted ? 0.35 : 1;

    // The name bar, which is also what a producer grabs to move the clip.
    ctx.fillStyle = colour;
    ctx.globalAlpha *= 0.75;
    ctx.fillRect(left, top, width, Math.min(CLIP_HEADER, bodyHeight));
    ctx.globalAlpha = clip.muted ? 0.35 : 1;

    paintContent(ctx, frame, clip, left, top, width, bodyHeight, colour);
    paintFades(ctx, frame, clip, x0, x1, top, bodyHeight, palette);

    ctx.restore();

    // The outline, drawn unclipped so a selected clip's edge is not half a
    // pixel thinner than an unselected one's.
    ctx.strokeStyle = selected ? palette.primary : colour;
    ctx.lineWidth = selected ? 2 : 1;
    ctx.strokeRect(left + 0.5, top + 0.5, width - 1, bodyHeight - 1);

    if (width > 34 && bodyHeight >= CLIP_HEADER) {
      ctx.save();
      ctx.beginPath();
      ctx.rect(left + 3, top, width - 6, Math.min(CLIP_HEADER, bodyHeight));
      ctx.clip();
      ctx.fillStyle = palette.bg;
      ctx.font = '10px system-ui, sans-serif';
      ctx.textBaseline = 'middle';
      ctx.fillText(clip.name, left + 4, top + Math.min(CLIP_HEADER, bodyHeight) / 2);
      ctx.restore();
    }
  }
}

/**
 * ⛔ **A clip drawn from its own content** — TASK-047.
 *
 * ⚠ A clip whose content has not arrived yet draws its body and nothing else,
 * rather than a placeholder: a fake waveform is a lie about audio, and the real
 * one is one round trip away.
 */
function paintContent(
  ctx: CanvasRenderingContext2D,
  frame: Frame,
  clip: ArrangementClip,
  left: number,
  top: number,
  width: number,
  height: number,
  colour: string,
): void {
  const inner = height - CLIP_HEADER - 2;
  if (inner < 4) return;
  const y = top + CLIP_HEADER + 1;

  if (clip.content === 'midi') {
    const outline = frame.outlines[clip.sourceId];
    if (outline === undefined) return;
    paintNotes(ctx, frame, clip, outline, y, inner, colour);
    return;
  }
  const peaks = frame.peaks[clip.sourceId];
  if (peaks === undefined) return;
  paintWaveform(ctx, peaks, left, y, width, inner, colour);
}

/** A MIDI clip's notes. ⚠ Scaled to the pitches that are actually in it. */
function paintNotes(
  ctx: CanvasRenderingContext2D,
  frame: Frame,
  clip: ArrangementClip,
  outline: PatternOutline,
  top: number,
  height: number,
  colour: string,
): void {
  const span = Math.max(1, outline.highPitch - outline.lowPitch + 1);
  const rowHeight = Math.max(1, Math.min(4, height / span));
  const pattern = Math.max(1, outline.lengthTicks);
  const perTick = frame.pixelsPerTick;

  ctx.fillStyle = colour;
  // ⚠ **The clip's own start, not the canvas's.** A clip that has been trimmed
  // from the left plays the pattern from `contentOffsetTicks`, and drawing from
  // the clip's edge instead would show notes that are not sounding.
  const clipStartX = tickToX(clip.startTick, frame.scrollTicks, perTick);
  const repeats = clip.loopEnabled
    ? Math.ceil((clip.contentOffsetTicks + clip.lengthTicks) / pattern)
    : 1;
  // ⚠ Bounded: a one-tick pattern under a two-hour clip is ten million
  // repetitions, and a hostile file can ask for exactly that.
  const drawn = Math.min(repeats, 512);

  for (let repeat = 0; repeat < drawn; repeat += 1) {
    const base = repeat * pattern - clip.contentOffsetTicks;
    for (const note of outline.notes) {
      const startTick = clip.startTick + base + note.startTick;
      if (startTick + note.lengthTicks < clip.startTick) continue;
      if (startTick > clip.startTick + clip.lengthTicks) continue;
      const x = clipStartX + (base + note.startTick) * perTick;
      const w = Math.max(1, note.lengthTicks * perTick);
      const lane = outline.highPitch - note.pitch;
      const y = top + lane * (height / span);
      ctx.fillRect(x, y, w, rowHeight);
    }
  }
}

/** An audio clip's waveform, from the cached peaks. */
function paintWaveform(
  ctx: CanvasRenderingContext2D,
  peaks: Peaks,
  left: number,
  top: number,
  width: number,
  height: number,
  colour: string,
): void {
  const count = Math.min(peaks.low.length, peaks.high.length);
  if (count === 0 || peaks.frames === 0) return;

  const middle = top + height / 2;
  const half = height / 2;
  ctx.fillStyle = colour;

  // ⚠ One column per device pixel, and each column takes the min and max of
  // every peak that falls in it — so zooming out averages nothing away and a
  // transient stays visible at every zoom.
  const columns = Math.ceil(width);
  const perColumn = count / Math.max(1, columns);
  for (let column = 0; column < columns; column += 1) {
    const from = Math.floor(column * perColumn);
    const to = Math.max(from + 1, Math.floor((column + 1) * perColumn));
    let low = 255;
    let high = 0;
    for (let at = from; at < to && at < count; at += 1) {
      const l = peaks.low[at] ?? 128;
      const h = peaks.high[at] ?? 128;
      if (l < low) low = l;
      if (h > high) high = h;
    }
    if (high < low) continue;
    const top0 = middle - (high / 127.5 - 1) * half;
    const bottom0 = middle - (low / 127.5 - 1) * half;
    ctx.fillRect(left + column, top0, 1, Math.max(1, bottom0 - top0));
  }
}

/** The fades, drawn as the triangles a producer drags. */
function paintFades(
  ctx: CanvasRenderingContext2D,
  frame: Frame,
  clip: ArrangementClip,
  x0: number,
  x1: number,
  top: number,
  height: number,
  palette: Palette,
): void {
  const perTick = frame.pixelsPerTick;
  ctx.fillStyle = palette.bg;
  ctx.globalAlpha = 0.55;
  if (clip.fadeInTicks > 0) {
    const w = clip.fadeInTicks * perTick;
    ctx.beginPath();
    ctx.moveTo(x0, top);
    ctx.lineTo(x0 + w, top);
    ctx.lineTo(x0, top + height);
    ctx.closePath();
    ctx.fill();
  }
  if (clip.fadeOutTicks > 0) {
    const w = clip.fadeOutTicks * perTick;
    ctx.beginPath();
    ctx.moveTo(x1, top);
    ctx.lineTo(x1 - w, top);
    ctx.lineTo(x1, top + height);
    ctx.closePath();
    ctx.fill();
  }
  ctx.globalAlpha = 1;
}

/** The marquee. */
function paintMarquee(ctx: CanvasRenderingContext2D, frame: Frame): void {
  const box = frame.marquee;
  if (box === null) return;
  const x = Math.min(box.x0, box.x1);
  const y = Math.min(box.y0, box.y1);
  const w = Math.abs(box.x1 - box.x0);
  const h = Math.abs(box.y1 - box.y0);
  ctx.save();
  ctx.fillStyle = frame.palette.primary;
  ctx.globalAlpha = 0.18;
  ctx.fillRect(x, y, w, h);
  ctx.globalAlpha = 1;
  ctx.strokeStyle = frame.palette.primary;
  ctx.lineWidth = 1;
  ctx.strokeRect(x + 0.5, y + 0.5, w, h);
  ctx.restore();
}

/** Where a dropped file would land. */
function paintDropTarget(ctx: CanvasRenderingContext2D, frame: Frame): void {
  const target = frame.dropAt;
  if (target === null) return;
  ctx.save();
  ctx.strokeStyle = frame.palette.primary;
  ctx.lineWidth = 2;
  ctx.setLineDash([6, 4]);
  ctx.strokeRect(
    target.x,
    target.row.top - frame.scrollY + 1,
    Math.max(8, frame.width - target.x),
    target.row.height - 3,
  );
  ctx.restore();
}

/**
 * ⛔ **The playhead.**
 *
 * ⚠ `--color-signal`, and the token is reserved for exactly this and for
 * generation FX — nothing else in the product may use it, so the eye learns
 * that cyan means *now*.
 *
 * ⛔ **Drawn from the position the audio thread actually reached, never
 * interpolated ahead of it.** A playhead that predicts is wrong every time a
 * buffer is late, and it looks like the audio is stuttering when it is not.
 *
 * ⚠ A dark backing line under it, so it is visible against a clip body as well
 * as against the ground — the roadmap requires both, in both themes.
 */
function paintPlayhead(ctx: CanvasRenderingContext2D, frame: Frame): void {
  if (frame.playheadTick === null) return;
  const x = Math.round(tickToX(frame.playheadTick, frame.scrollTicks, frame.pixelsPerTick));
  if (x < -1 || x > frame.width + 1) return;
  ctx.save();
  ctx.globalAlpha = 0.55;
  ctx.fillStyle = frame.palette.bg;
  ctx.fillRect(x - 1, 0, 3, frame.height);
  ctx.globalAlpha = 1;
  ctx.fillStyle = frame.palette.signal;
  ctx.fillRect(x, 0, 1, frame.height);
  ctx.restore();
}
