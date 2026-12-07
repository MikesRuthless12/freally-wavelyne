/**
 * ⛔⛔ **A page call to a command Rust never serves** — `check-commands.mjs`'
 * fourth direction (425.2's last batch). ▶ How F2R6 hid: the page called
 * `callBackend('lyric_lane_ask')`, no `#[tauri::command]` declared it, and
 * every gate passed — the call was refused at runtime, in the shipped app,
 * swallowed by its `.catch`. Each rule watched failing on a small planted page.
 */

import { describe, expect, it } from 'vitest';

import { missingCommands } from './check-commands.mjs';

/** The commands Rust serves in every case below. */
const SERVED = new Set(['attention', 'project_new', 'score']);

/** One page file. */
const page = (text, path = 'src/state/planted.ts') => [{ path, text }];

describe('missingCommands', () => {
  it('names a page call to a command nothing serves, and where it stands', () => {
    const found = missingCommands(
      page(
        "import { callBackend } from '../lib/backend';\n\nvoid callBackend('no_such_command');\n",
      ),
      SERVED,
    );
    expect(found).toEqual([{ name: 'no_such_command', path: 'src/state/planted.ts', line: 3 }]);
  });

  it('lets a call to a command that is served pass', () => {
    expect(
      missingCommands(
        page("void callBackend('project_new');\nvoid callBackend('attention');\n"),
        SERVED,
      ),
    ).toEqual([]);
  });

  it('reads both doors, a type argument and a call Prettier broke over lines', () => {
    const text = [
      "void callBackendResult<Uint8Array>('gone_result', bytes);",
      'void callBackend<{',
      '  a: Map<string, number>;',
      '}>(',
      "  'gone_typed',",
      '  { flow: true },',
      ');',
      'void callBackend<number>("gone_double");',
    ].join('\n');
    expect(missingCommands(page(text), SERVED).map(({ name, line }) => [name, line])).toEqual([
      ['gone_result', 1],
      ['gone_typed', 5],
      ['gone_double', 8],
    ]);
  });

  it('is not answered by a comment', () => {
    const text = [
      "// callBackend('ghost_in_a_line_comment') went in 2026",
      '/**',
      " * callBackend('ghost_in_a_doc_comment')",
      ' */',
      "void callBackend('attention');",
    ].join('\n');
    expect(missingCommands(page(text), SERVED)).toEqual([]);
  });

  it("leaves the score bridge's envelope commands to the bridge's own check", () => {
    // ⚠ They travel inside the one `score` command (`src/score/lib/ipc`), named
    // to `invoke` — never to `callBackend`.
    const text = "import { invoke } from '../lib/ipc';\n\nvoid invoke('lessons_enter');\n";
    expect(missingCommands(page(text, 'src/score/state/planted.ts'), SERVED)).toEqual([]);
  });

  it('leaves a name it cannot read alone: a variable, or a template with a hole', () => {
    const text = 'void callBackend(command);\nvoid callBackend(`device_${verb}`);\n';
    expect(missingCommands(page(text), SERVED)).toEqual([]);
  });
});
