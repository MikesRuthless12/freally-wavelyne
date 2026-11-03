/**
 * ⛔⛔ **THE LINE EDITOR'S TYPING** — TASK-395, FR-109: Tab completes, a word
 * is corrected as it ends (only with the Spelling switch on: on in English,
 * off in every other language until chosen, owner 2026-11-02), a Backspace
 * right after takes the correction back, Shift+Tab or ✓ keeps a word, and
 * nothing changed is nothing sent.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import i18n from '../../i18n';
import { Dictionary } from '../../lyrics/dictionary';
import type * as DictionaryModule from '../../lyrics/dictionary';
import { resetLyricWordsForTest, useLyricWords } from '../../lyrics/words';
import { resetPreferencesForTest, usePreferences } from '../../state/preferences';

const { invoke } = vi.hoisted(() => ({
  invoke: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve<unknown>([]),
  ),
}));
vi.mock('../../score/lib/ipc', () => ({ invoke }));

let words: Dictionary;
vi.mock('../../lyrics/dictionary', async (actual) => ({
  ...(await actual<typeof DictionaryModule>()),
  dictionary: () => Promise.resolve(words),
}));

const { LineEditor } = await import('./LineEditor');

beforeAll(() => {
  words = new Dictionary(
    readFileSync(join(__dirname, '..', '..', 'lyrics', 'dictionary', 'en.dic'), 'utf8'),
  );
});

const commits: string[] = [];

async function editor(initial = ''): Promise<HTMLInputElement> {
  render(
    <LineEditor
      initial={initial}
      label="words"
      onCommit={(text) => {
        commits.push(text);
      }}
    />,
  );
  await act(async () => {
    await Promise.resolve();
  });
  const field = screen.getByTestId<HTMLInputElement>('lyric-line-text');
  fireEvent.focus(field);
  return field;
}

/** Types `text` as the field's whole value, the caret at its end. */
function type(field: HTMLInputElement, text: string): void {
  fireEvent.change(field, { target: { value: text } });
  field.setSelectionRange(text.length, text.length);
  fireEvent.select(field);
}

beforeEach(async () => {
  commits.length = 0;
  invoke.mockClear();
  resetLyricWordsForTest();
  resetPreferencesForTest();
  await i18n.changeLanguage('en');
});

afterEach(async () => {
  await i18n.changeLanguage('en');
});

describe('⛔ typing a line with the dictionary', () => {
  it('shows the rest of the likeliest word, and Tab takes it', async () => {
    const field = await editor();
    type(field, 'I love you tonig');
    expect(screen.getByTestId('lyric-ghost').textContent).toBe('ht');
    fireEvent.keyDown(field, { key: 'Tab' });
    expect(field.value).toBe('I love you tonight');
  });

  it('⛔ corrects a word as it ends with Spelling on, and a Backspace right after puts it back', async () => {
    const field = await editor();
    expect(field).toHaveAttribute('data-spelling', 'true');
    type(field, 'teh');
    fireEvent.keyDown(field, { key: ' ' });
    expect(field.value).toBe('the ');
    fireEvent.keyDown(field, { key: 'Backspace' });
    expect(field.value).toBe('teh');
    // ⛔ Taken back once, it is left alone for the rest of the line.
    fireEvent.keyDown(field, { key: ' ' });
    expect(field.value).toBe('teh');
  });

  it('⛔ never corrects mid-word: only a finisher ends a word', async () => {
    const field = await editor();
    type(field, 'teh');
    fireEvent.keyDown(field, { key: 'x' });
    expect(field.value).toBe('teh');
  });

  it('⛔ corrects nothing with Spelling switched off — and Tab still completes', async () => {
    usePreferences.setState({ lyricSpelling: false });
    const field = await editor();
    expect(field).toHaveAttribute('data-spelling', 'false');
    type(field, 'teh');
    fireEvent.keyDown(field, { key: ' ' });
    expect(field.value).toBe('teh');
    type(field, 'tonig');
    fireEvent.keyDown(field, { key: 'Tab' });
    expect(field.value).toBe('tonight');
  });

  it('⛔ corrects nothing in another language until the producer switches it on', async () => {
    await i18n.changeLanguage('de');
    const field = await editor();
    expect(field).toHaveAttribute('data-spelling', 'false');
    type(field, 'teh');
    fireEvent.keyDown(field, { key: ' ' });
    expect(field.value).toBe('teh');
  });

  it('⛔ keeps a word with Shift+Tab: on this machine, and never corrected after', async () => {
    invoke.mockResolvedValueOnce(['skrrt']);
    const field = await editor();
    type(field, 'skrrt');
    fireEvent.keyDown(field, { key: 'Tab', shiftKey: true });
    expect(invoke).toHaveBeenCalledWith('words_add', { word: 'skrrt' });
    expect(useLyricWords.getState().kept.has('skrrt')).toBe(true);
    fireEvent.keyDown(field, { key: ' ' });
    expect(field.value).toBe('skrrt');
  });

  it('keeps a word with the ✓, and takes an offer in place of the word', async () => {
    const field = await editor();
    type(field, 'recieve');
    expect(screen.getByTestId('lyric-keep').textContent).toContain('recieve');
    const [first] = screen.getAllByTestId('lyric-offer');
    expect(first?.textContent).toBe('receive');
    if (first) fireEvent.click(first);
    expect(field.value).toBe('receive');
  });

  it('⛔ never corrects a word with syllable marks: they are the producer’s syllables', async () => {
    const field = await editor();
    type(field, 'te-h');
    fireEvent.keyDown(field, { key: ' ' });
    expect(field.value).toBe('te-h');
  });

  it('sends the line on Enter, corrected, and nothing on a blur that changed nothing', async () => {
    const field = await editor('the light');
    fireEvent.blur(field);
    expect(commits).toEqual([]);
    fireEvent.focus(field);
    type(field, 'the light I recieve');
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(commits).toEqual(['the light I receive']);
    // ⚠ And the blur after it sends nothing twice.
    fireEvent.blur(field);
    expect(commits).toEqual(['the light I receive']);
  });
});
