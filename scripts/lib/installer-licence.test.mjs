/**
 * ⛔⛔ **THE LICENCE, AS GNU SERVES IT, AND THE COPY THE INSTALLERS SHOW** (the owner, 2026-12-04:
 * AGPL-3.0-only, with a closed-source commercial licence on request).
 *
 * `LICENSE` is the GNU Affero General Public License, version 3, byte for byte as gnu.org serves
 * it. Tauri's MSI template makes every source line its own paragraph with a gap under it, so the
 * installers are given an unwrapped copy, made from `LICENSE` at bundle time into `target/`: one
 * licence text in the repository, readable in the installer.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { ROOT } from './files.mjs';
import { AGPL_SHA256, installerProblems, isTheAgpl, unwrap } from './installer-licence.mjs';

const licence = readFileSync(join(ROOT, 'LICENSE'), 'utf8');

describe('the licence', () => {
  it('is the GNU AGPL, version 3, exactly as gnu.org serves it', () => {
    expect(AGPL_SHA256).toMatch(/^0d96a4ff68ad6d4b/);
    expect(isTheAgpl(licence)).toBe(true);
    expect(isTheAgpl(licence.replace('version 3', 'version 4'))).toBe(false);
  });

  it('is shown by the installers one paragraph a line, in ASCII', () => {
    const shown = unwrap(licence);
    expect(installerProblems(shown)).toEqual([]);
    // Nothing is lost: the same words, only the line breaks inside a paragraph gone.
    const words = (text) => text.split(/\s+/).filter(Boolean);
    expect(words(shown)).toEqual(words(licence));
    expect(shown).toMatch(/^\s*GNU AFFERO GENERAL PUBLIC LICENSE$/m);
    expect(shown).toMatch(/^\s*0\. Definitions\.$/m);
  });

  it('finds a wrapped paragraph and a non-ASCII character', () => {
    const problems = installerProblems('One paragraph\nwrapped onto two lines.\n\nA dash — here.');
    expect(problems.join('\n')).toMatch(/continues the paragraph/);
    expect(problems.join('\n')).toMatch(/U\+2014/);
  });

  it('is what the bundle is told to show, made before every bundle', () => {
    const conf = JSON.parse(readFileSync(join(ROOT, 'src-tauri', 'tauri.conf.json'), 'utf8'));
    expect(conf.bundle.licenseFile).toBe('../target/installer/LICENSE.txt');
    expect(JSON.stringify(conf.build.beforeBundleCommand)).toMatch(/write-installer-licence\.mjs/);
  });
});
