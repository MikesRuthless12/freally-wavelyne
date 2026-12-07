/**
 * The session card's store — TASK-121, FR-061, § F-31.
 *
 * ⛔ **The room code is OFF BY DEFAULT and lives only here**, never in the facts
 * the backend answers. § F-31: *"The room code is off by default, and its toggle
 * carries the 'treat this like a password' warning inline."* Having the backend
 * hand it over unasked would make the default a UI decision rather than a
 * structural one.
 */

import { create } from 'zustand';

import type { SessionCardFacts } from '../bindings/SessionCardFacts';
import { callBackend, callBackendResult } from '../lib/backend';

interface SessionCardStore {
  /** Whether the dialog is up. */
  open: boolean;
  /** What the backend last answered, or `null` before the first read. */
  facts: SessionCardFacts | null;
  /** ⛔ Off by default. § F-31. */
  includeRoomCode: boolean;
  /** Whatever the save refused, in its own words. */
  problem?: string | undefined;
  /**
   * ⛔ **That it was written, not where.**
   *
   * ⚠ This held the full path and the dialog showed only "Saved." — so a
   * filesystem path sat in the store of the one feature whose entire premise is
   * that no path can reach the artefact. § F-31 forbids a path on the card; a
   * path in the state behind it is a leak waiting for the next person who wants
   * to show a nice confirmation.
   */
  saved: boolean;
}

export const useSessionCard = create<SessionCardStore>(() => ({
  open: false,
  facts: null,
  includeRoomCode: false,
  saved: false,
}));

/** Test seam. */
export function resetSessionCardForTest(): void {
  useSessionCard.setState({
    open: false,
    facts: null,
    includeRoomCode: false,
    problem: undefined,
    saved: false,
  });
}

/** ⛔ **Opens the card and reads the facts.** The one entry point. */
export async function openSessionCard(): Promise<void> {
  // ⚠ The toggle resets every time it is opened. A room code left on from an
  // earlier session is exactly the surprise § F-31's warning exists to prevent.
  useSessionCard.setState({
    open: true,
    includeRoomCode: false,
    problem: undefined,
    saved: false,
  });
  const facts = await callBackend<SessionCardFacts>('session_card_facts');
  useSessionCard.setState({ facts: facts ?? null });
}

/** Closes it. */
export function closeSessionCard(): void {
  useSessionCard.setState({ open: false });
}

/** Turns the room code on or off. */
export function setIncludeRoomCode(include: boolean): void {
  useSessionCard.setState({ includeRoomCode: include });
}

/**
 * ⛔ **Writes the card where the producer chooses.**
 *
 * ⚠ The bytes go to Rust, which asks for the destination and writes the file.
 * § F-31 forbids uploading anything and nothing on this path can.
 */
export async function saveSessionCard(png: Uint8Array): Promise<void> {
  // ⚠ The backend answers with the path it wrote, or `null` for a cancelled
  // picker. Only the DIFFERENCE is kept — see `saved`.
  const { value, error } = await callBackendResult<string | null>('session_card_save', {
    // ⚠ A plain array: Tauri's IPC is JSON and a `Uint8Array` does not survive it.
    png: Array.from(png),
    suggested: 'session-card',
  });
  if (error !== undefined) {
    useSessionCard.setState({ problem: error, saved: false });
    return;
  }
  // ⚠ `null` means the producer cancelled the picker, which is not a failure and
  // must not be reported as one — and is not a save either.
  useSessionCard.setState({
    // ⛔ **A path, or it did not happen.** `value !== null` was true for
    // `undefined` too — which is what `callBackendResult` answers when there is
    // no backend at all — so the dialog said "Saved." in a browser-only render
    // where no picker had opened and no file had been written.
    saved: typeof value === 'string',
    problem: undefined,
  });
}
