/**
 * ⛔ The one door TASK-372 feeds (`input.ts`): each instrument stood as Handscore's page stood it
 * — the song first, then what stands, the drums taken down before a piano or a guitar.
 */

import { describe, expect, it } from 'vitest';

import GENERATIONS from '../score/test/ipc-generations.json';
import type { Loaded } from '../score/lib/bridge-types';
import { AT_REST, handed, play, type Playable, type StageInput, type StageSong } from './input';

/** A record's song and its hands, as the core planned them (Handscore's mock records). */
const RECORD = GENERATIONS.records[0]!.playable as unknown as Loaded;

/** A stage that records what it is told, in order. */
function recorder(): { stage: Playable; told: unknown[][] } {
  const told: unknown[][] = [];
  const stage: Playable = {
    setSong: (...args) => void told.push(['setSong', ...args]),
    setPiano: (...args) => (told.push(['setPiano', ...args]), Promise.resolve()),
    setGuitar: (...args) => (told.push(['setGuitar', ...args]), Promise.resolve()),
    setPads: (...args) => (told.push(['setPads', ...args]), Promise.resolve()),
    setKit: (...args) => (told.push(['setKit', ...args]), Promise.resolve()),
    setTouch: (...args) => (told.push(['setTouch', ...args]), Promise.resolve()),
  };
  return { stage, told };
}

describe('standing what the input says (play)', () => {
  const song = { arrangement: RECORD.arrangement, handPlan: RECORD.handPlan } as StageSong;

  it('at rest: the grand, no song, the drums and any guitar taken down', async () => {
    const { stage, told } = recorder();
    await play(stage, AT_REST);
    expect(told).toEqual([
      ['setSong', null],
      ['setPads', false],
      ['setTouch', null],
      ['setGuitar', null],
      ['setPiano', 'grand'],
    ]);
  });

  it('⛔ a touched family’s instrument: by its model, the drums and any guitar taken down (Phase M14.2)', async () => {
    const { stage, told } = recorder();
    await play(stage, { song, instrument: { kind: 'touch', model: 'marimba' } });
    expect(told).toEqual([
      ['setSong', song],
      ['setPads', false],
      ['setGuitar', null],
      ['setTouch', 'marimba'],
    ]);
  });

  it('a guitar: by its card, the drums taken down first', async () => {
    const card = GENERATIONS.instruments.find((c) => c.asset === 'nylon')!;
    const input = { song, instrument: { kind: 'guitar', card } } as unknown as StageInput;
    const { stage, told } = recorder();
    await play(stage, input);
    expect(told).toEqual([
      ['setSong', song],
      ['setPads', false],
      ['setTouch', null],
      ['setGuitar', card, false],
    ]);
  });

  it('⛔ hands a guitar to a left-handed player, and leaves a piano and the drums be (TASK-374)', () => {
    const card = GENERATIONS.instruments.find((c) => c.asset === 'nylon')!;
    const guitar = { song, instrument: { kind: 'guitar', card } } as unknown as StageInput;
    const lefty = handed(guitar, true);
    expect(lefty.instrument).toEqual({ kind: 'guitar', card, leftHanded: true });
    // ⚠ The same object when nothing changes: the stage is not told again.
    expect(handed(guitar, false)).toBe(guitar);
    expect(handed(lefty, true)).toBe(lefty);
    expect(handed(AT_REST, true)).toBe(AT_REST);
    const kit: StageInput = { song, instrument: { kind: 'kit', leftHanded: false } };
    expect(handed(kit, true)).toBe(kit);
  });

  it('⛔ a guitar held by a left-handed player: told so (TASK-374, Handscore’s FR-066)', async () => {
    const card = GENERATIONS.instruments.find((c) => c.asset === 'electric')!;
    const input = {
      song,
      instrument: { kind: 'guitar', card, leftHanded: true },
    } as unknown as StageInput;
    const { stage, told } = recorder();
    await play(stage, input);
    expect(told.at(-1)).toEqual(['setGuitar', card, true]);
  });

  it('the pad controller and the kit: the drums stand over whatever else was asked for', async () => {
    for (const [instrument, kit] of [
      [{ kind: 'pads' }, [false, false]],
      [{ kind: 'kit', leftHanded: false }, [true, false]],
      [{ kind: 'kit', leftHanded: true }, [true, true]],
    ] as const) {
      const { stage, told } = recorder();
      await play(stage, { song, instrument });
      expect(told).toEqual([
        ['setSong', song],
        ['setKit', ...kit],
        ['setPads', true],
      ]);
    }
  });

  it('rejects when what was asked for cannot load, and asks nothing after it', async () => {
    const { stage, told } = recorder();
    const failing: Playable = {
      ...stage,
      setPiano: () => Promise.reject(new Error('the upright model could not load')),
    };
    await expect(
      play(failing, { song: null, instrument: { kind: 'piano', piano: 'upright' } }),
    ).rejects.toThrow('could not load');
    expect(told.map(([name]) => name)).toEqual(['setSong', 'setPads', 'setTouch', 'setGuitar']);
  });
});
