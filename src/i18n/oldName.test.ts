import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

/**
 * ⛔ The product was renamed Freally Wavelyne on 2026-12-01 (the owner's choice,
 * after a trademark check found a registered mark beside the old name). The
 * rename replaced the old name where it stood alone, and missed it where a
 * language bends a name: a German genitive ("…s eigene Geräte"), a Polish
 * genitive and dative, an English plural. Found on 2026-12-03 by
 * `names Wavelyne where Handscore named itself`. No word a user can read — the
 * app's or the docs site's — carries the old name in any form.
 */
const OLD_NAME = /\bOscillat(?:e|es|ea|eowi|e's)\b/;

function filesUnder(dir: string, pattern: RegExp): string[] {
  return readdirSync(dir, { recursive: true, encoding: 'utf8' })
    .filter((name) => pattern.test(name))
    .map((name) => join(dir, name));
}

describe('⛔ the old product name, in any form', () => {
  const root = join(__dirname, '..', '..');
  const files = [
    ...filesUnder(join(root, 'src', 'i18n'), /\.json$/),
    ...filesUnder(join(root, 'docs', 'i18n'), /\.(json|js)$/),
    join(root, 'docs', 'changelog.html'),
    join(root, 'docs', 'search-index.js'),
  ];

  it('reads the files it means to', () => {
    expect(files.length).toBeGreaterThan(50);
  });

  it('is in none of the words a user reads', () => {
    const found = files.flatMap((file) =>
      readFileSync(file, 'utf8')
        .split('\n')
        .flatMap((line, at) => {
          const hit = OLD_NAME.exec(line);
          return hit ? [`${file.slice(root.length + 1)}:${at + 1}: ${hit[0]}`] : [];
        }),
    );
    expect(found).toEqual([]);
  });
});
