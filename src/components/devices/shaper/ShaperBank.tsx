/**
 * ⛔ **WAVELYNE SHAPER'S CURVE BANK** — TASK-654: eleven slots, one per note from C♯ to B (C puts
 * the drawn curves back). Each holds a curve and where it loads — a shaper, its lane, one band or
 * every band. A slot takes the curve the editor shows, is opened in the editor to be drawn on its
 * own, or is emptied; each is one undo step. ⚠ The slot the engine last loaded (its own reading)
 * is lit, with its word.
 */

import { useTranslation } from 'react-i18next';

import type { ShaperBlock } from '../../../bindings/ShaperBlock';
import { IconButton } from '../../kit/IconButton';
import { LedWord } from '../../kit/Panel';
import type { KindId } from './controls';
import { SLOT_NOTES } from './curveMath';
import { READING, useReading } from './live';

interface Props {
  readonly block: ShaperBlock;
  /** The device, whose reading says which slot the engine last loaded. */
  readonly device: string;
  /** The slot open in the editor, or `null`. */
  readonly editing: number | null;
  /** Each kind's lane name, by kind and lane. */
  readonly laneName: (kind: string, lane: number) => string;
  readonly onStore: (slot: number) => void;
  readonly onEdit: (slot: number) => void;
  readonly onClear: (slot: number) => void;
}

export function ShaperBank({ block, device, editing, laneName, onStore, onEdit, onClear }: Props) {
  const { t } = useTranslation();
  const last = useReading(device, READING.bank);
  const lit = last === null || last < 0 ? null : Math.round(last);
  const bandName = (band: number | null) =>
    band === null
      ? t('shaperFace.bands.every')
      : t(`shaperFace.bands.${['low', 'mid', 'high'][band]}`);
  return (
    <ol
      className="wavelyne-shaper-slots"
      aria-label={t('shaperFace.bank')}
      data-testid="shaper-slots"
    >
      {SLOT_NOTES.map((note, slot) => {
        const held = block.bank[slot] ?? null;
        const where =
          held === null
            ? t('shaperFace.slotEmpty')
            : t('shaperFace.slotHolds', {
                name: t(`shaperFace.kinds.${held.kind as KindId}`),
                lane: laneName(held.kind, held.lane),
                band: bandName(held.band),
              });
        return (
          <li
            key={note}
            className="wavelyne-shaper-slot"
            data-editing={editing === slot}
            data-testid={`shaper-slot-${slot}`}
          >
            <span className="wavelyne-shaper-slot-note">{note}</span>
            <LedWord state={lit === slot ? 'on' : 'off'} testId={`shaper-slot-led-${slot}`}>
              {where}
            </LedWord>
            <span className="wavelyne-shaper-slot-actions">
              <IconButton
                glyph="savePreset"
                size="sm"
                label={t('shaperFace.slotStore', { note })}
                onClick={() => {
                  onStore(slot);
                }}
                testId={`shaper-slot-store-${slot}`}
              />
              <IconButton
                glyph="pencil"
                size="sm"
                label={t('shaperFace.slotEdit', { note })}
                disabled={held === null}
                disabledReason={t('shaperFace.slotEmpty')}
                onClick={() => {
                  onEdit(slot);
                }}
                testId={`shaper-slot-edit-${slot}`}
              />
              <IconButton
                glyph="trash"
                size="sm"
                label={t('shaperFace.slotClear', { note })}
                disabled={held === null}
                disabledReason={t('shaperFace.slotEmpty')}
                onClick={() => {
                  onClear(slot);
                }}
                testId={`shaper-slot-clear-${slot}`}
              />
            </span>
          </li>
        );
      })}
    </ol>
  );
}
