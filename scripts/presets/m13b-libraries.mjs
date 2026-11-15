#!/usr/bin/env node
/**
 * ⛔⛔ **FOUR OF PHASE M13'S FACTORY LIBRARIES, COMPOSED HERE** — TASK-653
 * (`build-prompts-guide.md` § F-48; THE FLAGSHIP STANDARD rule 6: each device's library as large
 * as its primary reference's, never padded).
 *
 * One table each under `scripts/presets/m13b/`: Wavelyne Shaper, Pitch Delay, Lo-Fi and Stutter.
 * Every preset is a setting of the device's own controls, composed for a job a producer has (a
 * pad that pumps under the kick, a vocal thrown up an octave into reverse echoes, a beat aged to
 * a dusty record, a loop cut into a fill) and named by us. ⛔ None is a copy of another product's
 * preset, by its settings or by its name, and none holds a sound from anywhere: the devices work
 * on the track they sit on. So every provenance is `code:wavelyne-authored`.
 *
 * ⛔ **Two of the four carry device data** (`state`, TASK-673's `Part::state`): the Shaper's
 * character is in its drawn curves and the Stutter's in its step patterns, neither of which a
 * control holds. Each table writes them in the device's own block format —
 * `m13b/shaper-curves.mjs` the Shaper's JSON block, `m13b/stutter-patterns.mjs` the Stutter's
 * `STS1` blob — so the gate renders what a user loads.
 *
 * ⛔ **Level-matched by measurement, not by guess** — the gate holds every preset within 3 LU of
 * its dry phrase. Each table names the control a level match may trim (its output); the loop is
 * Phase M13a's (`m13a-libraries.mjs`):
 *
 *   1. `node scripts/presets/m13b-libraries.mjs --out=<drafts>` writes the drafts;
 *   2. the preset gate's measuring half (`tests/the_preset_gate.rs`, `measure_draft_libraries`,
 *      with `WAVELYNE_PRESET_DRAFTS` and `WAVELYNE_PRESET_MEASURE`) renders each one as the gate
 *      does and writes what it measured;
 *   3. `node scripts/presets/m13b-libraries.mjs --level=<that file>` folds each preset's measured
 *      offset into its trim (`m13b-levels.json`), and writes the libraries again;
 *   4. the gate (`tests/the_preset_gate.rs`), `check-flagship-register.mjs` and
 *      `check-clean-room.mjs`.
 *
 * A trim is a level, never a sound: it moves only the table's level control. ⛔ A trim that would
 * leave its control's range is refused, never clamped — the preset is recomposed instead.
 *
 * ⛔ **A count under the reference's is said, never hidden**: a table that ships fewer presets
 * than its reference counts names why (`short`), and the generator refuses one that does not.
 *
 * Usage: `node scripts/presets/m13b-libraries.mjs [--level=<measure.json>] [--only=shaper,lo_fi]
 *   [--out=<folder>] [--draft]` (drafts somewhere else than the shipping folder; a draft's count
 *   is not held)
 */

import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { DENYLIST, matchersOf } from '../check-clean-room.mjs';
import { ROOT } from '../lib/files.mjs';

import { leveled, problemsOf as m13aProblems, settled } from './m13a-libraries.mjs';
import loFi from './m13b/lo-fi.mjs';
import pitchDelay from './m13b/pitch-delay.mjs';
import shaper from './m13b/shaper.mjs';
import stutter from './m13b/stutter.mjs';

/** Every library this file writes. */
export const LIBRARIES = [shaper, pitchDelay, loFi, stutter];

const PROVENANCE = 'code:wavelyne-authored';
const LEVELS = join(ROOT, 'scripts', 'presets', 'm13b-levels.json');
const OUT = join(ROOT, 'crates', 'wavelyne-dsp', 'presets');
/** RFC 4648's alphabet, padded: what `crate::factory` reads a preset's device data from. */
const BASE64 = /^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/;

/** A TOML number: integers written as floats, the rest to five places at most. */
const value = (v) => {
  const rounded = Math.round(v * 1e5) / 1e5;
  return Number.isInteger(rounded) ? `${rounded}.0` : String(rounded);
};
const list = (items) => `[${items.map((item) => JSON.stringify(item)).join(', ')}]`;
const asList = (tags) => (Array.isArray(tags) ? tags : [tags]);

/** One `[[preset]]` table, its device data (when it has any) before its controls. */
function table(preset, set) {
  return [
    '[[preset]]',
    `name = ${JSON.stringify(preset.name)}`,
    `tags = { type = ${list(asList(preset.kind))}, genre = ${list(asList(preset.genre))}, character = ${list(asList(preset.character))} }`,
    `macros = [${preset.macros.map((m) => `{ label = ${JSON.stringify(m.label)}, param = ${JSON.stringify(m.param)} }`).join(', ')}]`,
    `provenance = ${JSON.stringify(PROVENANCE)}`,
    ...(preset.state ? [`state = ${JSON.stringify(preset.state)}`] : []),
    '[preset.set]',
    ...Object.entries(set).map(([key, v]) => `${key} = ${value(v)}`),
  ].join('\n');
}

/**
 * ⛔ The checks a table must pass before it is written: Phase M13a's (names ours and unique,
 * tags, macros, finite values), the device data well formed, and its count its reference's — or
 * a reason it is not.
 */
export function problemsOf(library, matchers) {
  const problems = m13aProblems({ ...library, count: undefined }, matchers);
  for (const preset of library.presets) {
    if (preset.state !== null && (typeof preset.state !== 'string' || !BASE64.test(preset.state)))
      problems.push(`${library.device} · ${preset.name}: its device data is not base64`);
    for (const key of Object.keys(preset.set))
      if (library.controls && !library.controls.has(key))
        problems.push(`${library.device} · ${preset.name}: no control ${key}`);
  }
  if (library.presets.length > library.count)
    problems.push(
      `${library.device}: ${library.presets.length} presets, over its reference's ${library.count}`,
    );
  if (library.presets.length < library.count && !library.short)
    problems.push(
      `${library.device}: ${library.presets.length} presets against its reference's ${library.count}, and no reason given`,
    );
  return problems;
}

/** The whole file for one library. */
export function libraryText(library, levels) {
  const head = [
    `# ⛔ ${library.note}`,
    '# ⚠ Written by scripts/presets/m13b-libraries.mjs from its table in scripts/presets/m13b/ —',
    '# edit the table there, then run it (its header has the level-matching loop).',
    '[library]',
    `device = ${JSON.stringify(library.device)}`,
    `category = ${JSON.stringify(library.category)}`,
  ].join('\n');
  const trims = levels[library.device] ?? {};
  const body = library.presets
    .map((preset) =>
      table(preset, settled(leveller(library, preset), preset, trims[preset.name] ?? 0)),
    )
    .join('\n\n');
  return `${head}\n\n${body}\n`;
}

/**
 * ⛔ **The control a preset's level trim moves**: its library's (the output), or the preset's own
 * (`levelParam`) where the makeup belongs to one shaper — a gate's makeup in the volume shaper's
 * own trim, so turning its mix or the device's amount down returns to the dry level rather than
 * to the dry level plus the gate's makeup. ⚠ Only where that trim moves the whole output a
 * decibel a decibel (the table's own rule), so a measured offset folds in the same way.
 */
function leveller(library, preset) {
  return preset.levelParam
    ? { ...library, level: { ...library.level, param: preset.levelParam, default: 0 } }
    : library;
}

/**
 * ⛔ **A wet trim behind a crossfade, solved rather than stepped** (`level.crossfade`): where the
 * device's mix is a crossfade and its output is the wet path's alone, a decibel of output moves
 * the loudness anywhere from almost nothing (a faint cloud under the dry) to a decibel (an echo
 * as loud as the voice), so no one `follow` fits. The dry's share of the measured power is known
 * from the mix — `(1 − mix)²`, the two taken as uncorrelated — so the rest is the wet's, and the
 * trim that takes the whole to `aim` (inside the window, on the side it was out) is solved for.
 * ⚠ A preset already inside the window keeps its trim; one whose wet is too faint to carry the
 * level is named, to be recomposed (a higher mix), never pushed past its control's range.
 */
export function crossfaded(levels, measured, library) {
  const report = measured[library.device];
  if (!report) return levels;
  const next = structuredClone(levels);
  const trims = (next[library.device] ??= {});
  const { window = 2.4, aim = 2.0, mixParam = 'mix', mixDefault = 40 } = library.level;
  for (const found of report.presets) {
    const preset = library.presets.find((p) => p.name === found.name);
    if (!preset || !Number.isFinite(found.offset) || Math.abs(found.offset) <= window) continue;
    const mix = (preset.set[mixParam] ?? mixDefault) / 100;
    const dry = (1 - mix) ** 2;
    const wet = 10 ** (found.offset / 10) - dry;
    const want = 10 ** ((Math.sign(found.offset) * aim) / 10) - dry;
    if (wet <= 1e-6 || want <= 1e-6) {
      process.stderr.write(
        `⚠ ${library.device} · ${found.name}: its wet cannot carry the level at mix ${mix * 100}; recompose it\n`,
      );
      continue;
    }
    trims[found.name] =
      Math.round(((trims[found.name] ?? 0) + 10 * Math.log10(want / wet)) * 10) / 10;
  }
  const names = new Set(library.presets.map((p) => p.name));
  for (const name of Object.keys(trims)) if (!names.has(name)) delete trims[name];
  return next;
}

function main() {
  const args = Object.fromEntries(
    process.argv.slice(2).map((arg) => {
      const [key, v] = arg.replace(/^--/, '').split('=');
      return [key, v ?? true];
    }),
  );
  const only = args.only ? new Set(String(args.only).split(',')) : null;
  const libraries = LIBRARIES.filter((library) => !only || only.has(library.device));
  const matchers = matchersOf(JSON.parse(readFileSync(DENYLIST, 'utf8')).marks);
  // ⚠ A draft (`--draft`) may hold more or fewer than its count: the gate's measure decides which
  // of them are one preset counted twice before the library is cut to its count.
  const problems = libraries
    .flatMap((library) => problemsOf(library, matchers))
    .filter((problem) => !args.draft || !/presets(,| against)/.test(problem));
  if (problems.length > 0) {
    process.stderr.write(`⛔ ${problems.length} problem(s):\n${problems.join('\n')}\n`);
    process.exit(1);
  }
  let levels = JSON.parse(readFileSync(LEVELS, 'utf8'));
  if (args.level) {
    const measured = JSON.parse(readFileSync(String(args.level), 'utf8'));
    levels = leveled(
      levels,
      measured,
      libraries.filter((library) => !library.level?.crossfade),
    );
    for (const library of libraries.filter((l) => l.level?.crossfade))
      levels = crossfaded(levels, measured, library);
    writeFileSync(LEVELS, `${JSON.stringify(levels, null, 2)}\n`);
  }
  const out = args.out ? String(args.out) : OUT;
  if (args.probe && out === OUT) throw new Error('a probe is for drafts: give --out');
  for (const library of libraries) {
    // ⚠ `--probe` (drafts only) puts the device doing nothing first, so the measure names every
    // preset that renders as its own dry phrase: a preset that changes nothing is not a preset.
    const drafted = args.probe
      ? {
          ...library,
          presets: [
            {
              name: 'Probe Dry',
              kind: 'probe',
              genre: 'probe',
              character: 'probe',
              macros: library.presets[0].macros,
              set: library.dry,
              state: null,
            },
            ...library.presets,
          ],
        }
      : library;
    writeFileSync(join(out, `${library.device}.toml`), libraryText(drafted, levels));
  }
  process.stdout.write(
    `${libraries.map((library) => `${library.device} ${library.presets.length}`).join(', ')}\n`,
  );
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) main();
