/**
 * Playing the guitar by hand (owner instruction 78; roadmap TASK-335): a ray onto a string at
 * a fret finds that string and fret — and its pitch — on each neck held at its playing angle;
 * a MIDI key finds the nearest string and fret that plays it.
 */

import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import { dotPoint } from '../frets/dots';
import { NECKS, fretX, stringZ } from '../frets/layout';
import { HOLDINGS, holdMatrix } from '../frets/load';
import { fretAt, guitarAt, nearestFret, pitchOf, stringAt } from './play';

const TUNING = [40, 45, 50, 55, 59, 64];

describe('a string at a fret (TASK-335)', () => {
  it('finds the fret a point presses: the wire just ahead of it, open at the nut and over the body', () => {
    const neck = NECKS.guitar;
    expect(fretAt(neck, -5)).toBe(0);
    expect(fretAt(neck, -40)).toBeNull();
    expect(fretAt(neck, fretX(neck.scaleMm, 3) - 4)).toBe(3);
    expect(fretAt(neck, fretX(neck.scaleMm, 3) + 4)).toBe(4);
    expect(fretAt(neck, 550)).toBe(0);
    expect(fretAt(neck, 900)).toBeNull();
  });

  it('finds the string nearest a point across the neck, none off its edges', () => {
    const neck = NECKS.electric;
    for (let s = 0; s < neck.strings; s++)
      expect(stringAt(neck, 200, stringZ(neck, s, 200) + 1)).toBe(s);
    expect(stringAt(neck, 200, 60)).toBeNull();
  });

  it('hits the string and fret under a ray from the camera, on every guitar as held', () => {
    for (const id of ['guitar', 'nylon', 'electric'] as const) {
      const neck = NECKS[id];
      const world = holdMatrix(HOLDINGS[id]);
      const camera = new THREE.PerspectiveCamera(30, 1.6, 0.05, 50);
      camera.position.set(0, 1, -2.4);
      camera.lookAt(0, 0.7, -0.1);
      camera.updateMatrixWorld();
      const raycaster = new THREE.Raycaster();
      for (const [s, fret] of [
        [0, 1],
        [2, 5],
        [5, 12],
        [3, 0],
      ] as const) {
        const target = dotPoint(neck, s, fret, new THREE.Vector3()).applyMatrix4(world);
        raycaster.set(camera.position, target.clone().sub(camera.position).normalize());
        const hit = guitarAt(raycaster, world, neck, TUNING);
        expect(hit, `${id} string ${s} fret ${fret}`).toEqual({
          string: s,
          fret,
          pitch: TUNING[s]! + fret,
        });
      }
      // Off the neck: nothing.
      raycaster.set(camera.position, new THREE.Vector3(0.6, 0, 1).normalize());
      expect(guitarAt(raycaster, world, neck, TUNING)).toBeNull();
    }
  });

  it('plays a MIDI key on the nearest string and fret that has it', () => {
    expect(pitchOf(TUNING, 1, 3)).toBe(48);
    expect(nearestFret(40, TUNING, 20)).toEqual({ string: 0, fret: 0 });
    expect(nearestFret(64, TUNING, 20)).toEqual({ string: 5, fret: 0 });
    // Near where the hand is: up the neck, it stays there.
    expect(nearestFret(64, TUNING, 20, { string: 2, fret: 12 })).toEqual({
      string: 2,
      fret: 14,
    });
    expect(nearestFret(30, TUNING, 20)).toBeNull();
    expect(nearestFret(90, TUNING, 20)).toBeNull();
  });
});
