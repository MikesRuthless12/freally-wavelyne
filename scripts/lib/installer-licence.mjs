/**
 * ⛔⛔ **THE LICENCE, AS GNU SERVES IT, AND THE COPY THE INSTALLERS SHOW** (the owner, 2026-12-04:
 * AGPL-3.0-only, with a closed-source commercial licence on request).
 *
 * `LICENSE` is the GNU Affero General Public License, version 3, byte for byte as gnu.org serves
 * it (the fleet's copy, `Havoc Software\tools\agpl\agpl-3.0.txt`). Its lines are hard-wrapped, and
 * Tauri **always** rewrites the licence into RTF for WiX with every source line its own paragraph
 * and ten points of space under it: a line, a gap, a line, a gap, for pages. So the installers are
 * given {@link unwrap}'s copy, written into `target/installer/LICENSE.txt` by
 * `scripts/write-installer-licence.mjs`, Tauri's `beforeBundleCommand`: one licence text in the
 * repository, and every bundle, wherever it is built, shows it readably.
 */

import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

/** The SHA-256 of the GNU AGPL v3's text as gnu.org serves it (LF line endings). */
export const AGPL_SHA256 = '0d96a4ff68ad6d4b6f1f30f713b18d5184912ba8dd389f86aa7710db079abcb0';

/** Where the installers' copy is written, from the repository's root. */
export const INSTALLER_LICENCE = join('target', 'installer', 'LICENSE.txt');

/**
 * Whether `text` is the GNU AGPL v3, byte for byte (a checkout's CRLF folded back to LF).
 *
 * @param {string} text
 */
export function isTheAgpl(text) {
  const bytes = text.replace(/\r\n/g, '\n');
  return createHash('sha256').update(bytes, 'utf8').digest('hex') === AGPL_SHA256;
}

const indent = (line) => line.length - line.trimStart().length;

/**
 * Each paragraph on one line: a line joins the one above it when both carry text at the same
 * indentation. A centred title, a heading or a differently indented line starts its own.
 *
 * @param {string} text
 */
export function unwrap(text) {
  const out = [];
  for (const line of text.replace(/\r\n/g, '\n').split('\n')) {
    const last = out.length - 1;
    if (
      line.trim() !== '' &&
      last >= 0 &&
      out[last].trim() !== '' &&
      indent(line) === indent(out[last])
    ) {
      out[last] = `${out[last].trimEnd()} ${line.trim()}`;
    } else {
      out.push(line.trimEnd());
    }
  }
  return out.join('\n');
}

/**
 * What would make the installers' copy unreadable: a paragraph's second line (Tauri gives it its
 * own gap), or a non-ASCII character (the MSI's template declares code page 1252 over UTF-8).
 *
 * @param {string} text
 * @returns {string[]}
 */
export function installerProblems(text) {
  const lines = text.replace(/\r\n/g, '\n').split('\n');
  const problems = [];
  lines.forEach((line, index) => {
    const offending = [...line].find((character) => character.codePointAt(0) > 0x7f);
    if (offending !== undefined) {
      const code = offending.codePointAt(0).toString(16).toUpperCase().padStart(4, '0');
      problems.push(`line ${index + 1} contains U+${code}, mojibake in the MSI`);
    }
    const previous = lines[index - 1] ?? '';
    if (line.trim() !== '' && previous.trim() !== '' && indent(line) === indent(previous)) {
      problems.push(`line ${index + 1} continues the paragraph on the line above it`);
    }
  });
  return problems;
}

/**
 * Writes the installers' copy of `LICENSE` and answers its path.
 *
 * @param {string} root the repository's root
 */
export function writeInstallerLicence(root) {
  const target = join(root, INSTALLER_LICENCE);
  mkdirSync(join(root, 'target', 'installer'), { recursive: true });
  writeFileSync(target, `${unwrap(readFileSync(join(root, 'LICENSE'), 'utf8'))}\n`, 'ascii');
  return target;
}
