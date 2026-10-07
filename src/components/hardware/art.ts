/**
 * ⛔⛔ **THE HARDWARE SET — THE SAME BLENDER-RENDERED CONTROLS IN EVERY FREALLY
 * APP** (owner, 2026-10-06: *"take the buttons/mixer/knobs/sliders/on & off
 * toggles from Freally Flipcopy because all my apps will have the same exact
 * blender based controls"*).
 *
 * The Freally playbook's `blender/fader.py` renders every layer — the knob's
 * cap (an atlas of turns), its pointer and shadow; the fader's track, cap and
 * cap shadow; the slider's thumb; the switch's track, knob and shadow; the
 * command key's frames; the toggle key's frames — on the dark ground and on
 * the light one. `npm run art:fader` copies them into `public/ui/fader/` byte
 * for byte and `sync-fader-art.mjs --check` holds them there.
 *
 * ▶ Ported from Freally Flipcopy's `src/components/knob/cap.ts` and
 * `button/frames.ts`. ▶ Wavelyne difference: the layers' addresses are
 * `--hw-art-*` tokens declared in `tokens.css` (dark on `:root`, light by
 * choice and by OS preference) rather than a `<style>` injected at runtime —
 * see the token block there for why. `art()` names the same thing either way.
 *
 * ⚠ **The anchors are read from the dark variant.** The two variants are the
 * same render on two grounds; `art.test.ts` holds every anchor equal.
 */

import hardware from '../../../public/ui/fader/dark/hardware.json';

export const HARDWARE = hardware;
export const KNOB = hardware.knob;
export const FADER = hardware.fader;
export const BUTTON = hardware.button;
export const TOGGLE = hardware.toggle;
export const SLIDER = hardware.slider;
export const SWITCH = hardware.switch;

/** The token a layer's `url()` is held in: `--hw-art-knob_atlas`. */
export const artProperty = (file: string): string =>
  `--hw-art-${file.replace(/\.[a-z0-9]+$/i, '').replace(/[^\w-]/g, '-')}`;

/**
 * A layer of the set, as a CSS value — **the active theme's render**, picked by
 * the stylesheet, so a theme switch repaints every knob, fader, slider, switch
 * and key with no re-render.
 */
export const art = (file: string): string => `var(${artProperty(file)})`;

/** Where a value sits in its range, 0..1. Safe on a degenerate range. */
export function share(value: number, min: number, max: number): number {
  if (!Number.isFinite(value) || max <= min) return 0;
  return Math.min(1, Math.max(0, (value - min) / (max - min)));
}

/** The atlas frame for a cap turned to `angle` degrees (0 is straight up). */
export function capFrame(angle: number): number {
  if (!Number.isFinite(angle)) return 0;
  const within = ((angle % KNOB.periodDeg) + KNOB.periodDeg) % KNOB.periodDeg;
  return Math.round(within / KNOB.stepDeg) % KNOB.frames;
}

/** Where frame `frame` sits in the knob atlas, as a CSS `background-position`. */
export function framePosition(frame: number): string {
  const col = frame % KNOB.cols;
  const row = Math.floor(frame / KNOB.cols);
  return `${(col * 100) / (KNOB.cols - 1)}% ${(row * 100) / (KNOB.rows - 1)}%`;
}

/** The command key's press, in order: down (the bloom swelling) to `press2`, then back. */
export const PRESS_DOWN: readonly string[] = ['press0', 'press1', 'press2'];
export const PRESS_UP: readonly string[] = ['press3', 'press4', 'press5'];

/** How long each frame of the press shows (ms): six frames, ~0.2 s down and back. */
export const FRAME_MS = 33;

/** Frame `name`'s row in the command key's one-column atlas. */
export function frameRow(name: string): number {
  const at = BUTTON.frames.indexOf(name);
  return at < 0 ? 0 : at;
}

/**
 * A row of the one-column atlas as a CSS `background-position-y`: the image is
 * as tall as all its frames, so row `r` of `n` sits at `r / (n − 1)`.
 */
export function rowPosition(row: number): string {
  return `${(row * 100) / (BUTTON.frames.length - 1)}%`;
}

/** The toggle key's frame: off or on, pressed or not. */
export function toggleFrame(on: boolean, pressed: boolean): number {
  const name = `${on ? 'on' : 'off'}${pressed ? 'Pressed' : ''}`;
  return Math.max(0, TOGGLE.frames.indexOf(name));
}
