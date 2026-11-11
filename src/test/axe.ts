/**
 * ⛔ **AXE, AS EVERY LAYOUT TEST RUNS IT** — the M7–M10 `/simplify`: the same run and the same
 * report were copied into each face's, panel's and dialog's test.
 *
 * WCAG 2.1 A and AA over `root` (the whole page unless a test names less), each violation said
 * as one line: the rule, where, and axe's own summary of what to fix. ⚠ Colour contrast is off:
 * jsdom lays nothing out, so contrast is measured from the tokens instead (`kit.contrast.test.ts`,
 * `tokens.contrast.test.ts`).
 */

/** Every WCAG 2.1 A and AA violation under `root`, one line each; `[]` when there are none. */
export async function violations(root: Element = document.body): Promise<string[]> {
  const { default: axe } = await import('axe-core');
  const result = await axe.run(root, {
    runOnly: { type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'] },
    rules: { 'color-contrast': { enabled: false } },
  });
  return result.violations.flatMap(({ id, nodes }) =>
    nodes.map(({ target, failureSummary }) => `${id} at ${target.join(' ')}: ${failureSummary}`),
  );
}
