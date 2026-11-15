/** ⛔ Every recipe, family by family, in the order the library lists them. */

import { basses } from './bass.mjs';
import { drums } from './drums.mjs';
import { effects } from './fx.mjs';
import { keys } from './keys.mjs';
import { leads } from './lead.mjs';
import { mallets } from './mallet.mjs';
import { orchestral } from './orchestral.mjs';
import { pads } from './pad.mjs';
import { plucked } from './plucked.mjs';
import { rhythmic } from './rhythmic.mjs';
import { shelf } from './shelf.mjs';
import { spectrals } from './spectral.mjs';
import { vocals } from './vocal.mjs';

export function allPresets() {
  return [
    ...basses(),
    ...leads(),
    ...pads(),
    ...keys(),
    ...plucked(),
    ...mallets(),
    ...orchestral(),
    ...vocals(),
    ...drums(),
    ...rhythmic(),
    ...effects(),
    ...spectrals(),
    ...shelf(),
  ];
}
