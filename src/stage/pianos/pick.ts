/**
 * Which key a pointer is on (PRD FR-008, roadmap TASK-029): a ray from the
 * camera hits some mesh of a model — a key's body, its front, its name — and
 * the key is the nearest ancestor named `key_###` (`art/blender/keyboard.py`).
 */

import type { Object3D } from 'three';

import { HIGHEST, LOWEST } from './keys';

const KEY_NODE = /^key_(\d{3})$/;

/** The pitch of the key `object` belongs to, or `null` if it is no key's. */
export function pitchOf(object: Object3D | null): number | null {
  for (let at = object; at; at = at.parent) {
    const match = KEY_NODE.exec(at.name);
    if (match) {
      const pitch = Number(match[1]);
      return pitch >= LOWEST && pitch <= HIGHEST ? pitch : null;
    }
  }
  return null;
}
