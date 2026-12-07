#!/usr/bin/env node
/**
 * ⛔ **`npm audit`, high and above — with one advisory allowed, by name** (the
 * owner, 2026-10-25). It is `npm audit --audit-level=high` with a single
 * exception, so every other high or critical finding still fails `ci:local`:
 *
 *   - an advisory is identified by its GHSA id, never by package, so a second
 *     advisory on the same package is not covered;
 *   - a package that is vulnerable only *through* another (`via` a package
 *     name) carries no advisory of its own and is judged by that one;
 *   - an allowance the audit no longer finds is named, so it is taken out.
 *
 *   node scripts/check-npm-audit.mjs
 */

import { exit } from 'node:process';

import { ROOT } from './lib/files.mjs';
import { isMain } from './lib/playbook.mjs';
import { launch } from './lib/spawn.mjs';

/**
 * Each advisory let through, with why. ⛔ Add one only on the owner's word.
 */
export const ALLOWED = {
  // zod 3 — memory exhaustion validating an oversized constrained collection.
  // It comes in only through Reticle (`@reticlehq/*`, devDependencies: the
  // agent testing tool, never in a build), which requires zod ^3, and no zod 3
  // release fixes it. Forcing zod 4 breaks Reticle (its one-argument
  // `z.record`). The owner chose to allow it, 2026-10-25.
  'GHSA-mrhx-c7xc-m3w5':
    'zod 3, a dev-only dependency of Reticle; denial of service only; no zod 3 fix exists',
};

const BLOCKING = new Set(['high', 'critical']);

/** The GHSA id at the end of an advisory's URL, or its URL when it has none. */
const ghsaOf = (advisory) => /GHSA-[\w-]+$/.exec(advisory.url ?? '')?.[0] ?? advisory.url;

/** Every advisory in a `npm audit --json` report, once each. */
function advisories(report) {
  const found = new Map();
  for (const vulnerability of Object.values(report.vulnerabilities ?? {})) {
    for (const via of vulnerability.via ?? []) {
      if (typeof via !== 'object' || via === null) continue;
      const ghsa = ghsaOf(via);
      if (!found.has(ghsa)) found.set(ghsa, { ghsa, ...via });
    }
  }
  return [...found.values()];
}

/** The high and critical advisories that are not allowed, in report order. */
export const blocking = (report, allowed = ALLOWED) =>
  advisories(report).filter((hit) => BLOCKING.has(hit.severity) && !(hit.ghsa in allowed));

/** The allowances the report no longer holds. */
export function stale(report, allowed = ALLOWED) {
  const present = new Set(advisories(report).map((hit) => hit.ghsa));
  return Object.keys(allowed).filter((ghsa) => !present.has(ghsa));
}

function check() {
  // ⚠ `npm audit` exits non-zero whenever it finds anything, so the exit code
  // says nothing here; the JSON does.
  const run = launch('npm', ['audit', '--json'], {
    cwd: ROOT,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });
  let report;
  try {
    report = JSON.parse(run.stdout);
  } catch {
    console.error(`check-npm-audit: npm audit gave no report:\n${run.stderr || run.stdout}`);
    exit(1);
  }
  if (report.error) {
    console.error(`check-npm-audit: npm audit failed: ${JSON.stringify(report.error)}`);
    exit(1);
  }
  const found = blocking(report);
  for (const ghsa of stale(report))
    console.log(`check-npm-audit: ${ghsa} is no longer found — take it out of ALLOWED`);
  if (found.length > 0) {
    console.error(
      `check-npm-audit: ${found.length} high or critical advisory(ies):\n  · ${found
        .map((hit) => `${hit.name}: ${hit.title} (${hit.severity}, ${hit.ghsa})`)
        .join('\n  · ')}`,
    );
    exit(1);
  }
  const allowed = Object.keys(ALLOWED).filter((ghsa) => !stale(report).includes(ghsa));
  console.log(
    `check-npm-audit: nothing high or critical${allowed.length ? ` (allowed: ${allowed.join(', ')})` : ''}`,
  );
}

if (isMain(import.meta.url)) check();
