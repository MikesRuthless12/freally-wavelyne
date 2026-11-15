#!/usr/bin/env node
/**
 * The `bindings` gate — **the TypeScript in the tree matches the Rust it came
 * from.**
 *
 * ⛔ Running ts-rs's own `export_bindings_*` tests is not this gate. ts-rs
 * *writes* the files; it does not compare them. A stale `src/bindings/*.ts`
 * committed beside a changed struct makes those tests pass, overwrite the file,
 * and report success — and the front end goes on compiling against a shape the
 * backend stopped sending. That is precisely the drift this gate is named
 * after, and the naive version cannot see it.
 *
 * So: snapshot what is on disk, run the export, and compare the two.
 *
 * ⚠ **Snapshot-and-compare rather than `git status`.** Asking git would answer
 * a different question — "is anything uncommitted?" — which is the same answer
 * for a genuinely drifted binding and for one correctly regenerated thirty
 * seconds ago in the middle of the task that changed the struct. A gate that
 * goes red on every work-in-progress run is a gate that gets passed with
 * `--no-verify`. It also means this works in a tarball with no git at all.
 *
 * ⚠ The regenerated files are deliberately **left in place** on failure. The
 * fix is always "commit these", so putting them there is the whole remedy.
 *
 * ⛔ **The directory is emptied before the export runs, and that is what makes
 * two of the checks below possible at all.** ts-rs only ever *writes*; it never
 * deletes. Comparing a before-snapshot against a directory it could only have
 * added to meant `after` was a superset of `before` by construction — so the
 * "stale: nothing generates this any more" branch could never fire, and neither
 * could the empty-result guard, because the previously committed files were
 * still sitting there. Both read as protection and neither could ever run,
 * which is TRAP 13 exactly: a gate that selects nothing must never look like a
 * pass. Emptying first means `after` is precisely what the Rust produced.
 *
 * ⚠ If the export fails, the snapshot is written back before exiting. A gate
 * must not leave a developer's tree emptier than it found it.
 */

import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';

import { runCargo } from './lib/cargo.mjs';
import { ROOT as REPOSITORY, walk } from './lib/files.mjs';

/**
 * The tree the gate checks: this repository, or the one `--root=<dir>` names (its tests run
 * the gate on a scratch tree with a fake cargo, never on this one).
 */
const ROOT = resolve(
  process.argv.find((arg) => arg.startsWith('--root='))?.slice('--root='.length) ?? REPOSITORY,
);

const BINDINGS = join(ROOT, 'src', 'bindings');

/** Every generated file, by name, with its contents. */
function snapshot() {
  if (!existsSync(BINDINGS)) return new Map();
  return new Map(
    readdirSync(BINDINGS)
      .filter((name) => name.endsWith('.ts'))
      .sort((a, b) => a.localeCompare(b))
      .map((name) => [name, readFileSync(join(BINDINGS, name), 'utf8')]),
  );
}

const before = snapshot();

/** Puts the snapshot back, for the paths that must not leave the tree emptier. */
function restore(files) {
  mkdirSync(BINDINGS, { recursive: true });
  for (const [name, contents] of files) writeFileSync(join(BINDINGS, name), contents);
}

// ⛔ Emptied, so `after` is what the Rust generated rather than what the Rust
// generated *plus whatever was already there*. See the header.
for (const name of before.keys()) rmSync(join(BINDINGS, name));

// ⚠ **`--lib --bins`, because that is where every `#[ts(export)]` is.** ts-rs
// generates its `export_bindings_*` tests beside the type, and every exported
// type lives in a crate's `src/` — a library's, or `src-tauri`'s binary's.
// Without the filter cargo also built and ran every integration-test binary and
// every doctest just to discover that none of them matched the name. ⚠ An
// exported type that moved under `tests/` would stop being generated, and the
// drift check below reports exactly that — as a `stale` binding. A type that
// crosses the seam has no business there anyway.
const exported = runCargo(['test', '--workspace', '--lib', '--bins', 'export_bindings'], {
  cwd: ROOT,
  stdio: 'inherit',
}).status;
if (exported !== 0) {
  restore(before);
  process.stderr.write('\n⛔ the ts-rs export tests failed — the bindings were not written.\n');
  process.exit(1);
}

const after = snapshot();

// ⛔ An empty result is a failure, not a pass. If no type derives `TS` any more,
// or `export_to` starts pointing somewhere else, every comparison below becomes
// vacuous — two empty maps are equal — and the gate reports green for ever.
if (after.size === 0) {
  restore(before);
  process.stderr.write(
    '\n⛔ cargo test export_bindings produced no src/bindings/*.ts at all.\n' +
      '   Either nothing derives `TS` any more, or `export_to` points elsewhere.\n' +
      '   A gate with nothing to check must never look like a pass.\n',
  );
  process.exit(1);
}

const drift = [];
for (const [name, contents] of after) {
  if (!before.has(name)) drift.push(`${name} — new: a type crossed the seam without its binding`);
  else if (before.get(name) !== contents) drift.push(`${name} — changed`);
}
for (const name of before.keys()) {
  if (!after.has(name)) drift.push(`${name} — stale: nothing generates this any more, delete it`);
}

if (drift.length > 0) {
  // ⚠ What is on disk now is exactly what the Rust generated: a stale file is
  // already gone, and a changed or new one is already there to be committed.
  process.stderr.write(
    '\n⛔ THE BINDINGS ARE OUT OF DATE\n' +
      drift.map((line) => `  · ${line}\n`).join('') +
      '\nA Rust type that crosses the seam changed and its TypeScript did not.\n' +
      'They have just been regenerated in src/bindings/ — review and commit them.\n',
  );
  process.exit(1);
}

// -----------------------------------------------------------------------------
// ⛔⛔ **NO TWO RUST TYPES MAY LAND ON ONE BINDING FILE.**
//
// ▶ This is the gate for a defect that got past the one above **twice**.
// `wavelyne_dsp::device::Domain` and `wavelyne_project::track::Domain` both generated
// `src/bindings/Domain.ts`, so whichever crate's tests ran last won — and the
// check above, which regenerates everything in one go and then compares, sees a
// consistent tree either way. What it reports is drift on a tree nobody
// touched; what it would eventually report is **no drift on a tree that really
// changed**, because the two versions kept overwriting each other.
//
// ⚠ **Dropping `#[ts(export)]` does not fix it and looked like it did.** ts-rs
// writes a type's file whenever the type is reachable from something that *is*
// exported, so a non-exported `Domain` reached by an exported `DeviceSpec` is
// still written. The first fix removed the word, the ordering happened to
// favour the project crate, and it came back the next time a `wavelyne-dsp` test
// ran last.
//
// ⛔ So the rule is enforced on the SOURCE rather than on the output: every
// `#[ts(...)]` type in the workspace is read out of the Rust, its TypeScript
// name resolved (`rename` wins), and two types claiming one name is an error
// naming both files.
//
// ⚠ **`src/bindings/score.ts` is the one file of many types** (Phase M1,
// TASK-315): `wavelyne-score`'s `export_bindings_score` test writes it whole —
// Freally Handscore's types with the shared engine's types they reach, which
// export to a path of the engine's own and cannot be written per type here.
// Those types carry no `export`, so this scan does not see them; that test
// fails instead when two Rust types reach one name inside the file. The drift
// check above holds `score.ts` like every other binding.
// -----------------------------------------------------------------------------

const claimed = new Map();
const collisions = [];
for (const dir of ['crates', 'src-tauri'].map((d) => join(ROOT, d))) {
  if (!existsSync(dir)) continue;
  // ⚠ `walk` from `scripts/lib/files.mjs`, which skips `target` — build output
  // that holds generated copies of everything — with the other build directories.
  for (const file of walk(dir, { match: /\.rs$/ })) {
    const source = readFileSync(file, 'utf8');
    // ⚠ The attribute block and the item it sits on, in one match: a `#[ts(...)]`
    // followed by whatever other attributes, then the `pub struct`/`pub enum`.
    for (const match of source.matchAll(
      /#\[ts\(([^\]]*)\)\][\s\S]{0,400}?\bpub (?:struct|enum) (\w+)/g,
    )) {
      const attrs = match[1] ?? '';
      // ⛔⛔ **ONLY AN ATTRIBUTE THAT ACTUALLY EXPORTS WRITES A FILE.**
      //
      // ⚠ **This scanned every `#[ts(...)]`**, including the FIELD-level ones —
      // `#[ts(type = "number")]` on a `u64`. ▶ The pattern then walked up to 400
      // characters looking for a `pub struct`/`pub enum`, sailed past the end of
      // the type that field belonged to, and attributed the NEXT type in the
      // file to an attribute that was never on it.
      //
      // ⛔ So `wavelyne-project::kumite::Verdict` — which has no `TS` derive at all
      // and writes nothing — was reported as colliding with
      // `wavelyne-explorer::pack::Verdict`. ⚠ A gate that names the wrong file is
      // worse than one that says nothing: the fix it asks for is a change to
      // code that was never wrong.
      if (!attrs.split(',').some((part) => part.trim() === 'export')) continue;
      const rustName = match[2] ?? '';
      const renamed = /\brename\s*=\s*"([^"]+)"/.exec(attrs);
      const name = renamed?.[1] ?? rustName;
      const where = relative(ROOT, file);
      const already = claimed.get(name);
      if (already !== undefined && already !== where) {
        collisions.push(`${name}.ts — written from both ${already} and ${where}`);
      } else {
        claimed.set(name, where);
      }
    }
  }
}

// ⛔ An empty result is a failure, for the same reason the check above says so:
// a regex that stopped matching would make this gate vacuous and green for ever.
if (claimed.size < 50) {
  process.stderr.write(
    `\n⛔ THE BINDING-NAME SCAN FOUND ONLY ${claimed.size} TYPES\n` +
      'It should find every `#[ts(...)]` type in the workspace. The pattern has\n' +
      'stopped matching, and this gate is now vacuous.\n',
  );
  process.exit(1);
}

if (collisions.length > 0) {
  process.stderr.write(
    '\n⛔ TWO RUST TYPES WRITE ONE BINDING FILE\n' +
      collisions.map((line) => `  · ${line}\n`).join('') +
      "\nWhichever crate's tests run last wins, so the working tree flickers and\n" +
      'this check reports drift on a tree nobody touched. Give one of them a\n' +
      'TypeScript name of its own with #[ts(rename = "...")].\n',
  );
  process.exit(1);
}

// -----------------------------------------------------------------------------
// ⛔ **No binding may say `bigint`.**
//
// ts-rs maps a Rust `u64` to `bigint`, which is correct for a language with
// 64-bit integers — and wrong for this seam. Tauri's IPC is **JSON**: serde
// writes a `u64` as a JSON number and `JSON.parse` produces a `number`. So the
// value that actually arrives is a `number` while the type says `bigint`, and
// TypeScript then refuses `clip.startTick + delta` for a reason that is exactly
// backwards from the truth.
//
// ⚠ **It was 56 fields when this gate was written**, and not one of them had
// ever been arithmetic'd — Phase 4's arrangement view was the first code to
// try, which is how a whole seam's worth of wrong types stayed invisible
// through three phases. The fix is `#[ts(type = "number")]` at the field.
//
// ⚠ **What makes `number` safe here is a bound, not luck.** Ticks are capped by
// the two-hour project ceiling (about 1.4e7 at 120 BPM), frame counts by the
// same, and `Number.MAX_SAFE_INTEGER` is 9e15. A field that genuinely needs 64
// bits must not cross this seam as a number at all — it needs a string, and this
// gate is where that conversation starts.
// -----------------------------------------------------------------------------
// ⚠ **Comments are stripped before the scan, and that is not a weakening.**
// This gate is about what a generated type *declares*; a doc comment is prose
// that ts-rs copies through from the Rust. `ProjectSettings`' seed field
// explains this very rule — *"ts-rs sends a `u64` as a `bigint` by default,
// which every other 64-bit field here overrides to `number`"* — and a
// line-wise scan flagged **the gate's own explanation** as the violation it
// describes. ⛔ The wrong fix is to reword the comment: that contorts the
// source to satisfy the tool, and the next person to explain the rule trips it
// again. ⚠ A field whose *type* is `bigint` is still caught, and the
// self-check below — a fixture whose declaration must survive the stripping —
// is what proves it rather than this comment claiming it.
//
// ⚠ A block comment is blanked rather than deleted so a reported line number
// still points at the line a reader will open.
export function withoutComments(source) {
  return source
    .replace(/\/\*[\s\S]*?\*\//g, (block) => block.replace(/[^\n]/g, ' '))
    .replace(/\/\/[^\n]*/g, '');
}

// ⛔ **The stripper checks itself, every run.** `HANDOFF.md` trap 15: a gate
// that selects nothing must never look like a pass — and a `withoutComments`
// that returned `''` would make this gate green for ever while checking
// nothing. ⚠ It lives inside the gate rather than in a test beside it because
// this module RUNS the gate when it is imported: a test that imported
// `withoutComments` would run `cargo test` to reach it. Here it cannot be
// forgotten and costs microseconds.
{
  // ⚠ **The block comment is MULTI-LINE on purpose.** A one-line fixture makes
  // the line-count assertion below un-failable — deleting a single-line comment
  // leaves a blank line behind and the count never moves. `HANDOFF.md` trap 17
  // is exactly this shape: an assertion that looks right and cannot fail.
  const fixture = [
    '/**',
    ' * ts-rs sends a u64 as a bigint by default, which every other',
    ' * 64-bit field here overrides to number.',
    ' */',
    'x: bigint;',
    '// a bigint in a line comment',
  ].join('\n');
  const stripped = withoutComments(fixture);
  const survived = stripped.split('\n').filter((line) => /\bbigint\b/.test(line));
  if (survived.length !== 1 || !survived[0].includes('x: bigint;')) {
    process.stderr.write(
      '\n⛔ THE COMMENT STRIPPER IS BROKEN, SO THIS GATE PROVES NOTHING\n' +
        `  · expected exactly the declaration to survive, got ${JSON.stringify(survived)}\n`,
    );
    process.exit(1);
  }
  if (stripped.split('\n').length !== fixture.split('\n').length) {
    process.stderr.write(
      '\n⛔ THE STRIPPER MOVED A LINE NUMBER — a report would point at the wrong line\n',
    );
    process.exit(1);
  }
}

const bigints = [];
for (const [name, contents] of after) {
  for (const [index, line] of withoutComments(contents).split('\n').entries()) {
    if (/\bbigint\b/.test(line)) bigints.push(`${name}:${index + 1} ${line.trim()}`);
  }
}
if (bigints.length > 0) {
  process.stderr.write(
    '\n⛔ A BINDING SAYS `bigint`, AND THE WIRE SAYS `number`\n' +
      bigints.map((line) => `  · ${line}\n`).join('') +
      '\nTauri IPC is JSON: a Rust `u64` arrives as a JavaScript `number`.\n' +
      'Annotate the field `#[ts(type = "number")]`, or — if it genuinely needs\n' +
      'more than 53 bits — send it as a string and say why.\n',
  );
  process.exit(1);
}

process.stdout.write(
  `bindings: ${after.size} generated type(s) match the Rust, and none says bigint\n`,
);
