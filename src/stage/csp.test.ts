/**
 * ⛔⛔ **WHAT THE STAGE FETCHES IS WHAT THE SHIPPED CSP ALLOWS** — Phase M3, TASK-371.
 *
 * `src-tauri/tauri.conf.json`'s `app.security.csp` is the page's whole permission to load
 * anything. The stage's loaders ask it for three things, read here from the loaders' own fetches
 * (`score/test/serve.ts`), never assumed:
 *
 * - **its models and its studios**, `models/<id>.glb` and `env/studio_<theme>.hdr`, fetched from
 *   the page's own origin (`FileLoader`) — `connect-src 'self'`;
 * - ⛔ **every texture inside a model**, which `GLTFLoader` makes a `blob:` URL of and
 *   `ImageBitmapLoader` **fetches back** — on WebView2 (Chromium) and on WebKit from Safari 17 —
 *   so `connect-src` must name `blob:`, which `'self'` never matches. ▶ Missing, every texture
 *   fails and the models stand untextured, with nothing on screen to say why: Freally Handscore
 *   added the same `connect-src blob:` when its first real piano stood (its `65aa3c0`);
 * - the same blob as an `<img>` where `createImageBitmap` is missing (an older WebKitGTK):
 *   `img-src blob:`, which Wavelyne allowed already.
 *
 * ⚠ **What it does not need, and so is not given**: no worker (`worker-src`; the models are not
 * Draco- or meshopt-compressed and nothing here starts one), no `data:` fetch, no `eval` (three
 * 0.186's build has none), and nothing from another origin.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';

import { servePublic } from '../score/test/serve';
import { original } from './pianos/load';
import { loadStudio } from './studio';

/** The shipped CSP, directive by directive. */
const CONF = JSON.parse(
  readFileSync(join(__dirname, '..', '..', 'src-tauri', 'tauri.conf.json'), 'utf8'),
) as { app: { security: { csp: string } } };
const CSP = new Map(
  CONF.app.security.csp
    .split(';')
    .map((directive) => directive.trim().split(/\s+/))
    .filter((words) => words[0])
    .map(([name, ...sources]) => [name!, sources]),
);

/** The sources a fetch is held to: `connect-src`, or `default-src` where it is unnamed. */
const connect = CSP.get('connect-src') ?? CSP.get('default-src') ?? [];

const served = servePublic();
/** Every worker anything starts: none. */
const workers = vi.fn();
beforeAll(() => vi.stubGlobal('Worker', workers));
afterAll(() => {
  served.restore();
  vi.unstubAllGlobals();
});

describe('⛔⛔ the stage’s fetches and the shipped CSP (TASK-371)', () => {
  // A model with textures inside it, a guitar's, and the two studios — and no worker anywhere.

  it('loads models with textures, and studios, starting no worker', async () => {
    for (const id of ['hands', 'electric', 'grand']) await original(id);
    for (const theme of ['dark', 'light'] as const) await loadStudio(theme);
    expect(workers).not.toHaveBeenCalled();
    // The textures went the way WebView2 sends them: a blob URL, fetched back.
    expect(served.decoded.some((type) => type.startsWith('image/'))).toBe(true);
  });

  it('fetches only from its own origin and from blobs it made', () => {
    const page = new URL(document.baseURI);
    const kinds = new Set(
      served.fetched.map((url) =>
        url.startsWith('blob:') ? 'blob:' : new URL(url).origin === page.origin ? "'self'" : url,
      ),
    );
    expect([...kinds].sort()).toEqual(["'self'", 'blob:']);
    expect(served.fetched).toContain(new URL('models/hands.glb', page).href);
    expect(served.fetched).toContain(new URL('env/studio_dark.hdr', page).href);
  });

  it('⛔ is allowed every one of them by the shipped connect-src', () => {
    expect(connect).toContain("'self'");
    expect(connect, 'a texture inside a model is fetched back from its blob URL').toContain(
      'blob:',
    );
  });

  it('is allowed the blob as an image where the webview cannot decode it itself', () => {
    expect(CSP.get('img-src')).toContain('blob:');
  });

  it('asks nothing it does not need: no data: fetch, no eval, no other origin', () => {
    expect(connect).not.toContain('data:');
    expect(connect).not.toContain('*');
    expect(CSP.get('script-src')).not.toContain("'unsafe-eval'");
    expect(CSP.get('worker-src')).toBeUndefined();
  });
});
