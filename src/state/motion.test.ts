/**
 * Reduced motion (TASK-F02): read from an untrusted document, written onto
 * `<html>`, and honoured by `useReducedMotion` beside the system's setting.
 * ⛔ Its pair, *Speed*, is gone (TASK-1344, the owner 2026-12-04): an older
 * file's speed is read past and never written back.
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

describe('the stored choice', () => {
  it('defaults to the system in charge', () => {
    expect(DEFAULTS.motion).toEqual({ reduce: 'followSystem' });
    expect(parsePreferences({}).motion).toEqual(DEFAULTS.motion);
  });

  it('⛔ reads Reduce, and reads past an older file’s speed without keeping it', () => {
    const read = parsePreferences({ motion: { speed: 'quick', reduce: 'reduce' } });
    expect(read.motion).toEqual({ reduce: 'reduce' });
    // ⛔ And never writes it back: what is saved is what was read.
    expect(JSON.stringify(read)).not.toMatch(/"speed"/);
  });

  it('turns rubbish into the system’s say', () => {
    // ⛔ An unknown reduce never takes the system's say away.
    for (const rubbish of [null, 'quick', 7, [], { speed: 'warp', reduce: 'always' }]) {
      expect(parsePreferences({ motion: rubbish }).motion, JSON.stringify(rubbish)).toEqual(
        DEFAULTS.motion,
      );
    }
  });
});

describe('the page wears it', () => {
  it('writes data-motion only when it says something, and never a speed', () => {
    applyMotion({ reduce: 'reduce' });
    expect(html().dataset.motion).toBe('reduce');
    applyMotion({ reduce: 'followSystem' });
    expect(html().hasAttribute('data-motion')).toBe(false);
    expect(html().hasAttribute('data-speed')).toBe(false);
  });

  it('saves the choice and puts it on the page at once', () => {
    setMotion({ reduce: 'reduce' });
    expect(usePreferences.getState().motion).toEqual({ reduce: 'reduce' });
    expect(html().dataset.motion).toBe('reduce');
    expect(html().hasAttribute('data-speed')).toBe(false);
  });
});

describe('reduced motion, the producer’s or the system’s', () => {
  it('is the producer’s Reduce even when the system asks for nothing', () => {
    // `src/test/setup.ts` answers every media query `false`.
    expect(reducedMotion()).toBe(false);
    usePreferences.getState().update({ motion: { reduce: 'reduce' } });
    expect(reducedMotion()).toBe(true);
  });

  it('re-renders the hook when the producer changes it', () => {
    const { result } = renderHook(() => useReducedMotion());
    expect(result.current).toBe(false);
    act(() => {
      setMotion({ reduce: 'reduce' });
    });
    expect(result.current).toBe(true);
    act(() => {
      setMotion({ reduce: 'followSystem' });
    });
    expect(result.current).toBe(false);
  });
});
