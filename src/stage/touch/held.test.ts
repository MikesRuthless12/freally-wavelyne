/**
 * ⛔ A held instrument and its hands (Phase M14.2, TASK-959): a valve goes down for its note and
 * comes back; the trombone's slide is at each note's position, gliding as the one before ends;
 * on the real trumpet in the real hands, the pressing fingers' pads are on their buttons.
 */
import * as THREE from 'three';
import { beforeAll, describe, expect, it, vi } from 'vitest';

import type { HandPlan, TouchEvent } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import { parseHands } from '../../score/test/models';
import { driver, type HandDriver } from '../hands/pose';
import type { Finger } from '../hands/rig';
import type * as PianoLoadModule from '../pianos/load';
import { KEY_TRAVEL, PRESS, SLIDE_TRAVEL, heldSong, pressAt, slideAt } from './held';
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

function press(
  tick: number,
  len: number,
  valve: number,
  hand: 'left' | 'right' = 'right',
): TouchEvent {
  return {
    noteId: tick,
    startTick: tick,
    lenTicks: len,
    pitch: 60,
    vel: 100,
    hand,
    finger: valve + 1,
    part: `valve_${valve}`,
    action: 'press',
    at: 0,
  };
}

function slide(tick: number, len: number, at: number): TouchEvent {
  return { ...press(tick, len, 1), part: 'slide', action: 'slide', finger: 0, at };
}

const plan = (touches: TouchEvent[]) => ({ touches }) as unknown as HandPlan;

describe('⛔ a held instrument (TASK-959)', () => {
  it('presses a valve for its note, from just before it, and lets it come back', () => {
    const song = heldSong([press(480, 480, 1)], BPM);
    const on = 480 * MS;
    expect(pressAt(song, 'valve_1', on - PRESS.attackMs - 1)).toBe(0);
    expect(pressAt(song, 'valve_1', on)).toBe(1);
    expect(pressAt(song, 'valve_1', on + 100)).toBe(1);
    expect(pressAt(song, 'valve_1', 960 * MS + PRESS.releaseMs + 1)).toBe(0);
    expect(pressAt(song, 'valve_2', on)).toBe(0);
  });

  it('holds the slide at each note’s position, gliding as the one before ends', () => {
    const song = heldSong([slide(0, 480, 0), slide(480, 480, 0.5)], BPM);
    expect(slideAt(song, 100)).toBe(0);
    expect(slideAt(song, 480 * MS)).toBe(0.5);
    const mid = slideAt(song, 480 * MS - 45);
    expect(mid).toBeGreaterThan(0);
    expect(mid).toBeLessThan(0.5);
  });

  it.each(['trumpet', 'tuba', 'frenchhorn'] as const)(
    'on the real %s: the pressed valves down, their fingers’ pads on their buttons',
    async (id) => {
      const layer = new TouchLayer();
      const model = await layer.load(id);
      const side = id === 'frenchhorn' ? 'left' : 'right';
      // A note on the first and third valves.
      layer.setSong(plan([press(0, 960, 1, side), press(0, 960, 3, side)]), BPM);
      const up = model.held!.presses.get('valve_2')!.node.position.y;
      layer.update(200);
      layer.poseHands(drivers);
      model.root.updateMatrixWorld(true);
      const v1 = model.held!.presses.get('valve_1')!;
      expect(v1.base.y - v1.node.position.y).toBeCloseTo(PRESS.travel, 6);
      expect(model.held!.presses.get('valve_2')!.node.position.y).toBe(up);
      for (const [finger, valve] of [
        ['index', 1],
        ['ring', 3],
      ] as const) {
        const button = model
          .held!.presses.get(`valve_${valve}`)!
          .contact.getWorldPosition(new THREE.Vector3());
        const chain = drivers[side].rig.fingers[finger as Finger];
        chain.bones[2].updateWorldMatrix(true, false);
        const pad = chain.pad.clone().applyMatrix4(chain.bones[2].matrixWorld);
        expect(pad.distanceTo(button), `${finger} on valve ${valve}`).toBeLessThan(0.012);
      }
    },
  );

  // ⛔ TASK-958: six fingers down (a saxophone's low D, a recorder's E): each key closed onto the
  // body, each finger's pad on its key — both hands placed by their fingers' rests.
  it.each([
    'saxophone',
    'clarinet',
    'flute',
    'oboe',
    'englishhorn',
    'bassoon',
    'recorder',
    'piccolo',
    'whistle',
  ] as const)('on the real %s: six keys closed, each finger’s pad on its key', async (id) => {
    const layer = new TouchLayer();
    const model = await layer.load(id);
    const six = [
      ['l1', 'left', 'index'],
      ['l2', 'left', 'middle'],
      ['l3', 'left', 'ring'],
      ['r1', 'right', 'index'],
      ['r2', 'right', 'middle'],
      ['r3', 'right', 'ring'],
    ] as const;
    const number = { index: 2, middle: 3, ring: 4 } as const;
    layer.setSong(
      plan(
        six.map(([key, hand, finger]) => ({
          ...press(0, 960, 1, hand),
          finger: number[finger],
          part: `wkey_${key}`,
        })),
      ),
      BPM,
    );
    layer.update(200);
    layer.poseHands(drivers);
    model.root.updateMatrixWorld(true);
    for (const [key, hand, finger] of six) {
      const press = model.held!.presses.get(`wkey_${key}`)!;
      expect(press.node.position.distanceTo(press.base), `${key} closed`).toBeCloseTo(
        KEY_TRAVEL,
        6,
      );
      const spot = press.contact.getWorldPosition(new THREE.Vector3());
      const chain = drivers[hand].rig.fingers[finger as Finger];
      chain.bones[2].updateWorldMatrix(true, false);
      const pad = chain.pad.clone().applyMatrix4(chain.bones[2].matrixWorld);
      expect(pad.distanceTo(spot), `${hand} ${finger} on ${key}`).toBeLessThan(0.012);
    }
  });

  it.each([
    [
      'shakuhachi',
      [
        ['l1', 'left', 'index'],
        ['l3', 'left', 'ring'],
        ['r1', 'right', 'index'],
        ['r3', 'right', 'ring'],
      ],
    ],
    [
      'ocarina',
      [
        ['l1', 'left', 'index'],
        ['l3', 'left', 'ring'],
        ['r1', 'right', 'index'],
        ['r2', 'right', 'middle'],
      ],
    ],
  ] as const)(
    'on the real %s: its holes closed, each finger’s pad on its hole',
    async (id, holes) => {
      const layer = new TouchLayer();
      const model = await layer.load(id);
      const number = { index: 2, middle: 3, ring: 4 } as const;
      layer.setSong(
        plan(
          holes.map(([key, hand, finger]) => ({
            ...press(0, 960, 1, hand),
            finger: number[finger],
            part: `wkey_${key}`,
          })),
        ),
        BPM,
      );
      layer.update(200);
      layer.poseHands(drivers);
      model.root.updateMatrixWorld(true);
      for (const [key, hand, finger] of holes) {
        const spot = model
          .held!.presses.get(`wkey_${key}`)!
          .contact.getWorldPosition(new THREE.Vector3());
        const chain = drivers[hand].rig.fingers[finger as Finger];
        chain.bones[2].updateWorldMatrix(true, false);
        const pad = chain.pad.clone().applyMatrix4(chain.bones[2].matrixWorld);
        expect(pad.distanceTo(spot), `${hand} ${finger} on ${key}`).toBeLessThan(0.012);
      }
    },
  );

  it('on the real pan flute: the note’s pipe carried to the mouth, both hands with it', async () => {
    const layer = new TouchLayer();
    const model = await layer.load('panflute');
    const centre = (i: number) => {
      model.root.updateMatrixWorld(true);
      const pipe = model.root.getObjectByName(`pipe_${i}`)!;
      return new THREE.Box3().setFromObject(pipe).getCenter(new THREE.Vector3()).x;
    };
    const mouth = centre(0);
    const top = centre(19);
    // The top pipe's note: the slide all the way, the top pipe where the lowest was.
    layer.setSong(plan([slide(0, 960, 1)]), BPM);
    layer.update(200);
    expect(centre(19)).toBeCloseTo(mouth, 3);
    layer.poseHands(drivers);
    const out = drivers.left.rig.root.position.x;
    // Back to the lowest pipe: the left hand comes back the same way.
    layer.setSong(plan([slide(0, 960, 0)]), BPM);
    layer.update(200);
    layer.poseHands(drivers);
    expect(out - drivers.left.rig.root.position.x).toBeCloseTo(mouth - top, 3);
  });

  it('on the real trombone: the slide out to the note’s position, the right hand with it', async () => {
    const layer = new TouchLayer();
    const model = await layer.load('trombone');
    const node = model.held!.slide!.node;
    const base = node.position.clone();
    layer.setSong(plan([slide(0, 960, 0.5)]), BPM);
    layer.update(200);
    expect(base.z - node.position.z).toBeCloseTo(SLIDE_TRAVEL * 0.5, 6);
    layer.poseHands(drivers);
    const out = drivers.right.rig.root.position.clone();
    // Back at first position, the hand comes back with the slide.
    layer.setSong(plan([slide(0, 960, 0)]), BPM);
    layer.update(200);
    layer.poseHands(drivers);
    const home = drivers.right.rig.root.position.clone();
    expect(home.z - out.z).toBeCloseTo(SLIDE_TRAVEL * 0.5, 6);
  });
});
