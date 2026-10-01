/*
 * ⛔⛔ **THE DOCS SITE'S SCRIPTS, DRIVEN — TASK-137.**
 *
 * ▶ `docs/site.js` and `docs/search.js` shipped with **no test of any kind**.
 * `scripts/check-docs-site.mjs` reads them as *text* — it proves every key used
 * exists, that the picker offers every catalogue, that nothing loads off-origin
 * — and not one of those checks can notice that choosing a language and then
 * choosing English again leaves the page in the first language. It did exactly
 * that, in every one of the seventeen translations, and a reload hid it.
 *
 * ⚠ **Why this file is in `scripts/` and not in `docs/`.** Everything under
 * `docs/` that git tracks is served by GitHub Pages. A test file next to the
 * thing it tests would be a public URL, which is the same mistake that put a
 * release runbook on the open web — see `.gitignore`. The site's other gate
 * lives here for the same reason.
 *
 * ⚠ The scripts are plain browser files with no exports, so they are evaluated
 * the way a browser evaluates them: as source, into a live jsdom document.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { beforeEach, describe, expect, it } from 'vitest';

const SITE = readFileSync(join(process.cwd(), 'docs', 'site.js'), 'utf8');
const SEARCH = readFileSync(join(process.cwd(), 'docs', 'search.js'), 'utf8');

/**
 * A real `localStorage`, because jsdom runs on an opaque origin and does not
 * provide one.
 *
 * ⚠ A stub rather than skipping the storage: `site.js` remembers the chosen
 * language, and the *stored* preference is what made the bug below look
 * intermittent — a reload came back correct while the live page stayed wrong.
 * Testing with storage switched off would have hidden exactly that.
 */
const STORE = new Map();
Object.defineProperty(window, 'localStorage', {
  configurable: true,
  value: {
    getItem: (key) => (STORE.has(key) ? STORE.get(key) : null),
    setItem: (key, value) => STORE.set(key, String(value)),
    removeItem: (key) => STORE.delete(key),
    clear: () => STORE.clear(),
  },
});

/** The catalogues, cut down to the keys these pages use. */
const CATALOGUES = {
  fr: {
    'nav.home': 'Accueil',
    'search.placeholder': 'Rechercher',
    'search.none': 'Rien sur ce site ne correspond.',
  },
  ar: { 'nav.home': 'الرئيسية', 'search.placeholder': 'ابحث', 'search.none': 'لا يوجد تطابق.' },
};

/**
 * A page with one translatable node and one translatable attribute, with
 * `site.js` evaluated over it exactly as the browser would.
 */
function mount(markup) {
  document.documentElement.lang = 'en';
  document.documentElement.dir = 'ltr';
  document.head.innerHTML = '';
  document.body.innerHTML = markup;
  window.WAVELYNE_I18N = CATALOGUES;
  window.localStorage.clear();
  // ⚠ `new Function` on purpose, and no disable directive is needed: this is a
  // browser script with no exports, and evaluating it is the only way to drive
  // it. See the header.
  new Function(SITE)();
  return document.querySelector('select.locale');
}

/** `<select>` changed the way a reader changes it. */
function choose(picker, code) {
  picker.value = code;
  picker.dispatchEvent(new Event('change'));
}

const MARKUP = `
  <a href="index.html" data-i18n="nav.home">Home</a>
  <input data-i18n-attr="placeholder:search.placeholder" placeholder="Search this site" />
  <select class="locale"></select>
`;

describe('the docs site switches language', () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it('starts in the English that is already in the markup', () => {
    mount(MARKUP);
    expect(document.querySelector('[data-i18n]').textContent).toBe('Home');
    expect(document.documentElement.lang).toBe('en');
  });

  it('translates every node and attribute when a language is chosen', () => {
    const picker = mount(MARKUP);
    choose(picker, 'fr');
    expect(document.querySelector('[data-i18n]').textContent).toBe('Accueil');
    expect(document.querySelector('input').getAttribute('placeholder')).toBe('Rechercher');
    expect(document.documentElement.lang).toBe('fr');
  });

  it('⛔⛔ puts the ENGLISH back when English is chosen again', () => {
    // ▶ The regression. `apply('en')` returned early on the grounds that
    // "English is already in the markup" — true on the first paint and false
    // the moment anything has been written over it. The page sat there in
    // French under `lang="en"`.
    const picker = mount(MARKUP);
    choose(picker, 'fr');
    choose(picker, 'en');

    expect(document.querySelector('[data-i18n]').textContent).toBe('Home');
    expect(document.querySelector('input').getAttribute('placeholder')).toBe('Search this site');
    expect(document.documentElement.lang).toBe('en');
  });

  it('⛔ un-mirrors the layout and the text together, not one without the other', () => {
    // ▶ The worst version of the same bug: `dir` flipped back to `ltr` while
    // the text was still Arabic, so an RTL page laid itself out left-to-right.
    const picker = mount(MARKUP);
    choose(picker, 'ar');
    expect(document.documentElement.dir).toBe('rtl');
    expect(document.querySelector('[data-i18n]').textContent).toBe(CATALOGUES.ar['nav.home']);

    choose(picker, 'en');
    expect(document.documentElement.dir).toBe('ltr');
    expect(document.querySelector('[data-i18n]').textContent).toBe('Home');
  });

  it('survives being switched back and forth', () => {
    const picker = mount(MARKUP);
    for (let round = 0; round < 3; round += 1) {
      choose(picker, 'fr');
      expect(document.querySelector('[data-i18n]').textContent).toBe('Accueil');
      choose(picker, 'ar');
      expect(document.querySelector('[data-i18n]').textContent).toBe(CATALOGUES.ar['nav.home']);
      choose(picker, 'en');
      expect(document.querySelector('[data-i18n]').textContent).toBe('Home');
    }
  });

  it('⛔ translates an attribute whose key is written with a space after the colon', () => {
    // ▶ `check-docs-site.mjs` records the key trimmed and `site.js` looked it up
    // untrimmed, so this spelling passed "every key used exists" and then
    // silently never translated in any of seventeen languages. Latent when it
    // was found — none of the four pages happened to have the space — which is
    // the kind of thing that lands the day somebody prettifies the markup.
    const picker = mount(`
      <input data-i18n-attr="placeholder: search.placeholder" placeholder="Search this site" />
      <select class="locale"></select>
    `);
    choose(picker, 'fr');
    expect(document.querySelector('input').getAttribute('placeholder')).toBe('Rechercher');
  });

  it('leaves the previous text alone for a key the catalogue does not carry', () => {
    // ⚠ A gap must never write the key itself onto the page. The parity gate is
    // what makes a gap impossible; this is what makes one survivable.
    const picker = mount(`
      <p data-i18n="nav.missing">Only in English</p>
      <select class="locale"></select>
    `);
    choose(picker, 'fr');
    expect(document.querySelector('[data-i18n]').textContent).toBe('Only in English');
  });
});

describe('the docs site search', () => {
  /**
   * The search box, its results list, and both scripts evaluated over them.
   *
   * ⚠ `site.js` first, because `search.js` calls the hook it installs — which is
   * also the load order in the pages.
   */
  function mountSearch() {
    document.documentElement.lang = 'en';
    document.body.innerHTML = `
      <div class="search">
        <input data-i18n-attr="placeholder:search.placeholder" placeholder="Search" />
      </div>
      <ul class="search-results"></ul>
      <select class="locale"></select>
    `;
    window.WAVELYNE_I18N = CATALOGUES;
    window.WAVELYNE_SEARCH_INDEX = [
      { url: 'documentation.html#build', heading: 'Building', text: 'How to build Wavelyne.' },
    ];
    window.localStorage.clear();
    new Function(SITE)();
    new Function(SEARCH)();
    return document.querySelector('select.locale');
  }

  it('⛔⛔ translates the "nothing matches" line, which nothing used to', () => {
    // ▶ `search.js` builds that node **after** `site.js` has already walked the
    // document, so it was never reached: the one sentence a reader sees when a
    // search finds nothing was English on all seventeen translations. The comment
    // beside it claimed `site.js` "fills it in", which it could not.
    const picker = mountSearch();
    choose(picker, 'fr');

    const box = document.querySelector('.search input');
    box.value = 'zzzzzzzz-nothing-matches-this';
    box.dispatchEvent(new Event('input'));

    const empty = document.querySelector('.search-empty');
    expect(empty, 'the empty state did not render at all').not.toBeNull();
    expect(empty?.textContent).toBe(CATALOGUES.fr['search.none']);
  });

  it('leaves it in English when the reader is on English', () => {
    // ⚠ The anti-vacuity half: a hook that wrote the *French* unconditionally
    // would pass the case above.
    const picker = mountSearch();
    choose(picker, 'en');

    const box = document.querySelector('.search input');
    box.value = 'zzzzzzzz-nothing-matches-this';
    box.dispatchEvent(new Event('input'));

    expect(document.querySelector('.search-empty')?.textContent).toBe(
      'Nothing on this site matches that.',
    );
  });
});

describe('the changelog and the manual switch language', () => {
  /**
   * ⛔ **The long pages, in every language** (owner, 2026-10-01). Their blocks
   * carry `data-i18n-html="<kind>.<hash>"`, and a language's blocks of one
   * kind arrive in their own file, `i18n/long/<kind>/<code>.js`, the first time
   * a reader picks that language on a page carrying that kind.
   */
  const LONG_MARKUP = `
    <a href="index.html" data-i18n="nav.home">Home</a>
    <main>
      <p data-i18n-html="changelog.aaaaaaaaaaaa">The <strong>first</strong> block</p>
      <ul><li data-i18n-html="manual.bbbbbbbbbbbb">Press <kbd>Space</kbd> to play</li></ul>
    </main>
    <select class="locale"></select>
  `;
  const FRENCH = {
    'changelog.aaaaaaaaaaaa': 'Le <strong>premier</strong> bloc',
    'manual.bbbbbbbbbbbb': 'Appuyez sur <kbd>Space</kbd> pour jouer',
  };
  const block = () => document.querySelector('p[data-i18n-html]').innerHTML;
  const item = () => document.querySelector('li[data-i18n-html]').innerHTML;
  const asked = (code, kind = 'changelog') =>
    document.head.querySelectorAll(`script[src="i18n/long/${kind}/${code}.js"]`);

  beforeEach(() => {
    delete window.WAVELYNE_LONG;
  });

  it('paints every long block from its language, markup and all', () => {
    window.WAVELYNE_LONG = { fr: FRENCH };
    const picker = mount(LONG_MARKUP);
    choose(picker, 'fr');
    expect(block()).toBe(FRENCH['changelog.aaaaaaaaaaaa']);
    expect(item()).toBe(FRENCH['manual.bbbbbbbbbbbb']);
  });

  it('⛔ puts the English HTML back when English is chosen again', () => {
    window.WAVELYNE_LONG = { fr: FRENCH };
    const picker = mount(LONG_MARKUP);
    choose(picker, 'fr');
    choose(picker, 'en');
    expect(block()).toBe('The <strong>first</strong> block');
    expect(item()).toBe('Press <kbd>Space</kbd> to play');
  });

  it('asks for a language file once, shows English until it arrives, then paints it', () => {
    const picker = mount(LONG_MARKUP);
    choose(picker, 'fr');
    expect(asked('fr')).toHaveLength(1);
    expect(block()).toBe('The <strong>first</strong> block');
    // ⚠ The short strings do not wait for the long ones.
    expect(document.querySelector('[data-i18n]').textContent).toBe('Accueil');

    window.WAVELYNE_LONG = { fr: FRENCH };
    asked('fr')[0].dispatchEvent(new Event('load'));
    expect(block()).toBe(FRENCH['changelog.aaaaaaaaaaaa']);

    choose(picker, 'en');
    choose(picker, 'fr');
    expect(asked('fr'), 'the file was asked for twice').toHaveLength(1);
    expect(block()).toBe(FRENCH['changelog.aaaaaaaaaaaa']);
  });

  it('⛔ never leaves the previous language on a block while the next one loads', () => {
    // ▶ The `apply('en')` bug in its long-page shape: French blocks under
    // `lang="ar"` while the Arabic file is on its way, or never comes.
    window.WAVELYNE_LONG = { fr: FRENCH };
    const picker = mount(LONG_MARKUP);
    choose(picker, 'fr');
    choose(picker, 'ar');
    expect(asked('ar')).toHaveLength(1);
    expect(block()).toBe('The <strong>first</strong> block');
    expect(document.documentElement.dir).toBe('rtl');
  });

  it('does not paint a file that arrives after the reader has moved on', () => {
    const picker = mount(LONG_MARKUP);
    choose(picker, 'fr');
    choose(picker, 'en');
    window.WAVELYNE_LONG = { fr: FRENCH };
    asked('fr')[0].dispatchEvent(new Event('load'));
    expect(block()).toBe('The <strong>first</strong> block');
  });

  it('shows the English of a block its language lacks, not the language before it', () => {
    window.WAVELYNE_LONG = {
      fr: FRENCH,
      ar: { 'manual.bbbbbbbbbbbb': 'اضغط <kbd>Space</kbd> للتشغيل' },
    };
    const picker = mount(LONG_MARKUP);
    choose(picker, 'fr');
    choose(picker, 'ar');
    expect(block()).toBe('The <strong>first</strong> block');
    expect(item()).toBe('اضغط <kbd>Space</kbd> للتشغيل');
  });

  it('asks only for the kinds on the page, so the home page never loads the changelog', () => {
    const picker = mount(`
      <main><table><tr><td data-i18n-html="home.cccccccccccc">The room, core</td></tr></table></main>
      <select class="locale"></select>
    `);
    choose(picker, 'fr');
    expect(asked('fr', 'home')).toHaveLength(1);
    expect(asked('fr', 'changelog')).toHaveLength(0);
    expect(asked('fr', 'manual')).toHaveLength(0);
  });
});
