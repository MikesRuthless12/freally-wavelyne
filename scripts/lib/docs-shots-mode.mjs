/**
 * ⛔⛔ **WHETHER THE DOCUMENTATION SCREENSHOTS ARE COMPARED OR REWRITTEN.**
 *
 * ▶ Review, 2026-09-24 (CRH10). `e2e/docs-shots.spec.ts` wrote unless
 * `DOCS_SHOTS=check`, and `npm run test:e2e` is a bare `playwright test`, which
 * runs every project — so the ordinary e2e command re-rendered `docs/img/` and
 * its manifest over the reviewed pictures, and the drift gate then compared the
 * build against itself.
 *
 * ⚠ **Compare unless WRITING was asked for by name.** `npm run docs:shots` is
 * the one door that writes, and it sets `DOCS_SHOTS=write` itself
 * (`scripts/docs-shots.mjs`). ⛔ An unknown value is refused: `wirte` silently
 * comparing is somebody who meant to re-render and believes they did.
 *
 * ⚠ In `scripts/lib` rather than in the spec so that vitest can reach it — a
 * decision that lives only inside a Playwright file is one no unit test runs.
 *
 * @param {string | undefined} value `process.env.DOCS_SHOTS`
 * @returns {'check' | 'write'}
 */
export function docsShotsMode(value) {
  if (value === undefined || value === '' || value === 'check') return 'check';
  if (value === 'write') return 'write';
  throw new Error(
    `⛔ DOCS_SHOTS="${value}" is not a mode. It is "check" (the default) or "write" — ` +
      'and writing is `npm run docs:shots`.',
  );
}
