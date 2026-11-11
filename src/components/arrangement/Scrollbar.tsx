/**
 * The arrangement's horizontal scrollbar — and, since TASK-437P, its ZOOM BAR.
 *
 * ⛔⛔ **Above the timeline, and its thumb's ends zoom** (the owner, 2026-11-04:
 * *"a horizontal scrollbar above the arrangement view that you can click and
 * scroll into to enlarge and retract the size of the arrangement view's
 * zoom"*). The body scrolls as it always did; either END, dragged, moves that
 * edge of the view and holds the other (`setViewSpan`); a double-click fits the
 * song; the wheel over it zooms, its left end held, and `Shift`+wheel scrolls (488.6); `Ctrl`+arrows
 * zoom from the keyboard. ⚠ It
 * reads the store's zoom, so the toolbar's keys and every zoom shortcut move it.
 *
 * ⛔ **Owner's requirement, Phase Gate 4:** *"i need to be able to see the
 * entire workspace if i want to, not just with zoom."* A wheel modifier is not a
 * way to see how long your song is. A thumb whose width is the share of the
 * arrangement currently on screen answers *how much of this am I looking at*
 * and *where in it am I* at a glance, and neither question has any other
 * affordance in this surface.
 *
 * ⛔ **It measures against the same length the canvas draws to** —
 * `contentEndTick()`, which is `max(lengthTicks, contentEndTicks)`. A scrollbar
 * with its own idea of how long the project is would put the thumb at the wrong
 * size, and there would be no way to tell which of the two was lying.
 *
 * ⛔ **Pointer events, and the thumb never leaves the track.** See
 * `lib/pointerDrag.ts` for why an HTML5 drag is not an option inside WebView2;
 * this one is simpler still, because the thumb only travels in one axis and the
 * element it started on is the element it stays on — so it captures the pointer
 * the way every other continuous control in Wavelyne does.
 *
 * ⚠ **Keyboard-operable**, like the `Splitter`. A scrollbar reachable only by
 * pointer is a workspace a keyboard user cannot see the far end of.
 */

import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ArrangementOverview } from '../../bindings/ArrangementOverview';
import { callBackend } from '../../lib/backend';
import { barBeatAt } from '../../lib/bars';
import { useWheel } from '../../lib/useWheel';
import {
  KEY_ZOOM_STEP,
  contentEndTick,
  scrollTicksBy,
  scrollToEnd,
  scrollToStart,
  scrollToTick,
  setGestureInFlight,
  setViewSpan,
  useArrangement,
  zoomAt,
  zoomToFit,
} from '../../state/arrangement';

import { hexOf } from './layout';
import { PIXELS_PER_LINE, ZOOM_STEP } from './wheel';

/**
 * The narrowest the thumb is allowed to draw, in pixels.
 *
 * ⚠ § F-35's floor. A two-hour project at full zoom would otherwise give a thumb
 * a fraction of a pixel wide — proportionally honest and impossible to grab.
 */
const MIN_THUMB = 24;

/** How much of a screen one arrow press moves. */
const ARROW_SHARE = 0.1;

/**
 * ⚠ The narrowest span an end may drag the view to, as a share of the song: an
 * end dragged past the other stops here rather than turning the view inside out.
 */
const MIN_SPAN_SHARE = 0.002;

export function Scrollbar() {
  const { t } = useTranslation();
  const view = useArrangement((state) => state.view);
  const scrollTicks = useArrangement((state) => state.scrollTicks);
  const pixelsPerTick = useArrangement((state) => state.pixelsPerTick);
  const track = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  // ⛔⛔ **THE MINI PREVIEW** — TASK-437S (FL Studio draws the song's clips small along its
  // scrollbar): the whole song's runs per track (`playlist::overview`), read again whenever the
  // clips change — the arrangement's clip revision moves for every change to one.
  const revision = useArrangement((state) => state.view?.clipRevision);
  const [overview, setOverview] = useState<ArrangementOverview | null>(null);
  useEffect(() => {
    let current = true;
    void callBackend<ArrangementOverview>('arrangement_overview', {}).then((answer) => {
      if (current && answer !== undefined) setOverview(answer);
    });
    return () => {
      current = false;
    };
  }, [revision]);

  // ⚠ Its own width, not the store's canvas width: this element shares the
  // timeline's grid column, so it *is* the timeline's width — and measuring what
  // it draws in means it cannot disagree with what it draws against.
  useEffect(() => {
    const element = track.current;
    if (element === null) return;
    // ⚠ **The entry's own `contentRect`, not `clientWidth`.** The observer is
    // handed the measurement it just took; going back to the element for it is
    // a second read that can disagree, and in jsdom it is a read of nothing.
    const observer = new ResizeObserver((entries) => {
      const measured = entries[0]?.contentRect.width;
      setWidth(measured ?? element.clientWidth);
    });
    observer.observe(element);
    setWidth(element.clientWidth);
    return () => {
      observer.disconnect();
      // ⚠ **Unmounted mid-drag still ends the gesture** — see `Timeline`'s twin.
      setGestureInFlight('scrollbar', false);
    };
  }, []);

  const visible = width > 0 && pixelsPerTick > 0 ? width / pixelsPerTick : 0;
  // ⚠ `scrollTicks + visible` in the maximum: scrolling past the content end is
  // allowed, and a thumb that ran off its own track would be the alternative.
  const total = Math.max(contentEndTick(), scrollTicks + visible, visible, 1);
  const travel = Math.max(0, total - visible);

  const thumbWidth = Math.min(width, Math.max(MIN_THUMB, (visible / total) * width));
  const room = Math.max(0, width - thumbWidth);
  const at = travel === 0 ? 0 : Math.min(1, scrollTicks / travel);

  /** Puts the view at a fraction of the way along. */
  const goTo = (fraction: number): void => {
    scrollToTick(Math.max(0, Math.min(1, fraction)) * travel);
  };

  /**
   * ⛔ **The drag, on pointer events with capture.** Unlike the reorder drags,
   * this gesture never asks what is under the pointer — the thumb is the only
   * thing it can be about — so capturing is exactly right: the drag survives the
   * pointer leaving the bar, which is most of a fast drag.
   *
   * ⛔ **And the drag is published, like the canvas's and the ruler's.** ▶ The
   * adversarial review found the follow paging the view out from under the
   * ruler's drags; this one has the same shape for a smaller distance. `fromAt`
   * is the thumb's position captured at the press, and every move is measured
   * from it — so a follow that paged the view between the press and the first
   * `pointermove` would make that first move jump by the page. ⚠ After the
   * first move the drag is safe anyway, because `goTo` goes through
   * `scrollToTick`, which holds the follow off; this closes the window before
   * it.
   */
  const onThumbDown = (event: React.PointerEvent<HTMLDivElement>): void => {
    if (event.button !== 0 || room === 0) return;
    event.stopPropagation();
    const thumb = event.currentTarget;
    const fromX = event.clientX;
    const fromAt = at;
    thumb.setPointerCapture(event.pointerId);
    setGestureInFlight('scrollbar', true);

    const move = (moved: PointerEvent): void => {
      goTo(fromAt + (moved.clientX - fromX) / room);
    };
    const up = (): void => {
      setGestureInFlight('scrollbar', false);
      thumb.removeEventListener('pointermove', move);
      thumb.removeEventListener('pointerup', up);
      thumb.removeEventListener('pointercancel', up);
    };
    thumb.addEventListener('pointermove', move);
    thumb.addEventListener('pointerup', up);
    thumb.addEventListener('pointercancel', up);
  };

  /**
   * ⛔⛔ **AN END OF THE THUMB, DRAGGED, ZOOMS ABOUT THE OTHER END** — TASK-437P.
   *
   * ⚠ Measured from the press, against the song's length AS IT WAS at the
   * press: the bar's own scale (`total`) follows the zoom, and a scale that
   * moved under the hand would make every move reinterpret the last one.
   * ⚠ Published like the body's drag, so a follow cannot page the view mid-zoom.
   */
  const onEndDown = (end: 'start' | 'end') => (event: React.PointerEvent<HTMLSpanElement>) => {
    if (event.button !== 0 || width === 0 || view === undefined) return;
    event.stopPropagation();
    const handle = event.currentTarget;
    const fromX = event.clientX;
    const left = scrollTicks;
    const right = scrollTicks + visible;
    const scale = total / width;
    const floor = Math.max(1, total * MIN_SPAN_SHARE);
    handle.setPointerCapture(event.pointerId);
    setGestureInFlight('scrollbar', true);

    const move = (moved: PointerEvent): void => {
      const by = (moved.clientX - fromX) * scale;
      if (end === 'end') setViewSpan(left, Math.max(left + floor, right + by), 'start');
      else setViewSpan(Math.max(0, Math.min(right - floor, left + by)), right, 'end');
    };
    const up = (): void => {
      setGestureInFlight('scrollbar', false);
      handle.removeEventListener('pointermove', move);
      handle.removeEventListener('pointerup', up);
      handle.removeEventListener('pointercancel', up);
    };
    handle.addEventListener('pointermove', move);
    handle.addEventListener('pointerup', up);
    handle.addEventListener('pointercancel', up);
  };

  /**
   * ⛔⛔ **THE WHEEL OVER THE BAR ZOOMS** — the owner, 2026-11-09, on 0.16.0's release build:
   * *"could you add a mouse scrollwheel zoom in and out as well as the drag to expand that
   * you already have in there"*. Up zooms in and down out, one notch the canvas's Ctrl+wheel
   * step (`ZOOM_STEP`).
   *
   * ⛔⛔ **THE LEFT END HOLDS, WHEREVER THE POINTER IS** — the owner, 2026-11-10: *"if you start
   * … on bar 1 and then you zoom in really far and then zoom back out, that … the left side of
   * the green zoom in bar still stays on bar 1 in the same exact spot"*. The wheel moves the
   * thumb's right end, as dragging that end does: the bar the view starts on never changes,
   * so a notch in and a notch out land where they began. ▶ It first zoomed about the point
   * under the pointer, and from bar 1 the first notch moved the view a third of a bar on.
   * ⚠ Exactly: `zoomAt` about canvas x 0 keeps `scrollTicks` to the bit.
   *
   * ⚠ Sideways travel (a trackpad's `deltaX`, or WebView2's `Shift`+wheel) still scrolls, as it
   * does over the canvas; `Ctrl` changes nothing here, since the wheel already zooms. ⚠ Native
   * and not passive, so the region under it does not scroll too (`useWheel`).
   */
  useWheel(track, (event) => {
    event.preventDefault();
    if (view === undefined || width === 0 || pixelsPerTick <= 0) return;
    const scale = event.deltaMode === 1 ? PIXELS_PER_LINE : event.deltaMode === 2 ? width : 1;
    const sideways =
      event.deltaX !== 0 ? event.deltaX : event.shiftKey && !event.ctrlKey ? event.deltaY : 0;
    if (sideways !== 0) {
      scrollTicksBy((sideways * scale) / pixelsPerTick);
      return;
    }
    if (event.deltaY === 0) return;
    zoomAt(event.deltaY < 0 ? ZOOM_STEP : 1 / ZOOM_STEP, 0);
  });

  /**
   * ⚠ **A press on the bar itself pages towards it**, which is what a scrollbar
   * does everywhere. Jumping the thumb straight to the cursor is the other
   * convention and it is the wrong one here: at a two-hour zoom-out, one stray
   * click would throw the view a quarter of an hour away.
   */
  const onTrackDown = (event: React.PointerEvent<HTMLDivElement>): void => {
    if (event.button !== 0 || width === 0) return;
    const rect = event.currentTarget.getBoundingClientRect();
    const towards = event.clientX - rect.left < at * room ? -1 : 1;
    scrollToTick(scrollTicks + towards * visible);
  };

  const onKeyDown = (event: React.KeyboardEvent<HTMLDivElement>): void => {
    const step = (amount: number): void => {
      event.preventDefault();
      scrollToTick(scrollTicks + amount);
    };
    // ⛔ `Ctrl` (or `Cmd`) with an arrow zooms — right and up in, left and down
    // out — about the view's middle, so what is centred stays centred.
    if (event.ctrlKey || event.metaKey) {
      const zoom = (factor: number): void => {
        event.preventDefault();
        zoomAt(factor, width / 2);
      };
      if (event.key === 'ArrowRight' || event.key === 'ArrowUp') zoom(KEY_ZOOM_STEP);
      else if (event.key === 'ArrowLeft' || event.key === 'ArrowDown') zoom(1 / KEY_ZOOM_STEP);
      return;
    }
    switch (event.key) {
      case 'ArrowLeft':
        step(-visible * ARROW_SHARE);
        break;
      case 'ArrowRight':
        step(visible * ARROW_SHARE);
        break;
      case 'PageUp':
        step(-visible);
        break;
      case 'PageDown':
        step(visible);
        break;
      case 'Home':
        event.preventDefault();
        scrollToStart();
        break;
      case 'End':
        event.preventDefault();
        scrollToEnd();
        break;
      default:
        break;
    }
  };

  // ⚠ **Drawn even with no project**, as an inert bar. A control that appears
  // and disappears with the model is a layout that jumps, and the arrangement's
  // empty state is already a sentence that says why there is nothing here.
  // ⚠ It zooms even when the whole song fits (an end can always be dragged in),
  // so it is inert only with no project at all.
  const enabled = view !== undefined;
  // ⚠ The span it shows, in bars — what a screen reader says beside the value.
  const barOf = (tick: number): number =>
    view === undefined ? 1 : barBeatAt(tick, view.ppq, view.timeSigMap).bar;

  return (
    <div
      ref={track}
      className="wavelyne-arr-scrollbar"
      role="scrollbar"
      tabIndex={0}
      aria-orientation="horizontal"
      aria-controls="wavelyne-arrangement-canvas"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(at * 100)}
      aria-valuetext={t('arrangement.zoomBarValue', {
        from: barOf(scrollTicks),
        to: barOf(scrollTicks + visible),
      })}
      aria-label={t('arrangement.zoomBar')}
      aria-keyshortcuts="ArrowLeft ArrowRight Control+ArrowLeft Control+ArrowRight Home End"
      aria-disabled={!enabled}
      data-hint={t('hints.zoomBar')}
      data-testid="arrangement-scrollbar"
      onPointerDown={onTrackDown}
      onDoubleClick={() => {
        if (enabled) zoomToFit();
      }}
      onKeyDown={onKeyDown}
    >
      {/* ⚠ Across the bar's own scale (`total`), so the runs sit under the thumb that shows
          them; one lane a track. A picture: no pointer, nothing said. */}
      {overview !== null && overview.lanes.length > 0 && (
        <svg
          className="wavelyne-arr-minimap"
          data-testid="arrangement-minimap"
          aria-hidden="true"
          focusable="false"
          viewBox={`0 0 ${String(total)} ${String(overview.lanes.length)}`}
          preserveAspectRatio="none"
        >
          {overview.lanes.flatMap((lane, row) =>
            lane.spans.map(([from, to]) => (
              <rect
                key={`${lane.track}-${String(from)}`}
                x={from}
                y={row}
                width={Math.max(0, to - from)}
                height={1}
                fill={hexOf(lane.color)}
              />
            )),
          )}
        </svg>
      )}
      <div
        className="wavelyne-arr-thumb"
        data-testid="arrangement-scrollbar-thumb"
        style={{ width: `${thumbWidth}px`, transform: `translateX(${at * room}px)` }}
        onPointerDown={onThumbDown}
      >
        {/* ⛔ The two ends, each a zoom handle (TASK-437P). */}
        <span
          className="wavelyne-arr-thumb-end"
          data-end="start"
          data-testid="arrangement-scrollbar-start"
          aria-hidden="true"
          onPointerDown={onEndDown('start')}
        />
        <span
          className="wavelyne-arr-thumb-end"
          data-end="end"
          data-testid="arrangement-scrollbar-end"
          aria-hidden="true"
          onPointerDown={onEndDown('end')}
        />
      </div>
    </div>
  );
}
