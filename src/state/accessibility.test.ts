/**
 * ⛔⛔ **Settings ▸ Accessibility, applied** (TASK-1343, the owner 2026-12-04: *"REALLY GOOD"
 * accessibility … for the blind, color blind, etc."*). The choices are stored with the
 * preferences, shape-checked when read, and written onto `<html>` through the Freally UI kit's
 * own `applyAccessibility` (`src/ui-kit/a11y.js`), which its stylesheet reads: the colour-vision
 * palette, high contrast, the text size as the page's zoom, and reduced motion, which Wavelyne
 * keeps in its existing *Reduce motion* choice.
 */

import { afterEach, describe, expect, it } from 'vitest';

import { applyAccessibilityPrefs, resolvedAccessibility } from './accessibility';
import { DEFAULTS, parsePreferences } from './preferences';

const html = () => document.documentElement;
const never = () => ({ matches: false });

afterEach(() => {
  applyAccessibilityPrefs(DEFAULTS.accessibility, DEFAULTS.motion, never);
});

describe('the stored choices', () => {
  it('default to following the system, no remap, 100 %', () => {
    expect(DEFAULTS.accessibility).toEqual({
      colorVision: 'none',
      contrast: 'system',
      textScale: 1,
    });
    expect(parsePreferences({}).accessibility).toEqual(DEFAULTS.accessibility);
  });

  it('read each field against its list, never a value nobody designed', () => {
    const read = parsePreferences({
      accessibility: { colorVision: 'red-green', contrast: 'high', textScale: 1.5 },
    }).accessibility;
    expect(read).toEqual({ colorVision: 'red-green', contrast: 'high', textScale: 1.5 });
    const odd = parsePreferences({
      accessibility: { colorVision: 'ultraviolet', contrast: 'max', textScale: 7 },
    }).accessibility;
    expect(odd).toEqual(DEFAULTS.accessibility);
    expect(parsePreferences({ accessibility: 'yes' }).accessibility).toEqual(
      DEFAULTS.accessibility,
    );
  });
});

describe('on the page', () => {
  it('⛔ writes the palette, the contrast and the text size onto <html>', () => {
    applyAccessibilityPrefs(
      { colorVision: 'blue-yellow', contrast: 'high', textScale: 1.25 },
      DEFAULTS.motion,
      never,
    );
    expect(html().dataset.colorVision).toBe('blue-yellow');
    expect(html().dataset.contrast).toBe('high');
    expect(html().style.zoom).toBe('1.25');
  });

  it('takes it all back off for the defaults', () => {
    applyAccessibilityPrefs(
      { colorVision: 'mono', contrast: 'high', textScale: 2 },
      DEFAULTS.motion,
      never,
    );
    applyAccessibilityPrefs(DEFAULTS.accessibility, DEFAULTS.motion, never);
    expect(html().dataset.colorVision).toBeUndefined();
    expect(html().dataset.contrast).toBe('normal');
    expect(html().style.zoom).toBe('');
  });

  it('⛔ "system" follows the operating system: increased contrast or forced colours', () => {
    const more = (query: string) => ({ matches: query === '(prefers-contrast: more)' });
    expect(resolvedAccessibility(DEFAULTS.accessibility, DEFAULTS.motion, more).highContrast).toBe(
      true,
    );
    expect(
      resolvedAccessibility(
        { ...DEFAULTS.accessibility, contrast: 'normal' },
        DEFAULTS.motion,
        more,
      ).highContrast,
    ).toBe(false);
  });

  it("⛔ reduced motion is Wavelyne's own choice, and the system's", () => {
    expect(
      resolvedAccessibility(DEFAULTS.accessibility, { reduce: 'reduce' }, never).reduceMotion,
    ).toBe(true);
    const system = (query: string) => ({ matches: query === '(prefers-reduced-motion: reduce)' });
    expect(
      resolvedAccessibility(DEFAULTS.accessibility, DEFAULTS.motion, system).reduceMotion,
    ).toBe(true);
    expect(resolvedAccessibility(DEFAULTS.accessibility, DEFAULTS.motion, never).reduceMotion).toBe(
      false,
    );
  });
});
