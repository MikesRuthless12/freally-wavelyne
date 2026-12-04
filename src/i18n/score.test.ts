/**
 * ⛔⛔ **HANDSCORE'S EIGHTEEN CATALOGUES, MERGED AS THE `score` NAMESPACE** — TASK-354.
 *
 * ▶ Freally Handscore comes into Wavelyne (*⛔⛔⛔ THE MERGE*, owner 2026-10-27),
 * and its page brings 18 × ~1,645 lines of strings with it. They are a **second
 * i18next namespace**, not keys folded into `translation`: the page that comes
 * over in M2–M5 keeps its own key names (`t('score:transport.play')`, or
 * `useTranslation('score')`), and not one Wavelyne key is renamed to make room.
 *
 * `locales.test.ts` holds the namespace to every rule `translation` is held to —
 * parity in both directions, placeholders, each language's own plural forms,
 * mojibake, untranslated copies. This file holds what is particular to the merge:
 *
 *   1. the namespace loads, in all 18, **beside** `translation` and not
 *      instead of it (each language a chunk loaded when chosen, TASK-679D);
 *   2. ⛔ **no generation string came over** — no generator is built into
 *      Wavelyne (owner, 2026-10-28), so `score/left-out.json` names every key
 *      that was left behind, and why;
 *   3. ⛔ **no line speaks of a host DAW** — Wavelyne IS the DAW, so a part is
 *      dragged onto a track, not "into your DAW";
 *   4. ⛔ **no line names Handscore** where Wavelyne now means itself.
 *
 * ⚠ **Every one of the four is checked in all eighteen languages, not only in
 * English.** A rewrite done in English and forgotten in Polish is the exact
 * failure a translated product ships, and the parity gate cannot see it: the
 * key is there, it is translated, it just still says the old thing.
 */

import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { beforeAll, describe, expect, it } from 'vitest';

import i18n, { SCORE_CATALOGUE_CODES } from '.';
import { DEFAULT_LOCALE, LOCALE_CODES } from './locales';
import leftOut from './score/left-out.json';

const SCORE_DIR = join(__dirname, 'score');

/** Flattens a nested catalogue to `a.b.c` → value. */
function flatten(
  value: unknown,
  prefix = '',
  out = new Map<string, string>(),
): Map<string, string> {
  if (typeof value === 'string') {
    out.set(prefix, value);
  } else if (value !== null && typeof value === 'object') {
    for (const [key, child] of Object.entries(value)) {
      flatten(child, prefix === '' ? key : `${prefix}.${key}`, out);
    }
  }
  return out;
}

/**
 * One locale's score catalogue, or `undefined` when there is none.
 *
 * ⚠ **Read inside the tests, never at collection.** A missing file must fail as
 * a sentence — *"no score catalogue for ar"* — not as an `ENOENT` that takes the
 * whole file down before anything has said what it was looking for.
 */
function scoreCatalog(code: string): Map<string, string> | undefined {
  const path = join(SCORE_DIR, `${code}.json`);
  if (!existsSync(path)) return undefined;
  return flatten(JSON.parse(readFileSync(path, 'utf8')));
}

function everyCatalog(): [string, Map<string, string>][] {
  return LOCALE_CODES.map((code) => {
    const catalog = scoreCatalog(code);
    if (catalog === undefined) throw new Error(`no score catalogue for ${code}`);
    return [code, catalog];
  });
}

/** `a.b_few` → `a.b`; anything else unchanged. */
const baseKey = (key: string): string => key.replace(/_(zero|one|two|few|many|other)$/, '');

describe('the score namespace', () => {
  // ⚠ TASK-679D: only English is bundled; every other language is loaded when it
  // is chosen, so this file loads all eighteen first — through the same chunks.
  beforeAll(async () => {
    await i18n.loadLanguages([...LOCALE_CODES]);
  });

  it('has a catalogue for every shipped locale', () => {
    const missing = LOCALE_CODES.filter((code) => scoreCatalog(code) === undefined);
    expect(missing, 'the locales with no score/<code>.json').toEqual([]);
  });

  it('⛔ bundles the eighteen and not the left-out list', () => {
    // ▶ `left-out.json` sits beside the catalogues, so a plain `*.json` glob
    // would bundle it as a nineteenth "language" — a record of what is NOT in
    // the product, shipped in the product. `index.ts` negates it by name.
    expect([...SCORE_CATALOGUE_CODES].sort()).toEqual([...LOCALE_CODES].sort());
  });

  it('⛔ loads in all 18, beside translation and not instead of it', () => {
    for (const code of LOCALE_CODES) {
      expect(i18n.hasResourceBundle(code, 'score'), `${code} · score`).toBe(true);
      // ⛔ The half that would regress quietly: a resources map rebuilt with
      // only the new namespace in it renders every menu as its own key.
      expect(i18n.hasResourceBundle(code, 'translation'), `${code} · translation`).toBe(true);
    }
    // ⚠ `translation` stays the default, so every `t('menu.file')` already in
    // `src/` keeps meaning what it meant.
    expect(i18n.t('app.name', { lng: DEFAULT_LOCALE })).toBe('Freally Wavelyne');
  });

  it('answers a score key in the language asked, both ways the page can ask', () => {
    // ▶ `transport.play` is in both namespaces with different values in some
    // languages, so it proves the lookup went to the namespace it named.
    for (const [code, catalog] of everyCatalog()) {
      const wanted = catalog.get('transport.play');
      expect(wanted, `${code} · transport.play`).toBeTypeOf('string');
      expect(i18n.t('score:transport.play', { lng: code }), code).toBe(wanted);
      expect(i18n.getFixedT(code, 'score')('transport.play'), code).toBe(wanted);
    }
  });

  it('counts in the language, through the namespace', () => {
    // ⚠ `locales.test.ts` proves every counted key at every count; this is the
    // one end-to-end case through the shipped instance, at a count Russian
    // sends through `many` and English through `other`.
    const rendered = i18n.t('score:tray.unreachable', { lng: 'ru', count: 12 });
    expect(rendered).toContain('12');
    expect(rendered).not.toBe('tray.unreachable');
  });
});

interface LeftOut {
  readonly about: string;
  readonly groups: readonly { readonly why: string; readonly keys: readonly string[] }[];
}

const LEFT_OUT = leftOut as LeftOut;
const LEFT_OUT_KEYS = LEFT_OUT.groups.flatMap((group) => group.keys);

describe('⛔⛔ no generation string came over', () => {
  it('says why each key was left out', () => {
    expect(LEFT_OUT.about.trim()).not.toBe('');
    for (const group of LEFT_OUT.groups) {
      expect(group.why.trim(), group.keys.join(', ')).not.toBe('');
      expect(group.keys.length, group.why).toBeGreaterThan(0);
    }
  });

  it('names each key once', () => {
    const twice = LEFT_OUT_KEYS.filter((key, i) => LEFT_OUT_KEYS.indexOf(key) !== i);
    expect(twice).toEqual([]);
  });

  it('⛔ carries none of them, in any language, in any plural form', () => {
    // ⚠ Anti-vacuity: a list that lost its contents would pass this for ever.
    expect(LEFT_OUT_KEYS.length).toBeGreaterThan(90);
    const leftOutSet = new Set(LEFT_OUT_KEYS);
    for (const [code, catalog] of everyCatalog()) {
      const present = [...catalog.keys()].filter((key) => leftOutSet.has(baseKey(key)));
      expect(present, `${code} still carries`).toEqual([]);
    }
  });

  it('⛔ keeps a key generation shared with what stays', () => {
    // ▶ The session chips were Generate's pins, and all sixteen of their own
    // keys went — but the lessons print `chips.tempo` and `chips.bars` too, so
    // those two stay. ⛔ A key used by generation AND by something that comes
    // over is kept; this is the case that proves the rule was applied, not
    // the whole group dropped by its prefix.
    for (const [code, catalog] of everyCatalog()) {
      expect(catalog.get('chips.tempo'), `${code} · chips.tempo`).toBeTypeOf('string');
      expect(catalog.get('chips.bars'), `${code} · chips.bars`).toBeTypeOf('string');
    }
  });

  it('⛔ tells nobody to generate, re-roll, re-dream or pick a style', () => {
    // ▶ Four kept lines carried a generation clause beside one that stays —
    // *"This record has no {{part}}. Re-roll it, or generate again."* — and
    // the clause went while the line stayed. ⚠ English is the language the
    // gate can read; the other seventeen follow it through key parity.
    const english = everyCatalog().find(([code]) => code === DEFAULT_LOCALE)?.[1];
    expect(english).toBeDefined();
    const told = [...(english ?? [])].filter(([, value]) =>
      /\bgenerat|\bre-?roll|re-?dream|\bseed\b|pick a (?:genre|style)|in a style/i.test(value),
    );
    expect(told.map(([key, value]) => `${key}: ${value}`)).toEqual([]);
  });
});

/**
 * ⛔ The 17 English lines that spoke of a host DAW or of leaving the app for
 * one, rewritten for a DAW of its own (and each in all eighteen languages).
 *
 * ⚠ Listed so a later edit cannot quietly drop one: each must still be there.
 */
const REWRITTEN_FOR_A_DAW_OF_ITS_OWN = [
  'drag.grip',
  'drag.gripSong',
  'drag.classic',
  'drag.matched',
  'drag.notWhole',
  'mixer.dragDrums',
  'mixer.dragDrumsAudio',
  'song.dragSection',
  'song.dragSectionAudio',
  'song.dragClip',
  'instrument.latency',
  'listen.sidechain.intro',
  'listen.silent.sidechain',
  'error.partMatched',
  'error.songMatched',
  'error.classicDrums',
  'pdf.matchedOnly',
] as const;

/**
 * How each catalogue said "your DAW" and "a sidechain" before the rewrite.
 *
 * ⚠ **Per language, because the words are.** The Arabic catalogue never wrote
 * "DAW" for the producer's own: it wrote *"your music program"*. A gate that
 * looked only for the Latin acronym would have passed Arabic untouched.
 */
const HOST_WORDS: Readonly<Record<string, RegExp>> = {
  en: /\bDAWs?\b|\bsidechain|\bthe host\b/i,
  ar: /DAW|برنامجك الموسيقي|السايد تشين/,
  de: /\bDAW\b|Sidechain/,
  es: /\bDAW\b|sidechain/,
  fr: /\bDAW\b|\bSTAN\b|sidechain/,
  hi: /DAW|साइडचेन/,
  id: /\bDAW\b|sidechain/,
  it: /\bDAW\b|sidechain/,
  ja: /DAW|サイドチェイン/,
  ko: /DAW|사이드체인/,
  nl: /\bDAW\b|sidechain/,
  pl: /\bDAW\b|sidechain/,
  'pt-BR': /\bDAW\b|sidechain/,
  ru: /DAW|сайдчейн/,
  tr: /\bDAW|sidechain/,
  uk: /DAW|сайдчейн/,
  vi: /\bDAW\b|sidechain/,
  'zh-CN': /DAW|侧链/,
};

/**
 * How each catalogue said "the app" — the thing a dragged or exported part
 * used to *leave*, for the DAW it was dragged into. ⚠ In a DAW of its own a
 * part dragged onto a track never leaves the app, so the eight lines that
 * said "it stays in the app" now say what they meant: it can't be dragged or
 * exported.
 */
const APP_WORDS: Readonly<Record<string, RegExp>> = {
  en: /\bthe app\b|\b(?:can|may) leave\b|\bchords leave\b/i,
  ar: /التطبيق/,
  de: /\bApp\b/,
  es: /\bapp\b/,
  fr: /\bapp\b/,
  hi: /ऐप/,
  id: /aplikasi/,
  it: /\bapp\b/,
  ja: /アプリ/,
  ko: /앱/,
  nl: /\bapp\b/,
  pl: /aplikacj/,
  'pt-BR': /\bapp\b/,
  ru: /приложени/,
  tr: /uygulama/,
  uk: /застосун/,
  vi: /ứng dụng/,
  'zh-CN': /应用/,
};

/**
 * ⚠ The one line that names an app and means it: Windows' own setting,
 * *"Let desktop apps access your microphone"*, quoted word for word in each
 * language so a producer can find it in Settings.
 */
const QUOTES_A_SETTING = new Set(['listen.silent.windows']);

describe('⛔⛔ no line speaks of a host DAW', () => {
  it('has the words for every shipped locale', () => {
    expect(Object.keys(HOST_WORDS).sort()).toEqual([...LOCALE_CODES].sort());
    expect(Object.keys(APP_WORDS).sort()).toEqual([...LOCALE_CODES].sort());
  });

  it('⛔ keeps every rewritten line, in all 18', () => {
    for (const [code, catalog] of everyCatalog()) {
      for (const key of REWRITTEN_FOR_A_DAW_OF_ITS_OWN) {
        expect(catalog.get(key), `${code} · ${key}`).toBeTypeOf('string');
      }
    }
  });

  it('⛔ says "your DAW" or "a sidechain" nowhere, in any language', () => {
    const found: string[] = [];
    for (const [code, catalog] of everyCatalog()) {
      const words = HOST_WORDS[code];
      for (const [key, value] of catalog) {
        if (words?.test(value) === true) found.push(`${code} · ${key}: ${value}`);
      }
    }
    expect(found).toEqual([]);
  });

  it('⛔ says nothing "stays in the app" or "leaves the app", in any language', () => {
    const found: string[] = [];
    for (const [code, catalog] of everyCatalog()) {
      const words = APP_WORDS[code];
      for (const [key, value] of catalog) {
        if (QUOTES_A_SETTING.has(key)) continue;
        if (words?.test(value) === true) found.push(`${code} · ${key}: ${value}`);
      }
    }
    expect(found).toEqual([]);
  });

  it('⛔ still quotes the one setting that names an app', () => {
    // ⚠ The exemption above proves itself: if the line stops quoting Windows'
    // settings, it is covering nothing and should go.
    for (const [code, catalog] of everyCatalog()) {
      for (const key of QUOTES_A_SETTING) {
        const value = catalog.get(key) ?? '';
        expect(value, `${code} · ${key}`).toContain('Windows');
        expect(value, `${code} · ${key}`).toContain('›');
      }
    }
  });

  it('⛔ names no other DAW to route through', () => {
    // ▶ Handscore told a producer how to send a track to its sidechain in three
    // hosts. Wavelyne has no host, so those three lines were left out — see
    // `left-out.json` — rather than rewritten into sentences about nothing.
    const found: string[] = [];
    for (const [code, catalog] of everyCatalog()) {
      for (const [key, value] of catalog) {
        if (/Ableton|FL Studio|Reaper/.test(value)) found.push(`${code} · ${key}: ${value}`);
      }
    }
    expect(found).toEqual([]);
  });
});

describe('⛔⛔ the product names itself', () => {
  it('names Handscore nowhere, in any language', () => {
    // ▶ Twenty English lines said *"Freally Handscore has no such classic"* or
    // *"playing Handscore's own"*. The app that says them is Wavelyne now.
    const found: string[] = [];
    for (const [code, catalog] of everyCatalog()) {
      for (const [key, value] of catalog) {
        if (/Handscore/i.test(value)) found.push(`${code} · ${key}: ${value}`);
      }
    }
    expect(found).toEqual([]);
  });

  it('names Wavelyne where Handscore named itself', () => {
    // ⚠ The presence half: "Handscore nowhere" is also true of a catalogue that
    // lost those lines altogether.
    for (const [code, catalog] of everyCatalog()) {
      expect(catalog.get('pdf.made'), code).toContain('Freally Wavelyne');
      expect(catalog.get('bridge.unknownClassic'), code).toContain('Freally Wavelyne');
      expect(catalog.get('instrument.own'), code).toContain('Wavelyne');
    }
  });
});
