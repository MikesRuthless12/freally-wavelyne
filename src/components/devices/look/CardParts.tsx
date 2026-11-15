/**
 * ⛔⛔ **THE CARD'S OWN PARTS: ITS PRESET MENU AND ITS PICTURE IN SMALL** — TASK-679C (the owner,
 * 2026-11-14: *"same with my UI Cards"*; the card is the face in small).
 *
 * - **The preset menu** on the card's head: the device's factory library (`factory_presets`, its
 *   type's), a preset put on as one undo step (`factory_apply`), the rack and an open panel read
 *   again after. ⚠ A device whose library is not written yet says so on a disabled menu, never an
 *   empty list that opens.
 * - **The picture in small**: the face's own drawing at the card's size, from the same engine
 *   answer (`time_view`), asked again when the device's controls move.
 */

import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { FactoryEntry } from '../../../bindings/FactoryEntry';
import type { ParamChanged } from '../../../bindings/ParamChanged';
import { callBackendResult } from '../../../lib/backend';
import { landParamChanged, refreshRack } from '../../../state/plugins';
import { IconMenu, type MenuItem } from '../../kit/IconMenu';
import type { Found } from '../m13b/controls';

import { libraryOf } from './parts';
import { PICTURES } from './registry';
import { useTimeView } from './useTimeView';

/**
 * ⛔ **The card's preset menu** — its type's factory library, one undo step a choice: a cap on the
 * card's head that opens the list. `onSaid` hears the preset put on, or the sentence a refusal
 * gave, for the card to say under its name.
 */
export function CardPresets({
  typeId,
  track,
  device,
  name,
  testId,
  onSaid,
}: {
  readonly typeId: string;
  readonly track: string | undefined;
  readonly device: string;
  /** The device's own name, for the menu's accessible name. */
  readonly name: string;
  readonly testId: string;
  readonly onSaid?: (said: { readonly text: string; readonly refused: boolean }) => void;
}) {
  const { t } = useTranslation();
  const [entries, setEntries] = useState<readonly FactoryEntry[]>([]);
  useEffect(() => {
    let current = true;
    void libraryOf(typeId).then((list) => {
      if (current) setEntries(list);
    });
    return () => {
      current = false;
    };
  }, [typeId]);
  const items: readonly MenuItem[] = useMemo(
    () =>
      entries.map((entry) => ({
        id: String(entry.index),
        label: entry.name,
        onSelect: () => {
          if (track === undefined) return;
          void callBackendResult<ParamChanged>('factory_apply', {
            track,
            device,
            index: entry.index,
          }).then(({ value: changed, error }) => {
            if (changed === undefined) {
              onSaid?.({
                text: error === undefined || error === '' ? t('look.presetRefused') : error,
                refused: true,
              });
              return;
            }
            onSaid?.({ text: entry.name, refused: false });
            landParamChanged(device, changed);
            void refreshRack(track);
          });
        },
      })),
    [entries, track, device, onSaid, t],
  );
  return (
    <IconMenu
      glyph="knobs"
      size="sm"
      label={t('look.presetsOf', { name })}
      items={items}
      disabled={items.length === 0 || track === undefined}
      disabledReason={t('look.noPresets')}
      testId={testId}
    />
  );
}

/** ⛔ **The card's picture in small** — the face's drawing, at the card's size. */
export function CardPicture({
  typeId,
  track,
  device,
  found,
  revision,
}: {
  readonly typeId: string;
  readonly track: string;
  readonly device: string;
  readonly found: ReadonlyMap<string, Found>;
  /** What the device's controls read now: the picture is asked again when it moves. */
  readonly revision: string;
}) {
  const view = useTimeView(track, device, revision);
  const Picture = PICTURES[typeId];
  if (Picture === undefined) return null;
  return (
    <div className="wavelyne-device-card-picture">
      <Picture
        view={view}
        readings={null}
        found={found}
        size="card"
        testId={`device-picture-${device}`}
      />
    </div>
  );
}
