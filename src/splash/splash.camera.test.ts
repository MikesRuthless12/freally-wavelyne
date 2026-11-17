/**
 * ⛔⛔ **THE ICON STAYS THE SAME SIZE: NO CLOSE-UP** (the owner, 2026-11-17, having watched the
 * intro on the release app: *"i do not want a closeup, only for the icon to stay the same size"*;
 * *"do not do a closeup"*). The scene's camera stands still from the first frame to the last:
 * the icon the same size, in the same place, never tilted. Only what is in it moves.
 */

import { describe, expect, it } from 'vitest';

import music from '../intro-kit/scene-wavelyne/music.json';
import { wavelyneScene, type IntroMusic } from '../intro-kit/scene-wavelyne/scene.js';

const scene = wavelyneScene(music as IntroMusic, { canvas: 560 });

describe('the intro’s camera', () => {
  it('⛔⛔ keeps the icon the same size, in the same place, every frame', () => {
    for (let ms = 0; ms <= scene.duration; ms += 25) {
      const { camera } = scene.frame(ms);
      expect(camera.scale, `${ms} ms`).toBe(1);
      expect(camera.focus, `${ms} ms`).toEqual([0.5, 0.5]);
      expect(camera.tilt ?? 0, `${ms} ms`).toBe(0);
      expect(camera.shift ?? [0, 0], `${ms} ms`).toEqual([0, 0]);
      expect(camera.edge ?? 0, `${ms} ms`).toBe(0);
    }
  });

  it('still plays inside it: the hands and the keys move to the music', () => {
    const rest = JSON.stringify(scene.frame(0).face);
    const moving = scene.pianoStarts.some(
      (start) => JSON.stringify(scene.frame(start + 60).face) !== rest,
    );
    expect(moving).toBe(true);
  });
});
