/**
 * The plumbing the set-comparison gates had each copied: reading one balanced
 * block out of a source file, and reporting what is wrong by category.
 *
 * ⚠ **Plumbing only.** What a gate compares, its anti-vacuity floor and its
 * exit code stay in the gate, where a reader looking for why it failed will
 * look. ⛔ A shared helper that decided whether a gate passed would be one edit
 * away from making every gate that uses it pass.
 *
 * ⚠ Deliberately dependency-free, like `files.mjs` beside it.
 */

const CLOSERS = { '[': ']', '{': '}', '(': ')' };

/**
 * ⛔ **The text inside the bracket at `open` and the one that balances it** —
 * found by walking brackets, not by regex.
 *
 * ⚠ A lazy `\[([\s\S]*?)\]` or `\{[\s\S]*?\}` stops at the first closer inside
 * a comment, an attribute or a match arm, and silently reads a fraction of the
 * block as the whole of it.
 *
 * @param {string} text
 * @param {number} open the index of the opening bracket (`-1` is allowed, and
 *   answers `null`, so an `indexOf` that found nothing needs no check of its own)
 * @returns {string | null} the text strictly between the two brackets, or `null`
 *   when there is no bracket at `open` or it is never closed — which every
 *   caller treats as a failure, never as an empty block
 */
export function balancedBody(text, open) {
  const opener = text[open];
  const closer = CLOSERS[opener];
  if (closer === undefined) return null;
  let depth = 0;
  for (let i = open; i < text.length; i += 1) {
    if (text[i] === opener) depth += 1;
    else if (text[i] === closer) {
      depth -= 1;
      if (depth === 0) return text.slice(open + 1, i);
    }
  }
  return null;
}

/**
 * Writes a gate's problems to stderr, grouped under each category's title in
 * the order `titles` lists them, then the one-line total.
 *
 * ⚠ It writes and returns. **The `process.exit(1)` stays in the gate**, so the
 * line that fails the build is in the file that owns the decision.
 *
 * @param {string} gate the name the total is reported under, e.g. `commands`
 * @param {Record<string, string>} titles category → heading
 * @param {{ category: string, detail: string }[]} problems
 */
export function reportByCategory(gate, titles, problems) {
  process.stderr.write('\n');
  for (const category of Object.keys(titles)) {
    const found = problems.filter((p) => p.category === category);
    if (found.length === 0) continue;
    process.stderr.write(`${titles[category]}\n`);
    for (const problem of found) process.stderr.write(`  · ${problem.detail}\n`);
    process.stderr.write('\n');
  }
  process.stderr.write(`${gate}: ${problems.length} problem(s). The build stops here.\n`);
}
