/**
 * ⛔ The other strings on their real models and the real hands (Phase M14.2, TASK-954, TASK-955,
 * TASK-957): the left hand goes to each note's stops, each stopping finger's pad on its string;
 * the right hand's fingers on the strings they pluck; the bow drawn evenly through a note, the bow
 * hand going with it; the harp's two hands either side of its strings.
 */
import * as THREE from 'three';
import { beforeAll, describe, expect, it, vi } from 'vitest';

import type { HandPlan, TouchEvent } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import { parseHands } from '../../score/test/models';
import { driver, type HandDriver } from '../hands/pose';
import type { Finger } from '../hands/rig';
import type * as PianoLoadModule from '../pianos/load';
import { TouchLayer } from './layer';

vi.mock('../pianos/load', async (importOriginal) => {
  const actual = await importOriginal<typeof PianoLoadModule>();
  const { modelBytes, withoutImages } = await import('../../score/test/glb');
  const { GLTFLoader } = await import('three/addons/loaders/GLTFLoader.js');
  const parse = async (id: string) =>
    (await new GLTFLoader().parseAsync(withoutImages(modelBytes(id)), '')).scene;
  return { ...actual, original: parse, stageCopy: parse };
});

let drivers: { right: HandDriver; left: HandDriver };
beforeAll(async () => {
  const hands = await parseHands();
  drivers = { right: driver(hands.right), left: driver(hands.left) };
});

const BPM = 120;
const MS = msPerTick(BPM);
const FINGER: Record<number, Finger> = {
  1: 'thumb',
  2: 'index',
  3: 'middle',
  4: 'ring',
  5: 'little',
};

type Row = readonly [number, string, 'left' | 'right', number];

function touch([tick, part, hand, finger]: Row, len = 480): TouchEvent {
  return {
    noteId: tick + finger,
    startTick: tick,
    lenTicks: len,
    pitch: 60,
    vel: 100,
    hand,
    finger,
    part,
    action: 'press',
    at: 0,
  };
}

const plan = (touches: TouchEvent[]) => ({ touches }) as unknown as HandPlan;

function padOf(side: 'left' | 'right', finger: Finger): THREE.Vector3 {
  const chain = drivers[side].rig.fingers[finger];
  chain.bones[2].updateWorldMatrix(true, false);
  return chain.pad.clone().applyMatrix4(chain.bones[2].matrixWorld);
}

describe('⛔ the other strings (TASK-954, TASK-955, TASK-957)', () => {
  it.each([
    [
      'ukulele',
      [
        [0, 'wkey_f1_02', 'left', 2],
        [0, 'wkey_f2_03', 'left', 3],
        [0, 'wkey_p1', 'right', 1],
        [0, 'wkey_p2', 'right', 2],
        [960, 'wkey_f3_05', 'left', 4],
        [960, 'wkey_p3', 'right', 3],
      ],
    ],
    [
      'mandolin',
      [
        [0, 'wkey_f2_02', 'left', 2],
        [0, 'wkey_p2', 'right', 2],
        [960, 'wkey_f3_07', 'left', 3],
        [960, 'wkey_p3', 'right', 2],
      ],
    ],
    [
      'banjo',
      [
        [0, 'wkey_f3_02', 'left', 2],
        [0, 'wkey_p3', 'right', 2],
      ],
    ],
    [
      'dulcimer',
      [
        [0, 'wkey_f2_03', 'left', 2],
        [0, 'wkey_p2', 'right', 2],
      ],
    ],
    [
      'sitar',
      [
        [0, 'wkey_f1_05', 'left', 2],
        [0, 'wkey_p1', 'right', 2],
      ],
    ],
    [
      'harp',
      [
        [0, 'wkey_s048', 'left', 1],
        [0, 'wkey_s043', 'left', 2],
        [0, 'wkey_s072', 'right', 1],
        [0, 'wkey_s067', 'right', 2],
        [960, 'wkey_s084', 'right', 1],
      ],
    ],
    [
      'koto',
      [
        [0, 'wkey_s067', 'right', 1],
        [0, 'wkey_s062', 'right', 2],
      ],
    ],
  ] as const)(
    'on the real %s: each hand goes to what it plays, each finger’s pad on its string',
    async (id, rows) => {
      const layer = new TouchLayer();
      const model = await layer.load(id);
      layer.setSong(plan(rows.map((r) => touch(r))), BPM);
      for (const at of [0, 960]) {
        layer.update(at * MS + 60);
        layer.poseHands(drivers);
        model.root.updateMatrixWorld(true);
        for (const [tick, part, hand, finger] of rows) {
          if (tick !== at) continue;
          const spot = model.held!.presses.get(part)!.contact.getWorldPosition(new THREE.Vector3());
          expect(padOf(hand, FINGER[finger]!).distanceTo(spot), `${hand} on ${part}`).toBeLessThan(
            0.012,
          );
        }
      }
    },
  );

  it.each(['violin', 'viola', 'cello', 'doublebass', 'erhu'] as const)(
    'on the real %s: a stopped note, the bow drawn through it, the bow hand with it',
    async (id) => {
      const layer = new TouchLayer();
      const model = await layer.load(id);
      const bow = (tick: number, at: number): TouchEvent => ({
        ...touch([tick, 'slide', 'right', 0]),
        action: 'bow',
        at,
      });
      layer.setSong(
        plan([touch([0, 'wkey_f1_03', 'left', 2], 960), bow(0, 0.08), bow(959, 0.92)]),
        BPM,
      );
      const slide = model.held!.slide!.node;
      layer.update(0);
      const start = slide.position.clone();
      layer.update(480 * MS);
      const mid = slide.position.clone();
      layer.update(959 * MS);
      const end = slide.position.clone();
      // Evenly: halfway through the note, halfway along its stroke.
      expect(mid.distanceTo(start)).toBeCloseTo(end.distanceTo(mid), 2);
      expect(end.distanceTo(start)).toBeGreaterThan(0.3);
      layer.update(200);
      layer.poseHands(drivers);
      model.root.updateMatrixWorld(true);
      const stop = model
        .held!.presses.get('wkey_f1_03')!
        .contact.getWorldPosition(new THREE.Vector3());
      expect(padOf('left', 'index').distanceTo(stop), 'left index on its stop').toBeLessThan(0.012);
      // The bow hand's fingers on their rests on the stick, wherever the bow is.
      for (const finger of ['index', 'middle', 'ring'] as const) {
        const rest = model
          .held!.rests.get(`right_${finger}`)!
          .getWorldPosition(new THREE.Vector3());
        expect(padOf('right', finger).distanceTo(rest), `right ${finger} on the bow`).toBeLessThan(
          0.02,
        );
      }
    },
  );
});
