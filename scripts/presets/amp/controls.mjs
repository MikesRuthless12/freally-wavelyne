/**
 * ⛔ **A device's controls, read from `crates/wavelyne-dsp/src/registry.rs` itself** — so a table
 * of `scripts/presets/amp-libraries.mjs` is held to the block the device really has, never to a
 * copy typed beside it. The amp line's blocks are large (the Guitar Amp's 77 controls, the
 * Cabinet's 83, the Doubler's 59), and a range typed twice is a range that drifts.
 *
 * It reads one `const <NAME>: &[ParamSpec] = &[ … ];` block: every `ParamSpec::new(id, label,
 * unit, min, max, default, taper, digits)` and every `ParamSpec::choice(id, label, choices,
 * default)`, the choices either written in place (`&["Off", "On"]`) or a named list
 * (`MIC_TYPES`). ⛔ Anything else in the block is refused, never skipped: a control this reader
 * cannot read would be a control a preset could set unchecked.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { ROOT } from '../../lib/files.mjs';

const REGISTRY = join(ROOT, 'crates', 'wavelyne-dsp', 'src', 'registry.rs');

/** The registry's text, read once. */
let text = null;
const registry = () => (text ??= readFileSync(REGISTRY, 'utf8'));

/** A Rust float or integer literal (`48_000.0`, `-24.0`, `1`). */
const number = (literal) => {
  const value = Number(literal.replace(/_/g, ''));
  if (!Number.isFinite(value)) throw new Error(`not a number: ${literal}`);
  return value;
};

/** The strings of a Rust `&["a", "b"]` or `&[\n "a",\n ]` list. */
const strings = (list) => [...list.matchAll(/"((?:[^"\\]|\\.)*)"/g)].map((m) => m[1]);

/** ⛔ A named choice list (`const MIC_TYPES: &[&str] = &[ … ];`), or a refusal. */
function namedList(name) {
  const found = registry().match(new RegExp(`const ${name}: &\\[&str\\] = &\\[([\\s\\S]*?)\\];`));
  if (!found) throw new Error(`registry.rs has no list ${name}`);
  return strings(found[1]);
}

/** The arguments of one call, split at its top-level commas. */
function argumentsOf(call) {
  const out = [];
  let depth = 0;
  let quoted = false;
  let piece = '';
  for (const c of call) {
    if (c === '"' && piece.at(-1) !== '\\') quoted = !quoted;
    if (!quoted && (c === '[' || c === '(')) depth += 1;
    if (!quoted && (c === ']' || c === ')')) depth -= 1;
    if (!quoted && depth === 0 && c === ',') {
      out.push(piece.trim());
      piece = '';
    } else piece += c;
  }
  if (piece.trim()) out.push(piece.trim());
  return out;
}

/**
 * ⛔ **Every control of the block `name`, in panel order**: `{ id, label, min, max, default,
 * choices }` (`choices` only for a choice, whose range is its indices).
 */
export function controlsOf(name) {
  const found = registry().match(
    new RegExp(`const ${name}: &\\[ParamSpec\\] = &\\[([\\s\\S]*?)\\n\\];`),
  );
  if (!found) throw new Error(`registry.rs has no block ${name}`);
  // Comments out, then each constructor call by its balanced parentheses.
  const body = found[1].replace(/\/\/[^\n]*/g, '');
  const controls = [];
  let at = 0;
  for (;;) {
    const start = body.indexOf('ParamSpec::', at);
    if (start === -1) break;
    const open = body.indexOf('(', start);
    const kind = body.slice(start + 'ParamSpec::'.length, open);
    let depth = 0;
    let end = open;
    for (; end < body.length; end += 1) {
      if (body[end] === '(') depth += 1;
      if (body[end] === ')' && --depth === 0) break;
    }
    const args = argumentsOf(body.slice(open + 1, end));
    const id = JSON.parse(args[0]);
    const label = JSON.parse(args[1]);
    if (kind === 'new') {
      controls.push({
        id,
        label,
        min: number(args[3]),
        max: number(args[4]),
        default: number(args[5]),
      });
    } else if (kind === 'choice') {
      const choices = args[2].startsWith('&[') ? strings(args[2]) : namedList(args[2]);
      controls.push({
        id,
        label,
        min: 0,
        max: choices.length - 1,
        default: number(args[3]),
        choices,
      });
    } else {
      throw new Error(`${name}: ParamSpec::${kind} is not read here — teach controls.mjs`);
    }
    at = end;
  }
  // ⛔ Nothing in the block this reader passed over.
  const calls = (body.match(/ParamSpec::/g) ?? []).length;
  if (calls !== controls.length) throw new Error(`${name}: read ${controls.length} of ${calls}`);
  return controls;
}

/** ⛔ The block as a map, id → `[min, max]` — what a table's `controls` is. */
export function rangesOf(name) {
  return new Map(controlsOf(name).map((c) => [c.id, [c.min, c.max]]));
}

/**
 * ⛔ **A choice's index by its label** (`choice(CONTROLS, 'cabinet', '4x12 Vintage')`), or a
 * refusal naming what there is — so a table writes the panel's words, and a renamed choice breaks
 * the table instead of moving its presets.
 */
export function choiceIn(controls, id, label) {
  const control = controls.find((c) => c.id === id);
  if (!control?.choices) throw new Error(`no choice control ${id}`);
  const index = control.choices.indexOf(label);
  if (index === -1)
    throw new Error(`${id} has no choice "${label}" (it has ${control.choices.join(', ')})`);
  return index;
}
