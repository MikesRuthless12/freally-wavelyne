import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

// ⛔ Port 1420 is fixed and `strictPort` is on. Tauri's `devUrl` in
// `src-tauri/tauri.conf.json` points at exactly this port, so a Vite that
// quietly moved to 1421 because something else held 1420 would open a Tauri
// window on a dead URL — a blank window with no error anywhere.
const DEV_PORT = 1420;

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: {
    port: DEV_PORT,
    strictPort: true,
    host: '127.0.0.1',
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
