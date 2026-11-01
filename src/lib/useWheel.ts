/**
 * ⛔⛔ **A WHEEL A SURFACE TAKES, AND THE PAGE NEVER SEES** — M3's closeout
 * (2026-10-31).
 *
 * ▶ React attaches its `wheel` listener PASSIVELY, so a `preventDefault` in an
 * `onWheel` prop is ignored: the timeline moved its tracks 240 px a notch and
 * the region under it scrolled too, the ruler and the toolbar with it. The
 * knobs found the same first (`controls/gesture.tsx`).
 *
 * ⚠ So the listener is native and `{ passive: false }`, bound ONCE per element
 * and calling this render's handler through a ref — a surface that re-renders
 * on every notch would otherwise tear it down and add it again each time.
 * ⚠ The handler still has to call `preventDefault` itself: only it knows which
 * wheels it takes.
 *
 * @param target the element the wheel is over
 * @param onWheel this render's handler
 * @param mounted whether `target` is on screen — a component that returns
 *   early has no element yet, and this binds when one appears
 */

import { useEffect, useRef, type RefObject } from 'react';

export function useWheel<T extends HTMLElement>(
  target: RefObject<T | null>,
  onWheel: (event: WheelEvent) => void,
  mounted = true,
): void {
  const latest = useRef(onWheel);
  useEffect(() => {
    latest.current = onWheel;
  });
  useEffect(() => {
    const element = target.current;
    if (!mounted || element === null) return undefined;
    const listener = (event: WheelEvent): void => {
      latest.current(event);
    };
    element.addEventListener('wheel', listener, { passive: false });
    return () => {
      element.removeEventListener('wheel', listener);
    };
  }, [target, mounted]);
}
