/**
 * ⛔⛔ **THE CARD'S OWN PARTS: ITS PRESET MENU AND ITS PICTURE IN SMALL** — TASK-679C (the owner,
 * 2026-11-14: *"same with my UI Cards"*; the card is the face in small).
 *
 * - **The preset menu** on the card's head: the device's factory library (`factory_presets`, its
 *   type's), a preset put on as one undo step (`factory_apply`), the rack and an open panel read
 *   again after. ⚠ A device whose library is not written yet says so on a disabled menu, never an
 *   empty list that opens.
 * - **The picture in small**: the face's own drawing at the card's size, from the same engine
 *   answer, asked again when the device's controls move. ⛔ Every stock instrument and every
 *   stock audio effect has one (the owner, 2026-11-15: *an instrument card with no picture leaves
 *   its body empty*; 2026-11-16: *"can you create the face and UI cards of all of them"*): which
 *   is the one rule's (`pictureRule.ts`), and the drawing `DevicePicture`'s.
 */

import type { Visual } from '../../../bindings/Visual';
import type { Found } from '../m13b/controls';

import { DevicePicture } from './DevicePicture';
import { cardIsPictured } from './pictureRule';

interface CardPictureInput {
  readonly typeId: string;
  /** The card's: `note`, `instrument` or `audio`. */
  readonly domain: string;
  /** The picture the device declares (`Face.visual`). */
  readonly visual: Visual;
  readonly track: string;
  readonly device: string;
  readonly found: ReadonlyMap<string, Found>;
  /** What the device's controls read now: the picture is asked again when it moves. */
  readonly revision: string;
}

/**
 * ⛔ **The card's picture in small** — the device's own, by the one rule; nothing for a device
 * that draws none (a note device).
 */
export function CardPicture(input: CardPictureInput) {
  if (!cardIsPictured(input.typeId, input.domain, input.visual)) return null;
  return (
    <div className="wavelyne-device-card-picture">
      <DevicePicture
        {...input}
        readings={null}
        size="card"
        testId={`device-picture-${input.device}`}
      />
    </div>
  );
}
