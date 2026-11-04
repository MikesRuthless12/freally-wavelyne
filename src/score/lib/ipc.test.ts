/**
 * ⛔ **Handscore's seam, on Wavelyne's road** — TASK-352.
 *
 * The envelope must leave exactly as Handscore's plugin transport sent it —
 * `{ id, command }`, or `{ id, command, args }` — inside the one `score`
 * command, and every way the answer can come back must reach the caller as
 * Handscore's stores expect: the `ok` value, or a `BridgeRefusal` carrying the
 * bridge's own refusal.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import { BridgeRefusal, UNAVAILABLE, invoke, refusalOf } from './ipc';

const { callBackend } = vi.hoisted(() => ({ callBackend: vi.fn() }));

vi.mock('../../lib/backend', () => ({ callBackend }));

/** The envelope the last call sent, parsed. */
function sent(): Record<string, unknown> {
  const [command, args] = callBackend.mock.lastCall as [string, { body: string }];
  expect(command).toBe('score');
  return JSON.parse(args.body) as Record<string, unknown>;
}

beforeEach(() => {
  callBackend.mockReset();
});

describe('the score seam (TASK-352)', () => {
  it('sends Handscore’s envelope through the one score command, and resolves with ok', async () => {
    callBackend.mockResolvedValue({ id: 1, ok: { playing: true } });
    await expect(invoke('transport_get')).resolves.toEqual({ playing: true });
    const envelope = sent();
    expect(Object.keys(envelope).sort()).toEqual(['command', 'id']);
    expect(envelope.command).toBe('transport_get');
  });

  it('sends arguments when there are some, and numbers every request anew', async () => {
    callBackend.mockResolvedValue({ id: 0, ok: null });
    await invoke('a_command', { tick: 960 });
    const first = sent();
    expect(first.args).toEqual({ tick: 960 });
    await invoke('a_command');
    expect(sent().id).toBe((first.id as number) + 1);
  });

  it('⛔ rejects with the bridge’s own refusal', async () => {
    const refusal = { key: 'bridge.unknownCommand', args: { command: 'generate', fate: 'never' } };
    callBackend.mockResolvedValue({ id: 3, error: refusal });
    const rejection = invoke('generate');
    await expect(rejection).rejects.toBeInstanceOf(BridgeRefusal);
    await expect(rejection).rejects.toMatchObject({ refusal, message: 'bridge.unknownCommand' });
  });

  it('⛔ rejects as unavailable when nothing answered — never with a made-up answer', async () => {
    callBackend.mockResolvedValue(undefined);
    await expect(invoke('app_info')).rejects.toMatchObject({
      refusal: { key: UNAVAILABLE, args: { command: 'app_info' } },
    });
  });
});

describe('⛔ a refusal as a store keeps it (refusalOf)', () => {
  it('⛔ names the command a refusal came back for when the bridge did not (425.2, BR11)', () => {
    // ▶ A key no catalogue holds is said as `score:bridge.refused` — *could not do {{command}}* —
    // and a refusal that carried no `command` read *could not do : *.
    expect(refusalOf(new BridgeRefusal({ key: 'bridge.somethingNew' }), 'lessons_day')).toEqual({
      key: 'bridge.somethingNew',
      args: { command: 'lessons_day' },
    });
    expect(
      refusalOf(
        new BridgeRefusal({ key: 'listen.failed', args: { reason: 'busy' } }),
        'listen_open',
      ),
    ).toEqual({ key: 'listen.failed', args: { command: 'listen_open', reason: 'busy' } });
  });

  it('⚠ keeps the command the bridge named itself', () => {
    const refusal = { key: 'bridge.unknownCommand', args: { command: 'generate', fate: 'never' } };
    expect(refusalOf(new BridgeRefusal(refusal), 'lessons_day')).toEqual(refusal);
  });

  it('says nothing answered, naming the command, when the road itself failed', () => {
    expect(refusalOf(new Error('gone'), 'lessons_day')).toEqual({
      key: UNAVAILABLE,
      args: { command: 'lessons_day' },
    });
  });
});
