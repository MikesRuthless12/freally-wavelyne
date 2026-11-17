/**
 * ⛔ **The audio clip editor's drawing** — TASK-055A.
 *
 * ⚠ **One canvas.** The waveform, the envelope, both fades, the selection and
 * the playhead are strokes on one surface, for the reason the arrangement gives:
 * a DOM node per element is a layout pass no browser does in a frame.
 *
 * ⚠ **Every function takes what it draws.** No store, no refs — so a test can
 * hand one a recording context and assert what was asked for.
 */

import type { AudioEditorView } from '../../../bindings/AudioEditorView';
import type { EditorGainPoint } from '../../../bindings/EditorGainPoint';
import type { Peaks } from '../../../bindings/Peaks';
import type { WaveWindow } from '../../../bindings/WaveWindow';
import { paintWave as paintLayers, waveLayers } from '../../../plot-kit/core/plot';
import type { Palette } from '../../arrangement/draw';

import { mergeByTick, type Span } from '../ticks';
import { frameToTick, tickToFrame, tickToX, type WaveLayout } from './layout';

/** How tall the waveform is, as a fraction of the canvas. */
const WAVE_SHARE = 0.72;

/** What one frame of the editor draws. */
export interface WavePaint {
  readonly ctx: CanvasRenderingContext2D;
  readonly width: number;
  readonly height: number;
  readonly colours: Palette;
  readonly view: AudioEditorView;
  readonly layout: WaveLayout;
  /** The arrangement's peak cache for this source, when it has one. */
  readonly peaks: Peaks | undefined;
  /** ⛔ Samples read from the file, when the zoom is finer than the peaks. */
  readonly window: WaveWindow | undefined;
  /** What is selected, in ticks from the start of the clip. */
  readonly selection: Span | undefined;
  /** Where the playhead is, in ticks from the start of the clip, or `null`. */
  readonly playheadTick: number | null;
  /** The envelope as it is being drawn, over the committed one, by tick. */
  readonly pending: ReadonlyMap<number, EditorGainPoint>;
  /**
   * ⛔ **Where the hits are, in frames from the start of the clip** — transient
   * markers, carried from TASK-055A.
   *
   * ⚠ `undefined` is "never scanned", which is not the same as "no hits": one
   * draws nothing and the other draws nothing *and* means the take is smooth.
   */
  readonly transients: readonly number[] | undefined;
  /**
   * ⛔ **The part of the clip an edge drag would KEEP**, in its own ticks, or
   * `undefined` when no edge is held — IB5. ⚠ A fade drag needs no field of its
   * own: the panel hands in a `view` with the dragged fade already applied.
   */
  readonly trim?: Span | undefined;
}

/** Paints the whole editor. */
export function paintWave(paint: WavePaint): void {
  const { ctx, width, height, colours } = paint;
  ctx.clearRect(0, 0, width, height);
  ctx.fillStyle = colours.surface;
  ctx.fillRect(0, 0, width, height);

  paintSamples(paint);
  paintTransients(paint);
  paintFades(paint);
  paintEnvelope(paint);
  paintPitchMoves(paint);
  paintSelection(paint);
  paintPlayhead(paint);
  paintEdges(paint);
  paintTrim(paint);
}

/**
 * ⛔ **What an edge drag would cut away, washed out while it is dragged** — IB5.
 *
 * ▶ The edges committed on release and drew nothing while they moved, so a
 * producer trimmed blind. ⚠ The cut part is DIMMED rather than hidden, and the
 * new edge is drawn where the release would put it — the same two numbers the
 * commit sends (`layout.gripOutcome`).
 */
function paintTrim(paint: WavePaint): void {
  const { ctx, height, colours, view, layout, trim } = paint;
  if (trim === undefined) return;
  const left = tickToX(0, layout);
  const right = tickToX(Math.max(view.lengthTicks, trim.toTick), layout);
  const from = tickToX(trim.fromTick, layout);
  const to = tickToX(trim.toTick, layout);
  ctx.save();
  ctx.fillStyle = colours.bg;
  ctx.globalAlpha = 0.6;
  if (from > left) ctx.fillRect(left, 0, from - left, height);
  if (right > to) ctx.fillRect(to, 0, right - to, height);
  ctx.globalAlpha = 1;
  // ⚠ Two one-pixel edges are lines, so the green ink, never the lime.
  ctx.fillStyle = colours.primaryInk;
  ctx.fillRect(Math.round(from), 0, 1, height);
  ctx.fillRect(Math.round(to) - 1, 0, 1, height);
  ctx.restore();
}

/**
 * ⛔ **The hits, as a tick down the waveform** — transient markers.
 *
 * ⚠ **Under the fades and the envelope, over the samples.** A marker is a
 * reference a producer cuts against, not a control: it must be visible through
 * the waveform and must never sit on top of a handle they are dragging.
 *
 * ⚠ **Only where the canvas is**, because a take can have thousands of them and
 * a stroke per marker off-screen is a stroke for nothing.
 */
function paintTransients(paint: WavePaint): void {
  const { ctx, height, colours, view, layout, transients } = paint;
  if (transients === undefined || transients.length === 0) return;

  const top = height * WAVE_SHARE;
  ctx.save();
  ctx.strokeStyle = colours.textMuted;
  ctx.globalAlpha = 0.55;
  ctx.lineWidth = 1;
  ctx.beginPath();
  for (const frame of transients) {
    const x = Math.round(tickToX(frameToTick(frame, view), layout)) + 0.5;
    if (x < 0 || x > layout.width) continue;
    ctx.moveTo(x, 0);
    ctx.lineTo(x, top);
  }
  ctx.stroke();
  ctx.restore();
}

/**
 * ⛔ **The waveform, from whichever source can actually answer.**
 *
 * ⛔ **The file wins when it is there.** The peak cache holds one bucket per
 * `framesPerPeak` frames — the arrangement's zoom. *"The clip's own waveform at
 * its own zoom, down to the sample"* means that below that resolution the cache
 * draws a flat line, and the window read from the file is what is drawn instead.
 */
function paintSamples(paint: WavePaint): void {
  const { ctx, width, height, colours, view, layout, window: read, peaks } = paint;
  const middle = height * WAVE_SHARE * 0.5;
  const reach = middle - 2;
  const highs: number[] = [];
  const lows: number[] = [];
  let body: number[] | null = null;

  if (read !== undefined && read.low.length > 0) {
    const columns = read.low.length;
    for (let x = 0; x < width; x += 1) {
      // ⛔ CRS5: a reversed clip's window was read over the MIRRORED span (see
      // `refreshWindow`), so its columns are drawn right to left — the same
      // rule the peak path below follows, so the two zooms draw one clip.
      const column = view.reversed ? width - 1 - x : x;
      const at = Math.floor((column / width) * columns);
      highs.push(read.high[at] ?? 0);
      lows.push(read.low[at] ?? 0);
    }
  } else {
    if (peaks === undefined || peaks.low.length === 0) return;
    const perPeak = Math.max(1, peaks.framesPerPeak);
    // ⛔ TASK-679I: each bucket's loudness, where the engine measured it.
    const loud = peaks.rms.length >= peaks.low.length ? peaks.rms : null;
    body = loud === null ? null : [];
    for (let x = 0; x < width; x += 1) {
      // ⚠ Reversed reads the buckets backwards, so what is drawn is what plays. A
      // waveform that disagreed with the sound would be worse than none.
      const tick = view.reversed
        ? view.lengthTicks - (layout.scrollTicks + ((x + 0.5) / width) * layout.shownTicks)
        : layout.scrollTicks + ((x + 0.5) / width) * layout.shownTicks;
      const bucket = Math.floor(tickToFrame(tick, view) / perPeak);
      highs.push(((peaks.high[bucket] ?? 128) - 128) / 127);
      lows.push(((peaks.low[bucket] ?? 128) - 128) / 127);
      body?.push((loud?.[bucket] ?? 0) / 255);
    }
  }
  // ⛔⛔ TASK-679I (the owner, 2026-11-16: *"the waveforms need to look ultra-realistic too
  // though not just filled in lines"*): the clip's waveform in depth, the fleet kit's pen — the
  // band between each column's lowest and highest sample soft, its loudness lit from the centre
  // line where the engine measured it, a fine lit edge along its top and its foot. One point a
  // column, at its middle.
  if (highs.length < 2) return;
  paintLayers(
    ctx,
    { accent: colours.primaryInk, label: colours.textMuted, glow: colours.glow ?? 0 },
    waveLayers(highs, lows, 0.5, highs.length - 1, middle, reach, { body }),
    { top: middle - reach, foot: middle + reach, mid: middle, accent: colours.primaryInk },
  );
}

/**
 * ⛔ **Both fades, as the triangles the arrangement draws.**
 *
 * ⚠ The same shapes on both surfaces, because they are the same two numbers —
 * a fade that looked different in the editor would be a second opinion about the
 * clip.
 */
function paintFades(paint: WavePaint): void {
  const { ctx, height, colours, view, layout } = paint;
  const wave = height * WAVE_SHARE;
  ctx.strokeStyle = colours.border;
  ctx.lineWidth = 1;

  if (view.fadeInTicks > 0) {
    ctx.beginPath();
    ctx.moveTo(tickToX(0, layout), wave);
    ctx.lineTo(tickToX(view.fadeInTicks, layout), 0);
    ctx.stroke();
  }
  if (view.fadeOutTicks > 0) {
    ctx.beginPath();
    ctx.moveTo(tickToX(view.lengthTicks - view.fadeOutTicks, layout), 0);
    ctx.lineTo(tickToX(view.lengthTicks, layout), wave);
    ctx.stroke();
  }

  // ⛔ **The two fade handles, in the top band where they are grabbed** —
  // CRA13. A zero-length fade's handle sits on the edge, and a handle nobody
  // can see is one nobody finds.
  ctx.fillStyle = colours.border;
  for (const tick of [view.fadeInTicks, view.lengthTicks - view.fadeOutTicks]) {
    ctx.fillRect(Math.round(tickToX(tick, layout)) - 3, 0, 6, 6);
  }
}

/**
 * ⛔ **The gain envelope, over the waveform** — the third gain control.
 *
 * ⚠ What is drawn is the committed envelope with the drag painted over it, so a
 * sweep shows while it happens rather than on release.
 */
function paintEnvelope(paint: WavePaint): void {
  const { ctx, height, colours, view, layout, pending } = paint;
  const drawn = mergeByTick(view.gainPoints, pending);
  if (drawn.length === 0) return;

  ctx.strokeStyle = colours.signal;
  ctx.lineWidth = 2;
  ctx.beginPath();
  drawn.forEach(({ tick, gain }, at) => {
    const x = tickToX(tick, layout);
    const y = height - Math.min(1, Math.max(0, gain)) * (height - 4) - 2;
    if (at === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  });
  ctx.stroke();
}

/**
 * ⛔ **Where the clip is moved in pitch** — TASK-412: a bar along the foot of
 * the waveform under each moved span, so a producer can see what *Clear pitch
 * moves* would take away.
 *
 * ⚠ **A bar, not a wash**: a wash is what a selection looks like, and a move
 * drawn like one would read as something selected. ⚠ The green ink — a bar is
 * a mark, and the lime is only ever a fill (`Palette::primary`).
 */
function paintPitchMoves(paint: WavePaint): void {
  const { ctx, height, colours, view, layout } = paint;
  if (view.pitchMoves.length === 0) return;
  ctx.save();
  ctx.fillStyle = colours.primaryInk;
  for (const { fromTick, toTick } of view.pitchMoves) {
    const from = tickToX(fromTick, layout);
    const to = tickToX(toTick, layout);
    if (to < 0 || from > layout.width) continue;
    ctx.fillRect(Math.round(from), height - 4, Math.max(1, Math.round(to - from)), 4);
  }
  ctx.restore();
}

/**
 * What is selected, as a wash. ⚠ What *Silence* and every range gesture act on.
 *
 * ⚠ The marquee's own colour and alpha, from `arrangement/draw.ts` — a
 * selection that looked different on the two surfaces would read as a different
 * kind of selection.
 */
function paintSelection(paint: WavePaint): void {
  const { ctx, height, colours, layout, selection } = paint;
  if (selection === undefined) return;
  const from = tickToX(selection.fromTick, layout);
  const to = tickToX(selection.toTick, layout);
  ctx.save();
  ctx.fillStyle = colours.primary;
  ctx.globalAlpha = 0.18;
  ctx.fillRect(Math.min(from, to), 0, Math.abs(to - from), height);
  ctx.restore();
}

/**
 * ⛔ **The playhead, where the engine actually reached** — TASK-045A.
 *
 * ⚠ Drawn only while it is inside this clip. A line pinned to an edge for the
 * rest of the session is a readout that lies, which is what § 5 forbids.
 */
function paintPlayhead(paint: WavePaint): void {
  const { ctx, height, colours, view, layout, playheadTick } = paint;
  if (playheadTick === null) return;
  if (playheadTick < 0 || playheadTick > view.lengthTicks) return;
  const x = Math.round(tickToX(playheadTick, layout));
  // ⚠ A dark halo under the line, exactly as the arrangement draws it: a
  // one-pixel line over a bright waveform is a line nobody can find.
  ctx.save();
  ctx.globalAlpha = 0.55;
  ctx.fillStyle = colours.bg;
  ctx.fillRect(x - 1, 0, 3, height);
  ctx.globalAlpha = 1;
  ctx.fillStyle = colours.signal;
  ctx.fillRect(x, 0, 1, height);
  ctx.restore();
}

/** The clip's two edges, so the handles can be seen before they are grabbed. */
function paintEdges(paint: WavePaint): void {
  const { ctx, height, colours, view, layout } = paint;
  ctx.fillStyle = colours.border;
  ctx.fillRect(Math.round(tickToX(0, layout)), 0, 1, height);
  ctx.fillRect(Math.round(tickToX(view.lengthTicks, layout)) - 1, 0, 1, height);
}
