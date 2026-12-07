// ⚠ A small static server, so the spike needs no dependency. `file://` will not
// do: an AudioWorklet module must come from a real origin.
//
// ⛔⛔ **IT SERVED ARBITRARY FILES FROM THE DISK, AND BOUND EVERY INTERFACE.**
// The first draft did `readFileSync(join(import.meta.dirname, request.url))`.
// Node's HTTP parser passes `..` segments through untouched, `join` then
// normalises them away from the root, and `listen(8177, cb)` with no host binds
// `0.0.0.0` — so while a developer had the spike open, anyone who could reach
// the port could ask for `/../../../../Users/<name>/.ssh/id_ed25519` and get it.
// ⚠ Found by `/security-review`.
//
// ⚠ It is dev-only and ships nowhere — the crate declares its own empty
// `[workspace]`, and nothing under `web/` is in `tauri.conf.json`'s resources —
// but "only the developer runs it" is not a reason to hand out their disk.
import { createServer } from 'node:http';
import { readFileSync } from 'node:fs';
import { extname, resolve, sep } from 'node:path';

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };
const ROOT = import.meta.dirname;

createServer((request, response) => {
  // ⛔ **Parse, decode, resolve, THEN check.** Testing the raw string for `..`
  // is the version that loses to `%2e%2e`.
  const url = new URL(request.url ?? '/', 'http://localhost');
  const wanted = url.pathname === '/' ? '/index.html' : decodeURIComponent(url.pathname);
  const target = resolve(ROOT, `.${wanted}`);

  // ⛔ **The prefix must include the separator.** Without it a sibling directory
  // whose name merely starts with the root's name passes.
  if (target !== ROOT && !target.startsWith(ROOT + sep)) {
    response.writeHead(403).end('outside the spike');
    return;
  }

  try {
    const body = readFileSync(target);
    response.writeHead(200, {
      'content-type': TYPES[extname(target)] ?? 'application/octet-stream',
    });
    response.end(body);
  } catch {
    response.writeHead(404).end('no');
  }
  // ⛔ **Loopback only.** There is no reason for this to be reachable from the
  // network, and every reason for it not to be.
}).listen(8177, '127.0.0.1', () => console.log('serving on http://127.0.0.1:8177'));
