/**
 * ⛔⛔ **THE PRODUCER'S OWN WORDS, AND THE SPELLING SWITCH'S DEFAULT IN EVERY
 * LANGUAGE** — TASK-395 (owner, 2026-11-02: *"ON by default when the app's
 * language is English and OFF otherwise; the producer's choice is remembered
 * per machine … Pin the default per language in a test"*). ⛔ The choice is a
 * preference (`Preferences.lyricSpelling`) — M4's `/simplify`, 2026-11-02.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import { LOCALE_CODES } from '../i18n/locales';
import { parsePreferences, resetPreferencesForTest, usePreferences } from '../state/preferences';

const invoke = vi.fn();
vi.mock('../score/lib/ipc', () => ({
  invoke: (...args: unknown[]) => invoke(...args) as unknown,
}));

const {
  keepWord,
  loadLyricWords,
  resetLyricWordsForTest,
  setSpelling,
  spellingDefault,
  spellingOn,
  useLyricWords,
} = await import('./words');

beforeEach(() => {
  invoke.mockReset();
  resetLyricWordsForTest();
  resetPreferencesForTest();
});

describe('⛔ the Spelling switch, by language (owner, 2026-11-02)', () => {
  it('is on by default in English and off in each of the other seventeen languages', () => {
    expect(LOCALE_CODES).toHaveLength(18);
    const on = LOCALE_CODES.filter((code) => spellingDefault(code));
    expect(on).toEqual(['en']);
    for (const code of LOCALE_CODES) {
      expect(spellingDefault(code), code).toBe(code === 'en');
    }
    // A regional English is English.
    expect(spellingDefault('en-GB')).toBe(true);
    expect(spellingDefault('pt-BR')).toBe(false);
  });

  it('follows the producer’s choice once one is made, in any language', () => {
    expect(spellingOn(null, 'en')).toBe(true);
    expect(spellingOn(null, 'de')).toBe(false);
    expect(spellingOn(false, 'en')).toBe(false);
    expect(spellingOn(true, 'ja')).toBe(true);
  });

  it('⛔ remembers the choice on this machine in the preferences, with no bridge command', () => {
    expect(usePreferences.getState().lyricSpelling, 'no choice made yet').toBeNull();
    setSpelling(false);
    expect(usePreferences.getState().lyricSpelling).toBe(false);
    expect(invoke, '⛔ a second channel for one switch').not.toHaveBeenCalled();
  });

  it('reads the stored choice, and anything but a yes or a no as none made', () => {
    expect(parsePreferences({ lyricSpelling: false }).lyricSpelling).toBe(false);
    expect(parsePreferences({ lyricSpelling: true }).lyricSpelling).toBe(true);
    expect(parsePreferences({ lyricSpelling: 'no' }).lyricSpelling).toBeNull();
    expect(parsePreferences({}).lyricSpelling).toBeNull();
  });
});

describe('⛔ the producer’s own words', () => {
  it('reads the kept words this machine holds, and asks nothing else', async () => {
    invoke.mockImplementation((command: string) =>
      Promise.resolve(command === 'words_get' ? ['Skrrt', 'brrrap'] : null),
    );
    await loadLyricWords();
    expect([...useLyricWords.getState().kept].sort()).toEqual(['brrrap', 'skrrt']);
    expect(invoke.mock.calls.map(([command]) => command as string)).toEqual(['words_get']);
  });

  it('keeps a word at once on the page, then as the machine kept it', async () => {
    let answer: (list: string[]) => void = () => undefined;
    invoke.mockReturnValueOnce(new Promise<string[]>((resolve) => (answer = resolve)));
    const kept = keepWord('Skrrt');
    // ⛔ Known before the machine answers: the next key must not correct it.
    expect(useLyricWords.getState().kept.has('skrrt')).toBe(true);
    expect(invoke).toHaveBeenCalledWith('words_add', { word: 'Skrrt' });
    answer(['skrrt', 'yeet']);
    await kept;
    expect([...useLyricWords.getState().kept]).toEqual(['skrrt', 'yeet']);
  });

  it('still types when nothing answers (a browser render): the word is kept for the session', async () => {
    invoke.mockRejectedValue(new Error('bridge.unavailable'));
    await keepWord('skrrt');
    expect(useLyricWords.getState().kept.has('skrrt')).toBe(true);
    await loadLyricWords();
    expect(useLyricWords.getState().kept.has('skrrt')).toBe(true);
  });
});
