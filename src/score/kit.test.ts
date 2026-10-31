/**
 * ⛔⛔ **ONE UI KIT, NOT TWO** — TASK-353.
 *
 * Freally Handscore's components wore MIDI Master's fleet kit at `41e81fd5`
 * (Handscore's `scripts/fleet.lock.json`): its knob, its command key, its
 * range and switch, its motion and its pointer helpers, and its copy of the
 * Freally UI kit. Wavelyne has its own — the UI kit in `src/ui-kit/` (synced
 * from Freally Flipcopy, held by `scripts/check-ui-kit.mjs`) and the hardware
 * set in `src/components/hardware/` and `src/components/controls/`. ⛔ Nothing
 * of the second kit comes in with Handscore's page:
 *
 * - no file of it under `src/score/`, by the kit's own file list;
 * - no import from `src/score/` that resolves into such a copy, or into a
 *   kit folder that is not Wavelyne's own;
 * - no import of Handscore's or MIDI Master's repository at all.
 */

import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

import { walk } from '../test/files';

const here = dirname(fileURLToPath(import.meta.url));
const src = resolve(here, '..');

/**
 * ⛔ **The old kit's files**, as Handscore's `scripts/fleet.lock.json` lists
 * them under `src/` at MIDI Master's `41e81fd5` — copied here, because
 * Handscore's repository leaves at phase ME.
 */
const OLD_KIT = [
  'components/Knob/Knob.css',
  'components/Knob/Knob.tsx',
  'components/Knob/cap.ts',
  'components/Knob/geometry.test.ts',
  'components/Knob/geometry.ts',
  'components/button/HardButton.tsx',
  'components/button/button.css',
  'components/button/frames.ts',
  'components/button/local.css',
  'components/hardware/Range.tsx',
  'components/hardware/Switch.tsx',
  'components/hardware/hardware.css',
  'fx/motion.json',
  'fx/motion.ts',
  'fx/playMove.ts',
  'fx/usePresence.ts',
  'lib/pointer.ts',
  'ui-kit/manifest.json',
  'ui-kit/theme.css',
];

/** The folders the old kit lived in, inside Handscore's `src/`. */
const OLD_FOLDERS = ['components/Knob', 'components/button', 'components/hardware', 'fx', 'ui-kit'];

/** ⛔ The kit folders that are Wavelyne's own, from `src/`. */
const OURS = ['ui-kit', 'components/hardware', 'components/controls', 'cursor-kit'];

const files = walk(here).filter((file) => /\.(ts|tsx|css)$/.test(file));

/** Every module a file asks for: `import … from '…'`, `import '…'`, `@import '…'`, `import('…')`. */
function importsOf(file: string): string[] {
  const text = readFileSync(file, 'utf8');
  return [
    ...text.matchAll(/\bfrom\s+['"]([^'"]+)['"]/g),
    ...text.matchAll(/\bimport\s+['"]([^'"]+)['"]/g),
    ...text.matchAll(/@import\s+(?:url\()?['"]([^'"]+)['"]/g),
    ...text.matchAll(/\bimport\(\s*['"]([^'"]+)['"]\s*\)/g),
    ...text.matchAll(/\bactual<typeof import\(\s*['"]([^'"]+)['"]/g),
  ].map((match) => match[1]!);
}

/** `src/`-relative, with forward slashes. */
const fromSrc = (path: string) => relative(src, path).split(sep).join('/');

/**
 * ⛔ **Why `file` may not import `path`**, or `null` when it may: another
 * repository's, outside `src/`, or the old kit — a copy of it inside the score
 * page, or a path of it that is not one of Wavelyne's own kit folders.
 */
function whyNot(file: string, path: string): string | null {
  if (/handscore|midi-master|midi_master|freally-bugs|fleet/i.test(path)) {
    return "another repository's";
  }
  if (!path.startsWith('.')) return null;
  const target = fromSrc(resolve(dirname(file), path));
  if (target.startsWith('..')) return 'outside src/';
  const inScore = target.startsWith('score/');
  const tail = inScore ? target.slice('score/'.length) : target;
  const old =
    OLD_KIT.some((kit) => tail === kit || tail === kit.replace(/\.\w+$/, '')) ||
    OLD_FOLDERS.some((folder) => tail.startsWith(`${folder}/`));
  const ours = !inScore && OURS.some((folder) => target.startsWith(`${folder}/`));
  return old && !ours ? 'the old kit' : null;
}

describe('one UI kit under src/score (TASK-353)', () => {
  it('reads real files and real imports', () => {
    // ⚠ The canary: the page seam, its stores and the grade's panel.
    expect(files.length).toBeGreaterThan(10);
    expect(files.flatMap(importsOf).length).toBeGreaterThan(20);
  });

  it('⛔ carries no file of the old kit', () => {
    const copied = OLD_KIT.filter((path) => existsSync(join(here, ...path.split('/'))));
    const folders = OLD_FOLDERS.filter((path) => existsSync(join(here, ...path.split('/'))));
    expect([...copied, ...folders]).toEqual([]);
  });

  it('⛔ imports no kit but Wavelyne’s own, and nothing of Handscore’s or MIDI Master’s', () => {
    const wrong = files.flatMap((file) =>
      importsOf(file)
        .map((path) => [path, whyNot(file, path)] as const)
        .filter(([, why]) => why !== null)
        .map(([path, why]) => `${fromSrc(file)}: ${path} (${why})`),
    );
    expect(wrong).toEqual([]);
  });

  it('the rule itself: an import of a copied kit fails, Wavelyne’s own passes', () => {
    // ⚠ Made-up imports from `src/score/components/Grade/`.
    const at = join(here, 'components', 'Grade', 'GradePanel.tsx');
    const fails = (path: string) => whyNot(at, path) !== null;
    expect(fails('../Knob/Knob')).toBe(true);
    expect(fails('../button/HardButton')).toBe(true);
    expect(fails('../../fx/playMove')).toBe(true);
    expect(fails('../../ui-kit/theme.css')).toBe(true);
    expect(fails('../../../components/Knob/Knob')).toBe(true);
    expect(fails('../../../../../Freally Handscore/src/components/Grade/found')).toBe(true);
    expect(fails('../../../components/hardware/HardButton')).toBe(false);
    expect(fails('../../../components/controls/Toggle')).toBe(false);
    expect(fails('../../../ui-kit/theme.css')).toBe(false);
    expect(fails('react')).toBe(false);
  });
});
