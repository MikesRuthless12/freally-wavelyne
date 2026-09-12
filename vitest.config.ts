import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';

// ⚠ **The same injection as `vite.config.ts`, and it has to be repeated here.**
// Vitest does not read the app's Vite config, so a component that renders
// `__APP_VERSION__` throws `ReferenceError` in jsdom while working perfectly in
// the browser — a component test failing for a reason that has nothing to do
// with the component.
const APP_VERSION = (
  JSON.parse(readFileSync(resolve(__dirname, 'package.json'), 'utf8')) as { version: string }
).version;

export default defineConfig({
  plugins: [react()],
  define: { __APP_VERSION__: JSON.stringify(APP_VERSION) },
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: ['./src/test/setup.ts'],
    // ⛔ e2e is Playwright's job and it is a separate gate. A Playwright spec
    // picked up by vitest fails in a way that reads like a broken component.
    //
    // ⛔⛔ **`scripts/` IS IN THE SET FROM TASK-129, AND IT HAD TO BE.** The
    // build scripts are as much a part of the product as `src/` — one of them
    // decides whether an installed application can ever be updated again — and
    // `src/**` alone meant a test written beside a script was **collected by
    // nothing**: green, never run, and indistinguishable from a passing one.
    // ⚠ That is this project's signature defect pointed at its own test suite.
    include: ['src/**/*.{test,spec}.{ts,tsx}', 'scripts/**/*.{test,spec}.mjs'],
    exclude: ['e2e/**', 'node_modules/**', 'dist/**'],
    css: true,
  },
});
