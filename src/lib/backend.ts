/**
 * The one place the front end talks to Rust.
 *
 * ⛔ **Every `invoke` in the product goes through here.** Two reasons, and the
 * second is the expensive one:
 *
 * 1. Ronin runs in three places — inside Tauri, inside `vite dev` in a browser,
 *    and inside Playwright's Chromium. Only the first has a backend, and "no
 *    backend" is a **real state** that has to be rendered rather than a crash
 *    to be caught. A component that calls `invoke` directly gets an unhandled
 *    rejection and a screen that silently never finishes loading.
 * 2. `@tauri-apps/api/core` is imported **dynamically**, so the module is not
 *    in the browser bundle's startup path at all. A static import pulls Tauri's
 *    IPC shim into the first chunk, where it runs before anything has decided
 *    whether there is an IPC to shim.
 *
 * ⚠ There is deliberately no retry and no queue. A command that fails has
 * failed; the caller renders the state it has. A retry loop behind a seam is
 * how a dead backend looks like a slow one.
 */

/**
 * Is there a Rust side to talk to?
 *
 * ⚠ `__TAURI_INTERNALS__` rather than `__TAURI__`: the latter only exists when
 * `withGlobalTauri` is on, which Ronin does not set. This is the object the
 * runtime injects unconditionally.
 */
export function hasBackend(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/**
 * Calls a Tauri command.
 *
 * Resolves `undefined` when there is no backend, and when the command rejects.
 * ⛔ Those two are deliberately the same answer: a command that was dropped in
 * a refactor and a browser with no Rust behind it leave the caller in exactly
 * the same position — it does not have the value and must render without it.
 * Distinguishing them at every call site produces two code paths where one is
 * never exercised.
 */
export async function callBackend<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T | undefined> {
  if (!hasBackend()) return undefined;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    return await invoke<T>(command, args);
  } catch {
    return undefined;
  }
}
