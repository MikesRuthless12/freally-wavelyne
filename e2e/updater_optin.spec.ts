import { expect, test } from '@playwright/test';

/**
 * ⛔⛔ **WAVELYNE DOES NOT CHECK FOR UPDATES UNLESS IT WAS ASKED TO — TASK-128,
 * § F-32.**
 *
 * ▶ § F-32: *"`updater_optin.spec.ts` — no network call occurs with the toggle
 * off and no button pressed. ⛔ Assert this at the socket level, not by reading
 * the code."*
 *
 * ## ⚠ What this harness can answer, and what it cannot — said plainly
 *
 * ⛔ **Playwright drives the BUILT front end with no Tauri backend**, so the
 * request the updater makes is not made *here* even when it is permitted: it is
 * made by `reqwest`, inside Rust, and no browser-side recorder can see a socket
 * a different process opens. A test that claimed otherwise would be the green
 * over a broken product this project has already shipped four times.
 *
 * ⚠ **So the two halves are split, on purpose, and both are real:**
 *
 * | Claim | Where it is actually proved |
 * |---|---|
 * | ⛔ Rust refuses a launch check with the flag off | `wavelyne_app::update::may_check` — eight document shapes, including a hand-edited `"yes"` and the key moved into a nested section |
 * | ⛔ The socket is never opened from the page | **here**, at the socket level: every request and every websocket this page makes is recorded from before the first navigation |
 * | ⛔ Only one endpoint exists, and it is HTTPS | `updater_signature.rs`, against `tauri.conf.json` itself |
 * | ⛔ No HTTP client is reachable from any other crate | `scripts/check-denylist.mjs`, as a dependency-graph question |
 *
 * ⛔ **The thing this file uniquely catches** is somebody "simplifying" the
 * front end into fetching `latest.json` itself — a `fetch` in `state/updates.ts`
 * would pass every Rust test in the table above, be invisible to
 * `check-denylist.mjs` (which walks the *Rust* graph), and be a silent outbound
 * connection on every launch. It would fail here, immediately.
 */

import { offOrigin, openApp, openSettings, recordRequests, seedPreferences } from './support';

test.describe('the updater is opt-in', () => {
  test('⛔ a launch with the toggle off asks nobody for anything', async ({ page, baseURL }) => {
    const asked = recordRequests(page);

    // ⚠ Nothing seeded. `DEFAULTS.updateCheckAtLaunch` is `false`, and this is
    // the state a fresh install is in — the one almost every producer stays in.
    await openApp(page);

    // ⚠ `main.tsx` calls `checkAtLaunch()` on every launch. That call is
    // *supposed* to happen; what must not happen is a request coming out of it.
    const strayed = offOrigin(asked, baseURL);
    expect(
      strayed,
      '⛔⛔ THE PAGE CONTACTED SOMETHING AT LAUNCH. Charter rule 3 has exactly ' +
        'one exception and it is opt-in; this launch opted in to nothing.',
    ).toEqual([]);
  });

  test('⛔ even with the opt-in ON, the PAGE makes no request of its own', async ({
    page,
    baseURL,
  }) => {
    // ⛔⛔ **THE HALF THAT IS EASY TO GET WRONG.** With the flag on, a check is
    // permitted — and it must still be **Rust** that makes it. A `fetch` in the
    // front end would satisfy every other gate in this feature and would be an
    // outbound connection nothing in the Rust graph could see.
    await seedPreferences(page, { updateCheckAtLaunch: true });
    const asked = recordRequests(page);

    await openApp(page);

    const strayed = offOrigin(asked, baseURL);
    expect(
      strayed,
      '⛔⛔ THE PAGE ITSELF FETCHED SOMETHING. The updater is Rust-side by ' +
        'design; a request from here is outside everything that bounds it.',
    ).toEqual([]);
  });

  test('⛔ pressing Check for updates does not make the PAGE reach out', async ({
    page,
    baseURL,
  }) => {
    const asked = recordRequests(page);
    await openApp(page);
    await openSettings(page, 'updates');

    // ⚠ The button is disabled with no backend, which is itself the honest
    // state — so this asserts the disclosure is drawn and nothing was asked.
    await expect(page.getByTestId('updates-privacy')).toBeVisible();
    await expect(page.getByTestId('updates-check')).toBeDisabled();
    await expect(page.getByTestId('updates-no-backend')).toBeVisible();

    const strayed = offOrigin(asked, baseURL);
    expect(strayed, '⛔ opening Settings → Updates contacted something').toEqual([]);
  });

  test('⛔ the opt-in is drawn OFF and the last-checked time says never', async ({ page }) => {
    await openApp(page);
    await openSettings(page, 'updates');

    // ⛔ Off by default, on screen. A default that is only in a constant is a
    // default nobody can check.
    await expect(page.getByTestId('updates-at-launch')).not.toBeChecked();
    // ⚠ "Never" rather than a blank or a spinner — a fresh install genuinely
    // has never contacted anything, and that is the claim this line carries.
    await expect(page.getByTestId('updates-last-checked')).toHaveText(/never|jamais|nunca/i);
  });

  test('⛔ the panel opens saying nothing at all after an untouched launch', async ({ page }) => {
    // ⛔⛔ **WHAT THIS PROVES, AND WHAT IT DOES NOT — READ BEFORE TRUSTING IT.**
    //
    // ▶ It proves the *whole page*, end to end and through the real store, puts
    // no result on screen for a producer who has opted into nothing and pressed
    // nothing. That is a real requirement: `updates.ts` used to set a `refused`
    // phase here, and the panel drew "Nothing was contacted." as a live status
    // under a hint already reading "Off." — this is the case that catches it
    // coming back.
    //
    // ⛔ **It does NOT prove `Refused` and `UpToDate` are told apart, and its
    // comment used to claim exactly that.** Playwright runs with no Tauri
    // backend, so `check()` returns at `value === undefined` and never reaches
    // the branch that discriminates them: folding the two answers together in
    // `updates.ts` left this test green. ⚠ The discrimination is asserted in
    // `src/state/updates.test.ts`, where the backend can be made to answer, by
    // comparing the two runs against each other.
    await openApp(page);
    await openSettings(page, 'updates');

    await expect(page.getByTestId('updates-current')).toHaveCount(0);
    await expect(page.getByTestId('updates-offer')).toHaveCount(0);
    await expect(page.getByTestId('updates-failed')).toHaveCount(0);

    // ⛔ And the button is there to press, so "nothing on screen" is a quiet
    // panel rather than a panel that failed to render.
    await expect(page.getByTestId('updates-check')).toBeVisible();
  });
});
