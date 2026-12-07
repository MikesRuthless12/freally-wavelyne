/**
 * ⛔ Time drives the stage (the charter; PRD FR-030's acceptance, roadmap
 * TASK-067): a 120 BPM run of sixteenths plays while the view moves through
 * every pair of shots — Front → Top → Side → Front, and back the other way —
 * and at every frame the keys, their names, the hands and the sheets'
 * highlights are exactly those of the same frames with the camera never
 * moving. The camera, the lid and the paper move; the music does not notice.
 * And over a song's page turns (FR-116): every half turned, lit and shown as
 * the still camera sees it.
 *
 * ⛔ **Phase M4 (TASK-391)**: Handscore's last case — a song's real pages turning
 * under the moving camera, engraved with VexFlow — came back with the engraver
 * (`LEFT-FOR-M4.md` step 3). The rest are Handscore's, their sheets the
 * recording stand-ins they always used.
 */

import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';

import PASSAGES from '../../crates/wavelyne-score/tests/page/ipc-fixtures.json';
import SONG from '../sheets/test/ipc-song.json';
import type { StageSong } from './input';
import { VisualClock } from '../score/state/transport';
import type { SheetKind } from '../sheets/engrave';
import { engraveSvg } from '../sheets/engraver';
import { SheetView, TURN_MS } from '../sheets/highlight';
import { trackOf, tracksOf, WORDS } from '../sheets/test/tracks';
import { scoreInput, trackInput } from '../sheets/track';
import { Stage } from './Stage';
import type { Shot } from './camera/shots';
import type * as ThreeModule from 'three';
import type * as PianoLoadModule from './pianos/load';
import type * as HandRigModule from './hands/rig';
import type * as NotesBridge from '../lib/notesBridge';

/** jsdom has no WebGL: a renderer that draws nothing. */
vi.mock('three', async (importOriginal) => {
  const three = await importOriginal<typeof ThreeModule>();
  class WebGLRenderer {
    shadowMap = { enabled: false, type: 0 };
    capabilities = { getMaxAnisotropy: () => 1 };
    render() {}
    // What the stage reads of a real renderer: its counts and its (here, no) context.
    info = { autoReset: true, reset() {}, render: { calls: 0, triangles: 0 } };
    // …and its textures, none of them on a GPU: a sheet's page is uploaded whole.
    properties = { get: () => ({}) };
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
// ⛔⛔ Step 4 (the owner's "Follow the played notes", 2026-12-06): the stand follows what the
// engine says it plays. Here the engine is faked, synchronously: it plays whatever lies under the
// test's clock — the stage's own `soundingAt` — and says it under each note's tag (its id + 1).
const engine = vi.hoisted(() => ({
  song: null as null | { arrangement: unknown },
  clock: null as null | { tick(now: number): number },
  now: 0,
}));
vi.mock('../lib/notesBridge', async (importOriginal) => {
  const real = await importOriginal<typeof NotesBridge>();
  const { soundingAt } = await import('./sounding');
  type Arrangement = Parameters<typeof soundingAt>[0];
  class HeardFeed {
    now = real.SILENT;
    before = real.SILENT;
    reading = 0;
    ask(): void {
      if (engine.song === null || engine.clock === null) return;
      const arrangement = engine.song.arrangement as Arrangement;
      const tick = engine.clock.tick(engine.now);
      const notes = [
        ...arrangement.parts.flatMap((part) => part.notes),
        ...(arrangement.drums?.notes ?? []),
      ].filter((note) => note.startTick <= tick);
      const lastNote = notes.reduce<(typeof notes)[number] | null>(
        (best, note) =>
          best === null ||
          note.startTick > best.startTick ||
          (note.startTick === best.startTick && note.id > best.id)
            ? note
            : best,
        null,
      );
      this.before = this.now;
      this.now = {
        playing: new Set([...soundingAt(arrangement, tick)].map((id) => id + 1)),
        rings: [{ started: notes.length, last: lastNote === null ? 0 : lastNote.id + 1 }],
      };
      this.reading += 1;
    }
    hush(): void {}
    started(): number[] {
      return real.startedSince(this.before, this.now);
    }
  }
  return { ...real, HeardFeed };
});

/** A song's notes as the engine plays them: each under its id + 1. */
function tagged<T extends StageSong>(song: T): T {
  const a = song.arrangement;
  song.tags = [...a.parts.flatMap((part) => part.notes), ...(a.drums?.notes ?? [])].map(
    (note) => [note.startTick, note.pitch, note.id + 1] as [number, number, number],
  );
  engine.song = song;
  return song;
}

vi.mock('./studio', async () => {
  const three = await import('three');
  return {
    studioEnvironment: () => new three.Texture(),
    loadStudio: () => new Promise(() => {}),
    studioFromFile: () => new three.Texture(),
  };
});
vi.mock('./pipeline', () => ({
  createPipeline: () => ({
    render() {},
    setSize() {},
    setPixelRatio() {},
    configure() {},
    dispose() {},
  }),
}));
/** The real grand and the real hands, read from disk. */
// (From `test/glb`, which imports none of the modules mocked here: `test/models` imports the
// rig, and a mock that waits on itself never resolves.)
vi.mock('./pianos/load', async (importOriginal) => {
  const actual = await importOriginal<typeof PianoLoadModule>();
  const { modelBytes, withoutImages } = await import('../score/test/glb');
  return {
    ...actual,
    loadPiano: (id: 'grand') => actual.parsePiano(id, withoutImages(modelBytes(id))),
  };
});
vi.mock('./hands/rig', async (importOriginal) => {
  const actual = await importOriginal<typeof HandRigModule>();
  const { modelBytes, withoutImages } = await import('../score/test/glb');
  const { GLTFLoader } = await import('three/addons/loaders/GLTFLoader.js');
  return {
    ...actual,
    loadHands: async () =>
      actual.handsFrom(
        (await new GLTFLoader().parseAsync(withoutImages(modelBytes('hands')), '')).scene,
      ),
  };
});

/** The scale passage, at 120 BPM in sixteenths (its eighths' ticks halved). */
function sixteenths(): StageSong {
  const passage = structuredClone(PASSAGES.find((p) => p.id === 'scale')!) as unknown as StageSong;
  const halve = (value: unknown): void => {
    if (Array.isArray(value)) value.forEach(halve);
    else if (value && typeof value === 'object') {
      const o = value as Record<string, unknown>;
      for (const key of Object.keys(o)) {
        if (/^(startTick|lenTicks|loopTicks|tick|endTick)$/.test(key) && typeof o[key] === 'number')
          o[key] = Math.round(o[key] / 2);
        else halve(o[key]);
      }
    }
  };
  halve(passage);
  passage.arrangement.bpm = 120;
  return tagged(passage);
}

/** A sheet that keeps what it was last lit with. */
interface Recorder {
  live: HTMLCanvasElement;
  shown: string;
  draw(tick: number, sounding: Set<number>): boolean;
  setTurnMs(ms: number): void;
  takeChanged(): 'all';
  paintsPlayhead(on: boolean): void;
  playheadAt(): null;
  engraved: { heads: Map<number, { page: number }[]>; measures: { page: number; start: number }[] };
  playheadColour: string;
}

function sheet(): Recorder {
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
    // An engraving with nothing on it: the stand stands at the last note played's own place.
    engraved: { heads: new Map(), measures: [] },
  };
  return view;
}

const FRAME_MS = 1000 / 60;
const MOVE_MS = 1400;
/** Every pair, each way: the moves the moving run makes, one after another. */
const ROUTE: Shot[] = ['top', 'side', 'front', 'side', 'top', 'front'];

/** What a run plays and the sheets on its desk, and what each frame reads of them. */
interface Setup {
  loaded: StageSong;
  views: Map<SheetKind, SheetView>;
  read: () => unknown;
}

/**
 * The fixture song at 600 BPM, its score and melody engraved with its sections (PRD
 * FR-116): their pages turn many times over the run, each half over `TURN_MS`.
 */
function turningPages(): Setup {
  const fixture = SONG as unknown as {
    doc: { song: { sections: { type: string; startBar: number; bars: number }[] } };
    stage: StageSong;
  };
  const { arrangement, handPlan } = structuredClone(fixture.stage);
  arrangement.bpm = 600;
  const sections = fixture.doc.song.sections.map((s) => ({
    startBar: s.startBar,
    bars: s.bars,
    label: s.type,
  }));
  const views = new Map<SheetKind, SheetView>();
  // Each part a track, the sections its markers: the sheets as the app sets them (`track.ts`).
  const { tracks, maps } = tracksOf(arrangement, 'Song', sections);
  const colours = { paper: '#fff', ink: '#000' };
  for (const kind of ['score', 'melody'] as const) {
    const { engraved } = engraveSvg(
      kind === 'score'
        ? scoreInput(tracks, maps, WORDS, colours)
        : trackInput(trackOf(tracks, kind), maps, WORDS, colours),
    );
    const page = () => Object.assign(document.createElement('canvas'), { width: 181, height: 256 });
    views.set(
      kind,
      new SheetView(page, 181, engraved, { highlight: '#000', halo: '#000', playhead: '#000' }),
    );
  }
  return {
    loaded: tagged({ arrangement, handPlan }),
    views,
    read: () => [...views.values()].map((v) => [v.shown(), v.turning, v.highlighted()]),
  };
}

/**
 * A stage playing the sixteenths (or `setup`'s song and sheets), its frames driven by hand;
 * and what each frame shows.
 */
async function run(
  moving: boolean,
  setup?: () => Setup,
): Promise<{ frames: string[]; seen: Set<string> }> {
  const canvas = document.createElement('canvas');
  const stage = new Stage(canvas);
  stage.resize(1280, 800);
  await stage.setPiano('grand');
  const internals = stage as unknown as {
    tick(now: number): void;
    hands: { ready: boolean; load(): Promise<void>; model: { root: THREE.Object3D } | null };
    piano: { keys: Map<number, THREE.Object3D> };
    camera: THREE.PerspectiveCamera;
    running: boolean;
  };
  // The hands, waited for (the stage asks for them as it is made).
  for (let i = 0; i < 200 && !internals.hands.ready; i++)
    await new Promise((r) => setTimeout(r, 5));
  const given = setup?.();
  const loaded = given?.loaded ?? sixteenths();
  stage.setSong(loaded);
  const views = new Map<SheetKind, ReturnType<typeof sheet>>([
    ['score', sheet()],
    ['melody', sheet()],
    ['chords', sheet()],
  ]);
  stage.setSheetBuilder(
    () => given?.views ?? (views as unknown as Map<SheetKind, SheetView>),
    'fixed',
  );
  stage.setPageTurn(TURN_MS);
  const clock = new VisualClock();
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
  engine.clock = clock;
  engine.song = loaded;
  internals.running = true;
  const frames: string[] = [];
  const seen = new Set<string>();
  const total = ROUTE.length * (MOVE_MS + 100);
  let next = 0;
  for (let now = 0; now <= total; now += FRAME_MS) {
    if (moving && next < ROUTE.length && now >= next * (MOVE_MS + 100)) {
      stage.setView(ROUTE[next++]!, 'normal', now);
    }
    engine.now = now;
    internals.tick(now);
    const keys = [...internals.piano.keys.values()].map((k) => k.rotation.x.toFixed(9));
    const names = Array.from({ length: 88 }, (_, i) => stage.labelOpacity(21 + i).toFixed(6));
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
    const lit = given ? given.read() : [...views.values()].map((v) => v.shown);
    frames.push(JSON.stringify([keys, names, stage.handsState.frame, bones, lit]));
    seen.add(
      `${stage.viewState.shot}:${stage.viewState.lay.toFixed(2)}:${stage.viewState.fan.toFixed(2)}`,
    );
    seen.add(
      `camera ${internals.camera.position
        .toArray()
        .map((n) => n.toFixed(2))
        .join(',')}`,
    );
  }
  stage.dispose();
  return { frames, seen };
}

describe('a sheet read up close and the views (PRD FR-029, FR-030, TASK-378)', () => {
  /** The real grand and hands, five sheets on the desk, a still song. */
  async function standing() {
    vi.stubGlobal('requestAnimationFrame', () => 0);
    vi.stubGlobal('cancelAnimationFrame', () => {});
    const stage = new Stage(document.createElement('canvas'));
    stage.resize(1280, 800);
    await stage.setPiano('grand');
    const views = new Map<SheetKind, ReturnType<typeof sheet>>([
      ['score', sheet()],
      ['melody', sheet()],
      ['chords', sheet()],
    ]);
    stage.setSheetBuilder(() => views as unknown as Map<SheetKind, SheetView>, 'fixed');
    return stage;
  }

  it('reads a sheet up close without moving the camera or the view (TASK-378)', async () => {
    const stage = await standing();
    const internals = stage as unknown as {
      tick(now: number): void;
      camera: THREE.PerspectiveCamera;
      running: boolean;
    };
    internals.running = true;
    stage.setView('top', 'reduce', 1000);
    internals.tick(1100);
    const camera = internals.camera.position.clone();
    const view = structuredClone(stage.viewState);
    stage.setReader('score', () => {});
    expect(stage.focusState.sheet).toBe('score');
    for (let now = 1200; now < 3000; now += FRAME_MS) internals.tick(now);
    expect(internals.camera.position.distanceTo(camera)).toBeLessThan(1e-9);
    expect(stage.viewState).toEqual(view);
    // A sheet not on the desk is not read.
    stage.setReader('drums', () => {});
    expect(stage.focusState.sheet).toBeNull();
    stage.setReader(null);
    expect(stage.focusState.sheet).toBeNull();
    stage.dispose();
    vi.unstubAllGlobals();
  });

  it("lights the reader with the desk's own moment, every frame (TASK-378)", async () => {
    const stage = await standing();
    const internals = stage as unknown as { tick(now: number): void; running: boolean };
    internals.running = true;
    const desk = sheet();
    stage.setSheetBuilder(
      () => new Map([['score', desk]]) as unknown as Map<SheetKind, SheetView>,
      'reader',
    );
    const loaded = sixteenths();
    stage.setSong(loaded);
    const clock = new VisualClock();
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
    engine.clock = clock;
    engine.song = loaded;
    let read = '';
    stage.setReader('score', (tick, sounding) => {
      read = `${tick.toFixed(3)}:${[...sounding].sort((a, b) => a - b).join(',')}`;
    });
    const seen = new Set<string>();
    let last = 0;
    for (let now = 0; now < 2000; now += FRAME_MS) {
      engine.now = now;
      internals.tick(now);
      // ⛔ Under the reader the stage is not drawn: the desk it covers is not lit either.
      expect(desk.shown).toBe('');
      seen.add(read);
      last = now;
    }
    // The song moved under it: a moment for every note played, notes underlined and let go.
    // ⛔ Step 4: one a note, never one a frame — the reader holds no clock (sixteenths at 120 BPM:
    // about sixteen in these two seconds).
    expect(seen.size).toBeGreaterThan(12);
    // The reader's moment is the desk's own: closed at that very frame, the desk lights it.
    stage.setReader(null);
    internals.tick(last);
    expect(desk.shown).toBe(read);
    stage.dispose();
    vi.unstubAllGlobals();
  });
});

describe('the views and the music', () => {
  it('leave every key, name, hand and highlight exactly as a still camera sees them, through every pair of views', async () => {
    vi.stubGlobal('requestAnimationFrame', () => 0);
    vi.stubGlobal('cancelAnimationFrame', () => {});
    const still = await run(false);
    const moving = await run(true);
    // The moving run moved: the lid closed, the sheets turned, the camera went round.
    expect([...moving.seen].some((s) => s.startsWith('top:1.00'))).toBe(true);
    expect([...moving.seen].some((s) => s.startsWith('side:0.00:1.00'))).toBe(true);
    expect([...moving.seen].filter((s) => s.startsWith('camera')).length).toBeGreaterThan(
      [...still.seen].filter((s) => s.startsWith('camera')).length + 100,
    );
    expect(moving.frames.length).toBe(still.frames.length);
    const first = moving.frames.findIndex((frame, i) => frame !== still.frames[i]);
    expect(first, `frame ${first} differs`).toBe(-1);
    // And the music moved under it: keys went down and came up, the hands played.
    expect(new Set(still.frames).size).toBeGreaterThan(100);
    vi.unstubAllGlobals();
  }, 180_000);

  it('turn every page exactly as a still camera sees it turn (PRD FR-116)', async () => {
    vi.stubGlobal('requestAnimationFrame', () => 0);
    vi.stubGlobal('cancelAnimationFrame', () => {});
    const still = await run(false, turningPages);
    const moving = await run(true, turningPages);
    expect(moving.frames.length).toBe(still.frames.length);
    const first = moving.frames.findIndex((frame, i) => frame !== still.frames[i]);
    expect(first, `frame ${first} differs`).toBe(-1);
    // The pages did turn under the moving camera: halves turning, more than one page shown.
    const sheets = still.frames.map(
      (f) => (JSON.parse(f) as unknown[])[4] as [number[], boolean, number[]][],
    );
    expect(sheets.filter((s) => s.some(([, turning]) => turning)).length).toBeGreaterThan(20);
    const shown = new Set(sheets.flatMap((s) => s.map(([pages]) => pages.join(','))));
    expect(shown.size).toBeGreaterThan(4);
    vi.unstubAllGlobals();
  }, 180_000);
});

describe('a note no hand can reach (TASK-101)', () => {
  it('goes down on its own: its key down at its moment, though no finger plays it', async () => {
    vi.stubGlobal('requestAnimationFrame', () => 0);
    vi.stubGlobal('cancelAnimationFrame', () => {});
    const stage = new Stage(document.createElement('canvas'));
    stage.resize(1280, 800);
    await stage.setPiano('grand');
    const loaded = sixteenths();
    const note = loaded.arrangement.parts[0]!.notes[3]!;
    loaded.handPlan = {
      ...loaded.handPlan,
      events: loaded.handPlan.events.filter((e) => e.noteId !== note.id),
      unreachable: [note.id],
    };
    stage.setSong(loaded);
    const clock = new VisualClock();
    clock.report(
      {
        playing: false,
        tick: note.startTick + Math.floor(note.lenTicks / 2),
        bpm: loaded.arrangement.bpm,
        loopTicks: loaded.arrangement.loopTicks,
      },
      0,
    );
    stage.setClock(clock);
    const internals = stage as unknown as { tick(now: number): void; running: boolean };
    internals.running = true;
    internals.tick(100);
    expect(stage.labelOpacity(note.pitch), 'its key down, its name hidden').toBe(0);
    stage.dispose();
  });
});
