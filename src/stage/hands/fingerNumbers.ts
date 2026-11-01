/**
 * The learner's finger numbers (PRD FR-019; roadmap TASK-042): a pianist's
 * number (1 the thumb … 5 the little finger) floating above each fingertip,
 * brighter on a finger pressing its key. Off by default. At a guitar (TASK-079)
 * the fretting hand's are a guitarist's (1 the index … 4 the little finger, T
 * the thumb) and the picking hand's its letters (p i m a, c the little finger) —
 * a slapping bassist's thumb T, as the TAB marks a slap (TASK-092).
 *
 * ⛔ **Allocated once**: ten sprites and five digit textures, made when the
 * hands are; a frame moves them and sets their opacity, nothing more — and
 * switching them on or off only hides or shows them (FR-019's acceptance).
 */

import * as THREE from 'three';

import type { Finger, Side } from './rig';
import { FINGERS } from './rig';
import { fontTexture } from '../pianos/labels';

/** How far above a fingertip its number floats (m), and how big it is. */
const ABOVE = 0.022;
const SIZE = 0.011;
/** A number's opacity on a finger in the air, and on one pressing its key. */
const RESTING = 0.55;
const PRESSING = 1;

/** One number or letter drawn white on a dark disc, Noto Sans 600 (the app's face, once it has loaded). */
function digitTexture(digit: number | string): THREE.Texture {
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 64;
  return fontTexture(canvas, (ctx) => {
    ctx.fillStyle = 'rgba(12, 16, 12, 0.82)';
    ctx.beginPath();
    ctx.arc(32, 32, 28, 0, Math.PI * 2);
    ctx.fill();
    // eslint-disable-next-line no-restricted-syntax -- a finger's number is printed white on its disc, in either theme
    ctx.fillStyle = '#ffffff';
    ctx.font = "600 40px 'Noto Sans', sans-serif";
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(String(digit), 32, 34);
  });
}

/** A guitarist's: the fretting (left) hand numbered from the index, the picking (right) lettered. */
const GUITAR: Record<Side, Record<Finger, string>> = {
  left: { thumb: 'T', index: '1', middle: '2', ring: '3', little: '4' },
  right: { thumb: 'p', index: 'i', middle: 'm', ring: 'a', little: 'c' },
};

export class FingerNumbers {
  readonly group = new THREE.Group();
  /** Each hand's five numbers: its own material each (each fades on its own), the digits shared. */
  private readonly sprites: Record<Side, Record<Finger, THREE.Sprite>>;
  private readonly digits: THREE.Texture[];
  /** The guitarist's labels, drawn the first time they are wanted. */
  private guitar: Record<Side, Record<Finger, THREE.Texture>> | null = null;
  private atGuitar = false;
  /** Slapping: the picking thumb's T, drawn the first time it is wanted. */
  private slapThumb: THREE.Texture | null = null;
  private slapping = false;

  constructor() {
    this.group.name = 'finger-numbers';
    this.group.visible = false;
    this.digits = FINGERS.map((_, i) => digitTexture(i + 1));
    const hand = (side: Side) =>
      Object.fromEntries(
        FINGERS.map((finger, i) => {
          const sprite = new THREE.Sprite(
            new THREE.SpriteMaterial({
              map: this.digits[i]!,
              depthTest: false,
              transparent: true,
            }),
          );
          sprite.scale.setScalar(SIZE);
          sprite.renderOrder = 10;
          sprite.name = `${side}-${finger}`;
          this.group.add(sprite);
          return [finger, sprite];
        }),
      ) as Record<Finger, THREE.Sprite>;
    this.sprites = { left: hand('left'), right: hand('right') };
  }

  /** Settings → Finger numbers. */
  setVisible(on: boolean): void {
    this.group.visible = on;
  }

  /** A guitarist's labels (at a guitar) or a pianist's numbers. */
  setGuitar(on: boolean): void {
    if (on === this.atGuitar) return;
    this.atGuitar = on;
    if (on && !this.guitar) {
      const hand = (side: Side) =>
        Object.fromEntries(FINGERS.map((f) => [f, digitTexture(GUITAR[side][f])])) as Record<
          Finger,
          THREE.Texture
        >;
      this.guitar = { left: hand('left'), right: hand('right') };
    }
    this.relabel();
  }

  /** A slapping bassist's picking thumb: T, as the TAB marks a slap; else p. */
  setSlap(on: boolean): void {
    if (on === this.slapping) return;
    this.slapping = on;
    if (on && !this.slapThumb) this.slapThumb = digitTexture('T');
    this.relabel();
  }

  /** Every sprite's label for what the hands are at. */
  private relabel(): void {
    for (const side of ['left', 'right'] as const) {
      FINGERS.forEach((finger, i) => {
        const material = this.sprites[side][finger].material;
        const slap = this.slapping && side === 'right' && finger === 'thumb';
        material.map =
          this.atGuitar && this.guitar
            ? slap && this.slapThumb
              ? this.slapThumb
              : this.guitar[side][finger]
            : this.digits[i]!;
        material.needsUpdate = true;
      });
    }
  }

  get visible(): boolean {
    return this.group.visible;
  }

  /** Float finger `finger` of hand `side`'s number above its pad at `pad`. */
  place(side: Side, finger: Finger, pad: THREE.Vector3, pressing: boolean): void {
    const sprite = this.sprites[side][finger];
    sprite.position.set(pad.x, pad.y + ABOVE, pad.z);
    sprite.material.opacity = pressing ? PRESSING : RESTING;
  }

  dispose(): void {
    for (const hand of Object.values(this.sprites)) {
      for (const sprite of Object.values(hand)) sprite.material.dispose();
    }
    for (const digit of this.digits) digit.dispose();
    for (const hand of Object.values(this.guitar ?? {}))
      for (const texture of Object.values(hand)) texture.dispose();
    this.slapThumb?.dispose();
  }
}
