/**
 * ⛔⛔ **SWITCH SCANNING'S STEPS** — TASK-448 (Freally Playmaker's FR-042): the highlight moves
 * through the usable groups, into one on a select, through its targets to its *back* stop and out
 * again; a disabled target or a group with none usable is never lit; and the user's chords never
 * go past six notes, low to high.
 */
import { describe, expect, it, vi } from 'vitest';

import { MAX_NOTES, noteName, toggled } from './library';
import {
  advance,
  choose,
  keyLegend,
  litAt,
  sameSwitch,
  SCAN_START,
  settle,
  switchesOf,
  type ScanGroup,
} from './scan';

function group(id: string, items: readonly (string | [string, true])[]): ScanGroup {
  return {
    id,
    label: id,
    items: items.map((item) => {
      const [name, disabled] = typeof item === 'string' ? [item, false] : [item[0], true];
      return { id: name, label: name, disabled, activate: vi.fn() };
    }),
  };
}

const GROUPS = [
  group('chords', ['C', ['D', true], 'E']),
  group('empty', [['x', true]]),
  group('controls', ['latch']),
];

describe('switch scanning, step by step', () => {
  it('⛔ moves through the usable groups, wrapping, and never lights one with nothing usable', () => {
    expect(litAt(GROUPS, SCAN_START)).toEqual({ kind: 'group', id: 'chords', label: 'chords' });
    const second = advance(GROUPS, SCAN_START);
    expect(litAt(GROUPS, second)?.id, 'the empty group was lit').toBe('controls');
    expect(litAt(GROUPS, advance(GROUPS, second))?.id).toBe('chords');
  });

  it('⛔ a select goes into a group, through its targets (the disabled skipped) to back, and out', () => {
    const into = choose(GROUPS, SCAN_START);
    expect(into.item).toBeNull();
    expect(litAt(GROUPS, into.place)).toEqual({ kind: 'item', id: 'C', label: 'C' });
    const next = advance(GROUPS, into.place);
    expect(litAt(GROUPS, next)?.id, 'a disabled target was lit').toBe('E');
    const back = advance(GROUPS, next);
    expect(litAt(GROUPS, back)).toEqual({ kind: 'back', id: 'chords', label: 'chords' });
    expect(litAt(GROUPS, advance(GROUPS, back))?.id, 'back wraps to the first').toBe('C');
    const out = choose(GROUPS, back);
    expect(out.item).toBeNull();
    expect(litAt(GROUPS, out.place)).toEqual({ kind: 'group', id: 'chords', label: 'chords' });
  });

  it('⛔ a select on a target answers it, and the place stays on it', () => {
    const into = choose(GROUPS, SCAN_START).place;
    const chosen = choose(GROUPS, into);
    expect(chosen.item?.id).toBe('C');
    expect(chosen.place).toEqual(into);
  });

  it('⚠ a place is made good when the groups change under it', () => {
    expect(settle(GROUPS, { level: 'groups', group: 1, item: 0 }).group).toBe(2);
    expect(
      settle(GROUPS, { level: 'items', group: 0, item: 1 }).item,
      'a target that turned disabled',
    ).toBe(3);
    expect(settle(GROUPS, { level: 'items', group: 9, item: 0 })).toEqual(SCAN_START);
    expect(litAt([], SCAN_START)).toBeNull();
  });

  it('listens to one switch in one-switch mode, two in two-switch, none off', () => {
    const settings = {
      single: { kind: 'key', code: 'Space' },
      next: { kind: 'key', code: 'Space' },
      select: { kind: 'cc', number: 85 },
    } as const;
    expect(switchesOf({ ...settings, mode: 'off' })).toEqual([]);
    expect(switchesOf({ ...settings, mode: 'one' }).map(({ role }) => role)).toEqual(['single']);
    expect(switchesOf({ ...settings, mode: 'two' }).map(({ role }) => role)).toEqual([
      'next',
      'select',
    ]);
    expect(sameSwitch({ kind: 'cc', number: 85 }, { kind: 'cc', number: 85 })).toBe(true);
    expect(sameSwitch({ kind: 'cc', number: 85 }, { kind: 'note', number: 85 })).toBe(false);
    expect(sameSwitch({ kind: 'key', code: 'Space' }, { kind: 'key', code: 'Enter' })).toBe(false);
    expect(keyLegend('KeyJ')).toBe('J');
    expect(keyLegend('Digit4')).toBe('4');
    expect(keyLegend('Space')).toBe('Space');
  });
});

describe('the user’s chords, note by note', () => {
  it('⛔ low to high, each once, six at most', () => {
    let notes: number[] = [];
    for (const note of [7, 0, 4]) notes = toggled(notes, note);
    expect(notes).toEqual([0, 4, 7]);
    expect(toggled(notes, 4)).toEqual([0, 7]);
    const full = [0, 2, 4, 5, 7, 9];
    expect(full).toHaveLength(MAX_NOTES);
    expect(toggled(full, 11), 'a seventh note went in').toEqual(full);
    expect(toggled(full, 9)).toEqual([0, 2, 4, 5, 7]);
    expect([noteName(7), noteName(0), noteName(-5)]).toEqual(['+7', '0', '−5']);
  });
});
