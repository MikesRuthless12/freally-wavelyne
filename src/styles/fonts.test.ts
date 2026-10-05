/**
 * § F-24 — OS-native typography.
 *
 * ⛔ Wavelyne ships no font file and references no font CDN. The system stack is
 * guaranteed present for every script the OS supports, so no locale can render
 * a box instead of a character — and there is nothing to license, vendor,
 * subset or ship. This is the one deliberate divergence from Freally MIDI
 * Master, which vendors Noto, and it is a correctness decision rather than a
 * style one.
 *
 * ⚠ **The generic family comes last, exactly once.** A generic always matches,
 * so anything after one is unreachable — the bug that made Freally MIDI
 * Master's `--font-mono` resolve to a proportional face for everything Noto
 * Sans Mono did not cover.
 */

import { readFileSync } from 'node:fs';
import { join, sep } from 'node:path';
import { describe, expect, it } from 'vitest';

import { isTestFile, walk } from '../test/files';

import { declarationsIn, readTokensCss, stripComments } from './tokens.parse';

const ROOT = join(__dirname, '..', '..');
const css = readTokensCss();
const stacks = [...declarationsIn(css, ':root')].filter(([name]) => name.startsWith('--font-'));

/** The CSS generic families. Every stack must end in exactly one of these. */
const GENERICS = new Set([
  'serif',
  'sans-serif',
  'monospace',
  'cursive',
  'fantasy',
  'system-ui',
  'ui-serif',
  'ui-sans-serif',
  'ui-monospace',
  'ui-rounded',
  'math',
  'emoji',
  'fangsong',
]);

/**
 * ⚠ `system-ui` and its `ui-*` siblings are generics too, and Wavelyne puts them
 * **first** on purpose — they are the whole point of the stack. The rule that
 * matters is the *last* entry, and that nothing follows the terminal generic.
 */
const LEADING_GENERICS = new Set(['system-ui', 'ui-serif', 'ui-sans-serif', 'ui-monospace']);

function families(stack: string): string[] {
  return stack
    .split(',')
    .map((f) => f.trim().replace(/^['"]|['"]$/g, ''))
    .filter((f) => f !== '');
}

describe('fonts', () => {
  it('declares the three stacks', () => {
    expect(stacks.map(([name]) => name).sort((a, b) => a.localeCompare(b))).toEqual([
      '--font-display',
      '--font-mono',
      '--font-ui',
    ]);
  });

  it('ends every stack in a generic family', () => {
    for (const [name, stack] of stacks) {
      const list = families(stack);
      const last = list.at(-1) ?? '';
      expect(GENERICS.has(last), `${name} ends in "${last}", which is not a generic family`).toBe(
        true,
      );
    }
  });

  it('puts no family after the terminal generic', () => {
    // ⛔ THE bug this test exists for. A generic always matches, so a family
    // listed after one is dead text that looks like coverage.
    for (const [name, stack] of stacks) {
      const list = families(stack);
      const terminal = list.findIndex((f) => GENERICS.has(f) && !LEADING_GENERICS.has(f));
      expect(terminal, `${name} has no terminal generic`).toBeGreaterThanOrEqual(0);
      expect(
        terminal,
        `${name}: "${list.slice(terminal + 1).join(', ')}" comes after the generic and is unreachable`,
      ).toBe(list.length - 1);
    }
  });

  it('keeps --font-mono monospaced all the way down', () => {
    // A proportional fallback in a mono stack is the same bug wearing a hat:
    // the numbers in a meter readout stop lining up for anyone whose OS lacks
    // the first choice.
    const mono = stacks.find(([name]) => name === '--font-mono')?.[1] ?? '';
    expect(families(mono).at(-1)).toBe('monospace');
  });

  it('ships no font file and references no font host', () => {
    // ⛔ Charter rule 3, and § F-24. Both halves: nothing to load, nowhere to
    // load it from.
    // ⚠ One walk, not two. This enumerated the whole repository twice to answer
    // two questions about the same list.
    //
    // ⚠ **The application, not the website.** `docs/kit/` is the Freally site
    // kit (owner, 2026-10-04: every Freally site in one design), copied
    // byte-identical into every site and refused by its own manifest check if
    // edited here. It serves its two fonts (Inter and JetBrains Mono, SIL OFL,
    // licences beside them) from the site itself — never a font host, which is
    // still checked below for everything else — and none of it is in the
    // installer.
    const KIT = join(ROOT, 'docs', 'kit') + sep;
    const tree = walk(ROOT).filter((file) => !file.startsWith(KIT));
    const offenders: string[] = [];
    for (const file of tree) {
      if (!/\.(css|ts|tsx|html)$/.test(file)) continue;
      // ⚠ Comments and the tests themselves are skipped: this file names
      // `@font-face` in order to forbid it, and a scanner that cannot tell a
      // prohibition from an occurrence finds only itself.
      if (isTestFile(file)) continue;
      const source = stripComments(readFileSync(file, 'utf8'))
        .replace(/<!--[\s\S]*?-->/g, '')
        .replace(/^\s*\/\/.*$/gm, '');
      if (/@font-face/.test(source)) offenders.push(`${file}: @font-face`);
      if (/fonts\.(googleapis|gstatic|bunny|cdnfonts)\.com/.test(source)) {
        offenders.push(`${file}: a font CDN`);
      }
    }
    expect(offenders, offenders.join('\n')).toEqual([]);

    const fontFiles = tree.filter((f) => /\.(woff2?|ttf|otf|eot)$/i.test(f));
    expect(fontFiles, `font files in the tree: ${fontFiles.join(', ')}`).toEqual([]);
  });
});
