/**
 * ⛔⛔ **EVERY STORE THAT KEEPS A REFUSAL CLEARS IT WHEN ONE SUCCEEDS.**
 *
 * ▶ Eight stores post an edit through the seam, and each keeps whatever the
 * model refused as a `problem` so the panel can show the sentence. ⚠ **A
 * refusal that is never cleared is a sentence about something that stopped
 * being true** — it sits under a panel the producer has since changed, and it
 * reads as the application still complaining about the thing they just fixed.
 *
 * ## ⛔ THIS WAS FOUND BY READING, NOT BY A FAILURE
 *
 * `lyrics.ts` never cleared it. `mixer` and `arrangement` did not clear it
 * either and escaped only because `seam.ts` happened to clear those two specific
 * stores on absorb — so the rule held by coincidence in two places, by design
 * in four, and not at all in one.
 *
 * ⛔ **And the coincidence was itself a defect** — code review, 2026-09-24.
 * `absorb` cleared them on ANY newer answer: a peer's edit, another window's, a
 * press sent before the refused one. Every store now keeps its refusal through
 * `commitSeam`, whose rule — *only a gesture sent after it, landing, clears it*
 * — `commit.test.ts` drives, and `absorb` clears nothing.
 *
 * ▶ This asserts the shape over the SOURCE rather than by driving eight stores
 * through eight mocked backends. A behavioural test per store would be eight
 * tests to write and the ninth store would still ship without one; the thing
 * that actually goes wrong is a function that sets `problem` on failure and
 * forgets the other half.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import ts from 'typescript';
import { describe, expect, it } from 'vitest';

/**
 * The stores that post an edit and keep what was refused.
 *
 * ⚠ Named rather than globbed, so a new store is a deliberate addition to this
 * list. A glob would quietly cover a file that had not been thought about.
 */
const STORES = [
  'arrangement.ts',
  'audioEditor.ts',
  'editor.ts',
  'lyrics.ts',
  'mixer.ts',
  'patternrack.ts',
  'sessionCard.ts',
  'timelapse.ts',
] as const;

/**
 * ⛔⛔ **Every node of the parsed file, so the checks read CODE** — sync/session
 * review of 2026-09-25. ▶ They matched text, and a comment naming the rule — this
 * repo writes a great many — passed for the rule. ⚠ The TypeScript parser this
 * project already compiles with: a comment is trivia and a string is a literal,
 * so neither is ever a call or a property.
 */
function nodesOf(source: string): ts.Node[] {
  const file = ts.createSourceFile('store.ts', source, ts.ScriptTarget.Latest, true);
  const found: ts.Node[] = [];
  const visit = (node: ts.Node): void => {
    found.push(node);
    ts.forEachChild(node, visit);
  };
  visit(file);
  return found;
}

/** Whether `node` is the bare name `name`. */
const named = (node: ts.Node, name: string): boolean => ts.isIdentifier(node) && node.text === name;

/** Whether `source` sets `problem:` to the bare name `value`, as code. */
function setsProblemTo(source: string, value: string): boolean {
  return nodesOf(source).some(
    (node) =>
      ts.isPropertyAssignment(node) &&
      named(node.name, 'problem') &&
      named(node.initializer, value),
  );
}

/** Whether `source` really calls `commitSeam`. */
function callsCommitSeam(source: string): boolean {
  return nodesOf(source).some(
    (node) => ts.isCallExpression(node) && named(node.expression, 'commitSeam'),
  );
}

/** Whether `source` sets `problem` to the error it was handed. */
function keepsTheError(source: string): boolean {
  return setsProblemTo(source, 'error');
}

/** Whether `source` sets `problem` back to nothing. */
function clearsTheProblem(source: string): boolean {
  return setsProblemTo(source, 'undefined');
}

/** Whether `source` hands `refuse` an `undefined`. */
function clearsTheRefusal(source: string): boolean {
  return nodesOf(source).some(
    (node) =>
      ts.isCallExpression(node) &&
      named(node.expression, 'refuse') &&
      node.arguments.length === 1 &&
      node.arguments.every((argument) => named(argument, 'undefined')),
  );
}

describe('a refusal does not outlive the edit that fixed it', () => {
  it.each(STORES)('%s clears its problem when an edit succeeds', (file) => {
    const source = readFileSync(join(__dirname, file), 'utf8');
    // ⚠ A store may keep its refusals through `commitSeam`, which is handed a
    // `refuse` and clears it on every success — held to that by the last case.
    const byHand = keepsTheError(source);

    // ⚠ The canary: if a store stops keeping refusals at all, this test is
    // measuring nothing and should be told about it rather than passing.
    expect(
      byHand || callsCommitSeam(source),
      `${file} no longer keeps a refusal — is it still in this list?`,
    ).toBe(true);

    // ⚠ Every refusal it keeps goes through `commitSeam`, so there is no
    // hand-written half to forget.
    if (!byHand) return;

    expect(
      clearsTheProblem(source),
      `${file} sets \`problem\` on failure and never clears it — a refused edit stays ` +
        'on screen through every later one that worked',
    ).toBe(true);
  });

  /**
   * ⛔ **And `absorb` clears none of them.** It used to clear the mixer's and
   * the arrangement's on every newer answer, which is how a peer's edit wiped
   * the sentence about a producer's own refused drag. A second clearer beside
   * `commitSeam` is a second rule.
   */
  it('⛔ absorb clears no refusal — commitSeam owns the rule', () => {
    const seam = readFileSync(join(__dirname, 'seam.ts'), 'utf8');
    expect(clearsTheProblem(seam), 'seam.ts clears a refusal again').toBe(false);
  });

  /**
   * ⚠ **And so is the one `commitSeam` makes for its callers.** Every store
   * that keeps a refusal through it is excused above on the strength of this.
   */
  it('⛔ commitSeam clears the refusal it was handed when an edit lands', () => {
    const commit = readFileSync(join(__dirname, 'commit.ts'), 'utf8');
    expect(
      clearsTheRefusal(commit),
      'commit.ts no longer clears `refuse` on success, so no store that posts through it does',
    ).toBe(true);
  });

  /**
   * ⛔⛔ **A NAME IN A COMMENT IS NOT A CALL** — sync/session review of
   * 2026-09-25. ▶ Every case above matched TEXT, so a store whose only
   * `commitSeam(` was in a comment — this repo writes a great many — passed as
   * one that posts through it, and `commit.ts` passed with its clearing line
   * deleted as long as a comment still named it. ⚠ The checks read the code.
   */
  it('⛔ a comment or a string that names the rule is not the rule', () => {
    const talk = [
      '// Through `commitSeam(command, args, refuse)`, which calls refuse(undefined).',
      '/* problem: error — and later problem: undefined */',
      "const said = 'commitSeam( refuse(undefined) problem: undefined';",
      'export const store = { said };',
    ].join('\n');
    expect(callsCommitSeam(talk), '⛔ a comment was read as a call').toBe(false);
    expect(keepsTheError(talk), '⛔ a comment was read as keeping a refusal').toBe(false);
    expect(clearsTheProblem(talk), '⛔ a comment was read as clearing one').toBe(false);
    expect(clearsTheRefusal(talk), '⛔ a string was read as clearing one').toBe(false);

    // ⚠ And the negative control: the real shapes ARE read.
    const code = [
      "import { commitSeam } from './commit';",
      'export async function post(): Promise<boolean> {',
      "  return commitSeam('x', {}, refuse);",
      '}',
      'function fail(error: string): void { set({ problem: error }); }',
      'function done(): void { set({ problem: undefined }); refuse(undefined); }',
    ].join('\n');
    expect(callsCommitSeam(code)).toBe(true);
    expect(keepsTheError(code)).toBe(true);
    expect(clearsTheProblem(code)).toBe(true);
    expect(clearsTheRefusal(code)).toBe(true);
  });
});
