/**
 * ⛔⛔ **THE SPLASH HONOURS THE PRODUCER'S OWN REDUCE, NOT ONLY THE SYSTEM'S.**
 *
 * ▶ The splash is its own window and its own bundle, and it never loaded the
 * preferences — so Settings ▸ Appearance ▸ Reduced motion ▸ *Reduce*, which
 * promises that *either* switch stops every animation, still played the
 * looping logo for 3.9 s at the producer who had chosen it (DoD review,
 * 2026-10-09). It was the one reduced-motion reader in the product with no
 * `html[data-motion='reduce']` twin.
 *
 * ⚠ **Behaviour, then the twin, then the two copies.** The page is rendered
 * over a stored document and has to wear the producer's choice; the
 * stylesheet has to answer that choice the way it answers the system's; and
 * the one field the splash parses by itself, and the place it reads it from,
 * are held to `state/preferences.ts`, which it deliberately does not import.
 */

import { render, waitFor } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { parsePreferences } from '../state/preferences';
import { stripComments } from '../styles/tokens.parse';

import { reducesIn } from './reduce';

// ⚠ jsdom loads no images and has no WebGL: the face failing to load is the path that holds the
// still and starts anyway, as a broken face would in the window.
vi.mock('../intro-kit/core/intro.js', () => ({
  createIntro: () => {
    throw new Error('no WebGL2 here');
  },
  loadImage: () => Promise.reject(new Error('no image here')),
}));
import { Splash } from './Splash';

const CSS = stripComments(readFileSync(join(__dirname, 'window.css'), 'utf8'));
const REDUCE_TS = readFileSync(join(__dirname, 'reduce.ts'), 'utf8');
const PREFERENCES_TS = readFileSync(join(__dirname, '..', 'state', 'preferences.ts'), 'utf8');

/** A `const BROWSER_KEY = '…';` from a source file. */
const browserKeyIn = (source: string): string | undefined =>
  /const BROWSER_KEY = '([^']+)';/.exec(source)?.[1];

/** Where the browser build keeps the preferences, read from where it is written. */
const STORED_AT = browserKeyIn(PREFERENCES_TS) ?? 'preferences.ts declares no BROWSER_KEY';

/** The body of the one rule in `window.css` whose selector is exactly `selector`. */
function ruleBody(selector: string): string | undefined {
  for (const rule of CSS.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if ((rule[1] ?? '').trim() === selector) return rule[2];
  }
  return undefined;
}

const stage = () => document.querySelector('.wavelyne-splash-stage');

afterEach(() => {
  localStorage.removeItem(STORED_AT);
  delete document.documentElement.dataset.motion;
});

describe("the splash, under the producer's Reduce", () => {
  it('⛔⛔ wears the choice on <html> and takes the still path', async () => {
    localStorage.setItem(STORED_AT, JSON.stringify({ motion: { reduce: 'reduce' } }));
    render(<Splash />);
    // ⚠ `src/test/setup.ts` answers every media query `false`: the system asks
    // for nothing, so only the producer's choice can make this true.
    await waitFor(() => {
      expect(document.documentElement.dataset.motion).toBe('reduce');
    });
    expect(stage()).toHaveAttribute('data-reduced', 'true');
  });

  it('plays as before when nothing is chosen', async () => {
    render(<Splash />);
    // ⚠ The stage is drawn once the choice has been read as well, so drawn means read.
    await waitFor(() => {
      expect(stage()).toHaveAttribute('data-playing', 'true');
    });
    expect(stage()).toHaveAttribute('data-reduced', 'false');
    expect(document.documentElement.hasAttribute('data-motion')).toBe(false);
  });

  it('stops the fade, as the system query does (the intro draws its still itself)', () => {
    expect(ruleBody("html[data-motion='reduce'] .wavelyne-splash-stage")).toMatch(
      /transition:\s*none/,
    );
  });
});

describe("the splash's one field, held to the preferences", () => {
  it('reads the document from where the application writes it', () => {
    expect(browserKeyIn(PREFERENCES_TS)).toBeDefined();
    expect(browserKeyIn(REDUCE_TS)).toBe(browserKeyIn(PREFERENCES_TS));
  });

  it('⛔ answers Reduce exactly when parsePreferences does', () => {
    for (const stored of [
      {},
      { motion: { reduce: 'reduce' } },
      { motion: { speed: 'quick', reduce: 'reduce' } },
      { motion: { reduce: 'followSystem' } },
      { motion: { reduce: 'always' } },
      { motion: 'reduce' },
      { motion: ['reduce'] },
      { motion: null },
      [],
      null,
      'reduce',
    ]) {
      expect(reducesIn(JSON.stringify(stored)), JSON.stringify(stored)).toBe(
        parsePreferences(stored).motion.reduce === 'reduce',
      );
    }
  });

  it('leaves the system in charge of a document it cannot read', () => {
    expect(reducesIn(undefined)).toBe(false);
    expect(reducesIn(null)).toBe(false);
    expect(reducesIn('{ not json')).toBe(false);
  });
});
