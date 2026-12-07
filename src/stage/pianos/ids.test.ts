/**
 * ⛔ The pianos' names (TASK-373): the header's picker names each piano as the core names its
 * instrument — MIDI Master's own name, held here to the core's answer for the four pianos (the
 * page's fixture of the core's instrument list, `ipc-generations.json`), never retyped apart.
 */

import { describe, expect, it } from 'vitest';

import GENERATIONS from '../../score/test/ipc-generations.json';
import { isBlack } from './keys';
import { ACOUSTIC_PIANOS, KEYS, KEYS_OF, ORGANS, PIANOS, PIANO_NAMES, SYNTHS } from './ids';

describe('the pianos’ names', () => {
  it('are the core’s names for its four pianos, in the picker’s order', () => {
    const pianos = GENERATIONS.instruments
      .filter((instrument) => instrument.family === 'pianos')
      .map((instrument) => [instrument.asset, instrument.name]);
    expect(ACOUSTIC_PIANOS.map((id) => [id, PIANO_NAMES[id]])).toEqual(pianos);
  });
});

describe('⛔ the other keyboards (TASK-951, TASK-952)', () => {
  it('are every keyboard once, by family: the pianos, the keys, the organs, the synth', () => {
    expect([...ACOUSTIC_PIANOS, ...KEYS, ...ORGANS, ...SYNTHS]).toEqual([...PIANOS]);
  });

  it('each have their keys within the 88, white key to white key, the pianos all 88', () => {
    for (const id of PIANOS) {
      const [low, high] = KEYS_OF[id];
      expect(low, id).toBeGreaterThanOrEqual(21);
      expect(high, id).toBeLessThanOrEqual(108);
      expect(isBlack(low) || isBlack(high), id).toBe(false);
    }
    for (const id of ACOUSTIC_PIANOS) expect(KEYS_OF[id]).toEqual([21, 108]);
    // The synth's 61, C2 to C7 (`wavelyne-score`'s SYNTH_KEYS).
    expect(KEYS_OF.synth).toEqual([36, 96]);
  });
});
