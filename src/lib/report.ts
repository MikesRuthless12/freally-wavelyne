/**
 * ⛔⛔ **"REPORT THIS"** (owner, 2026-10-01): the page's half of
 * `src-tauri/src/report.rs`.
 *
 * ⛔ **The page holds an id, never the facts.** An error the page shows is a
 * sentence; only Rust knows whether that sentence was Wavelyne's own failure
 * (`report::fault`) or a refusal of what the producer asked, and where in its
 * code it was made. So the page asks for the id of the words it is showing
 * (`report_find`) and opens that id (`report_open`); Rust signs what it kept.
 * Nothing the page says can change where Wavelyne failed.
 *
 * ⛔ **Nothing is sent from here, or from Rust.** `report_open` asks the
 * operating system to open the report page in the producer's browser, and only
 * they press Send there. The page never opens an address itself.
 *
 * ⛔ **Nothing before the agreement is accepted** — checked here against the
 * exact hash `state/eula.ts` computes, and again in Rust against the stored
 * record, so neither half alone decides.
 *
 * ⚠ **A build without a report key offers nothing**: every development, CI and
 * browser build answers `report_find` with `null`, so no button appears.
 */

import type { PendingCrash } from '../bindings/PendingCrash';
import { EULA_HASH } from '../state/eula';
import { usePreferences } from '../state/preferences';

import { callBackend, callBackendResult } from './backend';

/**
 * Has this machine accepted **this** agreement? The same question
 * `useEulaAccepted` answers, asked once rather than subscribed to.
 */
export function reportsAllowed(): boolean {
  return usePreferences.getState().eula?.versionHash === EULA_HASH;
}

/** What `String(new Error(words))` puts before the words. */
const ERROR_PREFIX = 'Error: ';

/**
 * Wavelyne's failure the page was shown as `message`: its report id, or
 * `null` — a refusal, a build that cannot report, no agreement yet, or a
 * backend that did not answer. ⚠ Never rejects: a lookup that failed is a
 * button that is not drawn, never a second error beside the first.
 */
export async function findReport(message: string | null | undefined): Promise<number | null> {
  if (message === null || message === undefined || message === '' || !reportsAllowed()) {
    return null;
  }
  const found = await ask(message);
  // ⚠ **A line that shows `String(error)`** gets `Error: ` and then Rust's
  // words — the prefix is the page's, so the words are asked again without it.
  // Only `Error`'s own prefix: anything else the page adds is a sentence of its
  // own, and offering a report beside it would be a guess.
  if (found === null && message.startsWith(ERROR_PREFIX)) {
    return ask(message.slice(ERROR_PREFIX.length));
  }
  return found;
}

async function ask(message: string): Promise<number | null> {
  const report = await callBackend<number | null>('report_find', { message });
  return typeof report === 'number' ? report : null;
}

/**
 * Open the report page for `report`, in `lang` (the producer's language).
 * Rejects when it could not be opened — the fault was dropped from Rust's
 * ledger, the agreement is not accepted, or the operating system would not
 * open a browser.
 */
export async function openReport(report: number, lang: string): Promise<void> {
  const { error } = await callBackendResult<null>('report_open', { report, lang });
  if (error !== undefined) throw new Error(error);
}

/** The crash kept from the last run, if this build can report it. Never rejects. */
export async function keptCrash(): Promise<PendingCrash | null> {
  if (!reportsAllowed()) return null;
  return (await callBackend<PendingCrash | null>('report_pending')) ?? null;
}

/**
 * Report the kept crash (`send`), or forget it; it is gone either way once
 * this resolves. Rejects when the report page could not be opened — and then
 * the crash is still kept, to try again.
 */
export async function reportKeptCrash(send: boolean, lang: string): Promise<void> {
  const { error } = await callBackendResult<null>('report_kept_crash', { send, lang });
  if (error !== undefined) throw new Error(error);
}
