/**
 * ⛔⛔ **A RELEASE CARRIES WAVELYNE'S REPORT KEY, AND NOTHING EVER PRINTS IT**
 * (owner, 2026-10-01).
 *
 * ▶ Flipcopy's `reportKey`/`buildEnv` tests, here: the key is the keys file's
 * `keys.wavelyne.k1`, it goes into the release build's environment only, a
 * stray one from the shell never does, and a missing or damaged file says so
 * without quoting it. ⚠ Plus what Flipcopy's lib-shaped script did not need:
 * `release-local.mjs` runs at the top level, so the wiring itself — that the
 * `tauri build` gets `buildEnv` and the key is never logged — is read off the
 * script's source.
 */

import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

import { buildEnv, PRODUCT, reportKey } from './lib/reportkey.mjs';

const HEX = 'ab'.repeat(32);

/** `reportKey` of a keys file holding `text` (or none at all). */
function keyOf(text) {
  const dir = mkdtempSync(join(tmpdir(), 'wavelyne-keys-'));
  try {
    const file = join(dir, 'keys.json');
    if (text !== undefined) writeFileSync(file, text);
    return reportKey(file);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

describe("the release's report key", () => {
  it('is Wavelyne’s own slug', () => {
    expect(PRODUCT).toBe('wavelyne');
  });

  it("is the file's keys.wavelyne.k1, as FREALLY_REPORT_KEY takes it", () => {
    const keys = { keys: { wavelyne: { k1: HEX }, flipcopy: { k1: 'cd'.repeat(32) } } };
    expect(keyOf(JSON.stringify(keys))).toEqual({ key: `k1:${HEX}`, why: null });
  });

  it("is never another product's", () => {
    const keys = { keys: { flipcopy: { k1: HEX }, 'midi-master': { k1: HEX } } };
    expect(keyOf(JSON.stringify(keys)).key).toBeNull();
  });

  it('is none — and says why without quoting the file — when it is missing or damaged', () => {
    for (const text of [undefined, `{"keys": {"wavelyne": {"k1": "${HEX}"`, '{"keys": {}}']) {
      const { key, why } = keyOf(text);
      expect(key).toBeNull();
      expect(why).toMatch(/keys\.json/);
      expect(why).not.toContain(HEX);
    }
    for (const k1 of ['not hex', 'ab'.repeat(31), 'ab'.repeat(33)]) {
      expect(keyOf(JSON.stringify({ keys: { wavelyne: { k1 } } })).key, k1).toBeNull();
    }
  });

  it('goes into the build, and a stray one from the shell never does', () => {
    const shell = { PATH: '/bin', FREALLY_REPORT_KEY: 'k1:stray' };
    expect(buildEnv(shell, `k1:${HEX}`)).toEqual({
      PATH: '/bin',
      FREALLY_REPORT_KEY: `k1:${HEX}`,
    });
    expect(buildEnv(shell, null)).toEqual({ PATH: '/bin' });
    expect(shell.FREALLY_REPORT_KEY, 'the shell is left as it was').toBe('k1:stray');
  });
});

describe('release-local.mjs passes it, and never shows it', () => {
  const here = dirname(fileURLToPath(import.meta.url));
  const script = readFileSync(join(here, 'release-local.mjs'), 'utf8');
  /** The script with its comments taken out, so a note cannot answer. */
  const code = script.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '');

  it('reads the key through reportKey and builds through buildEnv', () => {
    expect(code).toMatch(
      /import \{[^}]*\bbuildEnv\b[^}]*\breportKey\b[^}]*\} from '\.\/lib\/reportkey\.mjs'/,
    );
    expect(code).toMatch(/const report = reportKey\(\)/);
    expect(code).toMatch(/const env = buildEnv\(/);
    // ⛔ and that env is the one `tauri build` runs in
    const build = code.slice(code.indexOf("'tauri',"));
    expect(build, 'the tauri build is gone').not.toBe(code);
    expect(build).toMatch(/\],\s*env,\s*\);/);
  });

  it('⛔ never prints, logs or writes the report key', () => {
    const shows = /console\.|writeFileSync|appendFileSync|process\.std(out|err)\.write/;
    for (const line of code.split('\n').filter((line) => shows.test(line))) {
      expect(line, 'a line that shows the key').not.toMatch(/report\.key|FREALLY_REPORT_KEY/);
    }
  });
});
