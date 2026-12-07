#!/usr/bin/env node
/**
 * ⛔⛔ **PHASE M12'S FACTORY LIBRARIES, COMPOSED HERE** — TASK-634 (`build-prompts-guide.md`
 * § F-48; THE FLAGSHIP STANDARD rule 6: each device's library as large as its primary
 * reference's).
 *
 * Thirteen devices, one table each under `scripts/presets/m12/`: Wavelyne EQ, Resonance,
 * Compressor, Bus Compressor, Limiter, Multiband, De-Esser, Gate, Smart Gate and Transient Shaper;
 * then Program EQ, Channel Strip and Utility (TASK-634's rest). Every
 * preset is a setting of the device's own controls, composed for a job a producer has (a kick
 * that needs its click, a harsh vocal, a drum bus that needs glue, a master for a streaming
 * service) and named by us. ⛔ None is a copy of another product's preset, by its settings or by
 * its name, and none holds a sound from anywhere: the devices work on the track they sit on. So
 * every provenance is `code:wavelyne-authored`.
 *
 * ⛔ **Level-matched by measurement, not by guess** — the gate holds every preset within 3 LU of
 * its dry phrase, and a preset that is louder only sounds better. Each table names the control a
 * level match may trim (its output, mostly); `m12-levels.json` holds each preset's trim, measured
 * by the gate's own renderer. The loop:
 *
 *   1. `node scripts/presets/m12-libraries.mjs` writes `crates/wavelyne-dsp/presets/<id>.toml`;
 *   2. `WAVELYNE_PRESET_DRAFTS=crates/wavelyne-dsp/presets WAVELYNE_PRESET_MEASURE=<file>
 *      cargo test -p wavelyne-dsp --test the_preset_gate -- --ignored measure_draft_libraries`
 *      renders each one as the gate does (`WAVELYNE_PRESET_ONLY=eq,gate` for some);
 *   3. `node scripts/presets/m12-libraries.mjs --level=<file>` folds each preset's measured
 *      distance from its target into its trim, and writes the libraries again;
 *   4. the gate (`tests/the_preset_gate.rs`) and `check-flagship-register.mjs`.
 *
 * ⛔ **A preset may name the phrase its job is for** (`phrase`: a strip's vocal preset in a
 * library heard on the mix) and **a level change that is its job** (`level`, a utility's trim):
 * both are written into its table and held by the gate (`crate::factory::gate`'s module note).
 * The measure reports each preset's offset from its own target — its phrase's dry loudness,
 * moved by its declared level — so the loop below needs nothing else for them.
 *
 * A trim is a level, never a sound: it moves only the table's level control, after everything
 * else the preset sets. ⛔ A trim that would leave its control's range is refused, never clamped —
 * the preset is recomposed instead.
 *
 * ⛔ **Never padded.** The same measure names every earlier preset each one renders alike
 * (`alike_with`, the gate's own distance). A composed preset the gate hears as one before it is
 * recomposed or taken out of its table — never shipped as a second — and a table holds no more
 * than its reference's count. Where a device could not reach it that way, its table says so.
 *
 * Usage: `node scripts/presets/m12-libraries.mjs [--level=<measure.json>] [--only=eq,gate]
 *   [--out=<folder>]` (drafts somewhere else than the shipping folder)
 */

import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { DENYLIST, hitsIn, matchersOf } from '../check-clean-room.mjs';
import { ROOT } from '../lib/files.mjs';

import busCompressor from './m12/bus-compressor.mjs';
import channelStrip from './m12/channel-strip.mjs';
import compressor from './m12/compressor.mjs';
import deEsser from './m12/de-esser.mjs';
import eq from './m12/eq.mjs';
import gate from './m12/gate.mjs';
import limiter from './m12/limiter.mjs';
import multiband from './m12/multiband.mjs';
import programEq from './m12/program-eq.mjs';
import resonance from './m12/resonance.mjs';
import smartGate from './m12/smart-gate.mjs';
import transientShaper from './m12/transient-shaper.mjs';
import utility from './m12/utility.mjs';

/** Every library this file writes. */
export const LIBRARIES = [
  eq,
  resonance,
  compressor,
  busCompressor,
  limiter,
  multiband,
  deEsser,
  gate,
  smartGate,
  transientShaper,
  programEq,
  channelStrip,
  utility,
];

const PROVENANCE = 'code:wavelyne-authored';
/** The highest a matched preset's peak may sit, dBFS: under the gate's clip (−0.01 dBFS). */
const PEAK_DB = -0.5;
/** The furthest under its dry phrase a preset is matched to keep its peaks (LU): inside ±3. */
const FLOOR_LU = 2.7;
const LEVELS = join(ROOT, 'scripts', 'presets', 'm12-levels.json');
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
    ...(preset.phrase ? [`phrase = ${JSON.stringify(preset.phrase)}`] : []),
    ...(preset.level !== undefined ? [`level = ${value(preset.level)}`] : []),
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
  }
  return problems;
}

/** The whole file for one library. */
export function libraryText(library, levels) {
  const head = [
    `# ⛔ ${library.note}`,
    '# ⚠ Written by scripts/presets/m12-libraries.mjs from its table in scripts/presets/m12/ —',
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
 * ⛔ **Measured distances folded into the trims**: each preset's offset from its library's target
 * (LU) taken off its trim. ⚠ A preset already within `tolerance` keeps its trim, so a second pass
 * moves nothing that is already right; a level control before the dynamics (the limiter's push)
 * moves the loudness by `follow` dB a dB, and can take a second pass to settle.
 */
export function leveled(levels, measured, libraries) {
  const next = structuredClone(levels);
  for (const library of libraries) {
    const report = measured[library.device];
    // ⚠ A device with no level control (`level: null`) is never trimmed: its presets must sit in
    // the window as they are, and the gate says when one does not.
    if (!report || !library.level) continue;
    const trims = (next[library.device] ??= {});
    const { target = 0, tolerance = 0.25, follow = 1, window } = library.level;
    for (const preset of report.presets) {
      // ⚠ A preset this far out is broken, not quiet (a silent render): recompose it instead.
      if (!Number.isFinite(preset.offset) || Math.abs(preset.offset) > 20) continue;
      const off = preset.offset - target;
      // ⚠ With a `window`, a preset outside it is brought to its edge, not to the target: its
      // level is part of what it is.
      let move = 0;
      if (Math.abs(off) > tolerance)
        move = window === undefined ? off : off - Math.sign(off) * window;
      // ⛔ **Never matched into a clip.** A preset whose peaks stand further over its loudness than
      // the dry phrase's do (a slow attack lets the hits through a compressed body) is matched
      // only as loud as its peaks allow — PEAK_DB at most — never further down than the window's
      // edge. A trim after the dynamics moves its peaks dB for dB; one before them (`follow` under
      // 1) is held by the device's own ceiling.
      if (follow === 1 && Number.isFinite(preset.peak_db)) {
        const over = preset.peak_db - move - PEAK_DB;
        if (over > 0) move += over;
        if (preset.offset - move < -FLOOR_LU) {
          move = preset.offset + FLOOR_LU;
          process.stderr.write(
            `⚠ ${library.device} · ${preset.name}: matched to its dry phrase its peaks would reach ${(preset.peak_db - preset.offset).toFixed(1)} dBFS, and the window cannot hold them under the clip — recompose it\n`,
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
