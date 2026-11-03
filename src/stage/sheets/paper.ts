/**
 * The sheets in the scene (PRD FR-028): one sheet of paper per part present
 * and the full score before them (owner instruction 104), 0.205 × 0.290 m
 * with a slight curl at its edges, matte, its printed page a canvas texture —
 * standing on the music desk in Front, 1–5 sheets centred on the desk's
 * `sheet_anchor_front`, overlapping by 5 mm, in sheet order left to right
 * (five overhang a grand's 0.86 m desk by about 7 cm a side, as paper does,
 * touching nothing); turned toward the camera in Side; lying flat on the
 * closed lid in Top — and on their way between, as the view's lay and fan
 * say (`poses.ts`, `fold.ts`).
 *
 * Which of the desk anchor's axes runs up the desk and which faces the
 * player is read from the model, not assumed.
 */

import * as THREE from 'three';

import { sheetAt } from './fold';
import { sheetPlaces, type SheetPlaces } from './poses';
// ⛔ The engraver's page size and the highlighter's types — Phase M4's (`LEFT-FOR-M4.md` step 1).
// ⚠ The two numbers from `page.ts`, which holds no VexFlow: the stage's chunk never brings the
// engraver, which comes through its own door (`src/sheets/open.ts`). The types are erased.
import type { SheetKind } from '../../sheets/engrave';
import type { Rect, SheetView } from '../../sheets/highlight';
import { PAGE_H, PAGE_W } from '../../sheets/page';

/** A sheet of paper, in metres. */
export const SHEET_W = 0.205;
export const SHEET_H = 0.29;
/** How far neighbouring sheets overlap. */
export const OVERLAP = 0.005;
/** The gap between sheets lying side by side on a closed lid (PRD FR-028). */
export const TOP_GAP = 0.01;
/** A dimmed sheet's paper: this share of its light (a part Backing leaves silent). */
const DIMMED = 0.45;
/** How far the paper's side edges curl toward the player. */
const CURL = 0.004;
/** How far the playhead stands off the paper: in front of it, under no depth fight. */
const LINE_LIFT = 0.0003;
/** The playhead's quad, a unit square scaled to its strip (one for every sheet). */
const LINE = new THREE.PlaneGeometry(1, 1);

/** How far the paper curls toward the player at `x` across the sheet (its side edges' curl). */
const curlAt = (x: number) => CURL * (x / (SHEET_W / 2)) ** 2;

/** The anchor's own axes, as the desk's width, its rise and its face. */
export function deskFrame(anchor: THREE.Object3D, towardPlayer: THREE.Vector3): THREE.Matrix4 {
  anchor.updateWorldMatrix(true, false);
  const world = new THREE.Matrix3().setFromMatrix4(anchor.matrixWorld);
  const axes = [new THREE.Vector3(1, 0, 0), new THREE.Vector3(0, 1, 0), new THREE.Vector3(0, 0, 1)];
  const inWorld = axes.map((a) => a.clone().applyMatrix3(world).normalize());
  // Up the desk: the local axis (either way) whose world direction rises most.
  let up = 0;
  let upSign = 1;
  inWorld.forEach((v, i) => {
    if (i !== 0 && Math.abs(v.y) > Math.abs(inWorld[up]!.y)) {
      up = i;
      upSign = Math.sign(v.y) || 1;
    }
  });
  if (up === 0) up = 1;
  const rise = axes[up]!.clone().multiplyScalar(upSign);
  const width = axes[0]!.clone();
  let face = new THREE.Vector3().crossVectors(width, rise);
  // The face must look at the player; if not, the width runs the other way.
  if (face.clone().applyMatrix3(world).dot(towardPlayer) < 0) {
    width.negate();
    face = new THREE.Vector3().crossVectors(width, rise);
  }
  return new THREE.Matrix4().makeBasis(width, rise, face);
}

/** One sheet's geometry: a plane from the desk's ledge up, its side edges curled. */
export function sheetGeometry(): THREE.BufferGeometry {
  const geometry = new THREE.PlaneGeometry(SHEET_W, SHEET_H, 16, 1);
  geometry.translate(0, SHEET_H / 2, 0);
  const position = geometry.getAttribute('position');
  for (let i = 0; i < position.count; i++) position.setZ(i, curlAt(position.getX(i)));
  position.needsUpdate = true;
  geometry.computeVertexNormals();
  return geometry;
}

interface Sheet {
  kind: SheetKind;
  view: SheetView;
  mesh: THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial>;
  texture: THREE.CanvasTexture;
  /**
   * The playhead, drawn over the paper rather than painted into its page (⛔ a moving line
   * repainted into six pages each frame held the frame over PRD § 7's 4 ms), and its colour.
   */
  line: THREE.Mesh<THREE.PlaneGeometry, THREE.MeshStandardMaterial>;
  colour: THREE.Color;
}

/**
 * ⛔ **Only what changed goes up** (found by the app leg's frame benchmark, 2026-10-25: while a
 * song played the stage held each frame some 400 ms, every sheet's whole canvas — 18 million
 * pixels — sent each frame for a playhead two pixels wide): `rects` of `texture`'s canvas, each
 * read back alone (`getImageData`: ⚠ a canvas handed to WebGL whole is copied whole, even for a
 * rectangle of it) and copied into its texture on the GPU, its mipmaps made again there. Through
 * three's own state, so its cache of what is bound and set stays true. `false` while the texture
 * is not on the GPU yet, or a whole upload waits: the caller sends it whole. The texture must be
 * unflipped (`flipY` false): a canvas row is the texture's row.
 */
export function uploadRects(
  renderer: THREE.WebGLRenderer,
  texture: THREE.CanvasTexture,
  rects: readonly Rect[],
): boolean {
  const gpu = renderer.properties.get(texture) as { __webglTexture?: WebGLTexture };
  const source = renderer.properties.get(texture.source) as { __version?: number };
  if (!gpu.__webglTexture || source.__version !== texture.source.version || texture.flipY)
    return false;
  const read = texture.image.getContext('2d', {
    willReadFrequently: true,
  });
  if (!read) return false;
  const gl = renderer.getContext() as WebGL2RenderingContext;
  const { state } = renderer;
  state.bindTexture(gl.TEXTURE_2D, gpu.__webglTexture);
  // The bytes as read: unflipped, unpremultiplied, rows of four-byte pixels end to end.
  state.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
  state.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
  state.pixelStorei(gl.UNPACK_ALIGNMENT, 4);
  state.pixelStorei(gl.UNPACK_ROW_LENGTH, 0);
  state.pixelStorei(gl.UNPACK_SKIP_PIXELS, 0);
  state.pixelStorei(gl.UNPACK_SKIP_ROWS, 0);
  for (const { x, y, w, h } of rects) {
    const { data } = read.getImageData(x, y, w, h);
    state.texSubImage2D(gl.TEXTURE_2D, 0, x, y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, data);
  }
  const mipmapped =
    texture.minFilter !== THREE.LinearFilter && texture.minFilter !== THREE.NearestFilter;
  if (texture.generateMipmaps && mipmapped) gl.generateMipmap(gl.TEXTURE_2D);
  return true;
}

/** The sheets on the stage. */
export class SheetsLayer {
  /** In the piano's space; its children are the sheets. */
  readonly group = new THREE.Group();
  private sheets: Sheet[] = [];
  private anisotropy = 1;
  /** Where the piano on stage lets them stand and lie. */
  private places: SheetPlaces | null = null;
  /** Where they are now: the view's lay and fan, and the side it is seen from. */
  private at = { lay: 0, fan: 0, mirror: false };
  /** How long half a page takes to turn (PRD FR-116). */
  private turnMs = 0;
  /** The renderer the sheets' textures live on: what changed goes up through it. */
  private renderer: THREE.WebGLRenderer | null = null;

  constructor() {
    this.group.name = 'sheets';
  }

  /** The renderer drawing the sheets: their textures' changes are sent through it. */
  setRenderer(renderer: THREE.WebGLRenderer): void {
    this.renderer = renderer;
  }

  setAnisotropy(value: number): void {
    this.anisotropy = value;
    for (const sheet of this.sheets) sheet.texture.anisotropy = value;
  }

  /**
   * Stand the paper on the piano under `root`, its player toward `towardPlayer` — on a music
   * stand whose desk is a tray in Top, `tray` (a guitar's, PRD FR-062).
   */
  place(root: THREE.Object3D | null, towardPlayer: THREE.Vector3, tray = false): void {
    this.group.removeFromParent();
    this.places = root ? sheetPlaces(root, towardPlayer, tray) : null;
    if (!root || !this.places) return;
    root.add(this.group);
    this.pose(this.at.lay, this.at.fan, this.at.mirror, true);
  }

  /** Each sheet where the view's `lay` and `fan` put it, seen from the bass end if `mirror`. */
  pose(lay: number, fan: number, mirror: boolean, always = false): void {
    const at = this.at;
    if (!always && lay === at.lay && fan === at.fan && mirror === at.mirror) return;
    this.at = { lay, fan, mirror };
    if (!this.places) return;
    const count = this.sheets.length;
    this.sheets.forEach(({ mesh }, i) => {
      sheetAt(this.places!, i, count, lay, fan, mirror, mesh.matrix);
      mesh.matrixWorldNeedsUpdate = true;
    });
  }

  /**
   * The sheets of parts that do not sound (PRD FR-063: a guitar's Backing off), dimmed; the
   * rest as printed.
   */
  setDimmed(kinds: ReadonlySet<SheetKind>): void {
    this.dimmed = kinds;
    for (const sheet of this.sheets) {
      const light = kinds.has(sheet.kind) ? DIMMED : 1;
      sheet.mesh.material.color.setScalar(light);
      sheet.line.material.color.copy(sheet.colour).multiplyScalar(light);
    }
  }

  private dimmed: ReadonlySet<SheetKind> = new Set();

  /** The sheets for `views` (in sheet order), replacing any before. */
  set(views: Map<SheetKind, SheetView> | null): void {
    for (const sheet of this.sheets) {
      sheet.mesh.removeFromParent();
      sheet.mesh.geometry.dispose();
      sheet.mesh.material.dispose();
      sheet.line.material.dispose();
      sheet.texture.dispose();
    }
    this.sheets = [];
    if (!views) return;
    for (const [kind, view] of views) {
      const texture = new THREE.CanvasTexture(view.live);
      texture.colorSpace = THREE.SRGBColorSpace;
      texture.anisotropy = this.anisotropy;
      // The canvas's rows as the texture's, unflipped — so a changed rectangle goes up where it
      // is (`uploadRects`) — and turned the right way up where it is sampled.
      texture.flipY = false;
      texture.repeat.set(1, -1);
      texture.offset.set(0, 1);
      const material = new THREE.MeshStandardMaterial({
        map: texture,
        roughness: 0.9,
        metalness: 0,
      });
      view.setTurnMs(this.turnMs);
      const mesh = new THREE.Mesh(sheetGeometry(), material);
      mesh.name = `sheet_${kind}`;
      mesh.matrixAutoUpdate = false;
      mesh.castShadow = false;
      mesh.receiveShadow = true;
      if (this.dimmed.has(kind)) material.color.setScalar(DIMMED);
      // The playhead over the paper, lit as the paper is; the page itself no longer carries it.
      view.paintsPlayhead(false);
      const colour = new THREE.Color(view.playheadColour);
      const line = new THREE.Mesh(
        LINE,
        new THREE.MeshStandardMaterial({
          color: colour.clone().multiplyScalar(this.dimmed.has(kind) ? DIMMED : 1),
          roughness: 0.9,
          metalness: 0,
          polygonOffset: true,
          polygonOffsetFactor: -1,
          polygonOffsetUnits: -2,
        }),
      );
      line.name = `playhead_${kind}`;
      line.visible = false;
      line.receiveShadow = true;
      mesh.add(line);
      this.group.add(mesh);
      this.sheets.push({ kind, view, mesh, texture, line, colour });
    }
    this.pose(this.at.lay, this.at.fan, this.at.mirror, true);
  }

  /** How long half a page takes to turn, on every sheet; 0 cuts. */
  setTurnMs(ms: number): void {
    this.turnMs = ms;
    for (const sheet of this.sheets) sheet.view.setTurnMs(ms);
  }

  /** Whether a sheet's page is turning (the stage draws on until it lands). */
  get turning(): boolean {
    return this.sheets.some((sheet) => sheet.view.turning);
  }

  /**
   * Each sheet at `tick` and the clock's `now`, its sounding notes lit; of the textures that
   * changed, only the rectangles that did go up.
   */
  update(tick: number, sounding: Set<number>, now: number): boolean {
    let changed = false;
    for (const sheet of this.sheets) {
      if (sheet.view.draw(tick, sounding, now)) {
        const rects = sheet.view.takeChanged();
        if (rects === 'all' || !this.renderer || !uploadRects(this.renderer, sheet.texture, rects))
          sheet.texture.needsUpdate = true;
        changed = true;
      }
      // The playhead's strip, from page units onto the paper.
      const at = sheet.view.playheadAt();
      const { line } = sheet;
      line.visible = at !== null;
      if (at) {
        const x = ((at.x + at.w / 2) / PAGE_W - 0.5) * SHEET_W;
        line.position.set(x, (1 - (at.y + at.h / 2) / PAGE_H) * SHEET_H, curlAt(x) + LINE_LIFT);
        line.scale.set((at.w / PAGE_W) * SHEET_W, (at.h / PAGE_H) * SHEET_H, 1);
      }
    }
    return changed;
  }

  /** The note ids lit on `kind`'s sheet (the test hook). */
  highlighted(kind: SheetKind): number[] {
    return this.sheets.find((s) => s.kind === kind)?.view.highlighted() ?? [];
  }

  /** The page each band of `kind`'s sheet shows (the test hook). */
  pages(kind: SheetKind): number[] {
    return this.sheets.find((s) => s.kind === kind)?.view.shown() ?? [];
  }

  /** The syllables lit on `kind`'s sheet (the test hook). */
  litWords(kind: SheetKind): string[] {
    return this.sheets.find((s) => s.kind === kind)?.view.litWords() ?? [];
  }

  /** Sheet `kind` as engraved and lit, if it is on the desk (the sheet reader's source, TASK-378). */
  view(kind: SheetKind): SheetView | null {
    return this.sheets.find((s) => s.kind === kind)?.view ?? null;
  }

  /** Sheet `kind`'s paper, if it is on the desk. */
  mesh(kind: SheetKind): THREE.Object3D | null {
    return this.sheets.find((s) => s.kind === kind)?.mesh ?? null;
  }

  /** How many sheets are on the desk. */
  get count(): number {
    return this.sheets.length;
  }

  /** The sheets on the desk, left to right. */
  kinds(): SheetKind[] {
    return this.sheets.map((s) => s.kind);
  }

  /** The sheet under a ray, for sheet focus (TASK-055). */
  hit(raycaster: THREE.Raycaster): SheetKind | null {
    const found = raycaster.intersectObjects(
      this.sheets.map((s) => s.mesh),
      false,
    )[0];
    return found ? (this.sheets.find((s) => s.mesh === found.object)?.kind ?? null) : null;
  }

  dispose(): void {
    this.set(null);
    this.group.removeFromParent();
  }
}
