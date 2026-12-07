import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { DENYLIST, hitsIn, matchersOf } from './check-clean-room.mjs';
import { ROOT } from './lib/files.mjs';
import { denylistAbsent } from './lib/private-docs.mjs';
import { takeName, tourFiles } from './showcase.mjs';

/**
 * ⛔ **The tours, read as text** (TASK-679B): every caption in Wavelyne's own
 * words, and every take named and marked the way `npm run promo` reads it. The
 * tours themselves need the release window, so this is what a test can hold
 * without one.
 */

const DIR = join(ROOT, 'showcase');
const names = readdirSync(DIR);
const source = (name) => readFileSync(join(DIR, name), 'utf8');

/** Every quoted string in a file: what a caption, a card or a sub-line says. */
function strings(text) {
  return [...text.matchAll(/'((?:[^'\\\n]|\\.)*)'/g)].map((m) => m[1]);
}

// ⚠ The clean-room list is private (`lib/private-docs.mjs`): where it is absent (GitHub's runners,
// a fresh clone) this check is skipped, as `check-clean-room.test.mjs`'s is; the owner's PC runs it.
const LIST_ABSENT = denylistAbsent() !== undefined;

describe('the tours', () => {
  it.skipIf(LIST_ABSENT)(
    '⛔ say nothing in another product’s words (the clean-room list, as prose)',
    () => {
      const matchers = matchersOf(JSON.parse(readFileSync(DENYLIST, 'utf8')).marks);
      const hits = names
        .filter((name) => name.endsWith('.ts'))
        .flatMap((name) =>
          strings(source(name)).flatMap((text) => hitsIn(matchers, 'prose', name, text)),
        );
      expect(hits).toEqual([]);
    },
  );

  it('⛔ give each promo story both its marks and a take of its own name', () => {
    const promos = tourFiles(names, ['promo-']);
    expect(promos).toEqual([
      'promo-devices.tour.ts',
      'promo-song.tour.ts',
      'promo-wavetable.tour.ts',
    ]);
    for (const tour of promos) {
      const text = source(tour);
      expect(text, tour).toContain("camera.mark('drop')");
      expect(text, tour).toContain("camera.mark('end')");
      expect(text, tour).toContain(`camera.cut('${takeName(tour)}')`);
      // the drop comes before the end card
      expect(text.indexOf("camera.mark('drop')"), tour).toBeLessThan(
        text.indexOf("camera.mark('end')"),
      );
    }
  });

  it('name every feature video after its file, and leave the promos out of the default run', () => {
    const features = tourFiles(names, []);
    expect(features.length).toBeGreaterThan(0);
    expect(features.some((tour) => tour.startsWith('promo-'))).toBe(false);
    for (const tour of features) {
      const text = source(tour);
      const said = /name: '([^']+)'/.exec(text)?.[1] ?? /camera\.cut\('([^']+)'\)/.exec(text)?.[1];
      expect(said, tour).toBe(takeName(tour));
    }
  });
});

describe('which tours run', () => {
  it('runs the words given, promos included, and all but the promos for none', () => {
    const all = ['a.tour.ts', 'promo-x.tour.ts', 'steps.ts', 'face-eq.tour.ts'];
    expect(tourFiles(all, [])).toEqual(['a.tour.ts', 'face-eq.tour.ts']);
    expect(tourFiles(all, ['promo-'])).toEqual(['promo-x.tour.ts']);
    expect(tourFiles(all, ['eq', 'promo'])).toEqual(['face-eq.tour.ts', 'promo-x.tour.ts']);
    expect(tourFiles(all, ['nothing'])).toEqual([]);
  });
});
