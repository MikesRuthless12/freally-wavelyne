/**
 * The one place the front end talks to Rust.
 *
 * ⛔ **Every `invoke` in the product goes through here.** Two reasons, and the
 * second is the expensive one:
 *
 * 1. Wavelyne runs in three places — inside Tauri, inside `vite dev` in a browser,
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

import type { InvokeArgs } from '@tauri-apps/api/core';

import { refusalText } from './refusal';

/**
 * Is there a Rust side to talk to?
 *
 * ⚠ `__TAURI_INTERNALS__` rather than `__TAURI__`: the latter only exists when
 * `withGlobalTauri` is on, which Wavelyne does not set. This is the object the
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

/** What `callBackendResult` answers: the value, or the reason it failed (neither with no backend). */
export interface BackendResult<T> {
  readonly value?: T;
  readonly error?: string;
}

/**
 * Calls a command whose **failure text is part of the product**.
 *
 * ⛔ **A deliberate second door, and a narrow one.** `callBackend` folds every
 * failure into `undefined` on purpose, and that is right for almost everything:
 * a fader that did not move redraws from the engine on the next read, and the
 * reason would tell a producer nothing they can act on.
 *
 * ⚠ **Recording is the exception.** "No writable takes folder", "nothing is
 * armed" and "the previous take is still being written" are each a sentence
 * that tells a producer exactly what to do next, and swallowing them leaves a
 * Record button that appears to do nothing. Losing a performance because the
 * folder was read-only and nobody was told is not a state this application may
 * have.
 *
 * ⛔ Use this **only** where the message is shown to a human. Anything that
 * merely logs it should use `callBackend` — a second error path nobody reads is
 * how the two drift.
 *
 * ⚠ `args` is an object of arguments — or raw bytes sent as the request's
 * body (the sheets' PDF to `sheets_pdf_save`, nothing riding beside it), as
 * Tauri's own `InvokeArgs` takes them. A type import, so nothing of Tauri
 * loads with it. (The object form is the last overload, so a test's mock of it
 * is typed as every caller but the PDF's calls it.)
 */
export function callBackendResult<T>(command: string, body: Uint8Array): Promise<BackendResult<T>>;
export function callBackendResult<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<BackendResult<T>>;
export async function callBackendResult<T>(
  command: string,
  args?: InvokeArgs,
): Promise<BackendResult<T>> {
  if (!hasBackend()) return {};
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    return { value: await invoke<T>(command, args) };
  } catch (reason) {
    // ⚠ Tauri rejects with whatever the command's `Err` serialised to, which
    // for Wavelyne is always a `String`. Anything else is still shown rather than
    // hidden — an unreadable reason beats a silent button.
    // ⛔ And a refusal carrying a catalogue key is said in the producer's
    // language, here, for every surface that shows one (398.2 T6, `refusal.ts`).
    return { error: refusalText(typeof reason === 'string' ? reason : String(reason)) };
  }
}

/*
 * ⛔ **THERE IS NO THIRD DOOR, AND THAT WAS TESTED THE HARD WAY.**
 *
 * A `listenBackend`/`emitBackend` pair over `@tauri-apps/api/event` lived here
 * for one day. It is the obvious way to tell one window about another, it was
 * wired, unit-tested and green — and it did **nothing at all** in the built
 * application, because Tauri's core event API needs `core:event:allow-listen`
 * and this product grants no capabilities. Both helpers swallowed the rejection,
 * so there was no error anywhere; found only by driving the shipped binary at
 * Phase Gate 5.
 *
 * ⚠ What replaced it: three counters on the meter snapshot, which is a
 * custom URI scheme and needs no permission. See `lib/meterBridge.ts`'s
 * `Signals` and `state/windows.ts`. ⚠ If a future task needs a genuine push
 * channel, granting the capability is an OWNER's decision — this file's
 * neighbour `src-tauri/src/main.rs` argues at length for keeping the permission
 * surface at nothing.
 */
