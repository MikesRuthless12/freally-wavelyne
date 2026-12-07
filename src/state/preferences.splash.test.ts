/**
 * ⛔⛔ **No *Skip the splash screen* any more** (TASK-1342, the owner, 2026-12-04: the intro plays
 * on the first run only, *"literally never show again"*, so there is nothing left to skip). An
 * older file's `skipSplash` is read past: not a preference any more, so never written back.
 */

import { describe, expect, it } from 'vitest';

import { DEFAULTS, parsePreferences } from './preferences';

describe('the retired Skip the splash screen', () => {
  it('is not a preference', () => {
    expect(Object.keys(DEFAULTS)).not.toContain('skipSplash');
  });

  it("⛔ an older file's choice is read past, never kept", () => {
    const read = parsePreferences({ skipSplash: true, theme: 'dark' });
    expect(Object.keys(read)).not.toContain('skipSplash');
    expect(read.theme).toBe('dark');
  });
});
