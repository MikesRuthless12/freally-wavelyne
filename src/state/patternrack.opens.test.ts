/**
 * ⛔⛔ **NEW PATTERN MUST OPEN WHAT IT MADE.**
 *
 * ▶ Owner, 2026-09-19: *New pattern* **"looks like it does nothing"**. The edit
 * was landing every time. `refreshPatternRack` keeps the open pattern *when it
 * still exists*, and after an add the previous one always does — so the
 * selection never moved, the body of the panel never changed, and the only
 * evidence of success was one more entry in a closed dropdown.
 *
 * # ⛔ WHY THE TEST THAT EXISTED COULD NOT SEE IT
 *
 * ⚠ `patternrack.test.tsx`'s *"adds a pattern through the one door"* asserts
 * that an `addPattern` edit was **sent**. It was. Every gate in this project was
 * green over a button a producer reported as dead, which is trap 8 in the
 * handoff almost word for word: *the tests covered the pieces and never the
 * seam*. ▶ The claim worth asserting is not *"the edit went"* but **"the thing
 * the producer is now looking at is the thing they just made"**.
 *
 * ⛔ **So this asks about `open`**, the selection — the half that was broken —
 * and it is the state module rather than the component because `open` is where
 * the defect lived and a component test would reach it through two more layers
 * that were never at fault.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { PatternRackPattern } from '../bindings/PatternRackPattern';
import type { PatternRackView } from '../bindings/PatternRackView';

/** ⚠ A pattern's length, grid and swing (TASK-387B) — one bar of sixteenths. */
const SHAPE = {
  bars: 1,
  grid: 16,
  lengthTicks: 3840,
  stepTicks: 240,
  steps: 16,
  swing: 0,
  maxSteps: 256,
  barSteps: 16,
} as const;

const { asks, reply } = vi.hoisted(() => ({
  asks: [] as { name: string; args: Record<string, unknown> | undefined }[],
  reply: { view: null as PatternRackView | null, error: undefined as string | undefined },
}));

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    return Promise.resolve(name === 'pattern_rack' ? reply.view : undefined);
  }),
  // ⚠ A real `SeamState` is three whole views wide and none of them is what is
  // under test here, so the seam is stubbed and the value only has to be
  // *defined* — `editPatternRack` answers `false` on an `undefined` one, which
  // is the no-backend rule and would make every case below vacuous.
  callBackendResult: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    return Promise.resolve(
      reply.error === undefined ? { value: { serial: 1 } } : { error: reply.error },
    );
  }),
  hasBackend: vi.fn(() => true),
}));

vi.mock('./seam', () => ({ absorb: vi.fn() }));

const { addPattern, openPattern, refreshPatternRack, resetPatternRackForTest, usePatternRack } =
  await import('./patternrack');

/** A pattern with nothing in it, which is all these cases need. */
function aPattern(id: string, name: string): PatternRackPattern {
  return { id, name, rows: [], ...SHAPE };
}

/** A view over `names`, ids numbered to match. */
function aRack(...patterns: PatternRackPattern[]): PatternRackView {
  return { patterns, tracks: [], maxRows: 512, maxPatterns: 512, ppq: 960 };
}

describe('⛔ New pattern', () => {
  beforeEach(() => {
    asks.length = 0;
    reply.error = undefined;
    resetPatternRackForTest();
  });

  /**
   * ⛔⛔ **THE DEFECT ITSELF.** Two patterns exist and the producer is on the
   * first; a third arrives. Before the fix `open` stayed on `pattern-1` for
   * the reason `refreshPatternRack` is written to stay there.
   */
  it('⛔⛔ opens the pattern it just made, instead of leaving you where you were', async () => {
    reply.view = aRack(aPattern('pattern-1', 'Verse'), aPattern('pattern-2', 'Chorus'));
    await refreshPatternRack();
    openPattern('pattern-1');

    // The model gains one. ⚠ Appended last here, but see the next case.
    reply.view = aRack(
      aPattern('pattern-1', 'Verse'),
      aPattern('pattern-2', 'Chorus'),
      aPattern('pattern-3', 'Pattern 3'),
    );
    await addPattern('Pattern 3');

    expect(usePatternRack.getState().open).toBe('pattern-3');
  });

  /**
   * ⛔ **Found by difference, not by position.** ▶ Nothing commits the model to
   * returning patterns in creation order, and `patterns.at(-1)` would be a
   * silent second claim that it does. This sorts the newcomer into the middle
   * so a position-based fix is red here and a difference-based one is not.
   */
  it('⛔ finds the new pattern wherever the model puts it in the list', async () => {
    reply.view = aRack(aPattern('pattern-1', 'Alpha'), aPattern('pattern-3', 'Gamma'));
    await refreshPatternRack();
    openPattern('pattern-1');

    reply.view = aRack(
      aPattern('pattern-1', 'Alpha'),
      aPattern('pattern-2', 'Beta'),
      aPattern('pattern-3', 'Gamma'),
    );
    await addPattern('Beta');

    expect(usePatternRack.getState().open).toBe('pattern-2');
  });

  /**
   * ⚠ **A refusal moves nothing.** The bound is real, and a producer who has hit
   * it must get the model's sentence rather than a selection that jumped.
   */
  it('⚠ leaves the selection alone when the model refuses', async () => {
    reply.view = aRack(aPattern('pattern-1', 'Verse'));
    await refreshPatternRack();
    openPattern('pattern-1');

    reply.error = 'a project holds up to 512 patterns';
    expect(await addPattern('Pattern 2')).toBe(false);

    expect(usePatternRack.getState().open).toBe('pattern-1');
    expect(usePatternRack.getState().problem).toContain('512');
  });

  /**
   * ⚠ **Still one door.** ▶ The whole reason the rack has a single `edit()` is
   * that five separate readings of the operation log depend on it; a gesture
   * that opened a second path to the model would break them in silence.
   */
  it('⚠ still goes through pattern_rack_edit, and commits no selection', async () => {
    reply.view = aRack(aPattern('pattern-1', 'Verse'));
    await refreshPatternRack();
    asks.length = 0;

    reply.view = aRack(aPattern('pattern-1', 'Verse'), aPattern('pattern-2', 'Pattern 2'));
    await addPattern('Pattern 2');

    expect(asks.filter((one) => one.name === 'pattern_rack_edit')).toHaveLength(1);
    expect(asks.map((one) => one.name)).not.toContain('open_pattern');
  });
});
