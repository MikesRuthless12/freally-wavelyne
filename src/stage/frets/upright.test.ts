/**
 * The upright bass on the real `hands.glb` and the real `uprightBass.glb` (PRD FR-059, FR-060,
 * FR-065; roadmap TASK-094, TASK-315, TASK-335): standing on its endpin's tip on the floor, held
 * by the hands alone; fretless — each fingertip stops its string on the board at the note's own
 * 12-TET place, the string touching the board there while it is held, the hand in 1-2-4 all the
 * way; plucked pizzicato by the side of the index near the end of the board, the thumb anchored
 * on the board's E edge; a lesson's dots on the board at the notes' places; a click on a string
 * plucking the nearest place — every pose quick enough for a frame.
 */

import * as THREE from 'three';
import { beforeAll, describe, expect, it, vi } from 'vitest';

import { parseGuitar, recordSongs, type RecordSong } from '../../score/test/guitars';
import { parseHands } from '../../score/test/models';
import type { HandDriver } from '../hands/pose';
import { fretAt, guitarAt } from '../guitars/play';
import {
  ENDPIN_TIP_NODE,
  NECKS,
  boardHeight,
  fretX,
  pluckZone,
  stringPoint,
  stringZ,
  thumbAnchorZone,
} from './layout';
import { HOLDINGS, holdMatrix } from './load';
import { dotPoint, dotX, dotsAt, NeckDots } from './dots';
import { pickMode, pickReport, posePickingHand } from './pick';
import { FRET_FINGERS, fretContact, fretDriver, fretReport, poseFrettingHand } from './pose';
import { positionOf, pressX, stopAt, tipX, type GuitarSong, type Hold } from './song';
import { curveAt, songString, stringCurve, stringState, RINGS } from './strings';

const FRAME = 1000 / 60;
const neck = NECKS.uprightBass;
const world = holdMatrix(HOLDINGS.uprightBass);

let left: HandDriver;
let right: HandDriver;
let uprights: RecordSong[];

beforeAll(async () => {
  const hands = await parseHands();
  left = fretDriver(hands.left);
  right = fretDriver(hands.right);
  uprights = recordSongs('basses').filter((r) => r.id === 'uprightBass');
});

/** Whether `hold`'s hand is still carried by one of the plan's glides as it lands (bass.test.ts). */
const afterGlide = (song: GuitarSong, hold: Hold) =>
  song.allHolds.some(
    (g) =>
      g !== hold &&
      g.glideTo !== null &&
      g.path.length > 1 &&
      g.path[0]!.at < hold.on &&
      g.path[g.path.length - 1]!.at + 160 > hold.from,
  );

describe('the upright, standing (TASK-094)', () => {
  it('stands on its endpin’s tip on the floor, nothing of it below the floor', async () => {
    const model = await parseGuitar('uprightBass');
    model.root.updateMatrixWorld(true);
    const tip = model.guitar.getObjectByName(ENDPIN_TIP_NODE)!;
    const at = tip.getWorldPosition(new THREE.Vector3());
    expect(Math.abs(at.y)).toBeLessThan(0.0005);
    const box = new THREE.Box3().setFromObject(model.guitar);
    expect(box.min.y).toBeGreaterThan(-0.001);
    // Leaning back toward the player: the nut over the endpin's tip, nearer the player, at a
    // standing player's head (1.5–1.8 m), the board's end at the hips.
    const nut = model.guitar.getObjectByName('nut')!.getWorldPosition(new THREE.Vector3());
    expect(nut.y).toBeGreaterThan(1.5);
    expect(nut.y).toBeLessThan(1.8);
    expect(nut.z).toBeGreaterThan(at.z);
    // The music stand clear of it: its feet and desk beside the bass's lower bouts.
    const body = new THREE.Box3().setFromObject(model.guitar.getObjectByName('body')!);
    const stand = new THREE.Box3().setFromObject(model.stand);
    expect(stand.min.x).toBeGreaterThan(body.max.x);
  });

  it('is fretless: each place is the note’s own (12-TET), stopped at the fingertip', () => {
    for (let n = 1; n <= neck.frets; n++) {
      expect(pressX(neck, n)).toBeCloseTo(fretX(neck.scaleMm, n), 9);
      // A fingertip a little either side of a place still sounds it; halfway, the next.
      const at = fretX(neck.scaleMm, n);
      expect(stopAt(neck, at + 2)).toBe(n);
      expect(stopAt(neck, at - 2)).toBe(n);
      expect(fretAt(neck, at + 2)).toBe(n);
    }
    // Past the board's end, off it: the open string.
    expect(fretAt(neck, (neck.boardEndMm ?? 0) + 5)).toBe(0);
    // 1-2-4 everywhere: the little finger two places above the index, high or low.
    expect(positionOf('uprightBass', 3, 4)).toBe(1);
    expect(positionOf('uprightBass', 12, 4)).toBe(10);
  });
});

describe('the upright’s fretting hand (TASK-094)', () => {
  it('stops each string within 3 mm of its 12-TET place at every onset frame', () => {
    let checked = 0;
    for (const { name, song } of uprights) {
      const report = fretReport();
      const goal = new THREE.Vector3();
      for (const hold of song.allHolds) {
        if (hold.on < 0 || hold.on >= song.loopMs || hold.technique === 'slide') continue;
        if (afterGlide(song, hold)) continue;
        const t = Math.ceil(hold.on / FRAME) * FRAME;
        if (t >= hold.to) continue;
        const finger = FRET_FINGERS[hold.finger]!;
        poseFrettingHand(song, t, left, world, null, report);
        const x = tipX(neck, hold, t);
        if (!hold.path.length) expect(x).toBeCloseTo(fretX(neck.scaleMm, hold.fret), 9);
        fretContact(neck, hold.tipString, x, null, goal);
        const at = report.pads[finger].at;
        const miss = Math.hypot(
          at[0]! - goal.x * 1000,
          at[1]! - goal.y * 1000,
          at[2]! - goal.z * 1000,
        );
        expect(miss, `${name}: place ${hold.fret} string ${hold.tipString}`).toBeLessThanOrEqual(3);
        expect(report.pads[finger].pressing).toBe(true);
        checked++;
      }
    }
    expect(checked).toBeGreaterThan(30);
  });

  it('presses the string onto the board itself while it is held (within 0.2 mm), the V meeting the board there', () => {
    const state = stringState();
    const curve = new Float64Array(RINGS * 3);
    let checked = 0;
    for (const { song } of uprights) {
      for (const hold of song.allHolds) {
        if (hold.on < 0 || hold.on >= song.loopMs) continue;
        for (const t of [hold.on + 1, (hold.on + hold.to) / 2]) {
          if (t >= hold.to) continue;
          const s = hold.tipString;
          songString(song, s, t, false, state);
          if (!state.pressed) continue;
          stringCurve(neck, s, state, null, curve);
          const z = stringZ(neck, s, state.tip);
          const bottom = curveAt(curve, state.tip).y - neck.gaugesMm[s]! / 2;
          expect(Math.abs(bottom - boardHeight(neck, z))).toBeLessThanOrEqual(0.2);
          // The swing only beyond the fingertip: nut to tip, still (it barely moves there).
          const before = curveAt(curve, state.tip * 0.5);
          expect(Math.abs(before.z - stringZ(neck, s, state.tip * 0.5))).toBeLessThan(1e-6);
          checked++;
        }
      }
    }
    expect(checked).toBeGreaterThan(40);
  });

  it('wraps the thumb behind the neck', () => {
    const { song } = uprights[0]!;
    const report = fretReport();
    poseFrettingHand(song, song.loopMs / 3, left, world, null, report);
    // Toward the neck's back (42–46 mm deep): well below the board's face.
    expect(report.pads.thumb.at[1]).toBeLessThan(-25);
  });
});

describe('the upright’s pizzicato (TASK-094)', () => {
  it('plucks with the side of the index (or the middle) near the end of the board, on each onset', () => {
    let checked = 0;
    for (const { name, song } of uprights) {
      expect(pickMode(song)).toBe('pizzicato');
      const report = pickReport();
      for (const stroke of song.strokes) {
        const t = stroke.hits[0]!;
        if (t < 0 || t >= song.loopMs) continue;
        posePickingHand(song, t, right, world, new THREE.Matrix4(), report);
        expect(report.mode).toBe('pizzicato');
        const s = stroke.strings[0]!;
        const zone = pluckZone(neck, s);
        const side = report.sides[stroke.by === 'm' ? 'middle' : 'index'];
        const what = `${name}: ${stroke.by} string ${s}`;
        expect(Math.abs(side[0]! - zone[0]), what).toBeLessThanOrEqual(neck.pluckHalfMm);
        expect(Math.abs(side[1]! - zone[1]), what).toBeLessThanOrEqual(2.5);
        expect(Math.abs(side[2]! - zone[2]), what).toBeLessThanOrEqual(2.5);
        checked++;
      }
    }
    expect(checked).toBeGreaterThan(40);
  });

  it('pulls the string across toward the E string, the thumb anchored by the E string', () => {
    const { song } = uprights[0]!;
    const report = pickReport();
    const anchor = thumbAnchorZone(neck)!;
    const stroke = song.strokes.find((s) => s.at >= 0 && s.strings[0]! > 0)!;
    const at = stroke.hits[0]!;
    // Planted on the G side of its string just before, through it toward the E side after.
    posePickingHand(song, at - 6, right, world, new THREE.Matrix4(), report);
    const z = stringZ(neck, stroke.strings[0]!, report.sides.index[0]!);
    const before = report.sides.index[2]! - z;
    posePickingHand(song, at + 25, right, world, new THREE.Matrix4(), report);
    const after = report.sides.index[2]! - z;
    expect(before).toBeGreaterThan(0);
    expect(after).toBeLessThan(before);
    // The thumb anchored on the board's E edge while the E string is plucked, on the E string
    // while a higher one is — as near as the hand lets it.
    let anchored = 0;
    for (const { song: each } of uprights)
      for (const s of each.strokes) {
        if (s.hits[0]! < 0 || s.hits[0]! >= each.loopMs) continue;
        posePickingHand(each, s.hits[0]!, right, world, new THREE.Matrix4(), report);
        const thumb = report.pads.thumb;
        const on = s.strings[0] === 0 ? anchor : stringPoint(neck, 0, anchor[0]);
        const lift = s.strings[0] === 0 ? 0 : neck.gaugesMm[0]! / 2;
        expect(
          Math.hypot(thumb[0]! - on[0], thumb[1]! - on[1] - lift, thumb[2]! - on[2]),
          `string ${s.strings[0]}`,
        ).toBeLessThanOrEqual(12);
        anchored++;
      }
    expect(anchored).toBeGreaterThan(40);
  });

  it('poses each hand in well under 4 ms a frame', () => {
    const { song } = uprights[0]!;
    const pick = new THREE.Matrix4();
    poseFrettingHand(song, 0, left, world, null);
    posePickingHand(song, 0, right, world, pick);
    const frames = 240;
    let started = performance.now();
    for (let k = 0; k < frames; k++) poseFrettingHand(song, (k * 1000) / 60, left, world, null);
    expect((performance.now() - started) / frames).toBeLessThan(4);
    started = performance.now();
    for (let k = 0; k < frames; k++) posePickingHand(song, (k * 1000) / 60, right, world, pick);
    expect((performance.now() - started) / frames).toBeLessThan(4);
  });
});

describe('the upright in a lesson, and by hand (TASK-315, TASK-335)', () => {
  // ⚠ Handscore's first case here — the bass course is a fretted lesson's (`inGuitarLesson`) —
  // tested its lessons' store, not the stage, and comes with the lessons in Phase M5
  // (`LEFT-FOR-M4.md` names it). The dots it would show are the stage's, and stay below.
  it('puts each coming note’s dot on the board at its own place (no wires to sit between), upright to read', () => {
    const { song } = uprights[0]!;
    const note = song.notes.find((n) => n.fret > 0 && n.on >= 0)!;
    const dots = dotsAt(song, note.on - 100, { mode: 'tempo', leadMs: 400 }, [], [28, 33, 38, 43]);
    const dot = dots.find((d) => d.string === note.string && d.fret === note.fret)!;
    expect(dot).toBeDefined();
    expect(dotX(neck, dot.fret)).toBeCloseTo(fretX(neck.scaleMm, dot.fret), 9);
    const at = dotPoint(neck, dot.string, dot.fret, new THREE.Vector3());
    expect(at.x * 1000).toBeCloseTo(fretX(neck.scaleMm, dot.fret), 6);
    expect(at.z * 1000).toBeCloseTo(stringZ(neck, dot.string, at.x * 1000), 6);
    // Its face turned to stand with the neck: its up toward the nut (the neck's −x).
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    const discs = new NeckDots();
    discs.draw(dots, 'uprightBass');
    const disc = discs.group.getObjectByName('neck_dot_0')!;
    const up = new THREE.Vector3(0, 1, 0).applyQuaternion(disc.quaternion);
    expect(up.x).toBeLessThan(-0.99);
    discs.draw(dots, 'pluckBass');
    expect(new THREE.Vector3(0, 1, 0).applyQuaternion(disc.quaternion).z).toBeGreaterThan(0.99);
    discs.dispose();
    vi.restoreAllMocks();
  });

  it('with the hands off, a click on a string plucks the nearest 12-TET place', () => {
    const tuning = [28, 33, 38, 43];
    const raycaster = new THREE.Raycaster();
    for (const [s, x, want] of [
      [1, fretX(neck.scaleMm, 5) + 3, 5],
      [2, fretX(neck.scaleMm, 7) - 4, 7],
      [0, (fretX(neck.scaleMm, 3) + fretX(neck.scaleMm, 4)) / 2 + 2, 4],
    ] as const) {
      // A ray straight down onto the board at (x, string s), in the stage.
      const target = new THREE.Vector3(x, 0, stringZ(neck, s, x)).multiplyScalar(0.001);
      const from = target.clone().add(new THREE.Vector3(0, 0.2, 0));
      raycaster.set(
        from.clone().applyMatrix4(world),
        target.sub(from).normalize().transformDirection(world),
      );
      const hit = guitarAt(raycaster, world, neck, tuning);
      expect(hit).toEqual({ string: s, fret: want, pitch: tuning[s]! + want });
    }
  });
});
