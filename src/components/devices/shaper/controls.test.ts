/**
 * ⛔ Every one of Wavelyne Shaper's controls has exactly one place on its face — TASK-654. Read
 * against the device's own control table (`controls.rs`), so a control added there and drawn
 * nowhere here goes red, rather than being unreachable (the panel's grid stands aside for this
 * face, `OWN_CONTROLS`).
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

import { OWN_CONTROLS } from '../ownControls';
import { everyDrawnId, KIND_IDS } from './controls';

const RUST = join(
  __dirname,
  '..',
  '..',
  '..',
  '..',
  'crates',
  'wavelyne-dsp',
  'src',
  'devices',
  'shaper',
  'controls.rs',
);

/** ⛔ The device's control ids, read from its table: the literal ones, and each kind's block. */
function deviceIds(): string[] {
  const source = readFileSync(RUST, 'utf8');
  const literal = [...source.matchAll(/ParamSpec::(?:new|choice)\(\s*"([a-z0-9_]+)"/g)].map(
    (match) => match[1] ?? '',
  );
  const suffixes = [
    ...new Set([...source.matchAll(/concat!\(\$id, "_([a-z0-9_]+)"\)/g)].map((m) => m[1] ?? '')),
  ];
  const kinds = /KIND_IDS: \[&str; KINDS\] = \[([^\]]+)\]/.exec(source)?.[1] ?? '';
  const kindIds = [...kinds.matchAll(/"([a-z]+)"/g)].map((match) => match[1] ?? '');
  return [...literal, ...kindIds.flatMap((kind) => suffixes.map((suffix) => `${kind}_${suffix}`))];
}

describe('Wavelyne Shaper’s controls, every one drawn once', () => {
  it('reads the device’s own table — 335 controls, eleven kinds', () => {
    const ids = deviceIds();
    expect(ids).toHaveLength(335);
    expect(new Set(ids).size).toBe(335);
  });

  it('names the kinds the device names, in its order', () => {
    const source = readFileSync(RUST, 'utf8');
    const kinds = /KIND_IDS: \[&str; KINDS\] = \[([^\]]+)\]/.exec(source)?.[1] ?? '';
    expect([...kinds.matchAll(/"([a-z]+)"/g)].map((match) => match[1])).toEqual([...KIND_IDS]);
  });

  it('draws every control in exactly one place', () => {
    const drawn = everyDrawnId();
    expect(new Set(drawn).size, 'a control drawn twice').toBe(drawn.length);
    expect([...drawn].sort()).toEqual([...deviceIds()].sort());
  });

  it('stands the panel’s grid aside, so nothing is drawn twice', () => {
    expect(OWN_CONTROLS.has('shaper')).toBe(true);
  });
});
