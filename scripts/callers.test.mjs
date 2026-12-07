/**
 * ⛔⛔ **A COMMAND WHOSE ONLY CALLER IS A DEAD WRAPPER IS AN UNCALLED COMMAND.**
 *
 * ▶ Review, 2026-09-24 (CRH9). `check-commands.mjs`' third direction —
 * "registered, and called by nothing" — counted any quoted command name in
 * `src/` as a caller. So `device_group_add` passed because `plugins.ts` has an
 * exported `addToGroup` that calls it, and `project_flush` because `project.ts`
 * has an exported `flushJournal` — and **nothing imports either wrapper**. The
 * feature is exactly as unreachable as a command with no wrapper at all; the
 * gate just could not see one hop.
 *
 * ⚠ One hop is what this proves: the wrapper around the call has to be
 * referenced from somewhere other than itself. A chain of dead exported
 * functions calling each other is out of reach, and a comment says so where
 * the scan lives.
 */

import { describe, expect, it } from 'vitest';

import { commandCallers } from './lib/callers.mjs';

const src = (path, lines) => ({ path, text: lines.join('\n') });

const WRAPPER = src('src/state/plugins.ts', [
  "import { callBackend } from '../lib/backend';",
  '',
  '/** Adds a device to a group. */',
  'export async function addToGroup(track: number, device: number): Promise<void> {',
  "  absorb(await callBackend<SeamState>('device_group_add', { track, device }));",
  '}',
  '',
  'export function unrelated(): void {}',
]);

const IMPORTER = src('src/components/devices/Group.tsx', [
  "import { addToGroup } from '../../state/plugins';",
  '',
  'export function Group() {',
  '  return <button onClick={() => void addToGroup(1, 2)}>Group</button>;',
  '}',
]);

describe('commandCallers — the page can actually reach it', () => {
  it('counts a call inside a component, as it always did (the control)', () => {
    const { invoked } = commandCallers([
      src('src/components/Mixer.tsx', [
        'export function Mixer() {',
        "  useEffect(() => void callBackend('mixer_state'), []);",
        '  return null;',
        '}',
      ]),
      src('src/App.tsx', ["import { Mixer } from './components/Mixer';", 'const m = <Mixer />;']),
    ]);
    expect(invoked.has('mixer_state')).toBe(true);
  });

  it('counts a one-word command called directly', () => {
    // ⚠ `attention` has no underscore, so only the `callBackend('…')` shape
    // finds it. Losing that shape would report a live command as dead.
    const { invoked } = commandCallers([
      src('src/state/room.ts', ['function ping() {', "  return callBackend('attention');", '}']),
    ]);
    expect(invoked.has('attention')).toBe(true);
  });

  it('counts a call from a function that is not exported at all', () => {
    const { invoked } = commandCallers([
      src('src/state/x.ts', ['function helper() {', "  return callBackend('x_state');", '}']),
    ]);
    expect(invoked.has('x_state')).toBe(true);
  });

  it('counts a wrapper somebody imports', () => {
    const { invoked } = commandCallers([WRAPPER, IMPORTER]);
    expect(invoked.has('device_group_add')).toBe(true);
  });

  it('⛔⛔ does NOT count a wrapper nothing imports, and names it', () => {
    const { invoked, stranded } = commandCallers([WRAPPER]);
    expect(invoked.has('device_group_add')).toBe(false);
    expect(stranded.get('device_group_add')).toEqual([
      { wrapper: 'addToGroup', path: 'src/state/plugins.ts' },
    ]);
  });

  it('⛔⛔ does not count a single-line arrow wrapper nothing imports', () => {
    const { invoked } = commandCallers([
      src('src/state/project.ts', [
        "export const flushJournal = (reason: string) => callBackend('project_flush', { reason });",
        '',
        'export const other = 1;',
      ]),
    ]);
    expect(invoked.has('project_flush')).toBe(false);
  });

  it('⛔ does not count the wrapper naming itself — recursion is not a caller', () => {
    const { invoked } = commandCallers([
      src('src/state/r.ts', [
        'export async function retry(n: number): Promise<void> {',
        "  await callBackend('r_run');",
        '  if (n > 0) await retry(n - 1);',
        '}',
      ]),
    ]);
    expect(invoked.has('r_run')).toBe(false);
  });

  it('⛔ does not count a command that is only mentioned in a comment', () => {
    const { invoked } = commandCallers([
      src('src/state/y.ts', [
        '/**',
        " * ⚠ This used to call 'project_flush' — see the note.",
        ' */',
        "// and 'device_group_add' too",
        'export const y = 1;',
      ]),
    ]);
    expect(invoked.has('project_flush')).toBe(false);
    expect(invoked.has('device_group_add')).toBe(false);
  });

  it('⛔ does not count a wrapper that is only mentioned in a comment elsewhere', () => {
    const { invoked } = commandCallers([
      WRAPPER,
      src('src/components/Note.tsx', ['// addToGroup is wired in TASK-999', 'export const n = 1;']),
    ]);
    expect(invoked.has('device_group_add')).toBe(false);
  });
});

/**
 * ⛔ **`from`: whose calls count** — TASK-351. Freally Handscore's bridge
 * commands are reached only through the score page's seam, so the gate counts
 * their calls in the score page's files alone. ⚠ A reference to one of its
 * wrappers still counts from anywhere: a component outside `src/score/` that
 * imports a score store keeps it alive.
 */
describe('commandCallers — from', () => {
  const STORE = src('src/score/state/transport.ts', [
    "import { invoke } from '../lib/ipc';",
    '',
    'export async function readTransport(): Promise<void> {',
    "  await invoke('transport_get');",
    '}',
  ]);
  // ⚠ Not exported, so without `from` it counts as a call outright.
  const ELSEWHERE = src('src/state/transport.ts', [
    'function stop() {',
    "  return callBackend('transport_stop');",
    '}',
  ]);
  const scorePage = (path) => path.startsWith('src/score/');

  it('⛔ counts no call outside the files it is given', () => {
    const { invoked } = commandCallers([STORE, ELSEWHERE], { from: scorePage });
    expect(invoked.has('transport_stop')).toBe(false);
  });

  it('counts a wrapper of the score page that a component elsewhere imports', () => {
    const { invoked } = commandCallers(
      [
        STORE,
        src('src/components/Stage.tsx', [
          "import { readTransport } from '../score/state/transport';",
          'export const Stage = () => void readTransport();',
        ]),
      ],
      { from: scorePage },
    );
    expect(invoked.has('transport_get')).toBe(true);
  });

  it('⛔ still finds a score wrapper nothing imports, and names it', () => {
    const { invoked, stranded } = commandCallers([STORE, ELSEWHERE], { from: scorePage });
    expect(invoked.has('transport_get')).toBe(false);
    expect(stranded.get('transport_get')).toEqual([
      { wrapper: 'readTransport', path: 'src/score/state/transport.ts' },
    ]);
  });
});
