import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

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
const DEV_PORT = 1420;
const DEV_HOST = '127.0.0.1';

export default defineConfig({
  plugins: [react(), tailwindcss()],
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
    // The system webview on the oldest OS Ronin supports. Tauri 2's floor is
    // Edge WebView2 on Windows, WKWebView on macOS 10.15+, WebKitGTK on Linux.
    target: ['es2022', 'chrome110', 'safari15'],
    sourcemap: false,
    outDir: 'dist',
    emptyOutDir: true,
  },
});
