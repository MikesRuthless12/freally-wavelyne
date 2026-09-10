/**
 * ⛔⛔ **THE SPLIT SHEET REACHES THE SCREEN** — TASK-115A's gate.
 *
 * ▶ This is the test the crate never had. `crates/ronin-ledger`'s only test
 * asserted `CRATE_NAME == "ronin-ledger"` — a string constant against its own
 * literal, which is the self-matching shape recorded in
 * `[[ronin-gates-that-match-their-own-text]]`. It could not have gone red for
 * anything a producer would ever notice, and for nine phases it did not.
 *
 * # ⛔ WHAT THIS ASSERTS, AND WHY EACH ONE IS BEHAVIOUR
 *
 * | **The command is actually invoked** | ⚠ not that the string `split_sheet` appears in the file — a grep would match the import and pass over a panel that never called it |
 * | **"Not derived yet" and "nobody contributed" are DIFFERENT screens** | the whole reason `derived` is carried in the type; a document people sign must not confuse them |
 * | **The share is arithmetic over two integers** | a wrong denominator is the defect that produces a confidently wrong number in a credit document |
 * | ⛔ **A zero denominator reads as 0 %, never `NaN`** | the case that reaches a screen the moment the derivation lands and the log is empty |
 *
 * ⚠ **Playwright cannot answer any of this.** The e2e harness drives the built
 * front end with **no Tauri backend**, so `split_sheet` resolves `undefined`
 * there and the panel is never mounted — `inRoom` needs a second member and a
 * second member needs a sidecar. `e2e/split_sheet.spec.ts` asserts the half that
 * *is* answerable without Rust and says so in its own header.
 */

import { render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { SplitSheet as Sheet } from '../../bindings/SplitSheet';

const { calls, reply, callBackend } = vi.hoisted(() => {
  const calls: { name: string; args: Record<string, unknown> | undefined }[] = [];
  const reply: Record<string, unknown> = {};
  return {
    calls,
    reply,
    // ⚠ Not `async`: there is nothing to await, and an `async` body with no
    // `await` is an ESLint error in this tree. A returned promise is the same
    // thing to the caller and says what it means.
    callBackend: vi.fn((name: string, args?: Record<string, unknown>) => {
      calls.push({ name, args });
      return Promise.resolve(reply[name]);
    }),
  };
});

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

// ⚠ Imported after the mock is registered, which `vi.hoisted` is what makes
// safe: the component captures `callBackend` at module load.
const { SplitSheet } = await import('./SplitSheet');

afterEach(() => {
  calls.length = 0;
  for (const key of Object.keys(reply)) delete reply[key];
  vi.clearAllMocks();
});

/** A sheet, with the fields a case does not care about filled in plausibly. */
function sheet(patch: Partial<Sheet>): Sheet {
  return { derived: true, contributions: [], totalOperations: 0, ...patch };
}

describe('the Split Sheet panel', () => {
  it('⛔ calls split_sheet — the crate is reachable from the screen', async () => {
    reply['split_sheet'] = sheet({ derived: false });
    render(<SplitSheet />);
    await waitFor(() => {
      expect(calls.map((c) => c.name)).toContain('split_sheet');
    });
  });

  it('⛔⛔ says NOT DERIVED YET rather than nobody contributed', async () => {
    reply['split_sheet'] = sheet({ derived: false });
    render(<SplitSheet />);
    // ⚠ The two sentences are different keys, and this asserts the pending one
    // is on screen and the empty one is not. A panel that rendered "nobody
    // contributed" over an underived sheet would be a false statement about
    // authorship, which is the one thing § F-03 cannot afford.
    await expect(screen.findByTestId('split-sheet-pending')).resolves.toBeTruthy();
    // ⛔ A `queryByText(/nobody has written/i)` here would pass VACUOUSLY: this
    // harness renders i18n KEYS, not prose, so that regex matches nothing
    // whatever the panel drew. The testid is what actually distinguishes them.
    expect(screen.queryByTestId('split-sheet-empty')).toBeNull();
  });

  it('⛔ says nobody contributed only once the derivation has actually run', async () => {
    reply['split_sheet'] = sheet({ derived: true, contributions: [] });
    render(<SplitSheet />);
    await waitFor(() => {
      expect(screen.queryByTestId('split-sheet-pending')).toBeNull();
    });
    expect(screen.getByTestId('split-sheet-empty')).toBeTruthy();
  });

  it('⛔ turns two integers into a percentage, and names the tracks', async () => {
    reply['split_sheet'] = sheet({
      derived: true,
      totalOperations: 200,
      contributions: [
        { author: 'Ada', operations: 150, parts: ['Drums', 'Bass Sub'] },
        { author: 'Kai', operations: 50, parts: ['Lead'] },
      ],
    });
    render(<SplitSheet />);
    await expect(screen.findByText('75%')).resolves.toBeTruthy();
    expect(screen.getByText('25%')).toBeTruthy();
    // ⚠ Track names, not roles — the owner's decision of 2026-09-09. Inferring
    // "Melody" from an instrument would put a confidently wrong word in a
    // document people sign.
    expect(screen.getByText('Drums, Bass Sub')).toBeTruthy();
  });

  it('⛔ a zero denominator reads as 0 %, not NaN', async () => {
    // ⚠ Reachable the moment the derivation lands over an empty log, and `NaN%`
    // on a credit document is the kind of thing that gets screenshotted.
    reply['split_sheet'] = sheet({
      derived: true,
      totalOperations: 0,
      contributions: [{ author: 'Ada', operations: 0, parts: [] }],
    });
    render(<SplitSheet />);
    await expect(screen.findByText('0%')).resolves.toBeTruthy();
    expect(screen.queryByText(/NaN/)).toBeNull();
    // ⚠ And the row really is there — otherwise "no NaN on screen" is true of
    // an empty panel, which is the vacuous half of this assertion.
    expect(screen.getByText('Ada')).toBeTruthy();
  });
});
