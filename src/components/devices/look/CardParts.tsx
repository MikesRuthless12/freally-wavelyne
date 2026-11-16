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

import type { Found } from '../m13b/controls';

import { PICTURES } from './registry';
import { useTimeView } from './useTimeView';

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
