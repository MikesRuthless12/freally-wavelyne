/**
 * ⛔ **The static import graph, as the build sees it** — for the lazy doors' tests (the sheets'
 * `lazy.test.ts`; the walk is the stage's own, `src/stage/lazy.test.ts`, TASK-371).
 *
 * Vite puts in a chunk everything its entry reaches by **static** imports, and gives every dynamic
 * `import()` a chunk of its own. So:
 *
 * - an `import … from` or `export … from` is an edge, ⚠ unless it is `import type` / `export type`
 *   (or names types alone), which the build erases;
 * - an `import()` is a lazy edge: its chunk loads when it runs;
 * - a bare specifier is a package, and is not walked into.
 *
 * Node's own modules only: ⚠ this is imported by tests that run before anything else loads.
 */

import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';

import ts from 'typescript';

/** Where a module path points, as Vite resolves it (the extensions this tree uses). */
export function resolveFile(root: string, from: string, specifier: string): string | null {
  const bare = specifier.replace(/\?.*$/, '');
  const base = bare.startsWith('@/')
    ? join(root, 'src', bare.slice(2))
    : resolve(dirname(from), bare);
  for (const ending of ['', '.ts', '.tsx', '.js', '.mjs', '/index.ts', '/index.tsx']) {
    const path = base + ending;
    if (existsSync(path) && !path.endsWith('/') && /\.[a-z]+$/i.test(path)) return path;
  }
  return null;
}

/** The package a bare specifier names: `vexflow/bravura` is `vexflow`, `@scope/a/b` `@scope/a`. */
export const packageOf = (specifier: string) =>
  specifier.startsWith('@') ? specifier.split('/').slice(0, 2).join('/') : specifier.split('/')[0]!;

export interface Edges {
  /** What the module needs before it runs. */
  eager: string[];
  /** What it loads when an `import()` runs. */
  lazy: string[];
  /** ⚠ Every specifier it names at all — erased type imports included. */
  named: string[];
}

/** The specifiers `text` (a module's source) imports, eagerly and lazily, as the build sees them. */
export function edgesIn(file: string, text: string): Edges {
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
  const eager: string[] = [];
  const lazy: string[] = [];
  const named: string[] = [];
  const visit = (node: ts.Node) => {
    if (ts.isImportDeclaration(node) && ts.isStringLiteral(node.moduleSpecifier)) {
      named.push(node.moduleSpecifier.text);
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
      ts.isStringLiteral(node.moduleSpecifier)
    ) {
      named.push(node.moduleSpecifier.text);
      if (!node.isTypeOnly) eager.push(node.moduleSpecifier.text);
    } else if (
      ts.isCallExpression(node) &&
      node.expression.kind === ts.SyntaxKind.ImportKeyword &&
      node.arguments[0] &&
      ts.isStringLiteral(node.arguments[0])
    ) {
      named.push(node.arguments[0].text);
      lazy.push(node.arguments[0].text);
    } else if (
      ts.isImportTypeNode(node) &&
      ts.isLiteralTypeNode(node.argument) &&
      ts.isStringLiteral(node.argument.literal)
    ) {
      named.push(node.argument.literal.text);
    }
    ts.forEachChild(node, visit);
  };
  visit(source);
  return { eager, lazy, named };
}

export interface Graph {
  /** Every file reached by static imports alone, from `root`. */
  files: Set<string>;
  /** Every package they import statically. */
  packages: Set<string>;
  /** Every file an `import()` among them loads. */
  lazy: Set<string>;
  /** Every relative import the walk could not find a file for: none, or the walk is blind. */
  unresolved: string[];
}

/** What `entry` (from `root`) reaches before anything is loaded lazily. */
export function staticGraph(root: string, entry: string): Graph {
  const files = new Set<string>();
  const packages = new Set<string>();
  const lazy = new Set<string>();
  const unresolved: string[] = [];
  const queue = [resolve(root, entry)];
  const name = (file: string) => relative(root, file).split(sep).join('/');
  while (queue.length > 0) {
    const file = queue.pop()!;
    if (files.has(name(file))) continue;
    files.add(name(file));
    // Only script is walked: a stylesheet, a catalogue or an image imports nothing.
    if (!/\.(ts|tsx|js|mjs)$/.test(file)) continue;
    const { eager, lazy: later } = edgesIn(file, readFileSync(file, 'utf8'));
    for (const specifier of eager) {
      if (!specifier.startsWith('.') && !specifier.startsWith('@/')) {
        packages.add(packageOf(specifier));
        continue;
      }
      const target = resolveFile(root, file, specifier);
      if (target) queue.push(target);
      else unresolved.push(`${name(file)} -> ${specifier}`);
    }
    for (const specifier of later) {
      const target = specifier.startsWith('.') ? resolveFile(root, file, specifier) : null;
      lazy.add(target ? name(target) : packageOf(specifier));
    }
  }
  return { files, packages, lazy, unresolved };
}
