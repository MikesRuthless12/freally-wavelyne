/**
 * ⛔ **Typing a lyric line with the dictionary** — TASK-395. Freally
 * Handscore's own cases at `7949472`, and the hold mark `_` beside the hyphen.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { beforeAll, describe, expect, it } from 'vitest';

import { Dictionary } from './dictionary';
import { finish, ghostFor, offersFor, take, undo, wordBefore } from './typing';

let words: Dictionary;

beforeAll(() => {
  words = new Dictionary(readFileSync(join(__dirname, 'dictionary', 'en.dic'), 'utf8'));
});

const none = new Set<string>();

describe('typing lyrics with the dictionary (owner instruction 93)', () => {
  // ⛔ Found by Handscore's v0.4.0 closeout: the strip asks on every render,
  // and the dictionary remembers its answers — an answer used up once left the
  // checkmark gone at the next render.
  it('offers the same words however often it is asked', () => {
    const first = offersFor(words, new Set(), 'skrrt', 5);
    expect(first?.offers.length).toBeGreaterThan(0);
    expect(offersFor(words, new Set(), 'skrrt', 5)).toEqual(first);
    expect(offersFor(words, new Set(), 'tonig', 5)).toEqual(
      offersFor(words, new Set(), 'tonig', 5),
    );
  });

  it('reads the word the caret ends, its syllable marks set aside', () => {
    expect(wordBefore('Ma-ry had a lit', 15)).toEqual({
      start: 12,
      typed: 'lit',
      letters: 'lit',
      marked: false,
    });
    expect(wordBefore('Ma-r', 4)).toMatchObject({ letters: 'Mar', marked: true });
    expect(wordBefore('lamb_', 5)).toMatchObject({ letters: 'lamb', marked: true });
    expect(wordBefore('la ', 3)).toBeNull();
  });

  it('shows the rest of the likeliest word after the caret, from two letters, at a line’s end', () => {
    expect(ghostFor(words, 'I love you tonig', 16)).toBe('ht');
    expect(ghostFor(words, 'TONIG', 5)).toBe('HT');
    expect(ghostFor(words, 't', 1)).toBe('');
    // Not with words after the caret on its line.
    expect(ghostFor(words, 'tonig la', 5)).toBe('');
  });

  it('offers a misspelled word’s corrections, a right one’s completions', () => {
    expect(offersFor(words, none, 'I recieve', 9)?.offers[0]).toBe('receive');
    expect(offersFor(words, none, 'teh', 3)?.offers[0]).toBe('the');
    expect(offersFor(words, none, 'becau', 5)?.offers[0]).toBe('because');
    expect(offersFor(words, none, 'becau', 5)?.word).toBe('becau');
  });

  it('takes an offer in place of the word', () => {
    expect(take('I recieve it', 9, 'receive')).toEqual({ text: 'I receive it', caret: 9 });
  });

  it('corrects a word as it is finished, and a Backspace right after puts it back', () => {
    const done = finish(words, none, 'teh', 3, ' ');
    expect(done?.text).toBe('the ');
    expect(done?.caret).toBe(4);
    if (!done) return;
    expect(undo(done.text, done.caret, done.fix)).toEqual({ text: 'teh', caret: 3 });
    // Once the caret has moved on, the correction stays.
    expect(undo('the l', 5, done.fix)).toBeNull();
  });

  it('⛔ never corrects a word spelled right, a kept word, or a word with syllable marks', () => {
    expect(finish(words, none, 'love', 4, ' ')).toBeNull();
    expect(finish(words, new Set(['skrrt']), 'skrrt', 5, ' ')).toBeNull();
    expect(finish(words, none, 'te-h', 4, ' ')).toBeNull();
    expect(finish(words, none, 'teh_', 4, ' ')).toBeNull();
  });
});
