/**
 * ⛔⛔ **THE DESK: EVERY SHEET, SMALL, UNDER THE TRAY** — Phase M4, TASK-394 (PRD FR-108: *click a
 * sheet … to open it full width*).
 *
 * The panel's sheet area while the reader is closed: a card per sheet in the tray's order — the
 * full score first — its key, its name and its first page. A click (or Enter) opens it in the
 * reader. ⛔ The first pages are engraved when the page is idle and the song still
 * (`engraving.ts`), so a desk opened mid-song shows its sheets' names until the song stops; a
 * track past the bound shows why instead (*Error: a track that cannot be engraved names why*).
 */

import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import type { SheetEntry } from './entries';
import { engravedNow, engraveFailed, useEngravings } from './engraving';
import { openLabel, openSheet } from './reader';
import { SheetKey } from './SheetTray';

/** One sheet's first page, as engraved — the engraving's own canvas, put in place. */
function FirstPage({ engravingKey }: { engravingKey: string }) {
  const holder = useRef<HTMLSpanElement>(null);
  // ⚠ Subscribed, so a page landing draws here.
  useEngravings((state) => state.landed);
  const engraving = engravedNow(engravingKey);
  useEffect(() => {
    const element = holder.current;
    if (element === null || engraving === undefined) return;
    const canvas = engraving.view.live;
    canvas.classList.add('wavelyne-sheets-card-canvas');
    element.replaceChildren(canvas);
    return () => {
      canvas.remove();
    };
  }, [engraving]);
  return (
    <span
      ref={holder}
      className="wavelyne-sheets-card-page"
      aria-hidden="true"
      data-engraved={engraving === undefined ? undefined : true}
    />
  );
}

export function SheetDesk({
  entries,
  names,
  keys,
}: {
  entries: readonly SheetEntry[];
  /** Each sheet's name, by its id. */
  names: ReadonlyMap<string, string>;
  /** Each sheet's engraving key, by its id (none: it cannot be engraved). */
  keys: ReadonlyMap<string, string>;
}) {
  const { t } = useTranslation();
  useEngravings((state) => state.landed);
  return (
    <ul className="wavelyne-sheets-desk" aria-label={t('sheets.desk')} data-testid="sheets-desk">
      {entries.map((entry, i) => {
        const name = names.get(entry.id) ?? '';
        const key = keys.get(entry.id);
        const failed = key === undefined ? undefined : engraveFailed(key);
        const label = openLabel(t, name, i + 1);
        return (
          <li key={entry.id} className="wavelyne-sheets-card-item">
            <button
              type="button"
              className="wavelyne-sheets-card"
              aria-label={label}
              data-tip={label}
              data-testid={`sheets-card-${entry.id}`}
              onClick={() => {
                openSheet(entry.id);
              }}
            >
              {key !== undefined && failed === undefined ? (
                <FirstPage engravingKey={key} />
              ) : (
                <span className="wavelyne-sheets-card-page wavelyne-sheets-card-why">
                  {entry.tooMany === null
                    ? t('sheets.failed')
                    : t('sheets.tooMany', {
                        notes: entry.tooMany.notes,
                        most: entry.tooMany.most,
                      })}
                </span>
              )}
              <span className="wavelyne-sheets-card-name">
                <SheetKey number={i + 1} />
                {name}
              </span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
