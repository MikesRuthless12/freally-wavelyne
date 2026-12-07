/**
 * ⛔⛔ **THE LYRICS DICTIONARY'S OWN TESTS** — TASK-395's Verify: *"the
 * dictionary's tests (12 misspellings, under 5 ms a suggestion)"*. Freally
 * Handscore's, at `7949472`, over the same packed file.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { beforeAll, describe, expect, it } from 'vitest';

import { Dictionary, inCase, neighbours } from './dictionary';

let words: Dictionary;

beforeAll(() => {
  words = new Dictionary(readFileSync(join(__dirname, 'dictionary', 'en.dic'), 'utf8'));
});

describe('the lyrics dictionary (owner instruction 93)', () => {
  it('is very large: every word of both lists', () => {
    const manifest = JSON.parse(readFileSync(join(__dirname, 'dictionary', 'en.json'), 'utf8')) as {
      words: number;
    };
    expect(words.size).toBe(manifest.words);
    expect(words.size).toBeGreaterThan(300_000);
    for (const w of ['the', 'love', 'tonight', 'heartbeat', 'Mississippi', "don't", 'aahed'])
      expect(words.has(w), w).toBe(true);
    expect(words.has('xqzt')).toBe(false);
  });

  it('completes a prefix with the likeliest words, most written first', () => {
    expect(words.complete('becau')[0]).toBe('because');
    // "became" is written more often than "because".
    expect(words.complete('beca', 2)).toEqual(['became', 'because']);
    expect(words.complete('tonig')[0]).toBe('tonight');
    expect(words.complete('lo', 3)).toContain('love');
    // Never the word itself, and never more than asked.
    expect(words.complete('the', 5)).not.toContain('the');
    expect(words.complete('the', 5)).toHaveLength(5);
  });

  it('⛔ corrects the twelve common misspellings, ranked by edits, frequency and key distance', () => {
    const fixes: [string, string][] = [
      ['teh', 'the'], // two letters swapped
      ['recieve', 'receive'],
      ['becuase', 'because'],
      ['definately', 'definitely'], // a letter for another
      ['thw', 'the'], // a neighbouring key
      ['loce', 'love'],
      ['hapy', 'happy'], // a letter dropped
      ['beautful', 'beautiful'],
      ['realy', 'really'],
      ['tommorow', 'tomorrow'], // a letter doubled and one dropped
      ['acommodate', 'accommodate'],
      ['untill', 'until'], // a letter doubled
    ];
    expect(fixes).toHaveLength(12);
    for (const [typed, right] of fixes) expect(words.corrections(typed)[0], typed).toBe(right);
    // Two swaps away from two words written about as often: both offered.
    expect(words.corrections('wierd', 2)).toEqual(['wired', 'weird']);
  });

  it('never changes a word spelled right, and keeps the case it was typed in', () => {
    for (const w of ['love', 'Love', 'LOVE', 'heartache', 'baby']) {
      expect(words.corrections(w)).toEqual([]);
      expect(words.autocorrect(w)).toBeNull();
    }
    expect(words.autocorrect('Teh')).toBe('The');
    expect(words.autocorrect('TEH')).toBe('THE');
    expect(inCase('teh', 'the')).toBe('the');
  });

  it('leaves alone what it is not sure of: two letters, and nothing near', () => {
    expect(words.autocorrect('xq')).toBeNull();
    expect(words.autocorrect('qzxvbw')).toBeNull();
  });

  it('knows its keyboard', () => {
    expect(neighbours('e', 'w')).toBe(true);
    expect(neighbours('e', 'r')).toBe(true);
    expect(neighbours('e', 'd')).toBe(true);
    expect(neighbours('e', 'p')).toBe(false);
  });

  it('⛔ answers within 5 ms a suggestion', () => {
    // The first correction makes its buckets; then each answer is timed.
    words.corrections('warmup');
    const probes = ['lov', 'beauti', 'tonite', 'hart', 'wanna', 'recieve', 'somthing', 'brokn'];
    const start = performance.now();
    for (const p of probes) {
      words.complete(p);
      words.corrections(p);
    }
    expect((performance.now() - start) / probes.length).toBeLessThan(5);
  });
});
