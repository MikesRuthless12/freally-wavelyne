/**
 * ⛔ The header's names and choices for the guitars and the basses (TASK-374, TASK-375) are the
 * stage's own: every name the instrument's card's, every neck that offers fret wire one the stage
 * draws it on, every profile and metal one it has.
 */

import { describe, expect, it } from 'vitest';

import GENERATIONS from '../../score/test/ipc-generations.json';
import type { InstrumentInfo } from '../../score/lib/bridge-types';
import { builtWire, choosesWire } from '../frets/fretwire';
import { NECK_IDS, PROFILE_IDS, WIRE_MATERIALS } from '../frets/layout';
import {
  BASSES,
  BUILT_WIRE,
  FIVE_STRINGERS,
  FRETTED_NAMES,
  GUITAR_PARTS,
  GUITARS,
  WIRE_METALS,
  WIRE_NECKS,
  WIRE_PROFILES,
  isBassId,
  isFretted,
} from './ids';

/** Handscore's cards, as its `instruments_list` sent them (the score crate's `InstrumentSpec`). */
const CARDS = GENERATIONS.instruments as unknown as InstrumentInfo[];

describe('the guitars and the basses by name (TASK-374, TASK-375)', () => {
  it('names each as its card does, in the cards’ order', () => {
    const fretted = CARDS.filter((card) => card.fretted !== null);
    expect(fretted.map((card) => card.asset)).toEqual([...GUITARS, ...BASSES]);
    for (const card of fretted) expect(FRETTED_NAMES[card.asset as never]).toBe(card.name);
    expect(fretted.filter((c) => c.family === 'basses').map((c) => c.asset)).toEqual([...BASSES]);
  });

  it('asks a guitar to play what its card says it can, and a bass nothing', () => {
    for (const card of CARDS.filter((c) => c.fretted !== null))
      expect(card.plays).toEqual(isBassId(card.asset) ? ['bass'] : [...GUITAR_PARTS]);
  });

  it('gives five strings to the bass guitars alone', () => {
    const five = CARDS.filter((card) => card.strings.includes(5)).map((card) => card.asset);
    expect(five).toEqual([...FIVE_STRINGERS]);
  });

  it('offers fret wire on exactly the necks the stage lets choose it, in its profiles and metals', () => {
    expect([...WIRE_NECKS]).toEqual(NECK_IDS.filter((id) => choosesWire(id)));
    expect([...WIRE_PROFILES]).toEqual([...PROFILE_IDS]);
    expect([...WIRE_METALS]).toEqual([...WIRE_MATERIALS]);
    // ⛔ What the header shows before a choice is the wire the neck is built with.
    for (const neck of WIRE_NECKS) expect(BUILT_WIRE[neck]).toBe(builtWire(neck).profile);
    expect(builtWire('electric').material).toBe(WIRE_METALS[0]);
  });

  it('knows a guitar or a bass from anything else', () => {
    expect(isFretted('muted')).toBe(true);
    expect(isFretted('uprightBass')).toBe(true);
    expect(isFretted('grand')).toBe(false);
    expect(isFretted('rock')).toBe(false);
    expect(isBassId('slapBass')).toBe(true);
    expect(isBassId('distortion')).toBe(false);
  });
});
