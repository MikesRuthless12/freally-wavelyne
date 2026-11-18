/**
 * ⛔⛔ **THE STAGE UNDER THIS APP'S FROZEN PROTOTYPE** — Phase M3, TASK-371.
 *
 * `src-tauri/tauri.conf.json` sets `app.security.freezePrototype`, and Tauri then runs, before
 * the page's first script, exactly one line (`scripts/freeze_prototype.js` in `tauri` 2.12.5,
 * this app's): `Object.freeze(Object.prototype)`. ⚠ **Only `Object.prototype`** —
 * `Function.prototype` and `Array.prototype` stay as they are, so this freezes that one and no
 * more: a test stricter than the app would fail on code the app runs happily.
 *
 * ▶ **Why it matters**: under that freeze an assignment to a property every object inherits —
 * `toString`, `valueOf`, `constructor`, … — on an ordinary object throws in strict code, which
 * every module is. Reticle's SDK died exactly so (zod's `errorUtil.toString = …`): its module
 * failed to evaluate, `window.reticle` stayed undefined, and nothing said why (`CLAUDE.md`).
 * A stage that died the same way would be a blank view and a green suite.
 *
 * ⛔ **So nothing of three's or the stage's is imported at the top of this file** — a static
 * import is evaluated before the first line runs, so it would load before the freeze. Each is
 * imported inside a test, after it. The helpers imported here (`score/test/glb.ts`, `serve.ts`,
 * `webgl.ts`) import only Node's own modules.
 *
 * ⚠ **The test runner's own stack traces are switched off in this file.** Vite's module runner,
 * which Vitest runs every module through, maps a stack trace back to the source with an
 * `Error.prepareStackTrace` that copies each call site's members onto a plain object —
 * `constructor` and `toString` among them (`cloneCallSite`, `vite/dist/node/module-runner.js`).
 * Under the freeze that is the very assignment above, so the first error anything logged (jsdom
 * saying it has no 2D canvas) threw again inside the logging. It is the runner's code, not the
 * app's — the webview maps nothing — so a failure here reads with raw, unmapped stacks.
 *
 * ⚠ Vitest runs each test file in a process of its own (`isolate`, its default), so the freeze
 * ends with this file and no other test runs under it.
 */

import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { afterAll, describe, expect, it, vi } from 'vitest';

import type { InstrumentInfo } from '../score/lib/bridge-types';
import { modelBytes, withoutImages } from '../score/test/glb';
import { servePublic } from '../score/test/serve';
import { fake2d, fakeWebgl2 } from '../score/test/webgl';

// ⛔ Tauri's own line, before anything of the stage's has been evaluated.
Object.freeze(Object.prototype);
// ⚠ The runner's source-mapped stacks, which cannot run under it (see the note above).
(Error as { prepareStackTrace?: unknown }).prepareStackTrace = undefined;

/** Every module of the stage's own — not its tests — each loaded on first ask. */
const MODULES = import.meta.glob(['./**/*.{ts,tsx}', '!./**/*.test.{ts,tsx}']);

/** The stage's models: `public/models/manifest.json` names each `*.glb` beside it (16, then M14.2's). */
const MODELS_DIR = join(__dirname, '..', '..', 'public', 'models');
const MANIFEST = JSON.parse(readFileSync(join(MODELS_DIR, 'manifest.json'), 'utf8')) as {
  models: Record<string, unknown>;
};
const MODELS = Object.keys(MANIFEST.models);

const served = servePublic();
afterAll(() => served.restore());

describe('⛔⛔ the stage under the frozen prototype (TASK-371)', () => {
  it('is frozen as Tauri freezes it — and a write to it throws here (the control)', () => {
    expect(Object.isFrozen(Object.prototype)).toBe(true);
    expect(Object.isFrozen(Function.prototype)).toBe(false);
    expect(Object.isFrozen(Array.prototype)).toBe(false);
    // ⛔ What killed Reticle's SDK: an inherited property assigned on an ordinary object.
    const zod: Record<string, unknown> = {};
    expect(() => {
      zod.toString = () => 'error';
    }).toThrow(TypeError);
  });

  // ⚠ Loading three and fifty modules takes seconds while a thousand other test files load too.
  it('evaluates three, its addons and every module of the stage', { timeout: 60_000 }, async () => {
    const three = await import('three');
    expect(three.REVISION).toBe('186');
    expect(Object.keys(MODULES)).toContain('./Stage.ts');
    expect(Object.keys(MODULES).length).toBeGreaterThan(40);
    for (const [path, load] of Object.entries(MODULES)) {
      await expect(load(), path).resolves.toBeTruthy();
    }
  });

  it(
    'reads every model and both studios through the loaders the app uses',
    { timeout: 60_000 },
    async () => {
      const { original } = await import('./pianos/load');
      const { loadStudio } = await import('./studio');
      const onDisk = readdirSync(MODELS_DIR)
        .filter((file) => file.endsWith('.glb'))
        .map((file) => file.slice(0, -'.glb'.length));
      expect(onDisk.sort()).toEqual([...MODELS].sort());
      // The stage's first sixteen (TASK-371), the synth and the keys family's nine (TASK-951, 952),
      // the mallets' four (TASK-956), the trumpet and the trombone (TASK-959).
      expect(MODELS).toHaveLength(32);
      for (const id of MODELS) {
        const root = await original(id);
        expect(root.children.length, id).toBeGreaterThan(0);
      }
      for (const theme of ['dark', 'light'] as const) {
        const hdr = await loadStudio(theme);
        expect(hdr.image.width, theme).toBe(1024);
      }
      // ⚠ The textures inside the models came the way WebView2 takes them: bytes to a blob URL,
      // fetched back and decoded (`csp.test.ts` holds the CSP to it).
      expect(served.decoded.length).toBeGreaterThan(0);
      expect(served.fetched.some((url) => url.startsWith('blob:'))).toBe(true);
    },
  );

  it('parses a model handed to it as bytes, as the tests do', async () => {
    const { parsePiano } = await import('./pianos/load');
    const piano = await parsePiano('upright', withoutImages(modelBytes('upright')));
    expect(piano.keys.size).toBe(88);
  });

  it('stands a real WebGL renderer up and draws frames of every stand', async () => {
    const { Stage } = await import('./Stage');
    const { default: records } = await import('../score/test/ipc-generations.json');
    const canvas = document.createElement('canvas');
    const { gl, calls } = fakeWebgl2(canvas);
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (
      this: HTMLCanvasElement,
      kind: string,
    ) {
      if (kind === '2d') return fake2d(this);
      return this === canvas && kind === 'webgl2' ? gl : null;
    });
    vi.stubGlobal('requestAnimationFrame', () => 0);
    vi.stubGlobal('cancelAnimationFrame', () => undefined);
    const stage = new Stage(canvas);
    const internals = stage as unknown as {
      tick(now: number): void;
      running: boolean;
      hands: { ready: boolean };
    };
    stage.resize(640, 360);
    stage.setRoom('#090c09', 'dark');
    internals.running = true;
    let now = 1000;
    const frames = (n: number) => {
      for (let i = 0; i < n; i++) internals.tick((now += 1000 / 60));
    };
    for (let i = 0; i < 400 && !internals.hands.ready; i++)
      await new Promise((r) => setTimeout(r, 5));
    expect(internals.hands.ready).toBe(true);
    await stage.setPiano('grand');
    frames(3);
    stage.setView('top', 'reduce', now);
    frames(3);
    const electric = records.instruments.find((card) => card.asset === 'electric');
    await stage.setGuitar(electric as unknown as InstrumentInfo);
    expect(stage.standing.guitar).toBe('electric');
    frames(3);
    await stage.setGuitar(null);
    await stage.setPads(true);
    expect(stage.standing.stand).toBe('pads');
    frames(3);
    await stage.setKit(true, true);
    expect(stage.standing.stand).toBe('kit');
    frames(3);
    // Real frames: shaders compiled, programs linked and things drawn, on a context that drew
    // nothing — three's whole renderer ran under the freeze, not a mock of it.
    expect(calls.get('compileShader') ?? 0).toBeGreaterThan(10);
    expect(calls.get('linkProgram') ?? 0).toBeGreaterThan(5);
    expect((calls.get('drawElements') ?? 0) + (calls.get('drawArrays') ?? 0)).toBeGreaterThan(20);
    stage.dispose();
  }, 60_000);
});
