/**
 * ⛔⛔ **EVERY OPERATION THE MODEL CAN COMMIT HAS A NAME A PRODUCER CAN READ.**
 *
 * ▶ `OpKind::key` in `crates/wavelyne-project/src/op.rs` returns a translation
 * key, and `project.undo` renders it as *"Undo {{gesture}}"*. A key with no
 * entry behind it does not fall back to anything readable — **i18next returns
 * the key itself**, so the Edit menu reads *"Undo op.addPattern"*.
 *
 * # ⛔ THIS SHIPPED, AND EVERY GATE WAS GREEN OVER IT
 *
 * ⚠ Found on 2026-09-19 by driving the **shipped app** over CDP, which is the
 * only place it was visible. `op.addPattern`, `op.editPattern` and
 * `op.removePattern` were missing from all eighteen catalogues — so **every
 * gesture in the pattern rack**, the feature OWNER-B3 asked for, named itself
 * with a raw key in the one menu that exists to say what you are undoing.
 * ⛔ `ops.rs` even documents the intent in a comment — *"so `Undo` says 'Add
 * pattern' rather than 'Edit pattern'"* — and it said neither.
 *
 * ▶ Trap 11: **string vocabularies are silently droppable**, and the remedy is
 * never vigilance. It is a test that walks the shipped data. This is that test,
 * and it reads `op.rs` rather than restating its list, for the reason
 * `patternrack.bounds.test.ts` reads `pattern.rs`: a hand-copied vocabulary is
 * one that drifts, and this one drifts in silence.
 *
 * ⚠ **Both directions.** A key in the catalogue that no `OpKind` emits is dead
 * weight that reads as coverage — the same shape as a registered command
 * nothing invokes, which `check-commands.mjs` fails on for the same reason.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import en from './locales/en.json';

const OP_RS = join(process.cwd(), 'crates', 'wavelyne-project', 'src', 'op.rs');

/**
 * Every `"op.someName"` literal `OpKind::key` can return.
 *
 * ⚠ It reads the string literals rather than the variant names, because the
 * key is what reaches i18next and a variant renamed without its key is not a
 * defect this test should invent.
 */
function keysEmittedByTheModel(): string[] {
  const source = readFileSync(OP_RS, 'utf8');
  // ⚠ `flatMap` over the capture rather than `map`: under
  // `noUncheckedIndexedAccess` a group is `string | undefined`, and widening the
  // array to admit `undefined` would let a silently unmatched group through as a
  // key — which is the failure this file exists to catch, not to reproduce.
  const found = [...source.matchAll(/"op\.([A-Za-z][A-Za-z0-9]*)"/gu)].flatMap((m) =>
    m[1] === undefined ? [] : [m[1]],
  );
  return [...new Set(found)].sort();
}

describe('⛔ every operation names itself in words', () => {
  const emitted = keysEmittedByTheModel();
  const catalogue = Object.keys(en.op).sort();

  /**
   * ⚠ **Anti-vacuity floor.** ▶ If the regex stops matching — `op.rs` is moved,
   * or the keys become a macro — this file would pass by finding nothing and
   * report a clean sweep of an empty set. `check-commands.mjs` carries the same
   * floor for the same reason.
   */
  it('⚠ actually found the model’s operation keys', () => {
    expect(
      emitted.length,
      'op.rs yielded no "op.*" literals — has it been restructured?',
    ).toBeGreaterThan(15);
  });

  it('⛔⛔ has an English label for every operation the model can commit', () => {
    const missing = emitted.filter((key) => !catalogue.includes(key));
    expect(
      missing,
      `these would render as a raw key in Edit ▸ Undo: ${missing.map((k) => `op.${k}`).join(', ')}`,
    ).toEqual([]);
  });

  it('⛔ and no label for an operation that does not exist', () => {
    const orphaned = catalogue.filter((key) => !emitted.includes(key));
    expect(
      orphaned,
      `nothing in op.rs emits these: ${orphaned.map((k) => `op.${k}`).join(', ')}`,
    ).toEqual([]);
  });

  /**
   * ⚠ **Locale parity for `op.*` is already `locales.test.ts`'s job** — it
   * compares every catalogue against English key for key. This file deliberately
   * checks only that English is complete, so a failure here says *"the model
   * grew an operation"* and a failure there says *"a translation is missing"*,
   * rather than eighteen identical failures for one cause.
   */
  it('⚠ leaves the other seventeen catalogues to the parity gate', () => {
    expect(catalogue.length).toBe(emitted.length);
  });
});
