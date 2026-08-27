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

import { barsBetween, formatSeconds } from '../../lib/bars';
import { SUBTICKS_PER_TICK, edit, locateTick, snapTick } from '../../state/arrangement';
import { playheadNow, usePlayheadPosition } from '../../state/meters';
import { useArrangement } from '../../state/seam';

import { readPalette, type Palette } from './draw';
import { hexOf, tickToX, xToTick } from './layout';

/** How wide the end-marker handle is, in pixels. */
const END_GRAB = 10;

/** What the pointer is doing on the ruler. */
type Gesture = 'none' | 'scrub' | 'end' | 'loop';

export function Ruler() {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<Palette | null>(null);
  const gesture = useRef<Gesture>('none');
  const [, redraw] = useState(0);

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
    const width = holder.clientWidth;
    const height = holder.clientHeight;
    if (width === 0 || height === 0) return;

    const ratio = Math.min(3, window.devicePixelRatio || 1);
    // ⚠ **Both dimensions.** Testing the width alone leaves a backing store
    // the wrong HEIGHT whenever the ruler's own row changes — a splitter drag, a
    // window moved to a display at another scale factor — and the ruler then
    // draws its bar numbers stretched or clipped until the width happens to
    // change too.
    if (
      element.width !== Math.round(width * ratio) ||
      element.height !== Math.round(height * ratio)
    ) {
      element.width = Math.round(width * ratio);
      element.height = Math.round(height * ratio);
      element.style.width = `${width}px`;
      element.style.height = `${height}px`;
    }
    const ctx = element.getContext('2d');
    if (ctx === null) return;
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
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

    // ⛔ The loop brace.
    if (view.loopSpan.end > view.loopSpan.start) {
      const x0 = tickToX(view.loopSpan.start, scrollTicks, pixelsPerTick);
      const x1 = tickToX(view.loopSpan.end, scrollTicks, pixelsPerTick);
      ctx.fillStyle = colours.primary;
      ctx.globalAlpha = view.loopSpan.enabled ? 0.9 : 0.35;
      ctx.fillRect(x0, 0, Math.max(2, x1 - x0), 4);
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

    const endTick = Math.max(view.lengthTicks, view.contentEndTicks);
    const endX = tickToX(endTick, scrollTicks, pixelsPerTick);
    if (Math.abs(x - endX) <= END_GRAB) {
      gesture.current = 'end';
      return;
    }
    // ⚠ `Alt` draws a loop brace rather than locating, which is where Live puts
    // it and what a producer's other hand is already on.
    gesture.current = event.altKey ? 'loop' : 'scrub';
    if (gesture.current === 'scrub') {
      void locateTick(Math.max(0, xToTick(x, scrollTicks, pixelsPerTick)));
    } else {
      loopFrom.current = snapTick(xToTick(x, scrollTicks, pixelsPerTick));
    }
  };

  const loopFrom = useRef(0);

  const onPointerMove = (event: React.PointerEvent<HTMLDivElement>): void => {
    if (gesture.current === 'none' || view === undefined) return;
    const x = at(event);
    if (gesture.current === 'scrub') {
      void locateTick(Math.max(0, xToTick(x, scrollTicks, pixelsPerTick)));
    }
    redraw((n) => n + 1);
  };

  const onPointerUp = (event: React.PointerEvent<HTMLDivElement>): void => {
    const was = gesture.current;
    gesture.current = 'none';
    if (view === undefined || was === 'none' || was === 'scrub') return;
    const x = at(event);
    const tick = Math.max(0, snapTick(xToTick(x, scrollTicks, pixelsPerTick)));

    if (was === 'end') {
      // ⛔ **Refused with a sentence past two hours**, not clamped silently —
      // the model decides, and `state/arrangement` keeps the reason.
      void edit({ do: 'setLength', ticks: Math.max(1, tick) });
      return;
    }
    const start = Math.min(loopFrom.current, tick);
    const end = Math.max(loopFrom.current, tick);
    if (end > start) void edit({ do: 'setLoop', start, end, enabled: true });
  };

  const seconds = view === undefined ? 0 : view.lengthSeconds;

  return (
    <div
      ref={box}
      className="ronin-arr-ruler"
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
      <canvas ref={canvas} className="ronin-arr-surface" />
    </div>
  );
}
