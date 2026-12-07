/**
 * ⛔ **Every preset tag in the producer's language** — TASK-679C, the owner's fifth note on the
 * look samples (2026-11-15: *the preset tags are untranslated*). The factory libraries write their
 * tags in English (`crates/wavelyne-dsp/presets/*.toml`); the `tags` namespace words each one in
 * every language, keyed by the English tag, which stays the tag's id (a category, the search).
 */

import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { LOCALE_CODES } from './locales';

const PRESETS = join(__dirname, '..', '..', 'crates', 'wavelyne-dsp', 'presets');
const TAGS = join(__dirname, 'tags');

/** Every tag every factory library writes: each preset's one `tags = { … }` line. */
function libraryTags(): Set<string> {
  const found = new Set<string>();
  for (const file of readdirSync(PRESETS).filter((name) => name.endsWith('.toml'))) {
    for (const line of readFileSync(join(PRESETS, file), 'utf8').split(/\r?\n/)) {
      if (!line.startsWith('tags = {')) continue;
      for (const m of line.matchAll(/"([^"]*)"/g)) found.add(m[1] ?? '');
    }
  }
  return found;
}

function catalogue(code: string): Record<string, string> {
  return JSON.parse(readFileSync(join(TAGS, `${code}.json`), 'utf8')) as Record<string, string>;
}

describe('⛔ the preset tags, in every language (TASK-679C, note 5)', () => {
  const tags = libraryTags();

  it('reads the libraries (the canary: a parse that finds nothing passes over nothing)', () => {
    expect(tags.size).toBeGreaterThan(1_000);
    for (const known of ['sub bass', 'hall', 'warm', 'trap', 'mid/side', 'r&b']) {
      expect(tags.has(known), known).toBe(true);
    }
  });

  it.each(LOCALE_CODES)('%s words every tag the libraries write, and nothing else', (code) => {
    const words = catalogue(code);
    expect(Object.keys(words).sort()).toEqual([...tags].sort());
    const empty = Object.entries(words).filter(([, word]) => word.trim() === '');
    expect(empty).toEqual([]);
  });

  it('English is the tag itself', () => {
    for (const [tag, word] of Object.entries(catalogue('en'))) expect(word, tag).toBe(tag);
  });

  it('the languages are their own: most of each catalogue differs from English', () => {
    // ⚠ Many genres keep their English names (a producer types *trap* in every language), so no
    // language is held to all; one that kept most would be a catalogue copied, not translated.
    for (const code of LOCALE_CODES.filter((c) => c !== 'en')) {
      const words = catalogue(code);
      const kept = Object.entries(words).filter(([tag, word]) => word === tag).length;
      expect(kept / Object.keys(words).length, code).toBeLessThan(0.6);
    }
  });
});
