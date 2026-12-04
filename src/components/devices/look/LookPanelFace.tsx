/**
 * ⛔⛔ **A STOCK DEVICE'S LOOK FACE FOR ITS PANEL'S BODY** — TASK-679C and TASK-990 to 992 (the
 * owner, 2026-11-16: *"now can you have the rest of my stock plugins look that good? and can you
 * create the face and UI cards of all of them"*). `DeviceRack` hands it to `DevicePanel` as the
 * panel's `own` body, for every stock device that has no face of its own (`ownControls.ts`).
 *
 * - a device with a face written for it (`registry.ts`: Wavelyne Reverb, Wavelyne Delay) draws
 *   that;
 * - any other draws the one look face (`LookFace`) from its layout: the one written for it
 *   (`layouts.ts`'s `lookFor`: by its type, or by having exactly a written look's controls, as
 *   every factory instrument has Wavelyne Modelled Synth's), else the one worked out from its
 *   own controls (`auto.ts`).
 *
 * ⛔ So no stock device draws the plain grid: every one has its head, its picture, its main row
 * and its detail.
 */

import { useMemo } from 'react';

import type { Visual } from '../../../bindings/Visual';

import { autoLook } from './auto';
import { familyOf } from './families';
import { lookFor } from './layouts';
import { LookFace } from './LookFace';
import type { LookFaceProps } from './parts';
import { LOOK_FACES } from './registry';

export function LookPanelFace({
  typeId,
  headline,
  domain,
  visual,
  ...props
}: LookFaceProps & {
  readonly typeId: string;
  /** How many of its controls the device calls its headline (`Face.headline`). */
  readonly headline: number;
  /** The card's: `note`, `instrument` or `audio`. */
  readonly domain: string;
  /** The picture the device declares (`Face.visual`). */
  readonly visual: Visual;
}) {
  const Face = LOOK_FACES[typeId];
  // ⚠ A device's list of controls never changes while it is on a rack: the layout is worked
  // out once for it, not at every turn of a knob.
  const ids = props.params.map((param) => param.id).join(' ');
  const look = useMemo(
    () =>
      lookFor(typeId, ids.split(' ')) ??
      autoLook(typeId, familyOf(typeId, domain) ?? 'utility', props.params, headline),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `ids` stands for the list.
    [typeId, domain, headline, ids],
  );
  if (Face !== undefined) return <Face {...props} />;
  return <LookFace {...props} look={look} domain={domain} visual={visual} />;
}
