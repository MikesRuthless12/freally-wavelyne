/**
 * ⛔⛔ **THE PRODUCER'S OWN WORDS AND THE SPELLING SWITCH, AS THE PAGE HOLDS
 * THEM** — TASK-395, FR-109 (Freally Handscore's FR-092, owner instructions 93
 * and 94; the switch, owner 2026-11-02).
 *
 * - **Kept words**: a word kept as typed (the ✓, or Shift+Tab) is never
 *   corrected again and is known to completion. ⛔ Kept on this machine, in
 *   `words.json` in Wavelyne's data folder, through Handscore's own bridge
 *   commands `words_get` / `words_add` (`crates/wavelyne-app/src/score/
 *   words.rs`): the page names a word, never a path.
 * - ⛔⛔ **The Spelling switch** (owner, 2026-11-02): *"spelling correction
 *   gets a Spelling switch in the lane … ON by default when the app's language
 *   is English and OFF otherwise; the producer's choice is remembered per
 *   machine. Tab completion and the rhyme/stress/flow tools work the same with
 *   it on or off."* ⚠ So the switch gates ONLY the correction made as a word
 *   ends; completion, the ✓ and the strip of suggestions stay. ⛔ The choice is
 *   a preference, `Preferences.lyricSpelling` (M4's `/simplify`, 2026-11-02:
 *   it had a file and two bridge commands of its own); `null` until the
 *   producer flips it, so the default keeps following the language
 *   ([`spellingDefault`]).
 *
 * ⚠ **No mock**: in a browser render the bridge answers nothing
 * (`bridge.unavailable`), and then nothing is kept — the editor still types,
 * completes and corrects against the bundled dictionary.
 */

import { create } from 'zustand';

import { invoke } from '../score/lib/ipc';
import { usePreferences } from '../state/preferences';

/** What the page holds of this machine's own words. */
interface WordsState {
  /** The kept words, in lower case. */
  kept: ReadonlySet<string>;
}

export const useLyricWords = create<WordsState>(() => ({ kept: new Set() }));

/**
 * ⛔⛔ **The Spelling switch's default: on in English, off in every other
 * language** (owner, 2026-11-02) — the dictionary is English's, and correcting
 * another language's words into English ones would be the editor lying.
 * `words.test.ts` pins it for all eighteen.
 */
export function spellingDefault(language: string): boolean {
  const code = language.toLowerCase();
  return code === 'en' || code.startsWith('en-');
}

/** ⛔ Whether a word is corrected as it ends: the producer's choice, else the language's default. */
export function spellingOn(chosen: boolean | null, language: string): boolean {
  return chosen ?? spellingDefault(language);
}

/** ⛔ **Whether the Spelling switch is on here**, in `language` — the lane's switch and the editor read this. */
export function useSpelling(language: string): boolean {
  return spellingOn(
    usePreferences((state) => state.lyricSpelling),
    language,
  );
}

/** Reads this machine's kept words. */
export async function loadLyricWords(): Promise<void> {
  try {
    const words = await invoke<string[]>('words_get');
    useLyricWords.setState({ kept: new Set(words.map((word) => word.toLowerCase())) });
  } catch {
    // ⚠ Nothing answered (a browser render): the words kept this session stay.
  }
}

/**
 * ⛔ **Keeps `word` as typed** — at once on the page, so the next key already
 * knows it, then on this machine; the list as the machine now holds it is what
 * the page keeps.
 */
export async function keepWord(word: string): Promise<void> {
  useLyricWords.setState((state) => ({ kept: new Set([...state.kept, word.toLowerCase()]) }));
  try {
    const list = await invoke<string[]>('words_add', { word });
    useLyricWords.setState({ kept: new Set(list.map((kept) => kept.toLowerCase())) });
  } catch {
    // ⚠ Kept for this session where the machine could not keep it: nothing
    // answered (a browser render), or a word the bridge does not take.
  }
}

/** ⛔ **Flips the Spelling switch**, remembered on this machine — a preference, every window told. */
export function setSpelling(on: boolean): void {
  usePreferences.getState().update({ lyricSpelling: on });
}

/** ⚠ Tests only. */
export function resetLyricWordsForTest(): void {
  useLyricWords.setState({ kept: new Set() });
}
