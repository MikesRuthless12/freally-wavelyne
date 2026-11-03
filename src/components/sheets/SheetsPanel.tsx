/**
 * ⛔⛔ **THE SHEETS PANEL — Phase M4, TASK-393/394, PRD § 8.11.**
 *
 * The owner's answer (2026-11-02, TASK-390): the sheets live in a panel of their own, like the
 * Stage, hidden by default (its button, View ▸ Sheets and `Mod+7` are the layout's). **Its top band
 * is the sheet tray** (TASK-393, `SheetTray.tsx`) — never over the view — and under it the sheet
 * area: **the desk** (`SheetDesk.tsx`, every sheet small) or, a sheet opened, **the reader** full
 * width (TASK-394, `SheetReader.tsx`).
 *
 * - ⛔ **The sheets' data is followed only while the panel is mounted** (`sheets/data.ts`'
 *   `watchSheets`, counted with the stage's desk), and it feeds the one clock the reader lights by.
 * - ⛔ **Engraved lazily, behind the engraver's door** (`engraving.ts`): nothing of VexFlow loads
 *   until a sheet is wanted, the desk's wait for an idle moment with the song still, and the
 *   reader's is engraved when it opens.
 * - ⛔ **The keys 1–9 and Esc are the shortcut table's** (`lib/shortcuts.ts`, `reader.ts`): the
 *   panel is their scope (`data-shortcut-scope="sheets"`) and publishes its order for them.
 * - *Empty:* no MIDI track to engrave. *Error:* a track past the bound names why — on its chip, its
 *   card and its reader.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { scoreClock } from '../../score/state/transport';
import { useSheetsData, watchSheets } from '../../sheets/data';
import type { SheetsModule } from '../../sheets/open';
import { useArrangement } from '../../state/seam';
import { useWornTheme } from '../../state/theme';
import '../../styles/sheets.css';
import { leadEntry, leadTrackOf, trayEntries, type SheetEntry } from './entries';
import {
  engrave,
  engravedNow,
  engraveFailed,
  engraveWhenIdle,
  keepOnly,
  keyOf,
  useEngravings,
  type EngraveAsk,
  type Engraving,
} from './engraving';
import { closeSheet, setSheetOrder, useSheetReader } from './reader';
import { SheetDesk } from './SheetDesk';
import { SheetReader } from './SheetReader';
import { SheetTray } from './SheetTray';

/** What the reader shows for an entry that cannot be engraved: why, in words. */
function Why({ children, onClose }: { children: string; onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <section
      className="wavelyne-sheets-reader"
      aria-label={children}
      tabIndex={-1}
      data-testid="sheets-reader"
    >
      <div className="wavelyne-sheets-reader-bar" data-fluid-row>
        <button
          type="button"
          className="wavelyne-sheets-reader-back"
          title={t('reader.back')}
          aria-label={t('reader.back')}
          data-testid="sheets-reader-back"
          onClick={onClose}
        >
          ←
        </button>
      </div>
      <p className="wavelyne-sheets-why" role="status" data-testid="sheets-reader-why">
        {children}
      </p>
    </section>
  );
}

/** ⛔ The reader on `entry`: its sheet engraved now, or why it cannot be. */
function ReaderFor({
  entry,
  ask,
  name,
  detail,
}: {
  entry: SheetEntry;
  ask: EngraveAsk | null;
  name: string;
  detail?: string | undefined;
}) {
  const { t } = useTranslation();
  useEngravings((state) => state.landed);
  const [, setAsked] = useState(0);
  /** The engraving last shown, and whose: kept on screen while its next one is made. */
  const shown = useRef<{ id: string; engraving: Engraving } | null>(null);
  useEffect(() => {
    if (ask === null) return;
    // ⛔ A sheet already on screen that changed while the song plays is engraved again once the
    // song stops (`engraving.ts`): an engraving is a long task, and every frame is wanted. The one
    // shown meanwhile is the one before.
    if (shown.current?.id === entry.id && scoreClock.running) {
      engraveWhenIdle([ask]);
      return;
    }
    const landed = () => {
      setAsked((n) => n + 1);
    };
    void engrave(ask).then(landed, landed);
  }, [ask, entry.id]);
  const back = () => {
    closeSheet();
  };
  if (entry.noNotes === true) return <Why onClose={back}>{t('reader.noNotes')}</Why>;
  if (entry.tooMany !== null) {
    return (
      <Why onClose={back}>
        {t('sheets.tooMany', { notes: entry.tooMany.notes, most: entry.tooMany.most })}
      </Why>
    );
  }
  const made = ask === null ? undefined : engravedNow(ask.key);
  if (made !== undefined) shown.current = { id: entry.id, engraving: made };
  const engraving = made ?? (shown.current?.id === entry.id ? shown.current.engraving : undefined);
  if (engraving === undefined) {
    return (
      <Why onClose={back}>
        {ask !== null && engraveFailed(ask.key) !== undefined
          ? t('sheets.failed')
          : t('sheets.loading')}
      </Why>
    );
  }
  return <SheetReader engraving={engraving} name={name} detail={detail} onClose={back} />;
}

export function SheetsPanel() {
  const { t, i18n } = useTranslation();
  const song = useSheetsData((state) => state.song);
  const tracks = useSheetsData((state) => state.tracks);
  const arranged = useArrangement((state) => state.view?.tracks);
  const open = useSheetReader((state) => state.open);
  const theme = useWornTheme();

  // ⛔ The sheets followed while the panel shows, and only then.
  useEffect(() => watchSheets(), []);
  // ⚠ The open sheet outlives the panel: shown again, it reads where it was — and the Lyric
  // Lane's *Lead sheet* opens the reader before the panel mounts (`reader.ts`' `openLeadSheet`).

  const entries = useMemo(() => trayEntries({ song, tracks }), [song, tracks]);
  useEffect(() => {
    setSheetOrder(entries.map((entry) => entry.id));
  }, [entries]);

  /** A sheet's name: the full score's, a track's own (the arrangement's, else the sheet's). */
  const nameOf = (entry: SheetEntry): string => {
    if (entry.kind === 'score') return t('score:sheets.score');
    const track = arranged?.find((each) => each.id === entry.trackId);
    const own = track?.name ?? entry.tracks[0]?.sheet.name ?? '';
    // ⚠ A lead sheet as its engraving names it (`track.ts`' `leadInput`): *Lead sheet · Vox*.
    return entry.kind === 'lead' ? `${t('score:sheets.lead')} · ${own}` : own;
  };

  const lead = open === null ? null : leadTrackOf(open);
  const leading = useMemo(
    () => (lead === null ? null : leadEntry({ song, tracks }, lead)),
    [lead, song, tracks],
  );
  const reading =
    open === null ? null : (leading ?? entries.find((entry) => entry.id === open) ?? null);

  // ⛔ What each sheet is engraved from: its revision, the language and the theme.
  const asks = useMemo(() => {
    const maps = song?.maps;
    const out = new Map<string, EngraveAsk>();
    if (maps === undefined) return out;
    const words = (sheets: SheetsModule) => sheets.sheetWords(t);
    for (const entry of leading === null ? entries : [...entries, leading]) {
      if (entry.tracks.length === 0) continue;
      out.set(entry.id, { entry, maps, words, key: keyOf(entry, i18n.language, theme) });
    }
    return out;
  }, [song, entries, leading, t, i18n.language, theme]);

  // ⛔ The desk's first pages, engraved when the page is idle and the song still; the engravings
  // of sheets that changed let go.
  useEffect(() => {
    keepOnly(new Set([...asks.values()].map((ask) => ask.key)));
    if (open === null) engraveWhenIdle([...asks.values()]);
  }, [asks, open]);

  // ⚠ A sheet whose track went (deleted, emptied) is no longer there to read: back to the desk.
  useEffect(() => {
    if (open !== null && reading === null && song !== null) closeSheet();
  }, [open, reading, song]);

  const names = new Map(entries.map((entry) => [entry.id, nameOf(entry)]));
  const keys = new Map([...asks].map(([id, ask]) => [id, ask.key]));

  const detail = (() => {
    if (reading?.kind !== 'lead' || reading.tracks.length === 0) return undefined;
    const chords = reading.chords;
    if (chords === null) {
      return reading.tracks[0]!.sheet.symbols.length > 0
        ? t('reader.chordsOwn')
        : t('reader.chordsNone');
    }
    const from = arranged?.find((each) => each.id === chords.trackId)?.name ?? chords.sheet.name;
    return t('reader.chordsFrom', { track: from });
  })();

  return (
    <div className="wavelyne-sheets-panel" data-testid="sheets-panel" data-shortcut-scope="sheets">
      {entries.length > 0 && <SheetTray entries={entries} open={open} />}
      {reading !== null ? (
        <ReaderFor
          entry={reading}
          ask={asks.get(reading.id) ?? null}
          name={nameOf(reading)}
          detail={detail}
        />
      ) : entries.length > 0 ? (
        <SheetDesk entries={entries} names={names} keys={keys} />
      ) : (
        <div className="wavelyne-sheets-empty" role="status" data-testid="sheets-empty">
          <h2>{t('sheets.empty')}</h2>
          <p>{t('sheets.emptyBody')}</p>
        </div>
      )}
    </div>
  );
}
