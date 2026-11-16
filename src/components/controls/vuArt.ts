/**
 * ⛔⛔ **THE VU METER'S ART, AS THE PAGE READS IT** — TASK-865.
 *
 * The Freally playbook renders the meter once, in Blender (`blender/vu_meter.py`
 * → `public/ui/meters/`, held byte for byte by `sync-meter-art.mjs --check`):
 * four layers and `meters.json`, the anchors. This is that table and the
 * arithmetic that places the layers and turns the needle — beside `VuMeter.tsx`,
 * as `hardware/art.ts` is beside the hardware it places.
 *
 * ⛔ **Where the needle points is the art's own law.** The scale was printed by
 * `angle = zeroDeg + degPerUnit × amplitude`, where the amplitude is the level
 * against 0 VU (0 VU is 1, −20 VU is 0.1, no signal is 0). The same two numbers,
 * read from the same file, turn the needle, so it lands on the mark it means.
 *
 * ⚠ **One meter in both themes**, like the knob: real hardware on either panel.
 * So there is no dark and light variant, and no theme token.
 */

import meters from '../../../public/ui/meters/meters.json';

/** The art's anchors: sizes in the face's own pixels, the pivot, and the angle law. */
export const VU = meters.vu;

/** ⛔ The far stop, as an amplitude: where the art's last degree puts it. */
export const VU_PEG = (VU.pegDeg - VU.zeroDeg) / VU.degPerUnit;

/** Where a needle at `at` (amplitude against 0 VU) points, in degrees clockwise from straight up. */
export function vuAngle(at: number): number {
  return Math.min(VU.pegDeg, VU.zeroDeg + VU.degPerUnit * Math.max(0, at));
}

/** A layer of the set, as the page asks for it. */
export const vuLayer = (file: string): string => `/ui/meters/${file}`;

/** A length along the face's width or height, as a share of it: the layers scale with the meter. */
const share = (pixels: number, of: number): string => `${((pixels / of) * 100).toFixed(4)}%`;

/** A strip centred on the pivot (moved by `dx`, `dy`), placed in the face's own frame. */
function placed(layer: { w: number; h: number }, dx = 0, dy = 0) {
  return {
    left: share(VU.pivot.x - layer.w / 2 + dx, VU.face.w),
    top: share(VU.pivot.y - layer.h / 2 + dy, VU.face.h),
    width: share(layer.w, VU.face.w),
    height: share(layer.h, VU.face.h),
  } as const;
}

/** Where the needle's strip sits: its centre on the pivot, so it turns about its own centre. */
export const VU_NEEDLE = placed(VU.needle);

/** ⚠ And its shadow's, where the studio's key throws it: down and to the right. */
export const VU_SHADOW = placed(VU.shadow, VU.shadow.dx, VU.shadow.dy);

/** The face's own shape, for the element that holds the layers. */
export const VU_SHAPE = `${VU.face.w} / ${VU.face.h}`;
