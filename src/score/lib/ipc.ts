/**
 * ⛔⛔ **FREALLY HANDSCORE'S ONE SEAM, RE-POINTED AT WAVELYNE** — TASK-352.
 *
 * Every `invoke` of Handscore's page went through here, and still does: the
 * exported API — `invoke`, `InvokeArgs`, `BridgeError`, `BridgeRefusal` — is
 * Handscore's own, so its stores come over unchanged. ⛔ **Only the road under
 * it moved.** Handscore POSTed `{ id, command, args }` to its plugin's own
 * `/__rpc`; the same envelope now travels whole through the one Tauri command
 * `score` (`src-tauri/src/score.rs`), and Handscore's bridge, re-pointed at
 * Wavelyne's project and transport, answers it
 * (`crates/wavelyne-app/src/score/`). Not one command name changes.
 *
 * ⚠ **Through `lib/backend.ts`, the product's one door to Rust**, rather than
 * a second import of `@tauri-apps/api/core`: it already knows the difference
 * between Tauri and a browser render, and it keeps Tauri's IPC shim out of the
 * first chunk.
 *
 * ⛔ **No mock.** Handscore served every command from `ipc-mock.ts` in a plain
 * browser. Here a browser render has no Rust behind it, which is a real state
 * (`lib/backend.ts`), so `invoke` rejects with `bridge.unavailable` and the
 * caller renders without the answer — never a made-up one. A test mocks this
 * module, or `lib/backend`, at its own call site.
 */

import { callBackend } from '../../lib/backend';

/** A command's arguments, read by name by the bridge. */
export type InvokeArgs = Record<string, unknown>;

/**
 * A refusal from the bridge: a catalog key and its placeholders.
 *
 * ⚠ `report` stays in the type for Handscore's stores that read it; Wavelyne's
 * bridge never attaches one (its crash reports are Wavelyne's own).
 */
export interface BridgeError {
  key: string;
  args?: Record<string, string>;
  report?: number;
}

/** The error an `invoke` rejects with when the bridge refused the command. */
export class BridgeRefusal extends Error {
  readonly refusal: BridgeError;

  constructor(refusal: BridgeError) {
    super(refusal.key);
    this.name = 'BridgeRefusal';
    this.refusal = refusal;
  }
}

/**
 * ⛔ **Nothing answered**: no Rust side at all (a browser render), or the
 * `score` command itself failed. Not one of the bridge's own refusals, which
 * always arrive as an answer.
 */
export const UNAVAILABLE = 'bridge.unavailable';

/**
 * ⛔ **A failed `command`, as a store keeps it** — Wavelyne's (Phase M5): the
 * bridge's own refusal, or [`UNAVAILABLE`] naming the command when the road
 * itself failed. Handscore said a refusal in its session's toast (`said`),
 * which did not come; the lessons, listening and the classics keep it instead
 * (`problem`) for their panel to say. ⚠ One place, so they say it alike.
 *
 * ⛔ **The command is named when the bridge did not name it** (425.2, BR11): a key no catalogue
 * holds is said as *could not do {{command}}* (`problem`'s fallback), and a refusal carrying no
 * `command` read *could not do : *. ⚠ The bridge's own `command` wins.
 */
export function refusalOf(error: unknown, command: string): BridgeError {
  if (!(error instanceof BridgeRefusal)) return { key: UNAVAILABLE, args: { command } };
  const { refusal } = error;
  return { ...refusal, args: { command, ...refusal.args } };
}

/** What the `score` command answers: the bridge's own response, Handscore's shape. */
type Answer = { id: number; ok: unknown } | { id: number; error: BridgeError };

/** Each request's id, as Handscore numbered them: from 1, one more each time. */
let counter = 1;

/**
 * Sends `command` to Handscore's bridge and resolves with its answer, or
 * rejects with a [`BridgeRefusal`].
 */
export async function invoke<T>(command: string, args?: InvokeArgs): Promise<T> {
  const id = counter++;
  // ⚠ A command without arguments is sent without `args` — the bridge reads a
  // missing `args` as none, and an empty object as arguments it does not take.
  const body = JSON.stringify(args === undefined ? { id, command } : { id, command, args });
  const answer = await callBackend<Answer>('score', { body });
  if (answer === undefined) {
    throw new BridgeRefusal({ key: UNAVAILABLE, args: { command } });
  }
  if ('error' in answer) throw new BridgeRefusal(answer.error);
  return answer.ok as T;
}
