/**
 * Key-front labels (PRD FR-012, roadmap TASK-027): every key's name printed on
 * its front face, facing the player — white keys in dark ink, black keys in
 * white (owner, 2026-10-12: *"the notes of the actual keys … need to be placed
 * on the front of the keys facing the end user"*). One atlas holds all 88
 * names (60 = C4, MIDI Master's convention); each key has its own quad, all in one mesh.
 *
 * A name fades out over 60 ms as its key goes down and back in over 90 ms
 * after release — a pure function of the key's note and the clock, so the
 * stage stays a function of time.
 */

import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

import type { KeyLabels } from '../../score/state/prefs';
import {
  BLACK_FRONT_Z,
  BLACK_LABEL,
  BLACK_RISE,
  PIVOT_DEPTH,
  WHITE_FRONT,
  WHITE_LABEL,
  keyName,
  type KeyNote,
  type KeyPlace,
} from './keys';

/** A name is gone this long after its key starts down (FR-012). */
export const LABEL_OUT_MS = 60;
/** …and back this long after its key is released. */
export const LABEL_IN_MS = 90;

/**
 * How visible a key's name is at `now` (0–1) while `note` governs the key:
 * 1 at rest, 0 within LABEL_OUT_MS of the strike, 1 again within LABEL_IN_MS of
 * the release (from wherever a very short note left it).
 */
export function labelOpacityAt(note: KeyNote | null, now: number): number {
  if (!note || now < note.start) return 1;
  const out = (t: number) => 1 - Math.min(1, (t - note.start) / LABEL_OUT_MS);
  if (now < note.end) return out(now);
  const atRelease = out(note.end);
  return atRelease + (1 - atRelease) * Math.min(1, (now - note.end) / LABEL_IN_MS);
}

/** Whether a key's name is drawn at all in `mode`. */
export const labelShown = (mode: KeyLabels, black: boolean) =>
  mode === 'all' || (mode === 'white' && !black);

/**
 * Where a key's name sits on a model's key, in the key's own frame (its origin
 * on the balance rail, PIVOT_DEPTH behind the white keys' front edge): centred
 * on the front face, a hair in front of it. A black key's front leans back
 * 2 mm over its height (`art/blender/keyboard.py`), so its name leans with it.
 */
export function labelOnKey(black: boolean): { y: number; z: number; tilt: number } {
  if (!black) return { y: -WHITE_FRONT / 2, z: PIVOT_DEPTH + 0.0004, tilt: 0 };
  const lean = 0.002 / 0.022;
  // The face at the name's centre (BLACK_RISE / 2 above the whites, 16 mm up a 22 mm front).
  const back = lean * (0.01 + BLACK_RISE / 2);
  return {
    y: BLACK_RISE / 2,
    z: PIVOT_DEPTH + BLACK_FRONT_Z - back + 0.0004,
    tilt: -Math.atan(lean),
  };
}

/** The label atlas: one 128 × 64 cell per key. */
const CELL = { width: 128, height: 64 };
const COLUMNS = 8;

/**
 * A texture drawn on `canvas` by `draw`, and ⚠ drawn again when the vendored
 * fonts finish loading (then `redrawn`), so its text ends in Noto Sans rather
 * than whatever the system had first.
 */
export function fontTexture(
  canvas: HTMLCanvasElement,
  draw: (ctx: CanvasRenderingContext2D) => void,
  redrawn: () => void = () => {},
): THREE.CanvasTexture {
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  const paint = () => {
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    draw(ctx);
    texture.needsUpdate = true;
  };
  paint();
  void document.fonts?.ready.then(() => {
    paint();
    redrawn();
  });
  return texture;
}

/** Every key's name drawn once into one texture: dark ink for the whites, white for the blacks. */
function labelAtlas(keys: readonly KeyPlace[], redrawn: () => void): THREE.CanvasTexture {
  const canvas = document.createElement('canvas');
  canvas.width = CELL.width * COLUMNS;
  canvas.height = CELL.height * Math.ceil(keys.length / COLUMNS);
  const texture = fontTexture(
    canvas,
    (ctx) => {
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      keys.forEach((key, i) => {
        const x = (i % COLUMNS) * CELL.width + CELL.width / 2;
        const y = Math.floor(i / COLUMNS) * CELL.height + CELL.height / 2;
        // A cell is stretched onto its key's front: drawn wider by what the
        // front's shape squeezes, so the letters land in their own proportions.
        const size = key.black ? BLACK_LABEL : WHITE_LABEL;
        const stretch = CELL.width / size.width / (CELL.height / size.height);
        ctx.save();
        ctx.translate(x, y + 3);
        ctx.scale(stretch, 1);
        // eslint-disable-next-line no-restricted-syntax -- the ink printed on the key itself, not the theme's
        ctx.fillStyle = key.black ? '#f6f6f2' : '#1f1e1b';
        ctx.font = `800 ${key.black ? 44 : 52}px 'Noto Sans', 'Noto Music', sans-serif`;
        ctx.fillText(keyName(key.pitch), 0, 0, (CELL.width - 6) / stretch);
        ctx.restore();
      });
    },
    redrawn,
  );
  texture.anisotropy = 4;
  return texture;
}

/** A label plane whose UVs pick cell `index` out of the atlas. */
function labelPlane(index: number, rows: number, width: number, height: number) {
  const plane = new THREE.PlaneGeometry(width, height);
  const uv = plane.attributes.uv;
  const u0 = (index % COLUMNS) / COLUMNS;
  const v0 = 1 - (Math.floor(index / COLUMNS) + 1) / rows;
  for (let i = 0; i < uv!.count; i++) {
    uv!.setXY(i, u0 + uv!.getX(i) / COLUMNS, v0 + uv!.getY(i) / rows);
  }
  return plane;
}

/** Scratch for `place`, so a frame allocates nothing. */
const CORNER = new THREE.Vector3();

/**
 * The 88 names: one quad per key, in keyboard order, all of them one mesh — one draw call, not
 * 88 (PRD § 7) — each quad placed by the stage (`place`) and faded in its own vertices.
 */
export class KeyLabelSet {
  /** Every name; the stage hangs it where the keys are and places each one. */
  readonly mesh: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  /** Each quad's four corners in its own frame, as `place` starts from. */
  private readonly corners: Float32Array;
  /** Each key's opacity as last set, so a new mode keeps it. */
  private readonly set: Float32Array;
  private readonly atlas: THREE.CanvasTexture;
  private readonly keys: readonly KeyPlace[];
  private readonly index = new Map<number, number>();
  private mode: KeyLabels = 'all';

  constructor(keys: readonly KeyPlace[], redrawn: () => void) {
    this.keys = keys;
    this.atlas = labelAtlas(keys, redrawn);
    const rows = Math.ceil(keys.length / COLUMNS);
    const planes = keys.map((key, i) => {
      this.index.set(key.pitch, i);
      const size = key.black ? BLACK_LABEL : WHITE_LABEL;
      return labelPlane(i, rows, size.width, size.height);
    });
    const geometry = mergeGeometries(planes);
    for (const plane of planes) plane.dispose();
    this.corners = (geometry.attributes.position!.array as Float32Array).slice();
    (geometry.attributes.position as THREE.BufferAttribute).setUsage(THREE.DynamicDrawUsage);
    // White, so the atlas's ink is untouched; its alpha is the key's opacity.
    const colour = new THREE.BufferAttribute(new Float32Array(keys.length * 16).fill(1), 4);
    geometry.setAttribute('color', colour.setUsage(THREE.DynamicDrawUsage));
    this.set = new Float32Array(keys.length).fill(1);
    this.mesh = new THREE.Mesh(
      geometry,
      new THREE.MeshBasicMaterial({
        map: this.atlas,
        vertexColors: true,
        transparent: true,
        depthWrite: false,
        polygonOffset: true,
        polygonOffsetFactor: -2,
      }),
    );
    this.mesh.name = 'key_labels';
    // Its quads move with their keys every frame: no bounds to cull by.
    this.mesh.frustumCulled = false;
  }

  /** Key `i`'s name where `matrix` puts it, in the frame of the mesh's parent. */
  place(i: number, matrix: THREE.Matrix4): void {
    const position = this.mesh.geometry.attributes.position as THREE.BufferAttribute;
    for (let c = i * 4; c < i * 4 + 4; c++) {
      CORNER.fromArray(this.corners, c * 3).applyMatrix4(matrix);
      position.setXYZ(c, CORNER.x, CORNER.y, CORNER.z);
    }
    position.needsUpdate = true;
  }

  /** Settings → Key labels: all keys, the white keys, or none. */
  setMode(mode: KeyLabels): void {
    this.mode = mode;
    this.keys.forEach((_, i) => this.setOpacity(i, this.set[i]!));
  }

  /** Key `i`'s name at `opacity` (0–1); none of it when its mode leaves it out. */
  setOpacity(i: number, opacity: number): void {
    this.set[i] = opacity;
    const alpha = labelShown(this.mode, this.keys[i]!.black) ? opacity : 0;
    const colour = this.mesh.geometry.attributes.color as THREE.BufferAttribute;
    if (colour.getW(i * 4) === Math.fround(alpha)) return;
    for (let c = i * 4; c < i * 4 + 4; c++) colour.setW(c, alpha);
    colour.needsUpdate = true;
  }

  /** What a reader sees of `pitch`'s name now: 0 when it is not drawn (the test hook's answer). */
  opacity(pitch: number): number {
    const i = this.index.get(pitch);
    if (i === undefined) return 0;
    return (this.mesh.geometry.attributes.color as THREE.BufferAttribute).getW(i * 4);
  }

  dispose(): void {
    this.mesh.geometry.dispose();
    this.mesh.material.dispose();
    this.atlas.dispose();
  }
}
