/**
 * The strings (PRD FR-065; roadmap TASK-080; owner instruction 79): a fretted note is pressed
 * down and in — the string's curve touches its wire's crown within 0.2 mm while the note is
 * held, at the height the wire's profile sets, and lies straight once it is let go; a plucked
 * string swings only over its sounding length, by its velocity, dying with its note; a muted
 * one barely moves; Reduce motion keeps the V and drops the swing.
 */

import { describe, expect, it } from 'vitest';

import { recordSongs } from '../../score/test/guitars';
import {
  NECKS,
  boardHeight,
  crownMm,
  fretX,
  stringPoint,
  stringZ,
  type FretProfile,
  type Neck,
} from './layout';
import { pressingAt, ringingAt } from './song';
import {
  DAMP_MS,
  MAX_AMPLITUDE_MM,
  RINGS,
  TIP_RING,
  WIRE_RING,
  amplitude,
  curveAt,
  songString,
  stringCurve,
  stringState,
} from './strings';

/** How far the curve's bottom is from wire `wire`'s crown under string `s` (mm). */
function crownGap(
  neck: Neck,
  s: number,
  curve: Float64Array,
  wire: number,
  profile: FretProfile | null,
) {
  const x = fretX(neck.scaleMm, wire);
  const crown = boardHeight(neck, stringZ(neck, s, x)) + crownMm(neck, profile);
  return curveAt(curve, x).y - neck.gaugesMm[s]! / 2 - crown;
}

/** How far the curve strays from the straight string as built, `lift` raised (mm, at its worst). */
function bend(neck: Neck, s: number, curve: Float64Array, lift: number): number {
  let worst = 0;
  for (let k = 0; k < RINGS; k++) {
    const x = curve[k * 3]!;
    const rest = stringPoint(neck, s, x);
    worst = Math.max(
      worst,
      Math.abs(curve[k * 3 + 1]! - rest[1] - lift),
      Math.abs(curve[k * 3 + 2]! - rest[2]),
    );
  }
  return worst;
}

describe('a string’s swing (PRD FR-065)', () => {
  it('is nothing before its stroke, grows with the velocity, and dies with its note', () => {
    expect(amplitude(100, -5, 500, false)).toBe(0);
    const soft = amplitude(40, 20, 800, false);
    const loud = amplitude(120, 20, 800, false);
    expect(loud).toBeGreaterThan(soft);
    expect(loud).toBeLessThanOrEqual(MAX_AMPLITUDE_MM);
    // Dying away: a long note rings longer than a short one.
    expect(amplitude(100, 300, 2000, false)).toBeGreaterThan(amplitude(100, 300, 400, false));
    expect(amplitude(100, 400, 800, false)).toBeLessThan(amplitude(100, 100, 800, false));
    // Damped within DAMP_MS of its end.
    expect(amplitude(100, 500 + DAMP_MS, 500, false)).toBe(0);
    expect(amplitude(100, 500 + DAMP_MS / 2, 500, false)).toBeGreaterThan(0);
  });

  it('barely moves a muted string', () => {
    for (const t of [5, 20, 60, 120]) {
      expect(amplitude(127, t, 500, true)).toBeLessThanOrEqual(0.15 * MAX_AMPLITUDE_MM);
      expect(amplitude(127, t, 500, true)).toBeLessThan(amplitude(127, t, 500, false) / 5);
    }
    expect(amplitude(127, 300, 1000, true)).toBeLessThan(0.01);
  });
});

describe('a fretted note pressed down and in (owner instruction 79)', () => {
  it('touches its wire’s crown within 0.2 mm while held, on every guitar the mock plays', () => {
    let checked = 0;
    for (const { name, id, song } of recordSongs()) {
      const neck = NECKS[id];
      const curve = new Float64Array(RINGS * 3);
      const state = stringState();
      for (const hold of song.allHolds) {
        if (hold.on < 0 || hold.on >= song.loopMs) continue;
        for (const s of hold.strings) {
          for (const u of [0.05, 0.5, 0.95]) {
            const t = hold.from + (hold.to - hold.from) * u;
            if (pressingAt(song, s, t) !== hold) continue;
            songString(song, s, t, false, state);
            expect(state.pressed).toBe(true);
            stringCurve(neck, s, state, neck.wire, curve);
            const gap = crownGap(neck, s, curve, state.wire, neck.wire);
            expect(Math.abs(gap), `${name}: string ${s} fret ${state.wire}`).toBeLessThanOrEqual(
              0.2,
            );
            // A V toward the board: the fingertip's point under the string as built.
            const tipX = curve[TIP_RING * 3]!;
            expect(curve[TIP_RING * 3 + 1]).toBeLessThan(stringPoint(neck, s, tipX)[1]);
            checked++;
          }
        }
      }
    }
    expect(checked).toBeGreaterThan(300);
  });

  it('touches the crown the fret wire sets, whichever profile the electric wears', () => {
    const neck = NECKS.electric;
    const state = { ...stringState(), pressed: true, tip: fretX(neck.scaleMm, 7) - 6, wire: 7 };
    const curve = new Float64Array(RINGS * 3);
    for (const profile of neck.wires) {
      for (let s = 0; s < neck.strings; s++) {
        stringCurve(neck, s, state, profile, curve);
        expect(Math.abs(crownGap(neck, s, curve, 7, profile))).toBeLessThanOrEqual(0.2);
      }
    }
  });

  it('lies straight once let go and still', () => {
    let checked = 0;
    for (const { id, song } of recordSongs()) {
      const neck = NECKS[id];
      const curve = new Float64Array(RINGS * 3);
      const state = stringState();
      for (const hold of song.allHolds) {
        if (hold.to < 0 || hold.to >= song.loopMs) continue;
        for (const s of hold.strings) {
          const t = hold.to + 1;
          if (pressingAt(song, s, t)) continue;
          // Let go: straight (its swing aside — still once its note is done).
          songString(song, s, t, true, state);
          expect(state.pressed).toBe(false);
          stringCurve(neck, s, state, neck.wire, curve);
          expect(bend(neck, s, curve, 0)).toBeLessThan(1e-9);
          const ringing = ringingAt(song, s, t + DAMP_MS + 1);
          if (!ringing || ringing.off + DAMP_MS < t + DAMP_MS + 1) {
            songString(song, s, t + DAMP_MS + 1, false, state);
            if (state.amp === 0 && !state.pressed) {
              stringCurve(neck, s, state, neck.wire, curve);
              expect(bend(neck, s, curve, 0)).toBeLessThan(1e-9);
            }
          }
          checked++;
        }
      }
    }
    expect(checked).toBeGreaterThan(100);
  });

  it('swings only over its sounding length: from the wire it is pressed onto to the saddle', () => {
    const neck = NECKS.guitar;
    const a = new Float64Array(RINGS * 3);
    const b = new Float64Array(RINGS * 3);
    const pressed = {
      pressed: true,
      tip: fretX(neck.scaleMm, 5) - 7,
      wire: 5,
      amp: 0.8,
      phase: 0,
      pull: 0,
    };
    stringCurve(neck, 1, pressed, neck.wire, a);
    stringCurve(neck, 1, { ...pressed, phase: Math.PI / 3 }, neck.wire, b);
    // Nut to wire: still, whatever the swing.
    for (let k = 0; k <= WIRE_RING; k++) {
      expect(a[k * 3 + 1]).toBe(b[k * 3 + 1]);
      expect(a[k * 3 + 2]).toBe(b[k * 3 + 2]);
    }
    // Wire to saddle: it moves, most in the middle, not at either end.
    const mid = WIRE_RING + Math.floor((RINGS - 1 - WIRE_RING) / 2);
    expect(Math.abs(a[mid * 3 + 2]! - b[mid * 3 + 2]!)).toBeGreaterThan(0.1);
    expect(a[(RINGS - 1) * 3 + 2]).toBe(b[(RINGS - 1) * 3 + 2]);
    // A shorter sounding length: the swing starts at the higher wire.
    expect(a[WIRE_RING * 3]).toBeCloseTo(fretX(neck.scaleMm, 5), 9);
  });

  it('keeps the V and drops the swing under Reduce motion', () => {
    const { id, song } = recordSongs().find((r) => r.name === 'trap guitar:chords')!;
    const neck = NECKS[id];
    const hold = song.allHolds.find((h) => h.on >= 0)!;
    const s = hold.tipString;
    const t = hold.on + 30;
    const moving = songString(song, s, t, false, stringState());
    const reduced = songString(song, s, t, true, stringState());
    expect(moving.amp).toBeGreaterThan(0);
    expect(reduced.amp).toBe(0);
    expect(reduced.pressed).toBe(true);
    const curve = new Float64Array(RINGS * 3);
    stringCurve(neck, s, reduced, neck.wire, curve);
    expect(Math.abs(crownGap(neck, s, curve, reduced.wire, neck.wire))).toBeLessThanOrEqual(0.2);
  });
});
