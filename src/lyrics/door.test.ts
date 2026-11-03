/**
 * ⛔ **The dictionary's door asks again after a failed load** (Phase M4's `/simplify`, REUSE#21):
 * the stage's and the engraver's doors never kept a chunk that could not be read, and the
 * dictionary's did — one failed read and the lane's spelling was gone until a restart. All three
 * are one door now (`lib/loadOnce.ts`).
 */
import { describe, expect, it, vi } from 'vitest';

/** The packed list's chunk: unreadable the first time it is asked for. */
const chunk = vi.hoisted(() => ({ reads: 0 }));
vi.mock('./dictionary/en.dic?raw', () => {
  chunk.reads += 1;
  if (chunk.reads === 1) throw new Error('the chunk could not be read');
  return { default: 'love\nthe\n' };
});

import { loadOnce } from '../lib/loadOnce';
import { Dictionary, dictionary } from './dictionary';

describe('⛔ a lazy door (REUSE#21)', () => {
  it('loads once, every asking sharing it, and asks again after a load that failed', async () => {
    let calls = 0;
    let fail = true;
    const door = loadOnce(() => {
      calls += 1;
      return fail ? Promise.reject(new Error('no chunk')) : Promise.resolve(calls);
    });
    await expect(door()).rejects.toThrow('no chunk');
    fail = false;
    const first = door();
    expect(door()).toBe(first);
    await expect(first).resolves.toBe(2);
    expect(calls).toBe(2);
  });

  it('⛔ the dictionary’s: a failed read is not kept, the next asking reads it', async () => {
    await expect(dictionary()).rejects.toThrow();
    await expect(dictionary()).resolves.toBeInstanceOf(Dictionary);
    expect(chunk.reads).toBe(2);
  });
});
