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
 * - **An instrument's picture** (the owner's note on the samples, 2026-11-15: *an instrument card
 *   with no picture leaves its body empty — instruments need a picture too*): the note it plays,
 *   as it sounds now (`note_view`), on every stock instrument's card.
 */

import type { Found } from '../m13b/controls';

import { NotePicture } from './NotePicture';
import { PICTURES, cardIsPictured } from './registry';
import { useNoteView, useTimeView } from './useDeviceView';

interface CardPictureInput {
  readonly typeId: string;
  readonly track: string;
  readonly device: string;
  readonly found: ReadonlyMap<string, Found>;
  /** What the device's controls read now: the picture is asked again when it moves. */
  readonly revision: string;
}

/**
 * ⛔ **The card's picture in small** — a look device's own drawing at the card's size, else an
 * instrument's note. ⚠ Two components under one door, so each asks only its own command.
 */
export function CardPicture({ domain, ...input }: CardPictureInput & { readonly domain: string }) {
  if (!cardIsPictured(input.typeId, domain)) return null;
  return PICTURES[input.typeId] !== undefined ? (
    <LookCardPicture {...input} />
  ) : (
    <NoteCardPicture {...input} />
  );
}

/** A look device's picture: its own answer to one hit. */
function LookCardPicture({ typeId, track, device, found, revision }: CardPictureInput) {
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

/** An instrument's picture: the note it plays, as it sounds now. */
function NoteCardPicture({ track, device, revision }: CardPictureInput) {
  const view = useNoteView(track, device, revision);
  return (
    <div className="wavelyne-device-card-picture">
      <NotePicture view={view} size="card" testId={`device-picture-${device}`} />
    </div>
  );
}
