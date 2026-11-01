/**
 * For the unit tests: the stage's models read from `public/models/` and
 * parsed the way the stage would — with their images taken out, which jsdom
 * cannot decode. Never imported by the app.
 *
 * ⛔ **Carried as-is from Freally Handscore's `src/test/models.ts` at `7949472`**
 * (Phase M3, TASK-371) for the stage's tests (`src/stage/**`), its paths moved to
 * Wavelyne's tree and nothing else.
 */

import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';

import { handsFrom, type HandsModel } from '../../stage/hands/rig';
import { modelBytes, withoutImages } from './glb';

export { modelBytes, withoutImages };

/** The hands, parsed the way `loadHands` would. */
export async function parseHands(): Promise<HandsModel> {
  const gltf = await new GLTFLoader().parseAsync(withoutImages(modelBytes('hands')), '');
  return handsFrom(gltf.scene);
}
