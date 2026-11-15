/**
 * ⛔ **Wavelyne Tape Echo's and Wavelyne Delay's controls, read from the registry itself**
 * (`crates/wavelyne-dsp/src/registry.rs`), so a table is held to the device as it is built: a
 * control it has not got, a value outside its range, or a choice past its list is refused here,
 * before the preset gate's parser refuses the whole library (`crate::factory::parse` refuses
 * rather than clamps).
 *
 * Read from the source text, not a dump: the two param lists are plain `ParamSpec::new` and
 * `ParamSpec::choice` lines, and the Delay's modulation block is the shared matrix's macro
 * (`devices/mod_matrix.rs`), whose ids are spelled here the way the macro spells them.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { ROOT } from '../../lib/files.mjs';

const SRC = join(ROOT, 'crates', 'wavelyne-dsp', 'src');

/** The text of `const NAME ... = [ ... ];` (the first `];` closing it at the line's start). */
function block(text, name) {
  const at = text.search(new RegExp(`const ${name}\\b[^=]*=\\s*(?:&\\s*)?\\[`));
  if (at < 0) throw new Error(`registry.rs: no ${name}`);
  const end = text.indexOf('\n];', at);
  return text.slice(at, end);
}

/** A choice list's length: inline (`&["A", "B"]`) or a named `&[&str]` const anywhere in `texts`. */
function choiceCount(list, texts) {
  const inline = list.match(/^&\[([^\]]*)\]$/s);
  if (inline) return (inline[1].match(/"[^"]*"/g) ?? []).length;
  // ⚠ The Delay's filter lists are re-exported under other names (`delay.rs`'s `use filters::{…}`).
  const ALIASES = {
    FILTER_ROUTINGS: 'ROUTINGS',
    FILTER_SLOPES: 'SLOPES',
    FILTER_STYLES: 'STYLES',
    FILTER_TYPES: 'TYPES',
  };
  const last = list.split('::').pop();
  const name = ALIASES[last] ?? last;
  for (const text of texts) {
    const found = text.match(
      new RegExp(`const ${name}\\s*:\\s*&\\[&str\\]\\s*=\\s*&\\[([^\\]]*)\\]`, 's'),
    );
    if (found) return (found[1].match(/"[^"]*"/g) ?? []).length;
  }
  throw new Error(`no choice list ${list}`);
}

/** Every `ParamSpec` in `body`, as `{ id: { min, max, default, choices? } }`. */
function specsOf(body, texts) {
  const controls = {};
  const number = (s) => Number(s.replace(/_/g, ''));
  const NEW =
    /ParamSpec::new\(\s*"([^"]+)",\s*"[^"]*",\s*Unit::\w+,\s*(-?[\d_.]+),\s*(-?[\d_.]+),\s*(-?[\d_.]+),/g;
  for (const [, id, min, max, def] of body.matchAll(NEW))
    controls[id] = { min: number(min), max: number(max), default: number(def) };
  const CHOICE =
    /ParamSpec::choice\(\s*"([^"]+)",\s*"[^"]*",\s*(&\[[^\]]*\]|[\w:]+),\s*([\d.]+),?\s*\)/gs;
  for (const [, id, list, def] of body.matchAll(CHOICE)) {
    const count = choiceCount(list.trim(), texts);
    controls[id] = { min: 0, max: count - 1, default: Number(def), choices: count };
  }
  return controls;
}

/** The modulation matrix's block, the macro's ids and ranges (`mod_matrix_params!`). */
function matrixBlock(texts, targets) {
  const c = {};
  const count = (name) => choiceCount(name, texts);
  for (let l = 1; l <= 4; l += 1) {
    Object.assign(c, {
      [`lfo${l}_rate`]: { min: 0.02, max: 500, default: 1 },
      [`lfo${l}_sync`]: { min: 0, max: count('LFO_SYNCS') - 1, default: 0, choices: 1 },
      [`lfo${l}_steps`]: { min: 1, max: 16, default: 16 },
      [`lfo${l}_smooth`]: { min: 0, max: 100, default: 50 },
      [`lfo${l}_curve`]: { min: 0, max: count('LFO_CURVES') - 1, default: 3, choices: 1 },
      [`lfo${l}_phase`]: { min: 0, max: 360, default: 0 },
      [`lfo${l}_balance`]: { min: -100, max: 100, default: 0 },
      [`lfo${l}_mode`]: { min: 0, max: count('LFO_MODES') - 1, default: 0, choices: 1 },
      [`lfo${l}_snap`]: { min: 0, max: 1, default: 0, choices: 1 },
      [`lfo${l}_offset`]: { min: 0.5, max: 2, default: 1 },
    });
  }
  for (let e = 1; e <= 2; e += 1) {
    Object.assign(c, {
      [`env${e}_delay`]: { min: 0, max: 2000, default: 0 },
      [`env${e}_attack`]: { min: 0, max: 5000, default: 10 },
      [`env${e}_hold`]: { min: 0, max: 5000, default: 0 },
      [`env${e}_decay`]: { min: 0, max: 5000, default: 200 },
      [`env${e}_sustain`]: { min: 0, max: 100, default: 50 },
      [`env${e}_release`]: { min: 0, max: 10000, default: 300 },
      // Delay's triggers: Input, Echoes, MIDI.
      [`env${e}_trigger`]: { min: 0, max: 2, default: 0, choices: 1 },
      [`env${e}_threshold`]: { min: -80, max: 0, default: -30 },
      [`env${e}_curve`]: { min: -100, max: 100, default: 0 },
      [`env${e}_range`]: { min: 0, max: 48, default: 6 },
    });
  }
  for (let f = 1; f <= 2; f += 1) {
    Object.assign(c, {
      [`follower${f}_attack`]: { min: 0.1, max: 500, default: 10 },
      [`follower${f}_release`]: { min: 5, max: 5000, default: 150 },
      // Delay's levels: Input, Echoes.
      [`follower${f}_source`]: { min: 0, max: 1, default: 0, choices: 1 },
      [`follower${f}_mode`]: { min: 0, max: 1, default: 0, choices: 1 },
      [`follower${f}_gain`]: { min: -24, max: 24, default: 0 },
    });
  }
  for (let m = 1; m <= 2; m += 1) {
    Object.assign(c, {
      [`midi${m}_kind`]: { min: 0, max: count('MIDI_KINDS') - 1, default: 0, choices: 1 },
      [`midi${m}_controller`]: { min: 0, max: 127, default: 1 },
      [`midi${m}_curve`]: { min: 0, max: count('MIDI_CURVES') - 1, default: 0, choices: 1 },
    });
  }
  for (let k = 1; k <= 6; k += 1) {
    Object.assign(c, {
      [`macro${k}`]: { min: 0, max: 100, default: 0 },
      [`macro${k}_polarity`]: { min: 0, max: 1, default: 0, choices: 1 },
    });
  }
  for (let s = 1; s <= 50; s += 1) {
    Object.assign(c, {
      [`mod${s}_source`]: { min: 0, max: count('SOURCES') - 1, default: 0, choices: 1 },
      [`mod${s}_target`]: { min: 0, max: targets.length - 1, default: 0, choices: 1 },
      [`mod${s}_amount`]: { min: -100, max: 100, default: 0 },
    });
  }
  return c;
}

const registry = readFileSync(join(SRC, 'registry.rs'), 'utf8');
const matrix = readFileSync(join(SRC, 'devices', 'mod_matrix.rs'), 'utf8');
const filters = readFileSync(join(SRC, 'devices', 'time', 'delay', 'filters.rs'), 'utf8');
const taps = readFileSync(join(SRC, 'devices', 'time', 'delay', 'taps.rs'), 'utf8');
const TEXTS = [registry, matrix, filters, taps];

/** ⛔ The Delay's Mod Target choices, by name, in order: its own 55, then the slots' amounts. */
export const DELAY_TARGETS = (() => {
  const from = registry.indexOf('const DELAY_TARGET_NAMES');
  const list = registry.indexOf('let own', from);
  const own = registry
    .slice(list, registry.indexOf('];', list))
    .match(/"[^"]+"/g)
    .map((s) => JSON.parse(s));
  if (own.length !== 55) throw new Error(`the Delay's own targets: ${own.length}, not 55`);
  return [...own, ...Array.from({ length: 50 }, (_, k) => `Mod ${k + 1} Amount`)];
})();

/** ⛔ `Wavelyne Tape Echo`'s controls. */
export const TAPE_ECHO = specsOf(block(registry, 'TAPE_ECHO_PARAMS'), TEXTS);

/** ⛔ `Wavelyne Delay`'s controls: its own, then the matrix's. */
export const DELAY = {
  ...specsOf(block(registry, 'DELAY_OWN_PARAMS'), TEXTS),
  ...matrixBlock(TEXTS, DELAY_TARGETS),
};

/** ⛔ The problems of `set` against `controls`: a control it has not got, a value outside its range. */
export function controlProblems(controls, set) {
  const problems = [];
  for (const [key, value] of Object.entries(set)) {
    const spec = controls[key];
    if (!spec) problems.push(`no control ${key}`);
    else if (!(value >= spec.min && value <= spec.max))
      problems.push(`${key} = ${value} outside ${spec.min} … ${spec.max}`);
    else if (spec.choices && !Number.isInteger(value)) problems.push(`${key} = ${value}: a choice`);
  }
  return problems;
}
