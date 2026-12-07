/**
 * ⛔ **The feature probes' list holds** (`scripts/lib/probe-features.mjs`) — the owner, 2026-11-16:
 * every CDP check written for a feature is in the suite, to be run again with a full app leg.
 *
 * ▶ The probes drive the release app and cannot run in a test. What CAN rot without anybody
 * running them is checked here: a probe nobody listed, a listed probe that is gone, an id that
 * is no feature, an import that points nowhere, and the folding of a probe's output into checks.
 */

import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';

import { describe, expect, it } from 'vitest';

import { ROOT } from './lib/files.mjs';
import {
  FEATURES_DIR,
  FEATURE_PROBES,
  featureIds,
  foldFeatureOutput,
} from './lib/probe-features.mjs';

const COVERAGE = JSON.parse(readFileSync(join(ROOT, 'e2e', 'app', 'coverage.json'), 'utf8'));
const FEATURES = new Set(COVERAGE.features.map((feature) => feature.id));

/** Every relative import of a script, as the file it names. */
function importsOf(file) {
  const text = readFileSync(file, 'utf8');
  return [...text.matchAll(/from\s+'(\.{1,2}\/[^']+)'/g)].map((match) =>
    resolve(dirname(file), match[1]),
  );
}

describe('the feature probes', () => {
  it('lists every probe in the folder, and every listed probe is there', () => {
    const inFolder = readdirSync(FEATURES_DIR)
      .filter((name) => name.endsWith('.mjs'))
      .sort();
    const listed = FEATURE_PROBES.map((probe) => probe.file).sort();
    expect(listed).toEqual(inFolder);
    expect(new Set(listed).size).toBe(listed.length);
  });

  it('names only features of coverage.json, each probe at least one', () => {
    for (const probe of FEATURE_PROBES) {
      expect(probe.ids.length, probe.file).toBeGreaterThan(0);
      for (const id of probe.ids) expect(FEATURES.has(id), `${probe.file}: ${id}`).toBe(true);
    }
    expect(featureIds().length).toBeGreaterThanOrEqual(FEATURE_PROBES.length);
  });

  it('says of each what it proves, what built it, and how it is run', () => {
    for (const probe of FEATURE_PROBES) {
      expect(probe.what.length, probe.file).toBeGreaterThan(20);
      expect(probe.task, probe.file).toMatch(/^TASK-\d+[A-Z]?$/);
      expect(probe.runs.length, probe.file).toBeGreaterThan(0);
      expect(probe.ran === null || /^\d{4}-\d{2}-\d{2}$/.test(probe.ran), probe.file).toBe(true);
    }
  });

  it.each(
    [
      ...FEATURE_PROBES.map((probe) => join(FEATURES_DIR, probe.file)),
      ...readdirSync(join(FEATURES_DIR, 'measure'))
        .filter((name) => name.endsWith('.mjs'))
        .map((name) => join(FEATURES_DIR, 'measure', name)),
    ].map((file) => [file.slice(ROOT.length + 1).replaceAll('\\', '/'), file]),
  )('%s imports only files that exist', (_name, file) => {
    const imports = importsOf(file);
    // ⛔ A probe moved here from a scratch folder imports the helpers: none is a no-import file.
    expect(imports.length).toBeGreaterThan(0);
    for (const target of imports) expect(existsSync(target), target).toBe(true);
  });

  it('every probe writes under the folder the runner names, and starts the release app itself', () => {
    for (const probe of FEATURE_PROBES) {
      const text = readFileSync(join(FEATURES_DIR, probe.file), 'utf8');
      expect(text, probe.file).toContain('process.env.PROBE_FEATURES_OUT');
      expect(text, probe.file).toContain('driveShippedApp(');
      expect(text, probe.file).toContain('wavelyneIsRunning()');
      expect(text, probe.file).not.toContain('target/perf-runs');
    }
  });
});

describe("a probe's output, folded into checks", () => {
  const probe = { file: 'x.mjs', ids: ['mixer.a', 'mixer.b'] };

  it('names each PASS and FAIL by the probe’s ids', () => {
    const checks = foldFeatureOutput(probe, {
      stdout: '▶ launching\nPASS  the key is lit: on true\nFAIL  the badge says so\nall green\n',
      status: 1,
    });
    expect(checks).toEqual([
      { name: '@mixer.a @mixer.b: the key is lit: on true', ok: true, why: '' },
      { name: '@mixer.a @mixer.b: the badge says so', ok: false, why: '' },
    ]);
  });

  it('says which mode a run was', () => {
    const checks = foldFeatureOutput(probe, {
      stdout: 'PASS  drawn\n',
      status: 0,
      mode: 'countin',
    });
    expect(checks[0].name).toBe('@mixer.a @mixer.b (countin): drawn');
  });

  it('a probe that threw is a failure, with its last words', () => {
    const checks = foldFeatureOutput(probe, {
      stdout: 'PASS  one thing\n',
      stderr: 'Error: an Wavelyne is open\n    at file.mjs:3\n',
      status: 1,
    });
    expect(checks.at(-1).ok).toBe(false);
    expect(checks.at(-1).name).toContain('ran to its end');
    expect(checks.at(-1).why).toContain('an Wavelyne is open');
  });

  it('a probe that checked nothing does not pass', () => {
    const checks = foldFeatureOutput(probe, { stdout: 'all green\n', status: 0 });
    expect(checks).toHaveLength(1);
    expect(checks[0].ok).toBe(false);
  });

  it('a probe that could not start is a failure', () => {
    const checks = foldFeatureOutput(probe, { error: new Error('spawn ENOENT'), status: 1 });
    expect(checks).toHaveLength(1);
    expect(checks[0].ok).toBe(false);
    expect(checks[0].why).toContain('ENOENT');
  });
});
