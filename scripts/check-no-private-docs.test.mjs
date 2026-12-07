/**
 * ⛔⛔ **NO PRIVATE DOCUMENT ON THE SITE, NONE OF ITS FINGERPRINTS EITHER —
 * TASK-341.** `check-no-private-docs.mjs`, copied from Freally Handscore and
 * watched failing here on a planted private file name and on a task id in a site
 * page, as its task asks. Since 2026-11-30 the planning docs are committed (the
 * owner: every doc on GitHub); what the site would serve is what is judged.
 */

import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

import { afterEach, describe, expect, it } from 'vitest';

import { problemsOf, published } from './check-no-private-docs.mjs';
import { committableFiles } from './lib/files.mjs';

const PAGE = '<p>Four producers in one session. VST 3 and CLAP, out of process.</p>';

/** A public tree like this one: the site's pages and kit, a script, the public runbook. */
const PUBLIC = {
  'README.md': '# Freally Wavelyne',
  'docs/index.html': PAGE,
  'docs/changelog.html': '<li>Exports carry hosted plugins</li>',
  'docs/i18n/de.json': '{"x": "Vier Produzenten"}',
  'docs/kit/kit.js': 'export const x = 1;',
  'docs/runbooks/crash.md': '# When Wavelyne stops',
  'docs/legal/vst3-sdk.md': '# The VST 3 SDK is MIT',
  'scripts/live-to-do.mjs': '// writes the owner’s checklist',
};

const roots = [];
afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function tree(files) {
  const root = mkdtempSync(join(tmpdir(), 'private-docs-'));
  roots.push(root);
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return root;
}

/** The problems of a tree whose every file would be published. */
const check = (files) => problemsOf(tree(files), Object.keys(files));

describe('check-no-private-docs', () => {
  it('passes a public tree, and reads its site', () => {
    const { findings, scanned } = check(PUBLIC);
    expect(findings).toEqual([]);
    expect(scanned).toBe(6);
  });

  it('⛔⛔ commits a planning doc anywhere, and the site publishes none (owner, 2026-11-30)', () => {
    // Every doc lives on GitHub now; publish.py's private() keeps them all off the site.
    for (const path of [
      'docs/product-roadmap.md',
      'docs/build-instruments-prompts.md',
      'docs/unique-features-approval.md',
      'docs/product-vision.md',
      'docs/style-deep-research-11.md',
      'docs/prd.md',
      'docs/competitor-ableton.md',
      'vision.json',
      'docs/vision.json',
      'HANDOFF.md',
      'docs/handoff-2026-10-28.md',
      'Live-To-Do-Now.md',
      'docs/runbooks/release.md',
      'notes.private.md',
      'private/plan.txt',
      'docs/private/plan.txt',
      'docs/research/corpus/a.json',
      'docs/product-roadmap.records-2026-11-24.md',
      'docs/product-roadmap.md.before-fleet-display.bak',
    ]) {
      expect(check({ ...PUBLIC, [path]: '# plan, TASK-12' }).findings, path).toEqual([]);
      expect(published(path), path).toBe(false);
    }
    expect(published('docs/legal/vst3-sdk.md')).toBe(true);
    expect(published('docs/runbooks/crash.md')).toBe(true);
    expect(published('docs/index.html')).toBe(true);
  });

  it('⛔⛔ fails a private name the site WOULD serve, a FOLDER of one included', () => {
    // ⚠ `*[Rr]oadmap*` ignored a folder and everything in it; a name rule that
    // read only the path's last part let a force-added `docs/roadmap/x.txt` by.
    for (const [path, why] of [
      ['docs/product-roadmap.html', /the roadmap/],
      ['docs/roadmap/x.txt', /the roadmap/],
      ['docs/Roadmap/phase-1/notes.txt', /the roadmap/],
      ['docs/build-audio-prompts/a.html', /a build specification/],
      ['docs/unique-features/a.txt', /the unique features/],
      ['docs/product-vision/brand.png', /the product vision/],
      ['docs/style-deep-research/vol-1.txt', /a research volume/],
      ['docs/old.private.md/plan.txt', /a private document/],
    ]) {
      const { findings } = check({ ...PUBLIC, [path]: '# plan' });
      expect(findings.join('\n'), path).toMatch(why);
      expect(findings.join('\n'), path).toContain(path);
      // ⚠ Said once, though the folder and the file may both match.
      expect(
        findings.filter((f) => f.startsWith(`${path}:`)),
        path,
      ).toHaveLength(1);
    }
  });

  it('⚠ keeps the public runbook public, even as a folder, as `!` does in .gitignore', () => {
    const files = Object.entries(PUBLIC).filter(([path]) => path !== 'docs/runbooks/crash.md');
    const { findings } = check({
      ...Object.fromEntries(files),
      'docs/runbooks/crash.md/shot.png': 'png',
    });
    expect(findings).toEqual([]);
  });

  it('⛔⛔ fails a task id in a site page, and the private docs’ other fingerprints', () => {
    for (const [path, text, why] of [
      ['docs/changelog.html', '<li>Sharing what you made (TASK-084)</li>', /a task id: TASK-084/],
      ['docs/search-index.js', 'x("TASK-037A")', /a task id: TASK-037A/],
      ['docs/i18n/de.json', '{"x": "Open Question 2"}', /an Open Question/],
      ['docs/features.html', '<p>Planned with PLAID</p>', /the planning tool/],
      ['docs/legal/vst3-sdk.md', 'see docs/prd.md § 15', /a private file’s name: prd\.md/],
      ['docs/shots.config.ts', '// a row in Live-To-Do.md', /a private file’s name: Live-To-Do/],
    ]) {
      const { findings } = check({ ...PUBLIC, [path]: text });
      expect(findings.join('\n'), path).toMatch(why);
      expect(findings.join('\n'), path).toContain(`${path}:1`);
    }
  });

  it('reads the site only: a task id in a script is not published, nor is collaboration.md', () => {
    const { findings } = check({
      ...PUBLIC,
      'scripts/check.mjs': '// TASK-341',
      'docs/legal/collaboration.md': '| C5 | blocks TASK-160 |',
    });
    expect(findings).toEqual([]);
  });

  it('⛔ asks git what a commit carries: tracked, and untracked but not ignored', () => {
    const root = tree({
      '.gitignore': '/docs/prd.md\n',
      'docs/prd.md': '# private, and ignored',
      'docs/index.html': PAGE,
      'docs/new-page.html': PAGE,
    });
    execFileSync('git', ['init', '--quiet'], { cwd: root });
    execFileSync('git', ['add', 'docs/index.html'], { cwd: root });
    expect(committableFiles(root)).toEqual(['.gitignore', 'docs/index.html', 'docs/new-page.html']);
  });
});
