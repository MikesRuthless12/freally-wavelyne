#!/usr/bin/env node
/**
 * ⛔⛔ **Every `#[tauri::command]` must be in `generate_handler!`.**
 *
 * ▶ This gate exists because of the defect this project has shipped more often
 * than any other — **a mechanism that outlived its only caller**, seventeen
 * recorded instances at the time of writing. A `#[tauri::command]` that is not
 * in the roster at `src-tauri/src/main.rs` **compiles, passes clippy, passes
 * `cargo test`, and does not exist to the page.** There is no error, no warning
 * and no failing test: `invoke('the_command')` simply rejects at runtime, in the
 * shipped app, and the feature is silently absent.
 *
 * ⚠ **Why a script and not a test.** The obvious test — grep for the command's
 * name — is the exact shape recorded in
 * `[[ronin-gates-that-match-their-own-text]]`: a bare identifier matches the
 * `fn` declaration itself, so the gate passes over the dead command it was
 * written to catch. This compares **two sets** instead, which cannot match its
 * own text because neither set is a substring search.
 *
 * ⛔ It fails in **both** directions, and the second is not decoration:
 *   1. **Declared but never registered** — the dead command, invisible to the page.
 *   2. **Registered but never declared** — a name left in the roster after its
 *      function was renamed or deleted. That one does not compile today, but it
 *      will read as "handled" to anybody scanning the list, and the list is the
 *      only place a human can see what the page can reach.
 *
 * ⚠ **Anti-vacuity.** If the scan finds fewer than `MIN_COMMANDS`, the parse has
 * broken — an attribute spelled a new way, a file moved — and the gate fails
 * rather than reporting a clean sweep of nothing. A gate that passes when it
 * found nothing is worse than no gate, because it is believed.
 *
 * Exit code 0 = clean. Anything else = the build stops.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { ROOT, walk } from './lib/files.mjs';

const SRC = join(ROOT, 'src-tauri', 'src');
const MAIN = join(SRC, 'main.rs');

/**
 * ⚠ A floor, not a target. It is well below the real count so that adding
 * commands never trips it, and well above zero so that a parse returning
 * nothing does.
 */
const MIN_COMMANDS = 100;

// ─────────────────────────────────────────────────────────────────────────────
// What is declared
// ─────────────────────────────────────────────────────────────────────────────

/**
 * ⛔ Reads the function name that a command attribute applies to.
 *
 * ⚠ **Both spellings.** `#[tauri::command]` is what this tree writes, but
 * `#[command]` is legal wherever `tauri::command` is imported — and a gate that
 * knew only the long form would pass over the very command a future `use`
 * statement made invisible to it.
 *
 * ⚠ The attribute is not always immediately above the `fn`: `#[allow(...)]` and
 * doc comments sit between them often enough that assuming adjacency would make
 * this gate quietly miss commands — which is the failure it exists to prevent.
 * So it skips attributes, comments and blank lines, and then requires a `fn`.
 */
function declaredIn(path) {
  const lines = readFileSync(path, 'utf8').split(/\r?\n/);
  const found = [];
  for (let i = 0; i < lines.length; i += 1) {
    if (!/^\s*#\[(?:tauri::)?command\b/.test(lines[i])) continue;
    for (let j = i + 1; j < lines.length; j += 1) {
      const line = lines[j].trim();
      if (line === '' || line.startsWith('//') || line.startsWith('#[')) continue;
      const fn = line.match(/^(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)/);
      if (fn) found.push({ name: fn[1], file: path, line: j + 1 });
      // ⛔ Whether or not it matched, stop: the next meaningful line after the
      // attribute is the item it applies to. Continuing would attribute a later
      // function to this attribute and invent a command that is not one.
      break;
    }
  }
  return found;
}

// ─────────────────────────────────────────────────────────────────────────────
// What is registered
// ─────────────────────────────────────────────────────────────────────────────

/**
 * ⛔ Pulls the roster out of `generate_handler![ ... ]` by walking brackets, not
 * by regex. The list contains comments and spans hundreds of lines; a lazy
 * `\[([\s\S]*?)\]` stops at the first `]` inside a comment or an attribute and
 * silently reads a fraction of the roster as the whole of it.
 */
function registered() {
  const text = readFileSync(MAIN, 'utf8');
  const at = text.indexOf('generate_handler![');
  if (at === -1) return null;
  const open = text.indexOf('[', at);
  let depth = 0;
  let close = -1;
  for (let i = open; i < text.length; i += 1) {
    if (text[i] === '[') depth += 1;
    else if (text[i] === ']') {
      depth -= 1;
      if (depth === 0) {
        close = i;
        break;
      }
    }
  }
  if (close === -1) return null;
  return text
    .slice(open + 1, close)
    .replace(/\/\/[^\n]*/g, '') // line comments, which the roster uses to group
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .split(',')
    .map((s) => s.trim())
    .filter(Boolean);
}

// ─────────────────────────────────────────────────────────────────────────────
// The comparison
// ─────────────────────────────────────────────────────────────────────────────

// ⚠ `walk` from `scripts/lib/files.mjs` — the repository's one directory
// walker. This file hand-rolled a fifth beside it while importing `ROOT` from
// the very module that exports it. `walk` also skips build directories, which a
// walk over `src-tauri/src` happens not to need today and would need the moment
// anything generated landed there.
const declared = walk(SRC, { match: /\.rs$/ }).flatMap(declaredIn);
const roster = registered();
const problems = [];

if (roster === null) {
  process.stderr.write(
    '⛔ THE ROSTER COULD NOT BE READ — no balanced `generate_handler![ … ]` in main.rs.\n' +
      '   The gate cannot answer its question, so it fails rather than passing.\n',
  );
  process.exit(1);
}

// ⛔ Anti-vacuity, both sides. Either set collapsing to nothing means the parse
// broke, and a "clean" result would be a lie.
if (declared.length < MIN_COMMANDS) {
  process.stderr.write(
    `⛔ THE SCAN FOUND ONLY ${declared.length} COMMANDS, EXPECTED AT LEAST ${MIN_COMMANDS}.\n` +
      '   The parse has broken — an attribute spelled a new way, or a file moved.\n' +
      '   Failing rather than reporting a clean sweep of nothing.\n',
  );
  process.exit(1);
}
if (roster.length < MIN_COMMANDS) {
  process.stderr.write(
    `⛔ THE ROSTER PARSED TO ONLY ${roster.length} ENTRIES, EXPECTED AT LEAST ${MIN_COMMANDS}.\n` +
      '   The bracket walk has broken. Failing rather than reporting nothing.\n',
  );
  process.exit(1);
}

const rosterSet = new Set(roster);
const declaredSet = new Set(declared.map((d) => d.name));

for (const command of declared) {
  if (!rosterSet.has(command.name)) {
    problems.push({
      category: 'unregistered',
      detail: `${command.name} — declared at ${command.file.slice(ROOT.length + 1)}:${command.line}, absent from generate_handler!`,
    });
  }
}

for (const name of roster) {
  if (!declaredSet.has(name)) {
    problems.push({
      category: 'phantom',
      detail: `${name} — in generate_handler!, but no #[tauri::command] declares it`,
    });
  }
}

// ⚠ A name appearing twice in the roster compiles, and reads as two commands to
// anybody counting the list.
const seen = new Set();
for (const name of roster) {
  if (seen.has(name)) {
    problems.push({
      category: 'duplicate',
      detail: `${name} — listed more than once in generate_handler!`,
    });
  }
  seen.add(name);
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ THE THIRD DIRECTION: REGISTERED, AND CALLED BY NOTHING
// ─────────────────────────────────────────────────────────────────────────────

/**
 * ⛔⛔ **A COMMAND THE PAGE NEVER CALLS IS THE SAME DEFECT FROM THE OTHER END.**
 *
 * ▶ Wiring review, 2026-09-17. The two checks above catch a command that is
 * *declared and not registered* and one that is *registered and not declared*.
 * ⛔ Neither can see the third case, which is the one the review actually found
 * **seven times**: a command that is declared, registered, handled, tested —
 * and that **no line in `src/` ever invokes**.
 *
 * ▶ Three of the seven were a second recording path (`record_start`,
 * `record_stop`, `transport_record`) duplicating ordering logic that
 * `transport_toggle_record` now owns; two were missing CONTROLS rather than dead
 * code (`audio_clear_xruns` showed an xrun count with no way to reset it;
 * `device_close_editor` meant a hosted plugin's window could be opened and never
 * closed); and two were superseded by the meter snapshot.
 *
 * ⚠ **This is the defect this project has recorded more than any other**, and
 * until now the gate could only see half of it.
 *
 * # ⛔ WHY IT IS A LIST WITH REASONS AND NOT AN ALLOWANCE
 *
 * A command may legitimately have no caller in `src/`: it can be invoked from
 * another Rust command, from a sidecar, or from a window that does not exist
 * yet. ▶ Every one of those is a DECISION, and a decision belongs in writing
 * beside the thing it is about. An empty exemption list would make this gate
 * unusable; an undocumented one would make it meaningless.
 */
const CALLED_ONLY_BY_RUST = {
  // ⚠ Answered by the page rather than asked of it — Tauri's own lifecycle.
  splash_finished: 'the splash window calls it from its own bundle, not from src/',
};

/**
 * Every command name the page actually invokes.
 *
 * ⚠ **The string, not the identifier.** `callBackend('mixer_state')` and
 * `callBackendResult('mixer_state')` are the two doors, and both take the name
 * as a literal — so a quoted-string scan over `src/` is exactly the set the page
 * can reach. ⛔ Scanning for the bare identifier would match a comment and a
 * doc-string, which is the failure `[[ronin-gates-that-match-their-own-text]]`
 * records.
 */
function invokedFromThePage() {
  const found = new Set();
  for (const file of walk(join(ROOT, 'src'), { match: /\.(ts|tsx)$/ })) {
    // ⚠ Tests are excluded deliberately: a mock that names a command is not a
    // caller, and a command kept alive only by its own test is exactly the
    // dead mechanism this is looking for.
    if (/\.(test|spec)\.tsx?$/.test(file)) continue;
    const text = readFileSync(file, 'utf8');
    for (const match of text.matchAll(
      /callBackend(?:Result)?\s*(?:<[^>]*>)?\s*\(\s*'([a-z0-9_]+)'/g,
    )) {
      found.add(match[1]);
    }
    // ⚠ A handful of call sites pass the name through a variable or a template.
    // Those are matched as plain quoted snake_case tokens, which over-collects
    // slightly — and over-collecting is the safe direction here: it can only
    // hide a dead command, never invent one, and the alternative is a gate that
    // fails on a legitimate call it could not see.
    for (const match of text.matchAll(/'([a-z][a-z0-9]*(?:_[a-z0-9]+)+)'/g)) {
      found.add(match[1]);
    }
  }
  return found;
}

const invoked = invokedFromThePage();
if (invoked.size < 40) {
  process.stderr.write(
    `⛔ ONLY ${invoked.size} COMMAND NAMES WERE FOUND IN src/, EXPECTED FAR MORE.\n` +
      '   The scan has broken, and a gate that found nothing must not report a clean sweep.\n',
  );
  process.exit(1);
}

for (const name of roster) {
  if (invoked.has(name)) continue;
  if (Object.hasOwn(CALLED_ONLY_BY_RUST, name)) continue;
  problems.push({
    category: 'uncalled',
    detail:
      `${name} — registered, and no line in src/ invokes it. Either give it the control ` +
      'it is missing, delete it, or add it to CALLED_ONLY_BY_RUST with the reason.',
  });
}

const TITLES = {
  unregistered:
    '⛔⛔ DECLARED BUT NEVER REGISTERED — invisible to the page, with no error anywhere',
  phantom: '⛔ IN THE ROSTER BUT NEVER DECLARED — a name that outlived its function',
  duplicate: '⚠ LISTED TWICE',
  uncalled: '⛔⛔ REGISTERED BUT CALLED BY NOTHING — a feature the page cannot reach',
};

if (problems.length === 0) {
  process.stdout.write(
    `commands: clean — ${declared.length} declared, ${roster.length} registered, sets identical\n`,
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
process.stderr.write(`commands: ${problems.length} problem(s). The build stops here.\n`);
process.exit(1);
