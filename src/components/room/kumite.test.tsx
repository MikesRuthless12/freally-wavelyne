/**
 * ⛔⛔ **THE BATTLE PANEL SENDS A TURN ORDER, AND SAYS WHAT THE RULE IS** —
 * TASK-114's front-end gate.
 *
 * # ⛔ WHAT THIS ASSERTS, AND WHY EACH ONE IS BEHAVIOUR
 *
 * | **`kumite_start` is invoked with the roster as the turn order** | ⚠ an order sent as `undefined` or `[]` makes Rust refuse the battle, and the panel would show a Start button that silently never starts |
 * | ⛔⛔ **The sentence saying the bars are the rule is on screen** | a producer who reads the countdown as the rule reads a refused write as a bug — the model is only legible if it is written down |
 * | ⛔ **The schedule comes from the REPLY** | two pictures of one turn table drift, and the one on screen is the one that is wrong |
 * | ⚠ **A refusal is shown, not swallowed** | a Start button that does nothing is the failure this panel is least allowed to have |
 * | **Ending a battle asks Rust to end it** | § F-01 — otherwise the arena stays frozen and the only recovery is closing the room |
 *
 * ⚠ **This harness renders i18n keys, not prose**, so every assertion is a
 * `data-testid` or a recorded call — see `splitsheet.test.tsx`'s note.
 */

import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { Turn } from '../../bindings/Turn';
import type { Member } from '../../state/room';

const { calls, reply, fails, callBackendResult } = vi.hoisted(() => {
  const calls: { name: string; args: Record<string, unknown> | undefined }[] = [];
  const reply: Record<string, unknown> = {};
  const fails: Record<string, string> = {};
  return {
    calls,
    reply,
    fails,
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

const { Kumite } = await import('./Kumite');
const { forgetBattle, useKumite } = await import('../../state/kumite');

const ME: Member = { id: 'me00000000000000', handle: 'me', colour: 1, link: 'open' as const };
const ADA: Member = { id: 'ada0000000000000', handle: 'Ada', colour: 2, link: 'open' as const };
const MEMBERS: readonly Member[] = [ME, ADA];

const BAR = 4 * 960;

function turn(index: number, holder: string, from: number, to: number): Turn {
  return {
    index: BigInt(index),
    holder,
    fromTick: BigInt(from),
    toTick: BigInt(to),
  } as unknown as Turn;
}

afterEach(() => {
  calls.length = 0;
  for (const key of Object.keys(reply)) delete reply[key];
  for (const key of Object.keys(fails)) delete fails[key];
  forgetBattle();
  vi.clearAllMocks();
});

describe('the Kumite panel', () => {
  it('⛔ draws nothing in a room of one — a battle needs somebody to battle', () => {
    render(<Kumite members={[ME]} />);
    expect(screen.queryByTestId('room-kumite')).toBeNull();
  });

  it('⛔⛔ starts a battle with the roster as the turn order', async () => {
    reply['kumite_schedule'] = [];
    reply['kumite_start'] = [turn(0, ME.id, 0, 8 * BAR)];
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
        origin: '0',
        barsPerTurn: 8,
        rounds: 4,
      });
    });
  });

  it('⛔⛔ says the bars are the rule and the countdown is not', async () => {
    reply['kumite_schedule'] = [turn(0, ME.id, 0, 8 * BAR)];
    render(<Kumite members={MEMBERS} />);

    // ⚠ **The sentence is only shown while a battle is running**, which is when
    // a producer could be misled by a countdown. A panel that hid it there and
    // showed it at rest would have it exactly backwards.
    await expect(screen.findByTestId('room-kumite-rule')).resolves.toBeTruthy();
  });

  it('⛔ draws one row per turn, from the reply and not from a guess', async () => {
    reply['kumite_schedule'] = [turn(0, ME.id, 0, 8 * BAR), turn(1, ADA.id, 8 * BAR, 16 * BAR)];
    render(<Kumite members={MEMBERS} />);

    await expect(screen.findByTestId('room-kumite-turn-0')).resolves.toBeTruthy();
    await expect(screen.findByTestId('room-kumite-turn-1')).resolves.toBeTruthy();
    expect(screen.queryByTestId('room-kumite-turn-2')).toBeNull();
  });

  it('⚠ shows a refusal rather than a Start button that does nothing', async () => {
    reply['kumite_schedule'] = [];
    fails['kumite_start'] = 'a battle needs at least one producer, one bar and one round';
    render(<Kumite members={MEMBERS} />);

    await userEvent.click(await screen.findByTestId('room-kumite-start'));

    const problem = await screen.findByTestId('room-kumite-problem');
    expect(problem.textContent).toContain('a battle needs');
    // ⛔ And the panel did NOT pretend a battle began.
    expect(screen.queryByTestId('room-kumite-turn-0')).toBeNull();
  });

  it('⛔ ends a battle by asking Rust to end it', async () => {
    reply['kumite_schedule'] = [turn(0, ME.id, 0, 8 * BAR)];
    reply['kumite_stop'] = [];
    render(<Kumite members={MEMBERS} />);

    await userEvent.click(await screen.findByTestId('room-kumite-stop'));
    await waitFor(() => {
      expect(calls.map((call) => call.name)).toContain('kumite_stop');
    });
    // ⚠ And the picture followed the reply, so the arena reads as free again.
    await waitFor(() => {
      expect(useKumite.getState().schedule).toHaveLength(0);
    });
  });
});
