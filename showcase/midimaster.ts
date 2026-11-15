import { type Page, expect } from '@playwright/test';

import type { Director } from './director';

/**
 * ⛔ **Freally MIDI Master, inside Wavelyne** (the promo of a beat to a
 * song): its window is its own — a native window of the plugin sandbox, drawn
 * by MIDI Master's web view and reached on its own debugger (`openPlugin`) —
 * so these are MIDI Master's controls, by the names MIDI Master's interface
 * gives them (its own `showcase/director.ts` and `steps.ts`, 2026-10-12).
 *
 * ⚠ A scratch profile means MIDI Master's own first run too (its store is the
 * scratch `APPDATA`'s): taken off camera, with the take paused.
 */

/** Its bundled id, as Wavelyne's Explorer lists it (`bundled-plugins.lock`). */
export const MIDI_MASTER = 'com.mikeweaver.freally-midi-master';

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * MIDI Master's first launch, answered: its licence read to the end and
 * agreed, its shelf named, its collaboration card skipped (everything off).
 * ⚠ Agree is disabled until the agreement is scrolled to its end, as a reader
 * would have to; this is the scratch profile's agreement, never the owner's.
 */
export async function pastFirstRun(page: Page): Promise<void> {
  const studio = page.getByRole('tablist', { name: /generator/i });
  const agreement = page.getByRole('dialog', { name: /before you start/i });
  const shelf = page.getByRole('dialog', { name: /what should your shelf be called/i });
  const deadline = Date.now() + 90_000;
  while (Date.now() < deadline) {
    if (await studio.isVisible().catch(() => false)) {
      const skip = page.getByRole('button', { name: 'Skip setup and leave everything off' });
      await skip.waitFor({ state: 'visible', timeout: 6_000 }).catch(() => {});
      if (await skip.isVisible().catch(() => false)) await skip.click();
      await expect(page.getByRole('combobox', { name: /roster/i })).toBeEnabled({
        timeout: 60_000,
      });
      return;
    }
    if (await agreement.isVisible().catch(() => false)) {
      await agreement.locator('.eula__text').evaluate((el) => {
        el.scrollTop = el.scrollHeight;
        el.dispatchEvent(new Event('scroll'));
      });
      const agree = agreement.getByRole('button', { name: 'Agree', exact: true });
      await expect(agree).toBeEnabled({ timeout: 10_000 });
      await agree.click();
      await agreement.waitFor({ state: 'hidden', timeout: 15_000 });
      continue;
    }
    if (await shelf.isVisible().catch(() => false)) {
      await shelf.getByRole('textbox').fill('Freally');
      await shelf.getByRole('button', { name: /use this name|continue/i }).click();
      await shelf.waitFor({ state: 'hidden', timeout: 15_000 });
      continue;
    }
    await sleep(500);
  }
  throw new Error("Freally MIDI Master's window never reached its studio within 90 s");
}

/** An artist found the way a producer finds one: typed into the roster, the row picked. */
export async function pickArtist(
  page: Page,
  hand: Director,
  query: string,
  name: RegExp,
): Promise<void> {
  const roster = page.getByRole('combobox', { name: /roster/i });
  await hand.click(roster);
  await hand.type(query);
  await hand.hold(450);
  await hand.click(page.locator('.combo__menu').getByRole('option', { name }).first());
  await hand.hold(600);
}

/** Generate all: every part at once, waited out. */
export async function generateAll(page: Page, hand: Director): Promise<void> {
  const all = page.getByRole('button', { name: 'Generate all', exact: true });
  await hand.click(all);
  await expect(all).toBeEnabled({ timeout: 30_000 });
}
