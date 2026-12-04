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
 * use `var(--x)`, so the palette is resolved with `getComputedStyle` and passed
 * in — and each caller resolves it ONCE, keeps it, and reads it again only when
 * the theme changes (a `MutationObserver` on `data-theme`). ⚠ That is why
 * [[Palette]] exists rather than the drawing reaching for colours itself:
 * resolving a custom property is a style recalculation, and doing it per clip
 * is doing it two thousand times a frame.
 *
 * ⚠ **Nothing here reads a store.** The whole frame is passed in, so the
 * drawing can be driven from a test with plain objects — and so a redraw cannot
 * accidentally depend on state that changed between two clips.
 */

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { PatternOutline } from '../../bindings/PatternOutline';
import type { Peaks } from '../../bindings/Peaks';
import type { LiveTake } from '../../state/takeScope';
import type { BarLine } from '../../lib/bars';
import { paintWave, waveLayers } from '../../plot-kit/core/plot';

import { hexOf, tickToX, type Row } from './layout';

/** The tokens the canvas needs, resolved from the stylesheet — see the module note. */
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
  /**
   * ⛔ **The lime: a FILL and a glow, never a line.** A note's body, a wash, a
   * lit run. The Freally UI kit's `--color-primary`, the same in both themes —
   * and 1.6:1 on the light ground, which is why nothing stroked reads it.
   */
  readonly primary: string;
  /**
   * ⛔ **The green as a LINE or a word** — an outline, a stroke, a one-pixel
   * edge, a handle. The kit's `--color-primary-ink`: the lime in the dark
   * theme, the icon's shadow green in the light one.
   */
  readonly primaryInk: string;
  readonly signal: string;
  readonly trackAudio: string;
  readonly trackMidi: string;
  readonly trackGroup: string;
  /** ⚠ What a take being recorded is drawn in. Record is red everywhere. */
  readonly error: string;
  /** ⛔ TASK-679I: the display's label tone, and how much a lit line glows (0 in the light). */
  readonly displayLabel?: string;
  readonly glow?: number;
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
   * ⛔ **The copies a paint stroke would place** — TASK-437O. Drawn as the
   * pencil's span is, since each is about to become a clip. Absent, none.
   */
  readonly ghosts?: readonly { x0: number; x1: number; top: number; height: number }[];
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
     * ⛔⛔ **The take's own waveform so far** — TASK-900: the peaks the
     * recorder folds from the samples it writes, and where they stand on the
     * timeline (`state/takeScope.ts`). `null` until the first read answers:
     * the growing clip is drawn without one, never with an invented shape.
     */
    readonly shape: LiveTake | null;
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
 * Reads the palette off an element. ⚠ Once, and again on a theme change — see
 * the module note.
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
    primaryInk: read('var(--color-primary-ink)'),
    signal: read('var(--color-signal)'),
    trackAudio: read('var(--track-audio)'),
    trackMidi: read('var(--track-midi)'),
    trackGroup: read('var(--track-group)'),
    // ⛔ Written as `var(--x)` and stripped, like every other one here: a canvas
    // cannot use `var()`, and `tokens.defined.test.ts` can only see the ones
    // written this way. See the note on `readPalette`.
    error: read('var(--color-error)'),
    // ⛔ TASK-679I: the waveform's pen (the fleet kit's) — its label tone, and the theme's glow
    // as a share (`--look-glow` is 55% in the dark theme and nothing in the light).
    displayLabel: read('var(--color-display-label)'),
    glow: (Number.parseFloat(style.getPropertyValue('--look-glow')) || 0) / 100,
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
    //
    // ⛔ **The clamped rectangle says WHERE TO PAINT, never WHAT TO PAINT.**
    // Owner's report, 2026-09-05. Handing it to the content is what made a
    // scrolled clip redraw its own first moment forever — see `paintWaveform`.
    // `x0`/`x1` go down with it for exactly that reason.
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

    paintContent(ctx, frame, clip, x0, x1, left, top, width, bodyHeight, colour);
    paintFades(ctx, frame, clip, x0, x1, top, bodyHeight, palette);

    ctx.restore();

    // The outline, drawn unclipped so a selected clip's edge is not half a
    // pixel thinner than an unselected one's. ⚠ A line, so the green ink.
    ctx.strokeStyle = selected ? palette.primaryInk : colour;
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
 * clip. It has no name and no handles because there is nothing to grab yet — it
 * is not in the project until Stop.
 *
 * ⛔⛔ **ITS WAVEFORM IS THE TAKE'S OWN, WHERE THE CLIP'S WILL BE** — TASK-900
 * (the owner, 2026-11-16: *"it shows the waveform as it is recording it, not
 * waiting until after the vocal take is done recording"*). The peaks are the
 * ones the finished clip will draw (`take.shape`, folded from the samples as
 * they are written), laid by [[paintWaveform]] across the ticks they cover, in
 * the very rectangle [[paintContent]] gives a clip's waveform: under a bar the
 * height of a clip's name bar. So when the take lands, the clip that takes its
 * place stands where it stood, at the same height — only its colour changes.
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

  // ⚠ At least a sliver wide from the very first frame, so pressing Record
  // shows something immediately rather than after the first bar.
  const trueRight = Math.max(x1, x0 + 2);
  // ⛔ **The same two rectangles, answering the same two questions, as
  // `paintClips`.** `x0`…`trueRight` is where the take TRULY is; `left`/`width`
  // is that clamped to what can be rasterised. The clamped one paints the body,
  // the bar and the dashed outline and NOTHING ELSE — the waveform is laid
  // across the take's true ticks, as a clip's is.
  const left = Math.max(-1, x0);
  const right = Math.min(frame.width + 1, trueRight);
  const width = Math.max(2, right - left);
  const top = y + 1;
  const height = Math.max(2, row.height - 3);

  ctx.save();
  ctx.fillStyle = frame.palette.error;
  ctx.globalAlpha = 0.18;
  ctx.fillRect(left, top, width, height);
  // ⚠ The bar a clip's name stands in, so the waveform under it is where the
  // finished clip's will be.
  ctx.globalAlpha = 0.45;
  ctx.fillRect(left, top, width, Math.min(CLIP_HEADER, height));
  ctx.globalAlpha = 1;

  const shape = take.shape;
  const inner = height - CLIP_HEADER - 2;
  if (shape !== null && inner >= 4) {
    // ⛔ Across the ticks the peaks COVER — which trail the playhead by the
    // moment it takes them to cross the seam — never stretched to the playhead:
    // the same sum places the finished clip, so nothing moves when it lands.
    const from = tickToX(shape.startTick, frame.scrollTicks, frame.pixelsPerTick);
    const to = tickToX(shape.startTick + shape.lengthTicks, frame.scrollTicks, frame.pixelsPerTick);
    ctx.save();
    ctx.beginPath();
    ctx.rect(left, top, width, height);
    ctx.clip();
    // ⚠ Not kept between frames: the take's arrays grow where they are.
    paintWaveform(
      ctx,
      shape,
      from,
      to,
      frame.width,
      top + CLIP_HEADER + 1,
      inner,
      frame.palette.error,
      frame.palette,
      false,
    );
    ctx.restore();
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
 *
 * ⛔ **Two rectangles arrive here, and they answer different questions.**
 * `x0`…`x1` is where the clip TRULY is, off the canvas in both directions if
 * that is where it is; `left`/`width` is the same rectangle clamped to what can
 * be rasterised. Content that decides *which part of itself to show* must ask
 * the true one — see the owner's report on `paintWaveform` — and only the
 * decoration that outlines the visible body may use the clamped one.
 */
function paintContent(
  ctx: CanvasRenderingContext2D,
  frame: Frame,
  clip: ArrangementClip,
  x0: number,
  x1: number,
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
  // ⛔ The TRUE rectangle, plus the canvas to rasterise inside. Passing `left`
  // and `width` here is the defect the owner reported on 2026-09-05.
  paintWaveform(ctx, peaks, x0, x1, frame.width, y, inner, colour, frame.palette, true);
}

/**
 * ⛔ **How many repetitions of a looped pattern one frame may draw.**
 *
 * ⚠ A one-tick pattern under a two-hour clip is ten million repetitions, and a
 * hostile `.wavelyne` can ask for exactly that. This is a bound on the WORK, so it
 * has to be a count — but it is applied to the repeats that are ON THE CANVAS,
 * never to the first ones in the clip. See `paintNotes`.
 */
const MAX_DRAWN_REPEATS = 512;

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

  // ⛔⛔ **THE REPEATS THAT ARE ON THE CANVAS, NEVER THE FIRST N OF THEM.**
  //
  // Owner's report, 2026-09-05, the MIDI half of it: *"should scroll and show
  // the rest of the midi/audio clips"*. `clipStartX` above has always been the
  // unclamped `tickToX`, which is why a MIDI clip's notes moved correctly while
  // an audio clip's waveform stood still — but the bound below used to draw
  // repetitions 0…511 and stop, whatever the view was looking at. On a one-beat
  // loop under a two-hundred-bar clip that is bar 128, and everything past it
  // was an empty clip body however far you scrolled. The bound is still there;
  // it now travels with the canvas instead of being nailed to the clip's start.
  //
  // ⚠ **Which pattern repetition is under canvas `x`.** `clipStartX` is where
  // the clip's own tick zero sits, and a clip trimmed from the left is already
  // `contentOffsetTicks` into the pattern at that point — the same offset `base`
  // subtracts below, so the two cannot disagree.
  const repeatAt = (x: number): number =>
    Math.floor(((x - clipStartX) / perTick + clip.contentOffsetTicks) / pattern);
  // ⚠ One repetition of slack on each side: a note may start in the repetition
  // before the canvas and still reach onto it, and one may start on the last
  // visible pixel.
  const onCanvasFrom = perTick > 0 ? repeatAt(0) - 1 : 0;
  const onCanvasPast = perTick > 0 ? repeatAt(frame.width) + 2 : 1;
  // ⛔ **A note can be LONGER than the pattern that repeats it** — a held pad, or
  // a tie over a one-beat loop — and one that started before the canvas is still
  // sounding on it. The old code could not lose those because it always began at
  // repetition 0; a window can, and silently, because the notes around it still
  // draw. So the window opens by the longest note the outline actually contains.
  const longest = outline.notes.reduce((most, note) => Math.max(most, note.lengthTicks), 0);
  // ⚠ **The repetitions on the canvas are paid for first, the overhang gets what
  // is left of the budget.** A pattern with one absurdly long note in it would
  // otherwise push the whole window off the left of the canvas it is meant to be
  // showing — trading a visible bug for an invisible one.
  const room = Math.max(0, MAX_DRAWN_REPEATS - Math.max(1, onCanvasPast - onCanvasFrom));
  const overhang = Math.min(Math.ceil(longest / pattern), room);
  // ⚠ Clamped into the repetitions that EXIST. A clip with `loopEnabled` off has
  // exactly one, at index 0, and must still draw it wherever it is scrolled to —
  // which is what the `repeats - 1` ceiling on the start preserves.
  const from = Math.min(Math.max(0, onCanvasFrom - overhang), Math.max(0, repeats - 1));
  // ⚠ **The bound is measured from `from`, not from zero.** At a zoom where 512
  // repetitions do not fill the canvas, one repetition is under 1.6 px wide and
  // the pattern is a sub-pixel smear — so what the cap costs there is detail
  // that could not be seen anyway, and what it buys is a fixed cost per frame.
  const drawn = Math.min(repeats, Math.max(from + 1, onCanvasPast), from + MAX_DRAWN_REPEATS);

  for (let repeat = from; repeat < drawn; repeat += 1) {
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

/**
 * An audio clip's waveform, from the cached peaks.
 *
 * ⛔⛔ **THE PEAKS ARE SPREAD ACROSS THE CLIP'S TRUE RECTANGLE, NEVER ACROSS THE
 * VISIBLE SLIVER OF IT.**
 *
 * Owner's report, 2026-09-05: *"scrolling with the horizontal scrollbar on the
 * arrangement view should scroll and show the rest of the midi/audio clips, not
 * just keep the same first part of the audio/midi clip showing as you are
 * scrolling horizontally across the arrangement view."* This function used to be
 * handed the rectangle `paintClips` had already CLAMPED to the canvas, so once a
 * clip's start went off the left edge its left pinned to −1 and its width shrank
 * to whatever was still on screen — and the whole file was re-squeezed into that
 * sliver, starting from peak 0 every frame. The waveform therefore stood still
 * while the clip under it moved, which is precisely what the owner saw.
 *
 * ⚠ **So two rectangles, doing two different jobs.** `x0`…`x1` — the true one,
 * off the canvas in both directions if that is where the clip is — decides WHICH
 * peak a column shows. `canvasWidth` decides WHICH COLUMNS are worth rasterising.
 * Keeping them apart is what buys the right picture without giving up the frame
 * budget the clamp existed for: a two-hour clip at full zoom is a rectangle a
 * hundred thousand pixels wide, and the loop below still runs at most a
 * canvas-width of times, because it starts where the canvas starts.
 *
 * ⚠ **`paintNotes` has always worked this way** — it derives its own
 * `clipStartX` from the unclamped `tickToX` and ignores the rectangle it is
 * handed. That is why MIDI clips scrolled correctly through this whole defect
 * and audio clips did not, and it is why the fix here is to make audio agree
 * with notes rather than the other way round.
 */
function paintWaveform(
  ctx: CanvasRenderingContext2D,
  // ⚠ What it reads of a source's peaks — and all a take still being written has.
  peaks: {
    readonly low: readonly number[];
    readonly high: readonly number[];
    /** ⛔ TASK-679I: each bucket's loudness, 0…255 over 0…1; none from an older engine. */
    readonly rms?: readonly number[];
    readonly frames: number;
  },
  x0: number,
  x1: number,
  canvasWidth: number,
  top: number,
  height: number,
  colour: string,
  palette: Palette,
  // ⚠ Whether its paths may be kept between frames: a committed source's peaks never change
  // where they are; a take's grow in place.
  keep: boolean,
): void {
  const count = Math.min(peaks.low.length, peaks.high.length);
  if (count === 0 || peaks.frames === 0) return;

  // ⚠ A clip with no width has no columns, and `count / 0` would put an
  // `Infinity` into every peak index below.
  const span = x1 - x0;
  if (span <= 0) return;

  const middle = top + height / 2;
  const half = height / 2;

  // ⛔⛔ **KNOWN GAP: THE PEAK ARRAY IS ASSUMED TO SPAN THIS RECTANGLE EXACTLY.**
  //
  // `count` peaks are laid across `span` pixels and nothing here knows the
  // source's real duration, so a clip that does not play its whole file draws the
  // whole file anyway, scaled to fit. ⚠ **TWO edits reach that, not one**, and
  // the first version of this note only admitted to the first:
  //
  // - a LEFT trim raises `clip.contentOffsetTicks` (`Timeline.tsx`,
  //   `trim-start`), so the first peak drawn should not be peak 0 — and it is;
  // - a RIGHT trim shortens `clip.lengthTicks` and leaves `contentOffsetTicks`
  //   completely alone (`Timeline.tsx`, `trim-end`: `lengthTicks: Math.max(1,
  //   clip.lengthTicks + g.deltaTicks)`), so `span` halves while `count` does
  //   not and the whole file is drawn compressed 2:1 inside the shorter clip.
  //
  // ⛔ **Not guessed, because both need the same plumbing.** The peaks are
  // indexed in SAMPLE FRAMES (`framesPerPeak` over `sampleRate`) and the clip is
  // measured in TICKS; converting between them needs the project's `ppq` and
  // `tempoMap`. [[Frame]] carries neither, and `Timeline.tsx` — which has both
  // in scope — does not pass them. ⚠ Deriving the mapping from `lengthTicks`
  // instead is precisely the assumption above, which is what makes it wrong. A
  // coarse waveform is recoverable; one that draws the wrong part of a take is a
  // producer editing the wrong audio.
  //
  // ⚠ **Pre-existing, and untouched by the scrolling fix** — both trims drew the
  // same wrong picture before it. `waveformscroll.test.ts` pins both as
  // characterisation tests so the gap is a measurement rather than a paragraph,
  // and so that landing the plumbing is told about them by a red test.
  //
  // ⚠ One column per device pixel, and each column takes the min and max of
  // every peak that falls in it — so zooming out averages nothing away and a
  // transient stays visible at every zoom.
  const columns = Math.ceil(span);
  const perColumn = count / Math.max(1, columns);
  // ⛔ **Where the CANVAS starts inside the CLIP.** A clip scrolled halfway off
  // begins drawing at its halfway peak — this single line is the owner's fix.
  const first = Math.max(0, Math.floor(-x0));
  // ⚠ …and where it ends. `ctx.clip()` in `paintClips` already stops the
  // overdraw; this stops the *iteration*, which is the part that costs a frame.
  const last = Math.min(columns, Math.ceil(canvasWidth - x0));
  if (last <= first) return;

  // ⛔⛔ **THE WAVEFORM IN DEPTH** — TASK-679I (the owner, 2026-11-16: *"the waveforms need to
  // look ultra-realistic too though not just filled in lines"*): each column's band between its
  // lowest and highest sample soft, its loudness (the engine's RMS) lit from the centre line, a
  // fine lit edge along the band's top and its foot — the fleet kit's pen (`waveLayers`,
  // `paintWave`), one point a column. ⚠ Kept between frames while nothing it is drawn from
  // moves: a song playing repaints the canvas sixty times a second and parses no path.
  const key = `${x0.toFixed(3)}|${x1.toFixed(3)}|${String(canvasWidth)}|${String(top)}|${String(height)}|${String(count)}`;
  let paths = keep ? KEPT.get(peaks)?.get(key) : undefined;
  if (paths === undefined) {
    const loud = peaks.rms !== undefined && peaks.rms.length >= count ? peaks.rms : null;
    const highs: number[] = [];
    const lows: number[] = [];
    const body: number[] | null = loud === null ? null : [];
    for (let column = first; column < last; column += 1) {
      const from = Math.floor(column * perColumn);
      const to = Math.max(from + 1, Math.floor((column + 1) * perColumn));
      let low = 255;
      let high = 0;
      let squares = 0;
      let taken = 0;
      for (let at = from; at < to && at < count; at += 1) {
        const l = peaks.low[at] ?? 128;
        const h = peaks.high[at] ?? 128;
        if (l < low) low = l;
        if (h > high) high = h;
        if (loud !== null) {
          const share = (loud[at] ?? 0) / 255;
          squares += share * share;
          taken += 1;
        }
      }
      // ⚠ A column no peak falls in reads as silence: the line runs on through it.
      if (high < low) {
        low = 128;
        high = 128;
      }
      highs.push(high / 127.5 - 1);
      lows.push(low / 127.5 - 1);
      body?.push(taken === 0 ? 0 : Math.sqrt(squares / taken));
    }
    // ⛔ `x0`, not the clamped left: each column's place on the canvas is measured from where
    // the clip really is, or the picture slides against the rectangle it is inside. A column's
    // point stands at its middle; one column alone is drawn a pixel wide.
    const alone = highs.length === 1;
    if (alone) {
      highs.push(highs[0] ?? 0);
      lows.push(lows[0] ?? 0);
      body?.push(body[0] ?? 0);
    }
    const layers = waveLayers(
      highs,
      lows,
      alone ? x0 + first : x0 + first + 0.5,
      alone ? 1 : highs.length - 1,
      middle,
      half,
      { body },
    );
    const made = (d: string): Path2D | null => (d === '' ? null : new Path2D(d));
    paths = {
      peak: made(layers.peak),
      body: made(layers.body),
      top: made(layers.top),
      foot: made(layers.foot),
    };
    if (keep) {
      const kept = KEPT.get(peaks) ?? new Map<string, WavePaths>();
      kept.set(key, paths);
      // ⚠ A few places a source is drawn at (a clip and its copies, two zooms): the oldest go.
      while (kept.size > KEEP_PLACES) {
        const oldest = kept.keys().next().value;
        if (oldest === undefined) break;
        kept.delete(oldest);
      }
      KEPT.set(peaks, kept);
    }
  }
  paintWave(
    ctx,
    { accent: colour, label: palette.displayLabel ?? palette.textMuted, glow: palette.glow ?? 0 },
    paths,
    { top, foot: top + height, mid: middle, accent: colour },
  );
}

/** A waveform's paths, kept for one place it is drawn at. */
interface WavePaths {
  readonly peak: Path2D | null;
  readonly body: Path2D | null;
  readonly top: Path2D | null;
  readonly foot: Path2D | null;
}

/** ⚠ Each source's peaks' paths, by the place they were drawn at: gone with the peaks. */
const KEPT = new WeakMap<object, Map<string, WavePaths>>();
/** How many places one source's paths are kept for. */
const KEEP_PLACES = 6;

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
  if (frame.drawing !== null) paintSpan(ctx, frame, frame.drawing);
  for (const ghost of frame.ghosts ?? []) paintSpan(ctx, frame, ghost);
}

/** One span about to become a clip: the pencil's, or a paint stroke's copy. */
function paintSpan(
  ctx: CanvasRenderingContext2D,
  frame: Frame,
  span: { x0: number; x1: number; top: number; height: number },
): void {
  const x = Math.min(span.x0, span.x1);
  const w = Math.abs(span.x1 - span.x0);
  if (w < 1) return;
  ctx.save();
  ctx.fillStyle = frame.palette.primary;
  ctx.globalAlpha = 0.12;
  ctx.fillRect(x, span.top, w, span.height);
  ctx.globalAlpha = 0.9;
  ctx.strokeStyle = frame.palette.primaryInk;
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
  // ⚠ The band is a wash, so the lime; its frame and the insertion line are
  // lines, so the green ink. A refusal is the error colour for both.
  ctx.fillStyle = target.refused ? frame.palette.error : frame.palette.primary;
  ctx.globalAlpha = 0.14;
  ctx.fillRect(0, target.top, frame.width, target.height);

  ctx.globalAlpha = 0.9;
  ctx.strokeStyle = target.refused ? frame.palette.error : frame.palette.primaryInk;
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
  ctx.strokeStyle = frame.palette.primaryInk;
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
