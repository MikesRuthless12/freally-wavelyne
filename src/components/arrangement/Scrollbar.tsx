/**
 * The arrangement's horizontal scrollbar.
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

import {
  contentEndTick,
  scrollToEnd,
  scrollToStart,
  scrollToTick,
  setGestureInFlight,
  useArrangement,
} from '../../state/arrangement';

/**
 * The narrowest the thumb is allowed to draw, in pixels.
 *
 * ⚠ § F-35's floor. A two-hour project at full zoom would otherwise give a thumb
 * a fraction of a pixel wide — proportionally honest and impossible to grab.
 */
const MIN_THUMB = 24;

/** How much of a screen one arrow press moves. */
const ARROW_SHARE = 0.1;

export function Scrollbar() {
  const { t } = useTranslation();
  const view = useArrangement((state) => state.view);
  const scrollTicks = useArrangement((state) => state.scrollTicks);
  const pixelsPerTick = useArrangement((state) => state.pixelsPerTick);
  const track = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);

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
  const enabled = view !== undefined && travel > 0;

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
      aria-label={t('arrangement.scrollbar')}
      aria-disabled={!enabled}
      data-hint={t('hints.scrollbar')}
      data-testid="arrangement-scrollbar"
      onPointerDown={onTrackDown}
      onKeyDown={onKeyDown}
    >
      <div
        className="wavelyne-arr-thumb"
        data-testid="arrangement-scrollbar-thumb"
        style={{ width: `${thumbWidth}px`, transform: `translateX(${at * room}px)` }}
        onPointerDown={onThumbDown}
      />
    </div>
  );
}
