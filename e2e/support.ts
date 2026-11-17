import { readFileSync } from 'node:fs';

import { expect } from '@playwright/test';
import type { Page } from '@playwright/test';

/**
 * ⛔ The style every raw screenshot takes (`page.screenshot({ style: NO_CURSOR })`):
 * the fleet's cursor hidden (`screenshot.css`, TASK-339). ESLint refuses a
 * `.screenshot(` call in `e2e/` whose options have no `style`.
 */
export const NO_CURSOR = readFileSync(new URL('./screenshot.css', import.meta.url), 'utf8');

/**
 * ⚠ The fallback when Playwright hands a test no `baseURL` — the same port
 * `playwright.config.ts` pins. Written once here rather than in every spot a
 * spec compares an origin.
 */
export const PREVIEW_ORIGIN = 'http://127.0.0.1:4173';

/**
 * ⚠ The key `loadPreferences` falls back to outside Tauri — `BROWSER_KEY` in
 * `src/state/preferences.ts`, which does not export it. Written once here rather
 * than in every spec that plants or reads the document.
 */
const PREFERENCES_KEY = 'freally-wavelyne.preferences';

/**
 * Opening the application, the way every spec needs it.
 *
 * ⚠ **Three things happen between `goto` and a usable window, and each has
 * already broken a test in this suite.**
 *
 * 1. `goto` resolves before React has mounted. The first render waits on this
 *    machine's stored preferences (`main.tsx`), so there is a real gap in which
 *    the document exists and the application does not — a key pressed in that
 *    gap goes nowhere, because no listener is attached yet.
 * 2. From TASK-022 the **splash** covers everything at startup. It is a
 *    full-screen overlay that deliberately takes the first click, so a test that
 *    starts pressing immediately has its first action swallowed by a skip.
 * 3. From TASK-024A the **agreement** follows it. Playwright gives every test a
 *    fresh context, so **every test is a first run** and every test meets
 *    § F-27's gate.
 *
 * ⛔ None of it is worked around — it is *waited for*, because all three are how
 * the application really behaves. A test that hid the splash or seeded an
 * acceptance would be testing a build no user ever runs, and the gate is
 * precisely the thing least worth faking.
 */
export async function openApp(page: Page): Promise<void> {
  // ⛔ The splash is **mandatory and unskippable** from 2026-08-25 (owner
  // decision, FL Studio's rule). Every test that only wants to reach the
  // application would otherwise sit through the full leap, strike and cut —
  // roughly two seconds each, on every one of them. Seeding the setting is the
  // honest way past it: it is a real preference a real user can set, and
  // `splash.spec.ts` is where the splash itself is tested, without the seed.
  await seedPreferences(page, { skipSplash: true, splashSeen: true });
  await page.goto('/');
  await enterApp(page);
}

/**
 * Plants preferences **before the application loads**, merging rather than
 * replacing.
 *
 * ⚠ Merging matters: `openApp` seeds the splash setting and individual tests
 * seed their own keys on top. A helper that replaced the document would make
 * whichever ran last silently discard the other's.
 *
 * ⚠ `localStorage` because Playwright has no Rust behind it — `loadPreferences`
 * falls back to exactly this key outside Tauri.
 */
export async function seedPreferences(page: Page, patch: Record<string, unknown>): Promise<void> {
  await page.addInitScript(
    ({ key, seed }: { key: string; seed: Record<string, unknown> }) => {
      let document: Record<string, unknown> = {};
      try {
        const raw = localStorage.getItem(key);
        if (raw !== null) document = JSON.parse(raw) as Record<string, unknown>;
      } catch {
        document = {};
      }
      localStorage.setItem(key, JSON.stringify({ ...document, ...seed }));
    },
    { key: PREFERENCES_KEY, seed: patch },
  );
}

/**
 * What the application has saved, read back from the key `seedPreferences`
 * plants — `null` until anything has been written.
 *
 * ⚠ The application's write is debounced, so a caller polls this
 * (`expect.poll`) rather than reading it once.
 */
export function storedPreferences<T extends object = Record<string, unknown>>(
  page: Page,
): Promise<T | null> {
  return page.evaluate((key) => {
    const raw = localStorage.getItem(key);
    return raw === null ? null : (JSON.parse(raw) as T);
  }, PREFERENCES_KEY);
}

/** Waits out the whole splash, for the tests that want a real first run. */
export async function watchSplashThrough(page: Page): Promise<void> {
  const splash = page.getByTestId('splash');
  await splash.waitFor({ state: 'visible', timeout: 5000 }).catch(() => undefined);
  // ⚠ Generous: the leap is 1400 ms, plus the strike and the cut on top.
  await expect(splash).toHaveCount(0, { timeout: 8000 });
}

/** Gets past the splash and the first-run agreement, and waits for the frame. */
export async function enterApp(page: Page): Promise<void> {
  await dismissSplash(page);
  await acceptAgreement(page);
  await answerUpdateConsent(page);
  await expect(page.getByTestId('app-frame')).toBeVisible();
}

/**
 * ⛔⛔ **THE THIRD GATE, AND IT ARRIVED ON 2026-09-17.**
 *
 * ▶ `UpdateConsent` asks once, on a first run, whether Wavelyne may check for
 * updates when it starts — the one thing in this product that opens a socket
 * without being asked to. ⚠ **Playwright gives every test a fresh context, so
 * every test is a first run**, exactly as the note on the agreement says.
 *
 * ⛔ It went in without this helper, and its scrim is `wavelyne-modal-scrim`:
 * it intercepts every pointer event in the window. Three cases in
 * `patterns.spec.ts` sat retrying a click for two and a half minutes against a
 * dialog nothing was answering. ⚠ And because Playwright no longer runs in
 * GitHub CI, the only place that could say so was the owner's own `ci:local`.
 *
 * ⛔ **Answered, not seeded.** The dialog is the § F-27-shaped gate on a real
 * capability; a helper that planted `updateCheckAsked` would be testing a build
 * no first-time user ever runs, which is the thing least worth faking. ⚠ *No*
 * is the answer, so a spec can never reach the network.
 */
export async function answerUpdateConsent(page: Page): Promise<void> {
  const gate = page.getByTestId('update-consent');
  // ⚠ Bounded, and the catch is for the specs that seed `updateCheckAsked`
  // themselves — see `updateconsent.test.tsx` for what the setting means.
  await gate.waitFor({ state: 'visible', timeout: 5000 }).catch(() => undefined);
  if ((await gate.count()) === 0) return;

  await page.getByTestId('update-consent-no').click();
  // ⚠ The **scrim**, not just the dialog: the scrim is what intercepts
  // clicks, and it outlives the dialog by the length of the cut.
  await expect(page.getByTestId('update-consent-scrim')).toHaveCount(0);
}

/**
 * Waits until the splash is gone, however it got there.
 *
 * ⛔ **It is no longer dismissed — nothing dismisses it.** This used to press
 * `Escape`; there is no skip any more, so the only thing to do is wait. Callers
 * that seeded `skipSplash` never see one, and this returns immediately.
 *
 * ⚠ The wait is still *for the element*, not a sampled `count()`. `goto`
 * resolves before React mounts, so a bare count returns 0 in that gap and this
 * would return while the full-screen overlay was still mounting — swallowing the
 * caller's first click, in every test that opens the application.
 */
export async function dismissSplash(page: Page): Promise<void> {
  const splash = page.getByTestId('splash');
  if ((await splash.count()) === 0) return;
  await expect(splash).toHaveCount(0, { timeout: 8000 });
}

/** Reads the agreement to the end and accepts it, if it is being asked for. */
export async function acceptAgreement(page: Page): Promise<void> {
  const gate = page.getByTestId('eula');

  // ⛔ **Wait for the gate itself, not for whichever of two things appears
  // first.** The frame renders *behind* the agreement — deliberately, so the
  // first frame after acceptance is not a flash of layout — so racing the two
  // resolves on the frame instantly and this returns while the gate is still
  // mounting. Every click afterwards then lands on the scrim.
  //
  // ⚠ The catch is for the handful of tests that plant an acceptance before
  // loading, where no gate ever appears. It is bounded, so a gate that genuinely
  // fails to appear still fails the test that needed it.
  await gate.waitFor({ state: 'visible', timeout: 5000 }).catch(() => undefined);
  if ((await gate.count()) === 0) return;

  // ⚠ Scrolled with `scrollTo` rather than by pressing `End`, because this runs
  // inside tests that are about something else entirely, and a keystroke here
  // would be one more thing for them to be wrong about.
  await page.getByTestId('eula-text').evaluate((node) => {
    node.scrollTo({ top: node.scrollHeight });
  });
  await page.getByTestId('eula-agree').click();
  // ⚠ The **scrim**, not just the dialog: the scrim is what intercepts clicks,
  // and it outlives the dialog by the length of the cut.
  await expect(page.getByTestId('eula-scrim')).toHaveCount(0);
}

/**
 * Is anything actually **painted** inside this box that was not there before?
 *
 * ⛔ The assertion the rest of the suite could not make. Wavelyne's modals and
 * regions appear through a CSS **mask**, and a mask does not affect hit
 * testing — so an element wiped to fully transparent stays `visible` to
 * Playwright, stays clickable, and passes every attribute assertion, while the
 * window is blank. That shipped for a whole task and was caught by eye.
 *
 * Comparing real pixels before and after is the only check that can see it.
 */
export async function paintsSomethingNew(
  page: Page,
  clip: { x: number; y: number; width: number; height: number },
  before: Buffer,
): Promise<boolean> {
  const after = await page.screenshot({ clip, style: NO_CURSOR });
  return !after.equals(before);
}

/**
 * Opens Settings and selects a section.
 *
 * ⛔ **The theme and the language moved in here on 2026-08-25**, and every spec
 * that used to click a footer control now comes through this. That is more
 * steps per test, and it is the honest number of steps: it is what a user does.
 *
 * ⚠ It drives the **button**, not the shortcut. `Mod+,` opens the same modal
 * and is tested in its own spec; using it here would make half the suite
 * silently depend on the shortcut registry still binding that chord.
 */
export async function openSettings(page: Page, section: string): Promise<void> {
  const modal = page.getByTestId('settings');
  if ((await modal.count()) === 0) {
    await page.getByTestId('panel-button-settings').click();
    await expect(modal).toBeVisible();
  }
  await page.getByTestId(`settings-tab-${section}`).click();
  await expect(page.getByTestId(`settings-panel-${section}`)).toBeVisible();
}

/**
 * Closes Settings and waits for the scrim to go.
 *
 * ⚠ **The scrim, not the dialog.** The scrim is what intercepts clicks and it
 * outlives the dialog by the length of the cut — a test that carried on as soon
 * as the dialog left would have its next click swallowed.
 */
export async function closeSettings(page: Page): Promise<void> {
  await page.getByTestId('settings-close').click();
  await expect(page.getByTestId('settings-scrim')).toHaveCount(0);
}

/**
 * Saves what was changed in Settings and closes it: OK. ⚠ Closing (the ✕, Escape, the scrim) is
 * Cancel since Settings' bar (2026-11-17): a change shown live goes back as it was.
 */
export async function saveSettings(page: Page): Promise<void> {
  await page.getByTestId('settings-ok').click();
  await expect(page.getByTestId('settings-scrim')).toHaveCount(0);
}

/**
 * Switches the interface language, through the only picker there is.
 *
 * ⚠ It leaves Settings **closed**, because that is the state every caller wants
 * to assert against. A locale sweep screenshotting a modal is a sweep of a
 * modal.
 */
export async function chooseLanguage(page: Page, locale: string): Promise<void> {
  await openSettings(page, 'language');
  await page.getByTestId('settings-language').selectOption(locale);
  await expect(page.locator('html')).toHaveAttribute('lang', locale);
  await saveSettings(page);
}

/**
 * Switches the theme, through the only control there is.
 *
 * ⛔ **A `<select>` with three explicit values now, not a three-state cycler.**
 * The old footer toggle had to be clicked up to three times to reach a known
 * state, and every caller carried a loop that pressed and re-read — with a
 * `poll` in it, because the attribute changes at the *midpoint* of the cut. A
 * named choice removes the loop and the race together.
 *
 * ⚠ `system` is the **absence** of `data-theme`, so it is asserted as an
 * absence. Waiting for `data-theme="system"` would time out on a correct build.
 */
export async function chooseTheme(page: Page, theme: 'system' | 'dark' | 'light'): Promise<void> {
  await openSettings(page, 'appearance');
  await page.getByTestId('settings-theme').selectOption(theme);
  const root = page.locator('html');
  if (theme === 'system') await expect(root).not.toHaveAttribute('data-theme', /.*/);
  else await expect(root).toHaveAttribute('data-theme', theme);
  await saveSettings(page);
}

/**
 * ⛔⛔ **EVERY URL THIS PAGE ASKS FOR, FROM BEFORE THE FIRST NAVIGATION.**
 *
 * ▶ This is the primitive behind the strongest claims this product makes — *"no
 * telemetry"*, *"no broker"*, *"no connection you did not ask for"* — and it was
 * written out by hand in three specs (`room_no_broker`, `updater_optin`,
 * `smoke`), which is three copies of the thing those claims rest on.
 *
 * ⚠ **Call it before `openApp`.** A dependency pulled in by a module's top level
 * lands before any listener attached inside a test body, so a recorder installed
 * after the navigation is a recorder that cannot see the requests that matter.
 */
export function recordRequests(page: Page): string[] {
  const asked: string[] = [];
  page.on('request', (request) => {
    asked.push(request.url());
  });
  page.on('websocket', (socket) => {
    asked.push(socket.url());
  });
  return asked;
}

/**
 * The recorded requests that left the page's own origin.
 *
 * ⛔ **An allowlist of one — this origin — rather than a denylist of hosts.**
 * The front end has no business contacting *anything* off its own origin, so the
 * strictest rule is also the correct one, and it catches a mirror, a CDN or a
 * shortener that no list of names would have.
 *
 * ⚠ `data:` URIs are not requests. Vite inlines small assets as one, and
 * counting them would make the assertion fail over a build detail.
 */
export function offOrigin(asked: readonly string[], origin: string | undefined): string[] {
  const here = origin ?? PREVIEW_ORIGIN;
  return asked.filter((url) => !url.startsWith(here) && !url.startsWith('data:'));
}
