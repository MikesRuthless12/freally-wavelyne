import { describe, expect, it } from 'vitest';

import { ALLOWED, blocking, stale } from './check-npm-audit.mjs';

/**
 * ⛔ **`npm audit`, high and above, with one advisory allowed by name** — the
 * gate `ci:local` runs as `npm-audit`. These hold the filter itself, so an
 * allowance can never widen into "every zod finding" or "every dev finding"
 * without going red here.
 */

const ZOD = 'GHSA-mrhx-c7xc-m3w5';

/** An advisory as `npm audit --json` writes it inside a `via` array. */
const advisory = (name, ghsa, severity) => ({
  source: 1,
  name,
  dependency: name,
  title: `${name} advisory`,
  url: `https://github.com/advisories/${ghsa}`,
  severity,
  range: '*',
});

/** A report holding `vulnerabilities`. */
const report = (vulnerabilities) => ({ auditReportVersion: 2, vulnerabilities });

describe('check-npm-audit', () => {
  it('allows exactly the zod advisory, and says why', () => {
    expect(Object.keys(ALLOWED)).toEqual([ZOD]);
    expect(ALLOWED[ZOD]).toMatch(/dev/i);
  });

  it('passes the allowed advisory and the packages that only reach it', () => {
    const found = report({
      zod: { name: 'zod', severity: 'high', via: [advisory('zod', ZOD, 'high')] },
      '@reticlehq/core': { name: '@reticlehq/core', severity: 'high', via: ['zod'] },
    });
    expect(blocking(found)).toEqual([]);
  });

  it('fails a high or critical advisory that is not allowed', () => {
    const found = report({
      vite: {
        name: 'vite',
        severity: 'high',
        via: [advisory('vite', 'GHSA-9jrq-w75r-8gcw', 'high')],
      },
      left: {
        name: 'left',
        severity: 'critical',
        via: [advisory('left', 'GHSA-aaaa-bbbb-cccc', 'critical')],
      },
    });
    expect(blocking(found).map((hit) => hit.ghsa)).toEqual([
      'GHSA-9jrq-w75r-8gcw',
      'GHSA-aaaa-bbbb-cccc',
    ]);
  });

  it('leaves a moderate or low advisory to the report, as --audit-level=high did', () => {
    const found = report({
      '@vitest/mocker': {
        name: '@vitest/mocker',
        severity: 'moderate',
        via: [advisory('@vitest/mocker', 'GHSA-qxg6-89mg-rqv8', 'moderate')],
      },
    });
    expect(blocking(found)).toEqual([]);
  });

  it('fails a second advisory on the allowed package', () => {
    const found = report({
      zod: {
        name: 'zod',
        severity: 'high',
        via: [advisory('zod', ZOD, 'high'), advisory('zod', 'GHSA-zzzz-yyyy-xxxx', 'high')],
      },
    });
    expect(blocking(found).map((hit) => hit.ghsa)).toEqual(['GHSA-zzzz-yyyy-xxxx']);
  });

  it('names an allowance the audit no longer finds, so it can be taken out', () => {
    expect(stale(report({}))).toEqual([ZOD]);
    const still = report({
      zod: { name: 'zod', severity: 'high', via: [advisory('zod', ZOD, 'high')] },
    });
    expect(stale(still)).toEqual([]);
  });
});
