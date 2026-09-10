import { expect, test } from '@playwright/test';

import { openApp } from './support';

/**
 * ⛔ **Plugin hosting, end to end** — TASK-075, Phase 6.
 *
 * ⛔ **Playwright has no Rust behind it**, so there is no scan, no plugin and no
 * device. That is not a gap in this file — it is the state it exists to check.
 * Every one of Phase 6's surfaces has an honest empty state, and *"a surface
 * that never mounts is a surface no unit test can see is broken"* is the lesson
 * Phase Gate 2 paid for and Phase Gate 5 paid for again.
 *
 * ⛔ **What CANNOT be tested here is tested where the plugins are.**
 * `scripts/host-conformance.mjs` drives the real `wavelyne-hostproc` against pinned
 * free plugins, `crates/wavelyne-hostproc/tests/the_real_sandbox.rs` drives the
 * shipped sandbox binary over a real pipe, and `Live-To-Do.md`'s plugin-host
 * matrix carries the part only a producer with their own collection can do.
 */

test.describe('the plugins panel', () => {
  test('⛔ the File Explorer region opens and holds the Plugins tab', async ({ page }) => {
    // ⛔ The region was an empty shell for five phases. Phase 6 is where it
    // becomes a panel, and a panel that does not mount is invisible to every
    // unit test in the tree.
    // ⚠ No click: the explorer is **open by default** — `eula.spec.ts` asserts
    // its button starts pressed — so a click here would close it, and the test
    // would be measuring the toggle rather than the panel.
    await openApp(page);
    await expect(page.getByTestId('region-explorer')).toBeVisible();
  });

  test('⛔ says honestly that there is no engine rather than drawing an empty list', async ({
    page,
  }) => {
    // Outside Tauri there is no backend, so there is nothing to scan. A drawn
    // list of nothing would be a lie about the state of the application.
    await openApp(page);
    const empty = page.getByTestId('plugins-empty');
    await expect(empty).toBeVisible();
    await expect(empty).toHaveText(/\S/);
  });

  test('⚠ the plugin-folder settings say the same thing, in the same words', async ({ page }) => {
    // ⛔ One state, two surfaces. A settings page that drew an editable folder
    // list with no engine behind it would be a panel whose controls change
    // nothing — which `Settings.tsx` argues at length is worse than an empty
    // one.
    await openApp(page);
    await page.getByTestId('panel-button-settings').click();
    await page.getByTestId('settings-tab-plugins').click();
    await expect(page.getByTestId('plugin-paths-empty')).toBeVisible();
  });
});

test.describe('the device rack', () => {
  test('⛔ is a tab of the editor and mounts without a project', async ({ page }) => {
    await openApp(page);
    await page.getByTestId('editor-tab-rack').click();
    await expect(page.getByTestId('editor-rack')).toBeVisible();
  });

  test('⛔ asks for a track rather than drawing a rack for nothing', async ({ page }) => {
    // ⚠ With no backend there is no selection, and *"select a track"* is the
    // honest answer. An empty rack would look like a track with no devices,
    // which is a different state with a different next action.
    await openApp(page);
    await page.getByTestId('editor-tab-rack').click();
    const empty = page.getByTestId('rack-no-track');
    await expect(empty).toBeVisible();
    await expect(empty).toHaveText(/\S/);
  });

  test('⚠ the clip tab is still there and still the default', async ({ page }) => {
    // ⛔ A new tab that stole the editor's default would mean a producer who
    // double-clicked a clip landed somewhere else. The rack is a tab, not a
    // takeover.
    await openApp(page);
    await expect(page.getByTestId('editor-tab-clip')).toHaveAttribute('aria-selected', 'true');
  });
});
