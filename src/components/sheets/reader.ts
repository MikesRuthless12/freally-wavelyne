/**
 * ⛔⛔ **WHICH SHEET THE READER HAS OPEN** — Phase M4, TASK-394 (PRD FR-108), and the doors to it.
 *
 * The owner (2026-11-02, TASK-390): click a sheet or press **1–9** to open the first nine sheets in
 * the tray's order, the full score first, **only while the Sheets panel shows**; Esc goes back. The
 * keys are the one shortcut table's (`lib/shortcuts.ts`, rebindable in Settings ▸ Shortcuts) and
 * the one dispatcher's (`lib/useShortcuts.ts`), which call these; the panel publishes its order
 * here ([`setSheetOrder`]) as it draws its tray, so a key's number and a chip's are one.
 *
 * And the Lyric Lane's *Lead sheet* key (TASK-395): [`openLeadSheet`] shows the panel and opens
 * the reader on the track's lead sheet.
 *
 * ⚠ **No VexFlow, and nothing of the panel's**: the dispatcher imports this, and `main.tsx` reaches
 * the dispatcher (`src/sheets/lazy.test.ts`).
 */

import type { TFunction } from 'i18next';
import { create } from 'zustand';

import { SHEET_KEYS } from '../../lib/shortcuts';
import { showPanel } from '../../state/layout';
import { leadId } from './entries';

/** ⛔ How many sheets have a key of their own: the shortcut table's (1–9). */
export const KEYED = SHEET_KEYS.length;

/**
 * ⛔ **What reading a sheet is called** — its chip's, its card's: with the key that opens it, the
 * sheet `number` in the tray's order (from 1), or without one past the keyed ones.
 */
export function openLabel(t: TFunction, sheet: string, number: number): string {
  return number <= KEYED
    ? t('tray.open', { sheet, key: number })
    : t('tray.openUnkeyed', { sheet });
}

interface SheetReaderState {
  /** The sheet open in the reader (`entries.ts`' ids), or `null`: the desk shows. */
  readonly open: string | null;
  /** ⛔ The tray's sheets in its order, as the panel last drew them: what 1–9 open. */
  readonly order: readonly string[];
}

export const useSheetReader = create<SheetReaderState>(() => ({ open: null, order: [] }));

/** The panel's tray order, as it draws it. */
export function setSheetOrder(order: readonly string[]): void {
  const held = useSheetReader.getState().order;
  if (held.length === order.length && held.every((id, i) => id === order[i])) return;
  useSheetReader.setState({ order });
}

/** Opens `id` in the reader. */
export function openSheet(id: string): void {
  useSheetReader.setState({ open: id });
}

/** A sheet's chip pressed: opens it — or, open already, goes back to the desk. */
export function toggleSheet(id: string): void {
  useSheetReader.setState((state) => ({ open: state.open === id ? null : id }));
}

/**
 * ⛔ **Key `n` (0 for the first)**: opens the tray's `n`-th sheet — the same number again goes back,
 * as Handscore's did. `false` when the tray has no such sheet (the key is left alone).
 */
export function openSheetNumber(n: number): boolean {
  const id = useSheetReader.getState().order[n];
  if (id === undefined) return false;
  toggleSheet(id);
  return true;
}

/** ⛔ Esc: back to the desk. `false` when nothing was open (the key is left alone). */
export function closeSheet(): boolean {
  if (useSheetReader.getState().open === null) return false;
  useSheetReader.setState({ open: null });
  return true;
}

/**
 * ⛔⛔ **The Lyric Lane's *Lead sheet***: the Sheets panel shown, and the reader on `trackId`'s lead
 * sheet — its melody, its words under the notes, the chord symbols over them.
 */
export function openLeadSheet(trackId: string): void {
  openSheet(leadId(trackId));
  showPanel('sheets');
}

/** ⚠ For the tests, which share one module between cases. */
export function resetSheetReaderForTest(): void {
  useSheetReader.setState({ open: null, order: [] });
}
