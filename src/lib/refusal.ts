/**
 * ⛔⛔ **A REFUSAL SAID IN THE PRODUCER'S LANGUAGE** — Phase M4's code review (398.2 T6, R6's TS
 * half).
 *
 * Every refusal reaches the page as one `String` (a Tauri `Err`, `callBackendResult`'s `error`),
 * and almost every one is an English sentence, shown as it is. ⛔ **A refusal that carries a
 * catalogue key** arrives as compact JSON in the score bridge's `BridgeError` shape —
 * `{"key":"trackLock.refused","args":{"name":"Bass"}}` (`ApplyError::Locked`'s Display) — and is
 * said here: `t(key, args)` in the producer's language.
 *
 * ⛔ **One place.** `callBackendResult` puts every `error` through [`refusalText`], so every
 * surface that shows one — a refused commit (`state/commit.ts`), Undo/Redo, the Record press, a
 * file dropped on a locked track — shows it said; the recorder's `placementProblem`, the one
 * refusal that is not an error answered, goes through it where it is shown (`TransportBar`).
 *
 * ⚠ **No i18n import here**: `lib/backend.ts` is the splash window's too, and the catalogues must
 * never ride into that chunk. The i18n module hands its own translator over as it loads
 * ([`sayRefusalsWith`], `i18n/index.ts`); a window that never loads it (the splash) shows a keyed
 * refusal as it came — which no splash command answers.
 *
 * ⚠ **Said only when it is the whole shape**: an object with a string `key` the catalogues hold
 * and an object `args`. Anything else — a sentence that happens to start with `{`, a key nobody
 * translated — is shown as it is: its raw words beat a bare key or half a sentence. ⛔ And `args`
 * are values only (strings), handed over as interpolation values and never as `t`'s options, so a
 * name a peer gave a track cannot switch the language or nest another key.
 */

/** The translator i18n hands over: the sentence for `key`, or `null` when no catalogue has it. */
export type SayRefusal = (key: string, values: Readonly<Record<string, string>>) => string | null;

let say: SayRefusal | null = null;

/** ⛔ Hands over the translator (`i18n/index.ts`, as it loads); `null` takes it back. */
export function sayRefusalsWith(next: SayRefusal | null): void {
  say = next;
}

/** ⛔ **A refusal as the producer reads it**: a keyed one said, any other as it came. */
export function refusalText(error: string): string {
  if (say === null || !error.startsWith('{')) return error;
  let parsed: unknown;
  try {
    parsed = JSON.parse(error);
  } catch {
    return error;
  }
  if (typeof parsed !== 'object' || parsed === null) return error;
  const { key, args } = parsed as { key?: unknown; args?: unknown };
  if (typeof key !== 'string' || typeof args !== 'object' || args === null || Array.isArray(args)) {
    return error;
  }
  const values: Record<string, string> = {};
  for (const [name, value] of Object.entries(args)) {
    if (typeof value === 'string') values[name] = value;
  }
  return say(key, values) ?? error;
}
