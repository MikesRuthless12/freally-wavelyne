#!/usr/bin/env node
/**
 * ⛔⛔ **THE AMP LINE'S AND THE DOUBLER'S FACTORY LIBRARIES, COMPOSED HERE** — TASK-653, the
 * devices TASK-648 raised (`build-prompts-guide.md` § F-48; THE FLAGSHIP STANDARD rule 6: each
 * device's library as large as its primary reference's, never padded).
 *
 * One table each under `scripts/presets/amp/`: Wavelyne Guitar Amp, Wavelyne Amp Head,
 * Wavelyne Cabinet and Wavelyne Doubler. Every preset is a setting of the device's own
 * controls, composed for a job a player or a producer has (a clean rhythm that needs chime, a
 * lead that needs to sing over a band, a bass that needs grind, a vocal that needs a second
 * take) and named by us. ⛔ None is a copy of another product's preset, by its settings or by
 * its name, and none holds a sound from anywhere: the amps are circuits solved from component
 * values and the cabinets are filters, with no capture and no impulse response anywhere. So
 * every provenance is `code:wavelyne-authored`.
 *
 * ⛔ **Each preset is heard through the source its job is for** (`phrase`, TASK-634's key): an
 * amp or a cabinet through the guitar phrase (a clean, double-tracked DI), a bass amp or a bass
 * cabinet through the bass phrase, the Doubler through a voice, a guitar or a piano. Rules 1 and
 * 2 hold its render there; rule 3 still hears every preset through the library's own phrase.
 *
 * ⛔ **Each device's library on its own job.** An amp-plus-cabinet sound that needs the Amp
 * Head and the Cabinet together is a chain preset — a separate feature, not composed here. The
 * Guitar Amp is the whole rig in one device (pedals, a head, its cabinet, its effects), so its
 * library is where the full rigs live; the Amp Head's presets are the head alone, as it leaves
 * the speaker jack, and the Cabinet's are the cabinet and its microphones on a clean guitar.
 *
 * ⛔ **Every control read from `registry.rs`** (`amp/controls.mjs`): a value outside its
 * control's range, a macro on no control, a choice named by a word the panel does not have —
 * each is refused here before the gate would refuse it.
 *
 * ⛔ **Level-matched by measurement, not by guess** — the gate holds every preset within 3 LU
 * of its phrase's dry loudness. Each table names the control a level match may trim (the
 * output); `amp-levels.json` holds each preset's trim, measured by the gate's own renderer. The
 * loop is Phase M13a's (`m13a-libraries.mjs`):
 *
 *   1. `node scripts/presets/amp-libraries.mjs --out=<drafts> [--probe] [--draft]` writes the
 *      drafts;
 *   2. the preset gate's measuring half (`tests/the_preset_gate.rs`, `measure_draft_libraries`,
 *      with `WAVELYNE_PRESET_DRAFTS` and `WAVELYNE_PRESET_MEASURE`) renders each one as the
 *      gate does and writes what it measured;
 *   3. `node scripts/presets/amp-libraries.mjs --level=<that file>` folds each preset's measured
 *      offset into its trim, and writes the libraries again;
 *   4. the gate (`tests/the_preset_gate.rs`), `check-flagship-register.mjs` and
 *      `check-clean-room.mjs`.
 *
 * A trim is a level, never a sound: it moves only the table's level control. ⛔ A trim that
 * would leave its control's range is refused, never clamped — the preset is recomposed instead.
 *
 * ⛔ **A count under the reference's is said, never hidden**: a table that ships fewer presets
 * than its reference counts names why (`short`), and the generator refuses one that does not.
 *
 * Usage: `node scripts/presets/amp-libraries.mjs [--level=<measure.json>] [--only=doubler]
 *   [--out=<folder>] [--probe] [--draft]` (drafts somewhere else than the shipping folder; a
 *   draft's count is not held; a probe puts the device doing nothing first)
 */

import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { DENYLIST, hitsIn, matchersOf } from '../check-clean-room.mjs';
import { ROOT } from '../lib/files.mjs';

import ampHead from './amp/amp-head.mjs';
import cabinet from './amp/cabinet.mjs';
import doubler from './amp/doubler.mjs';
import guitarAmp from './amp/guitar-amp.mjs';
import { PHRASES } from './amp/row.mjs';
import { leveled, settled } from './m13a-libraries.mjs';
import { problemsOf as m13bProblems } from './m13b-libraries.mjs';

/** Every library this file writes. */
export const LIBRARIES = [guitarAmp, ampHead, cabinet, doubler];

const PROVENANCE = 'code:wavelyne-authored';
const LEVELS = join(ROOT, 'scripts', 'presets', 'amp-levels.json');
const OUT = join(ROOT, 'crates', 'wavelyne-dsp', 'presets');

/** A TOML number: integers written as floats, the rest to five places at most. */
const value = (v) => {
  const rounded = Math.round(v * 1e5) / 1e5;
  return Number.isInteger(rounded) ? `${rounded}.0` : String(rounded);
};
const list = (items) => `[${items.map((item) => JSON.stringify(item)).join(', ')}]`;
const asList = (tags) => (Array.isArray(tags) ? tags : [tags]);

/** One `[[preset]]` table: its phrase, its device data (when it has any), then its controls. */
function table(preset, set, library) {
  return [
    '[[preset]]',
    `name = ${JSON.stringify(preset.name)}`,
    ...(preset.phrase && preset.phrase !== library.category
      ? [`phrase = ${JSON.stringify(preset.phrase)}`]
      : []),
    `tags = { type = ${list(asList(preset.kind))}, genre = ${list(asList(preset.genre))}, character = ${list(asList(preset.character))} }`,
    `macros = [${preset.macros.map((m) => `{ label = ${JSON.stringify(m.label)}, param = ${JSON.stringify(m.param)} }`).join(', ')}]`,
    `provenance = ${JSON.stringify(PROVENANCE)}`,
    ...(preset.state ? [`state = ${JSON.stringify(preset.state)}`] : []),
    '[preset.set]',
    ...Object.entries(set).map(([key, v]) => `${key} = ${value(v)}`),
  ].join('\n');
}

/**
 * ⛔ The checks a table must pass before it is written: Phase M13b's (names ours and unique,
 * tags, macros, finite values, device data well formed, its count its reference's or a reason
 * it is not), every preset's phrase one the gate has, one to three macros each on a control the
 * device has (its label held to the clean-room list, as the panel shows it), and every value one
 * its control can hold — the gate refuses a value out of range,
 * never clamps it, so it is caught here first.
 */
export function problemsOf(library, matchers) {
  const problems = m13bProblems(library, matchers);
  for (const preset of library.presets) {
    const where = `${library.device} · ${preset.name}`;
    if (!PHRASES.has(preset.phrase)) problems.push(`${where}: no phrase "${preset.phrase}"`);
    if (preset.macros.length > 3) problems.push(`${where}: ${preset.macros.length} macros`);
    if (new Set(preset.macros.map((m) => m.param)).size !== preset.macros.length)
      problems.push(`${where}: two macros on one control`);
    for (const m of preset.macros) {
      if (!library.controls.has(m.param))
        problems.push(`${where}: a macro on no control ${m.param}`);
      // ⚠ A macro's label is shown on the panel, so it is held as a label too.
      for (const hit of hitsIn(matchers, 'label', where, m.label))
        problems.push(`${where}: the macro "${m.label}" carries "${hit.mark}" (${hit.whose})`);
    }
    for (const [key, v] of Object.entries(preset.set)) {
      const range = library.controls.get(key);
      if (!range) problems.push(`${where}: no control ${key}`);
      else if (v < range[0] || v > range[1])
        problems.push(`${where}: ${key} = ${v}, outside ${range[0]} … ${range[1]}`);
    }
  }
  return problems;
}

/** The whole file for one library. */
export function libraryText(library, levels) {
  const head = [
    `# ⛔ ${library.note}`,
    '# ⚠ Written by scripts/presets/amp-libraries.mjs from its table in scripts/presets/amp/ —',
    '# edit the table there, then run it (its header has the level-matching loop).',
    '[library]',
    `device = ${JSON.stringify(library.device)}`,
    `category = ${JSON.stringify(library.category)}`,
  ].join('\n');
  const trims = levels[library.device] ?? {};
  const body = library.presets
    .map((preset) => table(preset, settled(library, preset, trims[preset.name] ?? 0), library))
    .join('\n\n');
  return `${head}\n\n${body}\n`;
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
  // of them are one preset counted twice before the library is settled at its count.
  const problems = libraries
    .flatMap((library) => problemsOf(library, matchers))
    .filter((problem) => !args.draft || !/presets(,| against)/.test(problem));
  if (problems.length > 0) {
    process.stderr.write(`⛔ ${problems.length} problem(s):\n${problems.join('\n')}\n`);
    process.exit(1);
  }
  let levels = JSON.parse(readFileSync(LEVELS, 'utf8'));
  if (args.level) {
    levels = leveled(levels, JSON.parse(readFileSync(String(args.level), 'utf8')), libraries);
    writeFileSync(LEVELS, `${JSON.stringify(levels, null, 2)}\n`);
  }
  const out = args.out ? String(args.out) : OUT;
  if (args.probe && out === OUT) throw new Error('a probe is for drafts: give --out');
  for (const library of libraries) {
    // ⚠ `--probe` (drafts only) puts the device doing nothing first, on the library's phrase, so
    // the measure names every preset that renders as its own dry phrase.
    const drafted = args.probe
      ? {
          ...library,
          presets: [
            {
              name: 'Probe Dry',
              phrase: library.category,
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
