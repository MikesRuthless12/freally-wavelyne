/**
 * The picking hand and the pick on the real `hands.glb` and the real necks (PRD FR-059,
 * FR-060, FR-065; roadmap TASK-079): at every string's own onset the pick's tip — or the
 * plucking finger's pad — is in that string's plucking zone; a missed strum swings through
 * clear of the strings; legato notes are never picked; the muted guitar's palm rests on the
 * strings by the saddle; and the pick is held between the thumb and the curled index finger.
 */

import * as THREE from 'three';
import { beforeAll, describe, expect, it } from 'vitest';

import type { StageSong } from '../input';
import { recordSongs } from '../../score/test/guitars';
import { parseHands } from '../../score/test/models';
import type { HandDriver } from '../hands/pose';
import { NECKS, palmMuteZone, pluckZone, stringPoint, stringZ } from './layout';
import { HOLDINGS, holdMatrix } from './load';
import {
  MISSED_MM,
  PALM_LIFT_MM,
  PICK_GRIP,
  PICK_TIP,
  fingerstyle,
  pickFrame,
  pickLine,
  pickReport,
  posePickingHand,
} from './pick';
import { fretDriver } from './pose';
import { guitarSong } from './song';

const BY = { p: 'thumb', i: 'index', m: 'middle', a: 'ring' } as const;
/** A string's plucking zone across and over it (mm): the pick or pad passes through its middle. */
const ACROSS_MM = 2.5;
const OVER_MM = 2.5;

let right: HandDriver;

beforeAll(async () => {
  right = fretDriver((await parseHands()).right);
});

describe('the picking hand (PRD FR-059, FR-060)', () => {
  it('strikes each string in its plucking zone on that string’s own onset, every guitar the mock plays', () => {
    let checked = 0;
    const pick = new THREE.Matrix4();
    for (const { name, id, song } of recordSongs()) {
      const neck = NECKS[id];
      const world = holdMatrix(HOLDINGS[id]);
      const report = pickReport();
      const fingers = fingerstyle(song);
      for (const stroke of song.strokes) {
        stroke.strings.forEach((s, k) => {
          const t = stroke.hits[k]!;
          if (t < 0 || t >= song.loopMs) return;
          posePickingHand(song, t, right, world, pick, report);
          const zone = pluckZone(neck, s);
          const at = fingers ? report.pads[BY[stroke.by as keyof typeof BY]] : report.tip;
          const what = `${name}: ${stroke.by} ${stroke.direction} string ${s}`;
          expect(Math.abs(at[0]! - zone[0]), what).toBeLessThanOrEqual(neck.pluckHalfMm);
          expect(Math.abs(at[2]! - zone[2]), what).toBeLessThanOrEqual(ACROSS_MM);
          expect(Math.abs(at[1]! - zone[1]), what).toBeLessThanOrEqual(OVER_MM);
          checked++;
        });
      }
    }
    expect(checked).toBeGreaterThan(400);
  });

  it('crosses a strum’s strings in their order, each at its own onset 8–25 ms apart', () => {
    const { id, song } = recordSongs().find((r) => r.name === 'trap guitar:chords')!;
    const line = pickLine(song);
    const tip = new THREE.Vector3();
    const strum = song.strokes.find((s) => s.strings.length >= 4 && s.at >= 0)!;
    const gaps = strum.hits.slice(1).map((h, k) => h - strum.hits[k]!);
    for (const gap of gaps) {
      expect(gap).toBeGreaterThanOrEqual(8);
      expect(gap).toBeLessThanOrEqual(25);
    }
    strum.strings.forEach((s, k) => {
      pickFrame(line, strum.hits[k]!, new THREE.Matrix4(), tip);
      expect(tip.z).toBeCloseTo(stringZ(NECKS[id], s, line.x), 6);
    });
  });

  it('swings a missed strum through above the strings, touching none', () => {
    const base = recordSongs().find((r) => r.name === 'trap guitar:chords')!;
    // Every other down-strum missed: the hand keeps its pendulum over the strings.
    const loaded: StageSong = structuredClone(base.loaded);
    loaded.handPlan.strokes = loaded.handPlan.strokes.map((s, i) =>
      i % 2 ? { ...s, strings: [], notes: [], offsets: [] } : s,
    );
    const song = guitarSong(loaded, base.id);
    const line = pickLine(song);
    const tip = new THREE.Vector3();
    const neck = NECKS[base.id];
    const missed = song.strokes.filter((s) => s.strings.length === 0 && s.at >= 0);
    expect(missed.length).toBeGreaterThan(0);
    for (const stroke of missed) {
      pickFrame(line, stroke.at, new THREE.Matrix4(), tip);
      for (let s = 0; s < neck.strings; s++) {
        const top = stringPoint(neck, s, line.x)[1] + neck.gaugesMm[s]! / 2;
        expect(tip.y - top).toBeGreaterThanOrEqual(MISSED_MM - 2);
      }
    }
  });

  it('never picks a legato note: no stroke reaches its string at its onset', () => {
    const { id, song } = recordSongs().find((r) => r.name === 'trap electric:melody')!;
    const legato = song.notes.filter(
      (n) => n.technique !== 'pick' && n.on >= 0 && n.on < song.loopMs,
    );
    expect(legato.length).toBeGreaterThan(0);
    const line = pickLine(song);
    const tip = new THREE.Vector3();
    for (const note of legato) {
      // No stroke names it…
      expect(song.strokes.some((s) => s.notes.includes(note.id) && s.at >= 0)).toBe(false);
      // …and the pick is not on its string then (±30 ms).
      for (const dt of [-30, 0, 30]) {
        pickFrame(line, note.on + dt, new THREE.Matrix4(), tip);
        const centre = stringPoint(NECKS[id], note.string, line.x);
        const on = Math.abs(tip.z - centre[2]) < 1 && Math.abs(tip.y - centre[1]) < 1;
        const struck = song.strokes.some((s) =>
          s.hits.some((h, k) => s.strings[k] === note.string && Math.abs(h - (note.on + dt)) < 2),
        );
        if (!struck) expect(on).toBe(false);
      }
    }
  });

  it('rests the muted guitar’s palm on the strings just ahead of the saddle, every frame', () => {
    const zone = palmMuteZone(NECKS.electric);
    for (const { name, song } of recordSongs().filter((r) => r.asset === 'muted')) {
      const report = pickReport();
      for (let t = 0; t < song.loopMs; t += 1000 / 60) {
        posePickingHand(song, t, right, new THREE.Matrix4(), new THREE.Matrix4(), report);
        expect(Math.abs(report.palm[0]! - zone[0]), name).toBeLessThan(8);
        expect(report.palm[1]! - zone[1], name).toBeCloseTo(PALM_LIFT_MM, 1);
      }
    }
  });

  it('holds the pick between the thumb’s pad and the curled index finger, its tip toward the strings', () => {
    const { id, song } = recordSongs().find((r) => r.name === 'trap guitar:chords')!;
    const pick = new THREE.Matrix4();
    const report = pickReport();
    posePickingHand(song, song.strokes[0]!.at, right, new THREE.Matrix4(), pick, report);
    const centre = new THREE.Vector3().setFromMatrixPosition(pick);
    for (const finger of ['thumb', 'index'] as const) {
      const pad = new THREE.Vector3(...report.pads[finger]).multiplyScalar(0.001);
      expect(pad.distanceTo(centre) * 1000, finger).toBeLessThan(4);
    }
    // The tip points into the strings (the neck's −y), the grip's middle back up the pick.
    const tipDir = new THREE.Vector3().setFromMatrixColumn(pick, 2).negate();
    expect(tipDir.y).toBeLessThan(-0.9);
    expect(PICK_TIP).toBeCloseTo(0.017, 6);
    expect(PICK_GRIP.z.y).toBe(1);
    expect(NECKS[id]).toBeDefined();
  });

  it('plays the classical fingerstyle, never with a pick', () => {
    const { song } = recordSongs().find((r) => r.name === 'trap nylon:chords')!;
    expect(fingerstyle(song)).toBe(true);
    const report = pickReport();
    const holding = posePickingHand(
      song,
      0,
      right,
      new THREE.Matrix4(),
      new THREE.Matrix4(),
      report,
    );
    expect(holding).toBe(false);
    expect(report.mode).toBe('fingers');
  });
});
