/**
 * Dots on the neck (owner instruction 50; roadmap TASK-314, TASK-335): every dot sits on its
 * string between wires f − 1 and f; in tempo each coming note's dot fades in over the lead
 * time and is lit on its beat; Wait mode shows the notes waited for, at the places the plan
 * plays them; a shape shows them all, and an exercise its whole shape;
 * with the hands off each note played names itself.
 */

import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import { recordSongs } from '../../score/test/guitars';
import { MM, NECKS, fretX, stringZ } from './layout';
import { keyName } from '../pianos/keys';
import { MOST_DOTS, dotPoint, dotX, dotsAt } from './dots';

describe('the dots on the neck (TASK-314)', () => {
  it('puts every dot on its string, between wires f − 1 and f (an open string’s by the nut)', () => {
    for (const id of ['guitar', 'nylon', 'electric'] as const) {
      const neck = NECKS[id];
      for (let s = 0; s < neck.strings; s++) {
        for (let fret = 0; fret <= neck.frets; fret++) {
          const at = dotPoint(neck, s, fret, new THREE.Vector3());
          const x = at.x / MM;
          if (fret === 0) expect(x).toBeLessThan(0);
          else {
            expect(x).toBeGreaterThan(fret > 1 ? fretX(neck.scaleMm, fret - 1) : 0);
            expect(x).toBeLessThan(fretX(neck.scaleMm, fret));
          }
          expect(at.z / MM).toBeCloseTo(stringZ(neck, s, Math.max(0, x)), 6);
          expect(dotX(neck, fret)).toBeCloseTo(x, 9);
        }
      }
    }
  });

  it('fades each coming note in over the lead time and lights it on its beat (tempo)', () => {
    const { song } = recordSongs().find((r) => r.name === 'trap electric:melody')!;
    const note = song.notes.find((n) => n.on > 1500 && n.fret > 0)!;
    const lead = 600;
    const at = (t: number) =>
      dotsAt(song, t, { mode: 'tempo', leadMs: lead }).find(
        (d) => d.string === note.string && d.fret === note.fret,
      );
    expect(at(note.on - lead - 5)).toBeUndefined();
    const early = at(note.on - lead * 0.75)!;
    const late = at(note.on - lead * 0.25)!;
    expect(early.opacity).toBeGreaterThan(0);
    expect(late.opacity).toBeGreaterThan(early.opacity);
    expect(late.lit).toBe(false);
    const on = at(note.on)!;
    expect(on.opacity).toBe(1);
    expect(on.lit).toBe(true);
    // Its finger inside it.
    expect(on.label).toBe(String(note.finger));
  });

  it('shows what Wait mode waits for, a whole shape, and each note’s name', () => {
    const next = [
      { string: 1, fret: 3, finger: 3 },
      { string: 2, fret: 2, finger: 2 },
      { string: 3, fret: 0, finger: 0 },
    ];
    const waiting = dotsAt(null, 0, { mode: 'wait', next });
    expect(waiting.map((d) => d.label)).toEqual(['3', '2', 'O']);
    expect(waiting.every((d) => d.opacity === 1 && !d.lit)).toBe(true);
    const shape = dotsAt(null, 0, { mode: 'shape', spots: next });
    expect(shape).toHaveLength(3);
    expect(shape.every((d) => d.opacity < 1)).toBe(true);
    const { song } = recordSongs().find((r) => r.name === 'trap guitar:chords')!;
    const first = song.notes.find((n) => n.on >= 0)!;
    const names = dotsAt(song, first.on + 1, { mode: 'names' });
    expect(
      names.some((d) => d.label === keyName([40, 45, 50, 55, 59, 64][first.string]! + first.fret)),
    ).toBe(true);
    expect(keyName(64)).toBe('E4');
    expect(keyName(40)).toBe('E2');
  });

  it('finds the places of the pitches Wait mode waits for, and shows an exercise’s whole shape', () => {
    const { song } = recordSongs().find((r) => r.name === 'trap electric:melody')!;
    const tuning = [40, 45, 50, 55, 59, 64];
    const pitch = (n: { string: number; fret: number }) => tuning[n.string]! + n.fret;
    const note = song.notes.find((n) => n.on > 1500 && n.fret > 0)!;
    // Waiting at the note: its own place (the plan's, of every place the pitch has).
    const next = dotsAt(song, note.on, { mode: 'next', pitches: [pitch(note)] });
    expect(next).toEqual([
      {
        string: note.string,
        fret: note.fret,
        finger: note.finger,
        label: String(note.finger),
        opacity: 1,
        lit: false,
      },
    ]);
    expect(dotsAt(song, note.on, { mode: 'next', pitches: [] })).toEqual([]);
    // The whole shape: each place the exercise plays once, or nothing when it is too many.
    const places = new Set(song.notes.map((n) => `${n.string}:${n.fret}:${n.finger}`));
    const whole = dotsAt(song, 0, { mode: 'whole' });
    if (places.size <= MOST_DOTS) {
      expect(whole).toHaveLength(places.size);
      expect(whole.every((d) => d.opacity < 1 && !d.lit)).toBe(true);
    } else expect(whole).toEqual([]);
    const scale = {
      ...song,
      notes: song.notes.filter((n) => n.on >= 0).slice(0, 6),
    };
    const six = new Set(scale.notes.map((n) => `${n.string}:${n.fret}:${n.finger}`));
    expect(dotsAt(scale, 0, { mode: 'whole' })).toHaveLength(six.size);
  });

  it('names every note played by hand, whatever the lesson shows', () => {
    const dots = dotsAt(null, 0, { mode: 'off' }, [{ string: 0, fret: 5, finger: 0, name: 'A2' }]);
    expect(dots).toEqual([{ string: 0, fret: 5, finger: 0, label: 'A2', opacity: 1, lit: true }]);
  });
});
