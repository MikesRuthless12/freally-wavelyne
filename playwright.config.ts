import { defineConfig, devices } from '@playwright/test';

/**
 * Playwright drives the **built** front end, not the dev server.
 *
 * ⚠ That distinction matters here: Tauri ships `dist/`, so a bug that only
 * exists after a production build — a stripped CSS custom property, a
 * tree-shaken locale catalog — is exactly the class of bug this suite has to be
 * able to see, and a dev-server run is blind to all of it.
 *
 * ⚠ **Chromium only.** Wavelyne renders in the operating system's own webview:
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
  // ⛔⛔ **THE JSON REPORTER IS WHAT MAKES A FLAKY TEST VISIBLE** — CRH12,
  // 2026-09-24. Under `CI` a test that fails and then passes its retry counts as
  // passed, and `github` / `html` were the only record — reporters nobody opens
  // after a green run. `scripts/ci-local.mjs` reads `stats.flaky` out of this
  // file after every Playwright gate and prints it in the row and under the
  // verdict. ⚠ `scripts/lib/ci-plan.mjs` spells the same path, and
  // `scripts/ci-plan.test.mjs` fails if the two disagree.
  reporter:
    process.env.CI !== undefined
      ? [
          ['github'],
          ['html', { open: 'never' }],
          ['json', { outputFile: 'test-results/playwright.json' }],
        ]
      : [['list']],

  use: {
    baseURL: `http://127.0.0.1:${PREVIEW_PORT}`,
    trace: 'on-first-retry',
    screenshot: 'only-on-failure',
    // The minimum window from `product-vision.md` § Layout system. Testing at a
    // size the product refuses to run at proves nothing.
    viewport: { width: 1280, height: 720 },
  },

  /**
   * ⛔ **Two projects, and the split is by file rather than by browser.**
   *
   * `ci-local.mjs` used to select these two gates by naming spec files
   * — `playwright test smoke.spec.ts` and `playwright test sweep.spec.ts` — so
   * a spec added to `e2e/` ran locally, passed review, and **was never executed
   * by CI at all**. Nothing went red; the new file simply did not exist as far
   * as the pipeline was concerned. That is the same class of failure as an
   * `--only=` that matches nothing, which this project has already been bitten
   * by once.
   *
   * A project with a rule instead of a list means a new spec joins `e2e`
   * automatically, and the only way to leave it out is to say so here.
   */
  projects: [
    {
      name: 'e2e',
      use: {
        ...devices['Desktop Chrome'],
        /**
         * ⛔⛔ **A FAKE CAMERA AND MICROPHONE, GRANTED WITHOUT A PROMPT** —
         * TASK-109A.
         *
         * ▶ Phase 9.5's media rides the webview's WebRTC stack, and a headless
         * runner has neither device nor anybody to click a permission dialog.
         * ⚠ Chromium's fake devices produce a **real `MediaStreamTrack`** —
         * a moving pattern and a tone — so `replaceTrack`, the transceiver
         * directions and the encoder caps are all exercised for real. Only the
         * hardware is fake.
         *
         * ⛔ **Here, in the project block, and never in a spec.** A spec that
         * launched its own browser would test a different browser than the rest
         * of the suite — and a flag set in one file is a flag the next spec
         * silently does not have.
         */
        launchOptions: {
          args: [
            '--use-fake-ui-for-media-stream',
            '--use-fake-device-for-media-stream',
            '--autoplay-policy=no-user-gesture-required',
          ],
        },
      },
      // ⚠ Everything except the sweep and the documentation shots, each of
      // which is its own gate because its deliverable is the pictures rather
      // than the tick.
      testIgnore: /(sweep|docs-shots)\.spec\.ts/,
    },
    {
      name: 'sweep',
      use: { ...devices['Desktop Chrome'] },
      testMatch: /sweep\.spec\.ts/,
    },
    {
      // ⛔⛔ **THE ANNOTATED DOCUMENTATION SCREENSHOTS — TASK-132A, § F-33.**
      //
      // ▶ Its own project for two reasons, and the second is the one that
      // matters: it **can write files into the repository**, which no other
      // spec does, and it has two modes — `DOCS_SHOTS=check` compares, and is
      // the default; `DOCS_SHOTS=write` renders, and only `npm run docs:shots`
      // sets it. ⛔ Write was the default until 2026-09-24 (CRH10), so a bare
      // `npm run test:e2e` — every project, this one included — silently
      // rewrote `docs/img/`. See `scripts/lib/docs-shots-mode.mjs`.
      //
      // ⛔ **A pinned viewport and no device scale factor**, because a
      // screenshot taken at a different size is a different picture and the
      // drift gate would be red for a reason that has nothing to do with the
      // product. This is the same 1280×720 the rest of the suite uses — the
      // minimum window the product supports.
      name: 'docs-shots',
      use: {
        ...devices['Desktop Chrome'],
        viewport: { width: 1280, height: 720 },
        deviceScaleFactor: 1,
      },
      testMatch: /docs-shots\.spec\.ts/,
    },
  ],

  webServer: {
    command: `npm run preview -- --port ${PREVIEW_PORT} --strictPort`,
    url: `http://127.0.0.1:${PREVIEW_PORT}`,
    // ⛔⛔ **REUSE IS THE SILENT FAILURE, AND `--strictPort` DOES NOT PROTECT
    // AGAINST IT.** When `CI` is unset Playwright attaches to whatever is
    // already on 4173 instead of starting anything — so the `--strictPort` above
    // sits on a command that never runs, and every spec executes against a
    // DIFFERENT APPLICATION while reporting normally.
    //
    // ⚠ Recorded 2026-09-09 from the Freally MIDI Master session, which had this
    // exact shape on its own port and ran 322 specs twice in reuse mode against
    // a port that merely happened to be free. Both passed. Neither was evidence.
    //
    // ▶ `ci:local` sets `CI`, so THE GATE is safe and gets a loud port error. A
    // bare `npx playwright test` is the unsafe one. ⛔ A passing suite in reuse
    // mode is only evidence if you know what was on the port.
    reuseExistingServer: process.env.CI === undefined,
    timeout: 120_000,
  },
});
