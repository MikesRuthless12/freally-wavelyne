import { afterEach, describe, expect, it, vi } from 'vitest';
import * as THREE from 'three';

import PASSAGES from '../../crates/wavelyne-score/tests/page/ipc-fixtures.json';
import { VisualClock } from '../score/state/transport';
import type { StageSong } from './input';
import { KEY_DIP, place } from './pianos/keys';
import { original } from './pianos/load';
import { Stage, frontEdgeDrop } from './Stage';
import { percentile } from './quality';
import {
  HAND_KEYS,
  POSES,
  STEP_SECONDS,
  buildHand,
  digitRoot,
  fingerPress,
  keyPress,
  tipAt,
  tipOf,
  wristOf,
} from './spike';
import type * as ThreeModule from 'three';
import type * as PianoLoadModule from './pianos/load';

/**
 * jsdom has no WebGL: a renderer that only counts the frames it is asked to draw — and keeps what
 * it clears, and where (TASK-385's ring, drawn by the canvas).
 */
const drawn = vi.hoisted(() => ({ frames: 0, cleared: [] as [string, ...unknown[]][], lost: 0 }));
vi.mock('three', async (importOriginal) => {
  const three = await importOriginal<typeof ThreeModule>();
  class WebGLRenderer {
    shadowMap = { enabled: false, type: 0 };
    capabilities = { getMaxAnisotropy: () => 1 };
    render() {
      drawn.frames += 1;
    }
    // What the stage reads of a real renderer: its counts and its (here, no) context.
    info = { autoReset: true, reset() {}, render: { calls: 0, triangles: 0 } };
    getContext() {
      return null;
    }
    setPixelRatio() {}
    setSize() {}
    setClearColor(colour: InstanceType<typeof three.Color> | number, alpha: number) {
      const hex = typeof colour === 'number' ? colour : colour.getHex();
      drawn.cleared.push(['colour', hex.toString(16).padStart(6, '0'), alpha]);
    }
    setRenderTarget(target: unknown) {
      drawn.cleared.push(['target', target]);
    }
    setScissorTest(on: boolean) {
      drawn.cleared.push(['scissorTest', on]);
    }
    setScissor(x: number, y: number, width: number, height: number) {
      drawn.cleared.push(['scissor', x, y, width, height]);
    }
    clear(colour: boolean, depth: boolean, stencil: boolean) {
      drawn.cleared.push(['clear', colour, depth, stencil]);
    }
    dispose() {}
    // ⛔ R1-2: the context given back as the stage goes, counted.
    forceContextLoss() {
      drawn.lost += 1;
    }
  }
  return { ...three, WebGLRenderer };
});
/**
 * …and so no studio to render into an environment map: a plain texture stands in. ⚠ The rendered
 * studio's file never comes — unless a case hands one over (`studio.file`, R1-2).
 */
const studio = vi.hoisted((): { file: unknown } => ({ file: null }));
vi.mock('./studio', async () => {
  const three = await import('three');
  return {
    studioEnvironment: () => new three.Texture(),
    loadStudio: () => (studio.file === null ? new Promise(() => {}) : Promise.resolve(studio.file)),
    studioFromFile: () => new three.Texture(),
  };
});
/** …and the frame goes straight to the renderer: no render targets in jsdom. */
const pipeline = vi.hoisted(() => ({ configured: [] as [number, boolean][] }));
vi.mock('./pipeline', () => ({
  createPipeline: (renderer: { render(): void }) => ({
    render: () => renderer.render(),
    setSize() {},
    setPixelRatio() {},
    configure: (samples: number, fxaa: boolean) => pipeline.configured.push([samples, fxaa]),
    dispose() {},
  }),
}));

/** …and a piano is 88 bare key nodes: no glTF to parse. */
vi.mock('./pianos/load', async (importOriginal) => {
  const three = await import('three');
  return {
    ...(await importOriginal<typeof PianoLoadModule>()),
    loadPiano: (id: string) => {
      const root = new three.Group();
      const keys = new Map<number, THREE.Object3D>();
      for (let pitch = 21; pitch <= 108; pitch++) {
        const key = new three.Object3D();
        keys.set(pitch, key);
        root.add(key);
      }
      return Promise.resolve({ id, root, keys });
    },
  };
});

const material = new THREE.MeshBasicMaterial();
const SAMPLES = Array.from({ length: 400 }, (_, i) => i * 0.01);

describe('a key is pressed, not waved', () => {
  it('turns on its balance rail: the front edge goes down exactly the key dip', () => {
    expect(frontEdgeDrop(0)).toBeCloseTo(0, 9);
    expect(frontEdgeDrop(1)).toBeCloseTo(KEY_DIP, 6);
    expect(frontEdgeDrop(0.5)).toBeCloseTo(KEY_DIP / 2, 6);
  });

  it('goes down only under a finger — the keys and the hands read one table', () => {
    const played = new Set([...HAND_KEYS.left, ...HAND_KEYS.right]);
    for (const t of SAMPLES) {
      for (const side of ['left', 'right'] as const) {
        HAND_KEYS[side].forEach((pitch, i) => {
          expect(keyPress(pitch, t), `${pitch} at ${t}`).toBe(fingerPress(side, i + 1, t));
        });
      }
      for (let pitch = 21; pitch <= 108; pitch++) {
        if (!played.has(pitch)) expect(keyPress(pitch, t)).toBe(0);
      }
    }
  });

  it('plays the pattern: a chord with fingers 1-3-5 of both hands, held, then let go', () => {
    expect([1, 3, 5].map((f) => fingerPress('right', f, 0.2))).toEqual([1, 1, 1]);
    expect([2, 4].map((f) => fingerPress('right', f, 0.2))).toEqual([0, 0]);
    expect(fingerPress('left', 1, 0.2)).toBe(1);
    expect(fingerPress('right', 1, 0.01)).toBeGreaterThan(0);
    expect(fingerPress('right', 1, 0.01)).toBeLessThan(1);
    expect(fingerPress('right', 1, STEP_SECONDS - 0.001)).toBe(0);
    expect(fingerPress('right', 2, STEP_SECONDS + 0.2)).toBe(1);
  });
});

describe('the placeholder hands', () => {
  it('end at the wrist: nothing reaches past it toward the player', () => {
    for (const side of ['left', 'right'] as const) {
      const hand = buildHand(side, material);
      const box = new THREE.Box3().setFromBufferAttribute(
        hand.mesh.geometry.getAttribute('position') as THREE.BufferAttribute,
      );
      // The wrist is the hand's origin; the palm runs from it toward the keys (−z).
      expect(box.max.z).toBeLessThanOrEqual(0.0001);
    }
  });

  it('put each finger over its own key, and the thumb’s tip on its own', () => {
    for (const side of ['left', 'right'] as const) {
      const hand = buildHand(side, material);
      hand.mesh.updateMatrixWorld(true);
      HAND_KEYS[side].forEach((pitch, i) => {
        if (i === 0) return;
        const knuckle = new THREE.Vector3().setFromMatrixPosition(hand.joints[i]![0]!.matrixWorld);
        expect(knuckle.x, `${side} finger ${i + 1} over ${pitch}`).toBeCloseTo(place(pitch).x, 6);
      });
      // ⛔ The thumb grows from the heel of the palm (owner, 2026-10-13), so its
      // root is inside the hand; its tip is what lands on its key.
      const thumb = tipOf(hand, 1);
      const key = place(HAND_KEYS[side][0]!);
      expect(Math.abs(thumb.x - key.x), `${side} thumb tip over its key`).toBeLessThan(0.002);
      expect(thumb.z, `${side} thumb tip on its key, not off its front`).toBeLessThan(-0.005);
      expect(thumb.z).toBeGreaterThan(-0.12);
      const root = new THREE.Vector3().setFromMatrixPosition(hand.joints[0]![0]!.matrixWorld);
      expect(root.z, `${side} thumb starts back toward the wrist`).toBeGreaterThan(
        new THREE.Vector3().setFromMatrixPosition(hand.joints[1]![0]!.matrixWorld).z + 0.04,
      );
      expect(wristOf(side).y).toBeGreaterThan(0.72);
    }
  });

  it('rest each fingertip on its keytop, and press it to the key’s bottom', () => {
    POSES.forEach(({ rest, pressed }, i) => {
      const { height, radius } = digitRoot(i + 1);
      expect(tipAt(i + 1, rest).drop, `finger ${i + 1} at rest`).toBeCloseTo(height - radius, 4);
      expect(tipAt(i + 1, pressed).drop - tipAt(i + 1, rest).drop).toBeCloseTo(KEY_DIP * 0.85, 4);
    });
  });

  it('are the hands’ budget: about 40,000 triangles for the two', () => {
    const triangles = (['left', 'right'] as const)
      .map((side) => buildHand(side, material).mesh.geometry.getIndex()!.count / 3)
      .reduce((a, b) => a + b, 0);
    expect(triangles).toBeGreaterThanOrEqual(38_000);
    expect(triangles).toBeLessThanOrEqual(46_000);
  });
});

describe('the stage draws only when something changed', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  /** A stage on a canvas, with the frames it asks for run by `flush`. */
  function stageWithFrames() {
    const frames: FrameRequestCallback[] = [];
    vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) =>
      frames.push(callback),
    );
    vi.stubGlobal('cancelAnimationFrame', () => {});
    // jsdom draws no 2D canvas either: the label atlas is left blank.
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    const canvas = document.createElement('canvas');
    const stage = new Stage(canvas);
    /** Run the frames asked for, as if drawn at `at`. */
    const flush = (at = performance.now()) => {
      for (const callback of frames.splice(0)) callback(at);
    };
    return { canvas, stage, flush };
  }

  it('draws again when the GPU gives back a lost context, still or not', () => {
    const { canvas, stage, flush } = stageWithFrames();
    stage.start();
    flush();
    const first = drawn.frames;
    expect(first).toBeGreaterThan(0);
    flush();
    expect(drawn.frames, 'a still keyboard costs no frame').toBe(first);
    canvas.dispatchEvent(new Event('webglcontextrestored'));
    flush();
    expect(drawn.frames, 'the restored context is drawn into').toBe(first + 1);
    stage.dispose();
  });

  it('keeps each moving frame’s timing while measured, and marks its first frame (TASK-375)', () => {
    performance.clearMarks('handscore:first-stage-frame');
    const { stage, flush } = stageWithFrames();
    stage.start();
    flush();
    expect(performance.getEntriesByName('handscore:first-stage-frame')).toHaveLength(1);
    flush();
    expect(performance.getEntriesByName('handscore:first-stage-frame'), 'once').toHaveLength(1);
    stage.measureFrames(true);
    const t0 = performance.now();
    // A key going down keeps the frames coming while its name fades.
    stage.press(60, 100, true, t0);
    for (let i = 1; i <= 4; i += 1) flush(t0 + i * 16);
    const measured = stage.stats();
    expect(measured.frames).toBeGreaterThan(0);
    expect(measured.p50).toBe(16);
    expect(measured.tick).toBeGreaterThanOrEqual(0);
    stage.measureFrames(false);
    expect(stage.stats()).toMatchObject({ frames: 0, tick: null });
    stage.dispose();
  });

  it('a played key goes down, its name fades out, and both come back after release', () => {
    const { stage, flush } = stageWithFrames();
    stage.start();
    const t0 = performance.now();
    stage.press(60, 100, true, t0 - 30);
    flush();
    expect(stage.labelOpacity(60), 'faded within 60 ms of key-down').toBeLessThan(0.6);
    stage.press(60, 0, false, t0 - 200);
    stage.press(62, 100, true, t0 - 500);
    stage.press(62, 0, false, t0 - 400);
    flush();
    expect(stage.labelOpacity(62), 'back within 90 ms of release').toBe(1);
    stage.dispose();
  });

  it('shows a key played between two slow frames, however late the next frame comes', () => {
    // ⛔ Found at TASK-027 (Playwright, software drawing): a frame arriving after
    // the settle window skipped the keys, so a held key never went down.
    const { stage, flush } = stageWithFrames();
    stage.start();
    flush();
    const t0 = performance.now();
    stage.press(60, 100, true, t0 - 2000);
    flush();
    expect(stage.labelOpacity(60), 'down, its name hidden').toBe(0);
    stage.setHostPitches([64], t0 - 2000);
    flush();
    expect(stage.labelOpacity(64), 'a host key too').toBe(0);
    stage.press(60, 0, false, t0 - 1000);
    stage.setHostPitches([], t0 - 1000);
    flush();
    expect([stage.labelOpacity(60), stage.labelOpacity(64)], 'up again, named').toEqual([1, 1]);
    // A frame in the middle of the fade, then none until long after it: the
    // late frame still draws where the fade ended.
    const t1 = t0 + 10_000;
    stage.press(62, 100, true, t1);
    flush(t1 + 30);
    expect(stage.labelOpacity(62), 'part-way').toBeGreaterThan(0);
    flush(t1 + 5_000);
    expect(stage.labelOpacity(62), 'the fade finished').toBe(0);
    stage.dispose();
  });

  it('strikes a key held by the mouse and the host once, not twice', () => {
    // ⛔ Found at Phase 1's review: a key the host reported while the mouse
    // held it was struck again — up for a moment, its name flashing back.
    const { stage, flush } = stageWithFrames();
    stage.start();
    const t0 = performance.now() + 10_000;
    stage.press(60, 100, true, t0);
    flush(t0 + 30);
    stage.setHostPitches([60], t0 + 40);
    flush(t0 + 50);
    // 50 ms into the 60 ms fade that began with the click — not begun again.
    expect(stage.labelOpacity(60), 'the first strike fades on').toBeCloseTo(1 - 50 / 60, 2);
    stage.dispose();
  });

  it('lets a model that loads after the stage has closed go unseen', async () => {
    // ⛔ Found at Phase 1's review: a late load drew through the disposed
    // renderer and laid a stale still over the canvas.
    const { canvas, stage } = stageWithFrames();
    const room = document.createElement('section');
    room.append(canvas);
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({
      drawImage: vi.fn(),
    } as unknown as CanvasRenderingContext2D);
    const loading = stage.setPiano('upright');
    stage.dispose();
    const frames = drawn.frames;
    await loading;
    expect(drawn.frames, 'nothing drawn').toBe(frames);
    expect(room.querySelector('[data-testid="stage-crossfade"]')).toBeNull();
  });

  it('crossfades from one piano to the next, then lets the still go (FR-007)', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout'] });
    const { canvas, stage } = stageWithFrames();
    const room = document.createElement('section');
    room.append(canvas);
    const drawImage = vi.fn();
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({
      drawImage,
    } as unknown as CanvasRenderingContext2D);
    await stage.setPiano('upright');
    const still = room.querySelector('[data-testid="stage-crossfade"]');
    expect(still, 'the stage as it was, over the new piano').not.toBeNull();
    expect(drawImage).toHaveBeenCalledWith(canvas, 0, 0);
    vi.advanceTimersByTime(900);
    expect(room.querySelector('[data-testid="stage-crossfade"]')).toBeNull();
    vi.useRealTimers();
    stage.dispose();
  });

  // ⛔ F2P-5, M3's closeout round two (2026-10-31). ▶ Every hide of the stage, every track
  // switch and every refusal handed it the piano that already stood, and it stood it again:
  // cloned, crossfaded, and Auto's ~2 s probe run over — for a piano that never changed.
  it('⛔ stands a piano that already stands no second time: no crossfade, no new measure (F2P-5)', async () => {
    const { canvas, stage } = stageWithFrames();
    const room = document.createElement('section');
    room.append(canvas);
    const inner = stage as unknown as { crossfade(): void; measureAgain(): void };
    const fades = vi.spyOn(inner, 'crossfade');
    const measures = vi.spyOn(inner, 'measureAgain');
    await stage.setPiano('upright');
    await stage.setPiano('upright');
    expect(fades, 'the same piano crossfaded over itself').toHaveBeenCalledTimes(1);
    expect(measures, 'Auto measured the same piano again').toHaveBeenCalledTimes(1);
    // ⚠ Another piano asked while one loads, then the standing one again: the standing one wins.
    const loading = stage.setPiano('grand');
    await stage.setPiano('upright');
    await loading;
    expect(fades, 'the grand stood over the upright asked after it').toHaveBeenCalledTimes(1);
    stage.dispose();
  });

  // ⛔ F3P-4, M3's closeout round three (2026-10-31). ▶ F2P-5's check ran only before the model
  // loaded: two asks for one piano while it loads — a hide and a track switch at once — each
  // found nothing standing yet, and each stood it, crossfading it over itself and running Auto's
  // probe twice.
  it('⛔ two asks for one piano while it loads stand it once: one crossfade, one measure (F3P-4)', async () => {
    const { canvas, stage } = stageWithFrames();
    const room = document.createElement('section');
    room.append(canvas);
    const inner = stage as unknown as { crossfade(): void; measureAgain(): void };
    const fades = vi.spyOn(inner, 'crossfade');
    const measures = vi.spyOn(inner, 'measureAgain');
    await Promise.all([stage.setPiano('upright'), stage.setPiano('upright')]);
    expect(fades, 'the piano crossfaded over itself as it loaded').toHaveBeenCalledTimes(1);
    expect(measures, 'Auto measured the one piano twice').toHaveBeenCalledTimes(1);
    stage.dispose();
  });

  it('times no pause as a frame: a key played after ten still seconds lowers nothing (PRD § 12)', () => {
    const { stage, flush } = stageWithFrames();
    let lowered = 0;
    stage.onQualityLowered = () => (lowered += 1);
    stage.start();
    const t0 = performance.now();
    flush(t0);
    // Ten seconds still: no frame asked for. Then a key wakes it.
    stage.press(60, 100, true, t0 + 10_000);
    for (let t = 10_016; t < 10_300; t += 16) flush(t0 + t);
    expect(lowered).toBe(0);
    expect(stage.currentQuality).toBe('high');
    stage.dispose();
  });

  it('switches presets on the running stage, and Auto starts at High', () => {
    const { stage } = stageWithFrames();
    expect(stage.currentQuality).toBe('high');
    expect(stage.probing, 'Auto measures once a piano stands, not before').toBe(false);
    stage.setQuality('low');
    expect(stage.currentQuality).toBe('low');
    expect(stage.probing).toBe(false);
    expect(pipeline.configured.at(-1)).toEqual([0, true]);
    stage.setQuality('medium');
    expect(pipeline.configured.at(-1)).toEqual([2, false]);
    stage.dispose();
  });

  it('wears the preset it draws at on its canvas, for the release window to read (TASK-398E)', () => {
    const { stage, canvas } = stageWithFrames();
    expect(canvas.dataset.quality).toBe('high');
    stage.setQuality('low');
    expect(canvas.dataset.quality).toBe('low');
    stage.setQuality('medium');
    expect(canvas.dataset.quality).toBe('medium');
    stage.dispose();
  });

  it('lifts the key light’s shadow one texel off every surface, at every preset', () => {
    // ⛔ Found at TASK-024: at Low's 512-texel map a depth bias alone left
    // shadow acne, even stripes across the upright's leaning panel.
    const { stage } = stageWithFrames();
    const { shadow } = (stage as unknown as { keyLight: THREE.DirectionalLight }).keyLight;
    for (const preset of ['high', 'medium', 'low'] as const) {
      stage.setQuality(preset);
      const texel = (shadow.camera.right - shadow.camera.left) / shadow.mapSize.x;
      expect(shadow.normalBias, preset).toBeCloseTo(texel, 6);
    }
    stage.dispose();
  });

  it('finds the key under the pointer where it says the key is', () => {
    const { stage } = stageWithFrames();
    stage.resize(1440, 848);
    for (const pitch of [21, 60, 61, 108]) {
      const at = stage.keyPoint(pitch)!;
      expect(stage.keyAt(at.x, at.y), `key ${pitch}`).toBe(pitch);
    }
    expect(stage.keyAt(720, 10), 'the room above the keys is no key').toBeNull();
    stage.dispose();
  });

  it('lets the spike’s hands go whole when it stops: meshes and skeletons', () => {
    const { stage } = stageWithFrames();
    const skeletons = vi.spyOn(THREE.Skeleton.prototype, 'dispose');
    stage.setSpike(true);
    stage.setSpike(false);
    expect(skeletons).toHaveBeenCalledTimes(2);
    stage.dispose();
  });

  it('⛔ stands still where the engine cannot composite in 3D: no frame for the music’s every moment, one for each change (TASK-385)', () => {
    const { stage, flush } = stageWithFrames();
    stage.setSong(PASSAGES.find((p) => p.id === 'scale') as unknown as StageSong);
    const clock = new VisualClock();
    clock.report({ playing: true, tick: 0, bpm: 120, loopTicks: 0 }, performance.now());
    stage.setClock(clock);
    stage.start();
    flush();
    const playing = drawn.frames;
    flush();
    expect(drawn.frames, 'a playing song draws every frame').toBe(playing + 1);
    stage.setStill(true);
    flush();
    flush();
    flush();
    const still = drawn.frames;
    flush();
    flush();
    expect(drawn.frames, 'still: the music plays on and draws nothing').toBe(still);
    // A change is drawn: the playhead put somewhere else (a seek, a scrub) — ⛔ and drawn once
    // more, because WebKit shows a WebGL frame only once the next one is drawn (measured
    // 2026-10-31: one frame alone was never shown, two were).
    clock.jumpTo(1920, performance.now());
    flush();
    expect(drawn.frames).toBe(still + 1);
    flush();
    expect(drawn.frames, 'the change, drawn again for WebKit to show it').toBe(still + 2);
    flush();
    flush();
    expect(drawn.frames, 'and no more').toBe(still + 2);
    // ⚠ A change landing before its forerunner's second frame is a change of its own: drawn, and
    // then drawn again.
    clock.jumpTo(3840, performance.now());
    flush();
    clock.jumpTo(5760, performance.now());
    flush();
    flush();
    flush();
    expect(drawn.frames, 'the later change, shown too').toBe(still + 5);
    // ⚠ A key played still goes down and settles — a moment's frames, never the music's.
    const t0 = performance.now();
    stage.press(60, 100, true, t0);
    for (let i = 1; i <= 40; i += 1) flush(t0 + i * 16);
    const settled = drawn.frames;
    expect(settled).toBeGreaterThan(still + 1);
    flush(t0 + 2000);
    flush(t0 + 2016);
    expect(drawn.frames, 'settled: still again').toBe(settled);
    stage.setStill(false);
    flush();
    flush();
    expect(drawn.frames, 'moving again: every frame').toBe(settled + 2);
    stage.dispose();
  });

  it('⛔ draws its own focus ring, where the engine would paint the page’s under it (TASK-385)', () => {
    const { stage, flush } = stageWithFrames();
    stage.resize(400, 300);
    stage.start();
    flush();
    drawn.cleared.length = 0;
    stage.setFocusRing('rgb(255, 0, 255)');
    flush();
    // Four strips, 2 px each, inside the edge — the page's inset ring — on the screen's frame.
    expect(drawn.cleared).toEqual([
      ['target', null],
      ['scissorTest', true],
      ['colour', 'ff00ff', 1],
      ['scissor', 0, 0, 400, 2],
      ['clear', true, false, false],
      ['scissor', 0, 298, 400, 2],
      ['clear', true, false, false],
      ['scissor', 0, 0, 2, 300],
      ['clear', true, false, false],
      ['scissor', 398, 0, 2, 300],
      ['clear', true, false, false],
      ['scissorTest', false],
      // ⚠ And the clear the frames are drawn on put back: transparent, the room the page's.
      ['colour', '000000', 0],
    ]);
    // Every frame while it is on (the frame before it is gone with the next).
    drawn.cleared.length = 0;
    stage.press(60, 100, true);
    flush();
    expect(drawn.cleared.filter(([what]) => what === 'clear')).toHaveLength(4);
    // Off: no ring, at once.
    drawn.cleared.length = 0;
    stage.setFocusRing(null);
    flush(performance.now() + 5000);
    expect(drawn.cleared).toEqual([]);
    stage.dispose();
  });
});

describe('⛔ a stage gone gives its GPU back (R1-2)', () => {
  afterEach(() => {
    studio.file = null;
    vi.restoreAllMocks();
  });

  /**
   * `target` holding a renderer's own 'dispose' listener, as three's do on everything they upload
   * (its `onMaterialDispose`, `onGeometryDispose`, `onTextureDispose`): heard once, then gone.
   */
  function drawnBy(
    heard: string[],
    what: string,
    target: THREE.EventDispatcher<{ dispose: object }>,
  ) {
    const listener = () => {
      heard.push(what);
      target.removeEventListener('dispose', listener);
    };
    target.addEventListener('dispose', listener);
  }

  it('⛔ loses its context as it goes: a panel opened and closed never piles contexts up', () => {
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    drawn.lost = 0;
    const stage = new Stage(document.createElement('canvas'));
    stage.dispose();
    expect(drawn.lost).toBe(1);
  });

  it('⛔ lets the shared models and the studio’s file go in its renderer, so no cache keeps it alive', async () => {
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    const heard: string[] = [];
    // A model as `original` keeps it for every stage: its copies share its geometry, its
    // materials and their textures — each uploaded by the stage that drew it.
    const map = new THREE.Texture();
    const geometry = new THREE.BoxGeometry();
    const finish = new THREE.MeshStandardMaterial({ map });
    const scene = new THREE.Group().add(new THREE.Mesh(geometry, finish));
    const loader = { loadAsync: () => Promise.resolve({ scene }) };
    await original('r1-2-shared', loader as unknown as Parameters<typeof original>[1]);
    // …and the theme's rendered studio, which `loadStudio` keeps for every stage too.
    const file = new THREE.DataTexture();
    studio.file = file;
    for (const [what, target] of [
      ['geometry', geometry],
      ['material', finish],
      ['texture', map],
      ['studio', file],
    ] as const)
      drawnBy(heard, what, target);
    const stage = new Stage(document.createElement('canvas'));
    stage.setRoom('rgb(9, 12, 9)', 'dark');
    await new Promise((resolve) => setTimeout(resolve, 0));
    stage.dispose();
    expect(heard.sort()).toEqual(['geometry', 'material', 'studio', 'texture']);
  });
});

describe('frame statistics', () => {
  it('reads percentiles by nearest rank', () => {
    expect(percentile([], 0.5)).toBe(0);
    expect(percentile([4, 1, 3, 2], 0.5)).toBe(2);
    expect(percentile([10, 20, 30, 40, 50, 60, 70, 80, 90, 100], 0.95)).toBe(100);
  });
});

describe('the front view', () => {
  it('fills the stage with the keyboard, edge to edge, whatever the window’s shape', async () => {
    const { frameFront } = await import('./camera/shots');
    const { KEYBOARD_WIDTH, KEYTOP_HEIGHT } = await import('./pianos/keys');
    for (const aspect of [1440 / 848, 960 / 548, 1600 / 900, 2.4]) {
      const camera = new THREE.PerspectiveCamera(30, aspect, 0.05, 50);
      frameFront(camera);
      camera.updateMatrixWorld(true);
      // the keyboard's two front corners, at the keytops
      const left = new THREE.Vector3(-KEYBOARD_WIDTH / 2, KEYTOP_HEIGHT, 0).project(camera);
      const right = new THREE.Vector3(KEYBOARD_WIDTH / 2, KEYTOP_HEIGHT, 0).project(camera);
      expect(right.x, `aspect ${aspect}`).toBeGreaterThan(0.9);
      expect(right.x, `aspect ${aspect}`).toBeLessThanOrEqual(1);
      expect(left.x).toBeCloseTo(-right.x, 6);
      // Below the middle, so the music desk stands above the keys, and well inside the frame.
      expect(right.y, `aspect ${aspect}`).toBeLessThan(0);
      expect(right.y, `aspect ${aspect}`).toBeGreaterThan(-0.8);
    }
  });
});
