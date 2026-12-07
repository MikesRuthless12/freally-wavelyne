/**
 * ⛔⛔ **THE MASKING RADAR** — TASK-123, FR-037, § F-16.
 *
 * A list of the pairs that are fighting and the band they are fighting in,
 * worst first. ⛔ **It is an overlap calculation and the tooltip says so.** § F-16
 * forbids calling it intelligent, smart or AI, and the product's whole public
 * claim rests on that being true rather than merely unstated.
 *
 * # ⛔ Unknown is drawn, and it is not the same as clean
 *
 * A pair where either side has produced no audio reads `known: false` and is
 * drawn as **unheard**. ▶ [[lesson-a-correction-only-subtracts]]: a panel that
 * reported "no collision" for two tracks it had never listened to would be
 * making a claim nobody measured, which is the failure that once put "Shared"
 * over a running low-latency stream.
 *
 * # ⚠ Pairs, not a grid
 *
 * § F-16 describes a matrix with tracks on both axes. With thirty-two watched
 * slots that is 496 cells, of which a real session lights a handful — and the
 * useful reading is *"which two, and where"*, which is a ranked list. The rows
 * carry both slot numbers, so the grid remains a later presentation choice over
 * the same data rather than a different feature.
 */

import { useTranslation } from 'react-i18next';

import { useMasking } from '../../state/masking';
import { selectStrip } from '../../state/mixer';

import type { MaskingCell } from '../../bindings/MaskingCell';

/** Which strip a meter slot belongs to, so a row can name real tracks. */
export interface SlotNames {
  readonly [slot: number]: string | undefined;
}

/** How a cell is described to a screen reader and coloured on screen. */
function severity(cell: MaskingCell): 'unheard' | 'clear' | 'watch' | 'collision' {
  if (!cell.known) return 'unheard';
  if (cell.colliding) return 'collision';
  return cell.score > 0.3 ? 'watch' : 'clear';
}

export function MaskingRadar({
  names,
  ids,
}: {
  /** Slot to display name. */
  names: SlotNames;
  /** Slot to track id, for selecting a strip when a row is pressed. */
  ids: SlotNames;
}) {
  const { t } = useTranslation();
  const view = useMasking((state) => state.view);

  if (view === null || !view.on) return null;

  return (
    <section className="wavelyne-radar" data-testid="masking-radar" aria-label={t('mixer.radar')}>
      {/* ⛔ § F-16: "Never call itself intelligent, smart or AI. It is an overlap
          calculation and the tooltip says exactly that." */}
      <p className="wavelyne-radar-note" data-testid="masking-note">
        {t('mixer.radarNote')}
      </p>

      {/* ⛔ The session is wider than the bank watches. Said out loud rather than
          drawing those tracks as clean. */}
      {view.dropped > 0 && (
        <p className="wavelyne-radar-note" role="status" data-testid="masking-dropped">
          {t('mixer.radarDropped', { count: view.slots })}
        </p>
      )}
      {/* ⚠ The analysis fell behind its own rings, so these numbers are stale. */}
      {view.behind > 0 && (
        <p className="wavelyne-radar-note" role="status" data-testid="masking-behind">
          {t('mixer.radarBehind')}
        </p>
      )}

      {view.cells.length === 0 ? (
        <p className="wavelyne-radar-empty" data-testid="masking-empty">
          {t('mixer.radarNothing')}
        </p>
      ) : (
        <ul className="wavelyne-radar-list">
          {view.cells.map((cell) => {
            const state = severity(cell);
            const a = names[cell.a] ?? t('mixer.radarSlot', { slot: cell.a });
            const b = names[cell.b] ?? t('mixer.radarSlot', { slot: cell.b });
            return (
              <li key={`${cell.a}-${cell.b}`}>
                <button
                  type="button"
                  className="wavelyne-radar-cell"
                  data-state={state}
                  data-testid={`masking-cell-${cell.a}-${cell.b}`}
                  title={
                    state === 'unheard'
                      ? t('mixer.radarUnheard')
                      : t('mixer.radarBand', { hz: Math.round(cell.centreHz) })
                  }
                  onClick={() => {
                    // ⛔ Selects one side. § F-16 wants both EQs opened with the
                    // band highlighted; that is not built, and offering half of
                    // it honestly beats a button that pretends to do the rest.
                    const id = ids[cell.a];
                    if (id !== undefined) selectStrip(id);
                  }}
                >
                  <span className="wavelyne-radar-pair">
                    {a} · {b}
                  </span>
                  <span className="wavelyne-radar-band">
                    {state === 'unheard'
                      ? t('mixer.radarUnheard')
                      : t('mixer.radarBand', { hz: Math.round(cell.centreHz) })}
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
