import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';

import { keyboard } from './keys';
import { KeyLabelSet, LABEL_IN_MS, LABEL_OUT_MS, labelOpacityAt, labelShown } from './labels';

const note = (start: number, end = Infinity) => ({ start, end, velocity: 100 });

describe('a key’s name fades as its key goes down and comes back as it lifts (FR-012)', () => {
  it('is fully there at rest and before its note', () => {
    expect(labelOpacityAt(null, 500)).toBe(1);
    expect(labelOpacityAt(note(1000), 999)).toBe(1);
  });

  it('is gone within 60 ms of the key going down, and stays gone while held', () => {
    expect(labelOpacityAt(note(1000), 1000 + LABEL_OUT_MS / 2)).toBeCloseTo(0.5, 6);
    expect(labelOpacityAt(note(1000), 1000 + LABEL_OUT_MS)).toBe(0);
    expect(labelOpacityAt(note(1000), 5000)).toBe(0);
  });

  it('is back within 90 ms of the release', () => {
    const held = note(1000, 2000);
    expect(labelOpacityAt(held, 2000)).toBe(0);
    expect(labelOpacityAt(held, 2000 + LABEL_IN_MS / 2)).toBeCloseTo(0.5, 6);
    expect(labelOpacityAt(held, 2000 + LABEL_IN_MS)).toBe(1);
  });

  it('comes back from where a very short note left it, not from nothing', () => {
    const tap = note(1000, 1000 + LABEL_OUT_MS / 4);
    const atRelease = labelOpacityAt(tap, tap.end);
    expect(atRelease).toBeCloseTo(0.75, 6);
    expect(labelOpacityAt(tap, tap.end + LABEL_IN_MS / 2)).toBeCloseTo(0.875, 6);
  });
});

describe('the label modes', () => {
  it('name every key by default (the owner’s), the whites only, or none', () => {
    expect([labelShown('all', false), labelShown('all', true)]).toEqual([true, true]);
    expect([labelShown('white', false), labelShown('white', true)]).toEqual([true, false]);
    expect([labelShown('off', false), labelShown('off', true)]).toEqual([false, false]);
  });

  it('report what a reader sees: a hidden name reads 0', () => {
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    const keys = keyboard();
    const set = new KeyLabelSet(keys, () => {});
    const c4 = keys.findIndex((k) => k.pitch === 60);
    const cSharp4 = keys.findIndex((k) => k.pitch === 61);
    expect([set.opacity(60), set.opacity(61)]).toEqual([1, 1]);
    set.setMode('white');
    expect([set.opacity(60), set.opacity(61)]).toEqual([1, 0]);
    set.setOpacity(c4, 0.4);
    expect(set.opacity(60)).toBeCloseTo(0.4, 6);
    set.setMode('all');
    set.setOpacity(cSharp4, 0);
    expect(set.opacity(61)).toBe(0);
    set.setMode('white');
    set.setMode('all');
    expect(set.opacity(60), 'a mode back keeps what was set').toBeCloseTo(0.4, 6);
    set.setMode('off');
    expect(set.opacity(60)).toBe(0);
    expect(set.opacity(200)).toBe(0);
    set.dispose();
  });
});

describe('the 88 names, one mesh (PRD § 7: one draw call, not 88)', () => {
  it('places each key’s quad where it is told, and no other', () => {
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    const keys = keyboard();
    const set = new KeyLabelSet(keys, () => {});
    const position = set.mesh.geometry.attributes.position;
    expect(position!.count).toBe(keys.length * 4);
    const before = Array.from(position!.array as Float32Array);
    set.place(5, new THREE.Matrix4().makeTranslation(1, 2, 3));
    const after = Array.from(position!.array as Float32Array);
    after.forEach((v, n) => {
      const corner = Math.floor(n / 3);
      const shift = corner >= 20 && corner < 24 ? [1, 2, 3][n % 3] : 0;
      expect(v).toBeCloseTo(before[n]! + shift!, 6);
    });
    set.dispose();
  });

  it('fades a key’s name in its own four corners only', () => {
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    const keys = keyboard();
    const set = new KeyLabelSet(keys, () => {});
    const colour = set.mesh.geometry.attributes.color;
    set.setOpacity(3, 0.25);
    for (let c = 0; c < colour!.count; c++) {
      expect(colour!.getW(c)).toBeCloseTo(c >= 12 && c < 16 ? 0.25 : 1, 6);
      expect([colour!.getX(c), colour!.getY(c), colour!.getZ(c)]).toEqual([1, 1, 1]);
    }
    expect(set.mesh.material.vertexColors).toBe(true);
    set.dispose();
  });
});
