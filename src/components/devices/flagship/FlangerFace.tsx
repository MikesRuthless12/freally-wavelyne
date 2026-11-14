/**
 * ⛔⛔ **WAVELYNE FLANGER'S FACE** — TASK-654 (the through-zero, barber-pole and random-walk modes
 * of TASK-644). An original layout in THE LAYOUT PASS's look: its nine modes, the barber pole's
 * direction and through-zero at the head; delay, depth, feedback, rate and mix large; then the
 * sweep, the tone and the random walk's seed (typed, as a seed is), each lit where the Mode uses
 * it.
 *
 * ⛔ **Measured, live**: the panel above draws the level the flanger puts out, block by block. It
 * hands no readings of its own, so this face draws none.
 */

import type { PanelParam } from '../../../bindings/PanelParam';

import { ControlFace, type FaceLayout } from './ControlFace';

/** The Mode selector's positions of the two random walks through zero. */
const RANDOM_ZERO = 6;
const RANDOM_ZERO_INVERTED = 7;

/** ⛔ Every control of Wavelyne Flanger, once. */
export const FLANGER_LAYOUT: FaceLayout = {
  head: ['mode', 'direction', 'through_zero'],
  main: ['delay', 'depth', 'feedback', 'rate', 'mix'],
  sections: [
    { key: 'sweep', ids: ['sync', 'manual', 'stereo_offset', 'envelope'] },
    { key: 'tone', ids: ['low_cut', 'pre_delay'] },
    {
      key: 'randomWalk',
      ids: ['seed'],
      inUse: (value) => {
        const mode = value('mode');
        return mode === RANDOM_ZERO || mode === RANDOM_ZERO_INVERTED;
      },
    },
  ],
};

interface Props {
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
}

export function FlangerFace({ params, onParam }: Props) {
  return (
    <ControlFace
      type="flanger"
      params={params}
      onParam={onParam}
      layout={FLANGER_LAYOUT}
      options={{ glyphs: { through_zero: 'mirror' }, typed: new Set(['seed']) }}
    />
  );
}
