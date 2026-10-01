/*
 * ⛔⛔ **THE LONG PAGES' KEYS, TESTED** (owner, 2026-10-01: every page of every
 * Freally docs site in all eighteen languages, the changelog included).
 *
 * ▶ `scripts/lib/long-i18n.mjs` decides which blocks of the manual are
 * translated at all. A block it skips stays English in seventeen languages and
 * no other gate can see it, so what it keys and what it refuses is asserted
 * here.
 */

import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { keyHtmlBlocks, keyer, translationsOf } from './lib/long-i18n.mjs';

const page = (main) => `<html><body><nav><p>Outside</p></nav><main>${main}</main></body></html>`;

function keyed(main) {
  const english = new Map();
  const { html, unkeyable } = keyHtmlBlocks(page(main), keyer('manual', english));
  return { html, unkeyable, english };
}

describe('the long pages are keyed by their own English', () => {
  it('keys a block by the SHA-256 of its collapsed English, and records it', () => {
    const { html, english } = keyed('<p>Press   <kbd>Space</kbd>\n to play</p>');
    const [[key, text]] = [...english];
    expect(key).toMatch(/^manual\.[0-9a-f]{12}$/);
    expect(text).toBe('Press <kbd>Space</kbd> to play');
    expect(html).toContain(`<p data-i18n-html="${key}">`);
  });

  it('⛔ gives edited English a new key, so an old translation can never show', () => {
    const before = [...keyed('<p>Press Space to play</p>').english.keys()][0];
    const after = [...keyed('<p>Press Space to stop</p>').english.keys()][0];
    expect(after).not.toBe(before);
  });

  it('re-keys a block whose English changed, and is idempotent', () => {
    const once = keyed('<p>Press Space to play</p>').html;
    const edited = once.replace('to play', 'to stop');
    const english = new Map();
    const again = keyHtmlBlocks(edited, keyer('manual', english)).html;
    expect(again.match(/data-i18n-html=/g)).toHaveLength(1);
    expect(again).toContain(`data-i18n-html="${[...english.keys()][0]}"`);
    expect(keyHtmlBlocks(again, keyer('manual', new Map())).html).toBe(again);
  });

  it('keys only inside <main>', () => {
    expect(keyed('<p>Inside</p>').html).toContain('<nav><p>Outside</p></nav>');
  });

  it('keys the leaves, not the list around them', () => {
    const { html, english } = keyed('<ul><li>One thing</li><li>Another thing</li></ul>');
    expect(english.size).toBe(2);
    expect(html).toContain('<ul><li data-i18n-html=');
  });

  it('⛔ never keys a code sample', () => {
    const { english } = keyed('<pre><p>not prose</p></pre><p>Prose</p>');
    expect([...english.values()]).toEqual(['Prose']);
  });

  it('leaves a block the catalogue already translates to the catalogue', () => {
    const { english } = keyed(
      '<p data-i18n="docs.intro">Intro</p><li><a href="#a" data-i18n="docs.toc.a">A section</a></li>',
    );
    expect(english.size).toBe(0);
  });

  it('skips a block with no words of its own', () => {
    expect(keyed('<td><code>--port</code></td><td>42</td>').english.size).toBe(0);
  });

  it('skips a shortcut cell: keys are never translated', () => {
    const { english } = keyed(
      '<td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd></td><td>Redo</td>',
    );
    expect([...english.values()]).toEqual(['Redo']);
  });

  it('⛔ reports a block whose own words sit beside a block child, rather than lose them', () => {
    const { unkeyable } = keyed('<li>Words of its own<ul><li>A child</li></ul></li>');
    expect(unkeyable).toHaveLength(1);
    expect(unkeyable[0]).toContain('Words of its own');
  });
});

describe('a language is written in parts', () => {
  it('merges every part file of a language, in name order', () => {
    const dir = mkdtempSync(join(tmpdir(), 'long-i18n-'));
    try {
      mkdirSync(join(dir, 'fr'));
      writeFileSync(join(dir, 'fr', 'part-02.json'), JSON.stringify({ b: 'deux' }));
      writeFileSync(join(dir, 'fr', 'part-01.json'), JSON.stringify({ a: 'un', b: 'old' }));
      const { merged, parts } = translationsOf(dir, 'fr');
      expect(merged).toEqual({ a: 'un', b: 'deux' });
      expect(parts.map((p) => p.path.slice(-12))).toEqual(['part-01.json', 'part-02.json']);
      expect(translationsOf(dir, 'de').merged).toEqual({});
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
