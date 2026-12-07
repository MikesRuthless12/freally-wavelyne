/**
 * ⛔⛔ **NO INSTALLER ON GITHUB, EVER** — the owner, 2026-12-05 (the global rule): *"never post them on
 * github ... they can build the project and release files/target on their own machine"*; *"i want
 * them locally on my machine only, ever, so that you can test them"*. And with it, *The updater:
 * every app keeps one*: the updater and its signing stay, and nothing is published until he says
 * where the update files live.
 *
 * Held here: no workflow uploads a build (an artifact anyone signed in can download, a release
 * asset, a draft); the release workflow stops at its first step; `release:upload` refuses before
 * it reads anything. Test screenshots and logs are not builds, so the splash evidence may stay.
 */

import { spawnSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { ROOT } from './lib/files.mjs';

const WORKFLOWS = join(ROOT, '.github', 'workflows');

/** Each workflow's text, by file name, line endings made plain. */
const workflows = Object.fromEntries(
  readdirSync(WORKFLOWS)
    .filter((name) => /\.ya?ml$/.test(name))
    .map((name) => [name, readFileSync(join(WORKFLOWS, name), 'utf8').replaceAll('\r\n', '\n')]),
);

/** The `path:` block of every `upload-artifact` step in `text`. */
function uploadedPaths(text) {
  const steps = text.split(/\n(?= +- (?:name|uses):)/);
  return steps
    .filter((step) => step.includes('actions/upload-artifact'))
    .map((step) => /\n +path: ?\|?\n?([\s\S]*?)(?:\n +[a-z-]+:|$)/.exec(step)?.[1] ?? step);
}

/** What a build is: an installer, a bundle, a plugin, an archive of one. */
const BUILD =
  /bundle\/|\.(?:exe|msi|msix|dmg|pkg|AppImage|deb|rpm|vst3|clap|app\.tar\.gz|nsis\.zip|sig)\b|latest\.json/;

describe('⛔⛔ no installer on GitHub, ever', () => {
  it('no workflow uploads a build as an artifact', () => {
    for (const [name, text] of Object.entries(workflows)) {
      for (const path of uploadedPaths(text)) {
        expect(BUILD.test(path), `${name} uploads a build: ${path.trim()}`).toBe(false);
      }
    }
  });

  it('no workflow puts anything on a release unless it has stopped first', () => {
    for (const [name, text] of Object.entries(workflows)) {
      const upload = text.search(
        /gh release (?:upload|create)|softprops\/action-gh-release|tauri-action/,
      );
      if (upload === -1) continue;
      const stop = text.indexOf('- name: no installer on GitHub');
      expect(stop, `${name} can publish and never stops`).toBeGreaterThan(-1);
      expect(stop, `${name} stops only after it publishes`).toBeLessThan(upload);
    }
  });

  it('the release workflow stops at its first step', () => {
    const text = workflows['release.yml'];
    const steps = text.indexOf('    steps:\n');
    const firstStep = text.indexOf('      - ', steps);
    expect(text.slice(firstStep, firstStep + 60)).toContain('- name: no installer on GitHub');
    expect(text.slice(firstStep, text.indexOf('\n\n', firstStep))).toContain('exit 1');
  });

  it('release:upload refuses before it reads or sends anything', () => {
    const run = spawnSync(process.execPath, [join(ROOT, 'scripts', 'release-upload.mjs')], {
      cwd: ROOT,
      encoding: 'utf8',
      timeout: 60_000,
    });
    expect(run.status).toBe(1);
    expect(run.stderr).toContain('no installer goes to GitHub');
  });
});
