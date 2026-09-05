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
  /**
   * ⚠ The raised surface — inputs, clip bodies, and the piano roll's white
   * keys against its black ones. Added at TASK-055, when a second canvas
   * needed two grounds rather than one.
   */
  readonly surface2: string;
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
  /** ⚠ What a take being recorded is drawn in. Record is red everywhere. */
  readonly error: string;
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
  /**
   * ⛔ **The blank span the pencil is drawing right now** — owner instruction,
   * 2026-08-29. In canvas pixels, spanning one track's row.
   *
   * ⚠ **Its own field rather than the marquee's**, even though both are a
   * rectangle that follows a drag. They mean opposite things — one selects what
   * is already there, the other says where something new will go — and drawing
   * them identically would be the interface lying about which gesture is in
   * flight.
   */
  readonly drawing: { x0: number; x1: number; top: number; height: number } | null;
  /**
   * ⛔ **The blade stroke being drawn** — TASK-061, FR-020.
   *
   * ⚠ With the fade the stroke's angle is asking for, in milliseconds. § F-09
   * asks for a LIVE readout: a producer choosing a slope by eye needs the
   * number while they are choosing it, not after they let go.
   */
  readonly blade: {
    readonly x0: number;
    readonly y0: number;
    readonly x1: number;
    readonly y1: number;
    readonly ms: number;
  } | null;
  /**
   * ⛔⛔ **WHERE A DRAG OF FILES WOULD LAND** — TASK-049, in canvas pixels.
   *
   * ⚠ **`refused` is drawn rather than left to the cursor.** Tauri owns the
   * drag, so the page cannot change the pointer while it is in flight — the
   * refusal has to be something the producer can SEE on the surface they are
   * aiming at, which is the roadmap's requirement met the only way this
   * platform allows.
   *
   * ⚠ A `top` of `null` is the ground below the last track, where a drop makes
   * a track of the file's own kind.
   */
  readonly dropTarget: {
    readonly x: number;
    readonly top: number;
    readonly height: number;
    readonly refused: boolean;
  } | null;
  /**
   * ⛔ **The take being recorded right now**, drawn as a clip that grows.
   *
   * Owner's requirement, 2026-08-26: *"I want it to draw an empty clip when
   * recording even if nobody is saying anything."* A producer watching a take go
   * by needs to see it going by; a clip that appears only when Stop is pressed
   * is the difference between watching a take and waiting for one.
   *
   * ⛔ **It is NOT a clip in the project, and it must not become one until the
   * take closes.** A project that committed an edit per audio block would put
   * thousands of operations in the log for one take, and undo would step through
   * them a buffer at a time.
   */
  readonly recording: {
    readonly trackId: string;
    readonly startTick: number;
    readonly endTick: number;
    /**
     * ⛔ **The level, as it arrives.** One column per meter frame — the
     * engine's own accumulator-drained peak, so the waveform a producer watches
     * while they sing and the level on their strip cannot disagree. See
     * `state/takeScope.ts`.
     */
    readonly envelope: readonly { readonly peak: number }[];
  } | null;
}

/**
 * ⛔ **Sizes a canvas to its holder and hands back a context ready to draw in.**
 *
 * ⚠ **Both dimensions, every time.** Checking the width alone leaves a backing
 * store the wrong HEIGHT whenever the element's own row changes — a splitter
 * drag, a window moved to a display at another scale factor — and the canvas
 * then draws stretched or clipped until the width happens to change too. The
 * ruler shipped three phases like that.
 *
 * ⚠ **The ratio is clamped at 3.** A backing store follows the device pixel
 * ratio or every line is blurred on a scaled display, which is most of them; past
 * 3 it is memory for nothing.
 *
 * Answers `null` when there is nothing to draw on yet — a zero-sized holder, or a
 * context this browser will not give.
 */
export function prepareCanvas(
  element: HTMLCanvasElement,
  holder: HTMLElement,
): { ctx: CanvasRenderingContext2D; width: number; height: number } | null {
  const width = holder.clientWidth;
  const height = holder.clientHeight;
  if (width === 0 || height === 0) return null;

  const ratio = Math.min(3, window.devicePixelRatio || 1);
  const wanted = { width: Math.round(width * ratio), height: Math.round(height * ratio) };
  if (element.width !== wanted.width || element.height !== wanted.height) {
    element.width = wanted.width;
    element.height = wanted.height;
    element.style.width = `${width}px`;
    element.style.height = `${height}px`;
  }

  const ctx = element.getContext('2d');
  if (ctx === null) return null;
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  return { ctx, width, height };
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
    surface2: read('var(--color-surface-2)'),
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
    // ⛔ Written as `var(--x)` and stripped, like every other one here: a canvas
    // cannot use `var()`, and `tokens.defined.test.ts` can only see the ones
    // written this way. See the note on `readPalette`.
    error: read('var(--color-error)'),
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
  // ⚠ After the committed clips and before the spent ground, so a take being
  // recorded over an existing one is visibly on top of it.
  paintRecording(ctx, frame);
  paintPastEnd(ctx, frame);
  paintMarquee(ctx, frame);
  paintDrawing(ctx, frame);
  // ⚠ After the marquee and the pencil, before the blade and the playhead: a
  // drop target is about to become a clip, so it belongs above the gestures
  // that select and below the two things that must never be covered.
  paintDropTarget(ctx, frame);
  paintBlade(ctx, frame);
  paintPlayhead(ctx, frame);
  ctx.restore();
}

/** The alternating track bands, so a long clip's row is followable. */
function paintRowBands(ctx: CanvasRenderingContext2D, frame: Frame): void {
  const { rows, scrollY, palette, width } = frame;
  rows.forEach((row) => {
    const y = row.top - scrollY;
    if (y + row.height < 0 || y > frame.height) return;
    // ⚠ Every other row, and quietly: the bands are for following a row across
    // two hours of timeline, not for decoration.
    // ⛔ **`row.index`, never the array index.** These rows are the visible
    // slice — see `Row.index`.
    if (row.index % 2 === 1) {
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
 * ⛔ **The take being recorded, as a clip that grows under the playhead.**
 *
 * ⚠ **Drawn whether or not anything is audible.** Silence is a take: a
 * producer who left four bars for a line they did not sing still recorded those
 * four bars, and an arrangement that showed nothing until the first loud moment
 * would be lying about what is on the disk.
 *
 * ⚠ **Dashed, and in the record colour**, so it never reads as a committed
 * clip. It has no name bar and no handles because there is nothing to grab yet —
 * it is not in the project until Stop.
 */
function paintRecording(ctx: CanvasRenderingContext2D, frame: Frame): void {
  const take = frame.recording;
  if (take === null) return;
  const row = frame.rows.find((entry) => entry.track.id === take.trackId);
  if (row === undefined) return;

  const y = row.top - frame.scrollY;
  if (y + row.height < 0 || y > frame.height) return;

  const x0 = tickToX(take.startTick, frame.scrollTicks, frame.pixelsPerTick);
  const x1 = tickToX(
    Math.max(take.endTick, take.startTick),
    frame.scrollTicks,
    frame.pixelsPerTick,
  );
  if (x1 < 0 || x0 > frame.width) return;

  const left = Math.max(-1, x0);
  // ⚠ At least a sliver wide from the very first frame, so pressing Record
  // shows something immediately rather than after the first bar.
  const right = Math.min(frame.width + 1, Math.max(x1, x0 + 2));
  const width = Math.max(2, right - left);
  const top = y + 1;
  const height = Math.max(2, row.height - 3);

  ctx.save();
  ctx.fillStyle = frame.palette.error;
  ctx.globalAlpha = 0.18;
  ctx.fillRect(left, top, width, height);
  ctx.globalAlpha = 1;

  // ⛔ **The waveform, as it is being sung.** Drawn from the oldest column at
  // the clip's start to the newest under the playhead, so it grows the way the
  // performance does rather than sliding.
  //
  // ⚠ **One column per pixel, taking the loudest that falls in it.** The
  // envelope arrives at frame rate and the clip is drawn at whatever zoom the
  // producer is at; averaging would flatten exactly the transients that tell
  // them the take is good.
  const envelope = take.envelope;
  if (envelope.length > 0 && height > 6) {
    const middle = top + height / 2;
    const half = height / 2 - 1;
    const columns = Math.max(1, Math.ceil(width));
    const perColumn = envelope.length / columns;
    ctx.fillStyle = frame.palette.error;
    for (let column = 0; column < columns; column += 1) {
      const from = Math.floor(column * perColumn);
      const to = Math.max(from + 1, Math.floor((column + 1) * perColumn));
      let peak = 0;
      for (let at = from; at < to && at < envelope.length; at += 1) {
        const value = envelope[at]?.peak ?? 0;
        if (value > peak) peak = value;
      }
      const tall = Math.max(1, peak * half);
      ctx.fillRect(left + column, middle - tall, 1, tall * 2);
    }
  }

  ctx.strokeStyle = frame.palette.error;
  ctx.lineWidth = 1;
  ctx.setLineDash([4, 3]);
  ctx.strokeRect(left + 0.5, top + 0.5, width - 1, height - 1);
  ctx.restore();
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
  // ⛔ **A blank clip is a span waiting for a take** — owner instruction,
  // 2026-08-29. ⚠ It is drawn as a dashed outline and NOT as an empty solid
  // body, because an empty body is what a clip whose peaks have not been
  // computed yet also looks like, and a producer must be able to tell "nothing
  // recorded here" from "still loading the waveform".
  if (clip.content === 'blank') {
    ctx.save();
    ctx.strokeStyle = colour;
    ctx.globalAlpha = 0.7;
    ctx.setLineDash([4, 3]);
    ctx.lineWidth = 1;
    ctx.strokeRect(left + 1.5, y + 0.5, Math.max(0, width - 3), Math.max(0, inner - 1));
    ctx.restore();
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

/**
 * ⛔ **The blade stroke, and what it is about to do** — TASK-061, FR-020.
 *
 * ⚠ The line and the number together. § F-09: *"a live readout of the
 * resulting fade length in ms, following the cursor."*
 */
function paintBlade(ctx: CanvasRenderingContext2D, frame: Frame): void {
  const stroke = frame.blade;
  // ⚠ `== null` covers both: a frame built before this field existed passes
  // `undefined`, and the drawing must not care which it got.
  if (stroke == null) return;
  ctx.save();
  ctx.strokeStyle = frame.palette.error;
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.moveTo(stroke.x0, stroke.y0);
  ctx.lineTo(stroke.x1, stroke.y1);
  ctx.stroke();

  // ⚠ Following the cursor, a little clear of it, so the pointer never sits
  // on top of the number it is choosing.
  ctx.fillStyle = frame.palette.text;
  ctx.font = '11px sans-serif';
  ctx.fillText(`${stroke.ms} ms`, stroke.x1 + 8, stroke.y1 - 8);
  ctx.restore();
}

/**
 * ⛔ **The span the pencil is drawing**, while the pointer is still down.
 *
 * ⚠ Dashed and unfilled, matching what the committed clip will look like, so
 * the gesture and its result read as the same thing. The marquee is filled;
 * these two must not be confused at a glance.
 */
function paintDrawing(ctx: CanvasRenderingContext2D, frame: Frame): void {
  const span = frame.drawing;
  if (span === null) return;
  const x = Math.min(span.x0, span.x1);
  const w = Math.abs(span.x1 - span.x0);
  if (w < 1) return;
  ctx.save();
  ctx.fillStyle = frame.palette.primary;
  ctx.globalAlpha = 0.12;
  ctx.fillRect(x, span.top, w, span.height);
  ctx.globalAlpha = 0.9;
  ctx.strokeStyle = frame.palette.primary;
  ctx.setLineDash([4, 3]);
  ctx.lineWidth = 1;
  ctx.strokeRect(x + 0.5, span.top + 0.5, w, span.height - 1);
  ctx.restore();
}

/**
 * ⛔⛔ **WHERE THE FILES WOULD LAND, AND WHETHER THEY MAY** — TASK-049.
 *
 * ⛔ **Two things are drawn, not one.** A band across the lane says *which
 * lane*, and a line at the tick says *where in it* — a producer aiming at bar
 * nine of the third track needs both answers, and a single rectangle gives one
 * of them badly.
 *
 * ⚠ **The refusal is a colour AND a shape.** § 9 forbids colour-only meaning:
 * an accepted target is a solid line, a refused one is a dashed band with no
 * line at all, because there is nowhere for the files to go.
 */
function paintDropTarget(ctx: CanvasRenderingContext2D, frame: Frame): void {
  const target = frame.dropTarget;
  if (target === null) return;

  ctx.save();
  const colour = target.refused ? frame.palette.error : frame.palette.primary;
  ctx.fillStyle = colour;
  ctx.globalAlpha = 0.14;
  ctx.fillRect(0, target.top, frame.width, target.height);

  ctx.globalAlpha = 0.9;
  ctx.strokeStyle = colour;
  ctx.lineWidth = 1;
  if (target.refused) {
    ctx.setLineDash([4, 3]);
    ctx.strokeRect(0.5, target.top + 0.5, frame.width - 1, target.height - 1);
  } else {
    ctx.strokeRect(0.5, target.top + 0.5, frame.width - 1, target.height - 1);
    // ⛔ **The insertion line**, at the snapped tick the files will start on.
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(target.x, target.top);
    ctx.lineTo(target.x, target.top + target.height);
    ctx.stroke();
  }
  ctx.restore();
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
