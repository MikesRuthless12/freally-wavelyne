/**
 * ⛔⛔ **THE CLEAN-ROOM GATE — TASK-603's Verify, its text half.** A planted
 * `1176` UI string and a planted `Supermassive` mode name each fail; the three
 * match kinds reach only their own scopes; a nominative use is excused only at
 * its own key and sentence. The registry's labels and the factory presets'
 * names (a planted `Pro-Q` one among them) are the Rust half's
 * (`crates/wavelyne-dsp/tests/the_clean_room.rs`).
 */

import { existsSync, readFileSync } from 'node:fs';

import { describe, expect, it } from 'vitest';

import {
  DENYLIST,
  excusesOf,
  hitsIn,
  matchersOf,
  stringsOf,
  textOfHtml,
} from './check-clean-room.mjs';

/**
 * ⛔ The list is private (`lib/private-docs.mjs`): the tests that read it run where it is, the
 * owner's PC, and are reported skipped anywhere else, never passed.
 */
const PRESENT = DENYLIST !== undefined && existsSync(DENYLIST);
const LIST = PRESENT ? JSON.parse(readFileSync(DENYLIST, 'utf8')) : { marks: [], nominative: [] };
const matchers = matchersOf(LIST.marks);
const marksIn = (scope, text) => hitsIn(matchers, scope, 'planted', text).map((hit) => hit.mark);

describe.skipIf(!PRESENT)('check-clean-room, over the private list', () => {
  it('fails a planted 1176 UI string, in any language around it', () => {
    expect(marksIn('prose', 'Ein schneller FET-Kompressor wie der 1176.')).toEqual(['1176']);
    expect(marksIn('prose', '像 1176 那样的压缩')).toEqual(['1176']);
    // ⚠ A number that merely contains it is not it.
    expect(marksIn('prose', 'about 11760 samples')).toEqual([]);
  });

  it('fails a planted Supermassive mode name, as a label and as prose', () => {
    expect(marksIn('label', 'Supermassive')).toEqual(['Supermassive']);
    expect(marksIn('prose', 'Choose the supermassive mode')).toEqual(['Supermassive']);
  });

  it('reaches each scope only as its match kind says', () => {
    // `names`: an ordinary word another control wears is fine as a label, never as a name.
    expect(marksIn('label', 'Bandwidth')).toEqual([]);
    expect(marksIn('name', 'Wide Bandwidth')).toEqual(['Bandwidth']);
    // `labels`: its own case, so prose about a programming API is not a console's name.
    expect(marksIn('prose', 'the plugin API')).toEqual([]);
    expect(marksIn('label', 'API Drive')).toEqual(['API']);
    // A note name is only a mark as a whole name's word.
    expect(marksIn('label', 'Root C4')).toEqual([]);
    expect(marksIn('name', 'C4 Glue')).toEqual(['C4']);
    // German nouns are capitalised: "Kontakt" is contact, unless it names something.
    expect(marksIn('prose', 'wie lange er Kontakt hält')).toEqual([]);
  });

  it('matches a hyphenated or spaced mark whole, across line breaks, and never inside a word', () => {
    expect(marksIn('prose', 'a pro-q style curve')).toEqual(['Pro-Q']);
    expect(marksIn('prose', 'not In The\nMix at all')).toEqual([]);
    expect(marksIn('name', 'In The\nMix')).toEqual(['In The Mix']);
    expect(marksIn('prose', 'Moogish')).toEqual([]);
  });

  it('excuses a nominative use only at its own key and sentence', () => {
    const excuse = excusesOf(LIST.nominative);
    expect(excuse.atKey('Toontrack', 'changelog.72e1521ec764')).toBe(true);
    expect(excuse.atKey('Toontrack', 'changelog.000000000000')).toBe(false);
    expect(excuse.atKey('Pro-Q', 'changelog.72e1521ec764')).toBe(false);
    const page = excuse.page(
      "x drums imported from another kit's layout (Toontrack, Addictive Drums, Superior and others) y; a Toontrack preset",
    );
    expect(hitsIn(matchers, 'prose', 'page', page).map((hit) => hit.mark)).toEqual(['Toontrack']);
    expect(() => excusesOf([{ marks: ['X'], why: 'because' }])).toThrow(/says why/);
  });

  it('lets every mark through its scope’s screen, in every scope it reaches', () => {
    for (const m of matchers) {
      for (const scope of m.reach) expect(marksIn(scope, `a ${m.mark} b`)).toContain(m.mark);
    }
  });
});

describe('check-clean-room, its readers', () => {
  it('reads catalogues and pages as they are written', () => {
    expect(stringsOf({ a: { b: 'one', c: ['two'] } })).toEqual([
      ['a.b', 'one'],
      ['a.c[0]', 'two'],
    ]);
    expect(textOfHtml('<p>A <b>bold</b>&nbsp;move<script>Pro-Q</script></p>').trim()).toBe(
      'A bold move',
    );
  });

  it('refuses a match kind it does not know', () => {
    expect(() => matchersOf([{ mark: 'X', match: 'everywhere' }])).toThrow(/match "everywhere"/);
  });
});
