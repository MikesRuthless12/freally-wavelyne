/**
 * ⛔⛔ **A FINGER'S SOLVE ALLOCATES NOTHING — EVEN WHERE THREE'S NUMBERS ARE BOXED** (PRD § 7's
 * frame budget, TASK-384).
 *
 * ▶ Measured in the 0.9.0 release window (WebView2, the probe's eight-track song, the grand
 * followed, 2026-10-31): the page allocated about 2 MB a frame, nearly all of it in the IK's
 * `padAt` and three's `Matrix4.multiplyMatrices` under it, and the young generation was swept
 * about 12 times a second. Every number written into a three matrix there was a new heap
 * object: the matrices' elements had gone to V8's generic, boxed kind. Node keeps them unboxed,
 * so this test boxes them first, the way the page had them — a `Matrix4` made generic before
 * `ik.ts` is evaluated, so the matrices it makes are generic from birth — and then counts what
 * the solves allocate.
 *
 * ⚠ In a file of its own: what it does to three's matrices lasts as long as the module does.
 */

import { getHeapStatistics } from 'node:v8';

import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';

import { parseHands } from '../../score/test/models';
import { FINGERS, type Finger, type HandRig } from './rig';

/** V8's count of every byte allocated so far (Node's own types do not name it yet). */
const allocated = () =>
  (getHeapStatistics() as ReturnType<typeof getHeapStatistics> & { total_allocated_bytes: number })
    .total_allocated_bytes;

describe('the IK under boxed matrices', () => {
  // ⚠ `total_allocated_bytes` is newer Node's (the M3 closeout's `ci:linux`
  // ran an older one and read NaN): where the counter isn't there, nothing
  // can be measured, and the test says so rather than failing on NaN.
  it.skipIf(typeof allocated() !== 'number')('solves a finger without allocating', async () => {
    // Three's matrices made generic, as the page had them: every new one boxes its numbers.
    const generic = new THREE.Matrix4();
    (generic.elements as unknown[])[0] = 'boxed';
    vi.resetModules();
    const { FINGER_LIMITS, THUMB_LIMITS, bendOf, padOf, solveChain } = await import('./ik');
    const hands = await parseHands();
    const chainOf = (rig: HandRig, finger: Finger) => {
      const f = rig.fingers[finger];
      return {
        positions: [f.bones[0].position, f.bones[1].position, f.bones[2].position] as [
          THREE.Vector3,
          THREE.Vector3,
          THREE.Vector3,
        ],
        rest: f.rest,
        pad: f.pad,
        restBend: [bendOf(f.rest[1]), bendOf(f.rest[2])] as [number, number],
        limits: finger === 'thumb' ? THUMB_LIMITS : FINGER_LIMITS,
      };
    };
    const chains = [hands.right, hands.left].flatMap((rig) =>
      FINGERS.map((finger) => chainOf(rig, finger)),
    );
    // Each chain's targets: its pad at a few bends, so every solve works for its answer.
    const targets = chains.map((chain) =>
      [0.2, 0.5, 0.8].map((at) =>
        padOf(chain, {
          abduction: (at - 0.5) * chain.limits.abduction,
          base: chain.limits.base.min + at * (chain.limits.base.max - chain.limits.base.min),
          middle:
            chain.limits.middle.min + at * (chain.limits.middle.max - chain.limits.middle.min),
        }),
      ),
    );
    const angles = { abduction: 0, base: 0, middle: 0 };
    let missed = 0;
    const solveAll = () => {
      for (let c = 0; c < chains.length; c++) {
        const each = targets[c]!;
        for (let t = 0; t < each.length; t++) missed += solveChain(chains[c]!, each[t]!, angles);
      }
    };
    // Warm, so what is counted is the solves and not their first compiling.
    for (let i = 0; i < 300; i++) solveAll();
    const solves = 300 * chains.length * 3;
    const from = allocated();
    for (let i = 0; i < 300; i++) solveAll();
    const perSolve = (allocated() - from) / solves;
    expect(missed).toBeLessThan(Infinity);
    // ⚠ Not zero: the miss a solve answers is a number of its own, and the runner allocates
    // around the loop. Boxed, a solve was about 20 kB; one boxed number in each working-out of
    // the chain would be about 800 B.
    expect(perSolve).toBeLessThan(512);
  });
});
