/**
 * Speed and reduced motion on the page — the Freally family's pair, ported
 * from Freally Flipcopy (`src/lib/motion.ts` and `lib/prefs.ts`; roadmap
 * TASK-F01 and TASK-F02).
 *
 * ▶ Owner, 2026-10-06, for every Freally app: *"when you click the 'Reduce'
 * button … it actually straightens the titlebar label so that it is flat,
 * instead of kind of tilted"*, and *"when you press the 'Quick' button … it
 * actually goes quicker instead of the same pace as normal does for the
 * rotations"*.
 *
 * ## ⛔ Two attributes, written only when they say something
 *
 * - `html[data-motion='reduce']` — the producer's *Reduce*. The stylesheets
 *   carry the same rules for it as for the system's `prefers-reduced-motion`
 *   (`motion.reduced.test.ts` holds the two blocks equal), so either one stops
 *   every animation.
 * - `html[data-speed='quick']` — *Quick*. No stylesheet reads it since the
 *   titlebar's turn stood still (TASK-679O, 2026-11-22); what Quick speeds is
 *   said in script (the stage's camera, the sheets' page turn), and only
 *   outside reduced motion: ⛔ reduce wins over both speeds.
 *
 * ⚠ *Follow the system* writes nothing: the system's query is honoured by the
 * stylesheets themselves, and by `useReducedMotion` in script.
 *
 * ## ⛔ One home for "the producer's Reduce or the system's"
 *
 * The query string, the `chosen || system` rule, the hook and the non-hook all
 * live here, so the answer a component renders from and the answer a press or a
 * sound reads at the moment it happens cannot disagree. `useCut.ts` re-exports
 * the hook, so the cut's consumers keep importing it from beside the cut.
 */

import { useSyncExternalStore } from 'react';

import { FRAMES_PER_SECOND, setFrameCap } from '../lib/frameClock';
import {
  usePreferences,
  whenPreferencesArrive,
  type FrameRate,
  type MotionPrefs,
} from './preferences';

/** The system's reduced-motion query. */
const SYSTEM_REDUCE = '(prefers-reduced-motion: reduce)';

/** Does the operating system ask for less movement, now? */
export function systemReducesMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia(SYSTEM_REDUCE).matches;
}

/**
 * ⛔ **One `change` listener on the system's query, however many hooks are
 * mounted.** Every meter and every cut asks; a listener and a re-render
 * subscription per mounted hook was a few hundred of each on a large session.
 * ⚠ The query is opened by the first subscriber and closed by the last, so a
 * test that swaps `window.matchMedia` between renders is read afresh.
 */
const systemListeners = new Set<() => void>();
let systemQuery: MediaQueryList | null = null;

function systemChanged(): void {
  for (const listener of systemListeners) listener();
}

function subscribeSystem(listener: () => void): () => void {
  systemListeners.add(listener);
  const canAsk = typeof window !== 'undefined' && typeof window.matchMedia === 'function';
  if (systemQuery === null && canAsk) {
    systemQuery = window.matchMedia(SYSTEM_REDUCE);
    systemQuery.addEventListener('change', systemChanged);
  }
  return () => {
    systemListeners.delete(listener);
    if (systemListeners.size > 0 || systemQuery === null) return;
    systemQuery.removeEventListener('change', systemChanged);
    systemQuery = null;
  };
}

/**
 * The system's answer as a snapshot.
 *
 * ⚠ **The open query's `matches` while anything is subscribed**, not a fresh
 * `matchMedia` call: a meter re-renders every frame, and a new
 * `MediaQueryList` per meter per frame is the cost the shared listener exists
 * to avoid. A live query's `matches` is kept current by the browser.
 */
function systemSnapshot(): boolean {
  return systemQuery === null ? systemReducesMotion() : systemQuery.matches;
}

/**
 * Does this user want less movement — by their own *Reduce* in Settings ▸
 * Appearance, or by the system's setting?
 *
 * ⚠ Subscribed, not sampled. The setting can change while the application is
 * open — a macOS user toggling *Reduce motion* expects it to take effect now,
 * not at the next launch. ⛔ And the producer's own switch is the Freally
 * family's (TASK-F01): it adds to the system's, it never overrides a system
 * that asks for less.
 */
export function useReducedMotion(): boolean {
  const chosen = usePreferences((state) => state.motion.reduce === 'reduce');
  const system = useSyncExternalStore(subscribeSystem, systemSnapshot, () => false);
  return chosen || system;
}

/**
 * Reduced motion, the producer's or the system's — the one check outside
 * React, for what happens at a moment rather than what is drawn: a key's press,
 * an interface sound. ⚠ Inside a component's render use `useReducedMotion`,
 * which re-renders when either changes. ⚠ It asks the system afresh: it runs
 * once per press or sound, not once per frame, so it needs no shared query.
 */
export function reducedMotion(): boolean {
  return usePreferences.getState().motion.reduce === 'reduce' || systemReducesMotion();
}

/** Writes the pair onto `<html>`. */
export function applyMotion(motion: MotionPrefs): void {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  if (motion.reduce === 'reduce') root.dataset.motion = 'reduce';
  else delete root.dataset.motion;
  if (motion.speed === 'quick') root.dataset.speed = 'quick';
  else delete root.dataset.speed;
}

/**
 * ⛔⛔ **Puts the frame rate on the page** — TASK-679D: the page's one frame clock
 * (`lib/frameClock.ts`) is capped at sixty or follows the display, and `<html>`
 * says which (`data-frames`). (It was read by the titlebar's turn, which stands still since
 * TASK-679O.)
 */
export function applyFrameRate(rate: FrameRate): void {
  setFrameCap(rate === 'display' ? null : FRAMES_PER_SECOND);
  if (typeof document === 'undefined') return;
  document.documentElement.dataset.frames = rate;
}

/**
 * ⛔ **A choice made in another window reaches this one** — the theme's rule
 * (CRS4, 2026-09-24): a detached panel re-reads the stored preferences on
 * focus, and would otherwise hold the new pair and draw the old one.
 */
whenPreferencesArrive((next, before) => {
  // ⚠ By field: a re-read document is a fresh object every time.
  if (next.motion.speed !== before.motion.speed || next.motion.reduce !== before.motion.reduce) {
    applyMotion(next.motion);
  }
  if (next.frameRate !== before.frameRate) applyFrameRate(next.frameRate);
});

/** Sets the producer's choice, persists it, and puts it on the page at once. */
export function setMotion(motion: MotionPrefs): void {
  usePreferences.getState().update({ motion });
  applyMotion(motion);
}

/** ⛔ TASK-679D: sets the frame rate, persists it, and puts it on the page at once. */
export function setFrameRate(frameRate: FrameRate): void {
  usePreferences.getState().update({ frameRate });
  applyFrameRate(frameRate);
}

/** ⛔ TASK-679D: the frame rate chosen, for a component that draws by it. */
export function useFrameRate(): FrameRate {
  return usePreferences((state) => state.frameRate);
}
