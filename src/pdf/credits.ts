/**
 * ⛔⛔ **THE CREDITS, FROM THE LEDGER — AND NOTHING THE LEDGER DOES NOT KNOW** — Phase M4,
 * TASK-396 (PRD FR-110: *the credits (writers, vocalists, producers, samples, label — from the
 * Ledger's authorship where it knows them)*).
 *
 * The Ledger (`crates/wavelyne-ledger`) derives who wrote what from the one operation log, and
 * the Split Sheet (`components/room/SplitSheet.tsx`) is where it reaches the screen — through the
 * same three commands read here: `split_sheet`, `split_sheet_channels`, `session_author`.
 *
 * - **Writers**: every author whose **notes still stand** (`Contribution.notes`) — the notes are
 *   the writing.
 * - **Producers**: every author whose **clips or devices still stand** — the arrangement and the
 *   sound.
 * - ⛔ **Vocalists, samples, a label: left out.** The log knows none of them — nobody's voice, no
 *   sample's licence, no label is an operation — and § F-03 keeps a derived document to what is
 *   derived: a field left out, never one invented.
 * - ⛔ **A name, or nobody.** An author id becomes a name exactly as the Split Sheet resolves it —
 *   this machine's own author is the name typed in Settings ▸ Collaboration, another is the
 *   handle their channel announced — and **never falls back to an id**: a hex string printed as a
 *   writer would be a false statement in a document people keep. Authors with no name are
 *   counted ([`LedgerCredits.unnamed`]), so a page that names two of three does not read as the
 *   whole of it.
 *
 * ⚠ Undo is already netted out by the derivation (`wavelyne_ledger::derive`): work taken back
 * credits nobody.
 */

import type { TFunction } from 'i18next';

import type { Contribution } from '../bindings/Contribution';
import type { SplitSheet } from '../bindings/SplitSheet';
import { callBackendResult } from '../lib/backend';
import { usePreferences } from '../state/preferences';
import { memberOf, ownAuthor } from '../state/room';
import type { CoverSection } from './cover';

/** What the Ledger says, in names. */
export interface LedgerCredits {
  /** Whose notes stand, most work first. */
  writers: string[];
  /** Whose clips or devices stand, most work first. */
  producers: string[];
  /** Authors whose work stands and whose name this machine does not know. */
  unnamed: number;
}

/**
 * ⛔ **The credits from a Split Sheet**, `nameOf` resolving an author id to a name or `null`.
 * In the sheet's order (most standing operations first); one person once in each list.
 */
export function creditsOf(
  sheet: SplitSheet,
  nameOf: (author: string) => string | null,
): LedgerCredits {
  const writers: string[] = [];
  const producers: string[] = [];
  let unnamed = 0;
  const once = (list: string[], name: string) => {
    if (!list.includes(name)) list.push(name);
  };
  for (const row of sheet.contributions as readonly Contribution[]) {
    const writes = row.notes > 0;
    const produces = row.clips > 0 || row.devices > 0;
    if (!writes && !produces) continue;
    const name = nameOf(row.author)?.trim();
    if (!name) {
      unnamed += 1;
      continue;
    }
    if (writes) once(writers, name);
    if (produces) once(producers, name);
  }
  return { writers, producers, unnamed };
}

/**
 * ⛔ **An author's name as the Split Sheet would print it, or `null`** — never an id.
 * `own` is this machine's author id: its name is the one typed in Settings ▸ Collaboration, in a
 * room or not. Another is the handle of the room's member who wrote as them — the Split Sheet's
 * own rule (`state/room.ts`' `memberOf`), over `channels`, the binding of authors to the peers
 * they spoke on (`split_sheet_channels`, then the introductions Rust accepted).
 */
export function nameFrom(
  author: string,
  own: string | null,
  channels: ReadonlyMap<string, string>,
): string | null {
  if (author === own) return usePreferences.getState().collaboration.handle.trim() || null;
  return memberOf(author, own, channels)?.handle.trim() || null;
}

/**
 * ⛔ **Reads the Ledger**: the Split Sheet, its channels and this machine's author (the room's
 * own answer, `ownAuthor`), together. `null` when the history could not be read (no engine
 * behind a browser render, or a refusal).
 */
export async function readCredits(): Promise<LedgerCredits | null> {
  const [sheet, pairs, own] = await Promise.all([
    callBackendResult<SplitSheet>('split_sheet'),
    callBackendResult<[string, string][]>('split_sheet_channels'),
    ownAuthor(),
  ]);
  if (sheet.value === undefined || sheet.error !== undefined) return null;
  const channels = new Map(pairs.value ?? []);
  return creditsOf(sheet.value, (id) => nameFrom(id, own, channels));
}

/**
 * ⛔ **The credits page's section**: Writers and Producers where the Ledger names them, the
 * unnamed counted, then how the credits were read — or, with nobody named, why not.
 */
export function creditsSection(
  credits: LedgerCredits | null,
  t: TFunction,
  count: (n: number) => string,
): CoverSection[] {
  const rows: [string, string][] = [];
  if (credits && credits.writers.length > 0)
    rows.push([t('score:pdf.writers'), credits.writers.join(', ')]);
  if (credits && credits.producers.length > 0)
    rows.push([t('score:pdf.producers'), credits.producers.join(', ')]);
  if (credits && credits.unnamed > 0) rows.push([t('score:pdf.unnamed'), count(credits.unnamed)]);
  const said =
    credits === null
      ? t('score:pdf.creditsUnread')
      : rows.length === 0 || (credits.writers.length === 0 && credits.producers.length === 0)
        ? t('score:pdf.creditsNone')
        : t('score:pdf.creditsRule');
  return [
    { heading: t('score:pdf.credits'), rows },
    { heading: '', rows: [['', said]] },
  ];
}
