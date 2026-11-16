/**
 * ⛔⛔ **THE LOOK DEVICES, BY TYPE** — TASK-679C: each look device's face (drawn as its panel's
 * body by the rack) and its picture (drawn large on its face and small on its card). ⚠ A device
 * joins the look by joining these two tables and `layouts.ts`'s `LOOKS`.
 */

import type { ComponentType } from 'react';

import { DelayLookFace, DelayPictureFor, ReverbLookFace, ReverbPictureFor } from './LookFace';
import type { LookFaceProps, PictureInput } from './parts';

/** ⛔ The look faces, by device type. */
export const LOOK_FACES: Readonly<Record<string, ComponentType<LookFaceProps>>> = {
  reverb: ReverbLookFace,
  delay: DelayLookFace,
};

/**
 * ⛔ **Whether a stock card draws a picture**: a look device has its own, and every instrument
 * draws the note it plays (`NotePicture`; the owner's note on the samples: *instruments need a
 * picture too*). ⚠ One rule, asked by the card for its layout and by `CardPicture` for the
 * drawing, so the two cannot disagree.
 */
export function cardIsPictured(typeId: string | undefined, domain: string): boolean {
  return typeId !== undefined && (PICTURES[typeId] !== undefined || domain === 'instrument');
}

/** ⛔ The look pictures, by device type — what a card draws small. */
export const PICTURES: Readonly<Record<string, ComponentType<PictureInput>>> = {
  reverb: ReverbPictureFor,
  delay: DelayPictureFor,
};
