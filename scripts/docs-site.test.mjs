/*
 * ⛔⛔ **THE DOCS SITE, AS A READER GETS IT — TASK-137.**
 *
 * ▶ The site is built by the Freally site kit (`node docs/kit/build.mjs`): the
 * shell of every page, the stylesheet and the script are the kit's, the same on
 * every Freally site, and this repository supplies the words. `--check` proves
 * the pages are what the sources build; `scripts/check-docs-site.mjs` holds them
 * to the owner's rules. This file drives the *result* — the pages a reader
 * opens and the script that changes their language — because a page can be
 * exactly what its sources build and still be wrong for a reader.
 *
 * ⚠ **Why this file is in `scripts/` and not in `docs/`.** Everything under
 * `docs/` that git tracks is published. A test next to the pages would be a
 * public URL.
 *
 * ⚠ The kit's script is a plain browser file with no exports, so it is
 * evaluated the way a browser evaluates it: as source, over a live jsdom
 * document holding the built page.
 */

import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

const DOCS = join(process.cwd(), 'docs');
const read = (...parts) => readFileSync(join(DOCS, ...parts), 'utf8');
const readJson = (...parts) => JSON.parse(read(...parts));

const SITE = readJson('site.json');
const LADDER = readJson('ladder.json');
const KIT_JS = read('kit', 'kit.js');
const PAGES = Object.fromEntries(SITE.pages.map((page) => [page, read(`${page}.html`)]));
const ENGLISH = readJson('i18n', 'en.json');
const CHANGELOG = readJson('i18n', 'changelog', 'en.json');

/** The codes the kit's picker offers, in its order. */
const CODES = [...KIT_JS.matchAll(/\{\s*code:\s*'([^']+)'/g)].map((match) => match[1]);
const TRANSLATED = CODES.filter((code) => code !== 'en');

/** A language's catalogue, exactly as the browser receives it: `i18n/<code>.js` run. */
function catalogue(code) {
  const holder = {};
  new Function('window', read('i18n', `${code}.js`))(holder);
  return holder.FREALLY_I18N[code];
}

/** ⛔ The owner's rule *Free, always* (2026-11-30): free, forever, never "free today". */
const PRICE = 'Freally Wavelyne is free, forever: no paid tiers, no ads, nothing to buy.';

describe('every page keeps the owner’s rules', () => {
  it('finds the four pages the site names', () => {
    expect(Object.keys(PAGES)).toEqual(['index', 'features', 'documentation', 'changelog']);
    for (const html of Object.values(PAGES)) expect(html.length).toBeGreaterThan(5000);
  });

  it('⛔ is dark only: no light palette, no theme switch', () => {
    for (const html of Object.values(PAGES)) {
      expect(html).toContain('<meta name="color-scheme" content="dark" />');
      expect(html).not.toMatch(/prefers-color-scheme|data-theme|theme-toggle/);
    }
    const css = read('kit', 'kit.css').replace(/\/\*[\s\S]*?\*\//g, ' ');
    expect(css).toMatch(/:root\s*\{[^}]*color-scheme:\s*dark/);
    expect(css).not.toMatch(/prefers-color-scheme/);
  });

  // ⛔ It said the opposite until 2026-12-04 ("free today … future versions may be sold"); the
  // owner's rule of 2026-11-30 replaced that with free, forever, for every Freally product.
  it('⛔ says free, forever — never "free today", never that a version may be sold', () => {
    for (const html of Object.values(PAGES)) {
      expect(html).toContain(`data-i18n="kit.price">${PRICE}<`);
      const text = html.replace(/<[^>]+>/g, ' ');
      expect(text).not.toMatch(/free today|may be sold|might not be free/i);
    }
    expect(SITE.strings['footer.licence']).toMatch(/GNU AGPL/);
    expect(SITE.strings['footer.licence']).not.toMatch(/may be sold|All Rights Reserved/i);
  });

  it('⛔ offers nothing to download, and says so', () => {
    expect(SITE.pages.some((page) => /download/i.test(page))).toBe(false);
    expect(existsSync(join(DOCS, 'download.html'))).toBe(false);
    expect(PAGES.index).toContain('data-i18n="kit.noDownloads"');
    for (const html of Object.values(PAGES)) {
      expect(html).not.toMatch(/<a\b[^>]*\sdownload[\s=>]/i);
      expect(html).not.toMatch(
        /href="[^"]*(\/releases\/(latest\/)?download\/|\.(msi|exe|dmg|deb|rpm|AppImage)["?#])/i,
      );
    }
  });

  it('loads nothing from anywhere else and runs no inline script', () => {
    for (const html of Object.values(PAGES)) {
      expect(html).not.toMatch(/\ssrc="(https?:)?\/\//);
      expect(html).not.toMatch(/<script(?![^>]*\ssrc=)[^>]*>/);
    }
  });
});

describe('eighteen languages', () => {
  it('⛔ the picker offers eighteen: English first, then the rest A–Z', () => {
    expect(CODES).toHaveLength(18);
    expect(CODES).toEqual(['en', ...TRANSLATED.slice().sort()]);
  });

  it('⛔ every language has every string and every changelog block', () => {
    for (const code of TRANSLATED) {
      const strings = catalogue(code);
      const missing = [...Object.keys(ENGLISH), ...Object.keys(CHANGELOG)].filter(
        (key) => typeof strings[key] !== 'string' || strings[key].trim() === '',
      );
      expect(missing, `${code} lacks: ${missing.slice(0, 5).join(', ')}`).toEqual([]);
      // ⚠ The price notice is in the language, not the English with the name in.
      expect(strings['kit.price']).toContain('Wavelyne');
      expect(strings['kit.price']).not.toBe(PRICE);
    }
  });

  it('⛔ keys every features and manual block by the hash of its English', () => {
    let hashed = 0;
    for (const [key, text] of Object.entries(ENGLISH)) {
      const match = /^(features|docs)\.([0-9a-f]{12})$/.exec(key);
      if (match === null) continue;
      hashed += 1;
      expect(createHash('sha256').update(text).digest('hex').slice(0, 12), key).toBe(match[2]);
    }
    expect(hashed).toBeGreaterThan(100);
  });
});

describe('the road to 1.0', () => {
  it('⛔ wears the kit’s "Done" pill on every rung that is done', () => {
    const done = LADDER.rungs.filter((rung) => rung.state === 'done');
    expect(done.length).toBeGreaterThan(0);
    const pills = PAGES.index.match(
      /<span class="state state-done" data-i18n="kit\.ladder\.done">Done<\/span>/g,
    );
    expect(pills).toHaveLength(done.length);
    for (const code of TRANSLATED) expect(catalogue(code)['kit.ladder.done']).toBeTruthy();
  });

  it('prints every rung in ladder.json, in order', () => {
    const shown = [...PAGES.index.matchAll(/<code class="rung__ver">([^<]+)<\/code>/g)].map(
      (match) => match[1],
    );
    expect(shown).toEqual(LADDER.rungs.map((rung) => rung.version));
  });
});

describe('the features page', () => {
  it('⛔ keeps the side-by-side with the commercial DAWs', () => {
    const page = PAGES.features;
    const table = /<table class="compare"[\s\S]*?<\/table>/.exec(page)?.[0] ?? '';
    expect(table).toContain('<th scope="col" class="ours"');
    expect(table).toContain('Freally Wavelyne 1.0');
    expect([...table.matchAll(/<th scope="col"[^>]*>/g)].length).toBeGreaterThanOrEqual(8);
    expect([...table.matchAll(/<th scope="row"/g)].length).toBeGreaterThanOrEqual(10);
    // Every cell says what it is with the kit's mark, never a character.
    for (const cell of table.matchAll(/<td class="([^"]*)"/g)) {
      expect(cell[1]).toMatch(/\b(yes|no|part|unknown|price)\b/);
    }
    expect(page).not.toMatch(/[✓✗◐]/);
    expect(page).toContain('<ul class="legend">');
  });
});

describe('the language switch, driven', () => {
  /** The built home page in the live document, the catalogues of `codes` loaded and the kit running. */
  function mount(codes = []) {
    const parsed = new DOMParser().parseFromString(PAGES.index, 'text/html');
    document.documentElement.lang = 'en';
    document.documentElement.dir = 'ltr';
    document.body.innerHTML = parsed.body.innerHTML;
    window.FREALLY_I18N = {};
    for (const code of codes) window.FREALLY_I18N[code] = catalogue(code);
    // ⚠ `new Function` on purpose: a browser script with no exports.
    new Function(KIT_JS)();
    return document.querySelector('select.locale');
  }

  function choose(picker, code) {
    picker.value = code;
    picker.dispatchEvent(new Event('change'));
  }

  // ⚠ The words, not the markup: the cycling phrase restyles itself on a timer.
  const headline = () => document.querySelector('h1.display .hl-muted').textContent;
  const muted = (html) => /<span class="hl-muted">([^<]*)<\/span>/.exec(html)?.[1];
  const price = () => document.querySelector('footer [data-i18n="kit.price"]').textContent;

  it('builds the picker with all eighteen', () => {
    const picker = mount();
    expect([...picker.options].map((option) => option.value)).toEqual(CODES);
  });

  it('paints a language, markup and all', () => {
    const picker = mount(['de']);
    choose(picker, 'de');
    const de = catalogue('de');
    expect(document.documentElement.lang).toBe('de');
    expect(headline()).toBe(muted(de['hero.headline']));
    expect(price()).toBe(de['kit.price']);
    expect(document.querySelector('.state-done').textContent).toBe(de['kit.ladder.done']);
  });

  it('⛔⛔ puts the ENGLISH back when English is chosen again', () => {
    const picker = mount(['fr']);
    const english = headline();
    choose(picker, 'fr');
    expect(headline()).not.toBe(english);
    choose(picker, 'en');
    expect(headline()).toBe(english);
    expect(price()).toBe(PRICE);
    expect(document.documentElement.lang).toBe('en');
  });

  it('⛔ mirrors the layout and the text together for Arabic, and un-mirrors them together', () => {
    const picker = mount(['ar']);
    choose(picker, 'ar');
    expect(document.documentElement.dir).toBe('rtl');
    expect(document.documentElement.lang).toBe('ar');
    choose(picker, 'en');
    expect(document.documentElement.dir).toBe('ltr');
    expect(document.documentElement.lang).toBe('en');
  });
});
