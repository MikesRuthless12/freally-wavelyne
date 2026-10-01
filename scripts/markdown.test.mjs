/*
 * ⛔⛔ **THE MARKDOWN RENDERER, TESTED — TASK-137.**
 *
 * ▶ `scripts/lib/markdown.mjs` had **no test file at all**, and its output is
 * published: `build-docs-site.mjs` runs `CHANGELOG.md` through it and writes the
 * result into `docs/changelog.html`. So every escaping decision in it is a
 * decision about what lands on a public page, asserted by nothing.
 *
 * ⛔ **It is dependency-free on purpose** — charter rule 4, and a Markdown
 * library is a large amount of third-party code on the path to a page that says
 * this product ships none. The trade is that the escaping is ours to prove.
 */

import { describe, expect, it } from 'vitest';

import { escapeHtml, renderInline, renderMarkdown, textOf } from './lib/markdown.mjs';

describe('the markdown renderer', () => {
  it('escapes before it renders, so markup in the source is text', () => {
    // ⛔ Escape-first is the whole design. A renderer that escaped *afterwards*
    // would have to un-escape its own tags, and that is where these things go
    // wrong.
    expect(renderMarkdown('<script>alert(1)</script>')).toContain('&lt;script&gt;');
    expect(renderMarkdown('<script>alert(1)</script>')).not.toContain('<script>');
  });

  it('⛔ refuses a javascript: link rather than making it live', () => {
    const out = renderMarkdown('[press](javascript:alert(1))');
    expect(out).not.toContain('href="javascript:');
    // ⚠ Left as literal text, which is visible and harmless. A silently dropped
    // link is a hole somebody re-opens; a `[bad](…)` on the page gets fixed.
    expect(out).toContain('[press]');
  });

  it('⛔ refuses a data: link too', () => {
    expect(renderMarkdown('[x](data:text/html;base64,PHNjcmlwdD4=)')).not.toContain('href="data:');
  });

  it('takes an https link and a relative one', () => {
    expect(renderMarkdown('[a](https://x.test/y)')).toContain('<a href="https://x.test/y">a</a>');
    expect(renderMarkdown('[b](documentation.html#build)')).toContain(
      '<a href="documentation.html#build">b</a>',
    );
  });

  it('⛔ cannot be talked out of an attribute with a quote', () => {
    // ⚠ The classic: a quote inside the href closing the attribute early and
    // opening a second, executable one.
    const out = renderMarkdown('[x](https://x.test/"onmouseover="alert(1))');

    // ⛔ **The text survives; the QUOTES do not.** `onmouseover=` is still in
    // there — as characters inside the href's value, which is inert — so
    // asserting its absence would be asserting the wrong thing. What matters is
    // that both quotes came out as `&quot;`, so the attribute never closed.
    expect(out).toContain('&quot;onmouseover=&quot;');
    expect(out, 'a second attribute was opened').not.toMatch(/"\s+onmouseover=/);

    // ⛔ And the tag is exactly one `href` and nothing else, which is the claim
    // in full. ⚠ Counting `=` would not do it — the href's own *value* contains
    // one, which is the whole point of the attack.
    const tag = /<a\s([^>]*)>/.exec(out);
    expect(tag).not.toBeNull();
    expect(String(tag?.[1]), 'the anchor grew a second attribute').toMatch(/^href="[^"]*"$/);
  });

  it('holds code spans out of the emphasis pass', () => {
    // ⛔ The reason code is lifted out first: a backtick span containing an
    // asterisk must not also become italics.
    expect(renderMarkdown('`a *b* c`')).toContain('<code>a *b* c</code>');
    expect(renderMarkdown('`a *b* c`')).not.toContain('<em>');
  });

  it('takes ** before *, so bold is not two empty italics', () => {
    expect(renderMarkdown('**bold** and *italic*')).toContain('<strong>bold</strong>');
    expect(renderMarkdown('**bold** and *italic*')).toContain('<em>italic</em>');
  });

  it('⛔⛔ survives a NUL byte in the source', () => {
    // ▶ The sentinel that holds code spans aside is U+0000, and the comment on
    // it used to claim the character "cannot occur in the source". It can — a
    // file is bytes. A `NUL 0 NUL` run in the source was then replaced by held
    // span 0, and an index past the end rendered the literal word "undefined"
    // onto the published page.
    const out = renderMarkdown('before \u00000\u0000 after and `x`');
    expect(out).not.toContain('undefined');
    expect(out).toContain('<code>x</code>');
    // ⚠ Exactly one code span: the source's own NUL run must not have been
    // mistaken for a second one.
    expect(out.match(/<code>/g)).toHaveLength(1);
  });

  it('⛔⛔ does not let a pipe inside a code span add a column', () => {
    // ▶ `CHANGELOG.md` carries the version ladder as a table. `cells()` split on
    // `|` before `inline()` saw the backticks, so this row became three cells in
    // a two-column table with the backticks rendered literally.
    const out = renderMarkdown('| a | b |\n| --- | --- |\n| `x|y` | z |');
    expect(out.match(/<td>/g), 'a two-column row must produce two cells').toHaveLength(2);
    expect(out).toContain('<code>x|y</code>');
  });

  it('renders an ordinary table', () => {
    const out = renderMarkdown('| a | b |\n| --- | --- |\n| 1 | 2 |');
    expect(out).toContain('<th>a</th>');
    expect(out).toContain('<td>1</td>');
  });

  it('gives every heading an id a link can reach', () => {
    // ⚠ The manual's own navigation depends on these, and a heading with
    // punctuation is the case that breaks a naive slug.
    expect(renderMarkdown('## Building — from source')).toMatch(/<h2 id="building-from-source">/);
  });

  /**
   * ⛔⛔ **EVERY ID ON THE PAGE IS UNIQUE — REVIEW, 2026-09-24 (CRH7).**
   *
   * ▶ `slug()` never de-duplicated, and a changelog repeats its section names
   * by design: the published `docs/changelog.html` carried `id="fixed"` four
   * times, `id="changed"` four times, `removed` and `added` twice each. A link
   * to the second *Fixed* lands on the first, and `search-index.js` — built from
   * these ids — sent three of every four *Fixed* results to the wrong release.
   */
  const CHANGELOG = [
    '## [Unreleased]',
    '### Fixed',
    'a',
    '### Changed',
    'b',
    '## [0.1.0] — 2026-08-25',
    '### Fixed',
    'c',
    '### Changed',
    'd',
  ].join('\n');

  it('⛔⛔ never gives two headings the same id', () => {
    const ids = [...renderMarkdown(CHANGELOG).matchAll(/ id="([^"]+)"/g)].map((m) => m[1]);
    expect(ids.length, 'the fixture rendered no headings').toBe(6);
    expect(new Set(ids).size, `duplicate ids: ${ids.join(', ')}`).toBe(ids.length);
  });

  it('⛔ names a sub-heading after the release it belongs to', () => {
    // ⚠ Prefixed with the parent h2 always, not only on a collision: an id that
    // changed when a newer release was added above it would break every link
    // to it the day the next version ships.
    const out = renderMarkdown(CHANGELOG);
    expect(out).toContain('<h3 id="unreleased-fixed">');
    expect(out).toContain('<h3 id="0-1-0-2026-08-25-fixed">');
  });

  it('⛔ still separates two identical headings inside one section', () => {
    const out = renderMarkdown('## A\n### Fixed\nx\n### Fixed\ny');
    expect(out).toContain('<h3 id="a-fixed">');
    expect(out).toContain('<h3 id="a-fixed-2">');
  });

  it('⛔ escapeHtml takes four, and the fourth is what makes the fifth unneeded', () => {
    // ⛔ `&` must be replaced before the others or `<` becomes `&amp;lt;`.
    // ⚠ **The apostrophe is deliberately NOT escaped**, and that is only safe
    // because every attribute this renderer emits is double-quoted — so the two
    // assertions below belong together. Escaping `"` without that second fact
    // would be a hole; the second fact without the first would be worse.
    expect(escapeHtml('&<>"\'')).toBe("&amp;&lt;&gt;&quot;'");

    const out = renderMarkdown(
      "# It's a heading\n\n[a](https://x.test/it's) and `it's` and **it's**\n",
    );
    expect(out, 'a single-quoted attribute would make the unescaped apostrophe a hole').not.toMatch(
      /=\s*'/,
    );
  });

  it('textOf strips the tags and leaves the words', () => {
    // ⚠ This is what feeds the search index, so a tag leaking through would put
    // markup in a result snippet.
    const text = textOf(renderMarkdown('# Title\n\nSome **bold** words.'));
    expect(text).toContain('Some bold words.');
    expect(text).not.toContain('<');
  });

  it('leaves a bare ampersand and a bare < in a paragraph safe', () => {
    const out = renderMarkdown('a & b < c');
    expect(out).toContain('&amp;');
    expect(out).toContain('&lt;');
  });
});

describe('the changelog in every language', () => {
  const key = (text) => `k:${text}`;

  it('keys every heading, paragraph and list item by its own Markdown', () => {
    const out = renderMarkdown('## Added\n\nA **bold** line.\n\n- one `item`', { blockKey: key });
    expect(out).toContain('<h2 id="added" data-i18n-html="k:Added">');
    expect(out).toContain('<p data-i18n-html="k:A **bold** line.">');
    expect(out).toContain('<li data-i18n-html="k:one `item`">');
  });

  it('keys a table cell with a word in it, and not one of numbers or code', () => {
    const table = '| Version | What |\n|---|---|\n| `v0.5.0` | The room, core |\n| 4.7 ms | x |';
    const out = renderMarkdown(table, { blockKey: key });
    expect(out).toContain('<th data-i18n-html="k:Version">');
    expect(out).toContain('<td data-i18n-html="k:The room, core">');
    expect(out).toContain('<td><code>v0.5.0</code></td>');
    expect(out).toContain('<td>4.7 ms</td>');
  });

  it('⛔ escapes the key, so a block cannot write its own attribute', () => {
    const out = renderMarkdown('a "quoted" line', { blockKey: (text) => text });
    expect(out).toContain('data-i18n-html="a &quot;quoted&quot; line"');
  });

  it('adds nothing without a blockKey', () => {
    expect(renderMarkdown('## Added\n\ntext')).not.toContain('data-i18n-html');
  });

  it('⛔ renders a translation with the same escaping as the page', () => {
    // ▶ A translated block is Markdown written by a translator, rendered by
    // `renderInline` into the page's HTML: it gets no more power than the
    // English did.
    expect(renderInline('<img src=x onerror=alert(1)> **gras**')).toBe(
      '&lt;img src=x onerror=alert(1)&gt; <strong>gras</strong>',
    );
    expect(renderInline('[x](javascript:alert(1))')).not.toContain('href="javascript:');
  });
});
