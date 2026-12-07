/**
 * ⛔⛔ **`e2e/app/coverage.json` IN ITS SHAPE — TASK-319A.** Every rule of
 * `check-app-coverage.mjs` watched failing on a small planted tree: a duplicate
 * id, an entry with no task, a malformed id, and a feature a ticked PART M task
 * names that the list left off. ⚠ The private roadmap is gitignored, so the
 * planted trees carry one of their own where a rule needs it.
 */

import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { afterEach, describe, expect, it } from 'vitest';

import { AREAS, problemsOf } from './check-app-coverage.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

/** Enough features to clear the floor, one area each in turn, and the one the roadmap names. */
const FEATURES = [
  ...Array.from({ length: 210 }, (_, at) => ({
    id: `${AREAS[at % AREAS.length]}.feature-${at}`,
    name: `Feature ${at}`,
    specs: [],
    tasks: ['TASK-045'],
  })),
  { id: 'shell.cursor', name: 'The fleet cursor', specs: [], tasks: ['TASK-339'] },
];

const ROADMAP = [
  '# PART I — THE BUILD PLAN',
  '',
  '- [x] **TASK-045** — The timeline. Its spec `@arrange.not-in-part-m` is not PART M’s.',
  '',
  '# PART M — THE MERGE',
  '',
  '- [x] **TASK-339** — **THE FLEET CURSOR.**',
  '  Verify: the release window over CDP (`@shell.cursor`’s spec written in Phase MR)',
  '',
  '- [ ] **TASK-340** — Toggles (`@shell.not-yet`, a task not ticked yet).',
  '',
  '- [x] **TASK-341** — The areas, by their wildcards: `@arrange.*`, `@clips.*`; a mail: x@y.com.',
  '',
  '# PART II — POST-1.0 BUILDS',
  '',
  '- [x] **TASK-500** — Later (`@shell.post-one`).',
  '',
].join('\n');

const roots = [];
afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

/** A tree with a coverage list made from `features`, and the roadmap unless it is `null`. */
function tree(features = FEATURES, roadmap = ROADMAP) {
  const root = mkdtempSync(join(tmpdir(), 'app-coverage-'));
  roots.push(root);
  const files = {
    'e2e/app/coverage.json': JSON.stringify({ $comment: ['x'], features }),
    ...(roadmap === null ? {} : { 'docs/product-roadmap.md': roadmap }),
  };
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return root;
}

const with_ = (change) => FEATURES.map((feature, at) => (at === 3 ? change(feature) : feature));

describe('check-app-coverage', () => {
  it('passes a well-formed list, with the roadmap and without it', () => {
    expect(problemsOf(tree()).problems).toEqual([]);
    const absent = problemsOf(tree(FEATURES, null));
    expect(absent.problems).toEqual([]);
    // ⚠ Said, never passed over: CI has no roadmap.
    expect(absent.notes.join('\n')).toMatch(/private roadmap is not in this checkout/);
  });

  it('⛔⛔ fails a duplicate id', () => {
    const twice = [...FEATURES, { ...FEATURES[7], name: 'Again' }];
    expect(problemsOf(tree(twice)).problems).toContain(`${FEATURES[7].id}: the id is used twice`);
  });

  it('⛔⛔ fails an entry with no task, or no name', () => {
    expect(problemsOf(tree(with_((f) => ({ ...f, tasks: [] })))).problems).toContain(
      `${FEATURES[3].id}: no task built it (tasks is empty)`,
    );
    // ⚠ And with no `tasks` key at all, as a typo (`task`) would leave it.
    const untasked = { ...FEATURES[3] };
    delete untasked.tasks;
    expect(problemsOf(tree(with_(() => untasked))).problems).toContain(
      `${FEATURES[3].id}: no task built it (tasks is empty)`,
    );
    expect(problemsOf(tree(with_((f) => ({ ...f, name: ' ' })))).problems).toContain(
      `${FEATURES[3].id}: no name`,
    );
  });

  it('⛔ fails an id that is not <area>.<feature>, or an area nobody declared', () => {
    for (const id of [
      'Shell.Window',
      'shell',
      'shell.big window',
      'shel.window',
      // ⚠ A further part is a word like the feature's, never empty or spaced (TASK-373).
      'shell.window.',
      'shell..window',
      'shell.window.Top',
      'shell.window.big top',
      'shell.window.-top',
    ]) {
      const problems = problemsOf(tree(with_((f) => ({ ...f, id })))).problems.join('\n');
      expect(problems, id).toMatch(new RegExp(`${id.replace(/\./g, '\\.')}: `));
    }
  });

  it('passes an id with further .<part>s, as the roadmap names them (TASK-373: @stage.piano.grand)', () => {
    for (const id of ['shell.window.top', 'stage.piano.honky-tonk', 'stage.view.left-hand.close']) {
      expect(problemsOf(tree(with_((f) => ({ ...f, id })))).problems, id).toEqual([]);
    }
  });

  it('passes a four-digit task the roadmap has (TASK-1343, the roadmap past TASK-999)', () => {
    const roadmap = `${ROADMAP}
- [ ] **TASK-1343** — Accessibility, really good.
`;
    expect(
      problemsOf(
        tree(
          with_((f) => ({ ...f, tasks: ['TASK-1343'] })),
          roadmap,
        ),
      ).problems,
    ).toEqual([]);
  });

  it('⛔ fails a task that is no task id, or one the roadmap does not have', () => {
    expect(problemsOf(tree(with_((f) => ({ ...f, tasks: ['T-45'] })))).problems).toContain(
      `${FEATURES[3].id}: "T-45" is not a task id`,
    );
    expect(problemsOf(tree(with_((f) => ({ ...f, tasks: ['TASK-999'] })))).problems).toContain(
      `${FEATURES[3].id}: TASK-999 is in no task of the roadmap`,
    );
    // ⚠ With no roadmap there is nothing to look a task up in, and that is said.
    expect(
      problemsOf(
        tree(
          with_((f) => ({ ...f, tasks: ['TASK-999'] })),
          null,
        ),
      ).problems,
    ).toEqual([]);
  });

  it('⛔ fails specs that are not a list of spec files', () => {
    expect(problemsOf(tree(with_((f) => ({ ...f, specs: 'a.spec.ts' })))).problems).toContain(
      `${FEATURES[3].id}: specs is not a list of e2e/app/*.spec.ts names`,
    );
  });

  it('⛔⛔ fails a feature a TICKED PART M task names that the list left off', () => {
    const without = FEATURES.filter((f) => f.id !== 'shell.cursor');
    expect(problemsOf(tree(without)).problems).toEqual([
      'TASK-339 is ticked and names @shell.cursor, which coverage.json does not list',
    ]);
  });

  it('⛔ fails a roadmap whose PART M it cannot find, rather than checking nothing', () => {
    const problems = problemsOf(tree(FEATURES, ROADMAP.replace('# PART M', '# PART X'))).problems;
    expect(problems.join('\n')).toMatch(/PART M/);
  });

  it('⛔ fails a list too short to be the whole app', () => {
    expect(problemsOf(tree(FEATURES.slice(0, 20))).problems.join('\n')).toMatch(/only 20 features/);
  });

  it('⛔⛔ passes this repository’s own list', () => {
    const { problems, count } = problemsOf(ROOT);
    expect(problems).toEqual([]);
    expect(count).toBeGreaterThan(250);
  });
});
