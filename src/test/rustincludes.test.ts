/**
 * ⛔⛔ **EVERY `include_bytes!` AND `include_str!` POINTS AT A FILE THAT EXISTS.**
 *
 * ▶ **This gate exists because of one line that broke every macOS build and
 * nothing on this machine could see it.** `main.rs`'s native splash held
 * `include_bytes!("../../src/assets/splash/splash-2x.png")`. The splash became a
 * GIF on 2026-09-17, `make-splash-assets.mjs` stopped emitting the PNGs, and the
 * include was left behind.
 *
 * # ⛔ WHY NOTHING CAUGHT IT
 *
 * `include_bytes!` on a missing path is a **hard compile error**, which sounds
 * like the safest possible failure — and it is, on a machine that compiles the
 * line. ⚠ **That one is behind `#[cfg(target_os = "macos")]`.** `cargo build`,
 * `cargo clippy` and `cargo test` on Windows do not compile it *at all*: not
 * type-checked, not name-resolved, not read. The owner develops on Windows, so
 * the whole macOS branch of the product is invisible to every local gate, and
 * the first thing that would have said so is a CI job on a Mac — after the
 * commit, after the push, on a runner.
 *
 * # ⚠ WHY IT IS A TYPESCRIPT TEST OVER RUST SOURCE
 *
 * ⛔ A Rust test could not do this. A test asserting the path exists would be
 * compiled under the same `cfg` as the code it was checking, or it would have to
 * re-type the path — which is the second place that knows the shape, and the
 * thing every gate in this project exists to avoid. ▶ Reading the source as
 * **text** is the only way to see a line the compiler on this machine skips.
 *
 * ⚠ It is deliberately not clever: no `cfg` evaluation, no macro expansion. A
 * relative path in a source file is a path from that file's directory, and
 * `include_bytes!`/`include_str!` resolve exactly that way whatever platform is
 * compiling.
 */

import { existsSync } from 'node:fs';
import { readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';

import { describe, expect, it } from 'vitest';

import { walk } from './files';

const ROOT = resolve(__dirname, '..', '..');

/**
 * The Rust trees this checks.
 *
 * ⚠ `src-tauri` and `crates` — everything in the workspace that compiles. ⛔
 * Named rather than globbed from `Cargo.toml`'s members, because a crate outside
 * the workspace is still a crate whose includes must resolve.
 */
const RUST_DIRS = ['src-tauri/src', 'crates'] as const;

/**
 * Every `include_bytes!("…")` / `include_str!("…")` in the Rust sources.
 *
 * ⚠ **Only a literal path.** `include_str!(concat!(env!("OUT_DIR"), …))` is a
 * build-script artefact that does not exist until `cargo` has run, and asserting
 * on it would fail on a clean checkout for a reason that is not a defect. There
 * are none today; the regex simply cannot match one, which is the honest way to
 * exclude it.
 */
function includes(): { file: string; macro: string; path: string }[] {
  const found: { file: string; macro: string; path: string }[] = [];
  for (const dir of RUST_DIRS) {
    for (const file of walk(join(ROOT, dir))) {
      if (!file.endsWith('.rs')) continue;
      const source = readFileSync(file, 'utf8');
      for (const match of source.matchAll(/\binclude_(bytes|str)!\s*\(\s*"([^"]+)"\s*\)/g)) {
        found.push({ file, macro: `include_${match[1] ?? ''}!`, path: match[2] ?? '' });
      }
    }
  }
  return found;
}

describe('every compile-time include resolves', () => {
  it('⛔ finds includes to check at all', () => {
    // ⛔ The canary. A regex that stopped matching would make every assertion
    // below run over an empty list and report green — which is the failure mode
    // this project has recorded fifteen times and is not repeating in its own
    // test suite.
    expect(includes().length).toBeGreaterThanOrEqual(5);
  });

  it('⛔⛔ points every include at a file that is really there', () => {
    const missing = includes()
      .filter((entry) => !existsSync(resolve(dirname(entry.file), entry.path)))
      .map(
        (entry) =>
          `${relative(ROOT, entry.file).replace(/\\/g, '/')} — ${entry.macro}("${entry.path}")`,
      );

    expect(
      missing,
      'these Rust includes name a file that does not exist:\n  ' +
        missing.join('\n  ') +
        '\nEach one is a hard compile error on whatever platform compiles that line — ' +
        'which may not be this one.',
    ).toEqual([]);
  });
});
