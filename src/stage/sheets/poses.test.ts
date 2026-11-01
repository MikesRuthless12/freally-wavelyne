import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import type { PianoId, PianoModel } from '../pianos/load';
import { PianoDressing } from '../pianos/viewState';
import { pianoAndPlayer } from '../../score/test/pianos';
import { sheetAt } from './fold';
import { SHEET_W, sheetGeometry } from './paper';
import { deskPose, lidPose, sheetPlaces, trayPose, type SheetPlaces } from './poses';

const PIANOS: PianoId[] = ['grand', 'acoustic', 'upright', 'honkytonk'];

/** The piano on stage, where its player is, and its sheets' places. */
async function stood(id: PianoId) {
  const { piano, toward } = await pianoAndPlayer(id);
  return {
    piano,
    places: sheetPlaces(piano.root, toward)!,
    dressing: new PianoDressing(piano.root),
  };
}

const geometry = sheetGeometry();
const position = geometry.getAttribute('position');
/** A sheet's own lines, on its surface: its edges and a line up it at every column. */
const LINES: [number, number][] = (() => {
  const columns = position.count / 2;
  const lines: [number, number][] = [];
  for (let c = 0; c < columns; c++) {
    lines.push([c, c + columns]); // up the sheet
    if (c + 1 < columns) lines.push([c, c + 1], [c + columns, c + 1 + columns]); // its foot and its head
  }
  return lines;
})();

const ray = new THREE.Raycaster();
const a = new THREE.Vector3();
const b = new THREE.Vector3();

/** Whether any of `matrix`'s sheet lines passes through `mesh`. */
function crosses(matrix: THREE.Matrix4, mesh: THREE.Object3D): boolean {
  for (const [i, j] of LINES) {
    a.fromBufferAttribute(position, i).applyMatrix4(matrix);
    b.fromBufferAttribute(position, j).applyMatrix4(matrix);
    const length = a.distanceTo(b);
    ray.set(a, b.clone().sub(a).normalize());
    ray.far = length;
    if (ray.intersectObject(mesh, false).length > 0) return true;
  }
  return false;
}

/** The piano's parts, each with its box where `lay` has put it. */
function parts(piano: PianoModel): { mesh: THREE.Mesh; box: THREE.Box3 }[] {
  piano.root.updateMatrixWorld(true);
  const found: { mesh: THREE.Mesh; box: THREE.Box3 }[] = [];
  piano.root.traverse((obj) => {
    const mesh = obj as THREE.Mesh;
    if (mesh.isMesh) found.push({ mesh, box: new THREE.Box3().setFromObject(mesh) });
  });
  return found;
}

/** A sheet as a mesh at `matrix`, for the others' lines to cross. */
function paper(matrix: THREE.Matrix4): THREE.Mesh {
  const mesh = new THREE.Mesh(geometry, new THREE.MeshBasicMaterial({ side: THREE.DoubleSide }));
  mesh.matrixAutoUpdate = false;
  mesh.matrix.copy(matrix);
  mesh.matrixWorld.copy(matrix);
  return mesh;
}

/** What touches what at `lay`, `fan`: every sheet against the piano and against each other. */
function clashes(
  piano: PianoModel,
  dressing: PianoDressing,
  places: SheetPlaces,
  count: number,
  lay: number,
  fan: number,
  mirror: boolean,
): string[] {
  dressing.apply(lay);
  const all = parts(piano);
  const sheets = Array.from({ length: count }, (_, i) =>
    sheetAt(places, i, count, lay, fan, mirror),
  );
  const found: string[] = [];
  const at = `lay ${lay.toFixed(3)} fan ${fan.toFixed(2)}${mirror ? ' mirrored' : ''}`;
  sheets.forEach((matrix, i) => {
    const box = new THREE.Box3()
      .setFromBufferAttribute(position as THREE.BufferAttribute)
      .applyMatrix4(matrix)
      .expandByScalar(0.002);
    for (const { mesh, box: partBox } of all) {
      if (partBox.intersectsBox(box) && crosses(matrix, mesh))
        found.push(`sheet ${i}/${count} into ${mesh.name} at ${at}`);
    }
    sheets.forEach((other, j) => {
      if (j !== i && crosses(matrix, paper(other)))
        found.push(`sheet ${i} through sheet ${j} of ${count} at ${at}`);
    });
  });
  return found;
}

/** Every state a move between views passes through — interrupted ones too: the whole square of lay and fan. */
const STATES: [number, number][] = [];
for (let l = 0; l <= 40; l++) for (const f of [0, 0.25, 0.5, 0.75, 1]) STATES.push([l / 40, f]);

describe.each(PIANOS)('the %s', (id) => {
  it.each([1, 3, 5])(
    'moves %i sheets between the desk, the side and the lid touching nothing, the piano or each other',
    async (count) => {
      const { piano, places, dressing } = await stood(id);
      const found: string[] = [];
      for (const mirror of [false, true]) {
        for (const [lay, fan] of STATES) {
          found.push(...clashes(piano, dressing, places, count, lay, fan, mirror));
          if (found.length > 4) break;
        }
      }
      expect(found.slice(0, 5)).toEqual([]);
    },
    120_000,
  );

  it('lays the sheets flat on the closed lid, side by side, reading upright from the player', async () => {
    const { places } = await stood(id);
    const m = lidPose(places, 0, 5);
    const rise = new THREE.Vector3().setFromMatrixColumn(m, 1);
    const face = new THREE.Vector3().setFromMatrixColumn(m, 2);
    expect(face.y, 'face up').toBeCloseTo(1, 5);
    expect(rise.z, 'its top away from the player').toBeCloseTo(-1, 5);
    const left = new THREE.Vector3().setFromMatrixPosition(lidPose(places, 0, 5)).x;
    const next = new THREE.Vector3().setFromMatrixPosition(lidPose(places, 1, 5)).x;
    expect(next - left - SHEET_W).toBeCloseTo(0.01, 5);
  });

  it('stands one to six sheets centred on the desk, the lid and a stand’s tray, whatever the song brings (TASK-100)', async () => {
    const { places } = await stood(id);
    const toDesk = places.desk.clone().invert();
    const at = new THREE.Vector3();
    for (let count = 1; count <= 6; count++) {
      const middle = (pose: (i: number) => THREE.Matrix4, local?: THREE.Matrix4) => {
        let sum = 0;
        for (let i = 0; i < count; i++) {
          const m = pose(i);
          if (local) m.premultiply(local);
          sum += at.setFromMatrixPosition(m).x;
        }
        return sum / count;
      };
      const said = `${count} sheet${count > 1 ? 's' : ''}`;
      expect(
        middle((i) => deskPose(places, i, count, 0, false), toDesk),
        `${said} on the desk`,
      ).toBeCloseTo(0, 6);
      expect(
        middle((i) => lidPose(places, i, count)),
        `${said} on the lid`,
      ).toBeCloseTo(0, 6);
      expect(
        middle((i) => trayPose(places, i, count)),
        `${said} on a tray`,
      ).toBeCloseTo(0, 6);
    }
  });

  it('turns each sheet on the desk toward the side camera in Side', async () => {
    const { places } = await stood(id);
    for (const mirror of [false, true]) {
      const face = new THREE.Vector3().setFromMatrixColumn(deskPose(places, 2, 5, 1, mirror), 2);
      expect(Math.sign(face.x), mirror ? 'toward the bass end' : 'toward the treble end').toBe(
        mirror ? -1 : 1,
      );
      expect(face.z, 'still toward the player').toBeGreaterThan(0.5);
    }
  });

  it('closes a grand for Top and opens it again, and leaves an upright as it is', async () => {
    const { piano, dressing } = await stood(id);
    const lid = piano.root.getObjectByName('lid_panel')!;
    // As the render would: the moved parts' world matrices brought up to date first.
    const boxOf = (name: string) => {
      piano.root.updateMatrixWorld(true);
      return new THREE.Box3().setFromObject(piano.root.getObjectByName(name)!);
    };
    const height = () => boxOf(lid.name).max.y;
    dressing.apply(0);
    const open = height();
    dressing.apply(1);
    const closed = height();
    dressing.apply(0);
    expect(height()).toBeCloseTo(open, 6);
    if (id === 'grand' || id === 'acoustic') {
      expect(closed, 'the lid down on its rim').toBeLessThan(open - 0.5);
      const desk = boxOf('desk_panel');
      dressing.apply(1);
      const flat = boxOf('desk_panel');
      expect(flat.max.y, 'the desk folded flat').toBeLessThan(desk.max.y - 0.2);
      expect(flat.max.y, 'under the closed lid').toBeLessThan(closed - 0.022);
    } else expect(closed).toBeCloseTo(open, 6);
  });
});
