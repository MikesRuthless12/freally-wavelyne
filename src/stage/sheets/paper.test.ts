import * as THREE from 'three';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { parsePiano, type PianoId } from '../pianos/load';
import { modelBytes, withoutImages } from '../../score/test/glb';
import { pianoAndPlayer } from '../../score/test/pianos';
import { OVERLAP, SHEET_H, SHEET_W, SheetsLayer, uploadRects } from './paper';
import { sheetPlaces } from './poses';
import type { SheetKind } from '../../sheets/engrave';
import type { SheetView } from '../../sheets/highlight';
import { PAGE_H, PAGE_W } from '../../sheets/page';

const KINDS: SheetKind[] = ['score', 'chords', 'melody', 'counter', 'bass'];

/** A sheet's view as the layer sees it: a canvas and nothing to draw, its playhead `at`. */
const blank = (at: { x: number; y: number; w: number; h: number } | null = null) =>
  ({
    live: document.createElement('canvas'),
    draw: () => false,
    highlighted: () => [],
    setTurnMs: () => {},
    paintsPlayhead: () => {},
    playheadAt: () => at,
    playheadColour: '#2d6a06',
  }) as unknown as SheetView;

/** The piano on stage with `count` sheets on its desk, and which way the player is. */
async function stood(id: PianoId, count: number) {
  const { piano, toward } = await pianoAndPlayer(id);
  const scene = new THREE.Scene();
  scene.add(piano.root);
  const layer = new SheetsLayer();
  layer.place(piano.root, toward);
  layer.set(new Map(KINDS.slice(0, count).map((k) => [k, blank()])));
  scene.updateMatrixWorld(true);
  // The desk's own frame: across it, up it and out of it.
  const desk = sheetPlaces(piano.root, toward)!.desk;
  return { piano, layer, toward, desk };
}

describe.each(['grand', 'acoustic', 'upright', 'honkytonk'] as PianoId[])('the %s desk', (id) => {
  it('has an anchor for the sheets', async () => {
    const piano = await parsePiano(id, withoutImages(modelBytes(id)));
    expect(piano.root.getObjectByName('sheet_anchor_front')).toBeDefined();
  });

  it('stands the paper up the desk, facing the player', async () => {
    const { layer, toward } = await stood(id, 4);
    const m = layer.mesh('chords')!.matrixWorld;
    const rise = new THREE.Vector3().setFromMatrixColumn(m, 1).normalize();
    const face = new THREE.Vector3().setFromMatrixColumn(m, 2).normalize();
    expect(rise.y, 'up the desk').toBeGreaterThan(0.5);
    expect(face.dot(toward), 'toward the player').toBeGreaterThan(0.3);
  });

  /** ⛔ PRD FR-028: no part of the piano reaches into the paper, for 1–5 sheets (instruction 104). */
  it.each([1, 2, 3, 4, 5])('lets nothing of the piano into %i sheets', async (count) => {
    const { piano, desk } = await stood(id, count);
    const toPaper = desk.clone().invert();
    const width = count * SHEET_W - (count - 1) * OVERLAP;
    const v = new THREE.Vector3();
    const inside: string[] = [];
    piano.root.traverse((obj) => {
      const mesh = obj as THREE.Mesh;
      if (!mesh.isMesh || mesh.name.startsWith('sheet_')) return;
      const position = mesh.geometry.getAttribute('position');
      for (let i = 0; i < position.count; i++) {
        v.fromBufferAttribute(position, i).applyMatrix4(mesh.matrixWorld).applyMatrix4(toPaper);
        const onSheet = Math.abs(v.x) <= width / 2 && v.y >= 0 && v.y <= SHEET_H;
        // The paper's own slab: in front of the desk, up to its curl and its steps.
        if (onSheet && v.z > -0.0007 && v.z < 0.008)
          inside.push(
            `${mesh.name} at ${v
              .toArray()
              .map((n) => n.toFixed(4))
              .join(',')}`,
          );
      }
    });
    expect(inside.slice(0, 5)).toEqual([]);
  });

  it('fits four sheets on the desk', async () => {
    const { piano } = await stood(id, 4);
    const anchor = piano.root.getObjectByName('sheet_anchor_front')!;
    const desk = anchor.parent!;
    const box = new THREE.Box3().setFromObject(desk);
    const across = box.max.x - box.min.x;
    expect(4 * SHEET_W - 3 * OVERLAP).toBeLessThanOrEqual(across + 0.002);
  });
});

/** A renderer standing in for three's: what `uploadRects` asks of it, recorded. */
function recording() {
  const calls: unknown[][] = [];
  const kept = new Map<object, Record<string, unknown>>();
  const gl = {
    TEXTURE_2D: 'TEXTURE_2D',
    UNPACK_FLIP_Y_WEBGL: 'FLIP_Y',
    UNPACK_PREMULTIPLY_ALPHA_WEBGL: 'PREMULTIPLY',
    UNPACK_COLORSPACE_CONVERSION_WEBGL: 'COLORSPACE',
    UNPACK_ALIGNMENT: 'ALIGNMENT',
    UNPACK_ROW_LENGTH: 'ROW_LENGTH',
    UNPACK_SKIP_PIXELS: 'SKIP_PIXELS',
    UNPACK_SKIP_ROWS: 'SKIP_ROWS',
    NONE: 'NONE',
    RGBA: 'RGBA',
    UNSIGNED_BYTE: 'UNSIGNED_BYTE',
    generateMipmap: (target: unknown) => calls.push(['generateMipmap', target]),
  };
  const renderer = {
    getContext: () => gl,
    properties: {
      get: (o: object) => {
        if (!kept.has(o)) kept.set(o, {});
        return kept.get(o)!;
      },
    },
    state: {
      bindTexture: (...args: unknown[]) => calls.push(['bindTexture', ...args]),
      pixelStorei: (...args: unknown[]) => calls.push(['pixelStorei', ...args]),
      texSubImage2D: (...args: unknown[]) => calls.push(['texSubImage2D', ...args.slice(0, 6)]),
    },
  };
  /** `texture` as three leaves it once it is on the GPU, with nothing waiting. */
  const onGpu = (texture: THREE.Texture) => {
    renderer.properties.get(texture).__webglTexture = {};
    renderer.properties.get(texture.source).__version = texture.source.version;
  };
  return { renderer: renderer as unknown as THREE.WebGLRenderer, calls, onGpu };
}

describe('a sheet’s changes sent to the GPU (the app leg, 2026-10-25)', () => {
  afterEach(() => vi.restoreAllMocks());
  /** Each rectangle read back from the canvas, as asked. */
  const reads: number[][] = [];
  const readable = () =>
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(
      () =>
        ({
          getImageData: (x: number, y: number, w: number, h: number) => {
            reads.push([x, y, w, h]);
            return { data: new Uint8ClampedArray(w * h * 4) };
          },
        }) as unknown as CanvasRenderingContext2D,
    );
  const canvas = () => {
    const c = document.createElement('canvas');
    c.width = 1448;
    c.height = 2047;
    return c;
  };

  it('only the rectangles that changed, each where it is on the canvas, the mipmaps made again', () => {
    const { renderer, calls, onGpu } = recording();
    readable();
    reads.length = 0;
    const texture = new THREE.CanvasTexture(canvas());
    texture.flipY = false;
    onGpu(texture);
    const version = texture.version;
    const rects = [
      { x: 10, y: 20, w: 4, h: 300 },
      { x: 600, y: 900, w: 30, h: 12 },
    ];
    expect(uploadRects(renderer, texture, rects)).toBe(true);
    const uploads = calls.filter(([what]) => what === 'texSubImage2D');
    expect(uploads).toEqual([
      ['texSubImage2D', 'TEXTURE_2D', 0, 10, 20, 4, 300],
      ['texSubImage2D', 'TEXTURE_2D', 0, 600, 900, 30, 12],
    ]);
    // Each read back alone from its own place on the canvas, never the canvas whole; unflipped.
    expect(reads).toEqual([
      [10, 20, 4, 300],
      [600, 900, 30, 12],
    ]);
    const set = calls
      .filter(([what]) => what === 'pixelStorei')
      .map(([, k, v]) => `${String(k)}=${String(v)}`);
    expect(set).toContain('FLIP_Y=false');
    expect(set).toContain('SKIP_PIXELS=0');
    expect(calls.filter(([what]) => what === 'generateMipmap')).toHaveLength(1);
    // The texture's version untouched: no whole upload asked for.
    expect(texture.version).toBe(version);
  });

  it('nothing when the texture is not on the GPU yet, a whole upload waits, or it is flipped', () => {
    const { renderer, calls, onGpu } = recording();
    readable();
    const rect = [{ x: 0, y: 0, w: 2, h: 2 }];
    const fresh = new THREE.CanvasTexture(canvas());
    fresh.flipY = false;
    expect(uploadRects(renderer, fresh, rect)).toBe(false);
    const waiting = new THREE.CanvasTexture(canvas());
    waiting.flipY = false;
    onGpu(waiting);
    waiting.needsUpdate = true;
    expect(uploadRects(renderer, waiting, rect)).toBe(false);
    const flipped = new THREE.CanvasTexture(canvas());
    onGpu(flipped);
    expect(uploadRects(renderer, flipped, rect)).toBe(false);
    expect(calls).toEqual([]);
  });
});

describe('the playhead over the paper (PRD § 7, 2026-10-25)', () => {
  it('stands where its page puts it, across the sheet and in front of the paper, and hides off it', () => {
    const layer = new SheetsLayer();
    // A strip a page unit wide at the page's middle, over its top quarter.
    const strip = { x: PAGE_W / 2 - 0.5, y: 0, w: 1, h: PAGE_H / 4 };
    let at: typeof strip | null = strip;
    const view = blank();
    (view as unknown as { playheadAt: () => typeof strip | null }).playheadAt = () => at;
    layer.set(new Map([['melody', view]]));
    const line = layer.group.getObjectByName('playhead_melody') as THREE.Mesh;
    expect(line).toBeDefined();
    expect(line.visible).toBe(false);
    layer.update(0, new Set(), 0);
    expect(line.visible).toBe(true);
    // Across the sheet's middle, its top quarter from the top edge down, a hair off the paper.
    expect(line.position.x).toBeCloseTo(0, 6);
    expect(line.position.y).toBeCloseTo(SHEET_H * (1 - 1 / 8), 6);
    expect(line.position.z).toBeGreaterThan(0);
    expect(line.position.z).toBeLessThan(0.001);
    expect(line.scale.x).toBeCloseTo(SHEET_W / PAGE_W, 9);
    expect(line.scale.y).toBeCloseTo(SHEET_H / 4, 6);
    at = null;
    layer.update(0, new Set(), 0);
    expect(line.visible).toBe(false);
  });
});
