/**
 * ⛔⛔ **ONE CLOCK: NOTHING IN THE TREE KEEPS A SECOND ONE** — TASK-366.
 *
 * ▶ Freally Handscore played its song on a clock of its own —
 * `plugin/src/schedule.rs`: a `Sequencer` on the audio thread, a `ClockShared`
 * of atomics the page polled, a `HostClock` that followed a DAW's, and a tick
 * wrapped by the loop's length, `tick = (pos_beats × 960) mod loop_ticks`.
 * ⛔ **It did not come in.** Everything Handscore's page shows reads Wavelyne's
 * transport (PPQ 960, its 2^16 subticks, its loop and its tempo map): the
 * bridge's `transport_get` and the meter snapshot. A second clock beside it
 * would drift from the first by a little more every bar, and the hands would
 * play a beat off the sound.
 *
 * ⚠ **What this searches for**, in `crates/`, `src/` and `src-tauri/`, comments
 * left out:
 *   1. **Handscore's scheduler by name** — a `Sequencer`, `ClockShared` or
 *      `HostClock` declared anywhere, in Rust or TypeScript;
 *   2. **a schedule of its own** — a file named `schedule` or `sequencer`;
 *   3. **a looping clock** — a tick wrapped by a loop's length with `%` or
 *      `rem_euclid`, the arithmetic of a clock that goes round by itself.
 *      ⚠ Wavelyne's transport wraps by subtracting the loop, never by modulo,
 *      so its own loop is not one.
 *
 * ⛔ **The exceptions are written down, each with its reason** — the shape
 * `check-commands.mjs`' `CALLED_ONLY_BY_RUST` keeps. A new one is a decision,
 * made here where a reader looks for it.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { ROOT, repoPath, walk } from './lib/files.mjs';
import { balancedBody } from './lib/gate.mjs';

/** Where a second clock could be built. */
const TREES = ['crates', 'src', 'src-tauri'];

/** The source files read. */
const SOURCE = /\.(rs|ts|tsx|mjs|js)$/;

/** Handscore's scheduler's types, by name (`plugin/src/schedule.rs`). */
const HANDSCORE_TYPES = ['Sequencer', 'ClockShared', 'HostClock'];

/**
 * ⛔ **The files named `schedule` that are not a clock**, and why.
 */
const SCHEDULES_THAT_KEEP_NO_TIME = {
  'crates/wavelyne-audio/src/schedule.rs':
    'the render-plan handover: it moves a built plan and the tempo map to the audio thread, ' +
    "and keeps no time of its own — the transport's position is `transport.rs`'s alone",
};

/**
 * ⛔ **The loop-wraps that are not a clock**, and why: by file, the class or
 * function whose body may hold them.
 */
const WRAPS_THAT_KEEP_NO_TIME = {
  'src/score/state/transport.ts': {
    within: 'export class VisualClock',
    why:
      "Handscore's visual clock draws Wavelyne's transport BETWEEN its reports, leaning toward " +
      'each one and wrapping where the transport wraps; it schedules nothing and plays nothing',
  },
  // ▶ Phase M3, TASK-371: Handscore's stage, carried into `src/stage/`.
  'src/stage/drums/motion.ts': {
    within: 'export function inLoop',
    why:
      "a pure function of the moment it is handed: the kit's motion reads where a moment of the " +
      'song falls in its loop, to look back across the loop for the strokes before it; the moment ' +
      "itself is the visual clock's, read from Wavelyne's transport",
  },
  'src/stage/spike.ts': {
    within: 'export function fingerPress',
    why:
      "the GPU spike's demonstration — two placeholder hands repeating a five-finger pattern on " +
      "the page's own frame time (Ctrl+Alt+Shift+P) to measure the renderer; it plays no music " +
      'and keeps no song time',
  },
};

/**
 * ⚠ **Whether a file is a test's** — the tests' own simulated transports (the
 * carried `transport.test.ts` runs one to time the visual clock against) are
 * not a clock the product keeps.
 */
const isTest = (path) =>
  /\.(?:test|spec)\.[a-z]+$/.test(path) || /(?:^|\/)(?:tests|test)\//.test(path);

/**
 * `text` with its comments blanked, line structure kept — so a doc comment that
 * QUOTES Handscore's clock is not taken for one — and ⚠ a Rust file's
 * `#[cfg(test)]` items blanked with them, for the reason [[isTest]] gives.
 */
function withoutComments(text) {
  let code = text
    .replace(/\/\*[\s\S]*?\*\//g, (comment) => comment.replace(/[^\n]/g, ' '))
    .replace(/(^|[^:"'])\/\/[^\n]*/g, (_, before) => before);
  const ATTRIBUTE = '#[cfg(test)]';
  for (let at = code.indexOf(ATTRIBUTE); at !== -1; at = code.indexOf(ATTRIBUTE, at + 1)) {
    // ⚠ The item the attribute is on: a `use …;` ends at its semicolon, a
    // `mod tests { … }` at its balanced brace.
    const semicolon = code.indexOf(';', at);
    const brace = code.indexOf('{', at);
    let end;
    if (brace === -1 || (semicolon !== -1 && semicolon < brace)) end = semicolon + 1;
    else {
      const span = bodyOf(code.slice(at), ATTRIBUTE);
      if (span === null) break;
      end = at + span[1] + 1;
    }
    code = code.slice(0, at) + code.slice(at, end).replace(/[^\n]/g, ' ') + code.slice(end);
  }
  return code;
}

/**
 * The braces that follow `head` in `text`, as the offsets of the `{` and of the
 * `}` that balances it — `null` when there is no head, no brace after it, or
 * the brace never closes. ⚠ `balancedBody` (`scripts/lib/gate.mjs`) walks the
 * brackets, as every gate's balanced-block read does.
 */
function bodyOf(text, head) {
  const at = text.indexOf(head);
  if (at === -1) return null;
  const open = text.indexOf('{', at);
  const body = balancedBody(text, open);
  return body === null ? null : [open, open + body.length + 1];
}

/**
 * ⛔ **Every second clock in `files`** (`{ path, text }`, `path` from the
 * repository's root), as `{ path, line, what }`.
 */
export function secondClocks(files) {
  const found = [];
  const declares = new RegExp(
    `\\b(?:struct|enum|trait|type|class|interface)\\s+(${HANDSCORE_TYPES.join('|')})\\b`,
    'g',
  );
  const wraps =
    /(?:%\s*\(?\s*(?:this\.|self\.)?|rem_euclid\(\s*(?:self\.)?)[A-Za-z_]*loop[A-Za-z_]*/gi;
  for (const { path, text } of files) {
    const name = path.split('/').pop() ?? '';
    if (
      /^(?:schedule|sequencer)\.(?:rs|ts|tsx)$/i.test(name) &&
      !(path in SCHEDULES_THAT_KEEP_NO_TIME)
    ) {
      found.push({ path, line: 1, what: `a schedule of its own (${name})` });
    }
    const code = withoutComments(text);
    const lineOf = (offset) => code.slice(0, offset).split('\n').length;
    for (const hit of code.matchAll(declares)) {
      found.push({ path, line: lineOf(hit.index), what: `Handscore's ${hit[1]}` });
    }
    const allowed = WRAPS_THAT_KEEP_NO_TIME[path];
    const span = allowed === undefined ? null : bodyOf(code, allowed.within);
    for (const hit of code.matchAll(wraps)) {
      if (span !== null && hit.index > span[0] && hit.index < span[1]) continue;
      found.push({ path, line: lineOf(hit.index), what: `a looping clock (${hit[0].trim()})` });
    }
  }
  return found;
}

/** @type {{ path: string, text: string }[] | undefined} */
let read;

/**
 * The tree as it is now. ⚠ Walked and read once, for both cases that look at
 * it: every source file under three trees, several hundred milliseconds a time.
 */
function tree() {
  read ??= TREES.flatMap((top) =>
    walk(join(ROOT, top), { match: SOURCE })
      .map(repoPath)
      .filter((path) => !isTest(path))
      .map((path) => ({ path, text: readFileSync(join(ROOT, path), 'utf8') })),
  );
  return read;
}

describe('⛔⛔ one clock (TASK-366)', () => {
  it('finds no second clock anywhere in the tree', () => {
    const files = tree();
    // ⚠ Anti-vacuity: a walk that read nothing must not pass as a clean tree,
    // and Wavelyne's own transport has to have been read for "only one" to mean anything.
    expect(files.length).toBeGreaterThan(500);
    expect(files.some(({ path }) => path === 'crates/wavelyne-audio/src/transport.rs')).toBe(true);
    expect(secondClocks(files)).toEqual([]);
  });

  it('every exception it names is still in the tree', () => {
    const paths = new Set(tree().map(({ path }) => path));
    for (const path of [
      ...Object.keys(SCHEDULES_THAT_KEEP_NO_TIME),
      ...Object.keys(WRAPS_THAT_KEEP_NO_TIME),
    ]) {
      expect(paths.has(path), `${path} is named as an exception and is gone`).toBe(true);
    }
  });

  it('⛔ would see Handscore’s clock, a schedule of its own and a looping tick', () => {
    const found = secondClocks([
      { path: 'crates/wavelyne-app/src/score/clock.rs', text: 'pub struct Sequencer {}\n' },
      { path: 'crates/wavelyne-app/src/score/schedule.rs', text: '' },
      {
        path: 'src/score/state/clock.ts',
        text: 'export class Beat {\n  next(tick: number) {\n    return (tick + 1) % this.loopTicks;\n  }\n}\n',
      },
      {
        path: 'crates/wavelyne-score/src/lessons/clock.rs',
        text: 'fn at(t: u32, loop_ticks: u32) -> u32 { t.rem_euclid(loop_ticks) }\n',
      },
    ]);
    expect(found.map(({ path, what }) => `${path}: ${what}`)).toEqual([
      "crates/wavelyne-app/src/score/clock.rs: Handscore's Sequencer",
      'crates/wavelyne-app/src/score/schedule.rs: a schedule of its own (schedule.rs)',
      'src/score/state/clock.ts: a looping clock (% this.loopTicks)',
      'crates/wavelyne-score/src/lessons/clock.rs: a looping clock (rem_euclid(loop_ticks)',
    ]);
  });

  it('⛔ exempts nothing when the exception’s class has no body after it', () => {
    // ⚠ The class head with no `{` after it: the exemption has no span, so a
    // wrap elsewhere in the file is a clock. ▶ The hand-rolled brace walk began
    // at index -1 here and exempted the file's FIRST block instead.
    expect(
      secondClocks([
        {
          path: 'src/score/state/transport.ts',
          text: 'function next(t: number) {\n  return t % loopTicks;\n}\nexport class VisualClock\n',
        },
      ]).map(({ what }) => what),
    ).toEqual(['a looping clock (% loopTicks)']);
  });

  it('does not take a comment that quotes the old clock, or the visual clock’s own wrap, for a clock', () => {
    expect(
      secondClocks([
        {
          path: 'crates/wavelyne-app/src/score/transport.rs',
          text: '//! Handscore kept a `Sequencer`: tick = pos % loop_ticks.\nfn x() {}\n',
        },
        {
          path: 'src/score/state/transport.ts',
          text: 'export class VisualClock {\n  tick(raw: number) {\n    return raw % this.loopTicks;\n  }\n}\n',
        },
      ]),
    ).toEqual([]);
  });
});
