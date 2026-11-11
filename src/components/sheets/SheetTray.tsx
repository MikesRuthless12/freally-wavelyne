/**
 * ⛔⛔ **THE SHEET TRAY** — Phase M4, TASK-393 (PRD FR-107, § 8.11; Handscore's
 * `SheetTray/SheetTray.tsx`, its TASK-384).
 *
 * **The Sheets panel's top band, never over the view** (owner, 2026-11-02): the full score's chip
 * first — it holds them all, and *Drag all* is its grip — then **a chip per MIDI track that holds
 * notes, in the arrangement's order**, scrolling sideways when they outrun the band; then the
 * Audio ↔ MIDI slider and the PDF and Print icons (THE LAYOUT PASS, TASK-437I: the panel is for
 * reading, so it keeps no rendered key). Each chip is numbered as the key that opens it
 * (1–9, `reader.ts`), and its name opens its sheet in the reader — again, back.
 *
 * Each track's chip (owner, 2026-11-02, TASK-390):
 *
 * - **M and S: the track's own mixer mute and solo** — one truth, the same two the track's header
 *   and its strip press (`state/mixer.ts`), Ctrl-click soloing beside the others as there;
 * - **Lock: the track's lock** (TASK-393A, the arrangement's own `setTrackLocked` and padlock,
 *   the ones the track's header and its strip press — `LockToggle.tsx`): its notes can't be changed anywhere until
 *   it is unlocked;
 * - **its drag grip** (`Grip.tsx`): the track's MIDI out of the window, Wavelyne's drag-out.
 * - ⛔ **No re-roll**: generation is MIDI Master's (owner, 2026-10-28).
 *
 * A track past the bound keeps its chip and names why (`tooMany`), and its sheet says so.
 *
 * ⛔ Every toggle here is gray off, white under the pointer, Freally green on (`sheets.css`); the
 * three keys are the hardware set's LED keys (`HardToggle`), which light in their own render.
 */

import { useTranslation } from 'react-i18next';

import { exportSheetsPdf, printSheets } from '../../pdf/export';
import { usePdfJob } from '../../pdf/job';
import { setTrackLocked } from '../../state/arrangement';
import { pressSolo, setMute } from '../../state/mixer';
import { useArrangement } from '../../state/seam';
import { hexOf } from '../arrangement/layout';
import { PADLOCK } from '../arrangement/LockToggle';
import { HardToggle } from '../hardware/HardButton';
import { IconButton } from '../kit/IconButton';
import { Group, VRule } from '../kit/Panel';
import { BalanceSlider } from './BalanceSlider';
import type { SheetEntry } from './entries';
import { DragAllGrip, TrackGrip } from './Grip';
import { KEYED, openLabel, toggleSheet } from './reader';

/** The key that opens sheet `number` (from 1), drawn beside its name — none past the keyed ones. */
export function SheetKey({ number }: { number: number }) {
  return number <= KEYED ? (
    <kbd className="wavelyne-sheets-key" aria-hidden="true">
      {number}
    </kbd>
  ) : null;
}

/** A chip's name: the key that opens its sheet, and the sheet's name — pressed while it is open. */
function ChipName({
  id,
  number,
  name,
  open,
}: {
  id: string;
  number: number;
  name: string;
  open: boolean;
}) {
  const { t } = useTranslation();
  const title = open ? t('reader.back') : openLabel(t, name, number);
  return (
    <button
      type="button"
      className="wavelyne-sheets-chip-name"
      aria-pressed={open}
      data-tip={title}
      data-testid={`sheets-open-${id}`}
      onClick={() => {
        toggleSheet(id);
      }}
    >
      <SheetKey number={number} />
      <span className="wavelyne-sheets-chip-label">{name}</span>
    </button>
  );
}

/** ⛔ A track's chip: its grip, its name, M, S and Lock. */
function TrackChip({ entry, number, open }: { entry: SheetEntry; number: number; open: boolean }) {
  const { t } = useTranslation();
  const id = entry.trackId ?? entry.id;
  const track = useArrangement((state) => state.view?.tracks.find((each) => each.id === id));
  const name = track?.name ?? entry.tracks[0]?.sheet.name ?? '';
  const muted = track?.muted ?? false;
  const soloed = track?.soloed ?? false;
  const locked = track?.locked === true;
  const colour = track === undefined ? undefined : hexOf(track.color);
  return (
    <div
      className="wavelyne-sheets-chip"
      role="group"
      aria-label={name}
      data-testid={`sheets-chip-${id}`}
      data-too-many={entry.tooMany === null ? undefined : true}
      // ⚠ The track's own colour along the chip's top — none past the bound, where the error's is.
      style={
        colour === undefined || entry.tooMany !== null ? undefined : { borderTopColor: colour }
      }
    >
      <TrackGrip trackId={id} name={name} />
      <ChipName id={id} number={number} name={name} open={open} />
      {entry.tooMany !== null && (
        <span className="wavelyne-sheets-chip-why" data-testid={`sheets-too-many-${id}`}>
          {t('sheets.tooManyShort', { notes: entry.tooMany.notes })}
        </span>
      )}
      <span className="wavelyne-sheets-chip-keys">
        <HardToggle
          data-role="mute"
          on={muted}
          label={t('mixer.mute', { channel: name })}
          data-tip={t('mixer.mute', { channel: name })}
          data-testid={`sheets-mute-${id}`}
          onClick={() => {
            void setMute(id, !muted);
          }}
        >
          M
        </HardToggle>
        <HardToggle
          data-role="solo"
          on={soloed}
          label={t('mixer.solo', { channel: name })}
          data-tip={t('mixer.solo', { channel: name })}
          data-testid={`sheets-solo-${id}`}
          onClick={(event) => {
            void pressSolo(id, event.ctrlKey || event.metaKey);
          }}
        >
          S
        </HardToggle>
        <HardToggle
          data-role="lock"
          on={locked}
          label={t('tray.lock', { track: name })}
          data-tip={t('tray.lock', { track: name })}
          data-testid={`sheets-lock-${id}`}
          onClick={() => {
            void setTrackLocked(id, !locked);
          }}
        >
          {PADLOCK}
        </HardToggle>
      </span>
    </div>
  );
}

/**
 * ⛔ The PDF and Print icons: the sheets as a PDF, and printed (TASK-396's `pdf/export.ts`). ⛔ Both
 * wait while either is being made — one pressed here, or asked from the File menu (`pdf/job.ts`'
 * `usePdfJob`) — as the menu's own items do. What it came to is said once, by the job's own line
 * (`PdfStatus`); both doors never reject, and a second press joins the one running.
 */
function PaperKeys() {
  const { t } = useTranslation();
  const busy = usePdfJob((job) => job.busy);
  // ⚠ While one is being made (and so both are disabled), the tooltip says so — the job's words.
  const why = busy === 'print' ? t('pdf.printing') : t('score:pdf.writing');
  return (
    <Group label={t('tray.print')} hideLabel>
      <IconButton
        glyph="exportPdf"
        label={t('score:pdf.title')}
        disabled={busy !== null}
        disabledReason={why}
        testId="sheets-pdf"
        onClick={() => {
          void exportSheetsPdf();
        }}
      />
      <IconButton
        glyph="print"
        label={t('tray.printTitle')}
        disabled={busy !== null}
        disabledReason={why}
        testId="sheets-print"
        onClick={() => {
          void printSheets();
        }}
      />
    </Group>
  );
}

export function SheetTray({
  entries,
  open,
}: {
  entries: readonly SheetEntry[];
  open: string | null;
}) {
  const { t } = useTranslation();
  const score = entries.find((entry) => entry.kind === 'score');
  const tracks = entries.filter((entry) => entry.kind === 'track');
  const all = score === undefined ? [] : score.tracks.map((track) => track.trackId);
  const numberOf = (entry: SheetEntry) => entries.indexOf(entry) + 1;
  return (
    <div
      className="wavelyne-sheets-tray"
      role="group"
      aria-label={t('score:tray.label')}
      data-testid="sheets-tray"
    >
      {score !== undefined && (
        <div
          className="wavelyne-sheets-chip"
          role="group"
          aria-label={t('score:sheets.score')}
          data-sheet="score"
          data-testid="sheets-chip-score"
        >
          <DragAllGrip trackIds={all} />
          <ChipName
            id="score"
            number={numberOf(score)}
            name={t('score:sheets.score')}
            open={open === 'score'}
          />
        </div>
      )}
      {/* ⛔ The tracks' chips scroll sideways when they outrun the band, the full score kept. */}
      <div className="wavelyne-sheets-chips" data-testid="sheets-chips">
        {tracks.map((entry) => (
          <TrackChip
            key={entry.id}
            entry={entry}
            number={numberOf(entry)}
            open={open === entry.id}
          />
        ))}
      </div>
      <div className="wavelyne-sheets-tools">
        <BalanceSlider />
        <VRule />
        <PaperKeys />
      </div>
    </div>
  );
}
