/**
 * ⛔ Every touched instrument in its views, with its hands (Phase M14.2, TASK-950; the owner,
 * 2026-11-18: *"ensure that all the instruments look right with their views and where the hands
 * are"*): on each real model, a note played by the real hands, and the front, top and side shots
 * each frame the whole instrument and both hands' wrists and fingertips.
 */
import * as THREE from 'three';
import { beforeAll, describe, expect, it, vi } from 'vitest';

import type { HandPlan, TouchEvent } from '../../bindings/score';
import { parseHands } from '../../score/test/models';
import { touchShotPose } from '../camera/shots';
import { driver, type HandDriver } from '../hands/pose';
import { FINGERS } from '../hands/rig';
import type * as PianoLoadModule from '../pianos/load';
import { TOUCH_MODELS, type TouchModelId } from './ids';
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

const ASPECT = 16 / 9;

/** A note the instrument plays: its first key or string, struck part, or its slide halfway. */
function noteFor(layer: TouchLayer): TouchEvent[] {
  const model = layer.current!;
  const touch = (
    part: string,
    hand: 'left' | 'right',
    finger: number,
    action: string,
    at = 0,
  ): TouchEvent => ({
    noteId: 1,
    startTick: 0,
    lenTicks: 960,
    pitch: 60,
    vel: 100,
    hand,
    finger,
    part,
    action,
    at,
  });
  if (model.held) {
    const presses = [...model.held.presses.keys()];
    const out: TouchEvent[] = [];
    const left = presses.find((p) => /^(wkey_(l|f|b|t)|valve_)/.test(p));
    const right = presses.find((p) => /^wkey_(r|p|s|k)/.test(p));
    if (left) out.push(touch(left, 'left', 2, 'press'));
    if (right) out.push(touch(right, 'right', 2, 'press'));
    if (model.held.slide) out.push(touch('slide', 'right', 0, 'slide', 0.5));
    return out;
  }
  const parts = [...model.contacts.keys()].sort();
  return [
    touch(parts[0]!, 'left', 1, 'strike'),
    touch(parts[parts.length - 1]!, 'right', 1, 'strike'),
  ];
}

/** Whether `point` is in `pose`'s frame (normalised device coordinates within ±1). */
function inFrame(pose: ReturnType<typeof touchShotPose>, point: THREE.Vector3): boolean {
  const camera = new THREE.PerspectiveCamera(pose.fov, ASPECT, 0.01, 50);
  camera.position.copy(pose.position);
  camera.up.copy(pose.up);
  camera.lookAt(pose.target);
  camera.updateMatrixWorld();
  const at = point.clone().project(camera);
  return at.z < 1 && Math.abs(at.x) <= 1 && Math.abs(at.y) <= 1;
}

describe('⛔ every touched instrument in its views, with its hands (TASK-950)', () => {
  it.each([...TOUCH_MODELS] as TouchModelId[])(
    '%s: the front, top and side shots frame it and both hands',
    async (id) => {
      const layer = new TouchLayer();
      const model = await layer.load(id);
      layer.setSong({ touches: noteFor(layer) } as unknown as HandPlan, 120);
      layer.update(100);
      layer.poseHands(drivers);
      model.root.updateMatrixWorld(true);
      const body = layer.body()!;
      const points: [string, THREE.Vector3][] = [];
      for (const side of ['left', 'right'] as const) {
        const { rig } = drivers[side];
        rig.root.updateMatrixWorld(true);
        points.push([`${side} wrist`, rig.root.getWorldPosition(new THREE.Vector3())]);
        for (const finger of FINGERS) {
          const chain = rig.fingers[finger];
          chain.bones[2].updateWorldMatrix(true, false);
          points.push([
            `${side} ${finger}`,
            chain.pad.clone().applyMatrix4(chain.bones[2].matrixWorld),
          ]);
        }
      }
      for (const shot of ['front', 'top', 'side'] as const) {
        const pose = touchShotPose(shot, ASPECT, layer.framed() ?? body);
        const corners = [body.min, body.max].flatMap((a) =>
          [body.min, body.max].flatMap((b) =>
            [body.min, body.max].map((c) => new THREE.Vector3(a.x, b.y, c.z)),
          ),
        );
        for (const corner of corners)
          expect(inFrame(pose, corner), `${id} ${shot}: the instrument`).toBe(true);
        for (const [name, point] of points)
          expect(inFrame(pose, point), `${id} ${shot}: the ${name}`).toBe(true);
      }
    },
  );
});
