/**
 * ⛔⛔ **THE SPLIT SHEET REACHES THE SCREEN** — TASK-115A's gate.
 *
 * ▶ This is the test the crate never had. `crates/wavelyne-ledger`'s only test
 * asserted `CRATE_NAME == "wavelyne-ledger"` — a string constant against its own
 * literal, which is the self-matching shape recorded in
 * `[[lesson-gates-that-match-their-own-text]]`. It could not have gone red for
 * anything a producer would ever notice, and for nine phases it did not.
 *
 * # ⛔ WHAT THIS ASSERTS, AND WHY EACH ONE IS BEHAVIOUR
 *
 * | **The command is actually invoked** | ⚠ not that the string `split_sheet` appears in the file — a grep would match the import and pass over a panel that never called it |
 * | ⚠ **An empty sheet says "nobody", and that is now the ONLY thing it can mean** | a `derived` flag separated *not yet* from *nobody* while `split_sheet` answered a placeholder; the derivation always runs now, so a flag that cannot vary would read as a live safeguard while protecting nothing |
 * | **The share is arithmetic over two integers** | a wrong denominator is the defect that produces a confidently wrong number in a credit document |
 * | ⛔ **A zero denominator reads as 0 %, never `NaN`** | the case that reaches a screen the moment the derivation lands and the log is empty |
 *
 * ⚠ **Playwright cannot answer any of this.** The e2e harness drives the built
 * front end with **no Tauri backend**, so `split_sheet` resolves `undefined`
 * there and the panel is never mounted — `inRoom` needs a second member and a
 * second member needs a sidecar. `e2e/split_sheet.spec.ts` asserts the half that
 * *is* answerable without Rust and says so in its own header.
 */

import { act, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { Contribution } from '../../bindings/Contribution';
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
const { useArrangement } = await import('../../state/arrangement');
const { useProject } = await import('../../state/project');
const { useRoom } = await import('../../state/room');

afterEach(() => {
  calls.length = 0;
  for (const key of Object.keys(reply)) delete reply[key];
  vi.clearAllMocks();
});

/** A sheet, with the fields a case does not care about filled in plausibly. */
function sheet(patch: Partial<Sheet>): Sheet {
  return { contributions: [], totalOperations: 0, ...patch };
}

/**
 * ⚠ One row. ▶ **`author` and `parts` are IDS since TASK-115**, not names:
 * `Contribution` carries no strings at all, so a derived fact cannot smuggle a
 * path or a plugin blob out of the process. The panel is the exporter and
 * resolves them — which is exactly what the cases below drive.
 */
function row(author: string, operations: number, parts: string[]): Contribution {
  return {
    author,
    operations,
    parts,
    notes: 0,
    clips: 0,
    devices: 0,
    firstAt: 0,
    lastAt: 0,
  };
}

describe('the Split Sheet panel', () => {
  it('⛔ calls split_sheet — the crate is reachable from the screen', async () => {
    reply['split_sheet'] = sheet({});
    render(<SplitSheet />);
    await waitFor(() => {
      expect(calls.map((c) => c.name)).toContain('split_sheet');
    });
  });

  it('⛔ says nobody contributed when the derivation found nobody', async () => {
    reply['split_sheet'] = sheet({ contributions: [] });
    render(<SplitSheet />);
    await waitFor(() => {});
    expect(screen.getByTestId('split-sheet-empty')).toBeTruthy();
  });

  it('⛔ turns two integers into a percentage, and names the tracks', async () => {
    // ⛔⛔ **THE EXPORTER RESOLVES IDS, AND THIS IS WHERE THAT IS PROVEN.**
    // ▶ `Contribution.parts` is `TrackId`s since TASK-115 — the derived fact
    // carries no strings at all, so a panel that printed `row.parts` raw would
    // put UUIDs in a document people sign.
    useArrangement.setState({
      view: {
        ...(useArrangement.getState().view ?? ({} as never)),
        tracks: [
          { id: 'track-drums', name: 'Drums' },
          { id: 'track-bass', name: 'Bass Sub' },
          { id: 'track-lead', name: 'Lead' },
        ],
      } as never,
    });
    reply['split_sheet'] = sheet({
      totalOperations: 200,
      contributions: [
        row('ada-author-id', 150, ['track-drums', 'track-bass']),
        row('kai-author-id', 50, ['track-lead']),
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

  it("⛔⛔ names this producer's own row, not a hex id — CRB13", async () => {
    // ▶ The binding only ever holds OTHER channels, so the work done at this
    // machine printed as the first eight characters of a UUID, in a document
    // people sign. ⚠ `myAuthor` is Rust's answer for this machine.
    useRoom.setState({
      me: 'me00000000000000',
      myAuthor: 'mine-author-id',
      members: [{ id: 'me00000000000000', handle: 'Mo', colour: 1, link: 'open' }],
    });
    reply['split_sheet'] = sheet({
      totalOperations: 1,
      contributions: [row('mine-author-id', 1, [])],
    });
    render(<SplitSheet />);
    const own = await screen.findByTestId('split-sheet-row-mine-author-id');
    expect(own.textContent, "⛔ this producer's own row is a hex id").toContain('Mo');
    expect(own.textContent).not.toContain('mine-aut');
    useRoom.setState({ me: null, myAuthor: null, members: [] });
  });

  it('⛔ a zero denominator reads as 0 %, not NaN', async () => {
    // ⚠ Reachable the moment the derivation lands over an empty log, and `NaN%`
    // on a credit document is the kind of thing that gets screenshotted.
    reply['split_sheet'] = sheet({
      totalOperations: 0,
      contributions: [row('ada-author-id', 0, [])],
    });
    render(<SplitSheet />);
    await expect(screen.findByText('0%')).resolves.toBeTruthy();
    expect(screen.queryByText(/NaN/)).toBeNull();
    // ⚠ And the row really is there — otherwise "no NaN on screen" is true of
    // an empty panel, which is the vacuous half of this assertion.
    // ⚠ An author with no channel on this machine keeps a SHORTENED ID rather
    // than borrowing somebody else's handle — a false name in a signed document
    // is worse than an unreadable one.
    expect(screen.getByText('ada-auth')).toBeTruthy();
  });

  it('⛔⛔ is read again when the log moves — not frozen at the second join', async () => {
    // ▶ It was read ONCE, on mount, and the panel mounts the moment a second
    // peer arrives — before anybody has written anything. So a room that worked
    // for an hour ended on a sheet that said nobody had contributed.
    act(() => {
      useProject.setState({ summary: { operations: 3 } as never });
    });
    reply['split_sheet'] = sheet({ contributions: [] });
    render(<SplitSheet />);
    await expect(screen.findByTestId('split-sheet-empty')).resolves.toBeTruthy();

    reply['split_sheet'] = sheet({
      totalOperations: 4,
      contributions: [row('ada-author-id', 4, [])],
    });
    act(() => {
      useProject.setState({ summary: { operations: 4 } as never });
    });
    await expect(screen.findByText('100%', undefined, { timeout: 3_000 })).resolves.toBeTruthy();
    expect(screen.queryByTestId('split-sheet-empty')).toBeNull();
  });

  it('⚠ and an answer that arrives LATE cannot overwrite a newer one', async () => {
    // ⚠ Two reads can be in flight once the sheet follows the log. The older
    // walk of the log must not land last and put a stale share on screen.
    let release: (value: Sheet) => void = () => undefined;
    const slow = new Promise<Sheet>((resolve) => {
      release = resolve;
    });
    act(() => {
      useProject.setState({ summary: { operations: 10 } as never });
    });
    callBackend.mockImplementationOnce((name: string, args?: Record<string, unknown>) => {
      calls.push({ name, args });
      return slow;
    });
    render(<SplitSheet />);

    reply['split_sheet'] = sheet({
      totalOperations: 2,
      contributions: [row('kai-author-id', 1, []), row('ada-author-id', 1, [])],
    });
    act(() => {
      useProject.setState({ summary: { operations: 11 } as never });
    });
    await expect(screen.findAllByText('50%', undefined, { timeout: 3_000 })).resolves.toHaveLength(
      2,
    );
    // ▶ Now the first, slower walk comes back.
    await act(async () => {
      release(sheet({ totalOperations: 1, contributions: [row('ada-author-id', 1, [])] }));
      await slow;
    });
    expect(screen.queryByText('100%')).toBeNull();
    expect(screen.getAllByText('50%')).toHaveLength(2);
  });
});
