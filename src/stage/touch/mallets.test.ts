/**
 * ⛔ The mallets in the hands (Phase M14.2, TASK-956): each head lands on its bar exactly at its
 * note, is above the bars between notes, a quick note is struck from low, and a mallet with
 * nothing to strike rides beside its partner.
 */
import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import type { TouchEvent } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import { malletOf, malletSong, malletsAt, newHeads, strokeHeight, STROKE } from './mallets';

/** Bars along x, a centimetre apart a semitone, their tops at 0.86 m. */
const BAR_TOP = 0.86;
const contact = (part: string) => {
  const pitch = Number(part.slice(4));
  return new THREE.Vector3((pitch - 60) * 0.045, BAR_TOP, -0.2);
};
const REST = {
  L1: new THREE.Vector3(-0.3, 0.95, -0.1),
  L2: new THREE.Vector3(-0.375, 0.98, -0.1),
  R1: new THREE.Vector3(0.3, 0.95, -0.1),
  R2: new THREE.Vector3(0.375, 0.98, -0.1),
};

function touch(
  tick: number,
  pitch: number,
  hand: 'left' | 'right',
  finger = 1,
  vel = 100,
): TouchEvent {
  return {
    noteId: tick + pitch,
    startTick: tick,
    lenTicks: 200,
    pitch,
    vel,
    hand,
    finger,
    part: `bar_${String(pitch).padStart(3, '0')}`,
    action: 'strike',
    at: 0,
  };
}

// Quick enough that each hand's notes (960 ticks apart) are one stroke to the next.
const BPM = 240;
const MS = msPerTick(BPM);

describe('⛔ the mallets (TASK-956)', () => {
  const line = [
    touch(0, 60, 'right'),
    touch(480, 62, 'left'),
    touch(960, 64, 'right'),
    touch(1440, 65, 'left'),
  ];
  const song = malletSong(line, BPM, contact, REST, BAR_TOP + 0.02);

  it('names each mallet by its hand and the plan’s mallet', () => {
    expect(malletOf({ hand: 'left', finger: 1 })).toBe('L1');
    expect(malletOf({ hand: 'left', finger: 2 })).toBe('L2');
    expect(malletOf({ hand: 'right', finger: 1 })).toBe('R1');
  });

  it('lands each head on its bar exactly at its note', () => {
    const heads = newHeads();
    for (const t of line) {
      malletsAt(song, t.startTick * MS, heads);
      const id = malletOf(t);
      expect(heads[id].distanceTo(contact(t.part)), `${id} at ${t.pitch}`).toBeLessThan(1e-6);
    }
  });

  it('keeps each head above the bars between its notes, travelling in an arc', () => {
    const heads = newHeads();
    // The right hand from 60 (tick 0) to 64 (tick 960): half way, up and between the two.
    malletsAt(song, 480 * MS, heads);
    expect(heads.R1.y).toBeGreaterThan(BAR_TOP + 0.01);
    expect(heads.R1.x).toBeGreaterThan(contact('bar_060').x);
    expect(heads.R1.x).toBeLessThan(contact('bar_064').x);
  });

  it('strikes a quick note from low, a loud one with time from high', () => {
    expect(strokeHeight(127, 2000)).toBeCloseTo(STROKE.loud, 6);
    expect(strokeHeight(1, 2000)).toBeCloseTo(STROKE.soft, 2);
    expect(strokeHeight(127, 30)).toBeLessThan(0.03);
  });

  it('rides an idle mallet beside its partner, out and a little up', () => {
    const heads = newHeads();
    malletsAt(song, 0, heads);
    // R2 strikes nothing: beside R1, toward the right hand's outside.
    expect(heads.R2.x).toBeGreaterThan(heads.R1.x);
    expect(heads.R2.y).toBeGreaterThan(heads.R1.y);
  });

  it('rests both hands on their own sides with nothing to play', () => {
    const quiet = malletSong([], BPM, contact, REST, BAR_TOP);
    const heads = newHeads();
    malletsAt(quiet, 1000, heads);
    expect(heads.L1.x).toBeLessThan(heads.R1.x);
    expect(heads.L1.distanceTo(REST.L1)).toBeLessThan(1e-9);
  });

  it('is the same at the same moment: a pure function of the song’s time', () => {
    const a = malletsAt(song, 777, newHeads());
    const b = malletsAt(song, 777, newHeads());
    for (const id of ['L1', 'L2', 'R1', 'R2'] as const) expect(a[id].equals(b[id])).toBe(true);
  });
});
