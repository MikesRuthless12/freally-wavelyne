/**
 * For the unit tests: **`public/` served to the stage's loaders as the release app serves it,
 * and every fetch they make written down.** Never imported by the app.
 *
 * ⛔ Phase M3, TASK-371: three's loaders run their real paths here — `FileLoader`'s `fetch` for
 * a model or a studio, and for a texture inside a model the path WebView2 takes
 * (`GLTFLoader` hands the image's bytes to `URL.createObjectURL` and `ImageBitmapLoader` fetches
 * that `blob:` URL back, then `createImageBitmap`). jsdom has none of `Request` with a page's
 * base, `URL.createObjectURL` or `createImageBitmap`, so this stands them in — and records each
 * URL fetched, which is what the CSP has to allow (`src/stage/csp.test.ts`).
 *
 * ⚠ **It imports only Node's own modules**: `frozen.test.ts` installs it before it lets three
 * load (see `webgl.ts`).
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const PUBLIC = join(__dirname, '..', '..', '..', 'public');

/** What the loaders asked for, in order: each URL as fetched. */
export interface Served {
  fetched: string[];
  /** The images decoded (`createImageBitmap`), by their blob's type. */
  decoded: string[];
  /** Puts back what was stood in. */
  restore(): void;
}

/**
 * Serves `public/` at jsdom's page (`document.baseURI`) and blobs made by `URL.createObjectURL`,
 * until `restore`. Anything else is a 404.
 */
export function servePublic(): Served {
  const fetched: string[] = [];
  const decoded: string[] = [];
  const blobs = new Map<string, Blob>();
  let made = 0;
  const page = new URL(document.baseURI);
  const was = {
    fetch: Object.getOwnPropertyDescriptor(globalThis, 'fetch'),
    Request: Object.getOwnPropertyDescriptor(globalThis, 'Request'),
    createImageBitmap: Object.getOwnPropertyDescriptor(globalThis, 'createImageBitmap'),
    createObjectURL: Object.getOwnPropertyDescriptor(URL, 'createObjectURL'),
    revokeObjectURL: Object.getOwnPropertyDescriptor(URL, 'revokeObjectURL'),
  };

  /** What `FileLoader` builds: only the URL is read back, resolved as a page resolves it. */
  class PageRequest {
    readonly url: string;
    constructor(input: string) {
      this.url = new URL(input, page).href;
    }
  }

  const response = (status: number, body: { bytes?: ArrayBuffer; blob?: Blob }) => ({
    status,
    ok: status === 200,
    statusText: status === 200 ? 'OK' : 'Not Found',
    // ⚠ No body stream: `FileLoader` then reads it whole, as it does where streams are absent.
    body: undefined,
    headers: new Headers(),
    arrayBuffer: () => Promise.resolve(body.bytes ?? new ArrayBuffer(0)),
    blob: () => Promise.resolve(body.blob ?? new Blob([])),
  });

  const fetchPublic = (input: string | PageRequest) => {
    const url = typeof input === 'string' ? input : input.url;
    fetched.push(url);
    if (url.startsWith('blob:')) {
      const blob = blobs.get(url);
      return Promise.resolve(response(blob ? 200 : 404, blob ? { blob } : {}));
    }
    const at = new URL(url, page);
    if (at.origin !== page.origin) return Promise.resolve(response(404, {}));
    try {
      const file = readFileSync(join(PUBLIC, decodeURIComponent(at.pathname)));
      // This realm's own ArrayBuffer, sized to the file (Node's may be a slice of a pool).
      const bytes = new ArrayBuffer(file.byteLength);
      new Uint8Array(bytes).set(file);
      return Promise.resolve(response(200, { bytes }));
    } catch {
      return Promise.resolve(response(404, {}));
    }
  };

  const define = (on: object, name: string, value: unknown) =>
    Object.defineProperty(on, name, { value, configurable: true, writable: true });
  define(globalThis, 'fetch', fetchPublic);
  define(globalThis, 'Request', PageRequest);
  define(globalThis, 'createImageBitmap', (blob: Blob) => {
    decoded.push(blob.type);
    return Promise.resolve({ width: 4, height: 4, close: () => undefined });
  });
  define(URL, 'createObjectURL', (blob: Blob) => {
    const url = `blob:${page.origin}/${++made}`;
    blobs.set(url, blob);
    return url;
  });
  define(URL, 'revokeObjectURL', (url: string) => blobs.delete(url));

  return {
    fetched,
    decoded,
    restore() {
      const put = (on: object, name: string, descriptor: PropertyDescriptor | undefined) => {
        if (descriptor) Object.defineProperty(on, name, descriptor);
        else Reflect.deleteProperty(on, name);
      };
      put(globalThis, 'fetch', was.fetch);
      put(globalThis, 'Request', was.Request);
      put(globalThis, 'createImageBitmap', was.createImageBitmap);
      put(URL, 'createObjectURL', was.createObjectURL);
      put(URL, 'revokeObjectURL', was.revokeObjectURL);
    },
  };
}
