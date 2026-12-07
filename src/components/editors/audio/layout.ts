/**
 * ⛔ **Where everything sits in the audio clip editor** — TASK-055A.
 *
 * ⚠ **The axis is the CLIP's ticks, not the source's frames.** The envelope, the
 * fades, the silence and the playhead are all in ticks from the start of the
 * clip; only the waveform is in frames. Converting once, here, is what stops
 * five callers each inventing their own idea of where tick 960 is.
 *
 * ⛔ **No React, no canvas, no store.** Every function is arithmetic over its
 * arguments, so each rule can be asserted without mounting anything.
 */

import type { AudioEditorView } from '../../../bindings/AudioEditorView';

/** How wide a fade or edge handle's grab zone is, in pixels. */
export const EDGE_GRAB = 8;

/** The narrowest a zoom may go: one tick across the whole canvas. */
export const MIN_TICKS_SHOWN = 1;

/** What the audio editor is showing, horizontally. */
export interface WaveLayout {
  /** The leftmost tick of the clip that is drawn. */
  readonly scrollTicks: number;
  /** How many ticks the canvas covers. */
  readonly shownTicks: number;
  /** How wide the canvas is, in CSS pixels. */
  readonly width: number;
}

/** Where a tick lands, in pixels from the left of the canvas. */
export function tickToX(tick: number, layout: WaveLayout): number {
  if (layout.shownTicks <= 0) return 0;
  return ((tick - layout.scrollTicks) / layout.shownTicks) * layout.width;
}

/** Which tick sits under a pixel. */
export function xToTick(x: number, layout: WaveLayout): number {
  if (layout.width <= 0) return layout.scrollTicks;
  return layout.scrollTicks + (x / layout.width) * layout.shownTicks;
}

/**
 * Which source frame a tick of the clip plays.
 *
 * ⚠ Linear across the clip's own length, using the frame span the backend
 * measured over the project's tempo map — see `AudioEditorView::clip_frames`.
 * A clip of zero length has no frames and answers with its own start.
 */
export function tickToFrame(tick: number, view: AudioEditorView): number {
  if (view.lengthTicks <= 0) return view.sourceStartFrame;
  const into = (tick / view.lengthTicks) * view.clipFrames;
  return view.sourceStartFrame + into;
}

/**
 * ⛔ **Which tick of the clip a frame of it is** — the inverse of
 * [[tickToFrame]].
 *
 * ⛔ **A transient is measured in FRAMES and drawn against TICKS**, and the
 * conversion has to be the exact inverse of the one that reads a frame, or a
 * marker sits a fraction of a beat away from the hit it is marking. ⚠ `frame`
 * is from the start of the CLIP, which is what `transients` answers in.
 */
export function frameToTick(frame: number, view: AudioEditorView): number {
  if (view.clipFrames <= 0) return 0;
  return (frame / view.clipFrames) * view.lengthTicks;
}

/** What a press on the waveform is asking for. */
export type WaveGrip =
  | { readonly kind: 'fadeIn' }
  | { readonly kind: 'fadeOut' }
  | { readonly kind: 'start' }
  | { readonly kind: 'end' }
  | { readonly kind: 'surface' };

/**
 * ⛔ **How tall the band along the top is where a press means a FADE**, in
 * pixels — the arrangement's own corner rule (`arrangement/layout.FADE_GRAB`).
 */
export const FADE_CORNER = 10;

/**
 * ⛔ **What a press at `x`, `y` has hold of.**
 *
 * ⛔⛔ **THE TOP BAND IS THE FADES'** — CRA13. ▶ Below it, the two edges are
 * tested before the two fades, and a fade of zero puts its handle exactly on
 * the edge it starts from — so the edge always won and a fade could never be
 * STARTED from this editor, only moved once the arrangement had made one. ⚠ The
 * arrangement gives its clips' top corners to the fades for the same reason;
 * this is that rule, and the handles are drawn there so they can be found.
 *
 * ⛔ **Below the band the order is the priority, and it is deliberate.** The
 * two edges are tested before the two fades, because at a zoom where the whole
 * clip is a hundred pixels wide the fade handle of a long fade can sit under the
 * edge — and a producer pressing the very end of a clip means the end of the
 * clip.
 */
export function gripAt(x: number, y: number, view: AudioEditorView, layout: WaveLayout): WaveGrip {
  const left = tickToX(0, layout);
  const right = tickToX(view.lengthTicks, layout);
  const fadeIn = tickToX(view.fadeInTicks, layout);
  const fadeOut = tickToX(view.lengthTicks - view.fadeOutTicks, layout);

  if (y < FADE_CORNER) {
    // ⚠ The nearer of the two, so a clip zoomed out to a sliver still hands
    // each corner to its own fade.
    const toIn = Math.abs(x - fadeIn);
    const toOut = Math.abs(x - fadeOut);
    if (Math.min(toIn, toOut) <= EDGE_GRAB) {
      return toIn <= toOut ? { kind: 'fadeIn' } : { kind: 'fadeOut' };
    }
  }

  if (Math.abs(x - left) <= EDGE_GRAB) return { kind: 'start' };
  if (Math.abs(x - right) <= EDGE_GRAB) return { kind: 'end' };

  // ⚠ **No `fadeInTicks > 0` guard, because the ordering already is one.** A
  // fade of zero puts its handle exactly on the edge it starts from, and the two
  // edges are tested above — so the guard could never change an answer. It was
  // written, and the test for it went GREEN with it removed. Dead conditions
  // read as live rules; this comment is the rule.
  if (Math.abs(x - fadeIn) <= EDGE_GRAB) return { kind: 'fadeIn' };
  if (Math.abs(x - fadeOut) <= EDGE_GRAB) return { kind: 'fadeOut' };

  return { kind: 'surface' };
}

/**
 * ⛔⛔ **WHAT A HANDLE DRAGGED TO `at` WOULD DO** — one answer for the preview
 * and the commit (IB5).
 *
 * ▶ The fades and the edges committed on release and drew nothing while they
 * moved, so a producer dragged blind. ⚠ **The paint and the release both ask
 * this**, because a preview computed one way and a commit computed another is a
 * handle that lands somewhere other than where it was drawn.
 *
 * - `fades` — the two fade lengths the clip would have.
 * - `trim` — the part of the clip, in its own ticks, that would be KEPT.
 */
export type GripOutcome =
  | { readonly kind: 'fades'; readonly fadeInTicks: number; readonly fadeOutTicks: number }
  | {
      readonly kind: 'trim';
      readonly keep: { readonly fromTick: number; readonly toTick: number };
    };

export function gripOutcome(
  kind: Exclude<WaveGrip['kind'], 'surface'>,
  at: number,
  view: AudioEditorView,
): GripOutcome {
  const tick = Math.round(at);
  switch (kind) {
    case 'fadeIn':
      return {
        kind: 'fades',
        fadeInTicks: clampFade(tick, view.fadeOutTicks, view.lengthTicks),
        fadeOutTicks: view.fadeOutTicks,
      };
    case 'fadeOut':
      return {
        kind: 'fades',
        fadeInTicks: view.fadeInTicks,
        fadeOutTicks: clampFade(view.lengthTicks - tick, view.fadeInTicks, view.lengthTicks),
      };
    case 'start':
      // ⚠ The sample start: how far into the source the clip begins. The clip
      // keeps its place on the timeline and loses its front.
      return {
        kind: 'trim',
        keep: {
          fromTick: Math.max(0, Math.min(tick, view.lengthTicks - 1)),
          toTick: view.lengthTicks,
        },
      };
    case 'end':
      return { kind: 'trim', keep: { fromTick: 0, toTick: Math.max(1, tick) } };
  }
}

/**
 * ⛔ **A fade may never cross the other one**, the arrangement's own rule.
 *
 * ⚠ Clamped rather than refused: a producer dragging a fade past the middle
 * asked for the longest fade there is room for, and a gesture that threw the
 * whole drag away for its last pixel is one they would have to repeat.
 */
export function clampFade(wanted: number, other: number, lengthTicks: number): number {
  const room = Math.max(0, lengthTicks - other);
  return Math.min(Math.max(0, Math.round(wanted)), room);
}

/**
 * ⛔ **Zoom, anchored under the pointer** — the arrangement's rule, so the two
 * surfaces feel like one product.
 *
 * ⚠ The tick under the pointer stays under the pointer, which is what makes a
 * wheel zoom feel like moving a magnifier rather than jumping.
 */
export function zoomedAt(
  layout: WaveLayout,
  factor: number,
  pointerX: number,
  lengthTicks: number,
): { readonly scrollTicks: number; readonly shownTicks: number } {
  const under = xToTick(pointerX, layout);
  // ⚠ Never past the whole clip, and never below one tick: a canvas showing
  // less than a tick has nothing left to divide.
  const shown = Math.min(
    Math.max(MIN_TICKS_SHOWN, layout.shownTicks / factor),
    Math.max(MIN_TICKS_SHOWN, lengthTicks),
  );
  const across = layout.width <= 0 ? 0 : pointerX / layout.width;
  const scroll = under - across * shown;
  return {
    shownTicks: shown,
    // ⚠ Held inside the clip. The editor is about ONE clip, so there is nothing
    // to see either side of it.
    scrollTicks: Math.min(Math.max(0, scroll), Math.max(0, lengthTicks - shown)),
  };
}

/**
 * A span of the clip, in ticks. ⚠ The editors' shared one — see `../ticks`,
 * where `spanBetween` makes one — re-exported because `state/audioEditor.ts`
 * reads it from here.
 */
export type { Span } from '../ticks';
