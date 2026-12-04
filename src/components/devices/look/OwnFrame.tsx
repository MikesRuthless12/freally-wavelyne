/**
 * ⛔⛔ **AN OLDER FACE OF ITS OWN, IN THE LOOK'S FRAME** — TASK-679C (the owner, 2026-11-16: *"now
 * can you have the rest of my stock plugins look that good?"*). Twenty-six stock devices drew a
 * face of their own before the look (`ownControls.ts`): their editors, their live strips, their
 * bands and stacks. Each keeps all of that, and is drawn now as every other stock device is:
 *
 * - **in the panel's body**, on the look's chassis, its family's accent on the panel's top edge
 *   (it stood under its panel, on the rack's floor);
 * - **under the look's display**: the device's own picture, large, by the one rule, with the
 *   sound now on it (the plain panel's small picture stood there) — except a face that draws
 *   its own picture as its editor (`OWN_PICTURE`: the EQ's bands are dragged on its curve);
 * - **every control a cell of the look's grid** — named above, the fleet knob, its value in its
 *   window — by each face's own control (`Cell`), under the look's titles (`look.css`).
 *
 * ⚠ What a face draws is the face's still: nothing here knows a device's controls.
 */

import { useMemo, type ReactNode } from 'react';

import type { PanelParam } from '../../../bindings/PanelParam';
import type { Visual } from '../../../bindings/Visual';
import { byId, revisionOf } from '../m13b/controls';
import { useReadings } from '../m13b/readings';
import { OWN_PICTURE } from '../ownControls';

import { FaceDisplay } from './FaceDisplay';
import { familyOf } from './families';
import { pictureAsked } from './pictureRule';

import './look.css';
import './frame.css';

export function OwnFrame({
  typeId,
  domain,
  visual,
  track,
  device,
  params,
  children,
}: {
  readonly typeId: string;
  /** The card's: `note`, `instrument` or `audio`. */
  readonly domain: string;
  /** The picture the device declares (`Face.visual`). */
  readonly visual: Visual;
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
  /** The device's own face. */
  readonly children: ReactNode;
}) {
  const family = familyOf(typeId, domain) ?? 'utility';
  // ⚠ A face that draws its own picture is not given a second one over it.
  const pictured = !OWN_PICTURE.has(typeId) && pictureAsked(typeId, domain, visual) !== 'none';
  return (
    <div
      className="wavelyne-look-face"
      data-family={family}
      data-own="true"
      // ⚠ A face that draws its own picture is as wide as one the look pictures.
      data-pictured={pictured || OWN_PICTURE.has(typeId) ? 'true' : 'false'}
      data-testid={`look-frame-${typeId}`}
    >
      {pictured && (
        <FrameDisplay
          typeId={typeId}
          domain={domain}
          visual={visual}
          track={track}
          device={device}
          params={params}
        />
      )}
      {children}
    </div>
  );
}

/** ⛔ The frame's display: its own component, so a face with none reads nothing for one. */
function FrameDisplay({
  typeId,
  domain,
  visual,
  track,
  device,
  params,
}: {
  readonly typeId: string;
  readonly domain: string;
  readonly visual: Visual;
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
}) {
  const found = useMemo(() => byId(params), [params]);
  const readings = useReadings(device);
  return (
    <FaceDisplay
      typeId={typeId}
      family={familyOf(typeId, domain) ?? 'utility'}
      domain={domain}
      visual={visual}
      track={track}
      device={device}
      found={found}
      readings={readings}
      revision={revisionOf(params)}
    />
  );
}
