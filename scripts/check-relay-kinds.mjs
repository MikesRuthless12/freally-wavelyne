#!/usr/bin/env node
/**
 * ⛔⛔ **`RelayKind` IN TYPESCRIPT MUST BE `Kind` IN RUST, EXACTLY.**
 *
 * ▶ **TASK-115A, and it is here before the five tasks that need it.** Phase 9.5
 * adds a wire verb in TASK-109, 110, 111, 112 and 113 — five separate chances to
 * add a kind in one language and not the other. ⚠ Today that seam has no
 * compiler across it: `parseRouted` casts `parts[3]` straight to `RelayKind`
 * with `as`, so a verb Rust can send and TypeScript has never heard of arrives
 * as a well-formed envelope whose kind matches no arm — **a whole feature that
 * sends and is received by nobody**, which is this project's most-recorded
 * defect wearing a protocol's clothes.
 *
 * ⛔ **The `never` arm in `Room.act` is the other half and it is not enough on
 * its own.** It catches *TypeScript grew a kind and the switch forgot it*. It
 * cannot catch *Rust grew a kind and TypeScript never did*, because from
 * TypeScript's side nothing has changed. Only comparing the two files can, and
 * only one of the two directions is visible to a compiler at all.
 *
 * # ⚠ WHY THIS IS A SCRIPT AND NOT A TEST
 *
 * The obvious test greps for a kind's name — and a bare identifier matches the
 * `use` line, the doc comment and the enum declaration itself, which is the
 * vacuous shape recorded in `[[ronin-gates-that-match-their-own-text]]`. This
 * compares **two sets**, and a set comparison cannot match its own text because
 * neither side is a substring search.
 *
 * # ⛔ ANTI-VACUITY
 *
 * Either regex breaking — a rename, a reformat, `as_str` becoming a derive —
 * would make both sides read as empty and the sets would compare equal. A gate
 * that passes because it found nothing is worse than no gate, because it is
 * believed. So fewer than `MIN_KINDS` on either side is a failure, not a pass.
 *
 * Exit code 0 = clean. Anything else = the build stops.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { ROOT } from './lib/files.mjs';

const RUST = join(ROOT, 'crates', 'wavelyne-link', 'src', 'relay.rs');
const TS = join(ROOT, 'src', 'lib', 'room', 'relay.ts');

/**
 * ⚠ A floor well below the real count (eleven at the time of writing) and well
 * above zero. Adding a kind must never trip it; a broken parse must.
 */
const MIN_KINDS = 10;

// ─────────────────────────────────────────────────────────────────────────────
// The Rust side — the wire names, out of `Kind::as_str`
// ─────────────────────────────────────────────────────────────────────────────

/**
 * ⛔ Reads the arms of `as_str`, not the enum variants.
 *
 * ⚠ **The wire name is what matters, and it is not the variant name.** `Snapshot
 * => "snapshot"` happens to lowercase today, but nothing enforces that, and a
 * variant whose string did not match its name would make a gate built on
 * variant names confidently wrong about the thing actually on the wire.
 */
function rustKinds() {
  const text = readFileSync(RUST, 'utf8');
  const at = text.indexOf('fn as_str');
  if (at === -1) return null;
  // ⚠ Bounded to the function body by brace-walking rather than by a lazy
  // `[\s\S]*?}`, which would stop at the first `}` inside a match arm.
  const open = text.indexOf('{', at);
  if (open === -1) return null;
  let depth = 0;
  let close = -1;
  for (let i = open; i < text.length; i += 1) {
    if (text[i] === '{') depth += 1;
    else if (text[i] === '}') {
      depth -= 1;
      if (depth === 0) {
        close = i;
        break;
      }
    }
  }
  if (close === -1) return null;
  const body = text.slice(open, close);
  return [...body.matchAll(/Self::[A-Za-z0-9_]+\s*=>\s*"([a-z0-9_]+)"/g)].map((m) => m[1]);
}

// ─────────────────────────────────────────────────────────────────────────────
// The TypeScript side — the members of the `RelayKind` union
// ─────────────────────────────────────────────────────────────────────────────

/**
 * ⛔ Reads the union's string literals, stopping at the `;` that ends the type.
 *
 * ⚠ The union is written one member per line with doc comments between them, so
 * the scan strips comments first — otherwise a quoted kind name *inside* a
 * comment (and `relay.ts`'s comments quote `Kind::Snapshot` and friends
 * constantly) would be read as a member of the union.
 */
function tsKinds() {
  const text = readFileSync(TS, 'utf8');
  const at = text.indexOf('export type RelayKind');
  if (at === -1) return null;
  const end = text.indexOf(';', at);
  if (end === -1) return null;
  const body = text
    .slice(at, end)
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/\/\/[^\n]*/g, '');
  return [...body.matchAll(/'([a-z0-9_]+)'/g)].map((m) => m[1]);
}

// ─────────────────────────────────────────────────────────────────────────────
// The comparison
// ─────────────────────────────────────────────────────────────────────────────

const rust = rustKinds();
const ts = tsKinds();

if (rust === null) {
  process.stderr.write(
    '⛔ THE RUST SIDE COULD NOT BE READ — no `fn as_str` with a balanced body in relay.rs.\n' +
      '   The gate cannot answer its question, so it fails rather than passing.\n',
  );
  process.exit(1);
}
if (ts === null) {
  process.stderr.write(
    '⛔ THE TYPESCRIPT SIDE COULD NOT BE READ — no `export type RelayKind = … ;` in relay.ts.\n' +
      '   The gate cannot answer its question, so it fails rather than passing.\n',
  );
  process.exit(1);
}

// ⛔ Anti-vacuity, both sides, BEFORE the sets are compared — two empty sets are
// equal, and that is precisely the false green this guard exists to refuse.
for (const [side, found] of [
  ['RUST (Kind::as_str)', rust],
  ['TYPESCRIPT (RelayKind)', ts],
]) {
  if (found.length < MIN_KINDS) {
    process.stderr.write(
      `⛔ THE ${side} SCAN FOUND ONLY ${found.length} KINDS, EXPECTED AT LEAST ${MIN_KINDS}.\n` +
        '   The parse has broken — a rename, a reformat, a different spelling.\n' +
        '   Failing rather than comparing two sets that are empty for the wrong reason.\n',
    );
    process.exit(1);
  }
}

const rustSet = new Set(rust);
const tsSet = new Set(ts);
const problems = [];

for (const kind of rustSet) {
  if (!tsSet.has(kind)) {
    problems.push({
      category: 'unheard',
      detail: `${kind} — Rust can send it; RelayKind has never heard of it, so Room.act has no arm and the message is dropped in silence`,
    });
  }
}
for (const kind of tsSet) {
  if (!rustSet.has(kind)) {
    problems.push({
      category: 'unsendable',
      detail: `${kind} — in RelayKind; the sidecar's Kind cannot parse it, so relay_make refuses every envelope that uses it`,
    });
  }
}

// ⚠ A duplicate on either side reads as two verbs to anybody counting, and on
// the Rust side it is an unreachable match arm the compiler will not complain
// about because the strings differ from the variants.
for (const [side, found] of [
  ['Kind::as_str', rust],
  ['RelayKind', ts],
]) {
  const seen = new Set();
  for (const kind of found) {
    if (seen.has(kind)) {
      problems.push({
        category: 'duplicate',
        detail: `${kind} — listed more than once in ${side}`,
      });
    }
    seen.add(kind);
  }
}

const TITLES = {
  unheard: '⛔⛔ RUST SENDS IT AND TYPESCRIPT CANNOT RECEIVE IT — a feature that reaches nobody',
  unsendable:
    '⛔ TYPESCRIPT SENDS IT AND RUST REFUSES IT — every envelope of this kind is rejected',
  duplicate: '⚠ LISTED TWICE',
};

if (problems.length === 0) {
  process.stdout.write(
    `relay kinds: clean — ${rust.length} in Kind::as_str, ${ts.length} in RelayKind, sets identical\n`,
  );
  process.exit(0);
}

process.stderr.write('\n');
for (const category of Object.keys(TITLES)) {
  const found = problems.filter((p) => p.category === category);
  if (found.length === 0) continue;
  process.stderr.write(`${TITLES[category]}\n`);
  for (const problem of found) process.stderr.write(`  · ${problem.detail}\n`);
  process.stderr.write('\n');
}
process.stderr.write(`relay kinds: ${problems.length} problem(s). The build stops here.\n`);
process.exit(1);
