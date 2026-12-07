/**
 * A guitar on the stage (PRD FR-060, FR-062, FR-063, FR-065, FR-068; roadmap TASK-079–084,
 * TASK-335): it crossfades in in the piano's place as the pianos do, the hands on it, its own
 * three shots and its sheets on a music stand — standing in Front, flat on its tray in Top,
 * turned for Side. ⛔ Time drives the stage: a strum played through every pair of views is, at
 * every frame, exactly the strum a frozen camera sees. The fret wire switches in the very call,
 * sending nothing — every set compiled and uploaded when the guitar stood, so a switch makes no
 * new program or upload — nickel-silver worn at High alone; the strings do the same with the
 * hands shown or hidden; with the hands off a click plucks the string at its fret; and a guitar
 * that cannot load leaves the stage as it was, and says so.
 */

import * as THREE from 'three';
import { afterEach, describe, expect, it, vi } from 'vitest';

import GENERATIONS from '../../score/test/ipc-generations.json';
import type { InstrumentInfo } from '../../score/lib/bridge-types';
import type { StageSong } from '../input';
import { recordSongs } from '../../score/test/guitars';
import { VisualClock } from '../../score/state/transport';
import { Stage } from '../Stage';
import type { Shot } from '../camera/shots';
import type { SheetKind } from '../../sheets/engrave';
import type { SheetView } from '../../sheets/highlight';
import { wireMaterials } from './fretwire';
import { NECKS, palmMuteZone } from './layout';
import type { GuitarModel } from './load';
import { PALM_LIFT_MM } from './pick';
import { MAX_AMPLITUDE_MM, MUTED_SHARE } from './strings';
import type * as ThreeModule from 'three';
import type * as PianoLoadModule from '../pianos/load';
import type * as HandRigModule from '../hands/rig';

/**
 * What the renderer was asked to compile and upload: each (geometry, material) pair it compiled,
 * every texture it was asked to upload, and every off-screen draw.
 */
const gpu = vi.hoisted(() => {
  const asked: {
    compiled: [unknown, unknown][];
    textures: unknown[];
    offScreen: number;
    target: unknown;
  } = { compiled: [], textures: [], offScreen: 0, target: null };
  return asked;
});
/** Models a test makes fail to load. */
const failing = vi.hoisted(() => new Set<string>());

/** jsdom has no WebGL: a renderer that draws nothing, and says what it compiles and uploads. */
vi.mock('three', async (importOriginal) => {
  const three = await importOriginal<typeof ThreeModule>();
  class WebGLRenderer {
    shadowMap = { enabled: false, type: 0 };
    capabilities = { getMaxAnisotropy: () => 1 };
    render() {
      if (gpu.target) gpu.offScreen++;
    }
    compile(scene: THREE.Object3D) {
      scene.traverse((o) => {
        const mesh = o as THREE.Mesh;
        if (mesh.isMesh) gpu.compiled.push([mesh.geometry, mesh.material]);
      });
      return new Set();
    }
    initTexture(texture: unknown) {
      gpu.textures.push(texture);
    }
    getRenderTarget() {
      return gpu.target;
    }
    setRenderTarget(target: unknown) {
      gpu.target = target;
    }
    info = { autoReset: true, reset() {}, render: { calls: 0, triangles: 0 } };
    getContext() {
      return null;
    }
    setPixelRatio() {}
    setSize() {}
    setClearColor() {}
    dispose() {}
    forceContextLoss() {}
  }
  return { ...three, WebGLRenderer };
});
vi.mock('../studio', async () => {
  const three = await import('three');
  return {
    studioEnvironment: () => new three.Texture(),
    loadStudio: () => new Promise(() => {}),
    studioFromFile: () => new three.Texture(),
  };
});
vi.mock('../pipeline', () => ({
  createPipeline: () => ({
    render() {},
    setSize() {},
    setPixelRatio() {},
    configure() {},
    dispose() {},
  }),
}));
/** The real grand, guitars, pick and stand, and the real hands, read from disk. */
vi.mock('../pianos/load', async (importOriginal) => {
  const actual = await importOriginal<typeof PianoLoadModule>();
  const { modelBytes, withoutImages } = await import('../../score/test/glb');
  const { GLTFLoader } = await import('three/addons/loaders/GLTFLoader.js');
  return {
    ...actual,
    loadPiano: (id: 'grand') => actual.parsePiano(id, withoutImages(modelBytes(id))),
    stageCopy: async (id: string) => {
      if (failing.has(id)) throw new Error(`${id} would not load`);
      return (await new GLTFLoader().parseAsync(withoutImages(modelBytes(id)), '')).scene;
    },
  };
});
vi.mock('../hands/rig', async (importOriginal) => {
  const actual = await importOriginal<typeof HandRigModule>();
  const { modelBytes, withoutImages } = await import('../../score/test/glb');
  const { GLTFLoader } = await import('three/addons/loaders/GLTFLoader.js');
  return {
    ...actual,
    loadHands: async () =>
      actual.handsFrom(
        (await new GLTFLoader().parseAsync(withoutImages(modelBytes('hands')), '')).scene,
      ),
  };
});
/**
 * Nothing here may reach the bridge: the fret wire is the stage's alone. (⚠ Handscore's own
 * `invoke`; in Wavelyne the page's is `score/lib/ipc.ts`, over Wavelyne's `score` bridge.)
 */
const invoked = vi.hoisted(() => [] as string[]);
vi.mock('../../score/lib/ipc', () => ({
  invoke: (command: string) => {
    invoked.push(command);
    return Promise.resolve(null);
  },
}));

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const CARDS = GENERATIONS.instruments as unknown as InstrumentInfo[];
const card = (asset: string) => CARDS.find((c) => c.asset === asset)!;
/** The bass guitars' cards on five strings. */
const FIVE = GENERATIONS.fiveStrings as unknown as InstrumentInfo[];

interface Internals {
  tick(now: number): void;
  running: boolean;
  camera: THREE.PerspectiveCamera;
  hands: { ready: boolean; model: { root: THREE.Object3D } | null };
  piano: { root: THREE.Object3D } | null;
  guitar: {
    root: THREE.Object3D | null;
    model: {
      id: string;
      wires: Record<string, THREE.Mesh | undefined>;
      desk: THREE.Object3D;
      pick: THREE.Object3D;
      anchors: THREE.Object3D;
    } | null;
  };
  topAnchor: THREE.Vector3;
}

/** A sheet that keeps what it was last lit with. */
function sheet() {
  const view = {
    live: document.createElement('canvas'),
    shown: '',
    draw(tick: number, sounding: Set<number>) {
      view.shown = `${tick.toFixed(3)}:${[...sounding].sort((a, b) => a - b).join(',')}`;
      return true;
    },
    setTurnMs() {},
    takeChanged: () => 'all' as const,
    paintsPlayhead() {},
    playheadAt: () => null,
    playheadColour: '#000',
  };
  return view;
}

/** A stage with the real hands, the guitar `asset` (or `info`) standing and `loaded` playing. */
async function standing(asset: string, loaded: StageSong | null, info = card(asset)) {
  vi.stubGlobal('requestAnimationFrame', () => 0);
  vi.stubGlobal('cancelAnimationFrame', () => {});
  const room = document.createElement('div');
  const canvas = document.createElement('canvas');
  room.append(canvas);
  const stage = new Stage(canvas);
  stage.resize(1280, 800);
  await stage.setPiano('grand');
  const internals = stage as unknown as Internals;
  for (let i = 0; i < 200 && !internals.hands.ready; i++)
    await new Promise((r) => setTimeout(r, 5));
  // The still a switch fades out over, and the labels' faces: a 2D context that draws
  // nothing (jsdom has none).
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(
    () =>
      new Proxy<Record<string | symbol, unknown>>(
        {},
        {
          get: (target, key) => (key in target ? target[key] : () => ({ width: 0 })),
          set: (target, key, value) => {
            target[key] = value;
            return true;
          },
        },
      ) as unknown as RenderingContext,
  );
  stage.setSong(loaded);
  await stage.setGuitar(info);
  const views = new Map([
    ['score', sheet()],
    ['chords', sheet()],
    ['melody', sheet()],
  ]);
  stage.setSheetBuilder(() => views as unknown as Map<SheetKind, SheetView>, 'fixed');
  const clock = new VisualClock();
  if (loaded)
    clock.report(
      {
        playing: true,
        tick: 0,
        bpm: loaded.arrangement.bpm,
        loopTicks: loaded.arrangement.loopTicks,
      },
      0,
    );
  stage.setClock(clock);
  internals.running = true;
  const fades = () => room.querySelectorAll('[data-testid="stage-crossfade"]').length;
  return { stage, internals, fades, views };
}

const strum = () => recordSongs().find((r) => r.name === 'trap guitar:chords')!.loaded;

describe('a guitar on the stage (PRD FR-060, FR-063)', () => {
  it('crossfades in in the piano’s place, the hands on it — and to another guitar, and back', async () => {
    const { stage, internals, fades } = await standing('guitar', strum());
    expect(stage.standing).toEqual({ stand: 'guitar', guitar: 'guitar', muted: false });
    expect(fades()).toBe(1);
    expect(internals.piano!.root.visible).toBe(false);
    expect(internals.guitar.root!.visible).toBe(true);
    // The hands play it: a frame poses the fretting hand on the neck.
    internals.tick(500);
    expect(stage.guitarState!.fretting.pads.index.at[0]).toBeGreaterThan(0);
    // The classical: another model, crossfaded to.
    await stage.setGuitar(card('nylon'));
    expect(stage.standing.guitar).toBe('nylon');
    expect(fades()).toBe(2);
    // The electric and the muted guitar share a model: no fade, only the strings muted.
    await stage.setGuitar(card('electric'));
    const before = fades();
    await stage.setGuitar(card('muted'));
    expect(fades()).toBe(before);
    expect(stage.standing).toEqual({ stand: 'guitar', guitar: 'electric', muted: true });
    // A piano again.
    await stage.setGuitar(null);
    expect(stage.standing.stand).toBe('piano');
    expect(internals.piano!.root.visible).toBe(true);
    expect(internals.guitar.root!.visible).toBe(false);
    stage.dispose();
  });

  it('frames its three shots, the sheets on the stand facing each', async () => {
    const { stage, internals } = await standing('guitar', strum());
    const guitar = internals.guitar.root!;
    const inFrame = (p: THREE.Vector3) => {
      const at = p.clone().project(internals.camera);
      return Math.abs(at.x) <= 1 && Math.abs(at.y) <= 1 && at.z < 1;
    };
    for (const shot of ['front', 'top', 'side'] as const) {
      stage.setView(shot, 'reduce');
      internals.tick(0);
      internals.camera.updateMatrixWorld();
      for (const name of ['nut', 'saddle', 'body']) {
        const at = guitar.getObjectByName(name)!.getWorldPosition(new THREE.Vector3());
        expect(inFrame(at), `${shot}: ${name}`).toBe(true);
      }
      for (const kind of stage.sheetKinds())
        expect(stage.sheetPoint(kind), `${shot}: ${kind}`).not.toBeNull();
    }
    // Front faces the player from the audience, the stand camera-left of the guitar.
    stage.setView('front', 'reduce');
    internals.tick(0);
    expect(internals.camera.position.z).toBeLessThan(-1);
    const point = stage.sheetPoint('score')!;
    const nut = guitar
      .getObjectByName('nut')!
      .getWorldPosition(new THREE.Vector3())
      .project(internals.camera);
    expect(point.x).toBeLessThan(((nut.x + 1) / 2) * 1280);
    // Top: from above the player's head; the desk turned level, the sheets flat on its tray.
    stage.setView('top', 'reduce');
    internals.tick(0);
    expect(internals.camera.position.y).toBeGreaterThan(1.3);
    const desk = internals.guitar.model!.desk;
    expect(
      new THREE.Vector3(0, 1, 0).applyQuaternion(desk.getWorldQuaternion(new THREE.Quaternion())).y,
    ).toBeGreaterThan(0.999);
    const sheetMesh = internals.guitar.model!.anchors.getObjectByName('sheet_score')!;
    sheetMesh.updateWorldMatrix(true, false);
    const normal = new THREE.Vector3(0, 0, 1).transformDirection(sheetMesh.matrixWorld);
    expect(normal.y).toBeGreaterThan(0.999);
    expect(sheetMesh.getWorldPosition(new THREE.Vector3()).y).toBeCloseTo(internals.topAnchor.y, 2);
    // Side: from the player's right.
    stage.setView('side', 'reduce');
    internals.tick(0);
    expect(internals.camera.position.x).toBeGreaterThan(0.5);
    stage.dispose();
  });

  it('switches the electric’s fret wire in the very call, sending nothing, the fingertips on the new crown', async () => {
    const { stage, internals } = await standing(
      'electric',
      recordSongs().find((r) => r.name === 'trap electric:melody')!.loaded,
    );
    internals.tick(800);
    const was = stage.guitarState!;
    expect(was.wire).toEqual({ profile: 'mediumJumbo', material: 'nickelSilver' });
    const sent = invoked.length;
    stage.setFretWire({ profile: 'jumbo', material: 'stainlessSteel' });
    // At once — before any frame — the jumbo set shows, in steel, the others hidden.
    const wires = internals.guitar.model!.wires;
    expect(wires.jumbo!.visible).toBe(true);
    expect(wires.mediumJumbo!.visible).toBe(false);
    expect(stage.guitarState!.wire).toEqual({ profile: 'jumbo', material: 'stainlessSteel' });
    expect(invoked.length).toBe(sent);
    // The next frame's strings lie on the taller crown (0.49 mm higher), the same moment.
    internals.tick(800);
    const now = stage.guitarState!;
    const pressed = now.strings.findIndex((s) => s.pressed);
    expect(pressed).toBeGreaterThanOrEqual(0);
    const before = was.strings[pressed]!;
    expect(now.strings[pressed]!.wire).toBe(before.wire);
    // The steel-string keeps its own vintage wire whatever Settings says.
    await stage.setGuitar(card('guitar'));
    internals.tick(0);
    expect(stage.guitarState!.wire).toEqual({ profile: 'vintage', material: 'nickelSilver' });
    stage.dispose();
  });

  it('does the same to every string with the hands shown or hidden', async () => {
    const { stage, internals } = await standing('guitar', strum());
    const frames = (shown: boolean) => {
      stage.setHandsVisible(shown);
      const out: string[] = [];
      for (let t = 0; t < 3000; t += 1000 / 30) {
        internals.tick(t);
        out.push(
          JSON.stringify(
            [0, 1, 2, 3, 4, 5].map((s) => stage.stringCurve(s).map((v) => v.toFixed(6))),
          ),
        );
      }
      return out;
    };
    const shown = frames(true);
    const hidden = frames(false);
    expect(hidden).toEqual(shown);
    // Hidden, the pick is too.
    expect(internals.guitar.model!.pick.visible).toBe(false);
    stage.dispose();
  });

  it('with the hands off, plucks the string a click is on at its fret, ringing till let go', async () => {
    const { stage, internals } = await standing('guitar', null);
    stage.setHandsVisible(false);
    stage.setView('front', 'reduce');
    internals.tick(0);
    const at = stage.neckPoint(2, 5)!;
    const hit = stage.guitarAt(at.x, at.y)!;
    expect(hit).toEqual({ string: 2, fret: 5, pitch: 55 });
    stage.pluck(hit, true, 1000);
    internals.tick(1040);
    let string = stage.guitarState!.strings[2];
    expect(string!.pressed).toBe(true);
    expect(string!.wire).toBe(5);
    expect(string!.amp).toBeGreaterThan(0);
    expect(
      stage.guitarState!.dots.some((d) => d.string === 2 && d.fret === 5 && d.label === 'G3'),
    ).toBe(true);
    // Let go: no longer pressed, and still within a moment.
    stage.pluck(hit, false, 1500);
    internals.tick(1700);
    string = stage.guitarState!.strings[2];
    expect(string!.pressed).toBe(false);
    expect(string!.amp).toBe(0);
    stage.dispose();
  });
});

describe('the fret wire on the stage (PRD FR-068)', () => {
  it('compiles and uploads every set in every metal as the guitar stands: a switch makes no new program or upload', async () => {
    gpu.compiled.length = 0;
    const melody = recordSongs().find((r) => r.name === 'trap electric:melody')!.loaded;
    const { stage, internals } = await standing('electric', melody);
    const model = internals.guitar.model!;
    const wires = Object.values(model.wires).filter(Boolean) as THREE.Mesh[];
    expect(wires).toHaveLength(4);
    // Every set, in both metals and nickel-silver worn: compiled with the stage, drawn once off it.
    const warmed = new Set(
      gpu.compiled.map(
        ([g, m]) => `${(g as THREE.BufferGeometry).uuid} ${(m as THREE.Material).uuid}`,
      ),
    );
    const materials = wireMaterials(model as unknown as GuitarModel);
    expect(materials).toHaveLength(3);
    for (const mesh of wires)
      for (const material of materials)
        expect(warmed.has(`${mesh.geometry.uuid} ${material.uuid}`)).toBe(true);
    expect(gpu.offScreen).toBeGreaterThan(0);
    expect(gpu.target).toBeNull();
    // Each switch, at every preset, during playback: nothing compiled, uploaded or drawn off-screen.
    const compiled = gpu.compiled.length;
    const textures = gpu.textures.length;
    const offScreen = gpu.offScreen;
    const choices = [
      { profile: 'jumbo', material: 'stainlessSteel' },
      { profile: 'vintage', material: 'nickelSilver' },
      { profile: 'narrowTall', material: 'stainlessSteel' },
      { profile: 'mediumJumbo', material: 'nickelSilver' },
    ] as const;
    let t = 100;
    for (const quality of ['high', 'medium'] as const) {
      stage.setQuality(quality);
      for (const choice of choices) {
        stage.setFretWire(choice);
        internals.tick((t += 1000 / 60));
        const shown = wires.find((w) => w.visible)!;
        expect(
          warmed.has(`${shown.geometry.uuid} ${(shown.material as THREE.Material).uuid}`),
        ).toBe(true);
      }
    }
    expect(gpu.compiled.length).toBe(compiled);
    expect(gpu.textures.length).toBe(textures);
    expect(gpu.offScreen).toBe(offScreen);
    stage.dispose();
  });

  it('wears nickel-silver at High alone; Medium and Low unworn, stainless never', async () => {
    const { stage, internals } = await standing('electric', null);
    stage.setQuality('high');
    internals.tick(0);
    expect(stage.guitarState!.worn).toBe(true);
    for (const quality of ['medium', 'low'] as const) {
      stage.setQuality(quality);
      internals.tick(0);
      expect(stage.guitarState!.worn, quality).toBe(false);
    }
    stage.setQuality('high');
    stage.setFretWire({ profile: 'jumbo', material: 'stainlessSteel' });
    internals.tick(0);
    expect(stage.guitarState!.worn).toBe(false);
    // The steel-string's own nickel-silver wears too, at High.
    await stage.setGuitar(card('guitar'));
    internals.tick(0);
    expect(stage.guitarState!.worn).toBe(true);
    stage.dispose();
  });

  it('keeps what stood when a guitar cannot load, and says so; asked again, it loads', async () => {
    const { stage } = await standing('guitar', strum());
    failing.add('nylon');
    await expect(stage.setGuitar(card('nylon'))).rejects.toThrow(/nylon/);
    expect(stage.standing).toEqual({ stand: 'guitar', guitar: 'guitar', muted: false });
    failing.delete('nylon');
    await stage.setGuitar(card('nylon'));
    expect(stage.standing.guitar).toBe('nylon');
    stage.dispose();
  });
});

describe('the views and the guitar (PRD FR-030, FR-062)', () => {
  /**
   * A strum played at 60 fps while the view moves through every pair (or never does) — or
   * `loaded` on guitar `asset`, its `strings` strings.
   */
  async function run(
    moving: boolean,
    asset = 'guitar',
    loaded: StageSong = strum(),
    strings = 6,
  ): Promise<string[]> {
    const { stage, internals, views } = await standing(asset, loaded);
    const route: Shot[] = ['top', 'side', 'front', 'side', 'top', 'front'];
    const frames: string[] = [];
    const move = 1400;
    let next = 0;
    for (let now = 0; now <= route.length * (move + 100); now += 1000 / 60) {
      if (moving && next < route.length && now >= next * (move + 100))
        stage.setView(route[next++]!, 'normal', now);
      internals.tick(now);
      const bones: string[] = [];
      internals.hands.model?.root.traverse((o) => {
        if ((o as THREE.Bone).isBone)
          bones.push(
            o
              .getWorldPosition(new THREE.Vector3())
              .toArray()
              .map((n) => n.toFixed(7))
              .join(','),
          );
      });
      const g = stage.guitarState!;
      frames.push(
        JSON.stringify([
          Array.from({ length: strings }, (_, s) => stage.stringCurve(s).map((v) => v.toFixed(6))),
          bones,
          g.pick?.map((v) => v.toFixed(7)),
          g.dots,
          [...views.values()].map((v) => v.shown),
        ]),
      );
    }
    stage.dispose();
    return frames;
  }

  it('leave every string, hand, pick and highlight as a frozen camera sees them, switching mid-strum', async () => {
    const still = await run(false);
    const moving = await run(true);
    expect(moving.length).toBe(still.length);
    const first = moving.findIndex((frame, i) => frame !== still[i]);
    expect(first, `frame ${first} differs`).toBe(-1);
    // And the strum moved under it.
    expect(new Set(still).size).toBeGreaterThan(100);
  }, 180_000);

  it('leave a slapping bassist’s strings and hands as a frozen camera sees them', async () => {
    const slap = recordSongs('basses').find((r) => r.name === 'boom-bap slapBass:bass')!.loaded;
    const still = await run(false, 'slapBass', slap, 4);
    const moving = await run(true, 'slapBass', slap, 4);
    expect(moving.length).toBe(still.length);
    const first = moving.findIndex((frame, i) => frame !== still[i]);
    expect(first, `frame ${first} differs`).toBe(-1);
    expect(new Set(still).size).toBeGreaterThan(100);
  }, 180_000);
});

describe('the basses on the stage (TASK-092, TASK-094)', () => {
  const bassRecord = (name: string) => recordSongs('basses').find((r) => r.name === name)!.loaded;

  it('stands a bass guitar in the piano’s place, played fingerstyle — and slapped, on the same model', async () => {
    const { stage, internals, fades } = await standing(
      'pluckBass',
      bassRecord('jazz pluckBass:bass'),
    );
    expect(stage.standing).toEqual({ stand: 'guitar', guitar: 'pluckBass', muted: false });
    internals.tick(700);
    const state = stage.guitarState!;
    expect(state.strings).toHaveLength(4);
    expect(state.picking.mode).toBe('fingers');
    // No pick in a bassist's hand.
    expect(internals.guitar.model!.pick.visible).toBe(false);
    // The slap bass is the same model: no fade, the hand slapping.
    const before = fades();
    stage.setSong(bassRecord('jazz slapBass:bass'));
    await stage.setGuitar(card('slapBass'));
    expect(fades()).toBe(before);
    internals.tick(900);
    expect(stage.guitarState!.picking.mode).toBe('slap');
    // Five strings: its own model, crossfaded to.
    stage.setSong(bassRecord('jazz slapBass5:bass'));
    await stage.setGuitar(FIVE.find((c) => c.asset === 'slapBass')!);
    expect(stage.standing.guitar).toBe('pluckBass5');
    expect(fades()).toBe(before + 1);
    internals.tick(900);
    expect(stage.guitarState!.strings).toHaveLength(5);
    stage.dispose();
  });

  it('stands the upright on its endpin, framed in its own three shots', async () => {
    const { stage, internals } = await standing('uprightBass', bassRecord('jazz uprightBass:bass'));
    expect(stage.standing.guitar).toBe('uprightBass');
    const upright = internals.guitar.root!;
    upright.updateMatrixWorld(true);
    const tip = upright.getObjectByName('endpin_tip')!.getWorldPosition(new THREE.Vector3());
    expect(Math.abs(tip.y)).toBeLessThan(0.0005);
    const inFrame = (p: THREE.Vector3) => {
      const at = p.clone().project(internals.camera);
      return Math.abs(at.x) <= 1 && Math.abs(at.y) <= 1 && at.z < 1;
    };
    const cameras: THREE.Vector3[] = [];
    for (const shot of ['front', 'top', 'side'] as const) {
      stage.setView(shot, 'reduce');
      internals.tick(0);
      internals.camera.updateMatrixWorld();
      cameras.push(internals.camera.position.clone());
      for (const name of ['nut', 'bridge', 'zone_pluck_0', 'zone_pluck_3']) {
        const at = upright.getObjectByName(name)!.getWorldPosition(new THREE.Vector3());
        expect(inFrame(at), `${shot}: ${name}`).toBe(true);
      }
      for (const kind of stage.sheetKinds())
        expect(stage.sheetPoint(kind), `${shot}: ${kind}`).not.toBeNull();
    }
    // Front from the audience, Top from above, Side from the player's right.
    expect(cameras[0]!.z).toBeLessThan(-1);
    expect(cameras[1]!.y).toBeGreaterThan(2);
    expect(cameras[2]!.x).toBeGreaterThan(0.8);
    // The pizzicato hand on it.
    internals.tick(600);
    expect(stage.guitarState!.picking.mode).toBe('pizzicato');
    stage.dispose();
  });

  it('with the hands off, plucks the upright’s string at the place a click is nearest', async () => {
    const { stage, internals } = await standing('uprightBass', null);
    stage.setHandsVisible(false);
    stage.setView('front', 'reduce');
    internals.tick(0);
    const at = stage.neckPoint(1, 5)!;
    const hit = stage.guitarAt(at.x, at.y)!;
    expect(hit).toEqual({ string: 1, fret: 5, pitch: 38 });
    stage.pluck(hit, true, 1000);
    internals.tick(1040);
    const string = stage.guitarState!.strings[1]!;
    expect(string.pressed).toBe(true);
    expect(string.wire).toBe(5);
    expect(string.amp).toBeGreaterThan(0);
    stage.dispose();
  });
});

describe('the rock guitars on the stage (TASK-374)', () => {
  const rockRecord = (name: string) => recordSongs().find((r) => r.name === name)!.loaded;

  it('stands the rock guitar as the electric, the distortion guitar’s chords palm-muted chugs', async () => {
    const { stage, internals } = await standing('distortion', rockRecord('trap distortion:chords'));
    expect(stage.standing).toEqual({ stand: 'guitar', guitar: 'rock', muted: true });
    // On the right thigh as the electric, the neck rising about 15°.
    const held = internals.guitar.root!.getObjectByName('guitar_held')!;
    held.updateMatrixWorld(true);
    const along = new THREE.Vector3(1, 0, 0).transformDirection(held.matrixWorld);
    expect(Math.asin(-along.y) * (180 / Math.PI)).toBeCloseTo(15, 0);
    // Picking with the palm down on the strings by the saddle, the strings barely moving.
    const zone = palmMuteZone(NECKS.rock);
    let widest = 0;
    for (let t = 0; t < 4000; t += 1000 / 30) {
      internals.tick(t);
      const g = stage.guitarState!;
      expect(g.picking.mode).toBe('pick');
      expect(g.pick).not.toBeNull();
      expect(Math.abs(g.picking.palm[0]! - zone[0])).toBeLessThan(8);
      expect(g.picking.palm[1]! - zone[1]).toBeCloseTo(PALM_LIFT_MM, 1);
      widest = Math.max(widest, ...g.strings.map((s) => s.amp));
    }
    expect(widest).toBeGreaterThan(0);
    expect(widest).toBeLessThanOrEqual(MUTED_SHARE * MAX_AMPLITUDE_MM);
    // The overdriven guitar's chords ring open.
    stage.setSong(rockRecord('trap overdriven:chords'));
    await stage.setGuitar(card('overdriven'));
    expect(stage.standing).toEqual({ stand: 'guitar', guitar: 'rock', muted: false });
    stage.dispose();
  });
});

describe('⛔ a left-handed player (Wavelyne’s TASK-374; Handscore’s FR-066)', () => {
  /** Where `name` of the standing guitar is on the stage (m). */
  const at = (internals: Internals, name: string) =>
    internals.guitar.root!.getObjectByName(name)!.getWorldPosition(new THREE.Vector3());
  /** The hand `side`'s palm on the stage (m), as the hand shots follow it. */
  const palm = (stage: Stage, side: 'left' | 'right') => {
    const out = new THREE.Vector3();
    (stage as unknown as { hands: { centre(s: string, o: THREE.Vector3): boolean } }).hands.centre(
      side,
      out,
    );
    return out;
  };

  it('holds the guitar and plays it mirrored across the player’s middle: the plan the same, the sheets never', async () => {
    const song = recordSongs().find((r) => r.name === 'trap electric:melody')!.loaded;
    const { stage, internals } = await standing('electric', song);
    internals.tick(800);
    const right = {
      pads: structuredClone(stage.guitarState!.fretting.pads),
      pick: [...stage.guitarState!.pick!],
      nut: at(internals, 'nut'),
      body: at(internals, 'body'),
      fretting: palm(stage, 'left'),
      picking: palm(stage, 'right'),
      stand: internals.guitar.model!.anchors.getWorldPosition(new THREE.Vector3()),
    };
    await stage.setGuitar(card('electric'), true);
    internals.tick(800);
    const left = stage.guitarState!;
    // ⛔ The same plan, the same fingers on the same strings at the same frets: the fingertips
    // where they were in the neck's own frame (FR-066: *"fixtures pass mirrored"*).
    for (const finger of ['index', 'middle', 'ring', 'little'] as const) {
      expect(left.fretting.pads[finger].pressing).toBe(right.pads[finger].pressing);
      left.fretting.pads[finger].at.forEach((mm, i) =>
        expect(mm).toBeCloseTo(right.pads[finger].at[i]!, 3),
      );
    }
    // ⛔ The guitar, the hands and the pick across the player's middle (x ↦ −x): the neck to
    // their right, the left hand picking and the right fretting.
    const mirrored = (was: THREE.Vector3 | number[], now: THREE.Vector3 | number[]) => {
      const [a, b] = [was, now].map((p) => (Array.isArray(p) ? p : p.toArray())) as [
        number[],
        number[],
      ];
      expect(b[0]).toBeCloseTo(-a[0]!, 4);
      expect(b[1]).toBeCloseTo(a[1]!, 4);
      expect(b[2]).toBeCloseTo(a[2]!, 4);
    };
    mirrored(right.nut, at(internals, 'nut'));
    mirrored(right.body, at(internals, 'body'));
    mirrored(right.pick, left.pick!);
    mirrored(right.fretting, palm(stage, 'left'));
    mirrored(right.picking, palm(stage, 'right'));
    expect(at(internals, 'nut').x).toBeGreaterThan(0);
    // ⚠ The music stand and its sheets never mirror: they stand where they stood.
    const stand = internals.guitar.model!.anchors.getWorldPosition(new THREE.Vector3());
    expect(stand.toArray()).toEqual(right.stand.toArray());
    // ⛔ Side looks from the player's left now, at the picking hand.
    stage.setView('side', 'reduce');
    internals.tick(800);
    expect(internals.camera.position.x).toBeLessThan(-0.5);
    // And back: right-handed again, Side from the right.
    await stage.setGuitar(card('electric'), false);
    internals.tick(800);
    mirrored(right.nut.clone().setX(-right.nut.x), at(internals, 'nut'));
    expect(internals.camera.position.x).toBeGreaterThan(0.5);
    stage.dispose();
  });

  it('⛔ live, frets a note the mouse plucked once, though the held keys bring it back (TASK-374)', async () => {
    const { stage, internals } = await standing('electric', null);
    stage.setHandsVisible(false);
    stage.setView('front', 'reduce');
    internals.tick(0);
    const point = stage.neckPoint(2, 5)!;
    const hit = stage.guitarAt(point.x, point.y)!;
    stage.pluck(hit, true, 1000);
    // The same note through the one door, among every door's held keys a poll later.
    stage.setHostPitches([hit.pitch], 1030);
    internals.tick(1040);
    expect(stage.guitarState!.dots.filter((dot) => dot.fret === 5)).toHaveLength(1);
    // ⚠ A key the mouse does not hold is fretted as ever.
    stage.setHostPitches([hit.pitch, hit.pitch + 7], 1060);
    internals.tick(1070);
    expect(stage.guitarState!.dots).toHaveLength(2);
    stage.dispose();
  });

  it('keeps the names on the neck readable, never mirrored', async () => {
    const { stage, internals } = await standing('electric', null);
    await stage.setGuitar(card('electric'), true);
    stage.setHandsVisible(false);
    stage.setView('front', 'reduce');
    internals.tick(0);
    const point = stage.neckPoint(2, 5)!;
    stage.pluck(stage.guitarAt(point.x, point.y)!, true, 1000);
    internals.tick(1040);
    const dot = internals.guitar.root!.getObjectByName('neck_dot_0')!;
    dot.updateWorldMatrix(true, false);
    expect(dot.visible).toBe(true);
    // ⛔ The neck is mirrored, the dot's face — its name — is not.
    const neck = internals.guitar.root!.getObjectByName('guitar_held')!;
    expect(neck.matrixWorld.determinant()).toBeLessThan(0);
    expect(dot.matrixWorld.determinant()).toBeGreaterThan(0);
    stage.dispose();
  });
});
