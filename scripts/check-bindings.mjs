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
 * ⚠ The regenerated files are deliberately **put in place** on drift. The fix
 * is always "commit these", so putting them there is the whole remedy.
 *
 * ⛔ **The export writes into an EMPTY folder, and that is what makes two of
 * the checks below possible at all.** ts-rs only ever *writes*; it never
 * deletes. Comparing a before-snapshot against a directory it could only have
 * added to meant `after` was a superset of `before` by construction — so the
 * "stale: nothing generates this any more" branch could never fire, and neither
 * could the empty-result guard, because the previously committed files were
 * still sitting there. Both read as protection and neither could ever run,
 * which is TRAP 13 exactly: a gate that selects nothing must never look like a
 * pass. An empty folder means `after` is precisely what the Rust produced.
 *
 * ⛔⛔ **…and that folder is a STAGE, never `src/bindings` itself** — 2026-11-15.
 * The gate used to empty `src/bindings` and write its snapshot back if the
 * export failed. A run KILLED mid-build (one was, that night: cargo over the
 * whole workspace takes minutes) writes nothing back, and it left the folder
 * empty — every type the page imports gone, until it came back from git. Now
 * ts-rs is pointed at a fresh folder under `target/` (`TS_RS_EXPORT_DIR`), and
 * `src/bindings` is changed only once the run has passed and the comparison is
 * complete: a failed, empty or killed run leaves it exactly as it was, byte for
 * byte. `check-bindings.test.mjs` holds that with a fake cargo that fails, dies,
 * writes nothing, or finishes.
 *
 * ⚠ Cargo is spawned through `scripts/lib/cargo.mjs`: the wrapper `CARGO_WRAPPER`
 * names (a shared machine's build-slot gate), or plain `cargo`.
 */

import {
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  renameSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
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

/**
 * ⚠ **Every run's stage, by its process id**, under `target/`: build output, never committed,
 * never formatted, never scanned, and on the tree's own drive.
 */
const STAGES = join(ROOT, 'target', 'bindings-stage');
const STAGE = join(STAGES, String(process.pid));

/**
 * ⛔ **`TS_RS_EXPORT_DIR`, and where each `export_to` lands from it.** A crate's `export_to` is
 * `../../../src/bindings/`, read from `crates/<name>/bindings`, and `src-tauri`'s is
 * `../../src/bindings/`, read from `src-tauri/bindings`: one folder shallower, one `..` fewer.
 * From one base for the whole run, the crates' bindings (and `wavelyne-score`'s `score.ts`,
 * which climbs the same way) land in `<stage>/src/bindings`, and the app's one folder down, in
 * `<stage>/crates/src/bindings`; they are put together before anything is compared.
 */
const EXPORT_BASE = join(STAGE, 'crates', 'crate', 'bindings');
const GENERATED = join(STAGE, 'src', 'bindings');
const GENERATED_BY_THE_APP = join(STAGE, 'crates', 'src', 'bindings');

/** Every generated file in `dir`, by name, with its contents. */
function snapshot(dir) {
  if (!existsSync(dir)) return new Map();
  return new Map(
    readdirSync(dir)
      .filter((name) => name.endsWith('.ts'))
      .sort((a, b) => a.localeCompare(b))
      .map((name) => [name, readFileSync(join(dir, name), 'utf8')]),
  );
}

/** Whether process `pid` is still running. */
function running(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error?.code === 'EPERM';
  }
}

// ⚠ A killed run cleans nothing up, so its stage is still here: swept by the next run, every
// stage whose process is gone. Another run going on in this tree keeps its own.
if (existsSync(STAGES)) {
  for (const name of readdirSync(STAGES)) {
    if (/^\d+$/.test(name) && Number(name) !== process.pid && running(Number(name))) continue;
    rmSync(join(STAGES, name), { recursive: true, force: true });
  }
}

const before = snapshot(BINDINGS);

mkdirSync(EXPORT_BASE, { recursive: true });
mkdirSync(GENERATED, { recursive: true });
// ⚠ Every way out takes the stage with it (a kill excepted: the sweep above).
process.on('exit', () => {
  rmSync(STAGE, { recursive: true, force: true });
});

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
  env: { ...process.env, TS_RS_EXPORT_DIR: EXPORT_BASE },
  stdio: 'inherit',
});
if (exported.status !== 0) {
  const why = exported.error === undefined ? '' : ` (${exported.error.message})`;
  process.stderr.write(
    `\n⛔ the ts-rs export tests failed${why} — src/bindings was not touched.\n`,
  );
  process.exit(1);
}

// The app's bindings, beside the crates'. ⚠ One name from both is two Rust types on one file (the
// source scan below would name them): the gate stops here, the tree untouched.
const twice = [];
for (const name of existsSync(GENERATED_BY_THE_APP) ? readdirSync(GENERATED_BY_THE_APP) : []) {
  if (existsSync(join(GENERATED, name))) twice.push(name);
  else renameSync(join(GENERATED_BY_THE_APP, name), join(GENERATED, name));
}
if (twice.length > 0) {
  process.stderr.write(
    `\n⛔ written by both src-tauri and a crate: ${twice.join(', ')} — src/bindings was not touched.\n`,
  );
  process.exit(1);
}

const after = snapshot(GENERATED);

// ⛔ An empty result is a failure, not a pass. If no type derives `TS` any more,
// or `export_to` starts pointing somewhere else, every comparison below becomes
// vacuous — two empty maps are equal — and the gate reports green for ever.
if (after.size === 0) {
  process.stderr.write(
    '\n⛔ cargo test export_bindings produced no src/bindings/*.ts at all.\n' +
      '   Either nothing derives `TS` any more, or `export_to` points elsewhere.\n' +
      '   A gate with nothing to check must never look like a pass.\n' +
      '   src/bindings was not touched.\n',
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
  // ⛔ **Only now, the run whole and the comparison done, is src/bindings changed** — to exactly
  // what the Rust generated: a stale file deleted, a changed or new one written. ⚠ In place,
  // rather than a folder renamed over it: a file that did not change is not touched (a dev
  // server's watcher reloads only what moved), and Windows refuses to rename a folder an editor
  // or a scanner holds open.
  mkdirSync(BINDINGS, { recursive: true });
  for (const name of before.keys()) if (!after.has(name)) rmSync(join(BINDINGS, name));
  for (const [name, contents] of after) {
    if (before.get(name) !== contents) writeFileSync(join(BINDINGS, name), contents);
  }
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
      // ⛔ **A type exported INTO ONE NAMED FILE writes no file of its own name** (ts-rs puts every
      // type whose `export_to` is the same `….ts` together in it): Freally MIDI Master's engine,
      // folded in on 2026-12-04/05, exports its `Pattern`, `Note`, `Scale`, `Fade` and
      // `SectionKind` into `src/midi-master/ipc-types.ts`, and they were reported as colliding
      // with Wavelyne's own `Pattern.ts` and the rest — a gate red on code that was never wrong.
      if (/\bexport_to\s*=\s*"[^"]*\.ts"/.test(attrs)) continue;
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
