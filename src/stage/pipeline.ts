/**
 * How a frame reaches the canvas: the scene into a multisampled half-float
 * target, then tone mapping and sRGB (`OutputPass`), then FXAA at Low. A
 * preset's antialiasing is set here, on the targets — a WebGL context's own
 * `antialias` is fixed when it is made, and FR-013 switches presets without
 * reloading a model.
 */

import * as THREE from 'three';
import { EffectComposer } from 'three/addons/postprocessing/EffectComposer.js';
import { FXAAPass } from 'three/addons/postprocessing/FXAAPass.js';
import { OutputPass } from 'three/addons/postprocessing/OutputPass.js';
import { RenderPass } from 'three/addons/postprocessing/RenderPass.js';

export interface Pipeline {
  render(): void;
  /** CSS pixels; the pixel ratio is the renderer's. */
  setSize(width: number, height: number): void;
  setPixelRatio(ratio: number): void;
  /** MSAA samples (0: none), and whether FXAA runs last. */
  configure(samples: number, fxaa: boolean): void;
  dispose(): void;
}

export function createPipeline(
  renderer: THREE.WebGLRenderer,
  scene: THREE.Scene,
  camera: THREE.Camera,
): Pipeline {
  const target = new THREE.WebGLRenderTarget(1, 1, { type: THREE.HalfFloatType, samples: 4 });
  const composer = new EffectComposer(renderer, target);
  composer.addPass(new RenderPass(scene, camera));
  composer.addPass(new OutputPass());
  const fxaa = new FXAAPass();
  fxaa.enabled = false;
  composer.addPass(fxaa);
  return {
    render: () => composer.render(),
    setSize: (width, height) => composer.setSize(width, height),
    setPixelRatio: (ratio) => composer.setPixelRatio(ratio),
    configure(samples, useFxaa) {
      for (const buffer of [composer.renderTarget1, composer.renderTarget2]) {
        if (buffer.samples !== samples) {
          buffer.samples = samples;
          // A target's sample count is read when it is allocated: free it, and the next frame remakes it.
          buffer.dispose();
        }
      }
      fxaa.enabled = useFxaa;
    },
    dispose() {
      fxaa.dispose();
      composer.dispose();
    },
  };
}
