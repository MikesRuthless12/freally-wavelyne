import { defineConfig, devices } from '@playwright/test';

/**
 * Playwright drives the **built** front end, not the dev server.
 *
 * ⚠ That distinction matters here: Tauri ships `dist/`, so a bug that only
 * exists after a production build — a stripped CSS custom property, a
 * tree-shaken locale catalog — is exactly the class of bug this suite has to be
 * able to see, and a dev-server run is blind to all of it.
 *
 * ⚠ **Chromium only.** Ronin renders in the operating system's own webview:
 * WebView2 on Windows, WKWebView on macOS, WebKitGTK on Linux. Playwright
 * cannot drive any of those. Chromium is the closest proxy for the layout and
 * scripting behaviour, and the things it cannot answer — real HiDPI, real
 * font fallback per OS, the actual webview's CSS support — belong in
 * `Live-To-Do.md` and are tested by hand. ⛔ A green run here is not a claim
 * that the app looks right on macOS.
 */
const PREVIEW_PORT = 4173;

export default defineConfig({
  testDir: './e2e',
  fullyParallel: true,
  // ⛔ No `.only` reaches CI. It is the single easiest way to turn a suite of
  // forty tests into a suite of one without anybody noticing it went green.
  forbidOnly: Boolean(process.env.CI),
  retries: process.env.CI !== undefined ? 1 : 0,
  // ⚠ Spread rather than `workers: … : undefined`. `tsconfig.json` sets
  // `exactOptionalPropertyTypes`, which draws the distinction between "absent"
  // and "present and undefined" — so the ternary is a type error and the honest
  // way to say "let Playwright decide" is to omit the key. CI pins it to 2
  // because the hosted runners have two cores and oversubscribing them makes
  // the suite slower and flakier at once.
  ...(process.env.CI !== undefined ? { workers: 2 } : {}),
  reporter: process.env.CI !== undefined ? [['github'], ['html', { open: 'never' }]] : [['list']],

  use: {
    baseURL: `http://127.0.0.1:${PREVIEW_PORT}`,
    trace: 'on-first-retry',
    screenshot: 'only-on-failure',
    // The minimum window from `product-vision.md` § Layout system. Testing at a
    // size the product refuses to run at proves nothing.
    viewport: { width: 1280, height: 720 },
  },

  projects: [
    {
      name: 'chromium',
      use: { ...devices['Desktop Chrome'] },
    },
  ],

  webServer: {
    command: `npm run preview -- --port ${PREVIEW_PORT} --strictPort`,
    url: `http://127.0.0.1:${PREVIEW_PORT}`,
    reuseExistingServer: process.env.CI === undefined,
    timeout: 120_000,
  },
});
