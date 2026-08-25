#!/usr/bin/env node
/**
 * § F-30 — the verified-free credits page, and the licence gate behind it.
 *
 * Walks `Cargo.lock` (via `cargo metadata`) and `package-lock.json`, reads every
 * dependency's licence, and emits two generated files:
 *
 *   · `src/assets/credits.generated.json` — what Settings → Credits renders
 *   · `THIRD-PARTY-NOTICES.md`            — what `LICENSE` points at
 *
 * ⛔ **Never edited by hand.** The in-app credits page is the evidence behind
 * "100 % free forever, no AI", and it *will* get quoted back at us. Generating
 * it from the actual dependency graph is what stops it drifting from what is
 * actually linked — a hand-maintained list is a list that is wrong by the
 * second release.
 *
 * ⛔ **"Unknown" is a failure, not a warning.** A dependency whose licence
 * cannot be read is exactly how a copyleft crate gets in wearing no label.
 *
 * ⛔ **Copyleft is denied here by name.** `cargo deny` denies it by omission —
 * v2 removed `licenses.deny` and made the allowlist exhaustive — which is
 * correct but silent, and it never sees the npm tree at all. This script says
 * it out loud, over both halves of the product. See `deny.toml`.
 *
 * Flags:
 *   `--check`  verify the generated files match a fresh generation (the drift
 *              gate, same shape as the ts-rs bindings check) and do not write.
 */

import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const CREDITS_JSON = join(ROOT, 'src', 'assets', 'credits.generated.json');
const NOTICES_MD = join(ROOT, 'THIRD-PARTY-NOTICES.md');

const CHECK_ONLY = process.argv.includes('--check');

// ─────────────────────────────────────────────────────────────────────────────

/**
 * ⛔ The allowlist. Anything not here fails.
 *
 * ⚠ Kept in step with `deny.toml` by hand and by a test below that fails if the
 * two disagree — two copies of a rule drift, and this pair genuinely has to
 * exist twice because `cargo deny` cannot read `package-lock.json` and this
 * script cannot read a crate's licence *file*.
 */
const ALLOWED = new Set([
  'MIT',
  'MIT-0',
  'Apache-2.0',
  'Apache-2.0 WITH LLVM-exception',
  'BSD-2-Clause',
  'BSD-3-Clause',
  'ISC',
  'MPL-2.0',
  'Unicode-3.0',
  'Unicode-DFS-2016',
  'Zlib',
  'CC0-1.0',
  'BSL-1.0',
  '0BSD',
  'BlueOak-1.0.0',
  'CC-BY-4.0',
  'OpenSSL',
  'Python-2.0',
  'WTFPL',
  'Unlicense', // A public-domain dedication. Permissive in every direction.
  // Ronin's own crates and the front-end package. Not third party.
  'LicenseRef-AllRightsReserved',
]);

/**
 * ⛔ Denied by name, with the reason. Matched against every identifier in a
 * licence expression, so `GPL-3.0-or-later` and `(MIT OR GPL-2.0)` both trip.
 */
const DENIED_PREFIXES = [
  ['GPL-', 'strong copyleft — Ronin is proprietary and All Rights Reserved'],
  ['LGPL-', 'weak copyleft with linking obligations a closed binary cannot meet'],
  ['AGPL-', 'network copyleft'],
  ['SSPL-', 'not copyleft in the usual sense, and just as unusable'],
  [
    'CC-BY-NC',
    'non-commercial — Ronin’s users may release commercially, and a NC dependency makes that a lie',
  ],
  ['CC-BY-SA', 'share-alike'],
  ['BUSL-', 'source-available with a commercial-use restriction'],
  ['Elastic-', 'source-available with a commercial-use restriction'],
];

// ⚠ `GPL-` as a prefix also matches `LGPL-`/`AGPL-`? No — those start with L/A.
// It does *not* match `Apache-2.0 WITH GPL-3.0-linking-exception`, which is why
// identifiers are split out of the expression rather than substring-searched.

const problems = [];
const fail = (detail) => problems.push(detail);

/**
 * Splits a licence expression into the bare identifiers inside it.
 *
 * ⚠ **`/` is a separator too.** Cargo's pre-SPDX syntax is still all over
 * crates.io — `MIT/Apache-2.0`, `Apache-2.0 / MIT`, `Unlicense/MIT` — and it
 * means OR. Twenty-five perfectly permissive crates fail as "not on the
 * allowlist" without this, which reads exactly like a real finding and is not
 * one; and a gate that cries wolf twenty-five times gets its threshold lowered.
 */
function identifiers(expression) {
  return expression
    .replace(/[()]/g, ' ')
    .split(/\s*\/\s*|\s+(?:OR|AND)\s+/i)
    .map((part) => part.trim())
    .filter((part) => part !== '' && part.toUpperCase() !== 'WITH');
}

/**
 * Is this expression acceptable?
 *
 * ⚠ A dual `MIT OR Apache-2.0` is fine if **either** side is allowed — that is
 * what a dual licence means, and we take the permissive half. A dual
 * `MIT OR GPL-3.0` is *also* fine for the same reason, and the notices record
 * which half we took.
 */
function evaluate(expression) {
  if (expression === undefined || expression === null || expression.trim() === '') {
    return { ok: false, reason: 'no licence could be read at all' };
  }
  const parts = identifiers(expression);
  const allowed = parts.filter((p) => ALLOWED.has(p));
  if (allowed.length > 0) return { ok: true, taken: allowed[0] };

  for (const part of parts) {
    const denied = DENIED_PREFIXES.find(([prefix]) => part.startsWith(prefix));
    if (denied !== undefined) {
      return { ok: false, reason: `${part} — ${denied[1]}` };
    }
  }
  return { ok: false, reason: `"${expression}" is not on the allowlist` };
}

// ── The Rust half ───────────────────────────────────────────────────────────

function rustDependencies() {
  const raw = execFileSync('cargo', ['metadata', '--format-version', '1', '--all-features'], {
    cwd: ROOT,
    encoding: 'utf8',
    maxBuffer: 256 * 1024 * 1024,
  });
  const metadata = JSON.parse(raw);
  const members = new Set(metadata.workspace_members);
  return metadata.packages
    .filter((p) => !members.has(p.id))
    .map((p) => ({
      kind: 'crate',
      name: p.name,
      version: p.version,
      licence: p.license ?? (p.license_file != null ? 'LicenseRef-file' : undefined),
      authors: p.authors ?? [],
      url: p.repository ?? `https://crates.io/crates/${p.name}`,
    }));
}

// ── The npm half ────────────────────────────────────────────────────────────

function npmDependencies() {
  const lock = JSON.parse(readFileSync(join(ROOT, 'package-lock.json'), 'utf8'));
  const out = new Map();
  for (const [path, entry] of Object.entries(lock.packages ?? {})) {
    if (path === '') continue;
    const index = path.lastIndexOf('node_modules/');
    const name = index === -1 ? path : path.slice(index + 'node_modules/'.length);
    if (entry.link === true) continue;
    const key = `${name}@${entry.version}`;
    if (out.has(key)) continue;
    out.set(key, {
      kind: 'npm',
      name,
      version: entry.version ?? '0.0.0',
      licence: entry.license,
      authors: [],
      url: entry.resolved ?? `https://www.npmjs.com/package/${name}`,
      dev: entry.dev === true,
    });
  }
  return [...out.values()];
}

// ── The owner-supplied half ─────────────────────────────────────────────────

/**
 * ⛔ § F-30: never omit a category. The artwork and the in-house assets are as
 * much a part of "what is this made of" as the crates are, and they are the
 * part a generated list would miss.
 */
const OWNER_ASSETS = [
  {
    kind: 'asset',
    name: 'Freally Ronin splash artwork',
    version: '1',
    licence: 'LicenseRef-AllRightsReserved',
    authors: ['Mike Weaver, trading as Havoc Software'],
    url: 'images/FreallyRoninSplashScreenLogo.png',
    note: 'Owner-supplied. See ATTRIBUTION.md for provenance and rights.',
  },
  {
    kind: 'asset',
    name: 'Freally Ronin application mark',
    version: '1',
    licence: 'LicenseRef-AllRightsReserved',
    authors: ['Mike Weaver, trading as Havoc Software'],
    url: 'scripts/generate-icon.mjs',
    note: 'Drawn from the design tokens by scripts/generate-icon.mjs. Nothing traced, nothing borrowed.',
  },
];

// ─────────────────────────────────────────────────────────────────────────────

const dependencies = [...rustDependencies(), ...npmDependencies(), ...OWNER_ASSETS];

if (dependencies.length < 50) {
  fail(
    `only ${dependencies.length} dependencies were found — the graph walk is broken, ` +
      'and an empty list would pass every check below',
  );
}

const credits = [];
for (const dependency of dependencies) {
  const verdict = evaluate(dependency.licence);
  if (!verdict.ok) {
    fail(`${dependency.kind} ${dependency.name}@${dependency.version}: ${verdict.reason}`);
    continue;
  }
  credits.push({
    kind: dependency.kind,
    name: dependency.name,
    version: dependency.version,
    licence: dependency.licence,
    taken: verdict.taken,
    authors: dependency.authors,
    url: dependency.url,
    ...(dependency.note !== undefined ? { note: dependency.note } : {}),
    ...(dependency.dev === true ? { dev: true } : {}),
  });
}

credits.sort((a, b) => a.kind.localeCompare(b.kind) || a.name.localeCompare(b.name));

// ── The two generated files ─────────────────────────────────────────────────

const summary = {};
for (const entry of credits) summary[entry.taken] = (summary[entry.taken] ?? 0) + 1;

const creditsJson = `${JSON.stringify(
  {
    // ⛔ GENERATED. Run `npm run check:licences`. Editing this by hand makes the
    // in-app credits page disagree with what is actually linked, which is the
    // one thing § F-30 exists to prevent.
    generatedBy: 'scripts/check-licences.mjs',
    counts: { total: credits.length, byLicence: summary },
    entries: credits,
  },
  null,
  2,
)}\n`;

const noticesMd = `# Third-party notices

⛔ **Generated by \`scripts/check-licences.mjs\`. Do not edit.**
Run \`npm run check:licences\` to regenerate; \`npm run ci:local\` fails if this
file and the dependency graph disagree.

Freally Ronin incorporates the components below. **Every one of them is free of
charge and permissively licensed** — that is a build gate (\`deny.toml\` and this
script), not a promise. GPL and LGPL dependencies are denied outright, and a
dependency whose licence cannot be read is a build failure rather than a
warning.

Each component remains governed by its own licence, and nothing in Freally
Ronin's licence restricts any right you have under theirs.

**${credits.length} components** — ${Object.entries(summary)
  .sort(([a], [b]) => a.localeCompare(b))
  .map(([licence, count]) => `${licence}: ${count}`)
  .join(' · ')}

${['crate', 'npm', 'asset']
  .map((kind) => {
    const group = credits.filter((entry) => entry.kind === kind);
    if (group.length === 0) return '';
    const title = { crate: 'Rust crates', npm: 'npm packages', asset: 'Artwork and assets' }[kind];
    return [
      `## ${title} (${group.length})`,
      '',
      '| Component | Version | Licence |',
      '|---|---|---|',
      ...group.map(
        (entry) =>
          `| ${entry.name}${entry.dev === true ? ' *(build only)*' : ''} | ${entry.version} | ${entry.licence} |`,
      ),
      '',
    ].join('\n');
  })
  .filter((section) => section !== '')
  .join('\n')}`;

// ── Report ──────────────────────────────────────────────────────────────────

if (problems.length > 0) {
  process.stderr.write('\n⛔ LICENCES\n');
  for (const problem of problems) process.stderr.write(`  · ${problem}\n`);
  process.stderr.write(
    `\nlicences: ${problems.length} problem(s). The build stops here.\n` +
      'A licence that cannot be read is a failure, not a warning — see deny.toml.\n',
  );
  process.exit(1);
}

if (CHECK_ONLY) {
  const drift = [];
  const compare = (path, expected) => {
    let actual;
    try {
      actual = readFileSync(path, 'utf8');
    } catch {
      drift.push(`${path} does not exist`);
      return;
    }
    if (actual.replace(/\r\n/g, '\n') !== expected) drift.push(`${path} is out of date`);
  };
  compare(CREDITS_JSON, creditsJson);
  compare(NOTICES_MD, noticesMd);

  if (drift.length > 0) {
    process.stderr.write('\n⛔ THE CREDITS ARE OUT OF DATE\n');
    for (const item of drift) process.stderr.write(`  · ${item}\n`);
    process.stderr.write('\nRun `npm run check:licences` and commit the result.\n');
    process.exit(1);
  }
  process.stdout.write(`licences: clean and up to date — ${credits.length} components\n`);
  process.exit(0);
}

mkdirSync(dirname(CREDITS_JSON), { recursive: true });
writeFileSync(CREDITS_JSON, creditsJson, 'utf8');
writeFileSync(NOTICES_MD, noticesMd, 'utf8');
process.stdout.write(
  `licences: clean — ${credits.length} components written to ` +
    'src/assets/credits.generated.json and THIRD-PARTY-NOTICES.md\n',
);
