/**
 * The theme store.
 *
 * Three choices, not two: `system` is a real choice and it is the default.
 *
 * ⛔⛔ **The page wears two themes, and only by the attribute** — the Freally UI
 * kit's rule (owner, 2026-10-06: light and dark on Freally green, *"just like
 * Flipcopy"*): dark is `:root` / `:root[data-theme='dark']`, light is
 * `:root[data-theme='light']`, and there is no colour-scheme media query in
 * any stylesheet. So `system` is resolved HERE — what the OS prefers, now —
 * and written as `light` or `dark`, and followed while it stays the choice.
 * ⚠ The *choice* is still what is stored and what Settings shows; the
 * resolved theme is only what `<html>` wears.
 *
 * ## ⚠ The swap rides the cut
 *
 * § F-22: the theme swap is one of the three things the cut is for. The
 * attribute changes at the **midpoint** of the sweep, behind the blade, which
 * is what makes the change look caused by the cut rather than coincident with
 * it. ⛔ Under `prefers-reduced-motion` there is no sweep at all — the theme
 * changes immediately and `CutSweep` renders nothing.
 */

import { useSyncExternalStore } from 'react';
import { create } from 'zustand';

import { cutDurationMs } from '../components/motion/useCut';

import { usePreferences, whenPreferencesArrive } from './preferences';

/** What the user chose, which is not the same as what they are looking at. */
export type ThemeChoice = 'system' | 'light' | 'dark';

/** Every choice, in the order the toggle cycles them and Settings lists them. */
export const THEME_CHOICES: readonly ThemeChoice[] = ['system', 'dark', 'light'];

/** What the operating system prefers, now. */
const PREFERS_LIGHT = '(prefers-color-scheme: light)';

/** The theme `choice` is worn as: `system` resolved against the OS. */
export function resolveTheme(choice: ThemeChoice): 'light' | 'dark' {
  if (choice !== 'system') return choice;
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return 'dark';
  return window.matchMedia(PREFERS_LIGHT).matches ? 'light' : 'dark';
}

/** Undoes the OS subscription `system` holds, or nothing. */
let followingSystem: (() => void) | null = null;

/**
 * Writes the choice to `<html>`, as the theme it is worn as.
 *
 * ⛔ **At once, never as a fade.** The kit holds every transition off while
 * `html[data-theme-switching]` is set, for the two frames a switch lands in,
 * so nothing eases from the old theme's colours into the new.
 *
 * ⛔ `system` follows the OS for as long as it is the choice: a producer who
 * lets the machine decide gets the machine's decision when it changes.
 */
export function applyTheme(choice: ThemeChoice): void {
  if (typeof document === 'undefined') return;
  followingSystem?.();
  followingSystem = null;
  wear(resolveTheme(choice));
  if (choice === 'system' && typeof window.matchMedia === 'function') {
    const query = window.matchMedia(PREFERS_LIGHT);
    const follow = () => {
      wear(query.matches ? 'light' : 'dark');
    };
    query.addEventListener('change', follow);
    followingSystem = () => {
      query.removeEventListener('change', follow);
    };
  }
}

/** Puts `theme` on `<html>`, holding transitions off for the frames it lands in. */
function wear(theme: 'light' | 'dark'): void {
  const root = document.documentElement;
  if (root.getAttribute('data-theme') === theme) return;
  root.setAttribute('data-theme-switching', '');
  root.setAttribute('data-theme', theme);
  requestAnimationFrame(() =>
    requestAnimationFrame(() => {
      root.removeAttribute('data-theme-switching');
    }),
  );
}

/** The theme `<html>` wears now, as `wear` put it there — the canvas's read. */
export function wornTheme(): 'light' | 'dark' {
  return document.documentElement.dataset.theme === 'light' ? 'light' : 'dark';
}

/** Tells `changed` whenever `<html>` changes theme; answers the way to stop. */
function onWornTheme(changed: () => void): () => void {
  const watch = new MutationObserver(changed);
  watch.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  return () => {
    watch.disconnect();
  };
}

/**
 * ⛔ **The theme `<html>` wears, followed** — for what paints its own colours and must be painted
 * again in the other theme (the stage's scene, the sheets' pages). ⚠ The worn theme, never the
 * choice: `system` is already resolved on the attribute. Dark with no document.
 */
export function useWornTheme(): 'light' | 'dark' {
  return useSyncExternalStore(onWornTheme, wornTheme, () => 'dark');
}

/**
 * ⛔ **A theme another window chose reaches this one's `<html>`** — CRS4,
 * 2026-09-24. The theme is applied where it is chosen, so a store re-read from
 * disk on focus would otherwise hold the new theme and draw the old one.
 */
whenPreferencesArrive((next, before) => {
  if (next.theme !== before.theme) applyTheme(next.theme);
});

interface SwapState {
  /** Non-null while a sweep is on screen, so `App` knows to render one. */
  readonly sweeping: 'in' | null;
}

const useSwap = create<SwapState & { readonly setSweeping: (value: 'in' | null) => void }>(
  (set) => ({
    sweeping: null,
    setSweeping: (sweeping) => {
      set({ sweeping });
    },
  }),
);

/** Is a theme sweep on screen right now? */
export function useThemeSweep(): 'in' | null {
  return useSwap((state) => state.sweeping);
}

/** The user's choice. */
export function useThemeChoice(): ThemeChoice {
  return usePreferences((state) => state.theme);
}

let swapTimers: ReturnType<typeof setTimeout>[] = [];

/**
 * Sets the choice, persists it, and runs the cut over the change.
 *
 * ⚠ Persisted **immediately**, not at the end of the sweep. A user who quits
 * during the 260 ms would otherwise keep the old theme, and the store is what
 * the rest of the application reads.
 */
export function setThemeChoice(choice: ThemeChoice): void {
  const { theme, update } = usePreferences.getState();
  if (choice === theme) return;
  update({ theme: choice });

  for (const timer of swapTimers) clearTimeout(timer);
  swapTimers = [];

  const duration = cutDurationMs();
  // ⛔ Zero under reduced motion — `tokens.css` collapses every duration token
  // — so this becomes an immediate swap with no sweep, which is the different
  // path rather than a fast one.
  if (duration === 0) {
    applyTheme(choice);
    return;
  }

  useSwap.getState().setSweeping('in');
  swapTimers.push(
    setTimeout(() => {
      applyTheme(choice);
    }, duration / 2),
    setTimeout(() => {
      useSwap.getState().setSweeping(null);
    }, duration),
  );
}

/**
 * ⚠ Clears any sweep in flight. For the tests, which otherwise leak a timer
 * that fires after the DOM they were writing to has gone.
 */
export function resetThemeForTest(): void {
  for (const timer of swapTimers) clearTimeout(timer);
  swapTimers = [];
  useSwap.setState({ sweeping: null });
}
