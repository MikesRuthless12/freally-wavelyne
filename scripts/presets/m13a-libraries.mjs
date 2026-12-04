#!/usr/bin/env node
/**
 * ⛔⛔ **ELEVEN OF PHASE M13'S FACTORY LIBRARIES, COMPOSED HERE** — TASK-653
 * (`build-prompts-guide.md` § F-48; THE FLAGSHIP STANDARD rule 6: each device's library as large
 * as its primary reference's).
 *
 * One table each under `scripts/presets/m13a/`: Wavelyne Tape, Clipper, Chorus, Phaser, Flanger,
 * Filter, Voice Changer, Reverb, Plate, Room and Echo Reverb. Every preset is a setting of the
 * device's own controls, composed for a job a producer has (a vocal that needs a plate, a drum bus
 * that needs tape, a pad that needs to move) and named by us. ⛔ None is a copy of another
 * product's preset, by its settings or by its name, and none holds a sound from anywhere: the
 * devices work on the track they sit on. So every provenance is `code:wavelyne-authored`.
 *
 * The big libraries (the phaser's, the filter's, the flanger's) are composed rather than typed:
 * each table crosses the device's own circuits with the jobs a producer has for them, every
 * crossing a different setting and a name of its own, and the gate holds every one apart.
 *
 * ⛔ **Level-matched by measurement, not by guess** — the gate holds every preset within 3 LU of
 * its dry phrase. Each table names the control a level match may trim (`level`, its output
 * mostly; `null` where the device has none, and then the preset is composed to sit in the window
 * as it is); `m13a-levels.json` holds each preset's trim, measured by the gate's own renderer.
 * The loop:
 *
 *   1. `node scripts/presets/m13a-libraries.mjs` writes `crates/wavelyne-dsp/presets/<id>.toml`;
 *   2. the preset gate's measuring half (`tests/the_preset_gate.rs`, `measure_draft_libraries`,
 *      with `WAVELYNE_PRESET_DRAFTS` and `WAVELYNE_PRESET_MEASURE`) renders each one as the gate
 *      does and writes what it measured;
 *   3. `node scripts/presets/m13a-libraries.mjs --level=<that file>` folds each preset's measured
 *      offset from its dry phrase into its trim, and writes the libraries again;
 *   4. the gate (`tests/the_preset_gate.rs`), `check-flagship-register.mjs` and
 *      `check-clean-room.mjs`.
 *
 * A trim is a level, never a sound: it moves only the table's level control, after everything
 * else the preset sets. ⛔ A trim that would leave its control's range is refused, never clamped —
 * the preset is recomposed instead.
 *
 * Usage: `node scripts/presets/m13a-libraries.mjs [--level=<measure.json>] [--only=tape,room]
 *   [--out=<folder>]` (drafts somewhere else than the shipping folder)
 */

import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { DENYLIST, hitsIn, matchersOf } from '../check-clean-room.mjs';
import { ROOT } from '../lib/files.mjs';

import chorus from './m13a/chorus.mjs';
import clipper from './m13a/clipper.mjs';
import echoReverb from './m13a/echo-reverb.mjs';
import filter from './m13a/filter.mjs';
import flanger from './m13a/flanger.mjs';
import phaser from './m13a/phaser.mjs';
import plate from './m13a/plate.mjs';
import reverb from './m13a/reverb.mjs';
import room from './m13a/room.mjs';
import tape from './m13a/tape.mjs';
import voiceChanger from './m13a/voice-changer.mjs';

/** Every library this file writes. */
export const LIBRARIES = [
  tape,
  clipper,
  chorus,
  phaser,
  flanger,
  filter,
  voiceChanger,
  reverb,
  plate,
  room,
  echoReverb,
];

const PROVENANCE = 'code:wavelyne-authored';
/** The highest a matched preset's peak may sit, dBFS: under the gate's clip (−0.01 dBFS). */
const PEAK_DB = -0.5;
/** The furthest under its dry phrase a preset is matched to keep its peaks (LU): inside ±3. */
const FLOOR_LU = 2.7;
/** ⛔ The names the owner's standing rule keeps out of every repo, beside the clean-room list: built from
 *  fragments, so the names themselves are never written here. */
const NEVER = new RegExp(
  `\\b(${['cym' + 'atics', 'ben' + 'zo', 'star' + 'light'].join('|')})\\b`,
  'i',
);
const LEVELS = join(ROOT, 'scripts', 'presets', 'm13a-levels.json');
const OUT = join(ROOT, 'crates', 'wavelyne-dsp', 'presets');

/** A TOML number: integers written as floats, the rest to five places at most. */
const value = (v) => {
  const rounded = Math.round(v * 1e5) / 1e5;
  return Number.isInteger(rounded) ? `${rounded}.0` : String(rounded);
};
const list = (items) => `[${items.map((item) => JSON.stringify(item)).join(', ')}]`;
const asList = (tags) => (Array.isArray(tags) ? tags : [tags]);

/**
 * ⛔ **A preset's settings with its level trim applied** — or a refusal naming it, when the trim
 * would leave its control's range.
 */
export function settled(library, preset, trim) {
  const set = { ...preset.set };
  if (trim && library.level) {
    const { param, min, max, default: start = 0 } = library.level;
    const moved = Math.round(((set[param] ?? start) + trim) * 10) / 10;
    if (moved < min || moved > max) {
      throw new Error(
        `${library.device} · ${preset.name}: a level trim of ${trim} dB takes ${param} to ${moved}, ` +
          `outside ${min} … ${max} — recompose the preset`,
      );
    }
    set[param] = moved;
  }
  return set;
}

/** One `[[preset]]` table. */
function table(preset, set) {
  return [
    '[[preset]]',
    `name = ${JSON.stringify(preset.name)}`,
    `tags = { type = ${list(asList(preset.kind))}, genre = ${list(asList(preset.genre))}, character = ${list(asList(preset.character))} }`,
    `macros = [${preset.macros.map((m) => `{ label = ${JSON.stringify(m.label)}, param = ${JSON.stringify(m.param)} }`).join(', ')}]`,
    `provenance = ${JSON.stringify(PROVENANCE)}`,
    '[preset.set]',
    ...Object.entries(set).map(([key, v]) => `${key} = ${value(v)}`),
  ].join('\n');
}

/** ⛔ The checks a table must pass before it is written: names ours and unique, tags and macros. */
export function problemsOf(library, matchers) {
  const problems = [];
  const seen = new Set();
  for (const preset of library.presets) {
    const where = `${library.device} · ${preset.name}`;
    if (seen.has(preset.name)) problems.push(`${where}: the name is used twice`);
    seen.add(preset.name);
    if (NEVER.test(preset.name))
      problems.push(`${where}: a name the owner keeps out of every repo`);
    for (const hit of hitsIn(matchers, 'name', where, preset.name))
      problems.push(`${where}: "${hit.mark}" is ${hit.whose}'s`);
    // ⚠ The tags are shown beside the name, so they are held as labels.
    for (const tag of ['kind', 'genre', 'character'].flatMap((what) => asList(preset[what])))
      for (const hit of hitsIn(matchers, 'label', where, tag))
        problems.push(`${where}: the tag "${tag}" carries "${hit.mark}" (${hit.whose})`);
    for (const what of ['kind', 'genre', 'character'])
      if (asList(preset[what]).filter(Boolean).length === 0)
        problems.push(`${where}: no ${what} tag`);
    if (preset.macros.length < 1 || preset.macros.length > 8)
      problems.push(`${where}: ${preset.macros.length} macros`);
    for (const [key, v] of Object.entries(preset.set))
      if (!Number.isFinite(v)) problems.push(`${where}: ${key} is ${v}`);
  }
  if (library.count !== undefined && library.presets.length !== library.count)
    problems.push(
      `${library.device}: ${library.presets.length} presets, and its reference counts ${library.count}`,
    );
  return problems;
}

/** The whole file for one library. */
export function libraryText(library, levels) {
  const head = [
    `# ⛔ ${library.note}`,
    '# ⚠ Written by scripts/presets/m13a-libraries.mjs from its table in scripts/presets/m13a/ —',
    '# edit the table there, then run it (its header has the level-matching loop).',
    '[library]',
    `device = ${JSON.stringify(library.device)}`,
    `category = ${JSON.stringify(library.category)}`,
  ].join('\n');
  const trims = levels[library.device] ?? {};
  const body = library.presets
    .map((preset) => table(preset, settled(library, preset, trims[preset.name] ?? 0)))
    .join('\n\n');
  return `${head}\n\n${body}\n`;
}

/**
 * ⛔ **Measured offsets folded into the trims**: each preset's distance from its dry phrase (LU)
 * taken off its trim. ⚠ A preset already within `tolerance` keeps its trim, so a second pass
 * moves nothing that is already right; a level control before something that reacts to level
 * moves the loudness by `follow` dB a dB, and can take a second pass to settle.
 */
export function leveled(levels, measured, libraries) {
  const next = structuredClone(levels);
  for (const library of libraries) {
    const report = measured[library.device];
    if (!report || !library.level) continue;
    const trims = (next[library.device] ??= {});
    const { target = 0, tolerance = 0.5, follow = 1, window } = library.level;
    for (const preset of report.presets) {
      // ⚠ A preset this far out is broken, not quiet (a silent render): recompose it instead.
      if (!Number.isFinite(preset.offset) || Math.abs(preset.offset) > 20) continue;
      const off = preset.offset - target;
      // ⚠ With a `window`, a preset outside it is brought to its edge, not to the target, and one
      // inside it is left alone: a wet trim (a reverb's) that chased the target would turn every
      // preset's tail up to make up for the dry the crossfade took, and change its balance.
      let move = 0;
      if (window === undefined) move = Math.abs(off) > tolerance ? off : 0;
      else if (Math.abs(off) > window) move = off - Math.sign(off) * window;
      // ⛔ **Never matched into a clip**: a preset whose peaks stand further over its loudness
      // than the dry phrase's is matched only as loud as its peaks allow, never further down
      // than the window's edge.
      if (follow === 1 && Number.isFinite(preset.peak_db)) {
        const over = preset.peak_db - move - PEAK_DB;
        if (over > 0) move += over;
        if (preset.offset - move < -FLOOR_LU) {
          move = preset.offset + FLOOR_LU;
          process.stderr.write(
            `⚠ ${library.device} · ${preset.name}: its peaks stand ${(preset.peak_db - preset.offset).toFixed(1)} dB over its loudness; recompose it\n`,
          );
        }
      }
      if (move === 0) continue;
      const trim = (trims[preset.name] ?? 0) - move / follow;
      trims[preset.name] = Math.round(trim * 10) / 10;
    }
    // Trims of presets no longer in the table are dropped.
    const names = new Set(library.presets.map((p) => p.name));
    for (const name of Object.keys(trims)) if (!names.has(name)) delete trims[name];
  }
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
  const problems = libraries.flatMap((library) => problemsOf(library, matchers));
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
  for (const library of libraries) {
    writeFileSync(join(out, `${library.device}.toml`), libraryText(library, levels));
  }
  process.stdout.write(
    `${libraries.map((library) => `${library.device} ${library.presets.length}`).join(', ')}\n`,
  );
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) main();
