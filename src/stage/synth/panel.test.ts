/**
 * ⛔ The synth's octave lamps (TASK-951): the lamp of the plan's octave shift in force is lit,
 * and only that one; with no shift, the centre lamp; the song's loop wraps the clock.
 */
import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import { OCTAVE_LAMPS, SynthPanel, lampOf, octaveAt } from './panel';

/** A model with the synth's five lamps, each its own dark material. */
function synth(): THREE.Object3D {
  const root = new THREE.Group();
  for (const name of OCTAVE_LAMPS) {
    const lamp = new THREE.Mesh(
      new THREE.SphereGeometry(0.002),
      new THREE.MeshStandardMaterial({ color: '#3d0d0b' }),
    );
    lamp.name = `octave_lamp_${name}`;
    root.add(lamp);
  }
  return root;
}

const glowing = (root: THREE.Object3D) =>
  OCTAVE_LAMPS.filter((name) => {
    const mesh = root.getObjectByName(`octave_lamp_${name}`) as THREE.Mesh;
    return (mesh.material as THREE.MeshStandardMaterial).emissive.getHex() !== 0;
  });

describe('⛔ the synth’s octave lamps (TASK-951)', () => {
  it('reads the shift in force: the last at or before the moment, none before the first', () => {
    const shifts = [
      { ms: 500, octaves: -1 },
      { ms: 2000, octaves: 1 },
    ];
    expect(octaveAt(shifts, 0)).toBe(0);
    expect(octaveAt(shifts, 500)).toBe(-1);
    expect(octaveAt(shifts, 1999)).toBe(-1);
    expect(octaveAt(shifts, 2000)).toBe(1);
  });

  it('numbers the five lamps from two down to two up, clamped', () => {
    expect([-3, -2, -1, 0, 1, 2, 3].map(lampOf)).toEqual([0, 0, 1, 2, 3, 4, 4]);
  });

  it('lights the lamp of the shift and only that one, the centre with no shift', () => {
    const root = synth();
    const panel = new SynthPanel(root);
    // 120 BPM at 480 ppq: a tick is 1/960 s; the line drops an octave at beat 2.
    panel.setSong([{ tick: 960, octaves: -1 }], 120);
    panel.show(0);
    expect(glowing(root)).toEqual(['0']);
    panel.show(1000);
    expect(glowing(root)).toEqual(['m1']);
    panel.show(null);
    expect(glowing(root)).toEqual(['0']);
    expect(panel.lit).toBe(2);
  });

  it('lights a copy: the model’s own lamp material is never touched', () => {
    const root = synth();
    const own = (root.getObjectByName('octave_lamp_p1') as THREE.Mesh).material;
    const panel = new SynthPanel(root);
    panel.setSong([{ tick: 0, octaves: 1 }], 120);
    panel.show(10);
    expect((own as THREE.MeshStandardMaterial).emissive.getHex()).toBe(0);
    expect(glowing(root)).toEqual(['p1']);
  });
});
