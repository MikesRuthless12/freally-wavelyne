#!/usr/bin/env node
/**
 * ⛔⛔ **TWO OF PHASE M13'S FACTORY LIBRARIES, COMPOSED HERE** — TASK-653 (`build-prompts-guide.md`
 * § F-48; THE FLAGSHIP STANDARD rule 6: each device's library as large as its primary
 * reference's, never padded), for the echoes TASK-642 raised.
 *
 * One table each under `scripts/presets/m13d/`: **Wavelyne Tape Echo** (its forty-five styles,
 * its five modes and the rhythm mode's drawn taps) and **Wavelyne Delay** (its two lines, six
 * feedback filters, routings, taps and modulation matrix). Every preset is a setting of the
 * device's own controls, composed for a job a producer has (a vocal thrown into the last beat, a
 * guitar's slapback, a synth's dotted rhythm, a snare sent into dub, a mix given a little air)
 * and named by us. ⛔ None is a copy of another product's preset, by its settings or by its name,
 * and none holds a sound from anywhere: the devices work on the track they sit on. So every
 * provenance is `code:wavelyne-authored`.
 *
 * ⛔ **Each preset is heard through the phrase its job is for** (`phrase`, TASK-634's key: the
 * vocal, guitar, keys, drums, stereo, mix or master phrase), so a vocal throw is level-matched on
 * a voice and a slapback on a guitar; rule 3 still hears every preset through its library's
 * phrase as well (`crate::factory::gate`'s module note).
 *
 * ⛔ **Each echo carries what a control cannot hold** (`state`, TASK-673's `Part::state`): a Tape
 * Echo rhythm preset its drawn taps, a Delay preset its drawn taps and its LFOs' steps — written
 * in each device's own JSON (`m13d/row.mjs`), so the gate renders what a user loads.
 *
 * ⛔ **Level-matched by measurement, not by guess**, each device as its controls allow:
 *
 * - **Wavelyne Delay**: its Output is the whole output's level, after the mix, so each preset is
 *   matched to its phrase's dry loudness within half a unit (Phase M13a's `leveled`).
 * - **Wavelyne Tape Echo**: its Output is the echoes' level alone and its mix a crossfade, so
 *   neither is a whole-output trim (the Pitch Delay's case). But the two together are, exactly:
 *   the output is `(1 − mix)·dry + mix·g·echoes = (1 − mix)·(dry + R·echoes)` with
 *   `R = mix·g / (1 − mix)` the echoes against the dry, so a trim of the whole is the mix moved
 *   to `1 − (1 − mix)·G` with `g` moved to keep `R` (`balanced`). Every preset is matched to
 *   its dry within half a unit, as the Delay's are, and keeps the balance it was composed with.
 *
 * The loop:
 *
 *   1. `node scripts/presets/m13d-libraries.mjs --out=<drafts> --draft [--probe]`;
 *   2. the preset gate's measuring half (`tests/the_preset_gate.rs`, `measure_draft_libraries`,
 *      with `WAVELYNE_PRESET_DRAFTS` and `WAVELYNE_PRESET_MEASURE`);
 *   3. `node scripts/presets/m13d-libraries.mjs --level=<that file>` folds the measured offsets
 *      into the trims (`m13d-levels.json`) and writes the libraries again;
 *   4. the gate (`tests/the_preset_gate.rs`), `check-flagship-register.mjs`,
 *      `check-clean-room.mjs`.
 *
 * ⛔ **Never padded.** The measure names every earlier preset each one renders alike; a preset
 * the gate heard as another is taken out (`without`, naming which), and a table that ships fewer
 * than its reference counts names why (`short`). The measure also reports each preset's nearest
 * neighbour with the level taken out of the comparison (`apart_level_matched`): a pair the gate
 * passes only because a level match left them a decibel apart is recomposed too.
 *
 * Usage: `node scripts/presets/m13d-libraries.mjs [--level=<measure.json>] [--only=delay]
 *   [--out=<folder>] [--draft] [--probe] [--candidates]`
 */

import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { DENYLIST, matchersOf } from '../check-clean-room.mjs';
import { ROOT } from '../lib/files.mjs';

import { leveled, problemsOf as m13aProblems, settled } from './m13a-libraries.mjs';
import { controlProblems } from './m13d/controls.mjs';
import delay from './m13d/delay.mjs';
import tapeEcho from './m13d/tape-echo.mjs';

/** Every library this file writes. */
export const LIBRARIES = [tapeEcho, delay];

const PROVENANCE = 'code:wavelyne-authored';
const LEVELS = join(ROOT, 'scripts', 'presets', 'm13d-levels.json');
const OUT = join(ROOT, 'crates', 'wavelyne-dsp', 'presets');
/** RFC 4648's alphabet, padded: what `crate::factory` reads a preset's device data from. */
const BASE64 = /^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/;
/** The phrases a preset may name (`crate::factory::Category`'s audio ones). */
const PHRASES = new Set([
  'mix',
  'master',
  'vocal',
  'drums',
  'bass',
  'guitar',
  'keys',
  'stereo',
  'low-end',
]);

/** A TOML number: integers written as floats, the rest to five places at most. */
const value = (v) => {
  const rounded = Math.round(v * 1e5) / 1e5;
  return Number.isInteger(rounded) ? `${rounded}.0` : String(rounded);
};
const list = (items) => `[${items.map((item) => JSON.stringify(item)).join(', ')}]`;
const asList = (tags) => (Array.isArray(tags) ? tags : [tags]);

/** One `[[preset]]` table: its phrase (when not its library's) and device data (when it has any). */
function table(preset, set) {
  return [
    '[[preset]]',
    `name = ${JSON.stringify(preset.name)}`,
    ...(preset.phrase ? [`phrase = ${JSON.stringify(preset.phrase)}`] : []),
    `tags = { type = ${list(asList(preset.kind))}, genre = ${list(asList(preset.genre))}, character = ${list(asList(preset.character))} }`,
    `macros = [${preset.macros.map((m) => `{ label = ${JSON.stringify(m.label)}, param = ${JSON.stringify(m.param)} }`).join(', ')}]`,
    `provenance = ${JSON.stringify(PROVENANCE)}`,
    ...(preset.state ? [`state = ${JSON.stringify(preset.state)}`] : []),
    '[preset.set]',
    ...Object.entries(set).map(([key, v]) => `${key} = ${value(v)}`),
  ].join('\n');
}

/**
 * ⛔ The checks a table must pass before it is written: Phase M13a's (names ours and unique, tags,
 * macros, finite values), every value a control the device has and in its range, every macro on
 * one, the phrase one the gate has, the device data well formed, and its count its reference's —
 * or a reason it is not.
 */
export function problemsOf(library, matchers) {
  const problems = m13aProblems({ ...library, count: undefined }, matchers);
  for (const preset of library.presets) {
    const where = `${library.device} · ${preset.name}`;
    for (const problem of controlProblems(library.controls, preset.set))
      problems.push(`${where}: ${problem}`);
    for (const macro of preset.macros) {
      if (!library.controls[macro.param])
        problems.push(`${where}: a macro on no control, ${macro.param}`);
      // ⛔ No dead macro: a quick control on a knob this preset leaves idle (a Time beside a
      // synced Sync, a filter's cutoff with the filter off) is refused (`idle`, the table's).
      const why = library.idle?.(preset, macro.param);
      if (why) problems.push(`${where}: its macro ${macro.label} does nothing (${why})`);
    }
    if (preset.phrase !== null && !PHRASES.has(preset.phrase))
      problems.push(`${where}: no phrase ${preset.phrase}`);
    if (preset.state !== null && (typeof preset.state !== 'string' || !BASE64.test(preset.state)))
      problems.push(`${where}: its device data is not base64`);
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
    '# ⚠ Written by scripts/presets/m13d-libraries.mjs from its table in scripts/presets/m13d/ —',
    '# edit the table there, then run it (its header has the level-matching loop).',
    '[library]',
    `device = ${JSON.stringify(library.device)}`,
    `category = ${JSON.stringify(library.category)}`,
  ].join('\n');
  const trims = levels[library.device] ?? {};
  // ⚠ Every refusal at once, so one pass names every preset to recompose.
  const refused = [];
  const body = library.presets
    .map((preset) => {
      try {
        const trim = trims[preset.name] ?? 0;
        const set = library.level?.crossfade
          ? balanced(library, preset, trim)
          : settled(library, preset, trim);
        const outside = controlProblems(library.controls, set);
        if (outside.length > 0) throw new Error(`${library.device} · ${preset.name}: ${outside}`);
        // ⚠ A preset whose job's phrase is its library's own names none: it is the library's.
        const phrase = preset.phrase === library.category ? null : preset.phrase;
        return table({ ...preset, phrase }, set);
      } catch (error) {
        refused.push(error.message);
        return '';
      }
    })
    .join('\n\n');
  if (refused.length > 0) throw new Error(`⛔ ${refused.length} refused:\n${refused.join('\n')}`);
  return `${head}\n\n${body}\n`;
}

/**
 * ⛔⛔ **A whole-output trim made of a crossfade mix and an echoes-only Output** (`level.crossfade`)
 * — the preset's settings with `trim` dB on the whole of its output, the echoes' balance against
 * the dry unchanged, or a refusal naming it. ⚠ Exact, not a guess: `(1 − mix)·(dry + R·echoes)`
 * with `R = mix·g / (1 − mix)` held, so a gain `G` on the whole is `1 − mix` scaled by `G`.
 * The mix is written to a tenth of a percent and the Output solved again for the mix as written,
 * so the balance holds to a twentieth of a decibel. A preset all echo (a mix of 100) takes the
 * trim on its Output alone; one with no echo (a mix of 0) takes none.
 */
export function balanced(library, preset, trim) {
  const set = { ...preset.set };
  const { param, min, max, default: start = 0 } = library.level;
  const { mixParam = 'mix', mixDefault } = library.level.crossfade;
  const where = `${library.device} · ${preset.name}`;
  const m0 = (set[mixParam] ?? mixDefault) / 100;
  const o0 = set[param] ?? start;
  const inRange = (out) => {
    if (out < min || out > max)
      throw new Error(
        `${where}: a trim of ${trim} dB takes ${param} to ${out}, outside ${min} … ${max} — recompose it`,
      );
    return out;
  };
  if (!trim || m0 <= 0) return set;
  if (m0 >= 0.9999) {
    set[param] = inRange(Math.round((o0 + trim) * 10) / 10);
    return set;
  }
  const mix = Math.round((1 - (1 - m0) * 10 ** (trim / 20)) * 1000) / 10;
  if (!(mix >= 0.5 && mix <= 100))
    throw new Error(`${where}: a trim of ${trim} dB needs a mix of ${mix} — recompose it`);
  const ratio = (m0 * 10 ** (o0 / 20)) / (1 - m0);
  const m = mix / 100;
  set[mixParam] = mix;
  set[param] = inRange(m >= 0.9999 ? o0 : Math.round(200 * Math.log10((ratio * (1 - m)) / m)) / 10);
  return set;
}

function main() {
  const args = Object.fromEntries(
    process.argv.slice(2).map((arg) => {
      const [key, v] = arg.replace(/^--/, '').split('=');
      return [key, v ?? true];
    }),
  );
  const only = args.only ? new Set(String(args.only).split(',')) : null;
  if (args.candidates && !args.draft) throw new Error('--candidates is for drafts: give --draft');
  // ⚠ `--candidates` drafts every preset composed, the cut ones too, so the cuts can be measured
  // again from the whole (`candidates`, each table's).
  const libraries = LIBRARIES.filter((library) => !only || only.has(library.device)).map(
    (library) => (args.candidates ? { ...library, presets: library.candidates } : library),
  );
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
    // ⚠ Every trim here is a whole-output trim (the Tape Echo's made by `balanced`), so a measured
    // offset folds in a decibel a decibel, peaks held under the clip.
    levels = leveled(levels, measured, libraries);
    writeFileSync(LEVELS, `${JSON.stringify(levels, null, 2)}\n`);
  }
  const out = args.out ? String(args.out) : OUT;
  if (args.probe && out === OUT) throw new Error('a probe is for drafts: give --out');
  for (const library of libraries) {
    // ⚠ `--probe` (drafts only) puts the device doing nothing first, so the measure names every
    // preset that renders as its own dry phrase: a preset that changes nothing is not a preset.
    // ⛔ And the dry at each level the library is matched to (`dryAt`): the gate compares bands as
    // they stand, so a preset two units under the dry is "apart" from the dry by its level alone;
    // a dry played at that level is what it must be heard apart from.
    const probe = (name, set) => ({
      name,
      kind: 'probe',
      genre: 'probe',
      character: 'probe',
      macros: library.presets[0].macros,
      set,
      phrase: null,
      state: null,
    });
    const drafted = args.probe
      ? {
          ...library,
          presets: [
            probe('Probe Dry', library.dry),
            ...(library.dryAt?.levels ?? []).map((db) =>
              probe(`Probe Dry At ${db} dB`, library.dryAt.set(db)),
            ),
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
