/**
 * The ruler: bars, markers, the loop brace, the end of the timeline, and the
 * playhead's grabbable head.
 *
 * ⛔ **Click anywhere on it to locate, drag to scrub** — TASK-045A, owner's
 * requirement. The playhead follows playback and never predicts it: what is
 * drawn is the position the audio thread published, and a click asks the engine
 * to move rather than moving the drawing.
 *
 * ⛔ **The end of the timeline is dragged here.** The project's length is not
 * fixed at creation — the ruler grows as content is placed near its end, and a
 * producer can pull the end marker further out by hand, up to two hours. Past
 * that the drag stops and the reason is said out loud rather than the drop
 * being silently refused.
 *
 * ⚠ Canvas rather than DOM for the same reason the timeline is: at the smallest
 * zoom a two-hour project has thousands of bar lines in view, and each one as an
 * element is a layout pass.
 */

import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ArrangementView } from '../../bindings/ArrangementView';
import { barsBetween, formatSeconds, signatureAt, ticksPerBar } from '../../lib/bars';
import {
  SUBTICKS_PER_TICK,
  edit,
  locateTick,
  setGestureInFlight,
  snapTick,
} from '../../state/arrangement';
import { playheadNow, usePlayheadPosition } from '../../state/meters';
import { useArrangement } from '../../state/seam';

import { prepareCanvas, readPalette, type Palette } from './draw';
import { hexOf, tickToX, xToTick } from './layout';

/** How wide the end-marker handle is, in pixels. */
const END_GRAB = 10;

/** How tall the loop's connector is. */
const LOOP_BAR = 4;

/** How tall its handles are, and how wide their grab area is. */
const LOOP_HANDLE = 9;
const LOOP_GRAB = 5;

/**
 * ⛔ **The shortest a loop may be dragged to.**
 *
 * Owner's requirement: dragging one handle past the other *"must not invert the
 * loop — clamp at a one-bar minimum rather than letting `start` cross `end`"*.
 * ⚠ One bar of the metre in force where the handle is, not a fixed number of
 * ticks: a bar of 6/8 is not a bar of 4/4, and clamping to the wrong one is how
 * a loop ends up a beat short of what a producer dragged.
 */
function shortestLoop(view: ArrangementView, atTick: number): number {
  return Math.max(1, ticksPerBar(signatureAt(atTick, view.timeSigMap), view.ppq));
}

/** What the pointer is doing on the ruler. */
/**
 * What the pointer is in the middle of doing on the ruler.
 *
 * ⛔ **`loop-start`, `loop-end` and `loop-move` are three different controls
 * on one brace**, as the owner drew it: a handle moves its own end and leaves
 * the other, the connector moves both and keeps the length. `loop-draw` is the
 * old `Alt`-drag, which draws a new brace from nothing.
 */
type Gesture =
  | { kind: 'none' }
  | { kind: 'scrub' }
  | { kind: 'end' }
  | { kind: 'loop-draw'; from: number }
  | { kind: 'loop-start' }
  | { kind: 'loop-end' }
  | { kind: 'loop-move'; grabbedTick: number; start: number; end: number };

export function Ruler() {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<Palette | null>(null);
  const gesture = useRef<Gesture>({ kind: 'none' });
  const [, redraw] = useState(0);

  /**
   * ⛔⛔ **THE ONLY DOOR TO `gesture.current`, AND THIS SURFACE IS WHY THE DOOR
   * EXISTS.**
   *
   * ▶ Found by the adversarial review. Following the playhead was built against
   * the *timeline canvas's* gesture ref and knew nothing about this one — so
   * while a producer dragged a loop handle or the end-of-timeline marker during
   * playback, the view paged underneath them.
   *
   * ⛔ **And every commit below reads the scroll at the moment of RELEASE.**
   * `onPointerUp` converts the pointer through `xToTick(x, scrollTicks, …)`
   * using the subscribed `scrollTicks`, so a page that landed mid-drag put the
   * loop end — or `setLength`, the project's own length — 5.75 bars from where
   * the handle was let go, at the default zoom on a 1 200 px canvas. ⚠ The
   * scrub is worse still: it locates on every `pointermove`, so a page makes
   * the same screen x name a later tick, which pages again — the view and the
   * playhead running away together for as long as the pointer keeps moving.
   *
   * ⚠ **So the ref is never assigned directly below.** See the twin setter in
   * `Timeline`: a setter cannot be forgotten, a rule beside eight assignments
   * can.
   */
  const setGesture = (next: Gesture): void => {
    gesture.current = next;
    setGestureInFlight('ruler', next.kind !== 'none');
  };

  // ⚠ **Unmounted mid-drag still ends the gesture** — see `Timeline`'s twin.
  useEffect(
    () => () => {
      setGestureInFlight('ruler', false);
    },
    [],
  );

  const view = useArrangement((state) => state.view);
  const scrollTicks = useArrangement((state) => state.scrollTicks);
  const pixelsPerTick = useArrangement((state) => state.pixelsPerTick);
  const position = usePlayheadPosition();
  // ⛔ **Read inside the frame, not subscribed to.** `decodeSnapshot` builds a
  // fresh `transport` object on every read, so `Object.is` never matches and a
  // `usePlayhead()` subscriber re-renders sixty times a second — with the
  // transport stopped and every field byte-identical. ⚠ Worse here than
  // elsewhere: `playhead` was a dependency of the `frame` callback, and the
  // effect that owns the `requestAnimationFrame` loop depends on `frame` — so
  // every snapshot tore the loop down and registered a new one, sixty times a
  // second, on top of a full React reconciliation. The canvas needs the value
  // every frame; the component does not need to re-render for it.

  const frame = useCallback((): void => {
    const element = canvas.current;
    const holder = box.current;
    if (element === null || holder === null || view === undefined) return;
    // ⚠ Shared with the timeline's canvas — see `prepareCanvas`, which is
    // where the both-dimensions rule and the DPR clamp live.
    const prepared = prepareCanvas(element, holder);
    if (prepared === null) return;
    const { ctx, width, height } = prepared;
    if (palette.current === null) palette.current = readPalette(holder);
    const colours = palette.current;

    ctx.clearRect(0, 0, width, height);
    ctx.fillStyle = colours.surface;
    ctx.fillRect(0, 0, width, height);

    const from = scrollTicks;
    const to = scrollTicks + width / pixelsPerTick;
    const bars = barsBetween(from, to, view.ppq, view.timeSigMap);

    // ⚠ Every bar line, but a number only where one will fit — a ruler of
    // overlapping numbers is less readable than a ruler of none.
    // ⛔ **A literal stack, because a canvas cannot resolve `var()`.** This
    // read `'10px var(--font-mono), monospace'`, which the 2D context parses as
    // a CSS font shorthand with no element to resolve custom properties
    // against — so the whole assignment failed to parse and was **silently
    // ignored**, leaving the context default. Every bar number and marker name
    // drew in the browser's sans-serif instead of the project's mono, in both
    // themes, which is why the ruler's numbers never matched the canvas's.
    // ⚠ `draw.ts` gets this right; the ruler was the copy that did not.
    ctx.font = '10px ui-monospace, SFMono-Regular, Menlo, Consolas, monospace';
    ctx.textBaseline = 'top';
    let lastLabel = -Infinity;
    for (const line of bars) {
      const x = Math.round(tickToX(line.tick, scrollTicks, pixelsPerTick));
      if (x < -2 || x > width) continue;
      ctx.fillStyle = colours.border;
      ctx.fillRect(x, height * 0.5, 1, height * 0.5);
      if (x - lastLabel < 34) continue;
      lastLabel = x;
      ctx.fillStyle = colours.textMuted;
      ctx.fillText(String(line.bar), x + 3, 3);
    }

    // ⛔ **The loop brace: two handles joined by a connector**, as the owner
    // drew it (2026-08-26). The connector is a control in its own right — drag
    // it and the whole loop slides, keeping its length; drag a handle and only
    // that end moves. See `onPointerDown`.
    if (view.loopSpan.end > view.loopSpan.start) {
      const x0 = tickToX(view.loopSpan.start, scrollTicks, pixelsPerTick);
      const x1 = tickToX(view.loopSpan.end, scrollTicks, pixelsPerTick);
      ctx.fillStyle = colours.primary;
      // ⚠ Dimmed when off, because a brace a producer cannot see is one they
      // cannot grab — and it opens off.
      ctx.globalAlpha = view.loopSpan.enabled ? 0.95 : 0.4;
      ctx.fillRect(x0, 0, Math.max(2, x1 - x0), LOOP_BAR);
      // ⚠ The handles are drawn TALLER than the connector, so the two targets
      // read apart at a glance rather than by trial.
      ctx.fillRect(x0, 0, LOOP_GRAB, LOOP_HANDLE);
      ctx.fillRect(x1 - LOOP_GRAB, 0, LOOP_GRAB, LOOP_HANDLE);
      ctx.globalAlpha = 1;
    }

    // Markers.
    for (const marker of view.markers) {
      const x = Math.round(tickToX(marker.tick, scrollTicks, pixelsPerTick));
      if (x < -40 || x > width) continue;
      ctx.fillStyle = hexOf(marker.color);
      ctx.fillRect(x, 0, 2, height);
      ctx.fillText(marker.name, x + 4, height * 0.5);
    }

    // ⛔ The end of the timeline, and its handle.
    const endTick = Math.max(view.lengthTicks, view.contentEndTicks);
    const endX = Math.round(tickToX(endTick, scrollTicks, pixelsPerTick));
    if (endX >= -END_GRAB && endX <= width) {
      ctx.fillStyle = colours.textMuted;
      ctx.fillRect(endX - 1, 0, 2, height);
      ctx.beginPath();
      ctx.moveTo(endX - 1, 0);
      ctx.lineTo(endX - 1 - END_GRAB, 0);
      ctx.lineTo(endX - 1, END_GRAB);
      ctx.closePath();
      ctx.fill();
    }

    // ⛔ The playhead's head. `--color-signal`, reserved for exactly this.
    const playhead = playheadNow();
    if (playhead !== null) {
      const x = Math.round(
        tickToX(playhead.position / SUBTICKS_PER_TICK, scrollTicks, pixelsPerTick),
      );
      if (x >= -8 && x <= width + 8) {
        ctx.fillStyle = colours.signal;
        ctx.fillRect(x, 0, 1, height);
        ctx.beginPath();
        ctx.moveTo(x - 5, 0);
        ctx.lineTo(x + 5, 0);
        ctx.lineTo(x, 9);
        ctx.closePath();
        ctx.fill();
      }
    }

    ctx.fillStyle = colours.border;
    ctx.fillRect(0, height - 1, width, 1);
  }, [view, scrollTicks, pixelsPerTick]);

  useEffect(() => {
    let handle = 0;
    const tick = (): void => {
      frame();
      handle = requestAnimationFrame(tick);
    };
    handle = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(handle);
    };
  }, [frame]);

  useEffect(() => {
    const observer = new MutationObserver(() => {
      palette.current = null;
    });
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme'],
    });
    return () => {
      observer.disconnect();
    };
  }, []);

  const at = (event: React.PointerEvent<HTMLDivElement>): number => {
    const rect = event.currentTarget.getBoundingClientRect();
    return event.clientX - rect.left;
  };

  const onPointerDown = (event: React.PointerEvent<HTMLDivElement>): void => {
    if (view === undefined) return;
    const x = at(event);
    event.currentTarget.setPointerCapture(event.pointerId);
    const tick = Math.max(0, xToTick(x, scrollTicks, pixelsPerTick));

    const endTick = Math.max(view.lengthTicks, view.contentEndTicks);
    const endX = tickToX(endTick, scrollTicks, pixelsPerTick);
    if (Math.abs(x - endX) <= END_GRAB) {
      setGesture({ kind: 'end' });
      return;
    }

    // ⛔ **The brace's own controls, and they come before locating.**
    //
    // **Owner's drawing, 2026-08-26.** The connector joins the two handles and is
    // itself a control: drag it and the whole loop slides keeping its length;
    // drag a handle and only that end moves. ⚠ Only in the top strip, so the
    // rest of the ruler still scrubs — a producer clicking the bar numbers has
    // not asked to move a loop.
    const { start: loopStart, end: loopEnd, enabled } = view.loopSpan;
    const startX = tickToX(loopStart, scrollTicks, pixelsPerTick);
    const endLoopX = tickToX(loopEnd, scrollTicks, pixelsPerTick);
    const inStrip = event.nativeEvent.offsetY <= LOOP_HANDLE;

    if (inStrip && loopEnd > loopStart) {
      // ⛔ **`Ctrl`/`Cmd`+click toggles it on and off.** One control, toggling,
      // exactly like Record — and it is a project change, so it is one operation
      // and one undo press.
      if (event.ctrlKey || event.metaKey) {
        if (x >= startX - LOOP_GRAB && x <= endLoopX + LOOP_GRAB) {
          setGesture({ kind: 'none' });
          void edit({ do: 'setLoop', start: loopStart, end: loopEnd, enabled: !enabled });
          return;
        }
      }

      if (Math.abs(x - startX) <= LOOP_GRAB) {
        setGesture({ kind: 'loop-start' });
        return;
      }
      if (Math.abs(x - endLoopX) <= LOOP_GRAB) {
        setGesture({ kind: 'loop-end' });
        return;
      }
      if (x > startX && x < endLoopX) {
        // ⚠ The tick the pointer grabbed, so the loop slides by how far the
        // pointer moved rather than snapping its start under the cursor.
        setGesture({
          kind: 'loop-move',
          grabbedTick: tick,
          start: loopStart,
          end: loopEnd,
        });
        return;
      }
    }

    // ⚠ `Alt` draws a NEW brace rather than locating, which is where Live puts
    // it and what a producer's other hand is already on.
    if (event.altKey) {
      setGesture({ kind: 'loop-draw', from: snapTick(tick) });
      return;
    }
    setGesture({ kind: 'scrub' });
    void locateTick(tick);
  };

  const onPointerMove = (event: React.PointerEvent<HTMLDivElement>): void => {
    const g = gesture.current;
    if (g.kind === 'none' || view === undefined) return;
    const x = at(event);
    if (g.kind === 'scrub') {
      void locateTick(Math.max(0, xToTick(x, scrollTicks, pixelsPerTick)));
    }
    redraw((n) => n + 1);
  };

  /**
   * ⛔ **Where a loop gesture leaves the brace.**
   *
   * ⛔ **The two ends can never cross.** Owner's requirement: dragging one
   * handle past the other *"must not invert the loop — clamp at a one-bar
   * minimum"*. Each handle is clamped against the room the other leaves, which
   * is the same rule the clip fades follow.
   */
  const loopAfter = (
    g: Gesture,
    tick: number,
    span: { start: number; end: number },
  ): { start: number; end: number } | null => {
    if (view === undefined) return null;
    const snapped = Math.max(0, snapTick(tick));
    switch (g.kind) {
      case 'loop-start': {
        const shortest = shortestLoop(view, span.end);
        return { start: Math.min(snapped, Math.max(0, span.end - shortest)), end: span.end };
      }
      case 'loop-end': {
        const shortest = shortestLoop(view, span.start);
        return { start: span.start, end: Math.max(snapped, span.start + shortest) };
      }
      case 'loop-move': {
        // ⚠ Both ends by the same distance, so the length is untouched — and
        // stopped at zero rather than dragged off the front of the timeline.
        const moved = snapTick(g.start + (tick - g.grabbedTick));
        const start = Math.max(0, moved);
        return { start, end: start + (g.end - g.start) };
      }
      default:
        return null;
    }
  };

  const onPointerUp = (event: React.PointerEvent<HTMLDivElement>): void => {
    const was = gesture.current;
    setGesture({ kind: 'none' });
    if (view === undefined || was.kind === 'none' || was.kind === 'scrub') return;
    const x = at(event);
    const tick = Math.max(0, snapTick(xToTick(x, scrollTicks, pixelsPerTick)));

    if (was.kind === 'end') {
      // ⛔ **Refused with a sentence past two hours**, not clamped silently —
      // the model decides, and `state/arrangement` keeps the reason.
      void edit({ do: 'setLength', ticks: Math.max(1, tick) });
      return;
    }

    if (was.kind === 'loop-draw') {
      const start = Math.min(was.from, tick);
      const end = Math.max(was.from, tick);
      if (end > start) void edit({ do: 'setLoop', start, end, enabled: true });
      return;
    }

    const span = loopAfter(was, xToTick(x, scrollTicks, pixelsPerTick), view.loopSpan);
    if (span === null || (span.start === view.loopSpan.start && span.end === view.loopSpan.end)) {
      return;
    }
    // ⚠ **One operation for the whole drag**, like every other drag in the
    // arrangement — and it leaves the brace's on/off exactly as it found it.
    void edit({
      do: 'setLoop',
      start: span.start,
      end: span.end,
      enabled: view.loopSpan.enabled,
    });
  };

  const seconds = view === undefined ? 0 : view.lengthSeconds;

  return (
    <div
      ref={box}
      className="wavelyne-arr-ruler"
      data-testid="arrangement-ruler"
      role="slider"
      tabIndex={0}
      aria-label={t('arrangement.ruler')}
      aria-valuemin={0}
      aria-valuenow={position === null ? 0 : Math.round(position / SUBTICKS_PER_TICK)}
      aria-valuemax={view === undefined ? 0 : Math.max(view.lengthTicks, view.contentEndTicks)}
      aria-valuetext={formatSeconds(seconds)}
      data-hint={t('hints.ruler')}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
    >
      <canvas ref={canvas} className="wavelyne-arr-surface" />
    </div>
  );
}
