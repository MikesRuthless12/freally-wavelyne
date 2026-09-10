/**
 * The hooks behind § F-22's cut.
 *
 * ⚠ **Separate from `Cut.tsx` because a module that exports both components and
 * hooks breaks Fast Refresh** — React cannot tell which exports are components,
 * so it falls back to a full reload on every edit. It is a lint warning rather
 * than an error, and the honest fix is the split rather than an `eslint-disable`.
 *
 * ⛔ This is still **one** implementation of the cut. `Cut.tsx` is a wrapper
 * around `useCut`, and `Region` calls the hook directly because a flex child
 * sized by a selector on its parent cannot take a wrapper div.
 */

import { useEffect, useRef, useState } from 'react';

/**
 * Does this user want less movement?
 *
 * ⚠ Subscribed, not sampled. The setting can change while the application is
 * open — a macOS user toggling *Reduce motion* expects it to take effect now,
 * not at the next launch.
 */
export function useReducedMotion(): boolean {
  const [reduced, setReduced] = useState(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
    return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  });

  useEffect(() => {
    if (typeof window.matchMedia !== 'function') return;
    const query = window.matchMedia('(prefers-reduced-motion: reduce)');
    const onChange = (event: MediaQueryListEvent) => {
      setReduced(event.matches);
    };
    query.addEventListener('change', onChange);
    return () => {
      query.removeEventListener('change', onChange);
    };
  }, []);

  return reduced;
}

/**
 * How long the wipe runs, read from the token so there is one duration.
 *
 * ⚠ Exported because the theme swap has to change `data-theme` at the sweep's
 * **midpoint**, and hard-coding 130 there would be a second copy of a number
 * that lives in `tokens.css` — and one that would silently stop matching under
 * reduced motion, where the token collapses to zero.
 */
export function cutDurationMs(token = '--duration-cut'): number {
  if (typeof window === 'undefined') return 0;
  const value = getComputedStyle(document.documentElement).getPropertyValue(token);
  const match = /^([\d.]+)(ms|s)$/.exec(value.trim());
  if (match === null) return 0;
  return Number(match[1]) * (match[2] === 's' ? 1000 : 1);
}

/** What the cut is doing to an element right now. */
export interface CutState {
  /** Is the element still on screen? `false` once the exit has finished. */
  readonly rendered: boolean;
  /** The class that carries the animation — `wavelyne-cut` or `wavelyne-fade`. */
  readonly className: 'wavelyne-cut' | 'wavelyne-fade';
  /** Which way it is going. */
  readonly direction: 'in' | 'out';
  /** ⛔ Whether it cuts at a panel's speed — see [[useCut]]. */
  readonly panel: boolean;
}

/**
 * The cut, for an element that cannot take a wrapper.
 *
 * ⚠ A region is a flex child whose size comes from a selector on its parent
 * (`.wavelyne-column > .wavelyne-region`). Wrapping it in a `<Cut>` would put a div
 * between the two and silently break the layout, so the hook exists and `<Cut>`
 * is built on it — **one implementation, two shapes**, rather than two
 * implementations.
 *
 * ⚠ Keeping the element mounted through the exit is the whole point: React
 * unmounts immediately, so anything that wants an exit animation needs
 * something that outlives it.
 */
export function useCut(show: boolean, panel = false): CutState {
  const reduced = useReducedMotion();
  const [leaving, setLeaving] = useState(false);
  const everShown = useRef(show);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);

  useEffect(() => {
    clearTimeout(timer.current);
    if (show) {
      everShown.current = true;
      setLeaving(false);
      return;
    }
    // ⚠ Nothing to animate out of if it was never in. Without this an element
    // that starts hidden mounts, plays an exit, and unmounts — on every launch.
    if (!everShown.current) return;
    setLeaving(true);
    // ⚠ Read from the token rather than hard-coding 260: under reduced motion
    // `tokens.css` collapses it to 0 and the exit becomes immediate, which is
    // the floor working as intended.
    // ⛔ **The timer has to match the animation the element is actually
    // playing.** A panel cuts on `--duration-panel`; unmounting it on
    // `--duration-cut` would hold it on screen for 150 ms after it had finished
    // moving, which is the *"hide and show faster"* the owner asked about still
    // being slow for a reason nothing on screen explains.
    timer.current = setTimeout(
      () => {
        setLeaving(false);
      },
      cutDurationMs(panel ? '--duration-panel' : '--duration-cut'),
    );
    return () => {
      clearTimeout(timer.current);
    };
  }, [show, panel]);

  return {
    // ⛔ **Entry is synchronous.** An earlier version held `rendered` in state
    // and turned it on from an effect, so the element appeared one render
    // *after* `show` — and every effect that reached for it in that first commit
    // found nothing. The Settings modal's focus trap was exactly that bug: it
    // focused its first control before the dialog existed, so `Esc` went to
    // whatever was focused before and the modal could not be closed from the
    // keyboard at all. Found by `settings.spec.ts`.
    rendered: show || leaving,
    // ⛔ Two class names, never one with a conditional suffix. § F-22: reduced
    // motion is a different path, and `motion.css` has no reduced variant of
    // `.wavelyne-cut` — so the mask layer cannot be mounted-but-not-animated.
    className: reduced ? 'wavelyne-fade' : 'wavelyne-cut',
    direction: show ? 'in' : 'out',
    /**
     * ⛔ **Whether this is a panel's cut** — a workaday toggle rather than a
     * moment. ⚠ Carried out so the element can wear `data-panel-cut`, which is
     * what `motion.css` shortens; a selector there listing which classes are
     * panels would be a second place to keep the answer.
     */
    panel,
  };
}
