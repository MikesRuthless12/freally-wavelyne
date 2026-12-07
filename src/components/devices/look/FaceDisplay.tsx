/**
 * ⛔⛔ **A FACE'S DISPLAY** — TASK-679C: the look's one large picture of a device, by the one rule
 * (`pictureRule.ts`), with the sound now on it, and under it the live pictures no still
 * measurement says (`LivePictures.tsx`: a dynamics device's reduction over the last seconds, a
 * stereo device's field).
 *
 * One block for every face in the look's frame: the look faces (`LookFace`) and the older faces
 * of their own (`OwnFrame`), so a device's picture is one drawing wherever its controls are
 * drawn. ⛔ Shown to the engine while mounted, for what the picture is drawn against.
 */

import type { Visual } from '../../../bindings/Visual';
import { useLiveFace } from '../../../state/faces';
import { useReducedMotion } from '../../../state/motion';
import { needsOf } from '../liveReadings';
import type { Found } from '../m13b/controls';

import { DevicePicture } from './DevicePicture';
import type { Family } from './families';
import { FieldPicture, ReductionPicture } from './LivePictures';

export function FaceDisplay({
  typeId,
  family,
  domain,
  visual,
  track,
  device,
  found,
  readings,
  revision,
}: {
  readonly typeId: string;
  readonly family: Family;
  /** The card's: `note`, `instrument` or `audio`. */
  readonly domain: string;
  /** The picture the device declares (`Face.visual`). */
  readonly visual: Visual;
  readonly track: string;
  readonly device: string;
  readonly found: ReadonlyMap<string, Found>;
  /** The device's own readings (`device_readings`), or `null`. */
  readonly readings: readonly number[] | null;
  /** The controls' values as one string: the picture is asked again when it changes. */
  readonly revision: string;
}) {
  // ⛔ Shown to the engine while mounted, so it copies the device's readings each block — and
  // its spectrum or its stereo field, where the picture it declares is drawn against one.
  const live = useLiveFace(device, needsOf(visual) ?? 0);
  const latest = live?.latest ?? null;
  const reduced = useReducedMotion();
  return (
    <>
      {/* ⛔ The device's own picture, large: by the one rule, asked again as a control moves;
          the level coming out now beside it, the sound now on it. */}
      <DevicePicture
        typeId={typeId}
        domain={domain}
        visual={visual}
        track={track}
        device={device}
        found={found}
        readings={readings}
        outLevel={latest?.levelOut ?? null}
        live={
          latest === null
            ? null
            : {
                input: latest.levelIn,
                output: latest.levelOut,
                bandsIn: live?.bandsIn ?? null,
                bandsOut: live?.bandsOut ?? null,
              }
        }
        revision={revision}
        size="face"
        testId={`${typeId}-picture`}
      />
      {/* ⛔⛔ **What the device is doing NOW, under what it does** — TASK-414's live pictures,
          which the plain panel drew and the look's still picture replaced, in the look's own
          pen: a dynamics device's reduction over the last seconds with its figure, a stereo
          device's goniometer and correlation. Each draws only what the engine measures as the
          device plays, and nothing at rest. */}
      {visual === 'gainReduction' && (
        <ReductionPicture
          live={live}
          family={family}
          reduced={reduced}
          testId={`${typeId}-reduction`}
        />
      )}
      {visual === 'stereoField' && (
        <FieldPicture live={live} family={family} reduced={reduced} testId={`${typeId}-field`} />
      )}
    </>
  );
}
