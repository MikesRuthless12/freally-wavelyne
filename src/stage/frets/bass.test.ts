/**
 * The bassist on the real `hands.glb` and the real bass necks (PRD FR-059, FR-060, FR-065,
 * FR-067; roadmap TASK-092): over every bass plan the core wrote for the mock's records, at every
 * note's onset — the fretting fingertip on its place (3 mm), the hand on 1-2-4 low on the neck;
 * fingerstyle's plucking fingertip in its string's plucking zone, its rest strokes landing on the
 * next lower string, the thumb anchored on the rest or the E string; a slap's thumb striking with
 * its side over the end of the board; a pop's finger under its string, pulling it up to its
 * onset; a ghost's finger lying on its string, the string barely moving; an 808 glide's
 * fingertip crossing each wire within a frame of its step — every pose quick enough for a frame.
 */

import * as THREE from 'three';
import { beforeAll, describe, expect, it, vi } from 'vitest';

import type { StageSong } from '../input';
import type { FretEvent, StrokeEvent } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import { recordSongs, type RecordSong } from '../../score/test/guitars';
import { parseHands } from '../../score/test/models';
import type { HandDriver } from '../hands/pose';
import { FingerNumbers } from '../hands/fingerNumbers';
import { NECKS, fretX, slapZone, stringPoint, stringZ, thumbRestZone } from './layout';
import { HOLDINGS, holdMatrix } from './load';
import { FOLLOW_MS, pickMode, pickReport, posePickingHand } from './pick';
import { FRET_FINGERS, fretContact, fretDriver, fretReport, poseFrettingHand } from './pose';
import { POP, guitarSong, oneTwoFour, positionOf, tipX, type GuitarSong, type Hold } from './song';
import {
  BASS_SWING,
  GUITAR_SWING,
  MUTED_SHARE,
  amplitude,
  songString,
  stringState,
  swingHz,
  swingOf,
} from './strings';

const FRAME = 1000 / 60;
const BY = { p: 'thumb', i: 'index', m: 'middle', a: 'ring' } as const;
/** A plucking or striking point's zone across and over its string (mm). */
const ACROSS_MM = 2.5;
const OVER_MM = 2.5;

let left: HandDriver;
let right: HandDriver;
/** The bass guitars' plans (the upright's are `upright.test.ts`'s). */
let basses: RecordSong[];

beforeAll(async () => {
  const hands = await parseHands();
  left = fretDriver(hands.left);
  right = fretDriver(hands.right);
  basses = recordSongs('basses').filter((r) => r.id !== 'uprightBass');
});

/**
 * Whether `hold`'s hand is still carried by an 808 glide as it lands: the plan's glides arrive
 * on the very onset of the next note, at the glide's own first fret — no hand can be at both.
 * (Reported to the core: the glide should arrive sooner, or the next note sit where it ends.)
 */
const afterGlide = (song: GuitarSong, hold: Hold) =>
  song.allHolds.some(
    (g) =>
      g !== hold &&
      g.glideTo !== null &&
      g.path.length > 1 &&
      g.path[0]!.at < hold.on &&
      g.path[g.path.length - 1]!.at + 160 > hold.from,
  );

describe('the bassist’s fretting hand (TASK-092)', () => {
  it('plays 1-2-4 below the 5th fret on a bass guitar, one finger a fret above; the upright 1-2-4 all the way', () => {
    // The index's fret for each finger at fret 3 (low) and fret 9 (high).
    expect([1, 2, 3, 4].map((f) => positionOf('pluckBass', 3, f))).toEqual([3, 2, 1, 1]);
    expect([1, 2, 3, 4].map((f) => positionOf('pluckBass', 9, f))).toEqual([9, 8, 7, 6]);
    expect([1, 2, 3, 4].map((f) => positionOf('uprightBass', 9, f))).toEqual([9, 8, 7, 7]);
    // The guitars one finger a fret everywhere.
    expect([1, 2, 3, 4].map((f) => positionOf('electric', 3, f))).toEqual([3, 2, 1, 1]);
    expect(oneTwoFour('pluckBass', 4)).toBe(true);
    expect(oneTwoFour('pluckBass', 5)).toBe(false);
    expect(oneTwoFour('electric', 1)).toBe(false);
    // The hand's positions in the records follow it.
    for (const { song, id } of basses)
      for (const position of song.positions)
        for (const hold of position.holds)
          expect(positionOf(id, hold.fret, hold.finger)).toBeGreaterThanOrEqual(position.fret);
  });

  it('is within 3 mm of its place at every onset frame, on every bass the mock plays', () => {
    let checked = 0;
    let carried = 0;
    for (const { name, id, song } of basses) {
      const neck = NECKS[id];
      const world = holdMatrix(HOLDINGS[id]);
      const report = fretReport();
      const goal = new THREE.Vector3();
      for (const hold of song.allHolds) {
        // The loop's own pass; a slide's onset is its last wire's crossing (legato.test.ts).
        if (hold.on < 0 || hold.on >= song.loopMs || hold.technique === 'slide') continue;
        if (afterGlide(song, hold)) {
          carried++;
          continue;
        }
        const t = Math.ceil(hold.on / FRAME) * FRAME;
        if (t >= hold.to) continue;
        const finger = FRET_FINGERS[hold.finger]!;
        poseFrettingHand(song, t, left, world, neck.wire, report);
        fretContact(neck, hold.tipString, tipX(neck, hold, t), neck.wire, goal);
        const at = report.pads[finger].at;
        const miss = Math.hypot(
          at[0]! - goal.x * 1000,
          at[1]! - goal.y * 1000,
          at[2]! - goal.z * 1000,
        );
        const what = `${name}: fret ${hold.fret} string ${hold.tipString} ${finger}`;
        expect(miss, what).toBeLessThanOrEqual(3);
        expect(report.pads[finger].pressing, what).toBe(true);
        checked++;
      }
    }
    expect(checked).toBeGreaterThan(120);
    // The plan's glides landing on the next note leave a few unreachable: never most.
    expect(carried).toBeLessThan(checked / 3);
  });

  it('rests the thumb behind the neck', () => {
    for (const { id, song } of basses.slice(0, 2)) {
      const report = fretReport();
      poseFrettingHand(song, song.loopMs / 3, left, holdMatrix(HOLDINGS[id]), null, report);
      // Below the board's face, behind the neck (its back is 27–29 mm deep).
      expect(report.pads.thumb.at[1]).toBeLessThan(-15);
    }
  });

  it('carries an 808 glide’s fingertip across each wire within a frame of its step', () => {
    let crossed = 0;
    const check = (song: GuitarSong, id: RecordSong['id'], hold: Hold) => {
      const neck = NECKS[id];
      const world = holdMatrix(HOLDINGS[id]);
      const report = fretReport();
      const finger = FRET_FINGERS[hold.finger]!;
      const up = hold.glideTo! > hold.fret;
      // Its finger on its first fret as it sets off — not still carried by a glide before
      // (`afterGlide`), nor still coming back to it.
      if (afterGlide(song, hold)) return;
      poseFrettingHand(song, hold.path[0]!.at, left, world, neck.wire, report);
      const first = hold.path[1]!.x;
      if (up ? report.pads[finger].at[0]! >= first : report.pads[finger].at[0]! <= first) return;
      for (let k = 1; k < hold.path.length - 1; k++) {
        const { at, x } = hold.path[k]!;
        // Only while the finger holds it (the next note may take it on the very last step).
        if (at > hold.to - FRAME) continue;
        // On the wire a frame after its step at the latest, and not past it a twentieth of a
        // frame before — timed at the step itself, not on a frame grid that may fall just
        // short of it.
        const beyond = (t: number, by: number) => {
          poseFrettingHand(song, t, left, world, neck.wire, report);
          const pad = report.pads[finger].at[0]!;
          return up ? pad >= x + by : pad <= x - by;
        };
        expect(beyond(at + FRAME, -0.05), `wire at ${x.toFixed(1)}: late`).toBe(true);
        expect(beyond(at - 0.05 * FRAME, 0.05), `wire at ${x.toFixed(1)}: early`).toBe(false);
        crossed++;
      }
    };
    for (const { id, song } of basses)
      for (const hold of song.allHolds)
        if (hold.glideTo !== null && hold.path.length > 1 && hold.on >= 0 && hold.on < song.loopMs)
          check(song, id, hold);
    // And a glide with room around it: up seven frets over its second half, every wire.
    const song = glideSong();
    const glide = song.allHolds.find((h) => h.glideTo !== null && h.on >= 0)!;
    const before = crossed;
    check(song, 'pluckBass', glide);
    expect(crossed - before).toBe(7);
    expect(crossed).toBeGreaterThan(40);
  });
});

/** A bass line on the A string: E-string open, then C (3rd fret, little finger) gliding up to G. */
function glideSong(): GuitarSong {
  const base = basses.find((r) => r.id === 'pluckBass')!.loaded;
  const loaded: StageSong = structuredClone(base);
  const q = loaded.arrangement.ppq ?? 960;
  const ms = msPerTick(loaded.arrangement.bpm);
  const glide: FretEvent = {
    noteId: 1,
    startTick: 4 * q,
    lenTicks: 4 * q,
    string: 1,
    fret: 3,
    finger: 4,
    barreTo: null,
    technique: 'pick',
    slideFrom: null,
    slideTo: 10,
    // The crossover at half the note, then a wire every 60 ms.
    steps: Array.from({ length: 7 }, (_, i) => 6 * q + Math.round(((i + 1) * 60) / ms)),
  };
  const open: FretEvent = {
    noteId: 0,
    startTick: 0,
    lenTicks: 2 * q,
    string: 0,
    fret: 0,
    finger: 0,
    barreTo: null,
    technique: 'pick',
    slideFrom: null,
  };
  loaded.handPlan.frets = [open, glide];
  const stroke = (id: number, tick: number, s: number): StrokeEvent => ({
    tick,
    strings: [s],
    direction: 'rest',
    by: id ? 'm' : 'i',
    vel: 96,
    notes: [id],
  });
  loaded.handPlan.strokes = [stroke(0, 0, 0), stroke(1, 4 * q, 1)];
  return guitarSong(loaded, 'pluckBass');
}

describe('the bassist’s plucking hand (TASK-092)', () => {
  it('plucks fingerstyle with i and m in the plucking zone, each on its string’s own onset', () => {
    let checked = 0;
    const pick = new THREE.Matrix4();
    for (const { name, id, song } of basses.filter((r) => pickMode(r.song) === 'fingers')) {
      const neck = NECKS[id];
      const world = holdMatrix(HOLDINGS[id]);
      const report = pickReport();
      for (const stroke of song.strokes) {
        const t = stroke.hits[0]!;
        if (t < 0 || t >= song.loopMs) continue;
        posePickingHand(song, t, right, world, pick, report);
        expect(report.mode).toBe('fingers');
        const s = stroke.strings[0]!;
        const zone = stringPoint(neck, s, neck.scaleMm - neck.pluckMm);
        const at = report.pads[BY[stroke.by as keyof typeof BY]];
        const what = `${name}: ${stroke.by} ${stroke.direction} string ${s}`;
        expect(Math.abs(at[0]! - zone[0]), what).toBeLessThanOrEqual(neck.pluckHalfMm);
        expect(Math.abs(at[2]! - zone[2]), what).toBeLessThanOrEqual(ACROSS_MM);
        expect(Math.abs(at[1]! - zone[1]), what).toBeLessThanOrEqual(OVER_MM);
        checked++;
      }
    }
    expect(checked).toBeGreaterThan(100);
  });

  it('brings a rest stroke to rest on the next lower string, and rakes on from there', () => {
    let rested = 0;
    for (const { name, id, song } of basses.filter((r) => pickMode(r.song) === 'fingers')) {
      const neck = NECKS[id];
      const world = holdMatrix(HOLDINGS[id]);
      const report = pickReport();
      for (const stroke of song.strokes) {
        const s = stroke.strings[0]!;
        if (stroke.direction !== 'rest' || s === 0 || stroke.at < 0 || stroke.at >= song.loopMs)
          continue;
        // Its finger's follow-through: 60 ms, or 40 % of the time to its next pluck (all but
        // its last moment, when it may set off for the next).
        const mine = song.strokes.filter((o) => o.by === stroke.by && o.at > stroke.at);
        const gap = mine.length ? mine[0]!.hits[0]! - stroke.hits[0]! : Infinity;
        const t = stroke.hits[0]! + 0.95 * Math.min(FOLLOW_MS, 0.4 * gap);
        posePickingHand(song, t, right, world, new THREE.Matrix4(), report);
        const at = report.pads[BY[stroke.by as keyof typeof BY]];
        const onto = stringPoint(neck, s - 1, at[0]!);
        const what = `${name}: ${stroke.by} rest from string ${s}`;
        // Against it: the pad beside it (its own 1.4 mm through), within the zone's 2.5 mm.
        expect(Math.abs(at[2]! - onto[2]), what).toBeLessThanOrEqual(
          neck.gaugesMm[s - 1]! / 2 + 1.4 + ACROSS_MM,
        );
        expect(Math.abs(at[1]! - onto[1]), what).toBeLessThanOrEqual(OVER_MM);
        // Nearer the string it rests on than the one it plucked.
        expect(Math.abs(at[2]! - onto[2])).toBeLessThan(
          Math.abs(at[2]! - stringZ(neck, s, at[0]!)),
        );
        rested++;
      }
    }
    expect(rested).toBeGreaterThan(20);
    // The records rake: each rake's finger had rested on that very string.
    const rakes = basses.flatMap((r) => r.song.strokes.filter((s) => s.direction === 'rake'));
    expect(rakes.length).toBeGreaterThan(0);
  });

  it('anchors the thumb on the thumb rest for the E string, on the E string for the others', () => {
    let checked = 0;
    for (const { name, id, song } of basses.filter((r) => pickMode(r.song) === 'fingers')) {
      const neck = NECKS[id];
      const world = holdMatrix(HOLDINGS[id]);
      const report = pickReport();
      const rest = thumbRestZone(neck)!;
      for (const stroke of song.strokes) {
        const t = stroke.hits[0]!;
        if (t < 0 || t >= song.loopMs) continue;
        posePickingHand(song, t, right, world, new THREE.Matrix4(), report);
        const thumb = report.pads.thumb;
        const s = stroke.strings[0];
        const goal =
          s === 0
            ? rest
            : (() => {
                const on = stringPoint(neck, 0, thumb[0]!);
                return [thumb[0], on[1] + neck.gaugesMm[0]! / 2, on[2]];
              })();
        const off = Math.hypot(thumb[0]! - goal[0]!, thumb[1]! - goal[1]!, thumb[2]! - goal[2]!);
        // As near as the hand lets it while the plucking finger comes down onto its string.
        expect(off, `${name}: string ${s}`).toBeLessThanOrEqual(8);
        checked++;
      }
    }
    expect(checked).toBeGreaterThan(100);
  });

  it('slaps with the side of the thumb over the end of the board, on its string', () => {
    let checked = 0;
    for (const { name, id, song } of basses.filter((r) => pickMode(r.song) === 'slap')) {
      const neck = NECKS[id];
      const world = holdMatrix(HOLDINGS[id]);
      const report = pickReport();
      for (const stroke of song.strokes) {
        const t = stroke.hits[0]!;
        if (stroke.by !== 'p' || t < 0 || t >= song.loopMs) continue;
        posePickingHand(song, t, right, world, new THREE.Matrix4(), report);
        expect(report.mode).toBe('slap');
        const s = stroke.strings[0]!;
        const zone = slapZone(neck, s)!;
        const side = report.sides.thumb;
        const what = `${name}: slap string ${s}`;
        expect(Math.abs(side[0]! - zone[0]), what).toBeLessThanOrEqual(neck.slapHalfMm!);
        expect(Math.abs(side[1]! - zone[1]), what).toBeLessThanOrEqual(2.5);
        expect(Math.abs(side[2]! - zone[2]), what).toBeLessThanOrEqual(2.5);
        // Only the thumb meets the strings: every other pad is above them, the thumb's tip too.
        const top = stringPoint(neck, s, side[0]!)[1] + neck.gaugesMm[s]! / 2;
        for (const f of ['index', 'middle', 'ring', 'little'] as const)
          expect(report.pads[f][1], `${what} ${f}`).toBeGreaterThan(top);
        checked++;
      }
    }
    expect(checked).toBeGreaterThan(80);
  });

  it('pops with the finger hooked under its string, pulling it up to the onset and letting it go there', () => {
    let checked = 0;
    for (const { name, id, song } of basses.filter((r) => pickMode(r.song) === 'slap')) {
      const neck = NECKS[id];
      const world = holdMatrix(HOLDINGS[id]);
      const report = pickReport();
      const state = stringState();
      for (const stroke of song.strokes) {
        const t = stroke.hits[0]!;
        if (stroke.direction !== 'pop' || t < 0 || t >= song.loopMs) continue;
        posePickingHand(song, t, right, world, new THREE.Matrix4(), report);
        const s = stroke.strings[0]!;
        // The D and G strings (a 5-string's top two).
        expect(s).toBeGreaterThanOrEqual(neck.strings - 2);
        const zone = slapZone(neck, s)!;
        const pad = report.pads[BY[stroke.by as keyof typeof BY]];
        const bottom = zone[1] - neck.gaugesMm[s]! / 2;
        const what = `${name}: pop string ${s}`;
        expect(Math.abs(pad[0]! - zone[0]), what).toBeLessThanOrEqual(neck.slapHalfMm!);
        expect(Math.abs(pad[2]! - zone[2]), what).toBeLessThanOrEqual(ACROSS_MM);
        // Under the string as it is pulled up: its bottom, POP.mm up.
        expect(pad[1], what).toBeGreaterThanOrEqual(bottom - 0.5);
        expect(pad[1], what).toBeLessThanOrEqual(bottom + POP.mm + 0.5);
        expect(pad[1], what).toBeLessThan(zone[1] + POP.mm);
        // The string pulled up just before, let go on it.
        expect(songString(song, s, t - 1, false, state).pull, what).toBeGreaterThan(POP.mm * 0.9);
        expect(songString(song, s, t + 1, false, state).pull, what).toBe(0);
        checked++;
      }
    }
    expect(checked).toBeGreaterThan(5);
  });

  it('lays a ghost’s finger on its string without pressing it, the string barely moving', () => {
    // A slap line with every short note a ghost — fretted not pressed, struck dead.
    const base = basses.find((r) => r.name.startsWith('boom-bap slapBass:'))!;
    const loaded: StageSong = structuredClone(base.loaded);
    const ghosts = new Set<number>();
    loaded.handPlan.frets.forEach((e, i) => {
      if (e.fret > 0 && i % 2 === 0) {
        e.technique = 'ghost';
        ghosts.add(e.noteId);
      }
    });
    for (const stroke of loaded.handPlan.strokes)
      if (stroke.notes?.some((n) => ghosts.has(n))) stroke.direction = 'ghost';
    const song = guitarSong(loaded, base.id);
    const neck = NECKS[base.id];
    const world = holdMatrix(HOLDINGS[base.id]);
    const report = fretReport();
    const state = stringState();
    const goal = new THREE.Vector3();
    let checked = 0;
    for (const hold of song.allHolds) {
      if (hold.technique !== 'ghost' || hold.on < 0 || hold.on >= song.loopMs) continue;
      const finger = FRET_FINGERS[hold.finger]!;
      const t = hold.on + 5;
      poseFrettingHand(song, t, left, world, neck.wire, report);
      // On the string's top as it lies (not pushed down onto the crown), pressing nothing.
      const x = tipX(neck, hold, t);
      fretContact(neck, hold.tipString, x, neck.wire, goal);
      const lying = stringPoint(neck, hold.tipString, x)[1] + neck.gaugesMm[hold.tipString]! / 2;
      const at = report.pads[finger].at;
      expect(report.pads[finger].pressing).toBe(false);
      expect(Math.abs(at[1]! - lying), `ghost at fret ${hold.fret}`).toBeLessThanOrEqual(1.5);
      expect(Math.hypot(at[0]! - goal.x * 1000, at[2]! - goal.z * 1000)).toBeLessThanOrEqual(3);
      // The string: not stopped, swinging under a muted string's share.
      songString(song, hold.tipString, t + 20, false, state);
      expect(state.pressed).toBe(false);
      expect(state.amp).toBeLessThanOrEqual(MUTED_SHARE * BASS_SWING.maxMm);
      checked++;
    }
    expect(checked).toBeGreaterThan(2);
    // A ghost struck by the thumb is still a slap's stroke; by a finger, a pop's.
    expect(pickMode(song)).toBe('slap');
  });

  it('numbers the slapping thumb T', () => {
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    const numbers = new FingerNumbers();
    numbers.setGuitar(true);
    const thumb = () => (numbers.group.getObjectByName('right-thumb') as THREE.Sprite).material.map;
    const p = thumb();
    numbers.setSlap(true);
    expect(thumb()).not.toBe(p);
    numbers.setSlap(false);
    expect(thumb()).toBe(p);
    vi.restoreAllMocks();
  });

  it('poses each hand in well under 4 ms a frame, fingerstyle and slapping', () => {
    for (const mode of ['fingers', 'slap'] as const) {
      const { id, song } = basses.find((r) => pickMode(r.song) === mode)!;
      const world = holdMatrix(HOLDINGS[id]);
      const pick = new THREE.Matrix4();
      poseFrettingHand(song, 0, left, world, NECKS[id].wire);
      posePickingHand(song, 0, right, world, pick);
      const frames = 240;
      let started = performance.now();
      for (let k = 0; k < frames; k++)
        poseFrettingHand(song, (k * 1000) / 60, left, world, NECKS[id].wire);
      const fretting = (performance.now() - started) / frames;
      started = performance.now();
      for (let k = 0; k < frames; k++) posePickingHand(song, (k * 1000) / 60, right, world, pick);
      const picking = (performance.now() - started) / frames;
      expect(fretting, `${mode} fretting`).toBeLessThan(4);
      expect(picking, `${mode} picking`).toBeLessThan(4);
    }
  });
});

describe('the bass’s strings (TASK-092)', () => {
  it('swing heavier and slower than a guitar’s: wider, at 9–16 Hz, ringing on longer', () => {
    const bass = NECKS.pluckBass;
    expect(swingOf(bass)).toBe(BASS_SWING);
    expect(swingOf(NECKS.electric)).toBe(GUITAR_SWING);
    expect(swingOf(NECKS.uprightBass)).toBe(BASS_SWING);
    // The same stroke: wider on the bass, and a long note still swinging long after.
    expect(amplitude(100, 20, 6000, false, BASS_SWING)).toBeGreaterThan(
      amplitude(100, 20, 6000, false, GUITAR_SWING),
    );
    expect(amplitude(100, 2000, 6000, false, BASS_SWING)).toBeGreaterThan(
      2 * amplitude(100, 2000, 6000, false, GUITAR_SWING),
    );
    for (let s = 0; s < bass.strings; s++)
      for (const wire of [0, 7, 20]) {
        const hz = swingHz(s, wire, BASS_SWING);
        expect(hz).toBeGreaterThanOrEqual(9);
        expect(hz).toBeLessThanOrEqual(16);
        expect(hz).toBeLessThan(swingHz(s, wire));
      }
  });

  it('presses each fretted note onto its wire, as a guitar’s', () => {
    const state = stringState();
    let pressed = 0;
    for (const { id, song } of basses) {
      const neck = NECKS[id];
      for (const hold of song.allHolds) {
        if (hold.on < 0 || hold.on >= song.loopMs || hold.path.length) continue;
        // (Not where the plan's glides overlap it on its string: `afterGlide`.)
        const t = (hold.on + hold.to) / 2;
        const glide = song.allHolds.some(
          (g) => g.glideTo !== null && g.strings.includes(hold.tipString) && g.from < t && g.to > t,
        );
        if (glide) continue;
        songString(song, hold.tipString, t, false, state);
        expect(state.pressed).toBe(true);
        expect(state.wire).toBe(hold.fret);
        expect(state.tip).toBeLessThan(fretX(neck.scaleMm, hold.fret));
        pressed++;
      }
    }
    expect(pressed).toBeGreaterThan(30);
  });
});
