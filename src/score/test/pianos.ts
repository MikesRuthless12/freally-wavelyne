/**
 * For the unit tests: a piano read from `public/models/`, and which way its player
 * sits from its music desk — as the stage's Front shot has it (`Stage.setPiano`).
 *
 * ⛔ **Carried as-is from Freally Handscore's `src/test/pianos.ts` at `7949472`**
 * (Phase M3, TASK-371) for the stage's tests (`src/stage/**`), its paths moved to
 * Wavelyne's tree and nothing else.
 */

import * as THREE from 'three';

import { frontPose, frontViewFor } from '../../stage/camera/shots';
import { parsePiano, type PianoId } from '../../stage/pianos/load';
import { modelBytes, withoutImages } from './glb';

export async function pianoAndPlayer(id: PianoId) {
  const piano = await parsePiano(id, withoutImages(modelBytes(id)));
  piano.root.updateMatrixWorld(true);
  const desk = piano.root
    .getObjectByName('sheet_anchor_front')!
    .getWorldPosition(new THREE.Vector3());
  const toward = frontPose(frontViewFor(id), 16 / 10)
    .position.sub(desk)
    .normalize();
  return { piano, toward };
}
