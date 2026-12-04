#!/usr/bin/env node
/**
 * ⛔⛔ **THE FLAGSHIP REGISTER, COUNTED — NOT ASSERTED** (TASK-602; PRD FR-192;
 * `build-prompts-guide.md` § F-39, § F-40).
 *
 * The owner's standard (2026-10-31): every stock device as good as the most
 * famous plugin of its kind, matching **every feature** of it, its factory
 * library **as large as the reference's**. A count somebody typed and nobody can
 * trace is an assertion; this gate makes it a measurement with a date and a
 * source, and holds the roster to it.
 *
 * What it reads:
 *
 * - `docs/flagship-register.json` — ⛔ PRIVATE (gitignored): the references by
 *   name, their versions, feature lists and preset counts. On a public clone it
 *   is absent and the gate says so and stops, as `check-docs-site.mjs` does for
 *   the private roadmap; `ci:linux` rsyncs the working tree, so it runs there.
 * - `crates/wavelyne-dsp/src/registry.rs` — the roster (`type_id` of every
 *   `DeviceSpec` in `ALL`).
 * - the never-use list (TASK-603), private for good since 2026-12-04: it lives in the owner's
 *   `freally-private-docs` and is read from there (`lib/private-docs.mjs`).
 * - `crates/wavelyne-dsp/presets/<type_id>.toml` — each device's factory
 *   library (TASK-604), counted by its `[[preset]]` tables.
 *
 * What fails:
 *
 * 1. a device on the roster with no row in `devices`, or a row naming a device
 *    the roster has not got (a `new:` device of a phase not yet built excepted);
 * 2. a device row with neither a reference that names it nor a `median` and a
 *    `why` — *"a reference, or no reference: the category's median count"*;
 * 3. a reference row naming a device that is not in `devices`, a phase that is
 *    not one of `phases` (or `none` without a `gap`), or a never-use name that is
 *    not in the never-use list (the two halves drifting apart);
 * 4. for every row of a phase up to `closing`: a version, a feature list and a
 *    preset count **each with a date (YYYY-MM-DD) and a source** — ⛔ *a count
 *    with no date fails*; every feature with a status and what answers it;
 * 5. with `--closeout`, for the closing phase (every phase from `closingFrom`
 *    through `closing`, when one closeout closes several): every feature `built` with the
 *    test that proves it, or a `gap` / `in-house model` with its reason; every
 *    new device on the roster; every primary reference's count **met** by its
 *    device's factory library.
 *
 * Usage: `node scripts/check-flagship-register.mjs [--closeout]`
 */

import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { DENYLIST } from './check-clean-room.mjs';
import { ROOT } from './lib/files.mjs';
import { reportByCategory } from './lib/gate.mjs';
import { denylistAbsent } from './lib/private-docs.mjs';

/** Where the private register lives. */
export const REGISTER = join(ROOT, 'docs', 'flagship-register.json');
/** The roster. */
export const REGISTRY = join(ROOT, 'crates', 'wavelyne-dsp', 'src', 'registry.rs');
/** Each device's factory library. */
export const PRESETS = join(ROOT, 'crates', 'wavelyne-dsp', 'presets');

/** What a feature's status may be. */
const STATUSES = new Set(['planned', 'built', 'gap', 'in-house model']);
/** A date, written as the register writes it. */
const DATE = /^\d{4}-\d{2}-\d{2}$/;

/**
 * ⛔ **Every `type_id` in the roster** — the `DeviceSpec` literals' own field,
 * indented as rustfmt indents a struct literal in `ALL`. ⚠ Read from the source
 * rather than a build: this gate runs before cargo has.
 *
 * @param {string} source `registry.rs`
 * @returns {string[]}
 */
export function rosterOf(source) {
  return [...source.matchAll(/^ {8}type_id: "([a-z0-9_]+)",$/gm)].map((m) => m[1]);
}

/**
 * How many factory presets a library file holds: its `[[preset]]` tables.
 *
 * @param {string} toml
 * @returns {number}
 */
export function presetCountOf(toml) {
  return [...toml.matchAll(/^\[\[preset\]\]\s*$/gm)].length;
}

/**
 * Whether a phase is counted: one of the register's `phases`, and not after
 * the one it is `closing`.
 *
 * @param {any} register the parsed register
 * @returns {(phase: string) => boolean}
 */
function countedIn(register) {
  const phases = Array.isArray(register.phases) ? register.phases : [];
  const closing = phases.indexOf(register.closing);
  return (phase) => {
    const at = phases.indexOf(phase);
    return at !== -1 && at <= closing;
  };
}

/**
 * @typedef {{ category: string, detail: string }} Problem
 */

/**
 * ⛔ **Everything wrong with the register**, as problems by category. Pure: the
 * caller reads the files, so the tests can plant every failure.
 *
 * @param {object} input
 * @param {any} input.register the parsed register
 * @param {string[]} input.roster every `type_id` on the roster
 * @param {Set<string>} input.marks every mark in the never-use list
 * @param {(typeId: string) => number | null} input.presetCount a device's
 *   factory preset count, or `null` when it has no library file
 * @param {boolean} input.closeout whether the closing phase is held to built
 * @returns {Problem[]}
 */
export function problemsOf({ register, roster, marks, presetCount, closeout }) {
  /** @type {Problem[]} */
  const problems = [];
  const fail = (category, detail) => problems.push({ category, detail });

  const phases = Array.isArray(register.phases) ? register.phases : [];
  const closing = register.closing;
  if (!phases.includes(closing)) {
    fail('shape', `"closing" is ${JSON.stringify(closing)}, not one of "phases"`);
    return problems;
  }
  // ⛔ **A shared closeout closes several phases** (the owner's TASK-620 answer: M12, M13 and
  // M14 under one): `closingFrom` names the first, and every phase from it through `closing`
  // is held at the closeout as one phase alone would be. ⚠ Absent, the closeout closes one.
  const closingFrom = register.closingFrom ?? closing;
  const fromAt = phases.indexOf(closingFrom);
  const toAt = phases.indexOf(closing);
  if (fromAt === -1 || fromAt > toAt) {
    fail(
      'shape',
      `"closingFrom" is ${JSON.stringify(closingFrom)}, not one of "phases" at or before "closing"`,
    );
    return problems;
  }
  const closes = new Set(phases.slice(fromAt, toAt + 1));
  const counted = countedIn(register);

  const devices = register.devices ?? {};
  const references = Array.isArray(register.references) ? register.references : [];
  const rosterSet = new Set(roster);

  // 1. The roster and the device rows, both ways.
  for (const id of roster) {
    if (!(id in devices)) fail('rows', `${id} is on the roster and has no row in "devices"`);
  }
  for (const [id, row] of Object.entries(devices)) {
    if (rosterSet.has(id)) continue;
    if (!row.new) {
      fail(
        'rows',
        `"devices" names ${id}, which is not on the roster (a new one says "new": true)`,
      );
    } else if (closeout && closes.has(row.phase)) {
      fail(
        'closeout',
        `${id} (${row.name ?? id}) is the closing phase's new device and is not on the roster`,
      );
    }
  }

  // 3. The reference rows.
  const named = new Set();
  const seen = new Set();
  for (const ref of references) {
    const label = ref.id ?? ref.reference ?? '(a row with no id)';
    if (!ref.id)
      fail('references', `a reference row has no "id": ${JSON.stringify(ref.reference)}`);
    else if (seen.has(ref.id)) fail('references', `two reference rows share the id "${ref.id}"`);
    seen.add(ref.id);
    if (!ref.reference || !ref.maker)
      fail('references', `${label}: a row names its reference and its maker`);
    if (ref.phase === 'none') {
      if (!ref.gap) fail('references', `${label}: a row built in no phase says why ("gap")`);
    } else if (!phases.includes(ref.phase)) {
      fail('references', `${label}: phase ${JSON.stringify(ref.phase)} is not one of "phases"`);
    }
    for (const device of ref.devices ?? []) {
      named.add(device);
      if (device.startsWith('new:')) continue;
      if (!(device in devices))
        fail('references', `${label} maps to ${device}, which has no row in "devices"`);
    }
    for (const device of ref.primaryFor ?? []) {
      if (!(ref.devices ?? []).includes(device)) {
        fail('references', `${label}: "primaryFor" names ${device}, which the row does not map to`);
      }
    }
    if (!Array.isArray(ref.deny))
      fail('denylist', `${label}: "deny" is a list (empty if nothing is distinctive)`);
    for (const mark of ref.deny ?? []) {
      if (!marks.has(mark)) fail('denylist', `${label}: "${mark}" is not in the never-use list`);
    }

    // 4. A row of a phase that has started is counted, each fact dated and sourced.
    if (ref.phase === 'none' || !counted(ref.phase)) continue;
    const dated = (what, fact) => {
      if (!fact || typeof fact !== 'object') {
        fail('counted', `${label}: no ${what}`);
        return;
      }
      if (!DATE.test(fact.date ?? ''))
        fail('counted', `${label}: its ${what} has no date (YYYY-MM-DD)`);
      if (!fact.source || String(fact.source).trim().length < 12) {
        fail('counted', `${label}: its ${what} has no source`);
      }
    };
    dated('version', ref.version);
    if (ref.version && (ref.version.value === undefined || ref.version.value === '')) {
      fail(
        'counted',
        `${label}: its version has no value ("unpublished" if the maker states none)`,
      );
    }
    dated('preset count', ref.presets);
    if (ref.presets && ref.primary) {
      if (!Number.isInteger(ref.presets.count) || ref.presets.count < 1) {
        fail('counted', `${label}: a primary reference's preset count is a whole number`);
      }
      if (!['counted', 'provisional'].includes(ref.presets.status)) {
        fail('counted', `${label}: a primary reference's count is "counted" or "provisional"`);
      }
    }
    if (!Array.isArray(ref.features) || ref.features.length === 0) {
      fail('counted', `${label}: no feature list read from its manual`);
      continue;
    }
    for (const feature of ref.features) {
      const what = feature.feature ?? '(unnamed)';
      if (!STATUSES.has(feature.status)) {
        fail('counted', `${label} · ${what}: status ${JSON.stringify(feature.status)}`);
        continue;
      }
      if (!feature.maps)
        fail('counted', `${label} · ${what}: nothing says which control answers it`);
      if ((feature.status === 'gap' || feature.status === 'in-house model') && !feature.reason) {
        fail('counted', `${label} · ${what}: a ${feature.status} says why`);
      }
      // 5. At the closeout, a feature is built and proven, or a named gap. ⚠ A row two
      // phases share (a reference mapped to a new device now and an upgraded one later)
      // gives the later half its own `phase`, and that half is held at that closeout.
      const due = feature.phase ?? ref.phase;
      if (feature.phase !== undefined && !phases.includes(feature.phase)) {
        fail(
          'counted',
          `${label} · ${what}: phase ${JSON.stringify(feature.phase)} is not one of "phases"`,
        );
      }
      if (closeout && closes.has(due)) {
        if (feature.status === 'planned') {
          fail(
            'closeout',
            `${label} · ${what}: still planned at the closeout (${feature.task ?? 'no task'})`,
          );
        } else if (feature.status === 'built' && !feature.test) {
          fail('closeout', `${label} · ${what}: built, and no test named that proves it`);
        }
      }
    }
    if (closeout && closes.has(ref.phase) && ref.primary) {
      // ⚠ A row can be the bar for some of its devices and a secondary for the rest
      // (`primaryFor`); without it, a primary row is the bar for every device it names.
      for (const device of ref.primaryFor ?? ref.devices ?? []) {
        const have = presetCount(device);
        const need = ref.presets?.count ?? 0;
        if (have === null)
          fail(
            'closeout',
            `${device} has no factory library (crates/wavelyne-dsp/presets/${device}.toml)`,
          );
        else if (have < need)
          fail('closeout', `${device}'s library holds ${have} presets; ${label} counts ${need}`);
      }
    }
  }

  // 2. Every device answered by a reference, or by its category's median.
  for (const [id, row] of Object.entries(devices)) {
    if (named.has(id)) continue;
    if (!row.median || !row.why) {
      fail('rows', `${id}: no reference names it, and no "median" with a "why"`);
    }
  }

  // The hardware names the standard's rule 2 lists, all in the never-use list.
  for (const name of register.hardware ?? []) {
    if (!marks.has(name))
      fail('denylist', `the hardware name "${name}" is not in the never-use list`);
  }
  return problems;
}

/** The gate itself. */
function main() {
  const closeout = process.argv.includes('--closeout');
  if (!existsSync(REGISTER)) {
    process.stdout.write(
      'flagship register: SKIPPED — docs/flagship-register.json is private (gitignored) and not in ' +
        'this checkout (expected on a public clone; ci:local and ci:linux carry it)\n',
    );
    return;
  }
  const register = JSON.parse(readFileSync(REGISTER, 'utf8'));
  const roster = rosterOf(readFileSync(REGISTRY, 'utf8'));
  // ⛔ Anti-vacuity: a regex that stopped matching would pass every device by naming none.
  if (roster.length < 80) {
    process.stderr.write(
      `flagship register: read ${roster.length} devices from registry.rs — the reader is broken\n`,
    );
    process.exit(1);
  }
  const absent = denylistAbsent();
  if (absent !== undefined) {
    process.stdout.write(`flagship register: SKIPPED — ${absent}
`);
    return;
  }
  const marks = new Set(
    JSON.parse(readFileSync(/** @type {string} */ (DENYLIST), 'utf8')).marks.map((m) => m.mark),
  );
  const presetCount = (typeId) => {
    const file = join(PRESETS, `${typeId}.toml`);
    return existsSync(file) ? presetCountOf(readFileSync(file, 'utf8')) : null;
  };
  const problems = problemsOf({ register, roster, marks, presetCount, closeout });
  if (problems.length > 0) {
    reportByCategory(
      'flagship register',
      {
        shape: '⛔ The register is not shaped as this gate reads it:',
        rows: '⛔ The roster and the device rows disagree:',
        references: '⛔ A reference row is incomplete:',
        denylist: '⛔ A never-use name is missing from the never-use list:',
        counted: '⛔ A row of a started phase is not counted, dated and sourced:',
        closeout: '⛔ The closing phase is not done:',
      },
      problems,
    );
    process.exit(1);
  }
  const isCounted = countedIn(register);
  const counted = register.references.filter(
    (r) => r.phase !== 'none' && isCounted(r.phase),
  ).length;
  process.stdout.write(
    `flagship register: ${roster.length} devices, each with its row; ${register.references.length} references, ` +
      `${counted} counted through ${register.closing}${closeout ? ' and held to built' : ''}\n`,
  );
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) main();
