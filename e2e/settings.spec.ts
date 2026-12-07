import { readFileSync } from 'node:fs';

import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';

/**
 * The Settings modal — FR-004, `prd.md` § 8.8, and TASK-024's shortcut table.
 *
 * The claims that need a real browser: the focus trap, `Esc`, the ten sections,
 * live apply, per-machine persistence, and **the shortcut list agreeing with
 * the handler** — which is the one that matters most, because a Settings page
 * that shows a binding the application does not have is worse than no page.
 */

import { NO_CURSOR, openApp, paintsSomethingNew } from './support';

async function open(page: Page): Promise<void> {
  await openApp(page);
  await expect(page.getByTestId('panel-button-settings')).toBeVisible();
  await page.getByTestId('panel-button-settings').click();
  await expect(page.getByTestId('settings')).toBeVisible();
}

test.describe('the Settings modal', () => {
  test('opens from the row, from the keyboard, and closes with Esc', async ({ page }) => {
    await openApp(page);
    await expect(page.getByTestId('panel-button-settings')).toBeVisible();

    // ⛔ `Mod+,` — the one shortcut every desktop application already agrees on.
    await page.keyboard.press('ControlOrMeta+Comma');
    await expect(page.getByTestId('settings')).toBeVisible();
    // ⛔ The button IS the state: it lights while the modal is open.
    await expect(page.getByTestId('panel-button-settings')).toHaveAttribute('aria-pressed', 'true');

    await page.keyboard.press('Escape');
    await expect(page.getByTestId('settings')).toHaveCount(0);
    await expect(page.getByTestId('panel-button-settings')).toHaveAttribute(
      'aria-pressed',
      'false',
    );
  });

  test('closes on a click outside, and not on a click inside', async ({ page }) => {
    await open(page);
    // Inside first — a modal that closes when you click its own heading is
    // unusable, and it is the easy half of this to get wrong.
    await page.getByTestId('settings').click({ position: { x: 20, y: 20 } });
    await expect(page.getByTestId('settings')).toBeVisible();

    await page.getByTestId('settings-scrim').click({ position: { x: 5, y: 5 } });
    await expect(page.getByTestId('settings')).toHaveCount(0);
  });

  test('is actually drawn on screen once the cut has settled', async ({ page }) => {
    // ⛔ See `paintsSomethingNew`. The modal appears through a mask, and a
    // masked-out element is invisible **and still clickable** — so every other
    // test in this file passed while the dialog was blank. Only pixels can tell.
    await openApp(page);
    const clip = { x: 420, y: 200, width: 400, height: 300 };
    const closed = await page.screenshot({ clip, style: NO_CURSOR });

    await page.getByTestId('panel-button-settings').click();
    await expect(page.getByTestId('settings')).toBeVisible();
    // Long enough for the cut to finish and settle at its final mask position.
    await page.waitForTimeout(700);

    expect(
      await paintsSomethingNew(page, clip, closed),
      'the modal is open, clickable, and drawing nothing',
    ).toBe(true);
  });

  test('offers all ten sections from § 8.8', async ({ page }) => {
    await open(page);
    for (const id of [
      'audio',
      'midi',
      'plugins',
      'recording',
      'appearance',
      'language',
      'collaboration',
      'shortcuts',
      'credits',
      'about',
    ]) {
      await expect(page.getByTestId(`settings-tab-${id}`)).toBeVisible();
    }
  });

  test('⛔ Settings ▸ MIDI is a real panel now, with a port list', async ({ page }) => {
    // ⛔⛔ **This test used to assert the MIDI section was PENDING** — "nothing
    // to set here yet" — because nothing in the product ever opened a MIDI
    // port. TASK-034 gave it a subsystem, so the placeholder and its component
    // are gone, and this asserts what replaced them.
    //
    // ⚠ **Repointed rather than deleted**, twice now: it first pointed at
    // `audio` until TASK-097B. The rule it carried — never draw controls that
    // change nothing — is now kept by the MIDI panel itself, which opens the
    // port it lists.
    await open(page);
    await page.getByTestId('settings-tab-midi').click();
    await expect(page.getByTestId('settings-pending')).toHaveCount(0);
    // ⚠ A browser has no MIDI stack, so the list is "None" and the no-ports
    // sentence — what this asserts is that the panel RENDERS.
    await expect(page.getByTestId('midi-ports')).toBeVisible();
    await expect(page.getByTestId('midi-port-none')).toBeChecked();
  });

  test('⛔ Settings ▸ Audio is a real panel now, and names what was granted', async ({ page }) => {
    // ⛔⛔ **The other half of the test above, and the reason it moved.** For
    // eight phases this tab drew an empty body while `device::enumerate`,
    // `device::resolve` and `negotiate` sat in the engine with no caller
    // anywhere — the ninth instance of this project's signature defect.
    await open(page);
    await page.getByTestId('settings-tab-audio').click();
    await expect(page.getByTestId('settings-pending')).toHaveCount(0);
    // ⚠ **The pickers, not the values.** A browser has no audio device, so the
    // list is empty and the granted line is absent — what this asserts is that
    // the panel RENDERS, which is what was missing.
    await expect(page.getByTestId('audio-device')).toBeVisible();
    await expect(page.getByTestId('audio-mode')).toBeVisible();
  });

  test('traps focus, and gives it back on close', async ({ page }) => {
    await open(page);
    const inside = () =>
      page.evaluate(() => document.getElementById('root')?.contains(document.activeElement));

    // ⛔ Tab all the way round. A modal a keyboard user can tab out of is a
    // modal they cannot get back into.
    for (let press = 0; press < 40; press += 1) {
      await page.keyboard.press('Tab');
      const contained = await page.evaluate(() => {
        const dialog = document.querySelector('[data-testid="settings"]');
        return dialog?.contains(document.activeElement) ?? false;
      });
      expect(contained, `focus escaped the dialog after ${press + 1} presses`).toBe(true);
    }

    await page.keyboard.press('Escape');
    expect(await inside()).toBe(true);
  });

  test('applies the theme live and remembers it', async ({ page }) => {
    await open(page);
    await page.getByTestId('settings-tab-appearance').click();
    await page.getByTestId('settings-theme').selectOption('dark');
    // ⛔ Live. There is no Apply button, because a settings dialog with one is a
    // dialog that can be wrong about what is in effect.
    await expect.poll(() => page.locator('html').getAttribute('data-theme')).toBe('dark');

    await page.reload();
    await expect.poll(() => page.locator('html').getAttribute('data-theme')).toBe('dark');
  });

  test('changes the language, and remembers that too', async ({ page }) => {
    await open(page);
    await page.getByTestId('settings-tab-language').click();

    const options = page.getByTestId('settings-language').locator('option');
    await expect(options).toHaveCount(18);
    // ⛔ Charter rule 6: English first, the other 17 alphabetically.
    const values = await options.evaluateAll((nodes) =>
      nodes.map((node) => (node as HTMLOptionElement).value),
    );
    expect(values[0]).toBe('en');
    expect(values.slice(1)).toEqual([...values.slice(1)].sort((a, b) => a.localeCompare(b)));

    await page.getByTestId('settings-language').selectOption('ja');
    await expect(page.locator('html')).toHaveAttribute('lang', 'ja');

    await page.reload();
    // ⛔ The stored choice beats the machine's language. Somebody who went
    // looking for this control meant it.
    await expect(page.locator('html')).toHaveAttribute('lang', 'ja');
  });

  test('lists the shortcuts the handler actually uses, and remapping moves both', async ({
    page,
  }) => {
    await open(page);
    await page.getByTestId('settings-tab-shortcuts').click();

    const row = page.getByTestId('shortcut-panel.mixer');
    // ⚠ **Mixer is Ctrl+4, and the numbering has moved twice.** It is
    // positional: `generators` left with the feature (TASK-099) and the Pattern
    // Rack was added second (OWNER-B3). Explorer 1, Patterns 2, Editor 3,
    // Mixer 4, Room 5.
    await expect(row).toHaveText(/4/);

    // Remap the mixer to Mod+8…
    await row.click();
    await expect(row).toHaveAttribute('data-capturing', 'true');
    await page.keyboard.press('ControlOrMeta+8');
    await expect(row).toHaveText(/8/);

    await page.keyboard.press('Escape');
    await expect(page.getByTestId('settings')).toHaveCount(0);

    // ⛔ …and the handler moves with it. This is the whole point of one table:
    // the list and the dispatcher cannot disagree.
    await page.keyboard.press('ControlOrMeta+8');
    await expect(page.getByTestId('panel-button-mixer')).toHaveAttribute('aria-pressed', 'false');

    // ⛔ **Turn it back on with the new chord first.** Asserting `false` again
    // straight after `Mod+4` proved nothing: it was already `false`, and
    // `toHaveAttribute` resolves on its first poll — before the keystroke could
    // reach React. The assertion passed whether or not the old binding was
    // released, which is the one thing it exists to check.
    await page.keyboard.press('ControlOrMeta+8');
    await expect(page.getByTestId('panel-button-mixer')).toHaveAttribute('aria-pressed', 'true');

    // Now the old chord, against a state it would visibly change.
    await page.keyboard.press('ControlOrMeta+4');
    await expect(page.getByTestId('panel-button-mixer')).toHaveAttribute('aria-pressed', 'true');
  });

  test('refuses a chord another action already owns, and says which', async ({ page }) => {
    // ⛔ `actionFor` returns the FIRST match, so two actions on one chord makes
    // the second silently unreachable. The user meets that as "this key does the
    // wrong thing sometimes", with nothing anywhere saying why.
    await open(page);
    await page.getByTestId('settings-tab-shortcuts').click();

    const mixer = page.getByTestId('shortcut-panel.mixer');
    await mixer.click();
    await page.keyboard.press('ControlOrMeta+1');

    await expect(page.getByTestId('shortcut-conflict')).toBeVisible();
    // It names the action that owns it rather than saying "that is taken".
    await expect(page.getByTestId('shortcut-conflict')).toContainText(/Explorer/i);

    // ⚠ The row stays in capture after a refusal — the user's next press is
    // almost always another attempt, and dropping out would make them click the
    // row again every time. `Esc` leaves it.
    await expect(mixer).toHaveAttribute('data-capturing', 'true');
    await page.keyboard.press('Escape');
    // …and nothing changed.
    await expect(mixer).toHaveText(/4/);
  });

  test('puts a remapped shortcut back', async ({ page }) => {
    await open(page);
    await page.getByTestId('settings-tab-shortcuts').click();

    const reset = page.getByTestId('shortcut-reset-panel.room');
    // ⚠ Disabled rather than hidden, so the row does not jump under the pointer.
    await expect(reset).toBeDisabled();

    await page.getByTestId('shortcut-panel.room').click();
    await page.keyboard.press('ControlOrMeta+9');
    await expect(reset).toBeEnabled();

    await reset.click();
    await expect(page.getByTestId('shortcut-panel.room')).toHaveText(/5/);
    await expect(reset).toBeDisabled();
  });

  test('shows the generated credits rather than a hand-written list', async ({ page }) => {
    await open(page);
    await page.getByTestId('settings-tab-credits').click();
    // ⛔ § F-30: the evidence behind "100 % free forever". It is generated from
    // the real dependency graph, so the count is a real number.
    await expect(page.getByTestId('credits-count')).toBeVisible();
    await expect(page.getByTestId('credits-list').locator('li').first()).toBeVisible();

    // ⛔⛔ **THE HEADLINE COUNTS WHAT SHIPS.** It said "926 components" while 360
    // of them were Babel, ESLint and Playwright — tooling that is not in the
    // installed application at all. The expected number is computed here from
    // the same file the page reads, so this asserts the *rendering*, not a
    // constant somebody typed twice.
    // ⚠ `import.meta.url`, not `__dirname` — the spec runs as an ES module.
    const generated = JSON.parse(
      readFileSync(new URL('../src/assets/credits.generated.json', import.meta.url), 'utf8'),
    ) as { entries: Array<{ name: string; dev?: boolean }> };
    const shipped = generated.entries.filter((entry) => entry.dev !== true).length;
    const buildOnly = generated.entries.length - shipped;
    expect(buildOnly).toBeGreaterThan(0); // otherwise the next line proves nothing
    await expect(page.getByTestId('credits-count')).toContainText(String(shipped));
    await expect(page.getByTestId('credits-build-only')).toContainText(String(buildOnly));

    // ⛔ § F-30's six categories are visible AS categories. Three of them — the
    // plug-in SDK, the codecs, the icon set — were in the list without a reader
    // being able to tell, which is the same as their not being there.
    for (const kind of ['sdk', 'codec', 'crate', 'iconset', 'npm', 'asset']) {
      await expect(page.getByTestId(`credits-group-${kind}`)).toBeVisible();
    }

    // ⛔ The author, which § F-30 asks for and the panel never rendered. The SDK
    // row is the one that matters: `docs/legal/vst3-sdk.md` § 5 claims this file
    // discharges the notice, and until TASK-122 the holder was named nowhere in
    // it.
    await expect(
      page
        .getByTestId('credits-group-sdk')
        .locator('li', { hasText: 'VST 3 Plug-In SDK' })
        .locator('.wavelyne-credit-authors'),
    ).toHaveText('Steinberg Media Technologies GmbH');
  });

  test('tells the truth in About', async ({ page }) => {
    await open(page);
    await page.getByTestId('settings-tab-about').click();
    // ⛔ Charter rules 3 and 5, said out loud where a user would look.
    await expect(page.getByTestId('about-no-downloads')).toContainText('1.0.0');
    await expect(page.getByTestId('about-privacy')).toBeVisible();
    // ⚠ "no backend" is a real state in a browser and it is rendered as one.
    await expect(page.getByTestId('about-version')).toBeVisible();
  });
});
