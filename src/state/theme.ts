/**
 * The theme store.
 *
 * Three states, not two: `system` is a real choice and it is the default.
 * `tokens.css` resolves `system` by leaving `data-theme` off the root element
 * entirely, which is what lets `@media (prefers-color-scheme: light)
 * :root:not([data-theme])` win — so the attribute's *absence* is meaningful and
 * writing `data-theme="system"` would silently break the light theme.
 *
 * ⚠ Persistence belongs to Settings and arrives in Phase 1. This store is the
 * in-memory truth until then.
 */

import { create } from 'zustand';

/** What the user chose, which is not the same as what they are looking at. */
export type ThemeChoice = 'system' | 'light' | 'dark';

/** What is actually on screen. */
export type ResolvedTheme = 'light' | 'dark';

interface ThemeState {
  /** The user's choice. */
  choice: ThemeChoice;
  /** Sets the choice and writes it to the document. */
  setChoice: (choice: ThemeChoice) => void;
  /** Cycles system → dark → light → system, for the toggle button. */
  cycle: () => void;
}

/** Whether the OS is asking for light. Safe to call with no `matchMedia`. */
export function systemPrefersLight(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(prefers-color-scheme: light)').matches;
}

/** What a choice actually looks like right now. */
export function resolveTheme(choice: ThemeChoice): ResolvedTheme {
  if (choice === 'system') return systemPrefersLight() ? 'light' : 'dark';
  return choice;
}

/**
 * Writes the choice to `<html>`.
 *
 * ⛔ `system` removes the attribute. It does not set it to `"system"` — see the
 * module comment; the CSS keys off `:root:not([data-theme])`.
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

const NEXT: Record<ThemeChoice, ThemeChoice> = {
  system: 'dark',
  dark: 'light',
  light: 'system',
};

export const useTheme = create<ThemeState>((set, get) => ({
  choice: 'system',
  setChoice: (choice) => {
    applyTheme(choice);
    set({ choice });
  },
  cycle: () => {
    get().setChoice(NEXT[get().choice]);
  },
}));
