/**
 * For the unit tests: **a stage that keeps what it is told**, handed out by `open.ts`' door in
 * place of `Stage.ts` (three and a WebGL2 context, neither of which jsdom has), and this window's
 * WebGL2 as `webgl.ts`' probe finds it. Never imported by the app.
 *
 * ▶ `StageView.test.tsx`'s own fake (TASK-371 to TASK-377), moved here for TASK-385's and
 * TASK-386's tests (`webkit.test.tsx`, `a11y.test.tsx`), which drive the same view.
 */

import { vi } from 'vitest';

import type { StageModule } from '../open';

/** Every call a fake stage was given, in order, by name. ⚠ Emptied in place (`told.length = 0`). */
export const told: [string, ...unknown[]][] = [];

/** When the fake stage's hands stand (TASK-372's loading bar), if it was made to wait for them. */
let handsStand: () => void = () => undefined;

/** The hands stand: the loading bar's last step lands. */
export function standHands(): void {
  handsStand();
}

/** What a fake stage answers, by name: the stage's methods the view calls. */
const METHODS = [
  'resize',
  'setClock',
  'start',
  'setRoom',
  'setReducedMotion',
  'setSong',
  'setPiano',
  'setGuitar',
  'setPads',
  'setKit',
  'setTouch',
  'dispose',
  // ⛔ TASK-373: the header's settings, drawn.
  'setLabels',
  'setFingerNumbers',
  // ⛔ TASK-381's stage half: the live keys.
  'press',
  'setHostPitches',
  'keyAt',
  // ⛔ TASK-374: a guitar's wire, and a string under the mouse (none: no guitar stands).
  'setFretWire',
  'guitarAt',
  'pluck',
  // ⛔ TASK-376: the pads' colours, and a pad under the mouse (none: no pads stand).
  'setPadNotes',
  'padAt',
  'pressPad',
  // ⛔ TASK-377: the camera, the quality and the skin.
  'setView',
  'setQuality',
  'setTone',
  // ⛔ TASK-385: standing still, and the focus ring the canvas draws.
  'setStill',
  'setFocusRing',
  // ⛔ TASK-391 (Phase M4): the desk's sheet and the pace its pages turn at.
  'setSheetBuilder',
  'setPageTurn',
  // ⛔ Phase M5 (TASK-401): a lesson's guides — the keys lit, the names fading, the neck's dots
  // and the pads' lights.
  'setLit',
  'setLabelFade',
  'setNeckGuide',
  'setPadsGuide',
] as const;

/** A stage that records what it is told — or, `throwing`, one whose context cannot be made. */
export function fakeModule(throwing = false, handsWait = false): StageModule {
  class FakeStage {
    handsReady = handsWait
      ? new Promise<void>((resolve) => {
          handsStand = resolve;
        })
      : Promise.resolve();
    constructor() {
      if (throwing) throw new Error('Error creating WebGL context.');
      told.push(['new']);
    }
  }
  for (const name of METHODS) {
    Object.defineProperty(FakeStage.prototype, name, {
      value(...args: unknown[]) {
        told.push([name, ...args]);
        // ⚠ Every key is C4 to this stage's mouse.
        if (name === 'keyAt') return 60;
        if (name === 'padAt') return null;
        // The four that stand something resolve once it stands (`Stage`'s own are async).
        return ['setPiano', 'setGuitar', 'setPads', 'setKit', 'setTouch'].includes(name)
          ? Promise.resolve()
          : undefined;
      },
    });
  }
  return { Stage: FakeStage } as unknown as StageModule;
}

/** This window's WebGL2, as the probe (`webgl.ts`) finds it. */
export function webgl2(on: boolean): void {
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(((kind: string) =>
    on && kind === 'webgl2'
      ? { getExtension: () => ({ loseContext: () => undefined }) }
      : null) as unknown as HTMLCanvasElement['getContext']);
}

/** The calls named `name`, their arguments. */
export const calls = (name: string): unknown[][] =>
  told.filter(([called]) => called === name).map(([, ...args]) => args);
