/**
 * The theme store.
 *
 * Three states, not two: `system` is a real choice and it is the default.
 * `tokens.css` resolves `system` by leaving `data-theme` off the root element
 * entirely, which is what lets `@media (prefers-color-scheme: light)
 * :root:not([data-theme])` win — so the attribute's *absence* is meaningful and
 * writing `data-theme="system"` would silently break the light theme.
 *
 * ⚠ **There is deliberately no `resolveTheme()` and no `ResolvedTheme`.** A
 * function answering "is `system` light or dark right now?" would be a *second*
 * answer to a question `tokens.css` already owns through
 * `:root:not([data-theme])`, and Build Philosophy §5 is that where two pieces of
 * code can answer the same question, they eventually disagree. Nothing needs
 * the resolved value: the toggle shows the *choice*, and every colour comes
 * from the cascade.
 *
 * ## ⚠ The swap rides the cut
 *
 * § F-22: the theme swap is one of the three things the cut is for. The
 * attribute changes at the **midpoint** of the sweep, behind the blade, which
 * is what makes the change look caused by the cut rather than coincident with
 * it. ⛔ Under `prefers-reduced-motion` there is no sweep at all — the theme
 * changes immediately and `CutSweep` renders nothing.
 */

import { create } from 'zustand';

import { cutDurationMs } from '../components/motion/useCut';

import { usePreferences, whenPreferencesArrive } from './preferences';

/** What the user chose, which is not the same as what they are looking at. */
export type ThemeChoice = 'system' | 'light' | 'dark';

/** Every choice, in the order the toggle cycles them and Settings lists them. */
export const THEME_CHOICES: readonly ThemeChoice[] = ['system', 'dark', 'light'];

/**
 * Writes the choice to `<html>`.
 *
 * ⛔ `system` **removes** the attribute. It does not set it to `"system"` — see
 * the module comment; the CSS keys off `:root:not([data-theme])`.
 */
export function applyTheme(choice: ThemeChoice): void {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  if (choice === 'system') {
    root.removeAttribute('data-theme');
  } else {
    root.setAttribute('data-theme', choice);
  }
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
