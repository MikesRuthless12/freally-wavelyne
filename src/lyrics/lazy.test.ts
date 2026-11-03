/**
 * ⛔⛔ **THE DICTIONARY IS LOADED WHEN A LINE EDITOR FIRST OPENS, NEVER AT COLD START** —
 * TASK-395 (two megabytes of words, `dictionary/en.dic`).
 *
 * Vite puts in the entry chunk everything `src/main.tsx` reaches by **static** imports and gives
 * every `import()` a chunk of its own, fetched when it runs — so "the packed list is not in the
 * entry chunk" is exactly "nothing `main.tsx` reaches statically imports it". This walks the app
 * the way the build does (the walk `src/stage/lazy.test.ts` makes for three): an `import … from`
 * is an edge unless the build erases it (`import type`), an `import()` is a lazy edge, a package
 * is not walked into.
 *
 * ⛔ The control: the Lyric Lane's editor IS reached at cold start, and with it the dictionary's
 * module — the door — but the list behind the door only through its `import()`.
 */

import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';

import ts from 'typescript';
import { describe, expect, it } from 'vitest';

const ROOT = resolve(__dirname, '..', '..');
const PACKED = 'src/lyrics/dictionary/en.dic';

/** Where a module path points, as Vite resolves it (the extensions this tree uses). */
function resolveFile(from: string, specifier: string): string | null {
  const bare = specifier.replace(/\?.*$/, '');
  const base = bare.startsWith('@/')
    ? join(ROOT, 'src', bare.slice(2))
    : resolve(dirname(from), bare);
  for (const ending of ['', '.ts', '.tsx', '.js', '.mjs', '/index.ts', '/index.tsx']) {
    const path = base + ending;
    if (existsSync(path) && /\.[a-z]+$/i.test(path)) return path;
  }
  return null;
}

/** The specifiers `file` imports, eagerly and lazily, as the build sees them. */
function edgesOf(file: string): { eager: string[]; lazy: string[] } {
  const source = ts.createSourceFile(
    file,
    readFileSync(file, 'utf8'),
    ts.ScriptTarget.Latest,
    true,
  );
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

const name = (file: string) => relative(ROOT, file).split('\\').join('/');

/** What `entry` reaches before anything is loaded lazily, and what its `import()`s load. */
function staticGraph(entry: string): { files: Set<string>; lazy: Set<string> } {
  const files = new Set<string>();
  const lazy = new Set<string>();
  const queue = [resolve(ROOT, entry)];
  while (queue.length > 0) {
    const file = queue.pop();
    if (file === undefined || files.has(name(file))) continue;
    files.add(name(file));
    if (!/\.(ts|tsx|js|mjs)$/.test(file)) continue;
    const { eager, lazy: later } = edgesOf(file);
    for (const specifier of eager) {
      if (!specifier.startsWith('.') && !specifier.startsWith('@/')) continue;
      const target = resolveFile(file, specifier);
      if (target) queue.push(target);
    }
    for (const specifier of later) {
      const target = specifier.startsWith('.') ? resolveFile(file, specifier) : null;
      if (target) lazy.add(name(target));
    }
  }
  return { files, lazy };
}

describe('⛔⛔ the dictionary at cold start (TASK-395)', () => {
  const main = staticGraph('src/main.tsx');

  it('walks the whole application from main.tsx, the lane’s editor and the dictionary’s door in it (the control)', () => {
    expect(main.files.size).toBeGreaterThan(200);
    expect(main.files).toContain('src/components/lyrics/LyricLane.tsx');
    expect(main.files).toContain('src/components/lyrics/LineEditor.tsx');
    expect(main.files).toContain('src/lyrics/dictionary.ts');
  });

  it('⛔ never has the packed list in what main.tsx reaches statically', () => {
    expect(existsSync(join(ROOT, PACKED))).toBe(true);
    expect(main.files).not.toContain(PACKED);
  });

  it('⛔ loads it through the door’s own import(), and only there', () => {
    expect(main.lazy).toContain(PACKED);
    const door = edgesOf(join(ROOT, 'src', 'lyrics', 'dictionary.ts'));
    expect(door.eager.some((specifier) => specifier.includes('en.dic'))).toBe(false);
    expect(door.lazy).toEqual(['./dictionary/en.dic?raw']);
  });
});
