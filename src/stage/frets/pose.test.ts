/**
 * The fretting hand on the real `hands.glb` and the real necks (PRD FR-060, FR-068; roadmap
 * TASK-079): at every note's onset its fingertip is within 3 mm of the point just behind its
 * wire, on its string, pressing the string onto the crown at the profile's height — over every
 * guitar plan the core wrote for the mock's records — and the pose is a pure function of the
 * moment, quick enough for a frame.
 */

import * as THREE from 'three';
import { beforeAll, describe, expect, it } from 'vitest';

import { recordSongs } from '../../score/test/guitars';
import { parseHands } from '../../score/test/models';
import type { HandDriver } from '../hands/pose';
import { FINGERS } from '../hands/rig';
import { NECKS, PROFILES, boardHeight, fretX, stringZ, type FretProfile } from './layout';
import { HOLDINGS, holdMatrix } from './load';
import {
  FRET_FINGERS,
  FRET_THUMB_LIMITS,
  fretContact,
  fretDriver,
  fretReport,
  poseFrettingHand,
} from './pose';
import { PRESS_SINK } from './strings';
import { pressBack, tipX } from './song';
import { THUMB_LIMITS } from '../hands/ik';

let left: HandDriver;

beforeAll(async () => {
  left = fretDriver((await parseHands()).left);
});

describe('the fingertip on its fret (PRD FR-060, FR-068)', () => {
  it('presses just behind its wire — a third of the fret back, 8 mm at most — onto the crown', () => {
    for (const id of ['guitar', 'nylon', 'electric'] as const) {
      const neck = NECKS[id];
      for (let fret = 1; fret <= neck.frets; fret++) {
        const back = pressBack(neck, fret);
        const wire = fretX(neck.scaleMm, fret);
        const before = fret > 1 ? fretX(neck.scaleMm, fret - 1) : 0;
        expect(back).toBeLessThanOrEqual(8);
        expect(back).toBeCloseTo(Math.min(8, (wire - before) / 3), 9);
        for (const profile of neck.wires) {
          const at = fretContact(neck, 2, wire - back, profile, new THREE.Vector3());
          const z = stringZ(neck, 2, wire - back);
          // The string's top: the crown's height less the press, the board's radius, its gauge.
          const crown = PROFILES[profile].heightMm;
          const top = boardHeight(neck, z) + crown * (1 - PRESS_SINK) + neck.gaugesMm[2]!;
          expect(at.y * 1000).toBeCloseTo(top, 6);
          // On tall wire it still clears the wood: the string's bottom stays over the board.
          expect(at.y * 1000 - neck.gaugesMm[2]!).toBeGreaterThan(boardHeight(neck, z));
        }
      }
    }
  });

  it('is within 3 mm of its target at every onset, on every guitar the mock plays', () => {
    let checked = 0;
    for (const { name, id, song } of recordSongs()) {
      const neck = NECKS[id];
      const world = holdMatrix(HOLDINGS[id]);
      const report = fretReport();
      const goal = new THREE.Vector3();
      for (const hold of song.allHolds) {
        // The loop's own pass; a slide's onset is its last wire's crossing (legato.test.ts).
        if (hold.on < 0 || hold.on >= song.loopMs || hold.technique === 'slide') continue;
        const finger = FRET_FINGERS[hold.finger]!;
        poseFrettingHand(song, hold.on, left, world, neck.wire, report);
        fretContact(neck, hold.tipString, tipX(neck, hold, hold.on), neck.wire, goal);
        const at = report.pads[finger].at;
        const miss = Math.hypot(
          at[0]! - goal.x * 1000,
          at[1]! - goal.y * 1000,
          at[2]! - goal.z * 1000,
        );
        expect(
          miss,
          `${name}: fret ${hold.fret} string ${hold.tipString} ${finger}`,
        ).toBeLessThanOrEqual(3);
        expect(report.pads[finger].pressing).toBe(true);
        checked++;
      }
    }
    expect(checked).toBeGreaterThan(150);
  });

  it('lands 60–120 ms before its note where it has the time, and holds it till the note ends', () => {
    for (const { song } of recordSongs()) {
      for (const holds of Object.values(song.holds)) {
        holds.forEach((hold, i) => {
          const lead = hold.on - hold.from;
          if (hold.technique === 'hammer' || hold.technique === 'slide') return;
          const free = i > 0 ? hold.on - holds[i - 1]!.to : Infinity;
          if (free >= 120 + 70) expect(lead).toBeGreaterThanOrEqual(60);
          expect(lead).toBeLessThanOrEqual(120);
          // Let go with its note — a little sooner only for a change with no time.
          const last = Math.max(...hold.notes.map((n) => n.off));
          expect(hold.to).toBeLessThanOrEqual(last + 1e-6);
          expect(last - hold.to).toBeLessThanOrEqual(60 + 1e-6);
        });
      }
    }
  });

  it('is the same pose at the same moment however it was reached', () => {
    const { id, song } = recordSongs().find((r) => r.name.includes('electric:melody'))!;
    const world = holdMatrix(HOLDINGS[id]);
    const at = (t: number) => {
      poseFrettingHand(song, t, left, world, NECKS[id].wire);
      return left.rig.fingers.index.bones.map((b) =>
        b.quaternion.toArray().map((v) => v.toFixed(9)),
      );
    };
    const t = song.loopMs * 0.37;
    const first = JSON.stringify(at(t));
    at(song.loopMs * 0.9);
    at(12);
    expect(JSON.stringify(at(t))).toBe(first);
  });

  it('poses in well under 4 ms a frame', () => {
    const { id, song } = recordSongs().find((r) => r.name.includes('electric:melody'))!;
    const world = holdMatrix(HOLDINGS[id]);
    poseFrettingHand(song, 0, left, world, NECKS[id].wire);
    const frames = 240;
    const started = performance.now();
    for (let k = 0; k < frames; k++)
      poseFrettingHand(song, (k * 1000) / 60, left, world, NECKS[id].wire);
    expect((performance.now() - started) / frames).toBeLessThan(4);
  });

  it('gives the fretting thumb its own limits, the piano’s untouched', () => {
    expect(left.fingers.thumb.chain.limits).toBe(FRET_THUMB_LIMITS);
    expect(THUMB_LIMITS.base.max).toBeLessThan(FRET_THUMB_LIMITS.base.max);
    for (const f of FINGERS) expect(left.fingers[f].chain.limits).toBeDefined();
  });

  it('presses the crown the wire switch sets: taller wire, higher fingertip', () => {
    const neck = NECKS.electric;
    const heights = (['vintage', 'narrowTall', 'mediumJumbo', 'jumbo'] as FretProfile[]).map(
      (p) => fretContact(neck, 3, 200, p, new THREE.Vector3()).y,
    );
    expect(heights[1]).toBeGreaterThan(heights[0]!);
    expect(heights[3]).toBeCloseTo(heights[1]!, 9);
    expect(heights[2]).toBeLessThan(heights[0]!);
  });
});
