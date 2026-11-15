/**
 * ⛔ **Wavelyne Saturator's own data, written as the device reads it** (`OSAT`, version 1:
 * `devices/character/saturator.rs`, `encode_state` / `decode_state`): the four LFOs' sixteen drawn
 * steps (a value in −1 … 1 and a random flag each) and the convolution stage's four corners (an
 * index into the impulses made in code, `crate::convolve::GENERATED`, or none).
 *
 * A preset carries it only where a control cannot hold what it does: a drawn step shape, or an
 * impulse in a corner. ⛔ Anything `decode_state` would refuse is refused here first.
 */

import { Buffer } from 'node:buffer';

/** The block's leading bytes and its version. */
const MAGIC = 'OSAT';
const VERSION = 1;
/** Four LFOs of sixteen steps. */
const LFOS = 4;
const STEPS = 16;
/** A corner with no impulse. */
export const NONE = 255;

/** ⛔ **The impulses made in code**, by name, at their index (`crate::convolve::GENERATED`). */
export const IMPULSE = {
  smallRoom: 0,
  largeRoom: 1,
  concertHall: 2,
  cavern: 3,
  brightPlate: 4,
  coiledSpring: 5,
  swell: 6,
  gatedBurst: 7,
  speakerBox: 8,
  metalPipe: 9,
  echoTaps: 10,
};
const IMPULSES = Object.keys(IMPULSE).length;

/** The steps an LFO starts with: a sine in sixteen (`modulation::default_steps`). */
export const SINE = Array.from({ length: STEPS }, (_, i) => Math.sin((2 * Math.PI * i) / STEPS));

/**
 * ⛔ **The block's bytes, as base64**: `lfos` (up to four arrays of sixteen values, each a number
 * or `'r'` for a random step; a missing LFO keeps the sine) and `corners` (up to four impulse
 * indices; a missing corner is none).
 */
export function saturatorState({ lfos = [], corners = [] } = {}) {
  if (lfos.length > LFOS) throw new Error(`${lfos.length} LFOs: the device has ${LFOS}`);
  if (corners.length > 4) throw new Error(`${corners.length} corners: the stage has four`);
  const bytes = Buffer.alloc(4 + 1 + LFOS * STEPS * 5 + 4);
  bytes.write(MAGIC, 0, 'latin1');
  bytes[4] = VERSION;
  let at = 5;
  for (let l = 0; l < LFOS; l += 1) {
    const steps = lfos[l] ?? SINE;
    if (steps.length !== STEPS)
      throw new Error(`LFO ${l + 1}: ${steps.length} steps, not ${STEPS}`);
    for (const step of steps) {
      const random = step === 'r';
      const value = random ? 0 : step;
      if (!Number.isFinite(value) || value < -1 || value > 1)
        throw new Error(`LFO ${l + 1}: a step of ${step} is outside −1 … 1`);
      bytes.writeFloatLE(value, at);
      bytes[at + 4] = random ? 1 : 0;
      at += 5;
    }
  }
  for (let c = 0; c < 4; c += 1) {
    const corner = corners[c] ?? NONE;
    if (corner !== NONE && !(Number.isInteger(corner) && corner >= 0 && corner < IMPULSES))
      throw new Error(`corner ${c + 1}: no impulse ${corner}`);
    bytes[at + c] = corner;
  }
  return bytes.toString('base64');
}
