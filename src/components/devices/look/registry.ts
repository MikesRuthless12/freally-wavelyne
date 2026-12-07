/**
 * ⛔⛔ **THE LOOK DEVICES' FACES, BY TYPE** — TASK-679C: each look device's face, drawn as its
 * panel's body by the rack. ⚠ A device joins the look by joining this table and `layouts.ts`'s
 * `LOOKS`. Which PICTURE a device draws is not decided here: that is the one rule
 * (`pictureRule.ts`), asked by `DevicePicture` for a card and a face alike.
 */

import type { ComponentType } from 'react';

import { DelayLookFace, ReverbLookFace } from './LookFace';
import type { LookFaceProps } from './parts';

/** ⛔ The look faces, by device type. */
export const LOOK_FACES: Readonly<Record<string, ComponentType<LookFaceProps>>> = {
  reverb: ReverbLookFace,
  delay: DelayLookFace,
};
