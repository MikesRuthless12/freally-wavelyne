/**
 * ⛔ **R4-5 — *ADD SAMPLES…* SAYS HOW MANY FILES DID NOT FIT** (M3's closeout,
 * 2026-10-31). ▶ A file picked past a sampler's last slot was decoded and then
 * dropped without a word; now only what fits is read, and the rest is said.
 */
import { describe, expect, it } from 'vitest';

import { picked } from './samplers';

const SLOTS = [{ slot: 0, id: 'sample', file: 'Kick' }];

describe('Add samples… answered', () => {
  it('⛔ the files left off are said, beside the slots as they now stand', async () => {
    const note = '2 files were left off: this device has no slot after the last one.';
    expect(await picked(Promise.resolve({ value: { slots: SLOTS, note } }))).toEqual({
      value: SLOTS,
      error: note,
    });
  });

  it('a pick that fitted says nothing, and a refusal is still a refusal', async () => {
    expect(await picked(Promise.resolve({ value: { slots: SLOTS, note: null } }))).toEqual({
      value: SLOTS,
      error: undefined,
    });
    expect(await picked(Promise.resolve({ error: 'that device has no such slot' }))).toEqual({
      value: undefined,
      error: 'that device has no such slot',
    });
  });
});
