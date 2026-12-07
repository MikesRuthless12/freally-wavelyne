/**
 * ⛔⛔ **THE ARRANGEMENT'S VERTICAL SCROLLBAR — THE TRACKS** — M3's closeout
 * (2026-10-31), the twin of `Scrollbar`.
 *
 * ▶ The arrangement used to grow to every track and the region around it
 * scrolled it natively, with a scrollbar at its edge. Holding it to its region
 * took that away — rightly: the toolbar and the ruler scrolled off with it —
 * and left the wheel over the timeline as the only way to a track below the
 * fold. This gives the drag back, through the arrangement's ONE vertical
 * position (`scrollY`), which the headers and the canvas both read.
 *
 * ⚠ **Mirrors `Scrollbar` rather than sharing it**: the same thumb floor, the
 * same pointer capture, the same paging press and the same keys, about pixels
 * of track rather than ticks of song. ⚠ **Drawn only when the tracks overflow**
 * — there is no length to find out about when every track is on screen, and a
 * dead bar beside them would be a column of nothing.
 *
 * @param total how tall every track is together, in pixels
 * @param viewport how tall the tracks' viewport is — the header column, measured
 */

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import { scrollTracksTo, useArrangement } from '../../state/arrangement';

/** The shortest the thumb draws — § F-35's floor, as `Scrollbar`'s. */
const MIN_THUMB = 24;

/** How much of a screen one arrow press moves, as `Scrollbar`'s. */
const ARROW_SHARE = 0.1;

export function TrackScrollbar({ total, viewport }: { total: number; viewport: number }) {
  const { t } = useTranslation();
  const scrollY = useArrangement((state) => state.scrollY);
  const travel = Math.max(0, total - viewport);

  // ⚠ **A view left past the end is brought back.** Tracks removed, or the
  // region made taller, shrink the travel under a position that was fine — and
  // with nothing left to scroll the bar is gone, so nothing could fix it.
  useEffect(() => {
    if (viewport > 0 && scrollY > travel) scrollTracksTo(travel, travel);
  }, [scrollY, travel, viewport]);

  if (viewport <= 0 || travel === 0) return null;

  const thumbHeight = Math.min(viewport, Math.max(MIN_THUMB, (viewport / total) * viewport));
  const room = Math.max(0, viewport - thumbHeight);
  const at = Math.min(1, scrollY / travel);

  /** Puts the tracks at a fraction of the way down. */
  const goTo = (fraction: number): void => {
    scrollTracksTo(Math.max(0, Math.min(1, fraction)) * travel, travel);
  };

  /** ⛔ The drag, with capture — see `Scrollbar`'s `onThumbDown`. */
  const onThumbDown = (event: React.PointerEvent<HTMLDivElement>): void => {
    if (event.button !== 0 || room === 0) return;
    event.stopPropagation();
    const thumb = event.currentTarget;
    const fromY = event.clientY;
    const fromAt = at;
    thumb.setPointerCapture(event.pointerId);

    const move = (moved: PointerEvent): void => {
      goTo(fromAt + (moved.clientY - fromY) / room);
    };
    const up = (): void => {
      thumb.removeEventListener('pointermove', move);
      thumb.removeEventListener('pointerup', up);
      thumb.removeEventListener('pointercancel', up);
    };
    thumb.addEventListener('pointermove', move);
    thumb.addEventListener('pointerup', up);
    thumb.addEventListener('pointercancel', up);
  };

  /** ⚠ A press on the bar pages towards it, as `Scrollbar`'s does. */
  const onTrackDown = (event: React.PointerEvent<HTMLDivElement>): void => {
    if (event.button !== 0) return;
    const rect = event.currentTarget.getBoundingClientRect();
    const towards = event.clientY - rect.top < at * room ? -1 : 1;
    scrollTracksTo(scrollY + towards * viewport, travel);
  };

  const onKeyDown = (event: React.KeyboardEvent<HTMLDivElement>): void => {
    const to = (y: number): void => {
      event.preventDefault();
      scrollTracksTo(y, travel);
    };
    switch (event.key) {
      case 'ArrowUp':
        to(scrollY - viewport * ARROW_SHARE);
        break;
      case 'ArrowDown':
        to(scrollY + viewport * ARROW_SHARE);
        break;
      case 'PageUp':
        to(scrollY - viewport);
        break;
      case 'PageDown':
        to(scrollY + viewport);
        break;
      case 'Home':
        to(0);
        break;
      case 'End':
        to(travel);
        break;
      default:
        break;
    }
  };

  return (
    <div
      className="wavelyne-arr-scrollbar wavelyne-arr-vscrollbar"
      role="scrollbar"
      tabIndex={0}
      aria-orientation="vertical"
      aria-controls="wavelyne-arrangement-canvas"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(at * 100)}
      aria-label={t('arrangement.scrollbarTracks')}
      data-hint={t('hints.scrollbarTracks')}
      data-testid="arrangement-vscrollbar"
      onPointerDown={onTrackDown}
      onKeyDown={onKeyDown}
    >
      <div
        className="wavelyne-arr-thumb"
        data-testid="arrangement-vscrollbar-thumb"
        style={{ height: `${thumbHeight}px`, transform: `translateY(${at * room}px)` }}
        onPointerDown={onThumbDown}
      />
    </div>
  );
}
