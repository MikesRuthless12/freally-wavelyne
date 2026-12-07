/**
 * ⛔⛔ **EVERY GATE `ci-local.mjs` DEFINES RUNS SOMEWHERE ON CI, OR SAYS WHY NOT.**
 *
 * ▶ `.github/workflows/ci.yml`'s header says it plainly: *"every job below runs
 * `scripts/ci-local.mjs`, selecting its share with `--only=`. It does NOT
 * re-list the commands."* ⛔ That is two places that have to agree — a list of
 * gates here, and four hand-typed strings there — with nothing between them.
 *
 * ▶ **They had drifted.** `relay-kinds` (*"the wire verbs match across the
 * seam"*) and `licence` (*"installer licence shape"*) were in **no** job's
 * share and in no documented exclusion. So a Rust relay kind added without its
 * TypeScript twin, or a re-wrapped `LICENSE` shipping as mojibake inside the
 * installer, went green on every push. Found by review on 2026-09-17.
 *
 * # ⚠ WHY THIS READS THE FILES AS TEXT
 *
 * ⛔ **`ci-local.mjs` runs CI at import time.** A test that imported it to read
 * `GATES` would run the entire suite — compilers, browsers, `cargo deny` — once
 * per vitest worker. ▶ Found by doing exactly that. So both files are parsed as
 * source, which is the same thing `rustincludes.test.ts` does and for the same
 * reason: what is being checked is what the file *says*, not what it does.
 */

import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const RUNNER = readFileSync(join(ROOT, 'scripts', 'ci-local.mjs'), 'utf8');
const WORKFLOW = readFileSync(join(ROOT, '.github', 'workflows', 'ci.yml'), 'utf8');

/** Every gate id the runner defines, in the order it defines them. */
function gates() {
  return [...RUNNER.matchAll(/^\s*\{?\s*id: '([a-z0-9-]+)'/gm)].map((match) => match[1] ?? '');
}

/** Every gate id named by some `--only=` in the workflow. */
function selected() {
  return new Set(
    [...WORKFLOW.matchAll(/--only=([a-z0-9,-]+)/g)].flatMap((match) => (match[1] ?? '').split(',')),
  );
}

/**
 * The ids inside `NOT_ON_CI`, with the reason each one carries.
 *
 * ⚠ Parsed from the object's own text between its braces, so a key added
 * without a reason — or with an empty one — is visible here rather than being a
 * silent exemption.
 */
function excused() {
  const body = /export const NOT_ON_CI = \{([\s\S]*?)\n\};/.exec(RUNNER)?.[1] ?? '';
  const out = new Map();
  for (const match of body.matchAll(/^\s*'?([a-z0-9-]+)'?:\s*\n?\s*'([^']*)'/gm)) {
    out.set(match[1] ?? '', match[2] ?? '');
  }
  return out;
}

describe('CI runs every gate this repository defines', () => {
  it('⛔ finds gates, selections and exclusions at all', () => {
    // ⛔ The canary. Any of these three regexes going quiet would make every
    // assertion below compare two empty sets and report green — which is the
    // failure this whole file exists to catch, turned on itself.
    expect(gates().length, 'no gate ids were parsed out of ci-local.mjs').toBeGreaterThan(15);
    expect(selected().size, 'no --only= selections were parsed out of ci.yml').toBeGreaterThan(8);
    expect(excused().size, 'NOT_ON_CI parsed as empty').toBeGreaterThan(0);
  });

  it('⛔⛔ leaves no gate unselected and unexplained', () => {
    const covered = selected();
    const reasons = excused();
    const orphans = gates().filter((id) => !covered.has(id) && !reasons.has(id));

    expect(
      orphans,
      `these gates run in \`npm run ci:local\` and NOWHERE on CI:\n  ${orphans.join('\n  ')}\n` +
        "Add each to a job's `--only=` in .github/workflows/ci.yml, or to `NOT_ON_CI` " +
        'in scripts/ci-local.mjs with the reason it stays local.',
    ).toEqual([]);
  });

  it('⚠ gives every exclusion a reason somebody can read', () => {
    for (const [id, reason] of excused()) {
      expect(reason.trim().length, `NOT_ON_CI.${id} has no reason`).toBeGreaterThan(20);
    }
  });

  /**
   * ⛔ **And the exclusion list stays honest in the other direction.**
   *
   * ⚠ A gate that is excused *and* selected means the reason beside it is a
   * sentence about something that is no longer true — and the next person to
   * read it makes a decision on it.
   */
  it('⛔ excuses no gate that CI actually runs', () => {
    const covered = selected();
    const both = [...excused().keys()].filter((id) => covered.has(id));
    expect(
      both,
      `NOT_ON_CI still explains why these do not run on CI, but ci.yml selects them: ${both.join(', ')}`,
    ).toEqual([]);
  });

  /**
   * ⚠ **Every `--only=` names something that exists.** The runner already
   * refuses an unknown id at run time — see its own note on why a selection
   * matching nothing must never look like a pass — but that only fires on a
   * runner. This fires here.
   */
  it('⚠ names no gate that does not exist', () => {
    const known = new Set(gates());
    const missing = [...selected()].filter((id) => !known.has(id));
    expect(
      missing,
      `ci.yml selects gates that ci-local.mjs does not define: ${missing.join(', ')}`,
    ).toEqual([]);
  });
});
