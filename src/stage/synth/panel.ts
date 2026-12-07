/**
 * ⛔ The synth's panel on stage (TASK-951): its octave lamps lit by the plan's octave shifts —
 * the buttons a synth player presses to reach a line its 61 keys do not hold — a pure function
 * of the song's moment, as the keys are.
 *
 * ▶ `wavelyne-score`'s `hands::onto` moves each phrase by whole octaves onto the keys and
 * keeps the shift (`HandPlan.octaves`): the keys the hands press, `octaves` octaves away, are
 * the notes heard. The lamp of that shift is lit; the others are dark. With no shift, the
 * centre lamp.
 */
import type * as THREE from 'three';

import type { OctaveShift } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';

/** The five lamps, from two octaves down to two up (`art/blender/synth.py`). */
export const OCTAVE_LAMPS = ['m2', 'm1', '0', 'p1', 'p2'] as const;

/** How bright a lit lamp glows: its own colour (the model's dark lens) at full, this strong. */
const GLOW = 2.4;

/** A lamp's own hue at full strength: its lens's colour, its brightest channel at 1. */
function litOf(lens: THREE.Color): THREE.Color {
  const most = Math.max(lens.r, lens.g, lens.b) || 1;
  return lens.clone().multiplyScalar(GLOW / most);
}

/** The shift in force at `ms` on the song's clock: the last at or before it, else none. */
export function octaveAt(shifts: readonly { ms: number; octaves: number }[], ms: number): number {
  let shift = 0;
  for (const s of shifts) {
    if (s.ms > ms) break;
    shift = s.octaves;
  }
  return shift;
}

/** The lamp a shift lights: its index in [`OCTAVE_LAMPS`], clamped to the five. */
export const lampOf = (octaves: number): number => Math.max(-2, Math.min(2, octaves)) + 2;

export class SynthPanel {
  /** Each lamp's own material (a copy, so lighting one lights no other), dark as modelled. */
  private readonly lamps: {
    mesh: THREE.Mesh;
    material: THREE.MeshStandardMaterial;
    lit: THREE.Color;
  }[] = [];
  private shifts: { ms: number; octaves: number }[] = [];
  private shown = -1;

  constructor(root: THREE.Object3D) {
    for (const name of OCTAVE_LAMPS) {
      const node = root.getObjectByName(`octave_lamp_${name}`);
      const mesh = node && (node as THREE.Mesh).isMesh ? (node as THREE.Mesh) : null;
      if (!mesh) continue;
      const material = (mesh.material as THREE.MeshStandardMaterial).clone();
      mesh.material = material;
      this.lamps.push({ mesh, material, lit: litOf(material.color) });
    }
  }

  /**
   * The song's shifts on the song's clock (ms), from the plan's ticks at `bpm`. ⛔ One clock
   * (TASK-366): the transport goes round its own loop and hands the stage the moment — a song on
   * stage has no loop of its own (`follow.ts`' `stageSongOf`).
   */
  setSong(shifts: readonly OctaveShift[], bpm: number): void {
    const ms = msPerTick(bpm);
    this.shifts = shifts.map((s) => ({ ms: s.tick * ms, octaves: s.octaves }));
  }

  /** The lamps at `songMs` on the song's clock (`null`: no song, the centre lamp). */
  show(songMs: number | null): number {
    const at = songMs;
    const lamp = lampOf(at === null ? 0 : octaveAt(this.shifts, at));
    if (lamp !== this.shown) {
      this.shown = lamp;
      this.lamps.forEach(({ material, lit }, i) => {
        if (i === lamp) material.emissive.copy(lit);
        else material.emissive.setRGB(0, 0, 0);
      });
    }
    return lamp;
  }

  /** Which lamp is lit (the tests' window). */
  get lit(): number {
    return this.shown;
  }

  /** Each lamp's material back to the model's. */
  dispose(): void {
    for (const { material } of this.lamps) material.dispose();
  }
}
