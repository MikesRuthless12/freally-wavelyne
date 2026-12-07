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
 * `[[lesson-gates-that-match-their-own-text]]`: a bare identifier matches the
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

import { commandCallers, withoutComments } from './lib/callers.mjs';
import { ROOT, walk } from './lib/files.mjs';
import { balancedBody, reportByCategory } from './lib/gate.mjs';
import { isMain } from './lib/playbook.mjs';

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
 * ⛔ **The path a command in `file` is registered by** — `''` for `main.rs`,
 * `score::` for `src-tauri/src/score.rs` — so a declared name and a roster entry
 * are compared exactly as `generate_handler!` reads them.
 *
 * ▶ TASK-351 put the first command outside `main.rs` (`score::score`, Freally
 * Handscore's bridge). Compared on the bare name, a roster entry `score::score`
 * and a declared `score` read as one phantom and one unregistered command.
 * ⚠ Compared on the bare name the OTHER way, a `score` in `main.rs` would have
 * passed for the module's.
 */
function modulePath(file) {
  const relative = file
    .slice(SRC.length + 1)
    .replaceAll('\\', '/')
    .replace(/\.rs$/, '');
  if (relative === 'main') return '';
  return `${relative.replace(/\/mod$/, '').replaceAll('/', '::')}::`;
}

/** ⚠ The name the page invokes: Tauri registers a command by its last path segment. */
const commandName = (entry) => entry.split('::').pop();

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
  const module = modulePath(path);
  const found = [];
  for (let i = 0; i < lines.length; i += 1) {
    if (!/^\s*#\[(?:tauri::)?command\b/.test(lines[i])) continue;
    for (let j = i + 1; j < lines.length; j += 1) {
      const line = lines[j].trim();
      if (line === '' || line.startsWith('//') || line.startsWith('#[')) continue;
      const fn = line.match(/^(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)/);
      if (fn) found.push({ name: `${module}${fn[1]}`, file: path, line: j + 1 });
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
  const body = balancedBody(text, text.indexOf('[', at));
  if (body === null) return null;
  return body
    .replace(/\/\/[^\n]*/g, '') // line comments, which the roster uses to group
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .split(',')
    .map((s) => s.trim())
    .filter(Boolean);
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ THE FOURTH DIRECTION: CALLED BY THE PAGE, AND SERVED BY NOTHING
// ─────────────────────────────────────────────────────────────────────────────

/**
 * ⛔ **A page call naming its command**: either door (`callBackend`,
 * `callBackendResult`), a type argument one bracket deep, a literal name — over
 * as many lines as Prettier broke the call into.
 */
const PAGE_CALL =
  /\bcallBackend(?:Result)?\s*(?:<(?:[^<>]|<[^<>]*>)*>)?\s*\(\s*(['"`])([a-z0-9_]+)\1/g;

/**
 * ⛔⛔ **A PAGE CALL TO A COMMAND RUST NEVER SERVES** — 425.2's last batch.
 *
 * ▶ How F2R6 hid: the page called `callBackend('lyric_lane_ask')`, no
 * `#[tauri::command]` declared it, and every check above passed — they ask
 * what Rust declares of the page, never what the page asks of Rust. The call
 * was refused at runtime, in the shipped app, and its `.catch` swallowed it.
 *
 * ⚠ **What it reads, and what it cannot.** Every `callBackend('name')` and
 * `callBackendResult('name')` with the name written there — every door into
 * Tauri goes through those two (`src/lib/backend.ts`). A name handed through a
 * variable (`commit(command, …)`, a table) is not read: the broad scan the
 * third direction uses counts every quoted `snake_case` token, and as a list
 * of what the page CALLS it would name scene nodes and the score bridge's own
 * commands. ⚠ The score bridge's commands travel inside the one `score`
 * command, named to its seam's `invoke` — never to `callBackend` — and its own
 * check (`bridge-refused`) holds them.
 *
 * @param {{ path: string, text: string }[]} sources the page's non-test files
 * @param {Set<string>} served every command name the page can reach
 * @returns {{ name: string, path: string, line: number }[]} each call to a name
 *   not served, where it stands
 */
export function missingCommands(sources, served) {
  const missing = [];
  for (const { path, text } of sources) {
    // ⚠ Comments blanked, lines kept: a line number still means its line.
    const code = withoutComments(text);
    for (const hit of code.matchAll(PAGE_CALL)) {
      const name = hit[2];
      if (served.has(name)) continue;
      const at = hit.index + hit[0].lastIndexOf(name);
      missing.push({ name, path, line: code.slice(0, at).split('\n').length });
    }
  }
  return missing;
}

// ─────────────────────────────────────────────────────────────────────────────
// The comparison
// ─────────────────────────────────────────────────────────────────────────────

function main() {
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
   * The page's own sources, which both caller scans read — every command name the
   * page actually invokes is found in them.
   *
   * ⚠ **The string, not the identifier.** `callBackend('mixer_state')` and
   * `callBackendResult('mixer_state')` are the two doors, and both take the name
   * as a literal — so a quoted-string scan over `src/` is the starting set. ⛔
   * Scanning for the bare identifier would match a comment and a doc-string,
   * which is the failure `[[lesson-gates-that-match-their-own-text]]` records.
   *
   * ⛔⛔ **AND A CALL INSIDE A WRAPPER NOBODY CALLS IS NOT A CALL — CRH9,
   * 2026-09-24.** ▶ `device_group_add` and `project_flush` passed this gate
   * because `plugins.ts` exports `addToGroup` and `project.ts` exports
   * `flushJournal`, and **nothing imports either**. The scan is now
   * `scripts/lib/callers.mjs` (unit tested in `scripts/callers.test.mjs`): a
   * name inside an exported top-level declaration counts only if that export is
   * referenced outside itself, and a comment is not a caller. ⚠ One hop — its
   * header says what it cannot see.
   */
  function pageSources() {
    const sources = [];
    for (const file of walk(join(ROOT, 'src'), { match: /\.(ts|tsx)$/ })) {
      // ⚠ Tests are excluded deliberately: a mock that names a command is not a
      // caller, and a command kept alive only by its own test is exactly the
      // dead mechanism this is looking for. ⛔ The same exclusion decides what
      // counts as a REFERENCE to a wrapper: a wrapper only a test imports is dead.
      if (/\.(test|spec)\.tsx?$/.test(file)) continue;
      sources.push({
        path: file.slice(ROOT.length + 1).replaceAll('\\', '/'),
        text: readFileSync(file, 'utf8'),
      });
    }
    return sources;
  }

  const sources = pageSources();
  const { invoked, stranded } = commandCallers(sources);
  if (invoked.size < 40) {
    process.stderr.write(
      `⛔ ONLY ${invoked.size} COMMAND NAMES WERE FOUND IN src/, EXPECTED FAR MORE.\n` +
        '   The scan has broken, and a gate that found nothing must not report a clean sweep.\n',
    );
    process.exit(1);
  }

  for (const entry of roster) {
    const name = commandName(entry);
    if (invoked.has(name)) continue;
    if (Object.hasOwn(CALLED_ONLY_BY_RUST, name)) continue;
    const wrappers = stranded.get(name);
    problems.push({
      category: 'uncalled',
      detail:
        wrappers === undefined
          ? `${name} — registered, and no line in src/ invokes it. Either give it the control ` +
            'it is missing, delete it, or add it to CALLED_ONLY_BY_RUST with the reason.'
          : `${name} — registered, and its only caller is ` +
            `${wrappers.map(({ wrapper, path }) => `\`${wrapper}\` in ${path}`).join(', ')}, ` +
            'which nothing outside itself references. Wire the wrapper to the control that ' +
            'needs it, or delete both.',
    });
  }

  // ─────────────────────────────────────────────────────────────────────────────
  // ⛔⛔ THE FORWARDED SET: FREALLY HANDSCORE'S COMMANDS, BEHIND `score` — TASK-351
  // ─────────────────────────────────────────────────────────────────────────────

  /**
   * ⛔⛔ **THE BRIDGE'S COMMANDS ARE THE PAGE'S OWN, AND THIS GATE COUNTS THEM SO.**
   *
   * ▶ Handscore's page reaches Rust through ONE Tauri command, `score`, which
   * forwards its `{ id, command, args }` envelope to
   * `crates/wavelyne-app/src/score/` (`src-tauri/src/score.rs`). The three
   * checks above see `score` and nothing behind it — so a bridge command declared
   * answered and never handled, handled and never asked for, or asked for and
   * refused would each pass them, which is this project's signature defect one
   * hop further in.
   *
   * ⚠ **Three sets, compared both ways, none a substring search:**
   *   1. **declared** — the command map's rows marked `answered`
   *      (`crates/wavelyne-app/src/score/commands.json`), the decision;
   *   2. **handled** — the registry's `ANSWERED` list (`score/registry.rs`), the
   *      first string argument of each `Handler::read(` / `Handler::mutate(` /
   *      `Handler::lesson(` (Phase M5's lessons, answered by the desk);
   *   3. **asked** — the score page's calls (every file under `src/score/`, and
   *      any file importing its seam), by `scripts/lib/callers.mjs`' one-hop rule.
   *
   * ⛔ And **a `never`, `wavelyne` or `moot` row handled is a failure by name**:
   * the first is the generator coming back in (owner, 2026-10-28: no generator in
   * Wavelyne), the other two a second door to something Wavelyne already
   * answers, or to nothing.
   */
  const SCORE = join(ROOT, 'crates', 'wavelyne-app', 'src', 'score');
  /** ⚠ A floor, not a target: Handscore had 176 commands, and the map must name them. */
  const MIN_MAPPED = 150;
  /** The fates the bridge may never answer — see `Fate::may_answer`. */
  const NEVER_ANSWERED = new Set(['never', 'wavelyne', 'moot']);

  /** @returns {{ name: string, fate: string, answered?: boolean }[] | null} */
  function commandMap() {
    try {
      const map = JSON.parse(readFileSync(join(SCORE, 'commands.json'), 'utf8'));
      return Array.isArray(map.commands) ? map.commands : null;
    } catch {
      return null;
    }
  }

  /** The names the registry's `ANSWERED` list handles, or `null` if it cannot be read. */
  function handledByTheRegistry() {
    let text;
    try {
      text = readFileSync(join(SCORE, 'registry.rs'), 'utf8');
    } catch {
      return null;
    }
    const at = text.search(/const ANSWERED: &\[Handler\] = &\[/);
    if (at === -1) return null;
    // ⚠ The list's own bracket, after the `=`: the type before it is `&[Handler]` too.
    const body = balancedBody(text, text.indexOf('= &[', at) + 3);
    if (body === null) return null;
    return [
      ...body
        .replace(/\/\/[^\n]*/g, '')
        .matchAll(/Handler::(?:read|mutate|lesson)\(\s*"([a-z0-9_]+)"/g),
    ].map((hit) => hit[1]);
  }

  /** ⚠ Whether a page file is the score page's: under `src/score/`, or through its seam. */
  const isScorePage = (path, text) =>
    path.startsWith('src/score/') || /from\s+['"][^'"]*\bscore\/lib\/ipc['"]/.test(text);

  const rows = commandMap();
  const handled = handledByTheRegistry();
  if (rows === null || rows.length < MIN_MAPPED) {
    process.stderr.write(
      `⛔ THE BRIDGE'S COMMAND MAP COULD NOT BE READ, OR NAMES ONLY ${rows?.length ?? 0} COMMANDS.\n` +
        "   crates/wavelyne-app/src/score/commands.json must give each of Handscore's commands a fate.\n",
    );
    process.exit(1);
  }
  if (handled === null || handled.length === 0) {
    process.stderr.write(
      "⛔ THE BRIDGE'S REGISTRY COULD NOT BE READ — no `const ANSWERED` list of handlers in\n" +
        '   crates/wavelyne-app/src/score/registry.rs. Failing rather than counting nothing.\n',
    );
    process.exit(1);
  }

  const fateOf = new Map(rows.map((row) => [row.name, row.fate]));
  const answeredRows = new Set(rows.filter((row) => row.answered === true).map((row) => row.name));
  const handledSet = new Set(handled);
  const scorePage = sources.filter(({ path, text }) => isScorePage(path, text));
  const scorePaths = new Set(scorePage.map(({ path }) => path));
  const asked = commandCallers(sources, { from: (path) => scorePaths.has(path) });
  const askedStrictly = new Set(
    scorePage.flatMap(({ text }) =>
      [...withoutComments(text).matchAll(/\binvoke\s*(?:<[^>]*>)?\s*\(\s*'([a-z0-9_]+)'/g)].map(
        (hit) => hit[1],
      ),
    ),
  );

  // ⚠ An answered row is either never handled, or handled and then asked for —
  // one pass decides which, and what the page fails to reach.
  for (const name of answeredRows) {
    if (!handledSet.has(name)) {
      problems.push({
        category: 'bridge-unhandled',
        detail: `${name} — answered in commands.json, and the registry has no handler for it`,
      });
      continue;
    }
    if (asked.invoked.has(name)) continue;
    const wrappers = asked.stranded.get(name);
    problems.push({
      category: 'bridge-uncalled',
      detail:
        wrappers === undefined
          ? `${name} — answered by the bridge, and the score page never asks for it`
          : `${name} — answered by the bridge, and its only caller is ` +
            `${wrappers.map(({ wrapper, path }) => `\`${wrapper}\` in ${path}`).join(', ')}, ` +
            'which nothing outside itself references',
    });
  }
  for (const name of handledSet) {
    const fate = fateOf.get(name);
    if (fate !== undefined && NEVER_ANSWERED.has(fate)) {
      problems.push({
        category: 'bridge-forbidden',
        detail: `${name} — handled by the bridge, and its fate is "${fate}"`,
      });
    } else if (!answeredRows.has(name)) {
      problems.push({
        category: 'bridge-undeclared',
        detail: `${name} — handled by the registry, and not marked answered in commands.json`,
      });
    }
  }
  for (const name of askedStrictly) {
    if (handledSet.has(name)) continue;
    const fate = fateOf.get(name);
    problems.push({
      category: 'bridge-refused',
      detail:
        fate === undefined
          ? `${name} — the score page invokes it, and Handscore's bridge never had it`
          : `${name} — the score page invokes it, and the bridge refuses it (its fate: "${fate}")`,
    });
  }

  // ⛔⛔ The fourth direction: what the page calls, against what Tauri serves —
  // the roster, by the name the page uses.
  const servedNames = new Set(roster.map(commandName));
  for (const { name, path, line } of missingCommands(sources, servedNames)) {
    problems.push({
      category: 'missing',
      detail: `${name} — called at ${path}:${line}, and no #[tauri::command] in generate_handler! serves it`,
    });
  }

  const TITLES = {
    unregistered:
      '⛔⛔ DECLARED BUT NEVER REGISTERED — invisible to the page, with no error anywhere',
    phantom: '⛔ IN THE ROSTER BUT NEVER DECLARED — a name that outlived its function',
    duplicate: '⚠ LISTED TWICE',
    uncalled: '⛔⛔ REGISTERED BUT CALLED BY NOTHING — a feature the page cannot reach',
    missing:
      '⛔⛔ CALLED BY THE PAGE AND SERVED BY NOTHING — refused at runtime, with no error anywhere',
    'bridge-forbidden':
      '⛔⛔ THE BRIDGE ANSWERS A COMMAND IT MAY NEVER ANSWER — generation, or a second door',
    'bridge-unhandled': '⛔⛔ ANSWERED IN THE COMMAND MAP, AND NO HANDLER — the page is refused',
    'bridge-undeclared': '⛔ HANDLED BY THE BRIDGE, AND NOT ANSWERED IN THE COMMAND MAP',
    'bridge-uncalled':
      '⛔⛔ ANSWERED BY THE BRIDGE AND ASKED FOR BY NOTHING — a feature the page cannot reach',
    'bridge-refused': '⛔ THE SCORE PAGE ASKS THE BRIDGE FOR A COMMAND IT REFUSES',
  };

  if (problems.length === 0) {
    process.stdout.write(
      `commands: clean — ${declared.length} declared, ${roster.length} registered, sets identical, ` +
        'every name the page calls served; ' +
        `bridge: ${handledSet.size} answered of ${rows.length} mapped, every one asked for\n`,
    );
    process.exit(0);
  }

  reportByCategory('commands', TITLES, problems);
  process.exit(1);
}

if (isMain(import.meta.url)) main();
