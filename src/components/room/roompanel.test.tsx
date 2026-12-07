/**
 * ⛔⛔ **THE FIVE DEAD ENDS THE ROOM PANEL SHIPPED WITH** — TASK-116's gates.
 *
 * ⚠ **There was no test for `src/components/room/*` at all**, which is exactly
 * how all five got in. Each one below is a state a producer can reach where the
 * panel offers **no affordance** — and the recovery for every one of them was
 * restarting the application.
 *
 * | 1 | ⛔ A host who pressed *Create* and then wanted to JOIN a friend's room | the join box renders only at `idle`, *Leave* only once somebody is here, and `resetRoom` had exactly one caller — inside `failed` |
 * | 2 | ⛔ *"Receiving the project… your arrangement will be replaced"* over an IDLE panel | `resetRoom` did not clear `waitingForProject`, so a permanent warning about a transfer that is not happening |
 * | 3 | ⛔⛔ A named cause with NO BUTTON under it | `awaitOpen`'s timeout set a diagnosis and left the phase at `ready` — *"a spinner with extra steps"*, in the panel's own words |
 * | 4 | ⛔ Joiners two and three pasting on top of stale text | `answerTaken` was set true and never back, so the box-clearing effect fired once |
 * | 5 | ⛔⛔ An EMPTY code with a live Copy button and a *"treat this like a password"* warning | with no backend `callBackendResult` answers `{}`, so `codeFor` returned `{ code: '' }` — a success |
 *
 * ⚠ **Driven through the store rather than the DOM where the bug IS the store.**
 * The panel is one expression over `phase`; asserting on `useRoom` is asserting
 * on what it renders from, and it is what a future rewrite of the markup must
 * keep true.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

const { callBackendResult } = vi.hoisted(() => ({
  callBackendResult: vi.fn(() => Promise.resolve({})),
}));

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult,
  hasBackend: vi.fn(() => false),
}));

const { resetRoom, useRoom } = await import('../../state/room');
const { codeFor } = await import('../../lib/room/peer');
const { RoomPanel } = await import('./RoomPanel');

describe('the answer box, for every joiner', () => {
  /** The host's half, waiting on the answer to `code`. */
  function hostWaitingOn(code: string): void {
    act(() => {
      useRoom.setState({ phase: 'ready', hosting: true, code, refusal: null });
    });
  }

  /** What `takeAnswer` does on success: flag it, then make the next code. */
  function answerTakenThenNewCode(next: string): void {
    act(() => {
      useRoom.setState({ refusal: null, problem: null, answerCode: null, answerTaken: true });
    });
    act(() => {
      useRoom.setState({ phase: 'preparing', code: null });
    });
    hostWaitingOn(next);
  }

  it('⛔⛔ is emptied for the SECOND joiner too, not only the first', () => {
    // ▶ The effect watched `answerTaken`, which goes true on the first success
    // and stays true for the rest of the room. So joiner two's answer was left
    // in the box under joiner THREE's fresh code, and pasting on top of it read
    // as "incomplete — copy all of it", blaming the producer for the panel.
    resetRoom();
    hostWaitingOn('CODE-ONE');
    render(<RoomPanel />);

    fireEvent.change(screen.getByTestId('room-answer'), { target: { value: 'ANSWER-ONE' } });
    answerTakenThenNewCode('CODE-TWO');
    expect(screen.getByTestId('room-answer')).toHaveValue('');

    fireEvent.change(screen.getByTestId('room-answer'), { target: { value: 'ANSWER-TWO' } });
    answerTakenThenNewCode('CODE-THREE');
    expect(screen.getByTestId('room-answer')).toHaveValue('');
  });

  it('⚠ THE NEGATIVE CONTROL — a refused answer keeps the paste', () => {
    // ⛔ Clearing on refusal destroyed the producer's paste as well as saying
    // nothing; a fix that emptied the box on every store write would pass the
    // case above and bring that back.
    resetRoom();
    hostWaitingOn('CODE-ONE');
    render(<RoomPanel />);
    fireEvent.change(screen.getByTestId('room-answer'), { target: { value: 'ANSWER-BAD' } });
    act(() => {
      useRoom.setState({ refusal: 'that code carried no answer', problem: null });
    });
    expect(screen.getByTestId('room-answer')).toHaveValue('ANSWER-BAD');
  });
});

describe('the way back out of a half-made room', () => {
  it('⛔⛔ 1 — resetRoom returns the panel to idle, where the join box lives', () => {
    useRoom.setState({ phase: 'ready', hosting: true, code: 'SOME-CODE' });
    resetRoom();
    const state = useRoom.getState();
    expect(state.phase).toBe('idle');
    // ⛔ **The recovery for this was restarting the application.** A host who
    // pressed Create and then wanted to join a friend's room had no join field
    // (idle only), no Leave (two members only) and nothing that got them back.
    expect(state.code).toBeNull();
    expect(state.hosting).toBe(false);
  });

  it('⛔⛔ 2 — and it clears the "your arrangement will be replaced" warning', () => {
    useRoom.setState({ phase: 'ready', waitingForProject: true });
    resetRoom();
    expect(useRoom.getState().waitingForProject).toBe(false);
  });

  it('⛔ 4 — and it clears answerTaken, so the next joiner gets an empty box', () => {
    useRoom.setState({ phase: 'ready', answerTaken: true });
    resetRoom();
    // ⚠ `answerTaken` is what the box-clearing effect watches. Left true it
    // never fires again, so joiners two and three paste ON TOP of stale text —
    // whose commonest refusal is "incomplete — copy all of it", which blames
    // the producer for the panel's own state.
    expect(useRoom.getState().answerTaken).toBe(false);
  });

  it('⚠ THE NEGATIVE CONTROL — resetRoom does not evict anybody', () => {
    // ⛔ A `resetRoom` that cleared the roster would pass every case above and
    // silently drop a producer out of a live room when they pressed a button
    // meant to tidy the panel.
    const members = [
      { id: 'me00000000000000', handle: 'me', colour: 1 as const, link: 'open' as const },
    ];
    useRoom.setState({ phase: 'ready', members });
    resetRoom();
    expect(useRoom.getState().members).toEqual(members);
  });
});

describe('a code that could never be copied', () => {
  it('⛔⛔ 5 — no backend is a REFUSAL, never an empty code', async () => {
    // ▶ `callBackendResult` answers `{}` with no backend — every `vite dev`
    // session, and any build where the sidecar did not start. ⚠ `codeFor` used
    // to answer `{ code: answer.value ?? '' }`, so `error` was undefined, the
    // caller saw a SUCCESS, and the panel drew an empty box with a live Copy
    // button and the "treat this like a password" warning beside it.
    const said = await codeFor('me00000000000000', 'v=0');
    expect(said.refusal).toBeTruthy();
    expect(said.code).toBeUndefined();
  });

  it('⚠ THE NEGATIVE CONTROL — a real code is still a code', async () => {
    callBackendResult.mockResolvedValueOnce({ value: 'WAVELYNE-ABCD-EFGH' });
    const said = await codeFor('me00000000000000', 'v=0');
    // ⛔ A `codeFor` that refused everything would pass the case above and make
    // the whole feature unreachable — which is worse than the bug it fixes.
    expect(said.code).toBe('WAVELYNE-ABCD-EFGH');
    expect(said.refusal).toBeUndefined();
  });
});
