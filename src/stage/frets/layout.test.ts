import { describe, expect, it } from 'vitest';

import {
  actionAt,
  acrossAt,
  boardHeight,
  boardWidth,
  crownMm,
  fretX,
  fretsOf,
  NECKS,
  PROFILES,
  saddleX,
  slapZone,
  stringBottom,
  stringLift,
  stringNut,
  stringPoint,
  stringSaddle,
  stringZ,
  thumbAnchorZone,
  thumbRestZone,
} from './layout';

describe('the necks (PRD FR-056, FR-068)', () => {
  it('put fret n at L − L / 2^(n/12): the 12th halves the string, the 24th leaves a quarter', () => {
    expect(fretX(645, 0)).toBe(0);
    expect(fretX(645, 12)).toBeCloseTo(322.5, 9);
    expect(fretX(648, 24)).toBeCloseTo(486, 9);
    // Each fret leaves 2^(-1/12) of the string the one before it left.
    for (let n = 1; n <= 22; n++) {
      expect((648 - fretX(648, n)) / (648 - fretX(648, n - 1))).toBeCloseTo(2 ** (-1 / 12), 12);
    }
    // The 1st fret of a 645 mm scale: 36.20 mm from the nut.
    expect(fretX(645, 1)).toBeCloseTo(36.2, 1);
  });

  it('give every neck its frets, and string 0 to the bass side', () => {
    for (const neck of Object.values(NECKS)) {
      const top = neck.strings - 1;
      expect(fretsOf(neck)).toHaveLength(neck.frets);
      if (neck.wire !== null) expect(neck.wires).toContain(neck.wire);
      expect(stringNut(neck, 0)[2]).toBeCloseTo((neck.side * neck.spreadMm.nut) / 2, 9);
      expect(stringSaddle(neck, top)[2]).toBeCloseTo((-neck.side * neck.spreadMm.saddle) / 2, 9);
      expect(stringSaddle(neck, 0)[0]).toBe(saddleX(neck, 0));
      expect(stringZ(neck, 0, 0) - stringZ(neck, 1, 0)).toBeCloseTo(
        (neck.side * neck.spreadMm.nut) / top,
        9,
      );
    }
  });

  it('string the upright as a double bass: its E toward −z, every other neck’s string 0 toward +z', () => {
    for (const [id, neck] of Object.entries(NECKS))
      expect(neck.side, id).toBe(id === 'uprightBass' ? -1 : 1);
    expect(stringZ(NECKS.uprightBass, 0, 0)).toBeCloseTo(-15.5, 9);
    expect(stringZ(NECKS.uprightBass, 3, 1060)).toBeCloseTo(42.5, 9);
  });

  it('count each neck’s strings from its gauges: six on a guitar, four or five on a bass', () => {
    const counts = Object.fromEntries(Object.entries(NECKS).map(([id, n]) => [id, n.strings]));
    expect(counts).toEqual({
      guitar: 6,
      nylon: 6,
      electric: 6,
      pluckBass: 4,
      pluckBass5: 5,
      uprightBass: 4,
      rock: 6,
    });
    for (const neck of Object.values(NECKS)) {
      expect(neck.wound).toHaveLength(neck.strings);
      expect(neck.compensationMm).toHaveLength(neck.strings);
    }
  });

  it('set each string its action at the nut and at the 12th fret, above the crown', () => {
    for (const neck of Object.values(NECKS)) {
      for (let s = 0; s < neck.strings; s++) {
        expect(actionAt(neck, s, 0)).toBeCloseTo(acrossAt(neck, neck.nutActionMm, s), 9);
        expect(actionAt(neck, s, fretX(neck.scaleMm, 12))).toBeCloseTo(
          acrossAt(neck, neck.actionMm, s),
          9,
        );
      }
    }
  });

  it('keep every string on the board and clear of every fret (2.5 mm from the edge, 0.2 above)', () => {
    for (const neck of Object.values(NECKS)) {
      for (let s = 0; s < neck.strings; s++)
        for (const x of fretsOf(neck)) {
          expect(actionAt(neck, s, x)).toBeGreaterThan(0.2);
          const room =
            boardWidth(neck, x) / 2 - Math.abs(stringZ(neck, s, x)) - neck.gaugesMm[s]! / 2;
          expect(room).toBeGreaterThanOrEqual(2.5);
        }
    }
  });

  it('lift the strings by the crown a wire adds over the neck’s own', () => {
    expect(stringLift(NECKS.electric, 'mediumJumbo')).toBe(0);
    expect(stringLift(NECKS.electric, 'jumbo')).toBeCloseTo(0.49, 9);
    expect(stringLift(NECKS.electric, 'vintage')).toBeCloseTo(0.18, 9);
    expect(stringLift(NECKS.guitar, 'vintage')).toBe(0);
    expect(PROFILES.narrowTall).toEqual({ widthMm: 2.29, heightMm: 1.4 });
    expect(stringLift(NECKS.rock, 'mediumJumbo')).toBeCloseTo(-0.49, 9);
  });

  it('leave a fretless neck without wire: no crown, its strings stopped on the board', () => {
    const neck = NECKS.uprightBass;
    expect(neck.wire).toBeNull();
    expect(neck.wires).toEqual([]);
    for (const profile of [null, 'jumbo'] as const) {
      expect(crownMm(neck, profile)).toBe(0);
      expect(stringLift(neck, profile)).toBe(0);
    }
    expect(crownMm(NECKS.electric, 'jumbo')).toBe(1.4);
    // Its action is above the board itself.
    const x = fretX(neck.scaleMm, 12);
    expect(stringBottom(neck, 0, x) - boardHeight(neck, stringZ(neck, 0, x))).toBeCloseTo(4.6, 9);
  });

  it('mark a bass guitar’s slap zone and thumb rest, and the upright’s thumb anchor', () => {
    const bass = NECKS.pluckBass;
    // The thumb slaps over the board's end, 264 mm before the scale length.
    expect(slapZone(bass, 0)).toEqual(stringPoint(bass, 0, 600));
    expect(slapZone(NECKS.electric, 0)).toBeNull();
    // The rest beside the E string, level with its bottom.
    const [x, y, z] = thumbRestZone(bass)!;
    expect(x).toBe(750);
    expect(y).toBeCloseTo(stringBottom(bass, 0, 750), 9);
    expect(z - stringZ(bass, 0, 750)).toBeCloseTo(13, 9);
    expect(thumbRestZone(NECKS.uprightBass)).toBeNull();
    // The upright's on its board's bass edge.
    const upright = NECKS.uprightBass;
    const [ax, , az] = thumbAnchorZone(upright)!;
    expect(ax).toBe(830);
    // On its E string's side (−z: the upright is strung as a double bass).
    expect(az).toBeCloseTo(-boardWidth(upright, 830) / 2, 9);
    expect(thumbAnchorZone(bass)).toBeNull();
  });
});
