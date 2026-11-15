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

/** ⛔ The look pictures, by device type — what a card draws small. */
export const PICTURES: Readonly<Record<string, ComponentType<PictureInput>>> = {
  reverb: ReverbPictureFor,
  delay: DelayPictureFor,
};
