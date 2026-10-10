/**
 * Speed and reduced motion — the Freally family's pair (TASK-F01, TASK-F02):
 * read from an untrusted document, written onto `<html>`, and honoured by
 * `useReducedMotion` beside the system's setting.
 */

import { act, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { useReducedMotion } from '../components/motion/useCut';

import { applyMotion, reducedMotion, setMotion } from './motion';
import { DEFAULTS, parsePreferences, resetPreferencesForTest, usePreferences } from './preferences';

const html = () => document.documentElement;

beforeEach(() => {
  resetPreferencesForTest();
  applyMotion(DEFAULTS.motion);
});

afterEach(() => {
  applyMotion(DEFAULTS.motion);
});

describe('the stored pair', () => {
  it('defaults to Normal, with the system in charge', () => {
    expect(DEFAULTS.motion).toEqual({ speed: 'normal', reduce: 'followSystem' });
    expect(parsePreferences({}).motion).toEqual(DEFAULTS.motion);
  });

  it('reads both choices', () => {
    expect(parsePreferences({ motion: { speed: 'quick', reduce: 'reduce' } }).motion).toEqual({
      speed: 'quick',
      reduce: 'reduce',
    });
  });

  it('turns rubbish into the family’s pace and the system’s say', () => {
    // ⛔ An unknown speed never invents a pace, and an unknown reduce never
    // takes the system's say away.
    for (const rubbish of [null, 'quick', 7, [], { speed: 'warp', reduce: 'always' }]) {
      expect(parsePreferences({ motion: rubbish }).motion, JSON.stringify(rubbish)).toEqual(
        DEFAULTS.motion,
      );
    }
  });
});

describe('the page wears it', () => {
  it('writes data-motion and data-speed only when they say something', () => {
    applyMotion({ speed: 'quick', reduce: 'reduce' });
    expect(html().dataset.motion).toBe('reduce');
    expect(html().dataset.speed).toBe('quick');
    applyMotion({ speed: 'normal', reduce: 'followSystem' });
    expect(html().hasAttribute('data-motion')).toBe(false);
    expect(html().hasAttribute('data-speed')).toBe(false);
  });

  it('saves the choice and puts it on the page at once', () => {
    setMotion({ speed: 'quick', reduce: 'followSystem' });
    expect(usePreferences.getState().motion).toEqual({ speed: 'quick', reduce: 'followSystem' });
    expect(html().dataset.speed).toBe('quick');
  });
});

describe('reduced motion, the producer’s or the system’s', () => {
  it('is the producer’s Reduce even when the system asks for nothing', () => {
    // `src/test/setup.ts` answers every media query `false`.
    expect(reducedMotion()).toBe(false);
    usePreferences.getState().update({ motion: { speed: 'normal', reduce: 'reduce' } });
    expect(reducedMotion()).toBe(true);
  });

  it('re-renders the hook when the producer changes it', () => {
    const { result } = renderHook(() => useReducedMotion());
    expect(result.current).toBe(false);
    act(() => {
      setMotion({ speed: 'quick', reduce: 'reduce' });
    });
    expect(result.current).toBe(true);
    act(() => {
      setMotion({ speed: 'quick', reduce: 'followSystem' });
    });
    expect(result.current).toBe(false);
  });
});
