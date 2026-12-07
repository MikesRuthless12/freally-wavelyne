/**
 * ⛔⛔ **A BARE `playwright test` MUST NOT REWRITE `docs/img/` — REVIEW,
 * 2026-09-24 (CRH10).**
 *
 * ▶ `e2e/docs-shots.spec.ts` defaulted to WRITE unless `DOCS_SHOTS=check`, and
 * `npm run test:e2e` is a bare `playwright test` — every project, including
 * `docs-shots`. So the ordinary "run the e2e suite" command re-rendered every
 * documentation screenshot and the manifest over the reviewed ones, and then
 * the drift gate had nothing left to compare against. ⚠ Writing is now the
 * explicit path (`npm run docs:shots` sets it), and anything else compares.
 */

import { describe, expect, it } from 'vitest';

import { docsShotsMode } from './lib/docs-shots-mode.mjs';

describe('docsShotsMode', () => {
  it('⛔⛔ compares when nothing says otherwise', () => {
    expect(docsShotsMode(undefined)).toBe('check');
    expect(docsShotsMode('')).toBe('check');
  });

  it('compares when told to, and writes only when told to', () => {
    expect(docsShotsMode('check')).toBe('check');
    expect(docsShotsMode('write')).toBe('write');
  });

  it('⛔ refuses a value it does not know, rather than guessing a mode', () => {
    // ⚠ `DOCS_SHOTS=wirte` silently comparing is a person who meant to
    // re-render and believes they did.
    expect(() => docsShotsMode('wirte')).toThrow(/DOCS_SHOTS/);
  });
});
