/**
 * ⛔⛔ **THREE IS LOADED WHEN THE STAGE FIRST OPENS, NEVER AT COLD START** — Phase M3, TASK-371.
 *
 * Vite puts in the entry chunk everything `src/main.tsx` reaches by **static** imports, and gives
 * every dynamic `import()` a chunk of its own, fetched when it runs. So "three is not in the
 * entry chunk" is exactly "nothing `main.tsx` reaches statically imports three" — which this
 * walks, the way the build does:
 *
 * - an `import … from` or `export … from` is an edge, ⚠ unless it is `import type` / `export
 *   type` (or names types alone), which the build erases;
 * - an `import()` is a lazy edge: its chunk loads when it runs;
 * - a bare specifier is a package, and is not walked into.
 *
 * ⛔ **Since TASK-372 the app imports the stage for real**: the `stage` region's panel
 * (`StagePanel.tsx`, the track it follows) and the arrangement ruler's hover preview
 * (`Preview.tsx`). The cases below hold the door: what `main.tsx` reaches of `src/stage/` is
 * exactly [`APP`], none of it three's; `StageView.tsx` reaches `Stage.ts` only through `open.ts`'s
 * `import()`; the preview reaches no three at all; and the walk does see three where it is
 * (`Stage.ts`).
 */

import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';

import ts from 'typescript';
import { describe, expect, it } from 'vitest';

const ROOT = resolve(__dirname, '..', '..');

/** Where a module path points, as Vite resolves it (the extensions this tree uses). */
function resolveFile(from: string, specifier: string): string | null {
  const bare = specifier.replace(/\?.*$/, '');
  const base = bare.startsWith('@/')
    ? join(ROOT, 'src', bare.slice(2))
    : resolve(dirname(from), bare);
  for (const ending of ['', '.ts', '.tsx', '.js', '.mjs', '/index.ts', '/index.tsx']) {
    const path = base + ending;
    if (existsSync(path) && !path.endsWith('/') && /\.[a-z]+$/i.test(path)) return path;
  }
  return null;
}

/** The package a bare specifier names: `three/addons/x.js` is `three`, `@scope/a/b` `@scope/a`. */
const packageOf = (specifier: string) =>
  specifier.startsWith('@') ? specifier.split('/').slice(0, 2).join('/') : specifier.split('/')[0]!;

interface Edges {
  /** What the module needs before it runs. */
  eager: string[];
  /** What it loads when an `import()` runs. */
  lazy: string[];
}

/** The specifiers `file` imports, eagerly and lazily, as the build sees them. */
function edgesOf(file: string): Edges {
  const text = readFileSync(file, 'utf8');
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
  const eager: string[] = [];
  const lazy: string[] = [];
  const visit = (node: ts.Node) => {
    if (ts.isImportDeclaration(node) && ts.isStringLiteral(node.moduleSpecifier)) {
      const clause = node.importClause;
      const erased =
        clause !== undefined &&
        (clause.isTypeOnly ||
          (clause.name === undefined &&
            clause.namedBindings !== undefined &&
            ts.isNamedImports(clause.namedBindings) &&
            clause.namedBindings.elements.length > 0 &&
            clause.namedBindings.elements.every((element) => element.isTypeOnly)));
      if (!erased) eager.push(node.moduleSpecifier.text);
    } else if (
      ts.isExportDeclaration(node) &&
      node.moduleSpecifier &&
      ts.isStringLiteral(node.moduleSpecifier) &&
      !node.isTypeOnly
    ) {
      eager.push(node.moduleSpecifier.text);
    } else if (
      ts.isCallExpression(node) &&
      node.expression.kind === ts.SyntaxKind.ImportKeyword &&
      node.arguments[0] &&
      ts.isStringLiteral(node.arguments[0])
    ) {
      lazy.push(node.arguments[0].text);
    }
    ts.forEachChild(node, visit);
  };
  visit(source);
  return { eager, lazy };
}

interface Graph {
  /** Every file of this tree reached by static imports alone, from the repository's root. */
  files: Set<string>;
  /** Every package they import statically. */
  packages: Set<string>;
  /** Every file an `import()` among them loads. */
  lazy: Set<string>;
}

/** Every relative import the walk could not find a file for: none, or the walk is blind. */
const unresolved: string[] = [];

/** What `entry` reaches before anything is loaded lazily. */
function staticGraph(entry: string): Graph {
  const files = new Set<string>();
  const packages = new Set<string>();
  const lazy = new Set<string>();
  const queue = [resolve(ROOT, entry)];
  while (queue.length > 0) {
    const file = queue.pop()!;
    const name = relative(ROOT, file).split('\\').join('/');
    if (files.has(name)) continue;
    files.add(name);
    // Only script is walked: a stylesheet, a catalogue or an image imports nothing.
    if (!/\.(ts|tsx|js|mjs)$/.test(file)) continue;
    const { eager, lazy: later } = edgesOf(file);
    for (const specifier of eager) {
      if (!specifier.startsWith('.') && !specifier.startsWith('@/')) {
        packages.add(packageOf(specifier));
        continue;
      }
      const target = resolveFile(file, specifier);
      if (target) queue.push(target);
      else unresolved.push(`${relative(ROOT, file)} -> ${specifier}`);
    }
    for (const specifier of later) {
      const target = specifier.startsWith('.') ? resolveFile(file, specifier) : null;
      lazy.add(target ? relative(ROOT, target).split('\\').join('/') : packageOf(specifier));
    }
  }
  return { files, packages, lazy };
}

/** The stage's view's own modules: its door, and nothing of three's. */
const DOOR = new Set([
  'src/stage/StageView.tsx',
  'src/stage/open.ts',
  'src/stage/input.ts',
  'src/stage/webgl.ts',
  'src/stage/stage.css',
  // ⛔ The live stage, for the ruler's preview (TASK-372): a type of `Stage`, and no more.
  'src/stage/live.ts',
  // ⛔ The live keys (TASK-381's stage half): the mouse and the held keys, a type of `Stage`.
  'src/stage/liveKeys.ts',
  // ⛔ The pianos' settings, kept on this machine (TASK-373): the preferences, no stage at all.
  'src/stage/settings.ts',
  // ⛔ The guitars' and basses' names, Plays, strings and fret wire (TASK-374, TASK-375): the
  // header's lists alone — the necks' geometry stays with three, behind the door.
  'src/stage/guitars/ids.ts',
  // ⛔ The pads' layout (TASK-376): sixteen numbers and a pad's centre, the default notes the pads
  // are coloured by and a pad hit's shape — no model, no three.
  'src/stage/pads/layout.ts',
  // ⛔ The hands' six skin tones (TASK-377): numbers the preferences keep — the skins stay behind
  // the door.
  'src/stage/hands/tones.ts',
  // ⛔ The cameras (TASK-377): the shots' names in V's order, and which one the stage is in — the
  // poses that frame them stay behind the door.
  'src/stage/views.ts',
  'src/stage/camera/order.ts',
  // ⛔ The pianos' names (TASK-386): the stage's own name says what stands — four strings.
  'src/stage/pianos/ids.ts',
  // ⛔ The touched families' models and names (Phase M14.2): strings — the models stay behind the
  // door.
  'src/stage/touch/ids.ts',
  // ⛔ Whether the stage animates while a song plays (TASK-398F): an agent string and a media
  // query, through `lib/paints3d.ts` — no three.
  'src/stage/plays.ts',
]);

/**
 * ⛔ Every module of the stage the app imports statically (TASK-372): the view's door, the panel
 * and the track it follows, the pianos' names, and the ruler's preview — three's none of them.
 */
const APP = new Set([
  ...DOOR,
  'src/stage/StagePanel.tsx',
  // ⛔ A guitar's and a bass's header controls (TASK-374, TASK-375): selects and switches alone,
  // and Backing, which is the mixer's own solo.
  'src/stage/GuitarControls.tsx',
  'src/stage/backing.ts',
  'src/stage/follow.ts',
  'src/stage/Preview.tsx',
]);

describe('⛔⛔ three at cold start (TASK-371)', () => {
  const main = staticGraph('src/main.tsx');

  it('walks the whole application from main.tsx (the control)', () => {
    expect(unresolved).toEqual([]);
    expect(main.files.size).toBeGreaterThan(200);
    expect(main.files).toContain('src/App.tsx');
    expect(main.files).toContain('src/components/layout/AppFrame.tsx');
    expect(main.packages).toContain('react');
  });

  it('⛔ is never in what main.tsx reaches statically: the entry chunk has no three', () => {
    expect(main.packages).not.toContain('three');
    const stage = [...main.files].filter((file) => file.startsWith('src/stage/'));
    expect(stage.sort()).toEqual([...APP].sort());
  });

  it('⛔ is never in what the ruler’s hover preview reaches, though it draws the stage (TASK-372)', () => {
    const ruler = staticGraph('src/components/arrangement/Ruler.tsx');
    expect(ruler.packages).not.toContain('three');
    expect(ruler.files).toContain('src/stage/Preview.tsx');
    expect([...ruler.files].filter((file) => file.includes('Stage.ts'))).toEqual([]);
  });

  it('⛔ is never in what the stage’s view reaches statically, only behind its door', () => {
    const view = staticGraph('src/stage/StageView.tsx');
    expect(view.packages).not.toContain('three');
    expect([...view.files].filter((file) => file.startsWith('src/stage/')).sort()).toEqual(
      [...DOOR].sort(),
    );
    // The one way in: `open.ts`' dynamic import of the stage — and, since Phase M4 (TASK-391), the
    // engraver's own door for the desk's sheet (`src/sheets/open.ts`), which brings no three.
    expect([...view.lazy].filter((file) => file.startsWith('src/')).sort()).toEqual([
      'src/sheets/engraver.ts',
      'src/stage/Stage.ts',
    ]);
  });

  it('is seen by this walk where it is: the stage itself imports three (anti-vacuity)', () => {
    const stage = staticGraph('src/stage/Stage.ts');
    expect(stage.packages).toContain('three');
    expect(stage.files).toContain('src/stage/pianos/load.ts');
  });
});
