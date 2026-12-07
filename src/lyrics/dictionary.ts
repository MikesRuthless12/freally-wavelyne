/**
 * ⛔⛔ **THE LYRICS DICTIONARY** — TASK-395, FR-109 (Freally Handscore's FR-092,
 * owner instructions 93 and 94), ported from Handscore at `7949472`.
 *
 * 327,362 English words, 160,861 of them with how often they are written — the
 * Android keyboard's list and `word-list`, packed a word a line by Handscore's
 * `scripts/build-dictionary.mjs` (`dictionary/en.json` names both sources and
 * the packed file's hash; their licences are in `ATTRIBUTION.md`). For the
 * Lyric Lane's line editor: the likeliest words a prefix begins (`complete`,
 * the rest shown after the caret), and a misspelled word's likeliest
 * corrections (`corrections`): every word within one edit, and — when one edit
 * finds too few — the words of its first letter within two, ranked by edits,
 * then by how often they are written, a slip to a neighbouring key or two
 * letters swapped counting in their favour. ⛔ **By rule — never AI**, and never
 * anything fetched: the list is bundled (charter rule 3).
 *
 * # ⛔ Loaded lazily: cold start never pays for two megabytes
 *
 * [`dictionary`] is the only door to the packed file, and it is an `import()`:
 * Vite gives `en.dic?raw` a chunk of its own, fetched the first time a line
 * editor opens. `lazy.test.ts` walks the app from `main.tsx` the way the build
 * does and holds the packed file out of what it reaches statically.
 *
 * ⚠ **Handscore's code, rule for rule**; only this file's types are tightened
 * for Wavelyne's `noUncheckedIndexedAccess`. Its own tests came with it
 * (`dictionary.test.ts`), the twelve misspellings and the 5 ms a suggestion
 * among them.
 */

import { loadOnce } from '../lib/loadOnce';

/** A word the editor can check: letters and apostrophes. */
export const WORD = /^[\p{L}][\p{L}'’]*$/u;

/** QWERTY's keys, row by row: what "a neighbouring key" means. */
const ROWS = ['qwertyuiop', 'asdfghjkl', 'zxcvbnm'];
const KEY_AT = new Map<string, [number, number]>();
ROWS.forEach((row, r) => {
  [...row].forEach((c, i) => KEY_AT.set(c, [r, i + r * 0.5]));
});

/** Whether two letters sit side by side (or above and below) on the keyboard. */
export function neighbours(a: string, b: string): boolean {
  const p = KEY_AT.get(a);
  const q = KEY_AT.get(b);
  if (!p || !q || a === b) return false;
  return Math.abs(p[0] - q[0]) <= 1 && Math.abs(p[1] - q[1]) <= 1;
}

/** `form` in the case `typed` was written in: all capitals, a capital first, or as it is. */
export function inCase(typed: string, form: string): string {
  if (typed.length > 1 && typed === typed.toUpperCase() && typed !== typed.toLowerCase())
    return form.toUpperCase();
  const first = typed[0];
  if (first !== undefined && first !== first.toLowerCase())
    return (form[0] ?? '').toUpperCase() + form.slice(1);
  return form;
}

const EDIT_LETTERS = "abcdefghijklmnopqrstuvwxyz'";

/** The restricted Damerau–Levenshtein distance of `a` and `b`, or `limit + 1` once it passes `limit`. */
function distance(a: string, b: string, limit: number): number {
  if (Math.abs(a.length - b.length) > limit) return limit + 1;
  let prev2: number[] = [];
  let prev = Array.from({ length: b.length + 1 }, (_, j) => j);
  for (let i = 1; i <= a.length; i++) {
    const row = [i];
    let best = i;
    for (let j = 1; j <= b.length; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      let d = Math.min((prev[j] ?? 0) + 1, (row[j - 1] ?? 0) + 1, (prev[j - 1] ?? 0) + cost);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1])
        d = Math.min(d, (prev2[j - 2] ?? 0) + 1);
      row.push(d);
      best = Math.min(best, d);
    }
    if (best > limit) return limit + 1;
    prev2 = prev;
    prev = row;
  }
  return prev[b.length] ?? limit + 1;
}

/**
 * How likely the slip from `word` to `typed` is, on the frequency's own scale
 * (the Android list's, logarithmic): a letter doubled or undoubled most, a key
 * hit beside the right one next, two letters swapped least.
 */
function slipBonus(typed: string, word: string): number {
  if (Math.abs(typed.length - word.length) === 1) {
    const [long, short] = typed.length > word.length ? [typed, word] : [word, typed];
    let i = 0;
    while (i < short.length && long[i] === short[i]) i++;
    // The extra letter sits beside its twin: "realy" for "really", "untill" for "until".
    return long[i] === long[i - 1] || long[i] === long[i + 1] ? 20 : 0;
  }
  if (typed.length !== word.length) return 0;
  const differ = [...typed].flatMap((c, i) => (c === word[i] ? [] : [i]));
  const [first, second] = differ;
  if (differ.length === 1 && first !== undefined)
    return neighbours(typed[first] ?? '', word[first] ?? '') ? 12 : 0;
  if (
    differ.length === 2 &&
    first !== undefined &&
    second !== undefined &&
    second === first + 1 &&
    typed[first] === word[second] &&
    typed[second] === word[first]
  )
    return 8;
  return 0;
}

export class Dictionary {
  /** Lower-case keys, sorted. */
  private readonly keys: string[] = [];
  /** The word as written, where it is not its key (a name's capital). */
  private readonly forms = new Map<number, string>();
  private readonly freq: Uint8Array;
  /** Words never offered (marked possibly offensive): still spelled right. */
  private readonly quiet = new Set<number>();
  /** Word indices by first letter and length, made on the first correction. */
  private buckets: Map<string, Map<number, number[]>> | null = null;

  constructor(packed: string) {
    const lines = packed.split('\n');
    const freq: number[] = [];
    let before = '';
    for (const line of lines) {
      if (!line || line[0] === '#') continue;
      const shared = line.charCodeAt(0) - 48;
      const comma = line.indexOf(',');
      const rest = comma < 0 ? line.slice(1) : line.slice(1, comma);
      const word = before.slice(0, shared) + rest;
      before = word;
      const i = this.keys.length;
      const key = word.toLowerCase();
      this.keys.push(key);
      if (key !== word) this.forms.set(i, word);
      if (comma < 0) freq.push(0);
      else {
        const tail = line.slice(comma + 1);
        freq.push(Number.parseInt(tail, 10) || 0);
        if (tail.endsWith('!')) this.quiet.add(i);
      }
    }
    this.freq = Uint8Array.from(freq);
  }

  get size(): number {
    return this.keys.length;
  }

  /** The key at `i` — every index asked for here is one the list has. */
  private key(i: number): string {
    return this.keys[i] ?? '';
  }

  /** How often the word at `i` is written. */
  private rank(i: number): number {
    return this.freq[i] ?? 0;
  }

  /** The first index whose key is not below `key`. */
  private lowerBound(key: string): number {
    let lo = 0;
    let hi = this.keys.length;
    while (lo < hi) {
      const mid = (lo + hi) >>> 1;
      if (this.key(mid) < key) lo = mid + 1;
      else hi = mid;
    }
    return lo;
  }

  private indexOf(word: string): number {
    const key = word.toLowerCase().replace(/’/g, "'");
    const i = this.lowerBound(key);
    return this.keys[i] === key ? i : -1;
  }

  private form(i: number): string {
    return this.forms.get(i) ?? this.key(i);
  }

  /** How often `word` is written: the Android list's 1–255, 0 for a word it has not. */
  frequency(word: string): number {
    const i = this.indexOf(word);
    return i < 0 ? 0 : this.rank(i);
  }

  /** Whether `word` is spelled right, in any case. */
  has(word: string): boolean {
    return this.indexOf(word) >= 0;
  }

  /** Answers already given, by question: the ghost, the strip and a caret's move ask alike. */
  private readonly answers = new Map<string, string[]>();

  private remembered(question: string, answer: () => string[]): string[] {
    let found = this.answers.get(question);
    if (!found) {
      if (this.answers.size > 256) this.answers.clear();
      found = answer();
      this.answers.set(question, found);
    }
    // A copy: what a caller does with its answer never changes the next one's.
    return [...found];
  }

  /** The likeliest words longer than `prefix` that begin with it, best first. */
  complete(prefix: string, count = 3): string[] {
    return this.remembered(`c${count}:${prefix}`, () => this.completeAll(prefix, count));
  }

  private completeAll(prefix: string, count: number): string[] {
    const key = prefix.toLowerCase().replace(/’/g, "'");
    if (!key) return [];
    const from = this.lowerBound(key);
    const to = this.lowerBound(`${key}￿`);
    const best: number[] = [];
    for (let i = from; i < to; i++) {
      if (this.key(i).length === key.length || this.quiet.has(i)) continue;
      best.push(i);
      best.sort(
        (a, b) =>
          this.rank(b) - this.rank(a) ||
          this.key(a).length - this.key(b).length ||
          (this.key(a) < this.key(b) ? -1 : 1),
      );
      if (best.length > count) best.pop();
    }
    return best.map((i) => this.form(i));
  }

  /** Word indices by first letter, then length. */
  private bucketsOf(): Map<string, Map<number, number[]>> {
    if (this.buckets) return this.buckets;
    const out = new Map<string, Map<number, number[]>>();
    this.keys.forEach((key, i) => {
      const letter = key[0] ?? '';
      let byLength = out.get(letter);
      if (!byLength) out.set(letter, (byLength = new Map<number, number[]>()));
      const list = byLength.get(key.length);
      if (list) list.push(i);
      else byLength.set(key.length, [i]);
    });
    return (this.buckets = out);
  }

  /** The likeliest corrections of a misspelled `word`, best first, in its case — none for a word spelled right. */
  corrections(word: string, count = 3): string[] {
    return this.remembered(`f${count}:${word}`, () => this.correctionsAll(word, count));
  }

  private correctionsAll(word: string, count: number): string[] {
    const typed = word.toLowerCase().replace(/’/g, "'");
    if (!typed || this.indexOf(typed) >= 0) return [];
    const found = new Map<number, number>();
    // Every word one edit away.
    const edits = new Set<string>();
    for (let i = 0; i <= typed.length; i++) {
      const head = typed.slice(0, i);
      const tail = typed.slice(i);
      if (tail) edits.add(head + tail.slice(1));
      if (tail.length > 1) edits.add(head + (tail[1] ?? '') + (tail[0] ?? '') + tail.slice(2));
      for (const c of EDIT_LETTERS) {
        if (tail) edits.add(head + c + tail.slice(1));
        edits.add(head + c + tail);
      }
    }
    for (const edit of edits) {
      const i = this.indexOf(edit);
      if (i >= 0 && !this.quiet.has(i)) found.set(i, 1);
    }
    // Too few one edit away: the words of its first letter two edits away.
    const byLength = found.size >= count ? undefined : this.bucketsOf().get(typed[0] ?? '');
    for (let length = typed.length - 2; length <= typed.length + 2; length++) {
      for (const i of byLength?.get(length) ?? []) {
        if (found.has(i) || this.quiet.has(i)) continue;
        if (distance(typed, this.key(i), 2) <= 2) found.set(i, 2);
      }
    }
    const score = (i: number) => this.rank(i) + slipBonus(typed, this.key(i));
    return [...found]
      .sort(([a, da], [b, db]) => da - db || score(b) - score(a))
      .slice(0, count)
      .map(([i]) => inCase(word, this.form(i)));
  }

  /**
   * The correction to make as a misspelled word is finished, if one is sure
   * enough: a word of three letters or more, one edit from a written word, or
   * two from a common one.
   */
  autocorrect(word: string): string | null {
    if (word.length < 3 || !WORD.test(word) || this.has(word)) return null;
    const best = this.corrections(word, 1)[0];
    if (best === undefined) return null;
    const i = this.indexOf(best);
    const close = distance(word.toLowerCase(), best.toLowerCase(), 1) <= 1;
    return close || this.rank(i) >= 60 ? best : null;
  }
}

/**
 * ⛔ **The English dictionary, read the first time it is asked for** — the one
 * door to the packed file, and an `import()` so the packed file is a chunk of
 * its own (see the module note). ⚠ A read that failed is not kept: the next
 * asking reads it again (`lib/loadOnce.ts`).
 */
export const dictionary: () => Promise<Dictionary> = loadOnce(() =>
  import('./dictionary/en.dic?raw').then((m) => new Dictionary(m.default)),
);
