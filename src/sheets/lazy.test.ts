/**
 * ⛔⛔ **VEXFLOW IS LOADED WHEN A SHEET IS FIRST WANTED, NEVER AT COLD START** — Phase M4,
 * TASK-391, TASK-397 (the stage's own rule, `src/stage/lazy.test.ts`, TASK-371).
 *
 * "VexFlow is not in the entry chunk" is exactly "nothing `main.tsx` reaches statically imports
 * VexFlow" — which this walks, the way the build does (`test/graph.ts`). ⛔ The app reaches the
 * engraver only through its door (`open.ts`' `import()`), and this holds that:
 *
 * - no module `main.tsx` reaches statically imports `vexflow`, nor is one of the engraver's;
 * - the door is the way in: `open.ts` loads `engraver.ts` lazily and reaches no VexFlow itself;
 * - the walk sees VexFlow where it is (the engraver), and catches one planted where it is not.
 *
 * ⛔⛔ **And VexFlow comes from its Bravura entry alone** (`vexflow/bravura`: Bravura, VexFlow's
 * Custom glyphs and its text fonts' metrics) — never the bare `vexflow` entry, which bundles
 * Gonville, Leland and Petaluma too, none of them cleared (the coordinator, 2026-11-02). Every
 * module of `src/` is read for a bare `'vexflow'`, type imports included.
 */

import { mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, relative, resolve } from 'node:path';

import { afterAll, describe, expect, it } from 'vitest';

import { edgesIn, staticGraph } from './test/graph';

const ROOT = resolve(__dirname, '..', '..');

/** Every script under `dir`, from the repository's root. */
function scripts(dir: string): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(dir)) {
    const path = join(dir, entry);
    if (statSync(path).isDirectory()) out.push(...scripts(path));
    else if (/\.(ts|tsx)$/.test(entry)) out.push(relative(ROOT, path).split('\\').join('/'));
  }
  return out;
}

/** The sheets' own modules, not their tests. */
const SHEETS = scripts(join(ROOT, 'src', 'sheets')).filter(
  (file) => !file.includes('.test.') && !file.includes('/test/'),
);

/** ⛔ The engraver: every module of the sheets' that reaches VexFlow statically. */
const ENGRAVER = SHEETS.filter((file) => staticGraph(ROOT, file).packages.has('vexflow'));

/** A bare `vexflow` named in `text` — an import of the whole entry, every font with it. */
const bare = (file: string, text: string) =>
  edgesIn(file, text).named.filter((specifier) => specifier === 'vexflow');

const planted: string[] = [];
afterAll(() => {
  for (const dir of planted) rmSync(dir, { recursive: true, force: true });
});

describe('⛔⛔ VexFlow at cold start (TASK-391, TASK-397)', () => {
  const main = staticGraph(ROOT, 'src/main.tsx');

  it('walks the whole application from main.tsx (the control)', () => {
    expect(main.unresolved).toEqual([]);
    expect(main.files.size).toBeGreaterThan(200);
    expect(main.packages).toContain('react');
  });

  it('⛔ is never in what main.tsx reaches statically, nor is any module of the engraver', () => {
    expect(main.packages).not.toContain('vexflow');
    expect([...main.files].filter((file) => ENGRAVER.includes(file))).toEqual([]);
  });

  it('⛔ is reached through its one door: open.ts loads the engraver, and reaches none itself', () => {
    expect(main.files).toContain('src/sheets/open.ts');
    const door = staticGraph(ROOT, 'src/sheets/open.ts');
    expect(door.packages).not.toContain('vexflow');
    expect([...door.lazy]).toEqual(['src/sheets/engraver.ts']);
    // The data the tray lists, and the pace a page turns at, come without it.
    for (const light of ['src/sheets/data.ts', 'src/sheets/pace.ts', 'src/sheets/page.ts'])
      expect(staticGraph(ROOT, light).packages, light).not.toContain('vexflow');
  });

  it('is seen by this walk where it is: the engraver imports VexFlow (anti-vacuity)', () => {
    for (const file of ['src/sheets/engraver.ts', 'src/sheets/engrave.ts', 'src/sheets/tab.ts'])
      expect(ENGRAVER).toContain(file);
  });

  it('⛔ catches one planted: a module that imports the engraver is VexFlow’s', () => {
    const dir = mkdtempSync(join(tmpdir(), 'sheets-lazy-'));
    planted.push(dir);
    writeFileSync(join(dir, 'main.ts'), "import { a } from './a';\nexport const b = a;\n");
    writeFileSync(
      join(dir, 'a.ts'),
      "import { Flow } from 'vexflow/bravura';\nexport const a = Flow;\n",
    );
    expect(staticGraph(dir, 'main.ts').packages).toContain('vexflow');
    // ⚠ A type alone is erased, and brings nothing.
    writeFileSync(
      join(dir, 'a.ts'),
      "import type { Flow } from 'vexflow/bravura';\nexport const a = 1 as unknown as Flow;\n",
    );
    expect(staticGraph(dir, 'main.ts').packages).not.toContain('vexflow');
  });
});

describe('⛔⛔ VexFlow from its Bravura entry alone (the fonts cleared, 2026-11-02)', () => {
  it('is never named bare anywhere in src/, a type import’s included', () => {
    const named = scripts(join(ROOT, 'src'))
      .map((file) => ({ file, text: readFileSync(join(ROOT, file), 'utf8') }))
      .filter(({ text }) => text.includes('vexflow'))
      .flatMap(({ file, text }) => bare(file, text).map(() => file));
    expect(named).toEqual([]);
    // The engraver does use it — through its Bravura entry.
    const engrave = readFileSync(join(ROOT, 'src/sheets/engrave.ts'), 'utf8');
    expect(edgesIn('engrave.ts', engrave).named).toContain('vexflow/bravura');
  });

  it('⛔ catches a bare one planted: a value import, a type import, an import()', () => {
    expect(bare('x.ts', "import { Flow } from 'vexflow';")).toHaveLength(1);
    expect(bare('x.ts', "import type { Stave } from 'vexflow';")).toHaveLength(1);
    expect(bare('x.ts', "const v = await import('vexflow');")).toHaveLength(1);
    expect(bare('x.ts', "import { Flow } from 'vexflow/bravura';")).toHaveLength(0);
  });
});
