/**
 * ⛔⛔ **Settings ▸ Accessibility, on the page** (TASK-1343, the owner 2026-12-04: *"REALLY GOOD"
 * accessibility … for the blind, color blind, etc."*; the global rule *Accessibility, really
 * good*).
 *
 * ▶ The work is the Freally UI kit's (`src/ui-kit/a11y.js` and `a11y.css`, cut once for the whole
 * fleet, synced, never edited here): this turns Wavelyne's preferences into the kit's settings and
 * hands them to its `resolveAccessibility` and `applyAccessibility`. Those write
 * `data-color-vision`, `data-contrast` and `data-reduce-motion` onto `<html>` and the text size as
 * the page's zoom (100–200 %), and the kit's stylesheet repaints every meaning-carrying colour for
 * the chosen palette, high contrast, and Windows' own high-contrast mode.
 *
 * ⚠ **Reduce motion is Wavelyne's own choice** (`MotionPrefs`, Settings ▸ Appearance, its
 * `data-motion`), carried into the kit's `reduceMotion` so the two never disagree.
 */

import {
  applyAccessibility,
  resolveAccessibility,
  watchSystemAccessibility,
} from '../ui-kit/a11y.js';
import type { ResolvedAccessibility } from '../ui-kit/a11y.js';

import {
  usePreferences,
  whenPreferencesArrive,
  type AccessibilityPrefs,
  type MotionPrefs,
} from './preferences';

type Media = (query: string) => { matches: boolean };

const systemMedia: Media | undefined =
  typeof window !== 'undefined' && typeof window.matchMedia === 'function'
    ? (query) => window.matchMedia(query)
    : undefined;

/** The choices made concrete for this moment: the system asked where they say *system*. */
export function resolvedAccessibility(
  prefs: AccessibilityPrefs,
  motion: MotionPrefs,
  media: Media | undefined = systemMedia,
): ResolvedAccessibility {
  return resolveAccessibility(
    {
      colorVision: prefs.colorVision,
      contrast: prefs.contrast,
      reduceMotion: motion.reduce === 'reduce' ? 'on' : 'system',
      textScale: prefs.textScale,
    },
    media,
  );
}

/** Writes the choices onto `<html>`. */
export function applyAccessibilityPrefs(
  prefs: AccessibilityPrefs,
  motion: MotionPrefs,
  media: Media | undefined = systemMedia,
): void {
  if (typeof document === 'undefined') return;
  applyAccessibility(resolvedAccessibility(prefs, motion, media));
}

/** What is in effect, applied again: a stored change, or the system's own setting moving. */
function reapply(): void {
  const { accessibility, motion } = usePreferences.getState();
  applyAccessibilityPrefs(accessibility, motion);
}

/**
 * ⛔ **A choice made in another window reaches this one** (the theme's rule, CRS4): a detached
 * panel re-reads the stored preferences on focus.
 */
whenPreferencesArrive((next, before) => {
  if (next.accessibility !== before.accessibility || next.motion.reduce !== before.motion.reduce) {
    applyAccessibilityPrefs(next.accessibility, next.motion);
  }
});

/** ⛔ *System* follows the operating system live: its contrast and motion settings. */
export function watchAccessibility(): () => void {
  return watchSystemAccessibility(reapply);
}
