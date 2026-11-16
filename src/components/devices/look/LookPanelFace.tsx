/**
 * ⛔ **A look device's face for a panel's body**, by its type — nothing for any other device
 * (TASK-679C). `DeviceRack` hands it to `DevicePanel` as the panel's `own` body.
 */

import type { LookFaceProps } from './parts';
import { LOOK_FACES } from './registry';

export function LookPanelFace({ typeId, ...props }: LookFaceProps & { readonly typeId: string }) {
  const Face = LOOK_FACES[typeId];
  return Face === undefined ? null : <Face {...props} />;
}
