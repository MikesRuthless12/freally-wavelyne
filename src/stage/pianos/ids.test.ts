/**
 * ⛔ The pianos' names (TASK-373): the header's picker names each piano as the core names its
 * instrument — MIDI Master's own name, held here to the core's answer for the four pianos (the
 * page's fixture of the core's instrument list, `ipc-generations.json`), never retyped apart.
 */

import { describe, expect, it } from 'vitest';

import GENERATIONS from '../../score/test/ipc-generations.json';
import { PIANOS, PIANO_NAMES } from './ids';

describe('the pianos’ names', () => {
  it('are the core’s names for its four pianos, in the picker’s order', () => {
    const pianos = GENERATIONS.instruments
      .filter((instrument) => instrument.family === 'pianos')
      .map((instrument) => [instrument.asset, instrument.name]);
    expect(PIANOS.map((id) => [id, PIANO_NAMES[id]])).toEqual(pianos);
  });
});
