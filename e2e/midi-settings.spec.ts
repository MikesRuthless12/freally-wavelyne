import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';

/**
 * ⛔⛔ **Settings ▸ MIDI in a real browser** — TASK-034.
 *
 * ▶ The section rendered *"nothing to set here yet"* because nothing in the
 * product ever opened a MIDI port. What a browser can prove is the page's
 * half: the panel renders, the port list is a named radio group a keyboard can
 * reach, and "no MIDI stack" is a sentence rather than an empty box.
 *
 * ⚠ **There is no backend here** — the same as every other spec that opens the
 * application — so there are no ports. Opening a port, hot-plug, the stuck-note
 * release and the recorded take are gated in Rust (`wavelyne_app::midiin`), and
 * a real keyboard is the owner's check in Live-To-Do.
 */

import { openApp } from './support';

async function openMidi(page: Page): Promise<void> {
  await openApp(page);
  await expect(page.getByTestId('panel-button-settings')).toBeVisible();
  await page.getByTestId('panel-button-settings').click();
  await expect(page.getByTestId('settings')).toBeVisible();
  await page.getByTestId('settings-tab-midi').click();
}

test.describe('Settings ▸ MIDI', () => {
  test('lists the inputs as a named radio group, with None chosen', async ({ page }) => {
    await openMidi(page);
    const group = page.getByRole('group', { name: 'MIDI input' });
    await expect(group).toBeVisible();
    await expect(group.getByRole('radio', { name: 'None' })).toBeChecked();
    // ⚠ No MIDI stack is a sentence, not a blank list that reads as broken.
    await expect(page.getByTestId('midi-no-ports')).toBeVisible();
    await expect(page.getByTestId('settings-pending')).toHaveCount(0);
  });

  test('is reachable and operable from the keyboard', async ({ page }) => {
    await openMidi(page);
    const none = page.getByRole('radio', { name: 'None' });
    await none.focus();
    await expect(none).toBeFocused();
    // ⚠ Space on a checked radio keeps it checked — the group never ends up
    // with nothing chosen.
    await page.keyboard.press('Space');
    await expect(none).toBeChecked();

    const refresh = page.getByTestId('midi-refresh');
    await refresh.focus();
    await expect(refresh).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(page.getByTestId('midi-ports')).toBeVisible();
  });
});
