/**
 * The hooks behind § F-22's cut.
 *
 * ⚠ **Separate from `Cut.tsx` because a module that exports both components and
 * hooks breaks Fast Refresh** — React cannot tell which exports are components,
 * so it falls back to a full reload on every edit. It is a lint warning rather
 * than an error, and the honest fix is the split rather than an `eslint-disable`.
 *
 * ⛔ This is still **one** implementation of the cut. Everything that cuts in
 * and out — every region, and the Settings modal — calls `useCut` and puts the
 * class on its own element; `Cut.tsx` holds only the theme sweep.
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

/**
 * ⛔ **What kind of move a cut is**, which decides how long it takes.
 *
 * - `moment` — the splash's exit and anything else on `--duration-cut`;
 * - `panel` — a docked region shown and hidden, on the timing table's
 *   `panel.show` / `panel.hide` (`--duration-panel-show` / `-hide`);
 * - `modal` — a dialog, on `modal.open` / `modal.close`.
 *
 * ⚠ The last two are rows of the Freally timing table (`motion.json`), so the
 * interface sound that plays with the move ends as the move does.
 */
export type CutKind = 'moment' | 'panel' | 'modal';

/** The token the exit of each kind runs on — see [[useCut]]'s timer. */
const EXIT_TOKEN: Readonly<Record<CutKind, string>> = {
  moment: '--duration-cut',
  panel: '--duration-panel-hide',
  modal: '--duration-modal-close',
};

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
  /** ⛔ Which move it is, and so which rows of the timing table it runs on. */
  readonly kind: CutKind;
}

/**
 * The cut, applied by the element that is cutting.
 *
 * ⚠ **A hook, not a wrapper** — `Cut.tsx` records why the `<Cut>` wrapper was
 * removed. A region is a flex child whose size comes from a selector on its
 * parent (`.wavelyne-column > .wavelyne-region`), so a div between the two
 * would silently break the layout; each consumer puts the class on its own
 * element instead.
 *
 * ⚠ Keeping the element mounted through the exit is the whole point: React
 * unmounts immediately, so anything that wants an exit animation needs
 * something that outlives it.
 */
export function useCut(show: boolean, kind: CutKind = 'moment'): CutState {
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
    // playing.** A panel hides on `--duration-panel-hide` and a dialog closes on
    // `--duration-modal-close`; unmounting either on `--duration-cut` would cut
    // its exit short, or hold it on screen after it had finished moving — and
    // its sound, which is exactly as long as the move, would outlive it.
    timer.current = setTimeout(() => {
      setLeaving(false);
    }, cutDurationMs(EXIT_TOKEN[kind]));
    return () => {
      clearTimeout(timer.current);
    };
  }, [show, kind]);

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
    panel: kind === 'panel',
    kind,
  };
}
