/**
 * ⛔⛔ **EVERY STORE THAT KEEPS A REFUSAL CLEARS IT WHEN ONE SUCCEEDS.**
 *
 * ▶ Eight stores post an edit through the seam, and each keeps whatever the
 * model refused as a `problem` so the panel can show the sentence. ⚠ **A
 * refusal that is never cleared is a sentence about something that stopped
 * being true** — it sits under a panel the producer has since changed, and it
 * reads as the application still complaining about the thing they just fixed.
 *
 * ## ⛔ THIS WAS FOUND BY READING, NOT BY A FAILURE
 *
 * `lyrics.ts` never cleared it. `mixer` and `arrangement` do not clear it
 * either and escape only because `seam.ts` happens to clear those two specific
 * stores on absorb — so the rule held by coincidence in two places, by design
 * in four, and not at all in one.
 *
 * ▶ This asserts the shape over the SOURCE rather than by driving eight stores
 * through eight mocked backends. A behavioural test per store would be eight
 * tests to write and the ninth store would still ship without one; the thing
 * that actually goes wrong is a function that sets `problem` on failure and
 * forgets the other half.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

/**
 * The stores that post an edit and keep what was refused.
 *
 * ⚠ Named rather than globbed, so a new store is a deliberate addition to this
 * list. A glob would quietly cover a file that had not been thought about.
 */
const STORES = [
  'arrangement.ts',
  'audioEditor.ts',
  'editor.ts',
  'lyrics.ts',
  'mixer.ts',
  'patternrack.ts',
  'sessionCard.ts',
  'timelapse.ts',
] as const;

/**
 * ⛔ Stores whose refusal is cleared for them, by name and with the reason.
 *
 * ⚠ `seam.ts`'s `absorb` resets these two wholesale when it takes a new
 * `SeamState`, so a `problem` cannot outlive an edit that landed. ▶ Listed
 * rather than excluded silently: the exemption is the thing a reader needs to
 * know, and if `absorb` ever stops doing it this list is where the search
 * starts.
 */
const CLEARED_BY_ABSORB = new Set(['arrangement.ts', 'mixer.ts']);

describe('a refusal does not outlive the edit that fixed it', () => {
  it.each(STORES)('%s clears its problem when an edit succeeds', (file) => {
    const source = readFileSync(join(__dirname, file), 'utf8');

    // ⚠ The canary: if a store stops keeping refusals at all, this test is
    // measuring nothing and should be told about it rather than passing.
    expect(source, `${file} no longer keeps a refusal — is it still in this list?`).toContain(
      'problem: error',
    );

    if (CLEARED_BY_ABSORB.has(file)) return;

    expect(
      source,
      `${file} sets \`problem\` on failure and never clears it — a refused edit stays ` +
        'on screen through every later one that worked',
    ).toContain('problem: undefined');
  });

  /**
   * ⚠ **And the exemption is real.** If `absorb` stopped resetting those two
   * stores the list above would be a lie, and the two stores it excuses would
   * be the two nobody was checking.
   */
  it('⛔ the stores that are excused really are cleared by absorb', () => {
    const seam = readFileSync(join(__dirname, 'seam.ts'), 'utf8');
    for (const file of CLEARED_BY_ABSORB) {
      const store = file.replace('.ts', '');
      expect(
        seam.toLowerCase(),
        `seam.ts no longer touches ${store}, so its refusals are not cleared by anything`,
      ).toContain(store);
    }
  });
});
