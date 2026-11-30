/**
 * ⛔⛔ **THE HANDS PLAY THE KEYS, AND ONLY THE KEYS MOVE** (the owner, 2026-11-22, having watched
 * the intro: *"the thumbs play in front of the piano keys and the piano keys go down along with the
 * black piece of the piano in front of it, can you fix it, please!!!! it needs to actually only
 * play the piano, you can move the hands a little if you need to, just do not try to only make the
 * thumbs longer or anything like that"*).
 *
 * In the icon's own pose the right thumb hangs over the black rail below the keys and the left
 * thumb rests on the keys' front edge, so a thumb's strike landed in front of the keys; and a key's
 * dip ran down over the rail. Now each hand rises onto the keys while it plays (the whole hand,
 * never a longer thumb) and is back in the icon's pose at the first frame and the last, and a
 * key's dip stops at the keys' front edge.
 */

import { describe, expect, it } from 'vitest';

import music from '../intro-kit/scene-wavelyne/music.json';
import {
  KEY_FRONT,
  LIFTS,
  wavelyneScene,
  SHADER,
  TIPS,
  type IntroMusic,
} from '../intro-kit/scene-wavelyne/scene.js';

const scene = wavelyneScene(music as IntroMusic, { canvas: 560 });

/** How far a finger's strike carries its tip toward the viewer, source px (the shader's push). */
const STRIKE = 13;

type Face = { uFinger: number[][]; uHand: number[][] };
const faceAt = (ms: number) => scene.frame(ms).face as unknown as Face;

describe('the intro’s hands', () => {
  it('⛔ are the icon’s own pose at the first frame and the last', () => {
    for (const ms of [0, scene.duration]) {
      const face = faceAt(ms);
      expect(face.uHand, `${ms} ms`).toEqual([
        [0, 0],
        [0, 0],
      ]);
      face.uFinger.forEach((finger, i) => {
        expect([finger[0], finger[1]], `${ms} ms, finger ${i}`).toEqual(TIPS[i]);
      });
    }
  });

  it('⛔⛔ every thumb strikes a key, never the rail in front of the keys', () => {
    let strikes = 0;
    for (let ms = 0; ms <= scene.duration; ms += 5) {
      const face = faceAt(ms);
      for (const thumb of [0, 5]) {
        const [, y, press] = face.uFinger[thumb] as [number, number, number, number];
        if (press < 0.5) continue;
        strikes += 1;
        expect(y + STRIKE * press, `${ms} ms, thumb ${thumb}`).toBeLessThan(KEY_FRONT - 4);
      }
    }
    expect(strikes, 'the thumbs struck at all').toBeGreaterThan(20);
  });

  it('⛔ moves a whole hand, never one finger alone: every tip of a hand by the same lift', () => {
    for (let ms = 0; ms <= scene.duration; ms += 50) {
      const face = faceAt(ms);
      face.uFinger.forEach((finger, i) => {
        const hand = i < 5 ? 0 : 1;
        const tip = TIPS[i] as readonly [number, number];
        expect((finger[0] ?? Number.NaN) - tip[0], `${ms} ms, finger ${i}`).toBeCloseTo(
          face.uHand[hand]?.[0] ?? 0,
          6,
        );
        expect((finger[1] ?? Number.NaN) - tip[1], `${ms} ms, finger ${i}`).toBeCloseTo(
          face.uHand[hand]?.[1] ?? 0,
          6,
        );
      });
    }
    // ⚠ A little: the lift is the least that puts the thumbs on the keys.
    for (const [x, y] of LIFTS) expect(Math.hypot(x, y)).toBeLessThanOrEqual(45);
  });

  it('⛔ a key’s dip and its light stop at the keys’ front edge: the rail below never moves', () => {
    expect(SHADER).not.toMatch(/1030\.0/);
    expect(SHADER).toMatch(/KEY_FRONT/);
  });
});
