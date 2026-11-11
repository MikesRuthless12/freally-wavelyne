/**
 * ⛔⛔ **THE BATTLE PANEL SENDS A TURN ORDER, AND DRAWS THE ROOM'S ONE BATTLE** —
 * TASK-114's front-end gate, rebuilt for CRB5 (RC review of 2026-09-24).
 *
 * # ⛔ WHAT THIS ASSERTS, AND WHY EACH ONE IS BEHAVIOUR
 *
 * | **`kumite_start` is invoked with the roster as the turn order, and `me`** | ⚠ an order sent as `undefined` or `[]` makes Rust refuse the battle; without `me` Rust cannot seat this producer as themselves |
 * | ⛔⛔ **The seats come from the PROJECT** (`ArrangementView.battle`) | ▶ CRB5: they came from the Start reply, which existed only on the machine that pressed Start — every other machine drew no battle at all |
 * | ⛔ **A seat is named by its author** | this producer's own seat by `myAuthor`, a peer's by the introduction Rust accepted — never a guess |
 * | ⛔⛔ **The sentence saying the bars are the rule is on screen** | a producer who reads the countdown as the rule reads a refused write as a bug |
 * | ⚠ **A refusal is shown, not swallowed** | a Start button that does nothing is the failure this panel is least allowed to have |
 * | ⛔ **Anybody in the room is offered End** | a battle whose host crashed or left must still be endable; ending it is kept off every undo stack |
 *
 * ⚠ **This harness renders i18n keys, not prose**, so every assertion is a
 * `data-testid` or a recorded call — see `splitsheet.test.tsx`'s note.
 */

import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { ArrangementView } from '../../bindings/ArrangementView';
import type { Seat } from '../../bindings/Seat';
import type { Member } from '../../state/room';
import type * as Seam from '../../state/seam';

const { calls, reply, fails, callBackendResult, absorbed } = vi.hoisted(() => {
  const calls: { name: string; args: Record<string, unknown> | undefined }[] = [];
  const reply: Record<string, unknown> = {};
  const fails: Record<string, string> = {};
  const absorbed: unknown[] = [];
  return {
    calls,
    reply,
    fails,
    absorbed,
    callBackendResult: vi.fn((name: string, args?: Record<string, unknown>) => {
      calls.push({ name, args });
      if (fails[name] !== undefined) return Promise.resolve({ error: fails[name] });
      return Promise.resolve({ value: reply[name] });
    }),
  };
});

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult,
  hasBackend: vi.fn(() => true),
}));

// ⚠ The seam's landing is recorded rather than run: what matters here is that
// a battle command's answer is HANDED to it, the way every other edit's is.
vi.mock('../../state/seam', async (original) => ({
  ...(await original<typeof Seam>()),
  absorb: (state: unknown) => {
    absorbed.push(state);
  },
}));

const { Kumite } = await import('./Kumite');
const { forgetBattle } = await import('../../state/kumite');
const { useArrangement } = await import('../../state/arrangement');
const { useRoom } = await import('../../state/room');

const ME: Member = { id: 'me00000000000000', handle: 'me', colour: 1, link: 'open' as const };
const ADA: Member = { id: 'ada0000000000000', handle: 'Ada', colour: 2, link: 'open' as const };
const MEMBERS: readonly Member[] = [ME, ADA];
const MY_AUTHOR = '11111111-1111-4111-8111-111111111111';
const ADAS_AUTHOR = '22222222-2222-4222-8222-222222222222';

const BAR = 4 * 960;

function seat(index: number, holder: string, from: number, to: number): Seat {
  return { index, holder, fromTick: from, toTick: to };
}

/** ⚠ The battle arriving the way it arrives in the product: in the view. */
function battle(host: string, seats: Seat[]): void {
  // ⚠ `tracks` because every real view has them: a battle's answer fetches the
  // clip window over them (`projectChanged`), and a view without the field is a
  // shape no backend sends.
  const view = { ppq: 960, timeSigMap: [], tracks: [] } as unknown as ArrangementView;
  act(() => {
    useArrangement.setState({ view: { ...view, battle: { host, seats } } });
  });
}

beforeEach(() => {
  useRoom.setState({
    me: ME.id,
    myAuthor: MY_AUTHOR,
    authors: new Map([[ADAS_AUTHOR, ADA.id]]),
  });
});

afterEach(() => {
  calls.length = 0;
  absorbed.length = 0;
  for (const key of Object.keys(reply)) delete reply[key];
  for (const key of Object.keys(fails)) delete fails[key];
  forgetBattle();
  useArrangement.setState({ view: undefined });
  vi.clearAllMocks();
});

describe('the Kumite panel', () => {
  it('⛔ draws nothing in a room of one — a battle needs somebody to battle', () => {
    render(<Kumite members={[ME]} />);
    expect(screen.queryByTestId('room-kumite')).toBeNull();
  });

  it('⛔⛔ starts a battle with the roster as the turn order, and says which is me', async () => {
    const answer = { serial: 3 };
    reply['kumite_start'] = answer;
    render(<Kumite members={MEMBERS} />);

    await userEvent.click(await screen.findByTestId('room-kumite-start'));

    await waitFor(() => {
      const sent = calls.find((call) => call.name === 'kumite_start');
      // ⛔⛔ **THE ARGUMENTS ARE THE ASSERTION.** ▶ The order is what makes the
      // whole design convergent — it is fixed here and never negotiated again.
      // ⚠ `origin` is a STRING: a u64 tick can exceed what a JSON number
      // carries exactly, and a silently rounded origin moves every window.
      expect(sent?.args).toEqual({
        order: [ME.id, ADA.id],
        me: ME.id,
        origin: '0',
        barsPerTurn: 8,
        rounds: 4,
      });
    });
    // ⛔ And the answer — the whole seam — lands like every other edit's.
    await waitFor(() => {
      expect(absorbed).toEqual([answer]);
    });
  });

  it('⛔⛔ draws the battle the PROJECT holds — a battle a peer started too', () => {
    // ▶ CRB5: this machine never pressed Start. The battle arrived as project
    // state, which is the only way a machine other than the host ever had one.
    battle(ADAS_AUTHOR, [seat(0, ADAS_AUTHOR, 0, 8 * BAR), seat(1, MY_AUTHOR, 8 * BAR, 16 * BAR)]);
    render(<Kumite members={MEMBERS} />);

    expect(screen.getByTestId('room-kumite-turn-0')).toBeTruthy();
    expect(screen.getByTestId('room-kumite-turn-1')).toBeTruthy();
    expect(screen.queryByTestId('room-kumite-turn-2')).toBeNull();
    // ⛔ Each seat is named by its author: Ada's by her introduction, mine as me.
    expect(screen.getByTestId('room-kumite-turn-0').textContent).toContain('Ada');
    expect(screen.getByTestId('room-kumite-turn-1').textContent).toContain('me');
  });

  it('⛔⛔ says the bars are the rule and the countdown is not', () => {
    battle(MY_AUTHOR, [seat(0, MY_AUTHOR, 0, 8 * BAR)]);
    render(<Kumite members={MEMBERS} />);

    // ⚠ **The sentence is only shown while a battle is running**, which is when
    // a producer could be misled by a countdown.
    expect(screen.getByTestId('room-kumite-rule')).toBeTruthy();
  });

  it('⚠ shows a refusal rather than a Start button that does nothing', async () => {
    fails['kumite_start'] = 'Ada has not said who they are yet';
    render(<Kumite members={MEMBERS} />);

    await userEvent.click(await screen.findByTestId('room-kumite-start'));

    const problem = await screen.findByTestId('room-kumite-problem');
    expect(problem.textContent).toContain('has not said who they are');
    // ⛔ And the panel did NOT pretend a battle began.
    expect(screen.queryByTestId('room-kumite-turn-0')).toBeNull();
    expect(absorbed).toEqual([]);
  });

  it('⛔ ends a battle by asking Rust to end it', async () => {
    battle(MY_AUTHOR, [seat(0, MY_AUTHOR, 0, 8 * BAR)]);
    reply['kumite_stop'] = { serial: 4 };
    render(<Kumite members={MEMBERS} />);

    // ⛔ TASK-437I: a named icon beside the title, not a long key.
    expect(screen.getByTestId('room-kumite-stop')).toHaveClass('wavelyne-kit-cap');
    expect(screen.getByTestId('room-kumite-stop')).toHaveAccessibleName('room.kumiteStop');
    await userEvent.click(screen.getByTestId('room-kumite-stop'));
    await waitFor(() => {
      expect(calls.map((call) => call.name)).toContain('kumite_stop');
    });
    await waitFor(() => {
      expect(absorbed).toEqual([{ serial: 4 }]);
    });
  });

  // ⛔⛔ **Anybody may end a battle** — RC review of 2026-09-25. ▶ The model used
  // to refuse everybody but the host, so a host who closed the window left a
  // battle nobody could end, fencing every other producer's bars in that
  // project. Ending one only lifts restrictions, so the model now accepts it
  // from anyone, and the page must offer it to anyone.
  it('⛔ a battle somebody else opened can still be ended here', async () => {
    battle(ADAS_AUTHOR, [seat(0, ADAS_AUTHOR, 0, 8 * BAR)]);
    reply['kumite_stop'] = { serial: 5 };
    render(<Kumite members={MEMBERS} />);

    expect(screen.getByTestId('room-kumite-turn-0')).toBeTruthy();
    await userEvent.click(screen.getByTestId('room-kumite-stop'));
    await waitFor(() => {
      expect(calls.map((call) => call.name)).toContain('kumite_stop');
    });
  });
});
