import { defineConfig } from '@playwright/test';

/**
 * The feature videos and the promo takes (`npm run showcase`, `npm run promo`),
 * filmed in the real release window over CDP — see `scripts/showcase.mjs`,
 * which starts the app and sets `SHOWCASE_CDP` (TASK-679B).
 *
 * ⚠ **One worker and in order**: there is one app window, and every tour drives
 * it. No web server and no browser of Playwright's own: nothing here runs
 * against Vite or a mock. ⚠ Never a gate: `ci:local` does not run these, and
 * `playwright.config.ts`' `e2e/` never collects `showcase/`.
 */
export default defineConfig({
  testDir: './showcase',
  testMatch: '*.tour.ts',
  fullyParallel: false,
  workers: 1,
  retries: 0,
  timeout: 300_000,
  reporter: 'list',
  // ⚠ A gesture aimed at nothing fails in 20 s and names its target, rather
  // than holding a take open until the five-minute test timeout.
  use: { actionTimeout: 20_000 },
});
