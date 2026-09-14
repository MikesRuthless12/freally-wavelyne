import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

import { reticle } from '@reticlehq/vite-plugin';
// ⛔ Port 1420 is fixed and `strictPort` is on. Tauri's `devUrl` in
// `src-tauri/tauri.conf.json` points at exactly this port, so a Vite that
// quietly moved to 1421 because something else held 1420 would open a Tauri
// window on a dead URL — a blank window with no error anywhere.
//
// ⚠ **The HOST has to match too, and `localhost` is not a spelling of
// `127.0.0.1`.** This server binds IPv4 only; on a machine where `localhost`
// resolves to `::1` first, a `devUrl` of `http://localhost:1420` produces
// exactly the same blank window the port rule exists to prevent. Both sides say
// `127.0.0.1`, and Playwright's config already did.
// ⛔ **Read from `package.json`, which the CI pre-flight has already tied to
// `Cargo.toml`.** The titlebar names the build, and it has to do so in a
// browser and in Playwright as well as inside Tauri — see `src/vite-env.d.ts`
// for why that is one source of truth rather than two.
const APP_VERSION = (
  JSON.parse(readFileSync(resolve(__dirname, 'package.json'), 'utf8')) as { version: string }
).version;

const DEV_PORT = 1420;
const DEV_HOST = '127.0.0.1';

export default defineConfig({
  plugins: [reticle(), react(), tailwindcss()],
  define: { __APP_VERSION__: JSON.stringify(APP_VERSION) },
  clearScreen: false,
  server: {
    port: DEV_PORT,
    strictPort: true,
    host: DEV_HOST,
    watch: {
      // The Rust side has its own watcher. Without this, every `cargo build`
      // artifact retriggers a front-end reload.
      ignored: ['**/src-tauri/**', '**/target/**'],
    },
  },
  build: {
    // The system webview on the oldest OS Wavelyne supports. Tauri 2's floor is
    // Edge WebView2 on Windows, WKWebView on macOS 10.15+, WebKitGTK on Linux.
    target: ['es2022', 'chrome110', 'safari15'],
    sourcemap: false,
    outDir: 'dist',
    emptyOutDir: true,
    rollupOptions: {
      // ⛔ **Two entry points, and the second one matters for cold start.** The
      // splash lives in its own transparent window and its own document, so it
      // must not pull the application in behind it — `splash.html` loads the
      // artwork, forty lines of animation, and nothing else. Listing it here is
      // what keeps them separate: a single-entry build would inline the splash
      // into the app's chunk and it would arrive *after* everything it exists
      // to cover.
      input: {
        main: resolve(__dirname, 'index.html'),
        splash: resolve(__dirname, 'splash.html'),
      },
    },
  },
});
