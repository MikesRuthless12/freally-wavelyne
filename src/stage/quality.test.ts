import type * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import { modelBytes, parseHands, withoutImages } from '../score/test/models';
import { parsePiano, type PianoId } from './pianos/load';
import {
  AUTO_SLOW_FPS,
  AutoProbe,
  PROBE_MS,
  QUALITY,
  SCENE_BUDGET,
  SETTLE_FRAMES,
  SlowWatch,
} from './quality';
import { sheetGeometry } from './sheets/paper';

/** Feed the probe frames of `ms` for one probe's length (after its settling frames). */
function run(probe: AutoProbe, ms: number) {
  for (let i = 0; i < SETTLE_FRAMES; i++) probe.frame(1000);
  for (let at = 0; at < PROBE_MS; at += ms) probe.frame(ms);
}

describe('the quality presets (FR-013)', () => {
  it('step down from High to Low as the PRD lists them', () => {
    expect(QUALITY.high).toMatchObject({
      samples: 4,
      fxaa: false,
      shadowMapSize: 2048,
      clearcoat: true,
    });
    expect(QUALITY.medium).toMatchObject({
      samples: 2,
      fxaa: false,
      shadowMapSize: 1024,
      clearcoat: true,
    });
    expect(QUALITY.low).toMatchObject({
      samples: 0,
      fxaa: true,
      shadowMapSize: 512,
      clearcoat: false,
    });
    expect([QUALITY.high.sheetPx, QUALITY.medium.sheetPx, QUALITY.low.sheetPx]).toEqual([
      2048, 1536, 1024,
    ]);
  });

  it('never draw a display past what it shows: the pixel ratio is a ceiling', () => {
    expect(QUALITY.high.pixelRatio(3)).toBe(2);
    expect(QUALITY.high.pixelRatio(1)).toBe(1);
    expect(QUALITY.medium.pixelRatio(2)).toBe(1.5);
    expect(QUALITY.medium.pixelRatio(1)).toBe(1);
    expect(QUALITY.low.pixelRatio(2)).toBe(1);
  });
});

describe('Auto', () => {
  it('keeps High on a GPU that holds the frame rate (the RTX: 4.2 ms)', () => {
    const probe = new AutoProbe();
    run(probe, 4.2);
    expect(probe.done).toBe(true);
    expect(probe.quality).toBe('high');
  });

  it('keeps High on the integrated GPU measured in FL Studio and Ableton (12.4 ms)', () => {
    const probe = new AutoProbe();
    run(probe, 12.4);
    expect(1000 / 12.4).toBeGreaterThan(AUTO_SLOW_FPS);
    expect(probe.quality).toBe('high');
  });

  it('steps down while a preset is too slow, and ends at Low whatever Low measures', () => {
    const probe = new AutoProbe();
    run(probe, 25);
    expect(probe.done).toBe(false);
    expect(probe.quality).toBe('medium');
    run(probe, 16);
    expect(probe.done).toBe(true);
    expect(probe.quality).toBe('medium');

    const slow = new AutoProbe();
    run(slow, 1000 / 20);
    run(slow, 1000 / 30);
    expect(slow.quality).toBe('low');
    run(slow, 1000);
    expect(slow.done).toBe(true);
    expect(slow.quality).toBe('low');
  });

  it('does not count the frames right after a switch (shaders compile then)', () => {
    const probe = new AutoProbe();
    for (let i = 0; i < SETTLE_FRAMES; i++) probe.frame(500);
    for (let at = 0; at < PROBE_MS; at += 10) probe.frame(10);
    expect(probe.quality).toBe('high');
    expect(probe.done).toBe(true);
  });

  it('measures again from the top when a new piano stands', () => {
    const probe = new AutoProbe();
    run(probe, 25);
    run(probe, 25);
    expect(probe.quality).toBe('low');
    probe.restart();
    expect(probe.quality).toBe('high');
    expect(probe.done).toBe(false);
  });
});

describe('Auto once it has chosen (PRD § 12 Stage)', () => {
  it('steps down after five seconds of frames below 45 fps, never on a moment’s stutter', () => {
    const watch = new SlowWatch();
    // A stutter: a second of slow frames among fast ones.
    for (let ms = 0; ms < 4000; ms += 16) expect(watch.frame(16)).toBe(false);
    for (let ms = 0; ms < 1000; ms += 30) expect(watch.frame(30)).toBe(false);
    for (let ms = 0; ms < 4000; ms += 16) expect(watch.frame(16)).toBe(false);
    // Five seconds at 33 fps.
    let slow = false;
    for (let ms = 0; ms < 5100 && !slow; ms += 30) slow = watch.frame(30);
    expect(slow).toBe(true);
    // Measured afresh after a step: not again at once.
    expect(watch.frame(30)).toBe(false);
  });

  it('takes a stall — the machine asleep, a hidden window — for no frame at all', () => {
    const watch = new SlowWatch();
    for (let ms = 0; ms < 2000; ms += 16) expect(watch.frame(16)).toBe(false);
    expect(watch.frame(6000), 'six seconds asleep, then a frame').toBe(false);
    for (let ms = 0; ms < 6000; ms += 16) expect(watch.frame(16)).toBe(false);
  });

  it('measures a settled view again from where it is, never up', () => {
    const probe = new AutoProbe();
    probe.recheck('medium');
    expect(probe.done).toBe(false);
    expect(probe.quality).toBe('medium');
    for (let ms = 0; ms < PROBE_MS + 200; ms += 10) probe.frame(10);
    expect(probe.done).toBe(true);
    expect(probe.quality).toBe('medium');
  });
});

describe('the scene’s budget (PRD § 7)', () => {
  it.each(['grand', 'acoustic', 'upright', 'honkytonk'] as PianoId[])(
    'holds the %s, the hands and five sheets well inside 1.5 M triangles',
    async (id) => {
      const triangles = (root: THREE.Object3D) => {
        let n = 0;
        root.traverse((o) => {
          const mesh = o as THREE.Mesh;
          if (!mesh.isMesh) return;
          const g = mesh.geometry;
          n += (g.index ? g.index.count : g.getAttribute('position').count) / 3;
        });
        return n;
      };
      const piano = await parsePiano(id, withoutImages(modelBytes(id)));
      const hands = await parseHands();
      const sheet = sheetGeometry();
      const sheets = (5 * (sheet.index ? sheet.index.count : 0)) / 3;
      expect(triangles(piano.root) + triangles(hands.root) + sheets).toBeLessThan(
        SCENE_BUDGET.triangles,
      );
    },
  );
});
