/**
 * ⛔⛔ **WHICH COMMANDS THE PAGE CAN ACTUALLY REACH — ONE HOP DEEPER THAN A
 * STRING SEARCH.**
 *
 * ▶ Review, 2026-09-24 (CRH9). `check-commands.mjs` counted any quoted command
 * name in `src/` as a caller. `device_group_add` passed because `plugins.ts`
 * exports an `addToGroup` that calls it, and `project_flush` because
 * `project.ts` exports a `flushJournal` — and nothing imports either wrapper.
 * A command behind a wrapper nobody calls is exactly as unreachable as one with
 * no wrapper at all; the gate just could not see the hop.
 *
 * ## ⚠ What this decides, and what it deliberately does not
 *
 * 1. **Comments are not callers.** A line or block comment that STARTS a line
 *    is blanked before anything is read — which is how every comment in this
 *    tree is written, and where "this used to call `project_flush`" lives.
 *    ⚠ A trailing comment after code is not stripped: finding one reliably
 *    needs a tokenizer that understands strings and regex literals, and a
 *    tokenizer that misreads a `/'/g` swallows the rest of the file.
 * 2. **A call inside an EXPORTED top-level declaration counts only if that
 *    export is referenced somewhere outside its own declaration** — by an
 *    import, a call, a JSX tag. A call anywhere else counts as it always did.
 * 3. **One hop, not a call graph.** An exported function referenced only by
 *    another dead export still counts. Proving reachability from `main.tsx`
 *    would need a module resolver, and a gate that guessed at one would be
 *    wrong in ways nobody could see.
 *
 * ⚠ "Top level" is read off the layout: Prettier puts every top-level
 * statement at column 0 and indents everything inside one, so the nearest
 * preceding column-0 line that is not a closing bracket is the statement a line
 * belongs to. ⛔ If formatting ever stops being enforced, this reads wrong —
 * and the `format` gate runs in the same job.
 *
 * Plumbing only: the verdict and the exit code stay in `check-commands.mjs`.
 */

/**
 * The two shapes a command name is written in: a direct `callBackend('name')`
 * — which is the only way to catch a one-word command such as `attention` —
 * and any quoted snake_case token, for the call sites that pass the name
 * through a variable or a table.
 */
const COMMAND_SHAPES = [
  /callBackend(?:Result)?\s*(?:<[^>]*>)?\s*\(\s*'([a-z0-9_]+)'/g,
  /'([a-z][a-z0-9]*(?:_[a-z0-9]+)+)'/g,
];

/** The exported declarations whose name can be looked up elsewhere. */
const EXPORTED = [
  /^export\s+(?:default\s+)?(?:async\s+)?function\s*\*?\s*([A-Za-z_$][\w$]*)/,
  /^export\s+(?:const|let|var|class)\s+([A-Za-z_$][\w$]*)/,
];

/**
 * Blanks every comment that starts a line, keeping the line structure so line
 * numbers still mean the same thing.
 *
 * ⚠ Exported for `check-commands.mjs`' strict scan of the score page's
 * `invoke('…')` calls (TASK-351), so the two scans agree on what a comment is.
 *
 * @param {string} text
 */
export function withoutComments(text) {
  return text
    .replace(/^[ \t]*\{?\/\*[\s\S]*?\*\/\}?/gm, (comment) => comment.replace(/[^\n]/g, ' '))
    .replace(/^[ \t]*\/\/[^\n]*/gm, '');
}

/** Does this line begin a top-level statement? */
const startsStatement = (line) => /^[^\s})\]]/.test(line);

/**
 * ⚠ **`from` narrows where a CALL counts, never where a REFERENCE does** —
 * TASK-351. Freally Handscore's bridge commands are reached only through the
 * score page's seam, so `check-commands.mjs` counts their calls in the score
 * page's files alone; but a wrapper exported from there is just as alive when
 * a component elsewhere imports it, so references are still counted across
 * every source.
 *
 * @param {{ path: string, text: string }[]} sources the non-test files under `src/`
 * @param {{ from?: (path: string) => boolean }} [options] which files' calls count
 *   (all of them by default)
 * @returns {{
 *   invoked: Set<string>,
 *   stranded: Map<string, { wrapper: string, path: string }[]>,
 * }} `invoked` is every command the page reaches; `stranded` is every command
 *   seen ONLY inside exported wrappers nothing references, with those wrappers
 */
export function commandCallers(sources, { from = () => true } = {}) {
  const files = sources.map(({ path, text }) => {
    const lines = withoutComments(text).split(/\r?\n/);
    return { path, lines };
  });

  // ⚠ Every identifier in every file, counted once, so a wrapper's references
  // are a subtraction rather than a regex over the whole tree per wrapper.
  const total = new Map();
  for (const { lines } of files) {
    for (const match of lines.join('\n').matchAll(/[A-Za-z_$][\w$]*/g)) {
      total.set(match[0], (total.get(match[0]) ?? 0) + 1);
    }
  }

  const invoked = new Set();
  /** @type {Map<string, { wrapper: string, path: string, own: number }[]>} */
  const wrapped = new Map();

  for (const { path, lines } of files) {
    if (!from(path)) continue;
    // The top-level statement each line belongs to: [start, end).
    const statementOf = [];
    let start = 0;
    for (let i = 0; i < lines.length; i += 1) {
      if (startsStatement(lines[i])) start = i;
      statementOf.push(start);
    }

    for (let i = 0; i < lines.length; i += 1) {
      const named = new Set(
        COMMAND_SHAPES.flatMap((shape) => [...lines[i].matchAll(shape)].map((hit) => hit[1])),
      );
      for (const command of named) {
        const first = statementOf[i];
        const head = lines[first];
        const exported = EXPORTED.map((shape) => shape.exec(head)).find((hit) => hit !== null);

        if (exported === undefined) {
          invoked.add(command);
          continue;
        }

        const name = exported[1];
        let end = first + 1;
        while (end < lines.length && statementOf[end] === first) end += 1;
        const own = [
          ...lines
            .slice(first, end)
            .join('\n')
            .matchAll(/[A-Za-z_$][\w$]*/g),
        ].filter((token) => token[0] === name).length;
        const list = wrapped.get(command) ?? [];
        if (!list.some((entry) => entry.wrapper === name && entry.path === path)) {
          list.push({ wrapper: name, path, own });
        }
        wrapped.set(command, list);
      }
    }
  }

  const stranded = new Map();
  for (const [command, wrappers] of wrapped) {
    if (invoked.has(command)) continue;
    const live = wrappers.some(({ wrapper, own }) => (total.get(wrapper) ?? 0) - own > 0);
    if (live) invoked.add(command);
    else
      stranded.set(
        command,
        wrappers.map(({ wrapper, path }) => ({ wrapper, path })),
      );
  }
  return { invoked, stranded };
}
