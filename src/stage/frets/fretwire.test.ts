/**
 * The fret wire on the stage (PRD FR-068; roadmap TASK-082): the electric's (and the muted
 * guitar's) is Settings' choice, the others keep their own vintage nickel-silver; a choice
 * shows its own set of the model's and hides the others, in its metal, at once; nickel-silver
 * wears small flats under the strings of frets 1–9 at High alone, leaving the crown's height
 * the fingertips press onto as it is; and each guitar stands at its playing angle with every
 * node the stage moves.
 */

import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import { parseGuitar } from '../../score/test/guitars';
import { NECKS, PROFILES, PROFILE_IDS, boardHeight, fretX, stringZ } from './layout';
import { HOLDINGS, holdMatrix, tiltDesk } from './load';
import {
  FLAT_HALF_MM,
  WEAR_MM,
  WORN_FRETS,
  builtWire,
  choosesWire,
  crownMm,
  showWire,
  shownWire,
  wearAt,
  wireFor,
  wireMaterials,
  wornShown,
  wornWire,
} from './fretwire';
import { fretContact } from './pose';
import { PRESS_SINK } from './strings';

const DEG = Math.PI / 180;

describe('the fret wire (PRD FR-068)', () => {
  it('is Settings’ on the electric, the neck’s own on the steel-string and the classical', () => {
    const jumbo = { profile: 'jumbo', material: 'stainlessSteel' } as const;
    expect(choosesWire('electric')).toBe(true);
    expect(wireFor('electric', jumbo)).toEqual(jumbo);
    expect(wireFor('electric', null)).toEqual({
      profile: 'mediumJumbo',
      material: 'nickelSilver',
    });
    for (const id of ['guitar', 'nylon'] as const) {
      expect(choosesWire(id)).toBe(false);
      expect(wireFor(id, jumbo)).toEqual({ profile: 'vintage', material: 'nickelSilver' });
      expect(builtWire(id).profile).toBe('vintage');
    }
    expect(crownMm('jumbo') - crownMm('mediumJumbo')).toBeCloseTo(0.49, 6);
  });

  it('shows the chosen set in its metal and hides the others, in the same call', async () => {
    const model = await parseGuitar('electric');
    for (const profile of PROFILE_IDS) {
      for (const material of ['nickelSilver', 'stainlessSteel'] as const) {
        showWire(model, { profile, material });
        for (const other of PROFILE_IDS)
          expect(model.wires[other]!.visible).toBe(other === profile);
        expect(model.wires[profile]!.material).toBe(model.metals[material]);
        expect(shownWire(model)).toEqual({ profile, material });
      }
    }
    // The metals' carriers are never drawn, nor the straight strings the page draws its own of.
    expect(model.root.getObjectByName('swatch_nickelSilver')!.visible).toBe(false);
    expect(model.straight.every((s) => !s.visible)).toBe(true);
  });
});

describe('a guitar held (PRD FR-060; owner instruction 120)', () => {
  it('rises 15° on the steel-string and the electric, 40° on the classical, its top to the audience', async () => {
    for (const id of ['guitar', 'nylon', 'electric'] as const) {
      const m = holdMatrix(HOLDINGS[id]);
      const along = new THREE.Vector3(1, 0, 0).transformDirection(m);
      const rise = Math.asin(-along.y) / DEG;
      expect(rise).toBeCloseTo(id === 'nylon' ? 40 : 15, 3);
      // The top faces the audience (−z); the bass side is up.
      expect(new THREE.Vector3(0, 1, 0).transformDirection(m).z).toBeLessThan(-0.8);
      expect(new THREE.Vector3(0, 0, 1).transformDirection(m).y).toBeGreaterThan(0.7);
      expect(m.determinant()).toBeCloseTo(1, 9);
      // Every fret the model has, where the layout says.
      const model = await parseGuitar(id);
      expect(model.frets).toHaveLength(NECKS[id].frets);
      model.frets.forEach((node, i) =>
        expect(node.position.x * 1000).toBeCloseTo(fretX(NECKS[id].scaleMm, i + 1), 1),
      );
      // Hands only: nothing of a player is drawn — no forearm, leg, thigh or footstool.
      const names: string[] = [];
      model.root.traverse((o) => names.push(o.name.toLowerCase()));
      for (const banned of ['arm', 'leg', 'thigh', 'footstool', 'body_player'])
        expect(
          names.some((n) => n.includes(banned)),
          banned,
        ).toBe(false);
    }
  });

  it('turns the stand’s desk level on its knuckle for the tray, and back', async () => {
    const model = await parseGuitar('guitar');
    const face = () =>
      new THREE.Vector3(0, 1, 0).applyQuaternion(
        model.desk.getWorldQuaternion(new THREE.Quaternion()),
      );
    const knuckle = () => new THREE.Vector3(0, -0.022, -0.1).applyMatrix4(model.desk.matrixWorld);
    model.root.updateMatrixWorld(true);
    const at = knuckle();
    expect(face().y).toBeLessThan(0.5);
    tiltDesk(model, 1);
    model.root.updateMatrixWorld(true);
    expect(face().y).toBeGreaterThan(0.9999);
    expect(knuckle().distanceTo(at)).toBeLessThan(1e-9);
    // The tray's anchor a hair over the level desk, where the sheets lie.
    const top = model.anchors
      .getObjectByName('sheet_anchor_top')!
      .getWorldPosition(new THREE.Vector3());
    expect(top.y - knuckle().y).toBeCloseTo(0.047, 3);
    tiltDesk(model, 0);
    model.root.updateMatrixWorld(true);
    expect(face().y).toBeLessThan(0.5);
  });
});

describe('nickel-silver’s wear (PRD FR-068)', () => {
  it('flats the crowns of frets 1–9 under the strings, and nowhere else', () => {
    for (const id of ['guitar', 'nylon', 'electric'] as const) {
      const neck = NECKS[id];
      for (const profile of neck.wires) {
        const half = PROFILES[profile].widthMm / 2;
        let worn = 0;
        for (let n = 1; n <= neck.frets; n++) {
          const wire = fretX(neck.scaleMm, n);
          for (let s = 0; s < neck.strings; s++) {
            const z = stringZ(neck, s, wire);
            const under = wearAt(neck, profile, wire, z);
            if (n <= WORN_FRETS) {
              // Under the string, on the crown: worn.
              expect(under, `${id} fret ${n} string ${s}`).toBeGreaterThan(0.25);
              worn++;
            } else expect(under, `${id} fret ${n} string ${s}`).toBe(0);
            // Off the crown, between the frets: none.
            expect(wearAt(neck, profile, wire + half + 0.05, z)).toBe(0);
            expect(wearAt(neck, profile, wire - half - 0.05, z)).toBe(0);
          }
          // Between two strings, beyond either's flat: none.
          for (let s = 0; s + 1 < neck.strings; s++) {
            const mid = (stringZ(neck, s, wire) + stringZ(neck, s + 1, wire)) / 2;
            if (Math.abs(stringZ(neck, s, wire) - mid) > FLAT_HALF_MM)
              expect(wearAt(neck, profile, wire, mid)).toBe(0);
          }
        }
        expect(worn).toBe(WORN_FRETS * neck.strings);
      }
    }
  });

  it('wears the middle frets of strings 1–4 most, the deepest flat 0.05 mm at most', () => {
    const neck = NECKS.electric;
    const at = (n: number, s: number) =>
      wearAt(neck, 'mediumJumbo', fretX(neck.scaleMm, n), stringZ(neck, s, fretX(neck.scaleMm, n)));
    expect(at(5, 2)).toBe(1);
    expect(at(5, 2)).toBeGreaterThan(at(1, 2));
    expect(at(5, 2)).toBeGreaterThan(at(9, 2));
    expect(at(5, 2)).toBeGreaterThan(at(5, 0));
    expect(at(5, 2)).toBeGreaterThan(at(5, 5));
    expect(WEAR_MM).toBeLessThanOrEqual(0.05);
  });

  it('leaves the crown the fingertips press onto within 0.05 mm: contact reads the profile', () => {
    const neck = NECKS.electric;
    for (const profile of neck.wires) {
      // The deepest a flat goes, under the most-played string of the most-played fret.
      let deepest = 0;
      for (let x = 0; x < fretX(neck.scaleMm, 10); x += 0.05)
        for (let s = 0; s < neck.strings; s++)
          deepest = Math.max(deepest, WEAR_MM * wearAt(neck, profile, x, stringZ(neck, s, x)));
      expect(deepest).toBeLessThanOrEqual(0.05 + 1e-12);
      expect(crownMm(profile) - deepest).toBeGreaterThanOrEqual(crownMm(profile) - 0.05);
      // Where a fingertip presses is the profile's own crown, worn or not.
      const at = fretContact(neck, 2, 150, profile, new THREE.Vector3());
      const board = boardHeight(neck, stringZ(neck, 2, 150));
      expect(at.y * 1000 - neck.gaugesMm[2]! - board).toBeCloseTo(
        crownMm(profile) * (1 - PRESS_SINK),
        9,
      );
    }
  });

  it('shows only at High and only on nickel-silver; stainless never wears', async () => {
    const model = await parseGuitar('electric');
    const before = model.wires.mediumJumbo!.geometry.getAttribute('position').array.slice();
    showWire(model, { profile: 'mediumJumbo', material: 'nickelSilver' }, true);
    expect(wornShown(model)).toBe(true);
    expect(model.wires.mediumJumbo!.material).toBe(wornWire(model));
    expect(shownWire(model)).toEqual({ profile: 'mediumJumbo', material: 'nickelSilver' });
    for (const high of [false]) {
      showWire(model, { profile: 'mediumJumbo', material: 'nickelSilver' }, high);
      expect(wornShown(model), 'Medium and Low: unworn').toBe(false);
      expect(model.wires.mediumJumbo!.material).toBe(model.metals.nickelSilver);
    }
    showWire(model, { profile: 'jumbo', material: 'stainlessSteel' }, true);
    expect(wornShown(model), 'stainless at High: unworn').toBe(false);
    expect(model.wires.jumbo!.material).toBe(model.metals.stainlessSteel);
    // The crowns' geometry is never touched: the flats are the material's.
    expect(model.wires.mediumJumbo!.geometry.getAttribute('position').array).toEqual(before);
    // Every material the wire can wear, made once: a switch makes none.
    expect(wireMaterials(model)).toEqual([
      model.metals.nickelSilver,
      model.metals.stainlessSteel,
      wornWire(model),
    ]);
    expect(wornWire(model)).toBe(wireMaterials(model)[2]);
  });

  it('draws its flats in the metal’s own shader: polished and level where they wear', async () => {
    const model = await parseGuitar('guitar');
    const worn = wornWire(model);
    const lib = THREE.ShaderLib.physical;
    const shader = {
      vertexShader: lib.vertexShader,
      fragmentShader: lib.fragmentShader,
      uniforms: {} as Record<string, THREE.IUniform>,
    } as unknown as THREE.WebGLProgramParametersWithUniforms;
    worn.onBeforeCompile(shader, {} as THREE.WebGLRenderer);
    expect(shader.vertexShader).toContain('vNeck = position * 1000.0');
    expect(shader.fragmentShader).toContain('float wearW = fretWear();');
    expect(shader.fragmentShader).toContain(
      'roughnessFactor = mix( roughnessFactor, uPolish, wearW );',
    );
    expect(shader.fragmentShader).toContain(
      'normal = normalize( mix( normal, normalize( vUpView ), wearW ) );',
    );
    expect(shader.uniforms.uFretX!.value).toHaveLength(WORN_FRETS);
    expect((shader.uniforms.uFretX!.value as number[])[0]).toBeCloseTo(
      fretX(NECKS.guitar.scaleMm, 1),
      9,
    );
    // One program for every neck's: they differ only in uniforms.
    expect(worn.customProgramCacheKey()).toBe(
      wornWire(await parseGuitar('electric')).customProgramCacheKey(),
    );
  });
});
