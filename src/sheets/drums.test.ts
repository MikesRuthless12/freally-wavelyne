/**
 * The drum sheet (PRD FR-140) on Wavelyne's input: a drum track's sheet (`track.ts`), each piece
 * on its line or space with its head, the hands stems up and the feet stems down, every hit headed.
 */
import { describe, expect, it } from 'vitest';

import GENERATIONS from '../score/test/ipc-generations.json';
import type { Arrangement, PlayedNote } from '../bindings/score';
import { drumKey, drumVoices } from './drums';
import { MUSIC_SCALE } from './engrave';
import { engraveSvg } from './engraver';
import { COLOURS, drumSheet, keysSheet, mapsOf, WORDS } from './test/tracks';
import { scoreInput, timeFor, trackInput } from './track';

const hit = (id: number, startTick: number, pitch: number): PlayedNote => ({
  id,
  startTick,
  lenTicks: 60,
  pitch,
  vel: 100,
  slideTo: null,
  slideMs: null,
});

const generated = (i: number) =>
  (GENERATIONS.records[i] as unknown as { playable: { arrangement: Arrangement } }).playable
    .arrangement;

const MAPS = mapsOf({ title: 'Drums' });

/** A drum track of `notes` engraved — with `sticking` under its notes, as the desk's pads print it. */
function engraveDrums(notes: PlayedNote[], sticking?: Map<number, string>) {
  const input = trackInput({ trackId: 'kit', sheet: drumSheet(notes) }, MAPS, WORDS, COLOURS);
  if (sticking) input.music.lines[0]!.sticking = sticking;
  const { pages, engraved } = engraveSvg(input);
  return { svg: pages.join('\n'), map: engraved };
}

describe('the drum sheet (PRD FR-140)', () => {
  it('puts each piece on its line or space, with its head and its voice', () => {
    const pieces = [
      35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 53, 55, 57, 59, 56,
    ];
    expect(Object.fromEntries(pieces.map((p) => [p, drumKey(p)]))).toMatchInlineSnapshot(`
      {
        "35": {
          "feet": true,
          "key": "f/4",
          "open": false,
        },
        "36": {
          "feet": true,
          "key": "f/4",
          "open": false,
        },
        "37": {
          "feet": false,
          "key": "c/5/cx",
          "open": false,
        },
        "38": {
          "feet": false,
          "key": "c/5",
          "open": false,
        },
        "39": {
          "feet": false,
          "key": "c/5/x",
          "open": false,
        },
        "40": {
          "feet": false,
          "key": "c/5",
          "open": false,
        },
        "41": {
          "feet": false,
          "key": "a/4",
          "open": false,
        },
        "42": {
          "feet": false,
          "key": "g/5/x",
          "open": false,
        },
        "43": {
          "feet": false,
          "key": "a/4",
          "open": false,
        },
        "44": {
          "feet": true,
          "key": "d/4/x",
          "open": false,
        },
        "45": {
          "feet": false,
          "key": "d/5",
          "open": false,
        },
        "46": {
          "feet": false,
          "key": "g/5/x",
          "open": true,
        },
        "47": {
          "feet": false,
          "key": "d/5",
          "open": false,
        },
        "48": {
          "feet": false,
          "key": "e/5",
          "open": false,
        },
        "49": {
          "feet": false,
          "key": "a/5/x",
          "open": false,
        },
        "50": {
          "feet": false,
          "key": "e/5",
          "open": false,
        },
        "51": {
          "feet": false,
          "key": "f/5/x",
          "open": false,
        },
        "53": {
          "feet": false,
          "key": "f/5/x",
          "open": false,
        },
        "55": {
          "feet": false,
          "key": "a/5/x",
          "open": false,
        },
        "56": {
          "feet": false,
          "key": "b/4/x",
          "open": false,
        },
        "57": {
          "feet": false,
          "key": "a/5/x",
          "open": false,
        },
        "59": {
          "feet": false,
          "key": "f/5/x",
          "open": false,
        },
      }
    `);
  });

  it('engraves each head where its line is: the kick in the bottom space, the crash on the ledger line above', () => {
    // One piece a beat apart, each its own column on the staff.
    const lines: [number, number][] = [
      [36, 1.5], // the kick: the bottom space
      [41, 2.5], // the floor tom: the second space
      [38, 3.5], // the snare: the third space
      [45, 4], // a tom on the fourth line
      [48, 4.5], // a tom in the fourth space
      [51, 5], // the ride: the top line
      [42, 5.5], // the hat: above the top line
      [49, 6], // the crash: the ledger line above
      [44, 0.5], // the pedal hat: below the staff
    ];
    const { map } = engraveDrums(lines.map(([pitch], i) => hit(i, i * 240, pitch)));
    const top = map.measures[0]!.top / MUSIC_SCALE + 8;
    for (const [i, [pitch, line]] of lines.entries()) {
      const head = map.heads.get(i)![0]!;
      // VexFlow's line 5 is the top line, 10 units a line apart; a head's box 6 units over it.
      const y = (head.y / MUSIC_SCALE + 6 - top) / 10;
      expect(y, `${pitch}`).toBeCloseTo(5 - line, 1);
    }
  });

  it('writes the hands stems up and the feet stems down, each voice with its rests', () => {
    const notes = [hit(0, 0, 36), hit(1, 0, 42), hit(2, 480, 42), hit(3, 960, 38), hit(4, 960, 42)];
    const { hands, feet } = drumVoices(notes, timeFor(MAPS, notes));
    const ids = (measures: typeof hands) =>
      measures.flatMap((m) => m.events.flatMap((e) => e.keys.flatMap((k) => k.ids)));
    expect(ids(hands).sort()).toEqual([1, 2, 3, 4]);
    expect(ids(feet)).toEqual([0]);
    // The kick a quarter, then the feet rest; a hit never held past its beat, never tied.
    expect(feet[0]!.events.map((e) => [e.value, e.keys.length > 0])).toEqual([
      ['q', true],
      ['q', false],
      ['h', false],
    ]);
    expect([...hands, ...feet].every((m) => m.events.every((e) => !e.tie))).toBe(true);
    const { svg } = engraveDrums(notes);
    expect(svg).toContain('vf-stem');
  });

  it('is every hit of the part, each with a head, and lit by the same ids', () => {
    const a = generated(2);
    const { map } = engraveDrums(a.drums!.notes);
    for (const note of a.drums!.notes) expect(map.heads.get(note.id), `${note.id}`).toBeDefined();
    expect([...map.heads.keys()].sort((x, y) => x - y)).toEqual(
      a.drums!.notes.map((n) => n.id).sort((x, y) => x - y),
    );
  });

  it('prints each note its hand and finger with finger numbers on', () => {
    const { svg } = engraveDrums(
      [hit(0, 0, 36), hit(1, 960, 38)],
      new Map([
        [0, 'L1'],
        [1, 'R2'],
      ]),
    );
    expect(svg).toContain('>L1<');
    expect(svg).toContain('>R2<');
  });

  it("is the score's last staff, whatever order the tracks come in", () => {
    const a = generated(2);
    const drums = { trackId: 'kit', sheet: drumSheet(a.drums!.notes) };
    const keys = { trackId: 'keys', sheet: keysSheet(a.parts[0]!.notes) };
    const { lines } = scoreInput([drums, keys], MAPS, WORDS, COLOURS).music;
    expect(lines.map((line) => line.kind)).toEqual(['melody', 'drums']);
  });
});
